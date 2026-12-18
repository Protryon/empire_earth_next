//! Rasterizer base state, per-screen state, visibility tests and activation.
//! Each rasterizer owns a name and its per-screen records; what it reaches around it (the plug-in's activation, the
//! screens' surfaces and texture) are its [`RasterizerHost`]'s, which the tests record to check resource lifetime
//! and activation order. (The original's drawing lock, `mDrawingAccess`, was made and never taken: it is gone.)
//!
//! A screen's record (`EeGeRastScreen`) is `GERScreenState`'s layout: the plug-in reads and writes its device-side
//! fields through `GERasterizer::GetScreenState`, a pointer into the record, as it read the C++ struct (GERasterizer.cpp
//! pins the layout). The viewport inside it is `GeViewport`, `GEViewport`'s mirror, so `GetViewport` still returns a
//! reference.

use ee_base::ustring::UString;
use parking_lot::ReentrantMutex;
use std::cell::RefCell;
use std::sync::atomic::{AtomicPtr, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::sync::OnceLock;

use crate::dx7::api::Gx;
use crate::ge::cppobj::{ScreenShell, SurfaceShell};
use crate::ge::viewport::GeViewport;

/// `GEColor`: red, green, blue.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeGeRastColor {
    pub red: f32,
    pub green: f32,
    pub blue: f32,
}

/// `GEColor()`: white.
const WHITE: EeGeRastColor = EeGeRastColor { red: 1.0, green: 1.0, blue: 1.0 };

/// `GERFogAttributes` (sizeof 0x20 on Windows).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeGeRastFog {
    pub color: EeGeRastColor,
    pub kind: u32,
    pub density: f32,
    pub start: f32,
    pub end: f32,
    /// `1 / (end - start)`.
    pub scale: f32,
}

/// `GERScreenState`: one screen's render state, in the C++'s member order.
#[derive(Clone, Copy, Debug)]
pub struct EeGeRastScreen {
    pub viewport: GeViewport,
    pub fog: EeGeRastFog,
    pub screen: ScreenShell,
    pub primary_surface: Option<SurfaceShell>,
    pub secondary_surface: Option<SurfaceShell>,
    pub render_target: Option<SurfaceShell>,
    pub window: Option<crate::ge::cppobj::WindowShell>,
    pub alpha_testing_ref_value: f32,
    pub drawn_poly_area: f32,
    pub drawn_poly_area_per_frame: f32,
    pub drawn_poly_area_per_second: f32,
    pub drawn_polys_per_frame: f32,
    pub drawn_polys_per_second: f32,
    pub frames_per_second: f32,
    pub scene_polys_per_frame: f32,
    pub scene_polys_per_second: f32,
    pub total_texture_changes_per_frame: f32,
    pub alpha_testing: u32,
    pub alpha_testing_compare_state: u32,
    pub anti_aliasing: u32,
    pub blend_source: u32,
    pub blend_destination: u32,
    pub color_keying: u32,
    pub dithering: u32,
    pub draw_style: u32,
    pub fog_state: u32,
    pub lighting: u32,
    pub projection_mode: u32,
    pub shading: u32,
    pub shading_color_source: u32,
    pub specular: u32,
    pub z_buffer: u32,
    pub z_compare: u32,
    pub drawn_poly_count: u32,
    /// The plug-in's frame counters (frames, scene polygons, the last time, texture changes).
    pub counters: [u32; 4],
    /// The plug-in's "a texture is set".
    pub has_texture: bool,
    pub is_screen_activated: bool,
    pub wait_for_vsync: bool,
}

