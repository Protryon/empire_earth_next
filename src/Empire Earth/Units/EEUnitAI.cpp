// C:\EEX\Empire Earth\Units\EEUnitAI.cpp (file name inferred: no __FILE__; it sorts between EEUnitAction.cpp and
// EEUnitClass.cpp). The unit classes' default action handling (EEUnitClass +0x74, run when a unit starts an action of
// its AI script) and default trigger tests (EEUnitClass +0xa0, EEUnitTrigger::Evaluate asks it). 0x22d95f..0x22f272.
#include <windows.h>
#include <stdio.h>

#include "lle/LowLevelEngine.h"
#include "lle/GETerrainMesh.h"
#include "lle/U2DRectangle.h"

#include "ee/EEPlayer.h"
#include "ee/EEUGRust.h"
#include "ee/EEAIArea.h"
#include "ee/EEHerd.h"
#include "ee/EEUnitBehavior.h"
#include "ee/EEAreaUtilities.h"
#include "ee/EEPhysics.h"
#include "ee/EmpireEarth.h"
#include "ee/EEMap.h"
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
#include "lle/USingleton.h"
#include "lle/SESoundManager.h"
#include "ee/EEPhysicsModel.h"
#include "ee/EEGameVariant.h"
#include "ee/EECalamityManager.h"
#include "ee/EESoundObject.h"
#include "ee/EEGameSound.h"
#include "rust/sim/units.h"
#include "rust/game/gamecpp.h"
#include <algorithm>
#include "ee/EEUnit.h"
#include "ee/EECalamityClass.h"
#include "ee/EEUnitUtilities.h"
#include "ee/EEAIContinent.h"
#include "ee/EEAIPathArea.h"
#include "ee/EEAIContinentManager.h"
#include "ee/EEMapDimensions.h"
#include "ee/EEEvent.h"
#include "ee/EESaveGameFiles.h"
#include "ee/EEGraphicEffect.h"
#include "ee/EERules.h"
#include "ee/EEAIForest.h"
#include "ee/EEUIManager.h"
#include "ee/EEUIFMainGame.h"
#include "ee/EEDataPreLoading.h"
#include "ee/EEUserInterface.h"
#include "ee/EEStringIDs.h"
#include "lle/UResourceFile.h"
#include "rust/game/tech_tree.h"
#include "rust/sim/combat.h"
#include "rust/sim/scenario.h"
#include "ee/EEFormation.h"
#include "ee/EEAEManager.h"
#include "ee/EEAreaEffectTemplate.h"
#include "ee/EETown.h"
#include "ee/EECivPowersManager.h"
#include "ee/EEUnitHost.h"
#include "ee/EEDoppelganger.h"
#include "rust/game/screens.h"

// The obstacle wait time scale at 0x4c2374 (a long, 4000; EvaluateCondition reads it at 0x22eca0). Its owning unit
// is not recoverable, so it is only declared here (provisional name).
extern long gUnitAIWaitScale;
extern FSPath* gDataPath;


// New (R5b.4, the thirty-fourth round): the trigger answers are Rust (ee_units cls_condition.rs: every kind's body and
// the common one, golden USST kind 2); this switch is their host, each case the original's expression or statement.
// The units' lane, round 8: the compound cases and EEUnitClass::AttackNearby (0x22d95f) are Rust (uai_cond.rs), each
// statement an EE_UNITS_UAI_* case
static EEComplexUnit* CondUnit(uint64_t inUnit) { return static_cast<EEComplexUnit*>((EEUnit*)(uintptr_t)inUnit); }
static EEUnit* CondSimple(uint64_t inUnit) { return (EEUnit*)(uintptr_t)inUnit; }

// the statements' shared locals: the drop location's and the ground point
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
    case EE_UNITS_COND_FRAME_COUNT: return theUnit->GetModel()->mFrameCounts[theUnit->GetAnimation()];
    // the waypoints' cases: Rust (cls_host.rs over waypoints.rs)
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
    case EE_UNITS_UAI_FIND_DROP: return EEObj(EECombatFindDropLocation(theUnit, NULL, sCondPoint));
    case EE_UNITS_UAI_POINT: CondPoint(ioIo, sCondPoint); return 0;
    case EE_UNITS_UAI_CLEAR_POINT: sCondPoint = GE3DPoint(0.0f, 0.0f, 0.0f); return 0;
    case EE_UNITS_UAI_CP_RESPONSE_RANGE: ioIo->f = theUnit->mPlayer->mComputerPlayer->mMaxAttackResponseRange; return 0;
    case EE_UNITS_UAI_DEFAULT_RESPONSE_RANGE: ioIo->f = gCPBehaviors[kCPBehaviorMaximumAttackResponseRange].mFloatValue; return 0;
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
    // ---- the unit AI script file's read (ee_units script.rs OpSource; inA the file spec, or the name and inB its length)
    case EE_UNITS_SCRIPT_H_NAME: sScriptName.Copy((const char*)std::string((const char*)(uintptr_t)inA, (size_t)inB).c_str(), 0, (unsigned long)inB, 0, true); return 0;
    case EE_UNITS_SCRIPT_H_FIND: return gDataPath->FindFile("Unit AI Scripts\\" + sScriptName + ".tai", *(FSFileSpec**)(uintptr_t)inA);
    case EE_UNITS_SCRIPT_H_OPEN: return ((FSFileSpec*)(uintptr_t)inA)->Open(kFileAccessRead);
    case EE_UNITS_SCRIPT_H_GET_LENGTH: ((FSFileSpec*)(uintptr_t)inA)->GetLength(*(unsigned long*)(uintptr_t)inB); return 0;
    case EE_UNITS_SCRIPT_H_READ: ((FSFileSpec*)(uintptr_t)inA)->Read((char*)(uintptr_t)inB, (unsigned long)inC, *(unsigned long*)(uintptr_t)inD); return 0;
    case EE_UNITS_SCRIPT_H_CLOSE: ((FSFileSpec*)(uintptr_t)inA)->Close(); return 0;
    case EE_UNITS_SCRIPT_H_DELETE: FSDeleteFile((FSFileSpec*)(uintptr_t)inA); return 0;
    }
    return 0;
}

// ---- EEUnitUpdate.cpp (folded in, units round 16; new in R5b.4 leaf 6, rounds 12 and 13): the host of the unit
// classes' Update sequences and ActionChanged decisions (ee/EEUnitUpdate.h; ee_sim units update.rs, actions.rs).
// Rust decides which of a unit's leaves run and in which order; each read and operation here is one expression or
// call of the original bodies, through the class (its virtuals dispatch as before) and the unit. TEST ONLY: every
// call is noted (USST kinds 12 and 13) while the capture runs.
namespace {

// the host's context, EEUpdateContext: the class, the unit, an ActionChanged's healee found
// (EE_UNITS_ACT_FIND_HEALEE), the nearest airport found (EE_UNITS_ACT_FIND_NEAREST_AIRPORT); the Rust record
// EeUnitsUpdateContext (upd_entry.rs, a cbindgen rename)

// (the initial contact location and heading, EEUpdateContact: ee_sim units upd_split.rs update_contact)

template <class T> T* EEObjectOf(int64_t inHandle) { return reinterpret_cast<T*>(static_cast<uintptr_t>(inHandle)); }

EEUpdateContext* EEUpdateContextOf(void* inContext) { return static_cast<EEUpdateContext*>(inContext); }
EEComplexUnit* EEUpdateUnit(void* inContext) { return EEUpdateContextOf(inContext)->mUnit; }
EEUnitClass* EEUpdateClass(void* inContext) { return EEUpdateContextOf(inContext)->mClass; }

}  // namespace

