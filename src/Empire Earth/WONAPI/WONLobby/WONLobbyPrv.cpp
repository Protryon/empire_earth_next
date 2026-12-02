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
#include "ee/wonapi/WONLobbyResource.h"
#include "ee/wonapi/WONLobbyGUI.h"
#include "ee/wonapi/WONLobbyConfig.h"
#include "ee/wonapi/WONLobbyCore.h"
#include "ee/wonapi/WONLobbyLan.h"
#include "ee/wonapi/WONLobbyStaging.h"
#include "ee/wonapi/WONLobbyParser.h"
#include "ee/wonapi/WONLobbyLogic.h"
#include "ee/wonapi/WONLobbyScreens.h"
#include "ee/wonapi/WONLobbyRoomServer.h"
#include "ee/wonapi/WONLobbyRustCtrl.h"
#include "ee/wonapi/WONLobbyDialogs.h"
#include "ee/wonapi/WONGUIShell.h"
#include "rust/won_lobby/imgtext.h"
#include "rust/won_net/status_codes.h"
#include "ee/wonapi/WONLobbyGuard.h"
#include "rust/won_lobby/lobbyprv.h"
#include "rust/won_lobby/statusstr.h"
#include "rust/won_lobby/netdisp.h"
#include "rust/won_lobby/lobbyconf.h"
#include "ee/wonapi/WONLobbyPersistence.h"
#include "rust/won_net/udpmgr.h"
#include "ee/wonapi/WONLobbyEvents.h"
#include "rust/won_gui/soundobj.h" // the lobby's sounds
#include "rust/won_gui/listenobj.h"
#include "platform/PlatThread.h"
#include "ee/wonapi/WONRouting.h"
#include "ee/wonapi/WONLobbyModel.h"
#include "rust/won_lobby/errscreen.h"
#include "rust/won_lobby/lobbyrun.h"
#include "platform/PlatString.h"
#include "rust/won_lobby/flow.h"
#include "rust/won_lobby/logics.h"
#include "rust/won_net/hostop.h"
#include "rust/won_net/httpdoc.h"
#include "rust/won_net/httpget.h"
#include "rust/won_net/reqdir.h"
#include "rust/won_net/reqops.h"
#include "ee/wonapi/WONLobbyPlatform.h" // CreateNativeWindow
#include "ee/wonapi/EELobbyGameCode.h"
#include "ee/wonapi/WONLobbyChatCommands.h"
#include "rust/won_net/routeop_types.h"
#include "rust/won_net/adminop.h"
#include "rust/won_lobby/lobbytext.h"
#include "rust/won_lobby/staging.h"
#include "ee/wonapi/WONBuffer.h"
#include "ee/wonapi/WONLobbyEventTypes.h"
#include "rust/won_lobby/lanlogic.h"
#include "rust/won_lobby/lanobj.h"
#include "rust/won_lobby/lobbyhost.h"
#include "rust/won_net/ipobj.h"
#include "rust/won_net/peerobj.h"
#include "rust/won_net/qsock.h"
#include "rust/won_lobby/eeglue.h"
#include "rust/game/won_glue.h"
#include "rust/won_lobby/eesound.h"
using namespace WONAPI;


// ---- WONLobbyResource.cpp (merged here in R6 WON lobby and network round 41): the lobby's 469 resources, the rows
// of ee_won's table (resource.rs: each one's section, key and kind in the original's load order, EeWonLobbyRes their
// names); the original's named globals (0x5663f4..0x566a9c) are one slot per row (LOBBY_STRING(name) etc.)
LobbyResourceSlot gLobbyResources[EE_WON_LOBBYRES_COUNT];

// Loads every lobby string, image and sound from its section of the resource table (the rows in order: a section is
// looked up again where it changes, as the original's statements did)
static void LobbyResource_SafeGlueResources(ResourceConfigTable* theTable)
{
    ResourceConfig* aConfig = NULL;
    EeWonResource aRow;
    for (size_t i = 0; i < EE_WON_LOBBYRES_COUNT && ee_won_resource_row(i, &aRow); ++i) {
        LobbyResourceSlot& aSlot = gLobbyResources[i];
        if (aRow.new_section)
            aConfig = theTable->SafeGetConfig(aRow.section);
        switch (aRow.kind) {
        case EeWonResKind::String: aSlot.mString = aConfig->SafeGetString(aRow.key); break;
        case EeWonResKind::Image: aSlot.mImage = aConfig->SafeGetImage(aRow.key); break;
        case EeWonResKind::Sound: aSlot.mSound = aConfig->SafeGetSound(aRow.key); break;
        }
    }
}

// Registers the lobby's resource loader and control ids (lobbyids.rs's rows, in the original's order) on the given
// (or a new) resource table and returns it
static ResourceConfigTablePtr LobbyResource_Init(ResourceConfigTable* theTable)
{
    ResourceConfigTablePtr aTable = theTable != NULL ? theTable : new ResourceConfigTable;
    aTable->RegisterGlueResourceFunc(LobbyResource_SafeGlueResources);
    int anId = 0;
    for (size_t i = 0; const char* aName = ee_won_lobbyids_control(i, &anId); ++i)
        aTable->RegisterControlId(aName, anId);
    return aTable;
}

// The resource table's factories: a lobby control kind (the one-line subclasses LoginStatusCtrl, CreateAccountCtrl,
// ... were these shells made with their kinds), a root screen, a dialog class
namespace WONAPI { static intptr_t LobbyCtrlHost(void* inCtx, EeWonLobbyCtlOp inOp, intptr_t a, intptr_t b, intptr_t c); }
// a control of the kind: a Rust-made Container with its Rust control and layer (lobbyctl.rs, R6 WON round 52)
Component* WONAPI::LobbyNewCtrl(EeWonLobbyCtlKind inKind) { return static_cast<Component*>(ee_won_lobbyctl_make(inKind, LobbyCtrlHost)); }
template <EeWonLobbyCtlKind K> static Component* CtlFactory() { return LobbyNewCtrl(K); }
template <EeWonLobbyCtlKind K> static Component* DlgCtlFactory() { return static_cast<Component*>(ee_won_lobbyctl_make_dialog(K, LobbyCtrlHost)); }
template <bool Lan> static Component* ScreenFactory() { return new RootScreen(Lan); }
typedef EeWonLobbyCtlKind Ck;
typedef EeWonLobbyPrvField PF;

