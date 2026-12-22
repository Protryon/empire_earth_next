//! Decode historical operation numbers only for the recording host.
use super::*;
use crate::civilization::civ_choice::*;
use crate::hud::main_game::*;
use crate::input::hot_keys::*;
use crate::lobby::lobby_form::*;
use crate::menu::{
    chat::*, main_game_options::*, menus::*, post_game::*, save_load::*, scenario_screens::*, settings_form::*,
    splash::*,
};
use crate::ui_host::game_cpp::Fake;
/// The original chat form installed an edit trigger and a hot key together.
/// Live chat binds Enter to the navigation model in menus_ffi.
#[cfg(test)]
fn replay_chat_keys(c: &mut crate::ui_host::game_cpp::Fake, form: usize, a: u32) {
    const KEY_RETURN: u32 = 0x1c;
    let key = c.hot_key_new();
    let event = c.screen_event_new(a);
    c.hot_key_set_key(key, KEY_RETURN);
    c.hot_key_set_just_pressed(key, event);
    c.chat_set_enter_trigger(form, event);
    if let Some(event) = event {
        c.event_dereference(event);
    }
    c.form_add_hot_key(form, key);
    c.hot_key_delete(key);
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn call(
    c: &mut Fake,
    form: usize,
    op: u32,
    a: u32,
    b: u32,
    cc: u32,
    _d: u32,
    sim_world: &mut ee_sim::World,
    world_cell: &'static crate::sim_world::WorldCell,
) -> Option<u32> {
    Some(match op {
        EE_SCREENS_GAME_LE_APPLY_SAVED => {
            le_apply_saved(c, sim_world);
            0
        }
        EE_SCREENS_GAME_VIEW => {
            reset_game_view(c);
            0
        }
        EE_SCREENS_GAME_TEST_SOUND => {
            test_sound(c, a);
            0
        }
        EE_SCREENS_GAME_WINDOW_MODE => {
            window_mode(c);
            0
        }
        EE_SCREENS_GAME_CIV_BUILDER => {
            new_civilization(c);
            0
        }
        EE_SCREENS_GAME_LOBBY_BEGIN => {
            begin_random_map(c, sim_world);
            0
        }
        EE_SCREENS_OP_POST_EVENT => {
            post_event(c, a);
            0
        }
        EE_SCREENS_GAME_PAUSE_SERVER => {
            pause_server(c);
            0
        }
        EE_SCREENS_GAME_SI_SET_FLAG => {
            si_set_flag(
                c,
                match a {
                    1 => IntroFlag::InGame,
                    2 => IntroFlag::LoadingFromGame,
                    4 => IntroFlag::Campaign,
                    8 => IntroFlag::ScrollToEnd,
                    _ => return Some(0),
                },
                b != 0,
            );
            0
        }
        EE_SCREENS_GAME_SI_PLAY_SOUND => si_play_sound(c, a),
        EE_SCREENS_GAME_SI_START_GAME => {
            si_start_game(c, a != 0, sim_world, world_cell);
            0
        }
        EE_SCREENS_GAME_CS_SET_DIFFICULTY => {
            cs_set_difficulty(c, a as i32, sim_world);
            0
        }
        EE_SCREENS_GAME_LE_LOCK => {
            le_lock(c, a, sim_world);
            0
        }
        EE_SCREENS_GAME_LE_DIFFICULTY_LEVELS => {
            le_difficulty_levels(c, a as i32);
            0
        }
        EE_SCREENS_GAME_LE_REMOVE_HOST => {
            le_remove_host(c, sim_world);
            0
        }
        EE_SCREENS_GAME_LE_LOBBY_REJOIN => le_lobby_rejoin(c),
        EE_SCREENS_GAME_LE_START_SERVER => {
            le_start_server(c, a as u8, b as u8);
            0
        }
        EE_SCREENS_GAME_LE_FULL_PLAYER => {
            le_full_player(c, a, sim_world);
            0
        }
        EE_SCREENS_GAME_LE_FIND_GENERATOR => le_find_generator(c, a, sim_world),
        EE_SCREENS_GAME_LE_XFER => le_xfer(c, a as u8, b),
        EE_SCREENS_GAME_GO_TO_EDITOR => {
            go_to_editor(c, world_cell);
            0
        }
        EE_SCREENS_GAME_GO_USER_PAUSE => {
            go_user_pause(c, sim_world);
            0
        }
        EE_SCREENS_GAME_GO_TO_SCENARIO_LOAD => {
            go_to_scenario_load(c, sim_world);
            0
        }
        EE_SCREENS_GAME_MG_CLEAR_GHOSTS => {
            mg_clear_ghosts(c, form, sim_world);
            0
        }
        EE_SCREENS_GAME_MG_DUMP_MEDIA => mg_dump_media(c, a != 0, b != 0, sim_world, world_cell),
        EE_SCREENS_GAME_MG_SHIFT => {
            mg_shift(c, a != 0, sim_world);
            0
        }
        EE_SCREENS_GAME_MG_TO_EDITOR => mg_to_editor(c, form, sim_world, world_cell),
        EE_SCREENS_GAME_MG_QUICK_SAVE => {
            mg_quick_save(c);
            0
        }
        EE_SCREENS_GAME_MG_FOLLOW_LEAD => {
            mg_follow_lead(c, a != 0, sim_world, world_cell);
            0
        }
        EE_SCREENS_GAME_MG_SELECTED_COMMAND => mg_selected_command(c, a, sim_world),
        EE_SCREENS_GAME_MG_SET_FORMATION => {
            mg_set_formation(c, a as i32, sim_world);
            0
        }
        EE_SCREENS_GAME_PGS_REJOIN => {
            pgs_rejoin(c);
            0
        }
        EE_SCREENS_GAME_PGS_CAMPAIGN_SETUP => {
            pgs_campaign_setup(c);
            0
        }
        EE_SCREENS_GAME_PGS_CAMPAIGN_CLEAR => {
            pgs_campaign_clear(c);
            0
        }
        EE_SCREENS_GAME_SS_LOCK => {
            ss_lock(c, a != 0, sim_world);
            0
        }
        EE_SCREENS_GAME_PDCS_REQUEST => {
            pdcs_request(c, sim_world, world_cell);
            0
        }
        EE_SCREENS_GAME_LE_RANDOM_MAP_OPTIONS => {
            le_random_map_options(c, sim_world);
            0
        }
        EE_SCREENS_GAME_HK_SHIFT => hk_shift(c),
        EE_SCREENS_OP_CH_MOUSE_INSIDE => ch_mouse_inside(c, form),
        EE_SCREENS_GAME_CL_UNPAUSE => {
            cl_unpause(c);
            0
        }
        EE_SCREENS_GAME_MG_CLEAR_GATE_GHOSTS => {
            mg_clear_gate_ghosts(c, form, sim_world);
            0
        }
        EE_SCREENS_GAME_MG_SET_UI_STATE => {
            mg_set_ui_state(c, form, a as i32, sim_world);
            0
        }
        EE_SCREENS_GAME_MG_POINTER => {
            mg_pointer(c, a as i32);
            0
        }
        EE_SCREENS_GAME_MG_SHOW_DIALOG => mg_show_dialog(c),
        EE_SCREENS_GAME_MG_ENTITY_GROUP => {
            mg_entity_group(c, form, a, sim_world);
            0
        }
        EE_SCREENS_GAME_MG_SET_HIDDEN_MODE => {
            mg_set_hidden_mode(c, a);
            0
        }
        EE_SCREENS_GAME_MG_MARK_HIDDEN_MOVED => {
            mg_mark_hidden_moved(c, sim_world);
            0
        }
        EE_SCREENS_GAME_MG_SET_CAMERA_MODE => {
            mg_set_camera_mode(c, a, sim_world, world_cell);
            0
        }
        EE_SCREENS_GAME_MG_ZOOM_STYLE => {
            mg_zoom_style(c, world_cell);
            0
        }
        EE_SCREENS_GAME_PGS_SET_PAGE => {
            pgs_set_page(c, a as i32);
            0
        }
        EE_SCREENS_GAME_PGS_PROTOCOL => {
            pgs_protocol(c);
            0
        }
        EE_SCREENS_GAME_PGS_SCI_DELETE => {
            pgs_sci_delete(c);
            0
        }
        EE_SCREENS_GAME_PGS_SAVE => {
            pgs_save(c);
            0
        }
        EE_SCREENS_GAME_PDCS_PAUSE => {
            pause(c);
            0
        }
        EE_SCREENS_GAME_SINGLE => {
            c.sc_game_state_multiplayer(op == EE_SCREENS_GAME_MULTI);
            0
        }
        EE_SCREENS_GAME_MULTI => {
            c.sc_game_state_multiplayer(op == EE_SCREENS_GAME_MULTI);
            0
        }
        EE_SCREENS_GAME_DELETE_WON => 0,
        EE_SCREENS_GAME_LE_PLAYER_INFO => {
            le_player_info(c, PlayerInformation { field: a, slot: b, value: cc as i32 });
            0
        }
        EE_SCREENS_GAME_LE_SEND_OPTION => {
            le_send_option(c, a as i32, b as i32);
            0
        }
        EE_SCREENS_GAME_LE_START_LOADING => {
            le_start_loading(c, a as u8, b as i32);
            0
        }
        EE_SCREENS_OP_RESIZE_MENU => {
            resize_menu(c, sim_world);
            0
        }
        EE_SCREENS_OP_SRAND_TIME => {
            srand_time(c);
            0
        }
        EE_SCREENS_OP_RAND => random(c),
        EE_SCREENS_GAME_UI_MUSIC_VOLUME => {
            ui_music_volume(c, f32::from_bits(a));
            0
        }
        EE_SCREENS_GAME_MUSIC_START => {
            music_start(c);
            0
        }
        EE_SCREENS_GAME_MUSIC_STOP => {
            music_stop(c);
            0
        }
        EE_SCREENS_GAME_MOUSE_SENSITIVITY => {
            mouse_sensitivity(c, f32::from_bits(a));
            0
        }
        EE_SCREENS_GAME_LEFT_HANDED => {
            left_handed(c, a != 0);
            0
        }
        EE_SCREENS_GAME_PAUSE => {
            pause(c);
            0
        }
        EE_SCREENS_GAME_MIP_FILTER => {
            mip_filter(c, a);
            0
        }
        EE_SCREENS_GAME_TEXTURE_RESOLUTION => {
            texture_resolution(c, a as i32);
            0
        }
        EE_SCREENS_GAME_AMBIENT => {
            ambient(c, a != 0);
            0
        }
        EE_SCREENS_GAME_SAVE => save_preferences(c),
        EE_SCREENS_GAME_SCREEN_COUNT => screen_count(c, a),
        EE_SCREENS_GAME_EXTERNAL_LOBBY => {
            c.rc_external_lobby();
            0
        }
        EE_SCREENS_GAME_DELETE_EDITOR => {
            if let Some(manager) = c.tp_ui_manager() {
                c.rc_delete_editor(manager, sim_world);
            }
            0
        }
        EE_SCREENS_GAME_CREATE_EDITOR => {
            create_editor(c, sim_world);
            0
        }
        EE_SCREENS_GAME_START_EDITOR => {
            start_editor(c, sim_world);
            0
        }
        EE_SCREENS_GAME_FORGET_MAIN_FORM => {
            c.rc_forget_main_form();
            0
        }
        EE_SCREENS_GAME_LOBBY_END => {
            c.lobby_options_write_unlock(sim_world);
            0
        }
        EE_SCREENS_GAME_SHOW_SINGLE_PLAYER => {
            show_single_player(c, sim_world);
            0
        }
        EE_SCREENS_GAME_CAMPAIGN_ALL_OPEN => {
            c.rc_campaign_all_open(a != 0);
            0
        }
        EE_SCREENS_GAME_SAVE_SEND => {
            save_send(c, sim_world);
            0
        }
        EE_SCREENS_GAME_SAVE_POST => {
            save_post(c, sim_world);
            0
        }
        EE_SCREENS_GAME_OPEN_SAVED_MAIN_FORM => {
            open_saved_main_form(c, sim_world);
            0
        }
        EE_SCREENS_GAME_SI_BLINK_OFF => {
            si_blink_off(c);
            0
        }
        EE_SCREENS_GAME_SI_OPEN_MAP => si_open_map(c),
        EE_SCREENS_GAME_SI_OPEN_SOUND => si_open_sound(c),
        EE_SCREENS_GAME_SI_GET_SCENARIO => si_get_scenario(c),
        EE_SCREENS_GAME_SI_POST_LOAD => {
            si_post_load(c);
            0
        }
        EE_SCREENS_GAME_CAMPAIGN_UPDATE_CHECKSUM => {
            campaign_update_checksum(c, sim_world);
            0
        }
        EE_SCREENS_GAME_LE_SET_OPTION => {
            le_set_option(c, a, b as i32, sim_world);
            0
        }
        EE_SCREENS_GAME_LE_DISCONNECT => {
            le_disconnect(c);
            0
        }
        EE_SCREENS_GAME_LE_SAVE_LAST_OPTIONS => {
            le_save_last_options(c, sim_world);
            0
        }
        EE_SCREENS_GAME_LE_RULE => le_rule(c, a, b),
        EE_SCREENS_GAME_GO_REQUEST_PAUSE => {
            go_request_pause(c);
            0
        }
        EE_SCREENS_GAME_GO_BRIEFING => {
            go_briefing(c, sim_world);
            0
        }
        EE_SCREENS_GAME_GO_EXIT => {
            go_exit(c, sim_world);
            0
        }
        _ => return None,
    })
}
#[path = "game_calls_tests.rs"]
mod game;
#[path = "game_calls_more_tests.rs"]
mod more;
#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_host::game_cpp::Fake;

    fn run(f: &mut Fake, op: u32, a: u32, b: u32, cc: u32, sim_world: &mut ee_sim::World) -> Option<u32> {
        call(f, 0x10, op, a, b, cc, 0, sim_world, crate::sim_world::cell())
    }

    #[test]
    fn the_hidden_units_are_marked_along_the_world_list() {
        let sim_world = &mut ee_sim::World::new();
        let mut f = Fake::default();
        f.answer("sc_units_first", &[1]).answer("sc_unit_next", &[2, 3, 0]);
        f.answer("sc_unit_complex", &[0x11, 0, 0x13]).answer("sc_complex_can_be_hidden", &[1, 0]);
        assert_eq!(run(&mut f, EE_SCREENS_GAME_MG_MARK_HIDDEN_MOVED, 0, 0, 0, sim_world), Some(0));
        assert_eq!(
            f.calls(),
            "sc_units_first()\nsc_unit_complex(1)\nsc_complex_can_be_hidden(17)\nsc_complex_mark_moved(17)\n\
             sc_unit_next(1)\nsc_unit_complex(2)\nsc_unit_next(2)\nsc_unit_complex(3)\nsc_complex_can_be_hidden(19)\n\
             sc_unit_next(3)"
        );
    }

    #[test]
    fn the_retired_service_is_inert_and_sends_keep_their_signs() {
        let sim_world = &mut ee_sim::World::new();
        let mut f = Fake::default();
        assert_eq!(run(&mut f, EE_SCREENS_GAME_DELETE_WON, 0, 0, 0, sim_world), Some(0));
        assert!(f.calls().is_empty());
        run(&mut f, EE_SCREENS_GAME_LE_PLAYER_INFO, 1, 2, u32::MAX, sim_world);
        run(&mut f, EE_SCREENS_GAME_LE_START_LOADING, 0x101, 7, 0, sim_world);
        run(&mut f, EE_SCREENS_GAME_MULTI, 0, 0, 0, sim_world);
        assert_eq!(
            f.calls(),
            "sc_send_player_information(PlayerInformation { field: 1, slot: 2, value: -1 })\n\
             sc_send_start_loading(1, 7)\nsc_game_state_multiplayer(true)"
        );
    }

    #[test]
    fn the_rest_are_one_call_each() {
        let sim_world = &mut ee_sim::World::new();
        for op in [
            EE_SCREENS_GAME_HK_SHIFT,
            EE_SCREENS_OP_CH_MOUSE_INSIDE,
            EE_SCREENS_GAME_CL_UNPAUSE,
            EE_SCREENS_GAME_MG_CLEAR_GATE_GHOSTS,
            EE_SCREENS_GAME_MG_SET_UI_STATE,
            EE_SCREENS_GAME_MG_POINTER,
            EE_SCREENS_GAME_MG_SHOW_DIALOG,
            EE_SCREENS_GAME_MG_ENTITY_GROUP,
            EE_SCREENS_GAME_MG_SET_HIDDEN_MODE,
            EE_SCREENS_GAME_MG_SET_CAMERA_MODE,
            EE_SCREENS_GAME_MG_ZOOM_STYLE,
            EE_SCREENS_GAME_PGS_SET_PAGE,
            EE_SCREENS_GAME_PGS_PROTOCOL,
            EE_SCREENS_GAME_PGS_SCI_DELETE,
            EE_SCREENS_GAME_PGS_SAVE,
            EE_SCREENS_GAME_PDCS_PAUSE,
            EE_SCREENS_GAME_SINGLE,
            EE_SCREENS_GAME_LE_SEND_OPTION,
        ] {
            let mut f = Fake::default();
            assert!(run(&mut f, op, 1, 2, 3, sim_world).is_some(), "{op}");
            assert!(!f.log.is_empty(), "{op}");
        }
        assert_eq!(run(&mut Fake::default(), 0xffff_fff0, 0, 0, 0, sim_world), None);
    }

    #[test]
    fn cancel_scenario_balances_the_pending_pause_without_overriding_a_user_pause() {
        let sim_world = &mut ee_sim::World::new();
        let mut f = Fake::default();
        run(&mut f, EE_SCREENS_GAME_OPEN_SAVED_MAIN_FORM, 0, 0, 0, sim_world);
        assert_eq!(f.calls(), "mf_user_paused()\nworld_pause(false)\nrc_open_saved_main_form()");
        let mut f = Fake::default();
        f.answer("mf_user_paused", &[1]);
        run(&mut f, EE_SCREENS_GAME_OPEN_SAVED_MAIN_FORM, 0, 0, 0, sim_world);
        assert_eq!(f.calls(), "mf_user_paused()\nrc_open_saved_main_form()");
    }

    #[test]
    fn editor_actions_use_the_registered_manager_for_both_form_and_posted_events() {
        let sim_world = &mut ee_sim::World::new();
        let mut f = Fake::default();
        f.answer("tp_ui_manager", &[0x40, 0x40]);
        call(&mut f, 0x10, EE_SCREENS_GAME_CREATE_EDITOR, 0, 0, 0, 0, sim_world, crate::sim_world::cell());
        call(&mut f, 0, EE_SCREENS_GAME_START_EDITOR, 0, 0, 0, 0, sim_world, crate::sim_world::cell());
        assert_eq!(
            f.calls(),
            "tp_ui_manager()\nrc_create_editor(ManagerKey(64))\ntp_ui_manager()\nrc_start_editor(ManagerKey(64))"
        );
        let mut f = Fake::default();
        f.answer("rc_display_rasterizers", &[2, 2]).answer("rc_display_screens", &[3]);
        assert_eq!(run(&mut f, EE_SCREENS_GAME_SCREEN_COUNT, 1, 0, 0, sim_world), Some(3));
        assert_eq!(run(&mut f, EE_SCREENS_GAME_SCREEN_COUNT, 2, 0, 0, sim_world), Some(0));
        let mut f = Fake::default();
        run(&mut f, EE_SCREENS_GAME_LE_SET_OPTION, 3, u32::MAX, 0, sim_world);
        assert_eq!(f.calls(), "lobby_set_option(3, -1)");
        for op in [
            EE_SCREENS_OP_RESIZE_MENU,
            EE_SCREENS_OP_SRAND_TIME,
            EE_SCREENS_OP_RAND,
            EE_SCREENS_GAME_UI_MUSIC_VOLUME,
            EE_SCREENS_GAME_MUSIC_START,
            EE_SCREENS_GAME_MUSIC_STOP,
            EE_SCREENS_GAME_MOUSE_SENSITIVITY,
            EE_SCREENS_GAME_LEFT_HANDED,
            EE_SCREENS_GAME_PAUSE,
            EE_SCREENS_GAME_MIP_FILTER,
            EE_SCREENS_GAME_TEXTURE_RESOLUTION,
            EE_SCREENS_GAME_AMBIENT,
            EE_SCREENS_GAME_SAVE,
            EE_SCREENS_GAME_EXTERNAL_LOBBY,
            EE_SCREENS_GAME_FORGET_MAIN_FORM,
            EE_SCREENS_GAME_LOBBY_END,
            EE_SCREENS_GAME_SHOW_SINGLE_PLAYER,
            EE_SCREENS_GAME_CAMPAIGN_ALL_OPEN,
            EE_SCREENS_GAME_SAVE_SEND,
            EE_SCREENS_GAME_SAVE_POST,
            EE_SCREENS_GAME_SI_BLINK_OFF,
            EE_SCREENS_GAME_SI_OPEN_MAP,
            EE_SCREENS_GAME_SI_OPEN_SOUND,
            EE_SCREENS_GAME_SI_GET_SCENARIO,
            EE_SCREENS_GAME_SI_POST_LOAD,
            EE_SCREENS_GAME_CAMPAIGN_UPDATE_CHECKSUM,
            EE_SCREENS_GAME_LE_DISCONNECT,
            EE_SCREENS_GAME_LE_SAVE_LAST_OPTIONS,
            EE_SCREENS_GAME_LE_RULE,
            EE_SCREENS_GAME_GO_REQUEST_PAUSE,
            EE_SCREENS_GAME_GO_BRIEFING,
            EE_SCREENS_GAME_GO_EXIT,
            EE_SCREENS_GAME_DELETE_EDITOR,
        ] {
            let mut f = Fake::default();
            assert!(run(&mut f, op, 1, 2, 3, sim_world).is_some(), "{op}");
            assert!(!f.log.is_empty(), "{op}");
        }
    }
}
