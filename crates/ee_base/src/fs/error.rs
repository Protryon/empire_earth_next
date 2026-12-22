//! The file system's errors: what a file call that did not succeed reports (the engine's `kError*` codes, which
//! [`Error::code`] still gives where a status number crosses into code that keeps one).

use std::fmt;

use crate::codec::compression::CompressionError;

/// Why a file call failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Error {
    /// The platform call failed; its error was recorded (`kErrorNativeError`).
    Native,
    /// The file or directory exists, or a lock was already in the asked state; a chunk without data
    /// (`kErrorAlreadyExists`, code 2).
    AlreadyExists,
    /// Nothing of that name (`kErrorNotFound`).
    NotFound,
    /// The file is not open (`kErrorNotOpen`).
    NotOpen,
    /// The file is open, so it cannot be deleted (`kErrorAlreadyOpen`).
    AlreadyOpen,
    /// A directory search has no more entries (`kErrorNoMoreFiles`).
    NoMoreFiles,
    /// The call cannot be made on this file, or the data is not what it should be (`kErrorFailed`).
    Failed,
    /// A position past the end of the file (`kErrorBeyondEnd`).
    BeyondEnd,
    /// A path longer than the platform allows (`kErrorBadPath`).
    BadPath,
    /// A write to a file opened only for reading (`kErrorNotWritable`).
    NotWritable,
    /// A read from a file opened only for writing (`kErrorNotReadable`).
    NotReadable,
    /// A read past the end of the data (`kErrorEndOfFile`).
    EndOfFile,
    /// A compression of data that is compressed already (`UDataCompression`'s code 0x14).
    AlreadyCompressed,
    /// The compressed data is corrupt (`UDataCompression`'s code 0x15).
    Compression,
    /// The (de)compressed data did not fit its buffer (`UDataCompression`'s code 0x16).
    OutputTooSmall,
    /// A status from code outside the file system (a persistent's own load or save), carried through unchanged.
    Other(i32),
}

/// A file call's result.
pub type Result<T, E = Error> = std::result::Result<T, E>;

impl Error {
    /// The engine's status code for the error (never 0).
    pub const fn code(self) -> i32 {
        match self {
            Error::Native => 1,
            Error::AlreadyExists => 2,
            Error::NotFound => 3,
            Error::NotOpen => 4,
            Error::AlreadyOpen => 5,
            Error::NoMoreFiles => 7,
            Error::Failed => 9,
            Error::BeyondEnd => 0xa,
            Error::BadPath => 0xe,
            Error::NotWritable => 0xf,
            Error::NotReadable => 0x10,
            Error::EndOfFile => 0x12,
            Error::AlreadyCompressed => 0x14,
            Error::Compression => 0x15,
            Error::OutputTooSmall => 0x16,
            Error::Other(code) => code,
        }
    }

    /// The error a status code names; `Ok` for 0. The inverse of [`Error::code`].
    pub const fn check(code: i32) -> Result<()> {
        Err(match code {
            0 => return Ok(()),
            1 => Error::Native,
            2 => Error::AlreadyExists,
            3 => Error::NotFound,
            4 => Error::NotOpen,
            5 => Error::AlreadyOpen,
            7 => Error::NoMoreFiles,
            9 => Error::Failed,
            0xa => Error::BeyondEnd,
            0xe => Error::BadPath,
            0xf => Error::NotWritable,
            0x10 => Error::NotReadable,
            0x12 => Error::EndOfFile,
            0x14 => Error::AlreadyCompressed,
            0x15 => Error::Compression,
            0x16 => Error::OutputTooSmall,
            other => Error::Other(other),
        })
    }
}

impl From<CompressionError> for Error {
    fn from(error: CompressionError) -> Self {
        match error {
            CompressionError::NotCompressed => Error::Other(error.code()),
            CompressionError::AlreadyCompressed => Error::AlreadyCompressed,
            CompressionError::Failure => Error::Compression,
            CompressionError::OutputTooSmall => Error::OutputTooSmall,
        }
    }
}

/// A result's status code: 0 when it succeeded, else its error's [`Error::code`].
pub fn status_code<T>(result: &Result<T>) -> i32 {
    result.code()
}

/// A read's or write's status code and count, the form the host tables still pass on: the count is 0 on a failure.
pub fn status_and_count(result: &Result<usize>) -> (i32, u32) {
    match result {
        Ok(n) => (0, *n as u32),
        Err(e) => (e.code(), 0),
    }
}

/// The bridge to code that still passes statuses on (host operations, persistents' own loads, the save sections'
/// field adapters): a result as a status code, a read's value stored where the caller keeps it.
pub trait ResultCode<T> {
    /// 0 when it succeeded, else its error's [`Error::code`].
    fn code(&self) -> i32;
    /// The value stored in `out` (left as it was on a failure); the status code.
    fn store_in(self, out: &mut T) -> i32;
}

impl<T> ResultCode<T> for Result<T> {
    fn code(&self) -> i32 {
        match self {
            Ok(_) => 0,
            Err(e) => e.code(),
        }
    }

    fn store_in(self, out: &mut T) -> i32 {
        match self {
            Ok(value) => {
                *out = value;
                0
            }
            Err(e) => e.code(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Error::Native => "the platform's file call failed",
            Error::AlreadyExists => "already exists",
            Error::NotFound => "not found",
            Error::NotOpen => "the file is not open",
            Error::AlreadyOpen => "the file is open",
            Error::NoMoreFiles => "no more files",
            Error::Failed => "the file operation failed",
            Error::BeyondEnd => "position beyond the end of the file",
            Error::BadPath => "the path is too long",
            Error::NotWritable => "the file is not open for writing",
            Error::NotReadable => "the file is not open for reading",
            Error::EndOfFile => "end of file",
            Error::AlreadyCompressed => "the data is already compressed",
            Error::Compression => "the compressed data is corrupt",
            Error::OutputTooSmall => "the output buffer is too small",
            Error::Other(code) => return write!(f, "status {code:#x}"),
        };
        f.write_str(text)
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_round_trip() {
        for code in 0..0x20 {
            assert_eq!(status_code(&Error::check(code)), code);
        }
        assert_eq!(Error::check(-1), Err(Error::Other(-1)));
        assert_eq!(Error::EndOfFile.to_string(), "end of file");
    }
}
