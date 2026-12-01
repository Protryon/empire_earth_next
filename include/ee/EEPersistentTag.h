// ee/EEPersistentTag.h (RECONSTRUCTION). Named integer constants; each comment gives the evidence for its name;
// (provisional name) marks an inferred one.
#ifndef EE_EEPERSISTENTTAG_H
#define EE_EEPERSISTENTTAG_H

// The saved-game chunks' tags (EEPersistentTag): Rust's enums (ee_sim game_ids.rs), emitted back as plain C++ enums with their evidence comments.
#include "rust/sim/game_ids.h"

// A saved-game persistent's head (player/tech round 9): the helpers (ee/EEPChecksum.h, EEPPlayerHelper.h,
// EEPWorldHelper.h, EEPMultiplayerHelper.h, EEPCalamityHelper.h, EEPersistentTemplates.h) have no vtable and no longer
// derive from FSPersistent: each starts with this head, and its tag (the chunk's) is its kind. Rust (ee_game
// gamecpp persistent.rs) matches on it for FSChunk's and FSPersistentList's calls (kFSCppCalls, lle/FSMemoryFile.h).
struct EEPersistent {
    explicit EEPersistent(long inTagID) : mTagID(inTagID) {}
    long GetTagID() const { return this->mTagID; }

    long mTagID;                            // the chunk tag (kPersistentChecksum .. kPersistentEnvironment)
};

#endif // EE_EEPERSISTENTTAG_H
