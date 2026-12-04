// EEUnitAction.h
#ifndef EE_EEUNITACTION_H
#define EE_EEUNITACTION_H
#include <stdint.h>

#include "rust/sim/records.h"

class EEUnitAction {
public:
    uint32_t mType;                         // the action id (5000 is the idle action)

private:
    EEUnitAction();                         // made only by the Rust scripts
};

#include "rust/sim/unit_ids.h"
#endif
