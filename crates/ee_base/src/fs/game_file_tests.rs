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
    fn read_u32(&mut self, v: &mut u32) -> i32 {
        self.note("read_u32");
        self.take::<4>().map_or(0x12, |b| {
            *v = u32::from_le_bytes(b);
            0
        })
    }
    fn read_bytes(&mut self, out: &mut [u8]) -> (i32, u32) {
        self.note(format!("read_bytes {}", out.len()));
        let k = (self.data.len() - self.pos).min(out.len());
        out[..k].copy_from_slice(&self.data[self.pos..self.pos + k]);
        self.pos += k;
        (0, k as u32)
    }
    fn read_text(&mut self, out: &mut [u8]) -> (i32, u32) {
        let r = self.read_bytes(out);
        self.log.borrow_mut().last_mut().unwrap().replace_range(..10, "read_text");
        r
    }
    fn is_open(&self) -> bool {
        self.note("is_open");
        true
    }
    fn read_i32(&mut self, v: &mut i32) -> i32 {
        self.note("read_i32");
        self.take::<4>().map_or(0x12, |b| {
            *v = i32::from_le_bytes(b);
            0
        })
    }
    fn read_f32(&mut self, v: &mut f32) -> i32 {
        self.note("read_f32");
        self.take::<4>().map_or(0x12, |b| {
            *v = f32::from_le_bytes(b);
            0
        })
    }
    fn read_u8(&mut self, v: &mut u8) -> i32 {
        self.note("read_u8");
        self.take::<1>().map_or(0x12, |b| {
            *v = b[0];
            0
        })
    }
    fn read_u16(&mut self, v: &mut u16) -> i32 {
        self.note("read_u16");
        self.take::<2>().map_or(0x12, |b| {
            *v = u16::from_le_bytes(b);
            0
        })
    }
    fn read_bool(&mut self, v: &mut bool) -> i32 {
        self.note("read_bool");
        self.take::<1>().map_or(0x12, |b| {
            *v = b[0] != 0;
            0
        })
    }
}

impl FsWrite for MemFile {
    fn write_u32(&mut self, v: u32) -> i32 {
        self.note(format!("write_u32 {v}"));
        self.data.extend_from_slice(&v.to_le_bytes());
        0
    }
    fn write_bytes(&mut self, data: &[u8]) -> (i32, u32) {
        self.note(format!("write_bytes {}", data.len()));
        self.data.extend_from_slice(data);
        (0, data.len() as u32)
    }
    fn write_text(&mut self, data: &[u8]) -> (i32, u32) {
        self.note(format!("write_text {}", data.len()));
        self.data.extend_from_slice(data);
        (0, data.len() as u32)
    }
    fn write_i32(&mut self, v: i32) -> i32 {
        self.note(format!("write_i32 {v}"));
        self.data.extend_from_slice(&v.to_le_bytes());
        0
    }
    fn write_f32(&mut self, v: f32) -> i32 {
        self.note(format!("write_f32 {v}"));
        self.data.extend_from_slice(&v.to_le_bytes());
        0
    }
    fn write_u8(&mut self, v: u8) -> i32 {
        self.note(format!("write_u8 {v}"));
        self.data.push(v);
        0
    }
    fn write_u16(&mut self, v: u16) -> i32 {
        self.note(format!("write_u16 {v}"));
        self.data.extend_from_slice(&v.to_le_bytes());
        0
    }
    fn write_bool(&mut self, v: bool) -> i32 {
        self.note(format!("write_bool {v}"));
        self.data.push(u8::from(v));
        0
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
        let mut v = 0;
        assert_eq!(f.read_u32(&mut v), 0);
        assert_eq!(v, 7);
        let mut two = [0u8; 2];
        assert_eq!(FsFile::read_bytes(f, &mut two), (0, 2));
        assert_eq!(&two, b"ab");
        let mut rest = [0u8; 4];
        assert_eq!(FsFile::read_text(f, &mut rest), (0, 1));
        assert_eq!(f.write_u32(9), 0);
        assert_eq!(FsWrite::write_bytes(f, b"xy"), (0, 2));
        assert_eq!(FsWrite::write_text(f, b"z"), (0, 1));
    });
    assert_eq!(m.log, ["read_u32", "read_bytes 2", "read_text 4", "write_u32 9", "write_bytes 2", "write_text 1"]);
    assert_eq!(&m.data[7..], &[9, 0, 0, 0, b'x', b'y', b'z']);
}

#[test]
fn a_memory_file_keeps_the_value_of_a_short_scalar_read() {
    use crate::fs::memfile::EeFsMemFile;
    use crate::fs::spec::MemoryFile;
    let mut o = MemoryFile::new(EeFsMemFile::new(16, true, 1));
    let f = GameFile::of_memory(&mut o);
    assert_eq!(f.write_u8(1), 0);
    assert_eq!(f.set_position(0, 0, false), 0);
    // a memory file reads all or nothing: the value is kept
    let mut v: i32 = 5;
    assert_eq!(f.read_i32(&mut v), 0x12);
    assert_eq!(v, 5);
    let mut b = true;
    assert_eq!(f.read_bool(&mut b), 0);
    assert!(b);
    assert_eq!(f.read_bool(&mut b), 0x12);
    assert!(b);
}

#[test]
fn a_memory_file_is_read_and_written_by_its_kind() {
    use crate::fs::memfile::EeFsMemFile;
    use crate::fs::spec::MemoryFile;
    let mut o = MemoryFile::new(EeFsMemFile::new(16, true, 1)).into_spec();
    let f = GameFile::of_temp(&mut o);
    assert!(f.is_open());
    assert_eq!(f.write_u32(0x0403_0201), 0);
    assert_eq!(f.write_bool(true), 0);
    assert_eq!(f.write_u16(0x0605), 0);
    assert_eq!(GameFile::write_text(f, b"ab"), (0, 2));
    assert_eq!(f.set_position(0, 0, false), 0);
    let (mut v, mut b, mut s, mut t) = (0u32, false, 0u16, [0u8; 2]);
    assert_eq!(f.read_u32(&mut v), 0);
    assert_eq!(f.read_bool(&mut b), 0);
    assert_eq!(f.read_u16(&mut s), 0);
    assert_eq!(GameFile::read_text(f, &mut t), (0, 2));
    assert_eq!((v, b, s, &t), (0x0403_0201, true, 0x0605, b"ab"));
    assert_ne!(f.read_u8(&mut 0), 0);
    assert_eq!(f.text_decoding(), TextDecoding::Auto);
}

#[test]
fn dropping_an_open_memory_file_removes_its_temporary_copy() {
    use crate::fs::spec::{FsFileMut, MemoryFile};
    use crate::plat_sys::game_file::exists as file_exists;
    let mut owner = MemoryFile::new(crate::fs::EeFsMemFile::new(16, true, 1));
    assert_eq!(owner.state_mut().write(b"payload"), (0, 7));
    assert_eq!(FsFileMut::Mem(&mut owner).fopen(c"rb"), 0);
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
