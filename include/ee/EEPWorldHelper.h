// C:\EEX\Empire Earth\Persistent\EEPWorldHelper.h (RECONSTRUCTION; layout proven: EEPWorldHelper sizeof 0x3c = its
// new-site size, ctor 0x14c151 exact in EEPWorldHelper.cpp; member names are provisional). The saved state of
// the world (RTTI EEPWorldHelper > FSPersistent; vtable 0x4422bc, tag 7). EEPWorldHelper.cpp is 0x14bd64..0x14c6b1.
// sizeof 0x3c (CreateDefault's `new`). Member types from the FSFile Read/Write overloads of Load/Save; names
// are provisional (the keys suggest some: teams, wonders to win, time of day, water level, zoom, population limit,
// game speed, victory, unit improvements, teams locked, cheat codes, town/herd id counters, carbon).
// Player/tech round 9: no vtable (an EEPersistent: Load and Save are ee_game gamecpp persist_world.rs, matched on its
// tag by gamecpp persistent.rs: the teams, world settings, id counters, Carbon flag, the running state, the chat log and the
// main game form).
#ifndef EE_EEPWORLDHELPER_H
#define EE_EEPWORLDHELPER_H

#include "rust/game/records.h"
#include "ee/EEPersistentTag.h"
class EEGameState;
class EEScenarioManager;
class EEWorld;

class EEPWorldHelper : public EEPersistent {
public:
    EEPWorldHelper();
    EEPWorldHelper(EEWorld& inWorld);

    // class static keys: guard byte 0x531c58 (bits 1..0x80), then 0x531bd0 (bits 1..0x40)

    EEScenarioManager* mScenarioManager;    // +0x08 (0; Restore hands it to the game state when set)
    // +0x0c the teams (std::vector<EETeam>): Rust's (ee_game gamecpp teams.rs)
    float mTimeOfDay;                       // +0x1c
    float mZoom;                            // +0x20
    float mGameSpeed;                       // +0x24
    unsigned long mPopulationLimit;         // +0x28
    unsigned long mNumberOfWondersToWin;    // +0x2c
    long mTownIDCounter;                    // +0x30
    unsigned short mHerdIDCounter;          // +0x34
    signed char mC36;                       // +0x36
    bool mVictoryEnabled;                   // +0x37
    bool mUnitImprovementsAllowed;          // +0x38 (true)
    bool mTeamsLocked;                      // +0x39 (true)
    bool mCheatsEnabled;                    // +0x3a (true)
    bool mUsingCarbon;                      // +0x3b (saved from 0.0xef on)
};

#endif
