//! Rasterizer base state, drawing lock, per-screen state, visibility tests and activation.
//! Each rasterizer owns a name, a drawing lock and its per-screen records; what it makes and releases around it (the
//! name, the lock, the plug-in's activation, the screens' surfaces and texture) are its [`RasterizerHost`]'s, which
//! the tests record to check resource lifetime and activation order.
//!
//! A screen's record (`EeGeRastScreen`) is `GERScreenState`'s layout: the plug-in reads and writes its device-side
//! fields through `GERasterizer::GetScreenState`, a pointer into the record, as it read the C++ struct (GERasterizer.cpp
//! pins the layout). The viewport inside it is `GeViewport`, `GEViewport`'s mirror, so `GetViewport` still returns a
//! reference.

use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use crate::ge::viewport::GeViewport;
use ee_base::math::types::{Ge3DPoint, GeTransformation};
use ee_sim::world::unit::ModelVolumes;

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
    pub screen: *mut c_void,
    pub primary_surface: *mut c_void,
    pub secondary_surface: *mut c_void,
    pub render_target: *mut c_void,
    pub texture: *mut c_void,
    pub window: *mut c_void,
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
    fn new(screen: *mut c_void) -> EeGeRastScreen {
        EeGeRastScreen {
            viewport: GeViewport::default(),
            fog: EeGeRastFog { color: WHITE, kind: 0, density: 1.0, start: 0.0, end: 1.0, scale: 1.0 },
            screen,
            primary_surface: std::ptr::null_mut(),
            secondary_surface: std::ptr::null_mut(),
            render_target: std::ptr::null_mut(),
            texture: std::ptr::null_mut(),
            window: std::ptr::null_mut(),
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

/// The calls a rasterizer makes on the objects around it (its name, drawing lock, plug-in and screens' resources).
pub trait RasterizerHost: Sync {
    /// `new UString(name)`: the rasterizer's copy of the `UString*` `name`.
    fn name_new(&self, name: usize) -> usize;
    /// `delete name`.
    fn name_delete(&self, name: usize);
    /// `TSScheduler::CreateCriticalSection` (always `kErrorOK`): the drawing lock.
    fn lock_create(&self) -> usize;
    /// `TSScheduler::DestroyCriticalSection(lock)`.
    fn lock_destroy(&self, lock: usize);
    /// The plug-in's `ActivateRasterizer()` of the rasterizer `owner`: its status.
    fn activate(&self, owner: usize) -> isize;
    /// `surface->Dereference()`.
    fn surface_release(&self, surface: usize);
    /// `texture->Dereference()` (GETexture's own).
    fn texture_dereference(&self, texture: usize);
}

/// A `GERasterizer*`: the rasterizer's Rust object and its DX7 plug-in. The start-up makes the one the game uses
/// (`startup::tnl_rasterizer`); repr(C) because the game's glue (gamecpp rast.rs `GeRasterizerCxx`) reads the same
/// two fields from `gRasterizer`.
#[repr(C)]
#[derive(Debug)]
pub struct RasterizerRecord {
    /// `mRust`.
    pub rust: *mut EeGeRasterizer,
    /// `mDX7`.
    pub dx7: *mut RecordDx7,
}

/// The record's plug-in (the DX7 plug-in is not in the unit tests' build).
#[cfg(not(test))]
pub type RecordDx7 = crate::dx7::rastobj::EeDx7Rasterizer;
#[cfg(test)]
pub type RecordDx7 = c_void;

impl RasterizerRecord {
    /// The record at a rasterizer's owner handle.
    ///
    /// # Safety
    /// `owner` is a live record (the records live for the program).
    pub unsafe fn from_owner(owner: usize) -> &'static Self {
        &*(owner as *const Self)
    }
}

/// The game's objects: the name a `UString`, the lock ee_base's, the plug-in DX7's, the resources `cppobj` shells.
#[cfg(not(test))]
pub struct GameRasterizerHost;

#[cfg(not(test))]
impl RasterizerHost for GameRasterizerHost {
    fn name_new(&self, name: usize) -> usize {
        // SAFETY: the constructor's `UString*`
        unsafe { crate::ge::cppobj::owned::str_new_copy(name) }
    }
    fn name_delete(&self, name: usize) {
        // SAFETY: the copy `name_new` made
        unsafe { crate::ge::cppobj::owned::str_delete(name) }
    }
    fn lock_create(&self) -> usize {
        ee_base::ts::ee_ts_section_new() as usize
    }
    fn lock_destroy(&self, lock: usize) {
        // SAFETY: the lock `lock_create` made, at its last use
        unsafe { ee_base::ts::ee_ts_section_free(lock as *mut ee_base::ts::EeTsSection) }
    }
    fn activate(&self, owner: usize) -> isize {
        // SAFETY: `owner` is the rasterizer's record
        let dx7 = unsafe { RasterizerRecord::from_owner(owner) }.dx7;
        if dx7.is_null() {
            0
        } else {
            // SAFETY: the record's live plug-in
            unsafe { crate::dx7::rastobj::EeDx7Rasterizer::activate_rasterizer(dx7) as isize }
        }
    }
    fn surface_release(&self, surface: usize) {
        // SAFETY: a surface a screen record holds referenced
        let shared = unsafe { crate::ge::cppobj::Shared::from_handle(surface) };
        shared.expect("a surface").release();
    }
    fn texture_dereference(&self, texture: usize) {
        // SAFETY: the texture a screen record holds referenced
        let shell = unsafe { crate::ge::cppobj::TextureShell::from_handle(texture) };
        shell.expect("a texture").dereference();
    }
}

/// A field of the rasterizer (`ee_ge_rast_get`/`ee_ge_rast_set`). Floats cross as their bits.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeGeRastVal {
    /// `mAmbientIntensity` (bits; read only: `SetAmbientIntensity` sets it).
    AmbientIntensity = 1,
    /// `mCulling` (read only: `SetCulling` sets it).
    Culling,
    /// `mIsPolyAreaProfiling`.
    IsPolyAreaProfiling,
    /// `mIsActivated` (read only).
    IsActivated,
    /// `mName`: the C++ `UString*` (read only).
    Name,
    /// `mScreenStates.size()` (read only).
    ScreenCount,
    /// `mScreenID`.
    ScreenId,
    /// `mDrawingAccess` (read only).
    DrawingAccess,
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
    ambient_color: EeGeRastColor,
    computed_ambient_color: EeGeRastColor,
    /// `mScreenStates`: each record boxed, its address handed to the plug-in.
    #[allow(clippy::vec_box)] // the plug-in retains screen addresses across vector growth
    screens: Vec<Box<EeGeRastScreen>>,
    drawing_access: usize,
    ambient_intensity: f32,
    culling: u32,
    is_poly_area_profiling: bool,
    is_activated: bool,
    /// `mName`, a C++ `UString`.
    name: usize,
    screen_id: u32,
}

