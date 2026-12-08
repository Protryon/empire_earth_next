//! The Graphics Thread's direct Rust helpers (were EEGraphics.cpp's EEGraphicsOp, EECore9OpA,
//! EERoUnitsOp, EEPickOps and EECore9OpB cases): the render passes', the picker's and the effects'
//! calls on the GE objects (the window, the rasterizer's screens and surfaces, the texts, lines,
//! models and materials). Under `#[cfg(test)]`, stubbed out since unit tests run without a live
//! renderer.

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

#[cfg(not(test))]
pub(crate) use imp::*;
#[cfg(test)]
pub(crate) use stubs::*;

#[cfg(test)]
mod stubs {
    use core::ffi::{c_char, c_void};

    use super::super::P;
    use ee_base::math::types::{Ge2DPoint, Ge3DPoint, GeColor, GeRectangle, GeTransformation, GeVector};
    use ee_render::ge::smallobj::EeGeMatField;
    use ee_render::gfx::mesh::{EeGfxMeshTriangle, EeGfxMeshVertex};
    use ee_render::gfx::scene::EeGfxSceneFade;

    pub(crate) fn light_set_attenuation(_: u8, _: f32) {}
    pub(crate) fn light_set_style(_: u32) {}
    pub(crate) fn light_set_color(_: [f32; 3]) {}
    pub(crate) fn light_set_intensity(_: f32) {}
    pub(crate) fn light_set_direction(_: [f32; 3]) {}
    pub(crate) fn rast_light(_: bool) {}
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
    pub(crate) fn bar_new(_: usize) {}
    pub(crate) fn bar_delete(_: usize) {}
    pub(crate) fn bar_set_rect(_: usize, _: &GeRectangle) {}
    pub(crate) fn bar_set_colors(_: usize, _: *const GeColor) {}
    pub(crate) fn bar_draw(_: usize) -> i32 {
        0
    }
    pub(crate) fn lines_new(_: usize) {}
    pub(crate) fn lines_delete() {}
    pub(crate) fn line_init_texture(_: usize, _: *mut c_void) {}
    pub(crate) fn ru_line_color(_: usize, _: Option<&GeColor>) {}
    pub(crate) fn ru_line_coords(_: usize, _: f32, _: f32) {}
    pub(crate) fn ru_line_set_xy(_: usize, _: bool, _: &Ge2DPoint) {}
    pub(crate) fn lines_draw(_: u32) -> i32 {
        0
    }
    pub(crate) fn draw_screen_line(_: f32, _: f32, _: f32, _: f32, _: f32, _: f32) -> i32 {
        0
    }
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
    pub(crate) fn glow_rows() -> u32 {
        0
    }
    pub(crate) fn draw_text(_: f32, _: f32, _: *const u8, _: [f32; 3], _: u8, _: bool, _: impl FnOnce(P, f32)) {}
    pub(crate) fn form_draw_text(_: bool, _: P, _: [f32; 4]) {}
    pub(crate) fn show_all_backgrounds(_: bool) {}
    pub(crate) fn selection_rectangle(_: P) -> *const GeRectangle {
        core::ptr::null()
    }
    pub(crate) fn brush_rectangle() -> GeRectangle {
        GeRectangle { left: 0.0, top: 0.0, right: 0.0, bottom: 0.0 }
    }
    pub(crate) fn set_viewport_ortho_rect(_: &GeRectangle) {}
    pub(crate) fn create_surface(_: Option<u32>, _: *const c_void, _: *mut *mut c_void) -> i32 {
        0
    }
    pub(crate) fn find_texture(_: *const c_char, _: &mut usize) -> i32 {
        0
    }
    pub(crate) fn surface_load_png(_: P, _: P) -> i32 {
        0
    }
    pub(crate) fn store_mesh(_: P, _: &[EeGfxMeshVertex], _: &[EeGfxMeshTriangle]) {}
    pub(crate) fn area_effect(_: P, _: i32, _: u32, _: f32, _: f32) -> bool {
        false
    }
    pub(crate) fn world_placed_effect(_: &Ge3DPoint, _: P) -> i32 {
        0
    }
    pub(crate) fn gobj_frame_count(_: P, _: usize) -> u32 {
        0
    }
    pub(crate) fn load_texture(_: *const c_char, _: *const c_void) -> P {
        0
    }
    pub(crate) fn create_model(_: u32, _: u32, _: u32, _: *const c_char, _: u32, _: Option<P>) -> P {
        0
    }
    pub(crate) fn model_draw(_: P, _: f32, _: Option<bool>) -> i32 {
        0
    }
    pub(crate) fn volcano_model_prepare(_: P, _: &GeTransformation) -> Ge3DPoint {
        Ge3DPoint::default()
    }
    pub(crate) fn model_set_texture(_: P, _: P) {}
    pub(crate) fn weapon_point(_: P, _: i32, _: P, _: P, _: bool) -> Ge3DPoint {
        Ge3DPoint::default()
    }
    pub(crate) fn dx7_screen_info(
        _: *mut ee_render::dx7::scrobj::EeDx7Screen,
    ) -> (Vec<u8>, bool, Vec<(u32, super::super::utilities::EeGamecppVideoMode)>) {
        (Vec::new(), false, Vec::new())
    }
    pub(crate) fn fill_unit_opacity(
        _: u64,
        _: i32,
        _: bool,
        _: bool,
        _: *mut ee_render::geval::viewport::GeViewport,
        _: &ee_render::gfx::fill::EeGfxOpacityHost,
        _: *mut f32,
    ) -> bool {
        false
    }
    pub(crate) fn draw_unit_lists(
        _: *const ee_render::gfx::raster::EeGfxRaster,
        _: &ee_render::gfx::rfil::EeGfxRfilFrame,
        _: ee_render::gfx::ro_units::EeGfxUnitsScene<'_>,
        _: bool,
    ) {
    }
}

