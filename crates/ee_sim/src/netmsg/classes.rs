//! The game messages' layouts on the wire: one entry per C++ class with its own codec (`EEMessage.cpp`), the members
//! in wire order after the 4-byte header. Written once from the original `ExportMessage`/`ImportMessage` bodies
//! (RUST_PLAN R5b.4); this table is now the format. `records` says which message types use each.

use crate::netmsg::schema::{Field, Kind::*, MsgClass};

pub const ADD_PATROL_POINT: &MsgClass = &MsgClass {
    name: "EEMAddPatrolPoint",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mPoint", Point2)],
    import_fields: 2,
};

pub const ADD_REMOVE_RESOURCES: &MsgClass = &MsgClass {
    name: "EEMAddRemoveResources",
    fields: &[
        Field::new("mFastSelectionID", U8),
        Field::new("mAmount", U32),
        Field::new("mPlayerID", I32),
        Field::new("mResourceType", I32),
        Field::new("mAdd", U8),
    ],
    import_fields: 5,
};

pub const ADD_UNIT_TO_SELECTED_GROUP: &MsgClass = &MsgClass {
    name: "EEMAddUnitToSelectedGroup",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mUnitID", U32)],
    import_fields: 2,
};

pub const ATTACK_GROUND: &MsgClass = &MsgClass {
    name: "EEMAttackGround",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mX", F32), Field::new("mY", F32)],
    import_fields: 3,
};

pub const ATTACK_PLAYERS: &MsgClass = &MsgClass {
    name: "EEMAttackPlayers",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mPlayerID", I32), Field::new("mAllies", U8)],
    import_fields: 3,
};

pub const ATTACK_UNIT: &MsgClass = &MsgClass {
    name: "EEMAttackUnit",
    fields: &[
        Field::new("mFastSelectionID", U8),
        Field::new("mTargetID", I32),
        Field::new("mIsQueued", Bool),
        Field::new("mIsConvert", Bool),
    ],
    import_fields: 4,
};

pub const BUILD_GATE: &MsgClass = &MsgClass {
    name: "EEMBuildGate",
    fields: &[
        Field::new("mFastSelectionID", U8),
        Field::new("mPoint", Point2),
        Field::new("mTechnology", I32),
        Field::new("mSide", I32),
        Field::new("mPlayerID", I32),
    ],
    import_fields: 5,
};

pub const BUILD_UNIT: &MsgClass = &MsgClass {
    name: "EEMBuildUnit",
    fields: &[
        Field::new("mFastSelectionID", U8),
        Field::new("mPoint", Point2),
        Field::new("mTechnology", I32),
        Field::new("mIsQueued", U8),
    ],
    import_fields: 4,
};

pub const BUILD_WALL: &MsgClass = &MsgClass {
    name: "EEMBuildWall",
    fields: &[
        Field::new("mFastSelectionID", U8),
        Field::new("mStart", Point2),
        Field::new("mEnd", Point2),
        Field::new("mTechnology", I32),
        Field::new("mPlayerID", I32),
    ],
    import_fields: 5,
};

pub const CAMERA_LOCATION_INFO: &MsgClass = &MsgClass {
    name: "EEMCameraLocationInfo",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mLocation", Vec3)],
    import_fields: 2,
};

pub const CAST_CALAMITY: &MsgClass = &MsgClass {
    name: "EEMCastCalamity",
    fields: &[
        Field::new("mFastSelectionID", U8),
        Field::new("mCasterID", I32),
        Field::new("mTargetID", I32),
        Field::new("mTileX", I32),
        Field::new("mTileY", I32),
        Field::new("mTechnology", I32),
    ],
    import_fields: 6,
};

/// the original's import stops after 2 members
pub const CHANGE_FORMATION: &MsgClass = &MsgClass {
    name: "EEMChangeFormation",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mFormationType", I32), Field::new("mB14", Bool)],
    import_fields: 2,
};

