//! Live settings controls and engine actions for the iced settings screen.

use std::cell::RefCell;
use std::sync::Arc;

use crate::iced_ui::with_settings;
use crate::menu::settings::EeScreensVideoMode;
use crate::menu::settings_form::*;
use crate::menu::settings_ids::{SettingsId, SettingsTab};
use crate::menu::settings_model::{SettingsControls, Trigger};
use crate::ui_host::game_cpp::{Cpp, EeScreensShimText, Ffi};
use crate::ui_host::{game_calls, game_texts, game_view, texts_calls};
use crate::ui_runtime::ui_objects::UiSignal;

/// The settings members the form reads and writes (`EEGameSettings`' base `EeAppSettingsFields`): (record field,
/// member) pairs handed to `$m`.
macro_rules! settings_fields {
    ($m:ident) => {
        $m! {
            mouse_sensitivity mMouseSensitivity side_scroll_speed mSideScrollSpeed grab_scroll_speed mGrabScrollSpeed
            sound_volume mSoundVolume music_volume mMusicVolume max_number_of_sounds mMaxNumberOfSounds
            game_bit_depth mGameBitDepth game_window_height mGameWindowHeight game_window_width mGameWindowWidth
            mip_levels_to_drop mMIPLevelsToDrop model_detail mModelDetail effect_detail mEffectDetail
            network_adapter mNetworkAdapter screen_id mScreenID terrain_mip_levels_to_drop mTerrainMIPLevelsToDrop
            texture_bit_depth mTextureBitDepth number_of_auto_saves mNumberOfAutoSaves
            auto_save_in_milliseconds mAutoSaveInMilliseconds texture_resolution mTextureResolution ui_scale mUIScale
            render_resolution mRenderResolution window_mode mWindowMode frame_rate_limit mFrameRateLimit
            texture_filtering mTextureFiltering brightness mBrightness master_volume mMasterVolume
            maximum_zoom_out mMaximumZoomOut zoom_enabled mZoomEnabled display_clouds mDisplayClouds
            display_shadows mDisplayShadows display_battlefield_ambients mDisplayBattlefieldAmbients
            trilinear_filter mTrilinearFilter full_screen mFullScreen reverb_enabled mReverbEnabled
            wait_for_vsync mWaitForVSync ambient_sounds mAmbientSounds show_blood mShowBlood
            music_enabled mMusicEnabled right_hand_mouse_orientation mRightHandMouseOrientation
            unit_lighting mUnitLighting display_weather_effects mDisplayWeatherEffects anti_aliasing mAntiAliasing
            mute_in_background mMuteInBackground
        }
    };
}

thread_local! {
    /// The form's state (the UI thread's; borrowed only around its own reads and writes).
    static SETTINGS: RefCell<SettingsForm> = const { RefCell::new(SettingsForm::new()) };
}

/// Whether the settings form was opened from an active game (`SettingsForm::in_game`).
pub(crate) fn is_in_game() -> bool {
    SETTINGS.with_borrow(|state| state.in_game)
}

/// Keep the catalog of the manager that started dispatch through any
/// follow-up events, even if an action replaces or closes the manager.
pub(crate) struct SettingsSession {
    graphics: Option<Arc<ee_render::renderer::system::Graphics>>,
    effects: Option<Arc<ee_sim::world::graphic_effects::GraphicEffects>>,
}

impl SettingsSession {
    pub(crate) fn new() -> Self {
        let manager = crate::ui_runtime::ui_objects::manager();
        Self {
            graphics: manager.as_ref().map(|m| m.owner.graphics()),
            effects: manager.map(|m| m.session.graphic_effects.clone()),
        }
    }
}

/// One of the settings form's events (`EEScreenEvent::ProcessEvent`): its result. The form
/// is model-backed: the event runs on the formless host (the model's controls), then the trigger events its
/// controls fired, each with its control as the event's entity.
pub(crate) fn dispatch(event: SettingsEvent, sim_world: &mut ee_sim::World) -> i32 {
    let mut host = SettingsSession::new();
    let result = SETTINGS.with(|state| crate::menu::settings_form::dispatch(&mut host, state, event, sim_world));
    run_fired(&mut host, sim_world);
    if event == SettingsEvent::RestoreYes {
        crate::iced_ui::settings::defaults_restored(&mut host, is_in_game(), sim_world);
    }
    result
}

/// The events the model's controls fired (queued as the manager queued them), each run with its control as the
/// event's entity; at most [`FIRED_LIMIT`] (an event may fire another).
fn run_fired(host: &mut SettingsSession, sim_world: &mut ee_sim::World) {
    for _ in 0..FIRED_LIMIT {
        let Some((event, control)) = with_settings(|m| m.fired.pop_front()) else { break };
        let outer = with_settings(|m| m.entity.replace(control));
        SETTINGS.with(|state| crate::menu::settings_form::dispatch(host, state, event, sim_world));
        with_settings(|m| m.entity = outer);
    }
}

