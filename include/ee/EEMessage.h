// EEMessage.h: EEMessage and EEMRecord (game network messages; Rust-owned in gamecpp/mrecord.rs).
#ifndef EE_EEMESSAGE_H
#define EE_EEMESSAGE_H
#include <stdint.h>
#include <stddef.h>
#include "rust/sim/message_ids.h"
#include "rust/game/records.h"
#include "rust/game/gamecpp.h"
#include "rust/sim/netmsg.h"
#include "lle/NEMessage.h"

class GERectangle;
extern bool gLocalPlayerOut;

class EEMessage : public NEMessage {
public:
    EEMessage(unsigned char inType = 0xff, bool inFlag = false) : NEMessage(inType), mCanSendWhenOut(inFlag) {}
    unsigned char mFastSelectionID;         // +0x0c
    bool mCanSendWhenOut;                   // +0x0d
};

class EEMRecord : public EEMessage {
public:
    EEMRecord() = delete;
    alignas(8) unsigned char mRecord[64];
    UWideString mString;
    void* mList = nullptr;
};

inline EEMRecord* EENewSelectUnits(const GERectangle& inRectangle, long inUnitType, unsigned char inType)
{
    return (EEMRecord*)ee_gamecpp_msg_select_units(&inRectangle, inUnitType, inType);
}

static_assert(sizeof(EEMRecord::mRecord) == 64 && sizeof(EEMessage::mFastSelectionID) == 1, "gamecpp mrecord.rs");
static_assert(offsetof(EEMessage, mFastSelectionID) == offsetof(EeGamecppMRecord, fast_selection_id)
                  && offsetof(EEMessage, mCanSendWhenOut) == offsetof(EeGamecppMRecord, can_send_when_out)
                  && offsetof(EEMRecord, mRecord) == offsetof(EeGamecppMRecord, record)
                  && offsetof(EEMRecord, mString) == offsetof(EeGamecppMRecord, string) && sizeof(UWideString) == sizeof(EeUWideStringObj)
                  && offsetof(EEMRecord, mList) == offsetof(EeGamecppMRecord, list) && sizeof(EEMRecord) == sizeof(EeGamecppMRecord),
              "gamecpp mrecord.rs");

#endif
