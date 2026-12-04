#ifndef LLE_GECOLOR_H
#define LLE_GECOLOR_H
#include "lle/LLEForward.h"
class GEColor {
public:
    GEColor() : mRed(1.0f), mGreen(1.0f), mBlue(1.0f) {}
    GEColor(float inRed, float inGreen, float inBlue) : mRed(inRed), mGreen(inGreen), mBlue(inBlue) {}
    float mRed, mGreen, mBlue;
};
#endif
