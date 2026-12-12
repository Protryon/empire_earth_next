//! The lobby's named numbers, by the names the C++ uses (R6 WON lobby and network round 35): the lobby events'
//! types (`LobbyEvent_*`, until then WONLobbyEventTypes.h's enum `LobbyEventType`: each event class's constructor's
//! type), the chat parser's commands (`LobbyChatCommand_*`, WONLobbyChatCommands.h's enum: the commands the parser
//! registers and the ids it stores) and the lobby's control numbers (`ID_*`, WONLobbyResourceGlobals.h's enum
//! `LobbyResourceCtrlId`, from 200001). The C++ reads them through `rust/won_lobby/lobbyids.h` (those three headers
//! include it); the Rust's choices on control numbers read them here, and LobbyResource_Init registers the controls
//! by the names here (`ee_won_lobbyids_control`).

#![allow(non_upper_case_globals)]

// ---- the lobby events' types (LobbyEventType)
/// T1 RTTI AlertEvent: its ctor passes 100001 to LobbyEvent
#[cfg(test)]
pub const LobbyEvent_Alert: i32 = 100001;
/// T1 RTTI AcceptClientEvent: its ctor passes 100002 to LobbyEvent
#[cfg(test)]
pub const LobbyEvent_AcceptClient: i32 = 100002;
/// T1 RTTI ClientActionEvent: its ctor passes 100005 to LobbyEvent
#[cfg(test)]
pub const LobbyEvent_ClientAction: i32 = 100005;
/// T1 RTTI ChangeDirectConnectEvent: its ctor passes 100008 to LobbyChangeEvent
#[cfg(test)]
pub const LobbyEvent_ChangeDirectConnect: i32 = 100008;
/// T1 RTTI CreateAccountEvent: its ctor passes 100010 to LobbyEvent
pub const LobbyEvent_CreateAccount: i32 = 100010;
/// T1 RTTI CreateRoomEvent: its ctor passes 100011 to LobbyEvent
#[cfg(test)]
pub const LobbyEvent_CreateRoom: i32 = 100011;
/// T1 RTTI FriendActionEvent: its ctor passes 100015 to LobbyEvent
#[cfg(test)]
pub const LobbyEvent_FriendAction: i32 = 100015;
/// T1 RTTI GameActionEvent: its ctor passes 100017 to LobbyEvent
#[cfg(test)]
pub const LobbyEvent_GameAction: i32 = 100017;
/// T1 RTTI GetLostPasswordEvent: its ctor passes 100018 to LobbyEvent
pub const LobbyEvent_GetLostPassword: i32 = 100018;
/// T1 RTTI GetLostUserNameEvent: its ctor passes 100019 to LobbyEvent
pub const LobbyEvent_GetLostUserName: i32 = 100019;
/// T1 RTTI JoinFriendsRoomEvent: its ctor passes 100026 to LobbyEvent
#[cfg(test)]
pub const LobbyEvent_JoinFriendsRoom: i32 = 100026;
/// T1 RTTI JoinGameEvent: its ctor passes 100027 to LobbyEvent
#[cfg(test)]
pub const LobbyEvent_JoinGame: i32 = 100027;
/// T1 RTTI JoinRoomEvent: its ctor passes 100028 to LobbyEvent
#[cfg(test)]
pub const LobbyEvent_JoinRoom: i32 = 100028;
/// T1 RTTI JumpToRoomEvent: its ctor passes 100031 to LobbyEvent
#[cfg(test)]
pub const LobbyEvent_JumpToRoom: i32 = 100031;
/// T1 RTTI LoginEvent: its ctor passes 100035 to LobbyEvent
pub const LobbyEvent_Login: i32 = 100035;
/// T1 RTTI PingGameEvent: its ctor passes 100037 to LobbyEvent
#[cfg(test)]
pub const LobbyEvent_PingGame: i32 = 100037;
/// T1 RTTI QueryServerGroupsEvent: its ctor passes 100042 to LobbyEvent
#[cfg(test)]
pub const LobbyEvent_QueryServerGroups: i32 = 100042;
/// T1 RTTI QuickPlayEvent: its ctor passes 100043 to LobbyEvent
#[cfg(test)]
pub const LobbyEvent_QuickPlay: i32 = 100043;
/// T1 RTTI SetRoomSpecFlagsEvent: its ctor passes 100054 to LobbyEvent
#[cfg(test)]
pub const LobbyEvent_SetRoomSpecFlags: i32 = 100054;
/// T1 RTTI UpdateAccountEvent: its ctor passes 100060 to LobbyEvent
pub const LobbyEvent_UpdateAccount: i32 = 100060;
/// T1 RTTI EELobbySyncPlayerEvent: its ctor passes 100063 to LobbyEvent
#[cfg(test)]
pub const LobbyEvent_EELobbySyncPlayer: i32 = 100063;

