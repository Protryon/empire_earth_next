// UNIT-FLAGS: -O2 -MD -GR -GX -DEE_DINKUM_SXL233
// The lobby's private state (WONLobbyPrv: its host, the resource table's factories) and the free functions over it:
// start-up and shutdown, the server contexts, the address and firewall state, the UDP port, the screens, the event
// dispatch and hooks, popups, the window-thread completions, the error screen, the run loop and the logic manager's host,
// the lobby's config, the start-up logic's host and the other logics' shells and hosts (R6 WON lobby and network rounds
// 38 and 40 merged small units here, WON lobby/net 44 LobbyLogicHost.cpp; each part is headed by its old file name).
#include <windows.h>
#include <string>
#include <list>
#include <map>
#include <set>
#include <vector>
#include "lle/LowLevelEngine.h"
#include "lle/NEMessage.h"
#include "lle/NEProtocol.h"
#include "lle/NESynchronousCommunications.h"
#include "lle/NESynchronousServer.h"
#include "ee/EECommunications.h"
#include "ee/EEGamePreferences.h"
#include "ee/EEPSaveGameHeader.h"
#include "ee/EEServer.h"
#include "rust/game/screens.h" // ee_screens_ui_event
#include "ee/EEAction.h"
#include "ee/EEWonNet.h"
#include "ee/wonapi/WONLobbyConfig.h"
#include "ee/wonapi/WONLobbyCore.h"
#include "ee/wonapi/WONLobbyLan.h"
#include "ee/wonapi/WONLobbyStaging.h"
#include "ee/wonapi/WONLobbyRoomServer.h"
#include "ee/wonapi/WONGUIShell.h"
#include "rust/won_lobby/imgtext.h"
#include "rust/won_lobby/lobbyalloc.h"
#include "rust/won_lobby/lobbyprv.h"
#include "rust/won_lobby/netdisp.h"
#include "rust/won_lobby/lobbyconf.h"
#include "rust/won_gui/soundobj.h" // the lobby's sounds
#include "rust/won_gui/listenobj.h"
#include "platform/PlatThread.h"
#include "rust/won_lobby/errscreen.h"
#include "rust/won_lobby/lobbyrun.h"
#include "platform/PlatString.h"
#include "rust/won_lobby/flow.h"
#include "rust/won_net/reqdir.h"
#include "ee/wonapi/WONLobbyPlatform.h" // CreateNativeWindow
#include "ee/wonapi/EELobbyGameCode.h"
#include "rust/won_net/peerobj.h"
#include "rust/won_lobby/eeglue.h"
#include "rust/game/won_glue.h"
#include "rust/won_lobby/eesound.h"
using namespace WONAPI;


// ---- WONLobbyResource.cpp (merged here in R6 WON lobby and network round 41): the lobby's 469 resources, the rows
// of ee_won's table (resource.rs: each one's section, key and kind in the original's load order, EeWonLobbyRes their
// names); the original's named globals (0x5663f4..0x566a9c) are one slot per row (LOBBY_STRING(name) etc.)
LobbyResourceSlot gLobbyResources[EE_WON_LOBBYRES_COUNT]; // (loaded by resource.rs's glue, R6 WON round 54)

// the lobby controls' host (the resource table's factories are lobbyalloc.rs's, R6 WON round 54)
namespace WONAPI { static intptr_t LobbyCtrlHost(void* inCtx, EeWonLobbyCtlOp inOp, intptr_t a, intptr_t b, intptr_t c); }
// a control of the kind: a Rust-made Container with its Rust control and layer (lobbyctl.rs, R6 WON round 52)
Component* WONAPI::LobbyNewCtrl(EeWonLobbyCtlKind inKind) { return static_cast<Component*>(ee_won_lobbyctl_make(inKind, LobbyCtrlHost)); }
typedef EeWonLobbyPrvField PF;

namespace WONAPI {

// the makers lobbyalloc.rs's allocators call (R6 WON round 54: their AddAllocator cases went)
static intptr_t ImgTextBrowse(void* inText) { return PlatOpenURL(((std::string)GUIString((GUIStringData*)inText)).c_str()) != 0; }
static const EeWonLobbyAllocHosts kAllocHosts = {LobbyCtrlHost, [](EeWonLobbyDlgKind k) -> void* { return LobbyNewDialog(k); }, ImgTextBrowse};
[[maybe_unused]] static const bool sAllocHosts = (ee_won_lobby_alloc_hosts(&kAllocHosts), true);
std::string LobbyConfig::mDefaultFileName("WONLobby.cfg");
}

// (WONLobbyPrv, PrvHost, gLobbyData, ErrorScreenHost, RunHost, NetHost, LobbyPersistentData, and all Lobby* free
// functions are Rust-owned in ee_won_lobby/gameprv.rs since R6 WON round 56.)

// ---- InitLogic.cpp (merged into this unit, R6 WON lobby/net round 40)
// InitLogic: Internet lobby start-up (DNS, directory, version and firewall checks, terms of use, advert).
// A Rust object since R6 WONLobby round 8 (rust/crates/ee_won_lobby/src/logics.rs: the errors, the order of the checks
// and every decision, over flow.rs's); this unit keeps the shell (the HTTP session, the firewall test's socket, the
// adapter dialog, the advert's link) and the host's ops, each one the original's calls on a C++ object (the ops, the
// files, the events). The server lists', the accept op's and the firewall's cases are logicshell.rs's in the game
// (R6 WON lobby and network round 42).

namespace WONAPI {
static RefCount* R(intptr_t a) { return reinterpret_cast<RefCount*>(a); }
static GUIString* T(intptr_t a) { return reinterpret_cast<GUIString*>(a); }
// a new object with one reference the Rust gives back (the original's SmartPtr local)
template <class X> static intptr_t Held(const SmartPtr<X>& inPtr)
{
    if (inPtr.get() != NULL) inPtr->AddRef();
    return (intptr_t)inPtr.get();
}
// a file's modify time (the original's WONFile(path).GetModifyTime(); wonfile.rs)
static intptr_t FileModifyTime(const std::string& p) { EeWonFile* f = ee_won_file_new((const uint8_t*)p.data(), p.size()); long long t = ee_won_file_op(f, EE_WON_FILE_MODIFY_TIME, 0, NULL, 0); ee_won_file_free(f); return (intptr_t)(long)t; }
// The host: each case one statement; the decisions and the order are the Rust's (logics.rs, and netlogicops.rs
// for the cases R6 WON round 32 split; the private state's setters are its own since round 39: prv_op).
static intptr_t InitHost(void* inObj, EeWonLogicOp inOp, intptr_t a, intptr_t b, intptr_t c, intptr_t d)
{
    typedef EeWonLogicOp O;
    RustLogic* aLogic = static_cast<RustLogic*>(inObj);
    switch (inOp) {
    case O::BroadcastLobby: LobbyBroadcastLobbyEvent((int)a, true); return 0;
    case O::Exit: LobbyExit((int)a); return 0;
    case O::Root: return (intptr_t)GetLobbyRoot();
    case O::InitStatusText: LobbyBroadcastEvent(LoginInitStatusEvent(gLobbyResources[a].mString, *T(b), (d & 1) != 0, (int)(d >> 8)), true); return 0;
    case O::InitStatusRes: LobbyBroadcastEvent(LoginInitStatusEvent(gLobbyResources[a].mString, gLobbyResources[c].mString, (d & 1) != 0, (int)(d >> 8)), true); return 0;
    case O::InitStatusEmpty: LobbyBroadcastEvent(LoginInitStatusEvent(gLobbyResources[a].mString, gEmptyGUIString, (d & 1) != 0, (int)(d >> 8)), true); return 0;
    case O::LoadPrefs: LobbyLoadGlobalPrefs(); IPAddr::SetLocalHost(LobbyGetNetworkAdapter(), true); return 0;
    case O::SysTouModifyTime: return FileModifyTime(LobbyGetSysTOUPath());
    case O::GameTouModifyTime: return FileModifyTime(LobbyGetGameTOUPath());
    case O::BindUdp: LobbyBindUDPPort(); return 0;
    // the three controls the login screen disables while it initialises
    case O::EnableLogin: { static const int32_t k[] = {200001, 200002, 200003, 0}; reinterpret_cast<Container*>(a)->EnableControlsById(k, b != 0); } return 0;
    case O::LobbyMusic: return LobbyGetLobbyMusic();
    case O::RememberHostAddress: IPAddr().SetRememberHostString(true); return 0;
    case O::ResetRoomDir: ee_won_lobby_reset_room_dir(); return 0;
    case O::PromotionDecode: return Held(Window::GetDefaultWindow()->DecodeImage(WonHostBytes(R(a), EE_WON_HTTPGET_LOCAL_PATH).c_str()));
    case O::PromotionBroadcast: { size_t n = 0; const uint8_t* p = ee_won_logicshell_made_text(aLogic, &n); LobbyBroadcastEvent(SetCrossPromotionEvent(reinterpret_cast<NativeImage*>(a), std::string((const char*)p, n)), true); return 0; }
    case O::SetPromotionLink: ee_won_logicshell_made_set_text(aLogic, reinterpret_cast<const uint8_t*>(a), (size_t)b); return 0;
    case O::SaveTOU: { // the terms-of-use document of an owner written to its file (flow.rs: true unless the write failed)
        std::string aDocument = WonHostBytes(R(a), EE_WON_HTTPDOC_DOCUMENT, b);
        return ee_won_init_save_tou((b == HTTPDocOwner_Sys ? LobbyGetSysTOUPath() : LobbyGetGameTOUPath()).c_str(), WonBytes(aDocument), aDocument.size());
    }
    case O::BroadcastDocument: LobbyBroadcastEvent(GotHTTPDocumentEvent(R(a)), true); return 0;
    case O::BroadcastNoPromotion: LobbyBroadcastEvent(SetCrossPromotionEvent(NULL, std::string("")), true); return 0;
    case O::FirewallSocketNew: LogicSetSlot(aLogic, kInitFirewallSocket, WonRc(ee_won_netmade_socket(0))); return 0;
    case O::ShowInternet: LobbyShowInternetScreen(); return 0;
    case O::SetAdapter: LobbySetNetworkAdapter((unsigned long)(uint32_t)LobbyDlgCall(LogicDialog(aLogic, kInitAdapter), EeWonLobbyDlgCall::SelectedAddress)); return 0;
    default: return 0;
    }
}
}

