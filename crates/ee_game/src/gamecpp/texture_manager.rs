//! The renderer keeps a pointer to a slot containing its GE manager. The slot
//! lives at a stable address until the last operation has released the owner.
//! Never hold the publication lock across a renderer or filesystem callback.

use ee_base::fs::{path_obj::SharedPath, spec::FileSpec, FileHandle};
use ee_render::ge::{
    texobj::{EeGeTextureDescription, TextureManager},
    texobj_tex,
};
use ee_render::renderer::texture_files::TexturePack;
use std::{
    ffi::{c_void, CStr},
    ptr,
    sync::{
        atomic::{AtomicPtr, Ordering},
        Arc, Mutex,
    },
};

static LIVE: Mutex<Option<Arc<Manager>>> = Mutex::new(None);

pub(super) struct Manager {
    // The screen and GE texture callbacks read this pointer-sized slot, not
    // the Manager record. It is initialized once, before publication.
    slot: AtomicPtr<TextureManager>,
    /// The search path the renderer's manager was given (it holds its own reference): the texture
    /// searches use it from here. Locked for every call, mutating ones serialized.
    access: Mutex<Option<SharedPath>>,
}

impl Manager {
    fn new() -> Arc<Self> {
        let path = super::startup::data_path();
        let manager = Arc::new(Self { slot: AtomicPtr::new(ptr::null_mut()), access: Mutex::new(path.clone()) });
        // The address is stable for the lifetime of the manager; GE holds its own reference to the startup path.
        // It loads through the texture pack the settings ask for (EESetTextureResolution's).
        let pack = super::preferences::settings_texture_pack();
        let renderer = ee_render::ge::game_hosts::new_texture_manager(manager.address(), path.as_ref(), pack);
        manager.slot.store(renderer, Ordering::Release);
        manager
    }

    pub(super) fn address(&self) -> *mut c_void {
        self.slot.as_ptr().cast()
    }

    /// A screen can only search its own live manager. Never interpret a
    /// supplied integer as a pointer, even if no manager is installed.
    fn lookup(&self, screen_manager: usize, name: &CStr) -> (i32, FileHandle) {
        let mut spec = FileHandle::NULL;
        if screen_manager != self.address() as usize {
            return (ee_base::fs::Error::NotFound.code(), spec);
        }
        let result = self.apply(Update::Find(name, &mut spec));
        (result, spec)
    }

    fn apply(&self, update: Update<'_>) -> i32 {
        let mut path = self.access.lock().unwrap();
        let _held = Held::enter();
        // SAFETY: this borrow retains the owner, whose slot is never replaced.
        // Calls that mutate the cache or change its path are serialized.
        let manager = unsafe { &mut *self.slot.load(Ordering::Acquire) };
        let code = |result: Result<(), i32>| result.err().unwrap_or(texobj_tex::OK);
        match update {
            Update::Dump(file) => {
                FileHandle::lend_spec(file, |file| manager.dump(file));
                0
            }
            Update::Clear => code(lend(|gx| manager.remove_all(gx))),
            Update::Refresh => code(lend(|gx| manager.refresh_all(gx))),
            Update::Filter(mode) => {
                manager.update_mip_filter(mode);
                0
            }
            Update::Path => {
                // The game's path, kept alive while the manager takes its own reference to it (SetTexturePath).
                *path = super::startup::data_path();
                manager.set_path(path.as_ref());
                0
            }
            Update::Load(name, desc, texture) => {
                *texture = lend(|gx| manager.load(gx, name.to_bytes(), desc)).unwrap_or(0);
                0
            }
            Update::Reload(name, desc) => code(lend(|gx| manager.reload(gx, name.to_bytes(), desc))),
            Update::SetPack(directory, shift, drop) => {
                manager.pack_mut().set(directory, shift, drop);
                0
            }
            Update::ReadPack(pack) => {
                pack.clone_from(manager.pack());
                0
            }
            Update::Find(name, spec) => {
                let Some(path) = path.as_ref() else { return ee_base::fs::Error::NotFound.code() };
                let found = path.lock().unwrap_or_else(std::sync::PoisonError::into_inner).find_owned(name.to_bytes());
                match found {
                    Ok(found) => {
                        *spec = found.into_handle();
                        0
                    }
                    Err(error) => error.code(),
                }
            }
        }
    }

    pub(super) fn dump(&self, file: &mut FileSpec) {
        self.apply(Update::Dump(file));
    }
}

impl Drop for Manager {
    fn drop(&mut self) {
        let renderer = *self.slot.get_mut();
        if !renderer.is_null() {
            // SAFETY: only the last owner frees the renderer, while its slot
            // is still alive for the cache's release callbacks.
            lend(|gx| unsafe { Box::from_raw(renderer) }.destroy(gx));
        }
    }
}

/// The graphics system for the manager's calls, which run off the graphics thread (lent: [`crate::rts::graphics`]).
fn lend<R>(f: impl FnOnce(&mut dyn ee_render::dx7::api::Gx) -> R) -> R {
    crate::rts::graphics::with_lent_gx(|gx| f(gx))
}

