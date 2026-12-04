// New (port; UI cluster round 3, Rust-allocated control shells in UI round 16): the generic shell base
// (`EEUIShell`) and form shell (`EEUIShellForm`). Control shells are allocated in Rust (`ee_game::screens::ui_make`);
// `EEUIShell::Of(UIControl*)` resolves the shell subobject via `ee_screens_shell_of_control`.
#ifndef EE_EEUISHELL_H
#define EE_EEUISHELL_H

#include <vector>
#include "lle/UIForm.h"
#include "lle/UIRadioButton.h"
#include "lle/UICheckBox.h"
#include "lle/UIComboBox.h"
#include "lle/UIEditBox.h"
#include "lle/UITextLabel.h"
#include "rust/game/screens.h"

class EEUIShell {
public:
    static EEUIShell* Of(UIControl* inControl)
    {
        return reinterpret_cast<EEUIShell*>(ee_screens_shell_of_control(inControl));
    }
    static EEUIShell* Of(UIForm* inForm);
    static int64_t Op(UIControl* inControl, uint32_t inOp, int64_t inA = 0, int64_t inB = 0, float* ioF = NULL)
    {
        return ee_screens_shell_op_at(inControl, inOp, inA, inB, ioF);
    }
    enum Base : uint32_t { kButton, kRadio, kCheck, kCombo, kList, kEdit, kSlider, kControl, kForm };
    void Make(uint32_t inKind, Base inBase, void* inControl, const std::vector<int64_t>& inArgs)
    {
        ee_screens_shell_make(&this->mState, &this->mOver, inKind, inControl, inArgs.data(), (uint32_t)inArgs.size());
    }

    EeScreensShell* mState = NULL;
    uint64_t mOver = 0;
};

class EEUIShellForm : public UIForm, public EEUIShell {
public:
    EEUIShellForm(uint32_t inKind, const std::vector<int64_t>& inArgs, unsigned long inControlCount,
                  unsigned long inControlGroupCount, UIManager* inManager, unsigned long inFormID, bool inUseGDIForText)
        : UIForm(inControlCount, inControlGroupCount, inManager, inFormID, inUseGDIForText)
    {
        this->Make(inKind, kForm, static_cast<UIForm*>(this), inArgs);
        ee_ui_form_set_kind(this->mRust, EeUiFormKind::Shell);
    }
};

inline EEUIShell* EEUIShell::Of(UIForm* inForm)
{
    return inForm != NULL && inForm->GetKind() == EeUiFormKind::Shell ? static_cast<EEUIShellForm*>(inForm) : NULL;
}

inline long EEUIFileComboSelect(UIControl* inList, const UWideString& inName)
{
    return (long)EEUIShell::Op(inList, EE_SCREENS_SKOP_FILE_SELECT, (int64_t)&inName);
}

#endif
