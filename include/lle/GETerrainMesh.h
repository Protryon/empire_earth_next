#pragma once
#include "rust/render/ge.h"
class GETerrainMesh {
public:
    GETerrainMesh() : mRust(ee_ge_tm_game_new(this)) {}
    ~GETerrainMesh() { ee_ge_tm_destroy(mRust); }
    EeGeTerrainMesh* mRust;
};
