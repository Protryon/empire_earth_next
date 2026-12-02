// C:\EEX\Low-Level Engine\Graphics Engine\GEModel.h (RECONSTRUCTION). A loaded/created 3D model; reference
// counted, owned by a GEModelManager. GEModel.cpp (0x1001eb9f..) and the 'GEModel <part>.cpp' units hold its members.
// Layout from the implicit copy ctor (0x10011536) and operator= (0x10011799) and the inline accessors, all emitted
// first by GEBoundingBox.cpp (0x100112f3..0x10011a4e); provisional names unless an export names them.
//
// port (R4.3, ninth part): the model is a whole Rust object (ee_ge modobj.rs): its transforms, centre, name, shared
// frames, frame arrays, LOD polygon arrays, materials, names, sub-models and counts with every method. The class's
// only member is that object; the accessors below forward to it (the arrays they index are its own), and GEModel.cpp
// is the forwarders and the host (the calls the model makes on other objects).
#ifndef LLE_GEMODEL_H
#define LLE_GEMODEL_H
#include "rust/render/gestate.h"

#include <map>
#include <stdint.h>
#include "rust/base/math.h"   // the model (ee_ge modobj.rs), its host's EeGeModOp
#include "rust/render/ge.h"

#include "lle/LLEForward.h"
#include "lle/GERust.h"

// C:\EEX\Low-Level Engine\Graphics Engine\GEBoundingBox.h (RECONSTRUCTION; folded here in LLE/UI round 2).
// GEBoundingBox.cpp 0x10013501..; the ctors, operator=, Define and the setters are inline (emitted first by
// GEBoundingBox.cpp itself, 0x10010550). (The two-corner constructor and Define, which nothing called, went.)
class GEBoundingBox : public EeGeBoundingBox {   // the Rust record (mBottomLeftFront, mTopRightBack, mWidth (x),
public:                                          // mHeight (z), mDepth (y); rust/base/math.h)
    GEBoundingBox() : EeGeBoundingBox{{0.0f, 0.0f, 0.0f}, {1.0f, 1.0f, 1.0f}, 0.0f, 0.0f, 0.0f} { this->ComputeDimensions(); }
    // the two corners, then the extents computed again (ee_ge_bbox_define)
    GEBoundingBox& operator=(const GEBoundingBox& inBox)
        { return *static_cast<GEBoundingBox*>(ee_ge_bbox_define(this, &inBox.mBottomLeftFront, &inBox.mTopRightBack)); }
    const GE3DPoint& GetBottomLeftFront() const { return GECpp(this->mBottomLeftFront); }
    float GetDepth() const { return this->mDepth; }
    float GetHeight() const { return this->mHeight; }
    const GE3DPoint& GetTopRightBack() const { return GECpp(this->mTopRightBack); }
    float GetWidth() const { return this->mWidth; }
    // the two corners from the file (an FSFileSpec), then the size; the first read error
    template <class F> long Load(F& inFile) { return ee_ge_bbox_load(GERust(*this), GERustFile(inFile)); }
    template <class F> long Save(F& inFile) { return ee_ge_bbox_save(GERust(*this), GERustFile(inFile)); }
    // the axis-aligned box around the eight transformed corners
    void Transform(const GETransformation& inTransformation, GEBoundingBox& outBox) const
        { ee_ge_bbox_transform(GERust(*this), GERust(inTransformation), GERust(outBox)); }
    // (Contains, the two Intersects, LineToPlaneIntersection and TransformPoint are Rust's alone: ee_ge bbox.rs)
    // each axis ordered (the first corner the minimum), then the width (x), height (z) and depth (y)
    void ComputeDimensions() { ee_ge_bbox_compute_dimensions(GERust(*this)); }
};

