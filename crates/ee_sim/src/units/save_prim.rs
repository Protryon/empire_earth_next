//! Save sections use fixed-width fields and byte runs from the open FSFile.
//! Reads update seeded values directly, including partial reads.

use ee_base::fs::{GameFile, ResultCode as _};

/// A single field of the original stream. Reads borrow their destination so a
/// short read or failure preserves exactly the bytes left untouched by the file.
#[derive(Debug)]
pub enum Primitive<'a> {
    ReadU32(&'a mut u32),
    ReadI32(&'a mut i32),
    ReadF32(&'a mut f32),
    ReadBool(&'a mut bool),
    ReadU16(&'a mut u16),
    WriteU32(u32),
    WriteI32(i32),
    WriteF32(f32),
    WriteBool(bool),
    WriteU16(u16),
}
/// Save sections interleave these fields with their own domain-specific work.
pub trait SaveIo {
    /// In-memory readers can reject oversized runs before allocating them.
    fn remaining_bytes(&self) -> Option<usize> {
        None
    }

    fn transfer(&mut self, field: Primitive<'_>) -> i32;
    fn read_ulong(&mut self, v: &mut u32) -> i32 {
        self.transfer(Primitive::ReadU32(v))
    }
    fn read_long(&mut self, v: &mut i32) -> i32 {
        self.transfer(Primitive::ReadI32(v))
    }
    fn read_float(&mut self, v: &mut f32) -> i32 {
        self.transfer(Primitive::ReadF32(v))
    }
    fn read_bool(&mut self, v: &mut bool) -> i32 {
        self.transfer(Primitive::ReadBool(v))
    }
    fn read_ushort(&mut self, v: &mut u16) -> i32 {
        self.transfer(Primitive::ReadU16(v))
    }
    fn write_ulong(&mut self, v: u32) -> i32 {
        self.transfer(Primitive::WriteU32(v))
    }
    fn write_long(&mut self, v: i32) -> i32 {
        self.transfer(Primitive::WriteI32(v))
    }
    fn write_float(&mut self, v: f32) -> i32 {
        self.transfer(Primitive::WriteF32(v))
    }
    fn write_bool(&mut self, v: bool) -> i32 {
        self.transfer(Primitive::WriteBool(v))
    }
    fn write_ushort(&mut self, v: u16) -> i32 {
        self.transfer(Primitive::WriteU16(v))
    }
}
/// Strict reader for standalone imports of current little-endian saves.
/// Only commit the resulting values once the enclosing record is complete.
pub(crate) struct NativeFields<'a>(pub &'a [u8]);

impl<'a> NativeFields<'a> {
    pub(crate) fn number(&mut self) -> Result<u32, &'static str> {
        self.take().map(u32::from_le_bytes).ok_or("truncated native field")
    }
    pub(crate) fn flag(&mut self) -> Result<bool, &'static str> {
        match self.take() {
            Some([0]) => Ok(false),
            Some([1]) => Ok(true),
            _ => Err("invalid saved flag"),
        }
    }
    pub(crate) fn text(&mut self) -> Result<&'a [u8], &'static str> {
        let len = self.number()? as usize;
        let (value, tail) = self.0.split_at_checked(len).ok_or("truncated native string")?;
        if value.last() != Some(&0) {
            return Err("unterminated native string");
        }
        self.0 = tail;
        Ok(&value[..len - 1])
    }
}

impl NativeFields<'_> {
    pub(crate) fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (field, rest) = self.0.split_first_chunk()?;
        self.0 = rest;
        Some(*field)
    }

    fn read(&mut self, field: Primitive<'_>) -> Option<()> {
        use Primitive::*;
        match field {
            ReadU16(v) => *v = u16::from_le_bytes(self.take()?),
            ReadU32(v) => *v = u32::from_le_bytes(self.take()?),
            ReadI32(v) => *v = i32::from_le_bytes(self.take()?),
            ReadF32(v) => *v = f32::from_le_bytes(self.take()?),
            ReadBool(v) => {
                *v = match self.take()? {
                    [0] => false,
                    [1] => true,
                    _ => return None,
                }
            }
            _ => return None,
        }
        Some(())
    }
}

impl SaveIo for NativeFields<'_> {
    fn remaining_bytes(&self) -> Option<usize> {
        Some(self.0.len())
    }

    fn transfer(&mut self, field: Primitive<'_>) -> i32 {
        i32::from(self.read(field).is_none())
    }
}

impl SaveIo for GameFile {
    /// A live game loads from memory.
    fn remaining_bytes(&self) -> Option<usize> {
        let file = self.as_memory()?.state();
        Some(file.length().saturating_sub(file.position() as usize))
    }

