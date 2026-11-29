// C:\EEX\RTS Engine\Graphics\RTSMouse.cpp (__FILE__ 0x4beb70). The mouse (RTTI RTSMouse, vtable 0x441c74). LLE
// round 8: the bodies are Rust (rust/crates/ee_game/src/rts/mouse.rs: the construction, the pointer loads with the
// texture pack's, Load, Update, the frame's start and end; the frame itself is ee_render gfx mouse_frame.rs); the
// members forward, and the shims below are the C++ calls those bodies make (one statement each). The original's
// addresses and the bodies' history: git history before LLE round 8.
#include <windows.h>
#include <stdio.h>
#include <stdlib.h>

#include "lle/LowLevelEngine.h"
#include "platform/PlatWindow.h"
#include "lle/GEColor.h"
#include "lle/GESurface.h"
#include "lle/GETextureManager.h"
#include "lle/GEScreen.h"
#include "lle/FSArchive.h"
#include "lle/FSPath.h"
#include "lle/Input System.h"
#include "GEWindow.h"

#include "ee/RTSMouse.h"
#include "rust/render/ge.h"
#include "rust/render/dx7.h"
#include "rust/render/gfx.h"
static_assert(sizeof(GE2DPoint) == sizeof(EeGe2DPoint) && sizeof(GERectangle) == sizeof(EeGeRectangle), "GE mirrors");
static_assert(sizeof(GEVideoMode) == sizeof(EeRtsVideoMode) && sizeof(GESurfaceDescription) == sizeof(EeGeSurfaceDescription), "mirrors");

// 0x5297a8: the pointer textures' transparent colour (blue)
static GEColor sTransparencyColor(0.0f, 0.0f, 1.0f);

// The frame's surface calls (ee_gfx mouse_frame.rs)
static uint32_t EEMouseWidth(void* inSurface) { return (uint32_t)static_cast<GESurface*>(inSurface)->GetWidth(); }
static uint32_t EEMouseHeight(void* inSurface) { return (uint32_t)static_cast<GESurface*>(inSurface)->GetHeight(); }
static int32_t EEMouseCopy(void* inFrom, void* inTo, const EeGeRectangle* inSource, const EeGeRectangle* inDestination,
                           bool inTransparent)
{
    GERectangle theSource = *reinterpret_cast<const GERectangle*>(inSource);   // CopyTo takes non-const references
    GERectangle theDestination = *reinterpret_cast<const GERectangle*>(inDestination);
    return (int32_t)(long)ee_dx7sf_copy_to(static_cast<GESurface*>(inFrom)->mDX7, static_cast<GESurface*>(inTo), reinterpret_cast<const float*>(&theSource), reinterpret_cast<const float*>(&theDestination), inTransparent);
}
static void EEMouseReference(void* inSurface) { static_cast<GESurface*>(inSurface)->Reference(); }
static void EEMouseDereference(void* inSurface) { static_cast<GESurface*>(inSurface)->Dereference(); }
static const EeGfxMouseSurfaces kMouseSurfaces = {EEMouseWidth, EEMouseHeight, EEMouseCopy, EEMouseReference,
                                                  EEMouseDereference};


// the locks (Rust), then the frame
RTSMouse::~RTSMouse()
{
    ee_rts_mouse_destruct(this);
    ee_gfx_mouse_frame_free(this->mFrame);
}
void RTSMouse::SaveUnder(GESurface* inSurface, const GE2DPoint& inOrigin) { (long)ee_gfx_mouse_frame_call(this->mFrame, &kMouseSurfaces, 1, inSurface,
                                   reinterpret_cast<const EeGe2DPoint*>((&inOrigin)), (uint32_t)this->mPointer,
                                   (uint32_t)this->mOverlay, false); }
long RTSMouse::RestoreUnder(GESurface* inSurface, const GE2DPoint& inOrigin, bool inIsWindowed) { return (long)ee_gfx_mouse_frame_call(this->mFrame, &kMouseSurfaces, 3, inSurface,
                                   reinterpret_cast<const EeGe2DPoint*>((&inOrigin)), (uint32_t)this->mPointer,
                                   (uint32_t)this->mOverlay, inIsWindowed); }
