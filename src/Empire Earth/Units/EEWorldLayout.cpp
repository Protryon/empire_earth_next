// New (port): the world's layout for Rust's views (ee_sim world layout.rs). The record bases and
// member offsets as this build's compiler placed them (offsetof and the base casts: nothing hard-coded per ABI),
// registered once by the world's constructor. It replaced the unit store's slots (EEUnitStore.cpp, rounds 27-28).
#include <windows.h>

#include "lle/LowLevelEngine.h"
#include "lle/GETerrainMesh.h"
#include "lle/NEMessage.h"
#include "lle/NESynchronousServer.h"

#include "ee/EEPlayer.h"
#include "ee/EEUnit.h"
#include "ee/EEWorld.h"
#include "ee/EEMap.h"
#include "ee/EEPhysics.h"
#include "ee/EmpireEarth.h"
#include "ee/EEGameState.h"
#include "ee/EEGameOptions.h"
#include "ee/EEServer.h"
#include "ee/EERecordBase.h"
#include "rust/base/record_head.h"
#include "rust/sim/world.h"

// the classes are not standard-layout; offsetof of a non-virtual base's member is the member's place in every object
#if defined(__clang__)
#pragma clang diagnostic ignored "-Winvalid-offsetof"
#endif

// what the views read as plain values (view.rs): a byte, three floats, a 4 x 4 matrix
static_assert(sizeof(bool) == 1, "the views read a bool as its byte");
static_assert(sizeof(RTSUnitObjectKind) == 1, "the object kind is a byte");
static_assert(sizeof(((EETile*)0)->mAIValue) == 1, "the AI value is a signed byte");
static_assert(sizeof(GEColor) == 3 * sizeof(float), "a colour is red, green, blue");
static_assert(sizeof(GETransformation) >= 16 * sizeof(float) && offsetof(GETransformation, mMatrix) == 0,
              "a transformation starts with its 4 x 4 matrix");
static_assert(sizeof(std::vector<EEComplexUnit*>) == 3 * sizeof(void*), "a vector is three words");
static_assert(sizeof(U2DPoint<long>) == 2 * sizeof(long), "a tile point is two longs");
static_assert(sizeof(EEEffectHandle) == 4, "an effect handle is its uint32_t");
static_assert(sizeof(EEUnitVectorItem) == sizeof(void*), "a goal queue container is its Rust queue's pointer");

namespace {

void Fail(const char* inWhat)
{
    fprintf(stderr, "EE-WORLD-LAYOUT: %s\n", inWhat);
    abort();
}

}  // namespace

