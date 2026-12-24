//! The lobby's colours and the styles of its rows and input fields.

use super::*;

/// Palette constants matching Empire Earth's lobby visual language.
const TITLE_GOLD: Color = Color::from_rgb8(236, 201, 8);

pub(super) const SUBHEADER_COLOR: Color = Color::from_rgb8(218, 202, 160);

pub(super) const MUTED_TEXT: Color = Color::from_rgb8(170, 175, 182);

pub(super) const ERROR_RED: Color = Color::from_rgb8(240, 100, 100);

pub(super) const SYSTEM_CHAT_COLOR: Color = Color::from_rgb8(240, 205, 90);

pub(super) const WHISPER_COLOR: Color = Color::from_rgb8(175, 130, 245);

pub(super) const MOTD_COLOR: Color = Color::from_rgb8(110, 215, 240);

pub(super) const TIMESTAMP_COLOR: Color = Color::from_rgb8(135, 145, 158);

pub(super) const STATUS_OPEN_COLOR: Color = Color::from_rgb8(110, 225, 130);

pub(super) const STATUS_PROGRESS_COLOR: Color = Color::from_rgb8(235, 175, 70);

pub(super) const STATUS_FULL_COLOR: Color = Color::from_rgb8(220, 95, 95);

pub(super) const BADGE_MOD_COLOR: Color = Color::from_rgb8(245, 195, 65);

pub(super) const BADGE_FRIEND_COLOR: Color = Color::from_rgb8(110, 225, 130);

const ROW_SELECTED_BG: Color = skin::HILIGHT_BG;

const ROW_HOVER_BG: Color = Color::from_rgba(0.19, 0.42, 0.77, 0.45);

const ROW_ALT_BG: Color = Color::from_rgba(0.05, 0.07, 0.10, 0.45);

pub(super) const INPUT_BG: Color = Color::BLACK;

pub(super) const MODAL_BACKDROP: Color = Color::from_rgba(0.0, 0.0, 0.0, 0.65);

pub(super) const LOGIN_PANEL_BG: Color = Color::from_rgba(13.0 / 255.0, 13.0 / 255.0, 13.0 / 255.0, 0.5);

pub(super) const LOGIN_TITLE_COLOR: Color = Color::from_rgb8(0xFF, 0xFF, 0x55);

pub(super) const MOTD_LINE_COLOR: Color = Color::from_rgb8(0xB0, 0xB0, 0xB0);

pub(super) fn row_button_style(
    selected: bool,
    alt: bool,
) -> impl Fn(&iced_core::Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = if selected {
            ROW_SELECTED_BG
        } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
            ROW_HOVER_BG
        } else if alt {
            ROW_ALT_BG
        } else {
            Color::TRANSPARENT
        };
        button::Style {
            background: Some(bg.into()),
            text_color: Color::WHITE,
            border: Border {
                color: if selected { TITLE_GOLD } else { Color::TRANSPARENT },
                width: if selected { 1.0 } else { 0.0 },
                radius: 0.0.into(),
            },
            ..Default::default()
        }
    }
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

pub(super) fn transparent_input_style(_theme: &iced_core::Theme, _status: text_input::Status) -> text_input::Style {
    text_input::Style {
        background: Color::TRANSPARENT.into(),
        border: Border::default(),
        icon: Color::WHITE,
        placeholder: MUTED_TEXT,
        value: Color::WHITE,
        selection: ROW_SELECTED_BG,
    }
}
