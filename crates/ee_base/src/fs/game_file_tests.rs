use std::cell::RefCell;

use super::*;

/// A logging test file: a byte vector with a read position, every call logged.
pub(crate) struct MemFile {
    pub(crate) data: Vec<u8>,
    pub(crate) pos: usize,
    log: RefCell<Vec<String>>,
}

/// What a [`with_file`] run left: the file's bytes and its calls.
pub(crate) struct Logged {
    pub(crate) data: Vec<u8>,
    pub(crate) log: Vec<String>,
}

impl MemFile {
    fn note(&self, what: impl Into<String>) {
        self.log.borrow_mut().push(what.into());
    }
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let bytes = self.data.get(self.pos..self.pos + N)?.try_into().ok()?;
        self.pos += N;
        Some(bytes)
    }
}

impl FsFile for MemFile {
    fn read_bytes(&mut self, out: &mut [u8]) -> Result<usize> {
        self.note(format!("read_bytes {}", out.len()));
        let k = (self.data.len() - self.pos).min(out.len());
        out[..k].copy_from_slice(&self.data[self.pos..self.pos + k]);
        self.pos += k;
        Ok(k)
    }
    fn read_text(&mut self, out: &mut [u8]) -> Result<usize> {
        let r = self.read_bytes(out);
        self.log.borrow_mut().last_mut().unwrap().replace_range(..10, "read_text");
        r
    }
    fn is_open(&self) -> bool {
        self.note("is_open");
        true
    }
    fn read_u32(&mut self) -> Result<u32> {
        self.note("read_u32");
        self.take::<4>().map(u32::from_le_bytes).ok_or(Error::EndOfFile)
    }
    fn read_i32(&mut self) -> Result<i32> {
        self.note("read_i32");
        self.take::<4>().map(i32::from_le_bytes).ok_or(Error::EndOfFile)
    }
    fn read_f32(&mut self) -> Result<f32> {
        self.note("read_f32");
        self.take::<4>().map(f32::from_le_bytes).ok_or(Error::EndOfFile)
    }
    fn read_u8(&mut self) -> Result<u8> {
        self.note("read_u8");
        self.take::<1>().map(|b| b[0]).ok_or(Error::EndOfFile)
    }
    fn read_u16(&mut self) -> Result<u16> {
        self.note("read_u16");
        self.take::<2>().map(u16::from_le_bytes).ok_or(Error::EndOfFile)
    }
    fn read_bool(&mut self) -> Result<bool> {
        self.note("read_bool");
        self.take::<1>().map(|b| b[0] != 0).ok_or(Error::EndOfFile)
    }
}

impl FsWrite for MemFile {
    fn write_bytes(&mut self, data: &[u8]) -> Result<usize> {
        self.note(format!("write_bytes {}", data.len()));
        self.data.extend_from_slice(data);
        Ok(data.len())
    }
    fn write_text(&mut self, data: &[u8]) -> Result<usize> {
        self.note(format!("write_text {}", data.len()));
        self.data.extend_from_slice(data);
        Ok(data.len())
    }
    fn write_u32(&mut self, v: u32) -> Result<()> {
        self.note(format!("write_u32 {v}"));
        self.data.extend_from_slice(&v.to_le_bytes());
        Ok(())
    }
    fn write_i32(&mut self, v: i32) -> Result<()> {
        self.note(format!("write_i32 {v}"));
        self.data.extend_from_slice(&v.to_le_bytes());
        Ok(())
    }
    fn write_f32(&mut self, v: f32) -> Result<()> {
        self.note(format!("write_f32 {v}"));
        self.data.extend_from_slice(&v.to_le_bytes());
        Ok(())
    }
    fn write_u8(&mut self, v: u8) -> Result<()> {
        self.note(format!("write_u8 {v}"));
        self.data.push(v);
        Ok(())
    }
    fn write_u16(&mut self, v: u16) -> Result<()> {
        self.note(format!("write_u16 {v}"));
        self.data.extend_from_slice(&v.to_le_bytes());
        Ok(())
    }
    fn write_bool(&mut self, v: bool) -> Result<()> {
        self.note(format!("write_bool {v}"));
        self.data.push(u8::from(v));
        Ok(())
    }
}

