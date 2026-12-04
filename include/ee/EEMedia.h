// EEMedia.h
#ifndef EE_EEMEDIA_H
#define EE_EEMEDIA_H
#include <stdint.h>
#include "rust/data/records.h"           // EeDbPtrTable
#include "rust/game/preload_media.h"   // ee_media_load, EE_MEDIA_KIND_*

extern "C" EeDbPtrTable ee_db_media;

class EEMedia {
public:
    explicit EEMedia(uintptr_t inKind) : mMediaKind(inKind) {}
    long LoadMedia() { return ee_media_load(this, true); }
    long UnloadMedia() { return ee_media_load(this, false); }
    static EEMedia* Get(unsigned long inIndex) { return inIndex < ee_db_media.mSize ? (EEMedia*)ee_db_media.mData[inIndex] : nullptr; }
    static unsigned long GetCount() { return (unsigned long)ee_db_media.mSize; }   // 0xd7291 (the media table's size)

    uintptr_t mMediaKind;                   // +0x00 (EE_MEDIA_KIND_*)
};
#endif
