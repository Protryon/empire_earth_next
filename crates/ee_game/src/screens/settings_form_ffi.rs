//! The settings form's host over the C++ calls (`settings_form.rs`; `UI Events/EEScreens.cpp`), and its control-event
//! table. The form (5) is model-backed (`settings_model.rs`): a host without a form object is the settings screen's,
//! its control ops the model's (the iced runtime's), its game calls the screens' host's.
#![allow(clippy::missing_safety_doc)]
// `c_ulong` is `u32` on Windows and `u64` on LP64: the casts between it and the host's `u32` stay
#![allow(clippy::unnecessary_cast)]

use std::sync::Mutex;

use crate::screens::menus::*;
use crate::screens::menus_ffi::Form;
use crate::screens::settings::EeScreensVideoMode;
use crate::screens::settings_form::*;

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

/// The form's state (the UI thread's; locked only around its own reads and writes).
static SETTINGS: Mutex<SettingsForm> = Mutex::new(SettingsForm::new());

/// Whether the settings form was opened from an active game (`SettingsForm::in_game`).
pub(crate) fn is_in_game() -> bool {
    SETTINGS.lock().unwrap_or_else(|e| e.into_inner()).in_game
}

/// One of the settings form's events (`EEScreenEvent::ProcessEvent`): its result; none for another form's. The form
/// is model-backed: the event runs on the formless host (the model's controls), then the trigger events its
/// controls fired, each with its control as the event's entity.
pub(crate) fn dispatch(_host: &mut Form, event: u32) -> Option<i32> {
    if !is_settings_event(event) {
        return None;
    }
    let mut host = Form(core::ptr::null_mut(), core::ptr::null_mut());
    let result = crate::screens::settings_form::dispatch(&mut host, &SETTINGS, event);
    run_fired(&mut host);
    if event == EE_SCREENS_GS_RESTORE_YES {
        crate::iced_ui::settings::defaults_restored(&mut host, is_in_game());
        crate::screens::uit_direct::mm_redraw_all();
    }
    result
}

/// The events the model's controls fired (queued as the manager queued them), each run with its control as the
/// event's entity; at most [`FIRED_LIMIT`] (an event may fire another).
fn run_fired(host: &mut Form) {
    for _ in 0..FIRED_LIMIT {
        let Some((event, control)) = crate::iced_ui::with_settings(|m| m.fired.pop_front()) else { break };
        let outer = crate::iced_ui::with_settings(|m| m.entity.replace(control));
        crate::screens::settings_form::dispatch(host, &SETTINGS, event);
        crate::iced_ui::with_settings(|m| m.entity = outer);
    }
}

/// The form's events' runs at most a call.
const FIRED_LIMIT: usize = 256;

/// The form's open event set (`SetEvent`: from the main menu or from the game).
pub(crate) fn set_open_event(event: u32) {
    crate::iced_ui::with_settings(|m| m.open_event = event);
}

/// The form pushed on the screen stack (`nav_push`): its controls made from their rows the first time (the toolkit
/// made the form once), then its open event, as the toolkit's push ran it.
pub(crate) fn opened() {
    build();
    let event = crate::iced_ui::with_settings(|m| m.open_event);
    if event != 0 {
        dispatch(&mut Form(core::ptr::null_mut(), core::ptr::null_mut()), event);
    }
}

/// The controls made from their table rows, once.
fn build() {
    if crate::iced_ui::with_settings(|m| m.built) {
        return;
    }
    let db = match crate::iced_ui::ui_db::UiDb::load_game() {
        Ok(db) => db,
        Err(e) => {
            crate::iced_ui::debug_out(&format!("settings: the controls table: {e}\n"));
            return;
        }
    };
    let mut game = Form(core::ptr::null_mut(), core::ptr::null_mut());
    let specs = crate::screens::settings_model::specs(&db, GS_FORM, &mut |id| game.get(EE_SCREENS_TEXT_STRING, id));
    crate::iced_ui::with_settings(|m| m.build(specs));
}

/// The settings form's id (`kFormGameSettings`).
const GS_FORM: u32 = 5;

/// `f` on the formless host (the model's controls), then the events the controls fired.
pub(crate) fn on_model(f: impl FnOnce(&mut Form)) {
    let mut host = Form(core::ptr::null_mut(), core::ptr::null_mut());
    f(&mut host);
    run_fired(&mut host);
}

/// A control set as a person sets it (the screen's and the fixture's), then the events it fired.
pub(crate) fn act(control: u32, act: crate::screens::settings_model::SettingsAct) {
    crate::iced_ui::with_settings(|m| m.act(control, act));
    run_fired(&mut Form(core::ptr::null_mut(), core::ptr::null_mut()));
}

/// `f` on the model when `form` is the formless host (the settings screen's), else none.
fn model<R>(form: &Form, f: impl FnOnce(&mut crate::screens::settings_model::SettingsControls) -> R) -> Option<R> {
    form.0.is_null().then(|| crate::iced_ui::with_settings(f))
}

