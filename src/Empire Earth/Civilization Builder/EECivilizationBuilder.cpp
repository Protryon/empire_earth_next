// C:\EEX\Empire Earth\Civilization Builder\EECivilizationBuilder.cpp (file name inferred: no __FILE__ or RTTI).
// 0x27efca..0x27fdfe: the civilization builder forms' helpers (form 7 the builder, 0xf the name dialog, 0x10/0x11
// the save/load dialogs, 0x23 the in-game civilization selection) and EEProcessTimerExpired. The builder is Rust's
// whole (ee_screens civ_whole.rs with civ_edit.rs, the edited civilization, and civ_list.rs, the list box): its
// helpers, its state, the edited civilization, its files' writing, its open, close, buys, returns, loads, deletes and
// accept. This unit keeps the entry points the game calls and the builder's host's one-statement shims (its ops,
// the list's too, are Rust's: civ_host.rs). Unit flags: the exe module set.
#include <windows.h>
#include <mbstring.h>
#include <algorithm>
#include <list>
#include <string>

#include "lle/LowLevelEngine.h"
#include "lle/GEColor.h"
#include "lle/GERhombus.h"
#include "lle/FSArchive.h"
#include "lle/FSPath.h"
#include "lle/SESoundManager.h"
#include "lle/UIForm.h"
#include "lle/UIManager.h"
#include "lle/NEMessage.h"
#include "lle/NESynchronousCommunications.h"
#include "lle/UITextLabel.h"
#include "lle/UIListBox.h"
#include "lle/GEText.h"
#include "lle/UResourceFile.h"
#include "lle/UIEditBox.h"
#include "lle/UIBlinkingButton.h"
#include "lle/UIFileListBox.h"

#include "ee/EmpireEarth.h"
#include "ee/EECommunications.h"
#include "ee/EEUserInterface.h"
#include "ee/EEUIManager.h"
#include "ee/EEWorld.h"
#include "ee/EEMessage.h"
#include "ee/EECBUIListBox.h"
#include "ee/EECivilizationManager.h"
#include "ee/EEARust.h"
#include "ee/EEGameSound.h"
#include "ee/EEScreenEvent.h"
#include "ee/EEPlayer.h"
#include "ee/EEUIFMainGame.h"
#include "ee/EECivilizationBuilder.h"
#include "ee/EEStringIDs.h"
#include "EEDataText.h"   // QuoteText: the keyed .civ text's name
#include "rust/game/screens.h"   // the builder (civ_whole.rs)
#include "ee/EEScreensShims.h"   // the host's shims' text arguments
#include "lle/UIFontTable.h"
#include "lle/GERectangle.h"
#include "lle/UILBString.h"
#include "lle/UIControlsTable.h"
#include <string.h>
#include <vector>
#include "ee/EEUnit.h"
#include "ee/EEUnitSetManager.h"
#include "ee/EECivPowersManager.h"
#include "rust/sim/units.h"   // ee_units_lists_len
#include "platform/PlatMessage.h"
#include "ee/EEPhysics.h"
#include "rust/sim/tech.h"
#include "ee/EEDatabaseTables.h"
#include "ee/EEGameVariant.h"
#include "ee/EERulesWorld.h"
#include "ee/EEMedia.h"
#include "ee/EESoundObject.h"
#include "ee/EEGraphicEffect.h"
#include "ee/EEUnitUtilities.h"   // EEUpgradeHitPoints
#include "rust/game/civilization.h"
#include "rust/game/gamecpp.h"

// ---- the entry points (the builder's Rust)

long EEProcessTimerExpired()
{
    return ee_screens_cb_timer_expired();
}


long CivBuilderSaveCivilization(const UString& inName, bool inOverwrite)
{
    return ee_screens_cb_save_civilization(reinterpret_cast<const uint8_t*>((const char*)inName), strlen(inName),
                                           inOverwrite);
}

// the questions' Yes (DisplayQuestion's callbacks): the file written over, the selected file deleted, the changes
// accepted
static void EECBAnswerWrite(UIForm* inForm)
{
    ee_screens_cb_answer(EE_SCREENS_CBW_ANSWER_WRITE, inForm);
}

static void EECBAnswerDelete(UIForm* inForm)
{
    ee_screens_cb_answer(EE_SCREENS_CBW_ANSWER_DELETE, inForm);
}

static void EECBAnswerAccept(UIForm* inForm)
{
    ee_screens_cb_answer(EE_SCREENS_CBW_ANSWER_ACCEPT, inForm);
}

// ---- the host's shims (civ_host.rs: every op of the builder's host and of the list's in Rust; UI lane round 11)

