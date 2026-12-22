//! `FSArchive` whole in Rust (LLE lane round 5): an archive file (`.ssa`: a header, a file table, a tag table and the
//! files, `archive.rs`) opened and mapped, its members found and decompressed, built from a directory walk or a
//! list of files, extracted.

use crate::ustring::UString;
use std::ffi::CStr;
use std::io::Write as _;

use crate::ustring::find;

use crate::fs::archive::{Archive, FatEntry};
use crate::fs::error::{Error, Result};
use crate::fs::file::{FsFile, FsWrite};
use crate::fs::memfile::MemoryBuffer;
use crate::fs::spec::*;
use crate::plat_sys::game_file::MappedFile;

const FILE: &CStr = c"C:\\EEX\\Low-Level Engine\\File System\\FSArchive.cpp";

/// `ESVERIFY_AT(condition, line)`
fn verify(condition: bool, line: u32, expression: &CStr) {
    if !condition {
        crate::error::verify_bytes(FILE.to_bytes(), line, expression.to_bytes());
    }
}

/// `FSArchive` record.
pub struct ArchiveFile {
    /// `mArchiveFile` (an `FSFileSpec` by value)
    archive_file: TempSpec,
    /// `mTable`: the file and tag tables
    table: Archive,
    /// `mMapping`, `mView`, `mViewLength`: the open archive file mapped
    view: Option<MappedFile>,
}

/// The archive file as an `FSFile` for the tables' readers and writers.
struct SpecFile<'a>(&'a mut FileSpec);

impl FsFile for SpecFile<'_> {
    fn read_bytes(&mut self, out: &mut [u8]) -> Result<usize> {
        self.0.read_bytes(out)
    }
    fn read_value(&mut self, out: &mut [u8]) -> Result<()> {
        self.0.read_value_bytes(out)
    }
}

impl FsWrite for SpecFile<'_> {
    fn write_bytes(&mut self, data: &[u8]) -> Result<usize> {
        self.0.write_bytes(data)
    }
    fn write_value(&mut self, data: &[u8]) -> Result<()> {
        self.0.write_value_bytes(data)
    }
}

/// A local `UString`, freed on drop.
struct Local(crate::ustring::UString);

impl Local {
    fn capacity(capacity: u32) -> Local {
        Local(crate::ustring::UString::with_capacity(capacity))
    }
    fn concat(a: &UString, b: &UString) -> Local {
        let mut buf = Vec::with_capacity(a.bytes().len() + b.bytes().len());
        buf.extend_from_slice(a.bytes());
        buf.extend_from_slice(b.bytes());
        Local(crate::ustring::UString::from_bytes(&buf))
    }
    fn concat_bytes(a: &UString, b: &[u8]) -> Local {
        let mut buf = Vec::with_capacity(a.bytes().len() + b.len());
        buf.extend_from_slice(a.bytes());
        buf.extend_from_slice(b);
        Local(crate::ustring::UString::from_bytes(&buf))
    }
    fn copy_of(a: &UString) -> Local {
        Local(crate::ustring::UString::from_bytes(a.bytes()))
    }
    fn text(text: &[u8]) -> Local {
        Local(crate::ustring::UString::from_bytes(text))
    }
}

/// The startup strings `FSFileSpec`'s constructors read.
#[derive(Clone, Copy)]
struct Startup<'a>(&'a UString, &'a UString);

impl Startup<'_> {
    /// `FSFileSpec()`
    fn spec(self) -> TempSpec {
        let mut s = TempSpec::new();
        s.0.basic_init();
        s.0.init(self.0, self.1);
        s
    }
    /// `FSFileSpec(const UString&)`
    fn spec_of(self, path: &Local) -> TempSpec {
        let mut s = TempSpec::new();
        s.0.basic_init();
        s.0.init_path(&path.0, self.0, self.1);
        s
    }
}

/// `ReadIntoMemoryFile`: the whole open file into the memory file.
fn read_into(file: &mut FileSpec, memory: &mut MemoryBuffer) -> Result<()> {
    let length = file.length().unwrap_or(0);
    let mut buffer = vec![0u8; length as usize];
    let read = file.read_bytes(&mut buffer).unwrap_or(0);
    memory.write(&buffer[..read.min(buffer.len())]).map(drop)
}

