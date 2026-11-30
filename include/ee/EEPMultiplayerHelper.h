// C:\EEX\Empire Earth\Persistent\EEPMultiplayerHelper.h (RECONSTRUCTION; layout proven: EEPMultiplayerHelper sizeof 0x8
// = its new-site size, ctor 0x14ae4d exact in EEPMultiplayerHelper.cpp; member names are provisional). The saved
// multiplayer state (RTTI EEPMultiplayerHelper > FSPersistent; vtable 0x44225c, tag 8; no members: sizeof 8).
// EEPMultiplayerHelper.cpp is 0x14ac35..0x14b22d. Load/Save (ee_game gamecpp persist_parts.rs: the physics state and
// the eight network tick counters) are matched on its tag by gamecpp persistent.rs (player/tech round 9: no vtable).
#ifndef EE_EEPMULTIPLAYERHELPER_H
#define EE_EEPMULTIPLAYERHELPER_H

#include "ee/EEPersistentTag.h"
class EEPMultiplayerHelper : public EEPersistent {
public:
    // Creates the saved multiplayer-state chunk
    EEPMultiplayerHelper() : EEPersistent(kPersistentMultiplayer) {  }
};

#endif
