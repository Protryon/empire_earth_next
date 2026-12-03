// C:\EEX\Empire Earth\Database\EEButtonObject.h (RECONSTRUCTION; file name inferred; provisional names). A
// database button object (RTTI EEButtonObject; EEButtonObject.cpp 0xd5405..0xd5d08). Only what the decompiled units
// call.
#ifndef EE_EEBUTTONOBJECT_H
#define EE_EEBUTTONOBJECT_H

#include <stddef.h>

class GETexture;

#include "rust/data/records.h"
#include "rust/game/records.h"

// the button images' table (0x8e60e8 EEButtonObject::sTable; Rust's: ee_data db_tables.rs)
extern "C" EeDbPtrTable ee_db_buttons;

// RTTI, vtable 0x43e4f4 (two slots; port: none), ctor 0xd5498. The record's members (mPosition, mHotKeyIndex, mColumn, mRow,
// mID) are EeDataButtonFields (rust/crates/ee_data tables.rs: the record and its copy), the base; the use count
// (mMediaCount, mIsLoading) is EeDataMediaUse (media.rs); mName (the texture file), mTexture (referenced), mCellU and
// mCellV are EeGameButtonMembers. Game core round 27: the object is a Rust allocation (ee_game gamecpp db_media.rs
// EeGameButton: its load, unload, texture, bitmaps and destruction); this class is its view. The original's two media
// slots, LoadMedia 0xd5cfe and UnloadMedia 0xd5d03, are ee_gamecpp_db_button_acquire/_release.
class EEButtonObject : public EeDataButtonFields, public EeDataMediaUse, public EeGameButtonMembers {
public:
    EEButtonObject() = delete;   // made by the load (Rust)
    // 0x1cba0c (an ICF-kept copy before EETechTree.cpp): the button table by index (vector 0x4e60e8), 0 past its end
    // (provisional name; was EEEvent.cpp's, inline since its unit went)
    static EEButtonObject* Get(unsigned long inIndex) { return inIndex < ee_db_buttons.mSize ? (EEButtonObject*)ee_db_buttons.mData[inIndex] : NULL; }
    // inline: EEUIBSavedGroup::SetUnit copies them through the FP stack (fld/fstp; provisional names)
    GETexture* GetTexture() const { return (GETexture*)this->mTexture; }
    float GetCellU() const { return this->mCellU; }
    float GetCellV() const { return this->mCellV; }
};
static_assert(sizeof(EEButtonObject) == sizeof(EeGameButton) && offsetof(EEButtonObject, mName) == offsetof(EeGameButton, members),
              "EEButtonObject is a view of gamecpp db_media.rs EeGameButton");

#endif