pub const CHANGE_SELECTED_UNIT_COLLISION_SPHERE: &MsgClass = &MsgClass {
    name: "EEMChangeSelectedUnitCollisionSphere",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mGrow", Bool)],
    import_fields: 2,
};

pub const CHAT: &MsgClass = &MsgClass {
    name: "EEMChat",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mPlayerID", U8), Field::new("mText", WStr)],
    import_fields: 3,
};

pub const CHEAT_CODE: &MsgClass = &MsgClass {
    name: "EEMCheatCode",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mCode", I32), Field::new("mParameter", I32)],
    import_fields: 3,
};

pub const CIV_TIMER_EXPIRED: &MsgClass = &MsgClass {
    name: "EEMCivTimerExpired",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mIsWarning", U8)],
    import_fields: 2,
};

pub const CIV_UPGRADES: &MsgClass = &MsgClass {
    name: "EEMCivUpgrades",
    fields: &[
        Field::new("mFastSelectionID", U8),
        Field::new("mPlayerID", U8),
        Field::new("mNameString", I32),
        Field::new("mUpgrades", Records8(4)),
        Field::new("mCivName", WStr),
    ],
    import_fields: 5,
};

pub const CLEAR_AIRPORT_COMMANDS: &MsgClass =
    &MsgClass { name: "EEMClearAirportCommands", fields: &[Field::new("mFastSelectionID", U8)], import_fields: 1 };

pub const DISBAND: &MsgClass =
    &MsgClass { name: "EEMDisband", fields: &[Field::new("mFastSelectionID", U8)], import_fields: 1 };

pub const DROPOFF_RESOURCE: &MsgClass = &MsgClass {
    name: "EEMDropoffResource",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mDropoffID", I32)],
    import_fields: 2,
};

pub const END_CINEMATIC: &MsgClass = &MsgClass {
    name: "EEMEndCinematic",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mF10", F32)],
    import_fields: 2,
};

pub const ENTER_SHIFT_MODE: &MsgClass = &MsgClass {
    name: "EEMEnterShiftMode",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mGameTime", I32)],
    import_fields: 2,
};

pub const EXCHANGE_RESOURCES: &MsgClass = &MsgClass {
    name: "EEMExchangeResources",
    fields: &[
        Field::new("mFastSelectionID", U8),
        Field::new("mIsSell", U8),
        Field::new("mResourceType", I32),
        Field::new("mFiveTimes", U8),
    ],
    import_fields: 4,
};

pub const EXIT_SHIFT_MODE: &MsgClass = &MsgClass {
    name: "EEMExitShiftMode",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mGameTime", I32)],
    import_fields: 2,
};

pub const EXPLORE: &MsgClass =
    &MsgClass { name: "EEMExplore", fields: &[Field::new("mFastSelectionID", U8)], import_fields: 1 };

pub const FULL_GAME_OPTIONS: &MsgClass = &MsgClass {
    name: "EEMFullGameOptions",
    fields: &[
        Field::new("mFastSelectionID", U8),
        Field::new("mAllowCustomCivs", Bool),
        Field::new("mB53", Bool),
        Field::new("mCheatCodes", Bool),
        Field::new("mDifficulty", I32),
        Field::new("mEpochEnd", I32),
        Field::new("mGameSpeed", I32),
        Field::new("mLoadType", I32),
        Field::new("mVariant", I32),
        Field::new("mLockSpeed", Bool),
        Field::new("mLockTeams", Bool),
        Field::new("mMapSize", I32),
        Field::new("mRecordGames", Bool),
        Field::new("mResources", I32),
        Field::new("mRevealMap", Bool),
        Field::new("mEpochStart", I32),
        Field::new("mUnitLimit", I32),
        Field::new("mVictory", Bool),
        Field::new("mWondersForVictory", I32),
        Field::new("mMapType", WStr),
        Field::new("mLockDifficulty", Bool), // port: Lock Difficulty, after the original's members
    ],
    import_fields: 21,
};

