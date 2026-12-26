//! A modal message to the user, a line for a developer, and the system facts the engine asks about. Windows calls
//! the Win32 functions (`MessageBoxW`, `OutputDebugStringA`...); POSIX has the installed handler, else
//! stderr, and the locale table below.

use std::ffi::CStr;

use crate::plat_core::sim::{debug_handler, DebugHandler};

/// The message box a [`show_message`] opens on POSIX (without one: stderr).
pub type MessageHandler = fn(&CStr, &CStr, u32);

/// [`show_message`]'s flag of an error (`MB_ICONERROR`).
pub const MESSAGE_ERROR: u32 = 0x10;

/// One line of a message: "error: title: text\n" (an error flag, a missing title or text is just dropped).
fn message_line(title: &[u8], text: &[u8], flags: u32) -> Vec<u8> {
    let mut line = Vec::with_capacity(title.len() + text.len() + 10);
    if flags & MESSAGE_ERROR != 0 {
        line.extend_from_slice(b"error: ");
    }
    line.extend_from_slice(title);
    line.extend_from_slice(b": ");
    line.extend_from_slice(text);
    line.push(b'\n');
    line
}

/// The language prefixes of [`system_language_id`] on POSIX, in order (the first that the locale starts with).
#[cfg(any(unix, test))]
const LANGUAGES: [(&[u8], u16); 19] = [
    (b"zh_TW", 0x404),
    (b"zh_HK", 0xc04),
    (b"zh", 0x804),
    (b"de", 0x407),
    (b"en_GB", 0x809),
    (b"en", 0x409),
    (b"es", 0xc0a),
    (b"fr", 0x40c),
    (b"it", 0x410),
    (b"ja", 0x411),
    (b"ko", 0x412),
    (b"nl", 0x413),
    (b"pl", 0x415),
    (b"pt_BR", 0x416),
    (b"pt", 0x816),
    (b"ru", 0x419),
    (b"sv", 0x41d),
    (b"cs", 0x405),
    (b"hu", 0x40e),
];

/// A locale name's Windows LANGID (0x409 when unset, too short or unknown).
#[cfg(any(unix, test))]
fn language_id(locale: Option<&[u8]>) -> u16 {
    let Some(locale) = locale.filter(|l| l.len() >= 2) else {
        return 0x409;
    };
    LANGUAGES.iter().find(|(prefix, _)| locale.starts_with(prefix)).map_or(0x409, |&(_, id)| id)
}

/// The lock file of [`single_instance`] on POSIX: "<dir>/<name>-<uid>.lock" (`dir`: TMPDIR or /tmp), and C's
/// 1023-byte cap of the C++ snprintf.
#[cfg(any(unix, test))]
fn single_instance_path(directory: Option<&[u8]>, name: &[u8], uid: u32) -> Vec<u8> {
    let directory = directory.filter(|d| !d.is_empty()).unwrap_or(b"/tmp");
    let mut path = directory.to_vec();
    path.push(b'/');
    path.extend_from_slice(name);
    path.extend_from_slice(format!("-{uid}.lock").as_bytes());
    path.truncate(1023);
    path
}

/// The game supplies UTF-8, including file names. Keep the same replacement
/// characters as the desktop dialog on POSIX for malformed input.
#[cfg(any(windows, test))]
fn dialog_text(text: &CStr) -> Vec<u16> {
    text.to_string_lossy().encode_utf16().chain([0]).collect()
}

#[cfg(windows)]
mod imp {
    use super::*;
    use crate::plat_core::sim::SIM_MODE;
    use std::io::Write;
    use windows_sys::Win32::Globalization::GetUserDefaultLangID;
    use windows_sys::Win32::System::Diagnostics::Debug::OutputDebugStringA;
    use windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW;

    pub fn language() -> u16 {
        // SAFETY: no arguments.
        unsafe { GetUserDefaultLangID() }
    }

    /// `EE_DEBUG_STDERR` set: debug lines and message boxes also go to stderr, which a console or a redirect can
    /// keep (Unix builds always write them there).
    fn mirror_to_stderr() -> bool {
        static MIRROR: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *MIRROR.get_or_init(|| std::env::var_os("EE_DEBUG_STDERR").is_some())
    }