// the host table's reads and acts (ee_sim units upd_entry.rs makes the table over an EEUpdateContext)
extern "C" int64_t ee_units_upd_read(void* inContext, int32_t inCode)
{
    switch (inCode) {
    case EE_UNITS_UPD_R_ANIMAL_ON_MAP: return EEHerd::IsAnimalOnMap(EEUpdateUnit(inContext)) ? 1 : 0;
    // (the plain member reads are Rust's: ee_units update_views.rs)
    case EE_UNITS_UPD_R_CALAMITY_CAMOUFLAGE: return USingleton<EECalamityManager>::GetInstance()->IsCalamityActive(0x17) ? 1 : 0;
    case EE_UNITS_UPD_R_WORK_TIME_FACTOR: return (int64_t)UFloatBits(::gWorld.GetGameVariant()->mWorkTimeFactor);
    // ActionChanged's
    case EE_UNITS_ACT_R_SWIMMING: return EEUpdateUnit(inContext)->IsSwimming() ? 1 : 0;
    case EE_UNITS_ACT_R_RANDOM: return (int64_t)UFloatBits(gPhysics->GetRandom());
    default: return 0;
    }
}

extern "C" int64_t ee_units_upd_act(void* inContext, int32_t inCode, int64_t inA, int64_t inB)
{
    // (the one-member stores and the death effect are Rust's: ee_units update_views.rs view_act; the notes (USST
    // kinds 12, 13) and the compound cases' choices too: update_views.rs, upd_split.rs; each statement a case here)
    switch (inCode) {
    case EE_UNITS_UPD_PHYSICS_STEP: EEUpdateClass(inContext)->mPhysicsModel->Step(EEUpdateUnit(inContext)); break;
    case EE_UNITS_UPD_SAVED_GROUPS_RESET: EEUpdateUnit(inContext)->mPlayer->mSavedGroups.Reset(7, 1); break;
    // ActionChanged's
    case EE_UNITS_ACT_HERD_ATTACK_BACK: EEUpdateUnit(inContext)->mHerd->AttackBack(EEUpdateUnit(inContext), true); break;
    case EE_UNITS_ACT_HERD_UNIT_HIT: EEUpdateUnit(inContext)->mHerd->HandleUnitHit(EEUpdateUnit(inContext)); break;
    case EE_UNITS_ACT_RANDOM_ANIMATION_TIME:
        EEUpdateUnit(inContext)->SetAnimationTime(gPhysics->GetRandom(0L, (long)EEUpdateUnit(inContext)->mStats->mModel->mHoldTimes[EEUpdateUnit(inContext)->GetAnimation()]));
        break;
    case EE_UNITS_UPD_X_KILL_UNIT: ee_rts_player_kill_unit(EEUpdateUnit(inContext)->mPlayer, static_cast<RTSUnit*>(EEObjectOf<EEComplexUnit>(inA)), false); break;
    case EE_UNITS_ACT_PLACE_TRACK_DECAL: ee_gamecpp_fx_place_track_decal(EEUpdateUnit(inContext)); break;
    case EE_UNITS_UPD_X_PLAY_SAMPLE: gSoundManager->Play(EEObjectOf<EESoundObject>(inA)->mSampleID, EEObjectOf<float>(inB)[0], EEObjectOf<float>(inB)[1], EEObjectOf<float>(inB)[2], EEObjectOf<EESoundObject>(inA)->mLooping, NULL); break;
    case EE_UNITS_UPD_X_QUEUE_TAKEOFF: ee_units_atc_queue_request(EEObjectOf<EEComplexUnit>(inA)->mPlayer->mAirTraffic[EEObjectOf<EEComplexUnit>(inA)->mUnitClass->mAirTrafficType - 1], EEUpdateUnit(inContext), EEObjectOf<EEComplexUnit>(inA), 0); break;
    case EE_UNITS_UPD_X_GATE_SOUND: return EEObj(EESoundObject::Get(kSoundGate));
    case EE_UNITS_UPD_X_PLAY_SOUND: EEObjectOf<EESoundObject>(inA)->Play(EEObjectOf<float>(inB)[0], EEObjectOf<float>(inB)[1], EEObjectOf<float>(inB)[2]); break;
    default: break;
    }
    return 0;
}

// (EEUnitClassUpdate and EEUnitClassActionChanged: inline in ee/EEUnitUpdate.h)

// ---- was EEUGRust.cpp (folded, units round 17): the goals whose class moved whole to Rust: EEUGPatrol's range
// 0x227de8..0x2283bc, EEUGCastCalamity's 0x220986..0x2213dd, EEUGExplore's 0x2213dd..0x221d98,
// EEUGUnloadTransport's 0x2283bc..0x228c4c, the load goals' 0x22585a..0x227621 (ee/EEUGRust.h; ee_units
// rust_goal.rs).
// New (port; docs/RUST_PLAN.md R5b.4, rounds 16 and 17): the goals whose class moved whole into Rust
// (ee/EEUGRust.h). Each virtual is one call of the Rust body (ee_units rust_goal.rs, by mKind) over the host below:
// one operation callback whose cases are the reads and world calls the bodies make (the units, the patrol group's
// walk, the calamity classes and manager, the explore goal's map, path and continent queries, the transport
// classes, the garrisons, the typed file calls, the texts). The base goal's own fields, save and checksum stay
// EEUnitGoal's.
// the location goal's host hands the unit's transformation to ee_ge's GeTransformation (the same 4x4 floats)
static_assert(sizeof(GETransformation) == 64, "GETransformation is ee_ge's GeTransformation");

// ---- the gather goal's world work (EEUGGather.cpp's helpers; the goal itself is gather.rs)

// EEAIContinentManager's inline forest id (ee/EEAIContinentManager.h declares it; EEAIForest is complete here). Its
// out-of-line COMDAT is 0x625272 (GatherNextTree's first call; the second is expanded)
inline unsigned short EEAIContinentManager::GetForestIDAt(const EETileLocation& inTile)
{
    EEAIForest* theForest = this->GetForestAt(inTile);
    return theForest != NULL ? theForest->GetID() : 0;
}