/// `FSMemoryFile::Compress` with its assertion.
fn compress(memory: &mut MemoryBuffer, level: u32) -> Result<u32> {
    let result = memory.compress(level);
    if result == Err(Error::Compression) {
        verify(false, 140, c"NULL == \"PKWARE implode() error!\"");
    }
    result
}

/// `ComputeCompressedFileLength`: the file's compressed length (0 when it cannot be read).
fn compressed_length(file: &FileSpec, level: u32) -> u32 {
    let mut copy = TempSpec::clone_from(file);
    let mut memory = MemoryBuffer::new(1000, true, 1);
    let mut length: u32 = 0;
    if memory.open().is_err() || copy.0.open(FS_ACCESS_READ).is_err() {
        let _ = memory.close();
        return 0;
    }
    if read_into(&mut copy.0, &mut memory).is_ok() {
        let result = compress(&mut memory, level);
        length = result.unwrap_or(0);
        verify(result.is_ok(), 268, c"theResult == keseOK");
    }
    let _ = copy.0.close();
    let _ = memory.close();
    length
}

/// `ComputeFATFilename`: the file's path relative to the root, into `out` (`Copy` without a resize).
fn fat_name(root: &FileSpec, file: &FileSpec, out: &mut UString) {
    let root_path = Local::concat(&root.volume, &root.directory);
    let name = Local::concat(&file.volume, &file.directory);
    let name = Local::concat(&name.0, &file.file);
    let mut offset = find(name.0.bytes(), root_path.0.bytes(), 0);
    verify(offset == 0, 296, c"theOffset == 0");
    offset = offset.wrapping_add(root_path.0.length());
    verify(offset < name.0.length(), 298, c"theOffset < theFilename.GetLength()");
    let start = (offset as usize).min(name.0.bytes().len());
    out.assign_bytes(&name.0.bytes()[start..]);
}

/// The C runtime's text-mode stdout the original printed to: on Windows a line ends in CR LF.
struct TextMode<W: std::io::Write>(W);

impl<W: std::io::Write> std::io::Write for TextMode<W> {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        if cfg!(windows) {
            for part in data.split_inclusive(|&b| b == b'\n') {
                if let Some(text) = part.strip_suffix(b"\n") {
                    self.0.write_all(text)?;
                    self.0.write_all(b"\r\n")?;
                } else {
                    self.0.write_all(part)?;
                }
            }
        } else {
            self.0.write_all(data)?;
        }
        Ok(data.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }
}

impl Drop for ArchiveFile {
    fn drop(&mut self) {
        // The mapping must be released before the file and its strings.
        self.close();
    }
}

impl ArchiveFile {
    /// Own a closed file spec and empty tables. Copies never share a mapping.
    pub fn new(file: Option<&FileSpec>) -> Self {
        let archive_file = if let Some(file) = file {
            let mut copy = TempSpec::new();
            copy.0.assign(file);
            copy
        } else {
            TempSpec::startup()
        };
        Self { archive_file, table: Archive::new(), view: None }
    }

    pub fn archive_file(&self) -> &FileSpec {
        &self.archive_file.0
    }

    fn fat(&self) -> Vec<(Vec<u8>, FatEntry)> {
        let mut out = Vec::new();
        self.table.for_each_fat(|name, entry| out.push((name.to_vec(), entry)));
        out
    }

    fn view_bytes(&self) -> &[u8] {
        self.view.as_ref().map_or(&[], MappedFile::bytes)
    }

    /// `operator=`: closed, then the other archive's file name (not its contents).
    pub fn assign(&mut self, from: &ArchiveFile) {
        self.close();
        self.archive_file.0.assign(from.archive_file());
    }

    /// `SetArchive`: closed, then pointed at another archive file.
    pub fn set_archive(&mut self, file: &FileSpec) {
        self.close();
        self.archive_file.0.assign(file);
    }

    /// `Reset`: the view unmapped, the archive file closed, the file table emptied.
    fn reset(&mut self) {
        self.view = None;
        let _ = self.archive_file.0.close();
        self.table.clear_fat();
    }

    /// `Close`: reset and the tags dropped.
    pub fn close(&mut self) {
        self.reset();
        self.table.clear_tags();
    }

