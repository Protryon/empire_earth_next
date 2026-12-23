//! Temporary archives used while loading data, saving campaigns, or extracting
//! scenarios. Each operation runs on its caller's thread. Search paths retain
//! their own copies, never a temporary archive handle.

use ee_base::fs::archive_obj::ArchiveFile;
use ee_base::fs::spec::FileSpec;
use ee_data::keys::KeyIssuer;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

ee_data::issued_keys! {
    /// A temporary archive, on the thread that made it. Another thread's archive may have the same number.
    pub(crate) ArchiveKey = Archive;
}

struct Archives {
    keys: KeyIssuer<ArchiveKey>,
    live: BTreeMap<ArchiveKey, Rc<RefCell<ArchiveFile>>>,
}

thread_local! {
    static ARCHIVES: RefCell<Archives> =
        const { RefCell::new(Archives { keys: KeyIssuer::new(), live: BTreeMap::new() }) };
}

pub(crate) fn create(spec: Option<&FileSpec>) -> ArchiveKey {
    let record = Rc::new(RefCell::new(ArchiveFile::new(spec)));
    ARCHIVES.with_borrow_mut(|archives| {
        let id = archives.keys.issue();
        archives.live.insert(id, record);
        id
    })
}

/// Release the table borrow before calling the file system. A nested operation
/// can open another archive or retire a handle while its record is still in use.
pub(crate) fn with<R>(id: ArchiveKey, f: impl FnOnce(&mut ArchiveFile) -> R) -> R {
    let archive = ARCHIVES.with_borrow(|archives| archives.live.get(&id).cloned()).expect("live archive");
    let mut record = archive.borrow_mut();
    f(&mut record)
}

pub(crate) fn delete(id: ArchiveKey) {
    drop(ARCHIVES.with_borrow_mut(|archives| archives.live.remove(&id)));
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
        assert!(ARCHIVES.with_borrow(|archives| archives.live.is_empty()));
        delete(first);
    }
}
