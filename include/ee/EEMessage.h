// EEMessage.h: EEMessage and EEMRecord (game network messages; Rust-owned in gamecpp/mrecord.rs).
#ifndef EE_EEMESSAGE_H
#define EE_EEMESSAGE_H
#include <stdint.h>
#include <stddef.h>
#include <string.h>
#include <initializer_list>
#include <vector>
#include <type_traits>

#include "rust/sim/message_ids.h"
#include "rust/game/records.h"
#include "rust/game/gamecpp.h"
#include "rust/sim/netmsg.h"
#include "lle/NEMessage.h"
#include "lle/GE2DPoint.h"
#include "lle/GE3DPoint.h"

class GERectangle;
class GEVector;

extern bool gLocalPlayerOut;

class EEMessage : public NEMessage {
public:
    EEMessage(unsigned char inType = 0xff, bool inFlag = false) : NEMessage(inType), mCanSendWhenOut(inFlag) {}

    unsigned char mFastSelectionID;         // +0x0c
    bool mCanSendWhenOut;                   // +0x0d
};

struct EEMRecordValue {
    template <class T, typename std::enable_if<std::is_integral<T>::value || std::is_enum<T>::value, int>::type = 0>
    EEMRecordValue(T inValue) : mInteger((long long)inValue), mIsFloat(false), mString(NULL), mList(NULL) {}
    EEMRecordValue(double inValue) : mInteger(0), mIsFloat(true), mString(NULL), mList(NULL) { this->mFloats[0] = (float)inValue; }
    EEMRecordValue(const GE2DPoint& inPoint) : mInteger(0), mIsFloat(true), mString(NULL), mList(NULL)
    {
        this->mFloats[0] = inPoint.GetX();
        this->mFloats[1] = inPoint.GetY();
    }
    EEMRecordValue(const GEVector& inVector) : mInteger(0), mIsFloat(true), mString(NULL), mList(NULL)
    {
        this->mFloats[0] = inVector.GetX();
        this->mFloats[1] = inVector.GetY();
        this->mFloats[2] = inVector.GetZ();
    }
    EEMRecordValue(const UWideString& inString) : mInteger(0), mIsFloat(false), mString(&inString), mList(NULL) {}
    template <class T>
    EEMRecordValue(const std::vector<T>& inList)
        : mInteger(0), mIsFloat(false), mString(NULL), mList(inList.empty() ? (const void*)"" : (const void*)&inList[0]),
          mListCount(inList.size()), mListElement(sizeof(T)) {}

    long long mInteger;
    float mFloats[3];
    bool mIsFloat;
    const UWideString* mString;
    const void* mList;
    size_t mListCount;
    size_t mListElement;
};

class EEMRecord : public EEMessage {
public:
    EEMRecord() = delete;
    template <class T> T Get(uint32_t inIndex) const
    {
        T theValue;
        memcpy((void*)&theValue, this->Field(inIndex, sizeof(T)), sizeof(T));
        return theValue;
    }
    unsigned char* Field(uint32_t inIndex, size_t inSize) const { return ee_gamecpp_mrecord_field(static_cast<const NEMessage*>(this), inIndex, inSize); }

    alignas(8) unsigned char mRecord[64];
    UWideString mString;
    void* mList = nullptr;
};

inline EEMRecord* EENewMRecord(unsigned char inType, std::initializer_list<EEMRecordValue> inValues = {})
{
    return static_cast<EEMRecord*>(ee_gamecpp_mrecord_new(inType, reinterpret_cast<const EeGamecppMrValue*>(inValues.begin()), inValues.size()));
}

inline EEMRecord* EENewSelectUnits(const GERectangle& inRectangle, long inUnitType, unsigned char inType)
{
    return (EEMRecord*)ee_gamecpp_msg_select_units(&inRectangle, inUnitType, inType);
}

static_assert(sizeof(EEMRecordValue) == sizeof(EeGamecppMrValue) && offsetof(EEMRecordValue, mFloats) == offsetof(EeGamecppMrValue, floats)
                  && offsetof(EEMRecordValue, mIsFloat) == offsetof(EeGamecppMrValue, is_float)
                  && offsetof(EEMRecordValue, mString) == offsetof(EeGamecppMrValue, string)
                  && offsetof(EEMRecordValue, mListElement) == offsetof(EeGamecppMrValue, list_element),
              "gamecpp mrecord.rs EeGamecppMrValue");
static_assert(sizeof(EEMRecord::mRecord) == 64 && sizeof(EEMessage::mFastSelectionID) == 1, "gamecpp mrecord.rs");
static_assert(offsetof(EEMessage, mFastSelectionID) == offsetof(EeGamecppMRecord, fast_selection_id)
                  && offsetof(EEMessage, mCanSendWhenOut) == offsetof(EeGamecppMRecord, can_send_when_out)
                  && offsetof(EEMRecord, mRecord) == offsetof(EeGamecppMRecord, record)
                  && offsetof(EEMRecord, mString) == offsetof(EeGamecppMRecord, string) && sizeof(UWideString) == sizeof(EeUWideStringObj)
                  && offsetof(EEMRecord, mList) == offsetof(EeGamecppMRecord, list) && sizeof(EEMRecord) == sizeof(EeGamecppMRecord),
              "gamecpp mrecord.rs");

#endif
