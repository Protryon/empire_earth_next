#ifndef LLE_UIFORM_H
#define LLE_UIFORM_H
#include "lle/LLEForward.h"
#include "rust/ui/formobj.h"
class LLE_API UIEntity {
public:
    unsigned long mType;
};
class LLE_API UIForm {
public:
    URust<EeUiForm> mRust;
};
#endif
