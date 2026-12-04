// C:\EEX\Empire Earth\Empire Earth\EEGameOptions.h (RECONSTRUCTION; file name inferred, from __FILE__
// "EEGameOptions.cpp" at 0x12f6d8). The options of the game being set up in the lobby:
// 16 player slots, four strings, a read/write lock and the game settings. EEGameOptions.cpp: the slot ctor 0x12f4dd
// and operator= 0x12f526 (out of line), the ctor 0x12f6d8 (CreateReadWriteLock assert, line 0x130).
// The game's instance is gGameOptions (0x53125c; 66 field references). sizeof >= 0x40c. Field names are provisional:
// the lobby events (0x1d9dcf..0x1e0e1b) name the setting fields after the EEMGameOptions option they send.
// Requires lle/TSScheduler.h (TSReadWriteLock).
#ifndef EE_EEGAMEOPTIONS_H
#define EE_EEGAMEOPTIONS_H

#include "rust/sim/records.h"

class TSReadWriteLock;

// One player slot (0x38 bytes in the original). Ctor 0x12f4dd: mType = mU04 = 3, mName = "", the rest 0, mB36 = true.
// The game's load types (EEGameOptions::mLoadType: new game, scenario, saved game, editor map, campaign scenario,
// campaign game; behaviour in code: EEGameState::Create, EEWorld). The lobby's option lists are data
// (gameoptions.yaml); these are not.
static const unsigned long kLoadTypeCount = 6;

// The slot's plain members are EeAppOptionsPlayerFields (rust/sim/records.h; ee_sim app options_fields.rs: mType, mLoadedType,
// mPing, mSlot, mColor, mTeam, mStartingCitizens, mTransferID, mIsLocal, mIsReady, mB36, mEngine), the base of the
// class; the name stays here. The bodies are Rust (EEGameOptions.cpp).
class EEGameOptionsPlayer : public EeAppOptionsPlayerFields {
public:
    EEGameOptionsPlayer();
    EEGameOptionsPlayer& operator=(const EEGameOptionsPlayer& inOther)   // 0x12f526 (every member)
    {
        static_cast<EeAppOptionsPlayerFields&>(*this) = inOther;
        this->mName = inOther.mName;
        return *this;
    }

    UWideString mName;                      // +0x08 in the original
};

// The options' plain members are EeAppOptionsFields (rust/sim/records.h; ee_sim app options_fields.rs: mGameSpeed (option 10),
// mLoadType (0 new game, 1 scenario, 2 saved game ...; < kLoadTypeCount), mMapSize (1), mEpochStart (4), mEpochEnd
// (5), mVariant (8), mResources (3), mUnitLimit (6), mWondersForVictory (7), mDifficulty (9), mCampaignChecksum,
// mVictory (17), mLockTeams (14), mLockSpeed (15), mRevealMap (13), mCheatCodes (16), mRecordGames (11),
// mAllowCustomCivs (12), mB407, mIsMultiplayer, mIsScenarioGame (gWorld+0x519: the options menu hides Resign)), the
// base of the class; the slots, strings and lock stay here. The constructors, operator=, SetDefaults, Load and Save
// are Rust over the limits record and the file's host (EEGameOptions.cpp).
class EEGameOptions : public EeAppOptionsFields {
public:
    // Creates default game options (random epochs, normal speed and map size, unit limit 50, three wonders to win)
    // with sixteen empty player slots (ee_game gamecpp options.rs; the limits, the strings and the slots)
    EEGameOptions();
    // Creates a copy of other game options, with its own lock (the copy keeps the defaults' mB407: operator= leaves it)
    // 0x12f818 (also asserts on CreateReadWriteLock: user-written)
    EEGameOptions(const EEGameOptions& inOther);
    ~EEGameOptions();                       // 0x12f892 (out of line: the lobby's GameType calls it)
    EEGameOptions& operator=(const EEGameOptions& inOther);
    // (Load and Save, the options and the sixteen slots of a saved game: ee_game gamecpp ee_gamecpp_options_load and
    // ee_gamecpp_options_save, called directly)

    EEGameOptionsPlayer mPlayers[16];       // +0x000
    UWideString mCampaignName;              // +0x380
    UWideString mScenarioName;              // +0x394
    UWideString mMapType;                   // +0x3a8 option 2 (the map script name; also the file the lobby loads)
    UWideString mMapName;                   // +0x3bc
    TSReadWriteLock* mLock;                 // +0x3d0
};

#endif
