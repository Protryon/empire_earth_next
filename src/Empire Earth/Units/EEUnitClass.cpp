// C:\EEX\Empire Earth\Units\EEUnitClass.cpp: unit class, upgrade, and improvement shims and hosts.
#include <windows.h>
#include <string.h>

#include "lle/LowLevelEngine.h"
#include "lle/GEModel.h"
#include "lle/GEViewport.h"

#include "ee/EEPlayer.h"
#include "ee/EEUnit.h"
#include "ee/EEUnitClassKinds.h"
#include "ee/EEGlobalStorage.h"
#include "ee/EEAEManager.h"
#include "ee/EEWorld.h"
#include "ee/EEMap.h"
#include "ee/EEGraphicObject.h"
#include "ee/EEDatabaseTables.h"
#include "ee/EERules.h"
#include "ee/EECombatFormulas.h"
#include "ee/EECombatGoals.h"
#include "ee/EEGraphicEffect.h"
#include "ee/EEPhysicsModel.h"
#include "rust/data/ffi.h"
#include "ee/EmpireEarth.h"
#include "ee/EEUnitBehavior.h"
#include "ee/EEDbRecords.h"
#include "ee/EEDbObject.h"
#include "ee/EEDatabase.h"
#include "ee/EEUIManager.h"
#include "ee/EEUIFMainGame.h"
#include "ee/EEUIFMGMainGroup.h"
#include "EEDatabase.h"
#include "rust/game/gamecpp.h"
#include "rust/sim/units.h"
#include "rust/sim/world.h"

EE_CONSTRUCT_GLOBAL_AS(std::vector<EEUnitClass*>, gUnitClassTable, gUnitClassTable, (EEUnitClassCount()));

extern GEViewport gViewport;
extern bool& gOrthographicView;

static_assert(sizeof(GE3DPoint) == 3 * sizeof(float), "a GE3DPoint is three floats");

static std::vector<float> sUcChain;
#define UC_LINKS(inClass) static_cast<EeUnitsUnitClassLinks*>(inClass)

template <class T> static T* EEUcObject(uint64_t inHandle) { return reinterpret_cast<T*>(static_cast<uintptr_t>(inHandle)); }

static_assert(offsetof(GEOrientation, mYaw) == 0, "a GEOrientation starts with its yaw");

