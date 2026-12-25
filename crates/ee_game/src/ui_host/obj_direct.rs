//! UI input, game window and game object reads.

// (`c_ulong` is `u32` on Windows and `u64` on LP64: the casts between it and the calls' numbers stay)
#![allow(clippy::unnecessary_cast)]
#![cfg_attr(test, allow(dead_code))]

use crate::ui_runtime::world_form::FormKey;
use ee_base::math::types::GeRectangle;
use ee_base::plat_winit::GameWindow;
use ee_render::renderer::models::{AddressMode, StageOp};
use ee_render::renderer::texture_files::TextureRequest;
use ee_render::renderer::textures::TextureStage;

// ---- the game window (`gGameWindow`, a GEWindow: its only member is its Rust object)

/// The published client size, or zero while the game window or the interface is absent.
pub(crate) fn window_size(height: bool) -> u32 {
    let (width, tall) = crate::ui_runtime::ui_objects::window().and_then(|w| w.client_size()).unwrap_or_default();
    if height {
        tall
    } else {
        width
    }
}

pub(crate) fn gb_window_width() -> f32 {
    window_size(false) as f32
}
pub(crate) fn gb_window_height() -> f32 {
    window_size(true) as f32
}
pub(crate) fn dlg_window_height() -> f32 {
    window_size(true) as f32
}
pub(crate) fn mm_window_width() -> u32 {
    window_size(false) as u32
}
pub(crate) fn mm_window_height() -> u32 {
    window_size(true) as u32
}
pub(crate) fn game_window_width() -> u32 {
    window_size(false) as u32
}
pub(crate) fn game_window_height() -> u32 {
    window_size(true) as u32
}
/// The platform's window of the game window (`GetOSRepresentation()`), none while there is no game window.
pub(crate) fn game_window() -> Option<GameWindow> {
    crate::ui_runtime::ui_objects::window()?.platform_window()
}
/// `gGameWindow != NULL`.
pub(crate) fn ui_has_window(owner: &crate::sim_world::WorldCell) -> bool {
    owner.window.platform_window().is_some()
}

// ---- the main game form's (`R(rec)->mForm`)

pub(crate) fn mf_mouse_x(rec: &crate::hud::hud_direct::FormCallHead) -> f32 {
    crate::ui_runtime::uit_direct::sh_form_mouse(crate::ui_runtime::uit_direct::call_form(rec)).0
}
pub(crate) fn mf_mouse_y(rec: &crate::hud::hud_direct::FormCallHead) -> f32 {
    crate::ui_runtime::uit_direct::sh_form_mouse(crate::ui_runtime::uit_direct::call_form(rec)).1
}

/// The facing arrow's texture (the constructor's `LoadTexture("textures\\Unit Facing Arrow", sCUDescription)`:
/// 16 or 32 bits with alpha and MIP maps; then its stage: the texture's colour and alpha, bilinear with point MIP
/// filtering biased by -1, clamped): the renderer's texture, None when its file is not
/// found. It takes the texture pack like every other texture (the description's zeroed `mUseTexturePack` kept it
/// out): the arrow is a model drawn with UVs, so the pack's bigger file only makes it sharper.
pub(crate) fn arrow_texture(
    library: &ee_render::renderer::textures::TextureLibrary,
) -> Option<ee_render::renderer::textures::AnimatedTextureId> {
    let pixel_depth = crate::gamecpp::global_objects::with_settings(|p| p.texture_bit_depth as u32);
    let load = ee_render::scene::draw_names::EeGfxTextureLoad {
        request: TextureRequest {
            pixel_depth,
            has_alpha: true,
            mip_maps: true,
            drop_levels: 0,
            frame_format: 0,
            use_pack: true,
        },
        stage: TextureStage {
            mip_map_bias: -1.0,
            address_mode: AddressMode::Clamp,
            color_mode: StageOp::Texture,
            alpha_mode: StageOp::Texture,
        },
    };
    library.load("textures\\Unit Facing Arrow", &load)
}

// ---- the game's camera

/// The camera of the game that the interface belongs to; one that shows nothing without an interface.
pub(crate) fn game_camera() -> std::sync::Arc<ee_render::camera::GameCamera> {
    crate::ui_runtime::ui_objects::ui().map_or_else(Default::default, |ui| ui.owner.camera.clone())
}

/// The part of the window that shows the game.
pub(crate) fn view_rect() -> GeRectangle {
    game_camera().viewport().view_rectangle
}

/// `gViewport.GetViewRectangle().Contains(GE2DPoint(x, y))`.
fn view_has(x: f32, y: f32) -> bool {
    let r = view_rect();
    x >= r.left && x <= r.right && y >= r.top && y <= r.bottom
}

pub(crate) fn view_contains(x: f32, y: f32) -> bool {
    view_has(x, y)
}
pub(crate) fn uh_in_view(x: f32, y: f32) -> bool {
    view_has(x, y)
}
pub(crate) fn view_left() -> f32 {
    view_rect().left
}
pub(crate) fn view_top() -> f32 {
    view_rect().top
}
pub(crate) fn view_right() -> f32 {
    view_rect().right
}
pub(crate) fn view_bottom() -> f32 {
    view_rect().bottom
}

// ---- the game UI manager's forms (`EEUIManager`'s record: ui_objects.rs)