// (RustLogic is Rust-made since R6 WON round 56: logicshell.rs MadeLogic; kShellCpp and RustLogic::* gone)

// ---- RoutingLogic.cpp: internet play over WON routing servers (routelogic.rs: every decision); the host's ops,
// each the original's calls on a C++ object. Internet only


namespace WONAPI {
static const GUIString& TX(intptr_t a) { return a != 0 ? *T(a) : gEmptyGUIString; }
static LobbyServer* S(intptr_t a) { return reinterpret_cast<LobbyServer*>(a); }
static LobbyGroup* G(intptr_t a) { return reinterpret_cast<LobbyGroup*>(a); }
static LobbyClient* C(intptr_t a) { return reinterpret_cast<LobbyClient*>(a); }
static LobbyFriend* F(intptr_t a) { return reinterpret_cast<LobbyFriend*>(a); }
static LobbyGame* GM(intptr_t a) { return reinterpret_cast<LobbyGame*>(a); }
static EeWonRouteOp* RtOp(intptr_t a) { return WonPart<EeWonRouteOp>(reinterpret_cast<void*>(a), EeWonCoreObject::RouteOp); }
static long long RtNum(intptr_t a, int inField) { return ee_won_routeop_num(RtOp(a), inField); }
static std::wstring RtText(intptr_t a, int inWhich) { std::wstring s; ee_won_routeop_text(RtOp(a), inWhich, WonWideSink, &s); return s; }
static void Broadcast(LobbyEvent* inEvent) { LobbyBroadcastEvent(inEvent, true); }
// a new op with one reference the Rust gives back
static intptr_t HeldOp(void* inOp)
{
    WonRc(inOp)->AddRef();
    return (intptr_t)inOp;
}
static ComponentEvent* E(intptr_t a) { return reinterpret_cast<ComponentEvent*>(a); }

static intptr_t RoutingHost(void* inObj, EeWonRouteLogicOp inOp, intptr_t a, intptr_t b, intptr_t c, intptr_t d,
                            intptr_t e)
{
    typedef EeWonRouteLogicOp O;
    RustLogic* L = static_cast<RustLogic*>(inObj);
    switch (inOp) {
    // ---- the lobby
    case O::Killed: return ee_won_logicshell_made_killed(L);
    case O::LastInputTick: return (intptr_t)GetLobbyWindow()->GetLastInputTick();
    case O::BroadcastLobby: LobbyBroadcastLobbyEvent((int)a, true); return 0;
    case O::OnInternetScreen: return LobbyOnInternetScreen();
    case O::Sound: LobbyPlaySound(gLobbyResources[a].mSound.get()); return 0;
    case O::ErrorDialog: LobbyDoErrorDialog(gLobbyResources[a].mString, (WONStatus)b); return 0;
    case O::AuthContext: return (intptr_t)GetLobbyAuthContext();
    case O::Lobby:
        switch (a) {
        case 4: LobbyShowLobbyTab(); return 0;
        case 8: LobbyShowInternetScreen(); return 0;
        }
        return 0;
    case O::HandleStaging: { ByteBufferPtr aData; ee_won_routeop_data(RtOp(a), WonByteBufferSink, &aData); if (aData.get() != NULL) ee_won_lobby_staging_bytes(aData->data(), aData->length(), C(b)); return 0; }
    case O::SetBlocked: // blocks or unblocks a player and refreshes the player lists; nothing unless the config's mCDKeyCheck is set
        if (GetLobbyRoot() == NULL || !ee_won_lobbyconf_num(ee_won_lobbyconf_current(), EeWonLobbyConfNum::CdKeyCheck) || (C(a)->MGet(LobbyMF::ClientBlocked) != 0) == (b != 0)) return 0;
        C(a)->MSet(LobbyMF::ClientBlocked, b != 0);
        LobbyBroadcastEvent(ClientChangedEvent(C(a), 4, 2), true);
        return 0;
    case O::SetIgnored: LobbySetClientIgnored(C(a), b != 0, 4); return 0;
    case O::SetLastRoom: LobbySetLastRoom(S(a)->MText(LobbyMF::ServerName), G(b)->MText(LobbyMF::GroupName)); return 0;
    case O::ClientOptions: {
        LobbyOpenRustPopup(EeWonLobbyPopupKind::Client, (intptr_t)C(a), (intptr_t)C(b), (int)c);
        return 0;
    }
    case O::FriendOptions: {
        LobbyOpenRustPopup(EeWonLobbyPopupKind::Friend, (intptr_t)F(a), (int)b);
        return 0;
    }
    // ---- the model
    // (the model's other values, and the routing records read into it, are its Rust objects': modelobj.rs route_op)
    case O::ServerNum: return S(a)->MText(LobbyMF::ServerName) == LobbyGetLastServerName(); // 4 (modelobj.rs answers the others)
    case O::GroupNum: return b == 7 ? G(a)->MText(LobbyMF::GroupName).length() : G(a)->MText(LobbyMF::GroupName) == LobbyGetLastRoomName();
    case O::AddFriendOfClient: return (intptr_t)LobbyAddFriend(C(a)->MText(LobbyMF::ClientName), (unsigned long)C(a)->MGet(LobbyMF::ClientWonUserId));
    case O::AddFriendNamed: return (intptr_t)LobbyAddFriend(*T(a), (unsigned long)b);
    // ---- the routing ops and connection (the ops' and connections' one-call cases are Rust's: netops.rs route_op)
    case O::RSetText: { std::wstring aText = TX(c); ee_won_routeop_set_text_wide(RtOp(a), (int)b, aText.data(), sizeof(wchar_t), aText.length()); return 0; }
    // (ConnAdvertise, the summary's CreateDataObject, is logicshell.rs's: R6 WON lobby and network round 42)
    // ---- the parser, the events, the dialogs
    case O::EventFindServer: return LogicSlot<LobbyServerList>(L, kRoutingServerList)->M(LobbyMC::ServerListFind, (intptr_t)LobbyEvtAddr(E(a), LobbyEvtField::Address).GetValue());
    case O::EventAddressIs: return S(b)->MAddr(LobbyMF::ServerAddress) == LobbyEvtAddr(reinterpret_cast<ComponentEvent*>(a), LobbyEvtField::Address);
    case O::GameNameIsEvent: return GM(a)->MText(LobbyMF::GameName) == LobbyEvtText(reinterpret_cast<ComponentEvent*>(b), LobbyEvtField::RoomName);
    case O::DialogNum: return a == 3 && LogicDialog(L, kRoutingRoom)->GetParent() != NULL; // 1, 2: logicshell.rs's
    case O::RoomDialogEnd: GetLobbyWindow()->EndDialog(-1, NULL, LogicDialog(L, kRoutingRoom)); return 0;
    case O::BadUserIds: {
        std::list<unsigned long> ids;
        LobbyDlgCall(LogicDialog(L, kRoutingBadUser), EeWonLobbyDlgCall::GetIds, (intptr_t)&ids);
        for (std::list<unsigned long>::iterator i = ids.begin(); i != ids.end(); ++i)
            ee_won_routelogic_push(reinterpret_cast<void*>(a), *i);
        return 0;
    }
    // ---- the events
    case O::EvClientChanged: Broadcast(ClientChangedEvent(C(a), (unsigned int)b, (int)c)); return 0;
    case O::EvGroupChanged: Broadcast(GroupChangedEvent(G(a), S(b), (int)c)); return 0;
    case O::EvFriendChanged: Broadcast(FriendChangedEvent(F(a), (int)b)); return 0;
    case O::EvAnnounceFriend: Broadcast(AnnounceFriendEvent(F(a), (int)b, (int)c)); return 0;
    case O::EvAnnounceClient:
        Broadcast(AnnounceClientLocationEvent(C(a), b != 0 ? G(b)->MText(LobbyMF::GroupName) : gEmptyGUIString,
                                                  c != 0 ? G(c)->MText(LobbyMF::GroupName) : gEmptyGUIString, (int)d));
        return 0;
    case O::EvGameChanged: Broadcast(GameChangedEvent(GM(a), (int)b)); return 0;
    case O::EvInvitationRecv:
        Broadcast(GroupInvitationEvent(4, GM(a)->MText(LobbyMF::GameName), (unsigned short)GM(a)->MGet(LobbyMF::GameGroupId), C(b), c != 0,
                                           GUIString(RtText(d, EE_WON_RTT_COMMENT)), false));
        return 0;
    case O::EvInvitationSent:
        Broadcast(GroupInvitationEvent(4, G(a)->MText(LobbyMF::GroupName), (unsigned short)G(a)->MGet(LobbyMF::GroupId), C(b), c != 0, TX(d), true));
        return 0;
    case O::EvJoinAttempt:
        Broadcast(GroupJoinAttemptEvent(6, C(a), GUIString(RtText(b, EE_WON_RTT_COMMENT))));
        return 0;
    case O::EvRecvChat:
        Broadcast(RecvChatEvent((unsigned int)a, (unsigned short)b, C(c), GUIString(RtText(d, EE_WON_RTT_TEXT)), C(e)));
        return 0;
    case O::EvAlertTimed: Broadcast(AlertEvent(4, (int)a, (unsigned long)RtNum(b, EE_WON_RTF_TIME), GUIString(RtText(b, EE_WON_RTT_TEXT)))); return 0;
    case O::EvAlertPlain: Broadcast(AlertEvent(4, (int)a, 0, GUIString(RtText(b, EE_WON_RTT_TEXT)))); return 0;
    case O::EvModeratedGroup: Broadcast(ClientModeratedEvent(C(a), (int)b, G(c)->MText(LobbyMF::GroupName), (int)d, (unsigned long)RtNum(e, EE_WON_RTF_TIME), true, GUIString(RtText(e, EE_WON_RTT_COMMENT)))); return 0;
    case O::EvModeratedServer: Broadcast(ClientModeratedEvent(C(a), (int)b, S(c)->MText(LobbyMF::ServerName), (int)d, (unsigned long)RtNum(e, EE_WON_RTF_TIME), true, GUIString(RtText(e, EE_WON_RTT_COMMENT)))); return 0;
    case O::EvLeftRoom: Broadcast(LeftRoomEvent((int)a, b != 0, c != 0)); return 0;
    case O::EvSyncGameList: Broadcast(SyncGameListEvent(LogicSlot<LobbyGameList>(L, kRoutingGameList))); return 0;
    case O::EvJoinedRoom:
        Broadcast(JoinedRoomEvent(S(a)->MText(LobbyMF::ServerName), G(b)->MText(LobbyMF::GroupName), (unsigned int)c, (unsigned short)S(a)->MGet(LobbyMF::ServerMyClientId),
                                      (LobbyClientList*)G(b)->MGet(LobbyMF::GroupClients)));
        return 0;
    case O::EvServerChanged: Broadcast(ServerChangedEvent(S(a), (int)b)); return 0;
    case O::EvSetChatInput: Broadcast(SetChatInputEvent(2, C(a)->MText(LobbyMF::ClientName), (int)b, false)); return 0;
    case O::EvNotCaptain:
        LobbySendEventTo(ChatCommandErrorEvent(LOBBY_STRING(RoutingLogic_NotCaptain_String)), reinterpret_cast<Component*>(a));
        return 0;
    // ---- the friends' searches, the server and room lists
    case O::StatusOpNew: return HeldOp(ee_won_netmade_udp_sendrecvop(ee_won_userstatus_body(), (const EeWonIpAddr*)LogicSlot<LobbyServerList>(L, kRoutingServerList)->M(LobbyMC::ServerListAddressAt, a), reinterpret_cast<void*>(b)));
    // (the listing is logicshell.rs's Rust list: R6 WON lobby and network round 42)
    case O::DirUpdate: ee_won_lobby_dir_update(LogicSlot<LobbyServerList>(L, kRoutingServerList), reinterpret_cast<EeWonDirList*>(a), NULL); return 0;
    }
    return 0;
}
}

