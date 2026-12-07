//! The Graphics Thread's cases answered in Rust (LLE/UI round 12; were EEGraphics.cpp's EEGraphicsOp, EECore9OpA,
//! EERoUnitsOp, EEPickOps and EECore9OpB cases): the render passes', the picker's and the effects' questions about the
//! units, classes, players, groups, graphic objects and effects, the render flags, and their calls on the GE objects
//! (the window, the rasterizer's screens and surfaces, the texts, lines, models and materials), each the C++
//! statement it replaced: a record read, a world-layout read or the Rust export the C++ member forwarded to. None: the
//! C++ answers. The tests run no C++, so there every operation is left to the test's own panic (as
//! gameops_direct.rs).

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

#[cfg(not(test))]
pub(crate) use imp::*;
#[cfg(test)]
pub(crate) use stubs::*;

#[cfg(test)]
mod stubs {
    use super::super::{O, P};
    use ee_base::math::types::{Ge2DPoint, GeColor, GeRectangle, GeVector};
    use ee_render::ge::smallobj::EeGeMatField;
    use ee_render::gfx::scene::EeGfxSceneFade;

    pub(in super::super) fn int(_: O, _: P, _: &[i64; 8], _: &[f32; 8]) -> Option<i64> {
        None
    }
    pub(in super::super) fn float(_: O, _: P, _: &[i64; 8]) -> Option<f64> {
        None
    }
    pub(crate) fn light_set_attenuation(_: u8, _: f32) {}
    pub(crate) fn light_set_style(_: u32) {}
    pub(crate) fn light_set_color(_: [f32; 3]) {}
    pub(crate) fn light_set_intensity(_: f32) {}
    pub(crate) fn light_set_direction(_: [f32; 3]) {}
    pub(crate) fn scene_fade_mut<'a>() -> &'a mut EeGfxSceneFade {
        unreachable!("no scene in tests")
    }
    pub(crate) fn ambient_color_mut<'a>() -> &'a mut GeColor {
        unreachable!("no scene in tests")
    }
    pub(crate) fn fog_color_mut<'a>() -> &'a mut GeColor {
        unreachable!("no scene in tests")
    }
    pub(crate) fn sun_direction_mut<'a>() -> &'a mut GeVector {
        unreachable!("no scene in tests")
    }
    pub(crate) fn bar_present(_: usize) -> bool {
        false
    }
    pub(crate) fn bar_set_colors(_: usize, _: *const GeColor) {}
    pub(crate) fn ru_line_color(_: usize, _: Option<&GeColor>) {}
    pub(crate) fn ru_line_coords(_: usize, _: f32, _: f32) {}
    pub(crate) fn ru_line_set_xy(_: usize, _: bool, _: &Ge2DPoint) {}
    pub(crate) fn ge_line_set_xy(_: P, _: bool, _: f32, _: f32) {}
    pub(crate) fn mat_set(_: P, _: EeGeMatField, _: u32) {}
    pub(crate) fn window_size(_: bool) -> u32 {
        0
    }
    pub(crate) fn target_size(_: bool) -> u32 {
        0
    }
    pub(crate) fn surface_lock(_: P, _: bool) {}
    pub(crate) fn visible_rect(_: bool) -> (u32, u32) {
        (0, 0)
    }
    pub(crate) fn text_set_font(_: P, _: bool) {}
    pub(crate) fn form_draw_text(_: bool, _: P, _: [f32; 4]) {}
    pub(crate) fn show_all_backgrounds(_: bool) {}
    pub(crate) fn selection_rectangle(_: P) -> *const GeRectangle {
        core::ptr::null()
    }
    pub(crate) fn brush_rectangle() -> GeRectangle {
        GeRectangle { left: 0.0, top: 0.0, right: 0.0, bottom: 0.0 }
    }
    pub(crate) fn set_viewport_ortho_rect(_: &GeRectangle) {}
}

/// cbindgen:ignore
#[cfg(not(test))]
mod imp {
    use std::ffi::c_void;

