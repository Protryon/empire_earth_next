// New (port, game core lane round 7): the C++ calls and members of the game's bodies that moved to Rust (ee_game
// gamecpp: the calamity classes' world steps, ...), one case each (EeGameCpp). p is the object, a the integer and
// pointer arguments, f the float arguments; a pointer answers as an integer, a float through ee_gamecpp_f. The GE
// value types cross as their Rust mirrors' addresses (GE3DPoint, GETransformation, GERectangle, U2DPoint<float>).
#include <windows.h>
#include <vector>
#include <algorithm>
#include <math.h>

#include "lle/LowLevelEngine.h"
#include "lle/GETerrainMesh.h"
#include "lle/FSRestorable.h"
#include "lle/SESoundManager.h"
#include "lle/USingleton.h"
#include "lle/GEModel.h"
#include "lle/GEViewport.h"

#include "ee/EECalamity.h"
#include "ee/EECalamityClass.h"
#include "ee/EECalamityManager.h"
#include "ee/EECalamityUpdate.h"
#include "ee/EEAEManager.h"
#include "ee/EEAIContinentManager.h"
#include "ee/EEContagionManager.h"
#include "ee/EEGameSound.h"
#include "ee/EEMap.h"
#include "ee/EEGraphicObject.h"
#include "ee/EEGraphicEffect.h"
#include "ee/EEPlayer.h"
#include "ee/EEPhysics.h"
#include "ee/EESoundObject.h"
#include "ee/EEUnit.h"
#include "ee/EEUGRust.h"
#include "ee/EEUnitSetManager.h"
#include "ee/EEWorld.h"
#include "ee/EECombatGoals.h"
#include "ee/EEGraphics.h"
#include "ee/EEContagionFunctor.h"
#include "ee/EEGameVariant.h"
#include "ee/EEMouse.h"
#include "ee/EEUnitPicker.h"
#include "rust/game/screens.h"
#include "rust/sim/units.h"
#include "rust/game/gamecpp.h"
#include "rust/render/gfx.h"

// the constants the Rust passes (ee_game gamecpp calamity.rs `k`, `cap`)
static_assert(kActionAttackEnemyUnit == 2001 && kActionCalamityPreCast == 2030 && kActionSpecialLocation == 2032 && kActionIdle == 5000 && kActionOpen == 15000 && kMovementAir == 1 && kMovementSea == 4 && kUnitTypeCapitol == 0x29 && kUnitCategoryGate == 0x19 && kGoalCastCalamity == 11 && kTechConscriptionSpell == 1920 && kEffect2DLightning == 0x8 && kEffect3DDisease == 0x23 && kEffect3DTracerBeam == 0x40 && kCalamityStartSound == 2, "gamecpp calamity.rs");

// the world bodies' cases (EEWorld.cpp)
int64_t EEWorldOp(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);
double EEWorldOpF(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);

#define P64(x) ((int64_t)(intptr_t)(x))
#define UN ((EEUnit*)p)
#define CX ((EEComplexUnit*)p)
#define UC ((EEUnitClass*)p)
#define PL ((EEPlayer*)p)
#define CL ((EECalamity*)p)
#define KL ((EECalamityClass*)p)
#define HO ((EECalamityUpdateHost*)p)
#define MG ((EECalamityManager*)p)
#define PT(i) (*(GE3DPoint*)a[i])
#define TR(i) (*(GETransformation*)a[i])
#define HANDLE(i) ((EEEffectHandle*)a[i])

