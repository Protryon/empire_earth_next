// EECameraControl.h
#ifndef EE_EECAMERACONTROL_H
#define EE_EECAMERACONTROL_H
#include "ee/EEUnitHandle.h"
#include "rust/game/records.h"

class GE3DPoint;
class EEUnit;

class EECameraControl : public EeAppCameraFields {
public:
    EECameraControl();
    void MoveTo(EEUnit* inUnitA, GE3DPoint inLocationA, bool inFlagA, float inDuration, EEUnit* inUnitB,
                  GE3DPoint inLocationB, bool inFlagB, float inZoom, float inTurnYaw, float inTurnPitch);
    float GetZoom() const { return this->mZoom; }

};
#endif
