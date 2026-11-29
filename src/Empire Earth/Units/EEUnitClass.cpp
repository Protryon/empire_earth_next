// C:\EEX\Empire Earth\Units\EEUnitClass.cpp (__FILE__ 0x2358b1's string). The unit class base: its `$E` globals, the
// ctor 0x22f317 (copies a dbunits record), dtor 0x2305ee and members, the class factory 0x2358b1 (one inline ctor per
// EEUC* subclass), the EEUC* inline dtors and slots emitted with their vtables (0x2362e3..0x23649e), more EEUnitClass
// members and the EEFOFindNewTarget* functors to 0x23a5bf (EEUnitClassImprovement.cpp's range follows: EEUnitClassUpgrade.cpp).
// Range 0x22f272..0x23a5bf. Unit flags: the exe's module set.
#include <windows.h>
#include "lle/LowLevelEngine.h"
#include "ee/EEUCUpgradeTable.h"
#include "EEDataText.h"   // EEDbFindFile: the db tables' text forms
#include "lle/GETerrainMesh.h"
#include "lle/GEModel.h"   // the tag points' model chain (EECombatTagPointChain)
#include "lle/USingleton.h"
#include "lle/SESoundManager.h"
#include "lle/UResourceFile.h"
#include "ee/EEPlayer.h"
#include "ee/EEUnit.h"
#include "ee/EEGlobalStorage.h"
#include "lle/FSPersistent.h"
#include "ee/EEEnvironmentManager.h"
#include "ee/EEUGRust.h"
#include "ee/EEAEManager.h"
#include "ee/RTSWorld.h"
#include "ee/EEWorld.h"
#include "ee/EEMap.h"
#include "ee/EEMiniMap.h"
#include "ee/EEUnitUtilities.h"
#include "ee/EEWheel.h"
#include "ee/EECalamityManager.h"
#include "ee/EECalamityClass.h"
#include "ee/EEUnitSetManager.h"
#include "ee/EEGraphicObject.h"
#include "ee/EESoundObject.h"
#include "ee/EEButtonObject.h"
#include "ee/EEAIContinentManager.h"
#include "lle/U2DSparseArray.h"
#include "ee/EEAIContinent.h"
#include "ee/EEDatabaseTables.h"
#include "ee/EERules.h"
#include "ee/EECombatFormulas.h"
#include "ee/EECombatGoals.h"
#include "ee/EEGraphicEffect.h"
#include "ee/EECivPowersManager.h"
#include "ee/EEGameSound.h"
#include "ee/EEPhysics.h"
#include "ee/EEPhysicsModel.h"
#include "ee/EEAnimal.h"
#include "ee/EmpireEarth.h"
#include "ee/EEUnitBehavior.h"
#include "ee/EEDbObject.h"
#include "ee/EEDatabase.h"
#include "ee/EEUnitClassKinds.h"
#include "ee/EEFOFindNewTargetInMeleeRange.h"
#include "lle/UIForm.h"
#include "lle/UIManager.h"
#include "ee/EEUIManager.h"
#include "ee/EEUIFMainGame.h"
#include "ee/EEUIFMGMainGroup.h"
#include "ee/EEMapDimensions.h"
#include "ee/EEUnitUpdate.h"
#include "ee/EEUnitGoal.h"
#include "ee/EEMedia.h"
#include "EEDatabase.h"
#include "ee/EEStringIDs.h"
#include <string>
#include "rust/game/gamecpp.h"
#include "rust/game/preload_media.h"
#include "rust/game/screens.h"
#include "rust/render/gfx.h"
#include "rust/sim/combat.h"
#include "rust/sim/tech.h"
#include "rust/sim/units.h"
#include "rust/sim/world.h"
#include "rust/game/rts.h"
#include "rust/sim/app.h"

bool EEGetBallisticPitch(EEComplexUnit* inUnit, EEUnitClassUpgrade* inStats, const GE3DPoint* inFrom, const GE3DPoint* inTo, float* outAngle);


// the unit classes by type (0x5636ac in the original: 0x367 entries up to sUnitTypes at 0x564448; ee/EEUnit.h)
// (the original's fixed EEUnitClassCount() slots; now one per unit type, sized by CreateUnitClasses: EEUnitClassCount() empty slots until then)
// (constructed here, its storage EEGlobals.cpp's: ee/EEGlobalStorage.h)
EE_CONSTRUCT_GLOBAL_AS(std::vector<EEUnitClass*>, gUnitClassTable, gUnitClassTable, (EEUnitClassCount()));
// (gSpaceTurretHeight, gSpaceStationHeight: EEGlobals.cpp's)

// 0x564448: the unit types registered in gUnitClassTable (Register 0x236a9c push_backs; the vector right after the
// table, guarded dtor bit 1 of 0x563698: a class static).
EE_CONSTRUCT_GLOBAL_AS(std::vector<unsigned long>, EEUnitClassUnitTypes, EEUnitClass::sUnitTypes, );

// (the effects are contiguous, GetEffects' array: EeUnitsUnitClassLinks, its Rust test)

// (0x630c55 ApplyAreaDamage, 0x630fd2 ApplyHit and the damage of one hit: ee_combat damage.rs since the tenth
// round, over the world host in EECombatGoals.cpp)

// (FireShot and its CBXA record: ee_sim units ucn_noted.rs, inline in ee/EEUnit.h)

// Builds the airport's three runway pieces in its facing direction on levelled ground and links them to it
void EEUnitClass::CreateRunways(EEComplexUnit* inUnit, EEPlayer* inPlayer, bool inIsFoundation)
{
    ee_units_lv_create_runways(EEObj(this), EEObj(inUnit), inPlayer->GetPlayerID(), inIsFoundation);   // cls_level.rs
}

// (FindImpactUnit and its CBQR record: ee_sim units ucn_noted.rs, inline in ee/EEUnit.h)

// (FacesPoint and its CBQR record: ucn_noted.rs, inline in ee/EEUnit.h)

// Plays the class's creation effect on the unit
void EEUnitClass::PlayCreationEffect(EEUnit* inUnit)
{
    if (this->mCreationEffect != NULL)
        gWorld.mEffectManager->CreateUnitEffect(inUnit, this->mCreationEffect, NULL, 0, 0, 0);
}

// The order sUnitTypes is sorted in: the unit names (gResource strings of the classes' +0x260); its operator() is
// emitted out of line among the std::sort COMDATs (0x63a19c) (provisional name)
struct EEUnitClassNameLess {
    bool operator()(long inType1, long inType2) const
    {
        UWideString theName1;
        UWideString theName2;
        gResource->GetString(gUnitClassTable[inType1]->mNameStringID, theName1);
        gResource->GetString(gUnitClassTable[inType2]->mNameStringID, theName2);
        return theName1 < theName2;
    }
};

// The movement bodies' world (ee_units cls_move_host.rs EE_UNITS_CLS_MV_*: the class bodies' host switch passes them
// here, where the path manager's and the screens' headers are); one statement a case (round 8: the compound cases
// split, their choices Rust's)
int64_t EEUnitClassMoveOp(int32_t inOp, EEComplexUnit* inUnit, uint64_t inB, int64_t inC, int64_t inD, EeUnitsClsIo* io)
{
    EEUnitGoal* theGoal = (EEUnitGoal*)(uintptr_t)inB;
    EEComplexUnit* theOther = (EEComplexUnit*)(uintptr_t)inB;
    GE3DPoint& p = *reinterpret_cast<GE3DPoint*>(io->p);
    switch (inOp) {
    case EE_UNITS_CLS_MV_CLOSEST_TILE: return EEObj(::gWorld.mMap->GetClosestTile(&p, &static_cast<long*>(io->list)[0], &static_cast<long*>(io->list)[1]));
    case EE_UNITS_CLS_MV_PURSUER: return EEObj(EEGetPursuerOf(inUnit));
    case EE_UNITS_CLS_MV_MAX_VELOCITY: io->p[0] = inC != 0 ? inUnit->GetMaxAngularVelocity() : inUnit->GetMaxVelocity(); return 0;
    case EE_UNITS_CLS_MV_DEREFERENCE_LAST_ATTACKER: inUnit->mLastAttacker->Dereference(); return 0;
    case EE_UNITS_CLS_MV_GOAL_LOCATION: theGoal->GetGoalLocation(p); return 0;
    case EE_UNITS_CLS_MV_GOAL_DESTINATION: theGoal->GetDestination(inUnit, p); return 0;
    case EE_UNITS_CLS_MV_AUTO_WAYPOINT: return theGoal->GetIsAutoWaypoint();
    case EE_UNITS_CLS_MV_GROUP_PATH_STATE: return (unsigned char)(theGoal->Location().group_path_state);
    case EE_UNITS_CLS_MV_GATHER_GOAL: return EEObj(EEGatherGoalCast(theGoal));
    case EE_UNITS_CLS_MV_GATHER_RESOURCE: return EEObj(static_cast<EEUGRust*>(theGoal)->GetGatherResource());
    case EE_UNITS_CLS_MV_SIDESTEP: return (unsigned long)(theGoal->Attack().sidestep);
    case EE_UNITS_CLS_MV_ATTACK_TARGET: return EEObj(theGoal->GetAttackTarget()->GetComplexUnit());
    case EE_UNITS_CLS_MV_MELEE_RETARGET: {
        EETileCoordinate theTile = inUnit->GetTile();
        EEFOFindNewTargetInMeleeRange theScreen(inUnit, theOther);
        return EEFindNewTarget(&theScreen, (EEUnitGoal*)(uintptr_t)inC, inUnit, &theTile, 1,
                               theOther != NULL ? theOther->mUnitClass->mIsWall : false, 1);
    }
    // the waypoints' operations: Rust (cls_host.rs waypoint_op)
    case EE_UNITS_CLS_MV_DISTANCE_3D: io->f = inUnit->DistanceSquared3D(p); return 0;
    case EE_UNITS_CLS_MV_BOUNDED: inUnit->mBoundedPathTiles.clear(); return 0;
    case EE_UNITS_CLS_MV_PUSH_BOUNDED: inUnit->mBoundedPathTiles.push_back(U2DPoint<long>((long)io->a, (long)io->b)); return 0;
    case EE_UNITS_CLS_MV_CONTACT_DIFFERS: return inUnit->mInitialContactLocation != p;
    case EE_UNITS_CLS_MV_INITIAL_CONTACT: inUnit->mInitialContactLocation = p; return 0;
    // PathToGoal's request: Rust (cls_move_host.rs) but the player's virtual
    case EE_UNITS_CLS_MV_AVOIDS_ENEMIES: return inUnit->mPlayer->AvoidsEnemies(inUnit);
    // the carrier inUnit's tag point inC at the plane's frame (cls_carrier.rs)
    case EE_UNITS_CLS_CR_TAG_LIST: return EEObj(inUnit->GetModel()->mTagPoints[inUnit->mAnimation]);
    case EE_UNITS_CLS_CR_TAG_COUNT: return ((EETagPointList*)(uintptr_t)inB)->mPoints.size();
    case EE_UNITS_CLS_CR_TAG: ((EETagPointList*)(uintptr_t)inD)->mPoints[(size_t)inC]->GetPoint(theOther->mPhysicalModel.GetFrame(), *static_cast<GETransformation*>(io->list), p); return 0;
    case EE_UNITS_CLS_CR_SET_ORIENTATION: inUnit->mOrientation = GEOrientation(io->p[0], io->p[1], io->p[2]); return 0;
    case EE_UNITS_CLS_CR_SET_SCALE: inUnit->mPhysicalModel.SetScale(io->f); return 0;
    case EE_UNITS_CLS_CR_HAS_LOCATION: return EEGoalHasLocation(theGoal);
    case EE_UNITS_CLS_CR_DECK_GOAL: return EEObj(EEUGRust::NewLocation(&p, false, true, false, 0.0f, false, false));
    case EE_UNITS_CLS_CR_SET_LOCATION_POINT: ee_units_goal_set_location_point_any(theGoal->Base(), p.GetX(), p.GetY(), p.GetZ()); return 0;
    case EE_UNITS_CLS_CR_LOCATION_GOAL_POINT: p = EEUnitGoal::PointOf(ee_units_goal_location_point_any(inUnit->GetGoal()->Base())); return 0;
    case EE_UNITS_CLS_CR_HEIGHT_AT: io->f = ((EEUnitClass*)(uintptr_t)inB)->GetHeightAt(inUnit, p); return 0;
    // the ground levelling's (cls_level.rs): the mesh and the tile are the handle a
    case EE_UNITS_CLS_LV_MESH_Z: io->f = ((GETerrainMesh*)(uintptr_t)inUnit)->GetZ((unsigned long)inC, (unsigned long)inD); return 0;
    case EE_UNITS_CLS_LV_SET_MESH_Z: ((GETerrainMesh*)(uintptr_t)inUnit)->SetZ((unsigned long)inC, (unsigned long)inD, io->f); return 0;
    case EE_UNITS_CLS_LV_MAP_MESH: return EEObj(&::gWorld.mMap->mTerrainMesh);
    case EE_UNITS_CLS_LV_CREATE_UNIT: return EEObj(((EEUnitClass*)(uintptr_t)inB)->CreateUnit((long)inC, (long)inD, (long)io->a, io->b != 0, inUnit)->mComplexUnit);
    case EE_UNITS_CLS_LV_SET_FACING: inUnit->SetFacing((unsigned long)inC); return 0;
    case EE_UNITS_CLS_LV_CAMERA_OFF: gCameraFollowing = false; return 0;
    // the status ticks' (cls_status.rs)
    case EE_UNITS_CLS_ST_MINI_MAP: ee_gamecpp_minimap_move_unit(gMiniMap, inUnit, inUnit->GetTileX(), inUnit->GetTileY(), -10000, -10000); return 0;
    case EE_UNITS_CLS_ST_MINI_MAP_SHOW: ee_gamecpp_minimap_move_unit(gMiniMap, inUnit, -10000, -10000, inUnit->GetTileX(), inUnit->GetTileY()); return 0;
    case EE_UNITS_CLS_ST_AREA_CLOAK: ee_screens_ael_apply_modifiers(&inUnit->mAffectingAreaEffects, 3, &static_cast<long*>(io->list)[0], &static_cast<long*>(io->list)[1], inUnit); return 0;
    case EE_UNITS_CLS_ST_CAMOUFLAGE_TIMING: io->f = gWorldTable.GetFloatValue(kWorldCamouflageTiming); return 0;
    // round 9 (cls_host.rs EE_UNITS_CLS_R_*: the class bodies' compound reads split; b the object)
    case EE_UNITS_CLS_R_TILE_LOCATION: ::gWorld.mMap->GetTileLocation((long)inC, (long)inD, p); return 0;
    case EE_UNITS_CLS_R_LOAD_GOAL: return EEObj(EELoadTransportGoalCast(inUnit->GetGoal()));
    case EE_UNITS_CLS_R_LOAD_GOAL_TILE: return (int64_t)(uint32_t)static_cast<EEUGRust*>(theGoal)->GetLoadUnitTile().mX | ((int64_t)(uint32_t)static_cast<EEUGRust*>(theGoal)->GetLoadUnitTile().mY << 32);
    case EE_UNITS_CLS_R_ATTACK_GOAL: return EEObj(EEAttackUnitCast(inUnit->GetGoal()));
    case EE_UNITS_CLS_R_ATTACK_TARGET_OF: return EEObj(static_cast<EEUGRust*>(theGoal)->GetAttackTarget());
    case EE_UNITS_CLS_R_HULL_CENTER: return (int64_t)(uint32_t)((EEAIContinent*)(uintptr_t)inB)->GetHullCenter().mX | ((int64_t)(uint32_t)((EEAIContinent*)(uintptr_t)inB)->GetHullCenter().mY << 32);
    case EE_UNITS_CLS_R_GROUND_TARGET: p = static_cast<EEUGRust*>(theGoal)->GetGroundTarget(); return 0;
    case EE_UNITS_CLS_R_PATROL_TARGET: return EEObj(static_cast<EEUGRust*>(theGoal)->GetPatrolTarget());
    case EE_UNITS_CLS_R_EXPLORE_CENTER: static_cast<EEUGRust*>(theGoal)->GetExploreTileCenter(p); return 0;
    case EE_UNITS_CLS_MV_FLEE_GOAL: ee_units_unit_set_goal((uint64_t)(uintptr_t)inUnit, (uint64_t)(uintptr_t)(EEUGRust::NewLocation(GE2DPoint(io->p[0], io->p[1]), true, true, false, 0.0f, false, 0)), inC != 0, (int32_t)0); return 0;
    }
    return 0;
}

// Creates a target screen that accepts units closer to the attacker than its current target
EEFOFindNewTargetInMeleeRange::EEFOFindNewTargetInMeleeRange(EEComplexUnit* inUnit, EEUnit* inTarget)
    : mUnit(inUnit), mTarget(inTarget)
{
    this->mRange = EECombatHitDistanceSquared(inUnit, inTarget, -10000.0f, -10000.0f);
}

// Returns whether a candidate is alive and closer to the attacker than its current target (units round 12: Rust,
// combat/screen.rs ee_units_melee_screen, with its CBFS capture record)
bool EEFOFindNewTargetInMeleeRange::Virtual04(EEComplexUnit* inUnit) { return ee_units_melee_screen(EECombatObj(this->mUnit), EECombatObj(inUnit), (int32_t)inUnit->mHitPoints, this->mRange); }

bool EEFOFindNewTargetInMeleeRange::Virtual08(EEComplexUnit* inUnit) { return ee_units_melee_screen(EECombatObj(this->mUnit), EECombatObj(inUnit), (int32_t)inUnit->mHitPoints, this->mRange); }

// (Attacked and its CBXA record: ucn_noted.rs, inline in ee/EEUnit.h)


extern GEViewport gViewport;
extern bool& gOrthographicView;

// ProduceUnit's tile line (EE_UNITS_UC_LINE_RESET, EE_UNITS_UC_TILE_LINE and its reads)
static std::vector<EETileCoordinate> sUcLine;
static std::vector<EETileCoordinate> sUcTiles9;   // GetContainerContinent's tiles (a local of the original)

// the goal points uc_produce.rs hands in place (three floats)
static_assert(sizeof(GE3DPoint) == 3 * sizeof(float), "a GE3DPoint is three floats");

// the launches' scratch (uc_create.rs): the launch chain (the other scratch values are Rust's: uc_scratch_view.rs)
static std::vector<float> sUcChain;
// the related classes by uc_media.rs's index (the dtor's order)
// (the related classes' and effects' members and the record's ids in the constructor's order: Rust's,
// ee_sim world unit_class_fields.rs effect_slot, related_slot, record_effect, record_related)
#define UC_LINKS(inClass) static_cast<EeUnitsUnitClassLinks*>(inClass)

template <class T> static T* EEUcObject(uint64_t inHandle) { return reinterpret_cast<T*>(static_cast<uintptr_t>(inHandle)); }

// the constructor's effects: the record's ids and the class's members, in the original's order (uc_class.rs)
// the gate bodies' vectors (ucb_gate.rs: one per local of the originals) and EEFindGateWall's direction
static std::vector<EEUnit*> sUcbUnits[8];
static std::vector<U2DPoint<long> > sUcbTiles[3];

// ReleaseUnit's yaw is the orientation's first float
static_assert(offsetof(GEOrientation, mYaw) == 0, "a GEOrientation starts with its yaw");
// EESortUnique: std::sort then unique (the gates' tile lists)
template <class V, class L, class E> void EESortUnique(V& ioValues, L inLess, E inEqual)
{
    std::sort(ioValues.begin(), ioValues.end(), inLess);
    ioValues.erase(std::unique(ioValues.begin(), ioValues.end(), inEqual), ioValues.end());
}
bool EEDoesWallGateFitOnUnit(EEComplexUnit* inUnit, long inSide, long inUnitType, std::vector<EEUnit*>& outUnits);   // EEUnitClassBuildings.cpp
// the Bundeswehr power (ucp_people.rs: GET_BUNDESWEHR, then POWER_IS_PREREQUISITE)
static EECivPower sUcpPower;

