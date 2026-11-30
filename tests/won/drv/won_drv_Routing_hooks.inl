// the C++ virtual hooks the drivers' tables call (their subclasses override them), cut from ee/wonapi/WONRouting.h's
// WonHooks in R6 WON lobby and network round 45: the game's tables give the Rust match over the classes instead
// (ee_won_net virt.rs, EE_WON_VIRT)
#define EE_WON_VIRT(name) Virt_##name
inline void Virt_op_run(void* inOp) { static_cast<AsyncOp*>(inOp)->RunHook(); }
inline void Virt_op_cleanup(void* inOp) { static_cast<AsyncOp*>(inOp)->CleanupHook(); }
inline bool Virt_op_callback(void* inOp,void* inChild,int32_t inParam)
{
    return static_cast<AsyncOp*>(inOp)->CallbackHook(static_cast<AsyncOp*>(inChild),inParam);
}
inline void* Virt_socketop_duplicate(void* inOp)
{
    return static_cast<SocketOp*>(static_cast<AsyncOp*>(static_cast<RefCount*>(inOp)))->Duplicate();
}
inline SocketOp* SockOp(void* inOp) { return static_cast<SocketOp*>(static_cast<AsyncOp*>(static_cast<RefCount*>(inOp))); }
inline long Virt_socketop_start(void* inOp) { return SockOp(inOp)->Start(); }
inline void Virt_socket_hook(void* inSocket,int32_t inWhich)
{
    AsyncSocket* aSocket=static_cast<AsyncSocket*>(static_cast<RefCount*>(inSocket));
    if(inWhich==0) aSocket->OpenHook();
    else if(inWhich==1) aSocket->CloseHook();
    else aSocket->KillHook();
}
inline RoutingConnection* VirtConn(void* inConn)
{ return static_cast<RoutingConnection*>(static_cast<AsyncSocket*>(static_cast<RefCount*>(inConn))); }
inline void* Virt_route(void* inConn,int32_t inWhich,void* inOp,uint8_t inType)
{
    if(inWhich==0) {
        VirtConn(inConn)->RoutingOpCompleteHook(static_cast<RoutingOp*>(static_cast<AsyncOp*>(static_cast<RefCount*>(inOp))));
        return NULL;
    }
    SmartPtr<RoutingOp> anOp=VirtConn(inConn)->GetUnsolicitedDerivedOp(inType);
    if(anOp.get()==NULL) return NULL;
    anOp->AddRef();
    return static_cast<RefCount*>(static_cast<AsyncOp*>(anOp.get()));
}
inline long Virt_socketop_continue(void* inOp)
{
    return static_cast<SocketOp*>(static_cast<AsyncOp*>(static_cast<RefCount*>(inOp)))->Continue();
}
#define EE_WON_DRV_FN(fn) fn
inline long CoreUdpCheck(void* inOp,const uint8_t* inData,size_t inLength,bool* outThrew)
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
// the core table's look-up of a C++ object's Rust object by class (the game's is Rust's, objreg.rs, since R6 WON
// lobby and network round 45; the drivers' own classes enter nothing there)
// a C++ object's Rust object of the kind (NULL when it is not of the kind's class)
inline void* CoreObjectOf(void* inObject,EeWonCoreObject inKind)
{
    RefCount* r=static_cast<RefCount*>(inObject);
    if (*reinterpret_cast<void**>(r)==NULL) return NULL; // a Rust-made RefCount (a completion, a GUI text or event)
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
#include EE_WON_DRV(Routing_CoreObjectOf) // the drivers' classes
#undef EE_WON_CORE_OF
    default: break;
    }
    return NULL;
}