namespace {

// where a body's file calls and text go: rust_goal.rs EeUnitsGoalContext (the file calls are Rust's, goal_obj.rs
// file_call; the text is a UWideString*, the dump a FILE*)
static_assert(sizeof(EeUnitsGoalContext) == 3 * sizeof(void*), "EeUnitsGoalContext: file, text, dump");

UWideString& TextOf(void* inContext) { return *static_cast<UWideString*>(static_cast<EeUnitsGoalContext*>(inContext)->text); }

uint64_t Handle(const void* inObject) { return reinterpret_cast<uintptr_t>(inObject); }

template <class T> T* ObjectOf(uint64_t inHandle) { return reinterpret_cast<T*>(static_cast<uintptr_t>(inHandle)); }


// the tiles a split operation hands in place (goal_split.rs: `io.text` names its buffer of U2DPoint<long>)
static_assert(sizeof(U2DPoint<long>) == 2 * sizeof(long), "a tile is two longs (goal_split.rs's c_long pairs)");
U2DPoint<long>* TilesAt(EeUnitsGoalIo* ioArgs) { return reinterpret_cast<U2DPoint<long>*>(const_cast<uint8_t*>(ioArgs->text)); }

// the statements' shared locals (goal_more.rs: each cleared or set where the original declared its local; the plain
// ones are goal_view.rs's cells, whose address the statements that still write them get in ioArgs->i[7])
static std::vector<EEUnit*> sGoalUnits;
static std::vector<EEComplexUnit*> sGoalComplexes;
static std::vector<EETileCoordinate> sGoalTiles;

// FOUNDATION_STARTED's notice of another player's wonder (its chat line)
void WonderStartedChat(EEComplexUnit* inUnit, EEUnit* inTarget)
{
    UWideString theFormat;
    UWideString theName;
    UWideString theText;
    gResource->GetString(IDS_HAS_STARTED_CONSTRUCTING_WONDER, theFormat);
    gResource->GetString(inTarget->mUnitClass->mNameStringID, theName);
    sprintf(theText, (const char*)theFormat, (const char*)inUnit->mPlayer->mName, (const char*)theName);
    gUserInterface->AddChatLogEntry(theText, 1);
}

// one operation (EE_UNITS_GOAL_HOST_*) of a body: inA, inB the handles it names, ioArgs the rest
// (the plain reads of a unit, its class, stats and player are Rust's views: rust_goal.rs read_unit; the compound
// operations are split into these statements in Rust, in the original's order: goal_split.rs)
int64_t GoalOp(void* inContext, int32_t inOp, uint64_t inA, uint64_t inB, EeUnitsGoalIo* ioArgs)
{
    GE3DPoint thePoint(ioArgs->f[0], ioArgs->f[1], ioArgs->f[2]);
    switch (inOp) {
    // (the file calls: Rust's, goal_obj.rs file_call)
    case EE_UNITS_GOAL_HOST_X_HAS_TEXT: return static_cast<EeUnitsGoalContext*>(inContext)->text != NULL;
    case EE_UNITS_GOAL_HOST_X_APPEND_TEXT: TextOf(inContext) += std::string((const char*)ioArgs->text, ioArgs->len).c_str(); return 0;
    case EE_UNITS_GOAL_HOST_X_APPEND_DUMP: fputs(std::string((const char*)ioArgs->text, ioArgs->len).c_str(), static_cast<FILE*>(static_cast<EeUnitsGoalContext*>(inContext)->dump)); return 0;
    case EE_UNITS_GOAL_HOST_APPEND_CLASS_NAME: TextOf(inContext) += (const char*)ObjectOf<EEUnit>(inA)->mUnitClass->mName; return 0;

    // the patrol's (the groups' own calls are Rust's: rust_goal.rs)

    // the cast calamity's
    case EE_UNITS_GOAL_HOST_X_CALAMITY_CLASS_OF: return Handle(EECalamityManager::GetInstance()->GetCalamityClass((EECalamityEnum)ioArgs->i[0]));
    case EE_UNITS_GOAL_HOST_CALAMITY_PLACE: ObjectOf<EECalamityClass>(inA)->Place(ObjectOf<EEComplexUnit>(inB), (unsigned long)ioArgs->i[0], (unsigned long)ioArgs->i[1]); return 0;
    case EE_UNITS_GOAL_HOST_X_CREATE_UNIT_CALAMITY: return EECalamityManager::GetInstance()->CreateUnitCalamity((unsigned long)ioArgs->i[0], (unsigned long)ioArgs->i[1], (unsigned long)ioArgs->i[2], (unsigned long)ioArgs->i[3]);
    case EE_UNITS_GOAL_HOST_X_CREATE_LOCATION_CALAMITY: return EECalamityManager::GetInstance()->CreateLocationCalamity((unsigned long)ioArgs->i[0], (unsigned long)ioArgs->i[1], (long)ioArgs->i[2], (long)ioArgs->i[3], (unsigned long)ioArgs->i[4]);
    case EE_UNITS_GOAL_HOST_X_CREATE_GLOBAL_CALAMITY: return EECalamityManager::GetInstance()->CreateGlobalCalamity((unsigned long)ioArgs->i[0], (unsigned long)ioArgs->i[1], (unsigned long)ioArgs->i[3]);
    case EE_UNITS_GOAL_HOST_RESET_SAVED_GROUP: ObjectOf<EEComplexUnit>(inA)->mPlayer->mSavedGroups.Reset(6, 1); return 0;
    case EE_UNITS_GOAL_HOST_CAN_CAST_AT: return ObjectOf<EECalamityClass>(inA)->EECalamityClass::CanCastAt(ObjectOf<EEComplexUnit>(inB), *ObjectOf<GE3DPoint>((uint64_t)ioArgs->i[7]), (unsigned long)ioArgs->i[0], (unsigned long)ioArgs->i[1], true, NULL) == 0;
    // the explore goal's
    case EE_UNITS_GOAL_HOST_X_AREA_TOP: return ObjectOf<EEAIPathArea>(inA)->GetHullBounds().mTop;
    case EE_UNITS_GOAL_HOST_X_AREA_BOTTOM: return ObjectOf<EEAIPathArea>(inA)->GetHullBounds().mBottom;
    case EE_UNITS_GOAL_HOST_X_AREA_LEFT: return ObjectOf<EEAIPathArea>(inA)->GetHullBounds().mLeft;
    case EE_UNITS_GOAL_HOST_X_AREA_RIGHT: return ObjectOf<EEAIPathArea>(inA)->GetHullBounds().mRight;
    case EE_UNITS_GOAL_HOST_X_MAP_TILE: return Handle(::gWorld.mMap->GetTile((long)ioArgs->i[0], (long)ioArgs->i[1]));
    case EE_UNITS_GOAL_HOST_X_EDGE_TILE: return ::gWorld.mMap->IsEdgeTile((long)ioArgs->i[0], (long)ioArgs->i[1]);
    case EE_UNITS_GOAL_HOST_X_TILE_VISIBLE: return ObjectOf<EEMapTile>(inB)->IsVisibleTo(ObjectOf<EEComplexUnit>(inA)->mPlayer);
    case EE_UNITS_GOAL_HOST_X_SPACE_MAP: return ::gWorld.mMap->mTerrainMesh.GetIsSpaceMap();
    case EE_UNITS_GOAL_HOST_X_MAP_WIDTH: return gMapWidth;
    case EE_UNITS_GOAL_HOST_X_MAP_HEIGHT: return gMapHeight;
    case EE_UNITS_GOAL_HOST_X_MAP_L195614: return ::gWorld.mMap->mL195614;
    case EE_UNITS_GOAL_HOST_X_MAP_L195610: return ::gWorld.mMap->mL195610;
    case EE_UNITS_GOAL_HOST_X_CONTINENT_AT: return Handle(static_cast<EEAIArea*>(gContinentManager.GetContinentAt(ObjectOf<EEComplexUnit>(inA))));
    case EE_UNITS_GOAL_HOST_X_RANDOM_CONTINENT: return Handle(static_cast<EEAIArea*>(static_cast<EEAIContinent*>(gContinentManager.GetRandomContinent(kContinentCategoryNone, gPhysics->mRandom))));
    // the unload transport's
    case EE_UNITS_GOAL_HOST_X_SOUND_GET: return Handle(EESoundObject::Get((long)ioArgs->i[0]));
    case EE_UNITS_GOAL_HOST_X_SOUND_PLAY: ObjectOf<EESoundObject>(inA)->Play(ioArgs->f[0], ioArgs->f[1], ioArgs->f[2]); return 0;
    case EE_UNITS_GOAL_HOST_X_SOUND_PLAY_PLAIN: ObjectOf<EESoundObject>(inA)->Play(); return 0;

    // the load goals' (the unit and class reads give zeros for no unit; the class's are Rust's views)
    // goal_more.rs's (BOARDING, the rendezvous units, SURROUNDING_TILES, NEXT_RESOURCE, RESOURCE_OF_KIND, MINING_BEAM)
    case EE_UNITS_GOAL_HOST_X_UNITS_CLEAR: sGoalUnits.clear(); return 0;
    case EE_UNITS_GOAL_HOST_X_UNITS_PUSH: sGoalUnits.push_back(ObjectOf<EEUnit>(inB)); return 0;
    case EE_UNITS_GOAL_HOST_X_COMPLEXES_CLEAR: sGoalComplexes.clear(); return 0;
    case EE_UNITS_GOAL_HOST_X_COMPLEXES_PUSH: sGoalComplexes.push_back(ObjectOf<EEComplexUnit>(inB)); return 0;
    case EE_UNITS_GOAL_HOST_X_NEXT_RESOURCE: return Handle(((EEUnit*)(uintptr_t)ee_units_uc_rest(EE_UNITS_UC_DO_R_FIND_NEXT_RESOURCE, (ObjectOf<EEComplexUnit>(inA)->mUnitClass), (ObjectOf<EEComplexUnit>(inA)), (uint64_t)(uintptr_t)(ObjectOf<EEUnit>(inB)), (int64_t)((long)ioArgs->i[0]), (int64_t)(uint64_t)(uintptr_t)(&sGoalUnits), NULL)));
    case EE_UNITS_GOAL_HOST_X_RESOURCE_OF_KIND: return Handle((EEUnit*)(uintptr_t)ee_units_ucn_resource_of_kind(EEUnitClass::H((ObjectOf<EEComplexUnit>(inA)->mUnitClass)), (uint32_t)(ObjectOf<EEComplexUnit>(inA)->mUnitClass)->mCategory, EEUnitClass::H((ObjectOf<EEComplexUnit>(inA))), EEUnitClass::H((ObjectOf<EEUnit>(inB))), EEUnitClass::H((ObjectOf<EEUnit>((uint64_t)ioArgs->i[3]))), (int32_t)((long)ioArgs->i[0]), (uint32_t)((unsigned long)ioArgs->i[1]), EEUnitClass::H((&sGoalUnits)), (ioArgs->i[2] != 0)));
    case EE_UNITS_GOAL_HOST_X_TILES_CLEAR: sGoalTiles.clear(); return 0;
    case EE_UNITS_GOAL_HOST_X_SURROUNDING_FILL: ee_units_ucn_surrounding_tiles(EEUnitClass::H((ObjectOf<EEComplexUnit>(inA)->mUnitClass)), EEUnitClass::H((ObjectOf<EEComplexUnit>(inA))), EEUnitClass::H(&sGoalTiles), (int32_t)1, 0); return 0;
    case EE_UNITS_GOAL_HOST_X_TILES_COUNT: return (int64_t)sGoalTiles.size();
    case EE_UNITS_GOAL_HOST_X_TILE_X: return sGoalTiles[(size_t)ioArgs->i[0]].GetX();
    case EE_UNITS_GOAL_HOST_X_TILE_Y: return sGoalTiles[(size_t)ioArgs->i[0]].GetY();
    case EE_UNITS_GOAL_HOST_X_MINING_BEAM_EFFECT: ::gWorld.GetEffectManager()->CreateEffect(ObjectOf<EEComplexUnit>(inA), thePoint, EEGraphicEffect::Get(kGraphicEffectSpaceCitizenMiningBeam), ObjectOf<EEEffectHandle>((uint64_t)ioArgs->i[7]), 0); return 0;
    case EE_UNITS_GOAL_HOST_X_FIND_RENDEZVOUS: ee_units_ucn_rendezvous_tiles((uint64_t)(uintptr_t)(EEUnitClassOfKind<EE_CLASS_KIND_TRANSPORT>(ObjectOf<EEComplexUnit>(inA)->GetUnitClass())), (uint64_t)(uintptr_t)(&sGoalComplexes), (uint64_t)(uintptr_t)(ObjectOf<EEComplexUnit>(inA)), (long(*)[2])(&TilesAt(ioArgs)[0]), (long(*)[2])(&TilesAt(ioArgs)[1])); return 0;
    case EE_UNITS_GOAL_HOST_X_NODE_NEW_CLASS: return ((EEEventEffect*)ee_scenario_ev_effect_at((unsigned long)(EEEvent::Get(ObjectOf<EETechTreeNode>(inA)->mData->mResearchedEvent)->GetEffect(0))))->mNewUnitClass;
    case EE_UNITS_GOAL_HOST_GENERATE: ioArgs->f[0] = gPhysics->mRandom.Generate(); return 0;
    // the build/repair goal's
    // (EE_UNITS_GOAL_HOST_BUILD_UNIT's reads are Rust's views: rust_goal.rs build_unit_fields)
    case EE_UNITS_GOAL_HOST_X_SPACE_WALL: EECreateSpaceWallEnergyWall(ObjectOf<EEComplexUnit>(inA)); return 0;
    case EE_UNITS_GOAL_HOST_X_PLAY_SAMPLE: gSoundManager->Play(ObjectOf<EESoundObject>(inA)->mSampleID, ObjectOf<EESoundObject>(inA)->mVolume, 0.0f, 1.0f, false, NULL); return 0;
    case EE_UNITS_GOAL_HOST_X_MAIN_GAME_FORM: return Handle(gUIManager->GetMainGameForm());
    case EE_UNITS_GOAL_HOST_X_REFRESH_GROUP: gUIManager->GetMainGameForm()->mRefreshGroup = true; return 0;
    case EE_UNITS_GOAL_HOST_X_SCALED_COST: return ObjectOf<EEComplexUnit>(inA)->GetPlayer()->ScaleCost(ee_gamecpp_tech_obj_cost(ObjectOf<EETechTreeNode>(inB), (long)(unsigned long)ioArgs->i[0], 0x20, 1.0f));
    case EE_UNITS_GOAL_HOST_GATE_SIDE_PART: return EEUnitClassOfKind<EE_CLASS_KIND_GATE>(ObjectOf<EEComplexUnit>(inA)->mUnitClass)->IsSidePart(ObjectOf<EEComplexUnit>(inA));
    case EE_UNITS_GOAL_HOST_X_ADD_EVENT: ObjectOf<EEPlayer>(inA)->mEvents.AddEvent(U2DPoint<long>(ObjectOf<EEUnit>(inB)->mTileX, ObjectOf<EEUnit>(inB)->mTileY), 2, ObjectOf<EEPlayer>(inA), (long)ioArgs->i[0], false); return 0;
    case EE_UNITS_GOAL_HOST_CAN_AFFORD_REPAIR: return ObjectOf<EEComplexUnit>(inA)->mPlayer->CanAffordRepair(ObjectOf<EEUnit>(inB), ObjectOf<EEComplexUnit>(inA), (unsigned long)ioArgs->i[0]);
    case EE_UNITS_GOAL_HOST_X_WONDER_CHAT: WonderStartedChat(ObjectOf<EEComplexUnit>(inA), ObjectOf<EEUnit>(inB)); return 0;
    case EE_UNITS_GOAL_HOST_X_POST_UNLOAD_CLASS:
        gDataPreLoading->PostUnloadUnitClass(ObjectOf<EEComplexUnit>(inA)->mPlayer->mPlayerID, ObjectOf<EEComplexUnit>(inA)->mUnitClass->GetUnitType());
        return 0;
    // the gather goal's
    case EE_UNITS_GOAL_HOST_X_CP_ACTIVE_GROUP: return Handle(ObjectOf<EEComputerPlayer>(inA)->mActiveGroup);
    case EE_UNITS_GOAL_HOST_X_FIND_LOADED_GHOST: return Handle(EEFindLoadedGhost((unsigned long)inA));
    case EE_UNITS_GOAL_HOST_X_FIND_LOADED_GHOST_UNIT: return Handle(static_cast<EEUnit*>(ee_gamecpp_find_loaded_ghost_unit((unsigned long)inA)));
    // the gathering's (world.rs: BeginGathering, Work, SearchNavalResource)
    case EE_UNITS_GOAL_HOST_X_WORK_TIME_FACTOR: ioArgs->f[0] = EEGameVariant::GetGameVariant(::gWorld.mGameOptions.mVariant)->mWorkTimeFactor; return 0;
    case EE_UNITS_GOAL_HOST_HIGH_TECH_TOOLS: return EEGetRules().Epoch(ObjectOf<EEComplexUnit>(inA)->mPlayer->mTechnologies->mCurrentEpoch).mHighTechTools;
    // the location goal's
    // the world searches' queries (world.rs): unit lists into the sink, tiles as ee_units_goal_push_tile
    // the combat goals' operations (ee_combat EE_COMBAT_G_*, from 1000; TELL_GROUP, PATH_ATTEMPTS and the plain reads:
    // goal_objects.rs), each the original's statement
    case EE_COMBAT_G_VERIFY_TARGET:
        ESVERIFY_AT(ee_units_uu_targetable(inA, (uint64_t)(uintptr_t)ObjectOf<EEUnit>((uint64_t)ioArgs->i[0])->GetClass(), 0) != 0, 729);
        ESVERIFY_AT(ObjectOf<EEUnit>((uint64_t)ioArgs->i[0])->GetClass()->GetWeapon() >= 0 && ObjectOf<EEUnit>((uint64_t)ioArgs->i[0])->GetClass()->GetWeapon() < keeucwTotal, 730);
        return 0;
    case EE_COMBAT_G_CLASS_NAME: return ObjectOf<EEComplexUnit>(inA)->mUnitClass != NULL ? (int64_t)(uintptr_t)(const char*)ObjectOf<EEComplexUnit>(inA)->mUnitClass->mName : 0;
    }
    return 0;
}

// one body (EE_UNITS_GOAL_*) of inGoal; inA, inB, ioArgs as it takes them; the file or the text it writes
int64_t Goal(int inOperation, const EEUGRust* inGoal, uint64_t inA = 0, uint64_t inB = 0,
             EeUnitsGoalIo* ioArgs = NULL, FSFile* inFile = NULL, UWideString* inText = NULL, FILE* inDump = NULL)
{
    EeUnitsGoalContext theContext = {inFile, inText, inDump};
    EeUnitsGoalHost theHost = {&theContext, GoalOp};
    EeUnitsGoalIo theArgs = {};
    return ee_units_rust_goal(inOperation, inGoal->mKind, Handle(inGoal), inA, inB,
                              ioArgs != NULL ? ioArgs : &theArgs, &theHost);
}

}  // namespace

