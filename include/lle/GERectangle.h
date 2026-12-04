#ifndef LLE_GERECTANGLE_H
#define LLE_GERECTANGLE_H
#include "lle/LLEForward.h"
#include "rust/base/records.h"
class GERectangle : public EeGeRectangle {
public:
    GERectangle() : EeGeRectangle{0.0f, 0.0f, 0.0f, 0.0f} {}
    GERectangle(float l, float t, float r, float b) : EeGeRectangle{b, l, r, t} {}
};
#endif
