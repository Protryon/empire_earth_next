// EEStartingResources.h
#ifndef EE_EESTARTINGRESOURCES_H
#define EE_EESTARTINGRESOURCES_H
#include "ee/EEDbList.h"
#include "rust/data/records.h"

class EEStartingResources : public EeDataStartingResourcesFields {
public:
    template <class F> static long Load(F* inFile) { return EEDbLoadList(inFile, EeDataList::StartingResources); }
    static void Unload() { EEStartingResources::sTable.clear(); }

    static constexpr EEDbList<EEStartingResources, EeDataList::StartingResources> sTable{};
    static EEStartingResources* Get(unsigned long inIndex) { return EEStartingResources::sTable[inIndex]; }  // inline (lobby 0x5dde02) (provisional name)
};
#endif
