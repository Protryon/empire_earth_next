//! The in-game chat log / previous messages dialog (form 29, `chat_log_form`) in iced: the ornate silver panel
//! (`EEGenericBack`), title label, scrollable message log (formatted identically to `menu::chat::open_log`, or a
//! centered empty-state message), and Close button (`ChatLogEvent::Close`).

use super::ScreenId;
use ee_base::string_ids;
use ee_iced::{Element, FlatButton, PanelSkin, SkinnedPanel, UiRenderer};
use iced_core::{Border, Color, Length, Rectangle, Size};
use iced_widget::{container, mouse_area, opaque, scrollable, Space, Stack};

use super::theme::{self, DESIGN};
use super::toolkit_text::{self, Align, FontCache, TextLayout};
use super::ui_db::{ScreenFonts, UiDb};
use crate::menu::chat::ChatLogEvent;

/// Panel rectangle (`dbuiback.csv` `chat_log_bg`: fractional `[left, top, right, bottom]`).
pub(super) const PANEL_RECT: [f32; 4] = [0.10012516, 0.08347245, 0.9011264, 0.6761269];
/// Title label rectangle (`dbuicontrols.csv` control 0 `chat_log_text_label`).
const TITLE_RECT: [f32; 4] = [0.1001, 0.0918, 0.9011, 0.1252];
/// Message box rectangle (`dbuicontrols.csv` control 1 `chat_log_text_box`).
const LOG_BOX_RECT: [f32; 4] = [0.1377, 0.1369, 0.8636, 0.6010];
/// Close button rectangle (`dbuicontrols.csv` control 2 `chat_log_close_button`).
pub(crate) const CLOSE_BUTTON_RECT: [f32; 4] = [0.3442, 0.6177, 0.6571, 0.6511];

/// Messages produced by the chat log dialog widgets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    /// Close button pressed (dispatches `ChatLogEvent::Close`).
    Close,
    /// A mouse button pressed outside the dialog (form 29's rectangle): the form's mouse press events (19, 20) ran
    /// `ChatLogEvent::MousePressed`, which closes the log when the mouse is not inside the form.
    PressedOutside,
}

/// Snapshot of localized strings and the log's lines when form 29 opens.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Texts {
    pub title: String,
    pub close_label: String,
    pub empty_message: String,
    pub lines: Vec<String>,
}

/// Use the original log markers for local, remote and system messages.
pub(crate) fn line(sender: &[u8], text: &[u8], mine: bool) -> Vec<u8> {
    if sender.is_empty() {
        [b"  - ".as_slice(), text].concat()
    } else if mine {
        [b"  <".as_slice(), sender, b"> ", text].concat()
    } else {
        [b"  [".as_slice(), sender, b"] ", text].concat()
    }
}

impl Texts {
    /// The strings and the log's lines from its label in the screen's model (`log`, as the
    /// open event `menu::chat::open_log` wrote it: a line per entry; `centered`: the empty log's centred
    /// "no chat messages", which the view draws from `empty_message`).
    pub fn localized(mut string: impl FnMut(u32) -> String, log: &[u8], centered: bool) -> Texts {
        let title = string(string_ids::IDS_PREVIOUS_MESSAGES);
        let close_label = string(string_ids::IDS_CLOSE_7BDA);
        let empty_message = string(string_ids::IDS_NO_CHAT_MESSAGES);
        let lines = if centered {
            Vec::new()
        } else {
            log.split(|&b| b == b'\n')
                .filter(|line| !line.is_empty())
                .map(|line| String::from_utf8_lossy(line).into_owned())
                .collect()
        };
        Texts { title, close_label, empty_message, lines }
    }
}

/// The screen event of the dialog's control `control` (its form's control index: the fixture's `click`): Close.
#[cfg(not(target_os = "unknown"))]
pub(crate) fn control_event(control: u32) -> Option<ChatLogEvent> {
    (control == Control::Close.number()).then_some(ChatLogEvent::Close)
}

/// Graphics assets for the chat log dialog (`EEGenericBack.png`).
#[derive(Clone)]
pub struct Assets {
    panel: PanelSkin,
    /// The controls' fonts (their `dbuicontrols` records).
    fonts: ScreenFonts,
}