// ---- the lobby's control numbers (LobbyResourceCtrlId)
pub const ID_ShowCreateAccount: i32 = 200001;
pub const ID_ShowLostPassword: i32 = 200002;
pub const ID_ShowLostUserName: i32 = 200003;
#[cfg(test)]
pub const ID_ShowMOTD: i32 = 200004;
#[cfg(test)]
pub const ID_ShowTOU: i32 = 200005;
pub const ID_LoginScreenBack: i32 = 200006;
#[cfg(test)]
pub const ID_ShowLoginHelp: i32 = 200007;
pub const ID_ShowInternetScreen: i32 = 200008;
pub const ID_ShowLanScreen: i32 = 200009;
pub const ID_Logout: i32 = 200010;
pub const ID_HostGame: i32 = 200011;
pub const ID_ChangeRoom: i32 = 200012;
#[cfg(test)]
pub const ID_JoinGame: i32 = 200013;
pub const ID_LeaveGame: i32 = 200014;
pub const ID_StartGame: i32 = 200015;
pub const ID_RefreshGameList: i32 = 200016;
pub const ID_AddFriend: i32 = 200017;
pub const ID_RefreshFriends: i32 = 200018;
pub const ID_AddLANName: i32 = 200019;
pub const ID_ChangeLANBroadcast: i32 = 200020;
pub const ID_FilterDirtyWordsCheck: i32 = 200021;
pub const ID_AnonymousToFriendsCheck: i32 = 200022;
pub const ID_ChooseNetworkAdapter: i32 = 200023;

/// The control numbers' names as LobbyResource_Init registers them on the resource table
/// (`RegisterControlId(name, id)`), in its order.
#[cfg(test)]
pub(crate) const CONTROL_NAMES: [(&std::ffi::CStr, i32); 23] = [
    (c"ShowCreateAccount", ID_ShowCreateAccount),
    (c"ShowLostPassword", ID_ShowLostPassword),
    (c"ShowLostUserName", ID_ShowLostUserName),
    (c"ShowMOTD", ID_ShowMOTD),
    (c"ShowTOU", ID_ShowTOU),
    (c"LoginScreenBack", ID_LoginScreenBack),
    (c"ShowLoginHelp", ID_ShowLoginHelp),
    (c"ShowInternetScreen", ID_ShowInternetScreen),
    (c"ShowLanScreen", ID_ShowLanScreen),
    (c"Logout", ID_Logout),
    (c"HostGame", ID_HostGame),
    (c"ChangeRoom", ID_ChangeRoom),
    (c"JoinGame", ID_JoinGame),
    (c"LeaveGame", ID_LeaveGame),
    (c"StartGame", ID_StartGame),
    (c"RefreshGameList", ID_RefreshGameList),
    (c"AddFriend", ID_AddFriend),
    (c"RefreshFriends", ID_RefreshFriends),
    (c"AddLANName", ID_AddLANName),
    (c"ChangeLANBroadcast", ID_ChangeLANBroadcast),
    (c"FilterDirtyWordsCheck", ID_FilterDirtyWordsCheck),
    (c"AnonymousToFriendsCheck", ID_AnonymousToFriendsCheck),
    (c"ChooseNetworkAdapter", ID_ChooseNetworkAdapter),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_numbers_are_the_original_enums_values() {
        // the events' types run from Alert's 100001 to EELobbySyncPlayer's 100063, with the original's gaps
        assert_eq!(LobbyEvent_Alert, 100001);
        assert_eq!(LobbyEvent_ChangeDirectConnect, 100008);
        assert_eq!(LobbyEvent_CreateRoom, 100011);
        assert_eq!(LobbyEvent_FriendAction, 100015);
        assert_eq!(LobbyEvent_Login, 100035);
        assert_eq!(LobbyEvent_EELobbySyncPlayer, 100063);
        assert_eq!(ID_ShowCreateAccount, 200001);
        assert_eq!(ID_ChooseNetworkAdapter, 200023);
    }

    #[test]
    fn the_control_rows_are_every_control_in_order() {
        for (i, want) in (ID_ShowCreateAccount..=ID_ChooseNetworkAdapter).enumerate() {
            let &(_, id) = &CONTROL_NAMES[i];
            assert_eq!(id, want);
        }
        assert_eq!(CONTROL_NAMES[0].0, c"ShowCreateAccount");
        assert!(CONTROL_NAMES.get(23).is_none());
    }
}
