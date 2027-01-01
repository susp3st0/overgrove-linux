//! What happens to the files Overgrove is asked to remove: on Windows the recycle bin; elsewhere the engine's own set-aside, which never deletes for good.

/// Moves what `p` points at out of sight. `spare` is where it waits when the system keeps no trash of its own.
#[cfg(windows)]
pub fn recycle(p: &std::path::Path, spare: &std::path::Path) -> std::result::Result<(), String> {
    let _ = spare;
    crate::win::recycle(p)
}

#[cfg(not(windows))]
pub fn recycle(p: &std::path::Path, spare: &std::path::Path) -> std::result::Result<(), String> {
    overgrove_core::trash(p, spare)
}
