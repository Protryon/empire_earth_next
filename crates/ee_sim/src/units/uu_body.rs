//! The unit utilities' bodies over their C++ statements (the units' lane, round 7; were
//! EEFOFindNewTargetNearOldTarget.cpp): `EEConvertUnit` (with the adaptation power's grant and its upgrade text,
//! `EEFn24E68F`), `EEReplaceUnit`, `EEMakeUnitCopy`, `EEMakeBuilding`, `EEReplaceQueuedTechnology`, `EEWorkFarm`,
//! `EERetargetAttack`, `EEFindNewTargetNearOld`, `EEGetHelicopterPriestDestination`, `EEUpdateUnitTile`,
//! `EEGetWaitingGatherer`, `EEUpgradeHitPoints` and its functor's `Apply`, `EEForEachUnitOf`,
//! `EEForEachPlayersUnit`, `EEMovePassengers`, `EETakeOverLoad`, `EEGetPlayerClassGraphic`, `EEFindTargetNear`,
//! `EEFindNearbyTarget`, `EECanBallisticHit`, `EECanPriestConvert`, the space walls' energy walls,
//! `EEHasCivilizationUpgrade`. The simulation answers [`UbHost::ub`] in the original order. The
//! choices, loops and arithmetic are here. `a`, `b` objects (a unit as its `EEUnit*`), `c`, `d`, `e` values, `f`
//! floats in and out.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::units::uu_note::Note;
use crate::world::unit_class_fields::GraphicEffectHandle;

