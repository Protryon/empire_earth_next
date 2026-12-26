//! What a message does to the settings shown, and the action it asks for.

use super::*;

impl SettingsScreen {
    /// Update the local display immediately. The UI thread applies the corresponding control change.
    pub fn update(&mut self, message: Message) -> Option<Action> {
        use SettingsAct::{Check, Click, Pick, Radio, Range};
        Some(match message {
            Message::SelectTab(tab) => {
                self.tab = tab;
                self.help = None;
                let control = match tab {
                    Tab::Video => Id::VideoTab,
                    Tab::Audio => Id::AudioTab,
                    Tab::Interface => Id::InterfaceTab,
                    #[cfg(not(target_os = "unknown"))]
                    Tab::Mods => return None,
                };
                Action::new(control, Click)
            }
            #[cfg(target_os = "unknown")]
            Message::CameraKeys(index) => {
                self.state.wasd = index == 1;
                return None;
            }
            Message::Language(index) => {
                #[cfg(target_os = "unknown")]
                let _ = index;
                #[cfg(not(target_os = "unknown"))]
                if index < strings::languages().len() {
                    self.language = index;
                    self.save_failed = false;
                }
                return None;
            }
            Message::Ok => {
                #[cfg(not(target_os = "unknown"))]
                if self.language != self.saved_language && !strings::save_language(self.language) {
                    self.save_failed = true;
                    self.tab = Tab::Interface;
                    return None;
                }
                #[cfg(not(target_os = "unknown"))]
                if !self.mods.save() {
                    self.tab = Tab::Mods;
                    return None;
                }
                self.saved_language = self.language;
                Action::new(Id::Ok, Click)
            }
            Message::Cancel => {
                self.language = self.saved_language;
                self.save_failed = false;
                #[cfg(not(target_os = "unknown"))]
                self.mods.cancel();
                Action::new(Id::Cancel, Click)
            }
            #[cfg(not(target_os = "unknown"))]
            Message::Mods(message) => {
                self.mods.update(message);
                return None;
            }
            #[cfg(not(target_os = "unknown"))]
            Message::RestoreDefaults if self.tab == Tab::Mods => {
                self.mods.reset();
                return None;
            }
            Message::RestoreDefaults => Action::new(Id::RestoreDefaults, Click),
            Message::Hover(h) => {
                self.help = h.filter(|s| !s.is_empty());
                return None;
            }
            // Video
            Message::WindowMode(i) => {
                self.state.window_mode = i;
                Action::new(Id::WindowMode, Pick(i as u32))
            }
            Message::UiScale(i) => {
                self.state.ui_scale = i;
                Action::new(Id::UiScale, Pick(i as u32))
            }
            Message::RenderResolution(i) => {
                self.state.render_resolution = i;
                Action::new(Id::RenderResolution, Pick(i as u32))
            }
            Message::TextureResolution(i) => {
                self.state.texture_resolution = i;
                Action::new(Id::TextureResolution, Pick(i as u32))
            }
            Message::FrameRate(i) => {
                self.state.frame_rate = i;
                Action::new(Id::FrameRate, Pick(i as u32))
            }
            Message::TextureFiltering(i) => {
                self.state.texture_filtering = i;
                Action::new(Id::TextureFiltering, Pick(i as u32))
            }
            Message::Brightness(i) => {
                self.state.brightness = i;
                Action::new(Id::Brightness, Pick(i as u32))
            }
            Message::ShowBlood(on) => {
                self.state.show_blood = on;
                Action::new(Id::ShowBlood, Check(on))
            }
            Message::QualityPreset(quality) => {
                self.state.quality = quality;
                if let Some(p) = quality.preset() {
                    self.state.hidden_checks =
                        [p.checks[0], p.checks[1], p.checks[2], p.checks[3], p.checks[7], p.checks[8]];
                    self.state.shadows = p.checks[4];
                    self.state.clouds = p.checks[5];
                    self.state.battlefield_ambients = p.checks[6];
                    self.state.model_detail = p.model;
                    self.state.effect_detail = p.effect;
                }
                Action::new(Id::Quality, Pick(quality.line()))
            }
            Message::ModelDetail(level) => {
                if self.state.model_detail != level {
                    self.state.model_detail = level;
                    self.recompute_quality();
                }
                Action::new(MODEL_RADIOS[level.radio_index()], Radio)
            }
            Message::EffectDetail(level) => {
                if self.state.effect_detail != level {
                    self.state.effect_detail = level;
                    self.recompute_quality();
                }
                Action::new(EFFECT_RADIOS[level.radio_index()], Radio)
            }
            Message::Shadows(on) => {
                self.state.shadows = on;
                self.recompute_quality();
                Action::new(Id::Shadows, Check(on))
            }
            Message::Clouds(on) => {
                self.state.clouds = on;
                self.recompute_quality();
                Action::new(Id::Clouds, Check(on))
            }
            Message::BattlefieldAmbients(on) => {
                self.state.battlefield_ambients = on;
                self.recompute_quality();
                Action::new(Id::BattlefieldAmbients, Check(on))
            }
            // Audio
            Message::MusicVolume(v) => {
                let v = v.clamp(0, 100);
                self.state.music_volume = v;
                Action::new(Id::MusicVolume, Range(v))
            }
            Message::MusicQuality(q) => {
                self.state.music_quality = q;
                let ctl = match q {
                    MusicQuality::High => Id::ReverbOn,
                    MusicQuality::Low => Id::ReverbOff,
                    MusicQuality::Off => Id::MusicOff,
                };
                Action::new(ctl, Radio)
            }
            Message::SoundVolume(v) => {
                let v = v.clamp(0, 100);
                self.state.sound_volume = v;
                Action::new(Id::SoundVolume, Range(v))
            }
            Message::TestSound => Action::new(Id::TestSound, Click),
            Message::MasterVolume(v) => {
                let v = v.clamp(0, 100);
                self.state.master_volume = v;
                Action::new(Id::MasterVolume, Range(v))
            }
            Message::MaxSounds(v) => {
                let v = v.clamp(0, 200);
                self.state.max_sounds = v;
                Action::new(Id::MaxSounds, Range(v))
            }
            Message::AmbientSounds(on) => {
                self.state.ambient_sounds = on;
                Action::new(Id::AmbientSounds, Check(on))
            }
            Message::MuteInBackground(on) => {
                self.state.mute_in_background = on;
                Action::new(Id::MuteInBackground, Check(on))
            }
            Message::OutputDevice(i) => {
                self.state.output_device = i;
                Action::new(Id::OutputDevice, Pick(i as u32))
            }
            // Interface
            Message::SideScroll(v) => {
                let v = v.clamp(150, 600);
                self.state.side_scroll = v;
                Action::new(Id::SideScroll, Range(v))
            }
            Message::GrabScroll(v) => {
                let v = v.clamp(4, 100);
                self.state.grab_scroll = v;
                Action::new(Id::GrabScroll, Range(v))
            }
            Message::ZoomOut(i) => {
                self.state.zoom_out = i;
                Action::new(Id::ZoomOut, Pick(i as u32))
            }
            Message::MouseSensitivity(v) => {
                let v = v.clamp(1, 100);
                self.state.mouse_sensitivity = v;
                Action::new(Id::MouseSensitivity, Range(v))
            }
            Message::RightHanded(right) => {
                self.state.right_handed = right;
                let ctl = if right { Id::RightHanded } else { Id::LeftHanded };
                Action::new(ctl, Radio)
            }
            Message::AutosaveMinutes(v) => {
                let v = v.clamp(0, 20);
                self.state.autosave_minutes = v;
                Action::new(Id::AutosaveMinutes, Range(v))
            }
            Message::AutosaveCount(v) => {
                let v = v.clamp(1, 100);
                self.state.autosave_count = v;
                Action::new(Id::AutosaveCount, Range(v))
            }
        })
    }
}