    use super::super::global_objects as gobj;
    use super::super::globals;
    use super::super::records as rec;
    use super::super::{rast, O, P};
    use crate::rts::ge_direct as ge;
    use ee_base::math::types::{Ge2DPoint, Ge3DPoint, GeTransformation};
    use ee_base::math::types::{GeColor, GeRectangle, GeVector};
    use ee_render::dx7::draw_ffi::ee_dx7r_draw_lines;
    use ee_render::dx7::draw_ffi::{ee_dx7r_draw_model, ee_dx7r_draw_rhombus};
    use ee_render::dx7::rastobj::ee_dx7r_add_light;
    use ee_render::dx7::surfobj::{ee_dx7sf_lock, ee_dx7sf_unlock};
    use ee_render::ge::bmpobj::EeGeBmpOp;
    use ee_render::ge::cppobj::{self, plain};
    use ee_render::ge::game_hosts::ee_ge_game_prim_new;
    use ee_render::ge::game_hosts::ee_ge_game_text_new;
    use ee_render::ge::light::{
        ee_ge_light_set_color, ee_ge_light_set_direction, ee_ge_light_set_intensity, EeGeLight,
    };
    use ee_render::ge::manobj::{ee_ge_modman_create, ee_ge_modman_create_sub};
    use ee_render::ge::modobj::{
        ee_ge_mod_compute_bounding_volumes, ee_ge_mod_get, ee_ge_mod_prepare_transforms, ee_ge_mod_ptr,
        ee_ge_mod_set_transform, EeGeModPtr, EeGeModVal, EeGeModXf, EeGeModel,
    };
    use ee_render::ge::prim::{
        ee_ge_prim_destroy, ee_ge_prim_place, ee_ge_prim_set_texture, ee_ge_prim_vertices4, EeGePrim, EeGePrimKind,
    };
    use ee_render::ge::prim::{ee_ge_prim_set_opacities, ee_ge_prim_set_xy};
    use ee_render::ge::smallobj::{
        ee_ge_mat_set, ee_ge_mat_set_texture, ee_ge_text_color, ee_ge_text_extent_of, ee_ge_text_location,
        ee_ge_text_set_alignment, ee_ge_text_set_font, ee_ge_text_set_transparent, ee_ge_win_size, EeGeMat,
        EeGeMatField,
    };
    use ee_render::ge::smallobj::{ee_ge_text_destroy, EeGeText};
    use ee_render::ge::texobj::{ee_ge_texman_load, EeGeTextureDescription};
    use ee_render::ge::tmobj::{ee_ge_tm_get, ee_ge_tm_get_pair, EeGeTmVal};
    use ee_render::geval::vertarr::{ee_ge_pa_set_index, ee_ge_va_set, EeGePolygonArray, EeGeVaField, EeGeVertexArray};
    use ee_render::geval::viewport_ffi::ee_ge_viewport_set_orthographic_rectangle;
    use ee_render::gfx::effect_reads::Gobj;
    use ee_render::gfx::mesh::{
        EeGfxMeshTriangle, EeGfxMeshVertex, EE_GFX_MESH_COLOR, EE_GFX_MESH_COORD, EE_GFX_MESH_NORMAL,
        EE_GFX_MESH_OPACITY, EE_GFX_MESH_POINT,
    };
    use ee_render::gfx::scene::EeGfxSceneFade;
    use ee_render::gfx::tags::EeGfxTagList;
    use ee_sim::combat::captured::effect_weapon_point;
    use ee_sim::combat::geometry::{
        EeCombatWeaponIn, EE_COMBAT_WEAPON_KIND_DEFAULT, EE_COMBAT_WEAPON_KIND_POINT, EE_COMBAT_WEAPON_KIND_TURRET,
    };

    /// A preference global's value (`gOrthographicView`, ...: references into `gGamePreferences`).
    fn pref<T: Copy>(r: &gobj::EeRef) -> T {
        *rec::at_head_mut::<T>(r.0 as P, 0)
    }

    /// `gRasterizer`.
    fn rasterizer() -> usize {
        globals::get!(gRasterizer) as usize
    }

    /// The scene's one light (was EERenderObject.cpp's gU4E9198, GELight's record, made by `ee_ge_light_init`) and
    /// its index in the rasterizer (gU4E9190); the DX7 rasterizer keeps the light's address.
    struct SceneLight(std::cell::UnsafeCell<Option<EeGeLight>>, std::cell::UnsafeCell<u32>);
    // SAFETY: the graphics thread alone reads and writes it (the render passes' ops)
    unsafe impl Sync for SceneLight {}
    static LIGHT: SceneLight = SceneLight(std::cell::UnsafeCell::new(None), std::cell::UnsafeCell::new(0));

    fn light_mut<'a>() -> &'a mut EeGeLight {
        // SAFETY: the graphics thread's light, made on first use
        unsafe { (*LIGHT.0.get()).get_or_insert_with(EeGeLight::new) }
    }

    fn light() -> *mut EeGeLight {
        light_mut() as *mut EeGeLight
    }

    pub(crate) fn light_set_attenuation(which: u8, v: f32) {
        let l = light_mut();
        match which {
            0 => l.attenuation0 = v,
            1 => l.attenuation1 = v,
            _ => l.attenuation2 = v,
        }
    }

    pub(crate) fn light_set_style(style: u32) {
        light_mut().style = style;
    }

    pub(crate) fn light_set_color(c: [f32; 3]) {
        ee_ge_light_set_color(light_mut(), c);
    }

    pub(crate) fn light_set_intensity(v: f32) {
        ee_ge_light_set_intensity(light_mut(), v);
    }

