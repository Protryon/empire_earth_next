//! `FSArchive`: the ".ssa" package: `"ssar"`, version, reserved dword, a FAT (name, start, end, length per file, sorted),
//! the tag table, the compressed files. The directory walk, `FSFileSpec` handling and the file mapping stay in
//! `FSArchive.cpp`.

#![deny(unsafe_op_in_unsafe_fn)]

use std::collections::BTreeMap;

use crate::codec::compression;
use crate::plat_core::utf8;

use crate::fs::error::{Error, Result};
use crate::fs::file::{read_claimed, FsFile, FsWrite};
use crate::fs::memfile::MemoryBuffer;

/// cbindgen:ignore
pub const ARCHIVE_IDENTIFIER: u32 = 0x7373_6172; // 'ssar'
/// cbindgen:ignore
pub const ARCHIVE_VERSION: u32 = 1;
/// cbindgen:ignore
pub const ARCHIVE_RESERVED: u32 = 0;

/// An `FSArchive::ArchivedFile` (`mStart`, `mEnd`, `mLength`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FatEntry {
    pub start: i32,
    pub end: i32,
    pub length: i32,
}

/// A tag's key: `UWideString` bytes with the terminator kept for the platform's multibyte compares and sizes.
#[derive(Clone, Debug)]
pub struct TagKey(Vec<u8>);

impl TagKey {
    fn new(bytes: &[u8]) -> Self {
        let mut key = bytes.to_vec();
        key.push(0);
        TagKey(key)
    }
    fn content(&self) -> &[u8] {
        let end = self.0.iter().position(|&b| b == 0).unwrap_or(self.0.len());
        &self.0[..end]
    }
}

impl PartialEq for TagKey {
    fn eq(&self, other: &Self) -> bool {
        // `operator<` is PlatMbsCmp, as in `std::map<UWideString, ...>`
        mbs_cmp(self, other) == 0
    }
}
impl Eq for TagKey {}
impl PartialOrd for TagKey {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for TagKey {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        mbs_cmp(self, other).cmp(&0)
    }
}

fn mbs_cmp(a: &TagKey, b: &TagKey) -> i32 {
    utf8::compare(a.content(), b.content()).signum()
}

/// `GetBytesUsedToSave` of a `UWideString`: the byte count of its characters + a dword + the terminator.
fn tag_save_size(key: &TagKey) -> usize {
    let content = key.content();
    utf8::bytes_of_chars(content, utf8::char_len(content)) + 5
}

/// The bytes a `UWideString::Save` writes after its size dword.
fn tag_bytes(key: &TagKey) -> &[u8] {
    let content = key.content();
    let characters = utf8::char_len(content);
    let length = utf8::bytes_of_chars(content, characters) + 1;
    &key.0[..length.min(key.0.len())]
}

fn write_tag<F: FsWrite + ?Sized>(file: &mut F, key: &TagKey) -> Result<()> {
    let bytes = tag_bytes(key);
    file.write_u32(bytes.len() as u32)?;
    if file.write_bytes(bytes)? < bytes.len() {
        return Err(Error::Failed);
    }
    Ok(())
}

/// `UWideString::Load`: a size, then that many bytes, kept up to the first NUL.
fn read_tag<F: FsFile + ?Sized>(file: &mut F) -> Result<Vec<u8>> {
    let size = file.read_u32()?;
    let mut bytes = Vec::new();
    read_claimed(&mut bytes, size as usize, Error::Failed, |out| file.read_bytes(out))?;
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    bytes.truncate(end);
    Ok(bytes)
}

/// `UString::Load`: a length (0 reads nothing and gives an empty string), then that many bytes up to the first NUL.
fn read_ustring<F: FsFile + ?Sized>(file: &mut F) -> Result<Vec<u8>> {
    let length = file.read_u32()?;
    if length == 0 {
        return Ok(Vec::new());
    }
    let mut bytes = Vec::new();
    read_claimed(&mut bytes, length as usize, Error::Failed, |out| file.read_bytes(out))?;
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    bytes.truncate(end);
    Ok(bytes)
}