// the goal's members are the Rust object's head (ee_units goal_obj.rs)
static_assert(sizeof(EEUnitGoal) == sizeof(EeUnitsGoalBase), "EEUnitGoal is EeUnitsGoalBase");

// the world host of the goals' context-free calls (EEUnitGoal::Call)
static const int sGoalHostRegistered = (ee_units_goal_register_host(GoalOp), 0);

// (CreateGoal: ee_units goal_calls.rs ee_units_goal_create)

// (the location goal, location.rs: its constructors and accessors are inline in ee/EEUnitGoal.h)

EEUGRust* EEUGRust::NewLoad(unsigned char inKind, EEComplexUnit* inContainer, std::vector<EEComplexUnit*>& inUnits,
                            bool inArg)
{
    std::sort(inUnits.begin(), inUnits.end(),
              [](EEComplexUnit* inFirst, EEComplexUnit* inSecond) { return inFirst->mUnitID < inSecond->mUnitID; });
    inUnits.erase(std::unique(inUnits.begin(), inUnits.end()), inUnits.end());
    return reinterpret_cast<EEUGRust*>(ee_units_goal_new_load(inKind, inArg, Handle(inContainer), &inUnits));   // goal_calls.rs
}

void EEUGRust::DumpOutOfSynch(FILE* inFile) { Goal(EE_UNITS_GOAL_DUMP, this, 0, 0, NULL, NULL, NULL, inFile); }

