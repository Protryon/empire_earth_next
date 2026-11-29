// UNIT-FLAGS: -O2 -MD -GR -GX -DEE_DINKUM_SXL233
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
#include "ee/wonapi/WONLobbyImageButton.h"
#include "ee/wonapi/WONLobbyCrossPromotion.h"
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
#include "ee/wonapi/WONLobbyControls.h"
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
class ChatLink : public TextLink {
public:
    explicit ChatLink(const EeWonLobbyCtlLink& l); // the original's five constructors, by kind (chatlink.rs)
    virtual bool IsLink() { return this->mEnabled; } // whether the link can still be clicked
    int mKind; // 0x48: kind (0 room, 1 accept, 2 reject, 3 client, 4 friend, 5 friend's location)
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
static_assert(offsetof(TextListItem, mText) == EE_WON_TEXT_ITEM_TEXT_AT &&
              offsetof(ChatCommandParser, mParser) == EE_WON_CHAT_PARSER_AT, "lobbytext.rs");
#pragma clang diagnostic pop
static std::string sEELobbyBytes;
static TextSegmentBase* sEELobbyFmtLinks[3];
static Font* sEELobbyFmtFonts[3];
static SmartPtr<LobbyEvent> sEELobbyEvent;
static const EeWonLobbyCtlFormat* Fmt(intptr_t inFormat) { return reinterpret_cast<const EeWonLobbyCtlFormat*>(inFormat); }

static intptr_t SmallOp(Container* inCtl, EeWonLobbyCtlOp inOp, intptr_t a, intptr_t b, intptr_t c);

static intptr_t ChatOp(Container* inCtl, EeWonLobbyCtlOp inOp, intptr_t a, intptr_t b, intptr_t c)
{
    typedef EeWonLobbyCtlOp Op;
    ChatLink* aLink = reinterpret_cast<ChatLink*>(a);
    TextArea* anOutput = reinterpret_cast<TextArea*>(a);
    switch (inOp) {
    // EvGet's chat link of a WONGUI event (lobbyevt.rs reads the lobby events' members; hostops.rs picks the field)
    case Op::EvTlaLink: return (intptr_t)dynamic_cast<ChatLink*>(reinterpret_cast<ComponentEvent*>(a)->GetItem<TextSegmentBase>());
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
    case Op::TextAreaFont: return (intptr_t)anOutput->mFont.get();
    case Op::TextAreaLinkFont: return (intptr_t)anOutput->mLinkFont.get();
    case Op::TextAreaAddSegment: anOutput->AddSegment(Txt(b), (int)c, true); return 0;
    case Op::TextAreaLineBreak: anOutput->LineBreak((int)b); return 0;
    case Op::TextAreaReset: anOutput->Reset(b != 0); return 0;
    case Op::RoomChatParser: return (intptr_t)LobbyGetRoomChatParser((int)a);
    case Op::DeliverFriendAction: inCtl->DeliverEvent(FriendActionEvent((int)a, reinterpret_cast<LobbyFriend*>(b), (int)c), false); return 0;
    case Op::DeliverJoinFriendsRoom: inCtl->DeliverEvent(JoinFriendsRoomEvent(reinterpret_cast<LobbyFriend*>(a)), false); return 0;
    case Op::DeliverJumpToRoom: inCtl->DeliverEvent(JumpToRoomEvent(aLink->mText, aLink->mGroupId, aLink->mAddress), false); return 0;
    case Op::DeliverAcceptClient: inCtl->DeliverEvent(AcceptClientEvent(reinterpret_cast<LobbyClient*>(a), b != 0), false); return 0;
    default: return SmallOp(inCtl, inOp, a, b, c);
    }
    return 0;
}

// ---- the small controls' ops

static intptr_t SmallOp(Container* inCtl, EeWonLobbyCtlOp inOp, intptr_t a, intptr_t b, intptr_t c)
{
    typedef EeWonLobbyCtlOp Op;
    TextListItem* aText = reinterpret_cast<TextListItem*>(a);
    ComboBox* aCombo = reinterpret_cast<ComboBox*>(a);
    InputBox* anInput = reinterpret_cast<InputBox*>(a);
    Label* aLabel = reinterpret_cast<Label*>(a);
    switch (inOp) {
    case Op::DeliverQueryGroups:
        inCtl->DeliverEvent(QueryServerGroupsEvent(IPAddr::FromValue(ee_won_ipaddr_clone((const EeWonIpAddr*)a))), false);
        return 0;
    case Op::ItemSetImageRes: aText->mImage = b < 0 ? NULL : ResImage(b); return 0;
    case Op::ItemSetFont: aText->mFont = reinterpret_cast<Font*>(b); return 0;
    case Op::LabelSetUserWelcome:
        aLabel->SetText(LobbyFormatString(LOBBY_STRING(InternetQuickPlay_UserWelcome_String), LobbyUserText(reinterpret_cast<LobbyUserInfo*>(b), 0)), true);
        return 0;
    case Op::DeliverQuickPlay: inCtl->DeliverEvent(QuickPlayEvent((int)a), false); return 0;
    case Op::ComboAddUserName: return (intptr_t)aCombo->AddString(LobbyGetUserNameAt((size_t)b), -1);
    case Op::ComboSetTextFlag: aCombo->SetText(Txt(b), c != 0); return 0;
    case Op::DeliverLogin: inCtl->DeliverEvent(LoginEvent(anInput->GetText(), reinterpret_cast<Button*>(b)->IsChecked(), reinterpret_cast<ComboBox*>(c)->mEdit.mPtr->GetText()), false); return 0;
    case Op::AuthContext: return (intptr_t)GetLobbyAuthContext();
    case Op::InputSetAuthName:
        anInput->SetText(GUIString(reinterpret_cast<AuthContext*>(b)->GetName()), true);
        return 0;
    case Op::AuthPassword: return Held(GUIString(reinterpret_cast<AuthContext*>(a)->GetPassword()));
    case Op::DeliverUpdateAccount: inCtl->DeliverEvent(UpdateAccountEvent(anInput->GetText(), reinterpret_cast<InputBox*>(b)->GetText(), reinterpret_cast<Button*>(c)->IsChecked()), false); return 0;
    case Op::DeliverLostPassword: inCtl->DeliverEvent(GetLostPasswordEvent(aCombo->mEdit->GetText()), false); return 0;
    case Op::DeliverLostUserName: inCtl->DeliverEvent(GetLostUserNameEvent(anInput->GetText()), false); return 0;
    case Op::BrowserGoLoginHelp:
        reinterpret_cast<BrowserComponent*>(a)->Go(ComponentConfig::GetResourceFile("help/loginhelp.html"), false, 0, -1);
        return 0;
    case Op::LabelSetData: aLabel->SetText(Txt(b), true); return 0;
    case Op::HttpDocIsMotd: return reinterpret_cast<RustServerOp*>(a)->GetNum(EE_WON_HTTPDOC_TYPE) == HTTPDocType_MOTD ? 1 : 0;
    case Op::BrowserShowFiles: reinterpret_cast<BrowserComponent*>(a)->ShowFiles(std::string((const char*)reinterpret_cast<const EeWonLobbyCtlFiles*>(b)->sys, reinterpret_cast<const EeWonLobbyCtlFiles*>(b)->sys_len), std::string((const char*)reinterpret_cast<const EeWonLobbyCtlFiles*>(b)->game, reinterpret_cast<const EeWonLobbyCtlFiles*>(b)->game_len), true); return 0;
    case Op::ScreenShow: reinterpret_cast<ScreenContainer*>(a)->ShowScreen(reinterpret_cast<Component*>(b), c != 0); return 0;
    case Op::ListSelGame: return (intptr_t)reinterpret_cast<ServerListCtrl*>(a)->GetSelGame();
    case Op::DeliverDirectConnect: inCtl->DeliverEvent(ChangeDirectConnectEvent((int)a, reinterpret_cast<LobbyGame*>(b)), false); return 0;
    case Op::LabelSetFormat3: aLabel->SetText(LobbyFormatString3(Txt(b), Txt(reinterpret_cast<const intptr_t*>(c)[0]), Txt(reinterpret_cast<const intptr_t*>(c)[1]), Txt(reinterpret_cast<const intptr_t*>(c)[2])), true); return 0;
    default: break;
    }
    return 0;
}

// ---- the config readers: the lobby controls' config kinds (R6 WON lobby/net round 40: ChatCtrlConfig ..
// CreditsDialogConfig, once nine classes in four units); their bodies are lobbycfgrd.rs's (R6 WON round 33) over
// these statements. The game list's header and column count are the config's two slots (compcfg.rs).

struct LobbyListCfg { MultiListHeader* mHeader; int mNumColumns; }; // ServerListCtrlConfig's members
static LobbyListCfg* LobbyListCfgOf(ComponentConfig* c) { return reinterpret_cast<LobbyListCfg*>(ee_won_cc_slots(c->mCfg)); }
template<class T> static T* LobbyCfgComp(ComponentConfig* inConfig) { return static_cast<T*>(inConfig->mComponent.get()); }
bool CfgKindV24(ComponentConfig* c, EeWonCfgKind k, const std::string& key); // the base kind's walk (WONCfgTable.inl)
bool CfgOwnNamed(ComponentConfig* c, const std::string& k, int& v);           // the base's named values (WONCompCfg.inl)
static intptr_t CfgAddColumn(ServerListCtrl* inList, const std::string& inName) { return inList->Cfg(EeWonLobbyCtlCfg::AddColumn, (intptr_t)inName.data(), (intptr_t)inName.size()); }
static intptr_t CreditsAddLine(LobbyRustDialog* inCredits, const GUIString& inLine, Component* inComponent, intptr_t inColor) { return inCredits->LCall(EeWonLobbyDlgCall::AddLine, (intptr_t)&inLine, (intptr_t)inComponent, (intptr_t)(uint32_t)inColor); }
static std::string sCfgRdPath; // HOMELOCATION's path
static intptr_t CfgRdHost(void* inCfg, EeWonLobbyCfgRdOp inOp, intptr_t a, intptr_t b, intptr_t cc)
{
    typedef EeWonLobbyCfgRdOp Op;
    ComponentConfig* c = static_cast<ComponentConfig*>(inCfg);
    LobbyListCfg* sl = LobbyListCfgOf(c);
    ServerListCtrl* aList = LobbyCfgComp<ServerListCtrl>(c);
    switch (inOp) {
    case Op::ReadString: return WON_GUARDED(Held(c->ReadString(false)));
    case Op::ReadColor: return WON_GUARDED(c->ReadColor());
    case Op::ReadInt: return WON_GUARDED(c->ReadInt());
    case Op::EnsureComma: return WON_GUARDED_V(c->EnsureComma());
    case Op::EndOfString: return WON_GUARDED(c->EndOfString());
    case Op::FindNamed: return WON_GUARDED(c->Fn386860(std::string((const char*)a)));
    case Op::FindNamedText: return WON_GUARDED(c->Fn386860((std::string)Txt(a)));
    case Op::TextRelease: ((GUIStringData*)a)->Release(); return 0;
    case Op::TextNameIndex: return (intptr_t)(ee_won_gui_cfg_name((int)b, ((GUIStringData*)a)->mText, ((GUIStringData*)a)->mLength, sizeof(wchar_t)));
    case Op::TextIsNoCase: return (Txt(a).CompareNoCase((const char*)b, 0) == 0) ? 1 : 0;
    case Op::Throw: return WON_GUARDED_V(throw ConfigObjectException(std::string((const char*)a)));
    case Op::ThrowWithText: return WON_GUARDED_V(throw ConfigObjectException(std::string((const char*)a) + (std::string)Txt(b)));
    case Op::Base: return WON_GUARDED(CfgKindV24(c, (EeWonCfgKind)b, *(const std::string*)a));
    case Op::ChatSetField: LobbyCfgComp<ChatCtrl>(c)->SetField((int)a, b); return 0;
    case Op::RoomSetPrefixRead: return WON_GUARDED_V(LobbyCfgComp<RoomLabelCtrl>(c)->SetField(0, Dat(c->ReadString(false))));
    case Op::RoomSetField: LobbyCfgComp<RoomLabelCtrl>(c)->SetField((int)a, b); return 0;
    case Op::RoomSetFieldBoolRead: return WON_GUARDED_V(LobbyCfgComp<RoomLabelCtrl>(c)->SetField((int)a, c->ReadBool()));
    case Op::ServerNamedBase: return WON_GUARDED(CfgOwnNamed(c, *(const std::string*)a, *(int*)b));
    case Op::ServerCfg: return (intptr_t)(aList->Cfg((EeWonLobbyCtlCfg)a, b));
    case Op::ServerPushColumn: return (intptr_t)(aList->Cfg(EeWonLobbyCtlCfg::PushColumn, a, b));
    case Op::ServerAddColumnText: return (intptr_t)(CfgAddColumn(aList, (std::string)Txt(a)));
    case Op::ServerAddGameOption: LobbyAddGameOption(Txt(a), Txt(b), false); return 0;
    case Op::AsMultiList: return (intptr_t)(dynamic_cast<MultiListArea*>((Component*)a));
    case Op::ServerHeaderFrom: return (intptr_t)(sl->mHeader = dynamic_cast<MultiListHeader*>((Component*)a));
    case Op::ServerHeaderIsNull: return (sl->mHeader == NULL) ? 1 : 0;
    case Op::ReadCombo: return WON_GUARDED(SafeConfigGetComponent<ComboBox*>(c->ReadComponent(), "ComboBox"));
    case Op::ServerColumnsInc: ((MultiListArea*)a)->SetNumColumns(++sl->mNumColumns); return 0;
    case Op::ServerNumColumns: return (intptr_t)(sl->mNumColumns);
    case Op::ListDynamicColumn: ((MultiListArea*)a)->SetDynamicSizeColumn((int)b); return 0;
    case Op::ListColumnWidth: ((MultiListArea*)a)->SetColumnWidth((int)b, (int)cc, false); return 0;
    case Op::ServerHeaderSetColumnItem: sl->mHeader->SetColumnItem(sl->mNumColumns - 1, (Component*)a); return 0;
    case Op::BrowserPathRead: return WON_GUARDED_V(sCfgRdPath = (std::string)c->ReadString(false));
    case Op::BrowserPathIsFile: return WON_GUARDED(ee_won_url_kind(reinterpret_cast<const uint8_t*>(sCfgRdPath.data()), sCfgRdPath.size()) == EE_WON_URL_FILE); // URL(path).GetType()
    case Op::BrowserPathResolve: return WON_GUARDED_V(sCfgRdPath = ComponentConfig::GetResourceFile(sCfgRdPath));
    case Op::BrowserSetHome: return WON_GUARDED_V(LobbyCfgComp<GameBrowserCtrl>(c)->SetHomeLocation(sCfgRdPath));
    case Op::CrossDefaultImageRead: return WON_GUARDED_V(LobbyCfgComp<CrossPromotionButton>(c)->SetDefaultImage(c->ReadImage(false)));
    case Op::CrossDefaultBrowseRead: return WON_GUARDED_V(LobbyCfgComp<CrossPromotionButton>(c)->SetDefaultBrowse(c->ReadString(false)));
    case Op::ImageTextFontRead: return WON_GUARDED_V(LobbyCfgComp<ImageTextButton>(c)->mFont = c->ReadFont());
    case Op::ImageTextTextRead: return WON_GUARDED_V(LobbyCfgComp<ImageTextButton>(c)->mText = c->ReadString(false));
    case Op::ImageTextBrowseRead: return WON_GUARDED_V(LobbyCfgComp<ImageTextButton>(c)->mBrowse = c->ReadString(false));
    case Op::CreditsAddLine: return WON_GUARDED(CreditsAddLine(LobbyCfgComp<LobbyRustDialog>(c), GUIString((GUIStringData*)a), c->Fn386860(std::string("DialogComponent")), b));
    }
    return 0;
}
// a lobby control kind's Virtual24 (WONCfgTable.inl) and the game list kind's GetNamedValue (WONCompCfg.inl)
bool LobbyCfgV24(ComponentConfig* c, const std::string& k) { return WonRethrow(ee_won_lobbycfgrd_call(c, CfgRdHost, EeWonLobbyCfgRdCall::OfKind, (intptr_t)k.data(), (intptr_t)k.size(), (intptr_t)&k, (intptr_t)c->mKind)) != 0; }
bool LobbyCfgNamed(ComponentConfig* c, const std::string& k, int& v) { return WonRethrow(ee_won_lobbycfgrd_call(c, CfgRdHost, EeWonLobbyCfgRdCall::ServerListNamed, (intptr_t)k.data(), (intptr_t)k.size(), (intptr_t)&k, (intptr_t)&v)) != 0; }


// a control's slot looked up in its config as its type (the original's lookups)
template <class T> static Component* FindAs(ComponentConfig* inConfig, const EeWonLobbyCtlSlot* inSlot)
{
    T* aComponent = dynamic_cast<T*>(ComponentConfigGet(inConfig, inSlot->name));
    if (aComponent == NULL)
        ComponentConfigMissing(inSlot->name, inSlot->file, inSlot->line);
    return aComponent;
}

static Component* FindSlot(ComponentConfig* inConfig, const EeWonLobbyCtlSlot* inSlot)
{
    typedef EeWonLobbyCtlType T;
    switch (inSlot->ty) {
    case T::Button: return FindAs<Button>(inConfig, inSlot);
    case T::Label: return FindAs<Label>(inConfig, inSlot);
    case T::Combo: return FindAs<ComboBox>(inConfig, inSlot);
    case T::Input: return FindAs<InputBox>(inConfig, inSlot);
    case T::Browser: return FindAs<BrowserComponent>(inConfig, inSlot);
    case T::MultiList: return FindAs<MultiListArea>(inConfig, inSlot);
    case T::Image: return FindAs<ImageComponent>(inConfig, inSlot);
    case T::Container: return FindAs<Container>(inConfig, inSlot);
    case T::Component: return FindAs<Component>(inConfig, inSlot);
    case T::ColorButton: return FindAs<EELobbyColorButton>(inConfig, inSlot);
    case T::TextArea: return FindAs<TextArea>(inConfig, inSlot);
    case T::TreeArea: return FindAs<TreeArea>(inConfig, inSlot);
    case T::ListArea: return FindAs<ListArea>(inConfig, inSlot);
    case T::ScreenContainer: return FindAs<ScreenContainer>(inConfig, inSlot);
    case T::ServerListCtrl: return FindAs<ServerListCtrl>(inConfig, inSlot);
    }
    return NULL;
}

// the lobby controls' host (LobbyCtrlHost.cpp's and this unit's until WON lobby/net 43): each op the original's
// statements on a control, a row, a text, a graphics context or a lobby global, with no decision (the model's, the
// events', the rows' and the widgets' Rust objects answer theirs before it: lobbyctl.rs)
static intptr_t LobbyCtrlHost(void* inCtx, EeWonLobbyCtlOp inOp, intptr_t a, intptr_t b, intptr_t c)
{
    typedef EeWonLobbyCtlOp Op;
    // the shell (a LobbyRustCtrl or a LobbyRustDialogCtrl) as its Container
    Container* inCtl = static_cast<Container*>(inCtx);
    Component* aComp = reinterpret_cast<Component*>(a);
    ListArea* aList = reinterpret_cast<ListArea*>(a);
    Graphics* g = reinterpret_cast<Graphics*>(a);
    ComboBox* aCombo = reinterpret_cast<ComboBox*>(a);
    TextListItem* aText = static_cast<TextListItem*>(reinterpret_cast<ListItem*>(a));
    ComponentEvent* anEvent = reinterpret_cast<ComponentEvent*>(a);
    Label* aLabel = reinterpret_cast<Label*>(a);
    BrowserComponent* aBrowser = reinterpret_cast<BrowserComponent*>(a);
    LobbyClient* aClient = reinterpret_cast<LobbyClient*>(a);
    switch (inOp) {
    case Op::Find:
        return (intptr_t)FindSlot(reinterpret_cast<ComponentConfig*>(a), ee_won_lobbyctl_slot((uint32_t)b));
    case Op::FindOptional: {
        const EeWonLobbyCtlSlot* aSlot = ee_won_lobbyctl_slot((uint32_t)b);
        Component* aFound = reinterpret_cast<ComponentConfig*>(a)->Fn386860(aSlot->name);
        return aSlot->ty == EeWonLobbyCtlType::Component ? (intptr_t)aFound : (intptr_t)dynamic_cast<Button*>(aFound);
    }
    case Op::AddRef: reinterpret_cast<RefCount*>(a)->AddRef(); return 0;   // (when the Rust does not answer it)
    case Op::Release: reinterpret_cast<RefCount*>(a)->Release(); return 0;
    case Op::EventIsSelectedItem: return anEvent->GetItem<ListItem>() == static_cast<ListArea*>(anEvent->GetComponent())->GetSelItem() ? 1 : 0;
    case Op::BrowserBackEnabled: return aBrowser->BackButtonEnabled() ? 1 : 0;
    case Op::BrowserForwardEnabled: return aBrowser->ForwardButtonEnabled() ? 1 : 0;
    case Op::BrowserStopEnabled: return aBrowser->StopButtonEnabled() ? 1 : 0;
    case Op::BrowserFind:
        aBrowser->FindStr(reinterpret_cast<InputBox*>(b)->GetText(), (c & 1) != 0, (c & 2) != 0);
        return 0;
    case Op::BrowserReset: aBrowser->Reset(); return 0;
    case Op::BrowserGoHome: aBrowser->Go(static_cast<GameBrowserCtrl*>(static_cast<LobbyRustCtrl*>(inCtl))->mHomeLocation, false, 0, -1); return 0;
    case Op::BrowserBack: aBrowser->Back(); return 0;
    case Op::BrowserForward: aBrowser->Forward(); return 0;
    case Op::BrowserStop: aBrowser->Stop(); return 0;
    case Op::BrowserRefresh: aBrowser->Refresh(); return 0;
    case Op::LabelSetBrowserStatus:
        aLabel->SetText(reinterpret_cast<BrowserComponent*>(b)->GetCurStatus(), true);
        return 0;
    // ButtonSetText / LabelSetText: their strings come as resource rows (lobbyctl.rs string_row: ButtonSetRes,
    // LabelSetRes, below)
    case Op::DeliverClientAction:
        inCtl->DeliverEvent(ClientActionEvent((int)a, (int)b, reinterpret_cast<LobbyClient*>(c)), false);
        return 0;
    case Op::BroadcastWhisper:
        LobbyBroadcastEvent(SetChatInputEvent(2, aClient->GetName(), (int)b, false), true);
        return 0;
    case Op::ButtonOf: return (intptr_t)dynamic_cast<Button*>(aComp);
    case Op::ComboShowTabSelect: aCombo->SetTextAndSel(LobbyGetTabSelect(), false); return 0;
    case Op::SaveTabSelect: LobbySetTabSelect(aCombo->mEdit->GetText()); return 0;
    case Op::SaveLanName: LobbySetLanName(aCombo->mEdit->GetText()); return 0;
    case Op::ComboAddLanName: aCombo->AddString(LobbyGetLanNameAt((size_t)b), -1); return 0;
    case Op::ComboShowLanName: aCombo->SetTextAndSel(LobbyGetLanName(), true); return 0;
    case Op::LabelSetLocalAddress: aLabel->SetText(IPAddr::GetLocalAddr().GetHostString(true), true); return 0;
    case Op::BroadcastLobbyEvent: LobbyBroadcastLobbyEvent((int)a, b != 0); return 0;
    case Op::ResetNetworkAdapter: LobbySetNetworkAdapter(LobbyGetNetworkAdapter()); return 0;
    case Op::CurrentScreen: return (intptr_t)LobbyGetCurrentScreen();
    case Op::BroadcastDown: aComp->BroadcastEventDown(new LobbyEvent((int)b)); return 0;
    case Op::OnLoginScreen: return LobbyOnLoginScreen() ? 1 : 0;
    case Op::OnLanScreen: return LobbyOnLanScreen() ? 1 : 0;
    // IconSetImage: its picture comes as a resource row (rows.rs icon_res)
    case Op::IconSetRes: reinterpret_cast<ImageComponent*>(a)->SetImage(gLobbyResources[b].mImage.get()); return 0;
    case Op::PublicAddressValid: return LobbyGetPublicAddress().IsValid() ? 1 : 0;
    case Op::LabelSetPublicAddress: aLabel->SetText(LobbyGetPublicAddress().GetHostString(true), true); return 0;
    // EELobbyGameOptionsCtrl
    case Op::ReportInvalidType: ComponentConfigMissing(std::string("Invalid type for ") + ee_won_lobbyctl_slot((uint32_t)a)->name, ee_won_lobbyctl_slot((uint32_t)a)->file, 89); return 0;
    case Op::IsButton: return dynamic_cast<Button*>(aComp) != NULL ? 1 : 0;
    case Op::IsCombo: return dynamic_cast<ComboBox*>(aComp) != NULL ? 1 : 0;
    case Op::FillMapTypes: EELobbyFillMapTypeCombo(aCombo); return 0;
    case Op::ComboHasSel: return aCombo->mListArea->GetSelItem() != NULL ? 1 : 0;
    case Op::LabelSetName: aLabel->SetText(EELobbyStr(b)); return 0;
    // EELobbyPlayerOptionsCtrl
    case Op::ComboSetName: aCombo->SetText(EELobbyStr(b)); return 0;
    case Op::ComboSetTextColor: aCombo->mEdit->mTextColor = (unsigned long)b; return 0;
    case Op::MyPlayerReady: return GetMyLobbyPlayer()->GetReady() ? 1 : 0;
    case Op::ColorSetColor: reinterpret_cast<EELobbyColorButton*>(a)->SetColor((int)b); return 0;
    case Op::ColorGetColor: return reinterpret_cast<EELobbyColorButton*>(a)->GetColor();
    // the model's ops are answered by its Rust objects (modelobj.rs) before the host
    // the game list's rows are rows.rs's: their control (the list's grandparent) and their game's address text
    case Op::ListOwnerCtl: return (intptr_t) static_cast<LobbyRustCtrl*>(static_cast<ServerListCtrl*>(aList->mParent->mParent))->mLobbyCtl;
    case Op::GameAddrText: return Held(reinterpret_cast<LobbyGame*>(a)->GetAddress().GetHostAndPortString(true));
    // round 16: the lobby's rows (rows.rs; RustRow and RustTextRow over their Rust states)
    case Op::RowShellNew: return b != 0 ? (intptr_t) static_cast<ListItem*>(new RustTextRow(reinterpret_cast<EeWonRow*>(a))) : (intptr_t) static_cast<ListItem*>(new RustRow(reinterpret_cast<EeWonRow*>(a)));
    // (RowTextPaint, RowTextCalc and RowTextCompare, TextListItem's own virtuals, are ee_won_gui itemobj.rs's: rows.rs)
    case Op::ItemImage: return (intptr_t)aText->mImage.get();
    case Op::ItemFont: return (intptr_t)aText->mFont.get();
    case Op::ItemTextWidth: return reinterpret_cast<Font*>(b)->GetStringWidth(aText->mText, 0, aText->mText.length());
    case Op::ItemTextDraw: reinterpret_cast<Graphics*>(b)->DrawString(aText->mText, Lo(c), Hi(c)); return 0;
    case Op::ImageWidth: return reinterpret_cast<Image*>(a)->GetWidth();
    case Op::ImageHeight: return reinterpret_cast<Image*>(a)->GetHeight();
    case Op::ResImage: return (intptr_t)ResImage(a);
    case Op::DefaultFont: return (intptr_t)aComp->GetDefaultFont();
    case Op::DefaultFontMod: return (intptr_t)aComp->GetDefaultFontMod((int)b, (int)c);
    case Op::FontMod: return (intptr_t)aComp->GetFontMod(reinterpret_cast<Font*>(b), (int)c, 0);
    case Op::ListFont: return (intptr_t)aList->mFont.get();
    case Op::FontHeight: return reinterpret_cast<Font*>(a)->GetHeight();
    case Op::ResImageHeight: return gLobbyResources[a].mImage->GetHeight();
    case Op::ListDeliverPing: aList->DeliverEvent(PingGameEvent(reinterpret_cast<LobbyGame*>(b), true), true); return 0;
    case Op::ListTextColor: return aList->GetTextColor();
    case Op::GfxSelFore:
        return reinterpret_cast<ListArea*>(b)->GetSelColor().GetForegroundColor(*g, (unsigned long)c);
    case Op::GfxSelBack: return reinterpret_cast<ListArea*>(b)->GetSelColor().GetBackgroundColor(*g);
    case Op::GfxDrawResImage: g->DrawImage(ResImage(b), Lo(c), Hi(c)); return 0;
    case Op::GfxDrawText: g->DrawString(Txt(b), Lo(c), Hi(c)); return 0;
    case Op::GfxDrawResText: g->DrawString(ResText(b), Lo(c), Hi(c)); return 0;
    case Op::GfxTextWidth: return g->GetFont()->GetStringWidth(Txt(b));
    // the statements of the cases hostops.rs answers (R6 WONLobby round 29: the ping bars, the rows' counts, the
    // summaries, the filter row, the room events, the event items, the numbers, the saved game dialog)
    case Op::LabelSetFormatRes: reinterpret_cast<Label*>(a)->SetText(LobbyFormatString(ResText(b), Txt(c)), true);
        return 0;
    case Op::LabelSetFormat2Res: reinterpret_cast<Label*>(a)->SetText(LobbyFormatString2(ResText(b), Txt(reinterpret_cast<const intptr_t*>(c)[0]), Txt(reinterpret_cast<const intptr_t*>(c)[1])), true);
        return 0;
    case Op::ComboAddFilterValue: aCombo->AddString(LobbyGetFilterValueAt(Txt(b), (size_t)c), -1);
        return 0;
    case Op::DeliverJoinRoomAt: inCtl->DeliverEvent(JoinRoomEvent(IPAddr::FromValue(ee_won_ipaddr_clone((const EeWonIpAddr*)a)), (unsigned long)b), false);
        return 0;
    case Op::DeliverCreateRoomAt: inCtl->DeliverEvent(CreateRoomEvent(IPAddr::FromValue(ee_won_ipaddr_clone((const EeWonIpAddr*)a))), false);
        return 0;
    case Op::DeliverCreateRoomAny: inCtl->DeliverEvent(CreateRoomEvent(IPAddr()), false);
        return 0;
    case Op::LabelSetPercentText: reinterpret_cast<Label*>(a)->SetText(LobbyFormatString(EE_LOBBY_STRING(gEELobbyPlayerOptionsCtrl_TransferPercent), Txt(b)));
        return 0;
    case Op::FileDialogGet: return (intptr_t)EELobbyGetFileDialog();
    case Op::FileDialogListSaves: reinterpret_cast<LobbyRustDialog*>(a)->LCall(EeWonLobbyDlgCall::FileListFiles, (intptr_t)std::string(EELobbyFn2988E9()).c_str(), (intptr_t)".ees");
        return 0;
    case Op::GameCompareAddress:
        return reinterpret_cast<LobbyGame*>(a)->GetAddress().StringCompare(reinterpret_cast<LobbyGame*>(b)->GetAddress());
    case Op::DeliverGameAction: inCtl->DeliverEvent(GameActionEvent(7, reinterpret_cast<LobbyGame*>(a)), false); return 0;
    case Op::DeliverJoinGame: inCtl->DeliverEvent(JoinGameEvent(reinterpret_cast<LobbyGame*>(a)), false); return 0;
    case Op::ButtonSetRes: reinterpret_cast<Button*>(a)->SetText(ResText(b), true); return 0;
    case Op::LabelSetRes: reinterpret_cast<Label*>(a)->SetText(ResText(b), true); return 0;
    case Op::ComboInsertNoFilter:
        aCombo->InsertItem(new TextListItem(LOBBY_STRING(ServerListCtrl_NoFilter_String), reinterpret_cast<Font*>(b)), -1);
        return 0;
    case Op::ComboItem: return (intptr_t)aCombo->mListArea->GetItem((int)b);
    case Op::ComboCount: return aCombo->mListArea->GetNumItems();
    case Op::ComboItemPos: return aCombo->mListArea->GetItemPos(reinterpret_cast<ListItem*>(b));
    case Op::ComboUpdateItem: aCombo->UpdateItem(reinterpret_cast<TextListItem*>(b)); return 0;
    case Op::ComboSetText: aCombo->SetText(Txt(b), true); return 0;
    case Op::ComboAddString: return (intptr_t)aCombo->AddString(Txt(b), -1);
    case Op::ComboSelectEnd: aCombo->mEdit->SelectRange(-1, 0); return 0;
    // the statements of the compound cases hostops.rs composes in the game (R6 WON round 35)
    case Op::BytesOfHttpDocSys: sEELobbyBytes = reinterpret_cast<RustServerOp*>(a)->GetBytes(EE_WON_HTTPDOC_PATH, HTTPDocOwner_Sys); return 0;
    case Op::BytesOfHttpDocGame: sEELobbyBytes = reinterpret_cast<RustServerOp*>(a)->GetBytes(EE_WON_HTTPDOC_PATH, HTTPDocOwner_Game); return 0;
    case Op::BytesLen: return (intptr_t)sEELobbyBytes.length();
    case Op::BytesCopy: memcpy(reinterpret_cast<char*>(a), sEELobbyBytes.data(), (size_t)b); return 0;
    case Op::BytesDrop: std::string().swap(sEELobbyBytes); return 0;
    case Op::FmtSetLink: sEELobbyFmtLinks[a] = reinterpret_cast<ChatLink*>(b); return 0;
    case Op::FmtSetFont: sEELobbyFmtFonts[a] = reinterpret_cast<Font*>(b); return 0;
    case Op::FmtLinks: return (intptr_t)sEELobbyFmtLinks;
    case Op::FmtAppend: LobbyAppendFormattedText(reinterpret_cast<TextArea*>(Fmt(a)->output), Txt(Fmt(a)->format), reinterpret_cast<const GUIString* const*>(b), Fmt(a)->num_strings, Fmt(a)->colors, 9, sEELobbyFmtFonts, 3, reinterpret_cast<TextSegmentBase* const*>(c), Fmt(a)->num_links, Fmt(a)->line_break != 0); return 0;
    case Op::EvCreateAccountNew: sEELobbyEvent = CreateAccountEvent(); return 0;
    case Op::EvSetWide: LobbyEvtSetStr(sEELobbyEvent.get(), (LobbyEvtField)a, (std::wstring)reinterpret_cast<InputBox*>(b)->GetText()); return 0;
    case Op::EvSetNarrow: LobbyEvtSetStr(sEELobbyEvent.get(), (LobbyEvtField)a, (std::string)reinterpret_cast<InputBox*>(b)->GetText()); return 0;
    case Op::EvSetNum: LobbyEvtSet(sEELobbyEvent.get(), (LobbyEvtField)a, b); return 0;
    case Op::EvDeliverHeld: inCtl->DeliverEvent(sEELobbyEvent.get(), false); return 0;
    case Op::EvDrop: sEELobbyEvent = NULL; return 0;
    default: return ChatOp(inCtl, inOp, a, b, c);
    }
    return 0;
}

// ---- the controls' shells (LobbyCtrlHost.cpp's until WON lobby/net 43)

// the lobby's rows (rows.rs) call this host with no control
[[maybe_unused]] static const bool sRowHost = (ee_won_lobby_rows_host_register(LobbyCtrlHost), true);

// the originals looked their controls up for a config init only and did not call the base; an event's type goes as
// it is (the Rust chooses the controls' event: evmap.rs). The Dialog shell (QuickPlayCtrl, LoginCtrl): the same.
static void ShellInit(EeWonLobbyCtl* inCtl, ComponentInit& inInit)
{
    if (inInit.mType == 2)
        ee_won_lobbyctl_call(inCtl, EeWonLobbyCtlCall::Init, (intptr_t) static_cast<ComponentConfigInit&>(inInit).mConfig, 0, 0);
}
static void ShellEvent(EeWonLobbyCtl* inCtl, ComponentEvent* inEvent)
{
    ee_won_lobbyctl_call(inCtl, EeWonLobbyCtlCall::RawEvent, (intptr_t)inEvent, inEvent->mEv.kind, inEvent->mEv.comp);
}
LobbyRustCtrl::LobbyRustCtrl(EeWonLobbyCtlKind inKind)
    : mLobbyCtl(ee_won_lobbyctl_new_model(static_cast<Container*>(this), inKind, LobbyCtrlHost)) {}
LobbyRustCtrl::~LobbyRustCtrl() { ee_won_lobbyctl_free(this->mLobbyCtl); }
void LobbyRustCtrl::InitComponent(ComponentInit& inInit) { ShellInit(this->mLobbyCtl, inInit); }
void LobbyRustCtrl::HandleComponentEvent(ComponentEvent* inEvent) { ShellEvent(this->mLobbyCtl, inEvent); }
LobbyRustDialogCtrl::LobbyRustDialogCtrl(EeWonLobbyCtlKind inKind)
    : mLobbyCtl(ee_won_lobbyctl_new_model(static_cast<Container*>(this), inKind, LobbyCtrlHost)) {}
LobbyRustDialogCtrl::~LobbyRustDialogCtrl() { ee_won_lobbyctl_free(this->mLobbyCtl); }
void LobbyRustDialogCtrl::InitComponent(ComponentInit& inInit) { ShellInit(this->mLobbyCtl, inInit); }
void LobbyRustDialogCtrl::HandleComponentEvent(ComponentEvent* inEvent) { ShellEvent(this->mLobbyCtl, inEvent); }
}

