//! The files the effects' tests save to and load from.

use ee_base::fs::{Error, FsFile, FsWrite, Result};

/// Values without their types, a word each (a flag is 0 or 1).
#[derive(Clone, Debug, Default)]
pub(crate) struct WordFile {
    pub items: Vec<u32>,
    /// the word read next
    pub at: usize,
}

impl WordFile {
    pub fn new(items: Vec<u32>) -> Self {
        WordFile { items, at: 0 }
    }
}

impl FsFile for WordFile {
    fn read_bytes(&mut self, out: &mut [u8]) -> Result<usize> {
        let word = *self.items.get(self.at).ok_or(Error::EndOfFile)?;
        self.at += 1;
        out.copy_from_slice(&word.to_le_bytes()[..out.len()]);
        Ok(out.len())
    }
}

impl FsWrite for WordFile {
    fn write_bytes(&mut self, data: &[u8]) -> Result<usize> {
        let mut word = [0; 4];
        word[..data.len()].copy_from_slice(data);
        self.items.push(u32::from_le_bytes(word));
        Ok(data.len())
    }
}

/// Values with their types (`u`, `i`, `f` as its bits, `b`): a read of another type than was written panics.
#[derive(Clone, Debug, Default)]
pub(crate) struct TypedFile {
    pub items: Vec<(char, u32)>,
    /// the value read next
    pub at: usize,
    /// the read or write of this value fails: every read there, the first write
    pub fail_at: Option<usize>,
}

impl TypedFile {
    fn read(&mut self, kind: char) -> Result<u32> {
        if self.fail_at == Some(self.at) {
            return Err(Error::EndOfFile);
        }
        let &(written, value) = self.items.get(self.at).ok_or(Error::EndOfFile)?;
        assert_eq!(written, kind, "item {}", self.at);
        self.at += 1;
        Ok(value)
    }

    fn write(&mut self, kind: char, value: u32) -> Result<()> {
        if self.fail_at == Some(self.items.len()) {
            self.fail_at = None;
            return Err(Error::Failed);
        }
        self.items.push((kind, value));
        Ok(())
    }
}

impl FsFile for TypedFile {
    fn read_bytes(&mut self, _: &mut [u8]) -> Result<usize> {
        panic!("read of plain bytes")
    }
    fn read_u32(&mut self) -> Result<u32> {
        self.read('u')
    }
    fn read_i32(&mut self) -> Result<i32> {
        self.read('i').map(|v| v as i32)
    }
    fn read_f32(&mut self) -> Result<f32> {
        self.read('f').map(f32::from_bits)
    }
    fn read_bool(&mut self) -> Result<bool> {
        self.read('b').map(|v| v != 0)
    }
}

impl FsWrite for TypedFile {
    fn write_bytes(&mut self, _: &[u8]) -> Result<usize> {
        panic!("write of plain bytes")
    }
    fn write_u32(&mut self, value: u32) -> Result<()> {
        self.write('u', value)
    }
    fn write_i32(&mut self, value: i32) -> Result<()> {
        self.write('i', value as u32)
    }
    fn write_f32(&mut self, value: f32) -> Result<()> {
        self.write('f', value.to_bits())
    }
    fn write_bool(&mut self, value: bool) -> Result<()> {
        self.write('b', value.into())
    }
}

/// A file that nothing may read or write.
pub(crate) struct NoFile;

impl FsFile for NoFile {
    fn read_bytes(&mut self, _: &mut [u8]) -> Result<usize> {
        panic!("read")
    }
}

impl FsWrite for NoFile {
    fn write_bytes(&mut self, _: &[u8]) -> Result<usize> {
        panic!("write")
    }
}
