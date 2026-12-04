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
#include "lle/User Interface.h"
#include "lle/GESurface.h"
#include "lle/GETextureManager.h"
#include "lle/GETexture.h"
#include "lle/GEScreen.h"
#include "lle/GERasterizer.h"
#include "lle/GERhombus.h"
#include "lle/GEMaterial.h"
#include "lle/GETextureSet.h"
#include "lle/GEModel.h"
#include "lle/GEModelManager.h"
#include "lle/GEPhysicalModel.h"
#include "lle/GETextureCoordinate.h"
#include "lle/U2DPoint.h"
#include "rust/render/openformats.h"
#include "platform/PlatSim.h"
#include "lle/UIBackgroundTable.h"
#include "lle/UIControlsTable.h"
#include "lle/UIBitmap.h"
#include "lle/UResourceFile.h"
#include "lle/FSArchive.h"
#include "lle/FSPath.h"
#include "lle/UIBlinkingButton.h"
#include "lle/UICheckBox.h"
#include "lle/UIRadioButton.h"
#include "lle/UITLScrolling.h"
#include "lle/UIStatusBar.h"
#include "lle/UIFontTable.h"
#include "lle/UIHotKey.h"
#include "lle/UIListBox.h"
#include "lle/UIEditBox.h"
#include "lle/UILBString.h"
#include "lle/UIFileComboBox.h"
#include "lle/UIFileListBox.h"
#include "lle/UIGraph.h"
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
static_assert(sizeof(UIHotKey) == sizeof(EeUiHotKeyFields) + 8, "lle_ge.rs RustHotKey");

EE_UI_CASE(bgt_make_user) { return (intptr_t)static_cast<UIManager*>(inObj)->CreateUserDefinedBackground(*static_cast<UIBackgroundTable*>(reinterpret_cast<EeUiBgTableFields*>(a))); }

// C:\EEX\Low-Level Engine\User Interface\UIComboBox.cpp & UIControl.cpp
static_assert(offsetof(UIComboBox, mRust) == sizeof(UIControl) && sizeof(UIControl) == sizeof(void*) + sizeof(EeUiControlFields), "lle_chains.rs combo_set_rust");
static_assert(sizeof(EeUiRect) == sizeof(GERectangle), "EeUiRect is GERectangle's layout");

EE_UI_VOID(obj_delete_part) { delete reinterpret_cast<UIControl*>(a); }

// C:\EEX\Low-Level Engine\User Interface\UIControlsTable.cpp (tableobj.rs, lle_table.rs)
#define MGR(x) reinterpret_cast<UIManager*>(x)
#define CTL(x) reinterpret_cast<UIControl*>(x)
#define STRINGS(x) reinterpret_cast<std::vector<UWideString>*>(x)
extern "C" uintptr_t ee_uicpp_strings_new() { return (uintptr_t) new std::vector<UWideString>; }
extern "C" void ee_uicpp_strings_clear(uintptr_t inStrings) { STRINGS(inStrings)->clear(); }
extern "C" void ee_uicpp_strings_resize(uintptr_t inStrings, uint32_t inCount) { STRINGS(inStrings)->resize(inCount); }
extern "C" uint32_t ee_uicpp_strings_count(uintptr_t inStrings) { return (uint32_t)STRINGS(inStrings)->size(); }
extern "C" void ee_uicpp_mgr_string_at(uintptr_t inM, int32_t inId, uintptr_t inStrings, uint32_t inIndex)
{ MGR(inM)->GetStringTable()->GetString((long)inId, (*STRINGS(inStrings))[inIndex]); }
extern "C" void ee_uicpp_file_list_add_extension(uintptr_t inControl, uintptr_t inStrings, uint32_t inIndex)
{ static_cast<UIFileListBox*>(CTL(inControl))->AddValidExtension(UString((const char*)(*STRINGS(inStrings))[inIndex])); }

