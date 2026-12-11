//! Keyed single-flight coordination and bounded-LRU cold-load gating.
//!
//! Two distinct, composable primitives:
//!
//! 1. [`SingleFlight<K, V>`]: per-key in-flight deduplication with private
//!    per-key [`Condvar`]s (zero cross-key wakeups) and direct `O(1)` result
//!    handoff to waiting followers. RAII [`FlightGuard`] cleans up `in_flight`
//!    on every exit path, including error returns and panic unwinds.
//! 2. [`ColdGate<K>`]: bounded exact-LRU warm-key cache (`RwLock` shared-read
//!    hot path with lock-free `AtomicU64` recency promotion) layered over
//!    `SingleFlight<K, ()>` so concurrent cold callers for the same project
//!    coalesce before opening `Store`/`IndexLease` while warm callers and
//!    distinct projects proceed in parallel without contention.

use std::borrow::Borrow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::Hash;
use std::marker::PhantomData;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, LazyLock, Mutex, PoisonError, RwLock};

/// Maximum number of warm project keys tracked by the cold-load gate.
/// Bounded to match [`super::segment_cache::HELD_VIEWS`] so memory never grows
/// with distinct repos.
const MAX_WARM_KEYS: usize = super::segment_cache::HELD_VIEWS;

enum FlightOutcome<V> {
    /// Leader is actively running.
    Running,
    /// Leader is committing state (e.g., recording a warm key) before waking
    /// followers; prevents a concurrent `Drop` or early release from racing.
    Completing,
    /// Leader published `V` for all waiting followers.
    Ready(V),
    /// Leader exited without publishing a value (error, early release, or panic).
    Aborted,
}

struct FlightCell<V> {
    outcome: Mutex<FlightOutcome<V>>,
    done: Condvar,
    #[cfg(test)]
    waiters: std::sync::atomic::AtomicUsize,
}

impl<V> FlightCell<V> {
    fn running() -> Self {
        Self {
            outcome: Mutex::new(FlightOutcome::Running),
            done: Condvar::new(),
            #[cfg(test)]
            waiters: std::sync::atomic::AtomicUsize::new(0),
        }
    }
}

/// Keyed single-flight coordinator with per-key `Condvar`s and RAII cleanup.
///
/// `in_flight` holds only currently executing keys, keyed to a private
/// `Arc<FlightCell<V>>` per active leader. Followers clone the `Arc`, drop the
/// map lock immediately, and wait on that key's private `Condvar` so completing
/// key `A` never wakes threads waiting on key `B`.
///
/// Lock-ordering invariant: never acquire `self.in_flight` while holding
/// `cell.outcome`, and never nest `SingleFlight` locks with `HELD_EMBEDDINGS`,
/// `VECTORS`, or `ColdGate::warm`.
pub(super) struct SingleFlight<K: Eq + Hash + Clone, V: Clone = ()> {
    in_flight: Mutex<HashMap<K, Arc<FlightCell<V>>>>,
}

pub(super) struct FlightGuard<'a, K: Eq + Hash + Clone, V: Clone = ()> {
    flight: &'a SingleFlight<K, V>,
    key: K,
    cell: Arc<FlightCell<V>>,
    finished: bool,
}

impl<K: Eq + Hash + Clone, V: Clone> FlightGuard<'_, K, V> {
    /// Publish `value` to all followers waiting on this flight and remove the
    /// active entry from `in_flight`.
    pub(super) fn complete(mut self, value: V) {
        self.finished = true;
        self.flight.finish_cell(&self.key, &self.cell, Some(value));
    }
}

impl<K: Eq + Hash + Clone, V: Clone> Drop for FlightGuard<'_, K, V> {
    fn drop(&mut self) {
        if !self.finished {
            self.flight.finish_cell(&self.key, &self.cell, None);
        }
    }
}

pub(super) enum FlightSlot<'a, K: Eq + Hash + Clone, V: Clone = ()> {
    /// Caller claimed leadership for `key`.
    Leader(FlightGuard<'a, K, V>),
    /// Caller waited for an active leader that published `V`.
    Shared(V),
    /// Caller waited for an active leader that exited without publishing a
    /// value (error, panic unwind, or early release).
    Aborted,
}