extern "C" int64_t ee_gamecpp(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    // the units
    case O::UnGetComplex: return P64(UN->GetComplexUnit());
    case O::UnPlayer: return P64(UN->mPlayer);
    case O::UnTileNode: return P64(UN->mTileNode);
    case O::UnPosition: UN->GetPosition(PT(0));
        break;
    case O::UnGetModel: return P64(UN->GetModel());
    case O::UnKill: ee_units_unit_call(EE_UNITS_VC_KILL, UN, (a[0] != 0) | (a[1] != 0) << 1 | (a[2] != 0) << 2, 0, 0, 0);
        break;
    case O::UnTakeHit: ee_units_eu_take_hit(UN, (EEUnit*)a[0], (long)a[1], (uint32_t)(unsigned long)a[2], (long)a[3]);
        break;
    case O::UnTechNode: return P64(UN->GetTechTreeNode());
    case O::UnCastComplex: return P64(EEUnitCast<EEComplexUnit>(UN));
    case O::CxLocation: TR(0) = CX->mPhysicalModel.GetLocation();
        break;
    case O::CxSetTransformation: ee_units_cu_set_transformation(CX, &TR(0), a[1] != 0);
        break;
    case O::CxClearBuildTargets: ee_units_cu_body(EE_UNITS_CU_DO_CLEAR_BUILD_TARGETS, CX, 0, 0, 0);
        break;
    case O::CxNumGoalQueues: return CX->GetNumGoalQueues();
    case O::CxClearGoalQueue: ee_units_cu_body(EE_UNITS_CU_DO_CLEAR_GOAL_QUEUE, CX, (unsigned long)a[0], 0, 0);
        break;
    case O::CxClearGoals: ee_units_cu_body(EE_UNITS_CU_DO_CLEAR_GOALS, CX, (long)a[0], 0, 0);
        break;
    case O::CxSetDisabled: ee_units_cu_body(EE_UNITS_CU_DO_SET_DISABLED, CX, a[0] != 0, (long)a[1], 0);
        break;
    case O::CxStartAction: ee_units_cu_body(EE_UNITS_CU_DO_START_ACTION, CX, (long)a[0], 0, 0);
        break;
    case O::CxHalt: ee_units_cu_body(EE_UNITS_CU_DO_HALT, CX, 0, 0, 0);
        break;
    case O::CxSetBuilt: ee_units_cu_body(EE_UNITS_CU_DO_SET_BUILT, CX, ((long)a[0]), ((long)a[1]), ((long)a[2]));
        break;
    case O::CxSetIsTinted: CX->SetIsTinted(a[0] != 0);
        break;
    case O::CxTakeOffMap: ee_units_cu_body(EE_UNITS_CU_DO_TAKE_OFF_MAP, CX, 0, 0, 0);
        break;
    case O::CxSetHitPoints: CX->SetHitPoints((long)a[0]);
        break;
    case O::CxSetOpenFraction: CX->mOpenFraction = f[0];
        break;
    case O::CxGetEffect: return ee_units_cu_body(EE_UNITS_CU_DO_GET_EFFECT, CX, (long)a[0], (int64_t)(uintptr_t)(EEGraphicEffect**)a[1], 0) != 0;
    case O::CxIsCarried: return CX->mPreviousPart != NULL || CX->mNextPart != NULL;
    case O::CxOutermostCarrier: return P64((EEComplexUnit*)ee_units_cu_outermost_carrier(CX));
    case O::CxWaypointCount: return (int64_t)CX->mWaypoints.size();
    case O::CxNextWaypoint: return ee_units_waypoints_next((uint64_t)(uintptr_t)CX);
    case O::CxGetPathStart: return (long)ee_units_waypoints_start(CX->mWaypoints.mList, &(PT(0)).mX, (float*)a[1]);
    case O::CxDropPath: ee_units_waypoints_drop((uint64_t)(uintptr_t)CX);
        break;
    case O::CxSet2DPosition: CX->Set2DPosition(*(const U2DPoint<float>*)a[0]);
        break;
    case O::CxU0DC: return P64(&CX->mU0DC);
    case O::GroupTell: ee_units_group_tell((EEActiveGroup*)p, (EEComplexUnit*)a[0], (const float(*)[3])&PT(1).mX);
        break;
    case O::CxSetLauncherClass: CX->SetLauncherClass((EEUnitClass*)a[0]);
        break;
    case O::CxSetOwner: ee_units_cu_tiny(EE_UNITS_CU_T_DO_SET_OWNER, CX, (EEComplexUnit*)a[0], 0, 0, 0.0f, 0.0f, 0.0f);
        break;
    case O::CxSetGoal: ee_units_unit_set_goal((uint64_t)(uintptr_t)CX, (uint64_t)(uintptr_t)((EEUnitGoal*)a[0]), a[1] != 0, (int32_t)((long)a[2]));
        break;
    case O::CxSetVelocity: ee_units_cu_set_velocity(CX, CX, f[0]);
        break;
    case O::CxSetProjectileStart: CX->SetProjectileStart(PT(0));
        break;
    case O::CxSetLocation: ee_units_cu_set_location(CX, PT(0).mX, PT(0).mY, PT(0).mZ, a[1] != 0);
        break;
    case O::CxSetHeight: CX->SetHeight(f[0]);
        break;
    case O::CxSetFlightTime: CX->SetFlightTime((long)a[0]);
        break;
    case O::CxSetOrientation: CX->mOrientation = GEOrientation(f[0], f[1], f[2]);
        break;
    case O::CxPlayEffect: ee_units_cu_body(EE_UNITS_CU_DO_PLAY_EFFECT, CX, (long)a[0], 0, 0);
        break;
    case O::PlayUnitEffect: ee_units_ucp_call(EE_UNITS_UCP_DO_PLAY_UNIT_EFFECT, NULL, CX, 0, (long)a[0]);
        break;
    case O::CxSightOffHere: ee_units_unit_call(EE_UNITS_VC_SIGHT_OFF_HERE, CX, 0, 0, 0, 0);
        break;
    case O::CxSightOnHere: ee_units_unit_call(EE_UNITS_VC_SIGHT_ON_HERE, CX, 0, 0, 0, 0);
        break;
    case O::CxSetSight: CX->SetSight(f[0]);
        break;
    case O::CxIsProtected: return CX->IsProtected();
    case O::CxSetIsDeletable: CX->SetIsDeletable(a[0] != 0);
        break;
    case O::CxAreaEffectsAdd: ee_screens_ael_add(&CX->mAreaEffects, (EEAreaEffect*)a[0]);
        break;
    case O::CxAreaEffectsRemove: ee_screens_ael_remove(&CX->mAreaEffects, (long)a[0]);
        break;
    case O::UpdateUnitTile: EEUpdateUnitTile(&TR(0), CX, (long*)a[1], (long*)a[2]);
        break;
    case O::CombatFindDrop: return P64(EECombatFindDropLocation(CX, (EEUnit*)a[0], PT(1)));
    case O::NewAttackGround: return P64(ee_units_goal_new_point(kGoalAttackGround, a[1] != 0, EE_COMBAT_GOAL_NEW_GROUND, PT(0).GetX(), PT(0).GetY(), PT(0).GetZ()));
    case O::NewAttackUnit: return P64(ee_units_goal_new_call(2, a[1] != 0, EE_COMBAT_GOAL_NEW_ATTACK, EEUnitGoal::H(CX), (uint64_t)a[0], a[2] != 0 ? 1 : 0, 0, 0));
    case O::NewCastCalamity: return P64(reinterpret_cast<EEUnitGoal*>(ee_units_goal_new_call(11, a[4] != 0, EE_UNITS_GOAL_NEW_CALAMITY, EEUnitGoal::H(CX), (uint64_t)a[0], (long)a[1], (long)a[2], (long)a[3])));
    case O::NewLocation: return P64(EEUGRust::NewLocation(&PT(0), a[1] != 0, a[2] != 0, a[3] != 0, f[0], a[4] != 0, (unsigned char)a[5]));
    // the unit classes
    case O::UcActionChanged: ee_units_uck_call(EE_UNITS_UCK_DO_ACTION_CHANGED, UC, (EEComplexUnit*)a[0], 0, 0, 0, 0.0f);
        break;
    case O::UcIsLandBuilding: return UC->IsLandBuilding();
    case O::UcGroundLocation: ee_units_uck_dispatch(EE_UNITS_BODY_GROUND_LOCATION, UC, NULL, 0, 0, 0, &(PT(0)).mX);
        break;
    case O::UcCreateUnit: return P64((EEUnit*)(uintptr_t)ee_units_uck_dispatch(EE_UNITS_BODY_CREATE_UNIT, UC, NULL, EEUnitClass::H(((EEUnit*)a[4])), (int64_t)(uint32_t)((long)a[0]) | (int64_t)((uint64_t)(uint32_t)((long)a[1]) << 32), (int64_t)((long)a[2]) * 2 + (a[3] != 0), NULL));
    case O::UcPlayCreationEffect: UC->PlayCreationEffect((EEComplexUnit*)a[0]);
        break;
    case O::UcLastLinkedCarrier: return P64(UC->GetLastLinkedCarrier((EEComplexUnit*)a[0]));
    case O::UcLastLinked: return P64(UC->GetLastLinked((EEComplexUnit*)a[0]));
    // the players
    case O::PlCanAfford: return PL->CanAfford((EETechnology*)a[0], (long)a[1], (long)a[2]);
    case O::PlPay: ee_units_player_pay(PL, (EETechnology*)a[0], (long)a[1], f[0]);
        break;
    case O::PlAddWonder: PL->AddWonder((EEComplexUnit*)a[0], a[1] != 0);
        break;
    case O::PlDeselect: ee_units_selection(PL, 7, static_cast<EEUnit*>((EEUnit*)a[0]), 0, NULL, 0, false, false);
        break;
    case O::PlOffMapInfo: return P64(ee_units_off_map_info(PL->mLists, (int64_t)(uintptr_t)(void*)static_cast<EEComplexUnit*>((EEComplexUnit*)a[0])));
    case O::OffMapSetReason: ((EEWUnitsOffMapInfo*)p)->mReason = (long)a[0];
        break;
    // the world, the map, the physics
    case O::WorldAddr: return P64(&::gWorld);
    case O::WorldCurrentPlayer: return P64(::gWorld.GetCurrentPlayer());
    case O::MapTile: return P64(::gWorld.mMap->GetTile((long)a[0], (long)a[1]));
    case O::TileUnits: return P64(((EEMapTile*)p)->mUnits);
    case O::MeshValidTile: return ::gWorld.mMap->mTerrainMesh.GetIsValidTile((long)a[0], (long)a[1]);
    case O::ContagionHelper: return P64(::gWorld.GetContagionManager()->GetContagionHelper((long)a[0]));
    case O::ContagionCreate: return ::gWorld.GetContagionManager()->CreateContagionHelper((EEContagionFunctor*)p, (EECalamity*)a[0], (EEUnit*)a[1]);
    case O::ContagionDestroyVerify: ESVERIFY_AT(::gWorld.GetContagionManager()->DestroyContagionHelper((long)a[0]), a[1]);
        break;
    case O::AeHas: return gAEManager.HasAreaEffect((long)a[0], (long)a[1], (long)a[2], (long)a[3]);
    case O::AeCreate: return P64((EEAreaEffect*)ee_screens_aem_create((uintptr_t)&gAEManager, (unsigned long)a[0], (uintptr_t)((EEComplexUnit*)a[1])));
    case O::RefDereference: ee_screens_ae_dereference((EEAreaEffect*)p);
        break;
    case O::UnitSetContains: return gUnitSetManager.Contains((long)a[0], (unsigned long)a[1]);
    case O::ContinentOfUnit: return gContinentManager.GetContinent(UN, kAIPathNonSpace);
    case O::ViewportInverseApply: gViewport.GetCameraInverse().Apply(PT(0), PT(1));
        break;
    case O::Verify: ESVERIFY_AT(a[0] != 0, a[1]);
        break;
    // the effects and the sounds
    case O::EffUnit: return gWorld.mEffectManager->CreateUnitEffect(UN, (EEGraphicEffect*)a[0], HANDLE(1), a[2] != 0, a[3], a[4]);
    case O::EffBetweenUnits: return gWorld.mEffectManager->CreateEffectBetweenUnits(UN, (EEUnit*)a[0], (EEGraphicEffect*)a[1], HANDLE(2));
    case O::EffAt: return gWorld.mEffectManager->CreateEffect(UN, PT(0), (EEGraphicEffect*)a[1], HANDLE(2), a[3]);
    case O::EffPlaced: return gWorld.mEffectManager->CreatePlacedEffect(PT(0), (EEGraphicEffect*)a[1], HANDLE(2));
    case O::EffBetween: return ee_gamecpp_fw_between(gWorld.mEffectManager->mRust, reinterpret_cast<const EeGe3DPoint*>(&(PT(0))), reinterpret_cast<const EeGe3DPoint*>(&(PT(1))), (EEGraphicEffect*)a[2], reinterpret_cast<uint32_t*>((HANDLE(3))));
    case O::EffDestroy: return gWorld.mEffectManager->DestroyEffect(EEEffectHandle{(uint32_t)a[0]});
    case O::SoPlayNode: return P64(gSoundManager->PlayAndReturnReferencedNode(((EESoundObject*)p)->GetSampleID(), f[0], f[1], f[2], ((EESoundObject*)p)->GetLooping(), NULL));
    case O::SoPlay: return gSoundManager->Play(((EESoundObject*)p)->GetSampleID(), f[0], f[1], f[2], ((EESoundObject*)p)->GetLooping(), NULL);
    case O::NodeDereference: ((SESMInstanceNode*)p)->Dereference();
        break;
    case O::SoCalamityParams: EEComputeSoundParameters(f[0], PT(0), *(float*)a[1], *(float*)a[2], *(float*)a[3], kCalamitySoundFalloff);
        break;
    case O::ModelPart0: return P64(((EEModel*)p)->mModels[0]);
    // the calamities
    case O::CalTile: return P64(&CL->mTilePlaceHolder1);
    case O::KlFields: return P64(static_cast<EeCalamityClassFields*>(KL));
    case O::KlUpdateSound: KL->UpdateSound((EECalamity*)a[0], (EESoundObject*)a[1], f[0], f[1], a[2] != 0);
        break;
    case O::KlPlaySound: KL->PlaySound((EECalamity*)a[0]);
        break;
    case O::HostClass: return P64(HO->mClass);
    case O::HostCalamity: return P64(HO->mCalamity);
    case O::HostSound: return P64(HO->mSounds[a[0]]);
    case O::HostUnits: return P64(&HO->mUnits);
    case O::HostUnitAt: return P64(HO->mUnits[a[0]]);
    case O::HostUnitCount: return (int64_t)HO->mUnits.size();
    case O::HostPending: return P64(HO->mPending);
    case O::HostSetPending: HO->mPending = (void*)a[0];
        break;
    case O::HostTiles: return P64(&HO->mTiles);
    case O::HostScratch: return P64(&HO->mScratch);
    case O::VecUnitsClear: ((std::vector<EEUnit*>*)p)->clear();
        break;
    case O::SortTilesNear: std::sort(((std::vector<EETileCoordinate>*)p)->begin(), ((std::vector<EETileCoordinate>*)p)->end(), EETileDistanceLess((long)a[0], (long)a[1]));
        break;
    case O::CxIsColor: return CX->mColor == GEColor(f[0], f[1], f[2]);
    case O::CxSetColor: CX->SetColor(GEColor(f[0], f[1], f[2]));
        break;
    // the calamity objects (calamity_objects.rs)
    case O::CalNew: return P64(new EECalamity(KL, (EEUnit*)a[0]));
    case O::CalDelete: delete CL;
        break;
    case O::CalEffectGenerationZero: *(CL->mEffectGeneration.begin() + a[0]) = 0;
        break;
    case O::KlNew: return P64(new EECalamityClass);
    case O::KlInitialize: KL->Initialize((EECalamityData*)a[0]);
        break;
    case O::KlLoadMedia: KL->LoadMedia((EEPlayer*)a[0], a[1] != 0);
        break;
    case O::KlUnloadMedia: KL->UnloadMedia((EEPlayer*)a[0]);
        break;
    case O::KlDeleteFunctor: delete KL->mFunctor;
        break;
    case O::MgrClassCount: return (int64_t)MG->mCalamityClasses.size();
    case O::MgrClassAt: return P64(MG->mCalamityClasses[a[0]]);
    case O::MgrClassSet: MG->mCalamityClasses[a[0]] = (EECalamityClass*)a[1];
        break;
    case O::MgrClassesResize: MG->mCalamityClasses.resize((size_t)a[0], 0);
        break;
    case O::MgrCalamityCount: return (int64_t)MG->mCalamities.size();
    case O::MgrCalamityAt: return P64(MG->mCalamities[a[0]]);
    case O::MgrCalamityPush: MG->mCalamities.push_back((EECalamity*)a[0]);
        break;
    case O::MgrCalamityErase: MG->mCalamities.erase(MG->mCalamities.begin() + a[0]);
        break;
    case O::MgrDeleteCalamities: return DeleteVectorContents(MG->mCalamities);
    case O::MgrDeleteClasses: return DeleteVectorContents(MG->mCalamityClasses);
    case O::VecCalamityCount: return (int64_t)((std::vector<EECalamity*>*)p)->size();
    case O::VecCalamityAt: return P64((*(std::vector<EECalamity*>*)p)[a[0]]);
    case O::VecUnitsNew: return P64(new std::vector<EEUnit*>);
    case O::VecUnitsDelete: delete (std::vector<EEUnit*>*)p;
        break;
    case O::VecUnitsCount: return (int64_t)((std::vector<EEUnit*>*)p)->size();
    case O::VecUnitsAt: return P64((*(std::vector<EEUnit*>*)p)[a[0]]);
    case O::FnNew: return P64(new EEContagionFunctor(KL, (uint32_t)a[0]));
    case O::FnFields: return P64(static_cast<EeContagionFunctorFields*>((EEContagionFunctor*)p));
    case O::FnEffect1: return P64(((EEContagionFunctor*)p)->mEffect);
    case O::FnEffect2: return P64(((EEContagionFunctor*)p)->mEffect2);
    case O::FnEffect3: return P64(((EEContagionFunctor*)p)->mEffect3);
    case O::FnSetEffect1: ((EEContagionFunctor*)p)->mEffect = (EEGraphicEffect*)a[0];
        break;
    case O::FnSetEffect2: ((EEContagionFunctor*)p)->mEffect2 = (EEGraphicEffect*)a[0];
        break;
    case O::FnSetEffect3: ((EEContagionFunctor*)p)->mEffect3 = (EEGraphicEffect*)a[0];
        break;
    case O::UcCreateUnitAt: return P64((EEUnit*)(uintptr_t)ee_units_uck_dispatch(EE_UNITS_BODY_CREATE_UNIT_AT, UC, NULL, EEUnitClass::H(NULL), (int64_t)EEUnitClass::H(&(TR(0))), (int64_t)((long)a[1]) * 2 + 0, NULL));
    case O::EffGet: return P64(gWorld.mEffectManager->GetEffect(EEEffectHandle{(uint32_t)a[0]}));
    case O::EffKindOf: return ((EEEffect*)p)->GetKind();
    case O::EffFinishDamaged: ((EEEffect*)p)->mRecord->damaged.finished = true;   // the damage controller (0x3e, on EEE2DRust)
        break;
    case O::GfxEffectGet: return P64(EEGraphicEffect::Get((long)a[0]));
    case O::SoundObjectGet: return P64(EESoundObject::Get((long)a[0]));
    case O::SoundUnloadSample: gSoundManager->Unload(((EESoundObject*)p)->GetSampleID());
        break;
    case O::SoundStop: gSoundManager->Stop((SESMInstanceNode*)p, a[0] != 0);
        break;
    case O::NodeReference: ((SESMInstanceNode*)p)->Reference();
        break;
    case O::SoSetParams: gSoundManager->SetSoundParameters((SESMInstanceNode*)p, f[0], f[1], f[2]);
        break;
    case O::SoPlayOnce: return gSoundManager->Play(((EESoundObject*)p)->GetSampleID(), f[0], f[1], f[2], false, NULL);
    case O::PlLoadClassMedia: ee_units_player_rest(PL, EE_UNITS_PLAYER_REST_MEDIA_CHECK, (uint64_t)((long)a[0]), 0, 0);
        break;
    case O::PlSetClassMedia: PL->SetUnitClassMedia((long)a[0], (long)a[1]);
        break;
    case O::PickUnitAtMouse: return P64(gUnitPicker.PickUnit(gMouse->mPosition, 0));
    case O::WorldUnit: return P64(::gWorld.GetUnit((unsigned long)a[0]));
    case O::WorldTileBlocked: return ::gWorld.IsTileBlocked((unsigned long)a[0], (unsigned long)a[1]);
    case O::TileFree: return EEIsTileFree(NULL, (unsigned long)a[0], (unsigned long)a[1]);
    case O::AeHas2: return gAEManager.HasAreaEffect2((long)a[0], (long)a[1], (long)a[2], (long)a[3]);
    case O::MapAreaOnMap: return ::gWorld.mMap->IsAreaOnMap((unsigned long)a[0], (unsigned long)a[1], (unsigned long)a[2]);
    case O::MapIsEdgeTile: return ::gWorld.GetMap()->IsEdgeTile((long)a[0], (long)a[1]);
    case O::MeshIsSpaceMap: return ::gWorld.mMap->mTerrainMesh.GetIsSpaceMap();
    case O::ContinentOfTile: return gContinentManager.GetContinent(EETileCoordinate((long)a[0], (long)a[1]), kAIPathNonSpace);
    case O::FileOpenRead: ((FSFileSpec*)p)->Open(kFileAccessRead);
        break;
    case O::FileClose: ((FSFileSpec*)p)->Close();
        break;
    case O::FileReadULong: return ((FSFileSpec*)p)->Read(*(unsigned long*)a[0]);
    // the calamity capture's (calamity_capture.rs, TEST ONLY)
    case O::SoundObjectIndex: return std::find(gSoundObjects.begin(), gSoundObjects.end(), (EESoundObject*)p) - gSoundObjects.begin();
    case O::CalamityManager: return P64(EECalamityManager::GetInstance());
    case O::MemFilePosition: return ((FSMemoryFile*)p)->GetPosition(*(long*)a[0]);
    case O::MemFileNewDefault: return P64(new FSMemoryFile);
    case O::CalSave: return CL->Save(0, (unsigned long)a[0], *(FSMemoryFile*)a[1]);
    case O::CalLoad: return CL->Load(0, (unsigned long)a[0], *(FSMemoryFile*)a[1]);
    case O::CalNewEmpty: return P64(new EECalamity);
    case O::CalEffectGenerationCount: return (int64_t)CL->mEffectGeneration.size();
    case O::CalEffectGenerationAt: return CL->mEffectGeneration[a[0]];
    case O::ContagionRust: return P64(::gWorld.GetContagionManager()->mRust);
    case O::KlUpdate: return KL->Update((EECalamity*)a[0], f[0]);
    case O::KlStart: return KL->Start((EECalamity*)a[0]);
    case O::KlStop: KL->Stop((EECalamity*)a[0]);
        break;
    case O::KlCanCastAt: return KL->CanCastAt((EEComplexUnit*)a[0], *(GE3DPoint*)a[1], (unsigned long)a[2], (unsigned long)a[3], a[4] != 0, (EEUnit*)a[5]);
    case O::EffCount: return (int64_t)gWorld.mEffectManager->Count();
    case O::EffDestroyedCount: return (int64_t)(unsigned long)ee_gfx_manager_count(static_cast<const EEEffectManager*>(gWorld.mEffectManager)->mRust, true);
    default: return EEWorldOp(inOp, p, a, f);   // the world bodies' (EEWorld.cpp)
    }
    return 0;
}

