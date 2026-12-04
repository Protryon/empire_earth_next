#ifndef EE_EEGHOSTUNIT_H
#define EE_EEGHOSTUNIT_H
#include "rust/sim/records.h"
#include "rust/sim/units.h"
class EEPlayer;
class EEGhostUnit : public EeUnitsGhostFields {
public:
    EEGhostUnit(long inUnitClass, EEPlayer* inPlayer, bool inNoMedia) { ee_units_ghost_more(EE_UNITS_GHOST_M_DO_CONSTRUCT, this, inPlayer, inUnitClass, inNoMedia); }
    ~EEGhostUnit() { ee_units_ghost_more(EE_UNITS_GHOST_M_DO_DESTROY, this, NULL, 0, 0); }
    GETransformation mTransformation;
};
extern bool gGhostUnitsChanged;
#endif
