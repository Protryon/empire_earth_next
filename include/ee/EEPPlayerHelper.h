// C:\EEX\Empire Earth\Persistent\EEPPlayerHelper.h (RECONSTRUCTION; layout proven: EEPPlayerHelper sizeof 0x24 = its
// new-site size, ctor 0x14b339 exact in EEPPlayerHelper.cpp; member names are provisional). The saved players
// (RTTI EEPPlayerHelper > FSPersistent; vtable 0x442288, tag 5). EEPPlayerHelper.cpp is 0x14b22d..0x14b7a5
// (__FILE__ 0x4c17c0). sizeof 0x24 (CreateDefault's `new`). Names are provisional (the checksum key
// names mLocalPlayerIndex). Player/tech round 9: no vtable (an EEPersistent: Load and Save are ee_game gamecpp
// persist_parts.rs, matched on its tag by gamecpp persistent.rs). Requires <vector>.
#ifndef EE_EEPPLAYERHELPER_H
#define EE_EEPPLAYERHELPER_H

#include "rust/game/records.h"
#include "ee/EEPersistentTag.h"
class EEPlayer;
class EEWorld;
class EEGameState;

class EEPPlayerHelper : public EEPersistent {
public:
    EEPPlayerHelper();
    EEPPlayerHelper(EEWorld& inWorld);

    // class static keys (guard byte 0x531b00, bits 1..8)

    std::vector<EEPlayer*> mPlayers;        // +0x08
    unsigned long mLocalPlayerIndex;        // +0x18 (EEWorld +0xb84 mCurrentPlayer; Read/Write(unsigned long&))
    unsigned long mMaxPlayers;              // +0x1c (3; EEWorld +0xb8c; Read/Write(unsigned long&))
    bool mIsForLoading;                     // +0x20 (true; false for the world ctor: Load only reads when set)
    bool mLoaded;                           // +0x21 (Load sets it per player read)
};

#endif