pub const FULL_PLAYER_INFORMATION: &MsgClass = &MsgClass {
    name: "EEMFullPlayerInformation",
    fields: &[
        Field::new("mFastSelectionID", U8),
        Field::new("mSlot", I32),
        Field::new("mSlotType", I32),
        Field::new("mLoadedType", I32),
        Field::new("mName", WStr),
        Field::new("mPing", F32),
        Field::new("mColor", I32),
        Field::new("mTeam", I32),
        Field::new("mCitizenBonus", I32),
        Field::new("mIsReady", Bool),
        Field::new("mIsLocal", Bool),
        Field::new("mB42", Bool),
        Field::new("mEngine", I32),
        Field::new("mComputerDifficulty", I32),
    ],
    import_fields: 14,
};

pub const GAME_OPTIONS: &MsgClass = &MsgClass {
    name: "EEMGameOptions",
    fields: &[
        Field::new("mFastSelectionID", U8),
        Field::new("mOption", I32),
        Field::new("mValue", U32),
        Field::new("mMapType", WStr),
    ],
    import_fields: 4,
};

pub const GAME_RESTARTING: &MsgClass =
    &MsgClass { name: "EEMGameRestarting", fields: &[Field::new("mFastSelectionID", U8)], import_fields: 1 };

pub const GAME_SPEED: &MsgClass = &MsgClass {
    name: "EEMGameSpeed",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mSpeed", F32)],
    import_fields: 2,
};

pub const GATHER_RESOURCE: &MsgClass = &MsgClass {
    name: "EEMGatherResource",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mTargetID", I32), Field::new("mIsQueued", Bool)],
    import_fields: 3,
};

pub const GO_FANATIC: &MsgClass =
    &MsgClass { name: "EEMGoFanatic", fields: &[Field::new("mFastSelectionID", U8)], import_fields: 1 };

pub const HACK_A_NEW_UNIT: &MsgClass = &MsgClass {
    name: "EEMHackANewUnit",
    fields: &[
        Field::new("mFastSelectionID", U8),
        Field::new("mUnitType", I32),
        Field::new("mPoint", Point2),
        Field::new("mPlayerID", U8),
    ],
    import_fields: 4,
};

pub const HALT_SELECTED_GROUP: &MsgClass =
    &MsgClass { name: "EEMHaltSelectedGroup", fields: &[Field::new("mFastSelectionID", U8)], import_fields: 1 };

pub const HEAL_UNIT: &MsgClass = &MsgClass {
    name: "EEMHealUnit",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mTargetID", I32)],
    import_fields: 2,
};

pub const IMMEDIATE_CARGO_UNLOAD: &MsgClass = &MsgClass {
    name: "EEMImmediateCargoUnload",
    fields: &[
        Field::new("mFastSelectionID", U8),
        Field::new("mTransportID", I32),
        Field::new("mCargoID", I32),
        Field::new("mB18", Bool),
    ],
    import_fields: 4,
};

pub const IMPROVE_UNIT: &MsgClass = &MsgClass {
    name: "EEMImproveUnit",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mUnitID", I32), Field::new("mImprovement", I32)],
    import_fields: 3,
};

pub const IN_GAME_CHAT: &MsgClass = &MsgClass {
    name: "EEMInGameChat",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mText", WStr)],
    import_fields: 2,
};

pub const INCREMENT_EPIC: &MsgClass =
    &MsgClass { name: "EEMIncrementEpic", fields: &[Field::new("mFastSelectionID", U8)], import_fields: 1 };

pub const INCREMENT_RALLY_TIMER: &MsgClass = &MsgClass {
    name: "EEMIncrementRallyTimer",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mGoalQueue", U8)],
    import_fields: 2,
};

