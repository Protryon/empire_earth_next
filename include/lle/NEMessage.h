// C:\EEX\Low-Level Engine\Network Engine\NEMessage.h (RECONSTRUCTION).
#ifndef LLE_NEMESSAGE_H
#define LLE_NEMESSAGE_H

#include <stdint.h>
#include <string.h>
#include <initializer_list>
#include <stddef.h>
#include <type_traits>
#include <vector>
#include "rust/net/msgid.h"
#include "rust/game/lle.h"
#include "rust/sim/netmsg.h"

class LLE_API NEMessage {
public:
    NEMessage(unsigned char inType = 0xff, unsigned char inForSpecificSlot = 0xff,
              unsigned char inOriginatingSlot = 0xff, unsigned char inReserved = 0)
        : mReferenceCount(1), mType(inType), mForSpecificSlot(inForSpecificSlot), mOriginatingSlot(inOriginatingSlot),
          mReserved(inReserved) {}
    void Reference() { this->mReferenceCount++; }
    void Dereference() { ee_ne_msg_release(this); }
    unsigned char GetType() const { return this->mType; }
    unsigned char GetOriginatingSlot() const { return this->mOriginatingSlot; }

    static NEMessage* ConvertMemoryToMessage(unsigned char* inData) { return static_cast<NEMessage*>(ee_ne_convert_memory(inData)); }
    static NEMessage* BuildNEMessage(unsigned char* inData) { return static_cast<NEMessage*>(ee_ne_record_build(inData)); }
    static void RegisterKnownMessages();
    static void RegisterBuilder(unsigned char inFirst, unsigned char inLast, NEMessage* (*inBuilder)(unsigned char*))
        { ee_netmsg_register_builder(inFirst, inLast, reinterpret_cast<void* (*)(uint8_t*)>(inBuilder)); }

    unsigned long mReferenceCount;
    unsigned char mType;
    unsigned char mForSpecificSlot;
    unsigned char mOriginatingSlot;
    unsigned char mReserved;
};

struct NEMRecordValue {
    template <class T, typename std::enable_if<std::is_integral<T>::value || std::is_enum<T>::value, int>::type = 0>
    NEMRecordValue(T inValue) : mValue((long long)inValue) {}
    long long mValue;
};

class LLE_API NEMRecord : public NEMessage {
public:
    NEMRecord() = delete;

    template <class T> T Get(uint32_t inIndex) const
    {
        T theValue;
        memcpy((void*)&theValue, this->Field(inIndex, sizeof(T)), sizeof(T));
        return theValue;
    }
    template <class T> void Set(uint32_t inIndex, T inValue) { memcpy(this->Field(inIndex, sizeof(T)), (const void*)&inValue, sizeof(T)); }
    unsigned char* Field(uint32_t inIndex, size_t inSize) const { return ee_ne_record_field(this, inIndex, inSize); }
    uintptr_t Value(uint32_t inIndex) const { return ee_ne_record_value(this, inIndex); }
    const UWideString& GetString(uint32_t inIndex) const { return *static_cast<const UWideString*>(ee_ne_record_string(this, inIndex)); }
    unsigned long GetNumberOfPlayerInputs() const { return ee_ne_record_input_count(this); }
    long AddPlayerInput(NEMessage* inInput) { return ee_ne_record_add_input(this, inInput); }
    long GetPlayerInput(unsigned long inIndex, NEMessage*& outInput) { return ee_ne_record_input(this, inIndex, reinterpret_cast<void**>(&outInput)); }

    unsigned char* mRecord;
    UWideString mStrings[2];
    void* mPlayerInputs = nullptr;
};

static_assert(offsetof(NEMessage, mReferenceCount) == offsetof(EeNeRecordObj, reference_count) &&
                  offsetof(NEMessage, mType) == offsetof(EeNeRecordObj, message_type) &&
                  offsetof(NEMRecord, mRecord) == offsetof(EeNeRecordObj, record) &&
                  offsetof(NEMRecord, mStrings) == offsetof(EeNeRecordObj, strings) &&
                  offsetof(NEMRecord, mPlayerInputs) == offsetof(EeNeRecordObj, player_inputs),
              "ee_game lle netrecord.rs");

inline NEMRecord* EENewNEMRecord(unsigned char inType, std::initializer_list<NEMRecordValue> inValues = {},
                                 std::initializer_list<const char*> inStrings = {})
{
    return static_cast<NEMRecord*>(ee_ne_record_new(inType, reinterpret_cast<const int64_t*>(inValues.begin()), inValues.size(), inStrings.begin(), inStrings.size()));
}

inline const EeNeCppCalls kNECppCalls = {
    [](size_t inSize) { return new unsigned char[inSize]; },
    [](unsigned char* inBytes) { delete[] inBytes; },
};
inline void NEMessage::RegisterKnownMessages()
{
    ee_ne_cpp_register(&kNECppCalls);
    NEMessage::RegisterBuilder(0x20, 0x3c, NEMessage::BuildNEMessage);
}

#endif
