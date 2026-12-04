// EEMedia.h
#ifndef EE_EEMEDIA_H
#define EE_EEMEDIA_H
#include <stdint.h>
#include "rust/game/preload_media.h"

class EEMedia {
public:
    explicit EEMedia(uintptr_t inKind) : mMediaKind(inKind) {}
    uintptr_t mMediaKind;
};
#endif
