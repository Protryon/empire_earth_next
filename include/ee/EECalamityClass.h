// EECalamityClass.h
#ifndef EE_EECALAMITYCLASS_H
#define EE_EECALAMITYCLASS_H
#include <stdint.h>   // int32_t/uint32_t: the on-disk fields' fixed widths

#include "rust/sim/records.h"
#include "rust/game/records.h"

static const float kCalamitySoundFalloff = 4.0f;

class EECalamityClass : public EeCalamityClassFields {
public:
    EECalamityClass() : EeCalamityClassFields() {  }
    unsigned long GetUnitSet() { return this->mUnitSet; }
};
#endif
