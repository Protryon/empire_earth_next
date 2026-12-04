// C:\EEX\Low-Level Engine\Thread System\TSScheduler.h (RECONSTRUCTION). Whole in Rust (ee_base ts).
#ifndef LLE_TSSCHEDULER_H
#define LLE_TSSCHEDULER_H

#include "lle/TSCriticalSection.h"
#include "lle/LLEForward.h"
#include "platform/PlatThread.h"
#include "rust/base/ts.h"

const unsigned long kTSWaitInfinite = PLAT_WAIT_INFINITE;
enum TSWaitResult {
    kTSWaitTimeout = PLAT_WAIT_TIMEOUT,
    kTSWaitFailed = PLAT_WAIT_FAILED,
};

class LLE_API TSEvent : URustView {
public:
    long Set() { return ee_ts_event_set(this->Rust()); }
    long Clear() { return ee_ts_event_clear(this->Rust()); }
    long Wait(unsigned long inTimeout) { return ee_ts_event_wait(this->Rust(), (uint32_t)inTimeout); }
    const EeTsEvent* Rust() const { return reinterpret_cast<const EeTsEvent*>(this); }
};

#ifdef Yield
#undef Yield
#endif

class LLE_API TSThread : URustView {
public:
    long Post(unsigned long inMessage, void* inParameter1, void* inParameter2, bool inQueue)
    {
        return ee_ts_thread_post(this->Rust(), inMessage, inParameter1, inParameter2, inQueue);
    }
    void SetName(const char* inName) { ee_ts_thread_set_name(this->Rust(), inName); }
    const EeTsThread* Rust() const { return reinterpret_cast<const EeTsThread*>(this); }
};

class LLE_API TSScheduler {
public:
    static long CreateCriticalSection(TSCriticalSection*& outSection)
    {
        outSection = reinterpret_cast<TSCriticalSection*>(ee_ts_section_new());
        return kErrorOK;
    }
    static void DestroyCriticalSection(TSCriticalSection* inSection) { ee_ts_section_free(reinterpret_cast<EeTsSection*>(inSection)); }
    static void DestroyReadWriteLock(TSReadWriteLock* inLock) { ee_ts_lock_free(reinterpret_cast<EeTsLock*>(inLock)); }
    static long CreateEvent(TSEvent*& outEvent, bool inManualReset = true) { return ee_ts_event_new(reinterpret_cast<EeTsEvent**>(&outEvent), inManualReset); }
    static long CreateThread(TSThread*& outThread, unsigned long (*inFunction)(void*), void* inParameter,
                             unsigned long inStackSize = 0, bool inSuspended = false)
    {
        return ee_ts_thread_new(reinterpret_cast<EeTsThread**>(&outThread), inFunction, inParameter,
                                (uint32_t)inStackSize, inSuspended);
    }
    static TSThread* GetCurrentThread() { return reinterpret_cast<TSThread*>(ee_ts_thread_current()); }
};

#endif
