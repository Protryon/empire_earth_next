// C:\EEX\Low-Level Engine\User Interface\User Interface.cpp (file name inferred, by analogy with
// Thread System\Thread System.cpp: the subsystem's initialize/shutdown entry points)
// Unit flags (calibrated, docs/CALIBRATION.md "lle"): -O1 -G6 -MD -GR -DLOWLEVELENGINE_EXPORTS
//
// 0x10082871..0x10082c43: the init chain of an unused file-static UIBackgroundTable, the gDbUI* file name chains, then
// UICreateMultilineTextFromString, UIGetStringCutOffIndex (now ee_ui cutoff.rs, its one caller the chat line's
// Rust), UIInitialize and its shutdown hook. UString.cpp starts at 0x10082c43.
//
// port: the toolkit's one unit (LLE/UI round 2). The original's other User Interface units were one compiled file
// each; each is a section here, headed by its path and keeping its comment (its address range, what is whole in
// Rust). A reference elsewhere to one of them (UIForm.cpp's host, UIButton.cpp's shims, ...) names its section.
// Since LLE/UI round 10 it is also the engine's other unit, Graphics Engine.cpp: its section is the last.
#include <windows.h>
#include <algorithm>
#include <mbstring.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <utility>
#include "lle/LowLevelEngine.h"
#include "lle/GESurface.h"
#include "lle/GETextureManager.h"
#include "lle/GETexture.h"
#include "lle/GEScreen.h"
#include "lle/GERasterizer.h"
#include "lle/GERhombus.h"
#include "lle/GETextureSet.h"
#include "lle/GEModel.h"
#include "lle/GEModelManager.h"
#include "lle/GEPhysicalModel.h"
#include "lle/U2DPoint.h"
#include "platform/PlatSim.h"
#include "lle/UIBackgroundTable.h"
#include "lle/UIControlsTable.h"
#include "lle/UResourceFile.h"
#include "lle/FSArchive.h"
#include "lle/FSPath.h"
#include "lle/UIFontTable.h"
#include "lle/UIComboBox.h"
#include "lle/GEViewport.h"      // (unused here: the harness's layout dump, tools/harness/layout_gen.py, reads them)
#include "rust/ui/form_state.h"

// C:\EEX\Low-Level Engine\User Interface\UIBackground.cpp (bgobj.rs) & UIBackgroundTable.cpp (bgtableobj.rs)
static_assert(sizeof(GETextureDescription) == sizeof(EeUiTextureDescription), "ee_ui bgobj.rs");
static_assert(sizeof(GERectangle) == sizeof(EeUiRect), "ee_ui bgobj.rs");
static_assert(sizeof(EeUiLayout) == sizeof(UILayoutUtility) && sizeof(EeUiColor) == sizeof(GEColor), "bgtableobj.rs");
static_assert(sizeof(UIBackgroundTable) ==
                      ((sizeof(EeUiBgTableFields) + alignof(UString) - 1) & ~(alignof(UString) - 1)) + sizeof(UString) &&
                  offsetof(UIBackgroundTable, mTextureFile) ==
                      ((sizeof(EeUiBgTableFields) + alignof(UString) - 1) & ~(alignof(UString) - 1)),
              "lle_ge.rs RustBgTable");

// C:\EEX\Low-Level Engine\User Interface\UIComboBox.cpp & UIControl.cpp
static_assert(offsetof(UIComboBox, mRust) == sizeof(UIControl) && sizeof(UIControl) == sizeof(void*) + sizeof(EeUiControlFields), "lle_chains.rs combo_set_rust");
static_assert(sizeof(EeUiRect) == sizeof(GERectangle), "EeUiRect is GERectangle's layout");
static_assert(sizeof(std::vector<UWideString>) == 3 * sizeof(void*), "lle_make.rs CppWideVec");

// C:\EEX\Low-Level Engine\User Interface\UIForm.cpp, UIManager.cpp
EE_UI_VOID(form_delete_part) { delete reinterpret_cast<UIControl*>(a); }
EE_UI_VOID(mgr_form_delete) { delete reinterpret_cast<UIForm*>(a); }

// TEST ONLY: the harness's presentation bridge's EETestUI* (ee_ui direct.rs), kept by the linker for it
#if defined(_MSC_VER)
#pragma comment(linker, "/include:EETestUILock")
#pragma comment(linker, "/include:EETestUIFormCount")
#pragma comment(linker, "/include:EETestUIForm")
#pragma comment(linker, "/include:EETestUIFormID")
#pragma comment(linker, "/include:EETestUIFormControlCount")
#pragma comment(linker, "/include:EETestUIFormControl")
#pragma comment(linker, "/include:EETestUIControlIs")
#endif

// ---- the unit's own code: UIInitialize is inline in lle/User Interface.h (the original's unreferenced file-static
// UIBackgroundTable and its gUIInitialized flag, set here and read by nothing, are gone)

// ======== Graphics Engine (Graphics Engine.cpp, folded here in LLE/UI round 10) ========
// C:\EEX\Low-Level Engine\Graphics Engine: GEBitmap.cpp, GEModel.cpp, GERasterizer.cpp, GETexture.cpp and the DX7
// plug-in's Common\DX7Rasterizer.cpp. Every GE object is whole in Rust (rust/crates/ee_render/src/ge, dx7); what is
// left are the calls they make on C++ objects (the hosts: the reference-counted objects' constructors and
// Dereference, the files), the constructors that name a host, and the layouts Rust reads in place.

