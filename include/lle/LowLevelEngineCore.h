// The non-class part of the engine API (LLE_API, ES/TM/U/UM free functions, startup paths).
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
#include <math.h>
#if defined(_M_X64) || defined(__x86_64__)
#include <xmmintrin.h>
#endif
#include <stdint.h>
#include <vector>
#include "platform/Platform.h"
#include <stdarg.h>
#include <stdio.h>
#include "rust/base/error.h"
#include "rust/base/time.h"
#include "rust/base/util.h"
#include "rust/base/math.h"
enum { keseOK = kErrorOK };
#include "lle/LLEForward.h"
#include "rust/base/ustring.h"
inline UString& gStartupVolume = *reinterpret_cast<UString*>(ee_ustring_startup_path(false));
inline UString& gStartupDirectory = *reinterpret_cast<UString*>(ee_ustring_startup_path(true));
inline void ESVerify(const char* inFile, unsigned long inLine, const char* inExpression) { ee_error_verify(inFile, inLine, inExpression); }
inline uint32_t UFloatBits(float inValue) { return __builtin_bit_cast(uint32_t, inValue); }
inline float UBitsFloat(intptr_t inBits) { return __builtin_bit_cast(float, (uint32_t)inBits); }
#if defined(__clang__)
#define LLE_PRINTF_TEMPLATE(f, a) __attribute__((format(printf, f, a)))
#else
#define LLE_PRINTF_TEMPLATE(f, a)
#endif
template <class S>
inline long UFormat(S* inState, char* (*inBuffer)(S*, unsigned long), void (*inEnd)(S*, char*, unsigned long),
                    const char* inFormat, ...)
{
    va_list theArguments, theCopy;
    va_start(theArguments, inFormat);
    va_copy(theCopy, theArguments);
    int theNeeded = vsnprintf(NULL, 0, inFormat, theCopy);
    va_end(theCopy);
    unsigned long theSize = theNeeded < 0 ? 0 : (unsigned long)theNeeded + 1;
    char* theBuffer = inBuffer(inState, theSize);
    long theResult = vsprintf(theBuffer, inFormat, theArguments);
    va_end(theArguments);
    inEnd(inState, theBuffer, theSize);
    return theResult;
}
inline void ESDebugEnd(void*, char* inText, unsigned long inSize) { ee_error_debug_end(inText, inSize, &gStartupVolume, &gStartupDirectory); }
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wgcc-compat"
template <class... A> LLE_PRINTF_TEMPLATE(1, 2) inline void ESDebugOut(const char* inFormat, A... inArguments)
    { UFormat<void>(NULL, ee_error_debug_buffer, ESDebugEnd, inFormat, inArguments...); }
#pragma clang diagnostic pop
#define ESVERIFY(expr) if (!(expr)) ESVerify(__FILE__, __LINE__, #expr)
#define ESVERIFY_AT(expr, line) if (!(expr)) ESVerify(__FILE__, line, #expr)
inline unsigned long TMGetTime() { return ee_time_get(); }
inline long URegisterShutdown(void (*inFunction)(bool)) { return ee_util_register_shutdown(inFunction); }
inline long UMRint(float inValue)
{
#if defined(_M_X64) || defined(__x86_64__)
    if (inValue > -1073741824.0f && inValue < 1073741824.0f)
        return (long)_mm_cvtss_si32(_mm_set_ss(inValue));
#endif
    return lrintf(inValue);
}
inline long UMFloor(float inValue)
{
    long theResult = (long)UMRint(inValue);
    if (theResult > inValue)
        theResult--;
    return theResult;
}
#endif
