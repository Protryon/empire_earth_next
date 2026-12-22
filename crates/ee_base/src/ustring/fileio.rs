//! `UString::Load`/`Save` and `UWideString::Load`/`Save` (the inline bodies of `include/lle/FSFile.h`): a 32-bit
//! length and the text through [`FsFile`] and [`FsWrite`].

use super::{until_nul, Record, WideRecord};

use crate::fs::{read_claimed, Error, FsFile, FsWrite, Result, TextDecoding};
use crate::plat_core::utf8;

/// Old saves explicitly use Windows-1252. Auto mode preserves valid UTF-8.
pub(super) fn decode_legacy(text: &[u8], mode: TextDecoding) -> Option<Vec<u8>> {
    (mode == TextDecoding::Windows1252 || !utf8::is_valid(text)).then(|| utf8::from_cp1252(text))
}

fn read_payload(file: &mut dyn FsFile, out: &mut [u8]) -> Result<()> {
    if file.read_text(out)? != out.len() {
        return Err(Error::Failed);
    }
    Ok(())
}

fn write_payload(file: &mut dyn FsWrite, bytes: &[u8]) -> Result<()> {
    file.write_u32(u32::try_from(bytes.len()).map_err(|_| Error::Failed)?)?;
    if file.write_text(bytes)? < bytes.len() {
        return Err(Error::Failed);
    }
    Ok(())
}

/// The longest text read straight into its string's buffer. A longer one is read piece by piece first
/// ([`read_claimed`]), so that a damaged length does not reserve gigabytes (the largest, 0xffffffff, left no room
/// for the terminator and ended the game).
const DIRECT_LENGTH: u32 = 64 * 1024;

/// A payload of more than [`DIRECT_LENGTH`] bytes.
fn read_long(file: &mut dyn FsFile, length: u32) -> Result<Vec<u8>> {
    if length == u32::MAX {
        return Err(Error::Failed);
    }
    let mut bytes = Vec::new();
    read_claimed(&mut bytes, length as usize, Error::Failed, |out| file.read_text(out))?;
    Ok(bytes)
}

/// Load a saved wide string directly into a reusable buffer. Consume the entire
/// payload even when it contains an early NUL. On failure the target is empty.
pub fn load_wide_text(file: &mut dyn FsFile, text: &mut Vec<u8>) -> Result<()> {
    text.clear();
    let size = file.read_u32()?;
    read_text_of(file, size, text)
}

/// The `size` bytes after a stored length, up to their first NUL, converted when the file or the bytes ask for it.
fn read_text_of(file: &mut dyn FsFile, size: u32, text: &mut Vec<u8>) -> Result<()> {
    if let Err(error) = read_claimed(text, size as usize, Error::Failed, |out| file.read_text(out)) {
        text.clear();
        return Err(error);
    }
    text.truncate(until_nul(text).len());
    if let Some(converted) = decode_legacy(text, file.text_decoding()) {
        *text = converted;
    }
    Ok(())
}

/// Load a saved narrow string: [`load_wide_text`], except that a stored length of 0 is an empty string with no text
/// to read. (A wide string asks its file for the 0 bytes, which fails at the end of a file.)
pub fn load_text(file: &mut dyn FsFile, text: &mut Vec<u8>) -> Result<()> {
    text.clear();
    let length = file.read_u32()?;
    if length == 0 {
        return Ok(());
    }
    read_text_of(file, length, text)
}

/// Save the first NUL-delimited string. The byte count includes its terminator.
/// Keep the text in one write, including when the caller supplies a bare slice.
pub fn save_wide_text(file: &mut dyn FsWrite, text: &[u8]) -> Result<()> {
    if let Ok(terminated) = std::ffi::CStr::from_bytes_until_nul(text) {
        return write_payload(file, terminated.to_bytes_with_nul());
    }
    // Most names and chat lines fit in the original default buffer.
    let mut short = [0; 256];
    if text.len() < short.len() {
        short[..text.len()].copy_from_slice(text);
        return write_payload(file, &short[..=text.len()]);
    }
    let mut payload = Vec::with_capacity(text.len() + 1);
    payload.extend_from_slice(text);
    payload.push(0);
    write_payload(file, &payload)
}

