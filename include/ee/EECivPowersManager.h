// EECivPowersManager.h
#ifndef EE_EECIVPOWERSMANAGER_H
#define EE_EECIVPOWERSMANAGER_H
#include "rust/game/screens.h"
class FSFile;

class EECivPowersManager {
public:
    long Load(FSFile* inFile) { return ee_screens_civm_load((uintptr_t)inFile, 2); } // original-backed 0x283124; caller1414a3, FSFile IO proof
    EECivPowersManager() {}   // (port: no vtable; the original's one slot was the deleting dtor)
};

extern EECivPowersManager gCivPowersManager;
#endif
