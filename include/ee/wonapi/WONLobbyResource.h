// WONAPI GUI/resource views for the game build (driver-only surface frozen in tests/won/drv/won_frozen_LobbyResource.h).
#ifndef EE_WONAPI_WONLOBBYRESOURCE_H
#define EE_WONAPI_WONLOBBYRESOURCE_H
#ifdef EE_WON_DRIVER
#include "won_frozen_LobbyResource.h"
#else
#include "rust/won_gui/compcfg.h"
#include "rust/won_gui/guistrobj.h"
#include "rust/won_net/wonfile.h"
#include "rust/won_lobby/eegame.h"
#include "ee/wonapi/WONLobbyGuard.h"
#include "ee/wonapi/WONDriver.h"
#include "ee/wonapi/WONConfigObject.h"
#include "ee/wonapi/WONLobbyBackground.h"
#include <string.h>
#include <wchar.h>

namespace WONAPI {
class Component;
class Font;
class Sound;
class Image;

struct GUIStringData : public RefCount {
    GUIStringData() = delete;
    wchar_t* mText;
    unsigned short mLength;
    unsigned short mCapacity;
};
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Winvalid-offsetof"
static_assert(sizeof(GUIStringData) == sizeof(EeWonGstr) && offsetof(GUIStringData, mText) == offsetof(EeWonGstr, buf), "guistrobj.rs EeWonGstr");
#pragma clang diagnostic pop

inline GUIStringData* GetEmptyGUIStringData() { return (GUIStringData*)ee_won_gstr_empty(); }

class GUIString {
public:
    GUIString() : mData(GetEmptyGUIStringData()) {}
    GUIString(const char* inText) : mData(N(EeWonGstrOp::AssignNarrow, inText, (int)strlen(inText))) {}
    GUIString(const wchar_t* inText) : mData(N(EeWonGstrOp::AssignUnits, inText, (int)wcslen(inText))) {}
    GUIString(const std::string& inText) : mData(N(EeWonGstrOp::AssignNarrow, inText.c_str(), (int)inText.length())) {}
    GUIString(const std::wstring& inText) : mData(N(EeWonGstrOp::AssignUnits, inText.c_str(), (int)inText.length())) {}
    GUIString(GUIStringData* inData) : mData(inData) {}
    GUIString& operator=(const GUIString& theCopy) { this->mData = theCopy.mData; return *this; }
    unsigned short length() const { return this->mData->mLength; }
    unsigned short at(int inPos) const { return this->mData->mText[inPos]; }
    bool operator==(const GUIString& inOther) const { return ee_won_gstr_read(EeWonGstrRead::Compare, (const EeWonGstr*)this->mData.mPtr, inOther.mData.mPtr, 0, 0) == 0; }
    operator std::string() const { std::string s; ee_won_gstr_narrow((const EeWonGstr*)this->mData.mPtr, &GUIString::NarrowSink, &s); return s; }
    operator std::wstring() const { return std::wstring(this->mData->mText, this->mData->mLength); }
    SmartPtr<GUIStringData> mData;
private:
    static GUIStringData* N(EeWonGstrOp inOp, const void* inOther, int a, int b = 0) { return (GUIStringData*)ee_won_gstr_new(inOp, inOther, a, b); }
    static void NarrowSink(void* inResult, const uint8_t* inBytes, size_t inLength)
    { static_cast<std::string*>(inResult)->assign((const char*)inBytes, inLength); }
};
inline GUIString gEmptyGUIString;
inline GUIStringData* NewGUIStringData(const GUIString& inText) { return (GUIStringData*)ee_won_gstr_new(EeWonGstrOp::NewCopy, inText.mData.mPtr, 0, 0); }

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
