// WON front end and RefCount/SmartPtr/IPAddr/DirList views for the game build (full header frozen in tests/won/drv/won_frozen_drv_EEWonNet.h).
#ifndef EE_EEWONNET_H
#define EE_EEWONNET_H
#ifdef EE_WON_DRIVER
#include "won_frozen_drv_EEWonNet.h"
#else
#include <stdint.h>
#include <string>
#include <utility>
#include "platform/PlatThread.h"
#include "rust/won_net/ipobj.h"
#include "rust/won_gui/guistrobj.h"
#include "rust/won_net/rc.h"
#include "rust/won_net/dirlist.h"
#include "rust/won_lobby/records.h"
#include "ee/wonapi/WONStringCompare.h"

namespace WONAPI {

class IPAddr {
    static void TextSink(void* ioText, const uint8_t* inBytes, size_t inLength)
    { static_cast<std::string*>(ioText)->assign(reinterpret_cast<const char*>(inBytes), inLength); }
public:
    IPAddr() : mAddr(ee_won_ipaddr_new()) {}
    IPAddr(const IPAddr& inOther) : mAddr(ee_won_ipaddr_clone(inOther.mAddr)) {}
    IPAddr& operator=(const IPAddr& inOther) { ee_won_ipaddr_assign(this->mAddr, inOther.mAddr); return *this; }
    ~IPAddr() { ee_won_ipaddr_free(this->mAddr); }
    std::string GetHostString(bool inUseOriginal) const
    { std::string aText; ee_won_ipaddr_host_string(this->mAddr, inUseOriginal, TextSink, &aText); return aText; }
    const EeWonIpAddr* GetValue() const { return this->mAddr; }
    static IPAddr FromValue(EeWonIpAddr* inValue) { return IPAddr(inValue, AdoptTag()); }
private:
    struct AdoptTag {};
    IPAddr(EeWonIpAddr* inValue, AdoptTag) : mAddr(inValue) {}
    EeWonIpAddr* mAddr;
};

// Every RefCount in the game build is Rust-made (null vtable slot, freed by ee_won_gstr_free / rckind).
class RefCount {
public:
    RefCount() = delete;
    void AddRef() { PlatAtomicIncrement(&mRefCount); }
    const RefCount* CreateRef() const { PlatAtomicIncrement(&mRefCount); return this; }
    void Release()
    { if (PlatAtomicDecrement(&mRefCount) <= 0) ee_won_gstr_free(reinterpret_cast<EeWonGstr*>(this)); }
    void* mVtable;
    mutable volatile int32_t mRefCount;
    uint32_t mRustKind;
};
static_assert(sizeof(RefCount) == 2 * sizeof(void*) && offsetof(RefCount, mRefCount) == sizeof(void*), "rckind.rs RefCount layout");
inline void RefCountFree(void* inObject) { ee_won_gstr_free(reinterpret_cast<EeWonGstr*>(inObject)); }
inline const bool sRefCountFree = (ee_won_rc_set_free(RefCountFree), true);

template <class T> class ConstSmartPtr {
public:
    T* mPtr;
    ConstSmartPtr() : mPtr(NULL) {}
    ConstSmartPtr(const T* theObject) : mPtr((T*)(theObject ? theObject->CreateRef() : NULL)) {}
    ConstSmartPtr(const ConstSmartPtr& theCopy) : mPtr((T*)(theCopy ? theCopy.mPtr->CreateRef() : NULL)) {}
    ~ConstSmartPtr() { if (mPtr != NULL) mPtr->Release(); }
    const T* operator->() const { return mPtr; }
    operator const T*() const { return mPtr; }
    const T* operator=(const T* thePtr)
    {
        if (mPtr != thePtr) {
            if (mPtr != NULL) mPtr->Release();
            mPtr = (T*)(thePtr ? thePtr->CreateRef() : NULL);
        }
        return thePtr;
    }
    const ConstSmartPtr& operator=(const ConstSmartPtr& theCopy) { operator=(theCopy.get()); return *this; }
    const T* get() const { return mPtr; }
};

template <class T> class SmartPtr : public ConstSmartPtr<T> {
public:
    operator T*() const { return this->mPtr; }
    SmartPtr() {}
    SmartPtr(const SmartPtr<T>& theCopy) : ConstSmartPtr<T>(theCopy.mPtr) {}
    SmartPtr(T* thePtr) : ConstSmartPtr<T>(thePtr) {}
    T* operator=(T* thePtr) { ConstSmartPtr<T>::operator=(thePtr); return thePtr; }
    SmartPtr<T>& operator=(const SmartPtr<T>& theCopy) { *this = theCopy.get(); return *this; }
    T* operator->() const { return this->mPtr; }
    T* get() const { return this->mPtr; }
};

class DirList {
public:
    explicit DirList(EeWonDirList* inList = NULL) : mList(inList != NULL ? inList : ee_won_dirlist_new()) {}
    DirList(DirList&& inOther) : mList(inOther.mList) { inOther.mList = NULL; }
    DirList& operator=(DirList&& inOther) { std::swap(this->mList, inOther.mList); return *this; }
    ~DirList() { ee_won_dirlist_free(this->mList); }
    size_t size() const { return ee_won_dirlist_len(this->mList); }
    std::wstring Name(size_t inIndex) const;
    std::wstring DisplayName(size_t inIndex) const;
    IPAddr Addr(size_t inIndex) const { return IPAddr::FromValue(ee_won_dirlist_addr(this->mList, inIndex)); }
private:
    DirList(const DirList&);
    DirList& operator=(const DirList&);
    EeWonDirList* mList;
};

class AuthContext;
}

struct EeWonNet;
extern EeWonNet* gWonNet;
extern UWideString& gHostedGameName;
bool EEIsValidName(const UWideString& inName);
#endif
#endif
