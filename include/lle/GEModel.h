#ifndef LLE_GEMODEL_H
#define LLE_GEMODEL_H
#include "rust/render/gestate.h"
#include <stdint.h>
#include "rust/base/math.h"
#include "rust/render/ge.h"
#include "lle/LLEForward.h"
class LLE_API GEModel : public UReferenceCounter {
public:
    ~GEModel() { ee_ge_mod_destroy(this->mRust); }
    URust<EeGeModel> mRust;
};
#endif
