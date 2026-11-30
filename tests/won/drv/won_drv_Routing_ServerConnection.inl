// ServerConnection's members only the drivers use, cut from ee/wonapi/WONRouting.h (R6 WON round 38): included in its
// class body when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
// the connect's result; on success the messages and the keep-alive start (2ab1f0, virtual in the SDK; nothing
// overrides it)
void ConnectCallback(AsyncOp* inOp) { ee_won_servconn_connect_callback(this->mConn,static_cast<RefCount*>(inOp)); }
// the socket closed, a blocking connect, then the connect callback's report; its status
WONStatus ConnectBlock(const IPAddr& theAddr,DWORD theTimeout=0xffffffff)
{ return ee_won_servconn_connect_block(this->mConn,static_cast<const void*>(&theAddr),theTimeout); }
void SetKeepAlivePeriod(DWORD theSeconds) { ee_won_servconn_set_keep_alive_period(this->mConn,theSeconds); }
// cut from ee/wonapi/WONRouting.h in R6 WON lobby and network round 41 (the game's are wonnet.rs's, over cppnet)
void SetAuth(AuthContext* inContext, AuthType inType)
{ ee_won_servconn_set_auth(this->mConn,reinterpret_cast<RefCount*>(inContext),inType); }
// the socket closed and an authenticated connect started; the peer authentication op (2abc40, borrowed)
AsyncOp* ConnectAsync(const IPAddr& address, unsigned long timeout)
{
    return static_cast<AsyncOp*>(static_cast<RefCount*>(
        ee_won_servconn_connect_async(this->mConn,static_cast<const void*>(&address),(long)timeout)));
}
// the virtual hooks the drivers' subclasses override, cut from ee/wonapi/WONRouting.h in R6 WON lobby and network
// round 45: the game's classes override none, and its tables run them as a Rust match over the classes
// (ee_won_net virt.rs); the drivers' tables call these (won_drv_Routing_hooks.inl)
    // the keep-alive timer and a pending connect stopped, the message callback dropped, the socket closed (2abe70)
    virtual void CloseHook() { ee_won_servconn_close_hook(this->mConn); }
    // the socket killed, the connect completion and auth context dropped (2abf50)
    virtual void KillHook() { ee_won_servconn_kill_hook(this->mConn); }
    virtual void MsgCallback(const ByteBuffer*) {} //MsgCallback2fa500,ret4
