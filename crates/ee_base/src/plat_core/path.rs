//! The game's Windows-form paths on the native file system, and the data root. Windows: the paths are native
//! already. POSIX: `resolve` and `game_form` below, on the same logic as the C++ they replace (volumes,
//! case-insensitive lookup, dots and trailing blanks trimmed as Win32 does).

use std::io;
use std::path::{Path, PathBuf};

// ---- POSIX: the game's Windows paths on the native file system. Pure over `NativeFs`, so it is tested anywhere.

/// The errors of a path conversion.
#[cfg(any(unix, test))]
mod errors {
    use std::io::{Error, ErrorKind};

    pub(crate) fn not_found() -> Error {
        Error::new(ErrorKind::NotFound, "path not found")
    }
    pub(crate) fn too_long() -> Error {
        Error::new(ErrorKind::InvalidInput, "path too long")
    }
    pub(crate) fn not_absolute() -> Error {
        Error::new(ErrorKind::InvalidInput, "not an absolute native path")
    }
}

/// How long a game path may be (Win32's `MAX_PATH`, its terminator included).
#[cfg(any(unix, test))]
const MAX_PATH: usize = 260;

/// What `resolve` needs from the file system, so that its logic can be tested alone.
#[cfg(any(unix, test))]
pub(crate) trait NativeFs {
    /// The path exists (`lstat`).
    fn exists(&self, path: &[u8]) -> bool;
    /// The entry of `directory` whose name equals `name` ignoring ASCII case, the exact name when several match.
    fn find_no_case(&self, directory: &[u8], name: &[u8]) -> Option<Vec<u8>>;
    /// The current directory.
    fn current_directory(&self) -> io::Result<Vec<u8>>;
}

/// The volume roots: for each letter a native directory, empty for "/".
#[cfg(any(unix, test))]
pub(crate) struct Volumes([Vec<u8>; 26]);

#[cfg(any(unix, test))]
impl Volumes {
    pub(crate) const fn new() -> Self {
        Self([const { Vec::new() }; 26])
    }

    fn index(volume: u8) -> usize {
        (volume.to_ascii_uppercase() - b'A') as usize
    }

    fn root(&self, volume: u8) -> Vec<u8> {
        let root = &self.0[Self::index(volume)];
        if root.is_empty() {
            b"/".to_vec()
        } else {
            root.clone()
        }
    }

    #[cfg(test)]
    pub(crate) fn set(&mut self, volume: u8, root: &[u8]) {
        self.0[Self::index(volume)] = root.to_vec();
    }
}

#[cfg(any(unix, test))]
fn is_separator(c: u8) -> bool {
    c == b'\\' || c == b'/'
}

#[cfg(any(unix, test))]
fn join(directory: &[u8], name: &[u8]) -> Vec<u8> {
    let mut out = directory.to_vec();
    if out.last() != Some(&b'/') {
        out.push(b'/');
    }
    out.extend_from_slice(name);
    out
}

/// Splits `text` into components: "." goes, ".." removes the previous component (never the base), and trailing dots
/// and spaces are trimmed from a name, as Win32 trims them ("file." is "file").
#[cfg(any(unix, test))]
fn split_into(text: &[u8], components: &mut Vec<Vec<u8>>) {
    for raw in text.split(|&c| is_separator(c)) {
        if raw.is_empty() || raw == b"." {
            continue;
        }
        if raw == b".." {
            components.pop();
            continue;
        }
        let end = raw.iter().rposition(|&c| c != b'.' && c != b' ').map_or(0, |last| last + 1);
        if end > 0 {
            components.push(raw[..end].to_vec());
        }
    }
}

/// The native path of a game path, the missing tail kept as written.
#[cfg(any(unix, test))]
pub(crate) fn resolve(input: &[u8], volumes: &Volumes, fs: &impl NativeFs) -> io::Result<Vec<u8>> {
    if input.is_empty() {
        return Err(errors::not_found());
    }
    if input.len() >= MAX_PATH {
        return Err(errors::too_long());
    }
    let mut components = Vec::new();
    let mut rest = input;
    let base;
    if input.len() >= 2 && input[0].is_ascii_alphabetic() && input[1] == b':' {
        base = volumes.root(input[0]);
        rest = &input[2..];
    } else if input.len() >= 2 && is_separator(input[0]) && is_separator(input[1]) {
        return Err(errors::not_found()); // UNC paths have no native meaning here
    } else if input[0] == b'/' {
        base = b"/".to_vec();
    } else if input[0] == b'\\' {
        base = volumes.root(b'C');
    } else {
        let current = fs.current_directory()?;
        base = b"/".to_vec();
        split_into(&current, &mut components);
    }
    split_into(rest, &mut components);
    let mut current = base;
    let mut missing = false;
    for component in &components {
        let candidate = join(&current, component);
        if missing || fs.exists(&candidate) {
            current = candidate;
        } else if let Some(name) = fs.find_no_case(&current, component) {
            current = join(&current, &name);
        } else {
            missing = true;
            current = candidate;
        }
    }
    Ok(current)
}

