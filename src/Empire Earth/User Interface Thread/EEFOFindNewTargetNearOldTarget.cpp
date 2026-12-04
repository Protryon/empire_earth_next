// C:\EEX\Empire Earth\User Interface Thread\EEFOFindNewTargetNearOldTarget.cpp: unit utility forwarders and hosts.
#include <windows.h>
#include <stdio.h>
#include <vector>
#include <algorithm>

#include "lle/LowLevelEngine.h"
#include "lle/GEViewport.h"
#include "lle/NEMessage.h"
#include "lle/NESynchronousCommunications.h"
#include "lle/UResourceFile.h"

#include "ee/EmpireEarth.h"
#include "ee/EEPlayer.h"
#include "ee/EEUnit.h"
#include "ee/EEMap.h"
#include "ee/EEWorld.h"
#include "ee/EEGhostUnit.h"
#include "ee/EEMessage.h"
#include "ee/EECommunications.h"
#include "ee/EEUnitUtilities.h"
#include "ee/EEDatabaseTables.h"
#include "ee/EEPhysics.h"
#include "ee/EEAIRandom.h"
#include "ee/EEUserInterface.h"
#include "ee/EEStringIDs.h"
#include "rust/sim/units.h"

static uint64_t UUHandle(const void* inObject) { return (uint64_t)(uintptr_t)inObject; }
static EEUnit* UUUnit(uint64_t inUnit) { return (EEUnit*)(uintptr_t)inUnit; }
static EETile* UUTile(uint64_t inTile) { return (EETile*)(uintptr_t)inTile; }
template <class T> static T* UbObj(uint64_t inHandle) { return reinterpret_cast<T*>(static_cast<uintptr_t>(inHandle)); }
static const U2DPoint<long>* UUPoints(const long (*inTiles)[2]) { return reinterpret_cast<const U2DPoint<long>*>(inTiles); }

void EEPreviewWall(std::vector<EETileCoordinate>& inTiles, long inTechnology, long inPlayer)
{
    ee_units_ub_body(EE_UNITS_UB_DO_PREVIEW_WALL, UUHandle(&inTiles), 0, inTechnology, inPlayer, 0);
}

EEModel* EEGetPlayerClassGraphic(EEPlayer* inPlayer, EEUnitClass* inClass)
{
    return (EEModel*)(uintptr_t)ee_units_ub_body(EE_UNITS_UB_DO_PLAYER_CLASS_GRAPHIC, UUHandle(inPlayer), UUHandle(inClass), 0, 0, 0);
}

bool EECanHeal(EEUnit* inUnit, EEComplexUnit* inTarget) { return ee_units_lf_can_heal(UUHandle(inUnit), UUHandle(inTarget)) != 0; }

EEComplexUnit* EEConvertUnit(EEComplexUnit* inUnit, long inPlayer, bool inIsConversion)
{
    return static_cast<EEComplexUnit*>(UUUnit(ee_units_ub_body(EE_UNITS_UB_DO_CONVERT_UNIT, UUHandle(inUnit), 0, inPlayer, inIsConversion, 0)));
}

extern "C" void* ee_units_uu_host_tiles_new() { return new std::vector<U2DPoint<long> >; }
extern "C" void ee_units_uu_host_tiles_delete(void* inTiles) { delete static_cast<std::vector<U2DPoint<long> >*>(inTiles); }
extern "C" void* ee_units_uu_host_units_new() { return new std::vector<EEUnit*>; }
extern "C" void ee_units_uu_host_units_delete(void* inUnits) { delete static_cast<std::vector<EEUnit*>*>(inUnits); }

// (a tile vector's reads: uu_host.rs tiles_of, in place)
extern "C" void ee_units_uu_host_tiles_set(void* outTiles, const long (*inTiles)[2], uint32_t inCount)
{
    static_cast<std::vector<U2DPoint<long> >*>(outTiles)->assign(UUPoints(inTiles), UUPoints(inTiles) + inCount);
}
extern "C" void ee_units_uu_host_units_set(void* outUnits, const uint64_t* inUnits, uint32_t inCount)
{
    ((std::vector<EEUnit*>*)outUnits)->assign(reinterpret_cast<EEUnit* const*>(inUnits), reinterpret_cast<EEUnit* const*>(inUnits) + inCount);
}

// ---- the C++ of the unit utilities' Rust bodies (ee_units uu_body.rs; EE_UNITS_UB_*): one statement of the
// original bodies each, in their order; inA, inB objects (a unit as its EEUnit*), inC, inD, inE values, ioF floats

