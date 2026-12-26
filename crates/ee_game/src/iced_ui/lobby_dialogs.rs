//! Multiplayer Modals, Direct Connect, Launch Wait & Saved-Game File Dialogs
//! (Phase 2.4c, `docs/progress/iced-migration-plan.md`) in iced.
//!
//! Replaces the lobby's dialog suite with safe Rust iced views.
//! 1. [`DirectConnectDialog`]: IP/Hostname + Port inputs, Recent/Saved IP history with Add/Remove/Select, Connect & Cancel.
//! 2. [`LanNameDialog`] and [`LanPortDialog`] collect the player name and validate the broadcast port.
//! 3. [`PasswordDialog`] & [`AddFriendDialog`]: Masked password prompt & add-friend username prompt.
//! 4. [`ConnectWaitDialog`] (`EELobbyConnectDialog`): Per-player connection status rows, progress bar, Abort Launch & Leave Game.
//! 5. [`LobbyFileDialog`] (`EELobbyFileDialog`): Multiplayer saved-game list, Load, Delete (with nested Yes/No confirmation), Cancel.
//! 6. [`StatusDialog`], [`ConfirmDialog`] (OK/Cancel & Yes/No), and [`ErrorScreen`] (`errscreen.rs`).
//!
//! Every fixed text is the lobby's, by the old GUI's ids ([`Texts`], `crate::lobby::strings`); a dialog's own
//! title and details (a status wait's, a message box's) come with it from the lobby.

mod controls;
mod joining;
mod kinds;
mod layout;
mod lists;
mod messages;
mod texts;
mod update;

use crate::lobby::types::{CreateGame, GameAccess};
use ee_iced::{ButtonSkin, Element, FlatButton, KeyShortcuts, ProbeWrap, SkinnedButton, UiRenderer};
use iced_core::keyboard::key::Named;
use iced_core::{alignment, Border, Color, Font, Length, Size};
use iced_widget::{button, container, image, row, text, text_input, Space, Stack};

use super::lobby_screens::fonts::{self as lobby_fonts, LobbyFontId, LobbyFonts};
use super::lobby_screens::skin::{
    place_design, EtchedSeparator, LobbyButton, LobbyCheck, LobbyCombo, LobbySkinAssets, LobbySpriteButton,
    NineSlicePanel, SunkenFrame3D,
};
use super::theme::{self, DESIGN};
use super::toolkit_text::FontCache;

use controls::{centered_title, input_style, lobby_list_row, lobby_text, place_rect, scaled_button_skin};
pub use kinds::{
    validate_lan_port, AddFriendDialog, ConfirmDialog, ConfirmStyle, ConnectPlayerRow, ConnectPlayerState,
    ConnectWaitDialog, DirectConnectDialog, ErrorScreen, LanNameDialog, LanPortDialog, LanPortError, LobbyDialog,
    LobbyFileDialog, PasswordDialog, StartupError, StatusDialog, DC_ADDRESS_MAX_CHARS, DC_NAME_MAX_CHARS,
};
use layout::*;
pub use texts::Texts;

/// Default Empire Earth game port (used as default Direct Connect port and LAN port clash check).
pub const DEFAULT_GAME_PORT: u16 = 33334;
/// Default LAN broadcast port (`crate::lobby::prefs::lan_port`: `8585`).
pub const DEFAULT_LAN_PORT: u16 = 8585;
/// Minimum allowed LAN broadcast port.
pub const MIN_LAN_PORT: u16 = 5000;
/// Maximum allowed LAN broadcast port.
pub const MAX_LAN_PORT: u16 = 65535;

const MAX_LIST_PROBES: usize = 16;
const MAX_CONNECT_PROBES: usize = 8;

const CONNECT_ROW_KEYS: [&str; MAX_CONNECT_PROBES] = [
    "lobby_connect_row_0",
    "lobby_connect_row_1",
    "lobby_connect_row_2",
    "lobby_connect_row_3",
    "lobby_connect_row_4",
    "lobby_connect_row_5",
    "lobby_connect_row_6",
    "lobby_connect_row_7",
];

const FILE_ROW_KEYS: [&str; MAX_LIST_PROBES] = [
    "lobby_file_row_0",
    "lobby_file_row_1",
    "lobby_file_row_2",
    "lobby_file_row_3",
    "lobby_file_row_4",
    "lobby_file_row_5",
    "lobby_file_row_6",
    "lobby_file_row_7",
    "lobby_file_row_8",
    "lobby_file_row_9",
    "lobby_file_row_10",
    "lobby_file_row_11",
    "lobby_file_row_12",
    "lobby_file_row_13",
    "lobby_file_row_14",
    "lobby_file_row_15",
];