/// The game form of a native absolute path: the volume whose root is the longest prefix, C: first among equals
/// (`PlatPathFromNative`).
#[cfg(any(unix, test))]
pub(crate) fn game_form(native: &[u8], volumes: &Volumes) -> io::Result<Vec<u8>> {
    if native.first() != Some(&b'/') {
        return Err(errors::not_absolute());
    }
    let mut best: Option<(u8, usize)> = None;
    for i in 0..26u8 {
        let volume = (i + 2) % 26; // C, D, ..., Z, A, B
        let mut root = volumes.root(b'A' + volume);
        if root.len() > 1 && root.last() == Some(&b'/') {
            root.pop();
        }
        let is_root = root == b"/";
        let matches = is_root
            || native == root.as_slice()
            || (native.starts_with(&root) && native.get(root.len()) == Some(&b'/'));
        let length = if is_root { 0 } else { root.len() };
        if matches && best.is_none_or(|(_, longest)| length > longest) {
            best = Some((volume, length));
        }
    }
    let Some((volume, length)) = best else {
        return Err(errors::not_found());
    };
    let mut out = vec![b'A' + volume, b':'];
    let rest = &native[length..];
    if rest.first() != Some(&b'/') {
        out.push(b'\\');
    }
    out.extend(rest.iter().map(|&c| if c == b'/' { b'\\' } else { c }));
    Ok(out)
}

/// The volume roots a game path resolves against.
#[cfg(unix)]
static VOLUMES: std::sync::Mutex<Volumes> = std::sync::Mutex::new(Volumes::new());

#[cfg(unix)]
fn volumes() -> std::sync::MutexGuard<'static, Volumes> {
    VOLUMES.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(unix)]
fn os_path(path: &[u8]) -> &Path {
    use std::os::unix::ffi::OsStrExt;
    Path::new(std::ffi::OsStr::from_bytes(path))
}

/// The real file system, for `resolve`.
#[cfg(unix)]
struct RealFs;

#[cfg(unix)]
impl NativeFs for RealFs {
    fn exists(&self, path: &[u8]) -> bool {
        std::fs::symlink_metadata(os_path(path)).is_ok()
    }

    fn find_no_case(&self, directory: &[u8], name: &[u8]) -> Option<Vec<u8>> {
        use std::os::unix::ffi::OsStrExt;
        let entries = std::fs::read_dir(os_path(directory)).ok()?;
        let mut found = None;
        for entry in entries.flatten() {
            let entry_name = entry.file_name();
            let bytes = entry_name.as_bytes();
            if bytes.eq_ignore_ascii_case(name) {
                found = Some(bytes.to_vec());
                if bytes == name {
                    break;
                }
            }
        }
        found
    }

    fn current_directory(&self) -> io::Result<Vec<u8>> {
        use std::os::unix::ffi::OsStringExt;
        std::env::current_dir().map(|p| p.into_os_string().into_vec())
    }
}

/// The native path of a game path (Windows form: a volume or not, either separator, any case on POSIX).
pub fn native_path(game: &[u8]) -> io::Result<PathBuf> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        let native = resolve(game, &volumes(), &RealFs)?;
        Ok(PathBuf::from(std::ffi::OsString::from_vec(native)))
    }
    #[cfg(windows)]
    {
        if game.is_empty() {
            return Err(io::Error::new(io::ErrorKind::NotFound, "path not found"));
        }
        Ok(PathBuf::from(String::from_utf8_lossy(game).into_owned()))
    }
}