// The C++ of EEUnitClass's Rust bodies (ee_units uc_body.rs; EE_UNITS_UC_*): one statement of the original bodies
// each, in their order; inClass the class the body runs on, inUnit its unit, inA an object, inB and inC values, ioF
// floats in and out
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
    case EE_UNITS_UC_SET_BUTTON: theClass->mButton = EEButtonObject::Get(static_cast<EEUnitClassRecord*>(inUnit)->mButton); return 0;
    case EE_UNITS_UC_SET_MODEL: theClass->mModel = (EEModel*)EEMedia::Get(static_cast<EEUnitClassRecord*>(inUnit)->mGraphic); return 0;
    case EE_UNITS_UC_SET_CREATION_SOUND: theClass->mCreationSound = EESoundObject::Get(static_cast<EEUnitClassRecord*>(inUnit)->mCreationSound); return 0;
    case EE_UNITS_UC_SET_ACKNOWLEDGE_SOUND:
        theClass->mAcknowledgeSounds[inB] = EESoundObject::Get(inB == 0 ? static_cast<EEUnitClassRecord*>(inUnit)->mAcknowledgeSound1 : static_cast<EEUnitClassRecord*>(inUnit)->mAcknowledgeSound2);
        return 0;
    case EE_UNITS_UC_SET_SELECTION_SOUND:
        theClass->mSelectionSounds[inB] = EESoundObject::Get(inB == 0 ? static_cast<EEUnitClassRecord*>(inUnit)->mSelectionSound1 : static_cast<EEUnitClassRecord*>(inUnit)->mSelectionSound2);
        return 0;
    case EE_UNITS_UC_SET_DEATH_SOUND: theClass->mDeathSound = EESoundObject::Get(static_cast<EEUnitClassRecord*>(inUnit)->mDeathSound); return 0;
    case EE_UNITS_UC_LOS_WARNING:
        ESDebugOut("EEUnitClass::EEUnitClass: unit %s has an LOS of %f.\n", static_cast<EEUnitClassRecord*>(inUnit)->mName, static_cast<EEUnitClassRecord*>(inUnit)->mLineOfSight);
        return 0;
    case EE_UNITS_UC_COPY_SCRIPT_NAME:
        theClass->mAIScriptName.Copy((const char*)static_cast<EEUnitClassRecord*>(inUnit)->mAIScriptName, 0, strlen((const char*)static_cast<EEUnitClassRecord*>(inUnit)->mAIScriptName), 0, true);
        return 0;
    case EE_UNITS_UC_COPY_NAME:
        theClass->mName.Copy((const char*)static_cast<EEUnitClassRecord*>(inUnit)->mName, 0, strlen((const char*)static_cast<EEUnitClassRecord*>(inUnit)->mName), 0, true);
        return 0;
    case EE_UNITS_UC_FIND_ANIMAL: return EEObj(EEAnimal::Find(static_cast<EEUnitClassRecord*>(inUnit)->mUnitType));
    case EE_UNITS_UC_ANIMAL_ID: return EEUcObject<EEAnimal>(inA)->mAnimalID;
    case EE_UNITS_UC_RECORD_TECH_NODE: return EEObj(gTechTree.Get(static_cast<EEUnitClassRecord*>(inUnit)->mTechnology));
    case EE_UNITS_UC_NUM_RESEARCH: return theClass->GetNumResearchTechnologies();
    case EE_UNITS_UC_RESEARCH_TECH_NODE: return EEObj(gTechTree.Get(theClass->mResearchTechnologies[(size_t)inB]));
    case EE_UNITS_UC_RECORD_EFFECT: return EEObj(EEGraphicEffect::Get(ee_units_uc_record_effect(static_cast<EEUnitClassRecord*>(inUnit), (int32_t)inB)));
    case EE_UNITS_UC_EFFECT_REFERENCE: EEUcObject<EEGraphicEffect>(inA)->Reference(); return 0;
    case EE_UNITS_UC_SCRIPT_NAME_LENGTH: return theClass->mAIScriptName.GetLength();
    case EE_UNITS_UC_SET_AI_SCRIPT: theClass->mAIScript = (reinterpret_cast<void*>(static_cast<uintptr_t>(ee_units_script_get((const uint8_t*)(const char*)theClass->mAIScriptName, theClass->mAIScriptName.GetLength())))); return 0;
    // CreateUnitClasses' (uc_class.rs)
    case EE_UNITS_UC_DB_FIND: return EEDbFindFile(gDataPath, kDbObjectsFile, *EEUcObject<FSFileSpec*>(inA) = NULL);   // the file: Rust's cell (uc_scratch_view.rs)
    case EE_UNITS_UC_VERIFY: ESVERIFY_AT(inB != 0, (long)inC); return 0;
    case EE_UNITS_UC_DB_LOAD: return gDatabaseObjects.Load(EEUcObject<FSFileSpec>(inA));
    case EE_UNITS_UC_DB_DELETE: delete EEUcObject<FSFileSpec>(inA); return 0;
    case EE_UNITS_UC_DB_COUNT: return gDatabaseObjects.GetCount();
    case EE_UNITS_UC_DB_RECORD: return EEObj(gDatabaseObjects.GetEntry((unsigned long)inB)->mRecord);
    case EE_UNITS_UC_TABLE_ASSIGN: gUnitClassTable.assign((size_t)inB, NULL); return 0;
    case EE_UNITS_UC_NEW_CLASS: return EEObj(new EEUnitClass(inB >= 0, EEUcObject<EEUnitClassRecord>(inA), inB >= 0 ? gPhysicsModels[inB] : NULL));
    case EE_UNITS_UC_REFERENCE_RELATED: (*ee_units_uc_related_slot(UC_LINKS(EEUcObject<EEUnitClass>(inA)), (int32_t)inB))->Reference(); return 0;
    case EE_UNITS_UC_SET_IS_WALL: EEUcObject<EEUnitClass>(inA)->mIsWall = gUnitSetManager.Contains(EEUcObject<EEUnitClass>(inA)->mUnitType, 9); return 0;
    case EE_UNITS_UC_SET_IS_CYBER: EEUcObject<EEUnitClass>(inA)->mIsCyber = gUnitSetManager.Contains(EEUcObject<EEUnitClass>(inA)->mUnitType, 0x38); return 0;
    case EE_UNITS_UC_SET_IS_HORSE: EEUcObject<EEUnitClass>(inA)->mIsHorse = gUnitSetManager.Contains(EEUcObject<EEUnitClass>(inA)->mUnitType, 0x6e); return 0;
    case EE_UNITS_UC_SET_IS_HUMAN: EEUcObject<EEUnitClass>(inA)->mIsHuman = gUnitSetManager.Contains(EEUcObject<EEUnitClass>(inA)->mUnitType, 0x71); return 0;
    case EE_UNITS_UC_SET_IS_MEDIC: EEUcObject<EEUnitClass>(inA)->mIsMedic = gUnitSetManager.Contains(EEUcObject<EEUnitClass>(inA)->mUnitType, 0x81); return 0;
    case EE_UNITS_UC_SET_IS_FLARE: EEUcObject<EEUnitClass>(inA)->mIsFlare = gUnitSetManager.Contains(EEUcObject<EEUnitClass>(inA)->mUnitType, 0x8a); return 0;
    case EE_UNITS_UC_SET_IS_BOOBY_TRAP: EEUcObject<EEUnitClass>(inA)->mIsBoobyTrap = gUnitSetManager.Contains(EEUcObject<EEUnitClass>(inA)->mUnitType, 0x97); return 0;
    case EE_UNITS_UC_SET_IS_PARATROOPER_BOMBER: EEUcObject<EEUnitClass>(inA)->mIsParatrooperBomber = gUnitSetManager.Contains(EEUcObject<EEUnitClass>(inA)->mUnitType, 0x96); return 0;
    case EE_UNITS_UC_SET_SKIPS_LINE_OF_FIRE: EEUcObject<EEUnitClass>(inA)->mSkipsLineOfFireCheck = gUnitSetManager.Contains(EEUcObject<EEUnitClass>(inA)->mUnitType, 0x86); return 0;
    case EE_UNITS_UC_SET_LAND_BUILDING_CLASS: EEUcObject<EEUnitClass>(inA)->mIsLandBuildingClass = EEUcObject<EEUnitClass>(inA)->IsLandBuilding(); return 0;
    case EE_UNITS_UC_DB_CLEAR: gDatabaseObjects.Clear(); return 0;
    case EE_UNITS_UC_SORT_TYPES: std::sort(EEUnitClass::sUnitTypes.begin(), EEUnitClass::sUnitTypes.end(), EEUnitClassNameLess()); return 0;
    // Heal's
    case EE_UNITS_UC_HEAL_GOAL: return (uint64_t)(uintptr_t)EEHealGoalCast(theUnit->GetGoal());
    case EE_UNITS_UC_HEAL_IN_RANGE: return EECombatHealInRange(theUnit, EEUcObject<EEUGRust>(inA)->GetHealTarget());
    case EE_UNITS_UC_EFFECT_KIND: return static_cast<unsigned long>(EEUcObject<EEGraphicEffect>(inA)->mKind);
    // (the handle: Rust's, at inC)
    case EE_UNITS_UC_HEAL_BETWEEN: return ::gWorld.GetEffectManager()->CreateEffectBetweenUnits(theUnit, EEUcObject<EEUGRust>((uint64_t)inB)->GetHealTarget(), EEUcObject<EEGraphicEffect>(inA), EEUcObject<EEEffectHandle>((uint64_t)inC)) != 0;
    case EE_UNITS_UC_HEAL_ON_TARGET: return ::gWorld.GetEffectManager()->CreateUnitEffect(EEUcObject<EEUGRust>((uint64_t)inB)->GetHealTarget(), EEUcObject<EEGraphicEffect>(inA), EEUcObject<EEEffectHandle>((uint64_t)inC), false, 0, 0) != 0;
    // ProduceUnit's (uc_produce.rs; inA a class, a goal or a unit)
    case EE_UNITS_UC_EXTRA_POPULATION: return theUnit->GetPlayer()->GetExtraPopulation((long)inB);
    case EE_UNITS_UC_POPULATION_LIMIT: return theUnit->GetPlayer()->GetPopulationLimit(0);
    case EE_UNITS_UC_TOTAL_POPULATION: return (long)ee_units_player_econ(EEPlayerRefs(theUnit->GetPlayer()), EE_UNITS_ECON_TOTAL_POPULATION, NULL, true, false, 0, 0, 0, 0.0f, NULL);
    case EE_UNITS_UC_CLASS_IS_AIRCRAFT: return EEUcObject<EEUnitClass>(inA)->IsAircraft();
    case EE_UNITS_UC_IS_HUMAN: return theUnit->GetPlayer()->IsHuman();
    case EE_UNITS_UC_QUEUED_GOAL: return (uint64_t)(uintptr_t)theUnit->GetQueuedGoal((unsigned long)inB);
    // round 9's bodies (uc_rest.rs: EE_UNITS_UC_R_*)
    case EE_UNITS_UC_R_GATHER_RESOURCE: return EEObj(static_cast<EEUGRust*>(EEUcObject<EEUnitGoal>(inA))->GetGatherResource());
    case EE_UNITS_UC_R_CAN_GET_TO_UNIT: return gContinentManager.CanGetToUnit(EEUcObject<EEUnit>(inA), theUnit);
    case EE_UNITS_UC_R_FIND_RESOURCE_OF_KIND: return EEObj(theClass->FindResourceOfKind(theUnit, EEUcObject<EEUnit>(inA), EEUcObject<EEUnit>((uint64_t)inB), (long)(int32_t)UFloatBits(f[0]), (unsigned long)UFloatBits(f[1]), EEUcObject<std::vector<EEUnit*> >((uint64_t)inC), true));
    case EE_UNITS_UC_R_FIND_DROP_LOCATION: EECombatFindDropLocation(theUnit, NULL, *reinterpret_cast<GE3DPoint*>(f)); return 0;
    case EE_UNITS_UC_R_GOAL_DESTINATION: EEUcObject<EEUnitGoal>(inA)->GetDestination(theUnit, *reinterpret_cast<GE3DPoint*>(f)); return 0;
    case EE_UNITS_UC_R_PRIEST_DESTINATION: EEGetHelicopterPriestDestination(theUnit, *reinterpret_cast<GE3DPoint*>(f)); return 0;
    case EE_UNITS_UC_R_HEIGHT_AT: f[0] = theClass->GetHeightAt(theUnit, GE3DPoint(f[0], f[1], f[2])); return 0;
    case EE_UNITS_UC_R_SET_HEIGHT: theUnit->SetHeight(f[0]); return 0;
    case EE_UNITS_UC_R_ELEVATION_LAUNCHER: return EEGetRules().mCombat.IsElevationLauncher((long)inB);
    case EE_UNITS_UC_R_ELEVATION_ATTACKER: return EEGetRules().mCombat.IsElevationAttacker((long)inB);
    case EE_UNITS_UC_R_ELEVATION_TARGET: return EEGetRules().mCombat.IsElevationTarget((long)inB);
    case EE_UNITS_UC_R_WORLD_FLOAT: f[0] = gWorldTable.GetFloatValue((EEWorldConstant)inB); return 0;
    case EE_UNITS_UC_R_ELEVATION: f[0] = ee_combat_elevation_captured(&(*EEUcObject<EeCombatElevationIn>(inA))); return 0;
    case EE_UNITS_UC_R_SOUND_VOLUME: f[0] = EEUcObject<EESoundObject>(inA)->mVolume; return 0;
    case EE_UNITS_UC_R_COMPUTE_SOUND: EEComputeSoundParameters(f[3], GE3DPoint(f[0], f[1], f[2]), f[0], f[1], f[2], 4.0f); return 0;   // 0x447ac4 (Virtual2C)
    case EE_UNITS_UC_R_IS_SEEN: return EEIsSeen(EEUcObject<EEUnit>(inA));
    case EE_UNITS_UC_R_DOPPLER_PITCH: EEGetDopplerPitch(EEUcObject<EEUnit>(inA), EEUcObject<EESoundObject>((uint64_t)inB), &f[0], &f[1], &f[2]); return 0;
    case EE_UNITS_UC_R_LOAD_INDICATOR: EEGraphicEffect::Get(kGraphicEffectPriestConversionIndiator)->Load(false); return 0;
    case EE_UNITS_UC_R_UNLOAD_INDICATOR: EEGraphicEffect::Get(kGraphicEffectPriestConversionIndiator)->Unload(); return 0;
    case EE_UNITS_UC_R_ORBITAL_UPDATE: ee_gfx_orbital_update(&theUnit->mOrbitals[inB]->mAngle, theUnit->mOrbitals[inB]->mSpeed, gPhysics->GetTickSeconds()); return 0;
    case EE_UNITS_UC_R_RTS_TILE_ADD: EEUcObject<RTSTile>(inA)->mUnits = EEUcObject<RTSTile>(inA)->AddUnit(EEUcObject<EEUnit>((uint64_t)inB), EEUcObject<RTSTile>(inA)->mUnits); return 0;
    case EE_UNITS_UC_R_RTS_TILE_REMOVE: EEUcObject<RTSTile>(inA)->RemoveUnit(EEUcObject<EEUnit>((uint64_t)inB)); return 0;
    case EE_UNITS_UC_R_CLASS_REFERENCE: EEUcObject<EEUnitClass>(inA)->Reference(); return 0;
    case EE_UNITS_UC_R_CLASS_DEREFERENCE: EEUcObject<EEUnitClass>(inA)->Dereference(); return 0;
    case EE_UNITS_UC_R_TABLE_SET: gUnitClassTable[(size_t)inB] = EEUcObject<EEUnitClass>(inA); return 0;
    case EE_UNITS_UC_R_TYPES_PUSH: EEUnitClass::sUnitTypes.push_back((unsigned long)inB); return 0;
    case EE_UNITS_UC_R_SET_GONE_TIME: theClass->mLastUnitGoneTime = TMGetTime(); return 0;
    case EE_UNITS_UC_R_GROUP_INVERSE_VELOCITY: f[0] = EEUcObject<EEActiveGroup>(inA)->GetInverseMaxVelocity(theUnit); return 0;
    case EE_UNITS_UC_R_CAN_HEAL: return EECanHeal(theUnit, theOther);
    case EE_UNITS_UC_R_CONTINENT_OF: return EEObj(gContinentManager.GetContinentAt(theOther));
    case EE_UNITS_UC_R_TILES_CLEAR: sUcTiles9.clear(); return 0;
    case EE_UNITS_UC_R_SURROUNDING_TILES: theClass->GetSurroundingTiles(theUnit, sUcTiles9, 1, false); return 0;
    case EE_UNITS_UC_R_TILES_SIZE: return sUcTiles9.size();
    case EE_UNITS_UC_R_CONTINENT_AT_TILE: return EEObj(gContinentManager.GetContinentAt(sUcTiles9[(size_t)inB].GetX(), sUcTiles9[(size_t)inB].GetY()));
    case EE_UNITS_UC_R_MAP_TILE_AT_TILE: return EEObj(gWorld.mMap->GetTileAtLocation(sUcTiles9[(size_t)inB]));
    case EE_UNITS_UC_R_CONTINENT_IS_LAND: return EEUcObject<EEAIContinent>(inA)->GetCategory() == kContinentCategoryLand;
    case EE_UNITS_UC_R_EDGE_TILE: return ::gWorld.mMap->IsEdgeTile((long)inB, (long)inC);
    case EE_UNITS_UC_R_VEC_TILES_SIZE: return EEUcObject<std::vector<EETileCoordinate> >(inA)->size();
    case EE_UNITS_UC_R_VEC_TILES_CLEAR: EEUcObject<std::vector<EETileCoordinate> >(inA)->clear(); return 0;
    case EE_UNITS_UC_R_UPGRADE_BUTTON: EEUcObject<EEUnitClassUpgrade>(inA)->mButton = EEUcObject<EEUnitClassUpgrade>(inA)->mUnitClass->mButton; return 0;
    case EE_UNITS_UC_R_UPGRADE_MODEL: EEUcObject<EEUnitClassUpgrade>(inA)->SetModel(EEUcObject<EEUnitClassUpgrade>(inA)->mUnitClass->mModel); return 0;
    case EE_UNITS_UC_R_UPGRADE_ACKNOWLEDGE: EEUcObject<EEUnitClassUpgrade>(inA)->SetAcknowledgeSound(EEUcObject<EEUnitClassUpgrade>(inA)->mUnitClass->mAcknowledgeSounds[inB], (long)inB); return 0;
    case EE_UNITS_UC_R_UPGRADE_CREATION: EEUcObject<EEUnitClassUpgrade>(inA)->SetCreationSound(EEUcObject<EEUnitClassUpgrade>(inA)->mUnitClass->mCreationSound); return 0;
    case EE_UNITS_UC_R_UPGRADE_DEATH: EEUcObject<EEUnitClassUpgrade>(inA)->SetDeathSound(EEUcObject<EEUnitClassUpgrade>(inA)->mUnitClass->mDeathSound); return 0;
    case EE_UNITS_UC_R_UPGRADE_SELECTION: EEUcObject<EEUnitClassUpgrade>(inA)->SetSelectionSound(EEUcObject<EEUnitClassUpgrade>(inA)->mUnitClass->mSelectionSounds[inB], (long)inB); return 0;
    case EE_UNITS_UC_R_UPGRADE_RANGE: EEUcObject<EEUnitClassUpgrade>(inA)->SetRange(EEUcObject<EEUnitClassUpgrade>(inA)->mUnitClass->mRange); return 0;
    case EE_UNITS_UC_R_UPGRADE_REAPPLY: EEUcObject<EEUnitClassUpgrade>(inA)->mImprovement.Reapply(EEUcObject<EEUnitClassUpgrade>(inA)->mUnitClass, EEUcObject<EEUnitClassUpgrade>(inA)); return 0;
    case EE_UNITS_UC_GOAL_LOCATION: EEUcObject<EEUnitGoal>(inA)->GetGoalLocation(*reinterpret_cast<GE3DPoint*>(f)); return 0;
    case EE_UNITS_UC_GOAL_KIND: return EEUcObject<EEUnitGoal>(inA)->mKind;
    case EE_UNITS_UC_ATTACK_TARGET: return (uint64_t)(uintptr_t)EEAttackUnitCast(EEUcObject<EEUnitGoal>(inA))->GetAttackTarget();
    case EE_UNITS_UC_POSITION: EEUcObject<EEUnit>(inA)->GetPosition(*reinterpret_cast<GE3DPoint*>(f)); return 0;
    case EE_UNITS_UC_AREA_EFFECT_AT: return (uint64_t)(uintptr_t)static_cast<EEAreaEffect*>(ee_screens_aem_find(&gAEManager, 8, (float)(theOther->GetTileX()), (float)(theOther->GetTileY()), theOther->GetPlayer()->GetPlayerID(), false, NULL));
    case EE_UNITS_UC_EFFECT_OWNER: return (uint64_t)(uintptr_t)EEUcObject<EEAreaEffect>(inA)->mUnit;
    case EE_UNITS_UC_EFFECT_COVERS: return EEUcObject<EEAreaEffect>(inA)->Covers((unsigned long)inC, EEUcObject<EEComplexUnit>((uint64_t)inB), GE2DPoint(f[0], f[1]));   // (the owner's player id and x, y: Rust's)
    case EE_UNITS_UC_QUEUE_LEN: return theUnit->GetQueueGoals((unsigned long)inB).size();
    case EE_UNITS_UC_QUEUE_GOAL: return (uint64_t)(uintptr_t)theUnit->GetQueueGoals((unsigned long)inB)[(size_t)inC];
    case EE_UNITS_UC_GOAL_SUITS: return EEUcObject<EEUnitGoal>(inA)->Suits(EEUcObject<EEComplexUnit>((uint64_t)inB));
    case EE_UNITS_UC_ADD_BUILD_TARGET: ee_units_cu_body(EE_UNITS_CU_DO_ADD_BUILD_TARGET, theOther, (int64_t)(uintptr_t)(EEBuildRepairGoalCast(EEUcObject<EEUnitGoal>((uint64_t)inB))->GetBuildTarget()), 0, 0); return 0;
    case EE_UNITS_UC_GOAL_CLONE: return (uint64_t)(uintptr_t)EEUcObject<EEUnitGoal>(inA)->Clone();
    case EE_UNITS_UC_GOAL_IS_LOAD: return (bool)(EEUcObject<EEUnitGoal>(inA)->mKind == 7 || EEUcObject<EEUnitGoal>(inA)->mKind == 12);
    case EE_UNITS_UC_GOAL_ADD_CREATED: EEUcObject<EEUnitGoal>(inA)->Call(EE_UNITS_GOAL_ADD_CREATED_UNIT, (uint64_t)(uintptr_t)(EEUcObject<EEComplexUnit>((uint64_t)inB))); return 0;
    case EE_UNITS_UC_LOAD_CONTAINER: return (uint64_t)(uintptr_t)EELoadGarrisonGoalCast(EEUcObject<EEUnitGoal>(inA))->GetLoadContainer();
    case EE_UNITS_UC_ADD_LOAD_UNIT: EELoadGarrisonGoalCast(EEUcObject<EEUnitGoal>(inA))->Call(EE_UNITS_GOAL_LOAD_ADD_UNIT, (uint64_t)(uintptr_t)(EEUcObject<EEComplexUnit>((uint64_t)inB))); return 0;
    case EE_UNITS_UC_NEW_LOCATION: return (uint64_t)(uintptr_t)EEUGRust::NewLocation(reinterpret_cast<GE3DPoint*>(f), false, true, false, 0.0f, false, 0);
    case EE_UNITS_UC_GOAL_SET_LOCATION: static_cast<EEUGRust*>(EEUcObject<EEUnitGoal>(inA))->SetLocation(GE3DPoint(f[0], f[1], f[2])); return 0;
    case EE_UNITS_UC_LINE_RESET: sUcLine.clear(); return 0;
    case EE_UNITS_UC_TILE_LINE: EEGetTileLine(theOther->GetTileX(), theOther->GetTileY(), (long)inB, (long)inC, &sUcLine, 1, 1); return 0;
    case EE_UNITS_UC_LINE_LEN: return (long)sUcLine.size();
    case EE_UNITS_UC_LINE_X: return sUcLine[(size_t)inB].mX;
    case EE_UNITS_UC_LINE_Y: return sUcLine[(size_t)inB].mY;
    case EE_UNITS_UC_NEW_GATHER: return (uint64_t)(uintptr_t)EEUGRust::NewGather(EEUcObject<EEUnit>(inA), 0, true);
    case EE_UNITS_UC_DELETE_GOAL: delete EEUcObject<EEUnitGoal>(inA); return 0;
    case EE_UNITS_UC_GATHER_BEHAVIOR: theOther->SetBehavior(EEUnitBehavior::sTable[5]); return 0;
    case EE_UNITS_UC_QUEUE_GOAL_ON: theOther->QueueGoal(EEUcObject<EEUnitGoal>((uint64_t)inB), 0); return 0;
    case EE_UNITS_UC_START_GOAL_ACTION: ee_units_cu_body(EE_UNITS_CU_DO_START_ACTION, theOther, theOther->mGoalState->GetStartAction(), 0, 0); return 0;
    case EE_UNITS_UC_PLAY_SAMPLE: gSoundManager->Play(EEUcObject<EESoundObject>(inA)->mSampleID, EEUcObject<EESoundObject>(inA)->mVolume, 0.0f, 1.0f, false, NULL); return 0;
    // UpdateBuilding's
    case EE_UNITS_UC_IN_CINEMATIC: return gWorld.mInCinematic;
    case EE_UNITS_UC_SET_PRODUCTION_TIME: if (theUnit->mProductionTime != ((long)inB)) theUnit->mProductionTime = ((long)inB); return 0;
    case EE_UNITS_UC_UPDATE_ROTTING: return (long)(long)ee_units_ucp_call(EE_UNITS_UCP_DO_ROTTING_TIME, NULL, theUnit, 0, 0);
    case EE_UNITS_UC_SET_ROTTING: if (theOther->mRottingAwayTime != ((long)inB)) theOther->mRottingAwayTime = ((long)inB); return 0;
    case EE_UNITS_UC_CONTINUE_PRODUCTION: theUnit->ContinueProduction(); return 0;
    // UpdateAnimal's
    case EE_UNITS_UC_KEEP_LAST_HIT_POINTS: theUnit->SetLastHitPoints(theUnit->mHitPoints); return 0;
    case EE_UNITS_UC_PHYSICS_STEP: theClass->mPhysicsModel->Step(theUnit); return 0;
    case EE_UNITS_UC_UPDATE_DONE: theClass->UpdateDone(theUnit); return 0;
    // RefreshSound's
    case EE_UNITS_UC_SOUND_NONE: return UIsNone32(gSoundManager->GetInstanceID(theUnit->mSound));
    case EE_UNITS_UC_IN_VIEW: return theUnit->mPhysicalModel.Intersects(gViewport, gOrthographicView);
    case EE_UNITS_UC_SOUND_SAMPLE: return gSoundManager->GetSampleID(theUnit->mSound);
    case EE_UNITS_UC_MODEL_SOUND1: return (uint64_t)(uintptr_t)theUnit->GetModel()->mSounds1[theUnit->GetAnimation()];
    case EE_UNITS_UC_MODEL_SOUND2: return (uint64_t)(uintptr_t)theUnit->GetModel()->mSounds2[theUnit->mAnimation];
    case EE_UNITS_UC_SAMPLE_ID: return EEUcObject<EESoundObject>(inA)->mSampleID;
    case EE_UNITS_UC_SOUND_PARAMETERS: ee_units_uck_sound(theClass, theUnit, EEUcObject<EESoundObject>(inA), &f[0], &f[1], &f[2]); return 0;
    case EE_UNITS_UC_SET_SOUND_PARAMETERS: gSoundManager->SetSoundParameters(theUnit->mSound, f[0], f[1], f[2]); return 0;
    // CreateDeathUnit's
    case EE_UNITS_UC_CREATE_UNIT: return (uint64_t)(uintptr_t)EEUcObject<EEUnitClass>(inA)->CreateUnit((long)inB, (long)inC, theUnit->mPlayer->GetPlayerID(), false, NULL)->GetComplexUnit();
    case EE_UNITS_UC_NEW_ATTACK_GROUND: return (uint64_t)(uintptr_t)EEUGRust::NewAttackGround(GE3DPoint(f[0], f[1], f[2]), false);
    case EE_UNITS_UC_OWN_LAUNCHER_CLASS: theOther->SetLauncherClass(theOther->GetUnitClass()); return 0;
    case EE_UNITS_UC_SET_PROJECTILE_START: theOther->SetProjectileStart(GE3DPoint(f[0], f[1], f[2])); return 0;
    case EE_UNITS_UC_PLACED_EFFECT: gWorld.mEffectManager->CreatePlacedEffect(GE3DPoint(f[0], f[1], f[2]), EEUcObject<EEGraphicEffect>(inA), NULL); return 0;
    // the creations', launches' and deaths' (uc_create.rs; inA an object, a transformation's address or a player)
    case EE_UNITS_UC_SIMPLE_CREATE: return EEObj(EEUnit::Create(theClass, (long)inB, (long)inC, EEUcObject<EEPlayer>(inA)));
    case EE_UNITS_UC_GROUND_POINT: EEUcObject<EEMap>(inA)->GetGroundPoint(GE3DPoint(f[0], f[1], f[2]), *reinterpret_cast<GE3DPoint*>(f)); return 0;
    case EE_UNITS_UC_TERRAIN_PITCH: f[0] = EEUcObject<EEMap>(inA)->GetTerrainPitch(*EEUcObject<GETransformation>((uint64_t)inB)); return 0;
    case EE_UNITS_UC_TERRAIN_ROLL: f[0] = EEUcObject<EEMap>(inA)->GetTerrainRoll(*EEUcObject<GETransformation>((uint64_t)inB)); return 0;
    case EE_UNITS_UC_LEVEL_GROUND: theClass->LevelGround(&EEUcObject<EEMap>(inA)->mTerrainMesh, (unsigned long)inB, (unsigned long)inC, &f[0]); return 0;
    case EE_UNITS_UC_COMPLEX_CREATE: return EEObj(EEComplexUnit::Create(theClass, *EEUcObject<GETransformation>(inA), EEUcObject<EEPlayer>((uint64_t)inB), (unsigned long)inC));
    case EE_UNITS_UC_REFERENCE: EEUcObject<RTSUnit>(inA)->Reference(); return 0;
    case EE_UNITS_UC_DEREFERENCE: EEUcObject<RTSUnit>(inA)->Dereference(); return 0;
    case EE_UNITS_UC_FREE_CAMERA: return gFreeCamera;
    case EE_UNITS_UC_CHECK_BUTTONS: ee_units_player_rest(EEUcObject<EEPlayer>(inA), EE_UNITS_PLAYER_REST_MEDIA_CHECK, (uint64_t)theClass->mUnitType, 1, 0); return 0;
    case EE_UNITS_UC_SET_PLANET: theOther->mPlanetID = (unsigned short)ee_units_ck_body(EE_UNITS_CK_DO_LAND_CONTINENT_OF, (uint64_t)(uintptr_t)theOther, 0, 0, 0); return 0;
    case EE_UNITS_UC_SET_ORIENTATION: theOther->mOrientation = GEOrientation(f[0], f[1], f[2]); return 0;
    case EE_UNITS_UC_LOAD_CLASS_MEDIA_OF: ee_units_player_rest(EEUcObject<EEPlayer>(inA), EE_UNITS_PLAYER_REST_MEDIA_CHECK, (uint64_t)theClass->mUnitType, 0, 0); return 0;
    case EE_UNITS_UC_UNIT_LOAD_MEDIA: EEUcObject<EEUnit>(inA)->LoadMedia(inB != 0); return 0;
    case EE_UNITS_UC_ADD_UNIT_ENTRY: ::gWorld.AddUnitEntry(EEUcObject<EEUnit>(inA), EEUcObject<EEUnit>((uint64_t)inB)); return 0;
    case EE_UNITS_UC_CREATE_RUNWAYS: theClass->CreateRunways(theOther, EEUcObject<EEPlayer>((uint64_t)inB), inC != 0); return 0;
    case EE_UNITS_UC_ATTACHED_EFFECT_ON: gWorld.mEffectManager->CreateUnitEffect(EEUcObject<EEUnit>(inA), theClass->mAttachedEffect, NULL, inB != 0, 0, 0); return 0;
    case EE_UNITS_UC_INSERT_UNLISTED: ee_units_store_insert_unlisted_object((uint64_t)(uintptr_t)(EEUcObject<EEUnit>(inA))); return 0;
    case EE_UNITS_UC_FARM_TYPE: return EEGetFarmType(EEUcObject<EEPlayer>(inA));
    case EE_UNITS_UC_CAN_PRODUCE: return EEUcObject<EEPlayer>(inA)->CanProduce(EEUcObject<EEUnitClass>((uint64_t)inB)->GetTechnology(), 0x20, 1, false, 3, NULL);
    case EE_UNITS_UC_CREATE_UNIT_FOR: return EEObj(EEUcObject<EEUnitClass>(inA)->CreateUnit((int32_t)inB, (int32_t)(inB >> 32), (long)inC, false, NULL));
    case EE_UNITS_UC_LOCATION_MATRIX: *EEUcObject<GETransformation>((uint64_t)inB) = theOther->mPhysicalModel.GetLocation(); return 0;
    case EE_UNITS_UC_SET_PHYSICAL_LOCATION: theOther->mPhysicalModel.SetLocation(*EEUcObject<GETransformation>((uint64_t)inB)); return 0;
    case EE_UNITS_UC_CREATE_AT_FOR: return EEObj(EEUcObject<EEUnitClass>(inA)->CreateUnitAt(*EEUcObject<GETransformation>((uint64_t)inB), (long)inC, false, NULL));
    case EE_UNITS_UC_CREATE_AT_BY: return EEObj(EEUcObject<EEUnitClass>(inA)->CreateUnitAt(*EEUcObject<GETransformation>((uint64_t)inB), (long)inC, false, theUnit));
    case EE_UNITS_UC_CREATE_UNIT_BY: return EEObj(EEUcObject<EEUnitClass>(inA)->CreateUnit((int32_t)inB, (int32_t)(inB >> 32), (long)inC, false, theUnit));
    case EE_UNITS_UC_CREATION_EFFECT_ON: gWorld.mEffectManager->CreateUnitEffect(EEUcObject<EEUnit>(inA), theClass->mCreationEffect, NULL, false, 0, 0); return 0;
    case EE_UNITS_UC_WORLD_CREATION_EFFECT_ON: ::gWorld.GetEffectManager()->CreateUnitEffect(EEUcObject<EEUnit>(inA), theClass->mCreationEffect, NULL, false, 0, 0); return 0;
    case EE_UNITS_UC_SET_LAUNCHER: theOther->SetLauncherClass(theClass); return 0;
    case EE_UNITS_UC_NEW_ATTACK_UNIT: return EEObj(EEUGRust::NewAttackUnit(theOther, EEUcObject<EEUnit>((uint64_t)inB), false, false));
    case EE_UNITS_UC_SET_HEIGHT_OF: theOther->SetHeight(f[0]); return 0;
    case EE_UNITS_UC_LAUNCH_PROJECTILE: return EEUcObject<EEUnitClass>(inA)->LaunchProjectile(EEUcObject<EEComplexUnit>((uint64_t)inB), GE3DPoint(f[0], f[1], f[2]));
    case EE_UNITS_UC_TAG_LIST: return EEObj(theUnit->GetModel()->mTagPoints[theUnit->mAnimation]);
    case EE_UNITS_UC_TAG_COUNT: return EEUcObject<EETagPointList>(inA)->GetNumTagPoints();
    case EE_UNITS_UC_CHAIN_RESET: sUcChain.clear(); return 0;
    case EE_UNITS_UC_TAG_CHAIN:
        EECombatTagPointChain(theUnit->GetModel()->mTagPoints[theUnit->mAnimation]->GetTagPoint((unsigned long)inC), theUnit->mPhysicalModel.GetFrame(), EEUcObject<EeCombatLaunchIn>((uint64_t)inB)->point, sUcChain, EEUcObject<EeCombatLaunchIn>((uint64_t)inB)->chain);
        return 0;
    case EE_UNITS_UC_CHAIN_DATA: return EEObj(sUcChain.data());
    case EE_UNITS_UC_CHAIN_CAPTURE: EECombatChainCapture((unsigned int)inA, *EEUcObject<EeCombatLaunchIn>((uint64_t)inB), sUcChain, *EEUcObject<EeCombatLaunchOut>((uint64_t)inC)); return 0;
    case EE_UNITS_UC_GET_TILE: return EEObj(::gWorld.mMap->GetTile((long)inB, (long)inC));
    case EE_UNITS_UC_CLOSEST_TILE: ::gWorld.mMap->GetClosestTile(reinterpret_cast<GE3DPoint*>(f), &EEUcObject<long>(inA)[0], &EEUcObject<long>(inA)[1]); return 0;   // (the tile: Rust's, at inA)
    case EE_UNITS_UC_FLAMING_CLASS: return EEObj(gUnitClassTable[(reinterpret_cast<EECivPower*>(ee_tech_civ_power_record((int32_t)kCivPowerFlamingArrows)))->mUnitType]);
    case EE_UNITS_UC_CAN_ATTACK_CLASS: return theUnit->CanAttackClass(EEUcObject<EEUnit>(inA)->GetUnitClass());
    case EE_UNITS_UC_MOVE_PASSENGERS: EEMovePassengers(theOther, theUnit, false); return 0;
    case EE_UNITS_UC_FIND_TURRET_PART: return ee_preload_find_turret_part(theUnit->GetModel(), theUnit->GetModel()->mTagPoints[theUnit->GetAnimation()]->GetTagPoint(theUnit->mWeaponTagPoint)->mModel, EEUcObject<unsigned long>(inA));
    case EE_UNITS_UC_CREATE_DEATH_CLASS_UNIT: theClass->mDeathClass->CreateUnit(theUnit->GetTileX(), theUnit->GetTileY(), ::gWorld.mPlayers[0]->GetPlayerID(), 0, NULL); return 0;
    case EE_UNITS_UC_DEATH_EFFECT_ON: gWorld.mEffectManager->CreateUnitEffect(theUnit, theClass->mDeathEffect, NULL, 0, 0, 0); return 0;
    case EE_UNITS_UC_PLAY_SOUND: gSoundManager->Play(EEUcObject<EESoundObject>(inA)->mSampleID, f[0], f[1], f[2], EEUcObject<EESoundObject>(inA)->mLooping, NULL); return 0;
    case EE_UNITS_UC_SET_PHYSICS_ACTION: if (theUnit->mCurrentPhysicsAction != ((long)inB)) theUnit->mCurrentPhysicsAction = ((long)inB); return 0;
    case EE_UNITS_UC_NOT_COMMANDABLE: theUnit->SetIsCommandable(false); return 0;
    case EE_UNITS_UC_NEW_LOCATION_2D: return EEObj(EEUGRust::NewLocation(GE2DPoint(f[0], f[1]), false, true, false, 0.0f, false, false));
    case EE_UNITS_UC_WORLD_FLOAT: f[0] = gWorldTable.GetFloatValue((EEWorldConstant)inB); return 0;
    case EE_UNITS_UC_SET_HEAL_SEARCH_TIMER: if (theUnit->mHealSearchTimer != theClass->mHealDelay) theUnit->mHealSearchTimer = theClass->mHealDelay; return 0;
    case EE_UNITS_UC_SET_FULL_LAST_HIT_POINTS: theUnit->SetLastHitPoints(theUnit->mStats->mMaxHitPoints); return 0;
    case EE_UNITS_UC_SET_AMMUNITION: theUnit->SetAmmunition(theClass->mAmmunition); return 0;
    case EE_UNITS_UC_SET_BEHAVIOR: theUnit->SetBehavior(theClass->mBehavior); return 0;
    // the per-tick bodies' (uc_anim.rs)
    case EE_UNITS_UC_MODEL_LOOPS: return theUnit->GetModel()->mLoops[inB];
    case EE_UNITS_UC_MODEL_SPEED_SCALED: return theUnit->GetModel()->mIsSpeedScaled[inB];
    case EE_UNITS_UC_MODEL_SHARES_FRAMES: return theUnit->GetModel()->mSharesFrames[inB];
    case EE_UNITS_UC_IS_FOUNDATION: return theUnit->IsFoundation();
    case EE_UNITS_UC_MODEL_HOLD_TIME: return theUnit->GetModel()->mHoldTimes[inB];
    case EE_UNITS_UC_MODEL_START_FRAME: return theUnit->GetModel()->mStartFrames[inB];
    case EE_UNITS_UC_MODEL_LAST_FRAME: return theUnit->GetModel()->mLastFrames[inB];
    case EE_UNITS_UC_MODEL_FRAME_COUNT: return theUnit->GetModel()->mFrameCounts[inB];
    case EE_UNITS_UC_MODEL_FRAME_TIME: return theUnit->GetModel()->mFrameTimes[inB];
    case EE_UNITS_UC_MODEL_SOUND1_FRAME: return theUnit->GetModel()->mSound1Frames[inB];
    case EE_UNITS_UC_MODEL_SOUND2_FRAME: return theUnit->GetModel()->mSound2Frames[inB];
    case EE_UNITS_UC_YAW_VELOCITY: f[0] = theUnit->mAngularVelocity.GetYaw(); return 0;
    case EE_UNITS_UC_SET_PAUSED: if (theUnit->mIsAnimationPaused != (inB != 0)) theUnit->mIsAnimationPaused = (inB != 0); return 0;
    case EE_UNITS_UC_SET_ANIMATION_TIME: theUnit->SetAnimationTime((unsigned long)inB); return 0;
    case EE_UNITS_UC_STOP_SOUND: gSoundManager->Stop(EEUcObject<SESMInstanceNode>(inA), !gSoundManager->GetIsLooping(EEUcObject<SESMInstanceNode>(inA))); return 0;
    case EE_UNITS_UC_MODEL_TAGS: return EEObj(theUnit->GetModel()->GetTagPoints((unsigned long)inB, (long)inC));
    case EE_UNITS_UC_TIME_OF_DAY: f[0] = gWorld.mTimeOfDay; return 0;
    case EE_UNITS_UC_IN_STORM: { const U2DPoint<long> theTile(theUnit->GetTileX(), theUnit->GetTileY()); return ee_gamecpp_env_is_in_storm(gWorld.mEnvironmentManager, &theTile, false, true); }
    case EE_UNITS_UC_IS_SEEN: return EEIsSeen(theUnit);
    case EE_UNITS_UC_HORSE_BREATH: gWorld.mEffectManager->CreateEffectBetweenUnits(theUnit, theUnit, EEGraphicEffect::Get(kGraphicEffectHorseBreathUnits), NULL); return 0;
    case EE_UNITS_UC_MODEL_SOUNDS1_AT: return EEObj(theUnit->GetModel()->mSounds1[inB]);
    case EE_UNITS_UC_MODEL_SOUNDS2_AT: return EEObj(theUnit->GetModel()->mSounds2[inB]);
    case EE_UNITS_UC_SET_NEXT_FRAME: theUnit->SetNextFrame((unsigned long)inB); return 0;
    case EE_UNITS_UC_IS_LOOPING: return gSoundManager->GetIsLooping(EEUcObject<SESMInstanceNode>(inA));
    case EE_UNITS_UC_PLAY_REFERENCED:
        return EEObj(gSoundManager->PlayAndReturnReferencedNode(EEUcObject<EESoundObject>(inA)->GetSampleID(), f[0], f[1], f[2], EEUcObject<EESoundObject>(inA)->GetLooping(), const_cast<char*>((const char*)theClass->mName)));
    case EE_UNITS_UC_NODE_DEREFERENCE: EEUcObject<SESMInstanceNode>(inA)->Dereference(); return 0;
    case EE_UNITS_UC_ATTACK_FRAME_SET: return EEGetAttackFrameSet(theUnit);
    case EE_UNITS_UC_TURRET_PART_COUNT: return theUnit->GetModel()->mTurretParts.size();
    case EE_UNITS_UC_TURRET_PART_POSITION: *reinterpret_cast<GE3DPoint*>(f) = theUnit->GetModel()->mTurretParts[(size_t)inB]->mPosition; return 0;
    case EE_UNITS_UC_TURRET_PART_TRANSFORM: *EEUcObject<GETransformation>(inA) = theUnit->GetModel()->mTurretParts[(size_t)inB]->mTransformation; return 0;
    case EE_UNITS_UC_SET_TRAIL_TIMER: theUnit->SetTrailEffectTimer((long)inB); return 0;
    case EE_UNITS_UC_TRAIL_EFFECT_ON: gWorld.mEffectManager->CreateUnitEffect(theUnit, theClass->mTrailEffect, NULL, 0, 0, 0); return 0;
    case EE_UNITS_UC_RESET_TRAIL_TIMER: theUnit->SetTrailEffectTimer(theClass->mTrailEffect->mTime1); return 0;
    case EE_UNITS_UC_INVERSE_MAX_VELOCITY: f[0] = theUnit->GetInverseMaxVelocity(); return 0;
    case EE_UNITS_UC_RIPPLE_TAGS: return EEObj(theUnit->GetModel()->GetTagPoints(theUnit->GetAnimation(), 0x22));
    case EE_UNITS_UC_TAGS_SIZE: return EEUcObject<EETagPointList>(inA)->mPoints.size();
    case EE_UNITS_UC_SEEN_BY_CURRENT: return EECombatIsSeenBy(theUnit, ::gWorld.GetCurrentPlayer(), true);
    case EE_UNITS_UC_TAGS_SCALE: EEUcObject<EETagPointList>(inA)->Scale(*EEUcObject<GETransformation>((uint64_t)inB), theUnit->mPhysicalModel.GetScale()); return 0;
    case EE_UNITS_UC_TAG_POINT_AT:
        EEUcObject<EETagPointList>(inA)->GetTagPoint((unsigned long)inB)->GetPoint(theUnit->mPhysicalModel.GetFrame(), *EEUcObject<GETransformation>((uint64_t)inC), *reinterpret_cast<GE3DPoint*>(f));
        return 0;
    case EE_UNITS_UC_RIPPLE_EFFECT_AT: ee_gamecpp_fw_transformation(gWorld.mEffectManager->mRust, reinterpret_cast<const EeGeTransformation*>(&(*EEUcObject<GETransformation>(inA))), theClass->mRippleEffect, reinterpret_cast<uint32_t*>(NULL)); return 0;
    case EE_UNITS_UC_CARGO_AT: return EEObj(theUnit->GetCargo((unsigned long)inB));
    case EE_UNITS_UC_GROUP_CONTAINS: return theUnit->GetPlayer()->mActiveGroup->Contains(theUnit);
    case EE_UNITS_UC_RESET_GROUP_PANEL: gUIManager->GetMainGameForm()->mMainGroup->Reset(); return 0;
    case EE_UNITS_UC_SET_REGENERATION_TIMER: if (theUnit->mRegenerationTimer != ((long)inB)) theUnit->mRegenerationTimer = ((long)inB); return 0;
    case EE_UNITS_UC_PLAYER_GROUP_CONTAINS: return theUnit->mPlayer->mActiveGroup->Contains(theUnit);
    case EE_UNITS_UC_IS_PATH_MARKER: return EEUcObject<EEUnit>(inA)->IsPathMarker();
    case EE_UNITS_UC_CLASSES_CLEAR: EEUcObject<std::vector<EEUnitClass*>>(inA)->clear(); return 0;
    case EE_UNITS_UC_SET_CONTAINS: return gUnitSetManager.Contains((unsigned long)inB, (unsigned long)inC) == true;
    case EE_UNITS_UC_CLASSES_PUSH: EEUcObject<std::vector<EEUnitClass*>>(inA)->push_back(EEUcObject<EEUnitClass>((uint64_t)inB)); return 0;
    // the media and lifetime bodies' (uc_media.rs)
    case EE_UNITS_UC_SOUND_LOAD: EEUcObject<EESoundObject>(inA)->LoadMedia(); return 0;
    case EE_UNITS_UC_SOUND_UNLOAD: EEUcObject<EESoundObject>(inA)->UnloadMedia(); return 0;
    case EE_UNITS_UC_MODEL_LOAD: EEUcObject<EEModel>(inA)->LoadMedia(); return 0;
    case EE_UNITS_UC_MODEL_UNLOAD: EEUcObject<EEModel>(inA)->UnloadMedia(); return 0;
    case EE_UNITS_UC_BUTTON_ACQUIRE: ee_gamecpp_db_button_acquire(EEUcObject<EEButtonObject>(inA)); return 0;
    case EE_UNITS_UC_BUTTON_RELEASE: ee_gamecpp_db_button_release(EEUcObject<EEButtonObject>(inA)); return 0;
    case EE_UNITS_UC_RESEARCH_COUNT: return theClass->mResearchTechnologies.size();
    case EE_UNITS_UC_RESEARCH_NODE: return EEObj(EEUcObject<EETechTree>(inA)->Get(theClass->mResearchTechnologies[(size_t)inB]));
    case EE_UNITS_UC_PLAYER_IS_HUMAN: return EEUcObject<EEPlayer>(inA)->IsHuman();
    case EE_UNITS_UC_CALAMITY_LOAD: USingleton<EECalamityManager>::GetInstance()->LoadMedia(EEUcObject<EEPlayer>(inA), (EECalamityEnum)inB); return 0;
    case EE_UNITS_UC_CALAMITY_UNLOAD: USingleton<EECalamityManager>::GetInstance()->UnloadMedia(EEUcObject<EEPlayer>(inA), (EECalamityEnum)inB); return 0;
    case EE_UNITS_UC_COMMAND_ACQUIRE: ee_gamecpp_db_button_acquire(EEButtonObject::Get((long)inB)); return 0;
    case EE_UNITS_UC_COMMAND_RELEASE: ee_gamecpp_db_button_release(EEButtonObject::Get((long)inB)); return 0;
    case EE_UNITS_UC_NODE_BUTTON_ACQUIRE: ee_gamecpp_db_button_acquire(EEUcObject<EETechTreeNode>(inA)->mButton); return 0;
    case EE_UNITS_UC_NODE_BUTTON_RELEASE: ee_gamecpp_db_button_release(EEUcObject<EETechTreeNode>(inA)->mButton); return 0;
    case EE_UNITS_UC_SET_CLASS_MEDIA: EEUcObject<EEPlayer>(inA)->SetUnitClassMedia((long)inB, 0x7f); return 0;
    case EE_UNITS_UC_UNLOAD_CLASS_MEDIA: EEUcObject<EEPlayer>(inA)->UnloadUnitClassMedia((long)inB); return 0;
    case EE_UNITS_UC_EFFECT_LOAD_ID: EEGraphicEffect::Get((long)inB)->Load(false); return 0;
    case EE_UNITS_UC_EFFECT_UNLOAD_ID: EEGraphicEffect::Get((long)inB)->Unload(); return 0;
    case EE_UNITS_UC_EFFECT_LOAD: EEUcObject<EEGraphicEffect>(inA)->Load(false); return 0;
    case EE_UNITS_UC_EFFECT_UNLOAD: EEUcObject<EEGraphicEffect>(inA)->Unload(); return 0;
    case EE_UNITS_UC_EFFECT_DEREFERENCE: EEUcObject<EEGraphicEffect>(inA)->Dereference(); return 0;
    case EE_UNITS_UC_SET_MEDIA_LOADED: theClass->mIsMediaLoaded = inB != 0; return 0;
    case EE_UNITS_UC_CLASS_DEREFERENCE: EEUcObject<EEUnitClass>(inA)->Dereference(); return 0;
    // the ground kinds' bodies' (ee_units ucg_ground.rs, ucg_sea.rs; EE_UNITS_UCG_*: EEUnitClassGround.cpp's until units round 14)
    case EE_UNITS_UCG_TILE_ADD: EEUcObject<EEMapTile>(inA)->mUnits = EEUcObject<EEMapTile>(inA)->AddUnit(EEUcObject<EEUnit>((uint64_t)inB), EEUcObject<EEMapTile>(inA)->mUnits); return 0;
    case EE_UNITS_UCG_TILE_REMOVE: EEUcObject<EEMapTile>(inA)->RemoveUnit(EEUcObject<EEUnit>((uint64_t)inB)); return 0;
    case EE_UNITS_UCG_BASE_SIMPLE_CREATED: (EEUcObject<EEUnit>(inA))->SetHitPoints((EEUcObject<EEUnit>(inA))->mStats->mMaxHitPoints); return 0;
    case EE_UNITS_UCG_CREATE_PLANE: return EEObj(EEUcObject<EEUnitClass>(inA)->CreateUnitAt(*EEUcObject<GETransformation>((uint64_t)inB), 0, 0, theUnit)->mComplexUnit);
    case EE_UNITS_UCG_NEW_UNLOAD_TRANSPORT: return EEObj(EEUGRust::NewUnloadTransport(theOther, (long)inB, (long)inC, false));
    case EE_UNITS_UCG_WORLD_LINE: memcpy(EEUcObject<GE3DLine>(inA), &::gWorld.mLine, sizeof(GE3DLine)); return 0;
    case EE_UNITS_UCG_MESH_Z: f[0] = ::gWorld.GetMap()->mTerrainMesh.GetMeshZ(f[0], f[1]); return 0;
    case EE_UNITS_UCG_GROUND_POINT: ::gWorld.mMap->GetGroundPoint(GE3DPoint(f[0], f[1], f[2]), *reinterpret_cast<GE3DPoint*>(f)); return 0;
    case EE_UNITS_UCG_TERRAIN_Z: f[0] = ::gWorld.mMap->mTerrainMesh.GetZ((unsigned long)inB, (unsigned long)inC); return 0;
    case EE_UNITS_UCG_WHEEL_UPDATE: theUnit->mWheels[inB]->Update(theUnit); return 0;
    // the kind dispatchers' bodies (ee_units uck_kinds.rs, uck_dispatch.rs; EE_UNITS_UCK_*: EEUnitClassKinds.cpp's until units round 14)
    case EE_UNITS_UCK_MISSILE_ACTION_CHANGED: EECombatShotStep(EE_COMBAT_SHOT_MISSILE, false, EE_COMBAT_SO_MISSILE_ACTION, theClass, theUnit); return 0;
    case EE_UNITS_UCK_PROJECTILE_ACTION_CHANGED: EECombatShotStep(EE_COMBAT_SHOT_PROJECTILE, false, EE_COMBAT_SO_PROJECTILE_ACTION, theClass, theUnit); return 0;
    case EE_UNITS_UCK_ACTION_CHANGED: ee_units_class_action_changed((int32_t)inB, (uint64_t)(uintptr_t)theClass, (uint64_t)(uintptr_t)theUnit); return 0;
    case EE_UNITS_UCK_UPDATE: ee_units_class_update((int32_t)inB, (uint64_t)(uintptr_t)theClass, (uint64_t)(uintptr_t)theUnit); return 0;
    case EE_UNITS_UCK_TORPEDO_UPDATE: EECombatShotStep(EE_COMBAT_SHOT_TORPEDO, true, EE_COMBAT_SO_TORPEDO_UPDATE, theClass, theUnit); return 0;
    case EE_UNITS_UCK_MISSILE_UPDATE: EECombatShotStep(EE_COMBAT_SHOT_MISSILE, true, EE_COMBAT_SO_MISSILE_UPDATE, theClass, theUnit); return 0;
    case EE_UNITS_UCK_PROJECTILE_UPDATE: theClass->ProjectileUpdate(theUnit); return 0;
    case EE_UNITS_UCK_TORPEDO_CONDITION: return EECombatCondition(EE_COMBAT_GOAL_TORPEDO, theUnit, (unsigned long)inB, EECombatShotTarget(theUnit), NULL, theClass);
    case EE_UNITS_UCK_MISSILE_CONDITION: return theClass->MissileEvaluateCondition(theUnit, (unsigned long)inB);
    case EE_UNITS_UCK_PROJECTILE_CONDITION: return EECombatCondition(EE_COMBAT_GOAL_PROJECTILE, theUnit, (unsigned long)inB, EECombatShotTarget(theUnit), NULL, theClass);
    // the air animal's and the landable's sound parameters: the spaceship's Doppler pitch, but (as their own inline
    // bodies were) without the unit utilities' UUTL note of EEGetDopplerPitch
    case EE_UNITS_UCK_D_AIR_SOUND: {
        EEUnit* theSounding = EEUcObject<EEUnit>(inA);
        float** theOut = EEUcObject<float*>((uint64_t)inC);
        ee_units_uc_rest_sound(EE_UNITS_UC_SOUND_BASE, theClass, theSounding, (EEUcObject<EESoundObject>((uint64_t)inB)), (theOut[0]), (theOut[1]), (theOut[2]));
        float theCamera[3] = {::gWorld.mTransformation.GetX(), ::gWorld.mTransformation.GetY(), ::gWorld.mTransformation.GetZ()};
        ee_units_uu_doppler_pitch_unnoted(*theOut[0], theSounding->mComplexUnit->mVelocity, (const float(*)[4][4])&theSounding->mComplexUnit->mPhysicalModel.GetLocation().mMatrix[0][0], &theCamera, theOut[2]);   // uu_world.rs doppler_pitch
        return 0;
    }
    case EE_UNITS_UCK_D_IS_SIDE_PART: return theClass->IsSidePart(theUnit);
    case EE_UNITS_UCK_D_FIRST_PART_COMMAND: return ((EEComplexUnit*)(uintptr_t)ee_units_uc_rest(EE_UNITS_UC_DO_R_FIRST_PART, NULL, NULL, EEObj(theUnit), 0, 0, NULL))->GetCommandType();   // uc_rest.rs (a gate's first part)
    // the shots' bodies' (ee_units ucs_shots.rs, ucs_impact.rs; EE_UNITS_UCS_*: EEUnitClassShots.cpp's host until units round 14; BombUpdate's blink colour)
    case EE_UNITS_UCS_START_Z: f[0] = theUnit->mProjectileStart.GetZ(); return 0;
    case EE_UNITS_UCS_POSITION: theUnit->GetPosition(*reinterpret_cast<GE3DPoint*>(f)); return 0;
    case EE_UNITS_UCS_CAPTURE_IMPACT:
        EECombatCapture(inB != 0 ? EE_COMBAT_TAG('C', 'B', 'W', 'I') : EE_COMBAT_TAG('C', 'B', 'G', 'I'), *EEUcObject<EeCombatImpactIn>(inA), *EEUcObject<EeCombatImpactOut>((uint64_t)inC));
        return 0;
    case EE_UNITS_UCS_ATTACK_GROUND: ee_units_unit_set_goal((uint64_t)(uintptr_t)theUnit, (uint64_t)(uintptr_t)EEUGRust::NewAttackGround(GE3DPoint(f[0], f[1], f[2]), false), 0, (int32_t)0); return 0;
    case EE_UNITS_UCS_DECAL: EEPlaceImpactDecal(theUnit, *reinterpret_cast<GE3DPoint*>(f)); return 0;
    case EE_UNITS_UCS_GROUND_POINT: ::gWorld.mMap->GetGroundPoint(GE3DPoint(f[0], f[1], f[2]), *reinterpret_cast<GE3DPoint*>(f)); return 0;
    case EE_UNITS_UCS_ATTACK_TARGET: return EEObj(static_cast<EEUGRust*>(theUnit->mGoalState)->GetAttackTarget());
    case EE_UNITS_UCS_TARGET_BUILDING: return EEUcObject<EEUnit>(inA)->GetUnitClass()->IsLandBuilding() || EEUcObject<EEUnit>(inA)->GetUnitClass()->mIsWall;
    case EE_UNITS_UCS_GOAL_LOCATION: theUnit->mGoalState->GetGoalLocation(*reinterpret_cast<GE3DPoint*>(f)); return 0;
    case EE_UNITS_UCS_ON_TARGET_TILES: return ee_units_ucs_call(EE_UNITS_UCS_DO_ON_TARGET_TILES, NULL, static_cast<EEUnit*>(theUnit), EEObj(static_cast<EEUGRust*>(theUnit->GetGoal())->GetAttackTarget()), NULL) != 0;   // EEIsOnTargetTiles
    case EE_UNITS_UCS_BALLISTIC_PITCH: return EEGetBallisticPitch(theUnit->mOwner, theUnit->mPlayer->mUnitClassUpgrades[theUnit->mLauncherClass->mUnitType], EEUcObject<GE3DPoint>(inA), EEUcObject<GE3DPoint>((uint64_t)inB), &f[0]);
    case EE_UNITS_UCS_LAUNCH_SPEED: f[0] = theUnit->mPlayer->mUnitClassUpgrades[theUnit->mLauncherClass->mUnitType]->mLaunchSpeed; return 0;
    case EE_UNITS_UCS_UPGRADE_LAUNCH_SPEED: f[0] = theUnit->mPlayer->GetUpgrade(theUnit->mLauncherClass->mUnitType)->mLaunchSpeed; return 0;
    case EE_UNITS_UCS_SET_TINTED: theOther->SetIsTinted(inB != 0); return 0;
    case EE_UNITS_UCS_SET_BLINK_COLOR: theOther->SetColor(GEColor(0.9f, 0.0f, 0.2f)); return 0;
    case EE_UNITS_UCS_PROJECTILE_UPDATE: theClass->ProjectileUpdate(theUnit); return 0;
    case EE_UNITS_UCS_FIND_DROP: return EEObj(EECombatFindDropLocation(theUnit, NULL, *reinterpret_cast<GE3DPoint*>(f)));
    // the people's bodies' (ee_units ucp_people.rs, ucp_view.rs; EE_UNITS_UCP_*: EEUnitClassPeople.cpp's host until units round 14; the
    // effect handle is Rust's cell, its address in inC; the sound factors 0x446fd8 and 0x446fe4 are 4.0f)
    case EE_UNITS_UCP_RESEARCH: theUnit->mPlayer->mTechnologies->Research((long)inB, theUnit); return 0;
    case EE_UNITS_UCP_REMOVAL_SOUND: return EEObj(EESoundObject::Get(EEGetRules().Epoch(theUnit->mPlayer->mTechnologies->mCurrentEpoch).mRemovalSound));
    case EE_UNITS_UCP_REMOVAL_EFFECT_COUNT: return EEGetRules().Epoch(theUnit->mPlayer->mTechnologies->mCurrentEpoch).mRemovalEffects.size();
    case EE_UNITS_UCP_REMOVAL_EFFECT: gWorld.GetEffectManager()->CreatePlacedEffect(GE3DPoint(f[0], f[1], f[2]), EEGraphicEffect::Get(EEGetRules().Epoch(theUnit->mPlayer->mTechnologies->mCurrentEpoch).mRemovalEffects[(size_t)inB]), EEUcObject<EEEffectHandle>((uint64_t)inC)); return 0;
    case EE_UNITS_UCP_SOUND_AT: EEComputeSoundParameters(1.0f, GE3DPoint(f[0], f[1], f[2]), f[0], f[1], f[2], 4.0f); return 0;
    case EE_UNITS_UCP_REMOVAL_PITCH_OFFSET: f[0] = EEGetRules().Epoch(theUnit->mPlayer->mTechnologies->mCurrentEpoch).mRemovalPitchOffset; return 0;
    case EE_UNITS_UCP_SOUND_PLAY: EEUcObject<EESoundObject>(inA)->Play(f[0], f[1], f[2]); return 0;
    case EE_UNITS_UCP_THUNDER_EVERY: return EEGetRules().Epoch(theUnit->mPlayer->mTechnologies->mCurrentEpoch).mRemovalThunderEvery;
    case EE_UNITS_UCP_THUNDER_SOUND: return EEObj(EESoundObject::Get(EEGetRules().Epoch(theUnit->mPlayer->mTechnologies->mCurrentEpoch).mRemovalThunder));
    case EE_UNITS_UCP_GOAL_WORK: theUnit->mGoalState->Work(theUnit); return 0;
    case EE_UNITS_UCP_RESEARCH_NODE: return EEObj(theUnit->mPlayer->mTechnologies->Get(theUnit->mCurrentResearch));
    case EE_UNITS_UCP_GET_BUNDESWEHR: return gCivPowersManager.GetPower(kCivPowerBundeswehr, sUcpPower);
    case EE_UNITS_UCP_POWER_IS_PREREQUISITE: return sUcpPower.mTechnology == EEUcObject<EETechTreeNode>(inA)->mData->mPrerequisite1;
    case EE_UNITS_UCP_CONVERSION_COST: return EEGetConversionCost(theOther);
    case EE_UNITS_UCP_CONVERSION_TARGET: return EEObj(static_cast<EEComplexUnit*>(EEAttackUnitCast(theUnit->GetGoal())->GetAttackTarget()));
    case EE_UNITS_UCP_CREATE_INDICATOR: return gWorld.GetEffectManager()->CreateUnitEffect(theOther, EEGraphicEffect::Get(kGraphicEffectPriestConversionIndiator), EEUcObject<EEEffectHandle>((uint64_t)inC), 0, 0, 0);
    case EE_UNITS_UCP_CONVERSION_EVENT: theOther->mPlayer->mEvents.AddPlayerEvent(EETileLocation(theOther->mTileX, theOther->mTileY), EETileLocation(theUnit->mTileX, theUnit->mTileY), 1, theOther->GetPlayer(), -1, false); return 0;
    case EE_UNITS_UCP_HAS_ADAPTATION: return gCivPowersManager.HasPower(theUnit->GetPlayer(), kCivPowerAdaptation);
    case EE_UNITS_UCP_CONVERSION: *EEUcObject<EeCombatConversionOut>((uint64_t)inB) = ee_combat_conversion_captured(&(*EEUcObject<EeCombatConversionIn>(inA))); return 0;
    case EE_UNITS_UCP_PROTECTED_OF: return theOther->GetComplexUnit()->IsProtected();
    case EE_UNITS_UCP_CONVERT_UNIT: return EEObj(EEConvertUnit(theOther, theUnit->mPlayer->GetPlayerID(), 1));
    case EE_UNITS_UCP_TILE_SEEN: return ((EEMapTile*)EEUcObject<EEUnit>(inA)->mTile)->IsSeenBy(theUnit->GetPlayer()) == true;
    case EE_UNITS_UCP_SPEND_FAITH: theUnit->SetPower(theUnit->mPower - EEGetConversionCost(theUnit)); return 0;
    case EE_UNITS_UCP_PLAY_FULL: gSoundManager->Play(EEUcObject<EESoundObject>(inA)->mSampleID, 1.0f, 0.0f, 1.0f, false, NULL); return 0;
    case EE_UNITS_UCP_CREATE_EFFECT: return gWorld.GetEffectManager()->CreateUnitEffect(theUnit, EEGraphicEffect::Get((long)inB), EEUcObject<EEEffectHandle>((uint64_t)inC), 0, 0, 0);
    case EE_UNITS_UCP_TOWER_SOUND_AT: EEComputeSoundParameters(EESoundObject::Get(kSoundPriestTowerConvert)->mVolume, GE3DPoint(f[0], f[1], f[2]), f[0], f[1], f[2], 4.0f); return 0;
    case EE_UNITS_UCP_PLAY_TOWER_SOUND: gSoundManager->Play(EESoundObject::Get(kSoundPriestTowerConvert)->mSampleID, f[0], f[1], f[2], false, NULL); return 0;
    case EE_UNITS_UCP_DESTROY_CLOAKED_EFFECT: gWorld.GetEffectManager()->DestroyEffect(EEEffectHandle{(uint32_t)theUnit->mCloaked}); return 0;
    case EE_UNITS_UCP_DESTROY_GROW_EFFECT: gWorld.GetEffectManager()->DestroyEffect(EEEffectHandle{(uint32_t)theUnit->mGrowTime}); return 0;
    case EE_UNITS_UCP_CAN_CONVERT_CAPTURE: EECombatCapture(EE_COMBAT_TAG('C', 'B', 'C', 'N'), *EEUcObject<EeCombatCanConvertIn>(inA), *EEUcObject<EeCombatCanConvertOut>((uint64_t)inB)); return 0;
    // the transports' bodies' (ee_units ucx_transports.rs, ucx_view.rs; EE_UNITS_UCX_*: EEUnitClassTransports.cpp's host until units round 14)
    case EE_UNITS_UCX_HEIGHT_AT: f[0] = theClass->GetHeightAt(theUnit, GE3DPoint(f[0], f[1], f[2])); return 0;
    case EE_UNITS_UCX_TOTAL_POPULATION: return (long)ee_units_player_econ(EEPlayerRefs(theUnit->mPlayer), EE_UNITS_ECON_TOTAL_POPULATION, NULL, false, false, 0, 0, 0, 0.0f, NULL);
    case EE_UNITS_UCX_UNLOAD_COST: return gFortressUnloadCost;
    case EE_UNITS_UCX_SET_POWER: theUnit->SetPower((long)inB); return 0;
    case EE_UNITS_UCX_UNLOAD_EVENT: theUnit->mPlayer->mEvents.AddEvent(U2DPoint<long>((long)inB, (long)inC), 2, theUnit->GetPlayer(), 0x274e, false); return 0;
    case EE_UNITS_UCX_DESTINATION: EEUcObject<EEUnitGoal>(inA)->GetDestination(theUnit, *reinterpret_cast<GE3DPoint*>(f)); return 0;
    // the buildings' bodies' (ee_units ucb_release.rs, ucb_gate.rs, ucb_view.rs; EE_UNITS_UCB_*: EEUnitClassBuildings.cpp's host until units round 14)
    case EE_UNITS_UCB_R_VOLCANO_CLASS: return USingleton<EECalamityManager>::GetInstance()->GetCalamityClass(9, *EEUcObject<EECalamityClass*>(inA));   // uc_rest.rs EruptVolcano
    case EE_UNITS_UCB_R_VOLCANO_VERIFY: ESVerify(__FILE__, 261, "EECalamityManager::Instance()->FindCalamityClass(keectVolcano, theVolcanoClass)"); return 0; // the original assert text (provisional names here)
    case EE_UNITS_UCB_R_RANDOM_LOCATION: EEUcObject<EECalamityClass>(inA)->GetRandomLocation(GE3DPoint(f[0], f[1], f[2]), *reinterpret_cast<GE3DPoint*>(f)); return 0;
    case EE_UNITS_UCB_R_ATTACK_GROUND: ee_units_unit_set_goal((uint64_t)(uintptr_t)theUnit, (uint64_t)(uintptr_t)EEUGRust::NewAttackGround(*reinterpret_cast<GE3DPoint*>(f), false), 0, (int32_t)0); return 0;
    // the gates' (ucb_gate.rs)
    case EE_UNITS_UCB_UNITS_VEC: return EEObj(&sUcbUnits[inB]);
    case EE_UNITS_UCB_TILES_VEC: return EEObj(&sUcbTiles[inB]);
    case EE_UNITS_UCB_UNITS_SIZE: return EEUcObject<std::vector<EEUnit*> >(inA)->size();
    case EE_UNITS_UCB_UNITS_AT: return EEObj((*EEUcObject<std::vector<EEUnit*> >(inA))[(size_t)inB]);
    case EE_UNITS_UCB_UNITS_CLEAR: EEUcObject<std::vector<EEUnit*> >(inA)->clear(); return 0;
    case EE_UNITS_UCB_GATE_TILES_CLEAR: EEUcObject<std::vector<U2DPoint<long> > >(inA)->clear(); return 0;
    case EE_UNITS_UCB_TILES_SIZE: return EEUcObject<std::vector<U2DPoint<long> > >(inA)->size();
    case EE_UNITS_UCB_TILE_X: return (*EEUcObject<std::vector<U2DPoint<long> > >(inA))[(size_t)inB].mX;
    case EE_UNITS_UCB_TILE_Y: return (*EEUcObject<std::vector<U2DPoint<long> > >(inA))[(size_t)inB].mY;
    case EE_UNITS_UCB_TECH_CLASS: return EEObj(gUnitClassTable[EEUcObject<EEPlayer>(inA)->mTechnologies->Get((long)inB)->mData->mUnitClass]);
    case EE_UNITS_UCB_REPLACE_UNIT: return EEObj(EEReplaceUnit(theOther, (long)inB, EEUcObject<EEUnitClass>((uint64_t)inC)));
    case EE_UNITS_UCB_SET_GATE_DIRECTION_OF: if (theOther->mGateDirection != ((unsigned long)inB)) theOther->mGateDirection = ((unsigned long)inB); return 0;
    case EE_UNITS_UCB_POSITION_OF: EEUcObject<EEUnit>(inA)->GetComplexUnit()->GetPosition(*reinterpret_cast<GE3DPoint*>(f)); return 0;
    case EE_UNITS_UCB_MESH_Z: f[0] = ::gWorld.GetMap()->mTerrainMesh.GetMeshZ(f[0], f[1]); return 0;
    case EE_UNITS_UCB_SET_LOCATION_OF: EEUcObject<EEUnit>(inA)->GetComplexUnit()->SetLocation(*reinterpret_cast<GE3DPoint*>(f), true); return 0;
    case EE_UNITS_UCB_START_ACTION_OF: ee_units_cu_body(EE_UNITS_CU_DO_START_ACTION, EEUcObject<EEUnit>(inA)->GetComplexUnit(), (long)inB, 0, 0); return 0;
    case EE_UNITS_UCB_SET_HEALTH: EEUcObject<EEUnit>(inA)->SetHitPoints(UMFloatToLong(EEUcObject<EEUnit>(inA)->GetStats()->mMaxHitPoints * f[0])); return 0;
    case EE_UNITS_UCB_IN_EDITOR: return gUIManager->mInScenarioEditor && !gWorld.mGameScreenActive;
    case EE_UNITS_UCB_FLUSH_PLACEMENTS: ::gWorld.FlushQueuedPlacements(); return 0;
    case EE_UNITS_UCB_ADD_PENDING: EEUcObject<EEPlayer>(inA)->AddPendingUnits(0, true); return 0;
    case EE_UNITS_UCB_REMOVE_KILLED: ee_rts_player_remove_killed_units(EEUcObject<EEPlayer>(inA)); return 0;
    case EE_UNITS_UCB_SPACE_GATES:
        return EEUcObject<EEPlayer>(inA)->mTechnologies->Get(kTechGateSpace)->GetIsAvailable() && EEUcObject<EEUnitClass>((uint64_t)inB)->GetUnitType() != kUnitTypeGatePalisades;
    case EE_UNITS_UCB_ENERGY_WALL: EECreateSpaceGateEnergyWall(EEUnitCast<EEComplexUnit>(EEUcObject<EEUnit>(inA))); return 0;
    case EE_UNITS_UCB_LOCATION_MATRIX_OF: *EEUcObject<GETransformation>((uint64_t)inB) = theOther->mPhysicalModel.GetLocation(); return 0;
    case EE_UNITS_UCB_SET_COLOR: theOther->SetColor(inB != 0 ? GEColor(0.0f, 1.0f, 0.0f) : GEColor(1.0f, 1.0f, 1.0f)); return 0;
    case EE_UNITS_UCB_SET_TINTED: theOther->SetIsTinted(inB != 0); return 0;
    case EE_UNITS_UCB_FIT_ON_UNIT: return EEDoesWallGateFitOnUnit(theOther, (long)(int32_t)inB, (long)(int32_t)(inB >> 32), *EEUcObject<std::vector<EEUnit*> >((uint64_t)inC));
    case EE_UNITS_UCB_MAP_TILE: return EEObj(::gWorld.GetMap()->GetTile((long)inB, (long)inC));
    case EE_UNITS_UCB_TARGET_BUILDING:
        return EEUcObject<EEUnit>(inA)->mUnitClass->IsLandBuilding() && EEUcObject<EEUnit>(inA)->mHitPoints > 0 && ee_units_uu_targetable(0, EEObj(EEUcObject<EEUnit>(inA)->GetUnitClass()), 0);
    case EE_UNITS_UCB_SORT_UNIQUE: EESortUnique(*EEUcObject<std::vector<U2DPoint<long> > >(inA), std::less<U2DPoint<long> >(), std::equal_to<U2DPoint<long> >()); return 0;
    case EE_UNITS_UCB_NEXT_WAYPOINT: return ee_units_waypoints_start(theUnit->mWaypoints.mList, &(*reinterpret_cast<GE3DPoint*>(f)).mX, NULL);
    case EE_UNITS_UCB_LOCATION_YAW: theUnit->mPhysicalModel.GetLocation().ConvertToOrientation(*reinterpret_cast<GEOrientation*>(f)); return 0;
    case EE_UNITS_UCB_HUMAN_OF: return theOther->GetPlayer()->IsHuman();
    case EE_UNITS_UCB_QUEUE_SHIFT_MODE: return theUnit->mGoalQueues[(size_t)inB].GetUnit()->mPlayer->mShiftMode;
    case EE_UNITS_UCB_SET_EXITING: theUnit->SetExitingUnitID((unsigned long)inB); return 0;
    case EE_UNITS_UCB_CLEAR_QUEUE0: theOther->mGoalQueues[0].Clear(); return 0;
    case EE_UNITS_UCB_QUEUE_FRONT_OF: return EEObj(theOther->mGoalQueues[(size_t)inB].GetFront());
    case EE_UNITS_UCB_EXPLORE_CAST: return EEObj(EEExploreGoalCast(EEUcObject<EEUnitGoal>(inA)));
    case EE_UNITS_UCB_ATTACK_CAST: return EEObj(EEAttackUnitCast(EEUcObject<EEUnitGoal>(inA)));
    case EE_UNITS_UCB_HAS_LOCATION: return EEGoalHasLocation(EEUcObject<EEUnitGoal>(inA));
    case EE_UNITS_UCB_PLAYER_HUMAN_OF: return theOther->mPlayer->IsHuman();
    case EE_UNITS_UCB_TAGS_EMPTY: return EEUcObject<EETagPointList>(inA)->mPoints.empty();
    case EE_UNITS_UCB_TAGS_SCALE_STATS: EEUcObject<EETagPointList>(inA)->Scale(*EEUcObject<GETransformation>((uint64_t)inB), theUnit->mStats->GetScale()); return 0;
    case EE_UNITS_UCB_TAG0_POINT: EEUcObject<EETagPointList>(inA)->mPoints[0]->GetPoint(EEUcObject<EEComplexUnit>((uint64_t)inB)->mPhysicalModel.GetFrame(), *EEUcObject<GETransformation>((uint64_t)inC), *reinterpret_cast<GE3DPoint*>(f)); return 0;
    case EE_UNITS_UCB_SET_CARGO_SCALE: theOther->mPhysicalModel.SetScale(theOther->mStats->GetScale() * ((f[0] * 0.5f) / theOther->mUnitClass->GetCruiseAltitude() + 0.5f)); return 0;
    case EE_UNITS_UCB_TILE_FREE: return EEIsTileFree(theOther, (unsigned long)inB, (unsigned long)inC);
    case EE_UNITS_UCB_NEW_UNLOAD_TRANSPORT: return EEObj(EEUGRust::NewUnloadTransport(theOther, (long)inB, (long)inC, false));
    case EE_UNITS_UCB_FACING_QUARTER: return EEGetUnitFacingQuarter(theUnit);
    case EE_UNITS_UCB_SET_FACING: theUnit->SetFacing((unsigned long)inB); return 0;
    case EE_UNITS_UCB_UPDATE_TURRETS:
        if (theUnit->GetModel()->GetNumParts() != 0)
            theUnit->mUnitClass->TurnTurrets(theUnit);
        return 0;
    case EE_UNITS_UCB_GOAL_WORK: theUnit->mGoalState->Work(theUnit); return 0;
    case EE_UNITS_UCB_FACING_QUARTER_AT: return (long)ee_units_ucn_facing(2, (int32_t)((long)inB), (int32_t)((long)inC));
    case EE_UNITS_UCB_TILES_CLEAR: EEUcObject<std::vector<EETileCoordinate>>(inA)->clear(); return 0;
    // the air classes' bodies' (ee_units uca_air.rs, uca_view.rs; EE_UNITS_UCA_*: EEUnitClassAir.cpp's host until units round 14; the closest tile is Rust's cell, its address in inA; the fighters' technologies in inC)
    case EE_UNITS_UCA_HAS_LOCATION: return EEGoalHasLocation(EEUcObject<EEUGRust>(inA));
    case EE_UNITS_UCA_GOAL_CAST: return EEObj(EERustGoalCast(EEUcObject<EEUGRust>(inA), (EEUnitGoalKind)inB));
    case EE_UNITS_UCA_LOCATION_POINT: (*reinterpret_cast<GE3DPoint*>(f)) = EEUnitGoal::PointOf(ee_units_goal_location_point_any(EEUcObject<EEUGRust>(inA)->Base())); return 0;
    case EE_UNITS_UCA_PATROL_TILE_X: return EEUcObject<EEUGRust>(inA)->GetPatrolTarget()->GetTileX();
    case EE_UNITS_UCA_PATROL_TILE_Y: return EEUcObject<EEUGRust>(inA)->GetPatrolTarget()->GetTileY();
    case EE_UNITS_UCA_EXPLORE_CENTER: EEUcObject<EEUGRust>(inA)->GetExploreTileCenter((*reinterpret_cast<GE3DPoint*>(f))); return 0;
    case EE_UNITS_UCA_GOAL_STEP: EEUcObject<EEUGRust>(inA)->Step(theUnit); return 0;
    case EE_UNITS_UCA_GROUND_TARGET: (*reinterpret_cast<GE3DPoint*>(f)) = EEUcObject<EEUGRust>(inA)->GetGroundTarget(); return 0;
    case EE_UNITS_UCA_GOAL_LOCATION: EEUcObject<EEUGRust>(inA)->GetGoalLocation((*reinterpret_cast<GE3DPoint*>(f))); return 0;
    case EE_UNITS_UCA_ATTACK_TARGET: return EEObj(EEUcObject<EEUGRust>(inA)->GetAttackTarget());
    case EE_UNITS_UCA_FIND_DROP: return EEObj(EECombatFindDropLocation(theUnit, NULL, (*reinterpret_cast<GE3DPoint*>(f))));
    case EE_UNITS_UCA_GET_TILE: return EEObj(::gWorld.mMap->GetTile((long)inB, (long)inC));
    case EE_UNITS_UCA_CLOSEST_TILE: return EEObj(::gWorld.mMap->GetClosestTile(&(*reinterpret_cast<GE3DPoint*>(f)), EEUcObject<long>(inA), EEUcObject<long>(inA) + 1));
    case EE_UNITS_UCA_TILE_HEIGHT_OF: f[0] = EEUcObject<EEMapTile>(inA)->GetHeight(); return 0;
    case EE_UNITS_UCA_HOME_LOAD: (long)ee_units_cu_body(EE_UNITS_CU_DO_LOAD_CARGO, theUnit->mHomeBase, (int64_t)(uintptr_t)theUnit, 1, 0); return 0;
    case EE_UNITS_UCA_FIND_TARGET_NEAR: return EEObj(EEFindTargetNear(theUnit, (long)inB, (long)inC, f[0]));
    case EE_UNITS_UCA_SET_ATTACK_TARGET: EEUcObject<EEUGRust>(inA)->SetAttackTarget(EEUcObject<EEUnit>((uint64_t)inB)); return 0;
    case EE_UNITS_UCA_GOAL_B1C: return EEUcObject<EEUGRust>(inA)->GetB1C();
    case EE_UNITS_UCA_NEW_LOCATION: return EEObj(EEUGRust::NewLocation(f[0], f[1], f[2], inB != 0, true, false, 0.0f, false, false));
    case EE_UNITS_UCA_SET_GOAL: ee_units_unit_set_goal((uint64_t)(uintptr_t)theUnit, (uint64_t)(uintptr_t)EEUcObject<EEUGRust>(inA), 0, (int32_t)0); return 0;
    case EE_UNITS_UCA_GOAL_START_ACTION: return EEUcObject<EEUGRust>(inA)->GetStartAction();
    case EE_UNITS_UCA_NEXT_WAYPOINT: return ee_units_waypoints_start(theUnit->mWaypoints.mList, &(*reinterpret_cast<GE3DPoint*>(f)).mX, NULL);
    case EE_UNITS_UCA_HEIGHT_AT: f[0] = theClass->GetHeightAt(theUnit, GE3DPoint(f[0], f[1], f[2])); return 0;
    case EE_UNITS_UCA_SET_CONTACT: if (theUnit->mInitialContactLocation != ((*reinterpret_cast<GE3DPoint*>(f)))) theUnit->mInitialContactLocation = ((*reinterpret_cast<GE3DPoint*>(f))); return 0;
    case EE_UNITS_UCA_ATTACK_GROUND_GOAL: ee_units_unit_set_goal((uint64_t)(uintptr_t)theUnit, (uint64_t)(uintptr_t)EEUGRust::NewAttackGround((*reinterpret_cast<GE3DPoint*>(f)), EEUcObject<EEUGRust>(inA)->GetB1C()), 0, (int32_t)0); return 0;
    case EE_UNITS_UCA_CONTACT_DIFFERS: return theUnit->mInitialContactLocation != (*reinterpret_cast<GE3DPoint*>(f));
    case EE_UNITS_UCA_HIT_DISTANCE: f[0] = EECombatHitDistanceSquared(theUnit, EEUcObject<EEUnit>(inA), -10000.0f, -10000.0f); return 0;
    case EE_UNITS_UCA_DESTINATION: EEUcObject<EEUGRust>(inA)->GetDestination(theUnit, (*reinterpret_cast<GE3DPoint*>(f))); return 0;
    case EE_UNITS_UCA_AIRPLANE_MODEL: return theClass->mPhysicsModel != NULL && theClass->mPhysicsModel->IsAirplane();
    case EE_UNITS_UCA_COMPUTE_ROLL: theUnit->SetF220(ee_units_pm_compute_roll((int32_t)theClass->mPhysicsModel->mKind, theUnit, f[0])); return 0;
    case EE_UNITS_UCA_ANGULAR_VELOCITY: (*reinterpret_cast<GE3DPoint*>(f)) = GE3DPoint(theUnit->mAngularVelocity.GetYaw(), theUnit->mAngularVelocity.GetPitch(), theUnit->mAngularVelocity.GetRoll()); return 0;
    case EE_UNITS_UCA_SET_ANGULAR_VELOCITY: theUnit->mAngularVelocity = GEOrientation(f[0], f[1], f[2]); return 0;
    case EE_UNITS_UCA_LOCATION_MATRIX: *EEUcObject<GETransformation>(inA) = theUnit->mPhysicalModel.GetLocation(); return 0;
    case EE_UNITS_UCA_STATS_SCALE: f[0] = theUnit->GetStats()->GetScale(); return 0;
    case EE_UNITS_UCA_TAG_LIST: return EEObj(theUnit->GetModel()->mTagPoints[theUnit->mAnimation]);
    case EE_UNITS_UCA_TAG_COUNT: return EEUcObject<EETagPointList>(inA)->mPoints.size();
    case EE_UNITS_UCA_TAG_OFFSET: EEUcObject<EETagPointList>(inA)->mPoints[theUnit->mWeaponTagPoint]->GetOffset(theUnit->mPhysicalModel.GetFrame(), (*reinterpret_cast<GE3DPoint*>(f))); return 0;
    case EE_UNITS_UCA_FIGHTER_USABLE: return ::gWorld.mPlayers[inB]->mTechnologies->Get(inC)->GetIsAvailable() && ::gWorld.mPlayers[inB]->mTechnologies->Get(inC)->mIsAllowed;
    case EE_UNITS_UCA_FIGHTER_CLASS: return ::gWorld.mPlayers[inB]->mTechnologies->Get(inC)->mData->mUnitClass;
    case EE_UNITS_UCA_CLASS_AT: return EEObj(gUnitClassTable[(size_t)inB]);
    case EE_UNITS_UCA_CREATE_CARRIED: return EEObj(EEUcObject<EEUnitClass>(inA)->CreateUnitAt(*EEUcObject<GETransformation>((uint64_t)inB), (long)inC, 0, theUnit)->mComplexUnit);
    case EE_UNITS_UCA_POSITION: theUnit->GetPosition((*reinterpret_cast<GE3DPoint*>(f))); return 0;
    case EE_UNITS_UCA_CONVERT: return EEObj(EEConvertUnit(theUnit, 0, 0));
    case EE_UNITS_UCA_SET_ORIENTATION: theUnit->mOrientation = GEOrientation(f[0], f[1], f[2]); return 0;
    }
    return 0;
}