pub const JIT_MANUFACTURING: &MsgClass =
    &MsgClass { name: "EEMJITManufacturing", fields: &[Field::new("mFastSelectionID", U8)], import_fields: 1 };

pub const KILL_UNIT: &MsgClass = &MsgClass {
    name: "EEMKillUnit",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mAllUnits", U8)],
    import_fields: 2,
};

pub const LAG_STATUS: &MsgClass = &MsgClass {
    name: "EEMLagStatus",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mStatus", U16), Field::new("mLagWarning", U8)],
    import_fields: 3,
};

pub const LOAD_GARRISON: &MsgClass = &MsgClass {
    name: "EEMLoadGarrison",
    fields: &[
        Field::new("mFastSelectionID", U8),
        Field::new("mGarrisonID", I32),
        Field::new("mUnitID", I32),
        Field::new("mB18", U8),
    ],
    import_fields: 4,
};

pub const LOAD_MAIN_SCREEN: &MsgClass = &MsgClass {
    name: "EEMLoadMainScreen",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mB10", U8)],
    import_fields: 2,
};

pub const LOAD_MAIN_SCREEN_RESPONSE: &MsgClass = &MsgClass {
    name: "EEMLoadMainScreenResponse",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mSlot", U8), Field::new("mPlayerID", U8)],
    import_fields: 3,
};

pub const LOAD_OR_SAVE_GAME: &MsgClass = &MsgClass {
    name: "EEMLoadOrSaveGame",
    fields: &[
        Field::new("mFastSelectionID", U8),
        Field::new("mIsLoad", U8),
        Field::new("mIsQuiet", Bool),
        Field::new("mTick", I32),
        Field::new("mTime", I32),
        Field::new("mIsAutoSave", U8),
        Field::new("mWaitMessageID", U32),
        Field::new("mFileName", WStr),
    ],
    import_fields: 8,
};

pub const LOAD_OR_SAVE_GAME_RESPONSE: &MsgClass = &MsgClass {
    name: "EEMLoadOrSaveGameResponse",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mTick", I32)],
    import_fields: 2,
};

pub const LOAD_PERCENT: &MsgClass = &MsgClass {
    name: "EEMLoadPercent",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mSlot", I32), Field::new("mPercent", U32)],
    import_fields: 3,
};

pub const LOAD_TRANSPORT: &MsgClass = &MsgClass {
    name: "EEMLoadTransport",
    fields: &[
        Field::new("mFastSelectionID", U8),
        Field::new("mTransportID", I32),
        Field::new("mPassengerID", I32),
        Field::new("mB18", U8),
    ],
    import_fields: 4,
};

pub const LOAD_UNIT_DATA: &MsgClass = &MsgClass {
    name: "EEMLoadUnitData",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mUnitType", I32), Field::new("mB14", U8)],
    import_fields: 3,
};

pub const LOCK_UNLOCK: &MsgClass = &MsgClass {
    name: "EEMLockUnlock",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mIsLocked", Bool)],
    import_fields: 2,
};

pub const MAKE_WORLD_VISIBLE: &MsgClass =
    &MsgClass { name: "EEMMakeWorldVisible", fields: &[Field::new("mFastSelectionID", U8)], import_fields: 1 };

pub const MIGRATION_SLOT_INFO: &MsgClass = &MsgClass {
    name: "EEMMigrationSlotInfo",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mPlayerID", U8), Field::new("mSlot", U8)],
    import_fields: 3,
};

pub const PACK_UNPACK: &MsgClass = &MsgClass {
    name: "EEMPackUnpack",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mPack", Bool)],
    import_fields: 2,
};

pub const PATH_TO: &MsgClass = &MsgClass {
    name: "EEMPathTo",
    fields: &[
        Field::new("mFastSelectionID", U8),
        Field::new("mFacing", F32),
        Field::new("mX", F32),
        Field::new("mY", F32),
        Field::new("mIsForcedMove", Bool),
        Field::new("mIsRotating", Bool),
        Field::new("mIsQueued", Bool),
        Field::new("mUseGroupMovement", Bool),
    ],
    import_fields: 8,
};

