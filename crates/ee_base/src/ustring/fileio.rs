//! `UString::Load`/`Save` and `UWideString::Load`/`Save` (the inline bodies of `include/lle/FSFile.h`): a 32-bit
//! length and the text through [`FsFile`] and [`FsWrite`].

use super::{until_nul, Record, WideRecord};
use crate::fs::{Error, FsFile, FsWrite, Result, TextDecoding};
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

/// Load a saved wide string directly into a reusable buffer. Consume the entire
/// payload even when it contains an early NUL. On failure the target is empty.
pub fn load_wide_text(file: &mut dyn FsFile, text: &mut Vec<u8>) -> Result<()> {
    text.clear();
    let size = file.read_u32()? as usize;
    text.try_reserve(size).map_err(|_| Error::Failed)?;
    text.resize(size, 0);
    if let Err(error) = read_payload(file, text) {
        text.clear();
        return Err(error);
    }
    text.truncate(until_nul(text).len());
    if let Some(converted) = decode_legacy(text, file.text_decoding()) {
        *text = converted;
    }
    Ok(())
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
        if length != 0 {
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
}