    /// `Open`: the archive file opened for reading, its header, file table and tags read, the file mapped; the file
    /// closed again on any failure. `AlreadyExists` when open.
    pub fn open(&mut self) -> Result<()> {
        if self.archive_file.0.is_open {
            return Err(Error::AlreadyExists);
        }
        self.archive_file.0.open(FS_ACCESS_READ)?;
        let (table, archive_file) = (&mut self.table, &mut self.archive_file.0);
        let result = table
            .read_header(&mut SpecFile(archive_file))
            .and_then(|()| table.read_fat(&mut SpecFile(archive_file)))
            .and_then(|()| table.read_tags(&mut SpecFile(archive_file)))
            .and_then(|()| {
                // GetLength, then PlatFileMap of the whole file
                let _ = self.archive_file.0.length();
                match self.archive_file.0.map() {
                    Ok(view) => {
                        self.view = Some(view);
                        Ok(())
                    }
                    Err(e) => {
                        record_native(&e);
                        Err(Error::Native)
                    }
                }
            });
        if result.is_err() {
            let _ = self.archive_file.0.close();
        }
        result
    }

    /// `FindFile`'s search on a lower-cased name: on a hit the member and whether its decompression succeeded (the
    /// member is made even when it failed); `None` on a miss.
    pub fn find_member(&self, name: &[u8]) -> Option<(MemoryBuffer, Result<()>)> {
        let entry = self.table.fat_find(name)?;
        Some(Archive::read_member(self.view_bytes(), entry))
    }

    /// `FindFile`'s names for the member found (`SetVolume`, `SetDirectory`, `SetFile`): the archive's volume, its
    /// directory and file name as a directory, the lower-cased name.
    pub fn name_member(&self, member: &mut FileSpec, name: &[u8]) {
        let file = self.archive_file();
        member.volume.assign_bytes(file.volume.bytes());
        let directory = Local::concat(&file.directory, &file.file);
        let directory = Local::concat_bytes(&directory.0, b"\\");
        member.directory.assign_bytes(directory.0.bytes());
        member.file.assign_bytes(name);
    }

    /// Lists all archive member names matching `pattern`.
    pub fn list_matching(&self, pattern: &[u8]) -> Vec<Vec<u8>> {
        self.table.list_matching(pattern).into_iter().map(|s| s.to_vec()).collect()
    }

    /// Sets an archive tag.
    pub fn set_tag(&mut self, name: &[u8], value: &[u8]) {
        self.table.set_tag(name, value);
    }

    /// Reads an archive tag.
    pub fn get_tag(&self, name: &[u8]) -> Option<&[u8]> {
        self.table.get_tag(name)
    }

    /// The table entry for one file: its compressed length under its lower-cased relative name.
    fn add_to_fat(&mut self, root: &FileSpec, file: &FileSpec, level: u32, name: &mut Local, line: u32) {
        let length = compressed_length(file, level);
        fat_name(root, file, &mut name.0);
        let mut key = Local::copy_of(&name.0);
        key.0.change_case(false);
        verify(key.0.length() == name.0.length(), line, c"theKey.GetLength() == theFilename.GetLength()");
        self.table.fat_insert(key.0.bytes(), FatEntry { start: 0, end: 0, length: length as i32 });
    }

    /// `BuildFAT(root, directory, pattern, level, recursive)`: every file under the directory matching the pattern
    /// (recursing when asked) added with its compressed length.
    fn build_fat_walk(
        &mut self,
        root: &FileSpec,
        directory: &FileSpec,
        pattern: &CStr,
        level: u32,
        recursive: bool,
        startup: Startup<'_>,
    ) -> Result<()> {
        let mut name = Local::capacity(260);
        let mut dir = TempSpec::clone_from(directory);
        let mut file = startup.spec();
        if !dir.0.is_directory() {
            return Err(Error::Failed);
        }
        let mut r = dir.0.first_file(pattern, &mut file.0, startup.0, startup.1);
        while r.is_ok() {
            if !file.0.is_directory() {
                self.add_to_fat(root, &file.0, level, &mut name, 137);
            }
            r = dir.0.next_file(&mut file.0);
        }
        if recursive {
            let mut r = dir.0.first_file(c"*.*", &mut file.0, startup.0, startup.1);
            while r.is_ok() {
                if file.0.is_directory() {
                    let _ = self.build_fat_walk(root, &file.0, pattern, level, recursive, startup);
                }
                r = dir.0.next_file(&mut file.0);
            }
        }
        Ok(())
    }

