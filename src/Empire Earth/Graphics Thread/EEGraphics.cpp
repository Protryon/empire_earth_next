// The Graphics Thread's units as one unit (game core lane, round 19): each original unit a section under its own
// comment, in link order, with one include list.
#include <windows.h>
#include "rust/game/gamecpp.h"
#include <deque>
#include <vector>
#include <utility>
#include <stdio.h>
#include <string.h>

#include "lle/LowLevelEngine.h"
#include "lle/GEScreen.h"
#include "lle/GERasterizer.h"
#include "lle/UIForm.h"
#include "rust/render/gfx.h"
#include "lle/UIManager.h"
#include "ee/EEWorld.h"
#include "ee/EEMap.h"
#include "ee/EEUnit.h"
#include "ee/EEUIManager.h"
#include "ee/EmpireEarth.h"
#include "ee/EEMouse.h"
#include "platform/PlatWindow.h"
#include "lle/GEColor.h"
#include "lle/FSArchive.h"
#include "lle/FSPath.h"
#include "lle/Input System.h"
#include "GEWindow.h"
#include "rust/render/ge.h"
#include "rust/render/dx7.h"
#include "ee/EEGraphics.h"
#include "lle/LowLevelEngine.h"
#include "rust/render/gfx.h"
#include "lle/GESurface.h"
#include "lle/GETextureManager.h"
#include "lle/GETexture.h"
#include "lle/GEScreen.h"
#include "lle/GEViewport.h"
#include "lle/GERasterizer.h"
#include "lle/GEModel.h"
#include "lle/GEModelManager.h"
#include "lle/GERhombus.h"
#include "lle/UIControl.h"
#include "ee/EEPlayer.h"
#include "ee/EEGraphicObject.h"
#include "ee/EERenderLists.h"
#include "ee/EEUnitPicker.h"
#include "ee/EEGhostUnit.h"
#include "ee/EEDoppelganger.h"
#include "ee/EEUIFMainGame.h"
#include "ee/EEAmbientSoundManager.h"
#include "ee/EEUICSelectUnits.h"
#include "ee/EEUICSelectUnits.h"
#include "ee/EEUIFScenarioEditor.h"
#include "ee/EEMusicManager.h"
#include "ee/EEPhysics.h"
#include "ee/EEWheel.h"
#include "ee/EEUIFSEBrushGroup.h"
#include "lle/Input System.h"
#include "platform/PlatSim.h"
#include "rust/game/gamecpp.h"
#include "lle/GETextureCoordinate.h"

// ==== EEGraphics.cpp ==============================================================================================
// C:\EEX\Empire Earth\Graphics Thread\EEGraphics.cpp (__FILE__ 0x4be0bc). The game's graphics thread object (RTTI
// EEGraphics > RTSGraphics, vtable 0x4412c0): 0x10972b..0x10a9b0 (two file-scope objects' init chains, the
// second's implicit dtor, the members in vtable order, the message posts, RTSMouse's inline member and the second
#include "rust/game/gamecpp.h"
#include "rust/game/screens.h"
// object's ctor; EEMouse.cpp's ctor starts at 0x10a9b0). Unit flags: the exe's module set.
// the two file-scope objects of the chains at 0x50972b and 0x509738 (a bool; three deques and a bool): nothing read
// them, so the port has neither

// Creates the game's graphics thread object for a screen (full screen as the screen is), with the frame lock
// mode 0 and the message-queue-done event (rts graphics.rs, then gamecpp render_to.rs)
EEGraphics::EEGraphics(GERasterizer* inRasterizer, unsigned long inScreen, EEMouse* inMouse, UIManager* inUIManager,
                       long inThreadPriority)
{
    ee_rts_graphics_construct(this, inRasterizer, inScreen, inMouse, inUIManager,
                              ee_dx7sc_flag(static_cast<const GEScreen*>(inRasterizer->GetScreen(inScreen))->mDX7, 1), inThreadPriority);
}

// ==== RTSGraphics.cpp =============================================================================================
// C:\EEX\RTS Engine\Graphics\RTSGraphics.cpp (__FILE__ 0x4be990; a unit of its own until LLE/UI round 8 folded
// RTSGraphics into EEGraphics). The bodies are Rust (rust/crates/ee_game/src/rts/graphics.rs); the shims below are
// the C++ calls they make (one statement each). The original's addresses and the bodies' history: git history.

// The thread: its passes are Rust; the Sleep(1) between them stays here. Win32 Sleep, not PlatSleep: the test
// harness's time shim caps the frame rate at the Sleep import by the caller's return address (inside
// EEGraphics::Main; tools/harness/timeshim.c), which a wrapper would hide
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

// The shims graphics.rs calls (GraphicsCpp)
extern "C" {
unsigned long ee_rtsgcpp_main(void* inGraphics) { return EEGraphics::Main(inGraphics); }
const char* ee_rtsgcpp_thread_name() { return gGraphicsThreadName; }
long ee_rtsgcpp_raster_restore_all(GERasterizer* inRasterizer, unsigned long inScreen) { return (long)ee_dx7sc_restore_all(inRasterizer->GetScreen(inScreen)->mDX7); }
bool ee_rtsgcpp_sim_mode() { return gPlatSimMode != 0; }
bool ee_rtsgcpp_lobby_shown() { return EELobbyIsShown(); }
void ee_rtsgcpp_lobby_lock() { EELobbyLock(); }
void ee_rtsgcpp_lobby_unlock() { EELobbyUnlock(); }
void ee_rtsgcpp_mouse_input_enter() { gMouse->mInputLock->Enter(); }
void ee_rtsgcpp_mouse_input_leave() { gMouse->mInputLock->Leave(); }
void ee_rtsgcpp_mouse_refresh_xy() { gISMouse->RefreshXY(); }
void ee_rtsgcpp_mouse_update() { gMouse->Update(); }
GESurface* ee_rtsgcpp_raster_secondary(GERasterizer* inRasterizer, unsigned long inScreen) { return inRasterizer->GetSecondarySurface(inScreen); }
void ee_rtsgcpp_raster_vsync(GERasterizer* inRasterizer, bool inOn, unsigned long inScreen) { inRasterizer->SetWaitForVSync(inOn, inScreen); }
void ee_rtsgcpp_raster_overdraw(GERasterizer* inRasterizer, bool inOn, unsigned long inScreen) { inRasterizer->SetDisplayOverdrawMode(inOn, inScreen); }
void ee_rtsgcpp_raster_no_texture(GERasterizer* inRasterizer, bool inOn, unsigned long inScreen) { inRasterizer->SetDisplayNoTextureMode(inOn, inScreen); }
void ee_rtsgcpp_raster_clear_view(GERasterizer* inRasterizer, unsigned long inScreen) { inRasterizer->Clear(GEColor(0.0f, 0.0f, 0.0f), inRasterizer->GetViewport(inScreen).GetViewRectangle(), inScreen); }
void ee_rtsgcpp_raster_clear_rect(GERasterizer* inRasterizer, float inRight, float inBottom, unsigned long inScreen) { inRasterizer->Clear(GEColor(0.0f, 0.0f, 0.0f), GERectangle(0.0f, 0.0f, inRight, inBottom), inScreen); }
long ee_rtsgcpp_raster_begin(GERasterizer* inRasterizer, GESurface* inSurface, unsigned long inScreen) { return (long)ee_dx7r_begin_scene(inRasterizer->mDX7, inSurface, inScreen); }
long ee_rtsgcpp_raster_end(GERasterizer* inRasterizer, unsigned long inScreen) { return (long)ee_dx7r_end_scene(inRasterizer->mDX7, inScreen); }
long ee_rtsgcpp_raster_show(GERasterizer* inRasterizer, unsigned long inScreen) { return inRasterizer->ShowScene(inScreen); }
void ee_rtsgcpp_raster_alpha_ref_zero(GERasterizer* inRasterizer, unsigned long inScreen) { ee_dx7r_set_float(inRasterizer->mDX7, false, 0.0f, inScreen); }
long ee_rtsgcpp_raster_create_surface(GERasterizer* inRasterizer, unsigned long inScreen, GESurfaceDescription* inDescription, GESurface** outSurface) { return inRasterizer->GetScreen(inScreen)->CreateSurface(*inDescription, outSurface); }
GESurface* ee_rtsgcpp_surf_attached(GESurface* inSurface, unsigned long inIndex) { return inSurface->GetAttachedSurface(inIndex); }
unsigned long ee_rtsgcpp_surf_attached_count(GESurface* inSurface) { return inSurface->GetAttachedSurfaceCount(); }
unsigned long ee_rtsgcpp_surf_type(GESurface* inSurface) { return inSurface->GetType(); }
void ee_rtsgcpp_surf_text_unlock(GESurface* inSurface) { (long)ee_dx7sf_text_lock(inSurface->mDX7, false); }
unsigned long ee_rtsgcpp_surf_width(GESurface* inSurface) { return inSurface->GetWidth(); }
unsigned long ee_rtsgcpp_surf_height(GESurface* inSurface) { return inSurface->GetHeight(); }
unsigned long ee_rtsgcpp_surf_pixel_width(GESurface* inSurface) { return inSurface->GetPixelWidth(); }
unsigned long ee_rtsgcpp_surf_pixel_height(GESurface* inSurface) { return inSurface->GetPixelHeight(); }
float ee_rtsgcpp_surf_render_scale(GESurface* inSurface) { return ee_dx7sf_render_scale(static_cast<const GESurface*>(inSurface)->mDX7); }
unsigned long ee_rtsgcpp_surf_pixel_format(GESurface* inSurface) { return inSurface->GetPixelFormat(); }
unsigned long ee_rtsgcpp_surf_pixel_depth(GESurface* inSurface) { return inSurface->GetPixelDepth(); }
void ee_rtsgcpp_surf_set_logical_size(GESurface* inSurface, unsigned long inWidth, unsigned long inHeight) { inSurface->SetLogicalSize(inWidth, inHeight); }
long ee_rtsgcpp_surf_lock(GESurface* inSurface) { return (long)ee_dx7sf_lock(inSurface->mDX7); }
void ee_rtsgcpp_surf_unlock(GESurface* inSurface) { (long)ee_dx7sf_unlock(inSurface->mDX7); }
unsigned char* ee_rtsgcpp_surf_memory(GESurface* inSurface) { return inSurface->GetMemoryAddress(); }
unsigned long ee_rtsgcpp_surf_bytes_per_row(GESurface* inSurface) { return inSurface->GetBytesPerRow(); }
void ee_rtsgcpp_surf_dereference(GESurface* inSurface) { inSurface->Dereference(); }
long ee_rtsgcpp_surf_copy(GESurface* inFrom, GESurface* inTo, float* inSource, float* inDestination) { return (long)ee_dx7sf_copy_to(inFrom->mDX7, inTo, reinterpret_cast<const float*>(&(*reinterpret_cast<GERectangle*>(inSource))), reinterpret_cast<const float*>(&(*reinterpret_cast<GERectangle*>(inDestination))), false); }
void ee_rtsgcpp_lobby_surface_size(int* outWidth, int* outHeight) { EELobbyGetSurfaceSize(*outWidth, *outHeight); }
void ee_rtsgcpp_lobby_set_presentation(float inScale, float inLeft, float inTop, float inWidth, float inHeight) { EELobbySetPresentation(inScale, inLeft, inTop, inWidth, inHeight); }
bool ee_rtsgcpp_lobby_lock_frame(EeRtsLobbyFrame* outFrame) { return EELobbyLockFrame(outFrame->pixels, outFrame->width, outFrame->height, outFrame->pitch, outFrame->logical_width, outFrame->logical_height, outFrame->serial); }
void ee_rtsgcpp_lobby_unlock_frame() { EELobbyUnlockFrame(); }
void ee_rtsgcpp_mouse_begin_frame(EEMouse* inMouse) { ee_rts_mouse_begin_frame(inMouse); }
void ee_rtsgcpp_mouse_save_under(EEMouse* inMouse, GESurface* inSurface) { inMouse->SaveUnder(inSurface, GE2DPoint(0.0f, 0.0f)); }
void ee_rtsgcpp_mouse_draw(EEMouse* inMouse, GESurface* inSurface) { inMouse->Draw(inSurface, GE2DPoint(0.0f, 0.0f)); }
void ee_rtsgcpp_mouse_restore_under(EEMouse* inMouse, GESurface* inSurface) { inMouse->RestoreUnder(inSurface, GE2DPoint(0.0f, 0.0f), true); }
void ee_rtsgcpp_mouse_end_frame(EEMouse* inMouse) { ee_rts_mouse_end_frame(inMouse); }
}

// ------------------------------------------------------------------------- the graphics bodies' C++ (gamecpp graphics.rs)

#define P64(x) ((int64_t)(intptr_t)(x))
#define CAPTURE ((EEScreenCapture*)p)
#define RU_TEXT ((GEText*)p)

