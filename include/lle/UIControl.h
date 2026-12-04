#ifndef LLE_UICONTROL_H
#define LLE_UICONTROL_H
#include "rust/ui/records.h"
#include "rust/render/ge.h"
#include "lle/UIManager.h"
class LLE_API GERhombus {
public:
    URust<EeGePrim> mRust;
};
class LLE_API UIControl : public UIEntity, public EeUiControlFields {
};
#endif
