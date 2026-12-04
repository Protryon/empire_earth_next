// EEMiniMap.h
#ifndef EE_EEMINIMAP_H
#define EE_EEMINIMAP_H
#include "rust/game/records.h"
#include "rust/game/rts.h"
#include "rust/game/app.h"

class GEScreen;
class EEPlayer;
class GE2DPoint;

class EEMap;
class EEMiniMap : public EeRtsMiniMapFields {
public:
    EEMiniMap(GEScreen* inScreen, EEMap* inMap, EEPlayer* inPlayer);   // 0x11e3d4 (arguments inferred)
    ~EEMiniMap() { ee_app_minimap_free(this->mRust); ee_rts_minimap_destruct(this); }
    void RefreshView();
    void Ping(const GE2DPoint& inPoint) { ee_rts_minimap_ping(this, reinterpret_cast<const EeGe2DPoint*>(&inPoint)); }
};

extern EEMiniMap* gMiniMap;
#endif
