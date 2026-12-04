// EEAIPathArea.h
#ifndef EE_EEAIPATHAREA_H
#define EE_EEAIPATHAREA_H
#include "ee/EEAIArea.h"
#include "rust/sim/records.h"

class EEAIPathArea : public EEAIArea, private EeAStarPathAreaRecord {
public:
    EeAStarPathAreaRecord* Record() { return this; }
    const EeAStarPathAreaRecord* Record() const { return this; }
    unsigned short GetID() const { return this->id; }

private:
    EEAIPathArea();
    ~EEAIPathArea();
    EEAIPathArea(const EEAIPathArea&);
    EEAIPathArea& operator=(const EEAIPathArea&);
};
#endif
