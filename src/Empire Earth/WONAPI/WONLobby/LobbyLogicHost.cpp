// The lobby logics' C++ (NEW, no original address: units.EXTRA_UNITS): LobbyLogic and RustLogic, the shell of the
// logic modules that are Rust objects (logicshell.rs routes its calls), and each kind's maker and host: the one table
// of ops each Rust object calls out with, each op a run of the original's C++ statements on a C++ object with no
// decision between them (InitLogic's in WONLobbyPrv.cpp). StagingLogic.cpp, since R6 WON lobby and network round 40
// AccountLogic.cpp, DialogLogic.cpp, LobbyLogic.cpp, PingLogic.cpp and RoutingLogic.cpp, and since WON lobby/net 43
// LanLogicHost.cpp (LanLogic's shell, LobbyLanSocket and the Lan ops) are merged into this unit.
// UNIT-FLAGS: -O2 -MD -GR -GX -DEE_DINKUM_SXL233
#include <windows.h>
#include "lle/LowLevelEngine.h"
#include "ee/wonapi/WONLobbyPlatform.h" // CreateNativeWindow
#include "ee/wonapi/EELobbyGameCode.h"
#include "ee/wonapi/WONLobbyStaging.h"
#include "ee/wonapi/WONLobbyLan.h"
#include "ee/wonapi/WONLobbyCore.h"
#include "ee/wonapi/WONLobbyPersistence.h"
#include "ee/wonapi/WONLobbyParser.h"
#include "ee/wonapi/WONLobbyChatCommands.h"
#include "rust/won_net/routeop_types.h"
#include "rust/won_net/reqdir.h"
#include "rust/won_net/reqops.h"
#include "rust/won_net/adminop.h"
#include "rust/won_lobby/lobbytext.h"
#include "rust/won_lobby/staging.h"
#include "rust/won_lobby/lobbyprv.h"
#include "ee/wonapi/WONLobbyModel.h"
#include "ee/EEWonNet.h"
#include "ee/wonapi/WONBuffer.h"
#include "ee/wonapi/WONLobbyDialogs.h"
#include "ee/wonapi/WONLobbyEventTypes.h"
#include "ee/wonapi/WONLobbyEvents.h"
#include "ee/wonapi/WONLobbyGUI.h"
#include "ee/wonapi/WONLobbyResource.h"
#include "rust/won_lobby/lanlogic.h"
#include "rust/won_lobby/lanobj.h"
#include "rust/won_lobby/lobbyhost.h"
#include "rust/won_net/ipobj.h"
#include "rust/won_net/peerobj.h"
#include "rust/won_net/qsock.h"
#include "rust/won_net/status_codes.h"

// ---- LobbyLogic.cpp: RustLogic, the shell (and the base: runs network ops, tracked so they can be killed)

namespace WONAPI {
void RustLogic::Kill()
{
    this->mKilled = true;
    this->mTracker.KillAll();
    this->KillHook();
}

// The shell's completions, tracker and slots for the Rust that runs the kinds' ops (logicshell.rs EeWonLogicShellCpp)
static void* ShellCompletionNew(void* inLogic, EeWonLogicShellDone inDone, int32_t inCode, bool inTracked)
{
    ShellCompletion* aCompletion = new ShellCompletion(static_cast<RustLogic*>(inLogic), inDone, inCode);
    aCompletion->mCheckTracker = inTracked;
    return static_cast<RefCount*>(aCompletion);
}
static EeWonOpTracker* ShellTracker(void* inLogic) { return static_cast<RustLogic*>(inLogic)->mTracker.GetTrackerObject(); }
static void* ShellSlot(void* inLogic, int32_t inSlot) { return static_cast<RustLogic*>(inLogic)->mSlot[inSlot].get(); }
static void* ShellDialog(void* inLogic, int32_t inSlot, void** outCpp)
{ LobbyRustDialog* d = static_cast<RustLogic*>(inLogic)->mDialog[inSlot].get(); *outCpp = static_cast<Component*>(d); return d != NULL ? d->mLobbyDlg : NULL; }
static void ShellSetSlot(void* inLogic, int32_t inSlot, void* inObj) { static_cast<RustLogic*>(inLogic)->mSlot[inSlot] = static_cast<RefCount*>(inObj); }
static const EeWonLogicShellCpp kShellCpp = {ShellCompletionNew, ShellTracker, ShellSlot, ShellDialog, ShellSetSlot};
[[maybe_unused]] static const bool sShellBound = (ee_won_logicshell_bind(&kShellCpp), true);

// ---- RustLogic: the shell of the six logics that are Rust objects (logicshell.rs routes its calls)

// a dialog of the kind's InitComponent into its slot (SafeGetDialog throws for a missing one: kept for the entry)
static intptr_t ShellFindDialog(void* inLogic, void* inConfig, int32_t inSlot, EeWonLobbyDlgKind inKind, const char* inName,
                                const char* inFile, int32_t inLine)
{
    return WON_GUARDED_V(SafeGetDialog(static_cast<ComponentConfig*>(inConfig), static_cast<RustLogic*>(inLogic)->mDialog[inSlot], inKind, inName, inFile, inLine));
}
RustLogic::RustLogic(EeWonLogicShellKind inKind, Maker inMake) : mKilled(false), mKind(inKind), mRust(inMake(this)) {}
// Frees the Rust object first (it gives back what it holds), then the slots
RustLogic::~RustLogic() { ee_won_logicshell_free(this->mKind, this->mRust); }
void RustLogic::HandleComponentEvent(ComponentEvent* inEvent) { this->V(EeWonLogicShellV::HandleComponentEvent, (intptr_t)inEvent, inEvent->mEv.kind); }
// LanLogic's Resume leaves the current game when the lobby resumes (logicshell.rs, over the staging logic)
void RustLogic::Resume() { this->V(EeWonLogicShellV::Resume); }
intptr_t RustLogic::V(EeWonLogicShellV inVirtual, intptr_t a, intptr_t b, intptr_t c, intptr_t d)
{
    return ee_won_logicshell_virtual(this->mKind, this->mRust, inVirtual, a, b, c, d, this, ShellFindDialog);
}
}

// ---- RoutingLogic.cpp: internet play over WON routing servers (routelogic.rs: every decision); the host's ops,
// each the original's calls on a C++ object. Internet only


