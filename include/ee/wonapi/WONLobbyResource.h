// WONAPI GUIString and ResourceConfigTable views for the game build (full header frozen in tests/won/drv/won_frozen_LobbyResource.h).
#ifndef EE_WONAPI_WONLOBBYRESOURCE_H
#define EE_WONAPI_WONLOBBYRESOURCE_H
#ifdef EE_WON_DRIVER
#include "won_frozen_LobbyResource.h"
#else
#include "rust/won_gui/compcfg.h"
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
inline GUIStringData* GetEmptyGUIStringData() { return (GUIStringData*)ee_won_gstr_empty(); }
class GUIString {
public:
    GUIString() : mData(GetEmptyGUIStringData()) {}
    GUIString(GUIStringData* inData) : mData(inData) {}
    unsigned short length() const { return this->mData->mLength; }
    unsigned short at(int inPos) const { return this->mData->mText[inPos]; }
    operator std::string() const { std::string s; ee_won_gstr_narrow((const EeWonGstr*)this->mData.mPtr, &GUIString::NarrowSink, &s); return s; }
    SmartPtr<GUIStringData> mData;
private:
    static void NarrowSink(void* inResult, const uint8_t* inBytes, size_t inLength)
    { static_cast<std::string*>(inResult)->assign((const char*)inBytes, inLength); }
};
inline GUIString gEmptyGUIString;
class ResourceConfigTable : public RefCount {
public:
    ResourceConfigTable() = delete;
    EeWonResTable* mTable;
};
typedef SmartPtr<ResourceConfigTable> ResourceConfigTablePtr;
inline ResourceConfigTable* WONNewResourceTable() { return static_cast<ResourceConfigTable*>((RefCount*)ee_won_cc_table_made()); }
}
#include "ee/wonapi/WONLobbyResourceGlobals.h"
#endif
#endif