class LLE_API GEModel : public UReferenceCounter {   // sizeof 0x188 in the original (GEModelManager: operator new(0x188))
public:
    // inline members in declaration order (the folded ones sit at other addresses)
    const GEBoundingBox& GetBoundingBox(unsigned long inLOD) const { return this->GetBoundingBoxes()[inLOD]; }
    float GetBoundingRadius(unsigned long inLOD) const { return this->GetBoundingRadii()[inLOD]; }
    const GE3DPoint& GetCenterPoint() const { return *(const GE3DPoint*)ee_ge_mod_ptr(this->mRust, EeGeModPtr::Center); }
    bool GetClipToPlane(unsigned long inPlane) { return ee_ge_mod_clip(this->mRust, inPlane); }
    unsigned long GetFrameCount() const { return (unsigned long)ee_ge_mod_get(this->mRust, EeGeModVal::FrameCount); }
    float GetFractionalFramePosition() const { return ee_ge_mod_getf(this->mRust, EeGeModFloat::FractionalFramePosition); }
    unsigned long GetGraphicsCurrentFrame() const { return (unsigned long)ee_ge_mod_get(this->mRust, EeGeModVal::CurrentFrame); }
    unsigned long GetGraphicsNextFrame() const { return (unsigned long)ee_ge_mod_get(this->mRust, EeGeModVal::NextFrame); }
    const GETransformation& GetGraphicsPostModelTransform() const { return *(const GETransformation*)ee_ge_mod_ptr(this->mRust, EeGeModPtr::PostTransform); }
    const GETransformation& GetGraphicsPreModelTransform() const { return *(const GETransformation*)ee_ge_mod_ptr(this->mRust, EeGeModPtr::PreTransform); }
    float GetGraphicsScale() const { return ee_ge_mod_getf(this->mRust, EeGeModFloat::GraphicsScale); }
    const GETransformation& GetGraphicsTransform() const { return *(const GETransformation*)ee_ge_mod_ptr(this->mRust, EeGeModPtr::GraphicsTransform); }
    const GETransformation& GetInternalTransform(unsigned long inFrame) const { return this->GetInternalTransforms()[inFrame]; }
    unsigned long GetLODCount() const { return (unsigned long)ee_ge_mod_get(this->mRust, EeGeModVal::LodCount); }
    GEMaterial* GetMaterial(unsigned long inIndex) const { return this->GetMaterials()[inIndex]; }
    unsigned long GetMaterialCount() const { return (unsigned long)ee_ge_mod_get(this->mRust, EeGeModVal::MaterialCount); }
    float GetModelOpacity() const { return ee_ge_mod_getf(this->mRust, EeGeModFloat::Opacity); }
    const UString& GetName() const { return *(const UString*)ee_ge_mod_ptr(this->mRust, EeGeModPtr::Name); }
    GEModel* GetParentModel() const { return (GEModel*)ee_ge_mod_get(this->mRust, EeGeModVal::Parent); }
    GEPolygonArray* GetPolygonArray(unsigned long inLOD) { return this->GetPolygonArrays()[inLOD]; }
    unsigned long GetPolygonCount() const { return (unsigned long)ee_ge_mod_get(this->mRust, EeGeModVal::PolygonCount); }
    unsigned long GetPolygonCount(unsigned long inLOD) const { return ee_ge_mod_polygon_count(this->mRust, inLOD); }
    GEVertexArray* GetVertexArray(unsigned long inFrame) { return this->GetVertexArrays()[inFrame]; }
    unsigned long GetSubModelCount() const { return (unsigned long)ee_ge_mod_get(this->mRust, EeGeModVal::SubModelCount); }
    const GE3DPoint& GetTagPoint(unsigned long inIndex) const { return this->GetTagPointList()[inIndex]; }
    const GE3DPoint& GetTagPoint(unsigned long inIndex, unsigned long inFrame) const { return this->GetFrameTagPoints()[inFrame][inIndex]; }
    unsigned long GetTagPointCount() const { return (unsigned long)ee_ge_mod_get(this->mRust, EeGeModVal::TagPointCount); }
    GE3DPoint* GetTagPointList() const { return (GE3DPoint*)ee_ge_mod_ptr(this->mRust, EeGeModPtr::TagPoints); }
    void SetGraphicsPostModelTransform(const GETransformation& inTransform)
        { ee_ge_mod_set_transform(this->mRust, EeGeModXf::Post, 0, (const EeGeTransformation*)&inTransform); }

