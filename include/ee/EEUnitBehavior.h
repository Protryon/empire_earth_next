// EEUnitBehavior.h
#ifndef EE_EEUNITBEHAVIOR_H
#define EE_EEUNITBEHAVIOR_H
#include "ee/EEDbList.h"
#include "rust/data/records.h"

class EEUnitBehavior : public EeDataUnitBehaviorFields {
public:
    template <class F> static long Load(F* inFile) { return EEDbLoadList(inFile, EeDataList::UnitBehaviors); }
    static void Unload() { EEUnitBehavior::sTable.clear(); }
    static EEUnitBehavior* Get(unsigned long inIndex) { return EEUnitBehavior::sTable[inIndex]; }

    static constexpr EEDbList<EEUnitBehavior, EeDataList::UnitBehaviors> sTable{};   // Rust's list (ee/EEDbList.h)
};
#endif
