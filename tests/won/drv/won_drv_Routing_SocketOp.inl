// SocketOp's members only the drivers use, cut from ee/wonapi/WONRouting.h (R6 WON round 39): included in its
// class body when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
bool IsInSocketThread() const { return ee_won_socketop_in_socket_thread(this->mSockOp); }
// cut from ee/wonapi/WONRouting.h in R6 WON lobby and network round 41 (no game user left)
void SetSocket(AsyncSocket* theSocket) { ee_won_socketop_set_socket(this->mSockOp,theSocket); }
// an op on the socket (a reference held): no socket thread, no waits, the event indices -1; queued when run async
// (the WON SDK's mRunAsyncImmediatelyDef, 565f08, was never set)
SocketOp(AsyncSocket* inSocket) : mSockOp(ee_won_socketop_new(static_cast<void*>(this),WonCore())) { this->SetSocket(inSocket); }
void SetWaitForEvent(int i,bool inFlag) { ee_won_socketop_set_wait_for_event(this->mSockOp,i,inFlag); }
ByteBufferPtr GetMsg() const
{ return static_cast<const ByteBuffer*>(static_cast<RefCount*>(ee_won_socketop_message(this->mSockOp))); }
IPAddr GetAddr() const { return IPAddr::FromValue(ee_won_socketop_address(this->mSockOp)); }
// cut from ee/wonapi/WONRouting.h in R6 WON lobby and network round 41 (the game's transfer reads it in Rust)
unsigned long GetBytesRead() const { return ee_won_socketop_bytes_read(this->mSockOp); }
// the virtual hooks the drivers' subclasses override, cut from ee/wonapi/WONRouting.h in R6 WON lobby and network
// round 45: the game's classes override none, and its tables run them as a Rust match over the classes
// (ee_won_net virt.rs); the drivers' tables call these (won_drv_Routing_hooks.inl)
    // +0x04 0x2b6070: started (finished InvalidSocket first without a socket); a pending start goes to the socket
    // thread (async) or is continued and finished (blocking), any other result finishes it
    virtual void RunHook() { ee_won_socketop_run_hook(this->mSockOp); }
    // +0x08 0x2b60c0: out of the socket thread if it was handed there, a receive's target file closed (sockops.rs)
    virtual void CleanupHook() { ee_won_socketop_cleanup(this->mSockOp, static_cast<void*>(this), this->GetStatus()); }
    //: +0x0c starts the operation, +0x10 continues it: the kind's (SendFileOp 0x2915d2 / 0x291613 its own)
    virtual WONStatus Start() { return ee_won_socketop_start(this->mSockOp,this->GetTiming()); }
    virtual WONStatus Continue() { return ee_won_socketop_continue(this->mSockOp,this->GetTiming()); }
    // +0x14: a fresh op of the kind on the same socket, none for the others (provisional name)
    virtual AsyncOp* Duplicate()
    { return static_cast<AsyncOp*>(static_cast<RefCount*>(ee_won_socketop_duplicate(this->mSockOp))); }