// the layouts Rust reads (ee_ge cppobj.rs): a reference-counted object is its kind word, its count and its Rust
// object; a text, a window, a texture set and a primitive their Rust object alone; a string its record's pointer
static_assert(sizeof(GEFont) == 3 * sizeof(void*) && sizeof(GEModel) == 3 * sizeof(void*) &&
              sizeof(GETexture) == 3 * sizeof(void*) && sizeof(GEBitmap) == 3 * sizeof(void*) &&
              sizeof(GEFontBitmap) == 3 * sizeof(void*), "cppobj.rs CppCounted");
static_assert(sizeof(GEText) == sizeof(void*) && sizeof(GEWindow) == sizeof(void*) && sizeof(GETextureSet) == sizeof(void*) &&
              sizeof(GERhombus) == sizeof(void*) &&
              offsetof(GERasterizer, mRust) == 0 && offsetof(GERasterizer, mDX7) == sizeof(void*), "cppobj.rs plain");
static_assert(sizeof(UString) == sizeof(void*) && sizeof(UWideString) == sizeof(void*), "cppobj.rs CppUString");
static_assert(offsetof(GEScreen, mTextureManager) == 0 && offsetof(GEScreen, mDX7) == 2 * sizeof(void*) &&
              offsetof(GESurface, mDX7) == 2 * sizeof(void*) && sizeof(GETextureManager) == sizeof(void*) &&
              offsetof(GESurface, mLogicalShift) == 3 * sizeof(void*) && offsetof(GESurface, mLogicalHeight) == 3 * sizeof(void*) + 2 * sizeof(long),
              "cppobj.rs CppScreen, CppSurface");
// the value types (vertarr.rs, texobj_tex.rs, texobj.rs, rastobj.rs, dx7 surfobj.rs, draw_model.rs, draw_terrain)
static_assert(sizeof(GEColor) == 3 * sizeof(float) && sizeof(GE3DPoint) == 3 * sizeof(float) &&
              sizeof(GEVector) == 3 * sizeof(float) &&
              sizeof(EeGeTextureDescription) == sizeof(GETextureDescription) && sizeof(GEColor) == sizeof(EeGeRastColor), "GE values");
#if defined(_WIN32)
static_assert(sizeof(EeGeRastFog) == 0x20, "fog");
#endif
static_assert(offsetof(GEPhysicalModel, mModel) == sizeof(GETransformation) &&
              offsetof(GEPhysicalModel, mScale) == sizeof(GETransformation) + sizeof(void*), "modobj.rs PlacedModel");
static_assert(offsetof(GERectangle, mBottom) == 0 && offsetof(GERectangle, mLeft) == 4 && offsetof(GERectangle, mRight) == 8 &&
              offsetof(GERectangle, mTop) == 12, "dx7 surfobj.rs ge_rect");
static_assert(sizeof(std::pair<GE3DPoint, float>) == 16 && sizeof(std::pair<U2DPoint<long>, U2DPoint<long> >) == 4 * sizeof(long),
              "dx7 draw_model.rs draw_3d_line, draw_terrain grid lines");

// The GE hosts' ops are answered in Rust (ee_render direct_op, game_hosts.rs, openformats find.rs); these keep the
// two C++-allocated types (GETextureSet, GEWindow) and the DX7 rasterizer static.
GEWindow::GEWindow(PlatWindow* inWindow, unsigned long inWidth, unsigned long inHeight, unsigned long inDepth,
                   bool inIsFullScreen)
    : mRust(ee_ge_game_win_new(this, inWindow, inWidth, inHeight, inDepth, inIsFullScreen)) {}

static intptr_t TerrainMeshHost(void*, EeGeTmOp inOp, void* inObj, intptr_t, intptr_t)
{
    if (inOp == EeGeTmOp::SetDelete) delete static_cast<GETextureSet*>(inObj);
    return 0;
}
GETerrainMesh::GETerrainMesh() { this->mRust = ee_ge_tm_new(TerrainMeshHost, this); }

static intptr_t DX7ObjectHost(EeDx7ObjOp inOp, void* inObj, intptr_t a, intptr_t)
{
    if (inOp == EeDx7ObjOp::ProbeWindow) {
        UString theClassName("TestWindowClass"), theTitle("");
        return static_cast<GEScreen*>(inObj)->CreateAWindow(GE2DPoint(0.0f, 0.0f), 16, 16, theClassName, theTitle,
                                                             *reinterpret_cast<GEWindow**>(a), 2, NULL);
    }
    if (inOp == EeDx7ObjOp::WindowDelete) delete static_cast<GEWindow*>(inObj);
    return 0;
}

GERasterizer::GERasterizer(const UString& inName) : mRust(ee_ge_game_rast_new(this, &inName)) {}
GERasterizer::GERasterizer(const UString& inName, bool inTnL) : GERasterizer(inName)
{
    this->mDX7 = ee_ge_game_dx7r_new(this, this->mRust, inTnL, DX7ObjectHost);
}
static GERasterizer gTnLRasterizer(UString("Direct3D Hardware TnL"), true);
extern "C" void* ee_gecpp_tnl_rasterizer() { return &gTnLRasterizer; }

static void* DX7NewWindow(void* inWindow, unsigned long inWidth, unsigned long inHeight, unsigned long inStyle)
{ return new GEWindow(static_cast<PlatWindow*>(inWindow), inWidth, inHeight, inStyle, true); }
static void DX7WindowError(const char* inError) { ESDebugOut("CreateAWindow: %s\n", inError); }
long GEScreen::CreateAWindow(const GE2DPoint& inOrigin, unsigned long inWidth, unsigned long inHeight,
                             const UString&, const UString& inTitle, GEWindow*& outWindow, unsigned long inStyle,
                             GEWindow*)
{
    return ee_dx7sc_create_window(gPlatSimMode != 0, inOrigin.GetX(), inOrigin.GetY(), inWidth, inHeight, inTitle, inStyle,
                                  reinterpret_cast<void**>(&outWindow), DX7NewWindow, DX7WindowError);
}
