// EEPersistentTemplates.h (RECONSTRUCTION; header and template names from RTTI, the rest inferred). The saved-game
// persistents Empire Earth.cpp registers with FSPersistentList (0x13fa74: tags 2, 4, 3, 6, 0xa, ...): a plain value
// (EEPTGeneric<unsigned long>, vtable 0x442158), a value with its own Load/Save
// (EEPTRestorable<GE3DPoint>, 0x442194) and an owned pointer to a restorable game object (EEPTPRestorable<EEMap>,
// <EEScenarioManager>, <EEEffectManager>, <EEEnvironmentManager>; 0x442138 / 0x442118 / 0x4420f8 / 0x4420d8). Every
// member is inline: the bodies are Empire Earth.cpp's deferred COMDATs (0x144aa0..), compiled without /Og there.
// Player/tech round 9: no vtable (each an EEPersistent); round 10: their Load and Save are Rust's (gamecpp
// persistent.rs matches on the tag: the value as 4 bytes, the point's and the objects' own Rust bodies).
#ifndef EE_EEPERSISTENTTEMPLATES_H
#define EE_EEPERSISTENTTEMPLATES_H

#include <stdint.h>
#include "ee/EEPersistentTag.h"

// Player/tech round 11: EEPTGeneric<unsigned long> and EEPTRestorable<GE3DPoint> are Rust's (persistent.rs SeedChunk,
// CameraChunk: Rust allocates them).

template <class T> class EEPTPRestorable : public EEPersistent {
public:
    EEPTPRestorable(long inTagID) : EEPersistent(inTagID)
    {
        this->mObject = NULL;
        this->mOwned = true;
    }
    EEPTPRestorable(T* inObject, long inTagID) : EEPersistent(inTagID)
    {
        this->mObject = inObject;
        this->mOwned = true;
    }
    ~EEPTPRestorable()
    {
        if (this->mOwned) {
            delete this->mObject;
            this->mObject = NULL;
        }
    }

    T* mObject;                             // +0x08
    bool mOwned;                            // +0x0c
};

// (EELoadPersistent 0x14a61f: gamecpp persist_save.rs's ee_gamecpp_ps_load_persistent)

#endif
