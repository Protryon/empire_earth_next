// EEAIChokePoint.h
#ifndef EE_EEAICHOKEPOINT_H
#define EE_EEAICHOKEPOINT_H
#include <stdint.h>
#include "ee/EEAIArea.h"
#include "rust/sim/records.h"

class EEAIChokePoint : public EEAIArea, private EeAStarChokeRecord {
public:
    EeAStarChokeRecord* Record() { return this; }
    const EeAStarChokeRecord* Record() const { return this; }

private:
    EEAIChokePoint();
    ~EEAIChokePoint();
    EEAIChokePoint(const EEAIChokePoint&);
    EEAIChokePoint& operator=(const EEAIChokePoint&);
};
#endif