/// `f` with the live manager's calls held off: a texture's last reference, given back on another thread, changes its
/// manager.
pub(crate) fn serialized<R>(f: impl FnOnce() -> R) -> R {
    if HELD.get() {
        // a release inside the manager's own call: its lock is this thread's
        return f();
    }
    let manager = current();
    let _access = manager.as_ref().map(|m| m.access.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
    let _held = Held::enter();
    f()
}

thread_local! {
    /// Whether this thread holds the live manager's lock.
    static HELD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// This thread holds the manager's lock while the value lives (what it held before restored after).
struct Held(bool);

impl Held {
    fn enter() -> Self {
        Held(HELD.replace(true))
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        HELD.set(self.0);
    }
}

pub(super) fn current() -> Option<Arc<Manager>> {
    LIVE.lock().unwrap().clone()
}

pub(super) fn start() {
    // A screen may retain the address until graphics shutdown. A repeated
    // startup must never replace the slot underneath that screen.
    if current().is_none() {
        let manager = Manager::new();
        let mut live = LIVE.lock().unwrap();
        if live.is_none() {
            *live = Some(manager);
        }
    }
}

pub(super) fn stop() {
    let previous = LIVE.lock().unwrap().take();
    drop(previous);
}

enum Update<'a> {
    Dump(&'a mut FileSpec),
    Clear,
    Refresh,
    Filter(u32),
    Path,
    Load(&'a CStr, &'a EeGeTextureDescription, &'a mut usize),
    Reload(&'a CStr, &'a EeGeTextureDescription),
    SetPack(&'a [u8], i32, i32),
    ReadPack(&'a mut TexturePack),
    Find(&'a CStr, &'a mut FileHandle),
}

pub(super) fn clear() {
    if let Some(manager) = current() {
        manager.apply(Update::Clear);
    }
}

pub(super) fn refresh() -> i32 {
    current().map_or(ee_base::fs::Error::NotFound.code(), |manager| manager.apply(Update::Refresh))
}

#[cfg(not(test))]
pub(crate) fn update_mip_filter(mode: u32) {
    if let Some(manager) = current() {
        manager.apply(Update::Filter(mode));
    }
}

pub(super) fn set_data_path() {
    if let Some(manager) = current() {
        manager.apply(Update::Path);
    }
}

pub(super) fn load(name: &CStr, desc: &EeGeTextureDescription) -> usize {
    let mut texture = 0;
    if let Some(manager) = current() {
        manager.apply(Update::Load(name, desc, &mut texture));
    }
    texture
}

/// `SetTexturePack` on the live manager (a manager made later reads the settings' pack).
pub(super) fn set_pack(directory: &[u8], scale_shift: i32, mip_levels_to_drop: i32) {
    if let Some(manager) = current() {
        manager.apply(Update::SetPack(directory, scale_shift, mip_levels_to_drop));
    }
}

/// The live manager's texture pack; the settings' before the manager is made.
#[cfg(not(test))]
pub(super) fn pack() -> TexturePack {
    match current() {
        Some(manager) => {
            let mut pack = TexturePack::default();
            manager.apply(Update::ReadPack(&mut pack));
            pack
        }
        None => super::preferences::settings_texture_pack(),
    }
}

pub(super) fn reload(name: &CStr, desc: &EeGeTextureDescription) -> i32 {
    current().map_or(ee_base::fs::Error::NotFound.code(), |manager| manager.apply(Update::Reload(name, desc)))
}

#[cfg(not(test))]
pub(crate) fn find_file(screen_manager: usize, name: &CStr) -> (i32, FileHandle) {
    current()
        .map_or((ee_base::fs::Error::NotFound.code(), FileHandle::NULL), |manager| manager.lookup(screen_manager, name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_screen_cannot_use_another_managers_path() {
        let first = Manager::new();
        let other = Manager::new();
        let retained = first.clone();
        let address = first.address() as usize;
        drop(first);
        assert_eq!(retained.address() as usize, address);
        assert_eq!(other.lookup(address, c"missing"), (ee_base::fs::Error::NotFound.code(), FileHandle::NULL));
        assert_eq!(retained.lookup(0, c"missing"), (ee_base::fs::Error::NotFound.code(), FileHandle::NULL));
        assert_eq!(retained.lookup(address, c"missing"), (ee_base::fs::Error::NotFound.code(), FileHandle::NULL));
        assert_eq!(retained.apply(Update::Filter(2)), 0);
        assert_eq!(retained.apply(Update::Clear), 0);
    }

    #[test]
    fn the_manager_loads_through_its_own_pack() {
        let manager = Manager::new();
        let read = |manager: &Manager| {
            let mut pack = TexturePack::default();
            manager.apply(Update::ReadPack(&mut pack));
            pack
        };
        assert_eq!(read(&manager).enabled_pack_name(b"textures\\x"), None, "the settings' resolution 0: no pack");
        manager.apply(Update::SetPack(b"textures-4x", 2, 1));
        let pack = read(&manager);
        assert_eq!(pack.enabled_pack_name(b"textures\\x").as_deref(), Some(&b"textures-4x\\x"[..]));
        assert_eq!(pack.logical_shift(), 1);
    }
}
