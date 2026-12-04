// EEAreaEffectTemplate.h
#ifndef EE_EEAREAEFFECTTEMPLATE_H
#define EE_EEAREAEFFECTTEMPLATE_H
#include <stdint.h>   // int32_t/uint32_t: the on-disk fields' fixed widths
#include "rust/sim/records.h"
#include "rust/sim/tech.h"
#include "rust/game/screens.h"

class EEAreaEffectTemplate : public EeAreaEffectCount, public EeAreaEffectTemplateFields, public EeAreaEffectTemplateLinks {
public:
    EEAreaEffectTemplate() = delete;   // made by Rust (EEAEManager::Load)
};
#endif