    fn write_stderr(bytes: &[u8]) {
        let mut stderr = std::io::stderr().lock();
        let _ = stderr.write_all(bytes);
        let _ = stderr.flush();
    }

    pub fn show(title: &CStr, text: &CStr, flags: u32) {
        let simulated = SIM_MODE.get();
        if simulated || mirror_to_stderr() {
            // the game's bytes unconverted
            write_stderr(&message_line(title.to_bytes(), text.to_bytes(), flags));
        }
        if simulated {
            // the headless simulation: no modal box (it would wait for ever)
            return;
        }
        let title = dialog_text(title);
        let text = dialog_text(text);
        // SAFETY: the two NUL-terminated UTF-16 buffers live throughout the call.
        unsafe {
            MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), flags);
        }
    }

    pub fn set_handler(_handler: MessageHandler) {}

    pub fn debug_output(text: &CStr) {
        if mirror_to_stderr() {
            write_stderr(text.to_bytes());
        }
        // SAFETY: a NUL-terminated string, borrowed for the call
        unsafe { OutputDebugStringA(text.as_ptr().cast()) };
    }
}

#[cfg(unix)]
mod imp {
    use super::*;
    use std::os::unix::ffi::OsStringExt;
    use std::sync::OnceLock;

    static HANDLER: OnceLock<MessageHandler> = OnceLock::new();

    fn write_stderr(bytes: &[u8]) {
        let _ = std::io::Write::write_all(&mut std::io::stderr(), bytes);
    }

    fn getenv(name: &str) -> Option<Vec<u8>> {
        let value = std::env::var_os(name)?.into_vec();
        (!value.is_empty()).then_some(value)
    }

    pub fn language() -> u16 {
        let locale = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|name| getenv(name));
        language_id(locale.as_deref())
    }

    pub fn show(title: &CStr, text: &CStr, flags: u32) {
        show_with(HANDLER.get().copied(), title, text, flags);
    }

    pub(super) fn show_with(handler: Option<MessageHandler>, title: &CStr, text: &CStr, flags: u32) {
        // the headless simulation: stderr (as on Windows), never a box (it has no display, and a box would wait for
        // ever)
        let handler = if crate::plat_core::sim::SIM_MODE.get() { None } else { handler };
        if let Some(handler) = handler {
            handler(title, text, flags);
            return;
        }
        write_stderr(&message_line(title.to_bytes(), text.to_bytes(), flags));
    }

    pub fn set_handler(handler: MessageHandler) {
        let _ = HANDLER.set(handler);
    }

    pub fn debug_output(text: &CStr) {
        write_stderr(text.to_bytes());
    }

    pub fn single_instance(name: &CStr) -> Option<InstanceClaim> {
        use std::os::unix::fs::OpenOptionsExt;
        let uid = rustix::process::getuid().as_raw();
        let path = single_instance_path(getenv("TMPDIR").as_deref(), name.to_bytes(), uid);
        let path = std::path::PathBuf::from(std::ffi::OsString::from_vec(path));
        let Ok(file) =
            std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).mode(0o600).open(path)
        else {
            return Some(InstanceClaim { _lock: None }); // no lock possible: let the game run
        };
        file.try_lock().is_ok().then_some(InstanceClaim { _lock: Some(file) })
    }
}

/// The user's language as a Windows LANGID (POSIX: from the locale's environment).
pub fn system_language_id() -> u16 {
    imp::language()
}

/// The name [`single_instance`] claimed. Dropping it lets go of the name, for the copy of the game that starts next.
#[cfg(unix)]
#[derive(Debug)]
pub struct InstanceClaim {
    /// Open, and so locked, while the claim lives. None when no lock was possible.
    _lock: Option<std::fs::File>,
}

/// Claims the name for this process: `None` when another process of the user holds it. Windows claims it with a mutex
/// it can also release (`ee_game_platform::claim_instance`).
#[cfg(unix)]
pub fn single_instance(name: &CStr) -> Option<InstanceClaim> {
    imp::single_instance(name)
}

/// A modal message to the user (the installed handler's box, stderr without one; never a box in EE-SIM).
pub fn show_message(title: &CStr, text: &CStr, flags: u32) {
    imp::show(title, text, flags)
}

