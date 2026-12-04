// EEButtonObject.h
#ifndef EE_EEBUTTONOBJECT_H
#define EE_EEBUTTONOBJECT_H
#include <stddef.h>
#include "rust/data/records.h"
#include "rust/game/records.h"
extern "C" EeDbPtrTable ee_db_buttons;
class EEButtonObject : public EeDataButtonFields, public EeDataMediaUse, public EeGameButtonMembers {
public:
    EEButtonObject() = delete;   // made by the load (Rust)
    static EEButtonObject* Get(unsigned long inIndex) { return inIndex < ee_db_buttons.mSize ? (EEButtonObject*)ee_db_buttons.mData[inIndex] : NULL; }
};
static_assert(sizeof(EEButtonObject) == sizeof(EeGameButton) && offsetof(EEButtonObject, mName) == offsetof(EeGameButton, members),
              "EEButtonObject is a view of gamecpp db_media.rs EeGameButton");
#endif
