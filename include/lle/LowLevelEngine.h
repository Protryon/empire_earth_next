#ifndef LLE_LOWLEVELENGINE_H
#define LLE_LOWLEVELENGINE_H
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <vector>
#include "platform/Platform.h"
#include "platform/PlatThread.h"
#include "rust/base/error.h"
#include "rust/base/lle_enums.h"
#include "rust/base/math.h"
#include "rust/base/random.h"
#include "rust/base/records.h"
#include "rust/base/time.h"
#include "rust/base/ts.h"
#include "rust/base/ustring.h"
#include "rust/base/util.h"
#if defined(LOWLEVELENGINE_EXPORTS)
#define LLE_API __declspec(dllexport)
#elif defined(EE_STATIC)
#define LLE_API
#else
#define LLE_API __declspec(dllimport)
#endif
enum { keseOK = kErrorOK };
#include "lle/LLEForward.h"
inline UString& gStartupVolume = *reinterpret_cast<UString*>(ee_ustring_startup_path(false));
inline UString& gStartupDirectory = *reinterpret_cast<UString*>(ee_ustring_startup_path(true));
inline void ESVerify(const char* f, unsigned long l, const char* e) { ee_error_verify(f, l, e); }
inline uint32_t UFloatBits(float v) { return __builtin_bit_cast(uint32_t, v); }
#if defined(__clang__)
#define LLE_PRINTF_TEMPLATE(f, a) __attribute__((format(printf, f, a)))
#else
#define LLE_PRINTF_TEMPLATE(f, a)
#endif
template <class S>
inline long UFormat(S* st, char* (*buf)(S*, unsigned long), void (*end)(S*, char*, unsigned long), const char* fmt, ...)
{
    va_list a, c; va_start(a, fmt); va_copy(c, a);
    int n = vsnprintf(NULL, 0, fmt, c); va_end(c);
    unsigned long sz = n < 0 ? 0 : (unsigned long)n + 1;
    char* b = buf(st, sz); long r = vsprintf(b, fmt, a); va_end(a);
    end(st, b, sz); return r;
}
#define ESVERIFY(expr) if (!(expr)) ESVerify(__FILE__, __LINE__, #expr)
#define ESVERIFY_AT(expr, line) if (!(expr)) ESVerify(__FILE__, line, #expr)
inline unsigned long TMGetTime() { return ee_time_get(); }
inline long URegisterShutdown(void (*f)(bool)) { return ee_util_register_shutdown(f); }
#include "lle/UString.h"
#include "lle/UWideString.h"
class LLE_API ESChecksum {
public:
    ESChecksum(bool v = true) : mRust(ee_error_checksum_new(v)) {}
    ESChecksum(const ESChecksum& o) : mRust(ee_error_checksum_clone(o.mRust)) {}
    ESChecksum& operator=(const ESChecksum& o) { ee_error_checksum_assign(mRust, o.mRust); return *this; }
    ~ESChecksum() { ee_error_checksum_free(mRust); }
    void AddChecksum(const UString& d, unsigned long c) { ee_error_checksum_add(mRust, d, c); }
    void AddChecksum(unsigned long c) { ee_error_checksum_add_value(mRust, c); }
    EeErrorChecksum* GetRust() const { return mRust; }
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
#include "lle/GE2DPoint.h"
#include "lle/GE3DPoint.h"
#include "lle/GERectangle.h"
class GE3DLine : public EeGe3DLine {
public:
    GE3DLine() : EeGe3DLine{{0.0f, 0.0f, 0.0f}, {1.0f, 0.0f, 0.0f}} {}
    GE3DLine(const GE3DPoint& a, const GE3DPoint& b) : EeGe3DLine{a, {b.mX - a.mX, b.mY - a.mY, b.mZ - a.mZ}} {}
    GE3DLine(const GE3DPoint& a, const GEVector& d) : EeGe3DLine{a, d} {}
    void Define(const GE3DPoint& a, const GE3DPoint& b) { *this = GE3DLine(a, b); }
};
struct GE3DPlane : EeGe3DPlane { GE3DPlane() : EeGe3DPlane{{0.0f, 0.0f, 0.0f}, {0.0f, 0.0f, 1.0f}} {} };
class GEOrientation : public EeGeOrientation { public: GEOrientation() : EeGeOrientation{0.0f, 0.0f, 0.0f} {} };
class GETransformation : public EeGeTransformation {
public:
    GETransformation() { ee_ge_t_identity(GERust(*this)); }
    GETransformation(bool) {}
    void Apply(const GE2DPoint& p, GE2DPoint& o) const
        { o.mX = p.GetY() * mMatrix[0][1] + p.GetX() * mMatrix[0][0] + mMatrix[0][3]; o.mY = p.GetX() * mMatrix[1][0] + p.GetY() * mMatrix[1][1] + mMatrix[1][3]; }
    float GetX() const { return mMatrix[0][3]; }
    float GetY() const { return mMatrix[1][3]; }
    float GetZ() const { return mMatrix[2][3]; }
    void SetPosition(const GE3DPoint& p) { SetPosition(p.GetX(), p.GetY(), p.GetZ()); }
    void SetPosition(float x, float y, float z) { mMatrix[0][3] = x; mMatrix[1][3] = y; mMatrix[2][3] = z; }
};
inline GE3DPoint::GE3DPoint(const GETransformation& t) : EeGe3DPoint{t.GetX(), t.GetY(), t.GetZ()} {}
const unsigned long kTSWaitInfinite = PLAT_WAIT_INFINITE;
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
};
class LLE_API TSScheduler {
public:
    static long CreateCriticalSection(TSCriticalSection*& s) { s = reinterpret_cast<TSCriticalSection*>(ee_ts_section_new()); return kErrorOK; }
    static void DestroyCriticalSection(TSCriticalSection* s) { ee_ts_section_free(reinterpret_cast<EeTsSection*>(s)); }
    static void DestroyReadWriteLock(TSReadWriteLock* l) { ee_ts_lock_free(reinterpret_cast<EeTsLock*>(l)); }
};
#include "lle/UReferenceCounter.h"
#include "lle/FSFile.h"
#include "lle/FSFileSpec.h"
#ifndef LOWLEVELENGINE_EXPORTS
#include "lle/SESoundManager.h"
#endif
#endif
