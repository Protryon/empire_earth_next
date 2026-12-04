#ifndef EE_EEUIMINIMAP_H
#define EE_EEUIMINIMAP_H
#include "rust/game/screens.h"
class EEMiniMap;
struct EEUIMiniMap { static void Update(EEMiniMap* inMiniMap) { ee_screens_mm_update((uintptr_t)inMiniMap); } };
#endif