extern "C" int64_t ee_units_uc_host(int32_t inOp, void* inClass, void* inUnit, uint64_t inA, int64_t inB, int64_t inC,
                                    float (*ioF)[4])
{
    EEUnitClass* theClass = static_cast<EEUnitClass*>(inClass);
    EEComplexUnit* theUnit = static_cast<EEComplexUnit*>(inUnit);
    EEComplexUnit* theOther = EEUcObject<EEComplexUnit>(inA);
    float* f = *ioF;
    switch (inOp) {
    // the constructor's (uc_class.rs; the unit is the class record)
    case EE_UNITS_UC_RESEARCH_RESIZE: theClass->mResearchTechnologies.resize((size_t)inB); return 0;
    case EE_UNITS_UC_RESEARCH_SET: theClass->mResearchTechnologies[(size_t)inB] = static_cast<EEUnitClassRecord*>(inUnit)->mAttributes[inB]; return 0;
    case EE_UNITS_UC_LOS_WARNING:
        ESDebugOut("EEUnitClass::EEUnitClass: unit %s has an LOS of %f.\n", static_cast<EEUnitClassRecord*>(inUnit)->mName, static_cast<EEUnitClassRecord*>(inUnit)->mLineOfSight);
        return 0;
    case EE_UNITS_UC_COPY_SCRIPT_NAME:
        theClass->mAIScriptName.Copy((const char*)static_cast<EEUnitClassRecord*>(inUnit)->mAIScriptName, 0, strlen((const char*)static_cast<EEUnitClassRecord*>(inUnit)->mAIScriptName), 0, true);
        return 0;
    case EE_UNITS_UC_COPY_NAME:
        theClass->mName.Copy((const char*)static_cast<EEUnitClassRecord*>(inUnit)->mName, 0, strlen((const char*)static_cast<EEUnitClassRecord*>(inUnit)->mName), 0, true);
        return 0;
    case EE_UNITS_UC_RECORD_TECH_NODE: return EEObj(gTechTree.Get(static_cast<EEUnitClassRecord*>(inUnit)->mTechnology));
    case EE_UNITS_UC_NUM_RESEARCH: return theClass->GetNumResearchTechnologies();
    case EE_UNITS_UC_RESEARCH_TECH_NODE: return EEObj(gTechTree.Get(theClass->mResearchTechnologies[(size_t)inB]));
    case EE_UNITS_UC_SCRIPT_NAME_LENGTH: return theClass->mAIScriptName.GetLength();
    case EE_UNITS_UC_SET_AI_SCRIPT: theClass->mAIScript = (reinterpret_cast<void*>(static_cast<uintptr_t>(ee_units_script_get((const uint8_t*)(const char*)theClass->mAIScriptName, theClass->mAIScriptName.GetLength())))); return 0;
    // CreateUnitClasses' (uc_class.rs)
    case EE_UNITS_UC_DB_FIND: return ee_gamecpp_db_find_file(gDataPath, kDbObjectsFile, (void**)&(*EEUcObject<FSFileSpec*>(inA) = NULL));   // the file: Rust's cell (uc_scratch_view.rs)
    case EE_UNITS_UC_VERIFY: ESVERIFY_AT(inB != 0, (long)inC); return 0;
    case EE_UNITS_UC_DB_LOAD: return gDatabaseObjects.Load(EEUcObject<FSFileSpec>(inA));
    case EE_UNITS_UC_DB_DELETE: FSDeleteFile(EEUcObject<FSFileSpec>(inA)); return 0;
    case EE_UNITS_UC_DB_COUNT: return gDatabaseObjects.GetCount();
    case EE_UNITS_UC_DB_RECORD: return EEObj(gDatabaseObjects.GetEntry((unsigned long)inB)->mRecord);
    case EE_UNITS_UC_TABLE_ASSIGN: gUnitClassTable.assign((size_t)inB, NULL); return 0;
    case EE_UNITS_UC_NEW_CLASS: return EEObj(new EEUnitClass(inB >= 0, EEUcObject<EEUnitClassRecord>(inA), inB >= 0 ? static_cast<EEPhysicsModel*>(ee_units_pm_model(inB)) : NULL));
    case EE_UNITS_UC_REFERENCE_RELATED: (*ee_units_uc_related_slot(UC_LINKS(EEUcObject<EEUnitClass>(inA)), (int32_t)inB))->Reference(); return 0;
    case EE_UNITS_UC_DB_CLEAR: gDatabaseObjects.Clear(); return 0;
    // Heal's
    // (the handle: Rust's, at inC)
    // ProduceUnit's (uc_produce.rs; inA a class, a goal or a unit)
    case EE_UNITS_UC_POPULATION_LIMIT: return theUnit->GetPlayer()->GetPopulationLimit(0);
    // round 9's bodies (uc_rest.rs: EE_UNITS_UC_R_*)
    case EE_UNITS_UC_R_RTS_TILE_ADD: EEUcObject<EETile>(inA)->mUnits = EEUcObject<EETile>(inA)->AddUnit(EEUcObject<EEUnit>((uint64_t)inB), EEUcObject<EETile>(inA)->mUnits); return 0;
    case EE_UNITS_UC_R_UPGRADE_REAPPLY: ee_units_improvement(EE_UNITS_IMPROVEMENT_DO_REAPPLY, EEUcObject<EEUnitClassUpgrade>(inA)->mImprovement.mLevels, &EEUcObject<EEUnitClassUpgrade>(inA)->mImprovement.mTotalCost, EEImprovementContext{&EEUcObject<EEUnitClassUpgrade>(inA)->mImprovement, EEUcObject<EEUnitClassUpgrade>(inA)->mUnitClass, EEUcObject<EEUnitClassUpgrade>(inA), NULL}, &EEImprovementHost, 0, 0); return 0;
    case EE_UNITS_UC_EFFECT_OWNER: return (uint64_t)(uintptr_t)EEUcObject<EEAreaEffect>(inA)->mUnit;
    case EE_UNITS_UC_EFFECT_COVERS: return EEUcObject<EEAreaEffect>(inA)->Covers((unsigned long)inC, EEUcObject<EEComplexUnit>((uint64_t)inB), GE2DPoint(f[0], f[1]));   // (the owner's player id and x, y: Rust's)
    case EE_UNITS_UC_GATHER_BEHAVIOR: theOther->SetBehavior(EEUnitBehavior::sTable[5]); return 0;
    // RefreshSound's
    case EE_UNITS_UC_IN_VIEW: return theUnit->mPhysicalModel.Intersects(gViewport, gOrthographicView);
    // the creations', launches' and deaths' (uc_create.rs; inA an object, a transformation's address or a player)
    case EE_UNITS_UC_SIMPLE_CREATE: return EEObj(EEUnit::Create(theClass, (long)inB, (long)inC, EEUcObject<EEPlayer>(inA)));
    case EE_UNITS_UC_CHAIN_RESET: sUcChain.clear(); return 0;
    case EE_UNITS_UC_TAG_CHAIN:
        EECombatTagPointChain(theUnit->GetModel()->mTagPoints[theUnit->mAnimation]->GetTagPoint((unsigned long)inC), theUnit->mPhysicalModel.GetFrame(), EEUcObject<EeCombatLaunchIn>((uint64_t)inB)->point, sUcChain, EEUcObject<EeCombatLaunchIn>((uint64_t)inB)->chain);
        return 0;
    case EE_UNITS_UC_CHAIN_DATA: return EEObj(sUcChain.data());
    case EE_UNITS_UC_CHAIN_CAPTURE: EECombatChainCapture((unsigned int)inA, *EEUcObject<EeCombatLaunchIn>((uint64_t)inB), sUcChain, *EEUcObject<EeCombatLaunchOut>((uint64_t)inC)); return 0;
    case EE_UNITS_UC_RESET_GROUP_PANEL: gUIManager->GetMainGameForm()->mMainGroup->Reset(); return 0;
    // the media and lifetime bodies' (uc_media.rs)
    case EE_UNITS_UC_RESEARCH_COUNT: return theClass->mResearchTechnologies.size();
    case EE_UNITS_UC_RESEARCH_NODE: return EEObj(EEUcObject<EETechTree>(inA)->Get(theClass->mResearchTechnologies[(size_t)inB]));
    case EE_UNITS_UC_SET_MEDIA_LOADED: theClass->mIsMediaLoaded = inB != 0; return 0;
    // the ground kinds' bodies' (ee_units ucg_ground.rs, ucg_sea.rs; EE_UNITS_UCG_*: EEUnitClassGround.cpp's until units round 14)
    case EE_UNITS_UCG_TILE_ADD: EEUcObject<EEMapTile>(inA)->mUnits = EEUcObject<EEMapTile>(inA)->AddUnit(EEUcObject<EEUnit>((uint64_t)inB), EEUcObject<EEMapTile>(inA)->mUnits); return 0;
    case EE_UNITS_UCG_WORLD_LINE: memcpy(EEUcObject<GE3DLine>(inA), &::gWorld.mLine, sizeof(GE3DLine)); return 0;
    // the shots' bodies' (ee_units ucs_shots.rs, ucs_impact.rs; EE_UNITS_UCS_*: EEUnitClassShots.cpp's host until units round 14; BombUpdate's blink colour)
    case EE_UNITS_UCS_CAPTURE_IMPACT:
        EECombatCapture(inB != 0 ? EE_COMBAT_TAG('C', 'B', 'W', 'I') : EE_COMBAT_TAG('C', 'B', 'G', 'I'), *EEUcObject<EeCombatImpactIn>(inA), *EEUcObject<EeCombatImpactOut>((uint64_t)inC));
        return 0;
    // the people's bodies' (ee_units ucp_people.rs, ucp_view.rs; EE_UNITS_UCP_*: EEUnitClassPeople.cpp's host until units round 14; the
    // effect handle is Rust's cell, its address in inC; the sound factors 0x446fd8 and 0x446fe4 are 4.0f)
    case EE_UNITS_UCP_REMOVAL_EFFECT: gWorld.GetEffectManager()->CreatePlacedEffect(GE3DPoint(f[0], f[1], f[2]), EEGraphicEffect::Get(EEGetRules().Epoch(theUnit->mPlayer->mTechnologies->mCurrentEpoch).mRemovalEffects[(size_t)inB]), EEUcObject<EEEffectHandle>((uint64_t)inC)); return 0;
    case EE_UNITS_UCP_CAN_CONVERT_CAPTURE: EECombatCapture(EE_COMBAT_TAG('C', 'B', 'C', 'N'), *EEUcObject<EeCombatCanConvertIn>(inA), *EEUcObject<EeCombatCanConvertOut>((uint64_t)inB)); return 0;
    // the transports' bodies' (ee_units ucx_transports.rs, ucx_view.rs; EE_UNITS_UCX_*: EEUnitClassTransports.cpp's host until units round 14)
    // the buildings' bodies' (ee_units ucb_release.rs, ucb_gate.rs, ucb_view.rs; EE_UNITS_UCB_*: EEUnitClassBuildings.cpp's host until units round 14)
    case EE_UNITS_UCB_R_VOLCANO_VERIFY: ESVerify(__FILE__, 261, "EECalamityManager::Instance()->FindCalamityClass(keectVolcano, theVolcanoClass)"); return 0; // the original assert text (provisional names here)
    }
    return 0;
}

