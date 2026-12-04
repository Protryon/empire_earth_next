// EEDataPreLoading.h
#ifndef EE_EEDATAPRELOADING_H
#define EE_EEDATAPRELOADING_H
#include "rust/game/preload.h"
class UIForm;

class EEDataPreLoading : public EePreloadFields {
public:
    EEDataPreLoading(long inThreadPriority) { ee_preload_construct(this, inThreadPriority); }
    ~EEDataPreLoading() { ee_preload_destruct(this); }

    static void LoadGameErrorDone(UIForm* inForm);          // 0xd4613 (LoadGame's error box callback)
    void PostUnloadUnitClass(long inPlayer, long inUnitClass) { this->mThread->Post(0x409, reinterpret_cast<void*>(inPlayer), reinterpret_cast<void*>(inUnitClass), true); }
};

extern EEDataPreLoading* gDataPreLoading;   // 0x531900 (EEMLoadUnitData posts through it; provisional name)
#endif
