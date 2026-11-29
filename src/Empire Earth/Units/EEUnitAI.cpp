// C:\EEX\Empire Earth\Units\EEUnitAI.cpp (file name inferred: no __FILE__; it sorts between EEUnitAction.cpp and
// EEUnitClass.cpp). The unit classes' default action handling (EEUnitClass +0x74, run when a unit starts an action of
// its AI script) and default trigger tests (EEUnitClass +0xa0, EEUnitTrigger::Evaluate asks it). 0x22d95f..0x22f272.
#include <windows.h>
#include <stdio.h>

#include "lle/LowLevelEngine.h"
#include "lle/GETerrainMesh.h"
#include "lle/U2DRectangle.h"
#include "lle/U2DSparseArray.h"

#include "ee/EEPlayer.h"
#include "ee/EEUGRust.h"
#include "ee/EEAIArea.h"
#include "ee/EEHerd.h"
#include "ee/EEUnitBehavior.h"
#include "ee/EEAreaUtilities.h"
#include "ee/EEPhysics.h"
#include "ee/EmpireEarth.h"
#include "ee/EEMap.h"
#include "ee/RTSWorld.h"
#include "ee/EEWorld.h"
#include "ee/EEGraphicObject.h"
#include "ee/EEComputerPlayer.h"
#include "ee/EECPBehavior.h"
#include "ee/EEAnimal.h"
#include "ee/EEDatabaseTables.h"
#include "ee/EEUnitClassKinds.h"
#include "ee/EECombatGoals.h"
#include "lle/GEModel.h"
#include "lle/FSArchive.h"
#include "lle/FSPath.h"

#include <string>
#include <string.h>
#include "lle/USingleton.h"
#include "lle/SESoundManager.h"
#include "ee/EEPhysicsModel.h"
#include "ee/EEGameVariant.h"
#include "ee/EECalamityManager.h"
#include "ee/EESoundObject.h"
#include "ee/EEGameSound.h"
#include "ee/EEE2DBattlefieldAmbient.h"
#include "rust/sim/units.h"
#include "rust/game/gamecpp.h"

// The obstacle wait time scale at 0x4c2374 (a long, 4000; EvaluateCondition reads it at 0x22eca0). Its owning unit
// is not recoverable, so it is only declared here (provisional name).
extern long gUnitAIWaitScale;
extern FSPath* gDataPath;

// 0x24485b: the enemy unit near (inX, inY) within inRange that inUnit can attack (EEUCLandable.cpp; provisional name)
EEUnit* EEFindTargetNear(EEComplexUnit* inUnit, long inX, long inY, float inRange);
// 0x243f78: the enemy unit inUnit sees (provisional name)
EEUnit* EEFindNearbyTarget(EEComplexUnit* inUnit);

/// The "no heading" marker (0x447ab0), the wait factors (0x447ab4, 0x447ab8) and the bottom of space (0x447abc) are
// ee_units uai_cond.rs's and cls_condition.rs's constants now.

// New (R5b.4, the thirty-fourth round): the trigger answers are Rust (ee_units cls_condition.rs: every kind's body and
// the common one, golden USST kind 2); this switch is their host, each case the original's expression or statement.
// The units' lane, round 8: the compound cases and EEUnitClass::AttackNearby (0x22d95f) are Rust (uai_cond.rs), each
// statement an EE_UNITS_UAI_* case
static EEUnitGoal* CondGoal(uint64_t inGoal) { return (EEUnitGoal*)(uintptr_t)inGoal; }
static EEComplexUnit* CondUnit(uint64_t inUnit) { return static_cast<EEComplexUnit*>((EEUnit*)(uintptr_t)inUnit); }
static EEUnit* CondSimple(uint64_t inUnit) { return (EEUnit*)(uintptr_t)inUnit; }

// the statements' shared locals: EECanConvert's flag, the drop location's and the ground point
static bool sCondFlag;
static GE3DPoint sCondPoint;
static GE3DPoint sCondSunkPosition;
static GETransformation sCondSunkTransformation(false);
static GEBoundingBox sCondSunkBox;

