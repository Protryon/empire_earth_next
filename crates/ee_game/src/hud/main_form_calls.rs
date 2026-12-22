//! The main game form's live host ([`FormHost`], [`StatusHost`], [`MouseHost`]) over the form's call record and the
//! one-statement shims of [`Cpp`] (`game_cpp.rs`).

use crate::hud::hud_direct::FormCallHead;
use crate::hud::hud_sends;
use crate::hud::hud_views::{self, Targets};
use crate::hud::main_form::*;
use crate::hud::main_form_fields::EeScreensMainFormFields;
use crate::hud::main_game::EE_SCREENS_MG_PAUSE;
use crate::hud::statistics::STATISTICS_PANEL;
use crate::iced_ui::hud_model;
use crate::input::mouse_modes::*;
use crate::sim_world::WorldScope;
use crate::ui_host::game_cpp::{Cpp, EeScreensShimLongOut as OutL, EeScreensShimULongOut as OutUL};
use crate::ui_runtime::game_event::EventKey;
use crate::ui_runtime::{ui_objects, world_form, world_stack};
use ee_audio::sound::managerobj::current as sound_manager;
use ee_sim::World;

/// One call on the form: its record (the form, the picked unit, the held text, the dialog message) and the shims.
pub(crate) struct Host<'a, 'scope, C: Cpp> {
    pub(crate) c: &'a mut C,
    pub(crate) rec: &'a mut FormCallHead<'scope>,
}

impl<'scope, C: Cpp> Host<'_, 'scope, C> {
    fn form(&self) -> usize {
        self.rec.o.mForm
    }
    /// A read of the form's record; the default for a form that is gone.
    fn read<R: Default>(&mut self, read: impl FnOnce(&EeScreensMainFormFields) -> R) -> R {
        self.rec.with_fields(|fields| read(fields)).unwrap_or_default()
    }
    fn write(&mut self, write: impl FnOnce(&mut EeScreensMainFormFields)) {
        self.rec.with_fields(write);
    }
    fn view<R>(&self, world: &mut World, view: impl FnOnce(&WorldScope) -> R) -> R {
        view(&WorldScope::borrowed(world, self.rec.owner))
    }
    fn targets<'b>(&'b self, world: &'b World) -> Targets<'b, 'scope> {
        Targets { call: self.rec, world }
    }
    /// The placement previews and the ghosts belong to a running session. A stale form leaves another's alone.
    fn has_session(&self) -> bool {
        self.rec.session.is_some()
    }
    fn post_event(&mut self, event: Option<EventKey>) {
        if let Some(event) = event {
            self.c.post_event(event);
            self.c.event_dereference(event);
        }
    }
    fn camera(&self, world: &mut World, act: impl FnOnce(&mut crate::gamecpp::camera_io::CameraIoHost, &mut World)) {
        if let Some(owner) = self.rec.owner.filter(|_| self.has_session()) {
            let mut camera = crate::gamecpp::camera_io::CameraIoHost::new(world.shared.clone(), owner, &owner.camera);
            act(&mut camera, world);
        }
    }
    #[cfg(not(test))]
    fn cancel_drags(&self) {
        crate::ui_host::ui14a_direct::cancel_selection();
        crate::ui_host::ui14a_direct::cancel_command();
    }
    #[cfg(test)]
    fn cancel_drags(&self) {}
}

impl<C: Cpp> StatusHost for Host<'_, '_, C> {
    fn wonder_countdowns(&mut self, world: &mut World) -> Vec<(i64, u32)> {
        self.rec.owner.map(|owner| crate::civilization::wonder_countdowns(owner, world)).unwrap_or_default()
    }
}

impl<C: Cpp> FormHost for Host<'_, '_, C> {
    // ---- the held text and the labels

    fn set_text(&mut self, text: &[u8]) {
        self.rec.text.assign_bytes(text);
    }
    fn text(&mut self) -> Vec<u8> {
        self.rec.text.bytes().to_vec()
    }
    fn hold_string(&mut self, id: i64) {
        crate::hud::hud_direct::hold_string(self.rec, id);
    }
    fn hold_game_time(&mut self) {
        self.c.mf_text_time(self.rec);
    }
    fn hold_wonder_countdown(&mut self, winner: i64, seconds: u32, world: &mut World) {
        self.c.mf_wonder_format();
        self.c.mf_wonder_print(self.rec, winner, seconds.into(), world);
    }
    fn hold_epoch_title(&mut self, world: &mut World) {
        self.c.mf_text_epoch_title(self.rec, world);
    }
    fn label_number(&mut self, label: u32) -> i32 {
        hud_model::resource_count(label)
    }
    fn set_label_number(&mut self, label: u32, value: i32) {
        hud_model::record_label(label, value.to_string().as_bytes());
    }
    fn label_differs(&mut self, label: u32) -> bool {
        hud_model::label_changed(label, self.rec.text.bytes())
    }
    fn show_text(&mut self, label: u32) {
        hud_model::record_label(label, self.rec.text.bytes());
    }
    fn show_title(&mut self) {
        self.show_text(EE_SCREENS_MF_CTL_TITLE);
    }
    fn color_label(&mut self, label: u32, player: i64, world: &mut World) {
        self.c.mf_label_player_color(self.rec, label.into(), player, world);
    }
    fn color_lag_icon(&mut self, icon: u32, index: i64, world: &mut World) {
        self.c.mf_lag_color(self.rec, icon.into(), index, world);
    }
    fn set_shown(&mut self, control: u32, shown: bool) {
        hud_model::record_visible(control, shown);
    }

