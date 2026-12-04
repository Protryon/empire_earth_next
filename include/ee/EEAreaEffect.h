// EEAreaEffect.h
#ifndef EE_EEAREAEFFECT_H
#define EE_EEAREAEFFECT_H
#include "ee/EEAreaEffectTemplate.h"
#include "rust/sim/records.h"

class EEAreaEffect : public EeAreaEffectCount, public EeAreaEffectFields {
public:
    EEAreaEffect() = delete;
};
#endif