/// `UString::Load(inFile)`: the stored length, then the text; on a failure the string is emptied.
pub(crate) fn ustring_load(s: &mut Record, file: &mut dyn FsFile) -> Result<()> {
    let result = file.read_u32().and_then(|length| {
        if length > DIRECT_LENGTH {
            let bytes = read_long(file, length)?;
            s.load_buffer(length).copy_from_slice(&bytes);
        } else if length != 0 {
            read_payload(file, s.load_buffer(length))?;
        }
        Ok(length)
    });
    let length = *result.as_ref().unwrap_or(&0);
    s.load_end(length != 0, length, file.text_decoding());
    result.map(drop)
}

/// `UString::Save(inFile)`: the length with the terminator, then the text and its terminator.
pub(crate) fn ustring_save(s: &Record, file: &mut dyn FsWrite) -> Result<()> {
    let length = s.length.wrapping_add(1);
    let bytes = if s.string.is_empty() { &[0u8][..] } else { &s.buf()[..length as usize] };
    write_payload(file, bytes)
}

/// `UWideString::Load(inFile)`: the byte size, then the bytes; on a failure the string is cleared.
pub(crate) fn uwstring_load(s: &mut WideRecord, file: &mut dyn FsFile) -> Result<()> {
    let result = file.read_u32().and_then(|size| {
        if size > DIRECT_LENGTH {
            let bytes = read_long(file, size)?;
            s.load_buffer(size).copy_from_slice(&bytes);
            s.load_end(size, file.text_decoding());
            return Ok(());
        }
        let read = file.read_text(s.load_buffer(size))?;
        s.load_end(size, file.text_decoding());
        if read != size as usize {
            return Err(Error::Failed);
        }
        Ok(())
    });
    if result.is_err() {
        s.clear();
    }
    result
}

