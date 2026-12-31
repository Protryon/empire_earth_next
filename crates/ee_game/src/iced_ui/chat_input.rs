//! The In-Game Chat Input Popup dialog (form 18, `chat_in_game_pop_up_dialog`) in iced: the ornate silver bar
//! (`EEGenericBack`), "Chat:" label, text input box (Enter sends via `ChatEvent::Send`), and four recipient
//! radio buttons (Allies, All, Enemies, Custom; hidden for observers). All actions dispatch through
//! `menu::chat`.

use super::ScreenId;
use ee_base::string_ids;
use ee_iced::{Element, PanelSkin, ProbeWrap, SkinnedPanel, SkinnedToggle, ToggleSkin, UiRenderer};
use iced_core::{Border, Color, Length, Size};
use iced_widget::{container, text_input, Space, Stack};

use super::theme::{self, DESIGN};
use super::toolkit_text::{Align, FontCache, TextLayout, ToggleBox};
use super::ui_db::{ScreenFonts, UiDb};
use crate::menu::chat::ChatEvent;
#[cfg(not(target_os = "unknown"))]
use crate::menu::chat::ChatInputView;

pub const INPUT_ID: &str = "chat_input";

crate::menu::menu_event::screen_events! {
    /// The form's controls beside the recipients' radio buttons, by their `dbuicontrols` numbers.
    pub(crate) enum Control {
        Title = 0,
        /// The typed line.
        Edit = 1,
    }
}

/// Fractional rectangles from `dbuiback.csv` and `dbuicontrols.csv`.
pub(super) const RECT_PANEL: [f32; 4] = [0.23028786, 0.6327212, 0.76971215, 0.72621036];
const RECT_TITLE: [f32; 4] = [0.23779725, 0.6427379, 0.32415518, 0.6828047];
pub(crate) const RECT_EDIT: [f32; 4] = [0.3266583, 0.6427379, 0.76220274, 0.6828047];
const RECT_RADIOS: [[f32; 4]; 4] = [
    [0.23779725, 0.6844741, 0.36795995, 0.7161937], // control 2: ally
    [0.36921152, 0.6844741, 0.4993742, 0.7161937],  // control 3: all
    [0.5006258, 0.6844741, 0.6307885, 0.7161937],   // control 4: enemy
    [0.63204, 0.6844741, 0.76220274, 0.7161937],    // control 5: custom
];

/// Chat recipient channel (matches controls 2..=5 in toolkit order).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Recipient {
    Allies,
    #[default]
    All,
    Enemies,
    Custom,
}

impl Recipient {
    /// The number the player's chat type has in the game and in its message.
    pub(crate) const fn chat_type(self) -> u32 {
        match self {
            Recipient::All => 0,
            Recipient::Allies => 1,
            Recipient::Enemies => 2,
            Recipient::Custom => 3,
        }
    }
}

/// The simulation decides which humans can hear each channel. In crossplay
/// the human player IDs are 1 through the peer count, ahead of all computers.
#[derive(Clone, Copy, Debug, Default)]
pub struct Audience {
    channels: [u16; 4],
    others: u16,
    local: u8,
}

impl Audience {
    pub fn duel(frame: &ee_match_api::Frame) -> Self {
        let mut audience = Self { local: frame.local, ..Default::default() };
        let mut found_local = false;
        for (i, player) in frame.players.iter().filter(|player| player.human).enumerate() {
            if i >= 16 || usize::from(player.id) != i + 1 {
                return Self::default();
            }
            if player.id == frame.local {
                found_local = true;
                continue;
            }
            audience.others |= 1 << i;
            for (mask, include) in audience.channels.iter_mut().zip(player.chat_channels) {
                if include {
                    *mask |= 1 << i;
                }
            }
        }
        if !found_local {
            return Self::default();
        }
        audience
    }
}

pub enum MatchLine {
    Local(String),
    Room(String),
    Selected { text: String, peers: u16, local: u8, humans: usize },
}

impl Recipient {
    pub const ALL: [Recipient; 4] = [Recipient::Allies, Recipient::All, Recipient::Enemies, Recipient::Custom];

    /// Tab follows the order of the four radio buttons.
    pub fn cycled(self, backwards: bool) -> Self {
        Self::ALL[(self.index() + if backwards { 3 } else { 1 }) % 4]
    }

