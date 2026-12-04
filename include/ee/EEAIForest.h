// EEAIForest.h
#ifndef EE_EEAIFOREST_H
#define EE_EEAIFOREST_H
#include "ee/EEAIArea.h"
#include "rust/sim/records.h"

class EEAIForest : public EEAIArea, private EeAStarForestRecord {
public:
    EeAStarForestRecord* Record() { return this; }
    const EeAStarForestRecord* Record() const { return this; }
    unsigned short GetID() const { return this->id; }

private:
    EEAIForest();
    ~EEAIForest();
};
#endif
