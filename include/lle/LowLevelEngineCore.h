#ifndef LLE_LOWLEVELENGINECORE_H
#define LLE_LOWLEVELENGINECORE_H
#include "rust/base/lle_enums.h"
#if defined(LOWLEVELENGINE_EXPORTS)
#define LLE_API __declspec(dllexport)
#elif defined(EE_STATIC)
#define LLE_API
#else
#define LLE_API __declspec(dllimport)
#endif
#include <stdint.h>
#include <stdarg.h>
#include <stdio.h>
#include "platform/Platform.h"
#include "rust/base/error.h"
#include "rust/base/time.h"
#include "rust/base/util.h"
#include "rust/base/math.h"
enum { keseOK = kErrorOK };
#include "lle/LLEForward.h"
#include "rust/base/ustring.h"
inline UString& gStartupVolume = *reinterpret_cast<UString*>(ee_ustring_startup_path(false));
inline UString& gStartupDirectory = *reinterpret_cast<UString*>(ee_ustring_startup_path(true));
inline void ESVerify(const char* f, unsigned long l, const char* e) { ee_error_verify(f, l, e); }
inline uint32_t UFloatBits(float v) { return __builtin_bit_cast(uint32_t, v); }
inline float UBitsFloat(intptr_t b) { return __builtin_bit_cast(float, (uint32_t)b); }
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
inline void ESDebugEnd(void*, char* t, unsigned long s) { ee_error_debug_end(t, s, &gStartupVolume, &gStartupDirectory); }
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wgcc-compat"
template <class... A> LLE_PRINTF_TEMPLATE(1, 2) inline void ESDebugOut(const char* f, A... a)
    { UFormat<void>(NULL, ee_error_debug_buffer, ESDebugEnd, f, a...); }
#pragma clang diagnostic pop
#define ESVERIFY(expr) if (!(expr)) ESVerify(__FILE__, __LINE__, #expr)
#define ESVERIFY_AT(expr, line) if (!(expr)) ESVerify(__FILE__, line, #expr)
inline unsigned long TMGetTime() { return ee_time_get(); }
inline long URegisterShutdown(void (*f)(bool)) { return ee_util_register_shutdown(f); }
#endif
