//! The in-game pause/options menu (form 28, `in_game_options_form`) in iced: the gold-framed panel
//! (`EEGenericBack_gold`), the context-sensitive buttons (Return to Game, Resign, Pause/Unpause, Restart Game,
//! Play Saved Game, Play Scenario, Save Game, Game Settings, Exit/Return to Editor), and the hover tooltip bar.
//!
//! All button presses dispatch through `menu::main_game_options::dispatch` over `OptionsHost`, so pause state,
//! confirmation dialogs, save/load transitions, settings, and editor return behave identically to the toolkit form.

use super::ScreenId;
use ee_base::string_ids;
use ee_iced::{Element, FlatButton, FlatButtonSkin, PanelSkin, SkinnedPanel, UiRenderer};
use iced_core::{Color, Length, Rectangle, Size};
use iced_widget::{container, text, Stack};

#[cfg(not(target_os = "unknown"))]
use super::nav::Model;
use super::theme::{self, DESIGN};
use super::toolkit_text::{FontCache, TextLayout};
use super::ui_db::{ScreenFonts, UiDb};
use crate::menu::main_game_options::OptionsEvent;
#[cfg(not(target_os = "unknown"))]
use crate::menu::main_game_options::OptionsHost;

/// Form 28 panel rectangle (`dbuiback.csv` `in_game_options_background`: fractional `[left, top, right, bottom]`).
pub(super) const PANEL_RECT: [f32; 4] = [0.2252816, 0.08347245, 0.77597, 0.5175292];

/// The help delay (`dbuiforms.csv` in_game_options_form: `mHelpTextTimeDelay` 1000).
pub const HELP_DELAY: theme::HelpDelay = theme::HelpDelay::ms(1000);

/// The tool tip's background colour (`dbuicontrols.csv` control 11: 233, 226, 211).
const TOOLTIP_BG_COLOR: Color = Color::from_rgb8(233, 226, 211);

/// Button fill colour (`dbuicontrols.csv` controls 0..=10: 20, 20, 0, opacity 0.9).
const BUTTON_BG_COLOR: Color = Color::from_rgba(20.0 / 255.0, 20.0 / 255.0, 0.0, 0.9);
const BUTTON_PRESSED_BG_COLOR: Color = Color::from_rgba(55.0 / 255.0, 50.0 / 255.0, 15.0 / 255.0, 0.95);
const BUTTON_BORDER_COLOR: Color = Color::from_rgba(40.0 / 255.0, 38.0 / 255.0, 18.0 / 255.0, 0.9);

/// Button focus colour (`dbuicontrols.csv` form 28 controls 0..=10: pure yellow 255, 255, 0).
const BUTTON_FOCUS_COLOR: Color = Color::from_rgb8(255, 255, 0);

/// One button definition on form 28 (`dbuicontrols.csv` `in_game_options_form`, controls 0..=10).
pub struct ButtonDef {
    pub control: u32,
    pub key: &'static str,
    pub label_id: u32,
    pub help_id: u32,
    pub event: OptionsEvent,
    pub default_visible: bool,
    /// Fractional `[left, top, right, bottom]` in `0.0..=1.0`.
    pub rect: [f32; 4],
}