#define TM reinterpret_cast<UIManager*>(d)
EE_UI_VOID(tbl_strings_delete) { delete reinterpret_cast<std::vector<UWideString>*>(a); }
EE_UI_CASE(tbl_user_defined) { return (intptr_t)TM->CreateUserDefinedControl(*static_cast<UIControlsTable*>(inObj)); }
#undef TM
// A control's constructor (the factories' new: CreateBitmap .. CreateTextLabel), its arguments at a
#define MK (*reinterpret_cast<const EeUiTableMake*>(a))
#define MK_R GERectangle(MK.rect.left, MK.rect.top, MK.rect.right, MK.rect.bottom)
#define MK_FORM reinterpret_cast<UIForm*>(MK.form)
#define MK_FONT reinterpret_cast<GEFont*>(MK.font)
#define MK_TEXT reinterpret_cast<const UWideString*>(MK.text)
#define MK_STRINGS reinterpret_cast<std::vector<UWideString>*>(MK.strings)
#define MK_N reinterpret_cast<GEBitmap*>(MK.normal)
#define MK_FO reinterpret_cast<GEBitmap*>(MK.focused)
#define MK_P reinterpret_cast<GEBitmap*>(MK.pressed)
EE_UI_CASE(tbl_make_bitmap) { return (intptr_t)static_cast<UIControl*>(new UIBitmap(MK.id, MK_N, MK_R, MK_FORM, MK.index)); }
EE_UI_CASE(tbl_make_button) { return (intptr_t)static_cast<UIControl*>(new UIButton(MK.id, MK_N, MK_FO, MK_P, MK_R, MK_FORM, MK.index, MK.border)); }
EE_UI_CASE(tbl_make_blinking_button) { return (intptr_t)static_cast<UIControl*>(new UIBlinkingButton(MK.id, MK_N, MK_FO, MK_P, MK_R, MK_FORM, MK.index, MK.border, MK.blink_rate)); }
// (the scalable and dual buttons are buttons whose Rust record the factory then sets: lle_hosts.rs table_make)
EE_UI_CASE(tbl_make_scalable_button) { return (intptr_t)static_cast<UIControl*>(new UIButton(MK.id, MK_N, MK_FO, MK_P, MK_R, MK_FORM, MK.index, 0)); }
EE_UI_CASE(tbl_make_check_box) { return (intptr_t)static_cast<UIControl*>(new UICheckBox(MK.id, *MK_TEXT, MK_FONT, MK_R, MK_FORM, MK.index, MK.border, MK.flag_a)); }
EE_UI_CASE(tbl_make_combo_box) { return (intptr_t)static_cast<UIControl*>(new UIComboBox(MK.id, MK.style, *MK_STRINGS, MK_FONT, MK_R, MK.list_height, MK_FORM, MK.index, MK.max_chars, MK.border)); }
EE_UI_CASE(tbl_make_file_combo_box) { return (intptr_t)static_cast<UIControl*>(new UIFileComboBox(MK.id, 1, *MK_STRINGS, MK_FONT, MK_R.GetTopLeft(), MK.length, MK.list_height, MK_FORM, MK.index, MK.max_chars, MK.border)); }
EE_UI_CASE(tbl_make_edit_box) { return (intptr_t)static_cast<UIControl*>(new UIEditBox(MK.id, MK_FONT, MK.max_chars, MK.flag_a, MK_R, MK_FORM, MK.index, MK.border, MK.flag_b, MK.flag_c)); }
EE_UI_CASE(tbl_make_file_list_box) { return (intptr_t)static_cast<UIControl*>(new UIFileListBox(MK.id, MK_FONT, false, MK_R, MK_FORM, MK.index, MK.border)); }
EE_UI_CASE(tbl_make_line_graph) { return (intptr_t)static_cast<UIControl*>(new UIGraph(MK.id, MK_R, MK_FORM, MK.index, MK.border)); }
EE_UI_CASE(tbl_make_list_box) { return (intptr_t)static_cast<UIControl*>(new UILBString(MK.id, *MK_STRINGS, MK_FONT, MK.flag_a, MK_R, MK_FORM, MK.index, MK.border)); }
EE_UI_CASE(tbl_make_radio_button) { return (intptr_t)static_cast<UIControl*>(new UIRadioButton(MK.id, *MK_TEXT, MK_FONT, MK_R, MK_FORM, MK.index, MK.border, MK.flag_a, MK.flag_b, MK.flag_c)); }
EE_UI_CASE(tbl_make_scroll_bar) { return (intptr_t)static_cast<UIControl*>(new UIScrollBar(MK.id, MK_R.GetTopLeft(), MK.length, MK.style, MK_FORM, MK.index, MK.border)); }
EE_UI_CASE(tbl_make_scrolling_label) { return (intptr_t)static_cast<UIControl*>(new UITLScrolling(*MK_TEXT, MK_FONT, MK.id, MK_R, MK_FORM, MK.index, MK.border)); }
EE_UI_CASE(tbl_make_slider) { return (intptr_t)static_cast<UIControl*>(new UISlider(MK.id, MK_R, MK.style, MK_FORM, MK.index, MK.border)); }
EE_UI_CASE(tbl_make_status_bar) { return (intptr_t)static_cast<UIControl*>(new UIStatusBar(MK.id, MK_R, MK_FORM, MK.index, MK.border)); }
EE_UI_CASE(tbl_make_text_label) { return (intptr_t)static_cast<UIControl*>(new UITextLabel(MK.text ? *MK_TEXT : UWideString(MK.chars), MK_FONT, MK.id, MK_R, MK_FORM, MK.style, MK.index, MK.border)); }
#undef MK_P
#undef MK_FO
#undef MK_N
#undef MK_STRINGS
#undef MK_TEXT
#undef MK_FONT
#undef MK_FORM
#undef MK_R
#undef MK

