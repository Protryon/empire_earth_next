//! The rasterizer's render states set by Rust directly (game core lane, round 13): the Graphics Thread's host
//! cases that only called a `GERasterizer` member forwarding to the rasterizer's Rust objects (lle/GERasterizer.h:
//! `SetFog`, `SetLighting`, `SetZBuffer`, ..., `ClearZBuffer`, `Clear`, `GetFog`) are calls of those objects'
//! functions here. [`rast`] asks the host once for the current rasterizer's two objects and the screen
//! (`gRasterizer`, `gScreenIndex`); each method is the member's one statement. Only a game with a window draws (the
//! tour). The textures' stage setters and `Reference` likewise (`tex_*`), and the
//! terrain mesh's reads (`mesh_*`).

use std::ffi::c_void;

use ee_base::math::types::GeRectangle;
use ee_render::dx7::draw_ffi::{
    ee_dx7r_draw_grid_lines, ee_dx7r_draw_terrain, ee_dx7r_draw_terrain_grid, ee_dx7r_draw_terrain_highlight,
    ee_dx7r_draw_water, ee_dx7r_light_terrain, ee_dx7r_transform_to_camera,
};
use ee_render::dx7::rastobj::{ee_dx7r_deactivate, ee_dx7r_show_scene, ee_dx7r_video_memory, EeDx7Rasterizer};
use ee_render::ge::cppobj;
use ee_render::ge::rastobj::{
    ee_ge_rast_get, ee_ge_rast_ripple_values, ee_ge_rast_screen, ee_ge_rast_screen_set, ee_ge_rast_set, EeGeRastColor,
    EeGeRastScreen, EeGeRastState, EeGeRastVal, EeGeRasterizer,
};
pub(crate) use ee_render::ge::texobj_tex::EeGeTexStageField as TexStage;
use ee_render::ge::texobj_tex::{ee_ge_tex_set_stage, ee_ge_tex_set_stage_bias, EeGeTexture};
use ee_render::ge::tmobj::{ee_ge_tm_get, ee_ge_tm_visible_row_parts, EeGeTerrainMesh, EeGeTmVal};
use ee_render::gestate::{GEBlendFactor, GECompareFunction, GECullMode, GEZBufferMode};
use ee_render::geval::viewport::GeViewport;
use ee_sim::terrain::TerrainField;

/// `kZBufferDisabled`.
pub(crate) const Z_BUFFER_DISABLED: u32 = GEZBufferMode::kZBufferDisabled as u32;
/// `kZBufferTestOnly`.
pub(crate) const Z_BUFFER_TEST_ONLY: u32 = GEZBufferMode::kZBufferTestOnly as u32;
/// `kCompareLess`.
#[cfg_attr(test, allow(dead_code))] // (the command units' arrow, screens cu_direct.rs, not built for the tests)
pub(crate) const COMPARE_LESS: u32 = GECompareFunction::kCompareLess as u32;
/// `kCompareLessEqual`.
pub(crate) const COMPARE_LESS_EQUAL: u32 = GECompareFunction::kCompareLessEqual as u32;
/// `kCullNone`.
pub(crate) const CULL_NONE: u32 = GECullMode::kCullNone as u32;
/// `kBlendSrcAlpha`.
pub(crate) const BLEND_SRC_ALPHA: u32 = GEBlendFactor::kBlendSrcAlpha as u32;
/// `kBlendInvSrcAlpha`.
pub(crate) const BLEND_INV_SRC_ALPHA: u32 = GEBlendFactor::kBlendInvSrcAlpha as u32;

/// The current rasterizer's Rust objects (`mDX7`, `mRust`) and the current screen.
#[derive(Clone, Copy)]
pub(crate) struct Rast {
    dx7: *mut EeDx7Rasterizer,
    ge: *mut EeGeRasterizer,
    screen: u32,
}

