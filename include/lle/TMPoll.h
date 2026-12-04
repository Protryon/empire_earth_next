// C:\EEX\Low-Level Engine\Time Manager\TMPoll.h (RECONSTRUCTION). Whole in Rust (ee_base time).
#ifndef LLE_TMPOLL_H
#define LLE_TMPOLL_H

#include "rust/base/records.h"
#include "rust/base/time.h"

class LLE_API TMPoll {
public:
    TMPoll(unsigned long inTimeDelay, unsigned long inTimeUnit, bool inStart)
    {
        ee_time_poll_init(&this->mState, (uint32_t)inTimeDelay, (uint32_t)inTimeUnit, inStart);
    }
    ~TMPoll() {}
    bool GetIsRunning() const { return ee_time_poll_is_running(&this->mState); }
    void Start() { ee_time_poll_start(&this->mState); }
    void Stop() { ee_time_poll_stop(&this->mState); }
    void Pause() { ee_time_poll_pause(&this->mState); }
    void Resume() { ee_time_poll_resume(&this->mState); }
    unsigned long Poll() { return ee_time_poll_poll(&this->mState); }
    EeTimePoll mState;
};

#endif