impl<K: Eq + Hash + Clone, V: Clone> SingleFlight<K, V> {
    pub(super) fn new() -> Self {
        Self {
            in_flight: Mutex::new(HashMap::new()),
        }
    }

    /// Coordinate a single in-flight operation for `key`: if a leader is
    /// already running, wait on that key's private `Condvar` and receive
    /// [`FlightSlot::Shared`] or [`FlightSlot::Aborted`]; otherwise claim
    /// leadership and return [`FlightSlot::Leader`].
    pub(super) fn enter_or_wait(&self, key: K) -> FlightSlot<'_, K, V> {
        let existing = {
            let mut map = self
                .in_flight
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if let Some(cell) = map.get(&key) {
                Some(Arc::clone(cell))
            } else {
                let cell = Arc::new(FlightCell::running());
                map.insert(key.clone(), Arc::clone(&cell));
                return FlightSlot::Leader(FlightGuard {
                    flight: self,
                    key,
                    cell,
                    finished: false,
                });
            }
        };

        let cell = existing.expect("branch only runs when an active cell exists");
        let mut outcome = cell.outcome.lock().unwrap_or_else(PoisonError::into_inner);
        #[cfg(test)]
        let mut registered_waiter = false;
        loop {
            match &*outcome {
                FlightOutcome::Running | FlightOutcome::Completing => {
                    #[cfg(test)]
                    if !registered_waiter {
                        cell.waiters.fetch_add(1, Ordering::SeqCst);
                        registered_waiter = true;
                    }
                    outcome = cell
                        .done
                        .wait(outcome)
                        .unwrap_or_else(PoisonError::into_inner);
                }
                FlightOutcome::Ready(value) => {
                    #[cfg(test)]
                    if registered_waiter {
                        cell.waiters.fetch_sub(1, Ordering::SeqCst);
                    }
                    return FlightSlot::Shared(value.clone());
                }
                FlightOutcome::Aborted => {
                    #[cfg(test)]
                    if registered_waiter {
                        cell.waiters.fetch_sub(1, Ordering::SeqCst);
                    }
                    return FlightSlot::Aborted;
                }
            }
        }
    }

    /// Transition `cell` from `Running` to `Completing` so at most one caller
    /// commits warm state before releasing followers. Returns `false` if `cell`
    /// already completed or aborted.
    fn begin_completion(&self, cell: &Arc<FlightCell<V>>) -> bool {
        let mut outcome = cell.outcome.lock().unwrap_or_else(PoisonError::into_inner);
        if matches!(*outcome, FlightOutcome::Running) {
            *outcome = FlightOutcome::Completing;
            true
        } else {
            false
        }
    }

    /// Remove `cell` from `in_flight` (checked by pointer identity so a stale
    /// drop never removes a newer leader's cell) and wake only followers
    /// waiting on `cell`.
    fn finish_cell(&self, key: &K, cell: &Arc<FlightCell<V>>, value: Option<V>) {
        // Remove from `in_flight` BEFORE waking followers so any follower that
        // re-enters sees a clean map rather than this finished cell.
        {
            let mut map = self
                .in_flight
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if map.get(key).is_some_and(|active| Arc::ptr_eq(active, cell)) {
                map.remove(key);
            }
        }
        let mut outcome = cell.outcome.lock().unwrap_or_else(PoisonError::into_inner);
        match (&*outcome, value) {
            (FlightOutcome::Running | FlightOutcome::Completing, Some(v)) => {
                *outcome = FlightOutcome::Ready(v);
                cell.done.notify_all();
            }
            (FlightOutcome::Running | FlightOutcome::Completing, None) => {
                *outcome = FlightOutcome::Aborted;
                cell.done.notify_all();
            }
            (FlightOutcome::Ready(_) | FlightOutcome::Aborted, _) => {}
        }
    }

    #[cfg(test)]
    pub(super) fn in_flight_len(&self) -> usize {
        self.in_flight
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }

    #[cfg(test)]
    pub(super) fn waiter_count(&self, key: &K) -> usize {
        let cell = self
            .in_flight
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(key)
            .map(Arc::clone);
        cell.map_or(0, |c| c.waiters.load(Ordering::SeqCst))
    }
}

