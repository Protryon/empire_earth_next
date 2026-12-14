//! The Rust saves' file primitives (`EESavePrimitive`, ee/EEPlayer.h; the world lane, round 2: was EEPlayer.cpp's
//! switch): each operation is the `FSFile` overload the original called, over one-statement C++ shims
//! (`ee_units_file_*`, EEPlayer.cpp). A read's `io` holds the old value in and the read value out (the 4-byte
//! `long`/`unsigned long` adapters' semantics: the value goes through a 32-bit copy that starts as the old value and
//! is stored back even when the read fails); a bool travels as 0 or 1.

use crate::units::player_save::{
    EeUnitsPlayerSaveIo, EE_UNITS_PLAYER_SAVE_READ_BOOL, EE_UNITS_PLAYER_SAVE_READ_FLOAT,
    EE_UNITS_PLAYER_SAVE_READ_LONG, EE_UNITS_PLAYER_SAVE_READ_ULONG, EE_UNITS_PLAYER_SAVE_READ_USHORT,
    EE_UNITS_PLAYER_SAVE_WRITE_BOOL, EE_UNITS_PLAYER_SAVE_WRITE_FLOAT, EE_UNITS_PLAYER_SAVE_WRITE_LONG,
    EE_UNITS_PLAYER_SAVE_WRITE_ULONG, EE_UNITS_PLAYER_SAVE_WRITE_USHORT,
};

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
impl SaveIo for crate::units::player_save::SaveCtx {
    fn transfer(&mut self, field: Primitive<'_>) -> i32 {
        use ee_base::fs::{CppFile, FsFile, FsWrite};
        let mut f = CppFile(self.as_ptr());
        match field {
            Primitive::ReadU32(v) => f.read_u32(v),
            Primitive::ReadI32(v) => f.read_i32(v),
            Primitive::ReadF32(v) => f.read_f32(v),
            Primitive::ReadBool(v) => f.read_bool(v),
            Primitive::ReadU16(v) => f.read_u16(v),
            Primitive::WriteU32(v) => f.write_u32(v),
            Primitive::WriteI32(v) => f.write_i32(v),
            Primitive::WriteF32(v) => f.write_f32(v),
            Primitive::WriteBool(v) => f.write_bool(v),
            Primitive::WriteU16(v) => f.write_u16(v),
        }
    }
}

/// An `FSFile`'s primitive reads and writes (`Read(uint32_t&)` .. `Write(const char*, n, written)`).
pub trait FilePrims {
    fn read_u32(&mut self, v: &mut u32) -> i32;
    fn read_i32(&mut self, v: &mut i32) -> i32;
    fn read_f32(&mut self, v: &mut f32) -> i32;
    /// `Read(bool&)`: the byte (any non-zero byte is true)
    fn read_bool(&mut self, v: &mut u8) -> i32;
    fn read_u16(&mut self, v: &mut u16) -> i32;
    fn read_bytes(&mut self, data: &mut [u8], read: &mut u32) -> i32;
    fn write_u32(&mut self, v: u32) -> i32;
    fn write_i32(&mut self, v: i32) -> i32;
    fn write_f32(&mut self, v: f32) -> i32;
    fn write_bool(&mut self, v: bool) -> i32;
    fn write_u16(&mut self, v: u16) -> i32;
    fn write_bytes(&mut self, data: &[u8], written: &mut u32) -> i32;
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

/// `EESavePrimitive(file, op, io)`: the primitive's result, -1 for another operation.
pub fn primitive<F: FilePrims + ?Sized>(f: &mut F, op: i32, io: &mut EeUnitsPlayerSaveIo) -> i32 {
    let r: i32 = match op {
        EE_UNITS_PLAYER_SAVE_READ_ULONG => {
            let mut v = io.i as u32;
            let r = f.read_u32(&mut v);
            io.i = v as i64;
            r
        }
        EE_UNITS_PLAYER_SAVE_READ_LONG => {
            let mut v = io.i as i32;
            let r = f.read_i32(&mut v);
            io.i = v as i64;
            r
        }
        EE_UNITS_PLAYER_SAVE_READ_FLOAT => {
            let mut v = io.f;
            let r = f.read_f32(&mut v);
            io.f = v;
            r
        }
        EE_UNITS_PLAYER_SAVE_READ_BOOL => {
            let mut v = u8::from(io.b != 0);
            let r = f.read_bool(&mut v);
            io.b = u8::from(v != 0);
            r
        }
        EE_UNITS_PLAYER_SAVE_WRITE_ULONG => f.write_u32(io.i as u32),
        EE_UNITS_PLAYER_SAVE_WRITE_LONG => f.write_i32(io.i as i32),
        EE_UNITS_PLAYER_SAVE_WRITE_FLOAT => f.write_f32(io.f),
        EE_UNITS_PLAYER_SAVE_WRITE_BOOL => f.write_bool(io.b != 0),
        EE_UNITS_PLAYER_SAVE_READ_USHORT => {
            let mut v = io.i as u16;
            let r = f.read_u16(&mut v);
            io.i = v as i64;
            r
        }
        EE_UNITS_PLAYER_SAVE_WRITE_USHORT => f.write_u16(io.i as u16),
        _ => return -1,
    };
    r
}

/// The primitives `EESaveIsPrimitive` names (the reads and writes of a number, a float, a bool, an unsigned short).
pub fn is_primitive(op: i32) -> bool {
    (EE_UNITS_PLAYER_SAVE_READ_ULONG..=EE_UNITS_PLAYER_SAVE_WRITE_BOOL).contains(&op)
        || op == EE_UNITS_PLAYER_SAVE_READ_USHORT
        || op == EE_UNITS_PLAYER_SAVE_WRITE_USHORT
}

#[cfg(not(test))]
pub mod game {
    use super::*;
    use std::ffi::c_void;

