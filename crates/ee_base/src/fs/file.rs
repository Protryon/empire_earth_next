//! The `FSFile` seam: `FSMemoryFile`, `FSChunk`, `FSArchive` and the save and load code read and write files through
//! these traits ([`crate::fs::GameFile`] and [`crate::fs::FileHandle`] at runtime, or a test double in unit tests).

#![deny(unsafe_op_in_unsafe_fn)]

use crate::fs::status;

/// Save versions before 0.255 store Windows-1252 even when a byte sequence
/// happens to be valid UTF-8. Other files fall back only on invalid UTF-8.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextDecoding {
    #[default]
    Auto,
    Windows1252,
}

/// What `FSMemoryFile`/`FSChunk`/`FSArchive` do with a file. The values are little-endian dwords and raw bytes; a
/// `read_*` that fails leaves the output as `FSFile` left it (a short read may have overwritten part of the value).
pub trait FsFile {
    fn text_decoding(&self) -> TextDecoding {
        TextDecoding::Auto
    }

    /// Reads 4 bytes. `FSFile::Read(uint32_t&)` semantics.
    fn read_u32(&mut self, value: &mut u32) -> i32;
    /// Reads up to `out.len()` bytes; returns the status and how many were read.
    fn read_bytes(&mut self, out: &mut [u8]) -> (i32, u32);
    /// Reads up to `out.len()` bytes as text (`Read(char*, ...)`; the byte read unless the file tells them apart).
    fn read_text(&mut self, out: &mut [u8]) -> (i32, u32) {
        self.read_bytes(out)
    }

    /// Whether the file is open (`GetIsOpen()`); a stream that has no closed state is always open.
    fn is_open(&self) -> bool {
        true
    }

    /// Reads a scalar's bytes (`FSFile::ReadBytes`): a short read is a failure.
    fn read_value(&mut self, out: &mut [u8]) -> i32 {
        let (result, read) = self.read_bytes(out);
        if result == status::OK && read as usize != out.len() {
            return status::FAILED;
        }
        result
    }

    /// `Read(int32_t&)`.
    fn read_i32(&mut self, value: &mut i32) -> i32 {
        let mut bytes = value.to_le_bytes();
        let result = self.read_value(&mut bytes);
        *value = i32::from_le_bytes(bytes);
        result
    }

    /// `Read(float&)`.
    fn read_f32(&mut self, value: &mut f32) -> i32 {
        let mut bytes = value.to_le_bytes();
        let result = self.read_value(&mut bytes);
        *value = f32::from_le_bytes(bytes);
        result
    }

    /// `Read(unsigned char&)`.
    fn read_u8(&mut self, value: &mut u8) -> i32 {
        let mut bytes = [*value];
        let result = self.read_value(&mut bytes);
        *value = bytes[0];
        result
    }

    /// `Read(unsigned short&)`.
    fn read_u16(&mut self, value: &mut u16) -> i32 {
        let mut bytes = value.to_le_bytes();
        let result = self.read_value(&mut bytes);
        *value = u16::from_le_bytes(bytes);
        result
    }

    /// `Read(bool&)`: any non-zero byte is true; a failed read keeps the value.
    fn read_bool(&mut self, value: &mut bool) -> i32 {
        let mut byte = [u8::from(*value)];
        let result = self.read_value(&mut byte);
        *value = byte[0] != 0;
        result
    }
}

/// The writing half of `FsFile`.
pub trait FsWrite {
    fn write_u32(&mut self, value: u32) -> i32;
    /// Returns the status and how many were written.
    fn write_bytes(&mut self, data: &[u8]) -> (i32, u32);
    /// Writes the bytes as text (`Write(const char*, ...)`; the byte write unless the file tells them apart).
    fn write_text(&mut self, data: &[u8]) -> (i32, u32) {
        self.write_bytes(data)
    }

    /// Writes a scalar's bytes (`FSFile::WriteBytes`).
    fn write_value(&mut self, data: &[u8]) -> i32 {
        self.write_bytes(data).0
    }

    /// `Write(const int32_t&)`.
    fn write_i32(&mut self, value: i32) -> i32 {
        self.write_value(&value.to_le_bytes())
    }

    /// `Write(const float&)`.
    fn write_f32(&mut self, value: f32) -> i32 {
        self.write_value(&value.to_le_bytes())
    }

    /// `Write(const unsigned char&)`.
    fn write_u8(&mut self, value: u8) -> i32 {
        self.write_value(&[value])
    }

    /// `Write(const unsigned short&)`.
    fn write_u16(&mut self, value: u16) -> i32 {
        self.write_value(&value.to_le_bytes())
    }

    /// `Write(const bool&)`.
    fn write_bool(&mut self, value: bool) -> i32 {
        self.write_value(&[u8::from(value)])
    }
}

