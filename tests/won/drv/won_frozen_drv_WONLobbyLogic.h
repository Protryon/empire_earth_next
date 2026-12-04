// Lobby logic modules: RustLogic is a Rust-made RcBoxed record (R6 WON round 56: logicshell.rs); LobbyLogicMgr is
// logicmgr.rs without a C++ host. Drivers keep the C++ classes under EE_WON_DRIVER.
#ifndef EE_WONAPI_WONLOBBYLOGIC_H
#define EE_WONAPI_WONLOBBYLOGIC_H
#include "ee/wonapi/WONDriver.h" // EE_WON_DRV
#include "ee/wonapi/WONRouting.h"
#include "ee/wonapi/WONLobbyGuard.h"
#include "rust/won_lobby/logicmgr.h"
#include "rust/won_lobby/logicshell.h"
#include "rust/won_lobby/logics.h"
#include "rust/won_lobby/routelogic.h"
#include "rust/won_lobby/stagingobj.h"
#include "rust/won_lobby/lanobj.h"
#include "rust/won_lobby/dlglogic.h"
namespace WONAPI {
class ComponentConfig;
class ComponentEvent;
WON_MODEL_FWD(LobbyGame);
WON_MODEL_FWD(LobbyClient);
#ifdef EE_WON_DRIVER
#include "won_frozen_LobbyLogic.h"
#else
typedef RefCount RustLogic;
typedef RustLogic LobbyLogic;
typedef RustLogic NetLogic;
inline intptr_t LogicV(RustLogic* l, EeWonLogicShellV v, intptr_t a = 0, intptr_t b = 0, intptr_t c = 0, intptr_t d = 0)
{ return ee_won_logicshell_made_virtual(l, v, a, b, c, d); }
inline void LogicVMessage(RustLogic* l, EeWonLogicShellV v, const ByteBuffer* m, LobbyClient* cl)
{ LogicV(l, v, (intptr_t)m, (intptr_t)cl, m != NULL ? (intptr_t)m->data() : 0, m != NULL ? (intptr_t)m->length() : 0); }
inline void* LogicRust(RustLogic* l) { return ee_won_logicshell_made_rust(l); }
template <class T> inline T* LogicSlot(RustLogic* l, int s) { return static_cast<T*>(ee_won_logicshell_made_slot(l, s)); }
inline void LogicSetSlot(RustLogic* l, int s, RefCount* o) { ee_won_logicshell_made_set_slot(l, s, o); }
inline Component* LogicDialog(RustLogic* l, int s) { return static_cast<Component*>(ee_won_logicshell_made_dialog(l, s)); }
#endif
enum { kAccountCredits, kAccountTOU };
enum { kInitAdapter };
enum { kInitSession, kInitAcceptOp, kInitFirewallSocket };
enum { kRoutingServerList, kRoutingGameList };
enum { kRoutingAddFriend, kRoutingAdminAction, kRoutingBadUser, kRoutingCreateRoom, kRoutingRoom, kRoutingPassword };
void* AccountLogicMake(void* inSelf);
void* DialogLogicMake(void* inSelf);
void* InitLogicMake(void* inSelf);
void* RoutingLogicMake(void* inSelf);
void* StagingLogicMake(void* inSelf);
void* LanLogicMake(void* inSelf);
void* PingLogicMake(void* inSelf);
}
#endif
