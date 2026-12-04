#ifndef LLE_GEWINDOW_H
#define LLE_GEWINDOW_H
#include <stdbool.h>
struct PlatWindow;
#include "lle/LLEForward.h"
#include "rust/render/ge.h"
class LLE_API GEWindow {
public:
    GEWindow(PlatWindow* inWindow, unsigned long inWidth, unsigned long inHeight, unsigned long inDepth, bool inIsFullScreen)
        : mRust(ee_ge_game_win_new(this, inWindow, inWidth, inHeight, inDepth, inIsFullScreen)) {}
    ~GEWindow() { ee_ge_win_destroy(this->mRust); }
    URust<EeGeWin> mRust;
};
#endif
