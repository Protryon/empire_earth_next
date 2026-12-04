// EEUCUpgradeTable.h
#ifndef EE_EEUCUPGRADETABLE_H
#define EE_EEUCUPGRADETABLE_H
#include "ee/EEDbList.h"
#include "ee/EEDbRecords.h"
#include "rust/data/records.h"

class EEUCUpgradeTable : public EeDataUpgradeFields {
public:
    template <class F> static long Load(F* inFile) { return EEDbLoadList(inFile, EeDataList::Upgrades); }
    static void Unload() { EEUCUpgradeTable::sTable.clear(); }

    static constexpr EEDbList<EEUCUpgradeTable, EeDataList::Upgrades> sTable{};   // Rust's list (ee/EEDbList.h)
};
#endif
