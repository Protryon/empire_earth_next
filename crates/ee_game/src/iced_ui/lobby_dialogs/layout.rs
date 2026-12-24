//! Where the dialogs' controls stand, and their colours.

use super::*;

// Palette matching Empire Earth's lobby & iced menu visual language.
pub(super) const TITLE_GOLD: Color = Color::from_rgb8(236, 201, 8);

pub(super) const SUBHEADER_COLOR: Color = Color::from_rgb8(218, 202, 160);

pub(super) const MUTED_TEXT: Color = Color::from_rgb8(170, 175, 182);

pub(super) const ERROR_RED: Color = Color::from_rgb8(245, 102, 102);

pub(super) const STATUS_CONNECTED_COLOR: Color = Color::from_rgb8(110, 225, 130);

pub(super) const STATUS_CONNECTING_COLOR: Color = Color::from_rgb8(240, 205, 90);

pub(super) const STATUS_TIMEOUT_COLOR: Color = Color::from_rgb8(238, 154, 64);

pub(super) const STATUS_FAILED_COLOR: Color = Color::from_rgb8(230, 88, 88);

pub(super) const ROW_SELECTED_BG: Color = Color::from_rgba(0.14, 0.30, 0.56, 0.85);

pub(super) const INPUT_BG: Color = Color::from_rgba(0.04, 0.05, 0.08, 0.88);

pub(super) const MODAL_BACKDROP: Color = Color::from_rgba(0.0, 0.0, 0.0, 0.68);

// Modal design rectangles at 1024 x 768 (scaled to any logical viewport, e.g. 800 x 600).
pub(super) const RECT_COMPACT_MODAL: [f32; 4] = [252.0, 214.0, 772.0, 554.0];

/// The lobby's own message boxes at 1024 x 768, measured from the lobby's frames (GenericDialog.cfg around
/// OkCancelDialog.cfg's body label and option buttons): the frame, then each button's rectangle. The Yes / No (OK /
/// Cancel) question (`ShowOkCancel`, a 2-line body) and the OK message (`ShowError`).
pub(super) const LOBBY_QUESTION_FRAME: [f32; 4] = [357.0, 298.0, 668.0, 470.0];

pub(super) const LOBBY_QUESTION_BUTTONS: [[f32; 4]; 2] = [[402.0, 421.0, 502.0, 450.0], [522.0, 421.0, 622.0, 450.0]];

pub(super) const LOBBY_MESSAGE_FRAME: [f32; 4] = [317.0, 297.0, 708.0, 470.0];

pub(super) const LOBBY_MESSAGE_BUTTON: [f32; 4] = [462.0, 421.0, 562.0, 450.0];

/// The lobby's one-input prompts (PasswordDialog.cfg / LANNameDialog.cfg: a 150-wide input over two 100-wide
/// buttons) and the LAN port prompt (LANPortDialog.cfg), measured at 1024 x 768.
pub(super) const LOBBY_PROMPT_FRAME: [f32; 4] = [377.0, 324.0, 647.0, 443.0];

pub(super) const LOBBY_PORT_FRAME: [f32; 4] = [363.0, 298.0, 661.0, 469.0];

/// The lobby's AddFriendDialog (AddFriendDialog.cfg: a 190-wide input over two 100-wide buttons).
pub(super) const LOBBY_ADD_FRIEND_FRAME: [f32; 4] = [385.0, 324.0, 638.0, 443.0];

/// The lobby's dialogs laid out by GenericDialog.cfg around a list (measured from the lobby's frames at 1024 x 768):
/// the frame, its list and its buttons. The connect dialog (EELobbyConnectDialog.cfg: a 300 x 300 list over its one
/// button, as wide as its longer text) and the file dialog (EELobbyFileDialog.cfg: a 500 x 300 list over Delete, Load
/// and Cancel spaced evenly).
pub(super) const LOBBY_CONNECT_FRAME: [f32; 4] = [332.0, 185.0, 692.0, 583.0];

pub(super) const LOBBY_CONNECT_LIST: [f32; 4] = [362.0, 224.0, 662.0, 524.0];

pub(super) const LOBBY_CONNECT_BUTTON: [f32; 4] = [457.0, 534.0, 567.0, 563.0];

pub(super) const LOBBY_FILE_FRAME: [f32; 4] = [232.0, 185.0, 792.0, 583.0];

pub(super) const LOBBY_FILE_LIST: [f32; 4] = [262.0, 224.0, 762.0, 524.0];

pub(super) const LOBBY_FILE_BUTTONS: [[f32; 4]; 3] =
    [[312.0, 534.0, 412.0, 563.0], [462.0, 534.0, 562.0, 563.0], [612.0, 534.0, 712.0, 563.0]];

/// A lobby list's items: from 2 inside its 2-pixel sunken frame, a text row 15 high (an icon row 16), the text 7
/// from the list's left (its glyphs: the text's box a pixel left of them); the connect dialog's icon 6 from it, its
/// name 25 (its box at 24).
pub(super) const LOBBY_LIST_TEXT_ROW: f32 = 15.0;

pub(super) const LOBBY_LIST_ICON_ROW: f32 = 16.0;

pub(super) const LOBBY_LIST_FIRST: f32 = 4.0;

pub(super) const LOBBY_LIST_TEXT_LEFT: f32 = 7.0;

pub(super) const LOBBY_LIST_ICON_LEFT: f32 = 6.0;

pub(super) const LOBBY_LIST_ICON_TEXT_LEFT: f32 = 24.0;

/// The lobby's DirectConnectDialog at 1024 x 768, measured from the lobby's frame (DirectConnectDialog.cfg: the
/// labels, their inputs grown to the right, Add and Cancel 100 wide centred 10 under them).
pub(super) struct DirectConnectLayout {
    pub(super) frame: [f32; 4],
    pub(super) name_label: [f32; 4],
    pub(super) name_input: [f32; 4],
    pub(super) address_label: [f32; 4],
    pub(super) address_input: [f32; 4],
    pub(super) add: [f32; 4],
    pub(super) cancel: [f32; 4],
}

pub(super) const LOBBY_DIRECT_CONNECT: DirectConnectLayout = DirectConnectLayout {
    frame: [357.0, 309.0, 666.0, 459.0],
    name_label: [388.0, 348.0, 453.0, 369.0],
    name_input: [453.0, 348.0, 636.0, 369.0],
    address_label: [388.0, 379.0, 453.0, 400.0],
    address_input: [453.0, 379.0, 636.0, 400.0],
    add: [406.0, 410.0, 506.0, 439.0],
    cancel: [516.0, 410.0, 616.0, 439.0],
};

/// One button of a lobby message box: its probe key, label, message and rectangle (1024 x 768).
pub(super) struct BoxButton {
    pub(super) key: &'static str,
    pub(super) label: String,
    pub(super) on_press: Message,
    pub(super) rect: [f32; 4],
}
