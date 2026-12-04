// C:\EEX\Empire Earth\User Interface Thread\EEUIFMainGame.h (RECONSTRUCTION).
#ifndef EE_EEUIFMAINGAME_H
#define EE_EEUIFMAINGAME_H
#include "lle/GERhombus.h"
#include "ee/EETechTreeTechID.h"
#include "rust/game/screens.h"
#include "lle/UIForm.h"
#include "rust/game/records.h"
typedef EeScreensBuildWallFields EEUIBuildWall;
typedef EeScreensBuildGateFields EEUIBuildGate;
class EEUIFMainGame;
struct EEUIFMGFormCall : public EeScreensFormCallObjects {
    UWideString mText;
    UWideString mName;
    UWideString mChat;
    explicit EEUIFMGFormCall(EEUIFMainGame* inForm) : EeScreensFormCallObjects{inForm} {}
    EEUIFMGFormCall* Ptr() { return this; }
};
class EEUIFMainGame : public UIForm, public EeScreensMainFormFields, public EeScreensMainFormObjects {
public:
    EEUIFMainGame(UIManager* inManager, const UIDbDataForms& inData)
        : UIForm(inManager, inData, true), EeScreensMainFormFields(), EeScreensMainFormObjects()
    {
        this->mBuildWall = ee_screens_wall_new(false);
        this->mBuildGate = ee_screens_gate_new(false);
        ee_screens_main_form_new(EEUIFMGFormCall(this).Ptr(), static_cast<EeScreensMainFormFields*>(this));
        ee_ui_form_set_kind(this->mRust, EeUiFormKind::MainGame);
    }
    void SetErrorString(const UWideString& inText, unsigned long inIndex)
    {
        ee_screens_mff_set_error((uintptr_t)this, (uint32_t)inIndex, (uintptr_t)&inText);
    }
    UWideString mStrings[0x24];
};
#endif
