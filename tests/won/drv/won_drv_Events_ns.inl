// the event makers and setters only the drivers use, cut from ee/wonapi/WONLobbyEvents.h (R6 WON round 55): included in
// its namespace, before EE_LOBBYEVT's #undef, when EE_WON_DRIVER is defined (in the game the controls' events are
// Rust-made: ctlgame.rs, lobbyevt.rs new_event)
inline void LobbyEvtSet(ComponentEvent* e, LobbyEvtField f, intptr_t v) { ee_won_lobbyevt_set(static_cast<LobbyRustEvent*>(e)->mEvt, f, v); }
template <class S> void LobbyEvtSetStr(ComponentEvent* e, LobbyEvtField f, const S& s)
{ ee_won_lobbyevt_set_bytes(static_cast<LobbyRustEvent*>(e)->mEvt, f, (const uint8_t*)s.data(), s.size() * sizeof(typename S::value_type)); }
EE_LOBBYEVT(AcceptClientEvent, AcceptClient, (LobbyClient* c, bool inAccepted), LobbyEvtObj(c), inAccepted)
EE_LOBBYEVT(FriendActionEvent, FriendAction, (int a, LobbyFriend* f, int v), a, LobbyEvtObj(f), v)
EE_LOBBYEVT(GameActionEvent, GameAction, (int a, LobbyGame* g), a, LobbyEvtObj(g))
EE_LOBBYEVT(JoinFriendsRoomEvent, JoinFriendsRoom, (LobbyFriend* f), LobbyEvtObj(f))
EE_LOBBYEVT(JoinGameEvent, JoinGame, (LobbyGame* g), LobbyEvtObj(g))
EE_LOBBYEVT(PingGameEvent, PingGame, (LobbyGame* g, bool inFlag), LobbyEvtObj(g), inFlag)
EE_LOBBYEVT(ClientActionEvent, ClientAction, (int a, const int& inRoomSpec, LobbyClient* c), a, inRoomSpec, LobbyEvtObj(c))
EE_LOBBYEVT(CreateRoomEvent, CreateRoom, (const IPAddr& inAddress), LobbyEvtIp(inAddress))
EE_LOBBYEVT(JoinRoomEvent, JoinRoom, (const IPAddr& inAddress, unsigned long inGroupId), LobbyEvtIp(inAddress), (intptr_t)inGroupId)
EE_LOBBYEVT(QuickPlayEvent, QuickPlay, (int inGameType), inGameType)
EE_LOBBYEVT(UpdateAccountEvent, UpdateAccount, (const GUIString& inEmail, const GUIString& inNewPassword, bool inNewsletter),
    LobbyEvtDat(inEmail), LobbyEvtDat(inNewPassword), inNewsletter)
EE_LOBBYEVT(QueryServerGroupsEvent, QueryServerGroups, (const IPAddr& inAddress), LobbyEvtIp(inAddress))
inline LobbyEvent* LoginEvent(const GUIString& inPassword, bool inRemember, const GUIString& inUser)
{
    std::wstring u = (std::wstring)inUser, p = (std::wstring)inPassword;
    const intptr_t v[] = {EE_LOBBYEVT_BYTES(u), EE_LOBBYEVT_BYTES(p), inRemember};
    return LobbyEvtNew(LobbyEvent_Login, LobbyEvtKind::Login, v);
}
inline LobbyEvent* GetLostPasswordEvent(const GUIString& inUserName)
{ std::wstring u = (std::wstring)inUserName; const intptr_t v[] = {EE_LOBBYEVT_BYTES(u)}; return LobbyEvtNew(LobbyEvent_GetLostPassword, LobbyEvtKind::GetLostPassword, v); }
inline LobbyEvent* GetLostUserNameEvent(const GUIString& inEmail)
{ std::string m = (std::string)inEmail; const intptr_t v[] = {EE_LOBBYEVT_BYTES(m)}; return LobbyEvtNew(LobbyEvent_GetLostUserName, LobbyEvtKind::GetLostUserName, v); }
// the original built its default strings, then the caller wrote every member (the month, day and year read 0 until then)
inline LobbyEvent* CreateAccountEvent()
{ const intptr_t v[] = {0, 0, 0, 0, 0, 0, 0, 0, 0, 0}; return LobbyEvtNew(LobbyEvent_CreateAccount, LobbyEvtKind::CreateAccount, v); }