struct WarmState<K> {
    /// Warm key -> last-access monotonic clock tick for exact-LRU eviction.
    entries: HashMap<K, AtomicU64>,
    generation: u64,
}

impl<K> Default for WarmState<K> {
    fn default() -> Self {
        Self {
            entries: HashMap::new(),
            generation: 0,
        }
    }
}

/// Bounded exact-LRU cold-load gate over a keyed [`SingleFlight`].
///
/// Warm checks take only a shared `RwLock::read` lock and perform an `O(1)`
/// hash lookup with lock-free `AtomicU64` LRU promotion; cold loads coalesce
/// per key on private `Condvar`s and evict the least-recently-used warm key
/// when `MAX_WARM_KEYS` is reached.
pub(super) struct ColdGate<K: Eq + Hash + Clone> {
    warm: RwLock<WarmState<K>>,
    clock: AtomicU64,
    flights: SingleFlight<K, ()>,
}

pub(super) struct ColdFlightGuard<'a, K: Eq + Hash + Clone> {
    #[cfg(test)]
    gate: &'a ColdGate<K>,
    key: K,
    cell: Arc<FlightCell<()>>,
    generation: u64,
    _flight: FlightGuard<'a, K, ()>,
}

impl<K: Eq + Hash + Clone> ColdFlightGuard<'_, K> {
    #[cfg(test)]
    fn mark_warm(&self) {
        self.gate
            .mark_warm_flight(&self.key, &self.cell, self.generation);
    }
}

impl<K: Eq + Hash + Clone> ColdGate<K> {
    pub(super) fn new() -> Self {
        Self {
            warm: RwLock::new(WarmState::default()),
            clock: AtomicU64::new(0),
            flights: SingleFlight::new(),
        }
    }

    fn next_tick(&self) -> u64 {
        self.clock.fetch_add(1, Ordering::Relaxed).wrapping_add(1)
    }

    /// `O(1)` shared-read warm check with lock-free LRU recency promotion.
    pub(super) fn is_warm<Q>(&self, key: &Q) -> bool
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        let warm = self.warm.read().unwrap_or_else(PoisonError::into_inner);
        if let Some(last_used) = warm.entries.get(key) {
            last_used.store(self.next_tick(), Ordering::Relaxed);
            true
        } else {
            false
        }
    }

    fn generation(&self) -> u64 {
        self.warm
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .generation
    }

    fn record_warm(&self, key: K, expected_generation: u64) -> bool {
        let mut warm = self.warm.write().unwrap_or_else(PoisonError::into_inner);
        if warm.generation != expected_generation {
            return false;
        }
        let tick = self.next_tick();
        if let Some(existing) = warm.entries.get(&key) {
            existing.store(tick, Ordering::Relaxed);
            return true;
        }
        if warm.entries.len() >= MAX_WARM_KEYS
            && let Some(lru_key) = warm
                .entries
                .iter()
                .min_by_key(|(_, stamp)| stamp.load(Ordering::Relaxed))
                .map(|(k, _)| k.clone())
        {
            warm.entries.remove(&lru_key);
        }
        warm.entries.insert(key, AtomicU64::new(tick));
        true
    }

    /// Gate a cold load for `key`: return `None` immediately when `key` is
    /// already warm, wait on `key`'s private `Condvar` while another leader is
    /// in flight, and return `Some(guard)` only for the one thread that should
    /// populate it.
    pub(super) fn enter_cold(&self, key: K) -> Option<ColdFlightGuard<'_, K>> {
        loop {
            if self.is_warm(&key) {
                return None;
            }
            match self.flights.enter_or_wait(key.clone()) {
                FlightSlot::Leader(flight) => {
                    // Re-check after claiming leadership in case a previous
                    // leader warmed `key` right before we entered `in_flight`.
                    if self.is_warm(&key) {
                        drop(flight);
                        return None;
                    }
                    let generation = self.generation();
                    let cell = Arc::clone(&flight.cell);
                    return Some(ColdFlightGuard {
                        #[cfg(test)]
                        gate: self,
                        key,
                        cell,
                        generation,
                        _flight: flight,
                    });
                }
                FlightSlot::Shared(()) => return None,
                FlightSlot::Aborted => continue,
            }
        }
    }

    fn release_flight(&self, key: &K, cell: &Arc<FlightCell<()>>) {
        self.flights.finish_cell(key, cell, None);
    }

    fn mark_warm_flight(&self, key: &K, cell: &Arc<FlightCell<()>>, generation: u64) {
        if !self.flights.begin_completion(cell) {
            return;
        }
        let warmed = self.record_warm(key.clone(), generation);
        self.flights.finish_cell(key, cell, warmed.then_some(()));
    }

    /// Re-arm the cold gate after held vectors were released under memory
    /// pressure.
    pub(super) fn reset(&self) {
        let mut warm = self.warm.write().unwrap_or_else(PoisonError::into_inner);
        warm.entries.clear();
        warm.generation = warm.generation.wrapping_add(1);
    }

    #[cfg(test)]
    pub(super) fn in_flight_len(&self) -> usize {
        self.flights.in_flight_len()
    }

    #[cfg(test)]
    pub(super) fn is_key_in_flight(&self, key: &K) -> bool {
        self.flights
            .in_flight
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains_key(key)
    }
}