// ---- CrossPromotionButton.cpp (merged here in R6 WON lobby and network round 42)
// The instruction keys and the flag and value names this unit compares are ee_won's guiconf tables
// (rust/crates/ee_won_gui/src/guiconf.rs); this unit keeps the reads, the objects and what each entry does.
namespace WONAPI {
// Creates an image button with a text caption in the default font
ImageTextButton::ImageTextButton(const GUIString& text) {
    this->SetComponentFlags(ComponentFlag_GrabBG,true);
    this->mFont=this->GetDefaultFont();
    this->mText=text;
}
// Draws the button image, then its caption in black, shifted one pixel while the button is held down
void ImageTextButton::Paint(Graphics& g) {
    ImageButton::Paint(g);
    int down=this->IsPressed()?1:0;
    g.SetFont(this->mFont.get());
    g.SetColor(0);
    g.DrawString(this->mText,30+down,(this->Height()-this->mFont->GetHeight()-4)/2+down);
}
// Opens the button's web link in the browser when it has one; otherwise lets the click go on as usual
bool ImageTextButton::HandleActivate() {
    if(this->mBrowse.empty()) return true;
    Browse(this->mBrowse);
    return false;
}
// Shows the cross-promotion image and link from the event, or the default image and link when it has none
void CrossPromotionButton::HandleSetCrossPromotion(ComponentEvent* event) {
    if(Image* anImage=(Image*)LobbyEvtGet(event,LobbyEvtField::Image)) {
        this->mImages[ImageButtonType_Normal]=anImage;
        this->mBrowse=GUIString(LobbyEvtStr<std::string>(event,LobbyEvtField::Link));
    } else {
        this->mImages[ImageButtonType_Normal]=this->mDefaultImage;
        this->mBrowse=this->mDefaultBrowse;
    }
    this->Invalidate();
}
// Sets the default promotion image and shows it if the button has no image yet
void CrossPromotionButton::SetDefaultImage(Image* image) {
    this->mDefaultImage=image;
    if(!this->mImages[ImageButtonType_Normal].get())
        this->mImages[ImageButtonType_Normal]=this->mDefaultImage;
}
// Handles set-cross-promotion broadcasts; passes every other event to the base component
void CrossPromotionButton::HandleComponentEvent(ComponentEvent* event) {
    if(event->mEv.kind==LobbyEvent_SetCrossPromotion) this->HandleSetCrossPromotion(event);
    else this->BaseCall(EeWonCompCall::HandleEvent, (intptr_t)event);
}
// Creates the cross-promotion button with an empty caption, listening to lobby broadcasts
CrossPromotionButton::CrossPromotionButton()
    : ImageTextButton(GUIString(""))
{
    this->SubscribeToBroadcast(true);
}

}

