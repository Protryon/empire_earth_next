// EEDoppelganger.h (RECONSTRUCTION; provisional names).
// Layout proven: EEDoppelganger sizeof 0x10 = its new-site size, ctor 0x201d85 exact in EEDoppelganger.cpp. Member
// names are provisional.
// What another player sees of a unit he no longer sees (RTTI EEDoppelganger > FSRestorable; vtable 0x446e7c; sizeof
// 0x10; Units/EEDoppelganger.cpp 0x201d85..0x201fd9). Its unit and player are saved as ids and repaired on load.
// New (units round 11): the bodies are Rust (ee_sim units dm_dop.rs); the four that read the unit, its class or its
// owner are EEComplexUnit.cpp's (EEDoppelganger.cpp is gone).
// Units round 19 (class families): no vtable. The record's mIsComplex is the kind tag (EEComplexDoppelganger's
// constructor sets it); the lifecycle slots call ee_units_dop_call (units dop_calls.rs), which matches it and runs the
// class's Rust body, and the getters test it over the records (inline in ee/EEComplexDoppelganger.h, which this header
// includes at its end). The FSRestorable base went: the game state repairs a loaded doppelganger by that call.
#ifndef EE_EEDOPPELGANGER_H
#define EE_EEDOPPELGANGER_H

#include "rust/sim/units.h"             // the inline bodies' Rust calls

class EEComplexDoppelganger;
class EEGraphicObject;
typedef EEGraphicObject EEModel;   // ee/EEGraphicObject.h (as ee/EEUnit.h)
class EEPlayer;
class EEUnit;
class FSFile;
class RTSTile;
class GETransformation;

class EEDoppelganger : public EeUnitsDopFields {
public:
    EEDoppelganger() { this->mIsComplex = false; ee_units_dm_dop(EE_UNITS_DM_DG_DO_RESET, this, NULL, NULL, NULL); }    // 0x201d85: no unit, viewing player or tile
    ~EEDoppelganger() { this->Clear(); }   // 0x201dce (??_E 0x203433): its unit and model media released
    // the slots (the original's vtables 0x446e7c and 0x446d5c; the bodies by kind: dop_calls.rs)
    // +0x04: the saved unit id and viewing player id (a complex one's 0x1f21a3 with its record); the read's result
    long Load(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& inFile) { return (long)ee_units_dop_call(EE_UNITS_DC_LOAD, this, &inFile, inMajorVersion, inMinorVersion); }
    // +0x08: the loaded ids back into unit and player, a simple one put on its tile; a simple one that lost either is
    // freed (0), a complex one returns 9
    long RepairPointers(unsigned long inFirst, unsigned long inSecond) { return (long)ee_units_dop_call(EE_UNITS_DC_REPAIR_POINTERS, this, NULL, (int64_t)inFirst, (int64_t)inSecond); }
    // +0x0c: the complex flag, unit id and viewing player id if the unit is valid; the first write error
    long Save(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& outFile) { return (long)ee_units_dop_call(EE_UNITS_DC_SAVE, this, &outFile, inMajorVersion, inMinorVersion); }
    // +0x14: another doppelganger's unit and tile for a new viewing player (the tile argument unused)
    void Initialize(EEDoppelganger* inOther, EEPlayer* inPlayer, RTSTile* inTile) { ee_units_dop_call(EE_UNITS_DC_INITIALIZE_COPY, this, inOther, (int64_t)(uintptr_t)inPlayer, (int64_t)(uintptr_t)inTile); }
    // +0x10: a unit on a tile for a viewing player, referenced (a simple one's media loaded)
    void Initialize(EEUnit* inUnit, EEPlayer* inPlayer, RTSTile* inTile) { ee_units_dop_call(EE_UNITS_DC_INITIALIZE, this, inUnit, (int64_t)(uintptr_t)inPlayer, (int64_t)(uintptr_t)inTile); }
    // +0x50: the remembered unit (and a simple doppelganger's model media) released, then reset
    void Clear() { ee_units_dop_call(EE_UNITS_DC_CLEAR, this, NULL, 0, 0); }
    // the getters (a simple doppelganger has no animation, frame or complex part, counts as built, is neither a
    // foundation nor complex, has no transformation, no hit points (-1) and no tile coordinates (-10000))
    long GetAnimation();                    // +0x18
    EEComplexDoppelganger* GetComplexDoppelganger();  // +0x1c
    bool IsBuilt();                         // +0x20
    long GetFrame();                        // +0x24
    EEModel* GetModel();                    // +0x28 (a simple one's 0x201d97: the player's model of the unit's class)
    bool IsFoundation();                    // +0x2c
    bool IsComplex() { return this->mIsComplex; }  // +0x30 (true: no model to show)
    void GetTransformation(GETransformation& outTransformation);  // +0x34
    float GetScale();                       // +0x38 (a simple one's 0x201db7: the unit class's +0x130)
    long GetHitPoints();                    // +0x3c
    RTSTile* GetTile() { return this->mTile; }   // +0x40
    long GetTileX();                        // +0x44
    long GetTileY();                        // +0x48
    bool GetIsValid();                      // 0x201e16: the unit's mIsValid
    EEPlayer* GetPlayer();                  // 0x201e1d: the unit's owner
    // mTile, mUnit, mPlayer and the kind tag mIsComplex: the record EeUnitsDopFields (ee_sim units obj_fields.rs)
};

#include "ee/EEComplexDoppelganger.h"   // the getters' bodies (inline after EEComplexDoppelganger)

#endif
