// EEGraphicEffect.h
#ifndef EE_EEGRAPHICEFFECT_H
#define EE_EEGRAPHICEFFECT_H
#include <vector>

#include "rust/data/records.h"
#include "ee/EEMedia.h"

class EEGraphicObject;
class FSFile;

class EEGraphicEffect : public UReferenceCounter, public EEMedia, public EeDataGraphicEffectFields {
public:
    static EEGraphicEffect* Get(unsigned long inIndex);
    static unsigned long GetCount();
    EEGraphicEffect(const EeDataGraphicEffectFields& inFields, EEGraphicObject* inGraphicObject) : UReferenceCounter(URefKind<EEGraphicEffect>(EeRefKind::GraphicEffect)), EEMedia(EE_MEDIA_KIND_EFFECT), EeDataGraphicEffectFields(inFields), mGraphicObject(inGraphicObject) {  }
    ~EEGraphicEffect() {  }
    long LoadMedia() { this->Load(false); return 0; }   // EEMedia +0x04 0xd72a9 (as preloaded media)
    static long LoadTable(FSFile* inFile);  // 0xd6e9e (db\dbgfxeffects.dat)
    static void SortMediaByKind();
    void Load(bool inIsOnDemand) { ee_preload_effect_load(this, inIsOnDemand); }
    void Unload() { ee_preload_effect_unload(this); }

    EEGraphicObject* mGraphicObject;        // +0x0c
    EEGraphicEffect* mLinkedEffect1 = NULL;       // +0x10 a sub-effect (EEE3DMultiEffect ctors pass it to CreatePlacedEffect)
    EEGraphicEffect* mLinkedEffect2 = NULL;       // +0x14 a sub-effect (EEE3DMultiEffect ctors pass it to CreatePlacedEffect)
    EEGraphicEffect* mLinkedEffect3 = NULL;       // +0x18 a sub-effect (EEE3DMultiEffect ctors pass it to CreatePlacedEffect)
    long mNumLoads = 0;                         // +0x80
};

#include "rust/sim/game_ids.h"
#endif
