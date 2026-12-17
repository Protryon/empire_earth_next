//! `FSChunk`: one persistent in a file: a header of four dwords (major, minor, tag, size) and an `FSMemoryFile`
//! payload. The saved game's format contract; `FSChunk.cpp` keeps the persistent's virtual `Load`/`Save` around it.

use crate::fs::error::{Error, Result};
use crate::fs::file::{FsFile, FsWrite};
use crate::fs::memfile::EeFsMemFile;

const SAVE_COMPRESS_LEVEL: u32 = 0x1000;
const MAX_CHUNK_SIZE: u32 = 0x8000_0000;

/// `FSChunk`'s state. `data` is the payload; dropped with the chunk.
pub struct EeFsChunk {
    pub data: Option<Box<EeFsMemFile>>,
    pub tag: i32,
    pub chunk_size: u32,
    pub major: u32,
    pub minor: u32,
    pub data_loaded: bool,
    pub header_loaded: bool,
    pub decompressed: bool,
}

impl EeFsChunk {
    /// `FSChunk()`: empty, no header or data loaded.
    pub fn new() -> Self {
        EeFsChunk {
            data: None,
            tag: 0,
            chunk_size: 0,
            major: 0,
            minor: 0,
            data_loaded: false,
            header_loaded: false,
            decompressed: false,
        }
    }

    fn data(&mut self) -> Option<&mut EeFsMemFile> {
        self.data.as_deref_mut()
    }

    /// Shared reference to the chunk's payload, if loaded or allocated.
    pub fn payload(&self) -> Option<&EeFsMemFile> {
        self.data.as_deref()
    }

    /// Mutable reference to the chunk's payload, if loaded or allocated.
    pub fn payload_mut(&mut self) -> Option<&mut EeFsMemFile> {
        self.data()
    }

    /// `GetChunkSize`.
    pub fn size(&self) -> Option<u32> {
        self.header_loaded.then_some(self.chunk_size)
    }

    /// `LoadChunkHeader`: major, minor, tag, size; a size of 2 GB or more fails (the header still counts as loaded
    /// once its size was read).
    pub fn load_header(&mut self, file: &mut dyn FsFile) -> Result<()> {
        self.major = file.read_u32()?;
        self.minor = file.read_u32()?;
        self.tag = file.read_u32()? as i32;
        let size = file.read_u32();
        if let Ok(size) = size {
            self.chunk_size = size;
        }
        self.header_loaded = true;
        size?;
        if self.chunk_size >= MAX_CHUNK_SIZE {
            return Err(Error::Failed);
        }
        Ok(())
    }

    /// `LoadChunkFromFile`: reads the header if needed, then the payload, decompressed.
    pub fn load_from_file(&mut self, file: &mut dyn FsFile) -> Result<()> {
        if !self.header_loaded {
            self.load_header(file)?;
        }
        if self.chunk_size >= MAX_CHUNK_SIZE {
            return Err(Error::Failed);
        }
        if self.data.is_some() {
            return Ok(());
        }
        let chunk_size = self.chunk_size as usize;
        let data = self.data.insert(Box::new(EeFsMemFile::new(chunk_size, false, 0)));
        data.load(file, chunk_size)?;
        let length = data.decompress()?;
        self.decompressed = true;
        self.data_loaded = true;
        self.chunk_size = length;
        Ok(())
    }

    /// `SaveChunkToFile`: the header and the payload's first `chunk_size` bytes. A chunk without data writes the
    /// header and fails with `NotOpen` (the C++ crashed on the null `mData`).
    pub fn save_to_file(&mut self, file: &mut dyn FsWrite) -> Result<()> {
        file.write_u32(self.major)?;
        file.write_u32(self.minor)?;
        file.write_u32(self.tag as u32)?;
        file.write_u32(self.chunk_size)?;
        let chunk_size = self.chunk_size as usize;
        match self.data() {
            Some(data) => data.save(file, chunk_size),
            None => Err(Error::NotOpen),
        }
    }

    /// `SavePersistentToChunk`, part one: a fresh payload for the persistent's `Save`; `None` when one exists
    /// already (the C++ returned `kErrorOK` without saving).
    pub fn begin_save_mut(&mut self) -> Option<&mut EeFsMemFile> {
        if self.data.is_some() {
            return None;
        }
        self.data = Some(Box::new(EeFsMemFile::new(1000, true, 1)));
        self.data()
    }

    /// `SavePersistentToChunk`, part two, after a successful `Save`: compresses the payload (its result is
    /// not checked, as in C++) and fills in the header.
    pub fn finish_save(&mut self, major: u32, minor: u32, tag: i32) {
        let data = self.data().expect("begin_save");
        let length = data.compress(SAVE_COMPRESS_LEVEL).unwrap_or(0);
        self.major = major;
        self.minor = minor;
        self.tag = tag;
        self.chunk_size = length;
    }

    /// `SkipChunk`: reads the header if needed and reads past the payload; `data_loaded` even if the read fails.
    pub fn skip(&mut self, file: &mut dyn FsFile) -> Result<()> {
        if !self.header_loaded {
            self.load_header(file)?;
        }
        if self.chunk_size >= MAX_CHUNK_SIZE {
            return Err(Error::Failed);
        }
        if self.data_loaded {
            return Ok(());
        }
        let mut left = self.chunk_size as usize;
        let mut buffer = vec![0; left.min(64 * 1024)];
        // at least one read, even of nothing (which a closed or disk file refuses), as the original
        let result = loop {
            let size = left.min(buffer.len());
            match file.read_bytes(&mut buffer[..size]) {
                Ok(read) if read == size => left -= size,
                Ok(_) => break Err(Error::EndOfFile),
                Err(e) => break Err(e),
            }
            if left == 0 {
                break Ok(());
            }
        };
        self.data_loaded = true;
        result
    }
}

impl Default for EeFsChunk {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
#[path = "chunk_tests.rs"]
mod tests;
