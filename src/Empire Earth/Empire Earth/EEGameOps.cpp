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
    case O::PlSetClassMedia: PL->SetUnitClassMedia((long)a[0], (long)a[1]);
        break;
    case O::PickUnitAtMouse: return P64(gUnitPicker.PickUnit(gMouse->mPosition, 0));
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
    default: return EEWorldOpF(inOp, p, a, f);
    }
    return 0.0;
}
