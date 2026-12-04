// C:\EEX\Low-Level Engine\User Interface\UIEntityGroup.h (RECONSTRUCTION). Whole in Rust (ee_ui groupobj.rs).
#ifndef LLE_UIENTITYGROUP_H
#define LLE_UIENTITYGROUP_H

#include "lle/LLEForward.h"
#include "rust/ui/groupobj.h"
#include "rust/ui/records.h"

class LLE_API UIEntityGroup {
public:
    void Disable() { this->Call(EeUiEntityGroupCall::Disable); }
    void Enable() { this->Call(EeUiEntityGroupCall::Enable); }
    bool GetIsEnabled() { return this->Call(EeUiEntityGroupCall::IsEnabled) != 0; }
    intptr_t Call(EeUiEntityGroupCall inCall, intptr_t a = 0) { return ee_ui_entity_group_call(this->mRust, inCall, a); }
    URust<EeUiEntityGroup> mRust;
};

#endif
