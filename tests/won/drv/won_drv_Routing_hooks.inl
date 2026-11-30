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