// ---- the statements (`op`; the answer)
/// `gWorld.mPlayers[c]`
pub const EE_UNITS_UB_PLAYER_AT: i32 = 1;
/// unit `a`'s `GetComplexUnit()->mIsBuilt`
pub const EE_UNITS_UB_IS_BUILT: i32 = 5;
/// `gWorld.GetCurrentPlayer()`
pub const EE_UNITS_UB_CURRENT_PLAYER: i32 = 22;
/// the bits of `(float)unit a's GetHitPoints() / (float)its mStats->mMaxHitPoints`
pub const EE_UNITS_UB_HIT_FRACTION: i32 = 28;
/// unit `a`'s `GetPlayer()->DeselectUnit(GetComplexUnit())`
pub const EE_UNITS_UB_DESELECT: i32 = 29;
/// unit `a`'s `GetPlayer()->mGroups[c]->Contains(GetComplexUnit())`
pub const EE_UNITS_UB_GROUP_CONTAINS: i32 = 30;
/// unit `a`'s `GetPlayer()->mGroups[c]->RemoveUnit(GetComplexUnit())`
pub const EE_UNITS_UB_GROUP_REMOVE: i32 = 31;
/// player `a`'s `SetUnitClassMedia(unit b's GetUnitClass()->mUnitType, 0x7f)`
pub const EE_UNITS_UB_SET_CLASS_MEDIA: i32 = 32;
/// player `a`'s `UnloadUnitClassMedia(unit b's GetUnitClass()->mUnitType)`
pub const EE_UNITS_UB_UNLOAD_CLASS_MEDIA: i32 = 33;
/// unit `a`'s `GetComplexUnit()`
pub const EE_UNITS_UB_COMPLEX_OF: i32 = 34;
/// complex unit `a`'s `StartAction(c)`
pub const EE_UNITS_UB_START_ACTION: i32 = 39;
/// complex unit `a`'s `GetBuildQueueSize()`
pub const EE_UNITS_UB_BUILD_QUEUE_SIZE: i32 = 40;
/// complex unit `a`'s `mBuildQueue.clear()`
pub const EE_UNITS_UB_BUILD_QUEUE_CLEAR: i32 = 41;
/// `gPhysics->QueueUnitSwap(complex a, complex b)`
pub const EE_UNITS_UB_QUEUE_SWAP: i32 = 45;
/// complex unit `a`'s `mPreviousPart`
pub const EE_UNITS_UB_PREVIOUS_PART: i32 = 46;
/// complex unit `a`'s `ClearAllGoalQueues()`
pub const EE_UNITS_UB_CLEAR_ALL_GOAL_QUEUES: i32 = 48;
/// complex unit `a`'s `ClearBuildTargets()`
pub const EE_UNITS_UB_CLEAR_BUILD_TARGETS: i32 = 49;
/// complex unit `a`'s `PlayEffect(c)`
pub const EE_UNITS_UB_PLAY_EFFECT: i32 = 50;
/// complex unit `a`'s `mProductionTime`
pub const EE_UNITS_UB_PRODUCTION_TIME: i32 = 51;
/// complex unit `a`'s `mProductionTime = 0`
pub const EE_UNITS_UB_CLEAR_PRODUCTION_TIME: i32 = 52;
/// class `a`'s `ActionChanged(complex b)`
pub const EE_UNITS_UB_ACTION_CHANGED: i32 = 53;
/// complex unit `a`'s `Kill(c & 1, c & 2, c & 4)`
pub const EE_UNITS_UB_KILL: i32 = 54;
/// player `a`'s `mSavedGroups.Reset(c, 1)`
pub const EE_UNITS_UB_STATS_RESET: i32 = 55;
/// `EEAddDeadUnitStatistic(complex a)`
pub const EE_UNITS_UB_ADD_DEAD_STATISTIC: i32 = 56;
/// unit `a`'s `GetPlayer()->mSavedGroups.Lower(c, 1)`
pub const EE_UNITS_UB_UNIT_STATS_LOWER: i32 = 57;
/// unit `a`'s `GetPlayer()->mSavedGroups.Reset(c, 1)`
pub const EE_UNITS_UB_UNIT_STATS_RESET: i32 = 58;
/// unit `a`'s `GetTileX()`
pub const EE_UNITS_UB_TILE_X: i32 = 62;
/// unit `a`'s `GetTileY()`
pub const EE_UNITS_UB_TILE_Y: i32 = 63;
/// unit `a`'s `IsFoundation()`
pub const EE_UNITS_UB_IS_FOUNDATION: i32 = 64;
/// class `a`'s `CreateUnit(c, d, e, b != 0, NULL)`
pub const EE_UNITS_UB_CREATE_UNIT: i32 = 65;
/// unit `a`'s `mTileNode`
pub const EE_UNITS_UB_TILE_NODE: i32 = 67;
/// unit `a`'s `SetHitPoints(c)`
pub const EE_UNITS_UB_SET_HIT_POINTS: i32 = 69;
/// unit `a`'s `mStats->mMaxHitPoints`
pub const EE_UNITS_UB_MAX_HIT_POINTS: i32 = 70;
/// unit `a`'s `GetPlayer()`
pub const EE_UNITS_UB_PLAYER_OF: i32 = 71;
/// player `a`'s `mGroups[c]`
pub const EE_UNITS_UB_GROUP_AT: i32 = 72;
/// group `a`'s `GetNumUnits()`
pub const EE_UNITS_UB_GROUP_NUM_UNITS: i32 = 73;
/// group `a`'s `GetUnit(c)`
pub const EE_UNITS_UB_GROUP_UNIT: i32 = 74;
/// group `a`'s `Add(complex b)`
pub const EE_UNITS_UB_GROUP_ADD: i32 = 75;
/// complex unit `a`'s `DropUnsuitedGoals(0)`
pub const EE_UNITS_UB_DROP_UNSUITED_GOALS: i32 = 76;
/// player `a`'s technology `c` `GetIsAvailable()` (`mTechnologies->Get(c)`)
pub const EE_UNITS_UB_TECH_AVAILABLE: i32 = 77;
/// complex unit `a`'s `mNextPart`
pub const EE_UNITS_UB_NEXT_PART: i32 = 78;
/// complex unit `a`'s `mFireEffect` = a new unit effect of the space wall's (c 0) or gate's (c 1) energy wall
pub const EE_UNITS_UB_ENERGY_WALL: i32 = 79;
/// unit `a`'s `mHitPoints`
pub const EE_UNITS_UB_HIT_POINTS: i32 = 80;
/// unit `a`'s `mTile->GetVisibility(player b's GetPlayerID())`
pub const EE_UNITS_UB_TILE_VISIBILITY: i32 = 81;
/// `gDoppelgangerManager.AddForUnseenUnit(complex a)`
pub const EE_UNITS_UB_ADD_FOR_UNSEEN: i32 = 82;
/// player `a`'s `Pay(its GetTechTree()->Get(class b's GetTechnology()), 0x20, 1.0f)`
pub const EE_UNITS_UB_PAY_CLASS: i32 = 83;
/// complex unit `a`'s `mIsPaidFor`
pub const EE_UNITS_UB_IS_PAID_FOR: i32 = 84;
/// complex unit `a`'s `mIsPaidFor = true`
pub const EE_UNITS_UB_SET_PAID_FOR: i32 = 85;
/// player `a`'s `AddPendingUnits(false, true)`
pub const EE_UNITS_UB_ADD_PENDING_UNITS: i32 = 86;
/// `gWorld.FlushQueuedPlacements()`
pub const EE_UNITS_UB_FLUSH_PLACEMENTS: i32 = 87;
/// player `a`'s `GetPlayerID()`
pub const EE_UNITS_UB_PLAYER_ID: i32 = 89;
/// player `a`'s `mTechnologies->Get(c)`
pub const EE_UNITS_UB_TECHNOLOGY: i32 = 91;
/// technology `a`'s `GetNumUnitClasses()`
pub const EE_UNITS_UB_TECH_NUM_CLASSES: i32 = 92;
/// technology `a`'s `GetUnitClass(c)`
pub const EE_UNITS_UB_TECH_CLASS: i32 = 93;
/// the unit list = player `a`'s living units of type `c` (`ee_units_uu_player_units_of_type`); its size
pub const EE_UNITS_UB_UNITS_OF_TYPE: i32 = 94;
/// the unit list[c]
pub const EE_UNITS_UB_LIST_UNIT: i32 = 95;
/// complex unit `a`'s `ReplaceResearch(c, d)`
pub const EE_UNITS_UB_REPLACE_RESEARCH: i32 = 96;
/// complex unit `a`'s `SetGoal(EEUGRust::NewGather(complex b, NULL, false), 0, 0)`
pub const EE_UNITS_UB_SET_GATHER_GOAL: i32 = 97;
/// complex unit `a`'s `SetGoal(EEUGRust::NewBuildRepair(complex b's GetPlayer(), b, false), 0, 0)`
pub const EE_UNITS_UB_SET_REPAIR_GOAL: i32 = 98;
/// goal `a`'s attack target's `mComplexUnit`
pub const EE_UNITS_UB_ATTACK_TARGET: i32 = 99;
/// goal `a`'s `ReplaceUnit(complex b, complex c, NULL)`
pub const EE_UNITS_UB_GOAL_REPLACE_UNIT: i32 = 100;
/// complex unit `a`'s `mCollisionResolutionCount = 0.0f`
pub const EE_UNITS_UB_CLEAR_COLLISION_COUNT: i32 = 101;
/// complex unit `a`'s `SetBlockingUnit(NULL)`
pub const EE_UNITS_UB_CLEAR_BLOCKING: i32 = 102;
/// complex unit `a`'s `mCollisionState`
pub const EE_UNITS_UB_COLLISION_STATE: i32 = 103;
/// complex unit `a`'s `mCollisionState = 0`
pub const EE_UNITS_UB_CLEAR_COLLISION_STATE: i32 = 104;
/// complex unit `a`'s `DropPath()`
pub const EE_UNITS_UB_DROP_PATH: i32 = 105;
/// complex unit `a`'s `IgnoreTarget(complex b)`
pub const EE_UNITS_UB_IGNORE_TARGET: i32 = 106;
/// `EEFindNewTarget(the near-old screen of complex a (25), unit b's GetLoadGoal(), b, (c, d), e, true, 0)`
pub const EE_UNITS_UB_FIND_NEW_TARGET: i32 = 107;
/// the "could not find a target" trace of complex unit `a`'s class
pub const EE_UNITS_UB_NO_TARGET_TRACE: i32 = 108;
/// complex unit `a`'s `GetOutermostCarrier()`
pub const EE_UNITS_UB_OUTERMOST_CARRIER: i32 = 109;
/// class `a`'s `IsPartLeftOut(complex b)`
pub const EE_UNITS_UB_PART_LEFT_OUT: i32 = 110;
/// complex unit `a`'s `IsTargetIgnored(complex b, c != 0)`
pub const EE_UNITS_UB_TARGET_IGNORED: i32 = 111;
/// `EEAttackUnitCast(complex a's GetLoadGoal())`
pub const EE_UNITS_UB_LOAD_ATTACK_GOAL: i32 = 112;
/// the gate class `a`'s `GetLastLinkedCarrier(complex b)`
pub const EE_UNITS_UB_LAST_LINKED_CARRIER: i32 = 113;
/// the gate class `a`'s `GetLastLinked(complex b)`
pub const EE_UNITS_UB_LAST_LINKED: i32 = 114;
/// the bits of complex unit `a`'s `DistanceSquaredTo(complex b)`
pub const EE_UNITS_UB_DISTANCE_SQUARED_TO: i32 = 115;
/// `EECastCalamityGoalCast(complex a's GetGoal())`
pub const EE_UNITS_UB_CALAMITY_GOAL: i32 = 116;
/// goal `a`'s `GetGoalLocation(f)` (three floats)
pub const EE_UNITS_UB_GOAL_LOCATION: i32 = 117;
/// goal `a`'s `GetCalamityType()`
pub const EE_UNITS_UB_CALAMITY_TYPE: i32 = 118;
/// unit `a`'s player's `mTechnologies->Get(c)`
pub const EE_UNITS_UB_UNIT_TECHNOLOGY: i32 = 119;
/// the calamity class of technology `a`'s `mData->mCalamity`'s `mRange`
pub const EE_UNITS_UB_CALAMITY_RANGE: i32 = 120;
/// complex unit `a`'s `GetPosition(f)` (three floats)
pub const EE_UNITS_UB_POSITION: i32 = 121;
/// the direction vector set to `f` (three floats)
pub const EE_UNITS_UB_DIRECTION_SET: i32 = 122;
/// the direction vector's `Normalize()`
pub const EE_UNITS_UB_DIRECTION_NORMALIZE: i32 = 123;
/// the direction vector's `Scale(f[0], f)` (three floats out)
pub const EE_UNITS_UB_DIRECTION_SCALE: i32 = 124;
/// `gWorld.mMap->GetTile(c, d) != NULL`
pub const EE_UNITS_UB_TILE_EXISTS: i32 = 131;
/// complex unit `a`'s `MoveTo(c, d, true)`
pub const EE_UNITS_UB_MOVE_TO: i32 = 135;
/// complex unit `a`'s `mWaypoints.size()`
pub const EE_UNITS_UB_WAYPOINT_COUNT: i32 = 136;
/// complex unit `a`'s `GetNextWaypointPoint(the scratch point)`
pub const EE_UNITS_UB_NEXT_WAYPOINT_POINT: i32 = 138;
/// the bits of complex unit `a`'s class's `GetHeightAt(a, the scratch point)`
pub const EE_UNITS_UB_HEIGHT_AT: i32 = 139;
/// the bits of complex unit `a`'s `mHeight`
pub const EE_UNITS_UB_HEIGHT: i32 = 140;
/// complex unit `a`'s `mHeight = the float of the bits c`
pub const EE_UNITS_UB_SET_HEIGHT: i32 = 141;
/// `UShutdownInProgress()`
pub const EE_UNITS_UB_SHUTDOWN: i32 = 142;
/// `ee_units_uu_unit_tiles(1, unit a, the tile list)`
pub const EE_UNITS_UB_UNIT_TILES: i32 = 143;
/// `ee_units_uu_units_on(0, the tile list, the unit list)`
pub const EE_UNITS_UB_UNITS_ON_TILES: i32 = 144;
/// the bits of `gPhysics->mRandom.Generate()`
pub const EE_UNITS_UB_RANDOM_GENERATE: i32 = 145;
/// the unit list's size
pub const EE_UNITS_UB_LIST_SIZE: i32 = 147;
/// complex unit `a`'s command's `mType` (0 without one)
pub const EE_UNITS_UB_COMMAND: i32 = 148;
/// complex unit `a`'s `mGoalState`
pub const EE_UNITS_UB_GOAL_STATE: i32 = 149;
/// goal `a`'s `mKind`
pub const EE_UNITS_UB_GOAL_KIND: i32 = 150;
/// `EEGatherGoalCast(goal a)`
pub const EE_UNITS_UB_GATHER_GOAL: i32 = 151;
/// gather goal `a`'s `GetGatherResource()`
pub const EE_UNITS_UB_GATHER_RESOURCE: i32 = 152;
/// upgrade `a`'s `mUnitClass->mHitPoints`
pub const EE_UNITS_UB_UPGRADE_BASE_HIT_POINTS: i32 = 153;
/// upgrade `a`'s `GetMaxHitPoints()`
pub const EE_UNITS_UB_UPGRADE_MAX_HIT_POINTS: i32 = 154;
// (155: the C++ EEHitPointUpgrader's construction; the functor is Rust's `hit_point_apply` now)
/// upgrade `a`'s `mMaxHitPoints = c`
pub const EE_UNITS_UB_SET_UPGRADE_MAX_HIT_POINTS: i32 = 156;
/// `gLoadingSavedGame`
pub const EE_UNITS_UB_LOADING_SAVED_GAME: i32 = 157;
/// player `a`'s `mFirstUnit`
pub const EE_UNITS_UB_FIRST_UNIT: i32 = 158;
/// unit `a`'s `mNext`
pub const EE_UNITS_UB_NEXT_UNIT: i32 = 159;
// (160: the C++ functor's `ApplyToUnit`; units round 19: the functors are gone)
/// `ee_screens_ael_mark_dirty(&complex a->mAreaEffects)` (was EEPSuggestRecomputeAllAreaEffects' `Apply`)
pub const EE_UNITS_UB_MARK_AREA_EFFECTS: i32 = 161;
/// player `a`'s `GetNumPendingUnits()`
pub const EE_UNITS_UB_NUM_PENDING: i32 = 162;
/// player `a`'s `GetPendingUnit(c)`
pub const EE_UNITS_UB_PENDING_UNIT: i32 = 163;
/// `gWorld.mNumPlayers`
pub const EE_UNITS_UB_NUM_PLAYERS: i32 = 164;
// (165, 166: the C++ EEHitPointUpgrader's type and ratio)
/// class `gUnitClassTable[c]`'s `mModel`
pub const EE_UNITS_UB_TABLE_MODEL: i32 = 172;
/// player `a`'s `mUnitClassUpgrades[c]->mModel`
pub const EE_UNITS_UB_UPGRADE_MODEL: i32 = 173;
/// the unit list and the tile list emptied (the original's were new locals: the searches append to them)
pub const EE_UNITS_UB_LISTS_CLEAR: i32 = 211;
// ---- the original's constants
const UNIT_TYPE_SETTLEMENT: i64 = 0x2b;
const UNIT_TYPE_TOWN_CENTER: i64 = 0x23;
const UNIT_TYPE_ARCH03_SIMPLE_BOWMAN_FLAMING: i64 = 0x2d6;
const UNIT_TYPE_ARCH05_COMPOSITE_BOW_FLAMING: i64 = 0x2d9;
const UNIT_TYPE_ARCH06_LONG_BOW_FLAMING: i64 = 0x2dd;
const UNIT_TYPE_ARCH03_SIMPLE_BOWMAN: i64 = 0xa;
const UNIT_TYPE_ARCH05_COMPOSITE_BOW: i64 = 0xf;
const UNIT_TYPE_ARCH06_LONG_BOW: i64 = 0x11;
const UNIT_TYPE_INF04_SHORT_SWORD_CRUSADER: i64 = 0x2e6;
const UNIT_TYPE_INF06_LONG_SWORD_CRUSADER: i64 = 0x2e7;
const UNIT_TYPE_CAV04_BRONZE_SPEAR_CAVALRY_CRUSADER: i64 = 0x2e8;
const UNIT_TYPE_CAV06_KNIGHT_CRUSADER: i64 = 0x2e9;
const UNIT_TYPE_INF04_SHORT_SWORD: i64 = 0x16;
const UNIT_TYPE_INF06_LONG_SWORD: i64 = 0x17;
const UNIT_TYPE_CAV04_BRONZE_SPEAR_CAVALRY: i64 = 0x89;
const UNIT_TYPE_CAV06_KNIGHT: i64 = 0x8b;
const UNIT_TYPE_EMISSARY: i64 = 0x2d4;
const UNIT_TYPE_PRIEST: i64 = 1;
const UNIT_TYPE_PATH_POINT: i64 = 0xdf;
const UNIT_TYPE_WALL_SPACE: i64 = 0x2fe;
const UNIT_TYPE_GATE_PALISADES: i64 = 0x311;
const UNIT_TYPE_ROBOTIC_FARM: i64 = 0x33a;
const UNIT_TYPE_SPACE_FALLOW_FARM: i64 = 0x33b;
const UNIT_TYPE_AIRPORT: i64 = 0x42;
const UNIT_TYPE_FOUNDATION6X6: i64 = 0x168;
const UNIT_TYPE_FOUNDATION_AIRPORT: i64 = 0x2cd;
const UNIT_TYPE_FARM: i64 = 0x2a;
const UNIT_TYPE_GRANARY: i64 = 0x34;
const UNIT_TYPE_GRANARY_IMPROVED: i64 = 0x2ba;
const CIV_POWER_FLAMING_ARROWS: i64 = 0x26;
const CIV_POWER_CRUSADERS: i64 = 0x29;
const CIV_POWER_EMISSARIES: i64 = 0x2b;
const CIV_POWER_ADAPTATION: i64 = 0x39;
const CATEGORY_GATE: i64 = 0x19;
const CATEGORY_AIRPLANE: i64 = 3;
const CATEGORY_PLANET_SPACESHIP: i64 = 0x22;
const CATEGORY_BUILDING: i64 = 2;
const CATEGORY_BUILDING19: i64 = 0x13;
const CATEGORY_MINING_BUILDING: i64 = 0x18;
const CATEGORY_FORTRESS: i64 = 0x1d;
const CATEGORY_BUILDING_PRIEST: i64 = 0x1e;
const ACTION_IDLE: i64 = 5000;
const ACTION_CIRCLE: i64 = 1008;
const ACTION_CHECK_RANGE: i64 = 2013;
const ACTION_MOVE_TO_RESOURCE: i64 = 8008;
const ACTION_MOVE_TO_REPAIR_SITE: i64 = 8017;
const ACTION_WAIT_FOR_OPEN_POSITION: i64 = 4026;
const GOAL_GATHER: i64 = 6;
const MOVEMENT_AIR: i64 = 1;
const TECH_WALL_SPACE: i64 = 15013;
const TECH_GATE_SPACE: i64 = 15014;
/// `kTechNone` (PlayEffect's none)
const TECH_NONE: i64 = 100000;
/// the anti-air ammunition (`mAmmoType` 0x3c): its searches walk the unit list
const AMMO_ANTI_AIR: i64 = 0x3c;
/// the foundation upgrades of the sizes 1, 2 and 3-4 (`mUnitClassUpgrades[0x136 / 0x132 / 0x133]`)
const FOUNDATION_1: i64 = 0x136;
const FOUNDATION_2: i64 = 0x132;
const FOUNDATION_3: i64 = 0x133;

