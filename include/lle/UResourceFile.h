// C:\EEX\Low-Level Engine\Utilities\UResourceFile.h (RECONSTRUCTION;
#ifndef LLE_URESOURCEFILE_H
#define LLE_URESOURCEFILE_H
#include "lle/UWideString.h"
#include "rust/base/util.h"
class LLE_API UResourceFile {
public:
    UResourceFile(HINSTANCE inModule) : mModule(inModule), mOwnsModule(false)
    {
        uint16_t theLanguage = ee_util_resource_strings_language();
        this->mLanguage = theLanguage != 0 ? theLanguage : (unsigned short)ee_util_os_language();
    }
    long GetString(long inID, UWideString& outString) { return ee_util_resource_string_get((uint16_t)inID, Assign, &outString); }
    static void Assign(void* inString, const char* inText) { *static_cast<UWideString*>(inString) = inText; }
    HINSTANCE mModule;                      // +0x04
    unsigned short mLanguage;               // +0x08
    bool mOwnsModule;                       // +0x0a (provisional name; always false: the module is the game's)
};
#endif
