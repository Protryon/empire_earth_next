// WONAPI's op, socket and routing names as the game's WON front end and lobby use them. The classes (AsyncOp,
// SocketOp, AsyncSocket, QueueSocket, BlockingSocket, UDPManager and its ops, RoutingOp, RustServerOp,
// ServerConnection, RoutingConnection, the lobby's LobbyLanSocket) are Rust-made RefCounts since R6 WON round 53
// (rust/crates/ee_won_net/src/netmade.rs: one RefCount without a vtable owning each class's Rust object, freed by its
// kind); the game reaches their Rust objects through WonPart. The drivers (EE_WON_DRIVER) keep the C++ classes as
// they were (tests/won/drv/won_routing_frozen.h). Requires ee/EEWonNet.h.
#ifdef EE_WON_DRIVER
#include "won_routing_frozen.h"
#elif !defined(EE_WONAPI_WONROUTING_H)
#define EE_WONAPI_WONROUTING_H

#include "rust/won_net/status_codes.h"
#include "ee/wonapi/WONDriver.h"
#include <time.h>
#include <stdlib.h>
#include <vector>
#include <list>
#include "ee/wonapi/WONBuffer.h"
#include "platform/PlatTime.h"
#include "rust/won_net/admin.h"
#include "rust/won_net/certhost.h"
#include "rust/won_net/debug.h"
#include "rust/won_net/ffi_net.h"
#include "rust/won_net/fwhost.h"
#include "rust/won_net/hostbase.h"
#include "rust/won_net/hostnative.h"
#include "rust/won_net/httpcpp.h"
#include "rust/won_net/httpdoc.h"
#include "rust/won_net/peerop.h"
#include "rust/won_net/qsock.h"
#include "rust/won_net/reqop.h"
#include "rust/won_net/routeconn.h"
#include "rust/won_net/routecpp.h"
#include "rust/won_net/routereq.h"
#include "rust/won_net/rustref.h"
#include "rust/won_net/dnstest.h"
#include "rust/won_net/servconn.h"
#include "rust/won_net/sockobj.h"
#include "rust/won_net/sockop.h"
#include "rust/won_net/sockops.h"
#include "rust/won_net/sockthread.h"
#include "rust/won_net/udpmgr.h"
#include "rust/won_net/udpops.h"
#include "rust/won_net/userstatus.h"
#include "rust/won_net/servctx.h"
#include "rust/won_net/hostop.h"
#include "rust/won_net/apicore.h"
#include "rust/won_net/httpengine.h"
#include "rust/won_net/routeop.h"
#include "rust/won_net/smartroute.h"
#include "rust/won_net/virt.h"
#include "rust/won_net/netmade.h"

