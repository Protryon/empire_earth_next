#ifndef LLE_GEWINDOW_H
#define LLE_GEWINDOW_H
#include <stdbool.h>
struct PlatWindow;
#include "lle/LLEForward.h"
#include "rust/render/ge.h"
class LLE_API GEWindow {
public:
    ~GEWindow() { ee_ge_win_destroy(this->mRust); }
    URust<EeGeWin> mRust;
};
#endif