// ---- AccountLogic.cpp: login, accounts, lost password/user name, credits, terms of use (logics.rs); its host

namespace WONAPI {
// the user's terms-of-use times set to the lobby's
static AuthContext* A(intptr_t a) { return reinterpret_cast<AuthContext*>(a); }
static ServerContext* SC(intptr_t a) { return reinterpret_cast<ServerContext*>(a); }

// The host: each case one statement; the decisions and the order are the Rust's (logics.rs, and netlogicops.rs
// for the cases R6 WON round 32 split).
static intptr_t AccountHost(void* inObj, EeWonLogicOp inOp, intptr_t a, intptr_t b, intptr_t c, intptr_t d)
{
    typedef EeWonLogicOp O;
    typedef LobbyEvtField EF;
    RustLogic* aLogic = static_cast<RustLogic*>(inObj);
    switch (inOp) {
    case O::BroadcastLobby: LobbyBroadcastLobbyEvent((int)a, true); return 0;
    case O::Exit: LobbyExit((int)a); return 0;
    case O::AuthContext: return (intptr_t)GetLobbyAuthContext();
    case O::ShowCreateAccount: LobbyShowCreateAccount(); return 0;
    case O::ShowLostPassword: LobbyShowLostPassword(); return 0;
    case O::ShowLostUsername: LobbyShowLostUsername(); return 0;
    case O::UpdateAccountNew: {
        std::wstring aPassword = LobbyEvtText(E(c), EF::NewPassword);
        std::string anEmail = LobbyEvtText(E(c), EF::Email);
        return HeldOp(ee_won_hostop_new_request(ee_won_reqmake_update_account(aPassword.data(), aPassword.size(), sizeof(wchar_t), WonBytes(anEmail), anEmail.size()), true, SC(a), NULL, AUTH_TYPE_SESSION, static_cast<RefCount*>(A(b))));
    }
    case O::CreateAccountNew: {
        std::wstring aName = LobbyEvtStr<std::wstring>(E(b), EF::UserName), aPassword = LobbyEvtStr<std::wstring>(E(b), EF::Password);
        std::string anEmail = LobbyEvtStr<std::string>(E(b), EF::Email);
        return HeldOp(WonNewRequest(ee_won_reqmake_create_account(aName.data(), aName.size(), aPassword.data(), aPassword.size(), sizeof(wchar_t), WonBytes(anEmail), anEmail.size(), LobbyEvtGet(E(b), EF::Newsletter) != 0, (unsigned char)LobbyEvtGet(E(b), EF::Month), (unsigned char)LobbyEvtGet(E(b), EF::Day), (unsigned short)LobbyEvtGet(E(b), EF::Year)), SC(a)));
    }
    case O::BroadcastAccount:
        LobbyBroadcastEvent(QueryAccountResultEvent(WonHostBytes(R(a), EE_WON_REQOP_ACCOUNT_EMAIL), ee_won_hostop_num(WonHostOf(R(a)), EE_WON_REQOP_ACCOUNT_NEWSLETTER, 1) != 0), true);
        return 0;
    case O::UserSetTOUNow: { long aSys, aGame; ee_won_lobbyprv_tou_times(&aSys, &aGame); LobbyUserSetTOU(reinterpret_cast<LobbyUserInfo*>(a), aSys, aGame); } return 0;
    case O::SaveGlobalPrefsNow: LobbySaveGlobalPrefs(true); return 0;
    case O::SetCurrentUser: LobbySetCurrentUser(reinterpret_cast<LobbyUserInfo*>(a)); return 0;
    case O::BroadcastLoginFields: LobbyBroadcastEvent(SetLoginFieldsEvent(GUIString(LobbyEvtStr<std::wstring>(E(a), EF::UserName)), GUIString(LobbyEvtStr<std::wstring>(E(a), EF::Password)), false), true); return 0;
    case O::RootWindow: return (intptr_t)LobbyGetRootWindow();
    case O::KeyMod: return reinterpret_cast<Window*>(a)->GetKeyMod();
    case O::UserTOUNewer: return ee_won_lobbyprv_tou_newer(LobbyUserTOU(reinterpret_cast<LobbyUserInfo*>(a), 0), LobbyUserTOU(reinterpret_cast<LobbyUserInfo*>(a), 1));
    case O::AuthSetUserNameOf: A(a)->SetUserName(LobbyEvtStr<std::wstring>(E(b), EF::UserName)); return 0;
    case O::AuthSetPasswordOf: A(a)->SetPassword(LobbyEvtStr<std::wstring>(E(b), EF::Password)); return 0;
    case O::CDKeyValid: return LobbyIsCDKeyValid();
    default: return 0;
    }
}
}

// ---- PingLogic.cpp: game pings over the lobby UDP manager (logics.rs: the queue, ids, retries, bytes); its host

