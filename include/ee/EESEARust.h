// EESEARust.h
#ifndef EE_EESEARUST_H
#define EE_EESEARUST_H
#include <stdint.h>
#include "ee/EEARust.h"
#include "lle/UIEvent.h"
inline UIEvent* EESEENew(EeScreensSeeEvent* inEvent) { return new UIEvent(EeUiEventKind::ScenarioEditor, (uintptr_t)inEvent); }
#endif
