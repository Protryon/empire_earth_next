// EEGraphicEffect.h
#ifndef EE_EEGRAPHICEFFECT_H
#define EE_EEGRAPHICEFFECT_H
#include "rust/data/records.h"
#include "ee/EEMedia.h"
class EEGraphicObject;

class EEGraphicEffect : public UReferenceCounter, public EEMedia, public EeDataGraphicEffectFields {
public:
    EEGraphicEffect() = delete;
    EEGraphicObject* mGraphicObject;
    EEGraphicEffect* mLinkedEffect1 = NULL;
    EEGraphicEffect* mLinkedEffect2 = NULL;
    EEGraphicEffect* mLinkedEffect3 = NULL;
    long mNumLoads = 0;
};
#include "rust/sim/game_ids.h"
#endif