extern "C" double ee_gamecpp_f(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    case O::CxEffectHeight: return ee_units_cu_more(EE_UNITS_CUM_DO_EFFECT_HEIGHT, CX, a[0] != 0, 0, 0, 0.0f, 0.0f, 0.0f, NULL, NULL);
    case O::CxMaxVelocity: return ee_units_pm_unit_rate(CX, EE_UNITS_PM_RATE_MAX_VELOCITY);
    case O::UcHeightAt: return ee_units_ucn_height_at(EEUnitClass::H(UC), EEUnitClass::H(((EEComplexUnit*)a[0])), (PT(1)).mX, (PT(1)).mY, (PT(1)).mZ);
    case O::TileHeight: return ((EEMapTile*)p)->mHeight;
    case O::MeshZ: return ::gWorld.mMap->mTerrainMesh.GetMeshZ(f[0], f[1]);
    case O::MeshGetZ: return ::gWorld.mMap->mTerrainMesh.GetZ((long)a[0], (long)a[1]);
    case O::PhysGetRandom: return gPhysics->GetRandom();
    case O::PhysRandomRange: return gPhysics->GetRandom(f[0], f[1]);
    case O::AeRadius: return ee_screens_ae_radius((uintptr_t)((EEAreaEffect*)p));
    case O::SoVolume: return ((EESoundObject*)p)->GetVolume();
    case O::GeModelRadius: return ((GEModel*)p)->GetBoundingRadius((unsigned long)a[0]);
    case O::GfxEffectSize: return ((EEGraphicEffect*)p)->GetSize();
    case O::UcInnerSphere: return UC->mInnerCollisionSphere;
    case O::UnStatsAttack: return UN->mStats->GetAttack();
    case O::VariantQuakeFactor: return EEGameVariant::GetGameVariant((long)a[0])->GetEarthquakeDamageFactor();
    default: return EEWorldOpF(inOp, p, a, f);
    }
    return 0.0;
}
