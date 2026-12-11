//! Keyed single-flight coordination and cold-load gating for semantic search.
//!
//! At most one leader runs per key `K` at a time; concurrent callers for the
//! same key wait on a `Condvar` without holding any external lock or
//! `IndexLease`, while callers for different keys run in parallel.

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::hash::Hash;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, LazyLock, Mutex, PoisonError};

/// Maximum number of warm project keys tracked by the cold-load gate.
/// Bounded to match [`super::segment_cache::HELD_VIEWS`] so memory never grows
/// with distinct repos.
const MAX_WARM_KEYS: usize = super::segment_cache::HELD_VIEWS;

/// Keyed single-flight coordinator with RAII cleanup.
///
/// `in_flight` holds only currently executing keys and [`FlightGuard::drop`]
/// removes the entry on every exit path (including error and panic unwind).
///
/// Lock-ordering invariant: never acquire `HELD_EMBEDDINGS` or `VECTORS` while
/// holding `self.state`, and never acquire `self.state` while holding either of
/// them.
pub(super) struct SingleFlight<K: Eq + Hash + Clone> {
    state: Mutex<FlightState<K>>,
    ready: Condvar,
}

struct FlightState<K> {
    /// Active leaders by key -> monotonic flight id so stale drops or
    /// `mark_warm_flight` calls never remove a later leader's entry.
    in_flight: HashMap<K, u64>,
    /// Bounded FIFO set of keys whose cold load already completed in the
    /// current generation; cleared on [`SingleFlight::reset`].
    warm: VecDeque<K>,
    next_id: u64,
    generation: u64,
}

impl<K> Default for FlightState<K> {
    fn default() -> Self {
        Self {
            in_flight: HashMap::new(),
            warm: VecDeque::new(),
            next_id: 0,
            generation: 0,
        }
    }
}

impl<K: Eq> FlightState<K> {
    fn is_warm(&self, key: &K) -> bool {
        self.warm.contains(key)
    }

    fn record_warm(&mut self, key: K) {
        if self.warm.contains(&key) {
            return;
        }
        if self.warm.len() >= MAX_WARM_KEYS {
            self.warm.pop_front();
        }
        self.warm.push_back(key);
    }
}

pub(super) struct FlightGuard<'a, K: Eq + Hash + Clone> {
    flight: &'a SingleFlight<K>,
    key: K,
    id: u64,
    generation: u64,
}

impl<K: Eq + Hash + Clone> FlightGuard<'_, K> {
    #[cfg(test)]
    fn mark_warm(&self) {
        self.flight
            .mark_warm_flight(&self.key, self.id, self.generation);
    }
}

impl<K: Eq + Hash + Clone> Drop for FlightGuard<'_, K> {
    fn drop(&mut self) {
        self.flight.release_flight(&self.key, self.id);
    }
}

pub(super) enum FlightSlot<'a, K: Eq + Hash + Clone> {
    Leader(FlightGuard<'a, K>),
    Waited,
}

impl<K: Eq + Hash + Clone> SingleFlight<K> {
    pub(super) fn new() -> Self {
        Self {
            state: Mutex::new(FlightState::default()),
            ready: Condvar::new(),
        }
    }