    // ---- the local player and the selection

    fn has_player(&mut self, world: &mut World) -> bool {
        self.view(world, hud_views::has_player)
    }
    fn resource(&mut self, resource: i64, world: &mut World) -> i32 {
        self.view(world, |t| hud_views::resource(t, resource))
    }
    fn population(&mut self, world: &mut World) -> i32 {
        self.c.mf_population(world) as i32
    }
    fn population_limit(&mut self, world: &mut World) -> i32 {
        self.c.mf_population_limit(self.rec, world) as i32
    }
    fn game_result(&mut self, world: &mut World) -> i32 {
        self.view(world, hud_views::game_result)
    }
    fn has_technologies(&mut self, world: &mut World) -> bool {
        self.c.mf_has_techs(world)
    }
    fn selected_count(&mut self, world: &mut World) -> u32 {
        self.c.mf_selected_count(world) as u32
    }

    // ---- the form's record

    fn elapsed(&mut self) -> u32 {
        self.read(|r| r.mElapsed)
    }
    fn set_elapsed(&mut self, ticks: u32) {
        self.write(|r| r.mElapsed = ticks);
    }
    fn refresh_group_wanted(&mut self) -> bool {
        self.read(|r| r.mRefreshGroup)
    }
    fn set_refresh_group_wanted(&mut self, wanted: bool) {
        self.write(|r| r.mRefreshGroup = wanted);
    }
    fn refresh_main_form(&mut self) {
        crate::hud::main_form_fields::with_fields(ui_objects::main_game_word(), |r| r.mRefreshGroup = true);
    }
    fn ui_state(&mut self) -> i64 {
        self.read(|r| r.mUIState).into()
    }
    fn set_ui_state_field(&mut self, state: i64) {
        self.write(|r| r.mUIState = state as i32);
    }
    fn clock_mode(&mut self) -> i32 {
        hud_model::clock_mode(None) as i32
    }
    fn set_clock_mode(&mut self, mode: u32) {
        hud_model::clock_mode(Some(mode));
    }
    fn cursor_locked(&mut self) -> bool {
        self.read(|r| r.mIsCursorLocked)
    }
    fn set_cursor_locked(&mut self, locked: bool) {
        self.write(|r| r.mIsCursorLocked = locked);
    }
    fn info_blinking(&mut self) -> bool {
        self.read(|r| r.mInfoBlinking)
    }
    fn set_info_blinking(&mut self, blinking: bool) {
        self.write(|r| r.mInfoBlinking = blinking);
    }
    fn button_blinking(&mut self) -> bool {
        self.read(|r| r.mIsButtonBlinking)
    }
    fn set_button_blinking(&mut self, blinking: bool) {
        self.write(|r| r.mIsButtonBlinking = blinking);
    }
    fn set_tooltip_shadow(&mut self, shadow: bool) {
        self.c.mf_set_tooltip_shadow(self.rec, shadow);
    }
    fn entity_group(&mut self) -> Option<i64> {
        self.read(|r| r.mEntityGroupSet.then_some(i64::from(r.mEntityGroup)))
    }
    fn set_entity_group_field(&mut self, group: i64) {
        self.write(|r| {
            r.mEntityGroupSet = true;
            r.mEntityGroup = group as i32;
        });
    }
    fn clear_entity_group(&mut self) {
        self.write(|r| r.mEntityGroup = 0);
    }
    fn clear_entity_group_set(&mut self) {
        self.write(|r| r.mEntityGroupSet = false);
    }
    fn set_current_group(&mut self, group: u32) {
        self.write(|r| r.mCurrentGroup = group);
    }
    fn set_media_id(&mut self, media: i32) {
        self.write(|r| r.mMediaID = media);
    }
    fn set_b5f0(&mut self, value: bool) {
        self.write(|r| r.mB5F0 = value);
    }
    fn hot_key_mode(&mut self) -> u32 {
        self.read(|r| r.mHotKeyMode)
    }
    fn set_hot_key_mode_field(&mut self, mode: u32) {
        self.write(|r| r.mHotKeyMode = mode);
    }
    fn set_mouse_mode(&mut self, state: usize, mode: MouseMode) {
        self.write(|r| r.mMouseModes[state] = mode);
    }
    fn set_keyboard_mode(&mut self, state: usize, mode: KeyboardMode) {
        self.write(|r| r.mKeyboardModes[state] = mode);
    }
    fn set_build_technology(&mut self, technology: i64) {
        self.c.mf_set_build_tech(self.rec, technology);
    }

    // ---- the frame

    fn poll(&mut self) -> u32 {
        self.c.mf_poll(self.rec) as u32
    }
    fn base_copy_data(&mut self) -> i64 {
        0
    }
    fn mouse_captured(&mut self) -> bool {
        hud_model::world_capture()
    }
    fn scroll_at_edges(&mut self, world: &mut World) {
        self.c.mf_scroll(self.rec, world);
    }
    fn update_cursor(&mut self, world: &mut World) {
        self.c.mf_update_cursor(self.rec, world);
    }
    fn is_current(&mut self) -> bool {
        world_form::FormKey::word(world_stack::current_key()) == self.form()
    }
    fn is_visible(&mut self) -> bool {
        world_stack::is_visible(world_form::FormKey::from_word(self.form()))
    }
    fn redraw_controls(&mut self) {
        crate::frame::request_redraw();
    }
    fn redraw_all(&mut self) {
        crate::frame::request_redraw();
    }
    fn force_ui_update(&mut self) {
        world_stack::request_input_update();
    }
    fn update_jit(&mut self) {
        ui_objects::UiSignal::RefreshGroup.post();
    }

