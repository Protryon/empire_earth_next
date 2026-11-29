// C:\EEX\RTS Engine\Graphics\RTSMousePointer.h (RECONSTRUCTION; file name inferred). The thread that draws the
// mouse pointer (RTTI RTSMousePointer, vtable 0x441c8c: only the destructor; the original's RTSMousePointer.cpp
// 0x11b54e..0x11b844, __FILE__ 0x4bec78; its asserts name mThreadCreated, mThreadDone, mThread). sizeof 0x20 in the
// original (its new-site size). Member names provisional unless an assert names them. Requires lle/LowLevelEngine.h
// (UString).
#ifndef EE_RTSMOUSEPOINTER_H
#define EE_RTSMOUSEPOINTER_H
#include "rust/game/records.h"   // EeRtsMousePointerFields
#include "rust/game/rts.h"

class GEWindow;
class RTSMouse;

// LLE/UI round 5: the members are the Rust record EeRtsMousePointerFields (ee_game rts mouse_pointer.rs: mSurface,
// mThread, mThreadCreated, mThreadDone, mMouse, mWindow, mIsShown, mQuit; the original's +0x04..+0x1d), a base; the
// bodies are Rust and read it directly (RTSMousePointer.cpp is gone).
class RTSMousePointer : public EeRtsMousePointerFields {
public:
    // 0x11b54e: creates the events, starts the thread (Main) at inThreadPriority, waits for it
    RTSMousePointer(RTSMouse* inMouse, GEWindow* inWindow, long inThreadPriority)
    {
        this->mWindow = inWindow;
        ee_rts_mouse_pointer_construct(this, inMouse, inThreadPriority);
    }
    // +0x00 (??_G 0x11b628; dtor 0x11b644)
    virtual ~RTSMousePointer() { ee_rts_mouse_pointer_destruct(this); }
};

extern UString gMousePointerThreadName;    // 0x52a240 (the thread's name; provisional name)
extern RTSMousePointer* gMousePointer;      // 0x5318fc (Empire Earth.cpp 0x140306 news it; EEGraphics::RestoreSurfaces waits on mB1C; provisional name)

#endif