namespace WONAPI {
static GUIString* T(intptr_t a) { return reinterpret_cast<GUIString*>(a); }
static const GUIString& TX(intptr_t a) { return a != 0 ? *T(a) : gEmptyGUIString; }
static LobbyServer* S(intptr_t a) { return reinterpret_cast<LobbyServer*>(a); }
static LobbyGroup* G(intptr_t a) { return reinterpret_cast<LobbyGroup*>(a); }
static LobbyClient* C(intptr_t a) { return reinterpret_cast<LobbyClient*>(a); }
static LobbyFriend* F(intptr_t a) { return reinterpret_cast<LobbyFriend*>(a); }
static LobbyGame* GM(intptr_t a) { return reinterpret_cast<LobbyGame*>(a); }
static RoutingOp* RO(intptr_t a) { return reinterpret_cast<RoutingOp*>(a); }
template <class X> static intptr_t Held(const SmartPtr<X>& inPtr)
{
    if (inPtr.get() != NULL) inPtr->AddRef();
    return (intptr_t)inPtr.get();
}
static void Broadcast(LobbyEvent* inEvent) { LobbyBroadcastEvent(inEvent, true); }
// a new op with one reference the Rust gives back
static intptr_t HeldOp(AsyncOp* inOp)
{
    inOp->AddRef();
    return (intptr_t)inOp;
}
static ComponentEvent* E(intptr_t a) { return reinterpret_cast<ComponentEvent*>(a); }
static const char* const kDirTypes[] = {"_C", "_L"}; // the room directory's entity types

static intptr_t RoutingHost(void* inObj, EeWonRouteLogicOp inOp, intptr_t a, intptr_t b, intptr_t c, intptr_t d,
                            intptr_t e)
{
    typedef EeWonRouteLogicOp O;
    RustLogic* L = static_cast<RustLogic*>(inObj);
    switch (inOp) {
    // ---- the lobby
    case O::Killed: return L->mKilled;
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
    case O::HandleStaging: LobbyHandleStagingMessage(RO(a)->GetData().get(), C(b)); return 0;
    case O::SetBlocked: LobbySetClientBlocked(C(a), b != 0, 4); return 0;
    case O::SetIgnored: LobbySetClientIgnored(C(a), b != 0, 4); return 0;
    case O::SetLastRoom: LobbySetLastRoom(S(a)->GetName(), G(b)->GetName()); return 0;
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
    case O::ServerNum: return S(a)->GetName() == LobbyGetLastServerName(); // 4 (modelobj.rs answers the others)
    case O::GroupNum: return b == 7 ? G(a)->GetName().length() : G(a)->GetName() == LobbyGetLastRoomName();
    case O::AddFriendOfClient: return (intptr_t)LobbyAddFriend(C(a)->GetName(), C(a)->GetWONUserId());
    case O::AddFriendNamed: return (intptr_t)LobbyAddFriend(*T(a), (unsigned long)b);
    case O::GameCreate: return Held(SmartPtr<LobbyGame>(LobbyGame::CreateGame(LobbyGameType_Internet)));
    // ---- the routing ops and connection (the ops' and connections' one-call cases are Rust's: netops.rs route_op)
    case O::RSetText: RO(a)->SetText((int)b, TX(c)); return 0;
    case O::ConnNew: { RoutingConnection* aConnection = new RoutingConnection; aConnection->AddRef(); return (intptr_t)aConnection; }
    // (ConnAdvertise, the summary's CreateDataObject, is logicshell.rs's: R6 WON lobby and network round 42)
    // ---- the parser, the events, the dialogs
    case O::EventFindServer: return (intptr_t)L->Slot<LobbyServerList>(kRoutingServerList)->FindServer(LobbyEvtAddr(E(a), LobbyEvtField::Address));
    case O::EventAddressIs: return S(b)->GetAddress() == LobbyEvtAddr(reinterpret_cast<ComponentEvent*>(a), LobbyEvtField::Address);
    case O::GameNameIsEvent: return GM(a)->GetName() == LobbyEvtText(reinterpret_cast<ComponentEvent*>(b), LobbyEvtField::RoomName);
    case O::DialogNum: return a == 3 && L->mDialog[kRoutingRoom]->GetParent() != NULL; // 1, 2: logicshell.rs's
    case O::RoomDialogEnd: GetLobbyWindow()->EndDialog(-1, NULL, L->mDialog[kRoutingRoom].get()); return 0;
    case O::BadUserIds: {
        std::list<unsigned long> ids;
        L->mDialog[kRoutingBadUser]->LCall(EeWonLobbyDlgCall::GetIds, (intptr_t)&ids);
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
        Broadcast(AnnounceClientLocationEvent(C(a), b != 0 ? G(b)->GetName() : gEmptyGUIString,
                                                  c != 0 ? G(c)->GetName() : gEmptyGUIString, (int)d));
        return 0;
    case O::EvGameChanged: Broadcast(GameChangedEvent(GM(a), (int)b)); return 0;
    case O::EvInvitationRecv:
        Broadcast(GroupInvitationEvent(4, GM(a)->GetName(), GM(a)->GetGroupId(), C(b), c != 0,
                                           GUIString(RO(d)->Text(EE_WON_RTT_COMMENT)), false));
        return 0;
    case O::EvInvitationSent:
        Broadcast(GroupInvitationEvent(4, G(a)->GetName(), G(a)->GetId(), C(b), c != 0, TX(d), true));
        return 0;
    case O::EvJoinAttempt:
        Broadcast(GroupJoinAttemptEvent(6, C(a), GUIString(RO(b)->Text(EE_WON_RTT_COMMENT))));
        return 0;
    case O::EvRecvChat:
        Broadcast(RecvChatEvent((unsigned int)a, (unsigned short)b, C(c), GUIString(RO(d)->Text(EE_WON_RTT_TEXT)), C(e)));
        return 0;
    case O::EvAlertTimed: Broadcast(AlertEvent(4, (int)a, (unsigned long)RO(b)->Num(EE_WON_RTF_TIME), GUIString(RO(b)->Text(EE_WON_RTT_TEXT)))); return 0;
    case O::EvAlertPlain: Broadcast(AlertEvent(4, (int)a, 0, GUIString(RO(b)->Text(EE_WON_RTT_TEXT)))); return 0;
    case O::EvModeratedGroup: Broadcast(ClientModeratedEvent(C(a), (int)b, G(c)->GetName(), (int)d, (unsigned long)RO(e)->Num(EE_WON_RTF_TIME), true, GUIString(RO(e)->Text(EE_WON_RTT_COMMENT)))); return 0;
    case O::EvModeratedServer: Broadcast(ClientModeratedEvent(C(a), (int)b, S(c)->GetName(), (int)d, (unsigned long)RO(e)->Num(EE_WON_RTF_TIME), true, GUIString(RO(e)->Text(EE_WON_RTT_COMMENT)))); return 0;
    case O::EvLeftRoom: Broadcast(LeftRoomEvent((int)a, b != 0, c != 0)); return 0;
    case O::EvSyncGameList: Broadcast(SyncGameListEvent(L->Slot<LobbyGameList>(kRoutingGameList))); return 0;
    case O::EvJoinedRoom:
        Broadcast(JoinedRoomEvent(S(a)->GetName(), G(b)->GetName(), (unsigned int)c, S(a)->GetMyClientId(),
                                      G(b)->GetClients().get()));
        return 0;
    case O::EvServerChanged: Broadcast(ServerChangedEvent(S(a), (int)b)); return 0;
    case O::EvSetChatInput: Broadcast(SetChatInputEvent(2, C(a)->GetName(), (int)b, false)); return 0;
    case O::EvNotCaptain:
        LobbySendEventTo(ChatCommandErrorEvent(LOBBY_STRING(RoutingLogic_NotCaptain_String)), reinterpret_cast<Component*>(a));
        return 0;
    // ---- the friends' searches, the server and room lists
    case O::StatusOpNew: return HeldOp(new UDPManagerSendRecvOp(ee_won_userstatus_body(), L->Slot<LobbyServerList>(kRoutingServerList)->AddressAt((size_t)a), reinterpret_cast<UDPManager*>(b)));
    case O::DirOpNew: return HeldOp(RustServerOp::NewGetDir(reinterpret_cast<ServerContext*>(a), std::wstring(reinterpret_cast<const wchar_t*>(b), (size_t)c), 0x04000622, kDirTypes, 2));
    // (the listing is logicshell.rs's Rust list: R6 WON lobby and network round 42)
    case O::DirUpdate: L->Slot<LobbyServerList>(kRoutingServerList)->UpdateFromDirectory(reinterpret_cast<EeWonDirList*>(a)); return 0;
    }
    return 0;
}

// The Internet lobby logic's Rust object over the shell (not idle, not yet a moderator, no server), with an empty
// server list and game list (the shell's virtuals, completions and its six dialogs' lookup: logicshell.rs)
void* RoutingLogicMake(RustLogic* inSelf)
{
    return (inSelf->mSlot[kRoutingServerList] = new LobbyServerList, inSelf->mSlot[kRoutingGameList] = new LobbyGameList(2),
            ee_won_routelogic_new_model(inSelf, RoutingHost, inSelf->Slot<LobbyServerList>(kRoutingServerList),
                                        inSelf->Slot<LobbyGameList>(kRoutingGameList)));
}
}

// ---- AccountLogic.cpp: login, accounts, lost password/user name, credits, terms of use (logics.rs); its host

namespace WONAPI {
// the user's terms-of-use times set to the lobby's
static void UserSetTOUNow(LobbyUserInfo* inUser)
{
    long aSys, aGame;
    ee_won_lobbyprv_tou_times(&aSys, &aGame);
    LobbyUserSetTOU(inUser, aSys, aGame);
}

static RustServerOp* R(intptr_t a) { return static_cast<RustServerOp*>(reinterpret_cast<AsyncOp*>(a)); }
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
    case O::GetCertNew: return HeldOp(RustServerOp::NewGetCert(A(a)));
    case O::GetAccountNew: return HeldOp(RustServerOp::NewGetAccount(SC(a), A(b)));
    case O::PasswordEmailNew: return HeldOp(RustServerOp::NewRequest(ee_won_reqop_password_email(reinterpret_cast<const uint8_t*>(a), (size_t)b), SC(c)));
    case O::InfoEmailNew: return HeldOp(RustServerOp::NewRequest(ee_won_reqop_info_email(reinterpret_cast<const uint8_t*>(a), (size_t)b), SC(c)));
    case O::UpdateAccountNew: return HeldOp(RustServerOp::NewUpdateAccount(SC(a), A(b), LobbyEvtText(E(c), EF::NewPassword), LobbyEvtText(E(c), EF::Email)));
    case O::CreateAccountNew: return HeldOp(RustServerOp::NewCreateAccount(SC(a), LobbyEvtStr<std::wstring>(E(b), EF::UserName), LobbyEvtStr<std::wstring>(E(b), EF::Password), LobbyEvtStr<std::string>(E(b), EF::Email), LobbyEvtGet(E(b), EF::Newsletter) != 0, (unsigned char)LobbyEvtGet(E(b), EF::Month), (unsigned char)LobbyEvtGet(E(b), EF::Day), (unsigned short)LobbyEvtGet(E(b), EF::Year)));
    case O::BroadcastAccount:
        LobbyBroadcastEvent(QueryAccountResultEvent(R(a)->GetBytes(EE_WON_REQOP_ACCOUNT_EMAIL), R(a)->GetNum(EE_WON_REQOP_ACCOUNT_NEWSLETTER, 1) != 0), true);
        return 0;
    case O::UserSetTOUNow: UserSetTOUNow(reinterpret_cast<LobbyUserInfo*>(a)); return 0;
    case O::SaveGlobalPrefsNow: LobbySaveGlobalPrefs(true); return 0;
    case O::SetCurrentUser: LobbySetCurrentUser(reinterpret_cast<LobbyUserInfo*>(a)); return 0;
    case O::BroadcastLoginFields: LobbyBroadcastEvent(SetLoginFieldsEvent(GUIString(LobbyEvtStr<std::wstring>(E(a), EF::UserName)), GUIString(LobbyEvtStr<std::wstring>(E(a), EF::Password)), false), true); return 0;
    case O::RootWindow: return (intptr_t)LobbyGetRootWindow();
    case O::KeyMod: return reinterpret_cast<Window*>(a)->GetKeyMod();
    case O::UserTOUNewer: return LobbyIsTOUNewer(LobbyUserTOU(reinterpret_cast<LobbyUserInfo*>(a), 0), LobbyUserTOU(reinterpret_cast<LobbyUserInfo*>(a), 1));
    case O::AuthSetUserNameOf: A(a)->SetUserName(LobbyEvtStr<std::wstring>(E(b), EF::UserName)); return 0;
    case O::AuthSetPasswordOf: A(a)->SetPassword(LobbyEvtStr<std::wstring>(E(b), EF::Password)); return 0;
    case O::CDKeyValid: return LobbyIsCDKeyValid();
    default: return 0;
    }
}

