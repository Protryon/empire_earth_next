// EEDoppelgangerManager.h
#ifndef EE_EEDOPPELGANGERMANAGER_H
#define EE_EEDOPPELGANGERMANAGER_H
#include "lle/UList.h"
#include "ee/EEComplexDoppelganger.h"

class EEComplexDoppelganger;
class EEDoppelganger;

class EEDoppelgangerManager {
public:
    UMemoryPool<EEDoppelganger> mPool;
    UMemoryPool<EEComplexDoppelganger> mComplexPool;
};

extern EEDoppelgangerManager gDoppelgangerManager;
#endif
