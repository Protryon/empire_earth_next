// C:\EEX\Low-Level Engine\Graphics Engine\GETerrainMesh.h (RECONSTRUCTION). Whole in Rust (ee_render ge tmobj.rs).
#ifndef LLE_GETERRAINMESH_H
#define LLE_GETERRAINMESH_H
#include "rust/render/gestate.h"
#include "lle/GERust.h"
#include "rust/render/ge.h"
#include "lle/LLEForward.h"
class LLE_API GETerrainMesh {
public:
    GETerrainMesh();
    EeGeTerrainMesh* GetRust() const { return this->mRust; }
    ~GETerrainMesh() { ee_ge_tm_destroy(this->mRust); }
    void GetClosestTile(const GE3DPoint& inPoint, long& outX, long& outY) const { ee_ge_tm_closest_tile_point(this->mRust, GERust(inPoint), &outX, &outY); }
    float GetMeshZ(float inX, float inY) const { return ee_ge_tm_mesh_z(this->mRust, inX, inY); }
    URust<EeGeTerrainMesh> mRust;
};
#endif