/// `UString::Tokenize("*")` on bytes: splits at `*`, skipping empty tokens.
pub fn tokenize_star(pattern: &[u8]) -> Vec<Vec<u8>> {
    let mut tokens = Vec::new();
    let mut start = None;
    for i in 0..=pattern.len() {
        let separator = i == pattern.len() || pattern[i] == b'*';
        match (start, separator) {
            (None, false) => start = Some(i),
            (Some(s), true) => {
                tokens.push(pattern[s..i].to_vec());
                start = None;
            }
            _ => {}
        }
    }
    tokens
}

/// `UString::Find`: the first position at or after `start` where `needle` occurs, `haystack.len()` when not found.
fn find_from(haystack: &[u8], needle: &[u8], start: usize) -> usize {
    if needle.len() <= haystack.len().wrapping_sub(start) {
        for i in start..=haystack.len() - needle.len() {
            if haystack[i..].starts_with(needle) {
                return i;
            }
        }
    }
    haystack.len()
}

/// `FSArchive::ListFiles`' test of one file name against the `*` tokens.
fn name_matches(name: &[u8], tokens: &[Vec<u8>]) -> bool {
    let mut offset = 0;
    for token in tokens {
        if offset >= name.len() {
            return false;
        }
        let found = find_from(name, token, offset);
        if found >= name.len() {
            return false;
        }
        offset = found + token.len();
    }
    true
}

/// `FSArchive`'s tables.
#[derive(Clone, Default)]
pub struct Archive {
    fat: BTreeMap<Vec<u8>, FatEntry>,
    tags: BTreeMap<TagKey, Vec<u8>>,
}

impl Archive {
    pub fn new() -> Self {
        Archive::default()
    }

    /// `Reset`'s part: empties the file table (the facade unmaps and closes the file).
    pub fn clear_fat(&mut self) {
        self.fat.clear();
    }

    pub fn clear_tags(&mut self) {
        self.tags.clear();
    }

    /// `std::map::insert`: an existing name keeps its entry.
    pub fn fat_insert(&mut self, name: &[u8], entry: FatEntry) {
        self.fat.entry(name.to_vec()).or_insert(entry);
    }

    pub fn fat_find(&self, name: &[u8]) -> Option<FatEntry> {
        self.fat.get(name).copied()
    }

    pub fn fat_len(&self) -> usize {
        self.fat.len()
    }

    /// Visits the entries in name order.
    pub fn for_each_fat(&self, mut visit: impl FnMut(&[u8], FatEntry)) {
        for (name, entry) in &self.fat {
            visit(name, *entry);
        }
    }

    /// `ComputeFATSize`: a dword plus, per file, the `UString` save size and three dwords.
    pub fn fat_size(&self) -> u32 {
        let mut size: u32 = 4;
        for name in self.fat.keys() {
            size += name.len() as u32 + 5 + 12;
        }
        size
    }

    /// `ComputeTagsSize`.
    pub fn tags_size(&self) -> u32 {
        let mut size: u32 = 4;
        for (key, value) in &self.tags {
            size += tag_save_size(key) as u32 + tag_save_size(&TagKey::new(value)) as u32;
        }
        size
    }

    /// `SetFATFileOffsets`: lays the files out one after another from `offset`.
    pub fn set_file_offsets(&mut self, offset: u32) {
        let mut offset = offset;
        for entry in self.fat.values_mut() {
            entry.start = offset as i32;
            // unsigned words in the file: a member may lie past 2 GiB
            let next = offset.wrapping_add(entry.length as u32);
            entry.end = if entry.length > 0 { next.wrapping_sub(1) } else { offset } as i32;
            offset = next;
        }
    }

    /// `WriteHeader`.
    pub fn write_header<F: FsWrite + ?Sized>(&self, file: &mut F) -> Result<()> {
        file.write_u32(ARCHIVE_IDENTIFIER)?;
        file.write_u32(ARCHIVE_VERSION)?;
        file.write_u32(ARCHIVE_RESERVED)
    }

    /// `ReadHeader`.
    pub fn read_header<F: FsFile + ?Sized>(&self, file: &mut F) -> Result<()> {
        if file.read_u32()? != ARCHIVE_IDENTIFIER {
            return Err(Error::Failed);
        }
        if file.read_u32()? != ARCHIVE_VERSION {
            return Err(Error::Failed);
        }
        if file.read_u32()? != ARCHIVE_RESERVED {
            return Err(Error::Failed);
        }
        Ok(())
    }