    pub const fn key(self) -> &'static str {
        match self {
            Recipient::Allies => "ally",
            Recipient::All => "all",
            Recipient::Enemies => "enemy",
            Recipient::Custom => "custom",
        }
    }

    /// The number of its radio button's `dbuicontrols` row.
    pub const fn control(self) -> u32 {
        match self {
            Recipient::Allies => 2,
            Recipient::All => 3,
            Recipient::Enemies => 4,
            Recipient::Custom => 5,
        }
    }

    pub const fn event(self) -> ChatEvent {
        match self {
            Recipient::Allies => ChatEvent::ToAllies,
            Recipient::All => ChatEvent::ToAll,
            Recipient::Enemies => ChatEvent::ToEnemies,
            Recipient::Custom => ChatEvent::ToCustom,
        }
    }

    pub const fn index(self) -> usize {
        match self {
            Recipient::Allies => 0,
            Recipient::All => 1,
            Recipient::Enemies => 2,
            Recipient::Custom => 3,
        }
    }
}

/// Messages produced by the Chat Input dialog widgets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    /// Text in the chat edit box changed.
    EditText(String),
    /// User submitted the chat message (Enter).
    Send,
    /// User cancelled / closed the chat popup (Escape).
    Cancel,
    /// User clicked a recipient radio button.
    SelectRecipient(Recipient),
}

/// Actions sent from the graphics thread back to the UI thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// The typed text into the edit box (control 1) of the screen's model.
    SetEditText(String),
    /// The recipient's radio button checked on the screen's model (its check fires `ChatEvent::To*`).
    SelectRecipient(Recipient),
    /// Dispatch a `menu::chat` event (`ChatEvent::Send` / `ChatEvent::Escape`).
    Event(ChatEvent),
}

/// Snapshot of localized strings, initial text, recipient channel, and observer status (read on the UI thread).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub title: String,
    pub radio_labels: [String; 4],
    pub text: String,
    pub recipient: Recipient,
    pub is_observer: bool,
}

impl Snapshot {
    pub fn localized(mut string: impl FnMut(u32) -> String, recipient: Recipient) -> Self {
        Self {
            title: string(string_ids::IDS_MENU_CHAT),
            radio_labels: [
                string_ids::IDS_MENU_ALLIES,
                string_ids::IDS_MENU_ALL,
                string_ids::IDS_MENU_ENEMIES,
                string_ids::IDS_MENU_CUSTOM,
            ]
            .map(string),
            recipient,
            ..Self::default()
        }
    }

    /// Reads labels, initial edit text, observer flag, and active recipient radio from `host`.
    #[cfg(not(target_os = "unknown"))]
    pub(crate) fn read(host: &mut impl ChatInputView, sim_world: &mut ee_sim::World) -> Snapshot {
        let text = String::from_utf8_lossy(&host.typed()).into_owned();
        let is_observer = host.observer(sim_world);
        let recipient = [Recipient::Allies, Recipient::Enemies, Recipient::Custom]
            .into_iter()
            .find(|&recipient| host.checked(recipient))
            .unwrap_or(Recipient::All);

        Snapshot {
            text,
            is_observer,
            ..Self::localized(|id| String::from_utf8_lossy(&host.string(id, sim_world)).into_owned(), recipient)
        }
    }
}

/// Graphics assets for the Chat Input dialog (`EEGenericBack.png` and `uicontrols.png` radio skin).
#[derive(Clone)]
pub struct Assets {
    panel: PanelSkin,
    radio: ToggleSkin,
    /// The controls' fonts (their `dbuicontrols` records).
    fonts: ScreenFonts,
}

impl Assets {
    #[cfg(test)]
    pub(crate) fn synthetic() -> Assets {
        Assets {
            panel: theme::synthetic_panel_skin(),
            radio: theme::synthetic_control_skins().radio,
            fonts: fonts(&UiDb::repo()).expect("form 18's fonts"),
        }
    }

    pub fn load(db: &UiDb) -> Result<Assets, String> {
        let panel = theme::load_panel_skin()?;
        let radio = theme::load_control_skins()?.radio;
        Ok(Assets { panel, radio, fonts: fonts(db)? })
    }
}

/// Chat Input Popup dialog state on the graphics thread.
pub struct ChatInputDialog {
    assets: Assets,
    snapshot: Snapshot,
    /// The toolkit's fonts for the labels (`toolkit_text`).
    fonts: FontCache,
}

