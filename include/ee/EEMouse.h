// EEMouse.h (RECONSTRUCTION; file name inferred). The game's mouse (RTTI EEMouse > RTSMouse; vtables 0x441320 /
// 0x441c74, sizeof 0xe0, ctor 0x10a9b0), created at startup into gMouse (0x531924, 0x1423d1; provisional name). The
// original's pair (only EEMouse was ever created; RTSMouse.cpp, __FILE__ 0x4beb70: ctor 0x11ab85, its asserts name
// mRenderLock/mInputLock, dtor 0x11acda) is one class with no virtuals (scenario/RTS lane round 3). Requires
// lle/GE2DPoint.h (and lle/GERectangle.h, included).
#ifndef EE_EEMOUSE_H
#define EE_EEMOUSE_H

#include "rust/game/records.h"
#include "rust/game/rts.h"              // EeRtsMouseFields (RTSMouse' plain members)
#include "rust/render/gfx.h"

class GEScreen;
class GESurface;
class TSCriticalSection;
class UReferenceCounter;

struct EeGfxMouseFrame;                      // ee_gfx mouse_frame.rs

// The bodies are Rust (ee_game rts mouse.rs: RTSMouse's; gamecpp ro_views.rs: EEMouse's Load and Release); the
// plain members are the record EeRtsMouseFields, the base (mSensitivity, mDesktopHeight, mDesktopWidth, mWheel,
// mPointer, mOverlay, mShiftMode, mBA2, mIsFrozen, then the original's +0x04 mPosition, +0x14 mBounds
// (GERectangle's operator= order top/left/bottom/right: +0x20/+0x18/+0x14/+0x1c), the frame (ee_gfx
// mouse_frame.rs: the drawn position +0x0c, the save-under records +0x24/+0x38, the ten pointer pictures +0x4c,
// EEMouse's fourteen (+0xa8 in the original) in slots 10..23, the frame's pointer +0x74, the in-frame and
// just-loaded flags +0xa1, +0xa3) and +0x78 mRenderLock, +0x7c mInputLock).
class EEMouse : public EeRtsMouseFields {
public:
    // 0x10a9b0: the engine's part (RTSMouse's 0x11ab85: the frame, the locks, the desktop's size, the defaults),
    // then the members registered for the Rust readers (ee_gfx input_views.rs)
    EEMouse();
    // ??_G 0x10aa66 (port: drops the registration), then RTSMouse's 0x11acda (the locks, the frame)
    ~EEMouse();
    // 0x10a9f1: the 14 extra pointer images, then the engine's (RTSMouse's 0x11b02b on inScreen's current mode);
    // the first load error (gamecpp ro_views.rs)
    long Load(GEScreen* inScreen);
    // 0x10aa38: the extra pointer images, then the engine's (RTSMouse's 0x11b373); 0
    long Release();
    // 0x11b3cc (under mInputLock after ISMouse::RefreshXY; provisional name)
    void Update() { ee_rts_mouse_update(this); }
    void SaveUnder(GESurface* inSurface, const GE2DPoint& inOrigin);
    void Draw(GESurface* inSurface, const GE2DPoint& inOrigin);
    long RestoreUnder(GESurface* inSurface, const GE2DPoint& inOrigin, bool inIsWindowed);  // 0x11ae5d (the original returns the CopyTo result, 0 on the first call: re-mangle names.txt 11ae5d with any retype)
    // inline: the game settings store the mouse sensitivity value first, then load gMouse (0x1d6c80, 0x1d88eb;
    // provisional name)
    void SetSensitivity(float inSensitivity) { this->mSensitivity = inSensitivity; }
    // inline (out-of-line COMDAT 0x140976 after its first user in Empire Earth.cpp 0x140306; 10 callers in 8 units)
    void SetBounds(const GERectangle& inBounds) { this->mBounds = inBounds; ee_gfx_mouse_clamp(reinterpret_cast<EeGe2DPoint*>(&this->mPosition), reinterpret_cast<const EeGeRectangle*>(&this->mBounds)); }
    // inline: Open 0x266038 loads gMouse once as `this` for the store and ClampPosition
    void SetPosition(const GE2DPoint& inPosition) { this->mPosition = inPosition; ee_gfx_mouse_clamp(reinterpret_cast<EeGe2DPoint*>(&this->mPosition), reinterpret_cast<const EeGeRectangle*>(&this->mBounds)); }
};

extern EEMouse* gMouse;

#endif
