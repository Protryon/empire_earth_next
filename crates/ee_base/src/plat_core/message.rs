//! A modal message to the user, a line for a developer, and the system facts the engine asks about. Windows calls
//! the Win32 functions (`MessageBoxA`, `GetVersion`, `CreateMutexA`...); POSIX has the installed handler, else
//! stderr, and the locale table below.

use std::ffi::CStr;

use crate::plat_core::sim::debug_handler;

/// The message box a [`show_message`] opens (`None`: the default, stderr on POSIX).
pub type MessageHandler = Option<fn(&CStr, &CStr, u32)>;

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

/// FNV-1a, 32 bits (the machine id on POSIX).
#[cfg(any(unix, test))]
fn fnv1a(bytes: &[u8]) -> u32 {
    bytes.iter().fold(2_166_136_261, |hash, &b| (hash ^ b as u32).wrapping_mul(16_777_619))
}

/// The machine id of a machine-id file's first bytes: blanks at the end trimmed; None for an empty file.
#[cfg(any(all(unix, not(target_os = "macos")), test))]
fn machine_id_of(content: &[u8]) -> Option<u32> {
    let mut length = content.len().min(128);
    while length > 0 && matches!(content[length - 1], b'\n' | b'\r' | b' ') {
        length -= 1;
    }
    (length > 0).then(|| fnv1a(&content[..length]))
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

#[cfg(windows)]
mod imp {
    use super::*;
    use crate::plat_core::sim::SIM_MODE;
    use std::io::Write;
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::Globalization::GetUserDefaultLangID;
    use windows_sys::Win32::Storage::FileSystem::GetVolumeInformationA;
    use windows_sys::Win32::System::Com::CoUninitialize;
    use windows_sys::Win32::System::Diagnostics::Debug::OutputDebugStringA;
    use windows_sys::Win32::System::SystemInformation::GetWindowsDirectoryA;
    use windows_sys::Win32::System::Threading::CreateMutexA;
    use windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxA;

    pub fn language() -> u16 {
        // SAFETY: no arguments.
        unsafe { GetUserDefaultLangID() }
    }

    pub fn shutdown() {
        // SAFETY: no arguments.
        unsafe { CoUninitialize() }
    }

    /// CDKey::GetMachineId: the volume of the Windows directory, its serial (0 when GetVolumeInformation fails).
    pub fn machine_id() -> Option<u32> {
        const MAX_PATH: usize = 260;
        let mut path = [0u8; MAX_PATH];
        // SAFETY: stack buffers sized to Win32 limits and writable `serial`.
        unsafe {
            GetWindowsDirectoryA(path.as_mut_ptr(), MAX_PATH as u32);
            let path_len = path.iter().position(|&c| c == 0).unwrap_or(MAX_PATH);
            if path_len >= 2 && path[1] == b':' {
                let root = [path[0], b':', b'\\', 0];
                let mut serial = 0u32;
                GetVolumeInformationA(
                    root.as_ptr(),
                    std::ptr::null_mut(),
                    0,
                    &mut serial,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    0,
                );
                return Some(serial);
            }
        }
        None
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
        let simulated = SIM_MODE.get() != 0;
        if simulated || mirror_to_stderr() {
            // the game's bytes unconverted
            write_stderr(&message_line(title.to_bytes(), text.to_bytes(), flags));
        }
        if simulated {
            // the headless simulation: no modal box (it would wait for ever)
            return;
        }
        // SAFETY: two NUL-terminated strings, borrowed for the call
        unsafe {
            MessageBoxA(std::ptr::null_mut(), text.as_ptr().cast(), title.as_ptr().cast(), flags);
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

    pub fn single_instance(name: &CStr) -> bool {
        // SAFETY: a NUL-terminated name, borrowed for the call; the error read right after on the same thread. The
        // mutex handle is kept open for the process's lifetime (it is the instance's mark).
        let (mutex, err) = unsafe {
            let m = CreateMutexA(std::ptr::null(), 0, name.as_ptr().cast());
            (m, GetLastError())
        };
        !mutex.is_null() && err == 0
    }
}

#[cfg(unix)]
mod imp {
    use super::*;
    use std::os::unix::ffi::OsStringExt;
    use std::sync::Mutex;

    static HANDLER: Mutex<MessageHandler> = Mutex::new(None);

    fn handler() -> MessageHandler {
        *HANDLER.lock().unwrap()
    }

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

    pub fn shutdown() {}

    pub fn machine_id() -> Option<u32> {
        #[cfg(target_os = "macos")]
        {
            let mut uuid = [0u8; 16];
            let wait = libc::timespec { tv_sec: 1, tv_nsec: 0 };
            // SAFETY: 16-byte buffer and valid timespec.
            if unsafe { libc::gethostuuid(uuid.as_mut_ptr(), &wait) } != 0 {
                return None;
            }
            Some(fnv1a(&uuid))
        }
        #[cfg(not(target_os = "macos"))]
        {
            // systemd's id, else D-Bus's older copy of it
            for path in ["/etc/machine-id", "/var/lib/dbus/machine-id"] {
                let Ok(content) = std::fs::read(path) else {
                    continue;
                };
                if let Some(id) = machine_id_of(&content) {
                    return Some(id);
                }
            }
            None
        }
    }

    pub fn show(title: &CStr, text: &CStr, flags: u32) {
        // the headless simulation: stderr (as on Windows), never a box (it has no display, and a box would wait for
        // ever)
        let handler = if crate::plat_core::sim::SIM_MODE.get() != 0 { None } else { handler() };
        if let Some(handler) = handler {
            handler(title, text, flags);
            return;
        }
        write_stderr(&message_line(title.to_bytes(), text.to_bytes(), flags));
    }

    pub fn set_handler(handler: MessageHandler) {
        *HANDLER.lock().unwrap() = handler;
    }

    pub fn debug_output(text: &CStr) {
        write_stderr(text.to_bytes());
    }

    pub fn single_instance(name: &CStr) -> bool {
        use std::os::unix::fs::OpenOptionsExt;
        // SAFETY: getuid has no preconditions and cannot fail
        let uid = unsafe { libc::getuid() };
        let path = single_instance_path(getenv("TMPDIR").as_deref(), name.to_bytes(), uid);
        let path = std::path::PathBuf::from(std::ffi::OsString::from_vec(path));
        let Ok(file) =
            std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).mode(0o600).open(path)
        else {
            return true; // no lock possible: let the game run
        };
        if file.try_lock().is_err() {
            return false;
        }
        std::mem::forget(file); // kept open (and locked) for the process's lifetime
        true
    }
}

/// The user's language as a Windows LANGID (POSIX: from the locale's environment).
pub fn system_language_id() -> u16 {
    imp::language()
}

/// The system's part of the game's shutdown (Windows: COM).
pub fn system_shutdown() {
    imp::shutdown()
}

/// A number that identifies the machine (Windows: its system volume's serial), `None` when unknown.
pub fn machine_id() -> Option<u32> {
    imp::machine_id()
}

/// Claims the name for this process: false when another process of the user holds it.
pub fn single_instance(name: &CStr) -> bool {
    imp::single_instance(name)
}

/// A modal message to the user (the installed handler's box, stderr without one; never a box in EE-SIM).
pub fn show_message(title: &CStr, text: &CStr, flags: u32) {
    imp::show(title, text, flags)
}

/// Installs the message box [`show_message`] opens (POSIX; Windows has its own).
pub fn set_message_handler(handler: MessageHandler) {
    imp::set_handler(handler)
}

/// A line for a developer: the debug handler's, else the debugger's (Windows) or stderr.
pub fn debug_output(text: &CStr) {
    if let Some(handler) = debug_handler() {
        handler(text);
        return;
    }
    imp::debug_output(text)
}

/// Sends the process's standard error to a new file at `path` (replacing any file there): the stream's later writes,
/// Rust's and the native libraries', go to it.
pub fn redirect_stderr(path: &std::path::Path) -> std::io::Result<()> {
    let file = std::fs::File::create(path)?;
    #[cfg(unix)]
    use std::os::fd::AsRawFd;
    #[cfg(windows)]
    use {std::os::windows::io::IntoRawHandle, windows_sys::Win32::System::Console::*};
    // SAFETY: the file is open and this process's. Windows: its handle becomes standard error's, which keeps it
    // open for the rest of the run. POSIX: descriptor 2 becomes a copy of the file's, which then closes.
    let replaced = unsafe {
        #[cfg(windows)]
        let replaced = SetStdHandle(STD_ERROR_HANDLE, file.into_raw_handle()) != 0;
        #[cfg(unix)]
        let replaced = libc::dup2(file.as_raw_fd(), 2) >= 0;
        replaced
    };
    if replaced {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_stderr_redirect_to_a_bad_path_fails_and_leaves_the_stream() {
        assert!(super::redirect_stderr(std::path::Path::new("/no/such/directory/at/all/here\0")).is_err());
    }

    use super::*;
    use crate::plat_core::sim::set_debug_handler;
    use std::sync::Mutex;

    #[test]
    fn message_lines() {
        assert_eq!(message_line(b"T", b"body", 0), b"T: body\n");
        assert_eq!(message_line(b"T", b"body", 0x10), b"error: T: body\n");
        assert_eq!(message_line(b"", b"", 0x1000), b": \n");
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
    fn fnv1a_golden() {
        assert_eq!(fnv1a(b""), 2_166_136_261);
        assert_eq!(fnv1a(b"a"), 0xe40c292c);
        assert_eq!(fnv1a(b"foobar"), 0xbf9cf968);
    }

    #[test]
    fn machine_id_content() {
        assert_eq!(machine_id_of(b"abc\n \r"), Some(fnv1a(b"abc")));
        assert_eq!(machine_id_of(b"\n"), None);
        assert_eq!(machine_id_of(b""), None);
        let long = vec![b'x'; 300];
        assert_eq!(machine_id_of(&long), Some(fnv1a(&long[..128])));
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
        let _guard = crate::plat_core::test_globals();
        SEEN.lock().unwrap().clear();
        set_debug_handler(Some(record_debug));
        debug_output(c"one");
        debug_output(c"");
        set_debug_handler(None);
        // no handler: the default path must not crash
        debug_output(c"to the debugger or stderr\n");
        assert_eq!(*SEEN.lock().unwrap(), vec![b"one".to_vec(), b"".to_vec()]);
    }

    #[test]
    fn system_facts() {
        let _ = system_language_id();
        assert!(machine_id().is_some(), "machine id found");
    }

    #[cfg(windows)]
    mod windows {
        use super::*;
        use crate::plat_core::sim::SIM_MODE;

        #[test]
        fn simulation_mode_writes_no_message_box() {
            let _guard = crate::plat_core::test_globals();
            SIM_MODE.set(1);
            // a real MessageBoxA would block the test run for ever; the simulation branch writes one line to stderr
            imp::show(c"title", c"text", 0x10);
            SIM_MODE.set(0);
        }

        #[test]
        fn single_instance_reports_a_second_copy() {
            let name = std::ffi::CString::new(format!("ee_plat_core_test_{}", std::process::id())).unwrap();
            assert!(single_instance(&name));
            assert!(!single_instance(&name));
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
            set_message_handler(Some(handler));
            imp::show(c"", c"x", 7);
            // the headless simulation never calls the handler (no box): the line goes to stderr
            crate::plat_core::sim::SIM_MODE.set(1);
            imp::show(c"title", c"text", 7);
            crate::plat_core::sim::SIM_MODE.set(0);
            set_message_handler(None);
            assert_eq!(CALLS.load(Ordering::SeqCst), 1);
        }

        #[test]
        fn single_instance_locks_a_file() {
            let _guard = crate::plat_core::test_globals();
            let name = std::ffi::CString::new(format!("ee_plat_core_test_{}", std::process::id())).unwrap();
            assert!(imp::single_instance(&name));
        }
    }
}