/// The form's events' runs at most a call.
const FIRED_LIMIT: usize = 256;

/// The form's open event set (`SetEvent`: from the main menu or from the game).
pub(crate) fn set_open_event(event: SettingsEvent) {
    with_settings(|m| m.open_event = Some(event));
}

/// The form pushed on the screen stack (`nav_push`): its controls made from their rows the first time (the toolkit
/// made the form once), then its open event, as the toolkit's push ran it.
pub(crate) fn opened(sim_world: &mut ee_sim::World) {
    build();
    if let Some(event) = with_settings(SettingsControls::opening) {
        dispatch(event, sim_world);
    }
}

/// The controls made from their table rows, once.
fn build() {
    if with_settings(|m| m.built) {
        return;
    }
    let db = match crate::iced_ui::ui_db::UiDb::load_game() {
        Ok(db) => db,
        Err(e) => {
            crate::iced_ui::debug_out(&format!("settings: the controls table: {e}\n"));
            return;
        }
    };
    let specs = crate::menu::settings_model::specs(&db, &mut game_calls::string);
    with_settings(|m| m.build(specs));
}

/// A control set as a person sets it (the screen's and the fixture's), then the events it fired.
pub(crate) fn act(control: SettingsId, act: crate::menu::settings_model::SettingsAct, sim_world: &mut ee_sim::World) {
    with_settings(|m| m.act(control, act));
    run_fired(&mut SettingsSession::new(), sim_world);
}