    // ---- the panel groups. Chat, diplomacy, options and civilization panels have none of these calls.

    fn reset_group(&mut self, _: &mut World) {
        if self.c.mf_current_group(self.rec) == 0 {
            self.c.mf_group_reset(self.rec);
        }
    }
    fn refresh_group(&mut self, world: &mut World) {
        match self.c.mf_current_group(self.rec) {
            0 => self.c.mf_group_refresh(self.rec, world),
            STATISTICS_PANEL => self.c.refresh_statistics(world),
            _ => {}
        }
    }
    fn group_wants_refresh(&mut self, world: &mut World) -> bool {
        self.c.mf_current_group(self.rec) == 0 && self.c.mf_group_wants_refresh(self.rec, world)
    }
    fn select_group(&mut self, world: &mut World) {
        if self.c.mf_current_group(self.rec) == STATISTICS_PANEL {
            self.c.select_statistics(world);
        }
    }
    fn open_main_group(&mut self, world: &mut World) {
        self.c.mf_main_group_open(self.rec, world);
    }
    fn clear_main_group_kind(&mut self) {
        self.c.mf_main_group_clear_l20(self.rec);
    }

    // ---- the previews

    fn pick_under_mouse(&mut self, world: &mut World) -> Picked {
        if self.c.mf_pick(self.rec, world) == 0 {
            Picked::Nothing
        } else if self.c.mf_picked_is_wall(self.rec, world) {
            Picked::Wall
        } else {
            Picked::Unit
        }
    }
    fn picked_tile(&mut self, world: &mut World) -> [i64; 2] {
        [self.c.mf_picked_tile_x(self.rec, world), self.c.mf_picked_tile_y(self.rec, world)]
    }
    fn release_picked(&mut self, world: &mut World) {
        self.c.mf_picked_dereference(self.rec, world);
        self.c.mf_picked_clear(self.rec);
    }
    fn mouse_tile(&mut self, world: &mut World) -> [i64; 2] {
        let (mut x, mut y) = (0, 0);
        self.c.mouse_tile(OutL::of(&mut x), OutL::of(&mut y), world);
        [x.into(), y.into()]
    }
    fn gate_direction(&mut self) -> i64 {
        self.c.mf_gate_direction(self.rec)
    }
    fn set_gate_direction(&mut self, direction: i64) {
        self.c.mf_set_gate_direction(self.rec, direction);
    }
    fn find_gate_wall(&mut self, tile: [i64; 2], direction: i64, world: &mut World) -> Option<i64> {
        self.c.mf_tile_x(tile[0]);
        self.c.mf_tile_y(tile[1]);
        let mut direction = direction as i32;
        let owner = self.rec.owner.expect("main form session");
        self.c.mf_find_gate_wall(OutL::of(&mut direction), world, owner).then_some(direction.into())
    }
    fn preview_gate_at_mouse(&mut self, direction: i64, world: &mut World) -> i64 {
        if !self.has_session() {
            return direction;
        }
        let mut direction = direction as i32;
        self.c.mf_form_gate_create_ghost(self.rec, world);
        self.c.gate_preview_at_mouse(self.rec, OutL::of(&mut direction), world);
        direction.into()
    }
    fn lock_ghosts(&mut self) {
        if let (true, Some(owner)) = (self.has_session(), self.rec.owner) {
            owner.ghost_section.enter();
        }
    }
    fn unlock_ghosts(&mut self) {
        if let (true, Some(owner)) = (self.has_session(), self.rec.owner) {
            owner.ghost_section.leave();
        }
    }
    fn clear_ghosts(&mut self, world: &mut World) {
        if self.has_session() {
            self.c.mf_clear_ghosts(self.rec, world);
        }
    }
    fn wall_state(&mut self) -> i64 {
        self.c.mf_wall_state(self.rec)
    }
    fn wall_start(&mut self) -> [f32; 2] {
        [self.c.mf_wall_start_x(self.rec), self.c.mf_wall_start_y(self.rec)]
    }
    fn preview_wall(&mut self, tiles: &[[i32; 2]], world: &mut World) {
        self.c.mf_tiles_clear();
        for &[x, y] in tiles {
            self.c.mf_tile_x(x.into());
            self.c.mf_tile_y(y.into());
            self.c.mf_tiles_add();
        }
        if self.c.mf_has_wall(self.rec) {
            self.c.mf_preview_wall_call(self.rec, world);
        } else {
            self.c.mf_preview_wall_form(self.rec, world);
        }
    }
    fn preview_placement(&mut self, world: &mut World) {
        if self.has_session() {
            self.c.mf_preview_placement_mouse(self.rec, world);
        }
    }

    // ---- the game's state