/// Operations requiring game-owned lobby rules or local input.
pub enum UnitAction {
    Grant { player: u64, upgrade: u32 },
    Replant { unit_id: u32 },
}

pub(super) fn influence_rect(
    [bottom, left, right, top]: [i32; 4],
    size: i32,
) -> Option<crate::cp::influence::EeCpRect> {
    (size > 0).then(|| crate::cp::influence::EeCpRect {
        left: left / size,
        top: top / size,
        right: right / size,
        bottom: bottom / size,
    })
}

fn split_upgrade(upgrade: u32) -> (u32, u32) {
    (upgrade >> 16, upgrade & 0xffff)
}

/// Replace the first placeholder only, preserving the localized string's bytes.
fn adaptation_message(format: &[u8], name: &[u8]) -> Vec<u8> {
    let Some(pos) = format.windows(2).position(|w| w == b"%s") else { return format.to_vec() };
    [&format[..pos], name, &format[pos + 2..]].concat()
}

#[derive(Debug, PartialEq)]
pub(super) enum WallState {
    GateCommand(i32),
    Animation(i32),
}

/// Read the old unit's state only after its successor has been initialized.
pub(super) fn wall_state(
    w: &crate::World,
    u: &crate::world::Unit,
    class: &crate::world::UnitClass,
) -> Option<WallState> {
    let old = u.unit.mComplexUnit.and_then(|id| w.units().get(id));
    if i64::from(class.fields.mCategory) == CATEGORY_GATE {
        let command = old.and_then(|u| u.complex.mCommand);
        let action = crate::units::script::action_kind_in(&w.scripts, crate::ids::ActionHandle::opt_u64(command));
        Some(WallState::GateCommand(action.unwrap_or(0) as i32))
    } else if class.fields.mIsWall {
        Some(WallState::Animation(old.map_or(0, |u| u.complex.mAnimation as i32)))
    } else {
        None
    }
}

/// Copy the purchased list once, then resolve its powers outside the world borrow.
#[derive(Default, Clone)]
pub struct Purchases {
    powers: Vec<i32>,
    upgrades: Vec<u32>,
    points: u32,
}
impl Purchases {
    fn has(&self, power: i64) -> bool {
        self.powers.contains(&(power as i32))
    }
}

/// A power takes priority over a shuffled ordinary upgrade.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Acquisition {
    Power(u32),
    Upgrade(u32),
}

/// Construction and ownership changes may submit local input or grant an
/// upgrade. Hosts for queries and same-player transfers lack that capability.
pub trait ConstructionHost: UbHost {
    fn purchases(&self, player: u64) -> Purchases;
    fn power_count(&self) -> u32;
    fn shuffle(&mut self, upgrades: &mut [u32]);
    fn acquisition(&mut self, kind: Acquisition) -> (u32, Vec<u8>);
    fn grant(&mut self, player: u64, upgrade: u32);
    fn restore_points(&mut self, player: u64, points: u32);
    fn announce(&mut self, unit: u64, name: &[u8]);
    fn copy_from(&mut self, new: u64, source: u64);
    fn rebuild(&mut self, complex: u64);
    fn replace_children(&mut self, unit: u64, new: u64);
    fn restore_wall(&mut self, unit: u64, new: u64, class: u64);
    fn replant(&mut self, unit: u64);
}

/// Inputs read together before walking influence or unit lists.
#[derive(Default, Clone, Copy)]
pub struct TargetProfile {
    tile: [i32; 2],
    player_id: u32,
    range: f32,
    sight: f32,
    attacks: bool,
    anti_air: bool,
}

impl TargetProfile {
    fn read(w: &crate::World, u: &crate::world::Unit, class: Option<&crate::world::UnitClass>) -> Self {
        let stats = w.upgrade(crate::ids::StatsHandle::opt_u64(u.unit.mStats));
        let player = crate::units::rec::player_handle_in(w, u.rts.mPlayer);
        Self {
            tile: [u.rts.mTileX, u.rts.mTileY],
            player_id: w.player_by_handle(player).map_or(0, |p| p.raw_id()),
            range: stats.map_or(0., |s| s.fields.mRange),
            // Unlike the subsequent search walk, a missing upgrade gives no sight bonus here.
            sight: stats.map_or(0., |s| s.fields.mLineOfSight + u.complex.mSight),
            attacks: stats.is_some_and(|s| s.fields.mAttack != 0.)
                || class.is_some_and(|c| i64::from(c.fields.mCategory) == CATEGORY_BUILDING_PRIEST),
            anti_air: class.is_some_and(|c| i64::from(c.fields.mAmmoType) == AMMO_ANTI_AIR),
        }
    }
    fn search(self, h: &mut (impl UbHost + ?Sized), unit: u64, [x, y]: [i32; 2], scale: f32) -> u64 {
        if !self.attacks {
            return 0;
        }
        let range = self.range * scale;
        let radius = ceil(if range > self.sight { range } else { self.sight });
        let area = [y.wrapping_add(radius), x.wrapping_sub(radius), x.wrapping_add(radius), y.wrapping_sub(radius)];
        if self.anti_air || h.enemy_influence(self.player_id, area) {
            h.search_regions(unit, area, [x, y], scale)
        } else {
            0
        }
    }
}

/// Immutable class properties used together by unit creation, conversion and combat.
/// Only owned values cross the subsequent world edits.
#[derive(Clone, Copy, Default)]
pub struct ClassSummary {
    pub(super) handle: u64,
    pub(super) kind: i64,
    category: i64,
    tile_size: i32,
    domains: i64,
    pub(super) technology: i32,
    pub(super) wall: bool,
    tower: bool,
    damage_effect: GraphicEffectHandle,
}

impl ClassSummary {
    pub(super) fn read(class: &crate::world::UnitClass) -> Self {
        let f = &class.fields;
        Self {
            handle: class.as_handle(),
            kind: i64::from(f.mUnitType),
            category: i64::from(f.mCategory),
            tile_size: f.mTileSize,
            domains: i64::from(f.mDomains),
            technology: f.mTechnology,
            wall: f.mIsWall,
            tower: f.mIsTower,
            damage_effect: class.links.mDamageEffect,
        }
    }

    #[cfg(not(test))]
    pub(super) fn lookup(key: impl Into<crate::units::rec::ClassRef>) -> Self {
        crate::units::rec::with_class_ref(key, Self::read).unwrap_or_default()
    }

    pub(super) fn slot(unit_type: i64) -> Option<crate::units::rec::ClassRef> {
        Some(crate::units::rec::ClassRef::Slot(crate::ids::ClassId::new(u16::try_from(unit_type).ok()?)))
    }

    fn land_building(self) -> bool {
        self.handle != 0 && crate::units::cls_dispatch::is_land_building(self.category as usize)
    }
}

pub trait UbHost {
    fn unload_last(&mut self, container: u64) -> Option<u64>;
    fn clear_garrison(&mut self, unit: u64);
    fn damage_threshold(&self, effect: GraphicEffectHandle) -> f32;
    fn create_damage_effect(&mut self, unit: u64, effect: GraphicEffectHandle);
    fn unit_class(&self, unit: u64) -> ClassSummary;
    fn class(&self, handle: u64) -> ClassSummary;
    fn class_at(&self, unit_type: i64) -> ClassSummary;
    fn target_profile(&mut self, unit: u64) -> TargetProfile;
    fn enemy_influence(&mut self, player: u32, area: [i32; 4]) -> bool;
    fn search_regions(&mut self, unit: u64, area: [i32; 4], tile: [i32; 2], scale: f32) -> u64;
    fn search_list(&mut self, unit: u64, tile: [i32; 2]) -> u64;
    fn closest_tile(&mut self, point: [f32; 3]) -> [i32; 2];
    fn set_transform(&mut self, unit: u64, matrix: &[[f32; 4]; 4], update_tiles: bool);

    /// one statement (`EE_UNITS_UB_*`)
    #[allow(clippy::too_many_arguments)]
    fn ub(&mut self, op: i32, a: u64, b: u64, c: i64, d: i64, e: i64, f: &mut [f32; 4]) -> i64;
    /// Read the next list link and its complex unit together. Only handles leave the read.
    fn next_complex_link(&mut self, previous: u64) -> Option<(u64, u64)> {
        let unit = obj(self, EE_UNITS_UB_NEXT_UNIT, previous);
        (unit != 0).then(|| (unit, obj(self, EE_UNITS_UB_COMPLEX_OF, unit)))
    }
    fn location_matrix(&mut self, unit: u64) -> [[f32; 4]; 4];
}