/// Host abstraction for reading the active lobby dialog snapshot on the UI thread.
pub trait LobbyDialogsHost {
    /// The lobby's texts (UI thread).
    fn texts(&mut self) -> Texts;
    fn active_dialog(&mut self) -> Option<LobbyDialog>;
}

/// Immutable snapshot of the active lobby dialog sent from the UI thread.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub dialog: LobbyDialog,
    pub texts: Texts,
}

impl Snapshot {
    pub fn read(host: &mut impl LobbyDialogsHost) -> Option<Snapshot> {
        let dialog = host.active_dialog()?;
        Some(Snapshot { dialog, texts: host.texts() })
    }
}

/// Widget messages produced by any active [`LobbyDialog`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    GameNameChanged(String),
    GamePasswordChanged(String),
    GameAccessChanged(GameAccess),
    ToggleCrossplay,
    ToggleGameSkills,
    SelectGameSkill(u8),
    ConfirmGame,
    CancelGame,
    // Direct Connect
    DirectConnectNameChanged(String),
    DirectConnectAddressChanged(String),
    DirectConnectAdd,
    DirectConnectCancel,
    // LAN Name
    LanNameChanged(String),
    LanNameOk,
    LanNameCancel,
    // LAN Port
    LanPortChanged(String),
    LanPortOk,
    LanPortCancel,
    // Password
    PasswordChanged(String),
    PasswordOk,
    PasswordCancel,
    // Add Friend
    AddFriendChanged(String),
    AddFriendOk,
    AddFriendCancel,
    // Connect Wait
    ConnectAbortLaunch,
    ConnectLeaveGame,
    // Lobby File
    FileSelect(usize),
    FileLoad,
    FileRequestDelete,
    FileCancel,
    // Status / Confirm / Error
    StatusCancel,
    ConfirmAccept,
    ConfirmCancel,
    ErrorRetry,
    ErrorBack,
}

/// Actions dispatched from the graphics thread back to the UI thread / lobby controller.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    CreateGame(CreateGame),
    /// the Direct Connect dialog's Add: its name and address into the lobby's dialog
    DirectConnect {
        name: String,
        address: String,
    },
    SetLanName(String),
    SetLanPort(u16),
    SubmitPassword(String),
    AddFriend(String),
    /// The connect dialog's one button (Abort Launch for the host, Leave Game for a player): the dialog ends
    /// cancelled; the lobby then cancels the launch or leaves the game.
    AbortLaunch,
    LeaveGame,
    /// The file dialog's Load with entry `index` selected (none: the lobby's Load with nothing selected does nothing).
    LoadSavedGame {
        index: Option<usize>,
    },
    /// The file dialog's Delete with entry `index` selected: the lobby asks, then removes it.
    DeleteSavedGame {
        index: Option<usize>,
    },
    CancelStatus,
    ConfirmAccepted,
    RetryLobby,
    DismissDialog,
}

impl Action {
    /// Whether this action corresponds to a button click that should play `mButtonDownSound`.
    pub fn plays_click_sound(&self) -> bool {
        true
    }
}

/// Graphics assets for lobby dialogs.
#[derive(Clone)]
pub struct Assets {
    pub(super) skin: LobbySkinAssets,
    button: ButtonSkin,
    /// The lobby's fonts (`_LobbyResource.cfg`: the option buttons' MediumFont, the lists' DefaultFont, the
    /// dialogs' TitleFont)
    fonts: LobbyFonts,
}

impl Assets {
    #[cfg(test)]
    pub(crate) fn synthetic() -> Assets {
        Assets {
            skin: LobbySkinAssets::synthetic(),
            button: theme::synthetic_gold_button_skin(),
            fonts: LobbyFonts::for_language("en"),
        }
    }

    #[cfg(not(target_os = "unknown"))]
    pub fn load() -> Result<Assets, String> {
        Ok(Self::from_skin(LobbySkinAssets::load()?, theme::load_gold_button_skin()?))
    }

    pub fn from_skin(skin: LobbySkinAssets, button: ButtonSkin) -> Assets {
        Assets { skin, button, fonts: LobbyFonts::installed() }
    }
}

/// Interactive lobby dialogs screen on the graphics thread.
pub struct LobbyDialogsScreen {
    assets: Assets,
    texts: Texts,
    dialog: LobbyDialog,
    skills_open: bool,
    /// the toolkit fonts the lobby's texts are laid out and drawn with (`lobby_screens::fonts::lobby_text`)
    fonts: FontCache,
}

impl LobbyDialogsScreen {
    pub fn new(assets: Assets, texts: Texts, dialog: LobbyDialog) -> Self {
        LobbyDialogsScreen { assets, texts, dialog, skills_open: false, fonts: FontCache::default() }
    }

    /// The scale the frame is drawn at (the mono text is drawn where it is 1, see `lobby_screens::fonts::lobby_text`).
    pub fn set_render_scale(&mut self, scale: f32) {
        self.fonts.set_render_scale(scale);
    }

