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
#include <cstdio>
#include <exception>
#include "ee/wonapi/WONLobbyConfig.h"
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
#include <stdio.h>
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
// R6 WON round 54: the manager is Rust-made (gamewin.rs new_manager: its constructor, destructor, event pass,
// cursors' and loop's platform calls); the platform's events are read as platwm.rs's EeWonPlatEvent
static_assert(sizeof(PlatInputEvent) == sizeof(EeWonPlatEvent), "platwm.rs reads PlatInputEvent as EeWonPlatEvent");
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Winvalid-offsetof"
static_assert(offsetof(WindowManager, mRust) == 16 && offsetof(WindowManager, mEventForward) == 24 &&
              offsetof(WindowManager, mWmObj) == 32, "gamewin.rs MadeManager");
#pragma clang diagnostic pop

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
        case H::Throw: WONImageThrow((int)a); return 0;
        case H::PackShift:
            return WindowManager::GetDefaultWindowManager() != NULL ? (intptr_t)GETextureManager::GetTexturePackLogicalShift() : 0;
        default: break;
    }
    return 0;
}
// the image host a new manager binds (gamewin.rs new_manager)
[[maybe_unused]] static const bool sWmImageHost = (ee_won_wm_set_image_host(WONImageHost), true);

} // namespace WONAPI

// ---- Graphics.cpp until R6 WON GUI round 39
// Graphics is gfxrun.rs's record (R6 WON GUI round 39); it reads a colour scheme's colours in place.
[[maybe_unused]] static const bool sGfxHost = (ee_won_graphics_register(NULL, EE_WON_SCHEME_COLORS_AT), true);

// Windows-style frames (MSGraphicsUtil.cpp folded in, R6 WON GUI round 37): mspaint.rs's plans (its two frame
// functions, never called, went in R6 WON round 52)
namespace WONAPI {
// the standard colours and directions mspaint.rs names
static_assert(StandardColor_3DDarkShadow==0 && StandardColor_3DFace==1 && StandardColor_3DHilight==2 &&
              StandardColor_3DShadow==3 && StandardColor_Scrollbar==4 && StandardColor_ButtonText==5 &&
              StandardColor_GrayText==6 && StandardColor_MenuBack==11 && StandardColor_Back==13 &&
              StandardColor_Text==14,"mspaint.rs SYS_*");
static_assert(Direction_Left==0 && Direction_Right==1 && Direction_Up==2 && Direction_Down==3,"mspaint.rs DIR_*");
}

