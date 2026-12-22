//! `ee_screenscpp_ui_message`'s cases whole in Rust over one-statement shims (UI lane round 11; the C++ host,
//! `User Interface Thread/EEUserInterface.cpp`, is gone): the graphics' pause and resume, the
//! resizes, the screen capture's wait, the error box's callbacks, the information, the icon bar's
//! update, the rasterizer change, the posted events, the editor's tab and the saved groups. `ui_thread_ffi.rs`' host answers the other ops before these.

use crate::hud::main_form::HudUpdate;
use crate::ui_host::game_cpp::Cpp;
use crate::ui_runtime::game_event::EventKey;
use crate::ui_runtime::ui_posts::UiPosts;
use crate::ui_runtime::ui_thread::*;

/// The original's line of the capture event's check (`ESVERIFY_AT`).
const CAPTURE_VERIFY_LINE: u32 = 1956;

/// The main game form (0 without the UI manager).
pub(super) fn main_form<C: Cpp + ?Sized>(c: &mut C) -> usize {
    if c.uim_has_manager() {
        c.uim_main_form()
    } else {
        0
    }
}

/// Message 0x41b: the screen capture `capture`, drawn by the graphics thread and waited for, then freed. `plain`: the
/// screen as it is shown; otherwise the user interface is left out of the picture. Call it with no World held: the
/// graphics thread enters the World for the capture's frames.
pub(crate) fn take_capture<C: Cpp + ?Sized>(c: &mut C, capture: usize, plain: bool) {
    if !plain {
        c.uim_reset_gfx_values();
    }
    if !c.uim_capture_event(capture) {
        c.uim_verify(CAPTURE_VERIFY_LINE);
    }
    c.uim_capture_post(capture);
    c.uim_capture_wait(capture);
    c.uim_capture_event_free(capture);
    if c.uim_capture_width(capture) != -1 {
        c.uim_capture_surface_release(capture);
    }
    c.uim_capture_delete(capture);
    if !plain {
        c.uim_post_gfx_all();
    }
    c.request_redraw();
}

/// The message host's op `op` on the UI whose queue is `posts`; 0 for an op that is none of these.
pub(crate) fn ui_message<C: Cpp + ?Sized>(
    c: &mut C,
    posts: &UiPosts,
    op: u32,
    a: i64,
    b: i64,
    _cc: i64,
    sim_world: &mut ee_sim::World,
) -> i64 {
    let p = a as usize;
    match op {
        EE_SCREENS_UI_OP_PAUSE => c.uim_pause(),
        EE_SCREENS_UI_OP_RESUME => c.uim_resume(),
        EE_SCREENS_UI_OP_RESIZE_GAME => c.uim_resize_game(sim_world),
        EE_SCREENS_UI_OP_RESIZE_MENU => c.uim_resize_menu(sim_world),
        EE_SCREENS_UI_OP_SCREEN_ACTIVE => c.uim_screen_active(sim_world),
        EE_SCREENS_UI_OP_BACKGROUND_MEDIA => {
            let main = main_form(c);
            c.hud_update(main, HudUpdate::BackgroundMedia { only_if_visible: true }, sim_world);
        }
        EE_SCREENS_UI_OP_GFX_POST_PAUSE => return c.uim_gfx_post_pause() as i64,
        EE_SCREENS_UI_OP_GFX_PAUSED => return c.uim_gfx_paused() as i64,
        EE_SCREENS_UI_OP_GFX_POST_RESUME => c.uim_gfx_post_resume(),
        EE_SCREENS_UI_OP_ERROR_HAS_CALLBACK => return c.uim_error_has_callback(p) as i64,
        EE_SCREENS_UI_OP_ERROR_CALLBACK => c.uim_error_callback(p, sim_world),
        EE_SCREENS_UI_OP_DELETE_FORM => c.uim_delete_form(p, sim_world),
        EE_SCREENS_UI_OP_DELETE_ERROR_DATA => c.uim_delete_error_data(p),
        EE_SCREENS_UI_OP_UPDATE_ICON_BAR => {
            let main = main_form(c);
            c.hud_update(main, HudUpdate::IconBar, sim_world);
            posts.acknowledge_icon_bar();
        }
        EE_SCREENS_UI_OP_INFORMATION => {
            let main = main_form(c);
            c.hud_update(main, HudUpdate::PauseInformation(a != 0), sim_world);
        }
        EE_SCREENS_UI_OP_POST_EVENT => {
            if let Some(event) = EventKey::from_raw(p) {
                c.uim_post_event(event);
            }
        }
        EE_SCREENS_UI_OP_HIDE_MESSAGES => {
            let main = main_form(c);
            c.hud_update(main, HudUpdate::HideMessages, sim_world);
        }
        EE_SCREENS_UI_OP_SELECT_TAB => c.uim_select_tab(a as u8, b, sim_world),
        EE_SCREENS_UI_OP_SAVED_GROUP => {
            crate::menu::shells_saved::refresh(
                c,
                a as u32,
                false,
                crate::iced_ui::hud_model::record_saved_group,
                sim_world,
            );
        }
        _ => {}
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_host::game_cpp::Fake;

    #[test]
    fn the_capture_waits_then_frees_its_surface_unless_none() {
        let mut fake = Fake::default();
        fake.answer("uim_capture_event", &[1]).answer("uim_capture_width", &[-1]);
        take_capture(&mut fake, 5, true);
        assert_eq!(
            fake.calls(),
            "uim_capture_event(5)\nuim_capture_post(5)\nuim_capture_wait(5)\nuim_capture_event_free(5)\n\
             uim_capture_width(5)\nuim_capture_delete(5)\nrequest_redraw()"
        );
        let mut fake = Fake::default();
        take_capture(&mut fake, 5, true);
        assert!(fake.calls().starts_with("uim_capture_event(5)\nuim_verify(1956)"));
        assert!(fake.calls().contains("uim_capture_surface_release(5)"));
    }

    #[test]
    fn the_icon_bar_update_clears_its_post() {
        let sim_world = &mut ee_sim::World::new();
        let mut fake = Fake::default();
        fake.answer("uim_has_manager", &[1]).answer("uim_main_form", &[8]);
        let posts = UiPosts::new(None);
        assert!(posts.icon_bar_once() && !posts.icon_bar_once());
        ui_message(&mut fake, &posts, EE_SCREENS_UI_OP_UPDATE_ICON_BAR, 0, 0, 0, sim_world);
        assert!(posts.icon_bar_once());
        assert_eq!(fake.calls(), "uim_has_manager()\nuim_main_form()\nhud_update(8, IconBar)");
    }

    #[test]
    fn the_answers_and_an_unknown_op() {
        let sim_world = &mut ee_sim::World::new();
        let mut fake = Fake::default();
        fake.answer("uim_gfx_paused", &[1]);
        assert_eq!(ui_message(&mut fake, &UiPosts::new(None), EE_SCREENS_UI_OP_GFX_PAUSED, 0, 0, 0, sim_world), 1);
        assert_eq!(ui_message(&mut fake, &UiPosts::new(None), 9999, 0, 0, 0, sim_world), 0);
    }
}
