//! The desktop Settings screen, with the browser as its storage and display host.
use super::{BrowserUi, ScreenId};
use ee_game::{
    iced_ui::settings::{InitialState, Message, MusicQuality, SettingsScreen, Texts},
    menu::{settings::ValueList, settings_ids::SettingsId as Id},
};
use serde_json::{json, Value};
use wasm_bindgen::prelude::*;

fn line(list: ValueList, selection: usize) -> i32 {
    list.values().get(selection).copied().unwrap_or(list.values()[0])
}

fn preferences(state: &InitialState) -> Value {
    let resolution = ee_game::menu::settings::texture_resolution_of_line(state.texture_resolution as u32).unwrap_or(0);
    json!({
        "state":state,
        "resolution":resolution,
        "channels":ee_game::menu::settings::sound_channels(state.max_sounds),
        "brightness":line(ValueList::Brightness,state.brightness),
        "render":line(ValueList::RenderResolution,state.render_resolution),
        "scale":line(ValueList::UiScale,state.ui_scale),
        "fps":line(ValueList::FrameRate,state.frame_rate),
        "zoom":line(ValueList::ZoomOut,state.zoom_out)
    })
}

pub(super) fn texts(state: InitialState) -> Texts {
    Texts::from_strings(super::language::text, state)
}

fn defaults() -> InitialState {
    InitialState {
        window_mode: 1,
        music_quality: MusicQuality::Off,
        music_volume: 0,
        autosave_minutes: 0,
        ..InitialState::default()
    }
}

#[wasm_bindgen]
impl BrowserUi {
    /// Also accept preferences from the original browser settings dialog.
    pub fn preferences(&self, stored: &str, high: bool, sound: bool) -> String {
        let mut state = serde_json::from_str::<InitialState>(stored).unwrap_or_else(|_| InitialState {
            texture_resolution: usize::from(high),
            sound_volume: if sound { 100 } else { 0 },
            ..defaults()
        });
        // Original and 4x used to be stored by index (0 and 1).
        // New records carry the desktop value (0, 2 or 4).
        let saved = if state.texture_resolution == 1 { 4 } else { state.texture_resolution as i32 };
        state.texture_resolution = ee_game::menu::settings::texture_resolution_line(saved) as usize;
        state.brightness = state.brightness.min(6);
        state.output_device = 0;
        state.ui_scale = state.ui_scale.min(7);
        state.render_resolution = state.render_resolution.min(3);
        state.frame_rate = state.frame_rate.min(3);
        state.texture_filtering = state.texture_filtering.min(2);
        state.zoom_out = state.zoom_out.min(8);
        state.sound_volume = state.sound_volume.clamp(0, 100);
        state.master_volume = state.master_volume.clamp(0, 100);
        state.max_sounds = state.max_sounds.clamp(0, 200);
        state.autosave_minutes = state.autosave_minutes.clamp(0, 20);
        state.autosave_count = state.autosave_count.clamp(1, 100);
        state.side_scroll = state.side_scroll.clamp(150, 600);
        state.grab_scroll = state.grab_scroll.clamp(4, 100);
        state.mouse_sensitivity = state.mouse_sensitivity.clamp(1, 100);
        preferences(&state).to_string()
    }

    pub fn settings(&mut self, stored: &str, fullscreen: bool) -> Result<(), JsValue> {
        let mut state = serde_json::from_str::<InitialState>(stored).map_err(|e| e.to_string())?;
        state.window_mode = usize::from(!fullscreen);
        self.settings_return = self.screen;
        state.in_game = self.screen == ScreenId::PauseMenu;
        if let Some(forms) = &mut self.forms {
            forms.settings.set_texts(texts(state));
            self.show(ScreenId::Settings);
        }
        Ok(())
    }

    pub fn settings_defaults(&mut self) {
        if let Some(forms) = &mut self.forms {
            let mut state = defaults();
            state.in_game = forms.settings.state().in_game;
            let mut labels = texts(state);
            labels.tab = forms.settings.active_tab();
            forms.settings.set_texts(labels);
            self.canvas.dirty = true;
        }
    }
}

impl BrowserUi {
    pub(super) fn change_settings(&mut self, message: Message) -> Option<Value> {
        let form: &mut SettingsScreen = &mut self.forms.as_mut()?.settings;
        let action = form.update(message)?;
        let state = form.state();
        let click = action.plays_click_sound();
        match action.control {
            Id::Ok | Id::Cancel => {
                let mut event = json!({"click":click});
                if action.control == Id::Ok {
                    event["preferences"] = preferences(state);
                }
                self.show(self.settings_return);
                if matches!(self.settings_return, ScreenId::LobbyInternet | ScreenId::LobbyStaging) {
                    event["lobby"] = json!(true);
                }
                Some(event)
            }
            Id::RestoreDefaults => Some(json!({"open":"defaults","click":click})),
            Id::TestSound => Some(json!({"testVolume":state.sound_volume * state.master_volume})),
            _ => click.then(|| json!({"click":true})),
        }
    }
}
