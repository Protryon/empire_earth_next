// C:\EEX\Empire Earth\Physics Thread\EEPhysics.h (RECONSTRUCTION; file name inferred) and
// the engine-side base RTSPhysics (C:\EEX\RTS Engine\Physics\RTSPhysics.h), folded into it. The physics
// (simulation) thread: RTTI EEPhysics > RTSPhysics (vtables 0x442304 / 0x442988). The game's instance is gPhysics (0x5318f0, 465 readers; new
// 0xfc bytes at 0x14392b). Member names from the ctors' asserts ("this->mThreadCreated" ...); the rest are provisional.
// Requires lle/LowLevelEngine.h (URandom).
#ifndef EE_EEPHYSICS_H
#define EE_EEPHYSICS_H

#include <stddef.h>   // offsetof: the view's static_assert
#include "rust/game/records.h"
#include "rust/sim/records.h"
#include "rust/game/rts.h"              // EeRtsPhysicsFields (RTSPhysics' plain members)
#include "rust/game/physics.h"

class FSFile;
class EEComplexUnit;
template <class T> class U2DPoint; typedef U2DPoint<long> EETileCoordinate;

// The physics simulation. The original's pair EEPhysics > RTSPhysics (RTSPhysics.cpp, ctor 0x161041, vtable 0x442988;
// only EEPhysics was ever created) is one class with no virtuals (scenario/RTS lane round 3): RTSPhysics' bodies are
// Rust (ee_game rts physics.rs: the construction, the teardown, the thread's loop, the messages, Load, Save,
// SetSpeed, the integer draw), EEPhysics' too (ee_game physics.rs). Game core round 27: the object is a Rust
// allocation (ee_game physics.rs EePhysicsObject: ee_physics_new, ee_physics_delete) and this class its view:
// - EeRtsPhysicsFields (rts physics.rs): RTSPhysics' plain members (mL28, mTimerRunning, mSpeed, mTimerInterval,
//   mTicksPerSecond, mTicksRun, mTicksOwed, mDefaultTicksPerSecond, mStopThread, mSlowPlayback, the graphics, the
//   thread, the events, the timer, the server queue's lock; the Rust loop reads the volatile ones with volatile
//   accesses);
// - EeUnitsPhysicsSaved (R5b.4, round 28; ee_units physics_save.rs): the plain block (the clocks, tick counters,
//   timing averages and the civ timer's flags); Load and Save are Rust over it;
// - EePhysicsMembers (physics.rs): the save-game lock, the input messages' count, the last out-of-synch checksum and
//   the Rust queues (the save and load requests, the unit swaps: were two std::vectors);
// - mRandom (RTSPhysics +0x18 in the original; seed 1).
class EEPhysics : public EeRtsPhysicsFields, public EeUnitsPhysicsSaved, public EePhysicsMembers {
public:
    EEPhysics() = delete;                   // made by ee_physics_new (new 0xfc at 0x14392b in the original)
    // the saved physics state (EEPMultiplayerHelper's Load/Save pass their arguments on): 0x152a4d, 0x153950
    long Load(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& inFile) { return ee_physics_load(this, &inFile, (uint32_t)inMajorVersion, (uint32_t)inMinorVersion); }
    long Save(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& outFile) { return ee_physics_save(this, &outFile, (uint32_t)inMajorVersion, (uint32_t)inMinorVersion); }
    // 0x153bd8
    void UpdateTiming() { ee_physics_update_timing(this); }

    // Not inline in the original: every GetRandom() site calls it (0x437ab: `add ecx, 0x18; jmp __imp_Generate`);
    // the inline-looking draws are `gPhysics->mRandom.Generate()` written directly. Names are provisional
    float GetRandom() { return this->mRandom.Generate(); }
    // 0x1612b9: inMinimum + (inMaximum - inMinimum) * a draw (the meteor storm)
    float GetRandom(float inMinimum, float inMaximum) { return this->mRandom.Generate() * (inMaximum - inMinimum) + inMinimum; }
    // 0x1612d3: an integer in [inMinimum, inMaximum] from the same draw (the group messages pick a unit)
    long GetRandom(long inMinimum, long inMaximum) { return ee_rts_physics_random_range(this, inMinimum, inMaximum); }
    // 0x161774 (EEMRecordFrames passes mF50; provisional name)
    void SetSpeed(float inSpeed) { ee_rts_physics_set_speed(this, inSpeed); }
    // inline: EEMRecordFrames stores +0x69 after it has pushed mF50 from the same `this` (provisional name)
    void SetSlowPlayback(bool inValue) { this->mSlowPlayback = inValue; this->SetSpeed(this->mSpeed); }

    float GetTickSeconds() const { return this->mTickSeconds; }  // inline (EEWheel::Update 0x23c99e loads it as a value) (provisional name)
    float GetGameClock() const { return this->mGameClock; }
    float GetTickTime() const { return this->mTickTime; }
    long GetGameTime() const { return this->mGameTime; }

    URandom mRandom;                        // (seed 1; provisional name)
};
static_assert(sizeof(EEPhysics) == sizeof(EePhysicsObject) && offsetof(EEPhysics, mRandom) == offsetof(EePhysicsObject, random),
              "EEPhysics is a view of ee_game physics.rs EePhysicsObject");

extern EEPhysics* gPhysics;
// port, TEST ONLY: the unit EEPhysics::UpdateUnits is stepping (NULL outside the loop); EE-SIM's --rng-trace names it
extern EEComplexUnit* gPhysicsSteppingUnit;
// port, TEST ONLY: called by the headless simulation's loop (RTSPhysics::Main) after every physics tick, under the
// world's write lock (NULL in the game); EE-SIM's --dump-tick
extern void (*gPhysicsAfterTickHook)(void);

#endif