    fn victory_enabled(&mut self, world: &mut World) -> bool {
        self.view(world, hud_views::victory_enabled)
    }
    fn in_cinematic(&mut self, world: &mut World) -> bool {
        hud_views::in_cinematic(world)
    }
    fn frames_per_second(&mut self) -> f32 {
        self.c.mf_fps(self.rec)
    }
    fn has_communications(&mut self) -> bool {
        self.c.gv_comms()
    }
    fn game_paused(&mut self) -> bool {
        self.c.mf_comms_paused()
    }
    fn user_paused(&mut self, world: &mut World) -> bool {
        self.c.mf_user_paused(world)
    }
    fn is_server(&mut self) -> bool {
        self.c.gv_is_server()
    }
    fn unpause(&mut self) {
        let server = self.c.server_dynamic();
        self.c.server_unpause(server);
        self.c.post_pause_information(false);
    }
    fn has_teams(&mut self, world: &mut World) -> bool {
        self.rec.owner.is_some() && World::has_teams(world)
    }
    fn lag_status(&mut self, world: &mut World) -> u16 {
        self.c.mf_lag_status(world) as u16
    }
    fn has_instructions(&mut self, world: &mut World) -> bool {
        self.c.mf_has_instructions(world)
    }
    #[cfg(not(test))]
    fn log_entries(&mut self) -> u32 {
        crate::menu::chat_log_ffi::ee_screens_chat_log_count() as u32
    }
    /// (the log's list is absent from a test build)
    #[cfg(test)]
    fn log_entries(&mut self) -> u32 {
        0
    }
    fn show_result(&mut self, victory: bool, world: &mut World) {
        self.c.mf_pause_text(self.rec, victory.into(), world);
    }

    // ---- the sound manager

    fn set_muted(&mut self, muted: bool) {
        if let Some(m) = sound_manager() {
            m.set_muted(muted);
        }
    }
    fn muted(&mut self) -> bool {
        sound_manager().and_then(|m| m.muted()).unwrap_or(false)
    }
    fn set_sound_latency(&mut self, milliseconds: u32) {
        if let Some(m) = sound_manager() {
            let _ = m.set_latency(milliseconds);
        }
    }
    fn apply_master_volume(&mut self) {
        self.c.mf_master_volume();
    }
    fn play_sound(&mut self, sound: i64) {
        self.c.mf_play_sound(sound);
    }
    fn play_time(&mut self, sample: u32) -> i32 {
        sound_manager().and_then(|m| m.total_play_time(sample)).unwrap_or(-1)
    }

    // ---- the dialog message

    fn has_message_text(&mut self) -> bool {
        self.form() != 0 && hud_model::has_control(EE_SCREENS_MF_CTL_DIALOG_MESSAGE)
    }
    fn show_message_text(&mut self) {
        self.c.mf_info_set_text(self.rec);
        hud_model::record_visible(EE_SCREENS_MF_CTL_DIALOG_MESSAGE, true);
    }
    fn has_message_portrait(&mut self) -> bool {
        self.form() != 0 && hud_model::has_control(EE_SCREENS_MF_CTL_DIALOG_PORTRAIT)
    }
    fn message_has_button(&mut self, world: &mut World) -> bool {
        self.c.mf_info_has_button(self.rec, world)
    }
    fn show_message_portrait(&mut self, world: &mut World) {
        hud_model::record_dialog_portrait(self.c.mf_info_portrait_id(self.rec, world));
    }
    fn load_message_sound(&mut self) -> MessageSound {
        let mut sound = MessageSound { sample: 0, length: 0 };
        self.c.mf_info_load_sound(self.rec, OutUL::of(&mut sound.sample), OutUL::of(&mut sound.length));
        sound
    }
    fn message_duration(&mut self) -> u32 {
        self.c.mf_info_duration(self.rec) as u32
    }
    fn scroll_message(&mut self, time: u32, delay: u32) {
        hud_model::dialog::start(time, delay);
    }
    fn message_bottom_and_top(&mut self) -> [f32; 2] {
        let [_, top, _, bottom] = hud_model::dialog::rect();
        [bottom, top]
    }
    fn message_shown(&mut self) -> bool {
        hud_model::dialog::shown()
    }
    fn stop_message(&mut self) {
        hud_model::dialog::stop();
    }
    fn pause_message(&mut self, paused: bool) {
        hud_model::dialog::set_paused(paused);
    }
    fn move_chat(&mut self, top: i64, world: &mut World) {
        self.c.mf_chat_top(self.rec, top, world);
    }
    #[cfg(not(test))]
    fn set_chat_offset(&mut self, _line: u32, offset: i64) {
        hud_model::set_chat_offset(offset as i32);
    }
    #[cfg(test)]
    fn set_chat_offset(&mut self, _line: u32, _offset: i64) {}
    fn hide_messages(&mut self, world: &mut World) {
        self.c.mf_hide_messages(self.rec, world);
    }
    fn post_show_dialog(&mut self) {
        self.c.sc_mg_show_dialog();
    }

    // ---- the construction

