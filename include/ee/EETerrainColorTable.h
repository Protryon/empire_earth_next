// C:\EEX\Empire Earth\Database\EETerrainColorTable.h (RECONSTRUCTION; layout proven: EETerrainColorTable sizeof 0x10 =
// its new-site size, ctor 0xdaeac exact in EETerrainColorTable.cpp; names are provisional). One
// colour of the terrain palette (textures\ColorPalette.png) and the static table of them. RTTI EETerrainColorTable
// (no base), vtable 0x43f7d8 (one slot: the deleting dtor 0xdb14c); sizeof 0x10 (Load's `new`). Defined by
// EETerrainColorTable.cpp 0xdae63..0xdb169. Requires <vector>, lle/GEColor.h.
#ifndef EE_EETERRAINCOLORTABLE_H
#define EE_EETERRAINCOLORTABLE_H

#include "rust/data/records.h"
#include "rust/game/records.h"
#include "lle/GEColor.h"
// the colours' table (0x8e86a8 EETerrainColorTable::sTable; Rust's: ee_data db_tables.rs)
extern "C" EeDbPtrTable ee_db_terrain_colors;

class EETerrainColorTable {
public:
    // Creates an empty terrain colour entry
    EETerrainColorTable() {  }

    // (the load from textures\ColorPalette.png and the unload: ee_game gamecpp db_media.rs)

    GEColor mColor;                                             // +0x04 (the ctor's three fld1 are GEColor's
                                                                // inline default ctor: the vptr store follows)

    // inline (out-of-line COMDATs 0x11e208 / 0x11e1f0 after their first user, EEMap::Fn11DD95) (provisional names)
    static EETerrainColorTable* Get(unsigned long inIndex) { return inIndex < ee_db_terrain_colors.mSize ? (EETerrainColorTable*)ee_db_terrain_colors.mData[inIndex] : NULL; }
    static unsigned long GetCount() { return ee_db_terrain_colors.mSize; }
};

#endif