impl SettingsHost for SettingsSession {
    fn show_blood_allowed(&mut self, _: &mut ee_sim::World) -> bool {
        game_view::show_blood_allowed(&mut Ffi)
    }
    fn group(&mut self, group: SettingsTab, enable: bool) {
        with_settings(|m| m.groups.insert(group, enable));
    }
    fn video_background(&mut self, visible: bool) {
        with_settings(|m| m.video_background = visible);
    }
    fn checkbox(&mut self, control: SettingsId) -> bool {
        with_settings(|m| m.control(control).checked)
    }
    fn set_checkbox(&mut self, control: SettingsId, checked: bool) {
        with_settings(|m| m.set_checked(control, checked));
    }
    fn radio(&mut self, control: SettingsId) -> bool {
        self.checkbox(control)
    }
    fn check_radio(&mut self, control: SettingsId) {
        with_settings(|m| m.check_radio(control));
    }
    fn range(&mut self, control: SettingsId) -> i32 {
        with_settings(|m| m.control(control).range)
    }
    fn set_range(&mut self, control: SettingsId, value: i32) {
        with_settings(|m| m.set_range(control, value));
    }
    fn entity_range(&mut self) -> i32 {
        with_settings(|m| m.entity_range())
    }
    fn combo_selection(&mut self, control: SettingsId) -> Option<u32> {
        with_settings(|m| m.combo_selection(control))
    }
    fn list_selection(&mut self, control: SettingsId) -> Option<u32> {
        with_settings(|m| m.list_selection(control))
    }
    fn combo_select(&mut self, control: SettingsId, line: u32) {
        with_settings(|m| m.pick(control, line));
    }
    fn list_select(&mut self, control: SettingsId, line: u32) {
        with_settings(|m| m.list_select(control, line));
    }
    fn combo_clear(&mut self, control: SettingsId) {
        with_settings(|m| m.clear(control));
    }
    fn list_clear(&mut self, control: SettingsId) {
        with_settings(|m| m.clear(control));
    }
    fn combo_append(&mut self, control: SettingsId, text: &[u8]) {
        with_settings(|m| m.control(control).append(text));
    }
    fn combo_insert(&mut self, control: SettingsId, line: u32, text: &[u8]) {
        with_settings(|m| m.control(control).insert(line, text));
    }
    fn list_append(&mut self, control: SettingsId, text: &[u8]) {
        with_settings(|m| m.control(control).append(text));
    }
    fn output_devices(&mut self, _sim_world: &mut ee_sim::World) -> Vec<Vec<u8>> {
        // port_show_audio fills the combo once. A later system query can have a different device order.
        SETTINGS.with_borrow(|state| state.output_devices.clone())
    }
    fn combo_data(&mut self, control: SettingsId, line: u32) -> Vec<u8> {
        self.list_data(control, line)
    }
    fn list_data(&mut self, control: SettingsId, line: u32) -> Vec<u8> {
        with_settings(|m| m.control(control).lines.get(line as usize).cloned().unwrap_or_default())
    }
    // The settings screen never captures the toolkit mouse.
    fn release_mouse(&mut self, _control: SettingsId) {}
    fn show(&mut self, control: SettingsId, shown: bool) {
        with_settings(|m| m.control(control).visible = shown);
    }
    fn label_number(&mut self, control: SettingsId, value: i32) {
        with_settings(|m| m.control(control).text = value.to_string().into_bytes());
    }
    fn entity_id(&mut self) -> Option<SettingsId> {
        with_settings(|m| m.entity)
    }
    fn trigger(&mut self, control: SettingsId, trigger: Trigger, event: SettingsEvent) {
        with_settings(|m| m.set_trigger(control, trigger, event));
    }
    fn slider_label(&mut self, slider: SettingsId, label: SettingsId, off: Option<u32>, _: &mut ee_sim::World) {
        let off = off.map(game_calls::string);
        with_settings(|m| m.set_slider_label(slider, label, off));
    }
    fn music_file(&mut self) -> Vec<u8> {
        with_settings(|m| m.music.clone())
    }
    fn set_music_file(&mut self, text: &[u8]) {
        with_settings(|m| m.music = text.to_vec());
    }
    fn string(&mut self, id: u32, _: &mut ee_sim::World) -> Vec<u8> {
        game_calls::string(id)
    }
    fn question(&mut self, text: &[u8], _: &mut ee_sim::World) {
        Ffi.tp_question(EeScreensShimText::of(text));
    }
    fn pop(&mut self, sim_world: &mut ee_sim::World) {
        crate::iced_ui::close_top(sim_world);
    }
    fn settings(&mut self, defaults: bool) -> EeScreensSettingsRecord {
        let mut out = EeScreensSettingsRecord::default();
        // The default settings object's plain fields are constructor values.
        let s = if defaults {
            crate::app::settings::EeAppSettingsFields::default()
        } else {
            crate::gamecpp::records::settings_snapshot()
        };
        macro_rules! get {
            ($($field:ident $member:ident)*) => { $(out.$field = s.$member;)* };
        }
        settings_fields!(get);
        out
    }
    fn put_settings(&mut self, settings: &EeScreensSettingsRecord) {
        let s = crate::gamecpp::records::with_settings_mut(|s| {
            macro_rules! put {
                ($($field:ident $member:ident)*) => { $(s.$member = settings.$field;)* };
            }
            settings_fields!(put);
            *s
        });
        crate::gamecpp::preferences::publish_settings(&s, self.effects.as_deref());
    }
    fn system_output_devices(&mut self) -> Vec<Vec<u8>> {
        texts_calls::output_devices(ee_audio::sound::engine::output_devices())
    }
    fn audio_device(&mut self, defaults: bool) -> Vec<u8> {
        game_view::audio_device(&mut Ffi, defaults)
    }
    fn set_audio_device(&mut self, name: &[u8]) {
        Ffi.tp_audio_device(EeScreensShimText::of(name));
    }
    fn rasterizer_setting(&mut self, defaults: bool) -> Vec<u8> {
        game_view::rasterizer_setting(&mut Ffi, defaults)
    }
    fn set_rasterizer_setting(&mut self, name: &[u8]) {
        Ffi.tp_rasterizer_setting(EeScreensShimText::of(name));
    }
    fn modes(&mut self, rasterizer: u32, screen: Option<u32>) -> Vec<EeScreensVideoMode> {
        // the saved screen may be gone: the first one's
        crate::menu::display_modes::modes(rasterizer, screen.unwrap_or(0))
    }
    fn current_mode(&mut self, screen: u32) -> EeScreensVideoMode {
        crate::menu::display_modes::current_mode(screen)
    }
    fn game_size(&mut self, percent: u32, windowed: bool) -> (u32, u32) {
        let display = ee_render::renderer::modes::display_info();
        crate::gamecpp::records::with_settings(|s| {
            crate::app::settings::game_size(s, percent as i32, windowed, &display)
        })
    }
}

