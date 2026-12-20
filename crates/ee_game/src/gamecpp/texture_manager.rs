//! The game's GE texture manager, owned here: the screen and the textures hold its shell, live until the last
//! operation has released the owner. Never hold the publication lock across a renderer or filesystem callback.

use ee_base::fs::{path_obj::SharedPath, spec::FileSpec, FileHandle};
use ee_render::ge::{
    cppobj::{ManagerShell, TextureShell},
    game_hosts::OwnedManager,
    texobj::EeGeTextureDescription,
    texobj_tex,
};
use ee_render::renderer::texture_files::TexturePack;
use std::{
    ffi::CStr,
    sync::{Arc, Mutex},
};

static LIVE: Mutex<Option<Arc<Manager>>> = Mutex::new(None);

pub(super) struct Manager {
    graphics: Arc<ee_render::renderer::system::Graphics>,
    /// The GE manager (None once given back, as the owner drops). The screen and the textures hold its shell.
    manager: Option<OwnedManager>,
    /// The search path the renderer's manager was given (it holds its own reference): the texture
    /// searches use it from here. Locked for every call, mutating ones serialized.
    access: Mutex<Option<SharedPath>>,
}

impl Manager {
    fn new(graphics: Arc<ee_render::renderer::system::Graphics>) -> Arc<Self> {
        let path = super::startup::data_path();
        // GE holds its own reference to the startup path. It loads through the texture pack the settings ask for
        // (EESetTextureResolution's).
        let pack = super::preferences::settings_texture_pack();
        ee_render::renderer::texture_pack_log::set_pack(&pack);
        let manager = OwnedManager::new(path.as_ref(), pack);
        Arc::new(Self { graphics, manager: Some(manager), access: Mutex::new(path) })
    }

    /// The `GETextureManager*` the screen and the textures hold.
    pub(super) fn shell(&self) -> ManagerShell {
        self.owned().shell()
    }

    fn owned(&self) -> &OwnedManager {
        self.manager.as_ref().expect("a live texture manager")
    }

    /// A screen can only search its own live manager.
    fn lookup(&self, screen_manager: Option<ManagerShell>, name: &CStr) -> (i32, FileHandle) {
        let mut spec = FileHandle::NULL;
        if screen_manager != Some(self.shell()) {
            return (ee_base::fs::Error::NotFound.code(), spec);
        }
        let result = self.apply(Update::Find(name, &mut spec));
        (result, spec)
    }

    fn apply(&self, update: Update<'_>) -> i32 {
        let mut path = self.access.lock().unwrap();
        let _held = Held::enter();
        let code = |result: Result<(), i32>| result.err().unwrap_or(texobj_tex::OK);
        // the calls that mutate the cache or change its path are serialized (`access`, `Held`)
        self.owned().with(|manager| match update {
            Update::Dump(file) => {
                FileHandle::lend_spec(file, |file| manager.dump(file));
                0
            }
            Update::Clear => code(self.graphics.with_gx(|gx| manager.remove_all(gx))),
            Update::Refresh => code(self.graphics.with_gx(|gx| manager.refresh_all(gx))),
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
                let t0 = std::time::Instant::now(); // TIMING-TEMP
                let cached = manager.holds(name.to_bytes());
                // The file is read and decoded before the graphics system is taken: a 4x pack texture's decode
                // would hold the render thread's frame for as long. `access` keeps the cache as found.
                let found = if std::env::var_os("EE_PRELOAD_OLD").is_some() { None } else { manager.find_uncached(name.to_bytes(), desc) }; // TIMING-TEMP
                *texture = self.graphics.with_gx(|gx| manager.load_found(gx, name.to_bytes(), desc, found));
                let ms = t0.elapsed().as_secs_f64() * 1000.0;
                if !cached {
                    ee_render::renderer::system::log_line(&format!("TIMING-TEMP texload {:?} ms={ms:.2} thread={:?}", name, std::thread::current().name()));
                }
                0
            }
            Update::Reload(name, desc) => code(self.graphics.with_gx(|gx| manager.reload(gx, name.to_bytes(), desc))),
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
        })
    }

    pub(super) fn dump(&self, file: &mut FileSpec) {
        self.apply(Update::Dump(file));
    }
}

impl Drop for Manager {
    fn drop(&mut self) {
        // only the last owner gives the GE manager back
        if let Some(manager) = self.manager.take() {
            self.graphics.with_gx(|gx| manager.destroy(gx));
        }
    }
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

pub(super) fn start(graphics: Arc<ee_render::renderer::system::Graphics>) {
    // A screen may retain the address until graphics shutdown. A repeated
    // startup must never replace the slot underneath that screen.
    if current().is_none() {
        let manager = Manager::new(graphics);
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
    Load(&'a CStr, &'a EeGeTextureDescription, &'a mut Option<TextureShell>),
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

pub(super) fn load(
    name: &CStr,
    desc: &EeGeTextureDescription,
) -> Option<(TextureShell, Arc<ee_render::renderer::system::Graphics>)> {
    let manager = current()?;
    let mut texture = None;
    manager.apply(Update::Load(name, desc, &mut texture));
    Some((texture?, manager.graphics.clone()))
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
pub(crate) fn find_file(screen_manager: Option<ManagerShell>, name: &CStr) -> (i32, FileHandle) {
    current()
        .map_or((ee_base::fs::Error::NotFound.code(), FileHandle::NULL), |manager| manager.lookup(screen_manager, name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_screen_cannot_use_another_managers_path() {
        let first = Manager::new(crate::graphics_owner::start());
        let other = Manager::new(crate::graphics_owner::start());
        let retained = first.clone();
        let shell = first.shell();
        drop(first);
        assert_eq!(retained.shell(), shell);
        assert_eq!(other.lookup(Some(shell), c"missing"), (ee_base::fs::Error::NotFound.code(), FileHandle::NULL));
        assert_eq!(retained.lookup(None, c"missing"), (ee_base::fs::Error::NotFound.code(), FileHandle::NULL));
        assert_eq!(retained.lookup(Some(shell), c"missing"), (ee_base::fs::Error::NotFound.code(), FileHandle::NULL));
        assert_eq!(retained.apply(Update::Filter(2)), 0);
        assert_eq!(retained.apply(Update::Clear), 0);
    }

    #[test]
    fn the_manager_loads_through_its_own_pack() {
        let manager = Manager::new(crate::graphics_owner::start());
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