/// cbindgen:ignore
#[cfg(not(test))]
mod imp {
    use std::ffi::{c_char, c_void};

    use super::super::global_objects as gobj;
    use super::super::globals;
    use super::super::records as rec;
    use super::super::{rast, P};
    use crate::rts::ge_direct as ge;
    use ee_base::math::types::{Ge2DPoint, Ge3DPoint, GeTransformation};
    use ee_base::math::types::{GeColor, GeRectangle, GeVector};
    use ee_render::dx7::draw_ffi::{ee_dx7r_draw_lines, ee_dx7r_draw_model, ee_dx7r_draw_rhombus};
    use ee_render::dx7::rastobj::ee_dx7r_add_light;
    use ee_render::dx7::surfobj::{ee_dx7sf_lock, ee_dx7sf_unlock};
    use ee_render::ge::bmpobj::EeGeBmpOp;
    use ee_render::ge::cppobj::{self, plain};
    use ee_render::ge::game_hosts::{ee_ge_game_prim_new, ee_ge_game_text_new};
    use ee_render::ge::light::{
        ee_ge_light_set_color, ee_ge_light_set_direction, ee_ge_light_set_intensity, EeGeLight,
    };
    use ee_render::ge::manobj::{ee_ge_modman_create, ee_ge_modman_create_sub};
    use ee_render::ge::modobj::{
        ee_ge_mod_compute_bounding_volumes, ee_ge_mod_get, ee_ge_mod_prepare_transforms, ee_ge_mod_ptr,
        ee_ge_mod_set_transform, EeGeModPtr, EeGeModVal, EeGeModXf, EeGeModel,
    };
    use ee_render::ge::prim::{
        ee_ge_prim_destroy, ee_ge_prim_place, ee_ge_prim_set_opacities, ee_ge_prim_set_texture, ee_ge_prim_set_xy,
        ee_ge_prim_vertices4, EeGePrim, EeGePrimKind,
    };
    use ee_render::ge::smallobj::{
        ee_ge_mat_set, ee_ge_mat_set_texture, ee_ge_text_color, ee_ge_text_destroy, ee_ge_text_extent_of,
        ee_ge_text_location, ee_ge_text_set_alignment, ee_ge_text_set_font, ee_ge_text_set_transparent, ee_ge_win_size,
        EeGeMat, EeGeMatField,
    };
    use ee_render::ge::texobj::ee_ge_texman_load;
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

    fn pref<T: Copy>(r: &gobj::EeRef) -> T {
        *rec::at_head_mut::<T>(r.0 as P, 0)
    }

    fn rasterizer() -> usize {
        globals::get!(gRasterizer) as usize
    }

    /// The scene's one light and its index in the rasterizer; the DX7 rasterizer keeps the light's address.
    struct SceneLight(std::cell::UnsafeCell<Option<EeGeLight>>, std::cell::UnsafeCell<u32>);
    // SAFETY: the graphics thread alone reads and writes it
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