static const EEUIFErrorCallback kCBAnswers[3] = {EECBAnswerWrite, EECBAnswerDelete, EECBAnswerAccept};

extern "C" int32_t ee_screenscpp_cbh_close_form() { return gUserInterface->CloseForm(NULL); }
extern "C" void ee_screenscpp_cbh_print_float(float inValue) { sprintf(EEScratch<UWideString>(kScratchCBString), EEScratch<UWideString>(kScratchCBFormat), inValue); }
extern "C" void ee_screenscpp_cbh_print_text(EeScreensShimText inText)
{ sprintf(EEScratch<UWideString>(kScratchCBString), EEScratch<UWideString>(kScratchCBFormat), (const char*)EEShimString(inText)); }
extern "C" void ee_screenscpp_cbh_quote(EeScreensShimText inText, void* inOut)
{ EEShimOutC(inOut, EEDataText::QuoteText(std::string((const char*)inText.ptr, inText.len)).c_str()); }
extern "C" bool ee_screenscpp_cbh_campaign_name() { return ee_gamecpp_options_campaign_map_name(&gWorld.mGameOptions, &(EEScratch<UWideString>(kScratchCBString))); }
extern "C" void ee_screenscpp_cbh_question(EeScreensShimText inText, uintptr_t inForm, uint32_t inAnswer)
{ gUIManager->DisplayQuestion(EEShimText(inText), 1, (UIForm*)inForm, kCBAnswers[inAnswer], NULL); }
extern "C" void ee_screenscpp_cbh_set_blink_flag(bool inValue)
{ gUIManager->GetMainGameForm()->mIsButtonBlinking = inValue; }
extern "C" uintptr_t ee_screenscpp_cbh_main_builder_button(uintptr_t inForm)
{ return (uintptr_t)static_cast<UIControl*>(UIControlAs<UIBlinkingButton>(((UIForm*)inForm)->GetControl(kMainGameCivSelectorBuilder), EeUiControlKind::BlinkingButton)); }
extern "C" void ee_screenscpp_cbh_players_clear() { EEScratch<std::vector<unsigned long>>(kScratchCBPlayers).clear(); }
extern "C" void ee_screenscpp_cbh_players_push(uint32_t inPlayer) { EEScratch<std::vector<unsigned long>>(kScratchCBPlayers).push_back(inPlayer); }
extern "C" uintptr_t ee_screenscpp_cbh_reset_players_new() { return (uintptr_t) new EEAResetAllPlayerInfo(EEScratch<std::vector<unsigned long>>(kScratchCBPlayers)); }
extern "C" void ee_screenscpp_cbl_set_line(uintptr_t inList, uint32_t inLine, EeScreensShimText inText)
{ ((EECBUIListBox*)inList)->mData[inLine] = EEShimText(inText); }
extern "C" void ee_screenscpp_cbl_copy_line(uintptr_t inList, uint32_t inLine, void* inOut)
{ EEShimOut(inOut, ((EECBUIListBox*)inList)->mCopyLineArray[inLine]); }
extern "C" void ee_screenscpp_cbl_rect_copy(uintptr_t inList)
{ EEScratch<GERectangle>(kScratchCBRect) = ((EECBUIListBox*)inList)->GetCopyTextRectangle(); }
extern "C" float ee_screenscpp_cbl_rect_left() { return EEScratch<GERectangle>(kScratchCBRect).GetLeft(); }
extern "C" float ee_screenscpp_cbl_rect_right() { return EEScratch<GERectangle>(kScratchCBRect).GetRight(); }
extern "C" void ee_screenscpp_cbl_rect_set_left(float inValue) { EEScratch<GERectangle>(kScratchCBRect).SetLeft(inValue); }
extern "C" void ee_screenscpp_cbl_rect_set_right(float inValue) { EEScratch<GERectangle>(kScratchCBRect).SetRight(inValue); }
extern "C" void ee_screenscpp_cbl_rect_set_top(float inValue) { EEScratch<GERectangle>(kScratchCBRect).SetTop(inValue); }
extern "C" void ee_screenscpp_cbl_rect_set_bottom(float inValue) { EEScratch<GERectangle>(kScratchCBRect).SetBottom(inValue); }
extern "C" float ee_screenscpp_cbl_copy_top(uintptr_t inList)
{ return ((EECBUIListBox*)inList)->GetCopyTextRectangle().GetTop(); }
extern "C" uintptr_t ee_screenscpp_cbl_text(uintptr_t inList)
{ return (uintptr_t)((EECBUIListBox*)inList)->GetGEText(); }
extern "C" void ee_screenscpp_cbl_font_bold(uintptr_t inText)
{ ((GEText*)inText)->SetFont(UIFontTable::FindOrCreateFont(((GEText*)inText)->GetFont()->GetFontName(), ((GEText*)inText)->GetFont()->GetFontStyle() | kFontStyleBold, ((GEText*)inText)->GetFont()->GetFontQuality(), ((GEText*)inText)->GetFont()->GetFontSize())); }
extern "C" void ee_screenscpp_cbl_font_plain(uintptr_t inText)
{ ((GEText*)inText)->SetFont(UIFontTable::FindOrCreateFont(((GEText*)inText)->GetFont()->GetFontName(), ((GEText*)inText)->GetFont()->GetFontStyle() & ~kFontStyleBold, ((GEText*)inText)->GetFont()->GetFontQuality(), ((GEText*)inText)->GetFont()->GetFontSize())); }
extern "C" void ee_screenscpp_cbl_align_right(uintptr_t inText) { ((GEText*)inText)->SetAlignment(kTextAlignRight); }
extern "C" void ee_screenscpp_cbl_align_left(uintptr_t inText) { ((GEText*)inText)->SetAlignment(kTextAlignLeft); }
extern "C" void ee_screenscpp_cbl_text_set(uintptr_t inText, EeScreensShimText inValue)
{ ((GEText*)inText)->SetText(EEShimText(inValue)); }
extern "C" void ee_screenscpp_cbl_colour(uintptr_t inText, float inRed, float inGreen, float inBlue)
{ ((GEText*)inText)->SetFgColor(GEColor(inRed, inGreen, inBlue)); }
extern "C" void ee_screenscpp_cbl_location_top_right(uintptr_t inText)
{ ((GEText*)inText)->SetLocation(EEScratch<GERectangle>(kScratchCBRect).GetTopRight()); }
extern "C" void ee_screenscpp_cbl_location_top_left(uintptr_t inText)
{ ((GEText*)inText)->SetLocation(EEScratch<GERectangle>(kScratchCBRect).GetTopLeft()); }
extern "C" int32_t ee_screenscpp_cbl_draw_clipped(uintptr_t inList, uintptr_t inText)
{ return ((EECBUIListBox*)inList)->GetForm()->DrawClippedText(EEScratch<GERectangle>(kScratchCBRect), (GEText*)inText, (EECBUIListBox*)inList); }

