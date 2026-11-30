// C:\EEX\Empire Earth\Graphics Thread\EEGraphics.h (RECONSTRUCTION). The graphics thread object (RTTI EEGraphics >
// RTSGraphics, vtable 0x4412c0, 10 slots; EEGraphics.cpp 0x10972b..0x10a9b0, __FILE__ 0x10977e; its engine base
// RTSGraphics, vtable 0x441c50, RTSGraphics.cpp 0x11a1cc..0x11ab55, __FILE__ 0x4be990, asserts naming mRenderNow,
// mThreadCreated, mThreadDone, mThread). The game's instance is gGraphics (0x5318f4).
// LLE/UI round 8 folded the pair into this one class with no virtuals: its members are the Rust record
// EeRtsGraphicsFields (rust/crates/ee_game/src/rts/graphics.rs; RTSGraphics' then EEGraphics' own), its bodies Rust
// (rts graphics.rs, gamecpp graphics.rs and render_to.rs), its render objects kinds (rts render_objects.rs).
// Names are provisional unless an assert names them. Requires lle/LowLevelEngine.h (TSThread, TSEvent).
#ifndef EE_EEGRAPHICS_H
#define EE_EEGRAPHICS_H

#include <stdint.h>
#include "rust/game/records.h"
#include "rust/game/rts.h"            // EeRtsGraphicsFields

class GERasterizer;
class GESurface;
class GEViewport;
class RTSMouse;
class TSEvent;
class UIManager;

// A screen capture request (EEUserInterface.cpp 0x27828f creates it: its assert names mCaptureComplete; the graphics
// thread fills mSurface and sets the event). Struct name and the other member names are provisional.
struct EEScreenCapture {
    long mWidth;                            // +0x00 (-1: capture the render target, else a size for Virtual24)
    GESurface* mSurface;                    // +0x04 (dereferenced by the requester)
    TSEvent* mCaptureComplete;              // +0x08 (named by EEUserInterface.cpp's assert)
    bool mIsPostGame;                       // +0x0c (a post-game capture: "EEPostGame-" and jpg)
};

class EEGraphics : public EeRtsGraphicsFields {   // RTTI EEGraphics > RTSGraphics
public:
    // 0x10977e (and RTSGraphics' 0x11a1cc): the events, the thread (Main) at inThreadPriority, waited for; the frame
    // lock mode 0 and mMessageQueueDone
    EEGraphics(GERasterizer* inRasterizer, unsigned long inScreen, RTSMouse* inMouse, UIManager* inUIManager,
               long inThreadPriority);
    ~EEGraphics();

    static unsigned long Main(void* inGraphics);   // 0x11a3d5 (the thread function; named by the ctor's assert)

    // the message posts (provisional names)
    void PostInitialiseScene() { this->mThread->Post(0x503, NULL, NULL, true); }
    void PostReleaseScene() { this->mThread->Post(0x504, NULL, NULL, true); }
    void PostFadeIn(unsigned long inValue) { this->mThread->Post(0x506, reinterpret_cast<void*>(inValue), NULL, true); }
    void PostFadeOut(unsigned long inValue) { this->mThread->Post(0x507, reinterpret_cast<void*>(inValue), NULL, true); }
    void PostLetterboxIn(unsigned long inValue) { this->mThread->Post(0x508, reinterpret_cast<void*>(inValue), NULL, true); }
    void PostLetterboxOut(unsigned long inValue) { this->mThread->Post(0x509, reinterpret_cast<void*>(inValue), NULL, true); }
    void PostSetFlag5B(bool inFlag) { this->mThread->Post(0x40a, (void*)inFlag, NULL, true); }
    void Shutdown() { ee_rts_graphics_shutdown(this); }
    void PostResume() { ee_rts_graphics_post_resume(this); }
};

extern EEGraphics* gGraphics;

class SEMixer;
extern SEMixer* gConductor;             // 0x5319c0 (the mixer; its conductor at +0) (provisional name)
bool EELobbyIsShown();                      // 0x297ed0: a global flag (the thread skips the frame while it is set) (provisional name)
void EELobbyLock();                         // 0x297f15: enters a global critical section (0x565858) (provisional name)
void EELobbyUnlock();                       // 0x297f21: leaves it (provisional name)
// port: the WON lobby's frame for RenderLobby (EELobbyInterface.cpp; the caller holds EELobbyLock): the composited
// frame, 32-bit pixels 0xFFRRGGBB, outWidth x outHeight pixels, outPitch bytes a row, showing the lobby's
// outLogicalWidth x outLogicalHeight (1024x768) surface, a serial that changes with each frame -> false when the lobby
// is not shown or has no frame yet (nothing to unlock then); EELobbyUnlockFrame after copying it.
bool EELobbyLockFrame(const uint32_t*& outPixels, int& outWidth, int& outHeight, int& outPitch, int& outLogicalWidth,
                      int& outLogicalHeight, uint32_t& outSerial);
void EELobbyUnlockFrame();
// port: the lobby's pixels per logical pixel and where it is shown, as fractions of the back buffer
// (PlatWindowManager::SetPixelScale, SetPresentRect; the caller holds EELobbyLock), and the logical size it is laid
// out for
void EELobbySetPresentation(float inScale, float inLeft, float inTop, float inWidth, float inHeight);
void EELobbyGetSurfaceSize(int& outWidth, int& outHeight);
extern UString gGraphicsThreadName;       // 0x52a260 (the thread's name; provisional name)

// the graphics thread's settings the messages change (EERenderObject.cpp's range, 0x10ac30..; cdecl free functions
// or statics: provisional names)
extern bool gB529066;                       // 0x529066 (cleared before each frame's render objects; provisional name)
extern bool gB529068;                       // 0x529068 (likewise)
extern long& gHiddenUnitsMode;
extern bool& gDrawGroundShadows;             // 0x5308d4 (the ground shadows are drawn; provisional name)

// Virtual24's globals (provisional names). Virtual24 saves and restores gOrthographicView/gB529065 and
// tiles the capture at the window size (unsigned: fild qword).
extern GEViewport gViewport;                // 0x5308f0 (Empire Earth.cpp)
extern bool& gOrthographicView;              // 0x5308e2 (= true while the tiles render)
extern bool gB529065;                       // 0x529065 (= true while Virtual24 runs)
extern bool& gAmbientEffectsEnabled;         // 0x5308d5 (EEE2DBattlefieldAmbient: the ambient effects run) (provisional name)
extern bool& gDrawBlood;                     // 0x5308df (EEE2DImpactBlood draws only when set) (provisional name)
extern unsigned long& gGameWindowWidth;      // 0x53087c (1024 with the free camera)
extern unsigned long& gGameWindowHeight;     // 0x530878 (768 with the free camera)
// 0x5309e0: the camera transformation (also EECCEarthquake.h; the 3D effects map their position through it,
// EEEffect3D::Queue 0x10520b) (provisional name)
// 0x4e8f08: the viewport the 3D effects reset the depth range of around their draws (SetDepthRange(0, 0), then
// (0, 1); EEE3DScreenFlash::DrawPass6 0xf8f1d) (provisional name)
extern GEViewport gU4E8F08;

#endif
