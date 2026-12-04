// C:\EEX\Low-Level Engine\Graphics Engine\GETerrainMesh.h (RECONSTRUCTION). The diamond-shaped terrain height field,
// its tile/point rows and the per-frame visible polygon lists. GETerrainMesh.cpp (0x10026fde..0x10032ae2) holds the
// out-of-line members; the inline members of the original header were emitted first by GEBoundingBox.cpp
// (0x100125b7..0x10012ae4, in declaration order). The mesh is a whole Rust object now (rust/crates/ee_render/src/ge tmobj.rs,
// R4.3 eleventh part): every member below forwards to it, and its only member is the object. Requires
// lle/LowLevelEngine.h, GE3DPoint.h (GEVector), GEColor.h, GETextureCoordinate.h, GE3DLine.h (GE3DPlane).
#ifndef LLE_GETERRAINMESH_H
#define LLE_GETERRAINMESH_H

#include <stddef.h>
#include "rust/render/gestate.h"
#include "lle/GERust.h"
#include "rust/render/ge.h"

#include "lle/LLEForward.h"
struct EeGeTerrainMesh;   // the mesh (rust/ee_ge.h, ee_ge tmobj.rs)

class LLE_API GETerrainMesh {
public:
    GETerrainMesh();
    EeGeTerrainMesh* GetRust() const { return this->mRust; }
    ~GETerrainMesh() { ee_ge_tm_destroy(this->mRust); }

    const GE3DPlane& GetBackPlane() const { return *reinterpret_cast<const GE3DPlane*>(ee_ge_tm_plane(this->mRust, 1)); }
    void GetClosestTile(const GE3DLine& inLine, long& outX, long& outY) const { ee_ge_tm_closest_tile_line(this->mRust, GERust(inLine), &outX, &outY); }
    void GetClosestTile(const GE3DPoint& inPoint, long& outX, long& outY) const { ee_ge_tm_closest_tile_point(this->mRust, GERust(inPoint), &outX, &outY); }
    const GE3DPlane& GetFrontPlane() const { return *reinterpret_cast<const GE3DPlane*>(ee_ge_tm_plane(this->mRust, 0)); }
    bool GetIsValidTile(unsigned long inX, unsigned long inY) const { return ee_ge_tm_is_valid(this->mRust, inX, inY, true); }
    const GE3DPlane& GetLeftPlane() const { return *reinterpret_cast<const GE3DPlane*>(ee_ge_tm_plane(this->mRust, 2)); }
    float GetMeshZ(float inX, float inY) const { return ee_ge_tm_mesh_z(this->mRust, inX, inY); }
    const GE3DPlane& GetRightPlane() const { return *reinterpret_cast<const GE3DPlane*>(ee_ge_tm_plane(this->mRust, 3)); }

    URust<EeGeTerrainMesh> mRust;                 // the whole mesh (ee_ge tmobj.rs)
};

#endif
