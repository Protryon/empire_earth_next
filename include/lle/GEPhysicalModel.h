#pragma once
#include <stddef.h>
#include "rust/render/ge.h"
#include "lle/LLEForward.h"
class GEPhysicalModel {
public:
    GEPhysicalModel() : mModel(NULL), mScale(1.0f), mFrame(0) {}
    ~GEPhysicalModel() { ee_ge_pm_set_model(reinterpret_cast<void**>(&mModel), NULL); }
    const GETransformation& GetLocation() const { return mLocation; }
    static size_t ScaleOffset() { return offsetof(GEPhysicalModel, mScale); }
    static size_t FrameOffset() { return offsetof(GEPhysicalModel, mFrame); }
    GETransformation mLocation;
    GEModel* mModel;
    float mScale;
    unsigned long mFrame;
};
