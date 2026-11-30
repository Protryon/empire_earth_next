// C:\EEX\Empire Earth\Empire Earth\EECheatCodes.h (RECONSTRUCTION; file name inferred).
// The cheat-code parser (RTTI EECheatCodes; cluster 0x12a54a; "gCheatCodes != NULL" assert). Names are provisional.
#ifndef EE_EECHEATCODES_H
#define EE_EECHEATCODES_H

#include "rust/game/records.h"
#include "rust/sim/app.h"
#include "rust/game/gamecpp.h"   // ee_gamecpp_cheats_new, _parse (ee_game gamecpp cheats.rs)
struct EeAppCheats;   // rust/ee_app.h

class EECheatCodes {                        // RTTI, vtable 0x441ee4 (one slot), sizeof 0x1c, ctor 0x12a54a (port: no vtable;
                                            // mRust at 0: ee_game gamecpp cheats.rs reads it there)
public:
    // Destroys the cheat code table
    // (??_G 0x12a589; port: not virtual, no class derives from it)
    ~EECheatCodes() { ee_app_cheats_free(this->mRust); }
    // 0x12b5d6: looks the chat line up; outCode 0 when it is no cheat
    // Parses a chat line: "goto x y" and "find [player] id" move the camera; otherwise strips a trailing number as
    // the parameter and looks the rest up as a cheat code
    void ParseCheatCode(const UWideString& inText, long& outCode, long& outParameter)
    {
        ee_gamecpp_cheats_parse(this->mRust, (const char*)inText, &outCode, &outParameter);
    }
    // Creates the cheat code table from the string resources
    EECheatCodes() : mRust(ee_gamecpp_cheats_new()) {}
    // port: the original's table (map<UWideString, long> mCodes at +0x04, map<long, bool> mIsSinglePlayerOnly at
    // +0x10), its members' bodies and the dispatch are ee_app cheats.rs (EECheatCodes.cpp is their host)
    EeAppCheats* mRust;
};

extern EECheatCodes* gCheatCodes;

#endif
