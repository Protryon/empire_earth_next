#ifndef LLE_TMPOLL_H
#define LLE_TMPOLL_H
#include "rust/base/records.h"
#include "rust/base/time.h"
class LLE_API TMPoll {
public:
    TMPoll(unsigned long d, unsigned long u, bool s) { ee_time_poll_init(&mState, (uint32_t)d, (uint32_t)u, s); }
    bool GetIsRunning() const { return ee_time_poll_is_running(&mState); }
    void Start() { ee_time_poll_start(&mState); }
    void Stop() { ee_time_poll_stop(&mState); }
    void Resume() { ee_time_poll_resume(&mState); }
    unsigned long Poll() { return ee_time_poll_poll(&mState); }
    EeTimePoll mState;
};
#endif
