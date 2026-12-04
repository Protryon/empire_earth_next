#ifndef LLE_GEPHYSICALMODEL_H
#define LLE_GEPHYSICALMODEL_H
#include <stddef.h>
#include "rust/render/ge.h"
#include "lle/LLEForward.h"
class LLE_API GEPhysicalModel {
public:
    GEPhysicalModel() : mModel(NULL), mScale(1.0f), mFrame(0) {}
    ~GEPhysicalModel() { ee_ge_pm_set_model(reinterpret_cast<void**>(&this->mModel), NULL); }
    const GETransformation& GetLocation() const { return mLocation; }
    static size_t ScaleOffset() { return offsetof(GEPhysicalModel, mScale); }
    static size_t FrameOffset() { return offsetof(GEPhysicalModel, mFrame); }
    GETransformation mLocation;
    GEModel* mModel;
    float mScale;
    unsigned long mFrame;
};
#endif
