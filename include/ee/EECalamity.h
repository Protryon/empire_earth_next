// C:\EEX\Empire Earth\Calamities\EECalamity.h (RECONSTRUCTION; file name inferred). One active calamity (a cast or
// triggered event: plague, fire, mind control, ...): where it is, who cast it, its clock, and the effect and sound
// handles of its class's presentation. EECalamity.cpp is 0xacb75..0xadcd9 (its 21 save keys' init chains first;
// vtable 0x43c698, bases FSRestorable).
// Field names follow EECalamity's out-of-synch dump (0xad377, "Calamity Target Location X: %6.6f", ...) and its save
// keys ("TargetUnitStringID", "TimeAliveStringID", "EffectHandleStringID", ...); offsets proven by the ctor, Reset,
// Load and Save. Requires lle/LowLevelEngine.h, lle/FSRestorable.h, lle/GE3DPoint.h, <stdio.h> (FILE),
// ee/EEEffectManager.h (EEEffectHandle).
#ifndef EE_EECALAMITY_H
#define EE_EECALAMITY_H

#include "rust/sim/records.h"
#include "rust/game/records.h"
class FSFile;
class EECalamityClass;
class EEUnit;
class SESMInstanceNode;

// New (port): the plain members are the Rust record EeCalamityFields (ee_tech calamity_record.rs: Reset's numbers,
// the checksum, Load and Save); the members below stay C++
// The pointer members and the effect handle are the Rust record EeCalamityLinks (ee_sim calamity_record.rs).
// Units round 19 (class families): no vtable. Nothing overrode its slots and nothing reached it as an FSRestorable
// (the helper saves and loads each calamity directly), so the base went; the slot offsets below are the original's.
// Game core round 25: the effect generations and the tile are the record EeCalamityTail, and the Rust makes and
// deletes the whole object (gamecpp calamity_objects.rs calamity_new, calamity_delete: the constructors' and the
// destructor's bodies); C++ never news or deletes one.
class EECalamity : public EeCalamityFields, public EeCalamityLinks, public EeCalamityTail {
public:
    // (+0x04 Load 0xad618, +0x0c Save 0xad85e, +0x14 DumpOutOfSynch 0xad377, +0x1c GetOutOfSynchChecksum 0xad50f, +0x20
    // PlaySound 0xadaa3, Reset 0xad267: gamecpp ee_gamecpp_calamity_io, _dump, _checksum, _play_sound, _reset)
    // 0xad5fc: mTargetUnit (0 and false if none)
    bool GetTargetUnit(EEUnit*& outUnit) { return (outUnit = this->mTargetUnit) != NULL; }
    // out of line in another unit (0xdfd80; EECalamity.cpp calls it): stops mSecondarySound (provisional name)
    float GetTimeAlive() const { return this->mTimeAlive; }  // inline (compared as an FP value, not a memory operand)
    // +0x04 mRectangle, +0x14 mTargetLocation, +0x20 mShakeLocation: the record's (EeCalamityLinks); +0x2c
    // mEffectGeneration (key "EffectGenerationStringID"), +0x3c mTilePlaceHolder1: the record's (EeCalamityTail)
};

#endif
