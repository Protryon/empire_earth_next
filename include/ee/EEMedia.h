// C:\EEX\Empire Earth\Database\EEMedia.h (RECONSTRUCTION; file name inferred). Base of the database's media
// objects (EEGraphicObject, EESoundObject, EEMusicObject, EEGraphicEffect's second base). Vtable 0x43e53c in the
// original (its +0x04/+0x08 LoadMedia/UnloadMedia overridden by each); LLE/UI round 8 made the family a kind tag:
// mMediaKind sits where the vtable pointer was (pointer-sized, so every base after it keeps its offset) and the two
// calls are a Rust match on it (ee_game preload_media.rs ee_media_load; the graphic objects', the effects' and the
// songs' bodies are EEDataPreLoading.cpp's registered calls, the sounds' Rust).
#ifndef EE_EEMEDIA_H
#define EE_EEMEDIA_H

#include <stdint.h>
#include "rust/data/records.h"           // EeDbPtrTable
#include "rust/game/preload_media.h"   // ee_media_load, EE_MEDIA_KIND_*

// 0x4e8448: the media table (gMediaTable; Rust's: ee_data db_tables.rs, filled by ee_game preload_media.rs)
extern "C" EeDbPtrTable ee_db_media;

class EEMedia {
public:
    explicit EEMedia(uintptr_t inKind) : mMediaKind(inKind) {}
    // the area-effect calamities load and unload their sound through them, the herds their model (provisional names)
    long LoadMedia() { return ee_media_load(this, true); }
    long UnloadMedia() { return ee_media_load(this, false); }
    // 0xd53e2: the media table by index (vector 0x4e8448), 0 past its end (the tech tree's event kind 6; provisional
    // name)
    static EEMedia* Get(unsigned long inIndex) { return inIndex < ee_db_media.mSize ? (EEMedia*)ee_db_media.mData[inIndex] : nullptr; }
    static unsigned long GetCount() { return (unsigned long)ee_db_media.mSize; }   // 0xd7291 (the media table's size)

    uintptr_t mMediaKind;                   // +0x00 (EE_MEDIA_KIND_*)
};

#endif