// The account logic's Rust object over the shell (its virtuals, its two dialogs' lookup: logicshell.rs)
void* AccountLogicMake(RustLogic* inSelf) { return ee_won_logic_new(EeWonLogicKind::Account, inSelf, AccountHost); }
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
    case O::EventGame: return LobbyEvtGet(reinterpret_cast<ComponentEvent*>(a), LobbyEvtField::Game);
    case O::EventFlag: return LobbyEvtGet(reinterpret_cast<ComponentEvent*>(a), LobbyEvtField::Flag);
    case O::GameIsHost: return GM(a)->GetIsHost();
    case O::GameType: return (intptr_t)GM(a)->GetGameType();
    case O::GameInProgress: return GM(a)->IsInProgress();
    case O::GameIsPinging: return GM(a)->IsPinging();
    case O::GameQueryingDetails: return GM(a)->IsQueryingDetails();
    case O::GameSetPing: GM(a)->SetPing((unsigned short)b); return 0;
    case O::GameSetPingReplied: GM(a)->SetPingReplied(true); return 0;
    case O::ConnectionSpeed: return LobbyGetConnectionSpeed();
    case O::ReplyNew: return (intptr_t)new WriteBuffer(3, true);
    case O::BufAppend: reinterpret_cast<WriteBuffer*>(a)->AppendBytes(reinterpret_cast<const void*>(b), (unsigned long)c); return 0;
    case O::WriteSummary: GM(a)->WriteSummary(*reinterpret_cast<WriteBuffer*>(b)); return 0;
    case O::WriteDetails: GM(a)->WriteDetails(*reinterpret_cast<WriteBuffer*>(b)); return 0;
    case O::ReplySend:
        reinterpret_cast<UDPManager*>(a)->Send(reinterpret_cast<WriteBuffer*>(b)->ToByteBuffer(true).get(),
                                               reinterpret_cast<UDPManagerRecvOp*>(c)->GetFromAddr());
        return 0;
    case O::BufFree: delete reinterpret_cast<WriteBuffer*>(a); return 0;
    // (the ping op's request bytes and time are its Rust body's: logics.rs EeWonPingOp, R6 WON round 40)
    case O::ReadSummary: return WithReader(b, [a](ReadBuffer& r) -> intptr_t { return GM(a)->ReadSummary(r) ? 1 : 0; });
    case O::ReadDetails: return WithReader(b, [a](ReadBuffer& r) -> intptr_t { GM(a)->ReadDetails(r); return 0; });
    case O::BroadcastGameChanged: LobbyBroadcastEvent(GameChangedEvent(GM(a), 2), true); return 0;
    case O::NewPingOp: return HeldOp(new UDPManagerSendRecvOp(ee_won_pingop_body(a, PingLogicHost, (unsigned short)b, (unsigned char)c), GM(a)->GetAddress(), reinterpret_cast<UDPManager*>(d)));
    default: return 0;
    }
}

