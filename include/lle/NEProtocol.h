#ifndef LLE_NEPROTOCOL_H
#define LLE_NEPROTOCOL_H
#include <string>
#include "lle/LLEForward.h"
#include "rust/net/net.h"
class NEConnection; class NEServer;
inline long NEInitialize(FSFileSpec&) { return ee_net_initialize(); }
class LLE_API NEProtocol : URustView {
public:
    static unsigned long GetCount() { return ee_net_pr_count(); }
    template <class T> static void SetTo(void* c, const uint8_t* b, size_t l) { *static_cast<T*>(c) = std::string(reinterpret_cast<const char*>(b), l).c_str(); }
};
#endif