/// The fonts of the dialog's text controls, from their `dbuicontrols` records.
fn fonts(db: &UiDb) -> Result<ScreenFonts, String> {
    let mut controls = vec![Control::Title.number()];
    controls.extend(Recipient::ALL.map(|r| r.control()));
    db.screen_fonts(&[(ScreenId::ChatInput, &controls)])
}

/// A placed text as an element (nothing when there is no text).
fn placed<'a, R: UiRenderer + 'static>(text: Option<ee_iced::PlacedText>) -> Element<'a, Message, R> {
    match text {
        Some(t) => t.into(),
        None => Space::new().into(),
    }
}

#[cfg(test)]
pub(crate) fn radio_rect(recipient: Recipient, size: Size) -> iced_core::Rectangle {
    theme::scale_frac_rect(RECT_RADIOS[recipient.index()], size)
}

#[cfg(test)]
pub(crate) fn edit_rect(size: Size) -> iced_core::Rectangle {
    theme::scale_frac_rect(RECT_EDIT, size)
}

impl ChatInputDialog {
    /// The scale the screen is drawn at (the frame's physical pixels per logical one): its text's drop shadow
    /// depends on it.
    pub fn set_render_scale(&mut self, scale: f32) {
        self.fonts.set_render_scale(scale);
    }

    pub fn new(assets: Assets, snapshot: Snapshot) -> Self {
        ChatInputDialog { assets, snapshot, fonts: FontCache::default() }
    }

    /// Replaces the snapshot when form 18 (re)opens.
    pub fn set_snapshot(&mut self, snapshot: Snapshot) {
        self.snapshot = snapshot;
    }

    pub fn text(&self) -> &str {
        &self.snapshot.text
    }

    pub fn recipient(&self) -> Recipient {
        self.snapshot.recipient
    }

    pub fn match_line(&self, audience: Audience) -> Option<MatchLine> {
        let text: String = self.text().trim().chars().take(256).collect();
        if text.is_empty() {
            return None;
        }
        let peers = audience.channels[self.recipient().chat_type() as usize];
        Some(if peers == 0 {
            MatchLine::Local(text)
        } else if peers == audience.others {
            MatchLine::Room(text)
        } else {
            MatchLine::Selected {
                text,
                peers,
                local: audience.local,
                humans: audience.others.count_ones() as usize + 1,
            }
        })
    }

    /// Use the installed desktop parser. Only a numeric game command enters
    /// the saved journal, so a change of language cannot change a replay.
    pub fn local_line(game: &mut ee_play::game::Game, text: &str, string: impl Fn(u32) -> Vec<u8>) -> Vec<String> {
        use ee_data::cheat_codes::{Codes, Input};
        if !game.frame.cheats_enabled || !game.frame.result.is_empty() {
            return Vec::new();
        }
        let mut parameter = 0;
        match Codes::new(&string).parse(text.as_bytes(), &mut parameter, || false) {
            Input::Goto(at) if at.iter().all(|v| v.is_finite()) => game.camera.jump(&game.terrain, at),
            Input::Find(id) => {
                if let Some(a) = game.get(id) {
                    let at = [a.pos[0], a.pos[1]];
                    game.camera.jump(&game.terrain, at);
                }
            }
            Input::Code(code) if code != 0 && game.orders.len() < 64 => {
                game.orders.push(ee_match_api::Order {
                    kind: "cheat".into(),
                    cheat: Some([code, parameter]),
                    ..Default::default()
                });
                if code == 0x17 {
                    return Codes::list(string).into_iter().map(|s| String::from_utf8_lossy(&s).into_owned()).collect();
                }
            }
            _ => {}
        }
        Vec::new()
    }

    /// Processes a widget message and returns actions for the UI thread.
    pub fn update(&mut self, message: Message) -> Vec<Action> {
        match message {
            Message::EditText(text) => {
                self.snapshot.text = text.clone();
                vec![Action::SetEditText(text)]
            }
            Message::Send => vec![Action::SetEditText(self.snapshot.text.clone()), Action::Event(ChatEvent::Send)],
            Message::Cancel => vec![Action::Event(ChatEvent::Escape)],
            Message::SelectRecipient(r) => {
                self.snapshot.recipient = r;
                vec![Action::SelectRecipient(r)]
            }
        }
    }

