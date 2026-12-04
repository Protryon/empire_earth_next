// C:\EEX\Low-Level Engine\User Interface\UIForm.h (RECONSTRUCTION). A window of controls: entity groups, controls,
// backgrounds, hot keys, form events and the dirty-rectangle bookkeeping. UIForm.cpp (0x1007042f..0x10075330,
// __FILE__ asserts) held the ctors and the out-of-line members; the inline members were emitted first by
// UIBackground.cpp (0x10059559..0x10059795, declaration order). Vtable 0x10098b08 (20 slots, exported names).
// The original's sizeof was 0x1a0 (??_E stride 0x10059e1c); its members are the Rust form's now (see the class).
#ifndef LLE_UIFORM_H
#define LLE_UIFORM_H
#include "lle/LLEForward.h"

#include <stdint.h>   // int32_t/uint32_t: the on-disk fields' fixed widths

#include <vector>
#include <deque>

#include "lle/UILayoutUtility.h"
#include "rust/ui/formobj.h"
#include "rust/ui/lle_form.h"
#include "rust/ui/ids.h"
#include "rust/ui/records.h"
#include "lle/UIObjHost.h"
#include "lle/UIShims.h"


// The form record of the UI database (0x10c bytes; UIForm::Create 0x100716c0 reads it). Exported parameter type
// (??0UIForm@@QAE@PAVUIManager@@ABUUIDbDataForms@@_N@Z); field names are provisional, offsets proven by that ctor.
// struct UIDbDataForms: rust/ui/formobj.h (ee_ui formobj.rs DbForm, under the members' names; UI round 13)

// (the original's UICDatabase and UIEventData records, AddDatabaseControl's and AddEvent's parameters, are their two
// numbers: the table index and control; the event ID and type)