/// The eleven buttons in exact toolkit control order (controls 0..=10 of `in_game_options_form`).
pub const BUTTONS: [ButtonDef; 11] = [
    ButtonDef {
        control: 0,
        key: "return_to_game",
        label_id: string_ids::IDS_RETURN_TO_GAME,
        help_id: string_ids::IDS_CONTINUE_PLAYING_CURRENT_GAME,
        event: OptionsEvent::ReturnToGame,
        default_visible: true,
        rect: [0.3755, 0.4524, 0.6245, 0.4975],
    },
    ButtonDef {
        control: 1,
        key: "resign",
        label_id: string_ids::IDS_RESIGN,
        help_id: string_ids::IDS_RESIGN_CURRENT_GAME_AND_BECOME_OBSERVER,
        event: OptionsEvent::Resign,
        default_visible: true,
        rect: [0.2378, 0.3189, 0.4869, 0.3639],
    },
    ButtonDef {
        control: 2,
        key: "pause_unpause",
        label_id: string_ids::IDS_PAUSE_GAME,
        help_id: string_ids::IDS_PAUSE_UNPAUSE_GAME,
        event: OptionsEvent::Pause,
        default_visible: true,
        rect: [0.2378, 0.3856, 0.4869, 0.4307],
    },
    ButtonDef {
        control: 3,
        key: "restart_game",
        label_id: string_ids::IDS_RESTART_GAME,
        help_id: string_ids::IDS_RESTART_CURRENT_GAME,
        event: OptionsEvent::Restart,
        default_visible: true,
        rect: [0.5131, 0.3189, 0.7622, 0.3639],
    },
    ButtonDef {
        control: 4,
        key: "prev_messages",
        label_id: string_ids::IDS_PREVIOUS_MESSAGES,
        help_id: string_ids::IDS_DISPLAY_PREVIOUSLY_SENT_MESSAGES,
        event: OptionsEvent::PreviousMessages,
        default_visible: false,
        rect: [0.5131, 0.2354, 0.7622, 0.2805],
    },
    ButtonDef {
        control: 5,
        key: "play_saved_game",
        label_id: string_ids::IDS_PLAY_SAVED_GAME,
        help_id: string_ids::IDS_LOAD_PREVIOUSLY_SAVED_GAME,
        event: OptionsEvent::LoadSavedGame,
        default_visible: true,
        rect: [0.5131, 0.2521, 0.7622, 0.2972],
    },
    ButtonDef {
        control: 6,
        key: "play_scenario",
        label_id: string_ids::IDS_PLAY_SCENARIO,
        help_id: string_ids::IDS_HELP_LOAD_SCENARIO,
        event: OptionsEvent::LoadScenario,
        default_visible: true,
        rect: [0.5131, 0.3856, 0.7622, 0.4307],
    },
    ButtonDef {
        control: 7,
        key: "save_game",
        label_id: string_ids::IDS_SAVE_GAME,
        help_id: string_ids::IDS_SAVE_CURRENT_GAME_PLAY_CONTINUES,
        event: OptionsEvent::SaveGame,
        default_visible: true,
        rect: [0.2378, 0.2521, 0.4869, 0.2972],
    },
    ButtonDef {
        control: 8,
        key: "game_briefing",
        label_id: string_ids::IDS_GAME_BRIEFING,
        help_id: string_ids::IDS_DISPLAY_OBJECTIVES_FOR_CURRENT_GAME,
        event: OptionsEvent::Briefing,
        default_visible: false,
        rect: [0.5131, 0.3689, 0.7622, 0.4140],
    },
    ButtonDef {
        control: 9,
        key: "game_settings",
        label_id: string_ids::IDS_MENU_GAME_SETTINGS,
        help_id: string_ids::IDS_CHANGE_GAME_SETTINGS,
        event: OptionsEvent::Settings,
        default_visible: true,
        rect: [0.3755, 0.1853, 0.6245, 0.2304],
    },
    ButtonDef {
        control: 10,
        key: "exit_game",
        label_id: string_ids::IDS_QUIT_THIS_GAME,
        help_id: string_ids::IDS_QUIT_CURRENT_GAME_AND_VIEW,
        event: OptionsEvent::Exit,
        default_visible: true,
        rect: [0.3755, 0.1018, 0.6245, 0.1469],
    },
];

/// Messages produced by the pause menu widgets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    /// A button was pressed (carries its `menu::main_game_options` event code).
    Press(OptionsEvent),
    /// Pointer entered (`true`) or left (`false`) button index `n`.
    Hover(usize, bool),
}

/// Snapshot of localized labels, tooltips, visibility and mode flags read when form 28 opens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Texts {
    pub labels: Vec<String>,
    pub helps: Vec<String>,
    pub visible: [bool; 11],
    pub in_editor: bool,
    pub user_paused: bool,
}

