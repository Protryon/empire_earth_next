// the functions only the drivers use, cut from ee/wonapi/WONRouting.h (R6 WON round 38): included in its
// class body when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
inline const char* GetBufferData(const ByteBufferPtr& inBuffer)
{
return inBuffer->data();
}
inline int HttpSessionNumOps(HTTPSession* inSession) { return ee_won_http_session_num_ops(HttpSessionOf(inSession)); }
// cut from ee/wonapi/WONRouting.h in R6 WON lobby and network round 41 (no game user left)
inline void HttpSessionAddOp(HTTPSession* inSession, RustServerOp* inOp)
{ ee_won_http_session_add_op(HttpSessionOf(inSession), static_cast<RefCount*>(static_cast<AsyncOp*>(inOp))); }
inline RustServerOp* NewDnsTestOp(const std::string& inHost) { return new RustServerOp(ee_won_dnstest_new(reinterpret_cast<const uint8_t*>(inHost.data()), inHost.size())); }
inline EeWonUserStatus* UserStatusOf(AsyncOp* inOp)
{ return static_cast<EeWonUserStatus*>(ee_won_udp_body_of(static_cast<RefCount*>(inOp), EE_WON_UDP_BODY_USER_STATUS)); }
inline void HttpSessionKillAll(HTTPSession* inSession) { ee_won_http_session_kill_all(HttpSessionOf(inSession)); }
// cut from ee/wonapi/WONRouting.h in R6 WON lobby and network round 41 (the game's transfer reads it in Rust): what a
// receive's progress completion gets (the original's RecvChunkOp) is a plain AsyncOp whose subject is the receiving
// op (ee_won opobj.rs, cppcore.rs n_progress); NULL for an op that is no progress chunk
inline SocketOp* RecvChunkOf(AsyncOp* inOp) { return static_cast<SocketOp*>(static_cast<AsyncOp*>(inOp->GetSubject())); }