fn s<H: UbHost + ?Sized>(h: &mut H, op: i32) -> i64 {
    h.ub(op, 0, 0, 0, 0, 0, &mut [0.0; 4])
}
fn sa<H: UbHost + ?Sized>(h: &mut H, op: i32, a: u64) -> i64 {
    h.ub(op, a, 0, 0, 0, 0, &mut [0.0; 4])
}
fn sab<H: UbHost + ?Sized>(h: &mut H, op: i32, a: u64, b: u64) -> i64 {
    h.ub(op, a, b, 0, 0, 0, &mut [0.0; 4])
}
fn sac<H: UbHost + ?Sized>(h: &mut H, op: i32, a: u64, c: i64) -> i64 {
    h.ub(op, a, 0, c, 0, 0, &mut [0.0; 4])
}
fn sabc<H: UbHost + ?Sized>(h: &mut H, op: i32, a: u64, b: u64, c: i64) -> i64 {
    h.ub(op, a, b, c, 0, 0, &mut [0.0; 4])
}
fn sc<H: UbHost + ?Sized>(h: &mut H, op: i32, c: i64) -> i64 {
    h.ub(op, 0, 0, c, 0, 0, &mut [0.0; 4])
}
/// an object answer
fn obj<H: UbHost + ?Sized>(h: &mut H, op: i32, a: u64) -> u64 {
    sa(h, op, a) as u64
}
fn flt(bits: i64) -> f32 {
    f32::from_bits(bits as u32)
}
#[cfg(test)]
fn bits(value: f32) -> i64 {
    i64::from(value.to_bits())
}
fn yes(v: i64) -> bool {
    v != 0
}

/// `UMCeil`: the nearest integer, one higher when that is below `value`
fn ceil(value: f32) -> i32 {
    let r = ee_base::math::um::lrintf(value);
    if (r as f32) < value {
        r.wrapping_add(1)
    } else {
        r
    }
}

/// Preserve the original resource adapter's inverted result. Finding either
/// string stopped the formatter, leaving the acquisition name empty.
fn upgrade_text(
    value: f32,
    category: Option<Vec<u8>>,
    attribute: impl FnOnce() -> Option<Vec<u8>>,
    power: impl FnOnce() -> bool,
) -> Vec<u8> {
    if category.is_some() || attribute().is_some() || power() {
        return Vec::new();
    }
    let percent = (value * 100. + 0.5) as i32;
    format!(":  {percent}%").into_bytes()
}

/// `EEConvertUnit(unit, player, conversion)`: the unit converted to the player (the adaptation's grant, the class
/// the new owner may have, the new unit's state and the statistics); the new complex unit.
pub fn convert_unit<H: ConstructionHost + ?Sized>(h: &mut H, unit: u64, player_index: i64, conversion: bool) -> u64 {
    let note = Note::begin(86);
    note.u(unit).i(player_index).b(conversion);
    let player = obj_c(h, EE_UNITS_UB_PLAYER_AT, player_index);
    let mut purchases = h.purchases(player);
    let mut old = 0u64;
    let mut class = h.unit_class(unit);
    let class_type = class.kind;
    if (class_type == UNIT_TYPE_SETTLEMENT || class_type == UNIT_TYPE_TOWN_CENTER)
        && purchases.has(CIV_POWER_ADAPTATION)
        && yes(sa(h, EE_UNITS_UB_IS_BUILT, unit))
    {
        if adaptation(h, unit, player, &purchases) {
            purchases = h.purchases(player);
        }
        if class_type == UNIT_TYPE_TOWN_CENTER {
            class = h.class_at(UNIT_TYPE_SETTLEMENT);
        }
    }
    if !purchases.has(CIV_POWER_FLAMING_ARROWS) {
        let plain = match class.kind {
            UNIT_TYPE_ARCH03_SIMPLE_BOWMAN_FLAMING => Some(UNIT_TYPE_ARCH03_SIMPLE_BOWMAN),
            UNIT_TYPE_ARCH05_COMPOSITE_BOW_FLAMING => Some(UNIT_TYPE_ARCH05_COMPOSITE_BOW),
            UNIT_TYPE_ARCH06_LONG_BOW_FLAMING => Some(UNIT_TYPE_ARCH06_LONG_BOW),
            _ => None,
        };
        if let Some(t) = plain {
            class = h.class_at(t);
        }
    }
    if !purchases.has(CIV_POWER_CRUSADERS) {
        let plain = match class.kind {
            UNIT_TYPE_INF04_SHORT_SWORD_CRUSADER => Some(UNIT_TYPE_INF04_SHORT_SWORD),
            UNIT_TYPE_INF06_LONG_SWORD_CRUSADER => Some(UNIT_TYPE_INF06_LONG_SWORD),
            UNIT_TYPE_CAV04_BRONZE_SPEAR_CAVALRY_CRUSADER => Some(UNIT_TYPE_CAV04_BRONZE_SPEAR_CAVALRY),
            UNIT_TYPE_CAV06_KNIGHT_CRUSADER => Some(UNIT_TYPE_CAV06_KNIGHT),
            _ => None,
        };
        if let Some(t) = plain {
            class = h.class_at(t);
        }
    }
    if !purchases.has(CIV_POWER_EMISSARIES) && class.kind == UNIT_TYPE_EMISSARY {
        class = h.class_at(UNIT_TYPE_PRIEST);
    }
    let fraction = flt(sa(h, EE_UNITS_UB_HIT_FRACTION, unit));
    sa(h, EE_UNITS_UB_DESELECT, unit);
    for i in 0..20 {
        if yes(sac(h, EE_UNITS_UB_GROUP_CONTAINS, unit, i)) {
            sac(h, EE_UNITS_UB_GROUP_REMOVE, unit, i);
        }
    }
    sab(h, EE_UNITS_UB_SET_CLASS_MEDIA, player, unit);
    let new_unit = make_unit_copy(h, unit, player_index, class.handle);
    sab(h, EE_UNITS_UB_UNLOAD_CLASS_MEDIA, player, unit);
    if h.unit_class(unit).handle != class.handle && class.kind == UNIT_TYPE_SETTLEMENT {
        let c = obj(h, EE_UNITS_UB_COMPLEX_OF, new_unit);
        h.clear_garrison(c);
    }
    let new = obj(h, EE_UNITS_UB_COMPLEX_OF, new_unit);
    if new != 0 {
        let new_class = h.unit_class(new);
        if new_class.land_building() && yes(sa(h, EE_UNITS_UB_IS_BUILT, new)) {
            if !new_class.wall || new_class.tower {
                sac(h, EE_UNITS_UB_START_ACTION, new, ACTION_IDLE);
            }
            if sa(h, EE_UNITS_UB_BUILD_QUEUE_SIZE, new) as u32 > 0 {
                sa(h, EE_UNITS_UB_BUILD_QUEUE_CLEAR, new);
            }
            h.restore_wall(unit, new, class.handle);
        } else {
            let category = class.category;
            let action = if category == CATEGORY_AIRPLANE || category == CATEGORY_PLANET_SPACESHIP {
                ACTION_CIRCLE
            } else {
                ACTION_IDLE
            };
            sac(h, EE_UNITS_UB_START_ACTION, new, action);
        }
        old = obj(h, EE_UNITS_UB_COMPLEX_OF, unit);
        sab(h, EE_UNITS_UB_QUEUE_SWAP, old, new);
        if obj(h, EE_UNITS_UB_PREVIOUS_PART, old) == 0 {
            h.replace_children(unit, new);
        }
        sa(h, EE_UNITS_UB_CLEAR_ALL_GOAL_QUEUES, new);
        sa(h, EE_UNITS_UB_BUILD_QUEUE_CLEAR, new);
        sa(h, EE_UNITS_UB_CLEAR_BUILD_TARGETS, new);
        sac(h, EE_UNITS_UB_PLAY_EFFECT, new, TECH_NONE);
        if sa(h, EE_UNITS_UB_PRODUCTION_TIME, new) != 0 {
            sa(h, EE_UNITS_UB_CLEAR_PRODUCTION_TIME, new);
        }
        let new_class = h.unit_class(new);
        if !new_class.wall {
            sab(h, EE_UNITS_UB_ACTION_CHANGED, class.handle, new);
        }
    }
    sac(h, EE_UNITS_UB_KILL, unit, 4);
    if conversion {
        sac(h, EE_UNITS_UB_STATS_RESET, player, 5);
        let series = sa(h, EE_UNITS_UB_ADD_DEAD_STATISTIC, unit);
        if series != 0 {
            sac(h, EE_UNITS_UB_UNIT_STATS_LOWER, unit, series);
            sac(h, EE_UNITS_UB_STATS_RESET, player, series);
        }
        let unit_class = h.unit_class(unit);
        if unit_class.kind != UNIT_TYPE_PATH_POINT {
            let category = unit_class.category;
            let series =
                if [CATEGORY_BUILDING, CATEGORY_BUILDING19, CATEGORY_GATE, CATEGORY_MINING_BUILDING, CATEGORY_FORTRESS]
                    .contains(&category)
                {
                    1
                } else {
                    4
                };
            sac(h, EE_UNITS_UB_UNIT_STATS_RESET, unit, series);
        }
    }
    damage_effect(h, unit, new, old, fraction);
    note.u(new).c(if new != 0 { h.unit_class(new).handle } else { 0 });
    new
}

fn obj_c<H: UbHost + ?Sized>(h: &mut H, op: i32, c: i64) -> u64 {
    sc(h, op, c) as u64
}

/// The replaced unit's damage effect on the new one (EEConvertUnit's `theFraction < mParam2`; EEReplaceUnit's
/// `mParam2 > theFraction`: the same test).
fn damage_effect<H: UbHost + ?Sized>(h: &mut H, unit: u64, new: u64, old: u64, fraction: f32) {
    let unit_class = h.unit_class(unit);
    if unit_class.damage_effect.is_null() {
        return;
    }
    let new_class = h.unit_class(new);
    if new_class.damage_effect.is_null() || old == 0 || !yes(sa(h, EE_UNITS_UB_IS_BUILT, old)) {
        return;
    }
    if fraction < h.damage_threshold(unit_class.damage_effect) {
        h.create_damage_effect(new, new_class.damage_effect);
    }
}

/// EEConvertUnit's adaptation power: a civilization power the unit's owner has and the new one lacks, else a random
/// upgrade it bought that the new one lacks, bought for the new owner at no cost (the chat line for the local player).
fn adaptation<H: ConstructionHost + ?Sized>(h: &mut H, unit: u64, player: u64, recipient: &Purchases) -> bool {
    let owner = obj(h, EE_UNITS_UB_PLAYER_OF, unit);
    let mut source = h.purchases(owner);
    let first = 0x26u32;
    let missing = (first..first.wrapping_add(h.power_count()))
        .find(|&p| source.has(i64::from(p)) && !recipient.has(i64::from(p)));
    let kind = if let Some(power) = missing {
        Acquisition::Power(power)
    } else {
        // Always shuffle the whole original list before filtering purchased entries.
        h.shuffle(&mut source.upgrades);
        let Some(upgrade) = source.upgrades.into_iter().find(|v| !recipient.upgrades.contains(v)) else {
            return false;
        };
        Acquisition::Upgrade(upgrade)
    };
    let (upgrade, name) = h.acquisition(kind);
    h.grant(player, upgrade);
    h.restore_points(player, recipient.points);
    if obj_c(h, EE_UNITS_UB_CURRENT_PLAYER, 0) == player {
        h.announce(unit, &name);
    }
    true
}