    use ee_base::fs::CppFile;
    use ee_base::fs::{FsFile, FsWrite}; // read_u32, write_u32

    /// An `FSFile*` the C++ hands in, read and written through ee_base's C++ file calls (cppfile.rs).
    pub struct GameFile(pub *mut c_void);

    impl GameFile {
        fn file(&self) -> CppFile {
            CppFile(self.0)
        }
    }

    impl SaveIo for GameFile {
        fn transfer(&mut self, field: Primitive<'_>) -> i32 {
            crate::units::player_save::SaveCtx::from_ptr(self.0).transfer(field)
        }
    }
    impl FilePrims for GameFile {
        fn read_u32(&mut self, v: &mut u32) -> i32 {
            self.file().read_u32(v)
        }
        fn read_i32(&mut self, v: &mut i32) -> i32 {
            self.file().read_i32(v)
        }
        fn read_f32(&mut self, v: &mut f32) -> i32 {
            self.file().read_f32(v)
        }
        fn read_bool(&mut self, v: &mut u8) -> i32 {
            let mut b = *v != 0;
            let r = self.file().read_bool(&mut b);
            *v = u8::from(b);
            r
        }
        fn read_u16(&mut self, v: &mut u16) -> i32 {
            self.file().read_u16(v)
        }
        fn read_bytes(&mut self, data: &mut [u8], read: &mut u32) -> i32 {
            // (the `char*` overload, as the C++ called)
            let (r, n) = self.file().read_text(data);
            *read = n;
            r
        }
        fn write_u32(&mut self, v: u32) -> i32 {
            self.file().write_u32(v)
        }
        fn write_i32(&mut self, v: i32) -> i32 {
            self.file().write_i32(v)
        }
        fn write_f32(&mut self, v: f32) -> i32 {
            self.file().write_f32(v)
        }
        fn write_bool(&mut self, v: bool) -> i32 {
            self.file().write_bool(v)
        }
        fn write_u16(&mut self, v: u16) -> i32 {
            self.file().write_u16(v)
        }
        fn write_bytes(&mut self, data: &[u8], written: &mut u32) -> i32 {
            let (r, n) = self.file().write_text(data);
            *written = n;
            r
        }
    }

    /// `EESavePrimitive(*file, op, io)` (ee/EEPlayer.h): -1 for another operation.
    pub fn ee_units_save_primitive(
        file: crate::units::player_save::SaveCtx,
        op: i32,
        io: &mut EeUnitsPlayerSaveIo,
    ) -> i32 {
        primitive(&mut GameFile(file.as_ptr()), op, io)
    }

    /// Reads 16 improvement levels from `file` as 0x40 raw bytes.
    pub fn ee_units_save_read_levels(file: crate::units::player_save::SaveCtx, levels: &mut [i32; 16]) -> i32 {
        read_levels(&mut GameFile(file.as_ptr()), levels)
    }

    /// Writes 16 improvement levels to `file` as 0x40 raw bytes.
    pub fn ee_units_save_write_levels(file: crate::units::player_save::SaveCtx, levels: &[i32; 16]) -> i32 {
        write_levels(&mut GameFile(file.as_ptr()), levels)
    }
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