// The graphics thread object's C++ calls and members (EeGameCpp's graphics section; Empire Earth.cpp's EEStartupOp
// default): one statement each
int64_t EECore9OpA(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);
int64_t EEGraphicsOp(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    case O::UiCurrentFormPresent: return gUIManager->GetCurrentForm() != NULL;
    case O::UiRedrawAll: gUIManager->RedrawAll();
        break;
    case O::UiLockForCopy: gUIManager->LockUIForCopyData();
        break;
    case O::UiUnlockForCopy: gUIManager->UnlockUIForCopyData();
        break;
    case O::WorldReadLock: gWorld.mLock->ReadLock();
        break;
    case O::WorldReadUnlock: gWorld.mLock->ReadUnlock();
        break;
    case O::WorldWriteLock: gWorld.mLock->WriteLock();
        break;
    case O::WorldWriteUnlock: gWorld.mLock->WriteUnlock();
        break;
    case O::MouseLoadScreenIndex: gMouse->Load(gRasterizer->GetScreen(gScreenIndex));
        break;
    case O::CaptureIsPostGame: return CAPTURE->mIsPostGame;
    case O::CaptureSave: CAPTURE->mSurface->Save(*(FSFileSpec*)a[0], (long)a[1]);
        break;
    case O::CaptureDoneSet: CAPTURE->mCaptureComplete->Set();
        break;
    case O::FileSpecSetFileC: ((FSFileSpec*)p)->SetFile((const char*)a[0]);
        break;
    case O::FileSpecCreate: return ((FSFileSpec*)p)->Create();
    // round 10, lane A's: the screen capture (gamecpp render_to.rs)
    case O::RtCaptureWidth: return P64(&CAPTURE->mWidth);
    case O::RtCaptureSurface: return P64(&CAPTURE->mSurface);
    case O::RtCaptureSetRenderTarget: CAPTURE->mSurface = gRasterizer->GetRenderTarget((unsigned long)a[0]);
        break;
    case O::RtViewportViewRectangle: *(GERectangle*)a[0] = gViewport.GetViewRectangle();
        break;
    case O::RtViewportOrthoRectangle: *(GERectangle*)a[0] = gViewport.GetOrthographicRectangle();
        break;
    case O::RtSetViewportOrthoRectangle: gViewport.SetOrthographicRectangle(*(const GERectangle*)a[0]);
        break;
    case O::RtTargetPixelFormat: return gRasterizer->GetRenderTarget((unsigned long)a[0])->GetPixelFormat();
    case O::RtTargetPixelDepth: return gRasterizer->GetRenderTarget((unsigned long)a[0])->GetPixelDepth();
    case O::RtCreateSurface: return gRasterizer->GetScreen((unsigned long)a[2])->CreateSurface(*(GESurfaceDescription*)a[0], (GESurface**)a[1]);
    case O::RtMeshFrontPlane: *(GE3DPlane*)a[0] = gWorld.mMap->mTerrainMesh.GetFrontPlane();
        break;
    case O::RtMeshLeftPlane: *(GE3DPlane*)a[0] = gWorld.mMap->mTerrainMesh.GetLeftPlane();
        break;
    case O::RtWorldLine: *(GE3DLine*)a[0] = gWorld.mLine;
        break;
    case O::RtCopyTo: (long)ee_dx7sf_copy_to(gRasterizer->GetRenderTarget((unsigned long)a[0])->mDX7, CAPTURE->mSurface, reinterpret_cast<const float*>((GERectangle*)a[1]), reinterpret_cast<const float*>((GERectangle*)a[2]), false);
        break;
    default: return EECore9OpA(inOp, p, a, f);
    }
    return 0;
}

// ------------------------------------------------------------------------- round 10, lane A: the Graphics Thread (EEGraphics.cpp, the EERO* units, EEMouse, EEUnitPicker)

// the C++ calls and members of lane A's bodies in Rust (gamecpp; EeGameCpp's round 10 lane A section): one
// statement each
double EECore10OpDF(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);   // EEGameUtilities.cpp
double EECore10OpAF(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    case O::RtViewportYClipping: return gViewport.GetYClippingPlane();
    case O::RuTextHeight: return RU_TEXT->GetTextExtent().GetHeight();
    case O::GsClassScale: return gUnitClassTable[a[0]]->GetScale();
    case O::SnCameraPitch: return gWorld.GetCameraPitch();
    default: return EECore10OpDF(inOp, p, a, f);
    }
}
#undef P64
#undef CAPTURE
#undef RU_TEXT

// ==== EEMouse.cpp =================================================================================================
// C:\EEX\Empire Earth\Graphics Thread\EEMouse.cpp (file name inferred: no __FILE__). The game's mouse (RTTI EEMouse >
// RTSMouse, vtable 0x441320): 0x10a9b0..0x10aa88 (the ctor, the three slots, ??_G with the inline dtor). The pointer
// file table 0x4be124 is this unit's .data. Unit flags: the exe's module set.
// the extra mouse pointers' file table (0x4be124: 14 pointers in .data): gamecpp ro_views.rs

// Creates the game's mouse: the engine's part (the frame, the locks, the desktop's size, the defaults: the original's
// RTSMouse ctor, rts mouse.rs), with none of its 14 extra pointer images loaded (the frame's slots 10..23); port: its
// members are registered for the Rust readers (ee_gfx input_views.rs: the UI's)
EEMouse::EEMouse()
{
    this->mFrame = ee_gfx_mouse_frame_new();
    ee_rts_mouse_construct(this);
    EeGfxMouseView theView = {reinterpret_cast<EeGe2DPoint*>(&this->mPosition), reinterpret_cast<EeGeRectangle*>(&this->mBounds),
                              &this->mWheel, const_cast<long*>(&this->mPointer), const_cast<long*>(&this->mOverlay),
                              &this->mIsFrozen, const_cast<bool*>(&this->mShiftMode), &this->mSensitivity};
    ee_gfx_input_mouse_set(&theView);
}

// Drops the members' registration, then the engine's part (the locks (Rust), then the frame: the original's RTSMouse
// dtor)
EEMouse::~EEMouse()
{
    ee_gfx_input_mouse_set(NULL);
    ee_rts_mouse_destruct(this);
    ee_gfx_mouse_frame_free(this->mFrame);
}

// (the pointer loads and the frame's calls are Rust's: ee_game rts mouse.rs; the C++ they need follows, was
// RTSMouse.cpp's)
static_assert(sizeof(GE2DPoint) == sizeof(EeGe2DPoint) && sizeof(GERectangle) == sizeof(EeGeRectangle), "GE mirrors");
static_assert(sizeof(GEVideoMode) == sizeof(EeRtsVideoMode) && sizeof(GESurfaceDescription) == sizeof(EeGeSurfaceDescription), "mirrors");

// 0x5297a8: the pointer textures' transparent colour (blue)
static GEColor sTransparencyColor(0.0f, 0.0f, 1.0f);

// The frame's one surface call of the C++ (ee_gfx mouse_frame.rs: the sizes, copies and references are Rust's)
static void EEMouseDereference(void* inSurface) { static_cast<GESurface*>(inSurface)->Dereference(); }
static const EeGfxMouseSurfaces kMouseSurfaces = {EEMouseDereference};


void EEMouse::SaveUnder(GESurface* inSurface, const GE2DPoint& inOrigin) { (long)ee_gfx_mouse_frame_call(this->mFrame, &kMouseSurfaces, 1, inSurface,
                                   reinterpret_cast<const EeGe2DPoint*>((&inOrigin)), (uint32_t)this->mPointer,
                                   (uint32_t)this->mOverlay, false); }
long EEMouse::RestoreUnder(GESurface* inSurface, const GE2DPoint& inOrigin, bool inIsWindowed) { return (long)ee_gfx_mouse_frame_call(this->mFrame, &kMouseSurfaces, 3, inSurface,
                                   reinterpret_cast<const EeGe2DPoint*>((&inOrigin)), (uint32_t)this->mPointer,
                                   (uint32_t)this->mOverlay, inIsWindowed); }
void EEMouse::Draw(GESurface* inSurface, const GE2DPoint& inOrigin) { (long)ee_gfx_mouse_frame_call(this->mFrame, &kMouseSurfaces, 2, inSurface,
                                   reinterpret_cast<const EeGe2DPoint*>((&inOrigin)), (uint32_t)this->mPointer,
                                   (uint32_t)this->mOverlay, false); }
// The shims mouse.rs calls (MouseCpp)
extern "C" {
EeRtsMouseFields* ee_rtsmcpp_fields(EEMouse* inMouse) { return inMouse; }
long ee_rtsmcpp_frame_call(EEMouse* inMouse, uint32_t inOp, GESurface* inSurface, const GE2DPoint* inOrigin, bool inFlag) { return (long)ee_gfx_mouse_frame_call(inMouse->mFrame, &kMouseSurfaces, inOp, inSurface,
                                   reinterpret_cast<const EeGe2DPoint*>(inOrigin), (uint32_t)inMouse->mPointer,
                                   (uint32_t)inMouse->mOverlay, inFlag); }
void ee_rtsmcpp_display_size(int32_t* outWidth, int32_t* outHeight) { PlatWindowGetDisplaySize(NULL, outWidth, outHeight); }
const void* ee_rtsmcpp_is_mouse() { return gISMouse; }
void ee_rtsmcpp_debug_out_long(const char* inFormat, long inValue) { ESDebugOut(inFormat, inValue); }
void ee_rtsmcpp_screen_mode(GEScreen* inScreen, EeRtsVideoMode* outMode) { *reinterpret_cast<GEVideoMode*>(outMode) = inScreen->GetCurrentMode(); }
long ee_rtsmcpp_screen_create_surface(GEScreen* inScreen, GESurfaceDescription* inDescription, GESurface** ioSurface) { return inScreen->CreateSurface(*inDescription, ioSurface); }
long ee_rtsmcpp_pack_shift() { return GETextureManager::GetTexturePackLogicalShift(); }
long ee_rtsmcpp_pack_drop() { return ee_ge_texpack_mip_levels_to_drop(); }
UString* ee_rtsmcpp_text_new() { return new UString; }
void ee_rtsmcpp_text_delete(UString* inText) { delete inText; }
const char* ee_rtsmcpp_text_chars(UString* inText) { return *inText; }
bool ee_rtsmcpp_pack_name(const char* inFile, UString* outName) { return GETextureManager::GetTexturePackName(UString(inFile), *outName); }
long ee_rtsmcpp_find_text(GEScreen* inScreen, UString* inName, FSFileSpec** outFile) { return ((FSPath*)ee_ge_texman_path(inScreen->GetTextureManager()->mRust))->FindFile(*inName, *outFile); }
long ee_rtsmcpp_find_file(GEScreen* inScreen, const char* inName, FSFileSpec** outFile) { return ((FSPath*)ee_ge_texman_path(inScreen->GetTextureManager()->mRust))->FindFile(UString(inName), *outFile); }
long ee_rtsmcpp_file_open_read(FSFileSpec* inFile) { return inFile->Open(kFileAccessRead); }
long ee_rtsmcpp_file_png_attributes(FSFileSpec* inFile, unsigned long* outWidth, unsigned long* outHeight, unsigned long* outDepth) { return GESurface::GetImageFileAttributes(*inFile, kImageFilePNG, *outWidth, *outHeight, *outDepth); }
long ee_rtsmcpp_file_rewind(FSFileSpec* inFile) { return inFile->SetPosition(0, kFileOriginBegin, true); }
long ee_rtsmcpp_file_close(FSFileSpec* inFile) { return inFile->Close(); }
void ee_rtsmcpp_file_delete(FSFileSpec* inFile) { delete inFile; }
long ee_rtsmcpp_surf_load_png(GESurface* inSurface, FSFileSpec* inFile) { return inSurface->Load(*inFile, kImageFilePNG); }
unsigned long ee_rtsmcpp_surf_logical_shift(GESurface* inSurface) { return inSurface->GetLogicalShift(); }
void ee_rtsmcpp_surf_set_logical_shift(GESurface* inSurface, unsigned long inShift) { inSurface->SetLogicalShift(inShift); }
void ee_rtsmcpp_surf_set_transparency(GESurface* inSurface) { ee_dx7sf_set_transparency_color(inSurface->mDX7, reinterpret_cast<const float*>(&sTransparencyColor)); }
}

// The mouse pointer thread's C++ calls (ee_game rts mouse_pointer.rs PointerCpp; the thread was RTSMousePointer.cpp's
// class, game headers round 8)
extern UString gMousePointerThreadName;    // 0x52a240 (the thread's name; provisional name)
extern "C" {
const char* ee_rtsmpcpp_thread_name() { return gMousePointerThreadName; }
void ee_rtsmpcpp_mouse_position(EEMouse* inMouse, EeGe2DPoint* outPosition) { *reinterpret_cast<GE2DPoint*>(outPosition) = inMouse->mPosition; }
bool ee_rtsmpcpp_full_screen(GESurface* inSurface) { return ee_dx7sc_flag(static_cast<const GEScreen*>(inSurface->GetParentScreen())->mDX7, 1); }
void ee_rtsmpcpp_client_origin(GEWindow* inWindow, EeGe2DPoint* outOrigin) { *reinterpret_cast<GE2DPoint*>(outOrigin) = inWindow->GetClientOrigin(); }
void ee_rtsmpcpp_mouse_restore_at(EEMouse* inMouse, GESurface* inSurface, const EeGe2DPoint* inOrigin) { inMouse->RestoreUnder(inSurface, *reinterpret_cast<const GE2DPoint*>(inOrigin), false); }
void ee_rtsmpcpp_mouse_save_at(EEMouse* inMouse, GESurface* inSurface, const EeGe2DPoint* inOrigin) { inMouse->SaveUnder(inSurface, *reinterpret_cast<const GE2DPoint*>(inOrigin)); }
void ee_rtsmpcpp_mouse_draw_at(EEMouse* inMouse, GESurface* inSurface, const EeGe2DPoint* inOrigin) { inMouse->Draw(inSurface, *reinterpret_cast<const GE2DPoint*>(inOrigin)); }
}

// out of line from ee/EEMouse.h (its Rust function headers stay out of it)
long EEMouse::Load(GEScreen* inScreen) { return ee_gamecpp_mo_load(this, inScreen); }
long EEMouse::Release() { return ee_gamecpp_mo_release(this); }

// ==== EERenderObject.cpp ==========================================================================================
// C:\EEX\Empire Earth\Graphics Thread\EERenderObject.cpp (no __FILE__; name from the RTTI class). The render
// objects' base (RTTI EERenderObject > RTSRenderObject, vtable 0x441378) and the per-frame render lists:
// 0x10aa88..0x10e899. It opens with the init chains of three classes' statics (guard bytes 0x529048, 0x528d70,
// 0x4e9454: the lines vector and a UWideString, the unit picker and the environment, the render lists; owner
// classes inferred, defined as globals here), then the unit's own globals' chains (the effect queues, colours, the
// main viewport 0x4e8f08), the ctor, ??_G, RTSRenderObject's inline dtor, and the list builders. The chains
// 0x10aa88..0x10ac30 might instead be a unit of their own (no __FILE__ either way). Unit flags: the exe's module set.
// FillUnit (0x10d3ad, 4 KB) and FillDoppelgangerUnit (0x10e3c8, the same for a doppelganger) are declared in
// ee/EERenderObject.h and called by FillRenderLists. The tail
// 0x10e899..0x111d3d (the space-cliff textures, the frame builders, the lighting set-ups, the template COMDATs and the
// inline ctors) follows the ghost-unit pass.
// the 3D lines (0x529050) and a name (0x529030): one guard byte (0x529048) (provisional names)
std::vector<EERenderLine> gU529050;
UWideString gU529030;

