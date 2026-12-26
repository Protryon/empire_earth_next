//! The `FSFile` seam: `FSMemoryFile`, `FSChunk`, `FSArchive` and the save and load code read and write files through
//! these traits ([`crate::fs::GameFile`] at runtime, or a test double in unit tests).

use crate::fs::error::{Error, Result};

/// Save versions before 0.255 store Windows-1252 even when a byte sequence
/// happens to be valid UTF-8. Other files fall back only on invalid UTF-8.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextDecoding {
    #[default]
    Auto,
    Windows1252,
}

/// What `FSMemoryFile`/`FSChunk`/`FSArchive` do with a file. The values are little-endian dwords and raw bytes.
pub trait FsFile {
    fn text_decoding(&self) -> TextDecoding {
        TextDecoding::Auto
    }

    /// Reads up to `out.len()` bytes; how many were read.
    fn read_bytes(&mut self, out: &mut [u8]) -> Result<usize>;
    /// Reads up to `out.len()` bytes as text (`Read(char*, ...)`; the byte read unless the file tells them apart).
    fn read_text(&mut self, out: &mut [u8]) -> Result<usize> {
        self.read_bytes(out)
    }

    /// Whether the file is open (`GetIsOpen()`); a stream that has no closed state is always open.
    fn is_open(&self) -> bool {
        true
    }

    /// How many bytes are left to read, where that is known: a count that needs more of them is wrong.
    fn bytes_left(&self) -> Option<usize> {
        None
    }

    /// Reads a scalar's bytes (`FSFile::ReadBytes`): a short read is a failure. A failed read may have written part
    /// of `out`.
    fn read_value(&mut self, out: &mut [u8]) -> Result<()> {
        if self.read_bytes(out)? != out.len() {
            return Err(Error::Failed);
        }
        Ok(())
    }

    /// `Read(uint32_t&)`.
    fn read_u32(&mut self) -> Result<u32> {
        let mut bytes = [0; 4];
        self.read_value(&mut bytes)?;
        Ok(u32::from_le_bytes(bytes))
    }

    /// `Read(int32_t&)`.
    fn read_i32(&mut self) -> Result<i32> {
        let mut bytes = [0; 4];
        self.read_value(&mut bytes)?;
        Ok(i32::from_le_bytes(bytes))
    }

    /// `Read(float&)`.
    fn read_f32(&mut self) -> Result<f32> {
        let mut bytes = [0; 4];
        self.read_value(&mut bytes)?;
        Ok(f32::from_le_bytes(bytes))
    }

    /// `Read(unsigned char&)`.
    fn read_u8(&mut self) -> Result<u8> {
        let mut bytes = [0; 1];
        self.read_value(&mut bytes)?;
        Ok(bytes[0])
    }

    /// `Read(unsigned short&)`.
    fn read_u16(&mut self) -> Result<u16> {
        let mut bytes = [0; 2];
        self.read_value(&mut bytes)?;
        Ok(u16::from_le_bytes(bytes))
    }

    /// `Read(bool&)`: any non-zero byte is true.
    fn read_bool(&mut self) -> Result<bool> {
        Ok(self.read_u8()? != 0)
    }
}

/// Reads the `length` bytes a file claims to have into `out`, which is emptied first and grows only as they arrive: a
/// length from a damaged file must not reserve memory for bytes that are not there. At least one read, also of
/// nothing. `read` is the file's byte or text read; `short` the error of a file that ends before.
#[cfg(not(target_os = "unknown"))]
pub(crate) fn read_claimed(
    out: &mut Vec<u8>,
    length: usize,
    short: Error,
    mut read: impl FnMut(&mut [u8]) -> Result<usize>,
) -> Result<()> {
    const STEP: usize = 64 * 1024;
    out.clear();
    loop {
        let start = out.len();
        let n = (length - start).min(STEP);
        out.try_reserve(n).map_err(|_| Error::Failed)?;
        out.resize(start + n, 0);
        if read(&mut out[start..])? != n {
            return Err(short);
        }
        if out.len() == length {
            return Ok(());
        }
    }
}

/// The writing half of `FsFile`.
pub trait FsWrite {
    /// Writes the bytes; how many were written.
    fn write_bytes(&mut self, data: &[u8]) -> Result<usize>;
    /// Writes the bytes as text (`Write(const char*, ...)`; the byte write unless the file tells them apart).
    fn write_text(&mut self, data: &[u8]) -> Result<usize> {
        self.write_bytes(data)
    }

    /// Writes a scalar's bytes (`FSFile::WriteBytes`).
    fn write_value(&mut self, data: &[u8]) -> Result<()> {
        self.write_bytes(data).map(drop)
    }

