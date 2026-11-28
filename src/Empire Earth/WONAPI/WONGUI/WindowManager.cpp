// Window manager: windows, focus, event queue and timers, modal dialogs, popups, fonts and image caches
// UNIT-FLAGS: -O2 -MD -GR -GX -DEE_DINKUM_SXL233
#include <windows.h>
#include <string>
#include <list>
#include <vector>
#include <map>
#include "lle/LowLevelEngine.h"
#include "ee/EEWonNet.h"
#include "ee/wonapi/WONLobbyResource.h"
#include "ee/wonapi/WONLobbyGUI.h"
#include "ee/wonapi/WONLobbyPlatform.h" // CreateNativeWindow
#include "ee/wonapi/WONRouting.h" // WONTickCount
#include "platform/PlatKeys.h"
#include "ee/wonapi/WONComponentFlags.h"
#include "rust/won_gui/guictl.h"
#include "rust/won_gui/guihost.h"
#include "rust/won_gui/guisplit.h"
#include "rust/won_gui/wmcache.h"
#include "rust/won_gui/wmobj.h"
#include "platform/PlatTime.h"
#include "rust/won_gui/platimg.h"
#include "rust/won_gui/platwin.h"
#include "rust/won_gui/platwm.h"
#include "rust/won_gui/platloop.h"
#include "rust/won_gui/gamewin.h"
#include <string.h>
#include <set>
#include "ee/wonapi/WONLobbyPersistence.h"
#include "ee/wonapi/WONLobbyImageDecoder.h"
#include "ee/wonapi/WONLobbyStretchImage.h"
#include "lle/GETextureManager.h"
#include "rust/won_gui/platcursor.h"
#include "rust/won_gui/fontmap.h"
#include "rust/won_gui/winobj.h"
#include "ee/wonapi/WONLobbyPlatform.h"
#include <stdlib.h>
#include "rust/won_gui/clipobj.h"
#include "platform/PlatWindow.h"
#include "platform/PlatString.h"
#include <stddef.h>
#include "ee/wonapi/WONGUIDraw.h"
#include "rust/won_gui/grabobj.h"
#include <cstdio>
#include <exception>
#include "ee/wonapi/WONLobbyBackground.h"
#include "ee/wonapi/WONLobbyParser.h"
#include "ee/wonapi/WONLobbyConfig.h"
#include "ee/wonapi/WONLobbyImageButton.h"
#include "ee/wonapi/WONLobbyRoomServer.h"
#include "ee/wonapi/WONLobbyTextAreaConfig.h" // the page view's text area
#include "ee/wonapi/WONLobbyWONSkinConfig.h"
#include "ee/wonapi/WONPerfTimer.h"
#include "ee/wonapi/WONGUIShell.h"
#include "rust/won_gui/guiconf.h"
#include "rust/won_gui/guireg.h"
#include "rust/won_gui/cfgbody.h"
#include "rust/won_gui/cfgkind.h"
#include <ctype.h>
#include <deque>
#include <algorithm>
#include "rust/won_gui/barobj.h"
#include "rust/won_gui/gamefwd.h"
#include "rust/won_gui/guictor.h"
#include "rust/won_gui/guidraw.h"
#include "rust/won_gui/guitext.h"
#include "rust/won_gui/inputobj.h"
#include "rust/won_gui/labelobj.h"
#include "rust/won_gui/listobj.h"
#include "rust/won_gui/menuobj.h"
#include "rust/won_gui/multiobj.h"
#include "rust/won_gui/paneobj.h"
#include "rust/won_gui/scrollerobj.h"
#include "rust/won_gui/splitobj.h"
#include "rust/won_gui/textobj.h"
#include "rust/won_gui/treeobj.h"
#include "rust/won_gui/wrapobj.h"
#include <cctype>
#include "ee/wonapi/WONLobbyRichText.h"
#include <stdio.h>
#include "rust/won_gui/shell_msgbox.h"
#include "ee/wonapi/WONSkinLayout.h"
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
    case Op::WmTick: return (intptr_t)(uint32_t)WONTickCount();
    // (a component's calls, its two virtuals among them, are wmobj.rs game_comp's: R6 WON GUI rounds 37, 40)
    case Op::WmScreenRect: t->GetScreenRect(*(WONRectangle*)a); return 0;
    case Op::WmInputRec: return (intptr_t)&((WindowEventBase*)a)->mRec;
    case Op::WmDecodeKeep: sHostImage = t->mImageDecoder.Decode((DisplayContext*)a, std::string((const char*)b, (size_t)c).c_str()); return 0;
    case Op::WmHostImage: return (intptr_t)sHostImage.get();
    case Op::WmHostImageClear: sHostImage = SmartPtr<NativeImage>(); return 0;
    case Op::WmDecodeRawKeep: sHostRaw = t->mImageDecoder.DecodeRaw(std::string((const char*)a, (size_t)b).c_str()); return 0;
    case Op::WmHostRaw: return (intptr_t)sHostRaw.get();
    case Op::WmHostRawClear: sHostRaw = SmartPtr<RawImage>(); return 0;
    case Op::WmImageAttributes: return t->mImageDecoder.GetImageAttributes(std::string((const char*)a, (size_t)b).c_str(), sHostAttr) ? 1 : 0;
    case Op::WmNewDelayImage: return (intptr_t)new Image(ee_won_image_new_delay(WONImageHost, (const uint8_t*)a, (size_t)b, sHostAttr.mWidth, sHostAttr.mHeight));
    case Op::WmNextEvent: t->GetNextEvent(); return 0;
    // (an event's type, window and input record and an input event's delivery are guisplit.rs's over its record,
    // the window's calls gamewin.rs's: R6 WON GUI round 38)
    case Op::WmEvent: if ((EeWonWmEvent)a == EeWonWmEvent::Deliver) ((WindowEventBase*)b)->Deliver(); return 0;
    case Op::WmSignal: t->Signal(); return 0;
    // the statements of the new popup window, the default window font, the resolution and the size events
    // (guisplit.rs composes them: R6 WON round 33)
    case Op::WmNativeWindowNew: return (intptr_t)CreateNativeWindow();
    case Op::WinSetOneComponent: ((Window*)a)->SetOneComponentWindow(true); return 0;
    case Op::WinSetStyle: ((Window*)a)->SetStyle((int)b); return 0;
    case Op::WinSetParent: ((Window*)a)->SetParent((Window*)b); return 0;
    case Op::WinCreate: ((Window*)a)->Create(*(const WONRectangle*)b); return 0;
    case Op::WmFontKeep: sHostFont = t->GetDefaultWindow()->GetFont(FontDescriptor("Tahoma", 0, 8)); return 0;
    case Op::WmHostFont: return (intptr_t)sHostFont.get();
    case Op::WmHostFontClear: sHostFont = SmartPtr<Font>(); return 0;
    case Op::WmScreenResGet: t->GetScreenResolutionHook(*(int*)a, *(int*)b); return 0;
    case Op::WmScreenResSet: return t->SetScreenResolutionHook((int)a, (int)b) ? 1 : 0;
    default: return 0;
    }
}

// R6 WON GUI round 35: the platform manager (the port's PlatWindowManager.cpp, folded into WindowManager)
namespace WONAPI {
static_assert(sizeof(PlatInputEvent) == sizeof(EeWonPlatEvent), "platwm.rs reads PlatInputEvent as EeWonPlatEvent");


// The Rust manager's calls on the windows and the platform (EeWonPlatWmOp), each the original's statement
static intptr_t PlatWmHost(void* inMe, EeWonPlatWmOp inOp, intptr_t a, intptr_t b, intptr_t c, intptr_t d)
{
    WindowManager* me = (WindowManager*)inMe;
    Window* w = (Window*)a;
    typedef EeWonPlatWmOp Op;
    switch (inOp) {
    case Op::IsUiThread: return PlatCurrentThreadId() == WindowManager::GetThreadId();
    case Op::ClosePopup: w->ClosePopup(NULL); return 0;
    case Op::Modifiers: return (intptr_t)PlatModifiers();
    case Op::ClientSize: PlatWindowGetClientSize((PlatWindow*)a, (int32_t*)b, (int32_t*)b + 1); return 0;
    case Op::Minimize: PlatWindowMinimize((PlatWindow*)a); return 0;
    case Op::Wake: PlatWindowWake(); return 0;
    default: return 0;
    }
}
}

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
    this->mRust = ee_won_plat_wm_new(this, PlatWmHost);
    ee_won_wm_bind(this, this->mWmObj.p, this->mRust, WONImageHost); // the windows' Rust parts call it directly (gamewin.rs)
    this->mEventForward = NULL;
    ee_won_cursor_install_standard(WONCursorHost, &kCursorFns);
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

