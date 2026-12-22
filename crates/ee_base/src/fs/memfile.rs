//! `FSMemoryFile`: a file held in memory. Semantics pinned by `golden_fs.txt` (a dump of the C++ class):
//! - `buffer` is the C++ `mBuffer`; its length is the capacity (`mAllocatedLength`), `None` is a null `mBuffer`;
//! - `end`/`current` are `mEnd`/`mCurrent` as offsets (`mStart` was always `mBuffer`);
//! - reading never checks `mIsOpen`, writing does: a closed file keeps its data readable.

#![deny(unsafe_op_in_unsafe_fn)]

use crate::codec::compression;
use crate::ustring::UString;

use crate::fs::file::{FsFile, FsWrite, TextDecoding};
use std::ffi::CStr;

use crate::fs::error::{Error, Result};
use crate::fs::spec::{record_native, FileSpec, TempSpec};
use crate::plat_sys::game_file;

const COMPRESS_MINIMUM: usize = 12;
const OUTPUT_TOO_SMALL: i32 = compression::CODE_OUTPUT_TOO_SMALL;

pub struct MemoryBuffer {
    buffer: Option<Box<[u8]>>,
    end: usize,
    current: usize,
    block_size: usize,
    grow_by_doubling: bool,
    is_open: bool,
    text_decoding: TextDecoding,
}

impl MemoryBuffer {
    /// `FSMemoryFile(inBlockSize, inGrowByDoubling, inBlockCount)`: open, with `block * count` bytes of capacity.
    pub fn new(block_size: usize, grow_by_doubling: bool, block_count: usize) -> Self {
        let block_size = block_size.max(1);
        let mut file = MemoryBuffer {
            buffer: None,
            end: 0,
            current: 0,
            block_size,
            grow_by_doubling,
            is_open: false,
            text_decoding: TextDecoding::Auto,
        };
        if let Some(capacity) = block_size.checked_mul(block_count) {
            file.is_open = file.increase(capacity);
        }
        file
    }

    /// `FSMemoryFile(inData, inLength, inBlockSize, inGrowByDoubling)`: open at the start of `data`.
    pub fn over(data: Box<[u8]>, block_size: usize, grow_by_doubling: bool) -> Self {
        let end = data.len();
        MemoryBuffer {
            buffer: Some(data),
            end,
            current: 0,
            block_size: block_size.max(1),
            grow_by_doubling,
            is_open: true,
            text_decoding: TextDecoding::Auto,
        }
    }

    /// Once the save header has been read, the same mode applies to the
    /// remaining header fields and every payload loaded from this file.
    pub fn set_text_decoding(&mut self, mode: TextDecoding) {
        self.text_decoding = mode;
    }

    fn capacity(&self) -> usize {
        self.buffer.as_ref().map_or(0, |b| b.len())
    }

    /// `FSMemoryFile::IncreaseFileSize`: grows the capacity by `by`, keeping contents and position.
    fn increase(&mut self, by: usize) -> bool {
        let Some(capacity) = self.capacity().checked_add(by) else { return false };
        let mut bigger = Vec::new();
        if bigger.try_reserve_exact(capacity).is_err() {
            return false;
        }
        bigger.resize(capacity, 0);
        if let Some(old) = &self.buffer {
            bigger[..old.len()].copy_from_slice(old);
        }
        self.buffer = Some(bigger.into_boxed_slice());
        true
    }

    /// `GetData()`: `None` for a null buffer, which `Delete` leaves and a zero-length allocation is not.
    pub fn data(&self) -> Option<*const u8> {
        self.buffer.as_ref().map(|b| b.as_ptr())
    }

    pub fn contents(&self) -> &[u8] {
        match &self.buffer {
            Some(b) => &b[..self.end],
            None => &[],
        }
    }

    pub fn length(&self) -> usize {
        self.end
    }

    /// `GetPosition`: `-1` when closed or without a buffer.
    pub fn position(&self) -> i64 {
        if self.is_open && self.buffer.is_some() {
            self.current as i64
        } else {
            -1
        }
    }

