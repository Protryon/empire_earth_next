// New (port): the world's layout for Rust's views (ee/EEWorldLayout.h; ee_sim world layout.rs). The record bases and
// member offsets as this build's compiler placed them (offsetof and the base casts: nothing hard-coded per ABI),
// registered once by the world's constructor. It replaced the unit store's slots (EEUnitStore.cpp, rounds 27-28).
#include <windows.h>

#include "lle/LowLevelEngine.h"
#include "lle/GETerrainMesh.h"

#include "ee/EEPlayer.h"
#include "ee/EEUnit.h"
#include "ee/EEUnitGoal.h"
#include "ee/EEWorld.h"
#include "ee/EEMap.h"
#include "ee/EEScenarioManager.h"
#include "ee/EEComputerPlayer.h"
#include "ee/EEPhysics.h"
#include "ee/EEMedia.h"
#include "ee/EEGraphicEffect.h"
#include "ee/EEGraphicObject.h"
#include "ee/EEMusicObject.h"
#include "ee/EESoundObject.h"
#include "ee/EEUnitClassImprovement.h"
#include "ee/EmpireEarth.h"
#include "lle/U2DSparseArray.h"
#include "ee/EEAIArea.h"
#include "ee/EEAIContinent.h"
#include "ee/EEAIPathArea.h"
#include "ee/EEAIForest.h"
#include "ee/EEAIHill.h"
#include "ee/EEAIChokePoint.h"
#include "ee/EEAIRectangleArea.h"
#include "ee/EEAIPathSector.h"
#include "ee/EEAIPathSubSector.h"
#include "ee/EEHerd.h"
#include "ee/EEFormation.h"
#include "ee/EETown.h"
#include "ee/EECPPlacement.h"
#include "ee/EEAreaEffect.h"
#include "ee/EEAreaEffectTemplate.h"
#include "ee/EECalamity.h"
#include "ee/EEEnvironmentManager.h"
#include "ee/EEGameState.h"
#include "ee/EEGameOptions.h"
#include "ee/EEDatabaseTables.h"
#include "lle/NEMessage.h"
#include "lle/NESynchronousServer.h"
#include "lle/NESynchronousClient.h"
#include "ee/EEServer.h"
#include "ee/EEClient.h"
#include "ee/EERecordBase.h"
#include "rust/base/record_head.h"
#include "rust/sim/world.h"

// the classes are not standard-layout; offsetof of a non-virtual base's member is the member's place in every object
#if defined(__clang__)
#pragma clang diagnostic ignored "-Winvalid-offsetof"
#endif

// what the views read as plain values (view.rs): a byte, an array of 17 pointers, three floats, a 4 x 4 matrix
static_assert(sizeof(bool) == 1, "the views read a bool as its byte");
static_assert(sizeof(RTSUnitObjectKind) == 1, "the object kind is a byte");
static_assert(sizeof(((EETile*)0)->mAIValue) == 1, "the AI value is a signed byte");
static_assert(sizeof(((EEUnitGoal*)0)->mKind) == 1, "a goal's kind is a byte");
static_assert(sizeof(((EEUnitAction*)0)->mType) == 4, "an action's type is 32 bits");
static_assert(sizeof(GEColor) == 3 * sizeof(float), "a colour is red, green, blue");
static_assert(sizeof(GETransformation) >= 16 * sizeof(float) && offsetof(GETransformation, mMatrix) == 0,
              "a transformation starts with its 4 x 4 matrix");
static_assert(sizeof(std::vector<EEComplexUnit*>) == 3 * sizeof(void*), "a vector is three words");
static_assert(sizeof(U2DPoint<long>) == 2 * sizeof(long), "a tile point is two longs");
static_assert(sizeof(EEEffectHandle) == 4, "an effect handle is its uint32_t");
static_assert(sizeof(EEUnitVectorItem) == sizeof(void*), "a goal queue container is its Rust queue's pointer");
static_assert(sizeof(((EEHerd*)0)->mID) == 2, "a herd's id is an unsigned short");

namespace {

void Fail(const char* inWhat)
{
    fprintf(stderr, "EE-WORLD-LAYOUT: %s\n", inWhat);
    abort();
}

}  // namespace