    fn claim_leader(&self, state: &mut FlightState<K>, key: K) -> FlightGuard<'_, K> {
        state.next_id = state.next_id.wrapping_add(1);
        let id = state.next_id;
        let generation = state.generation;
        state.in_flight.insert(key.clone(), id);
        FlightGuard {
            flight: self,
            key,
            id,
            generation,
        }
    }

    /// Coordinate a single in-flight operation for `key` without warm-key
    /// caching: if another leader is active for `key`, wait for it to finish
    /// and return [`FlightSlot::Waited`] so the caller can re-check its own
    /// cache; otherwise claim leadership and return [`FlightSlot::Leader`].
    pub(super) fn enter_or_wait(&self, key: K) -> FlightSlot<'_, K> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.in_flight.contains_key(&key) {
            while state.in_flight.contains_key(&key) {
                state = self
                    .ready
                    .wait(state)
                    .unwrap_or_else(PoisonError::into_inner);
            }
            return FlightSlot::Waited;
        }
        FlightSlot::Leader(self.claim_leader(&mut state, key))
    }

    /// Gate a cold load for `key`: return `None` immediately when `key` is
    /// already warm, wait while another leader for `key` is in flight, and
    /// return `Some(guard)` only for the one thread that should populate it.
    pub(super) fn enter_cold(&self, key: K) -> Option<FlightGuard<'_, K>> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.is_warm(&key) {
            return None;
        }
        while state.in_flight.contains_key(&key) {
            state = self
                .ready
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
        if state.is_warm(&key) {
            return None;
        }
        Some(self.claim_leader(&mut state, key))
    }

    /// Release `key`'s active flight identified by `id` without marking it warm,
    /// waking waiting followers immediately.
    fn release_flight(&self, key: &K, id: u64) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.in_flight.get(key) == Some(&id) {
            state.in_flight.remove(key);
            self.ready.notify_all();
        }
    }

    /// Mark `key` warm for the active flight identified by `(id, generation)`
    /// and wake waiting followers immediately. If [`Self::reset`] ran since the
    /// flight started, the in-flight entry is still released without
    /// repopulating `warm`. Stale calls whose `id` is no longer active are
    /// ignored.
    fn mark_warm_flight(&self, key: &K, id: u64, generation: u64) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let removed = if state.in_flight.get(key) == Some(&id) {
            state.in_flight.remove(key);
            true
        } else {
            false
        };
        if removed && state.generation == generation {
            state.record_warm(key.clone());
        }
        if removed {
            self.ready.notify_all();
        }
    }

    /// Re-arm the cold gate after held vectors were released under memory
    /// pressure.
    pub(super) fn reset(&self) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.warm.clear();
        state.generation = state.generation.wrapping_add(1);
    }

    #[cfg(test)]
    pub(super) fn in_flight_len(&self) -> usize {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .in_flight
            .len()
    }
}

type ActiveColdFlight = (PathBuf, u64, u64);

thread_local! {
    static ACTIVE_COLD_FLIGHT: RefCell<Option<ActiveColdFlight>> = const { RefCell::new(None) };
}

pub(crate) struct ColdLoadGuard<'a> {
    _flight: FlightGuard<'a, PathBuf>,
    previous: Option<ActiveColdFlight>,
}

impl Drop for ColdLoadGuard<'_> {
    fn drop(&mut self) {
        ACTIVE_COLD_FLIGHT.with(|slot| {
            *slot.borrow_mut() = self.previous.take();
        });
    }
}

static COLD_LOAD_GATE: LazyLock<SingleFlight<PathBuf>> = LazyLock::new(SingleFlight::new);

fn cold_gate_key(project_path: &Path) -> PathBuf {
    std::fs::canonicalize(project_path).unwrap_or_else(|_| project_path.to_path_buf())
}

pub(super) fn enter_cold_semantic_gate_on<'a>(
    gate: &'a SingleFlight<PathBuf>,
    share_embeddings: bool,
    semantic_enabled: bool,
    project_path: &Path,
    tool_name: &str,
    semantic_root: bool,
) -> Option<ColdLoadGuard<'a>> {
    if !share_embeddings {
        return None;
    }
    let uses_semantic =
        tool_name == "rem_graph_semantic" || (tool_name == "rem_graph_explore" && semantic_root);
    if !uses_semantic || !semantic_enabled {
        return None;
    }
    let key = cold_gate_key(project_path);
    let flight = gate.enter_cold(key)?;
    let active = (flight.key.clone(), flight.id, flight.generation);
    let previous = ACTIVE_COLD_FLIGHT.with(|slot| slot.borrow_mut().replace(active));
    Some(ColdLoadGuard {
        _flight: flight,
        previous,
    })
}

/// Gate concurrent cold semantic/explore requests in a sharing process BEFORE
/// they open `Store` and acquire `IndexLease`, keyed by canonical project root
/// so distinct projects or worktree layers never block each other. No-op in
/// non-sharing processes or for non-semantic calls.
pub(crate) fn enter_cold_semantic_gate(
    project_path: &Path,
    tool_name: &str,
    semantic_root: bool,
) -> Option<ColdLoadGuard<'static>> {
    enter_cold_semantic_gate_on(
        &COLD_LOAD_GATE,
        super::source::embeddings_shared_in_memory(),
        rem_graph_watch::chunks::semantic_enabled(),
        project_path,
        tool_name,
        semantic_root,
    )
}

