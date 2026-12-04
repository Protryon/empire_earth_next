// C:\EEX\Low-Level Engine\Graphics Engine\Graphics Engine.h (RECONSTRUCTION). The Graphics Engine's start-up and
#ifndef LLE_GRAPHICSENGINE_H
#define LLE_GRAPHICSENGINE_H
#include "lle/LLEForward.h"
#include "lle/GEColor.h"
#include "rust/render/ge.h"
inline long GEInitialize(FSFileSpec&, HINSTANCE__* const inInstance) { return ee_ge_initialize(inInstance); }
inline unsigned long GEPackColor(unsigned long inFormat, const GEColor& inColor, float inAlpha)
    { return ee_ge_pack_color_float(inFormat, inColor.GetRed(), inColor.GetGreen(), inColor.GetBlue(), inAlpha); }
#endif