/// `GERasterizer`'s members (lle/GERasterizer.h, whose static_assert checks this layout): `URust<EeGeRasterizer>
/// mRust`, `EeDx7Rasterizer* mDX7`.
#[repr(C)]
struct GeRasterizerCxx {
    ge: *mut EeGeRasterizer,
    dx7: *mut EeDx7Rasterizer,
}

/// `gRasterizer`'s two Rust objects (`mRust`, `mDX7`); null before the start-up selects one.
pub(crate) fn rasterizer_objects() -> (*mut EeGeRasterizer, *mut EeDx7Rasterizer) {
    objects_of(super::globals::get!(gRasterizer))
}

/// A `GERasterizer*`'s two Rust objects (null for null).
fn objects_of(rasterizer: *mut c_void) -> (*mut EeGeRasterizer, *mut EeDx7Rasterizer) {
    if rasterizer.is_null() {
        return (std::ptr::null_mut(), std::ptr::null_mut());
    }
    let cxx = super::records::at_head_mut::<GeRasterizerCxx>(rasterizer as usize, 0);
    (cxx.ge, cxx.dx7)
}

/// `gScreenIndex` (a reference to the preferences' `mScreenID`: global_objects.rs).
pub(crate) fn screen_index() -> u32 {
    super::records::settings().mScreenID as u32
}

/// `gRasterizer` on `gScreenIndex`.
pub(crate) fn rast() -> Rast {
    rast_on(screen_index())
}

/// A `GERasterizer*` (one of `GERasterizer::GetRasterizer`'s) on a screen.
pub(crate) fn rast_of(rasterizer: *mut c_void, screen: u32) -> Rast {
    let (ge, dx7) = objects_of(rasterizer);
    Rast { dx7, ge, screen }
}

/// `gRasterizer` on a screen.
pub(crate) fn rast_on(screen: u32) -> Rast {
    let (ge, dx7) = rasterizer_objects();
    Rast { dx7, ge, screen }
}

