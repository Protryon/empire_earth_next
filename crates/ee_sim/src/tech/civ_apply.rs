//! The civilization builder's simulation in Rust (the civilization builder lane, round 2): an upgrade applied to a
//! player (`EECivilizationManager::ApplyUpgrade`, 0x281e4d, with its `EECBProcessUpgrade` over the category's unit
//! set, 0x2823e2/0x282409), one level on a class's upgrade (`ApplyUpgradeLevel`, 0x281ed3: civbuilder.yaml's applies,
//! `EECBUpgradeArmor` 0x28239e) and a civilization power granted (`EECivPowersManager::ApplyPower`, 0x2832a3:
//! civpowers.yaml's effects).
//!
//! Each class applies consecutive changes against live stats under one World
//! borrow. Population queries, health notifications and area recalculation
//! release that borrow before continuing with the next change.
//!
//! Determinism (RUST_PLAN 2.1): the C++'s `f32` operations in its order (`(float)long * value`, then the add), its
//! truncating casts (`(long)` as [`to_long`]: the x86-64 conversion, the "indefinite" value out of range), wrapping
//! integer adds in the C++ `long`'s width.

use crate::ids::{ClassId, PlayerId, TechnologyId};
use crate::tech::civ::{self, LevelEffect, PowerGrant};
use crate::tech::effects::GatherSlot;
use crate::unit_ids::EEUnitCategory;
use ee_data::generated::rules_gen::*;

/// A class upgrade's stats a level changes (`up_*`; the C++ `long`s as i64) and its class's base values (`class_*`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeTechCivStats {
    pub up_attack: f32,
    pub up_reload_time: i64,
    pub up_armor: [f32; 6],
    pub up_range: f32,
    pub up_line_of_sight: f32,
    pub up_max_velocity: f32,
    pub up_flight_time: i64,
    pub up_area_effect: f32,
    pub up_gather_times: [i64; 7],
    pub up_build_time_scale: f32,
    pub up_repair_rate: i64,
    pub up_area_effect_scale: f32,
    pub up_cost_scale: f32,
    pub class_attack: i64,
    pub class_reload_time: i64,
    pub class_armor: [i64; 6],
    pub class_range: f32,
    pub class_line_of_sight: f32,
    pub class_max_velocity: f32,
    pub class_flight_time: i64,
    pub class_area_effect: f32,
    pub class_gather_times: [i64; 7],
    pub class_repair_rate: i64,
    pub class_area_effect_scale: f32,
    /// the class's `category` as the C++ `long`
    pub class_category: EEUnitCategory,
}

/// One updated attribute. A stale snapshot must never overwrite the other
/// fields, even if media or visibility callbacks have run since the read.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UpgradeChange {
    Attack(f32),
    ReloadTime(i64),
    Armor([f32; 6]),
    Range(f32),
    LineOfSight(f32),
    Speed(f32),
    FlightTime(i64),
    AreaEffect(f32),
    GatherTimes([i64; 7]),
    BuildTime(f32),
    RepairRate(i64),
    AreaEffectScale(f32),
    Cost(f32),
}

use crate::units::player::{PlayerMutation, PlayerQuery};
use crate::units::player_units::Roster;

struct ClassStats(crate::ids::ClassId);

impl PlayerQuery for ClassStats {
    type Output = Option<EeTechCivStats>;

    fn read(self, world: &crate::World, player: Option<crate::ids::PlayerHandle>) -> Self::Output {
        // Check the requested slot first. For the base values, follow the
        // upgrade's actual class link, which can differ during replacement.
        world.class(self.0)?;
        let handle = *world.player_by_handle(player)?.objects.upgrades.get(self.0.index())?;
        let upgrade = world.upgrade(handle)?;
        let cl = &world.class(upgrade.class_id()?)?.fields;
        let up = &upgrade.fields;
        Some(EeTechCivStats {
            up_attack: up.attack,
            up_reload_time: up.reload_time as i64,
            up_armor: up.armor,
            up_range: up.range,
            up_line_of_sight: up.line_of_sight,
            up_max_velocity: up.max_velocity,
            up_flight_time: up.flight_time as i64,
            up_area_effect: up.area_effect,
            up_gather_times: up.gather_times.map(i64::from),
            up_build_time_scale: up.build_time_scale,
            up_repair_rate: up.repair_rate as i64,
            up_area_effect_scale: up.area_effect_scale,
            up_cost_scale: up.cost_scale,
            class_attack: cl.attack as i64,
            class_reload_time: cl.reload_time as i64,
            class_armor: cl.armor.map(i64::from),
            class_range: cl.range,
            class_line_of_sight: cl.line_of_sight,
            class_max_velocity: cl.max_velocity,
            class_flight_time: cl.flight_time as i64,
            class_area_effect: cl.area_effect,
            class_gather_times: cl.gather_times.map(i64::from),
            class_repair_rate: cl.repair_rate as i64,
            class_area_effect_scale: cl.area_effect_scale,
            class_category: cl.category,
        })
    }
}

