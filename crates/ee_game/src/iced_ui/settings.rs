//! The game settings screen (form 5, `game_settings_screen`) in iced: the collage background, the framed silver
//! panels (`EEGenericBack`), the three tabs (Video, Audio, Interface), and all original and port-added controls.
//!
//! State changes are synced to the settings model and dispatched through `menu::settings_form`
//! (`SettingsHost`), so OK/Cancel/Reset Defaults and live audio/video changes behave identically to the toolkit form.
//!
//! With mods in the Mods folder there is a fourth tab ([`mods_page`]), which the form does not know.

mod audio;
mod interface;
mod layout;
mod texts;
mod update;
mod video;

use super::ScreenId;
#[cfg(not(target_os = "unknown"))]
use ee_base::util::strings;
use ee_iced::{Element, FlatButton, PanelSkin, SkinnedCombo, SkinnedPanel, SkinnedSlider, SkinnedToggle, UiRenderer};
use iced_core::{Color, Length, Size};
use iced_widget::{container, Space, Stack};

use super::theme::{self, ControlSkins, DESIGN};
use super::toolkit_text::{Align, ControlFont, FontCache, TextLayout, ToggleBox};
use super::ui_db::{ScreenFonts, UiDb};
use crate::menu::settings::{DetailLevel, EeScreensGraphics, Quality, EFFECT_RADIOS, MODEL_RADIOS};
#[cfg(not(target_os = "unknown"))]
use crate::menu::settings_form::SettingsHost;
#[cfg(not(target_os = "unknown"))]
use crate::menu::settings_ids::SettingsTab;
use crate::menu::settings_ids::{SettingsAct, SettingsId as Id};
#[cfg(not(target_os = "unknown"))]
use mods_page::ModsPage;

pub(crate) use layout::*;
#[cfg(all(not(test), not(target_os = "unknown")))]
pub(crate) use texts::defaults_restored;
#[cfg(test)]
use texts::queue_restored;
pub use texts::{InitialState, Texts};

#[cfg(not(target_os = "unknown"))]
pub(crate) mod mods_page;

/// Active settings tab.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Video,
    Audio,
    Interface,
    #[cfg(not(target_os = "unknown"))]
    Mods,
}

/// Music quality radio selection on the Audio tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(target_os = "unknown", derive(serde::Deserialize, serde::Serialize))]
pub enum MusicQuality {
    High,
    Low,
    Off,
}

/// Messages produced by the Settings screen widgets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    SelectTab(Tab),
    Ok,
    Cancel,
    RestoreDefaults,
    Hover(Option<String>),
    // Video tab
    WindowMode(usize),
    UiScale(usize),
    RenderResolution(usize),
    TextureResolution(usize),
    FrameRate(usize),
    TextureFiltering(usize),
    Brightness(usize),
    ShowBlood(bool),
    QualityPreset(Quality),
    ModelDetail(DetailLevel),
    EffectDetail(DetailLevel),
    Shadows(bool),
    Clouds(bool),
    BattlefieldAmbients(bool),
    // Audio tab
    MusicVolume(i32),
    MusicQuality(MusicQuality),
    SoundVolume(i32),
    TestSound,
    MasterVolume(i32),
    MaxSounds(i32),
    AmbientSounds(bool),
    MuteInBackground(bool),
    OutputDevice(usize),
    // Interface tab
    Language(usize),
    #[cfg(target_os = "unknown")]
    CameraKeys(usize),
    SideScroll(i32),
    GrabScroll(i32),
    ZoomOut(usize),
    MouseSensitivity(i32),
    RightHanded(bool),
    AutosaveMinutes(i32),
    AutosaveCount(i32),
    // Mods tab
    #[cfg(not(target_os = "unknown"))]
    Mods(mods_page::Message),
}

/// A widget and the fixture both send one control operation. The model owns the trigger events,
/// including the OK button's event installed when Settings opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Action {
    pub control: Id,
    pub act: SettingsAct,
}

impl Action {
    pub fn new(control: Id, act: SettingsAct) -> Self {
        Self { control, act }
    }

