// EEWheel.h
#ifndef EE_EEWHEEL_H
#define EE_EEWHEEL_H
class EEComplexUnit;
class GEModel;

class EEWheel {
public:
    EEWheel(GEModel* inModel);              // 0x23c86c (the radius: half the model's height)
    EEWheel(const EEWheel& inWheel);        // 0x23c8b1 (out of line: EEComplexUnit's wheel vector copies through it)
    void Update(EEComplexUnit* inUnit);     // 0x23c8ff: turns the wheel by the distance the unit moved

    GEModel* mModel;                        // +0x04
    float mRadius;                          // +0x08
    float mAngle;                           // +0x0c (wrapped into -2pi..)
};

bool EEIsWheelModel(GEModel* inModel);      // 0x23c8d9: the model's name starts with "wheel" (case-insensitive)
#endif
