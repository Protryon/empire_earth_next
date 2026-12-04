#ifndef LLE_NEMESSAGE_H
#define LLE_NEMESSAGE_H
#include <stdint.h>
#include <stddef.h>
#include "rust/net/msgid.h"
#include "rust/game/lle.h"
#include "rust/sim/netmsg.h"
class LLE_API NEMessage {
public:
    NEMessage(unsigned char t = 0xff, unsigned char fs = 0xff, unsigned char os = 0xff, unsigned char r = 0)
        : mReferenceCount(1), mType(t), mForSpecificSlot(fs), mOriginatingSlot(os), mReserved(r) {}
    void Dereference() { ee_ne_msg_release(this); }
    static NEMessage* BuildNEMessage(unsigned char* d) { return static_cast<NEMessage*>(ee_ne_record_build(d)); }
    static void RegisterKnownMessages();
    static void RegisterBuilder(unsigned char f, unsigned char l, NEMessage* (*b)(unsigned char*))
        { ee_netmsg_register_builder(f, l, reinterpret_cast<void* (*)(uint8_t*)>(b)); }
    unsigned long mReferenceCount;
    unsigned char mType, mForSpecificSlot, mOriginatingSlot, mReserved;
};
inline const EeNeCppCalls kNECppCalls = { [](size_t s) { return new unsigned char[s]; }, [](unsigned char* b) { delete[] b; } };
inline void NEMessage::RegisterKnownMessages()
    { ee_ne_cpp_register(&kNECppCalls); NEMessage::RegisterBuilder(0x20, 0x3c, NEMessage::BuildNEMessage); }
#endif
