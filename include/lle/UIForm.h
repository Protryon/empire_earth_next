// C:\EEX\Low-Level Engine\User Interface\UIForm.h (RECONSTRUCTION). Whole in Rust (ee_ui formobj.rs).
#ifndef LLE_UIFORM_H
#define LLE_UIFORM_H
#include "lle/LLEForward.h"
#include <stddef.h>
#include <stdint.h>
#include <vector>
#include "rust/ui/records.h"
#include "rust/ui/layout_ffi.h"
#include "rust/ui/bgtableobj.h"
#include "rust/ui/controls_table.h"
#include "rust/ui/groupobj.h"
#include "rust/ui/tableobj.h"
#include "rust/ui/lle_hosts.h"
#include "rust/ui/formobj.h"
#include "rust/ui/lle_form.h"
#include "rust/ui/ids.h"
#include "lle/UIObjHost.h"
static_assert(sizeof(GERectangle) == sizeof(EeUiRect) && offsetof(GERectangle, mBottom) == offsetof(EeUiRect, bottom) &&
              offsetof(GERectangle, mLeft) == offsetof(EeUiRect, left) && offsetof(GERectangle, mRight) == offsetof(EeUiRect, right) &&
              offsetof(GERectangle, mTop) == offsetof(EeUiRect, top), "ee_ui/src/rect.rs");