// One ping of a game host, retried by PingLogic: the original's PingGameOp (0x98 bytes) is a UDPManagerSendRecvOp
// with a Rust body since R6 WON lobby and network round 36 (logics.rs EeWonPingOp: the game, the request id, the
// ping, the flags, the retries, the reply; its RunHook and CheckResponse)
namespace WONAPI {
// a reader over a Rust reader's state, the position written back
template <class F> static intptr_t WithReader(intptr_t inState, F inRead)
{
    ReadBuffer aReader(NULL, 0);
    aReader.mState = *reinterpret_cast<EeWonReadBuffer*>(inState);
    intptr_t aResult = inRead(aReader);
    *reinterpret_cast<EeWonReadBuffer*>(inState) = aReader.mState;
    return aResult;
}

static intptr_t PingLogicHost(void* inObj, EeWonLogicOp inOp, intptr_t a, intptr_t b, intptr_t c, intptr_t d)
{
    typedef EeWonLogicOp O;
    switch (inOp) {
    case O::ReplyNew: return (intptr_t)new WriteBuffer(3, true);
    case O::BufAppend: reinterpret_cast<WriteBuffer*>(a)->AppendBytes(reinterpret_cast<const void*>(b), (unsigned long)c); return 0;
    case O::WriteSummary: GM(a)->MBuf(EeWonModelBufCall::WriteSummary, b); return 0;
    case O::WriteDetails: if (GM(a)->mExtra) ee_won_eegame_call((EeWonEeGame*)GM(a)->mExtra, EeWonEeGameCall::WriteDetailsHook, b, 0, 0, 0); return 0;
    case O::ReplySend: {
        ByteBufferPtr aBytes = reinterpret_cast<WriteBuffer*>(b)->ToByteBuffer(true);
        IPAddr aFrom = IPAddr::FromValue(ee_won_udprecvop_address(WonPart<EeWonUdpRecvOp>(reinterpret_cast<void*>(c), EeWonCoreObject::UdpRecv)));
        ee_won_udpmanager_send(WonPart<EeWonUdpManager>(reinterpret_cast<void*>(a), EeWonCoreObject::UdpManager), const_cast<ByteBuffer*>(aBytes.get()), aFrom.GetValue());
        return 0;
    }
    case O::BufFree: delete reinterpret_cast<WriteBuffer*>(a); return 0;
    // (the ping op's request bytes and time are its Rust body's: logics.rs EeWonPingOp, R6 WON round 40)
    case O::ReadSummary: return WithReader(b, [a](ReadBuffer& r) -> intptr_t { return GM(a)->MBuf(EeWonModelBufCall::ReadSummary, (intptr_t)&r) != 0 ? 1 : 0; });
    case O::ReadDetails: return WithReader(b, [a](ReadBuffer& r) -> intptr_t { GM(a)->MBuf(EeWonModelBufCall::ReadDetails, (intptr_t)&r); return 0; });
    case O::BroadcastGameChanged: LobbyBroadcastEvent(GameChangedEvent(GM(a), 2), true); return 0;
    case O::NewPingOp: return HeldOp(ee_won_netmade_udp_sendrecvop(ee_won_pingop_body(a, PingLogicHost, (unsigned short)b, (unsigned char)c), (const EeWonIpAddr*)GM(a)->MGet(LobbyMF::GameAddress), reinterpret_cast<void*>(d)));
    default: return 0;
    }
}
}

// ---- DialogLogic.cpp: the lobby's modal dialogs (dlglogic.rs: the stack, the status op, every method); its host

namespace WONAPI {

static intptr_t DialogLogicHost(void* inLogic, EeWonDlgLogicOp inOp, intptr_t a, intptr_t b, intptr_t c, intptr_t d);

// ---- the host

static Component* FindDialog(ComponentConfig* inConfig, bool inStatus)
{
    SmartPtr<Component> aPtr;
    if (inStatus) SafeGetDialog(inConfig, aPtr, EeWonLobbyDlgKind::Status, "StatusDialog", "DialogLogic.cpp", 49);
    else SafeGetDialog(inConfig, aPtr, EeWonLobbyDlgKind::OkCancel, "OkCancelDialog", "DialogLogic.cpp", 48);
    Component* aFound = aPtr.get();
    if (aFound != NULL)
        aFound->AddRef();
    return aFound;
}

static SmartPtr<Window> sDlgNewWindow;
// the dialogs' texts are lobbytext.rs's since R6 WON GUI round 40, which calls a dialog's Rust object, reads a logic's
// dialogs, an input box's text and a combo box's input box at these offsets
static const bool sDlgAtRegistered = (ee_won_lobbytext_dialog_at(1, EE_WON_COMBO_PARTS_AT), true);

static intptr_t DialogLogicHost(void* inLogic, EeWonDlgLogicOp inOp, intptr_t a, intptr_t b, intptr_t c, intptr_t d)
{
    typedef EeWonDlgLogicOp Op;
    Component* aComp = reinterpret_cast<Component*>(a);
    Window* aWindow = reinterpret_cast<Window*>(a);
    switch (inOp) {
    case Op::FindOkCancel: return (intptr_t)FindDialog(reinterpret_cast<ComponentConfig*>(a), false);
    case Op::FindStatus: return (intptr_t)FindDialog(reinterpret_cast<ComponentConfig*>(a), true);
    case Op::EndDialog: GetLobbyWindow()->EndDialog(-1, NULL, aComp); return 0;
    case Op::LobbyRoot: return (intptr_t)static_cast<Component*>(GetLobbyRoot());
    case Op::RootWindow: return (intptr_t)LobbyGetRootWindow();
    case Op::WindowClose: aWindow->Close(); return 0;
    case Op::SetClientSize: aWindow->SetClientSize((int)b, (int)c); return 0;
    case Op::WindowRoot: return (intptr_t)static_cast<Component*>(aWindow->mRoot.get());
    case Op::WindowCenter: aWindow->Center(true); return 0;
    case Op::CenterLayout:
        CenterLayout::Center(static_cast<Container*>(aComp), reinterpret_cast<Component*>(b), true, true);
        return 0;
    case Op::WindowShow: aWindow->Show(true); return 0;
    case Op::RunDialog: return aWindow->RunDialog(reinterpret_cast<Component*>(b));
    case Op::SoundEffects: return LobbyGetLobbySoundEffects() ? 1 : 0;
    case Op::PlayErrorSound: LobbyPlaySound(LOBBY_SOUND(LobbyGlobal_Error_Sound).get()); return 0;
    // R6 WON lobby and network round 35: the statements of the cases logicsplit.rs composes (WmPopups, Bounds,
    case Op::WmDefault: return (intptr_t)WONAPI::WindowManager::GetDefaultWindowManager();
    case Op::WmPopupsOf: return reinterpret_cast<WindowManager*>(a)->GetPopupsInOwnWindow() ? 1 : 0;
    case Op::NewWindowMake: sDlgNewWindow = CreateNativeWindow(); return 0;
    case Op::NewWindowOneComponent: sDlgNewWindow->SetOneComponentWindow(true); return 0;
    case Op::NewWindowGet: return (intptr_t)sDlgNewWindow.get();
    case Op::NewWindowDrop: sDlgNewWindow = NULL; return 0;
    case Op::WindowSetParent: aWindow->SetParent(reinterpret_cast<Window*>(b)); return 0;
    case Op::WindowSetPopupStyle: aWindow->SetStyle(0x22); return 0;
    case Op::WindowCreatePopup: aWindow->Create(WONRectangle(0, 0, 100, 100)); return 0;
    case Op::WindowListenRoot: LobbyAddLogicListener(aWindow->mRoot.get()); return 0;
    case Op::WindowRootSetScheme: aWindow->mRoot->SetColorScheme(LobbyGetColorScheme()); return 0;
    case Op::InvalidateRect: {
        const int* aRect = reinterpret_cast<const int*>(b);
        WONRectangle aBounds(aRect[0], aRect[1], aRect[2], aRect[3]);
        static_cast<Container*>(aComp)->InvalidateRect(aBounds);
        return 0;
    }
    }
    return 0;
}
}


extern "C" intptr_t ee_won_lobbycpp_call(void* inLogic, EeWonLobbyOp inOp, void* inA, void* inB, intptr_t inC,
                                         intptr_t inD);

// ---- StagingLogic: the RustLogic of kind Staging (its virtuals and its dialog's lookup: logicshell.rs)

namespace WONAPI {
// The room message from the buffer's position (ee_won reads its type and fixed fields)
static void StagingHandleBytes(RustLogic* inStaging, ReadBuffer inBuffer, LobbyClient* inClient)
{
    ee_won_staging_call((EeWonStaging*)LogicRust(inStaging), EeWonStagingCall::HandleMessage, &inBuffer, inClient, (intptr_t)(reinterpret_cast<const uint8_t*>(inBuffer.data()) + inBuffer.pos()), (intptr_t)(inBuffer.length() - inBuffer.pos()));
}
}

// ---- the calls out

// a message op's message: the C++ ByteBuffer, or one over the bytes Rust built, or none
const ByteBuffer* WONAPI::LobbyHostMessage(void* inBuffer, intptr_t inBytes, intptr_t inLength, ByteBufferPtr& outHold)
{
    if (inBuffer != NULL) return static_cast<const ByteBuffer*>(inBuffer);
    if (inBytes == 0) return NULL;
    outHold = new ByteBuffer(reinterpret_cast<const void*>(inBytes), (unsigned long)inLength, false);
    return outHold.get();
}

template <class T> static intptr_t Held(T* inObj)
{
    if (inObj != NULL) inObj->AddRef();
    return (intptr_t)inObj;
}

// ---- LanLogic (LanLogicHost.cpp's until WON lobby/net 43: the shell of LanLogic, a Rust object since round 20,
// lanobj.rs, its members lanown.rs's), LobbyLanSocket and the helpers of its ops

// a wide string as the UTF-16 LE bytes the Rust side takes
static std::string LanUtf16(const std::wstring& inText)
{
    std::string aBytes;
    WideAppendUtf16LE(aBytes, inText);
    return aBytes;
}
// UTF-16 units from the Rust side as a wide string
static std::wstring LanWide(intptr_t inUnits, intptr_t inCount)
{
    std::wstring anOut;
    const uint16_t* aUnits = reinterpret_cast<const uint16_t*>(inUnits);
    for (intptr_t i = 0; i < inCount; i++)
        WideAppendUtf16Unit(anOut, aUnits[i]);
    return anOut;
}
static void Take(void* inSink, const std::string& inBytes)
{
    ee_won_lobby_sink(inSink, reinterpret_cast<const uint8_t*>(inBytes.data()), inBytes.length());
}

