// Window manager: windows, focus, event queue and timers, modal dialogs, popups, fonts and image caches
// UNIT-FLAGS: -O2 -MD -GR -GX -DEE_DINKUM_SXL233
#include <windows.h>
#include <string>
#include <list>
#include <vector>
#include <map>
#include "lle/LowLevelEngine.h"
#include "ee/wonapi/WONLobbyPlatform.h" // CreateNativeWindow
#include "rust/won_gui/gamewin.h"
#include <string.h>
#include <set>
#include "ee/wonapi/WONLobbyStretchImage.h"
#include "lle/GETextureManager.h"
#include <stdlib.h>
#include <stddef.h>
#include "ee/wonapi/WONGUIDraw.h"
#include <cstdio>
#include <exception>
#include "ee/wonapi/WONLobbyConfig.h"
#include "ee/wonapi/WONLobbyImageButton.h"
#include "ee/wonapi/WONLobbyRoomServer.h"
#include "ee/wonapi/WONGUIShell.h"
#include "rust/won_gui/guireg.h"
#include "rust/won_gui/cfgkind.h"
#include "rust/won_gui/compcfg.h"
#include "rust/won_gui/shell.h"
#include "rust/won_gui/skinobj.h"
#include "rust/won_gui/cfgload.h"
#include "rust/won_gui/cfgcomp.h"
#include "rust/won_gui/cfgset.h"
#include "rust/won_gui/cfgtab.h"
#include "rust/won_gui/cfgbody.h"
#include <ctype.h>
#include <deque>
#include <algorithm>
#include <cctype>
#include "ee/wonapi/WONLobbyRichText.h"
#include <stdio.h>
#include "rust/won_gui/shell_msgbox.h"
#include "ee/wonapi/WONLobbyMSSkinImage.h"
using namespace WONAPI;
// The popup stack, the modal dialog, the message loop, focus and the caches are ee_won's Rust manager (wmobj.rs,
// wmcache.rs; R6 WON round 33); the window set, the event list, the timers, the broadcasts, the event loop and the
// screen resolution are its wmloop.rs (round 34). This unit keeps the colour scheme, the decoders, the font
// helpers and the forwarders.
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Winvalid-offsetof"
static_assert(sizeof(WONRectangle) == sizeof(EeWonRect4) && sizeof(PopupParams) == sizeof(EeWonWmPopup) &&
              offsetof(PopupParams, mOwnerComponent) == offsetof(EeWonWmPopup, owner) &&
              offsetof(PopupParams, mFlags) == offsetof(EeWonWmPopup, flags) && offsetof(PopupParams, my) == offsetof(EeWonWmPopup, y) &&
              offsetof(PopupParams, mAvoidRect) == offsetof(EeWonWmPopup, avoid) && offsetof(WindowEventBase, mRec) == EE_WON_WM_EVENT_REC_AT,
              "wmobj.rs reads a WONRectangle as EeWonRect4 and PopupParams as EeWonWmPopup (DoPopup, AdjustPopupPosition)");
#pragma clang diagnostic pop
// R6 WON rounds 33-34: the Rust manager's calls out (EeWonGuiOp's Wm* ops; rust/crates/ee_won_gui/src/wmobj.rs,
// wmloop.rs)
typedef EeWonGuiOp Op;

// the pictures and attributes a run of ops shares (guisplit.rs wm_op: the original's locals)
static SmartPtr<NativeImage> sHostImage;
static SmartPtr<RawImage> sHostRaw;
static ImageAttributes sHostAttr;
static SmartPtr<Font> sHostFont; // WmDefaultWindowFont's local

extern "C" intptr_t ee_won_guicpp_wm_call(void* inWm, EeWonGuiOp op, intptr_t a, intptr_t b, intptr_t c, intptr_t d)
{
    WindowManager* t = (WindowManager*)inWm;
    switch (op) {
    // (a component's calls, its two virtuals among them, are wmobj.rs game_comp's: R6 WON GUI rounds 37, 40; the
    // clock, the screen, the input record, the signal, the new window's settings and the resolution gamewin.rs
    // wm_game_op's, round 48)
    case Op::WmDecodeKeep: sHostImage = t->mImageDecoder.Decode((DisplayContext*)a, std::string((const char*)b, (size_t)c).c_str()); return 0;
    case Op::WmHostImage: return (intptr_t)sHostImage.get();
    case Op::WmHostImageClear: sHostImage = SmartPtr<NativeImage>(); return 0;
    case Op::WmDecodeRawKeep: sHostRaw = t->mImageDecoder.DecodeRaw(std::string((const char*)a, (size_t)b).c_str()); return 0;
    case Op::WmHostRaw: return (intptr_t)sHostRaw.get();
    case Op::WmHostRawClear: sHostRaw = SmartPtr<RawImage>(); return 0;
    case Op::WmImageAttributes: return t->mImageDecoder.GetImageAttributes(std::string((const char*)a, (size_t)b).c_str(), sHostAttr) ? 1 : 0;
    case Op::WmNewDelayImage: return (intptr_t)WONImageNew(ee_won_image_new_delay(WONImageHost, (const uint8_t*)a, (size_t)b, sHostAttr.mWidth, sHostAttr.mHeight));
    case Op::WmNextEvent: t->GetNextEvent(); return 0;
    // (an event's type, window and input record and an input event's delivery are guisplit.rs's over its record,
    // the window's calls gamewin.rs's: R6 WON GUI round 38)
    case Op::WmEvent: if ((EeWonWmEvent)a == EeWonWmEvent::Deliver) ((WindowEventBase*)b)->Deliver(); return 0;
    // the statements of the new popup window, the default window font, the resolution and the size events
    // (guisplit.rs composes them: R6 WON round 33)
    case Op::WmNativeWindowNew: return (intptr_t)CreateNativeWindow();
    case Op::WmFontKeep: sHostFont = t->GetDefaultWindow()->GetFont(FontDescriptor("Tahoma", 0, 8)); return 0;
    case Op::WmHostFont: return (intptr_t)sHostFont.get();
    case Op::WmHostFontClear: sHostFont = SmartPtr<Font>(); return 0;
    default: return 0;
    }
}

// R6 WON GUI round 35: the platform manager (the port's PlatWindowManager.cpp, folded into WindowManager; its calls
// on the windows and the platform are gamewin.rs plat_wm_op's since round 48)
static_assert(sizeof(PlatInputEvent) == sizeof(EeWonPlatEvent), "platwm.rs reads PlatInputEvent as EeWonPlatEvent");

// the platform's cursor calls (cursorobj.rs's platform cursors)
static const EeWonPlatCursorFns kCursorFns = {(void (*)(uint32_t))PlatCursorSetSystem, PlatCursorCreate, PlatCursorSet,
                                              PlatCursorDestroy};

// Creates the window manager: becomes the default manager, sets standard colours. The original registered BMP and
// WIM decoders here; the port reads PNG and JPEG pictures only (D9; the lobby's game code registers both), so they
// went (round 18)
WindowManager::WindowManager() {
    this->mWmObj.p = ee_won_wm_new(this, ee_won_gui_wm_game);
    WindowManager::mThreadId=PlatCurrentThreadId();
    WindowManager::mDefaultWindowManager=this;
    this->WmSet(EeWonWmField::LastTimerTick, (intptr_t)(uint32_t)WONTickCount());
    this->mColorScheme=new ColorScheme;
    ee_won_wm_standard_colors((uint32_t*)this->mColorScheme->mColors); // InitColorScheme (0x32c230): wmobj.rs's table
    // the platform manager and the standard cursors: the WON hand from its bits, the others the system's
    this->mRust = ee_won_plat_wm_new(this, NULL);
    ee_won_wm_bind(this, this->mWmObj.p, this->mRust, WONImageHost); // the windows' Rust parts call it directly (gamewin.rs)
    this->mEventForward = NULL;
    ee_won_cursor_install_standard(ee_won_cursor_game_host, &kCursorFns);
    // The window set, the events, the timers, the broadcasts and the screen state start empty in the Rust manager
    // (wmloop.rs); the original left the image cache count and the full-screen size unset
}

// Destroys the window manager after closing every open window
WindowManager::~WindowManager()
{
    this->CloseAllWindows();
    this->Call(EeWonPlatWmCall::UnregisterAll);
    ee_won_plat_wm_free(this->mRust);
    this->mRust = NULL;
    ee_won_wm_bind(this, this->mWmObj.p, NULL, WONImageHost);
}

// The default font with another style and, when the size is positive, another size, from the default window
Font* WindowManager::GetDefaultFontMod(int inStyle, int inSize)
{
    return this->GetDefaultWindow()->GetFont(FontDescriptor(this->GetDefaultFont()->mDescriptor.mFace, inStyle, inSize > 0 ? inSize : this->GetDefaultFont()->mDescriptor.mSize)).get();
}

// Decodes an image file for the default window's display context; NULL when there is no window
SmartPtr<NativeImage> WindowManager::DecodeImage(const char *theFilePath)
{
    Window* aWindow = this->GetDefaultWindow();
    return aWindow == NULL ? SmartPtr<NativeImage>() : this->DecodeImage(aWindow->mDisplayContext.get(), theFilePath);
}

// Class statics: the default window manager and the GUI thread id (constant-initialised)
WindowManager* WindowManager::mDefaultWindowManager = NULL;
DWORD WindowManager::mThreadId = 0;

// the host behind the game's (guisplit.rs ee_won_gui_wm_game)
[[maybe_unused]] static const bool sSplitWmHost = (ee_won_gui_split_register(EeWonGuiSplitHost::Wm, ee_won_guicpp_wm_call), true);

// the platform's calls of an event pass (platloop.rs ee_won_plat_wm_next_event)
const EeWonPlatLoopFns WindowManager::kLoopFns = {(int32_t (*)(void*, uint32_t))PlatWindowWaitEvent, PlatTimeMilliseconds64,
                                                 PlatSleep};

// (the cursors' host is cursorobj.rs ee_won_cursor_game_host: their handles Rust-made, R6 WON GUI round 49)

// ---- PlatNativeImage.cpp until R6 WON GUI round 39
// The WONAPI GUI's images on the platform layer (WONLobbyPlatform.h): the images' host, icons, cursors and
// DisplayContext::CreateImage. Replaces the GDI backend's MSNativeImage.cpp, MSRawImage.cpp and DisplayContext.cpp.
// R6 WONLobby round 24: the images themselves (the native images in software surfaces, their masks, the raw images'
// conversions, the texture pack's copies) are ee_won_gui's imgobj.rs; this is what they ask of the C++
// (WONImageHost: references, the handles, the surfaces, display contexts and Graphics, the draw plans' run).

namespace WONAPI {

void WONImageThrow(int inStatus) { FileReaderCheck(inStatus); }

// imgobj.rs reads a handle's mRust and a context's members in place (R6 WON GUI round 38)
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Winvalid-offsetof"
static_assert(offsetof(Image, mRust) == EE_WON_IMAGE_RUST_AT && offsetof(DisplayContext, mSurface) == EE_WON_CONTEXT_AT &&
              offsetof(DisplayContext, mGraphics) == EE_WON_CONTEXT_AT + sizeof(void*) &&
              offsetof(DisplayContext, mPixelScale) == EE_WON_CONTEXT_AT + 2 * sizeof(void*),
              "imgobj.rs's EeWonDisplayContextRec");
#pragma clang diagnostic pop

intptr_t WONImageHost(EeWonImageHost op, intptr_t a, intptr_t b, intptr_t c, intptr_t d)
{
    typedef EeWonImageHost H;
    switch (op) {
        // (a new image's handle is imgobj.rs's in the game: R6 WON round 52)
        // (a Graphics' translation, context, plan and image draw, its making and freeing are gfxrun.rs's: R6 WON GUI
        // round 39)
        // (the surface is the Rust image's own: no SurfaceBase, R6 WON GUI round 36; the context is Rust-made,
        // gfxrun.rs image_host_op, round 49)
        // (a blank offscreen image and the default window's decode are gamewin.rs image_game_op's: R6 WON round 52)
        case H::PackShift:
            return WindowManager::GetDefaultWindowManager() != NULL ? (intptr_t)GETextureManager::GetTexturePackLogicalShift() : 0;
        default: break;
    }
    return 0;
}

} // namespace WONAPI

