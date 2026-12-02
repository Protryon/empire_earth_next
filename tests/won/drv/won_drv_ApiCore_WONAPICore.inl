// WONAPICore's members only the drivers use, cut from ee/wonapi/WONAPICore.h (R6 WON round 38): included in its
// class body when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
static bool IsStarted() { return ee_won_api_is_started(); } //2f2d00
static void RemoveFromSocketThread(SocketOp* op) { ee_won_api_socket_op(static_cast<void*>(op),false); } //2f2f20
    static void QueueOp(AsyncOp* op) { ee_won_api_queue_op(static_cast<void*>(op)); } //2f2e60, SDK QueueInContainer
    static void RemoveTimerOp(AsyncOp* op) { ee_won_api_remove_timer_op(static_cast<void*>(op)); } //2f2ed0
    void Pump(unsigned long ms,int maxOps=0) { ee_won_api_pump(this->mCore,static_cast<uint32_t>(ms),maxOps); } //2f2d20
    static WONAPICore* GetInstance() { return static_cast<WONAPICore*>(ee_won_api_instance()); }
    static void AddTimerOp(AsyncOp* op,unsigned long t) //2f2ea0, SDK AddToTimerThread
    { ee_won_api_add_timer_op(static_cast<void*>(op),static_cast<uint32_t>(t)); }
