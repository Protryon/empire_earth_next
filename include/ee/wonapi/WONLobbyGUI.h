// WONAPI GUI / lobby framework views for the game build (driver-only surface frozen in tests/won/drv/won_frozen_LobbyGUI.h).
#ifndef EE_WONAPI_WONLOBBYGUI_H
#define EE_WONAPI_WONLOBBYGUI_H
#ifdef EE_WON_DRIVER
#include "won_frozen_LobbyGUI.h"
#else
#include "ee/wonapi/WONDriver.h"
#include "rust/won_gui/records.h"
#include "ee/wonapi/WONBuffer.h"
#include "ee/wonapi/WONLobbyResource.h"
#include "ee/wonapi/WONLobbyBackground.h"
#include "ee/wonapi/WONStringCompare.h"
#include "ee/wonapi/WONLobbyImageDecoder.h"
#include "ee/wonapi/WONAPICore.h"
#include "ee/wonapi/WONEventTypes.h"
#include "rust/won_gui/btnobj.h"
#include "rust/won_gui/compobj.h"
#include "rust/won_gui/compmade.h"
#include "rust/won_gui/compmem.h"
#include "rust/won_gui/ctobj.h"
#include "rust/won_gui/fontmap.h"
#include "rust/won_gui/gamewin.h"
#include "rust/won_gui/gfxrun.h"
#include "rust/won_gui/guienum.h"
#include "rust/won_gui/guihost.h"
#include "rust/won_gui/guisplit.h"
#include "rust/won_gui/imgobj.h"
#include "rust/won_gui/labelobj.h"
#include "rust/won_gui/listobj.h"
#include "rust/won_gui/rootobj.h"
#include "rust/won_gui/surface.h"
#include "rust/won_gui/tipobj.h"
#include "rust/won_gui/winobj.h"
#include "rust/won_gui/wmobj.h"
#include "rust/won_gui/wrapobj.h"
#include <type_traits>