static_assert(sizeof(GE3DPoint) == 3 * sizeof(float), "a GE3DPoint is three floats");
static_assert(sizeof(GEVector) == 3 * sizeof(float), "a GEVector is three floats");

// the bodies' scratch: EEConvertUnit's strings, upgrade list and cost; EEFn24E68F's attribute, strings and string id;
// the unit and tile lists; EEPreviewWall's corners; the helicopter priest's direction; EEUpdateUnitTile's waypoint
// point; EEFindTargetNear's area; EEUpgradeHitPoints' functor
struct EEUbStrings {
    UWideString mFormat;
    UWideString mMessage;
    UWideString mName;
};
static EEUbStrings sUbStrings;
static std::vector<EECivUpgrade> sUbUpgrades;
static std::vector<EEUnit*> sUbUnits;
static std::vector<U2DPoint<long> > sUbTiles;
static std::vector<long> sUbCorners;

extern "C" int64_t ee_units_ub_host_cpp(int32_t inOp, uint64_t inA, uint64_t inB, int64_t inC, int64_t inD, int64_t inE, float (*ioF)[4])
{
    switch (inOp) {
    case EE_UNITS_UB_STRINGS_RESET: sUbStrings = EEUbStrings(); return 0;
    case EE_UNITS_UB_POWER_NAME: gResource->GetString((long)(unsigned long)inC + IDS_CIV_POWER_BASE, sUbStrings.mName); return 0;
    case EE_UNITS_UB_UPGRADES_COPY: sUbUpgrades.assign(UUUnit(inA)->GetPlayer()->mCivilization.mPurchasedUpgrades.mItems, UUUnit(inA)->GetPlayer()->mCivilization.mPurchasedUpgrades.mItems + UUUnit(inA)->GetPlayer()->mCivilization.mPurchasedUpgrades.mCount); return 0;
    case EE_UNITS_UB_UPGRADES_SHUFFLE: EEAIRandomShuffle(sUbUpgrades.begin(), sUbUpgrades.end()); return 0;
    case EE_UNITS_UB_UPGRADES_COUNT: return (int64_t)sUbUpgrades.size();
    case EE_UNITS_UB_UPGRADE_AT: return (int64_t)sUbUpgrades[(size_t)inC];
    case EE_UNITS_UB_UPGRADE_NAME: return EEFn24E68F((EECivUpgrade)inC, sUbStrings.mName);
    case EE_UNITS_UB_ADAPTATION_FORMAT: gResource->GetString(IDS_ACQUIRED_THROUGH_ADAPTATION, sUbStrings.mFormat); return 0;
    case EE_UNITS_UB_ADAPTATION_MESSAGE: sprintf(sUbStrings.mMessage, sUbStrings.mFormat, (const char*)sUbStrings.mName); return 0;
    case EE_UNITS_UB_ADAPTATION_CHAT: gUserInterface->AddChatLogEntry(UUUnit(inA)->GetPlayer()->mColor, UUUnit(inA)->GetPlayer()->mName, sUbStrings.mMessage, gWorldTable.GetLongValue(kWorldChatLogDisplayTime) * 2, 0); return 0;
    case EE_UNITS_UB_REPLANT_FARMS: gCommunications->ProcessLocalUserInput(EENewMRecord(kMessageReplantFarms, {UUUnit(inA)->mUnitID}), kSlotNone); return 0;
    case EE_UNITS_UB_UNITS_OF_TYPE: return ee_units_uu_player_units_of_type((long)inC, UbObj<EEPlayer>(inA)->GetPlayerID(), &sUbUnits);
    case EE_UNITS_UB_LIST_UNIT: return UUHandle(sUbUnits[(size_t)inC]);
    case EE_UNITS_UB_UNIT_TILES: ee_units_uu_unit_tiles(1, inA, &sUbTiles); return 0;
    case EE_UNITS_UB_UNITS_ON_TILES: ee_units_uu_units_on(0, &sUbTiles, &sUbUnits); return 0;
    case EE_UNITS_UB_LIST_SIZE: return (int64_t)sUbUnits.size();
    case EE_UNITS_UB_LISTS_CLEAR: return (sUbUnits.clear(), sUbTiles.clear(), 0);
    case EE_UNITS_UB_BUILD_WALL_GHOSTS: EEBuildWallGhosts(*UbObj<std::vector<EETileCoordinate> >(inA), sUbCorners, (long)inC, UbObj<EEPlayer>(inB), 0.0f); return 0;
    case EE_UNITS_UB_CORNERS_CLEAR: sUbCorners.clear(); return 0;
    }
    return 0;
}