    pub fn is_open(&self) -> bool {
        self.is_open
    }

    pub fn set_open(&mut self, open: bool) {
        self.is_open = open;
    }

    /// `Close`: `NotOpen` if it was closed; the data stays.
    pub fn close(&mut self) -> Result<()> {
        if !self.is_open {
            return Err(Error::NotOpen);
        }
        self.is_open = false;
        Ok(())
    }

    /// `Compact`: shrinks the buffer to the written length and rewinds.
    pub fn compact(&mut self) -> Result<()> {
        if !self.is_open {
            return Err(Error::NotOpen);
        }
        let Some(buffer) = &self.buffer else {
            return Err(Error::Failed);
        };
        if buffer.len() > self.end {
            self.buffer = Some(buffer[..self.end].to_vec().into_boxed_slice());
        }
        self.current = 0;
        Ok(())
    }

    /// `Compress`: only above 12 bytes; an incompressible result leaves the data and succeeds; closes the file on
    /// success. Returns the new length.
    pub fn compress(&mut self, level: u32) -> Result<u32> {
        self.compact()?;
        let length = self.length();
        if length <= COMPRESS_MINIMUM {
            let _ = self.close();
            return Ok(length as u32);
        }
        let mut output = vec![0u8; length];
        let (code, compressed) = compression::compress(self.contents(), &mut output, level);
        if code == compression::CODE_OK {
            output.truncate(compressed as usize);
            self.buffer = Some(output.into_boxed_slice());
            self.end = compressed as usize;
            self.current = 0;
            let _ = self.close();
            Ok(compressed)
        } else if code == OUTPUT_TOO_SMALL {
            let _ = self.close();
            Ok(length as u32)
        } else {
            Error::check(code).map(|()| 0)
        }
    }

    /// `Decompress`: in place when compressed (closing the file); an uncompressed file stays as it is and open.
    /// Returns the length.
    pub fn decompress(&mut self) -> Result<u32> {
        let length = self.length();
        let contents = self.contents();
        if !compression::is_compressed(contents) {
            return Ok(length as u32);
        }
        let (result, size) = compression::decompressed_size(contents);
        Error::check(result)?;
        let mut output = vec![0u8; size as usize];
        let (code, actual) = compression::decompress(contents, &mut output);
        Error::check(code)?;
        if actual != size {
            return Err(Error::Failed);
        }
        self.buffer = Some(output.into_boxed_slice());
        self.end = size as usize;
        self.current = 0;
        let _ = self.close();
        Ok(size)
    }

    /// `Delete`: frees the buffer, closes.
    pub fn delete(&mut self) {
        self.text_decoding = TextDecoding::Auto;
        self.buffer = None;
        self.current = 0;
        self.end = 0;
        self.is_open = false;
    }

    /// `Open(inAccess)`: rewinds, or allocates one block when there is no buffer.
    pub fn open(&mut self) -> Result<()> {
        if self.is_open {
            return Ok(());
        }
        if self.buffer.is_some() {
            self.is_open = true;
            self.rewind();
        } else {
            self.current = 0;
            self.end = 0;
            if !self.increase(self.block_size) {
                return Err(Error::Failed);
            }
            self.is_open = true;
        }
        Ok(())
    }

    /// The position back at the start.
    pub fn rewind(&mut self) {
        self.current = 0;
    }

    /// `Read`: all or nothing; how many bytes were read. `NotOpen` without a buffer.
    pub fn read(&mut self, out: &mut [u8]) -> Result<usize> {
        let Some(buffer) = &self.buffer else {
            return Err(Error::NotOpen);
        };
        if u32::try_from(out.len()).is_err() {
            return Err(Error::Failed);
        }
        if out.len() <= self.end.saturating_sub(self.current) {
            out.copy_from_slice(&buffer[self.current..self.current + out.len()]);
            self.current += out.len();
            Ok(out.len())
        } else {
            Err(Error::EndOfFile)
        }
    }

