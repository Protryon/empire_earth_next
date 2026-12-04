// ee/EEEvent.h: layout only as far as the verifier-exact
// functions that include it prove it (member names by offset are placeholders).
#ifndef EE_EVENT_H
#define EE_EVENT_H

#include <stdint.h>   // int32_t/uint32_t: the on-disk fields' fixed widths
#include "rust/sim/scenario.h"


// One effect of an event (from the tech tree's readers; provisional names): a 0x58-byte record of dbeffects (the
// original's fixed table at 0x531ff8 held 2000; now as many as the file has). An EEEvent holds indices into it.
typedef EeScenarioEvEffect EEEventEffect;   // the record is Rust's (ee_scenario event.rs), its fields' notes there

// The tech tree's two hook calls of the original (a tech researched: event 0x7d1; an epoch made available: 0x7d2)
// named events past its 1500-event table, so they never ran anything; now that the table has every dbevents row,
// they name no event at all (Trigger ignores a negative event), so a table of more than 2001 events does not run
// a row on every research.
const long kEventHookTechResearched = -0x7d1;
const long kEventHookEpochAvailable = -0x7d2;

extern "C" int64_t ee_scenariocpp_event(uint32_t inOp, const int64_t* a);   // EEEvent.cpp

// The record and the tables (every dbeffects record, the original's 2000 at 0x531ff8; every dbevents row, the
// original's 1500 at 0x55cf80) are Rust's (ee_sim scenario event.rs EeScenarioEvent, EvTable)
class EEEvent : public EeScenarioEvent {
public:
    long GetEffect(unsigned long inIndex) const { return inIndex < this->mNumEffects ? this->mEffects[inIndex] : 100000; }
    // the events by id: every dbevents row
    static EEEvent* Get(long inID) { return static_cast<EEEvent*>(ee_scenario_ev_event(inID)); }
};

#endif
