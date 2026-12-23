//! The files the screens find, held by value.

use ee_base::fs::archive_obj::ArchiveFile;
use ee_base::fs::spec::TempSpec;
use ee_base::fs::{self, GameFile};

/// A file found on the data path, owned: it is closed when it is dropped.
pub(crate) struct DataFile(pub(crate) TempSpec);

impl DataFile {
    /// The file `name`, up to its first NUL, on the data path.
    pub(crate) fn find(name: &[u8]) -> fs::Result<Self> {
        let found = crate::gamecpp::startup::with_data_path(|path| path.find_owned(name));
        Ok(DataFile(found.unwrap_or(Err(fs::Error::NotFound))?.into_spec()))
    }

    /// The archive's files added to the data path, after what is there.
    pub(crate) fn add_to_data_path(&self) {
        let archive = ArchiveFile::new(Some(&self.0 .0));
        crate::gamecpp::startup::change_data_path(|path| path.add_archive(&archive, true));
    }

    /// The file's name, without its folder.
    pub(crate) fn name(&self) -> &[u8] {
        self.0 .0.file.bytes()
    }

    pub(crate) fn set_name(&mut self, name: &[u8]) {
        self.0 .0.file.assign_bytes(name);
    }

    pub(crate) fn file(&mut self) -> &mut GameFile {
        GameFile::of_temp(&mut self.0)
    }

    /// A file that only has a name, for the recorded hosts.
    #[cfg(test)]
    pub(crate) fn named(name: &[u8]) -> Self {
        let mut file = DataFile(TempSpec::new());
        file.set_name(name);
        file
    }
}

impl std::fmt::Debug for DataFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "DataFile({:?})", String::from_utf8_lossy(self.name()))
    }
}