namespace WONAPI {

typedef long WONStatus;
enum AsyncRunMode { OP_MODE_ASYNC=1, OP_MODE_BLOCK=2 }; //32-bit enum (WON SDK)
typedef long RoutingOpType;
enum AuthType { AUTH_TYPE_NONE=0, AUTH_TYPE_SESSION=1, AUTH_TYPE_PERSISTENT=2, AUTH_TYPE_PERSISTENT_NOCRYPT=3 };

inline std::wstring DirList::Name(size_t inIndex) const
{ std::wstring s; ee_won_dirlist_text(this->mList, inIndex, EeWonDirText::Name, WonWideSink, &s); return s; }
inline std::wstring DirList::DisplayName(size_t inIndex) const
{ std::wstring s; ee_won_dirlist_text(this->mList, inIndex, EeWonDirText::DisplayName, WonWideSink, &s); return s; }

// the status text (ee_won's status table; WONStatus.cpp, 0x29deb0, is deleted): a WS_ name, or a number valid until
// this thread's next unnamed status
inline const char* WONStatusToString(WONStatus inStatus) { return ee_won_status_text(inStatus); }

// WON's millisecond tick (was GetTickCount): real time, wraps every 2^32 ms like GetTickCount; compare by unsigned
// 32-bit difference
inline uint32_t WONTickCount() { return (uint32_t)PlatTimeMilliseconds64(); }

class AsyncOp;      // (names only: WONAPICore's static calls take them)
class SocketOp;
inline const EeWonCoreHooks* WonCore();
inline const EeWonAsyncOpHooks* AsyncOpHooks() { return ee_won_netmade_ops(); }

// a Rust-made object's Rust object of a class (netmade.rs; null for another class)
inline RefCount* WonRc(void* inObj) { return static_cast<RefCount*>(inObj); } // a made object as its RefCount
template <class T> inline T* WonPart(const void* inObj, EeWonCoreObject inKind)
{ return static_cast<T*>(ee_won_netmade_part(const_cast<void*>(inObj), inKind)); }
inline EeWonAsyncOp* WonOpOf(const void* inOp) { return WonPart<EeWonAsyncOp>(inOp, EeWonCoreObject::Op); }
inline EeWonQueueSocket* WonQueueOf(const void* inSocket) { return WonPart<EeWonQueueSocket>(inSocket, EeWonCoreObject::Queue); }
inline EeWonHostOp* WonHostOf(const void* inOp) { return WonPart<EeWonHostOp>(inOp, EeWonCoreObject::HostOp); }

inline void WonStringSink(void* inContext, const uint8_t* inBytes, size_t inLength) // bytes into the std::string
{ static_cast<std::string*>(inContext)->assign(reinterpret_cast<const char*>(inBytes), inLength); }
// a server op's bytes by number and element (RustServerOp::GetBytes)
inline std::string WonHostBytes(const void* inOp, int inWhich, long long inIndex = 0)
{ std::string aBytes; ee_won_hostop_bytes(WonHostOf(inOp), inWhich, inIndex, WonStringSink, &aBytes); return aBytes; }

#define EE_WON_ROUTE_OPS_RUST 1 // the ops are Rust objects (won_routeops_test reads them so)
#define EE_WON_USER_STATUS_RUST 1 // the user status map is a Rust object (won_userstatus_test sets it so)

// the WON server list the account ops use (??_G 0xceaec, dtor 0xceb08; sizeof 0x3c): ee_won's (servctx.rs: the
// addresses, their order, the one-time shuffle and the lock) behind a Rust-made RefCount since R6 WON lobby and
// network round 46 (the C++ class is gone); its calls are ee_won_ctx_* on CtxList(context)
inline ServerContext* ServerContextNew() { return static_cast<RefCount*>(ee_won_ctx_make()); }
inline EeWonServerList* CtxList(ServerContext* inContext) { return ee_won_ctx_of(inContext); }

// an op tracker (a logic's): the Rust object opobj.rs EeWonOpTracker (the ops tracked by id, a reference each, in id
// order; an op tracked once; its lock) owned by its holder; its calls are ee_won_op_tracker_*
struct WonOpTracker {
    WonOpTracker() : p(ee_won_op_tracker_new(AsyncOpHooks())) {}
    ~WonOpTracker() { ee_won_op_tracker_free(this->p); }
    WonOpTracker(const WonOpTracker&) = delete;
    WonOpTracker& operator=(const WonOpTracker&) = delete;
    EeWonOpTracker* p; // owned
};

}
// CDKey and AuthContext (their forwarders need the names above)
#include "ee/wonapi/WONAuthContext.h"
#include "rust/won_net/httpget.h"
#include "rust/won_net/reqhost.h"
#include "rust/won_net/reqmake.h"
#include "rust/won_net/authcpp.h"
namespace WONAPI {
// GetCertOp(auth) (2e3c30; certhost.rs): a server op with the auth context's server context and the context
inline RefCount* WonNewGetCert(AuthContext* inContext)
{
    return static_cast<RefCount*>(ee_won_netmade_host_op_init(ee_won_hostop_getcert(), EeWonHostInit::GetCert,
                                                              inContext->GetServerContext().get(), static_cast<RefCount*>(inContext), 0));
}
// a ServerRequestOp on the context with a Rust op derived from it (ee_won_reqop_* constructors), taken
inline RefCount* WonNewRequest(EeWonReqOp* inOp, ServerContext* inContext)
{ return static_cast<RefCount*>(ee_won_hostop_new_request(inOp, true, inContext, NULL, -1, NULL)); }
inline void* AuthContext::NewCertOp(void* inContext) // the certificate op the auth flow makes (authcpp.rs)
{ return WonNewGetCert(static_cast<AuthContext*>(static_cast<RefCount*>(inContext))); }
inline void AuthContext::Init()
{ this->mCore = ee_won_authctx_new_default(static_cast<RefCount*>(this), WonCore(), NewCertOp, static_cast<RefCount*>(ServerContextNew())); }
// HTTPConnection and HTTPSession are wholly ee_won's (httpengine.rs) behind a Rust-made RefCount (rustref.rs)
inline RefCount* HttpSessionNew()
{ return static_cast<RefCount*>(ee_won_rustref_make(EeWonCoreObject::HttpSession, WonCore())); }

// The C++ the Rust objects still call: a ByteBuffer's bytes and a new one; the classes' virtuals are a Rust match
// (virt.rs), their news netmade.rs's
namespace WonHooks {
inline const EeWonByteBuffer* CoreBytesOf(void* inBuffer)
{ return static_cast<const ByteBuffer*>(static_cast<RefCount*>(inBuffer))->mBytes; }
inline void* CoreBytesAdopt(EeWonByteBuffer* inBytes) { return static_cast<RefCount*>(new ByteBuffer(inBytes)); } // (its first reference is Rust's)
inline const EeWonCoreHooks* Core()
{
    static const EeWonCoreHooks k={ee_won_rc_add,ee_won_rc_release,NULL,NULL,ee_won_virt_socketop_duplicate,ee_won_netmade_op,
                                   ee_won_completion_new_rc,ee_won_netmade_socketop,ee_won_netmade_queue_socket,
                                   ee_won_netmade_udp_recvop,NULL,NULL,ee_won_netmade_bind_local,CoreBytesOf,
                                   ee_won_virt_socketop_continue,ee_won_virt_socketop_start,ee_won_cpp_socket_thread_add,
                                   CoreBytesAdopt,NULL,ee_won_netmade_duplicate,ee_won_virt_socket_hook,
                                   ee_won_netmade_route_op,ee_won_virt_route,ee_won_rustref_new_conn};
    return &k;
}
inline const bool sBound = (ee_won_netmade_bind(Core()), true);
}
inline const EeWonCoreHooks* WonCore() { return WonHooks::Core(); }
}

#endif