/// `EEMakeUnitCopy(unit, player, class)`: a copy of the unit (or a unit of `class`) for the player on its tile, in
/// its state (a built land building set built again); the new `EEUnit*`.
pub fn make_unit_copy<H: ConstructionHost + ?Sized>(h: &mut H, unit: u64, player: i64, class: u64) -> u64 {
    let class = if class == 0 { h.unit_class(unit).handle } else { class };
    let y = sa(h, EE_UNITS_UB_TILE_Y, unit);
    let x = sa(h, EE_UNITS_UB_TILE_X, unit);
    let foundation = sa(h, EE_UNITS_UB_IS_FOUNDATION, unit);
    let new = h.ub(EE_UNITS_UB_CREATE_UNIT, class, foundation as u64, x, y, player, &mut [0.0; 4]) as u64;
    h.copy_from(new, unit);
    if obj(h, EE_UNITS_UB_TILE_NODE, new) != 0 {
        let new_class = h.unit_class(new);
        if new_class.land_building() {
            let complex = obj(h, EE_UNITS_UB_COMPLEX_OF, new);
            if yes(sa(h, EE_UNITS_UB_IS_BUILT, complex)) {
                h.rebuild(complex);
            }
        }
    }
    new
}

/// Parameters used to build the successor before releasing the original unit.
pub struct Replacement {
    pub unit: u64,
    pub player: i64,
    pub class: u64,
}

/// `EEReplaceUnit(unit, player, class)` (pack/unpack): a new unit of `class` with the hit point share, the groups and
/// the effects; the new complex unit.
pub fn replace_unit<H: ConstructionHost + ?Sized>(h: &mut H, unit: u64, player: i64, class: u64) -> u64 {
    replace(h, Replacement { unit, player, class }, true)
}

fn replace<H: ConstructionHost + ?Sized>(h: &mut H, request: Replacement, replace_children: bool) -> u64 {
    let Replacement { unit, player, class } = request;
    let note = Note::begin(85);
    note.u(unit).i(player).c(class);
    let new_unit = make_unit_copy(h, unit, player, class);
    let new = obj(h, EE_UNITS_UB_COMPLEX_OF, new_unit);
    let fraction = flt(sa(h, EE_UNITS_UB_HIT_FRACTION, unit));
    let max = sa(h, EE_UNITS_UB_MAX_HIT_POINTS, new);
    let scaled = ee_base::math::um::lrintf(max as i32 as f32 * fraction);
    let hit_points = if scaled > 1 { scaled } else { 1 };
    sac(h, EE_UNITS_UB_SET_HIT_POINTS, new, i64::from(hit_points));
    let old = obj(h, EE_UNITS_UB_COMPLEX_OF, unit);
    sab(h, EE_UNITS_UB_QUEUE_SWAP, old, new);
    if replace_children && obj(h, EE_UNITS_UB_PREVIOUS_PART, old) == 0 {
        h.replace_children(unit, new);
    }
    let new_player = obj(h, EE_UNITS_UB_PLAYER_OF, new);
    if obj(h, EE_UNITS_UB_PLAYER_OF, old) == new_player {
        for i in 0..20 {
            let group = obj_ac(h, EE_UNITS_UB_GROUP_AT, new_player, i);
            if group == 0 {
                continue;
            }
            let n = sa(h, EE_UNITS_UB_GROUP_NUM_UNITS, group) as u32;
            for j in 0..n {
                if obj_ac(h, EE_UNITS_UB_GROUP_UNIT, group, i64::from(j)) == old {
                    sab(h, EE_UNITS_UB_GROUP_ADD, group, new);
                    break;
                }
            }
        }
    }
    sac(h, EE_UNITS_UB_KILL, unit, 2);
    sa(h, EE_UNITS_UB_DROP_UNSUITED_GOALS, new);
    damage_effect(h, unit, new, old, fraction);
    let new_class = h.unit_class(new);
    if new_class.kind == UNIT_TYPE_WALL_SPACE && !yes(sa(h, EE_UNITS_UB_IS_FOUNDATION, new)) && {
        let player = obj(h, EE_UNITS_UB_PLAYER_OF, new);
        yes(sac(h, EE_UNITS_UB_TECH_AVAILABLE, player, TECH_WALL_SPACE))
    } {
        space_energy_wall(h, new, false);
    } else if new_class.category == CATEGORY_GATE
        && obj(h, EE_UNITS_UB_PREVIOUS_PART, new) == 0
        && obj(h, EE_UNITS_UB_NEXT_PART, new) != 0
        && {
            let player = obj(h, EE_UNITS_UB_PLAYER_OF, new);
            yes(sac(h, EE_UNITS_UB_TECH_AVAILABLE, player, TECH_GATE_SPACE))
        }
        && new_class.kind != UNIT_TYPE_GATE_PALISADES
    {
        space_energy_wall(h, new, true);
    }
    note.u(new).i(sa(h, EE_UNITS_UB_HIT_POINTS, new));
    new
}

fn obj_ac<H: UbHost + ?Sized>(h: &mut H, op: i32, a: u64, c: i64) -> u64 {
    sac(h, op, a, c) as u64
}

/// `EECreateSpaceWallEnergyWall` / `EECreateSpaceGateEnergyWall(unit)`: the energy wall effect, kept as the unit's
/// fire effect.
pub fn space_energy_wall<H: UbHost + ?Sized>(h: &mut H, unit: u64, gate: bool) {
    sac(h, EE_UNITS_UB_ENERGY_WALL, unit, i64::from(gate));
}

/// `EEMakeBuilding(player, type, x, y)`: a paid building site (one hit point) of the type for the player at the
/// tile; the new `EEUnit*`.
pub fn make_building<H: ConstructionHost + ?Sized>(h: &mut H, player: u64, unit_type: i64, x: i64, y: i64) -> u64 {
    let class = h.class_at(unit_type).handle;
    let player_id = sa(h, EE_UNITS_UB_PLAYER_ID, player);
    let unit = h.ub(EE_UNITS_UB_CREATE_UNIT, class, 1, x, y, player_id, &mut [0.0; 4]) as u64;
    sac(h, EE_UNITS_UB_SET_HIT_POINTS, unit, 1);
    let visibility = sab(h, EE_UNITS_UB_TILE_VISIBILITY, unit, player) as u32;
    if visibility > 0 && sab(h, EE_UNITS_UB_TILE_VISIBILITY, unit, player) as u32 <= 1 {
        sa(h, EE_UNITS_UB_ADD_FOR_UNSEEN, unit);
    }
    if unit_type == UNIT_TYPE_AIRPORT {
        // `dynamic_cast<EEComplexUnit*>`: the created unit itself (a complex unit, at the same address)
        let mut link = unit;
        loop {
            link = obj(h, EE_UNITS_UB_NEXT_PART, link);
            if link == 0 {
                break;
            }
            sac(h, EE_UNITS_UB_SET_HIT_POINTS, link, 1);
        }
    }
    let unit_class = h.unit_class(unit);
    let t = unit_class.kind;
    if t != UNIT_TYPE_FARM && t != UNIT_TYPE_ROBOTIC_FARM {
        sab(h, EE_UNITS_UB_PAY_CLASS, player, class);
        if obj(h, EE_UNITS_UB_TILE_NODE, unit) != 0 {
            let complex = obj(h, EE_UNITS_UB_COMPLEX_OF, unit);
            if !yes(sa(h, EE_UNITS_UB_IS_PAID_FOR, complex)) {
                sa(h, EE_UNITS_UB_SET_PAID_FOR, complex);
            }
        }
    }
    sa(h, EE_UNITS_UB_ADD_PENDING_UNITS, player);
    s(h, EE_UNITS_UB_FLUSH_PLACEMENTS);
    let unit_class = h.unit_class(unit);
    let t = unit_class.kind;
    if t == UNIT_TYPE_GRANARY_IMPROVED || t == UNIT_TYPE_GRANARY {
        h.replant(unit);
    }
    unit
}

/// `EEReplaceQueuedTechnology(player, class, new)`: every living unit of the player whose class makes the class's
/// technology replaces it in its queue.
pub fn replace_queued_technology<H: UbHost + ?Sized>(h: &mut H, player: u64, class: u64, new_technology: i64) {
    let id = i64::from(h.class(class).technology);
    let technology = obj_ac(h, EE_UNITS_UB_TECHNOLOGY, player, id);
    if technology == 0 {
        return;
    }
    // one unit list for every class: the search appends to it, as the original's did
    s(h, EE_UNITS_UB_LISTS_CLEAR);
    let mut i = 0u32;
    while i < sa(h, EE_UNITS_UB_TECH_NUM_CLASSES, technology) as u32 {
        let unit_class = sac(h, EE_UNITS_UB_TECH_CLASS, technology, i64::from(i));
        if sac(h, EE_UNITS_UB_UNITS_OF_TYPE, player, unit_class) as i32 > 0 {
            // the list copied before any call (a nested body reuses the host's list)
            for u in unit_list(h) {
                let complex = obj(h, EE_UNITS_UB_COMPLEX_OF, u);
                if sa(h, EE_UNITS_UB_HIT_POINTS, complex) as i32 > 0 {
                    h.ub(EE_UNITS_UB_REPLACE_RESEARCH, complex, 0, id, new_technology, 0, &mut [0.0; 4]);
                }
            }
        }
        i += 1;
    }
}

/// `EEWorkFarm(target, unit)`: the unit gathers from a built, whole farm, else builds or repairs it.
pub fn work_farm<H: UbHost + ?Sized>(h: &mut H, target: u64, unit: u64) {
    let complete = yes(sa(h, EE_UNITS_UB_IS_BUILT, target))
        && sa(h, EE_UNITS_UB_HIT_POINTS, target) == sa(h, EE_UNITS_UB_MAX_HIT_POINTS, target);
    if complete {
        sab(h, EE_UNITS_UB_SET_GATHER_GOAL, unit, target);
        sac(h, EE_UNITS_UB_START_ACTION, unit, ACTION_MOVE_TO_RESOURCE);
    } else {
        sab(h, EE_UNITS_UB_SET_REPAIR_GOAL, unit, target);
        sac(h, EE_UNITS_UB_START_ACTION, unit, ACTION_MOVE_TO_REPAIR_SITE);
    }
    let class = h.unit_class(unit);
    sab(h, EE_UNITS_UB_ACTION_CHANGED, class.handle, unit);
}

