#ifndef EE_EEUIFMAINGAME_H
#define EE_EEUIFMAINGAME_H
#include "rust/game/screens.h"
#include "lle/UIForm.h"
#include "rust/game/records.h"
class EEUIFMainGame;
struct EEUIFMGFormCall : public EeScreensFormCallObjects {
    UWideString mText, mName, mChat;
    explicit EEUIFMGFormCall(EEUIFMainGame* inForm) : EeScreensFormCallObjects{inForm} {}
};
class EEUIFMainGame : public UIForm, public EeScreensMainFormFields, public EeScreensMainFormObjects {
public:
    EEUIFMainGame(UIManager* inManager, const UIDbDataForms& inData)
        : UIForm(inManager, inData, true), EeScreensMainFormFields(), EeScreensMainFormObjects()
    {
        this->mBuildWall = ee_screens_wall_new(false);
        this->mBuildGate = ee_screens_gate_new(false);
        EEUIFMGFormCall c(this);
        ee_screens_main_form_new(&c, static_cast<EeScreensMainFormFields*>(this));
        ee_ui_form_set_kind(this->mRust, EeUiFormKind::MainGame);
    }
    void SetErrorString(const UWideString& inText, unsigned long inIndex) { ee_screens_mff_set_error((uintptr_t)this, (uint32_t)inIndex, (uintptr_t)&inText); }
    UWideString mStrings[0x24];
};
#endif
