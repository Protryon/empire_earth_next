#include "rust/won_lobby/wonfront.h"
// The WON front end's screens' host (R6 WON round 32): every C++ statement the Rust screens (ee_won_lobby
// wonfront.rs) run on a form, control, text, list line, the UI manager or gWonNet, one statement each, in the
// original's order (EeWonFrontOp documents them). Included by EEUIEWonNetArenaGameEvents.cpp and by
// tests/won/won_wonnet_test.cpp (over its stand-ins), so both run these very statements. Needs, in scope: the UI
// classes, the three boxes, TMPoll, the screens' event classes, OnGamePassword, gWonNet,
// gUIManager, gResource, gHostedGameName, EEIsValidName, TMGetTime, WONAPI::WStringToString, and gWonNet's user and
// server list as WonNetUser() and WonNetServers() (the Rust object's slots since R6 WON lobby and network round 35).
static_assert(sizeof(EeWonFrontRect) == sizeof(GERectangle), "EeWonFrontRect is GERectangle's layout");

// a C string into a Rust sink
static intptr_t FrontBytes(const char* inText, intptr_t inSink) { return (ee_won_front_sink((void*)inSink, (const uint8_t*)inText, strlen(inText)), 0); }

static intptr_t FrontRes(long inId, intptr_t inSink)
{
    UWideString theText;
    gResource->GetString(inId, theText);
    return FrontBytes(theText, inSink);
}

// a server's name as the server list shows it (wcstombs into the original's buffer)
static intptr_t FrontMbs(const std::wstring& inName, intptr_t inSink)
{
    char theBuffer[1024] = {0};
    wcstombs(theBuffer, inName.c_str(), sizeof(theBuffer));
    return FrontBytes(theBuffer, inSink);
}

// the stat box's refresh line (the original's local)
static EEUICWNSBStat sFrontStat;

// the games box's labels and their widths (0 password, 1 private, 2 in progress)
static UWideString& FrontGamesLabel(EEUICWonNetGamesBox* inBox, intptr_t inWhich) { return inWhich == 0 ? inBox->mPasswordLabel : inWhich == 1 ? inBox->mPrivateLabel : inBox->mInProgressLabel; }
static float& FrontGamesWidth(EEUICWonNetGamesBox* inBox, intptr_t inWhich) { return inWhich == 0 ? inBox->mPasswordWidth : inWhich == 1 ? inBox->mPrivateWidth : inBox->mInProgressWidth; }