impl Rast {
    fn dx7_mut<'a>(self) -> &'a mut EeDx7Rasterizer {
        super::records::at_head_mut(self.dx7 as usize, 0)
    }
    fn screen_state_mut<'a>(self) -> &'a mut EeGeRastScreen {
        // SAFETY: the live rasterizer's screen record (read before the next state call)
        unsafe { &mut *ee_ge_rast_screen(self.ge, self.screen) }
    }
    fn screen_state<'a>(self) -> &'a EeGeRastScreen {
        self.screen_state_mut()
    }
    fn set_screen_state(self, state: EeGeRastState, value: isize) {
        // SAFETY: the live rasterizer
        unsafe { ee_ge_rast_screen_set(self.ge, self.screen, state, value) }
    }
    fn get_val(self, val: EeGeRastVal) -> isize {
        // SAFETY: the live rasterizer
        unsafe { ee_ge_rast_get(self.ge, val) }
    }
    /// `GetPrimarySurface(screen)`: the screen's primary `GESurface*`.
    pub(crate) fn primary_surface(self) -> *mut c_void {
        self.screen_state().primary_surface
    }
    /// `GetSecondarySurface(screen)`: the screen's secondary `GESurface*`.
    #[cfg_attr(test, allow(dead_code))] // (won_glue.rs's game host, not built for the tests)
    pub(crate) fn secondary_surface(self) -> *mut c_void {
        self.screen_state().secondary_surface
    }
    /// `SetFog`.
    pub(crate) fn set_fog(self, state: u32) {
        self.dx7_mut().set_fog(state, self.screen);
    }
    /// `GetFog`.
    pub(crate) fn fog(self) -> u32 {
        self.screen_state().fog_state as u32
    }
    /// `SetFogColor(GEColor(rgb))`.
    pub(crate) fn set_fog_color(self, rgb: &[f32]) {
        let color = EeGeRastColor { red: rgb[0], green: rgb[1], blue: rgb[2] };
        self.dx7_mut().set_fog_color(&color, self.screen);
    }
    /// `SetFogRange`.
    pub(crate) fn set_fog_range(self, start: f32, end: f32) {
        self.dx7_mut().set_fog_range(start, end, self.screen);
    }
    /// `SetFogType` (only recorded in the screen's state).
    pub(crate) fn set_fog_type(self, kind: u32) {
        self.set_screen_state(EeGeRastState::FogType, kind as isize)
    }
    /// `SetProjectionMode` (only recorded in the screen's state).
    pub(crate) fn set_projection_mode(self, mode: u32) {
        self.set_screen_state(EeGeRastState::ProjectionMode, mode as isize)
    }
    /// `SetAmbientColor(GEColor(rgb))`.
    pub(crate) fn set_ambient_color(self, rgb: &[f32]) {
        let color = EeGeRastColor { red: rgb[0], green: rgb[1], blue: rgb[2] };
        self.dx7_mut().set_ambient(Some(&color), 0.0, self.screen);
    }
    /// `SetAmbientIntensity`.
    pub(crate) fn set_ambient_intensity(self, intensity: f32) {
        self.dx7_mut().set_ambient(None, intensity, self.screen);
    }
    /// `SetAlphaTestingRefValue`.
    pub(crate) fn set_alpha_ref(self, value: f32) {
        self.dx7_mut().set_alpha_testing_ref_value(value, self.screen);
    }
    /// `GetAlphaTestingRefValue`.
    pub(crate) fn alpha_ref(self) -> f32 {
        self.screen_state().alpha_testing_ref_value
    }
    /// `RemoveAllLights`.
    pub(crate) fn remove_all_lights(self) {
        // SAFETY: the live rasterizer
        unsafe { ee_render::dx7::rastobj::EeDx7Rasterizer::remove_all_lights(self.dx7, self.screen) };
    }
    /// `SetLighting`.
    pub(crate) fn set_lighting(self, state: u32) {
        self.dx7_mut().set_lighting(state, self.screen);
    }
    /// `SetColorKeying`.
    pub(crate) fn set_color_keying(self, state: u32) {
        self.dx7_mut().set_color_keying(state, self.screen);
    }
    /// `SetShading`.
    pub(crate) fn set_shading(self, state: u32) {
        self.dx7_mut().set_shading(state, self.screen);
    }
    /// `SetSpecular`.
    pub(crate) fn set_specular(self, state: u32) {
        self.dx7_mut().set_specular(state, self.screen);
    }
    /// `SetDithering`.
    pub(crate) fn set_dithering(self, state: u32) {
        self.dx7_mut().set_dithering(state, self.screen);
    }
    /// `SetAntiAliasing`.
    pub(crate) fn set_anti_aliasing(self, state: u32) {
        self.dx7_mut().set_anti_aliasing(state, self.screen);
    }
    /// `SetAlphaTesting`.
    pub(crate) fn set_alpha_testing(self, state: u32) {
        self.dx7_mut().set_alpha_testing(state, self.screen);
    }
    /// `SetAlphaTestingCompareState`.
    pub(crate) fn set_alpha_compare(self, compare: u32) {
        self.dx7_mut().set_alpha_testing_compare_state(compare, self.screen);
    }
    /// `SetWaitForVSync` (only recorded in the screen's state).
    pub(crate) fn set_wait_for_vsync(self, state: bool) {
        self.set_screen_state(EeGeRastState::WaitForVSync, state as isize)
    }
    /// `SetWaterRippleEffect`.
    pub(crate) fn set_water_ripple(self, ripple: &[f32; 3]) {
        // SAFETY: the live rasterizer
        unsafe { ee_ge_rast_ripple_values(self.ge, ripple[0], ripple[1], ripple[2]) }
    }
    /// `ShowScene`.
    pub(crate) fn show_scene(self) -> i32 {
        // SAFETY: the live rasterizer
        unsafe { ee_dx7r_show_scene(self.dx7, self.screen) }
    }
    /// `Activate`.
    pub(crate) fn activate(self) -> i64 {
        // SAFETY: the live rasterizer
        unsafe { ee_render::ge::rastobj::EeGeRasterizer::activate(self.ge) as i64 }
    }
    /// `Deactivate`.
    pub(crate) fn deactivate(self) -> i32 {
        // SAFETY: the live rasterizer
        unsafe { ee_dx7r_deactivate(self.dx7) }
    }
    /// `GetIsActivated`.
    pub(crate) fn is_activated(self) -> bool {
        self.get_val(EeGeRastVal::IsActivated) != 0
    }
    /// `GetScreenCount`.
    pub(crate) fn screen_count(self) -> u32 {
        self.get_val(EeGeRastVal::ScreenCount) as u32
    }
    /// `GetName()`: the rasterizer's name (its C++ `UString`'s bytes).
    pub(crate) fn name(self) -> Vec<u8> {
        ustring_bytes(self.get_val(EeGeRastVal::Name) as *const c_void)
    }
    /// `GetScreen(screen)`: the screen's `GEScreen*`.
    pub(crate) fn screen_object(self) -> *mut c_void {
        self.screen_state().screen
    }
    /// `GetRenderTarget(screen)`: the screen's render target `GESurface*`.
    pub(crate) fn render_target(self) -> *mut c_void {
        self.screen_state().render_target
    }
    /// `GetIsScreenActivated(screen)`.
    #[cfg_attr(test, allow(dead_code))] // (the editor form, screens editor_sefmx_direct.rs, not built for the tests)
    pub(crate) fn is_screen_activated(self) -> bool {
        self.screen_state().is_screen_activated
    }
    /// `GetTotalVideoMemory(screen, out)` -> (the result, the bytes).
    pub(crate) fn total_video_memory(self) -> (i32, u32) {
        let mut bytes: u32 = 0;
        // SAFETY: the live rasterizer; our output
        let r = unsafe { ee_dx7r_video_memory(self.dx7, self.screen, true, &mut bytes) };
        (r, bytes)
    }
    /// `SetScreenID`.
    pub(crate) fn set_screen_id(self, id: u32) {
        // SAFETY: the live rasterizer
        unsafe { ee_ge_rast_set(self.ge, EeGeRastVal::ScreenId, id as isize) }
    }
    /// `SetShadingColorSource`.
    pub(crate) fn set_shading_color_source(self, source: u32) {
        self.dx7_mut().set_shading_color_source(source, self.screen);
    }
    /// `SetZBuffer`.
    pub(crate) fn set_z_buffer(self, mode: u32) {
        self.dx7_mut().set_z_buffer(mode, self.screen);
    }
    /// `SetZCompare`.
    pub(crate) fn set_z_compare(self, compare: u32) {
        self.dx7_mut().set_z_compare(compare, self.screen);
    }
    /// `SetCulling` (every screen's).
    pub(crate) fn set_culling(self, mode: u32) {
        self.dx7_mut().set_culling(mode);
    }
    /// `SetBlending`.
    pub(crate) fn set_blending(self, source: u32, destination: u32) {
        self.dx7_mut().set_blending(source, destination, self.screen);
    }
    /// `ClearZBuffer(z, rectangle)`.
    pub(crate) fn clear_z(self, z: f32, rectangle: &GeRectangle) {
        self.dx7_mut().clear_z(clear_rect(rectangle), z, self.screen);
    }
    /// `Clear(GEColor(0, 0, 0), rectangle)`.
    pub(crate) fn clear_black(self, rectangle: &GeRectangle) {
        self.dx7_mut().clear(clear_rect(rectangle), [0.0, 0.0, 0.0], self.screen);
    }
    /// `GetDirtyRectangleSupport` (the card flags' second; the first is `GetCanModulateTextureAlpha`).
    pub(crate) fn dirty_rectangle_support(self) -> bool {
        self.dx7_mut().card_flags(self.screen).1
    }
    /// `Light(mesh)`: the visible terrain's vertices lit.
    /// The lights gathered (None with no visible tile row): the new renderer's terrain lights its points with them.
    pub(crate) fn light_terrain(
        self,
        mesh: *const EeGeTerrainMesh,
        terrain: &TerrainField,
    ) -> Option<ee_render::renderer::terrain::TerrainLights> {
        // SAFETY: the live rasterizer and a live map's mesh
        unsafe { ee_dx7r_light_terrain(self.dx7, self.screen, mesh.cast_mut(), terrain) }
    }
    fn draw_mesh_pass(self, mesh: *const EeGeTerrainMesh, terrain: &TerrainField, orthographic: bool, pass: u8) {
        // SAFETY: the live rasterizer and a live map's mesh
        unsafe {
            match pass {
                0 => ee_dx7r_draw_terrain(self.dx7, self.screen, mesh.cast_mut(), terrain, orthographic),
                1 => ee_dx7r_draw_water(self.dx7, self.screen, mesh.cast_mut(), terrain, orthographic),
                _ => ee_dx7r_draw_terrain_grid(self.dx7, self.screen, mesh.cast_mut(), terrain, orthographic),
            };
        }
    }
    /// `Draw(mesh, orthographic)`: the visible terrain.
    pub(crate) fn draw_terrain(self, mesh: *const EeGeTerrainMesh, terrain: &TerrainField, orthographic: bool) {
        self.draw_mesh_pass(mesh, terrain, orthographic, 0);
    }
    /// `DrawWater(mesh, orthographic)`.
    pub(crate) fn draw_water(self, mesh: *const EeGeTerrainMesh, terrain: &TerrainField, orthographic: bool) {
        self.draw_mesh_pass(mesh, terrain, orthographic, 1);
    }
    /// `DrawTerrainGrid(mesh, orthographic)`.
    pub(crate) fn draw_terrain_grid(self, mesh: *const EeGeTerrainMesh, terrain: &TerrainField, orthographic: bool) {
        self.draw_mesh_pass(mesh, terrain, orthographic, 2);
    }
    /// `DrawTerrainHighlight(mesh, rectangle, orthographic, colour, opacity)`: `rectangle` is a `U2DRectangle<long>`'s
    /// members (bottom, left, right, top).
    pub(crate) fn draw_terrain_highlight(
        self,
        mesh: *const EeGeTerrainMesh,
        terrain: &TerrainField,
        rectangle: &[i32; 4],
        color: &[f32; 3],
        opacity: f32,
        orthographic: bool,
    ) {
        // SAFETY: the live rasterizer, a live map's mesh; the rectangle and colour outlive the call
        unsafe {
            ee_dx7r_draw_terrain_highlight(
                self.dx7,
                self.screen,
                mesh.cast_mut(),
                terrain,
                rectangle.as_ptr(),
                color.as_ptr(),
                opacity,
                orthographic,
            )
        };
    }
    /// `DrawGridLines(mesh, runs, texture, width, orthographic)`: each run is four longs.
    pub(crate) fn draw_grid_lines(
        self,
        mesh: *const EeGeTerrainMesh,
        terrain: &TerrainField,
        runs: &[[i32; 4]],
        texture: usize,
        width: f32,
        orthographic: bool,
    ) {
        // SAFETY: the live rasterizer, a live map's mesh; the runs outlive the call
        unsafe {
            ee_dx7r_draw_grid_lines(
                self.dx7,
                self.screen,
                mesh.cast_mut(),
                terrain,
                runs.as_ptr(),
                runs.len(),
                texture as *mut c_void,
                width,
                orthographic,
            )
        };
    }
    /// `TransformToCamera(mesh, viewport, scale, water_only, orthographic)`.
    pub(crate) fn transform_to_camera(
        self,
        mesh: *const EeGeTerrainMesh,
        terrain: &TerrainField,
        viewport: *const GeViewport,
        scale: f32,
        water_only: bool,
        orthographic: bool,
    ) -> (ee_render::renderer::terrain::Ripple, f32) {
        // SAFETY: the live rasterizer, a live map's mesh and viewport
        unsafe {
            ee_dx7r_transform_to_camera(
                self.dx7,
                mesh.cast_mut(),
                terrain,
                viewport.cast(),
                scale,
                water_only,
                orthographic,
            )
        }
    }
    /// `SetViewport(viewport)`.
    pub(crate) fn set_viewport(self, viewport: *const GeViewport) {
        self.dx7_mut().set_viewport(viewport_ref(viewport), self.screen);
    }
    /// `GetLighting(screen)`, `GetZBuffer(screen)`, `GetZCompare(screen)`.
    #[cfg_attr(test, allow(dead_code))]
    pub(crate) fn lighting(self) -> u32 {
        self.screen_state().lighting
    }
    #[cfg_attr(test, allow(dead_code))]
    pub(crate) fn z_buffer(self) -> u32 {
        self.screen_state().z_buffer
    }
    #[cfg_attr(test, allow(dead_code))]
    pub(crate) fn z_compare(self) -> u32 {
        self.screen_state().z_compare
    }
    /// `GetAmbientColor()` (the set colour, not the computed one).
    #[cfg_attr(test, allow(dead_code))]
    pub(crate) fn ambient_color(self) -> [f32; 3] {
        // SAFETY: the live rasterizer's colour
        let c = unsafe { &*ee_render::ge::rastobj::ee_ge_rast_color(self.ge, false) };
        [c.red, c.green, c.blue]
    }
    /// `GetAmbientIntensity()`.
    #[cfg_attr(test, allow(dead_code))]
    pub(crate) fn ambient_intensity(self) -> f32 {
        // SAFETY: the live rasterizer
        unsafe { ee_render::ge::rastobj::ee_ge_rast_ambient_intensity(self.ge) }
    }
    /// `Draw(model, screen, opacity, orthographic)`.
    #[cfg_attr(test, allow(dead_code))]
    pub(crate) fn draw_model(self, model: usize, opacity: f32, orthographic: bool) -> i32 {
        // SAFETY: the live rasterizer and model
        unsafe {
            ee_render::dx7::draw_ffi::ee_dx7r_draw_model(self.dx7, self.screen, model as _, opacity, orthographic)
        }
    }
    /// `Draw(bitmap, screen)` of a `GEBitmap*` (its Rust bitmap's, read in place).
    #[cfg_attr(test, allow(dead_code))]
    pub(crate) fn draw_bitmap(self, bitmap: usize) -> i32 {
        // SAFETY: the live rasterizer; a live GEBitmap (or NULL)
        unsafe { ee_render::dx7::draw_ffi::ee_dx7r_draw_bitmap(self.dx7, self.screen, cppobj::counted(bitmap)) }
    }
    /// `&GetViewport()`: the screen's viewport.
    pub(crate) fn viewport(self) -> *mut GeViewport {
        &mut self.screen_state_mut().viewport
    }
}