/// `GERasterizer::sRasterizers`: the plug-ins' rasterizers, in load order.
static RASTERIZERS: Mutex<Vec<usize>> = Mutex::new(Vec::new());
/// `GERasterizer::sActiveRasterizer`.
static ACTIVE: AtomicUsize = AtomicUsize::new(0);

/// `GEViewport::NormalizePerspectiveCameraPoint`'s x and w.
fn perspective_x(v: &GeViewport, p: Ge3DPoint) -> (f32, f32) {
    (p.x * v.perspective_scale, p.y)
}

/// `GEViewport::NormalizeOrthographicCameraPoint`'s x.
fn orthographic_x(v: &GeViewport, p: Ge3DPoint) -> f32 {
    p.x * v.orthographic_scale
}

/// A placed model's transformation: its location times its frame's internal transform, scaled about its location.
fn placed_transformation(location: &GeTransformation, internal: &GeTransformation, scale: f32) -> GeTransformation {
    let mut t = location.compose(internal);
    if scale != 1.0 {
        t.scale(scale, scale, scale);
        t.m[0][3] = location.m[0][3];
        t.m[1][3] = location.m[1][3];
        t.m[2][3] = location.m[2][3];
    }
    t
}

/// `GetPixelSize(placed model, viewport, orthographic)` of a loaded model: its location times its frame's internal
/// transform, scaled about its location, its record's centre through that and the camera, and its frame's radius.
pub fn placed_pixel_size(
    location: &GeTransformation,
    scale: f32,
    frame: usize,
    model: &crate::openformats::model_info::ModelInfo,
    v: &GeViewport,
    orthographic: bool,
) -> f32 {
    let internal = model.internal(frame).unwrap_or(GeTransformation::IDENTITY);
    let t = placed_transformation(location, &internal, scale);
    let camera = v.camera_inverse.apply_point(t.apply_point(model.center));
    let radius = model.radius(frame).unwrap_or_default() * scale;
    pixel_width(v, camera, radius, orthographic)
}

