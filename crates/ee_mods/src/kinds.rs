//! The kinds of things a script names (`unit "Battleship"`), each the rows of one db table, and which fields
//! `stats_of` and `costs_of` copy. Both lists are OpenEE64's (its tools/mod_kinds.py and tools/eedata/overlay.py), so
//! that a mod means the same in both games.

/// A script's word for the rows of a table.
#[derive(Clone, Copy, Debug)]
pub struct Kind {
    pub word: &'static str,
    pub table: &'static str,
}

/// A kind, by its place in `KINDS`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KindId(pub usize);

impl KindId {
    pub fn get(self) -> &'static Kind {
        &KINDS[self.0]
    }

    /// The kind of a table's rows; None for a table without a word.
    pub fn of(table: &str) -> Option<KindId> {
        KINDS.iter().position(|k| k.table == table).map(KindId)
    }
}

/// `civ_power` is this game's own word: OpenEE64's scripts do not reach dbcivpowers.
#[rustfmt::skip]
pub const KINDS: &[Kind] = &[
    Kind { word: "unit", table: "dbobjects" },
    Kind { word: "technology", table: "dbtechtree" },
    Kind { word: "button", table: "dbbuttons" },
    Kind { word: "graphic", table: "dbgraphics" },
    Kind { word: "sound", table: "dbsounds" },
    Kind { word: "calamity", table: "dbcalamity" },
    Kind { word: "unit_set", table: "dbunitset" },
    Kind { word: "control", table: "dbuicontrols" },
    Kind { word: "world_value", table: "dbworld" },
    Kind { word: "effect", table: "dbeffects" },
    Kind { word: "event", table: "dbevents" },
    Kind { word: "graphic_effect", table: "dbgfxeffects" },
    Kind { word: "family", table: "dbfamily" },
    Kind { word: "terrain", table: "dbterrain" },
    Kind { word: "terrain_type", table: "dbterraintype" },
    Kind { word: "background", table: "dbuiback" },
    Kind { word: "player_color", table: "dbcolortable" },
    Kind { word: "premade_civ", table: "dbpremadecivs" },
    Kind { word: "upgrade", table: "dbupgrade" },
    Kind { word: "ambient_sound", table: "dbambientsounds" },
    Kind { word: "area_effect", table: "dbareaeffect" },
    Kind { word: "hotkey", table: "dbuihotkey" },
    Kind { word: "ai_behavior", table: "dbcpbehavior" },
    Kind { word: "civ_attribute", table: "dbcivilization" },
    Kind { word: "animal", table: "dbanimals" },
    Kind { word: "form", table: "dbuiforms" },
    Kind { word: "control_event", table: "dbuicontrolevents" },
    Kind { word: "form_event", table: "dbuiformevents" },
    Kind { word: "ai_targeting", table: "dbaiunittargeting" },
    Kind { word: "cliff_terrain", table: "dbcliffterrain" },
    Kind { word: "game_variant", table: "dbgamevariant" },
    Kind { word: "music", table: "dbmusic" },
    Kind { word: "starting_resources", table: "dbstartingresources" },
    Kind { word: "to_hit", table: "dbweapontohit" },
    Kind { word: "unit_behavior", table: "dbunitbehavior" },
    Kind { word: "font", table: "dbuifonts" },
    Kind { word: "civ_power", table: "dbcivpowers" },
];