static intptr_t WonFrontHost(EeWonFrontOp inOp, intptr_t a, intptr_t b, intptr_t c)
{
    typedef EeWonFrontOp Op;
    typedef EEUICWonNetGamesBox G;
    typedef EEUICWonNetRoomsBox R;
    typedef EEUICWonNetStatBox S;
    switch (inOp) {
    // forms and the UI manager
    case Op::FormControl: return (intptr_t)((UIForm*)a)->GetControl((unsigned long)b);
    case Op::FormById: return (intptr_t)gUIManager->GetFormByID((unsigned long)a);
    case Op::FormGroupEnable: ((UIForm*)a)->GetEntityGroup((unsigned long)b)->Enable(); return 0;
    case Op::FormGroupDisable: ((UIForm*)a)->GetEntityGroup((unsigned long)b)->Disable(); return 0;
    case Op::FormGroupIsEnabled: return ((UIForm*)a)->GetEntityGroup((unsigned long)b)->GetIsEnabled();
    case Op::FormSetTabbing: ((UIForm*)a)->SetTabbing(b != 0); return 0;
    case Op::FormSetTabStop: ((UIForm*)a)->SetTabStop((unsigned long)b); return 0;
    case Op::FormUpdateEvent: return (intptr_t)((UIForm*)a)->GetFormUpdateEvent();
    case Op::FormSetUpdateEvent: ((UIForm*)a)->SetFormUpdateEvent((UIEvent*)b); return 0;
    case Op::FormSetActivateEvent: ((UIForm*)a)->SetFormActivateEvent((UIEvent*)b); return 0;
    case Op::FormSetDeactivateEvent: ((UIForm*)a)->SetFormDeactivateEvent((UIEvent*)b); return 0;
    case Op::FormSetCloseEvent: ((UIForm*)a)->SetFormCloseEvent((UIEvent*)b); return 0;
    case Op::FormSetOpenEvent: ((UIForm*)a)->SetFormOpenEvent((UIEvent*)b); return 0;
    case Op::FormPop: return ((UIForm*)a)->GetManager()->Pop();
    case Op::FormManager: return (intptr_t)((UIForm*)a)->GetFormManager();
    case Op::FormSetManager: ((UIForm*)a)->SetFormManager((UIFormManager*)b); return 0;
    case Op::PollNew: return (intptr_t)new TMPoll(3000, 0, false);
    case Op::PollDelete: delete (TMPoll*)a; return 0;
    case Op::CurrentFormClearUpdateEvent: gUIManager->GetCurrentForm()->SetFormUpdateEvent(NULL); return 0;
    case Op::UiLock: gUIManager->LockUIForCopyData(); return 0;
    case Op::UiUnlock: gUIManager->UnlockUIForCopyData(); return 0;
    case Op::UiPush: gUIManager->Push((UIForm*)a); return 0;
    case Op::UiPop: gUIManager->Pop(); return 0;
    case Op::DisplayMessage: gUIManager->DisplayMessage(UWideString((const char*)a), true, NULL, 0, true); return 0;
    case Op::DisplayPasswordPrompt: gUIManager->DisplayPasswordPrompt(UWideString((const char*)a), true, OnGamePassword, true); return 0;
    case Op::ResString: return FrontRes((long)a, c);
    case Op::Time: return (intptr_t)TMGetTime();
    case Op::TextLength: return (intptr_t)UWideString((const char*)a).GetLength();
    case Op::IsValidName: return EEIsValidName(UWideString((const char*)a));
    // events
    case Op::EventNew: return (intptr_t)static_cast<UIEvent*>(EEWonFrontEventNew((EeWonFrontCall)a));
    case Op::EventDeref: ((UIEvent*)a)->Dereference(); return 0;
    case Op::ControlSetTriggerEvent: ((UIControl*)a)->SetTriggerEvent((unsigned long)b, (UIEvent*)c); return 0;
    // controls
    case Op::ControlSetDisplayMode: ((UIControl*)a)->SetDisplayMode(b != 0 ? kDisplayModeShown : kDisplayModeHidden); return 0;
    case Op::EditDeleteText: static_cast<UIEditBox*>((UIControl*)a)->DeleteText(); return 0;
    case Op::EditText: return FrontBytes(static_cast<UIEditBox*>((UIControl*)a)->GetText(0), c);
    case Op::EditSetText: static_cast<UIEditBox*>((UIControl*)a)->SetText(UWideString((const char*)b)); return 0;
    case Op::EditSetCaret: static_cast<UIEditBox*>((UIControl*)a)->SetCaretLocation((unsigned long)b, 0); return 0;
    case Op::EditSetHostedName: static_cast<UIEditBox*>((UIControl*)a)->SetText(gHostedGameName); return 0;
    case Op::CheckIsChecked: return static_cast<UICheckBox*>((UIControl*)a)->GetIsChecked();
    case Op::CheckSetChecked: static_cast<UICheckBox*>((UIControl*)a)->SetChecked(b != 0); return 0;
    case Op::RadioCheck: static_cast<UIRadioButton*>((UIControl*)a)->Check(); return 0;
    case Op::ButtonSetText: static_cast<UIButton*>((UIControl*)a)->SetText(UWideString((const char*)b), static_cast<UIButton*>((UIControl*)a)->GetGEText()->GetFont()); return 0;
    case Op::LabelSetText: static_cast<UITextLabel*>((UIControl*)a)->SetText(UWideString((const char*)b)); return 0;
    case Op::ListSelection: return ((UIListBox<UWideString>*)(UIControl*)a)->GetCurrentSelection(*(unsigned long*)b);
    case Op::ListData: return FrontBytes(UWideString(((UIListBox<UWideString>*)(UIControl*)a)->GetData((unsigned long)b)), c);
    case Op::ListHasSelection: return ((UIListBox<UWideString>*)(UIControl*)a)->GetHasSelection();
    case Op::ListClear: ((UIListBox<UWideString>*)(UIControl*)a)->DeleteAllEntries(); return 0;
    case Op::ListAppend: ((UIListBox<UWideString>*)(UIControl*)a)->AppendLine(UWideString((const char*)b)); return 0;
    case Op::ListSelectIndex: ((UIListBox<UWideString>*)(UIControl*)a)->ChangeSelectionIndex((unsigned long)b, true, false); return 0;
    case Op::GamesSelection: return static_cast<G*>((UIControl*)a)->GetCurrentSelection(*(unsigned long*)b);
    case Op::GamesInProgress: return static_cast<G*>((UIControl*)a)->GetIsInProgress((unsigned long)b);
    case Op::GamesHasPassword: return static_cast<G*>((UIControl*)a)->GetHasPassword((unsigned long)b);
    case Op::GamesName: return FrontBytes(static_cast<G*>((UIControl*)a)->GetGameName((unsigned long)b), c);
    case Op::RoomsSelection: return static_cast<R*>((UIControl*)a)->GetCurrentSelection(*(unsigned long*)b);
    case Op::RoomsName: return FrontBytes(static_cast<R*>((UIControl*)a)->GetData((unsigned long)b).mName, c);
    case Op::StatBoxRefresh: static_cast<S*>((UIControl*)a)->Refresh(); return 0;
    // the poll
    case Op::PollPoll: return ((TMPoll*)a)->Poll();
    case Op::PollIsRunning: return ((TMPoll*)a)->GetIsRunning();
    case Op::PollStart: ((TMPoll*)a)->Start(); return 0;
    case Op::PollStop: ((TMPoll*)a)->Stop(); return 0;
    // gWonNet (R6 WON lobby and network round 37: the Rust object's calls, where EEWonNet's forwards were)
    case Op::WonNetExists: return gWonNet != NULL;
    case Op::GameListPort: return (unsigned short)ee_won_wonnet_call(gWonNet, EeWonNetCall::GameListPort, 0, 0, 0);
    case Op::RefreshGameList: ee_won_wonnet_call(gWonNet, EeWonNetCall::RefreshGameList, a, 0, 0); return 0;
    case Op::UpdateGameList: ee_won_wonnet_call(gWonNet, EeWonNetCall::UpdateGameList, 0, 0, 0); return 0;
    case Op::LeaveRoom: ee_won_wonnet_call(gWonNet, EeWonNetCall::LeaveRoom, 0, 0, 0); return 0;
    case Op::HostGame: ee_won_wonnet_call(gWonNet, EeWonNetCall::HostGame, a, b, 0); return 0;
    case Op::JoinGame: ee_won_wonnet_call(gWonNet, EeWonNetCall::JoinGame, a, b, 0); return 0;
    case Op::SendChat: ee_won_wonnet_call(gWonNet, EeWonNetCall::SendChat, a, 0, 0); return 0;
    case Op::UserName: return FrontBytes(WONAPI::WStringToString(WonNetUser()->GetName()).c_str(), c);
    case Op::RoomName: { std::wstring aName; ee_won_wonnet_call(gWonNet, EeWonNetCall::RoomName, (intptr_t)&aName, 0, 0); return FrontBytes(WONAPI::WStringToString(aName).c_str(), c); }
    case Op::RoomListChanged: return ee_won_wonnet_call(gWonNet, EeWonNetCall::RoomListChanged, 0, 0, 0) != 0;
    case Op::UpdateRoomList: ee_won_wonnet_call(gWonNet, EeWonNetCall::UpdateRoomList, (intptr_t)static_cast<R*>((UIControl*)a), (intptr_t)static_cast<UITextLabel*>((UIControl*)b), (intptr_t)static_cast<UITextLabel*>((UIControl*)c)); return 0;
    case Op::JoinRoom: ee_won_wonnet_call(gWonNet, EeWonNetCall::JoinRoom, a, 0, 0); return 0;
    case Op::OpenUpdateAccount: ee_won_wonnet_call(gWonNet, EeWonNetCall::OpenUpdateAccount, 0, 0, 0); return 0;
    case Op::ConnectToLobby: ee_won_wonnet_call(gWonNet, EeWonNetCall::ConnectToLobby, 0, 0, 0); return 0;
    case Op::UpdateAccount: ee_won_wonnet_call(gWonNet, EeWonNetCall::UpdateAccount, a, b, c != 0); return 0;
    case Op::ServerCount: return (intptr_t)WonNetServers().size();
    case Op::ServerDisplayNameSize: return (intptr_t)WonNetServers().DisplayName(a).size();
    case Op::ServerDisplayName: return FrontMbs(WonNetServers().DisplayName(a), c);
    case Op::ServerName: return FrontMbs(WonNetServers().Name(a), c);
    case Op::SelectServer: { std::wstring aName = WonNetServers().DisplayName(a); auto anAddr = WonNetServers().Addr(a); ee_won_wonnet_call(gWonNet, EeWonNetCall::SelectServer, (intptr_t)aName.data(), aName.length(), (intptr_t)&anAddr); return 0; }
    // texts
    case Op::TextSetText: ((GEText*)a)->SetText(UWideString((const char*)b)); return 0;
    case Op::TextSetFgDefault: ((GEText*)a)->SetFgColor(GEColor()); return 0;
    case Op::TextSetFg: ((GEText*)a)->SetFgColor(GEColor(((const float*)b)[0], ((const float*)b)[1], ((const float*)b)[2])); return 0;
    case Op::TextSetBg: ((GEText*)a)->SetBgColor(GEColor(((const float*)b)[0], ((const float*)b)[1], ((const float*)b)[2])); return 0;
    case Op::TextSetLocation: ((GEText*)a)->SetLocation(GE2DPoint(((const float*)b)[0], ((const float*)b)[1])); return 0;
    case Op::TextSetTransparent: ((GEText*)a)->SetIsTransparent(b != 0); return 0;
    case Op::TextSetAlignLeft: ((GEText*)a)->SetAlignment(kTextAlignLeft); return 0;
    case Op::TextFontBold: ((GEText*)a)->SetFont(UIFontTable::FindOrCreateFont(((GEText*)a)->GetFont()->GetFontName(), ((GEText*)a)->GetFont()->GetFontStyle() | kFontStyleBold, ((GEText*)a)->GetFont()->GetFontQuality(), ((GEText*)a)->GetFont()->GetFontSize())); return 0;
    case Op::TextFontPlain: ((GEText*)a)->SetFont(UIFontTable::FindOrCreateFont(((GEText*)a)->GetFont()->GetFontName(), ((GEText*)a)->GetFont()->GetFontStyle() & ~kFontStyleBold, ((GEText*)a)->GetFont()->GetFontQuality(), ((GEText*)a)->GetFont()->GetFontSize())); return 0;
    case Op::TextExtentWidth: *(float*)b = ((GEText*)a)->GetTextExtent().GetWidth(); return 0;
    case Op::TextDelete: GEText::Free((GEText*)a); return 0;
    // the games box
    case Op::GamesCopiedOf: return (intptr_t)((G*)a)->mCopiedText;
    case Op::GamesTextOf: return (intptr_t)((G*)a)->mText;
    case Op::GamesSetCopied: ((G*)a)->mCopiedText = GEText::Make((GEFont*)b); return 0;
    case Op::GamesSetText: ((G*)a)->mText = GEText::Make((GEFont*)b); return 0;
    case Op::GamesSelectedBlack: ((G*)a)->GetSelectedBackground()->SetColor(GEColor(0.0f, 0.0f, 0.0f)); return 0;
    case Op::GamesFocusBlack: ((G*)a)->SetFocusedRectColor(GEColor(0.0f, 0.0f, 0.0f)); return 0;
    case Op::GamesLabelSet: FrontGamesLabel((G*)a, b) = UWideString((const char*)c); return 0;
    case Op::GamesLabelsFree: for (intptr_t i = 0; i < 3; i++) FrontGamesLabel((G*)a, i).~UWideString(); return 0;
    case Op::GamesTextSetLabel: ((G*)a)->mCopiedText->SetText(FrontGamesLabel((G*)a, b)); return 0;
    case Op::GamesWidthGet: *(float*)c = FrontGamesWidth((G*)a, b); return 0;
    case Op::GamesWidthSet: FrontGamesWidth((G*)a, b) = *(const float*)c; return 0;
    case Op::GamesBaseCopyData: return ((G*)a)->BaseCopyData();
    case Op::GamesCopyText: *((G*)a)->mCopiedText = *((G*)a)->mText; return 0;
    case Op::GamesDrawScrollBar: return ((G*)a)->FrontScrollBarText();
    case Op::GamesBaseDrawText: ((G*)a)->BaseSlot(EeUiControlKind::Plain, EeUiControlSlot::DrawText); return 0;
    case Op::GamesDrawCount: return (intptr_t)((G*)a)->FrontDrawCount();
    case Op::GamesLineHeight: return (intptr_t)((G*)a)->FrontLineHeight();
    case Op::GamesCopyRect: *(GERectangle*)b = ((G*)a)->FrontCopyRect(); return 0;
    case Op::GamesLineGet: return (intptr_t)static_cast<const EeWonFrontGamesFields*>(&((G*)a)->FrontCopyLine((unsigned long)b));
    case Op::GamesTextSetLineName: ((G*)a)->mCopiedText->SetText(((G*)a)->FrontCopyLine((unsigned long)b).mName); return 0;
    case Op::GamesDrawClipped: return ((G*)a)->GetForm()->DrawClippedText(*(const GERectangle*)b, ((G*)a)->mCopiedText, (G*)a);
    // the rooms box
    case Op::RoomsCopiedOf: return (intptr_t)((R*)a)->mCopiedText;
    case Op::RoomsTextOf: return (intptr_t)((R*)a)->mText;
    case Op::RoomsSetCopied: ((R*)a)->mCopiedText = GEText::Make((GEFont*)b); return 0;
    case Op::RoomsSetText: ((R*)a)->mText = GEText::Make((GEFont*)b); return 0;
    case Op::RoomsSelectedBlack: ((R*)a)->GetSelectedBackground()->SetColor(GEColor(0.0f, 0.0f, 0.0f)); return 0;
    case Op::RoomsFocusBlack: ((R*)a)->SetFocusedRectColor(GEColor(0.0f, 0.0f, 0.0f)); return 0;
    case Op::RoomsBaseCopyData: return ((R*)a)->BaseCopyData();
    case Op::RoomsCopyText: *((R*)a)->mCopiedText = *((R*)a)->mText; return 0;
    case Op::RoomsDrawScrollBar: return ((R*)a)->FrontScrollBarText();
    case Op::RoomsBaseDrawText: ((R*)a)->BaseSlot(EeUiControlKind::Plain, EeUiControlSlot::DrawText); return 0;
    case Op::RoomsDrawCount: return (intptr_t)((R*)a)->FrontDrawCount();
    case Op::RoomsLineHeight: return (intptr_t)((R*)a)->FrontLineHeight();
    case Op::RoomsCopyRect: *(GERectangle*)b = ((R*)a)->FrontCopyRect(); return 0;
    case Op::RoomsLineGet: return (intptr_t)static_cast<const EeWonFrontRoomsFields*>(&((R*)a)->FrontCopyLine((unsigned long)b));
    case Op::RoomsTextSetLine: ((R*)a)->mCopiedText->SetText(c == 0 ? ((R*)a)->FrontCopyLine((unsigned long)b).mName : ((R*)a)->FrontCopyLine((unsigned long)b).mDescription); return 0;
    case Op::RoomsDrawClipped: return ((R*)a)->GetForm()->DrawClippedText(*(const GERectangle*)b, ((R*)a)->mCopiedText, (R*)a);
    // the stat box
    case Op::StatTextOf: return (intptr_t)((S*)a)->mText;
    case Op::StatSetRowHeight: ((S*)a)->mRowHeight = ((GEFont*)b)->GetHeight(); return 0;
    case Op::StatSetText: ((S*)a)->mText = GEText::Make((GEFont*)b); return 0;
    case Op::StatRowHeight: return (intptr_t)((S*)a)->mRowHeight;
    case Op::StatBaseCopyData: return ((S*)a)->BaseCopyData();
    case Op::StatLinesDisplayed: return (intptr_t)((S*)a)->GetNumberLinesDisplayed();
    case Op::StatClearCopiedSelection: ((S*)a)->FrontClearCopiedSelection(); return 0;
    case Op::StatDrawScrollBar: return ((S*)a)->FrontScrollBarText();
    case Op::StatBaseDrawText: ((S*)a)->BaseSlot(EeUiControlKind::Plain, EeUiControlSlot::DrawText); return 0;
    case Op::StatCopyCount: return (intptr_t)((S*)a)->FrontCopyCount();
    case Op::StatCopyRect: *(GERectangle*)b = ((S*)a)->FrontCopyRect(); return 0;
    case Op::StatLineGet: return (intptr_t)static_cast<const EeWonFrontStatFields*>(&((S*)a)->FrontCopyLine((unsigned long)b));
    case Op::StatTextSetLineText: ((S*)a)->mText->SetText(((S*)a)->FrontCopyLine((unsigned long)b).mText); return 0;
    case Op::StatDrawClipped: return ((S*)a)->GetForm()->DrawClippedText(*(const GERectangle*)b, ((S*)a)->mText, (S*)a);
    case Op::StatClear: ((S*)a)->DeleteAllEntries(); return 0;
    case Op::StatLineSet: return (intptr_t)static_cast<EeWonFrontStatFields*>(&sFrontStat);
    case Op::StatLineSetText: sFrontStat.mText = UWideString((const char*)a); return 0;
    case Op::StatAppendLine: ((S*)a)->AppendLine(sFrontStat); return 0;
    default: return 0;
    }
}

#ifdef EE_EESERVER_H
#include "rust/game/won_glue.h"
static void WonLobbyServerNew()
{
    gCommunications = new EEServer(UWideString("TestGame"), gGamePreferences.mSettings.GetNetworkAdapter(), 0, 0, false, false);
}
[[maybe_unused]] static const bool sWonLobbyGameInit = (ee_app_won_glue_init(WonLobbyServerNew), true);
#endif
