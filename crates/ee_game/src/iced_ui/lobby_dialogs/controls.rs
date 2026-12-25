//! The controls the dialogs share, in the lobby's skin.

use super::*;

impl LobbyDialogsScreen {
    /// A lobby label (white `DefaultFont`, centred vertically) at `rect` (1024 x 768).
    pub(super) fn push_lobby_label<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        label: &str,
        rect: [f32; 4],
        size: Size,
        sy: f32,
    ) {
        layers.push(place_design(
            rect,
            size,
            container(
                text(label.to_owned())
                    .size((12.0 * sy).max(9.0))
                    .font(theme::sans(iced_core::font::Weight::Normal))
                    .color(Color::WHITE),
            )
            .height(Length::Fill)
            .align_y(alignment::Vertical::Center),
        ));
    }

    /// A lobby prompt's frame, title, close button and separator (GenericDialog.cfg, as [`Self::push_lobby_box`]).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn push_lobby_frame<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        frame: [f32; 4],
        title: &str,
        close: Message,
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        self.push_list_dialog_frame(layers, frame, title, Some(close), size, sx, sy);
    }

    /// GenericDialog.cfg's frame as the lobby draws it around a list dialog (measured at 1024 x 768): the dialog
    /// back, the title (TitleFont) 30 in and 8 down (its glyphs 12 down), the close button (none on the connect dialog) 30 in from the
    /// right and 10 down, the etched rule 27 down from 25 in to 55 from the right.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn push_list_dialog_frame<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        frame: [f32; 4],
        title: &str,
        close: Option<Message>,
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        let skin = &self.assets.skin;
        let [left, top, right, _] = frame;
        layers.push(place_design(frame, size, NineSlicePanel::new(skin.dialog_back.clone(), sx, sy)));
        layers.push(place_design(
            [left + 30.0, top + 8.0, right - 57.0, top + 28.0],
            size,
            self.lobby_text(title, LobbyFontId::Title, sy, Color::WHITE),
        ));
        if let Some(close) = close {
            layers.push(place_design(
                [right - 50.0, top + 10.0, right - 30.0, top + 30.0],
                size,
                LobbySpriteButton::new(skin.close_button.clone(), Some(close)),
            ));
        }
        layers.push(place_design([left + 25.0, top + 27.0, right - 55.0, top + 30.0], size, EtchedSeparator));
    }

    /// A lobby input (InputBox in a sunken black frame) at `rect` (1024 x 768).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn push_lobby_input<'a, R: UiRenderer + 'static>(
        layers: &mut Vec<Element<'a, Message, R>>,
        key: &'static str,
        value: &'a str,
        on_input: fn(String) -> Message,
        on_submit: Message,
        rect: [f32; 4],
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        // the lobby's InputBox: a 2-pixel sunken bevel
        layers.push(place_design(rect, size, SunkenFrame3D { thickness: 2.0, fill: Some(Color::BLACK) }));
        let input = text_input("", value)
            .on_input(on_input)
            .on_submit(on_submit)
            .size(LobbyFonts::installed().get(LobbyFontId::Default).px(sy) as f32)
            .font(theme::sans(iced_core::font::Weight::Normal))
            .padding([2.0 * sy, 5.0 * sx])
            .style(|_, _| text_input::Style {
                background: iced_core::Background::Color(Color::TRANSPARENT),
                border: iced_core::Border::default(),
                icon: Color::WHITE,
                placeholder: MUTED_TEXT,
                value: Color::WHITE,
                selection: Color::from_rgb8(49, 106, 197),
            });
        layers.push(place_design(rect, size, ProbeWrap::new(key, value.to_owned(), input)));
    }

    /// An option button of a lobby dialog (enabled when `on_press` is given).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn push_lobby_button<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        key: &'static str,
        label: &str,
        on_press: Option<Message>,
        rect: [f32; 4],
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        self.push_option_button(layers, key, label, on_press, rect, size, sx, sy);
    }

    /// The lobby's option button (`OptionButton`: translucent, MediumFont).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn push_option_button<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        key: &'static str,
        label: &str,
        on_press: Option<Message>,
        rect: [f32; 4],
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        let medium = self.assets.fonts.get(LobbyFontId::Medium);
        let width = theme::scale_rect(rect, size).width;
        let btn: Element<'a, Message, R> =
            LobbyButton::new(self.assets.skin.option_button.clone(), label.to_owned(), medium.px(sy) as f32, sx, sy)
                .translucent(true)
                .lobby_font(&self.fonts, medium, sy, width)
                .on_press_maybe(on_press)
                .into();
        layers.push(place_design(rect, size, ProbeWrap::new(key, label.to_owned(), btn)));
    }
}