// the unit picker and the environment (gamecpp render_object.rs' RENDER_ENV): one guard byte (0x528d70)
EEUnitPicker gUnitPicker(0x600);

EERenderLists EERenderLists::sInstance;

// 0x4e9348 (17 colours) and its init chain: EEInitialiseScene's key frames, ee_gfx scene.rs initial_tables
GEColor gU4E9338(1.0f, 1.0f, 1.0f);
// (0x4e9330, the grid's phase: gU4E9330, gamecpp globals.rs)
// the three per-time-of-day tables (0x4e92ec, 0x4e92a8, 0x4e9264; 17 entries): ee_gfx scene.rs initial_tables
// 0x4413ac: EEInitialiseScene's 0.549f is a literal (__real COMDAT; the fst chain of a literal, not a static const reload)
// Fn10C036's constants (.rdata 0x441334..0x4413c4: the view band, the clocks' rates, the moon's hours, the fill share):
// ee_gfx scene.rs; the sway clock 0x529084 (and its last time 0x529094), the music check's last time 0x529090, the
// frame counter 0x52908c, the cliff textures' names 0x4be37c, EEInitialiseScene's flag 0x529064 and bitmap 0x529060:
// gamecpp render_object.rs
// 0x441344 (degrees to radians), 0x441354 (the objects' size step): ee_gfx capture.rs
EERenderUnit* gU529044;                     // 0x529044 (the picked enemy's render unit: FillUnit; EEROUnits.cpp reads it; provisional name)

// 0x4e9240 (the three fill lights) and its init chain: ee_gfx scene.rs initial_tables
std::vector<unsigned long> gU4E9230;

GEColor gU4E9220(1.0f, 1.0f, 1.0f);

GEVector gU4E9210;                         // 0x4e9210 (the sun direction: Fn10C036, SetTerrainLighting)

// the scene's one light (GELight's record, ee_ge light.rs; the DX7 rasterizer reads it directly)
EeGeLight gU4E9198 = [] { EeGeLight theLight; ee_ge_light_init(&theLight); return theLight; }();
unsigned long gU4E9190;                     // 0x4e9190 (gU4E9198's index in the rasterizer: AddLight/UpdateLight)

GEViewport gU4E8F08;

// the space-cliff textures (0x4e8ef0; loaded once by LoadCliffTextures, handed to the terrain mesh) (provisional name)
std::vector<GETexture*> gU4E8EF0;

// the light fade (0x4be368 sLightFade, 0x4be36c its start, 0x529070.. its direction, rate and time) and the
// letterbox (0x4be370 its direction, 0x4be378 its start, 0x52907c.. its rate and time, 0x529088 the bars to clear
// again): ee_gfx scene.rs (RUST_PLAN R4.4), which steps them; the C++ keeps the storage
static EeGfxSceneFade sSceneFade = {1.0f, 1.0f, 0, 0.0f, 0.0f, 1, 1.0f, 0.0f, 0.0f, false};
// the letterbox's zoom gF4BE374 (0x4be374) and the unit's other .bss globals gB529065, gB529066, gCameraFollowing,
// gB529068 (declared in ee/EEGraphics.h, ee/EmpireEarth.h): gamecpp globals.rs

// The scene, the frame's lists, the lighting and the posts: gamecpp render_object.rs (EECore9OpA's cases below)

// Returns the ghost unit's model through its player's upgrade of its unit class
// (inline in the real header)
EEModel* EEGhostUnit::GetModel()
{
    return this->mPlayer->mUnitClassUpgrades[this->mUnitClass->GetUnitType()]->mModel;
}

// Returns the ghost unit's scale through its player's upgrade of its unit class
float EEGhostUnit::GetScale()
{
    return this->mPlayer->mUnitClassUpgrades[this->mUnitClass->GetUnitType()]->GetScale();
}

// EERenderShadow is ee_gfx fill.rs's EeGfxFillObject and EERenderUnit's head its EeGfxFillUnit (ee/EERenderLists.h)

// GetUnitOpacity (ee_gfx fill.rs over its EeGfxOpacityHost) and the rasterizer table the Rust draws call (was
// gEERustRaster): gamecpp ro_raster.rs (the Rr cases below)

// EEROUnits.cpp's screen point (0x118676; the goal's countdown)
void GetScreenPoint(const GE3DPoint& inPoint, GE2DPoint& outPoint);

// ------------------------------------------------------------------------- round 9, lane A: this file's bodies' C++

// the unit picker's cases (EEUnitPicker.cpp), then lane B's
int64_t EEPickerOp(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);
double EEPickerOpF(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);

// the mirrors and constants of gamecpp render_object.rs
static_assert(offsetof(EERenderFrameInfo, mYaw) == sizeof(void*) && offsetof(EERenderFrameInfo, mFrame) == sizeof(void*) + 8
              && offsetof(EERenderFrameInfo, mAmbient) == sizeof(void*) + 8 + sizeof(long), "render_object.rs FrameInfo");
static_assert(offsetof(GETextureDescription, mIs3DRenderable) == 4 * sizeof(long)
              && offsetof(GETextureDescription, mUseTexturePack) == 4 * sizeof(long) + 4, "render_object.rs TextureDescription");
// (its constants are checked against the headers by gamecpp cpp_consts_tests.rs)

#define RO_P64(x) ((int64_t)(intptr_t)(x))
#define RS (EERenderLists::sInstance)
#define RU ((EERenderUnit*)p)
#define RO_UN ((EEUnit*)p)
#define RO_CX ((EEUnit*)p)->GetComplexUnit()
#define RO_UC ((EEUnitClass*)p)
#define RO_DG ((EEDoppelganger*)p)
#define RO_GH ((EEGhostUnit*)p)
#define RO_GOBJ ((EEGraphicObject*)p)
#define RO_LINE ((EERenderLine*)p)
#define RO_TEX ((GETexture*)p)
#define RO_TEXT ((GEText*)p)
#define RO_GELINE ((GELine*)p)

