//! The dialogs that say or ask one thing.

use super::*;
use iced_widget::column;

impl LobbyDialogsScreen {
    pub(super) fn push_status<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        d: &'a StatusDialog,
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        let font_bold = theme::sans(iced_core::font::Weight::Bold);
        let font_norm = theme::sans(iced_core::font::Weight::Normal);
        let modal_rect = theme::scale_rect(RECT_COMPACT_MODAL, size);
        layers.push(place_rect(NineSlicePanel::new(self.assets.skin.dialog_back.clone(), sx, sy), modal_rect));

        let mut col = column![
            centered_title(&d.title, sy, font_bold),
            Space::new().height(24.0 * sy),
            container(text(d.message.clone()).size((15.0 * sy).max(11.0)).font(font_norm).color(Color::WHITE))
                .width(Length::Fill)
                .align_x(alignment::Horizontal::Center),
            Space::new().height(Length::Fill),
        ]
        .padding([24.0 * sy, 28.0 * sx])
        .width(Length::Fill)
        .height(Length::Fill);

        if d.cancellable {
            let flat_skin = theme::flat_button_skin(0.72, (14.0 * sy).max(10.0));
            let cancel_btn = FlatButton::new(flat_skin, "lobby_status_cancel", self.texts.cancel.clone())
                .on_press(Message::StatusCancel);
            col = col.push(row![
                Space::new().width(Length::Fill),
                container(cancel_btn).width(Length::Fixed(140.0 * sx)).height(Length::Fixed(36.0 * sy)),
                Space::new().width(Length::Fill),
            ]);
        }

        layers.push(place_rect(col, modal_rect));
    }

    /// A lobby message box as the lobby draws it (GenericDialog.cfg): the dialog back in `frame`, the title on the
    /// top row (10 in from the back's padding) with the close button right of it, the separator under them, the body
    /// centred above the buttons, the option buttons.
    #[allow(clippy::too_many_arguments)]
    fn push_lobby_box<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        frame: [f32; 4],
        title: &str,
        body: &str,
        close: Message,
        buttons: Vec<BoxButton>,
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        let skin = &self.assets.skin;
        let font_bold = theme::sans(iced_core::font::Weight::Bold);
        let font_norm = theme::sans(iced_core::font::Weight::Normal);
        let [left, top, right, _] = frame;
        layers.push(place_design(frame, size, NineSlicePanel::new(skin.dialog_back.clone(), sx, sy)));
        layers.push(place_design(
            [left + 30.0, top + 9.0, right - 40.0, top + 29.0],
            size,
            text(title.to_owned()).size((15.0 * sy).max(10.0)).font(font_bold).color(Color::WHITE),
        ));
        layers.push(place_design(
            [right - 51.0, top + 9.0, right - 31.0, top + 29.0],
            size,
            LobbySpriteButton::new(skin.close_button.clone(), Some(close)),
        ));
        layers.push(place_design([left + 25.0, top + 25.0, right - 55.0, top + 28.0], size, EtchedSeparator));
        let button_top = buttons.first().map_or(frame[3] - 40.0, |b| b.rect[1]);
        layers.push(place_design(
            [left + 43.0, top + 32.0, right - 45.0, button_top - 4.0],
            size,
            container(text(body.to_owned()).size((12.0 * sy).max(9.0)).font(font_norm).color(Color::WHITE).center())
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(alignment::Horizontal::Center)
                .align_y(alignment::Vertical::Center),
        ));
        for b in buttons {
            self.push_option_button(layers, b.key, &b.label, Some(b.on_press), b.rect, size, sx, sy);
        }
    }

    pub(super) fn push_confirm<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        d: &'a ConfirmDialog,
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        let buttons = vec![
            BoxButton {
                key: "lobby_confirm_ok",
                label: d.style.confirm_label(&self.texts).to_owned(),
                on_press: Message::ConfirmAccept,
                rect: LOBBY_QUESTION_BUTTONS[0],
            },
            BoxButton {
                key: "lobby_confirm_cancel",
                label: d.style.cancel_label(&self.texts).to_owned(),
                on_press: Message::ConfirmCancel,
                rect: LOBBY_QUESTION_BUTTONS[1],
            },
        ];
        self.push_lobby_box(
            layers,
            LOBBY_QUESTION_FRAME,
            &d.title,
            &d.body,
            Message::ConfirmCancel,
            buttons,
            size,
            sx,
            sy,
        );
    }

    pub(super) fn push_error<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        d: &'a ErrorScreen,
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        let t = &self.texts;
        if !d.can_retry && !d.title.is_empty() {
            // the lobby's OK message (lobbyops MessageBox): its one button the lobby's OK
            let ok = BoxButton {
                key: "lobby_error_back",
                label: t.ok.clone(),
                on_press: Message::ErrorBack,
                rect: LOBBY_MESSAGE_BUTTON,
            };
            self.push_lobby_box(
                layers,
                LOBBY_MESSAGE_FRAME,
                &d.title,
                &d.details,
                Message::ErrorBack,
                vec![ok],
                size,
                sx,
                sy,
            );
            return;
        }
        let font_bold = theme::sans(iced_core::font::Weight::Bold);
        let font_norm = theme::sans(iced_core::font::Weight::Normal);
        let modal_rect = theme::scale_rect(RECT_COMPACT_MODAL, size);
        layers.push(place_rect(NineSlicePanel::new(self.assets.skin.dialog_back.clone(), sx, sy), modal_rect));
        let title = if d.title.is_empty() { &t.init_failed_title } else { &d.title };
        let details = if d.details.is_empty() { &t.init_failed_details } else { &d.details };
        let btn_skin = scaled_button_skin(&self.assets.button, sy);
        let back_btn: Element<'_, Message, R> =
            SkinnedButton::new(btn_skin.clone(), "lobby_error_back", t.back.clone())
                .on_press(Message::ErrorBack)
                .into();

        let buttons_row: Element<'_, Message, R> = if d.can_retry {
            let retry_btn: Element<'_, Message, R> =
                SkinnedButton::new(btn_skin, "lobby_error_retry", t.retry.clone()).on_press(Message::ErrorRetry).into();
            row![
                Space::new().width(Length::Fill),
                container(retry_btn).width(Length::Fixed(148.0 * sx)).height(Length::Fixed(38.0 * sy)),
                Space::new().width(20.0 * sx),
                container(back_btn).width(Length::Fixed(148.0 * sx)).height(Length::Fixed(38.0 * sy)),
                Space::new().width(Length::Fill),
            ]
            .into()
        } else {
            row![
                Space::new().width(Length::Fill),
                container(back_btn).width(Length::Fixed(164.0 * sx)).height(Length::Fixed(38.0 * sy)),
                Space::new().width(Length::Fill),
            ]
            .into()
        };

        let body = column![
            container(text(title.clone()).size((22.0 * sy).max(13.0)).font(font_bold).color(ERROR_RED))
                .width(Length::Fill)
                .align_x(alignment::Horizontal::Center),
            Space::new().height(18.0 * sy),
            container(text(details.clone()).size((14.0 * sy).max(10.0)).font(font_norm).color(Color::WHITE))
                .width(Length::Fill)
                .align_x(alignment::Horizontal::Center),
            Space::new().height(Length::Fill),
            buttons_row,
        ]
        .padding([24.0 * sy, 28.0 * sx])
        .width(Length::Fill)
        .height(Length::Fill);

        layers.push(place_rect(body, modal_rect));
    }
}
