// C:\EEX\Empire Earth\Persistent\EEPCalamityHelper.h (RECONSTRUCTION; minimal; provisional names). The
// saved calamity state (RTTI EEPCalamityHelper > FSPersistent, vtable 0x44220c, tag 0xb, sizeof 0x10, ctor 0x1497f4;
// EEPCalamityHelper.cpp 0x1497f4..0x149c3c, __FILE__ 0x149b30). Player/tech round 9: no vtable (an EEPersistent:
// its Load, RepairPointers and Save are ee_game gamecpp persist_parts.rs, matched on its tag by gamecpp persistent.rs).
// Requires <vector>.
#ifndef EE_EEPCALAMITYHELPER_H
#define EE_EEPCALAMITYHELPER_H

#include "rust/game/records.h"
#include "ee/EEPersistentTag.h"
class EECalamity;
class EEContagionManager;

class EEPCalamityHelper : public EEPersistent {
public:
    // 0x1497f4 (+0x08 = 0, +0x0c = new EEContagionManager)
    EEPCalamityHelper();
    ~EEPCalamityHelper();                   // 0x149826 (the original's ??_G)
    // 0x1498c2 (ret 4, returns this; the original's vtable slot +0x20)
    EEPCalamityHelper& operator=(const EEPCalamityHelper& inOther);
    void ClearCalamities();                 // 0x149860 (deletes mL08; provisional name)
    void ClearContagionManager();           // 0x149880 (deletes mContagionManager; provisional name)

    std::vector<EECalamity*>* mCalamities = nullptr;   // +0x08 (EEWorld::StartGame passes *mL08 to EECalamityManager::Restore when non-zero)
    EEContagionManager* mContagionManager;  // +0x0c (provisional name)
};

#endif