    /// `Write`: `NotOpen` when closed or without a buffer; grows by a block or by doubling. How many bytes were
    /// written (all of them).
    pub fn write(&mut self, data: &[u8]) -> Result<usize> {
        if !self.is_open || self.buffer.is_none() {
            return Err(Error::NotOpen);
        }
        let Some(end) = self.current.checked_add(data.len()).filter(|&n| u32::try_from(n).is_ok()) else {
            return Err(Error::Failed);
        };
        if end > self.capacity() {
            let increase = if self.grow_by_doubling {
                if self.capacity() < data.len() {
                    data.len() * 2
                } else {
                    self.capacity()
                }
            } else if self.block_size < data.len() {
                self.block_size + data.len()
            } else {
                self.block_size
            };
            if !self.increase(increase) {
                return Err(Error::Failed);
            }
        }
        let buffer = self.buffer.as_mut().expect("checked above");
        buffer[self.current..end].copy_from_slice(data);
        self.current = end;
        self.end = self.end.max(self.current);
        Ok(data.len())
    }

    /// `SetPosition(inOffset, inOrigin, ...)`.
    pub fn set_position(&mut self, offset: i64, origin: u32) -> Result<()> {
        let Ok(offset) = usize::try_from(offset) else { return Err(Error::BeyondEnd) };
        let fits = match origin {
            ORIGIN_CURRENT => offset <= self.end.saturating_sub(self.current),
            ORIGIN_END | ORIGIN_BEGIN => offset <= self.end,
            _ => return Err(Error::Failed),
        };
        if !fits {
            return Err(Error::BeyondEnd);
        }
        self.current = match origin {
            ORIGIN_CURRENT => self.current + offset,
            ORIGIN_END => self.end - offset,
            _ => offset,
        };
        Ok(())
    }

    /// `Load(inFile, inLength)`: replaces the contents with `length` bytes of `file`; leaves the file empty and closed
    /// on failure.
    pub fn load(&mut self, file: &mut dyn FsFile, length: usize) -> Result<()> {
        if self.buffer.is_some() {
            self.delete();
        }
        if u32::try_from(length).is_err() {
            return Err(Error::Failed);
        }
        // Grow only as data arrives. A large length prefix on a truncated
        // stream must not reserve the entire claimed payload up front.
        let mut data = Vec::new();
        loop {
            let start = data.len();
            let n = (length - start).min(64 * 1024);
            if data.try_reserve(n).is_err() {
                return Err(Error::Failed);
            }
            data.resize(start + n, 0);
            if file.read_bytes(&mut data[start..])? != n {
                return Err(Error::EndOfFile);
            }
            if data.len() == length {
                break;
            }
        }
        self.buffer = Some(data.into_boxed_slice());
        self.text_decoding = file.text_decoding();
        self.current = 0;
        self.end = length;
        self.is_open = true;
        Ok(())
    }

    /// `Load(inFile)`: a dword length, then those bytes.
    pub fn load_prefixed(&mut self, file: &mut dyn FsFile) -> Result<()> {
        let length = file.read_u32()?;
        self.load(file, length as usize)
    }

    /// Save exactly the requested prefix of the written contents.
    pub fn save(&self, file: &mut dyn FsWrite, length: usize) -> Result<()> {
        let Some(bytes) = self.contents().get(..length) else { return Err(Error::BeyondEnd) };
        if u32::try_from(length).is_err() {
            return Err(Error::Failed);
        }
        if file.write_bytes(bytes)? != length {
            return Err(Error::Failed);
        }
        Ok(())
    }

    /// `Save(outFile)`: compacts, then a dword length (its write result ignored, as C++) and the data.
    pub fn save_prefixed(&mut self, file: &mut dyn FsWrite) -> Result<()> {
        let _ = self.compact();
        let length = self.length();
        let Ok(count) = u32::try_from(length) else { return Err(Error::Failed) };
        let _ = file.write_u32(count);
        self.save(file, length)
    }
}

const ORIGIN_BEGIN: u32 = 0;
const ORIGIN_END: u32 = 1;
const ORIGIN_CURRENT: u32 = 2;

