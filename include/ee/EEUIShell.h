#ifndef EE_EEUISHELL_H
#define EE_EEUISHELL_H
#include <vector>
#include "lle/UIForm.h"
#include "lle/UIRadioButton.h"
#include "lle/UIComboBox.h"
#include "lle/UIEditBox.h"
#include "rust/game/screens.h"
struct EEUIShell { EeScreensShell* mState = NULL; uint64_t mOver = 0; };
class EEUIShellForm : public UIForm, public EEUIShell {
public:
    EEUIShellForm(uint32_t k, const std::vector<int64_t>& a, unsigned long c, unsigned long g, UIManager* m, unsigned long id, bool gdi)
        : UIForm(c, g, m, id, gdi)
    {
        ee_screens_shell_make(&this->mState, &this->mOver, k, static_cast<UIForm*>(this), a.data(), (uint32_t)a.size());
        ee_ui_form_set_kind(this->mRust, EeUiFormKind::Shell);
    }
};
#endif