// ---- ComponentConfigHost.cpp until R6 WON GUI round 43
// The component configs: ComponentConfig's readers, look-ups, config map and instructions, ResourceConfig and
// ResourceConfigTable are ee_won_gui's compcfg.rs objects (the table reader's frame cfgtabgame.rs's, the load
// cfgload.rs, the bodies cfgbody.rs, the game's one-statement answers cfggame.rs); below are their forwards and the
// hosts of what the Rust still asks of the C++ objects (the hooks that can throw, the names, the C++ constructors).
// Every config pointer that crosses is its ConfigObject*.
namespace WONAPI {
static std::string CcStr(intptr_t p, intptr_t n) { return n > 0 ? std::string((const char*)p, (size_t)n) : std::string(); }
static ComponentConfig* CcCfg(void* c) { return static_cast<ComponentConfig*>((ConfigObject*)c); }
template<class T> static intptr_t CcGive(const SmartPtr<T>& s) { T* p = s.get(); if (p) p->AddRef(); return (intptr_t)p; }
// an op's statement that can throw runs under WON_GUARDED (WONLobbyGuard.h: kWonThrown, its exception in the channel)
static intptr_t CcHost(void*, EeWonCcOp op, void* c, intptr_t a, intptr_t b, intptr_t d, intptr_t e, bool*)
{
    typedef EeWonCcOp O;
    switch (op) {
    case O::CompInit: return WON_GUARDED_V(ComponentConfigInit anInit(CcCfg(c)); CcCfg(c)->mComponent->InitComponent(anInit));
    case O::NewOfKind: return (intptr_t)CfgNewOfKind((EeWonCfgKind)a);
    case O::DecodeRaw: return WON_GUARDED(CcGive(Window::GetDefaultWindow()->DecodeImageRaw(CcStr(a, b).c_str())));
    case O::AllocComp: return WON_GUARDED(CcGive(SmartPtr<Component>(((ResourceConfigTable::ComponentFactory)a)())));
    case O::NewRes: return CcGive(SmartPtr<ConfigObject>(new ResourceConfig));
    default: return 0;
    }
}
// one call of the Rust object `o`: its message (a ConfigObjectException) or a host op's exception thrown again
static void CcRun(void* o, EeWonCcCall inCall, intptr_t a = 0, intptr_t b = 0, intptr_t c = 0, intptr_t d = 0)
{ if (ee_won_cc_call(o, CcHost, NULL, inCall, a, b, c, d) != 0) WonThrow(); }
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

ComponentConfig::~ComponentConfig() { ee_won_cc_free(this->mCfg); }
// (PreParse, PostParse, HandleInstruction and HandleValueInstruction, and ResourceConfig's: compcfg.rs
// game_cfgo_hooks, ConfigObject's dispatch by class since R6 WON round 54)
Component* ComponentConfig::Fn386860(const std::string& n) { return (Component*)CC_GET(void*, CcK::ChildComponent, CC_P(n)); }
void ComponentConfig::SetResourceFolder(const std::string& f) { CcRun(NULL, CcK::SetResourceFolder, 0, CC_P(f)); }
// Throws a configuration error naming the missing component and the source file and line that wanted it
void ComponentConfigMissing(const std::string& n, const char* f, int l) { CcRun(NULL, CcK::Missing, (intptr_t)f, CC_P(n), l); }
#undef CC
#undef CC_GET

ResourceConfig::ResourceConfig() { this->mRes = ee_won_cc_res_new(static_cast<ConfigObject*>(this)); }
ResourceConfig::~ResourceConfig() { ee_won_cc_res_free(this->mRes, CcHost); }
void ResourceConfig::AddSound(const std::string& k, Sound* s) { CcRun(this->mRes, CcK::ResAddSound, 0, CC_P(k), (intptr_t)s); }

ResourceConfigTable::ResourceConfigTable() { this->mTable = ee_won_cc_table_new(this); }
ResourceConfigTable::~ResourceConfigTable() { ee_won_cc_table_free(this->mTable, CcHost); }
ResourceConfig* ResourceConfigTable::AddConfig(const std::string& n, bool* outExists)
{ return static_cast<ResourceConfig*>((ConfigObject*)CcGet<void*>(this->mTable, CcK::TableAddConfig, CC_P(n), (intptr_t)outExists)); }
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
    if (k == EeWonCfgKind::ColorScheme) this->mColorScheme = (ColorScheme*)ee_won_scheme_new();
}

// where the game's answers read a config's members (compcfg.rs EeWonCfgAt, cfggame.rs; R6 WON GUI round 48)
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Winvalid-offsetof"
static const EeWonCfgAt kCfgAt = {offsetof(ConfigObject, mParent), offsetof(ComponentConfig, mComponent), offsetof(ComponentConfig, mHasSetWidth),
    offsetof(ComponentConfig, mKind), offsetof(ComponentConfig, mContainer), offsetof(ComponentConfig, mLayoutRef),
    offsetof(ComponentConfig, mLayoutInstruction), offsetof(ComponentConfig, mLayoutParams), offsetof(ComponentConfig, mCurLayoutId),
    offsetof(ComponentConfig, mImage), offsetof(ComponentConfig, mStretchImage), offsetof(ComponentConfig, mStretchCenterImage),
    offsetof(ComponentConfig, mImageIsRawImage), offsetof(ComponentConfig, mFont), offsetof(ComponentConfig, mDescStyle),
    offsetof(ComponentConfig, mDescSize), offsetof(ComponentConfig, mNeedRecalcFont), offsetof(ComponentConfig, refs),
    offsetof(ComponentConfig, params), offsetof(ComponentConfig, mColorScheme), offsetof(ComponentConfig, mRawImage),
    offsetof(ScreenContainer, mCurScreen), offsetof(ResourceConfigTable, mTable), offsetof(ComponentConfig, mConfigError),
    offsetof(ConfigObject, mObj)};
static_assert(offsetof(ComponentConfig, mHasSetHeight) == offsetof(ComponentConfig, mHasSetWidth) + 1 &&
              offsetof(ComponentConfig, mHaveInitedComponents) == offsetof(ComponentConfig, mHasSetWidth) + 2 && sizeof(EeWonCfgKind) == 4 &&
              offsetof(ComponentConfig, target) + sizeof(void*) == offsetof(ComponentConfig, refs), "cfggame.rs");
#pragma clang diagnostic pop
[[maybe_unused]] static const bool sCfgAt = (ee_won_cfg_members_register(&kCfgAt), true);