    fn create_group(&mut self, index: i64) {
        self.c.mf_create_group(self.rec, index);
    }
    fn create_unit_hack(&mut self, world: &mut World) {
        self.c.mf_new_unit_hack(self.rec, world);
    }
    fn fill_unit_hack(&mut self) {
        self.c.mf_fill_hack(self.rec);
    }
    fn start_poll(&mut self, milliseconds: u32) {
        self.c.mf_poll_new(self.rec, milliseconds);
        self.c.mf_poll_start(self.rec);
    }
    fn game_size(&mut self) -> [u32; 2] {
        [self.c.game_size_width() as u32, self.c.game_size_height() as u32]
    }
    fn window_size(&mut self) -> [u32; 2] {
        [self.c.game_window_width() as u32, self.c.game_window_height() as u32]
    }
    fn create_scroll(&mut self, edges: [f32; 4]) {
        self.c.mf_scroll_new(self.rec);
        self.set_scroll_edges(edges);
    }
    fn set_scroll_edges(&mut self, [left, top, right, bottom]: [f32; 4]) {
        self.c.mf_scroll_set_edges(self.rec, left, top, right, bottom);
    }
    fn create_action(&mut self, action: FormAction) {
        match action {
            FormAction::MouseClick => self.c.mf_mouse_click_new(self.rec),
            FormAction::Lasso => self.c.mf_lasso_new(self.rec),
            FormAction::Build => self.c.mf_build_new(self.rec),
            FormAction::Calamity => self.c.mf_calamity_new(self.rec),
        }
    }
    fn add_hot_key(&mut self, key: &FormHotKey) {
        let events =
            key.events.map(|code| if code == EE_SCREENS_MF_NO_EVENT { None } else { self.c.screen_event_new(code) });
        let [m1, m2, m3] = key.modifiers.map(u32::from);
        // (every one of the form's own keys is in the first group)
        self.c.mf_add_hot_key(self.rec, key.key.into(), m1, m2, m3, events, 0, key.always);
    }
    #[cfg_attr(test, allow(unused_variables))]
    fn enable_hot_keys(&mut self, group: usize, enabled: bool) {
        #[cfg(not(test))]
        crate::input::hud_shortcuts::live::Shortcuts::for_owner(self.form()).enable(group, enabled);
    }
    fn enable_entity_group(&mut self, group: i64, enabled: bool) {
        hud_model::record_group(group as u32, enabled);
    }
    fn show_background(&mut self, id: u32, shown: bool) {
        hud_model::record_background(id, shown);
    }
    fn refresh_saved_group(&mut self, control: u32, world: &mut World) {
        crate::menu::shells_saved::refresh(self.c, control, false, hud_model::record_saved_group, world);
    }
    fn update_icon_bar(&mut self, world: &mut World) {
        self.c.hud_icon_bar_update(world);
    }

    // ---- the build, gate, wall and calamity modes

    fn hold_node(&mut self, technology: i64, world: &mut World) -> bool {
        self.c.mf_node_load(self.rec, technology, world);
        self.c.mf_has_node(self.rec)
    }
    fn node_has_class(&mut self, world: &mut World) -> bool {
        self.c.mf_has_node(self.rec) && self.c.mf_node_class_exists(self.rec, world)
    }
    fn node_calamity(&mut self, world: &mut World) -> i32 {
        self.c.mf_node_calamity(self.rec, world) as i32
    }
    fn hold_unit(&mut self, unit: i64, world: &mut World) -> HeldUnit {
        self.c.mf_unit_load(self.rec, unit as u32, world);
        let unit = self.c.mf_unit(self.rec, world);
        if unit == 0 {
            HeldUnit::Missing
        } else if self.c.unit_has_complex(unit, world) {
            HeldUnit::Complex
        } else {
            HeldUnit::Simple
        }
    }
    fn can_produce(&mut self, technology: i64, world: &mut World) -> bool {
        self.c.mf_can_produce(self.rec, technology, world) != 0
    }
    fn log_held_text(&mut self) {
        self.c.mf_chat_log_error(self.rec);
    }
    fn ghost_of_node(&mut self, world: &mut World) {
        if self.has_session() {
            self.c.mf_ghost_of_node(self.rec, world);
        }
    }
    fn ghost_of_calamity(&mut self, world: &mut World) {
        if self.has_session() {
            self.c.mf_ghost_of_calamity(self.rec, world);
        }
    }
    fn begin_gate(&mut self, technology: i64, world: &mut World) {
        self.c.mf_gate_set_technology(self.rec, technology as i32);
        self.c.mf_gate_wall_type_from_node(self.rec, world);
        self.c.mf_gate_class_from_node(self.rec, world);
        self.c.mf_gate_initialize(self.rec, world);
    }
    fn begin_wall(&mut self, technology: i64, world: &mut World) {
        self.c.mf_wall_set_technology(self.rec, technology as i32);
        self.c.mf_wall_initialize(self.rec, world);
    }
    fn end_gate(&mut self, world: &mut World) {
        self.c.mf_gate_terminate(self.rec, world);
    }
    fn end_wall(&mut self, world: &mut World) {
        self.c.mf_wall_terminate(self.rec, world);
    }
    fn hold_caster(&mut self, world: &mut World) -> bool {
        if self.c.selected_count(world) != 0 {
            self.c.mf_caster_first(self.rec, world);
        } else {
            self.c.mf_caster_clear(self.rec);
        }
        self.c.mf_has_caster(self.rec)
    }
    fn hold_calamity(&mut self, calamity: i32, world: &mut World) -> bool {
        self.c.mf_calamity_load(self.rec, calamity.into(), world);
        self.c.mf_has_calamity(self.rec)
    }
    fn set_calamity(&mut self, technology: i64, world: &mut World) -> i32 {
        self.c.mf_calamity_set(self.rec, technology as i32);
        self.c.mf_calamity_set_caster(self.rec, world);
        self.c.mf_calamity_target_kind(self.rec, world) as i32
    }
    fn cast_calamity(&mut self, world: &mut World) {
        self.c.mf_calamity_cast(self.rec, world);
    }

    // ---- the form opened, activated and closed

