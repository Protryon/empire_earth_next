// EECivPowersManager.h (RECONSTRUCTION; file name inferred). RTTI EECivPowersManager (vtable 0x44c004, one slot: the
// deleting dtor); Civilization Builder/EECivPowersManager.cpp. The game's instance is gCivPowersManager (0x52a310;
// Empire Earth.cpp's init chain constructs it; provisional name). Only what the decompiled units use.
#ifndef EE_EECIVPOWERSMANAGER_H
#define EE_EECIVPOWERSMANAGER_H

#include "rust/game/screens.h"
class FSFile;

// Whole in Rust (ee_tech civ.rs; civilization builder lane, round 2): the records (dbcivpowers) and the queries; the
// grant of a power (the original's ApplyPower 0x2832a3) is ee_tech civ_apply.rs'. Forwarders in
// EECivilizationManager.cpp.
class EECivPowersManager {
public:
    // Reads the civilization power records (appended)
    long Load(FSFile* inFile) { return ee_screens_civm_load((uintptr_t)inFile, 2); } // original-backed 0x283124; caller1414a3, FSFile IO proof
    EECivPowersManager() {}   // (port: no vtable; the original's one slot was the deleting dtor)
};

extern EECivPowersManager gCivPowersManager;

#endif
