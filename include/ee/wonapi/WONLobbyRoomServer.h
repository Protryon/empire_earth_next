// Room and server list controls: RoomLabelCtrl (0xa0 bytes; the label naming the current room) and ServerListCtrl are
// lobbyctl.rs controls with no C++ class (R6 WON round 52).

#ifndef EE_WONAPI_WONLOBBYROOMSERVER_H
#define EE_WONAPI_WONLOBBYROOMSERVER_H
#include "ee/wonapi/WONLobbyGUI.h"
#include "ee/wonapi/WONLobbyScreens.h"
#include "rust/won_lobby/rootscreen.h"

// RootScreen (0xcc bytes): the internet or LAN lobby screen with its tabs (lobby, game, direct connect,
// LAN, help, news).
namespace WONAPI {
class RootScreen : public Container {
public:
    RootScreen(bool);
    virtual ~RootScreen(); // writes its own vtable pointer (0x7c3d2f); frees ten members, then the base
    void InitComponent(ComponentInit&);
    void Virtual08(); // 0x7c46d0; slot 0x08 (SizeChanged)
    void HandleComponentEvent(ComponentEvent*);
    bool OnDirectConnectTab();
    bool OnLanTab();
    void EnterGameTab(bool);
    void ShowLobbyTab();
    EeWonRootScreenFields mFields = {}; // the scalar members (the flags, the tab ids): rootscreen.rs's record
    SmartPtr<Component> mTabCtrl; // 0x88 (a Rust-made TabCtrl)
    GUIString mDefaultTabName; // 0x8c
    SmartPtr<Component> mHelpTab; // 0x90 (a GameBrowserCtrl control)
    SmartPtr<Component> mNewsTab; // 0x94
    SmartPtr<Component> mLowerLayoutPoint; // 0x98
    SmartPtr<Component> mLowerDivider; // 0x9c (an MSSeperator kind)
    SmartPtr<Component> mSierraLogo; // 0xa0
    SmartPtr<Component> mLowerBanner; // 0xa4
    SmartPtr<Component> mLowerBannerFrame; // 0xa8 (a Rust-made RectangleComponent3D: compmade.rs Rect3D)
    SmartPtr<Component> mBackButton; // 0xac
    EE_WON_COMP_HOOKS(RootScreen, EE_WCH_InitComponent EE_WCH_Virtual08 EE_WCH_HandleComponentEvent)
};
}

// RoomCtrl (the room list with Join and Create buttons) is its shell made with its kind (Room).

// ServerListCtrl (R6 WONLobby round 13): the game list with filter combos and sortable columns, a lobbyctl.rs control
// (srvlistctl.rs: the controls, the columns, the rows by game, the filters, the timer); no C++ class (R6 WON round 52).

#endif
