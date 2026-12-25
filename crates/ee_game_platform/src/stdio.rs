//! EE-SIM output and per-game stderr redirection.
//! On Windows the CRT owns descriptor 2 independently of the process standard
//! handles. Keep writes and redirection on the same CRT there.

#[cfg(any(unix, not(test)))]
use std::io::Write as _;

/// The CRT's wide path, dropping embedded NULs just as on Unix.
#[cfg(any(windows, test))]
fn wide_path(text: &str) -> Vec<u16> {
    text.encode_utf16().filter(|&c| c != 0).chain([0]).collect()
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
        // SAFETY: _wopen borrows a terminated path. _dup2 takes its own
        // reference, so only the temporary descriptor needs closing.
        unsafe {
            libc::fflush(std::ptr::null_mut());
            if let Some(path) = path {
                let fd = libc::wopen(
                    wide_path(path).as_ptr(),
                    libc::O_WRONLY | libc::O_CREAT | libc::O_TRUNC,
                    libc::S_IREAD | libc::S_IWRITE,
                );
                if fd >= 0 && fd != 2 {
                    libc::dup2(fd, 2);
                    libc::close(fd);
                }
            } else {
                libc::dup2(self.fd, 2);
            }
        }
    }
}

/// Trace rows can wait for a flush. Diagnostics always go out immediately.
#[derive(Clone, Copy)]
pub enum Output {
    Stdout { flush: bool },
    Stderr,
}

pub fn write(output: Output, bytes: &[u8]) {
    #[cfg(unix)]
    match output {
        Output::Stdout { flush } => {
            let mut out = std::io::stdout().lock();
            let _ = out.write_all(bytes);
            if flush {
                let _ = out.flush();
            }
        }
        Output::Stderr => {
            let mut err = std::io::stderr().lock();
            let _ = err.write_all(bytes);
            let _ = err.flush();
        }
    }
    #[cfg(windows)]
    {
        extern "C" {
            fn __acrt_iob_func(index: u32) -> *mut libc::FILE;
        }
        let (index, flush) = match output {
            Output::Stdout { flush } => (1, flush),
            Output::Stderr => (2, true),
        };
        // SAFETY: the standard UCRT streams, the bytes borrowed through fwrite.
        unsafe {
            let out = __acrt_iob_func(index);
            if !bytes.is_empty() {
                libc::fwrite(bytes.as_ptr().cast(), 1, bytes.len(), out);
            }
            if flush {
                libc::fflush(out);
            }
        }
    }
}

/// HostQuit: flush the standard streams and exit with the code (Windows: TerminateProcess,
/// so no other thread runs on into the static destructors). A build that records a profile (`pgo_gen`, tools/pgo.py)
/// ends by the C library's exit: its handlers write the counts, and std's exit does not run them on Windows.
pub fn quit(code: i32) -> ! {
    #[cfg(not(test))]
    {
        let _ = std::io::stdout().flush();
        let _ = std::io::stderr().flush();
    }
    #[cfg(not(test))]
    // SAFETY: the C library's flush and exits; TerminateProcess on this process
    unsafe {
        libc::fflush(std::ptr::null_mut());
        #[cfg(pgo_gen)]
        libc::exit(code);
        #[cfg(all(windows, not(pgo_gen)))]
        windows_sys::Win32::System::Threading::TerminateProcess(
            windows_sys::Win32::System::Threading::GetCurrentProcess(),
            code as u32,
        );
        #[cfg(not(pgo_gen))]
        libc::_exit(code)
    }
    #[cfg(test)]
    std::process::exit(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wide_path_drops_nuls_and_keeps_surrogate_pairs() {
        let path = wide_path("川\0🦀.err\0");
        assert_eq!(path.last(), Some(&0));
        assert_eq!(String::from_utf16(&path[..path.len() - 1]).unwrap(), "川🦀.err");
    }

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
            assert_eq!(output.stderr, b"marker|restored");
            let stdout = String::from_utf8(output.stdout).unwrap();
            assert!(stdout.contains("row|end"), "{stdout}");
            return;
        }
        let dir = std::env::temp_dir().join(format!("ee-stderr-test-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("游戏-Łódź-🦀.err");
        std::fs::write(&path, b"stale contents").unwrap();
        let saved = SavedStderr::capture().unwrap();
        saved.redirect(Some(path.to_str().unwrap()));
        write(Output::Stderr, b"game");
        // A failed open must leave the current destination in place.
        saved.redirect(Some(path.join("missing.err").to_str().unwrap()));
        write(Output::Stderr, b"|after");
        write(Output::Stdout { flush: false }, b"row|");
        write(Output::Stdout { flush: true }, b"end");
        saved.marker(b"marker|");
        saved.redirect(None);
        write(Output::Stderr, b"restored");
        assert_eq!(std::fs::read(&path).unwrap(), b"game|after");
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}