static void CondPoint(EeUnitsCondIo* ioIo, const GE3DPoint& inPoint) { memcpy(ioIo->p, &inPoint.mX, sizeof(ioIo->p)); }  // (a GE3DPoint is its three floats)

// the script file read's name (ee_units script.rs; its file spec, length and count are the Rust body's)
static UString sScriptName;

extern "C" int64_t ee_units_cls_cond_host(int32_t inOp, uint64_t inA, uint64_t inB, int64_t inC, int64_t inD, EeUnitsCondIo* ioIo)
{
    EEComplexUnit* theUnit = CondUnit(inA);
    switch (inOp) {
    // (the goals and their queues, the last attacker, the line of sight, the cargo count, the position, the distance
    // to a unit, the initial contact, the tile, the crusader test and the mine's depletion: ee_units cls_host.rs)
    case EE_UNITS_COND_MOVE_FREELY: return theUnit->mBehavior->CanMoveFreely(theUnit);
    case EE_UNITS_COND_CAN_BE_ATTACKED: return ((EEUnitClass*)(uintptr_t)inB)->CanBeAttacked();
    case EE_UNITS_COND_DAMAGE_FACTOR: ioIo->f = EEDamageFactor((long)inC, (long)inD); return 0;
    case EE_UNITS_COND_HIT_DISTANCE: ioIo->f = EECombatHitDistanceSquared(theUnit, CondSimple(inB), -10000.0f, -10000.0f); return 0;
    case EE_UNITS_COND_DISTANCE_3D: ioIo->f = theUnit->DistanceSquared3D(GE3DPoint(ioIo->p[0], ioIo->p[1], ioIo->p[2])); return 0;
    case EE_UNITS_COND_ENEMY_IN_RANGE: return EEIsEnemyWithinRange(theUnit);
    case EE_UNITS_COND_FRAME_COUNT: return theUnit->GetModel()->mFrameCounts[theUnit->GetAnimation()];
    case EE_UNITS_COND_MAX_VELOCITY: ioIo->f = theUnit->GetMaxVelocity(); return 0;
    // the waypoints' cases: Rust (cls_host.rs over waypoints.rs)
    case EE_UNITS_COND_CAN_CONVERT: return ee_units_ucp_can_convert(theUnit, CondUnit(inB), &sCondFlag);
    case EE_UNITS_COND_CONVERSION_COST: return EEGetConversionCost(theUnit);
    // the sunk test's statements (cls_condition.rs sunk; sCondSunk*: its locals)
    case EE_UNITS_COND_SUNK_POSITION: theUnit->GetPosition(sCondSunkPosition = GE3DPoint(0.0f, 0.0f, 0.0f)); return 0;
    case EE_UNITS_COND_SUNK_LOCATE:
        theUnit->mPhysicalModel.GetLocation().Apply(theUnit->mPhysicalModel.GetModel()->GetInternalTransform(theUnit->mPhysicalModel.GetFrame()), sCondSunkTransformation = GETransformation(false));
        return 0;
    case EE_UNITS_COND_SUNK_SCALE: sCondSunkTransformation.Scale(theUnit->mPhysicalModel.GetScale(), theUnit->mPhysicalModel.GetScale(), theUnit->mPhysicalModel.GetScale()); return 0;
    case EE_UNITS_COND_SUNK_SET_X: sCondSunkTransformation.SetX(sCondSunkPosition.GetX()); return 0;
    case EE_UNITS_COND_SUNK_SET_Y: sCondSunkTransformation.SetY(sCondSunkPosition.GetY()); return 0;
    case EE_UNITS_COND_SUNK_SET_Z: sCondSunkTransformation.SetZ(sCondSunkPosition.GetZ()); return 0;
    case EE_UNITS_COND_SUNK_BOX: theUnit->mPhysicalModel.GetModel()->GetBoundingBox(theUnit->mPhysicalModel.GetFrame()).Transform(sCondSunkTransformation, sCondSunkBox); return 0;
    case EE_UNITS_COND_SUNK_TOP_Z: ioIo->f = sCondSunkBox.GetTopRightBack().GetZ(); return 0;
    // ---- uai_cond.rs's statements (the compound answers and AttackNearby)
    case EE_UNITS_UAI_GOAL_FORCED_MOVE: return static_cast<EEUGRust*>(CondGoal(inB))->GetIsForcedMove();
    case EE_UNITS_UAI_FIND_TARGET_NEAR: return EEObj(EEFindTargetNear(theUnit, (long)inC, (long)inD, ioIo->f));
    case EE_UNITS_UAI_FIND_NEARBY_TARGET: return EEObj(EEFindNearbyTarget(theUnit));
    case EE_UNITS_UAI_IS_LAND_BUILDING: return CondSimple(inB)->mUnitClass->IsLandBuilding();
    case EE_UNITS_UAI_CAN_CONVERT: return ee_units_ucp_can_convert(theUnit, CondUnit(inB), &sCondFlag);
    case EE_UNITS_UAI_CONVERT_FLAG: return sCondFlag;
    case EE_UNITS_UAI_NEW_ATTACK: return EEObj(static_cast<EEUnitGoal*>(EEUGRust::NewAttackUnit(theUnit, CondSimple(inB), false, false)));
    case EE_UNITS_UAI_SET_GOAL: ee_units_unit_set_goal((uint64_t)(uintptr_t)theUnit, (uint64_t)(uintptr_t)(CondGoal(inB)), inC != 0, (int32_t)0); return 0;
    case EE_UNITS_UAI_NOTICE_FOREIGN: theUnit->mPlayer->NoticeForeignUnit(CondSimple(inB)); return 0;
    case EE_UNITS_UAI_FIND_DROP: return EEObj(EECombatFindDropLocation(theUnit, NULL, sCondPoint));
    case EE_UNITS_UAI_POINT: CondPoint(ioIo, sCondPoint); return 0;
    case EE_UNITS_UAI_CLEAR_POINT: sCondPoint = GE3DPoint(0.0f, 0.0f, 0.0f); return 0;
    case EE_UNITS_UAI_CP_RESPONSE_RANGE: ioIo->f = theUnit->mPlayer->mComputerPlayer->mMaxAttackResponseRange; return 0;
    case EE_UNITS_UAI_DEFAULT_RESPONSE_RANGE: ioIo->f = gCPBehaviors[kCPBehaviorMaximumAttackResponseRange].mFloatValue; return 0;
    case EE_UNITS_UAI_HAS_HUMAN: return theUnit->mPlayer->mHumanPlayer != NULL;
    case EE_UNITS_UAI_VALID_TILE: return ::gWorld.mMap->mTerrainMesh.GetIsValidTile((unsigned long)inC, (unsigned long)inD);
    case EE_UNITS_UAI_SPACE_TILE: return ::gWorld.mMap->GetTile((unsigned long)inC, (unsigned long)inD) != NULL && ::gWorld.mMap->GetTile((unsigned long)inC, (unsigned long)inD)->mTerrainType == kTerrainSpace;
    case EE_UNITS_UAI_STRAY: return theUnit->mPhysicalModel.GetLocation().DistanceTo(GE3DPoint((float)theUnit->mTileX + 0.5f, (float)theUnit->mTileY + 0.5f, theUnit->mHeight)) > gWorldTable.GetFloatValue(kWorldTileStrayDistance);
    case EE_UNITS_UAI_RANDOM: ioIo->f = gPhysics->GetRandom(ioIo->p[0], ioIo->p[1]); return 0;
    case EE_UNITS_UAI_WAIT_SCALE: return gUnitAIWaitScale;
    case EE_UNITS_UAI_HERD_GROUP_ATTACK: return ((EEHerd*)(uintptr_t)inB)->GetAnimal()->mHasGroupAttack;
    case EE_UNITS_UAI_HERD_PARENTAL: return ((EEHerd*)(uintptr_t)inB)->GetAnimal()->mHasParentalVengeance;
    case EE_UNITS_UAI_HERD_GROUP_FLEE: return ((EEHerd*)(uintptr_t)inB)->GetAnimal()->mHasGroupFlee;
    case EE_UNITS_UAI_GROUND_POINT: ::gWorld.mMap->GetGroundPoint(GE3DPoint(ioIo->p[0], ioIo->p[1], ioIo->p[2]), sCondPoint); return 0;
    case EE_UNITS_UAI_POINT_Z: ioIo->f = sCondPoint.GetZ(); return 0;
    case EE_UNITS_UAI_CITIZEN_QUEUE_SIZE: return (int64_t)theUnit->mCitizenBuildQueue.size();
    case EE_UNITS_UAI_NEW_BUILD_REPAIR: return EEObj(static_cast<EEUnitGoal*>(EEUGRust::NewBuildRepair(theUnit->GetPlayer(), CondSimple(inB), true)));
    case EE_UNITS_UAI_ATTACK_GOAL: return EEObj(static_cast<EEUnitGoal*>(EEAttackUnitCast(theUnit->GetGoal())));
    case EE_UNITS_UAI_ATTACK_TARGET: return EEObj(static_cast<EEUGRust*>(CondGoal(inB))->GetAttackTarget());
    case EE_UNITS_UAI_CONVERT_ATTACK: return (bool)(static_cast<EEUGRust*>(CondGoal(inB))->Attack().convert != 0);
    case EE_UNITS_UAI_FIND_PASSENGER: return EEObj(theUnit->FindPassenger((unsigned long)inC));
    case EE_UNITS_UAI_WORLD_UNIT: return EEObj(::gWorld.GetUnit((unsigned long)inC));
    // ---- EEComplexUnit::AIStep's calls (ee_units ai.rs; inA the unit; units round 14: EEUnitAction.cpp is gone)
    case EE_UNITS_AI_H_GOAL_ACTIVE: return theUnit->mGoalState->IsActive((unsigned long*)(uintptr_t)inB);
    case EE_UNITS_AI_H_CONDITION: return theUnit->mUnitClass->EvaluateCondition(theUnit, (long)inC);
    case EE_UNITS_AI_H_START_ACTION: ee_units_cu_body(EE_UNITS_CU_DO_START_ACTION, theUnit, (long)inC, 0, 0); return 0;
    case EE_UNITS_AI_H_ACTION_CHANGED: ee_units_uck_call(EE_UNITS_UCK_DO_ACTION_CHANGED, theUnit->GetUnitClass(), theUnit, 0, 0, 0, 0.0f); return 0;
    // ---- the unit AI script file's read (ee_units script.rs OpSource; inA the file spec, or the name and inB its length)
    case EE_UNITS_SCRIPT_H_NAME: sScriptName.Copy((const char*)std::string((const char*)(uintptr_t)inA, (size_t)inB).c_str(), 0, (unsigned long)inB, 0, true); return 0;
    case EE_UNITS_SCRIPT_H_FIND: return gDataPath->FindFile("Unit AI Scripts\\" + sScriptName + ".tai", *(FSFileSpec**)(uintptr_t)inA);
    case EE_UNITS_SCRIPT_H_OPEN: return ((FSFileSpec*)(uintptr_t)inA)->Open(kFileAccessRead);
    case EE_UNITS_SCRIPT_H_GET_LENGTH: ((FSFileSpec*)(uintptr_t)inA)->GetLength(*(unsigned long*)(uintptr_t)inB); return 0;
    case EE_UNITS_SCRIPT_H_READ: ((FSFileSpec*)(uintptr_t)inA)->Read((char*)(uintptr_t)inB, (unsigned long)inC, *(unsigned long*)(uintptr_t)inD); return 0;
    case EE_UNITS_SCRIPT_H_CLOSE: ((FSFileSpec*)(uintptr_t)inA)->Close(); return 0;
    case EE_UNITS_SCRIPT_H_DELETE: delete (FSFileSpec*)(uintptr_t)inA; return 0;
    }
    return 0;
}

