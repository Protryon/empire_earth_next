//! The lobby's resource-table allocators in the game (R6 WON round 54): GetLobbyResourceConfigTable's and the EE
//! glue's `AddAllocator` lines, each a config kind and a maker, added to ee_won_gui's table (compcfg.rs
//! `add_allocator`) without their C++ host cases (WONLobbyPrv.cpp's `PrvHost` and `GlueHost`). The makers that are
//! still C++ (the controls' and dialogs' hosts, the root screen, the platform's browser) are given once by the game
//! ([`ee_won_lobby_alloc_hosts`]); the drivers give none, so their hosts keep answering the ops.

use crate::eeglue::EeWonEeGlueOp as G;
use crate::imgtext::EeWonImgTextKind as I;
use crate::lobbyctl::EeWonLobbyCtlKind as K;
use crate::lobbydlg::EeWonLobbyDlgKind as D;
use crate::lobbyprv::EeWonLobbyPrvOp as Op;
use ee_won_gui::cfgkind::EeWonCfgKind as C;
use ee_won_gui::compcfg::Make;
use ee_won_gui::compmade::EeWonMadeClass as M;
use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The game's C++ makers.
#[repr(C)]
pub struct EeWonLobbyAllocHosts {
    /// The lobby controls' host (`LobbyCtrlHost`).
    pub ctl: crate::lobbyctl::EeWonLobbyCtlHostFn,
    /// `LobbyNewDialog(kind)`.
    pub dialog: Option<unsafe extern "C" fn(kind: crate::lobbydlg::EeWonLobbyDlgKind) -> *mut c_void>,
    /// The caption buttons' browser (`ImgTextBrowse`).
    pub browse: crate::imgtext::EeWonImgTextHostFn,
    /// `new RootScreen(lan != 0)` (as a `Component*`).
    pub screen: Option<unsafe extern "C" fn(lan: i32) -> *mut c_void>,
}

static CTL: AtomicUsize = AtomicUsize::new(0);
static DIALOG: AtomicUsize = AtomicUsize::new(0);
static BROWSE: AtomicUsize = AtomicUsize::new(0);
static SCREEN: AtomicUsize = AtomicUsize::new(0);

/// The game gives its makers (once, before the lobby starts).
///
/// # Safety
/// `h` is NULL or a live record.
#[no_mangle]
pub unsafe extern "C" fn ee_won_lobby_alloc_hosts(h: *const EeWonLobbyAllocHosts) {
    // SAFETY: the contract
    let Some(h) = (unsafe { h.as_ref() }) else { return };
    CTL.store(h.ctl.map_or(0, |f| f as usize), Ordering::Relaxed);
    DIALOG.store(h.dialog.map_or(0, |f| f as usize), Ordering::Relaxed);
    BROWSE.store(h.browse.map_or(0, |f| f as usize), Ordering::Relaxed);
    SCREEN.store(h.screen.map_or(0, |f| f as usize), Ordering::Relaxed);
}

fn in_game() -> bool {
    CTL.load(Ordering::Relaxed) != 0
}

/// What a row's component is made with.
#[derive(Clone, Copy)]
enum Mk {
    /// A lobby control of the kind (`LobbyNewCtrl`).
    Ctl(K),
    /// A lobby control on a dialog (`DlgCtlFactory`).
    DlgCtl(K),
    /// A lobby dialog (`NewLobbyDialog`).
    Dialog(D),
    /// The internet (false) or LAN (true) root screen.
    Screen(bool),
    /// A caption button (`NewImgText`).
    ImgText(I),
    /// The EE colour button.
    Color,
    /// A shell or Rust-made component (ee_won_gui's own makers).
    Gui(Make),
}

const CTL_AT: isize = 0;
const DLG_CTL_AT: isize = 1;
const DIALOG_AT: isize = 2;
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
            DIALOG_AT => {
                let f = std::mem::transmute::<usize, unsafe extern "C" fn(D) -> *mut c_void>(word(&DIALOG));
                f(std::mem::transmute::<u32, D>(kind as u32)) as isize
            }
            SCREEN_AT => {
                let f = std::mem::transmute::<usize, unsafe extern "C" fn(i32) -> *mut c_void>(word(&SCREEN));
                f(kind as i32) as isize
            }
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
        Mk::Dialog(d) => ext(DIALOG_AT, d as isize),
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
        Op::AllocAddFriendDialog => ("AddFriendDialog", C::Dialog, Mk::Dialog(D::AddFriend)),
        Op::AllocAdminActionDialog => ("AdminActionDialog", C::Dialog, Mk::Dialog(D::AdminAction)),
        Op::AllocBadUserDialog => ("BadUserDialog", C::Dialog, Mk::Dialog(D::BadUser)),
        Op::AllocChooseNetworkAdapterDialog => ("ChooseNetworkAdapterDialog", C::Dialog, Mk::Dialog(D::ChooseAdapter)),
        Op::AllocCreditsDialog => ("CreditsDialog", C::LobbyCredits, Mk::Dialog(D::Credits)),
        Op::AllocCreateGameDialog => ("CreateGameDialog", C::Dialog, Mk::Dialog(D::CreateGame)),
        Op::AllocCreateRoomDialog => ("CreateRoomDialog", C::Dialog, Mk::Dialog(D::CreateRoom)),
        Op::AllocDirectConnectDialog => ("DirectConnectDialog", C::Dialog, Mk::Dialog(D::DirectConnect)),
        Op::AllocLanNameDialog => ("LanNameDialog", C::Dialog, Mk::Dialog(D::LanName)),
        Op::AllocLanPortDialog => ("LanPortDialog", C::Dialog, Mk::Dialog(D::LanPort)),
        Op::AllocOkCancelDialog => ("OkCancelDialog", C::Dialog, Mk::Dialog(D::OkCancel)),
        Op::AllocPasswordDialog => ("PasswordDialog", C::Dialog, Mk::Dialog(D::Password)),
        Op::AllocRoomDialog => ("RoomDialog", C::Dialog, Mk::Dialog(D::Room)),
        Op::AllocStatusDialog => ("StatusDialog", C::Dialog, Mk::Dialog(D::Status)),
        Op::AllocTOUDialog => ("TOUDialog", C::Dialog, Mk::Dialog(D::Tou)),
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
        G::ResAllocFileDialog => ("EELobbyFileDialog", C::Dialog, Mk::Dialog(D::File)),
        G::ResAllocConnectDialog => ("EELobbyConnectDialog", C::Dialog, Mk::Dialog(D::Connect)),
        _ => return false,
    };
    add(name, config, mk);
    true
}
