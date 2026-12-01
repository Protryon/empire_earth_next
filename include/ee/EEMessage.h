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

#include "ee/EEMessageID.h"
#include "rust/game/records.h"
#include "rust/game/gamecpp.h"     // the record's Rust (gamecpp mrecord.rs, msg_objs.rs)
#include "rust/sim/netmsg.h"      // the record types' flags
#include "lle/NEMessage.h"
#include "lle/GE2DPoint.h"
#include "lle/GE3DPoint.h"

class EEGameOptions;
class GE2DPoint;
class GERectangle;
class GEVector;
struct EeNetMsgSlot;                       // rust/ee_rust.h (the game messages' codec)
class EEGameOptionsPlayer;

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
    // the physics loop's two ways to execute a message (0x1537ba/0x1537e3; provisional names): types 0x82,
    // 0x84, 0x96 record their selection id (mU0C) per player, the rest execute only when it is the current one
    void ExecuteSelectionMessage();
    void ExecuteMessage();

    // (New, game messages lane, round 1: the codec's side of every game message, its export, export size, import,
    // codec slots and response rule: gamecpp mrecord.rs, by the kind, game core round 23)

    unsigned char mFastSelectionID;         // +0x0c (provisional name; not set by the ctor; EEMSelectPlayerChatType 0x1d2b36 stores +0x0d)
    bool mCanSendWhenOut;                   // +0x0d
};

// New (port): dynamic_cast<EEMessage*>(inMessage) as the message kind of its type (ee_netmsg: a message is an
// EEMessage exactly when its type is a game type, 0x41..0xfd); NULL stays NULL
extern "C" uint8_t ee_netmsg_message_kind(uint8_t message_type);   // rust/ee_rust.h
inline EEMessage* EEGameMessageCast(NEMessage* inMessage)
{
    return inMessage != NULL && ee_netmsg_message_kind(inMessage->GetType()) == 2 /* EE_NETMSG_KIND_GAME */
               ? static_cast<EEMessage*>(inMessage)
               : NULL;
}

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
// label are the Rust's (ee_netmsg records.rs). A sender passes the members in wire order:
// new EEMRecord(kMessageCheatCode, {theCode, theParameter}); Execute runs the type's body (EEMessage.cpp); a reader
// reads Get<T>(i) (i: the member's wire index, 1 = the first after the selection id) and says which in a comment.
class EEMRecord : public EEMessage {
public:
    // the import constructor: EEMessage's defaults (no send flag), as the old classes' import constructors; the record
    // zeroed, then the import
    // the factory's: the type at inData[1], then the import
    EEMRecord(unsigned char* inData) : EEMessage(inData[1]) { ee_gamecpp_mrecord_import(static_cast<NEMessage*>(this), inData, true); }
    // a sender's: the members in wire order, then the ones off the wire (fewer leave the rest 0)
    EEMRecord(unsigned char inType, std::initializer_list<EEMRecordValue> inValues = {})
        : EEMessage(inType, (ee_netmsg_record_flags(inType) & EE_NETMSG_RECORD_WHEN_OUT) != 0)
    {
        ee_gamecpp_mrecord_init(static_cast<NEMessage*>(this), reinterpret_cast<const EeGamecppMrValue*>(inValues.begin()), inValues.size());
    }
    // (the type's flags, wait member, codec slots, response rule, body and label: NEMessage's members, answered by the
    // kind in Rust: gamecpp mrecord.rs, ee_netmsg records.rs)

    // member inIndex (1 = the first after the selection id) as its type (the size is verified)
    template <class T> T Get(uint32_t inIndex) const
    {
        T theValue;
        memcpy((void*)&theValue, this->Field(inIndex, sizeof(T)), sizeof(T));
        return theValue;
    }
    template <class T> void Set(uint32_t inIndex, T inValue) { memcpy(this->Field(inIndex, sizeof(T)), (const void*)&inValue, sizeof(T)); }
    // the list's records as T (each its record's bytes: sizeof(T) is the record's)
    template <class T> std::vector<T> GetList() const
    {
        size_t theSize = 0;
        const unsigned char* theBytes = this->ListBytes(theSize);
        std::vector<T> theList(theSize / sizeof(T));
        if (!theList.empty())
            memcpy((void*)&theList[0], theBytes, theList.size() * sizeof(T));
        return theList;
    }
    // the list's bytes (NULL when empty) and their count (gamecpp mrecord.rs)
    const unsigned char* ListBytes(size_t& outSize) const { return ee_gamecpp_mrecord_list(static_cast<const NEMessage*>(this), &outSize); }
    ~EEMRecord() { ee_gamecpp_mrecord_list_free(static_cast<NEMessage*>(this)); }   // the list freed
    EEMRecord(const EEMRecord&) = delete;
    EEMRecord& operator=(const EEMRecord&) = delete;
    // member inIndex's place in the record (its kind and size verified)
    unsigned char* Field(uint32_t inIndex, size_t inSize) const { return ee_gamecpp_mrecord_field(static_cast<const NEMessage*>(this), inIndex, inSize); }

    alignas(8) unsigned char mRecord[64];   // EE_NETMSG_RECORD_BYTES (port: at a pointer boundary on every ABI, gamecpp mrecord.rs RECORD_AT)
    UWideString mString;         // the type's string member, if it has one (EE_NETMSG_RECORD_FIELD_STRING)
    void* mList = nullptr;       // the type's list's records or blob's bytes (EE_NETMSG_RECORD_FIELD_LIST/BLOB): a Rust
                                 // byte list (gamecpp mrecord.rs LIST_AT), NULL until used
};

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
// the members' places the Rust reads (gamecpp mrecord.rs FAST_ID_AT, RECORD_AT, STRING_AT: no vtable)
static_assert(offsetof(EEMessage, mFastSelectionID) == offsetof(NEMessage, mType) + 4 && offsetof(EEMessage, mCanSendWhenOut) == offsetof(EEMessage, mFastSelectionID) + 1
                  && offsetof(EEMRecord, mRecord) == (offsetof(EEMessage, mFastSelectionID) + 2 + 7) / 8 * 8
                  && offsetof(EEMRecord, mString) == offsetof(EEMRecord, mRecord) + 64 && sizeof(UWideString) == sizeof(void*)
                  && offsetof(EEMRecord, mList) == offsetof(EEMRecord, mString) + sizeof(void*),
              "gamecpp mrecord.rs");

// The lobby slot fields EEMPlayerInformation updates (mField; Execute): 0 type, 1 ping, 2 colour, 3 team,
// 4 starting citizens, 5 ready; port: 6 a computer slot's engine (ee/EECPEngine.h). The lobby redraws the row with
// the field as LobbyShowPlayer's flags.
const long kPlayerInfoEngine = 6;

#endif