class LLE_API UILayoutUtility : public EeUiLayout {
public:
    UILayoutUtility() { ee_ui_layout_init(this); }
};
class LLE_API UIBackgroundTable : public EeUiBgTableFields {
public:
    UString mTextureFile;
};
class LLE_API UIControlsTable {
public:
    GEFont* GetFont() const { return static_cast<GEFont*>(this->D().font); }
    long GetID() const { return this->F().id; }
    long GetFormIndex() const { return this->F().form_index; }
    long GetBorderThickness() const { return this->F().border_thickness; }
    bool GetStartChecked() const { return this->F().start_checked; }
    void SetupFont(UIManager* inManager, const GERectangle& inRectangle, bool inScaleToWindow) { ee_ui_controls_table_call(this->mRust, EeUiTableCall::SetupFont, (intptr_t)inManager, inScaleToWindow, const_cast<float*>(&inRectangle.mBottom)); }
    const EeUiControlsTableData& D() const { return *ee_ui_controls_table_data(this->mRust); }
    const EeUiControlsTableFields& F() const { return this->D().fields; }
    URust<EeUiControlsTable> mRust;
};
class LLE_API UIEntityGroup {
public:
    void Disable() { this->Call(EeUiEntityGroupCall::Disable); }
    void Enable() { this->Call(EeUiEntityGroupCall::Enable); }
    bool GetIsEnabled() { return this->Call(EeUiEntityGroupCall::IsEnabled) != 0; }
    intptr_t Call(EeUiEntityGroupCall inCall, intptr_t a = 0) { return ee_ui_entity_group_call(this->mRust, inCall, a); }
    URust<EeUiEntityGroup> mRust;
};
class LLE_API UIForm {
public:
    UIForm(unsigned long inControlCount, unsigned long inControlGroupCount, UIManager* inManager,
           unsigned long inFormID, bool inUseGDIForText)
        : mRust(ee_ui_form_new(this, ee_ui_form_host, inControlCount, inControlGroupCount, inManager, inFormID,
                               inUseGDIForText)) {}
    UIForm(UIManager* inManager, const UIDbDataForms& inData, bool inUseGDIForText)
        : mRust(ee_ui_form_new_db(this, ee_ui_form_host, inManager, &inData, inUseGDIForText)) {}
    ~UIForm() { this->Virtual(EeUiFormSlot::Destroy); ee_ui_form_free(this->mRust); }
    long UpdateTranslatedKey(const char* inKey, short inRepeat) { return (long)this->Virtual(EeUiFormSlot::UpdateTranslatedKey, (intptr_t)inKey, inRepeat); }
    void AddHotKey(unsigned long inKey, unsigned long inModifier1, unsigned long inModifier2,
                   unsigned long inModifier3, UIEvent* inJustPressedEvent, UIEvent* inPressedEvent,
                   UIEvent* inJustUnpressedEvent, UIEvent* inDoublePressedEvent, unsigned long inGroup,
                   bool inAlwaysFire)
    {
        ee_ui_form_add_hot_key(this->mRust, inKey, inModifier1, inModifier2, inModifier3, inJustPressedEvent,
                               inPressedEvent, inJustUnpressedEvent, inDoublePressedEvent, inGroup, inAlwaysFire);
    }
    long DrawClippedText(const GERectangle& inRectangle, GEText* inText, UIControl* inControl) { return (long)this->Call(EeUiFormCall::DrawClippedText, (intptr_t)inText, (intptr_t)inControl, UIF4(inRectangle)); }
    UIControl* GetControl(unsigned long inIndex) const { return reinterpret_cast<UIControl*>(this->Call(EeUiFormCall::Control, (intptr_t)inIndex)); }
    UIControl* GetControlById(unsigned long inId) { return reinterpret_cast<UIControl*>(this->Call(EeUiFormCall::ControlById, (intptr_t)inId)); }
    unsigned long GetControlCount() const { return (unsigned long)this->Call(EeUiFormCall::ControlCount); }
    UIEntityGroup* GetEntityGroup(unsigned long inIndex) const { return reinterpret_cast<UIEntityGroup*>(this->Call(EeUiFormCall::EntityGroup, (intptr_t)inIndex)); }
    UIFormManager* GetFormManager() const { return reinterpret_cast<UIFormManager*>(this->Call(EeUiFormCall::FormManager)); }
    UIEvent* GetFormUpdateEvent() const { return reinterpret_cast<UIEvent*>(this->Call(EeUiFormCall::Event, 13)); }
    bool GetIsMouseCaptured() const { return this->Call(EeUiFormCall::MouseCaptured) != 0; }
    UIManager* GetManager() const { return reinterpret_cast<UIManager*>(this->Call(EeUiFormCall::Manager)); }
    void RemoveAllHotKeysForAGroup(unsigned long inGroup) { this->Call(EeUiFormCall::RemoveAllHotKeysForAGroup, (intptr_t)inGroup); }
    void RemoveHotKey(unsigned long inKey, unsigned long inModifier1, unsigned long inModifier2,
                      unsigned long inModifier3, unsigned long inGroup) { this->Call(EeUiFormCall::RemoveHotKeyKeys, ee_ui_form_pack_keys(inKey, inModifier1, inModifier2, inModifier3), (intptr_t)inGroup); }
    void SetFormActivateEvent(UIEvent* inEvent) { this->Call(EeUiFormCall::SetEvent, 14, (intptr_t)inEvent); }
    void SetFormCloseEvent(UIEvent* inEvent) { this->Call(EeUiFormCall::SetEvent, 1, (intptr_t)inEvent); }
    void SetFormDeactivateEvent(UIEvent* inEvent) { this->Call(EeUiFormCall::SetEvent, 15, (intptr_t)inEvent); }
    void SetFormManager(UIFormManager* inFormManager) { this->Call(EeUiFormCall::SetFormManager, (intptr_t)inFormManager); }
    void SetFormOpenEvent(UIEvent* inEvent) { this->Call(EeUiFormCall::SetEvent, 0, (intptr_t)inEvent); }
    void SetFormUpdateEvent(UIEvent* inEvent) { this->Call(EeUiFormCall::SetEvent, 13, (intptr_t)inEvent); }
    void SetLayout(UILayoutUtility& inLayout) { this->Call(EeUiFormCall::SetLayout, ee_ui_form_pack_types(inLayout.left_type, inLayout.right_type, inLayout.top_type, inLayout.bottom_type), 0, UIF4(inLayout.left_offset, inLayout.right_offset, inLayout.top_offset, inLayout.bottom_offset)); }
    void SetTabbing(bool inTabbing) { this->Call(EeUiFormCall::SetTabbing, inTabbing); }
    bool SetTabStop(unsigned long inTabStop) { return this->Call(EeUiFormCall::SetTabStop, (intptr_t)inTabStop) != 0; }
    void UpdateHelpString() { this->Call(EeUiFormCall::UpdateHelpString); }
    intptr_t Virtual(EeUiFormSlot inSlot, intptr_t inA = 0, intptr_t inB = 0, float* ioF = NULL) { return ee_ui_form_virtual(this, inSlot, inA, inB, ioF); }
    EeUiFormKind GetKind() const { return ee_ui_form_kind(this->mRust); }
    intptr_t Call(EeUiFormCall inCall, intptr_t inA = 0, intptr_t inB = 0, float* ioF = NULL) const { return ee_ui_form_call(this->mRust, inCall, inA, inB, ioF); }
    URust<EeUiForm> mRust;
};
#endif
