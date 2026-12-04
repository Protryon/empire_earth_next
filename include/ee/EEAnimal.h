// EEAnimal.h
#ifndef EE_EEANIMAL_H
#define EE_EEANIMAL_H
#include <stddef.h>

#include "rust/data/records.h"
#include "rust/game/records.h"

extern "C" EeDbPtrTable ee_db_animals;

class EEAnimal : public EeDataAnimalFields, public EeGameAnimalMembers {
public:
    EEAnimal() = delete;   // made by the load (Rust)
    static EEAnimal* Get(long inIndex) { return (EEAnimal*)ee_db_animals.mData[inIndex]; }
};
static_assert(sizeof(EEAnimal) == sizeof(EeGameAnimal) && offsetof(EEAnimal, mMedia) == offsetof(EeGameAnimal, members),
              "EEAnimal is a view of gamecpp db_media.rs EeGameAnimal");
#endif
