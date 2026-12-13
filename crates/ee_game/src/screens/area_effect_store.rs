//! Stable ownership for area effects and templates. The simulation keeps each object's
//! address in lists and save records. Only the two tables below allocate these addresses.
//! The links inside a record are opaque pointers, never followed by the store.

use ee_sim::world::heads::{AreaEffectHead, AreaEffectTemplateHead};
use std::collections::BTreeMap;
use std::sync::atomic::AtomicPtr;
use std::sync::Mutex;

pub(super) static EFFECTS: Store<AreaEffectHead> = Store::new(|e| &mut e.count.mReferenceCount);
pub(super) static TEMPLATES: Store<AreaEffectTemplateHead> = Store::new(|t| &mut t.count.mReferenceCount);

/// Each entry owns one Box. AtomicPtr carries its provenance across threads while
/// the mutex protects table membership and scoped access. Legacy record addresses
/// handed to the simulation remain subject to its world-thread ownership rules.
pub(super) struct Store<T> {
    objects: Mutex<BTreeMap<usize, AtomicPtr<T>>>,
    count: fn(&mut T) -> &mut u32,
}

impl<T> Store<T> {
    const fn new(count: fn(&mut T) -> &mut u32) -> Self {
        Self { objects: Mutex::new(BTreeMap::new()), count }
    }

    pub(super) fn insert(&self, object: T) -> usize {
        let ptr = Box::into_raw(Box::new(object));
        let id = ptr as usize;
        let previous = self.objects.lock().unwrap().insert(id, AtomicPtr::new(ptr));
        assert!(previous.is_none());
        id
    }

    /// Only copy values in this scope. Host calls must run after the guard drops.
    pub(super) fn read<R>(&self, id: usize, read: impl FnOnce(&T) -> R) -> R {
        let mut objects = self.objects.lock().unwrap();
        let ptr = *objects.get_mut(&id).expect("live area record").get_mut();
        // SAFETY: the matching type's table owns this allocation throughout the read.
        read(unsafe { &*ptr })
    }

    /// Do not call a host or enter either table during an update.
    pub(super) fn update<R>(&self, id: usize, update: impl FnOnce(&mut T) -> R) -> R {
        let mut objects = self.objects.lock().unwrap();
        let ptr = *objects.get_mut(&id).expect("live area record").get_mut();
        // SAFETY: the table owns the matching allocation and excludes other accesses
        // for this operation. No reference can escape through the result.
        update(unsafe { &mut *ptr })
    }

    pub(super) fn retain(&self, id: usize) {
        self.update(id, |record| {
            let count = (self.count)(record);
            assert_ne!(*count, 0, "retaining a destroyed area record");
            *count = count.checked_add(1).expect("area reference overflow");
        });
    }

    pub(super) fn release(&self, id: usize, destroy: impl FnOnce()) {
        let last = self.update(id, |record| {
            let count = (self.count)(record);
            *count = count.checked_sub(1).expect("area reference underflow");
            *count == 0
        });
        if last {
            // Destructors need to read the dying record and release related records.
            // Keep it registered until they finish and hold no table lock during calls.
            destroy();
            let ptr = self.objects.lock().unwrap().remove(&id).expect("last area reference").into_inner();
            // SAFETY: insert transferred this Box and the final release removed its only table entry.
            drop(unsafe { Box::from_raw(ptr) });
        }
    }
}

#[cfg(test)]
pub(super) mod fixture {
    use super::*;
    use ee_sim::tech::area_effect::{EeAreaEffectCount, EeAreaEffectFields, EeAreaEffectTemplateFields};

    pub(crate) struct Record<T: 'static> {
        pub(crate) id: usize,
        store: &'static Store<T>,
    }

    impl<T> Drop for Record<T> {
        fn drop(&mut self) {
            self.store.release(self.id, || {});
        }
    }

    pub(crate) fn effect(fields: EeAreaEffectFields) -> Record<AreaEffectHead> {
        let id = EFFECTS.insert(AreaEffectHead { count: EeAreaEffectCount { mReferenceCount: 1 }, fields });
        Record { id, store: &EFFECTS }
    }

    pub(crate) fn template(fields: EeAreaEffectTemplateFields) -> Record<AreaEffectTemplateHead> {
        let id = TEMPLATES.insert(AreaEffectTemplateHead {
            count: EeAreaEffectCount { mReferenceCount: 1 },
            fields,
            links: Default::default(),
        });
        Record { id, store: &TEMPLATES }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_sim::tech::area_effect::{
        EeAreaEffectCount, EeAreaEffectFields, EeAreaEffectTemplateFields, EeAreaEffectTemplateLinks,
    };

    #[test]
    fn last_reference_keeps_records_live_during_nested_destruction() {
        // Keep address-reuse assertions isolated from other tests' allocations.
        let templates = Store::new(|t: &mut AreaEffectTemplateHead| &mut t.count.mReferenceCount);
        let effects = Store::new(|e: &mut AreaEffectHead| &mut e.count.mReferenceCount);
        let template = templates.insert(AreaEffectTemplateHead {
            count: EeAreaEffectCount { mReferenceCount: 1 },
            fields: EeAreaEffectTemplateFields::default(),
            links: EeAreaEffectTemplateLinks::default(),
        });
        let effect = effects.insert(AreaEffectHead {
            count: EeAreaEffectCount { mReferenceCount: 1 },
            fields: EeAreaEffectFields { mTemplate: template as *mut _, ..Default::default() },
        });
        effects.retain(effect);
        effects.update(effect, |e| e.fields.mLocation.x = 12.5);
        effects.release(effect, || panic!("still referenced"));
        assert_eq!(effects.read(effect, |e| e.count.mReferenceCount), 1);
        effects.release(effect, || {
            let fields = effects.read(effect, |e| e.fields);
            assert_eq!(fields.mLocation.x, 12.5);
            templates.release(fields.mTemplate as usize, || {
                assert_eq!(templates.read(template, |t| t.count.mReferenceCount), 0);
            });
        });
        assert!(!effects.objects.lock().unwrap().contains_key(&effect));
        assert!(!templates.objects.lock().unwrap().contains_key(&template));
    }
}
