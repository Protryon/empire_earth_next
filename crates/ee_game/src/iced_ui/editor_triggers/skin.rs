//! The looks of the parchment's buttons, boxes and headings.

use super::*;

pub(super) fn parchment_editor_skin(sx: f32, sy: f32) -> EditorWidgetSkin {
    EditorWidgetSkin {
        background: Color::from_rgba(0.0, 0.0, 0.0, 0.40),
        row_background: Color::from_rgba(0.0, 0.0, 0.0, 0.35),
        row_alt_background: Color::from_rgba(0.0, 0.0, 0.0, 0.45),
        selected_background: Color::from_rgb8(0, 0, 255),
        hover_background: Color::from_rgba(0.0, 0.0, 0.55, 0.65),
        control_background: Color::from_rgba(0.0, 0.0, 0.0, 0.45),
        border_color: Color::from_rgba(0.75, 0.75, 0.75, 0.65),
        accent_color: Color::from_rgb8(255, 248, 32),
        text_color: Color::from_rgb8(255, 248, 32),
        muted_text_color: Color::from_rgb8(245, 225, 145),
        selected_text_color: Color::from_rgb8(255, 248, 32),
        font: theme::sans(iced_core::font::Weight::Normal),
        text_size: (11.0 * sy).clamp(9.0, 15.0),
        row_height: (19.0 * sy).clamp(15.0, 26.0),
        indent_px: (10.0 * sx).clamp(6.0, 18.0),
    }
}

pub(super) fn parchment_btn_skin(sy: f32, active: bool) -> FlatButtonSkin {
    FlatButtonSkin {
        background: if active { Color::from_rgba(0.0, 0.0, 0.0, 0.58) } else { Color::from_rgba(0.0, 0.0, 0.0, 0.40) },
        pressed_background: Color::from_rgba(0.0, 0.0, 0.0, 0.70),
        border_color: if active {
            Color::from_rgba(0.85, 0.85, 0.85, 0.85)
        } else {
            Color::from_rgba(0.65, 0.65, 0.65, 0.60)
        },
        font: theme::sans(iced_core::font::Weight::Normal),
        text_size: (11.0 * sy).clamp(8.5, 15.0),
        text_color: Color::from_rgb8(255, 248, 32),
        focus_color: theme::BUTTON_FOCUS_COLOR,
    }
}

pub(super) fn parchment_box_style() -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.40))),
        border: Border { color: Color::from_rgba(0.75, 0.75, 0.75, 0.65), width: 1.0, radius: 0.0.into() },
        ..container::Style::default()
    }
}

pub(super) fn section_heading<'a, M: 'a, R: UiRenderer + 'a>(title: &str, sy: f32) -> Element<'a, M, R> {
    text(title.to_string())
        .font(theme::sans(iced_core::font::Weight::Normal))
        .size((11.5 * sy).clamp(9.5, 16.0))
        .color(Color::from_rgb8(255, 248, 32))
        .into()
}