    fn base_activate(&mut self) {
        if let Some(form) = world_form::get_by_key(self.form()) {
            form.activate();
        }
    }
    fn base_deactivate(&mut self) {
        self.cancel_drags();
    }
    fn base_open(&mut self) {
        if let Some(form) = world_form::get_by_key(self.form()) {
            form.open();
        }
    }
    fn base_close(&mut self) {
        self.cancel_drags();
    }
    fn freeze_mouse(&mut self, frozen: bool) {
        self.c.sc_cam_freeze(frozen);
    }
    fn reset_mouse(&mut self, [left, top, right, bottom]: [f32; 4]) {
        self.c.mouse_shift_off();
        self.c.mouse_set_pointer(0);
        self.c.mouse_set_bounds(left, top, right, bottom);
    }
    fn place_mouse(&mut self, [x, y]: [f32; 2]) {
        self.c.mf_mouse_position(x, y);
    }
    fn post_ui_render_object(&mut self) {
        if self.c.graphics() != 0 {
            self.c.gfx_clear_render_objects();
            self.c.gfx_push_ui_render_object();
        }
    }
    fn fade_in(&mut self) {
        self.c.post_graphics_all();
        self.c.gfx_fade_in(0);
    }
    fn blink_civ_builder_button(&mut self, blinking: bool, world: &mut World) {
        self.c.civ_builder_button_blinking(blinking, world);
    }
    fn blink_briefing(&mut self, blinking: bool) {
        crate::menu::sci_calls::get(self.c);
        crate::menu::sci_calls::set_blinking(self.c, blinking);
    }
    fn hold_old_media(&mut self) -> bool {
        self.c.mf_media_old_load(self.rec);
        self.c.mf_has_media_old(self.rec)
    }
    fn player_media(&mut self, world: &mut World) -> i32 {
        self.c.mf_player_media_id(world) as i32
    }
    fn uses_carbon(&mut self, world: &mut World) -> bool {
        self.c.mf_using_carbon(world)
    }
    fn hold_media(&mut self, media: i32) -> bool {
        self.c.mf_media_get(self.rec, media.into());
        self.c.mf_has_media(self.rec)
    }
    fn load_media(&mut self) {
        self.c.mf_media_load(self.rec);
    }
    fn unload_old_media(&mut self) {
        self.c.mf_old_media_unload(self.rec);
    }
}

impl<C: Cpp> MouseHost for Host<'_, '_, C> {
    // ---- the mouse and the keys

    fn mouse_and_mode(&mut self) -> ([f32; 2], MouseMode) {
        let at = [self.c.mf_mouse_x(self.rec), self.c.mf_mouse_y(self.rec)];
        let mode = self.read(|r| {
            usize::try_from(r.mUIState).ok().and_then(|state| r.mMouseModes.get(state)).copied().unwrap_or_default()
        });
        (at, mode)
    }
    fn buttons(&mut self) -> MouseButtons {
        MouseButtons {
            left: ButtonState {
                pressed: self.c.mouse_left_just_pressed(),
                held: self.c.mouse_left_down(),
                released: self.c.mouse_left_just_unpressed(),
            },
            right: ButtonState {
                pressed: self.c.mouse_right_just_pressed(),
                held: self.c.mouse_right_down(),
                released: self.c.mouse_right_just_unpressed(),
            },
        }
    }
    fn shift(&mut self) -> i32 {
        self.c.map_shift_value()
    }
    fn key(&mut self, code: u32) -> Option<KeyState> {
        self.c
            .key_exists(code)
            .then(|| KeyState { held: self.c.key_value(code), just_pressed: self.c.key_just_pressed(code) })
    }
    fn set_pointer(&mut self, pointer: i32) {
        self.c.sc_mg_pointer(pointer);
    }
    #[cfg(not(test))]
    fn update_controls(&mut self, world: &mut World) -> i64 {
        use crate::ui_host::ui14a_direct::{update_command, update_selection};
        if !hud_model::world_capture() {
            crate::input::camera_ffi::pointer(crate::input::camera::View::Game, world);
            return 0;
        }
        let owner = self.rec.owner.or(self.rec.scope.owner);
        if hud_model::world_selection().active() {
            update_selection(owner.expect("captured selection world"), self.form(), false, world);
        } else {
            update_command(owner.expect("command session"), self.form(), None, world);
        }
        0
    }
    #[cfg(test)]
    fn update_controls(&mut self, _: &mut World) -> i64 {
        0
    }
    #[cfg_attr(test, allow(unused_variables))]
    fn update_shortcuts(&mut self, world: &mut World) -> i64 {
        #[cfg(not(test))]
        {
            use crate::input::hud_shortcuts::live::{Owner, Shortcuts};
            Owner::Hud(Shortcuts::for_owner(self.form())).dispatch(world);
        }
        0
    }

    // ---- the view and the map