// ---- the viewports (GEViewport's inline members over its Rust record)

/// `&gViewport`: the game's viewport (its storage is Rust's: global_objects.rs).
pub(crate) fn game_viewport() -> *mut GeViewport {
    super::global_objects::gViewport.as_mut_ptr().cast()
}

/// `&gU4E8F08`: the frame's copy of the game's viewport (the units', the picker's and the command units').
pub(crate) fn frame_viewport() -> *mut GeViewport {
    static FRAME_VIEWPORT: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let addr = *FRAME_VIEWPORT.get_or_init(|| {
        let ptr = Box::into_raw(Box::new(std::mem::MaybeUninit::<GeViewport>::uninit())).cast::<GeViewport>();
        ee_render::geval::viewport_ffi::ee_ge_viewport_default(super::records::at_head_mut(ptr as usize, 0));
        ptr as usize
    });
    std::ptr::with_exposed_provenance_mut(addr)
}

/// A `GERectangle` (bottom, left, right, top) as the rasterizer's clears take it: left, top, right, bottom.
pub(crate) fn clear_rect(r: &GeRectangle) -> [f32; 4] {
    [r.left, r.top, r.right, r.bottom]
}

/// `GERectangle(0, 0, inRight, inBottom)` as the rasterizer's clear takes it (left, top, right, bottom).
pub(crate) fn screen_clear_rect(right: f32, bottom: f32) -> [f32; 4] {
    clear_rect(&GeRectangle { bottom, left: 0.0, right, top: 0.0 })
}