impl Assets {
    #[cfg(test)]
    pub(crate) fn synthetic() -> Assets {
        Assets { panel: theme::synthetic_panel_skin(), fonts: fonts(&UiDb::repo()).expect("form 29's fonts") }
    }

    pub fn load(db: &UiDb) -> Result<Assets, String> {
        let panel = theme::load_panel_skin()?;
        Ok(Assets { panel, fonts: fonts(db)? })
    }
}

/// Chat log dialog state on the graphics thread.
pub struct ChatLogDialog {
    assets: Assets,
    texts: Texts,
    /// The toolkit's fonts for the labels (`toolkit_text`).
    fonts: FontCache,
}

crate::menu::menu_event::screen_events! {
    /// The form's controls, by their `dbuicontrols` numbers.
    pub(crate) enum Control {
        Title = 0,
        /// The messages.
        Log = 1,
        Close = 2,
    }
}

/// The fonts of the dialog's text controls, from their `dbuicontrols` records.
fn fonts(db: &UiDb) -> Result<ScreenFonts, String> {
    db.screen_fonts(&[(ScreenId::ChatLog, &[Control::Title, Control::Log, Control::Close].map(Control::number))])
}
const LOG_BORDER: f32 = 1.0;

/// A placed text as an element (nothing when there is no text).
fn placed<'a, R: UiRenderer + 'static>(text: Option<ee_iced::PlacedText>) -> Element<'a, Message, R> {
    match text {
        Some(t) => t.into(),
        None => Space::new().into(),
    }
}

pub(crate) fn close_button_rect(size: Size) -> Rectangle {
    theme::scale_frac_rect(CLOSE_BUTTON_RECT, size)
}

impl ChatLogDialog {
    /// The scale the screen is drawn at (the frame's physical pixels per logical one): its text's drop shadow
    /// depends on it.
    pub fn set_render_scale(&mut self, scale: f32) {
        self.fonts.set_render_scale(scale);
    }

    pub fn new(assets: Assets, texts: Texts) -> ChatLogDialog {
        ChatLogDialog { assets, texts, fonts: FontCache::default() }
    }

    /// Refreshes title, labels and log lines when form 29 (re)opens.
    pub fn set_texts(&mut self, texts: Texts) {
        self.texts = texts;
    }

    /// Processes a widget message; returns `Some(ChatLogEvent::Close)` when Close is clicked or a mouse button is
    /// pressed outside the dialog.
    pub fn update(&mut self, message: Message) -> Option<ChatLogEvent> {
        match message {
            Message::Close | Message::PressedOutside => Some(ChatLogEvent::Close),
        }
    }

