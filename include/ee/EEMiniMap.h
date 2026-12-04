#ifndef EE_EEMINIMAP_H
#define EE_EEMINIMAP_H
#include "rust/game/records.h"
#include "rust/game/rts.h"
#include "rust/game/app.h"
class GEScreen; class EEPlayer; class EEMap;
class EEMiniMap : public EeRtsMiniMapFields {
public:
    EEMiniMap(GEScreen* inScreen, EEMap* inMap, EEPlayer* inPlayer);
    ~EEMiniMap() { ee_app_minimap_free(this->mRust); ee_rts_minimap_destruct(this); }
    void RefreshView();
};
extern EEMiniMap* gMiniMap;
#endif