pub const PATROL: &MsgClass = &MsgClass {
    name: "EEMPatrol",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mTargetID", I32)],
    import_fields: 2,
};

pub const PAY_TRIBUTE: &MsgClass = &MsgClass {
    name: "EEMPayTribute",
    fields: &[
        Field::new("mFastSelectionID", U8),
        Field::new("mFood", U32),
        Field::new("mGold", U32),
        Field::new("mIron", U32),
        Field::new("mStone", U32),
        Field::new("mWood", U32),
        Field::new("mReceiver", U8),
    ],
    import_fields: 7,
};

pub const PLAYER_INFORMATION: &MsgClass = &MsgClass {
    name: "EEMPlayerInformation",
    fields: &[
        Field::new("mFastSelectionID", U8),
        Field::new("mValue", U32),
        Field::new("mField", I32),
        Field::new("mPing", F32),
        Field::new("mSlot", I32),
    ],
    import_fields: 5,
};

pub const PLAYER_SLOT_INFO: &MsgClass = &MsgClass {
    name: "EEMPlayerSlotInfo",
    fields: &[
        Field::new("mFastSelectionID", U8),
        Field::new("mPlayerID", U8),
        Field::new("mSlot", U8),
        Field::new("mIsBehindFirewall", Bool),
        Field::new("mAddress", WStr),
    ],
    import_fields: 5,
};

pub const RECORD_FRAMES: &MsgClass = &MsgClass {
    name: "EEMRecordFrames",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mSlowPlayback", Bool)],
    import_fields: 2,
};

pub const REMOVE_IMPROVEMENT: &MsgClass = &MsgClass {
    name: "EEMRemoveImprovement",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mUnitID", I32), Field::new("mImprovement", I32)],
    import_fields: 3,
};

pub const REMOVE_TECHNOLOGY: &MsgClass = &MsgClass {
    name: "EEMRemoveTechnology",
    fields: &[
        Field::new("mFastSelectionID", U8),
        Field::new("mUnitID", I32),
        Field::new("mTechnology", I32),
        Field::new("mToggleJITManufacturing", Bool),
        Field::new("mFiveTimes", Bool),
    ],
    import_fields: 5,
};

pub const REMOVE_UNIT_FROM_SELECTED_GROUP: &MsgClass = &MsgClass {
    name: "EEMRemoveUnitFromSelectedGroup",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mUnitID", I32)],
    import_fields: 2,
};

pub const REPAIR_UNIT: &MsgClass = &MsgClass {
    name: "EEMRepairUnit",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mTargetID", I32), Field::new("mIsQueued", Bool)],
    import_fields: 3,
};

pub const REPLANT_FARMS: &MsgClass = &MsgClass {
    name: "EEMReplantFarms",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mFarmID", I32)],
    import_fields: 2,
};

pub const REPORT_STATISTICS: &MsgClass = &MsgClass {
    name: "EEMReportStatistics",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mL10", I32), Field::new("mL14", I32)],
    import_fields: 3,
};

pub const RESEARCH_TECHNOLOGY: &MsgClass = &MsgClass {
    name: "EEMResearchTechnology",
    fields: &[
        Field::new("mFastSelectionID", U8),
        Field::new("mBuildingID", I32),
        Field::new("mTechnology", I32),
        Field::new("mFiveTimes", Bool),
    ],
    import_fields: 4,
};

pub const RESIGN: &MsgClass =
    &MsgClass { name: "EEMResign", fields: &[Field::new("mFastSelectionID", U8)], import_fields: 1 };

pub const RETURN_TO_BASE: &MsgClass = &MsgClass {
    name: "EEMReturnToBase",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mBaseID", I32), Field::new("mKeepFlightTime", Bool)],
    import_fields: 3,
};