fn viewport_ref<'a>(viewport: *const GeViewport) -> &'a GeViewport {
    super::records::at_head_mut(viewport as usize, 0)
}

/// `&gViewport` as a shared reference.
pub(crate) fn game_viewport_ref() -> &'static GeViewport {
    viewport_ref(game_viewport())
}

/// The frame's viewport (`gU4E8F08`) to read or change (the command units', the sky's; graphics and UI threads).
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn frame_viewport_mut<'a>() -> &'a mut GeViewport {
    super::records::at_head_mut(frame_viewport() as usize, 0)
}

/// `viewport.GetViewRectangle()`.
pub(crate) fn view_rectangle(viewport: *const GeViewport) -> GeRectangle {
    viewport_ref(viewport).view_rectangle
}

/// `viewport.GetRearClippingDistance()`.
pub(crate) fn rear_clipping(viewport: *const GeViewport) -> f32 {
    viewport_ref(viewport).rear_clipping_distance
}

// ---- a texture's stage (GETexture's inline setters over its Rust object; the stage argument is unused)

/// `texture->SetStage<Field>Mode(mode, -1)`.
pub(crate) fn tex_stage(texture: usize, field: TexStage, mode: i64) {
    // SAFETY: a live GETexture (its Rust object after the reference count)
    unsafe { ee_ge_tex_set_stage(cppobj::counted::<EeGeTexture>(texture), field, mode as u32) }
}