// The class is whole in Rust (rust/crates/ee_ui/src/formobj.rs, R6 ui round 16): its state (the controls, groups,
// backgrounds, hot keys, database records, events, the dirty-rectangle lists, the captures, the popup, the help text,
// the layout, the counts) and every method are the Rust object mRust; UIForm.cpp holds the forwarders, the ctors and
// the dtor, the database's Create and the host (the op switch, HostOp: a member, so that it has the friendship
// UIControl, UIHotKey, UIEntityGroup and UITextLabel give UIForm). The game's forms derive from it and are kinds of it
// (no vtable since LLE/UI round 10: Virtual); the Rust form calls the two it calls itself (SetHelpTextPopupLocation, DrawBackground) through the C++
// object. GetRectangle and GetMouseLocation answer the address of the Rust object's members (GERectangle's and
// GE2DPoint's layouts). The IME passes to the control holding the keyboard are the
// Rust form's (ee_ui lle_form.rs ee_ui_form_pass_to_keyboard), called by the Rust manager.
class LLE_API UIForm {
public:
    // Creates an empty form with the given control and group counts, tool tips and tabbing off
    UIForm(unsigned long inControlCount, unsigned long inControlGroupCount, UIManager* inManager,
           unsigned long inFormID, bool inUseGDIForText)
        : mRust(ee_ui_form_new(this, ee_ui_form_host, inControlCount, inControlGroupCount, inManager, inFormID,
                               inUseGDIForText)) {}
    // Creates a form from its UI database record: counts, layout, tool-tip settings, music file (lower-cased), tabbing
    UIForm(UIManager* inManager, const UIDbDataForms& inData, bool inUseGDIForText)
        : mRust(ee_ui_form_new_db(this, ee_ui_form_host, inManager, &inData, inUseGDIForText)) {}
    // Destroys the form, releasing its events, hot keys, groups, backgrounds, database-created controls and draw lock
    ~UIForm() { this->Virtual(EeUiFormSlot::Destroy); ee_ui_form_free(this->mRust); }
    // Passes a typed character to the control holding the keyboard
    long UpdateTranslatedKey(const char* inKey, short inRepeat) { return (long)this->Virtual(EeUiFormSlot::UpdateTranslatedKey, (intptr_t)inKey, inRepeat); }
    // Copies a hot key into the given group and the form's list, keeping both sorted by key count, always-fire keys last
    void AddHotKey(const UIHotKey& inHotKey, unsigned long inGroup) { this->Call(EeUiFormCall::AddHotKey, (intptr_t)&inHotKey, (intptr_t)inGroup); }
    void AddHotKey(unsigned long inKey, unsigned long inModifier1, unsigned long inModifier2,
                   unsigned long inModifier3, UIEvent* inJustPressedEvent, UIEvent* inPressedEvent,
                   UIEvent* inJustUnpressedEvent, UIEvent* inDoublePressedEvent, unsigned long inGroup,
                   bool inAlwaysFire)
    {
        ee_ui_form_add_hot_key(this->mRust, inKey, inModifier1, inModifier2, inModifier3, inJustPressedEvent,
                               inPressedEvent, inJustUnpressedEvent, inDoublePressedEvent, inGroup, inAlwaysFire);
    }
    // Draws a bitmap tiled over a tile area, clipped to the rectangle, one piece per tile
    long DrawBackground(GEBitmap* inBitmap, const GERectangle& inRectangle, const GERectangle& inDrawRectangle,
                        const GERectangle& inTileRectangle)
    {
        return ee_ui_form_draw_tiles(this->mRust, inBitmap, UIRect(inRectangle), UIRect(inDrawRectangle), UIRect(inTileRectangle));
    }
    // Draws text clipped around the form's clip rectangles, the copied popup or the IME candidate window
    long DrawClippedText(const GERectangle& inRectangle, GEText* inText, UIControl* inControl) { return (long)this->CallRect(EeUiFormCall::DrawClippedText, (intptr_t)inText, (intptr_t)inControl, inRectangle); }
    // Returns the background with the given ID, or NULL
    UIBackground* GetBackgroundByID(unsigned long inID) const { return reinterpret_cast<UIBackground*>(this->Call(EeUiFormCall::BackgroundById, (intptr_t)inID)); }
    UIControl* GetControl(unsigned long inIndex) const { return reinterpret_cast<UIControl*>(this->Call(EeUiFormCall::Control, (intptr_t)inIndex)); }
    // Returns the control with the given ID (NULL: none)
    UIControl* GetControlById(unsigned long inId) { return reinterpret_cast<UIControl*>(this->Call(EeUiFormCall::ControlById, (intptr_t)inId)); }
    unsigned long GetControlCount() const { return (unsigned long)this->Call(EeUiFormCall::ControlCount); }
    UIEntityGroup* GetEntityGroup(unsigned long inIndex) const { return reinterpret_cast<UIEntityGroup*>(this->Call(EeUiFormCall::EntityGroup, (intptr_t)inIndex)); }
    unsigned long GetFormID() const { return (unsigned long)this->Call(EeUiFormCall::FormId); }
    UIFormManager* GetFormManager() const { return reinterpret_cast<UIFormManager*>(this->Call(EeUiFormCall::FormManager)); }
    UIEvent* GetFormUpdateEvent() const { return reinterpret_cast<UIEvent*>(this->Call(EeUiFormCall::Event, 13)); }
    bool GetIsMouseCaptured() const { return this->Call(EeUiFormCall::MouseCaptured) != 0; }
    bool GetUseExclusiveCoords() const { return this->Call(EeUiFormCall::UseExclusiveCoords) != 0; }
    UIManager* GetManager() const { return reinterpret_cast<UIManager*>(this->Call(EeUiFormCall::Manager)); }
    const GE2DPoint& GetMouseLocation() const { return *reinterpret_cast<const GE2DPoint*>(this->Call(EeUiFormCall::MouseLocation)); }
    UIControl* GetMouseOverControl() const { return reinterpret_cast<UIControl*>(this->Call(EeUiFormCall::MouseOverControl)); }
    const GERectangle& GetRectangle() const { return *reinterpret_cast<const GERectangle*>(this->Call(EeUiFormCall::Rectangle)); }
    // Deletes every hot key of one group
    void RemoveAllHotKeysForAGroup(unsigned long inGroup) { this->Call(EeUiFormCall::RemoveAllHotKeysForAGroup, (intptr_t)inGroup); }
    // Deletes the first hot key of a group that matches the key and the three modifiers
    void RemoveHotKey(unsigned long inKey, unsigned long inModifier1, unsigned long inModifier2,
                      unsigned long inModifier3, unsigned long inGroup) { this->Call(EeUiFormCall::RemoveHotKeyKeys, ee_ui_form_pack_keys(inKey, inModifier1, inModifier2, inModifier3), (intptr_t)inGroup); }
    void SetFormActivateEvent(UIEvent* inEvent) { this->Call(EeUiFormCall::SetEvent, 14, (intptr_t)inEvent); }
    void SetFormCloseEvent(UIEvent* inEvent) { this->Call(EeUiFormCall::SetEvent, 1, (intptr_t)inEvent); }
    void SetFormDeactivateEvent(UIEvent* inEvent) { this->Call(EeUiFormCall::SetEvent, 15, (intptr_t)inEvent); }
    // Replaces the form manager, deleting the old one
    void SetFormManager(UIFormManager* inFormManager) { this->Call(EeUiFormCall::SetFormManager, (intptr_t)inFormManager); }
    // one (the event's index in the Rust form: formobj.rs EV_*)
    void SetFormOpenEvent(UIEvent* inEvent) { this->Call(EeUiFormCall::SetEvent, 0, (intptr_t)inEvent); }
    void SetFormUpdateEvent(UIEvent* inEvent) { this->Call(EeUiFormCall::SetEvent, 13, (intptr_t)inEvent); }
    void SetLayout(UILayoutUtility& inLayout) { this->Call(EeUiFormCall::SetLayout, ee_ui_form_pack_types(inLayout.GetLeftOffsetType(), inLayout.GetRightOffsetType(), inLayout.GetTopOffsetType(), inLayout.GetBottomOffsetType()), 0, UIF4(inLayout.GetLeftOffset(), inLayout.GetRightOffset(), inLayout.GetTopOffset(), inLayout.GetBottomOffset())); }
    // Turns keyboard tabbing on or off; turning it on moves the tab stop to the first tabbable control
    void SetTabbing(bool inTabbing) { this->Call(EeUiFormCall::SetTabbing, inTabbing); }
    // Moves the tab stop to a control if it exists and is tabbable; otherwise keeps the old stop and returns false
    bool SetTabStop(unsigned long inTabStop) { return this->Call(EeUiFormCall::SetTabStop, (intptr_t)inTabStop) != 0; }
    // Refreshes the help text from the control under the mouse, re-placing a tool tip that sizes itself to its text
    void UpdateHelpString() { this->Call(EeUiFormCall::UpdateHelpString); }
    // The once-virtual members (LLE/UI round 10: the family has no vtable)
    intptr_t Virtual(EeUiFormSlot inSlot, intptr_t inA = 0, intptr_t inB = 0, float* ioF = NULL) { return ee_ui_form_virtual(this, inSlot, inA, inB, ioF); }
    EeUiFormKind GetKind() const { return ee_ui_form_kind(this->mRust); }
    // the forwarders' one call into the Rust form (with a rectangle)
    intptr_t Call(EeUiFormCall inCall, intptr_t inA = 0, intptr_t inB = 0, float* ioF = NULL) const { return ee_ui_form_call(this->mRust, inCall, inA, inB, ioF); }
    intptr_t CallRect(EeUiFormCall inCall, intptr_t inA, intptr_t inB, const GERectangle& inRectangle) const { return this->Call(inCall, inA, inB, UIF4(inRectangle)); }

    URust<EeUiForm> mRust;                        // the state (formobj.rs)
};

// the enum (UI round 13): rust/ui/ids.h (ee_ui ids.rs)
#endif