/// A missing upgrade must skip the whole level, including powers.
struct HitPointFactor(crate::ids::ClassId);
impl PlayerQuery for HitPointFactor {
    type Output = Option<f32>;

    fn read(self, world: &crate::World, player: Option<crate::ids::PlayerHandle>) -> Self::Output {
        let id = self.0;
        ClassStats(id).read(world, player)?;
        Some(crate::units::player_civ::variant_factor(world, id))
    }
}

impl EeTechCivStats {
    pub fn hit_point_factor(world: &crate::World, player: Roster, unit_type: ClassId) -> Option<f32> {
        HitPointFactor(unit_type).query_in(world, player)
    }

    pub fn for_player(world: &crate::World, player: Roster, unit_type: ClassId) -> Option<Self> {
        ClassStats(unit_type).query_in(world, player)
    }
}

struct WriteStat {
    player: Roster,
    unit_type: ClassId,
    change: UpgradeChange,
}

impl PlayerMutation for WriteStat {
    type Output = ();
    fn apply_in(self, world: &mut crate::World) {
        let player = self.player.resolve_key(world);
        let Some(&handle) = world.player_by_handle(player).and_then(|p| p.objects.upgrades.get(self.unit_type.index()))
        else {
            return;
        };
        let Some((upgrade, table)) = world.upgrade_and_class_table_mut(handle) else {
            return;
        };
        let up = &mut upgrade.fields;
        match self.change {
            UpgradeChange::Attack(v) => up.attack = v,
            UpgradeChange::ReloadTime(v) => up.reload_time = v as i32,
            UpgradeChange::Armor(v) => up.armor = v,
            UpgradeChange::LineOfSight(v) => up.line_of_sight = v,
            UpgradeChange::FlightTime(v) => up.flight_time = v as i32,
            UpgradeChange::AreaEffect(v) => up.area_effect = v,
            UpgradeChange::GatherTimes(v) => up.gather_times = v.map(|x| x as i32),
            UpgradeChange::BuildTime(v) => up.build_time_scale = v,
            UpgradeChange::RepairRate(v) => up.repair_rate = v as i32,
            UpgradeChange::AreaEffectScale(v) => up.area_effect_scale = v,
            UpgradeChange::Cost(v) => up.cost_scale = v,
            UpgradeChange::Range(v) => {
                let (class, projectile) = upgrade.linked_classes(table);
                if let Some(class) = class {
                    crate::units::improve::set_range(
                        &mut upgrade.fields,
                        &class.fields,
                        projectile.map(|c| &c.fields),
                        v,
                    );
                }
            }
            UpgradeChange::Speed(v) => {
                if let Some(class) = upgrade.class_id().and_then(|id| table.get(id)) {
                    crate::units::stats::set_max_velocity(&mut upgrade.fields, &class.fields, v);
                }
            }
        }
    }
}

impl UpgradeChange {
    /// Re-resolve the published player and slot after any intervening sight
    /// or media work.
    pub fn write(self, world: &mut crate::World, player: Roster, unit_type: ClassId) {
        WriteStat { player, unit_type, change: self }.apply_in(world);
    }
}

pub enum PlayerChange {
    MiningLimit(i32),
    Technology { technology: TechnologyId, allow: bool },
}

#[derive(Clone, Copy)]
pub enum LevelValue {
    Fixed(f32),
    HitPoints(f32),
}

impl LevelValue {
    pub(super) fn resolve(self, factor: impl FnOnce() -> f32) -> f32 {
        match self {
            Self::Fixed(value) => value,
            Self::HitPoints(value) => (factor() + 1.) * value,
        }
    }
}