    /// `WriteFAT`: stops at the first write error.
    pub fn write_fat<F: FsWrite + ?Sized>(&self, file: &mut F) -> Result<()> {
        file.write_u32(self.fat_size() - 4)?;
        for (name, entry) in &self.fat {
            // `UString::Save`: length with the terminator, then the bytes and the terminator
            let mut bytes = name.clone();
            bytes.push(0);
            file.write_u32(bytes.len() as u32)?;
            if file.write_bytes(&bytes)? < bytes.len() {
                return Err(Error::Failed);
            }
            file.write_u32(entry.start as u32)?;
            file.write_u32(entry.end as u32)?;
            file.write_u32(entry.length as u32)?;
        }
        Ok(())
    }

    /// `ReadFAT`: stops at the first read error (the entry being read is dropped).
    pub fn read_fat<F: FsFile + ?Sized>(&mut self, file: &mut F) -> Result<()> {
        let fat_size = file.read_u32()?;
        let mut position = 0u32;
        while position < fat_size {
            let name = read_ustring(file)?;
            // the original's count: the name's strlen + 5 (not the stored length), then the three dwords
            position = position.wrapping_add(name.len() as u32).wrapping_add(5);
            let start = file.read_u32()? as i32;
            let end = file.read_u32()? as i32;
            let length = file.read_u32()? as i32;
            position = position.wrapping_add(12);
            self.fat.entry(name).or_insert(FatEntry { start, end, length });
        }
        Ok(())
    }

    /// `WriteTags`: every tag written; the last tag's write error (the count's stops at once).
    pub fn write_tags<F: FsWrite + ?Sized>(&self, file: &mut F) -> Result<()> {
        file.write_u32(self.tags.len() as u32)?;
        let mut result = Ok(());
        for (key, value) in &self.tags {
            result = write_tag(file, key).and_then(|()| write_tag(file, &TagKey::new(value)));
        }
        result
    }

    /// `ReadTags`: stops at the first read error.
    pub fn read_tags<F: FsFile + ?Sized>(&mut self, file: &mut F) -> Result<()> {
        self.tags.clear();
        let count = file.read_u32()?;
        for _ in 0..count {
            let name = read_tag(file)?;
            let value = read_tag(file)?;
            self.set_tag(&name, &value);
        }
        Ok(())
    }

    /// `GetTag`: the value, `None` when absent.
    pub fn get_tag(&self, name: &[u8]) -> Option<&[u8]> {
        self.tags.get(&TagKey::new(name)).map(Vec::as_slice)
    }

    /// `SetTag`: an empty value removes the tag.
    pub fn set_tag(&mut self, name: &[u8], value: &[u8]) {
        let key = TagKey::new(name);
        self.tags.remove(&key);
        if !value.is_empty() {
            self.tags.insert(key, value.to_vec());
        }
    }

    /// `ReadFATFile`: a memory file for one archive member, decompressed when compressed. An entry outside the view
    /// fails with an empty file (C++ read past the mapping); the error of a failed decompression is returned with
    /// the (partial) file, as C++ did.
    pub fn read_member(view: &[u8], entry: FatEntry) -> (MemoryBuffer, Result<()>) {
        let start = entry.start as u32 as usize;
        let length = entry.length as u32 as usize;
        let Some(data) = start.checked_add(length).and_then(|end| view.get(start..end)) else {
            return (MemoryBuffer::over(Vec::new().into_boxed_slice(), 1000, true), Err(Error::Failed));
        };
        let (result, buffer) = if compression::is_compressed(data) {
            match compression::output_buffer(data) {
                Ok(mut buffer) => {
                    let result = compression::decompress(data, &mut buffer);
                    (result.map(drop).map_err(Error::from), buffer.into_boxed_slice())
                }
                Err(error) => (Err(error.into()), Box::default()),
            }
        } else {
            (Ok(()), data.to_vec().into_boxed_slice())
        };
        (MemoryBuffer::over(buffer, 1000, true), result)
    }