    /// Only queue operations supported by an existing control. In particular a fixture command
    /// must never create a new control through the model's setters.
    #[cfg(not(target_os = "unknown"))]
    pub(super) fn from_fixture(
        model: &crate::menu::settings_model::SettingsControls,
        control: u32,
        input: super::FixtureAct,
    ) -> Option<Self> {
        use super::FixtureAct;
        use crate::menu::settings_model::{Kind, Trigger};
        let row = model.controls.get(&control)?;
        let act = match (row.kind, input) {
            (Kind::Combo | Kind::List, FixtureAct::Pick(line)) if (line as usize) < row.lines.len() => {
                SettingsAct::Pick(line)
            }
            (Kind::Radio, FixtureAct::Check(true)) => SettingsAct::Radio,
            (Kind::Check, FixtureAct::Check(checked)) => SettingsAct::Check(checked),
            (Kind::Slider { .. }, FixtureAct::Range(value)) => SettingsAct::Range(value),
            (_, FixtureAct::Click) if row.triggers.contains_key(&Trigger::ButtonUp) => SettingsAct::Click,
            _ => return None,
        };
        Some(Self::new(Id::from_number(control)?, act))
    }

    /// Keep the existing menu click feedback for the buttons, music quality and graphics controls.
    pub fn plays_click_sound(self) -> bool {
        match self.act {
            SettingsAct::Click => true,
            SettingsAct::Radio => !matches!(self.control, Id::RightHanded | Id::LeftHanded),
            SettingsAct::Check(_) => matches!(self.control, Id::Shadows | Id::Clouds | Id::BattlefieldAmbients),
            SettingsAct::Pick(_) => self.control == Id::Quality,
            SettingsAct::Range(_) => false,
        }
    }
}

/// Pictures loaded once on the graphics thread: collage background, generic panel skin, and control skins.
#[derive(Clone)]
pub struct Assets {
    background: iced_core::image::Handle,
    panel: PanelSkin,
    controls: ControlSkins,
    /// The controls' fonts (their `dbuicontrols` records).
    fonts: ScreenFonts,
}

impl Assets {
    /// The pictures the overlay uploads before the screen's first frame (the full-screen background: iced_wgpu
    /// would upload it on a worker and draw nothing in its place for a few frames).
    pub fn preload_images(&self) -> Vec<iced_core::image::Handle> {
        vec![self.background.clone()]
    }

    #[cfg(test)]
    pub(crate) fn synthetic() -> Assets {
        Assets {
            background: theme::synthetic_background(70),
            panel: theme::synthetic_panel_skin(),
            controls: theme::synthetic_control_skins(),
            fonts: fonts(&UiDb::repo()).expect("form 5's fonts"),
        }
    }

    pub fn load(db: &UiDb) -> Result<Assets, String> {
        let background = theme::tiled_background("bkg_collage", 4, 3)?;
        let panel = theme::load_panel_skin()?;
        let controls = theme::load_control_skins()?;
        Ok(Assets { background, panel, controls, fonts: fonts(db)? })
    }
}

fn preferred_language() -> usize {
    #[cfg(not(target_os = "unknown"))]
    {
        strings::preferred_language()
    }
    #[cfg(target_os = "unknown")]
    {
        0
    }
}

/// The iced Settings screen state.
pub struct SettingsScreen {
    assets: Assets,
    texts: Texts,
    tab: Tab,
    state: InitialState,
    language: usize,
    saved_language: usize,
    save_failed: bool,
    help: Option<String>,
    #[cfg(not(target_os = "unknown"))]
    mods: ModsPage,
    /// The toolkit's fonts for the labels (`toolkit_text`).
    fonts: FontCache,
}

// Design rectangles at 1024 x 768 (`dbuiback.csv`, `dbuicontrols.csv`, `menu::settings_ids::ADDED_CONTROLS`),
// converted with inclusive `ee_base::plat_ui::layout::Layout::calculate` (`0..=1023`, `0..=767`, exclusive right/bottom = +1).

/// The form's controls that draw text (`dbuicontrols` form 5 by `mFormIndex`; 111..=123 are the port's, added past
/// the database as copies of a template control: `ui_runtime::ui_manager`).
const TEXT_CONTROLS: [u32; 69] = [
    0, 1, 2, 3, 11, 13, 18, 19, 23, 24, 26, 27, 28, 29, 31, 32, 33, 34, 36, 37, 38, 40, 41, 42, 43, 47, 48, 50, 51, 52,
    53, 54, 55, 57, 58, 60, 61, 63, 64, 65, 66, 74, 75, 76, 77, 78, 79, 80, 81, 86, 87, 89, 90, 92, 93, 95, 110, 111,
    112, 113, 114, 115, 116, 117, 118, 119, 121, 122, 123,
];