impl Form {
    fn selection(&mut self, control: u32, list: bool) -> (i32, u32) {
        let (result, out) = crate::screens::screens_more_calls::selection(
            &mut crate::screens::game_cpp::Ffi,
            self.0 as usize,
            control,
            list,
        );
        (result as i32, out as u32)
    }
}

impl SettingsHost for Form {
    fn group(&mut self, form: Option<u32>, group: u32, enable: bool) {
        if model(self, |m| m.groups.insert(group, enable)).is_some() {
            return;
        }
        self.op(EE_SCREENS_OP_GROUP, group, enable as u32, form.map_or(0, |f| f + 1), 0);
    }
    fn background(&mut self, form: Option<u32>, id: u32, visible: bool) {
        if model(self, |m| m.backgrounds.insert(id, visible)).is_some() {
            return;
        }
        self.op(EE_SCREENS_OP_BACKGROUND, id, visible as u32, form.map_or(0, |f| f + 1), 0);
    }
    fn checkbox(&mut self, control: u32) -> bool {
        if let Some(checked) = model(self, |m| m.control(control).checked) {
            return checked;
        }
        self.op(EE_SCREENS_OP_CHECKBOX, control, 0, 0, 0) != 0
    }
    fn set_checkbox(&mut self, control: u32, checked: bool) {
        if model(self, |m| m.set_checked(control, checked)).is_some() {
            return;
        }
        self.op(EE_SCREENS_OP_SET_CHECKBOX, control, checked as u32, 0, 0);
    }
    fn radio(&mut self, control: u32) -> bool {
        if let Some(checked) = model(self, |m| m.control(control).checked) {
            return checked;
        }
        self.op(EE_SCREENS_OP_RADIO, control, 0, 0, 0) != 0
    }
    fn check_radio(&mut self, control: u32) {
        if model(self, |m| m.check_radio(control)).is_some() {
            return;
        }
        self.op(EE_SCREENS_OP_CHECK_RADIO, control, 0, 0, 0);
    }
    fn range(&mut self, control: u32) -> i32 {
        // only the settings form had it: the model's
        crate::iced_ui::with_settings(|m| m.control(control).range)
    }
    fn set_range(&mut self, control: u32, value: i32) {
        // only the settings form had it: the model's
        crate::iced_ui::with_settings(|m| m.set_range(control, value));
    }
    fn entity_range(&mut self) -> i32 {
        if let Some(range) = model(self, |m| m.entity_range()) {
            return range;
        }
        self.op(EE_SCREENS_OP_ENTITY_RANGE, 0, 0, 0, 0) as i32
    }
    fn combo_selection(&mut self, control: u32) -> (i32, u32) {
        if let Some(selection) = model(self, |m| m.selection(control, false)) {
            return selection;
        }
        self.selection(control, false)
    }
    fn list_selection(&mut self, control: u32) -> (i32, u32) {
        if let Some(selection) = model(self, |m| m.selection(control, true)) {
            return selection;
        }
        self.selection(control, true)
    }
    fn combo_select(&mut self, control: u32, line: u32) {
        if model(self, |m| m.pick(control, line)).is_some() {
            return;
        }
        self.op(EE_SCREENS_OP_COMBO_SELECT, control, line as u32, 0, 0);
    }
    fn list_select(&mut self, control: u32, line: u32) {
        // only the settings form had it: the model's
        crate::iced_ui::with_settings(|m| m.list_select(control, line));
    }
    fn combo_clear(&mut self, control: u32) {
        if model(self, |m| m.clear(control)).is_some() {
            return;
        }
        self.op(EE_SCREENS_OP_COMBO_CLEAR, control, 0, 0, 0);
    }
    fn list_clear(&mut self, control: u32) {
        if model(self, |m| m.clear(control)).is_some() {
            return;
        }
        self.op(EE_SCREENS_OP_LIST_CLEAR, control, 0, 0, 0);
    }
    fn combo_append(&mut self, control: u32, text: &[u8]) {
        if model(self, |m| m.control(control).append(text)).is_some() {
            return;
        }
        self.put(EE_SCREENS_TEXT_COMBO_APPEND, control, text);
    }
    fn combo_insert(&mut self, control: u32, line: u32, text: &[u8]) {
        if model(self, |m| m.control(control).insert(line, text)).is_some() {
            return;
        }
        self.put(EE_SCREENS_TEXT_COMBO_INSERT, control << 16 | line, text);
    }
    fn list_append(&mut self, control: u32, text: &[u8]) {
        // only the settings form had it: the model's
        crate::iced_ui::with_settings(|m| m.control(control).append(text));
    }
    fn output_devices(&mut self) -> Vec<Vec<u8>> {
        // port_show_audio fills the combo once. A later system query can have a different device order.
        SETTINGS.lock().unwrap_or_else(|e| e.into_inner()).output_devices.clone()
    }
    fn combo_data(&mut self, control: u32, line: u32) -> Vec<u8> {
        if let Some(text) = model(self, |m| m.control(control).lines.get(line as usize).cloned().unwrap_or_default()) {
            return text;
        }
        self.get(EE_SCREENS_TEXT_COMBO_DATA, control << 16 | (line as u32 & 0xffff))
    }
    fn list_data(&mut self, control: u32, line: u32) -> Vec<u8> {
        if let Some(text) = model(self, |m| m.control(control).lines.get(line as usize).cloned().unwrap_or_default()) {
            return text;
        }
        self.get(EE_SCREENS_TEXT_LIST_DATA, control << 16 | (line as u32 & 0xffff))
    }
    // only the settings form had it; the screen's mouse is the screen's: nothing captured
    fn release_mouse(&mut self, _control: u32) {}
    fn show(&mut self, control: u32, mode: u32) {
        if model(self, |m| m.control(control).visible = mode != 0).is_some() {
            return;
        }
        self.op(EE_SCREENS_OP_SHOW, control, mode, 0, 0);
    }
    fn label_number(&mut self, control: u32, value: i32) {
        if model(self, |m| m.control(control).text = value.to_string().into_bytes()).is_some() {
            return;
        }
        self.op(EE_SCREENS_OP_LABEL_NUMBER, control, value as u32, 0, 0);
    }
    fn entity_id(&mut self) -> Option<u32> {
        // only the settings form had it: the model's
        crate::iced_ui::with_settings(|m| m.entity)
    }
    fn control_id(&mut self, control: u32) -> u32 {
        if self.0.is_null() {
            return control;
        }
        self.op(EE_SCREENS_OP_CONTROL_ID, control, 0, 0, 0) as u32
    }
    fn trigger(&mut self, control: u32, trigger: u32, event: u32) {
        let t = crate::screens::settings_model::Trigger { kind: trigger, event };
        if model(self, |m| m.set_trigger(control, t)).is_some() {
            return;
        }
        self.op(EE_SCREENS_OP_TRIGGER_HERE, control, trigger, event, 0);
    }
    fn slider_label(&mut self, slider: u32, label: u32, off: Option<u32>) {
        // only the settings form had it: the model's
        let off = off.map(|id| self.get(EE_SCREENS_TEXT_STRING, id));
        crate::iced_ui::with_settings(|m| m.set_slider_label(slider, label, off));
    }
    fn music_file(&mut self) -> Vec<u8> {
        // only the settings form had it: the model's
        crate::iced_ui::with_settings(|m| m.music.clone())
    }
    fn set_music_file(&mut self, text: &[u8]) {
        // only the settings form had it: the model's
        crate::iced_ui::with_settings(|m| m.music = text.to_vec());
    }
    fn string(&mut self, id: u32) -> Vec<u8> {
        self.get(EE_SCREENS_TEXT_STRING, id)
    }
    fn question(&mut self, text: &[u8]) {
        self.put(EE_SCREENS_TEXT_QUESTION, 0, text);
    }
    fn pop(&mut self) {
        self.op(EE_SCREENS_OP_POP, 0, 0, 0, 0);
    }
    fn call(&mut self, op: u32) {
        self.op(op, 0, 0, 0, 0);
    }
    fn call_with(&mut self, op: u32, a: u32, b: u32) -> u32 {
        self.op(op, a, b, 0, 0)
    }
    fn settings(&mut self, defaults: bool) -> EeScreensSettingsRecord {
        let mut out = EeScreensSettingsRecord::default();
        // SAFETY: the game's live settings (read here)
        let s = if defaults {
            unsafe { &*crate::gamecpp::records::default_settings() }
        } else {
            crate::gamecpp::records::settings()
        };
        macro_rules! get {
            ($($field:ident $member:ident)*) => { $(out.$field = s.$member;)* };
        }
        settings_fields!(get);
        out
    }
    fn put_settings(&mut self, settings: &EeScreensSettingsRecord) {
        let s = crate::gamecpp::records::settings();
        macro_rules! put {
            ($($field:ident $member:ident)*) => { $(s.$member = settings.$field;)* };
        }
        settings_fields!(put);
    }
    fn text(&mut self, which: u32, arg: u32) -> Vec<u8> {
        self.get(which, arg)
    }
    fn put_text(&mut self, which: u32, arg: u32, text: &[u8]) {
        self.put(which, arg, text);
    }
    fn modes(&mut self, rasterizer: u32, screen: u32) -> Vec<EeScreensVideoMode> {
        crate::screens::display_modes::modes(&mut crate::screens::game_cpp::Ffi, rasterizer, screen)
    }
    fn current_mode(&mut self, screen: u32) -> EeScreensVideoMode {
        crate::screens::display_modes::current_mode(&mut crate::screens::game_cpp::Ffi, screen)
    }
    fn game_size(&mut self, percent: u32, windowed: bool) -> (u32, u32) {
        crate::screens::display_modes::game_size(&mut crate::screens::game_cpp::Ffi, percent, windowed)
    }
}