/// A category without sight callbacks can advance through multiple classes
/// under one borrow. Sight-sensitive changes arrive one class at a time,
/// with any game-variant factor already sampled before sight removal.
pub struct StatBatch<'a> {
    pub units: &'a [ClassId],
    pub value: LevelValue,
    pub changes: &'a [CivApply],
}

pub trait CivHost {
    fn apply_stats(&mut self, player: PlayerId, stats: StatBatch<'_>, sim_world: &mut crate::World);
    fn checked_value(
        &mut self,
        player: PlayerId,
        unit_type: ClassId,
        value: LevelValue,
        sim_world: &crate::World,
    ) -> Option<f32>;
    fn sight(&mut self, player: PlayerId, unit_type: ClassId, enabled: bool, sim_world: &mut crate::World);
    fn change_player(&mut self, player: PlayerId, change: PlayerChange, sim_world: &mut crate::World);
    fn research(&mut self, player: PlayerId, tech: TechnologyId, sim_world: &mut crate::World);
    fn research_if(
        &mut self,
        player: PlayerId,
        prerequisite: TechnologyId,
        tech: TechnologyId,
        sim_world: &mut crate::World,
    );
    fn pulse_sight(&mut self, player: PlayerId, unit_type: ClassId, radius: f32, sim_world: &mut crate::World);
    fn camouflage(&mut self, player: PlayerId, sim_world: &mut crate::World);
}

/// `(long)value` as the x86-64 build compiles it: toward zero, the conversion's "indefinite" value (the type's
/// minimum) for NaN or out of range.
pub fn to_long(value: f32) -> i32 {
    if std::mem::size_of::<i32>() == 4 {
        crate::tech::ftol(value)
    } else if (-9.223_372e18..9.223_372e18).contains(&value) {
        value as i64 as i32
    } else {
        i32::MIN
    }
}

/// The original's `long` held as i64.
fn long(v: i64) -> i32 {
    v as i32
}

/// A float stat by a non-share mode: + the value, or x (1 + the value).
pub fn mode_f32(current: f32, mode: i32, value: f32) -> f32 {
    if mode == K_CIV_MODE_ADD {
        current + value
    } else {
        current * (1.0f32 + value)
    }
}

/// An integer stat by a non-share mode (rounded).
pub fn mode_long(current: i32, mode: i32, value: f32) -> i32 {
    if mode == K_CIV_MODE_ADD {
        return current.wrapping_add(to_long(value + if value < 0.0 { -0.5f32 } else { 0.5f32 }));
    }
    to_long(current as f32 * (1.0f32 + value) + 0.5f32)
}

/// A share of a class's integer base, rounded, at least 1 (`EECBUpgradeArmor`, the flight time and repair rate).
fn share_at_least_one(base: i64, value: f32) -> i32 {
    let add = to_long(long(base) as f32 * value + 0.5f32);
    if add < 1 {
        1
    } else {
        add
    }
}

/// A share of a class's float base, at least 1.
fn share_f32_at_least_one(base: f32, value: f32) -> f32 {
    let add = base * value;
    if add < 1.0f32 {
        1.0f32
    } else {
        add
    }
}

/// `EECivilizationManager::ApplyUpgrade`: the upgrade's level for the player on every unit class of its category's
/// unit set; false without a level value.
impl civ::UpgradePlan {
    pub fn apply<H: CivHost>(&self, h: &mut H, player: PlayerId, sim_world: &mut crate::World) -> bool {
        let Some(targets) = &self.targets else {
            return false;
        };
        let value =
            if self.index == 2 { LevelValue::HitPoints(targets.value) } else { LevelValue::Fixed(targets.value) };
        if let LevelEffect::Stats { changes, sight: false } = &targets.effect {
            h.apply_stats(player, StatBatch { units: &targets.unit_types, value, changes }, sim_world);
        } else {
            // A missing upgrade must skip the entire power or sight change.
            for &unit_type in &targets.unit_types {
                if let Some(amount) = h.checked_value(player, unit_type, value, sim_world) {
                    apply_level(h, &targets.effect, unit_type, amount, player, sim_world);
                }
            }
        }
        true
    }
}

/// `ApplyUpgradeLevel`: what the level's attribute raises (civbuilder.yaml's applies) on the player's upgrade of a
/// unit class. An attribute that applies a power applies only its power; one that raises the line of sight takes
/// the class's units' sight off around it.
pub(super) fn apply_level<H: CivHost>(
    h: &mut H,
    effect: &LevelEffect,
    unit_type: ClassId,
    value: f32,
    player: PlayerId,
    sim_world: &mut crate::World,
) {
    let (changes, sight) = match effect {
        LevelEffect::Power(Some(power)) => return grant_power(h, player, power, sim_world),
        LevelEffect::Power(None) => return,
        LevelEffect::Stats { changes, sight } => (changes, *sight),
    };
    if sight {
        h.sight(player, unit_type, false, sim_world);
    }
    h.apply_stats(player, StatBatch { units: &[unit_type], value: LevelValue::Fixed(value), changes }, sim_world);
    if sight {
        h.sight(player, unit_type, true, sim_world);
    }
}

pub(super) enum StatStep {
    Skip,
    Write(UpgradeChange),
    Conversion,
    HighGround,
    HitPoints,
    Population(PopulationChange),
}

pub(super) fn conversion(factor: f32, mode: i32, value: f32) -> f32 {
    if mode == K_CIV_MODE_SHARE {
        factor * value
    } else {
        mode_f32(factor, mode, value)
    }
}
pub(super) fn high_ground(bonus: f32, mode: i32, value: f32) -> f32 {
    if mode == K_CIV_MODE_SHARE {
        bonus + value
    } else {
        mode_f32(bonus, mode, value)
    }
}

pub(super) struct PopulationChange {
    mode: i32,
    value: f32,
}

impl PopulationChange {
    pub(super) fn uses_limit(&self) -> bool {
        self.mode == K_CIV_MODE_SHARE
    }

