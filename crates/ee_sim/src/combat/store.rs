//! Combat snapshots read directly from the borrowed simulation world. The unit arena
//! also holds units outside player lists, including casualties still named by goals.
//! Resolve stats when queried because upgrades modify their values in place.
//! Float fields retain their exact bit patterns.

use crate::combat::goals::{CombatGoal, EeCombatConditionIn, EeCombatStepIn};
use crate::combat::shots::EeCombatHealWorkIn;
use crate::game_ids::ResourceType;
use crate::ids::{ClassId, FamilyId};
use crate::ids::{PlayerHandle, PlayerId, RecordedPlayer, StatsHandle, UnitHandle};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitGoalKind;
use crate::unit_ids::{Domains, EEUnitCategory, EEUnitTriggerID};

/// Fields used by combat queries and goal evaluation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeCombatStoredUnit {
    /// the handle of the unit the record is of
    pub object: Option<UnitHandle>,
    /// `player` (the player object of the list that holds the unit: `RTSPlayer::InsertUnit` sets both)
    pub player: Option<PlayerHandle>,
    /// `RTSUnit::mUnitID`
    pub id: u32,
    /// the object's class
    pub object_kind: crate::units::kinds::ObjectKind,
    /// `complex_unit`
    pub complex: StoredComplex,
    pub built: u8,
    /// `is_cloakable`, `is_cloaked`, `herd != NULL`, `container != NULL`
    pub cloakable: u8,
    pub cloaked: u8,
    pub herd: u8,
    pub container: u8,
    /// the class's `IsCrusader()`, `is_paratrooper_bomber`, `is_wall`, `is_projectile`, `is_melee`, `domains`,
    /// `IsLandBuilding()` (0: no class)
    pub crusader: u8,
    pub paratrooper_bomber: u8,
    pub wall: bool,
    pub projectile: bool,
    pub melee: bool,
    pub domains: Domains,
    pub land_building: u8,
    /// `mGoalState->mKind`, -1 for none
    pub goal_kind: Option<EEUnitGoalKind>,
    /// The tile, `None` off the map.
    pub tile: Option<[i32; 2]>,
    pub hit_points: i32,
    /// No class is distinct from a class with a full-width type ID.
    pub unit_type: Option<ClassId>,
    pub set_roles: Option<ee_data::unit_roles::Roles>,
    pub category: Option<EEUnitCategory>,
    /// `mCommand ? mCommand->mType : 0`
    pub command: EEUnitActionID,
    /// the location's x, y, z as float bits
    pub location: [u32; 3],
    /// `velocity`, the class's `GetHealThreshold()` (0: no class) as float bits
    pub velocity: u32,
    pub heal_threshold: u32,
    pub target_search_timer: i32,
    pub reload_timer: i32,
    pub rotting_away_time: i32,
    pub flight_time: i32,
    /// `cloaked` (the cloak's timer, an `unsigned long`)
    pub cloak_timer: u32,
    /// the class's `family`, `cloak_radius` (0: no class)
    pub family: FamilyId,
    pub cloak_radius: i32,
    /// Read both fields after a damage reaction, before settling a hunt.
    pub resource_type: ResourceType,
    pub resource_amount: i32,
    /// `stats` (the upgrade's handle): the stats table's key ([`stats_of_in`])
    pub stats: Option<StatsHandle>,
}

impl EeCombatStoredUnit {
    /// The tile for what measures from it: far from everything off the map, (0, 0) for no unit (the empty record).
    pub fn tile_or_far(&self) -> [i32; 2] {
        let none = if self.object.is_some() { crate::world::unit_fields::EeUnitsRtsUnitFields::OFF_MAP } else { 0 };
        self.tile.unwrap_or([none; 2])
    }
}

impl EeCombatStoredUnit {
    pub(super) fn has_role(&self, role: ee_data::unit_roles::Role) -> bool {
        self.category.is_some()
            && self.unit_type.is_some_and(|unit_type| role.is_of(self.set_roles, unit_type, self.category))
    }
}

/// Stats used by combat, with floats represented by their bits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeCombatStoredStats {
    /// `scale`, `range`, `max_velocity`, `attack`
    pub scale: u32,
    pub range: u32,
    pub max_velocity: u32,
    pub attack: u32,
    /// `flight_time`, `reload_time`, `max_hit_points`, `healing_points`
    pub flight_time: i32,
    pub reload_time: i32,
    pub max_hit_points: i32,
    pub healing_points: i32,
    /// `armor[6]` (float bits)
    pub armor: [u32; 6],
    /// `can_fire_over_walls`
    pub can_fire_over_walls: u8,
}

/// What `EEUnit::mComplexUnit` names.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StoredComplex {
    #[default]
    None,
    /// The unit itself.
    Itself,
    /// Another object, which the units' arena has.
    Other,
}

pub use crate::units::players::PlayerRecord as EeCombatStoredPlayer;

