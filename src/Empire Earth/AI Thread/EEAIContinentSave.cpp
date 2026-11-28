// New (port): the continent manager's regions in a saved game (save version 0.263, docs/RUST_PLAN.md R5a.2 "load
// equals continue"; ee/EESaveGameFiles.h EESaveHasContinentRegions).
//
// The original rebuilt the continent manager at every load (EEWorld::StartGame: Clear, then BuildRegions over the
// map as it is then). The running game built it once at its start and repaired it since (RepairPathArea as tiles
// change, forests losing trees): its path areas, sectors, sub sectors and choke points are not those of a fresh
// build. Its area serials were not either: a load numbered the herds and towns before the regions, the running game
// after them. The computer players' tasks name areas by serial and tile (EECPILocation), and a load re-found them
// (Restore calls Update): a choke point task became a continent task (the load had no choke point yet when it
// restored the tasks, and its own choke points are others), a town task of a town not its player's lost its area.
//
// From 0.263 a save holds the manager as it is (EEPWorldHelper::Save, after the dead attackers): every area with its
// serial, tiles and hull, the sectors and sub sectors with their links, the grids, counters and free ids, the map
// tiles' AI values (EETile::mAIValue: the path searches' tile costs) and the serials of the herds and towns. A load
// makes the regions from it where it ran BuildRegions (EEWorld::StartGame, EERestoreContinentRegions): the continents
// and hills Clear made take their saved contents, the path areas, forests, choke points, sectors and sub sectors are
// the saved ones, the herds and towns the load made again take their saved serials. The computer players' locations
// keep their saved areas from the start of the load to its first tick (gLoadKeepsLocations, ee/EECPILocation.h). An
// older save loads as before.
//
// The block's writer and reader are Rust (ee_sim::astar cm_io.rs, over the records of the manager and its objects);
// this file is their host (the objects the reader makes, an area's Contains, the towns and herds, the map tiles'
// AI values) and the save's FSFile part. The dump's digest (EEContinentRegionsDigest, TEST ONLY) is the same bytes
// a save writes.
#include <windows.h>
#include <string.h>
#include <vector>
#include <set>
#include <map>
#include <math.h>
#include <algorithm>
#include "lle/LowLevelEngine.h"
#include "lle/U2DSparseArray.h"
#include "lle/U2DPolygon.h"
#include "ee/EEPlayer.h"
#include "ee/RTSWorld.h"
#include "ee/EEWorld.h"
#include "ee/EEAIContinent.h"
#include "ee/EEAIPathSubSector.h"
#include "ee/EEAIContinentManager.h"
#include "ee/EEAIPathArea.h"
#include "ee/EEAIPathSector.h"
#include "ee/EEAIRectangleArea.h"
#include "ee/EEAIForest.h"
#include "ee/EEAIHill.h"
#include "ee/EEAIChokePoint.h"
#include "ee/EETown.h"
#include "ee/EEPhysics.h"
#include "ee/EEUnit.h"
#include "rust/base/random.h"
#include "rust/sim/units.h"
#include "lle/GETerrainMesh.h"
#include "ee/EEMap.h"
#include "ee/EEInfluenceTable.h"
#include "ee/EEDebugTrace.h"

extern long& gEEAIRegionSize;

