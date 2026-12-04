// EEEvent.h
#ifndef EE_EVENT_H
#define EE_EVENT_H
#include <stdint.h>   // int32_t/uint32_t: the on-disk fields' fixed widths
#include "rust/sim/scenario.h"

typedef EeScenarioEvEffect EEEventEffect;   // the record is Rust's (ee_scenario event.rs), its fields' notes there

const long kEventHookTechResearched = -0x7d1;
const long kEventHookEpochAvailable = -0x7d2;

extern "C" int64_t ee_scenariocpp_event(uint32_t inOp, const int64_t* a);   // EEEvent.cpp

class EEEvent : public EeScenarioEvent {
public:
    long GetEffect(unsigned long inIndex) const { return inIndex < this->mNumEffects ? this->mEffects[inIndex] : 100000; }
    static EEEvent* Get(long inID) { return static_cast<EEEvent*>(ee_scenario_ev_event(inID)); }
};
#endif
