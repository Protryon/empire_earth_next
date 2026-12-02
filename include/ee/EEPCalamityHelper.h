// C:\EEX\Empire Earth\Persistent\EEPCalamityHelper.h (RECONSTRUCTION; minimal; provisional names). The
// saved calamity state (RTTI EEPCalamityHelper > FSPersistent, vtable 0x44220c, tag 0xb, sizeof 0x10, ctor 0x1497f4;
// EEPCalamityHelper.cpp 0x1497f4..0x149c3c, __FILE__ 0x149b30). Player/tech round 12: a Rust allocation (ee_game
// gamecpp persist_parts.rs PchRecord: made, reset, loaded, saved and freed there); the C++ reads only the world's
// contagion manager through it (EEWorld::GetContagionManager).
#ifndef EE_EEPCALAMITYHELPER_H
#define EE_EEPCALAMITYHELPER_H

#include "rust/game/records.h"
#include "ee/EEPersistentTag.h"
class EEContagionManager;

class EEPCalamityHelper : public EEPersistent {
public:
    EEPCalamityHelper() = delete;
    void* mCalamities;                      // +0x08 (a Rust Vec of the loaded calamities, or null)
    EEContagionManager* mContagionManager;  // +0x0c (provisional name)
};

#endif
