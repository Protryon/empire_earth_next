//! The engine's File System (`docs/RUST_PLAN.md` R3.5), whole in Rust: a file is an [`spec::FileSpec`] (on disk, or
//! in memory: [`spec::MemoryFile`]), read and written as a [`GameFile`] (or named by a [`FileHandle`]); a search path ([`path_obj::FsPath`],
//! shared as [`path_obj::SharedPath`]) finds files in its directories and archives ([`archive_obj`]).
//!
//! The formats are contracts:
//! - saved games are `FSChunk`s (header of four dwords + the FSMemoryFile payload), `include/lle/FSChunk.h`;
//! - `.ssa` archives are a header, a FAT, a tag table and the files (`FSArchive.h`).
//!
//! `golden_fs.txt` holds the values of the C++ implementation, dumped by a throwaway driver before it was replaced.

mod archive;
pub mod archive_obj;
mod chunk;
pub mod cppobj;
pub mod effect_file;
pub mod error;
pub mod field_io;
mod file;
pub mod game_file;
pub mod handle;
mod memfile;
mod name;
pub mod path;
pub mod path_obj;
pub mod spec;

// the platform layer's files, which `spec` calls by their C names (linked into the tests here)

pub use archive::{tokenize_star, Archive, FatEntry, ARCHIVE_IDENTIFIER, ARCHIVE_RESERVED, ARCHIVE_VERSION};
pub use chunk::Chunk;
pub use error::{status_and_count, status_code, Error, Result, ResultCode};
pub(crate) use file::read_claimed;
pub use file::{FileIo, FsFile, FsWrite, TextDecoding};
pub use game_file::GameFile;
pub use handle::FileHandle;
pub use memfile::MemoryBuffer;
pub use name::is_plain_file_name;

#[cfg(test)]
mod golden;
#[cfg(all(test, windows))]
mod golden_archive;
#[cfg(all(test, windows))]
mod golden_spec;
