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

#include "ee/EECalamityClass.h"
#include "ee/EEAEManager.h"
#include "ee/EEAIContinentManager.h"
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
#define PT(i) (*(GE3DPoint*)a[i])
#define TR(i) (*(GETransformation*)a[i])
#define HANDLE(i) ((EEEffectHandle*)a[i])

extern "C" int64_t ee_gamecpp(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    // a unit vector the units lane's wall gate test fills (ai_host.rs)
    case O::VecUnitsNew: return P64(new std::vector<EEUnit*>);
    case O::VecUnitsDelete: delete (std::vector<EEUnit*>*)p;
        break;
    case O::PlSetClassMedia: PL->SetUnitClassMedia((long)a[0], (long)a[1]);
        break;
    case O::PickUnitAtMouse: return P64(gUnitPicker.PickUnit(gMouse->mPosition, 0));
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