/// `gUIManager->GetMainGameForm()` (NULL before the manager).
fn main_form() -> Option<FormKey> {
    crate::ui_runtime::ui_objects::main_game_form()
}

pub(crate) fn uim_main_form() -> Option<FormKey> {
    main_form()
}
/// `UMG(manager)->GetScenarioEditorForm()`.
pub(crate) fn um_editor_form() -> Option<FormKey> {
    crate::ui_runtime::ui_objects::editor_form()
}
/// `gUIManager->GetMainGameForm()->mHotKeyMode`.
pub(crate) fn gv_hot_key_mode() -> crate::hud::main_form::HotKeyMode {
    crate::hud::main_form_fields::with_fields(main_form(), |r| r.hot_key_mode).unwrap_or_default()
}

// ---- the main game form's controls (`R(rec)->mForm->GetControl(...)`, the cursor read's form)

pub(crate) fn reference_arrow(
    graphics: &ee_render::renderer::system::Graphics,
    model: ee_render::scene::draw_names::EeGfxModel,
) {
    if !model.is_none() {
        graphics.access(|g| g.drawn(|x| x.model_reference(model)));
    }
}
pub(crate) fn release_arrow(
    graphics: &ee_render::renderer::system::Graphics,
    model: ee_render::scene::draw_names::EeGfxModel,
) {
    if !model.is_none() {
        graphics.access(|g| g.drawn(|x| x.model_dereference(model)));
    }
}
/// The main game form's events and actions released (its destructor's).
macro_rules! mfb_release {
    ($($name:ident: $field:ident),*) => {$(
        pub(crate) fn $name(form: Option<FormKey>) {
            crate::hud::main_form_fields::with_objects(form, |r| r.$field = None);
        }
    )*};
}
/// The edge scroll's slot (`main_form_fields::with_scroll`).
pub(crate) fn mfb_scroll_dereference(form: Option<FormKey>) {
    crate::hud::main_form_fields::with_scroll(form, |slot| *slot = None);
}
mfb_release!(
    mfb_mouse_click_dereference: mouse_click,
    mfb_lasso_dereference: lasso,
    mfb_build_dereference: build,
    mfb_calamity_dereference: calamity
);

// ---- LLE/UI round 13's calls (the game's only: the FFI implementation of `Cpp`)

#[cfg(not(test))]
pub(crate) use round13::*;

#[cfg(not(test))]
mod round13 {
    /// Whether the frame's view rectangle contains the point (false while the display is closed).
    pub(crate) fn rasterizer_view_contains(x: f32, y: f32) -> bool {
        let ui = crate::ui_runtime::ui_objects::ui();
        let view = ui.and_then(|ui| ui.owner.graphics().settings().with_screen(|screen| screen.view));
        let Some(r) = view else { return false };
        x >= r.left && x <= r.right && y >= r.top && y <= r.bottom
    }
    /// The same for `gMouse->mPosition`.
    pub(crate) fn cur_in_view(owner: &crate::sim_world::WorldCell) -> bool {
        let p = owner.mouse.position();
        rasterizer_view_contains(p.x, p.y)
    }
    /// `gGameWindowWidth` / `gGameWindowHeight` (the preferences' members).
    pub(crate) fn game_size_width() -> u32 {
        crate::gamecpp::records::with_settings(|s| s.game_window_width)
    }
    pub(crate) fn game_size_height() -> u32 {
        crate::gamecpp::records::with_settings(|s| s.game_window_height)
    }

    // ---- the keys, the settings, the window and the tables' plain reads (LLE/UI round 13)

    pub(crate) fn sbt_shift() -> bool {
        ee_base::input::bindings::shift_pressed()
    }
    pub(crate) fn sleep(milliseconds: u32) {
        ee_base::plat_core::time::sleep(milliseconds)
    }
    /// `menu_width_for(gGameWindowWidth, gGameWindowHeight)`.
    pub(crate) fn menu_width() -> u32 {
        crate::gamecpp::posix_main::menu_width_for(game_size_width() as u32, game_size_height() as u32) as u32
    }
    /// `gGamePreferences.settings.GetFullScreen()`.
    pub(crate) fn ui_full_screen() -> bool {
        crate::gamecpp::records::with_settings(|s| s.full_screen)
    }

    // ---- the units' releases (`EEUnit::Dereference()`: ee_sim's unit view; LLE/UI round 13)

    /// The cursor's target.
    pub(crate) fn cur_release(ctx: &crate::hud::hud_direct::EeScreensCursorRead, sim_world: &mut ee_sim::World) {
        if let Some(target) = ctx.target_unit(sim_world) {
            crate::gamecpp::unit_dereference(ctx.owner.expect("cursor pick requires a world"), target, sim_world);
        }
    }
    /// Release the referenced unit only if its generation is still live.
    pub(crate) fn mf_picked_dereference(rec: &crate::hud::hud_direct::FormCallHead, sim_world: &mut ee_sim::World) {
        let Some(id) = rec.o.picked else { return };
        let owner = rec.owner.or(rec.scope.owner).expect("HUD pick requires a world");
        if let Some(picked) = sim_world.units().key_of(id) {
            crate::gamecpp::unit_dereference(owner, picked, sim_world);
        }
    }
}
