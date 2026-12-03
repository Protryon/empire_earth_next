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

// Game core round 27: the object is a Rust allocation (ee_game gamecpp db_media.rs EeGameTerrainColor: its mColor, the
// original's +0x04); this class is its view. (The load from textures\ColorPalette.png and the unload: db_media.rs.)
class EETerrainColorTable : public EeGameTerrainColor {
public:
    EETerrainColorTable() = delete;

    // inline (out-of-line COMDATs 0x11e208 / 0x11e1f0 after their first user, EEMap::Fn11DD95) (provisional names)
    static EETerrainColorTable* Get(unsigned long inIndex) { return inIndex < ee_db_terrain_colors.mSize ? (EETerrainColorTable*)ee_db_terrain_colors.mData[inIndex] : NULL; }
    static unsigned long GetCount() { return ee_db_terrain_colors.mSize; }
};

#endif