/// The record of a unit object in `w` (`None` without one; in unit tests checks the fixture's overrides first).
pub fn unit_of_in(w: &crate::World, object: Option<UnitHandle>) -> Option<EeCombatStoredUnit> {
    let object = object?;
    #[cfg(test)]
    if let Some(u) = w.combat_records.units.get(&object).copied() {
        return Some(u);
    }
    Some(unit_record(w, w.units().get_by_handle(object)?))
}

/// The caller already resolved the arena generation in this borrow.
pub(super) fn unit_record(w: &crate::World, u: &crate::world::Unit) -> EeCombatStoredUnit {
    let object_kind = u.rts.object_kind;
    let mut out = EeCombatStoredUnit {
        object: u.key(),
        player: u.rts.player.and_then(|pid| w.player_key(pid)),
        id: u.rts.unit_id,
        object_kind,
        goal_kind: None,
        unit_type: None,
        tile: u.rts.tile_xy,
        ..Default::default()
    };
    if object_kind.is_unit() {
        out.complex = if u.unit.complex_unit.is_some() { StoredComplex::Itself } else { StoredComplex::None };
        out.hit_points = u.unit.hit_points;
        out.resource_type = u.unit.resource_type;
        out.resource_amount = u.unit.resource_amount;
        out.stats = u.unit.stats;
        if let Some(cls) = u.unit.unit_class.and_then(|cid| w.class(cid)) {
            let cf = &cls.fields;
            out.category = Some(cf.category);
            out.unit_type = Some(cf.unit_type);
            out.set_roles = cf.set_roles;
            out.domains = cf.domains;
            out.land_building = u8::from(cf.is_land_building_class);
            out.family = cf.family;
            out.cloak_radius = cf.cloak_radius;
            out.crusader = u8::from(cf.is_crusader());
            out.paratrooper_bomber = u8::from(cf.is_paratrooper_bomber);
            out.heal_threshold = cf.heal_threshold.to_bits();
            out.wall = cf.is_wall;
            out.projectile = cf.is_projectile;
            out.melee = cf.is_melee;
        }
    }
    if object_kind.is_complex() {
        out.built = u8::from(u.complex.is_built);
        out.cloakable = u8::from(u.complex.is_cloakable);
        out.cloaked = u8::from(u.complex.is_cloaked);
        out.herd = u8::from(u.complex.herd.is_some());
        out.container = u8::from(u.complex.container.is_some());
        out.goal_kind = w.goals().kind(u.complex.goal_state);
        out.command = crate::units::script::command_kind(w, u.complex.command);
        let m = u.physical_model.location.m;
        out.location = [m[0][3].to_bits(), m[1][3].to_bits(), m[2][3].to_bits()];
        out.velocity = u.complex.velocity.to_bits();
        out.target_search_timer = u.complex.target_search_timer;
        out.reload_timer = u.complex.reload_timer;
        out.rotting_away_time = u.complex.rotting_away_time;
        out.flight_time = u.complex.flight_time;
        out.cloak_timer = u.complex.cloaked;
    }
    out
}

/// The diplomacy table of a player object in `w` (`None` without one; in unit tests checks overrides first).
pub fn player_of_in(w: &crate::World, player: Option<PlayerHandle>) -> Option<EeCombatStoredPlayer> {
    let player = player?;
    #[cfg(test)]
    if let Some(p) = w.combat_records.players.get(&player).copied() {
        return Some(p);
    }
    if let Some(p) = w.unit_players.get(player) {
        return Some(*p);
    }
    w.player_by_handle(player).map(EeCombatStoredPlayer::from)
}

/// The stats record of a stats object (`EEUnitClassUpgrade*` handle) in `w` (`None` without one).
pub fn stats_of_in(w: &crate::World, stats: Option<StatsHandle>) -> Option<EeCombatStoredStats> {
    let stats = stats?;
    #[cfg(test)]
    if let Some(s) = w.combat_records.stats.get(&stats).copied() {
        return Some(s);
    }
    let s = &w.upgrade(stats)?.fields;
    Some(EeCombatStoredStats {
        scale: s.scale.to_bits(),
        range: s.range.to_bits(),
        max_velocity: s.max_velocity.to_bits(),
        attack: s.attack.to_bits(),
        flight_time: s.flight_time,
        reload_time: s.reload_time,
        max_hit_points: s.max_hit_points,
        healing_points: s.healing_points,
        armor: s.armor.map(f32::to_bits),
        can_fire_over_walls: u8::from(s.can_fire_over_walls),
    })
}

/// The stats of a unit object (`GetStats()`) in `w`: its record's stats object's fields (`None` without either).
pub fn unit_stats_in(w: &crate::World, object: Option<UnitHandle>) -> Option<EeCombatStoredStats> {
    unit_of_in(w, object).and_then(|r| stats_of_in(w, r.stats))
}

/// Combat reads the stance toward Nature when the other player is missing.
/// A recorded number outside the table has no stance at all.
pub(super) fn player_number_in(w: &crate::World, player: Option<PlayerHandle>) -> RecordedPlayer {
    player_of_in(w, player).map_or(PlayerId::GAIA.into(), |p| p.id)
}

