// WONLobby global entry points: inline forwarders to ee_won_lobby/gameprv.rs (R6 WON round 56).
#ifndef EE_WONAPI_WONLOBBYCORE_H
#define EE_WONAPI_WONLOBBYCORE_H
#include "ee/wonapi/WONRouting.h"
#include "ee/wonapi/WONLobbyResource.h"
#include "rust/won_lobby/lobbytext.h"
#include "rust/won_lobby/gameprv.h"
namespace WONAPI {
class Component;
class Container;
class ChatCommandParser;
class ComponentEvent;
class Window;
class ColorScheme;
WON_MODEL_FWD(LobbyGame);
WON_MODEL_FWD(LobbyClient);
WON_MODEL_FWD(LobbyServerList);
inline GUIString GetWONStatusString(WONStatus inStatus)
{ GUIStringData* d = (GUIStringData*)ee_won_lobby_status_string((int32_t)inStatus); GUIString s(d); d->Release(); return s; }
inline std::string LobbyGetTOUPath(int which)
{ std::string s; ee_won_lobby_tou_path(which, WonStringSink, &s); return s; }
inline std::string LobbyGetSysTOUPath() { return LobbyGetTOUPath(0); }
inline std::string LobbyGetGameTOUPath() { return LobbyGetTOUPath(1); }
inline int LobbyDoDialog(Component* d) { return ee_won_lobby_do_dialog(d); }
inline void LobbyExit(int s) { ee_won_lobby_exit(s); }
inline void LobbyShowCreateAccount() { ee_won_lobby_show_login_page(1); }
inline void LobbyShowLostPassword() { ee_won_lobby_show_login_page(2); }
inline void LobbyShowLostUsername() { ee_won_lobby_show_login_page(3); }
inline Container* GetLobbyRoot() { return (Container*)ee_won_lobby_root(); }
inline void LobbyOpenPopup(Component* p, int f, int x, int y) { ee_won_lobby_open_popup(p, f, x, y); }
inline void LobbyPlaySound(Sound* s) { ee_won_lobby_play_sound(s); }
inline void LobbyShowLoginScreen() { ee_won_lobby_show_login_screen(); }
inline AuthContext* GetLobbyAuthContext() { return (AuthContext*)ee_won_lobby_auth_context(); }
inline bool LobbyOnLoginScreen() { return ee_won_lobby_on_login_screen(); }
inline bool LobbyOnLanScreen() { return ee_won_lobby_on_lan_screen(); }
inline void LobbySendEventTo(ComponentEvent* e, Component* t) { ee_won_lobby_send_event_to(e, t); }
inline ChatCommandParser* LobbyGetRoomChatParser(int f) { return (ChatCommandParser*)ee_won_lobby_room_chat_parser(f); }
inline void LobbySetClientIgnored(LobbyClient* c, bool i, unsigned int r) { ee_won_lobby_set_client_ignored(c, i, r); }
inline int LobbyGetGameScreenType() { return ee_won_lobby_game_screen_type(); }
inline void LobbyDoErrorDialog(const GUIString& t, WONStatus s) { ee_won_lobby_do_error_dialog(&t, (int32_t)s); }
inline void LobbyDispatchEvent(ComponentEvent* e) { ee_won_lobby_dispatch_event(e); }
inline bool LobbyIsCDKeyValid() { return ee_won_lobby_is_cdkey_valid(); }
inline void LobbyShowLanScreen() { ee_won_lobby_show_lan_screen(); }
inline Window* LobbyGetRootWindow() { return (Window*)ee_won_lobby_root_window(); }
inline void LobbyShowLobbyTab() { ee_won_lobby_show_lobby_tab(); }
inline bool LobbyOnInternetScreen() { return ee_won_lobby_on_internet_screen(); }
inline ColorScheme* LobbyGetColorScheme() { return (ColorScheme*)ee_won_lobby_color_scheme(); }
inline void LobbyAddLogicListener(Component* c) { ee_won_lobby_add_logic_listener(c); }
inline Component* LobbyGetCurrentScreen() { return (Component*)ee_won_lobby_current_screen(); }
inline void LobbySetNetworkAdapter(long a) { ee_won_lobby_set_network_adapter((int32_t)a); }
inline void LobbyBindUDPPort() { ee_won_lobby_bind_udp_port(); }
inline void LobbyShowInternetScreen() { ee_won_lobby_show_internet_screen(); }
inline void LobbyBroadcastEvent(ComponentEvent* e, bool s) { ee_won_lobby_broadcast_event(e, s); }
inline void LobbyBroadcastLobbyEvent(int t, bool b) { ee_won_lobby_broadcast_lobby_event(t, b); }
inline int LobbyMessageBoxYesNo(const GUIString& t, const GUIString& x, bool w) { return ee_won_lobby_message_box_yes_no(&t, &x, w); }
inline Container* LobbyGetContainer() { return (Container*)ee_won_lobby_get_container(); }
inline LobbyPlayer* GetMyLobbyPlayer() { return (LobbyPlayer*)ee_won_lobby_my_player(); }
inline WindowManager* GetLobbyWindow() { return WindowManager::GetDefaultWindowManager(); }
inline void LobbyOpenRustPopup(EeWonLobbyPopupKind k, intptr_t a, intptr_t b = 0, intptr_t c = 0) { ee_won_lobby_open_rust_popup(k, a, b, c); }
}
#endif
