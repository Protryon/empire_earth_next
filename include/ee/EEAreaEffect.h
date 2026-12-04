// EEAreaEffect.h
#ifndef EE_EEAREAEFFECT_H
#define EE_EEAREAEFFECT_H
#include "ee/EEAreaEffectTemplate.h"   // mTemplate's members (LoadMedia, UnloadMedia, IsInRange)
#include "rust/sim/records.h"

class EEComplexUnit;

class EEAreaEffect : public EeAreaEffectCount, public EeAreaEffectFields {
public:
    EEAreaEffect() = delete;   // made by Rust (ee_screens_aem_create)
    bool Covers(unsigned long inPlayer, EEComplexUnit* inUnit, const GE2DPoint& inPoint)
    {
        return ee_screens_ae_covers((uintptr_t)this, inPlayer, (uintptr_t)inUnit, inPoint.mX, inPoint.mY);
    }
};
#endif