/// Runs `f` on a logging test file holding `data`.
pub(crate) fn with_file<R>(data: &[u8], f: impl FnOnce(&mut MemFile) -> R) -> (R, Logged) {
    let mut m = MemFile { data: data.to_vec(), pos: 0, log: RefCell::new(Vec::new()) };
    let r = f(&mut m);
    (r, Logged { data: m.data, log: m.log.into_inner() })
}

#[test]
fn the_logging_double_reads_and_writes_its_bytes() {
    let ((), m) = with_file(&[7, 0, 0, 0, b'a', b'b', b'c'], |f| {
        assert_eq!(f.read_u32(), Ok(7));
        let mut two = [0u8; 2];
        assert_eq!(FsFile::read_bytes(f, &mut two), Ok(2));
        assert_eq!(&two, b"ab");
        let mut rest = [0u8; 4];
        assert_eq!(FsFile::read_text(f, &mut rest), Ok(1));
        assert_eq!(f.write_u32(9), Ok(()));
        assert_eq!(FsWrite::write_bytes(f, b"xy"), Ok(2));
        assert_eq!(FsWrite::write_text(f, b"z"), Ok(1));
    });
    assert_eq!(m.log, ["read_u32", "read_bytes 2", "read_text 4", "write_u32 9", "write_bytes 2", "write_text 1"]);
    assert_eq!(&m.data[7..], &[9, 0, 0, 0, b'x', b'y', b'z']);
}

#[test]
fn a_memory_file_reads_a_short_scalar_as_the_end_of_file() {
    use crate::fs::memfile::MemoryBuffer;
    use crate::fs::spec::MemoryFile;
    let mut o = MemoryFile::new(MemoryBuffer::new(16, true, 1));
    let f = GameFile::of_memory(&mut o);
    assert_eq!(f.write_u8(1), Ok(()));
    assert_eq!(f.as_file_mut().set_position(0, 0, false), Ok(()));
    // a memory file reads all or nothing
    assert_eq!(f.read_i32(), Err(Error::EndOfFile));
    assert_eq!(f.read_bool(), Ok(true));
    assert_eq!(f.read_bool(), Err(Error::EndOfFile));
}

#[test]
fn a_memory_file_is_read_and_written_by_its_kind() {
    use crate::fs::memfile::MemoryBuffer;
    use crate::fs::spec::MemoryFile;
    let mut o = MemoryFile::new(MemoryBuffer::new(16, true, 1)).into_spec();
    let f = GameFile::of_temp(&mut o);
    assert!(f.is_open());
    assert_eq!(f.write_u32(0x0403_0201), Ok(()));
    assert_eq!(f.write_bool(true), Ok(()));
    assert_eq!(f.write_u16(0x0605), Ok(()));
    assert_eq!(GameFile::write_text(f, b"ab"), Ok(2));
    assert_eq!(f.as_file_mut().set_position(0, 0, false), Ok(()));
    let mut t = [0u8; 2];
    assert_eq!(f.read_u32(), Ok(0x0403_0201));
    assert_eq!(f.read_bool(), Ok(true));
    assert_eq!(f.read_u16(), Ok(0x0605));
    assert_eq!(GameFile::read_text(f, &mut t), Ok(2));
    assert_eq!(&t, b"ab");
    assert!(f.read_u8().is_err());
    assert_eq!(f.text_decoding(), TextDecoding::Auto);
}

#[test]
fn dropping_an_open_memory_file_removes_its_temporary_copy() {
    use crate::fs::spec::{FsFileMut, MemoryFile};
    use crate::plat_sys::game_file::exists as file_exists;
    let mut owner = MemoryFile::new(crate::fs::MemoryBuffer::new(16, true, 1));
    assert_eq!(owner.state_mut().write(b"payload"), Ok(7));
    assert_eq!(FsFileMut::Mem(&mut owner).fopen(c"rb"), Ok(()));
    let path = owner.temporary_file_name().to_vec();
    assert!(file_exists(&path));
    drop(owner);
    assert!(!file_exists(&path));
}

#[test]
fn transferred_spec_keeps_its_strings() {
    let mut spec = TempSpec::new();
    spec.0.volume.assign_bytes(b"C:");
    spec.0.directory.assign_bytes(br"\test\");
    spec.0.file.assign_bytes(b"slot.sav");
    let transferred = TempSpec(spec.into_inner());
    assert_eq!(transferred.0.full_path_bytes(), br"C:\test\slot.sav");
}