/// `GetPixelSize(placed model, viewport, orthographic)` of a built model a unit's physical model keeps as its
/// bounding volumes (the farm's ground; its internal transform the identity).
pub fn volumes_pixel_size(
    location: &GeTransformation,
    scale: f32,
    volumes: &ModelVolumes,
    v: &GeViewport,
    orthographic: bool,
) -> f32 {
    let t = placed_transformation(location, &GeTransformation::IDENTITY, scale);
    let camera = v.camera_inverse.apply_point(t.apply_point(volumes.center));
    pixel_width(v, camera, volumes.radius * scale, orthographic)
}

/// The width in pixels of a sphere of `radius` around the camera point `camera` (the end of both `GetPixelSize`s).
fn pixel_width(v: &GeViewport, mut camera: Ge3DPoint, radius: f32, orthographic: bool) -> f32 {
    let x = camera.x;
    camera.x = x - radius;
    let mut width;
    if !orthographic {
        let (px, w) = perspective_x(v, camera);
        let left = if w != 0.0 { px / w } else { 0.0 };
        camera.x = x + radius;
        let (px, w) = perspective_x(v, camera);
        width = if w != 0.0 { px / w - left } else { 0.0 };
    } else {
        let left = orthographic_x(v, camera);
        camera.x = x + radius;
        width = orthographic_x(v, camera) - left;
    }
    if width >= 0.0 {
        width *= v.half_width;
    } else {
        width = v.half_width * 2.0;
    }
    width
}

impl EeGeRasterizer {
    /// `GERasterizer(inName)`: the name and drawing lock, initially inactive, culling counter-clockwise, screen 1;
    /// `owner` is its `GERasterizer*`, `name` a `UString*`.
    pub fn new(host: &'static dyn RasterizerHost, owner: usize, name: usize) -> Box<Self> {
        let name = host.name_new(name);
        let drawing_access = host.lock_create();
        Box::new(EeGeRasterizer {
            host,
            owner,
            ambient_color: WHITE,
            computed_ambient_color: WHITE,
            screens: Vec::new(),
            drawing_access,
            ambient_intensity: 0.0,
            culling: CULL_CCW,
            is_poly_area_profiling: false,
            is_activated: false,
            name,
            screen_id: 1,
        })
    }

    /// `Activate()`: the plug-in's `ActivateRasterizer`, then activated (and the active rasterizer) on success.
    ///
    /// # Safety
    /// `p` is live and not borrowed: the plug-in's activation reaches the rasterizer again.
    pub unsafe fn activate(p: *mut Self) -> isize {
        let (host, owner) = ((*p).host, (*p).owner);
        let result = host.activate(owner);
        let activated = result == ERROR_OK;
        (*p).is_activated = activated;
        ACTIVE.store(if activated { owner } else { 0 }, Ordering::SeqCst);
        result
    }

