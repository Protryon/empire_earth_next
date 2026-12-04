#ifndef LLE_GESURFACE_H
#define LLE_GESURFACE_H
#include "rust/render/gestate.h"
#include "rust/render/ge.h"
#include "rust/render/dx7.h"
#include "lle/LLEForward.h"
class LLE_API GESurface : public UReferenceCounter {
public:
    EeDx7Surface* mDX7;
    ~GESurface() { ee_dx7sf_destroy(mDX7); }
    unsigned long mLogicalShift = 0, mLogicalWidth = 0, mLogicalHeight = 0;
};
#endif