// ---- the lobby's small dialogs and options popups (LobbyDialogHost.cpp's until R6 WON lobby/net round 44)
// Adapter list row holding the adapter's host address (RTTI in the global namespace, not WONAPI)
// (its Compare, the default adapter row (host 0) first and the others by their column text, is ee_won_gui itemobj.rs's
// by the item's kind; its mHost a `long`, now 32 bits everywhere, is the record EeWonAdapterItemRec, records.rs)
class NetworkAdapterListItem : public MultiListItem, public EeWonAdapterItemRec {
public:
    NetworkAdapterListItem(int32_t inHost) : EeWonAdapterItemRec{inHost} { this->mKind=EeWonListItemKind::NetAdapter; }
};
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Winvalid-offsetof"
static_assert(offsetof(NetworkAdapterListItem, mHost) == EE_WON_ADAPTER_ITEM_AT, "records.rs's EeWonAdapterItemRec");
#pragma clang diagnostic pop

namespace WONAPI {

static intptr_t LobbyDialogHost(void* inDialog, EeWonLobbyDlgOp inOp, intptr_t a, intptr_t b, intptr_t c);

LobbyRustDialog::LobbyRustDialog(EeWonLobbyDlgKind inKind)
    : mLobbyDlg(ee_won_lobbydlg_new_model(this, inKind, LobbyDialogHost)), mKind(inKind)
{
    // the subclasses' constructors (the status dialog's start tick, the credits' scrolling text) are the Rust's
}

// the controls are released in reverse member order (the original SmartPtr members), before the Dialog base
LobbyRustDialog::~LobbyRustDialog() { ee_won_lobbydlg_free(this->mLobbyDlg); }

// the originals looked their controls up for a config init only and did not call the base
void LobbyRustDialog::InitComponent(ComponentInit& inInit)
{
    if (inInit.mType != 2)
        return;
    this->LCall(EeWonLobbyDlgCall::Init, (intptr_t) static_cast<ComponentConfigInit&>(inInit).mConfig);
}

void LobbyRustDialog::HandleComponentEvent(ComponentEvent* inEvent)
{
    this->LCall(EeWonLobbyDlgCall::RawEvent, (intptr_t)inEvent, inEvent->mEv.kind, inEvent->mEv.comp);
}

const GUIString& LobbyRustDialog::InputText(int inMember)
{
    return reinterpret_cast<InputBox*>(this->LCall(EeWonLobbyDlgCall::Slot, inMember))->GetText();
}

SmartPtr<LobbyGame> LobbyRustDialog::GetGame()
{
    LobbyGame* aHeld = reinterpret_cast<LobbyGame*>(this->LCall(EeWonLobbyDlgCall::GetGame));
    SmartPtr<LobbyGame> aGame(aHeld);
    aHeld->Release(); // the op's reference: the SmartPtr holds the game now
    return aGame;
}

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
    LobbyRustDialog* aDialog = static_cast<LobbyRustDialog*>(inDialog);
    // the dialog itself (the Rust passes the pointer it was made with) or a held control
    Component* aComp = a == (intptr_t)inDialog ? static_cast<Component*>(aDialog) : reinterpret_cast<Component*>(a);
    Button* aButton = reinterpret_cast<Button*>(a);
    Label* aLabel = reinterpret_cast<Label*>(a);
    ListArea* aList = reinterpret_cast<ListArea*>(a);
    MultiListArea* aMulti = reinterpret_cast<MultiListArea*>(a);
    switch (inOp) {
    case Op::Find: {
        ComponentConfig* aConfig = reinterpret_cast<ComponentConfig*>(a);
        const EeWonLobbyDlgSlot* aSlot = reinterpret_cast<const EeWonLobbyDlgSlot*>(b);
        switch (aSlot->ty) {
        case EeWonLobbyDlgType::Input: return (intptr_t)FindHeld<InputBox>(aConfig, aSlot);
        case EeWonLobbyDlgType::Button: return (intptr_t)FindHeld<Button>(aConfig, aSlot);
        case EeWonLobbyDlgType::Label: return (intptr_t)FindHeld<Label>(aConfig, aSlot);
        case EeWonLobbyDlgType::Combo: return (intptr_t)FindHeld<ComboBox>(aConfig, aSlot);
        case EeWonLobbyDlgType::Component: return (intptr_t)FindHeld<Component>(aConfig, aSlot);
        case EeWonLobbyDlgType::Frame: { // a WONFrameComponent kind
            SmartPtr<Component> aPtr;
            SafeGetShell(aConfig, aPtr, EeWonShellKind::WonFrameComponent, aSlot->name, aSlot->file, aSlot->line);
            if (aPtr.get() != NULL) aPtr->AddRef();
            return (intptr_t)aPtr.get();
        }
        case EeWonLobbyDlgType::Browser: return (intptr_t)FindHeld<BrowserComponent>(aConfig, aSlot);
        case EeWonLobbyDlgType::MultiList: return (intptr_t)FindHeld<MultiListArea>(aConfig, aSlot);
        case EeWonLobbyDlgType::List: return (intptr_t)FindHeld<ListArea>(aConfig, aSlot);
        }
        return 0;
    }
    // a held control (the end of the original's SmartPtr)
    case Op::Release: aComp->Release(); return 0;
    case Op::LabelSetNumber: aLabel->SetText(GUIString(std::to_string((int)b).c_str()), true); return 0;
    // the lobby's strings come as resource rows (lobbydlg.rs string_row), the EE game's two as strings
    case Op::LabelSetRes: aLabel->SetText(gLobbyResources[b].mString, true); return 0;
    case Op::ButtonSetRes: aButton->SetText(gLobbyResources[b].mString, true); return 0;
    case Op::LabelSetString: aLabel->SetText(EeString(b), true); return 0;
    case Op::ButtonSetString: aButton->SetText(EeString(b), true); return 0;
    case Op::GameCreate: return HeldOrNull(LobbyGame::CreateGame(static_cast<LobbyGameType>(b)));
    // round 2: the status and OK/Cancel boxes' sizing (the Component base's reads and calls: lobbydlg.rs comp_op)
    case Op::SetVertPad: aLabel->SetVertPad((int)b, (int)c); return 0;
    case Op::LabelSetText: aLabel->SetText(b != 0 ? *reinterpret_cast<const GUIString*>(b) : gEmptyGUIString, true);
        return 0;
    case Op::ButtonSetText: aButton->SetText(*reinterpret_cast<const GUIString*>(b), true); return 0;
    case Op::RootWidth: return GetLobbyRoot()->Width();
    case Op::RootHeight: return GetLobbyRoot()->Height();
    case Op::FontStringWidth: return aLabel->mWrappedText->GetFont()->GetStringWidth(*reinterpret_cast<const GUIString*>(b));
    case Op::FontStringWidthRange: return aLabel->mWrappedText->GetFont()->GetStringWidth(*reinterpret_cast<const GUIString*>(b), 0, reinterpret_cast<const GUIString*>(b)->length());
    case Op::FontCharWidth: return aLabel->mWrappedText->GetFont()->GetCharacterWidth((int)b);
    case Op::FontHeight: return aLabel->mWrappedText->GetFont()->GetHeight();
    case Op::TitleText: return (intptr_t)&aLabel->mWrappedText->GetText();
    // round 3: TOUDialog, BadUserDialog, ChooseNetworkAdapterDialog
    // as text (WON's HTML rendering is not ported)
    case Op::BrowserShowTou: reinterpret_cast<BrowserComponent*>(a)->ShowFiles(LobbyGetSysTOUPath(), LobbyGetGameTOUPath(), false); return 0;
    case Op::BrowserTop: reinterpret_cast<BrowserComponent*>(a)->GetHTMLView()->SetOffsets(0, 0); return 0;
    case Op::HttpDocType: return ((RustServerOp*)LobbyEvtGet(reinterpret_cast<ComponentEvent*>(a), LobbyEvtField::Op))->GetNum(EE_WON_HTTPDOC_TYPE);
    case Op::IdsClear: reinterpret_cast<std::list<unsigned long>*>(a)->clear(); return 0;
    case Op::IdsPush: reinterpret_cast<std::list<unsigned long>*>(a)->push_back((unsigned long)b); return 0;
    case Op::LocalHost: return (intptr_t)WONAPI::IPAddr::GetLocalHost();
    case Op::AdaptersGet: {
        std::list<LobbyNetAddress> anAddresses;
        LobbyGetNetAddresses(anAddresses, true);
        return (intptr_t)new std::vector<LobbyNetAddress>(anAddresses.begin(), anAddresses.end());
    }
    case Op::AdaptersCount: return (intptr_t)reinterpret_cast<std::vector<LobbyNetAddress>*>(a)->size();
    case Op::AdapterHandle: return (intptr_t)(*reinterpret_cast<std::vector<LobbyNetAddress>*>(a))[b].mHandle;
    case Op::AdapterNameLength: return (intptr_t)GUIString((*reinterpret_cast<std::vector<LobbyNetAddress>*>(a))[b].mName).length();
    case Op::AdapterInsertRow: aMulti->InsertItem(new NetworkAdapterListItem((int32_t)b), -1); return 0;
    case Op::AdapterSetName: aMulti->SetString(aMulti->GetNumItems() - 1, 0, GUIString((*reinterpret_cast<std::vector<LobbyNetAddress>*>(b))[c].mName), NULL); return 0;
    case Op::AdapterSetUnknownName: aMulti->SetString(aMulti->GetNumItems() - 1, 0, LOBBY_STRING(ChooseNetworkAdapterDialog_Unknown_String), NULL); return 0;
    case Op::AdapterSetAddress: aMulti->SetString(aMulti->GetNumItems() - 1, 1, IPAddr((long)b, 0).GetHostString(true), NULL); return 0;
    case Op::AdaptersFree: delete reinterpret_cast<std::vector<LobbyNetAddress>*>(a); return 0;
    // round 3: CreditsDialog
    case Op::AddRef: aComp->AddRef(); return 0;
    case Op::CreditsPlace: aDialog->Fn2F6140(reinterpret_cast<Component*>(a), 0x5003, reinterpret_cast<Component*>(b), reinterpret_cast<Component*>(b)->mParent->Left(), reinterpret_cast<Component*>(b)->mParent->Top(), 0, 0, 0); return 0;
    case Op::DefaultFontStringWidth: return aDialog->GetDefaultFont()->GetStringWidth(*reinterpret_cast<const GUIString*>(a), 0, reinterpret_cast<const GUIString*>(a)->length());
    // EELobbyConnectDialog
    case Op::DoDialog: return LobbyDoDialog(aDialog);
    case Op::EndDialog: reinterpret_cast<Window*>(a)->EndDialog((int)b, aDialog); return 0;
    case Op::ConnectItemSetImage: static_cast<TextListItem*>(reinterpret_cast<ListItem*>(a))->mImage = (b == 0 ? LOBBY_IMAGE(GameUserListCtrl_Ready_Image) : LOBBY_IMAGE(ServerListCtrl_PingFailed_Image)).mPtr; return 0;
    case Op::ConnectItemNotReady: return static_cast<TextListItem*>(reinterpret_cast<ListItem*>(a))->mImage.mPtr != LOBBY_IMAGE(GameUserListCtrl_Ready_Image).mPtr ? 1 : 0;
    // EELobbyFileDialog
    case Op::LoadSavedGame: return EELobbyLoadSavedGame(reinterpret_cast<const char*>(a)) ? 1 : 0;
    case Op::FileAskDelete: return LobbyMessageBoxYesNo(EE_LOBBY_STRING(gEELobbyFileDialog_DeleteTitle), EE_LOBBY_STRING(gEELobbyFileDialog_DeleteDetails), true);
    case Op::FileDelete: WONFile(reinterpret_cast<const char*>(a)).Delete(true); return 0;
    // R6 WON round 34: the statements of the compound cases dlgsplit.rs composes (the bad user rows, the admin title,
    // the default adapter row, the file search) and of the constructors
    case Op::TitleAppendName: reinterpret_cast<GUIString*>(a)->append(reinterpret_cast<LobbyClient*>(b)->GetName()); return 0;
    case Op::AdapterSetDefaultName: aMulti->SetString(0, 0, LOBBY_STRING(ChooseNetworkAdapterDialog_Default_String), NULL); return 0;
    case Op::FileListInsertName: aList->InsertString(GUIString(reinterpret_cast<const char*>(b)).substr(0, (unsigned short)c), -1); return 0;
    case Op::NewScrollText: return (intptr_t) new ScrollingTextComponent;
    }
    return 0;
}

