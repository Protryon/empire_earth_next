// WONAPI GUI views for the game build (driver-only surface frozen in tests/won/drv/won_frozen_LobbyGUI.h).
#ifndef EE_WONAPI_WONLOBBYGUI_H
#define EE_WONAPI_WONLOBBYGUI_H
#ifdef EE_WON_DRIVER
#include "won_frozen_LobbyGUI.h"
#else
#include "ee/EEWonNet.h"
#include "rust/won_gui/records.h"
#include "rust/won_gui/compmem.h"
#include "rust/won_gui/imgobj.h"
namespace WONAPI {
class Sound : public RefCount {};
class Image : public RefCount {
public:
    EeWonImage* mRust;
    Image() = delete;
};
}
#include "ee/wonapi/WONLobbyResource.h"
#include "ee/wonapi/WONEventTypes.h"
#include "rust/won_gui/btnobj.h"
#include "rust/won_gui/compobj.h"
#include "rust/won_gui/compmade.h"
#include "rust/won_gui/ctobj.h"
#include "rust/won_gui/gamewin.h"
#include "rust/won_gui/labelobj.h"
#include "rust/won_gui/listobj.h"
#include "rust/won_gui/wmobj.h"
#include "rust/won_gui/wrapobj.h"
#include <type_traits>

namespace WONAPI {
class Window;
class Container;
class RootContainer;
class WindowEventBase : public RefCount {};
inline WindowEventBase* NewUserEvent(void (*inFunc)(int), int inParam) { return (WindowEventBase*)ee_won_wm_user_event(inFunc, inParam); }

class WONRectangle {
public:
    int Width() const { return this->width; }
    int Height() const { return this->height; }
    int x, y, width, height;
};

class Component : public RefCount {
public:
    Component() = delete;
    void LocalToRoot(int& x, int& y) { this->KCall(EeWonCompCall::LocalToRoot, (intptr_t)&x, (intptr_t)&y); }
    Component* GetNextSibling(bool f, bool w = false) { return (Component*)this->KCall(EeWonCompCall::NextSibling, f, w); }
    Window* GetRootWindow() { return (Window*)this->KCall(EeWonCompCall::RootWindow); }
    bool IsVisible() const { return (this->mComponentBits & 1) == 0; }
    bool IsDisabled() const { return (this->mComponentBits & 0x80) != 0; }
    int Width() const { return this->mBounds.Width(); }
    int Height() const { return this->mBounds.Height(); }
    Container* mParent;
    WONRectangle mBounds;
    int mComponentBits;
    int mControlId;
    unsigned char mFocusId;
    char mInvalidState;
    char mTimerFlags;
    EeWonCompExtraData* mExtraStuff;
    EeWonContainer* mCt;
protected:
    intptr_t KCall(EeWonCompCall k, intptr_t a = 0, intptr_t b = 0, intptr_t c = 0) { return ee_won_comp_call(this, ee_won_comp_game_host, k, a, b, c); }
};

template<class T> struct WONMadeClassOf { static constexpr EeWonMadeClass k = EeWonMadeClass::None; };
template<class T> T* WONCompCast(Component* c)
{
    if (c == NULL) return NULL;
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
    Component* GetFrontChild() { return (Component*)ee_won_ct_call(this->mCt, EeWonCtCall::GetField, (intptr_t)EeWonCtField::FrontChild, 0, 0); }
};
template<> struct WONMadeClassOf<Container> { static constexpr EeWonMadeClass k = EeWonMadeClass::Container; };

inline intptr_t WONBtnCall(Component* b, EeWonBtnCall c, intptr_t x = 0, intptr_t y = 0, intptr_t z = 0) { return ee_won_btn_call(ee_won_btn_made(b), c, x, y, z); }
inline const GUIString& WONBtnText(Component* b) { const GUIString* s = (const GUIString*)ee_won_comp_call(b, ee_won_comp_game_host, EeWonCompCall::ButtonText, 0, 0, 0); return s ? *s : gEmptyGUIString; }
inline intptr_t WONListCall(Component* l, EeWonListCall c, intptr_t a = 0, intptr_t b = 0, intptr_t d = 0) { return ee_won_list_call(ee_won_list_made_list(l), c, a, b, d); }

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

class WindowManager : public RefCount {
public:
    static WindowManager* GetDefaultWindowManager() { return (WindowManager*)ee_won_wm_default(); }
    WindowManager() = delete;
    EeWonPlatWm* mRust;
    void* mEventForward;
    void PostEvent(WindowEventBase* e, bool s = true) { ee_won_wm_call(this->mWmObj.p, EeWonWmCall::PostEvent, (intptr_t)e, s ? 1 : 0, 0, 0); }
    Component* GetModalComponent() const { return (Component*)ee_won_wm_call(this->mWmObj.p, EeWonWmCall::GetField, (intptr_t)EeWonWmField::ModalComponent, 0, 0, 0); }
    struct WmObj { EeWonWm* p; };
    WmObj mWmObj;
};

class Window : public RefCount {
public:
    Window() = delete;
    EeWonPlatWin* mRust;
    struct WinObj { EeWonWindow* p; };
    WinObj mWinObj;
    SmartPtr<RefCount> mDisplayContext;
    WindowManager* mManager;
    SmartPtr<RootContainer> mRoot;
};

static_assert(offsetof(Component, mParent) == EE_WON_COMP_MEMBERS_AT + offsetof(EeWonCompMembers, parent)
              && offsetof(Component, mCt) == EE_WON_COMP_MEMBERS_AT + offsetof(EeWonCompMembers, ct)
              && sizeof(Container) == EE_WON_COMPONENT_SIZE
              && offsetof(RootContainer, mWindow) == EE_WON_ROOT_WINDOW_AT
              && offsetof(Window, mManager) == EE_WON_WINDOW_MANAGER_AT
              && offsetof(Window, mDisplayContext) == EE_WON_WINDOW_CONTEXT_AT,
              "records.rs layout");
}
#endif
#endif