// R6 WON GUI round 35: the cursors are cursorobj.rs's (the kinds, the standard cursors' table); this is what they ask
// of the C++: the references a cursor keeps (a CursorRef's cursor, a ComponentCursor's component), another cursor's
// answers, and the handles
intptr_t WONAPI::WONCursorHost(EeWonCursorOp op, intptr_t a, intptr_t b, intptr_t c)
{
    typedef EeWonCursorOp Op;
    switch (op) {
    case Op::Native: return (intptr_t)((Cursor*)a)->GetNative();
    case Op::Component: return (intptr_t)((Cursor*)a)->GetComponent(*(int*)b, *(int*)c);
    case Op::Wrap: return (intptr_t)new Cursor((EeWonCursor*)a);
    case Op::RustOf: return (intptr_t)((Cursor*)a)->mRust;
    }
    return 0;
}

// ---- PlatNativeImage.cpp until R6 WON GUI round 39
// The WONAPI GUI's images on the platform layer (WONLobbyPlatform.h): the images' host, icons, cursors and
// DisplayContext::CreateImage. Replaces the GDI backend's MSNativeImage.cpp, MSRawImage.cpp and DisplayContext.cpp.
// R6 WONLobby round 24: the images themselves (the native images in software surfaces, their masks, the raw images'
// conversions, the texture pack's copies) are ee_won_gui's imgobj.rs; this is what they ask of the C++
// (WONImageHost: references, the handles, the surfaces, display contexts and Graphics, the draw plans' run).

