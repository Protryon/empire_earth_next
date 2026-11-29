// C:\EEX\Low-Level Engine\Input System\Input System.h (RECONSTRUCTION; Input System.cpp 0x38abf..0x39715, gone).
// The two system devices. Not reachable from LowLevelEngine.h (the plug-ins don't use it).
#ifndef LLE_INPUTSYSTEM_H
#define LLE_INPUTSYSTEM_H

#include "lle/ISKeyboard.h"
#include "lle/ISMouse.h"

#include "lle/LLEForward.h"

// the two system devices, defined in Rust (ee_base input system.rs cpp_globals: ISInitialize, which made them, is
// ee_gamecpp_startup_part1's call of ee_base's initialize_globals since LLE/UI round 5)
extern LLE_API ISKeyboard* gISKeyboard;
extern LLE_API ISMouse* gISMouse;

#endif