// ---- Window.cpp until R6 WON GUI round 41
// Window (R6 WON round 32): the Rust Window's calls out (rust/crates/ee_won_gui/src/winobj.rs, EeWonGuiOp's Win* ops), its
// constructor and destructor, and the methods over the members that stay C++ (the fonts, the images). The original's
// Window.cpp (the input dispatch, the cursor, the resize, closing, centring, the child windows) is the Rust object.

typedef EeWonGuiOp Op;

// the font a run of ops shares (winobj.rs get_font: the original's local SmartPtr)
static SmartPtr<Font> sWinHostFont;

extern "C" intptr_t ee_won_guicpp_win_call(void* inWin, EeWonGuiOp op, intptr_t a, intptr_t b, intptr_t c, intptr_t d)
{
    Window* t = (Window*)inWin;
    switch (op) {
    // (the offscreen image is gamewin.rs's: R6 WON GUI round 40; the clock, the close test and the cursors
    // gamewin.rs win_op's, round 48)
    case Op::WinPlatformFont: sWinHostFont = t->PlatformGetFont(*(const FontDescriptor*)a); return 0;
    case Op::WinHostFont: return (intptr_t)sWinHostFont.get();
    case Op::WinHostFontClear: sWinHostFont = SmartPtr<Font>(); return 0;
    default: return 0;
    }
}

// R6 WON GUI round 35: the platform window (the port's PlatGUIWindow.cpp, folded into Window); its calls on the
// shell are gamewin.rs plat_win_op's (the display context Rust-made: its host went, R6 WON GUI round 49)

// Creates a closed window on the default window manager with a new root container and the title "Sierra App" (the
// Rust window: closed, hidden, no parent, the mouse outside, sizes 0..64000)
Window::Window()
{
	this->mWinObj.p = ee_won_win_new(this, ee_won_guicpp_win_call);
	this->mManager = WONAPI::WindowManager::GetDefaultWindowManager();
	this->mRoot = new RootContainer(this);
	this->mRust = ee_won_plat_win_new(this, ee_won_plat_win_game_host);
	// its Rust parts call each other directly (gamewin.rs; R6 WON GUI round 37)
	ee_won_win_bind(this, this->mWinObj.p, this->mRust, static_cast<Component*>(this->mRoot.get()), this->mRoot->mRootObj);
}

// Destroys the window: the platform window, the members, then the Rust window (its child set; mWinObj is the first
// member)
Window::~Window()
{
	this->Rust(EeWonPlatWinCall::Destroy);
	ee_won_plat_win_free(this->mRust);
	this->mRust = NULL;
	ee_won_win_bind(this, this->mWinObj.p, NULL, static_cast<Component*>(this->mRoot.get()), this->mRoot->mRootObj);
}

// Returns the cached font for a descriptor, creating it through the platform on first use (a NULL platform font
// is asked again at the next call; the map holds one reference to each font)
SmartPtr<Font> Window::GetFont(const FontDescriptor &theDescriptor)
{
	return (Font*)ee_won_win_get_font(this->mWinObj.p, this->mFontMap.p, (intptr_t)&theDescriptor, (const uint8_t*)theDescriptor.mFace.data(), theDescriptor.mFace.size(), theDescriptor.mStyle, theDescriptor.mSize);
}
// the map's reference to a font given back
static void ReleaseFont(intptr_t inFont) { ((Font*)inFont)->Release(); }
// Gives each cached font's reference back and frees the map (fontmap.rs)
Window::FontMap::~FontMap() { ee_won_fontmap_free_releasing(this->p, ReleaseFont); }

// Sets the window title, updating the platform window when open
void Window::SetTitle(const GUIString &theTitle)
{
	ee_won_plat_win_set_title(this->mRust, theTitle.mData->mText, theTitle.length());
	this->WCall(EeWonWinCall::TitleChanged);
}

// Returns the default window manager's default window
Window* Window::GetDefaultWindow()
{
	return WONAPI::WindowManager::GetDefaultWindowManager()->GetDefaultWindow();
}

static bool gWindowSkipDecodeImages = false;

// Turns image decoding off or on for every window (a blank placeholder is used)
void Window::SetSkipDecodeImages(bool skip) {
    gWindowSkipDecodeImages = skip;
}

// Decodes an image file for the window's display; while decoding is off returns one shared blank 10x10 image
SmartPtr<NativeImage> Window::DecodeImage(const char* path) {
    if(gWindowSkipDecodeImages) {
        static SmartPtr<NativeImage> image;
        if(image.get()==NULL) {
            image=this->CreateImage(10,10);
            image->GetGraphics().SetColor(0);
            image->GetGraphics().FillRect(0,0,20,20);
        }
        return image;
    }
    return this->mManager->DecodeImage(this->mDisplayContext.get(),path);
}

// Decodes a raw image file; while decoding is off returns a blank 10x10 image
SmartPtr<RawImage> Window::DecodeImageRaw(const char* path) {
    if(gWindowSkipDecodeImages)
        return WONImageNew(ee_won_image_new_raw8(WONImageHost,10,10));
    return this->mManager->DecodeImageRaw(path);
}

// Tags the event with this window and posts it to the window manager's queue (the base QueueEvent)
void Window::QueueEvent(WindowEventBase* event) { event->mRec.window=(intptr_t)this; this->mManager->PostEvent(event); }

namespace WONAPI {
Window* CreateNativeWindow() { return new Window; }

SmartPtr<Font> Window::PlatformGetFont(const FontDescriptor& inDescriptor)
{
    return new Font(this->mDisplayContext.get(), inDescriptor);
}

}

// (the GUI's clipboard is gamehost.rs's over clipobj.rs and the platform's calls: R6 WON GUI round 47)

// ---- Graphics.cpp until R6 WON GUI round 39
// Graphics (R6 WONGUI B round 1): translated drawing, colours and the clip stack are ee_won's gfxobj.rs, the draw
// plans run in gfxrun.rs (round 38), and the Graphics is gfxrun.rs's record, made, attached and freed there (round
// 39). This unit keeps the host (the font's draw, a wrapped text's) and the Windows-style frames.
typedef EeWonGfxHook H;
// the Rust Graphics' calls out that are not the surface's nor Rust's (gfxplat.rs, gfxrun.rs): the font's draw (a[]
// its ints, p the text) and a wrapped text's paint
static uint32_t GfxHost(void* inGraphics, EeWonGfxHook inHook, const int32_t* a, const void* p)
{
    Graphics* g = (Graphics*)inGraphics;
    switch (inHook) {
    case H::String: g->GetFont()->DrawString(g->GetContext(), *(const GUIString*)p, (unsigned short)a[0], (unsigned short)a[1], a[2], a[3]); return 0;
    // (a wrapped text's paint is wrapobj.rs game_paint's: R6 WON GUI round 41)
    default: return 0;
    }
}
[[maybe_unused]] static const bool sGfxHost = (ee_won_graphics_register(GfxHost, offsetof(ColorScheme, mColors)), true);

// Windows-style frames (MSGraphicsUtil.cpp folded in, R6 WON GUI round 37): mspaint.rs's plans run on the Graphics
namespace WONAPI {
// the standard colours and directions mspaint.rs names
static_assert(StandardColor_3DDarkShadow==0 && StandardColor_3DFace==1 && StandardColor_3DHilight==2 &&
              StandardColor_3DShadow==3 && StandardColor_Scrollbar==4 && StandardColor_ButtonText==5 &&
              StandardColor_GrayText==6 && StandardColor_MenuBack==11 && StandardColor_Back==13 &&
              StandardColor_Text==14,"mspaint.rs SYS_*");
static_assert(Direction_Left==0 && Direction_Right==1 && Direction_Up==2 && Direction_Down==3,"mspaint.rs DIR_*");
// Draws a two-pixel 3D frame, raised or sunken (down), at the given position
void LobbyDraw3DFrame(Graphics &g, int x, int y, int width, int height, bool down) { WONMsPaint(g,WONMsPaintOf(EeWonMsPaintKind::Frame3D,width,height,down?EE_WON_MSPAINT_PRESSED:0,x,y)); }
// Draws a raised button frame, or a flat shadow-coloured rectangle when down
void LobbyDrawFrame(Graphics &g, int x, int y, int width, int height, bool down) { WONMsPaint(g,WONMsPaintOf(EeWonMsPaintKind::Frame,width,height,down?EE_WON_MSPAINT_PRESSED:0,x,y)); }
}

// (BackgroundGrabber is grabobj.rs's record, its debug window gamewin.rs's: R6 WON round 52)