void EEWorldLayoutRegister()
{
    // a handle is the first base's address: RTSUnit, RTSPlayer at offset 0 (a tile and its unit nodes have no base)
    if (EERecordBaseOffset<EEUnit, RTSUnit>() != 0 || EERecordBaseOffset<EEComplexUnit, RTSUnit>() != 0
        || EERecordBaseOffset<EEPlayer, RTSPlayer>() != 0
        || EERecordBaseOffset<EESelectedGroup, EEGroup>() != 0
        || EERecordBaseOffset<EEComputerPlayer, EEPlayer>() != 0)
        Fail("a first base is not at offset 0");
    // EECPPlacement is its Rust record (cp placement.rs EeCpPlacementObj: Rust reads its members by their offsets)
    static_assert(std::is_standard_layout<EECPPlacement>::value && sizeof(EECPPlacement) == sizeof(EeCpPlacementObj), "EECPPlacement is EeCpPlacementObj");
    // the Rust heads (ee_sim world heads.rs): every record base one declares, as this compiler placed it
    const EeRecordBase theBases[] = {
        EE_RECORD_BASE(EEUnit, EeUnitsRtsUnitFields),
        EE_RECORD_BASE(EEUnit, EeUnitsUnitFields),
        EE_RECORD_BASE(EEComplexUnit, EeUnitsComplexUnitFields),
        EE_RECORD_BASE(EEUnitClass, EeUnitsUnitClassFields),
        EE_RECORD_BASE(EEUnitClass, EeUnitsUnitClassLinks),
        EE_RECORD_BASE(EEUnitClassUpgrade, EeUnitsUnitClassUpgradeLinks),
        EE_RECORD_BASE(EEUnitClassUpgrade, EeUnitsUnitClassUpgradeFields),
        EE_RECORD_BASE(EEPlayer, EeUnitsPlayerKind),
        EE_RECORD_BASE(EEPlayer, EeUnitsRtsPlayerFields),
        EE_RECORD_BASE(EEPlayer, EeUnitsPlayerSaved),
        EE_RECORD_BASE(EEPlayer, EeUnitsPlayerFields),
        EE_RECORD_BASE(EEPlayer, EeUnitsPlayerObjects),
        EE_RECORD_BASE(EEPlayer, EeUnitsPlayerNames),
        // EEPlayer's members, each a record, and its size: the head is the whole class (player/tech round 8)
        EeRecordBase{"EEPlayer", "EePlayerUnitBuckets", offsetof(EEPlayer, mUnitBuckets)},
        EeRecordBase{"EEPlayer", "EeGameCivFields", offsetof(EEPlayer, mCivilization)},
        EeRecordBase{"EEPlayer", "EeUnitsPlayerStatistics", offsetof(EEPlayer, mSavedGroups)},
        EeRecordBase{"EEPlayer", "EeUnitsPlayerEventList", offsetof(EEPlayer, mEvents)},
        EeRecordBase{"EEPlayer", "(size)", sizeof(EEPlayer)},
        EE_RECORD_BASE(EEComputerPlayer, EeCpFields),
        EE_RECORD_BASE(EEComputerPlayer, EeCpObjects),
        EE_RECORD_BASE(EEMap, EeUnitsRtsMapFields),
        EE_RECORD_BASE(EEMap, EeUnitsMapFields),
        EE_RECORD_BASE(EEMap, EeMapObjects),
        EE_RECORD_BASE(EETechTreeNode, EeTechNodeFields),
        EE_RECORD_BASE(EETechTree, EeTechTreeFields),
        EE_RECORD_BASE(EEAreaEffect, EeAreaEffectCount),
        EE_RECORD_BASE(EEAreaEffect, EeAreaEffectFields),
        EE_RECORD_BASE(EEAreaEffectTemplate, EeAreaEffectCount),
        EE_RECORD_BASE(EEAreaEffectTemplate, EeAreaEffectTemplateFields),
        EE_RECORD_BASE(EEAreaEffectTemplate, EeAreaEffectTemplateLinks),
        EE_RECORD_BASE(EECalamity, EeCalamityFields),
        EE_RECORD_BASE(EECalamity, EeCalamityLinks),
        EE_RECORD_BASE(EECalamity, EeCalamityTail),
        EE_RECORD_BASE(EEEnvironmentManager, EeEnvironmentFields),
        EE_RECORD_BASE(EEGameState, EeGameStateFields),
        EE_RECORD_BASE(EEGameOptions, EeAppOptionsFields),
        EE_RECORD_BASE(EEGameOptionsPlayer, EeAppOptionsPlayerFields),
        EE_RECORD_BASE(EETerrainTable, EeDataTerrainFields),
        EE_RECORD_BASE(EEServer, EeServerFields),
        EE_RECORD_BASE(EEClient, EeClientFields),
    };
    if (!ee_world_record_bases_check(theBases, sizeof(theBases) / sizeof(theBases[0])))
        Fail("a record base is not where its Rust head puts it (EE-RECORD-BASES above)");
    // the continent manager's classes, views of the Rust objects (ee_sim::astar objects.rs): their sizes and records
    // (player/tech round 8; was EEAIContinentSave.cpp's check at the manager's construction)
    const EEAIArea* theArea = reinterpret_cast<const EEAIArea*>(static_cast<uintptr_t>(0x10000));
#define EE_AI_OBJECT(Class) EeRecordBase{#Class, "(size)", sizeof(Class)},         EeRecordBase{#Class, "(record)", reinterpret_cast<uintptr_t>(reinterpret_cast<Class*>(static_cast<uintptr_t>(0x10000))->Record()) - 0x10000}
    const EeRecordBase theAIObjects[] = {
        EeRecordBase{"EEAIArea", "(size)", sizeof(EEAIArea)},
        EeRecordBase{"EEAIArea", "(record)", reinterpret_cast<uintptr_t>(const_cast<EEAIArea*>(theArea)->AreaRecord()) - 0x10000},
        EeRecordBase{"EEAIArea", "(tiles)", reinterpret_cast<uintptr_t>(theArea->GetTileSet().GetHandleSlot()) - 0x10000},
        EeRecordBase{"EEAIContinent", "(area)", EERecordBaseOffset<EEAIContinent, EEAIArea>()},
        EE_AI_OBJECT(EEAIContinent), EE_AI_OBJECT(EEAIPathArea), EE_AI_OBJECT(EEAIForest), EE_AI_OBJECT(EEAIHill),
        EE_AI_OBJECT(EEAIChokePoint), EE_AI_OBJECT(EEAIRectangleArea), EE_AI_OBJECT(EEAIPathSector),
        EE_AI_OBJECT(EEAIPathSubSector),
    };
#undef EE_AI_OBJECT
    if (!ee_astar_objects_check(theAIObjects, sizeof(theAIObjects) / sizeof(theAIObjects[0])))
        Fail("a continent manager class is not its Rust object (EE-AI-OBJECTS above)");
    // the library's vector: its begin and end are its first two words (MSVC's _Myfirst, _Mylast; libc++'s __begin_,
    // __end_; libstdc++'s _M_start, _M_finish)
    std::vector<EEComplexUnit*> theProbe(2);
    void* const* theWords = reinterpret_cast<void* const*>(&theProbe);
    if (theWords[0] != static_cast<void*>(theProbe.data()) || theWords[1] != static_cast<void*>(theProbe.data() + 2))
        Fail("a std::vector's first two words are not its begin and end");
    const GEPhysicalModel* theModel = reinterpret_cast<const GEPhysicalModel*>(static_cast<uintptr_t>(0x10000));
    uint64_t theLocation = reinterpret_cast<uintptr_t>(&theModel->GetLocation()) - 0x10000;

    EeWorldLayout theLayout = {};
    theLayout.size = sizeof(EeWorldLayout);
    theLayout.unit_class_fields = EERecordBaseOffset<EEUnitClass, EeUnitsUnitClassFields>();
    theLayout.stats_fields = EERecordBaseOffset<EEUnitClassUpgrade, EeUnitsUnitClassUpgradeFields>();
    theLayout.rts_world_fields = EERecordBaseOffset<EEWorld, EeRtsWorldFields>();
    theLayout.world_fields = EERecordBaseOffset<EEWorld, EeWorldFields>();
    theLayout.complex_location = offsetof(EEComplexUnit, mPhysicalModel) + theLocation;
    theLayout.complex_goal_queues = offsetof(EEComplexUnit, mGoalQueues);
    theLayout.action_type = offsetof(EEUnitAction, mType);
    theLayout.world_game_options = offsetof(EEWorld, mGameOptions);
    theLayout.world_lobby_options = offsetof(EEWorld, mLobbyOptions);
    theLayout.world_voting = offsetof(EEWorld, mVoting);
    theLayout.scenario_last_chat = offsetof(EEScenarioManager, mData.mLastChatText);
    theLayout.world_address = (uint64_t)(uintptr_t)&gWorld;
    theLayout.unit_class_table = (uint64_t)(uintptr_t)&gUnitClassTable;
    theLayout.map_tiles = offsetof(EEMap, mTiles);
    theLayout.map_tile_array = offsetof(EEMap, mTileArray);   // lane P
    theLayout.map_visibility_words = offsetof(EEMap, mVisibilityWords);
    theLayout.map_unit_regions = offsetof(EEMap, mUnitRegions);   // the unit utilities lane
    theLayout.tile_stride = sizeof(EETile);
    theLayout.tile_terrain_type = offsetof(EETile, mTerrainType);
    theLayout.tile_units = offsetof(EETile, mUnits);
    theLayout.tile_visibility = offsetof(EETile, mVisibility);
    theLayout.tile_height = offsetof(EETile, mHeight);
    theLayout.tile_ai_value = offsetof(EETile, mAIValue);
    theLayout.unit_node_unit = offsetof(EETUnitList, mUnit);
    theLayout.unit_node_next = offsetof(EETUnitList, mNext);
    theLayout.tech_host = (uint64_t)(uintptr_t)&EETechHost;
    theLayout.stats_links = EERecordBaseOffset<EEUnitClassUpgrade, EeUnitsUnitClassUpgradeLinks>();
    theLayout.physics_pointer = (uint64_t)(uintptr_t)&gPhysics;   // the units' round 1 (the game time, the tick)
    theLayout.physics_saved = EERecordBaseOffset<EEPhysics, EeUnitsPhysicsSaved>();
    theLayout.physics_random = offsetof(EEPhysics, mRandom);   // units round 14 (the class hosts' draws, detail tests)
    theLayout.physics_inputs = offsetof(EEPhysics, mInputMessagesProcessed);   // the next engine's sim hash
    theLayout.effect_detail = (uint64_t)(uintptr_t)&gEffectDetail;
    theLayout.graphic_effect_fields = EERecordBaseOffset<EEGraphicEffect, EeDataGraphicEffectFields>();
    // the units' saves (the units' state lane: unit_save_views.rs)
    const size_t theModelAt = offsetof(EEComplexUnit, mPhysicalModel);
    theLayout.complex_waypoints = offsetof(EEComplexUnit, mWaypoints);
    theLayout.complex_contacts_head = offsetof(EEComplexUnit, mContacts) + offsetof(UList<EEComplexUnit*>, mHead);
    theLayout.complex_contacts_count = offsetof(EEComplexUnit, mContacts) + offsetof(UList<EEComplexUnit*>, mCount);
    theLayout.contact_node_data = offsetof(UListNode<EEComplexUnit*>, mData);
    theLayout.contact_node_next = offsetof(UListNode<EEComplexUnit*>, mNext);
    theLayout.complex_scale = theModelAt + GEPhysicalModel::ScaleOffset();
    theLayout.complex_frame = theModelAt + GEPhysicalModel::FrameOffset();
    theLayout.class_links = EERecordBaseOffset<EEUnitClass, EeUnitsUnitClassLinks>();
    theLayout.active_group_fields = offsetof(EEActiveGroup, mFields);   // the group objects (group_obj.rs)
    theLayout.active_group_goal = offsetof(EEActiveGroup, mGoal);
    theLayout.town_fields = EERecordBaseOffset<EETown, EeTownFields>();
    theLayout.world_units_first = offsetof(EEWorld, mUnits) + offsetof(RTSDummyUnit, mFirst);   // units round 14
    theLayout.formation_fields = offsetof(EEFormation, mOrientation);
    theLayout.graphic_object_fields = EERecordBaseOffset<EEGraphicObject, EeDataGraphicObjectFields>();   // units round 16
    // EeFormationFields (ee_sim formations units.rs): the members after mOrientation in its order
    static_assert(offsetof(EEFormation, mCenter) - offsetof(EEFormation, mOrientation) == 64 && offsetof(EEFormation, mHeading) - offsetof(EEFormation, mOrientation) == 76
                  && offsetof(EEFormation, mType) - offsetof(EEFormation, mOrientation) == 80 && offsetof(EEFormation, mB5C) - offsetof(EEFormation, mType) == sizeof(long)
                  && offsetof(EEFormation, mMinRadius) - offsetof(EEFormation, mB5C) == 4, "EeFormationFields");
    theLayout.herd_fields = EERecordBaseOffset<EEHerd, EeHerdFields>();
    theLayout.town_area = EERecordBaseOffset<EETown, EEAIArea>();
    theLayout.herd_area = EERecordBaseOffset<EEHerd, EEAIArea>();
    theLayout.music_fields = EERecordBaseOffset<EEMusicObject, EeDataMusicFields>();   // game core 24
    static_assert(sizeof(((EEUnitClassImprovement*)0)->mLevels) == 16 * sizeof(int32_t), "sixteen int32_t levels");
    theLayout.upgrade_levels = offsetof(EEUnitClassUpgrade, mImprovement) + offsetof(EEUnitClassImprovement, mLevels);
    theLayout.sound_sample_id = offsetof(EESoundObject, mSampleID);
    if (!ee_world_set_layout(&theLayout))
        Fail("Rust refused the layout (a stale rust/sim/world.h, or a second, different layout)");
}