// Lets a memory file be the source or target of another (the C++ scenarios do exactly that through `FSFile&`).
impl FsFile for MemoryBuffer {
    fn text_decoding(&self) -> TextDecoding {
        self.text_decoding
    }

    fn read_bytes(&mut self, out: &mut [u8]) -> Result<usize> {
        self.read(out)
    }
}

impl FsWrite for MemoryBuffer {
    fn write_bytes(&mut self, data: &[u8]) -> Result<usize> {
        self.write(data)
    }
}

// ---- FSMemoryFile's disk copies

impl MemoryBuffer {
    /// `FSMemoryFile::Close`: the memory file closed; an `FOpen` stream (in `spec`) closed and its temporary file
    /// deleted.
    pub(super) fn close_disk(&mut self, spec: &mut FileSpec, temporary: &UString) -> Result<()> {
        let result = self.close();
        if !spec.has_stream() {
            return result;
        }
        let _ = spec.close();
        if temporary.length() > 0 {
            let _ = game_file::delete_file(temporary.as_cstr().to_bytes());
        }
        result
    }

    /// `FSMemoryFile::Copy(inDestination, inFailIfExists, ...)`: the contents written to a disk file;
    /// `AlreadyExists` when asked to fail on an existing file, `Native` when it cannot be created. The position is
    /// reset.
    pub fn copy_to_disk(&mut self, destination: &CStr, fail_if_exists: bool) -> Result<()> {
        let destination = destination.to_bytes();
        let result = if fail_if_exists && TempSpec::stream(destination, b"r").is_ok() {
            Err(Error::AlreadyExists)
        } else if let Ok(mut output) = TempSpec::stream(destination, b"wb") {
            self.write_contents(&mut output.0)
        } else {
            Err(Error::Native)
        };
        self.rewind();
        result
    }

    /// Both disk copies return the legacy Compact status and rewind on success.
    fn write_contents(&mut self, output: &mut FileSpec) -> Result<()> {
        self.compact()?;
        output.write_stream(self.contents());
        Ok(())
    }