// ---- ComponentConfigHost.cpp until R6 WON GUI round 43
// The component configs (R6 WONLobby round 25): ComponentConfig's readers, look-ups, config map and instructions,
// ResourceConfig and ResourceConfigTable are ee_won_gui's compcfg.rs objects; below are their forwards and host,
// the load of a config file (ReadConfig_Unsafe: ee_won_gui's cfgload.rs), the table reader's host (the 49
// table-shaped config handlers are ee_won's cfgtab.rs programs; ConfigTableHost.cpp until R6 WON lobby and network
// round 39; the four ee/wonapi/WONCfg*.inl files until R6 WON round 52), the config subclasses'
// bodies, the GUI types' registrations (WONGUIConfig.cpp until that round), and keeps the statics and the
// missing-component report.
namespace WONAPI {
// a config subclass's body in ee_won_gui cfgbody.rs (R6 WON round 34; its host: CfgBodyHost, below)
intptr_t CfgBodyCall(ComponentConfig* inConfig, EeWonCfgBody inBody, intptr_t a = 0, intptr_t b = 0, intptr_t c = 0);
// whether a config is of a media kind
template<class T> bool WONCfgIs(ConfigObject* inConfig, EeWonCfgKind inKind)
{ ComponentConfig* m = dynamic_cast<ComponentConfig*>(inConfig); return m != NULL && ee_won_cfg_kind_is(m->mKind, inKind); }
// The C++ end of ee_won_gui's compcfg.rs (R6 WONLobby round 25): ComponentConfig's readers (the table reader's own
// reads are made in Rust since R6 WON lobby and network round 39: cfgtab.rs, compcfg.rs tab_read), look-ups, config map and
// instructions, ResourceConfig and ResourceConfigTable are Rust objects; these are the classes' forwards and the host
// of what the Rust asks of the C++ objects (the hooks, the components, the decoders, references); the cases with a
// Rust form are ee_won_gui cfggame.rs's. ee/wonapi/WONCompCfg.inl until R6 WON round 52 (won_compcfg_test compiles
// its frozen copy). Every config pointer that crosses is its ConfigObject*.
struct CcFrame { std::exception_ptr mErr; std::string mMsg; };
static std::string CcStr(intptr_t p, intptr_t n) { return n > 0 ? std::string((const char*)p, (size_t)n) : std::string(); }
static ComponentConfig* CcCfg(void* c) { return static_cast<ComponentConfig*>((ConfigObject*)c); }
template<class T> static SmartPtr<T> CcAdopt(T* p) { SmartPtr<T> s = p; if (p) p->Release(); return s; }
template<class T> static intptr_t CcGive(const SmartPtr<T>& s) { T* p = s.get(); if (p) p->AddRef(); return (intptr_t)p; }
static void CcAppend(void* v, const std::string& s) { ee_won_cc_append(v, (const uint8_t*)s.data(), s.size()); }
// an op's statement under a guard: its exception kept in the frame, the op answering 0 with *ok cleared
template<class F> static intptr_t CcGuard(void* inFrame, bool* ok, F f)
{
    try { return (intptr_t)f(); } catch (...) { static_cast<CcFrame*>(inFrame)->mErr = std::current_exception(); *ok = false; return 0; }
}
#define CC_G(...) CcGuard(inFrame, ok, [&] { return (intptr_t)(__VA_ARGS__); })
#define CC_GV(...) CcGuard(inFrame, ok, [&] { __VA_ARGS__; return (intptr_t)0; })
#define CC_ARGS ((const EeWonCcCallArgs*)a) // VCall's arguments
// a config kind's own body (cfgbody.rs; compcfg.rs kind_body asks for it in the game)
intptr_t CfgBodyCall(ComponentConfig* inConfig, EeWonCfgBody inBody, intptr_t a, intptr_t b, intptr_t c);
static intptr_t CcHost(void* inFrame, EeWonCcOp op, void* c, intptr_t a, intptr_t b, intptr_t d, intptr_t e, bool* ok)
{
    typedef EeWonCcOp O;
    ConfigObject* co = (ConfigObject*)c;
    switch (op) {
    case O::SetMessage: static_cast<CcFrame*>(inFrame)->mMsg = CcStr(a, b); return 0;
    case O::CurTable: return ComponentConfig::mResourceConfigTable.get() ? (intptr_t)ComponentConfig::mResourceConfigTable->mTable : 0;
    case O::Name: CcAppend((void*)a, co->mName); return 0;
    case O::SetName: co->mName = CcStr(a, b); return 0;
    case O::BaseName: CcAppend((void*)a, co->mBaseName); return 0;
    case O::CompInit: return CC_GV(ComponentConfigInit anInit(CcCfg(c)); CcCfg(c)->mComponent->InitComponent(anInit));
    case O::NewOfKind: return (intptr_t)CfgNewOfKind((EeWonCfgKind)a);
    case O::VNamed: return CC_G(CcCfg(c)->GetNamedValue(CcStr(a, b), *(int*)d));
    case O::VCall: return CC_G(CcCfg(c)->CallNamedFunction(CcStr((intptr_t)CC_ARGS->key, CC_ARGS->key_len), std::vector<int>(CC_ARGS->params, CC_ARGS->params + CC_ARGS->count), *CC_ARGS->out));
    case O::VPredefined: return CC_G(CcCfg(c)->GetPredefinedComponent(CcStr(a, b), ((ComponentConfig**)d)[0], ((Component**)d)[1]));
    case O::VSetComponent: return CC_GV(CcCfg(c)->SetComponent((Component*)a));
    case O::V24: return CC_G(CcCfg(c)->Virtual24(CcStr(a, b)));
    case O::CoHandleInstruction: return CC_G(co->ConfigObject::HandleInstruction((ConfigParser*)a, CcStr(b, d)));
    case O::CoHandleValue: return CC_G(co->ConfigObject::HandleValueInstruction((ConfigParser*)a, CcStr(b, d), *(StringParser*)e));
    case O::StrNew: return (intptr_t)new std::string;
    case O::StrTake: CcAppend((void*)a, *(std::string*)c); return 0;
    case O::StrFree: delete (std::string*)c; return 0;
    case O::ReadGroupStart: return CC_G(co->ReadGroupStart(*(ConfigParser*)a, *(std::string*)b, *(std::string*)d));
    case O::ParseGroup: return CC_G(co->ParseGroup(*(ConfigParser*)a, (b & 1) != 0, (b & 2) != 0, (b & 4) != 0, (b & 8) != 0));
    case O::ParseChild: return CC_G(co->ParseChild(*(ConfigParser*)a, (ConfigObject*)b, (d & 1) != 0, (d & 2) != 0));
    case O::IncludeGroup: return CC_G(co->IncludeGroup(*(ConfigParser*)a, CcStr(b, d)));
    case O::AddWarning: return CC_GV(((ConfigParser*)c)->AddWarning(CcStr(a, b)));
    case O::IsFontCfg: return WONCfgIs<FontConfig>(co, EeWonCfgKind::Font);
    case O::FontOf: return (intptr_t)static_cast<FontConfig*>(CcCfg(c))->GetFont();
    case O::IsImageCfg: return WONCfgIs<ImageConfig>(co, EeWonCfgKind::Image);
    case O::ImageOf: return CcGive(SmartPtr<Image>(static_cast<ImageConfig*>(CcCfg(c))->GetImage()));
    case O::RawImageOf: return CcGive(SmartPtr<Image>(static_cast<Image*>(static_cast<ImageConfig*>(CcCfg(c))->GetRawImage())));
    case O::DecodeRaw: return CC_G(CcGive(Window::GetDefaultWindow()->DecodeImageRaw(CcStr(a, b).c_str())));
    case O::DecodeDelay: return CC_G(CcGive(WindowManager::GetDefaultWindowManager()->DecodeDelayImage(CcStr(a, b).c_str())));
    case O::FontGet: return CC_G(CcGive(Window::GetDefaultWindow()->GetFont(FontDescriptor(CcStr(a, b), (int)d, (int)e))));
    case O::BgReset: *(Background*)c = Background(); return 0;
    case O::BgImage: ((Background*)c)->mImage = (Image*)a; return 0;
    // (the background's plain members: compcfg.rs bg_out writes its record EeWonBackgroundRec, R6 WON GUI round 42)
    case O::AllocConfig: return CC_G(CcGive(SmartPtr<ConfigObject>(((ResourceConfigTable::ComponentConfigFactory)a)())));
    case O::AllocComp: return CC_G(CcGive(SmartPtr<Component>(((ResourceConfigTable::ComponentFactory)a)())));
    case O::Glue: return CC_GV(((ResourceConfigTable::GlueResourceFunc)a)((ResourceConfigTable*)c));
    case O::NewRes: return CcGive(SmartPtr<ConfigObject>(new ResourceConfig));
    case O::Body: return CC_G(CfgBodyCall(CcCfg(c), (EeWonCfgBody)a, b, d, e));
    default: return 0;
    }
}
#undef CC_ARGS
// one call of the Rust object `o`: its message thrown as the original's ConfigObjectException, a host op's exception again
static void CcRun(void* o, EeWonCcCall inCall, intptr_t a = 0, intptr_t b = 0, intptr_t c = 0, intptr_t d = 0)
{
    CcFrame aFrame;
    int r = ee_won_cc_call(o, CcHost, &aFrame, inCall, a, b, c, d);
    if (r == 1) throw ConfigObjectException(aFrame.mMsg);
    if (r == 2) std::rethrow_exception(aFrame.mErr);
}
// a call whose answer the Rust writes at its first argument (a T)
template<class T> static T CcGet(void* o, EeWonCcCall inCall, intptr_t b = 0, intptr_t c = 0, intptr_t d = 0)
{
    T v = T();
    CcRun(o, inCall, (intptr_t)&v, b, c, d);
    return v;
}
typedef EeWonCcCall CcK;
#define CC(k, ...) CcRun(this->mCfg, CcK::k, __VA_ARGS__)
#define CC_GET(T, ...) CcGet<T>(this->mCfg, __VA_ARGS__)
#define CC_P(s) (intptr_t)(s).data(), (intptr_t)(s).size()
static EeWonCcText CcText(const GUIString& s) { EeWonCcText t = {s.mData->mText, s.mData->mLength}; return t; }
static EeWonCcKey CcKey(const std::string& s) { EeWonCcKey k = {(const uint8_t*)s.data(), s.size()}; return k; }
// a record argument's address (a temporary's lives through the call: the full expression)
template<class T> static intptr_t CcArg(const T& x) { return (intptr_t)&x; }

ComponentConfig::~ComponentConfig() { ee_won_cc_free(this->mCfg); }
bool ComponentConfig::EndOfString() { return CC_GET(bool, CcK::EndOfString); }
void ComponentConfig::EnsureComma() { CC(EnsureComma, 0); }
int ComponentConfig::ReadInt() { return CC_GET(int32_t, CcK::ReadInt); }
bool ComponentConfig::ReadBool() { return CC_GET(bool, CcK::ReadBool); }
GUIString ComponentConfig::ReadRawString(bool inStop) { return CC_GET(GUIString, CcK::ReadRawString, inStop); }
GUIString ComponentConfig::ReadString(bool inStop) { return CC_GET(GUIString, CcK::ReadString, inStop); }
int ComponentConfig::ReadColor() { return CC_GET(int32_t, CcK::ReadColor); }
SmartPtr<Sound> ComponentConfig::ReadSound() { return CcAdopt(CC_GET(Sound*, CcK::ReadSound)); }
Background ComponentConfig::ReadBackground() { return CC_GET(Background, CcK::ReadBackground); }
SmartPtr<Font> ComponentConfig::ReadFont() { return CcAdopt(CC_GET(Font*, CcK::ReadFont)); }
SmartPtr<Image> ComponentConfig::ReadImage(bool inRaw) { return CcAdopt(CC_GET(Image*, CcK::ReadImage, inRaw)); }
SmartPtr<RawImage> ComponentConfig::GetRawImageFromStr(const std::string& s) { return (RawImage*)CcAdopt(CC_GET(Image*, CcK::ImageFromStr, CC_P(s), 1)).get(); }
// the kind's own named values (the WON frame's paddings: cfgkind.rs; the font's and images' sizes: compcfg.rs
// kind_body), else the component's edges (compcfg.rs); the lobby game list's NUMCOLUMNS first (its reader, LobbyNetCtrlHost.cpp, asks CfgOwnNamed for the rest)
bool LobbyCfgNamed(ComponentConfig*, const std::string&, int&);
bool CfgOwnNamed(ComponentConfig* c, const std::string& k, int& v) { return CcGet<bool>(c->mCfg, CcK::GetNamedValue, CC_P(k), (intptr_t)&v); }
bool ComponentConfig::GetNamedValue(const std::string& k, int& v)
{ return this->mKind == EeWonCfgKind::LobbyServerList ? LobbyCfgNamed(this, k, v) : CfgOwnNamed(this, k, v); }
// the kind's predefined children (cfgkind.rs): a new config of the child's kind and the part
bool ComponentConfig::GetPredefinedComponent(const std::string& n, ComponentConfig*& config, Component*& component)
{ return CC_GET(bool, CcK::Predefined, CcArg(CcKey(n)), (intptr_t)&config, (intptr_t)&component); }
bool ComponentConfig::CallNamedFunction(const std::string& k, const std::vector<int>& p, int& v)
{ return CC_GET(bool, CcK::CallNamedFunction, CcArg(EeWonCcCallArgs{(const uint8_t*)k.data(), k.size(), p.empty() ? NULL : &p[0], p.size(), &v})); }
// the base group included; a WON skin's config then makes the game's skin (the Windows look) when there is none (a
// kind's own PreParse, PostParse and HandleInstruction first: compcfg.rs kind_body)
bool ComponentConfig::PreParse(ConfigParser* p) { return CC_GET(bool, CcK::PreParse, (intptr_t)p); }
bool ComponentConfig::PostParse(ConfigParser*) { CC(PostParse, 0); return true; }
void ComponentConfig::SetDesiredSizeIfNecessary() { CC(SetDesiredSize, 0); }
bool ComponentConfig::HandleInstruction(ConfigParser* p, const std::string& t)
{ return CC_GET(bool, CcK::HandleInstruction, (intptr_t)p, CC_P(t)); }
bool ComponentConfig::HandleValueInstruction(ConfigParser* p, const std::string& k, StringParser& v)
{ return CC_GET(bool, CcK::HandleValueInstruction, (intptr_t)p, CcArg(CcKey(k)), (intptr_t)&v); }
Component* ComponentConfig::Fn386860(const std::string& n) { return (Component*)CC_GET(void*, CcK::ChildComponent, CC_P(n)); }
Component* ComponentConfig::ReadComponent() { return (Component*)CC_GET(void*, CcK::ReadComponent); }
bool ComponentConfig::HandleMapComponent() { return CC_GET(bool, CcK::HandleMapComponent); }
void ComponentConfig::AddChildToConfigMap(const GUIString& n, ComponentConfig* c, bool inAlways)
{ CC(AddChild, CcArg(CcText(n)), (intptr_t)static_cast<ConfigObject*>(c), inAlways); }
bool ComponentConfig::HandleModify() { return CC_GET(bool, CcK::HandleModify); }
void ComponentConfig::InitComponents() { CC(InitComponents, 0); }
static void CcStringSink(void* c, const uint8_t* b, uintptr_t n) { static_cast<std::string*>(c)->assign((const char*)b, n); }
void ComponentConfig::SetResourceFolder(const std::string& f) { CcRun(NULL, CcK::SetResourceFolder, 0, CC_P(f)); }
std::string ComponentConfig::GetResourceFile(const std::string& f) { return CcGet<std::string>(NULL, CcK::GetResourceFile, CC_P(f), (intptr_t)&CcStringSink); }
// Throws a configuration error naming the missing component and the source file and line that wanted it
void ComponentConfigMissing(const std::string& n, const char* f, int l) { CcRun(NULL, CcK::Missing, (intptr_t)f, CC_P(n), l); }
#undef CC
#undef CC_GET

ResourceConfig::ResourceConfig() { this->mRes = ee_won_cc_res_new(static_cast<ConfigObject*>(this)); }
ResourceConfig::~ResourceConfig() { ee_won_cc_res_free(this->mRes, CcHost); }
bool ResourceConfig::HandleValueInstruction(ConfigParser* p, const std::string& k, StringParser& v)
{ return CcGet<bool>(this->mRes, CcK::ResHandleValue, (intptr_t)p, CcArg(CcKey(k)), (intptr_t)&v); }
bool ResourceConfig::PreParse(ConfigParser*) { CcRun(this->mRes, CcK::ResPreParse); return true; }
GUIString ResourceConfig::SafeGetString(const std::string& k) { return CcGet<GUIString>(this->mRes, CcK::ResSafeGetString, CC_P(k)); }
Image* ResourceConfig::SafeGetImage(const std::string& k) { return (Image*)CcGet<void*>(this->mRes, CcK::ResSafeGetPtr, CC_P(k), 0); }
Sound* ResourceConfig::SafeGetSound(const std::string& k) { return (Sound*)CcGet<void*>(this->mRes, CcK::ResSafeGetPtr, CC_P(k), 2); }
void ResourceConfig::AddSound(const std::string& k, Sound* s) { CcRun(this->mRes, CcK::ResAddSound, 0, CC_P(k), (intptr_t)s); }

ResourceConfigTable::ResourceConfigTable() { this->mTable = ee_won_cc_table_new(this); }
ResourceConfigTable::~ResourceConfigTable() { ee_won_cc_table_free(this->mTable, CcHost); }
ResourceConfig* ResourceConfigTable::AddConfig(const std::string& n, bool* outExists)
{ return static_cast<ResourceConfig*>((ConfigObject*)CcGet<void*>(this->mTable, CcK::TableAddConfig, CC_P(n), (intptr_t)outExists)); }
ResourceConfig* ResourceConfigTable::SafeGetConfig(const std::string& n)
{ return static_cast<ResourceConfig*>((ConfigObject*)CcGet<void*>(this->mTable, CcK::TableSafeGetConfig, CC_P(n))); }
void ResourceConfigTable::RegisterGlueResourceFunc(GlueResourceFunc f) { CcRun(this->mTable, CcK::TableRegisterGlue, (intptr_t)f); }
void ResourceConfigTable::SafeGlueResources() { CcRun(this->mTable, CcK::TableGlue); }
void ResourceConfigTable::AddAllocator(const std::string& n, ComponentConfigFactory c, ComponentFactory f)
{ CcRun(NULL, CcK::AddAllocator, (intptr_t)c, CC_P(n), (intptr_t)f); }
void ResourceConfigTable::RegisterControlId(const std::string& n, int v) { CcRun(NULL, CcK::RegisterControlId, v, CC_P(n)); }
#undef CC_P
// a config of a kind: a stretch image config makes its empty image (0x38b4e0, 0x38bf90), a scheme its own scheme; the
// image kinds and the font make no child components (0x788260). Its other hooks are compcfg.rs kind_body's (R6 WON GUI
// round 51; the overrides of the original's container and media config classes, which are kinds of ComponentConfig)
ComponentConfig::ComponentConfig(EeWonCfgKind k)
    : mHasSetWidth(false), mHasSetHeight(false), mHaveInitedComponents(ee_won_cfg_kind_is(k, EeWonCfgKind::Image) || k == EeWonCfgKind::Font), mKind(k)
{
    this->mCfg = ee_won_cc_new(static_cast<ConfigObject*>(this), CcHost);
    if (k == EeWonCfgKind::StretchImage) this->mImage = this->mStretchImage = WONNewStretchImage(NULL, 0, 0, 0, 0);
    if (k == EeWonCfgKind::StretchCenterImage) this->mImage = this->mStretchCenterImage = WONNewStretchCenterImage();
    if (k == EeWonCfgKind::ColorScheme) this->mColorScheme = new ColorScheme;
}
// the base HandleInstruction of a container's body (the original's qualified call)
bool CfgBaseInstruction(ComponentConfig* k, ConfigParser* p, const std::string& t) { return CcGet<bool>(k->mCfg, CcK::HandleInstructionBase, (intptr_t)p, (intptr_t)t.data(), (intptr_t)t.size()); }

SmartPtr<ResourceConfigTable> ComponentConfig::mResourceConfigTable;
// where the game's answers read a config's members (compcfg.rs EeWonCfgAt, cfggame.rs; R6 WON GUI round 48)
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Winvalid-offsetof"
static const EeWonCfgAt kCfgAt = {offsetof(ConfigObject, mParent), offsetof(ComponentConfig, mComponent), offsetof(ComponentConfig, mHasSetWidth),
    offsetof(ComponentConfig, mKind), offsetof(ComponentConfig, mContainer), offsetof(ComponentConfig, mLayoutRef),
    offsetof(ComponentConfig, mLayoutInstruction), offsetof(ComponentConfig, mLayoutParams)};
static_assert(offsetof(ComponentConfig, mHasSetHeight) == offsetof(ComponentConfig, mHasSetWidth) + 1 &&
              offsetof(ComponentConfig, mHaveInitedComponents) == offsetof(ComponentConfig, mHasSetWidth) + 2 && sizeof(EeWonCfgKind) == 4, "cfggame.rs");
#pragma clang diagnostic pop
[[maybe_unused]] static const bool sCfgAt = (ee_won_cfg_members_register(&kCfgAt), true);

// The load of a config file (R6 WON round 34): ComponentConfig::ReadConfig_Unsafe is ee_won_gui's cfgload.rs over
// this host's one-statement ops (ee/wonapi/WONCfgLoad.inl until R6 WON round 52; won_cfgload34_test compiles its
// frozen copy; the statics and the timer are cfggame.rs's). An op that can throw runs under the guard; the glue and
// the init catch a ConfigObjectException as the original did.
struct CfgLoadFrame { std::exception_ptr mErr; std::string mCaught; };
// f() as the op's answer; any exception kept in the frame (the op answers 0 with *ok cleared)
template<class F> static intptr_t CfgLoadGuard(void* inFrame, bool* ok, F f)
{
    try { return (intptr_t)f(); } catch (...) { static_cast<CfgLoadFrame*>(inFrame)->mErr = std::current_exception(); *ok = false; return 0; }
}
// f() run; a ConfigObjectException caught with its text kept (EE_WON_CFG_LOAD_CAUGHT), any other kept as the guard's
template<class F> static intptr_t CfgLoadCatch(void* inFrame, bool* ok, F f)
{
    try { f(); return 0; }
    catch (ConfigObjectException& e) { static_cast<CfgLoadFrame*>(inFrame)->mCaught = e.mText; return EE_WON_CFG_LOAD_CAUGHT; }
    catch (...) { static_cast<CfgLoadFrame*>(inFrame)->mErr = std::current_exception(); *ok = false; return 0; }
}
#define CFG_LOAD_G(...) CfgLoadGuard(inFrame, ok, [&] { return (intptr_t)(__VA_ARGS__); })
#define CFG_LOAD_GV(...) CfgLoadGuard(inFrame, ok, [&] { __VA_ARGS__; return (intptr_t)0; })
#define CFG_LOAD_CATCH(...) CfgLoadCatch(inFrame, ok, [&] { __VA_ARGS__; })
static intptr_t CfgLoadHost(void* inFrame, EeWonCfgLoadOp op, void* c, intptr_t a, intptr_t b, intptr_t d, bool* ok)
{
    typedef EeWonCfgLoadOp O;
    ComponentConfig* k = (ComponentConfig*)c;
    switch (op) {
    case O::SetComponent: return CFG_LOAD_GV(k->SetComponent((Component*)a));
    case O::SetCacheImages: WindowManager::GetDefaultWindowManager()->SetCacheImages(a != 0); return 0;
    case O::TableHold: return (intptr_t)new SmartPtr<ResourceConfigTable>(ComponentConfig::mResourceConfigTable);
    case O::TableNew: return (intptr_t)new ResourceConfigTable;
    case O::TableSet: ComponentConfig::mResourceConfigTable = (ResourceConfigTable*)a; return 0;
    case O::TableRestore: ComponentConfig::mResourceConfigTable = *(SmartPtr<ResourceConfigTable>*)c; return 0;
    case O::TableDrop: delete (SmartPtr<ResourceConfigTable>*)c; return 0;
    case O::ParserNew: return (intptr_t)new ConfigParser;
    case O::ParserFree: delete (ConfigParser*)c; return 0;
    case O::WarningsAsErrors: ((ConfigParser*)c)->SetWarningsAsErrors(true); return 0;
    case O::ParseTopLevel: return CFG_LOAD_G(k->ParseTopLevel(*(ConfigParser*)a, std::string((const char*)b, (size_t)d).c_str()));
    case O::CloseFile: ((ConfigParser*)c)->CloseFile(); return 0;
    case O::AbortReason: k->mConfigError = ((ConfigParser*)a)->GetAbortReason(); return 0;
    case O::Glue: return CFG_LOAD_CATCH(ComponentConfig::mResourceConfigTable->SafeGlueResources());
    case O::InitComponents: return CFG_LOAD_CATCH(k->InitComponents());
    case O::CaughtError: k->mConfigError = GUIString(static_cast<CfgLoadFrame*>(inFrame)->mCaught); return 0;
    case O::ParseTimeBox: return CFG_LOAD_GV(MSMessageBoxMsg(Window::GetDefaultWindow(), GUIString("Config Parse Time"), GUIString(std::string((const char*)a, (size_t)b)), gEmptyGUIString, gEmptyGUIString, gEmptyGUIString));
    default: return 0;
    }
}
#undef CFG_LOAD_G
#undef CFG_LOAD_GV
#undef CFG_LOAD_CATCH
// Parses the configuration file, glues its resources and initialises every configured component; on failure
// returns false with the error text, leaving the resource table, parse-time flag and image caching as set
bool ComponentConfig::ReadConfig_Unsafe(Component* component, const char* fileName, ResourceConfigTable* table, ConfigParser* parser)
{
    CfgLoadFrame aFrame;
    const int r = ee_won_cfg_load(CfgLoadHost, &aFrame, this, component, fileName, table, parser);
    if (r == 2) std::rethrow_exception(aFrame.mErr);
    return r == 1;
}

// The init record (type 2) that hands the configuration to InitComponent
ComponentConfigInit::ComponentConfigInit(ComponentConfig* theConfig) : ComponentInit{2}, mConfig(theConfig) {}

void CfgSkinClickSound(ComponentConfig*); // below
// The table reader's host (R6 WON round 39): the reads, the frame and the setters of the 49 table-shaped config
// handlers whose programs are ee_won's cfgtab.rs (ee/wonapi/WONCfgTable.inl until R6 WON round 52; won_cfgtab_test
// compiles its frozen copy; the cases with a Rust form are cfggame.rs's). A read or setter that
// throws is caught and kept; ComponentConfig::RunTable rethrows it after the Rust returns. Since R6 WON lobby and
// network round 39 the value reads, commas and ends are made in Rust on the config's own object (compcfg.rs): a
// host op's exception there is kept in mCc.
struct CfgTabFrame {
    ComponentConfig* mConfig; std::exception_ptr mError; CcFrame mCc;
    int i[12]; int ni; GUIString s[2]; int ns; SmartPtr<Font> f[1]; int nf; SmartPtr<Image> m[1]; int nm;
    Component* c[2]; int nc; SmartPtr<ChildLayoutInstructionBase> lay; SmartPtr<Sound> snd; Background bg; SelectionColor sel; WONFrame fr; SmartPtr<Cursor> cur;
    SmartPtr<RawImage> raw; std::string rs[2]; int nrs; SmartPtr<ComponentConfig> child;
};
static void CfgTabFail(void* p,const uint8_t* inMsg,uintptr_t inLen,int32_t inSlot)
{
    CfgTabFrame& a=*static_cast<CfgTabFrame*>(p);
    std::string aText((const char*)inMsg,inLen);
    if(inSlot>=0) aText+=(std::string)a.s[inSlot];
    a.mError=std::make_exception_ptr(ConfigObjectException(aText));
}
#define EE_CFG(T) static_cast<T*>(a.mConfig)
#define EE_C(T) static_cast<T*>(a.mConfig->mComponent.get()) // the config kind's component (the original classes' typed copy)
static void CfgAppend(void* v, const std::string& s) { ee_won_cfg_comp_append(v, (const uint8_t*)s.data(), s.size()); }
// an op's statement under a guard: its exception kept in the frame, the op answering 0 with *ok cleared
template<class F> static intptr_t CfgTabGuard(CfgTabFrame& a, bool* ok, F f)
{
    try { return (intptr_t)f(); } catch (...) { a.mError = std::current_exception(); *ok = false; return 0; }
}
#define CFG_G(...) CfgTabGuard(a, ok, [&] { return (intptr_t)(__VA_ARGS__); })
#define CFG_GV(...) CfgTabGuard(a, ok, [&] { __VA_ARGS__; return (intptr_t)0; })
// The compound setters' and reads' statements, one each, for their compositions in ee_won_gui cfgcomp.rs (R6 WON
// round 34): the frame's values, the components, the layout state, the stretch and filter configs' children
static intptr_t CfgTabOp(void* p,EeWonCfgTabOp op,intptr_t x,intptr_t y,intptr_t z,bool* ok)
{
    CfgTabFrame& a=*static_cast<CfgTabFrame*>(p);
    typedef EeWonCfgTabOp O;
    switch(op) {
    case O::Int: return a.i[x];
    case O::IntCount: return a.ni;
    case O::PopInt: return a.i[--a.ni];
    case O::PushInt: a.i[a.ni++]=(int)x; return 0;
    case O::PushComp: a.c[a.nc++]=(Component*)x; return 0;
    case O::Fail: CfgTabFail(&a,(const uint8_t*)x,(uintptr_t)y,(int32_t)z); return 0;
    case O::SkinCopySimple: return CFG_G(ee_won_skin_copy_type(WONSkinGlobal(),true,&a.s[0],EE_C(Component)));
    case O::SkinCopyButton: return CFG_G(ee_won_skin_copy_type(WONSkinGlobal(),false,&a.s[0],EE_C(Component)));
    case O::SafeWonButton: return CFG_G(SafeConfigGetMade(a.c[0],EeWonMadeClass::WonButton,"WONButton"));
    case O::SkinSetType: ee_won_skin_set_type(WONSkinGlobal(),x!=0,&a.s[0],(Component*)y); return 0;
    case O::SafePart: return CFG_G(SafeConfigGetSkinPart(a.c[0],(const char*)x));
    case O::FontStyleOf: return EE_CFG(FontConfig)->mDescriptor.mStyle;
    case O::SetFontStyle: EE_CFG(FontConfig)->mDescriptor.mStyle=(int)x; return 0;
    case O::PointConfigNew: return (intptr_t)new SmartPtr<ComponentConfig>(new ComponentConfig);
    case O::PointNew: return (intptr_t)new SmartPtr<LayoutPoint>(new LayoutPoint);
    case O::PointBind: return CFG_GV((*(SmartPtr<ComponentConfig>*)x)->SetComponent(((SmartPtr<LayoutPoint>*)y)->get()));
    case O::PointParent: (*(SmartPtr<ComponentConfig>*)x)->mParent=EE_CFG(ContainerConfig); return 0;
    case O::PointAddConfig: return CFG_GV(EE_CFG(ContainerConfig)->AddChildToConfigMap(a.s[--a.ns],((SmartPtr<ComponentConfig>*)x)->get(),true));
    case O::PointAdd: return CFG_GV(EE_CFG(ContainerConfig)->mContainer->AddLayoutPoint(((SmartPtr<LayoutPoint>*)x)->get()));
    case O::PointFree: delete (SmartPtr<LayoutPoint>*)x; return 0;
    case O::PointConfigFree: delete (SmartPtr<ComponentConfig>*)x; return 0;
    case O::AddLayoutRule: return CFG_GV(EE_CFG(ContainerConfig)->mContainer->Fn2F6140(a.c[0],((const int*)x)[0],a.c[1],((const int*)x)[1],((const int*)x)[2],((const int*)x)[3],((const int*)x)[4],EE_CFG(ContainerConfig)->mCurLayoutId));
    case O::SetLayoutRef: EE_CFG(ContainerConfig)->mLayoutRef=a.c[x]; return 0;
    case O::RawStr: CfgAppend((void*)y,a.rs[x]); return 0;
    case O::StrNarrow: CfgAppend((void*)y,(std::string)a.s[x]); return 0;
    case O::SetIntCount: a.ni=(int)x; return 0;
    case O::RawFromStr: return CFG_G(new SmartPtr<RawImage>(EE_CFG(StretchImageConfig)->GetRawImageFromStr(std::string((const char*)x,(size_t)y))));
    case O::CropRaw: return (intptr_t)new SmartPtr<RawImage>(ImageCrop(a.raw.get(),(int)x,0,(int)y,a.raw->GetHeight()));
    case O::CropFilter: return (intptr_t)new SmartPtr<RawImage>(ImageCrop(EE_CFG(ImageFilterConfig)->mRawImage.get(),(int)x,0,(int)y,EE_CFG(ImageFilterConfig)->mRawImage->GetHeight()));
    case O::HeldRaw: return (intptr_t)((SmartPtr<RawImage>*)x)->get();
    case O::RawFree: delete (SmartPtr<RawImage>*)x; return 0;
    case O::StretchNew: return (intptr_t)new StretchImageConfig(EeWonCfgKind::StretchImage);
    case O::StretchCopy: ((StretchImageConfig*)x)->mStretchImage->CopyAttributes(EE_CFG(StretchImageConfig)->mStretchImage); return 0;
    case O::StretchHold: return (intptr_t)new SmartPtr<StretchImageConfig>((StretchImageConfig*)x);
    case O::StretchFree: delete (SmartPtr<StretchImageConfig>*)x; return 0;
    case O::StretchSetImage: ((StretchImageConfig*)x)->mStretchImage->SetImage((RawImage*)y); return 0;
    case O::StretchToParent: return CFG_GV(static_cast<ComponentConfig*>(a.mConfig->GetParentObject())->AddChildToConfigMap(GUIString(std::string((const char*)x,(size_t)y)),(StretchImageConfig*)z));
    case O::StretchToParentS0: return CFG_GV(static_cast<ComponentConfig*>(a.mConfig->GetParentObject())->AddChildToConfigMap(a.s[0],(StretchImageConfig*)z));
    case O::FrameChild: return (intptr_t)a.child.get();
    case O::FrameRaw: return (intptr_t)a.raw.get();
    case O::SetFrameChild: a.child=(StretchImageConfig*)x; return 0;
    case O::FilterNew: return (intptr_t)new SmartPtr<ImageFilterConfig>(new ImageFilterConfig(EeWonCfgKind::ImageFilter));
    case O::FilterSetRaw: (*(SmartPtr<ImageFilterConfig>*)x)->SetRawImage((RawImage*)y); return 0;
    case O::FilterToParent: return CFG_GV(static_cast<ComponentConfig*>(a.mConfig->GetParentObject())->AddChildToConfigMap(GUIString(std::string((const char*)x,(size_t)y)),((SmartPtr<ImageFilterConfig>*)z)->get()));
    case O::FilterToParentS0: return CFG_GV(static_cast<ComponentConfig*>(a.mConfig->GetParentObject())->AddChildToConfigMap(a.s[0],((SmartPtr<ImageFilterConfig>*)z)->get()));
    case O::FilterFree: delete (SmartPtr<ImageFilterConfig>*)x; return 0;
    case O::ReadComp: return CFG_G(a.mConfig->ReadComponent());
    case O::PushScrollArea: a.c[a.nc++]=WONMadeCast((Component*)x,EeWonMadeClass::ScrollArea); return 0;
    case O::ReadImageHold: return CFG_G(new SmartPtr<Image>(a.mConfig->ReadImage(false)));
    case O::IsStretch: return WONStretchOf(((SmartPtr<Image>*)x)->get())!=NULL;
    case O::FrameOfStretch: a.fr=WONStretchOf(((SmartPtr<Image>*)x)->get()); return 0;
    case O::Comma: return CFG_GV(a.mConfig->EnsureComma());
    case O::ReadInt: return CFG_G(a.mConfig->ReadInt());
    case O::EndOfString: return a.mConfig->EndOfString();
    case O::FrameOne: a.fr=WONFrame(((SmartPtr<Image>*)x)->get(),(int)y); return 0;
    case O::FrameFour: a.fr=WONFrame(((SmartPtr<Image>*)x)->get(),((const int*)y)[0],((const int*)y)[1],((const int*)y)[2],((const int*)y)[3]); return 0;
    case O::ImageFree: delete (SmartPtr<Image>*)x; return 0;
    case O::CursorNew: return (intptr_t)new SmartPtr<Cursor>(WONNewComponentCursor(WONNewImageComponent(a.m[0].get())));
    case O::SetStdCursor: WONSetStandardCursor((StandardCursor)a.i[0],((SmartPtr<Cursor>*)x)->get()); return 0;
    case O::CursorFree: delete (SmartPtr<Cursor>*)x; return 0;
    case O::LaySpaceEvenly: a.lay=WONNewLayout(EeWonLayoutKind::SpaceEvenly,a.c[--a.nc],NULL,a.i[0],a.i[1],0,x!=0); return 0;
    case O::LayClearRight: a.lay=WONNewLayout(EeWonLayoutKind::ClearRight,a.c[--a.nc],NULL,a.i[0]); return 0;
    case O::LaySizeAtLeast: a.lay=WONNewLayout(EeWonLayoutKind::SizeAtLeast,a.c[--a.nc],NULL,a.i[0],a.i[1]); return 0;
    case O::LayNoOverlap: a.lay=WONNewLayout(EeWonLayoutKind::NoOverlap,a.c[1],a.c[0],a.i[2],a.i[0],a.i[1]); return 0;
    case O::SetCompCount: a.nc=(int)x; return 0;
    default: return 0;
    }
}
#undef CFG_G
#undef CFG_GV
static void CfgTabClear(void* p)
{
    CfgTabFrame& a=*static_cast<CfgTabFrame*>(p);
    a.ni=a.ns=a.nf=a.nm=a.nc=a.nrs=0; a.f[0]=NULL; a.m[0]=NULL; a.lay=NULL; a.raw=NULL;
}
// a host call's statements over the frame: false with the exception kept in the frame
template<class F> static bool CfgTabTry(void* p, F f)
{
    CfgTabFrame& a=*static_cast<CfgTabFrame*>(p);
    try { return f(a); } catch(...) { a.mError=std::current_exception(); return false; }
}
static bool CfgTabRead(void* p,EeWonCfgRead inKind)
{
    return CfgTabTry(p,[inKind](CfgTabFrame& a) {
        ComponentConfig* cfg=a.mConfig;
        switch(inKind) {
        case EeWonCfgRead::Font: a.f[a.nf++]=cfg->ReadFont(); break;
        case EeWonCfgRead::Image: a.m[a.nm++]=cfg->ReadImage(false); break;
        case EeWonCfgRead::Sound: a.snd=cfg->ReadSound(); break;
        case EeWonCfgRead::Background: a.bg=cfg->ReadBackground(); break;
        case EeWonCfgRead::Comp: a.c[a.nc++]=cfg->ReadComponent(); break;
        case EeWonCfgRead::Container: a.c[a.nc++]=SafeConfigGetComponent<Container*>(cfg->ReadComponent(),"Container"); break;
        case EeWonCfgRead::Button: a.c[a.nc++]=SafeConfigGetComponent<Button*>(cfg->ReadComponent(),"Button"); break;
        case EeWonCfgRead::Scroller: a.c[a.nc++]=SafeConfigGetMade(cfg->ReadComponent(),EeWonMadeClass::Scroller,"Scroller"); break;
        case EeWonCfgRead::MultiListArea: a.c[a.nc++]=SafeConfigGetMade(cfg->ReadComponent(),EeWonMadeClass::MultiListArea,"MultiListArea"); break;
        case EeWonCfgRead::ScrollArea: return ee_won_cfg_comp(CfgTabOp,&a,EeWonCfgComp::ReadScrollArea);
        case EeWonCfgRead::Frame: return ee_won_cfg_comp(CfgTabOp,&a,EeWonCfgComp::ReadFrame);
        case EeWonCfgRead::LayoutPoint: a.c[a.nc++]=SafeConfigGetComponent<LayoutPoint*>(cfg->ReadComponent(),"LayoutPoint"); break;
        case EeWonCfgRead::RawStr: a.rs[a.nrs++]=cfg->ReadRawString(false); break;
        default: break; // the reads made in Rust (CfgTabPut)
        }
        return true;
    });
}
// where a read made in Rust goes: a string slot's or the selection colour's address; the raw image's reference adopted,
// the standard cursor's object
static intptr_t CfgTabPut(void* p,EeWonCfgRead inKind,intptr_t v)
{
    CfgTabFrame& a=*static_cast<CfgTabFrame*>(p);
    switch(inKind) {
    case EeWonCfgRead::Word: a.ns=1; return (intptr_t)&a.s[0];
    case EeWonCfgRead::SelColor: return (intptr_t)&a.sel;
    case EeWonCfgRead::RawImage: a.raw=(RawImage*)CcAdopt((Image*)v).get(); return 0;
    case EeWonCfgRead::Cursor: a.cur=WONStandardCursor((StandardCursor)v); return 0;
    default: return (intptr_t)&a.s[a.ns++]; // Str, Flag
    }
}
static const void* CfgTabText(void* p,int32_t inSlot,uint16_t* outLen,uint32_t* outUnit)
{
    const GUIString& s=static_cast<CfgTabFrame*>(p)->s[inSlot];
    *outLen=s.mData->mLength; *outUnit=sizeof(wchar_t);
    return s.mData->mText;
}
static void CfgTabPush(void* p,int32_t inValue) { CfgTabFrame& a=*static_cast<CfgTabFrame*>(p); a.i[a.ni++]=inValue; }
static int32_t CfgTabPeek(void* p,int32_t inSlot) { return static_cast<CfgTabFrame*>(p)->i[inSlot]; }
// the frame's values for the setters made in Rust (ee_won_gui cfgset.rs: those that call a widget's Rust object)
static intptr_t CfgTabArg(void* p,EeWonCfgArg inWhat,int32_t inSlot)
{
    CfgTabFrame& a=*static_cast<CfgTabFrame*>(p);
    switch(inWhat) {
    case EeWonCfgArg::Int: return a.i[inSlot];
    case EeWonCfgArg::IntCount: return a.ni;
    case EeWonCfgArg::StrPtr: return (intptr_t)&a.s[inSlot];
    case EeWonCfgArg::Font: return (intptr_t)a.f[inSlot].get();
    case EeWonCfgArg::FontCount: return a.nf;
    case EeWonCfgArg::Image: return (intptr_t)a.m[inSlot].get();
    case EeWonCfgArg::Comp: return (intptr_t)a.c[inSlot];
    case EeWonCfgArg::Component: return (intptr_t)a.mConfig->mComponent.get();
    case EeWonCfgArg::StrUnits: return (intptr_t)a.s[inSlot].mData->mText;
    case EeWonCfgArg::StrLen: return a.s[inSlot].length();
    case EeWonCfgArg::CompCount: return a.nc;
    case EeWonCfgArg::Background: return (intptr_t)&a.bg;
    }
    return 0;
}
#define EE_CFG_KEY(t,n) ((EE_WON_CFG_T_##t)<<8|(n)) // a setter's number: its table's key (cfgtab.rs EE_WON_CFG_T_*) and its place
// The setters, as each handler called them on its typed component (bools read as 0/1). Those that called an inline
// forward to the component's Rust object are cfgset.rs's (R6 WONLobby round 27), those that ran a composition of
// cfgcomp.rs are its (ee_won_cfg_comp_setter, R6 WON lobby and network round 39): these are the rest.
static void CfgTabSet(CfgTabFrame& a,int inSetter)
{
    const int* i=a.i; const GUIString* s=a.s; Component* const* c=a.c;
    switch(inSetter) {
    case EE_CFG_KEY(BUTTON,3): EE_C(Button)->SetClickSound(a.snd.get()); break;
    case EE_CFG_KEY(BUTTON,4): a.mConfig->HandleFitText(); break;
    case EE_CFG_KEY(PERCENT,0): EE_CFG(PercentLayoutConfig)->refs[i[0]]=c[0]; break;
    case EE_CFG_KEY(PERCENT,1): EE_CFG(PercentLayoutConfig)->params[i[0]]=i[1]; break;
    case EE_CFG_KEY(SCHEME,0): EE_CFG(ColorSchemeConfig)->mColorScheme.get()->SetStandardColor(i[0],(DWORD)i[1]); break;
    case EE_CFG_KEY(SCREEN,0): EE_C(ScreenContainer)->AddScreen(c[0]); break;
    case EE_CFG_KEY(SCREEN,1): EE_C(ScreenContainer)->ShowScreen(c[0],true); break;
    case EE_CFG_KEY(LABEL,3): WONLabelSetBackground(EE_C(Component),a.bg); break;
    case EE_CFG_KEY(WCOMBO,2): WONShellFrameOp(EE_C(Component),EeWonShellOp::SetFrame,a.fr); break;
    case EE_CFG_KEY(WTABCTRL,2): WONShellFrameOp(EE_C(Component),EeWonShellOp::SetFrame,a.fr); break;
    case EE_CFG_KEY(WSCROLLCONT,2): WONShellFrameOp(EE_C(Component),EeWonShellOp::SetFrame,a.fr); break;
    case EE_CFG_KEY(STRETCHCENTER,0): EE_CFG(StretchCenterImageConfig)->mStretchCenterImage->SetStretchImage(a.m[0].get()); break;
    case EE_CFG_KEY(STRETCHCENTER,1): EE_CFG(StretchCenterImageConfig)->mStretchCenterImage->SetCenterImage(a.m[0].get()); break;
    case EE_CFG_KEY(COMPONENT,18): a.mConfig->mComponent->SetDefaultCursor(a.cur); break;
    case EE_CFG_KEY(COMPONENT,20): Window::GetDefaultWindow()->SetSkipDecodeImages(!(i[0]!=0)); break;
    case EE_CFG_KEY(COMPONENT,33): a.mConfig->SetDesiredSizeIfNecessary(); break;
    case EE_CFG_KEY(SKIN,20): CfgSkinClickSound(a.mConfig); break;
    case EE_CFG_KEY(FONT,0): EE_CFG(FontConfig)->SetFont(a.f[0].get()); break;
    case EE_CFG_KEY(FONT,1): EE_CFG(FontConfig)->mDescriptor.mSize=i[0]; break;
    case EE_CFG_KEY(FONT,3): WindowManager::GetDefaultWindowManager()->SetDefaultFont(a.f[0].get()); break;
    case EE_CFG_KEY(FONT,4): WindowManager::GetDefaultWindowManager()->SetNamedFont(s[0],a.f[0].get()); break;
    case EE_CFG_KEY(FONT,5): EE_CFG(FontConfig)->mNeedRecalcFont=true; break;
    case EE_CFG_KEY(IMAGE,0): EE_CFG(ImageConfig)->mImage=a.m[0]; break;
    case EE_CFG_KEY(IMAGE,1): EE_CFG(ImageConfig)->mImage->SetSize(i[0],i[1]); break;
    default: break;
    // ContainerConfig: the components and layouts read so far taken as each is used (c[--nc], i[--ni]); the
    // layout made by the instruction is the frame's until the container holds it
    case EE_CFG_KEY(CONTAINER,0): EE_CFG(ContainerConfig)->mContainer->AddChild(c[--a.nc]); break;
    case EE_CFG_KEY(CONTAINER,1): EE_CFG(ContainerConfig)->mContainer->AddLayoutPoint(static_cast<LayoutPoint*>(c[--a.nc])); break;
    case EE_CFG_KEY(CONTAINER,4): EE_CFG(ContainerConfig)->mCurLayoutId=i[0]; break;
    case EE_CFG_KEY(CONTAINER,9): a.lay=WONNewLayout(EeWonLayoutKind::SameSize,NULL,NULL,0,0,0,true,true); break;
    case EE_CFG_KEY(CONTAINER,10): a.lay=WONNewLayout(EeWonLayoutKind::SameSize,NULL,NULL,0,0,0,true,false); break;
    case EE_CFG_KEY(CONTAINER,11): a.lay=WONNewLayout(EeWonLayoutKind::SameSize,NULL,NULL,0,0,0,false,true); break;
    case EE_CFG_KEY(CONTAINER,12): a.lay=WONNewCenterLayout(c[--a.nc],true,true); break;
    case EE_CFG_KEY(CONTAINER,13): a.lay=WONNewCenterLayout(c[--a.nc],true,false); break;
    case EE_CFG_KEY(CONTAINER,14): a.lay=WONNewCenterLayout(c[--a.nc],false,true); break;
    case EE_CFG_KEY(CONTAINER,20): a.lay->AddComponent(c[--a.nc]); break;
    case EE_CFG_KEY(CONTAINER,21): EE_CFG(ContainerConfig)->mContainer->AddChildLayout(a.lay.get(),EE_CFG(ContainerConfig)->mCurLayoutId); break;
    case EE_CFG_KEY(CONTAINER,22): EE_CFG(ContainerConfig)->mContainer->AddChildLayout(a.lay.get()); break;
    // StretchImageConfig (round 41; cfgimg.rs)
    case EE_CFG_KEY(STRETCHIMAGE,0): EE_CFG(StretchImageConfig)->mStretchImage->SetImage(a.raw.get()); break;
    case EE_CFG_KEY(STRETCHIMAGE,1): EE_CFG(StretchImageConfig)->mStretchImage->SetTile(i[a.ni-2]!=0,i[a.ni-1]!=0); break;
    case EE_CFG_KEY(STRETCHIMAGE,2): EE_CFG(StretchImageConfig)->mStretchImage->SetBorders(i[0],i[1],i[2],i[3]); break;
    case EE_CFG_KEY(STRETCHIMAGE,3): EE_CFG(StretchImageConfig)->mStretchImage->SetSkipCenter(i[0]!=0); break;
    case EE_CFG_KEY(STRETCHIMAGE,5): a.i[a.ni++]=a.raw->GetWidth()/i[0]; break;
    // ImageFilterConfig (round 41; cfgimg.rs): the raw image, its copy, the filters by name
    case EE_CFG_KEY(IMAGEFILTER,0): EE_CFG(ImageFilterConfig)->SetRawImage(a.raw.get()); break;
    case EE_CFG_KEY(IMAGEFILTER,2): EE_CFG(ImageFilterConfig)->SetRawImage(static_cast<RawImage*>(EE_CFG(ImageFilterConfig)->mRawImage->Duplicate().get())); break;
    case EE_CFG_KEY(IMAGEFILTER,3): a.i[a.ni++]=EE_CFG(ImageFilterConfig)->mRawImage->GetWidth()/i[0]; break;
    case EE_CFG_KEY(IMAGEFILTER,10): a.raw=ImageScalePercent(EE_CFG(ImageFilterConfig)->mRawImage.get(),i[a.ni-2],i[a.ni-1]); break;
    case EE_CFG_KEY(IMAGEFILTER,11): a.raw=ImageScaleTo(EE_CFG(ImageFilterConfig)->mRawImage.get(),i[a.ni-2],i[a.ni-1]); break;
    case EE_CFG_KEY(IMAGEFILTER,12): a.raw=ImageTint(EE_CFG(ImageFilterConfig)->mRawImage.get(),i[a.ni-3],i[a.ni-2],i[a.ni-1]); break;
    case EE_CFG_KEY(IMAGEFILTER,13): a.raw=ImageCrop(EE_CFG(ImageFilterConfig)->mRawImage.get(),i[a.ni-4],i[a.ni-3],i[a.ni-2],i[a.ni-1]); break;
    case EE_CFG_KEY(IMAGEFILTER,14): a.raw=ImageTransparent(EE_CFG(ImageFilterConfig)->mRawImage.get(),(DWORD)i[a.ni-1]); break;
    case EE_CFG_KEY(IMAGEFILTER,15): a.raw=NULL; break;
    }
}
#undef EE_CFG_KEY
#undef EE_CFG
#undef EE_C
// a setter: a composition of cfgcomp.rs over the frame (its op's exception kept in the frame), else CfgTabSet's case
static bool CfgTabApply(void* p,int32_t inSetter)
{
    int r=ee_won_cfg_comp_setter(CfgTabOp,p,inSetter);
    return r>=0 ? r!=0 : CfgTabTry(p,[inSetter](CfgTabFrame& a) { CfgTabSet(a,inSetter); return true; });
}
// The handler of inTable for inKey: true when the table holds the key (and the key was handled), false to ask the
// base; a read's or setter's exception is rethrown here.
bool ComponentConfig::RunTable(int inTable,const std::string& inKey)
{
    CfgTabFrame aFrame; aFrame.mConfig=this; aFrame.ni=aFrame.ns=aFrame.nf=aFrame.nm=aFrame.nc=aFrame.nrs=0;
    EeWonCfgTabHost aHost={&aFrame,CfgTabRead,NULL,NULL,CfgTabText,CfgTabPush,CfgTabApply,CfgTabFail,CfgTabClear,CfgTabPeek,CfgTabArg,this->mCfg,&aFrame.mCc,CfgTabPut};
    int aResult=ee_won_cfg_tab_run(&aHost,inTable,(const uint8_t*)inKey.data(),inKey.size());
    if(aResult==1) std::rethrow_exception(aFrame.mError ? aFrame.mError : aFrame.mCc.mErr);
    return aResult==0;
}
// A config's instructions (R6 WONLobby round 26): its kind's tables and its bases' in the original's order
// (ee_won_gui cfgkind.rs), walked by cfgcomp.rs (R6 WON round 34) over its three ops; a step's exception is kept and
// rethrown here.
static std::exception_ptr sCfgKeyError;
template<class F> static bool CfgKeyGuard(bool* ok,F f)
{
    try { return f(); } catch(...) { sCfgKeyError=std::current_exception(); *ok=false; return false; }
}
static bool CfgKeyHost(void* c,EeWonCfgKeyOp op,int32_t t,const uint8_t* k,uintptr_t n,bool* ok)
{
    ComponentConfig* aConfig=(ComponentConfig*)c;
    switch(op) {
    case EeWonCfgKeyOp::RunTable: return CfgKeyGuard(ok,[&] { return aConfig->RunTable(t,std::string((const char*)k,n)); });
    case EeWonCfgKeyOp::HandleModify: return CfgKeyGuard(ok,[&] { return aConfig->HandleModify(); });
    default: return CfgKeyGuard(ok,[&] { return aConfig->HandleMapComponent(); });
    }
}
static bool CfgKeyRethrow(int r) { if(r==2) std::rethrow_exception(std::exchange(sCfgKeyError,nullptr)); return r==1; }
// The walk of kind k's steps over c; a lobby control's kind (R6 WON lobby/net round 40) is the lobby's reader
// (lobbycfgrd.rs, LobbyNetCtrlHost.cpp), which walks its base kind through here for the keys it does not hold.
bool LobbyCfgV24(ComponentConfig*,const std::string&);
bool CfgKindV24(ComponentConfig* c,EeWonCfgKind k,const std::string& key)
{
    int r=ee_won_cfg_v24(CfgKeyHost,c,k,(const uint8_t*)key.data(),key.size());
    return r==3 ? LobbyCfgV24(c,key) : CfgKeyRethrow(r);
}
bool ComponentConfig::Virtual24(const std::string& key) { return CfgKindV24(this,this->mKind,key); }
// The config subclasses' bodies (R6 WON round 34): ee_won_gui cfgbody.rs over this host's one-statement ops
// (ee/wonapi/WONCfgBody.inl until R6 WON round 52; won_cfgbody34_test compiles its frozen copy); the classes'
// one-statement forwards call CfgBodyCall. An op that can throw runs under the guard; CfgBodyCall rethrows its exception.
struct CfgBodyFrame { std::exception_ptr mErr; };
bool CfgBaseInstruction(ComponentConfig* k, ConfigParser* p, const std::string& t); // the base's HandleInstruction
template<class F> static intptr_t CfgBodyGuard(void* inFrame, bool* ok, F f)
{
    try { return (intptr_t)f(); } catch (...) { static_cast<CfgBodyFrame*>(inFrame)->mErr = std::current_exception(); *ok = false; return 0; }
}
#define CFG_BODY_G(...) CfgBodyGuard(inFrame, ok, [&] { return (intptr_t)(__VA_ARGS__); })
#define CFG_BODY_GV(...) CfgBodyGuard(inFrame, ok, [&] { __VA_ARGS__; return (intptr_t)0; })
#define CFG_BTN static_cast<Button*>(k->mComponent.get())
#define CFG_PCT(h) (*(SmartPtr<PercentLayoutConfig>*)(h))
#define CFG_FONT static_cast<FontConfig*>(k)
#define CFG_FILTER static_cast<ImageFilterConfig*>(k)
static intptr_t CfgBodyHost(void* inFrame, EeWonCfgBodyOp op, void* c, intptr_t x, intptr_t y, intptr_t z, bool* ok)
{
    typedef EeWonCfgBodyOp O;
    ComponentConfig* k = (ComponentConfig*)c;
    switch (op) {
    case O::BtnTextHold: return (intptr_t)new GUIString(CFG_BTN->GetText());
    case O::ReadTextHold: return CFG_BODY_G(new GUIString(k->ReadString(false)));
    case O::EndOfString: return k->EndOfString();
    case O::EnsureComma: return CFG_BODY_GV(k->EnsureComma());
    case O::TextFree: delete (GUIString*)x; return 0;
    case O::PercentNew: return (intptr_t)new SmartPtr<PercentLayoutConfig>(new PercentLayoutConfig(EeWonCfgKind::PercentLayout));
    case O::PercentParse: return CFG_BODY_G(k->ParseChild(*(ConfigParser*)y, CFG_PCT(x).get(), false, true));
    case O::PercentRef: return (intptr_t)CFG_PCT(x)->refs[y];
    case O::PercentRefSelf: CFG_PCT(x)->refs[0] = k->mComponent.get(); return 0;
    case O::PercentAdd: return CFG_BODY_GV(static_cast<ContainerConfig*>(k)->mContainer->AddChildLayout(WONNewPercentLayout(CFG_PCT(x)->target, CFG_PCT(x)->refs, CFG_PCT(x)->params), static_cast<ContainerConfig*>(k)->mCurLayoutId));
    case O::PercentFree: delete &CFG_PCT(x); return 0;
    case O::SchemeNew: return (intptr_t)new SmartPtr<ColorSchemeConfig>(new ColorSchemeConfig(EeWonCfgKind::ColorScheme));
    case O::SchemeParse: return CFG_BODY_G(k->ParseChild(*(ConfigParser*)y, ((SmartPtr<ColorSchemeConfig>*)x)->get(), false, true));
    case O::SchemeSet: static_cast<ContainerConfig*>(k)->mContainer->SetColorScheme((*(SmartPtr<ColorSchemeConfig>*)x)->mColorScheme.get()); return 0;
    case O::SchemeFree: delete (SmartPtr<ColorSchemeConfig>*)x; return 0;
    case O::BaseInstruction: return CFG_BODY_G(CfgBaseInstruction(k, (ConfigParser*)x, std::string((const char*)y, (size_t)z)));
    case O::PercentFind: return CFG_BODY_G(static_cast<PercentLayoutConfig*>(k)->target = static_cast<ComponentConfig*>(k->mParent)->Fn386860(k->mName));
    case O::PercentNotFound: ((ConfigParser*)x)->SetError("Component not found: " + k->mName, false); return 0;
    case O::CopyScheme: memcpy(static_cast<ColorSchemeConfig*>(k)->mColorScheme->mColors, ((ColorScheme*)x)->mColors, sizeof(static_cast<ColorSchemeConfig*>(k)->mColorScheme->mColors)); return 0;
    case O::DefaultScheme: return (intptr_t)WindowManager::GetDefaultWindowManager()->mColorScheme.get();
    case O::NeedRecalc: return CFG_FONT->mNeedRecalcFont;
    case O::FontPtr: return (intptr_t)CFG_FONT->mFont.get();
    case O::FontStale: return CFG_FONT->mFont->mDescriptor != CFG_FONT->mDescriptor;
    case O::FontFetch: return CFG_BODY_GV(CFG_FONT->mFont = Window::GetDefaultWindow()->GetFont(CFG_FONT->mDescriptor).get());
    case O::SetFontPtr: CFG_FONT->mFont = (Font*)x; return 0;
    case O::TakeDescriptor: CFG_FONT->mDescriptor = ((Font*)x)->mDescriptor; return 0;
    case O::ClearRecalc: CFG_FONT->mNeedRecalcFont = false; return 0;
    case O::DescSize: return CFG_FONT->mDescriptor.mSize;
    case O::FilterIsRaw: return CFG_FILTER->mImageIsRawImage;
    case O::FilterNative: return CFG_BODY_GV(CFG_FILTER->mImage = CFG_FILTER->mRawImage->GetNative(Window::GetDefaultWindow()->mDisplayContext.get()).get());
    case O::FilterRawDone: CFG_FILTER->mImageIsRawImage = false; return 0;
    case O::ImagePtr: return (intptr_t)static_cast<ImageConfig*>(k)->mImage.get();
    default: return 0;
    }
}
#undef CFG_BODY_G
#undef CFG_BODY_GV
#undef CFG_BTN
#undef CFG_PCT
#undef CFG_FONT
#undef CFG_FILTER
// a body of cfgbody.rs: its answer; an op's exception rethrown
intptr_t CfgBodyCall(ComponentConfig* inConfig, EeWonCfgBody inBody, intptr_t a, intptr_t b, intptr_t c)
{
    CfgBodyFrame aFrame;
    intptr_t aAnswer = 0;
    if (ee_won_cfg_body(CfgBodyHost, &aFrame, inConfig, inBody, a, b, c, &aAnswer) == 2) std::rethrow_exception(aFrame.mErr);
    return aAnswer;
}

// What the handlers' units kept besides their instructions (ButtonConfig.cpp's FITTEXT, WONSkinConfig's click sound);
// since R6 WONLobby round 26 the bindings, predefined children and named values of the deleted config classes are their
// kinds' (ee_won_gui cfgkind.rs, WONCompCfg.inl).
// A config of a kind (its kind's members made by its constructor)
ComponentConfig* CfgNewOfKind(EeWonCfgKind inKind) { return new ComponentConfig(inKind); }
// Grows the button to fit the largest of a comma-separated list of texts, keeping its current text (cfgbody.rs)
void ComponentConfig::HandleFitText() { CfgBodyCall(this, EeWonCfgBody::FitText); }
// WONSkinConfig's BUTTONCLICKSOUND: a sound read, then the click sound of the skin's template buttons and every named
// button type
void CfgSkinClickSound(ComponentConfig* inConfig)
{
    SmartPtr<Sound> sound=inConfig->ReadSound();
    ee_won_skin_click_sound(WONSkinGlobal(),sound.get());
}
// ---- the media kinds' calls (their bodies cfgbody.rs's): the font (looked up again when its descriptor changed
// and no matching font is held), set directly with its descriptor; the filter's raw image (also the current image,
// its native image not yet built); the image (the filter's first converts a pending raw image on the default window)
Font* ComponentConfig::GetFont() { return (Font*)CfgBodyCall(this, EeWonCfgBody::FontGet); }
void ComponentConfig::SetFont(Font* f) { CfgBodyCall(this, EeWonCfgBody::FontSet, (intptr_t)f); }
void ComponentConfig::SetRawImage(RawImage* inImage) { this->mRawImage=inImage; this->mImage=inImage; this->mImageIsRawImage=true; }
Image* ComponentConfig::GetImage() { return this->mKind==EeWonCfgKind::ImageFilter ? (Image*)CfgBodyCall(this, EeWonCfgBody::FilterImage) : this->mImage.get(); }
// Registers the base GUI component types and their configs' kinds, then the Windows skin's, the image and font
// configs, the WON skin's, and the Ok and Cancel control ids (the Windows skin's MSComponentConfigRegistration.cpp,
// the WON skin's WONControlsConfigRegistration.cpp: guireg.rs has the names, kinds, shells and skin copies); the host
// answers the factories of the components that are C++ classes (a plain Component, LayoutPoint and Container are
// Rust-made: guireg.rs, R6 WON GUI round 48)
static intptr_t RegHost(EeWonGuiReg inEntry)
{
    typedef EeWonGuiReg E;
    switch (inEntry) {
    case E::ImageButton: return (intptr_t)NewComponentOf<ImageButton>;
    case E::ScreenContainer: return (intptr_t)NewComponentOf<ScreenContainer>;
    case E::WONButtonSkin: return (intptr_t)NewShellOf<EeWonShellKind::WonButton>; // (Rust-made: R6 WON round 52)
    default: return 0;
    }
}
void WONGUIConfig_Init(ResourceConfigTable*) { ee_won_gui_config_init(RegHost); }
}

