// The Graphics Engine's value types over Rust (docs/RUST_PLAN.md R4.3; LLE round 8): the C++ classes stay the types
#ifndef LLE_GERUST_H
#define LLE_GERUST_H
#include <stdint.h>
#include "rust/base/math.h"
#include "rust/render/geval.h"
#include "lle/LLEForward.h"
#define LLE_GERUST_MIRROR(C, R) \
    inline const R* GERust(const C& in) { return reinterpret_cast<const R*>(&in); } \
    inline R* GERust(C& in) { return reinterpret_cast<R*>(&in); } \
    inline const C& GECpp(const R& in) { return reinterpret_cast<const C&>(in); }
LLE_GERUST_MIRROR(GE2DPoint, EeGe2DPoint)
LLE_GERUST_MIRROR(GE3DPoint, EeGe3DPoint)
LLE_GERUST_MIRROR(GEVector, EeGeVector)
LLE_GERUST_MIRROR(GE3DLine, EeGe3DLine)
LLE_GERUST_MIRROR(GE3DPlane, EeGe3DPlane)
LLE_GERUST_MIRROR(GETransformation, EeGeTransformation)
LLE_GERUST_MIRROR(GEOrientation, EeGeOrientation)
LLE_GERUST_MIRROR(GEQuaternion, EeGeQuaternion)
LLE_GERUST_MIRROR(GEBoundingBox, EeGeBoundingBox)
LLE_GERUST_MIRROR(GERectangle, EeGeRectangle)
LLE_GERUST_MIRROR(GEViewport, EeGeViewport)
#undef LLE_GERUST_MIRROR
#endif
