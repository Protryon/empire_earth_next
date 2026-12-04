// EECivilization.h
#ifndef EE_EECIVILIZATION_H
#define EE_EECIVILIZATION_H
#include "ee/EECivUpgrade.h"
#include "rust/sim/records.h"
#include "rust/game/civilization.h"
#include "rust/sim/units.h"

class EECivilization : public EeGameCivFields {
public:
    EECivilization() : EeGameCivFields{} { ee_gamecpp_civ_init(this); }
    ~EECivilization() { ee_civ_free(this); }
    EECivilization(const EECivilization&) = delete;
    EECivilization& operator=(const EECivilization&) = delete;
};
#endif
