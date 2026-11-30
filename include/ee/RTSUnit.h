// C:\EEX\RTS Engine\Units\RTSUnit.h (RECONSTRUCTION; file name inferred). The engine-side unit (vtable 0x449b10;
// RTSUnit.cpp 0x23d7c0..0x23dd54, its asserts name mIsValid). Slot signatures from RTSUnit.cpp's bodies
// (names provisional unless stated).
// Moved out of ee/EEUnit.h (R5a.6): the RTS layer's unit without the game's unit header (EEUnit.h includes it).
// Requires lle/LowLevelEngine.h (UReferenceCounter, UString, UWideString).
#ifndef EE_RTSUNIT_H
#define EE_RTSUNIT_H

#include "ee/EEUnitStore.h"   // the members the unit store mirrors (EEUnitStoreField)
#include "rust/sim/records.h"

class EEPlayer;
class EEMap;
class FSFile;
class RTSTile;
class RTSUnit;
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

// New (R5b.4, round 26): the plain members (mTileX, mTileY, mUnitID, mIsQueuedForDelete, mIsEditorSelected,
// mIsNodeFreed, mIsValid: their names, types and order) are the Rust record EeUnitsRtsUnitFields (ee_units
// unit_fields.rs), the second base; since units round 15 with the members before them (+0x08 mTileNode, +0x0c mNext,
// +0x10 mPrevious, +0x14 mTile, +0x18 mPlayer: the owner's list, the tile chain's link, the tile and the owner) and
// the port's mObjectKind (RTSUnit 0, EEUnit 1, EEComplexUnit 2: EEUnitCast<T>; the C++ RTSUnitObjectKind is the
// record's EeUnitsObjectKind) and mInUnitStore (its record is in the unit store, ee/EEUnitStore.h). The unit store
// reads the record directly.
// Units round 19 (class families): the RTSUnit chain has no vtable. The original's UReferenceCounter base is its count
// (RTSUnitReferenceCount, the first base: offset 0 of every unit, world heads.rs RtsUnitHead), and every virtual is a
// plain member calling Rust's ee_units_unit_call (ee_sim units unit_calls.rs), which matches mObjectKind and runs the
// class's body as the vtable chose it; the destructors are not virtual (a unit is deleted as its own class: EEUnit's
// LastDereference, the complex units' pool).
struct RTSUnitReferenceCount {
    RTSUnitReferenceCount() : mReferenceCount(1) {}
    unsigned long mReferenceCount;
};

class RTSUnit : public RTSUnitReferenceCount, public EeUnitsRtsUnitFields {
public:
    void Reference() { this->mReferenceCount++; }
    unsigned long GetReferenceCount() const { return this->mReferenceCount; }
    // inline (COMDAT 0x1db4 in EEACalamity.cpp's range, after its first user: count above 1 -> the count down, else
    // the class's LastDereference); every caller still calls it out of line
    void Dereference() { if (this->mReferenceCount > 1) this->mReferenceCount--; else this->LastDereference(); }

    ~RTSUnit();                             // (dtor 0x23d909: asserts !mIsValid)
    // the slots (+0x04.. of the original's vtable 0x449b10; the bodies by kind: ee_sim units unit_calls.rs)
    void Invalidate();                      // +0x04 (RTSUnit's 0x23d93f: asserts mIsValid; unlinks; mIsValid = false)
    void CopyFrom(RTSUnit* inUnit);         // +0x08 (EEUnit::CopyFrom 0x228ef5 calls RTSUnit's empty one last)
    void SightOnHere();                     // +0x0c
    void Describe(UWideString& ioString);   // +0x10 (RTSUnit's 0x23d9a8: "uid %d, at %d,%d:")
    void DescribeLong(UWideString& ioString);  // +0x14 (RTSUnit's 0x23d9f6: "UnitID:%d\nTile:(%d,%d)\n")
    long Load(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& inFile) { return ee_units_unit_file(true, this, (int)this->mObjectKind.mValue, inMajorVersion, inMinorVersion, &inFile); }  // +0x1c (0x23db4f, the kind its depth)
    void Clear();                           // +0x20 (RTSUnit's 0x23dd46: Reset, mIsValid = false)
    void SightOffHere();                    // +0x24
    long RepairPointers(unsigned long inMajorVersion, unsigned long inMinorVersion);  // +0x28
    long Save(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& outFile) { return ee_units_unit_file(false, this, (int)this->mObjectKind.mValue, inMajorVersion, inMinorVersion, &outFile); }  // +0x2c 0x23dc3a
    void FreeNode();                        // +0x30 (RTSUnit's 0x23d977: asserts !mIsValid; deletes the link)
    void LastDereference();                 // +0x34 (RTSUnit::Dereference calls it at the last reference)

    // 0x23d8cc (out of line): the count = 1, the vptr, Reset(), then +0x2b = 0, +0x2a = 1
    RTSUnit();
    // 0x23da54: Reset, mIsValid, a new RTSUnitLink unless inLinked == 0
    void Initialize(long inLinked);
    // 0x23da8e: +0x24 = -1, +0x1c/+0x20 = -10000, the rest 0 (provisional name)
    void Reset();
    unsigned long GetUnitID() const { return this->mUnitID; }  // (EEWUnitsOffMapInfo::Save 0x161d22 reads an RTSUnit's id through it)

};


#endif
