// C:\EEX\Empire Earth\Communications\EEMessage.h (RECONSTRUCTION; file name inferred). Base of the game's network
// messages (RTTI EEMessage > NEMessage > UReferenceCounter; vtable 0x438ae8; EEMessage.cpp around 0xb8f8e). sizeof 0x10.
// Requires lle/NEMessage.h.
#ifndef EE_EEMESSAGE_H
#define EE_EEMESSAGE_H
#include <stdint.h>   // int32_t/uint32_t: the wire fields' fixed widths
#include <stddef.h>   // size_t: the codec slots' count
#include <string.h>   // memcpy: EEMRecord's members
#include <initializer_list>
#include <vector>
#include <type_traits>

#include "rust/sim/message_ids.h"
#include "rust/game/records.h"
#include "rust/game/gamecpp.h"     // the record's Rust (gamecpp mrecord.rs, msg_objs.rs)
#include "rust/sim/netmsg.h"      // the record types' flags
#include "lle/NEMessage.h"
#include "lle/GE2DPoint.h"
#include "lle/GE3DPoint.h"

class GERectangle;
class GEVector;

extern bool gLocalPlayerOut;

class EEMessage : public NEMessage {
public:
    // inline: EEMSelectPlayerChatType's ctor (0x1d2b36) expands it; 0x32a6 is the out-of-line copy where VC6 refused it
    EEMessage(unsigned char inType = 0xff, bool inFlag = false) : NEMessage(inType), mCanSendWhenOut(inFlag) {}

    // (the original's user-declared dtor, every ??_G storing EEMessage's vptr 0x26fbf7, and its +0x04 override
    // GetIsAvailableToSend, !gLocalPlayerOut || mCanSendWhenOut: port: no vtable, the Rust answers by the kind,
    // ee_game lle nemsg.rs)

    // (the factory 0xb8f8e, BuildEEMessage, and RegisterKnownMessages: gamecpp msg_objs.rs ee_gamecpp_msg_build,
    // registered by Empire Earth.cpp's EntryRegisterEeMessages)

    unsigned char mFastSelectionID;         // +0x0c (provisional name; not set by the ctor; EEMSelectPlayerChatType 0x1d2b36 stores +0x0d)
    bool mCanSendWhenOut;                   // +0x0d
};

// New (game messages lane, round 3): a sender's value for one member of an EEMRecord, converted as the old classes'
// constructors converted it to the member's type (an integer truncated, a bool as != 0, a float, a point, a vector;
// round 5: a list, each element's low bytes as one record: the ids' longs as the wire's int32)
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
    EEMRecordValue(const UWideString& inString) : mInteger(0), mIsFloat(false), mString(&inString), mList(NULL) {}   // round 4
    template <class T>
    EEMRecordValue(const std::vector<T>& inList)
        : mInteger(0), mIsFloat(false), mString(NULL), mList(inList.empty() ? (const void*)"" : (const void*)&inList[0]),
          mListCount(inList.size()), mListElement(sizeof(T)) {}

    long long mInteger;
    float mFloats[3];
    bool mIsFloat;
    const UWideString* mString;   // a string member's value (the sender's, alive for the constructor's call)
    const void* mList;            // a list's elements (round 5), mListCount of mListElement bytes
    size_t mListCount;
    size_t mListElement;
};

// New (game messages lane, rounds 3-5): one class carries every game message type (108: the census in PORT_LEARNINGS
// "R5b.4 game messages, round 3" .. "round 5"): its codec class's fixed members after the selection id, packed in
// wire order in mRecord, then the type's members that are not on the wire (the box selection's rectangle and unit
// type); its one string (if any) in mString, its one list or blob (if any) in mList; the layout, flags, rules and
// label are the Rust's (ee_netmsg records.rs). Game core round 26: the object is a Rust allocation (gamecpp
// mrecord.rs EeGamecppMRecord; this class is its view, never constructed in C++). A sender passes the members in
// wire order (fewer leave the rest 0): EENewMRecord(kMessageCheatCode, {theCode, theParameter}); a reader reads
// Get<T>(i) (i: the member's wire index, 1 = the first after the selection id) and says which in a comment.
class EEMRecord : public EEMessage {
public:
    EEMRecord() = delete;   // made by EENewMRecord (Rust), freed by the last Dereference
    // (the type's flags, wait member, codec slots, response rule, body and label: NEMessage's members, answered by the
    // kind in Rust: gamecpp mrecord.rs, ee_netmsg records.rs)

