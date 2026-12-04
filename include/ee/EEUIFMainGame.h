// C:\EEX\Empire Earth\User Interface Thread\EEUIFMainGame.h (RECONSTRUCTION; file name inferred). The in-game
// form (RTTI EEUIFMainGame > UIForm; vtable 0x44aa10, 20 slots = UIForm's; EEUIFMainGame.cpp 0x26272b..0x26783d). Its
// controls are reached by index through UIForm::GetControl. Layout from the ctor 0x262e73 / dtor 0x2647e1.
// Exactly two array members (each array member costs every includer a `$E` number). Requires lle/UIForm.h. The members
// the rest of the game calls (the saved game's state, the interface state, the error strings, the backgrounds) are
// inline over the Rust form: out of line they put the game's messages, server, scenario manager, renderer and saves
// in one dependency cycle with the form (tools/cpp_deps.py; PORT_LEARNINGS "Cycle cuts, round 3").
#ifndef EE_EEUIFMAINGAME_H
#define EE_EEUIFMAINGAME_H

#include "lle/GERhombus.h"
#include "ee/EEUIBuildGate.h"
#include "ee/EEUIBuildWall.h"
#include "lle/UIForm.h"
#include "rust/game/records.h"

class EEUIFMGMainGroup;
class EEUIFMGInformation;
class EEUIFMainGame;

// One call of the form's work in Rust (ee_screens main_form.rs, host EEUIFMainGame::HostOp): the Rust record's
// form, picked unit, chat line's colour and flags, dialog message, start modes' objects, media, mouse modes' first
// unit and tile, placement, command button and its help string's result (EeScreensFormCallObjects, hud_direct.rs:
// untyped, cast at their uses), then the held text and the chat line's name and text
struct EEUIFMGFormCall : public EeScreensFormCallObjects {
    UWideString mText;
    UWideString mName;
    UWideString mChat;
    explicit EEUIFMGFormCall(EEUIFMainGame* inForm) : EeScreensFormCallObjects{inForm} {}
    // a chat line's (DisplayChatLine), an information message's, a placement's Update
    EEUIFMGFormCall(EEUIFMainGame* inForm, const GEColor& inColor, const UWideString& inName, const UWideString& inChat,
                    unsigned long inFlags)
        : EeScreensFormCallObjects{inForm, NULL, &inColor, inFlags}, mName(inName), mChat(inChat) {}
    EEUIFMGFormCall(EEUIFMainGame* inForm, const EESMDialogMessage* inMessage)
        : EeScreensFormCallObjects{inForm, NULL, NULL, 0, inMessage} {}
    EEUIFMGFormCall(EEUIFMainGame* inForm, EEUIBuildWall* inWall) : EeScreensFormCallObjects{inForm} { this->mWall = inWall; }
    EEUIFMGFormCall(EEUIFMainGame* inForm, EEUIBuildGate* inGate) : EeScreensFormCallObjects{inForm} { this->mGate = inGate; }
    // the record of a call (a temporary's, for the full expression)
    EEUIFMGFormCall* Ptr() { return this; }
};


// the plain members (+0x520 mKeyboardModes .. +0x5f3 mIsButtonBlinking: the modes of each interface state, the state,
// the media, the groups, the poll's time, the hot key and clock modes, the flags) are the Rust record
// EeScreensMainFormFields (ee_screens main_form_fields.rs), under their names
class EEUIFMainGame : public UIForm, public EeScreensMainFormFields, public EeScreensMainFormObjects {
public:
    // Creates the main game form: its panel groups, mouse actions (scroll, zoom, click, lasso, build, calamity), the
    // mouse and keyboard tests of every interface mode, the unit hack, the hot keys (ee_screens main_form.rs
    // construct; it reads no control: they are made after it)
    EEUIFMainGame(UIManager* inManager, const UIDbDataForms& inData)
        : UIForm(inManager, inData, true), EeScreensMainFormFields(), EeScreensMainFormObjects()
    {
        this->mBuildWall = ee_screens_wall_new(false);   // (the placements: the objects record's)
        this->mBuildGate = ee_screens_gate_new(false);
        ee_screens_main_form_new(EEUIFMGFormCall(this).Ptr(), static_cast<EeScreensMainFormFields*>(this));
        ee_ui_form_set_kind(this->mRust, EeUiFormKind::MainGame);
    }

    // 0x2668ee (EEMLoadMainScreen passes 0x11, EEMSavedGroupSelect 0)
    void SetUIState(long inUIState) { ee_screens_main_form_ui_state(EEUIFMGFormCall(this).Ptr(), inUIState); }
    // (0x264b1f / 0x264b35, BuildGate / BuildWall over the build action +0x514: EEUIBuildGate/EEUIBuildWall::Build
    // call mBuild's own, ee/EEARust.h)

    // the rest in address order (provisional names)
    // 0x2649a2 (controls 0x65..0x6b: EEUICChatLine): shows a chat message in the next free chat line (scrolling the
    // lines up when full), wrapping the rest of a long message onto further lines (ee_screens main_form.rs)
    void DisplayChatLine(const GEColor& inColor, const UWideString& inName, const UWideString& inText, unsigned long inFlags)
    {
        ee_screens_main_form_chat_line(EEUIFMGFormCall(this, inColor, inName, inText, inFlags).Ptr());
    }
    // Shows a chat message when the form has its chat lines
    void DisplayChat(const GEColor& inColor, const UWideString& inName, const UWideString& inText,
                     unsigned long inFlags, unsigned long inArg5)
    {
        if (this->GetControl(kMainGameChatLine7) != NULL)
            this->DisplayChatLine(inColor, inName, inText, inFlags);
    }
    // Switches the bottom panel to another entity group and selects its panel group (ee_screens main_form.rs)
    void SetEntityGroup(long inGroup) { ee_screens_main_form_entity_group(EEUIFMGFormCall(this).Ptr(), inGroup); }
    void SetErrorString(const UWideString& inText, unsigned long inIndex)   // 0x265ff6 (mStrings, mStringsChanged)
    {
        ee_screens_mff_set_error((uintptr_t)this, (uint32_t)inIndex, (uintptr_t)&inText);   // (hud_more.rs)
    }
    // 0x26533e (the scrolling text 0xd3, portrait 0xdf): shows an information message: scrolling text, the speaker's
    // portrait and its sound; hides the messages without a text control (ee_screens main_form.rs)
    void ShowInformation(EEUIFMGInformation* inInformation)
    {
        ee_screens_main_form_show_information(
            EEUIFMGFormCall(this, reinterpret_cast<const EESMDialogMessage*>(inInformation)).Ptr());
    }

    UWideString mStrings[0x24];             // +0x1a0 (CopyData copies them into control 0x1b's list while mStringsChanged)
    // (+0x494 mBuildWall, +0x4b4 mBuildGate, +0x4d4 mUnitInfoBackground .. +0x518 mCalamity, +0x4ec the main panel
    // group: the Rust record EeScreensMainFormObjects; the other five panel groups are Rust's kinds, panel_groups.rs)
};

#endif
