//! Rasterizer base state, per-screen state, visibility tests and activation.
//! Each rasterizer owns a name and its per-screen records; what it reaches around it (the plug-in's activation, the
//! screens' surfaces and texture) are its [`RasterizerHost`]'s, which the tests record to check resource lifetime
//! and activation order. (The original's drawing lock, `mDrawingAccess`, was made and never taken: it is gone.)
//!
//! A screen's record (`EeGeRastScreen`) is `GERScreenState`'s layout: the plug-in reads and writes its device-side
//! fields through `GERasterizer::GetScreenState`, a pointer into the record, as it read the C++ struct (GERasterizer.cpp
//! pins the layout). The viewport inside it is `GeViewport`, `GEViewport`'s mirror, so `GetViewport` still returns a
//! reference.

use parking_lot::ReentrantMutex;
use std::cell::RefCell;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::sync::OnceLock;

use crate::dx7::api::Gx;
use crate::ge::cppobj::{ScreenShell, SurfaceShell};
use crate::ge::viewport::GeViewport;

/// `GERScreenState`: one screen's render state, in the C++'s member order.
#[derive(Clone, Copy, Debug)]
pub struct EeGeRastScreen {
    pub viewport: GeViewport,
    pub screen: ScreenShell,
    pub primary_surface: Option<SurfaceShell>,
    pub secondary_surface: Option<SurfaceShell>,
    pub render_target: Option<SurfaceShell>,
    pub window: Option<crate::ge::cppobj::WindowShell>,
    pub drawn_poly_area: f32,
    pub drawn_poly_area_per_frame: f32,
    pub drawn_poly_area_per_second: f32,
    pub drawn_polys_per_frame: f32,
    pub drawn_polys_per_second: f32,
    pub frames_per_second: f32,
    pub scene_polys_per_frame: f32,
    pub scene_polys_per_second: f32,
    pub total_texture_changes_per_frame: f32,
    pub drawn_poly_count: u32,
    /// The plug-in's frame counters (frames, scene polygons, the last time, texture changes).
    pub counters: [u32; 4],
    pub is_screen_activated: bool,
    pub wait_for_vsync: bool,
}

impl EeGeRastScreen {
    /// `GERScreenState(inScreen)`: a default viewport, no surfaces, zero statistics, waiting for the vertical
    /// sync.
    pub(crate) fn new(screen: ScreenShell) -> EeGeRastScreen {
        EeGeRastScreen {
            viewport: GeViewport::default(),
            screen,
            primary_surface: None,
            secondary_surface: None,
            render_target: None,
            window: None,
            drawn_poly_area: 0.0,
            drawn_poly_area_per_frame: 0.0,
            drawn_poly_area_per_second: 0.0,
            drawn_polys_per_frame: 0.0,
            drawn_polys_per_second: 0.0,
            frames_per_second: 0.0,
            scene_polys_per_frame: 0.0,
            scene_polys_per_second: 0.0,
            total_texture_changes_per_frame: 0.0,
            drawn_poly_count: 0,
            counters: [0; 4],
            is_screen_activated: false,
            wait_for_vsync: true,
        }
    }
}

/// The calls a rasterizer makes on the objects around it (its plug-in and screens' resources).
pub trait RasterizerHost: Sync {
    /// The plug-in's `ActivateRasterizer()` of the rasterizer `owner`: its status and the screens it found valid
    /// (`AddValidScreen`'s), in their order, as fresh screen records.
    fn activate(&self, gx: &mut dyn Gx, owner: usize) -> (isize, Vec<EeGeRastScreen>);
    /// `surface->Dereference()`.
    fn surface_release(&self, gx: &mut dyn Gx, surface: SurfaceShell);
}

/// A process-lifetime rasterizer. Publish both halves together. One lock keeps
/// the GE and DX7 paths in the same order, including activation (GE calls DX7).
/// Separate cells permit that callback while rejecting a second edit of either
/// half. Callers doing GX work enter the graphics system before this record.
#[derive(Default)]
pub struct RasterizerRecord {
    parts: OnceLock<ReentrantMutex<RasterizerParts>>,
}

struct RasterizerParts {
    base: RefCell<Box<EeGeRasterizer>>,
    dx7: RefCell<Box<RecordDx7>>,
}

