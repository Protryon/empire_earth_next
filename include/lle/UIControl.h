#ifndef LLE_UICONTROL_H
#define LLE_UICONTROL_H
#include "rust/ui/records.h"
#include "rust/ui/controlobj.h"
#include "rust/ui/ctlslots.h"
#include "rust/ui/buttonobj.h"
#include "rust/ui/lle_control.h"
#include "rust/ui/lle_hosts.h"
#include "rust/render/ge.h"
#include "lle/UIManager.h"
#ifdef GetForm
#undef GetForm
#endif
class LLE_API GERhombus {
public:
    GERhombus() : mRust(ee_ge_game_prim_new(this, EeGePrimKind::Rhombus)) {}
    ~GERhombus() { ee_ge_prim_destroy(this->mRust); }
    void GetColorPerVertex(GEColor& a, GEColor& b, GEColor& c, GEColor& d) const { ee_ge_prim_vertices4(this->mRust, EeGeBmpOp::VertexGetColor, &a, &b, &c, &d); }
    void SetColor(const GEColor& c) { ee_ge_prim_vertices4(this->mRust, EeGeBmpOp::VertexSetColor, &c, &c, &c, &c); }
    URust<EeGePrim> mRust;
};
class LLE_API UIControl : public UIEntity, public EeUiControlFields {
public:
    long CopyData() { return (long)ee_ui_control_slot(this, EeUiControlSlot::CopyData, 0, 0, NULL); }
    void GetBgColor(GEColor& c) const { static_cast<GERhombus*>(this->mBgRhombus)->GetColorPerVertex(c, c, c, c); }
    unsigned long GetDisplayMode() const { return this->mDisplayMode; }
    UIForm* GetForm() const { return static_cast<UIForm*>(this->mForm); }
    GERasterizer* GetRasterizer() const { return this->GetForm()->GetManager()->GetRasterizer(); }
    const GERectangle& GetRectangle() const { return *reinterpret_cast<const GERectangle*>(&this->mRectangle); }
    bool GetTabable() const { return ee_ui_control_slot(const_cast<UIControl*>(this), EeUiControlSlot::GetTabable, 0, 0, NULL) != 0; }
    UIEvent* GetTriggerEvent(unsigned long e) { return (UIEvent*)this->Call(EeUiControlCall::TriggerEvent, e); }
    unsigned long GetType() const { return ee_ui_control_type(this); }
    void ButtonUp() { ee_ui_control_slot(this, EeUiControlSlot::ButtonUp, 0, 0, NULL); }
    void SetBgColor(const GEColor& c) { ee_ui_control_virt(this, 1, UIF4(c)); }
    void SetDisplayMode(unsigned long m) { this->Call(EeUiControlCall::SetDisplayMode, m); }
    void SetTriggerEvent(unsigned long e, UIEvent* t) { this->Call(EeUiControlCall::SetTrigger, e, (intptr_t)t); }
    void TabbedTo() { ee_ui_control_slot(this, EeUiControlSlot::TabbedTo, 0, 0, NULL); }
    ~UIControl() { ee_ui_control_destruct(this); }
    static void operator delete(void* o) { if (!ee_ui_control_free_mem(o)) ::operator delete(o); }
    UIControl(unsigned long t, unsigned long id, const GERectangle& r, UIForm* fm, unsigned long idx, unsigned long b, unsigned long bt = 0)
        : UIEntity(1) { ee_ui_control_construct(this, this, t, id, reinterpret_cast<const float*>(&r), fm, idx, b, bt); }
    intptr_t Call(EeUiControlCall c, intptr_t a = 0, intptr_t b = 0, float* f = NULL) const { return ee_ui_control_call(const_cast<UIControl*>(this), c, a, b, f); }
    EeUiControlKind GetKind() const { return this->mControlKind; }
    bool KindVirt(EeUiControlSlot s, intptr_t a = 0) { return ee_ui_control_kind_virt(this, this, s, a); }
    intptr_t BaseSlot(EeUiControlKind k, EeUiControlSlot s, intptr_t a = 0, intptr_t b = 0, float* f = NULL) { return ee_ui_control_base_slot(this, k, s, a, b, f); }
};
template <class T> inline T* UIControlAs(UIControl* c, EeUiControlKind k) { return c != NULL && ee_ui_control_is(c, k) ? static_cast<T*>(c) : NULL; }
class LLE_API UIButton : public UIControl {
public:
    UIButton(unsigned long id, GEBitmap* n, GEBitmap* f, GEBitmap* p, const GERectangle& r, UIForm* fm, unsigned long idx, unsigned long b)
        : UIControl(kControlTypeButton, id, r, fm, idx, b, 1), mRust(ee_ui_button_new(this, ee_ui_button_host, n, f, p)) { this->mControlKind = EeUiControlKind::Button; }
    GEText* GetGEText() { return (GEText*)this->Call(EeUiButtonCall::Text); }
    void SetText(const UWideString& t, GEFont* f) { this->Call(EeUiButtonCall::SetText, (intptr_t)&t, (intptr_t)f); }
    intptr_t Call(EeUiButtonCall c, intptr_t a = 0, intptr_t b = 0, float* f = NULL) const { return ee_ui_button_call(this->mRust, c, a, b, f); }
    intptr_t SubCall(EeUiButtonCall c, intptr_t a = 0, intptr_t b = 0) const { return ee_ui_button_call(this->mRust, c, a, b, UIF4()); }
    EeUiButton* mRust;
};
#endif
