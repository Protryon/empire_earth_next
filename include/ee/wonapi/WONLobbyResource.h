// WONAPI GUIString and ResourceConfigTable views for the game build (full header frozen in tests/won/drv/won_frozen_LobbyResource.h).
#ifndef EE_WONAPI_WONLOBBYRESOURCE_H
#define EE_WONAPI_WONLOBBYRESOURCE_H
#ifdef EE_WON_DRIVER
#include "won_frozen_LobbyResource.h"
#else
#include "rust/won_gui/guistrobj.h"
namespace WONAPI {
class Sound;
class Image;
struct GUIStringData : public RefCount {
    GUIStringData() = delete;
    wchar_t* mText;
    unsigned short mLength;
    unsigned short mCapacity;
};
static_assert(sizeof(GUIStringData) == sizeof(EeWonGstr) && offsetof(GUIStringData, mText) == offsetof(EeWonGstr, buf), "guistrobj.rs EeWonGstr");
class GUIString {
public:
    GUIString() : mData((GUIStringData*)ee_won_gstr_empty()) {}
    GUIString(GUIStringData* inData) : mData(inData) {}
    operator std::string() const { std::string s; ee_won_gstr_narrow((const EeWonGstr*)this->mData.mPtr, &GUIString::NarrowSink, &s); return s; }
    SmartPtr<GUIStringData> mData;
private:
    static void NarrowSink(void* inResult, const uint8_t* inBytes, size_t inLength)
    { static_cast<std::string*>(inResult)->assign((const char*)inBytes, inLength); }
};
}
#include "ee/wonapi/WONLobbyResourceGlobals.h"
#endif
#endif