// the C++ calls and members of this file's bodies in Rust (gamecpp render_object.rs; EeGameCpp's lane A section): one
// statement each
int64_t EECore9OpA(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    // the render globals
    case O::RoSceneFade: return RO_P64(&sSceneFade);
    case O::RoAmbientColor: return RO_P64(&gU4E9338);
    case O::RoFogColor: return RO_P64(&gU4E9220);
    case O::RoSunDirection: return RO_P64(&gU4E9210);
    case O::RoOrthographic: return gOrthographicView;
    case O::RoUnitLighting: return gUnitLighting;
    case O::RoHiddenUnitsMode: return gHiddenUnitsMode;
    case O::RoMusicFollowsBattle: return gMusicFollowsBattle;
    case O::RoMusicIntensity: return gMusicManager->mIntensity;
    case O::RoCollisionSphereMode: return gCollisionSphereMode;
    case O::RoLightAttenuation0: gU4E9198.attenuation0 = f[0];
        break;
    case O::RoLightAttenuation1: gU4E9198.attenuation1 = f[0];
        break;
    case O::RoLightAttenuation2: gU4E9198.attenuation2 = f[0];
        break;
    case O::RoLightStyle: gU4E9198.style = (unsigned long)a[0];
        break;
    case O::RoNewBitmap: return RO_P64(new GEBitmap);
    case O::RoBitmapDereference: ((GEBitmap*)p)->Dereference();
        break;
    // the render lists
    case O::RoUnitCount: return RO_P64(&RS.mRenderUnitCount);
    case O::RoObjectCount: return RO_P64(&RS.mRenderShadowCount);
    case O::RoRenderUnit: return RO_P64(&RS.mRenderUnits[a[0]]);
    case O::RoRenderObject: return RO_P64(&RS.mRenderShadows[a[0]]);
    case O::RoUnitBarsResize: RU->mHealthBars.resize((size_t)a[0], 0.0f);
        break;
    case O::RoUnitBarsCount: return (int64_t)RU->mHealthBars.size();
    case O::RoUnitBarSet: RU->mHealthBars[a[0]] = f[0];
        break;
    case O::RoUnitBarsClear: RU->mHealthBars.clear();
        break;
    case O::RoUnitPartsClear: RU->mTurretAngles.clear(), RU->mTurretModels.clear(), RU->mOrbitalAngles.clear(), RU->mOrbitalModels.clear(), RU->mWheelAngles.clear(), RU->mWheelModels.clear();
        break;
    case O::RoUnitTurretsResize: RU->mTurretAngles.resize((size_t)a[0], 0.0f), RU->mTurretModels.resize((size_t)a[0], 0);
        break;
    case O::RoUnitOrbitalsResize: RU->mOrbitalAngles.resize((size_t)a[0], 0.0f), RU->mOrbitalModels.resize((size_t)a[0], 0);
        break;
    case O::RoUnitWheelsResize: RU->mWheelAngles.resize((size_t)a[0], 0.0f), RU->mWheelModels.resize((size_t)a[0], 0);
        break;
    case O::RoUnitTurretSet: RU->mTurretAngles[a[1]] = ((EEUnit*)a[0])->GetComplexUnit()->mTurretAngles[a[1]], RU->mTurretModels[a[1]] = ((EEGraphicObject*)RU->source)->mTurretParts[a[1]]->mModel;
        break;
    case O::RoUnitOrbitalSet: RU->mOrbitalAngles[a[1]] = ((EEUnit*)a[0])->GetComplexUnit()->mOrbitals[a[1]]->mAngle, RU->mOrbitalModels[a[1]] = ((EEUnit*)a[0])->GetComplexUnit()->mOrbitals[a[1]]->mModel;
        break;
    case O::RoUnitWheelSet: RU->mWheelAngles[a[1]] = ((EEUnit*)a[0])->GetComplexUnit()->mWheels[a[1]]->mAngle, RU->mWheelModels[a[1]] = ((EEUnit*)a[0])->GetComplexUnit()->mWheels[a[1]]->mModel;
        break;
    case O::RoUnitNameClear: RU->mName.Clear();
        break;
    case O::RoUnitNameFromStats: RU->mName = ((EEUnit*)a[0])->GetComplexUnit()->mStats->mName;
        break;
    case O::RoSetLabelUnit: gU529044 = RU;
        break;
    case O::RoObjectUnloadMedia: ((EEGraphicObject*)((EERenderShadow*)p)->object)->UnloadMedia();
        break;
    case O::RoGhostRecordsCount: return (int64_t)RS.mGhostRecords.size();
    case O::RoGhostRecordsBackSource: return RO_P64(RS.mGhostRecords.back().mUnit.source);
    case O::RoGhostRecordsPop: RS.mGhostRecords.pop_back();
        break;
    case O::RoGhostRecordsPush: RS.mGhostRecords.push_back(*(EERenderUnitRecord*)p);
        break;
    case O::RoGhostRecordNew: return RO_P64(new EERenderUnitRecord());
    case O::RoGhostRecordDelete: delete (EERenderUnitRecord*)p;
        break;
    case O::RoGhostRecordCopy: ((EERenderUnitRecord*)p)->mTileX = ((EEGhostUnit*)a[0])->mTileX, ((EERenderUnitRecord*)p)->mTileY = ((EEGhostUnit*)a[0])->mTileY, memcpy(((EERenderUnitRecord*)p)->mCells, ((EEGhostUnit*)a[0])->mFootprint, sizeof(((EERenderUnitRecord*)p)->mCells)), memcpy(((EERenderUnitRecord*)p)->mHeights, ((EEGhostUnit*)a[0])->mHeights, sizeof(((EERenderUnitRecord*)p)->mHeights));
        break;
    case O::RoPickedIds: return (*(const unsigned long**)a[0] = gU4E9230.empty() ? NULL : &gU4E9230[0], (int64_t)gU4E9230.size());
    case O::RoPickedClear: gU4E9230.clear();
        break;
    // the 3D lines
    case O::RoLinesCount: return (int64_t)gU529050.size();
    case O::RoLineDereference: gU529050[a[0]].mTexture->Dereference();
        break;
    case O::RoLinesClear: gU529050.clear();
        break;
    case O::RoLinesPushBack: gU529050.push_back(EERenderLine());
        break;
    case O::RoLinesBack: return RO_P64(&gU529050[gU529050.size() - 1]);
    case O::RoLineSetWidth: RO_LINE->mWidth = gU4E9330;
        break;
    case O::RoLineSetTexture: RO_LINE->mTexture = (GETexture*)a[0];
        break;
    case O::RoLinePointsResize: RO_LINE->mPoints.resize((size_t)a[0], std::pair<GE3DPoint, float>());
        break;
    case O::RoLinePointSet: RO_LINE->mPoints[a[0]] = std::pair<GE3DPoint, float>(*(const GE3DPoint*)a[1], f[0]);
        break;
    // the units, classes, players, tiles and graphic objects
    case O::RoUnitId: return RO_UN->GetUnitID();
    case O::RoUnitIsTree: return RO_UN->GetUnitClass()->mIsTree;
    case O::RoUnitTileSize: return RO_UN->GetUnitClass()->mTileSize;
    case O::RoUnitIsObstacle: return RO_UN->GetUnitClass()->mIsObstacle;
    case O::RoUnitComplexIsFoundation: return RO_UN->mComplexUnit->IsFoundation();
    case O::RoUnitNextPart: return RO_P64(RO_UN->mComplexUnit->mNextPart);
    case O::RoUnitHitPoints: return RO_UN->GetHitPoints();
    case O::RoUnitHitPointsIsOne: return RO_UN->mHitPoints == 1;
    case O::RoUnitPhysicalFrame: return RO_CX->mPhysicalModel.GetFrame();
    case O::RoUnitTint: *(GEColor*)a[0] = RO_CX->mColor;
        break;
    case O::RoUnitSidePart: return EEUnitClassOfKind<EE_CLASS_KIND_GATE>(RO_CX->mUnitClass)->IsSidePart(RO_CX);
    case O::RoTurretPartCount: return (int64_t)RO_CX->GetModel()->mTurretParts.size();
    case O::RoUnitAreaEffectCount: return (int64_t)RO_CX->mAffectingAreaEffects.mCount;
    case O::RoUnitAreaEffectKind: return RO_CX->mAffectingAreaEffects.mItems[a[0]]->mTemplate->mKind;
    case O::RoUnitAreaEffectStrength: return (long)ee_screens_ae_strength((uintptr_t)RO_CX->mAffectingAreaEffects.mItems[a[0]]);
    case O::RoComplexInView: return RO_UN->mComplexUnit->mPhysicalModel.Intersects(gViewport, gOrthographicView);
    case O::RoComplexLocation: return RO_P64(&((EEComplexUnit*)p)->mPhysicalModel.GetLocation());
    case O::RoComplexIsFoundation: return ((EEComplexUnit*)p)->IsFoundation();
    case O::RoWorldUnit: return RO_P64(static_cast<EEUnit*>(gWorld.GetUnit((unsigned long)a[0])));
    case O::RoFindWaypoint: return ee_units_waypoints_at_tile((uint64_t)(uintptr_t)((EEComplexUnit*)p), (long)a[0], (long)a[1], reinterpret_cast<const EeUnitsWaypoint**>(&(*(const EEComplexUnitWaypoint**)a[2])));
    case O::RoWaypointLocation: *(GE3DPoint*)a[0] = ((const EEComplexUnitWaypoint*)p)->mLocation;
        break;
    case O::RoClassUnitType: return RO_UC->GetUnitType();
    case O::RoScaffoldingModel: return RO_UC->mScaffoldingClass == NULL ? 0 : RO_P64(gWorld.mPlayers[a[0]]->GetUpgrade(RO_UC->mScaffoldingClass->GetUnitType())->mModel);
    case O::RoGroupContains: return ee_units_group_contains(((EEPlayer*)p)->mSelectedGroup, ((EEUnit*)a[0])->GetComplexUnit());
    case O::RoCivilizationUnchanged: return ((EEPlayer*)p)->mCivilization.GetUnchanged();
    case O::RoLabelCivilizationName: gU529030 = ((EEPlayer*)p)->mCivilization.mName;
        break;
    case O::RoLabelPlayerName: gU529030 = ((EEPlayer*)p)->mName;
        break;
    case O::RoTileFirstNode: return RO_P64(((EETile*)p)->mUnits);
    case O::RoTileSeenBy: return ((EETile*)p)->IsSeenBy((EEPlayer*)a[0]);
    case O::RoTileDoppelgangerCount: return ((EETile*)p)->GetNumDoppelgangers();
    case O::RoTileDoppelganger: return RO_P64(((EETile*)p)->mDoppelgangers[a[0]]);
    case O::RoNodeNext: return RO_P64(((RTSTileUnitNode*)p)->mNext);
    case O::RoNodeUnit: return RO_P64(((RTSTileUnitNode*)p)->mUnit);
    case O::RoNodeUnitIsTree: return ((RTSTileUnitNode*)p)->mUnit->mUnitClass->mIsTree;
    case O::RoDoppelUnit: return RO_P64(RO_DG->mUnit);
    case O::RoDoppelModel: return RO_P64(RO_DG->GetModel());
    case O::RoDoppelAnimation: return RO_DG->GetAnimation();
    case O::RoDoppelFrame: return RO_DG->GetFrame();
    case O::RoDoppelHitPoints: return RO_DG->GetHitPoints();
    case O::RoDoppelMaxHitPoints: return RO_DG->GetPlayer()->GetUpgrade(RO_DG->mUnit->mUnitClass->GetUnitType())->mMaxHitPoints;
    case O::RoDoppelIsBuilt: return RO_DG->IsBuilt();
    case O::RoDoppelIsComplex: return RO_DG->IsComplex() == true;
    case O::RoDoppelIsFoundation: return RO_DG->IsFoundation();
    case O::RoDoppelTransformation: RO_DG->GetTransformation(*(GETransformation*)a[0]);
        break;
    case O::RoDoppelPlayerColor: *(GEColor*)a[0] = RO_DG->GetPlayer()->mColor;
        break;
    case O::RoDoppelPlayer: return RO_P64(RO_DG->GetPlayer());
    case O::RoDoppelPlayerMember: return RO_P64(RO_DG->mPlayer);
    case O::RoGhostLock: gWorld.mGhostUnitsLock->Enter();
        break;
    case O::RoGhostUnlock: gWorld.mGhostUnitsLock->Leave();
        break;
    case O::RoGhostUnitsChanged: return gGhostUnitsChanged;
    case O::RoGhostModel: return RO_P64(RO_GH->GetModel());
    case O::RoGhostClass: return RO_P64(RO_GH->mUnitClass);
    case O::RoGhostPlayerColor: *(GEColor*)a[0] = RO_GH->mPlayer->mColor;
        break;
    case O::RoGhostTransformation: *(GETransformation*)a[0] = RO_GH->mTransformation;
        break;
    case O::GobjLoadMedia: RO_GOBJ->LoadMedia();
        break;
    case O::GobjUnloadMedia: RO_GOBJ->UnloadMedia();
        break;
    case O::RoGobjFrameCount: return RO_GOBJ->mModels[a[0]]->GetFrameCount();
    case O::RoGobjModel: return RO_P64(RO_GOBJ->mModels[a[0]]);
    case O::RoGobjTexture: return RO_P64(RO_GOBJ->mTextures[a[0]]);
    case O::RoGobjShadowTexture: return RO_P64(RO_GOBJ->mShadowTexture);
    case O::RoMeshWaterTile: return gWorld.mMap->mTerrainMesh.GetIsWaterTile((long)a[0], (long)a[1]);
    case O::RoModelInView: return GEPhysicalModel((GEModel*)p, *(const GETransformation*)a[0], f[0]).Intersects(gViewport, gOrthographicView);
    // the picker, the selection, the ambient sounds
    case O::RoPickerAdd: ee_gamecpp_picker_add_unit(&gUnitPicker, RO_UN, reinterpret_cast<const float*>((const GETransformation*)a[0]), f[0]);
        break;
    case O::RoPickerContains: return ee_gamecpp_picker_contains(&gUnitPicker, RO_UN);
    case O::RoPickUnitUnreferenced: return RO_P64(gUnitPicker.PickUnitUnreferenced(gMouse->mPosition, 1));
    case O::RoMainSelectUnits: return RO_P64(dynamic_cast<EEUICSelectUnits*>(gUIManager->GetMainGameForm()->GetControl(kMainGameSelectUnits)));
    case O::RoEditorSelectUnits: return RO_P64(gUIManager->GetScenarioEditorForm() != NULL ? gUIManager->GetScenarioEditorForm()->GetSelectUnits() : NULL);
    case O::RoTriggerSelectUnits: return RO_P64(dynamic_cast<EEUICSelectUnits*>(gUIManager->GetScenarioEditorForm()->GetControlById(EE_SCREENS_SE_TS_OBJECT_SELECT_UNITS)));
    case O::RoSelectionIsDrawn: return ((EEUICSelectUnits*)p)->GetIsDrawn();
    case O::RoTriggerSelectionIsDrawn: return ((EEUICSelectUnits*)p)->GetIsDrawn();
    case O::RoPickUnits: ee_gamecpp_pz_box(&gUnitPicker, &(((EEUICSelectUnits*)p)->GetSelectionRectangle()), false, (EEPlayer*)a[0], 0, &gU4E9230);
        break;
    case O::RoPickUnitsInRectangle: ee_gamecpp_pz_box(&gUnitPicker, &(((EEUICSelectUnits*)p)->GetSelectionRectangle()), true, NULL, 0, &gU4E9230);
        break;
    case O::RoPickTriggerUnitsInRectangle: ee_gamecpp_pz_box(&gUnitPicker, &(((EEUICSelectUnits*)p)->GetSelectionRectangle()), true, NULL, 0, &gU4E9230);
        break;
    case O::RoAmbientCountUnit: ee_gamecpp_ambient_count_unit(&gAmbientSoundManager.mAnalyzer, (EEComplexUnit*)p);
        break;
    case O::RoAmbientCountTree: ee_gamecpp_ambient_count_tree(&gAmbientSoundManager.mAnalyzer, RO_UN);
        break;
    case O::RoAmbientFrameCountIncrement: gAmbientSoundManager.mFrameCount++;
        break;
    case O::RoAmbientUpdateDue: return gAmbientSoundManager.IsUpdateDue();
    case O::RoAmbientUpdate: gAmbientSoundManager.Update();
        break;
    // the terrain, the viewport, the rasterizer
    case O::RoMeshSetCliffTextures: gWorld.mMap->mTerrainMesh.SetSpaceCliffTextures(gU4E8EF0);
        break;
    case O::RoCliffTexturesCount: return (int64_t)gU4E8EF0.size();
    case O::RoCliffTexturesPush: gU4E8EF0.push_back(RO_TEX);
        break;
    case O::RoShowAllBackgrounds: gUIManager->GetMainGameForm()->ShowAllBackgrounds();
        break;
    case O::RoHideAllBackgrounds: gUIManager->GetMainGameForm()->HideAllBackgrounds();
        break;
    case O::RoScreenPoint: GetScreenPoint(*(const GE3DPoint*)a[0], *(GE2DPoint*)a[1]);
        break;
    case O::RoLightColor: ee_ge_light_set_color(&gU4E9198, reinterpret_cast<const float(*)[3]>(f));
        break;
    case O::RoLightIntensity: ee_ge_light_set_intensity(&gU4E9198, f[0]);
        break;
    case O::RoLightDirection: ee_ge_light_set_direction(&gU4E9198, reinterpret_cast<const float(*)[3]>(f));
        break;
    case O::RoRastAddLight: ee_dx7r_add_light(gRasterizer->mDX7, &gU4E9198, gScreenIndex, &gU4E9190);
        break;
    case O::RoRastUpdateLight: ee_dx7r_update_light(gRasterizer->mDX7, gU4E9190, &gU4E9198, gScreenIndex);
        break;
    // the textures, the text and the screen line the raster table makes
    case O::RoLoadTexture: return RO_P64(gTextureManager->LoadTexture(UString((const char*)a[0]), *(const GETextureDescription*)a[1]));
    case O::RoTextNew: return RO_P64(new GEText(gFontTahoma10));
    case O::RoTextDelete: delete RO_TEXT;
        break;
    case O::RoTextSetTransparent: RO_TEXT->SetIsTransparent(true);
        break;
    case O::RoTextSetColor: RO_TEXT->SetFgColor(GEColor(f[0], f[1], f[2]));
        break;
    case O::RoTextSetCentred: RO_TEXT->SetAlignment(kTextAlignCenter);
        break;
    case O::RoTextSetText: RO_TEXT->SetText(UWideString((const char*)a[0]));
        break;
    case O::RoTextSetLocation: RO_TEXT->SetLocation(GE2DPoint(f[0], f[1]));
        break;
    case O::RoMainGameDrawText: gUIManager->GetMainGameForm()->DrawClippedText(*(GERectangle*)a[0], RO_TEXT, NULL);
        break;
    case O::RoEditorDrawText: gUIManager->GetScenarioEditorForm()->DrawClippedText(*(GERectangle*)a[0], RO_TEXT, NULL);
        break;
    case O::RoGeLineNew: return RO_P64(new GELine);
    case O::RoGeLineDelete: delete RO_GELINE;
        break;
    case O::RoGeLineStart: RO_GELINE->SetStartPoint(GE2DPoint(f[0], f[1]));
        break;
    case O::RoGeLineEnd: RO_GELINE->SetEndPoint(GE2DPoint(f[0], f[1]));
        break;
    case O::RoGeLineOpacity: ee_ge_prim_set_opacities(RO_GELINE->mRust, 2, f[0], f[1], 0.0f, 0.0f);
        break;
    case O::RoGeLineDraw: return gRasterizer->Draw(RO_GELINE, 1, gScreenIndex);
    // RFIL's world key (TEST ONLY)
    case O::RoPlayerId: return ((EEPlayer*)p)->GetPlayerID();
    case O::RoViewedUnitId: return ((EEPlayer*)p)->mViewedUnit != NULL ? ((EEPlayer*)p)->mViewedUnit->GetUnitID() : 0;
    case O::RoSelectedViewedUnitId: return ((EEPlayer*)p)->mSelectedViewedUnit != NULL ? ((EEPlayer*)p)->mSelectedViewedUnit->GetUnitID() : 0;
    case O::RoGroupContainsComplex: return ee_units_group_contains(((EEPlayer*)p)->mSelectedGroup, (EEComplexUnit*)a[0]);
    case O::RoCxFrame: return ((EEComplexUnit*)p)->mPhysicalModel.GetFrame();
    case O::RoCxCommandType: return ((EEComplexUnit*)p)->mCommand != NULL ? ((EEComplexUnit*)p)->mCommand->mType : 0;
    // round 11, lane A: the raster table and the opacity host (gamecpp ro_raster.rs)
    case O::RrModelDraw: return (int32_t)gRasterizer->Draw((GEModel*)p, gScreenIndex, f[0], gOrthographicView);
    case O::RrCreateModel: return RO_P64(gModelManager->CreateModel((uint32_t)a[0], (uint32_t)a[1], 1, 0, 1, (uint32_t)a[2], UString((const char*)a[3]), (uint32_t)a[4]));
    case O::RrCreateSubModel: return RO_P64((GEModel*)ee_ge_modman_create_sub(gModelManager->mRust, (unsigned long)((uint32_t)a[0]), (unsigned long)((uint32_t)a[1]), 1, 0, 1, 0, 0, 0, (GEModel*)a[2]));
    case O::RrDrawSky: return (int32_t)gRasterizer->DrawSky((GEModel*)p, gScreenIndex, 1.0f, a[0] != 0);
    case O::RrTexture32: return ee_dx7sc_flag(gRasterizer->GetScreen(gScreenIndex)->mDX7, 6);
    case O::RrOpacityOwn: return ee_units_ck_body(EE_UNITS_CK_DO_TRANSLUCENT, (uint64_t)(uintptr_t)(EEComplexUnit*)p, (uint64_t)a[1], a[0] != 0, 0) != 0;
    case O::RrModelCenter: *(GE3DPoint*)a[1] = RO_UN->GetModel()->mModels[a[0]]->GetCenterPoint();
        break;
    case O::RrPhysicalFrame: return ((EEComplexUnit*)p)->mPhysicalModel.GetFrame();
    // round 11, lane A: EEOrbital::Init (gamecpp ro_misc.rs)
    case O::OvSetSpeed: ((EEOrbital*)p)->mSpeed = f[0];
        break;
    case O::OvSetModel: ((EEOrbital*)p)->mModel = (GEModel*)a[0];
        break;
    case O::OvModelName: return RO_P64((const char*)((GEModel*)p)->GetName());
    default: return EEPickerOp(inOp, p, a, f);
    }
    return 0;
}