    pub(crate) fn light_set_direction(d: [f32; 3]) {
        ee_ge_light_set_direction(light_mut(), d);
    }

    /// The render passes' storage (were EERenderObject.cpp's and EEROUnits.cpp's globals; the graphics thread's
    /// alone): the light fade and letterbox (sSceneFade), the ambient (gU4E9338) and fog (gU4E9220) colours, the sun
    /// direction (gU4E9210), the health bars' two rhombi (sBars) and the line batch (sLines, new GELine[n]: a GELine
    /// is its Rust line alone, so the batch is the lines' array the rasterizer draws).
    struct Scene {
        fade: EeGfxSceneFade,
        ambient: GeColor,
        fog: GeColor,
        sun: GeVector,
        bars: [*mut EeGePrim; 2],
        lines: Vec<*mut EeGePrim>,
    }
    struct SceneCell(std::cell::UnsafeCell<Scene>);
    // SAFETY: the graphics thread alone reads and writes it (the render passes' ops)
    unsafe impl Sync for SceneCell {}
    const WHITE: GeColor = GeColor { red: 1.0, green: 1.0, blue: 1.0 };
    static SCENE: SceneCell = SceneCell(std::cell::UnsafeCell::new(Scene {
        fade: EeGfxSceneFade {
            light_fade: 1.0,
            light_fade_start: 1.0,
            fade_down: 0,
            fade_rate: 0.0,
            fade_time: 0.0,
            letterbox_direction: 1,
            letterbox_start: 1.0,
            letterbox_rate: 0.0,
            letterbox_time: 0.0,
            bars_cleared: false,
        },
        ambient: WHITE,
        fog: WHITE,
        sun: GeVector { x: 0.0, y: 0.0, z: 0.0 },
        bars: [std::ptr::null_mut(); 2],
        lines: Vec::new(),
    }));

    fn scene<'a>() -> &'a mut Scene {
        // SAFETY: the graphics thread's storage (see SceneCell)
        unsafe { &mut *SCENE.0.get() }
    }

    pub(crate) fn scene_fade_mut<'a>() -> &'a mut EeGfxSceneFade {
        &mut scene().fade
    }

    pub(crate) fn ambient_color_mut<'a>() -> &'a mut GeColor {
        &mut scene().ambient
    }

    pub(crate) fn fog_color_mut<'a>() -> &'a mut GeColor {
        &mut scene().fog
    }

    pub(crate) fn sun_direction_mut<'a>() -> &'a mut GeVector {
        &mut scene().sun
    }

    pub(crate) fn bar_present(which: usize) -> bool {
        !scene().bars[which].is_null()
    }

    pub(crate) fn bar_set_colors(which: usize, c: *const GeColor) {
        let base = c as usize;
        let stride = core::mem::size_of::<GeColor>();
        prim_set(
            scene().bars[which],
            EeGeBmpOp::VertexSetColor,
            [0, 1, 2, 3].map(|k| core::ptr::with_exposed_provenance(base + k * stride)),
        );
    }

    pub(crate) fn ru_line_color(i: usize, color: Option<&GeColor>) {
        const GREEN: GeColor = GeColor { red: 0.0, green: 1.0, blue: 0.0 };
        let c: *const GeColor = color.map_or(&GREEN, core::ptr::from_ref);
        prim_set(line(i as i64), EeGeBmpOp::VertexSetColor, [c.cast(), c.cast(), std::ptr::null(), std::ptr::null()]);
    }

    pub(crate) fn ru_line_coords(i: usize, u0: f32, u1: f32) {
        let uv = [[u0, 0.0], [u1, 0.0]];
        prim_set(
            line(i as i64),
            EeGeBmpOp::VertexSetUv,
            [uv[0].as_ptr().cast(), uv[1].as_ptr().cast(), std::ptr::null(), std::ptr::null()],
        );
    }

    fn prim_set_xy(prim: *mut EeGePrim, end: bool, pt: &Ge2DPoint) {
        // SAFETY: live line primitive
        unsafe { ee_ge_prim_set_xy(prim, end as u32, pt) };
    }

    pub(crate) fn ru_line_set_xy(i: usize, end: bool, pt: &Ge2DPoint) {
        prim_set_xy(line(i as i64), end, pt);
    }

    pub(crate) fn ge_line_set_xy(p: P, end: bool, x: f32, y: f32) {
        prim_set_xy(obj(p), end, &Ge2DPoint { x, y });
    }

    pub(crate) fn mat_set(p: P, field: EeGeMatField, value: u32) {
        // SAFETY: live model's first material
        unsafe { ee_ge_mat_set(material0(p), field, 0, value) };
    }

    pub(crate) fn window_size(height: bool) -> u32 {
        // SAFETY: live `gGameWindow`
        unsafe { ee_ge_win_size(plain(game_window()), height) }
    }

