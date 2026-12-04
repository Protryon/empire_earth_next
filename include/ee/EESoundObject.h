#ifndef EE_EESOUNDOBJECT_H
#define EE_EESOUNDOBJECT_H
#include <stddef.h>
#include "rust/data/records.h"
#include "rust/game/records.h"
#include "ee/EEMedia.h"
class EESoundObject : public EEMedia, public EeDataSoundFields, public EeDataMediaUse, public EeGameSoundMembers {
public:
    EESoundObject() = delete;
};
static_assert(sizeof(EESoundObject) == sizeof(EeGameSound) && offsetof(EESoundObject, mName) == offsetof(EeGameSound, members),
              "EESoundObject is a view of preload_media.rs EeGameSound");
#endif