/// The fonts of the form's text controls, from their `dbuicontrols` records (a port control's from its template's).
fn fonts(db: &UiDb) -> Result<ScreenFonts, String> {
    let (own, added): (Vec<u32>, Vec<u32>) =
        TEXT_CONTROLS.iter().partition(|&&c| crate::menu::settings_ids::settings_control_template(c).is_none());
    let mut fonts = db.screen_fonts(&[(ScreenId::Settings, &own)])?;
    for index in added {
        let template = crate::menu::settings_ids::settings_control_template(index).expect("an added control");
        fonts.insert(ScreenId::Settings, index, db.row_font(template)?);
    }
    Ok(fonts)
}

/// The controls' skins at the window's size.
#[cfg(not(target_os = "unknown"))]
struct Skins {
    check: ee_iced::ToggleSkin,
    combo: ee_iced::ComboSkin,
}

impl SettingsScreen {
    /// The scale the screen is drawn at (the frame's physical pixels per logical one): its text's drop shadow
    /// depends on it.
    pub fn set_render_scale(&mut self, scale: f32) {
        self.fonts.set_render_scale(scale);
    }

    /// The screen's pictures to upload before its first frame ([`Assets::preload_images`]).
    pub fn preload_images(&self) -> Vec<iced_core::image::Handle> {
        self.assets.preload_images()
    }

    pub fn new(assets: Assets, texts: Texts) -> SettingsScreen {
        let state = texts.initial.clone();
        #[cfg(not(target_os = "unknown"))]
        let mut texts = texts;
        let language = preferred_language();
        SettingsScreen {
            language,
            saved_language: language,
            save_failed: false,
            assets,
            tab: texts.tab,
            #[cfg(not(target_os = "unknown"))]
            mods: ModsPage::new(texts.mods.take().unwrap_or_default()),
            texts,
            state,
            help: None,
            fonts: FontCache::default(),
        }
    }

    pub fn set_texts(&mut self, texts: Texts) {
        #[cfg(not(target_os = "unknown"))]
        let mut texts = texts;
        #[cfg(not(target_os = "unknown"))]
        if let Some(choice) = texts.mods.take() {
            self.mods = ModsPage::new(choice);
        }
        self.language = preferred_language();
        self.saved_language = self.language;
        self.save_failed = false;
        self.state = texts.initial.clone();
        self.tab = texts.tab;
        self.texts = texts;
        self.help = None;
    }

    pub fn state(&self) -> &InitialState {
        &self.state
    }

    pub fn active_tab(&self) -> Tab {
        self.tab
    }

    /// Whether OK starts the game again, for other mods. Not while a game is in play: there the change waits.
    #[cfg(not(target_os = "unknown"))]
    pub(crate) fn restarts(&self) -> bool {
        !self.state.in_game && self.mods.is_there() && self.mods.needs_restart()
    }

    fn recompute_quality(&mut self) {
        let g = EeScreensGraphics {
            checks: [
                self.state.hidden_checks[0],
                self.state.hidden_checks[1],
                self.state.hidden_checks[2],
                self.state.hidden_checks[3],
                self.state.shadows,
                self.state.clouds,
                self.state.battlefield_ambients,
                self.state.hidden_checks[4],
                self.state.hidden_checks[5],
            ],
            model: self.state.model_detail.as_flags(),
            effect: self.state.effect_detail.as_flags(),
        };
        self.state.quality = Quality::of(&g);
    }

