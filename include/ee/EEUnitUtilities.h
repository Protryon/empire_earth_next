// EEUnitUtilities.h: unit utility functions (backed by Rust ee_sim::units::uu_*).
#ifndef EE_EEUNITUTILITIES_H
#define EE_EEUNITUTILITIES_H
#include <stdint.h>
#include <vector>
#include "ee/EECivUpgrade.h"
#include "lle/U2DRectangle.h"
#include "rust/sim/units.h"

typedef U2DPoint<long> EETileCoordinate;
typedef U2DRectangle<long> EEAIAStarBounds;

class EEComplexUnit;
class EEUnit;
class EEUnitClass;
class EEPlayer;
class EEUnitGoal;
typedef EEUnitGoal EEUGRust;
class EEUnitClassUpgrade;
class EECivilization;
class GE3DPoint;
class UWideString;

inline uint64_t EEUUHandle(const void* inObject) { return (uint64_t)(uintptr_t)inObject; }
inline EEUnit* EEUUUnit(uint64_t inUnit) { return (EEUnit*)(uintptr_t)inUnit; }

inline float EEGetFootprintDistance(EEComplexUnit* inUnit, long inX, long inY, long* outX, long* outY)
{
    return ee_units_uu_footprint_distance(EEUUHandle(inUnit), inX, inY, outX, outY);
}
inline EEUnit* EESearchTarget(EEComplexUnit* inUnit, U2DRectangle<long>* inArea, long inX, long inY, float inScale)
{
    return EEUUUnit(ee_units_sr_search_target(EEUUHandle(inUnit), inArea->mLeft, inArea->mTop, inArea->mRight, inArea->mBottom, inX, inY, inScale));
}
inline void EEReplaceQueuedTechnology(EEPlayer* inPlayer, EEUnitClass* inClass, long inNewTechnology)
{
    ee_units_ub_body(EE_UNITS_UB_DO_REPLACE_QUEUED_TECHNOLOGY, EEUUHandle(inPlayer), EEUUHandle(inClass), inNewTechnology, 0, 0);
}
void EEUpgradeHitPoints(EEUnitClassUpgrade* inUpgrade, long inType, float inFactor, EEPlayer* inPlayer);
bool EEGetBallisticPitch(EEComplexUnit* inUnit, EEUnitClassUpgrade* inStats, const GE3DPoint* inFrom, const GE3DPoint* inTo, float* outAngle);
void EEBuildWallGhosts(std::vector<EETileCoordinate>& inTiles, std::vector<long>& inCorners, long inTechnology, EEPlayer* inPlayer, float inRotation);
inline bool EEFn24E68F(EECivUpgrade inUpgrade, UWideString& outText)
{
    return ee_units_ub_body(EE_UNITS_UB_DO_UPGRADE_TEXT, 0, EEUUHandle(&outText), (int64_t)inUpgrade, 0, 0) != 0;
}
inline bool EEHasCivilizationUpgrade(EECivilization* inCivilization, EECivUpgrade inValue)
{
    return ee_units_ub_body(EE_UNITS_UB_DO_HAS_CIVILIZATION_UPGRADE, EEUUHandle(inCivilization), 0, (int64_t)inValue, 0, 0) != 0;
}
#endif