/// Installs the message box [`show_message`] opens (POSIX; Windows has its own) for the rest of the process.
pub fn set_message_handler(handler: MessageHandler) {
    imp::set_handler(handler)
}

/// A line for a developer: the debug handler's, else the debugger's (Windows) or stderr.
pub fn debug_output(text: &CStr) {
    debug_output_with(debug_handler(), text)
}

fn debug_output_with(handler: Option<DebugHandler>, text: &CStr) {
    match handler {
        Some(handler) => handler(text),
        None => imp::debug_output(text),
    }
}

/// The process keeps this handle until exit. Until Windows accepts it, the
/// file still owns the handle and closes it on any error.
#[cfg(windows)]
fn install_stderr(
    file: std::fs::File,
    install: impl FnOnce(std::os::windows::io::BorrowedHandle<'_>) -> std::io::Result<()>,
) -> std::io::Result<()> {
    use std::os::windows::io::{AsHandle, IntoRawHandle};
    install(file.as_handle())?;
    let _ = file.into_raw_handle();
    Ok(())
}

/// Sends the process's standard error to a new file at `path` (replacing any file there): the stream's later writes,
/// Rust's and the native libraries', go to it.
pub fn redirect_stderr(path: &std::path::Path) -> std::io::Result<()> {
    let file = std::fs::File::create(path)?;
    #[cfg(unix)]
    rustix::stdio::dup2_stderr(&file)?;
    #[cfg(windows)]
    install_stderr(file, |handle| {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::Console::{SetStdHandle, STD_ERROR_HANDLE};
        // SAFETY: the file stays open throughout the call and on success.
        if unsafe { SetStdHandle(STD_ERROR_HANDLE, handle.as_raw_handle()) } == 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(())
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_stderr_redirect_to_a_bad_path_fails_and_leaves_the_stream() {
        assert!(super::redirect_stderr(std::path::Path::new("/no/such/directory/at/all/here\0")).is_err());
    }

    use super::*;
    use std::sync::Mutex;

    #[cfg(windows)]
    #[test]
    fn a_rejected_stderr_handle_releases_the_file() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = crate::plat_core::test_dir("stderr-rejected");
        let path = dir.join("output.log");
        let file = std::fs::File::options().create_new(true).write(true).share_mode(0).open(&path).unwrap();
        let result = install_stderr(file, |_| Err(std::io::ErrorKind::PermissionDenied.into()));
        assert_eq!(result.unwrap_err().kind(), std::io::ErrorKind::PermissionDenied);
        // The exclusive handle would prevent the next open if we gave it up on failure.
        drop(std::fs::File::open(&path).unwrap());
        crate::plat_core::test_remove_dir(dir);
    }

    #[test]
    fn stderr_redirect_keeps_the_new_file_open_in_a_child() {
        use std::io::Write;
        const CHILD: &str = "EE_BASE_REDIRECT_STDERR_CHILD";
        if let Some(path) = std::env::var_os(CHILD) {
            redirect_stderr(std::path::Path::new(&path)).unwrap();
            std::io::stderr().write_all(b"after redirect").unwrap();
            return;
        }
        // A process-wide redirect must not affect the other tests.
        let dir = crate::plat_core::test_dir("stderr");
        let path = dir.join("résumé-試合.log");
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["stderr_redirect_keeps_the_new_file_open_in_a_child", "--nocapture"])
            .env(CHILD, &path)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        assert_eq!(std::fs::read(path).unwrap(), b"after redirect");
        crate::plat_core::test_remove_dir(dir);
    }

    #[test]
    fn message_lines() {
        assert_eq!(message_line(b"T", b"body", 0), b"T: body\n");
        assert_eq!(message_line(b"T", b"body", 0x10), b"error: T: body\n");
        assert_eq!(message_line(b"", b"", 0x1000), b": \n");
    }

    #[test]
    fn a_windows_dialog_keeps_file_names_across_code_pages() {
        let path = c"C:\\Łódź\\바다\\城🏰.ees";
        let wide = dialog_text(path);
        assert_eq!(wide.last(), Some(&0));
        assert_eq!(String::from_utf16(&wide[..wide.len() - 1]).unwrap(), path.to_str().unwrap());
        assert_eq!(dialog_text(c""), [0]);
        assert_eq!(dialog_text(c"\xff!"), [0xfffd, 0x21, 0]);
    }

    #[test]
    fn language_ids_from_locale_names() {
        // golden from the C++ table
        assert_eq!(language_id(None), 0x409);
        assert_eq!(language_id(Some(b"x")), 0x409);
        assert_eq!(language_id(Some(b"xx_YY")), 0x409);
        assert_eq!(language_id(Some(b"ko_KR.UTF-8")), 0x412);
        assert_eq!(language_id(Some(b"en_GB")), 0x809);
        assert_eq!(language_id(Some(b"en_US.UTF-8")), 0x409);
        assert_eq!(language_id(Some(b"zh_TW")), 0x404);
        assert_eq!(language_id(Some(b"zh_HK")), 0xc04);
        assert_eq!(language_id(Some(b"zh_CN")), 0x804);
        assert_eq!(language_id(Some(b"pt_BR")), 0x416);
        assert_eq!(language_id(Some(b"pt_PT")), 0x816);
        for (prefix, id) in LANGUAGES {
            let mut name = prefix.to_vec();
            name.extend_from_slice(b"_x");
            assert_eq!(language_id(Some(&name)), id);
        }
    }

    #[test]
    fn single_instance_paths() {
        assert_eq!(single_instance_path(None, b"game", 7), b"/tmp/game-7.lock");
        assert_eq!(single_instance_path(Some(b""), b"game", 7), b"/tmp/game-7.lock");
        assert_eq!(single_instance_path(Some(b"/run/u"), b"n", 0), b"/run/u/n-0.lock");
        assert_eq!(single_instance_path(None, &[b'a'; 2000], 1).len(), 1023);
    }

    static SEEN: Mutex<Vec<Vec<u8>>> = Mutex::new(Vec::new());

    fn record_debug(text: &std::ffi::CStr) {
        SEEN.lock().unwrap().push(text.to_bytes().to_vec());
    }

    #[test]
    fn debug_output_goes_to_the_handler() {
        debug_output_with(Some(record_debug), c"one");
        debug_output_with(Some(record_debug), c"");
        // no handler: the default path must not crash
        debug_output(c"to the debugger or stderr\n");
        assert_eq!(*SEEN.lock().unwrap(), vec![b"one".to_vec(), b"".to_vec()]);
    }

    #[test]
    fn system_facts() {
        assert_ne!(system_language_id(), 0);
    }

    #[cfg(windows)]
    mod windows {
        use super::*;
        use crate::plat_core::sim::SIM_MODE;

        #[test]
        fn simulation_mode_writes_no_message_box() {
            let _guard = crate::plat_core::test_globals();
            SIM_MODE.set(true);
            // a real MessageBoxW would block the test run for ever; the simulation branch writes one line to stderr
            imp::show(c"title", c"text", 0x10);
            SIM_MODE.set(false);
        }
    }

    #[cfg(unix)]
    mod unix {
        use super::*;
        use std::sync::atomic::{AtomicU32, Ordering};

        #[test]
        fn messages_go_to_the_handler() {
            static CALLS: AtomicU32 = AtomicU32::new(0);
            fn handler(_title: &std::ffi::CStr, _text: &std::ffi::CStr, flags: u32) {
                assert_eq!(flags, 7);
                CALLS.fetch_add(1, Ordering::SeqCst);
            }
            let _guard = crate::plat_core::test_globals();
            imp::show_with(Some(handler), c"", c"x", 7);
            // the headless simulation never calls the handler (no box): the line goes to stderr
            crate::plat_core::sim::SIM_MODE.set(true);
            imp::show_with(Some(handler), c"title", c"text", 7);
            crate::plat_core::sim::SIM_MODE.set(false);
            assert_eq!(CALLS.load(Ordering::SeqCst), 1);
        }

        #[test]
        fn single_instance_locks_a_file() {
            let _guard = crate::plat_core::test_globals();
            let name = std::ffi::CString::new(format!("ee_plat_core_test_{}", std::process::id())).unwrap();
            let claim = imp::single_instance(&name);
            assert!(claim.is_some());
            assert!(imp::single_instance(&name).is_none());
            drop(claim);
            assert!(imp::single_instance(&name).is_some());
        }
    }
}
