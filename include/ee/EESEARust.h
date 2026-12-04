// EESEARust.h
#ifndef EE_EESEARUST_H
#define EE_EESEARUST_H
#include <stdint.h>

#include "ee/EEARust.h"
#include "lle/UIEvent.h"

class UIForm;

inline void*& EESEOutSlot(void* const* p) { return *static_cast<void**>(p[0]); }
inline UIForm* EESEForm(void* const* p) { return static_cast<UIForm*>(p[1]); }
inline GERectangle EESERect(const float* f) { return GERectangle(f[0], f[1], f[2], f[3]); }

inline UIEvent* EESEENew(EeScreensSeeEvent* inEvent) { return new UIEvent(EeUiEventKind::ScenarioEditor, (uintptr_t)inEvent); }
#endif
