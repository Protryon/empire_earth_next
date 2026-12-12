//! Register config readers and component makers with the lobby resource table.
//! The live prompt models use plain dialog containers for layout declarations.

use crate::eeglue::EeWonEeGlueOp as G;
use crate::imgtext::EeWonImgTextKind as I;
use crate::lobbyctl::EeWonLobbyCtlKind as K;
use crate::lobbyprv::EeWonLobbyPrvOp as Op;
use ee_won_gui::cfgkind::EeWonCfgKind as C;
use ee_won_gui::compcfg::Make;
use ee_won_gui::compmade::EeWonMadeClass as M;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The game's makers.
pub struct EeWonLobbyAllocHosts {
    /// The lobby controls' host (`LobbyCtrlHost`).
    pub ctl: crate::lobbyctl::EeWonLobbyCtlHostFn,
    /// The caption buttons' browser (`ImgTextBrowse`).
    pub browse: crate::imgtext::EeWonImgTextHostFn,
}

static CTL: AtomicUsize = AtomicUsize::new(0);
static BROWSE: AtomicUsize = AtomicUsize::new(0);

/// The game gives its makers (once, before the lobby starts).
///
/// # Safety
/// `h` is NULL or a live record.
pub unsafe fn ee_won_lobby_alloc_hosts(h: *const EeWonLobbyAllocHosts) {
    // SAFETY: the contract
    let Some(h) = (unsafe { h.as_ref() }) else { return };
    CTL.store(h.ctl.map_or(0, |f| f as usize), Ordering::Relaxed);
    BROWSE.store(h.browse.map_or(0, |f| f as usize), Ordering::Relaxed);
}

fn in_game() -> bool {
    BROWSE.load(Ordering::Relaxed) != 0 || CTL.load(Ordering::Relaxed) != 0
}

/// What a row's component is made with.
#[derive(Clone, Copy)]
enum Mk {
    /// A lobby control of the kind (`LobbyNewCtrl`).
    Ctl(K),
    /// A lobby control on a dialog (`DlgCtlFactory`).
    DlgCtl(K),
    /// The internet (false) or LAN (true) root screen.
    Screen(bool),
    /// A caption button (`NewImgText`).
    ImgText(I),
    /// The EE colour button.
    Color,
    /// A shell or Rust-made component (ee_won_gui's own makers).
    Gui(Make),
}

// The configuration still declares these dialog classes. Their prompts are owned by
// lanview, so parsing only needs the standard container and its layout properties.
const PLAIN_DIALOG: Mk = Mk::Gui(Make::Made(M::Dialog));

const CTL_AT: isize = 0;
const DLG_CTL_AT: isize = 1;
const SCREEN_AT: isize = 3;
const IMG_TEXT_AT: isize = 4;
const COLOR_AT: isize = 5;

/// The maker of a packed `(what << 32) | kind`.
fn make(x: isize) -> isize {
    let kind = x & 0xffff_ffff;
    let word = |a: &AtomicUsize| a.load(Ordering::Relaxed);
    // SAFETY (each): the kinds packed by `row` below; the makers the game gave
    unsafe {
        match x >> 32 {
            CTL_AT | DLG_CTL_AT => {
                let host = std::mem::transmute::<usize, crate::lobbyctl::EeWonLobbyCtlHostFn>(word(&CTL));
                let k = std::mem::transmute::<u32, K>(kind as u32);
                if x >> 32 == CTL_AT {
                    crate::lobbyctl::ee_won_lobbyctl_make(k, host) as isize
                } else {
                    crate::lobbyctl::ee_won_lobbyctl_make_dialog(k, host) as isize
                }
            }
            SCREEN_AT => crate::rootscreen::make(kind != 0),
            IMG_TEXT_AT => {
                let host = std::mem::transmute::<usize, crate::imgtext::EeWonImgTextHostFn>(word(&BROWSE));
                crate::imgtext::ee_won_imgtext_make(std::mem::transmute::<u32, I>(kind as u32), host) as isize
            }
            _ => crate::eecolor::ee_won_eecolor_new_button() as isize,
        }
    }
}

