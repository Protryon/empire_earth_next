// EEAIPathSubSector.h
#ifndef EE_EEAIPATHSUBSECTOR_H
#define EE_EEAIPATHSUBSECTOR_H
#include <stdint.h>
#include "rust/sim/records.h"
#include "lle/U2DSparseArray.h"

class EEAIPathSubSector : private EeAStarSubSectorRecord {
public:
    EeAStarSubSectorRecord* Record() { return this; }
    const EeAStarSubSectorRecord* Record() const { return this; }

    U2DSparseArrayPointContainer mTiles;    // +0x10 (0x1c)

private:
    EEAIPathSubSector();
    ~EEAIPathSubSector();
    EEAIPathSubSector(const EEAIPathSubSector&);
    EEAIPathSubSector& operator=(const EEAIPathSubSector&);
};
#endif