void EEUGRust::GetDebugLine(UWideString& ioText) { Goal(EE_UNITS_GOAL_DEBUG_LINE, this, 0, 0, NULL, NULL, &ioText); }

// ---- the C++ of EEGatherNextTree's Rust body (ee_units uu_gather_tree.rs; EE_UNITS_GT_*): the forests

template <class T> static T* GtObj(uint64_t inHandle) { return reinterpret_cast<T*>(static_cast<uintptr_t>(inHandle)); }

extern "C" int64_t ee_units_gt_host(int32_t inOp, uint64_t inA, uint64_t inB, int64_t inC, int64_t inD, float (*ioF)[4])
{
    switch (inOp) {
    case EE_UNITS_GT_FOREST_ID: return gContinentManager.GetForestIDAt(U2DPoint<long>((long)inC, (long)inD));
    case EE_UNITS_GT_FOREST: return (int64_t)(uintptr_t)gContinentManager.GetForests()[(unsigned short)inC];
    case EE_UNITS_GT_FOREST_TILES: return GtObj<EEAIForest>(inA)->GetNumTiles();
    }
    return 0;
}

// out of line from ee/EEUnitGoal.h (its Rust function headers stay out of it)
void EEUnitGoal::operator delete(void* inGoal) { ee_units_goal_dealloc(static_cast<EeUnitsGoalBase*>(inGoal)); }
EEUnitGoal::~EEUnitGoal() { this->Call(EE_UNITS_GOAL_DESTROY); }
void EEUnitGoal::GetDestination(EEComplexUnit* inUnit, GE3DPoint& outLocation) { ee_units_goal_point(EE_UNITS_GOAL_DESTINATION, this->Base(), H(inUnit), (float(*)[3])&outLocation.mX, true); }
bool EEUnitGoal::IsActive(unsigned long* outValue) { return ee_units_goal_is_active(this->Base(), outValue); }
EEUnitGoal* EEUnitGoal::Clone() { return reinterpret_cast<EEUnitGoal*>(static_cast<uintptr_t>(this->Call(EE_UNITS_GOAL_CLONE, 0, this->mB1C))); }
long EEUnitGoal::GetOutOfSynchChecksum() { return (long)this->Call(EE_UNITS_GOAL_CHECKSUM); }
void EEUnitGoal::GetGoalLocation(GE3DPoint& outLocation) { ee_units_goal_point(EE_UNITS_GOAL_LOCATION, this->Base(), 0, (float(*)[3])&outLocation.mX, true); }
long EEUnitGoal::GetStartAction() { return (long)this->Call(EE_UNITS_GOAL_START_ACTION); }
void EEUnitGoal::SetOwner(EEComplexUnit* inUnit) { this->Call(EE_UNITS_GOAL_SET_OWNER, H(inUnit)); }
void EEUnitGoal::Step(EEComplexUnit* inUnit) { this->Call(EE_UNITS_GOAL_STEP, H(inUnit)); }
void EEUnitGoal::Abandon(EEComplexUnit* inUnit) { this->Call(EE_UNITS_GOAL_ABANDON, H(inUnit)); }
long EEUnitGoal::RepairPointers(unsigned long inMajorVersion, unsigned long inMinorVersion) { return (long)this->Call(EE_UNITS_GOAL_REPAIR, inMajorVersion, inMinorVersion); }
void EEUnitGoal::Start(EEComplexUnit* inUnit) { this->Call(EE_UNITS_GOAL_START, H(inUnit)); }
bool EEUnitGoal::EvaluateCondition(EEComplexUnit* inUnit, unsigned long inEvent) { return this->Call(EE_UNITS_GOAL_EVALUATE, H(inUnit), inEvent) != 0; }
void EEUnitGoal::ReplaceUnit(EEComplexUnit* inOld, EEComplexUnit* inNew, EEComplexUnit* inUnit) { ee_units_goal_call3(EE_UNITS_GOAL_REPLACE_UNIT, this->Base(), H(inOld), H(inNew), (int64_t)H(inUnit), 0, 0); }
bool EEUnitGoal::Suits(EEUnit* inUnit) { return this->Call(EE_UNITS_GOAL_SUITS, H(inUnit)) != 0; }
void EEUnitGoal::Work(EEComplexUnit* inUnit) { this->Call(EE_UNITS_GOAL_WORK, H(inUnit)); }
int64_t EEUnitGoal::Call(int32_t inOperation, uint64_t inA, uint64_t inB, EeUnitsGoalIo* ioArgs) const { return ee_units_goal_call(inOperation, this->Base(), inA, inB, ioArgs); }

