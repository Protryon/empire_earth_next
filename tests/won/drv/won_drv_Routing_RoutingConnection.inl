// RoutingConnection's members only the drivers use (R6 WON lobby and network round 45): included in its class
// body when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
// the virtual hooks the drivers' subclasses override, cut from ee/wonapi/WONRouting.h in R6 WON lobby and network
// round 45: the game's classes override none, and its tables run them as a Rust match over the classes
// (ee_won_net virt.rs); the drivers' tables call these (won_drv_Routing_hooks.inl)
    virtual void CloseHook() { ee_won_routeconn_close_hook(this->mRoute); } // 2bcb20: the ops killed, the list emptied
    virtual void KillHook() { ee_won_routeconn_kill_hook(this->mRoute); } // 2bcbb0: the completions dropped
    // 2bc850: the message to the first pending or unsolicited op that takes it
    virtual void MsgCallback(const ByteBuffer* inData)
    { ee_won_routeconn_msg_callback(this->mRoute, reinterpret_cast<const uint8_t*>(inData->data()), inData->length()); }
    // 2bc6c0: a new derived-server op (RoutingOp_DerivedServerOp; the original's mAllDerivedOpsAreUnsolicited, +0xc4,
    // was never cleared: every derived message is unsolicited), NULL for none
    virtual SmartPtr<RoutingOp> GetUnsolicitedDerivedOp(unsigned char) { return new RoutingOp(this, 60); }
    virtual void RoutingOpCompleteHook(RoutingOp*) {} //inline RoutingOpCompleteHook (WON SDK), shared 30a800 ret4