double EECore9OpAF(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    case O::RoZoomLock: return gZoomLock;
    case O::RoSpaceTurretHeight: return gSpaceTurretHeight;
    case O::RoSpaceStationHeight: return gSpaceStationHeight;
    case O::RoUnitStatsScale: return RO_UN->mStats->GetScale();
    case O::RoUnitPhysicalScale: return RO_CX->mPhysicalModel.GetScale();
    case O::RoClassShadowScale: return RO_UC->GetShadowScale();
    case O::RoClassF170: return RO_UC->GetF170();
    case O::RoDoppelScale: return RO_DG->GetScale();
    case O::RoGhostScale: return RO_GH->GetScale();
    // round 11, lane A (gamecpp ro_raster.rs)
    case O::RrModelRadius: return RO_UN->GetModel()->mModels[a[0]]->GetBoundingRadius((unsigned long)a[1]);
    case O::RrPhysicalScale: return ((EEComplexUnit*)p)->mPhysicalModel.GetScale();
    default: return EEPickerOpF(inOp, p, a, f);
    }
}
#undef RO_P64
#undef RS
#undef RU
#undef RO_UN
#undef RO_CX
#undef RO_UC
#undef RO_DG
#undef RO_GH
#undef RO_GOBJ
#undef RO_LINE
#undef RO_TEX
#undef RO_TEXT
#undef RO_GELINE

// ==== EEROGroundShadows.cpp, EEROTerrain.cpp, EEROUnits.cpp, EEROWater.cpp, EEROEffects.cpp, EEROUserInterface.cpp ===
// The render objects (RTSRenderObject > EERenderObject > six classes, each overriding the four frame slots) are kinds
// since LLE/UI round 8: rust/crates/ee_game/src/rts/render_objects.rs (their passes: gamecpp ro_views.rs, ro_units.rs,
// render_object.rs). What follows is EEROUnits.cpp's storage.
// ==== EEROUnits.cpp ===============================================================================================
// C:\EEX\Empire Earth\Graphics Thread\EEROUnits.cpp (__FILE__ 0x4be760). The units' render object (vtable 0x441bbc):
// 0x114296..0x118741 (the player-colour key and eleven colour constants' init chains, ctor, ??_G, dtor, Virtual00,
// the ring/bar/model passes, the labels, Virtual08, Virtual0C, the media release, the screen projection GetScreenPoint);
// EEROUserInterface.cpp's init chain starts at 0x118741. Unit flags: the exe's module set.
// The passes (the rings, the models, the placements, the bars, the labels), the media's textures and models and the
// colour constants are ee_gfx ro_units.rs's (RUST_PLAN R4.4): the C++ hands the frame's render lists over as records
// and keeps the bar rhombi and the line batch (LoadMedia 0x516a97's asserts carry their original __LINE__ 1823/1824).
extern GEFont* gU531994;                    // 0x531994 (the labels' default font; before gFontTahoma10; provisional name)

// the bars' rhombi (0x529508 the fill, 0x52950c its back) and the line batch (0x529478, new[]) (provisional names)
static GERhombus* sBars[2];
static GELine* sLines;
long gCollisionSphereMode;                  // 0x529510 (ee/EmpireEarth.h; read-only: EERenderObject, EEMessage. .bss after this
                                            // unit's statics, before EEROUserInterface's gUIViewport 0x529518: either unit)

// The GE value classes pass as their #[repr(C)] mirrors (the same storage)
static_assert(sizeof(GE2DPoint) == sizeof(EeGe2DPoint) && sizeof(GE3DPoint) == sizeof(EeGe3DPoint) &&
              sizeof(GERectangle) == sizeof(EeGeRectangle) && sizeof(GETransformation) == sizeof(EeGeTransformation) &&
              sizeof(GEViewport) == sizeof(EeGeViewport) && sizeof(GEColor) == sizeof(EeGfxColor), "GE mirrors");

extern std::vector<unsigned long> gU4E9230;   // EERenderObject.cpp: the rectangle's picked unit ids
extern EERenderUnit* gU529044;               // the picked enemy's render unit
extern UWideString gU529030;                 // its owner's name

// Projects a world point to window coordinates in the game view (ee_gfx units.rs)
void GetScreenPoint(const GE3DPoint& inPoint, GE2DPoint& outPoint)
{
    ee_gfx_units_screen_point(reinterpret_cast<const EeGeViewport*>(&gU4E8F08), gOrthographicView,
                              reinterpret_cast<const EeGe3DPoint*>(&inPoint), reinterpret_cast<EeGe2DPoint*>(&outPoint));
}

// ------------------------------------------------------------------------- round 10, lane A: this file's C++ (gamecpp ro_units.rs)

int64_t EECore10OpB5(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);   // EEDataTextFile.cpp
static_assert(sizeof(RTSColoredRectangle) == 5 * sizeof(long) + 4 * sizeof(float) && sizeof(RTSMapTileRun) == 4 * sizeof(long), "ro_views.rs ColoredRectangle, grid runs");

#define RU_P64(x) ((int64_t)(intptr_t)(x))
#define RU_TEXT ((GEText*)p)
#define RU_MAP ((EEMap*)p)
#define RU_COLOR(k) (*reinterpret_cast<const GEColor*>(&((const EeGfxColor*)a[1])[k]))

static_assert(offsetof(EERenderUnitRecord, mUnit) == 0, "rfil.rs reads a record's unit first");

// the C++ calls and members of gamecpp ro_units.rs, ro_lists.rs and ro_views.rs (EECommandLine.cpp's EECommandLineOp default): one statement each
int64_t EERoUnitsOp(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    case O::RrBarDraw: return gRasterizer->Draw(sBars[a[0]], gScreenIndex);
    case O::RuMainViewport: return RU_P64(&gU4E8F08);
    case O::RuWindowWidth: return ee_ge_win_size(gGameWindow->mRust, false);
    case O::RuWindowHeight: return ee_ge_win_size(gGameWindow->mRust, true);
    case O::RuBarNew: sBars[a[0]] = new GERhombus;
        break;
    case O::RuBarPresent: return sBars[a[0]] != NULL;
    case O::RuBarDelete: delete sBars[a[0]];
        break;
    case O::RuBarSetRect: sBars[a[0]]->SetRectangle(*(const GERectangle*)a[1]);
        break;
    case O::RuBarSetColors: sBars[a[0]]->SetColorPerVertex(RU_COLOR(0), RU_COLOR(1), RU_COLOR(2), RU_COLOR(3));
        break;
    case O::RuLinesNew: sLines = new GELine[a[0]];
        break;
    case O::RuLinesDelete: delete[] std::exchange(sLines, nullptr);
        break;
    case O::RuLineInitColor: sLines[a[0]].SetColor(GEColor(0.0f, 1.0f, 0.0f));
        break;
    case O::RuLineInitTexture: sLines[a[0]].SetTexture((GETexture*)a[1], gScreenIndex);
        break;
    case O::RuLineInitCoordinates: sLines[a[0]].SetTextureCoordinates(GETextureCoordinate(), GETextureCoordinate(3.0f, 0.0f));
        break;
    case O::RuLineCoordinates: sLines[a[0]].SetTextureCoordinates(GETextureCoordinate(f[0], 0.0f), GETextureCoordinate(f[1], 0.0f));
        break;
    case O::RuLineColor: sLines[a[0]].SetColor(*(const GEColor*)a[1]);
        break;
    case O::RuLineStart: sLines[a[0]].SetStartPoint(*(const GE2DPoint*)a[1]);
        break;
    case O::RuLineEnd: sLines[a[0]].SetEndPoint(*(const GE2DPoint*)a[1]);
        break;
    case O::RuLinesDraw: return gRasterizer->Draw(sLines, (unsigned long)a[0], gScreenIndex);
    case O::RuTextNew: return RU_P64(new GEText(gU531994));
    case O::RuTextFont16: RU_TEXT->SetFont(gFontTahoma16);
        break;
    case O::RuTextFont12: RU_TEXT->SetFont(gFontTahoma12);
        break;
    // round 11, lane A: the render lists' view (gamecpp ro_lists.rs)
    case O::RlLayUnitStride: return sizeof(EERenderUnit);
    case O::RlLayUnitHealthBars: return offsetof(EERenderUnit, mHealthBars);
    case O::RlLayUnitTurretAngles: return offsetof(EERenderUnit, mTurretAngles);
    case O::RlLayUnitTurretModels: return offsetof(EERenderUnit, mTurretModels);
    case O::RlLayUnitOrbitalAngles: return offsetof(EERenderUnit, mOrbitalAngles);
    case O::RlLayUnitOrbitalModels: return offsetof(EERenderUnit, mOrbitalModels);
    case O::RlLayUnitWheelAngles: return offsetof(EERenderUnit, mWheelAngles);
    case O::RlLayUnitWheelModels: return offsetof(EERenderUnit, mWheelModels);
    case O::RlLayUnitName: return offsetof(EERenderUnit, mName);
    case O::RlLayRecordStride: return sizeof(EERenderUnitRecord);
    case O::RlLayRecordHeights: return offsetof(EERenderUnitRecord, mHeights);
    case O::RlLayRecordCells: return offsetof(EERenderUnitRecord, mCells);
    case O::RlLayRecordTileX: return offsetof(EERenderUnitRecord, mTileX);
    case O::RlLayRecordTileY: return offsetof(EERenderUnitRecord, mTileY);
    case O::RlLayLineStride: return sizeof(EERenderLine);
    case O::RlLayLinePoints: return offsetof(EERenderLine, mPoints);
    case O::RlLayLineTexture: return offsetof(EERenderLine, mTexture);
    case O::RlLayLineWidth: return offsetof(EERenderLine, mWidth);
    case O::RlUnits: return RU_P64(EERenderLists::sInstance.mRenderUnits);
    case O::RlShadows: return RU_P64(EERenderLists::sInstance.mRenderShadows);
    case O::RlLabelUnit: return RU_P64(gU529044);
    case O::RlLabelName: return RU_P64((const char*)gU529030);
    case O::RlPickedIds: return RU_P64(gU4E9230.data());
    case O::RlPickedCount: return (int64_t)gU4E9230.size();
    case O::RlGhosts: return RU_P64(EERenderLists::sInstance.mGhostRecords.data());
    case O::RlLines: return RU_P64(gU529050.data());
    case O::RlLinesCount: return (int64_t)gU529050.size();
    // the other render objects (gamecpp ro_views.rs)
    // the UI's render object
    case O::GuSelectedGroup: return RU_P64(((EEPlayer*)p)->mSelectedGroup);
    case O::GuGroupFirstUnit: return RU_P64(static_cast<EEComplexUnit*>(ee_units_group_unit(((EESelectedGroup*)p), 0)));
    case O::GuCurrentViewedUnit: return RU_P64(gWorld.GetCurrentPlayer()->mSelectedViewedUnit);
    case O::GuMainUiState: return gUIManager->GetMainGameForm()->mUIState;
    case O::GuTargetWidth: return gRasterizer->GetRenderTarget(gScreenIndex)->GetWidth();
    case O::GuTargetHeight: return gRasterizer->GetRenderTarget(gScreenIndex)->GetHeight();
    // the ground shadows
    case O::GsShadowModel: return RU_P64(((EEGraphicObject*)p)->mShadowModel);
    case O::GsShadowTexture: return RU_P64(((EEGraphicObject*)p)->mShadowTexture);
    // the terrain
    case O::TeMapGridRuns: return (*(const RTSMapTileRun**)a[0] = gWorld.mMap->mU1955DC.data(), (int64_t)gWorld.mMap->mU1955DC.size());
    case O::TeDraw3DLine: gRasterizer->Draw3DLine(gU529050[a[0]].mPoints, gU529050[a[0]].mTexture, gU529050[a[0]].mWidth, gScreenIndex, false);
        break;
    // the snapshot
    case O::SnMapColoredCount: return (int64_t)RU_MAP->mColoredRectangles.size();
    case O::SnMapColoredAt: return RU_P64(&RU_MAP->mColoredRectangles[a[0]]);
    case O::SnMapColoredLock: RU_MAP->mCriticalSectionForColoredRectangles->Enter();
        break;
    case O::SnMapColoredUnlock: RU_MAP->mCriticalSectionForColoredRectangles->Leave();
        break;
    case O::SnMapColoredErase: RU_MAP->GetColoredRectangles().erase(RU_MAP->GetColoredRectangles().begin() + a[0]);
        break;
    case O::SnEditorPresent: return gUIManager->GetScenarioEditorForm() != NULL;
    case O::SnBrushRectangle: *(GERectangle*)a[0] = gUIManager->GetScenarioEditorForm()->GetBrushGroup()->mRectangle;
        break;
    case O::SnBrushHighlightShown: return gUIManager->GetScenarioEditorForm()->GetBrushGroup()->mIsHighlightShown;
    // RFIL
    default: return EECore10OpB5(inOp, p, a, f);
    }
    return 0;
}
#undef RU_P64
#undef RU_TEXT
#undef RU_MAP
#undef RU_COLOR

