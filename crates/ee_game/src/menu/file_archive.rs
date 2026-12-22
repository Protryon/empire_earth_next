//! Temporary archives used while loading data, saving campaigns, or extracting
//! scenarios. Each operation runs on its caller's thread. Search paths retain
//! their own copies, never a temporary archive handle.

use ee_base::fs::archive_obj::ArchiveFile;
use ee_base::fs::spec::FileSpec;
use ee_data::keys::KeyIssuer;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Mutex;

ee_data::issued_keys! {
    /// A temporary archive, on the thread that made it.
    pub(crate) ArchiveKey = Archive;
}

thread_local! {
    static ARCHIVES: RefCell<BTreeMap<ArchiveKey, Rc<RefCell<ArchiveFile>>>> = const { RefCell::new(BTreeMap::new()) };
}

pub(crate) fn create(spec: Option<&FileSpec>) -> ArchiveKey {
    static KEYS: Mutex<KeyIssuer<ArchiveKey>> = Mutex::new(KeyIssuer::new());
    let id = KEYS.lock().unwrap_or_else(|e| e.into_inner()).issue();
    let record = Rc::new(RefCell::new(ArchiveFile::new(spec)));
    ARCHIVES.with_borrow_mut(|archives| archives.insert(id, record));
    id
}

/// Release the table borrow before calling the file system. A nested operation
/// can open another archive or retire a handle while its record is still in use.
pub(crate) fn with<R>(id: ArchiveKey, f: impl FnOnce(&mut ArchiveFile) -> R) -> R {
    let archive = ARCHIVES.with_borrow(|archives| archives.get(&id).cloned()).expect("live archive");
    let mut record = archive.borrow_mut();
    f(&mut record)
}

pub(crate) fn delete(id: ArchiveKey) {
    drop(ARCHIVES.with_borrow_mut(|archives| archives.remove(&id)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_archives_own_independent_tags_until_the_last_borrow_ends() {
        let first = create(None);
        with(first, |a| {
            a.set_tag(b"name", b"one");
            let second = create(Some(a.archive_file()));
            with(second, |b| {
                b.set_tag(b"name", b"two");
                assert_eq!(b.get_tag(b"name"), Some(&b"two"[..]));
            });
            delete(second);
            delete(first);
            assert_eq!(a.get_tag(b"name"), Some(&b"one"[..]));
        });
        assert!(ARCHIVES.with_borrow(|archives| archives.is_empty()));
        delete(first);
    }
}