// ---- the options popups (R6 WONLobby round 3): the shell and its host (each op the original's statements on the
// menu, the popup, its subject, a font, the lobby's config or an event)

static intptr_t LobbyPopupHost(void* inPopup, EeWonLobbyPopupOp inOp, intptr_t a, intptr_t b, intptr_t c);

LobbyRustPopup::LobbyRustPopup(EeWonLobbyPopupKind inKind)
    : mLobbyPopup(ee_won_lobbypopup_new_model(this, inKind, LobbyPopupHost))
{
    this->PCall(EeWonLobbyPopupCall::Construct);
}

void LobbyOpenRustPopup(EeWonLobbyPopupKind k, intptr_t a, intptr_t b, intptr_t c)
{
    SmartPtr<LobbyRustPopup> aPopup = new LobbyRustPopup(k);
    aPopup->PCall(EeWonLobbyPopupCall::Init, a, b, c);
    LobbyOpenPopup(aPopup.get(), PopupFlag_StandardPopup, -1, -1);
}

// the SmartPtr members are released in reverse member order, before the Container base
LobbyRustPopup::~LobbyRustPopup() { ee_won_lobbypopup_free(this->mLobbyPopup); }

void LobbyRustPopup::HandleComponentEvent(ComponentEvent* inEvent)
{
    this->PCall(EeWonLobbyPopupCall::RawEvent, (intptr_t)inEvent, inEvent->mEv.kind);
}