// out of line from ee/EEUnit.h (its Rust function headers stay out of it)
EEUnitClass::EEUnitClass(long inIsComplex, EEUnitClassRecord* inRecord, EEPhysicsModel* inPhysicsModel) { ee_units_uc_class(EE_UNITS_UC_DO_CONSTRUCT, this, inRecord, inIsComplex, inPhysicsModel); }
EEUnitAction* EEUnitClass::FindAction(long inKey) { return reinterpret_cast<EEUnitAction*>(static_cast<uintptr_t>( ee_units_script_find(reinterpret_cast<uintptr_t>(this->mAIScript), (int32_t)inKey))); }
void EEUnitClass::UnitRemoved() { ee_units_uc_rest(EE_UNITS_UC_DO_R_UNIT_REMOVED, this, NULL, 0, 0, 0, NULL); }
void EEUnitClass::LoadClassMedia() { ee_units_uc_call(EE_UNITS_UC_DO_LOAD_CLASS_MEDIA, this, NULL, 0, 0, 0, NULL, NULL); }
void EEUnitClass::UnloadClassMedia() { ee_units_uc_call(EE_UNITS_UC_DO_UNLOAD_CLASS_MEDIA, this, NULL, 0, 0, 0, NULL, NULL); }
EEUnitClass::~EEUnitClass() { ee_units_uc_call(EE_UNITS_UC_DO_DESTROY, this, NULL, 0, 0, 0, NULL, NULL); }
void EEUnitClass::LocationToTile(const GE3DPoint& inLocation, long& outX, long& outY) { ee_units_uck_dispatch(EE_UNITS_BODY_LOCATION_TO_TILE, this, NULL, H(&inLocation), (int64_t)H(&outX), (int64_t)H(&outY), NULL); }
void EEUnitClass::GateReplaced(EEUnit* inGate, EEUnit* inUnit) { ee_units_uck_dispatch(EE_UNITS_BODY_GATE_REPLACED, this, NULL, H(inGate), (int64_t)H(inUnit), 0, NULL); }
float EEUnitClass::GetHeightAt(EEComplexUnit* inUnit, const GE3DPoint& inLocation) { return ee_units_ucn_height_at(H(this), H(inUnit), inLocation.mX, inLocation.mY, inLocation.mZ); }
EEUnit* EEUnitClass::CreateUnit(long inX, long inY, long inPlayer, bool inIsFoundation, EEUnit* inCreator) { return (EEUnit*)(uintptr_t)ee_units_uck_dispatch(EE_UNITS_BODY_CREATE_UNIT, this, NULL, H(inCreator), (int64_t)(uint32_t)inX | (int64_t)((uint64_t)(uint32_t)inY << 32), (int64_t)inPlayer * 2 + inIsFoundation, NULL); }
EEUnit* EEUnitClass::CreateUnitAt(GETransformation& inTransformation, long inPlayer, bool inIsFoundation, EEUnit* inCreator) { return (EEUnit*)(uintptr_t)ee_units_uck_dispatch(EE_UNITS_BODY_CREATE_UNIT_AT, this, NULL, H(inCreator), (int64_t)H(&inTransformation), (int64_t)inPlayer * 2 + inIsFoundation, NULL); }
EEUnit* EEUnitClass::CreateUnitAtTile(EEPlayer* inPlayer, long inX, long inY, EEMap* inMap, float inHeading) { return (EEUnit*)ee_units_uc_create_at(this, inPlayer, (float)(unsigned long)inX + 0.5f, (float)(unsigned long)inY + 0.5f, (uint32_t)inX, (uint32_t)inY, inMap, inHeading); }
EEUnit* EEUnitClass::CreateUnitAtPoint(EEPlayer* inPlayer, float inX, float inY, EEMap* inMap, float inHeading) { return (EEUnit*)ee_units_uc_create_at(this, inPlayer, inX, inY, UMFloorUnsigned(inX), UMFloorUnsigned(inY), inMap, inHeading); }
void EEUnitClass::Flee(EEComplexUnit* inUnit) { ee_units_mv_flee(H(this), H(inUnit)); }
void EEUnitClass::GetSurroundingTiles(EEComplexUnit* inUnit, std::vector<EETileCoordinate>& outTiles, long inCorners, bool inAppend) { ee_units_ucn_surrounding_tiles(H(this), H(inUnit), H(&outTiles), (int32_t)inCorners, inAppend); }
bool EEUnitClass::IsLandBuilding() { return ee_units_uck_dispatch(EE_UNITS_BODY_IS_LAND_BUILDING, this, NULL, 0, 0, 0, NULL) != 0; }
bool EEUnitClass::IsPartLeftOut(EEComplexUnit* inUnit) { return ee_units_uck_dispatch(EE_UNITS_BODY_IS_PART_LEFT_OUT, this, inUnit, 0, 0, 0, NULL) != 0; }
bool EEUnitClass::FliesOver() { return ee_units_uck_dispatch(EE_UNITS_BODY_FLIES_OVER, this, NULL, 0, 0, 0, NULL) != 0; }
bool EEUnitClass::IsPickable() { return ee_units_uck_dispatch(EE_UNITS_BODY_IS_PICKABLE, this, NULL, 0, 0, 0, NULL) != 0; }