// ---- the LanLogic ops (lobbyhost.rs documents each)



extern "C" intptr_t ee_won_lobbycpp_call(void* inLogic, EeWonLobbyOp inOp, void* inA, void* inB, intptr_t inC,
                                         intptr_t inD)
{
    // the C++ object the Rust one belongs to (a StagingLogic for the St ops, a LanLogic for the Lan ops)
    RustLogic* st = static_cast<RustLogic*>(inLogic);
    LobbyGame* g = static_cast<LobbyGame*>(inA);
    LobbyClient* cl = static_cast<LobbyClient*>(inA);
    LobbyClient* clB = static_cast<LobbyClient*>(inB);
    ReadBuffer* buf = static_cast<ReadBuffer*>(inB);
    RustLogic* l = st;   // a LanLogic for the Lan ops
    LobbyLanClient* lc = static_cast<LobbyLanClient*>(cl);
    ByteBufferPtr aHold;
    switch (inOp) {
    // StagingLogic's members
    case EeWonLobbyOp::StSetMyClientFromNet: LogicSetSlot(st, kStagingMyClient, (LobbyClient*)ee_won_netdisp_call(NULL, EeWonNetDispCall::MyClient, 0, 0)); return (intptr_t)LogicSlot<LobbyClient>(st, kStagingMyClient);
    case EeWonLobbyOp::StSendJoinRequest: { ByteBuffer* jb = (ByteBuffer*)LogicSlot<LobbyGame>(st, kStagingGame)->MBuf(EeWonModelBufCall::JoinRequest); ee_won_staging_call((EeWonStaging*)LogicRust(st), EeWonStagingCall::SendToCaptain, jb, NULL, jb != NULL ? (intptr_t)jb->data() : 0, jb != NULL ? (intptr_t)jb->length() : 0); jb->Release(); return 0; }
    // StCreateDialogRun, StTakeDialogGame and GameNewCopy are lobbyops.rs's over these (R6 WON round 32)
    case EeWonLobbyOp::StDialogGameHeld: return LobbyDlgCall(LogicDialog(st, kStagingCreateGame), EeWonLobbyDlgCall::GetGame); // (held)
    case EeWonLobbyOp::GameSetMyAddress: g->MSetAddr(LobbyMF::GameAddress, IPAddr::FromValue(ee_won_lobbyprv_my_address((int)inC))); return 0; // public unless room spec 1 or UseLocalIP
    case EeWonLobbyOp::StClientModerated: LobbyBroadcastEvent(ClientModeratedEvent(cl, (int)inC, LogicSlot<LobbyGame>(st, kStagingGame)->MText(LobbyMF::GameName), (int)(inD >> 1), 0, (inD & 1) != 0, gEmptyGUIString), true); return 0;
    // a game
    // GameResetReadyFlags and GameJoinReplySend are lobbyops.rs's over these (R6 WON round 36)
    case EeWonLobbyOp::GameJoinReplyHeld: return LobbyReadGuard([&] { return g->MBuf(EeWonModelBufCall::JoinReply, (intptr_t)buf, inD); });
    case EeWonLobbyOp::StSendToClientBuf: { const ByteBuffer* sb = static_cast<const ByteBuffer*>(inA); ee_won_staging_call((EeWonStaging*)LogicRust(st), EeWonStagingCall::SendToClient, const_cast<ByteBuffer*>(sb), clB, sb != NULL ? (intptr_t)sb->data() : 0, sb != NULL ? (intptr_t)sb->length() : 0); return 0; }
    case EeWonLobbyOp::GameHandleJoinReply: return LobbyReadGuard([&] { return (short)g->MBuf(EeWonModelBufCall::HandleJoinReply, (intptr_t)buf); });
    case EeWonLobbyOp::GameHandleGameMessage: return LobbyReadGuard([&] { if (g->mExtra) WonRethrow(ee_won_eegame_call((EeWonEeGame*)g->mExtra, EeWonEeGameCall::HandleGameMessageHook, (unsigned char)inC, (intptr_t)buf, inD, 0)); return 0; });
    case EeWonLobbyOp::GameShowStatus: { // (SDK LobbyDialog::DoErrorDialog: an error dialog with the title and text)
        GUIStringData* sd = (GUIStringData*)g->MBuf(EeWonModelBufCall::StatusString, (short)inC);
        GUIString aText(sd); sd->Release();
        ee_won_lobby_show_error(&LOBBY_STRING(GameStagingLogic_JoinGameErrorTitle_String), &aText);
        return 0;
    }
    case EeWonLobbyOp::GameDirectConnect: LobbyDispatchEvent(ChangeDirectConnectEvent(1, g)); return 0;
    case EeWonLobbyOp::GameShowOptions: {
        LobbyOpenRustPopup(EeWonLobbyPopupKind::Game, (intptr_t)g);
        return 0;
    }
    // a client
    // ClientReadPlayer and ClientBroadcastJoined are lobbyops.rs's over these (R6 WON round 36)
    case EeWonLobbyOp::PlayerReadFrom: return LobbyReadGuard([&] { return static_cast<LobbyPlayer*>(inA)->MBuf(EeWonModelBufCall::PlayerReadFrom, (intptr_t)buf) != 0; });
    case EeWonLobbyOp::WbufNew: return (intptr_t) new WriteBuffer(0, true);
    case EeWonLobbyOp::WbufAppend: static_cast<WriteBuffer*>(inA)->AppendBytes(reinterpret_cast<const void*>(inC), (unsigned long)inD); return 0;
    case EeWonLobbyOp::ClientWritePlayer: ((LobbyPlayer*)cl->MGet(LobbyMF::ClientPlayer))->MBuf(EeWonModelBufCall::PlayerWriteTo, (intptr_t)inB); return 0;
    case EeWonLobbyOp::StBroadcastWbuf: { ByteBufferPtr bb = static_cast<WriteBuffer*>(inA)->ToByteBuffer(true); ee_won_staging_call((EeWonStaging*)LogicRust(st), EeWonStagingCall::BroadcastToGame, const_cast<ByteBuffer*>(bb.get()), NULL, bb.get() != NULL ? (intptr_t)bb->data() : 0, bb.get() != NULL ? (intptr_t)bb->length() : 0); return 0; }
    case EeWonLobbyOp::WbufFree: delete static_cast<WriteBuffer*>(inA); return 0;
    case EeWonLobbyOp::ClientChanged: LobbyBroadcastEvent(PlayerChangedEvent(cl, (int)inC), true); return 0;
    case EeWonLobbyOp::ClientTeamChanged: LobbyBroadcastEvent(PlayerTeamChangedEvent(cl, (int)inC), true); return 0;
    // a message, a read buffer, events
    case EeWonLobbyOp::BufSkip: buf->SetPos((int)(buf->pos() + inC)); return 0;
    case EeWonLobbyOp::HandleBytes: StagingHandleBytes(st, ReadBuffer(reinterpret_cast<const void*>(inC), (unsigned long)inD), clB); return 0;
    case EeWonLobbyOp::NetSendToCaptain: ee_won_netdisp_call(NULL, EeWonNetDispCall::SendToCaptain, (intptr_t)LobbyHostMessage(inA, inC, inD, aHold), 0); return 0;
    case EeWonLobbyOp::NetBroadcastToGame: ee_won_netdisp_call(NULL, EeWonNetDispCall::BroadcastToGame, (intptr_t)LobbyHostMessage(inA, inC, inD, aHold), 0); return 0;
    case EeWonLobbyOp::NetSendToClient: ee_won_netdisp_call(NULL, EeWonNetDispCall::SendToClient, (intptr_t)clB, (intptr_t)LobbyHostMessage(inA, inC, inD, aHold)); return 0;
    // the lobby
    case EeWonLobbyOp::BroadcastLobbyEvent: LobbyBroadcastLobbyEvent((int)inC, true); return 0;
    // RunWaitOp is lobbyops.rs's over these and LanTimerAlloc (R6 WON round 36)
    case EeWonLobbyOp::PlaySound: LobbyPlaySound(gLobbyResources[inC].mSound.get()); return 0; // a resource row
    case EeWonLobbyOp::GameScreenType: return LobbyGetGameScreenType();
    // the statements of the cases lobbyops.rs answers (R6 WONLobby round 29: the join op, the logout, leaving a game,
    // the game's progress and details, the join without a ping)
    case EeWonLobbyOp::ShowLoginScreen: LobbyShowLoginScreen();
        return 0;
    case EeWonLobbyOp::Exit: LobbyExit((int)inC); return 0;
    case EeWonLobbyOp::Now: return (intptr_t)time(NULL);
    // LanLogic's ops (LanLogicHost.cpp's until WON lobby/net 43; lobbyhost.rs documents each; the sockets', timers'
    // and subnets' are netops.rs's and logicshell.rs's since R6 WON round 53)
    case EeWonLobbyOp::LanGamePasswordIs: return LanWide(inC, inD) == std::wstring(g->MText(LobbyMF::GamePassword));
    // LanNewClient, LanPortDialogRun and LanNewTimer are lobbyops.rs's over these (R6 WON round 32)
    case EeWonLobbyOp::LanClientSetName: lc->MSetText(LobbyMF::ClientName, GUIString(LanWide(inC, inD))); return 0;
    case EeWonLobbyOp::LanClientChanged:
        LobbyBroadcastEvent(ClientChangedEvent(cl, 8, (int)inC), true);
        return 0;
    case EeWonLobbyOp::LanClientSocketSend: ee_won_queuesocket_queue_op(WonQueueOf(static_cast<RefCount*>(static_cast<LobbyLanClient*>(inB)->mExtra)), ee_won_netmade_socketop(EeWonCoreSocketOp::SendMsg, NULL, const_cast<ByteBuffer*>(LobbyHostMessage(inA, inC, inD, aHold)), NULL, 0), -1); return 0;
    case EeWonLobbyOp::LanRecvChat: LobbyBroadcastEvent(RecvChatEvent(8, (unsigned long)(inD >> 32), cl, LanWide(inC, inD & 0xffffffff), static_cast<LobbyClient*>(inB)), true); return 0;
    // LanStagingRead is lobbyops.rs's over this (R6 WON round 36)
    case EeWonLobbyOp::LanStagingBytes: ee_won_lobby_staging_bytes(reinterpret_cast<const void*>(inC), (size_t)inD, clB); return 0;
    case EeWonLobbyOp::SetClientIgnored: LobbySetClientIgnored(cl, inC != 0, (int)inD); return 0;
    case EeWonLobbyOp::LanSetChatInput:
        LobbyBroadcastEvent(SetChatInputEvent(2, cl->MText(LobbyMF::ClientName), (int)inC, false), true);
        return 0;
    case EeWonLobbyOp::LanChatCommandError:
        LobbySendEventTo(ChatCommandErrorEvent(LOBBY_STRING(RoutingLogic_InvalidCommand_String)), static_cast<Component*>(inA));
        return 0;
    case EeWonLobbyOp::ShowLanScreen: LobbyShowLanScreen(); return 0;
    case EeWonLobbyOp::LanNameTake: Take(inB, LanUtf16(LobbyGetLanName())); return 0;
    // the C++ calls of the cases over the members (lanown.rs)
    case EeWonLobbyOp::LanSyncGameList: LobbyBroadcastEvent(SyncGameListEvent(static_cast<LobbyGameList*>(inA)), true); return 0;
    case EeWonLobbyOp::LanGameChanged: LobbyBroadcastEvent(GameChangedEvent(g, (int)inC), true); return 0;
    case EeWonLobbyOp::LanJoinedRoom:
        LobbyBroadcastEvent(JoinedRoomEvent("", g->MText(LobbyMF::GameName), 10, (unsigned short)inC, (LobbyClientList*)g->MGet(LobbyMF::GameClients)), true);
        return 0;
    // (LanSummaryTake is lobbyops.rs's over the model's host: R6 WON lobby and network round 42)
    case EeWonLobbyOp::LanDirectAddressAt:
        ee_won_ipaddr_assign(static_cast<EeWonIpAddr*>(inA), LobbyGetDirectConnectAddressAt((size_t)inC).GetValue());
        return 0;
    case EeWonLobbyOp::LanDirectNameAt: g->MSetText(LobbyMF::GameName, LobbyGetDirectConnectNameAt((size_t)inC)); return 0;
    case EeWonLobbyOp::LanRemoveSavedDirect: LobbyRemoveDirectConnect(g->MAddr(LobbyMF::GameAddress)); return 0;
    // LanDirectAsk and LanReadSummary are lobbyops.rs's over these (R6 WON round 36)
    case EeWonLobbyOp::LanGameReadSummary: return LobbyReadGuard([&] { ReadBuffer aBuffer(reinterpret_cast<const void*>(inC), (unsigned long)inD); return static_cast<LobbyGame*>(inB)->MBuf(EeWonModelBufCall::ReadSummary, (intptr_t)&aBuffer) != 0; });
    case EeWonLobbyOp::LanClientOptions: {
        LobbyOpenRustPopup(EeWonLobbyPopupKind::Client, (intptr_t)cl, (intptr_t)inB, (int)inC);
        return 0;
    }
    // the statements of the cases lobbyops.rs answers (R6 WONLobby round 29: the certificate, the peer
    // authentication, the listen, the discovery socket, the connect and register, the sockets' completions, the
    // whisper, the LAN name and port, the direct connections)
    case EeWonLobbyOp::AuthGet: return (intptr_t)GetLobbyAuthContext();
    case EeWonLobbyOp::AuthSetAutoRefresh: static_cast<AuthContext*>(inA)->SetDoAutoRefresh(inC != 0);
        return 0;
    case EeWonLobbyOp::AuthIsExpired: return static_cast<AuthContext*>(inA)->IsExpired((time_t)inC) ? 1 : 0;
    case EeWonLobbyOp::AuthClearUserName: static_cast<AuthContext*>(inA)->SetUserName(std::wstring());
        return 0;
    case EeWonLobbyOp::AuthClearPassword: static_cast<AuthContext*>(inA)->SetPassword(std::wstring());
        return 0;
    case EeWonLobbyOp::AuthCommunity: return (intptr_t)(DWORD)ee_won_authctx_peer_num(static_cast<AuthContext*>(inA)->Core(), EE_WON_AUTHOBJ_FIRST_COMMUNITY); // GetPeerData()->GetFirstCommunity()
    case EeWonLobbyOp::CdKeyValid: return LobbyIsCDKeyValid() ? 1 : 0;
    case EeWonLobbyOp::PlayWhisperSound: LobbyPlaySound(LOBBY_SOUND(LobbyGlobal_WhisperRecv_Sound).get());
        return 0;
    case EeWonLobbyOp::LanSetBroadcastPortTo: LobbySetLanBroadcastPort((int)inC);
        return 0;
    case EeWonLobbyOp::ErrorDialogRow: LobbyDoErrorDialog(gLobbyResources[inC].mString, (WONStatus)inD);
        return 0;
    case EeWonLobbyOp::LanBroadcastAddrAssign: ee_won_ipaddr_assign(static_cast<EeWonIpAddr*>(inA), IPAddr::GetBroadcastAddr(LobbyGetLanBroadcastPort()).GetValue());
        return 0;
    case EeWonLobbyOp::LanBindBroadcast: return ee_won_netmade_bind_local(inA, LobbyGetLanBroadcastPort(), 1);
    case EeWonLobbyOp::LanNewPeerAuthConnect: return Held(WonRc(ee_won_netmade_host_op_init(ee_won_hostop_peerauth(reinterpret_cast<const uint8_t*>(g->MAddr(LobbyMF::GameAddress).GetSixByte()), true), EeWonHostInit::PeerAuth, static_cast<RefCount*>(reinterpret_cast<AuthContext*>(inC)), inB, AUTH_TYPE_PERSISTENT)));
    case EeWonLobbyOp::LanNewConnect: return Held(WonRc(ee_won_netmade_socketop(EeWonCoreSocketOp::Connect, inB, NULL, (const EeWonIpAddr*)g->MGet(LobbyMF::GameAddress), 0)));
    default: return 0;
    }
}

