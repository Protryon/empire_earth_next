// EETerrainColorTable.h
#ifndef EE_EETERRAINCOLORTABLE_H
#define EE_EETERRAINCOLORTABLE_H
#include "rust/data/records.h"
#include "rust/game/records.h"
#include "lle/GEColor.h"
extern "C" EeDbPtrTable ee_db_terrain_colors;

class EETerrainColorTable : public EeGameTerrainColor {
public:
    EETerrainColorTable() = delete;

    static EETerrainColorTable* Get(unsigned long inIndex) { return inIndex < ee_db_terrain_colors.mSize ? (EETerrainColorTable*)ee_db_terrain_colors.mData[inIndex] : NULL; }
    static unsigned long GetCount() { return ee_db_terrain_colors.mSize; }
};
#endif