impl Default for Texts {
    fn default() -> Self {
        Texts {
            labels: Vec::new(),
            helps: Vec::new(),
            visible: BUTTONS.map(|b| b.default_visible),
            in_editor: false,
            user_paused: false,
        }
    }
}

impl Texts {
    /// A human host in a running single-player skirmish uses the form's
    /// default button set. Only Pause changes when the game is paused.
    pub fn skirmish(mut string: impl FnMut(u32) -> String, paused: bool) -> Self {
        let labels = BUTTONS
            .iter()
            .map(|b| {
                let toggle = paused && b.event == OptionsEvent::Pause;
                string(if toggle { string_ids::IDS_UNPAUSE_GAME } else { b.label_id })
            })
            .collect();
        let helps = BUTTONS.iter().map(|b| string(b.help_id)).collect();
        Self { labels, helps, user_paused: paused, ..Self::default() }
    }

    /// Two synchronized remote players cannot independently restore the world.
    pub fn duel(string: impl FnMut(u32) -> String, paused: bool) -> Self {
        let mut texts = Self::skirmish(string, paused);
        texts.visible = BUTTONS.map(|b| {
            matches!(
                b.event,
                OptionsEvent::ReturnToGame
                    | OptionsEvent::Pause
                    | OptionsEvent::Resign
                    | OptionsEvent::Settings
                    | OptionsEvent::Exit
            )
        });
        texts
    }

    /// The buttons' texts, help strings and visibility from the screen's model `model`, as the menu's open
    /// (`menu::main_game_options`, `EEUIEMGOEOpenOptionsScreen`) set them over their rows' (`host`'s strings): Pause
    /// renamed Unpause in a paused game, Exit renamed Return to Editor with its help in the editor's test game, the
    /// host's and single player's buttons shown or hidden.
    #[cfg(not(target_os = "unknown"))]
    pub(crate) fn read(host: &mut impl OptionsHost, model: &Model, sim_world: &mut ee_sim::World) -> Texts {
        let mut string =
            |id: u32, sim_world: &mut ee_sim::World| String::from_utf8_lossy(&host.string(id, sim_world)).into_owned();
        let labels = BUTTONS
            .iter()
            .map(|b| {
                let set = model.label(b.control);
                if set.is_empty() {
                    string(b.label_id, sim_world)
                } else {
                    String::from_utf8_lossy(&set).into_owned()
                }
            })
            .collect();
        let helps =
            BUTTONS.iter().map(|b| string(model.string_id(b.control).unwrap_or(b.help_id), sim_world)).collect();
        let visible = BUTTONS.map(|b| model.shown(b.control).unwrap_or(b.default_visible));
        let in_editor = model.trigger(BUTTONS[10].control, super::nav::Trigger::ButtonUp)
            == Some(OptionsEvent::ReturnToEditor.into());
        let user_paused = !model.label(BUTTONS[2].control).is_empty();
        Texts { labels, helps, visible, in_editor, user_paused }
    }
}

/// Graphics assets for the pause menu (`eebackground` 3 x 2 parchment tiles and `EEGenericBack_gold.png`).
#[derive(Clone)]
pub struct Assets {
    background: iced_core::image::Handle,
    panel: PanelSkin,
    /// The controls' fonts (their `dbuicontrols` records).
    fonts: ScreenFonts,
}

impl Assets {
    /// The pictures the overlay uploads before the menu's first frame (its parchment: iced_wgpu would upload it on
    /// a worker and draw nothing of the menu for some frames, which in a halted multiplayer game, drawing a frame
    /// or two a second, lasted seconds; held while the menu is up, it is not uploaded again).
    pub fn preload_images(&self) -> Vec<iced_core::image::Handle> {
        vec![self.background.clone()]
    }

    #[cfg(test)]
    pub(crate) fn synthetic() -> Assets {
        Assets {
            background: theme::synthetic_background(220),
            panel: theme::synthetic_gold_panel_skin(),
            fonts: fonts(&UiDb::repo()).expect("form 28's fonts"),
        }
    }

