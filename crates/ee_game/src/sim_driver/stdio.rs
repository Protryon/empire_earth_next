//! EE-SIM process settings, output, per-game stderr redirection and RNG tracing.
//! On Windows the CRT owns descriptor 2 independently of the process standard
//! handles. Keep writes and redirection on the same CRT there.

use std::ffi::CString;
#[cfg(any(unix, not(test)))]
use std::io::Write as _;

/// A NUL-ended copy of the text (any NUL in it dropped).
fn c(text: &str) -> CString {
    CString::new(text.replace('\0', "")).unwrap_or_default()
}

/// HostSetEnv: the C library's environment (`_putenv_s` / `setenv`), which the game's `getenv` reads.
pub fn set_env(name: &str, value: &str) {
    let (n, v) = (c(name), c(value));
    #[cfg(not(test))]
    // SAFETY: startup only, before worker threads are started. Both strings are NUL terminated.
    unsafe {
        #[cfg(windows)]
        libc::putenv_s(n.as_ptr(), v.as_ptr());
        #[cfg(not(windows))]
        libc::setenv(n.as_ptr(), v.as_ptr(), 1);
    }
    #[cfg(test)]
    let _ = (n, v);
}

/// The batch's original stderr. Keep the duplicate alive for markers and
/// restoration without handing arbitrary descriptor numbers to the driver.
pub struct SavedStderr {
    #[cfg(unix)]
    file: std::fs::File,
    #[cfg(windows)]
    fd: i32,
}

#[cfg(windows)]
impl Drop for SavedStderr {
    fn drop(&mut self) {
        // SAFETY: this object owns the successful _dup result.
        unsafe { libc::close(self.fd) };
    }
}

impl SavedStderr {
    pub fn capture() -> Option<Self> {
        #[cfg(unix)]
        {
            use std::os::fd::AsFd;
            let fd = std::io::stderr().as_fd().try_clone_to_owned().ok()?;
            Some(Self { file: fd.into() })
        }
        #[cfg(windows)]
        {
            // SAFETY: descriptor 2 is the CRT stderr, and failure leaves no owner.
            let fd = unsafe { libc::dup(2) };
            if fd < 0 {
                None
            } else {
                Some(Self { fd })
            }
        }
    }

    /// Write a batch marker even while stderr is redirected to a game.
    pub fn marker(&self, bytes: &[u8]) {
        #[cfg(unix)]
        {
            let _ = std::io::stdout().flush();
            let _ = (&self.file).write_all(bytes);
        }
        #[cfg(windows)]
        // SAFETY: the saved descriptor is live, and each count fits the CRT.
        unsafe {
            libc::fflush(std::ptr::null_mut());
            for chunk in bytes.chunks(i32::MAX as usize) {
                if libc::write(self.fd, chunk.as_ptr().cast(), chunk.len() as u32) != chunk.len() as i32 {
                    break;
                }
            }
        }
    }

    /// Redirect to a game file or restore the captured stream. No redirection
    /// is attempted if capture failed, so stderr can always be restored.
    pub fn redirect(&self, path: Option<&str>) {
        #[cfg(unix)]
        {
            use std::os::fd::AsRawFd;
            let opened;
            let file = if let Some(path) = path {
                let Ok(file) = std::fs::File::create(path.replace('\0', "")) else { return };
                opened = file;
                &opened
            } else {
                &self.file
            };
            let _ = std::io::stdout().flush();
            let _ = std::io::stderr().flush();
            // SAFETY: both possible sources remain owned through dup2. No FILE
            // or Rust stream object is closed by the caller.
            unsafe {
                libc::fflush(std::ptr::null_mut());
                libc::dup2(file.as_raw_fd(), 2);
            }
        }
        #[cfg(windows)]
        // SAFETY: the CRT file stays live through _dup2, which duplicates its
        // descriptor. Restoration borrows the original _dup result.
        unsafe {
            libc::fflush(std::ptr::null_mut());
            if let Some(path) = path {
                let file = libc::fopen(c(path).as_ptr(), c"w".as_ptr());
                if !file.is_null() {
                    libc::dup2(libc::fileno(file), 2);
                    libc::fclose(file);
                }
            } else {
                libc::dup2(self.fd, 2);
            }
        }
    }
}

