//! The calling thread's last platform error (threads and their synchronization are `crate::ts`, on std).

/// The calling thread's last OS error code (Win32's `GetLastError`; on POSIX the platform layer's own code).
pub fn last_error() -> u32 {
    #[cfg(unix)]
    {
        crate::plat_sys::last_error::get()
    }
    #[cfg(windows)]
    {
        // std reads it with GetLastError
        std::io::Error::last_os_error().raw_os_error().map_or(0, |code| code as u32)
    }
}
