// WONAPI GUI views for the game build (driver-only surface frozen in tests/won/drv/won_frozen_LobbyGUI.h).
#ifndef EE_WONAPI_WONLOBBYGUI_H
#define EE_WONAPI_WONLOBBYGUI_H
#ifdef EE_WON_DRIVER
#include "won_frozen_LobbyGUI.h"
#else
#include "ee/EEWonNet.h"
#include "rust/won_gui/records.h"
#include "rust/won_gui/imgobj.h"
#include "rust/won_gui/gamewin.h"
namespace WONAPI {
class Sound : public RefCount {};
class Image : public RefCount {
public:
    EeWonImage* mRust;
    Image() = delete;
};
class Container : public RefCount { public: Container() = delete; };
class WindowManager : public RefCount {
public:
    static WindowManager* GetDefaultWindowManager() { return (WindowManager*)ee_won_wm_default(); }
    WindowManager() = delete;
};
}
#include "ee/wonapi/WONLobbyResource.h"
namespace WONAPI {
#include "ee/wonapi/WONLobbyModelObj.h"
}
#endif
#endif