bool EEUnitClass::CanMoveOnTerrain(EEUnit* inUnit, long inTerrainType) { return ee_units_cls_can_move_on_terrain(this, inUnit != NULL ? inUnit->mStats : NULL, (int32_t)inTerrainType) != 0; }
void EEUnitClass::RouteDockWaypoint(EEComplexUnit* inUnit) { ee_units_ucn_route_dock_waypoint(H(this), H(inUnit)); }
bool EEUnitClass::FacesTarget(EEComplexUnit* inUnit, EEUnit* inTarget, bool inUseTolerance) { return ee_units_ucn_faces_target(H(this), H(inUnit), H(inTarget), inUseTolerance); }
bool EEUnitClass::FacesPoint(EEComplexUnit* inUnit, const GE3DPoint& inLocation, bool inUseTolerance) { return ee_units_ucn_faces_point(H(this), H(inUnit), inLocation.mX, inLocation.mY, inUseTolerance); }
bool EEUnitClass::IsDropSite() { return ee_units_uc_is(H(this), EE_UNITS_UC_IS_DROP_SITE); }
bool EEUnitClass::IsCrusader() { return ee_units_uc_is(H(this), EE_UNITS_UC_IS_CRUSADER); }
bool EEUnitClass::IsTransport() { return ee_units_uc_is(H(this), EE_UNITS_UC_IS_TRANSPORT); }
bool EEUnitClass::IsAirBase() { return ee_units_uc_is(H(this), EE_UNITS_UC_IS_AIR_BASE); }
bool EEUnitClass::IsPriest() { return ee_units_uc_is(H(this), EE_UNITS_UC_IS_PRIEST); }
float EEUnitClass::GetElevationFactor(EEComplexUnit* inUnit, EEComplexUnit* inTarget) { return ee_units_uc_rest_f(EE_UNITS_UC_DO_R_ELEVATION_FACTOR, this, inUnit, H(inTarget), 0.0f, 0.0f, 0.0f); }
bool EEUnitClass::CanEnter(EEUnitClass* inClass) { return ee_units_cls_can_enter(this, inClass) != 0; }
void EEUnitClass::ReleaseUnitClasses() { ee_units_uc_rest(EE_UNITS_UC_DO_R_RELEASE_CLASSES, NULL, NULL, 0, 0, 0, NULL); }
void EEUnitClass::CreateUnitClasses() { ee_units_uc_class(EE_UNITS_UC_DO_CREATE_UNIT_CLASSES, NULL, NULL, 0, NULL); }
long EEUnitClass::GetPassableFlags(EEUnit* inUnit) { return ee_units_cls_passable_flags(this, inUnit != NULL ? inUnit->mStats : NULL); }
long EEUnitClass::GetNumGoalQueues() { return ee_units_cls_num_goal_queues(this); }
void EEUnitClass::GetClassesInSet(unsigned long inSet, std::vector<EEUnitClass*>& outClasses) { ee_units_uc_call(EE_UNITS_UC_DO_CLASSES_IN_SET, NULL, NULL, H(&outClasses), inSet, 0, NULL, NULL); }
void EEUnitClass::RegeneratePower(EEComplexUnit* inUnit) { ee_units_st_power(H(this), H(inUnit)); }
void EEUnitClass::LevelGround(GETerrainMesh* inMesh, unsigned long inX, unsigned long inY, float* outZ) { ee_units_lv_level_ground(H(this), H(inMesh), inX, inY, outZ); }
void EEUnitClass::MoveToTileCentre(EEComplexUnit* inUnit) { ee_units_uc_call(EE_UNITS_UC_DO_MOVE_TO_TILE_CENTRE, this, inUnit, 0, 0, 0, NULL, NULL); }
void EEUnitClass::ReplantFarm(EEComplexUnit* inUnit, EEPlayer* inPlayer) { ee_units_uc_call(EE_UNITS_UC_DO_REPLANT_FARM, this, inUnit, H(inPlayer), 0, 0, NULL, NULL); }
void EEUnitClass::CreateRemainsUnit(EEComplexUnit* inUnit) { ee_units_uc_call(EE_UNITS_UC_DO_CREATE_REMAINS_UNIT, this, inUnit, 0, 0, 0, NULL, NULL); }
void EEUnitClass::TurnTurrets(EEComplexUnit* inUnit) { ee_units_uc_call(EE_UNITS_UC_DO_TURN_TURRETS, this, inUnit, 0, 0, 0, NULL, NULL); }
EEAIContinent* EEUnitClass::GetContainerContinent(EEComplexUnit* inUnit, EEComplexUnit* inTarget) { return (EEAIContinent*)(uintptr_t)ee_units_uc_rest(EE_UNITS_UC_DO_R_CONTAINER_CONTINENT, this, inUnit, H(inTarget), 0, 0, NULL); }
void EEUnitClass::AddToRegion(EEUnit* inUnit) { ee_units_uck_dispatch(EE_UNITS_BODY_ADD_TO_REGION, this, NULL, H(inUnit), 0, 0, NULL); }
void EEUnitClass::AddToTile(EEUnit* inUnit) { ee_units_uck_dispatch(EE_UNITS_BODY_ADD_TO_TILE, this, NULL, H(inUnit), 0, 0, NULL); }
bool EEUnitClass::HasArrived(EEComplexUnit* inUnit, float inValue) { return ee_units_ucn_has_arrived(H(this), H(inUnit), inValue); }
void EEUnitClass::UnitDamaged(EEComplexUnit* inUnit, EEComplexUnit* inAttacker, long inDamage) { ee_units_st_unit_damaged(H(this), H(inUnit)); }
void EEUnitClass::RemoveFromRegion(EEUnit* inUnit) { ee_units_uck_dispatch(EE_UNITS_BODY_REMOVE_FROM_REGION, this, NULL, H(inUnit), 0, 0, NULL); }
void EEUnitClass::RemoveFromTile(EEUnit* inUnit) { ee_units_uck_dispatch(EE_UNITS_BODY_REMOVE_FROM_TILE, this, NULL, H(inUnit), 0, 0, NULL); }
long EEUnitClass::EvaluateCondition(EEComplexUnit* inUnit, unsigned long inEvent) { return (long)ee_units_uck_call(EE_UNITS_UCK_DO_EVALUATE_CONDITION, this, inUnit, 0, (int64_t)inEvent, 0, 0.0f); }
void EEUnitClass::LoadButtons(EEPlayer* inPlayer) { ee_units_uc_call(EE_UNITS_UC_DO_LOAD_BUTTONS, this, NULL, H(inPlayer), 0, 0, NULL, NULL); }
void EEUnitClass::LoadMedia(EEPlayer* inPlayer) { ee_units_uck_dispatch(EE_UNITS_BODY_LOAD_MEDIA, this, NULL, H(inPlayer), 0, 0, NULL); }
bool EEUnitClass::LaunchProjectile(EEComplexUnit* inUnit, const GE3DPoint& inLocation) { return ee_units_uck_dispatch(EE_UNITS_BODY_LAUNCH_PROJECTILE, this, inUnit, H(&inLocation), 0, 0, NULL) != 0; }
void EEUnitClass::UnloadButtons(EEPlayer* inPlayer) { ee_units_uc_call(EE_UNITS_UC_DO_UNLOAD_BUTTONS, this, NULL, H(inPlayer), 0, 0, NULL, NULL); }
void EEUnitClass::UnloadMedia(EEPlayer* inPlayer) { ee_units_uck_dispatch(EE_UNITS_BODY_UNLOAD_MEDIA, this, NULL, H(inPlayer), 0, 0, NULL); }