/// `EERetargetAttack(unit, goal, target)`: the unit's attack goal moves on to the target and the attack restarts.
pub fn retarget_attack<H: UbHost + ?Sized>(h: &mut H, unit: u64, goal: u64, target: u64) {
    let old = obj(h, EE_UNITS_UB_ATTACK_TARGET, goal);
    if target != old {
        h.ub(EE_UNITS_UB_GOAL_REPLACE_UNIT, goal, old, target as i64, 0, 0, &mut [0.0; 4]);
    }
    sa(h, EE_UNITS_UB_CLEAR_COLLISION_COUNT, unit);
    sa(h, EE_UNITS_UB_CLEAR_BLOCKING, unit);
    if sa(h, EE_UNITS_UB_COLLISION_STATE, unit) != 0 {
        sa(h, EE_UNITS_UB_CLEAR_COLLISION_STATE, unit);
    }
    sa(h, EE_UNITS_UB_DROP_PATH, unit);
    sac(h, EE_UNITS_UB_START_ACTION, unit, ACTION_CHECK_RANGE);
    let class = h.unit_class(unit);
    sab(h, EE_UNITS_UB_ACTION_CHANGED, class.handle, unit);
}

/// `EEFindNewTargetNearOld(unit, target)`: another piece of a linked target (wall, gate), else the nearest living
/// enemy near it.
pub fn find_new_target_near_old<H: UbHost + ?Sized>(h: &mut H, unit: u64, target: u64) {
    sab(h, EE_UNITS_UB_IGNORE_TARGET, unit, target);
    if obj(h, EE_UNITS_UB_PREVIOUS_PART, target) == 0 && obj(h, EE_UNITS_UB_NEXT_PART, target) == 0 {
        let x = sa(h, EE_UNITS_UB_TILE_X, target);
        let y = sa(h, EE_UNITS_UB_TILE_Y, target);
        if !yes(h.ub(EE_UNITS_UB_FIND_NEW_TARGET, target, unit, x, y, 2, &mut [0.0; 4])) {
            sa(h, EE_UNITS_UB_NO_TARGET_TRACE, target);
        }
        return;
    }
    let carrier = obj(h, EE_UNITS_UB_OUTERMOST_CARRIER, target);
    let mut link = obj(h, EE_UNITS_UB_NEXT_PART, carrier);
    while obj(h, EE_UNITS_UB_NEXT_PART, link) != 0 {
        let class = h.unit_class(link);
        if !yes(sab(h, EE_UNITS_UB_PART_LEFT_OUT, class.handle, link))
            && !yes(sabc(h, EE_UNITS_UB_TARGET_IGNORED, unit, link, 0))
        {
            let goal = obj(h, EE_UNITS_UB_LOAD_ATTACK_GOAL, unit);
            retarget_attack(h, unit, goal, link);
            return;
        }
        link = obj(h, EE_UNITS_UB_NEXT_PART, link);
    }
    let target_class = h.unit_class(target);
    if target_class.category == CATEGORY_GATE {
        let carrier = obj(h, EE_UNITS_UB_OUTERMOST_CARRIER, link);
        let first = sab(h, EE_UNITS_UB_LAST_LINKED_CARRIER, target_class.handle, carrier) as u64;
        let first_carrier = obj(h, EE_UNITS_UB_OUTERMOST_CARRIER, first);
        let second = sab(h, EE_UNITS_UB_LAST_LINKED, target_class.handle, first_carrier) as u64;
        let distance = flt(sab(h, EE_UNITS_UB_DISTANCE_SQUARED_TO, unit, first));
        link = first;
        if flt(sab(h, EE_UNITS_UB_DISTANCE_SQUARED_TO, unit, second)) < distance {
            link = second;
        }
    }
    let x = sa(h, EE_UNITS_UB_TILE_X, link);
    let y = sa(h, EE_UNITS_UB_TILE_Y, link);
    if !yes(h.ub(EE_UNITS_UB_FIND_NEW_TARGET, link, unit, x, y, 1, &mut [0.0; 4])) {
        sa(h, EE_UNITS_UB_NO_TARGET_TRACE, link);
    }
}

fn point<H: UbHost + ?Sized>(h: &mut H, op: i32, a: u64) -> [f32; 3] {
    let mut f = [0.0f32; 4];
    h.ub(op, a, 0, 0, 0, 0, &mut f);
    [f[0], f[1], f[2]]
}

/// `EEGetHelicopterPriestDestination(unit, out)`: where the unit casts its calamity from, 90% of the calamity's range
/// from the target along the line to the unit (the point at `out` untouched without the technology).
pub fn helicopter_priest_destination<H: UbHost + ?Sized>(h: &mut H, unit: u64, out: &mut [f32; 3]) {
    let note = Note::begin(64);
    note.u(unit);
    if note.on() {
        note.p(*out);
    }
    let goal = obj(h, EE_UNITS_UB_CALAMITY_GOAL, unit);
    let target = point(h, EE_UNITS_UB_GOAL_LOCATION, goal);
    let calamity = sa(h, EE_UNITS_UB_CALAMITY_TYPE, goal);
    let technology = obj_ac(h, EE_UNITS_UB_UNIT_TECHNOLOGY, unit, calamity);
    if technology == 0 {
        if note.on() {
            note.p(*out);
        }
        return;
    }
    let range = sa(h, EE_UNITS_UB_CALAMITY_RANGE, technology);
    let position = point(h, EE_UNITS_UB_POSITION, unit);
    let mut f = [position[0] - target[0], position[1] - target[1], position[2] - target[2], 0.0];
    h.ub(EE_UNITS_UB_DIRECTION_SET, 0, 0, 0, 0, 0, &mut f);
    s(h, EE_UNITS_UB_DIRECTION_NORMALIZE);
    let mut f = [(range as u32) as f32 * 0.9f32, 0.0, 0.0, 0.0];
    h.ub(EE_UNITS_UB_DIRECTION_SCALE, 0, 0, 0, 0, 0, &mut f);
    *out = [target[0] + f[0], target[1] + f[1], target[2] + f[2]];
    if note.on() {
        note.p(*out);
    }
}

/// Move to the requested transform or snap an off-map position to its closest tile.
/// The returned coordinates include the correction.
pub fn update_unit_tile<H: UbHost + ?Sized>(h: &mut H, matrix: &[[f32; 4]; 4], unit: u64) -> [i32; 2] {
    let note = Note::begin(81);
    if note.on() {
        note.m(matrix);
    }
    note.u(unit);
    let point = [matrix[0][3], matrix[1][3], matrix[2][3]];
    let mut x = i64::from(ee_base::math::um::floor(point[0]));
    let mut y = i64::from(ee_base::math::um::floor(point[1]));
    if yes(h.ub(EE_UNITS_UB_TILE_EXISTS, 0, 0, x, y, 0, &mut [0.0; 4])) {
        h.set_transform(unit, matrix, true);
    } else {
        let tile = h.closest_tile(point);
        h.set_transform(unit, matrix, false);
        [x, y] = tile.map(i64::from);
        h.ub(EE_UNITS_UB_MOVE_TO, unit, 0, x, y, 0, &mut [0.0; 4]);
        let class = h.unit_class(unit);
        if sa(h, EE_UNITS_UB_WAYPOINT_COUNT, unit) as i32 > 0 && class.domains & MOVEMENT_AIR != 0 {
            sa(h, EE_UNITS_UB_NEXT_WAYPOINT_POINT, unit);
            let height = sa(h, EE_UNITS_UB_HEIGHT_AT, unit);
            if flt(height) != flt(sa(h, EE_UNITS_UB_HEIGHT, unit)) {
                sac(h, EE_UNITS_UB_SET_HEIGHT, unit, height);
            }
        }
    }
    if note.on() {
        note.i(x).i(y).m(&h.location_matrix(unit));
    }
    [x as i32, y as i32]
}

/// `EEGetWaitingGatherer(unit)`: a unit around the given one (searched in a random rotation) whose gather goal
/// waits to work on it.
pub fn waiting_gatherer<H: UbHost + ?Sized>(h: &mut H, unit: u64) -> u64 {
    if yes(s(h, EE_UNITS_UB_SHUTDOWN)) {
        return 0;
    }
    s(h, EE_UNITS_UB_LISTS_CLEAR);
    sa(h, EE_UNITS_UB_UNIT_TILES, unit);
    s(h, EE_UNITS_UB_UNITS_ON_TILES);
    let random = flt(s(h, EE_UNITS_UB_RANDOM_GENERATE));
    // the C++'s PermuteValues(the list, start) (ee_combat search.rs permute), on the list's copy
    let mut units = unit_list(h);
    crate::combat::search::permute(&mut units, ee_base::math::um::lrintf(random));
    for candidate in units {
        let complex = obj(h, EE_UNITS_UB_COMPLEX_OF, candidate);
        if complex == 0 {
            continue;
        }
        if sa(h, EE_UNITS_UB_COMMAND, complex) != ACTION_WAIT_FOR_OPEN_POSITION {
            continue;
        }
        let state = obj(h, EE_UNITS_UB_GOAL_STATE, complex);
        if state == 0 || sa(h, EE_UNITS_UB_GOAL_KIND, state) != GOAL_GATHER {
            continue;
        }
        let gather = obj(h, EE_UNITS_UB_GATHER_GOAL, state);
        if gather != 0 && obj(h, EE_UNITS_UB_GATHER_RESOURCE, gather) == unit {
            return complex;
        }
    }
    0
}

/// The host's unit list, copied (its size, then each unit).
fn unit_list<H: UbHost + ?Sized>(h: &mut H) -> Vec<u64> {
    let n = s(h, EE_UNITS_UB_LIST_SIZE);
    (0..n).map(|k| obj_c(h, EE_UNITS_UB_LIST_UNIT, k)).collect()
}

/// `EEUpgradeHitPoints(upgrade, type, factor, player)`: the upgrade's hit points raised by `factor` of its class's
/// base; the player's units of the type follow (not while a saved game loads).
pub fn upgrade_hit_points<H: UbHost + ?Sized>(h: &mut H, upgrade: u64, unit_type: i64, factor: f32, player: u64) {
    let base = sa(h, EE_UNITS_UB_UPGRADE_BASE_HIT_POINTS, upgrade) as i32;
    let max = sa(h, EE_UNITS_UB_UPGRADE_MAX_HIT_POINTS, upgrade) as i32;
    let max2 = sa(h, EE_UNITS_UB_UPGRADE_MAX_HIT_POINTS, upgrade) as i32;
    let ratio = (base as f32 * factor + max as f32) / max2 as f32;
    let bonus = sa(h, EE_UNITS_UB_UPGRADE_BASE_HIT_POINTS, upgrade) as i32;
    if bonus <= 0 {
        return;
    }
    let factor = factor * bonus as f32;
    let max = sa(h, EE_UNITS_UB_UPGRADE_MAX_HIT_POINTS, upgrade) as i32;
    let hit_points = ee_base::math::um::lrintf(max as f32 + factor).max(1);
    sac(h, EE_UNITS_UB_SET_UPGRADE_MAX_HIT_POINTS, upgrade, i64::from(hit_points.max(1)));
    if !yes(s(h, EE_UNITS_UB_LOADING_SAVED_GAME)) {
        // EEForEachUnitOf with the EEHitPointUpgrader functor (its ApplyToUnit does nothing)
        each_complex_of(h, player, true, &mut |h, unit| {
            hit_point_apply(h, unit_type as u32, ratio, unit);
        });
    }
}