// ==== EEUnitPicker.cpp ============================================================================================
// C:\EEX\Empire Earth\Graphics Thread\EEUnitPicker.cpp (__FILE__ 0x4be904). 0x118aa2..0x11a1cc: EEROWater's members
// (vtable 0x441c10; a render object kind now, rts render_objects.rs), the pick priority GetUnitPickPriority, then
// EEUnitPicker (vtable 0x441c48): ctor (assert line 340), ??_G, the entries' vector deleting dtor, dtor, the pickers,
// the frustum tests, the std template COMDATs (vector<EEUnitPickerHit>::push_back, fill) and GetFogFactor (the fog
// factor the effects use). gUnitPicker's init chain sits at 0x10ab0e (before EERenderObject.cpp's chains). Unit
// flags: the exe's module set.
// The picker's decisions are ee_gfx pick.rs (RUST_PLAN R4.4): the ray, the tolerances, the pick scales and the large
// test, the hits' ranking, GetUnitPickPriority, AddUnit's admission, the frustum's sphere and vertex tests (its named
// consts, .rdata 0x441c28.., are there); its walks pick_walk.rs's (R4.4, twenty-sixth round: FindUnit, PickUnits with
// PickUnitsOfType, PickUnitsInRectangle, GetIsEntryInView and GetIsModelInView, over the entries in place). The C++
// keeps the entries' filling, the lock, the frustum's planes and the world; the GE value classes pass as their
// #[repr(C)] mirrors.
static_assert(sizeof(GE2DPoint) == sizeof(EeGe2DPoint) && sizeof(GE3DPoint) == sizeof(EeGe3DPoint) &&
              sizeof(GE3DPlane) == sizeof(EeGe3DPlane) && sizeof(GEViewport) == sizeof(EeGeViewport), "GE mirrors");

// (GetUnitPickPriority 0x118xxx: its only caller was the picker's walk; ee_gfx pick.rs priority answers it there)

// port (R5a.3): an entry's unit by its id; NULL once the unit has left the world (the original's reference kept it)
EEUnit* EEUnitPicker::GetEntryUnit(unsigned long inIndex)
{
    return static_cast<EEUnit*>(gWorld.GetUnit(this->mEntries[inIndex].mUnitID));
}

// The picker's walks (ee_gfx pick_walk.rs: FindUnit, the box selection and its frustum test over the entries in
// place and GEModel.cpp's model table) ask these (EeGfxPickHost; the context: the picker)
const EeGePhysicalModels* GEPhysicalModelTable();
static_assert(sizeof(EEUnitPickerEntry) == sizeof(EeGfxPickEntry) && offsetof(EEUnitPickerEntry, mUnitID) == offsetof(EeGfxPickEntry, unit_id),
              "EEUnitPickerEntry");
struct EEPickOps {
    static int64_t Op(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);
    static double OpF(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);
};

// (ReferenceCarriers 0x519faa: gone with the references, R5a.3)

// (GetFogFactor: gamecpp picker.rs fog_factor, the raster table's fog_factor)

// ------------------------------------------------------------------------- round 9, lane A: the picker's C++

int64_t EECore9OpB(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);
double EECore9OpBF(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);
int64_t EEPickerOp(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f) { return EEPickOps::Op(inOp, p, a, f); }
double EEPickerOpF(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f) { return EEPickOps::OpF(inOp, p, a, f); }

#define PK_P64(x) ((int64_t)(intptr_t)(x))
#define PK ((EEUnitPicker*)p)
#define PK_UN ((EEUnit*)p)
#define PK_ENTRY ((EEUnitPickerEntry*)p)

// the C++ calls and members of the picker's bodies in Rust (gamecpp picker.rs): one statement each
int64_t EEPickOps::Op(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    case O::PkCount: return PK_P64(&PK->mCount);
    case O::PkCapacity: return PK->mCapacity;
    case O::PkEntry: return PK_P64(&PK->mEntries[a[0]]);
    case O::PkEntryId: return PK->mEntries[a[0]].mUnitID;
    case O::PkEntryUnit: return PK_P64(PK->GetEntryUnit((unsigned long)a[0]));
    case O::PkEntryReleaseModel: PK->mEntries[a[0]].SetModel(NULL);
        break;
    case O::PkTakeView: PK->mViewport = gU4E8F08, PK->mOrthographic = gOrthographicView, PK->mShowHiddenUnits = gHiddenUnitsMode;
        break;
    case O::PkLock: PK->mLock->Enter();
        break;
    case O::PkUnlock: PK->mLock->Leave();
        break;
    case O::PkEntrySetId: PK_ENTRY->mUnitID = (unsigned long)a[0];
        break;
    case O::PkEntryAssignPhysical: (GEPhysicalModel&)*PK_ENTRY = ((EEComplexUnit*)a[0])->mPhysicalModel;
        break;
    case O::PkEntrySetLocation: PK_ENTRY->SetLocation(*(const GETransformation*)a[0]);
        break;
    case O::PkEntrySetFrame0: PK_ENTRY->SetFrame(0);
        break;
    case O::PkEntrySetModel: PK_ENTRY->SetModel((GEModel*)a[0]);
        break;
    case O::PkEntrySetScale: PK_ENTRY->SetScale(f[0]);
        break;
    case O::PkUnitReference: PK_UN->Reference();
        break;
    case O::PkClassPickable: return PK_UN->mUnitClass->IsPickable();
    case O::PkCurrentPlayerAllied: return gWorld.GetCurrentPlayer()->IsAlly(PK_UN->GetPlayer());
    case O::PkGroupNonEmpty: return ee_units_group_len(gWorld.GetCurrentPlayer()->mSelectedGroup) != 0;
    case O::PkPushId: ((std::vector<unsigned long>*)p)->push_back((unsigned long)a[0]);
        break;
    case O::PkFogAttributes: gRasterizer->GetFogAttributes(*(GERFogAttributes*)a[0], gScreenIndex);
        break;
    case O::PkMainCameraInverse: return PK_P64(&gU4E8F08.GetCameraInverse());
    // round 11, lane A: FindUnit, PickBox, the constructor and destructor (gamecpp picker.rs)
    case O::PzViewport: return PK_P64(&PK->mViewport);
    case O::PzOrthographic: return PK->mOrthographic;
    case O::PzShowHidden: return PK->mShowHiddenUnits != 0;
    case O::PzWindowWidth: return (uint32_t)gGameWindowWidth;
    case O::PzModelTable: return PK_P64(GEPhysicalModelTable());
    case O::PzEntries: return PK_P64(PK->mEntries);
    case O::PzPlanesNew: return PK_P64(new std::vector<GE3DPlane>);
    case O::PzPlanesDelete: delete (std::vector<GE3DPlane>*)p;
        break;
    case O::PzPlanesData: return PK_P64(((std::vector<GE3DPlane>*)p)->data());
    case O::PzIdsClear: ((std::vector<unsigned long>*)p)->clear();
        break;
    case O::PzFrustumPlanes: PK->mViewport.GetFrustrumWorldPlanes(*(const GERectangle*)a[0], *(std::vector<GE3DPlane>*)a[1], gOrthographicView);
        break;
    case O::PzCreateLock: ESVERIFY_AT(TSScheduler::CreateCriticalSection(PK->mLock) == keseOK, 340);
        break;
    case O::PzDestroyLock: TSScheduler::DestroyCriticalSection(PK->mLock);
        break;
    case O::PzSetCapacity: PK->mCapacity = (unsigned long)a[0];
        break;
    case O::PzNewEntries: PK->mEntries = new EEUnitPickerEntry[a[0]];
        break;
    case O::PzDeleteEntries: delete[] PK->mEntries;
        break;
    case O::PzSetOrthographic: PK->mOrthographic = a[0] != 0;
        break;
    case O::PzSetShowHidden: PK->mShowHiddenUnits = (long)a[0];
        break;
    default: return EECore9OpB(inOp, p, a, f);
    }
    return 0;
}

double EEPickOps::OpF(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    case O::PkPixelSize: return gRasterizer->GetPixelSize(PK->mEntries[a[0]], PK->mViewport, PK->mOrthographic);
    default: return EECore9OpBF(inOp, p, a, f);
    }
}

// ------------------------------------------------------------------------- round 11, lane A: the Graphics Thread and the Map

// the C++ calls and members of lane A's bodies in Rust (gamecpp; EeGameCpp's round 11 lane A section) are cases of
// this unit's EEPickOps::Op, EEEffectHost.cpp's EECore9OpB, EEMap.cpp's EECore9OpB2 and EEROUnits.cpp's EERoUnitsOp

// out of line from ee/EEUnitPicker.h (its Rust function headers stay out of it)
EEUnitPicker::EEUnitPicker(unsigned long inCapacity) { ee_gamecpp_pz_construct(this, inCapacity); }
EEUnitPicker::~EEUnitPicker() { ee_gamecpp_pz_destroy(this); }
EEUnit* EEUnitPicker::PickUnit(const GE2DPoint& inPoint, long inPreferResources) { return (EEUnit*)ee_gamecpp_picker_pick(this, &inPoint.mX, inPreferResources, true); }
EEUnit* EEUnitPicker::PickUnitUnreferenced(const GE2DPoint& inPoint, long inPreferResources) { return (EEUnit*)ee_gamecpp_picker_pick(this, &inPoint.mX, inPreferResources, false); }

#undef PK_P64
#undef PK
#undef PK_UN
#undef PK_ENTRY

// ==== EEOrbital.cpp ===============================================================================================
// C:\EEX\Empire Earth\Graphics Thread\EEOrbital.cpp (file name inferred: no __FILE__; named after the class whose members
// it holds, RTTI EEOrbital, declared in ee/EEGraphicObject.h). 0x208c37..0x208e6b (unit map [C], after EESightRings.cpp,
// before EESavedGroup.cpp; edge: two globals chains): the orbiting-part name prefixes, EEOrbital::IsOrbitalModel,
// Init and Update. Unit flags: the exe's module set (provisional names).
// The name tests, the speed and the update are ee_gfx effect_orbit.rs' (the prefixes "orbital_cw_" and "orbital_ccw_",
// any case; the degrees between the prefix and the name's last '_')

// (Update is ee_gfx_orbital_update, called by EEUnitClass.cpp's orbital case)

// out of line from ee/EEGraphicObject.h (its Rust function headers stay out of it)
EEOrbital::EEOrbital(GEModel* inModel) { this->mSpeed = 0.0f; this->mAngle = 0.0f; this->mModel = NULL; ee_gamecpp_ov_orbital_init(this, inModel); }

// out of line from ee/EEGraphics.h (its Rust function headers stay out of it)
EEGraphics::~EEGraphics() { ee_rts_graphics_destruct(this); }

// ==== EEEffectHost.cpp ===========================================================================================
// (a unit of its own until LLE/UI round 6, units.EXTRA_UNITS; its includes follow)
// The effects' world (docs/RUST_PLAN.md R4.4; the graphics + LLE cluster's second round): the effects and their
// manager are Rust objects (ee_gfx effect_obj.rs, ffi_manager.rs); this unit answers what they ask of the C++ world.
// The effects' constructors' weapon points (the units' EECombatEffectWeaponPoint), the C++
// objects an effect holds (its unit, graphic effect, models, graphic objects and sounds: their references, loads and
// releases), the map's tiles and doppelgangers, the answers of the 3D kinds (EeGfxEffectAnswers3D: ee_gfx
// effect_rising.rs and its kinds' modules) and of the 2D ones (EeGfxEffectAnswers2D: effect_2d.rs) that call the
// units, sounds, area effects and the map, the damage controller's tick facts, the goal markers' questions, the TEST
// ONLY captures' file and records, the effects' file over an FSFile, the particles' ground, the quad batches' arrays
// and the battlefield decals' entry points. Since R4.4's twenty-fifth round one file for what was EEE3DRust.cpp and
// EEE2DRust.cpp (the original's 60 effect leaves, deleted round by round), since the second cluster round also for
// EEEffect.cpp, EEEffectManager.cpp and EEGraphicalGoalManager.cpp.
#include <windows.h>
#include <math.h>
#include <utility>

#include "lle/LowLevelEngine.h"
#include "lle/GETextureCoordinate.h"
#include "lle/GETextureManager.h"
#include "lle/GEScreen.h"
#include "lle/GEViewport.h"
#include "lle/GERasterizer.h"
#include "lle/GEMaterial.h"
#include "lle/GEModel.h"
#include "lle/SESoundManager.h"

#include "ee/EmpireEarth.h"
#include "ee/EEMap.h"
#include "ee/EEPlayer.h"
#include "ee/EEWorld.h"
#include "ee/EEPhysics.h"
#include "ee/EEGraphics.h"
#include "ee/EEGameSound.h"
#include "ee/EEGraphicEffect.h"
#include "ee/EEGraphicObject.h"
#include "ee/EECombatFormulas.h"
#include "ee/EEUnitClassKinds.h"
#include "ee/EEDoppelgangerManager.h"
#include "ee/EEGamePreferences.h"
#include "lle/GEModelManager.h"
#include "lle/FSArchive.h"
#include "lle/FSPath.h"
#include "ee/EEDatabaseTables.h"
#include "ee/EEDoppelganger.h"
#include "ee/EESoundObject.h"
#include "ee/EEUGRust.h"
#include "ee/EEAEManager.h"
#include "ee/EESaveGameFiles.h"
#include "rust/game/gamecpp.h"

// The effects' meshes built in Rust (rust/crates/ee_render/src/gfx mesh.rs: the farm's, the volcano's) are stored
// into a model's vertex and polygon arrays. Each record says which values its builder set; only those are stored
// (the builders' later writes to a slot already won in Rust, as they did in the arrays): the raster table's store_mesh
// into inModel's first vertex and polygon arrays.
static void EEStoreMesh(GEModel* inModel, const EeGfxMeshVertex* inVertices, size_t inVertexCount,
                        const EeGfxMeshTriangle* inTriangles, size_t inTriangleCount)
{
    GEVertexArray* theVertices = inModel->GetVertexArray(0);
    for (unsigned long i = 0; i < inVertexCount; i++) {
        const EeGfxMeshVertex& v = inVertices[i];
        if (v.set & EE_GFX_MESH_POINT)
            theVertices->SetPoint(GE3DPoint(v.point.mX, v.point.mY, v.point.mZ), i);
        if (v.set & EE_GFX_MESH_NORMAL)
            theVertices->SetNormal(GEVector(v.normal.mX, v.normal.mY, v.normal.mZ), i);
        if (v.set & EE_GFX_MESH_COORD)
            theVertices->SetTextureCoordinate(GETextureCoordinate(v.coord.u, v.coord.v), i);
        if (v.set & EE_GFX_MESH_COLOR)
            theVertices->SetColor(GEColor(v.color.red, v.color.green, v.color.blue), i);
        if (v.set & EE_GFX_MESH_OPACITY)
            theVertices->SetOpacity(v.opacity, i);
    }
    GEPolygonArray* thePolygons = inModel->GetPolygonArray(0);
    for (unsigned long i = 0; i < inTriangleCount; i++) {
        const EeGfxMeshTriangle& t = inTriangles[i];
        if (t.set) {
            thePolygons->SetVertexIndex1(i, t.v[0]);
            thePolygons->SetVertexIndex2(i, t.v[1]);
            thePolygons->SetVertexIndex3(i, t.v[2]);
        }
    }
}