// out of line from ee/EEUnit.h (its Rust function headers stay out of it)
EEUnitClass::EEUnitClass(long inIsComplex, EEUnitClassRecord* inRecord, EEPhysicsModel* inPhysicsModel) : UReferenceCounter(URefKind<EEUnitClass>(EeRefKind::UnitClass)) { ee_units_uc_class(EE_UNITS_UC_DO_CONSTRUCT, this, inRecord, inIsComplex, inPhysicsModel); }
EEUnitClass::~EEUnitClass() { ee_units_uc_call(EE_UNITS_UC_DO_DESTROY, this, NULL, 0, 0, 0, NULL, NULL); }
bool EEUnitClass::IsLandBuilding() { return ee_units_uck_dispatch(EE_UNITS_BODY_IS_LAND_BUILDING, this, NULL, 0, 0, 0, NULL) != 0; }




EEComplexUnit* EEUnitClass::GetLastLinked(EEComplexUnit* inUnit) { return (EEComplexUnit*)(uintptr_t)ee_units_uc_rest(EE_UNITS_UC_DO_R_LAST_LINKED, this, NULL, H(inUnit), 0, 0, NULL); }


// ---- the kinds' free functions other lanes call (EEUnitClassPeople, Transports, Air and Buildings.cpp until units
// round 15; their bodies are Rust: ucp_people.rs, uc_rest.rs, uca_air.rs, cls_building.rs, ucb_gate.rs)