    // member inIndex (1 = the first after the selection id) as its type (the size is verified)
    template <class T> T Get(uint32_t inIndex) const
    {
        T theValue;
        memcpy((void*)&theValue, this->Field(inIndex, sizeof(T)), sizeof(T));
        return theValue;
    }
    // member inIndex's place in the record (its kind and size verified)
    unsigned char* Field(uint32_t inIndex, size_t inSize) const { return ee_gamecpp_mrecord_field(static_cast<const NEMessage*>(this), inIndex, inSize); }

    alignas(8) unsigned char mRecord[64];   // EE_NETMSG_RECORD_BYTES (port: at a pointer boundary on every ABI, gamecpp mrecord.rs RECORD_AT)
    UWideString mString;         // the type's string member, if it has one (EE_NETMSG_RECORD_FIELD_STRING)
    void* mList = nullptr;       // the type's list's records or blob's bytes (EE_NETMSG_RECORD_FIELD_LIST/BLOB): a Rust
                                 // byte list (gamecpp mrecord.rs LIST_AT), NULL until used
};

// new EEMRecord(type, {values}): a Rust record (the type's send-when-out flag, the members in wire order)
inline EEMRecord* EENewMRecord(unsigned char inType, std::initializer_list<EEMRecordValue> inValues = {})
{
    return static_cast<EEMRecord*>(ee_gamecpp_mrecord_new(inType, reinterpret_cast<const EeGamecppMrValue*>(inValues.begin()), inValues.size()));
}

// round 5: the box selection (0x4e, 0x4f, 0x50; the old EEMSelectUnits constructor): the local player's units of
// inUnitType in inRectangle (EEUnitPicker), compressed
inline EEMRecord* EENewSelectUnits(const GERectangle& inRectangle, long inUnitType, unsigned char inType)
{
    return (EEMRecord*)ee_gamecpp_msg_select_units(&inRectangle, inUnitType, inType);   // gamecpp msg_objs.rs
}

// port (round 10, lane C): the codec's and the record's bodies are gamecpp mrecord.rs's (each message hands its
// members to the Rust as slots in wire order, the header's four first; the layout is ee_netmsg records.rs's)
static_assert(sizeof(EEMRecordValue) == sizeof(EeGamecppMrValue) && offsetof(EEMRecordValue, mFloats) == offsetof(EeGamecppMrValue, floats)
                  && offsetof(EEMRecordValue, mIsFloat) == offsetof(EeGamecppMrValue, is_float)
                  && offsetof(EEMRecordValue, mString) == offsetof(EeGamecppMrValue, string)
                  && offsetof(EEMRecordValue, mListElement) == offsetof(EeGamecppMrValue, list_element),
              "gamecpp mrecord.rs EeGamecppMrValue");
static_assert(sizeof(EEMRecord::mRecord) == 64 && sizeof(EEMessage::mFastSelectionID) == 1, "gamecpp mrecord.rs");
// the view's members at the Rust record's places (gamecpp mrecord.rs EeGamecppMRecord)
static_assert(offsetof(EEMessage, mFastSelectionID) == offsetof(EeGamecppMRecord, fast_selection_id)
                  && offsetof(EEMessage, mCanSendWhenOut) == offsetof(EeGamecppMRecord, can_send_when_out)
                  && offsetof(EEMRecord, mRecord) == offsetof(EeGamecppMRecord, record)
                  && offsetof(EEMRecord, mString) == offsetof(EeGamecppMRecord, string) && sizeof(UWideString) == sizeof(EeUWideStringObj)
                  && offsetof(EEMRecord, mList) == offsetof(EeGamecppMRecord, list) && sizeof(EEMRecord) == sizeof(EeGamecppMRecord),
              "gamecpp mrecord.rs");

// The lobby slot fields EEMPlayerInformation updates (mField; Execute): 0 type, 1 ping, 2 colour, 3 team,
// 4 starting citizens, 5 ready; port: 6 a computer slot's engine (ee/EECPEngine.h). The lobby redraws the row with
// the field as LobbyShowPlayer's flags.
const long kPlayerInfoEngine = 6;

#endif
