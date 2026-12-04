// EEDoppelgangerManager.h
#ifndef EE_EEDOPPELGANGERMANAGER_H
#define EE_EEDOPPELGANGERMANAGER_H
#include "lle/UList.h"   // UMemoryPool
#include "rust/sim/units.h"             // the inline bodies' Rust calls (dm_body.rs, dm_dop.rs)
#include "ee/EEComplexDoppelganger.h"   // the pools' element types (the implicit destructor frees them)

class EEComplexDoppelganger;
class EEDoppelganger;
class FSFile;

class EEDoppelgangerManager {
public:
    void Release() { ee_units_dm_dop(EE_UNITS_DM_DG_DO_MANAGER_RELEASE, NULL, NULL, NULL, NULL); }   // 0x202039: each pool's DumpStats(false), then its Release (dm_dop.rs)
    EEDoppelganger* Load(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& inFile) { return reinterpret_cast<EEDoppelganger*>(static_cast<uintptr_t>(ee_units_dm_body(EE_UNITS_DM_DO_LOAD, &inFile, inMajorVersion, inMinorVersion, 0))); }

    UMemoryPool<EEDoppelganger> mPool;              // +0x04 in the original (+0x00 now) (vtable 0x446ee0)
    UMemoryPool<EEComplexDoppelganger> mComplexPool;   // +0x3c (vtable 0x446ee8)
};

extern EEDoppelgangerManager gDoppelgangerManager;
#endif