    struct Scene {
        fade: EeGfxSceneFade,
        ambient: GeColor,
        fog: GeColor,
        sun: GeVector,
        bars: [*mut EeGePrim; 2],
        lines: Vec<*mut EeGePrim>,
    }
    struct SceneCell(std::cell::UnsafeCell<Scene>);
    // SAFETY: the graphics thread alone reads and writes it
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

    fn line(i: usize) -> *mut EeGePrim {
        scene().lines[i]
    }

    fn physical_frame(cx: P) -> u32 {
        rec::with_unit(cx, |u| u.physical_model.frame)
    }

    fn physical_scale(cx: P) -> f32 {
        rec::with_unit(cx, |u| u.physical_model.scale)
    }

    fn array<T>(a: usize) -> *mut T {
        rec::at_head_mut::<cppobj::CppArray>(a, 0).rust.cast()
    }

    fn model_arrays(m: P) -> (*mut EeGeVertexArray, *mut EeGePolygonArray) {
        let va_ptr = *rec::at_head_mut::<usize>(super::super::mod_ptr(m, EeGeModPtr::VertexArrays) as usize, 0);
        let pa_ptr = *rec::at_head_mut::<usize>(super::super::mod_ptr(m, EeGeModPtr::PolygonArrays) as usize, 0);
        (array(va_ptr), array(pa_ptr))
    }

