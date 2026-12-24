//! The user's civilization files, as the builder writes them.

use ee_base::fs::spec::TempSpec;
use ee_base::fs::Error;
use ee_base::lle_enums::FileAccess;

/// The step at which a civilization's file could not be written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveError {
    /// The name is none the file system takes.
    Name,
    Create,
    Write,
}

/// The file `file` in the directory `directory` (both in the game's form), closed.
pub(crate) fn spec(directory: &[u8], file: &[u8]) -> TempSpec {
    let mut spec = TempSpec::startup();
    spec.0.directory.assign_bytes(directory);
    spec.0.file.assign_bytes(file);
    spec
}

/// Whether the file is there and can be read.
pub(crate) fn exists(directory: &[u8], file: &[u8]) -> bool {
    spec(directory, file).0.open(FileAccess::Read).is_ok()
}

/// The file made anew with `bytes`; the one that was there is gone, also when this fails.
pub(crate) fn write(directory: &[u8], file: &[u8], bytes: &[u8]) -> Result<(), SaveError> {
    let mut spec = spec(directory, file);
    let _ = spec.0.basic_delete();
    spec.0.create().map_err(|error| if error == Error::Failed { SaveError::Name } else { SaveError::Create })?;
    if spec.0.open(FileAccess::Write).is_err() {
        let _ = spec.0.basic_delete();
        return Err(SaveError::Write);
    }
    spec.0.write_bytes(bytes).map_err(|_| SaveError::Write)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_written_over_and_a_bad_name_refused() {
        let folder = std::env::temp_dir().join(format!("ee-saved-civ-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let directory = format!("{}\\", folder.display()).replace('/', "\\").into_bytes();
        assert!(!exists(&directory, b"mine.civ"));
        for text in [&b"a long first text"[..], b"second"] {
            assert_eq!(write(&directory, b"mine.civ", text), Ok(()));
            assert!(exists(&directory, b"mine.civ"));
            assert_eq!(std::fs::read(folder.join("mine.civ")).unwrap(), text);
        }
        assert_eq!(write(&directory, b"mine?.civ", b"x"), Err(SaveError::Name));
        assert_eq!(write(&[&directory[..], b"none\\"].concat(), b"mine.civ", b"x"), Err(SaveError::Name));
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