// ---- GuiHost.cpp until R6 WON GUI round 43
// The C++ left of WONGUI's component hosts (guihost.rs EeWonGuiOp): what makes C++ objects. Each op is a run of the
// original's C++ statements with no decision between them.

// (the text area's host went: a plain segment is Rust-made, a link's IsLink and the underlined link font Rust's,
// gamewin.rs text_host_op, gamefwd.rs area_op; R6 WON GUI round 49)

// (the input box's and the label's hosts went: their cases are Rust's, R6 WON GUI round 47)

// (the splitter's, the scroll bar's and the scroller's hosts went: their cases are gamehost.rs's, R6 WON GUI round
// 48; their constructors are WONLobbyGUI.h's)

// ---- the lists (R6 WON GUI round 51: ScrollArea, ListArea, MultiListArea, TreeArea and PopupMenu are Rust-made,
// compmade.rs new_list_area; their hosts went in round 49)
namespace WONAPI {
// 0x2fd150: the Rust-made menu, then its popup background
Component* WONNewPopupMenu() { return (Component*)ee_won_comp_made_new(EeWonMadeClass::PopupMenu, (intptr_t)WONShellNew(EeWonShellKind::MsPopup)); }
// 2fd480: a menu item with text, icon and menu id, the menu resized to fit (the listener went: R6 WON GUI round 43)
MenuItem* WONMenuAddItem(Component* m, const GUIString& t, NativeImage* icon, int id)
{
    SmartPtr<MenuItem> item = new MenuItem(t);
    item->mMenuId = id;
    item->mImage = icon;
    WONListCall(m, EeWonListCall::InsertItem, (intptr_t)item.get());
    ee_won_pane_call((EeWonScrollPane*)ee_won_comp_kind_obj(m, EeWonGuiKind::Pane), EeWonPaneCall::SetSizeEqualToTotal, -1, -1, 0);
    return item.get();
}
// 2fd8b0: a separator line, the menu resized to fit (at least 100 pixels wide)
void WONMenuAddSeparator(Component* m)
{
    WONListCall(m, EeWonListCall::InsertItem, (intptr_t)new ComponentListItem(WONShellNew(EeWonShellKind::MsSeperator, 6), true, false));
    ee_won_pane_call((EeWonScrollPane*)ee_won_comp_kind_obj(m, EeWonGuiKind::Pane), EeWonPaneCall::SetSizeEqualToTotal, 100, -1, 0);
}
}