class EEComplexUnit;
// 0x23cee2 (EERenderLists.h): the unit's draw opacity (the farm's)

// the classes are not standard-layout; offsetof of a non-virtual base's member is the member's place in every object
#if defined(__clang__)
#pragma clang diagnostic ignored "-Winvalid-offsetof"
#endif

// The effects' layout, world and manager world: gamecpp fx_world.rs (EECore9OpB's round 11 cases below) registers them before
// main; the physical model's scale and frame are GEPhysicalModel's friend's (here)
void EEGfxObjectLayoutRegister()
{
    ee_gamecpp_fw_register(offsetof(EEComplexUnit, mPhysicalModel) + offsetof(GEPhysicalModel, mScale), offsetof(EEComplexUnit, mPhysicalModel) + offsetof(GEPhysicalModel, mFrame));
}

namespace {
const bool kRegistered = (EEGfxObjectLayoutRegister(), true);
}

// the weather storms' (EEEMStorm's): every tile one step towards its place around the new centre, the storm
// recentred on the terrain there; the tiles' bounds (gamecpp ro_views.rs over ee_gfx effect_storm.rs)
void EEEffect::Move(const U2DPoint<long>& inCenter, U2DRectangle<long>& outBounds)
{
    ee_gamecpp_fx_storm_move(this, inCenter.mX, inCenter.mY, reinterpret_cast<EeGameCppTileBounds*>(&outBounds));
}

U2DPoint<long> EEEffect::GetCenterPoint() const
{
    return U2DPoint<long>(this->mRecord->storm.center_x, this->mRecord->storm.center_y);
}

// The quad batches' arrays (the camera batch's vertices 0x4e8db8, the ground batch's 0x4e8da8 and their polygons
// 0x4e8df0: two triangles a quad); their textures, counts, alpha references, quads, flushes and draws are ee_gfx
// effect_batch.rs's, the shared plane models (0x4e8df4, 0x4e8df8) too. The GE value classes pass as their mirrors.
static GEVertexArray* sEffectVertices[2];
static GEPolygonArray* sEffectPolygons;

// Places up to N shell-hole decals of the unit's class around a point (ambient effects on; ee_gfx
// effect_placement.rs over the manager's list); the first one renews a decal already on that spot instead, unless
// its scatter roll moves it
void EEPlaceImpactDecal(EEComplexUnit* inUnit, GE3DPoint& inLocation)
{
    ee_gamecpp_fx_place_impact_decal(inUnit, reinterpret_cast<const EeGe3DPoint*>(&inLocation));
}


// ------------------------------------------------------------------------- round 9, lane B: this file's bodies' C++

// the map's cases (EEMap.cpp), then lane C's
int64_t EECore9OpB2(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);

// the C++ calls and members of this file's bodies in Rust (gamecpp; EeGameCpp's lane B section): one statement each
// the constants the Rust names (gamecpp effect_host.rs)
// (its constants are checked against the headers by gamecpp cpp_consts_tests.rs)
static_assert(sizeof(GEColor) == sizeof(EeGfxColor) && sizeof(GEVector) == sizeof(EeGeVector) &&
                  sizeof(EETileCoordinate) == 2 * sizeof(long) && sizeof(GESurfaceDescription) == 9 * sizeof(unsigned long),
              "gamecpp effect_host.rs: the values the Rust passes by address");

#define P64(x) ((int64_t)(intptr_t)(x))
#define FXPT(i) (*(GE3DPoint*)a[i])
#define FXUN ((EEUnit*)p)
#define FXCX ((EEComplexUnit*)p)
#define FXQUAD ((const EeGfxEffectQuad*)a[1])
#define M ((EEMap*)p)

// round 11, lane A: the effects' world tables' layout (gamecpp fx_world.rs)

// where Base sits in a Derived object (a cast of a made-up address: nothing is read)
#define FW_BASE(D, B) ((int64_t)(reinterpret_cast<uintptr_t>(static_cast<B*>(reinterpret_cast<D*>((uintptr_t)0x10000))) - 0x10000))
#define FW_GOBJ(m) offsetof(EEGraphicObject, m)
static_assert(sizeof(std::vector<EETurretPart*>) == 3 * sizeof(void*), "fx_world.rs: a vector is three words");
static_assert(offsetof(EEGraphicEffect, mLinkedEffect3) == offsetof(EEGraphicEffect, mLinkedEffect1) + 2 * sizeof(void*), "the links in order");
static_assert(sizeof(EEEffectHandle) == sizeof(uint32_t) && sizeof(U2DPoint<long>) == 2 * sizeof(long), "fx_world.rs: the handles and tiles");