// C:\EEX\Empire Earth\Civilization Builder\EECBUIListBox.cpp (__FILE__ 0x27e426). The civilization builder's list
// box: 0x27cfdb..0x27efca. Its logic is Rust's (ee_screens civ_list.rs: AddLine, AddCategory, SortLines and the
// line order, ChangeSelectionIndex, SetUpgrades and FormatUpgrade, ReformatUpgrades, DeleteLine and its category's
// header, GetSelectedUpgrade, TabbedTo, DrawTextA's lines); this unit keeps the ctor, the snapshot and the
// forwarders (the base's calls Rust makes on a list are the builder host's shims: EECivilizationBuilder.cpp). Unit flags: the exe's module set.
// the scroll bar's opacity (a unit-local float ahead of the statics' strings in .rdata: 0x4cfa64; the statics, the
// separator "/" and the category "Category", had no reader)

// the constructor's body, AppendStringArray and CopyData: hud_bodies.rs over these (UI lane round 12)
#define CBB(l) static_cast<EECBUIListBox*>(reinterpret_cast<UIControl*>(l))
extern "C" void ee_screenscpp_cbb_setup_text(uintptr_t inTable, uintptr_t inList)
{ ((UIControlsTable*)inTable)->SetupGEText(CBB(inList)->GetGEText()); }
extern "C" uintptr_t ee_screenscpp_cbb_lines_count(uintptr_t inLines)
{ return ((std::vector<UWideString>*)inLines)->size(); }
extern "C" void ee_screenscpp_cbb_line(uintptr_t inLines, uintptr_t inIndex, void* inOut)
{ EEShimOut(inOut, (*(std::vector<UWideString>*)inLines)[inIndex]); }

// (the civilization builder lane's capture records, CVMG, CVAP, CVLD and CVAF, are Rust's whole: ee_game screens
// civ_capture.rs)

