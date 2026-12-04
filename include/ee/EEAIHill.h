// EEAIHill.h
#ifndef EE_EEAIHILL_H
#define EE_EEAIHILL_H
#include "ee/EEAIArea.h"
#include "rust/sim/records.h"

class EEAIHill : public EEAIArea, private EeAStarHillRecord {
public:
    EeAStarHillRecord* Record() { return this; }
    const EeAStarHillRecord* Record() const { return this; }

private:
    EEAIHill();
    ~EEAIHill();
};
#endif