/// A borrowed file is the file (every call forwarded, so its own rules hold).
impl<T: FsFile + ?Sized> FsFile for &mut T {
    fn text_decoding(&self) -> TextDecoding {
        (**self).text_decoding()
    }
    fn read_u32(&mut self, value: &mut u32) -> i32 {
        (**self).read_u32(value)
    }
    fn read_bytes(&mut self, out: &mut [u8]) -> (i32, u32) {
        (**self).read_bytes(out)
    }
    fn read_text(&mut self, out: &mut [u8]) -> (i32, u32) {
        (**self).read_text(out)
    }
    fn is_open(&self) -> bool {
        (**self).is_open()
    }
    fn read_value(&mut self, out: &mut [u8]) -> i32 {
        (**self).read_value(out)
    }
    fn read_i32(&mut self, value: &mut i32) -> i32 {
        (**self).read_i32(value)
    }
    fn read_f32(&mut self, value: &mut f32) -> i32 {
        (**self).read_f32(value)
    }
    fn read_u8(&mut self, value: &mut u8) -> i32 {
        (**self).read_u8(value)
    }
    fn read_u16(&mut self, value: &mut u16) -> i32 {
        (**self).read_u16(value)
    }
    fn read_bool(&mut self, value: &mut bool) -> i32 {
        (**self).read_bool(value)
    }
}

impl<T: FsWrite + ?Sized> FsWrite for &mut T {
    fn write_u32(&mut self, value: u32) -> i32 {
        (**self).write_u32(value)
    }
    fn write_bytes(&mut self, data: &[u8]) -> (i32, u32) {
        (**self).write_bytes(data)
    }
    fn write_text(&mut self, data: &[u8]) -> (i32, u32) {
        (**self).write_text(data)
    }
    fn write_value(&mut self, data: &[u8]) -> i32 {
        (**self).write_value(data)
    }
    fn write_i32(&mut self, value: i32) -> i32 {
        (**self).write_i32(value)
    }
    fn write_f32(&mut self, value: f32) -> i32 {
        (**self).write_f32(value)
    }
    fn write_u8(&mut self, value: u8) -> i32 {
        (**self).write_u8(value)
    }
    fn write_u16(&mut self, value: u16) -> i32 {
        (**self).write_u16(value)
    }
    fn write_bool(&mut self, value: bool) -> i32 {
        (**self).write_bool(value)
    }
}

/// A file the save and load code both reads and writes: [`crate::fs::GameFile`], [`crate::fs::FileHandle`], or a
/// test double.
pub trait FileIo: FsFile + FsWrite {}

impl<T: FsFile + FsWrite + ?Sized> FileIo for T {}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::fs::status;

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
        fn read_u32(&mut self, value: &mut u32) -> i32 {
            if self.fail() {
                return status::FAILED;
            }
            if self.pos + 4 > self.data.len() {
                return status::END_OF_FILE;
            }
            *value = u32::from_le_bytes(self.data[self.pos..self.pos + 4].try_into().unwrap());
            self.pos += 4;
            status::OK
        }
        fn read_bytes(&mut self, out: &mut [u8]) -> (i32, u32) {
            if self.fail() {
                return (status::FAILED, 0);
            }
            let n = (self.data.len() - self.pos).min(out.len());
            if n < out.len() && !self.short_reads {
                return (status::END_OF_FILE, 0);
            }
            out[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
            self.pos += n;
            (status::OK, n as u32)
        }
    }
    impl FsWrite for ScriptFile {
        fn write_u32(&mut self, value: u32) -> i32 {
            if self.fail() {
                return status::FAILED;
            }
            self.data.extend_from_slice(&value.to_le_bytes());
            status::OK
        }
        fn write_bytes(&mut self, data: &[u8]) -> (i32, u32) {
            if self.fail() {
                return (status::FAILED, 0);
            }
            self.data.extend_from_slice(data);
            (status::OK, data.len() as u32)
        }
    }

    #[test]
    fn script_file_reads_writes_and_fails() {
        let mut f = ScriptFile::default();
        assert_eq!(f.write_u32(5), status::OK);
        assert_eq!(f.write_bytes(b"ab"), (status::OK, 2));
        f.pos = 0;
        let mut v = 0;
        assert_eq!(f.read_u32(&mut v), status::OK);
        assert_eq!(v, 5);
        let mut buf = [0u8; 2];
        assert_eq!(f.read_bytes(&mut buf), (status::OK, 2));
        assert_eq!(&buf, b"ab");
        assert_eq!(f.read_u32(&mut v), status::END_OF_FILE);
        let mut f = ScriptFile::failing_at(0);
        assert_eq!(f.write_u32(5), status::FAILED);
    }
}