EEUnitGoal* EEUnitGoal::New(unsigned char inKind, bool inArg, int32_t inOperation, uint64_t inA, uint64_t inB,
                           EeUnitsGoalIo* ioArgs)
{
    return reinterpret_cast<EEUnitGoal*>(ee_units_goal_new_io(inKind, inArg, inOperation, inA, inB, ioArgs));
}

int64_t EEUnitGoal::Field(int32_t inOperation, int inIndex) const { return ee_units_goal_field(inOperation, this->Base(), inIndex); }
EeUnitsLocationGoal EEUnitGoal::Location() const { return ee_units_location_goal_of(H(this)); }
EeCombatAttackGoal EEUnitGoal::Attack() const { return ee_combat_attack_of(H(this)); }

EEUnitGoal* EEUnitGoal::NewLocation(float inX, float inY, float inZ, bool inArg, bool inIsForcedMove, bool inShouldFace,
                                   float inYaw, bool inIsAutoWaypoint, unsigned char inGroupPathState)
{
    return reinterpret_cast<EEUnitGoal*>(ee_units_goal_new_location(inArg, inX, inY, inZ, inIsForcedMove, inShouldFace, inYaw,
                                                                    inIsAutoWaypoint, inGroupPathState));
}

GE3DPoint EEUnitGoal::GetLocation() const { return PointOf(ee_units_location_goal_point(H(this))); }
void EEUnitGoal::SetLocation(const GE3DPoint& inLocation) { ee_units_location_goal_set_point(H(this), inLocation.GetX(), inLocation.GetY(), inLocation.GetZ()); }
EEUnitGoal* EEUnitGoal::NewPatrol(bool inArg) { return New(9, inArg, EE_UNITS_GOAL_PATROL_NEW_EMPTY); }
EEUnitGoal* EEUnitGoal::NewPatrol(EEPPatrolGroup* inGroup, EEComplexUnit* inTarget, bool inArg) { return New(9, inArg, EE_UNITS_GOAL_NEW_PATROL, H(inGroup), H(inTarget)); }
EEPPatrolGroup* EEUnitGoal::GetPatrolGroup() { return Of<EEPPatrolGroup>(this->Call(EE_UNITS_GOAL_PATROL_GROUP)); }
EEComplexUnit* EEUnitGoal::GetPatrolTarget() { return Of<EEComplexUnit>(this->Call(EE_UNITS_GOAL_PATROL_TARGET)); }
void EEUnitGoal::SetPatrolGroup(EEPPatrolGroup* inGroup) { this->Call(EE_UNITS_GOAL_PATROL_SET_GROUP, H(inGroup)); }

EEUnitGoal* EEUnitGoal::NewCastCalamity(EEComplexUnit* inSource, EEUnit* inTarget, long inTileX, long inTileY,
                                       long inCalamityType, bool inArg)
{
    return reinterpret_cast<EEUnitGoal*>(ee_units_goal_new_call(11, inArg, EE_UNITS_GOAL_NEW_CALAMITY, H(inSource), H(inTarget), inTileX, inTileY, inCalamityType));
}

EEUnitGoal* EEUnitGoal::NewCastCalamity(bool inArg) { return New(11, inArg, EE_UNITS_GOAL_CALAMITY_NEW_EMPTY); }

long EEUnitGoal::GetCalamityType(long* outTileX, long* outTileY, EEUnit** outTarget)
{
    return ee_units_goal_calamity_type(EE_UNITS_GOAL_CALAMITY_FIELDS, this->Base(), outTileX, outTileY,
                                       reinterpret_cast<uint64_t*>(outTarget));
}

EEUnitGoal* EEUnitGoal::NewExplore(bool inArg) { return New(10, inArg, EE_UNITS_GOAL_NEW_EXPLORE); }
EEUnitGoal* EEUnitGoal::NewUnloadTransport(EEComplexUnit* inTransport, long inX, long inY, bool inArg) { return reinterpret_cast<EEUnitGoal*>(ee_units_goal_new_call(8, inArg, EE_UNITS_GOAL_NEW_UNLOAD, H(inTransport), 0, inX, inY, 0)); }
EEUnitGoal* EEUnitGoal::NewUnloadTransport(bool inArg) { return New(8, inArg, EE_UNITS_GOAL_UNLOAD_NEW_EMPTY); }
bool EEUnitGoal::CanUnloadAtDestination() { return this->Call(EE_UNITS_GOAL_UNLOAD_CAN_UNLOAD) != 0; }

EEUnitGoal* EEUnitGoal::NewAttackGround(const GE3DPoint& inTarget, bool inArg)
{
    return reinterpret_cast<EEUnitGoal*>(ee_units_goal_new_point(kGoalAttackGround, inArg, EE_COMBAT_GOAL_NEW_GROUND,
                                                                 inTarget.GetX(), inTarget.GetY(), inTarget.GetZ()));
}

GE3DPoint EEUnitGoal::GetGroundTarget() { return PointOf(ee_combat_ground_target_point(H(this))); }

EEUnitGoal* EEUnitGoal::NewAttackUnit(EEComplexUnit* inAttacker, EEUnit* inTarget, bool inArg3, bool inIsConvert)
{
    return reinterpret_cast<EEUnitGoal*>(ee_units_goal_new_call(2, inArg3, EE_COMBAT_GOAL_NEW_ATTACK, H(inAttacker), H(inTarget), inIsConvert ? 1 : 0, 0, 0));
}

void EEUnitGoal::SetAttackTarget(EEUnit* inTarget) { this->Call(EE_COMBAT_GOAL_SET_TARGET, H(inTarget)); }
EEUnitGoal* EEUnitGoal::NewHealUnit(EEComplexUnit* inTarget, bool inArg) { return New(15, inArg, EE_COMBAT_GOAL_NEW_HEAL, H(inTarget)); }
EEUnitGoal* EEUnitGoal::NewHealUnit(bool inArg) { return reinterpret_cast<EEUnitGoal*>(ee_units_goal_new_call(15, inArg, EE_COMBAT_GOAL_NEW_HEAL, 0, 0, 2, 0, 0)); }
EEComplexUnit* EEUnitGoal::GetHealTarget() const { return Of<EEComplexUnit>(ee_combat_heal_target(H(this))); }
EEUnitGoal* EEUnitGoal::NewLoad(unsigned char inKind, bool inArg) { return New(inKind, inArg, EE_UNITS_GOAL_LOAD_NEW_EMPTY); }
EEComplexUnit* EEUnitGoal::GetLoadContainer() { return Of<EEComplexUnit>(this->Call(EE_UNITS_GOAL_LOAD_FIELDS)); }
U2DPoint<long> EEUnitGoal::GetLoadContainerTile() { return U2DPoint<long>((long)this->Field(EE_UNITS_GOAL_LOAD_FIELDS, 0), (long)this->Field(EE_UNITS_GOAL_LOAD_FIELDS, 1)); }
U2DPoint<long> EEUnitGoal::GetLoadUnitTile() { return U2DPoint<long>((long)this->Field(EE_UNITS_GOAL_LOAD_FIELDS, 2), (long)this->Field(EE_UNITS_GOAL_LOAD_FIELDS, 3)); }
EEUnitGoal* EEUnitGoal::NewBuildRepair(EEPlayer* inPlayer, EEUnit* inTarget, bool inArg) { return New(4, inArg, EE_UNITS_GOAL_NEW_BUILD, H(inPlayer), H(inTarget)); }
EEUnitGoal* EEUnitGoal::NewBuildRepair(bool inArg) { return New(4, inArg, EE_UNITS_GOAL_BUILD_NEW_EMPTY); }
EEUnit* EEUnitGoal::GetBuildTarget() { return Of<EEUnit>(this->Call(EE_UNITS_GOAL_BUILD_FIELDS)); }
EEUnitGoal* EEUnitGoal::NewGather(EEUnit* inResource, EEUnit* inStorage, bool inArg) { return New(6, inArg, EE_UNITS_GOAL_NEW_GATHER, H(inResource), H(inStorage)); }
EEUnitGoal* EEUnitGoal::NewGather(bool inArg) { return New(6, inArg, EE_UNITS_GOAL_GATHER_NEW_EMPTY); }
EEUnit* EEUnitGoal::GetGatherResource() { return Of<EEUnit>(this->Call(EE_UNITS_GOAL_GATHER_FIELDS)); }


