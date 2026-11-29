// The WON library's C++ hooks: AsyncOp's (lifecycle, status, timeout and completion), the library core table and
// ConfigObject's host (ConfigObject.cpp's until WON lobby/net 43: the calls ee_won's config group, rust/crates/
// ee_won_net/src/cfgobject.rs, makes into the C++ object, its group pointers and its parsers, and the exceptions a
// hook lets through; the typed values are Rust objects, ee_won_lobby cfgval.rs)
// UNIT-FLAGS: -O2 -MD -GR -GX -DEE_DINKUM_SXL233
#include <windows.h>
#include "lle/LowLevelEngine.h"
#include "ee/wonapi/WONLobbyGUI.h"
#include "ee/wonapi/WONLobbyConfig.h"
#include "platform/PlatFile.h"
#include "rust/won_net/apicore.h"
#include "rust/won_net/hostop.h"
// The socket error codes WON reports are Winsock's, the platform layer's numbering everywhere (checked by
// ee_won_net status_codes.rs's the_socket_errors_are_winsocks_numbering)
namespace WONAPI {
// The op is a Rust object (rust/crates/ee_won_net/src/opobj.rs EeWonAsyncOp): its state, lock, completion and
// container, and every step below. These are the calls it makes back into the C++ (one table for every op and
// AsyncOpTracker): the virtual hooks, WONAPICore's queue and timer, the completion's references and call, the op's
// references and kill.
static void HookRun(void* inOp) { static_cast<AsyncOp*>(inOp)->RunHook(); }
static void HookCleanup(void* inOp) { static_cast<AsyncOp*>(inOp)->CleanupHook(); }
static void HookCoreQueue(void* inOp) { WONAPICore::QueueOp(static_cast<AsyncOp*>(inOp)); }
static void HookTimerAdd(void* inOp,uint32_t inTimeout) { WONAPICore::AddTimerOp(static_cast<AsyncOp*>(inOp),inTimeout); }
static void HookTimerRemove(void* inOp) { WONAPICore::RemoveTimerOp(static_cast<AsyncOp*>(inOp)); }
static void HookCompletionCall(void* inCompletion,void* inOp)
{ static_cast<CompletionBase<AsyncOpPtr>*>(inCompletion)->Complete(static_cast<AsyncOp*>(inOp)); }
static void HookOpKill(void* inOp) { static_cast<AsyncOp*>(inOp)->Kill(true); }
// a completion's and an op's references too (each a RefCount at its own address: single inheritance)
static void HookRefAdd(void* inObject) { static_cast<RefCount*>(inObject)->AddRef(); }
static void HookRefRelease(void* inObject) { static_cast<RefCount*>(inObject)->Release(); }
// a completion whose call is Rust's (ee_won opobj.rs EeWonCompletion): the tracker's and the op base's timers' and
// repeating receives' (their C++ classes, TrackerCompletion and HostCompletion, are deleted)
class RustCompletion : public CompletionBase<AsyncOpPtr> {
    EeWonCompletion* mBody; // owned
public:
    explicit RustCompletion(EeWonCompletion* inBody) : mBody(inBody) {}
    virtual ~RustCompletion() { ee_won_completion_free(this->mBody); }
    virtual void Complete(AsyncOpPtr inOp) { ee_won_completion_run(this->mBody, inOp.get()); }
};
static void* HookNewCompletion(EeWonCompletion* inBody)
{
    return static_cast<CompletionBase<AsyncOpPtr>*>(new RustCompletion(inBody));
}
static bool HookCallback(void* inOp,void* inChild,int32_t inParam)
{
    return static_cast<AsyncOp*>(inOp)->CallbackHook(static_cast<AsyncOp*>(inChild),inParam);
}
static const EeWonAsyncOpHooks kAsyncOpHooks={HookRun,HookCleanup,HookCoreQueue,HookTimerAdd,HookTimerRemove,
                                             HookRefAdd,HookRefRelease,HookCompletionCall,
                                             HookRefAdd,HookRefRelease,HookOpKill,HookRefAdd,HookRefRelease,
                                             HookNewCompletion,HookCallback};
const EeWonAsyncOpHooks* AsyncOpHooks() { return &kAsyncOpHooks; }

// ---- the library's core table (ee_won cppcore.rs): what the Rust objects' own calls still need the C++ for
// a C++ object's Rust object of the kind (NULL when it is not of the kind's class)
static void* CoreObjectOf(void* inObject,EeWonCoreObject inKind)
{
    RefCount* r=static_cast<RefCount*>(inObject);
    if (WonRustRef* x=dynamic_cast<WonRustRef*>(r)) return x->Get(inKind); // the HTTP connections and sessions
    switch(inKind) {
#define EE_WON_CORE_OF(kind,cls,get) case EeWonCoreObject::kind: { cls* x=dynamic_cast<cls*>(r); return x ? (void*)x->get : NULL; }
    EE_WON_CORE_OF(Op,AsyncOp,GetOpObject())
    EE_WON_CORE_OF(SocketOp,SocketOp,GetSocketOpObject())
    EE_WON_CORE_OF(Socket,AsyncSocket,GetSocketObject())
    EE_WON_CORE_OF(Queue,QueueSocket,GetQueueObject())
    EE_WON_CORE_OF(UdpManager,UDPManager,GetManagerObject())
    EE_WON_CORE_OF(UdpRecv,UDPManagerRecvOp,GetUdpObject())
    EE_WON_CORE_OF(UdpSendRecv,UDPManagerSendRecvOp,GetUdpObject())
    EE_WON_CORE_OF(ServerConn,ServerConnection,GetConnObject())
    EE_WON_CORE_OF(RouteOp,RoutingOp,mRust)
    EE_WON_CORE_OF(RouteConn,RoutingConnection,GetRouteObject())
    EE_WON_CORE_OF(AuthCtx,AuthContext,Core())
    EE_WON_CORE_OF(HostOp,RustServerOp,GetRustOp())
    EE_WON_CORE_OF(Context,ServerContext,GetListObject())
    EE_WON_CORE_OF(Smart,SmartRoutingConnection,mModel)
#undef EE_WON_CORE_OF
    default: break;
    }
    return NULL;
}
static void* CoreSocketOpDuplicate(void* inOp)
{
    return static_cast<SocketOp*>(static_cast<AsyncOp*>(static_cast<RefCount*>(inOp)))->Duplicate();
}
static void* CoreNewOp() { return static_cast<RefCount*>(new AsyncOp); }
static void* CoreNewSocketOp(EeWonCoreSocketOp inKind,void* inSocket,void* inBytes,const EeWonIpAddr* inAddr,
                             uint32_t inSize)
{
    return static_cast<RefCount*>(static_cast<AsyncOp*>(new SocketOp(inKind,static_cast<AsyncSocket*>(static_cast<RefCount*>(inSocket)),
                                static_cast<const ByteBuffer*>(static_cast<RefCount*>(inBytes)),inAddr,inSize)));
}
static void* CoreNewQueueSocket(int32_t inType,bool inBlocking)
{ return static_cast<RefCount*>(inBlocking ? new BlockingSocket(inType) : new QueueSocket(inType)); }
static void* CoreNewUdpRecvOp(const EeWonIpAddr* inAddr) { return static_cast<RefCount*>(new UDPManagerRecvOp(inAddr)); }
static long CoreUdpCheck(void* inOp,const uint8_t* inData,size_t inLength,bool* outThrew)
{
    *outThrew=false;
    try {
        ReadBuffer aMessage(inData,static_cast<unsigned long>(inLength));
        return static_cast<UDPManagerRecvOp*>(static_cast<AsyncOp*>(static_cast<RefCount*>(inOp)))->CheckMessage(aMessage);
    }
    catch(ReadBufferException&) {
        *outThrew=true;
        return 0;
    }
}
static long CoreBindLocal(void* inSocket,uint16_t inPort,bool inReuse)
{
    return static_cast<AsyncSocket*>(static_cast<RefCount*>(inSocket))->Fn2B0D90(inPort,inReuse);
}
static const EeWonByteBuffer* CoreBytesOf(void* inBuffer)
{
    return static_cast<const ByteBuffer*>(static_cast<RefCount*>(inBuffer))->mBytes;
}
// ---- the socket op base's and the socket's calls (SocketRunHooks.cpp and AsyncSocket.cpp are deleted)
static SocketOp* SockOp(void* inOp) { return static_cast<SocketOp*>(static_cast<AsyncOp*>(static_cast<RefCount*>(inOp))); }
static long CoreSocketOpStart(void* inOp) { return SockOp(inOp)->Start(); }
static void CoreAddToSocketThread(void* inOp) { ee_won_api_socket_op(static_cast<void*>(SockOp(inOp)), true); } // WONAPICore's AddToSocketThread
static void* CoreBytesAdopt(EeWonByteBuffer* inBytes) { return static_cast<RefCount*>(new ByteBuffer(inBytes)); } // (its first reference is Rust's)
// the socket's virtual Duplicate (cppcore.rs n_accept: AsyncSocket::Accept is Rust's)
static void* CoreSocketDuplicate(void* inSocket)
{
    return static_cast<RefCount*>(static_cast<AsyncSocket*>(static_cast<RefCount*>(inSocket))->Duplicate());
}
static void CoreSocketHook(void* inSocket,int32_t inWhich)
{
    AsyncSocket* aSocket=static_cast<AsyncSocket*>(static_cast<RefCount*>(inSocket));
    if(inWhich==0) aSocket->OpenHook();
    else if(inWhich==1) aSocket->CloseHook();
    else aSocket->KillHook();
}
static void* CoreNewHttpConn() { return static_cast<RefCount*>(new WonRustRef(EeWonCoreObject::HttpConn)); }
// the routing classes' (ee_won routecpp.rs): a new op on a connection, the connection's two virtuals
static RoutingConnection* RouteConn(void* inConn)
{ return static_cast<RoutingConnection*>(static_cast<AsyncSocket*>(static_cast<RefCount*>(inConn))); }
static void* CoreNewRouteOp(void* inConn,int32_t inType)
{
    return static_cast<RefCount*>(static_cast<AsyncOp*>(new RoutingOp(inConn!=NULL ? RouteConn(inConn) : NULL,inType)));
}
static void* CoreRouteVirtual(void* inConn,int32_t inWhich,void* inOp,uint8_t inType)
{
    if(inWhich==0) {
        RouteConn(inConn)->RoutingOpCompleteHook(static_cast<RoutingOp*>(static_cast<AsyncOp*>(static_cast<RefCount*>(inOp))));
        return NULL;
    }
    SmartPtr<RoutingOp> anOp=RouteConn(inConn)->GetUnsolicitedDerivedOp(inType);
    if(anOp.get()==NULL) return NULL;
    anOp->AddRef();
    return static_cast<RefCount*>(static_cast<AsyncOp*>(anOp.get()));
}
static long CoreSocketOpContinue(void* inOp)
{
    return static_cast<SocketOp*>(static_cast<AsyncOp*>(static_cast<RefCount*>(inOp)))->Continue();
}
static const EeWonCoreHooks kCoreHooks={HookRefAdd,HookRefRelease,HookCompletionCall,CoreObjectOf,
                                        CoreSocketOpDuplicate,CoreNewOp,HookNewCompletion,CoreNewSocketOp,
                                        CoreNewQueueSocket,CoreNewUdpRecvOp,CoreUdpCheck,
                                        reinterpret_cast<void*>(&UDPManagerSendRecvOp::StaticCheckResponse),
                                        CoreBindLocal,CoreBytesOf,CoreSocketOpContinue,CoreSocketOpStart,
                                        CoreAddToSocketThread,CoreBytesAdopt,NULL /* the transform: cppcore.rs n_transform */,
                                        CoreSocketDuplicate,CoreSocketHook,CoreNewRouteOp,CoreRouteVirtual,CoreNewHttpConn};
const EeWonCoreHooks* WonCore() { return &kCoreHooks; }
// the Rust objects' maker of a Rust op's C++ op (cppcore.rs new_host_op: the peer auth and HTTP get ops a Rust op
// makes, GameSpySupport's service lookup; ServerOp.cpp's until R6 WON lobby and network round 38)
static void* NewHostOp(EeWonHostOp* inOp) { return static_cast<RefCount*>(static_cast<AsyncOp*>(new RustServerOp(inOp))); }
[[maybe_unused]] static const bool sHostOpMaker = (ee_won_core_set_new_host_op(NewHostOp), true);


// ---- ConfigObject's host (ee_won cfgobject.rs EeWonCfgoOp)
static_assert(sizeof(StringParser) == sizeof(EeWonCfgStringParser), "the Rust view of a StringParser");
static_assert(offsetof(StringParser, mPos) == offsetof(EeWonCfgStringParser, pos), "the cursor");
static_assert(offsetof(StringParser, mWide) == offsetof(EeWonCfgStringParser, wide), "the unit flag");

bool ConfigObject::Ret(int r, CfgExc& x)
{
    if (r == -1) throw ConfigObjectException(x.mText, x.mFlag);
    if (r == -2) throw FileReaderException(x.mText);
    return r != 0;
}

intptr_t ConfigObject::Host(EeWonCfgoOp op, void* o, intptr_t a, intptr_t b, intptr_t c, intptr_t d, void* x)
{
    typedef EeWonCfgoOp Op;
    ConfigObject* obj = static_cast<ConfigObject*>(o);
    EeWonCfgVal* v = static_cast<EeWonCfgVal*>(o);
    typedef EeWonCfgValCall VC;
    CfgExc* e = static_cast<CfgExc*>(x);
    switch (op) {
    case Op::ObjAddRef: obj->AddRef(); return 0;
    case Op::ObjRelease: obj->Release(); return 0;
    case Op::ObjNew: return (intptr_t)new ConfigObject;
    case Op::ObjFactory: return (intptr_t)((ConfigObjectFactory)a)();
    case Op::ObjRust: return (intptr_t)obj->mObj;
    case Op::ObjSetParent: obj->mParent = (ConfigObject*)a; return 0;
    case Op::ObjSetName: (a ? obj->mBaseName : obj->mName).assign((const char*)b, (size_t)c); return 0;
    case Op::ValAddRef: ee_won_cfgval_call(v, VC::AddRef, 0, 0); return 0;
    case Op::ValRelease: ee_won_cfgval_call(v, VC::Release, 0, 0); return 0;
    case Op::ValInit: ee_won_cfgval_call(v, VC::Init, 0, 0); return 0;
    case Op::ValRead: return ee_won_cfgval_call(v, VC::Read, a, 0);
    case Op::ValWrite: ee_won_cfgval_call(v, VC::Write, a, b); return 0;
    case Op::ValCopy: ee_won_cfgval_call(v, VC::Copy, a, 0); return 0;
    case Op::ValIsDefault: return ee_won_cfgval_call(v, VC::IsDefault, 0, 0);
    case Op::ValSetDefault: ee_won_cfgval_call(v, VC::SetDefault, a, 0); return 0;
    case Op::GroupSet: *(SmartPtr<ConfigObject>*)a = (ConfigObject*)b; return 0;
    case Op::ParserNew: return (intptr_t)new ConfigParser;
    case Op::ParserFree: delete (ConfigParser*)a; return 0;
    case Op::ParserRust: return (intptr_t)((ConfigParser*)a)->Obj();
    case Op::SetExc: e->mKind = (int)a; e->mFlag = b != 0; e->mText.assign((const char*)c, (size_t)d); return 0;
    case Op::TakeExc: {
        ((EeWonByteSink)a)((void*)b, B(e->mText), e->mText.length());
        bool f = e->mFlag;
        e->mKind = 0;
        e->mText.erase();
        return f;
    }
    default: break;
    }
    // the hooks: what the original's frames let through is recorded for the Rust caller
    try {
        switch (op) {
        case Op::ObjPreParse: return obj->PreParse((ConfigParser*)a);
        case Op::ObjPostParse: return obj->PostParse((ConfigParser*)a);
        case Op::ObjHandleInstruction: return obj->HandleInstruction((ConfigParser*)a, std::string((const char*)b, (size_t)c));
        case Op::ObjHandleValueInstruction:
            return obj->HandleValueInstruction((ConfigParser*)a, std::string((const char*)b, (size_t)c), *(StringParser*)d);
        case Op::ObjReset: obj->Reset(a != 0); return 0;
        default: return 0;
        }
    } catch (ConfigObjectException& ex) {
        e->mKind = 1; e->mFlag = ex.mFlag; e->mText = ex.mText;
        return -1;
    } catch (FileReaderException& ex) {
        e->mKind = 2; e->mFlag = false; e->mText = ex.mDescription;
        return -2;
    }
}
}
