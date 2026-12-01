// C:\EEX\Empire Earth\Persistent\EEPChecksum.h (RECONSTRUCTION; layout proven: EEPChecksum sizeof 0x20 = its new-site
// size, ctor 0x149d05 exact in EEPChecksum.cpp; member names are provisional). A saved checksum table
// (RTTI EEPChecksum > ESChecksum, FSPersistent@0x18; vtables 0x442254 (ESChecksum: the dtor) and 0x442234
// (FSPersistent, tag 1)). EEPChecksum.cpp starts at 0x149c3c (three class static keys, guard byte 0x531a28).
// Player/tech round 9: no vtable (an EEPersistent, then the checksum set; Load and Save are ee_game gamecpp
// persist_parts.rs, matched on its tag by gamecpp persistent.rs). Requires lle/LowLevelEngine.h (ESChecksum).
#ifndef EE_EEPCHECKSUM_H
#define EE_EEPCHECKSUM_H
#include "rust/game/records.h"
#include "ee/EEPersistentTag.h"

class EEPChecksum : public EEPersistent, public ESChecksum {
public:
    // Creates an empty saved checksum chunk, verbose or not
    EEPChecksum(bool inVerbose) : EEPersistent(kPersistentChecksum), ESChecksum(inVerbose) {  }
};

#endif