// out of line from ee/EEUnitGoal.h (its Rust function headers stay out of it)
bool EEUnitGoal::GetIsAutoWaypoint() const { return this->Location().auto_waypoint; }
EEUnit* EEUnitGoal::GetAttackTarget() const { return Of<EEUnit>(this->Attack().target); }

// ---- was EEGroup.cpp (deleted in units round 20; the groups and their bodies are Rust: ee_sim units group_obj.rs,
// ag.rs, host.rs, uh_body.rs). What is left is the C++ they call.

// Returns the unit's top speed: its active group's when the group moves together, else its stats'
float EEComplexUnit::GetMaxVelocity() { return this->mActiveGroup && this->mActiveGroup->mFields.mMovesTogether ? this->mActiveGroup->mFields.mSpeed : this->mStats->mMaxVelocity; }

static_assert(offsetof(U2DRectangle<long>, mBottom) == 0 && offsetof(U2DRectangle<long>, mTop) == 3 * sizeof(long), "AREA_OUTLINES reads rectangles as bottom, left, right, top");

// The groups' host (ee_units group_host.rs; EE_UNITS_GROUP_OP_*): the formations, the user interface, the players'
// units and upgrades and the map's outlines, each one C++ statement of the original bodies
extern "C" int64_t ee_units_group_host(int32_t inOp, uint64_t inA, uint64_t inB, int64_t inC, int64_t inD, EeUnitsGroupIo* io)
{
    EEFormation* theFormation = reinterpret_cast<EEFormation*>(static_cast<uintptr_t>(inA));
    EEPlayer* thePlayer = reinterpret_cast<EEPlayer*>(static_cast<uintptr_t>(inA));
    EEUnit* theTarget = reinterpret_cast<EEUnit*>(static_cast<uintptr_t>(inB));
    switch (inOp) {
    case EE_UNITS_GROUP_OP_FORMATION_NEW: return (int64_t)(uintptr_t)EEFormation::Create((long)inC);
    case EE_UNITS_GROUP_OP_FORMATION_REFERENCE: theFormation->Reference();
        return 0;
    case EE_UNITS_GROUP_OP_FORMATION_DEREFERENCE: theFormation->Dereference();
        return 0;
    case EE_UNITS_GROUP_OP_POST_SAVED_GROUP_DO: if (gUserInterface != NULL) gUserInterface->PostRefreshSavedGroup((long)inC);
        return 0;
    case EE_UNITS_GROUP_OP_POST_SELECTION: ee_screens_ui_post_icon_bar_once(gUserInterface);
        return 0;
    case EE_UNITS_GROUP_OP_PLAYER_UNIT: return (int64_t)(uintptr_t)thePlayer->GetUnit((long)inC);
    case EE_UNITS_GROUP_OP_PLAY_SOUND: ee_gamecpp_play_for_local(thePlayer, inC == 0 ? reinterpret_cast<EESoundObject*>(theTarget->mStats->Media(EE_UNITS_UPGRADE_MEDIA_SELECTION_SOUND, -1, NULL, NULL)) : reinterpret_cast<EESoundObject*>(theTarget->mStats->Media(EE_UNITS_UPGRADE_MEDIA_ACKNOWLEDGE_SOUND, -1, NULL, NULL)));
        return 0;
    case EE_UNITS_GROUP_OP_CIVILIZATION_UPGRADES: ee_gamecpp_civ_add_upgrades(&thePlayer->mCivilization, thePlayer->mCivilization.mPurchasedUpgrades.mItems, thePlayer->mCivilization.mPurchasedUpgrades.mCount, thePlayer->GetPlayerID(), false);
        return 0;
    case EE_UNITS_GROUP_OP_CLEAR_AREAS: gWorld.mMap->ClearU1955DC();
        return 0;
    case EE_UNITS_GROUP_OP_AREA_OUTLINES: {
        std::vector<U2DRectangle<long> > theRectangles(static_cast<const U2DRectangle<long>*>(io->list), static_cast<const U2DRectangle<long>*>(io->list) + io->len);
        std::vector<unsigned short> theContinents(static_cast<const unsigned short*>(io->list2), static_cast<const unsigned short*>(io->list2) + io->len);
        gWorld.mMap->BuildAreaOutlines(theRectangles, theContinents);
        return 0;
    }
    case EE_UNITS_GROUP_OP_AREA_EFFECT_RADIUS: io->f = gAEManager.mTemplates.mItems[inC]->mRadius;
        return 0;
    }
    return 0;
}

// ---- the unit bodies' statements (the units' lane, round 8: ee_units uh_body.rs; was EEUnitHost.cpp, then
// EEGroup.cpp): units by id (TEST ONLY: the dry host, ee_sim units/dry.rs, answers the same calls without acting); the
// shared locals below stand for the bodies' locals, each set or cleared where it was declared
static EEUnit* UnitOf(uint32_t inID) { return EEUnitHandleResolved<EEUnit>(inID); }
static EEComplexUnit* ComplexOf(uint32_t inID) { return EEUnitHandleResolved<EEComplexUnit>(inID); }
static GE3DPoint sUhPoint;
static GE3DPoint sUhGround;
static long sUhXY[2];
static std::vector<EEComplexUnit*> sUhUnits;
static std::vector<EEComplexUnit*> sUhRejected;
static EECivPower sUhPower;
static GETransformation sUhTransformation;

template <class T> static T* UhObject(uint64_t inHandle) { return reinterpret_cast<T*>(static_cast<uintptr_t>(inHandle)); }

static uint32_t UhID(uint64_t inUnit) { return (uint32_t)inUnit; }

static RTSTileUnitNode* UhNode(uint64_t inNode) { return UhObject<RTSTileUnitNode>(inNode); }