// (the lobby model's shells are Rust-made RcBoxedExtra records since R6 WON round 56: modelobj.rs; ModelHost gone)

// Registers the six logic hosts for gameprv.rs (R6 WON round 56)
namespace WONAPI {
static const EeWonLogicHosts kLogicHosts = {InitHost, RoutingHost, AccountHost, PingLogicHost, DialogLogicHost, ee_won_lobbycpp_call};
[[maybe_unused]] static const bool sLogicHosts = (ee_won_lobbyprv_set_logic_hosts(&kLogicHosts), true);
}

// ---- LobbyNetCtrlHost.cpp (merged into this unit, R6 WON lobby and network round 45: most of its cases are
// ee_won_lobby ctlgame.rs's; what is left needs the C++ classes: the dynamic casts, the shells and their virtuals,
// the chat links, the config readers' exceptions, the C++ dialogs' and menus' members)
// The Internet lobby's controls in Rust (R6 WONLobby round 13): ServerListCtrl and its rows (srvlistctl.rs), ChatCtrl
// (chatctl.rs) and the room tree, the friends and user lists, the quick play, login and account panels, the login
// screen's pages, the direct-connect tab and the room label (netctl.rs) are lobbyctl.rs kinds, as are the lobby
// screens' controls (R6 WONLobby round 4: GameBrowserCtrl, GameStagingCtrl, LobbyOptionsCtrl, GameUserListCtrl, the
// EE room's option controls; lobbyctl.rs). This unit is the controls' host (LobbyCtrlHost.cpp's merged in WON
// lobby/net 43), their shells, the rows' virtuals (one forward each), the filter combo's row, the chat links, the
// room, friend and user rows, the config readers and the cross-promotion button.
// The lobby's small dialogs (R6 WONLobby rounds 1-6: LanNameDialog .. AdminActionDialog, StatusDialog, OkCancelDialog,
// RoomDialog, TOUDialog, BadUserDialog, ChooseNetworkAdapterDialog, CreditsDialog and the EE game room's connect and
// saved game dialogs) are lobbydlg.rs objects and the options popups (ClientOptionsPopup, GameOptionsPopup,
// FriendOptionsPopup) lobbypopup.rs objects; their C++ shells and hosts and the credits' scrolling text component are
// at the end of this unit (LobbyDialogHost.cpp's until R6 WON lobby/net round 44).
#include <stdio.h>
#include <string.h>
#include "rust/won_gui/guiconf.h"
#include "rust/won_lobby/chatlink.h"
#include "rust/won_lobby/rows.h"
#include "rust/won_net/http.h"
#include "platform/PlatFile.h"
using namespace WONAPI;