namespace {

template <class T> size_t OffsetOf(const T* inObject, const void* inMember) { return (size_t)((const char*)inMember - (const char*)inObject); }

int64_t EEAIContinentHost(void*, int32_t inOp, EeAStarCmIo* io)
{
    switch (inOp) {
    case EE_ASTAR_CM_CLEAR_MAP: gContinentManager.Clear(gWorld.mMap);
        return 0;
    case EE_ASTAR_CM_BUILD_MAP: gContinentManager.BuildRegions(gWorld.mMap);
        return 0;
    case EE_ASTAR_CM_REGISTER: io->i[1] == 0 ? ee_units_player_rest(gWorld.mPlayers[(size_t)io->i[0]], EE_UNITS_PLAYER_REST_REGISTER, 0, 1, 0) : ee_units_player_rest(gWorld.mPlayers[(size_t)io->i[0]], EE_UNITS_PLAYER_REST_REGISTER, 0, 0, 0);
        return 0;
    case EE_ASTAR_CM_DEBUG_OUT: ESDebugOut("%s", (const char*)(uintptr_t)io->h[0]);
        return 0;
    case EE_ASTAR_CM_REGION_SIZE: return gEEAIRegionSize;
    case EE_ASTAR_CM_SET_REGION_SIZE: gEEAIRegionSize = (long)io->i[0]; return 0;
    case EE_ASTAR_CM_RANDOM: return ee_urandom_generate_int(reinterpret_cast<EeURandom*>(&(*(URandom*)(uintptr_t)io->h[0])), 0, (long)io->i[0]);
    case EE_ASTAR_CM_RANDOM_RANGE: return gPhysics->GetRandom((long)io->i[0], (long)io->i[1]);
    case EE_ASTAR_CM_PHYSICS_RANDOM: return (int64_t)(uintptr_t)&gPhysics->mRandom;
    case EE_ASTAR_CM_REGROW_UNIT: return (int64_t)(uintptr_t)static_cast<RTSUnit*>(gUnitClassTable[kUnitTypeResEagle]->CreateUnit((long)io->i[0], (long)io->i[1], 0, false, NULL)->mComplexUnit);
    case EE_ASTAR_CM_SET_REGROWING: ((EEComplexUnit*)(uintptr_t)io->h[0])->mIsRegrowing = true;
        return 0;
    }
    return 0;
}

}   // namespace

// Checks that the C++ classes are views of the Rust objects (ee_sim::astar objects.rs: sizes and the records'
// places), registers the host (EEAIContinentManager's ctor)
template <class T> static void EEAICheckObject(EeAStarCmTable inTable, size_t inRecord)
{
    T* theObject = (T*)(uintptr_t)ee_astar_object_new(inTable);
    bool theOK = sizeof(T) == ee_astar_object_size(inTable) && OffsetOf(theObject, theObject->Record()) == inRecord;
    ee_astar_object_delete(inTable, (uint64_t)(uintptr_t)theObject);
    if (!theOK)
        abort();
}

void EEAIRegisterContinentState()
{
    EeAStarCmLayout theLayout = ee_astar_cm_layout();
    EEAIContinent* theArea = EEAIContinent::New();
    bool theOK = OffsetOf(static_cast<EEAIArea*>(theArea), theArea->AreaRecord()) == theLayout.area_record
        && OffsetOf(static_cast<EEAIArea*>(theArea), theArea->GetTileSet().GetHandleSlot()) == theLayout.area_tiles
        && (void*)static_cast<EEAIArea*>(theArea) == (void*)theArea;
    EEAIContinent::Delete(theArea);
    if (!theOK || sizeof(EEAIArea) != theLayout.area_tiles + sizeof(void*))
        abort();
    EEAICheckObject<EEAIContinent>(EeAStarCmTable::Continents, theLayout.continent);
    EEAICheckObject<EEAIPathArea>(EeAStarCmTable::PathAreas, theLayout.path_area);
    EEAICheckObject<EEAIForest>(EeAStarCmTable::Forests, theLayout.forest);
    EEAICheckObject<EEAIHill>(EeAStarCmTable::Hills, theLayout.hill);
    EEAICheckObject<EEAIChokePoint>(EeAStarCmTable::ChokePoints, theLayout.choke);
    EEAICheckObject<EEAIRectangleArea>(EeAStarCmTable::RectangleAreas, theLayout.rect);
    EEAICheckObject<EEAIPathSector>(EeAStarCmTable::PathSectors, theLayout.sector);
    EEAICheckObject<EEAIPathSubSector>(EeAStarCmTable::PathSubSectors, theLayout.sub_sector);
    ee_astar_cm_set_host(EEAIContinentHost, NULL);
    ee_astar_world_view_set_manager(&gContinentManager.mRecord);   // the A* view's (world_view.rs)
}