// C:\EEX\Low-Level Engine\User Interface\UIForm.cpp, UIManager.cpp
extern "C" uintptr_t ee_uicpp_mgr_create_form(uintptr_t inM, EeUiShimText inData)
{ return (uintptr_t)MGR(inM)->CreateForm(*reinterpret_cast<const UIDbDataForms*>(inData.ptr)); }

EE_UI_VOID(form_delete_part) { delete reinterpret_cast<UIControl*>(a); }
EE_UI_VOID(form_bg_delete) { delete reinterpret_cast<UIBackground*>(a); }
EE_UI_CASE(form_hot_key_copy) { return (intptr_t) new UIHotKey(static_cast<UIForm*>(inObj), *reinterpret_cast<UIHotKey*>(a)); }
EE_UI_VOID(form_hot_key_delete) { delete reinterpret_cast<UIHotKey*>(a); }
EE_UI_CASE(form_hot_key_new) { return (intptr_t) new UIHotKey; }

EE_UI_VOID(mgr_form_delete) { delete reinterpret_cast<UIForm*>(a); }
EE_UI_CASE(mgr_virt_update_keyboard) { return static_cast<UIManager*>(inObj)->UpdateKeyboard(); }
EE_UI_CASE(mgr_virt_update_mouse) { return static_cast<UIManager*>(inObj)->UpdateMouse(GE2DPoint(f[0], f[1])); }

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
static_assert(sizeof(GEMaterial) == 3 * sizeof(void*) && sizeof(GEFont) == 3 * sizeof(void*) && sizeof(GEModel) == 3 * sizeof(void*) &&
              sizeof(GETexture) == 3 * sizeof(void*) && sizeof(GEBitmap) == 3 * sizeof(void*) &&
              sizeof(GEFontBitmap) == 3 * sizeof(void*), "cppobj.rs CppCounted");
static_assert(sizeof(GEText) == sizeof(void*) && sizeof(GEWindow) == sizeof(void*) && sizeof(GETextureSet) == sizeof(void*) &&
              sizeof(GELine) == sizeof(void*) && sizeof(GERhombus) == sizeof(void*) &&
              offsetof(GERasterizer, mRust) == 0 && offsetof(GERasterizer, mDX7) == sizeof(void*), "cppobj.rs plain");