    /// `WriteFATFiles`: every listed file read, compressed and written at its planned offset; stops at the first
    /// failure.
    fn write_fat_files(&mut self, root: &FileSpec, level: u32) -> Result<()> {
        let entries = self.fat();
        let mut file = TempSpec::clone_from(root);
        let archive_file = &mut self.archive_file.0;
        for (name, entry) in &entries {
            let position = archive_file.position().unwrap_or(0);
            verify(position == entry.start, 1435, c"theFilePosition == theEntry.mStart");
            file.0.file.assign_bytes(name);
            let mut memory = MemoryBuffer::new(1000, true, 1);
            let result = memory.open().and_then(|()| {
                file.0.open(FS_ACCESS_READ)?;
                let result = read_into(&mut file.0, &mut memory).and_then(|()| {
                    let size = compress(&mut memory, level)?;
                    verify(size as i32 == entry.length, 1459, c"(int32)theCompressedSize == theEntry.mLength");
                    let wrote = archive_file.write_bytes(&memory.contents()[..size as usize]);
                    verify(
                        wrote.as_ref().map_or(0, |&n| n) == size as usize,
                        1463,
                        c"theAmountWrote == theCompressedSize",
                    );
                    let position = archive_file.position().unwrap_or(0);
                    if entry.length > 0 {
                        verify(position == entry.end + 1, 1468, c"theFilePosition == theEntry.mEnd + 1");
                    } else {
                        verify(position == entry.end, 1472, c"theFilePosition == theEntry.mEnd");
                    }
                    wrote.map(drop)
                });
                let _ = file.0.close();
                result
            });
            let _ = memory.close();
            result?;
        }
        Ok(())
    }

    /// `CheckFATAfterCreate`: the reopened archive's offsets are consistent and every member reads back.
    fn check_fat(&self) {
        let entries = self.fat();
        let view = self.view_bytes();
        for (i, (_, file)) in entries.iter().enumerate() {
            if file.length == 0 {
                verify(file.end - file.start == file.length, 452, c"theFile.mEnd - theFile.mStart == theFile.mLength");
            } else {
                verify(
                    file.end - file.start + 1 == file.length,
                    456,
                    c"theFile.mEnd - theFile.mStart + 1 == theFile.mLength",
                );
            }
            if let Some((_, next)) = entries.get(i + 1) {
                verify(
                    file.start + file.length == next.start,
                    462,
                    c"theFile.mStart + theFile.mLength == theFAT[i + 1].mFile.mStart",
                );
                if file.length == 0 {
                    verify(file.end == next.start, 465, c"theFile.mEnd == theFAT[i + 1].mFile.mStart");
                } else {
                    verify(file.end + 1 == next.start, 469, c"theFile.mEnd + 1 == theFAT[i + 1].mFile.mStart");
                }
            }
            let _member = Archive::read_member(view, FatEntry { start: file.start, end: 0, length: file.length });
        }
    }

    /// The common end of both `Create`s: offsets planned, the archive file recreated and written, reopened and checked.
    fn finish_create(&mut self, root: &FileSpec, level: u32) -> Result<()> {
        let t = &mut self.table;
        t.set_file_offsets(t.tags_size().wrapping_add(t.fat_size()).wrapping_add(12));
        let _ = self.archive_file.0.basic_delete();
        let _ = self.archive_file.0.create();
        self.archive_file.0.open(FS_ACCESS_WRITE)?;
        let (table, archive_file) = (&mut self.table, &mut self.archive_file.0);
        let header = table
            .write_header(&mut SpecFile(archive_file))
            .and_then(|()| table.write_fat(&mut SpecFile(archive_file)))
            .and_then(|()| table.write_tags(&mut SpecFile(archive_file)));
        if header.is_ok() {
            let _ = self.write_fat_files(root, level);
        }
        self.close();
        let _ = self.open();
        self.check_fat();
        self.close();
        Ok(())
    }

    /// `Create(root, pattern, level, recursive)`: the archive built from the files under the root matching the pattern.
    pub fn create_walk(
        &mut self,
        root: &FileSpec,
        pattern: &CStr,
        level: u32,
        recursive: bool,
        startup_volume: &UString,
        startup_directory: &UString,
    ) -> Result<()> {
        self.reset();
        let startup = Startup(startup_volume, startup_directory);
        self.build_fat_walk(root, root, pattern, level, recursive, startup)?;
        self.finish_create(root, level)
    }