namespace WONAPI {

// the methods' statements (lobbyprv.rs composes them, R6 WON round 33); Init's locals are these statics
static ConfigParser* sPrvParser;
static SmartPtr<ComponentConfig> sPrvComponentConfig;
static ResourceConfigTablePtr sPrvTable;
// a text the Rust gives (its bytes and length)
static std::string PrvText(intptr_t a) { const uintptr_t* t = reinterpret_cast<const uintptr_t*>(a); return std::string((const char*)t[0], (size_t)t[1]); }
// Init's try: a config error is the init error (0); 1 when f returned
template <class F> static intptr_t PrvConfigTry(WONLobbyPrv* p, F f)
{
    try {
        f();
        return 1;
    } catch (ConfigObjectException& error) {
        p->mInitError = GUIString(error.mText);
        return 0;
    }
}
// the caption and cross-promotion buttons (Rust-made image buttons with imgtext.rs's object, R6 WON round 52); their
// link opened by the system's handler (MiscUtil 0x006a30e0's Browse: its pre-browse callback was never set)
static intptr_t ImgTextBrowse(void* inText) { return PlatOpenURL(((std::string)GUIString((GUIStringData*)inText)).c_str()) != 0; }
template <EeWonImgTextKind K> static Component* NewImgText() { return (Component*)ee_won_imgtext_make(K, ImgTextBrowse); }
static intptr_t PrvHost(void* inPrv, EeWonLobbyPrvOp inOp, intptr_t a)
{
    typedef EeWonLobbyPrvOp Op;
    WONLobbyPrv* p = static_cast<WONLobbyPrv*>(inPrv);
    switch (inOp) {
    case Op::InitErrorClear: p->mInitError = GetEmptyGUIStringData(); return 0;
    case Op::ParserNew: sPrvParser = ConfigParser::New(); return 0;
    case Op::ParserWarningsAsErrors: sPrvParser->SetWarningsAsErrors(true); return 0;
    case Op::ParserOpenDefault: return WON_GUARDED(sPrvParser->OpenFile(WONAPICore::GetDefaultFileDirectory() + LobbyConfig::mDefaultFileName));
    case Op::ErrorNotFound: p->mInitError = GUIString("Couldn't find " + LobbyConfig::mDefaultFileName); return 0;
    case Op::ParseTopLevel: return WON_GUARDED(p->mConfig->ParseTopLevel(*sPrvParser, NULL));
    case Op::ErrorParseHead: p->mInitError = GUIString(LobbyConfig::mDefaultFileName + " error: "); return 0;
    case Op::ErrorParseReason: p->mInitError.append(GUIString(sPrvParser->GetAbortReason())); return 0;
    case Op::ComponentConfigNew: sPrvComponentConfig = CfgNewOfKind(EeWonCfgKind::Container); return 0;
    case Op::LobbyContainerNew: p->mLobbyContainer = new LobbyContainer; return 0;
    case Op::SetResourceFolder: ComponentConfig::SetResourceFolder(WONAPICore::GetDefaultFileDirectory() + PrvText(a)); return 0;
    case Op::DefineAdd: sPrvParser->AddDefine(PrvText(a), PrvText(a + 2 * sizeof(uintptr_t)), false); return 0;
    case Op::ReadMaster: return WON_GUARDED(sPrvComponentConfig->ReadConfig_Unsafe(p->mLobbyContainer.get(), "_LobbyMaster.cfg", sPrvTable.get(), sPrvParser));
    case Op::ErrorFromConfig: p->mInitError = sPrvComponentConfig->mConfigError; return 0;
    case Op::LogicMgrInit: return WON_GUARDED(PrvConfigTry(p, [&] { p->mLogicMgr.Init(sPrvComponentConfig.get()); }));
    case Op::InitFuncRun: return WON_GUARDED(PrvConfigTry(p, [&] { reinterpret_cast<void (*)(ComponentConfig*)>(a)(sPrvComponentConfig.get()); }));
    case Op::ChatParserInitCommands: p->mChatCommandParser->InitCommands(); return 0;
    case Op::ResDone: sPrvTable = NULL; return 0;
    case Op::ComponentConfigDone: sPrvComponentConfig = NULL; return 0;
    case Op::ParserFree: ConfigParser::Free(sPrvParser); return 0;
    case Op::LogicMgrKill: p->mLogicMgr.Kill(); return 0;
    case Op::UdpIs: return (p->mUDPManager.get() != NULL) ? 1 : 0;
    case Op::UdpClose: ee_won_udpmanager_close(WonPart<EeWonUdpManager>(p->mUDPManager.get(), EeWonCoreObject::UdpManager)); return 0;
    case Op::UdpClear: p->mUDPManager = NULL; return 0;
    case Op::AuthIs: return (p->mAuthContext.get() != NULL) ? 1 : 0;
    case Op::AuthKill: p->mAuthContext->Kill(); return 0;
    case Op::AuthClear: p->mAuthContext = NULL; return 0;
    case Op::CommunitySet: p->mLoginCommunity = *reinterpret_cast<const std::wstring*>(a); return 0;
    case Op::AuthSetCommunity: p->mAuthContext->SetCommunity(p->mLoginCommunity); return 0;
    case Op::CdKeySetProduct: p->mCDKey.SetProductString(PrvText(a)); return 0;
    case Op::CdKeyLoad: p->mCDKey.LoadFromRegistry(); return 0;
    case Op::AuthSetCdKey: p->mAuthContext->SetCDKey(p->mLoginCommunity, p->mCDKey); return 0;
    case Op::CurGameTypeClear: p->mCurGameType = (LobbyGameType)0; return 0;
    case Op::SysTouPath: p->mSysTOUPath = WONAPICore::GetDefaultFileDirectory() + "_wonsystou_m.txt"; return 0;
    case Op::GameTouPath: p->mGameTOUPath = WONAPICore::GetDefaultFileDirectory() + "_wongametou_m.txt"; return 0;
    case Op::ConfigNew: p->mConfig = new LobbyConfig; return (intptr_t)p->mConfig->mConf;
    case Op::PersistentDataNew: p->mPersistentData = new LobbyPersistentData; return 0;
    case Op::ChatParserNew: return (intptr_t)(p->mChatCommandParser = new ChatCommandParser);
    case Op::UdpNew: return (intptr_t)(p->mUDPManager = WonRc(ee_won_netmade_udp_manager()));
    case Op::AccountServersNew: return (intptr_t)static_cast<RefCount*>(p->mAccountServers = ServerContextNew());
    case Op::AuthServersNew: return (intptr_t)static_cast<RefCount*>(p->mAuthServers = ServerContextNew());
    case Op::DirServersNew: return (intptr_t)static_cast<RefCount*>(p->mDirServers = ServerContextNew());
    case Op::RoomDirServersNew: return (intptr_t)static_cast<RefCount*>(p->mRoomDirServers = ServerContextNew());
    case Op::FirewallServersNew: return (intptr_t)static_cast<RefCount*>(p->mFirewallDetectServers = ServerContextNew());
    case Op::PatchServersNew: return (intptr_t)static_cast<RefCount*>(p->mPatchServers = ServerContextNew());
    case Op::AuthContextNew: p->mAuthContext = new AuthContext; return 0;
    case Op::AuthSetServers: p->mAuthContext->SetServerContext(p->mAuthServers.get()); return 0;
    case Op::AccountLogicNew: return (intptr_t)(p->mAccountLogic = new RustLogic(EeWonLogicShellKind::Account, AccountLogicMake))->mRust;
    case Op::DialogLogicNew: return (intptr_t)(p->mDialogLogic = new RustLogic(EeWonLogicShellKind::Dialog, DialogLogicMake))->mRust;
    case Op::InitLogicNew: return (intptr_t)(p->mInitLogic = new RustLogic(EeWonLogicShellKind::Init, InitLogicMake))->mRust;
    case Op::RoutingLogicNew: return (intptr_t)(p->mRoutingLogic = new RustLogic(EeWonLogicShellKind::Routing, RoutingLogicMake))->mRust;
    case Op::StagingLogicNew: return (intptr_t)(p->mStagingLogic = new RustLogic(EeWonLogicShellKind::Staging, StagingLogicMake))->mRust;
    case Op::LanLogicNew: return (intptr_t)(p->mLanLogic = new RustLogic(EeWonLogicShellKind::Lan, LanLogicMake))->mRust;
    case Op::PingLogicNew: return (intptr_t)(p->mPingLogic = new RustLogic(EeWonLogicShellKind::Ping, PingLogicMake))->mRust;
    case Op::AddAccountLogic: p->mLogicMgr.AddLogic(p->mAccountLogic.get()); return 0;
    case Op::AddDialogLogic: p->mLogicMgr.AddLogic(p->mDialogLogic.get()); return 0;
    case Op::AddStagingLogic: p->mLogicMgr.AddLogic(p->mStagingLogic.get()); return 0;
    case Op::AddInitLogic: p->mLogicMgr.AddLogic(p->mInitLogic.get()); return 0;
    case Op::AddLanLogic: p->mLogicMgr.AddLogic(p->mLanLogic.get()); return 0;
    case Op::AddRoutingLogic: p->mLogicMgr.AddLogic(p->mRoutingLogic.get()); return 0;
    case Op::AddPingLogic: p->mLogicMgr.AddLogic(p->mPingLogic.get()); return 0;
    case Op::ResInit: sPrvTable = LobbyResource_Init(reinterpret_cast<ResourceConfigTable*>(a)); return 0;
    case Op::ResGuiInit: WONGUIConfig_Init(sPrvTable.get()); return 0;
    case Op::AllocBrowserComponent: sPrvTable->AddAllocator("BrowserComponent",NewConfigOf<EeWonCfgKind::Browser>,NewMadeOf<EeWonMadeClass::Browser>); return 0;
    case Op::AllocChatCtrl: sPrvTable->AddAllocator("ChatCtrl",NewConfigOf<EeWonCfgKind::LobbyChat>,CtlFactory<EeWonLobbyCtlKind::Chat>); return 0;
    case Op::AllocCreateAccountCtrl: sPrvTable->AddAllocator("CreateAccountCtrl",NewConfigOf<EeWonCfgKind::Container>,CtlFactory<Ck::CreateAccount>); return 0;
    case Op::AllocDirectConnectCtrl: sPrvTable->AddAllocator("DirectConnectCtrl",NewConfigOf<EeWonCfgKind::Container>,CtlFactory<Ck::DirectConnect>); return 0;
    case Op::AllocFriendsListCtrl: sPrvTable->AddAllocator("FriendsListCtrl",NewConfigOf<EeWonCfgKind::Container>,CtlFactory<Ck::Friends>); return 0;
    case Op::AllocGameBrowserCtrl: sPrvTable->AddAllocator("GameBrowserCtrl",NewConfigOf<EeWonCfgKind::LobbyGameBrowser>,CtlFactory<EeWonLobbyCtlKind::Browser>); return 0;
    case Op::AllocGameStagingCtrl: sPrvTable->AddAllocator("GameStagingCtrl",NewConfigOf<EeWonCfgKind::Container>,CtlFactory<Ck::Staging>); return 0;
    case Op::AllocGameUserListCtrl: sPrvTable->AddAllocator("GameUserListCtrl",NewConfigOf<EeWonCfgKind::LobbyGameUserList>,CtlFactory<Ck::UserList>); return 0;
    case Op::AllocInitFailedCtrl: sPrvTable->AddAllocator("InitFailedCtrl",NewConfigOf<EeWonCfgKind::Container>,CtlFactory<Ck::InitFailed>); return 0;
    case Op::AllocInternetOptionsCtrl: sPrvTable->AddAllocator("InternetOptionsCtrl",NewConfigOf<EeWonCfgKind::Container>,CtlFactory<Ck::NetOptions>); return 0;
    case Op::AllocInternetScreen: sPrvTable->AddAllocator("InternetScreen",NewConfigOf<EeWonCfgKind::Container>,ScreenFactory<false>); return 0;
    case Op::AllocLanOptionsCtrl: sPrvTable->AddAllocator("LanOptionsCtrl",NewConfigOf<EeWonCfgKind::Container>,CtlFactory<Ck::LanOptions>); return 0;
    case Op::AllocLanScreen: sPrvTable->AddAllocator("LanScreen",NewConfigOf<EeWonCfgKind::Container>,ScreenFactory<true>); return 0;
    case Op::AllocLoginCtrl: sPrvTable->AddAllocator("LoginCtrl",NewConfigOf<EeWonCfgKind::Dialog>,DlgCtlFactory<Ck::Login>); return 0;
    case Op::AllocLoginHelpCtrl: sPrvTable->AddAllocator("LoginHelpCtrl",NewConfigOf<EeWonCfgKind::Container>,CtlFactory<EeWonLobbyCtlKind::LoginHelp>); return 0;
    case Op::AllocLoginScreen: sPrvTable->AddAllocator("LoginScreen",NewConfigOf<EeWonCfgKind::Container>,CtlFactory<EeWonLobbyCtlKind::LoginScreen>); return 0;
    case Op::AllocLoginStatusCtrl: sPrvTable->AddAllocator("LoginStatusCtrl",NewConfigOf<EeWonCfgKind::Container>,CtlFactory<Ck::LoginStatus>); return 0;
    case Op::AllocLostPasswordCtrl: sPrvTable->AddAllocator("LostPasswordCtrl",NewConfigOf<EeWonCfgKind::Container>,CtlFactory<Ck::LostPassword>); return 0;
    case Op::AllocLostUserNameCtrl: sPrvTable->AddAllocator("LostUserNameCtrl",NewConfigOf<EeWonCfgKind::Container>,CtlFactory<Ck::LostUserName>); return 0;
    case Op::AllocMOTDCtrl: sPrvTable->AddAllocator("MOTDCtrl",NewConfigOf<EeWonCfgKind::Container>,CtlFactory<EeWonLobbyCtlKind::Motd>); return 0;
    case Op::AllocQuickPlayCtrl: sPrvTable->AddAllocator("QuickPlayCtrl",NewConfigOf<EeWonCfgKind::Dialog>,DlgCtlFactory<Ck::QuickPlay>); return 0;
    case Op::AllocRoomCtrl: sPrvTable->AddAllocator("RoomCtrl",NewConfigOf<EeWonCfgKind::Container>,CtlFactory<Ck::Room>); return 0;
    case Op::AllocRoomLabelCtrl: sPrvTable->AddAllocator("RoomLabelCtrl",NewConfigOf<EeWonCfgKind::LobbyRoomLabel>,CtlFactory<EeWonLobbyCtlKind::RoomLabel>); return 0;
    case Op::AllocServerListCtrl: sPrvTable->AddAllocator("ServerListCtrl",NewConfigOf<EeWonCfgKind::LobbyServerList>,CtlFactory<EeWonLobbyCtlKind::ServerList>); return 0;
    case Op::AllocUpdateAccountCtrl: sPrvTable->AddAllocator("UpdateAccountCtrl",NewConfigOf<EeWonCfgKind::Container>,CtlFactory<Ck::UpdateAccount>); return 0;
    case Op::AllocUserListCtrl: sPrvTable->AddAllocator("UserListCtrl",NewConfigOf<EeWonCfgKind::LobbyUserList>,CtlFactory<Ck::Users>); return 0;
    case Op::AllocAddFriendDialog: sPrvTable->AddAllocator("AddFriendDialog",NewConfigOf<EeWonCfgKind::Dialog>,NewLobbyDialog<EeWonLobbyDlgKind::AddFriend>); return 0;
    case Op::AllocAdminActionDialog: sPrvTable->AddAllocator("AdminActionDialog",NewConfigOf<EeWonCfgKind::Dialog>,NewLobbyDialog<EeWonLobbyDlgKind::AdminAction>); return 0;
    case Op::AllocBadUserDialog: sPrvTable->AddAllocator("BadUserDialog",NewConfigOf<EeWonCfgKind::Dialog>,NewLobbyDialog<EeWonLobbyDlgKind::BadUser>); return 0;
    case Op::AllocChooseNetworkAdapterDialog: sPrvTable->AddAllocator("ChooseNetworkAdapterDialog",NewConfigOf<EeWonCfgKind::Dialog>,NewLobbyDialog<EeWonLobbyDlgKind::ChooseAdapter>); return 0;
    case Op::AllocCreditsDialog: sPrvTable->AddAllocator("CreditsDialog",NewConfigOf<EeWonCfgKind::LobbyCredits>,NewLobbyDialog<EeWonLobbyDlgKind::Credits>); return 0;
    case Op::AllocCreateGameDialog: sPrvTable->AddAllocator("CreateGameDialog",NewConfigOf<EeWonCfgKind::Dialog>,NewLobbyDialog<EeWonLobbyDlgKind::CreateGame>); return 0;
    case Op::AllocCreateRoomDialog: sPrvTable->AddAllocator("CreateRoomDialog",NewConfigOf<EeWonCfgKind::Dialog>,NewLobbyDialog<EeWonLobbyDlgKind::CreateRoom>); return 0;
    case Op::AllocDirectConnectDialog: sPrvTable->AddAllocator("DirectConnectDialog",NewConfigOf<EeWonCfgKind::Dialog>,NewLobbyDialog<EeWonLobbyDlgKind::DirectConnect>); return 0;
    case Op::AllocLanNameDialog: sPrvTable->AddAllocator("LanNameDialog",NewConfigOf<EeWonCfgKind::Dialog>,NewLobbyDialog<EeWonLobbyDlgKind::LanName>); return 0;
    case Op::AllocLanPortDialog: sPrvTable->AddAllocator("LanPortDialog",NewConfigOf<EeWonCfgKind::Dialog>,NewLobbyDialog<EeWonLobbyDlgKind::LanPort>); return 0;
    case Op::AllocOkCancelDialog: sPrvTable->AddAllocator("OkCancelDialog",NewConfigOf<EeWonCfgKind::Dialog>,NewLobbyDialog<EeWonLobbyDlgKind::OkCancel>); return 0;
    case Op::AllocPasswordDialog: sPrvTable->AddAllocator("PasswordDialog",NewConfigOf<EeWonCfgKind::Dialog>,NewLobbyDialog<EeWonLobbyDlgKind::Password>); return 0;
    case Op::AllocRoomDialog: sPrvTable->AddAllocator("RoomDialog",NewConfigOf<EeWonCfgKind::Dialog>,NewLobbyDialog<EeWonLobbyDlgKind::Room>); return 0;
    case Op::AllocStatusDialog: sPrvTable->AddAllocator("StatusDialog",NewConfigOf<EeWonCfgKind::Dialog>,NewLobbyDialog<EeWonLobbyDlgKind::Status>); return 0;
    case Op::AllocTOUDialog: sPrvTable->AddAllocator("TOUDialog",NewConfigOf<EeWonCfgKind::Dialog>,NewLobbyDialog<EeWonLobbyDlgKind::Tou>); return 0;
    case Op::AllocCrossPromotionButton: sPrvTable->AddAllocator("CrossPromotionButton",NewConfigOf<EeWonCfgKind::LobbyCrossPromotion>,NewImgText<EeWonImgTextKind::CrossPromotion>); return 0;
    case Op::AllocImageTextButton: sPrvTable->AddAllocator("ImageTextButton",NewConfigOf<EeWonCfgKind::LobbyImageText>,NewImgText<EeWonImgTextKind::Text>); return 0;
    case Op::AllocMaxSplitterButton: sPrvTable->AddAllocator("MaxSplitterButton",NewConfigOf<EeWonCfgKind::MsArrowButton>,NewShellOf<EeWonShellKind::MaxSplitterButton,Direction_Up>); return 0;
    case Op::AllocGameOptionsCtrl: sPrvTable->AddAllocator("GameOptionsCtrl",NewConfigOf<EeWonCfgKind::Container>,NewComponentOf<Container>); return 0;
    case Op::AllocPlayerOptionsCtrl: sPrvTable->AddAllocator("PlayerOptionsCtrl",NewConfigOf<EeWonCfgKind::Container>,NewComponentOf<Container>); return 0;
    }
    return 0;
}

// Starts the lobby: parses WONLobby.cfg, builds the lobby screens from _LobbyMaster.cfg (over the resource table of
// the base GUI and browser types and every lobby screen, control, dialog and button type), inits the logic objects
// and derives the internet and LAN product ids; on failure stores the reason in mInitError and returns false
bool WONLobbyPrv::Init(ResourceConfigTable* input, void (*initFunc)(ComponentConfig*)) { return WonRethrow(ee_won_lobbyprv_call(this, PrvHost, EeWonLobbyPrvCall::Init, (intptr_t)input, (intptr_t)initFunc)) != 0; }
// Shuts the lobby down: stops the logic objects and releases the UDP manager and the auth context
void WONLobbyPrv::Destroy() { ee_won_lobbyprv_call(this, PrvHost, EeWonLobbyPrvCall::Destroy, 0, 0); }
// Sets the login community and the list of files to hash for authentication; with CD key checks on, loads the
// product's CD key from the registry into the auth context
void WONLobbyPrv::InitAuth(const std::wstring& loginCommunity, const char* hashFileListStr) { ee_won_lobbyprv_call(this, PrvHost, EeWonLobbyPrvCall::InitAuth, (intptr_t)&loginCommunity, (intptr_t)hashFileListStr); }
// Creates the lobby's private state: configuration, saved settings, server contexts, auth context and the account,
// dialog, staging, init, LAN, routing and ping logic objects (port 8888); members not set are left to their own
// constructors, as in the original
WONLobbyPrv::WONLobbyPrv() { ee_won_lobbyprv_call(this, PrvHost, EeWonLobbyPrvCall::Construct, 0, 0); }

// ---- LobbyLifecycle.cpp (merged into this unit, R6 WON lobby and network round 38)
// Lobby start-up: creates the lobby singleton and records why its initialization failed
// The lobby singleton and its initialization failure state.
SmartPtr<WONLobbyPrv> gLobbyData;
GUIString gLobbyInitError;
SmartPtr<Container> gLobbyFailureDialog; // (a Rust-made Dialog)
bool gLobbyInitFailed;
void LobbyInstallEventHooks(); // below

// Creates and initializes the lobby; on failure keeps its error text, drops it and returns false
bool LobbyAddComponentLoader(ResourceConfigTable* table,void (*initFunc)(ComponentConfig*))
{
    gLobbyInitError=GetEmptyGUIStringData();
    gLobbyInitFailed=false;
    gLobbyFailureDialog=NULL;
    gLobbyData=new WONLobbyPrv;
    if(!gLobbyData->Init(table,initFunc)) {
        if(WONAPI::WindowManager::GetDefaultWindowManager()!=NULL)
            WONAPI::WindowManager::GetDefaultWindowManager()->ClearSubscriptions();
        gLobbyInitError=gLobbyData->mInitError;
        gLobbyInitFailed=true;
        gLobbyData=NULL;
        return false;
    }
    LobbyInstallEventHooks();
    return true;
}

// ---- LobbyShutdown.cpp (merged into this unit, R6 WON lobby and network round 38)
// Lobby shutdown (WON SDK entry point)
// Clears the start-up failure state, then logs out, destroys the lobby, stops its music and unloads its resources
void LobbyShutdown()
{
    gLobbyFailureDialog=NULL;
    gLobbyInitFailed=false;
    gLobbyInitError=GetEmptyGUIStringData();
    if(gLobbyData.get()==NULL)
        return;
    gLobbyData->mStagingLogic->Call(EeWonStagingCall::Logout); // (LobbyLogout(false))
    gLobbyData->Destroy();
    LobbyRemoveEventHooks();
    ee_won_sound_call((EeWonSound*)LOBBY_SOUND(LobbyGlobal_LobbyMusic_Sound).get(), EeWonSoundCall::Stop, 0);
    for (size_t i = 0; i < EE_WON_LOBBYRES_COUNT; ++i) { // every image and sound released, every string emptied
        switch (ee_won_lobbyres_kind((EeWonLobbyRes)i)) {
        case EeWonResKind::String: gLobbyResources[i].mString.erase(); break;
        case EeWonResKind::Image: gLobbyResources[i].mImage = NULL; break;
        case EeWonResKind::Sound: gLobbyResources[i].mSound = NULL; break;
        }
    }
    gLobbyData=NULL;
}

// ---- LobbySingletonAccess.cpp (merged into this unit, R6 WON lobby and network round 38)
// Returns the account servers the lobby uses, or NULL without a lobby
ServerContext* LobbyGetAccountServers() { return gLobbyData.get()!=NULL?gLobbyData->mAccountServers:SmartPtr<ServerContext>(); }
// Returns the authentication servers the lobby uses, or NULL without a lobby
ServerContext* LobbyGetAuthServers() { return gLobbyData.get()!=NULL?gLobbyData->mAuthServers:SmartPtr<ServerContext>(); }
// Returns the directory servers the lobby uses, or NULL without a lobby
ServerContext* LobbyGetDirServers() { return gLobbyData.get()!=NULL?gLobbyData->mDirServers:SmartPtr<ServerContext>(); }
// Returns the directory servers listing the lobby rooms, or NULL without a lobby
ServerContext* LobbyGetRoomDirServers() { return gLobbyData.get()!=NULL?gLobbyData->mRoomDirServers:SmartPtr<ServerContext>(); }
// Returns the servers used for the firewall test, or NULL without a lobby
ServerContext* LobbyGetFirewallDetectServers() { return gLobbyData.get()!=NULL?gLobbyData->mFirewallDetectServers:SmartPtr<ServerContext>(); }
// Returns the servers that offer game patches, or NULL without a lobby
ServerContext* LobbyGetPatchServers() { return gLobbyData.get()!=NULL?gLobbyData->mPatchServers:SmartPtr<ServerContext>(); }
// Makes the room listing use the main directory servers again
void LobbyResetRoomDirServers() { if(gLobbyData.get()!=NULL) gLobbyData->mRoomDirServers=gLobbyData->mDirServers; }
// the plain members are lobbyprv.rs's since R6 WON lobby and network round 38 (each answers as without a lobby when
// there is none: the version status 100004, the rest 0 and false; a set then does nothing). InitLogic's setters of
// them (the version status, the terms' times, the firewall test's) are its Rust's since round 39 (netlogicops.rs prv_op)
// Returns whether the recorded system or game terms of use are newer than the given times
bool LobbyIsTOUNewer(long systemTime,long gameTime) { return ee_won_lobbyprv_tou_newer(systemTime, gameTime); }
// Returns the lobby's network port
unsigned short LobbyGetLobbyPort() { return (unsigned short)ee_won_lobbyprv_get(PF::LobbyPort); }

// ---- LobbyNetworkState.cpp (merged into this unit, R6 WON lobby and network round 38)
// Lobby address state: firewall test result, the public address seen from outside, and the address to give peers
// Records the public address seen from outside
void LobbySetPublicAddress(const IPAddr& address) { ee_won_lobbyprv_set_public_addr(address.GetValue()); }
// Returns the address to give peers on the lobby port: public unless room spec 1 or UseLocalIP, else local
IPAddr LobbyGetMyAddress(int roomSpec)
{ return IPAddr::FromValue(ee_won_lobbyprv_my_address(roomSpec)); }
// Returns the public address seen from outside, or an empty address
IPAddr LobbyGetPublicAddress() { return IPAddr::FromValue(ee_won_lobbyprv_public_addr()); }

// ---- LobbyUDPManager.cpp (merged into this unit, R6 WON lobby and network round 38)
// Binds the lobby's UDP port (pings and friend searches)
// Binds the lobby UDP port from the config (8888 by default; + the harness slot's offset, TEST ONLY), else a random
// port 10000-19999, and starts receiving (ee_won udpmgr.rs ee_won_udpmanager_bind_lobby)
void LobbyBindUDPPort()
{
    EeWonLobbyConf* aConfig=ee_won_lobbyconf_current();
    unsigned short aPort=(unsigned short)((aConfig?ee_won_lobbyconf_num(aConfig,EeWonLobbyConfNum::LobbyPort):8888)+LobbyTestPortOffset());
    RefCount* aMgr=gLobbyData.get()!=NULL?gLobbyData->mUDPManager.get():NULL;
    LobbySetLobbyPort(ee_won_udpmanager_bind_lobby(WonPart<EeWonUdpManager>(aMgr, EeWonCoreObject::UdpManager),aPort));
}

// ---- LobbyNetworkAdapter.cpp (merged into this unit, R6 WON lobby and network round 38)
// Network adapter selection for the lobby; the saved adapter changes only after a successful switch
// Switches the local address to an adapter, saves the choice if new, and after a switch rebinds the UDP
// port and refreshes the options' local address
void LobbySetNetworkAdapter(long address)
{
    bool changed=false;
    if(WONAPI::IPAddr::GetLocalHost()!=address) {
        changed=true;
        if(!IPAddr::SetLocalHost(address,true)) return;
    }
    if(WONAPI::IPAddr::GetLocalHost()!=LobbyGetNetworkAdapter()) LobbySaveNetworkAdapter();
    if(changed) {
        LobbyBindUDPPort();
        LobbyBroadcastLobbyEvent(100050,true); // not in the original (PR #5): the options' local-address label
    }
}

// ---- LobbyClientFlags.cpp (merged into this unit, R6 WON lobby and network round 38)
// Blocks or ignores players in the lobby lists
// Saves a player name's ignored state in the persistent settings (0x75d100)
void LobbySetNameIgnored(const GUIString&,bool);
// Blocks or unblocks a player and refreshes the player lists; does nothing unless the config's mCDKeyCheck is set
void LobbySetClientBlocked(LobbyClient* client,bool inBlocked,unsigned int roomSpec)
{
    if(gLobbyData.get()==NULL || !ee_won_lobbyconf_num(ee_won_lobbyconf_current(),EeWonLobbyConfNum::CdKeyCheck)) return;
    if(client->IsBlocked()==inBlocked) return;
    client->SetBlocked(inBlocked);
    LobbyBroadcastEvent(ClientChangedEvent(client,roomSpec,2),true);
}
// Ignores or unignores a player, remembers the name in the settings and refreshes the player lists
void LobbySetClientIgnored(LobbyClient* client,bool inIgnored,unsigned int roomSpec)
{
    if(gLobbyData.get()==NULL) return;
    if(client->IsIgnored()==inIgnored) return;
    client->SetIgnored(inIgnored);
    LobbySetNameIgnored(client->GetName(),inIgnored);
    LobbyBroadcastEvent(ClientChangedEvent(client,roomSpec,2),true);
}


// ---- LobbyScreenQueries.cpp (merged into this unit, R6 WON lobby and network round 38)
// Free lobby functions that show login and Internet screen panels and report which lobby screen is shown
// Switches the Internet screen to its lobby (rooms) tab
void LobbyShowLobbyTab() { if(gLobbyData.get()!=NULL) gLobbyData->mLobbyContainer->Internet()->ShowLobbyTab(); }
// Shows the create-account panel of the login screen
void LobbyShowCreateAccount() { if(gLobbyData.get()!=NULL) LobbyCtlCall(gLobbyData->mLobbyContainer->Login(), EeWonLobbyCtlCall::Page, 1); }
// Shows the lost-password panel of the login screen
void LobbyShowLostPassword() { if(gLobbyData.get()!=NULL) LobbyCtlCall(gLobbyData->mLobbyContainer->Login(), EeWonLobbyCtlCall::Page, 2); }
// Shows the lost-username panel of the login screen
void LobbyShowLostUsername() { if(gLobbyData.get()!=NULL) LobbyCtlCall(gLobbyData->mLobbyContainer->Login(), EeWonLobbyCtlCall::Page, 3); }
// Returns whether the lobby is showing the Internet screen
bool LobbyOnInternetScreen() { return gLobbyData.get()!=NULL?gLobbyData->mLobbyContainer->OnInternetScreen():false; }
// Returns whether the lobby is showing the LAN screen
bool LobbyOnLanScreen() { return gLobbyData.get()!=NULL?gLobbyData->mLobbyContainer->OnLanScreen():false; }
// Returns whether the lobby is showing the login screen
bool LobbyOnLoginScreen() { return gLobbyData.get()!=NULL?gLobbyData->mLobbyContainer->OnLoginScreen():false; }
// Returns the game type of the screen shown: Internet 2, LAN 1, direct connect 3, else 0
int LobbyGetGameScreenType()
{
    if(gLobbyData.get()==NULL) return 0;
    return gLobbyData->mLobbyContainer->GetGameScreenType();
}
// Returns the lobby's color scheme, or NULL without a lobby
ColorScheme* LobbyGetColorScheme() { return gLobbyData.get()!=NULL?gLobbyData->mLobbyContainer->GetColorScheme():NULL; }
// Returns the lobby's root window, or NULL without a lobby
Window* LobbyGetRootWindow() { return gLobbyData.get()!=NULL?gLobbyData->mLobbyContainer->GetRoot():NULL; }
// Returns the default window manager
WindowManager* GetLobbyWindow() { return WindowManager::GetDefaultWindowManager(); }
// Returns whether the lobby is suspended; false without a lobby
bool LobbyIsSuspended() { return ee_won_lobbyprv_get(EeWonLobbyPrvField::Suspended) != 0; } // (lobbyprv.rs's)

// ---- LobbyScreenAccess.cpp (merged into this unit, R6 WON lobby and network round 38)
// Returns the chat command parser, pointed at the user list of the Internet or LAN screen showing
ChatCommandParser* LobbyGetRoomChatParser(int flags)
{
    if(gLobbyData.get()==NULL) return NULL;
    ChatCommandParser* parser=gLobbyData->mChatCommandParser.get();
    LobbyClientList* clients=NULL;
    if(gLobbyData->mLobbyContainer->OnInternetScreen())
        clients=reinterpret_cast<LobbyClientList*>(gLobbyData->mRoutingLogic->Call(EeWonRouteLogicCall::ClientList));
    else if(gLobbyData->mLobbyContainer->OnLanScreen())
        clients=reinterpret_cast<LobbyClientList*>(gLobbyData->mLanLogic->Call(EeWonLanCall::ClientList));
    parser->SetClientList(clients,flags);
    return parser;
}
// Returns the Internet, LAN or login screen, whichever is showing, or NULL
Component* LobbyGetCurrentScreen()
{
    if(gLobbyData.get()==NULL) return NULL;
    if(LobbyOnInternetScreen()) return gLobbyData->mLobbyContainer->Internet();
    if(LobbyOnLanScreen()) return gLobbyData->mLobbyContainer->Lan();
    if(LobbyOnLoginScreen()) return gLobbyData->mLobbyContainer->Login();
    return NULL;
}
// Switches the lobby to the Internet screen and tells its controls they were entered
void LobbyShowInternetScreen()
{
    if(gLobbyData.get()==NULL)
        return;
    gLobbyData->mLobbyContainer->ShowInternetScreen();
    LobbyEvent* event=new LobbyEvent(100014);
    gLobbyData->mLobbyContainer->Internet()->BroadcastEventDown(event);
}
// Switches the lobby to the LAN screen and tells its controls they were entered
void LobbyShowLanScreen()
{
    if(gLobbyData.get()==NULL)
        return;
    gLobbyData->mLobbyContainer->ShowLanScreen();
    LobbyEvent* event=new LobbyEvent(100014);
    gLobbyData->mLobbyContainer->Lan()->BroadcastEventDown(event);
}
// Returns the lobby's root container, or NULL before the lobby exists
Container* GetLobbyRoot()
{
    return gLobbyData.get()!=NULL?gLobbyData->mLobbyContainer:SmartPtr<LobbyContainer>();
}

// ---- LobbyDispatch.cpp (merged into this unit, R6 WON lobby and network round 38)
// Lobby event dispatch: broadcast to the lobby screens, send to one component, or hand to the lobby logic
// LobbyLogicEventHook (0x7590e0, cdecl) receives the event while the caller still holds it
void LobbyLogicEventHook(ComponentEvent*);
// Broadcasts a plain lobby event of the given type to the lobby screens
void LobbyBroadcastLobbyEvent(int type,bool broadcast)
{
    if(gLobbyData.get()==NULL) return;
    SmartPtr<LobbyEvent> event = new LobbyEvent(type);
    gLobbyData->mLobbyContainer->FireBroadcastEvent(event.get(),broadcast);
}
// Sends an event straight to one component, from the lobby container by default
void LobbySendEventTo(ComponentEvent* event,Component* target)
{
    SmartPtr<ComponentEvent> eventOwner=event;
    if(gLobbyData.get()!=NULL && target!=NULL) {
        if(event->mEv.comp==0)
            event->SetComponent(gLobbyData->mLobbyContainer.get());
        event->mEv.broadcast=1;
        target->HandleComponentEvent(event);
    }
}
// Hands an event to the lobby logic, from the lobby container by default
void LobbyDispatchEvent(ComponentEvent* event)
{
    SmartPtr<ComponentEvent> eventOwner=event;
    if(gLobbyData.get()!=NULL) {
        if(event->mEv.comp==0)
            event->SetComponent(gLobbyData->mLobbyContainer.get());
        LobbyLogicEventHook(event);
    }
}
// Shows the login screen and tells it that it was opened
void LobbyShowLoginScreen()
{
    if(gLobbyData.get()==NULL) return;
    gLobbyData->mLobbyContainer->ShowLoginScreen();
    LobbyEvent* event=new LobbyEvent(100014);
    gLobbyData->mLobbyContainer->Login()->BroadcastEventDown(event);
}
// Broadcasts an event from the lobby container to the lobby screens (emitted at 0x759100)

void LobbyBroadcastEvent(ComponentEvent* event,bool sendNow)
{
    if(gLobbyData.get()!=NULL) gLobbyData->mLobbyContainer->FireBroadcastEvent(event,sendNow);
}

// ---- LobbyEventHooks.cpp (merged into this unit, R6 WON lobby and network round 38)
// Installs and removes the lobby's logic event listener and its timer

// Passes the lobby timer tick to the lobby logic
void LobbyTimerCallback(int)
{
    if(gLobbyData.get()!=NULL)
        gLobbyData->mLogicMgr.DispatchTimerEvent();
}

// Routes the lobby container's events to the lobby logic and starts the lobby timer
void LobbyInstallEventHooks()
{
    if(gLobbyData.get()==NULL)
        return;
    LobbyAddLogicListener(gLobbyData->mLobbyContainer.get());
    gLobbyData->mTimerEvent=NewUserEvent(LobbyTimerCallback,0);
    WONAPI::WindowManager::GetDefaultWindowManager()->AddTimerEvent(gLobbyData->mTimerEvent.get());
}

// Detaches the lobby logic from the lobby container, stops the timer and clears window subscriptions
void LobbyRemoveEventHooks()
{
    if(gLobbyData.get()==NULL)
        return;
    gLobbyData->mLobbyContainer->AddListener(NULL);
    WindowManager* manager=WONAPI::WindowManager::GetDefaultWindowManager();
    if(manager!=NULL) {
        manager->RemoveTimerEvent(gLobbyData->mTimerEvent.get());
        manager->ClearSubscriptions();
    }
}

// Makes a component send its events to the lobby logic
void LobbyAddLogicListener(Component* component)
{
    if(component!=NULL)
        component->AddListener(ee_won_listener_func(reinterpret_cast<void (*)(void*)>(LobbyLogicEventHook)));
}

// Hands a component event to the lobby logic
void LobbyLogicEventHook(ComponentEvent* event)
{
    if(gLobbyData.get()!=NULL)
        gLobbyData->mLogicMgr.HandleComponentEvent(event);
}

// ---- LobbyPopupSupport.cpp (merged into this unit, R6 WON lobby and network round 38)
// Opens a popup over the lobby at the given position and lets it receive lobby logic events
void LobbyOpenPopup(Component* popup,int flags,int x,int y)
{
    if(gLobbyData.get()==NULL)
        return;
    Window* window=LobbyGetRootWindow();
    if(window!=NULL) {
        LobbyAddLogicListener(popup);
        PopupParams params(popup,flags,gLobbyData->mLobbyContainer.get(),x,y);
        window->OpenPopup(params);
    }
}

// ---- WONLobbyPrvLifetime.cpp (merged into this unit, R6 WON lobby and network round 38)
// Destroys the lobby's private state: its members, the plain ones the Rust's
WONLobbyPrv::~WONLobbyPrv() { ee_won_lobbyprv_drop(this); }

// ---- LobbyErrorScreen.cpp (merged into this unit, R6 WON lobby and network round 38)
// The lobby's top container, or the "Lobby Error" dialog shown when the lobby failed to start
// the error dialog's locals (errscreen.rs builds it over these statements)
static SmartPtr<Container> sErrDialog; // (a Rust-made Dialog)
static SmartPtr<Component> sErrBackground;
static SmartPtr<Component> sErrLabel;
static GUIString sErrText;
static GUIString sErrOkText;
static SmartPtr<Component> sErrButton;
static CenterLayout* sErrVertical;
static intptr_t ErrorScreenHost(EeWonErrScreenOp inOp)
{
    typedef EeWonErrScreenOp Op;
    switch (inOp) {
    case Op::PrvExists: return gLobbyData.get() != NULL ? 1 : 0;
    case Op::PrvContainer: return (intptr_t)static_cast<Container*>(gLobbyData->mLobbyContainer.get());
    case Op::InitFailed: return gLobbyInitFailed ? 1 : 0;
    case Op::FailureExists: return gLobbyFailureDialog.get() != NULL ? 1 : 0;
    case Op::FailureGet: return (intptr_t)static_cast<Container*>(gLobbyFailureDialog.get());
    case Op::DialogNew: sErrDialog = static_cast<Container*>((Component*)ee_won_comp_made_new(EeWonMadeClass::Dialog, 0)); return 0;
    case Op::DialogNoEscape: ee_won_dlg_call(ee_won_dlg_made(sErrDialog.get()), EeWonDlgCall::SetEndOnEscape, 0, 0, 0); return 0;
    case Op::BackgroundNew: sErrBackground = WONShellNew(EeWonShellKind::MsDlgBack); return 0;
    case Op::LabelNew: sErrLabel = (Component*)ee_won_label_made_new(); return 0;
    case Op::LabelWrap: WONLabelCall(sErrLabel.get(), EeWonLabelCall::SetWrap, 1); return 0;
    case Op::LabelCenter: WONLabelCall(sErrLabel.get(), EeWonLabelCall::SetHorzAlign, HorzAlign_Center); return 0;
    case Op::LabelFit: WONLabelCall(sErrLabel.get(), EeWonLabelCall::SetAdjustHeightToFitText, 1); return 0;
    case Op::TextNew: sErrText = GUIString("Lobby Error\n\n"); return 0;
    case Op::TextAppendError: sErrText.append(gLobbyInitError); return 0;
    case Op::LabelSetText: WONLabelSetText(sErrLabel.get(), sErrText, true); return 0;
    case Op::OkTextNew: sErrOkText = GUIString("Ok"); return 0;
    case Op::ButtonNew: sErrButton = WONShellNew(EeWonShellKind::MsButton, (intptr_t)&sErrOkText); return 0;
    case Op::ButtonFlags: WONBtnCall(sErrButton.get(), EeWonBtnCall::SetButtonFlags, 0x100, 1); return 0;
    case Op::ButtonSize: sErrButton->SetSizeAtLeast(100, 0); return 0;
    case Op::ButtonFocus: sErrButton->RequestFocus(); return 0;
    case Op::LayoutBackground: sErrDialog->Fn2F6140(sErrBackground.get(), 3, sErrDialog.get(), 0, 0, 0, 0, 0); return 0;
    case Op::LayoutLabel: sErrDialog->Fn2F6140(sErrLabel.get(), 0x1001, sErrDialog.get(), 10, 0, -20, 0, 0); return 0;
    case Op::CenterButton: sErrDialog->AddChildLayout(WONNewCenterLayout(sErrDialog.get(), sErrButton.get(), true, false), 0); return 0;
    case Op::LayoutButton: sErrDialog->Fn2F6140(sErrButton.get(), 0x200, sErrLabel.get(), 0, 20, 0, 0, 0); return 0;
    case Op::VerticalNew: sErrVertical = WONNewCenterLayout(sErrDialog.get(), sErrLabel.get(), false, true); return 0;
    case Op::VerticalAdd: sErrVertical->Add(sErrButton.get()); return 0;
    case Op::VerticalLayout: sErrDialog->AddChildLayout(sErrVertical, 0); return 0;
    case Op::AddBackground: sErrDialog->AddChild(sErrBackground.get()); return 0;
    case Op::AddLabel: sErrDialog->AddChild(sErrLabel.get()); return 0;
    case Op::AddButton: sErrDialog->AddChild(sErrButton.get()); return 0;
    case Op::FailureSet: gLobbyFailureDialog = sErrDialog; return 0;
    case Op::ButtonDrop: sErrButton = NULL; return 0;
    case Op::OkTextDrop: sErrOkText = GUIString(); return 0;
    case Op::TextDrop: sErrText = GUIString(); return 0;
    case Op::LabelDrop: sErrLabel = NULL; return 0;
    case Op::BackgroundDrop: sErrBackground = NULL; return 0;
    case Op::DialogDrop: sErrDialog = NULL; return 0;
    }
    return 0;
}
// Returns the lobby container; after a failed start builds once and returns a dialog showing the error and Ok (the
// choices and the order are ee_won_lobby errscreen.rs's, R6 WON lobby and network round 35)
Container* LobbyGetContainer() { return reinterpret_cast<Container*>(ee_won_lobby_error_container(ErrorScreenHost)); }

// ---- LobbyRunState.cpp (merged into this unit, R6 WON lobby and network round 38)
// Running the lobby: start, modal message loop, exit status, suspend and resume (their bodies are Rust:
// ee_won_lobby lobbyrun.rs, R6 WON round 32)
void LobbyNetSuspend(); // calls the network logic's virtual at +0x44
void LobbyNetResume(); // calls the network logic's virtual at +0x48

// the functions' statements (lobbyrun.rs composes them, R6 WON round 32)
static intptr_t RunHost(EeWonRunOp inOp, intptr_t a)
{
    typedef EeWonRunOp Op;
    switch (inOp) {
    case Op::InitFailedWithDialog: return gLobbyInitFailed && gLobbyFailureDialog.get() != NULL;
    case Op::FailureWindow: return (intptr_t)gLobbyFailureDialog->GetRootWindow();
    case Op::WindowVisible: return reinterpret_cast<Window*>(a)->PlatformIsVisible() ? 1 : 0;
    case Op::WindowRunFailureDialog: reinterpret_cast<Window*>(a)->RunDialog(gLobbyFailureDialog.get()); return 0;
    case Op::HasData: return gLobbyData.get() != NULL;
    case Op::LobbyWindow: return (intptr_t)GetLobbyWindow();
    case Op::MessageLoop: reinterpret_cast<WindowManager*>(a)->MessageLoop(); return 0;
    case Op::ExitMessageLoop: reinterpret_cast<WindowManager*>(a)->ExitMessageLoop(); return 0;
    case Op::BroadcastLobbyEvent: LobbyBroadcastLobbyEvent((int)a, true); return 0;
    case Op::NetSuspend: LobbyNetSuspend(); return 0;
    case Op::MusicOn: return LobbyGetLobbyMusic() ? 1 : 0;
    case Op::NetResume: LobbyNetResume(); return 0;
    case Op::InitLogicInit: gLobbyData->mInitLogic->Call(EeWonLogicCall::InitInit); return 0;
    }
    return 0;
}

void LobbyExit(int status) { ee_won_lobbyrun_call(RunHost, EeWonRunCall::Exit, status); }
// LobbyRun, LobbySuspend, LobbyResume and LobbyStart are the glue's calls (ee_game won_glue.rs over lobbyrun.rs
// game_run and this host: R6 WON lobby and network round 45)
[[maybe_unused]] static const bool sRunHost = (ee_won_lobbyrun_register(RunHost), true);

// ---- LobbyLogicMgr.cpp (merged into this unit, R6 WON lobby and network round 38)
// The lobby's logic manager: one list of logic objects that it initializes, kills and passes events to (the list and
// every method are ee_won_lobby logicmgr.rs's since R6 WON lobby and network round 35; this is its host)
// the manager's host (logicmgr.rs): one statement each on a logic or an event; a logic's virtual runs under WonGuard
static intptr_t LogicMgrHost(EeWonLogicMgrOp inOp, intptr_t a, intptr_t b)
{
    typedef EeWonLogicMgrOp Op;
    LobbyLogic* aLogic = reinterpret_cast<LobbyLogic*>(a);
    ComponentEvent* aClick = reinterpret_cast<ComponentEvent*>(a);
    switch (inOp) {
    case Op::InitComponent: return WON_GUARDED_V(aLogic->InitComponent(reinterpret_cast<ComponentConfig*>(b)));
    case Op::Kill: return WON_GUARDED_V(aLogic->Kill());
    case Op::HandleControlEvent: return WON_GUARDED_V(aLogic->HandleControlEvent((int)b));
    case Op::HandleComponentEvent: return WON_GUARDED_V(aLogic->HandleComponentEvent(reinterpret_cast<ComponentEvent*>(b)));
    case Op::Reset: return WON_GUARDED_V(aLogic->Reset());
    case Op::ClickItem: return aClick->mEv.item;
    case Op::ClickButton: return aClick->mEv.button;
    // (a list item's class is its kind: a Rust-made item has no vtable, R6 WON GUI round 46)
    case Op::IsMenuItem: return a != 0 && reinterpret_cast<EeWonListItemRec*>(a + EE_WON_LIST_ITEM_AT)->mKind == EeWonListItemKind::Menu ? 1 : 0;
    case Op::MenuId: return reinterpret_cast<EeWonMenuItemRec*>(a + EE_WON_MENU_ITEM_AT)->mMenuId;
    case Op::ControlId: return reinterpret_cast<ComponentEvent*>(a)->GetControlId();
    }
    return 0;
}

// The constructor (0x766b30) only builds the empty logic list; the class has no vtable (0xc bytes)
LobbyLogicMgr::LobbyLogicMgr() : mRust(ee_won_logicmgr_new(LogicMgrHost)) {}
LobbyLogicMgr::~LobbyLogicMgr() { ee_won_logicmgr_free(this->mRust); }
// Turns left clicks on menu items and button presses into control events; passes other events to the logics
void LobbyLogicMgr::HandleComponentEvent(ComponentEvent* e) { this->Call(EeWonLogicMgrCall::HandleComponentEvent, (intptr_t)e, e->mEv.kind); }

// ---- LobbyContainer.cpp (merged into this unit, R6 WON lobby/net round 40)
// The lobby's top container: switches between the login, Internet and LAN screens (lobbyscreens.rs: the screens and
// the methods; these are its statements)
static const char kLobbyContainerFile[] = "C:\\EEX\\Empire Earth\\WONAPI\\WONLobby\\LobbyContainer.cpp"; // its __FILE__
template<class T> static intptr_t HeldScreen(ComponentConfig* inConfig, const char* inName, int inLine)
{
    SmartPtr<T> aScreen;
    SafeGetComponent(inConfig, aScreen, inName, kLobbyContainerFile, inLine);
    if (aScreen.get() != NULL) aScreen->AddRef();
    return (intptr_t)static_cast<Component*>(aScreen.get());
}
// the login screen (a control of its kind), held
static intptr_t HeldLogin(ComponentConfig* inConfig)
{
    Component* aScreen = LobbyCtlFind(inConfig, EeWonLobbyCtlKind::LoginScreen, "LoginScreen", kLobbyContainerFile, 37);
    if (aScreen != NULL) aScreen->AddRef();
    return (intptr_t)aScreen;
}
// a screen lobbyscreens.rs holds (as its Component*)
static Component* Scr(intptr_t a) { return reinterpret_cast<Component*>(a); }
static intptr_t ScreensHost(void* inContainer, EeWonLobbyScreensOp inOp, intptr_t a, intptr_t b)
{
    typedef EeWonLobbyScreensOp Op;
    LobbyContainer* c = static_cast<LobbyContainer*>(inContainer);
    ComponentConfig* aConfig = reinterpret_cast<ComponentConfig*>(a);
    switch (inOp) {
    case Op::GetLogin: return WON_GUARDED(HeldLogin(aConfig));
    case Op::GetRoot: return WON_GUARDED(HeldScreen<RootScreen>(aConfig, b ? "LanScreen" : "InternetScreen", b ? 39 : 38));
    case Op::AddScreen: c->AddScreen(Scr(a)); return 0;
    case Op::ShowScreen: c->ShowScreen(Scr(a), true); return 0;
    case Op::CurScreen: return (intptr_t)c->mCurScreen;
    case Op::ShowMotd: LobbyCtlCall(Scr(a), EeWonLobbyCtlCall::Page, 0); return 0;
    case Op::OnLanTab: return static_cast<RootScreen*>(Scr(a))->OnLanTab() ? 1 : 0;
    case Op::OnDirectConnectTab: return static_cast<RootScreen*>(Scr(a))->OnDirectConnectTab() ? 1 : 0;
    }
    return 0;
}
intptr_t LobbyContainer::SC(EeWonLobbyScreensCall inCall, intptr_t a) { return WonRethrow(ee_won_lobbyscreens_call(this, ScreensHost, inCall, a)); }
Component* LobbyContainer::Login() { return Scr(this->SC(EeWonLobbyScreensCall::Screen, 0)); }
RootScreen* LobbyContainer::Internet() { return static_cast<RootScreen*>(Scr(this->SC(EeWonLobbyScreensCall::Screen, 1))); }
RootScreen* LobbyContainer::Lan() { return static_cast<RootScreen*>(Scr(this->SC(EeWonLobbyScreensCall::Screen, 2))); }
// Finds and adds the login, Internet and LAN screens and shows the login one
void LobbyContainer::InitComponent(ComponentInit& inInit)
{
    if(inInit.mType==2) this->SC(EeWonLobbyScreensCall::Init, (intptr_t)static_cast<ComponentConfigInit&>(inInit).mConfig);
}

// ---- LobbyConfig.cpp (merged into this unit, R6 WON lobby/net round 40)
// The lobby's configuration: its values, its LOBBYDEFINE lines and its checks are the Rust record's (lobbyconf.rs);
// these are ConfigObject's hooks over it
std::string LobbyConfig::mDefaultFileName("WONLobby.cfg");
LobbyConfig::LobbyConfig() : mConf(ee_won_lobbyconf_new(this->mObj)) {}
LobbyConfig::~LobbyConfig() { ee_won_lobbyconf_free(this->mConf); }
bool LobbyConfig::HandleValueInstruction(ConfigParser* p, const std::string& k, StringParser& v)
{ CfgExc x; return Ret(ee_won_lobbyconf_handle_value(this->mConf, this->mObj, p, B(k), k.length(), (EeWonCfgStringParser*)&v, &x), x); }
bool LobbyConfig::PostParse(ConfigParser* p) { return ee_won_lobbyconf_post_parse(this->mConf, p->Obj()); }

// ---- LobbyAuthContextAccess.cpp (merged into this unit, R6 WON lobby/net round 40)
// Returns the login context; with CRC checks on, first gives it the files to hash for the community (once)
AuthContext* GetLobbyAuthContext()
{
    if(gLobbyData.get()==NULL)
        return NULL;
    if(ee_won_lobbyconf_num(ee_won_lobbyconf_current(),EeWonLobbyConfNum::CrcCheck)) // the files once (lobbyprv.rs: the list, or the running executable)
        ee_won_lobbyprv_hash_login(ee_won_authctx_login(gLobbyData->mAuthContext->Core()), gLobbyData->mLoginCommunity.data(),
                                   sizeof(wchar_t), gLobbyData->mLoginCommunity.size());
    return gLobbyData->mAuthContext.get();
}
}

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
static const uint8_t* B(const std::string& inText) { return reinterpret_cast<const uint8_t*>(inText.data()); }
// the terms-of-use document of an owner written to its file (ee_won flow.rs: true unless the write failed)
static bool InitSaveTOU(const std::string& inPath, const std::string& inDocument)
{ return ee_won_init_save_tou(inPath.c_str(), B(inDocument), inDocument.size()); }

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
    case O::SysTouModifyTime: return (intptr_t)WONFile(LobbyGetSysTOUPath()).GetModifyTime();
    case O::GameTouModifyTime: return (intptr_t)WONFile(LobbyGetGameTOUPath()).GetModifyTime();
    case O::BindUdp: LobbyBindUDPPort(); return 0;
    // the three controls the login screen disables while it initialises
    case O::EnableLogin: { static const int32_t k[] = {200001, 200002, 200003, 0}; reinterpret_cast<Container*>(a)->EnableControlsById(k, b != 0); } return 0;
    case O::LobbyMusic: return LobbyGetLobbyMusic();
    case O::RememberHostAddress: IPAddr().SetRememberHostString(true); return 0;
    case O::ResetRoomDir: LobbyResetRoomDirServers(); return 0;
    case O::PromotionDecode: return Held(Window::GetDefaultWindow()->DecodeImage(WonHostBytes(R(a), EE_WON_HTTPGET_LOCAL_PATH).c_str()));
    case O::PromotionBroadcast: LobbyBroadcastEvent(SetCrossPromotionEvent(reinterpret_cast<NativeImage*>(a), aLogic->mText), true); return 0;
    case O::SetPromotionLink: aLogic->mText.assign(reinterpret_cast<const char*>(a), (size_t)b); return 0;
    case O::SaveTOU: return InitSaveTOU(b == HTTPDocOwner_Sys ? LobbyGetSysTOUPath() : LobbyGetGameTOUPath(), WonHostBytes(R(a), EE_WON_HTTPDOC_DOCUMENT, b));
    case O::BroadcastDocument: LobbyBroadcastEvent(GotHTTPDocumentEvent(R(a)), true); return 0;
    case O::BroadcastNoPromotion: LobbyBroadcastEvent(SetCrossPromotionEvent(NULL, std::string("")), true); return 0;
    case O::FirewallSocketNew: aLogic->mSlot[kInitFirewallSocket] = WonRc(ee_won_netmade_socket(0)); return 0;
    case O::ShowInternet: LobbyShowInternetScreen(); return 0;
    case O::SetAdapter: LobbySetNetworkAdapter((unsigned long)(uint32_t)LobbyDlgCall(aLogic->mDialog[kInitAdapter].get(), EeWonLobbyDlgCall::SelectedAddress)); return 0;
    default: return 0;
    }
}