pub(super) fn at_war_in(w: &crate::World, player: Option<PlayerHandle>, other: RecordedPlayer) -> bool {
    player_of_in(w, player).is_some_and(|p| p.at_war(other))
}

/// `EECombatFillCondition`'s store part: the record zeroed, then the unit's and the target's (`target`; its complex
/// unit `complex`) fields in the original's order, the unit's and the target's stats from `w`
/// (0 without a stats object). The caller adds `human`.
pub fn fill_condition(
    w: &crate::World,
    i: &mut EeCombatConditionIn,
    kind: CombatGoal,
    unit: Option<UnitHandle>,
    event: EEUnitTriggerID,
    target: Option<UnitHandle>,
    complex: Option<UnitHandle>,
) {
    // (without a target the record holds the tile (0, 0): no target is not one off the map)
    *i = EeCombatConditionIn { kind, event, target_tile: Some([0; 2]), ..Default::default() };
    let u = unit_of_in(w, unit).unwrap_or_default();
    i.unit_id = u.id;
    i.goal_kind = u.goal_kind;
    i.reload_timer = u.reload_timer;
    i.herd = i32::from(u.herd);
    i.crusader = i32::from(u.crusader);
    i.paratrooper_bomber = i32::from(u.paratrooper_bomber);
    i.heal_threshold = f32::from_bits(u.heal_threshold);
    i.cloaked = u.cloak_timer;
    i.flight_time = u.flight_time;
    if let Some(s) = stats_of_in(w, u.stats) {
        i.range = f32::from_bits(s.range);
        i.reload_time = s.reload_time;
        i.fire_over_walls = i32::from(s.can_fire_over_walls);
        i.flight_time_max = s.flight_time;
    }
    let Some(t) = unit_of_in(w, target) else { return };
    i.has_target = 1;
    if let Some(s) = stats_of_in(w, t.stats) {
        i.target_attack = f32::from_bits(s.attack);
        i.target_max_hp = s.max_hit_points;
    }
    i.target_id = t.id;
    i.target_hp = t.hit_points;
    i.target_tile = t.tile;
    if let Some(c) = unit_of_in(w, complex) {
        i.target_complex = 1;
        i.target_velocity = f32::from_bits(c.velocity);
        i.target_cloakable = i32::from(c.cloakable);
        // `GetIsCloaked()`: `is_cloakable ? is_cloaked : false`
        i.target_cloaked = i32::from(c.cloakable != 0 && c.cloaked != 0);
        i.target_container = i32::from(c.container);
    }
    i.target_same_player = i32::from(t.player == u.player);
    if t.player.is_some() && u.player.is_some() {
        let (own, other) =
            (player_of_in(w, u.player).unwrap_or_default(), player_of_in(w, t.player).unwrap_or_default());
        i.target_enemy = i32::from(own.at_war(other.id));
        i.target_enemy_of = i32::from(other.at_war(own.id));
    }
    if t.unit_type.is_some() {
        i.target_cloak_radius = t.cloak_radius;
        i.target_family = t.family;
        i.target_category = t.category;
        i.target_land_building = i32::from(t.land_building);
    }
}

/// `EECombatFillStep`: the record zeroed, the unit's command and id, the target's id (0 without one), the unit's
/// reload time and fire over walls (its stats).
pub fn fill_step(
    w: &crate::World,
    i: &mut EeCombatStepIn,
    kind: CombatGoal,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
) {
    *i = EeCombatStepIn { kind, ..Default::default() };
    let u = unit_of_in(w, unit).unwrap_or_default();
    i.command = u.command;
    i.unit_id = u.id;
    i.target_id = unit_of_in(w, target).map_or(0, |t| t.id);
    if let Some(s) = stats_of_in(w, u.stats) {
        i.reload_time = s.reload_time;
        i.fire_over_walls = i32::from(s.can_fire_over_walls);
    }
}

/// `EEUGHealUnit::Work`'s record, its store part: zeroed, the healer's command, the target's hit points and players
/// (the enemy table only for another player's target, both players there), the healer's healing points and the
/// target's max hit points (their stats). The caller adds the cinematic flag, the goal's elapsed time and the tick.
pub fn fill_heal_work(
    w: &crate::World,
    i: &mut EeCombatHealWorkIn,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
) {
    *i = EeCombatHealWorkIn::default();
    let u = unit_of_in(w, unit).unwrap_or_default();
    i.command = u.command;
    i.healing = stats_of_in(w, u.stats).map_or(0, |s| s.healing_points);
    let Some(t) = unit_of_in(w, target) else { return };
    i.has_target = 1;
    i.target_hp = t.hit_points;
    i.max_hp = stats_of_in(w, t.stats).map_or(0, |s| s.max_hit_points);
    i.same_player = i32::from(u.player == t.player);
    if i.same_player == 0 && t.player.is_some() && u.player.is_some() {
        let own = player_number_in(w, u.player);
        i.target_enemy_of = i32::from(at_war_in(w, t.player, own));
    }
}

#[cfg(test)]
#[path = "store_tests.rs"]
pub(crate) mod tests;
