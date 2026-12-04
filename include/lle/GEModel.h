// C:\EEX\Low-Level Engine\Graphics Engine\GEModel.h (RECONSTRUCTION). Whole in Rust (ee_render ge modobj.rs).
#ifndef LLE_GEMODEL_H
#define LLE_GEMODEL_H
#include "rust/render/gestate.h"
#include <stdint.h>
#include "rust/base/math.h"
#include "rust/render/ge.h"
#include "lle/LLEForward.h"
#include "lle/GERust.h"

class GEBoundingBox : public EeGeBoundingBox {
public:
    GEBoundingBox() : EeGeBoundingBox{{0.0f, 0.0f, 0.0f}, {1.0f, 1.0f, 1.0f}, 0.0f, 0.0f, 0.0f} { ee_ge_bbox_compute_dimensions(GERust(*this)); }
    float GetHeight() const { return this->mHeight; }
    float GetWidth() const { return this->mWidth; }
};

class LLE_API GEModel : public UReferenceCounter {
public:
    const GEBoundingBox& GetBoundingBox(unsigned long inLOD) const { return ((const GEBoundingBox*)ee_ge_mod_ptr(this->mRust, EeGeModPtr::BoundingBoxes))[inLOD]; }
    const GE3DPoint& GetCenterPoint() const { return *(const GE3DPoint*)ee_ge_mod_ptr(this->mRust, EeGeModPtr::Center); }
    const GETransformation& GetInternalTransform(unsigned long inFrame) const { return ((const GETransformation*)ee_ge_mod_ptr(this->mRust, EeGeModPtr::InternalTransforms))[inFrame]; }
    const UString& GetName() const { return *(const UString*)ee_ge_mod_ptr(this->mRust, EeGeModPtr::Name); }
    GEModel* GetParentModel() const { return (GEModel*)ee_ge_mod_get(this->mRust, EeGeModVal::Parent); }
    const GE3DPoint& GetTagPoint(unsigned long inIndex, unsigned long inFrame) const { return ((GE3DPoint* const*)ee_ge_mod_ptr(this->mRust, EeGeModPtr::FrameTagPoints))[inFrame][inIndex]; }
    GEModel(GEModelManager* inManager) : UReferenceCounter(URefKind<GEModel>(EeRefKind::GeModel)) { this->mRust = ee_ge_mod_new(&GEModel::Host, this, inManager); }
    ~GEModel() { ee_ge_mod_destroy(this->mRust); }
    static intptr_t Host(void* inOwner, EeGeModOp inOp, void* inObj, intptr_t a, intptr_t b, intptr_t c);

    URust<EeGeModel> mRust;
};

#endif