pub const SAVED_GROUP_ADD_SELECTION: &MsgClass = &MsgClass {
    name: "EEMSavedGroupAddSelection",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mGroup", U8)],
    import_fields: 2,
};

pub const SAVED_GROUP_CLEAR: &MsgClass = &MsgClass {
    name: "EEMSavedGroupClear",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mGroup", U8)],
    import_fields: 2,
};

pub const SAVED_GROUP_CREATE: &MsgClass = &MsgClass {
    name: "EEMSavedGroupCreate",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mGroup", U8)],
    import_fields: 2,
};

pub const SAVED_GROUP_SELECT: &MsgClass = &MsgClass {
    name: "EEMSavedGroupSelect",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mGroup", U8), Field::new("mFlag", Bool)],
    import_fields: 3,
};

pub const SCRAMBLE_AIRCRAFT: &MsgClass = &MsgClass {
    name: "EEMScrambleAircraft",
    fields: &[
        Field::new("mFastSelectionID", U8),
        Field::new("mX", I32),
        Field::new("mY", I32),
        Field::new("mUnitID", I32),
    ],
    import_fields: 4,
};

pub const SELECT_CUSTOM_PLAYER_FOR_CHAT: &MsgClass = &MsgClass {
    name: "EEMSelectCustomPlayerForChat",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mPlayerID", I32), Field::new("mIsSelected", Bool)],
    import_fields: 3,
};

pub const SELECT_PATROL_GROUP: &MsgClass = &MsgClass {
    name: "EEMSelectPatrolGroup",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mUnitID", I32)],
    import_fields: 2,
};

pub const SELECT_PLAYER_CHAT_TYPE: &MsgClass = &MsgClass {
    name: "EEMSelectPlayerChatType",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mChatType", I32)],
    import_fields: 2,
};

pub const SELECT_THESE_UNITS: &MsgClass = &MsgClass {
    name: "EEMSelectTheseUnits",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mUnitIDs", Records32(4))],
    import_fields: 2,
};

pub const SELECT_UNIT: &MsgClass = &MsgClass {
    name: "EEMSelectUnit",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mUnitID", U32)],
    import_fields: 2,
};

pub const SELECT_UNITS: &MsgClass = &MsgClass {
    name: "EEMSelectUnits",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mBufferSize", U8), Field::new("mBuffer", Blob)],
    import_fields: 3,
};

pub const SELF_DESTRUCT: &MsgClass =
    &MsgClass { name: "EEMSelfDestruct", fields: &[Field::new("mFastSelectionID", U8)], import_fields: 1 };

pub const SEND_FLARE: &MsgClass = &MsgClass {
    name: "EEMSendFlare",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mX", I32), Field::new("mY", I32)],
    import_fields: 3,
};

pub const SET_AIRPORT_COMMAND: &MsgClass = &MsgClass {
    name: "EEMSetAirportCommand",
    fields: &[
        Field::new("mFastSelectionID", U8),
        Field::new("mPoint", Point2),
        Field::new("mCommand", I32),
        Field::new("mTargetID", I32),
        Field::new("mIsQueued", U8),
    ],
    import_fields: 5,
};

pub const SET_DIPLOMATIC_STANCE: &MsgClass = &MsgClass {
    name: "EEMSetDiplomaticStance",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mPlayerID", I32), Field::new("mStance", I32)],
    import_fields: 3,
};

pub const SET_RALLY_GOAL: &MsgClass = &MsgClass {
    name: "EEMSetRallyGoal",
    fields: &[
        Field::new("mFastSelectionID", U8),
        Field::new("mPoint", Point2),
        Field::new("mTargetID", I32),
        Field::new("mBuildingID", I32),
        Field::new("mIsQueued", U8),
    ],
    import_fields: 5,
};

pub const SET_UNIT_BEHAVIOR: &MsgClass = &MsgClass {
    name: "EEMSetUnitBehavior",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mBehavior", I32)],
    import_fields: 2,
};

