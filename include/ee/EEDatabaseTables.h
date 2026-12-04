// EEDatabaseTables.h: database tables (backed by Rust ee_data).
#ifndef EE_EEDATABASETABLES_H
#define EE_EEDATABASETABLES_H

#include <stddef.h>
#include <stdint.h>
#include <vector>

#include "ee/EEWorldConstants.h"
#include "ee/EEDbList.h"
#include "rust/data/records.h"
#include "rust/game/records.h"
#include "lle/GEColor.h"
#include "rust/sim/combat.h"

const float kHeightEpsilon = 0.01f;

extern "C" EeDbPtrTable ee_db_terrains, ee_db_cliff_terrains;

class EEToHitTable {
public:
    template <class F> static long Load(F* inFile)
    {
        return EEDbReadRecords(inFile, ee_data_to_hit_record_size(), [](unsigned long inCount) { return inCount == 6; },
            [](unsigned long inIndex, const unsigned char* inRecord) { ee_data_to_hit_load(inIndex, inRecord); });
    }
};

struct EEWorldTableEntry {
    float mFloatValue;                      // +0x00
    float mFloatValue2;                     // +0x04
    int32_t mUnusedDatabaseID;              // +0x08
    int32_t mUnusedIndex;                   // +0x0c
    int32_t mLongValue;                     // +0x10
    uint32_t mLongValue2;                   // +0x14
    int32_t mUnused;                        // +0x18
};
static_assert(sizeof(EEWorldTableEntry) == 28, "on-disk record: 28 bytes on every target");

class EEWorldTable {
public:
    template <class F> long Load(F* inFile)
    {
        ee_data_world_clear();
        long theResult = EEDbReadRecords(inFile, ee_data_world_record_size(),
            [](unsigned long inCount) { ee_data_world_begin(inCount); return true; },
            [](unsigned long inIndex, const unsigned char* inRecord) { ee_data_world_load(inIndex, inRecord); }, true);
        gGameState.mGameSpeed = this->GetFloatValue(kWorldGameSpeedDefault);
        return theResult;
    }
    void Clear() { ee_data_world_clear(); }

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
    const long& GetUnitClass(unsigned long inIndex) const { return this->mUnitClasses[inIndex]; }
};
static_assert(sizeof(EETerrainTable) == sizeof(EeGameTerrain) && offsetof(EETerrainTable, mName) == offsetof(EeGameTerrain, members),
              "EETerrainTable is a view of gamecpp db_media.rs EeGameTerrain");

class EECliffTerrainTable : public EeDataCliffTerrainFields, public EeGameCliffMembers {
public:
    EECliffTerrainTable() = delete;
};
static_assert(sizeof(EECliffTerrainTable) == sizeof(EeGameCliff) && offsetof(EECliffTerrainTable, mName) == offsetof(EeGameCliff, members),
              "EECliffTerrainTable is a view of gamecpp db_media.rs EeGameCliff");

class EETerrainTypeTable : public EeDataTerrainTypeFields {
public:
    template <class F> static long Load(F* inFile) { return EEDbLoadList(inFile, EeDataList::TerrainTypes); }
    static void Unload() { EETerrainTypeTable::sTable.clear(); }
    template <class F> static long LoadDamageTables(F* inFile)
    {
        std::vector<int32_t> thePercents;
        unsigned long theCount = 0;
        bool theCounted = false;
        ee_combat_damage_table_clear();
        long theResult = EEDbReadRecords(inFile, ee_data_damage_table_record_size(),
            [&](unsigned long inCount) {
                theCount = inCount;
                theCounted = true;
                thePercents.resize(inCount * EE_COMBAT_DAMAGE_COLUMNS);
                return true;
            },
            [&](unsigned long inIndex, const unsigned char* inRecord) {
                ee_data_damage_table_from_record(inRecord, &thePercents[inIndex * EE_COMBAT_DAMAGE_COLUMNS]);
            });
        if (theCounted)
            ee_combat_damage_table_load(thePercents.empty() ? NULL : (const int32_t(*)[EE_COMBAT_DAMAGE_COLUMNS])&thePercents[0],
                                        (uint32_t)theCount, kHeightEpsilon, gWorldTable.GetFloatValue(kWorldDifficultyDamageScale),
                                        gWorldTable.GetFloatValue2(kWorldDifficultyDamageScale));
        return theResult;
    }
    static constexpr EEDbList<EETerrainTypeTable, EeDataList::TerrainTypes> sTable{};
    static EETerrainTypeTable* Get(unsigned long inIndex) { return inIndex < EETerrainTypeTable::sTable.size() ? EETerrainTypeTable::sTable[inIndex] : NULL; }
    static unsigned long GetCount() { return EETerrainTypeTable::sTable.size(); }
};

#endif
