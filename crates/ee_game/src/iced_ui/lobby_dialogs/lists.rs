//! The dialogs with a list: the players being connected, and the saved games.

use super::*;

impl LobbyDialogsScreen {
    /// The lobby's lists' text size (DefaultFont).
    fn list_text_px(&self, sy: f32) -> f32 {
        self.assets.fonts.get(LobbyFontId::Default).px(sy) as f32
    }

    /// The lobby's EELobbyConnectDialog: the seated players' lines (the ready, searching or failed image and the
    /// name) over its one button (the dialog's default), Abort Launch for the host, Leave Game for a player; no
    /// close button (the lobby hides it: the player must press the button). Measured at 1024 x 768.
    pub(super) fn push_connect_wait<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        d: &'a ConnectWaitDialog,
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        let t = &self.texts;
        let skin = &self.assets.skin;
        let text_px = self.list_text_px(sy);
        self.push_list_dialog_frame(layers, LOBBY_CONNECT_FRAME, &t.connect_title, None, size, sx, sy);
        let [left, top, right, bottom] = LOBBY_CONNECT_LIST;
        layers.push(place_design(LOBBY_CONNECT_LIST, size, SunkenFrame3D { thickness: 2.0, fill: Some(Color::BLACK) }));
        for (idx, p) in d.players.iter().enumerate() {
            let row_top = top + LOBBY_LIST_FIRST + idx as f32 * LOBBY_LIST_ICON_ROW;
            if row_top + LOBBY_LIST_ICON_ROW > bottom - 2.0 {
                break;
            }
            let icon = match p.state {
                ConnectPlayerState::Connected => skin.ready_icon.clone(),
                ConnectPlayerState::Connecting => skin.searching_icon.clone(),
                ConnectPlayerState::TimedOut | ConnectPlayerState::Failed => skin.failed_icon.clone(),
            };
            layers.push(place_design(
                [left + LOBBY_LIST_ICON_LEFT, row_top, left + LOBBY_LIST_ICON_LEFT + 16.0, row_top + 16.0],
                size,
                image(icon).width(Length::Fill).height(Length::Fill),
            ));
            let name: Element<'a, Message, R> = container(lobby_text(&p.name, text_px, Color::WHITE))
                .height(Length::Fill)
                .align_y(alignment::Vertical::Center)
                .into();
            let key = CONNECT_ROW_KEYS.get(idx).copied();
            layers.push(place_design(
                [left + LOBBY_LIST_ICON_TEXT_LEFT, row_top, right - 2.0, row_top + LOBBY_LIST_ICON_ROW],
                size,
                match key {
                    Some(key) => ProbeWrap::new(key, p.name.clone(), name).into(),
                    None => name,
                },
            ));
        }
        let (key, label, message) = if d.is_host {
            ("lobby_connect_abort", &t.abort_launch, Message::ConnectAbortLaunch)
        } else {
            ("lobby_connect_leave", &t.leave_game, Message::ConnectLeaveGame)
        };
        // its button has no type: the lobby's PushButton (MenuButtons.png, opaque), drawn in its Default state (the
        // dialog's default button), its text on one line
        let px = self.assets.fonts.get(LobbyFontId::Medium).px(sy) as f32;
        let btn: Element<'a, Message, R> = LobbyButton::new(skin.menu_button.clone(), label.to_owned(), px, sx, sy)
            .single_line(true)
            .default_button(true)
            .on_press(message)
            .into();
        layers.push(place_design(LOBBY_CONNECT_BUTTON, size, ProbeWrap::new(key, label.to_owned(), btn)));
    }

    /// The lobby's EELobbyFileDialog: the saved games' names over Delete, Load and Cancel (each always enabled, as
    /// the lobby's: Load and Delete act on the selected entry); measured at 1024 x 768.
    pub(super) fn push_lobby_file<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        d: &'a LobbyFileDialog,
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        let t = &self.texts;
        let text_px = self.list_text_px(sy);
        self.push_list_dialog_frame(layers, LOBBY_FILE_FRAME, &t.file_title, Some(Message::FileCancel), size, sx, sy);
        let [left, top, right, bottom] = LOBBY_FILE_LIST;
        layers.push(place_design(LOBBY_FILE_LIST, size, SunkenFrame3D { thickness: 2.0, fill: Some(Color::BLACK) }));
        for (idx, name) in d.files.iter().enumerate() {
            let row_top = top + LOBBY_LIST_FIRST + idx as f32 * LOBBY_LIST_TEXT_ROW;
            if row_top + LOBBY_LIST_TEXT_ROW > bottom - 2.0 {
                break;
            }
            let rect = [left + 2.0, row_top, right - 2.0, row_top + LOBBY_LIST_TEXT_ROW];
            let key = FILE_ROW_KEYS.get(idx).copied();
            let cells = row![lobby_text(name, text_px, Color::WHITE)];
            layers.push(lobby_list_row(
                rect,
                size,
                sx,
                d.selected == Some(idx),
                Message::FileSelect(idx),
                key,
                name.clone(),
                cells,
            ));
        }
        let [delete, load, cancel] = LOBBY_FILE_BUTTONS;
        self.push_lobby_button(
            layers,
            "lobby_file_delete",
            &t.delete,
            Some(Message::FileRequestDelete),
            delete,
            size,
            sx,
            sy,
        );
        self.push_lobby_button(layers, "lobby_file_load", &t.load, Some(Message::FileLoad), load, size, sx, sy);
        self.push_lobby_button(layers, "lobby_file_cancel", &t.cancel, Some(Message::FileCancel), cancel, size, sx, sy);
    }
}
