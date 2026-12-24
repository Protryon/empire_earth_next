//! The lobby's texts as widgets, in its own fonts.

use super::*;

impl LobbyRootScreen {
    /// A lobby text in `font` (its glyphs placed from the element's top-left, `lobby_screens::fonts::lobby_text`), or iced's
    /// text without the faces.
    pub(super) fn lobby_text<'a, R: UiRenderer + 'static>(
        &self,
        content: &str,
        font: LobbyFontId,
        sy: f32,
        color: Color,
    ) -> Element<'a, Message, R> {
        let lobby = self.assets.fonts.get(font);
        match super::super::lobby_screens::fonts::lobby_text(&self.fonts, lobby, sy, content, color) {
            Some(t) => t.into(),
            None => self.iced_text(content, lobby, sy, color),
        }
    }

    /// A lobby label in `font`, the element its text's size (`lobby_screens::fonts::lobby_sized_label`: a container places it
    /// as the lobby's `Label` places its text), or iced's text without the faces.
    pub(super) fn label<'a, R: UiRenderer + 'static>(
        &self,
        content: &str,
        font: LobbyFontId,
        sy: f32,
        color: Color,
    ) -> Element<'a, Message, R> {
        let lobby = self.assets.fonts.get(font);
        match super::super::lobby_screens::fonts::lobby_sized_label(&self.fonts, lobby, sy, content, color) {
            Some(t) => t.into(),
            None => self.iced_text(content, lobby, sy, color),
        }
    }

    /// A wrapping lobby label (`Label` with `Wrap: true`) `width` pixels wide in `font`
    /// (`lobby_screens::fonts::lobby_paragraph`), each line centred when `centred`; or iced's text without the faces.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn paragraph<'a, R: UiRenderer + 'static>(
        &self,
        content: &str,
        font: LobbyFontId,
        sy: f32,
        color: Color,
        width: f32,
        centred: bool,
    ) -> Element<'a, Message, R> {
        let lobby = self.assets.fonts.get(font);
        match super::super::lobby_screens::fonts::lobby_paragraph(
            &self.fonts,
            lobby,
            sy,
            content,
            color,
            width,
            centred,
        ) {
            Some(t) => t.into(),
            None => {
                let align = if centred { alignment::Horizontal::Center } else { alignment::Horizontal::Left };
                text(content.to_owned())
                    .size(lobby.px(sy) as f32)
                    .font(Self::iced_font(lobby))
                    .color(color)
                    .width(width)
                    .align_x(align)
                    .into()
            }
        }
    }

    /// iced's font for a lobby font (no built-in faces: the tests' fallback).
    fn iced_font(lobby: super::super::lobby_screens::fonts::LobbyFont) -> iced_core::Font {
        theme::sans(if lobby.bold { iced_core::font::Weight::Bold } else { iced_core::font::Weight::Normal })
    }

    fn iced_text<'a, R: UiRenderer + 'static>(
        &self,
        content: &str,
        lobby: super::super::lobby_screens::fonts::LobbyFont,
        sy: f32,
        color: Color,
    ) -> Element<'a, Message, R> {
        text(content.to_owned()).size(lobby.px(sy) as f32).font(Self::iced_font(lobby)).color(color).into()
    }

    /// The lobby's option button (`OptionButton`) labelled `label` in its MediumFont (`lobby_screens::fonts::lobby_label`).
    pub(super) fn option_button(&self, label: impl Into<String>, sx: f32, sy: f32) -> LobbyButton<Message> {
        let medium = self.assets.fonts.get(LobbyFontId::Medium);
        LobbyButton::new(self.assets.skin.option_button.clone(), label, medium.px(sy) as f32, sx, sy).lobby_font(
            &self.fonts,
            medium,
            sy,
            f32::INFINITY,
        )
    }
}
