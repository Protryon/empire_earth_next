// EEEffectManager.h: EEEffectManager (backed by Rust ee_render::gfx).
#ifndef EE_EEEFFECTMANAGER_H
#define EE_EEEFFECTMANAGER_H
#include "lle/LLEForward.h"
#include "rust/render/gfx.h"
#include "rust/sim/records.h"
typedef U2DPoint<long> EETileCoordinate;

class EEEffectManager {
public:
    EEEffectManager() : mRust(ee_gfx_manager_new()) {}
    EEEffectManager(const EEEffectManager&) = delete;
    EEEffectManager& operator=(const EEEffectManager&) = delete;
    ~EEEffectManager() { ee_gfx_manager_free(this->mRust); }
    EeGfxEffectManager* mRust;
};
#endif