pub(super) fn mark_cold_semantic_loaded_on(gate: &SingleFlight<PathBuf>) {
    let active = ACTIVE_COLD_FLIGHT.with(|slot| slot.borrow_mut().take());
    if let Some((key, id, generation)) = active {
        gate.mark_warm_flight(&key, id, generation);
    }
}

pub(super) fn mark_cold_semantic_loaded() {
    mark_cold_semantic_loaded_on(&COLD_LOAD_GATE);
}

#[cfg(test)]
pub(super) fn release_cold_semantic_flight_on(gate: &SingleFlight<PathBuf>) {
    let active = ACTIVE_COLD_FLIGHT.with(|slot| slot.borrow_mut().take());
    if let Some((key, id, _generation)) = active {
        gate.release_flight(&key, id);
    }
}

/// Release the current thread's in-flight cold gate slot WITHOUT marking the
/// project warm (e.g. when `rem_graph_explore` classifies a query as
/// `Route::Symbol` and skips loading embeddings), so waiting callers do not
/// block behind graph traversal and rendering.
pub(crate) fn release_cold_semantic_flight() {
    let active = ACTIVE_COLD_FLIGHT.with(|slot| slot.borrow_mut().take());
    if let Some((key, id, _generation)) = active {
        COLD_LOAD_GATE.release_flight(&key, id);
    }
}