    pub fn load(db: &UiDb) -> Result<Assets, String> {
        // `dbuiback.csv` row 161: `EEBackground.sst` is 3x2 tiles of 256x256 with active artwork in `0..640 x 0..480`.
        let stitched = theme::tiled_texture("eebackground", 3, 2)?;
        let cw = 640.min(stitched.logical_width());
        let ch = 480.min(stitched.logical_height());
        let background = stitched.cut(0..cw, 0..ch).into_handle();
        let panel = theme::load_gold_panel_skin()?;
        Ok(Assets { background, panel, fonts: fonts(db)? })
    }
}

/// In-game pause/options menu state on the graphics thread.
pub struct PauseMenu {
    assets: Assets,
    texts: Texts,
    help: Option<usize>,
    /// the pointer's rest (the tool tip's delay)
    pointer_rest: std::time::Duration,
    /// where the tool tip shows (the pointer when it matured)
    help_at: theme::HelpAnchor,
    /// The toolkit's fonts for the button texts (`toolkit_text`).
    fonts: FontCache,
}

/// The fonts of the menu's buttons, from their `dbuicontrols` records.
fn fonts(db: &UiDb) -> Result<ScreenFonts, String> {
    db.screen_fonts(&[(ScreenId::PauseMenu, &BUTTONS.map(|b| b.control))])
}
const BUTTON_BORDER: f32 = 2.0;

/// Scales a button's fractional rectangle to `size`.
pub(crate) fn button_rect(b: &ButtonDef, size: Size) -> Rectangle {
    theme::scale_frac_rect(b.rect, size)
}

impl PauseMenu {
    /// The scale the screen is drawn at (the frame's physical pixels per logical one): its text's drop shadow
    /// depends on it.
    pub fn set_render_scale(&mut self, scale: f32) {
        self.fonts.set_render_scale(scale);
    }

    /// The menu's pictures to upload before its first frame ([`Assets::preload_images`]).
    pub fn preload_images(&self) -> Vec<iced_core::image::Handle> {
        self.assets.preload_images()
    }

    pub fn new(assets: Assets, texts: Texts) -> PauseMenu {
        PauseMenu {
            assets,
            texts,
            help: None,
            pointer_rest: std::time::Duration::ZERO,
            help_at: theme::HelpAnchor::default(),
            fonts: FontCache::default(),
        }
    }

    /// How long the game's pointer has rested and where it is (the runtime's, each frame): the tool tip waits for
    /// [`HELP_DELAY`] and shows at the pointer of that frame ([`theme::HelpAnchor`]).
    pub fn set_pointer_rest(&mut self, rested: std::time::Duration, pointer: iced_core::Point) {
        self.pointer_rest = rested;
        self.help_at.frame(HELP_DELAY.shown(self.help_key(), rested), pointer);
    }

    /// The hovered button whose help waits (the runtime's help delay).
    pub fn help_key(&self) -> Option<theme::HelpKey> {
        self.help.map(|n| n as theme::HelpKey)
    }

    /// Refreshes texts and visibility when form 28 (re)opens.
    pub fn set_texts(&mut self, texts: Texts) {
        self.texts = texts;
        self.help = None;
    }

    /// Handles a widget message; returns the `menu::main_game_options` event code when a button is pressed.
    pub fn update(&mut self, message: Message) -> Option<OptionsEvent> {
        match message {
            Message::Press(event) => {
                self.help = None;
                Some(event)
            }
            Message::Hover(n, true) => {
                self.help = Some(n);
                None
            }
            Message::Hover(n, false) => {
                if self.help == Some(n) {
                    self.help = None;
                }
                None
            }
        }
    }

    /// Resolves the screen event for button index `n` (Exit becomes Return to Editor in editor test mode).
    pub(crate) fn event_for_button(&self, n: usize) -> OptionsEvent {
        if n == 10 && self.texts.in_editor {
            OptionsEvent::ReturnToEditor
        } else {
            BUTTONS[n].event
        }
    }

