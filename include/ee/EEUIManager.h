// C:\EEX\Empire Earth\User Interface Thread\EEUIManager.h (RECONSTRUCTION; file name inferred). The game's UI
// manager (RTTI EEUIManager > UIManager; vtable 0x44ae90, ctor 0x271319, sizeof 0x140: `new` at the startup code).
// The game holds it in `gUIManager` (0x53191c, assigned at 0x1424f7; provisional name). EEUIManager.cpp is
// 0x271319..0x2750a9+ (the ctor registers the control-event factories 0x2726b3.. with RegisterControlEventCallback
// and one form-event factory 0x271a10; catalog). Field names
// are provisional. Requires lle/UIManager.h.
#ifndef EE_EEUIMANAGER_H
#define EE_EEUIMANAGER_H

#include "rust/game/records.h"
#include "rust/game/screens.h"   // EeScreensUiManagerFields (ee_screens ui_objects.rs)
#include "ee/EEGameUI.h"
#include "lle/UIManager.h"

class EEUIFMainGame;
class EEUIFScenarioEditor;

// the message boxes' button callbacks (EEUIFError, 0x260ffb)
typedef void (*EEUIFErrorCallback)(UIForm* inForm);
// the password prompt's callback: gets the typed text (EEUIFError 0x26151a stores it with the edit box's text;
// provisional name)
typedef void (*EEUIFPasswordCallback)(const char* inPassword);
// what a button hands to the UI thread when the box closes (8 bytes, no ctor; provisional name)
struct EEUIFErrorCallbackData {
    EEUIFErrorCallback mCallback;           // +0x00
    void* mData;                            // +0x04
};

// The game's message box (once the form class EEUIFError, RTTI EEUIFError > UIForm, vtable 0x44a770, and its buttons
// EEUIFEBOK and EEUIFEBCancel; now kinds over the form and button shells: ee_game shells_dialog.rs, the plans and
// layouts ee_screens dialog.rs'; EEUIFError.cpp keeps the box's host): a new box shown as inKind
// (EE_SCREENS_DIALOG_*: 0 a message with OK, shown when inFlag; 1 Yes/No; 2 Yes/No/Cancel; 3 a text, or a password
// when inFlag, which OK hands to inFirst; 4 Cancel only, closing inCloseForm); inFirst is OK's or Yes' or Cancel's
// callback, inSecond No's, each given inData (the original's DisplayMessage 0x261788, DisplayQuestion 0x261894,
// DisplayYesNoCancel 0x2619f9, DisplayPassword 0x26151a and DisplayCancel 0x26167f). EEUIFError.cpp registers it in
// the game's UI table (ee/EEGameUI.h).
inline void EEUIFErrorDisplay(UIManager* inManager, unsigned long inKind, const UWideString& inMessage,
                              unsigned long inAlignment, void* inData, EEUIFErrorCallback inFirst,
                              EEUIFErrorCallback inSecond, UIForm* inCloseForm, bool inFlag)
{
    gEEGameUI.mErrorDisplay(inManager, inKind, inMessage, inAlignment, inData, inFirst, inSecond, inCloseForm, inFlag);
}


// the own members (the main game and scenario editor forms, the editor flags) are the Rust record
// EeScreensUiManagerFields (ee_screens ui_objects.rs), under their names
// The host's record of one call of ee_screens ui_manager.rs (the manager, StartScenarioEditor's two names,
// UpdateMouse's location)
struct EEUIManagerCall : public EeScreensManagerCallObjects {   // the pointers: the Rust record (hud_fields.rs)
    explicit EEUIManagerCall(UIManager* inManager, const GE2DPoint* inMouse = NULL)
        : EeScreensManagerCallObjects{inManager, inMouse} {}
    UWideString mNames[2];
    // the record of a call (a temporary's, for the full expression)
    EEUIManagerCall* Ptr() { return this; }
};

// The game's UI manager is UIManager itself (LLE/UI round 10: the two folded, no vtable; lle/UIManager.h); its message
// boxes (0x274d79 DisplayCancel, 0x274e2d DisplayYesNoCancel, 0x274db5 DisplayMessage, 0x274d40 DisplayPasswordPrompt,
// 0x274df1 DisplayQuestion: inAlignment EEUIFError::Display*'s) and 0x274e69 StartScenarioEditor (a local server
// with a human in slot 0 and computers in slots 1..15, then loading)
typedef UIManager EEUIManager;
inline void UIManager::DisplayCancel(const UWideString& inMessage, unsigned long inAlignment, UIForm* inForm,
                                     EEUIFErrorCallback inCallback, UIForm* inCancel)
{
    EEUIFErrorDisplay(this, EE_SCREENS_DIALOG_CANCEL, inMessage, inAlignment, inForm, inCallback, NULL, inCancel, false);
}
inline void UIManager::DisplayYesNoCancel(const UWideString& inMessage, unsigned long inAlignment, UIForm* inForm,
                                          EEUIFErrorCallback inYes, EEUIFErrorCallback inNo)
{
    EEUIFErrorDisplay(this, EE_SCREENS_DIALOG_YES_NO_CANCEL, inMessage, inAlignment, inForm, inYes, inNo, NULL, false);
}
inline void UIManager::DisplayMessage(const UWideString& inMessage, unsigned long inAlignment, UIForm* inForm,
                                      EEUIFErrorCallback inCallback, bool inFlag)
{
    EEUIFErrorDisplay(this, EE_SCREENS_DIALOG_MESSAGE, inMessage, inAlignment, inForm, inCallback, NULL, NULL, inFlag);
}
inline void UIManager::DisplayPasswordPrompt(const UWideString& inMessage, unsigned long inAlignment,
                                             EEUIFPasswordCallback inCallback, bool inFlag)
{
    EEUIFErrorDisplay(this, EE_SCREENS_DIALOG_PASSWORD, inMessage, inAlignment, NULL, (EEUIFErrorCallback)inCallback, NULL,
                      NULL, inFlag);
}
inline void UIManager::DisplayQuestion(const UWideString& inMessage, unsigned long inAlignment, UIForm* inForm,
                                       EEUIFErrorCallback inYes, EEUIFErrorCallback inNo)
{
    EEUIFErrorDisplay(this, EE_SCREENS_DIALOG_QUESTION, inMessage, inAlignment, inForm, inYes, inNo, NULL, false);
}
inline void UIManager::StartScenarioEditor() { ee_screens_ui_manager_start_editor(EEUIManagerCall(this).Ptr()); }

extern EEUIManager* gUIManager;

// the forms' ids and control indices are Rust enums (ee_game screens ui_ids.rs, rust/game/screens.h)

#endif
