// C:\EEX\RTS Engine\Units\RTSUnit.h (RECONSTRUCTION; file name inferred). The engine-side unit (vtable 0x449b10;
// RTSUnit.cpp 0x23d7c0..0x23dd54, its asserts name mIsValid): folded into EEUnit in units round 19 (ee/EEUnit.h); this
// header keeps the RTS layer's name for it, its tile-chain link and its reference count.
// Requires lle/LowLevelEngine.h (UReferenceCounter, UString, UWideString).
#ifndef EE_RTSUNIT_H
#define EE_RTSUNIT_H

#include "ee/EEUnitStore.h"   // the members the unit store mirrors (EEUnitStoreField)
#include "rust/sim/records.h"

class EEPlayer;
class EEMap;
class FSFile;
class RTSTile;
// The engine-side unit, folded into EEUnit (units round 19: RTSUnit had no other subclass; its members and record are
// EEUnit's, ee/EEUnit.h). The RTS layer keeps the name.
class EEUnit;
typedef EEUnit RTSUnit;
// a unit's Load (inLoad) or Save over its parts' records (inDepth 0: RTSUnit's, 1: with EEUnit's, 2: with
// EEComplexUnit's): Rust (ee_units unit_file.rs; declared here, not in a function header)
extern "C" long ee_units_unit_file(bool inLoad, void* inUnit, int inDepth, unsigned long inMajorVersion, unsigned long inMinorVersion, void* ioFile);

// What RTSUnit+0x08 points to: the unit's links in a second list whose head can be an RTSDummyUnit
// (0x23dae5/0x23dbda dynamic_cast the previous element to it). new'd by 0x23da54 (8 bytes, both zeroed inline).
// Name is provisional.
struct RTSUnitLink {
    RTSUnitLink() : mNext(NULL), mPrev(NULL) {}
    RTSUnit* mNext;                         // +0x00
    RTSUnit* mPrev;                         // +0x04 (an RTSUnit, or the list's RTSDummyUnit head)
};

// The unit's reference count (was UReferenceCounter's: units round 19 took the units' vtable away). The first base of
// EEUnit, so it is at offset 0 of every unit (world heads.rs UnitHead).
struct RTSUnitReferenceCount {
    RTSUnitReferenceCount() : mReferenceCount(1) {}
    unsigned long mReferenceCount;
};


#endif