    // vtable 0x10097adc: slot 0 the deleting dtor, slot 1 Load (0x1001c3b4, 'GEModel Load.cpp': the .cem reader,
    // retired under D9; GEModelManager::LoadModel stores a glTF's model with ee_ge_mod_store_loaded)
    // Hides UReferenceCounter::Dereference: GEPhysicalModel calls this one, GEModelManager calls the base explicitly
    // (0x10004370) when it drops its own reference.
    // Releases a reference; when only the manager's (and one caller's) reference is left, removes it from the manager
    void Dereference() { ee_ge_mod_dereference(this->mRust); }
    void SetTexture(GETexture* inTexture, unsigned long inIndex) { ee_ge_mod_set_texture(this->mRust, inTexture, inIndex); }
    unsigned long SizeOf() { return ee_ge_mod_size_of(this->mRust); }
    // an empty model owned by a model manager, with one LOD and no data allocated
    GEModel(GEModelManager* inManager) : UReferenceCounter(URefKind<GEModel>(EeRefKind::GeModel)) { this->mRust = ee_ge_mod_new(&GEModel::Host, this, inManager); }
    // a named model with the counts and flags of CreateModel or CreateSubModel (EeGeManOp::ModelNew), its data
    // allocated (no shared frames)
    GEModel(const EeGeModelCreate& inArgs, const UString& inName, GEModelManager* inManager)
        : UReferenceCounter(URefKind<GEModel>(EeRefKind::GeModel)) { this->mRust = ee_ge_mod_new_with_counts(&GEModel::Host, this, inArgs.counts, &inName, inArgs.flags, inManager); }
    // frees the vertex, polygon and tag point arrays (shared frames once), releases the materials and sub-models
    ~GEModel() { ee_ge_mod_destroy(this->mRust); }
    // what the friends read (the store gate's digest), as accessors
    unsigned long GetVertexCount() const { return (unsigned long)ee_ge_mod_get(this->mRust, EeGeModVal::VertexCount); }
    unsigned long GetSharedFrameCount() const { return (unsigned long)ee_ge_mod_get(this->mRust, EeGeModVal::SharedFrameCount); }
    void GetSharedFrame(unsigned long inIndex, unsigned long& outFrame, long& outOffset) const
        { ee_ge_mod_shared_frame(this->mRust, inIndex, &outFrame, &outOffset); }
    const GETransformation* GetInternalTransforms() const { return (const GETransformation*)ee_ge_mod_ptr(this->mRust, EeGeModPtr::InternalTransforms); }
    const GEBoundingBox* GetBoundingBoxes() const { return (const GEBoundingBox*)ee_ge_mod_ptr(this->mRust, EeGeModPtr::BoundingBoxes); }
    const GEBoundingBox* GetGraphicsBoundingBoxPointer() const { return (const GEBoundingBox*)ee_ge_mod_ptr(this->mRust, EeGeModPtr::GraphicsBoundingBox); }
    const float* GetBoundingRadii() const { return (const float*)ee_ge_mod_ptr(this->mRust, EeGeModPtr::BoundingRadii); }
    GE3DPoint* const* GetFrameTagPoints() const { return (GE3DPoint* const*)ee_ge_mod_ptr(this->mRust, EeGeModPtr::FrameTagPoints); }
    GEMaterial* const* GetMaterials() const { return (GEMaterial* const*)ee_ge_mod_ptr(this->mRust, EeGeModPtr::Materials); }
    const UString* GetTextureFilenames() const { return (const UString*)ee_ge_mod_ptr(this->mRust, EeGeModPtr::TextureFilenames); }
    const UString* GetTagPointNames() const { return (const UString*)ee_ge_mod_ptr(this->mRust, EeGeModPtr::TagPointNames); }
    GEPolygonArray* const* GetPolygonArrays() const { return (GEPolygonArray* const*)ee_ge_mod_ptr(this->mRust, EeGeModPtr::PolygonArrays); }
    GEVertexArray* const* GetVertexArrays() const { return (GEVertexArray* const*)ee_ge_mod_ptr(this->mRust, EeGeModPtr::VertexArrays); }
    GEModel* const* GetSubModels() const { return (GEModel* const*)ee_ge_mod_ptr(this->mRust, EeGeModPtr::SubModels); }

    // The calls the model makes on other objects (EeGeModOp), in the original's statements
    static intptr_t Host(void* inOwner, EeGeModOp inOp, void* inObj, intptr_t a, intptr_t b, intptr_t c);

    URust<EeGeModel> mRust;                       // the model (ee_ge modobj.rs)
};

// (The LOD helper classes, lle/GELOD.h, followed GEModel here: deleted with 'GEModel LOD.cpp')

#endif