extern "C" int64_t ee_units_uh_host(int32_t inOp, uint64_t inA, uint64_t inB, int64_t inC, int64_t inD, float* f)
{
    switch (inOp) {
    case EE_UNITS_UH_MAP_HEIGHT: f[0] = gWorld.GetMap()->GetHeight(GE3DPoint(f[0], f[1], 0.0f)); return 0;
    case EE_UNITS_UH_TOWN_PATROL_GROUP: return EEObj(UhObject<EETown>(inB)->mPatrolGroup);
    case EE_UNITS_UH_ADD_PATROL_GROUP: ee_units_lists_add(UhObject<EEPlayer>(inA)->mLists, EE_UNITS_LISTS_PATROLS, (uint64_t)(uintptr_t)UhObject<EEPPatrolGroup>(inB)); return 0;
    case EE_UNITS_UH_CLOSEST_TILE: return EEObj(gWorld.GetMap()->GetClosestTile(&(sUhPoint = GE3DPoint(f[0], f[1], 0.0f)), &(sUhXY[0] = (long)inC), &(sUhXY[1] = (long)inD)));
    case EE_UNITS_UH_X: return sUhXY[0];
    case EE_UNITS_UH_Y: return sUhXY[1];
    case EE_UNITS_UH_NODE_BLOCKS: return UhNode(inB)->mUnit->mUnitClass->mTileSize > 1 && !ee_units_unit_call(EE_UNITS_VC_IS_PASSABLE_BY, UhNode(inB)->mUnit, (int64_t)(uintptr_t)ComplexOf(UhID(inA))->GetComplexUnit(), 0, 0, 0);
    case EE_UNITS_UH_NEAREST_FOOTPRINT: ee_units_eu_nearest_footprint_tile(static_cast<EEUnit*>(ComplexOf(UhID(inA))), UhNode(inB)->mUnit, &(sUhXY[0] = (long)inC), &(sUhXY[1] = (long)inD)); return 0;
    case EE_UNITS_UH_NEW_PIECES: return EEObj(new std::vector<EEUnit*>());
    case EE_UNITS_UH_PIECES_SIZE: return (int64_t)UhObject<std::vector<EEUnit*> >(inB)->size();
    case EE_UNITS_UH_PIECE_ID: return (uint32_t)(*UhObject<std::vector<EEUnit*> >(inB))[(size_t)inC]->mUnitID;
    case EE_UNITS_UH_DELETE_PIECES: delete UhObject<std::vector<EEUnit*> >(inB); return 0;
    case EE_UNITS_UH_UNITS_CLEAR: sUhUnits.clear(); return 0;
    case EE_UNITS_UH_UNITS_PUSH: sUhUnits.push_back(ComplexOf(UhID(inA))); return 0;
    case EE_UNITS_UH_UNITS_SIZE: return (int64_t)sUhUnits.size();
    case EE_UNITS_UH_UNITS_ID: return (uint32_t)sUhUnits[(size_t)inC]->mUnitID;
    case EE_UNITS_UH_SORT_FARMS: {
        // the farm sorts of EEMBuildUnit and EEMSmartFarmers (inB: the farther first) around the tile (inC, inD): the
        // order is gamecpp msg_objs.rs's, the sort the C++'s (was EEMessage.cpp's EESortFarms)
        long theX = (long)inC, theY = (long)inD;
        bool theGreater = inB != 0;
        std::sort(sUhUnits.begin(), sUhUnits.end(), [=](EEComplexUnit* inFirst, EEComplexUnit* inSecond) {
            return ee_gamecpp_farm_order(theX, theY, inFirst, inSecond, theGreater);
        });
        return 0;
    }
    case EE_UNITS_UH_NODE_CALAMITY_CLASS: return EEObj(EECalamityManager::GetInstance()->GetCalamityClass((EECalamityEnum)UhObject<EETechTreeNode>(inB)->mData->mCalamity));
    case EE_UNITS_UH_CAN_CAST_AT: return (int64_t)UhObject<EECalamityClass>(inB)->CanCastAt(ComplexOf(UhID(inA)), sUhPoint, (unsigned long)(int32_t)inC, (unsigned long)(int32_t)(inC >> 32), true, (uint32_t)inD != 0xffffffffu ? UnitOf((uint32_t)inD) : NULL);
    case EE_UNITS_UH_RESET_POINT: sUhPoint = GE3DPoint(); return 0;
    case EE_UNITS_UH_TILE_DOPPELGANGERS: return (int64_t)UhObject<EETile>(inB)->GetNumDoppelgangers();
    case EE_UNITS_UH_TILE_DOPPELGANGER_UNIT: return EEObj(UhObject<EETile>(inB)->mDoppelgangers[(size_t)inC]->mUnit);
    case EE_UNITS_UH_CLEAR_AIR_TRAFFIC: ee_units_atc_clear_airport_queue(ComplexOf(UhID(inA))->GetPlayer()->mAirTraffic[ComplexOf(UhID(inA))->GetUnitClass()->mAirTrafficType - 1], ComplexOf(UhID(inA)), 0); return 0;
    case EE_UNITS_UH_NEW_GARRISON_LOAD: return EEObj(static_cast<EEUnitGoal*>(EEUGRust::NewLoad(kGoalLoadGarrison, ComplexOf(UhID(inA)), sUhUnits, true)));
    case EE_UNITS_UH_ADD_LOAD_UNITS: ee_units_goal_add_load_units(UhObject<EEUnitGoal>(inB)->Base(), &sUhUnits); return 0;
    case EE_UNITS_UH_NEW_LOAD: return EEObj(static_cast<EEUnitGoal*>(EEUGRust::NewLoad((unsigned char)inC, ComplexOf(UhID(inA)), sUhUnits, inD != 0)));
    case EE_UNITS_UH_REJECTED_CLEAR: sUhRejected.clear(); return 0;
    case EE_UNITS_UH_FILTER: ee_units_ucn_filter_loadable(EEUnitClass::H((EEUnitClassOfKind<EE_CLASS_KIND_TRANSPORT>(ComplexOf(UhID(inA))->mUnitClass))), EEUnitClass::H((&sUhUnits)), EEUnitClass::H((ComplexOf(UhID(inA)))), EEUnitClass::H((&sUhRejected))); return 0;
    case EE_UNITS_UH_REJECTED_SIZE: return (int64_t)sUhRejected.size();
    case EE_UNITS_UH_REJECTED_ID: return (uint32_t)sUhRejected[(size_t)inC]->mUnitID;
    case EE_UNITS_UH_NODE_BUNDESWEHR: return gCivPowersManager.GetPower(kCivPowerBundeswehr, sUhPower = EECivPower()) && sUhPower.mTechnology == UhObject<EETechTreeNode>(inB)->mData->mPrerequisite1;
    case EE_UNITS_UH_GROUND_POINT: gWorld.GetMap()->GetGroundPoint(GE3DPoint(f[0], f[1], 0.0f), sUhGround = GE3DPoint()); return 0;
    case EE_UNITS_UH_RESET_TRANSFORMATION: sUhTransformation = GETransformation(); return 0;
    case EE_UNITS_UH_FACE_PI: sUhTransformation.SetOrientationYPR(3.1415927f, 0.0f, 0.0f); return 0;
    case EE_UNITS_UH_POSITION_AT_GROUND: sUhTransformation.SetPosition(sUhGround.GetX(), sUhGround.GetY(), sUhGround.GetZ()); return 0;
    case EE_UNITS_UH_CREATE_AT: return EEObj((EEUnit*)(uintptr_t)ee_units_uck_dispatch(EE_UNITS_BODY_CREATE_UNIT_AT, (gUnitClassTable[inC]), NULL, EEUnitClass::H(NULL), (int64_t)EEUnitClass::H(&sUhTransformation), (int64_t)((long)inD) * 2 + false, NULL));
    case EE_UNITS_UH_UPGRADE_CREATION_SOUND: return EEObj(gWorld.mPlayers[inD]->mUnitClassUpgrades[gUnitClassTable[inC]->mUnitType]->mCreationSound);
    case EE_UNITS_UH_PLAY_SOUND: gSoundManager->Play(UhObject<EESoundObject>(inB)->mSampleID, UhObject<EESoundObject>(inB)->mVolume, 0.0f, 1.0f, false, NULL); return 0;
    // EEGroup.cpp's former `ee_units_host_*` exports (units round 20)
    case EE_UNITS_UH_PLAYER_EVENT: UhObject<EEPlayer>(inB)->mEvents.AddEvent(U2DPoint<long>((long)inC, (long)inD), 2, UhObject<EEPlayer>(inB), (long)(int32_t)inA, false); return 0;
    default: return 0;
    }
}