    pub(crate) fn store_mesh(m: P, vertices: &[EeGfxMeshVertex], triangles: &[EeGfxMeshTriangle]) {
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

    fn texture_manager() -> usize {
        globals::get!(gTextureManager) as usize
    }

    fn model_manager() -> usize {
        globals::get!(gModelManager) as usize
    }

    fn orthographic() -> bool {
        pref::<bool>(&gobj::gOrthographicView)
    }

    fn game_window() -> usize {
        globals::get!(gGameWindow) as usize
    }

    fn screen_index() -> u32 {
        pref::<u32>(&gobj::gScreenIndex)
    }

    fn render_target(screen: u32) -> usize {
        ge::rs(rasterizer(), screen).render_target as usize
    }

    fn model(m: P) -> *mut EeGeModel {
        super::super::cppobj_counted(m)
    }

    fn material0(m: P) -> *mut EeGeMat {
        let first = *rec::at_head_mut::<usize>(super::super::mod_ptr(m, EeGeModPtr::Materials) as usize, 0);
        super::super::cppobj_counted(first)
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

    pub(crate) fn create_surface(screen: Option<u32>, desc: *const c_void, out: *mut *mut c_void) -> i32 {
        ge::raster_create_surface(rasterizer(), screen.unwrap_or_else(screen_index), desc, out)
    }

    pub(crate) fn find_texture(name: *const c_char, out: &mut usize) -> i32 {
        ge::find_in_manager(texture_manager(), name, out)
    }

    pub(crate) fn area_effect(cx: P, kind: i32, player: u32, x: f32, y: f32) -> bool {
        let manager = gobj::gAEManager.as_mut_ptr().cast::<c_void>();
        let list = std::ptr::addr_of_mut!(rec::cx(cx).mAreaEffects) as *mut c_void;
        !crate::screens::civ_whole_ffi::ee_screens_aem_find(manager, kind, x, y, player, false, list).is_null()
    }

    pub(crate) fn world_placed_effect(point: &Ge3DPoint, effect: P) -> i32 {
        let manager = *rec::at_head_mut::<*mut c_void>(rec::g_fields().mEffectManager as P, 0);
        super::super::fx_world::ee_gamecpp_fw_placed(
            manager.cast(),
            point,
            core::ptr::with_exposed_provenance_mut(effect),
            std::ptr::null_mut(),
        )
    }

    /// Unified GE/DX7 call bridge for the graphics thread's live render objects.
    enum GfxCmd<'a> {
        RastLight(bool),
        BarNew(usize),
        BarDelete(usize),
        BarSetRect(usize, &'a GeRectangle),
        BarSetColors(usize, *const GeColor),
        BarDraw(usize),
        LinesNew(usize),
        LinesDelete,
        LineInitTexture(usize, *mut c_void),
        LineColor(usize, Option<&'a GeColor>),
        LineCoords(usize, f32, f32),
        LineSetXy(usize, bool, &'a Ge2DPoint),
        LinesDraw(u32),
        ScreenLine(f32, f32, f32, f32, f32, f32),
        MatSet(P, EeGeMatField, u32),
        WindowSize(bool),
        TargetSize(bool),
        SurfaceLock(P, bool),
        SurfaceLoadPng(P, P),
        VisibleRect(bool, &'a mut (u32, u32)),
        GlowRows,
        GobjFrameCount(P, usize),
        LoadTexture(*const c_char, *const c_void),
        CreateModel(u32, u32, u32, *const c_char, u32, Option<P>),
        ModelDraw(P, f32, Option<bool>),
        VolcanoPrepare(P, &'a GeTransformation, &'a mut Ge3DPoint),
        ModelSetTexture(P, P),
        Draw3DLine(&'a [[f32; 4]], *mut c_void, f32),
        ScreenInfo(
            *mut ee_render::dx7::scrobj::EeDx7Screen,
            &'a mut (Vec<u8>, bool, Vec<(u32, super::super::utilities::EeGamecppVideoMode)>),
        ),
        FillUnitOpacity(
            u64,
            i32,
            bool,
            bool,
            *mut ee_render::geval::viewport::GeViewport,
            &'a ee_render::gfx::fill::EeGfxOpacityHost,
            *mut f32,
        ),
        DrawUnitLists(
            *const ee_render::gfx::raster::EeGfxRaster,
            &'a ee_render::gfx::rfil::EeGfxRfilFrame,
            Option<ee_render::gfx::ro_units::EeGfxUnitsScene<'a>>,
            bool,
        ),
        WeaponTagChain(P, usize, u32, &'a mut [f32; 3], &'a mut Vec<[f32; 16]>),
        DrawText(f32, f32, *const u8, [f32; 3], u8, bool, &'a mut dyn FnMut(P, f32)),
    }

    fn exec(cmd: GfxCmd<'_>) -> i64 {
        // SAFETY: live graphics-thread GE/DX7 objects owned by the game/scene globals
        unsafe {
            match cmd {
                GfxCmd::RastLight(false) => {
                    ee_dx7r_add_light(ge::dx7r(rasterizer()), light().cast(), screen_index(), LIGHT.1.get());
                    0
                }
                GfxCmd::RastLight(true) => {
                    ee_render::dx7::rastobj::EeDx7Rasterizer::update_light(
                        ge::dx7r(rasterizer()),
                        *LIGHT.1.get(),
                        light().cast(),
                        screen_index(),
                    );
                    0
                }
                GfxCmd::BarNew(which) => {
                    scene().bars[which] = ee_ge_game_prim_new(std::ptr::null_mut(), EeGePrimKind::Rhombus);
                    0
                }
                GfxCmd::BarDelete(which) => {
                    ee_ge_prim_destroy(std::mem::replace(&mut scene().bars[which], std::ptr::null_mut()));
                    0
                }
                GfxCmd::BarSetRect(which, rect) => {
                    ee_ge_prim_place(scene().bars[which], rect, 0.0);
                    0
                }
                GfxCmd::BarSetColors(which, c) => {
                    let base = c as usize;
                    let stride = core::mem::size_of::<GeColor>();
                    let v = [0, 1, 2, 3].map(|k| core::ptr::with_exposed_provenance::<c_void>(base + k * stride));
                    ee_ge_prim_vertices4(scene().bars[which], EeGeBmpOp::VertexSetColor, v[0], v[1], v[2], v[3]);
                    0
                }
                GfxCmd::BarDraw(which) => {
                    let bar = std::ptr::addr_of_mut!(scene().bars[which]);
                    ee_dx7r_draw_rhombus(ge::dx7r(rasterizer()), screen_index(), bar.cast()) as i64
                }
                GfxCmd::LinesNew(count) => {
                    scene().lines =
                        (0..count).map(|_| ee_ge_game_prim_new(std::ptr::null_mut(), EeGePrimKind::Line)).collect();
                    0
                }
                GfxCmd::LinesDelete => {
                    for l in std::mem::take(&mut scene().lines) {
                        ee_ge_prim_destroy(l);
                    }
                    0
                }
                GfxCmd::LineInitTexture(i, tex) => {
                    ee_ge_prim_set_texture(line(i), tex, screen_index());
                    0
                }
                GfxCmd::LineColor(i, color) => {
                    const GREEN: GeColor = GeColor { red: 0.0, green: 1.0, blue: 0.0 };
                    let c: *const GeColor = color.map_or(&GREEN, core::ptr::from_ref);
                    ee_ge_prim_vertices4(
                        line(i),
                        EeGeBmpOp::VertexSetColor,
                        c.cast(),
                        c.cast(),
                        std::ptr::null(),
                        std::ptr::null(),
                    );
                    0
                }
                GfxCmd::LineCoords(i, u0, u1) => {
                    let uv = [[u0, 0.0], [u1, 0.0]];
                    ee_ge_prim_vertices4(
                        line(i),
                        EeGeBmpOp::VertexSetUv,
                        uv[0].as_ptr().cast(),
                        uv[1].as_ptr().cast(),
                        std::ptr::null(),
                        std::ptr::null(),
                    );
                    0
                }
                GfxCmd::LineSetXy(i, end, pt) => {
                    ee_ge_prim_set_xy(line(i), end as u32, pt);
                    0
                }
                GfxCmd::LinesDraw(count) => {
                    ee_dx7r_draw_lines(ge::dx7r(rasterizer()), screen_index(), scene().lines.as_mut_ptr().cast(), count)
                        as i64
                }
                GfxCmd::ScreenLine(x0, y0, x1, y1, op0, op1) => {
                    let mut prim = ee_ge_game_prim_new(std::ptr::null_mut(), EeGePrimKind::Line);
                    ee_ge_prim_set_xy(prim, 0, &Ge2DPoint { x: x0, y: y0 });
                    ee_ge_prim_set_xy(prim, 1, &Ge2DPoint { x: x1, y: y1 });
                    ee_ge_prim_set_opacities(prim, 2, op0, op1, 0.0, 0.0);
                    let r = ee_dx7r_draw_lines(
                        ge::dx7r(rasterizer()),
                        screen_index(),
                        core::ptr::addr_of_mut!(prim).cast(),
                        1,
                    );
                    ee_ge_prim_destroy(prim);
                    r as i64
                }
                GfxCmd::MatSet(p, field, value) => {
                    ee_ge_mat_set(material0(p), field, 0, value);
                    0
                }
                GfxCmd::WindowSize(height) => ee_ge_win_size(plain(game_window()), height) as i64,
                GfxCmd::TargetSize(height) => {
                    cppobj::surface_logical_size(render_target(screen_index()), height) as i64
                }
                GfxCmd::SurfaceLock(p, lock) => {
                    if lock {
                        ee_dx7sf_lock(ge::sf(p));
                    } else {
                        ee_dx7sf_unlock(ge::sf(p));
                    }
                    0
                }
                GfxCmd::SurfaceLoadPng(surface, file) => ee_render::openformats::surface_file::surf_load(
                    core::ptr::with_exposed_provenance_mut(surface),
                    core::ptr::with_exposed_provenance_mut(file),
                    4,
                ) as i64,
                GfxCmd::VisibleRect(dims, out) => {
                    let (x, y) = if dims {
                        (EeGeTmVal::VisibleTileWidth, EeGeTmVal::VisibleTileHeight)
                    } else {
                        (EeGeTmVal::BottomLeftX, EeGeTmVal::BottomLeftY)
                    };
                    ee_ge_tm_get_pair(rast::world_mesh(), x, y, &mut out.0, &mut out.1);
                    0
                }
                GfxCmd::GlowRows => ee_ge_tm_get(rast::world_mesh(), EeGeTmVal::VisibleTileRows) as i64,
                GfxCmd::GobjFrameCount(gobj, idx) => {
                    ee_ge_mod_get(model(Gobj(gobj).model(idx)), EeGeModVal::FrameCount) as i64
                }
                GfxCmd::LoadTexture(name, desc) => {
                    ee_ge_texman_load(plain(texture_manager()), name, desc.cast()) as i64
                }
                GfxCmd::CreateModel(polygons, vertices, sub_models, name, flags, parent) => {
                    if let Some(parent) = parent {
                        ee_ge_modman_create_sub(
                            plain(model_manager()),
                            polygons,
                            vertices,
                            1,
                            0,
                            1,
                            0,
                            0,
                            0,
                            core::ptr::with_exposed_provenance_mut(parent),
                        ) as i64
                    } else {
                        ee_ge_modman_create(
                            plain(model_manager()),
                            polygons,
                            vertices,
                            1,
                            0,
                            1,
                            sub_models,
                            name,
                            flags,
                        ) as i64
                    }
                }
                GfxCmd::ModelDraw(m, opacity, sky_sorted) => ee_dx7r_draw_model(
                    ge::dx7r(rasterizer()),
                    screen_index(),
                    core::ptr::with_exposed_provenance_mut(m),
                    if sky_sorted.is_some() { 1.0 } else { opacity },
                    sky_sorted.unwrap_or_else(orthographic),
                ) as i64,
                GfxCmd::VolcanoPrepare(m, xf, out_center) => {
                    let mm = model(m);
                    ee_render::ge::modobj::EeGeModel::compute_normals(mm);
                    ee_ge_mod_compute_bounding_volumes(mm);
                    ee_ge_mod_set_transform(mm, EeGeModXf::Post, 0, xf);
                    ee_ge_mod_prepare_transforms(mm);
                    *out_center = *(ee_ge_mod_ptr(mm, EeGeModPtr::Center) as *const Ge3DPoint);
                    0
                }
                GfxCmd::ModelSetTexture(m, gobj) => {
                    ee_ge_mat_set_texture(material0(m), Gobj(gobj).texture(0) as *mut c_void, screen_index());
                    0
                }
                GfxCmd::Draw3DLine(pts, tex, width) => {
                    ee_render::dx7::draw_ffi::ee_dx7r_draw_3d_line(
                        ge::dx7r(rasterizer()),
                        screen_index(),
                        pts.as_ptr(),
                        pts.len(),
                        tex,
                        width,
                        false,
                    );
                    0
                }
                GfxCmd::ScreenInfo(dx7, out) => {
                    use ee_render::dx7::scrobj::{ee_dx7sc_flag, ee_dx7sc_mode, ee_dx7sc_mode_count, ee_dx7sc_name};
                    let name = rast::ustring_bytes(ee_dx7sc_name(dx7));
                    let supports_32 = ee_dx7sc_flag(dx7, 5);
                    let count = ee_dx7sc_mode_count(dx7);
                    let modes = (0..count)
                        .map(|k| (k, *(ee_dx7sc_mode(dx7, k) as *const super::super::utilities::EeGamecppVideoMode)))
                        .collect();
                    *out = (name, supports_32, modes);
                    0
                }
                GfxCmd::FillUnitOpacity(unit, show_hidden, cinematic, ortho, vp, host, opacity) => {
                    ee_render::gfx::fill::ee_gfx_fill_unit_opacity(
                        unit,
                        show_hidden,
                        cinematic,
                        ortho,
                        vp,
                        host,
                        opacity,
                    ) as i64
                }
                GfxCmd::DrawUnitLists(raster, frame, scene, labels) => {
                    if let Some(scene) = scene {
                        ee_render::gfx::units_lists::draw_lists(&*raster, frame, scene, labels);
                    }
                    0
                }
                GfxCmd::WeaponTagChain(pt_model, frame, idx, pt_out, chain) => {
                    let frames = ee_ge_mod_ptr(model(pt_model), EeGeModPtr::FrameTagPoints) as *const *const Ge3DPoint;
                    let local = *(*frames.add(frame)).add(idx as usize);
                    *pt_out = [local.x, local.y, local.z];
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
                    0
                }
                GfxCmd::DrawText(x, y, text, color, font_kind, free_camera, draw) => {
                    let base_font = if font_kind == 3 { globals::get!(gFontTahoma10) } else { globals::get!(gU531994) };
                    let mut txt = ee_ge_game_text_new(std::ptr::null_mut(), base_font);
                    *(ee_ge_text_color(txt, true) as *mut [f32; 3]) = color;
                    ee_ge_text_set_transparent(txt, true);
                    ee_ge_text_set_alignment(txt, 1); // kTextAlignCenter
                    if font_kind == 2 {
                        ee_ge_text_set_font(txt, globals::get!(gFontTahoma16));
                    } else if font_kind == 1 {
                        ee_ge_text_set_font(txt, globals::get!(gFontTahoma12));
                    }
                    ee_render::ge::smallobj::text_set_c_string(txt, text.cast());
                    *ee_ge_text_location(txt) = Ge2DPoint { x, y };
                    let height = if free_camera {
                        0.0
                    } else {
                        let e = &*ee_ge_text_extent_of(txt);
                        e.bottom - e.top
                    };
                    draw(core::ptr::addr_of_mut!(txt) as P, height);
                    ee_ge_text_destroy(txt);
                    0
                }
            }
        }
    }

    pub(crate) fn rast_light(update: bool) {
        exec(GfxCmd::RastLight(update));
    }
    pub(crate) fn bar_new(which: usize) {
        exec(GfxCmd::BarNew(which));
    }
    pub(crate) fn bar_delete(which: usize) {
        exec(GfxCmd::BarDelete(which));
    }
    pub(crate) fn bar_set_rect(which: usize, rect: &GeRectangle) {
        exec(GfxCmd::BarSetRect(which, rect));
    }
    pub(crate) fn bar_set_colors(which: usize, c: *const GeColor) {
        exec(GfxCmd::BarSetColors(which, c));
    }
    pub(crate) fn bar_draw(which: usize) -> i32 {
        exec(GfxCmd::BarDraw(which)) as i32
    }
    pub(crate) fn lines_new(count: usize) {
        exec(GfxCmd::LinesNew(count));
    }
    pub(crate) fn lines_delete() {
        exec(GfxCmd::LinesDelete);
    }
    pub(crate) fn line_init_texture(i: usize, tex: *mut c_void) {
        exec(GfxCmd::LineInitTexture(i, tex));
    }
    pub(crate) fn ru_line_color(i: usize, color: Option<&GeColor>) {
        exec(GfxCmd::LineColor(i, color));
    }
    pub(crate) fn ru_line_coords(i: usize, u0: f32, u1: f32) {
        exec(GfxCmd::LineCoords(i, u0, u1));
    }
    pub(crate) fn ru_line_set_xy(i: usize, end: bool, pt: &Ge2DPoint) {
        exec(GfxCmd::LineSetXy(i, end, pt));
    }
    pub(crate) fn lines_draw(count: u32) -> i32 {
        exec(GfxCmd::LinesDraw(count)) as i32
    }
    pub(crate) fn draw_screen_line(x0: f32, y0: f32, x1: f32, y1: f32, op0: f32, op1: f32) -> i32 {
        exec(GfxCmd::ScreenLine(x0, y0, x1, y1, op0, op1)) as i32
    }
    pub(crate) fn mat_set(p: P, field: EeGeMatField, value: u32) {
        exec(GfxCmd::MatSet(p, field, value));
    }
    pub(crate) fn window_size(height: bool) -> u32 {
        exec(GfxCmd::WindowSize(height)) as u32
    }
    pub(crate) fn target_size(height: bool) -> u32 {
        exec(GfxCmd::TargetSize(height)) as u32
    }
    pub(crate) fn surface_lock(p: P, lock: bool) {
        exec(GfxCmd::SurfaceLock(p, lock));
    }
    pub(crate) fn surface_load_png(surface: P, file: P) -> i32 {
        exec(GfxCmd::SurfaceLoadPng(surface, file)) as i32
    }
    pub(crate) fn visible_rect(dims: bool) -> (u32, u32) {
        let mut out = (0, 0);
        exec(GfxCmd::VisibleRect(dims, &mut out));
        out
    }
    pub(crate) fn glow_rows() -> u32 {
        exec(GfxCmd::GlowRows) as u32
    }
    pub(crate) fn gobj_frame_count(gobj: P, idx: usize) -> u32 {
        exec(GfxCmd::GobjFrameCount(gobj, idx)) as u32
    }
    pub(crate) fn load_texture(name: *const c_char, desc: *const c_void) -> P {
        exec(GfxCmd::LoadTexture(name, desc)) as P
    }
    pub(crate) fn create_model(
        polygons: u32,
        vertices: u32,
        sub_models: u32,
        name: *const c_char,
        flags: u32,
        parent: Option<P>,
    ) -> P {
        exec(GfxCmd::CreateModel(polygons, vertices, sub_models, name, flags, parent)) as P
    }
    pub(crate) fn model_draw(m: P, opacity: f32, sky_sorted: Option<bool>) -> i32 {
        exec(GfxCmd::ModelDraw(m, opacity, sky_sorted)) as i32
    }
    pub(crate) fn volcano_model_prepare(m: P, xf: &GeTransformation) -> Ge3DPoint {
        let mut center = Ge3DPoint::default();
        exec(GfxCmd::VolcanoPrepare(m, xf, &mut center));
        center
    }
    pub(crate) fn model_set_texture(m: P, gobj: P) {
        exec(GfxCmd::ModelSetTexture(m, gobj));
    }
    pub(crate) fn draw_3d_line(pts: &[[f32; 4]], tex: *mut c_void, width: f32) {
        exec(GfxCmd::Draw3DLine(pts, tex, width));
    }
    pub(crate) fn dx7_screen_info(
        dx7: *mut ee_render::dx7::scrobj::EeDx7Screen,
    ) -> (Vec<u8>, bool, Vec<(u32, super::super::utilities::EeGamecppVideoMode)>) {
        let mut out = (Vec::new(), false, Vec::new());
        exec(GfxCmd::ScreenInfo(dx7, &mut out));
        out
    }
    pub(crate) fn fill_unit_opacity(
        unit: u64,
        show_hidden: i32,
        cinematic: bool,
        ortho: bool,
        vp: *mut ee_render::geval::viewport::GeViewport,
        host: &ee_render::gfx::fill::EeGfxOpacityHost,
        opacity: *mut f32,
    ) -> bool {
        exec(GfxCmd::FillUnitOpacity(unit, show_hidden, cinematic, ortho, vp, host, opacity)) != 0
    }
    pub(crate) fn draw_unit_lists(
        raster: *const ee_render::gfx::raster::EeGfxRaster,
        frame: &ee_render::gfx::rfil::EeGfxRfilFrame,
        scene: ee_render::gfx::ro_units::EeGfxUnitsScene<'_>,
        labels: bool,
    ) {
        exec(GfxCmd::DrawUnitLists(raster, frame, Some(scene), labels));
    }

    /// Creates a temporary centred transparent `GEText`, invokes `draw(text_handle, height)`, and destroys it.
    /// `font_kind`: 0 = default (`gU531994`), 1 = Tahoma12, 2 = Tahoma16, 3 = Tahoma10.
    pub(crate) fn draw_text(
        x: f32,
        y: f32,
        text: *const u8,
        color: [f32; 3],
        font_kind: u8,
        free_camera: bool,
        draw: impl FnOnce(P, f32),
    ) {
        let mut draw = Some(draw);
        let mut cb = |p: P, h: f32| {
            if let Some(f) = draw.take() {
                f(p, h);
            }
        };
        exec(GfxCmd::DrawText(x, y, text, color, font_kind, free_camera, &mut cb));
    }

    pub(crate) fn weapon_point(cx: P, site: i32, ee_model: P, list: P, has_list: bool) -> Ge3DPoint {
        let loc = rec::with_unit(cx, |u| u.physical_model.location);
        let mut input = EeCombatWeaponIn { list_present: 1, scale: physical_scale(cx), ..Default::default() };
        for r in 0..4 {
            for c in 0..4 {
                input.location[r * 4 + c] = loc.m[r][c];
            }
        }
        let mut chain: Vec<[f32; 16]> = Vec::new();
        let gobj = rec::at_head_mut::<crate::preload_media::EeGameGraphicObject>(ee_model, 0);
        if !has_list {
            input.kind = EE_COMBAT_WEAPON_KIND_DEFAULT;
            let def = gobj.mDefaultPoint;
            input.top = [def.x, def.y, def.z];
        } else {
            let tag_idx = rec::cx(cx).mWeaponTagPoint as usize;
            let point = rec::at_head_mut::<EeGfxTagList>(list, 0).point(tag_idx);
            if gobj.mTurretParts.first != gobj.mTurretParts.last {
                input.kind = EE_COMBAT_WEAPON_KIND_TURRET;
                let mut part: u32 = 0;
                if crate::preload_media::ee_preload_find_turret_part(
                    ee_model as u64,
                    point.mModel as usize as u64,
                    &mut part,
                ) == 0
                {
                    input.turret = 1;
                    input.yaw = rec::cx(cx).mTurretAngles[part as usize];
                }
            } else {
                input.kind = EE_COMBAT_WEAPON_KIND_POINT;
            }
            let frame = physical_frame(cx) as usize;
            let pt_model = point.mModel as P;
            exec(GfxCmd::WeaponTagChain(pt_model, frame, point.mIndex, &mut input.point, &mut chain));
            input.chain = chain.len() as i32;
        }
        let mut start = [0.0f32; 3];
        effect_weapon_point(site, &input, &chain, &mut start);
        Ge3DPoint { x: start[0], y: start[1], z: start[2] }
    }
}
