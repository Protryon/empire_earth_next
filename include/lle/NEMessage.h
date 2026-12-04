#ifndef LLE_NEMESSAGE_H
#define LLE_NEMESSAGE_H
#include <stdint.h>
#include <string.h>
#include <initializer_list>
#include <stddef.h>
#include <type_traits>
#include "rust/net/msgid.h"
#include "rust/game/lle.h"
#include "rust/sim/netmsg.h"
class LLE_API NEMessage {
public:
    NEMessage(unsigned char t = 0xff, unsigned char fs = 0xff, unsigned char os = 0xff, unsigned char r = 0)
        : mReferenceCount(1), mType(t), mForSpecificSlot(fs), mOriginatingSlot(os), mReserved(r) {}
    void Reference() { this->mReferenceCount++; }
    void Dereference() { ee_ne_msg_release(this); }
    unsigned char GetType() const { return this->mType; }
    static NEMessage* BuildNEMessage(unsigned char* d) { return static_cast<NEMessage*>(ee_ne_record_build(d)); }
    static void RegisterKnownMessages();
    static void RegisterBuilder(unsigned char f, unsigned char l, NEMessage* (*b)(unsigned char*))
        { ee_netmsg_register_builder(f, l, reinterpret_cast<void* (*)(uint8_t*)>(b)); }
    unsigned long mReferenceCount;
    unsigned char mType, mForSpecificSlot, mOriginatingSlot, mReserved;
};
struct NEMRecordValue {
    template <class T, typename std::enable_if<std::is_integral<T>::value || std::is_enum<T>::value, int>::type = 0>
    NEMRecordValue(T v) : mValue((long long)v) {}
    long long mValue;
};
class LLE_API NEMRecord : public NEMessage {
public:
    NEMRecord() = delete;
    template <class T> T Get(uint32_t i) const { T v; memcpy((void*)&v, Field(i, sizeof(T)), sizeof(T)); return v; }
    template <class T> void Set(uint32_t i, T v) { memcpy(Field(i, sizeof(T)), (const void*)&v, sizeof(T)); }
    unsigned char* Field(uint32_t i, size_t s) const { return ee_ne_record_field(this, i, s); }
    const UWideString& GetString(uint32_t i) const { return *static_cast<const UWideString*>(ee_ne_record_string(this, i)); }
    unsigned char* mRecord;
    UWideString mStrings[2];
    void* mPlayerInputs = nullptr;
};
static_assert(offsetof(NEMessage, mReferenceCount) == offsetof(EeNeRecordObj, reference_count) &&
              offsetof(NEMessage, mType) == offsetof(EeNeRecordObj, message_type) &&
              offsetof(NEMRecord, mRecord) == offsetof(EeNeRecordObj, record) &&
              offsetof(NEMRecord, mStrings) == offsetof(EeNeRecordObj, strings) &&
              offsetof(NEMRecord, mPlayerInputs) == offsetof(EeNeRecordObj, player_inputs), "ee_game lle netrecord.rs");
inline NEMRecord* EENewNEMRecord(unsigned char t, std::initializer_list<NEMRecordValue> v = {}, std::initializer_list<const char*> s = {})
    { return static_cast<NEMRecord*>(ee_ne_record_new(t, reinterpret_cast<const int64_t*>(v.begin()), v.size(), s.begin(), s.size())); }
inline const EeNeCppCalls kNECppCalls = { [](size_t s) { return new unsigned char[s]; }, [](unsigned char* b) { delete[] b; } };
inline void NEMessage::RegisterKnownMessages()
    { ee_ne_cpp_register(&kNECppCalls); NEMessage::RegisterBuilder(0x20, 0x3c, NEMessage::BuildNEMessage); }
#endif
