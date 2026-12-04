#ifndef LLE_URESOURCEFILE_H
#define LLE_URESOURCEFILE_H
#include "lle/UWideString.h"
#include "rust/base/util.h"
class LLE_API UResourceFile {
public:
    UResourceFile(HINSTANCE m) : mModule(m), mLanguage(ee_util_resource_strings_language() ?: (unsigned short)ee_util_os_language()), mOwnsModule(false) {}
    long GetString(long id, UWideString& s) { return ee_util_resource_string_get((uint16_t)id, [](void* o, const char* t) { *static_cast<UWideString*>(o) = t; }, &s); }
    HINSTANCE mModule;
    unsigned short mLanguage;
    bool mOwnsModule;
};
#endif