    /// Lays out form 18 at `size` (`R`: `iced_wgpu` in game or `iced_tiny_skia` in unit tests).
    /// Probed widgets in toolkit control order: chat_input (1), then radios ally (2), all (3), enemy (4), custom (5)
    /// when not an observer.
    pub fn view<R: UiRenderer + 'static>(&self, size: Size) -> Element<'_, Message, R> {
        let (sx, sy) = (size.width / DESIGN.width, size.height / DESIGN.height);
        // Form 18 is designed at 800x600 (`dbuiforms.csv`); `EEUIBGenericBackground` scales edges to 800x600.
        let (psx, psy) = (size.width / 800.0, size.height / 600.0);
        let mut layers: Vec<Element<'_, Message, R>> = Vec::new();

        // Silver-framed panel (`dbuiback.csv` row 44: `attr=(1,0,0)` small corners, opacity 0.5)
        let pr = theme::scale_frac_rect(RECT_PANEL, size);
        let panel = SkinnedPanel::new(self.assets.panel.clone(), 0.5, false, psx, psy);
        layers.push(theme::place(panel, pr.x, pr.y, Length::Fixed(pr.width), Length::Fixed(pr.height)));

        // Title label (`chat_title`, control 0: `tahoma_16_bold`, right-aligned)
        let tr = theme::scale_frac_rect(RECT_TITLE, size);
        let fonts = &self.assets.fonts;
        let designed_height = fonts.designed_height(ScreenId::ChatInput);
        let tk = TextLayout { fonts: &self.fonts, window_height: size.height, designed_height };
        let title = placed(tk.label(
            &self.snapshot.title,
            tr,
            fonts.of(ScreenId::ChatInput, Control::Title.number()),
            0.0,
            Align::Right,
            false,
            Color::WHITE,
        ));
        layers.push(theme::place(title, tr.x, tr.y, Length::Fixed(tr.width), Length::Fixed(tr.height)));

        // Chat edit box (`chat_text_edit_box`, control 1: solid black fill with silver border)
        let er = theme::scale_frac_rect(RECT_EDIT, size);
        let input = text_input("", &self.snapshot.text)
            .id(INPUT_ID)
            .size(15.0 * sy)
            .font(theme::sans(iced_core::font::Weight::Normal))
            .padding([4.0 * sy, 6.0 * sx])
            .style(|_theme, _status| text_input::Style {
                background: Color::BLACK.into(),
                border: Border::default(),
                icon: Color::WHITE,
                placeholder: Color::from_rgba(1.0, 1.0, 1.0, 0.5),
                value: Color::WHITE,
                selection: Color::from_rgb8(0, 80, 200),
            })
            .on_input(Message::EditText)
            .on_submit(Message::Send);
        let input_inner = container(input)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_y(Length::Fill)
            .style(|_| container::Style { background: Some(Color::BLACK.into()), ..Default::default() });
        let input_box = theme::bevel_frame(input_inner.into(), 2.0, true);
        layers.push(theme::place(
            ProbeWrap::new("chat_input", "", input_box),
            er.x,
            er.y,
            Length::Fixed(er.width),
            Length::Fixed(er.height),
        ));

        // Recipient radio buttons (controls 2..=5; hidden for observers)
        if !self.snapshot.is_observer {
            let mut radio_skin = self.assets.radio.clone();
            radio_skin.text_size = 13.5 * sy;
            radio_skin.icon_size = 20.0;
            for recipient in Recipient::ALL {
                let rr = theme::scale_frac_rect(RECT_RADIOS[recipient.index()], size);
                let checked = self.snapshot.recipient == recipient;
                let label = self.snapshot.radio_labels[recipient.index()].clone();
                let placed_label = tk.toggle(
                    &label,
                    rr,
                    fonts.of(ScreenId::ChatInput, recipient.control()),
                    0.0,
                    ToggleBox::Column(20.0),
                    Color::WHITE,
                );
                let toggle = SkinnedToggle::new(radio_skin.clone(), recipient.key(), label, checked)
                    .placed_label(placed_label)
                    .on_press(Message::SelectRecipient(recipient));
                layers.push(theme::place(toggle, rr.x, rr.y, Length::Fixed(rr.width), Length::Fixed(rr.height)));
            }
        }

        Stack::with_children(layers).width(Length::Fill).height(Length::Fill).into()
    }
}

#[cfg(test)]
#[path = "chat_input_tests.rs"]
mod tests;
