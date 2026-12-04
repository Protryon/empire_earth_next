// EEAIContinent.h
#ifndef EE_EEAICONTINENT_H
#define EE_EEAICONTINENT_H
#include <vector>

#include "ee/EEAIArea.h"
#include "rust/sim/records.h"

class EEAIContinent : public EEAIArea, private EeAStarContinentRecord {
public:
    static EEAIContinent* New() { return (EEAIContinent*)(uintptr_t)ee_astar_object_new(EeAStarCmTable::Continents); }
    static void Delete(EEAIContinent* inObject) { ee_astar_object_delete(EeAStarCmTable::Continents, (uint64_t)(uintptr_t)inObject); }
    void GetShoreNextTo(unsigned short inID, std::vector<U2DPoint<long> >& outTiles)
        { ee_astar_continent_shore_next_to((uint64_t)(uintptr_t)this, inID, &outTiles, EEAIPushPoint); }
    void GetShoreInRegion(unsigned short inID, std::vector<U2DPoint<long> >& outTiles, long inKind)
        { this->GetShoreInRegions(std::vector<unsigned short>(1, inID), outTiles, inKind); }
    void GetShoreInRegions(const std::vector<unsigned short>& inIDs, std::vector<U2DPoint<long> >& outTiles, long inKind)
        { ee_astar_continent_shore_in_regions_into((uint64_t)(uintptr_t)this, inIDs.data(), inIDs.size(), inKind, &outTiles, EEAIClearList<std::vector<U2DPoint<long> > >, EEAIPushPoint); }
    unsigned char GetCategory() const { return this->category; }  // inline (GetRandomContinent 0x422dc8) (provisional name)
    unsigned short GetID() const { return this->id; }
    EeAStarContinentRecord* Record() { return this; }   // the record (ee_sim::astar cm_io.rs's layout)

private:
    EEAIContinent();
    ~EEAIContinent();
};
#endif
