// EEDatabaseTables.h: database table views (backed by Rust ee_data and gamecpp db_media.rs).
#ifndef EE_EEDATABASETABLES_H
#define EE_EEDATABASETABLES_H

#include <stddef.h>
#include <stdint.h>
#include "ee/EEWorldConstants.h"
#include "ee/EEDbList.h"
#include "rust/data/records.h"
#include "rust/game/records.h"

extern "C" EeDbPtrTable ee_db_terrains, ee_db_cliff_terrains;

class EEToHitTable {};

struct EEWorldTableEntry {
    float mFloatValue;
    float mFloatValue2;
    int32_t mUnusedDatabaseID;
    int32_t mUnusedIndex;
    int32_t mLongValue;
    uint32_t mLongValue2;
    int32_t mUnused;
};
static_assert(sizeof(EEWorldTableEntry) == 28, "on-disk record: 28 bytes on every target");

class EEWorldTable {
public:
    float GetFloatValue(EEWorldConstant inID) const { return ee_data_world_entry((uint32_t)inID).mFloatValue; }
    float GetFloatValue2(EEWorldConstant inID) const { return ee_data_world_entry((uint32_t)inID).mFloatValue2; }
    unsigned long GetLongValue(EEWorldConstant inID) const { return ee_data_world_entry((uint32_t)inID).mLongValue; }
    unsigned long GetLongValue2(EEWorldConstant inID) const { return ee_data_world_entry((uint32_t)inID).mLongValue2; }
};

extern EEWorldTable gWorldTable;

class EETerrainTable : public EeDataTerrainFields, public EeDataMediaUse, public EeGameTerrainMembers {
public:
    EETerrainTable() = delete;
    static EETerrainTable* Get(long inIndex)
    {
        EETerrainTable* theTable = (unsigned long)inIndex < ee_db_terrains.mSize ? (EETerrainTable*)ee_db_terrains.mData[inIndex] : NULL;
        return theTable != NULL && theTable->mID >= 0 ? theTable : NULL;
    }
};
static_assert(sizeof(EETerrainTable) == sizeof(EeGameTerrain) && offsetof(EETerrainTable, mName) == offsetof(EeGameTerrain, members),
              "EETerrainTable is a view of gamecpp db_media.rs EeGameTerrain");

class EECliffTerrainTable : public EeDataCliffTerrainFields, public EeGameCliffMembers {
public:
    EECliffTerrainTable() = delete;
};
static_assert(sizeof(EECliffTerrainTable) == sizeof(EeGameCliff) && offsetof(EECliffTerrainTable, mName) == offsetof(EeGameCliff, members),
              "EECliffTerrainTable is a view of gamecpp db_media.rs EeGameCliff");

class EETerrainTypeTable : public EeDataTerrainTypeFields {};

#endif