// ---- BrowserComponent.cpp until R6 WON GUI round 39
// The lobby's page view (layout type BrowserComponent): the message of the day, the terms of use and the help and
// news tabs. WON's HTML rendering is not ported (docs/RUST_PLAN.md D8): a page is shown as plain text in a TextArea,
// HTML pages with their tags dropped and entities decoded by ee_won (rust/crates/ee_won_net/src/plaintext.rs). There are
// no links, so no history; a web address is shown as text (the WON servers are gone).
// R6 WON round 34: the class is the Rust record's (rust/crates/ee_won_gui/src/browserobj.rs: its data, Go, ShowFiles,
// the page reads, Refresh, Reset, SetPageText, SetScroller, AddedToParent, SetTransparent); this is its host, each op
// one of the original's statements, and the constructor and destructor; its makings are browserobj.rs's in the game
// (R6 WON round 52: no host).
namespace WONAPI {
// Creates the view: an empty, word-wrapped, read-only text area (the Rust record's constructor)
// where browserobj.rs reads the view (R6 WON GUI round 41)
BrowserComponent::BrowserComponent() { this->mRust = ee_won_browser_new(this, NULL, sizeof(wchar_t)); ee_won_paint_layer_push(this, EeWonPaintLayer::Browser); }
BrowserComponent::~BrowserComponent() { ee_won_browser_free(this->mRust); }
}