// The load of a config file (R6 WON round 34): ComponentConfig::ReadConfig_Unsafe is ee_won_gui's cfgload.rs over
// this host's one statement, the parse's new table (won_cfgload34_test compiles its frozen copy; the other ops are
// cfggame.rs's since R6 WON rounds 52-54, the glue's and the init's ConfigObjectException caught there)
static intptr_t CfgLoadHost(void*, EeWonCfgLoadOp op, void*, intptr_t, intptr_t, intptr_t, bool*) { return op == EeWonCfgLoadOp::TableNew ? (intptr_t)new ResourceConfigTable : 0; }
// Parses the configuration file, glues its resources and initialises every configured component; on failure
// returns false with the error text, leaving the resource table, parse-time flag and image caching as set
bool ComponentConfig::ReadConfig_Unsafe(Component* component, const char* fileName, ResourceConfigTable* table, ConfigParser* parser)
{
    const int r = ee_won_cfg_load(CfgLoadHost, NULL, this, component, fileName, table, parser);
    if (r == 2) WonThrow();
    return r == 1;
}

// The init record (type 2) that hands the configuration to InitComponent
ComponentConfigInit::ComponentConfigInit(ComponentConfig* theConfig) : ComponentInit{2}, mConfig(theConfig) {}

// What the handlers' units kept besides their instructions (ButtonConfig.cpp's FITTEXT, WONSkinConfig's click sound);
// since R6 WONLobby round 26 the bindings, predefined children and named values of the deleted config classes are their
// kinds' (ee_won_gui cfgkind.rs, WONCompCfg.inl).
// A config of a kind (its kind's members made by its constructor)
ComponentConfig* CfgNewOfKind(EeWonCfgKind inKind) { return new ComponentConfig(inKind); }
// Registers the base GUI component types and their configs' kinds, then the Windows skin's, the image and font
// configs, the WON skin's, and the Ok and Cancel control ids (the Windows skin's MSComponentConfigRegistration.cpp,
// the WON skin's WONControlsConfigRegistration.cpp: guireg.rs has the names, kinds, shells and skin copies); the host
// answers the factories of the components that are C++ classes (a plain Component, LayoutPoint and Container are
// Rust-made: guireg.rs, R6 WON GUI round 48)
static intptr_t RegHost(EeWonGuiReg inEntry)
{
    typedef EeWonGuiReg E;
    switch (inEntry) {
    case E::ScreenContainer: return (intptr_t)NewComponentOf<ScreenContainer>;
    case E::WONButtonSkin: return (intptr_t)NewShellOf<EeWonShellKind::WonButton>; // (Rust-made: R6 WON round 52)
    default: return 0;
    }
}
void WONGUIConfig_Init(ResourceConfigTable*) { ee_won_gui_config_init(RegHost); }
}

// ---- ComponentLifetime.cpp until R6 WON GUI round 39, Button.cpp until round 46
// The one component host every Rust object calls a component through (compobj.rs comp()) is the Rust parts' own in
// the game (compobj.rs ee_won_comp_game_host: R6 WON round 52, the last C++ case, a control id set's look-up, gone);
// its registration also hands the C++ members' offsets to the Rust objects (gamehost.rs register_game_layouts)
static_assert(ComponentFlag_Invisible == EE_WON_COMP_FLAG_INVISIBLE && ComponentFlag_HasFocus == EE_WON_COMP_FLAG_HAS_FOCUS &&
              ComponentFlag_Disabled == EE_WON_COMP_FLAG_DISABLED && ComponentFlag_GrabBG == EE_WON_COMP_FLAG_GRAB_BG &&
              ComponentFlag_Translucent == EE_WON_COMP_FLAG_TRANSLUCENT && ComponentFlag_NoInput == EE_WON_COMP_FLAG_NO_INPUT &&
              ComponentFlag_WantTabFocus == EE_WON_COMP_FLAG_WANT_TAB_FOCUS && ComponentFlag_WantFocus == EE_WON_COMP_FLAG_WANT_FOCUS,
              "compobj.rs flags");
[[maybe_unused]] static const bool sCompHost = (ee_won_comp_host_register(ee_won_comp_game_host), true);
// the Rust objects' references to the game's RefCount objects (gamewin.rs rf: every host's Hold and Release)
static void RefOf(void* p, int32_t hold) { if (hold) ((RefCount*)p)->AddRef(); else ((RefCount*)p)->Release(); }
[[maybe_unused]] static const bool sRefHost = (ee_won_gui_ref_register(RefOf), true);