type ActiveColdFlight = (PathBuf, Arc<FlightCell<()>>, u64);

thread_local! {
    static ACTIVE_COLD_FLIGHT: RefCell<Option<ActiveColdFlight>> = const { RefCell::new(None) };
}

/// RAII guard for an active cold semantic load on the current thread.
///
/// Intentionally `!Send` (`PhantomData<*const ()>`) because `Drop` restores the
/// thread-local `ACTIVE_COLD_FLIGHT` slot of the thread that created it.
pub(crate) struct ColdLoadGuard<'a> {
    _flight: ColdFlightGuard<'a, PathBuf>,
    previous: Option<ActiveColdFlight>,
    _not_send: PhantomData<*const ()>,
}

impl Drop for ColdLoadGuard<'_> {
    fn drop(&mut self) {
        ACTIVE_COLD_FLIGHT.with(|slot| {
            *slot.borrow_mut() = self.previous.take();
        });
    }
}

static COLD_LOAD_GATE: LazyLock<ColdGate<PathBuf>> = LazyLock::new(ColdGate::new);

#[cfg(test)]
pub(super) fn global_cold_gate() -> &'static ColdGate<PathBuf> {
    &COLD_LOAD_GATE
}

fn cold_gate_key(project_path: &Path) -> PathBuf {
    std::fs::canonicalize(project_path).unwrap_or_else(|_| project_path.to_path_buf())
}