    pub(crate) fn target_size(height: bool) -> u32 {
        // SAFETY: live render target surface
        unsafe { cppobj::surface_logical_size(render_target(screen_index()), height) }
    }

    pub(crate) fn surface_lock(p: P, lock: bool) {
        // SAFETY: live DX7 surface handle
        unsafe {
            if lock {
                ee_dx7sf_lock(ge::sf(p));
            } else {
                ee_dx7sf_unlock(ge::sf(p));
            }
        }
    }

    pub(crate) fn visible_rect(dims: bool) -> (u32, u32) {
        let (x, y) = if dims {
            (EeGeTmVal::VisibleTileWidth, EeGeTmVal::VisibleTileHeight)
        } else {
            (EeGeTmVal::BottomLeftX, EeGeTmVal::BottomLeftY)
        };
        let (mut a, mut b) = (0u32, 0u32);
        // SAFETY: live world terrain mesh
        unsafe { ee_ge_tm_get_pair(rast::world_mesh(), x, y, &mut a, &mut b) };
        (a, b)
    }

    pub(crate) fn text_set_font(p: P, font16: bool) {
        // SAFETY: live text handle
        unsafe { ee_ge_text_set_font(obj(p), font(font16)) };
    }

    pub(crate) fn form_draw_text(editor: bool, text: P, mut rect: [f32; 4]) {
        let form = if editor {
            crate::screens::ui_objects::editor_form()
        } else {
            crate::screens::ui_objects::main_game_form()
        };
        ee_ui::direct::form_call_f(form, ee_ui::formobj::EeUiFormCall::DrawClippedText, text as isize, 0, &mut rect);
    }

    pub(crate) fn show_all_backgrounds(show: bool) {
        use crate::screens::main_form as mf;
        let which = if show { mf::EE_SCREENS_MF_DO_SHOW_BACKGROUNDS } else { mf::EE_SCREENS_MF_DO_HIDE_BACKGROUNDS };
        crate::screens::main_form_ffi::member_of(crate::screens::ui_objects::main_game_form(), which, 0);
    }

    pub(crate) fn selection_rectangle(p: P) -> *const GeRectangle {
        let fields = rec::at_head_mut::<crate::screens::select_units::EeScreensSelectUnitsFields>(
            crate::screens::ui_objects::select_units_fields(p) as P,
            0,
        );
        core::ptr::addr_of!(fields.mRA0).cast()
    }

    pub(crate) fn brush_rectangle() -> GeRectangle {
        let g = rec::at_head_mut::<crate::screens::editor_seplx::EeScreensSeBrushGroup>(
            crate::screens::ui_objects::editor_brush_group() as P,
            0,
        );
        GeRectangle { bottom: g.bottom, left: g.left, right: g.right, top: g.top }
    }

    pub(crate) fn set_viewport_ortho_rect(rect: &GeRectangle) {
        let vp = rec::at_head_mut::<ee_render::ge::viewport::GeViewport>(rast::game_viewport() as P, 0);
        ee_ge_viewport_set_orthographic_rectangle(vp, rect);
    }

    /// `GELine::SetColor`/`SetTextureCoordinates` (both ends) and `GERhombus::SetColorPerVertex`.
    fn prim_set(prim: *mut EeGePrim, op: EeGeBmpOp, v: [*const c_void; 4]) {
        // SAFETY: a live line or rhombus; the values the caller holds
        unsafe { ee_ge_prim_vertices4(prim, op, v[0], v[1], v[2], v[3]) }
    }

    /// The line batch's line `i`.
    fn line(i: i64) -> *mut EeGePrim {
        scene().lines[i as usize]
    }

    /// A complex unit's physical model's scale and frame (from the `Units` arena).
    fn physical_frame(cx: P) -> u32 {
        rec::with_unit(cx, |u| u.physical_model.frame)
    }

    fn physical_scale(cx: P) -> f32 {
        rec::with_unit(cx, |u| u.physical_model.scale)
    }

    /// A `GEVertexArray*`'s or `GEPolygonArray*`'s Rust array (cppobj CppArray; the game's arrays are the classes
    /// themselves, never the store gate's subclass).
    fn array<T>(a: usize) -> *mut T {
        rec::at_head_mut::<cppobj::CppArray>(a, 0).rust.cast()
    }

    /// `model->GetVertexArray(0)` / `GetPolygonArray(0)`'s Rust arrays.
    fn model_arrays(m: P) -> (*mut EeGeVertexArray, *mut EeGePolygonArray) {
        let va_ptr = *rec::at_head_mut::<usize>(super::super::mod_ptr(m, EeGeModPtr::VertexArrays) as usize, 0);
        let pa_ptr = *rec::at_head_mut::<usize>(super::super::mod_ptr(m, EeGeModPtr::PolygonArrays) as usize, 0);
        (array(va_ptr), array(pa_ptr))
    }