impl std::fmt::Debug for RasterizerRecord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RasterizerRecord").field("initialized", &self.initialized()).finish()
    }
}

impl RasterizerRecord {
    pub(super) const fn empty() -> Self {
        Self { parts: OnceLock::new() }
    }

    pub(super) fn initialize(&'static self, make: impl FnOnce() -> (Box<EeGeRasterizer>, Box<RecordDx7>)) {
        self.parts.get_or_init(|| {
            let (base, dx7) = make();
            let parts = RasterizerParts { base: RefCell::new(base), dx7: RefCell::new(dx7) };
            ReentrantMutex::new(parts)
        });
    }

    pub(super) fn initialized(&self) -> bool {
        self.parts.get().is_some()
    }

    fn with_parts<R>(&self, f: impl FnOnce(&RasterizerParts) -> R) -> R {
        let guard = self.parts.get().expect("rasterizer not initialized").lock();
        f(&guard)
    }

    pub fn with_base<R>(&self, f: impl FnOnce(&mut EeGeRasterizer) -> R) -> R {
        self.with_parts(|parts| f(&mut parts.base.borrow_mut()))
    }

    pub fn with_dx7<R>(&self, f: impl FnOnce(&mut RecordDx7) -> R) -> R {
        self.with_parts(|parts| f(&mut parts.dx7.borrow_mut()))
    }

    pub fn with_pair<R>(&self, f: impl FnOnce(&mut EeGeRasterizer, &mut RecordDx7) -> R) -> R {
        self.with_parts(|parts| f(&mut parts.base.borrow_mut(), &mut parts.dx7.borrow_mut()))
    }
}

/// The record's plug-in (the DX7 plug-in is not in the unit tests' build).
#[cfg(not(test))]
pub type RecordDx7 = crate::dx7::rastobj::EeDx7Rasterizer;
#[cfg(test)]
pub type RecordDx7 = u32;

/// The game's objects: the lock ee_base's, the plug-in DX7's, the resources `cppobj` shells.
#[cfg(not(test))]
pub struct GameRasterizerHost;

#[cfg(not(test))]
impl RasterizerHost for GameRasterizerHost {
    fn activate(&self, mut gx: &mut dyn Gx, owner: usize) -> (isize, Vec<EeGeRastScreen>) {
        let activated = crate::ge::startup::game_rasterizer(owner)
            .map(|game| game.with_dx7(|dx7| dx7.activate_rasterizer(&mut gx)));
        let Some((status, screens)) = activated else { return (0, Vec::new()) };
        (status, screens.into_iter().map(EeGeRastScreen::new).collect())
    }
    fn surface_release(&self, gx: &mut dyn Gx, surface: SurfaceShell) {
        surface.shared().release(gx);
    }
}

/// `kErrorOK`.
const ERROR_OK: isize = 0;

/// The rasterizer.
pub struct EeGeRasterizer {
    host: &'static dyn RasterizerHost,
    /// The C++ rasterizer (`this`).
    owner: usize,
    /// `mScreenStates`: each record boxed, its address handed to the plug-in.
    #[allow(clippy::vec_box)] // the plug-in retains screen addresses across vector growth
    screens: Vec<Box<EeGeRastScreen>>,
    is_activated: bool,
    /// `mName`.
    name: String,
    screen_id: u32,
}

/// A rasterizer by its record's address (the game's `GERasterizer*`): an id, its record reached through
/// [`RasterizerId::record`], which knows only the records the start-up made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RasterizerId(std::num::NonZeroUsize);

impl RasterizerId {
    /// The rasterizer whose record is at `address` (None for 0).
    pub fn from_address(address: usize) -> Option<Self> {
        std::num::NonZeroUsize::new(address).map(Self)
    }

    /// The rasterizer of `record`.
    pub fn of(record: &'static RasterizerRecord) -> Self {
        Self::from_address(core::ptr::from_ref(record).expose_provenance()).expect("a reference")
    }

    /// The record's address.
    pub fn address(self) -> usize {
        self.0.get()
    }

    /// The rasterizer's record (None for one the start-up did not make).
    #[cfg(not(test))]
    pub fn record(self) -> Option<&'static RasterizerRecord> {
        crate::ge::startup::game_rasterizer(self.address())
    }
}