namespace WONAPI {

void WONImageThrow(int inStatus) { FileReaderCheck(inStatus); }

// A blank (black) image of the given size at the lobby surface's pixel scale (the windows' offscreen images and
// what the GUI composes for them)
static NativeImage* NewOffscreen(int inWidth, int inHeight)
{
    WindowManager* theManager = WindowManager::GetDefaultWindowManager();
    return new Image(ee_won_image_new_native(WONImageHost, inWidth, inHeight, theManager != NULL && theManager->mRust != NULL ? theManager->GetPixelScale() : 1.0f));
}

// imgobj.rs reads a handle's mRust and a context's members in place (R6 WON GUI round 38)
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Winvalid-offsetof"
static_assert(offsetof(Image, mRust) == EE_WON_IMAGE_RUST_AT && offsetof(DisplayContext, mSurface) == EE_WON_CONTEXT_AT &&
              offsetof(DisplayContext, mGraphics) == EE_WON_CONTEXT_AT + sizeof(void*) &&
              offsetof(DisplayContext, mPixelScale) == EE_WON_CONTEXT_AT + 2 * sizeof(void*),
              "imgobj.rs's EeWonDisplayContextRec");
#pragma clang diagnostic pop

static intptr_t Held(RefCount* inObject)
{
    if (inObject != NULL)
        inObject->AddRef();
    return (intptr_t)inObject;
}

intptr_t WONImageHost(EeWonImageHost op, intptr_t a, intptr_t b, intptr_t c, intptr_t d)
{
    typedef EeWonImageHost H;
    switch (op) {
        case H::Wrap: {
            EeWonImage* theRust = (EeWonImage*)a;
            Image* theImage;
            switch (ee_won_image_kind(theRust)) {
                case EeWonImageKind::Stretch: theImage = new StretchImage(theRust); break;
                case EeWonImageKind::StretchCenter: theImage = new StretchCenterImage(theRust); break;
                default: theImage = new Image(theRust); break;
            }
            return (intptr_t)theImage;
        }
        // (a Graphics' translation, context, plan and image draw, its making and freeing are gfxrun.rs's: R6 WON GUI
        // round 39)
        // (the surface is the Rust image's own: no SurfaceBase, R6 WON GUI round 36)
        case H::NewContext: return Held(new DisplayContext((EeWonSurface*)a, *(const float*)b));
        case H::CreateImage: return Held(NewOffscreen((int)b, (int)c));
        case H::Decode: {
            SmartPtr<NativeImage> theImage = WindowManager::GetDefaultWindowManager()->DecodeImage((const char*)a);
            return Held(theImage.get());
        }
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
    case Op::WinTick: return (intptr_t)(uint32_t)WONTickCount();
    // (the offscreen image is gamewin.rs's: R6 WON GUI round 40)
    case Op::WinAllowClose: return 1; // (no window ever had an allow-close function)
    case Op::WinStdArrow: return (intptr_t)Cursor::GetStandardCursor(StandardCursor_Arrow);
    case Op::WinCursorNative: return (intptr_t)((Cursor*)a)->GetNative();
    case Op::WinPlatformFont: sWinHostFont = t->PlatformGetFont(*(const FontDescriptor*)a); return 0;
    case Op::WinHostFont: return (intptr_t)sWinHostFont.get();
    case Op::WinHostFontClear: sWinHostFont = SmartPtr<Font>(); return 0;
    default: return 0;
    }
}

// R6 WON GUI round 35: the platform window (the port's PlatGUIWindow.cpp, folded into Window)
namespace WONAPI {
// The Rust window's calls on its shell (EeWonPlatWinOp), each the original's statement
static intptr_t PlatWinHost(void* inMe, EeWonPlatWinOp inOp, intptr_t a, intptr_t b, intptr_t c, intptr_t d)
{
    Window* me = (Window*)inMe;
    typedef EeWonPlatWinOp Op;
    switch (inOp) {
    case Op::WindowCreate: ee_won_win_create(me->mWinObj.p, (int)c, (int)d); return 0; // the default icon, the parent, the root's size, the manager
    case Op::NewContext: me->mDisplayContext = new DisplayContext(NULL); return 0;
    // (the offscreen image and its paints are gamewin.rs's: R6 WON GUI round 40)
    case Op::ApplyCursor: ee_won_cursor_apply(a != 0 ? ((Cursor*)a)->mRust : NULL, (void (*)(int32_t))PlatCursorShow); return 0;
    case Op::CursorShow: PlatCursorShow((int)a); return 0;
    case Op::PlatMinimize: PlatWindowMinimize((PlatWindow*)a); return 0;
    default: return 0;
    }
}
}

// Creates a closed window on the default window manager with a new root container and the title "Sierra App" (the
// Rust window: closed, hidden, no parent, the mouse outside, sizes 0..64000)
Window::Window()
{
	this->mWinObj.p = ee_won_win_new(this, ee_won_guicpp_win_call);
	this->mManager = WONAPI::WindowManager::GetDefaultWindowManager();
	this->mRoot = new RootContainer(this);
	this->mRust = ee_won_plat_win_new(this, PlatWinHost);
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

// Creates an image of the given size for the window's display (one reference)
SmartPtr<NativeImage> Window::CreateImage(int theWidth, int theHeight)
{
	return WONImageAdopt<NativeImage>(WONImageHost(EeWonImageHost::CreateImage, 0, theWidth, theHeight, 0));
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
        return new RawImage(ee_won_image_new_raw8(WONImageHost,10,10));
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

// The GUI's clipboard on the platform layer (PlatClipboard.cpp folded in, R6 WON GUI round 37): UTF-8 text
// through PlatClipboardGetText/SetText (decision D6)
namespace WONAPI {

// R6 WON GUI round 35: both methods are clipobj.rs's (the conversions between the platform's UTF-8 text and the
// GUI's wide text); these are the platform's calls it makes
static const EeWonClipFns kClipFns = {PlatClipboardGetText, PlatClipboardSetText, free};

// Returns the clipboard's text; empty when it holds none
GUIString Clipboard::Get() { return GUIString(std::wstring((const wchar_t*)ee_won_clip_get(&kClipFns))); }

// Replaces the clipboard's contents with the string
void Clipboard::Set(const GUIString& theStr) { ee_won_clip_set(&kClipFns, theStr.mData->mText, theStr.length()); }

} // namespace WONAPI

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

// ---- BackgroundGrabber.cpp until R6 WON GUI round 39
// BackgroundGrabber (R6 WON round 37): the Rust grabber (rust/crates/ee_won_gui/src/grabobj.rs) holds the captured image's
// place, its clip, the flags, the translucent colour and level and the capture's order and runs every method (the
// capture, the debug window, the tint, putting the background back); this is its host (the component, the Graphics,
// the background image, the debug window) and the constructor and destructor.

typedef EeWonGrab Gb;
static_assert(offsetof(BackgroundGrabber, mBGImage) == 0 && sizeof(SmartPtr<NativeImage>) == sizeof(void*) &&
              offsetof(BackgroundGrabber, mRust) == 2 * sizeof(void*), "grabobj.rs reads the image and its grabber");
static_assert(ComponentFlag_DebugBG == EE_WON_GRAB_FLAG_DEBUG_BG && ComponentFlag_Translucent == EE_WON_GRAB_FLAG_TRANSLUCENT,
              "grabobj.rs flags");

// the grabber's calls out, each one of the original's statements (R6 WON round 34: their runs are grabobj.rs's; the
// component's and the background image's are grabobj.rs's own in the game, R6 WON GUI round 39)
extern "C" intptr_t ee_won_guicpp_grab_call(void* inMe, EeWonGuiOp op, intptr_t a, intptr_t b, intptr_t c, intptr_t d)
{
    BackgroundGrabber* t = (BackgroundGrabber*)inMe;
    Component* comp = (Component*)b;
    if (op != EeWonGuiOp::Grab)
        return 0;
    switch ((Gb)a) {
    case Gb::DebugExists: return t->mDebugWindow.get() != NULL ? 1 : 0;
    case Gb::DebugNew: t->mDebugWindow = CreateNativeWindow(); return 0;
    case Gb::DebugParent: t->mDebugWindow->SetParent(comp->GetRoot()); return 0;
    case Gb::DebugStyle: t->mDebugWindow->SetStyle(0x40); return 0;
    case Gb::DebugCreateAt: t->mDebugWindow->Create(WONRectangle(0, 0, (int)c, (int)d)); return 0;
    case Gb::DebugRemoveAll: t->mDebugWindow->mRoot.get()->RemoveAllChildren(); return 0;
    case Gb::DebugAddImage: t->mDebugWindow->AddComponent(new ImageComponent(t->mBGImage.get())); return 0;
    case Gb::ScreenRect: comp->GetRoot()->GetRect(*(WONRectangle*)c, false); return 0;
    case Gb::DebugPos: t->mDebugWindow->SetPosSize((int)c, (int)d, -1, -1); return 0;
    case Gb::DebugInvalidate: t->mDebugWindow->mRoot.get()->Invalidate(); return 0;
    default: return 0;
    }
}

// Creates a grabber with no captured background and a half-strength translucent tint (the Rust grabber's state)
BackgroundGrabber::BackgroundGrabber()
{
    this->mRust = ee_won_grab_new(this, ee_won_guicpp_grab_call);
}

// Destroys the grabber: the Rust grabber goes, then the image and the debug window
BackgroundGrabber::~BackgroundGrabber()
{
    ee_won_grab_free(this->mRust);
}

// ---- ComponentConfigHost.cpp until R6 WON GUI round 43
// The component configs (R6 WONLobby round 25): ComponentConfig's readers, look-ups, config map and instructions,
// ResourceConfig and ResourceConfigTable are ee_won_gui's compcfg.rs objects; their forwards and host are
// ee/wonapi/WONCompCfg.inl. This unit compiles them, the load of a config file (ReadConfig_Unsafe: ee_won_gui's
// cfgload.rs over ee/wonapi/WONCfgLoad.inl), the table reader's host (the 49 table-shaped config handlers are
// ee_won's cfgtab.rs programs; their reads, frame and setters are ee/wonapi/WONCfgTable.inl, shared with
// tests/won/won_cfgtab_test.cpp; ConfigTableHost.cpp until R6 WON lobby and network round 39), the config subclasses'
// bodies, the GUI types' registrations (WONGUIConfig.cpp until that round), and keeps the statics and the
// missing-component report.
bool gShowParseTime = false; // (SHOWPARSETIME sets it during a parse: WONCfgTable.inl)
int gLinesParsed = 0; // (WONCfgTable.inl counts the lines)
namespace WONAPI {
// a config subclass's body in ee_won_gui cfgbody.rs (R6 WON round 34; its host: WONCfgBody.inl, below)
intptr_t CfgBodyCall(ComponentConfig* inConfig, EeWonCfgBody inBody, intptr_t a = 0, intptr_t b = 0, intptr_t c = 0);
// The media configs (R6 WON GUI round 36): the original's ImageConfig, StretchImageConfig, StretchCenterImageConfig,
// ImageFilterConfig, FontConfig, PercentLayoutConfig and ColorSchemeConfig are one class, MediaConfig, their kind
// (mKind) the original's class; their instructions are their kinds' tables (ee_won_gui cfgkind.rs, cfgtab.rs), their
// bodies cfgbody.rs's (WONCfgBody.inl). It holds every kind's members; each kind uses its own (the image's, the
// stretch images' raw aliases of it, the filter's raw image, the font's, the percent layout's, the scheme's).
class MediaConfig : public ComponentConfig {
public:
    explicit MediaConfig(EeWonCfgKind inKind); // the kind's constructor (below)
    virtual bool PreParse(ConfigParser*); // the percent layout's and the scheme's own; the base's for the others
    virtual bool PostParse(ConfigParser*) { return true; } // 0x3099f0, 0x7099f0, 0x787ff0: no desired size
    virtual bool GetNamedValue(const std::string&,int&); // the font's (0x38a580) and the images' (0x38b370)
    bool Is(EeWonCfgKind inKind) const { return ee_won_cfg_kind_is(this->mKind,inKind); }
    Image* GetImage(); // an image kind's (the filter's 0x38cc80 builds its native image)
    RawImage* GetRawImage() { return this->mKind==EeWonCfgKind::ImageFilter ? this->mRawImage.get() : NULL; }
    void SetRawImage(RawImage*); //38c6e0 (the filter)
    Font* GetFont(); // 0x38a300; recalculates the font on demand
    void SetFont(Font*); //38a3e0
    SmartPtr<Image> mImage; StretchImage* mStretchImage; StretchCenterImage* mStretchCenterImage; // raw aliases
    SmartPtr<RawImage> mRawImage; bool mImageIsRawImage;
    SmartPtr<Font> mFont; FontDescriptor mDescriptor; bool mNeedRecalcFont;
    Component* target; Component* refs[4]; int params[8]; // the percent layout's, borrowed
    SmartPtr<ColorScheme> mColorScheme; // the scheme's, owned
};
// the original classes' names
typedef MediaConfig ImageConfig; typedef MediaConfig StretchImageConfig; typedef MediaConfig StretchCenterImageConfig;
typedef MediaConfig ImageFilterConfig; typedef MediaConfig FontConfig;
typedef MediaConfig PercentLayoutConfig; typedef MediaConfig ColorSchemeConfig;
// whether a config is of a media kind (a world's stand-ins answer by their classes: WONCompCfg.inl)
template<class T> bool WONCfgIs(ConfigObject* inConfig, EeWonCfgKind inKind)
{ MediaConfig* m = dynamic_cast<MediaConfig*>(inConfig); return m != NULL && m->Is(inKind); }
#include "ee/wonapi/WONCompCfg.inl"

SmartPtr<ResourceConfigTable> ComponentConfig::mResourceConfigTable;

#include "ee/wonapi/WONCfgLoad.inl" // ReadConfig_Unsafe (R6 WON round 34: cfgload.rs)

// The init record (type 2) that hands the configuration to InitComponent
ComponentConfigInit::ComponentConfigInit(ComponentConfig* theConfig) : ComponentInit{2}, mConfig(theConfig) {}

// A container configuration of a container kind with no layout reference and layout id 0
ContainerConfig::ContainerConfig(EeWonCfgKind inKind) : ComponentConfig(inKind), mContainer(NULL), mLayoutRef(NULL), mCurLayoutId(0) {}
// The component as the container (the original's ScreenContainerConfig bound the component's base alone: no container)
void ContainerConfig::SetComponent(Component* component)
{
    ComponentConfig::SetComponent(component);
    if(this->mKind!=EeWonCfgKind::ScreenContainer) this->mContainer=static_cast<Container*>(component);
}
// Sets the component the config reads its settings into
void ComponentConfig::SetComponent(Component* component)
{
    this->mComponent=component;
}

// The component configured under the name, or NULL when there is none
Component* ComponentConfigGet(ComponentConfig* config,const char* name)
{
    return config->Fn386860(std::string(name));
}
void CfgSkinClickSound(ComponentConfig*); // below
#include "ee/wonapi/WONCfgTable.inl"
#include "ee/wonapi/WONCfgBody.inl" // the config subclasses' bodies (R6 WON round 34: cfgbody.rs)

// What the handlers' units kept besides their instructions (ButtonConfig.cpp's FITTEXT, WONSkinConfig's click sound);
// since R6 WONLobby round 26 the bindings, predefined children and named values of the deleted config classes are their
// kinds' (ee_won_gui cfgkind.rs, WONCompCfg.inl).
// A config of a kind: a ContainerConfig for the container kinds, a MediaConfig for the media kinds (the original
// classes' constructors)
ComponentConfig* CfgNewOfKind(EeWonCfgKind inKind)
{
    typedef EeWonCfgKind K;
    if(ee_won_cfg_kind_is(inKind,K::Container)) return new ContainerConfig(inKind);
    if(ee_won_cfg_kind_is(inKind,K::Image) || inKind==K::Font || inKind==K::PercentLayout || inKind==K::ColorScheme) return new MediaConfig(inKind);
    return new ComponentConfig(inKind);
}
// Grows the button to fit the largest of a comma-separated list of texts, keeping its current text (cfgbody.rs)
void ComponentConfig::HandleFitText() { CfgBodyCall(this, EeWonCfgBody::FitText); }
// WONSkinConfig's BUTTONCLICKSOUND: a sound read, then the click sound of the skin's template buttons and every named
// button type
void CfgSkinClickSound(ComponentConfig* inConfig)
{
    SmartPtr<Sound> sound=inConfig->ReadSound();
    ee_won_skin_click_sound(WONSkinGlobal(),sound.get());
}
// Reads a PERCENTLAYOUT group into a percent layout (relative to the component if no reference is given) or a
// COLORSCHEME group into the container's colour scheme; other instructions go to the base config (cfgbody.rs)
bool ContainerConfig::HandleInstruction(ConfigParser* p, const std::string& t) { return CfgBodyCall(this, EeWonCfgBody::ContainerInstruction, (intptr_t)p, (intptr_t)t.data(), (intptr_t)t.size()) != 0; }
// ---- the media configs (R6 WON GUI round 36: the original's image, font, percent layout and colour scheme config
// classes as kinds; their bodies cfgbody.rs's; ComponentLayoutConfigs.cpp, FontConfig.cpp and ImageConfig.cpp held
// nothing else)
// A config of a media kind: the image kinds and the font make no child components; a stretch image config makes its
// empty image (0x38b4e0, 0x38bf90), a scheme config its own colour scheme (0x788260); a percent layout config has no
// references and every parameter unset (0x787fb0); a font config needs its font looked up (0x38a1c0)
MediaConfig::MediaConfig(EeWonCfgKind inKind) : ComponentConfig(inKind), mStretchImage(NULL), mStretchCenterImage(NULL),
    mImageIsRawImage(false), mNeedRecalcFont(true), target(NULL), refs(), params{-1,-1,-1,-1,-1,-1,-1,-1}
{
    this->mHaveInitedComponents=inKind!=EeWonCfgKind::PercentLayout && inKind!=EeWonCfgKind::ColorScheme;
    if(inKind==EeWonCfgKind::StretchImage) this->mImage=this->mStretchImage=new StretchImage(NULL,0,0,0,0);
    if(inKind==EeWonCfgKind::StretchCenterImage) this->mImage=this->mStretchCenterImage=new StretchCenterImage;
    if(inKind==EeWonCfgKind::ColorScheme) this->mColorScheme=new ColorScheme;
}
// The percent layout finds the component it is named after in the parent config (an error if it is missing); the
// scheme starts from the colours of the nearest parent component with its own scheme, else the window manager's
bool MediaConfig::PreParse(ConfigParser* p)
{
    if(this->mKind==EeWonCfgKind::PercentLayout) return CfgBodyCall(this, EeWonCfgBody::PercentPreParse, (intptr_t)p) != 0;
    if(this->mKind==EeWonCfgKind::ColorScheme) return CfgBodyCall(this, EeWonCfgBody::SchemePreParse, (intptr_t)p) != 0;
    return ComponentConfig::PreParse(p);
}
// The font's SIZE or HEIGHT (false without a font), the image's WIDTH or HEIGHT; false for other names
bool MediaConfig::GetNamedValue(const std::string& n, int& v)
{
    if(this->mKind==EeWonCfgKind::Font) return CfgBodyCall(this, EeWonCfgBody::FontNamed, (intptr_t)n.data(), (intptr_t)n.size(), (intptr_t)&v) != 0;
    if(this->Is(EeWonCfgKind::Image)) return CfgBodyCall(this, EeWonCfgBody::ImageNamed, (intptr_t)n.data(), (intptr_t)n.size(), (intptr_t)&v) != 0;
    return ComponentConfig::GetNamedValue(n, v);
}
// The configured font, first fetched from the default window when the descriptor changed and no matching font is
// held (cfgbody.rs)
Font* MediaConfig::GetFont() { return (Font*)CfgBodyCall(this, EeWonCfgBody::FontGet); }
// Sets the font directly, taking its descriptor, so no lookup is needed
void MediaConfig::SetFont(Font* f) { CfgBodyCall(this, EeWonCfgBody::FontSet, (intptr_t)f); }
// The filter's raw image (also as the current image), its native image not yet built
void MediaConfig::SetRawImage(RawImage* inImage)
{
    this->mRawImage=inImage;
    this->mImage=inImage;
    this->mImageIsRawImage=true;
}
// The image; the filter's first converts a pending raw image to a native one on the default window (cfgbody.rs)
Image* MediaConfig::GetImage() { return this->mKind==EeWonCfgKind::ImageFilter ? (Image*)CfgBodyCall(this, EeWonCfgBody::FilterImage) : this->mImage.get(); }
// Registers the base GUI component types and their configs' kinds, then the Windows skin's, the image and font
// configs, the WON skin's, and the Ok and Cancel control ids (the Windows skin's MSComponentConfigRegistration.cpp,
// the WON skin's WONControlsConfigRegistration.cpp: guireg.rs has the names, kinds, shells and skin copies); the host
// answers the factories of the components that are C++ classes
static intptr_t RegHost(EeWonGuiReg inEntry)
{
    typedef EeWonGuiReg E;
    switch (inEntry) {
    case E::Component: return (intptr_t)NewComponentOf<Component>;
    case E::LayoutPoint: return (intptr_t)NewComponentOf<LayoutPoint>;
    case E::Container: return (intptr_t)NewComponentOf<Container>;
    case E::Dialog: return (intptr_t)NewComponentOf<Dialog>;
    case E::ImageButton: return (intptr_t)NewComponentOf<ImageButton>;
    case E::Label: return (intptr_t)NewComponentOf<Label>;
    case E::ListArea: return (intptr_t)NewComponentOf<ListArea>;
    case E::MultiListArea: return (intptr_t)NewComponentOf<MultiListArea>;
    case E::MultiListHeader: return (intptr_t)NewComponentOf<MultiListHeader>;
    case E::InputBox: return (intptr_t)NewComponentOf<InputBox>;
    case E::Splitter: return (intptr_t)NewComponentOf<Splitter>;
    case E::TextArea: return (intptr_t)NewComponentOf<TextArea>;
    case E::TabCtrl: return (intptr_t)NewComponentOf<TabCtrl>;
    case E::TreeArea: return (intptr_t)NewComponentOf<TreeArea>;
    case E::RectangleComponent: return (intptr_t)NewComponentOf<RectangleComponent>;
    case E::RectangleComponent3D: return (intptr_t)NewComponentOf<RectangleComponent3D>;
    case E::ImageComponent: return (intptr_t)NewComponentOf<ImageComponent>;
    case E::ScreenContainer: return (intptr_t)NewComponentOf<ScreenContainer>;
    case E::WONSkin: return (intptr_t)NewComponentOf<Component>;
    case E::WONButtonSkin: return (intptr_t)NewComponentOf<WONButton>;
    default: return 0;
    }
}
void WONGUIConfig_Init(ResourceConfigTable*) { ee_won_gui_config_init(RegHost); }
}

// ---- GuiHost.cpp until R6 WON GUI round 43
// WONGUI's component objects in Rust (R6 WON rounds 21-22): the one outward call table, ee_won_guicpp_call
// (rust/crates/ee_won_gui/src/guihost.rs EeWonGuiOp), and the C++ left of the classes that moved: the TextArea's
// constructor and destructor and the segments it makes (the Rust TextArea is textobj.rs); the InputBox's
// constructor and destructor (the Rust InputBox is inputobj.rs); the Label's constructor and
// destructor (the Rust Label is labelobj.rs); the Splitter's (splitobj.rs); the Scrollbar's (barobj.rs); the Scroller's (scrollerobj.rs); the ScrollArea's (paneobj.rs); the ListArea's and its items'
// defaults (listobj.rs). Each op is a run of the
// original's C++ statements with no decision between them.

typedef EeWonGuiField Fd;

// the standard cursor a host op names (guihost.rs over cursorobj.rs's table; NULL for none)
static Cursor* CursorOf(intptr_t inCursor) { return (Cursor*)ee_won_gui_cursor(inCursor); }

// a component's services, the same for every component object (the members', Component's own calls and the
// container's are gamewin.rs common_op's in the game: R6 WON GUI round 37)
static intptr_t ComponentOp(Component* c, Op op, intptr_t a, intptr_t b)
{
    switch (op) {
    case Op::SetParentCursor: c->mParent->SetCursor(CursorOf(a)); return 0;
    // (FireEvent is gamewin.rs common_op's in the game: R6 WON GUI round 39; the type Rust's map, which the goldens
    // check against the enum: round 23's lists fired ListSelChanged here as InputTextChanged)
    // ClipboardTake, ClipboardSet, TextStore and Filter are guisplit.rs's over these and its texts (R6 WON GUI round 39)
    case Op::ClipboardText: return (intptr_t)NewGUIStringData(Clipboard::Get());
    case Op::ClipboardSetText: Clipboard::Set(*(const GUIString*)a); return 0;
    default: return 0;
    }
}

static TextSegment* Seg(intptr_t a) { return (TextSegment*)a; }
// a font's descriptor with the underline style (the text area's link font)
static FontDescriptor Underlined(FontDescriptor inDescriptor)
{
    inDescriptor.mStyle |= FontStyle_Underline;
    return inDescriptor;
}

extern "C" intptr_t ee_won_guicpp_text_call(void* inComp, EeWonGuiOp op, intptr_t a, intptr_t b, intptr_t c, intptr_t /*d*/)
{
    TextArea* t = (TextArea*)inComp;
    switch (op) {
    // (the fields, ScrollTranslate and the segments' references are gamewin.rs list_host_op's in the game)
    // LinkActivated is guisplit.rs's over these two (R6 WON round 33); a segment's members, a link's state and the
    // copy's text are gamewin.rs text_host_op's in the game (R6 WON GUI round 40)
    case Op::TextDeliverLinkEvent: t->DeliverEvent(TextLinkActivatedEvent(t, Seg(a)), false); return 0;
    case Op::SegIsLink: return Seg(a)->IsLink() ? 1 : 0;
    case Op::TextDrawSeg: WONDrawOne(*(Graphics*)a, *(const EeWonDrawOp*)b, WONDrawSlots(Seg(c)->mFont.get(), &Seg(c)->mText), WONDrawNoCall()); return 0;
    // the constructor's statements (guictor.rs; the others, the selection colour and the added segments and parts are
    // gamefwd.rs area_op's in the game: R6 WON GUI round 41)
    case Op::CtorLinkFontUnderline: t->SetLinkFont(t->GetFont(Underlined(t->mFont->GetDescriptor()))); return 0;
    case Op::SegNew: return (intptr_t)new TextSegment;
    default: return ComponentOp(t, op, a, b);
    }
}

namespace WONAPI {
// Creates an empty text area with word wrap and selection on, the named TextArea/TextAreaLink fonts
// (the Rust area holds the flags, limits, indent and alignment; the statements are guictor.rs's)
TextArea::TextArea() : EeWonTextAreaRec{}
{
    ee_won_gui_construct(reinterpret_cast<void**>(&this->mRust), ee_won_text_new(this, ee_won_gui_text_game), this,
                         ee_won_gui_text_game, EeWonGuiCtor::TextArea, 0);
}
// Destroys the text area: the Rust area gives its segments back
TextArea::~TextArea() { ee_won_text_free(this->mRust); }

// Appends a text segment in the area's text colour (0x00713c60); the overloads below take a colour
void TextArea::AddSegment(const GUIString& text,bool lineBreak)
{
    this->AddSegment(text,this->mTextColor,lineBreak);
}
// Appends a text segment in the given colour and the area's font (the body at 0x00713c80)
void TextArea::AddSegment(const GUIString& text,int color,bool lineBreak)
{
    ee_won_gui_add_segment(this, ee_won_gui_text_game, &text, color, this->mFont.get(), lineBreak);
}
// Appends a text segment in the given colour and font (the body at 0x00713da0)
void TextArea::AddSegment(const GUIString& text,int color,Font* font,bool lineBreak)
{
    ee_won_gui_add_segment(this, ee_won_gui_text_game, &text, color, font, lineBreak);
}

// Appends text split at CR, LF and CRLF into one line-broken segment per line; the last line breaks
// only when lineBreak is set
void TextArea::AddFormatedText(const GUIString& text,bool lineBreak)
{
    ee_won_gui_add_formatted(this,ee_won_gui_text_game,&text,text.mData->mText,text.length(),sizeof(wchar_t),lineBreak);
}
}

// ---- the input box

// (the font measures, the text stores, the colours, the icon and the filter are inputobj.rs game_host_op's over the
// members in place: R6 WON GUI round 41; the numeric filter, the slots' draw and the backgrounds' paints: round 43)
extern "C" intptr_t ee_won_guicpp_input_call(void* inComp, EeWonGuiOp op, intptr_t a, intptr_t b, intptr_t /*c*/, intptr_t /*d*/)
{
    return ComponentOp((InputBox*)inComp, op, a, b);
}

namespace WONAPI {
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Winvalid-offsetof"
static const EeWonInputAt kInputAt = {offsetof(InputBox, mText), offsetof(InputBox, mIcon),
                                      offsetof(InputBox, mFont),
                                      offsetof(InputBox, mSelColor), offsetof(Font, mRust),
                                      offsetof(InputBox, mBackground), offsetof(InputBox, mDisabledBackground)};
// InputBox's record EeWonInputBoxRec (records.rs), read and set in place in the game
static_assert(offsetof(InputBox, mUseDisabledColors) == EE_WON_INPUT_BOX_AT, "records.rs's EeWonInputBoxRec");
#pragma clang diagnostic pop
static_assert(sizeof(SmartPtr<Font>) == sizeof(void*) && sizeof(SelectionColor) == sizeof(EeWonSelColor), "inputobj.rs EeWonInputAt");
[[maybe_unused]] static const bool sInputAt = (ee_won_input_members_register(&kInputAt), true);
// Creates an empty input box with the InputBox font, system colours and the I-beam cursor (the Rust box holds the
// rest: the 500 ms blink, the 100-entry input history, the padding)
InputBox::InputBox() : EeWonInputBoxRec{}
{
    ee_won_gui_construct(reinterpret_cast<void**>(&this->mRust), ee_won_input_new(this, ee_won_gui_input_game), this,
                         ee_won_gui_input_game, EeWonGuiCtor::InputBox, 0);
}
// Destroys the input box: the Rust box goes
InputBox::~InputBox() { ee_won_input_free(this->mRust); }
}

// ---- the label

// (the wrapped text's methods are wrapobj.rs's in the game: R6 WON GUI round 40; CtorWrapNew is wrapobj.rs
// label_new_text's: round 41; the background's paint and the wrapped text's draw are gamefwd.rs area_op's: round 43)
extern "C" intptr_t ee_won_guicpp_label_call(void* inComp, EeWonGuiOp op, intptr_t a, intptr_t b, intptr_t /*c*/, intptr_t /*d*/)
{
    return ComponentOp((Label*)inComp, op, a, b);
}

namespace WONAPI {
// Creates an empty, clipped label with the Label font, no wrapping and no background colour (the Rust label holds
// the colour, the top-left alignment and the zero padding)
Label::Label()
{
    ee_won_gui_construct(reinterpret_cast<void**>(&this->mRust), ee_won_label_new(this, ee_won_gui_label_game), this,
                         ee_won_gui_label_game, EeWonGuiCtor::Label, 0);
}
// Destroys the label: the Rust label goes
Label::~Label() { ee_won_label_free(this->mRust); }
}

// ---- the splitter

extern "C" intptr_t ee_won_guicpp_split_call(void* inComp, EeWonGuiOp op, intptr_t a, intptr_t b, intptr_t c, intptr_t d);
static Component* Comp(intptr_t a) { return (Component*)a; }

// a container's children (`a` a child `Component*`), the same for the splitter and the scroll bar
static intptr_t ContainerOp(Container* t, Op op, intptr_t a, intptr_t b, intptr_t c)
{
    switch (op) {
    // (the children's references, size and parent are gamewin.rs common_op's in the game: R6 WON GUI round 38)
    case Op::NewComponent: return (intptr_t)new Component;
    case Op::ChildLayoutDrag: ((Container*)Comp(a))->Fn2F6140(Comp(b), 3, (Container*)Comp(a), 0, 0, 0, 0, 0); return 0;
    default: return ComponentOp(t, op, a, b);
    }
}

namespace WONAPI {
// Creates an empty clipping splitter (the Rust splitter holds the split at 50% / 50% and no minimum pane sizes)
Splitter::Splitter()
{
    ee_won_gui_construct(reinterpret_cast<void**>(&this->mRust), ee_won_split_new(this, ee_won_gui_split_game), this,
                         ee_won_gui_split_game, EeWonGuiCtor::Splitter, 0);
}
// Destroys the splitter: the Rust splitter gives its buttons and drag handles back
Splitter::~Splitter() { ee_won_split_free(this->mRust); }
}

extern "C" intptr_t ee_won_guicpp_split_call(void* inComp, EeWonGuiOp op, intptr_t a, intptr_t b, intptr_t c, intptr_t /*d*/)
{
    return ContainerOp((Splitter*)inComp, op, a, b, c); // (the buttons' calls are gamefwd.rs's: R6 WON GUI round 41)
}

// ---- the scroll bar

extern "C" intptr_t ee_won_guicpp_bar_call(void* inComp, EeWonGuiOp op, intptr_t a, intptr_t b, intptr_t c, intptr_t /*d*/)
{
    Scrollbar* t = (Scrollbar*)inComp;
    switch (op) {
    case Op::NewButton: return (intptr_t)static_cast<Component*>(new Button);
    default: return ContainerOp(t, op, a, b, c);
    }
}

namespace WONAPI {
// Creates an empty vertical or horizontal scrollbar (the Rust bar holds the line steps 10, the page step 50 and a
// resizing thumb of at least 10)
Scrollbar::Scrollbar(bool vertical) { this->mRust=ee_won_bar_new(this,ee_won_guicpp_bar_call,vertical); }
// Destroys the scrollbar: the Rust bar gives the thumb, the track and the arrows back
Scrollbar::~Scrollbar() { ee_won_bar_free(this->mRust); }
}

// ---- the scroller (`a` the scroll area or a bar)

extern "C" intptr_t ee_won_guicpp_scroller_call(void* inComp, EeWonGuiOp op, intptr_t a, intptr_t b, intptr_t c, intptr_t /*d*/)
{
    Scroller* t = (Scroller*)inComp;
    ScrollArea* area = static_cast<ScrollArea*>(Comp(a));
    switch (op) {
    case Op::ComponentHandleEvent: t->Component::HandleComponentEvent((ComponentEvent*)a); return 0;
    case Op::VirtSizeChanged: t->Virtual08(); return 0;
    case Op::VirtNotifyScrollChange: t->NotifyScrollChange(a != 0); return 0;
    case Op::AreaAdjustPosition: area->AdjustPosition(b != 0); return 0;
    case Op::AreaMouseWheel: return area->MouseWheel((int)b) ? 1 : 0;
    default: return ContainerOp(t, op, a, b, c);
    }
}

namespace WONAPI {
// Creates a scroller with no scroll area (the Rust scroller; a ScrollbarScroller's bars start without, both
// conditions Enable)
Scroller::Scroller() { this->mRust=ee_won_scroller_new(this,ee_won_guicpp_scroller_call); }
// Destroys the scroller: the Rust scroller gives the bars and the scroll area back (the implicit destructors
// 0x003001e0 and 0x00300060)
Scroller::~Scroller() { ee_won_scroller_free(this->mRust); }
}

// ---- the scroll area

extern "C" intptr_t ee_won_guicpp_pane_call(void* inComp, EeWonGuiOp op, intptr_t a, intptr_t b, intptr_t c, intptr_t /*d*/)
{
    ScrollArea* t = (ScrollArea*)inComp;
    switch (op) {
    case Op::ContainerPaint: t->Container::Paint(*(Graphics*)a); return 0;
    case Op::VirtAdjustPosition: t->AdjustPosition(a != 0); return 0;
    case Op::VirtSizeChanged: t->Virtual08(); return 0;
    case Op::VirtScrollSizeChanged: t->ScrollSizeChanged(); return 0;
    case Op::VirtScrollPaint: t->ScrollPaint(*(Graphics*)a); return 0;
    case Op::ScrollerNotify: static_cast<Scroller*>(Comp(a))->NotifyScrollChange(b != 0); return 0;
    case Op::ScrollerAsBars:
        return (intptr_t)static_cast<Component*>(dynamic_cast<ScrollbarScroller*>(static_cast<Scroller*>(Comp(a))));
    case Op::NewScrollbarScroller: return (intptr_t)static_cast<Component*>(new ScrollbarScroller);
    // the constructor's statements (guictor.rs)
    case Op::CtorViewportNew: t->mViewport=new ScrollAreaViewport(t); return 0;
    default: return ContainerOp(t, op, a, b, c);
    }
}

namespace WONAPI {
// Creates an empty scroll area with its viewport as its child (the Rust area holds the scroll amounts 10 and every
// other number 0, no scroller)
ScrollArea::ScrollArea()
{
    ee_won_gui_construct(reinterpret_cast<void**>(&this->mPane), ee_won_pane_new(this, ee_won_guicpp_pane_call), this,
                         ee_won_guicpp_pane_call, EeWonGuiCtor::ScrollArea, 0);
}
// Destroys the scroll area: the Rust area goes (the implicit destructor 0x002fa790)
ScrollArea::~ScrollArea() { ee_won_pane_free(this->mPane); }
}

// ---- the list

static ListItem* Item(intptr_t a) { return (ListItem*)a; }

namespace WONAPI {
intptr_t ListAreaHostCall(ListArea* t, EeWonGuiOp op, intptr_t a, intptr_t b, intptr_t c, intptr_t d)
{
    switch (op) {
    // (the fields, the scroll pane's and Component's methods, the references and the items' members are gamewin.rs's
    // in the game: list_host_op, common_op; R6 WON GUI round 38)
    case Op::VirtAdjustPosition: t->AdjustPosition(a != 0); return 0;
    case Op::VirtSort: return t->Sort() ? 1 : 0;
    case Op::VirtNotifyMouseItemGone: t->NotifyMouseItemGone(); return 0;
    case Op::VirtListSelChangedHook: t->ListSelChangedHook(); return 0;
    case Op::SetCursorDefault: t->SetCursor(t->GetDefaultCursor()); return 0;
    // PointerOutside, TipShow, TipHide, QueueSubMenu and QueueMouseUp are guisplit.rs's over these (R6 WON round 33)
    case Op::TipNew: t->mItemToolTip = new ListAreaToolTip(t); return 0;
    case Op::TipDo: t->mItemToolTip->DoTip(Item(a)); return 0;
    case Op::DeliverItemClicked: {
        const EeWonItemClick* k = (const EeWonItemClick*)b;
        t->DeliverEvent(ListItemClickedEvent(t, Item(a), static_cast<MouseButton>(k->button),
                                                 t->CheckDoubleClick(k->button), k->up, k->x, k->y), false);
        return 0;
    }
    case Op::TipExists: return t->mItemToolTip.get() != NULL ? 1 : 0;
    case Op::TipEndCall: t->mItemToolTip->EndTip(); return 0;
    // (the items' virtuals, their compare and the sort are itemobj.rs's by the item's kind in the game: R6 WON GUI
    // round 43)
    case Op::SetCursor: t->SetCursor(CursorOf(a)); return 0;
    case Op::NewViewport: return (intptr_t)new ScrollAreaViewport(t);
    // the tree list and its rows (treeobj.rs)
    case Op::NewTreeItemRaw: return (intptr_t)new TreeItem;
    case Op::DeliverTreeOpened: t->DeliverEvent(TreeItemOpenedEvent(t, (TreeItem*)a), false); return 0;
    // the constructors' statements (guictor.rs: the list area's, the multi-column list's, the menu's)
    case Op::CtorMenuBackground: static_cast<PopupMenu*>(t)->SetBackground(WONShellNew(EeWonShellKind::MsPopup)); return 0;
    default: return ComponentOp(t, op, a, b);
    }
}
}

extern "C" intptr_t ee_won_guicpp_list_call(void* inComp, EeWonGuiOp op, intptr_t a, intptr_t b, intptr_t c, intptr_t d)
{
    return ListAreaHostCall((ListArea*)inComp, op, a, b, c, d);
}

namespace WONAPI {
// Creates an unselected, selectable list item with zero position and size
ListItem::ListItem() : EeWonListItemRec{false, true, EeWonListItemKind::Base, 0, 0, 0} {}

// Creates an empty, unsorted list box with the ListArea font, 2-pixel padding and focus (the Rust list holds the
// default flags: highlighted icons, full-row select, partial lines shown)
ListArea::ListArea() : EeWonListAreaRec{}
{
    ee_won_gui_construct(reinterpret_cast<void**>(&this->mRust), ee_won_list_new(this, ee_won_gui_list_game), this,
                         ee_won_gui_list_game, EeWonGuiCtor::ListArea, 0);
}
// Destroys the list box, closing an open item tooltip first; the Rust list gives its items back
ListArea::~ListArea()
{
    ee_won_gui_list_game(this, Op::TipEnd, 0, 0, 0, 0);
    ee_won_list_free(this->RustList());
}

// Adds a separator line to the popup menu and resizes the menu to fit (at least 100 pixels wide)
void PopupMenu::AddSeperator()
{
    this->InsertItem(new ComponentListItem(WONShellNew(EeWonShellKind::MsSeperator,6),true,false));
    this->SetSizeEqualToTotal(100,-1);
}
}

// ---- the multi-column list, its rows and header (multiobj.rs)



extern "C" intptr_t ee_won_guicpp_mhead_call(void* inComp, EeWonGuiOp op, intptr_t a, intptr_t b, intptr_t c, intptr_t /*d*/)
{
    MultiListHeader* t = (MultiListHeader*)inComp;
    switch (op) {
    case Op::RemoveChild: t->RemoveChild(Comp(a)); return 0;
    case Op::SetCursor: t->SetCursor(CursorOf(a)); return 0;
    default: return ContainerOp(t, op, a, b, c);
    }
}

namespace WONAPI {
// Creates a multi-column list area with the given column count and no sort (the Rust list holds the 5-pixel column
// border, no dynamic column, no width cap and auto grow off; the original reserved room for 11000 items)
MultiListArea::MultiListArea(int columns)
{
    ee_won_gui_construct(reinterpret_cast<void**>(&this->mMulti), ee_won_multi_new(this, ee_won_gui_list_game, this->RustList()), this,
                         ee_won_gui_list_game, EeWonGuiCtor::MultiListArea, columns);
}
// Destroys the list: the Rust list gives its columns' viewports back (the ListArea base then its rows)
MultiListArea::~MultiListArea() { ee_won_multi_free(this->mMulti); }
// Puts a text cell (the list's font and colour, an optional image) into a row's column; returns the row
MultiListItem* MultiListArea::SetString(int row,int column,const GUIString& text,Image* image)
{
    SmartPtr<TextListItem> item=new TextListItem;
    item->mText=text;
    item->mColor=this->mTextColor;
    item->mFont=this->mFont;
    item->mImage=image;
    return this->SetCell(row,column,item.get());
}
// Creates an empty row (the implicit constructor at 0x3fa110); the Rust row holds the cells
MultiListItem::MultiListItem() { this->mKind=EeWonListItemKind::MultiRow; this->mRow=ee_won_mrow_new(this,NULL); } // (its calls out are gamewin.rs's)
// Destroys the row (0x00703db0): the Rust row gives its cells back
MultiListItem::~MultiListItem() { ee_won_mrow_free(this->mRow); }

// Creates a clipped list header with sort arrows on, no sort column, attached to a list area
// (the Rust header: no drag, no sort column, sort arrows on)
MultiListHeader::MultiListHeader(MultiListArea* area)
{
    ee_won_gui_construct(reinterpret_cast<void**>(&this->mHead), ee_won_mhead_new(this, ee_won_guicpp_mhead_call), this,
                         ee_won_guicpp_mhead_call, EeWonGuiCtor::MultiListHeader, (intptr_t)area);
}
// Destroys the header: the Rust header goes (its buttons are the container's children)
MultiListHeader::~MultiListHeader() { ee_won_mhead_free(this->mHead); }
}

// ---- the tree list and its rows (treeobj.rs)



namespace WONAPI {
// Creates a closed row at indent 0 with no parent and no index (the Rust row)
TreeItem::TreeItem() { this->mKind=EeWonListItemKind::Tree; this->mNode=ee_won_tnode_new(this,NULL); } // (its calls out are gamewin.rs's)
// Destroys the row: the Rust row gives its children and its wrapped item back
TreeItem::~TreeItem() { ee_won_tnode_free(this->mNode); }

// Creates an empty tree with an open root row, list flags 0x30 off and 0x200 on, and tree flags 3 (the Rust tree)
TreeArea::TreeArea()
{
    ee_won_gui_construct(reinterpret_cast<void**>(&this->mTree), ee_won_tree_new(this, ee_won_gui_list_game, this->RustList()), this,
                         ee_won_gui_list_game, EeWonGuiCtor::TreeArea, 0);
}
// Destroys the tree: the Rust tree gives its root back (and so every row's)
TreeArea::~TreeArea() { ee_won_tree_free(this->mTree); }
}

// ---- the popup menu (menuobj.rs)

namespace WONAPI {
// Creates a popup menu with the menu font and colors, a popup background and 4-pixel padding (the Rust menu holds
// no submenu, the timer at 0 and mouse mode)
PopupMenu::PopupMenu()
{
    ee_won_gui_construct(reinterpret_cast<void**>(&this->mMenu), ee_won_menu_new(this, ee_won_gui_list_game, this->RustList()), this,
                         ee_won_gui_list_game, EeWonGuiCtor::PopupMenu, 0);
}
// Destroys the menu: the Rust menu gives the submenu's item and the submenu back
PopupMenu::~PopupMenu() { ee_won_menu_free(this->mMenu); }
}

// The image and rectangle components' paints (R6 WON round 37 draw plans; ImageComponent.cpp folded in, round 38)
namespace WONAPI {
// Draws the image stretched to the component, once at the origin, or tiled over the component clipped to it
void ImageComponent::Paint(Graphics& g)
{
    Component::Paint(g);
    Image* anImage = this->mImage.get();
    WONDrawSlots aSlots;
    aSlots.mImages[0] = anImage;
    WONDrawRun(g,WONDrawOps([&](EeWonDrawOp* o, size_t n) { return ee_won_gui_draw_image_component(anImage!=NULL,this->mStretch,
        this->mTile,anImage ? anImage->GetWidth() : 0,anImage ? anImage->GetHeight() : 0,this->Width(),this->Height(),o,n); }),aSlots);
}
// Fills the component with the solid colour and draws the outline, each only when set
void RectangleComponent::Paint(Graphics &g)
{
    Component::Paint(g);
    WONDrawRun(g,WONDrawOps([&](EeWonDrawOp* o, size_t n) {
        return ee_won_gui_draw_rectangle(this->mSolidColor,this->mOutlineColor,this->Width(),this->Height(),o,n); }),WONDrawSlots());
}
// Creates a raised or sunken 3D frame of the given thickness in the scheme's highlight and shadow, unfilled
RectangleComponent3D::RectangleComponent3D(bool up, int theThickness) : mSolidColor(-1),
    mLightColor(ColorScheme::GetColorRef(StandardColor_3DHilight)), mDarkColor(ColorScheme::GetColorRef(StandardColor_3DShadow)),
    mThickness(theThickness), mUp(up) {}
// Draws a raised or sunken 3D frame of the given thickness over an optional solid fill
void RectangleComponent3D::Paint(Graphics &g)
{
    static_assert(COLOR_INVALID==0xffffffff,"guidraw.rs rectangle_3d_paint compares with -1");
    WONDrawRun(g,WONDrawOps([&](EeWonDrawOp* o, size_t n) { return ee_won_gui_draw_rectangle_3d(this->mUp,this->mThickness,
        this->mSolidColor,this->mLightColor,this->mDarkColor,this->Width(),this->Height(),o,n); }),WONDrawSlots());
}
}

// the hosts behind the game's (guisplit.rs ee_won_gui_text_game ..)
[[maybe_unused]] static const bool sSplitHosts = (ee_won_gui_split_register(EeWonGuiSplitHost::Text, ee_won_guicpp_text_call),
    ee_won_gui_split_register(EeWonGuiSplitHost::Input, ee_won_guicpp_input_call),
    ee_won_gui_split_register(EeWonGuiSplitHost::Label, ee_won_guicpp_label_call),
    ee_won_gui_split_register(EeWonGuiSplitHost::Split, ee_won_guicpp_split_call),
    ee_won_gui_split_register(EeWonGuiSplitHost::List, ee_won_guicpp_list_call), true);
// where wrapobj.rs reads its holders' wrapped texts (R6 WON GUI round 40; the text a Rust object since round 41)
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Winvalid-offsetof"
static const EeWonWrapAt kWrapAt = {offsetof(Label, mWrappedText), offsetof(MSButtonBase, mText), offsetof(Font, mRust)};
#pragma clang diagnostic pop
[[maybe_unused]] static const bool sWrapAt = (ee_won_wrap_register(&kWrapAt), true);
// where the Rust area reads a segment's members (gamewin.rs text_host_op, R6 WON GUI round 40)
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Winvalid-offsetof"
static const EeWonSegAt kSegAt = {offsetof(TextSegment, mText), offsetof(TextSegment, mColor), offsetof(TextSegment, mFont),
    offsetof(TextSegment, mLineBreak), offsetof(TextLink, mPressed), offsetof(TextLink, mDownColor),
    offsetof(TextLink, mNormalColor), offsetof(Font, mRust)};
#pragma clang diagnostic pop
[[maybe_unused]] static const bool sSegAt = (ee_won_text_seg_register(&kSegAt), true);
// where gamefwd.rs writes the list's sort function and the text area's fonts and colours and reads a scroll area's
// viewport (R6 WON GUI round 41)
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Winvalid-offsetof"
static const EeWonAreaAt kAreaAt = {offsetof(ListArea, mSortFunc), offsetof(TextArea, mFont), offsetof(TextArea, mLinkFont),
    offsetof(TextArea, mSelColor), offsetof(ScrollArea, mViewport), offsetof(Label, mBackground),
    offsetof(InputBox, mDisabledBackground), offsetof(TabCtrl, mContainerLayout), offsetof(ScrollArea, mBackground)};
// TextArea's record EeWonTextAreaRec (records.rs), read and set in place in the game
static_assert(offsetof(TextArea, mTextColor) == EE_WON_TEXT_AREA_AT, "records.rs's EeWonTextAreaRec");
#pragma clang diagnostic pop
[[maybe_unused]] static const bool sAreaAt = (ee_won_area_members_register(&kAreaAt), true);

// ---- TextFormat.cpp until R6 WON GUI round 39
// Formatted text for text areas: expands <n>, <cN>, <fN>, <sN> and <lN> commands
// The format's parse and its run are ee_won's guitext module (rust/crates/ee_won_gui/src/guitext.rs, format_ops and
// ee_won_gui_text_append_formatted: the pending text, the colour and the font; R6 WON GUI round 36); this unit is
// the call (its four calls on the area are guitext.rs's game sink: R6 WON GUI round 41).
namespace WONAPI {
// Appends format text to a text area, expanding <n> line breaks, <cN>/<fN> colour and font changes and
// <sN>/<lN> inserted strings and segments (1-based indices; "<<" is a literal '<')
void LobbyAppendFormattedText(TextArea* area,const GUIString& format,
    const GUIString*const* strings,int numStrings,const int* colors,int numColors,
    Font*const* fonts,int numFonts,TextSegmentBase*const* segments,int numSegments,
    bool lineBreak)
{
    EeWonFormatArgs args = { (const void*const*)strings,numStrings,colors,numColors,(void*const*)fonts,numFonts,(void*const*)segments,numSegments };
    ee_won_gui_text_append_formatted(area,ee_won_gui_text_game_sink(),format.mData->mText,format.length(),&args,lineBreak,area->mTextColor,area->mFont.get());
}
}

// ---- BrowserComponent.cpp until R6 WON GUI round 39
// The lobby's page view (layout type BrowserComponent): the message of the day, the terms of use and the help and
// news tabs. WON's HTML rendering is not ported (docs/RUST_PLAN.md D8): a page is shown as plain text in a TextArea,
// HTML pages with their tags dropped and entities decoded by ee_won (rust/crates/ee_won_net/src/plaintext.rs). There are
// no links, so no history; a web address is shown as text (the WON servers are gone).
// R6 WON round 34: the class is the Rust record's (rust/crates/ee_won_gui/src/browserobj.rs: its data, Go, ShowFiles,
// the page reads, Refresh, Reset, SetPageText, SetScroller, AddedToParent, SetTransparent); this is its host, each op
// one of the original's statements, and the constructor and destructor.
typedef EeWonBrowserOp Bo;

extern "C" intptr_t ee_won_guicpp_browser_call(void* inMe, EeWonBrowserOp op, intptr_t a, intptr_t b)
{
    BrowserComponent* t = (BrowserComponent*)inMe;
    Scroller* s = (Scroller*)a;
    switch (op) {
    case Bo::NewView: t->mHTMLView = new TextArea; return 0;
    case Bo::SameSize: t->Fn2F6140(s, 3, t, 0, 0, 0, 0, 0); return 0; // CLI_SameSize = 3
    case Bo::NewScrollContainer:
        return (intptr_t)static_cast<Scroller*>(static_cast<ScrollbarScroller*>(WONShellNew(EeWonShellKind::MsScrollContainer, (intptr_t)static_cast<ScrollArea*>(t->mHTMLView.get()))));
    // (the scroller, the references and Invalidate are browserobj.rs's: R6 WON GUI round 40; the view's and the
    // scroller's calls, round 41; the base AddedToParent and the view's background, round 43)
    default: return 0;
    }
    return 0;
}

namespace WONAPI {
// Creates the view: an empty, word-wrapped, read-only text area (the Rust record's constructor)
// where browserobj.rs reads the view (R6 WON GUI round 41)
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Winvalid-offsetof"
[[maybe_unused]] static const bool sViewAt = (ee_won_browser_view_register(offsetof(BrowserComponent, mHTMLView)), true);
#pragma clang diagnostic pop
BrowserComponent::BrowserComponent() { this->mRust = ee_won_browser_new(this, ee_won_guicpp_browser_call, sizeof(wchar_t)); }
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
    case EeWonShellBaseNew::InputBox: return new InputBox;
    case EeWonShellBaseNew::ListArea: return new ListArea;
    case EeWonShellBaseNew::MultiListArea: return new MultiListArea;
    case EeWonShellBaseNew::Button: return new Button;
    case EeWonShellBaseNew::WonButton: return new WONButton;
    default: return new Label;
    }
}

extern "C" intptr_t WONAPI::ee_won_guicpp_shell_call(void* inShell, EeWonShellHostOp op, intptr_t a, intptr_t b, intptr_t c, intptr_t d)
{
    WONShell* s = (WONShell*)inShell;
    Component* t = s ? s->mComp : NULL; // (the skin's calls have no shell: skinobj.rs)
    switch (op) {
    case SH::Base: return s->BaseCall((EeWonShellVirt)a, b, c, d);
    // (the MS buttons' wrapped texts are wrapobj.rs's in the game: R6 WON GUI round 40)
    case SH::SameSize: {
        SmartPtr<ChildLayoutInstructionBase> l = new ChildLayoutInstructionBase(EeWonLayoutKind::SameSize, NULL, NULL, 0, 0, 0, true, true);
        for (intptr_t x : {a, b, c}) l->AddComponent((Component*)x);
        l->Execute(static_cast<Container*>(t));
        return 0;
    }
    case SH::CenterLayout: {
        SmartPtr<CenterLayout> l = new CenterLayout(t, (Component*)a, true, false);
        if (b) l->Add((Component*)b);
        if (c) l->Add((Component*)c);
        static_cast<Container*>(t)->AddChildLayout(l.get());
        return 0;
    }
    case SH::New: return (intptr_t)WONShellNew((EeWonShellKind)a, b, c, d);
    case SH::NewBase: return (intptr_t)NewBase((EeWonShellBaseNew)a);
    case SH::SelfVirt: t->Virtual08(); return 0;
    case SH::SkinCall: return ee_won_guicpp_skin_call(t, EeWonGuiOp::SkinLay, a, b, c, d);
    case SH::Layout: { const int* r = (const int*)d; static_cast<Container*>(t)->Fn2F6140((Component*)a, (int)b, (Component*)c, r[0], r[1], r[2], r[3], r[4]); return 0; }
    // (a combo box's parts are comboobj.rs's in place: R6 WON GUI round 41)
    // (an image's size and duplicate, the named fonts, the WONButtons' calls and a label's text are shell.rs's in the
    // game: R6 WON GUI round 41)
    case SH::DrawImages: {
        WONDrawSlots aSlots;
        for (int i = 0; i < 4; i++) aSlots.mImages[i] = ((Image* const*)c)[i];
        WONDrawNoCall aNoCall;
        WONDrawOne(*(Graphics*)a, *(const EeWonDrawOp*)b, aSlots, aNoCall);
        return 0;
    }
    case SH::BtnCopy: static_cast<Button*>((Component*)a)->CopyAttributes(static_cast<Button*>((Component*)b)); return 0;
    case SH::ClickSound: static_cast<Button*>((Component*)a)->SetClickSound((Sound*)b); return 0;
    case SH::VDesiredSize: { int* wh = (int*)b; ((Component*)a)->GetDesiredSize(wh[0], wh[1]); return 0; }
    case SH::NewStretchImage: { ImageComponent* i = new ImageComponent; i->mStretch = true; i->SetImage((Image*)a); return (intptr_t)static_cast<Component*>(i); }
    case SH::NewMsImage: return (intptr_t)WONNewMsImage((unsigned char)a, (unsigned char)b, (int)c, (int)d);
    // MSMessageBox::Msg's making of the box and its window and its kind op (shell_msgbox.rs ee_won_msgbox_run; the
    // window's calls and the focus are gamewin.rs msgbox_op's since R6 WON GUI round 38)
    case SH::MsgBoxNew: return (intptr_t)WONShellNew(EeWonShellKind::MsMessageBox, a);
    case SH::MsgWinNew: return (intptr_t)CreateNativeWindow();
    case SH::MsgShellOp: return WONShell::Op((Component*)a, (EeWonShellOp)b);
    default: return 0; // the component's, button's and other widgets' calls: their Rust objects (shell.rs Sh)
    }
}

Component* WONAPI::WONShellNew(EeWonShellKind k, intptr_t a, intptr_t b, intptr_t c)
{
    switch (ee_won_shell_base(k)) {
    case EeWonShellBase::Button: return new WONShellButton(k, a, b, c);
    case EeWonShellBase::MsButton: return new WONShellMsButton(k, a, b, c);
    case EeWonShellBase::Input: return new WONShellInput(k, a, b, c);
    case EeWonShellBase::Container: return new WONShellContainer(k, a, b, c);
    case EeWonShellBase::Combo: return new WONShellCombo(k, a, b, c);
    case EeWonShellBase::Scrollbar: return new WONShellBar(k, a, b, c);
    case EeWonShellBase::Scroller: return new WONShellScroller(k, a, b, c);
    case EeWonShellBase::Header: return new WONShellHeader(k, a, b, c);
    case EeWonShellBase::Tab: return new WONShellTab(k, a, b, c);
    case EeWonShellBase::Dialog: return new WONShellDialog(k, a, b, c);
    case EeWonShellBase::WonButton: return new WONButton(k);
    default: return new WONShellComp(k, a, b, c);
    }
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
