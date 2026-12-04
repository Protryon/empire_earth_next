// EEPhysics.h: gPhysics view (Rust-owned in ee_game::physics).
#ifndef EE_EEPHYSICS_H
#define EE_EEPHYSICS_H

#include <stddef.h>
#include "rust/game/records.h"
#include "rust/sim/records.h"
#include "rust/game/rts.h"
#include "rust/game/physics.h"

class EEPhysics : public EeRtsPhysicsFields, public EeUnitsPhysicsSaved, public EePhysicsMembers {
public:
    EEPhysics() = delete;
    URandom mRandom;
};
static_assert(sizeof(EEPhysics) == sizeof(EePhysicsObject) && offsetof(EEPhysics, mRandom) == offsetof(EePhysicsObject, random),
              "EEPhysics is a view of ee_game physics.rs EePhysicsObject");

extern EEPhysics* gPhysics;
extern void (*gPhysicsAfterTickHook)(void);

#endif