/// The game form of a native path.
pub fn game_path(native: &Path) -> io::Result<Vec<u8>> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        game_form(native.as_os_str().as_bytes(), &volumes())
    }
    #[cfg(windows)]
    {
        let text = native.to_string_lossy();
        if text.is_empty() {
            return Err(io::Error::new(io::ErrorKind::NotFound, "path not found"));
        }
        Ok(text.into_owned().into_bytes())
    }
}

/// Maps volume `volume`'s root to the native directory `root` (empty: "/").
#[cfg(all(unix, test))]
pub(crate) fn set_volume_root(volume: u8, root: &[u8]) -> io::Result<()> {
    if !volume.is_ascii_alphabetic() || (!root.is_empty() && root[0] != b'/') {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "bad volume or root"));
    }
    let mut end = root.len();
    while end > 1 && root[end - 1] == b'/' {
        end -= 1;
    }
    volumes().set(volume, &root[..end]);
    Ok(())
}

/// The executable's directory (macOS: an app bundle's `Contents/Resources` when it exists).
fn executable_directory() -> io::Result<PathBuf> {
    let exe = std::env::current_exe()?;
    #[cfg(target_os = "macos")]
    let exe = std::fs::canonicalize(exe)?;
    let directory = exe.parent().map(Path::to_path_buf).ok_or_else(|| io::Error::other("no executable directory"))?;
    #[cfg(target_os = "macos")]
    {
        // an app bundle keeps its data in Contents/Resources
        if directory.ends_with("Contents/MacOS") {
            let resources = directory.parent().map(|contents| contents.join("Resources"));
            if let Some(resources) = resources.filter(|r| r.is_dir()) {
                return Ok(resources);
            }
        }
    }
    Ok(directory)
}

/// The data root as a native path: `EE_DATA_ROOT` when set (POSIX: made canonical), else the executable's directory.
pub(crate) fn native_data_root() -> io::Result<PathBuf> {
    match super::sim::data_root_override() {
        Some(env) if !env.is_empty() => {
            let env = PathBuf::from(env);
            // Windows' canonical form is a `\\?\` path, which the game's paths never are
            #[cfg(unix)]
            let env = std::fs::canonicalize(&env).unwrap_or(env);
            Ok(env)
        }
        _ => executable_directory(),
    }
}

/// The data root in the game's form, ending in a separator.
pub fn data_root() -> io::Result<Vec<u8>> {
    #[cfg(unix)]
    {
        let mut path = game_path(&native_data_root()?)?;
        if path.last() != Some(&b'\\') {
            path.push(b'\\');
        }
        Ok(path)
    }
    #[cfg(windows)]
    {
        // EE_DATA_ROOT as written (the separator added when it lacks one), else the executable's directory
        let mut path = match super::sim::data_root_override() {
            Some(env) if !env.is_empty() => env.to_string_lossy().into_owned().into_bytes(),
            _ => executable_directory()?.to_string_lossy().into_owned().into_bytes(),
        };
        if path.last() != Some(&b'\\') && path.last() != Some(&b'/') {
            path.push(b'\\');
        }
        Ok(path)
    }
}

/// Makes the data root the current directory.
pub fn enter_data_root() -> io::Result<()> {
    std::env::set_current_dir(native_data_root()?)
}

