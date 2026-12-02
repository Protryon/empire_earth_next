// EEPhysicsModel.h (RECONSTRUCTION; file name inferred). A unit class's physics model (RTTI EEPhysicsModel, vtable
// 0x442848; the twelve EEPM* classes derived from it, empty singletons: gPhysicsModels[] (0x531d58..0x531d84) held one
// `new` of each, EEUnitClass +0x110 points at one). The code was Physics Thread/EEPhysicsModel.cpp and EEPM*.cpp,
// range 0x5543b7..0x56066d.
//
// New (the physics models' lane, round 1): the models are whole in Rust (ee_units pm.rs, pm_ground.rs, pm_air.rs:
// every body and each kind's virtual dispatch, as the vtables chose them). The singletons stayed: one EEPhysicsModel
// per kind, its index (ee_units EE_UNITS_PM_*: 0 land .. 11 spaceship) the only member. Game core round 27: the
// singletons are Rust's (ee_units_pm_model), the step is ee_units_pm_step(mKind, unit) and the models' host is Rust
// (ee_sim units pm_host.rs, ee_game gamecpp pm_host.rs).
#ifndef EE_EEPHYSICSMODEL_H
#define EE_EEPHYSICSMODEL_H

#include "rust/sim/records.h"
class EEComplexUnit;
class GE3DPoint;

class EEPhysicsModel {
public:
    EEPhysicsModel() = delete;   // the twelve are Rust's (ee_units_pm_model)

    // +0x60 of the airplane models: the displayed bank for the turn rate (the airplane classes' death roll)
    // an EEPMAirplane (the airplane or the air animal model: the classes' dynamic_casts)
    bool IsAirplane() const { return this->mKind == 1 || this->mKind == 10; }

    long mKind;                             // the gPhysicsModels[] index
};

// 0x4de374 (cdecl; the crashing airplane's class +0xcc effect at inLocation) (provisional name; argument types
// inferred)
void EEPlaceImpactDecal(EEComplexUnit* inUnit, GE3DPoint& inLocation);

#endif