    pub(super) fn bonus(self, current: i32, limit: i32) -> i32 {
        if self.uses_limit() {
            current.wrapping_add(to_long(limit as f32 * self.value + 0.5f32))
        } else {
            mode_long(current, self.mode, self.value)
        }
    }
}

/// Compute one change from the most recent class and player upgrade.
pub(super) fn stat_step(apply: &CivApply, mut s: EeTechCivStats, value: f32) -> StatStep {
    if apply.only_category.is_some_and(|only| only != s.class_category)
        || apply.except_category == Some(s.class_category)
    {
        return StatStep::Skip;
    }
    let mode = apply.mode;
    let share = mode == K_CIV_MODE_SHARE;
    let stat = match apply.stat {
        K_CIV_STAT_ATTACK => {
            if !share {
                s.up_attack = mode_f32(s.up_attack, mode, value);
            } else if long(s.class_attack) != 0 {
                s.up_attack += share_f32_at_least_one(long(s.class_attack) as f32, value);
            }
            UpgradeChange::Attack(s.up_attack)
        }
        K_CIV_STAT_HIT_POINTS => return StatStep::HitPoints,
        K_CIV_STAT_RELOAD_TIME => {
            let reload = long(s.up_reload_time);
            let reload = if !share {
                mode_long(reload, mode, value)
            } else {
                reload.wrapping_sub(to_long(long(s.class_reload_time) as f32 * value + 0.5f32))
            };
            s.up_reload_time = reload as i64;
            UpgradeChange::ReloadTime(s.up_reload_time)
        }
        K_CIV_STAT_ARMOR => {
            // EECBUpgradeArmor for the six kinds (whatever the mode)
            for k in 0..6 {
                s.up_armor[k] += share_at_least_one(s.class_armor[k], value) as f32;
            }
            UpgradeChange::Armor(s.up_armor)
        }
        K_CIV_STAT_RANGE => {
            s.up_range = if !share {
                mode_f32(s.up_range, mode, value)
            } else {
                s.up_range + share_f32_at_least_one(s.class_range, value)
            };
            UpgradeChange::Range(s.up_range)
        }
        K_CIV_STAT_LINE_OF_SIGHT => {
            if !share {
                s.up_line_of_sight = mode_f32(s.up_line_of_sight, mode, value);
            } else {
                s.up_line_of_sight += share_f32_at_least_one(s.class_line_of_sight, value);
            }
            UpgradeChange::LineOfSight(s.up_line_of_sight)
        }
        K_CIV_STAT_SPEED => {
            s.up_max_velocity = if !share {
                mode_f32(s.up_max_velocity, mode, value)
            } else {
                s.class_max_velocity * value + s.up_max_velocity
            };
            UpgradeChange::Speed(s.up_max_velocity)
        }
        K_CIV_STAT_FLIGHT_TIME => {
            let flight = long(s.up_flight_time);
            let flight = if !share {
                mode_long(flight, mode, value)
            } else {
                flight.wrapping_add(share_at_least_one(s.class_flight_time, value))
            };
            s.up_flight_time = flight as i64;
            UpgradeChange::FlightTime(s.up_flight_time)
        }
        K_CIV_STAT_AREA_EFFECT => {
            if !share {
                s.up_area_effect = mode_f32(s.up_area_effect, mode, value);
            } else {
                s.up_area_effect += s.class_area_effect * value;
            }
            UpgradeChange::AreaEffect(s.up_area_effect)
        }
        K_CIV_STAT_GATHER_TIME => {
            // a slot outside the seven: the original wrote past the array; nothing here
            let Some(slot) = GatherSlot::new(apply.slot) else {
                return StatStep::Skip;
            };
            let slot = slot.index();
            let gather = long(s.up_gather_times[slot]);
            let gather = if !share {
                mode_long(gather, mode, value)
            } else {
                gather.wrapping_sub(to_long(long(s.class_gather_times[slot]) as f32 * value + 0.5f32))
            };
            s.up_gather_times[slot] = gather as i64;
            UpgradeChange::GatherTimes(s.up_gather_times)
        }
        K_CIV_STAT_BUILD_TIME => {
            s.up_build_time_scale = if share {
                s.up_build_time_scale * (1.0f32 - value)
            } else {
                mode_f32(s.up_build_time_scale, mode, value)
            };
            UpgradeChange::BuildTime(s.up_build_time_scale)
        }
        K_CIV_STAT_CONVERSION => return StatStep::Conversion,
        K_CIV_STAT_REPAIR_RATE => {
            let repair = long(s.up_repair_rate);
            let repair = if !share {
                mode_long(repair, mode, value)
            } else {
                repair.wrapping_add(share_at_least_one(s.class_repair_rate, value))
            };
            s.up_repair_rate = repair as i64;
            UpgradeChange::RepairRate(s.up_repair_rate)
        }
        K_CIV_STAT_AREA_EFFECT_SCALE => {
            if !share {
                s.up_area_effect_scale = mode_f32(s.up_area_effect_scale, mode, value);
            } else {
                s.up_area_effect_scale += share_f32_at_least_one(s.class_area_effect_scale, value);
            }
            UpgradeChange::AreaEffectScale(s.up_area_effect_scale)
        }
        K_CIV_STAT_HIGH_GROUND => return StatStep::HighGround,
        K_CIV_STAT_POPULATION => return StatStep::Population(PopulationChange { mode, value }),
        K_CIV_STAT_COST => {
            s.up_cost_scale =
                if share { s.up_cost_scale * (1.0f32 - value) } else { mode_f32(s.up_cost_scale, mode, value) };
            UpgradeChange::Cost(s.up_cost_scale)
        }
        _ => return StatStep::Skip,
    };
    StatStep::Write(stat)
}

/// `EECivPowersManager::ApplyPower`: a bought power for a player: its technology researched, then civpowers.yaml's
/// effects (C++ primitives the data selects and parameterises).
fn grant_power<H: CivHost>(h: &mut H, player: PlayerId, power: &PowerGrant, sim_world: &mut crate::World) {
    h.research(player, TechnologyId::new(power.technology), sim_world);
    let Some(rule) = &power.rule else {
        return;
    };
    for e in &rule.effects {
        match e.action {
            K_POWER_RESEARCH_IF_RESEARCHED => {
                h.research_if(player, TechnologyId::new(e.if_tech), TechnologyId::new(e.tech), sim_world);
            }
            // Every sample is loaded with the sound table, and the preloader reads a
            // bought power's effect (`graphics_needed`).
            K_POWER_LOAD_SOUND | K_POWER_LOAD_EFFECT => {}
            K_POWER_PULSE_SIGHT => {
                if let Some(unit_type) = ClassId::from_record(e.unit_type) {
                    h.pulse_sight(player, unit_type, power.amount, sim_world);
                }
            }
            K_POWER_SET_MINING_LIMIT => {
                h.change_player(player, PlayerChange::MiningLimit(power.mining_limit), sim_world);
            }
            K_POWER_ENABLE_CAMOUFLAGE => {
                h.camouflage(player, sim_world);
            }
            K_POWER_DISALLOW_TECH => {
                h.change_player(
                    player,
                    PlayerChange::Technology { technology: TechnologyId::new(e.tech), allow: false },
                    sim_world,
                );
            }
            K_POWER_ALLOW_TECH => {
                h.change_player(
                    player,
                    PlayerChange::Technology { technology: TechnologyId::new(e.tech), allow: true },
                    sim_world,
                );
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod class_upgrade_tests {
    use super::*;
    use crate::ids::ClassId;
    use crate::world::{Player, UnitClass, UnitClassUpgrade};

    fn fixture() -> (crate::World, crate::ids::PlayerHandle, crate::ids::StatsHandle) {
        let mut w = crate::World::new();
        // Slot 7's upgrade is linked to class 1, not the requested slot.
        w.unit_classes_mut().insert(ClassId::new(7), UnitClass::new());
        let mut class = UnitClass::new();
        class.fields.category = EEUnitCategory::kUnitCategoryLand;
        class.fields.gather_times[1] = 9;
        class.fields.max_velocity = 2.0;
        class.fields.acceleration = 3.0;
        class.links.projectile_class = Some(ClassId::new(2));
        w.unit_classes_mut().insert(ClassId::new(1), class);
        let mut projectile = UnitClass::new();
        projectile.fields.acceleration = 4.0;
        w.unit_classes_mut().insert(ClassId::new(2), projectile);
        let mut upgrade = UnitClassUpgrade::new(Some(ClassId::new(1)));
        upgrade.fields.attack = 3.0;
        upgrade.fields.armor[2] = 4.0;
        let handle = w.register_upgrade(upgrade);
        let mut player = Box::new(Player::new());
        player.objects.upgrades = vec![None; 8];
        player.objects.upgrades[7] = Some(handle);
        let player = w.register_unplaced_player(player);
        (w, player, handle)
    }

    #[test]
    fn a_class_reads_its_upgrade_and_the_linked_base() {
        let (w, player, _) = fixture();
        let stats = ClassStats(ClassId::new(7)).read(&w, Some(player)).unwrap();
        assert_eq!((stats.up_attack, stats.class_category), (3.0, EEUnitCategory::kUnitCategoryLand));
        assert_eq!((stats.up_armor[2], stats.class_gather_times[1]), (4.0, 9));
    }

    #[test]
    fn a_class_without_an_upgrade_or_an_unlisted_class_returns_nothing() {
        let (mut w, player, handle) = fixture();
        assert_eq!(ClassStats(ClassId::new(1)).read(&w, Some(player)), None);
        w.player_by_handle_mut(player).unwrap().objects.upgrades[6] = Some(handle);
        assert_eq!(ClassStats(ClassId::new(6)).read(&w, Some(player)), None);
        drop(w.remove_upgrade(handle));
        assert_eq!(ClassStats(ClassId::new(7)).read(&w, Some(player)), None);
    }

    #[test]
    fn a_stat_change_only_writes_the_current_upgrade() {
        let (mut w, player, handle) = fixture();
        let write = |change| WriteStat { player: Roster::Player(Some(player)), unit_type: ClassId::new(7), change };
        let update = write(UpgradeChange::GatherTimes([0, 0, 0, 0, 0, 0, 12]));
        let mut replacement = UnitClassUpgrade::new(Some(ClassId::new(1)));
        replacement.fields.attack = 7.;
        let new = w.register_upgrade(replacement);
        w.player_by_handle_mut(player).unwrap().objects.upgrades[7] = Some(new);
        update.apply_in(&mut w);
        let up = &w.upgrade(new).unwrap().fields;
        assert_eq!((up.gather_times[6], up.gather_times[5]), (12, 0));
        assert_eq!(up.attack, 7.);
        assert_eq!(w.upgrade(handle).unwrap().fields.gather_times[6], 0);
        write(UpgradeChange::Speed(4.0)).apply_in(&mut w);
        write(UpgradeChange::Range(8.0)).apply_in(&mut w);
        let up = &w.upgrade(new).unwrap().fields;
        assert_eq!(up.acceleration, 6.0);
        assert_eq!(up.range, 8.0);
        assert!(up.launch_speed > 0.0);
    }
}
