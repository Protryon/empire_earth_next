// C:\EEX\Low-Level Engine\Network Engine\NEProtocol.h (RECONSTRUCTION). Whole in Rust (ee_net ffi_protocol.rs).
#ifndef LLE_NEPROTOCOL_H
#define LLE_NEPROTOCOL_H
#include "lle/LLEForward.h"
#include <string>
#include <vector>
#include "rust/net/net.h"
class NEConnection;
class NEServer;
inline long NEInitialize(FSFileSpec&) { return ee_net_initialize(); }
class LLE_API NEProtocol : URustView {
public:
    static unsigned long GetCount() { return ee_net_pr_count(); }
    unsigned long EnumerateNetworkAdapters(std::vector<UWideString>& outAdapters)
    {
        outAdapters.clear();
        return ee_net_pr_enumerate_adapters(this->Rust(), NEProtocol::AddTo, &outAdapters);
    }
    UWideString& GetLocalAddress(unsigned long inAdapter)
    {
        static UWideString sAddress;
        ee_net_pr_local_address(this->Rust(), (uint32_t)inAdapter, NEProtocol::SetTo<UWideString>, &sAddress);
        return sAddress;
    }
    template <class T> static void SetTo(void* inContext, const uint8_t* inBytes, size_t inLength)
    {
        *static_cast<T*>(inContext) = std::string(reinterpret_cast<const char*>(inBytes), inLength).c_str();
    }
    static void AddTo(void* inContext, const uint8_t* inBytes, size_t inLength)
    {
        static_cast<std::vector<UWideString>*>(inContext)->push_back(
            UWideString(std::string(reinterpret_cast<const char*>(inBytes), inLength).c_str()));
    }
    EeNetProtocol* Rust() const { return reinterpret_cast<EeNetProtocol*>(const_cast<NEProtocol*>(this)); }
};
#endif