// The ping logic's Rust object over the shell
void* PingLogicMake(RustLogic* inSelf) { return ee_won_logic_new(EeWonLogicKind::Ping, inSelf, PingLogicHost); }
}

// ---- DialogLogic.cpp: the lobby's modal dialogs (dlglogic.rs: the stack, the status op, every method); its host

namespace WONAPI {

static intptr_t DialogLogicHost(void* inLogic, EeWonDlgLogicOp inOp, intptr_t a, intptr_t b, intptr_t c, intptr_t d);

// The dialog logic's Rust object over the shell (its virtuals and its status completion: logicshell.rs)
void* DialogLogicMake(RustLogic* inSelf) { return ee_won_dlglogic_new(inSelf, DialogLogicHost); }

// ---- the host

static Component* FindDialog(ComponentConfig* inConfig, bool inStatus)
{
    SmartPtr<LobbyRustDialog> aPtr;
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
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Winvalid-offsetof"
static const bool sDlgAtRegistered = (ee_won_lobbytext_dialog_at(offsetof(LobbyRustDialog, mLobbyDlg), offsetof(RustLogic, mDialog), offsetof(ComboBox, mEdit)), true);
#pragma clang diagnostic pop

static intptr_t DialogLogicHost(void* inLogic, EeWonDlgLogicOp inOp, intptr_t a, intptr_t b, intptr_t c, intptr_t d)
{
    typedef EeWonDlgLogicOp Op;
    Component* aComp = reinterpret_cast<Component*>(a);
    Window* aWindow = reinterpret_cast<Window*>(a);
    switch (inOp) {
    case Op::FindOkCancel: return (intptr_t)FindDialog(reinterpret_cast<ComponentConfig*>(a), false);
    case Op::FindStatus: return (intptr_t)FindDialog(reinterpret_cast<ComponentConfig*>(a), true);
    case Op::ReleaseComponent: aComp->Release(); return 0;
    case Op::AddRefComponent: aComp->AddRef(); return 0;
    case Op::ReleaseWindow: aWindow->Release(); return 0;
    case Op::AddRefWindow: aWindow->AddRef(); return 0;
    case Op::EndDialog: GetLobbyWindow()->EndDialog(-1, NULL, aComp); return 0;
    case Op::LobbyRoot: return (intptr_t)static_cast<Component*>(GetLobbyRoot());
    case Op::RootWindow: return (intptr_t)LobbyGetRootWindow();
    case Op::Parent: return (intptr_t)static_cast<Component*>(aComp->mParent);
    case Op::RemoveChild:
        static_cast<Container*>(aComp)->RemoveChild(reinterpret_cast<Component*>(b));
        return 0;
    case Op::WindowClose: aWindow->Close(); return 0;
    case Op::Width: return aComp->Width();
    case Op::Height: return aComp->Height();
    case Op::SetClientSize: aWindow->SetClientSize((int)b, (int)c); return 0;
    case Op::WindowRoot: return (intptr_t)static_cast<Component*>(aWindow->mRoot.get());
    case Op::WindowCenter: aWindow->Center(true); return 0;
    case Op::CenterLayout:
        CenterLayout::Center(static_cast<Container*>(aComp), reinterpret_cast<Component*>(b), true, true);
        return 0;
    case Op::AddChild: static_cast<Container*>(aComp)->AddChild(reinterpret_cast<Component*>(b)); return 0;
    case Op::WindowShow: aWindow->Show(true); return 0;
    case Op::RunDialog: return aWindow->RunDialog(reinterpret_cast<Component*>(b));
    case Op::LobbySuspended: return LobbyIsSuspended() ? 1 : 0;
    case Op::StatusSetStartTick: static_cast<LobbyRustDialog*>(aComp)->LCall(EeWonLobbyDlgCall::SetStartTick, (intptr_t)WONTickCount()); return 0;
    case Op::SoundEffects: return LobbyGetLobbySoundEffects() ? 1 : 0;
    case Op::PlayErrorSound: LobbyPlaySound(LOBBY_SOUND(LobbyGlobal_Error_Sound).get()); return 0;
    case Op::RootWindowOf: return (intptr_t)aComp->GetRootWindow();
    // R6 WON lobby and network round 35: the statements of the cases logicsplit.rs composes (WmPopups, Bounds,
    case Op::WmDefault: return (intptr_t)WONAPI::WindowManager::GetDefaultWindowManager();
    case Op::WmPopupsOf: return reinterpret_cast<WindowManager*>(a)->GetPopupsInOwnWindow() ? 1 : 0;
    case Op::BoundsX: return aComp->GetBounds().x;
    case Op::BoundsY: return aComp->GetBounds().y;
    case Op::BoundsWidth: return aComp->GetBounds().width;
    case Op::BoundsHeight: return aComp->GetBounds().height;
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

namespace WONAPI {
void LobbyNetSendToCaptain(const ByteBuffer*);
void LobbyNetBroadcastToGame(const ByteBuffer*);
void LobbyNetSendToClient(LobbyClient*, const ByteBuffer*);
}
using namespace WONAPI;

extern "C" intptr_t ee_won_lobbycpp_call(void* inLogic, EeWonLobbyOp inOp, void* inA, void* inB, intptr_t inC,
                                         intptr_t inD);

// ---- StagingLogic: the RustLogic of kind Staging (its virtuals and its dialog's lookup: logicshell.rs)

namespace WONAPI {
void* StagingLogicMake(RustLogic* inSelf) { return ee_won_staging_new_model(inSelf, ee_won_lobbycpp_call); }

// The room message from the buffer's position (ee_won reads its type and fixed fields)
void StagingHandleMessage(RustLogic* inStaging, ReadBuffer& inBuffer, LobbyClient* inClient)
{
    inStaging->Call(EeWonStagingCall::HandleMessage, &inBuffer, inClient, (intptr_t)(reinterpret_cast<const uint8_t*>(inBuffer.data()) + inBuffer.pos()), (intptr_t)(inBuffer.length() - inBuffer.pos()));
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

// ---- LobbyLanSocket: its client and time are a Rust object (qsock.rs EeWonLanSocket); its calls back

static void LanClientAddRef(void* inClient) { static_cast<LobbyLanClient*>(inClient)->AddRef(); }
static void LanClientRelease(void* inClient) { static_cast<LobbyLanClient*>(inClient)->Release(); }
static void LanClientSetSocket(void* inClient, void* inSocket)
{
    static_cast<LobbyLanClient*>(inClient)->mSocket = static_cast<LobbyLanSocket*>(inSocket);
}
static const EeWonLanSocketHooks kLanSocketHooks = {LanClientAddRef, LanClientRelease, LanClientSetSocket};

// A stream socket with a 2-byte length field and no client
LobbyLanSocket::LobbyLanSocket() : BlockingSocket(0)
{
    this->mLan = ee_won_lansocket_new(static_cast<void*>(this), &kLanSocketHooks);
    this->SetLengthFieldSize(2);
}
LobbyLanSocket::~LobbyLanSocket() { ee_won_lansocket_free(this->mLan); }
void LobbyLanSocket::SetClient(LobbyLanClient* inClient) { ee_won_lansocket_set_client(this->mLan, inClient); }

// ---- LanLogic: the RustLogic of kind Lan (its virtuals, completions and its four dialogs' lookup: logicshell.rs)

namespace WONAPI {
// The LAN logic's Rust object with an empty client list and empty LAN and direct-connect game lists (its own)
void* LanLogicMake(RustLogic* inSelf)
{
    return ee_won_lan_new_model(inSelf, ee_won_lobbycpp_call, new LobbyClientList, new LobbyGameList(1), new LobbyGameList(3));
}
}

// ---- the LanLogic ops (lobbyhost.rs documents each)

// the third and fourth bytes of an address's six-byte form (the fourth times 256)
static intptr_t LanSubnet(const IPAddr& inAddr) { return (intptr_t)((uint32_t)(unsigned char)inAddr.GetSixByte()[2] | (uint32_t)(unsigned char)inAddr.GetSixByte()[3] << 8); }
static void LanStagingBytes(ReadBuffer inBuffer, LobbyClient* inClient) { LobbyHandleStagingReadBuffer(inBuffer, inClient); }
static bool LanGameReadSummary(ReadBuffer inBuffer, LobbyGame* inGame) { return inGame->ReadSummary(inBuffer); }

// a connect op to the address (the op copies it)
static SocketOp* LanNewConnectOp(LobbyLanSocket* inSocket, IPAddr inAddress) { return new SocketOp(EeWonCoreSocketOp::Connect, inSocket, NULL, inAddress.GetValue()); }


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
    LobbyLanSocket* sock = static_cast<LobbyLanSocket*>(inA);
    AsyncOp* op = static_cast<AsyncOp*>(inA);
    ByteBufferPtr aHold;
    switch (inOp) {
    // StagingLogic's members
    case EeWonLobbyOp::StGame: return (intptr_t)st->Slot<LobbyGame>(kStagingGame);
    case EeWonLobbyOp::StMyClient: return (intptr_t)st->Slot<LobbyClient>(kStagingMyClient);
    case EeWonLobbyOp::StSetMyClientFromNet: st->mSlot[kStagingMyClient] = LobbyGetNetMyClient(); return (intptr_t)st->Slot<LobbyClient>(kStagingMyClient);
    case EeWonLobbyOp::StSetGame: st->mSlot[kStagingGame] = g; return 0;
    case EeWonLobbyOp::StJoinOpNew: st->mSlot[kStagingJoinOp] = new AsyncOp; return 0;
    case EeWonLobbyOp::StSendJoinRequest: st->CallMessage(EeWonStagingCall::SendToCaptain, st->Slot<LobbyGame>(kStagingGame)->GetJoinRequest().get(), NULL); return 0;
    // StCreateDialogRun, StTakeDialogGame and GameNewCopy are lobbyops.rs's over these (R6 WON round 32)
    case EeWonLobbyOp::StDialogGameHeld: return Held(st->mDialog[kStagingCreateGame]->GetGame().get());
    case EeWonLobbyOp::GameSetMyAddress: g->SetAddress(LobbyGetMyAddress((int)inC)); return 0;
    case EeWonLobbyOp::GameCreateHeld: return Held(LobbyGame::CreateGame(static_cast<LobbyGameType>(g->GetGameType())));
    case EeWonLobbyOp::GameCopyFrom: g->CopyFrom(static_cast<LobbyGame*>(inB)); return 0;
    case EeWonLobbyOp::StClientModerated: LobbyBroadcastEvent(ClientModeratedEvent(cl, (int)inC, st->Slot<LobbyGame>(kStagingGame)->GetName(), (int)(inD >> 1), 0, (inD & 1) != 0, gEmptyGUIString), true); return 0;
    // a game
    case EeWonLobbyOp::GameHold: return Held(g);
    case EeWonLobbyOp::GameRelease: g->Release(); return 0;
    case EeWonLobbyOp::GameCanReady: return g->CanReady();
    case EeWonLobbyOp::GameCanStartAndTry: return g->CanStartGame() && g->TryStartGame();
    case EeWonLobbyOp::GamePreNetCreate: return g->PreNetCreateGame();
    case EeWonLobbyOp::GamePostNetCreate: return g->PostNetCreateGame();
    case EeWonLobbyOp::GamePreNetJoin: return g->PreNetJoinGame();
    case EeWonLobbyOp::GamePostNetJoin: return g->PostNetJoinGame();
    case EeWonLobbyOp::GameHandlePlayerJoined: g->HandlePlayerJoined(clB); return 0;
    // GameResetReadyFlags and GameJoinReplySend are lobbyops.rs's over these (R6 WON round 36)
    case EeWonLobbyOp::GameClientsIterNew: return (intptr_t) new LobbyClientSetIterator(g->GetClients().get());
    case EeWonLobbyOp::ClientsIterHasMore: return static_cast<LobbyClientSetIterator*>(inA)->HasMore();
    case EeWonLobbyOp::ClientsIterNext: return (intptr_t) static_cast<LobbyClientSetIterator*>(inA)->Next(static_cast<LobbyClient**>(inB));
    case EeWonLobbyOp::ClientsIterFree: delete static_cast<LobbyClientSetIterator*>(inA); return 0;
    case EeWonLobbyOp::PlayerSetReady: static_cast<LobbyPlayer*>(inA)->SetReady(inC != 0); return 0;
    case EeWonLobbyOp::GameJoinReplyHeld: return LobbyReadGuard([&] { return Held(const_cast<ByteBuffer*>(g->GetJoinReply(*buf, reinterpret_cast<LobbyClient*>(inD)).get())); });
    case EeWonLobbyOp::StSendToClientBuf: st->CallMessage(EeWonStagingCall::SendToClient, static_cast<const ByteBuffer*>(inA), clB); return 0;
    case EeWonLobbyOp::GameHandleJoinReply: return LobbyReadGuard([&] { return g->HandleJoinReply(*buf); });
    case EeWonLobbyOp::GameHandleGameMessage: return LobbyReadGuard([&] { g->HandleGameMessage((unsigned char)inC, *buf, reinterpret_cast<LobbyClient*>(inD)); return 0; });
    case EeWonLobbyOp::GameShowStatus:
        LobbyMessageBox(LOBBY_STRING(GameStagingLogic_JoinGameErrorTitle_String), g->GetStatusString((short)inC));
        return 0;
    case EeWonLobbyOp::GameDirectConnect: LobbyDispatchEvent(ChangeDirectConnectEvent(1, g)); return 0;
    case EeWonLobbyOp::GameShowOptions: {
        LobbyOpenRustPopup(EeWonLobbyPopupKind::Game, (intptr_t)g);
        return 0;
    }
    // a client
    // ClientReadPlayer and ClientBroadcastJoined are lobbyops.rs's over these (R6 WON round 36)
    case EeWonLobbyOp::PlayerCreateHeld: return Held(LobbyPlayer::CreatePlayer());
    case EeWonLobbyOp::PlayerReadFrom: return LobbyReadGuard([&] { return static_cast<LobbyPlayer*>(inA)->ReadFromBuffer(*buf); });
    case EeWonLobbyOp::ClientSetPlayer: cl->SetPlayer(static_cast<LobbyPlayer*>(inB)); return 0;
    case EeWonLobbyOp::WbufNew: return (intptr_t) new WriteBuffer(0, true);
    case EeWonLobbyOp::WbufAppend: static_cast<WriteBuffer*>(inA)->AppendBytes(reinterpret_cast<const void*>(inC), (unsigned long)inD); return 0;
    case EeWonLobbyOp::ClientWritePlayer: cl->GetPlayer()->WriteToBuffer(*static_cast<WriteBuffer*>(inB)); return 0;
    case EeWonLobbyOp::StBroadcastWbuf: st->CallMessage(EeWonStagingCall::BroadcastToGame, static_cast<WriteBuffer*>(inA)->ToByteBuffer(true).get(), NULL); return 0;
    case EeWonLobbyOp::WbufFree: delete static_cast<WriteBuffer*>(inA); return 0;
    case EeWonLobbyOp::ClientChanged: LobbyBroadcastEvent(PlayerChangedEvent(cl, (int)inC), true); return 0;
    case EeWonLobbyOp::ClientTeamChanged: LobbyBroadcastEvent(PlayerTeamChangedEvent(cl, (int)inC), true); return 0;
    // a message, a read buffer, events
    case EeWonLobbyOp::BufSkip: buf->SetPos((int)(buf->pos() + inC)); return 0;
    case EeWonLobbyOp::HandleBytes: StagingHandleBytes(st, ReadBuffer(reinterpret_cast<const void*>(inC), (unsigned long)inD), clB); return 0;
    case EeWonLobbyOp::NetSendToCaptain: LobbyNetSendToCaptain(LobbyHostMessage(inA, inC, inD, aHold)); return 0;
    case EeWonLobbyOp::NetBroadcastToGame: LobbyNetBroadcastToGame(LobbyHostMessage(inA, inC, inD, aHold)); return 0;
    case EeWonLobbyOp::NetSendToClient: LobbyNetSendToClient(clB, LobbyHostMessage(inA, inC, inD, aHold)); return 0;
    // the lobby
    case EeWonLobbyOp::BroadcastLobbyEvent: LobbyBroadcastLobbyEvent((int)inC, true); return 0;
    // RunWaitOp is lobbyops.rs's over these and LanTimerAlloc (R6 WON round 36)
    case EeWonLobbyOp::PlaySound: LobbyPlaySound(gLobbyResources[inC].mSound.get()); return 0; // a resource row
    case EeWonLobbyOp::GameScreenType: return LobbyGetGameScreenType();
    // the statements of the cases lobbyops.rs answers (R6 WONLobby round 29: the join op, the logout, leaving a game,
    // the game's progress and details, the join without a ping)
    case EeWonLobbyOp::StJoinOpIs: return st->mSlot[kStagingJoinOp].get() != NULL;
    case EeWonLobbyOp::StJoinOpGet: return (intptr_t)st->Slot<AsyncOp>(kStagingJoinOp);
    case EeWonLobbyOp::StJoinOpFinishSuccess: st->Slot<AsyncOp>(kStagingJoinOp)->Finish(WS_Success);
        return 0;
    case EeWonLobbyOp::StJoinOpClear: st->mSlot[kStagingJoinOp] = NULL;
        return 0;
    case EeWonLobbyOp::StJoinOpKillNow: st->Slot<AsyncOp>(kStagingJoinOp)->Kill(true);
        return 0;
    case EeWonLobbyOp::ShowLoginScreen: LobbyShowLoginScreen();
        return 0;
    case EeWonLobbyOp::SaveGlobalPrefs: LobbySaveGlobalPrefs(false);
        return 0;
    case EeWonLobbyOp::SaveUserPrefs: LobbySaveUserPrefs(false);
        return 0;
    case EeWonLobbyOp::GameClearPlayers: g->ClearPlayers();
        return 0;
    case EeWonLobbyOp::StClearMyClient: st->mSlot[kStagingMyClient] = NULL;
        return 0;
    case EeWonLobbyOp::GamePreNetLeave: g->PreNetLeaveGame();
        return 0;
    case EeWonLobbyOp::GamePostNetLeave: g->PostNetLeaveGame();
        return 0;
    case EeWonLobbyOp::GameSetInProgress: g->SetInProgress(inC != 0);
        return 0;
    case EeWonLobbyOp::GameSetShowDetails: g->SetShowDetails(inC != 0);
        return 0;
    case EeWonLobbyOp::Exit: LobbyExit((int)inC); return 0;
    case EeWonLobbyOp::Now: return (intptr_t)time(NULL);
    // LanLogic's ops (LanLogicHost.cpp's until WON lobby/net 43; lobbyhost.rs documents each)
    case EeWonLobbyOp::LanSocketClient: return (intptr_t)static_cast<LobbyClient*>(sock->GetClient());
    case EeWonLobbyOp::LanSocketSetClient:
        sock->SetClient(static_cast<LobbyLanClient*>(static_cast<LobbyClient*>(inB)));
        return 0;
    case EeWonLobbyOp::LanSocketLastTime: return sock->GetLastMessageTime();
    // LanSubnets is lobbyops.rs's over these (R6 WON round 36)
    case EeWonLobbyOp::LanPeerSubnet: return LanSubnet(sock->GetDestAddr());
    case EeWonLobbyOp::LanLocalSubnet: return LanSubnet(IPAddr::GetLocalAddr());
    case EeWonLobbyOp::LanGamePasswordIs: return LanWide(inC, inD) == std::wstring(g->GetPassword());
    // LanNewClient, LanPortDialogRun and LanNewTimer are lobbyops.rs's over these (R6 WON round 32)
    case EeWonLobbyOp::LanClientAlloc: return Held(new LobbyLanClient);
    case EeWonLobbyOp::LanClientSetName: lc->SetName(GUIString(LanWide(inC, inD))); return 0;
    case EeWonLobbyOp::LanTimerAlloc: return Held(new AsyncOp);
    case EeWonLobbyOp::LanTimerSetCompletion: op->SetCompletion(new ShellCompletion(l, inC == 0 ? EeWonLogicShellDone::LanNetworkTimer : EeWonLogicShellDone::LanDiscoveryTimer)); return 0;
    case EeWonLobbyOp::LanClientChanged:
        LobbyBroadcastEvent(ClientChangedEvent(cl, 8, (int)inC), true);
        return 0;
    case EeWonLobbyOp::LanSocketStamp: sock->SetLastMessageTime(time(NULL)); return 0;
    case EeWonLobbyOp::LanClientSocket: return (intptr_t)lc->mSocket;
    case EeWonLobbyOp::LanClientSocketSend: static_cast<LobbyLanClient*>(static_cast<LobbyClient*>(inB))->mSocket->QueueOp(new SocketOp(EeWonCoreSocketOp::SendMsg, NULL, LobbyHostMessage(inA, inC, inD, aHold)), -1); return 0;
    case EeWonLobbyOp::LanRecvChat: LobbyBroadcastEvent(RecvChatEvent(8, (unsigned long)(inD >> 32), cl, LanWide(inC, inD & 0xffffffff), static_cast<LobbyClient*>(inB)), true); return 0;
    // LanStagingRead is lobbyops.rs's over this (R6 WON round 36)
    case EeWonLobbyOp::LanStagingBytes: LanStagingBytes(ReadBuffer(reinterpret_cast<const void*>(inC), (unsigned long)inD), static_cast<LobbyClient*>(inB)); return 0;
    case EeWonLobbyOp::SetClientIgnored: LobbySetClientIgnored(cl, inC != 0, (int)inD); return 0;
    case EeWonLobbyOp::LanSetChatInput:
        LobbyBroadcastEvent(SetChatInputEvent(2, cl->GetName(), (int)inC, false), true);
        return 0;
    case EeWonLobbyOp::LanChatCommandError:
        LobbySendEventTo(ChatCommandErrorEvent(LOBBY_STRING(RoutingLogic_InvalidCommand_String)), static_cast<Component*>(inA));
        return 0;
    case EeWonLobbyOp::ShowLanScreen: LobbyShowLanScreen(); return 0;
    case EeWonLobbyOp::LanNameTake: Take(inB, LanUtf16(LobbyGetLanName())); return 0;
    // the C++ calls of the cases over the members (lanown.rs)
    case EeWonLobbyOp::LanSyncGameList: LobbyBroadcastEvent(SyncGameListEvent(static_cast<LobbyGameList*>(inA)), true); return 0;
    case EeWonLobbyOp::LanGameChanged: LobbyBroadcastEvent(GameChangedEvent(g, (int)inC), true); return 0;
    case EeWonLobbyOp::LanNewSocket: return Held(new LobbyLanSocket);
    case EeWonLobbyOp::LanJoinedRoom:
        LobbyBroadcastEvent(JoinedRoomEvent("", g->GetName(), 10, (unsigned short)inC, g->GetClients().get()), true);
        return 0;
    // (LanSummaryTake is lobbyops.rs's over the model's host: R6 WON lobby and network round 42)
    case EeWonLobbyOp::LanDirectAddressAt:
        ee_won_ipaddr_assign(static_cast<EeWonIpAddr*>(inA), LobbyGetDirectConnectAddressAt((size_t)inC).GetValue());
        return 0;
    case EeWonLobbyOp::LanDirectNameAt: g->SetName(LobbyGetDirectConnectNameAt((size_t)inC)); return 0;
    case EeWonLobbyOp::LanRemoveSavedDirect: LobbyRemoveDirectConnect(g->GetAddress()); return 0;
    // LanDirectAsk and LanReadSummary are lobbyops.rs's over these (R6 WON round 36)
    case EeWonLobbyOp::LanGameReadSummary: return LobbyReadGuard([&] { return LanGameReadSummary(ReadBuffer(reinterpret_cast<const void*>(inC), (unsigned long)inD), static_cast<LobbyGame*>(inB)); });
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
    case EeWonLobbyOp::GetCertNew: return Held(RustServerOp::NewGetCert(static_cast<AuthContext*>(inA)));
    case EeWonLobbyOp::PeerAuthSocket: return (intptr_t) static_cast<LobbyLanSocket*>(static_cast<RustServerOp*>(op)->GetSocket());
    case EeWonLobbyOp::PeerAuthPermits: return static_cast<RustServerOp*>(op)->GetNum(EE_WON_PEEROP_CLIENT_PERMITS, (DWORD)inC) != 0;
    case EeWonLobbyOp::PlayWhisperSound: LobbyPlaySound(LOBBY_SOUND(LobbyGlobal_WhisperRecv_Sound).get());
        return 0;
    case EeWonLobbyOp::LanSetBroadcastPortTo: LobbySetLanBroadcastPort((int)inC);
        return 0;
    case EeWonLobbyOp::LanBindLobbyPort: return sock->Fn2B0D90(LobbyGetLobbyPort(), 0);
    case EeWonLobbyOp::ErrorDialogRow: LobbyDoErrorDialog(gLobbyResources[inC].mString, (WONStatus)inD);
        return 0;
    case EeWonLobbyOp::LanArmAcceptCompletion: sock->SetRepeatCompletion(new ShellCompletion(l, EeWonLogicShellDone::LanAccept));
        return 0;
    case EeWonLobbyOp::LanArmAcceptOp: sock->SetRepeatOp(new SocketOp(EeWonCoreSocketOp::Accept));
        return 0;
    case EeWonLobbyOp::LanBroadcastAddrAssign: ee_won_ipaddr_assign(static_cast<EeWonIpAddr*>(inA), IPAddr::GetBroadcastAddr(LobbyGetLanBroadcastPort()).GetValue());
        return 0;
    case EeWonLobbyOp::LanNewQueueSocket: return Held(new QueueSocket(1));
    case EeWonLobbyOp::LanBindBroadcast: return static_cast<QueueSocket*>(inA)->Fn2B0D90(LobbyGetLanBroadcastPort(), 1);
    case EeWonLobbyOp::LanArmDiscoveryCompletion: static_cast<QueueSocket*>(inA)->SetRepeatCompletion(new ShellCompletion(l, EeWonLogicShellDone::LanDiscoveryRecv));
        return 0;
    case EeWonLobbyOp::LanArmDiscoveryOp: static_cast<QueueSocket*>(inA)->SetRepeatOp(new SocketOp(EeWonCoreSocketOp::RecvFrom, NULL, NULL, NULL, 1024));
        return 0;
    case EeWonLobbyOp::LanNewPeerAuthConnect: return Held(RustServerOp::NewPeerAuth(g->GetAddress(), reinterpret_cast<AuthContext*>(inC), AUTH_TYPE_PERSISTENT, static_cast<LobbyLanSocket*>(inB), true));
    case EeWonLobbyOp::LanNewConnect: return Held(LanNewConnectOp(static_cast<LobbyLanSocket*>(inB), g->GetAddress()));
    case EeWonLobbyOp::LanNewRecvMsg: return Held(new SocketOp(EeWonCoreSocketOp::RecvMsg, sock));
    case EeWonLobbyOp::LanArmCloseCompletion: sock->SetCloseCompletion(new ShellCompletion(l, EeWonLogicShellDone::LanSocketClosed));
        return 0;
    case EeWonLobbyOp::LanArmRecvCompletion: sock->SetRepeatCompletion(new ShellCompletion(l, EeWonLogicShellDone::LanRecvMsg));
        return 0;
    case EeWonLobbyOp::LanArmRecvOp: sock->SetRepeatOp(new SocketOp(EeWonCoreSocketOp::RecvMsg));
        return 0;
    default: return 0;
    }
}

// ---- the lobby model's shells (LobbyModelHost.cpp's until WON lobby/net 43: the objects' bodies and buffer methods
// are modelobj.rs's and modelbuf.rs's, and in the game the model's other ops are Rust's, modelobj.rs game_op): the
// shells' base and the model's factories

namespace WONAPI {
// the model's calls on the C++ classes: a new shell, held; an object's references
static intptr_t ModelHost(EeWonModelOp inOp, intptr_t a, intptr_t b, intptr_t c)
{
    typedef EeWonModelOp O;
    RefCount* anObj;
    switch (inOp) {
    case O::NewClient: anObj = new LobbyClient; break;
    case O::NewClientList: anObj = new LobbyClientList; break;
    case O::NewGroup: anObj = new LobbyGroup; break;
    case O::NewServer: anObj = new LobbyServer; break;
    case O::NewGame: anObj = LobbyGame::CreateGame(static_cast<LobbyGameType>(a)); break;
    case O::NewPlayer: anObj = LobbyPlayer::CreatePlayer(); break;
    case O::AddRef: reinterpret_cast<RefCount*>(a)->AddRef(); return 0;
    case O::Release: reinterpret_cast<RefCount*>(a)->Release(); return 0;
    default: return 0;
    }
    anObj->AddRef();
    return (intptr_t)anObj;
}

LobbyModelObject::LobbyModelObject(EeWonModelKind inKind)
    : mModel(ee_won_model_new(this, inKind, ModelHost, GetEmptyGUIStringData())) {}
LobbyModelObject::~LobbyModelObject() { ee_won_model_free(this->mModel); }

// Creates a game of the given type through the installed game factory
LobbyGame* LobbyGame::CreateGame(LobbyGameType inType)
{
    LobbyGame* game = LobbyGame::mGameFactory();
    game->SetGameType(inType);
    return game;
}
// Factories the game code replaces to create its own game and player types: LobbyGame::mGameFactory (0x8dec84)
// and LobbyPlayer::mPlayerFactory (0x8dec88) start as the defaults at 0x7a6730 and 0x7a5140 (no CRT initializer)
LobbyGame::LobbyGameFactory LobbyGame::mGameFactory = LobbyGame::DefaultGameFactory;
LobbyPlayer::LobbyPlayerFactory LobbyPlayer::mPlayerFactory = LobbyPlayer::DefaultPlayerFactory;
}