void EEUnitClass::NextWaypoint(EEComplexUnit* inUnit) { ee_units_mv_next_waypoint(H(this), H(inUnit)); }
void EEUnitClass::FindPath(EEComplexUnit* inUnit) { ee_units_mv_find_path(H(this), H(inUnit)); }
bool EEUnitClass::CheckGroundImpact(EEComplexUnit* inUnit) { return ee_units_uck_dispatch(EE_UNITS_BODY_CHECK_GROUND_IMPACT, this, inUnit, 0, 0, 0, NULL) != 0; }
bool EEUnitClass::CheckWaterImpact(EEComplexUnit* inUnit) { return ee_units_uck_dispatch(EE_UNITS_BODY_CHECK_WATER_IMPACT, this, inUnit, 0, 0, 0, NULL) != 0; }
void EEUnitClass::FilterLoadable(std::vector<EEComplexUnit*>* ioUnits, EEComplexUnit* inTransport, std::vector<EEComplexUnit*>* outRejected) { ee_units_ucn_filter_loadable(H(this), H(ioUnits), H(inTransport), H(outRejected)); }
void EEUnitClass::FindUnloadTiles(EEComplexUnit* inTransport, U2DPoint<long>* inDestination, U2DPoint<long>* outUnloadTile, U2DPoint<long>* outFirstCargoTile, U2DPoint<long>* outTile) { ee_units_ucn_unload_tiles(H(this), H(inTransport), (const long(*)[2])inDestination, (long(*)[2])outUnloadTile, (long(*)[2])outFirstCargoTile, (long(*)[2])outTile); }
EEUnit* EEUnitClass::FindStorage(EEComplexUnit* inUnit, bool inAnyStorage) { return (EEUnit*)(uintptr_t)ee_units_ucn_find_storage(H(this), H(inUnit), inAnyStorage); }
bool EEUnitClass::HasGatherPoint(EEComplexUnit* inUnit, EEUnit* inResource) { return ee_units_ucn_has_gather_point(H(this), H(inUnit), H(inResource)); }
EEUnit* EEUnitClass::FindResourceOfKind(EEComplexUnit* inUnit, EEUnit* inCenter, EEUnit* inResource, long inRange, unsigned long inKind, std::vector<EEUnit*>* ioUnits, bool inFarms) { return (EEUnit*)(uintptr_t)ee_units_ucn_resource_of_kind(H(this), (uint32_t)this->mCategory, H(inUnit), H(inCenter), H(inResource), (int32_t)inRange, (uint32_t)inKind, H(ioUnits), inFarms); }
EEComplexUnit* EEUnitClass::GetSecondPart(EEComplexUnit* inGate) { return (EEComplexUnit*)(uintptr_t)ee_units_uc_rest(EE_UNITS_UC_DO_R_SECOND_PART, this, NULL, H(inGate), 0, 0, NULL); }
EEComplexUnit* EEUnitClass::GetFourthPart(EEComplexUnit* inGate) { return (EEComplexUnit*)(uintptr_t)ee_units_uc_rest(EE_UNITS_UC_DO_R_FOURTH_PART, this, NULL, H(inGate), 0, 0, NULL); }
EEComplexUnit* EEUnitClass::GetPart(EEComplexUnit* inGate, long inIndex) { return (EEComplexUnit*)(uintptr_t)ee_units_ucn_gate_part(H(this), H(inGate), inIndex); }
void EEUnitClass::ProjectileUpdate(EEComplexUnit* inUnit) { EECombatShotStep(EE_COMBAT_SHOT_PROJECTILE, true, EE_COMBAT_SO_PROJECTILE_UPDATE, this, inUnit); }
EEComplexUnit* EEUnitClass::GetLastLinked(EEComplexUnit* inUnit) { return (EEComplexUnit*)(uintptr_t)ee_units_uc_rest(EE_UNITS_UC_DO_R_LAST_LINKED, this, NULL, H(inUnit), 0, 0, NULL); }


