// AsyncOpWithTracker as it was before R6 WON lobby and network round 36 folded it into RustServerOp (its only
// subclass in the game): an op that tracks sub-ops. The drivers' tracking ops derive from it; CallbackHook is
// AsyncOp's virtual now (the hook table calls it on any op).
#ifndef EE_TESTS_WON_TRACKER_ORIG_H
#define EE_TESTS_WON_TRACKER_ORIG_H
#include "ee/wonapi/WONRouting.h"
namespace WONAPI {
// AsyncOpTracker as it was in ee/wonapi/WONRouting.h until R6 WON round 52 (the game holds the Rust tracker
// itself, WonOpTracker): AsyncOpWithTracker's op tracker: a Rust object since round 13 (rust/crates/ee_won_net/src/opobj.rs EeWonOpTracker: the
// ops tracked by id, a reference each, in id order, the latest first among equal ids; an op tracked once; its lock).
// The original's two multimaps (AsyncOpTrackerMaps, AsyncOpTrackerEntry) are gone.
class AsyncOpTracker {
public:
    AsyncOpTracker() : mTracker(ee_won_op_tracker_new(AsyncOpHooks())) {}
    ~AsyncOpTracker() { ee_won_op_tracker_free(this->mTracker); }
    int GetNumTrack() { return static_cast<int>(ee_won_op_tracker_len(this->mTracker)); }
    bool IsEmpty() { return this->GetNumTrack()==0; }
    // the op tracked at inIndex in id order (NULL past the end)
    AsyncOp* GetTrackedOp(int inIndex)
    { return static_cast<AsyncOp*>(ee_won_op_tracker_at(this->mTracker,static_cast<size_t>(inIndex))); }
    // tracks an op under the id (refused when tracked already); returns the op (original 29fc80)
    AsyncOp* AddOp(AsyncOp* inOp, unsigned long inId)
    { return static_cast<AsyncOp*>(ee_won_op_tracker_add(this->mTracker,inOp,static_cast<uint32_t>(inId))); }
    bool RemoveOp(AsyncOp* inOp) { return ee_won_op_tracker_remove(this->mTracker,inOp); } // original29fe50
    void KillAll() { ee_won_op_tracker_kill_all(this->mTracker); } // each op killed, with completion (29ffa0)
    EeWonOpTracker* GetTrackerObject() const { return this->mTracker; }
private:
    AsyncOpTracker(const AsyncOpTracker&);
    AsyncOpTracker& operator=(const AsyncOpTracker&);
    EeWonOpTracker* mTracker;               // owned
};
class AsyncOpWithTracker : public AsyncOp {
public:
    AsyncOp* Track(AsyncOp* op,int param)
    {
        return static_cast<AsyncOp*>(ee_won_asyncop_track(this->GetOpObject(),this->mTracker.GetTrackerObject(),op,
                                                          op->GetOpObject(),param));
    }
    virtual void CleanupHook() { this->mTracker.KillAll(); } //slot08 2a0290
    virtual bool CallbackHook(AsyncOp*,int) { return false; } //slot0c 2accc0: ignores the sub-op
    AsyncOpTracker mTracker;                //44..78
};
}
#endif