pub const SET_WATER_LEVEL: &MsgClass = &MsgClass {
    name: "EEMSetWaterLevel",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mB10", U8)],
    import_fields: 2,
};

pub const SMART_FARMERS: &MsgClass = &MsgClass {
    name: "EEMSmartFarmers",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mTargetID", I32), Field::new("mIsQueued", U8)],
    import_fields: 3,
};

pub const SNAP_TO_DAYLIGHT: &MsgClass =
    &MsgClass { name: "EEMSnapToDaylight", fields: &[Field::new("mFastSelectionID", U8)], import_fields: 1 };

pub const START_LOADING: &MsgClass = &MsgClass {
    name: "EEMStartLoading",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mNumHumanPlayers", U8), Field::new("mSeed", I32)],
    import_fields: 3,
};

pub const START_LOADING_RESPONSE: &MsgClass = &MsgClass {
    name: "EEMStartLoadingResponse",
    fields: &[
        Field::new("mFastSelectionID", U8),
        Field::new("mSlot", U8),
        Field::new("mPlayerID", U8),
        Field::new("mLobbySlot", U8),
    ],
    import_fields: 4,
};

pub const STOP_ACTIVE_GROUP: &MsgClass =
    &MsgClass { name: "EEMStopActiveGroup", fields: &[Field::new("mFastSelectionID", U8)], import_fields: 1 };

pub const TOGGLE_COLLISION_DETECTION: &MsgClass = &MsgClass {
    name: "EEMToggleCollisionDetection",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mDivisor", I32), Field::new("mL14", I32)],
    import_fields: 3,
};

pub const TOGGLE_DAY_NIGHT: &MsgClass =
    &MsgClass { name: "EEMToggleDayNight", fields: &[Field::new("mFastSelectionID", U8)], import_fields: 1 };

pub const UNLOAD_TRANSPORT: &MsgClass = &MsgClass {
    name: "EEMUnloadTransport",
    fields: &[
        Field::new("mFastSelectionID", U8),
        Field::new("mUnitID", I32),
        Field::new("mX", I32),
        Field::new("mY", I32),
    ],
    import_fields: 4,
};

pub const UNSELECT_ALL_UNITS: &MsgClass =
    &MsgClass { name: "EEMUnselectAllUnits", fields: &[Field::new("mFastSelectionID", U8)], import_fields: 1 };

pub const UPDATE_PING_STAT: &MsgClass = &MsgClass {
    name: "EEMUpdatePingStat",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mSlot", U8), Field::new("mPing", F32)],
    import_fields: 3,
};

pub const ZOOM_INFO: &MsgClass = &MsgClass {
    name: "EEMZoomInfo",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mZoom", F32)],
    import_fields: 2,
};

/// port: a computer player's AI and own difficulty changed in the game (the lobby's engine choice,
/// `EEGameOptionsPlayer::mEngine`; a gameoptions.yaml `difficulties` index)
pub const COMPUTER_AI: &MsgClass = &MsgClass {
    name: "EEMComputerAI",
    fields: &[
        Field::new("mFastSelectionID", U8),
        Field::new("mPlayerID", I32),
        Field::new("mEngine", I32),
        Field::new("mDifficulty", I32),
    ],
    import_fields: 4,
};

/// port: a mod's command, as `ee_data::mod_commands::ModCommand` writes it
pub const MOD_COMMAND: &MsgClass = &MsgClass {
    name: "EEMModCommand",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mCommand", Records32(1))],
    import_fields: 2,
};

/// port: the lengths of a scenario's voices, as `scenario::shared_messages::Voice` writes them
pub const VOICE_LENGTHS: &MsgClass = &MsgClass {
    name: "EEMVoiceLengths",
    fields: &[Field::new("mFastSelectionID", U8), Field::new("mVoices", Records32(1))],
    import_fields: 2,
};