// ---- the kinds' free functions other lanes call (EEUnitClassPeople, Transports, Air and Buildings.cpp until units
// round 15; their bodies are Rust: ucp_people.rs, uc_rest.rs, uca_air.rs, cls_building.rs, ucb_gate.rs)

// the default epoch media (EERules.cpp EEDefaultEpochMedia) name these rows
static_assert(kSoundLightning == 0x176 && kSoundThunder2 == 0x1ba && kGraphicEffectLightningUnit == 0x15 &&
              kGraphicEffectDustEffect == 0xab && kGraphicEffectDisintegrationAreaEffectIntermediate == 0xec,
              "EERules.cpp's epoch media rows");

// 0x4c8fa4 (.data, a word): the faith a teleporter spends per full unload (provisional name)
unsigned short gFortressUnloadCost = 100;

// Researches a tech on a unit; if that kills it, the epoch's lightning or disintegration effects and thunder
void EEPlayUnitEffect(EEComplexUnit* inUnit, long inEffect) { ee_units_ucp_call(EE_UNITS_UCP_DO_PLAY_UNIT_EFFECT, NULL, inUnit, 0, inEffect); }

// 0x20d571: the faith a conversion by a unit costs: the world table's entry 46, at most the unit's own power
long EEGetConversionCost(EEComplexUnit* inUnit)
{
    return EECombatConversionCost(EeCombatConversionCostIn{(int32_t)gWorldTable.GetLongValue(kWorldConversionFaithCost),
                                                           (int32_t)inUnit->mStats->mPower});
}