/// `texture->SetStageMipMapBias(bias, -1)`.
pub(crate) fn tex_mip_bias(texture: usize, bias: f32) {
    // SAFETY: a live GETexture
    unsafe { ee_ge_tex_set_stage_bias(cppobj::counted::<EeGeTexture>(texture), bias) }
}

/// `texture->Reference()`.
pub(crate) fn tex_reference(texture: usize) {
    super::reference_counted(texture);
}

// ---- the terrain mesh (GETerrainMesh's inline members over its Rust object)

/// A map's terrain mesh (`map->mTerrainMesh`'s Rust object).
pub(crate) fn mesh_of(map: usize) -> *const EeGeTerrainMesh {
    // SAFETY: a live map's record; its GETerrainMesh (no vtable) is the one pointer to its Rust object
    *super::records::at_head_mut::<*const EeGeTerrainMesh>(crate::rts::map::map(map).terrain_mesh_handle(), 0)
}

/// The world's terrain mesh (`gWorld.mMap->mTerrainMesh`).
pub(crate) fn world_mesh() -> *const EeGeTerrainMesh {
    mesh_of(super::map::world_map())
}

/// A map's terrain (`map->mTerrainMesh`'s height field: the map's own).
pub(crate) fn terrain_of(map: usize) -> &'static TerrainField {
    // SAFETY: a live map's record (the maps' transitional handles, as `map_ref`'s other readers)
    &crate::rts::map::map(map).terrain
}