static void EEAssignBytes(void* inList, const uint8_t* inData, size_t inCount)
{
    static_cast<std::vector<unsigned char>*>(inList)->assign(inData, inData + inCount);
}

void EEWriteAreaBytes(const EEAIArea& inArea, std::vector<unsigned char>& outBytes)
{
    ee_astar_cm_area_bytes_into((uint64_t)(uintptr_t)&inArea, &outBytes, EEAssignBytes);
}

bool EEReadAreaBytes(const std::vector<unsigned char>& inBytes, EEAIArea& outArea)
{
    return ee_astar_cm_read_area((uint64_t)(uintptr_t)&outArea, inBytes.empty() ? NULL : &inBytes[0], inBytes.size());
}

bool EERestoreContinentRegions() { return ee_astar_cm_restore_loaded(&gContinentManager.mRecord); }

// ---------------------------------------------------------------------------------------------------------------
// The continent manager's members that read the units' classes or the scenario manager (EEAIContinentManager.cpp
// 0x1ed2c..0x29fcc was their unit; its passes, queries and objects are Rust: ee_sim::astar cm_passes.rs,
// cm_queries.rs, objects.rs; the bodies moved here in player/tech round 7)

// Creates an empty continent manager: no grids, every id and counter at 0 (the record: ee_sim::astar cm.rs)

EEAIContinentManager::EEAIContinentManager()
{
    ee_astar_cm_init(&this->mRecord);
    EEAIRegisterContinentState();
}


// The influence table's region size (the areas' bounds), 0 without the table
static long EEAIRegionSize() { return gWorld.mInfluenceTable != NULL ? gWorld.mInfluenceTable->mRegionSize : 0; }

// Marks the manager as clearing, resets it, frees its grids and rebuilds the continents and hills of inMap (Rust:
// cm_passes.rs)
void EEAIContinentManager::Clear(EEMap* inMap) { ee_astar_cm_clear(&this->mRecord, (uint64_t)(uintptr_t)inMap, EEAIRegionSize()); }

// Builds the AI regions of inMap after Clear: tile values, path areas and sectors, choke points, the region ids, the
// scenario manager's areas (scenario::entry::region_inputs) and the six chain kinds; frees the work grids (continent
// ids kept in large games) (Rust: cm_passes.rs, cm_inline.rs)
void EEAIContinentManager::BuildRegions(EEMap* inMap)
{
    ee_astar_cm_build_regions_scenario(&this->mRecord, (uint64_t)(uintptr_t)inMap, EEAIRegionSize(), !(inMap->mL195610 < 0x4b && gWorld.mNumPlayers < 5 && gWorld.mPopulationLimit < 1000));
}

// CanGetTo's C++ (ee_sim::astar cm_unit.rs): 0 the map is a space map; 1 the aircraft's planet id, its land
// continent when it had none
extern "C" uint32_t ee_astar_cm_unit_host(int32_t inWhat, uint64_t inUnit)
{
    if (inWhat == 0)
        return gWorld.mMap->mTerrainMesh.GetIsSpaceMap();
    EEComplexUnit* theUnit = (EEComplexUnit*)(uintptr_t)inUnit;
    if (theUnit->mPlanetID == 0) {
        EEDebugTrace("EEAIContinentManager::GetCanPathToContinent: no planet ID for airplane %d of type %s\n",
                     theUnit->GetUnitID(), theUnit->GetUnitClass()->GetName());
        theUnit->mPlanetID = (unsigned short)ee_units_ck_body(EE_UNITS_CK_DO_LAND_CONTINENT_OF, (uint64_t)(uintptr_t)theUnit, 0, 0, 0);
    }
    return theUnit->mPlanetID;
}
