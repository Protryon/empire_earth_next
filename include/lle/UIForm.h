#ifndef LLE_UIFORM_H
#define LLE_UIFORM_H
#include <stddef.h>
#include <stdint.h>
#include "lle/LLEForward.h"
#include "lle/UString.h"
#include "lle/UWideString.h"
#include "lle/GE2DPoint.h"
#include "lle/GEColor.h"
#include "lle/GERectangle.h"
#include "rust/ui/records.h"
#include "rust/ui/rect.h"
#include "rust/ui/layout_ffi.h"
#include "rust/ui/bgtableobj.h"
#include "rust/ui/controls_table.h"
#include "rust/ui/groupobj.h"
#include "rust/ui/tableobj.h"
#include "rust/ui/lle_hosts.h"
#include "rust/ui/formobj.h"
#include "rust/ui/lle_form.h"
#include "rust/ui/ids.h"
#include "rust/ui/eventobj.h"
struct UIDbDataForms;
class LLE_API UIEntity {
public:
    UIEntity(const UIEntity&) = delete;
    UIEntity& operator=(const UIEntity&) = delete;
    UIEntity(unsigned long inType) : mType(inType) {}
    unsigned long mType;
};
struct UIF4 {
    UIF4(float a = 0.0f, float b = 0.0f, float c = 0.0f, float d = 0.0f) : f{a, b, c, d} {}
    UIF4(const GEColor& c) : f{c.GetRed(), c.GetGreen(), c.GetBlue(), 0.0f} {}
    UIF4(const GERectangle& r) : f{r.mBottom, r.mLeft, r.mRight, r.mTop} {}
    operator float*() { return this->f; }
    float f[4];
};
class LLE_API UIEvent : public UReferenceCounter, public EeUiEventFields {
public:
    explicit UIEvent(EeUiEventKind inKind = EeUiEventKind::Plain, uintptr_t inA = 0, uintptr_t inB = 0, uintptr_t inC = 0)
        : UReferenceCounter(URefKind<UIEvent>(EeRefKind::UiEvent)), EeUiEventFields{0, inKind, {inA, inB, inC}} {}
    ~UIEvent() { ee_ui_event_drop(this); }
    long ProcessEvent(UIForm* inForm, UIEntity* inEntity) { return ee_ui_event_process(this, inForm, inEntity); }
};
static_assert(sizeof(UReferenceCounter) == 16 && alignof(EeUiEventFields) == 8, "ee_ui eventobj.rs fields_of");
static_assert(sizeof(GERectangle) == sizeof(EeUiRect) && offsetof(GERectangle, mBottom) == offsetof(EeUiRect, bottom) &&
              offsetof(GERectangle, mLeft) == offsetof(EeUiRect, left) && offsetof(GERectangle, mRight) == offsetof(EeUiRect, right) &&
              offsetof(GERectangle, mTop) == offsetof(EeUiRect, top), "ee_ui/src/rect.rs");