/// `EEHitPointUpgrader::Apply(unit)`: a living, finished unit of the upgraded type scaled by the ratio (at least 1).
pub fn hit_point_apply<H: UbHost + ?Sized>(h: &mut H, unit_type: u32, ratio: f32, unit: u64) {
    let class = h.unit_class(unit);
    if class.kind as u32 != unit_type {
        return;
    }
    if sa(h, EE_UNITS_UB_HIT_POINTS, unit) as i32 <= 0 || yes(sa(h, EE_UNITS_UB_IS_FOUNDATION, unit)) {
        return;
    }
    let hit_points = sa(h, EE_UNITS_UB_HIT_POINTS, unit) as i32;
    if hit_points > 0 {
        let scaled = ee_base::math::um::lrintf(hit_points as f32 * ratio).max(1);
        sac(h, EE_UNITS_UB_SET_HIT_POINTS, unit, i64::from(scaled));
    }
}

/// `EEPlayer::SuggestRecomputeAllAreaEffects()`'s walk (was `EEForEachUnitOf(player, EEPSuggestRecomputeAllAreaEffects,
/// false)`; units round 19): every complex unit of the player has its area effects marked for recomputation.
pub fn recompute_area_effects<H: UbHost + ?Sized>(h: &mut H, player: u64) {
    each_complex_of(h, player, false, &mut |h, unit| {
        sa(h, EE_UNITS_UB_MARK_AREA_EFFECTS, unit);
    });
}

fn next_complex_link_in(units: &crate::world::unit::Units, previous: u64) -> Option<(u64, u64)> {
    let id = units.get_by_handle(previous)?.rts.mNext?;
    let unit = units.get(id)?;
    Some((unit.as_handle(), units.handle_of_opt(unit.unit.mComplexUnit)))
}

/// Both functors' plain-unit operation is empty. Resolve the *following* link only
/// after the current complex-unit callback, which may have changed the list.
fn each_complex_of<H: UbHost + ?Sized>(h: &mut H, player: u64, pending: bool, apply: &mut dyn FnMut(&mut H, u64)) {
    if player == 0 {
        return;
    }
    let head = obj(h, EE_UNITS_UB_FIRST_UNIT, player);
    let mut link = (head != 0).then(|| (head, obj(h, EE_UNITS_UB_COMPLEX_OF, head)));
    while let Some((unit, complex)) = link {
        if complex != 0 {
            apply(h, complex);
        }
        link = h.next_complex_link(unit);
    }
    if !pending {
        return;
    }
    let mut i = 0u32;
    while i < sa(h, EE_UNITS_UB_NUM_PENDING, player) as u32 {
        // The original pending walk fetched the entry for each functor method.
        obj_ac(h, EE_UNITS_UB_PENDING_UNIT, player, i64::from(i));
        let u = obj_ac(h, EE_UNITS_UB_PENDING_UNIT, player, i64::from(i));
        let complex = obj(h, EE_UNITS_UB_COMPLEX_OF, u);
        if complex != 0 {
            apply(h, complex);
        }
        i += 1;
    }
}

/// `EEMovePassengers(unit, container, conversion)`: the container's cargo into the unit (converted to its owner for
/// a conversion).
fn move_passengers<H: UbHost + ?Sized>(
    h: &mut H,
    unit: u64,
    container: u64,
    mut transfer: impl FnMut(&mut H, u64, u64),
) {
    let player = obj(h, EE_UNITS_UB_PLAYER_OF, unit);
    // Transferring may change the cargo list, so pop one at a time.
    while let Some(cargo) = h.unload_last(container) {
        transfer(h, cargo, player);
    }
}

/// `EEGetPlayerClassGraphic(player, class)`: the foundation model the player uses for a building class of its size.
pub fn player_class_graphic<H: UbHost + ?Sized>(h: &mut H, player: u64, class: u64) -> u64 {
    let class = h.class(class);
    let t = class.kind;
    if t == UNIT_TYPE_ROBOTIC_FARM {
        return obj_c(h, EE_UNITS_UB_TABLE_MODEL, UNIT_TYPE_SPACE_FALLOW_FARM);
    }
    let upgrade = if t != UNIT_TYPE_AIRPORT {
        match class.tile_size {
            1 => FOUNDATION_1,
            2 => FOUNDATION_2,
            3 | 4 => FOUNDATION_3,
            _ => UNIT_TYPE_FOUNDATION6X6,
        }
    } else {
        UNIT_TYPE_FOUNDATION_AIRPORT
    };
    obj_ac(h, EE_UNITS_UB_UPGRADE_MODEL, player, upgrade)
}

/// `EEFindTargetNear(unit, x, y, scale)`: the best target around the tile when the influence table shows enemies
/// within the unit's reach (anti-air ammunition always searches).
pub fn find_target_near<H: UbHost + ?Sized>(h: &mut H, unit: u64, tile: [i32; 2], scale: f32) -> u64 {
    h.target_profile(unit).search(h, unit, tile, scale)
}

pub fn find_nearby_target<H: UbHost + ?Sized>(h: &mut H, unit: u64) -> u64 {
    let profile = h.target_profile(unit);
    if profile.anti_air {
        h.search_list(unit, profile.tile)
    } else {
        profile.search(h, unit, profile.tile, 1.)
    }
}

#[cfg(not(test))]
pub mod game {
    use super::*;

    pub(in crate::units) struct Game<C> {
        commands: C,
        pub(in crate::units) direction: ee_base::math::types::GeVector,
        pub(in crate::units) waypoint: [f32; 3],
        // Nested unit actions get their own lists.
        units: Vec<u64>,
        tiles: Vec<[i32; 2]>,
    }

    impl<C> Game<C> {
        pub(in crate::units) fn new(commands: C) -> Self {
            Self { commands, direction: Default::default(), waypoint: [0.0; 3], units: Vec::new(), tiles: Vec::new() }
        }
    }

    /// Place an order's foundation and submit any automatic replant before
    /// the caller resolves its network ID and assigns nearby farmers.
    pub(in crate::units) fn place(
        player: u64,
        unit_type: i32,
        [x, y]: [i32; 2],
        mut commands: impl FnMut(UnitAction),
    ) -> u64 {
        make_building(&mut Game::new(&mut commands), player, unit_type.into(), x.into(), y.into())
    }

    /// A scenario conversion and all of its passenger conversions submit to
    /// the same command sink. The grant has to finish before the class copy.
    pub fn convert(unit: u64, player_index: i64, conversion: bool, mut commands: impl FnMut(UnitAction)) -> u64 {
        convert_unit(&mut Game::new(&mut commands), unit, player_index, conversion)
    }

    fn resource(id: i32) -> Option<Vec<u8>> {
        let Some(mut text) = ee_base::util::strings::resource_string_for_get(id as u16) else {
            ee_base::error::ee_error_record_native(1814);
            return None;
        };
        if let Some(end) = text.iter().position(|&b| b == 0) {
            text.truncate(end);
        }
        Some(text)
    }

    pub(crate) fn priest_destination(unit: u64, out: &mut [f32; 3]) {
        helicopter_priest_destination(&mut Game::new(()), unit, out);
    }

    pub fn update_tile(unit: u64, matrix: &[[f32; 4]; 4]) -> [i32; 2] {
        update_unit_tile(&mut Game::new(()), matrix, unit)
    }

    impl<C: FnMut(UnitAction)> ConstructionHost for Game<&mut C> {
        fn purchases(&self, player: u64) -> Purchases {
            use crate::tech::civ;
            let Some((upgrades, points)) = crate::units::player_objects::with_player_civ(player, |_, civ| {
                (civ.mPurchasedUpgrades.as_slice().to_vec(), civ.mAvailablePoints)
            }) else {
                return Purchases::default();
            };
            let rules = civ::rules();
            let powers =
                upgrades.iter().flat_map(|upgrade| civ::level_powers(&rules, upgrade & civ::LEVEL_MASK)).collect();
            Purchases { powers, upgrades, points }
        }
        fn power_count(&self) -> u32 {
            crate::tech::civ::ee_tech_civ_power_count()
        }
        fn shuffle(&mut self, upgrades: &mut [u32]) {
            crate::units::uu_direct::ai_random_shuffle(upgrades, crate::units::uc_view::physics_random_range)
        }
        fn acquisition(&mut self, kind: Acquisition) -> (u32, Vec<u8>) {
            use crate::tech::civ;
            match kind {
                Acquisition::Power(power) => {
                    let upgrade = civ::ee_tech_civ_power_upgrade(civ::ee_tech_civ_power_level(power));
                    (upgrade, resource((power as i32).wrapping_add(32780)).unwrap_or_default())
                }
                Acquisition::Upgrade(upgrade) => {
                    let (category, level) = split_upgrade(upgrade);
                    let mut value = 0.;
                    civ::ee_tech_civ_category_level(category, level, &mut value, &mut 0.);
                    let name = civ::ee_tech_civ_category(category).map_or_else(Vec::new, |c| {
                        upgrade_text(
                            value,
                            resource(c.mNameID),
                            || resource(civ::ee_tech_civ_level_name_id(level)),
                            || civ::ee_tech_civ_is_power_level(level),
                        )
                    });
                    (upgrade, name)
                }
            }
        }
        fn restore_points(&mut self, player: u64, points: u32) {
            crate::units::player_objects::with_player_civ_mut(player, |_, civ| civ.mAvailablePoints = points);
        }
        fn announce(&mut self, unit: u64, acquired: &[u8]) {
            let text = adaptation_message(&resource(32900).unwrap_or_default(), acquired);
            let sender = crate::units::rec::with_world_unit(unit, |world, unit| {
                let player = world.player_by_handle(world.player_handle(unit.rts.mPlayer?))?;
                let c = player.objects.mColor;
                Some(([c.red, c.green, c.blue], player.names.mName.bytes_vec()))
            })
            .flatten();
            if let Some((colour, name)) = sender {
                let message = crate::world::ui_posts::ChatMessage::announcement(colour, &name, &text);
                crate::world::game_hooks::shared().ui.post_chat(message);
            }
        }
        fn grant(&mut self, player: u64, upgrade: u32) {
            (self.commands)(UnitAction::Grant { player, upgrade });
        }

        fn copy_from(&mut self, unit: u64, source: u64) {
            crate::units::unit_calls::game::copy_from(unit, source, |other, conversion| {
                // Only the command scope is shared with nested conversions. Each
                // transport needs its own scratch arrays and adaptation text.
                let mut child = Game::new(&mut *self.commands);
                move_passengers(&mut child, unit, other, |h, mut cargo, player| {
                    if conversion {
                        let id = sa(h, EE_UNITS_UB_PLAYER_ID, player);
                        cargo = convert_unit(h, cargo, id, true);
                    }
                    board(unit, cargo, conversion);
                });
            });
        }

