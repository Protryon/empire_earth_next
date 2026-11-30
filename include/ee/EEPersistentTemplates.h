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

template <class T> class EEPTGeneric : public EEPersistent {
public:
    EEPTGeneric(long inTagID) : EEPersistent(inTagID) { this->mValue = 0; }
    // with a value (EESaveLoad 0x14c81d)
    EEPTGeneric(const T& inValue, long inTagID) : EEPersistent(inTagID) { this->mValue = inValue; }

    T mValue;                               // +0x08
};

template <class T> class EEPTRestorable : public EEPersistent {
public:
    EEPTRestorable(const T& inValue, long inTagID) : EEPersistent(inTagID) { this->mValue = inValue; }

    T mValue;                               // +0x08
};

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

// 0x14a61f (cdecl; a Persistent unit, 0x14a009..0x14ac35): reads the saved game or scenario inFile and returns its
// persistent of tag inTagID (EECampaign::ListEffectSounds 0x28d219 passes 6, the scenario manager); keseOK when
// found. Name is provisional.
long EELoadPersistent(const UString& inFile, long inTagID, EEPersistent*& outPersistent);

#endif
