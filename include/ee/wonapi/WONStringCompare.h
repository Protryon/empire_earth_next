// WONAPI wide->narrow string helper for the game build (full header frozen in tests/won/drv/won_frozen_drv_WONStringCompare.h).
#ifndef EE_WONAPI_WONSTRINGCOMPARE_H
#define EE_WONAPI_WONSTRINGCOMPARE_H
#ifdef EE_WON_DRIVER
#include "won_frozen_drv_WONStringCompare.h"
#else
#include <string>
#include <wchar.h>
#include "rust/won_net/ffi.h"
namespace WONAPI {
inline void StringUtilByteSink(void* ioText, const uint8_t* inBytes, size_t inLength)
{ static_cast<std::string*>(ioText)->assign(reinterpret_cast<const char*>(inBytes), inLength); }
inline std::string WStringToString(const std::wstring& inText)
{
    std::string aResult;
    size_t n = wcslen(inText.c_str());
    if (n != 0) ee_won_utf8_from_wide(inText.c_str(), sizeof(wchar_t), n, StringUtilByteSink, &aResult);
    return aResult;
}
}
#endif
#endif