    /// Lays out form 28 at `size` (`R`: `iced_wgpu` in game or `iced_tiny_skia` in unit tests).
    pub fn view<R: UiRenderer + 'static>(&self, size: Size) -> Element<'_, Message, R> {
        let (sx, sy) = (size.width / DESIGN.width, size.height / DESIGN.height);
        // Form 28 is designed at 800x600 (`dbuiforms.csv`); `EEUIBGenericBackground` scales edges to 800x600.
        let (psx, psy) = (size.width / 800.0, size.height / 600.0);
        let mut layers: Vec<Element<'_, Message, R>> = Vec::new();

        // Tiled parchment interior (`dbuiback.csv` row 161: `EEBackground.sst`, 3 x 2) + gold ornate frame (row 141, op 0.0)
        let pr = theme::scale_frac_rect(PANEL_RECT, size);
        let bg = iced_widget::image(self.assets.background.clone())
            .width(Length::Fill)
            .height(Length::Fill)
            .content_fit(iced_core::ContentFit::Fill);
        layers.push(theme::place(bg, pr.x, pr.y, Length::Fixed(pr.width), Length::Fixed(pr.height)));
        let panel = SkinnedPanel::new(self.assets.panel.clone(), 0.0, true, psx, psy);
        layers.push(theme::place(panel, pr.x, pr.y, Length::Fixed(pr.width), Length::Fixed(pr.height)));

        // Visible buttons in exact toolkit control order (controls 0..=10)
        let base_btn_skin = FlatButtonSkin {
            background: BUTTON_BG_COLOR,
            pressed_background: BUTTON_PRESSED_BG_COLOR,
            border_color: BUTTON_BORDER_COLOR,
            font: theme::sans(iced_core::font::Weight::Normal),
            text_size: 18.0 * sy,
            text_color: Color::WHITE,
            focus_color: BUTTON_FOCUS_COLOR,
        };

        let designed_height = self.assets.fonts.designed_height(ScreenId::PauseMenu);
        let tk = TextLayout { fonts: &self.fonts, window_height: size.height, designed_height };
        for (n, b) in BUTTONS.iter().enumerate() {
            if !self.texts.visible[n] {
                continue;
            }
            let label = self.texts.labels.get(n).cloned().unwrap_or_default();
            let r = button_rect(b, size);
            let event = self.event_for_button(n);
            let mut btn_skin = base_btn_skin.clone();
            if n == 0 && self.help.is_none() {
                btn_skin.text_color = BUTTON_FOCUS_COLOR;
            }
            let placed = tk.button(
                &label,
                r,
                self.assets.fonts.of(ScreenId::PauseMenu, b.control),
                BUTTON_BORDER,
                btn_skin.text_color,
            );
            let button = FlatButton::new(btn_skin, b.key, label)
                .placed_label(placed)
                .on_press(Message::Press(event))
                .on_hover(move |over| Message::Hover(n, over));
            layers.push(theme::place(button, r.x, r.y, Length::Fixed(r.width), Length::Fixed(r.height)));
        }

        // The tool tip (`igo_tool_tips`, control 11: mFitRectToText) at the pointer, in the form (the form's
        // mUseToolTips; its database row below the panel is only where the label starts)
        let help = HELP_DELAY.shown(self.help, self.pointer_rest);
        if let Some(help) = help.and_then(|n| self.texts.helps.get(n)).filter(|h| !h.is_empty()) {
            if let Some(at) = self.help_at.at(self.help_key()) {
                let tip = container(
                    text(help.clone())
                        .size(12.0 * sy)
                        .font(theme::sans(iced_core::font::Weight::Normal))
                        .color(Color::BLACK),
                )
                .padding([2.0 * sy, 6.0 * sx])
                .style(|_| container::Style { background: Some(TOOLTIP_BG_COLOR.into()), ..Default::default() });
                let form = theme::scale_frac_rect(PANEL_RECT, size);
                layers.push(theme::help_popup_in(tip, at, Some(form)));
            }
        }

        Stack::with_children(layers).width(Length::Fill).height(Length::Fill).into()
    }
}

#[cfg(test)]
#[path = "pause_menu_tests.rs"]
mod tests;