// =====================================================================================================================
// Shared View Helpers
// =====================================================================================================================

/// A lobby list's text (DefaultFont, `px` high).
pub(super) fn lobby_text<'a, R: UiRenderer + 'static>(
    value: &str,
    px: f32,
    color: Color,
) -> iced_widget::Text<'a, iced_core::Theme, R> {
    text(value.to_owned()).size(px.max(8.0)).font(theme::sans(iced_core::font::Weight::Normal)).color(color)
}

/// One selectable row of a lobby list at `rect` (1024 x 768), its text `LOBBY_LIST_TEXT_LEFT` in. The lobby's
/// lists select in their SelectionColor, black on their black: a selected row looks as the others.
#[allow(clippy::too_many_arguments)]
pub(super) fn lobby_list_row<'a, R: UiRenderer + 'static>(
    rect: [f32; 4],
    size: Size,
    sx: f32,
    selected: bool,
    on_press: Message,
    key: Option<&'static str>,
    label: String,
    cells: impl Into<Element<'a, Message, R>>,
) -> Element<'a, Message, R> {
    place_design(rect, size, lobby_list_item(sx, selected, on_press, key, label, cells))
}

fn lobby_list_item<'a, R: UiRenderer + 'static>(
    sx: f32,
    selected: bool,
    on_press: Message,
    key: Option<&'static str>,
    label: String,
    cells: impl Into<Element<'a, Message, R>>,
) -> Element<'a, Message, R> {
    let row_button = button(
        container(cells)
            .padding(iced_core::Padding { left: (LOBBY_LIST_TEXT_LEFT - 3.0) * sx, ..Default::default() })
            .height(Length::Fill)
            .align_y(alignment::Vertical::Center),
    )
    .on_press(on_press)
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(0)
    .style(move |_, _| button::Style {
        background: selected.then_some(LOBBY_LIST_SELECTION.into()),
        text_color: Color::WHITE,
        ..Default::default()
    });
    match key {
        Some(key) => ProbeWrap::new(key, label, row_button).into(),
        None => row_button.into(),
    }
}

/// The lobby's lists' SelectionColor background (black).
const LOBBY_LIST_SELECTION: Color = Color::BLACK;

pub(super) fn centered_title<'a, R: UiRenderer + 'static>(title: &str, sy: f32, font: Font) -> Element<'a, Message, R> {
    container(text(title.to_owned()).size((20.0 * sy).max(12.0)).font(font).color(TITLE_GOLD))
        .width(Length::Fill)
        .align_x(alignment::Horizontal::Center)
        .into()
}

pub(super) fn scaled_button_skin(skin: &ButtonSkin, sy: f32) -> ButtonSkin {
    let mut s = skin.clone();
    s.text_size = (16.0 * sy).max(11.0);
    s
}

pub(super) fn place_rect<'a, M: 'a, R: UiRenderer + 'a>(
    content: impl Into<Element<'a, M, R>>,
    rect: iced_core::Rectangle,
) -> Element<'a, M, R> {
    theme::place(content, rect.x, rect.y, Length::Fixed(rect.width), Length::Fixed(rect.height))
}

pub(super) fn input_style(_theme: &iced_core::Theme, status: text_input::Status) -> text_input::Style {
    let border_color = match status {
        text_input::Status::Focused { .. } => TITLE_GOLD,
        text_input::Status::Hovered => Color::WHITE,
        _ => theme::CONTROL_BORDER_COLOR,
    };
    text_input::Style {
        background: INPUT_BG.into(),
        border: Border { color: border_color, width: 1.0, radius: 0.0.into() },
        icon: Color::WHITE,
        placeholder: MUTED_TEXT,
        value: Color::WHITE,
        selection: ROW_SELECTED_BG,
    }
}
