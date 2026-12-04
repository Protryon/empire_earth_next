// EEWheel.h
#ifndef EE_EEWHEEL_H
#define EE_EEWHEEL_H
class EEComplexUnit;
class GEModel;

class EEWheel {
public:
    EEWheel(const EEWheel& inWheel) : mModel(inWheel.mModel), mRadius(inWheel.mRadius), mAngle(inWheel.mAngle) {}
    void Update(EEComplexUnit* inUnit);     // 0x23c8ff: turns the wheel by the distance the unit moved

    GEModel* mModel;                        // +0x04
    float mRadius;                          // +0x08
    float mAngle;                           // +0x0c (wrapped into -2pi..)
};

#endif
