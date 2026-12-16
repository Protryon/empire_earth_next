//! The op base's calls that need no C++ object, answered in Rust (net round 19): the clock (`WONTickCount`,
//! `time`), the CRT's random numbers (`rand`, `srand(time(NULL))`), an address resolved (`IPAddr::
//! SetWithDefaultPort`), the op's own file (the `FILE*` `RustServerOp::mFile` was: open, read, close), the files an
//! op measures (`stat`'s size, `WONFile`'s existence, size and modify time, the first character) and the web proxy
//! host (`HTTPGetOp::ReadProxyHostFile`, read once per process when the first HTTP get op is made). ServerOp.cpp's
//! `HostCall` answered these with one statement each; the game's ops are bound with [`ee_won_hostop_bind_native`]
//! (hostop.rs) and never send them to the C++ side. The drivers' stand-ins (bound with `ee_won_hostop_bind`) still
//! see every call, so the goldens of the ops' statements are unchanged; `won_serverop_test` compares these answers
//! with the original's (golden `golden_serverop.txt`).
//!
//! The file functions are the platform layer's (`PlatFOpen`: Windows-form paths and the CRT's text mode on every
//! system) and the CRT's stdio, as the C++ called them; `rand` and `srand` are the CRT's, so the sequence is the one
//! the game's other `rand` callers share.

use std::ffi::{c_void, CString};
use std::sync::Mutex;

use crate::cfile::{c_path, CFile};
use crate::hostop::Obj;
use crate::hostop::{
    Reply, EE_WON_HOST_FILE_CLOSE, EE_WON_HOST_FILE_FIRST_CHAR, EE_WON_HOST_FILE_OPEN, EE_WON_HOST_FILE_READ,
    EE_WON_HOST_FILE_SIZE, EE_WON_HOST_RAND, EE_WON_HOST_RESOLVE, EE_WON_HOST_SRAND, EE_WON_HOST_TICK,
};

static RNG_STATE: Mutex<u32> = Mutex::new(1);

fn lcg_srand(seed: u32) {
    *RNG_STATE.lock().unwrap_or_else(|e| e.into_inner()) = seed;
}

fn lcg_rand() -> i32 {
    let mut s = RNG_STATE.lock().unwrap_or_else(|e| e.into_inner());
    *s = s.wrapping_mul(214_013).wrapping_add(2_531_011);
    ((*s >> 16) & 0x7fff) as i32
}

/// `utime(path, {time, time})`: the file's access and modify times (the path as given; nothing when it fails).
pub(crate) fn set_file_time(path: &[u8], time: i64) {
    let end = path.iter().position(|&b| b == 0).unwrap_or(path.len());
    let Ok(name) = std::str::from_utf8(&path[..end]) else { return };
    let t = if time >= 0 {
        std::time::UNIX_EPOCH + std::time::Duration::from_secs(time as u64)
    } else {
        std::time::UNIX_EPOCH - std::time::Duration::from_secs(time.unsigned_abs())
    };
    if let Ok(f) = std::fs::OpenOptions::new().write(true).open(name) {
        let _ = f.set_times(std::fs::FileTimes::new().set_accessed(t).set_modified(t));
    }
}

/// `time(NULL)`.
fn now() -> i64 {
    match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
        Ok(d) => d.as_secs() as i64,
        Err(e) => -(e.duration().as_secs() as i64),
    }
}

fn num(n: i64) -> Option<Reply> {
    Some(Reply { obj: Obj::none(), num: n, addr: [0; 6], bytes: None })
}

fn bytes(b: Vec<u8>) -> Option<Reply> {
    Some(Reply { obj: Obj::none(), num: 0, addr: [0; 6], bytes: Some(b) })
}

/// `stat(path).st_size`, or -1 when it fails.
fn stat_size(path: &CString) -> i64 {
    #[cfg(windows)]
    {
        let Ok(s) = path.to_str() else { return -1 };
        match std::fs::metadata(s) {
            Ok(m) => m.len() as i64,
            Err(_) => -1,
        }
    }
    #[cfg(not(windows))]
    {
        use std::os::unix::ffi::OsStrExt;
        match std::fs::metadata(std::ffi::OsStr::from_bytes(path.as_bytes())) {
            Ok(m) => m.len() as i64,
            Err(_) => -1,
        }
    }
}

