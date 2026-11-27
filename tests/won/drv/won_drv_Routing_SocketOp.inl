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