    /// `Deactivate()`: every screen's record deleted (releasing its surfaces and texture), no active rasterizer.
    pub fn deactivate(&mut self) {
        for state in std::mem::take(&mut self.screens) {
            for surface in [state.primary_surface, state.secondary_surface, state.render_target] {
                if !surface.is_null() {
                    self.host.surface_release(surface as usize);
                }
            }
            if !state.texture.is_null() {
                self.host.texture_dereference(state.texture as usize);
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

    /// `GetName()`: the rasterizer's `UString*`.
    pub fn name(&self) -> usize {
        self.name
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

    /// The drawing lock (`mDrawingAccess`).
    pub fn drawing_access(&self) -> usize {
        self.drawing_access
    }

    /// Borrow a screen for the current operation. The records remain at
    /// stable addresses until deactivation, even when new screens are added.
    pub fn screen(&self, screen: u32) -> &EeGeRastScreen {
        &self.screens[screen as usize]
    }

    pub fn screen_mut(&mut self, screen: u32) -> &mut EeGeRastScreen {
        &mut self.screens[screen as usize]
    }

    pub(crate) fn add_screen(&mut self, screen: *mut c_void) {
        self.screens.push(Box::new(EeGeRastScreen::new(screen)));
    }

    /// Change one ambient component and return the resulting device colour.
    pub(crate) fn set_ambient(&mut self, color: Option<EeGeRastColor>, intensity: f32) -> EeGeRastColor {
        match color {
            Some(c) => self.ambient_color = c,
            None => self.ambient_intensity = intensity,
        }
        let (c, i) = (self.ambient_color, self.ambient_intensity);
        self.computed_ambient_color = EeGeRastColor { red: c.red * i, green: c.green * i, blue: c.blue * i };
        self.computed_ambient_color
    }
}

impl Drop for EeGeRasterizer {
    /// `~GERasterizer()`: the drawing lock released, then the name. The screen records are freed without releasing
    /// their surfaces (the original's vector freed only its array).
    fn drop(&mut self) {
        self.host.lock_destroy(self.drawing_access);
        self.host.name_delete(self.name);
    }
}

/// A field read (the header's accessors).
///
/// # Safety
/// `p` is live.
pub unsafe fn ee_ge_rast_get(p: *mut EeGeRasterizer, field: EeGeRastVal) -> isize {
    let r = &*p;
    match field {
        EeGeRastVal::AmbientIntensity => r.ambient_intensity.to_bits() as isize,
        EeGeRastVal::Culling => r.culling as isize,
        EeGeRastVal::IsPolyAreaProfiling => r.is_poly_area_profiling as isize,
        EeGeRastVal::IsActivated => r.is_activated as isize,
        EeGeRastVal::Name => r.name as isize,
        EeGeRastVal::ScreenCount => r.screens.len() as isize,
        EeGeRastVal::ScreenId => r.screen_id as isize,
        EeGeRastVal::DrawingAccess => r.drawing_access as isize,
    }
}

/// A field write (`SetPolyAreaProfiling`, `SetScreenID`, the base's `SetCulling`); the read-only fields are ignored.
///
/// # Safety
/// `p` is live.
pub unsafe fn ee_ge_rast_set(p: *mut EeGeRasterizer, field: EeGeRastVal, value: isize) {
    let r = &mut *p;
    match field {
        EeGeRastVal::Culling => r.culling = value as u32,
        EeGeRastVal::IsPolyAreaProfiling => r.is_poly_area_profiling = value != 0,
        EeGeRastVal::ScreenId => r.screen_id = value as u32,
        _ => {}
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
pub fn active() -> *mut c_void {
    ACTIVE.load(Ordering::SeqCst) as *mut c_void
}

/// `GERasterizer::SetActiveRasterizer(inRasterizer)` (the plug-in's activation).
pub fn ee_ge_rast_set_active(rasterizer: *mut c_void) {
    ACTIVE.store(rasterizer as usize, Ordering::SeqCst);
}

/// `GERasterizer::sRasterizers`, the plug-ins' rasterizers in load order (their `GERasterizer*`s).
pub mod list {
    use super::RASTERIZERS;

    fn locked() -> std::sync::MutexGuard<'static, Vec<usize>> {
        RASTERIZERS.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Forgets every rasterizer.
    pub fn clear() {
        locked().clear();
    }

    /// Adds `rasterizer` last.
    pub fn add(rasterizer: usize) {
        locked().push(rasterizer);
    }

    /// The number of rasterizers.
    pub fn count() -> usize {
        locked().len()
    }

    /// The rasterizer at `index`.
    pub fn get(index: usize) -> Option<usize> {
        locked().get(index).copied()
    }

    /// `GERasterizer::GetRasterizer(index)`: the rasterizer at `index` as the game's `GERasterizer*` (NULL past the
    /// end).
    pub fn rasterizer(index: usize) -> *mut std::ffi::c_void {
        get(index).unwrap_or(0) as *mut std::ffi::c_void
    }
}

#[cfg(test)]
#[path = "rastobj_tests.rs"]
mod tests;