// ---- EEUnitUpdate.cpp (folded in, units round 16; new in R5b.4 leaf 6, rounds 12 and 13): the host of the unit
// classes' Update sequences and ActionChanged decisions (ee/EEUnitUpdate.h; ee_sim units update.rs, actions.rs).
// Rust decides which of a unit's leaves run and in which order; each read and operation here is one expression or
// call of the original bodies, through the class (its virtuals dispatch as before) and the unit. TEST ONLY: every
// call is noted (USST kinds 12 and 13) while the capture runs.
namespace {

// EEUnitAI.cpp's: no initial contact heading
const float kUnitAINoHeading = -10000.0f;

// the host's context, EEUpdateContext: the class, the unit, an ActionChanged's healee found
// (EE_UNITS_ACT_FIND_HEALEE), the nearest airport found (EE_UNITS_ACT_FIND_NEAREST_AIRPORT); the Rust record
// EeUnitsUpdateContext (upd_entry.rs, a cbindgen rename)

// (the initial contact location and heading, EEUpdateContact: ee_sim units upd_split.rs update_contact)

template <class T> T* EEObjectOf(int64_t inHandle) { return reinterpret_cast<T*>(static_cast<uintptr_t>(inHandle)); }

EEUpdateContext* EEUpdateContextOf(void* inContext) { return static_cast<EEUpdateContext*>(inContext); }
EEComplexUnit* EEUpdateUnit(void* inContext) { return EEUpdateContextOf(inContext)->mUnit; }
EEUnitClass* EEUpdateClass(void* inContext) { return EEUpdateContextOf(inContext)->mClass; }

int64_t EEUpdateRead(void* inContext, int32_t inCode)
{
    switch (inCode) {
    case EE_UNITS_UPD_R_ANIMAL_ON_MAP: return EEHerd::IsAnimalOnMap(EEUpdateUnit(inContext)) ? 1 : 0;
    // (the plain member reads are Rust's: ee_units update_views.rs)
    case EE_UNITS_UPD_R_CALAMITY_CAMOUFLAGE: return USingleton<EECalamityManager>::GetInstance()->IsCalamityActive(0x17) ? 1 : 0;
    case EE_UNITS_UPD_R_IS_PRIEST: return EEUpdateClass(inContext)->IsPriest() ? 1 : 0;
    case EE_UNITS_UPD_R_WORK_TIME_FACTOR: return (int64_t)UFloatBits(::gWorld.GetGameVariant()->mWorkTimeFactor);
    // ActionChanged's
    case EE_UNITS_ACT_R_ATTACK_FRAME_SET: return (int64_t)(unsigned long)EEGetAttackFrameSet(EEUpdateUnit(inContext));
    case EE_UNITS_ACT_R_SWIMMING: return EEUpdateUnit(inContext)->IsSwimming() ? 1 : 0;
    case EE_UNITS_ACT_R_RANDOM: return (int64_t)UFloatBits(gPhysics->GetRandom());
    case EE_UNITS_ACT_R_WORLD_CLEARING: return gWorld.mClearing ? 1 : 0;
    case EE_UNITS_ACT_R_IS_HUMAN: return EEUpdateUnit(inContext)->mPlayer->IsHuman() ? 1 : 0;
    case EE_UNITS_ACT_R_BUILD_QUEUE_EMPTY: return EEUpdateUnit(inContext)->mCitizenBuildQueue.size() == 0 ? 1 : 0;
    default: return 0;
    }
}

int64_t EEUpdateAct(void* inContext, int32_t inCode, int64_t inA, int64_t inB)
{
    // (the one-member stores and the death effect are Rust's: ee_units update_views.rs view_act; the notes (USST
    // kinds 12, 13) and the compound cases' choices too: update_views.rs, upd_split.rs; each statement a case here)
    switch (inCode) {
    case EE_UNITS_UPD_PHYSICS_STEP: EEUpdateClass(inContext)->mPhysicsModel->Step(EEUpdateUnit(inContext)); break;
    case EE_UNITS_UPD_TURRETS:
        if (EEUpdateUnit(inContext)->GetModel()->GetNumParts() != 0)
            EEUpdateUnit(inContext)->mUnitClass->TurnTurrets(EEUpdateUnit(inContext));
        break;
    case EE_UNITS_UPD_REFRESH_SOUND: ee_units_uc_body(EE_UNITS_UC_DO_REFRESH_SOUND, EEUpdateClass(inContext), EEUpdateUnit(inContext)); break;
    case EE_UNITS_UPD_REGENERATE_POWER: EEUpdateClass(inContext)->RegeneratePower(EEUpdateUnit(inContext)); break;
    case EE_UNITS_UPD_ROTTING: return (int64_t)(long)ee_units_ucp_call(EE_UNITS_UCP_DO_ROTTING_TIME, NULL, EEUpdateUnit(inContext), 0, 0);
    case EE_UNITS_UPD_GOAL_WORK: EEUpdateUnit(inContext)->mGoalState->Work(EEUpdateUnit(inContext)); break;
    case EE_UNITS_UPD_DONE: EEUpdateClass(inContext)->UpdateDone(EEUpdateUnit(inContext)); break;
    case EE_UNITS_UPD_CONTINUE_PRODUCTION: EEUpdateUnit(inContext)->ContinueProduction(); break;
    case EE_UNITS_UPD_HIDE_CONVERSION_EFFECTS: ee_units_ucp_call(EE_UNITS_UCP_DO_HIDE_CONVERSION, EEUpdateClass(inContext), EEUpdateUnit(inContext), 0, 0); break;
    case EE_UNITS_UPD_ADD_RESOURCE: EEUpdateUnit(inContext)->mPlayer->AddResource((long)inA, (long)inB); break;
    case EE_UNITS_UPD_SAVED_GROUPS_RESET: EEUpdateUnit(inContext)->mPlayer->mSavedGroups.Reset(7, 1); break;
    case EE_UNITS_UPD_X_CARRIER_OPEN_FRACTION: EEUpdateClass(inContext)->GetLastLinkedCarrier(EEUpdateUnit(inContext))->SetOpenFraction(UBitsFloat(inA)); break;
    case EE_UNITS_UPD_X_LINKED_OPEN_FRACTION: EEUpdateClass(inContext)->GetLastLinked(EEUpdateUnit(inContext))->SetOpenFraction(UBitsFloat(inA)); break;
    // ActionChanged's
    case EE_UNITS_ACT_HERD_ATTACK_BACK: EEUpdateUnit(inContext)->mHerd->AttackBack(EEUpdateUnit(inContext), true); break;
    case EE_UNITS_ACT_HERD_UNIT_HIT: EEUpdateUnit(inContext)->mHerd->HandleUnitHit(EEUpdateUnit(inContext)); break;
    case EE_UNITS_UPD_X_RETURN_TO_CONTACT: ee_units_unit_set_goal((uint64_t)(uintptr_t)EEUpdateUnit(inContext), (uint64_t)(uintptr_t)(EEUGRust::NewLocation(&EEUpdateUnit(inContext)->mInitialContactLocation, false, false, true, EEUpdateUnit(inContext)->mInitialContactHeading, false, false)), inA != 0, (int32_t)0); break;
    case EE_UNITS_ACT_RANDOM_ANIMATION_TIME:
        EEUpdateUnit(inContext)->SetAnimationTime(gPhysics->GetRandom(0L, (long)EEUpdateUnit(inContext)->mStats->mModel->mHoldTimes[EEUpdateUnit(inContext)->GetAnimation()]));
        break;
    case EE_UNITS_ACT_UNIT_GOAL_DONE: EEUpdateUnit(inContext)->mPlayer->UnitGoalDone(EEUpdateUnit(inContext)); break;
    case EE_UNITS_UPD_X_ACTION_CHANGED_OF: ee_units_uck_call(EE_UNITS_UCK_DO_ACTION_CHANGED, EEObjectOf<EEComplexUnit>(inA)->mUnitClass, EEObjectOf<EEComplexUnit>(inA), 0, 0, 0, 0.0f); break;
    case EE_UNITS_ACT_GOAL_STEP: EEUpdateUnit(inContext)->mGoalState->Step(EEUpdateUnit(inContext)); break;
    case EE_UNITS_ACT_DESELECT: EEUpdateUnit(inContext)->mPlayer->DeselectUnit(EEUpdateUnit(inContext)); break;
    case EE_UNITS_ACT_CLOAK_CHAIN: EEUpdateUnit(inContext)->SetCloakedChain(true); break;
    case EE_UNITS_ACT_KILL: EEUpdateUnit(inContext)->Kill(inA != 0, false, false); break;
    case EE_UNITS_UPD_X_KILL_UNIT: ee_rts_player_kill_unit(EEUpdateUnit(inContext)->mPlayer, static_cast<RTSUnit*>(EEObjectOf<EEComplexUnit>(inA)), false); break;
    case EE_UNITS_ACT_MOVE_TO_TILE_CENTRE: EEUpdateClass(inContext)->MoveToTileCentre(EEUpdateUnit(inContext)); break;
    case EE_UNITS_ACT_FLEE: EEUpdateClass(inContext)->Flee(EEUpdateUnit(inContext)); break;
    case EE_UNITS_ACT_NEXT_WAYPOINT: EEUpdateClass(inContext)->NextWaypoint(EEUpdateUnit(inContext)); break;
    case EE_UNITS_ACT_FACE_YAW: return (static_cast<EEUGRust*>(EEUpdateUnit(inContext)->mGoalState)->Call(EE_UNITS_GOAL_FACE_YAW, (uint64_t)(uintptr_t)(EEUpdateUnit(inContext))) != 0) ? 1 : 0;
    case EE_UNITS_ACT_FIND_PATH: EEUpdateClass(inContext)->FindPath(EEUpdateUnit(inContext)); break;
    case EE_UNITS_ACT_HEAL: ee_units_uc_body(EE_UNITS_UC_DO_HEAL, EEUpdateClass(inContext), EEUpdateUnit(inContext)); break;
    case EE_UNITS_UPD_X_FIND_HEALEE: return ee_units_uc_rest(EE_UNITS_UC_DO_R_FIND_TARGET_NEAR, (EEUpdateClass(inContext)), (EEUpdateUnit(inContext)), 0, UFloatBits((EEUpdateUnit(inContext)->mStats->GetLineOfSight())), (int64_t)(uint64_t)(uintptr_t)(&EEUpdateContextOf(inContext)->mHealee), NULL) != 0;
    case EE_UNITS_UPD_X_SET_HEAL_GOAL: ee_units_unit_set_goal((uint64_t)(uintptr_t)EEUpdateUnit(inContext), (uint64_t)(uintptr_t)(EEUGRust::NewHealUnit(static_cast<EEComplexUnit*>(EEUpdateContextOf(inContext)->mHealee), false)), inA != 0, (int32_t)0); break;
    case EE_UNITS_ACT_PLACE_TRACK_DECAL: ee_gamecpp_fx_place_track_decal(EEUpdateUnit(inContext)); break;
    case EE_UNITS_UPD_X_SOUND_PARAMETERS: ee_units_uck_sound(EEUpdateClass(inContext), static_cast<EEUnit*>(EEUpdateUnit(inContext)), EEObjectOf<EESoundObject>(inA), EEObjectOf<float>(inB), EEObjectOf<float>(inB) + 1, EEObjectOf<float>(inB) + 2); break;
    case EE_UNITS_UPD_X_PLAY_SAMPLE: gSoundManager->Play(EEObjectOf<EESoundObject>(inA)->mSampleID, EEObjectOf<float>(inB)[0], EEObjectOf<float>(inB)[1], EEObjectOf<float>(inB)[2], EEObjectOf<EESoundObject>(inA)->mLooping, NULL); break;
    case EE_UNITS_ACT_HIDE_CONVERSION_EFFECTS:
        // (the temple's too: its copy was the basic priest's body)
        ee_units_ucp_call(EE_UNITS_UCP_DO_HIDE_CONVERSION, EEUpdateClass(inContext), EEUpdateUnit(inContext), 0, 0);
        break;
    case EE_UNITS_UPD_X_FIND_STORAGE: return EEObj(EEUpdateClass(inContext)->FindStorage(EEUpdateUnit(inContext), inA != 0));
    case EE_UNITS_UPD_X_GATHER_AT: ee_units_unit_set_goal((uint64_t)(uintptr_t)EEUpdateUnit(inContext), (uint64_t)(uintptr_t)(EEUGRust::NewGather(NULL, EEObjectOf<EEUnit>(inA), false)), 0, (int32_t)0); break;
    case EE_UNITS_UPD_X_ATTACK_GOAL: return EEObj(EEAttackUnitCast(EEUpdateUnit(inContext)->GetGoal()));
    case EE_UNITS_UPD_X_ATTACK_TARGET: return EEObj(EEObjectOf<EEUGRust>(inA)->GetAttackTarget());
    case EE_UNITS_UPD_X_SET_ATTACK_TARGET: EEObjectOf<EEUGRust>(inA)->SetAttackTarget(EEObjectOf<EEUnit>(inB)); break;
    case EE_UNITS_UPD_X_EXITING_PASSENGER: return EEObj(EEUpdateUnit(inContext)->FindPassenger(EEUpdateUnit(inContext)->mExitingUnitID));
    case EE_UNITS_UPD_X_QUEUE_TAKEOFF: ee_units_atc_queue_request(EEObjectOf<EEComplexUnit>(inA)->mPlayer->mAirTraffic[EEObjectOf<EEComplexUnit>(inA)->mUnitClass->mAirTrafficType - 1], EEUpdateUnit(inContext), EEObjectOf<EEComplexUnit>(inA), 0); break;
    case EE_UNITS_UPD_X_GATE_SOUND: return EEObj(EESoundObject::Get(kSoundGate));
    case EE_UNITS_UPD_X_PLAY_SOUND: EEObjectOf<EESoundObject>(inA)->Play(EEObjectOf<float>(inB)[0], EEObjectOf<float>(inB)[1], EEObjectOf<float>(inB)[2]); break;
    case EE_UNITS_UPD_X_NEXT_WAYPOINT_POINT: return (long)ee_units_waypoints_start(EEUpdateUnit(inContext)->mWaypoints.mList, &(*EEObjectOf<GE3DPoint>(inA)).mX, NULL);
    case EE_UNITS_UPD_X_SET_HEIGHT_AT: EEUpdateUnit(inContext)->SetHeight(EEUpdateClass(inContext)->GetHeightAt(EEUpdateUnit(inContext), *EEObjectOf<GE3DPoint>(inA))); break;
    case EE_UNITS_ACT_CLASS_ACTION_CHANGED: ee_units_uck_call(EE_UNITS_UCK_DO_ACTION_CHANGED, EEUpdateClass(inContext), EEUpdateUnit(inContext), 0, 0, 0, 0.0f); break;
    default: break;
    }
    return 0;
}

}  // namespace

// the host table's reads and acts (ee_sim units upd_entry.rs makes the table over an EEUpdateContext)
extern "C" int64_t ee_units_upd_read(void* inContext, int32_t inCode) { return EEUpdateRead(inContext, inCode); }
extern "C" int64_t ee_units_upd_act(void* inContext, int32_t inCode, int64_t inA, int64_t inB) { return EEUpdateAct(inContext, inCode, inA, inB); }

// (EEUnitClassUpdate and EEUnitClassActionChanged: inline in ee/EEUnitUpdate.h)