// ---- GuiShell.cpp until R6 WON GUI round 39
// The host of WONGUI's generic widget shells (ee/wonapi/WONGUIShell.h; rust/crates/ee_won_gui/src/shell.rs): a kind's
// calls the base classes' Rust objects do not answer in the game (the base call, a draw, the wrapped text, a new
// widget, a base class's C++ members and layouts), and the maker of a kind's widget.

typedef EeWonShellHostOp SH;

static Component* NewBase(EeWonShellBaseNew k)
{
    switch (k) {
    case EeWonShellBaseNew::InputBox: return (Component*)ee_won_comp_made_new(EeWonMadeClass::InputBox, 0);
    case EeWonShellBaseNew::ListArea: return (Component*)ee_won_comp_made_new(EeWonMadeClass::ListArea, 0);
    case EeWonShellBaseNew::MultiListArea: return (Component*)ee_won_comp_made_new(EeWonMadeClass::MultiListArea, 0);
    case EeWonShellBaseNew::Button: return (Component*)ee_won_comp_made_new(EeWonMadeClass::Button, 0);
    case EeWonShellBaseNew::WonButton: return WONShellNew(EeWonShellKind::WonButton); // (Rust-made: R6 WON round 52)
    default: return (Component*)ee_won_label_made_new(); // (Rust-made: compmade.rs, R6 WON GUI round 49)
    }
}

