#ifndef LLE_GEPHYSICALMODEL_H
#define LLE_GEPHYSICALMODEL_H
#include <stddef.h>
#include "rust/render/ge.h"
#include "lle/LLEForward.h"
class LLE_API GEPhysicalModel {
public:
    GEPhysicalModel() : mModel(NULL), mScale(1.0f), mFrame(0) {}
    ~GEPhysicalModel() { ee_ge_pm_set_model(reinterpret_cast<void**>(&this->mModel), NULL); }
    unsigned long GetFrame() const { return mFrame; }
    const GETransformation& GetLocation() const { return mLocation; }
    GEModel* GetModel() const { return mModel; }
    float GetScale() const { return mScale; }
    static size_t ScaleOffset() { return offsetof(GEPhysicalModel, mScale); }
    static size_t FrameOffset() { return offsetof(GEPhysicalModel, mFrame); }
    bool Intersects(const GEPhysicalModel* m, const GE3DLine& l, bool ex, unsigned long lod, float x, float y, float z) const
        { return ee_ge_physical_scaled_walk(ee_ge_physical_table(), GERust(mLocation), mModel, mScale, mFrame, GERust(m->mLocation), m->mModel, m->mFrame, GERust(l), ex, lod, m->mScale * x, m->mScale * y, m->mScale * z); }
    bool Intersects(const GEViewport& v, bool o) const { return ee_ge_pm_visible(this, GERust(v), o); }
    void SetLocation(const GETransformation& l) { mLocation = l; }
    void SetLocationXY(float x, float y) { mLocation.SetPosition(x, y, mLocation.GetZ()); }
    void SetLocationXYZ(const GE3DPoint& p) { mLocation.SetPosition(p.GetX(), p.GetY(), p.GetZ()); }
    GETransformation mLocation;
    GEModel* mModel;
    float mScale;
    unsigned long mFrame;
};
#endif
