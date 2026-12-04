// Empire Earth.cpp: remaining C++ global construction, unit/action allocation, and container shims.
#include <windows.h>
#include <new>
#include <stdlib.h>
#include <vector>

#include "rust/sim/units.h"
#include "rust/sim/tech.h"
#include "rust/sim/world.h"
#include "rust/game/gamecpp.h"
#include "rust/game/rts.h"
#include "rust/render/ge.h"

#include "lle/LowLevelEngine.h"
#include "lle/GEViewport.h"
#include "lle/GEScreen.h"

#include "ee/EmpireEarth.h"
#include "ee/EEUnit.h"
#include "ee/EEARust.h"
#include "ee/EEDatabaseTables.h"
#include "EEDataTextSpecs.h"

// Layout invariants verified against Rust mirrors.
static_assert(sizeof(GE3DPoint) == sizeof(EeGe3DPoint) && sizeof(GETransformation) == sizeof(EeGeTransformation) && sizeof(GE3DLine) == sizeof(EeGe3DLine) && sizeof(GEQuaternion) == sizeof(EeGeQuaternion), "GE mirrors");
static_assert(sizeof(EEWorldTableEntry) == kEEDTSize_EEWorldTableEntry && sizeof(EeTechTreeRecord) == kEEDTSize_EETechTreeRecord && sizeof(EEUnitClassRecord) == kEEDTSize_EEUnitClassRecord, "EEDT record layouts");
static_assert(sizeof(GEVideoMode) == 5 * sizeof(unsigned long) && sizeof(GE2DPoint) == 2 * sizeof(float) && sizeof(GERectangle) == sizeof(EeGeRectangle), "startup.rs");
static_assert(offsetof(EEARust, mPoint) == sizeof(EEAction) + sizeof(EeScreensGaFields), "game_actions_cpp_host.rs");

extern GEViewport gViewport;

// Remaining C++-constructed globals (C++ class / std::vector / UMemoryPool).
static_assert(sizeof(GEViewport) <= EE_GAME_SIZE_gViewport * EE_GAME_STORAGE_FACTOR && alignof(GEViewport) <= 16, "gViewport");
static_assert(sizeof(std::vector<EEUnitClass*>) <= EE_GAME_SIZE_gUnitClassTable * EE_GAME_STORAGE_FACTOR && alignof(std::vector<EEUnitClass*>) <= 16, "gUnitClassTable");
static const bool gViewportConstructed = (::new (static_cast<void*>(&gViewport)) GEViewport(), atexit([] { gViewport.~GEViewport(); }), true);
static const bool gUnitClassTableConstructed = (::new (static_cast<void*>(&gUnitClassTable)) std::vector<EEUnitClass*>(EEUnitClassCount()), atexit([] { using T = std::vector<EEUnitClass*>; gUnitClassTable.~T(); }), true);
UMemoryPool<EEComplexUnit> EEComplexUnit::sMemoryPool;

// Kept out of line for tools/build.py HARNESS_HOOKS.
bool EEPointUnitOrTile(const GE2DPoint& inPoint, EETile*& outTile, GE3DPoint& outPoint, bool inFlag)
{
    return ee_gamecpp_point_unit_or_tile(&inPoint, (void**)&outTile, &outPoint, inFlag);
}

// Unit classes, units, and pools.
EEUnitClass::EEUnitClass(long inIsComplex, EEUnitClassRecord* inRecord, EEPhysicsModel* inPhysicsModel) : UReferenceCounter(URefKind<EEUnitClass>(EeRefKind::UnitClass)) { ee_units_uc_class(EE_UNITS_UC_DO_CONSTRUCT, this, inRecord, inIsComplex, inPhysicsModel); }
EEUnitClass::~EEUnitClass() { ee_units_uc_call(EE_UNITS_UC_DO_DESTROY, this, NULL, 0, 0, 0, NULL, NULL); }
EEUnitVectorItem::EEUnitVectorItem(EEComplexUnit* inUnit) { this->mGoals = ee_units_gq_new((uint64_t)(uintptr_t)inUnit); }
EEUnitVectorItem::EEUnitVectorItem(const EEUnitVectorItem& inItem) { this->mGoals = ee_units_gq_copy(inItem.mGoals); }
EEUnitVectorItem::~EEUnitVectorItem() { ee_units_gq_free(this->mGoals); }
EEUnitVectorItem& EEUnitVectorItem::operator=(const EEUnitVectorItem& inItem) { ee_units_gq_assign(this->mGoals, inItem.mGoals); return *this; }
EEComplexUnit::EEComplexUnit() : mWaypoints(ee_units_waypoints_new()) { this->mAreaEffects = EeAreaEffectList(); this->mAffectingAreaEffects = EeAreaEffectList(); ee_units_eu_more(EE_UNITS_EUM_DO_CONSTRUCT_COMPLEX, static_cast<EEUnit*>(this), NULL, 0, 0); }
EEComplexUnit::~EEComplexUnit() { ee_units_unit_call(EE_UNITS_VC_FREE_NODE, this, 0, 0, 0, 0); ee_screens_ael_clear(&this->mAffectingAreaEffects); ee_screens_ael_clear(&this->mAreaEffects); ee_units_cu_arrays_free(this); ee_units_waypoints_free(this->mWaypoints); }
EEUnit::EEUnit() { ee_rts_unit_construct(this); ee_units_eu_more(EE_UNITS_EUM_DO_CONSTRUCT, this, NULL, 0, 0); }
EEUnit::~EEUnit() { ee_units_eu_more(EE_UNITS_EUM_DO_DESTROY, this, NULL, 0, 0); this->mObjectKind.mValue = 0; ESVERIFY_AT(this->mIsValid == false, 62); ee_units_store_remove_object((uint64_t)(uintptr_t)this); delete this->mTileNode; }

