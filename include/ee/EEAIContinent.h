// EEAIContinent.h
#ifndef EE_EEAICONTINENT_H
#define EE_EEAICONTINENT_H
#include "ee/EEAIArea.h"
#include "rust/sim/records.h"

class EEAIContinent : public EEAIArea, private EeAStarContinentRecord {
public:
    EeAStarContinentRecord* Record() { return this; }
};
#endif