static_assert(sizeof(UString) == sizeof(void*) && sizeof(UWideString) == sizeof(void*), "cppobj.rs CppUString");
static_assert(offsetof(GEScreen, mTextureManager) == 0 && offsetof(GEScreen, mDX7) == 2 * sizeof(void*) &&
              offsetof(GESurface, mDX7) == 2 * sizeof(void*) && sizeof(GETextureManager) == sizeof(void*) &&
              offsetof(GESurface, mLogicalShift) == 3 * sizeof(void*) && offsetof(GESurface, mLogicalHeight) == 3 * sizeof(void*) + 2 * sizeof(long),
              "cppobj.rs CppScreen, CppSurface");
// the value types (vertarr.rs, texobj_tex.rs, texobj.rs, rastobj.rs, dx7 surfobj.rs, draw_model.rs, draw_terrain)
static_assert(sizeof(GEColor) == 3 * sizeof(float) && sizeof(GE3DPoint) == 3 * sizeof(float) &&
              sizeof(GEVector) == 3 * sizeof(float) && sizeof(GETextureCoordinate) == 2 * sizeof(float) &&
              sizeof(EeGeTexCoord) == sizeof(GETextureCoordinate) && offsetof(EeGeTexCoord, v) == offsetof(GETextureCoordinate, mV) &&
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
// header-declared signatures and the two C++-allocated types (GETextureSet, GEWindow).
GEWindow::GEWindow(PlatWindow* inWindow, unsigned long inWidth, unsigned long inHeight, unsigned long inDepth,
                   bool inIsFullScreen)
    : mRust(ee_ge_game_win_new(this, inWindow, inWidth, inHeight, inDepth, inIsFullScreen)) {}
intptr_t GEFontBitmap::Host(void*, EeGeFbOp, void*, intptr_t, intptr_t) { return 0; }
intptr_t GEModel::Host(void*, EeGeModOp, void*, intptr_t, intptr_t, intptr_t) { return 0; }
intptr_t GEModelManager::Host(void*, EeGeManOp, void*, intptr_t, intptr_t, intptr_t) { return 0; }
intptr_t GETexture::Host(void*, EeGeTexOp, void*, intptr_t, intptr_t, intptr_t) { return 0; }
intptr_t GETextureManager::Host(void*, EeGeManOp, void*, intptr_t, intptr_t, intptr_t) { return 0; }
void GETextureSet::Dereference(void* inTexture) { static_cast<GETexture*>(inTexture)->Dereference(); }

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

long GESurface::GetImageFileAttributes(FSFileSpec& inFile, unsigned char inType, unsigned long& outWidth,
                                       unsigned long& outHeight, unsigned long& outDepth)
{
    return ee_of_surf_file_attributes(&inFile, inType, &outWidth, &outHeight, &outDepth);
}
long GESurface::Load(FSFileSpec& inFile, unsigned char inType) { return ee_of_surf_file_load(this, &inFile, inType); }
long GESurface::Save(FSFileSpec& inFile, unsigned char inType) { return ee_of_surf_file_save(this, &inFile, inType); }

GEScreen::GEScreen(void* inMonitor, GXDirectDraw* inDirectDraw, const UString& inName, bool inAttachedToDesktop,
                   bool inSharesPrimary)
{
    this->mDX7 = ee_dx7sc_new(DX7ObjectHost, this, inMonitor, inDirectDraw, &inName, inAttachedToDesktop, inSharesPrimary);
    ee_dx7sc_start(this->mDX7);
}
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
GESurface::GESurface(GXSurface* inSurface, const GESurfaceDescription& inDescription, GEScreen* inParentScreen)
    : UReferenceCounter(URefKind<GESurface>(EeRefKind::GeSurface))
{
    this->mDX7 = ee_dx7sf_new(DX7ObjectHost, static_cast<GESurface*>(this), inSurface,
                              reinterpret_cast<const EeDx7SurfaceDescription*>(&inDescription), inParentScreen);
}