impl EeGeRastScreen {
    /// `GERScreenState(inScreen)`: a default viewport and fog, no surfaces, zero statistics, waiting for the vertical
    /// sync. The render states and the alpha reference the original left unset are 0.
    pub(crate) fn new(screen: ScreenShell) -> EeGeRastScreen {
        EeGeRastScreen {
            viewport: GeViewport::default(),
            fog: EeGeRastFog { color: WHITE, kind: 0, density: 1.0, start: 0.0, end: 1.0, scale: 1.0 },
            screen,
            primary_surface: None,
            secondary_surface: None,
            render_target: None,
            window: None,
            alpha_testing_ref_value: 0.0,
            drawn_poly_area: 0.0,
            drawn_poly_area_per_frame: 0.0,
            drawn_poly_area_per_second: 0.0,
            drawn_polys_per_frame: 0.0,
            drawn_polys_per_second: 0.0,
            frames_per_second: 0.0,
            scene_polys_per_frame: 0.0,
            scene_polys_per_second: 0.0,
            total_texture_changes_per_frame: 0.0,
            alpha_testing: 0,
            alpha_testing_compare_state: 0,
            anti_aliasing: 0,
            blend_source: 0,
            blend_destination: 0,
            color_keying: 0,
            dithering: 0,
            draw_style: 0,
            fog_state: 0,
            lighting: 0,
            projection_mode: 0,
            shading: 0,
            shading_color_source: 0,
            specular: 0,
            z_buffer: 0,
            z_compare: 0,
            drawn_poly_count: 0,
            counters: [0; 4],
            has_texture: false,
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
#[derive(Debug, Default)]
pub struct RasterizerRecord {
    parts: OnceLock<ReentrantMutex<AtomicPtr<RasterizerParts>>>,
}

struct RasterizerParts {
    base: RefCell<Box<EeGeRasterizer>>,
    dx7: RefCell<Box<RecordDx7>>,
}

impl RasterizerRecord {
    pub(super) const fn empty() -> Self {
        Self { parts: OnceLock::new() }
    }

    pub(super) fn initialize(&'static self, make: impl FnOnce() -> (Box<EeGeRasterizer>, Box<RecordDx7>)) {
        self.parts.get_or_init(|| {
            let (base, dx7) = make();
            let parts = RasterizerParts { base: RefCell::new(base), dx7: RefCell::new(dx7) };
            ReentrantMutex::new(AtomicPtr::new(Box::leak(Box::new(parts))))
        });
    }

    pub(super) fn initialized(&self) -> bool {
        self.parts.get().is_some()
    }

    fn with_parts<R>(&self, f: impl FnOnce(&RasterizerParts) -> R) -> R {
        let guard = self.parts.get().expect("rasterizer not initialized").lock();
        // SAFETY: initialize publishes one permanent allocation owned by the static
        // record. No other path accesses its pointer. The guard excludes other
        // threads for the whole callback, and RefCell checks same-thread reentry.
        // The legacy screen/window/surface shells are non-owning pointers. They
        // remain subject to the game's GX serialization and activation lifetime.
        // Only the rasterizer state is guarded here, not independent shell users.
        let parts = unsafe { &*guard.load(Ordering::Relaxed) };
        f(parts)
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

/// A render state of one screen (`EeGeRastScreen::set_state`): the base's setters.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeGeRastState {
    AlphaTesting = 1,
    AlphaTestingCompareState,
    /// Bits of a float.
    AlphaTestingRefValue,
    AntiAliasing,
    ColorKeying,
    Dithering,
    DrawStyle,
    /// `SetFog`.
    FogState,
    /// `SetFogType`.
    FogType,
    /// `SetFogValue`: bits of a float.
    FogDensity,
    Lighting,
    ProjectionMode,
    Shading,
    ShadingColorSource,
    Specular,
    /// A bool.
    WaitForVSync,
    ZBuffer,
    ZCompare,
}

/// `kCullCCW`.
const CULL_CCW: u32 = 2;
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
    ambient_intensity: f32,
    culling: u32,
    is_poly_area_profiling: bool,
    is_activated: bool,
    /// `mName`.
    name: UString,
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
    /// `GERasterizer(inName)`: the name, initially inactive, culling counter-clockwise, screen 1;
    /// `owner` is its `GERasterizer*`.
    pub fn new(host: &'static dyn RasterizerHost, owner: usize, name: &str) -> Box<Self> {
        let name = UString::from_str_bytes(name);
        Box::new(EeGeRasterizer {
            host,
            owner,
            screens: Vec::new(),
            ambient_intensity: 0.0,
            culling: CULL_CCW,
            is_poly_area_profiling: false,
            is_activated: false,
            name,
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

    /// `mAmbientIntensity`.
    pub fn ambient_intensity(&self) -> f32 {
        self.ambient_intensity
    }

    /// `GetCulling()`.
    pub fn culling(&self) -> u32 {
        self.culling
    }

    /// `SetCulling(culling)` (the base's).
    pub fn set_culling(&mut self, culling: u32) {
        self.culling = culling;
    }

    /// `IsPolyAreaProfiling()`.
    pub fn is_poly_area_profiling(&self) -> bool {
        self.is_poly_area_profiling
    }

    /// `SetPolyAreaProfiling(on)`.
    pub fn set_poly_area_profiling(&mut self, on: bool) {
        self.is_poly_area_profiling = on;
    }

    /// `IsActivated()`.
    pub fn is_activated(&self) -> bool {
        self.is_activated
    }

    /// `GetName()`.
    pub fn name(&self) -> &UString {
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

impl EeGeRastScreen {
    /// Base render state, with floating point values stored as their bits.
    pub fn set_state(&mut self, state: EeGeRastState, value: isize) {
        let v = value as u32;
        let f = f32::from_bits(value as u32);
        match state {
            EeGeRastState::AlphaTesting => self.alpha_testing = v,
            EeGeRastState::AlphaTestingCompareState => self.alpha_testing_compare_state = v,
            EeGeRastState::AlphaTestingRefValue => self.alpha_testing_ref_value = f,
            EeGeRastState::AntiAliasing => self.anti_aliasing = v,
            EeGeRastState::ColorKeying => self.color_keying = v,
            EeGeRastState::Dithering => self.dithering = v,
            EeGeRastState::DrawStyle => self.draw_style = v,
            EeGeRastState::FogState => self.fog_state = v,
            EeGeRastState::FogType => self.fog.kind = v,
            EeGeRastState::FogDensity => self.fog.density = f,
            EeGeRastState::Lighting => self.lighting = v,
            EeGeRastState::ProjectionMode => self.projection_mode = v,
            EeGeRastState::Shading => self.shading = v,
            EeGeRastState::ShadingColorSource => self.shading_color_source = v,
            EeGeRastState::Specular => self.specular = v,
            EeGeRastState::WaitForVSync => self.wait_for_vsync = value != 0,
            EeGeRastState::ZBuffer => self.z_buffer = v,
            EeGeRastState::ZCompare => self.z_compare = v,
        }
    }

    pub fn set_blending(&mut self, source: u32, destination: u32) {
        self.blend_source = source;
        self.blend_destination = destination;
    }

    pub fn set_fog_range(&mut self, start: f32, end: f32) {
        self.fog.start = start;
        self.fog.end = end;
        self.fog.scale = 1.0 / (end - start);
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
