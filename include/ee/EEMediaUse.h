// EEMediaUse.h
#ifndef EE_EEMEDIAUSE_H
#define EE_EEMEDIAUSE_H
#include <type_traits>

#include "rust/data/media.h"

template <class F> EeDataMediaStep EEMediaStep(F& inStep)
{
    return {&inStep, [](void* inContext) -> long {
        F& theStep = *static_cast<F*>(inContext);
        if constexpr (std::is_void_v<decltype(theStep())>) {
            theStep();
            return 0;
        } else
            return (long)theStep();
    }};
}

inline EeDataMediaLock EEMediaLock(TSCriticalSection* inLock)
{
    return {inLock, [](void* inLock) { static_cast<TSCriticalSection*>(inLock)->Enter(); },
            [](void* inLock) { static_cast<TSCriticalSection*>(inLock)->Leave(); }, [] { PlatSleep(1); }};
}

template <class L, class A>
long EEMediaAcquire(EeDataMediaUse* ioUse, TSCriticalSection* inLock, L inLoad, A inAfter, bool inResetOnFailure = false)
{
    EeDataMediaLock theLock = EEMediaLock(inLock);
    EeDataMediaStep theLoad = EEMediaStep(inLoad);
    EeDataMediaStep theAfter = EEMediaStep(inAfter);
    return ee_data_media_acquire(ioUse, &theLock, &theLoad, &theAfter, inResetOnFailure);
}

template <class L> long EEMediaAcquire(EeDataMediaUse* ioUse, TSCriticalSection* inLock, L inLoad)
{
    return EEMediaAcquire(ioUse, inLock, inLoad, [] {});
}

template <class U> void EEMediaRelease(EeDataMediaUse* ioUse, TSCriticalSection* inLock, U inUnload)
{
    auto theUnload = [&]() -> bool {
        if constexpr (std::is_void_v<decltype(inUnload())>) {
            inUnload();
            return true;
        } else
            return inUnload();
    };
    EeDataMediaLock theLock = EEMediaLock(inLock);
    EeDataMediaStep theStep = EEMediaStep(theUnload);
    ee_data_media_release(ioUse, &theLock, &theStep);
}
#endif
