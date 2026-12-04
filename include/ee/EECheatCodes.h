// EECheatCodes.h
#ifndef EE_EECHEATCODES_H
#define EE_EECHEATCODES_H
#include "rust/game/records.h"
#include "rust/sim/app.h"
#include "rust/game/gamecpp.h"   // ee_gamecpp_cheats_new, _parse (ee_game gamecpp cheats.rs)
struct EeAppCheats;   // rust/ee_app.h

class EECheatCodes {                        // RTTI, vtable 0x441ee4 (one slot), sizeof 0x1c, ctor 0x12a54a (port: no vtable;
public:
    ~EECheatCodes() { ee_app_cheats_free(this->mRust); }
    EECheatCodes() : mRust(ee_gamecpp_cheats_new()) {}
    EeAppCheats* mRust;
};

extern EECheatCodes* gCheatCodes;
#endif