int64_t EECore9OpB(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    // the storms' map, the terrain under a volcano and a farm
    case O::FxTileTerrainType: return ((EEMapTile*)p)->mTerrainType;
    case O::FxLandRipple: return P64(EEGraphicEffect::Get(kGraphicEffectLandRipple));
    case O::FxWorldPlacedEffect: return gWorld.GetEffectManager()->CreatePlacedEffect(FXPT(0), (EEGraphicEffect*)a[1], NULL);
    case O::FxTerrainColor: *(GEColor*)a[2] = EETerrainTable::Get(gWorld.mMap->mTerrainMesh.GetTextureSetID((unsigned long)a[0], (unsigned long)a[1]))->mColor;
        break;
    case O::FxVertexColor: *(GEColor*)a[3] = gWorld.mMap->GetVertexColor((long)a[0], (long)a[1], (long)a[2]);
        break;
    case O::FxVertexNormal: *(GEVector*)a[2] = *gWorld.mMap->mTerrainMesh.GetVertexNormal((unsigned long)a[0], (unsigned long)a[1]);
        break;
    // the sounds
    case O::FxComputeSound: EEComputeSoundParameters(f[0], FXPT(0), *(float*)a[1], *(float*)a[2], *(float*)a[3], f[1]);
        break;
    case O::FxPlayAnimationSound: return P64(PlayAnimationSound(FXPT(0), (EEGraphicObject*)a[1], 0, (SESMInstanceNode*)a[2], (unsigned long)a[3], a[4] != 0));
    case O::FxPlayNodeNamed: return P64(gSoundManager->PlayAndReturnReferencedNode(((EESoundObject*)p)->GetSampleID(), ((EESoundObject*)p)->GetVolume(), 0.0f, 1.0f, ((EESoundObject*)p)->GetLooping(), (char*)a[0]));
    case O::FxSoundStop: gSoundManager->Stop((SESMInstanceNode*)p, false);
        break;
    case O::FxSoundObjectUnload: ((EESoundObject*)p)->UnloadMedia();
        break;
    case O::FxSoundObjectLoad: ((EESoundObject*)p)->LoadMedia();
        break;
    // the units, their classes, players and goals
    case O::FxCxGetClass: return P64(FXCX->GetClass());
    case O::FxGatePart: return P64(EEUnitClassOfKind<EE_CLASS_KIND_GATE>((EEUnitClass*)p)->GetPart((EEComplexUnit*)a[0], (long)a[1]));
    case O::FxDynComplex: return P64(dynamic_cast<EEComplexUnit*>(FXUN));
    case O::FxIsFoundation: return FXCX->IsFoundation();
    case O::FxCxIsSidePart: return FXCX->GetClass()->IsSidePart(FXCX);
    case O::FxCxTileX: return FXCX->GetTileX();
    case O::FxCxTileY: return FXCX->GetTileY();
    case O::FxUnitTile: return P64(FXUN->mTile);
    case O::FxDoppelgangerGet: return P64(gDoppelgangerManager.GetDoppelganger(static_cast<EETile*>(((EEUnit*)a[0])->mTile), (EEUnit*)a[0], (unsigned long)a[1]));
    case O::FxDoppelgangerIsBuilt: return ((EEDoppelganger*)p)->IsBuilt();
    case O::FxHasDoppelganger: return gDoppelgangerManager.HasDoppelganger((EEMapTile*)p, (EEUnit*)a[0], gWorld.mCurrentPlayer);
    case O::FxUnitOpacity: ee_units_ck_body(EE_UNITS_CK_DO_TRANSLUCENT, (uint64_t)(uintptr_t)FXCX, (uint64_t)a[0], 0, 0);
        break;
    case O::FxGeffObject: return P64(((EEGraphicEffect*)p)->mGraphicObject);
    case O::FxGeffLinked2: return P64(((EEGraphicEffect*)p)->GetLinkedEffect2());
    case O::FxGeffLinked1TagKind: return ((EEGraphicEffect*)p)->GetLinkedEffect1()->mTagPointKind;
    case O::FxQueueGoalCount: return (int64_t)FXCX->mGoalQueues[a[0]].mGoals.size();
    case O::FxQueueGoalAt: return P64(FXCX->mGoalQueues[a[0]].mGoals[a[1]]);
    case O::FxQueueGoalGetAt: return P64(FXCX->mGoalQueues[a[0]].GetGoalAt((unsigned long)a[1]));
    case O::FxLocationGoalCast: return P64(EELocationGoalCast((EEUnitGoal*)p));
    case O::FxLoadGarrisonCast: return P64(EELoadGarrisonGoalCast((EEUnitGoal*)p));
    case O::FxAttackUnitCast: return P64(EEAttackUnitCast((EEUnitGoal*)p));
    case O::FxGoalForcedMove: return ((EEUGRust*)p)->GetIsForcedMove();
    case O::FxGoalAutoWaypoint: return EELocationGoalCast((EEUnitGoal*)p)->GetIsAutoWaypoint();
    case O::FxGoalLocation: ((EEUnitGoal*)p)->GetGoalLocation(FXPT(0));
        break;
    case O::FxGoalLoadContainer: return P64(((EEUGRust*)p)->GetLoadContainer());
    case O::FxGoalAttackTarget: return P64(((EEUGRust*)p)->GetAttackTarget());
    case O::FxCxFnE123D: FXCX->FnE123D();
        break;
    case O::FxCxGetAnimation: return FXCX->GetAnimation();
    case O::FxCxIsCloaked: return FXCX->GetIsCloaked();
    case O::FxCxGetPlayer: return P64(FXCX->GetPlayer());
    case O::FxUnGetHitPoints: return FXUN->GetHitPoints();
    case O::FxUnMaxHitPoints: return FXUN->GetStats()->GetMaxHitPoints();
    case O::FxTileVisibleTo: return ((EEMapTile*)p)->IsVisibleTo((EEPlayer*)a[0]);
    case O::FxTileSeenBy: return ((EEMapTile*)p)->IsSeenBy((EEPlayer*)a[0]);
    case O::FxPlIsAlly: return ((EEPlayer*)p)->IsAlly((EEPlayer*)a[0]);
    case O::FxGroupHasType: return ee_units_group_get((EESelectedGroup*)p, 1, (long)(unsigned long)a[0]) != 0;
    case O::FxGroupUnit: return P64(static_cast<EEComplexUnit*>(ee_units_group_unit(((EESelectedGroup*)p), (unsigned long)a[0])));
    case O::FxGroupNumUnits: return ee_units_group_len((EESelectedGroup*)p);
    case O::FxVisibleBottomLeft: gWorld.GetMap()->mTerrainMesh.GetTerrainVisibleBottomLeftIndices(*(unsigned long*)a[0], *(unsigned long*)a[1]);
        break;
    case O::FxVisibleDimensions: gWorld.GetMap()->mTerrainMesh.GetTerrainVisibleTileDimensions(*(unsigned long*)a[0], *(unsigned long*)a[1]);
        break;
    // the models, their tag points, the weapon point
    case O::FxTagPoints: return P64(((EEModel*)p)->GetTagPoints((unsigned long)a[0], (long)a[1]));
    case O::FxModelTagList: return P64(((EEModel*)p)->mTagPoints[a[0]]);
    case O::FxTagCount: return ((EETagPointList*)p)->GetNumTagPoints();
    case O::FxWeaponPoint: EECombatEffectWeaponPoint((long)a[0], FXCX, (EEModel*)a[1], (EETagPointList*)a[2], a[3] != 0, FXPT(4));
        break;
    // the volcano's image and model
    case O::FxCreateSurface: return gRasterizer->GetScreen(gScreenIndex)->CreateSurface(*(GESurfaceDescription*)a[0], (GESurface**)a[1]);
    case O::FxFindTexture: return ((FSPath*)ee_ge_texman_path(gTextureManager->mRust))->FindFile(UString((const char*)a[0]), *(FSFileSpec**)a[1]);
    case O::FxSurfaceLoadPng: ((GESurface*)p)->Load(*(FSFileSpec*)a[0], kImageFilePNG);
        break;
    case O::FxFileSpecDelete: delete (FSFileSpec*)p;
        break;
    case O::FxSurfaceLock: (long)ee_dx7sf_lock(((GESurface*)p)->mDX7);
        break;
    case O::FxSurfaceMemory: return P64(((GESurface*)p)->GetMemoryAddress());
    case O::FxSurfaceBytesPerRow: return ((GESurface*)p)->GetBytesPerRow();
    case O::FxSurfaceUnlock: (long)ee_dx7sf_unlock(((GESurface*)p)->mDX7);
        break;
    case O::FxSurfaceDereference: ((GESurface*)p)->Dereference();
        break;
    case O::FxCreateVolcanoModel: return P64(gModelManager->CreateModel((unsigned long)a[0], (unsigned long)a[1], 1, 0, 1, 0, "volcano model", 1));
    case O::FxModelReference: ((GEModel*)p)->Reference();
        break;
    case O::FxMaterialPolygonStart: ((GEModel*)p)->GetMaterial(0)->SetPolygonStartingIndex(0, 0);
        break;
    case O::FxMaterialPolygonLength: ((GEModel*)p)->GetMaterial(0)->SetPolygonRangeLength((unsigned long)a[0], 0);
        break;
    case O::FxMaterialVertexStart: ((GEModel*)p)->GetMaterial(0)->SetVertexStartingIndex(0);
        break;
    case O::FxMaterialVertexLength: ((GEModel*)p)->GetMaterial(0)->SetVertexRangeLength((unsigned long)a[0]);
        break;
    case O::FxStoreMesh: EEStoreMesh((GEModel*)p, (const EeGfxMeshVertex*)a[0], (size_t)a[1], (const EeGfxMeshTriangle*)a[2], (size_t)a[3]);
        break;
    case O::FxModelComputeNormals: ee_ge_mod_compute_normals(((GEModel*)p)->mRust);
        break;
    case O::FxModelComputeBounds: ee_ge_mod_compute_bounding_volumes(((GEModel*)p)->mRust);
        break;
    case O::FxModelSetPostTransform: ((GEModel*)p)->SetGraphicsPostModelTransform(*(GETransformation*)a[0]);
        break;
    case O::FxModelPrepare: ee_ge_mod_prepare_transforms(((GEModel*)p)->mRust);
        break;
    case O::FxModelCenter: FXPT(0) = ((GEModel*)p)->GetCenterPoint();
        break;
    case O::FxModelSetTexture: ((GEModel*)p)->GetMaterial(0)->SetTexture(((EEGraphicObject*)a[0])->mTextures[0], gScreenIndex);
        break;
    // the manager's world, the memory files
    case O::FxMemoryLength: ((FSMemoryFile*)p)->GetLength(*(unsigned long*)a[0]);
        break;
    case O::FxMemoryData: return P64(((FSMemoryFile*)p)->GetData());
    // the quad batches' arrays
    case O::FxBatchSetVertex: sEffectVertices[a[0]]->SetVertex(*reinterpret_cast<const GEColor*>(&FXQUAD->color), *reinterpret_cast<const GE3DPoint*>(&FXQUAD->points[a[2]]), *reinterpret_cast<const GEVector*>(&FXQUAD->normal), *reinterpret_cast<const GETextureCoordinate*>(&FXQUAD->coords[a[2]]), FXQUAD->opacities[a[2]], (unsigned long)a[3]);
        break;
    case O::FxBatchPolygonsNew: return P64(sEffectPolygons = gRasterizer->CreatePolygonArray((unsigned long)a[0]));
    case O::FxPolygonSetIndices: ((GEPolygonArray*)p)->SetVertexIndices((unsigned long)a[0], (unsigned long)a[1], (unsigned long)a[2], (unsigned long)a[3]);
        break;
    case O::FxBatchVerticesNew: sEffectVertices[a[0]] = gRasterizer->CreateVertexArray(1, 0x800);
        break;
    case O::FxBatchPolygonsDelete: delete std::exchange(sEffectPolygons, nullptr);
        break;
    case O::FxBatchVerticesDelete: delete std::exchange(sEffectVertices[a[0]], nullptr);
        break;
    // the decals
    // round 11, lane A: the effects' world tables (gamecpp fx_world.rs)
    // the layout ee_gfx effect_reads.rs and gobj_media.rs read
    case O::FwLayGobjFields: return FW_BASE(EEGraphicObject, EeDataGraphicObjectFields);
    case O::FwLayGobjModels: return FW_GOBJ(mModels);
    case O::FwLayGobjTextures: return FW_GOBJ(mTextures);
    case O::FwLayGobjTagPoints: return FW_GOBJ(mTagPoints);
    case O::FwLayGobjTags: return FW_GOBJ(mTags);
    case O::FwLayGobjModel: return FW_GOBJ(mModel);
    case O::FwLayGobjDefaultPoint: return FW_GOBJ(mDefaultPoint);
    case O::FwLayGobjTopPoint: return FW_GOBJ(mTopPoint);
    case O::FwLayGobjTurretParts: return FW_GOBJ(mTurretParts);
    case O::FwLayGobjOrbitals: return FW_GOBJ(mOrbitals);
    case O::FwLayTurretPartModel: return offsetof(EETurretPart, mModel);
    case O::FwLayOrbitalModel: return offsetof(EEOrbital, mModel);
    case O::FwLayOrbitalSpeed: return offsetof(EEOrbital, mSpeed);
    case O::FwLayOrbitalAngle: return offsetof(EEOrbital, mAngle);
    case O::FwLayGeffectFields: return FW_BASE(EEGraphicEffect, EeDataGraphicEffectFields);
    case O::FwLayGeffectObject: return offsetof(EEGraphicEffect, mGraphicObject);
    case O::FwLayGeffectLinked: return offsetof(EEGraphicEffect, mLinkedEffect1);
    case O::FwLayComplexTurretAngles: return offsetof(EEComplexUnit, mTurretAngles);
    case O::FwLayStatsModel: return offsetof(EEUnitClassUpgrade, mModel);
    case O::FwLayGobjFileName: return FW_GOBJ(mFileName);
    case O::FwLayGobjTextureName: return FW_GOBJ(mTextureName);
    case O::FwLayGobjShadowModelName: return FW_GOBJ(mShadowModelName);
    case O::FwLayGobjShadowTextureName: return FW_GOBJ(mShadowTextureName);
    case O::FwLayGobjModelNames: return FW_GOBJ(mModelNames);
    case O::FwLayGobjTextureNames: return FW_GOBJ(mTextureNames);
    case O::FwLayGobjTexture: return FW_GOBJ(mTexture);
    case O::FwLayGobjShadowModel: return FW_GOBJ(mShadowModel);
    case O::FwLayGobjShadowTexture: return FW_GOBJ(mShadowTexture);
    case O::FwLayGobjSounds1: return FW_GOBJ(mSounds1);
    case O::FwLayGobjSounds2: return FW_GOBJ(mSounds2);
    case O::FwLayGobjBar: return FW_GOBJ(mBar);
    case O::FwLayGobjMediaUse: return FW_BASE(EEGraphicObject, EeDataMediaUse);
    case O::FwLayGeffectNumLoads: return offsetof(EEGraphicEffect, mNumLoads);
    // the effects' world: the units, graphic effects, models and media
    case O::FwUnitRef: ((EEUnit*)p)->Reference();
        break;
    case O::FwUnitDeref: ((EEUnit*)p)->Dereference();
        break;
    case O::FwGeffRef: ((EEGraphicEffect*)p)->Reference();
        break;
    case O::FwGeffDeref: ((EEGraphicEffect*)p)->Dereference();
        break;
    case O::FwGeffLoad: ((EEGraphicEffect*)p)->Load(a[0] != 0);
        break;
    case O::FwGeffUnload: ((EEGraphicEffect*)p)->Unload();
        break;
    case O::FwGeffMedia: return P64(static_cast<EEGraphicObject*>(static_cast<EEMedia*>(ee_preload_effect_media(((EEGraphicEffect*)p)))));
    case O::FwGeffGet: return P64(EEGraphicEffect::Get((uint32_t)a[0]));
    case O::FwGeffCount: return (uint32_t)EEGraphicEffect::GetCount();
    case O::FwModelDeref: ((GEModel*)p)->Dereference();
        break;
    case O::FwMediaLoad: return (int32_t)((EEGraphicObject*)p)->LoadMedia();
    case O::FwMediaUnload: ((EEGraphicObject*)p)->UnloadMedia();
        break;
    case O::FwUnitDamaged: ((EEUnit*)p)->mUnitClass->UnitDamaged(((EEUnit*)p)->mComplexUnit, NULL, 0);
        break;
    case O::FwMapEffectRegions: return P64(((EEMap*)p)->mEffectRegions);
    case O::FwViewport: return P64(&gViewport);
    case O::FwScreen: return (uint32_t)(a[0] != 0 ? gGamePreferences.mSettings.GetScreenID() : gScreenIndex);
    // the answers of the 3D and 2D kinds
    case O::FwDoppelgangerAny: return gDoppelgangerManager.HasDoppelganger(static_cast<EETile*>(((EEUnit*)p)->mTile), (EEUnit*)p) == true;
    case O::FwCxSetScaledModel: ee_units_cu_tiny(EE_UNITS_CU_T_DO_SET_SCALED_MODEL, ((EEComplexUnit*)p), (GEModel*)a[0], 0, 0, 0.0f, 0.0f, 0.0f);
        break;
    case O::FwTileBlocked: return gWorld.IsTileBlocked((int32_t)a[0], (int32_t)a[1]);
    case O::FwAreaEffect: return gAEManager.HasEffect((int32_t)a[0], f[0], f[1], (uint32_t)a[1], false, &((EEComplexUnit*)p)->mAreaEffects);
    case O::FwGlowRows: return (uint32_t)gWorld.GetMap()->mTerrainMesh.GetNumVisibleTileRows();
    // the manager's world, the memory files, the effects' file
    case O::FwManagerRust: return P64(gWorld.mEffectManager != NULL ? gWorld.mEffectManager->mRust : (EeGfxEffectManager*)NULL);
    case O::FwMemoryNew: return P64(static_cast<FSFile*>(new FSMemoryFile));
    case O::FwMemoryRewind: static_cast<FSMemoryFile*>((FSFile*)p)->SetPosition(0, kFileOriginBegin, false);
        break;
    case O::FwMemoryDelete: delete static_cast<FSMemoryFile*>((FSFile*)p);
        break;
    case O::FwSaveMajor: return kSaveGameMajorVersion;
    case O::FwSaveMinor: return kSaveGameMinorVersion;
    case O::FwReadU32: return ((FSFile*)p)->Read(*(uint32_t*)a[0]);
    case O::FwReadI32: return ((FSFile*)p)->Read(*(int32_t*)a[0]);
    case O::FwWriteU32: return ((FSFile*)p)->Write(*(const uint32_t*)a[0]);
    case O::FwWriteI32: return ((FSFile*)p)->Write(*(const int32_t*)a[0]);
    case O::RrBatchDraw: return (int32_t)gRasterizer->Draw(*sEffectPolygons, (uint32_t)a[1] / 2, *sEffectVertices[a[0]], (uint32_t)a[1], (GETexture*)p, gScreenIndex, gOrthographicView);
    default: return EECore9OpB2(inOp, p, a, f);
    }
    return 0;
}

double EEPWorldOpF(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);   // EEPWorldHelper.cpp
double EECore9OpBF(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    case O::FxGeffParam2: return ((EEGraphicEffect*)p)->GetParam2();
    // round 11, lane A (gamecpp fx_world.rs)
    case O::FwTickSeconds: return gPhysics->GetTickSeconds();
    case O::FwTickTime: return gPhysics->GetTickTime();
    case O::FwWorldSpeed: return gWorld.GetGameSpeed();
    case O::FwGameClock: return gPhysics->GetGameClock();
    case O::FwMeshGetZ: return ((EEMap*)p)->mTerrainMesh.GetZ((int32_t)a[0], (int32_t)a[1]);
    case O::MpViewHalfWidth: return gViewport.GetHalfWidth();
    case O::MpViewXCenter: return gViewport.GetXCenter();
    case O::MpViewYCenter: return gViewport.GetYCenter();
    case O::MpViewFrontClip: return gViewport.GetFrontClippingDistance();
    case O::MpViewRearClip: return gViewport.GetRearClippingDistance();
    case O::TlHeight: return ((EETile*)p)->GetHeight();
    case O::TlMapTileSize: return gMapTileSize;
    case O::TlMeshZ: return ((EEMap*)p)->mTerrainMesh.GetZ((long)a[0], (long)a[1]);
    default: return EEPWorldOpF(inOp, p, a, f);
    }
}

// out of line from ee/EEEffectManager.h (its Rust function headers stay out of it)
long EEEffectManager::Load(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& inFile) { return ee_gamecpp_fw_load(this->mRust, &inFile, inMajorVersion, inMinorVersion); }
long EEEffectManager::Save(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& outFile) { return ee_gamecpp_fw_save(this->mRust, &outFile, inMajorVersion, inMinorVersion); }
long EEEffectManager::CreateUnitEffect(EEUnit* inUnit, EEGraphicEffect* inEffect, EEEffectHandle* outHandle, bool inKeepsUnit, long inTagPoint, long inGoalIndex) { return ee_gamecpp_fw_unit_effect(this->mRust, inUnit, inEffect, reinterpret_cast<uint32_t*>(outHandle), inKeepsUnit, inTagPoint, inGoalIndex); }
long EEEffectManager::CreateEffectBetweenUnits(EEUnit* inFrom, EEUnit* inTo, EEGraphicEffect* inEffect, EEEffectHandle* outHandle) { return ee_gamecpp_fw_between_units(this->mRust, inFrom, inTo, inEffect, reinterpret_cast<uint32_t*>(outHandle)); }
long EEEffectManager::CreateEffect(EEUnit* inUnit, const GE3DPoint& inLocation, EEGraphicEffect* inEffect, EEEffectHandle* outHandle, long inGoalIndex) { return ee_gamecpp_fw_unit_to_point(this->mRust, inUnit, reinterpret_cast<const EeGe3DPoint*>(&inLocation), inEffect, reinterpret_cast<uint32_t*>(outHandle), inGoalIndex); }
long EEEffectManager::CreatePlacedEffect(const GE3DPoint& inLocation, EEGraphicEffect* inEffect, EEEffectHandle* outHandle) { return ee_gamecpp_fw_placed(this->mRust, reinterpret_cast<const EeGe3DPoint*>(&inLocation), inEffect, reinterpret_cast<uint32_t*>(outHandle)); }
long EEEffectManager::CreateWeatherEffect(const std::vector<EETileCoordinate>& inTiles, EEGraphicEffect* inEffect, EEEffectHandle* outHandle) { return ee_gamecpp_fw_weather(this->mRust, reinterpret_cast<const long*>(inTiles.data()), inTiles.size(), inEffect, reinterpret_cast<uint32_t*>(outHandle)); }
