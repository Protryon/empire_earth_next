// WONAPI network hooks and DirList text readers for the game build (drivers use tests/won/drv/won_routing_frozen.h).
#ifdef EE_WON_DRIVER
#include "won_routing_frozen.h"
#elif !defined(EE_WONAPI_WONROUTING_H)
#define EE_WONAPI_WONROUTING_H
#include "ee/wonapi/WONBuffer.h"
#include "rust/won_net/hostop.h"
#include "rust/won_net/netmade.h"
#include "rust/won_net/rustref.h"
#include "rust/won_net/virt.h"
namespace WONAPI {
inline std::wstring DirList::Name(size_t inIndex) const
{ std::wstring s; ee_won_dirlist_text(this->mList, inIndex, EeWonDirText::Name, WonWideSink, &s); return s; }
inline std::wstring DirList::DisplayName(size_t inIndex) const
{ std::wstring s; ee_won_dirlist_text(this->mList, inIndex, EeWonDirText::DisplayName, WonWideSink, &s); return s; }
namespace WonHooks {
inline const EeWonCoreHooks* Core()
{
    static const EeWonCoreHooks k = {
        ee_won_rc_add, ee_won_rc_release, NULL, NULL, ee_won_virt_socketop_duplicate, ee_won_netmade_op,
        ee_won_completion_new_rc, ee_won_netmade_socketop, ee_won_netmade_queue_socket, ee_won_netmade_udp_recvop,
        NULL, NULL, ee_won_netmade_bind_local, ee_won_bytes_made_of, ee_won_virt_socketop_continue,
        ee_won_virt_socketop_start, ee_won_cpp_socket_thread_add, ee_won_bytes_made_adopt, NULL,
        ee_won_netmade_duplicate, ee_won_virt_socket_hook, ee_won_netmade_route_op, ee_won_virt_route,
        ee_won_rustref_new_conn};
    return &k;
}
inline const bool sBound = (ee_won_netmade_bind(Core()), true);
}
}
#include "ee/wonapi/WONAuthContext.h"
#endif