// The start-up logic's Rust object over the shell, with its own HTTP session (the shell's virtuals and its
// dialog's lookup: logicshell.rs)
void* InitLogicMake(RustLogic* inSelf)
{
    return (inSelf->mSlot[kInitSession] = HttpSessionNew(), ee_won_logic_new(EeWonLogicKind::Init, inSelf, InitHost));
}
}

// ---- LobbyPersistentData.cpp (merged here in R6 WON lobby and network round 41): the saved settings' handle (the
// class and every Lobby* function over it are persistobj.rs's object since R6 WONLobby round 15) and the object's
// host: the friends (LobbyFriend shells), the resource strings and the click sound (the config's LAN-number switch
// and the clock are answered in Rust in the game)
namespace WONAPI {
static intptr_t PersistHost(void*, EeWonPersistOp inOp, intptr_t a, intptr_t b, intptr_t c)
{
    switch (inOp) {
    case EeWonPersistOp::FriendNew: {
        LobbyFriend* aFriend = new LobbyFriend(LobbyPersistString(reinterpret_cast<const uint32_t*>(a), (size_t)b),
                                               (unsigned long)c);
        aFriend->AddRef();
        return (intptr_t)aFriend;
    }
    case EeWonPersistOp::FriendRef:
        if (b) reinterpret_cast<LobbyFriend*>(a)->AddRef();
        else reinterpret_cast<LobbyFriend*>(a)->Release();
        return 0;
    case EeWonPersistOp::FriendName: {
        // the friend's own text (GetName returns a copy sharing it)
        GUIStringData* aName = (GUIStringData*)reinterpret_cast<LobbyFriend*>(a)->MGet(LobbyMF::FriendName);
        *reinterpret_cast<size_t*>(b) = aName->mLength;
        return (intptr_t)aName->mText;
    }
    // the click sound is used without a null check, as the original did
    default: return 0;
    }
}

// Creates the lobby's saved settings with default options and a password key bound to this machine (the lobby's
// function given first: the object answers the game's ops from the start)
LobbyPersistentData::LobbyPersistentData()
{
    int32_t aKey[2] = {0x22fa655f, (int32_t)ee_won_cdkey_machine_id(NULL)}; // two little-endian longs (AppendLong)
    EeWonPersistHost aHost = {NULL, PersistHost};
    ee_won_persist_set_lobby(LobbyPersist);
    this->mRust = ee_won_persist_new(aHost, sizeof(wchar_t), reinterpret_cast<const uint8_t*>(aKey), sizeof(aKey));
}

EeWonPersist* LobbyPersist()
{
    return gLobbyData.get() != NULL && gLobbyData->mPersistentData.get() != NULL ? gLobbyData->mPersistentData->mRust : NULL;
}
}

