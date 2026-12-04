// EEGhostUnit.h
#ifndef EE_EEGHOSTUNIT_H
#define EE_EEGHOSTUNIT_H
#include "rust/sim/records.h"
#include "rust/sim/units.h"             // the inline bodies' Rust calls

class EEGraphicObject;
typedef EEGraphicObject EEModel;   // ee/EEGraphicObject.h (as ee/EEUnit.h)
class EEPlayer;
class FSFile;
class GE2DPoint;

class EEGhostUnit : public EeUnitsGhostFields {
public:
    EEGhostUnit(long inUnitClass, EEPlayer* inPlayer, bool inNoMedia) { ee_units_ghost_more(EE_UNITS_GHOST_M_DO_CONSTRUCT, this, inPlayer, inUnitClass, inNoMedia); }
    static void Create(const GE2DPoint& inLocation, long inUnitType, EEPlayer* inPlayer, float inRotation,
                         bool inIsMove) { ee_units_ghost_create(inUnitType, inPlayer, inRotation, inIsMove); }
    ~EEGhostUnit() { ee_units_ghost_more(EE_UNITS_GHOST_M_DO_DESTROY, this, NULL, 0, 0); }                 // +0x00 0x2036a7 (??_G 0x20368b): unloads the class's media
    long Load(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& inFile) { return (long)ee_units_ghost_more(EE_UNITS_GHOST_M_DO_LOAD, this, &inFile, 0, 0); }
    long Save(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& outFile) { return (long)ee_units_ghost_more(EE_UNITS_GHOST_M_DO_SAVE, this, &outFile, 0, 0); }
    EEModel* GetModel();

    GETransformation mTransformation;       // +0x004 in the original (Reset zeroes its translation)
};

extern bool gGhostUnitsChanged;   // (its storage: ee_game gamecpp globals.rs)
#endif