    /// Lays out form 29 at `size` (`R`: `iced_wgpu` in game or `iced_tiny_skia` in unit tests).
    pub fn view<R: UiRenderer + 'static>(&self, size: Size) -> Element<'_, Message, R> {
        let sy = size.height / DESIGN.height;
        // Form 29 is designed at 800x600 (`dbuiforms.csv`); `EEUIBGenericBackground` scales edges to 800x600.
        let (psx, psy) = (size.width / 800.0, size.height / 600.0);
        let mut layers: Vec<Element<'_, Message, R>> = Vec::new();

        // A press outside the form closes the log (`ChatLogEvent::MousePressed`): the whole screen under the dialog
        // takes the presses, and the form's rectangle (the panel's) keeps its own
        let outside = mouse_area(Space::new().width(Length::Fill).height(Length::Fill))
            .on_press(Message::PressedOutside)
            .on_right_press(Message::PressedOutside);
        layers.push(outside.into());
        let pr = theme::scale_frac_rect(PANEL_RECT, size);
        let inside = opaque(Space::new().width(Length::Fill).height(Length::Fill));
        layers.push(theme::place(inside, pr.x, pr.y, Length::Fixed(pr.width), Length::Fixed(pr.height)));

        // Olive-brown translucent panel fill (`dbuiback.csv` row 146: rgb(75,75,35), op 0.75) + ornate silver frame
        let fill = container(Space::new().width(Length::Fill).height(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(Color::from_rgba(75.0 / 255.0, 75.0 / 255.0, 35.0 / 255.0, 0.75).into()),
                ..Default::default()
            });
        layers.push(theme::place(fill, pr.x, pr.y, Length::Fixed(pr.width), Length::Fixed(pr.height)));
        let panel = SkinnedPanel::new(self.assets.panel.clone(), 0.0, true, psx, psy);
        layers.push(theme::place(panel, pr.x, pr.y, Length::Fixed(pr.width), Length::Fixed(pr.height)));

        // Title label (`chat_log_text_label`, control 0: `tahoma_16_bold`)
        let tr = theme::scale_frac_rect(TITLE_RECT, size);
        let fonts = &self.assets.fonts;
        let designed_height = fonts.designed_height(ScreenId::ChatLog);
        let tk = TextLayout { fonts: &self.fonts, window_height: size.height, designed_height };
        let title = placed(tk.label(
            &self.texts.title,
            tr,
            fonts.of(ScreenId::ChatLog, Control::Title.number()),
            0.0,
            Align::Center,
            false,
            Color::WHITE,
        ));
        layers.push(theme::place(title, tr.x, tr.y, Length::Fixed(tr.width), Length::Fixed(tr.height)));

        // Scrollable message box (`chat_log_text_box`, control 1: `bgOp=0.4`, `border=1`, centered empty state)
        let lr = theme::scale_frac_rect(LOG_BOX_RECT, size);
        let inner = Rectangle { width: lr.width - 2.0 * LOG_BORDER, height: lr.height - 2.0 * LOG_BORDER, ..lr };
        let log_content: Element<'_, Message, R> = match self.fonts.control(
            fonts.of(ScreenId::ChatLog, Control::Log.number()),
            lr,
            LOG_BORDER,
            size.height,
            designed_height,
        ) {
            Some(font) if self.texts.lines.is_empty() && !self.texts.empty_message.is_empty() => {
                // `menu::chat::open_log` centers `[No chat messages]` horizontally.
                let inset = 1.0;
                let text_w = font.measure(&self.texts.empty_message) as f32;
                let avail_w = (inner.width - 1.0 - 2.0 * inset).max(0.0);
                let x = (inset + (avail_w - text_w) * 0.5).floor();
                let mut glyphs = Vec::new();
                font.place(&self.texts.empty_message, x, inset + font.ascent() as f32, &mut glyphs);
                font.text(glyphs, Color::WHITE).width(Length::Fill).height(Length::Fill).into()
            }
            Some(font) if !self.texts.lines.is_empty() => {
                let body = self.texts.lines.join("\n");
                let (glyphs, height) = toolkit_text::multi_line_label(&font, &body, inner, 0.0, false);
                scrollable(font.text(glyphs, Color::WHITE).width(Length::Fill).height(Length::Fixed(height)))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .into()
            }
            _ => Space::new().into(),
        };
        let log_box = theme::bevel_frame(
            container(log_content)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(|_| container::Style {
                    background: Some(Color::from_rgba(0.0, 0.0, 0.0, 0.4).into()),
                    border: Border::default(),
                    ..Default::default()
                })
                .into(),
            LOG_BORDER,
            true,
        );
        layers.push(theme::place(log_box, lr.x, lr.y, Length::Fixed(lr.width), Length::Fixed(lr.height)));

        // Close button (`chat_log_close_button`, control 2: `bgOp=0.5`, `tahoma_12_bold`)
        let cr = close_button_rect(size);
        let mut close_skin = theme::flat_button_skin(0.5, 14.0 * sy);
        close_skin.font = theme::sans(iced_core::font::Weight::Bold);
        close_skin.border_color = Color::from_rgba(0.5, 0.5, 0.5, 0.4);
        let close_btn = FlatButton::new(close_skin, "close", self.texts.close_label.clone())
            .placed_label(tk.button(
                &self.texts.close_label,
                cr,
                fonts.of(ScreenId::ChatLog, Control::Close.number()),
                1.0,
                Color::WHITE,
            ))
            .on_press(Message::Close);
        layers.push(theme::place(close_btn, cr.x, cr.y, Length::Fixed(cr.width), Length::Fixed(cr.height)));

        Stack::with_children(layers).width(Length::Fill).height(Length::Fill).into()
    }
}

#[cfg(test)]
#[path = "chat_log_tests.rs"]
mod tests;