extern "C" void ee_world_layout_fill(EeWorldLayout* outLayout)
{
    // a handle is the first base's address: RTSUnit, RTSPlayer at offset 0 (a tile and its unit nodes have no base)
    if (EERecordBaseOffset<EEUnit, RTSUnit>() != 0 || EERecordBaseOffset<EEComplexUnit, RTSUnit>() != 0
        || EERecordBaseOffset<EEPlayer, RTSPlayer>() != 0)
        Fail("a first base is not at offset 0");
    // the Rust heads (ee_sim world heads.rs): every C++-instantiated record base, as this compiler placed it
    const EeRecordBase theBases[] = {
        EE_RECORD_BASE(EEUnit, EeUnitsRtsUnitFields),
        EE_RECORD_BASE(EEUnit, EeUnitsUnitFields),
        EE_RECORD_BASE(EEComplexUnit, EeUnitsComplexUnitFields),
        EE_RECORD_BASE(EEUnitClass, EeUnitsUnitClassFields),
        EE_RECORD_BASE(EEUnitClass, EeUnitsUnitClassLinks),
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
        EE_RECORD_BASE(EEMap, EeUnitsRtsMapFields),
        EE_RECORD_BASE(EEMap, EeUnitsMapFields),
        EE_RECORD_BASE(EEMap, EeMapObjects),
        EE_RECORD_BASE(EEGameState, EeGameStateFields),
        EE_RECORD_BASE(EEGameOptions, EeAppOptionsFields),
        EE_RECORD_BASE(EEGameOptionsPlayer, EeAppOptionsPlayerFields),
        EE_RECORD_BASE(EEServer, EeServerFields),
    };
    if (!ee_world_record_bases_check(theBases, sizeof(theBases) / sizeof(theBases[0])))
        Fail("a record base is not where its Rust head puts it (EE-RECORD-BASES above)");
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
    theLayout.rts_world_fields = EERecordBaseOffset<EEWorld, EeRtsWorldFields>();
    theLayout.world_fields = EERecordBaseOffset<EEWorld, EeWorldFields>();
    theLayout.complex_location = offsetof(EEComplexUnit, mPhysicalModel) + theLocation;
    theLayout.complex_goal_queues = offsetof(EEComplexUnit, mGoalQueues);
    theLayout.world_game_options = offsetof(EEWorld, mGameOptions);
    theLayout.world_lobby_options = offsetof(EEWorld, mLobbyOptions);
    theLayout.world_voting = offsetof(EEWorld, mVoting);
    theLayout.world_address = (uint64_t)(uintptr_t)&gWorld;
    theLayout.unit_class_table = (uint64_t)(uintptr_t)&gUnitClassTable;
    theLayout.map_tiles = offsetof(EEMap, mTiles);
    theLayout.map_tile_array = offsetof(EEMap, mTileArray);
    theLayout.map_visibility_words = offsetof(EEMap, mVisibilityWords);
    theLayout.map_unit_regions = offsetof(EEMap, mUnitRegions);
    theLayout.tile_stride = sizeof(EETile);
    theLayout.tile_terrain_type = offsetof(EETile, mTerrainType);
    theLayout.tile_units = offsetof(EETile, mUnits);
    theLayout.tile_visibility = offsetof(EETile, mVisibility);
    theLayout.tile_height = offsetof(EETile, mHeight);
    theLayout.tile_ai_value = offsetof(EETile, mAIValue);
    theLayout.unit_node_unit = offsetof(EETUnitList, mUnit);
    theLayout.unit_node_next = offsetof(EETUnitList, mNext);
    theLayout.tech_host = (uint64_t)(uintptr_t)&ee_gamecpp_tech_host;
    theLayout.physics_pointer = (uint64_t)(uintptr_t)&gPhysics;
    theLayout.physics_saved = EERecordBaseOffset<EEPhysics, EeUnitsPhysicsSaved>();
    theLayout.physics_random = offsetof(EEPhysics, mRandom);
    theLayout.physics_inputs = offsetof(EEPhysics, mInputMessagesProcessed);
    theLayout.effect_detail = (uint64_t)(uintptr_t)&gEffectDetail;
    const size_t theModelAt = offsetof(EEComplexUnit, mPhysicalModel);
    theLayout.complex_waypoints = offsetof(EEComplexUnit, mWaypoints);
    theLayout.complex_contacts_head = offsetof(EEComplexUnit, mContacts) + offsetof(UList<EEComplexUnit*>, mHead);
    theLayout.complex_contacts_count = offsetof(EEComplexUnit, mContacts) + offsetof(UList<EEComplexUnit*>, mCount);
    theLayout.contact_node_data = offsetof(UListNode<EEComplexUnit*>, mData);
    theLayout.contact_node_next = offsetof(UListNode<EEComplexUnit*>, mNext);
    theLayout.complex_scale = theModelAt + GEPhysicalModel::ScaleOffset();
    theLayout.complex_frame = theModelAt + GEPhysicalModel::FrameOffset();
    theLayout.class_links = EERecordBaseOffset<EEUnitClass, EeUnitsUnitClassLinks>();
    theLayout.world_units_first = offsetof(EEWorld, mUnits) + offsetof(RTSDummyUnit, mFirst);
    *outLayout = theLayout;
}
