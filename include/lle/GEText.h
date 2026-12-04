#ifndef LLE_GETEXT_H
#define LLE_GETEXT_H
#include "lle/LLEForward.h"
#include "rust/render/ge.h"
class LLE_API GEFont : public UReferenceCounter {
public:
    URust<EeGeFont> mRust;
};
class LLE_API GEText {
public:
    URust<EeGeText> mRust;
};
#endif