void RTSMouse::Draw(GESurface* inSurface, const GE2DPoint& inOrigin) { (long)ee_gfx_mouse_frame_call(this->mFrame, &kMouseSurfaces, 2, inSurface,
                                   reinterpret_cast<const EeGe2DPoint*>((&inOrigin)), (uint32_t)this->mPointer,
                                   (uint32_t)this->mOverlay, false); }
// the pointer textures, both save-under surfaces and the frame's pointer released; 0
long RTSMouse::Release()
{
    (long)ee_gfx_mouse_frame_call(this->mFrame, &kMouseSurfaces, 6, NULL,
                                   reinterpret_cast<const EeGe2DPoint*>(NULL), (uint32_t)this->mPointer,
                                   (uint32_t)this->mOverlay, false);
    return 0;
}

// The shims mouse.rs calls (MouseCpp)
extern "C" {
EeRtsMouseFields* ee_rtsmcpp_fields(RTSMouse* inMouse) { return inMouse; }
void** ee_rtsmcpp_render_lock_slot(RTSMouse* inMouse) { return reinterpret_cast<void**>(&inMouse->mRenderLock); }
void** ee_rtsmcpp_input_lock_slot(RTSMouse* inMouse) { return reinterpret_cast<void**>(&inMouse->mInputLock); }
GE2DPoint* ee_rtsmcpp_position(RTSMouse* inMouse) { return &inMouse->mPosition; }
GERectangle* ee_rtsmcpp_bounds(RTSMouse* inMouse) { return &inMouse->mBounds; }
long ee_rtsmcpp_frame_call(RTSMouse* inMouse, uint32_t inOp, GESurface* inSurface, const GE2DPoint* inOrigin, bool inFlag) { return (long)ee_gfx_mouse_frame_call(inMouse->mFrame, &kMouseSurfaces, inOp, inSurface,
                                   reinterpret_cast<const EeGe2DPoint*>(inOrigin), (uint32_t)inMouse->mPointer,
                                   (uint32_t)inMouse->mOverlay, inFlag); }
void** ee_rtsmcpp_slot(RTSMouse* inMouse, unsigned long inIndex) { return reinterpret_cast<void**>(reinterpret_cast<GESurface**>(ee_gfx_mouse_frame_slot(inMouse->mFrame, (uint32_t)inIndex))); }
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
void ee_rtsmpcpp_mouse_position(RTSMouse* inMouse, EeGe2DPoint* outPosition) { *reinterpret_cast<GE2DPoint*>(outPosition) = inMouse->mPosition; }
bool ee_rtsmpcpp_full_screen(GESurface* inSurface) { return ee_dx7sc_flag(static_cast<const GEScreen*>(inSurface->GetParentScreen())->mDX7, 1); }
void ee_rtsmpcpp_client_origin(GEWindow* inWindow, EeGe2DPoint* outOrigin) { *reinterpret_cast<GE2DPoint*>(outOrigin) = inWindow->GetClientOrigin(); }
void ee_rtsmpcpp_mouse_restore_at(RTSMouse* inMouse, GESurface* inSurface, const EeGe2DPoint* inOrigin) { inMouse->RestoreUnder(inSurface, *reinterpret_cast<const GE2DPoint*>(inOrigin), false); }
void ee_rtsmpcpp_mouse_save_at(RTSMouse* inMouse, GESurface* inSurface, const EeGe2DPoint* inOrigin) { inMouse->SaveUnder(inSurface, *reinterpret_cast<const GE2DPoint*>(inOrigin)); }
void ee_rtsmpcpp_mouse_draw_at(RTSMouse* inMouse, GESurface* inSurface, const EeGe2DPoint* inOrigin) { inMouse->Draw(inSurface, *reinterpret_cast<const GE2DPoint*>(inOrigin)); }
}