// ---- RootScreen.cpp (merged here in R6 WON lobby and network round 41): the lobby's root screen, the tab control
// (lobby or LAN and direct connect, game, help, news) and the lower bar. Its bodies are Rust (rootscreen.rs, R6 WON
// round 32; its scalar members the record mFields since round 41): each method one forward, each statement one case
// of RootHost.
namespace WONAPI {

typedef EeWonRootScreenOp RO;
typedef EeWonRootScreenCall RC;

static const char kRootScreenFile[] = "C:\\EEX\\Empire Earth\\WONAPI\\WONLobby\\RootScreen.cpp"; // its __FILE__
// InitComponent's local tab and the SWAT resize's window and rectangles (the original's locals)
static SmartPtr<Container> sRootTab;
static WONRectangle sRootWindowRect;
static WONRectangle sRootClientRect;
static Window* sRootWindow;

// the lower bar's parts (the ops on them are rootscreen.rs's in the game, read at these offsets)
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Winvalid-offsetof"
static_assert(offsetof(RootScreen, mLowerLayoutPoint) == 136 && offsetof(RootScreen, mBackButton) == 176, "rootscreen.rs ROOT_PARTS_AT");
#pragma clang diagnostic pop

static intptr_t RootHost(void* inScreen, EeWonRootScreenOp inOp, intptr_t a, intptr_t b, intptr_t c)
{
    RootScreen* s = static_cast<RootScreen*>(inScreen);
    ComponentConfig* aConfig = reinterpret_cast<ComponentConfig*>(a);
    switch (inOp) {
    case RO::TabCurId: return (int)WONTabCall(s->mTabCtrl.get(), EeWonTabCall::GetField, (intptr_t)EeWonTabField::CurTabId);
    case RO::TabEnable: WONTabCall(s->mTabCtrl.get(), EeWonTabCall::EnableTab, (int)a, b != 0); return 0;
    case RO::TabSetCur: WONTabCall(s->mTabCtrl.get(), EeWonTabCall::SetCurTab, (int)a, true); return 0;
    case RO::TabSetCurByPref: WONTabCall(s->mTabCtrl.get(), EeWonTabCall::SetCurTabByName, (intptr_t)&(const GUIString&)LobbyGetTabSelect(), true); return 0;
    case RO::TabIdOfFound: return (int)WONTabCall(s->mTabCtrl.get(), EeWonTabCall::GetTabIdForContainer, (intptr_t)static_cast<Component*>(sRootTab.get()));
    case RO::TabFoundClear: sRootTab = NULL; return 0;
    case RO::BaseSizeChanged: s->BaseCall(EeWonCompCall::SizeChanged); return 0;
    case RO::BaseEvent: s->BaseCall(EeWonCompCall::HandleEvent, a); return 0;
    case RO::EventFromTabs: return reinterpret_cast<ComponentEvent*>(a)->GetComponent() == s->mTabCtrl.get();
    case RO::GameMatches: return reinterpret_cast<LobbyGame*>(a)->MatchesRoomSpec((int)b) ? 1 : 0;
    case RO::CrossPromotion: return LobbyGetCrossPromotion() ? 1 : 0;
    case RO::SaveUserPrefs: LobbySaveUserPrefs(false); return 0;
    case RO::HelpReset: LobbyCtlCall(s->mHelpTab.get(), EeWonLobbyCtlCall::ResetBrowser); return 0;
    case RO::NewsExists: return s->mNewsTab.get() != NULL;
    case RO::NewsReset: LobbyCtlCall(s->mNewsTab.get(), EeWonLobbyCtlCall::ResetBrowser); return 0;
    case RO::InitType: return reinterpret_cast<ComponentInit*>(a)->mType;
    case RO::InitConfig: return (intptr_t) static_cast<ComponentConfigInit*>(reinterpret_cast<ComponentInit*>(a))->mConfig;
    case RO::ConfigHasSwat: return aConfig->Fn386860("SWATUJDEF") != NULL;
    case RO::FindTabCtrl: SafeGetMade(aConfig, s->mTabCtrl, EeWonMadeClass::TabCtrl, "TabCtrl", kRootScreenFile, 79); return 0;
    case RO::FindLowerLayoutPoint: SafeGetComponent(aConfig, s->mLowerLayoutPoint, "LowerLayoutPoint", kRootScreenFile, 80); return 0;
    case RO::FindLowerDivider: SafeGetShell(aConfig, s->mLowerDivider, EeWonShellKind::MsSeperator, "LowerDivider", kRootScreenFile, 81); return 0;
    case RO::FindSierraLogo: SafeGetComponent(aConfig, s->mSierraLogo, "SierraLogo", kRootScreenFile, 82); return 0;
    case RO::FindLowerBanner: SafeGetComponent(aConfig, s->mLowerBanner, "LowerBanner", kRootScreenFile, 83); return 0;
    case RO::FindLowerBannerFrame: SafeGetMade(aConfig, s->mLowerBannerFrame, EeWonMadeClass::Rectangle3D, "LowerBannerFrame", kRootScreenFile, 84); return 0;
    case RO::FindBackButton: SafeGetComponent(aConfig, s->mBackButton, "BackButton", kRootScreenFile, 85); return 0;
    case RO::FindHelpTab: s->mHelpTab = LobbyCtlFind(aConfig, EeWonLobbyCtlKind::Browser, "HelpTab", kRootScreenFile, 86); return 0;
    case RO::FindGameTab: SafeGetComponent(aConfig, sRootTab, "GameTab", kRootScreenFile, 89); return 0;
    case RO::FindNewsTab: s->mNewsTab = LobbyCtlFind(aConfig, EeWonLobbyCtlKind::Browser, "NewsTab", kRootScreenFile, 95); return 0;
    case RO::FindLobbyTab: SafeGetComponent(aConfig, sRootTab, "LobbyTab", kRootScreenFile, 96); return 0;
    case RO::FindLanTab: SafeGetComponent(aConfig, sRootTab, "LanTab", kRootScreenFile, 101); return 0;
    case RO::FindDirectConnectTab: SafeGetComponent(aConfig, sRootTab, "DirectConnectTab", kRootScreenFile, 102); return 0;
    case RO::BroadcastRoomSpec: s->BroadcastEventDown(SetRoomSpecFlagsEvent((int)a)); return 0;
    case RO::Subscribe: s->SubscribeToBroadcast(1); return 0;
    case RO::WindowGet: sRootWindow = s->GetRoot(); return 0;
    case RO::WindowRectGet: sRootWindow->GetRect(sRootWindowRect, false); return 0;
    case RO::ClientRectGet: sRootWindow->GetRect(sRootClientRect, true); return 0;
    case RO::WindowHeight: return sRootWindowRect.height;
    case RO::ClientHeight: return sRootClientRect.height;
    case RO::WindowSetHeight: sRootWindow->SetPosSize(sRootWindowRect.x, sRootWindowRect.y, sRootWindowRect.width, (int)a); return 0;
    }
    return 0;
}

static intptr_t RootCall(RootScreen* s, EeWonRootScreenCall inCall, intptr_t a = 0, intptr_t b = 0) { return ee_won_rootscreen_game_call(s, &s->mFields, RootHost, inCall, a, b); }

void RootScreen::EnterGameTab(bool enter) { RootCall(this, RC::EnterGameTab, enter); }
void RootScreen::ShowLobbyTab() { RootCall(this, RC::ShowLobbyTab); }
void RootScreen::Virtual08() { RootCall(this, RC::SizeChanged); }
void RootScreen::HandleComponentEvent(ComponentEvent* inEvent) { RootCall(this, RC::Event, (intptr_t)inEvent, inEvent->mEv.kind); }
RootScreen::RootScreen(bool inIsLan) { RootCall(this, RC::Construct, inIsLan); }
RootScreen::~RootScreen() {}
bool RootScreen::OnDirectConnectTab() { return RootCall(this, RC::OnDirectConnectTab) != 0; }
bool RootScreen::OnLanTab() { return RootCall(this, RC::OnLanTab) != 0; }
void RootScreen::InitComponent(ComponentInit& inInit) { RootCall(this, RC::InitComponent, (intptr_t)&inInit); }

}

