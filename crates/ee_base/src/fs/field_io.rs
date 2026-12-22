//! A field stream over a file: the Graphics Engine's loaders and savers decide the order, the checks and the error
//! handling, and each field still goes through the file's own typed reads and writes (so the per-class end-of-file
//! and short-read rules, and the position a failed load leaves, stay exactly the C++'s).

use crate::fs::error::{Error, Result};
use crate::fs::FileIo;

/// The Rust side of a field stream: what the codecs are written against, so that they test over a byte buffer.
pub trait FieldIo {
    fn read_u8(&mut self) -> Result<u8>;
    fn read_u16(&mut self) -> Result<u16>;
    fn read_u32(&mut self) -> Result<u32>;
    fn read_f32(&mut self) -> Result<f32>;
    fn write_u8(&mut self, value: u8) -> Result<()>;
    fn write_u16(&mut self, value: u16) -> Result<()>;
    fn write_u32(&mut self, value: u32) -> Result<()>;
    fn write_f32(&mut self, value: f32) -> Result<()>;
    /// `Read(char*, length, read)`: how many bytes the file read.
    fn read_bytes(&mut self, out: &mut [u8]) -> Result<usize>;
    /// `Write(const char*, length, written)`: how many bytes the file wrote.
    fn write_bytes(&mut self, data: &[u8]) -> Result<usize>;
    fn position(&mut self) -> Result<i32>;
    fn set_position(&mut self, offset: i32) -> Result<()>;

    /// `Read(long&)`: a 4-byte read.
    fn read_i32(&mut self) -> Result<i32> {
        self.read_u32().map(|v| v as i32)
    }

    fn write_i32(&mut self, value: i32) -> Result<()> {
        self.write_u32(value as u32)
    }
}

/// A field stream over a file (a [`crate::fs::GameFile`], a [`crate::fs::FileHandle`], or a borrow of either). A
/// plain `FSFile` has no position: both position calls fail (`Failed`).
pub struct FileFieldIo<F>(pub F);

impl<F: FileIo> FieldIo for FileFieldIo<F> {
    fn read_u8(&mut self) -> Result<u8> {
        self.0.read_u8()
    }
    fn read_u16(&mut self) -> Result<u16> {
        self.0.read_u16()
    }
    fn read_u32(&mut self) -> Result<u32> {
        self.0.read_u32()
    }
    fn read_f32(&mut self) -> Result<f32> {
        self.0.read_f32()
    }
    fn write_u8(&mut self, value: u8) -> Result<()> {
        self.0.write_u8(value)
    }
    fn write_u16(&mut self, value: u16) -> Result<()> {
        self.0.write_u16(value)
    }
    fn write_u32(&mut self, value: u32) -> Result<()> {
        self.0.write_u32(value)
    }
    fn write_f32(&mut self, value: f32) -> Result<()> {
        self.0.write_f32(value)
    }
    fn read_bytes(&mut self, out: &mut [u8]) -> Result<usize> {
        self.0.read_text(out)
    }
    fn write_bytes(&mut self, data: &[u8]) -> Result<usize> {
        self.0.write_text(data)
    }
    fn position(&mut self) -> Result<i32> {
        Err(Error::Failed)
    }
    fn set_position(&mut self, _offset: i32) -> Result<()> {
        Err(Error::Failed)
    }
}

/// A little-endian byte buffer as a field stream, with `FSMemoryFile`'s rule: a read with fewer bytes left than it
/// wants reads nothing and fails with `EndOfFile`; a write goes at the position and fails when it would end past
/// `write_limit`.
pub struct BufferIo {
    pub bytes: Vec<u8>,
    pub position: usize,
    pub write_limit: usize,
}

impl BufferIo {
    pub fn reader(bytes: Vec<u8>) -> BufferIo {
        BufferIo { bytes, position: 0, write_limit: usize::MAX }
    }

    pub fn writer() -> BufferIo {
        BufferIo { bytes: Vec::new(), position: 0, write_limit: usize::MAX }
    }

    fn take<const N: usize>(&mut self) -> Result<[u8; N]> {
        let end = self.position + N;
        let slice = self.bytes.get(self.position..end).ok_or(Error::EndOfFile)?;
        self.position = end;
        Ok(slice.try_into().unwrap())
    }

    /// A write at the position (over what is there, then past the end), refused once it would end beyond
    /// `write_limit`.
    fn put(&mut self, data: &[u8]) -> Result<()> {
        let end = self.position + data.len();
        if end > self.write_limit {
            return Err(Error::Failed);
        }
        if end > self.bytes.len() {
            self.bytes.resize(end, 0);
        }
        self.bytes[self.position..end].copy_from_slice(data);
        self.position = end;
        Ok(())
    }
}

impl FieldIo for BufferIo {
    fn read_u8(&mut self) -> Result<u8> {
        self.take::<1>().map(|b| b[0])
    }
    fn read_u16(&mut self) -> Result<u16> {
        self.take().map(u16::from_le_bytes)
    }
    fn read_u32(&mut self) -> Result<u32> {
        self.take().map(u32::from_le_bytes)
    }
    fn read_f32(&mut self) -> Result<f32> {
        self.take().map(f32::from_le_bytes)
    }
    fn write_u8(&mut self, value: u8) -> Result<()> {
        self.put(&[value])
    }
    fn write_u16(&mut self, value: u16) -> Result<()> {
        self.put(&value.to_le_bytes())
    }
    fn write_u32(&mut self, value: u32) -> Result<()> {
        self.put(&value.to_le_bytes())
    }
    fn write_f32(&mut self, value: f32) -> Result<()> {
        self.put(&value.to_le_bytes())
    }
    fn read_bytes(&mut self, out: &mut [u8]) -> Result<usize> {
        // FSMemoryFile: a read past the end reads nothing
        let end = self.position + out.len();
        let slice = self.bytes.get(self.position..end).ok_or(Error::EndOfFile)?;
        out.copy_from_slice(slice);
        self.position = end;
        Ok(out.len())
    }
    fn write_bytes(&mut self, data: &[u8]) -> Result<usize> {
        self.put(data).map(|()| data.len())
    }
    fn position(&mut self) -> Result<i32> {
        Ok(self.position as i32)
    }
    fn set_position(&mut self, offset: i32) -> Result<()> {
        if offset < 0 || offset as usize > self.bytes.len() {
            return Err(Error::Failed);
        }
        self.position = offset as usize;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buffer_reads_little_endian_and_stops_at_the_end() {
        let mut io = BufferIo::reader(vec![1, 2, 0, 0, 0xff, 0xff, 0xff, 0xff, 7]);
        assert_eq!(io.read_u32(), Ok(0x201));
        assert_eq!(io.read_i32(), Ok(-1));
        // one byte left: nothing read, the position stays
        assert_eq!(io.read_u16(), Err(Error::EndOfFile));
        assert_eq!(io.read_u8(), Ok(7));
    }

    #[test]
    fn buffer_writes_until_the_limit() {
        let mut io = BufferIo { write_limit: 5, ..BufferIo::writer() };
        assert_eq!(io.write_f32(1.0), Ok(()));
        assert_eq!(io.write_u16(3), Err(Error::Failed));
        assert_eq!(io.write_u8(9), Ok(()));
        assert_eq!(io.bytes, vec![0, 0, 0x80, 0x3f, 9]);
    }
}