impl SettingsActions for SettingsSession {
    fn rasterizer_name(&mut self, index: u32) -> Vec<u8> {
        game_texts::rasterizer_name(&mut Ffi, index)
    }
    fn display_rasterizer(&mut self, index: u32) -> Vec<u8> {
        game_texts::display_rasterizer_name(&mut Ffi, index)
    }
    fn display_screen(&mut self, rasterizer: u32, screen: u32) -> Vec<u8> {
        game_texts::display_screen_name(&mut Ffi, rasterizer, screen)
    }
    fn network_adapters(&mut self) -> Vec<Vec<u8>> {
        texts_calls::network_adapters(&mut Ffi)
    }
    fn close_screen(&mut self) {
        crate::ui_runtime::ui_objects_ffi::close_form();
    }
    fn display_changed(&mut self, _: &mut ee_sim::World) {
        UiSignal::DisplayChanged.post();
    }
    fn resize_menu(&mut self, world: &mut ee_sim::World) {
        game_calls::resize_menu(&mut Ffi, world)
    }
    fn change_rasterizer(&mut self, _: u32, _: u32, _: &mut ee_sim::World) {
        UiSignal::ChangeRasterizer.post();
    }
    fn rasterizer_count(&mut self, _: &mut ee_sim::World) -> u32 {
        game_view::rasterizer_count(&mut Ffi)
    }
    fn current_rasterizer(&mut self, _: &mut ee_sim::World) -> u32 {
        game_view::current_rasterizer(&mut Ffi)
    }
    fn screen_count(&mut self, rasterizer: u32) -> u32 {
        game_calls::screen_count(&mut Ffi, rasterizer)
    }
    fn window_mode(&mut self) {
        game_calls::window_mode(&mut Ffi)
    }
    fn apply_port(&mut self) {
        if let Some(graphics) = &self.graphics {
            crate::gamecpp::preferences::apply_port(graphics);
        }
    }
    fn reset_game_view(&mut self) {
        game_calls::reset_game_view(&mut Ffi)
    }
    fn texture_resolution(&mut self, resolution: i32) {
        game_calls::texture_resolution(&mut Ffi, resolution)
    }
    fn mouse_sensitivity(&mut self, sensitivity: f32) {
        game_calls::mouse_sensitivity(&mut Ffi, sensitivity)
    }
    fn left_handed(&mut self, enabled: bool) {
        game_calls::left_handed(&mut Ffi, enabled)
    }
    fn is_server(&mut self, _: &mut ee_sim::World) -> bool {
        game_view::is_server(&mut Ffi)
    }
    fn pause(&mut self) {
        game_calls::pause(&mut Ffi)
    }
    fn save_preferences(&mut self) -> i32 {
        game_calls::save_preferences(&mut Ffi) as i32
    }
    fn srand_time(&mut self) {
        game_calls::srand_time(&mut Ffi)
    }
    fn random(&mut self) -> u32 {
        game_calls::random(&mut Ffi)
    }
    fn test_sound(&mut self, sound: u32) {
        game_calls::test_sound(&mut Ffi, sound)
    }
    fn ambient(&mut self, enabled: bool) {
        game_calls::ambient(&mut Ffi, enabled)
    }
    fn set_reverb(&mut self, enabled: bool, _: &mut ee_sim::World) {
        game_view::set_reverb(&mut Ffi, enabled);
    }
    fn max_channels(&mut self, _: &mut ee_sim::World) -> u32 {
        game_view::max_channels(&mut Ffi)
    }
    fn set_max_channels(&mut self, channels: u32, _: &mut ee_sim::World) {
        game_view::set_max_channels(&mut Ffi, channels);
    }
    fn music_start(&mut self) {
        game_calls::music_start(&mut Ffi)
    }
    fn music_stop(&mut self) {
        game_calls::music_stop(&mut Ffi)
    }
    fn conductor_enabled(&mut self, _: &mut ee_sim::World) -> bool {
        game_view::conductor_enabled(&mut Ffi)
    }
    fn set_conductor_enabled(&mut self, enabled: bool, _: &mut ee_sim::World) {
        game_view::set_conductor_enabled(&mut Ffi, enabled);
    }
    fn ui_music_volume(&mut self, volume: f32) {
        game_calls::ui_music_volume(&mut Ffi, volume)
    }
    fn set_conductor_volume(&mut self, volume: f32, _: &mut ee_sim::World) -> i32 {
        game_view::set_conductor_volume(&mut Ffi, volume)
    }
    fn conductor_volume(&mut self, _: &mut ee_sim::World) -> f32 {
        game_view::conductor_volume(&mut Ffi)
    }
    fn set_master_volume(&mut self, volume: f32, _: &mut ee_sim::World) -> i32 {
        game_view::set_master_volume(&mut Ffi, volume)
    }
    fn master_volume(&mut self, _: &mut ee_sim::World) -> f32 {
        game_view::master_volume(&mut Ffi)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The settings' OK once gave the game 80% of the display instead of its pinned window's size.
    #[test]
    fn a_pinned_window_is_the_game_s_size_after_the_settings_too() {
        use crate::gamecpp::records::with_settings_mut;
        let pin = |size| with_settings_mut(|s| (s.mWindowWidth, s.mWindowHeight) = size);
        let mut session = SettingsSession { graphics: None, effects: None };
        pin((1152, 864));
        let listed = session.game_size(100, true);
        pin((1100, 700));
        let unlisted = session.game_size(100, true);
        pin((0, 0));
        // no mode has the second one: the game is 800 by 600 in it, as at the start
        assert_eq!([listed, unlisted], [(1152, 864), (800, 600)]);
    }
}