// ---- LobbyStagingSupport.cpp (merged here in R6 WON lobby and network round 41): the lobby's global staging and
// network entry points, forwards to the staging logic or the current game type's network logic (LAN or Internet)
namespace WONAPI {
// the network entry points' statements (netdisp.rs composes them, R6 WON round 32)
static intptr_t NetHost(EeWonNetDispOp inOp, intptr_t a, intptr_t b, intptr_t c)
{
    typedef EeWonNetDispOp Op;
    NetLogic* logic = reinterpret_cast<NetLogic*>(a);
    switch (inOp) {
    case Op::HasData: return gLobbyData.get() != NULL;
    case Op::LanLogic: return (intptr_t) static_cast<NetLogic*>(gLobbyData->mLanLogic.get());
    case Op::RoutingLogic: return (intptr_t) static_cast<NetLogic*>(gLobbyData->mRoutingLogic.get());
    case Op::CurGameType: return (intptr_t)gLobbyData->mCurGameType;
    case Op::SetCurGameType: gLobbyData->mCurGameType = static_cast<LobbyGameType>(a); return 0;
    case Op::HostGame: return logic->HostGame(reinterpret_cast<LobbyGame*>(b)) ? 1 : 0;
    case Op::JoinGame: return logic->JoinGame(reinterpret_cast<LobbyGame*>(b)) ? 1 : 0;
    case Op::MyClient: return (intptr_t)logic->GetMyClient();
    case Op::OnInternetScreen: return LobbyOnInternetScreen() ? 1 : 0;
    case Op::OnLanScreen: return LobbyOnLanScreen() ? 1 : 0;
    case Op::RoutingLogout: gLobbyData->mRoutingLogic->Logout(); return 0;
    case Op::LanLogout: gLobbyData->mLanLogic->Logout(); return 0;
    case Op::AdvertiseGame: logic->AdvertiseGame(reinterpret_cast<LobbyGame*>(b)); return 0;
    case Op::SendToCaptain: logic->SendToCaptain(reinterpret_cast<const ByteBuffer*>(b)); return 0;
    case Op::BroadcastToGame: logic->BroadcastToGame(reinterpret_cast<const ByteBuffer*>(b)); return 0;
    case Op::SendToClient: logic->SendToClient(reinterpret_cast<LobbyClient*>(b), reinterpret_cast<const ByteBuffer*>(c)); return 0;
    case Op::RemoveGameAdvertisement: logic->RemoveGameAdvertisement(reinterpret_cast<LobbyGame*>(b)); return 0;
    case Op::LeaveGame: logic->LeaveGame(reinterpret_cast<LobbyGame*>(b)); return 0;
    case Op::KickClient: logic->KickClient(reinterpret_cast<LobbyClient*>(b), c != 0); return 0;
    case Op::SetGameInProgress: logic->SetGameInProgress(b != 0); return 0;
    case Op::Suspend: logic->Suspend(); return 0;
    case Op::Resume: logic->Resume(); return 0;
    }
    return 0;
}
// the logics' net ops are answered in Rust over the host (lobbyops.rs, R6 WON lobby and network round 41)
static const bool sNetHostSet = (ee_won_netdisp_set_host(NetHost), true);
// Returns our own client on the current network, or NULL
LobbyClient* LobbyGetNetMyClient() { return (LobbyClient*)ee_won_netdisp_call(NetHost, EeWonNetDispCall::MyClient, 0, 0); }
// Sets the port the lobby uses
void LobbySetLobbyPort(unsigned short port) { ee_won_lobbyprv_set(EeWonLobbyPrvField::LobbyPort, port); }
// Passes a game room message from a client to the staging logic
void LobbyHandleStagingMessage(const ByteBuffer* data,LobbyClient* client) { if(gLobbyData.get()!=NULL && data!=NULL) StagingHandleBytes(gLobbyData->mStagingLogic.get(), ReadBuffer(data->data(), data->length()), client); }
// Passes a game room message being read from a client to the staging logic
void LobbyHandleStagingReadBuffer(ReadBuffer& data,LobbyClient* client) { if(gLobbyData.get()!=NULL) StagingHandleMessage(gLobbyData->mStagingLogic.get(), data, client); }
}

namespace WONAPI {
// Sends a game room message to the host
void LobbySendToCaptain(const ByteBuffer* message)
{
    if(gLobbyData.get()!=NULL) gLobbyData->mStagingLogic->CallMessage(EeWonStagingCall::SendToCaptain, message, NULL);
}
// Host: sends a game room message to everyone in the game
void LobbyBroadcastToGame(const ByteBuffer* message)
{
    if(gLobbyData.get()!=NULL) gLobbyData->mStagingLogic->CallMessage(EeWonStagingCall::BroadcastToGame, message, NULL);
}
// Host: sends a game room message to one client
void LobbySendToClient(LobbyClient* client,const ByteBuffer* message)
{
    if(gLobbyData.get()!=NULL) gLobbyData->mStagingLogic->CallMessage(EeWonStagingCall::SendToClient, message, client);
}
}

namespace WONAPI {
// (SDK LobbyStaging::GetMyPlayer)
// Returns our own player in the current game, or NULL
LobbyPlayer* GetMyLobbyPlayer() { return (LobbyPlayer*)ee_won_netdisp_call(NetHost, EeWonNetDispCall::MyPlayer, 0, 0); }
// (SDK LobbyStagingPrv network dispatch)
// Sends a message to the host over the current network
void LobbyNetSendToCaptain(const ByteBuffer* message) { ee_won_netdisp_call(NetHost, EeWonNetDispCall::SendToCaptain, (intptr_t)message, 0); }
// Sends a message to everyone in the game over the current network
void LobbyNetBroadcastToGame(const ByteBuffer* message) { ee_won_netdisp_call(NetHost, EeWonNetDispCall::BroadcastToGame, (intptr_t)message, 0); }
// Sends a message to one client over the current network
void LobbyNetSendToClient(LobbyClient* client,const ByteBuffer* message) { ee_won_netdisp_call(NetHost, EeWonNetDispCall::SendToClient, (intptr_t)client, (intptr_t)message); }
// Suspends the current network logic
void LobbyNetSuspend() { ee_won_netdisp_call(NetHost, EeWonNetDispCall::Suspend, 0, 0); }
// Resumes the current network logic
void LobbyNetResume() { ee_won_netdisp_call(NetHost, EeWonNetDispCall::Resume, 0, 0); }

// ---- LobbyServiceSupport.cpp (merged here in R6 WON lobby and network round 41; the forwards the game's Rust
// layers answer are gone): a WON status's text, the dialog logic's boxes, the lobby's members
// Shows an error dialog (the status box, no cancel) describing the given WON status
void LobbyDoErrorDialog(const GUIString& title,WONStatus status)
{
    if(gLobbyData.get()!=NULL) { GUIString aText=GetWONStatusString(status); gLobbyData->mDialogLogic->Call(EeWonDlgLogicCall::ShowStatus, (intptr_t)&title, (intptr_t)&aText, false); }
}
// Plays the lobby sound unless the lobby is missing or suspended
void LobbyPlaySound(Sound* sound) { if(gLobbyData.get()!=NULL && !LobbyIsSuspended() && sound!=NULL) ee_won_sound_call((EeWonSound*)sound, EeWonSoundCall::Play, 0); }
// (SDK LobbyMisc::IsCDKeyValid) whether the player's CD key is valid
bool LobbyIsCDKeyValid() { return gLobbyData.get()!=NULL?gLobbyData->mCDKey.IsValid():false; }
// The system and game terms-of-use files' paths, or an empty string without a lobby (SDK LobbyMisc::Get*TOUPath)
static const std::string& GetEmptyStr() { static const std::string anEmpty; return anEmpty; }
const std::string& LobbyGetSysTOUPath() { return gLobbyData.get()!=NULL?gLobbyData->mSysTOUPath:GetEmptyStr(); }
const std::string& LobbyGetGameTOUPath() { return gLobbyData.get()!=NULL?gLobbyData->mGameTOUPath:GetEmptyStr(); }
// (SDK LobbyDialog::DoDialog) Shows the dialog modally and returns its result; -1 without a lobby
int LobbyDoDialog(Component* inDialog) { return gLobbyData.get()!=NULL ? (int)gLobbyData->mDialogLogic->Call(EeWonDlgLogicCall::DoDialog, (intptr_t)inDialog) : -1; }
// (SDK LobbyDialog::DoErrorDialog) Shows an error dialog with the given title and text
void LobbyMessageBox(const GUIString& inTitle,const GUIString& inText)
{
    if(gLobbyData.get()!=NULL) gLobbyData->mDialogLogic->Call(EeWonDlgLogicCall::ShowError, (intptr_t)&inTitle, (intptr_t)&inText);
}
// (SDK LobbyDialog::DoYesNoDialog) Shows a Yes/No dialog and returns the button pressed; 100002 (cancel) without a lobby
int LobbyMessageBoxYesNo(const GUIString& inTitle,const GUIString& inText,bool inWarningSound)
{
    return gLobbyData.get()!=NULL ? (int)gLobbyData->mDialogLogic->Call(EeWonDlgLogicCall::ShowYesNo, (intptr_t)&inTitle, (intptr_t)&inText, inWarningSound) : 100002;
}
}

// ---- LobbyLogicHost.cpp (merged here in WON lobby/net 44): LobbyLogic and RustLogic, the shell of the logic
// modules that are Rust objects (logicshell.rs routes its calls), and each kind's maker and host: the one table of
// ops each Rust object calls out with, each op a run of the original's C++ statements on a C++ object with no
// decision between them. StagingLogic.cpp, AccountLogic.cpp, DialogLogic.cpp, LobbyLogic.cpp, PingLogic.cpp,
// RoutingLogic.cpp and LanLogicHost.cpp (LanLogic's shell, LobbyLanSocket and the Lan ops) were merged into it.
// ---- LobbyLogic.cpp: RustLogic, the shell (and the base: runs network ops, tracked so they can be killed)

namespace WONAPI {
void RustLogic::Kill()
{
    this->mKilled = true;
    ee_won_op_tracker_kill_all(this->mTracker.p);
    this->KillHook();
}

// The shell's completions, tracker and slots for the Rust that runs the kinds' ops (logicshell.rs EeWonLogicShellCpp)
// ShellCompletion::Run (the completion is Rust-made: logicshell.rs completion, R6 WON round 52)
static bool ShellUntrack(void* inLogic, void* inOp) { return static_cast<RustLogic*>(inLogic)->RemoveTrackedOp(static_cast<AsyncOp*>(inOp)); }
static void ShellDone(void* inLogic, EeWonLogicShellDone inDone, int32_t inCode, bool inTracked, void* inOp)
{
    RustLogic* l = static_cast<RustLogic*>(inLogic);
    ee_won_logicshell_done(l->mKind, l->mRust, inDone, inCode, inOp, l->mKilled, inTracked, &ShellUntrack, l);
}
static EeWonOpTracker* ShellTracker(void* inLogic) { return static_cast<RustLogic*>(inLogic)->mTracker.p; }
static void* ShellSlot(void* inLogic, int32_t inSlot) { return static_cast<RustLogic*>(inLogic)->mSlot[inSlot].get(); }
static void* ShellDialog(void* inLogic, int32_t inSlot, void** outCpp)
{ Component* d = static_cast<RustLogic*>(inLogic)->mDialog[inSlot].get(); *outCpp = d; return ee_won_lobbydlg_of(d); }
static void ShellSetSlot(void* inLogic, int32_t inSlot, void* inObj) { static_cast<RustLogic*>(inLogic)->mSlot[inSlot] = static_cast<RefCount*>(inObj); }
static const EeWonLogicShellCpp kShellCpp = {ShellDone, ShellTracker, ShellSlot, ShellDialog, ShellSetSlot};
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
    case O::HandleStaging: { ByteBufferPtr aData; ee_won_routeop_data(RtOp(a), WonByteBufferSink, &aData); LobbyHandleStagingMessage(aData.get(), C(b)); return 0; }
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
    case O::RSetText: { std::wstring aText = TX(c); ee_won_routeop_set_text_wide(RtOp(a), (int)b, aText.data(), sizeof(wchar_t), aText.length()); return 0; }
    // (ConnAdvertise, the summary's CreateDataObject, is logicshell.rs's: R6 WON lobby and network round 42)
    // ---- the parser, the events, the dialogs
    case O::EventFindServer: return (intptr_t)L->Slot<LobbyServerList>(kRoutingServerList)->FindServer(LobbyEvtAddr(E(a), LobbyEvtField::Address));
    case O::EventAddressIs: return S(b)->GetAddress() == LobbyEvtAddr(reinterpret_cast<ComponentEvent*>(a), LobbyEvtField::Address);
    case O::GameNameIsEvent: return GM(a)->GetName() == LobbyEvtText(reinterpret_cast<ComponentEvent*>(b), LobbyEvtField::RoomName);
    case O::DialogNum: return a == 3 && L->mDialog[kRoutingRoom]->GetParent() != NULL; // 1, 2: logicshell.rs's
    case O::RoomDialogEnd: GetLobbyWindow()->EndDialog(-1, NULL, L->mDialog[kRoutingRoom].get()); return 0;
    case O::BadUserIds: {
        std::list<unsigned long> ids;
        LobbyDlgCall(L->mDialog[kRoutingBadUser].get(), EeWonLobbyDlgCall::GetIds, (intptr_t)&ids);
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
                                           GUIString(RtText(d, EE_WON_RTT_COMMENT)), false));
        return 0;
    case O::EvInvitationSent:
        Broadcast(GroupInvitationEvent(4, G(a)->GetName(), G(a)->GetId(), C(b), c != 0, TX(d), true));
        return 0;
    case O::EvJoinAttempt:
        Broadcast(GroupJoinAttemptEvent(6, C(a), GUIString(RtText(b, EE_WON_RTT_COMMENT))));
        return 0;
    case O::EvRecvChat:
        Broadcast(RecvChatEvent((unsigned int)a, (unsigned short)b, C(c), GUIString(RtText(d, EE_WON_RTT_TEXT)), C(e)));
        return 0;
    case O::EvAlertTimed: Broadcast(AlertEvent(4, (int)a, (unsigned long)RtNum(b, EE_WON_RTF_TIME), GUIString(RtText(b, EE_WON_RTT_TEXT)))); return 0;
    case O::EvAlertPlain: Broadcast(AlertEvent(4, (int)a, 0, GUIString(RtText(b, EE_WON_RTT_TEXT)))); return 0;
    case O::EvModeratedGroup: Broadcast(ClientModeratedEvent(C(a), (int)b, G(c)->GetName(), (int)d, (unsigned long)RtNum(e, EE_WON_RTF_TIME), true, GUIString(RtText(e, EE_WON_RTT_COMMENT)))); return 0;
    case O::EvModeratedServer: Broadcast(ClientModeratedEvent(C(a), (int)b, S(c)->GetName(), (int)d, (unsigned long)RtNum(e, EE_WON_RTF_TIME), true, GUIString(RtText(e, EE_WON_RTT_COMMENT)))); return 0;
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
    case O::StatusOpNew: return HeldOp(ee_won_netmade_udp_sendrecvop(ee_won_userstatus_body(), L->Slot<LobbyServerList>(kRoutingServerList)->AddressAt((size_t)a).GetValue(), reinterpret_cast<void*>(b)));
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
    case O::GameIsPinging: return GM(a)->IsPinging();
    case O::GameQueryingDetails: return GM(a)->IsQueryingDetails();
    case O::ConnectionSpeed: return LobbyGetConnectionSpeed();
    case O::ReplyNew: return (intptr_t)new WriteBuffer(3, true);
    case O::BufAppend: reinterpret_cast<WriteBuffer*>(a)->AppendBytes(reinterpret_cast<const void*>(b), (unsigned long)c); return 0;
    case O::WriteSummary: GM(a)->WriteSummary(*reinterpret_cast<WriteBuffer*>(b)); return 0;
    case O::WriteDetails: GM(a)->WriteDetails(*reinterpret_cast<WriteBuffer*>(b)); return 0;
    case O::ReplySend: {
        ByteBufferPtr aBytes = reinterpret_cast<WriteBuffer*>(b)->ToByteBuffer(true);
        IPAddr aFrom = IPAddr::FromValue(ee_won_udprecvop_address(WonPart<EeWonUdpRecvOp>(reinterpret_cast<void*>(c), EeWonCoreObject::UdpRecv)));
        ee_won_udpmanager_send(WonPart<EeWonUdpManager>(reinterpret_cast<void*>(a), EeWonCoreObject::UdpManager), const_cast<ByteBuffer*>(aBytes.get()), aFrom.GetValue());
        return 0;
    }
    case O::BufFree: delete reinterpret_cast<WriteBuffer*>(a); return 0;
    // (the ping op's request bytes and time are its Rust body's: logics.rs EeWonPingOp, R6 WON round 40)
    case O::ReadSummary: return WithReader(b, [a](ReadBuffer& r) -> intptr_t { return GM(a)->ReadSummary(r) ? 1 : 0; });
    case O::ReadDetails: return WithReader(b, [a](ReadBuffer& r) -> intptr_t { GM(a)->ReadDetails(r); return 0; });
    case O::BroadcastGameChanged: LobbyBroadcastEvent(GameChangedEvent(GM(a), 2), true); return 0;
    case O::NewPingOp: return HeldOp(ee_won_netmade_udp_sendrecvop(ee_won_pingop_body(a, PingLogicHost, (unsigned short)b, (unsigned char)c), GM(a)->GetAddress().GetValue(), reinterpret_cast<void*>(d)));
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
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Winvalid-offsetof"
static const bool sDlgAtRegistered = (ee_won_lobbytext_dialog_at(offsetof(RustLogic, mDialog), EE_WON_COMBO_PARTS_AT), true);
#pragma clang diagnostic pop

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
    static_cast<LobbyLanClient*>(inClient)->mSocket = static_cast<RefCount*>(inSocket);
}
static const EeWonLanSocketHooks kLanSocketHooks = {LanClientAddRef, LanClientRelease, LanClientSetSocket};