    /// The screen's text laid out the toolkit's way at the window's `size` (the form is designed 1024 x 768).
    fn text_layout(&self, size: Size) -> TextLayout<'_> {
        let designed_height = self.assets.fonts.designed_height(ScreenId::Settings);
        let window_height = if cfg!(target_os = "unknown") { size.height.min(size.width * 1.1) } else { size.height };
        TextLayout { fonts: &self.fonts, window_height, designed_height }
    }

    /// The font of the form's control `control` (its `dbuicontrols` record).
    fn font(&self, control: u32) -> ControlFont {
        self.assets.fonts.of(ScreenId::Settings, control)
    }

    pub fn view<'a, R: UiRenderer + 'static>(&'a self, size: Size) -> Element<'a, Message, R> {
        let (sx, sy) = (size.width / DESIGN.width, size.height / DESIGN.height);
        let mut layers: Vec<Element<'a, Message, R>> = vec![iced_widget::image(self.assets.background.clone())
            .width(Length::Fill)
            .height(Length::Fill)
            .content_fit(iced_core::ContentFit::Fill)
            .into()];

        let place_rect = |el: Element<'a, Message, R>, rect: [f32; 4]| -> Element<'a, Message, R> {
            let r = theme::scale_rect(rect, size);
            theme::place(el, r.x, r.y, Length::Fixed(r.width), Length::Fixed(r.height))
        };

        // Framed panels (`dbuiback.csv` rows 69, 40, 140)
        #[cfg(not(target_os = "unknown"))]
        let has_mods = self.mods.is_there();
        #[cfg(target_os = "unknown")]
        let has_mods = false;
        let (tab_panel, [video_tab, audio_tab, interface_tab]) = if has_mods {
            let [video, audio, interface, _] = RECT_FOUR_TABS;
            (RECT_WIDE_TAB_PANEL, [video, audio, interface])
        } else {
            (RECT_TAB_PANEL, [RECT_VIDEO_TAB, RECT_AUDIO_TAB, RECT_INTERFACE_TAB])
        };
        layers.push(place_rect(SkinnedPanel::new(self.assets.panel.clone(), 1.0, false, sx, sy).into(), tab_panel));
        layers
            .push(place_rect(SkinnedPanel::new(self.assets.panel.clone(), 0.6, true, sx, sy).into(), RECT_MAIN_PANEL));
        if self.tab == Tab::Video {
            layers.push(place_rect(
                SkinnedPanel::new(self.assets.panel.clone(), 0.4, false, sx, sy).into(),
                RECT_VIDEO_SUBPANEL,
            ));
        }

        // Keep the bitmap column and label in their original proportions
        // when a phone gives this form much more height than width.
        #[cfg(target_os = "unknown")]
        let sy = sy.min(sx * 1.35);
        // Scaled skins (matched to toolkit rasterized sizes at 1024 x 768)
        let mut tab_skin = self.assets.controls.radio.clone();
        tab_skin.text_size = 19.0 * sy;
        tab_skin.icon_size = 25.0 * sy;
        tab_skin.gap = 2.0 * sx;
        let tab_column = if cfg!(target_os = "unknown") && sy < size.height / DESIGN.height {
            ToggleBox::Column(tab_skin.icon_size)
        } else {
            ToggleBox::Scaled
        };

        let mut radio_skin = self.assets.controls.radio.clone();
        radio_skin.text_size = 14.5 * sy;
        radio_skin.icon_size = 19.0 * sy;
        radio_skin.gap = 2.0 * sx;

        let mut check_skin = self.assets.controls.checkbox.clone();
        check_skin.text_size = 14.5 * sy;
        check_skin.icon_size = 19.0 * sy;
        check_skin.gap = 2.0 * sx;

        let mut combo_skin = self.assets.controls.combo.clone();
        combo_skin.text_size = 13.2 * sy.min(sx * 1.25);

        let slider_skin = self.assets.controls.slider.clone();
        let bottom_btn_skin = theme::flat_button_skin(0.75, 19.0 * sy);

        let tk = self.text_layout(size);
        let px = |r: [f32; 4]| theme::scale_rect(r, size);

        let hover_msg = |help: &str| {
            let h = help.to_owned();
            move |over: bool| Message::Hover(if over { Some(h.clone()) } else { None })
        };

        // Tabs (controls 1, 2, 3 in toolkit order)
        layers.push(place_rect(
            SkinnedToggle::new(tab_skin.clone(), "video_tab", &self.texts.video_tab, self.tab == Tab::Video)
                .placed_label(tk.toggle(
                    &self.texts.video_tab,
                    px(video_tab),
                    self.font(1),
                    0.0,
                    tab_column,
                    Color::WHITE,
                ))
                .on_press(Message::SelectTab(Tab::Video))
                .on_hover(hover_msg(&self.texts.help_video_tab))
                .into(),
            video_tab,
        ));
        layers.push(place_rect(
            SkinnedToggle::new(tab_skin.clone(), "audio_tab", &self.texts.audio_tab, self.tab == Tab::Audio)
                .placed_label(tk.toggle(
                    &self.texts.audio_tab,
                    px(audio_tab),
                    self.font(2),
                    0.0,
                    tab_column,
                    Color::WHITE,
                ))
                .on_press(Message::SelectTab(Tab::Audio))
                .on_hover(hover_msg(&self.texts.help_audio_tab))
                .into(),
            audio_tab,
        ));
        layers.push(place_rect(
            SkinnedToggle::new(
                tab_skin.clone(),
                "interface_tab",
                &self.texts.interface_tab,
                self.tab == Tab::Interface,
            )
            .placed_label(tk.toggle(
                &self.texts.interface_tab,
                px(interface_tab),
                self.font(3),
                0.0,
                tab_column,
                Color::WHITE,
            ))
            .on_press(Message::SelectTab(Tab::Interface))
            .on_hover(hover_msg(&self.texts.help_interface_tab))
            .into(),
            interface_tab,
        ));

        #[cfg(not(target_os = "unknown"))]
        if has_mods {
            let (label, rect) = (mods_page::tab_label(), RECT_FOUR_TABS[3]);
            let placed = tk.toggle(label, px(rect), self.font(3), 0.0, ToggleBox::Scaled, Color::WHITE);
            let tab = SkinnedToggle::new(tab_skin, "mods_tab", label, self.tab == Tab::Mods).placed_label(placed);
            layers.push(place_rect(tab.on_press(Message::SelectTab(Tab::Mods)).into(), rect));
        }

        // Tab-specific content
        match self.tab {
            Tab::Video => self.view_video(&mut layers, size, &radio_skin, &check_skin, &combo_skin),
            Tab::Audio => self.view_audio(&mut layers, size, sy, &radio_skin, &check_skin, &combo_skin, &slider_skin),
            Tab::Interface => self.view_interface(&mut layers, size, &radio_skin, &combo_skin, &slider_skin),
            #[cfg(not(target_os = "unknown"))]
            Tab::Mods => {
                let skins = Skins { check: check_skin, combo: combo_skin };
                self.view_mods(&mut layers, size, &skins);
            }
        }

        // Bottom buttons (controls 18, 19, 60)
        #[cfg(target_os = "unknown")]
        let ok = self.texts.ok.as_str();
        #[cfg(not(target_os = "unknown"))]
        let ok = if self.restarts() { mods_page::restart_label() } else { self.texts.ok.as_str() };
        layers.push(place_rect(
            FlatButton::new(bottom_btn_skin.clone(), "ok", ok)
                .placed_label(tk.button(ok, px(RECT_OK), self.font(18), 2.0, Color::WHITE))
                .on_press(Message::Ok)
                .into(),
            RECT_OK,
        ));
        layers.push(place_rect(
            FlatButton::new(bottom_btn_skin.clone(), "cancel", &self.texts.cancel)
                .placed_label(tk.button(&self.texts.cancel, px(RECT_CANCEL), self.font(19), 2.0, Color::WHITE))
                .on_press(Message::Cancel)
                .into(),
            RECT_CANCEL,
        ));
        layers.push(place_rect(
            FlatButton::new(bottom_btn_skin, "restore_defaults", &self.texts.restore_defaults)
                .placed_label(tk.button(
                    &self.texts.restore_defaults,
                    px(RECT_RESTORE),
                    self.font(60),
                    2.0,
                    Color::WHITE,
                ))
                .on_press(Message::RestoreDefaults)
                .into(),
            RECT_RESTORE,
        ));

        // Form 5 (`game_settings_screen`) has no bottom tooltip strip (`mUseToolTips=1`, 1000ms delay);
        // keep `self.help` tracked for hover state without overlapping the bottom action buttons.
        let _ = &self.help;

        Stack::with_children(layers).width(Length::Fill).height(Length::Fill).into()
    }
}

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