namespace WONAPI {

// ---- the host

static GUIString Txt(intptr_t inData) { return inData != 0 ? GUIString((GUIStringData*)inData) : GUIString(); }
static intptr_t Dat(const GUIString& inText) { return (intptr_t)inText.mData.get(); }
static int Lo(intptr_t v) { return (int)(int32_t)(v & 0xffffffff); }
static int Hi(intptr_t v) { return (int)(v >> 32); }
static const GUIString& ResText(intptr_t inRes) { return gLobbyResources[inRes].mString; }
static Image* ResImage(intptr_t inRes) { return gLobbyResources[inRes].mImage.get(); }

// a held text: one reference the Rust gives back
static intptr_t Held(const GUIString& inText)
{
    GUIStringData* aData = inText.mData.get();
    aData->AddRef();
    return (intptr_t)aData;
}

// the locals of the compound cases hostops.rs composes (R6 WON round 35): an HTTP document's path, ChatAddFormatted's
// links and fonts and DeliverCreateAccount's event (the texts and the events' members are lobbytext.rs's since R6 WON
// GUI round 40, the text rows' text and colour and the parser's Rust object read in place)
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Winvalid-offsetof"
static_assert(offsetof(Image, mRust) == 16, "widgets.rs IMAGE_RUST_AT");
static_assert(EE_WON_TEXT_ITEM_TEXT_AT + 8 == 48 && EE_WON_TEXT_ITEM_TEXT_AT + 16 == 56 && EE_WON_COMBO_PARTS_AT + 24 == 96,
              "widgets.rs ITEM_FONT_AT, ITEM_IMAGE_AT, COMBO_LIST_AT");
static_assert(offsetof(ChatCommandParser, mParser) == EE_WON_CHAT_PARSER_AT, "lobbytext.rs");
#pragma clang diagnostic pop
static std::string sEELobbyBytes;

// ---- the config readers: the lobby controls' config kinds (R6 WON lobby/net round 40: ChatCtrlConfig ..
// CreditsDialogConfig, once nine classes in four units) are lobbycfgrd.rs's whole since R6 WON round 54 (its C++
// host gone: the game's configs ask it through compcfg.rs set_lobby_reader)


// the lobby controls' host (LobbyCtrlHost.cpp's and this unit's until WON lobby/net 43): each op the original's
// statements on a control, a row, a text, a graphics context or a lobby global, with no decision (the model's, the
// events', the rows' and the widgets' Rust objects answer theirs before it: lobbyctl.rs)
static intptr_t LobbyCtrlHost(void* inCtx, EeWonLobbyCtlOp inOp, intptr_t a, intptr_t b, intptr_t c)
{
    typedef EeWonLobbyCtlOp Op;
    // the control (a Rust-made Container or Dialog) as its Container
    Container* inCtl = static_cast<Container*>(inCtx);
    Component* aComp = reinterpret_cast<Component*>(a);
    LobbyClient* aClient = reinterpret_cast<LobbyClient*>(a);
    switch (inOp) {
    // ButtonSetText / LabelSetText: their strings come as resource rows (lobbyctl.rs string_row: ButtonSetRes,
    // LabelSetRes, below)
    case Op::BroadcastWhisper:
        LobbyBroadcastEvent(SetChatInputEvent(2, aClient->MText(LobbyMF::ClientName), (int)b, false), true);
        return 0;
    case Op::BroadcastLobbyEvent: LobbyBroadcastLobbyEvent((int)a, b != 0); return 0;
    case Op::ResetNetworkAdapter: LobbySetNetworkAdapter(LobbyGetNetworkAdapter()); return 0;
    case Op::CurrentScreen: return (intptr_t)LobbyGetCurrentScreen();
    case Op::OnLoginScreen: return LobbyOnLoginScreen() ? 1 : 0;
    case Op::OnLanScreen: return LobbyOnLanScreen() ? 1 : 0;
    // IconSetImage: its picture comes as a resource row (rows.rs icon_res)
    case Op::IconSetRes: ee_won_image_comp_set(reinterpret_cast<Component*>(a), gLobbyResources[b].mImage.get()); return 0;
    // EELobbyPlayerOptionsCtrl
    case Op::MyPlayerReady: return GetMyLobbyPlayer()->MGet(LobbyMF::PlayerReady) != 0 ? 1 : 0;
    // the model's ops are answered by its Rust objects (modelobj.rs) before the host
    // the game list's rows are rows.rs's: their control (the list's grandparent) and their game's address text
    // round 16: the lobby's rows (rows.rs; RustRow and RustTextRow over their Rust states)
    // (RowTextPaint, RowTextCalc and RowTextCompare, TextListItem's own virtuals, are ee_won_gui itemobj.rs's: rows.rs)
    // the statements of the cases hostops.rs answers (R6 WONLobby round 29: the ping bars, the rows' counts, the
    // summaries, the filter row, the room events, the event items, the numbers, the saved game dialog)
    // the statements of the compound cases hostops.rs composes in the game (R6 WON round 35)
    case Op::BytesOfHttpDocSys: sEELobbyBytes = WonHostBytes(reinterpret_cast<void*>(a), EE_WON_HTTPDOC_PATH, HTTPDocOwner_Sys); return 0;
    case Op::BytesOfHttpDocGame: sEELobbyBytes = WonHostBytes(reinterpret_cast<void*>(a), EE_WON_HTTPDOC_PATH, HTTPDocOwner_Game); return 0;
    case Op::BytesLen: return (intptr_t)sEELobbyBytes.length();
    case Op::BytesCopy: memcpy(reinterpret_cast<char*>(a), sEELobbyBytes.data(), (size_t)b); return 0;
    case Op::BytesDrop: std::string().swap(sEELobbyBytes); return 0;
    case Op::RoomChatParser: return (intptr_t)LobbyGetRoomChatParser((int)a);
    // the small controls' ops
    case Op::AuthContext: return (intptr_t)GetLobbyAuthContext();
    case Op::InputSetAuthName: WONInputSetText(aComp, GUIString(reinterpret_cast<AuthContext*>(b)->GetName()), true); return 0;
    case Op::AuthPassword: return Held(GUIString(reinterpret_cast<AuthContext*>(a)->GetPassword()));
    case Op::HttpDocIsMotd: return ee_won_hostop_num(WonHostOf(reinterpret_cast<void*>(a)), EE_WON_HTTPDOC_TYPE, 0) == HTTPDocType_MOTD ? 1 : 0;
    default: break;
    }
    return 0;
}

// ---- the controls' shells (LobbyCtrlHost.cpp's until WON lobby/net 43)

// the lobby's rows (rows.rs) call this host with no control
[[maybe_unused]] static const bool sRowHost = (ee_won_lobby_rows_host_register(LobbyCtrlHost), true);

// (the shells LobbyRustCtrl and LobbyRustDialogCtrl went in R6 WON round 52: a control's InitComponent and event are
// its layer's, lobbyctl.rs dlg_ctl_layer)
}

// (CrossPromotionButton.cpp: ImageTextButton and CrossPromotionButton are imgtext.rs's, R6 WON round 52)

// ---- the lobby's small dialogs and options popups (LobbyDialogHost.cpp's until R6 WON lobby/net round 44)
// (the adapter list's row, NetworkAdapterListItem, is Rust-made: compmade.rs ee_won_adapter_row_new, R6 WON round 52)