// ---- LanLogic: the RustLogic of kind Lan (its virtuals, completions and its four dialogs' lookup: logicshell.rs)

namespace WONAPI {
// The LAN logic's Rust object with an empty client list and empty LAN and direct-connect game lists (its own)
void* LanLogicMake(RustLogic* inSelf)
{
    return ee_won_lan_new_model(inSelf, ee_won_lobbycpp_call, new LobbyClientList, new LobbyGameList(1), new LobbyGameList(3));
}
}

// ---- the LanLogic ops (lobbyhost.rs documents each)

static void LanStagingBytes(ReadBuffer inBuffer, LobbyClient* inClient) { LobbyHandleStagingReadBuffer(inBuffer, inClient); }
static bool LanGameReadSummary(ReadBuffer inBuffer, LobbyGame* inGame) { return inGame->ReadSummary(inBuffer); }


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
    case EeWonLobbyOp::StGame: return (intptr_t)st->Slot<LobbyGame>(kStagingGame);
    case EeWonLobbyOp::StMyClient: return (intptr_t)st->Slot<LobbyClient>(kStagingMyClient);
    case EeWonLobbyOp::StSetMyClientFromNet: st->mSlot[kStagingMyClient] = LobbyGetNetMyClient(); return (intptr_t)st->Slot<LobbyClient>(kStagingMyClient);
    case EeWonLobbyOp::StSetGame: st->mSlot[kStagingGame] = g; return 0;
    case EeWonLobbyOp::StJoinOpNew: st->mSlot[kStagingJoinOp] = WonRc(ee_won_netmade_op()); return 0;
    case EeWonLobbyOp::StSendJoinRequest: st->CallMessage(EeWonStagingCall::SendToCaptain, st->Slot<LobbyGame>(kStagingGame)->GetJoinRequest().get(), NULL); return 0;
    // StCreateDialogRun, StTakeDialogGame and GameNewCopy are lobbyops.rs's over these (R6 WON round 32)
    case EeWonLobbyOp::StDialogGameHeld: return LobbyDlgCall(st->mDialog[kStagingCreateGame].get(), EeWonLobbyDlgCall::GetGame); // (held)
    case EeWonLobbyOp::GameSetMyAddress: g->SetAddress(LobbyGetMyAddress((int)inC)); return 0;
    case EeWonLobbyOp::GameCreateHeld: return Held(LobbyGame::CreateGame(static_cast<LobbyGameType>(g->GetGameType())));
    case EeWonLobbyOp::GameCopyFrom: g->CopyFrom(static_cast<LobbyGame*>(inB)); return 0;
    case EeWonLobbyOp::StClientModerated: LobbyBroadcastEvent(ClientModeratedEvent(cl, (int)inC, st->Slot<LobbyGame>(kStagingGame)->GetName(), (int)(inD >> 1), 0, (inD & 1) != 0, gEmptyGUIString), true); return 0;
    // a game
    case EeWonLobbyOp::GameHold: return Held(g);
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
    case EeWonLobbyOp::StJoinOpGet: return (intptr_t)st->mSlot[kStagingJoinOp].get();
    case EeWonLobbyOp::StJoinOpFinishSuccess: ee_won_asyncop_finish(WonOpOf(st->mSlot[kStagingJoinOp].get()), WS_Success);
        return 0;
    case EeWonLobbyOp::StJoinOpClear: st->mSlot[kStagingJoinOp] = NULL;
        return 0;
    case EeWonLobbyOp::StJoinOpKillNow: ee_won_asyncop_kill(WonOpOf(st->mSlot[kStagingJoinOp].get()), true);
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
    // LanLogic's ops (LanLogicHost.cpp's until WON lobby/net 43; lobbyhost.rs documents each; the sockets', timers'
    // and subnets' are netops.rs's and logicshell.rs's since R6 WON round 53)
    case EeWonLobbyOp::LanGamePasswordIs: return LanWide(inC, inD) == std::wstring(g->GetPassword());
    // LanNewClient, LanPortDialogRun and LanNewTimer are lobbyops.rs's over these (R6 WON round 32)
    case EeWonLobbyOp::LanClientAlloc: return Held(new LobbyLanClient);
    case EeWonLobbyOp::LanClientSetName: lc->SetName(GUIString(LanWide(inC, inD))); return 0;
    case EeWonLobbyOp::LanClientChanged:
        LobbyBroadcastEvent(ClientChangedEvent(cl, 8, (int)inC), true);
        return 0;
    case EeWonLobbyOp::LanClientSocket: return (intptr_t)lc->mSocket;
    case EeWonLobbyOp::LanClientSocketSend: ee_won_queuesocket_queue_op(WonQueueOf(static_cast<LobbyLanClient*>(static_cast<LobbyClient*>(inB))->mSocket), ee_won_netmade_socketop(EeWonCoreSocketOp::SendMsg, NULL, const_cast<ByteBuffer*>(LobbyHostMessage(inA, inC, inD, aHold)), NULL, 0), -1); return 0;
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
    case EeWonLobbyOp::LanNewSocket: return Held(WonRc(ee_won_netmade_lan_socket(&kLanSocketHooks)));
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
    case EeWonLobbyOp::PlayWhisperSound: LobbyPlaySound(LOBBY_SOUND(LobbyGlobal_WhisperRecv_Sound).get());
        return 0;
    case EeWonLobbyOp::LanSetBroadcastPortTo: LobbySetLanBroadcastPort((int)inC);
        return 0;
    case EeWonLobbyOp::ErrorDialogRow: LobbyDoErrorDialog(gLobbyResources[inC].mString, (WONStatus)inD);
        return 0;
    case EeWonLobbyOp::LanBroadcastAddrAssign: ee_won_ipaddr_assign(static_cast<EeWonIpAddr*>(inA), IPAddr::GetBroadcastAddr(LobbyGetLanBroadcastPort()).GetValue());
        return 0;
    case EeWonLobbyOp::LanBindBroadcast: return ee_won_netmade_bind_local(inA, LobbyGetLanBroadcastPort(), 1);
    case EeWonLobbyOp::LanNewPeerAuthConnect: return Held(WonRc(ee_won_netmade_host_op_init(ee_won_hostop_peerauth(reinterpret_cast<const uint8_t*>(g->GetAddress().GetSixByte()), true), EeWonHostInit::PeerAuth, static_cast<RefCount*>(reinterpret_cast<AuthContext*>(inC)), inB, AUTH_TYPE_PERSISTENT)));
    case EeWonLobbyOp::LanNewConnect: return Held(WonRc(ee_won_netmade_socketop(EeWonCoreSocketOp::Connect, inB, NULL, g->GetAddress().GetValue(), 0)));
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
#include <windows.h>
#include <stdio.h>
#include <string.h>
#include <string>
#include <list>
#include <map>
#include <vector>
#include "lle/LowLevelEngine.h"
#include "ee/EEWonNet.h"
#include "ee/wonapi/WONLobbyResource.h"
#include "ee/wonapi/WONLobbyDialogs.h"
#include "ee/wonapi/WONLobbyGUI.h"
#include "ee/wonapi/WONLobbyEvents.h"
#include "ee/wonapi/WONLobbyModel.h"
#include "ee/wonapi/WONLobbyPersistence.h"
#include "ee/wonapi/WONLobbyCore.h"
#include "ee/wonapi/WONLobbyRoomServer.h"
#include "ee/wonapi/EELobbyGameCode.h"
#include "ee/wonapi/WONLobbyParser.h"
#include "ee/wonapi/WONLobbyRichText.h"
#include "ee/wonapi/WONLobbyChatCommands.h"
#include "ee/wonapi/WONLobbyScreens.h"
#include "ee/wonapi/WONAuthContext.h"
#include "rust/won_net/httpdoc.h"
#include "rust/won_gui/guiconf.h"
#include "rust/won_lobby/eeglue.h"
#include "rust/won_lobby/lobbyctl.h"
#include "rust/won_lobby/chatlink.h"
#include "rust/won_lobby/srvlistctl.h"
#include "rust/won_lobby/chatctl.h"
#include "rust/won_lobby/rows.h"
#include "rust/won_net/ipobj.h"
#include "ee/wonapi/WONLobbyGuard.h"
#include "rust/won_lobby/lobbycfgrd.h"
#include "rust/won_gui/compcfg.h"
#include "rust/won_net/http.h"
#include <set>
#include "rust/won_lobby/lobbyids.h"
#include "rust/won_lobby/resource.h"
#include "ee/wonapi/WONLobbyResourceGlobals.h"
#include "ee/wonapi/WONGUIShell.h"
#include "platform/PlatFile.h"
#include "ee/wonapi/WONLobbyTextAreaConfig.h"
#include "rust/won_lobby/dialogs.h"
#include "ee/wonapi/WONComponentFlags.h"
#include "rust/won_lobby/scrolltext.h"
using namespace WONAPI;

