// EEPersistentTag.h
#ifndef EE_EEPERSISTENTTAG_H
#define EE_EEPERSISTENTTAG_H
#include "rust/sim/game_ids.h"

struct EEPersistent {
    explicit EEPersistent(long inTagID) : mTagID(inTagID) {}

    long mTagID;                            // the chunk tag (kPersistentChecksum .. kPersistentEnvironment)
};

#endif // EE_EEPERSISTENTTAG_H