        fn rebuild(&mut self, complex: u64) {
            use crate::units::cu_body::game::{clear_built, set_built_with_input};
            clear_built(complex);
            set_built_with_input(complex, true, false, true, |unit_id| {
                (self.commands)(UnitAction::Replant { unit_id });
            });
        }

        fn restore_wall(&mut self, unit: u64, new: u64, class: u64) {
            use crate::units::{cu_body, rec};
            let state =
                rec::with_world_unit(unit, |w, u| wall_state(w, u, w.unit_classes().by_handle(class)?)).flatten();
            let mut host = cu_body::game::Game::default();
            match state {
                Some(WallState::Animation(index)) => {
                    cu_body::set_animation(&mut host, new, i64::from(index), -1, false)
                }
                Some(WallState::GateCommand(action)) => cu_body::start_action(&mut host, new, i64::from(action)),
                None => {}
            }
        }
        fn replace_children(&mut self, unit: u64, new: u64) {
            crate::units::ucb_gate::game::on_replaced(unit, new, |request| replace(self, request, false));
        }

        fn replant(&mut self, unit: u64) {
            let unit_id = crate::units::rec::with_unit(unit, |u| u.rts.mUnitID).expect("live farm");
            (self.commands)(UnitAction::Replant { unit_id });
        }
    }

    /// Transfer only the garrison above the receiving class's initial count,
    /// then empty the source after the receiver has applied its capacity limit.
    pub(crate) fn take_over_load(unit: u64, other: u64) {
        use crate::units::{cu_body, cu_cargo, rec};
        let (amount, population) = rec::with_unit_and_class(unit, |w, _, class| {
            let (count, pop) =
                rec::unit_in(w, other).map_or((0, 0), |u| (u.complex.mGarrisonCount, u.complex.mGarrisonPopulation));
            let initial = class.map_or(0, |c| c.fields.mInitialGarrisonCount);
            (count - initial, pop)
        })
        .unwrap_or_default();
        cu_cargo::add_garrison(&mut cu_body::game::Game::default(), unit, i64::from(amount), i64::from(population));
        crate::units::uu_cases::clear_garrison(other);
    }

    fn board(unit: u64, cargo: u64, conversion: bool) {
        crate::units::cu_cargo::load_cargo(
            &mut crate::units::cu_body::game::Game::default(),
            unit,
            cargo,
            false,
            conversion,
        );
    }

    impl<C> UbHost for Game<C> {
        fn unload_last(&mut self, container: u64) -> Option<u64> {
            const OFF_MAP: [[f32; 4]; 4] =
                [[1.0, 0.0, 0.0, -10000.0], [0.0, 1.0, 0.0, -10000.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
            let count = crate::units::rec::with_unit(container, |u| u.complex.mCargo.len() as u32)?;
            let index = count.checked_sub(1)?;
            Some(crate::units::cu_body::game::unload_cargo_at_matrix(container, i64::from(index), &OFF_MAP) as u64)
        }

        fn clear_garrison(&mut self, unit: u64) {
            crate::units::uu_cases::clear_garrison(unit);
        }
        fn damage_threshold(&self, effect: GraphicEffectHandle) -> f32 {
            crate::world::game_hooks::shared()
                .graphic_effects
                .active_fields(effect.raw() as u64)
                .map_or(0.0, |f| f.mParam2)
        }
        fn create_damage_effect(&mut self, unit: u64, effect: GraphicEffectHandle) {
            crate::units::host_fwd::create_unit_effect(unit, effect.raw() as u64, None, false);
        }
        fn unit_class(&self, unit: u64) -> ClassSummary {
            crate::units::rec::with_unit_class(unit, |_, c| ClassSummary::read(c)).unwrap_or_default()
        }
        fn class(&self, handle: u64) -> ClassSummary {
            ClassSummary::lookup(handle)
        }
        fn class_at(&self, unit_type: i64) -> ClassSummary {
            ClassSummary::slot(unit_type).map(ClassSummary::lookup).unwrap_or_default()
        }
        fn next_complex_link(&mut self, previous: u64) -> Option<(u64, u64)> {
            crate::units::rec::with_units(|units| next_complex_link_in(units, previous))
        }

        fn closest_tile(&mut self, point: [f32; 3]) -> [i32; 2] {
            let (_, x, y) = crate::terrain::ground::closest_tile(point);
            [x, y]
        }
        fn set_transform(&mut self, unit: u64, matrix: &[[f32; 4]; 4], update_tiles: bool) {
            if update_tiles {
                crate::units::u12a_small::game::set_transformation_of(unit, matrix, true);
            } else {
                crate::units::host_fwd::set_unit_transform(unit, *matrix);
            }
        }

        fn ub(&mut self, op: i32, a: u64, b: u64, c: i64, d: i64, e: i64, f: &mut [f32; 4]) -> i64 {
            if let Some(v) = crate::units::tech_cases::ub(op, a, c) {
                return v;
            }
            use crate::units::rec;
            match op {
                EE_UNITS_UB_UNITS_OF_TYPE => {
                    let Some(pid) = crate::units::player::with_player(a, |pl| pl.raw_id() as i32) else {
                        self.units.clear();
                        return 0;
                    };
                    i64::from(crate::units::uu_ffi::player_units_of_type(c as i32, pid, &mut self.units))
                }
                EE_UNITS_UB_LIST_UNIT => self.units[c as usize] as i64,
                EE_UNITS_UB_UNIT_TILES => {
                    crate::units::uu_ffi::unit_tiles(1, a, &mut self.tiles);
                    0
                }
                EE_UNITS_UB_UNITS_ON_TILES => {
                    crate::units::uu_ffi::units_on(&self.tiles, &mut self.units);
                    0
                }
                EE_UNITS_UB_LIST_SIZE => self.units.len() as i64,
                EE_UNITS_UB_LISTS_CLEAR => {
                    self.units.clear();
                    self.tiles.clear();
                    0
                }
                EE_UNITS_UB_LOADING_SAVED_GAME => i64::from(rec::loading_saved_game()),
                // units round 19 (was the C++ case over EEFOFindNewTargetNearOldTarget)
                EE_UNITS_UB_FIND_NEW_TARGET => i64::from(
                    crate::units::uu_search::game::find_new_target_screened(
                        &crate::units::uu_search::TargetScreen::NearOld { target: a, range: 25.0 },
                        rec::with_unit(b, |u| u.complex.mActiveGoal.map_or(0, crate::ids::GoalId::to_raw)).unwrap_or(0),
                        b,
                        c as i32,
                        d as i32,
                        e as i32,
                        1,
                        0,
                    ) != 0,
                ),
                _ => {
                    if let Some(v) = crate::units::uu_cases::ub(op, a, c) {
                        return v;
                    }
                    if let Some(v) = crate::units::uu_cases::calls::ub(op, a, b, c, d) {
                        return v;
                    }
                    if let Some(v) = crate::units::uu_cases::views::ub(op, a, c) {
                        return v;
                    }
                    if let Some(v) = crate::units::host_fwd::ub(self, op, a, b, c, d, f) {
                        return v;
                    }
                    crate::units::fo_fwd_view::ub_fwd(op, a, b, c, d, e).unwrap_or(0)
                }
            }
        }
        fn location_matrix(&mut self, unit: u64) -> [[f32; 4]; 4] {
            crate::units::host_fwd::unit_transform(unit)
        }
        fn target_profile(&mut self, unit: u64) -> TargetProfile {
            crate::units::rec::with_unit_and_class(unit, TargetProfile::read).unwrap_or_default()
        }
        fn enemy_influence(&mut self, player: u32, area: [i32; 4]) -> bool {
            crate::units::uu_host::read(|t| {
                let Some(world) = crate::world::WorldView::global(t) else {
                    return false;
                };
                let Some((table, size)) = world.influence_table() else {
                    return false;
                };
                influence_rect(area, size).is_some_and(|rect| table.sum_others_value(player, rect) > 0)
            })
        }
        fn search_regions(
            &mut self,
            unit: u64,
            [bottom, left, right, top]: [i32; 4],
            tile: [i32; 2],
            scale: f32,
        ) -> u64 {
            crate::units::uu_search::game::ee_units_sr_search_target(unit, [left, top, right, bottom], tile, scale)
        }
        fn search_list(&mut self, unit: u64, [x, y]: [i32; 2]) -> u64 {
            crate::units::uu_search::game::ee_units_sr_search_along_list(unit, x, y, 1.)
        }
    }

    /// Resolve the launch point, continent and destination in gameplay order. The
    /// pitch evaluation may re-enter the simulation, so read the wall flags afterwards.
    pub(crate) fn can_ballistic_hit(unit: u64, target: u64) -> bool {
        use crate::units::{cu_body, cu_world, rec, uu_fill, uu_line};
        let mut tag = [0.; 3];
        uu_fill::game::ee_units_lf_attach_point(unit, &mut tag);
        if cu_world::is_on_other_continent_than(&mut cu_body::game::Game::default(), unit, target) {
            return false;
        }
        let mut drop = [0.; 3];
        crate::combat::cg_query::ee_units_cgq_find_drop_location(unit, target, &mut drop);
        let stats = rec::with_unit(unit, |u| crate::ids::StatsHandle::opt_u64(u.unit.mStats)).unwrap_or(0);
        if uu_fill::game::ee_units_lf_ballistic_pitch(unit, stats, tag, drop, &mut 0.) == 0 {
            return false;
        }
        let over = rec::with_unit_and_class(unit, |w, u, c| {
            c.is_some_and(|c| c.fields.mShootsHigh)
                || w.upgrade(crate::ids::StatsHandle::opt_u64(u.unit.mStats))
                    .is_some_and(|s| s.fields.mCanFireOverWalls)
        })
        .unwrap_or(false);
        over || !uu_line::line_blocked_in_game(unit, target)
    }

    pub(crate) fn can_priest_convert(unit: u64, target: u64) -> bool {
        use crate::units::{rec, uc_is, ucp_people};
        target != 0
            && rec::with_unit_class(unit, |_, class| uc_is::is(uc_is::EE_UNITS_UC_IS_PRIEST, &class.fields, || false))
                .unwrap_or(false)
            && ucp_people::game::conversion(unit, target).0
    }

    /// Pack or unpack a building. Its child replacements must use the same
    /// command stream as the parent.
    pub fn replace_for_player(request: Replacement, mut commands: impl FnMut(UnitAction)) -> u64 {
        replace(&mut Game::new(&mut commands), request, true)
    }

    pub(crate) fn transfer_passengers(unit: u64, container: u64) {
        move_passengers(&mut Game::new(()), unit, container, |_, cargo, _| {
            board(unit, cargo, false);
        });
    }

    /// A fresh operation owns its scratch labels, collections, and search state.
    pub fn host() -> impl UbHost {
        Game::new(())
    }
}

#[cfg(test)]
#[path = "uu_body_tests.rs"]
mod tests;
