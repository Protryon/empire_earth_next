// C:\EEX\Low-Level Engine\User Interface\UIEvent.h (RECONSTRUCTION). Base of the UI's triggered events (reference
// counted). Vtable 0x10098b5c: ProcessEvent (pure, named from the UIE* overrides), InitializeEvent, UninitializeEvent
// (no event overrode those two: Rust answers kErrorOK).
// The original's sizeof was 0xc.
//
// Whole in Rust (rust/crates/ee_ui/src/eventobj.rs, R6 ui round 21): the member is EeUiEventFields, the class's private
// base (the inline constructor reads it in place); Initialize and Uninitialize forward there, and the two loaders are
// Rust's (ee_ui lle_chains.rs db_*), calling out through HostOp: the virtuals, the events file and the owners.
#ifndef LLE_UIEVENT_H
#define LLE_UIEVENT_H

#include "rust/ui/eventobj.h"
#include "rust/ui/slider_change.h"
#include "lle/UIShims.h"
#include "rust/ui/records.h"
#include "lle/UIObjHost.h"


class LLE_API UIEvent : public UReferenceCounter, public EeUiEventFields {
public:
    // LLE/UI round 11: the seven subclasses (UIEMouseWheelScroll, UIESliderChange, EEScreenEvent, EESEERust,
    // EEUIEWonNetEvent, EELobbyGameDoneEvent, EESimEditorDone) are the event's kind and its three arguments;
    // ProcessEvent and the destructor's part are a match on the kind in Rust (eventobj.rs, the game's cpp_events.rs)
    explicit UIEvent(EeUiEventKind inKind = EeUiEventKind::Plain, uintptr_t inA = 0, uintptr_t inB = 0, uintptr_t inC = 0)
        : UReferenceCounter(URefKind<UIEvent>(EeRefKind::UiEvent))
    {
        this->mInitializeCount = 0;
        this->mEventKind = inKind;
        this->mEventArgs[0] = inA;
        this->mEventArgs[1] = inB;
        this->mEventArgs[2] = inC;
    }
    ~UIEvent() { ee_ui_event_drop(this); }
    long Initialize() { return ee_ui_event_call(this, ee_ui_event_host, EeUiEventCall::Initialize); }
    long ProcessEvent(UIForm* inForm, UIEntity* inEntity) { return ee_ui_event_process(this, inForm, inEntity); }
    long Uninitialize() { return ee_ui_event_call(this, ee_ui_event_host, EeUiEventCall::Uninitialize); }
    // a slider change's (once UIESliderChange): its Rust object (slider_change.rs)
    EeUiSliderChange* SliderChange() const { return reinterpret_cast<EeUiSliderChange*>(this->mEventArgs[0]); }
};

// the record follows UReferenceCounter's kind and count (ee_ui eventobj.rs fields_of)
static_assert(sizeof(UReferenceCounter) == 16 && alignof(EeUiEventFields) == 8, "ee_ui eventobj.rs fields_of");

// A slider change (once UIESliderChange): the label shows the slider's value times the modifier plus the offset
inline UIEvent* UISliderChangeNew(void* inLabel, float inModifier, long inOffset)
{
    return new UIEvent(EeUiEventKind::SliderChange, (uintptr_t)ee_ui_slider_change_new(inLabel, inModifier, inOffset));
}

#endif
