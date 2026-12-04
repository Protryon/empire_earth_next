#ifndef EE_EESCREENEVENT_H
#define EE_EESCREENEVENT_H
#include "rust/game/screens.h"
#include "lle/UIEvent.h"
inline UIEvent* EECreateScreenEvent(unsigned long inEvent) { return inEvent == 0 ? NULL : new UIEvent(EeUiEventKind::Screen, inEvent); }
#endif
