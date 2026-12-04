// EEPhysicsModel.h
#ifndef EE_EEPHYSICSMODEL_H
#define EE_EEPHYSICSMODEL_H
#include "rust/sim/records.h"

class EEPhysicsModel {
public:
    EEPhysicsModel() = delete;   // the twelve are Rust's (ee_units_pm_model)

    bool IsAirplane() const { return this->mKind == 1 || this->mKind == 10; }

    long mKind;                             // the gPhysicsModels[] index
};
#endif