extern "C" intptr_t WONAPI::ee_won_guicpp_shell_call(void* inShell, EeWonShellHostOp op, intptr_t a, intptr_t b, intptr_t c, intptr_t d)
{
    (void)inShell; // (no C++ shell object: R6 WON GUI rounds 51-52)
    switch (op) {
    // (the MS buttons' wrapped texts are wrapobj.rs's in the game: R6 WON GUI round 40)
    // (the layouts, Component's calls and the buttons' copy and click sound are shell.rs game_host_op's: R6 WON GUI
    // round 48)
    case SH::New: return (intptr_t)WONShellNew((EeWonShellKind)a, b, c, d);
    case SH::NewBase: return (intptr_t)NewBase((EeWonShellBaseNew)a);
    // (a combo box's parts are comboobj.rs's in place: R6 WON GUI round 41)
    // (an image's size and duplicate, the named fonts, the WONButtons' calls and a label's text are shell.rs's in the
    // game: R6 WON GUI round 41)
    // (DrawImages, a draw with four image slots, is shell.rs's in the game: R6 WON GUI round 44)
    case SH::NewMsImage: return (intptr_t)WONNewMsImage((unsigned char)a, (unsigned char)b, (int)c, (int)d);
    // MSMessageBox::Msg's making of the box and its window and its kind op (shell_msgbox.rs ee_won_msgbox_run; the
    // window's calls and the focus are gamewin.rs msgbox_op's since R6 WON GUI round 38)
    case SH::MsgBoxNew: return (intptr_t)WONShellNew(EeWonShellKind::MsMessageBox, a);
    case SH::MsgWinNew: return (intptr_t)CreateNativeWindow();
    case SH::MsgShellOp: return WONShell::Op((Component*)a, (EeWonShellOp)b);
    default: return 0; // the component's, button's and other widgets' calls: their Rust objects (shell.rs Sh)
    }
}

