// C:\EEX\Empire Earth\Empire Earth\EECameraControl.h (RECONSTRUCTION; file name inferred). The game camera (RTTI
// EECameraControl, vtable 0x441ec0; EECameraControl.cpp around 0x127654..). The
// world holds one at gWorld+0x9d0 (0x531710). Only what the UI events need; provisional names (by behaviour).
#ifndef EE_EECAMERACONTROL_H
#define EE_EECAMERACONTROL_H

#include <vector>
#include "ee/EEUnitHandle.h"
#include "rust/game/records.h"

class GE3DPoint;
class EEUnit;
class EECameraKey;                          // 0xa4-byte camera keys (provisional name; also EEScenarioManager+8)

// The camera is whole in Rust (rust/crates/ee_game/src/app camera.rs): the plain members below the methods are the record
// EeAppCameraFields (rust/ee_app.h) the class derives from, in the original's order and names (mQ014, mQ024 the
// start turns, mStartOffset, mStartFocus, mQ04C, mQ05C the end turns, mEndOffset, mEndFocus, mView, mTargetPoint (x =
// -10000: none), mFraction, mRate, mZoom, mWait, mWaited, mTurnYaw, mTurnPitch, mMode (3: free), mPathIndex, mChanged,
// mIsFollowingUnitB, mLocked, mB0FF); the GE values are their Rust mirrors (the same storage). Every body is Rust over
// the host in EECameraControl.cpp; the key list and the followed units' ids are Rust's too (gamecpp camera_io.rs).
class EECameraControl : public EeAppCameraFields {
public:
    // (slot 0 0x12779f, the destructor; port: no vtable, the record at 0: implicit)
    // The camera's other members (GetLocation 0x128129 and its siblings GetOffset, GetViewTurn, GetOffsetTurn;
    // SetLocation 0x129844, SetMode 0x1299c0, ClearUnitA 0x1299ed, ClearUnitB 0x129a04, SetZoom 0x129eb2, SetOffset
    // 0x129547, SetViewTurn 0x1295fd, SetOffsetTurn 0x1296b6, GetUnitTurn, StartPath 0x1286fa; ResetZoom, Revolve,
    // Rotate, Scroll) are Rust's: callers call rust/game/app.h's ee_app_camera_* with the camera, its host
    // (ee_gamecpp_camera_host) or the world camera's ee_screenscpp_camera_* (gamecpp camera_io.rs).
    EECameraControl();
    // 0x128996: the camera follows inUnitA/inUnitB (EEACenterCamera::Virtual4 passes the unit twice, (-10000, 0, 0),
    // false and zeros; provisional name and argument meanings)
    void MoveTo(EEUnit* inUnitA, GE3DPoint inLocationA, bool inFlagA, float inDuration, EEUnit* inUnitB,
                  GE3DPoint inLocationB, bool inFlagB, float inZoom, float inTurnYaw, float inTurnPitch);
    // inline (the grab scroll copies it to a temporary before its GetValue call, 0x1d9a5c)
    float GetZoom() const { return this->mZoom; }
    // port: the end offset as the C++ value class (the scenario's camera keys, the test fixture)
    const GE3DPoint& GetEndOffset() const { return reinterpret_cast<const GE3DPoint&>(this->mEndOffset); }

    // +0x004 the path keys (std::vector<EECameraKey>, 0xa4-byte POD elements): Rust's (gamecpp camera_io.rs KEYS)
    // +0x0d0, +0x0d4 the followed units (mUnitA, mUnitB: referenced; by id): Rust's (gamecpp camera_io.rs UNITS)
};

#endif
