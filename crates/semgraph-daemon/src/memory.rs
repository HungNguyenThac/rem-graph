//! This process's memory footprint, for the daemon's `memory_limit_mb`.

/// Bytes the process holds that count against the machine: the physical
/// footprint on macOS (what Activity Monitor shows), anonymous resident memory
/// on Linux. `None` where neither is read.
#[cfg(target_os = "macos")]
pub(crate) fn footprint_bytes() -> Option<u64> {
    let mut info = std::mem::MaybeUninit::<libc::rusage_info_v2>::uninit();
    // SAFETY: flavor `RUSAGE_INFO_V2` writes exactly one `rusage_info_v2` into
    // the buffer, which is that size; it is read only when the call succeeded.
    unsafe {
        let status = libc::proc_pid_rusage(
            libc::getpid(),
            libc::RUSAGE_INFO_V2,
            info.as_mut_ptr().cast(),
        );
        (status == 0).then(|| info.assume_init().ri_phys_footprint)
    }
}

#[cfg(target_os = "linux")]
pub(crate) fn footprint_bytes() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status
        .lines()
        .find_map(|line| line.strip_prefix("RssAnon:"))?;
    let kib: u64 = line.trim().strip_suffix("kB")?.trim().parse().ok()?;
    Some(kib * 1024)
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub(crate) fn footprint_bytes() -> Option<u64> {
    None
}

#[cfg(all(test, any(target_os = "macos", target_os = "linux")))]
mod tests {
    #[test]
    fn the_footprint_grows_with_memory_in_use() {
        const BLOCK: usize = 64 << 20;
        let before = super::footprint_bytes().expect("read the footprint");
        let block = std::hint::black_box(vec![1u8; BLOCK]);
        let after = super::footprint_bytes().expect("read the footprint");
        assert!(after >= before + BLOCK as u64 / 2, "{before} -> {after}");
        drop(block);
    }
}