    fn in_view(&mut self, [x, y]: [f32; 2]) -> bool {
        self.c.view_contains(x, y)
    }
    fn in_screen_view(&mut self, [x, y]: [f32; 2]) -> bool {
        self.c.rasterizer_view_contains(x, y)
    }
    fn in_game_view(&mut self, [x, y]: [f32; 2]) -> bool {
        self.c.md_in_game_view(self.rec, x, y)
    }
    fn point(&mut self, [x, y]: [f32; 2], world: &mut World) -> (bool, [f32; 3]) {
        self.c.md_point_reset();
        let found = self.c.md_point(self.rec, x, y, world);
        (found, [self.c.md_point_x(), self.c.md_point_y(), self.c.md_point_z()])
    }
    fn point_tile(&mut self, [x, y]: [f32; 2], world: &mut World) -> (bool, [i64; 2]) {
        let (mut tile_x, mut tile_y) = (-10000, -10000);
        let found = self.c.md_point_xy(self.rec, x, y, OutL::of(&mut tile_x), OutL::of(&mut tile_y), world);
        (found, [tile_x.into(), tile_y.into()])
    }
    fn tile_seen(&mut self, world: &mut World) -> bool {
        self.c.md_tile_seen(self.rec, world)
    }

    // ---- the picked unit

    fn pick(&mut self, [x, y]: [f32; 2], world: &mut World) -> bool {
        self.c.md_pick(self.rec, x, y, world)
    }
    fn picked_id(&mut self, world: &mut World) -> i32 {
        self.targets(world).picked_id()
    }
    fn picked_hostile_seen(&mut self, world: &mut World) -> bool {
        !self.c.picked_owned_by_current(self.rec, world)
            && self.c.picked_owner_hostile(self.rec, world)
            && self.c.picked_seen_by_current(self.rec, world)
    }
    fn picked_family(&mut self, world: &mut World) -> i64 {
        self.targets(world).picked_family()
    }
    fn picked_can_be_attacked(&mut self, world: &mut World) -> bool {
        self.c.md_can_be_attacked(self.rec, world)
    }
    fn picked_is_wall(&mut self, world: &mut World) -> bool {
        self.targets(world).picked_is_wall()
    }
    fn picked_position(&mut self, world: &mut World) -> [i64; 2] {
        self.targets(world).picked_tile()
    }
    fn picked_has_complex(&mut self, world: &mut World) -> bool {
        self.targets(world).picked_has_complex()
    }
    fn picked_built(&mut self, world: &mut World) -> bool {
        self.targets(world).picked_built()
    }
    fn picked_garrisons(&mut self, world: &mut World) -> bool {
        self.targets(world).picked_garrisons()
    }
    fn picked_has_room(&mut self, world: &mut World) -> bool {
        self.targets(world).picked_has_room()
    }
    fn picked_in_wonder_set(&mut self, world: &mut World) -> bool {
        self.c.md_in_wonder_set(self.rec, world)
    }
    fn picked_same_player(&mut self, world: &mut World) -> bool {
        self.targets(world).picked_same_player()
    }
    fn damage_factor(&mut self, family: i64, column: i64, world: &mut World) -> f32 {
        self.c.md_damage(self.rec, family, column, world)
    }

    // ---- the first selected unit

    fn hold_first(&mut self, world: &mut World) -> FirstSelected {
        self.c.mf_first_clear(self.rec);
        let found = self.c.mf_first_selected(self.rec, world);
        FirstSelected { found, present: self.c.mf_has_first(self.rec) }
    }
    fn hold_first_of_group(&mut self, world: &mut World) -> bool {
        self.c.mf_first_from_group(self.rec, world)
    }
    fn first_alive(&mut self, world: &mut World) -> bool {
        self.targets(world).first_alive()
    }
    fn first_has_complex(&mut self, world: &mut World) -> bool {
        self.targets(world).first_has_complex()
    }
    fn first_in_range(&mut self, [x, y, z]: [f32; 3], world: &mut World) -> bool {
        let distance = self.c.first_distance_squared(self.rec, x, y, z, world);
        let range = self.c.first_min_range(self.rec, world);
        distance >= range * range
    }
    fn first_can_rally(&mut self, world: &mut World) -> bool {
        self.targets(world).first_can_rally()
    }
    fn first_is_caster(&mut self, world: &mut World) -> bool {
        self.c.md_is_caster(self.rec, world)
    }
    fn can_convert(&mut self, unit: u32, in_range: bool, world: &mut World) -> ConversionCheck {
        self.c.md_in_range_set(in_range);
        let converts = self.c.md_can_convert(self.rec, unit.into(), world);
        ConversionCheck { converts, in_range: self.c.md_in_range() }
    }

    // ---- the orders

    fn send_airport(&mut self, command: AirportCommand, at: [f32; 2], target: i32, queued: bool) {
        self.c.hud_send(&hud_sends::airport(command, at, target, queued));
    }
    fn send_attack_ground(&mut self, at: [f32; 2]) {
        self.c.hud_send(&hud_sends::attack_ground(at));
    }
    fn send_load_garrison(&mut self, world: &mut World) {
        self.c.md_send_load_garrison(self.rec, world);
    }
    fn send_unload(&mut self, [x, y]: [i64; 2], world: &mut World) {
        self.c.md_send_unload(self.rec, x, y, world);
    }
    fn send_heal(&mut self, world: &mut World) {
        self.c.md_send_heal(self.rec, world);
    }
    fn send_convert(&mut self, queued: bool, world: &mut World) {
        self.c.md_send_convert(self.rec, queued, world);
    }
    fn send_rally(&mut self, [x, y]: [f32; 2], target: i32, queued: bool, world: &mut World) {
        self.c.md_send_rally(self.rec, x, y, target.into(), queued.into(), world);
    }
    fn send_flare(&mut self, tile: [i64; 2]) {
        self.c.hud_send(&hud_sends::flare(tile));
    }
    fn show_order(&mut self, [x, y]: [f32; 2], target: OrderTarget, world: &mut World) {
        match target {
            OrderTarget::Picked => self.c.md_order_at_picked(self.rec, x, y, world),
            OrderTarget::PickedComplex if self.c.md_has_picked(self.rec) => {
                self.c.md_order_at_complex(self.rec, x, y, world);
            }
            OrderTarget::Ground | OrderTarget::PickedComplex => self.c.md_order_at_none(x, y, world),
        }
    }
    fn add_event(&mut self, [x, y]: [i64; 2], message: i32, world: &mut World) {
        self.c.player_add_event(x, y, message, world);
    }

