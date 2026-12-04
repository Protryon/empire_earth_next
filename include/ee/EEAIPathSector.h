// EEAIPathSector.h
#ifndef EE_EEAIPATHSECTOR_H
#define EE_EEAIPATHSECTOR_H
#include <stdint.h>
#include "rust/sim/records.h"

class EEAIPathSector : private EeAStarSectorRecord {
public:
    EeAStarSectorRecord* Record() { return this; }
    const EeAStarSectorRecord* Record() const { return this; }

private:
    EEAIPathSector();
    ~EEAIPathSector();
    EEAIPathSector(const EEAIPathSector&);
    EEAIPathSector& operator=(const EEAIPathSector&);
};
#endif