/// A map's terrain, to edit.
pub(crate) fn terrain_of_mut<'a>(map: usize) -> &'a mut TerrainField {
    // SAFETY: as above; the edits run where the map's other edits run (the simulation, the editor)
    &mut crate::rts::map::map_mut(map).terrain
}

/// The world's map's terrain (`gWorld.mMap->mTerrainMesh`).
pub(crate) fn world_terrain() -> &'static TerrainField {
    terrain_of(super::map::world_map())
}

pub(crate) fn mesh_get(mesh: *const EeGeTerrainMesh, val: EeGeTmVal) -> usize {
    // SAFETY: a live map's mesh
    unsafe { ee_ge_tm_get(mesh, val) as usize }
}

/// `GetNumVisibleTileRows()`.
pub(crate) fn mesh_visible_rows(mesh: *const EeGeTerrainMesh) -> usize {
    mesh_get(mesh, EeGeTmVal::VisibleTileRows)
}

/// `GetVisibleTileRow(row)`: its y, first and last x.
pub(crate) fn mesh_visible_row(mesh: *const EeGeTerrainMesh, row: usize) -> [i32; 3] {
    let mut out: [i32; 3] = [0; 3];
    let [y, first, last] = &mut out;
    // SAFETY: a live map's mesh; row is below the count
    unsafe { ee_ge_tm_visible_row_parts(mesh, row as u32, y, first, last) };
    out
}