// 0x20da86: whether a priest can convert a target now; outFlag is set when the target is shielded
bool EECanConvert(EEComplexUnit* inPriest, EEComplexUnit* inTarget, bool& outFlag) { return ee_units_ucp_can_convert(inPriest, inTarget, &outFlag); }

// Whether a tile is on the map, not cliff, deep water or space, and not on the map edge
bool EEIsTileFree(EEComplexUnit* inUnit, unsigned long inX, unsigned long inY)
{
    return ee_units_uc_rest(EE_UNITS_UC_DO_R_TILE_FREE, NULL, inUnit, 0, (int64_t)inX, (int64_t)inY, NULL) != 0;
}

// 0x20ebda / 0x20ed11: the map quarter (0..3) a tile (the unit's) faces
long EEGetFacingQuarter(long inX, long inY) { return ee_units_ucn_facing(2, (int32_t)inX, (int32_t)inY); }
long EEGetUnitFacingQuarter(EEComplexUnit* inUnit) { return (long)ee_units_ucn_facing(2, (int32_t)(inUnit->GetTileX()), (int32_t)(inUnit->GetTileY())); }

// The gates (EEUCGate.cpp 0x21048f..0x212a6f): EEMBuildGate's work, the fit of a gate across a wall unit's tile, the
// highlighted wall at a tile, the highlights of a player's walls of a type, the level test of the AI's wall manager
void EEBuildGate(EETileCoordinate& inTile, long inPlayer, long inTechnology, long inDirection)
{
    ee_units_ucb_gate(EE_UNITS_UCB_DO_BUILD_GATE, NULL, NULL, (uint64_t)inPlayer, (int64_t)(uint32_t)inTile.mX | (int64_t)((uint64_t)(uint32_t)inTile.mY << 32),
                      (int64_t)(uint32_t)inTechnology | (int64_t)((uint64_t)(uint32_t)inDirection << 32), 0.0f);
}
bool EEDoesWallGateFitOnUnit(EEComplexUnit* inUnit, long inSide, long inUnitType, std::vector<EEUnit*>& outUnits)
{
    return ee_units_ucn_wall_gate_fit((int32_t)inUnit->mTileX, (int32_t)inUnit->mTileY, (int32_t)inSide, (uint32_t)inUnitType, EEObj(&outUnits));
}
bool EEFindGateWall(const EETileCoordinate& inTile, long& ioDirection)
{
    return ee_units_ucb_gate(EE_UNITS_UCB_DO_FIND_GATE_WALL, NULL, NULL, EEObj(&ioDirection), (int64_t)(uint32_t)inTile.mX | (int64_t)((uint64_t)(uint32_t)inTile.mY << 32), 0, 0.0f) != 0;
}
void EEClearGateHighlights(EEPlayer* inPlayer, long inUnitType) { ee_units_ucb_gate(EE_UNITS_UCB_DO_CLEAR_GATE_HIGHLIGHTS, NULL, NULL, EEObj(inPlayer), inUnitType, 0, 0.0f); }
void EEHighlightGateWalls(EEPlayer* inPlayer, long inUnitType) { ee_units_ucb_gate(EE_UNITS_UCB_DO_HIGHLIGHT_GATE_WALLS, NULL, NULL, EEObj(inPlayer), inUnitType, 0, 0.0f); }
bool EEAreTilesLevel(std::vector<U2DPoint<long> >& inTiles) { return ee_units_ucn_tiles_level(EEObj(&inTiles)); }

// The citizens' searches' host (ee_units citizen.rs, citizen_host.rs; EE_UNITS_CZ_*): the noted world tests, each as
// the original called it (the tile rings, the shuffle and the plain reads are Rust's)
extern "C" int64_t ee_units_cz_host(int32_t inOp, uint64_t inA, uint64_t inB, EeUnitsCzIo* io)
{
    EEUnit* theUnit = (EEUnit*)(uintptr_t)inA;
    const int64_t* v = io->v;
    switch (inOp) {
    case EE_UNITS_CZ_MAP_SIZE: io->v[0] = gMapWidth; io->v[1] = gMapHeight; return 0;
    case EE_UNITS_CZ_TILE_CONTINENT: return gContinentManager.GetContinent(EETileCoordinate((long)v[0], (long)v[1]), kAIPathLandMass);
    case EE_UNITS_CZ_UNIT_CONTINENT: return gContinentManager.GetContinent(theUnit, kAIPathLandMass);
    case EE_UNITS_CZ_CAN_GATHER: return ((EEComplexUnit*)theUnit)->CanGather((EEUnit*)(uintptr_t)inB, (long)v[0], (long)v[1], false, false);
    case EE_UNITS_CZ_CAN_GET_TO_UNIT: return gContinentManager.CanGetToUnit(theUnit, (EEUnit*)(uintptr_t)inB);
    case EE_UNITS_CZ_PATH_AREA: return gContinentManager.GetPathAreaIDAt(EETileLocation((long)v[0], (long)v[1]));
    case EE_UNITS_CZ_CAN_TAKE: return ((EEComplexUnit*)theUnit)->CanTake((EEComplexUnit*)(uintptr_t)inB, (unsigned long)v[0]);
    }
    return 0;
}

// The class bodies' host (ee_units cls_host.rs; EE_UNITS_CLS_*): the continent manager's lists, the unit utilities'
// leaves that keep their records, the path lengths and a unit's reads and trial location (EEUnitClassTransports.cpp's
// until units round 15; the movement statements: EEUnitClassMoveOp above)
extern "C" int64_t ee_units_cls_host(int32_t inOp, uint64_t inA, uint64_t inB, int64_t inC, int64_t inD, EeUnitsClsIo* ioIo)
{
    EEComplexUnit* theUnit = (EEComplexUnit*)(uintptr_t)inA;
    std::vector<U2DPoint<long> > theTiles;
    if (inOp >= EE_UNITS_CLS_MV_CLOSEST_TILE)
        return EEUnitClassMoveOp(inOp, theUnit, inB, inC, inD, ioIo);   // EEUnitClass.cpp
    // (the cargo, container, command, home base, turn speeds, projectile category and map size: cls_host.rs)
    switch (inOp) {
    case EE_UNITS_CLS_NEXT_TO_AREA: return gContinentManager.IsNextToArea((long)inC, (long)inD, (unsigned short)inA);
    case EE_UNITS_CLS_SHORE_IN_REGION: ((EEAIContinent*)(uintptr_t)inA)->GetShoreInRegion((unsigned short)inB, theTiles, (long)inC); break;
    case EE_UNITS_CLS_SHORE_NEXT_TO: ((EEAIContinent*)(uintptr_t)inA)->GetShoreNextTo((unsigned short)inB, theTiles); break;
    case EE_UNITS_CLS_ADJACENT_IDS: {
        std::vector<unsigned short> theIDs;
        gContinentManager.GetAdjacentIDs(theIDs, (unsigned short)inB);
        for (size_t i = 0; i < theIDs.size(); i++)
            theTiles.push_back(U2DPoint<long>(theIDs[i], 0));
        break;
    }
    case EE_UNITS_CLS_TILES_IN_RADIUS: ee_units_uu_tiles_in_radius((long)inC, (long)inD, (uint32_t)(2), true, &theTiles); break;
    case EE_UNITS_CLS_LINE_TILES: U2DPoint<long>((long)inC, (long)inD).GetLineTiles(U2DPoint<long>((long)ioIo->a, (long)ioIo->b), 1.0f, theTiles); break;
    case EE_UNITS_CLS_SET_LOCATION: theUnit->SetLocation(GE3DPoint(ioIo->p[0], ioIo->p[1], ioIo->p[2]), false); return 0;
    case EE_UNITS_CLS_SURROUNDING: theUnit->mUnitClass->GetSurroundingTiles(theUnit, theTiles, 0, false); break;
    // the waypoints' operations: Rust (cls_host.rs waypoint_op)
    case EE_UNITS_CLS_GOAL_HAS_LOCATION: return EEGoalHasLocation(theUnit->GetGoal());
    case EE_UNITS_CLS_QUEUE_GOALS: return (int64_t)theUnit->GetQueueGoals((unsigned long)inC).size();
    case EE_UNITS_CLS_TILES_NEAR_POINT: ee_units_uu_get_tiles_near_point((const float(*)[3])ioIo->p, ioIo->f, &theTiles); break;
    case EE_UNITS_CLS_IS_SPACE_MAP: return ::gWorld.mMap->mTerrainMesh.GetIsSpaceMap();
    }
    for (size_t i = 0; i < theTiles.size(); i++)
        ee_units_cls_push((EeUnitsClsListHandle*)ioIo->list, (int32_t)theTiles[i].mX, (int32_t)theTiles[i].mY);
    return 0;
}

// ---- EEUnitClassShots.cpp (folded in, units round 16; new in R5b.4 round 32): the shots' bodies of EEUnitClass, one
// class keyed by its kind (ee/EEUnitKind.h). Each EEUC* class was a subclass with these bodies as its overrides; they
// now run behind the kinds' dispatchers. Each section keeps its old file's notes and addresses.
// ---- EEUCProjectile.cpp (until R5b.4 round 32; its class is now a kind of EEUnitClass). The projectile's unit
// class (EEUCBomb derives from it and shares these slots by ICF): 0x219143..0x219c49 (after EEUCPlanetSpaceship.cpp;
// EEUCResource.cpp's +0x7c 0x219c49 follows). Unit flags: the exe's module set. Its ctor is inline (EEUnitClass.cpp's
// factory); slots +0xe0, +0xe4, +0x74, +0x78, +0xac, +0xa0, +0xbc, +0xb8 in source order.

// 0x447338 (3.0, the launch height below which a projectile may hit the ground at once) is ee_combat's (impact.rs)
// 0x447050: the slow-down per unit of depth below the ground

// (0x241a6a, EEGetBallisticPitch: declared above)

// New (port): the host of ee_combat shots.rs's plans (EEUCProjectile/EEUCMissile::ActionChanged and Update,
// EEUCTorpedo::Update): each read the original's expression, each operation its statement, on the unit and its
// class (the original's `this`, cast as the original's member function saw it: virtual calls dispatch as they did).
// The unit's plain fields (command, location, goal kind, type, hit points, tile x, rotting, flight and cloak times) are
// the unit store's (shots.rs StoredShot), never asked here.
namespace {

struct EEShotContext {
    EEComplexUnit* mUnit;
    EEUnitClass* mClass;
    int32_t mKind;                          // EE_COMBAT_SHOT_*
};

EEUGRust* EEShotAttack(EEComplexUnit* inUnit) { return static_cast<EEUGRust*>(inUnit->mGoalState); }

int32_t EEShotOp(void* inContext, int32_t inOp, int32_t inArg, int32_t inArg1)
{
    EEShotContext* theContext = (EEShotContext*)inContext;
    EEComplexUnit* theUnit = theContext->mUnit;
    EEUnitClass* theClass = theContext->mClass;
    switch (inOp) {
    // ---- reads
    case EE_COMBAT_SHOT_R_RANDOM: return (int32_t)UFloatBits(gPhysics->mRandom.Generate());
    case EE_COMBAT_SHOT_R_FLAMING_CHANCE: return (int32_t)UFloatBits((float)(reinterpret_cast<EECivPower*>(ee_tech_civ_power_record((int32_t)kCivPowerFlamingArrows)))->mChance);
    case EE_COMBAT_SHOT_R_WORLD_CLEARING: return gWorld.mClearing;
    case EE_COMBAT_SHOT_R_FREE_CAMERA: return gFreeCamera;
    case EE_COMBAT_SHOT_R_TARGET_HIT_POINTS: return (int32_t)EEShotAttack(theUnit)->GetAttackTarget()->mHitPoints;
    // ---- operations
    case EE_COMBAT_SHOT_UPDATE_ROTTING: (long)ee_units_ucp_call(EE_UNITS_UCP_DO_ROTTING_TIME, NULL, theUnit, 0, 0); break;
    case EE_COMBAT_SHOT_DEATH_EFFECT: gWorld.mEffectManager->CreateUnitEffect(theUnit, theClass->mDeathEffect, NULL, 0, 0, 0); break;
    case EE_COMBAT_SHOT_UNLOAD_CARGO:
        ee_units_cu_body(EE_UNITS_CU_DO_UNLOAD_CARGO_AT_TILE, theUnit, (long)UBitsFloat(inArg), (long)UBitsFloat(inArg1), false);
        break;
    case EE_COMBAT_SHOT_SIGHT_OFF: theUnit->SightOffHere(); break;
    case EE_COMBAT_SHOT_SIGHT_ON: theUnit->SightOnHere(); break;
    case EE_COMBAT_SHOT_CREATE_CALAMITY:
        USingleton<EECalamityManager>::GetInstance()->CreateUnitCalamity(
            0x18, -1, static_cast<EEUGRust*>(theUnit->mComplexUnit->mGoalState)->GetAttackTarget()->GetUnitID(),
            theUnit->mPlayer->GetPlayerID());
        break;
    case EE_COMBAT_SHOT_CREATE_REMAINS: theClass->CreateRemainsUnit(theUnit); break;
    case EE_COMBAT_SHOT_HANDLE_ACTION_CHANGED:
        ee_units_class_action_changed(EE_UNITS_ACTION_BASE, (uint64_t)(uintptr_t)theClass, (uint64_t)(uintptr_t)theUnit);
        break;
    case EE_COMBAT_SHOT_MINIMAP_OFF: ee_gamecpp_minimap_move_unit(gMiniMap, theUnit, theUnit->mTileX, theUnit->mTileY, (long)(-10000), (long)(-10000)); break;
    case EE_COMBAT_SHOT_STEP_PHYSICS: theClass->mPhysicsModel->Step(theUnit); break;
    case EE_COMBAT_SHOT_REFRESH_SOUND: ee_units_uc_body(EE_UNITS_UC_DO_REFRESH_SOUND, theClass, theUnit); break;
    }
    return 0;
}

// The statements of the operations shots.rs composes (EE_COMBAT_SHOT_X_*: the original compound cases' calls, one
// each; inA an object, inB a value, ioF floats)
int64_t EEShotOp64(void* inContext, int32_t inOp, uint64_t inA, int64_t inB, float* ioF)
{
    EEShotContext* theContext = (EEShotContext*)inContext;
    EEComplexUnit* theUnit = theContext->mUnit;
    EEUnitClass* theClass = theContext->mClass;
    GE3DPoint& p = *reinterpret_cast<GE3DPoint*>(ioF);
    switch (inOp) {
    case EE_COMBAT_SHOT_X_FLAMING_CLASS: return USingleton<EECalamityManager>::GetInstance()->GetCalamityClass(0x17, *reinterpret_cast<EECalamityClass**>(inA));
    case EE_COMBAT_SHOT_X_UNIT_SET: return (int64_t)(uintptr_t)gUnitSetManager.GetSet(reinterpret_cast<EECalamityClass*>(inA)->GetUnitSet());
    case EE_COMBAT_SHOT_X_COMPLEX_GOAL_TARGET: return (int64_t)(uintptr_t)static_cast<EEUGRust*>(theUnit->mComplexUnit->mGoalState)->GetAttackTarget();
    case EE_COMBAT_SHOT_X_SET_CONTAINS: return reinterpret_cast<EEUnitSet*>(inA)->Contains((unsigned long)inB);
    case EE_COMBAT_SHOT_X_POSITION: theUnit->GetPosition(p); return 0;
    case EE_COMBAT_SHOT_X_SPLASH_AT: gWorld.mEffectManager->CreatePlacedEffect(p, theClass->mSplashEffect, NULL); return 0;
    case EE_COMBAT_SHOT_X_GROUND_POINT: ::gWorld.mMap->GetGroundPoint(GE3DPoint(p), p); return 0;
    case EE_COMBAT_SHOT_X_SET_LOCATION_XYZ: theUnit->mPhysicalModel.SetLocationXYZ(p); return 0;
    case EE_COMBAT_SHOT_X_SOUND_PARAMETERS: ee_units_uck_sound(theClass, static_cast<EEUnit*>(theUnit), reinterpret_cast<EESoundObject*>(inA), &ioF[0], &ioF[1], &ioF[2]); return 0;
    case EE_COMBAT_SHOT_X_PLAY: gSoundManager->Play(reinterpret_cast<EESoundObject*>(inA)->mSampleID, ioF[0], ioF[1], ioF[2], reinterpret_cast<EESoundObject*>(inA)->mLooping, NULL); return 0;
    case EE_COMBAT_SHOT_X_ATTACK_GOAL: return (int64_t)(uintptr_t)EEShotAttack(theUnit);
    case EE_COMBAT_SHOT_X_ATTACK_TARGET: return (int64_t)(uintptr_t)reinterpret_cast<EEUGRust*>(inA)->GetAttackTarget();
    case EE_COMBAT_SHOT_X_COMPLEX_CAST: return (int64_t)(uintptr_t)EEUnitCast<EEComplexUnit>(reinterpret_cast<EEUnit*>(inA));
    case EE_COMBAT_SHOT_X_UNTINT: reinterpret_cast<EEComplexUnit*>(inA)->SetIsTinted(false); return 0;
    case EE_COMBAT_SHOT_X_MAP_TILE: return (int64_t)(uintptr_t)::gWorld.mMap->GetTile((long)inA, (long)inB);
    case EE_COMBAT_SHOT_X_ATTACK_GROUND: ee_units_unit_set_goal((uint64_t)(uintptr_t)theUnit, (uint64_t)(uintptr_t)(EEUGRust::NewAttackGround(p, inB != 0)), 0, (int32_t)0); return 0;
    case EE_COMBAT_SHOT_X_SET_ATTACK_TARGET: reinterpret_cast<EEUGRust*>(inA)->SetAttackTarget(reinterpret_cast<EEComplexUnit*>(inB)); return 0;
    case EE_COMBAT_SHOT_X_GOAL_LOCATION: reinterpret_cast<EEUnitGoal*>(inA)->GetGoalLocation(p); return 0;
    case EE_COMBAT_SHOT_X_GOAL_B1C: return reinterpret_cast<EEUnitGoal*>(inA)->GetB1C();
    case EE_COMBAT_SHOT_X_LOCATION_MATRIX: *reinterpret_cast<GETransformation*>(inA) = theUnit->mPhysicalModel.GetLocation(); return 0;
    case EE_COMBAT_SHOT_X_SET_TRANSFORMATION: theUnit->SetTransformation(*reinterpret_cast<GETransformation*>(inA), true); return 0;
    }
    return 0;
}

}   // namespace