/// `ServerContext`'s generator (its `CopyAddresses`' shuffle): seeds on `true`, else returns next value.
pub(crate) fn crt_srand_and_rand(seed: bool) -> i32 {
    if seed {
        lcg_srand(now() as u32);
        0
    } else {
        lcg_rand()
    }
}

/// The first character of a text-mode open: -2 for no file, -1 for an empty one.
fn first_char(path: &[u8]) -> i64 {
    let Some(mut file) = CFile::open_bytes(path, c"r") else {
        return -2;
    };
    let c = file.getc();
    drop(file);
    if c < 0 {
        -1
    } else {
        i64::from(c)
    }
}

/// `WONAPICore`'s `mFileDirectory` (the core instance's; empty: none set, or no core).
static FILE_DIRECTORY: Mutex<Vec<u8>> = Mutex::new(Vec::new());
/// The data root, found once (`GetDefaultFileDirectory`'s static).
static DATA_ROOT: Mutex<Vec<u8>> = Mutex::new(Vec::new());

/// `WONAPICore::GetDefaultFileDirectory()`: the directory set on the core, else the data root (the original
/// returned "" there: files relative to the current directory, which is the game's data root; named explicitly
/// here, so every WON file has an absolute path).
pub fn file_directory() -> Vec<u8> {
    let d = FILE_DIRECTORY.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if !d.is_empty() {
        return d;
    }
    let mut root = DATA_ROOT.lock().unwrap_or_else(|e| e.into_inner());
    if root.is_empty() {
        let mut buf = [0u8; 1024];
        // SAFETY: the buffer and its size
        let n = unsafe { ee_base::plat_core::path::PlatPathGetDataRoot(buf.as_mut_ptr().cast(), buf.len() as u32) };
        if n != 0 {
            let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
            *root = buf[..end].to_vec();
        }
    }
    root.clone()
}

/// Set the WON file directory, or clear it on creation and teardown.
pub fn ee_won_api_set_file_directory(dir: &[u8]) {
    let mut d = dir.to_vec();
    if let Some(&last) = d.last() {
        if last != b'\\' && last != b'/' {
            d.push(b'/');
        }
    }
    *FILE_DIRECTORY.lock().unwrap_or_else(|e| e.into_inner()) = d;
}

/// `WONAPICore::GetDefaultFileDirectory()`'s bytes to `sink`.
///
/// # Safety
/// `sink` is valid with `context`.
pub unsafe fn ee_won_api_file_directory(sink: crate::ffi::EeWonByteSink, context: *mut c_void) {
    // SAFETY: the caller's sink
    unsafe { crate::ffi::give(sink, context, &file_directory()) };
}

/// The op's file (none: no file), closed when the op goes.
#[derive(Default)]
pub(crate) struct OpFile(Mutex<Option<CFile>>);

impl OpFile {
    fn file(&self) -> std::sync::MutexGuard<'_, Option<CFile>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn close(&self) {
        let f = self.file().take();
        drop(f);
    }
    fn open(&self, path: &[u8]) -> bool {
        self.close();
        let f = CFile::open_bytes(path, c"rb");
        let opened = f.is_some();
        *self.file() = f;
        opened
    }
    fn read(&self, length: i64) -> Vec<u8> {
        let mut file = self.file();
        let Some(f) = file.as_mut() else {
            return Vec::new();
        };
        let mut buf = vec![0u8; length.max(0) as usize];
        let n = f.read(&mut buf);
        buf.truncate(n);
        buf
    }
}