// the game's seams log a rasterizer by its id
impl ee_base::seam::FakeArg for RasterizerId {}

/// `GERasterizer::sRasterizers`: the plug-ins' rasterizers, in load order.
static RASTERIZERS: Mutex<Vec<RasterizerId>> = Mutex::new(Vec::new());
/// `GERasterizer::sActiveRasterizer`.
static ACTIVE: AtomicUsize = AtomicUsize::new(0);

impl EeGeRasterizer {
    /// `GERasterizer(inName)`: the name, initially inactive, screen 1;
    /// `owner` is its `GERasterizer*`.
    pub fn new(host: &'static dyn RasterizerHost, owner: usize, name: &str) -> Box<Self> {
        Box::new(EeGeRasterizer {
            host,
            owner,
            screens: Vec::new(),
            is_activated: false,
            name: name.to_owned(),
            screen_id: 1,
        })
    }

    /// `Activate()`: the plug-in's `ActivateRasterizer`, its valid screens added, then activated (and the active
    /// rasterizer) on success.
    pub fn activate(&mut self, gx: &mut dyn Gx) -> isize {
        let (result, screens) = self.host.activate(gx, self.owner);
        self.screens.extend(screens.into_iter().map(Box::new));
        let activated = result == ERROR_OK;
        self.is_activated = activated;
        ACTIVE.store(if activated { self.owner } else { 0 }, Ordering::SeqCst);
        result
    }

    /// `Deactivate()`: every screen's record deleted (releasing its surfaces; the original's screen texture was never set), no active rasterizer.
    pub fn deactivate(&mut self, gx: &mut dyn Gx) {
        for state in std::mem::take(&mut self.screens) {
            for surface in [state.primary_surface, state.secondary_surface, state.render_target].into_iter().flatten() {
                self.host.surface_release(gx, surface);
            }
        }
        ACTIVE.store(0, Ordering::SeqCst);
        self.is_activated = false;
    }

    /// `IsActivated()`.
    pub fn is_activated(&self) -> bool {
        self.is_activated
    }

    /// `GetName()`.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The number of screen records (`mScreenStates.size()`).
    pub fn screen_count(&self) -> usize {
        self.screens.len()
    }

    /// `GetScreenID()`.
    pub fn screen_id(&self) -> u32 {
        self.screen_id
    }

    /// `SetScreenID(id)`.
    pub fn set_screen_id(&mut self, id: u32) {
        self.screen_id = id;
    }

    /// Borrow a screen for the current operation. The records remain at
    /// stable addresses until deactivation, even when new screens are added.
    pub fn screen(&self, screen: u32) -> &EeGeRastScreen {
        &self.screens[screen as usize]
    }

    pub fn screen_mut(&mut self, screen: u32) -> &mut EeGeRastScreen {
        &mut self.screens[screen as usize]
    }
}

/// `GERasterizer::GetActiveRasterizer()`.
pub fn active() -> Option<RasterizerId> {
    RasterizerId::from_address(ACTIVE.load(Ordering::SeqCst))
}

/// `GERasterizer::SetActiveRasterizer(inRasterizer)` (the plug-in's activation).
pub fn set_active(rasterizer: Option<RasterizerId>) {
    ACTIVE.store(rasterizer.map_or(0, RasterizerId::address), Ordering::SeqCst);
}

/// `GERasterizer::sRasterizers`, the plug-ins' rasterizers in load order (their `GERasterizer*`s).
pub mod list {
    use super::{RasterizerId, RASTERIZERS};

    fn locked() -> std::sync::MutexGuard<'static, Vec<RasterizerId>> {
        RASTERIZERS.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Forgets every rasterizer.
    pub fn clear() {
        locked().clear();
    }

    /// Adds `rasterizer` last.
    pub fn add(rasterizer: RasterizerId) {
        locked().push(rasterizer);
    }

    /// The number of rasterizers.
    pub fn count() -> usize {
        locked().len()
    }

    /// `GERasterizer::GetRasterizer(index)`: the rasterizer at `index` (None past the end).
    pub fn get(index: usize) -> Option<RasterizerId> {
        locked().get(index).copied()
    }
}

#[cfg(test)]
#[path = "rastobj_tests.rs"]
mod tests;
