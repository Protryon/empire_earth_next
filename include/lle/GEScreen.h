#ifndef LLE_GESCREEN_H
#define LLE_GESCREEN_H
#include "rust/render/dx7.h"
#include "lle/LLEForward.h"
typedef EeDx7VideoMode GEVideoMode;
class LLE_API GEScreen {
public:
    GETextureManager* mTextureManager = NULL;
    unsigned long mRasterizerIndex = 0;
    EeDx7Screen* mDX7;
};
#endif
