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
#include "ee/wonapi/WONPerfTimer.h"
#include "ee/wonapi/WONGUIShell.h"
#include "rust/won_gui/guireg.h"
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
    // (the new popup window, the default window font, the resolution and the size events are guisplit.rs's and
    // gamewin.rs's: R6 WON rounds 33, 52)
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
    this->mColorScheme=(ColorScheme*)ee_won_scheme_new();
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
// Window (R6 WON round 32): the original's Window.cpp (the input dispatch, the cursor, the resize, closing, centring,
// the child windows) is the Rust window (winobj.rs), the platform window platwin.rs (R6 WON GUI round 35), and since
// R6 WON round 52 the window is Rust-made (gamewin.rs new_window, free_window; its platform fonts gamewin.rs's): what
// stays here are the methods over the members the C++ reads (the fonts' descriptors, the images).

// Returns the cached font for a descriptor, creating it through the platform on first use (a NULL platform font
// is asked again at the next call; the map holds one reference to each font)
SmartPtr<Font> Window::GetFont(const FontDescriptor &theDescriptor)
{
	return (Font*)ee_won_win_get_font(this->mWinObj.p, this->mFontMap.p, (intptr_t)&theDescriptor, (const uint8_t*)theDescriptor.mFace.data(), theDescriptor.mFace.size(), theDescriptor.mStyle, theDescriptor.mSize);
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



// (the GUI's clipboard is gamehost.rs's over clipobj.rs and the platform's calls: R6 WON GUI round 47)

// ---- Graphics.cpp until R6 WON GUI round 39
// Graphics (R6 WONGUI B round 1): translated drawing, colours and the clip stack are ee_won's gfxobj.rs, the draw
// plans run in gfxrun.rs (round 38), and the Graphics is gfxrun.rs's record, made, attached and freed there (round
// 39). This unit keeps the host (the font's draw, a wrapped text's) and the Windows-style frames.
// (its host went: a font's text is gfxrun.rs draw_string's, R6 WON round 52)
[[maybe_unused]] static const bool sGfxHost = (ee_won_graphics_register(NULL, EE_WON_SCHEME_COLORS_AT), true);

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
// whether a config is of a media kind (a world's stand-ins answer by their classes: WONCompCfg.inl)
template<class T> bool WONCfgIs(ConfigObject* inConfig, EeWonCfgKind inKind)
{ ComponentConfig* m = dynamic_cast<ComponentConfig*>(inConfig); return m != NULL && ee_won_cfg_kind_is(m->mKind, inKind); }
#include "ee/wonapi/WONCompCfg.inl"
// a config of a kind: a stretch image config makes its empty image (0x38b4e0, 0x38bf90), a scheme its own scheme; the
// image kinds and the font make no child components (0x788260). Its other hooks are compcfg.rs kind_body's (R6 WON GUI
// round 51; the overrides of the original's container and media config classes, which are kinds of ComponentConfig)
ComponentConfig::ComponentConfig(EeWonCfgKind k)
    : mHasSetWidth(false), mHasSetHeight(false), mHaveInitedComponents(ee_won_cfg_kind_is(k, EeWonCfgKind::Image) || k == EeWonCfgKind::Font), mKind(k)
{
    this->mCfg = ee_won_cc_new(static_cast<ConfigObject*>(this), CcHost);
    if (k == EeWonCfgKind::StretchImage) this->mImage = this->mStretchImage = WONNewStretchImage(NULL, 0, 0, 0, 0);
    if (k == EeWonCfgKind::StretchCenterImage) this->mImage = this->mStretchCenterImage = WONNewStretchCenterImage();
    if (k == EeWonCfgKind::ColorScheme) this->mColorScheme = (ColorScheme*)ee_won_scheme_new();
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

#include "ee/wonapi/WONCfgLoad.inl" // ReadConfig_Unsafe (R6 WON round 34: cfgload.rs)

// The init record (type 2) that hands the configuration to InitComponent
ComponentConfigInit::ComponentConfigInit(ComponentConfig* theConfig) : ComponentInit{2}, mConfig(theConfig) {}

void CfgSkinClickSound(ComponentConfig*); // below
#include "ee/wonapi/WONCfgTable.inl"
#include "ee/wonapi/WONCfgBody.inl" // the config subclasses' bodies (R6 WON round 34: cfgbody.rs)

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
// The Rust component's calls out (compobj.rs EeWonComp) that need the C++ objects: a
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
    if (op != EeWonGuiOp::Comp)
        return 0;
    switch ((K)k) {
    // (a window's scheme and font in another style are gamewin.rs comp_op's: R6 WON round 52)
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
