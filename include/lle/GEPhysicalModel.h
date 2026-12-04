// C:\EEX\Low-Level Engine\Graphics Engine\GEPhysicalModel.h (RECONSTRUCTION). A placed, scaled model.
#ifndef LLE_GEPHYSICALMODEL_H
#define LLE_GEPHYSICALMODEL_H
#include <stddef.h>
#include "lle/GERust.h"
#include "rust/render/ge.h"
#include "lle/LLEForward.h"
class LLE_API GEPhysicalModel {             // sizeof 0x4c
public:
    GEPhysicalModel() : mModel(NULL), mScale(1.0f), mFrame(0) {}
    ~GEPhysicalModel() { this->SetModel(NULL); }   // releases its model
    unsigned long GetFrame() const { return this->mFrame; }
    const GETransformation& GetLocation() const { return this->mLocation; }
    GEModel* GetModel() const { return this->mModel; }
    float GetScale() const { return this->mScale; }
    static size_t ScaleOffset() { return offsetof(GEPhysicalModel, mScale); }
    static size_t FrameOffset() { return offsetof(GEPhysicalModel, mFrame); }
    bool Intersects(const GEPhysicalModel* inModel, const GE3DLine& inLine, bool inExact, unsigned long inLOD,
                    float inX, float inY, float inZ) const
    {
        return this->Intersects(inModel->GetLocation(), inModel->GetModel(), inModel->GetFrame(), inLine, inExact, inLOD,
                          inModel->GetScale() * inX, inModel->GetScale() * inY, inModel->GetScale() * inZ);
    }
    bool Intersects(const GEViewport& inViewport, bool inOrthographic) const
        { return ee_ge_pm_visible(this, GERust(inViewport), inOrthographic); }
    void SetFrame(unsigned long inFrame) { this->mFrame = inFrame; }
    void SetLocation(const GETransformation& inLocation) { this->mLocation = inLocation; }
    void SetLocationXY(float inX, float inY) { this->mLocation.SetPosition(inX, inY, this->mLocation.GetZ()); }
    void SetLocationXYZ(const GE3DPoint& inPoint) { this->mLocation.SetPosition(inPoint.GetX(), inPoint.GetY(), inPoint.GetZ()); }
    void SetModel(GEModel* inModel) { ee_ge_pm_set_model(reinterpret_cast<void**>(&this->mModel), inModel); }
    bool Intersects(const GETransformation& inLocation, const GEModel* inModel, unsigned long inFrame,
                    const GE3DLine& inLine, bool inExact, unsigned long inLOD, float inX, float inY, float inZ) const
        { return ee_ge_physical_scaled_walk(ee_ge_physical_table(), GERust(this->mLocation), this->mModel, this->mScale, this->mFrame, GERust(inLocation), inModel, inFrame, GERust(inLine), inExact, inLOD, inX, inY, inZ); }
    GETransformation mLocation;             // +0x00
    GEModel* mModel;                        // +0x40
    float mScale;                           // +0x44
    unsigned long mFrame;                   // +0x48
};
#endif
