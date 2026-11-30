// Room and server list controls. RoomLabelCtrl (0xa0 bytes): the label naming the current room.

#ifndef EE_WONAPI_WONLOBBYROOMSERVER_H
#define EE_WONAPI_WONLOBBYROOMSERVER_H
#include "ee/wonapi/WONLobbyGUI.h"
#include "ee/wonapi/WONLobbyScreens.h"
#include "rust/won_lobby/rootscreen.h"
namespace WONAPI {
class RoomLabelCtrl : public LobbyRustCtrl {
public:
    RoomLabelCtrl() : LobbyRustCtrl(EeWonLobbyCtlKind::RoomLabel) {}
    void SetField(int inField, intptr_t inValue) { this->CCall(EeWonLobbyCtlCall::SetField, inField, inValue); }
};
}
// Widgets used by RootScreen.
namespace WONAPI {
// R6 WON GUI round 49: Rust-made (compmade.rs new_rectangle_3d: up, thickness 2, unfilled, the scheme's highlight
// and shadow; its Paint, 0x706930, gamehost.rs rect3d_layer); this is its view
class RectangleComponent3D : public Component {
public:
    RectangleComponent3D() = delete; // 0x7068f0
    int mSolidColor,mLightColor,mDarkColor; // 0x30, 0x34, 0x38 (set at 0x794c3b, 0x794c5f, 0x794c83)
    int mThickness; // 0x3c (set by RootScreen at 0x7c47fa)
    bool mUp; // 0x40 (set at 0x794ca7)
    void SetSolidColor(int c) { this->mSolidColor=c; }
    void SetLightColor(int c) { this->mLightColor=c; }
    void SetDarkColor(int c) { this->mDarkColor=c; }
    void SetThickness(int n) { this->mThickness=n; }
    void SetIsUp(bool up) { this->mUp=up; }
};
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Winvalid-offsetof"
static_assert(offsetof(RectangleComponent3D, mSolidColor) == EE_WON_COMPONENT_SIZE && offsetof(RectangleComponent3D, mUp) == EE_WON_COMPONENT_SIZE + 16,
              "compmade.rs Rect3D");
#pragma clang diagnostic pop
}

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
    SmartPtr<TabCtrl> mTabCtrl; // 0x88
    GUIString mDefaultTabName; // 0x8c
    SmartPtr<GameBrowserCtrl> mHelpTab; // 0x90
    SmartPtr<GameBrowserCtrl> mNewsTab; // 0x94
    SmartPtr<Component> mLowerLayoutPoint; // 0x98
    SmartPtr<Component> mLowerDivider; // 0x9c (an MSSeperator kind)
    SmartPtr<Component> mSierraLogo; // 0xa0
    SmartPtr<Component> mLowerBanner; // 0xa4
    SmartPtr<RectangleComponent3D> mLowerBannerFrame; // 0xa8
    SmartPtr<Component> mBackButton; // 0xac
    EE_WON_COMP_HOOKS(RootScreen, EE_WCH_InitComponent EE_WCH_Virtual08 EE_WCH_HandleComponentEvent)
};
}

// RoomCtrl (the room list with Join and Create buttons) is its shell made with its kind (Room).
namespace WONAPI {
class ServerChangedEvent;
class GroupChangedEvent;
// TreeItem and TreeArea are declared in WONLobbyGUI.h.
}

// ServerListCtrl (R6 WONLobby round 13): the game list with filter combos and sortable columns, a lobbyctl.rs
// object (srvlistctl.rs: the controls, the columns, the rows by game, the filters, the timer); the shell forwards
// TimerEvent, the config reader (LobbyNetCtrlHost.cpp) and DirectConnectCtrl call it.
namespace WONAPI {
class ServerListCtrl : public LobbyRustCtrl {
public:
    ServerListCtrl() : LobbyRustCtrl(EeWonLobbyCtlKind::ServerList) {}
    bool TimerEvent(int inDelta) { return this->CCall(EeWonLobbyCtlCall::Timer, inDelta) != 0; }
    intptr_t Cfg(EeWonLobbyCtlCfg inCall, intptr_t a = 0, intptr_t b = 0)
    { return this->CCall(EeWonLobbyCtlCall::Cfg, (intptr_t)inCall, a, b); }
    LobbyGame* GetSelGame() { return (LobbyGame*)this->Cfg(EeWonLobbyCtlCfg::SelGame); }
    EE_WON_COMP_HOOKS(ServerListCtrl, EE_WCH_TimerEvent)
};
}

#endif