namespace WONAPI {
class Sound : public RefCount {};
class Cursor : public RefCount {};
class ColorScheme : public RefCount {
public:
    DWORD mColors[17];
    ColorScheme() = delete;
};
class Font;
class Image;
typedef Image NativeImage;
typedef Image RawImage;
class Graphics;
class Window;
class Container;
class ComponentEvent;
class RootContainer;
WON_MODEL_FWD(LobbyClient);
WON_MODEL_FWD(LobbyPlayer);
WON_MODEL_FWD(LobbyClientList);
WON_MODEL_FWD(LobbyGroup);
WON_MODEL_FWD(LobbyServer);

class WONRectangle {
public:
    WONRectangle() : x(0), y(0), width(0), height(0) {}
    WONRectangle(int inX, int inY, int inWidth, int inHeight) : x(inX), y(inY), width(inWidth), height(inHeight) {}
    int Width() const { return this->width; }
    int Height() const { return this->height; }
    int x, y, width, height;
};

class Component : public RefCount {
public:
    Component() = delete;
    void EnableControlsById(const int32_t* ids, bool e) { this->KCall(EeWonCompCall::EnableControlsById, (intptr_t)ids, e); }
    void LocalToRoot(int& x, int& y) { this->KCall(EeWonCompCall::LocalToRoot, (intptr_t)&x, (intptr_t)&y); }
    Component* GetNextSibling(bool f, bool w = false) { return (Component*)this->KCall(EeWonCompCall::NextSibling, f, w); }
    Window* GetRootWindow() { return (Window*)this->KCall(EeWonCompCall::RootWindow); }
    bool IsVisible() const { return (this->mComponentBits & 1) == 0; }
    bool IsDisabled() const { return (this->mComponentBits & 0x80) != 0; }
    int Width() const { return this->mBounds.Width(); }
    int Height() const { return this->mBounds.Height(); }
    Container* GetParent() { return this->mParent; }
    Container* mParent;
protected:
    WONRectangle mBounds;
public:
    int mComponentBits;
    int mControlId;
    unsigned char mFocusId;
    char mInvalidState;
    char mTimerFlags;
    EeWonCompExtraData* mExtraStuff;
    EeWonContainer* mCt = NULL;
protected:
    intptr_t KCall(EeWonCompCall k, intptr_t a = 0, intptr_t b = 0, intptr_t c = 0) { return ee_won_comp_call(this, ee_won_comp_game_host, k, a, b, c); }
};

template<class T> struct WONMadeClassOf { static constexpr EeWonMadeClass k = EeWonMadeClass::None; };
template<class T> T* WONCompCast(Component* c)
{
    if (c == NULL) return NULL;
    if (*reinterpret_cast<void**>(c) != NULL) return dynamic_cast<T*>(c);
    if constexpr (std::is_base_of_v<Component, T>)
        return ee_won_comp_made_is(c, WONMadeClassOf<T>::k) ? static_cast<T*>(c) : NULL;
    else
        return NULL;
}
template<> struct WONMadeClassOf<Component> { static constexpr EeWonMadeClass k = EeWonMadeClass::Component; };
inline Component* WONMadeCast(Component* c, EeWonMadeClass k) { return ee_won_comp_made_is(c, k) ? c : NULL; }

class Container : public Component {
public:
    Container() = delete;
    Component* GetFrontChild() { return (Component*)this->CCall(EeWonCtCall::GetField, (intptr_t)EeWonCtField::FrontChild); }
protected:
    intptr_t CCall(EeWonCtCall c, intptr_t a = 0, intptr_t b = 0, intptr_t cc = 0) { return ee_won_ct_call(this->mCt, c, a, b, cc); }
};
template<> struct WONMadeClassOf<Container> { static constexpr EeWonMadeClass k = EeWonMadeClass::Container; };

inline intptr_t WONBtnCall(Component* b, EeWonBtnCall c, intptr_t x = 0, intptr_t y = 0, intptr_t z = 0) { return ee_won_btn_call(ee_won_btn_made(b), c, x, y, z); }
inline const GUIString& WONBtnText(Component* b) { const GUIString* s = (const GUIString*)ee_won_comp_call(b, ee_won_comp_game_host, EeWonCompCall::ButtonText, 0, 0, 0); return s ? *s : gEmptyGUIString; }

class WrappedText : public RefCount {
    WrappedText() = delete;
public:
    const GUIString& GetText() { return *(const GUIString*)ee_won_wrapt_call(this, EeWonWbText::Text, 0); }
};

class RootContainer : public Container {
public:
    RootContainer() = delete;
    Window* mWindow;
    EeWonRoot* mRootObj;
};

#include "ee/wonapi/WONLobbyModelObj.h"

class WindowEventBase;
class DisplayContext : public RefCount {
public:
    DisplayContext() = delete;
    EeWonSurface* mSurface;
    Graphics* mGraphics;
    float mPixelScale;
};

class WindowManager : public RefCount {
public:
    static WindowManager* GetDefaultWindowManager() { return (WindowManager*)ee_won_wm_default(); }
    WindowManager() = delete;
    EeWonPlatWm* mRust;
    void (*mEventForward)(const PlatInputEvent& inEvent);
    void EndDialog(int r, Window* w, Component* c) { this->WmCall(EeWonWmCall::EndDialog, r, (intptr_t)w, (intptr_t)c); }
    void PostEvent(WindowEventBase* e, bool s = true) { this->WmCall(EeWonWmCall::PostEvent, (intptr_t)e, s ? 1 : 0); }
    Component* GetModalComponent() const { return (Component*)this->WmField(EeWonWmField::ModalComponent); }
    DWORD GetLastInputTick() const { return (DWORD)this->WmField(EeWonWmField::LastInputTick); }
    Window* GetDefaultWindow() const { return (Window*)this->WmField(EeWonWmField::DefaultWindow); }
    struct WmObj { EeWonWm* p; };
    WmObj mWmObj;
    intptr_t WmCall(EeWonWmCall c, intptr_t a = 0, intptr_t b = 0, intptr_t cc = 0, intptr_t d = 0) const { return ee_won_wm_call(this->mWmObj.p, c, a, b, cc, d); }
    intptr_t WmField(EeWonWmField f) const { return this->WmCall(EeWonWmCall::GetField, (intptr_t)f); }
    SmartPtr<ColorScheme> mColorScheme;
    MultiImageDecoder mImageDecoder;
};
WindowManager* GetLobbyWindow();

class Window : public RefCount {
public:
    Window() = delete;
    EeWonPlatWin* mRust = NULL;
    static Window* GetDefaultWindow() { return WindowManager::GetDefaultWindowManager()->GetDefaultWindow(); }
    SmartPtr<NativeImage> DecodeImage(const char*);
    int GetKeyMod() const { return (int)this->WField(EeWonWinField::KeyMod); }
    struct WinObj { EeWonWindow* p; };
    WinObj mWinObj;
    intptr_t WCall(EeWonWinCall c, intptr_t a = 0, intptr_t b = 0) const { return ee_won_win_call(this->mWinObj.p, c, a, b); }
    intptr_t WField(EeWonWinField f) const { return this->WCall(EeWonWinCall::GetField, (intptr_t)f); }
    SmartPtr<DisplayContext> mDisplayContext;
    WindowManager* mManager;
    SmartPtr<RootContainer> mRoot;
    struct FontMap { EeWonFontMap* p; };
    FontMap mFontMap;
};

Container* LobbyGetContainer();

class WindowEventBase : public RefCount {
public:
    WindowEventBase(long inType = 0, EeWonWinCall inHandler = (EeWonWinCall)0) : mRec{{(int32_t)inType}, 0, (uint32_t)inHandler} {}
    EeWonWmEventRec mRec;
};
inline WindowEventBase* NewUserEvent(void (*inFunc)(int), int inParam) { return (WindowEventBase*)ee_won_wm_user_event(inFunc, inParam); }

class ComponentEvent : public WindowEventBase {
public:
    ComponentEvent(Component* c, int t, RefCount* i = NULL)
      : WindowEventBase(0, (EeWonWinCall)EE_WON_WM_HANDLER_COMPONENT), mEv{(intptr_t)c, t, 0, 0, 0, 0, 0, (intptr_t)i}
    { if (c != NULL) c->AddRef(); if (i != NULL) i->AddRef(); }
    virtual ~ComponentEvent() { if (this->mEv.comp != 0) this->GetComponent()->Release(); if (this->mEv.item != 0) ((RefCount*)this->mEv.item)->Release(); }
    Component* GetComponent() const { return (Component*)this->mEv.comp; }
    EeWonCompEventRec mEv;
};

class LobbyEvent : public ComponentEvent {
public:
    LobbyEvent(int inType) : ComponentEvent(NULL, inType) {}
};
void LobbyBroadcastLobbyEvent(int inType, bool inFlag);
void LobbyBroadcastEvent(ComponentEvent* inEvent, bool inFlag);

struct FontDescriptorView { const char* mFaceData; size_t mFaceLen; int mStyle; int mSize; };
class Font : public RefCount {
public:
    Font() = delete;
    FontDescriptorView mDescriptor;
    EeWonPlatFont* mRust;
};

class Image : public RefCount {
public:
    EeWonImage* mRust;
    Image() = delete;
};
template <class T> inline SmartPtr<T> WONImageAdopt(intptr_t p) { SmartPtr<T> s; s.mPtr = static_cast<T*>((Image*)p); return s; }
inline SmartPtr<NativeImage> Window::DecodeImage(const char* p) { return WONImageAdopt<NativeImage>((intptr_t)ee_won_win_decode_image(this, p)); }
inline intptr_t WONListCall(Component* l, EeWonListCall c, intptr_t a = 0, intptr_t b = 0, intptr_t d = 0) { return ee_won_list_call(ee_won_list_made_list(l), c, a, b, d); }

#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Winvalid-offsetof"
#define EE_WON_AT(T, m, at) static_assert(offsetof(T, m) == (at), #T "::" #m " (records.rs)");
#define EE_WON_P sizeof(void*)
static_assert(offsetof(ComponentEvent, mEv) == EE_WON_COMP_EVENT_AT, "compobj.rs EeWonCompEvent");
EE_WON_AT(Component, mParent, EE_WON_COMP_MEMBERS_AT + offsetof(EeWonCompMembers, parent))
EE_WON_AT(Component, mCt, EE_WON_COMP_MEMBERS_AT + offsetof(EeWonCompMembers, ct))
EE_WON_AT(Container, mCt, EE_WON_COMPONENT_SIZE - EE_WON_P)
EE_WON_AT(RootContainer, mWindow, EE_WON_ROOT_WINDOW_AT)
EE_WON_AT(Font, mRust, EE_WON_FONT_RUST_AT)
EE_WON_AT(Font, mDescriptor.mStyle, EE_WON_FONT_STYLE_AT)
EE_WON_AT(Window, mFontMap, EE_WON_WINDOW_FONT_MAP_AT)
EE_WON_AT(Window, mManager, EE_WON_WINDOW_MANAGER_AT)
EE_WON_AT(Window, mDisplayContext, EE_WON_WINDOW_CONTEXT_AT)
EE_WON_AT(WindowManager, mColorScheme, EE_WON_WM_SCHEME_AT)
EE_WON_AT(WindowManager, mImageDecoder, EE_WON_WM_DECODER_AT)
EE_WON_AT(Background, mImage, EE_WON_BACKGROUND_IMAGE_AT)
EE_WON_AT(Background, mComponent, EE_WON_BACKGROUND_IMAGE_AT + EE_WON_P)
EE_WON_AT(Background, mColor, EE_WON_BACKGROUND_AT)
EE_WON_AT(ColorScheme, mColors, EE_WON_SCHEME_COLORS_AT)
static_assert(sizeof(SmartPtr<Font>) == EE_WON_P && sizeof(Container) == EE_WON_COMPONENT_SIZE && sizeof(WONRectangle) == sizeof(EeWonRect), "records.rs sizes");
static_assert(EeWonGuiStandardColor::StandardColor_Text == 14 && EeWonGuiStandardColor::StandardColor_ToolTipBack == EE_WON_TIP_COLOR_BACK && EeWonGuiStandardColor::StandardColor_ToolTipText == EE_WON_TIP_COLOR_TEXT, "gui colours");
#undef EE_WON_AT
#undef EE_WON_P
#pragma clang diagnostic pop
}
#endif
#endif