namespace WONAPI {

// ---- the host

static GUIString Txt(intptr_t inData) { return inData != 0 ? GUIString((GUIStringData*)inData) : GUIString(); }
static intptr_t Dat(const GUIString& inText) { return (intptr_t)inText.mData.get(); }
static int Lo(intptr_t v) { return (int)(int32_t)(v & 0xffffffff); }
static int Hi(intptr_t v) { return (int)(v >> 32); }
static const GUIString& ResText(intptr_t inRes) { return gLobbyResources[inRes].mString; }
static Image* ResImage(intptr_t inRes) { return gLobbyResources[inRes].mImage.get(); }

// ---- ChatCtrl's links and texts (ChatCtrl.cpp's)

// A clickable link in the chat output (a client, friend, room or Accept/Reject). The original's RTTI names it in
// the global namespace (vtable 0x852df8, 0x8c bytes).
class ChatLink : public RefCount {
public:
    explicit ChatLink(const EeWonLobbyCtlLink& l); // the original's five constructors, by kind (chatlink.rs)
    // the segment's (TextSegment's and TextLink's, folded in: R6 WON GUI round 50): read in place by the Rust area
    GUIString mText;
    int mColor = 0;
    SmartPtr<Font> mFont;
    bool mLineBreak = false;
    alignas(8) bool mPressed = false; // (TextLink's first) red while pressed (0x007114f0)
    int mDownColor = 0xff0000, mNormalColor;
    alignas(8) int mKind; // 0x48 (after the folded TextLink): kind (0 room, 1 accept, 2 reject, 3 client, 4 friend, 5 friend's location)
    IPAddr mAddress; // 0x4c..0x74: server or friend's address
    unsigned short mGroupId; // 0x74: room (group) id
    SmartPtr<LobbyClient> mClient; // 0x78
    SmartPtr<LobbyFriend> mFriend; // 0x7c
    bool mEnabled; // 0x80: still clickable
    SmartPtr<ChatLink> mNext; // 0x84: next link in the chain (counted reference)
    ChatLink* mPrevious; // 0x88: previous link (not counted, never released)
};

// ChatLink's constructor's statements (chatlink.rs composes them, R6 WON round 33)
static intptr_t ChatLinkHost(void* inLink, EeWonChatLinkOp inOp, intptr_t a)
{
    typedef EeWonChatLinkOp Op;
    ChatLink* k = static_cast<ChatLink*>(inLink);
    switch (inOp) {
    case Op::SetClient: k->mClient = (LobbyClient*)a; return 0;
    case Op::TextClientName: k->mText = k->mClient->GetName(); return 0;
    case Op::SetText: k->mText = Txt(a); return 0;
    case Op::SetGroupId: k->mGroupId = (unsigned short)a; return 0;
    case Op::AddressOfServer: k->mAddress = ((LobbyServer*)a)->GetAddress(); return 0;
    case Op::SetFriend: k->mFriend = (LobbyFriend*)a; return 0;
    case Op::TextFriendName: k->mText = k->mFriend->GetName(); return 0;
    case Op::AddressClone: k->mAddress = IPAddr::FromValue(ee_won_ipaddr_clone((const EeWonIpAddr*)a)); return 0;
    case Op::SetColor: k->mColor = (int)a; return 0;
    case Op::SetFont: k->mFont = (Font*)a; return 0;
    case Op::SetEnabled: k->mEnabled = true; return 0;
    case Op::ClearPrevious: k->mPrevious = NULL; return 0;
    }
    return 0;
}
ChatLink::ChatLink(const EeWonLobbyCtlLink& l) : mKind(l.kind) { ee_won_chatlink_init(this, &l, ChatLinkHost); }

// a held text: one reference the Rust gives back
static intptr_t Held(const GUIString& inText)
{
    GUIStringData* aData = inText.mData.get();
    aData->AddRef();
    return (intptr_t)aData;
}

// an object with one reference the Rust gives back
static intptr_t HeldRef(RefCount* inObject)
{
    inObject->AddRef();
    return (intptr_t)inObject;
}

// the locals of the compound cases hostops.rs composes (R6 WON round 35): an HTTP document's path, ChatAddFormatted's
// links and fonts and DeliverCreateAccount's event (the texts and the events' members are lobbytext.rs's since R6 WON
// GUI round 40, the text rows' text and colour and the parser's Rust object read in place)
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Winvalid-offsetof"
static_assert(offsetof(ChatLink, mEnabled) == EE_WON_CHAT_LINK_ENABLED_AT && offsetof(ChatLink, mText) == EE_WON_SEGMENT_TEXT_AT &&
              offsetof(ChatLink, mColor) == EE_WON_SEGMENT_TEXT_AT + 8 && offsetof(ChatLink, mFont) == EE_WON_SEGMENT_TEXT_AT + 16 &&
              offsetof(ChatLink, mLineBreak) == EE_WON_SEGMENT_TEXT_AT + 24 && offsetof(ChatLink, mPressed) == EE_WON_SEGMENT_TEXT_AT + 32 &&
              offsetof(ChatLink, mDownColor) == EE_WON_SEGMENT_TEXT_AT + 36 && offsetof(ChatLink, mNormalColor) == EE_WON_SEGMENT_TEXT_AT + 40,
              "the link's IsLink (gamewin.rs SegIsLink), the segment's members (EeWonSegAt)");
static_assert(offsetof(Image, mRust) == 16, "widgets.rs IMAGE_RUST_AT");
static_assert(EE_WON_TEXT_ITEM_TEXT_AT + 8 == 48 && EE_WON_TEXT_ITEM_TEXT_AT + 16 == 56 && EE_WON_COMBO_PARTS_AT + 24 == 96,
              "widgets.rs ITEM_FONT_AT, ITEM_IMAGE_AT, COMBO_LIST_AT");
static_assert(offsetof(ChatCommandParser, mParser) == EE_WON_CHAT_PARSER_AT, "lobbytext.rs");
#pragma clang diagnostic pop
static std::string sEELobbyBytes;

static intptr_t SmallOp(Container* inCtl, EeWonLobbyCtlOp inOp, intptr_t a, intptr_t b, intptr_t c);

static intptr_t ChatOp(Container* inCtl, EeWonLobbyCtlOp inOp, intptr_t a, intptr_t b, intptr_t c)
{
    typedef EeWonLobbyCtlOp Op;
    ChatLink* aLink = reinterpret_cast<ChatLink*>(a);
    switch (inOp) {
    // EvGet's chat link of a WONGUI event (lobbyevt.rs reads the lobby events' members; hostops.rs picks the field)
    case Op::EvTlaLink: return (intptr_t)dynamic_cast<ChatLink*>(reinterpret_cast<ComponentEvent*>(a)->GetItem<RefCount>());
    case Op::ChatLinkNew: return HeldRef(new ChatLink(*reinterpret_cast<const EeWonLobbyCtlLink*>(a)));
    case Op::LinkGetKind: return aLink->mKind;
    case Op::LinkGetClient: return (intptr_t)aLink->mClient.get();
    case Op::LinkGetFriend: return (intptr_t)aLink->mFriend.get();
    case Op::LinkGetNext: return (intptr_t)aLink->mNext.get();
    case Op::LinkGetPrevious: return (intptr_t)aLink->mPrevious;
    case Op::LinkSetColor: aLink->mColor = (int)b; return 0;
    case Op::LinkSetEnabled: aLink->mEnabled = b != 0; return 0;
    case Op::LinkSetNext: aLink->mNext = reinterpret_cast<ChatLink*>(b); return 0;
    case Op::LinkSetPrevious: aLink->mPrevious = reinterpret_cast<ChatLink*>(b); return 0;
    case Op::RoomChatParser: return (intptr_t)LobbyGetRoomChatParser((int)a);
    case Op::DeliverJumpToRoom: inCtl->DeliverEvent(JumpToRoomEvent(aLink->mText, aLink->mGroupId, aLink->mAddress), false); return 0;
    default: return SmallOp(inCtl, inOp, a, b, c);
    }
    return 0;
}

// ---- the small controls' ops

static intptr_t SmallOp(Container* inCtl, EeWonLobbyCtlOp inOp, intptr_t a, intptr_t b, intptr_t c)
{
    typedef EeWonLobbyCtlOp Op;
    switch (inOp) {
    case Op::AuthContext: return (intptr_t)GetLobbyAuthContext();
    case Op::InputSetAuthName:
        WONInputSetText(reinterpret_cast<Component*>(a), GUIString(reinterpret_cast<AuthContext*>(b)->GetName()), true);
        return 0;
    case Op::AuthPassword: return Held(GUIString(reinterpret_cast<AuthContext*>(a)->GetPassword()));
    case Op::HttpDocIsMotd: return ee_won_hostop_num(WonHostOf(reinterpret_cast<void*>(a)), EE_WON_HTTPDOC_TYPE, 0) == HTTPDocType_MOTD ? 1 : 0;
    case Op::ScreenShow: reinterpret_cast<ScreenContainer*>(a)->ShowScreen(reinterpret_cast<Component*>(b), c != 0); return 0;
    default: break;
    }
    return 0;
}

// ---- the config readers: the lobby controls' config kinds (R6 WON lobby/net round 40: ChatCtrlConfig ..
// CreditsDialogConfig, once nine classes in four units); their bodies are lobbycfgrd.rs's (R6 WON round 33) over
// these statements. The game list's header and column count are the config's two slots (compcfg.rs).

struct LobbyListCfg { Component* mHeader; int mNumColumns; }; // ServerListCtrlConfig's members
static LobbyListCfg* LobbyListCfgOf(ComponentConfig* c) { return reinterpret_cast<LobbyListCfg*>(ee_won_cc_slots(c->mCfg)); }
template<class T> static T* LobbyCfgComp(ComponentConfig* inConfig) { return static_cast<T*>(inConfig->mComponent.get()); }
bool CfgKindV24(ComponentConfig* c, EeWonCfgKind k, const std::string& key); // the base kind's walk (WONCfgTable.inl)
bool CfgOwnNamed(ComponentConfig* c, const std::string& k, int& v);           // the base's named values (WONCompCfg.inl)
static intptr_t CfgAddColumn(Component* inList, const std::string& inName) { return LobbyCtlCall(inList, EeWonLobbyCtlCall::Cfg, (intptr_t)EeWonLobbyCtlCfg::AddColumn, (intptr_t)inName.data(), (intptr_t)inName.size()); }
static intptr_t CreditsAddLine(Component* inCredits, const GUIString& inLine, Component* inComponent, intptr_t inColor) { return LobbyDlgCall(inCredits, EeWonLobbyDlgCall::AddLine, (intptr_t)&inLine, (intptr_t)inComponent, (intptr_t)(uint32_t)inColor); }
static std::string sCfgRdPath; // HOMELOCATION's path
// a member of the config's caption button (imgtext.rs: the value held there)
static void ImgTextSet(ComponentConfig* c, EeWonImgTextField f, void* v) { ee_won_imgtext_set(c->mComponent.get(), f, v); }
static intptr_t CfgRdHost(void* inCfg, EeWonLobbyCfgRdOp inOp, intptr_t a, intptr_t b, intptr_t cc)
{
    typedef EeWonLobbyCfgRdOp Op;
    ComponentConfig* c = static_cast<ComponentConfig*>(inCfg);
    LobbyListCfg* sl = LobbyListCfgOf(c);
    Component* aList = c->mComponent.get(); // the config's control
    switch (inOp) {
    case Op::ReadString: return WON_GUARDED(Held(c->ReadString(false)));
    case Op::ReadColor: return WON_GUARDED(c->ReadColor());
    case Op::ReadInt: return WON_GUARDED(c->ReadInt());
    case Op::EnsureComma: return WON_GUARDED_V(c->EnsureComma());
    case Op::EndOfString: return WON_GUARDED(c->EndOfString());
    case Op::FindNamed: return WON_GUARDED(c->Fn386860(std::string((const char*)a)));
    case Op::FindNamedText: return WON_GUARDED(c->Fn386860((std::string)Txt(a)));
    case Op::TextNameIndex: return (intptr_t)(ee_won_gui_cfg_name((int)b, ((GUIStringData*)a)->mText, ((GUIStringData*)a)->mLength, sizeof(wchar_t)));
    case Op::TextIsNoCase: return (Txt(a).CompareNoCase((const char*)b, 0) == 0) ? 1 : 0;
    case Op::Throw: return WON_GUARDED_V(throw ConfigObjectException(std::string((const char*)a)));
    case Op::ThrowWithText: return WON_GUARDED_V(throw ConfigObjectException(std::string((const char*)a) + (std::string)Txt(b)));
    case Op::Base: return WON_GUARDED(CfgKindV24(c, (EeWonCfgKind)b, *(const std::string*)a));
    case Op::ChatSetField: LobbyCtlCall(aList, EeWonLobbyCtlCall::SetField, a, b); return 0;
    case Op::RoomSetPrefixRead: return WON_GUARDED_V(LobbyCtlCall(aList, EeWonLobbyCtlCall::SetField, 0, Dat(c->ReadString(false))));
    case Op::RoomSetField: LobbyCtlCall(aList, EeWonLobbyCtlCall::SetField, a, b); return 0;
    case Op::RoomSetFieldBoolRead: return WON_GUARDED_V(LobbyCtlCall(aList, EeWonLobbyCtlCall::SetField, a, c->ReadBool()));
    case Op::ServerNamedBase: return WON_GUARDED(CfgOwnNamed(c, *(const std::string*)a, *(int*)b));
    case Op::ServerCfg: return LobbyCtlCall(aList, EeWonLobbyCtlCall::Cfg, a, b);
    case Op::ServerPushColumn: return LobbyCtlCall(aList, EeWonLobbyCtlCall::Cfg, (intptr_t)EeWonLobbyCtlCfg::PushColumn, a, b);
    case Op::ServerAddColumnText: return (intptr_t)(CfgAddColumn(aList, (std::string)Txt(a)));
    case Op::ServerAddGameOption: LobbyAddGameOption(Txt(a), Txt(b), false); return 0;
    case Op::AsMultiList: return (intptr_t)(WONMadeCast((Component*)a, EeWonMadeClass::MultiListArea));
    case Op::ServerHeaderFrom: return (intptr_t)(sl->mHeader = WONMadeCast((Component*)a, EeWonMadeClass::MultiListHeader));
    case Op::ServerHeaderIsNull: return (sl->mHeader == NULL) ? 1 : 0;
    case Op::ReadCombo: return WON_GUARDED(SafeConfigGetMade(c->ReadComponent(), EeWonMadeClass::ComboBox, "ComboBox"));
    case Op::ServerColumnsInc: WONMultiCall((Component*)a, EeWonMultiCall::SetNumColumns, ++sl->mNumColumns); return 0;
    case Op::ServerNumColumns: return (intptr_t)(sl->mNumColumns);
    case Op::ListDynamicColumn: WONMultiCall((Component*)a, EeWonMultiCall::SetDynamicSizeColumn, (int)b); return 0;
    case Op::ListColumnWidth: WONMultiCall((Component*)a, EeWonMultiCall::SetColumnWidth, (int)b, (int)cc, false); return 0;
    case Op::ServerHeaderSetColumnItem: WONHeaderCall(sl->mHeader, EeWonMHeadCall::SetColumnItem, sl->mNumColumns - 1, a); return 0;
    case Op::BrowserPathRead: return WON_GUARDED_V(sCfgRdPath = (std::string)c->ReadString(false));
    case Op::BrowserPathIsFile: return WON_GUARDED(ee_won_url_kind(reinterpret_cast<const uint8_t*>(sCfgRdPath.data()), sCfgRdPath.size()) == EE_WON_URL_FILE); // URL(path).GetType()
    case Op::BrowserPathResolve: return WON_GUARDED_V(sCfgRdPath = ComponentConfig::GetResourceFile(sCfgRdPath));
    case Op::BrowserSetHome: return WON_GUARDED_V(LobbyCtlCall(aList, EeWonLobbyCtlCall::SetHome, (intptr_t)GUIString(sCfgRdPath).mData.get()));
    case Op::CrossDefaultImageRead: return WON_GUARDED_V(ImgTextSet(c, EeWonImgTextField::DefaultImage, c->ReadImage(false).get()));
    case Op::CrossDefaultBrowseRead: return WON_GUARDED_V(ImgTextSet(c, EeWonImgTextField::DefaultBrowse, c->ReadString(false).mData.get()));
    case Op::ImageTextFontRead: return WON_GUARDED_V(ImgTextSet(c, EeWonImgTextField::Font, c->ReadFont().get()));
    case Op::ImageTextTextRead: return WON_GUARDED_V(ImgTextSet(c, EeWonImgTextField::Text, c->ReadString(false).mData.get()));
    case Op::ImageTextBrowseRead: return WON_GUARDED_V(ImgTextSet(c, EeWonImgTextField::Browse, c->ReadString(false).mData.get()));
    case Op::CreditsAddLine: return WON_GUARDED(CreditsAddLine(c->mComponent.get(), GUIString((GUIStringData*)a), c->Fn386860(std::string("DialogComponent")), b));
    }
    return 0;
}
// a lobby control kind's Virtual24 (WONCfgTable.inl) and the game list kind's GetNamedValue (WONCompCfg.inl)
bool LobbyCfgV24(ComponentConfig* c, const std::string& k) { return WonRethrow(ee_won_lobbycfgrd_call(c, CfgRdHost, EeWonLobbyCfgRdCall::OfKind, (intptr_t)k.data(), (intptr_t)k.size(), (intptr_t)&k, (intptr_t)c->mKind)) != 0; }
bool LobbyCfgNamed(ComponentConfig* c, const std::string& k, int& v) { return WonRethrow(ee_won_lobbycfgrd_call(c, CfgRdHost, EeWonLobbyCfgRdCall::ServerListNamed, (intptr_t)k.data(), (intptr_t)k.size(), (intptr_t)&k, (intptr_t)&v)) != 0; }


// a control's slot looked up in its config as its type (the original's lookups)
template <class T> static Component* FindAs(ComponentConfig* inConfig, const EeWonLobbyCtlSlot* inSlot)
{
    T* aComponent = WONCompCast<T>(ComponentConfigGet(inConfig, inSlot->name));
    if (aComponent == NULL)
        ComponentConfigMissing(inSlot->name, inSlot->file, inSlot->line);
    return aComponent;
}

// the slot as a colour button (a Rust-made button with its colour object: eecolor.rs)
static Component* FindColorButton(ComponentConfig* inConfig, const EeWonLobbyCtlSlot* inSlot)
{
    Component* aComponent = ComponentConfigGet(inConfig, inSlot->name);
    if (ee_won_eecolor_of(aComponent, EeWonEeColorKind::Button) == NULL) {
        ComponentConfigMissing(inSlot->name, inSlot->file, inSlot->line);
        aComponent = NULL;
    }
    return aComponent;
}

// the slot as a Rust-made component of class k (a class without a view)
template <class S> static Component* FindMade(ComponentConfig* inConfig, const S* inSlot, EeWonMadeClass k)
{
    Component* aComponent = WONMadeCast(ComponentConfigGet(inConfig, inSlot->name), k);
    if (aComponent == NULL)
        ComponentConfigMissing(inSlot->name, inSlot->file, inSlot->line);
    return aComponent;
}

static Component* FindSlot(ComponentConfig* inConfig, const EeWonLobbyCtlSlot* inSlot)
{
    typedef EeWonLobbyCtlType T;
    switch (inSlot->ty) {
    case T::Button: return FindMade(inConfig, inSlot, EeWonMadeClass::Button);
    case T::Label: return FindMade(inConfig, inSlot, EeWonMadeClass::Label);
    case T::Combo: return FindMade(inConfig, inSlot, EeWonMadeClass::ComboBox);
    case T::Input: return FindMade(inConfig, inSlot, EeWonMadeClass::InputBox);
    case T::Browser: return FindMade(inConfig, inSlot, EeWonMadeClass::Browser);
    case T::MultiList: return FindMade(inConfig, inSlot, EeWonMadeClass::MultiListArea);
    case T::Image: return FindMade(inConfig, inSlot, EeWonMadeClass::Image);
    case T::Container: return FindAs<Container>(inConfig, inSlot);
    case T::Component: return FindAs<Component>(inConfig, inSlot);
    case T::ColorButton: return FindColorButton(inConfig, inSlot);
    case T::TextArea: return FindMade(inConfig, inSlot, EeWonMadeClass::TextArea);
    case T::TreeArea: return FindMade(inConfig, inSlot, EeWonMadeClass::TreeArea);
    case T::ListArea: return FindMade(inConfig, inSlot, EeWonMadeClass::ListArea);
    case T::ScreenContainer: return FindAs<ScreenContainer>(inConfig, inSlot);
    case T::ServerListCtrl: return LobbyCtlFind(inConfig, EeWonLobbyCtlKind::ServerList, inSlot->name, inSlot->file, inSlot->line);
    }
    return NULL;
}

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
    case Op::Find:
        return (intptr_t)FindSlot(reinterpret_cast<ComponentConfig*>(a), ee_won_lobbyctl_slot((uint32_t)b));
    case Op::FindOptional: {
        const EeWonLobbyCtlSlot* aSlot = ee_won_lobbyctl_slot((uint32_t)b);
        Component* aFound = reinterpret_cast<ComponentConfig*>(a)->Fn386860(aSlot->name);
        return aSlot->ty == EeWonLobbyCtlType::Component ? (intptr_t)aFound : (intptr_t)WONMadeCast(aFound, EeWonMadeClass::Button);
    }
    case Op::BrowserGoHome: WONBrowserGo(aComp, GUIString((GUIStringData*)LobbyCtlCall(inCtl, EeWonLobbyCtlCall::Home))); return 0;
    // ButtonSetText / LabelSetText: their strings come as resource rows (lobbyctl.rs string_row: ButtonSetRes,
    // LabelSetRes, below)
    case Op::BroadcastWhisper:
        LobbyBroadcastEvent(SetChatInputEvent(2, aClient->GetName(), (int)b, false), true);
        return 0;
    case Op::BroadcastLobbyEvent: LobbyBroadcastLobbyEvent((int)a, b != 0); return 0;
    case Op::ResetNetworkAdapter: LobbySetNetworkAdapter(LobbyGetNetworkAdapter()); return 0;
    case Op::CurrentScreen: return (intptr_t)LobbyGetCurrentScreen();
    case Op::OnLoginScreen: return LobbyOnLoginScreen() ? 1 : 0;
    case Op::OnLanScreen: return LobbyOnLanScreen() ? 1 : 0;
    // IconSetImage: its picture comes as a resource row (rows.rs icon_res)
    case Op::IconSetRes: ee_won_image_comp_set(reinterpret_cast<Component*>(a), gLobbyResources[b].mImage.get()); return 0;
    // EELobbyGameOptionsCtrl
    case Op::ReportInvalidType: ComponentConfigMissing(std::string("Invalid type for ") + ee_won_lobbyctl_slot((uint32_t)a)->name, ee_won_lobbyctl_slot((uint32_t)a)->file, 89); return 0;
    // EELobbyPlayerOptionsCtrl
    case Op::MyPlayerReady: return GetMyLobbyPlayer()->GetReady() ? 1 : 0;
    case Op::ColorSetColor: ee_won_eecolor_call(ee_won_eecolor_of(aComp, EeWonEeColorKind::Button), EeWonEeColorCall::SetColor, b, 0, 0); return 0;
    case Op::ColorGetColor: return ee_won_eecolor_call(ee_won_eecolor_of(aComp, EeWonEeColorKind::Button), EeWonEeColorCall::GetColor, 0, 0, 0);
    // the model's ops are answered by its Rust objects (modelobj.rs) before the host
    // the game list's rows are rows.rs's: their control (the list's grandparent) and their game's address text
    // round 16: the lobby's rows (rows.rs; RustRow and RustTextRow over their Rust states)
    // (RowTextPaint, RowTextCalc and RowTextCompare, TextListItem's own virtuals, are ee_won_gui itemobj.rs's: rows.rs)
    case Op::DefaultFont: return (intptr_t)aComp->GetDefaultFont();
    case Op::DefaultFontMod: return (intptr_t)aComp->GetDefaultFontMod((int)b, (int)c);
    // the statements of the cases hostops.rs answers (R6 WONLobby round 29: the ping bars, the rows' counts, the
    // summaries, the filter row, the room events, the event items, the numbers, the saved game dialog)
    // the statements of the compound cases hostops.rs composes in the game (R6 WON round 35)
    case Op::BytesOfHttpDocSys: sEELobbyBytes = WonHostBytes(reinterpret_cast<void*>(a), EE_WON_HTTPDOC_PATH, HTTPDocOwner_Sys); return 0;
    case Op::BytesOfHttpDocGame: sEELobbyBytes = WonHostBytes(reinterpret_cast<void*>(a), EE_WON_HTTPDOC_PATH, HTTPDocOwner_Game); return 0;
    case Op::BytesLen: return (intptr_t)sEELobbyBytes.length();
    case Op::BytesCopy: memcpy(reinterpret_cast<char*>(a), sEELobbyBytes.data(), (size_t)b); return 0;
    case Op::BytesDrop: std::string().swap(sEELobbyBytes); return 0;
    default: return ChatOp(inCtl, inOp, a, b, c);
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

template <class T> static Component* FindHeld(ComponentConfig* inConfig, const EeWonLobbyDlgSlot* inSlot)
{
    SmartPtr<T> aPtr;
    SafeGetComponent(inConfig, aPtr, inSlot->name, inSlot->file, inSlot->line);
    Component* aComponent = aPtr.get();
    if (aComponent != NULL)
        aComponent->AddRef();
    return aComponent;
}

// the EE game's strings of the connect dialog (the lobby's are resource rows: lobbydlg.rs string_row)
static const GUIString& EeString(intptr_t inString)
{
    if ((EeWonLobbyDlgString)inString == EeWonLobbyDlgString::AbortLaunch)
        return EE_LOBBY_STRING(gEELobbyConnectDialog_AbortLaunch);
    if ((EeWonLobbyDlgString)inString == EeWonLobbyDlgString::LeaveGame)
        return EE_LOBBY_STRING(gEELobbyConnectDialog_LeaveGame);
    return gEmptyGUIString;
}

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
    Component* aMulti = reinterpret_cast<Component*>(a);
    switch (inOp) {
    case Op::Find: {
        ComponentConfig* aConfig = reinterpret_cast<ComponentConfig*>(a);
        const EeWonLobbyDlgSlot* aSlot = reinterpret_cast<const EeWonLobbyDlgSlot*>(b);
        switch (aSlot->ty) {
        case EeWonLobbyDlgType::Input: return HeldOrNull(FindMade(aConfig, aSlot, EeWonMadeClass::InputBox));
        case EeWonLobbyDlgType::Button: return HeldOrNull(FindMade(aConfig, aSlot, EeWonMadeClass::Button));
        case EeWonLobbyDlgType::Label: return HeldOrNull(FindMade(aConfig, aSlot, EeWonMadeClass::Label));
        case EeWonLobbyDlgType::Combo: return HeldOrNull(FindMade(aConfig, aSlot, EeWonMadeClass::ComboBox));
        case EeWonLobbyDlgType::Component: return (intptr_t)FindHeld<Component>(aConfig, aSlot);
        case EeWonLobbyDlgType::Frame: { // a WONFrameComponent kind
            SmartPtr<Component> aPtr;
            SafeGetShell(aConfig, aPtr, EeWonShellKind::WonFrameComponent, aSlot->name, aSlot->file, aSlot->line);
            if (aPtr.get() != NULL) aPtr->AddRef();
            return (intptr_t)aPtr.get();
        }
        case EeWonLobbyDlgType::Browser: return HeldOrNull(FindMade(aConfig, aSlot, EeWonMadeClass::Browser));
        case EeWonLobbyDlgType::MultiList: return HeldOrNull(FindMade(aConfig, aSlot, EeWonMadeClass::MultiListArea));
        case EeWonLobbyDlgType::List: return HeldOrNull(FindMade(aConfig, aSlot, EeWonMadeClass::ListArea));
        }
        return 0;
    }
    // a held control (the end of the original's SmartPtr)
    // the lobby's strings come as resource rows (lobbydlg.rs string_row), the EE game's two as strings
    case Op::GameCreate: return HeldOrNull(LobbyGame::CreateGame(static_cast<LobbyGameType>(b)));
    // round 2: the status and OK/Cancel boxes' sizing (the Component base's reads and calls: lobbydlg.rs comp_op; the
    // label's font and title text: widgets.rs dlg_op)
    case Op::RootWidth: return GetLobbyRoot()->Width();
    case Op::RootHeight: return GetLobbyRoot()->Height();
    // round 3: TOUDialog, BadUserDialog, ChooseNetworkAdapterDialog
    // as text (WON's HTML rendering is not ported)
    case Op::BrowserShowTou: WONBrowserShowFiles(reinterpret_cast<Component*>(a), LobbyGetSysTOUPath(), LobbyGetGameTOUPath(), false); return 0;
    case Op::BrowserTop: ee_won_text_area_op(ee_won_browser_made_view(reinterpret_cast<Component*>(a)), EeWonTextAreaOp::SetOffsets, 0, 0, 0); return 0;
    case Op::HttpDocType: return ee_won_hostop_num(WonHostOf(reinterpret_cast<void*>(LobbyEvtGet(reinterpret_cast<ComponentEvent*>(a), LobbyEvtField::Op))), EE_WON_HTTPDOC_TYPE, 0);
    case Op::IdsClear: reinterpret_cast<std::list<unsigned long>*>(a)->clear(); return 0;
    case Op::IdsPush: reinterpret_cast<std::list<unsigned long>*>(a)->push_back((unsigned long)b); return 0;
    case Op::AdaptersGet: {
        std::list<LobbyNetAddress> anAddresses;
        LobbyGetNetAddresses(anAddresses, true);
        return (intptr_t)new std::vector<LobbyNetAddress>(anAddresses.begin(), anAddresses.end());
    }
    case Op::AdaptersCount: return (intptr_t)reinterpret_cast<std::vector<LobbyNetAddress>*>(a)->size();
    case Op::AdapterHandle: return (intptr_t)(*reinterpret_cast<std::vector<LobbyNetAddress>*>(a))[b].mHandle;
    case Op::AdapterNameLength: return (intptr_t)GUIString((*reinterpret_cast<std::vector<LobbyNetAddress>*>(a))[b].mName).length();
    case Op::AdapterInsertRow: WONListCall(aMulti, EeWonListCall::InsertItem, (intptr_t)ee_won_adapter_row_new((int32_t)b), -1); return 0;
    case Op::AdapterSetName: ee_won_multi_made_set_string(aMulti, (int)WONListCall(aMulti, EeWonListCall::NumItems) - 1, 0, &(const GUIString&)GUIString((*reinterpret_cast<std::vector<LobbyNetAddress>*>(b))[c].mName), NULL); return 0;
    case Op::AdapterSetUnknownName: ee_won_multi_made_set_string(aMulti, (int)WONListCall(aMulti, EeWonListCall::NumItems) - 1, 0, &(const GUIString&)LOBBY_STRING(ChooseNetworkAdapterDialog_Unknown_String), NULL); return 0;
    case Op::AdapterSetAddress: ee_won_multi_made_set_string(aMulti, (int)WONListCall(aMulti, EeWonListCall::NumItems) - 1, 1, &(const GUIString&)IPAddr((long)b, 0).GetHostString(true), NULL); return 0;
    case Op::AdaptersFree: delete reinterpret_cast<std::vector<LobbyNetAddress>*>(a); return 0;
    // round 3: CreditsDialog
    case Op::CreditsPlace: aDialog->Fn2F6140(reinterpret_cast<Component*>(a), 0x5003, reinterpret_cast<Component*>(b), reinterpret_cast<Component*>(b)->mParent->Left(), reinterpret_cast<Component*>(b)->mParent->Top(), 0, 0, 0); return 0;
    case Op::DefaultFontStringWidth: return aDialog->GetDefaultFont()->GetStringWidth(*reinterpret_cast<const GUIString*>(a), 0, reinterpret_cast<const GUIString*>(a)->length());
    // EELobbyConnectDialog
    case Op::DoDialog: return LobbyDoDialog(aDialog);
    case Op::EndDialog: reinterpret_cast<Window*>(a)->EndDialog((int)b, aDialog); return 0;
    // EELobbyFileDialog
    case Op::FileAskDelete: return LobbyMessageBoxYesNo(EE_LOBBY_STRING(gEELobbyFileDialog_DeleteTitle), EE_LOBBY_STRING(gEELobbyFileDialog_DeleteDetails), true);
    // R6 WON round 34: the statements of the compound cases dlgsplit.rs composes (the bad user rows, the admin title,
    // the default adapter row, the file search) and of the constructors
    case Op::TitleAppendName: reinterpret_cast<GUIString*>(a)->append(reinterpret_cast<LobbyClient*>(b)->GetName()); return 0;
    case Op::AdapterSetDefaultName: ee_won_multi_made_set_string(aMulti, 0, 0, &(const GUIString&)LOBBY_STRING(ChooseNetworkAdapterDialog_Default_String), NULL); return 0;
    case Op::NewScrollText: return (intptr_t) new ScrollingTextComponent;
    }
    return 0;
}