/// Adds the row's allocator.
fn add(name: &str, config: C, mk: Mk) {
    let ext = |at: isize, kind: isize| Make::Ext(make as fn(isize) -> isize as usize, (at << 32) | kind);
    let component = match mk {
        Mk::Ctl(k) => ext(CTL_AT, k as isize),
        Mk::DlgCtl(k) => ext(DLG_CTL_AT, k as isize),
        Mk::Screen(lan) => ext(SCREEN_AT, isize::from(lan)),
        Mk::ImgText(i) => ext(IMG_TEXT_AT, i as isize),
        Mk::Color => ext(COLOR_AT, 0),
        Mk::Gui(m) => m,
    };
    ee_won_gui::compcfg::add_allocator(name.as_bytes(), Make::Kind(config), component);
}

/// GetLobbyResourceConfigTable's allocator `op` added in the game (false: the host's, outside the game).
pub(crate) fn prv(op: Op) -> bool {
    if !in_game() {
        return false;
    }
    let (name, config, mk) = match op {
        Op::AllocBrowserComponent => ("BrowserComponent", C::Browser, Mk::Gui(Make::Made(M::Browser))),
        Op::AllocChatCtrl => ("ChatCtrl", C::LobbyChat, Mk::Ctl(K::Chat)),
        Op::AllocCreateAccountCtrl => ("CreateAccountCtrl", C::Container, Mk::Ctl(K::CreateAccount)),
        Op::AllocDirectConnectCtrl => ("DirectConnectCtrl", C::Container, Mk::Ctl(K::DirectConnect)),
        Op::AllocFriendsListCtrl => ("FriendsListCtrl", C::Container, Mk::Ctl(K::Friends)),
        Op::AllocGameBrowserCtrl => ("GameBrowserCtrl", C::LobbyGameBrowser, Mk::Ctl(K::Browser)),
        Op::AllocGameStagingCtrl => ("GameStagingCtrl", C::Container, Mk::Ctl(K::Staging)),
        Op::AllocGameUserListCtrl => ("GameUserListCtrl", C::LobbyGameUserList, Mk::Ctl(K::UserList)),
        Op::AllocInitFailedCtrl => ("InitFailedCtrl", C::Container, Mk::Ctl(K::InitFailed)),
        Op::AllocInternetOptionsCtrl => ("InternetOptionsCtrl", C::Container, Mk::Ctl(K::NetOptions)),
        Op::AllocInternetScreen => ("InternetScreen", C::Container, Mk::Screen(false)),
        Op::AllocLanOptionsCtrl => ("LanOptionsCtrl", C::Container, Mk::Ctl(K::LanOptions)),
        Op::AllocLanScreen => ("LanScreen", C::Container, Mk::Screen(true)),
        Op::AllocLoginCtrl => ("LoginCtrl", C::Dialog, Mk::DlgCtl(K::Login)),
        Op::AllocLoginHelpCtrl => ("LoginHelpCtrl", C::Container, Mk::Ctl(K::LoginHelp)),
        Op::AllocLoginScreen => ("LoginScreen", C::Container, Mk::Ctl(K::LoginScreen)),
        Op::AllocLoginStatusCtrl => ("LoginStatusCtrl", C::Container, Mk::Ctl(K::LoginStatus)),
        Op::AllocLostPasswordCtrl => ("LostPasswordCtrl", C::Container, Mk::Ctl(K::LostPassword)),
        Op::AllocLostUserNameCtrl => ("LostUserNameCtrl", C::Container, Mk::Ctl(K::LostUserName)),
        Op::AllocMOTDCtrl => ("MOTDCtrl", C::Container, Mk::Ctl(K::Motd)),
        Op::AllocQuickPlayCtrl => ("QuickPlayCtrl", C::Dialog, Mk::DlgCtl(K::QuickPlay)),
        Op::AllocRoomCtrl => ("RoomCtrl", C::Container, Mk::Ctl(K::Room)),
        Op::AllocRoomLabelCtrl => ("RoomLabelCtrl", C::LobbyRoomLabel, Mk::Ctl(K::RoomLabel)),
        Op::AllocServerListCtrl => ("ServerListCtrl", C::LobbyServerList, Mk::Ctl(K::ServerList)),
        Op::AllocUpdateAccountCtrl => ("UpdateAccountCtrl", C::Container, Mk::Ctl(K::UpdateAccount)),
        Op::AllocUserListCtrl => ("UserListCtrl", C::LobbyUserList, Mk::Ctl(K::Users)),
        Op::AllocAddFriendDialog => ("AddFriendDialog", C::Dialog, PLAIN_DIALOG),
        Op::AllocAdminActionDialog => ("AdminActionDialog", C::Dialog, PLAIN_DIALOG),
        Op::AllocBadUserDialog => ("BadUserDialog", C::Dialog, PLAIN_DIALOG),
        Op::AllocChooseNetworkAdapterDialog => ("ChooseNetworkAdapterDialog", C::Dialog, PLAIN_DIALOG),
        Op::AllocCreditsDialog => ("CreditsDialog", C::LobbyCredits, PLAIN_DIALOG),
        Op::AllocCreateGameDialog => ("CreateGameDialog", C::Dialog, PLAIN_DIALOG),
        Op::AllocCreateRoomDialog => ("CreateRoomDialog", C::Dialog, PLAIN_DIALOG),
        Op::AllocDirectConnectDialog => ("DirectConnectDialog", C::Dialog, PLAIN_DIALOG),
        Op::AllocLanNameDialog => ("LanNameDialog", C::Dialog, PLAIN_DIALOG),
        Op::AllocLanPortDialog => ("LanPortDialog", C::Dialog, PLAIN_DIALOG),
        Op::AllocOkCancelDialog => ("OkCancelDialog", C::Dialog, PLAIN_DIALOG),
        Op::AllocPasswordDialog => ("PasswordDialog", C::Dialog, PLAIN_DIALOG),
        Op::AllocRoomDialog => ("RoomDialog", C::Dialog, PLAIN_DIALOG),
        Op::AllocStatusDialog => ("StatusDialog", C::Dialog, PLAIN_DIALOG),
        Op::AllocTOUDialog => ("TOUDialog", C::Dialog, PLAIN_DIALOG),
        Op::AllocCrossPromotionButton => {
            ("CrossPromotionButton", C::LobbyCrossPromotion, Mk::ImgText(I::CrossPromotion))
        }
        Op::AllocImageTextButton => ("ImageTextButton", C::LobbyImageText, Mk::ImgText(I::Text)),
        Op::AllocMaxSplitterButton => (
            "MaxSplitterButton",
            C::MsArrowButton,
            Mk::Gui(Make::Shell(ee_won_gui::shell::EeWonShellKind::MaxSplitterButton, [2, 0, 0])),
        ),
        Op::AllocGameOptionsCtrl => ("GameOptionsCtrl", C::Container, Mk::Gui(Make::Made(M::Container))),
        Op::AllocPlayerOptionsCtrl => ("PlayerOptionsCtrl", C::Container, Mk::Gui(Make::Made(M::Container))),
        _ => return false,
    };
    add(name, config, mk);
    true
}

/// The EE glue's allocator `op` added in the game (false: the host's).
pub(crate) fn glue(op: G) -> bool {
    if !in_game() {
        return false;
    }
    let (name, config, mk) = match op {
        G::ResAllocGameOptions => ("GameOptionsCtrl", C::Container, Mk::Ctl(K::GameOptions)),
        G::ResAllocPlayerOptions => ("PlayerOptionsCtrl", C::Container, Mk::Ctl(K::PlayerOptions)),
        G::ResAllocColorButton => ("EELobbyColorButton", C::Button, Mk::Color),
        G::ResAllocFileDialog => ("EELobbyFileDialog", C::Dialog, PLAIN_DIALOG),
        G::ResAllocConnectDialog => ("EELobbyConnectDialog", C::Dialog, PLAIN_DIALOG),
        _ => return false,
    };
    add(name, config, mk);
    true
}
