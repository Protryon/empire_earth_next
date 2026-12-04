// EECalamityManager.h
#ifndef EE_EECALAMITYMANAGER_H
#define EE_EECALAMITYMANAGER_H
#include "lle/USingleton.h"

#include "rust/sim/game_ids.h"
#include "rust/game/records.h"
#include "rust/sim/records.h"

class EECalamityManager : public EeCalamityManagerFields, public USingleton<EECalamityManager> {
public:
    EECalamityManager() : EeCalamityManagerFields() {  }

    unsigned long GetCalamityClassCount() const { return (unsigned long)this->mCalamityClasses.mCount; }  // inline (out-of-line COMDAT 0x138e4b, 33 callers; EESETSETGameCalamity::Virtual14; provisional name)
};
#endif