/// Stdout (1) or stderr (2), flushed when asked and always for stderr.
pub fn write(stream: i32, bytes: &[u8], flush: bool) {
    #[cfg(all(unix, not(test)))]
    if stream == 1 {
        let mut out = std::io::stdout().lock();
        let _ = out.write_all(bytes);
        if flush {
            let _ = out.flush();
        }
    } else {
        let mut err = std::io::stderr().lock();
        let _ = err.write_all(bytes);
        let _ = err.flush();
    }
    #[cfg(all(windows, not(test)))]
    {
        extern "C" {
            fn __acrt_iob_func(index: u32) -> *mut libc::FILE;
        }
        // SAFETY: the standard UCRT streams, the bytes borrowed through fwrite.
        unsafe {
            let out = __acrt_iob_func(if stream == 1 { 1 } else { 2 });
            if !bytes.is_empty() {
                libc::fwrite(bytes.as_ptr().cast(), 1, bytes.len(), out);
            }
            if flush || stream == 2 {
                libc::fflush(out);
            }
        }
    }
    #[cfg(test)]
    let _ = (stream, bytes, flush);
}

/// HostQuit: flush the standard streams and exit with the code (Windows: TerminateProcess,
/// so no other thread runs on into the static destructors).
pub fn quit(code: i32) -> ! {
    #[cfg(not(test))]
    {
        let _ = std::io::stdout().flush();
        let _ = std::io::stderr().flush();
    }
    #[cfg(not(test))]
    // SAFETY: the C library's flush and exit; TerminateProcess on this process
    unsafe {
        libc::fflush(std::ptr::null_mut());
        #[cfg(windows)]
        windows_sys::Win32::System::Threading::TerminateProcess(
            windows_sys::Win32::System::Threading::GetCurrentProcess(),
            code as u32,
        );
        libc::_exit(code)
    }
    #[cfg(test)]
    std::process::exit(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rng_trace_records_the_settings() {
        let path = std::env::temp_dir().join(format!("ee-rng-trace-{}.txt", std::process::id()));
        let _ = std::fs::remove_file(&path);
        use ee_sim::units::physics_save::EeUnitsPhysicsSaved;
        let mut world = ee_sim::World::new();
        let game = world.shared.clone();
        let other = ee_sim::world::game_hooks::SharedWorld::default();
        game.trace_draws(path.clone(), 600);
        world.publish_clock();
        world.install_legacy_physics(EeUnitsPhysicsSaved { mGameTime: 600, ..Default::default() });
        game.random.generate();
        assert!(!path.exists());
        world.install_legacy_physics(EeUnitsPhysicsSaved { mGameTime: 601, ..Default::default() });
        other.random.generate();
        assert!(!path.exists());
        let trace = game.random.trace_units().unwrap();
        trace.set_unit(15);
        game.random.generate();
        let recorded_seed = game.random.seed();
        world.retire_clock();
        game.random.generate();
        drop(trace);
        game.random.set_draw_trace(None);
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        assert_eq!(text.lines().count(), 1);
        assert!(text.starts_with(&format!("1 {recorded_seed:08x} 601 u=15")));
    }

    #[test]
    fn c_strips_nuls() {
        assert_eq!(c("a\0b").as_bytes(), b"ab");
    }

    #[cfg(unix)]
    #[test]
    fn batch_stderr_redirect_and_restore_in_a_child() {
        // Never change the test runner's process-wide descriptor.
        const CHILD: &str = "EE_SIM_STDERR_TEST_CHILD";
        if std::env::var_os(CHILD).is_none() {
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["batch_stderr_redirect_and_restore_in_a_child", "--nocapture"])
                .env(CHILD, "1")
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
            assert_eq!(output.stderr, b"marker\nrestored\n");
            return;
        }
        let dir = std::env::temp_dir().join(format!("ee-stderr-test-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("game.err");
        let saved = SavedStderr::capture().unwrap();
        saved.redirect(Some(path.to_str().unwrap()));
        eprintln!("game");
        saved.marker(b"marker\n");
        saved.redirect(None);
        eprintln!("restored");
        assert_eq!(std::fs::read(&path).unwrap(), b"game\n");
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}
