// EEPhysics.h: gPhysics view (Rust-owned in ee_game::physics).
#ifndef EE_EEPHYSICS_H
#define EE_EEPHYSICS_H

#include <stddef.h>
#include "rust/game/records.h"
#include "rust/sim/records.h"
#include "rust/game/rts.h"
#include "rust/game/physics.h"

class FSFile;
template <class T> class U2DPoint; typedef U2DPoint<long> EETileCoordinate;

class EEPhysics : public EeRtsPhysicsFields, public EeUnitsPhysicsSaved, public EePhysicsMembers {
public:
    EEPhysics() = delete;
    long Load(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& inFile) { return ee_physics_load(this, &inFile, (uint32_t)inMajorVersion, (uint32_t)inMinorVersion); }
    long Save(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& outFile) { return ee_physics_save(this, &outFile, (uint32_t)inMajorVersion, (uint32_t)inMinorVersion); }
    void UpdateTiming() { ee_physics_update_timing(this); }
    float GetRandom() { return this->mRandom.Generate(); }
    float GetRandom(float inMinimum, float inMaximum) { return this->mRandom.Generate() * (inMaximum - inMinimum) + inMinimum; }
    long GetRandom(long inMinimum, long inMaximum) { return ee_rts_physics_random_range(this, inMinimum, inMaximum); }
    float GetTickSeconds() const { return this->mTickSeconds; }

    URandom mRandom;
};
static_assert(sizeof(EEPhysics) == sizeof(EePhysicsObject) && offsetof(EEPhysics, mRandom) == offsetof(EePhysicsObject, random),
              "EEPhysics is a view of ee_game physics.rs EePhysicsObject");

extern EEPhysics* gPhysics;
extern void (*gPhysicsAfterTickHook)(void);

#endif