    /// `Write(const uint32_t&)`.
    fn write_u32(&mut self, value: u32) -> Result<()> {
        self.write_value(&value.to_le_bytes())
    }

    /// `Write(const int32_t&)`.
    fn write_i32(&mut self, value: i32) -> Result<()> {
        self.write_value(&value.to_le_bytes())
    }

    /// `Write(const float&)`.
    fn write_f32(&mut self, value: f32) -> Result<()> {
        self.write_value(&value.to_le_bytes())
    }

    /// `Write(const unsigned char&)`.
    fn write_u8(&mut self, value: u8) -> Result<()> {
        self.write_value(&[value])
    }

    /// `Write(const unsigned short&)`.
    fn write_u16(&mut self, value: u16) -> Result<()> {
        self.write_value(&value.to_le_bytes())
    }

    /// `Write(const bool&)`.
    fn write_bool(&mut self, value: bool) -> Result<()> {
        self.write_value(&[u8::from(value)])
    }
}

/// A borrowed file is the file (every call forwarded, so its own rules hold).
impl<T: FsFile + ?Sized> FsFile for &mut T {
    fn text_decoding(&self) -> TextDecoding {
        (**self).text_decoding()
    }
    fn read_bytes(&mut self, out: &mut [u8]) -> Result<usize> {
        (**self).read_bytes(out)
    }
    fn read_text(&mut self, out: &mut [u8]) -> Result<usize> {
        (**self).read_text(out)
    }
    fn is_open(&self) -> bool {
        (**self).is_open()
    }
    fn bytes_left(&self) -> Option<usize> {
        (**self).bytes_left()
    }
    fn read_value(&mut self, out: &mut [u8]) -> Result<()> {
        (**self).read_value(out)
    }
}

impl<T: FsWrite + ?Sized> FsWrite for &mut T {
    fn write_bytes(&mut self, data: &[u8]) -> Result<usize> {
        (**self).write_bytes(data)
    }
    fn write_text(&mut self, data: &[u8]) -> Result<usize> {
        (**self).write_text(data)
    }
    fn write_value(&mut self, data: &[u8]) -> Result<()> {
        (**self).write_value(data)
    }
}

/// A file the save and load code both reads and writes: [`crate::fs::GameFile`] or a test double.
pub trait FileIo: FsFile + FsWrite {}

impl<T: FsFile + FsWrite + ?Sized> FileIo for T {}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A file over a byte vector with scripted failures, for the error paths.
    #[derive(Default)]
    pub(crate) struct ScriptFile {
        pub(crate) data: Vec<u8>,
        pub(crate) pos: usize,
        pub(crate) fail_at_op: Option<usize>,
        pub(crate) ops: usize,
        pub(crate) short_reads: bool,
    }
    impl ScriptFile {
        pub(crate) fn with(data: Vec<u8>) -> Self {
            ScriptFile { data, ..Default::default() }
        }
        pub(crate) fn failing_at(op: usize) -> Self {
            ScriptFile { fail_at_op: Some(op), ..Default::default() }
        }
        fn fail(&mut self) -> bool {
            let n = self.ops;
            self.ops += 1;
            Some(n) == self.fail_at_op
        }
    }
    impl FsFile for ScriptFile {
        fn read_bytes(&mut self, out: &mut [u8]) -> Result<usize> {
            if self.fail() {
                return Err(Error::Failed);
            }
            let n = (self.data.len() - self.pos).min(out.len());
            if n < out.len() && !self.short_reads {
                return Err(Error::EndOfFile);
            }
            out[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
            self.pos += n;
            Ok(n)
        }
    }
    impl FsWrite for ScriptFile {
        fn write_bytes(&mut self, data: &[u8]) -> Result<usize> {
            if self.fail() {
                return Err(Error::Failed);
            }
            self.data.extend_from_slice(data);
            Ok(data.len())
        }
    }

    #[test]
    fn script_file_reads_writes_and_fails() {
        let mut f = ScriptFile::default();
        assert_eq!(f.write_u32(5), Ok(()));
        assert_eq!(f.write_bytes(b"ab"), Ok(2));
        f.pos = 0;
        assert_eq!(f.read_u32(), Ok(5));
        let mut buf = [0u8; 2];
        assert_eq!(f.read_bytes(&mut buf), Ok(2));
        assert_eq!(&buf, b"ab");
        assert_eq!(f.read_u32(), Err(Error::EndOfFile));
        let mut f = ScriptFile::failing_at(0);
        assert_eq!(f.write_u32(5), Err(Error::Failed));
    }
}
