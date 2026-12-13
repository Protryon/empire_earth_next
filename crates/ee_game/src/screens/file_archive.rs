//! Temporary archives used while loading data, saving campaigns, or extracting
//! scenarios. Each operation runs on its caller's thread. Search paths retain
//! their own copies, never a temporary archive handle.

use ee_base::fs::archive_obj::EeFsArchiveObj;
use ee_base::fs::spec::{EeFsSpec, TempSpec};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Archive(Option<EeFsArchiveObj>);

impl Drop for Archive {
    fn drop(&mut self) {
        if let Some(mut record) = self.0.take() {
            record.finish();
            drop(TempSpec(record.archive_file));
        }
    }
}

thread_local! {
    static ARCHIVES: RefCell<BTreeMap<usize, Rc<RefCell<Archive>>>> = const { RefCell::new(BTreeMap::new()) };
}

pub(crate) fn create(spec: Option<&EeFsSpec>) -> usize {
    static NEXT: AtomicUsize = AtomicUsize::new(1);
    let id = NEXT.try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1)).expect("archive IDs");
    let mut record = EeFsArchiveObj {
        archive_file: TempSpec::startup().into_inner(),
        table: core::ptr::null_mut(),
        mapping: core::ptr::null_mut(),
        view: core::ptr::null(),
        view_length: 0,
    };
    if let Some(spec) = spec {
        record.init_file(spec);
    } else {
        record.init();
    }
    ARCHIVES.with_borrow_mut(|archives| archives.insert(id, Rc::new(RefCell::new(Archive(Some(record))))));
    id
}

/// Release the table borrow before calling the file system. A nested operation
/// can open another archive or retire a handle while its record is still in use.
pub(crate) fn with<R>(id: usize, f: impl FnOnce(&mut EeFsArchiveObj) -> R) -> R {
    let archive = ARCHIVES.with_borrow(|archives| archives.get(&id).cloned()).expect("live archive");
    let mut record = archive.borrow_mut();
    f(record.0.as_mut().unwrap())
}

pub(crate) fn delete(id: usize) {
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
            let second = create(Some(&a.archive_file));
            with(second, |b| {
                b.set_tag(b"name", b"two");
                assert_eq!(b.get_tag(b"name"), Some(&b"two"[..]));
            });
            delete(second);
            delete(first);
            assert_eq!(a.get_tag(b"name"), Some(&b"one"[..]));
        });
        assert!(ARCHIVES.with_borrow(|archives| archives.is_empty()));
        delete(0);
    }
}