// the host the Rust objects make widgets through (shell.rs game_new; R6 WON round 52)
[[maybe_unused]] static const bool sShellHost = (ee_won_shell_host_register(WONAPI::ee_won_guicpp_shell_call), true);

Component* WONAPI::WONShellNew(EeWonShellKind k, intptr_t a, intptr_t b, intptr_t c)
{
    // (a Rust-made base: R6 WON GUI round 51; MSButtonBase, Dialog and WONButton too since R6 WON round 52)
    return (Component*)ee_won_shell_made_new(k, ee_won_guicpp_shell_call, a, b, c);
}

// MSMessageBox::Msg, PrepareWindow and DoDialog: the box in a dialog window (style 0x59) titled and sized for it, its
// first button focused, run modally, the window closed (shell_msgbox.rs ee_won_msgbox_run since R6 WON GUI round 36)
int WONAPI::MSMessageBoxMsg(Window* inParent, const GUIString& inTitle, const GUIString& inMessage,
                            const GUIString& inButton1, const GUIString& inButton2, const GUIString& inButton3)
{
    static const GUIString kOk("Ok");
    // the texts (shell_msgbox.rs EeWonMsgBoxTexts): the title, the message, the three buttons, the "Ok" for none
    intptr_t aTexts[6] = {(intptr_t)&inTitle, (intptr_t)&inMessage, (intptr_t)&inButton1, (intptr_t)&inButton2, (intptr_t)&inButton3, (intptr_t)&kOk};
    return ee_won_msgbox_run(ee_won_guicpp_shell_call, (intptr_t)inParent, (const EeWonMsgBoxTexts*)aTexts);
}

// ---- ComponentLifetime.cpp until R6 WON GUI round 39, Button.cpp until round 46
// The Rust component's calls out (compobj.rs EeWonComp) that need the C++ objects: a window's scheme and fonts, a
// control id set's look-up (the grabber and the tip popup are gamewin.rs's since R6 WON round 52) (the others are gamehost.rs's and
// gamewin.rs's in the game). Component's constructor, destructor and fonts are WONLobbyGUI.h's.
static_assert(ComponentFlag_Invisible == EE_WON_COMP_FLAG_INVISIBLE && ComponentFlag_HasFocus == EE_WON_COMP_FLAG_HAS_FOCUS &&
              ComponentFlag_Disabled == EE_WON_COMP_FLAG_DISABLED && ComponentFlag_GrabBG == EE_WON_COMP_FLAG_GRAB_BG &&
              ComponentFlag_Translucent == EE_WON_COMP_FLAG_TRANSLUCENT && ComponentFlag_NoInput == EE_WON_COMP_FLAG_NO_INPUT &&
              ComponentFlag_WantTabFocus == EE_WON_COMP_FLAG_WANT_TAB_FOCUS && ComponentFlag_WantFocus == EE_WON_COMP_FLAG_WANT_FOCUS,
              "compobj.rs flags");
extern "C" intptr_t ee_won_guicpp_comp_call(void*, EeWonGuiOp op, intptr_t k, intptr_t b, intptr_t c, intptr_t d)
{
    typedef EeWonComp K;
    Window* w = (Window*)b;
    if (op != EeWonGuiOp::Comp)
        return 0;
    switch ((K)k) {
    case K::WScheme: return (intptr_t)w->GetWindowManager()->mColorScheme.get();
    case K::WFontMod: {
        FontDescriptor descriptor = ((Font*)c)->mDescriptor;
        descriptor.mStyle = ((const int*)d)[0];
        if (((const int*)d)[1] != 0) descriptor.mSize = ((const int*)d)[1];
        return (intptr_t)w->GetFont(descriptor).get();
    }
    case K::IdIn: return ((const ControlIdSet*)b)->find((long)c) != ((const ControlIdSet*)b)->end();
    default: return 0; // (a grabber's methods, the root's: gamehost.rs; the virtuals: gamewin.rs comp_virt)
    }
}
// the one component host every Rust object calls a component through (compobj.rs comp()); its registration also
// hands the C++ members' offsets to the Rust objects (gamehost.rs register_game_layouts)
[[maybe_unused]] static const bool sCompHost = (ee_won_comp_host_register(ee_won_guicpp_comp_call), true);
// the Rust objects' references to the game's RefCount objects (gamewin.rs rf: every host's Hold and Release)
static void RefOf(void* p, int32_t hold) { if (hold) ((RefCount*)p)->AddRef(); else ((RefCount*)p)->Release(); }
[[maybe_unused]] static const bool sRefHost = (ee_won_gui_ref_register(RefOf), true);
