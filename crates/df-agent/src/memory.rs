//! Bytes of memory that a process uses.

#[cfg(target_os = "macos")]
pub fn used_by(pid: u32) -> Option<u64> {
    // RSS leaves out compressed and swapped pages, the footprint does not.
    // SAFETY: the buffer is the struct that this flavor fills in.
    let info = unsafe {
        let mut info: libc::rusage_info_v2 = std::mem::zeroed();
        let buffer = (&raw mut info).cast();
        (libc::proc_pid_rusage(pid as i32, libc::RUSAGE_INFO_V2, buffer) == 0).then_some(info)
    }?;
    Some(info.ri_phys_footprint)
}

#[cfg(target_os = "linux")]
pub fn used_by(pid: u32) -> Option<u64> {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    let kb = |name: &str| {
        let line = status.lines().find_map(|l| l.strip_prefix(name))?;
        line.trim().strip_suffix(" kB")?.parse::<u64>().ok()
    };
    Some((kb("VmRSS:")? + kb("VmSwap:").unwrap_or(0)) * 1024)
}

/// Not known here, so `process_mb` has no effect.
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub fn used_by(_pid: u32) -> Option<u64> {
    None
}
