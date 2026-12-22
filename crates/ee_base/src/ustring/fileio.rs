//! The saved form of a text, which the original's `UString` and `UWideString` shared: a 32-bit byte count with the
//! terminator, then the bytes and the terminator.

use super::until_nul;

use crate::fs::{read_claimed, Error, FsFile, FsWrite, Result, TextDecoding};
use crate::plat_core::utf8;

/// Old saves explicitly use Windows-1252. Auto mode preserves valid UTF-8.
fn decode_legacy(text: &[u8], mode: TextDecoding) -> Option<Vec<u8>> {
    (mode == TextDecoding::Windows1252 || !utf8::is_valid(text)).then(|| utf8::from_cp1252(text))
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs::game_file::tests::with_file;
    use crate::ustring::ByteText;

    /// A stored length and the bytes after it.
    fn stored(length: u32, text: &[u8]) -> Vec<u8> {
        [&length.to_le_bytes()[..], text].concat()
    }

    /// The saved bytes and the calls that write them: the count with the terminator, then the text in one write.
    #[test]
    fn a_text_is_saved_with_its_terminator_in_two_writes() {
        for (text, kept) in [
            (&b""[..], 0),
            (b"abc", 3),
            (b"x\0unused", 1),
            (b"\0", 0),
            ("\u{1f600}".as_bytes(), 4),
            (b"\xff", 1),
            (&[42; 254], 254),
            (&[42; 255], 255),
            (&[43; 256], 256),
            (&[44; 300], 300),
            (&[45; 70_000], 70_000),
        ] {
            let count = kept as u32 + 1;
            let want = stored(count, &[&text[..kept], b"\0"].concat());
            let calls = [format!("write_u32 {count}"), format!("write_text {count}")];
            let (result, file) = with_file(&[], |f| save_wide_text(f, text));
            assert_eq!((result, &file.data), (Ok(()), &want));
            assert_eq!(file.log, calls);
            let (result, file) = with_file(&[], |f| ByteText::from_bytes(text).save(f));
            assert_eq!((result, &file.data), (Ok(()), &want));
            assert_eq!(file.log, calls);
        }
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
        let mut name = ByteText::new();
        assert_eq!(name.load(old_file), Ok(()));
        assert_eq!(name.bytes(), "\u{c3}\u{a9}".as_bytes());
        assert_eq!(name.load(new_file), Ok(()));
        assert_eq!(name.bytes(), "é".as_bytes());

        let mut old_chunk = Chunk::new();
        let mut new_chunk = Chunk::new();
        assert_eq!(old_chunk.load_from_file(old_file), Ok(()));
        assert_eq!(new_chunk.load_from_file(new_file), Ok(()));
        let mut text = Vec::new();
        // A preview reads the payload directly even after the source goes away.
        drop(old);
        assert_eq!(load_wide_text(new_chunk.payload_mut().unwrap(), &mut text), Ok(()));
        assert_eq!(text, "é".as_bytes());
        assert_eq!(load_wide_text(old_chunk.payload_mut().unwrap(), &mut text), Ok(()));
        assert_eq!(text, "\u{c3}\u{a9}".as_bytes());
    }

    /// What each stored form loads as, and the reads that ask for it. The narrow and the wide form differ in one
    /// case: for a length of 0 only the wide one goes on to read.
    #[test]
    fn a_stored_text_loads_up_to_its_first_nul() {
        for (data, text, asked) in [
            (stored(1, b"\0"), &b""[..], 1),
            (stored(4, b"abc\0"), b"abc", 4),
            (stored(3, b"abc"), b"abc", 3),
            (stored(6, b"ab\0cd\0next"), b"ab", 6),
            (stored(4, "\u{e9}t\0".as_bytes()), "\u{e9}t".as_bytes(), 4),
            // not UTF-8: read as Windows-1252
            (stored(3, b"\xe9\xff\0"), "\u{e9}\u{ff}".as_bytes(), 3),
            (stored(3, b"a\xe2\x82"), "a\u{e2}\u{201a}".as_bytes(), 3),
        ] {
            for load in [load_text, load_wide_text] {
                let mut got = b"before".to_vec();
                let (result, file) = with_file(&data, |f| load(f, &mut got));
                assert_eq!((result, &got[..]), (Ok(()), text), "{data:?}");
                assert_eq!(file.log, ["read_u32".to_owned(), format!("read_text {asked}")], "{data:?}");
            }
        }
        let mut got = b"before".to_vec();
        let (result, file) = with_file(&stored(0, b"next"), |f| load_text(f, &mut got));
        assert_eq!((result, got.len(), file.log), (Ok(()), 0, vec!["read_u32".to_owned()]));
    }

    /// A string whose stored length runs past the file is an error and an empty string, whatever the length: the
    /// largest one panicked, and any large one allocated what it claimed.
    #[test]
    fn a_damaged_length_is_an_error() {
        for length in [4u32, 64 * 1024, 64 * 1024 + 1, i32::MAX as u32, u32::MAX - 1, u32::MAX] {
            for load in [load_text, load_wide_text] {
                let mut text = b"before".to_vec();
                let (result, _) = with_file(&stored(length, b"abc"), |f| load(f, &mut text));
                assert_eq!((result, text), (Err(Error::Failed), Vec::new()), "{length:#x}");
            }
        }
        for data in [vec![], vec![1, 0]] {
            let mut text = ByteText::from_bytes(b"before");
            let (result, file) = with_file(&data, |f| text.load(f));
            assert_eq!((result, text.len(), file.log.len()), (Err(Error::EndOfFile), 0, 1));
        }
    }

    /// A long text is read whole, in pieces.
    #[test]
    fn a_long_text_is_read_in_pieces() {
        let text: Vec<u8> = (0..150_000).map(|i| b'a' + (i % 23) as u8).collect();
        let data = stored(text.len() as u32, &text);
        for load in [load_text, load_wide_text] {
            let mut got = Vec::new();
            let (result, file) = with_file(&data, |f| load(f, &mut got));
            assert_eq!(result, Ok(()));
            assert_eq!(got, text);
            assert_eq!(file.log, ["read_u32", "read_text 65536", "read_text 65536", "read_text 18928"]);
        }
    }
}
