// QueueSocket's members only the drivers use, cut from ee/wonapi/WONRouting.h (R6 WON round 38): included in its
// class body when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
void StartCloseTimer(long inTimeout) { ee_won_queuesocket_start_close_timer(this->mQueue, inTimeout); }
void CancelCloseTimer() { ee_won_queuesocket_cancel_close_timer(this->mQueue); }
void SetQueueCompletion(CompletionBase<AsyncOpPtr>* inCompletion)
{ ee_won_queuesocket_set_queue_completion(this->mQueue, inCompletion); }
void QueueOpFast(SocketOp* inOp, DWORD inTimeout=0xffffffff)
{ ee_won_queuesocket_queue_op_fast(this->mQueue, static_cast<AsyncOp*>(inOp), static_cast<uint32_t>(inTimeout)); }
// the virtual hooks the drivers' subclasses override, cut from ee/wonapi/WONRouting.h in R6 WON lobby and network
// round 45: the game's classes override none, and its tables run them as a Rust match over the classes
// (ee_won_net virt.rs); the drivers' tables call these (won_drv_Routing_hooks.inl)
    // the queue's state is the open, close and kill hooks' (the queued-close flag; the ops killed; the completions)
    virtual void OpenHook() { ee_won_queuesocket_open_hook(this->mQueue); }
    virtual void CloseHook() { ee_won_queuesocket_close_hook(this->mQueue); }
    virtual void KillHook() { ee_won_queuesocket_kill_hook(this->mQueue); }