/// What a unit does in the simulation, not what it is or how it looks: `stats_of` copies these.
#[rustfmt::skip]
pub const UNIT_STATS: &[&str] = &[
    "mHitPoints", "mAttack", "mWeapon", "mAmmoType", "mRange", "mMinRange", "mReloadTime", "mLineOfSight",
    "mAreaEffect", "mAreaEffectTemplate0", "mAreaEffectTemplate1", "mAreaEffectTemplate2", "mAreaEffectTemplate3",
    "mFiringArc", "mFiresBroadside", "mFiresWhileMoving", "mCanAttackGround", "mCanFireOverWalls", "mShootsHigh",
    "mIsMelee", "mMissileDelayTime", "mAmmunition", "mUsesAmmunition", "mIsAffectedByGravity", "mCounterKind1",
    "mCounterKind2", "mCounterKind3", "mFriendlyDamageFactor", "mTargetSearchInterval", "mIsAttackUnit",
    "mIsDefenseUnit", "mShockArmor", "mArrowArmor", "mPierceArmor", "mGunArmor", "mLaserArmor", "mMissileArmor",
    "mCanUpgradeAreaEffect", "mCanUpgradeRepair", "mCanUpgradeShockArmor", "mCanUpgradePierceArmor",
    "mCanUpgradeArrowArmor", "mCanUpgradeLaserArmor", "mCanUpgradeGunArmor", "mCanUpgradeMissileArmor",
    "mCanUpgradeRange", "mUpgradeTableIndex", "mMaxVelocity", "mAcceleration", "mAngularAcceleration",
    "mMaxAngularVelocity", "mTurretMaxAngularVelocity", "mCanFly", "mFlightTime", "mCruiseAltitude", "mWaterKind",
    "mSlopeSpeedPenalty", "mCanCrossForest", "mCanMoveOnLand", "mCanMoveOnDeepWater", "mCanMoveOnRock",
    "mCanMoveOnTerrainType3", "mCanMoveOnMud", "mCanMoveOnRoughGrass", "mCanMoveOnTerrainType7", "mCanMoveOnPavement",
    "mCanMoveOnCliffs", "mCanMoveOnShallowWater", "mCanMoveOnSand", "mCanMoveInSpace", "mCommand0", "mCommand1",
    "mCommand2", "mCommand3", "mCommand4", "mCommand5", "mCommand6", "mCommand7", "mCommand8", "mAIScriptName",
    "mAIKind", "mBehavior", "mWorkRate", "mIronGatherTime", "mFarmGatherTime", "mGoldGatherTime", "mStoneGatherTime",
    "mWoodGatherTime", "mHuntGatherTime", "mForageGatherTime", "mRepairRate", "mCarryAmount", "mMaxObjectCarry",
    "mHealingPoints", "mHealDelay", "mHealRange", "mHealThreshold", "mRegeneration", "mConversionRate",
    "mConversionResistance", "mMinConversionTime", "mLeadership", "mPower", "mPowerRegeneration", "mInfluence",
    "mCloakRadius", "mIsCloakable", "mDeathSpawnType", "mHasSpecialAttack", "mTransportSize", "mTransportCapacity",
    "mLoadRange", "mUnloadRange", "mGarrisonCapacity", "mInitialGarrisonCount", "mGarrisonBonus",
    "mGarrisonTechnology", "mCanGarrison", "mCanEnterLandTransports", "mCanEnterAirTransports",
    "mCanEnterSeaTransports", "mCanEnterFortresses", "mCanEnterAirports", "mCanEnterCarriers", "mAirTrafficType",
    "mWonderBonus", "mWonderUnitSet", "mCanSetRallyPoint", "mCanDisband", "mIsObstacle", "mResourceType",
    "mResourceAmount",
];

/// A technology's costs and its time: `costs_of` copies these.
pub const TECHNOLOGY_COSTS: &[&str] = &["mCost2", "mCost3", "mCost4", "mCost5", "mCost6", "mBuildTime"];

/// The word for a table's rows (the table's name for a table no kind is of).
pub fn word_of(table: &str) -> &str {
    KINDS.iter().find(|k| k.table == table).map_or(table, |k| k.word)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::script_name;
    use ee_data::spec::{find_table, table};

    #[test]
    fn every_kind_is_a_table_and_every_copied_field_is_one_of_it() {
        assert_eq!(KINDS.len(), 37);
        for k in KINDS {
            assert!(find_table(k.table.as_bytes()).is_some_and(|t| t.name == k.table), "{}", k.table);
        }
        for (name, fields) in [("dbobjects", UNIT_STATS), ("dbtechtree", TECHNOLOGY_COSTS)] {
            for f in fields {
                assert!(table(name).find_field(f).is_some(), "{name} {f}");
            }
        }
    }

    /// No two fields of a kind may answer to one name.
    #[test]
    fn a_name_is_one_field() {
        for k in KINDS {
            let mut names: Vec<String> = table(k.table).record.fields.iter().map(|f| script_name(f.name)).collect();
            let count = names.len();
            names.sort();
            names.dedup();
            assert_eq!(names.len(), count, "{}", k.table);
        }
    }
}
