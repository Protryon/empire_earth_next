// Low-Level Engine umbrella header.
#ifndef LLE_LOWLEVELENGINE_H
#define LLE_LOWLEVELENGINE_H
#include "lle/LowLevelEngineCore.h"
#include "lle/UString.h"
#include "lle/UWideString.h"
#include <stdint.h>
#include <vector>
class LLE_API ESChecksum {
public:
    ESChecksum(bool inVerbose = true) : mRust(ee_error_checksum_new(inVerbose)) {}
    ESChecksum(const ESChecksum& inOther) : mRust(ee_error_checksum_clone(inOther.mRust)) {}
    ESChecksum& operator=(const ESChecksum& inOther) { ee_error_checksum_assign(this->mRust, inOther.mRust); return *this; }
    ~ESChecksum() { ee_error_checksum_free(this->mRust); }
    void AddChecksum(const UString& inDescription, unsigned long inChecksum) { ee_error_checksum_add(this->mRust, inDescription, inChecksum); }
    void AddChecksum(unsigned long inChecksum) { ee_error_checksum_add_value(this->mRust, inChecksum); }
    bool Compare(const ESChecksum& inOther, std::vector<UString>& outErrors) const
        { return ee_error_checksum_compare(this->mRust, inOther.mRust, PushText, &outErrors); }
    EeErrorChecksum* GetRust() const { return this->mRust; }
    bool GetIsVerboseMode() const { return ee_error_checksum_verbose(this->mRust); }
    unsigned long GetTotalChecksum() const { return ee_error_checksum_total(this->mRust); }
    static void PushText(void* inErrors, const char* inText) { static_cast<std::vector<UString>*>(inErrors)->push_back(UString(inText)); }
    EeErrorChecksum* mRust;
};
inline void UWideString::GetChecksum(ESChecksum& ioChecksum) { ee_error_checksum_add_wide(ioChecksum.GetRust(), this->mState); }
#include "rust/base/random.h"
class LLE_API URandom {
public:
    URandom(unsigned long inSeed = 0)
        : mSeed(inSeed == 0 ? 1 : (uint32_t)inSeed), mMultiplier(0x343fd), mModulus(0x80000000), mIncrement(0x269ec3) {}
    float Generate() { return ee_urandom_generate(reinterpret_cast<EeURandom*>(this)); }
    float Generate(float inMinimum, float inMaximum) { return this->Generate() * (inMaximum - inMinimum) + inMinimum; }
    uint32_t mSeed, mMultiplier, mModulus, mIncrement;
};
static_assert(sizeof(URandom) == 16, "URandom: four 32-bit words");
class LLE_API URandomIntegers : public URandom {
public:
    URandomIntegers() {}
    long Generate(long inMinimum, long inMaximum) { return ee_urandom_generate_int(reinterpret_cast<EeURandom*>(this), inMinimum, inMaximum); }
};
#include "lle/GE2DPoint.h"
#include "lle/GE3DPoint.h"
#include "lle/GE3DLine.h"
#include "lle/GERectangle.h"
#include "lle/GETransformation.h"
#include "platform/PlatThread.h"
#include "rust/base/ts.h"
const unsigned long kTSWaitInfinite = PLAT_WAIT_INFINITE;
enum TSWaitResult { kTSWaitTimeout = PLAT_WAIT_TIMEOUT, kTSWaitFailed = PLAT_WAIT_FAILED };
class LLE_API TSCriticalSection : URustView {
public:
    void Enter() { ee_ts_section_enter(this->Rust()); }
    void Leave() { ee_ts_section_leave(this->Rust()); }
    const EeTsSection* Rust() const { return reinterpret_cast<const EeTsSection*>(this); }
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
        { return ee_ts_thread_post(this->Rust(), inMessage, inParameter1, inParameter2, inQueue); }
    void SetName(const char* inName) { ee_ts_thread_set_name(this->Rust(), inName); }
    const EeTsThread* Rust() const { return reinterpret_cast<const EeTsThread*>(this); }
};
class LLE_API TSScheduler {
public:
    static long CreateCriticalSection(TSCriticalSection*& outSection) { outSection = reinterpret_cast<TSCriticalSection*>(ee_ts_section_new()); return kErrorOK; }
    static void DestroyCriticalSection(TSCriticalSection* inSection) { ee_ts_section_free(reinterpret_cast<EeTsSection*>(inSection)); }
    static void DestroyReadWriteLock(TSReadWriteLock* inLock) { ee_ts_lock_free(reinterpret_cast<EeTsLock*>(inLock)); }
    static long CreateThread(TSThread*& outThread, unsigned long (*inFunction)(void*), void* inParameter,
                             unsigned long inStackSize = 0, bool inSuspended = false)
        { return ee_ts_thread_new(reinterpret_cast<EeTsThread**>(&outThread), inFunction, inParameter, (uint32_t)inStackSize, inSuspended); }
};
#include "lle/UReferenceCounter.h"
#include "lle/FSFile.h"
#include "lle/FSFileSpec.h"
#include "lle/FSMemoryFile.h"
#ifndef LOWLEVELENGINE_EXPORTS
#include "lle/SESoundManager.h"
#endif
#endif