// C:\EEX\Empire Earth\Civilization Builder\EECBCivilizationFiles.cpp (file name inferred: no __FILE__ or RTTI of its
// own). 0x27fdfe..0x2813f4, after EECivilizationBuilder.cpp and before EECivilizationManager.cpp. Rust's whole: the
// builder's half is ee_screens civ_whole.rs; the civilizations' directory and a file's load (EELoadCivilization) are
// civ_load.rs', its application to a player (EEApplyCivilizationFile: ee_screens_civ_apply_file) civ_whole_ffi.rs'
// over ee_tech civ_file.rs, the server's grant of an upgrade request gamecpp message.rs'; the upgrade lists are Rust
// lists (player/tech round 13). What is left here are the request's refusal and grant calls on the communications.
extern "C" void ee_screenscpp_civf_send(uintptr_t inMessage)
{ gCommunications->ProcessLocalUserInput((NEMessage*)inMessage, kSlotNone); }
extern "C" void ee_screenscpp_civf_chat_type()
{ gCommunications->ProcessLocalUserInput(EENewMRecord(kMessageSelectPlayerChatType, {0L}), kSlotNone); }
extern "C" void ee_screenscpp_civf_chat()
{ gCommunications->ProcessLocalUserInput(EENewMRecord(kMessageInGameChat, {EEScratch<UWideString>(kScratchCFText)}), kSlotNone); }
extern "C" void ee_screenscpp_civf_random() { gPhysics->GetRandom(0L, 1L); }

// C:\EEX\Empire Earth\Civilization Builder\EECivilizationManager.cpp (file name from the class; no __FILE__). The
// civilization categories, premade civilizations and upgrade ids (RTTI EECivilizationManager, vtable 0x44bfd4). Range
// 0x2813f4..0x2830d0; EECivPowersManager.cpp's 0x2830d0..0x283b2e folded in (civilization builder lane, round 2).
// Whole in Rust (ee_tech civ.rs: the tables and queries; civ_apply.rs: ApplyUpgrade, ApplyUpgradeLevel with
// EECBProcessUpgrade and EECBUpgradeArmor, the powers' ApplyPower): the two classes keep their names and methods as
// forwarders. UI lane round 12: their remaining bodies (the db files' reads, the premade copies, ApplyUpgrade with
// its world host, the out-parameter members) are ee_game screens civ_manager_obj.rs over the shims of this unit; the
// world calls are civ_manager_calls.rs'. Unit flags: the exe module set.
// chain at 0x681426 (wrapper)
//   object 0x9654c0  ctor __imp_??0UString@@QAE@PBD@Z  dtor __imp_??1UString@@UAE@XZ

// ------------------------------------------------------------------------------------------------ the simulation's host

#define CIVH_P(p) (::gWorld.mPlayers[p])
#define CIVH_U(u) ((EEUnitClassUpgrade*)(u))
#define CIVH_K(k) ((EEUnitClass*)(k))
extern "C" void ee_screenscpp_civh_hit_points(int32_t inPlayer, int64_t inKind, float inFactor)
{ EEUpgradeHitPoints(CIVH_P(inPlayer)->mUnitClassUpgrades[(long)inKind], (long)inKind, inFactor, CIVH_P(inPlayer)); }
extern "C" int64_t ee_screenscpp_civh_population_limit(int32_t inPlayer)
{ return CIVH_P(inPlayer)->GetPopulationLimit(0); }
extern "C" uintptr_t ee_screenscpp_civh_sound(int64_t inKind) { return (uintptr_t)EESoundObject::Get((long)inKind); }
extern "C" void ee_screenscpp_civh_sound_load(uintptr_t inSound) { ((EESoundObject*)inSound)->LoadMedia(); }
extern "C" uintptr_t ee_screenscpp_civh_effect(int64_t inKind) { return (uintptr_t)EEGraphicEffect::Get((long)inKind); }
extern "C" void ee_screenscpp_civh_effect_load(uintptr_t inEffect) { ((EEGraphicEffect*)inEffect)->LoadMedia(); }
extern "C" void ee_screenscpp_civh_add_effect(int32_t inPlayer, uintptr_t inEffect)
{ ee_units_lists_add(CIVH_P(inPlayer)->mLists, EE_UNITS_LISTS_MEDIA, (uint64_t)(uintptr_t)static_cast<EEMedia*>((EEGraphicEffect*)inEffect)); }

// ------------------------------------------------------------------------------------------------ the powers

// the db files' reads, the premade copies and the powers' test: civ_manager_obj.rs over
// these (UI lane round 12)
extern "C" int64_t ee_screenscpp_civm_powers_cost()
{ return (int64_t)EERuleLong(EEGetRules().mCivBuilder.mPowersCost); }
extern "C" void ee_screenscpp_civm_civs_clear(uintptr_t inList)
{ ((std::vector<EECivilizationEntry>*)inList)->clear(); }
extern "C" void ee_screenscpp_civm_civs_push(uintptr_t inList, uintptr_t inEntry)
{ ((std::vector<EECivilizationEntry>*)inList)->push_back(*(const EECivilizationEntry*)inEntry); }