    /// A lobby text in `font` (its glyphs placed from the element's top-left), or iced's text without the faces.
    fn lobby_text<'a, R: UiRenderer + 'static>(
        &self,
        content: &str,
        font: LobbyFontId,
        sy: f32,
        color: Color,
    ) -> Element<'a, Message, R> {
        let lobby = self.assets.fonts.get(font);
        match lobby_fonts::lobby_text(&self.fonts, lobby, sy, content, color) {
            Some(t) => t.into(),
            None => text(content.to_owned())
                .size(lobby.px(sy) as f32)
                .font(theme::sans(if lobby.bold {
                    iced_core::font::Weight::Bold
                } else {
                    iced_core::font::Weight::Normal
                }))
                .color(color)
                .into(),
        }
    }

    pub fn from_snapshot(assets: Assets, snapshot: Snapshot) -> Self {
        Self::new(assets, snapshot.texts, snapshot.dialog)
    }

    pub fn set_snapshot(&mut self, snapshot: Snapshot) {
        self.texts = snapshot.texts;
        self.set_dialog(snapshot.dialog);
    }

    pub fn set_dialog(&mut self, dialog: LobbyDialog) {
        self.skills_open = false;
        self.dialog = dialog;
    }

    pub fn dialog(&self) -> &LobbyDialog {
        &self.dialog
    }

    pub fn dialog_mut(&mut self) -> &mut LobbyDialog {
        &mut self.dialog
    }

    /// Builds the iced view tree for the active lobby dialog at logical `size`.
    pub fn view<R: UiRenderer + 'static>(&self, size: Size) -> Element<'_, Message, R> {
        let (sx, sy) = (size.width / DESIGN.width, size.height / DESIGN.height);
        let bg: Element<'_, Message, R> = image(self.assets.skin.fleet_bg.clone())
            .width(Length::Fill)
            .height(Length::Fill)
            .content_fit(iced_core::ContentFit::Fill)
            .into();
        let backdrop: Element<'_, Message, R> = container(Space::new().width(Length::Fill).height(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| container::Style { background: Some(MODAL_BACKDROP.into()), ..Default::default() })
            .into();

        let mut layers: Vec<Element<'_, Message, R>> =
            // the lobby's prompts and message boxes stand over the lobby's screen (its iced screen under this one in the
            // stack), as the lobby's own modal dialogs do: no backdrop of their own
            if matches!(
                self.dialog,
                LobbyDialog::AddFriend(_)
                    | LobbyDialog::Password(_)
                    | LobbyDialog::Error(_)
                    | LobbyDialog::Confirm(_)
                    | LobbyDialog::Status(_)
                    | LobbyDialog::LanName(_)
                    | LobbyDialog::LanPort(_)
                    | LobbyDialog::CreateGame { .. }
                    | LobbyDialog::DirectConnect(_)
                    | LobbyDialog::ConnectWait(_)
                    | LobbyDialog::LobbyFile(_)
            ) {
                Vec::new()
            } else {
                vec![bg, backdrop]
            };
        match &self.dialog {
            LobbyDialog::CreateGame { internet, form } => {
                self.push_create_game(&mut layers, form, *internet, size, sx, sy)
            }
            LobbyDialog::DirectConnect(d) => self.push_direct_connect(&mut layers, d, size, sx, sy),
            LobbyDialog::LanName(d) => self.push_lan_name(&mut layers, d, size, sx, sy),
            LobbyDialog::LanPort(d) => self.push_lan_port(&mut layers, d, size, sx, sy),
            LobbyDialog::Password(d) => self.push_password(&mut layers, d, size, sx, sy),
            LobbyDialog::AddFriend(d) => self.push_add_friend(&mut layers, d, size, sx, sy),
            LobbyDialog::ConnectWait(d) => self.push_connect_wait(&mut layers, d, size, sx, sy),
            LobbyDialog::LobbyFile(d) => self.push_lobby_file(&mut layers, d, size, sx, sy),
            LobbyDialog::Status(d) => self.push_status(&mut layers, d, size, sx, sy),
            LobbyDialog::Confirm(d) => self.push_confirm(&mut layers, d, size, sx, sy),
            LobbyDialog::StartupError(d) => return d.view(size),
            LobbyDialog::Error(d) => self.push_error(&mut layers, d, size, sx, sy),
        }
        let dialog = Stack::with_children(layers).width(Length::Fill).height(Length::Fill);
        match self.dialog {
            // Escape answers a question with no
            LobbyDialog::Confirm(_) => KeyShortcuts::new(dialog).on_key(Named::Escape, Message::ConfirmCancel).into(),
            _ => dialog.into(),
        }
    }
}

#[cfg(test)]
#[path = "lobby_dialogs_tests.rs"]
mod tests;
