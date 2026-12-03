#ifndef EE_WONAPI_WONLOBBYCORE_H
#define EE_WONAPI_WONLOBBYCORE_H
#include "ee/wonapi/WONRouting.h"
#include "ee/wonapi/WONLobbyResource.h"
#include "rust/won_lobby/lobbytext.h"
namespace WONAPI {
class Component;
int LobbyDoDialog(Component* inDialog);
void LobbyExit(int inScreen);
void LobbyShowCreateAccount();
void LobbyShowLostPassword();
void LobbyShowLostUsername();
class Container;
class ChatCommandParser;
class LobbyGame;
class LobbyClient;
Container* GetLobbyRoot();
void LobbyOpenPopup(Component* inPopup, int inFlags, int inX, int inY);
void LobbyPlaySound(Sound* inSound);
void LobbyShowLoginScreen();
AuthContext* GetLobbyAuthContext();
const std::string& LobbyGetSysTOUPath();
const std::string& LobbyGetGameTOUPath();
// the player-facing text of a WON status (ee_won_lobby lobbytext.rs over statusstr.rs; WONStatusString.cpp until R6 WON
// GUI round 40): the text adopted from its one reference
inline GUIString GetWONStatusString(WONStatus inStatus)
{ GUIStringData* d = (GUIStringData*)ee_won_lobby_status_string((int32_t)inStatus); GUIString s(d); d->Release(); return s; }
bool LobbyOnLoginScreen();
bool LobbyOnLanScreen();
class ComponentEvent;
void LobbySendEventTo(ComponentEvent* inEvent, Component* inTarget);
ChatCommandParser* LobbyGetRoomChatParser(int inRoomSpec);
void LobbySetClientBlocked(LobbyClient* inClient, bool inBlocked, unsigned int inRoomSpec);
void LobbySetClientIgnored(LobbyClient* inClient, bool inIgnored, unsigned int inRoomSpec);
int LobbyGetGameScreenType();
class Window;
void LobbyDoErrorDialog(const GUIString& inTitle, WONStatus inStatus);
void LobbyDispatchEvent(ComponentEvent* inEvent);
bool LobbyIsCDKeyValid(); // 0x75b560 (a flag of the lobby's private state)
void LobbyShowLanScreen();
Window* LobbyGetRootWindow();
void LobbyShowLobbyTab();
bool LobbyOnInternetScreen();
class ColorScheme;
ColorScheme* LobbyGetColorScheme(); // Component::GetColorScheme 0x6f5970
void LobbyAddLogicListener(Component* inComponent); // wraps AddListener 0x6f4b10
Component* LobbyGetCurrentScreen();
void LobbySetNetworkAdapter(long inAddress); // 0x75b9c0 (a numeric IPv4 address)
void LobbyBindUDPPort(); // sets up the UDP port from the config
void LobbyShowInternetScreen();
void LobbyRemoveEventHooks(); // 0x759040 (removes the lobby's event and timer hooks)

class LobbyServerList;
}
#endif