    fn transfer(&mut self, field: Primitive<'_>) -> i32 {
        use ee_base::fs::{FsFile, FsWrite};
        let f = self;
        match field {
            Primitive::ReadU32(v) => f.read_u32().store_in(v),
            Primitive::ReadI32(v) => f.read_i32().store_in(v),
            Primitive::ReadF32(v) => f.read_f32().store_in(v),
            Primitive::ReadBool(v) => FsFile::read_bool(f).store_in(v),
            Primitive::ReadU16(v) => f.read_u16().store_in(v),
            Primitive::WriteU32(v) => f.write_u32(v).code(),
            Primitive::WriteI32(v) => f.write_i32(v).code(),
            Primitive::WriteF32(v) => f.write_f32(v).code(),
            Primitive::WriteBool(v) => FsWrite::write_bool(f, v).code(),
            Primitive::WriteU16(v) => f.write_u16(v).code(),
        }
    }
}

/// Byte runs used by improvement levels and town areas.
pub trait FilePrims {
    fn read_bytes(&mut self, data: &mut [u8], read: &mut u32) -> i32;
    fn write_bytes(&mut self, data: &[u8], written: &mut u32) -> i32;
}
impl FilePrims for NativeFields<'_> {
    fn read_bytes(&mut self, data: &mut [u8], read: &mut u32) -> i32 {
        let Some((bytes, rest)) = self.0.split_at_checked(data.len()) else { return 1 };
        data.copy_from_slice(bytes);
        self.0 = rest;
        *read = bytes.len() as u32;
        0
    }

    fn write_bytes(&mut self, _: &[u8], _: &mut u32) -> i32 {
        1
    }
}

impl FilePrims for GameFile {
    fn read_bytes(&mut self, data: &mut [u8], read: &mut u32) -> i32 {
        match self.read_text(data) {
            Ok(n) => {
                *read = n as u32;
                0
            }
            Err(e) => {
                *read = 0;
                e.code()
            }
        }
    }
    fn write_bytes(&mut self, data: &[u8], written: &mut u32) -> i32 {
        match self.write_text(data) {
            Ok(n) => {
                *written = n as u32;
                0
            }
            Err(e) => {
                *written = 0;
                e.code()
            }
        }
    }
}
/// Reads 16 improvement levels as 0x40 raw native-endian bytes (`FSFile::Read(char*, 0x40, read)`).
pub fn read_levels<F: FilePrims + ?Sized>(f: &mut F, levels: &mut [i32; 16]) -> i32 {
    let mut buf = [0u8; 0x40];
    for (chunk, &v) in buf.as_chunks_mut::<4>().0.iter_mut().zip(levels.iter()) {
        *chunk = v.to_ne_bytes();
    }
    let mut read: u32 = 0;
    let r = f.read_bytes(&mut buf, &mut read);
    for (dst, &chunk) in levels.iter_mut().zip(buf.as_chunks::<4>().0.iter()) {
        *dst = i32::from_ne_bytes(chunk);
    }
    r
}

/// Writes 16 improvement levels as 0x40 raw native-endian bytes (`FSFile::Write(const char*, 0x40, written)`).
pub fn write_levels<F: FilePrims + ?Sized>(f: &mut F, levels: &[i32; 16]) -> i32 {
    let mut buf = [0u8; 0x40];
    for (chunk, &v) in buf.as_chunks_mut::<4>().0.iter_mut().zip(levels.iter()) {
        *chunk = v.to_ne_bytes();
    }
    let mut written: u32 = 0;
    f.write_bytes(&buf, &mut written)
}
#[cfg(test)]
#[path = "save_prim_tests.rs"]
mod tests;

/// Word-oriented fixtures retain signed values and exact float bits, with a short-read result of 5.
#[cfg(test)]
#[derive(Default)]
pub(crate) struct WordFile {
    pub words: Vec<i64>,
    pub at: usize,
}
#[cfg(test)]
impl SaveIo for WordFile {
    fn transfer(&mut self, field: Primitive<'_>) -> i32 {
        use Primitive::*;
        match field {
            WriteU32(v) => self.words.push(v.into()),
            WriteI32(v) => self.words.push(v.into()),
            WriteBool(v) => self.words.push(v.into()),
            WriteF32(v) => self.words.push(v.to_bits().into()),
            WriteU16(v) => self.words.push(v.into()),
            _ => {
                let Some(&word) = self.words.get(self.at) else { return 5 };
                self.at += 1;
                match field {
                    ReadU32(v) => *v = word as u32,
                    ReadI32(v) => *v = word as i32,
                    ReadF32(v) => *v = f32::from_bits(word as u32),
                    ReadBool(v) => *v = word as u8 != 0,
                    ReadU16(v) => *v = word as u16,
                    _ => unreachable!(),
                }
            }
        }
        0
    }
}