    /// `FSMemoryFile::FOpen(inMode)`: the contents copied to a new temporary file (`EE_` in the temporary
    /// directory), reopened with `mode` into `spec` (its name in `temporary`); `Native` (the platform's error
    /// recorded) when that fails. The memory file is open while the stream is.
    pub(super) fn fopen_disk(&mut self, mode: &CStr, spec: &mut FileSpec, temporary: &mut UString) -> Result<()> {
        // Reopening replaces both the stream and its backing file. Release
        // the previous pair while the old file name is still available.
        if spec.has_stream() {
            let _ = self.close_disk(spec, temporary);
        }
        self.set_open(true);
        let name =
            match game_file::temp_directory().and_then(|directory| game_file::create_temp_file(&directory, b"EE_")) {
                Ok(name) => name,
                Err(e) => {
                    self.set_open(false);
                    record_native(&e);
                    return Err(Error::Native);
                }
            };
        temporary.assign_bytes(&name);
        let opened = TempSpec::stream(&name, b"w+b").and_then(|mut output| {
            let result = self.write_contents(&mut output.0);
            if result.is_ok() {
                // The original left the position at the end after copying.
                self.current = self.end;
            }
            drop(output);
            spec.open_stream(&name, mode.to_bytes()).map(|()| result)
        });
        match opened {
            Ok(result) => result,
            Err(e) => {
                let _ = game_file::delete_file(&name);
                temporary.clear();
                self.set_open(false);
                record_native(&e);
                Err(Error::Native)
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::fs::error::status_code;
    use crate::fs::file::tests::ScriptFile;
    use std::ffi::CString;

    #[test]
    fn a_zero_block_size_is_one() {
        let file = MemoryBuffer::new(0, false, 1);
        assert_eq!(file.capacity(), 1);
    }

    #[test]
    fn delete_nulls_the_data() {
        let mut file = MemoryBuffer::new(8, true, 1);
        let _ = file.write(b"ab");
        assert!(file.data().is_some());
        file.delete();
        assert_eq!(file.data(), None);
        assert_eq!(file.position(), -1);
        assert_eq!(file.read(&mut [0; 1]), Err(Error::NotOpen));
    }

    #[test]
    fn impossible_capacity_does_not_wrap_or_discard_old_data() {
        let mut file = MemoryBuffer::new(usize::MAX, false, 2);
        assert!(!file.is_open());
        assert_eq!(file.open(), Err(Error::Failed));
        let mut file = MemoryBuffer::over(Box::new([1, 2]), usize::MAX, false);
        assert_eq!(file.write(&[3; 4]), Err(Error::Failed));
        assert_eq!(file.contents(), &[1, 2]);
        assert_eq!(file.position(), 0);
    }

    #[test]
    fn write_grows_by_doubling_and_by_blocks() {
        let mut file = MemoryBuffer::new(8, true, 1);
        let _ = file.write(&[1; 4]);
        let _ = file.write(&[2; 8]);
        assert_eq!(file.capacity(), 16);
        let mut file = MemoryBuffer::new(4, false, 1);
        let _ = file.write(&[1; 3]);
        let _ = file.write(&[2; 2]); // 5 > 4: capacity grows by one block
        assert_eq!(file.capacity(), 8);
        let _ = file.write(&[3; 10]); // a write above the block size grows by block + length
        assert_eq!(file.capacity(), 22);
        assert_eq!(file.length(), 15);
    }

    #[test]
    fn writing_while_positioned_keeps_the_rest_and_end() {
        let mut file = MemoryBuffer::new(8, true, 1);
        let _ = file.write(&[1, 2, 3, 4]);
        let _ = file.set_position(1, ORIGIN_BEGIN);
        let _ = file.write(&[9]);
        assert_eq!(file.length(), 4);
        assert_eq!(file.contents(), &[1, 9, 3, 4]);
    }

    #[test]
    fn set_position_edges_and_origins() {
        let mut file = MemoryBuffer::new(8, true, 1);
        let _ = file.write(&[1, 2, 3, 4]);
        assert_eq!(file.set_position(-1, ORIGIN_BEGIN), Err(Error::BeyondEnd));
        assert_eq!(file.set_position(5, ORIGIN_BEGIN), Err(Error::BeyondEnd));
        assert_eq!(file.set_position(1, ORIGIN_END), Ok(()));
        assert_eq!(file.position(), 3);
        assert_eq!(file.set_position(1, ORIGIN_CURRENT), Ok(()));
        assert_eq!(file.set_position(1, ORIGIN_CURRENT), Err(Error::BeyondEnd));
        assert_eq!(file.set_position(0, 3), Err(Error::Failed));
    }

    #[test]
    fn open_closed_file_with_data_rewinds() {
        let mut file = MemoryBuffer::new(8, true, 1);
        let _ = file.write(&[1, 2]);
        let _ = file.close();
        assert_eq!(file.close(), Err(Error::NotOpen));
        assert_eq!(file.write(&[3]), Err(Error::NotOpen));
        assert_eq!(file.open(), Ok(()));
        assert_eq!(file.position(), 0);
        assert_eq!(file.length(), 2);
    }

    #[test]
    fn load_error_empties_and_closes_the_file() {
        let mut file = MemoryBuffer::new(8, true, 1);
        let _ = file.write(&[1, 2, 3]);
        let mut source = ScriptFile::with(vec![1]);
        assert_eq!(file.load(&mut source, 4), Err(Error::EndOfFile));
        assert!(file.data().is_none());
        assert!(!file.is_open());
    }

    #[test]
    fn incomplete_reads_do_not_publish_partially_initialized_contents() {
        let mut file = MemoryBuffer::new(8, true, 1);
        let mut source = ScriptFile::with(vec![1, 2]);
        source.short_reads = true;
        assert_eq!(file.load(&mut source, u32::MAX as usize), Err(Error::EndOfFile));
        assert_eq!(source.pos, 2);
        assert!(file.data().is_none());
        assert!(!file.is_open());
        let contents = vec![42; 65_537];
        let mut source = ScriptFile::with(contents.clone());
        assert_eq!(file.load(&mut source, contents.len()), Ok(()));
        assert_eq!(file.contents(), contents);
    }

    #[test]
    fn save_checks_the_written_boundary_and_the_output_count() {
        struct Short;
        impl FsWrite for Short {
            fn write_bytes(&mut self, bytes: &[u8]) -> Result<usize> {
                assert_eq!(bytes, b"abc");
                Ok(2)
            }
        }
        let mut file = MemoryBuffer::new(16, true, 1);
        assert_eq!(file.write(b"abc"), Ok(3));
        assert_eq!(file.save(&mut Short, 4), Err(Error::BeyondEnd));
        assert_eq!(file.save(&mut Short, 3), Err(Error::Failed));
    }

    #[test]
    fn save_prefixed_writes_length_then_data_ignoring_the_length_result() {
        let mut file = MemoryBuffer::new(8, true, 1);
        let _ = file.write(&[5, 6]);
        let mut target = ScriptFile::failing_at(0);
        // the length write fails, the data write is still done and its result returned
        assert_eq!(file.save_prefixed(&mut target), Ok(()));
        assert_eq!(target.data, vec![5, 6]);
    }

    #[test]
    fn compress_short_and_compressible_cases() {
        let mut short = MemoryBuffer::new(8, true, 1);
        let _ = short.write(&[1; 12]);
        assert_eq!(short.compress(0x1000), Ok(12));
        assert!(!short.is_open());
        let mut long = MemoryBuffer::new(8, true, 1);
        let _ = long.write(&[7; 1000]);
        let length = long.compress(0x1000).unwrap();
        assert!(length < 1000 && compression::is_compressed(long.contents()));
        assert!(!long.is_open());
        assert_eq!(long.open(), Ok(()));
        assert_eq!(long.decompress(), Ok(1000));
        assert_eq!(long.contents(), &[7; 1000][..]);
    }

    #[test]
    fn decompress_of_plain_data_stays_open_and_unmoved() {
        let mut file = MemoryBuffer::new(8, true, 1);
        let _ = file.write(&[1, 2, 3]);
        let _ = file.set_position(2, ORIGIN_BEGIN);
        assert_eq!(file.decompress(), Ok(3));
        assert_eq!(file.position(), 2);
        assert!(file.is_open());
    }

    /// The interpreter of `golden_fs.txt`'s "mem" lines (the C++ driver has its twin).
    pub(crate) fn run_scenario(ops: &str) -> String {
        let t: Vec<&str> = ops.split_whitespace().collect();
        let mut f: Option<MemoryBuffer> = None;
        let mut o = MemoryBuffer::new(16, true, 1);
        let mut r = String::new();
        let mut i = 0;
        let hex = |s: &str| -> Vec<u8> {
            (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
        };
        let hexs = |d: &[u8]| d.iter().map(|b| format!("{b:02x}")).collect::<String>();
        let num = |s: &str| -> usize {
            if let Some(h) = s.strip_prefix("0x") {
                usize::from_str_radix(h, 16).unwrap()
            } else {
                s.parse().unwrap()
            }
        };
        while i < t.len() {
            let c = t[i];
            i += 1;
            let item = match c {
                "new" => {
                    f = Some(MemoryBuffer::new(num(t[i]), num(t[i + 1]) != 0, num(t[i + 2])));
                    i += 3;
                    "new".to_string()
                }
                "adopt" => {
                    let v = hex(t[i]);
                    f = Some(MemoryBuffer::over(v.into_boxed_slice(), num(t[i + 1]), num(t[i + 2]) != 0));
                    i += 3;
                    "adopt".to_string()
                }
                "w" => {
                    let v = hex(t[i]);
                    i += 1;
                    let written = f.as_mut().unwrap().write(&v);
                    format!("w={}:{}", status_code(&written), written.unwrap_or(0))
                }
                "wf" | "wu32" | "wu16" | "wu8" | "wd" | "wb" => {
                    let bytes: Vec<u8> = match c {
                        "wf" => (t[i].parse::<f32>().unwrap()).to_le_bytes().to_vec(),
                        "wu32" => (num(t[i]) as u32).to_le_bytes().to_vec(),
                        "wu16" => (num(t[i]) as u16).to_le_bytes().to_vec(),
                        "wu8" => vec![num(t[i]) as u8],
                        "wd" => (t[i].parse::<f64>().unwrap()).to_le_bytes().to_vec(),
                        _ => vec![(num(t[i]) != 0) as u8],
                    };
                    i += 1;
                    let res = status_code(&f.as_mut().unwrap().write(&bytes));
                    format!("{c}={res}")
                }
                "r" => {
                    let n = num(t[i]);
                    i += 1;
                    let mut b = vec![0u8; n + 1];
                    let got = f.as_mut().unwrap().read(&mut b[..n]);
                    let res = status_code(&got);
                    // the C++ left `outRead` (123) untouched without a buffer
                    let g = match got {
                        Ok(n) => n,
                        Err(Error::NotOpen) => 123,
                        Err(_) => 0,
                    };
                    let shown = if g as usize <= n { g as usize } else { 0 };
                    format!("r={res}:{g}:{}", hexs(&b[..shown]))
                }
                "ru32" | "ru16" | "ru8" | "rf" | "rd" | "rb" => {
                    let width = match c {
                        "ru32" | "rf" => 4,
                        "ru16" => 2,
                        "ru8" | "rb" => 1,
                        _ => 8,
                    };
                    let mut b = [0u8; 8];
                    let res = status_code(&f.as_mut().unwrap().read(&mut b[..width]));
                    match c {
                        "ru32" => format!("ru32={res}:{}", u32::from_le_bytes(b[..4].try_into().unwrap())),
                        "ru16" => format!("ru16={res}:{}", u16::from_le_bytes(b[..2].try_into().unwrap())),
                        "ru8" => format!("ru8={res}:{}", b[0]),
                        "rb" => format!("rb={res}:{}", (b[0] != 0) as u32),
                        "rf" => format!("rf={res}:{:08x}", u32::from_le_bytes(b[..4].try_into().unwrap())),
                        _ => format!("rd={res}:{:016x}", u64::from_le_bytes(b[..8].try_into().unwrap())),
                    }
                }
                "sp" => {
                    let off: i64 = t[i].parse().unwrap();
                    let org = num(t[i + 1]) as u32;
                    i += 2;
                    format!("sp={}", status_code(&f.as_mut().unwrap().set_position(off, org)))
                }
                "len" => format!("len={}", f.as_ref().unwrap().length()),
                "pos" => format!("pos={}", f.as_ref().unwrap().position()),
                "close" => format!("close={}", status_code(&f.as_mut().unwrap().close())),
                "open" => {
                    i += 1;
                    format!("open={}", status_code(&f.as_mut().unwrap().open()))
                }
                "compact" => format!("compact={}", status_code(&f.as_mut().unwrap().compact())),
                "comp" => {
                    let lv = num(t[i]);
                    i += 1;
                    let n = f.as_mut().unwrap().compress(lv as u32);
                    format!("comp={}:{}", status_code(&n), n.unwrap_or(0))
                }
                "decomp" => {
                    let n = f.as_mut().unwrap().decompress();
                    format!("decomp={}:{}", status_code(&n), n.unwrap_or(0))
                }
                "del" => {
                    f.as_mut().unwrap().delete();
                    "del=0".to_string()
                }
                "data" => {
                    let m = f.as_ref().unwrap();
                    format!("data={}", if m.data().is_some() { hexs(m.contents()) } else { "null".to_string() })
                }
                "free" => {
                    f = None;
                    "free".to_string()
                }
                "osp" => {
                    o.rewind();
                    "osp".to_string()
                }
                "save" => {
                    let res = status_code(&f.as_mut().unwrap().save_prefixed(&mut o));
                    format!("save={res}:{}", hexs(o.contents()))
                }
                "saven" => {
                    let n = num(t[i]);
                    i += 1;
                    let res = status_code(&f.as_ref().unwrap().save(&mut o, n));
                    format!("saven={res}:{}", hexs(o.contents()))
                }
                "load" => format!("load={}", status_code(&f.as_mut().unwrap().load_prefixed(&mut o))),
                "loadn" => {
                    let n = num(t[i]);
                    i += 1;
                    format!("loadn={}", status_code(&f.as_mut().unwrap().load(&mut o, n)))
                }
                "ow" => {
                    let v = hex(t[i]);
                    i += 1;
                    o.rewind();
                    let _ = o.write(&v);
                    "ow".to_string()
                }
                other => panic!("bad op {other}"),
            };
            r.push_str(&item);
            r.push(' ');
        }
        r
    }

    #[test]
    fn golden_scenarios_equal_the_cpp_class() {
        let golden = include_str!("golden_fs.txt");
        let mut n = 0;
        for line in golden.lines() {
            let fields: Vec<&str> = line.split('\t').collect();
            if fields[0] != "mem" {
                continue;
            }
            n += 1;
            assert_eq!(run_scenario(fields[2]).trim_end(), fields[3].trim_end(), "scenario {}", fields[1]);
        }
        assert_eq!(n, 20);
    }

    #[test]
    fn reopening_removes_the_previous_temporary_file() {
        let mut file = MemoryBuffer::new(8, true, 1);
        let mut temporary = crate::ustring::UString::with_capacity(16);
        let mut spec = TempSpec::new();
        assert_eq!(file.write(b"first"), Ok(5));
        assert_eq!(file.fopen_disk(c"rb", &mut spec.0, &mut temporary), Ok(()));
        let previous = temporary.bytes().to_vec();
        assert_eq!(file.write(b" copy"), Ok(5));
        assert_eq!(file.fopen_disk(c"rb", &mut spec.0, &mut temporary), Ok(()));
        if previous != temporary.bytes() {
            assert!(!crate::plat_sys::game_file::exists(&previous));
        }
        assert_eq!(spec.0.read_stream(), b"first copy");
        assert_eq!(file.close_disk(&mut spec.0, &temporary), Ok(()));
        assert_eq!(file.close_disk(&mut spec.0, &temporary), Err(Error::NotOpen));
        assert!(!crate::plat_sys::game_file::exists(temporary.bytes()));
    }

    #[test]
    fn a_memory_file_is_copied_to_disk_and_opened_as_a_stream() {
        let mut file = MemoryBuffer::new(8, true, 1);
        let dir = std::env::temp_dir().join(format!("ee_fs_mem_disk_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = CString::new(dir.join("copy.bin").to_str().unwrap()).unwrap();
        let _ = file.write(b"hello");
        assert_eq!(file.copy_to_disk(&path, false), Ok(()));
        assert_eq!(std::fs::read(dir.join("copy.bin")).unwrap(), b"hello");
        assert_eq!(file.copy_to_disk(&path, true), Err(Error::AlreadyExists));
        assert_eq!(file.position(), 0);
        let empty = UString::unallocated();
        assert_eq!(
            crate::fs::spec::read_text_file(&empty, &empty, path.as_bytes()).as_deref(),
            Some(b"hello".as_slice())
        );
        // a temporary copy reopened for reading, then closed and deleted
        let mut temporary = crate::ustring::UString::with_capacity(16);
        let mut spec = TempSpec::new();
        assert_eq!(file.fopen_disk(c"rb", &mut spec.0, &mut temporary), Ok(()));
        assert!(spec.0.is_open);
        assert_eq!(spec.0.read_stream(), b"hello");
        assert_eq!(file.position(), 5);
        let raw = String::from_utf8_lossy(temporary.bytes()).into_owned();
        let name = std::path::PathBuf::from(if cfg!(windows) {
            raw
        } else {
            raw.strip_prefix("C:").unwrap_or(&raw).replace('\\', "/")
        });
        assert_eq!(std::fs::read(&name).unwrap(), b"hello");
        assert_eq!(file.close_disk(&mut spec.0, &temporary), Ok(()));
        assert!(!spec.0.is_open);
        assert!(!spec.0.has_stream());
        assert!(!name.exists());
        crate::plat_core::test_remove_dir(&dir);
    }
}