// the default epoch media (EERules.cpp EEDefaultEpochMedia) name these rows
static_assert(kSoundLightning == 0x176 && kSoundThunder2 == 0x1ba && kGraphicEffectLightningUnit == 0x15 &&
              kGraphicEffectDustEffect == 0xab && kGraphicEffectDisintegrationAreaEffectIntermediate == 0xec,
              "EERules.cpp's epoch media rows");

// 0x20d571: the faith a conversion by a unit costs: the world table's entry 46, at most the unit's own power
long EEGetConversionCost(EEComplexUnit* inUnit)
{
    return EECombatConversionCost(EeCombatConversionCostIn{(int32_t)gWorldTable.GetLongValue(kWorldConversionFaithCost),
                                                           (int32_t)inUnit->mStats->mPower});
}

// ---- EEUnitClassUpgrade & EEUnitClassImprovement
#if defined(__clang__)
#pragma clang diagnostic ignored "-Winvalid-offsetof"
#endif

static EEDatabaseLock sUnitClassUpgradeLock;

// (the sounds' round robins 0x564460, 0x564464 are Rust's: upgrade_media.rs)

// Creates a player's copy of a unit class's stats, unnamed, with no media or buttons loaded
EEUnitClassUpgrade::EEUnitClassUpgrade(EEUnitClass* inUnitClass)
{
    this->mUnitClass = inUnitClass;
    this->mName = "";
    this->mMediaCount = 0;
    this->mButtonLoadCount = 0;
    this->mIsLoadingMedia = false;
    this->mIsLoadingButtons = false;
    this->mTerrainMask = 0;
    ee_units_uc_rest(EE_UNITS_UC_DO_R_UPGRADE_INIT, NULL, NULL, (uint64_t)(uintptr_t)this, 0, 0, NULL);
}

