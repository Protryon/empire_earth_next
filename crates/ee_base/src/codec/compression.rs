//! `UDataCompression`: a DCL stream behind a "PK01" + uncompressed length + reserved dword header. The result codes
//! and the output-capacity rules are the C++ class's: a piece of output that does not fit is dropped but still counted.

use crate::codec::dcl;

/// Why a block was not compressed or decompressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompressionError {
    NotCompressed,
    AlreadyCompressed,
    /// A corrupt stream, or a dictionary size there is not.
    Failure,
    OutputTooSmall,
}

impl CompressionError {
    /// The engine's status code.
    pub const fn code(self) -> i32 {
        match self {
            Self::NotCompressed => 0x13,
            Self::AlreadyCompressed => 0x14,
            Self::Failure => 0x15,
            Self::OutputTooSmall => 0x16,
        }
    }
}

impl std::fmt::Display for CompressionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::NotCompressed => "the data is not compressed",
            Self::AlreadyCompressed => "the data is already compressed",
            Self::Failure => "the compressed data is corrupt",
            Self::OutputTooSmall => "the output buffer is too small",
        })
    }
}

impl std::error::Error for CompressionError {}

/// The most bytes one compressed byte can stand for: a copy token takes at least a byte and expands to 518.
pub const MAX_EXPANSION: usize = dcl::PK_MAX_COPY as usize;

const SIGNATURE: &[u8; 4] = b"PK01";
const HEADER_SIZE: usize = 12;

/// Writes pieces into a fixed buffer; a piece that does not fit is dropped but its size still counts.
struct Sink<'a> {
    out: &'a mut [u8],
    position: usize,
}

impl Sink<'_> {
    fn put(&mut self, piece: &[u8]) {
        if self.position + piece.len() <= self.out.len() {
            self.out[self.position..self.position + piece.len()].copy_from_slice(piece);
        }
        self.position += piece.len();
    }
}

/// Whether the data is longer than the header and starts with "PK01".
pub fn is_compressed(input: &[u8]) -> bool {
    input.len() > HEADER_SIZE && input.starts_with(SIGNATURE)
}

/// The uncompressed size a "PK01" header claims; `None` when the data is not compressed.
pub fn decompressed_size(input: &[u8]) -> Option<u32> {
    is_compressed(input).then(|| u32::from_le_bytes([input[4], input[5], input[6], input[7]]))
}

/// A zeroed buffer of the size a "PK01" header claims, for [`decompress`]. A size the data cannot expand to is
/// refused before anything is allocated.
pub fn output_buffer(input: &[u8]) -> Result<Vec<u8>, CompressionError> {
    let size = decompressed_size(input).ok_or(CompressionError::NotCompressed)? as usize;
    if size > (input.len() - HEADER_SIZE).saturating_mul(MAX_EXPANSION) {
        return Err(CompressionError::Failure);
    }
    Ok(vec![0u8; size])
}

/// Compresses `input` behind a "PK01" header into `out`; returns the length. `level` is the dictionary size.
pub fn compress(input: &[u8], out: &mut [u8], level: u32) -> Result<u32, CompressionError> {
    if is_compressed(input) {
        return Err(CompressionError::AlreadyCompressed);
    }
    if out.len() < HEADER_SIZE {
        // C++ wrote the header past a smaller buffer; here it is reported as too small and nothing is written
        return Err(CompressionError::OutputTooSmall);
    }
    out[..4].copy_from_slice(SIGNATURE);
    out[4..8].copy_from_slice(&(input.len() as u32).to_le_bytes());
    out[8..12].copy_from_slice(&[0, 0, 0, 0]);
    let mut sink = Sink { out: &mut out[HEADER_SIZE..], position: 0 };
    if dcl::implode(input, dcl::PK_BINARY, level, &mut |p| sink.put(p)).is_err() {
        return Err(CompressionError::Failure);
    }
    if sink.position <= sink.out.len() {
        Ok((sink.position + HEADER_SIZE) as u32)
    } else {
        Err(CompressionError::OutputTooSmall)
    }
}

