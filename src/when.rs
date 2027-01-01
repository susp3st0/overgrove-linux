//! The time questions Windows answers with a call, asked here of the C library, which knows the player's zone.

/// Year, month, day, hour, minute in the player's own time.
#[cfg(unix)]
pub fn local(t: std::time::SystemTime) -> [u16; 5] {
    let secs = t.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&secs, &mut tm) };
    [(tm.tm_year + 1900) as u16, (tm.tm_mon + 1) as u16, tm.tm_mday as u16, tm.tm_hour as u16, tm.tm_min as u16]
}