// port (the groups lane, round 1): the media bodies are Rust (ee_units upgrade_media.rs) over the eight media members
// (mButton .. mSelectionSounds[1], contiguous), the busy flags and the record's counts; each C++ call is one case of
// ee_units_upgrade_host
static_assert(offsetof(EEUnitClassUpgrade, mIsLoadingButtons) == offsetof(EEUnitClassUpgrade, mIsLoadingMedia) + 1,
              "the busy flags are adjacent");

// The C++ the media bodies call (ee_units upgrade_media.rs; EE_UNITS_UPGRADE_OP_*)
extern "C" long ee_units_upgrade_host(int32_t inOp, void* inUpgrade, void* inObject, void* inPlayer)
{
    EEUnitClassUpgrade* theUpgrade = static_cast<EEUnitClassUpgrade*>(inUpgrade);
    switch (inOp) {
    case EE_UNITS_UPGRADE_OP_DATABASE_ENTER: sDatabaseLock.mLock->Enter();
        return 0;
    case EE_UNITS_UPGRADE_OP_DATABASE_LEAVE: sDatabaseLock.mLock->Leave();
        return 0;
    case EE_UNITS_UPGRADE_OP_UPGRADE_ENTER: sUnitClassUpgradeLock.mLock->Enter();
        return 0;
    case EE_UNITS_UPGRADE_OP_UPGRADE_LEAVE: sUnitClassUpgradeLock.mLock->Leave();
        return 0;
    }
    return 0;
}

// out of line from ee/EEUnitClassImprovement.h (its Rust function headers stay out of it)
EEUnitClassImprovement::EEUnitClassImprovement() { ee_units_improvement(EE_UNITS_IMPROVEMENT_DO_RESET, this->mLevels, &this->mTotalCost, NULL, &EEImprovementHost, 0, 0); }

// out of line from ee/EEUnit.h (its Rust function headers stay out of it)
EEUnitClassUpgrade::~EEUnitClassUpgrade() { this->Media(EE_UNITS_UPGRADE_MEDIA_DESTROY, 0, NULL, NULL); }

uint64_t EEUnitClassUpgrade::Media(int32_t inOp, long inArg, EEPlayer* inPlayer, void* inValue)
{
    EeUnitsUpgradeMedia theMedia = {reinterpret_cast<void**>(&this->mButton), const_cast<bool*>(&this->mIsLoadingMedia),
                                    static_cast<EeUnitsUnitClassUpgradeFields*>(this), this, inPlayer};
    return ee_units_upgrade_media(&theMedia, inOp, inArg, inValue);
}

// the upgrade's members the scenario events name (ee_sim scenario event_native.rs; were EEEvent.cpp's statements and
// EEPlayer's class setters): 0 media slot inArg set to inValue, 1 CopyUpgradeLevels(inValue), 2 SetName(*inValue)
extern "C" uint64_t ee_units_upgrade_call(int32_t inOp, void* inUpgrade, long inArg, void* inValue)
{
    EEUnitClassUpgrade* theUpgrade = static_cast<EEUnitClassUpgrade*>(inUpgrade);
    switch (inOp) {
    case 0: return theUpgrade->Media(EE_UNITS_UPGRADE_MEDIA_SET, inArg, NULL, inValue);
    case 1: ee_units_improvement(EE_UNITS_IMPROVEMENT_DO_COPY_LEVELS, theUpgrade->mImprovement.mLevels, &theUpgrade->mImprovement.mTotalCost, EEImprovementContext{&static_cast<EEUnitClassUpgrade*>(inValue)->mImprovement, static_cast<EEUnitClassUpgrade*>(inValue)->mUnitClass, static_cast<EEUnitClassUpgrade*>(inValue), NULL}, &EEImprovementHost, 0, 0);
        return 0;
    case 2: theUpgrade->SetName(*static_cast<const UWideString*>(inValue));
        return 0;
    // player/tech round 13 (were EEPlayer.cpp's host cases; gamecpp player_hosts.rs): 3 Load, 4 Save (inValue: the
    // file, the major and minor versions), 5 new on the class inValue, 6 delete, 7 ChangeLevel(inArg, inValue)
    case 3: return theUpgrade->Load((unsigned long)static_cast<uint64_t*>(inValue)[1], (unsigned long)static_cast<uint64_t*>(inValue)[2], *reinterpret_cast<FSFile*>(static_cast<uint64_t*>(inValue)[0]));
    case 4: return theUpgrade->Save((unsigned long)static_cast<uint64_t*>(inValue)[1], (unsigned long)static_cast<uint64_t*>(inValue)[2], *reinterpret_cast<FSFile*>(static_cast<uint64_t*>(inValue)[0]));
    case 5: return (uint64_t)(uintptr_t)new EEUnitClassUpgrade(static_cast<EEUnitClass*>(inValue));
    case 6: delete theUpgrade;
        return 0;
    case 7: theUpgrade->ChangeLevel(inArg, (long)(intptr_t)inValue);
        return 0;
    case 8: return theUpgrade->Media((int32_t)inArg, inArg == EE_UNITS_UPGRADE_MEDIA_LOAD ? 0x7f : 0, static_cast<EEPlayer*>(inValue), NULL);
    }
    return 0;
}