/// `UWideString::Save` includes the terminal NUL in the stored size.
pub(crate) fn uwstring_save(s: &WideRecord, file: &mut dyn FsWrite) -> Result<()> {
    let size = s.bytes_to_save().wrapping_sub(4);
    let bytes = if s.string.is_empty() { &[0u8][..] } else { &s.buf()[..size as usize] };
    write_payload(file, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs::game_file::tests::with_file;

    #[test]
    fn borrowed_saves_match_legacy_payloads_and_write_boundaries() {
        let _g = crate::ustring::GOLDEN_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        for src in [&b""[..], b"x\0unused", "😀".as_bytes(), b"\xff", &[42; 255], &[43; 256], &[44; 300]] {
            let (status, bytes) = with_file(&[], |f| save_wide_text(f, src));
            assert_eq!(status, Ok(()));
            let (_, legacy) = with_file(&[], |f| uwstring_save(&WideRecord::from_bytes(src), f));
            assert_eq!(bytes.data, legacy.data);
            assert_eq!(bytes.log, legacy.log);
        }
        let (_, saved) = with_file(&[], |f| save_wide_text(f, "é".as_bytes()));
        assert_eq!(saved.data, [3, 0, 0, 0, 0xc3, 0xa9, 0]);
        assert_eq!(saved.log, ["write_u32 3", "write_text 3"]);
    }

    #[test]
    fn direct_load_consumes_the_whole_payload_and_clears_on_error() {
        let mut text = Vec::from(&b"previous"[..]);
        let (_, log) = with_file(&[4, 0, 0, 0, b'x', 0, b'y', b'z', 1, 0, 0, 0, 0xe9], |f| {
            load_wide_text(f, &mut text).unwrap();
            assert_eq!(text, b"x");
            load_wide_text(f, &mut text).unwrap();
            assert_eq!(text, "é".as_bytes());
        });
        assert_eq!(log.log, ["read_u32", "read_text 4", "read_u32", "read_text 1"]);
        let (short, _) = with_file(&[4, 0, 0, 0, b'x'], |f| load_wide_text(f, &mut text));
        assert_eq!(short, Err(Error::Failed));
        assert!(text.is_empty());
        text.push(42);
        let (missing, _) = with_file(&[], |f| load_wide_text(f, &mut text));
        assert_eq!(missing, Err(Error::EndOfFile));
        assert!(text.is_empty());
    }

    #[test]
    fn interleaved_saves_decode_header_and_chunk_text_from_their_own_files() {
        use crate::fs::{spec::MemoryFile, Chunk, GameFile, MemoryBuffer, TextDecoding};
        let _g = crate::ustring::GOLDEN_LOCK.lock().unwrap_or_else(|e| e.into_inner());

        // The same bytes encode one UTF-8 character or two Windows-1252
        // characters. Both saves use the same chunk layout version.
        let make = |mode| {
            let mut data = vec![3, 0, 0, 0, 0xc3, 0xa9, 0];
            for word in [1_u32, 0, 1, 6] {
                data.extend(word.to_le_bytes());
            }
            data.extend([2, 0, 0, 0, 0xc3, 0xa9]);
            let mut file = MemoryBuffer::over(data.into_boxed_slice(), 64, false);
            file.set_text_decoding(mode);
            MemoryFile::new(file)
        };
        let mut old = make(TextDecoding::Windows1252);
        let mut new = make(TextDecoding::Auto);
        let old_file = GameFile::of_memory(&mut old);
        let new_file = GameFile::of_memory(&mut new);
        let mut name = Record::new();
        assert_eq!(ustring_load(&mut name, old_file), Ok(()));
        assert_eq!(name.as_bytes(), "\u{c3}\u{a9}".as_bytes());
        assert_eq!(ustring_load(&mut name, new_file), Ok(()));
        assert_eq!(name.as_bytes(), "é".as_bytes());

        let mut old_chunk = Chunk::new();
        let mut new_chunk = Chunk::new();
        assert_eq!(old_chunk.load_from_file(old_file), Ok(()));
        assert_eq!(new_chunk.load_from_file(new_file), Ok(()));
        let mut text = WideRecord::new();
        // A preview reads the payload directly even after the source goes away.
        drop(old);
        assert_eq!(uwstring_load(&mut text, new_chunk.payload_mut().unwrap()), Ok(()));
        assert_eq!(text.as_bytes(), "é".as_bytes());
        assert_eq!(uwstring_load(&mut text, old_chunk.payload_mut().unwrap()), Ok(()));
        assert_eq!(text.as_bytes(), "\u{c3}\u{a9}".as_bytes());
    }

    #[test]
    fn a_ustring_saves_and_loads_its_length_and_text() {
        let _g = crate::ustring::GOLDEN_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut s = Record::from_str_bytes("abc");
        let (r, m) = with_file(&[], |f| ustring_save(&s, f));
        assert_eq!(r, Ok(()));
        assert_eq!(m.data, [4, 0, 0, 0, b'a', b'b', b'c', 0]);
        assert_eq!(m.log, ["write_u32 4", "write_text 4"]);
        let mut t = Record::from_str_bytes("");
        let (r, m) = with_file(&m.data, |f| ustring_load(&mut t, f));
        assert_eq!((r, t.length), (Ok(()), 3));
        assert_eq!(m.log, ["read_u32", "read_text 4"]);
        // a short text fails and empties the string
        let (r, _) = with_file(&[9, 0, 0, 0, b'x'], |f| ustring_load(&mut t, f));
        assert_eq!((r, t.length), (Err(Error::Failed), 0));
        // an empty file: the length's read fails
        let (r, m) = with_file(&[], |f| ustring_load(&mut t, f));
        assert_eq!((r, t.length, m.log.len()), (Err(Error::EndOfFile), 0, 1));
        s.free_buffer();
        t.free_buffer();
    }

    #[test]
    fn a_wide_string_saves_and_loads_its_bytes() {
        let _g = crate::ustring::GOLDEN_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut s = WideRecord::from_str_bytes("hello");
        let (r, m) = with_file(&[], |f| uwstring_save(&s, f));
        assert_eq!(r, Ok(()));
        assert_eq!(&m.data[..4], &(m.data.len() as u32 - 4).to_le_bytes());
        assert_eq!(m.log.len(), 2);
        let mut t = WideRecord::from_str_bytes("");
        let (r, _) = with_file(&m.data, |f| uwstring_load(&mut t, f));
        assert_eq!((r, t.length), (Ok(()), 5));
        let (r, _) = with_file(&[9, 0, 0, 0, b'x'], |f| uwstring_load(&mut t, f));
        assert_eq!((r, t.length), (Err(Error::Failed), 0));
        s.free_buffer();
        t.free_buffer();
    }

    /// A string whose stored length runs past the file is an error and an empty string, whatever the length: the
    /// largest one panicked, and any large one allocated what it claimed.
    #[test]
    fn a_damaged_length_is_an_error() {
        let _g = crate::ustring::GOLDEN_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        for length in [4u32, DIRECT_LENGTH, DIRECT_LENGTH + 1, i32::MAX as u32, u32::MAX - 1, u32::MAX] {
            let mut data = length.to_le_bytes().to_vec();
            data.extend(b"abc");
            let mut narrow = Record::from_str_bytes("before");
            let (r, _) = with_file(&data, |f| ustring_load(&mut narrow, f));
            assert_eq!((r, narrow.as_bytes()), (Err(Error::Failed), &b""[..]), "{length:#x}");
            let mut wide = WideRecord::from_str_bytes("before");
            let (r, _) = with_file(&data, |f| uwstring_load(&mut wide, f));
            assert_eq!((r, wide.as_bytes()), (Err(Error::Failed), &b""[..]), "{length:#x}");
            let mut text = b"before".to_vec();
            let (r, _) = with_file(&data, |f| load_wide_text(f, &mut text));
            assert_eq!((r, text), (Err(Error::Failed), Vec::new()), "{length:#x}");
            let mut text = b"before".to_vec();
            let (r, _) = with_file(&data, |f| load_text(f, &mut text));
            assert_eq!((r, text), (Err(Error::Failed), Vec::new()), "{length:#x}");
        }
    }

    /// [`ByteText`] reads and writes a file exactly as the narrow class did: the same results, text, bytes and calls.
    #[test]
    fn a_byte_text_loads_and_saves_as_the_narrow_string() {
        use crate::ustring::ByteText;
        let _g = crate::ustring::GOLDEN_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let stored = |length: u32, text: &[u8]| [&length.to_le_bytes()[..], text].concat();
        let long = vec![b'q'; DIRECT_LENGTH as usize + 9];
        for data in [
            vec![],
            vec![1, 0],
            stored(0, b""),
            stored(0, b"next"),
            stored(1, b"\0"),
            stored(4, b"abc\0"),
            stored(3, b"abc"),
            stored(6, b"ab\0cd\0next"),
            stored(4, "\u{e9}t".as_bytes()),
            stored(4, "\u{e9}t\0".as_bytes()),
            stored(3, b"\xe9\xff\0"),
            stored(3, b"a\xe2\x82"),
            stored(9, b"short"),
            stored(long.len() as u32, &long),
        ] {
            let mut old = Record::from_str_bytes("before");
            let mut new = ByteText::from_bytes(b"before");
            let (was, was_log) = with_file(&data, |f| ustring_load(&mut old, f));
            let (is, is_log) = with_file(&data, |f| new.load(f));
            let shown = &data[..data.len().min(16)];
            assert_eq!((is, new.bytes(), is_log.log), (was, old.as_bytes(), was_log.log), "{shown:?}");
        }
        for text in [&b""[..], b"abc", b"a\0b", b"\xe9", "\u{20ac}".as_bytes(), &[b'n'; 255], &[b'n'; 256], &long] {
            let (was, was_file) = with_file(&[], |f| ustring_save(&Record::from_bytes(text), f));
            let (is, is_file) = with_file(&[], |f| ByteText::from_bytes(text).save(f));
            assert_eq!((is, is_file.data, is_file.log), (was, was_file.data, was_file.log));
        }
        // the form itself, for when there is no class left to compare with
        assert_eq!(with_file(&[], |f| ByteText::from_bytes(b"\xe9b").save(f)).1.data, [3, 0, 0, 0, 0xe9, b'b', 0]);
        assert_eq!(with_file(&[], |f| ByteText::new().save(f)).1.data, [1, 0, 0, 0, 0]);
    }

    /// A long text is read whole, in pieces.
    #[test]
    fn a_long_text_is_read_in_pieces() {
        let _g = crate::ustring::GOLDEN_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let text: Vec<u8> = (0..150_000).map(|i| b'a' + (i % 23) as u8).collect();
        let mut data = (text.len() as u32).to_le_bytes().to_vec();
        data.extend(&text);
        let mut narrow = Record::new();
        let (r, log) = with_file(&data, |f| ustring_load(&mut narrow, f));
        assert_eq!((r, narrow.length), (Ok(()), 150_000));
        assert_eq!(narrow.as_bytes(), text);
        assert_eq!(log.log, ["read_u32", "read_text 65536", "read_text 65536", "read_text 18928"]);
        let mut wide = WideRecord::new();
        assert_eq!(with_file(&data, |f| uwstring_load(&mut wide, f)).0, Ok(()));
        assert_eq!(wide.as_bytes(), text);
    }
}