pub(super) fn reset_cold_semantic_gate() {
    COLD_LOAD_GATE.reset();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn single_flight_serializes_same_key_cold_callers_then_opens_fast_path() {
        let gate: Arc<SingleFlight<PathBuf>> = Arc::new(SingleFlight::new());
        let project = PathBuf::from("/tmp/rem-graph-sf-project-a");
        let guard = gate
            .enter_cold(project.clone())
            .expect("first cold caller leads the load");
        assert_eq!(gate.in_flight_len(), 1);

        let waiting = Arc::new(AtomicUsize::new(0));
        let done = Arc::new(AtomicUsize::new(0));
        let mut threads = Vec::new();
        for _ in 0..2 {
            let gate = Arc::clone(&gate);
            let project = project.clone();
            let waiting = Arc::clone(&waiting);
            let done = Arc::clone(&done);
            threads.push(std::thread::spawn(move || {
                waiting.fetch_add(1, Ordering::SeqCst);
                let follower = gate.enter_cold(project);
                done.fetch_add(1, Ordering::SeqCst);
                follower.is_none()
            }));
        }
        while waiting.load(Ordering::SeqCst) < 2 {
            std::thread::yield_now();
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
        assert_eq!(
            done.load(Ordering::SeqCst),
            0,
            "followers for the same key must wait before taking a lease while cold load runs"
        );

        guard.mark_warm();
        drop(guard);
        for t in threads {
            assert!(
                t.join().unwrap(),
                "followers wake after mark_warm without starting a second load"
            );
        }
        assert_eq!(gate.in_flight_len(), 0, "in_flight empties after load");
        assert!(
            gate.enter_cold(project.clone()).is_none(),
            "warm fast path skips cold load"
        );

        // Reset re-arms the gate; dropping a guard without mark_warm (error
        // path) hands leadership to the next waiter without deadlocking.
        gate.reset();
        let failing = gate
            .enter_cold(project.clone())
            .expect("reset re-arms cold gate");
        let waiter_gate = Arc::clone(&gate);
        let waiter_project = project.clone();
        let waiter = std::thread::spawn(move || waiter_gate.enter_cold(waiter_project).is_some());
        std::thread::sleep(std::time::Duration::from_millis(20));
        drop(failing);
        assert!(
            waiter.join().unwrap(),
            "dropping an unmarked guard hands off to the next caller"
        );
        assert_eq!(gate.in_flight_len(), 0);
    }

    #[test]
    fn single_flight_does_not_block_distinct_keys() {
        let gate: Arc<SingleFlight<PathBuf>> = Arc::new(SingleFlight::new());
        let project_a = PathBuf::from("/tmp/rem-graph-sf-repo-a");
        let project_b = PathBuf::from("/tmp/rem-graph-sf-repo-b");

        let guard_a = gate.enter_cold(project_a.clone()).expect("leader for A");
        let (entered_b, rx_b) = std::sync::mpsc::channel();
        let gate_b = Arc::clone(&gate);
        let thread_b = std::thread::spawn(move || {
            let guard_b = gate_b
                .enter_cold(project_b)
                .expect("B must not be blocked by A");
            entered_b.send(()).unwrap();
            guard_b.mark_warm();
            drop(guard_b);
        });

        rx_b.recv_timeout(std::time::Duration::from_secs(2))
            .expect("project B must proceed immediately while project A is loading");
        thread_b.join().unwrap();
        assert_eq!(gate.in_flight_len(), 1, "only A remains in flight");

        guard_a.mark_warm();
        drop(guard_a);
        assert_eq!(gate.in_flight_len(), 0);
    }

    #[test]
    fn single_flight_panic_unwind_releases_waiters_and_cleans_map() {
        let gate: Arc<SingleFlight<PathBuf>> = Arc::new(SingleFlight::new());
        let project = PathBuf::from("/tmp/rem-graph-sf-panic");
        let (leader_entered, rx_entered) = std::sync::mpsc::channel();
        let (allow_panic, rx_panic) = std::sync::mpsc::channel();

        let leader_gate = Arc::clone(&gate);
        let leader_project = project.clone();
        let leader = std::thread::spawn(move || {
            let _guard = leader_gate.enter_cold(leader_project).expect("leader");
            leader_entered.send(()).unwrap();
            rx_panic.recv().unwrap();
            panic!("simulated loader panic");
        });

        rx_entered.recv().unwrap();
        assert_eq!(gate.in_flight_len(), 1);

        let follower_gate = Arc::clone(&gate);
        let follower_project = project.clone();
        let (follower_done, rx_done) = std::sync::mpsc::channel();
        let follower = std::thread::spawn(move || {
            let guard = follower_gate
                .enter_cold(follower_project)
                .expect("follower takes over after leader panics");
            guard.mark_warm();
            drop(guard);
            follower_done.send(()).unwrap();
        });

        std::thread::sleep(std::time::Duration::from_millis(20));
        allow_panic.send(()).unwrap();
        assert!(leader.join().is_err(), "leader panicked");

        rx_done
            .recv_timeout(std::time::Duration::from_secs(2))
            .expect("follower must wake up after leader panic");
        follower.join().unwrap();
        assert_eq!(
            gate.in_flight_len(),
            0,
            "in_flight map must be empty after panic recovery"
        );
        assert!(
            gate.enter_cold(project).is_none(),
            "follower warmed the key after recovery"
        );
    }

    #[test]
    fn single_flight_reset_mid_flight_prevents_stale_warm_mark() {
        let gate: Arc<SingleFlight<PathBuf>> = Arc::new(SingleFlight::new());
        let project = PathBuf::from("/tmp/rem-graph-sf-reset-race");
        let guard = gate.enter_cold(project.clone()).expect("leader");
        gate.reset();
        guard.mark_warm();
        drop(guard);
        assert_eq!(gate.in_flight_len(), 0);
        let next = gate.enter_cold(project);
        assert!(
            next.is_some(),
            "reset during flight must not leave the key marked warm"
        );
        drop(next);
        assert_eq!(gate.in_flight_len(), 0);
    }

    #[test]
    fn single_flight_evicts_oldest_warm_key_at_max_warm_keys() {
        let gate: SingleFlight<usize> = SingleFlight::new();
        for key in 0..MAX_WARM_KEYS {
            let guard = gate.enter_cold(key).expect("cold key enters");
            guard.mark_warm();
        }
        assert!(gate.enter_cold(0).is_none(), "key 0 is still warm at cap");
        let overflow = gate
            .enter_cold(MAX_WARM_KEYS)
            .expect("new key past cap leads");
        overflow.mark_warm();
        drop(overflow);

        assert!(
            gate.enter_cold(1).is_none(),
            "newer warm keys stay in the bounded FIFO set"
        );
        assert!(
            gate.enter_cold(MAX_WARM_KEYS).is_none(),
            "most recently warmed key is kept"
        );
        let evicted = gate.enter_cold(0);
        assert!(
            evicted.is_some(),
            "oldest warm key must be evicted once MAX_WARM_KEYS is exceeded"
        );
        drop(evicted);
        assert_eq!(gate.in_flight_len(), 0);
    }

    #[test]
    fn single_flight_ignores_stale_mark_warm_after_flight_dropped() {
        let gate: SingleFlight<PathBuf> = SingleFlight::new();
        let project = PathBuf::from("/tmp/rem-graph-sf-stale-id");
        let first = gate.enter_cold(project.clone()).expect("first leader");
        let (stale_id, stale_gen) = (first.id, first.generation);
        drop(first);

        // Second leader is now active in the same generation.
        let second = gate.enter_cold(project.clone()).expect("second leader");
        gate.mark_warm_flight(&project, stale_id, stale_gen);
        assert_eq!(
            gate.in_flight_len(),
            1,
            "stale flight id must not remove the active leader"
        );
        drop(second);

        assert!(
            gate.enter_cold(project).is_some(),
            "stale flight id must not mark the key warm"
        );
    }

    #[test]
    fn cold_gate_filters_tools_and_flags() {
        let gate: SingleFlight<PathBuf> = SingleFlight::new();
        let project = Path::new("/tmp/rem-graph-sf-filter");

        assert!(
            enter_cold_semantic_gate_on(&gate, false, true, project, "rem_graph_semantic", true)
                .is_none(),
            "non-sharing processes skip the cold gate"
        );
        assert!(
            enter_cold_semantic_gate_on(&gate, true, false, project, "rem_graph_semantic", true)
                .is_none(),
            "semantic_enabled=false skips the cold gate"
        );
        assert!(
            enter_cold_semantic_gate_on(&gate, true, true, project, "rem_graph_search", true)
                .is_none(),
            "non-semantic tools skip the cold gate"
        );
        assert!(
            enter_cold_semantic_gate_on(&gate, true, true, project, "rem_graph_explore", false)
                .is_none(),
            "explore without semantic_root skips the cold gate"
        );

        let explore_guard =
            enter_cold_semantic_gate_on(&gate, true, true, project, "rem_graph_explore", true);
        assert!(
            explore_guard.is_some(),
            "explore with semantic_root enters the cold gate"
        );
        drop(explore_guard);

        let semantic_guard =
            enter_cold_semantic_gate_on(&gate, true, true, project, "rem_graph_semantic", false);
        assert!(
            semantic_guard.is_some(),
            "rem_graph_semantic enters the cold gate regardless of semantic_root"
        );
        drop(semantic_guard);
        assert_eq!(gate.in_flight_len(), 0);
    }

    #[test]
    fn release_cold_semantic_flight_wakes_waiter_without_warming_key() {
        let gate: Arc<SingleFlight<PathBuf>> = Arc::new(SingleFlight::new());
        let project = PathBuf::from("/tmp/rem-graph-sf-symbol-release");
        let leader_guard =
            enter_cold_semantic_gate_on(&gate, true, true, &project, "rem_graph_explore", true)
                .expect("leader enters");
        assert_eq!(gate.in_flight_len(), 1);

        let (follower_entered, rx_entered) = std::sync::mpsc::channel();
        let (follower_done, rx_done) = std::sync::mpsc::channel();
        let gate_f = Arc::clone(&gate);
        let project_f = project.clone();
        let follower = std::thread::spawn(move || {
            follower_entered.send(()).unwrap();
            let guard = enter_cold_semantic_gate_on(
                &gate_f,
                true,
                true,
                &project_f,
                "rem_graph_explore",
                true,
            );
            let became_leader = guard.is_some();
            follower_done.send(became_leader).unwrap();
            drop(guard);
        });

        rx_entered.recv().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));

        // Symbol-route explore releases the slot BEFORE its guard drops at the
        // end of request rendering, without marking the key warm.
        release_cold_semantic_flight_on(&gate);
        let became_leader = rx_done
            .recv_timeout(std::time::Duration::from_secs(2))
            .expect("follower must wake immediately after early flight release");
        assert!(
            became_leader,
            "early release must keep key cold so the next semantic load still coalesces"
        );
        follower.join().unwrap();

        drop(leader_guard);
        assert_eq!(gate.in_flight_len(), 0);
    }
}