    /// `ListFiles`' selection: the names matching a `*` pattern, in order.
    pub fn list_matching(&self, pattern: &[u8]) -> Vec<Vec<u8>> {
        let tokens = tokenize_star(pattern);
        self.fat.keys().filter(|name| name_matches(name, &tokens)).cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs::error::status_code;
    use crate::fs::file::tests::ScriptFile;

    fn hex(s: &str) -> Vec<u8> {
        (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
    }

    fn golden(kind: &str, name: &str) -> Vec<Vec<String>> {
        include_str!("golden_fs.txt")
            .lines()
            .filter_map(|l| {
                let f: Vec<String> = l.split('\t').map(str::to_string).collect();
                (f[0] == kind && (name.is_empty() || f[1] == name)).then_some(f)
            })
            .collect()
    }

    /// The C++ driver's files: the same patterns as the bytes in `golden_fs.txt`.
    fn pat(n: u32, a: u32) -> Vec<u8> {
        (0..n).map(|i| ((i * a + (i >> 3)) & 0xff) as u8).collect()
    }

    type Case<'a> = (&'a str, Vec<(&'a str, Vec<u8>)>, u32);

    #[allow(clippy::type_complexity)]
    fn image(files: &[(&str, Vec<u8>)], level: u32) -> (Archive, Vec<u8>) {
        let mut archive = Archive::new();
        archive.set_tag(b"Name", b"Foo Bar");
        archive.set_tag(b"Empty", b"");
        archive.set_tag(b"Zeta", b"9");
        for (name, data) in files {
            let mut f = MemoryBuffer::new(1000, true, 1);
            f.write(data).unwrap();
            let length = f.compress(level).unwrap();
            archive.fat_insert(name.as_bytes(), FatEntry { start: 0, end: 0, length: length as i32 });
        }
        archive.set_file_offsets(archive.tags_size() + archive.fat_size() + 12);
        let mut out = MemoryBuffer::new(1000, true, 1);
        assert_eq!(archive.write_header(&mut out), Ok(()));
        assert_eq!(archive.write_fat(&mut out), Ok(()));
        assert_eq!(archive.write_tags(&mut out), Ok(()));
        for (name, data) in files {
            let mut f = MemoryBuffer::new(1000, true, 1);
            f.write(data).unwrap();
            let length = f.compress(level).unwrap();
            assert_eq!(length as i32, archive.fat_find(name.as_bytes()).unwrap().length);
            out.write(f.contents()).unwrap();
        }
        (archive, out.contents().to_vec())
    }

    #[test]
    fn archive_bytes_equal_the_cpp_create() {
        let cases: [Case; 3] = [
            (
                "rec4k",
                vec![
                    ("alpha.txt", pat(40, 1)),
                    ("beta.bin", pat(2000, 5)),
                    ("empty.txt", Vec::new()),
                    ("sub\\one.dat", pat(9, 7)),
                ],
                0x1000,
            ),
            ("flat1k", vec![("alpha.txt", pat(40, 1)), ("beta.bin", pat(2000, 5)), ("empty.txt", Vec::new())], 0x400),
            ("txt2k", vec![("alpha.txt", pat(40, 1)), ("empty.txt", Vec::new())], 0x800),
        ];
        for (name, files, level) in cases {
            let (_, bytes) = image(&files, level);
            assert_eq!(hex(&golden("arch-file", name)[0][2]), bytes, "{name}");
        }
    }

    #[test]
    fn open_finds_files_tags_and_lists_like_the_cpp() {
        for (name, g) in [("rec4k", 3usize), ("flat1k", 2), ("txt2k", 2)] {
            let bytes = hex(&golden("arch-file", name)[0][2]);
            let mut archive = Archive::new();
            let mut f = MemoryBuffer::over(bytes.clone().into_boxed_slice(), 1000, true);
            assert_eq!(archive.read_header(&mut f), Ok(()));
            assert_eq!(archive.read_fat(&mut f), Ok(()));
            assert_eq!(archive.read_tags(&mut f), Ok(()));
            assert_eq!(archive.get_tag(b"Name"), Some(&b"Foo Bar"[..]));
            assert_eq!(golden("arch-tag", name)[0][3], "Foo Bar");
            assert_eq!(archive.get_tag(b"Empty"), None);
            assert!(archive.fat_find(b"alpha.txt").is_some() && g > 1);
            let listed: Vec<String> =
                archive.list_matching(b"*.txt").iter().map(|n| String::from_utf8_lossy(n).into_owned()).collect();
            let expected = golden("arch-list", name)[0][2..].to_vec();
            assert_eq!(listed, expected);
            let listed2: Vec<String> =
                archive.list_matching(b"sub*one*").iter().map(|n| String::from_utf8_lossy(n).into_owned()).collect();
            assert_eq!(listed2, golden("arch-list2", name)[0][2..].to_vec());
            assert!(archive.list_matching(b"ALPHA").is_empty());
            for line in golden("arch-find", name) {
                let name = line[2].to_lowercase();
                match archive.fat_find(name.as_bytes()) {
                    Some(entry) => {
                        let (file, result) = Archive::read_member(&bytes, entry);
                        assert_eq!(status_code(&result).to_string(), line[3]);
                        assert_eq!(file.length().to_string(), line[4]);
                        assert_eq!(hex(&line[5]), file.contents());
                    }
                    None => assert_eq!(line[3], Error::NotFound.code().to_string()),
                }
            }
        }
    }

    #[test]
    fn a_wrong_identifier_or_version_fails_like_the_cpp() {
        let bytes = hex(&golden("arch-file", "txt2k")[0][2]);
        let mut wrong = bytes.clone();
        wrong[0] = b'X';
        let archive = Archive::new();
        assert_eq!(
            status_code(&archive.read_header(&mut ScriptFile::with(wrong))).to_string(),
            golden("arch-badmagic", "")[0][1]
        );
        let mut wrong = bytes;
        wrong[4] = 2;
        assert_eq!(
            status_code(&archive.read_header(&mut ScriptFile::with(wrong))).to_string(),
            golden("arch-badversion", "")[0][1]
        );
    }

    #[test]
    fn fat_insert_keeps_the_first_entry() {
        let mut a = Archive::new();
        a.fat_insert(b"x", FatEntry { start: 1, end: 1, length: 1 });
        a.fat_insert(b"x", FatEntry { start: 2, end: 2, length: 2 });
        assert_eq!(a.fat_find(b"x").unwrap().start, 1);
    }

    #[test]
    fn tags_set_replace_and_remove() {
        let mut a = Archive::new();
        a.set_tag(b"k", b"1");
        a.set_tag(b"k", b"2");
        assert_eq!(a.get_tag(b"k"), Some(&b"2"[..]));
        a.set_tag(b"k", b"");
        assert_eq!(a.get_tag(b"k"), None);
    }

    #[test]
    fn empty_entries_and_offsets_end_at_their_start() {
        let mut a = Archive::new();
        a.fat_insert(b"a", FatEntry { start: 0, end: 0, length: 0 });
        a.fat_insert(b"b", FatEntry { start: 0, end: 0, length: 3 });
        a.set_file_offsets(100);
        assert_eq!(a.fat_find(b"a").unwrap(), FatEntry { start: 100, end: 100, length: 0 });
        assert_eq!(a.fat_find(b"b").unwrap(), FatEntry { start: 100, end: 102, length: 3 });
        // the words past 2 GiB
        let mut a = Archive::new();
        a.fat_insert(b"a", FatEntry { start: 0, end: 0, length: i32::MAX });
        a.fat_insert(b"b", FatEntry { start: 0, end: 0, length: 3 });
        a.set_file_offsets(100);
        assert_eq!(a.fat_find(b"a").unwrap().end as u32, 0x7fff_ffff + 99);
        let b = a.fat_find(b"b").unwrap();
        assert_eq!((b.start as u32, b.end as u32), (0x7fff_ffff + 100, 0x7fff_ffff + 102));
    }

    #[test]
    fn read_member_rejects_entries_outside_the_view() {
        let (file, result) = Archive::read_member(&[0, 1, 2], FatEntry { start: 10, end: 11, length: 2 });
        assert_eq!(result, Err(Error::Failed));
        assert_eq!(file.length(), 0);
    }

    #[test]
    fn tokenize_star_equals_the_cpp_rules() {
        assert_eq!(tokenize_star(b"*.txt"), vec![b".txt".to_vec()]);
        assert_eq!(tokenize_star(b"a*b**c"), vec![b"a".to_vec(), b"b".to_vec(), b"c".to_vec()]);
        assert!(tokenize_star(b"***").is_empty());
        assert!(tokenize_star(b"").is_empty());
    }

    #[test]
    fn name_matching_rules() {
        let t = tokenize_star(b"a*c");
        assert!(name_matches(b"abc", &t));
        assert!(!name_matches(b"ab", &t));
        assert!(!name_matches(b"xbc", &[b"a".to_vec()]));
        // no tokens match everything
        assert!(name_matches(b"anything", &[]));
    }

    #[test]
    fn read_fat_stops_at_the_first_error_and_at_the_table_end() {
        let mut archive = Archive::new();
        // FAT of 21 bytes: one entry "a" (5 + 1 + 12 = 18... the original's count is name + 5 + 12) then a second that is
        // never reached because position >= size
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&18u32.to_le_bytes());
        bytes.extend_from_slice(&2u32.to_le_bytes());
        bytes.extend_from_slice(b"a\0");
        for v in [1u32, 2, 3] {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        // garbage that would be read if the size bound failed
        bytes.extend_from_slice(&999u32.to_le_bytes());
        let mut f = ScriptFile::with(bytes);
        assert_eq!(archive.read_fat(&mut f), Ok(()));
        assert_eq!(archive.fat_len(), 1);
        assert_eq!(archive.fat_find(b"a").unwrap(), FatEntry { start: 1, end: 2, length: 3 });
        // a failing name read ends the loop with its error
        let mut archive = Archive::new();
        let mut f = ScriptFile::with(vec![100, 0, 0, 0]);
        assert_eq!(archive.read_fat(&mut f), Err(Error::EndOfFile));
        assert_eq!(archive.fat_len(), 0);
    }

    #[test]
    fn write_fat_and_tags_pass_errors_through() {
        let mut a = Archive::new();
        a.fat_insert(b"a", FatEntry { start: 1, end: 2, length: 3 });
        for failing in 0..5 {
            let mut f = ScriptFile::failing_at(failing);
            assert_eq!(a.write_fat(&mut f), Err(Error::Failed), "op {failing}");
        }
        let mut a = Archive::new();
        a.set_tag(b"a", b"b");
        let mut f = ScriptFile::failing_at(0);
        assert_eq!(a.write_tags(&mut f), Err(Error::Failed));
    }

    #[test]
    fn clone_is_independent() {
        let mut a = Archive::new();
        a.fat_insert(b"a", FatEntry { start: 1, end: 2, length: 3 });
        let b = a.clone();
        a.clear_fat();
        assert_eq!(b.fat_len(), 1);
    }

    /// A name or tag length of 4 GB in a file of a few bytes: refused at the first missing byte, no more allocated
    /// than one step.
    #[test]
    fn a_claimed_length_past_the_end_is_refused() {
        for read in [read_ustring::<MemoryBuffer>, read_tag::<MemoryBuffer>] {
            for length in [9u32, 0x7fff_ffff, u32::MAX] {
                let mut data = length.to_le_bytes().to_vec();
                data.extend(b"abc");
                let mut file = MemoryBuffer::over(data.into_boxed_slice(), 16, false);
                assert_eq!(read(&mut file), Err(Error::EndOfFile), "{length:#x}");
            }
        }
        // the table and the tags stop there
        let mut file = MemoryBuffer::over(Box::new([0xff; 12]), 16, false);
        assert_eq!(Archive::new().read_fat(&mut file), Err(Error::EndOfFile));
        let mut file = MemoryBuffer::over(Box::new([0xff; 12]), 16, false);
        assert_eq!(Archive::new().read_tags(&mut file), Err(Error::EndOfFile));
    }

    /// A member whose header claims more than its bytes can expand to is an empty file and an error.
    #[test]
    fn a_member_with_an_impossible_size_is_refused() {
        let mut view = b"PK01\xff\xff\xff\xff\0\0\0\0".to_vec();
        view.extend([0, 6, 0, 0, 0]);
        let entry = FatEntry { start: 0, end: 0, length: view.len() as i32 };
        let (file, result) = Archive::read_member(&view, entry);
        assert_eq!((file.length(), result), (0, Err(Error::Compression)));
        let mut block = MemoryBuffer::over(view.into_boxed_slice(), 16, false);
        assert_eq!(block.decompress(), Err(Error::Compression));
    }
}