/// Decompresses a "PK01" block into `out`; returns the length.
pub fn decompress(input: &[u8], out: &mut [u8]) -> Result<u32, CompressionError> {
    if !is_compressed(input) {
        return Err(CompressionError::NotCompressed);
    }
    let mut sink = Sink { out, position: 0 };
    if dcl::explode(&input[HEADER_SIZE..], &mut |p| sink.put(p)).is_err() {
        return Err(CompressionError::Failure);
    }
    if sink.position <= sink.out.len() {
        Ok(sink.position as u32)
    } else {
        Err(CompressionError::OutputTooSmall)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_and_round_trip() {
        let data = b"Empire Earth Empire Earth Empire Earth";
        let mut out = [0u8; 200];
        let len = compress(data, &mut out, 0x1000).unwrap();
        assert_eq!(&out[..4], b"PK01");
        assert_eq!(u32::from_le_bytes(out[4..8].try_into().unwrap()), data.len() as u32);
        assert_eq!(&out[8..12], &[0, 0, 0, 0]);
        assert_eq!(decompressed_size(&out[..len as usize]), Some(data.len() as u32));
        let mut back = [0u8; 100];
        assert_eq!(decompress(&out[..len as usize], &mut back), Ok(data.len() as u32));
        assert_eq!(&back[..data.len()], data);
    }

    #[test]
    fn already_compressed_is_refused() {
        let mut block = vec![0u8; 20];
        block[..4].copy_from_slice(b"PK01");
        let mut out = [9u8; 40];
        assert_eq!(compress(&block, &mut out, 0x1000), Err(CompressionError::AlreadyCompressed));
        // the output buffer is untouched
        assert_eq!(out, [9u8; 40]);
    }

    #[test]
    fn not_compressed() {
        let mut out = [0u8; 8];
        assert_eq!(decompress(b"hello", &mut out), Err(CompressionError::NotCompressed));
        assert_eq!(decompressed_size(b"PK02xxxxxxxxx"), None);
        assert!(!is_compressed(b"PK01xxxxxxxx")); // exactly the header: not compressed
        assert!(is_compressed(b"PK01xxxxxxxxx"));
    }

    #[test]
    fn output_too_small() {
        let data = vec![b'x'; 5000];
        let mut tiny = [0u8; 30];
        assert_eq!(compress(&data, &mut tiny, 0x1000), Err(CompressionError::OutputTooSmall));
        let mut big = vec![0u8; 8000];
        let len = compress(&data, &mut big, 0x1000).unwrap();
        let mut small_out = [0u8; 100];
        assert_eq!(decompress(&big[..len as usize], &mut small_out), Err(CompressionError::OutputTooSmall));
    }

    #[test]
    fn header_alone_does_not_fit_in_a_tiny_output() {
        let mut out = [1u8; 11];
        assert_eq!(compress(b"abc", &mut out, 0x1000), Err(CompressionError::OutputTooSmall));
        assert_eq!(out, [1u8; 11]);
    }

    #[test]
    fn bad_dictionary_is_a_failure() {
        let mut out = [0u8; 100];
        assert_eq!(compress(b"abc", &mut out, 512), Err(CompressionError::Failure));
    }

    #[test]
    fn corrupt_body_is_a_failure() {
        let mut block = vec![0u8; 16];
        block[..4].copy_from_slice(b"PK01");
        block[13] = 7; // an invalid dictionary byte (too short a body is BAD_DATA, also a failure)
        let mut out = [0u8; 8];
        assert_eq!(decompress(&block, &mut out), Err(CompressionError::Failure));
    }

    /// A header may claim 4 GB for a few bytes: no more is allocated than they can expand to.
    #[test]
    fn a_claimed_size_the_data_cannot_reach_is_refused() {
        let mut block = b"PK01\xff\xff\xff\xff\0\0\0\0".to_vec();
        block.extend([0, 6, 0, 0, 0]);
        assert_eq!(decompressed_size(&block), Some(u32::MAX));
        assert_eq!(output_buffer(&block), Err(CompressionError::Failure));
        block[4..8].copy_from_slice(&(5 * MAX_EXPANSION as u32).to_le_bytes());
        assert_eq!(output_buffer(&block).unwrap().len(), 5 * MAX_EXPANSION);
        assert_eq!(output_buffer(b"plain text, no header"), Err(CompressionError::NotCompressed));
        // the most the encoder reaches, all one byte, is well inside
        let data = vec![7u8; 1 << 20];
        let mut out = vec![0u8; data.len()];
        let len = compress(&data, &mut out, 0x1000).unwrap() as usize;
        let mut back = output_buffer(&out[..len]).unwrap();
        assert_eq!(decompress(&out[..len], &mut back), Ok(data.len() as u32));
        assert!(back == data);
    }

    #[test]
    fn empty_input_compresses_but_does_not_decompress() {
        // the C++ implode writes a 4-byte stream for empty input, and explode's first read refuses 4 bytes
        let mut out = [0u8; 40];
        let len = compress(b"", &mut out, 0x1000).unwrap();
        assert_eq!(len, 16);
        let mut back = [0u8; 8];
        assert_eq!(decompress(&out[..len as usize], &mut back), Err(CompressionError::Failure));
    }
}