/// The executable's file name, without its directory.
pub fn executable_name() -> io::Result<Vec<u8>> {
    let exe = std::env::current_exe()?;
    let name = exe.file_name().ok_or_else(|| io::Error::other("no executable name"))?;
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        Ok(name.as_bytes().to_vec())
    }
    #[cfg(windows)]
    {
        Ok(name.to_string_lossy().into_owned().into_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// A file system of whole paths, with a current directory.
    struct FakeFs {
        entries: BTreeSet<Vec<u8>>,
        current: Result<Vec<u8>, i32>,
    }

    fn fake(paths: &[&[u8]]) -> FakeFs {
        FakeFs { entries: paths.iter().map(|p| p.to_vec()).collect(), current: Ok(b"/work/dir".to_vec()) }
    }

    impl NativeFs for FakeFs {
        fn exists(&self, path: &[u8]) -> bool {
            self.entries.contains(path) || path == b"/"
        }

        fn find_no_case(&self, directory: &[u8], name: &[u8]) -> Option<Vec<u8>> {
            let mut found = None;
            for entry in &self.entries {
                let Some(slash) = entry.iter().rposition(|&c| c == b'/') else { continue };
                let parent: &[u8] = if slash == 0 { b"/" } else { &entry[..slash] };
                let leaf = &entry[slash + 1..];
                if parent == directory && leaf.eq_ignore_ascii_case(name) {
                    found = Some(leaf.to_vec());
                    if leaf == name {
                        break;
                    }
                }
            }
            found
        }

        fn current_directory(&self) -> io::Result<Vec<u8>> {
            self.current.clone().map_err(io::Error::from_raw_os_error)
        }
    }

    fn resolved(input: &[u8], fs: &FakeFs) -> Vec<u8> {
        resolve(input, &Volumes::new(), fs).unwrap()
    }

    #[test]
    fn volume_paths_become_native_and_keep_the_missing_tail() {
        let fs = fake(&[b"/tmp", b"/tmp/Data"]);
        assert_eq!(resolved(b"C:\\tmp\\Data\\new.txt", &fs), b"/tmp/Data/new.txt");
        assert_eq!(resolved(b"c:/tmp/Missing/Sub/x", &fs), b"/tmp/Missing/Sub/x");
        // the last component is matched in its directory only
        assert_eq!(resolved(b"C:\\TMP\\DATA", &fs), b"/tmp/Data");
    }

    #[test]
    fn an_exact_match_beats_other_cases() {
        let fs = fake(&[b"/d", b"/d/FILE", b"/d/file"]);
        assert_eq!(resolved(b"C:\\d\\file", &fs), b"/d/file");
        // no exact match: the last of the case-insensitive matches found
        let fs = fake(&[b"/d", b"/d/FILE"]);
        assert_eq!(resolved(b"C:\\d\\FiLe", &fs), b"/d/FILE");
    }

    #[test]
    fn dots_and_trailing_blanks_are_trimmed_as_win32_does() {
        // golden: tests/platform/plat_test.cpp "volumes" and PORT.md's path rules
        let fs = fake(&[b"/Windows", b"/tmp"]);
        assert_eq!(resolved(b"C:\\Windows\\..\\tmp\\.\\x.", &fs), b"/tmp/x");
        assert_eq!(resolved(b"C:\\tmp\\name.. ", &fs), b"/tmp/name");
        assert_eq!(resolved(b"C:\\..\\..\\tmp", &fs), b"/tmp"); // ".." never leaves the base
        assert_eq!(resolved(b"/tmp//a\\\\b", &fs), b"/tmp/a/b"); // both separators, doubled
    }

    #[test]
    fn relative_paths_start_at_the_current_directory() {
        let fs = fake(&[b"/work", b"/work/dir", b"/work/dir/Data"]);
        assert_eq!(resolved(b"data\\x.dat", &fs), b"/work/dir/Data/x.dat");
    }

    #[test]
    fn leading_separator_is_the_c_volume() {
        let mut volumes = Volumes::new();
        volumes.set(b'C', b"/games");
        let fs = fake(&[b"/games", b"/games/ee"]);
        assert_eq!(resolve(b"\\EE\\f", &volumes, &fs).unwrap(), b"/games/ee/f");
        assert_eq!(resolve(b"Z:\\x", &volumes, &fs).unwrap(), b"/x"); // other letters: "/" by default
    }

    #[test]
    fn resolve_errors() {
        let fs = fake(&[]);
        let kind = |input: &[u8], fs: &FakeFs| resolve(input, &Volumes::new(), fs).unwrap_err().kind();
        assert_eq!(kind(b"", &fs), io::ErrorKind::NotFound);
        assert_eq!(kind(b"\\\\server\\share", &fs), io::ErrorKind::NotFound);
        assert_eq!(kind(b"//x", &fs), io::ErrorKind::NotFound);
        assert_eq!(kind(&[b'a'; 260], &fs), io::ErrorKind::InvalidInput);
        let failing = FakeFs { entries: BTreeSet::new(), current: Err(13) };
        let error = resolve(b"rel", &Volumes::new(), &failing).unwrap_err();
        assert_eq!(error.raw_os_error(), Some(13));
    }

    #[test]
    fn game_form_picks_the_longest_volume_root() {
        let mut volumes = Volumes::new();
        assert_eq!(game_form(b"/home/u/ee", &volumes).unwrap(), b"C:\\home\\u\\ee");
        volumes.set(b'Q', b"/tmp/q");
        assert_eq!(game_form(b"/tmp/q/f.txt", &volumes).unwrap(), b"Q:\\f.txt");
        assert_eq!(game_form(b"/tmp/q", &volumes).unwrap(), b"Q:\\");
        // a directory that only starts with the root's name is not inside it
        assert_eq!(game_form(b"/tmp/qx/f", &volumes).unwrap(), b"C:\\tmp\\qx\\f");
        // equal roots: C: first
        volumes.set(b'D', b"/tmp/q");
        assert_eq!(game_form(b"/tmp/q/g", &volumes).unwrap(), b"D:\\g");
    }

    #[test]
    fn game_form_rejects_relative_paths() {
        assert_eq!(game_form(b"", &Volumes::new()).unwrap_err().kind(), io::ErrorKind::InvalidInput);
        assert_eq!(game_form(b"rel/x", &Volumes::new()).unwrap_err().kind(), io::ErrorKind::InvalidInput);
    }

    #[cfg(windows)]
    mod real {
        use super::*;
        use crate::plat_core::{test_globals, test_set_env};

        #[test]
        fn native_conversions_copy() {
            assert_eq!(native_path(b"C:\\Games").unwrap(), PathBuf::from("C:\\Games"));
            assert_eq!(game_path(Path::new("D:\\x")).unwrap(), b"D:\\x");
            assert_eq!(native_path(b"").unwrap_err().kind(), io::ErrorKind::NotFound);
        }

        #[test]
        fn data_root_is_the_executable_directory_or_the_environment() {
            let _guard = test_globals();
            test_set_env("EE_DATA_ROOT", "");
            let root = data_root().unwrap();
            assert_eq!(root[root.len() - 1], b'\\');
            let exe = std::env::current_exe().unwrap();
            assert_eq!(&root[..root.len() - 1], exe.parent().unwrap().to_str().unwrap().as_bytes());
            test_set_env("EE_DATA_ROOT", "C:\\Some\\Root");
            assert_eq!(data_root().unwrap(), b"C:\\Some\\Root\\");
            test_set_env("EE_DATA_ROOT", "C:/Other/");
            assert_eq!(data_root().unwrap(), b"C:/Other/");
            test_set_env("EE_DATA_ROOT", "");
        }
    }

    #[cfg(unix)]
    mod real {
        use super::*;

        #[test]
        fn volumes_on_the_real_file_system() {
            let _guard = crate::plat_core::test_globals();
            let dir = crate::plat_core::test_dir("volumes");
            let root = dir.to_str().unwrap().as_bytes();
            std::fs::create_dir(dir.join("Data")).unwrap();
            let expected = dir.join("Data").join("new");
            set_volume_root(b'q', root).unwrap();
            // a case-insensitive file system (macOS's default) finds DATA as spelled; a case-sensitive one gets the
            // folder's own spelling
            let spelled = if dir.join("DATA").is_dir() { dir.join("DATA").join("new") } else { expected.clone() };
            assert_eq!(native_path(b"Q:\\DATA\\new").unwrap(), spelled);
            assert_eq!(game_path(&expected).unwrap(), b"Q:\\Data\\new");
            assert_eq!(native_path(b"").unwrap_err().kind(), io::ErrorKind::NotFound);
            set_volume_root(b'q', b"").unwrap();
            assert!(set_volume_root(b'1', root).is_err());
            crate::plat_core::test_remove_dir(dir);
        }
    }

    #[test]
    fn enter_data_root_changes_the_directory() {
        let _guard = crate::plat_core::test_globals();
        let before = std::env::current_dir().unwrap();
        let dir = crate::plat_core::test_dir("enter_root");
        crate::plat_core::test_set_env("EE_DATA_ROOT", dir.to_str().unwrap());
        enter_data_root().unwrap();
        assert_eq!(
            std::fs::canonicalize(std::env::current_dir().unwrap()).unwrap(),
            std::fs::canonicalize(&dir).unwrap()
        );
        crate::plat_core::test_set_env("EE_DATA_ROOT", "/no such directory at all");
        assert!(enter_data_root().is_err());
        crate::plat_core::test_set_env("EE_DATA_ROOT", "");
        std::env::set_current_dir(before).unwrap();
        crate::plat_core::test_remove_dir(dir);
    }

    #[test]
    fn executable_name_has_no_directory() {
        let name = executable_name().unwrap();
        let exe = std::env::current_exe().unwrap();
        assert_eq!(name, exe.file_name().unwrap().to_str().unwrap().as_bytes());
    }
}