pub(super) fn enter_cold_semantic_gate_on<'a>(
    gate: &'a ColdGate<PathBuf>,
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
    // Hot-path zero-syscall check: canonical paths (which we insert into `warm`)
    // hit directly under `RwLock::read` with zero `canonicalize()` syscalls and
    // zero allocations. Non-canonical or symlinked aliases fall through to
    // canonicalize and still hit `is_warm(&canonical)` or coalesce on it.
    if gate.is_warm(project_path) {
        return None;
    }
    let key = cold_gate_key(project_path);
    let flight = gate.enter_cold(key)?;
    let active = (
        flight.key.clone(),
        Arc::clone(&flight.cell),
        flight.generation,
    );
    let previous = ACTIVE_COLD_FLIGHT.with(|slot| slot.borrow_mut().replace(active));
    Some(ColdLoadGuard {
        _flight: flight,
        previous,
        _not_send: PhantomData,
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

pub(super) fn mark_cold_semantic_loaded_on(gate: &ColdGate<PathBuf>) {
    let active = ACTIVE_COLD_FLIGHT.with(|slot| slot.borrow_mut().take());
    if let Some((key, cell, generation)) = active {
        gate.mark_warm_flight(&key, &cell, generation);
    }
}

pub(super) fn mark_cold_semantic_loaded() {
    mark_cold_semantic_loaded_on(&COLD_LOAD_GATE);
}

#[cfg(test)]
pub(super) fn release_cold_semantic_flight_on(gate: &ColdGate<PathBuf>) {
    let active = ACTIVE_COLD_FLIGHT.with(|slot| slot.borrow_mut().take());
    if let Some((key, cell, _generation)) = active {
        gate.release_flight(&key, &cell);
    }
}

/// Release the current thread's in-flight cold gate slot WITHOUT marking the
/// project warm (e.g. when `rem_graph_explore` classifies a query as
/// `Route::Symbol` and skips loading embeddings), so waiting callers do not
/// block behind graph traversal and rendering.
pub(crate) fn release_cold_semantic_flight() {
    let active = ACTIVE_COLD_FLIGHT.with(|slot| slot.borrow_mut().take());
    if let Some((key, cell, _generation)) = active {
        COLD_LOAD_GATE.release_flight(&key, &cell);
    }
}

pub(super) fn reset_cold_semantic_gate() {
    COLD_LOAD_GATE.reset();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn single_flight_hands_off_leader_result_directly_to_followers_without_retry() {
        let sf: Arc<SingleFlight<usize, Arc<String>>> = Arc::new(SingleFlight::new());
        let leader = match sf.enter_or_wait(7) {
            FlightSlot::Leader(g) => g,
            _ => panic!("first caller must lead"),
        };
        assert_eq!(sf.in_flight_len(), 1);

        let (waiting_tx, waiting_rx) = std::sync::mpsc::channel();
        let sf_f = Arc::clone(&sf);
        let follower = std::thread::spawn(move || {
            waiting_tx.send(()).unwrap();
            match sf_f.enter_or_wait(7) {
                FlightSlot::Shared(got) => got,
                _ => panic!("follower must receive Shared(payload)"),
            }
        });
        waiting_rx.recv().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));

        let payload = Arc::new("computed-once".to_string());
        leader.complete(Arc::clone(&payload));

        let got = follower.join().unwrap();
        assert!(
            Arc::ptr_eq(&got, &payload),
            "follower must receive the exact Arc published by the leader"
        );
        assert_eq!(sf.in_flight_len(), 0);
    }

    #[test]
    fn single_flight_reports_aborted_on_leader_drop_or_panic() {
        let sf: Arc<SingleFlight<usize, usize>> = Arc::new(SingleFlight::new());
        let (entered_tx, entered_rx) = std::sync::mpsc::channel();
        let (panic_tx, panic_rx) = std::sync::mpsc::channel();

        let sf_l = Arc::clone(&sf);
        let leader = std::thread::spawn(move || {
            let _guard = match sf_l.enter_or_wait(42) {
                FlightSlot::Leader(g) => g,
                _ => panic!("must lead"),
            };
            entered_tx.send(()).unwrap();
            panic_rx.recv().unwrap();
            panic!("boom");
        });
        entered_rx.recv().unwrap();

        let sf_f = Arc::clone(&sf);
        let follower =
            std::thread::spawn(move || matches!(sf_f.enter_or_wait(42), FlightSlot::Aborted));
        std::thread::sleep(std::time::Duration::from_millis(20));
        panic_tx.send(()).unwrap();
        assert!(leader.join().is_err());

        assert!(
            follower.join().unwrap(),
            "follower must observe Aborted when leader panics without publishing"
        );
        assert_eq!(sf.in_flight_len(), 0);
    }

    #[test]
    fn cold_gate_serializes_same_key_cold_callers_then_opens_fast_path() {
        let gate: Arc<ColdGate<PathBuf>> = Arc::new(ColdGate::new());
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
    fn cold_gate_does_not_block_distinct_keys() {
        let gate: Arc<ColdGate<PathBuf>> = Arc::new(ColdGate::new());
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
    fn cold_gate_panic_unwind_releases_waiters_and_cleans_map() {
        let gate: Arc<ColdGate<PathBuf>> = Arc::new(ColdGate::new());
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
    fn cold_gate_reset_mid_flight_prevents_stale_warm_mark_and_hands_off_to_follower() {
        let gate: Arc<ColdGate<PathBuf>> = Arc::new(ColdGate::new());
        let project = PathBuf::from("/tmp/rem-graph-sf-reset-race");
        let guard = gate.enter_cold(project.clone()).expect("leader");

        let (entered_tx, entered_rx) = std::sync::mpsc::channel();
        let gate_f = Arc::clone(&gate);
        let project_f = project.clone();
        let follower = std::thread::spawn(move || {
            entered_tx.send(()).unwrap();
            let guard = gate_f.enter_cold(project_f);
            let became_leader = guard.is_some();
            drop(guard);
            became_leader
        });
        entered_rx.recv().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));

        gate.reset();
        guard.mark_warm();
        drop(guard);

        assert!(
            follower.join().unwrap(),
            "follower woken after a reset-fenced mark_warm must take leadership instead of assuming warm"
        );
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
    fn cold_gate_evicts_least_recently_used_warm_key_not_hot_key() {
        let gate: ColdGate<usize> = ColdGate::new();
        for key in 0..MAX_WARM_KEYS {
            let guard = gate.enter_cold(key).expect("cold key enters");
            guard.mark_warm();
        }
        // Touch key 0 so it becomes the most-recently-used entry; key 1 is now
        // the least-recently-used entry.
        assert!(
            gate.enter_cold(0).is_none(),
            "touching hot key 0 promotes its LRU timestamp"
        );

        let overflow = gate
            .enter_cold(MAX_WARM_KEYS)
            .expect("new key past cap leads");
        overflow.mark_warm();
        drop(overflow);

        assert!(
            gate.enter_cold(0).is_none(),
            "recently accessed hot key 0 must stay warm under LRU eviction"
        );
        assert!(
            gate.enter_cold(MAX_WARM_KEYS).is_none(),
            "most recently warmed key is kept"
        );
        let evicted = gate.enter_cold(1);
        assert!(
            evicted.is_some(),
            "least-recently-used key 1 must be evicted once MAX_WARM_KEYS is exceeded"
        );
        drop(evicted);
        assert_eq!(gate.in_flight_len(), 0);
    }

    #[test]
    fn cold_gate_ignores_stale_mark_warm_after_flight_dropped() {
        let gate: ColdGate<PathBuf> = ColdGate::new();
        let project = PathBuf::from("/tmp/rem-graph-sf-stale-id");
        let first = gate.enter_cold(project.clone()).expect("first leader");
        let (stale_cell, stale_gen) = (Arc::clone(&first.cell), first.generation);
        drop(first);

        // Second leader is now active in the same generation.
        let second = gate.enter_cold(project.clone()).expect("second leader");
        gate.mark_warm_flight(&project, &stale_cell, stale_gen);
        assert_eq!(
            gate.in_flight_len(),
            1,
            "stale flight cell must not remove the active leader"
        );
        drop(second);

        assert!(
            gate.enter_cold(project).is_some(),
            "stale flight cell must not mark the key warm"
        );
    }

    #[test]
    fn cold_gate_filters_tools_and_flags() {
        let gate: ColdGate<PathBuf> = ColdGate::new();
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
        let gate: Arc<ColdGate<PathBuf>> = Arc::new(ColdGate::new());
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

    #[test]
    fn cold_load_guard_is_not_send() {
        // Compile-time proof that `ColdLoadGuard` cannot be moved across
        // threads (its `Drop` restores a thread-local slot).
        trait NotSendCheck {
            const IS_SEND: bool = false;
        }
        impl<T> NotSendCheck for T {}
        struct Wrapper<T>(PhantomData<T>);
        impl<T: Send> Wrapper<T> {
            #[allow(dead_code)]
            const IS_SEND: bool = true;
        }
        const { assert!(!<Wrapper<ColdLoadGuard<'static>>>::IS_SEND) };
    }
}
