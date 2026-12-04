// C:\EEX\Low-Level Engine\Graphics Engine\GEScreen.h (RECONSTRUCTION). Whole in Rust (ee_render dx7 scrobj.rs).
#ifndef LLE_GESCREEN_H
#define LLE_GESCREEN_H
#include "rust/render/dx7.h"
#include "lle/LLEForward.h"
typedef EeDx7VideoMode GEVideoMode;
class GXDirectDraw;

class LLE_API GEScreen {
public:
    GEScreen(void* inMonitor, GXDirectDraw* inDirectDraw, const UString& inName, bool inAttachedToDesktop,
             bool inSharesPrimary);
    ~GEScreen() { ee_dx7sc_destroy(this->mDX7); }
    long Capture(const GEWindow* inWindow, bool inToClipboard) { return ee_dx7sc_capture(this->mDX7, const_cast<GEWindow*>(inWindow), inToClipboard); }
    long CreateAWindow(const GE2DPoint& inOrigin, unsigned long inWidth, unsigned long inHeight,
                       const UString& inClassName, const UString& inTitle, GEWindow*& outWindow, unsigned long inStyle,
                       GEWindow* inParent);
    long Release(const GEWindow* inWindow) { return ee_dx7sc_release(this->mDX7, const_cast<GEWindow*>(inWindow)); }
    GETextureManager* GetTextureManager() const { return this->mTextureManager; }

    GETextureManager* mTextureManager = NULL;
    unsigned long mRasterizerIndex = 0;
    EeDx7Screen* mDX7;
};

#endif