static intptr_t LobbyPopupHost(void* inPopup, EeWonLobbyPopupOp inOp, intptr_t a, intptr_t b, intptr_t c)
{
    typedef EeWonLobbyPopupOp Op;
    LobbyRustPopup* aPopup = static_cast<LobbyRustPopup*>(inPopup);
    PopupMenu* aMenu = reinterpret_cast<PopupMenu*>(a);
    LobbyClient* aClient = reinterpret_cast<LobbyClient*>(a);
    switch (inOp) {
    case Op::MenuNew: return (intptr_t) new PopupMenu;
    case Op::AddRef: reinterpret_cast<RefCount*>(a)->AddRef(); return 0;
    case Op::Release: reinterpret_cast<RefCount*>(a)->Release(); return 0;
    case Op::MenuFont: return HeldOrNull(aMenu->mFont.get());
    case Op::PopupFontMod: return HeldOrNull(aPopup->GetFontMod(reinterpret_cast<Font*>(a), 1, 0));
    case Op::MenuFontMod: return HeldOrNull(aMenu->GetFontMod(reinterpret_cast<Font*>(b), 1, 0));
    case Op::MenuSetFont: aMenu->SetFont(reinterpret_cast<Font*>(b)); return 0;
    case Op::MenuAssignFont: aMenu->mFont = reinterpret_cast<Font*>(b); return 0;
    case Op::MenuTitleClient: aMenu->AddItem(reinterpret_cast<LobbyClient*>(b)->GetName(), 0)->mSelectable = false; return 0;
    case Op::MenuTitleGame: aMenu->AddItem(reinterpret_cast<LobbyGame*>(b)->GetName(), 0)->mSelectable = false; return 0;
    case Op::MenuTitleFriend: aMenu->AddItem(reinterpret_cast<LobbyFriend*>(b)->GetName(), 0)->mSelectable = false; return 0;
    case Op::MenuTitleNumber: aMenu->AddItem(GUIString(std::to_string((int)b).c_str()), 0)->mSelectable = false; return 0;
    case Op::MenuAddRes: aMenu->AddItem(gLobbyResources[b].mString, NULL, (int)c); return 0;
    case Op::MenuAddSeparator: aMenu->AddSeperator(); return 0;
    case Op::DeliverClient: aPopup->DeliverEvent(ClientActionEvent((int)a, (int)c, reinterpret_cast<LobbyClient*>(b)), false); return 0;
    case Op::DeliverGame: aPopup->DeliverEvent(GameActionEvent((int)a, reinterpret_cast<LobbyGame*>(b)), false); return 0;
    case Op::DeliverFriend: aPopup->DeliverEvent(FriendActionEvent((int)a, reinterpret_cast<LobbyFriend*>(b), (int)c), false); return 0;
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
    case Op::Width: return aComp->Width();
    case Op::Height: return aComp->Height();
    case Op::Invalidate: aComp->Invalidate(); return 0;
    case Op::RequestTimer: aComp->RequestTimer(x != 0); return 0;
    case Op::BasePaint: aComp->BaseCall(EeWonCompCall::Paint, (intptr_t)&g); return 0;
    case Op::SetDefaultFont: g.SetFont(aComp->GetDefaultFont()); return 0;
    case Op::SetColor: g.SetColor((DWORD)(uint32_t)x); return 0;
    case Op::SysHilight: g.SetSysColor(StandardColor_3DHilight); return 0;
    case Op::SysShadow: g.SetSysColor(StandardColor_3DShadow); return 0;
    case Op::FillRect: g.FillRect(x, y, w, h); return 0;
    case Op::DrawRect: g.DrawRect(x, y, w, h); return 0;
    case Op::FontHeight: return g.GetFont()->GetHeight();
    case Op::Color: return (intptr_t)g.mG.st.color;
    case Op::StringWidth: return g.GetFont()->GetStringWidth(*reinterpret_cast<const GUIString*>(b));
    case Op::DrawString: g.DrawString(*reinterpret_cast<const GUIString*>(b), x, y); return 0;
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
}