    /// The effects' meshes built in Rust (gfx mesh.rs: the farm's, the volcano's) stored into the model's first vertex
    /// and polygon arrays (was EEEffectHost.cpp's EEStoreMesh): only the values each record says its builder set.
    fn store_mesh(m: P, vertices: &[EeGfxMeshVertex], triangles: &[EeGfxMeshTriangle]) {
        let (va, pa) = model_arrays(m);
        let (va, pa) =
            (rec::at_head_mut::<EeGeVertexArray>(va as usize, 0), rec::at_head_mut::<EeGePolygonArray>(pa as usize, 0));
        for (i, v) in vertices.iter().enumerate() {
            let i = i as u32;
            if v.set & EE_GFX_MESH_POINT != 0 {
                ee_ge_va_set(va, EeGeVaField::Point, i, &[v.point.x, v.point.y, v.point.z]);
            }
            if v.set & EE_GFX_MESH_NORMAL != 0 {
                ee_ge_va_set(va, EeGeVaField::Normal, i, &[v.normal.x, v.normal.y, v.normal.z]);
            }
            if v.set & EE_GFX_MESH_COORD != 0 {
                ee_ge_va_set(va, EeGeVaField::Uv, i, &[v.coord.u, v.coord.v]);
            }
            if v.set & EE_GFX_MESH_COLOR != 0 {
                ee_ge_va_set(va, EeGeVaField::Color, i, &[v.color.red, v.color.green, v.color.blue]);
            }
            if v.set & EE_GFX_MESH_OPACITY != 0 {
                ee_ge_va_set(va, EeGeVaField::Opacity, i, &[v.opacity]);
            }
        }
        for (i, t) in triangles.iter().enumerate() {
            if t.set != 0 {
                for (corner, &index) in t.v.iter().enumerate() {
                    ee_ge_pa_set_index(pa, i as u32, corner as u32, index);
                }
            }
        }
    }

    /// `gFontTahoma10` (`tahoma`) or the labels' default font `gU531994`.
    fn text_font(tahoma: bool) -> *mut c_void {
        if tahoma {
            globals::get!(gFontTahoma10)
        } else {
            globals::get!(gU531994)
        }
    }

    /// `gTextureManager`.
    fn texture_manager() -> usize {
        globals::get!(gTextureManager) as usize
    }

    /// `gModelManager`.
    fn model_manager() -> usize {
        globals::get!(gModelManager) as usize
    }

    /// `gOrthographicView`.
    fn orthographic() -> bool {
        pref::<bool>(&gobj::gOrthographicView)
    }

    /// `gGameWindow`.
    fn game_window() -> usize {
        globals::get!(gGameWindow) as usize
    }

    /// `gFontTahoma16` (`big`) or `gFontTahoma12`.
    fn font(big: bool) -> *mut c_void {
        if big {
            globals::get!(gFontTahoma16)
        } else {
            globals::get!(gFontTahoma12)
        }
    }

    /// `gScreenIndex`.
    fn screen_index() -> u32 {
        pref::<u32>(&gobj::gScreenIndex)
    }

    /// `gRasterizer->GetRenderTarget(screen)`.
    fn render_target(screen: u32) -> usize {
        ge::rs(rasterizer(), screen).render_target as usize
    }

    /// A `GEModel*`'s Rust model.
    fn model(m: P) -> *mut EeGeModel {
        super::super::cppobj_counted(m)
    }

    /// `model->GetMaterial(0)`'s Rust material.
    fn material0(m: P) -> *mut EeGeMat {
        let first = *rec::at_head_mut::<usize>(super::super::mod_ptr(m, EeGeModPtr::Materials) as usize, 0);
        super::super::cppobj_counted(first)
    }

    /// A `GEText*`'s or a `GELine*`'s Rust object (their only member).
    fn obj<T>(o: P) -> *mut T {
        super::super::cppobj_plain(o)
    }

