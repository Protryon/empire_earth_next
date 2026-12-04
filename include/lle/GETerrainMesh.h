#ifndef LLE_GETERRAINMESH_H
#define LLE_GETERRAINMESH_H
#include "rust/render/gestate.h"
#include "rust/render/ge.h"
#include "lle/LLEForward.h"
class LLE_API GETerrainMesh {
public:
    GETerrainMesh() : mRust(ee_ge_tm_game_new(this)) {}
    ~GETerrainMesh() { ee_ge_tm_destroy(this->mRust); }
    URust<EeGeTerrainMesh> mRust;
};
#endif