// ---- the options popups (R6 WONLobby round 3): the shell and its host (each op the original's statements on the
// menu, the popup, its subject, a font, the lobby's config or an event)

static intptr_t LobbyPopupHost(void* inPopup, EeWonLobbyPopupOp inOp, intptr_t a, intptr_t b, intptr_t c);

void LobbyOpenRustPopup(EeWonLobbyPopupKind k, intptr_t a, intptr_t b, intptr_t c)
{
    SmartPtr<Component> aPopup = static_cast<Component*>(ee_won_lobbypopup_make(k, LobbyPopupHost));
    ee_won_lobbypopup_call(ee_won_lobbypopup_of(aPopup.get()), EeWonLobbyPopupCall::Init, a, b, c);
    LobbyOpenPopup(aPopup.get(), PopupFlag_StandardPopup, -1, -1);
}

static intptr_t LobbyPopupHost(void* inPopup, EeWonLobbyPopupOp inOp, intptr_t a, intptr_t b, intptr_t c)
{
    typedef EeWonLobbyPopupOp Op;
    Component* aPopup = static_cast<Component*>(inPopup);
    Component* aMenu = reinterpret_cast<Component*>(a);
    LobbyClient* aClient = reinterpret_cast<LobbyClient*>(a);
    switch (inOp) {
    case Op::MenuNew: return (intptr_t)ee_won_popup_menu_new();
    case Op::MenuSetFont: ee_won_list_made_set(aMenu, EeWonListSet::Font, b); return 0;
    case Op::MenuTitleClient: { GUIString t = reinterpret_cast<LobbyClient*>(b)->GetName(); ee_won_popup_menu_add_item(aMenu, &t, 0, 0, false); return 0; }
    case Op::MenuTitleGame: { GUIString t = reinterpret_cast<LobbyGame*>(b)->GetName(); ee_won_popup_menu_add_item(aMenu, &t, 0, 0, false); return 0; }
    case Op::MenuTitleFriend: { GUIString t = reinterpret_cast<LobbyFriend*>(b)->GetName(); ee_won_popup_menu_add_item(aMenu, &t, 0, 0, false); return 0; }
    case Op::MenuTitleNumber: { GUIString t(std::to_string((int)b).c_str()); ee_won_popup_menu_add_item(aMenu, &t, 0, 0, false); return 0; }
    case Op::MenuAddRes: ee_won_popup_menu_add_item(aMenu, &gLobbyResources[b].mString, 0, (int)c, true); return 0;
    case Op::MenuAddSeparator: ee_won_popup_menu_add_separator(aMenu); return 0;
    case Op::ClosePopup: aPopup->GetRoot()->ClosePopup(aPopup); return 0;
    }
    return 0;
}

// ---- the credits' scrolling text (CreditsDialog.cpp's until R6 WON GUI round 41; its lines, clock and paint are
// scrolltext.rs's): ScrollingTextComponent's shell and its host (each op the original's statements on the component
// or the paint's Graphics)

static intptr_t ScrollTextHost(void* inComp, EeWonScrollTextOp inOp, intptr_t a, intptr_t b, int x, int y, int w, int h)
{
    typedef EeWonScrollTextOp Op;
    ScrollingTextComponent* aComp = static_cast<ScrollingTextComponent*>(inComp);
    Graphics& g = *reinterpret_cast<Graphics*>(a);
    switch (inOp) {
    case Op::SetDefaultFont: g.SetFont(aComp->GetDefaultFont()); return 0;
    }
    return 0;
}

// Creates an empty clipped scrolling text box that scrolls one pixel every 60 ms
ScrollingTextComponent::ScrollingTextComponent() : mScroll(ee_won_scrolltext_new(this, ScrollTextHost))
{
    this->SetComponentFlags(ComponentFlag_Clip,true);
}
// Destroys the scrolling text box: its lines front to back, then the component
ScrollingTextComponent::~ScrollingTextComponent() { ee_won_scrolltext_free(this->mScroll); }
// ---- the EE lobby glue (EELobbyGlueHost.cpp's until R6 WON round 54; ee_game won_glue.rs answers the rest first):
// the EE text resources' loader (its 73 strings are eeresource.rs's rows; a read that throws is kept and the loader
// rethrows it, never through a Rust frame), the lobby's root window manager, the resource table's factories, the
// game's statics, the server and the lobby action; the EE lobby game's host (the game and its slots are eegame.rs's)
static intptr_t EELobbyResourceHost(EeWonEeResOp inOp, void* inTable, intptr_t a, intptr_t b, intptr_t c)
{
    switch (inOp) {
    case EeWonEeResOp::Config: return WON_GUARDED(static_cast<ResourceConfigTable*>(inTable)->SafeGetConfig(reinterpret_cast<const char*>(a)));
    case EeWonEeResOp::Read: return WON_GUARDED_V(*static_cast<GUIString*>(ee_won_eeresource_string((size_t)a)) = reinterpret_cast<ResourceConfig*>(b)->SafeGetString(reinterpret_cast<const char*>(c)));
    }
    return 0;
}
static void EELobbyResource_Load(ResourceConfigTable* inTable) { WonRethrow(ee_won_eeresource_load(inTable, 73, EELobbyResourceHost)); }
// the game's actions the lobby posts to the user interface: one function to call (vtable 0x84c6c4; the queue's Rust
// calls it, actions_ffi.rs LobbyAction)
class EEALobbyAction : public EEAction {
public:
    EEALobbyAction(void (*inFunc)()) : mFunc(inFunc) { this->mClass = kEEActionLobbyCall; }
    void (*mFunc)();                        // +0x0c
};
static_assert(offsetof(EEALobbyAction, mFunc) == sizeof(EEAction), "screens actions_ffi.rs LobbyAction");
template <EeWonLobbyCtlKind K> static Component* EELobbyNewCtrl() { return LobbyNewCtrl(K); }
// a saved game's options (won_glue.rs reads them in its header)
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Winvalid-offsetof"
static_assert(offsetof(EEPSaveGameHeader, mGameOptions) == (sizeof(EeGameSaveHeaderFields) + 7) / 8 * 8, "won_glue.rs SAVE_HEADER_OPTIONS_AT");
#pragma clang diagnostic pop

static EEGameOptionsPlayer sEELobbyPlayer; // the game player being made (EELobbyFillPlayers' local)
static EEGameOptionsPlayer sEELobbyHostMe; // the host's player
static UWideString sEELocalAddress; // the local address handed out
static ResourceConfigTablePtr sEELobbyResources;
static SmartPtr<PlatWindowManager> gEELobbyRootWindow; // the lobby's window manager (eewindow.rs)
static intptr_t FindHeldDialog(ComponentConfig* inConfig, EeWonLobbyDlgKind inKind, const char* inName, int inLine)
{
    SmartPtr<Component> aPtr;
    SafeGetDialog(inConfig, aPtr, inKind, inName, "EELobbyInit.cpp", inLine);
    if (aPtr.get() != NULL) aPtr->AddRef();
    return (intptr_t)aPtr.get();
}
// port: the game window's events the lobby passes on while it owns the event loop: the game window's own
static void EELobbyForwardEvent(const PlatInputEvent& e) { ee_screens_ui_event(e.mType, e.mKey.mVirtualKey, e.mText.mText, e.mText.mCursor, e.mText.mLength); }

static intptr_t GlueHost(EeWonEeGlueOp inOp, intptr_t a, intptr_t b, intptr_t, intptr_t, intptr_t, intptr_t)
{
    typedef EeWonEeGlueOp Op;
    switch (inOp) {
    case Op::SetProductName: if (gLobbyData.get() != NULL) gLobbyData->InitAuth(L"EEAOC", NULL); return 0;
    case Op::LobbyWindow: return (intptr_t)GetLobbyWindow();
    case Op::RootNew: gEELobbyRootWindow = new PlatWindowManager;
        return (intptr_t)gEELobbyRootWindow->mRust; // (won_glue.rs keeps it for the renderer)
    case Op::RootNoPopupWindows: gEELobbyRootWindow->SetPopupsInOwnWindow(false); return 0;
    case Op::RootAddJpg: JPGDecoder::Add(&gEELobbyRootWindow->mImageDecoder); return 0;
    case Op::RootAddPng: PNGDecoder::Add(&gEELobbyRootWindow->mImageDecoder); return 0;
    case Op::RootSetEventForward: gEELobbyRootWindow->SetEventForward(EELobbyForwardEvent); return 0;
    case Op::ScreenHold: return (intptr_t)LobbyGetContainer()->CreateRef();
    case Op::RootCloseAll: gEELobbyRootWindow->CloseAllWindows(); return 0;
    case Op::GlueLobbyShutdown: LobbyShutdown(); return 0;
    case Op::RootClear: gEELobbyRootWindow = NULL; return 0;
    case Op::HostMe: return (intptr_t)&sEELobbyHostMe;
    case Op::ServerNew: gCommunications = new EEServer(UWideString("TestGame"), gGamePreferences.mSettings.GetNetworkAdapter(), 0, 0, false, false); return 0;
    case Op::ProtocolLocalAddress: return (intptr_t)&reinterpret_cast<NEProtocol*>(a)->GetLocalAddress((unsigned long)b);
    case Op::GameAddressSet: sEELocalAddress = reinterpret_cast<LobbyGame*>(a)->GetAddress().GetHostString(true).c_str(); return 0;
    case Op::GameAddressRef: return (intptr_t)&sEELocalAddress;
    case Op::FactoryGame: LobbyGame::SetGameFactory(EELobbyNewGame); return 0;
    case Op::FactoryPlayer: LobbyPlayer::SetPlayerFactory([]() { return new LobbyPlayer(EeWonModelKind::EePlayer); }); return 0;
    case Op::ResInit: sEELobbyResources = new ResourceConfigTable; sEELobbyResources->RegisterGlueResourceFunc(EELobbyResource_Load); return 0;
    case Op::ResAllocGameOptions: sEELobbyResources->AddAllocator("GameOptionsCtrl", NewConfigOf<EeWonCfgKind::Container>, EELobbyNewCtrl<EeWonLobbyCtlKind::GameOptions>); return 0;
    case Op::ResAllocPlayerOptions: sEELobbyResources->AddAllocator("PlayerOptionsCtrl", NewConfigOf<EeWonCfgKind::Container>, EELobbyNewCtrl<EeWonLobbyCtlKind::PlayerOptions>); return 0;
    case Op::ResAllocColorButton: sEELobbyResources->AddAllocator("EELobbyColorButton", NewConfigOf<EeWonCfgKind::Button>, (ResourceConfigTable::ComponentFactory)ee_won_eecolor_new_button); return 0;
    case Op::ResAllocFileDialog: sEELobbyResources->AddAllocator("EELobbyFileDialog", NewConfigOf<EeWonCfgKind::Dialog>, NewLobbyDialog<EeWonLobbyDlgKind::File>); return 0;
    case Op::ResAllocConnectDialog: sEELobbyResources->AddAllocator("EELobbyConnectDialog", NewConfigOf<EeWonCfgKind::Dialog>, NewLobbyDialog<EeWonLobbyDlgKind::Connect>); return 0;
    // EELobbyAddResources: the LobbyGlobal section with the lobby music
    case Op::ResAddMusic: sEELobbyResources->AddConfig("LobbyGlobal", NULL)->AddSound("LobbyMusic", (Sound*)ee_won_eesound_music()); return 0;
    case Op::ResAddLoader: LobbyAddComponentLoader(sEELobbyResources.mPtr, [](ComponentConfig* c) { ee_won_eeglue_call(EeWonEeGlueCall::GetComponents, (intptr_t)c, 0, 0); }); return 0;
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
// the EE factory's game (the Rust game's options and slots)
LobbyGame* EELobbyNewGame() { return new LobbyGame(EELobbyGameHost); }
}
