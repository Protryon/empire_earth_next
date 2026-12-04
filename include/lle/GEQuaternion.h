// C:\EEX\Low-Level Engine\Graphics Engine\GEQuaternion.h (RECONSTRUCTION). GEQuaternion.cpp (~0x10023219) holds the
// conversions, Normalize and Slerp; the rest is inline (GEBoundingBox.cpp emits it first, 0x10011ddf..).
#ifndef LLE_GEQUATERNION_H
#define LLE_GEQUATERNION_H
#include "lle/GERust.h"
#include "rust/base/records.h"

class GEQuaternion : public EeGeQuaternion {};   // the Rust record (mX, mY, mZ, mW; rust/base/math.h)

#endif
