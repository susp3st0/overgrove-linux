//! The memory questions Windows answers with a call, asked here of /proc and the allocator.

/// What the system says Overgrove holds, in MB, the way its own task manager shows it. None of the counters' numbers is reliable, so a very large one stands for "unknown".
#[cfg(unix)]
pub fn footprint() -> f32 {
    // The second field of /proc/self/statm is the resident set, in pages.
    let pages = std::fs::read_to_string("/proc/self/statm").ok().and_then(|s| s.split_whitespace().nth(1).and_then(|r| r.parse::<usize>().ok()));
    match pages {
        Some(pages) => {
            let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) }.max(1) as usize;
            (pages * page) as f32 / 1048576.0
        }
        None => f32::INFINITY,
    }
}

/// Hands the freed pieces back, so the machine breathes while Overgrove idles.
#[cfg(unix)]
pub fn tidy() {
    unsafe { libc::malloc_trim(0) };
}

/// Sets the working set small while Overgrove is behind other windows.
#[cfg(unix)]
pub fn trim() {
    tidy();
}