    /// `Create(root, files, level)`: the archive built from the listed files under the root.
    pub fn create_list(&mut self, root: &FileSpec, files: &[UString], level: u32) -> Result<()> {
        self.reset();
        let mut name = Local::capacity(260);
        let mut file = TempSpec::clone_from(root);
        for f in files {
            file.0.file.assign_bytes(f.bytes());
            self.add_to_fat(root, &file.0, level, &mut name, 213);
        }
        self.finish_create(root, level)
    }

    /// `ExtractAll`: every member written below the destination (its directory made first), with progress lines on
    /// stdout; stops at the first failure.
    pub fn extract_all(
        &self,
        destination: &FileSpec,
        startup_volume: &UString,
        startup_directory: &UString,
    ) -> Result<()> {
        let _ = std::io::stdout().flush();
        let mut out = TextMode(std::io::stdout().lock());
        let result = self.extract_all_to(destination, startup_volume, startup_directory, &mut out);
        let _ = out.flush();
        result
    }

    /// [`Self::extract_all`] with its progress lines to `out`.
    pub fn extract_all_to(
        &self,
        destination: &FileSpec,
        startup_volume: &UString,
        startup_directory: &UString,
        out: &mut dyn std::io::Write,
    ) -> Result<()> {
        let startup = Startup(startup_volume, startup_directory);
        let (volume, directory) = (&destination.volume, &destination.directory);
        let view = self.view_bytes();
        for (name, entry) in self.fat() {
            let shown = |s: &[u8]| String::from_utf8_lossy(s).into_owned();
            let _ =
                write!(out, "Extracting file {}{}{}...", shown(volume.bytes()), shown(directory.bytes()), shown(&name));
            let name = Local::text(&name);
            let path = Local::concat(volume, directory);
            let path = Local::concat(&path.0, &name.0);
            let mut dir = startup.spec_of(&path);
            dir.0.file.assign_bytes(b"");
            if let Err(e) = dir.0.create_directory().or_else(existing) {
                let _ = writeln!(
                    out,
                    "extraction faild: unable to create directory {}{}",
                    shown(dir.0.volume.bytes()),
                    shown(dir.0.directory.bytes())
                );
                return Err(e);
            }
            let (member, read) =
                Archive::read_member(view, FatEntry { start: entry.start, end: 0, length: entry.length });
            if let Err(e) = read {
                let _ = writeln!(out, "extraction failed: unable to read from archive");
                return Err(e);
            }
            let mut output = startup.spec_of(&path);
            if let Err(e) = output.0.create().or_else(existing) {
                let _ = writeln!(out, "extraction failed: unable to create file");
                return Err(e);
            }
            if let Err(e) = output.0.open(FS_ACCESS_WRITE) {
                let _ = writeln!(out, "extraction failed: unable to open file");
                return Err(e);
            }
            let result = match output.0.write_bytes(member.contents()) {
                Ok(written) if written == member.length() => {
                    let _ = writeln!(out, "success!");
                    Ok(())
                }
                Ok(_) => {
                    let _ = writeln!(out, "extraction failed: unable to write all data to file");
                    Err(Error::Failed)
                }
                Err(e) => {
                    let _ = writeln!(out, "extraction failed: unable to write to file");
                    Err(e)
                }
            };
            let _ = output.0.close();
            result?;
        }
        Ok(())
    }
}

