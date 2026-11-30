// UDPManagerRecvOp's members only the drivers use, cut from ee/wonapi/WONRouting.h (R6 WON round 38): included in its
// class body when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
bool HasVerifier() { return ee_won_udprecvop_verifier(this->mUdp) != NULL; }
void SetFromAddr(const IPAddr& theAddr) { ee_won_udprecvop_set_address(this->mUdp, theAddr.GetValue()); }
UDPManager* GetUDPManager() const { return static_cast<UDPManager*>(static_cast<RefCount*>(ee_won_udprecvop_manager(this->mUdp))); }
// (R6 WON round 39)
void SetUDPManager(UDPManager* theManager) { ee_won_udprecvop_set_manager(this->mUdp, static_cast<RefCount*>(theManager)); }
void SetSocket(QueueSocket* theSocket) { ee_won_udprecvop_set_socket(this->mUdp, static_cast<RefCount*>(theSocket)); }
void SetMessageVerifier(WONStatus (*inVerifier)(ReadBuffer&, void*), void* inContext)
{ ee_won_udprecvop_set_verifier(this->mUdp, reinterpret_cast<void*>(inVerifier), inContext); }
// cut from ee/wonapi/WONRouting.h in R6 WON lobby and network round 41 (no game user left)
const ByteBuffer* GetMsg() const
{ return static_cast<const ByteBuffer*>(static_cast<RefCount*>(ee_won_udprecvop_msg(this->mUdp))); }
// the virtual hooks the drivers' subclasses override, cut from ee/wonapi/WONRouting.h in R6 WON lobby and network
// round 45: the game's classes override none, and its tables run them as a Rust match over the classes
// (ee_won_net virt.rs); the drivers' tables call these (won_drv_Routing_hooks.inl)
    virtual void RunHook() { ee_won_udprecvop_run(this->mUdp); }
    virtual void CleanupHook() { ee_won_udprecvop_cleanup(this->mUdp); }
// the datagram check only the drivers' subclasses override (R6 WON lobby and network round 45: the game's has none)
    typedef WONStatus (*MessageVerifier)(ReadBuffer&, void*);
    // whether a datagram answers this op (WS_None = no): the check, or any without one
    virtual WONStatus CheckMessage(ReadBuffer& inMessage) //2b6c10, new slot 0c
    {
        MessageVerifier aVerifier = reinterpret_cast<MessageVerifier>(ee_won_udprecvop_verifier(this->mUdp));
        return aVerifier ? aVerifier(inMessage, ee_won_udprecvop_verifier_context(this->mUdp)) : 0;
    }
