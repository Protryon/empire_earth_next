#ifndef LLE_GRAPHICSENGINE_H
#define LLE_GRAPHICSENGINE_H
#include "lle/LLEForward.h"
#include "rust/render/ge.h"
inline long GEInitialize(FSFileSpec&, HINSTANCE__* const inInstance) { return ee_ge_initialize(inInstance); }
#endif
