// C:\EEX\Empire Earth\Database\EEAnimal.h (RECONSTRUCTION; file name inferred; provisional names). The
// animal behaviour records of db\dbAnimals.dat (RTTI EEAnimal, no base; vtable 0x43e4ec, one slot: ??_G 0xd49da;
// sizeof 0x8c from Load's new). EEAnimal.cpp 0xd490f..0xd5405. Members from the ctor 0xd4958, the dtor 0xd49f6 and
// Load's copies (the record's seconds are stored as milliseconds: *1000). The plain members are EeDataAnimalFields
// (rust/crates/ee_data tables.rs, the record and its copy; R6 data round 2), the class's base.
#ifndef EE_EEANIMAL_H
#define EE_EEANIMAL_H

#include <stddef.h>

#include "rust/data/records.h"
#include "rust/game/records.h"

// the animal types' table (0x8e60d0 EEAnimal::sTable; Rust's: ee_data db_tables.rs)
extern "C" EeDbPtrTable ee_db_animals;

// Game core round 27: the object is a Rust allocation (ee_game gamecpp db_media.rs EeGameAnimal: the record, mMedia and
// the Rust lists that were mL04 and mSounds); this class is its view.
class EEAnimal : public EeDataAnimalFields, public EeGameAnimalMembers {
public:
    EEAnimal() = delete;   // made by the load (Rust)
    // +0x00 0xd49f6 (??_G 0xd49da)
    // (the load, the unload, the media and the destruction: ee_game gamecpp db_media.rs; Find: ee_data_animal_find)
    // inline (out of line COMDAT 0xa53da after its first user EEHerd.cpp: cdecl, sTable[inIndex]) (provisional name)
    static EEAnimal* Get(long inIndex) { return (EEAnimal*)ee_db_animals.mData[inIndex]; }
    // inline (EEHerd's GetRandom(min, max) calls load both before pushing: 0x4a475f) (provisional names)
    float GetNewbornGrowth() const { return this->mNewbornGrowth; }
};
static_assert(sizeof(EEAnimal) == sizeof(EeGameAnimal) && offsetof(EEAnimal, mMedia) == offsetof(EeGameAnimal, members),
              "EEAnimal is a view of gamecpp db_media.rs EeGameAnimal");

#endif
