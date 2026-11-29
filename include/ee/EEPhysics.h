// C:\EEX\Empire Earth\Physics Thread\EEPhysics.h (RECONSTRUCTION; file name inferred) and
// the engine-side base RTSPhysics (C:\EEX\RTS Engine\Physics\RTSPhysics.h), folded into it. The physics
// (simulation) thread: RTTI EEPhysics > RTSPhysics (vtables 0x442304 / 0x442988). The game's instance is gPhysics (0x5318f0, 465 readers; new
// 0xfc bytes at 0x14392b). Member names from the ctors' asserts ("this->mThreadCreated" ...); the rest are provisional.
// Requires lle/LowLevelEngine.h (URandom, TS*), <vector>.
#ifndef EE_EEPHYSICS_H
#define EE_EEPHYSICS_H

#include <vector>
#include <deque>
#include "rust/game/records.h"
#include "rust/sim/records.h"
#include "rust/game/rts.h"              // EeRtsPhysicsFields (RTSPhysics' plain members)
#include "rust/game/physics.h"

class FSFile;
class RTSGraphics;
class EEGraphics;
class EEUnit;
class EEComplexUnit;
class NEMessage;
struct EeTimeTimer;   // the game timer (rust/base/time.h)
class TSCriticalSection;
class TSEvent;
class TSThread;
template <class T> class U2DPoint; typedef U2DPoint<long> EETileCoordinate;

// a queued unit replacement (0x1534d1 swaps them in the contagion manager and the effects; provisional names)
struct EEPUnitSwap {
    EEComplexUnit* mOld;                    // +0x00 (GetUnitSwapKind reads mIsCitizen of both)
    EEComplexUnit* mNew;                    // +0x04
};

// The physics simulation. The original's pair EEPhysics > RTSPhysics (RTSPhysics.cpp, ctor 0x161041, vtable 0x442988;
// only EEPhysics was ever created) is one class with no virtuals (scenario/RTS lane round 3): RTSPhysics' bodies are
// Rust (ee_game rts physics.rs: the construction, the teardown, the thread's loop, the messages, Load, Save,
// SetSpeed, the integer draw), EEPhysics' too (ee_game physics.rs). Two records are its bases:
// - EeRtsPhysicsFields (rts physics.rs): RTSPhysics' plain members (mL28, mTimerRunning, mSpeed, mTimerInterval,
//   mTicksPerSecond, mTicksRun, mTicksOwed, mDefaultTicksPerSecond, mStopThread, mSlowPlayback, the graphics, the
//   thread, the events, the timer, the server queue's lock; the Rust loop reads the volatile ones with volatile
//   accesses);
// - EeUnitsPhysicsSaved (R5b.4, round 28; ee_units physics_save.rs): the plain block +0x080 .. +0x0e8 (the clocks,
//   tick counters, timing averages and the civ timer's flags; names, types and order kept); Load and Save are Rust
//   over it.
class EEPhysics : public EeRtsPhysicsFields, public EeUnitsPhysicsSaved {   // sizeof 0xfc; EEPhysics.cpp (__FILE__ 0x151cb4), ctor 0x151c5a
public:
    EEPhysics(EEGraphics* inGraphics, EeTimeTimer* inTimer);   // 0x151c5a (new 0xfc at 0x14392b)
    ~EEPhysics();                           // (??_G 0x151cd4)
    // the saved physics state (EEPMultiplayerHelper's Load/Save pass their arguments on): 0x152a4d, 0x153950
    long Load(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& inFile) { return ee_physics_load(this, &inFile, (uint32_t)inMajorVersion, (uint32_t)inMinorVersion); }
    long Save(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& outFile) { return ee_physics_save(this, &outFile, (uint32_t)inMajorVersion, (uint32_t)inMinorVersion); }
    // 0x152f35
    void QueueServerMessage(NEMessage* inMessage) { this->mServerMessages.push_back(inMessage); }
    // 0x153bd8
    void UpdateTiming() { ee_physics_update_timing(this); }
    void Tick();                            // 0x153082 (out of line: the test profile's harness hook)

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

    // (provisional names)
    // 0x153836 (Tick's; provisional name)
    void ReportStatistics();                // 0x153836 (out of line: the test profile's harness hook)
    UWideString GetTimeString();

    // RTSPhysics +0x04 (QueueServerMessage pushes, the loop pops and dereferences): a deque
    std::deque<NEMessage*> mServerMessages;
    URandom mRandom;                        // RTSPhysics +0x18 (seed 1; provisional name)
    std::vector<NEMessage*> mLoadSaveRequests;  // +0x06c (queued under mSaveGameLock, referenced; Init dereferences them)
    TSCriticalSection* mSaveGameLock;       // +0x07c
    // +0x080 mCurrentTick .. +0x0e8 mResourceTimerPending: the record EeUnitsPhysicsSaved (the base above)
    float GetTickSeconds() const { return this->mTickSeconds; }  // inline (EEWheel::Update 0x23c99e loads it as a value) (provisional name)
    float GetGameClock() const { return this->mGameClock; }
    float GetTickTime() const { return this->mTickTime; }
    long GetGameTime() const { return this->mGameTime; }
    std::vector<EEPUnitSwap> mUnitSwaps;    // +0x0ec (QueueUnitSwap; the `_Buy` is vector<EETileCoordinate>'s ICF twin)
    // New members (R5a.5): the physics totals that were the globals 0x531cf0 / 0x531cf4 (gU531CF0 / gU531CF4)
    long mInputMessagesProcessed;           // the user-input messages executed (Init clears it; part of the out-of-synch checksum)
    unsigned long mLastOutOfSynchChecksum;  // GetOutOfSynchChecksum's last result (written, never read)
};

extern EEPhysics* gPhysics;
extern UString gPhysicsThreadName;          // 0x52a270 (RTSPhysics's thread name)
// port, TEST ONLY: the unit EEPhysics::UpdateUnits is stepping (NULL outside the loop); EE-SIM's --rng-trace names it
extern EEComplexUnit* gPhysicsSteppingUnit;
// port, TEST ONLY: called by the headless simulation's loop (RTSPhysics::Main) after every physics tick, under the
// world's write lock (NULL in the game); EE-SIM's --dump-tick
extern void (*gPhysicsAfterTickHook)(void);

#endif