long EEUnitClassUpgrade::Load(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& inFile) { return ee_units_improvement(EE_UNITS_IMPROVEMENT_DO_UPGRADE_LOAD, this->mImprovement.mLevels, &this->mImprovement.mTotalCost, EEImprovementContext{&this->mImprovement, this->mUnitClass, this, &inFile}, &EEImprovementHost, (uint32_t)inMajorVersion, (uint32_t)inMinorVersion); }
long EEUnitClassUpgrade::Save(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& outFile) { return ee_units_improvement(EE_UNITS_IMPROVEMENT_DO_UPGRADE_SAVE, this->mImprovement.mLevels, &this->mImprovement.mTotalCost, EEImprovementContext{&this->mImprovement, this->mUnitClass, this, &outFile}, &EEImprovementHost, 0, 0); }


// ---- EEUnitClassImprovement.cpp (file name inferred; until units round 15): a unit class's improvement levels
// (EEUnitClassUpgrade::mImprovement), 0x23a5bf..0x23b61a, just before this file's range. Improvement kinds
// (ee/EEImprovementIDs.h): 0 area effect, 1 attack, 2..7 the armours, 8 flight time or power, 9 hit points, 10
// leadership, 11 range, 12 repair, 14 speed, 15 transport. The arithmetic is Rust (ee_units improve.rs, improvement.rs);
// here the names, the shims and the records' host.
// (R5b.4, round 28: the class's and the upgrade's fields are read and written in place, ee_units improve.rs over the
// records; the step factors are the class's improvement table's, read there)

// Returns whether an improvement applies to a unit class: its upgrade flag, or a base stat above 0 (range above 1)

// Raises (inDelta > 0) or lowers an improvement's level and points spent and moves the upgrade's stat as many steps
// (range also moves line of sight, hit points stay at least 1); does nothing without the class's improvement table
void EEUnitClassImprovement::ChangeLevel(EEUnitClass* inUnitClass, EEUnitClassUpgrade* inUpgrade, long inImprovement,
                                      long inDelta)
{
    ee_units_improve_change_level_records(inUnitClass, inUnitClass->mImprovements, inUpgrade, inUpgrade->mUnitClass,
                                          inUpgrade->mUnitClass->mProjectileClass, this->mLevels, &this->mTotalCost,
                                          (int32_t)inImprovement, (int32_t)inDelta);
}

static_assert(sizeof(EEUnitClassImprovement::mLevels) == 0x40, "saved levels: 16 4-byte words on every target");

// The C++ the record's Rust bodies call (ee_units improvement.rs): ChangeLevel on the context's record, the upgrade's
// name, the file's primitives (ee/EEPlayer.h EESavePrimitive)
int32_t EEImprovementHost(void* inContext, int32_t inOp, uint32_t inIndex, EeUnitsPlayerSaveIo* io)
{
    EEImprovementContext& c = *static_cast<EEImprovementContext*>(inContext);
    switch (inOp) {
    case EE_UNITS_IMPROVEMENT_CHANGE_LEVEL: c.mImprovement->ChangeLevel(c.mClass, c.mUpgrade, (long)inIndex, (long)io->i);
        return 0;
    case EE_UNITS_IMPROVEMENT_NAME_LOAD: return c.mUpgrade->mName.Load(*c.mFile);
    case EE_UNITS_IMPROVEMENT_NAME_SAVE: return c.mUpgrade->mName.Save(*c.mFile);
    }
    return ee_units_save_primitive(&(*c.mFile), inOp, io);
}
