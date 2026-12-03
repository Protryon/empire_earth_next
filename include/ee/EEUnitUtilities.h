// EEUnitUtilities.h (RECONSTRUCTION; file name inferred; every name provisional). The cdecl unit utilities
// of 0x241c2d..0x24f0e9 (EEFOFindNewTargetNearOldTarget.cpp per the unit map; probably one "EEUnitUtilities.cpp"
// with EEUU* names that opens at 0x23dd54) that no other header declares yet. The ones other units call are declared
// in ee/EEAreaUtilities.h, ee/EEUnit.h and the callers' headers; their signatures are kept.
// Requires lle/LowLevelEngine.h, lle/GE3DPoint.h, <vector>, ee/EEAreaUtilities.h.
// The utilities that are one call of their Rust bodies (ee_sim units uu_*.rs) are inline here.
#ifndef EE_EEUNITUTILITIES_H
#define EE_EEUNITUTILITIES_H
#include <stdint.h>
#include <vector>
#include "ee/EECivUpgrade.h"
#include "ee/EETileCoordinate.h"
#include "lle/U2DRectangle.h"
#include "rust/sim/units.h"

class EEComplexUnit;
class EEUnit;
class EEUnitClass;
class EEPlayer;
class EEUnitGoal;
typedef EEUnitGoal EEUGRust;
class EEUnitClassUpgrade;
class GE2DPoint;
class GE3DPoint;
class GETransformation;
class UWideString;
// the utilities' handles (ee_units uu.rs): an object's address (a complex unit's EEUnit base is at its address)
inline uint64_t EEUUHandle(const void* inObject) { return (uint64_t)(uintptr_t)inObject; }
inline EEUnit* EEUUUnit(uint64_t inUnit) { return (EEUnit*)(uintptr_t)inUnit; }

// (EEUUTileNearerToUnit, the firing ring's sort order: ee_sim combat cg_world.rs over uu.rs distance_squared_to_tile)

// Returns the tile of a unit's footprint nearest to a tile's centre and that squared distance
inline float EEGetFootprintDistance(EEComplexUnit* inUnit, long inX, long inY, long* outX, long* outY)  // 0x246ea2 (names.txt binds it)
{
    return ee_units_uu_footprint_distance(EEUUHandle(inUnit), inX, inY, outX, outY);   // uu_adapt.rs
}
// EEBlockTakes 0x243c7d: ee/EEAreaUtilities.h
// Returns the best target for a unit around a tile, scored by a target search
// The best target for inUnit around (inX, inY) (the tile search 0x24fcd1, or 0x2503d7 from its position for a
// class with +0x318), scored by an EEUUTargetSearch (uu_search.rs over ee_combat's search_target)
inline EEUnit* EESearchTarget(EEComplexUnit* inUnit, U2DRectangle<long>* inArea, long inX, long inY, float inScale)
{
    return EEUUUnit(ee_units_sr_search_target(EEUUHandle(inUnit), inArea->mLeft, inArea->mTop, inArea->mRight, inArea->mBottom, inX, inY, inScale));
}
// Replaces a queued technology on every living unit of a player whose class makes it
inline void EEReplaceQueuedTechnology(EEPlayer* inPlayer, EEUnitClass* inClass, long inNewTechnology)
{
    ee_units_ub_body(EE_UNITS_UB_DO_REPLACE_QUEUED_TECHNOLOGY, EEUUHandle(inPlayer), EEUUHandle(inClass), inNewTechnology, 0, 0);
}
// 0x24f0e9.. (the rest of the TU) (provisional names)
// Raises a class upgrade's hit points by a share of its base, and the player's units of that type with it
// inUpgrade's hit points raised by inFactor of its class's base; inPlayer's units of type inType follow (inferred)
void EEUpgradeHitPoints(EEUnitClassUpgrade* inUpgrade, long inType, float inFactor, EEPlayer* inPlayer);  // (EEWorld.cpp declares it too)
// Gives a space wall its energy wall effect
inline void EECreateSpaceWallEnergyWall(EEComplexUnit* inUnit) { ee_units_ub_body(EE_UNITS_UB_DO_SPACE_ENERGY_WALL, EEUUHandle(inUnit), 0, 0, 0, 0); }  // 0x24f8c0 (after the range); uu_body.rs
// Gives a space gate its energy wall effect
inline void EECreateSpaceGateEnergyWall(EEComplexUnit* inUnit) { ee_units_ub_body(EE_UNITS_UB_DO_SPACE_ENERGY_WALL, EEUUHandle(inUnit), 0, 1, 0, 0); }  // 0x24f8f9 (after the range); uu_body.rs
// (PermuteValues, the generic permutation at 0x4eef9: ee_sim combat search.rs permute)
// Computes the launch pitch for a shot at its speed under gravity (low or high arc); false (45 degrees) when
// out of reach
// The launch angle for a shot from inFrom to inTo at inStats' speed under its projectile class's gravity (the low
// arc, or the high one for a class with +0x2e5 or a mortar-like unit); false (and PI/4) when it cannot reach
bool EEGetBallisticPitch(EEComplexUnit* inUnit, EEUnitClassUpgrade* inStats, const GE3DPoint* inFrom, const GE3DPoint* inTo,
                float* outAngle);  // 0x241a6a (before the range)
typedef U2DRectangle<long> EEAIAStarBounds;   // ee/EEAIAStarStorage.h
// (0x249201, EEFOFindLocation, and its tile screen EEFOLocationScreenEnsureContinentAndPathOverlay had no caller left)
// (0x24b8ac EEGetPathLengthTo: ee/EEAreaUtilities.h)
// 0x2046fc (EEGhostUnit.cpp defines it): the wall ghosts of inTiles/inCorners for inPlayer
void EEBuildWallGhosts(std::vector<EETileCoordinate>& inTiles, std::vector<long>& inCorners, long inTechnology, EEPlayer* inPlayer,
                float inRotation);
// Builds the text of a civilization upgrade ("category: attribute percent%"); false when a string is missing
// The text of civilization upgrade inUpgrade ("<category>: <attribute> <percent>%"); false when a string is missing.
// Its two function-local static strings' atexit dtors follow it (0x24e7c4 / 0x24e7cf).
inline bool EEFn24E68F(EECivUpgrade inUpgrade, UWideString& outText) { return ee_units_ub_body(EE_UNITS_UB_DO_UPGRADE_TEXT, 0, EEUUHandle(&outText), (int64_t)inUpgrade, 0, 0) != 0; }  // uu_body.rs
class EECivilization;
// 0x24edcf: whether inValue is in the civilization's GetPurchasedUpgrades list (0x64edcf calls GetPurchasedUpgrades
// 0x12c738 on its first argument) (provisional name)
// Tells whether a civilization bought an upgrade
// Whether inValue is in inCivilization's mPurchasedUpgrades (read through the out-of-line GetPurchasedUpgrades 0x12c738, ICF with EECampaign::GetScenarios)
inline bool EEHasCivilizationUpgrade(EECivilization* inCivilization, EECivUpgrade inValue)
{
    return ee_units_ub_body(EE_UNITS_UB_DO_HAS_CIVILIZATION_UPGRADE, EEUUHandle(inCivilization), 0, (int64_t)inValue, 0, 0) != 0;
}
#endif
