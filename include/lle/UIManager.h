#ifndef LLE_UIMANAGER_H
#define LLE_UIMANAGER_H
#include "lle/UIForm.h"
#include "rust/ui/managerobj.h"
#include "rust/game/records.h"
class LLE_API UIManager : public EeScreensUiManagerFields {
public:
    URust<EeUiManager> mRust;
};
#endif