    // ---- the ghosts, the building and the calamity

    fn preview_ghosts(&mut self, world: &mut World) {
        if self.has_session() {
            self.c.md_preview(self.rec, world);
        }
    }
    fn ghost_count(&mut self, world: &mut World) -> u32 {
        self.c.ghost_count(self.rec, world)
    }
    fn ghost_can_place(&mut self, ghost: u32, world: &mut World) -> bool {
        self.c.ghost_can_place(self.rec, ghost, world)
    }
    fn ghost_type(&mut self, ghost: u32, world: &mut World) -> u32 {
        self.c.ghost_type(self.rec, ghost, world)
    }
    fn ghost_tile(&mut self, ghost: u32, world: &mut World) -> [i64; 2] {
        [self.c.ghost_tile_x(self.rec, ghost, world), self.c.ghost_tile_y(self.rec, ghost, world)]
    }
    fn build(&mut self, queued: bool, [x, y]: [f32; 2], world: &mut World) {
        self.c.build_set_queued(self.rec, queued);
        self.c.build_at(self.rec, x, y, world);
    }
    fn check_calamity(&mut self, [x, y]: [f32; 2], world: &mut World) -> i32 {
        self.c.md_calamity_check(self.rec, x, y, world) as i32
    }
    fn show_calamity_effect(&mut self, [x, y, z]: [f32; 3], world: &mut World) {
        self.c.md_calamity_effect(self.rec, x, y, z, world);
    }

    // ---- the form

    fn switch_ui_state(&mut self, state: i64, world: &mut World) {
        self.c.mf_set_ui_state(self.rec, state as i32, world);
    }
    fn cancel_placement(&mut self, world: &mut World) {
        if self.c.mf_has_wall(self.rec) {
            self.c.mf_wall_cancel(self.rec, world);
        } else {
            self.c.mf_gate_cancel(self.rec, world);
        }
    }
    fn entity_group_enabled(&mut self, group: i64) -> bool {
        self.c.md_entity_enabled(self.rec, group)
    }
    fn select_entity_group(&mut self, group: i64, world: &mut World) {
        self.c.md_set_entity_group(self.rec, group, world);
    }
    fn clear_camera_targets(&mut self, world: &mut World) {
        self.camera(world, |camera, world| camera.clear_targets(world));
    }
    fn stop_following(&mut self, world: &mut World) {
        self.camera(world, |camera, world| camera.stop_following(world));
    }
    fn update_unit_hack(&mut self, [x, y]: [f32; 2], world: &mut World) {
        self.c.hack_update(self.rec, x, y, world);
    }
    fn point_unit_hack(&mut self, [x, y]: [f32; 2]) {
        self.c.hack_point(self.rec, x, y);
    }
    fn place_unit_hack(&mut self, [x, y]: [f32; 2], world: &mut World) {
        self.c.hack_place(self.rec, x, y, world);
    }
    fn start_selection(&mut self, world: &mut World) {
        self.c.mf_start_selection(self.rec, world);
    }
    fn start_command(&mut self, world: &mut World) {
        self.c.mf_start_command(self.rec, world);
    }

    // ---- the wall and gate placements

    fn update_wall(&mut self, world: &mut World) {
        self.c.mf_wall_update(self.rec, world);
    }
    fn update_gate(&mut self, world: &mut World) {
        self.c.mf_gate_update(self.rec, world);
    }
    fn build_wall(&mut self, world: &mut World) {
        self.c.mf_wall_build(self.rec, world);
    }
    fn build_gate(&mut self, [x, y]: [f32; 2], direction: i64, world: &mut World) {
        self.c.mf_gate_build(self.rec, x, y, direction as i32, world);
    }
    fn clear_gate_ghosts(&mut self, world: &mut World) {
        self.c.md_gate_clear(self.rec, world);
    }
    fn preview_gate(&mut self, [x, y]: [f32; 2], direction: i64, world: &mut World) -> i64 {
        if !self.has_session() {
            return direction;
        }
        let mut direction = direction as i32;
        self.c.mf_gate_create_ghost(self.rec, world);
        self.c.gate_preview(self.rec, x, y, OutL::of(&mut direction), world);
        direction.into()
    }

    // ---- the cinematic

    fn end_cinematic(&mut self) {
        let event = self.c.end_cinematic_event_new();
        self.post_event(event);
    }
    fn cinematic_ending(&mut self, world: &mut World) -> bool {
        self.c.cinematic_ending(world)
    }
    fn pause_cinematic(&mut self) {
        let event = self.c.screen_event_new(EE_SCREENS_MG_PAUSE);
        self.post_event(event);
    }
    fn take_screenshot(&mut self) {
        self.c.post_cinematic_screen_shot();
    }
}

#[cfg(test)]
#[path = "main_form_calls_tests.rs"]
mod tests;