class LLE_API UILayoutUtility : public EeUiLayout { public: UILayoutUtility() { ee_ui_layout_init(this); } };
class LLE_API UIBackgroundTable : public EeUiBgTableFields { public: UString mTextureFile; };
class LLE_API UIControlsTable {
public:
    GEFont* GetFont() const { return static_cast<GEFont*>(ee_ui_controls_table_data(this->mRust)->font); }
    long GetID() const { return ee_ui_controls_table_data(this->mRust)->fields.id; }
    long GetFormIndex() const { return ee_ui_controls_table_data(this->mRust)->fields.form_index; }
    long GetBorderThickness() const { return ee_ui_controls_table_data(this->mRust)->fields.border_thickness; }
    bool GetStartChecked() const { return ee_ui_controls_table_data(this->mRust)->fields.start_checked; }
    URust<EeUiControlsTable> mRust;
};
class LLE_API UIEntityGroup {
public:
    void Disable() { ee_ui_entity_group_call(this->mRust, EeUiEntityGroupCall::Disable, 0); }
    void Enable() { ee_ui_entity_group_call(this->mRust, EeUiEntityGroupCall::Enable, 0); }
    bool GetIsEnabled() { return ee_ui_entity_group_call(this->mRust, EeUiEntityGroupCall::IsEnabled, 0) != 0; }
    URust<EeUiEntityGroup> mRust;
};
class LLE_API UIForm {
public:
    UIForm(unsigned long inControlCount, unsigned long inControlGroupCount, UIManager* inManager, unsigned long inFormID, bool inUseGDIForText)
        : mRust(ee_ui_form_new(this, ee_ui_form_host, inControlCount, inControlGroupCount, inManager, inFormID, inUseGDIForText)) {}
    UIForm(UIManager* inManager, const UIDbDataForms& inData, bool inUseGDIForText)
        : mRust(ee_ui_form_new_db(this, ee_ui_form_host, inManager, &inData, inUseGDIForText)) {}
    ~UIForm() { ee_ui_form_virtual(this, EeUiFormSlot::Destroy, 0, 0, NULL); ee_ui_form_free(this->mRust); }
    void AddHotKey(unsigned long k, unsigned long m1, unsigned long m2, unsigned long m3, UIEvent* jp, UIEvent* p, UIEvent* ju, UIEvent* dp, unsigned long g, bool af)
        { ee_ui_form_add_hot_key(this->mRust, k, m1, m2, m3, jp, p, ju, dp, g, af); }
    long DrawClippedText(const GERectangle& r, GEText* t, UIControl* c) { return (long)this->Call(EeUiFormCall::DrawClippedText, (intptr_t)t, (intptr_t)c, UIF4(r)); }
    UIControl* GetControl(unsigned long i) const { return reinterpret_cast<UIControl*>(this->Call(EeUiFormCall::Control, (intptr_t)i)); }
    UIControl* GetControlById(unsigned long id) { return reinterpret_cast<UIControl*>(this->Call(EeUiFormCall::ControlById, (intptr_t)id)); }
    unsigned long GetControlCount() const { return (unsigned long)this->Call(EeUiFormCall::ControlCount); }
    UIEntityGroup* GetEntityGroup(unsigned long i) const { return reinterpret_cast<UIEntityGroup*>(this->Call(EeUiFormCall::EntityGroup, (intptr_t)i)); }
    UIFormManager* GetFormManager() const { return reinterpret_cast<UIFormManager*>(this->Call(EeUiFormCall::FormManager)); }
    UIEvent* GetFormUpdateEvent() const { return reinterpret_cast<UIEvent*>(this->Call(EeUiFormCall::Event, 13)); }
    bool GetIsMouseCaptured() const { return this->Call(EeUiFormCall::MouseCaptured) != 0; }
    UIManager* GetManager() const { return reinterpret_cast<UIManager*>(this->Call(EeUiFormCall::Manager)); }
    void RemoveHotKey(unsigned long k, unsigned long m1, unsigned long m2, unsigned long m3, unsigned long g)
        { this->Call(EeUiFormCall::RemoveHotKeyKeys, ee_ui_form_pack_keys(k, m1, m2, m3), (intptr_t)g); }
    void SetFormActivateEvent(UIEvent* e) { this->Call(EeUiFormCall::SetEvent, 14, (intptr_t)e); }
    void SetFormCloseEvent(UIEvent* e) { this->Call(EeUiFormCall::SetEvent, 1, (intptr_t)e); }
    void SetFormDeactivateEvent(UIEvent* e) { this->Call(EeUiFormCall::SetEvent, 15, (intptr_t)e); }
    void SetFormManager(UIFormManager* m) { this->Call(EeUiFormCall::SetFormManager, (intptr_t)m); }
    void SetFormOpenEvent(UIEvent* e) { this->Call(EeUiFormCall::SetEvent, 0, (intptr_t)e); }
    void SetFormUpdateEvent(UIEvent* e) { this->Call(EeUiFormCall::SetEvent, 13, (intptr_t)e); }
    void SetTabbing(bool t) { this->Call(EeUiFormCall::SetTabbing, t); }
    bool SetTabStop(unsigned long s) { return this->Call(EeUiFormCall::SetTabStop, (intptr_t)s) != 0; }
    void UpdateHelpString() { this->Call(EeUiFormCall::UpdateHelpString); }
    EeUiFormKind GetKind() const { return ee_ui_form_kind(this->mRust); }
    intptr_t Call(EeUiFormCall c, intptr_t a = 0, intptr_t b = 0, float* f = NULL) const { return ee_ui_form_call(this->mRust, c, a, b, f); }
    URust<EeUiForm> mRust;
};
#endif