    pub(in super::super) fn int(op: O, p: P, a: &[i64; 8], f: &[f32; 8]) -> Option<i64> {
        // SAFETY: each arm mirrors the live graphics/render object call for `op`
        Some(unsafe {
            match op {
                // ---- the graphic objects and effects (the registered object layout)
                O::RoGobjFrameCount => {
                    ee_ge_mod_get(model(Gobj(p).model(a[0] as usize)), EeGeModVal::FrameCount) as u32 as i64
                }
                // ---- the window, the rasterizer's screens and surfaces
                O::RtCreateSurface => ge::raster_create_surface(
                    rasterizer(),
                    a[2] as u32,
                    core::ptr::with_exposed_provenance::<c_void>(a[0] as usize),
                    a[1] as usize as *mut *mut c_void,
                ) as i64,
                O::FxCreateSurface => ge::raster_create_surface(
                    rasterizer(),
                    screen_index(),
                    core::ptr::with_exposed_provenance::<c_void>(a[0] as usize),
                    a[1] as usize as *mut *mut c_void,
                ) as i64,
                // ---- the texts and lines (their Rust objects)
                O::RoTextSetTransparent => {
                    ee_ge_text_set_transparent(obj(p), true);
                    0
                }
                O::RoTextSetColor => {
                    *(ee_ge_text_color(obj(p), true) as *mut [f32; 3]) = [f[0], f[1], f[2]];
                    0
                }
                O::RoTextSetCentred => {
                    ee_ge_text_set_alignment(obj(p), 1); // kTextAlignCenter
                    0
                }
                O::RoTextSetLocation => {
                    *ee_ge_text_location(obj(p)) = Ge2DPoint { x: f[0], y: f[1] };
                    0
                }
                O::RoTextSetText => {
                    ee_render::ge::smallobj::text_set_c_string(
                        obj(p),
                        core::ptr::with_exposed_provenance::<std::ffi::c_char>(a[0] as usize),
                    );
                    0
                }
                O::FwAreaEffect => {
                    let manager = gobj::gAEManager.as_mut_ptr().cast::<c_void>();
                    let list = std::ptr::addr_of_mut!(rec::cx(p).mAreaEffects) as *mut c_void;
                    let player = a[1] as u32 as u32;
                    let found = crate::screens::civ_whole_ffi::ee_screens_aem_find(
                        manager,
                        a[0] as i32 as i32,
                        f[0],
                        f[1],
                        player,
                        false,
                        list,
                    );
                    (!found.is_null()) as i64
                }
                // `gWorld.GetEffectManager()->CreatePlacedEffect(point, effect, NULL)` (the manager is its Rust object)
                O::FxWorldPlacedEffect => {
                    let manager = rec::g_fields().mEffectManager as *const *mut c_void;
                    let point = core::ptr::with_exposed_provenance::<ee_base::math::types::Ge3DPoint>(a[0] as usize);
                    super::super::fx_world::ee_gamecpp_fw_placed(
                        (*manager).cast(),
                        point,
                        core::ptr::with_exposed_provenance_mut::<c_void>(a[1] as usize),
                        std::ptr::null_mut(),
                    ) as i64
                }
                // the volcano's image: gTextureManager's path's FindFile, the surface's PNG load
                O::FxFindTexture => ge::find_in_manager(
                    texture_manager(),
                    core::ptr::with_exposed_provenance::<std::ffi::c_char>(a[0] as usize),
                    core::ptr::with_exposed_provenance_mut::<usize>(a[1] as usize),
                ) as i64,
                O::FxSurfaceLoadPng => ee_render::openformats::surface_file::surf_load(
                    core::ptr::with_exposed_provenance_mut(p),
                    core::ptr::with_exposed_provenance_mut::<c_void>(a[0] as usize),
                    4,
                ) as i64,
                O::RoGeLineOpacity => {
                    ee_ge_prim_set_opacities(obj(p), 2, f[0], f[1], 0.0, 0.0);
                    0
                }
                O::RoGeLineDraw => ee_dx7r_draw_lines(
                    ge::dx7r(rasterizer()),
                    screen_index(),
                    core::ptr::with_exposed_provenance_mut(p),
                    1,
                ) as i64,
                // ---- the models and their first material
                O::OvModelName => cppobj::str_text(ee_ge_mod_ptr(model(p), EeGeModPtr::Name) as usize) as i64,
                O::FxModelComputeNormals => {
                    ee_render::ge::modobj::EeGeModel::compute_normals(model(p));
                    0
                }
                O::FxModelComputeBounds => {
                    ee_ge_mod_compute_bounding_volumes(model(p));
                    0
                }
                O::FxModelPrepare => {
                    ee_ge_mod_prepare_transforms(model(p));
                    0
                }
                O::FxModelSetPostTransform => {
                    ee_ge_mod_set_transform(
                        model(p),
                        EeGeModXf::Post,
                        0,
                        core::ptr::with_exposed_provenance::<GeTransformation>(a[0] as usize),
                    );
                    0
                }
                O::FxModelCenter => {
                    *(core::ptr::with_exposed_provenance_mut::<Ge3DPoint>(a[0] as usize)) =
                        *(ee_ge_mod_ptr(model(p), EeGeModPtr::Center) as *const Ge3DPoint);
                    0
                }
                O::FxModelSetTexture => {
                    ee_ge_mat_set_texture(material0(p), Gobj(a[0] as usize).texture(0) as *mut c_void, screen_index());
                    0
                }
                // ---- the scene's light
                O::RoRastAddLight => {
                    ee_dx7r_add_light(ge::dx7r(rasterizer()), light().cast(), screen_index(), LIGHT.1.get());
                    0
                }
                O::RoRastUpdateLight => {
                    ee_render::dx7::rastobj::EeDx7Rasterizer::update_light(
                        ge::dx7r(rasterizer()),
                        *LIGHT.1.get() as u32,
                        light().cast(),
                        screen_index(),
                    );
                    0
                }
                // ---- the render passes' storage
                O::RuBarNew => {
                    scene().bars[a[0] as usize] = ee_ge_game_prim_new(std::ptr::null_mut(), EeGePrimKind::Rhombus);
                    0
                }
                O::RuBarDelete => {
                    ee_ge_prim_destroy(std::mem::replace(&mut scene().bars[a[0] as usize], std::ptr::null_mut()));
                    0
                }
                O::RuBarSetRect => {
                    ee_ge_prim_place(
                        scene().bars[a[0] as usize],
                        core::ptr::with_exposed_provenance::<GeRectangle>(a[1] as usize),
                        0.0,
                    );
                    0
                }
                O::RrBarDraw => {
                    let bar = std::ptr::addr_of_mut!(scene().bars[a[0] as usize]);
                    ee_dx7r_draw_rhombus(ge::dx7r(rasterizer()), screen_index(), bar.cast()) as i64
                }
                O::RuLinesNew => {
                    scene().lines =
                        (0..a[0]).map(|_| ee_ge_game_prim_new(std::ptr::null_mut(), EeGePrimKind::Line)).collect();
                    0
                }
                O::RuLinesDelete => {
                    for l in std::mem::take(&mut scene().lines) {
                        ee_ge_prim_destroy(l);
                    }
                    0
                }
                O::RuLineInitTexture => {
                    ee_ge_prim_set_texture(
                        line(a[0]),
                        core::ptr::with_exposed_provenance_mut::<c_void>(a[1] as usize),
                        screen_index(),
                    );
                    0
                }
                O::RuLinesDraw => ee_dx7r_draw_lines(
                    ge::dx7r(rasterizer()),
                    screen_index(),
                    scene().lines.as_mut_ptr().cast(),
                    a[0] as u32,
                ) as i64,
                // ---- the models and textures the raster table makes and draws
                O::RoLoadTexture => ee_ge_texman_load(
                    plain(texture_manager()),
                    core::ptr::with_exposed_provenance::<std::ffi::c_char>(a[0] as usize),
                    core::ptr::with_exposed_provenance::<EeGeTextureDescription>(a[1] as usize),
                ) as i64,
                O::RrCreateModel => ee_ge_modman_create(
                    plain(model_manager()),
                    a[0] as u32 as u32,
                    a[1] as u32 as u32,
                    1,
                    0,
                    1,
                    a[2] as u32 as u32,
                    core::ptr::with_exposed_provenance::<std::ffi::c_char>(a[3] as usize),
                    a[4] as u32 as u32,
                ) as i64,
                O::FxCreateVolcanoModel => ee_ge_modman_create(
                    plain(model_manager()),
                    a[0] as u32,
                    a[1] as u32,
                    1,
                    0,
                    1,
                    0,
                    c"volcano model".as_ptr(),
                    1,
                ) as i64,
                O::RrCreateSubModel => ee_ge_modman_create_sub(
                    plain(model_manager()),
                    a[0] as u32 as u32,
                    a[1] as u32 as u32,
                    1,
                    0,
                    1,
                    0,
                    0,
                    0,
                    core::ptr::with_exposed_provenance_mut::<c_void>(a[2] as usize),
                ) as i64,
                O::RrModelDraw => ee_dx7r_draw_model(
                    ge::dx7r(rasterizer()),
                    screen_index(),
                    core::ptr::with_exposed_provenance_mut(p),
                    f[0],
                    orthographic(),
                ) as i32 as i64,
                O::RrDrawSky => {
                    ee_dx7r_draw_model(
                        ge::dx7r(rasterizer()),
                        screen_index(),
                        core::ptr::with_exposed_provenance_mut(p),
                        1.0,
                        a[0] != 0,
                    );
                    0
                }
                // ---- the complex units' members and bodies
                O::FxStoreMesh => {
                    let v = std::slice::from_raw_parts(
                        core::ptr::with_exposed_provenance::<EeGfxMeshVertex>(a[0] as usize),
                        a[1] as usize,
                    );
                    let t = std::slice::from_raw_parts(
                        core::ptr::with_exposed_provenance::<EeGfxMeshTriangle>(a[2] as usize),
                        a[3] as usize,
                    );
                    store_mesh(p, v, t);
                    0
                }
                // ---- the game's viewport (its storage is Rust's) and the world's terrain mesh (its Rust object)
                O::FwGlowRows => ee_ge_tm_get(rast::world_mesh(), EeGeTmVal::VisibleTileRows) as u32 as i64,
                // ---- the passes' texts and lines, Rust-made (a GEText or GELine is its Rust object alone; only these
                // ops make and free them)
                O::RoTextNew | O::RuTextNew => {
                    let font = if op == O::RoTextNew { text_font(true) } else { text_font(false) };
                    Box::into_raw(Box::new(ee_ge_game_text_new(std::ptr::null_mut(), font))) as i64
                }
                O::RoTextDelete => {
                    let text = Box::from_raw(p as *mut *mut EeGeText);
                    ee_ge_text_destroy(*text);
                    0
                }
                O::RoGeLineNew => {
                    Box::into_raw(Box::new(ee_ge_game_prim_new(std::ptr::null_mut(), EeGePrimKind::Line))) as i64
                }
                O::RoGeLineDelete => {
                    let line = Box::from_raw(p as *mut *mut EeGePrim);
                    ee_ge_prim_destroy(*line);
                    0
                }
                O::FxWeaponPoint => {
                    let site = a[0] as i32;
                    let ee_model = a[1] as P;
                    let list = a[2] as P;
                    let has_list = a[3] != 0;
                    let out_start = core::ptr::with_exposed_provenance_mut::<Ge3DPoint>(a[4] as usize);
                    let loc = &(*(p as *const ee_sim::world::unit::Unit)).physical_model.location;
                    let mut input =
                        EeCombatWeaponIn { list_present: 1, scale: physical_scale(p), ..Default::default() };
                    for r in 0..4 {
                        for c in 0..4 {
                            input.location[r * 4 + c] = loc.m[r][c];
                        }
                    }
                    let mut chain: Vec<[f32; 16]> = Vec::new();
                    let gobj = ee_model as *const crate::preload_media::EeGameGraphicObject;
                    if !has_list {
                        input.kind = EE_COMBAT_WEAPON_KIND_DEFAULT;
                        let def = (*gobj).mDefaultPoint;
                        input.top = [def.x, def.y, def.z];
                    } else {
                        let tag_idx = rec::cx(p).mWeaponTagPoint as usize;
                        let point = (*(list as *const EeGfxTagList)).point(tag_idx);
                        if (*gobj).mTurretParts.first != (*gobj).mTurretParts.last {
                            input.kind = EE_COMBAT_WEAPON_KIND_TURRET;
                            let mut part: u32 = 0;
                            if crate::preload_media::ee_preload_find_turret_part(
                                ee_model as u64,
                                point.mModel as usize as u64,
                                &mut part,
                            ) == 0
                            {
                                input.turret = 1;
                                input.yaw = rec::cx(p).mTurretAngles[part as usize];
                            }
                        } else {
                            input.kind = EE_COMBAT_WEAPON_KIND_POINT;
                        }
                        let frame = physical_frame(p) as usize;
                        let pt_model = point.mModel as P;
                        let frames =
                            ee_ge_mod_ptr(model(pt_model), EeGeModPtr::FrameTagPoints) as *const *const Ge3DPoint;
                        let local = *(*frames.add(frame)).add(point.mIndex as usize);
                        input.point = [local.x, local.y, local.z];
                        let mut link = pt_model;
                        while link != 0 {
                            let step = *(ee_ge_mod_ptr(model(link), EeGeModPtr::InternalTransforms)
                                as *const GeTransformation)
                                .add(frame);
                            let mut mat = [0.0f32; 16];
                            for r in 0..4 {
                                for c in 0..4 {
                                    mat[r * 4 + c] = step.m[r][c];
                                }
                            }
                            chain.push(mat);
                            link = ee_ge_mod_get(model(link), EeGeModVal::Parent) as P;
                        }
                        input.chain = chain.len() as i32;
                    }
                    let mut start = [0.0f32; 3];
                    effect_weapon_point(site, &input, &chain, &mut start);
                    *out_start = Ge3DPoint { x: start[0], y: start[1], z: start[2] };
                    0
                }
                _ => return None,
            }
        })
    }

    pub(in super::super) fn float(op: O, p: P, _a: &[i64; 8]) -> Option<f64> {
        // SAFETY: each arm mirrors the live graphics/render object read for `op`
        Some(unsafe {
            match op {
                O::RuTextHeight => {
                    let e = &*ee_ge_text_extent_of(obj(p));
                    (e.bottom - e.top) as f64
                }
                O::DkModelHeight => {
                    let model = (*(p as *const ee_sim::world::unit::Unit)).physical_model.model as usize;
                    let m = ee_render::ge::cppobj::counted::<ee_render::ge::modobj::EeGeModel>(model);
                    let boxes =
                        ee_render::ge::modobj::ee_ge_mod_ptr(m, ee_render::ge::modobj::EeGeModPtr::BoundingBoxes)
                            as *const ee_base::math::types::GeBoundingBox;
                    (*boxes).height as f64
                }
                _ => return None,
            }
        })
    }
}
