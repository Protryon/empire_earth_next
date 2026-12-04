// C:\EEX\Low-Level Engine\User Interface\UIControl.h (RECONSTRUCTION). Abstract base of every form control.
#ifndef LLE_UICONTROL_H
#define LLE_UICONTROL_H
#include <map>
#include "lle/ISEntity.h"
#include "rust/ui/records.h"
#include "rust/ui/controlobj.h"   // EeUiControlCall, ee_ui_control_call
#include "rust/ui/ctlslots.h"
#include "rust/ui/mouse_ffi.h"
#include "lle/UIObjHost.h"   // UIEntity
#include "lle/UIManager.h"
#include "lle/GERhombus.h"
#include "rust/ui/lle_hosts.h"
#ifdef GetForm
#undef GetForm
#endif
class LLE_API UIControl : public UIEntity, public EeUiControlFields {
public:   // (public: the toolkit's shims, UIControl.cpp)
    long CopyData() { return (long)this->Slot(EeUiControlSlot::CopyData); }
    void GetBgColor(GEColor& outColor) const { static_cast<GERhombus*>(this->mBgRhombus)->GetColorPerVertex(outColor, outColor, outColor, outColor); }
    unsigned long GetDisplayMode() const { return this->mDisplayMode; }
    UIForm* GetForm() const { return static_cast<UIForm*>(this->mForm); }
    bool GetHelpString(UWideString& outString) const { return this->Slot(EeUiControlSlot::GetHelpString, (intptr_t)&outString) != 0; }
    GERasterizer* GetRasterizer() const { return this->GetForm()->GetManager()->GetRasterizer(); }
    const GERectangle& GetRectangle() const { return *reinterpret_cast<const GERectangle*>(&this->mRectangle); }
    bool GetTabable() const { return this->Slot(EeUiControlSlot::GetTabable) != 0; }
    UIEvent* GetTriggerEvent(unsigned long inEvent) { return (UIEvent*)this->Call(EeUiControlCall::TriggerEvent, inEvent); }
    unsigned long GetType() const { return ee_ui_control_type(this); }
    void ButtonDown() { this->Slot(EeUiControlSlot::ButtonDown); }
    void ButtonUp() { this->Slot(EeUiControlSlot::ButtonUp); }
    void SetBgColor(const GEColor& inColor) { ee_ui_control_virt(this, 1, UIF4(inColor)); }
    void SetDirty(bool inDirty) { this->KindVirt(EeUiControlSlot::SetDirty, inDirty) || this->Call(EeUiControlCall::SetDirty, inDirty); }
    void SetDisplayMode(unsigned long inMode) { this->Call(EeUiControlCall::SetDisplayMode, inMode); }
    void SetRectangle(const GERectangle& inRectangle) { ee_ui_control_set_rectangle(this, this, UIF4(inRectangle)); }
    void SetTriggerEvent(unsigned long inEvent, UIEvent* inTriggerEvent) { this->Call(EeUiControlCall::SetTrigger, inEvent, (intptr_t)inTriggerEvent); }
    void TabbedTo() { this->Slot(EeUiControlSlot::TabbedTo); }
    long UpdateMouse(const GE2DPoint& inLocation) { return ee_ui_control_update_mouse(this, &inLocation); }
    ~UIControl() { ee_ui_control_destruct(this); }
    static void operator delete(void* inObject) { if (!ee_ui_control_free_mem(inObject)) ::operator delete(inObject); }
    UIControl(unsigned long inType, unsigned long inId, const GERectangle& inRectangle, UIForm* inForm,
              unsigned long inIndex, unsigned long inBorderThickness, unsigned long inBorderType = 0)
        : UIEntity(1)
    {
        ee_ui_control_construct(this, this, inType, inId, reinterpret_cast<const float*>(&inRectangle), inForm, inIndex,
                                inBorderThickness, inBorderType);
    }
    intptr_t Call(EeUiControlCall inCall, intptr_t a = 0, intptr_t b = 0, float* f = NULL) const { return ee_ui_control_call(const_cast<UIControl*>(this), inCall, a, b, f); }
    EeUiControlKind GetKind() const { return this->mControlKind; }
    bool IsA(EeUiControlKind inClass) const { return ee_ui_control_is(this, inClass); }
    bool KindVirt(EeUiControlSlot inSlot, intptr_t inA = 0) { return ee_ui_control_kind_virt(this, this, inSlot, inA); }
    intptr_t Slot(EeUiControlSlot inSlot, intptr_t a = 0, intptr_t b = 0, float* f = NULL) const { return ee_ui_control_slot(const_cast<UIControl*>(this), inSlot, a, b, f); }
    intptr_t BaseSlot(EeUiControlKind inBase, EeUiControlSlot inSlot, intptr_t a = 0, intptr_t b = 0, float* f = NULL) { return ee_ui_control_base_slot(this, inBase, inSlot, a, b, f); }
};
template <class T> inline T* UIControlAs(UIControl* inControl, EeUiControlKind inKind)
    { return inControl != NULL && inControl->IsA(inKind) ? static_cast<T*>(inControl) : NULL; }
#include "platform/PlatString.h"   // GetMultiByteChar
#endif
