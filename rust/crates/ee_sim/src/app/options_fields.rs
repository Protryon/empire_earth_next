//! The game options' plain members (`EEGameOptions`, `EEGameOptionsPlayer`; ee/EEGameOptions.h) as the records
//! the C++ classes derive from. Their bodies are ee_game's (app game_options.rs, which re-exports them); the records
//! are here so the simulation reads the options through the world's view (`WorldView::game_options`).

#![allow(non_snake_case)]

use std::os::raw::{c_long, c_ulong};

/// `EEGameOptionsPlayer`'s plain members (its name stays a C++ `UWideString`), in the class's order.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeAppOptionsPlayerFields {
    /// 0/1 human, 2 computer, 3 closed
    pub mType: c_ulong,
    pub mLoadedType: c_long,
    /// the lobby's ping meter
    pub mPing: f32,
    /// the slot index
    pub mSlot: c_ulong,
    pub mColor: c_ulong,
    pub mTeam: c_ulong,
    pub mStartingCitizens: c_ulong,
    /// a transfer in progress when > 0
    pub mTransferID: c_ulong,
    pub mIsLocal: bool,
    pub mIsReady: bool,
    pub mB36: bool,
    /// a computer slot's engine choice (ee/EECPEngine.h: 0 classic, 1 random, 2 + k the manifest's entry k)
    pub mEngine: c_ulong,
}

/// `EEGameOptions`' plain members (the slots, strings and lock stay C++), in the class's order.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeAppOptionsFields {
    pub mGameSpeed: c_ulong,
    /// 0 new game, 1 scenario, 2 saved game ... (< `load_types`)
    pub mLoadType: c_ulong,
    pub mMapSize: c_ulong,
    pub mEpochStart: c_long,
    pub mEpochEnd: c_long,
    pub mVariant: c_ulong,
    pub mResources: c_ulong,
    pub mUnitLimit: c_ulong,
    pub mWondersForVictory: c_ulong,
    pub mDifficulty: c_ulong,
    pub mCampaignChecksum: c_ulong,
    pub mVictory: bool,
    pub mLockTeams: bool,
    pub mLockSpeed: bool,
    pub mRevealMap: bool,
    pub mCheatCodes: bool,
    pub mRecordGames: bool,
    pub mAllowCustomCivs: bool,
    pub mB407: bool,
    pub mIsMultiplayer: bool,
    pub mIsScenarioGame: bool,
}
