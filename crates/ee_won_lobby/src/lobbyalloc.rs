//! Register the names the master configuration uses. Each screen keeps one
//! container for switching. The model handles the contents and dialog state.

use crate::eeglue::EeWonEeGlueOp as G;
use crate::lobbyprv::EeWonLobbyPrvOp as Op;
use ee_won_gui::cfgkind::EeWonCfgKind;
use ee_won_gui::compcfg::{add_allocator, Make};

fn placeholder(name: &[u8]) {
    add_allocator(name, Make::Kind(EeWonCfgKind::Container), Make::Placeholder);
}

pub(crate) fn prv(op: Op) -> bool {
    if !ee_won_core::game::is_game() {
        return false;
    }
    let name = match op {
        Op::AllocInternetScreen => "InternetScreen",
        Op::AllocLanScreen => "LanScreen",
        Op::AllocLoginScreen => "LoginScreen",
        Op::AllocAddFriendDialog => "AddFriendDialog",
        Op::AllocAdminActionDialog => "AdminActionDialog",
        Op::AllocBadUserDialog => "BadUserDialog",
        Op::AllocChooseNetworkAdapterDialog => "ChooseNetworkAdapterDialog",
        Op::AllocCreditsDialog => {
            ee_won_gui::compcfg::set_lobby_reader(read_credits);
            add_allocator(
                b"CreditsDialog",
                Make::Kind(EeWonCfgKind::LobbyCredits),
                Make::Made(ee_won_gui::compmade::EeWonMadeClass::Dialog),
            );
            return true;
        }
        Op::AllocCreateGameDialog => "CreateGameDialog",
        Op::AllocCreateRoomDialog => "CreateRoomDialog",
        Op::AllocDirectConnectDialog => "DirectConnectDialog",
        Op::AllocLanNameDialog => "LanNameDialog",
        Op::AllocLanPortDialog => "LanPortDialog",
        Op::AllocOkCancelDialog => "OkCancelDialog",
        Op::AllocPasswordDialog => "PasswordDialog",
        Op::AllocRoomDialog => "RoomDialog",
        Op::AllocStatusDialog => "StatusDialog",
        Op::AllocTOUDialog => "TOUDialog",
        // These are nested in the layouts owned by the external UI.
        Op::AllocBrowserComponent
        | Op::AllocChatCtrl
        | Op::AllocCreateAccountCtrl
        | Op::AllocCrossPromotionButton
        | Op::AllocDirectConnectCtrl
        | Op::AllocFriendsListCtrl
        | Op::AllocGameBrowserCtrl
        | Op::AllocGameOptionsCtrl
        | Op::AllocGameStagingCtrl
        | Op::AllocGameUserListCtrl
        | Op::AllocImageTextButton
        | Op::AllocInitFailedCtrl
        | Op::AllocInternetOptionsCtrl
        | Op::AllocLanOptionsCtrl
        | Op::AllocLoginCtrl
        | Op::AllocLoginHelpCtrl
        | Op::AllocLoginStatusCtrl
        | Op::AllocLostPasswordCtrl
        | Op::AllocLostUserNameCtrl
        | Op::AllocMOTDCtrl
        | Op::AllocMaxSplitterButton
        | Op::AllocPlayerOptionsCtrl
        | Op::AllocQuickPlayCtrl
        | Op::AllocRoomCtrl
        | Op::AllocRoomLabelCtrl
        | Op::AllocServerListCtrl
        | Op::AllocUpdateAccountCtrl
        | Op::AllocUserListCtrl => return true,
        _ => return false,
    };
    placeholder(name.as_bytes());
    true
}

pub(crate) fn glue(op: G) -> bool {
    if !ee_won_core::game::is_game() {
        return false;
    }
    match op {
        G::ResAllocGameOptions | G::ResAllocPlayerOptions | G::ResAllocColorButton => (),
        G::ResAllocFileDialog => placeholder(b"EELobbyFileDialog"),
        G::ResAllocConnectDialog => placeholder(b"EELobbyConnectDialog"),
        _ => return false,
    }
    true
}

/// Credits are data embedded in a layout. Use the normal dialog parser so
/// resource substitutions and optional colours follow the installed locale.
fn read_credits(config: *mut std::ffi::c_void, named: bool, key: isize, len: isize, _: isize) -> isize {
    use ee_won_gui::compcfg::{self, EeWonCcCall as C};
    use ee_won_gui::guiconf as gc;
    use ee_won_net::exc::EE_WON_THROWN;
    if named || compcfg::game_kind(config as isize) != EeWonCfgKind::LobbyCredits as isize {
        return 0;
    }
    let cfg = compcfg::obj_of(config as isize).cast();
    let call = |op, a, b, c| {
        let mut out = 0_isize;
        // SAFETY: the registered reader runs synchronously on a live config.
        // The result slot is large enough for a bool, colour, or held string.
        match unsafe { compcfg::game_call(cfg, op, &mut out as *mut isize as isize, a, b, c) } {
            Some(EE_WON_THROWN) | None => Err(EE_WON_THROWN),
            Some(_) => Ok(out),
        }
    };
    let read = || {
        // SAFETY: the parser supplies the instruction key and its byte count.
        let index = unsafe {
            gc::ee_won_gui_cfg_key(
                gc::EE_WON_CFG_KEYS_CREDITSDIALOGCONFIG_VIRTUAL24_ININSTRUCTION,
                key as *const std::ffi::c_char,
                len as usize,
            )
        };
        if index != 0 {
            return call(C::Virtual24, EeWonCfgKind::Dialog as isize, key, len);
        }
        let data = call(C::ReadString, 0, 0, 0)?;
        let text = crate::lobbytext::won_text(data).to_string();
        crate::lobbytext::release(data);
        let color = if call(C::EndOfString, 0, 0, 0)? == 0 {
            call(C::EnsureComma, 0, 0, 0)?;
            call(C::ReadColor, 0, 0, 0)? as u32
        } else {
            u32::MAX
        };
        crate::lanview::add_credit(text, color);
        Ok(1)
    };
    read().unwrap_or(EE_WON_THROWN)
}
