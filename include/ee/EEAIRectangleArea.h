// EEAIRectangleArea.h
#ifndef EE_EEAIRECTANGLEAREA_H
#define EE_EEAIRECTANGLEAREA_H
#include "ee/EEAIArea.h"
#include "rust/sim/records.h"

class EEAIRectangleArea : public EEAIArea, private EeAStarRectRecord {
public:
    EeAStarRectRecord* Record() { return this; }
    const EeAStarRectRecord* Record() const { return this; }

private:
    EEAIRectangleArea();
    ~EEAIRectangleArea();
};
#endif
