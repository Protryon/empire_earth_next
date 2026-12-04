#ifndef LLE_NEPROTOCOL_H
#define LLE_NEPROTOCOL_H
#include "lle/LLEForward.h"
#include <string>
#include <vector>
#include "rust/net/net.h"
class NEConnection; class NEServer;
inline long NEInitialize(FSFileSpec&) { return ee_net_initialize(); }
class LLE_API NEProtocol : URustView {
public:
    static unsigned long GetCount() { return ee_net_pr_count(); }
    unsigned long EnumerateNetworkAdapters(std::vector<UWideString>& a) { a.clear(); return ee_net_pr_enumerate_adapters(Rust(), AddTo, &a); }
    UWideString& GetLocalAddress(unsigned long a) { static UWideString s; ee_net_pr_local_address(Rust(), (uint32_t)a, SetTo<UWideString>, &s); return s; }
    template <class T> static void SetTo(void* c, const uint8_t* b, size_t l) { *static_cast<T*>(c) = std::string(reinterpret_cast<const char*>(b), l).c_str(); }
    static void AddTo(void* c, const uint8_t* b, size_t l) { static_cast<std::vector<UWideString>*>(c)->push_back(UWideString(std::string(reinterpret_cast<const char*>(b), l).c_str())); }
    EeNetProtocol* Rust() const { return reinterpret_cast<EeNetProtocol*>(const_cast<NEProtocol*>(this)); }
};
#endif
