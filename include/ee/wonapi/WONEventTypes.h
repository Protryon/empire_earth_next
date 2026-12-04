// WONGUI input event types for the game build (full enum frozen in tests/won/drv/won_frozen_drv_WONEventTypes.h).
#ifndef EE_WONAPI_WONEVENTTYPES_H
#define EE_WONAPI_WONEVENTTYPES_H
#ifdef EE_WON_DRIVER
#include "won_frozen_drv_WONEventTypes.h"
#else
namespace WONAPI {
enum WindowEventType {
    InputEvent_MouseMove = 2,
    InputEvent_MouseDown = 3,
    InputEvent_MouseUp = 6,
    InputEvent_KeyChar = 10
};
}
#endif
#endif