// Link stubs for EEGraphics.cpp (0 C++ EeGameCpp cases remain).
int64_t EECore9OpB2(EeGameCpp, uintptr_t, const int64_t*, const float*) { return 0; }
int64_t EECore10OpD(EeGameCpp, uintptr_t, const int64_t*, const float*) { return 0; }

// Remaining extern "C" C++ allocation / container shims.
extern "C" void ee_scenariocpp_strings_push_text(void* p, const char* s) { static_cast<std::vector<UWideString>*>(p)->push_back(UWideString(s)); }
extern "C" void ee_units_uc_cpp_research_resize(void* inClass, size_t inSize) { static_cast<EEUnitClass*>(inClass)->mResearchTechnologies.resize(inSize); }
extern "C" void ee_units_uc_cpp_table_assign(size_t inSize) { gUnitClassTable.assign(inSize, NULL); }
extern "C" uint64_t ee_units_uc_cpp_new_class(long inIsComplex, void* inRecord, void* inPM) { return (uint64_t)(uintptr_t)new EEUnitClass(inIsComplex, static_cast<EEUnitClassRecord*>(inRecord), static_cast<EEPhysicsModel*>(inPM)); }
extern "C" uint64_t ee_units_unit_new() { return (uint64_t)(uintptr_t)new EEUnit; }
extern "C" uint64_t ee_units_unit_create(void* inClass, long inX, long inY, void* inPlayer)
{
    EEUnit* u = new EEUnit;
    ee_units_eu_more(EE_UNITS_EUM_DO_INIT_AT, u, inClass, (int64_t)(uint32_t)inX | (int64_t)((uint64_t)(uint32_t)inY << 32), (int64_t)(uintptr_t)inPlayer);
    return (uint64_t)(uintptr_t)u;
}
extern "C" void ee_units_cu_leaked_push(uintptr_t inUnit);
extern "C" int64_t ee_units_cu_cpp_pool(int32_t inOp, void* inUnit, uint64_t inA, int64_t inB, int64_t inC)
{
    EEComplexUnit* u = static_cast<EEComplexUnit*>(inUnit);
    switch (inOp) {
    case EE_UNITS_CU_T_POOL_NEW: return (int64_t)(uintptr_t)(inB != 0 ? new EEComplexUnit : EEComplexUnit::sMemoryPool.New());
    case EE_UNITS_CU_T_NODE_POOL_SET_SIZE: UList<EEComplexUnit*>::sNodePool.SetSize((unsigned long)inB, (unsigned long)inC, 3); return 0;
    case EE_UNITS_CU_T_NODE_POOL_DUMP_STATS: UList<EEComplexUnit*>::sNodePool.DumpStats(false); return 0;
    case EE_UNITS_CU_T_POOL_SET_SIZE: return EEComplexUnit::sMemoryPool.SetSize((unsigned long)inB, (unsigned long)inC, 1);
    case EE_UNITS_CU_T_POOL_DUMP_STATS: EEComplexUnit::sMemoryPool.DumpStats(false); return 0;
    case EE_UNITS_CU_T_POOL_RELEASE: EEComplexUnit::sMemoryPool.Release(); return 0;
    case EE_UNITS_CU_S_LEAKED_GET: { std::vector<EEComplexUnit*> v; EEComplexUnit::sMemoryPool.GetUsed(v); for (EEComplexUnit* p : v) ee_units_cu_leaked_push((uintptr_t)p); return 0; }
    case EE_UNITS_CU_S_POOL_DELETE: EEComplexUnit::sMemoryPool.Delete(u); return 0;
    case EE_UNITS_CU_CONTACT_ADD_HEAD: u->mContacts.AddHead(reinterpret_cast<EEComplexUnit*>((uintptr_t)inA)); return 0;
    case EE_UNITS_CU_CONTACTS_CLEAR: u->mContacts.Clear(); return 0;
    case EE_UNITS_CU_CONTACTS_REMOVE: u->mContacts.Remove(reinterpret_cast<UListNode<EEComplexUnit*>*>((uintptr_t)inA)); return 0;
    case EE_UNITS_CU_RESET_GOAL_QUEUES: u->mGoalQueues.clear(); return 0;
    case EE_UNITS_CU_RESIZE_GOAL_QUEUES: u->mGoalQueues.resize((size_t)inB, EEUnitVectorItem(u)); return 0;
    }
    return 0;
}
extern "C" void ee_units_eu_cpp_delete(void* inUnit) { delete static_cast<EEUnit*>(inUnit); }

// Game action C++ shims (EEARust has std::vector<unsigned long> mPlayers).
extern "C" void* ee_screenscpp_ga_new(uint32_t inKind) { return static_cast<EEAction*>(new EEARust(inKind)); }
extern "C" uintptr_t ee_screenscpp_cbh_reset_players_from(const unsigned long* inPlayers, size_t inCount) { return (uintptr_t) new EEAResetAllPlayerInfo(std::vector<unsigned long>(inPlayers, inPlayers + inCount)); }
