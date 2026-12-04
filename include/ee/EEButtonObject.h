#ifndef EE_EEBUTTONOBJECT_H
#define EE_EEBUTTONOBJECT_H
#include <stddef.h>
#include "rust/data/records.h"
#include "rust/game/records.h"
class EEButtonObject : public EeDataButtonFields, public EeDataMediaUse, public EeGameButtonMembers {
public:
    EEButtonObject() = delete;
};
static_assert(sizeof(EEButtonObject) == sizeof(EeGameButton) && offsetof(EEButtonObject, mName) == offsetof(EeGameButton, members),
              "EEButtonObject is a view of gamecpp db_media.rs EeGameButton");
#endif