/// The answer to a call that needs no C++ object, or None for the C++ side's calls.
pub(crate) fn answer(file: &OpFile, code: i32, n: [i64; 2], data: &[u8]) -> Option<Reply> {
    match code {
        // `(DWORD)WONTickCount()` (real time, never scaled by the harness time factor)
        EE_WON_HOST_TICK => num(i64::from(crate::ops::tick())),
        EE_WON_HOST_RAND => num(i64::from(lcg_rand())),
        EE_WON_HOST_SRAND => {
            lcg_srand(now() as u32);
            num(0)
        }
        EE_WON_HOST_RESOLVE => {
            let mut a = crate::ipobj::EeWonIpAddr::default();
            let ok = a.set_with_default_port(data, n[0] as u16);
            let mut six = [0u8; 6];
            six[..2].copy_from_slice(&a.sa.mPort.to_ne_bytes());
            six[2..].copy_from_slice(&a.sa.mAddress.to_ne_bytes());
            Some(Reply { obj: Obj::none(), num: i64::from(ok), addr: six, bytes: None })
        }
        EE_WON_HOST_FILE_OPEN => num(i64::from(file.open(data))),
        EE_WON_HOST_FILE_READ => bytes(file.read(n[0])),
        EE_WON_HOST_FILE_CLOSE => {
            file.close();
            num(0)
        }
        EE_WON_HOST_FILE_SIZE => num(stat_size(&c_path(data))),
        EE_WON_HOST_FILE_FIRST_CHAR => num(first_char(data)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("ee_won_hostnative_{}_{name}", std::process::id()));
        let _ = std::fs::create_dir_all(&d);
        d
    }

    #[test]
    fn the_op_file_reads_binary_and_closes_on_reopen() {
        let d = scratch("file");
        let a = d.join("a.bin");
        std::fs::write(&a, b"ab\r\ncd").unwrap();
        let f = OpFile::default();
        assert!(answer(&f, EE_WON_HOST_FILE_READ, [4, 0], &[]).unwrap().bytes == Some(Vec::new()));
        let p = a.to_str().unwrap().as_bytes().to_vec();
        assert_eq!(answer(&f, EE_WON_HOST_FILE_OPEN, [0, 0], &p).unwrap().num, 1);
        assert_eq!(answer(&f, EE_WON_HOST_FILE_READ, [3, 0], &[]).unwrap().bytes.unwrap(), b"ab\r");
        assert_eq!(answer(&f, EE_WON_HOST_FILE_READ, [30, 0], &[]).unwrap().bytes.unwrap(), b"\ncd");
        assert_eq!(answer(&f, EE_WON_HOST_FILE_READ, [3, 0], &[]).unwrap().bytes.unwrap(), b"");
        assert_eq!(answer(&f, EE_WON_HOST_FILE_OPEN, [0, 0], b"no such file here").unwrap().num, 0);
        assert_eq!(answer(&f, EE_WON_HOST_FILE_READ, [3, 0], &[]).unwrap().bytes.unwrap(), b"");
        answer(&f, EE_WON_HOST_FILE_CLOSE, [0, 0], &[]);
        assert_eq!(answer(&f, EE_WON_HOST_FILE_SIZE, [0, 0], &p).unwrap().num, 6);
        assert_eq!(answer(&f, EE_WON_HOST_FILE_SIZE, [0, 0], b"no such file here").unwrap().num, -1);
        assert_eq!(answer(&f, EE_WON_HOST_FILE_FIRST_CHAR, [0, 0], &p).unwrap().num, i64::from(b'a'));
        assert_eq!(answer(&f, EE_WON_HOST_FILE_FIRST_CHAR, [0, 0], b"no such file here").unwrap().num, -2);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn addresses_resolve_without_the_cpp_side() {
        let f = OpFile::default();
        let r = answer(&f, EE_WON_HOST_RESOLVE, [80, 0], b"127.0.0.1:15101").unwrap();
        assert_eq!(r.num, 1);
        assert_eq!(r.addr, [0x3a, 0xfd, 127, 0, 0, 1]);
        let r = answer(&f, EE_WON_HOST_RESOLVE, [0x1234, 0], b"10.1.2.3").unwrap();
        assert_eq!(r.addr, [0x12, 0x34, 10, 1, 2, 3]);
        assert!(answer(&f, EE_WON_HOST_KILL_ALL_CODE, [0, 0], &[]).is_none());
    }

    const EE_WON_HOST_KILL_ALL_CODE: i32 = crate::hostop::EE_WON_HOST_KILL_ALL;

    #[test]
    fn rand_is_repeatable_for_same_seed() {
        let f = OpFile::default();
        lcg_srand(4242);
        let a = answer(&f, EE_WON_HOST_RAND, [0, 0], &[]).unwrap().num;
        lcg_srand(4242);
        assert_eq!(a, i64::from(lcg_rand()));
    }
}