// A shot's ActionChanged or Update (inUpdate) within its host-read scope and its CBSO record (inFunc): ee_combat
// shots.rs over this file's host
void EECombatShotStep(int32_t inKind, bool inUpdate, uint32_t inFunc, EEUnitClass* inClass, EEComplexUnit* inUnit)
{
    EEShotContext theContext = {inUnit, inClass, inKind};
    EeCombatShotHost theHost = {&theContext, EEShotOp, EEShotOp64, EEObj(inUnit), EEObj(inClass)};
    ee_combat_shot_step(inKind, inUpdate, inFunc, (uint64_t)(uintptr_t)static_cast<EEUnit*>(inUnit), &theHost);
}

// ---- EEUCMissile.cpp (until R5b.4 round 32; its class is now a kind of EEUnitClass). The missile's unit
// class: 0x217337..0x217c6d (after EEUCMiningBuilding.cpp; EEUCNaval.cpp follows). Unit flags: the exe's module set.
// Its ctor is inline (vtable 0x448cf8); +0x74/+0x78/+0xac are also EEUCTorpedo's (ICF).

// The pooled words 0x447230/0x447234 (0.3, the height over a target the missile is not on; 2.25, its squared
// proximity to an attack target) are ee_combat's (impact.rs)

// Returns whether a unit stands on one of the target's tiles (every part of a multi-part target, its whole footprint)
bool EEIsOnTargetTiles(EEUnit* inUnit, EEUnit* inTarget) { return ee_units_ucs_call(EE_UNITS_UCS_DO_ON_TARGET_TILES, NULL, inUnit, EEObj(inTarget), NULL) != 0; }  // ucs_shots.rs

// Answers the missile triggers: hit unit (attacks it; also true when its lifetime ran out), ground and water impact,
// rotted or dying done (always with an attack-unit goal), target dead or in a container, new target
long EEUnitClass::MissileEvaluateCondition(EEComplexUnit* inUnit, unsigned long inEvent)
{
    // ee_combat goals.rs condition (CBTC): the target is the attack-unit goal's; a hit unit's attack goal is set here
    return EECombatCondition(EE_COMBAT_GOAL_MISSILE, inUnit, inEvent, EECombatShotTarget(inUnit), NULL, this);
}

// ---- EEUnitClassUpgrade.cpp (folded in, units round 16). A player's copy of a unit class's stats
// (EEPlayer::mUnitClassUpgrades): 0x23b61a..0x23c332 (after EEUnitClassImprovement.cpp's range, at its end here;
// EEUnitGoal.cpp follows). Two independent lock chains open it (EEDatabase.h's 0x56445c, then this unit's 0x564458:
// unguarded EEDatabaseLock instances), then the ctor, ??_G, dtor, Virtual04 (with GetImprovement's COMDAT), the dump
// line, the media selectors, the improvement forwarders, Init, Load, LoadButtons/LoadMedia (media load), Save, the
// media setters, SetMaxVelocity (speed), SetRange (range), UnloadButtons/UnloadMedia (media unload).
#if defined(__clang__)
#pragma clang diagnostic ignored "-Winvalid-offsetof"
#endif

// Second unguarded lock chain at 0x23b664; independent technology-media readers use 0x564458.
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
    this->Init();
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
    case EE_UNITS_UPGRADE_OP_SOUND_LOAD: return static_cast<EESoundObject*>(inObject)->LoadMedia();
    case EE_UNITS_UPGRADE_OP_SOUND_UNLOAD: static_cast<EESoundObject*>(inObject)->UnloadMedia();
        return 0;
    case EE_UNITS_UPGRADE_OP_MODEL_LOAD: static_cast<EEModel*>(inObject)->LoadMedia();
        return 0;
    case EE_UNITS_UPGRADE_OP_MODEL_UNLOAD: static_cast<EEModel*>(inObject)->UnloadMedia();
        return 0;
    case EE_UNITS_UPGRADE_OP_BUTTON_ACQUIRE: ee_gamecpp_db_button_acquire(static_cast<EEButtonObject*>(inObject));
        return 0;
    case EE_UNITS_UPGRADE_OP_BUTTON_RELEASE: ee_gamecpp_db_button_release(static_cast<EEButtonObject*>(inObject));
        return 0;
    case EE_UNITS_UPGRADE_OP_TEMPLATE_LOAD: ee_screens_aem_template_media((uintptr_t)&gAEManager, (unsigned long)(uintptr_t)inObject, true);
        return 0;
    case EE_UNITS_UPGRADE_OP_TEMPLATE_UNLOAD: ee_screens_aem_template_media((uintptr_t)&gAEManager, (unsigned long)(uintptr_t)inObject, false);
        return 0;
    case EE_UNITS_UPGRADE_OP_CLASS_LOAD_MEDIA: theUpgrade->mUnitClass->LoadMedia(static_cast<EEPlayer*>(inPlayer));
        return 0;
    case EE_UNITS_UPGRADE_OP_CLASS_UNLOAD_MEDIA: theUpgrade->mUnitClass->UnloadMedia(static_cast<EEPlayer*>(inPlayer));
        return 0;
    case EE_UNITS_UPGRADE_OP_CLASS_LOAD_BUTTONS: theUpgrade->mUnitClass->LoadButtons(static_cast<EEPlayer*>(inPlayer));
        return 0;
    case EE_UNITS_UPGRADE_OP_CLASS_UNLOAD_BUTTONS: theUpgrade->mUnitClass->UnloadButtons(static_cast<EEPlayer*>(inPlayer));
        return 0;
    case EE_UNITS_UPGRADE_OP_DATABASE_ENTER: sDatabaseLock.mLock->Enter();
        return 0;
    case EE_UNITS_UPGRADE_OP_DATABASE_LEAVE: sDatabaseLock.mLock->Leave();
        return 0;
    case EE_UNITS_UPGRADE_OP_UPGRADE_ENTER: sUnitClassUpgradeLock.mLock->Enter();
        return 0;
    case EE_UNITS_UPGRADE_OP_UPGRADE_LEAVE: sUnitClassUpgradeLock.mLock->Leave();
        return 0;
    case EE_UNITS_UPGRADE_OP_SLEEP: PlatSleep(1);
        return 0;
    }
    return 0;
}

// Writes the class name and media count to the dump file when the copy's media is still loaded
void EEUnitClassUpgrade::DumpMediaCount(FSFileSpec& inFile)
{
    if (this->mMediaCount > 0)
        fprintf(inFile, "\t%s has a media count of %ld\n", (const char*)this->mUnitClass->mName, this->mMediaCount);
}

// Sets the top speed and scales acceleration and turn rates (turret too) by its ratio to the class's; updates the
// inverses
void EEUnitClassUpgrade::SetMaxVelocity(float inValue) { ee_units_upgrade_set_max_velocity(this, this->mUnitClass, inValue); }  // New (R5b.4, round 28): ee_units stats.rs

// Sets the range and the projectile's launch speed to reach it at 45 degrees (a bomb: its top speed; a Roman
// Legionnaire aims for its heal range; no projectile: 0)
void EEUnitClassUpgrade::SetRange(float inValue) { ee_units_upgrade_set_range(this, this->mUnitClass, this->mUnitClass->mProjectileClass, inValue); }  // New (R5b.4, round 28): ee_units improve.rs

// out of line from ee/EEUnitClassImprovement.h (its Rust function headers stay out of it)
EEUnitClassImprovement::EEUnitClassImprovement() { ee_units_improvement(EE_UNITS_IMPROVEMENT_DO_RESET, this->mLevels, &this->mTotalCost, NULL, &EEImprovementHost, 0, 0); }
long EEUnitClassImprovement::GetCost(long inImprovement) { return ee_units_improve_cost((int32_t)inImprovement); }

// out of line from ee/EEUnit.h (its Rust function headers stay out of it)
EEUnitClassUpgrade::~EEUnitClassUpgrade() { this->Media(EE_UNITS_UPGRADE_MEDIA_DESTROY, 0, NULL, NULL); }

uint64_t EEUnitClassUpgrade::Media(int32_t inOp, long inArg, EEPlayer* inPlayer, void* inValue)
{
    EeUnitsUpgradeMedia theMedia = {reinterpret_cast<void**>(&this->mButton), const_cast<bool*>(&this->mIsLoadingMedia),
                                    static_cast<EeUnitsUnitClassUpgradeFields*>(this), this, inPlayer};
    return ee_units_upgrade_media(&theMedia, inOp, inArg, inValue);
}

void EEUnitClassUpgrade::Init() { ee_units_uc_rest(EE_UNITS_UC_DO_R_UPGRADE_INIT, NULL, NULL, (uint64_t)(uintptr_t)this, 0, 0, NULL); }
EESoundObject* EEUnitClassUpgrade::GetSelectionSound(long inIndex) { return reinterpret_cast<EESoundObject*>(this->Media(EE_UNITS_UPGRADE_MEDIA_SELECTION_SOUND, inIndex, NULL, NULL)); }
EESoundObject* EEUnitClassUpgrade::GetAcknowledgeSound(long inIndex) { return reinterpret_cast<EESoundObject*>(this->Media(EE_UNITS_UPGRADE_MEDIA_ACKNOWLEDGE_SOUND, inIndex, NULL, NULL)); }
void EEUnitClassUpgrade::LoadButtons(EEPlayer* inPlayer) { this->Media(EE_UNITS_UPGRADE_MEDIA_LOAD_BUTTONS, 0, inPlayer, NULL); }
void EEUnitClassUpgrade::LoadMedia(EEPlayer* inPlayer, long inMediaFlags) { this->Media(EE_UNITS_UPGRADE_MEDIA_LOAD, inMediaFlags, inPlayer, NULL); }
void EEUnitClassUpgrade::UnloadButtons(EEPlayer* inPlayer) { this->Media(EE_UNITS_UPGRADE_MEDIA_UNLOAD_BUTTONS, 0, inPlayer, NULL); }
long EEUnitClassUpgrade::Load(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& inFile) { return ee_units_improvement(EE_UNITS_IMPROVEMENT_DO_UPGRADE_LOAD, this->mImprovement.mLevels, &this->mImprovement.mTotalCost, EEImprovementContext{&this->mImprovement, this->mUnitClass, this, &inFile}, &EEImprovementHost, (uint32_t)inMajorVersion, (uint32_t)inMinorVersion); }
void EEUnitClassUpgrade::UnloadMedia(EEPlayer* inPlayer) { this->Media(EE_UNITS_UPGRADE_MEDIA_UNLOAD, 0, inPlayer, NULL); }
long EEUnitClassUpgrade::Save(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& outFile) { return ee_units_improvement(EE_UNITS_IMPROVEMENT_DO_UPGRADE_SAVE, this->mImprovement.mLevels, &this->mImprovement.mTotalCost, EEImprovementContext{&this->mImprovement, this->mUnitClass, this, &outFile}, &EEImprovementHost, 0, 0); }
void EEUnitClassUpgrade::SetAcknowledgeSound(EESoundObject* inSound, long inIndex) { this->Media(EE_UNITS_UPGRADE_MEDIA_SET, EE_UNITS_MEDIA_ACKNOWLEDGE + inIndex, NULL, inSound); }
void EEUnitClassUpgrade::SetCreationSound(EESoundObject* inSound) { this->Media(EE_UNITS_UPGRADE_MEDIA_SET, EE_UNITS_MEDIA_CREATION, NULL, inSound); }
void EEUnitClassUpgrade::SetDeathSound(EESoundObject* inSound) { this->Media(EE_UNITS_UPGRADE_MEDIA_SET, EE_UNITS_MEDIA_DEATH, NULL, inSound); }
void EEUnitClassUpgrade::SetModel(EEModel* inModel) { this->Media(EE_UNITS_UPGRADE_MEDIA_SET, EE_UNITS_MEDIA_MODEL, NULL, inModel); }
void EEUnitClassUpgrade::SetButton(EEButtonObject* inButton) { this->Media(EE_UNITS_UPGRADE_MEDIA_SET, EE_UNITS_MEDIA_BUTTON, NULL, inButton); }
void EEUnitClassUpgrade::SetSelectionSound(EESoundObject* inSound, long inIndex) { this->Media(EE_UNITS_UPGRADE_MEDIA_SET, EE_UNITS_MEDIA_SELECTION + inIndex, NULL, inSound); }


// ---- EEUnitClassImprovement.cpp (file name inferred; until units round 15): a unit class's improvement levels
// (EEUnitClassUpgrade::mImprovement), 0x23a5bf..0x23b61a, just before this file's range. Improvement kinds
// (ee/EEImprovementIDs.h): 0 area effect, 1 attack, 2..7 the armours, 8 flight time or power, 9 hit points, 10
// leadership, 11 range, 12 repair, 14 speed, 15 transport. The arithmetic is Rust (ee_units improve.rs, improvement.rs);
// here the names, the shims and the records' host.
// (R5b.4, round 28: the class's and the upgrade's fields are read and written in place, ee_units improve.rs over the
// records; the step factors are the class's improvement table's, read there)

// Returns whether an improvement applies to a unit class: its upgrade flag, or a base stat above 0 (range above 1)
bool EEUnitClassImprovement::CanUpgrade(EEUnitClass* inUnitClass, long inImprovement) { return ee_units_improve_can_upgrade_class(inUnitClass, (int32_t)inImprovement); }

// Raises another record's improvements by this record's levels above 1, one level at a time, moving its upgrade's stats
void EEUnitClassImprovement::CopyLevelsTo(EEUnitClassUpgrade* inUpgrade, EEUnitClassImprovement* inTarget)
{
    ee_units_improvement(EE_UNITS_IMPROVEMENT_DO_COPY_LEVELS, this->mLevels, &this->mTotalCost,
                         EEImprovementContext{inTarget, inUpgrade->mUnitClass, inUpgrade, NULL}, &EEImprovementHost, 0, 0);
}

// Builds the upgrade button's " + n" help text: the stat gain of the improvement's step to level inLevel + 1
void EEUnitClassImprovement::GetGainText(EEUnitClassUpgrade* inUpgrade, long inLevel, long inImprovement,
                                      UWideString& outText)
{
    outText = (" + " + std::to_string(ee_units_improve_gain_records(inUpgrade->mUnitClass, inUpgrade->mUnitClass->mImprovements, inUpgrade,
                                                                    this->mLevels, (int32_t)inLevel, (int32_t)inImprovement))).c_str();
}

// Returns an improvement's display name (flight time or power by the class; empty for unknown kinds)
void EEUnitClassImprovement::GetName(EEUnitClass* inUnitClass, long inImprovement, UWideString& outName)
{
    static const long kNames[16] = {IDS_AREA_EFFECT, IDS_IMPROVEMENT_ATTACK, IDS_ARROW, IDS_GUN, IDS_LASER,
                                    IDS_MISSILE, IDS_PIERCE, IDS_SHOCK, 0, IDS_IMPROVEMENT_HIT_POINTS,
                                    IDS_LEADERSHIP, IDS_IMPROVEMENT_RANGE, IDS_IMPROVEMENT_REPAIR, 0,
                                    IDS_IMPROVEMENT_SPEED, IDS_TRANSPORT};
    if (inImprovement == kImprovementFlightTimeOrPower)
        gResource->GetString(inUnitClass->mFlightTime > 0 ? IDS_IMPROVEMENT_FLIGHT_TIME : IDS_IMPROVEMENT_POWER, outName);
    else if ((unsigned long)inImprovement < 16 && kNames[inImprovement] != 0)
        gResource->GetString(kNames[inImprovement], outName);
    else
        outName = "";
}

// Raises (inDelta > 0) or lowers an improvement's level and points spent and moves the upgrade's stat as many steps
// (range also moves line of sight, hit points stay at least 1); does nothing without the class's improvement table
void EEUnitClassImprovement::ChangeLevel(EEUnitClass* inUnitClass, EEUnitClassUpgrade* inUpgrade, long inImprovement,
                                      long inDelta)
{
    ee_units_improve_change_level_records(inUnitClass, inUnitClass->mImprovements, inUpgrade, inUpgrade->mUnitClass,
                                          inUpgrade->mUnitClass->mProjectileClass, this->mLevels, &this->mTotalCost,
                                          (int32_t)inImprovement, (int32_t)inDelta);
}

// Reapplies every raised improvement to the upgrade's freshly reset stats (levels end unchanged; the points spent
// are recounted)
void EEUnitClassImprovement::Reapply(EEUnitClass* inUnitClass, EEUnitClassUpgrade* inUpgrade)
{
    ee_units_improvement(EE_UNITS_IMPROVEMENT_DO_REAPPLY, this->mLevels, &this->mTotalCost,
                         EEImprovementContext{this, inUnitClass, inUpgrade, NULL}, &EEImprovementHost, 0, 0);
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
