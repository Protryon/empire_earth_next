// RustServerOp's members only the drivers use, cut from ee/wonapi/WONRouting.h (R6 WON round 38): included in its
// class body when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
BlockingSocket* GetHttpSocket() const
{ return static_cast<BlockingSocket*>(static_cast<RefCount*>(ee_won_hostop_connected_socket(this->mRustOp, EE_WON_HTTPGET_SOCKET))); }
// ServerOp's members (ee_won hostbase.rs): the time limits (2ace20, 2acee0, as DWORDs), the socket and auth
// context (borrowed; the op holds a reference), the auth type, the length field, the client key
void SetMaxTimes(int inConnect, int inSend, int inRecv) { ee_won_hostop_set_max_times(this->mRustOp, inConnect, inSend, inRecv); }
AuthType GetAuthType() const { return (AuthType)ee_won_hostop_base_get(this->mRustOp, EE_WON_HOSTBASE_AUTH_TYPE); }
void SetAuthType(AuthType inType, AuthContext* inContext = NULL) { ee_won_hostop_set_auth(this->mRustOp, inType, static_cast<RefCount*>(inContext), false, NULL); }
void SetClientKeySize(unsigned char inSize, bool inUseClientKey) { ee_won_hostop_set_client_key(this->mRustOp, inSize, inUseClientKey); }
// cut from ee/wonapi/WONRouting.h in R6 WON lobby and network round 41 (no game user left)
static RustServerOp* NewPeerAuthServer(AuthContext* inContext, BlockingSocket* inSocket)
{ return new RustServerOp(ee_won_hostop_peerauth_server(), EeWonHostInit::PeerAuthServer, inContext, inSocket); }
// DetectFirewallOp(servers) (fwhost.rs): the public address is AddrOf(EE_WON_FWOP_PUBLIC_ADDR), port 0
static RustServerOp* NewFirewall(ServerContext* inContext)
{ return new RustServerOp(ee_won_hostop_firewall(), EeWonHostInit::Firewall, inContext); }
static RustServerOp* NewGroupListReq(const IPAddr& inAddr, unsigned char inFlags) { return NewRequest(ee_won_reqmake_group_list(inFlags), inAddr); }
static RustServerOp* NewHttpGet(const std::string& inHost, const std::string& inPath)
{ return new RustServerOp(ee_won_httpget_open(WonBytes(inHost), inHost.size(), WonBytes(inPath), inPath.size())); }
static RustServerOp* NewHttpGet(const std::string& inURL) { return new RustServerOp(ee_won_httpget_open_url(WonBytes(inURL), inURL.size())); }
static RustServerOp* NewHttpDocument(const std::string& inProduct, int inType)
{ return new RustServerOp(ee_won_httpdoc_new(inType, WonBytes(inProduct), inProduct.size(), NULL, 0)); }
// the virtual hooks the drivers' subclasses override, cut from ee/wonapi/WONRouting.h in R6 WON lobby and network
// round 45: the game's classes override none, and its tables run them as a Rust match over the classes
// (ee_won_net virt.rs); the drivers' tables call these (won_drv_Routing_hooks.inl)
    virtual void RunHook() { ee_won_hostop_run(this->mRustOp); }
    virtual void CleanupHook() { ee_won_hostop_cleanup(this->mRustOp); }
    virtual bool CallbackHook(AsyncOp* inOp, int inParam) { return ee_won_hostop_callback(this->mRustOp, inParam, inOp); }