/// A directory or file that exists already is as good as a made one.
fn existing(error: Error) -> Result<()> {
    match error {
        Error::AlreadyExists => Ok(()),
        e => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs::spec::tests::text;

    #[test]
    fn an_archive_round_trips_through_a_real_directory() {
        let dir = std::env::temp_dir().join(format!("ee_fs_arch_unit_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (sub_dir, sub_file) = if cfg!(windows) { ("Sub", "B.dat") } else { ("sub", "b.dat") };
        std::fs::create_dir_all(dir.join("in").join(sub_dir)).unwrap();
        std::fs::write(dir.join("in").join("a.txt"), b"hello hello hello hello hello").unwrap();
        std::fs::write(dir.join("in").join(sub_dir).join(sub_file), vec![7u8; 5000]).unwrap();
        std::fs::write(dir.join("in").join("empty.txt"), b"").unwrap();
        let native = format!("{}{}", dir.display(), std::path::MAIN_SEPARATOR);
        let game = if cfg!(windows) { native.clone() } else { format!("C:{}", native.replace('/', "\\")) };
        let (v, d) = (text(&game[..2]), text(&game[2..]));
        let (vin, din) = (text(&game[..2]), text(&format!("{}in\\", &game[2..])));
        let startup = Startup(&v, &d);
        let mut file = startup.spec();
        file.0.file.assign_bytes(b"t.ssa");
        let mut root = startup.spec();
        root.0.init(&vin, &din);
        let mut a = ArchiveFile::new(Some(&file.0));
        a.set_tag(b"Name", b"value");
        assert_eq!(a.create_walk(&root.0, c"*.*", 0x1000, true, &v, &d), Ok(()));
        assert_eq!(a.open(), Ok(()));
        assert_eq!(a.open(), Err(Error::AlreadyExists));
        assert_eq!(a.get_tag(b"Name"), Some(&b"value"[..]));
        let names: Vec<Vec<u8>> = a.fat().into_iter().map(|(n, _)| n).collect();
        assert_eq!(names, vec![b"a.txt".to_vec(), b"empty.txt".to_vec(), b"sub\\b.dat".to_vec()]);
        let (member, r) = a.find_member(b"sub\\b.dat").unwrap();
        assert_eq!(r, Ok(()));
        assert_eq!(member.contents(), &vec![7u8; 5000][..]);
        assert!(a.find_member(b"none").is_none());
        let mut out = startup.spec();
        out.0.init(&v, &text(&format!("{}out\\", &game[2..])));
        let _ = out.0.create_directory();
        let mut sub_out = startup.spec();
        sub_out.0.init(&v, &text(&format!("{}out\\sub\\", &game[2..])));
        let _ = sub_out.0.create_directory();
        assert_eq!(a.extract_all(&out.0, &v, &d), Ok(()));
        assert_eq!(std::fs::read(dir.join("out").join("sub").join("b.dat")).unwrap(), vec![7u8; 5000]);
        // A path copies the file name, not the open mapping or in-memory tags.
        a.close();
        a.set_tag(b"Name", b"private");
        let mut path = crate::fs::path_obj::FsPath::default();
        path.add_archive(&a, true);
        drop(a);
        assert_eq!(path.archive(0).unwrap().get_tag(b"Name"), Some(&b"value"[..]));
        let mut source = startup.spec();
        let name = crate::ustring::UString::from_bytes(b"A.TXT");
        let found = path.find_file(&name, &mut source.0).expect("found in the archive");
        assert_eq!(source.0.file.bytes(), b"t.ssa");
        let mut owned = path.find_owned(b"A.TXT").unwrap();
        assert!(path.has_file_bytes(b"A.TXT\0ignored"));
        assert!(path.has_file(&name));
        let mut archived = false;
        assert!(path.archive_status(&name, &mut archived));
        assert!(archived);
        let (found_direct, status) =
            crate::fs::cppobj::archive_find_file(path.archive(0).unwrap(), b"A.TXT\0ignored").unwrap();
        assert_eq!(status, Ok(()));
        assert_eq!(found_direct.as_file().file_name_bytes(), b"a.txt");
        assert!(matches!(path.find_owned(b"absent"), Err(Error::NotFound)));
        drop(path);
        assert_eq!(owned.as_file().file_name_bytes(), b"a.txt");
        assert_eq!(owned.as_file_mut().open(1), Ok(()));
        let mut prefix = [0; 5];
        assert_eq!(owned.as_file_mut().read(&mut prefix), Ok(5));
        assert_eq!(&prefix, b"hello");
        assert_eq!(owned.as_file_mut().close(), Ok(()));
        // A found memory file owns both its lowered name and its decompressed bytes.
        assert_eq!(found.as_file().file_name_bytes(), b"a.txt");
        let FsFileRef::Mem(member) = found.as_file() else { panic!("expected an archive member") };
        assert_eq!(member.state().contents(), b"hello hello hello hello hello");
        crate::plat_core::test_remove_dir(&dir);
    }
}
