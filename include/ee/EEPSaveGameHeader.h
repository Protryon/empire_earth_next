// C:\EEX\Empire Earth\Persistent\EEPSaveGameHeader.h (RECONSTRUCTION; provisional names). The header of a
// saved game: name, description, save version, the game options, the scenario's media strings. EEPSaveGameHeader.cpp
// is 0x14b7a5..0x14bd64 (vtable 0x4422a8: FSRestorable's four slots). sizeof 0x500. Names are provisional (the keys
// and the default name strings give some). Player/tech round 9: no vtable (never a registered persistent: Rust's
// save and load call its bodies, ee_game gamecpp persist_parts.rs).
// Requires lle/LowLevelEngine.h, ee/EEGameOptions.h, ee/EESMMediaStrings.h, <vector>.
#ifndef EE_EEPSAVEGAMEHEADER_H
#define EE_EEPSAVEGAMEHEADER_H

#include "ee/EEGameOptions.h"
#include "ee/EESMMediaStrings.h"
#include "rust/game/records.h"
// Player/tech round 10: the strings and numbers are its first base, the record EeGameSaveHeaderFields (ee_game gamecpp
// persist_parts.rs: mName "Load game name", mDescription, mMajorVersion, mMinorVersion, mPlayerNames, mDate, mL4E4,
// mNumPlayers 3, mChecksum), which the Rust load and save read and write in place.
// Player/tech round 13: a Rust allocation (ee_gamecpp_hdr_new / ee_gamecpp_hdr_delete, persist_parts.rs HeaderM).
class EEPSaveGameHeader : public EeGameSaveHeaderFields {
public:
    EEPSaveGameHeader() = delete;
    ~EEPSaveGameHeader() = delete;
    EEPSaveGameHeader(const EEPSaveGameHeader&) = delete;
    // (Load 0x14b993 and LoadFromFile are ee_game gamecpp persist_parts.rs ee_gamecpp_hdr_load*, their callers Rust)

    // inline accessors (the SCL load event's inline budget needs these five expansions; provisional names)
    void SetMajorVersion(unsigned long inVersion) { this->mMajorVersion = inVersion; }
    void SetMinorVersion(unsigned long inVersion) { this->mMinorVersion = inVersion; }

    EEGameOptions mGameOptions;             // +0x2c
    EESMMediaStrings mMediaStrings;         // +0x438
};

#endif
