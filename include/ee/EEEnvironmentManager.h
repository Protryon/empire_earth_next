// C:\EEX\Empire Earth\Empire Earth\EEEnvironmentManager.h (RECONSTRUCTION; file name inferred; provisional member
// names). The weather / day-night state of a game (RTTI EEEnvironmentManager > FSPersistent > FSRestorable, vtable
// 0x441f70, sizeof 0x5c, ctor 0x12ed4e; EEEnvironmentManager.cpp 0x12ed4e..0x12f4b2). Layout from the ctor
// (member ctors, then the body's stores); unnamed members by offset. Requires lle/FSPersistent.h, lle/GEColor.h,
// <vector>.
#ifndef EE_EEENVIRONMENTMANAGER_H
#define EE_EEENVIRONMENTMANAGER_H

#include "rust/game/records.h"
#include "rust/sim/records.h"
#include "lle/LLEForward.h"
#include "lle/GEColor.h"
class EEEMStorm;
template <class T> class U2DPoint;

// The numbers (mState .. mIsEnabled) are the Rust record EeEnvironmentFields (ee_sim records.rs), the second base.
// No vtable since game core round 24 (FSPersistent's base went: EEPTPRestorable<EEEnvironmentManager> calls Load and Save
// by type, gamecpp state.rs RepairPointers' body), so the record is at offset 0.
class EEEnvironmentManager : public EeEnvironmentFields {
public:
    EEEnvironmentManager();                 // 0x12ed4e (tag 0xc)
    // (ICF-folded into 0xe123d: an empty body)
    void FnE123D() {  }
    // Reads the storms, state, wind and timing from a saved game; returns the first read error
    // +0x04 0x12ef75
    long Load(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& inFile);
    // (+0x08 0x12f083 RepairPointers: ee_gamecpp_env_repair, gamecpp state.rs' repair)
    // Writes the storms, state, wind and timing to a saved game; returns the first write error
    // +0x0c 0x12f0ff
    long Save(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& outFile);
    // Destroys the weather manager, releasing and deleting every storm
    // +0x10 (??_G 0x12ede0)
    ~EEEnvironmentManager();
    // (+0x14 0x12ef03 CreateDefault: EEPTPRestorable's own makes the manager)

    std::vector<EEEMStorm*> mStorms;        // +0x08 (Load news EEEMStorm(0, this) per element)
    // +0x18 mC18, +0x24 mC24 (the storm colours): the record's (EeEnvironmentFields)
    // (DeleteStorms, UpdateStorms, UpdateWind: ee_game gamecpp weather.rs)
    // (Tick, the inline COMDAT 0x15439f its one user UpdateWeather calls: Rust's, ee_game physics.rs)
};

#endif
