//! WON's files as the original's stdio read and wrote them: a game path opened as `fopen` opens it (ee_base
//! `game_file::Stream`: Windows-form paths and the CRT's text mode on every system), with stdio's end-of-file flag.
//! FileReader / FileWriter (file.rs), the op base's file (hostnative.rs), the auth files (authctx.rs, authlogin.rs),
//! the CD key file and the version file use [`CFile`].

use std::ffi::{c_int, c_void, CStr, CString};
use std::io::{Read, Seek, SeekFrom, Write};

use ee_base::plat_sys::game_file::Stream;

/// `fseek`'s origins.
pub const SEEK_SET: c_int = 0;
pub const SEEK_CUR: c_int = 1;
pub const SEEK_END: c_int = 2;

/// An open file with stdio's calls: dropping it closes it.
#[derive(Debug)]
pub struct CFile {
    stream: Stream,
    /// stdio's end-of-file flag: set by a read that reached the end, cleared by a seek
    eof: bool,
}

/// A C string of the bytes up to the first NUL (`std::string(data, len).c_str()`).
pub(crate) fn c_path(data: &[u8]) -> CString {
    let end = data.iter().position(|&b| b == 0).unwrap_or(data.len());
    // no NUL left in the slice
    CString::new(&data[..end]).unwrap_or_default()
}

impl CFile {
    /// `fopen(path, mode)`; None when it does not open.
    pub fn open(path: &CStr, mode: &CStr) -> Option<CFile> {
        Stream::open(path.to_bytes(), mode.to_bytes()).ok().map(|stream| CFile { stream, eof: false })
    }

    /// [`CFile::open`] of the path's bytes up to its first NUL.
    pub fn open_bytes(path: &[u8], mode: &CStr) -> Option<CFile> {
        CFile::open(&c_path(path), mode)
    }

    /// `fread(out, 1, out.len(), file)`: the count read.
    pub fn read(&mut self, out: &mut [u8]) -> usize {
        let mut done = 0;
        while done < out.len() {
            match self.stream.read(&mut out[done..]) {
                Ok(0) => {
                    self.eof = true;
                    break;
                }
                Ok(n) => done += n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
        done
    }

    /// `fwrite(data, 1, data.len(), file)`: the count written.
    pub fn write(&mut self, data: &[u8]) -> usize {
        let mut done = 0;
        while done < data.len() {
            match self.stream.write(&data[done..]) {
                Ok(0) => break,
                Ok(n) => done += n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
        done
    }

    /// `fgetc`: a byte, or -1 (EOF).
    pub fn getc(&mut self) -> c_int {
        let mut byte = [0u8; 1];
        if self.read(&mut byte) == 1 {
            c_int::from(byte[0])
        } else {
            -1
        }
    }

    /// `feof`.
    pub fn eof(&self) -> bool {
        self.eof
    }

    /// `ftell` (-1 when it fails).
    pub fn tell(&self) -> i32 {
        self.stream.position().map_or(-1, |p| p as i32)
    }

    /// `fseek(file, offset, origin)`: 0 on success.
    pub fn seek(&mut self, offset: i32, origin: c_int) -> c_int {
        let to = match origin {
            SEEK_SET if offset >= 0 => SeekFrom::Start(offset as u64),
            SEEK_CUR => SeekFrom::Current(i64::from(offset)),
            SEEK_END => SeekFrom::End(i64::from(offset)),
            _ => return -1,
        };
        match self.stream.seek(to) {
            Ok(_) => {
                self.eof = false;
                0
            }
            Err(_) => -1,
        }
    }

    /// `rewind`.
    pub fn rewind(&mut self) {
        self.seek(0, SEEK_SET);
    }

    /// `fclose`'s result (0, or -1 when the last writes did not reach the file).
    pub fn close(mut self) -> c_int {
        if self.stream.flush().is_ok() {
            0
        } else {
            -1
        }
    }

    /// The file, now the caller's (a receive op's target file crosses its hook table as one).
    pub(crate) fn into_raw(self) -> *mut c_void {
        Box::into_raw(Box::new(self)).cast()
    }

    /// The file a [`CFile::into_raw`] gave (none for null).
    ///
    /// # Safety
    /// `f` is null or came from [`CFile::into_raw`] and is not owned elsewhere any more.
    pub(crate) unsafe fn from_raw(f: *mut c_void) -> Option<CFile> {
        // SAFETY: the caller's contract: a box `into_raw` leaked
        (!f.is_null()).then(|| *unsafe { Box::from_raw(f.cast::<CFile>()) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stdio_calls_over_a_game_path() {
        let dir = std::env::temp_dir().join(format!("ee_cfile-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = CString::new(dir.join("f.txt").to_str().unwrap()).unwrap();
        let mut w = CFile::open(&path, c"wb").unwrap();
        assert_eq!(w.write(b"ab\r\ncd"), 6);
        assert_eq!(w.close(), 0);
        let mut r = CFile::open(&path, c"r").unwrap();
        let mut buf = [0u8; 16];
        assert_eq!(r.read(&mut buf), 5, "text mode: CR LF read as LF");
        assert_eq!(&buf[..5], b"ab\ncd");
        assert!(r.eof());
        assert_eq!(r.seek(1, SEEK_SET), 0);
        assert!(!r.eof());
        assert_eq!(r.getc(), c_int::from(b'b'));
        assert_eq!(r.tell(), 2);
        r.rewind();
        let raw = r.into_raw();
        // SAFETY: into_raw's file, taken back once
        let mut r = unsafe { CFile::from_raw(raw) }.unwrap();
        assert_eq!(r.getc(), c_int::from(b'a'));
        assert!(CFile::open(c"no such directory/none", c"rb").is_none());
        // closed before the directory goes: Windows does not delete a file another handle holds open
        drop(r);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
