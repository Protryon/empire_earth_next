// C:\EEX\Empire Earth\RTS Map\EEMiniMap.h (RECONSTRUCTION; file name inferred). The mini map (RTTI
// EEMiniMap; cluster 0x11e266..0x1211c5). Only what the hot keys use.
#ifndef EE_EEMINIMAP_H
#define EE_EEMINIMAP_H

#include "rust/game/records.h"
#include "rust/game/rts.h"
#include "rust/game/app.h"

class GEScreen;
class EEPlayer;
class GE2DPoint;

// RTTI EEMiniMap > RTSMiniMap (vtables 0x441d44 / 0x441dc4; RTSMiniMap.cpp's ctor 0x1240b3 asserts mTerrainTexture,
// mWorldTexture, mTerrainCriticalSection, mUnitCriticalSection, mBattleFlags; EEMiniMap's ctor 0x11e3d4, sizeof
// 0x12188). Scenario/RTS lane round 5: RTSMiniMap (one subclass, a pure RedrawAll) folded in with no vtable; every
// member is the Rust record EeRtsMiniMapFields (ee_game rts minimap.rs), the only base, so the object is its record.
// The bodies are Rust (rts minimap.rs, gamecpp minimap.rs; the cells and dots: ee_app minimap.rs).
class EEMap;
class EEMiniMap : public EeRtsMiniMapFields {
public:
    EEMiniMap(GEScreen* inScreen, EEMap* inMap, EEPlayer* inPlayer);   // 0x11e3d4 (arguments inferred)
    // ??_G 0x11e4da, then RTSMiniMap's 0x124418: the Rust half, then the surfaces, locks and battle flags
    ~EEMiniMap() { ee_app_minimap_free(this->mRust); ee_rts_minimap_destruct(this); }
    // 0x11e7b1 (the editor's trigger screen after the view changes); RedrawAll 0x1200df and RedrawRect 0x120115 are
    // gamecpp minimap.rs' ee_gamecpp_minimap_redraw_all / _rect
    void RefreshView();
    // 0x124497: flags the cell under a world point (provisional name)
    void Ping(const GE2DPoint& inPoint) { ee_rts_minimap_ping(this, reinterpret_cast<const EeGe2DPoint*>(&inPoint)); }
};

extern EEMiniMap* gMiniMap;

#endif