/// `NumSpaceCliffTextures()`.
pub(crate) fn mesh_cliff_textures(mesh: *const EeGeTerrainMesh) -> usize {
    mesh_get(mesh, EeGeTmVal::SpaceCliffTextureCount)
}

/// The bytes of a C++ `UString` (none for NULL).
pub(crate) fn ustring_bytes(s: *const c_void) -> Vec<u8> {
    if s.is_null() {
        return Vec::new();
    }
    // SAFETY: a live UString record
    super::records::at_head_mut::<ee_base::ustring::EeUString>(s as usize, 0).as_bytes().to_vec()
}

/// `GEScreen`'s members (lle/GEScreen.h, no vtable): the texture manager, the rasterizer index, `mDX7`.
#[repr(C)]
struct GeScreenCxx {
    texture_manager: *mut c_void,
    rasterizer_index: u32,
    dx7: *mut ee_render::dx7::scrobj::EeDx7Screen,
}

/// A `GEScreen*`'s screen object (`mDX7`; NULL for NULL).
pub(crate) fn screen_dx7(screen: *mut c_void) -> *mut ee_render::dx7::scrobj::EeDx7Screen {
    if screen.is_null() {
        return std::ptr::null_mut();
    }
    // SAFETY: a live GEScreen
    super::records::at_head_mut::<GeScreenCxx>(screen as usize, 0).dx7
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states_are_the_headers() {
        // include/rust/render/gestate.h
        assert_eq!((Z_BUFFER_DISABLED, Z_BUFFER_TEST_ONLY), (0, 2));
        assert_eq!(COMPARE_LESS_EQUAL, 2);
        assert_eq!(CULL_NONE, 0);
        assert_eq!((BLEND_SRC_ALPHA, BLEND_INV_SRC_ALPHA), (4, 5));
    }

    #[test]
    fn a_clear_takes_the_rectangle_as_left_top_right_bottom() {
        // the rasterizer's Clear and ClearZBuffer (ee_render dx7 raster.rs) take [left, top, right, bottom]; a
        // GERectangle's members are bottom, left, right, top (the editor's view was never cleared in the order of
        // the members)
        let r = GeRectangle { bottom: 600.0, left: 10.0, right: 1024.0, top: 20.0 };
        assert_eq!(clear_rect(&r), [10.0, 20.0, 1024.0, 600.0]);
    }

    #[test]
    fn the_screen_clear_is_the_whole_screen() {
        // rts::ge_direct raster_clear_rect (the boxed WON lobby's letterbox): GERectangle(0, 0, inRight, inBottom),
        // not the zero-height [bottom, 0, right, 0] that the direct call took after ee_dx7r_clear's reorder went
        assert_eq!(screen_clear_rect(640.0, 480.0), [0.0, 0.0, 640.0, 480.0]);
    }
}
