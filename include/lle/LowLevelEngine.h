#ifndef LLE_LOWLEVELENGINE_H
#define LLE_LOWLEVELENGINE_H
#include <stdint.h>
#include <vector>
#include "lle/LowLevelEngineCore.h"
#include "lle/UString.h"
#include "lle/UWideString.h"
#include "rust/base/random.h"
#include "platform/PlatThread.h"
#include "rust/base/ts.h"
class LLE_API ESChecksum {
public:
    ESChecksum(bool v = true) : mRust(ee_error_checksum_new(v)) {}
    ESChecksum(const ESChecksum& o) : mRust(ee_error_checksum_clone(o.mRust)) {}
    ESChecksum& operator=(const ESChecksum& o) { ee_error_checksum_assign(mRust, o.mRust); return *this; }
    ~ESChecksum() { ee_error_checksum_free(mRust); }
    void AddChecksum(const UString& d, unsigned long c) { ee_error_checksum_add(mRust, d, c); }
    void AddChecksum(unsigned long c) { ee_error_checksum_add_value(mRust, c); }
    bool Compare(const ESChecksum& o, std::vector<UString>& e) const { return ee_error_checksum_compare(mRust, o.mRust, [](void* l, const char* t) { static_cast<std::vector<UString>*>(l)->push_back(UString(t)); }, &e); }
    EeErrorChecksum* GetRust() const { return mRust; }
    bool GetIsVerboseMode() const { return ee_error_checksum_verbose(mRust); }
    unsigned long GetTotalChecksum() const { return ee_error_checksum_total(mRust); }
    EeErrorChecksum* mRust;
};
inline void UWideString::GetChecksum(ESChecksum& c) { ee_error_checksum_add_wide(c.GetRust(), this->mState); }
class LLE_API URandom {
public:
    URandom(unsigned long s = 0) : mSeed(s == 0 ? 1 : (uint32_t)s), mMultiplier(0x343fd), mModulus(0x80000000), mIncrement(0x269ec3) {}
    float Generate() { return ee_urandom_generate(reinterpret_cast<EeURandom*>(this)); }
    float Generate(float lo, float hi) { return Generate() * (hi - lo) + lo; }
    uint32_t mSeed, mMultiplier, mModulus, mIncrement;
};
static_assert(sizeof(URandom) == 16, "URandom: four 32-bit words");
class LLE_API URandomIntegers : public URandom {
public:
    URandomIntegers() {}
    long Generate(long lo, long hi) { return ee_urandom_generate_int(reinterpret_cast<EeURandom*>(this), lo, hi); }
};
#include "lle/GE2DPoint.h"
#include "lle/GE3DPoint.h"
#include "lle/GE3DLine.h"
#include "lle/GERectangle.h"
#include "lle/GETransformation.h"
const unsigned long kTSWaitInfinite = PLAT_WAIT_INFINITE;
enum TSWaitResult { kTSWaitTimeout = PLAT_WAIT_TIMEOUT, kTSWaitFailed = PLAT_WAIT_FAILED };
class LLE_API TSCriticalSection : URustView {
public:
    void Enter() { ee_ts_section_enter(reinterpret_cast<const EeTsSection*>(this)); }
    void Leave() { ee_ts_section_leave(reinterpret_cast<const EeTsSection*>(this)); }
};
class LLE_API TSEvent : URustView {
public:
    long Set() { return ee_ts_event_set(reinterpret_cast<const EeTsEvent*>(this)); }
    long Clear() { return ee_ts_event_clear(reinterpret_cast<const EeTsEvent*>(this)); }
    long Wait(unsigned long t) { return ee_ts_event_wait(reinterpret_cast<const EeTsEvent*>(this), (uint32_t)t); }
};
#ifdef Yield
#undef Yield
#endif
class LLE_API TSThread : URustView {
public:
    long Post(unsigned long m, void* p1, void* p2, bool q) { return ee_ts_thread_post(reinterpret_cast<const EeTsThread*>(this), m, p1, p2, q); }
    void SetName(const char* n) { ee_ts_thread_set_name(reinterpret_cast<const EeTsThread*>(this), n); }
};
class LLE_API TSScheduler {
public:
    static long CreateCriticalSection(TSCriticalSection*& s) { s = reinterpret_cast<TSCriticalSection*>(ee_ts_section_new()); return kErrorOK; }
    static void DestroyCriticalSection(TSCriticalSection* s) { ee_ts_section_free(reinterpret_cast<EeTsSection*>(s)); }
    static void DestroyReadWriteLock(TSReadWriteLock* l) { ee_ts_lock_free(reinterpret_cast<EeTsLock*>(l)); }
    static long CreateThread(TSThread*& t, unsigned long (*f)(void*), void* p, unsigned long st = 0, bool su = false)
        { return ee_ts_thread_new(reinterpret_cast<EeTsThread**>(&t), f, p, (uint32_t)st, su); }
};
#include "lle/UReferenceCounter.h"
#include "lle/FSFile.h"
#include "lle/FSFileSpec.h"
#ifndef LOWLEVELENGINE_EXPORTS
#include "lle/SESoundManager.h"
#endif
#endif
