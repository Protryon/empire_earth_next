// UIEvent: whole in Rust (ee_ui eventobj.rs).
#ifndef LLE_UIEVENT_H
#define LLE_UIEVENT_H
#include "rust/ui/eventobj.h"
#include "rust/ui/slider_change.h"
#include "rust/ui/records.h"
#include "lle/UIObjHost.h"
class LLE_API UIEvent : public UReferenceCounter, public EeUiEventFields {
public:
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
    long ProcessEvent(UIForm* inForm, UIEntity* inEntity) { return ee_ui_event_process(this, inForm, inEntity); }
};
static_assert(sizeof(UReferenceCounter) == 16 && alignof(EeUiEventFields) == 8, "ee_ui eventobj.rs fields_of");
#endif
