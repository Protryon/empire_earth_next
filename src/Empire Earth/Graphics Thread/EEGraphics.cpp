// Graphics Thread & User Interface Thread remaining C++ entry points, globals, layout registration, and shims.
#include <windows.h>
#include <vector>
#include "rust/game/gamecpp.h"
#include "rust/game/screens.h"
#include "rust/render/dx7.h"
#include "rust/won_lobby/wonfront.h"

#include "lle/LowLevelEngine.h"
#include "lle/GEScreen.h"
#include "lle/GERasterizer.h"
#include "lle/GEViewport.h"
#include "lle/NESynchronousServer.h"

#include "ee/EmpireEarth.h"
#include "ee/EECampaignFormManager.h"
#include "ee/EECommunications.h"
#include "ee/EEGamePreferences.h"
#include "ee/EEGraphicEffect.h"
#include "ee/EEGraphicObject.h"
#include "ee/EEMap.h"
#include "ee/EEMouse.h"
#include "ee/EEPlayer.h"
#include "ee/EEServer.h"
#include "ee/EEUserInterface.h"
#include "ee/EEARust.h"

#if defined(__clang__)
#pragma clang diagnostic ignored "-Winvalid-offsetof"
#endif

// ==== EEGraphics / EEUnitPicker / EEOrbital =========================================================================
EEGraphics::EEGraphics(GERasterizer* inRasterizer, unsigned long inScreen, EEMouse* inMouse, UIManager* inUIManager,
                       long inThreadPriority)
{
    ee_rts_graphics_construct(this, inRasterizer, inScreen, inMouse, inUIManager,
                              ee_dx7sc_flag(static_cast<const GEScreen*>(inRasterizer->GetScreen(inScreen))->mDX7, 1), inThreadPriority);
}

EEGraphics::~EEGraphics() { ee_rts_graphics_destruct(this); }

// Win32 Sleep (not PlatSleep): tools/harness/timeshim.c caps frame rate by Sleep's caller return address inside EEGraphics::Main.
unsigned long EEGraphics::Main(void* inGraphics)
{
    ee_rts_graphics_start(inGraphics);
    while (ee_rts_graphics_pass(inGraphics))
#ifdef _WIN32
        Sleep(1);
#else
        PlatSleep(1);
#endif
    return 0;
}

extern "C" unsigned long ee_rtsgcpp_main(void* inGraphics) { return EEGraphics::Main(inGraphics); }

int64_t EECore9OpB2(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);
int64_t EECore10OpD(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);
int64_t EERoUnitsOp(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f) { return EECore10OpD(inOp, p, a, f); }
int64_t EECore9OpA(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f) { return EECore9OpB2(inOp, p, a, f); }

// ==== WON Front Host (EEWonFrontHost.inl kept intact) ===============================================================
#include "ee/EEWonFrontHost.inl"
static const bool sWonFrontHostSet = (ee_won_front_set_host(WonFrontHost), true);

// ==== Layout checks =================================================================================================
static_assert(sizeof(EEMouse) == sizeof(EeRtsMouseFields) && sizeof(EEGroup) == sizeof(EeUnitsGroup), "mouse & group");
static_assert(sizeof(GE2DPoint) == sizeof(EeGe2DPoint) && sizeof(GE3DPoint) == sizeof(EeGe3DPoint) &&
              sizeof(GERectangle) == sizeof(EeGeRectangle) && sizeof(GETransformation) == sizeof(EeGeTransformation) &&
              sizeof(GEViewport) == sizeof(EeGeViewport) && sizeof(GEColor) == sizeof(EeGfxColor) &&
              sizeof(GEVector) == sizeof(EeGeVector) && sizeof(GEVideoMode) == sizeof(EeRtsVideoMode) &&
              sizeof(EETileCoordinate) == 2 * sizeof(long), "GE mirrors");
static_assert(sizeof(std::vector<EETurretPart*>) == 3 * sizeof(void*) && sizeof(EEEffectHandle) == sizeof(uint32_t) && sizeof(U2DPoint<long>) == 2 * sizeof(long), "fx_world.rs");
static_assert(offsetof(EEGraphicEffect, mLinkedEffect3) == offsetof(EEGraphicEffect, mLinkedEffect1) + 2 * sizeof(void*) &&
              offsetof(EETile, mDoppelgangers) + sizeof(std::vector<EEDoppelganger*>) == sizeof(EETile), "fx & tile");
static_assert(offsetof(EEAction, mClass) == offsetof(EEAction, mIsUndoable) + 1 && offsetof(EEAction, mIsUndoable) == sizeof(UReferenceCounter) &&
              sizeof(EEAction) == sizeof(UReferenceCounter) + sizeof(void*) && offsetof(EEARust, mKind) == sizeof(EEAction) &&
              offsetof(EEARust, mPoint) == sizeof(EEAction) + sizeof(EeScreensGaFields) &&
              offsetof(EEARust, mEdges) == offsetof(EEARust, mPoint) + sizeof(GE2DPoint) &&
              offsetof(EEARust, mText) == offsetof(EEARust, mPoll) + sizeof(TMPoll), "EEARust");
static_assert(sizeof(EECampaign) == 88 && offsetof(EECampaign, mAuthorEmail) == 24 && offsetof(EECampaign, mRequiredCiv) == 80, "campaign");