namespace WONAPI {

static intptr_t LobbyDialogHost(void* inDialog, EeWonLobbyDlgOp inOp, intptr_t a, intptr_t b, intptr_t c);

// a lobby dialog of the kind: a Rust-made Dialog with its Rust object over this host (R6 WON round 52)
Component* LobbyNewDialog(EeWonLobbyDlgKind inKind) { return static_cast<Component*>(ee_won_lobbydlg_make(inKind, LobbyDialogHost)); }

// an object with one reference the Rust gives back (NULL stays NULL)
static intptr_t HeldOrNull(RefCount* inObject)
{
    if (inObject != NULL)
        inObject->AddRef();
    return (intptr_t)inObject;
}

static intptr_t LobbyDialogHost(void* inDialog, EeWonLobbyDlgOp inOp, intptr_t a, intptr_t b, intptr_t c)
{
    typedef EeWonLobbyDlgOp Op;
    Container* aDialog = static_cast<Container*>(static_cast<Component*>(inDialog));
    // the dialog itself (the Rust passes the pointer it was made with) or a held control
    Component* aComp = a == (intptr_t)inDialog ? static_cast<Component*>(aDialog) : reinterpret_cast<Component*>(a);
    Component* aLabel = reinterpret_cast<Component*>(a);
    switch (inOp) {
    // a held control (the end of the original's SmartPtr)
    // the lobby's strings come as resource rows (lobbydlg.rs string_row), the EE game's two as strings
    // round 2: the status and OK/Cancel boxes' sizing (the Component base's reads and calls: lobbydlg.rs comp_op; the
    // label's font and title text: widgets.rs dlg_op)
    case Op::RootWidth: return GetLobbyRoot()->Width();
    case Op::RootHeight: return GetLobbyRoot()->Height();
    // round 3: TOUDialog, BadUserDialog, ChooseNetworkAdapterDialog
    // as text (WON's HTML rendering is not ported)
    case Op::BrowserShowTou: WONBrowserShowFiles(reinterpret_cast<Component*>(a), LobbyGetSysTOUPath(), LobbyGetGameTOUPath(), false); return 0;
    case Op::HttpDocType: return ee_won_hostop_num(WonHostOf(reinterpret_cast<void*>(LobbyEvtGet(reinterpret_cast<ComponentEvent*>(a), LobbyEvtField::Op))), EE_WON_HTTPDOC_TYPE, 0);
    case Op::IdsClear: reinterpret_cast<std::list<unsigned long>*>(a)->clear(); return 0;
    case Op::IdsPush: reinterpret_cast<std::list<unsigned long>*>(a)->push_back((unsigned long)b); return 0;
    // round 3: CreditsDialog
    case Op::CreditsPlace: aDialog->Fn2F6140(reinterpret_cast<Component*>(a), 0x5003, reinterpret_cast<Component*>(b), reinterpret_cast<Component*>(b)->mParent->Left(), reinterpret_cast<Component*>(b)->mParent->Top(), 0, 0, 0); return 0;
    case Op::DefaultFontStringWidth: return aDialog->GetDefaultFont()->GetStringWidth(*reinterpret_cast<const GUIString*>(a), 0, reinterpret_cast<const GUIString*>(a)->length());
    // EELobbyConnectDialog
    case Op::DoDialog: return LobbyDoDialog(aDialog);
    case Op::EndDialog: reinterpret_cast<Window*>(a)->EndDialog((int)b, aDialog); return 0;
    // EELobbyFileDialog
    case Op::FileAskDelete: return LobbyMessageBoxYesNo(EE_LOBBY_STRING(gEELobbyFileDialog_DeleteTitle), EE_LOBBY_STRING(gEELobbyFileDialog_DeleteDetails), true);
    }
    return 0;
}

// ---- the options popups (R6 WONLobby round 3): their makers, rows and close are lobbypopup.rs's and ctlgame.rs's
// (LobbyPopupHost's until R6 WON round 54)

// (LobbyOpenRustPopup is an inline forwarder in WONLobbyCore.h since R6 WON round 56)

// ---- the EE lobby glue (EELobbyGlueHost.cpp's until R6 WON round 54; ee_game won_glue.rs answers the rest first):
// the lobby's root window manager, the resource table's factories, the
// game's statics, the server and the lobby action; the EE lobby game's host (the game and its slots are eegame.rs's)
// the game's actions the lobby posts to the user interface: one function to call (vtable 0x84c6c4; the queue's Rust
// calls it, actions_ffi.rs LobbyAction)
class EEALobbyAction : public EEAction {
public:
    EEALobbyAction(void (*inFunc)()) : mFunc(inFunc) { this->mClass = kEEActionLobbyCall; }
    void (*mFunc)();                        // +0x0c
};
static_assert(offsetof(EEALobbyAction, mFunc) == sizeof(EEAction), "screens actions_ffi.rs LobbyAction");
// a saved game's options (won_glue.rs reads them in its header)
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Winvalid-offsetof"
static_assert(offsetof(EEPSaveGameHeader, mGameOptions) == (sizeof(EeGameSaveHeaderFields) + 7) / 8 * 8, "won_glue.rs SAVE_HEADER_OPTIONS_AT");
#pragma clang diagnostic pop

static EEGameOptionsPlayer sEELobbyPlayer; // the game player being made (EELobbyFillPlayers' local)
static EEGameOptionsPlayer sEELobbyHostMe; // the host's player
static UWideString sEELocalAddress; // the local address handed out
static ResourceConfigTablePtr sEELobbyResources;
static intptr_t FindHeldDialog(ComponentConfig* inConfig, EeWonLobbyDlgKind inKind, const char* inName, int inLine)
{
    SmartPtr<Component> aPtr;
    SafeGetDialog(inConfig, aPtr, inKind, inName, "EELobbyInit.cpp", inLine);
    if (aPtr.get() != NULL) aPtr->AddRef();
    return (intptr_t)aPtr.get();
}

static intptr_t GlueHost(EeWonEeGlueOp inOp, intptr_t a, intptr_t b, intptr_t, intptr_t, intptr_t, intptr_t)
{
    typedef EeWonEeGlueOp Op;
    switch (inOp) {
    case Op::SetProductName: ee_won_lobby_init_auth((const uint16_t*)L"EEAOC", 5, NULL); return 0;
    case Op::ScreenHold: return (intptr_t)LobbyGetContainer()->CreateRef();
    case Op::GlueLobbyShutdown: ee_won_lobby_shutdown(); return 0;
    case Op::HostMe: return (intptr_t)&sEELobbyHostMe;
    case Op::ServerNew: gCommunications = new EEServer(UWideString("TestGame"), gGamePreferences.mSettings.GetNetworkAdapter(), 0, 0, false, false); return 0;
    case Op::ProtocolLocalAddress: return (intptr_t)&reinterpret_cast<NEProtocol*>(a)->GetLocalAddress((unsigned long)b);
    case Op::GameAddressSet: sEELocalAddress = reinterpret_cast<LobbyGame*>(a)->MAddr(LobbyMF::GameAddress).GetHostString(true).c_str(); return 0;
    case Op::GameAddressRef: return (intptr_t)&sEELocalAddress;
    case Op::ResInit: sEELobbyResources = WONNewResourceTable(); return (intptr_t)sEELobbyResources->mTable; // (eeresource.rs game_init)
    // EELobbyAddResources: the LobbyGlobal section with the lobby music
    case Op::ResAddMusic: sEELobbyResources->AddConfig("LobbyGlobal", NULL)->AddSound("LobbyMusic", (Sound*)ee_won_eesound_music()); return 0;
    case Op::ResAddLoader: ee_won_lobby_add_loader(sEELobbyResources.mPtr, [](void* c) { ee_won_eeglue_call(EeWonEeGlueCall::GetComponents, (intptr_t)c, 0, 0); }); return 0;
    case Op::ResDone: sEELobbyResources = NULL; return 0;
    case Op::FindConnectDialog: return FindHeldDialog(reinterpret_cast<ComponentConfig*>(a), EeWonLobbyDlgKind::Connect, "EELobbyConnectDialog", 329);
    case Op::FindFileDialog: return FindHeldDialog(reinterpret_cast<ComponentConfig*>(a), EeWonLobbyDlgKind::File, "EELobbyFileDialog", 328);
    case Op::ActionNew: return (intptr_t) new EEALobbyAction(reinterpret_cast<void (*)()>(a));
    case Op::ActionDereference: reinterpret_cast<EEALobbyAction*>(a)->Dereference(); return 0;
    case Op::PlayerRecord: return (intptr_t)static_cast<EeAppOptionsPlayerFields*>(&sEELobbyPlayer); // (won_glue.rs reads and writes it)
    }
    return 0;
}
// the host from the start (EELobbyOpen's statements run before the glue's init)
[[maybe_unused]] static const bool sGlueHostSet = (ee_app_won_glue_set_game_host(GlueHost), true);
// a slot (100063) or option (100062) changed, its number the event's Value (lobbyevt.rs's events)
static LobbyEvent* EELobbySyncEvent(int inType, LobbyEvtKind inKind, int inValue)
{
    const intptr_t aArgs[] = {inValue};
    return LobbyEvtNew(inType, inKind, aArgs);
}
// a message's text as a new GUIStringData with one reference (ReadWString's; a short buffer throws)
static GUIStringData* ReadText(ReadBuffer* inBuffer)
{
    std::wstring aText;
    inBuffer->ReadWString(aText, 2);
    GUIStringData* aData = NewGUIStringData(aText);
    aData->AddRef();
    return aData;
}
static intptr_t EELobbyGameHost(void*, EeWonEeGameOp inOp, intptr_t a, intptr_t b, intptr_t, intptr_t)
{
    typedef EeWonEeGameOp Op;
    switch (inOp) {
    case Op::ReadByte: return WON_GUARDED(reinterpret_cast<ReadBuffer*>(a)->ReadByte());
    case Op::ReadShort: return WON_GUARDED(reinterpret_cast<ReadBuffer*>(a)->ReadShort());
    case Op::ReadBool: return WON_GUARDED(reinterpret_cast<ReadBuffer*>(a)->ReadBool() ? 1 : 0);
    case Op::ReadLong: return WON_GUARDED(reinterpret_cast<ReadBuffer*>(a)->ReadLong());
    case Op::ReadWString: return WON_GUARDED(ReadText(reinterpret_cast<ReadBuffer*>(a)));
    case Op::SyncPlayer: LobbyBroadcastEvent(EELobbySyncEvent(LobbyEvent_EELobbySyncPlayer, LobbyEvtKind::EELobbySyncPlayer, (int)a), true); return 0;
    case Op::SyncOption: LobbyBroadcastEvent(EELobbySyncEvent(LobbyEvent_EELobbySyncOption, LobbyEvtKind::EELobbySyncOption, (int)a), true); return 0;
    case Op::TeamChanged: LobbyBroadcastEvent(PlayerTeamChangedEvent(reinterpret_cast<LobbyClient*>(a), b != 0), true); return 0;
    case Op::LobbyEvent: LobbyBroadcastLobbyEvent((int)a, true); return 0;
    }
    return 0;
}
// registers EELobbyGameHost for Rust-made LobbyGames (modelobj.rs)
[[maybe_unused]] static const bool sEeGameHost = (ee_won_model_set_ee_game_host(EELobbyGameHost), true);
}
