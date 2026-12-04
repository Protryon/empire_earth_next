#ifndef EE_EEGRAPHICEFFECT_H
#define EE_EEGRAPHICEFFECT_H
#include "rust/data/records.h"
#include "rust/render/gfx.h"
#include "rust/sim/game_ids.h"
#include "ee/EEMedia.h"
class EEGraphicObject;
class EEGraphicEffect : public UReferenceCounter, public EEMedia, public EeDataGraphicEffectFields {
public:
    static EEGraphicEffect* Get(unsigned long i) { return static_cast<EEGraphicEffect*>(ee_gfx_geffect_get(i)); }
    static unsigned long GetCount() { return ee_gfx_geffect_count(); }
    EEGraphicEffect(const EeDataGraphicEffectFields& f, EEGraphicObject* g) : UReferenceCounter(URefKind<EEGraphicEffect>(EeRefKind::GraphicEffect)), EEMedia(EE_MEDIA_KIND_EFFECT), EeDataGraphicEffectFields(f), mGraphicObject(g) {}
    EEGraphicObject* mGraphicObject;
    EEGraphicEffect *mLinkedEffect1 = NULL, *mLinkedEffect2 = NULL, *mLinkedEffect3 = NULL;
    long mNumLoads = 0;
};
#endif
