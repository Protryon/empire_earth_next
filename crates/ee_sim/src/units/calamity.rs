//! The cast calamity goal whole in Rust (RUST_PLAN R5b.4, the seventeenth round): `EEUGCastCalamity`'s state (the
//! casting unit, the target unit, the tile, the calamity's technology) and every body (the casting `Step` with its
//! placement and cast, the triggers, the target location, `SetOwner`, `ReplaceUnit`, the copy, the checksum, the
//! texts, `Save`, `Load`, `RepairPointers`, the destructor's releases) by the goal's object. The C++ class is gone:
//! a cast is an `EEUGRust` of kind `kGoalCastCalamity` (ee/EEUGRust.h) over the Rust goals' host (rust_goal.rs);
//! the cast, attempt count and power charge use the same world after animation callbacks.
//!
//! Determinism (RUST_PLAN 2.1): the range is the original's `unsigned long` (wrapping sums and square), compared with
//! the `float` squared distance after the conversion to `float`; `UMFloatToLong` is `lrintf`.

use crate::ids::{GoalId, UnitHandle};
use crate::units::goal_obj::{detach_for, GoalOrder};
use crate::units::physics::lrintf;
use crate::units::rust_goal::GoalUpdate;
use crate::units::rust_goal::{base_condition, hex8, EeUnitsGoalIo, GoalHost, Held, TRIGGER_UNIT_FACING_NOT_REQUIRED};
use crate::units::rust_goal::{GoalAction, GoalArgs};
use crate::world::goal::GoalKind;

/// `kActionReacquireGoal`, `kActionCalamityPreCast`, `kActionCastCalamity`, `kActionFaceEnemyUnit`
const ACTION_REACQUIRE_GOAL: i64 = 5001;
const ACTION_CALAMITY_PRE_CAST: i64 = 2030;
const ACTION_CAST_CALAMITY: i64 = 2017;
const ACTION_FACE_ENEMY_UNIT: i64 = 2012;
/// the triggers the goal answers
const TRIGGER_CALAMITY_TARGET_STILL_VALID: i64 = 15007;
const TRIGGER_FACING_ENEMY_UNIT: i64 = 2027;
const TRIGGER_UNIT_IN_WEAPON_RANGE: i64 = 2013;
const TRIGGER_ENEMY_UNIT_DESTROYED: i64 = 2003;
const TRIGGER_ENEMY_UNIT_UNDETECTABLE: i64 = 2059;
/// the unit set whose classes add their weapon range to the calamity's (0x91); the calamity that uses the weapon
/// range alone (0x17); the two calamities cast at the caster (0x77c, 0x1b6c)
const SET_RANGE_PLUS_WEAPON: i64 = 0x91;
const CALAMITY_WEAPON_RANGE: i64 = 0x17;
const TECH_AT_SOURCE_A: i32 = ee_data::known::tech::TELEPORT;
const TECH_AT_SOURCE_B: i32 = ee_data::known::tech::CONQUISTADORS_SPELL;
/// a tile off the map (`mTileX` of a removed unit)
const TILE_NONE: i64 = -10000;

/// One cast's state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cast {
    pub(super) source: Held,
    pub(super) target: Held,
    pub(super) x: i32,
    pub(super) y: i32,
    technology: i32,
}

impl Cast {
    pub(super) fn new(
        source: Option<UnitHandle>,
        target: Option<UnitHandle>,
        [x, y]: [i32; 2],
        technology: i32,
    ) -> Self {
        Self { source: Held::of(source), target: Held::of(target), x, y, technology }
    }

    pub(super) fn install(self, world: &mut crate::World, goal: GoalId) {
        for link in [self.source, self.target] {
            if let Held::Object(unit) = link {
                super::step::UnitStep::for_tick(world, unit).retain();
            }
        }
        GoalUpdate::Calamity(self).apply_in(world.goals_mut(), goal);
    }

    fn repair_links(&mut self, mut retain: impl FnMut(u32, super::ffi::UnitLookup) -> Option<UnitHandle>) -> i32 {
        use super::ffi::UnitLookup;
        let source = self.source.saved_id();
        let target = self.target.saved_id();
        self.source = if source == u32::MAX { Held::None } else { Held::of(retain(source, UnitLookup::Live)) };
        self.target = if self.source == Held::None || target == u32::MAX {
            Held::None
        } else {
            Held::of(retain(target, UnitLookup::Held))
        };
        if self.source == Held::None {
            3
        } else {
            0
        }
    }

    pub(super) fn goal_location_in(&self, world: &crate::World) -> [f32; 3] {
        match self.target {
            Held::Object(unit) => super::unit_geom::position_of_in(world, unit),
            _ => world.map().and_then(|map| map.tile_location(self.x, self.y)).unwrap_or([0.; 3]),
        }
    }

    pub(super) fn technology(&self) -> i32 {
        self.technology
    }
}

/// The empty goal of `EEUGCastCalamity(inArg)` (the load's): no units, tile -10000, technology 100000.
pub(super) const EMPTY: Cast =
    Cast { source: Held::None, target: Held::None, x: -10000, y: -10000, technology: 100000 };

fn state_for(owner: &dyn crate::world::game_hooks::GameWorld, goal: GoalId, sim_world: &crate::World) -> Cast {
    use crate::units::rust_goal::BodySnapshot;
    match GoalOrder::read_for(owner, goal, sim_world).body {
        BodySnapshot::Calamity(state) => state,
        _ => EMPTY,
    }
}

fn state(host: &dyn CalamityHost, goal: GoalId, sim_world: &crate::World) -> Cast {
    state_for(host.world_owner(), goal, sim_world)
}

fn put_for(owner: &dyn crate::world::game_hooks::GameWorld, goal: GoalId, state: Cast, sim_world: &mut crate::World) {
    GoalUpdate::Calamity(state).apply_for(owner, goal, sim_world);
}

fn put(host: &dyn CalamityHost, goal: GoalId, state: Cast, sim_world: &mut crate::World) {
    put_for(host.world_owner(), goal, state, sim_world);
}

/// One immutable class read per goal decision. The node's calamity index and the
/// class record's kind are distinct in the original data.
#[derive(Clone, Copy, Default)]
pub struct CastClass {
    pub index: i64,
    pub calamity: i64,
    pub target: Option<crate::tech::calamity_class::TargetKind>,
    pub range: i32,
    pub cost: i32,
    pub volcano_unit: Option<i32>,
}

/// Missing class data uses the original long-range fallback. Read the
/// weapon stats only for classes which actually use the weapon's range.
fn cast_range(class: Option<CastClass>, adds_weapon: bool, weapon: impl FnOnce() -> f32) -> u32 {
    match class {
        None => 1000,
        Some(c) if adds_weapon => c.range.wrapping_add(lrintf(weapon())) as u32,
        Some(c) if c.index == CALAMITY_WEAPON_RANGE => lrintf(weapon()) as u32,
        Some(c) => c.range as u32,
    }
}

impl Cast {
    pub(super) fn in_range(self, world: &crate::World, unit: UnitHandle) -> bool {
        use super::unit_geom::{distance_squared_to_unit_of_in, position_of_in};
        let class = CastClass::read_in(world, unit, self.technology);
        let caster = crate::world::UnitView::from_world_handle(world, unit).expect("a unit handle");
        let adds = class.is_some()
            && crate::app::unit_sets::contains_in(
                world,
                SET_RANGE_PLUS_WEAPON as usize,
                caster.class_in(world).map_or(0, |c| c.unit_type()) as u32,
            );
        let range = cast_range(class, adds, || caster.stats().expect("a unit's stats").range());
        let limit = range.wrapping_mul(range) as f32;
        if let Held::Object(t) = self.target {
            return if range == 0 {
                crate::combat::leaves::goal_contact(world, Some(unit), Some(t))
            } else {
                distance_squared_to_unit_of_in(world, unit, t) <= limit
            };
        }
        let from = position_of_in(world, unit);
        let mut to = if matches!(self.technology, TECH_AT_SOURCE_A | TECH_AT_SOURCE_B) {
            position_of_in(world, self.source.object().expect("a cast at its source has one"))
        } else {
            self.goal_location_in(world)
        };
        if let Held::Object(source) = self.source {
            let height = crate::world::UnitView::from_world_handle(world, source).expect("a unit handle").height();
            if height > 0. {
                to[2] = height;
            }
        }
        distance_squared(from, to) <= limit
    }
}

/// The calamity classes' and the units' calls (the FFI adapter; the tests' mock).
pub trait CalamityHost: GoalHost {
    fn install_cast(&mut self, goal: GoalId, cast: Cast, sim_world: &mut crate::World) {
        super::goal_obj::GoalLinks::Cast(cast).run(self.world_owner(), goal, sim_world);
    }
    fn repair_cast(&mut self, goal: GoalId, sim_world: &mut crate::World) -> i32 {
        super::goal_obj::GoalLinks::SavedCast.run(self.world_owner(), goal, sim_world)
    }
    /// Select the live command and enter casting physics for Cast and Face.
    fn next_step(&mut self, goal: GoalId, unit: UnitHandle, sim_world: &mut crate::World) -> Option<CastStep>;
    fn place_volcano(&mut self, unit_class: i32, unit: UnitHandle, x: i32, y: i32, sim_world: &mut crate::World);
    /// Always drop the path after animation. Only the cast animation issues an order.
    fn after_animation(&mut self, unit: UnitHandle, order: Option<Cast>, sim_world: &mut crate::World);
    fn evaluate_cast(&mut self, goal: GoalId, unit: UnitHandle, trigger: CastTrigger, sim_world: &crate::World)
        -> bool;
    fn unit_height(&mut self, unit: UnitHandle, sim_world: &crate::World) -> f32;
    /// the unit's `mComplexUnit`
    fn complex_unit(&mut self, unit: UnitHandle, sim_world: &crate::World) -> Option<UnitHandle>;
}

/// `EEUGCastCalamity(source, target, x, y, technology, arg)`: both units referenced.
#[allow(clippy::too_many_arguments)]
pub fn create(
    goal: GoalId,
    source: Option<UnitHandle>,
    target: Option<UnitHandle>,
    x: i32,
    y: i32,
    technology: i32,
    host: &mut dyn CalamityHost,
    sim_world: &mut crate::World,
) {
    host.install_cast(goal, Cast::new(source, target, [x, y], technology), sim_world);
}

/// `EEUGCastCalamity(inArg)`
#[cfg(test)]
pub fn create_empty(goal: GoalId, sim_world: &mut crate::World) {
    put_for(crate::units::rust_goal::TEST_GOAL_OWNER, goal, EMPTY, sim_world);
}

/// The destructor: the source and the target released.
pub fn destroy(goal: GoalId, host: &mut dyn CalamityHost, sim_world: &mut crate::World) {
    if let Some(GoalKind::Calamity(state)) = detach_for(host.world_owner(), goal, sim_world) {
        release(state, host, sim_world);
    }
}

pub(super) fn release(c: Cast, host: &mut dyn CalamityHost, sim_world: &mut crate::World) {
    if let Held::Object(s) = c.source {
        host.dereference(s, sim_world);
    }
    if let Held::Object(t) = c.target {
        host.dereference(t, sim_world);
    }
}

/// The technology, the tile and the target unit (0: none).
#[cfg(test)]
pub fn fields(goal: GoalId, sim_world: &crate::World) -> (i32, i32, i32, Option<UnitHandle>) {
    let c = state_for(crate::units::rust_goal::TEST_GOAL_OWNER, goal, sim_world);
    (c.technology, c.x, c.y, c.target.object())
}

/// `SetOwner`: a new source, the reference moved.
pub fn set_owner(goal: GoalId, source: Option<UnitHandle>, host: &mut dyn CalamityHost, sim_world: &mut crate::World) {
    let mut c = state(host, goal, sim_world);
    if let Held::Object(s) = c.source {
        host.dereference(s, sim_world);
    }
    c.source = Held::of(source);
    put(host, goal, c, sim_world);
    if let Some(source) = source {
        host.reference(source, sim_world);
    }
}

/// `ReplaceUnit`: a target whose complex unit is `old` becomes `new` (the reference moved).
pub fn replace_unit(
    goal: GoalId,
    old: Option<UnitHandle>,
    new: Option<UnitHandle>,
    host: &mut dyn CalamityHost,
    sim_world: &mut crate::World,
) {
    let mut c = state(host, goal, sim_world);
    let Held::Object(t) = c.target else { return };
    if host.complex_unit(t, sim_world) != old {
        return;
    }
    host.dereference(t, sim_world);
    c.target = Held::of(new);
    put(host, goal, c, sim_world);
    if let Some(new) = new {
        host.reference(new, sim_world);
    }
}

/// `GetGoalLocation`: the target unit's position, else the tile's location.
pub fn goal_location(goal: GoalId, host: &mut dyn CalamityHost, sim_world: &crate::World) -> [f32; 3] {
    goal_location_of(state(host, goal, sim_world), host, sim_world)
}
fn goal_location_of(c: Cast, host: &mut dyn CalamityHost, sim_world: &crate::World) -> [f32; 3] {
    match c.target {
        Held::Object(t) => host.unit_position(t, sim_world),
        _ => host.tile_location(i64::from(c.x), i64::from(c.y), sim_world),
    }
}

/// Where the calamity goes: the target unit, the source itself for two technologies, else the tile; at the source's
/// height when it flies.
pub fn target_location(goal: GoalId, host: &mut dyn CalamityHost, sim_world: &crate::World) -> [f32; 3] {
    target_location_of(state(host, goal, sim_world), host, sim_world)
}
fn target_location_of(c: Cast, host: &mut dyn CalamityHost, sim_world: &crate::World) -> [f32; 3] {
    let mut p = if let Held::Object(t) = c.target {
        host.unit_position(t, sim_world)
    } else if c.technology == TECH_AT_SOURCE_A || c.technology == TECH_AT_SOURCE_B {
        host.unit_position(c.source.object().expect("a cast at its source has one"), sim_world)
    } else {
        host.tile_location(i64::from(c.x), i64::from(c.y), sim_world)
    };
    // (the original read the source's height unguarded)
    if let Held::Object(s) = c.source {
        let height = host.unit_height(s, sim_world);
        if height > 0.0 {
            p[2] = height;
        }
    }
    p
}

/// The order is copied before animation. The class, player and power are resolved again afterwards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CastStep {
    Place { index: i32, at: [i32; 2] },
    Cast(Cast),
    Face,
}

impl Cast {
    pub(super) fn next_step(self, command: i64, class: impl FnOnce(i32) -> Option<CastClass>) -> Option<CastStep> {
        match command {
            ACTION_CALAMITY_PRE_CAST => {
                Some(CastStep::Place { index: class(self.technology)?.volcano_unit?, at: [self.x, self.y] })
            }
            ACTION_CAST_CALAMITY => Some(CastStep::Cast(self)),
            ACTION_FACE_ENEMY_UNIT => Some(CastStep::Face),
            _ => None,
        }
    }
    pub(super) fn from_record(record: &super::goal_obj::GoalRecord<'_>) -> Self {
        match record.kind {
            Some(GoalKind::Calamity(c)) => *c,
            _ => EMPTY,
        }
    }
    pub(super) fn enemy_gone(self, world: &crate::World, unit: UnitHandle, check_death: bool) -> bool {
        let Held::Object(target) = self.target else { return false };
        let v = crate::world::UnitView::from_world_handle(world, target);
        if check_death {
            let target = v.as_ref().expect("a unit handle");
            if target.hit_points() as i32 == 0 || target.tile_xy().0 as i32 as i64 == TILE_NONE {
                return true;
            }
        }
        let u = crate::world::UnitView::from_world_handle(world, unit).expect("a unit handle");
        let Some(v) = v else { return false };
        let Some(c) = v.complex_unit_in(world) else { return false };
        let (Some(mine), Some(theirs)) = (u.player_in(world), v.player_in(world)) else { return false };
        c.cloakable()
            && c.cloaked()
            && theirs.handle() != mine.handle()
            && mine.enemy(theirs.id() as usize) != 0
            && v.class_in(world).is_some_and(|k| k.unit_class().fields.mCloakRadius == 0)
    }
}

/// `Step`: the pre-cast placement, the cast (animation 0xb) or facing the target (animation 0xd).
pub fn step(goal: GoalId, unit: UnitHandle, host: &mut dyn CalamityHost, sim_world: &mut crate::World) {
    let order = match host.next_step(goal, unit, sim_world) {
        None => return,
        Some(CastStep::Place { index, at: [x, y] }) => return host.place_volcano(index, unit, x, y, sim_world),
        Some(CastStep::Cast(order)) => Some(order),
        Some(CastStep::Face) => None,
    };
    host.set_animation(unit, if order.is_some() { 0xb } else { 0xd }, sim_world);
    host.after_animation(unit, order, sim_world);
}

/// `EvaluateCondition`: the casting triggers; the others the base goal's.
pub fn evaluate(
    goal: GoalId,
    unit: UnitHandle,
    event: i64,
    host: &mut dyn CalamityHost,
    sim_world: &crate::World,
) -> bool {
    host.evaluate_cast(goal, unit, event.into(), sim_world)
}

pub enum CastTrigger {
    Range,
    ValidTarget,
    Facing,
    EnemyGone { check_death: bool },
    Known(bool),
}

impl From<i64> for CastTrigger {
    fn from(event: i64) -> Self {
        match event {
            TRIGGER_UNIT_IN_WEAPON_RANGE => Self::Range,
            TRIGGER_CALAMITY_TARGET_STILL_VALID => Self::ValidTarget,
            TRIGGER_FACING_ENEMY_UNIT => Self::Facing,
            TRIGGER_ENEMY_UNIT_DESTROYED | TRIGGER_ENEMY_UNIT_UNDETECTABLE => {
                Self::EnemyGone { check_death: event == TRIGGER_ENEMY_UNIT_DESTROYED }
            }
            TRIGGER_UNIT_FACING_NOT_REQUIRED => Self::Known(true),
            _ => Self::Known(base_condition(event)),
        }
    }
}

/// The trigger shares the goal's read. Facing can lock a graphic model
/// and record aim, so finish only after releasing the world.
pub(super) enum CastCondition {
    Known(bool),
    #[cfg(not(test))]
    Facing(Box<crate::combat::cg_query::Aim>),
}

impl CastCondition {
    pub(super) fn read(record: super::goal_obj::GoalRecord<'_>, unit: UnitHandle, trigger: CastTrigger) -> Self {
        let world = record.world;
        let order = Cast::from_record(&record);
        Self::Known(match trigger {
            CastTrigger::Range => order.in_range(world, unit),
            CastTrigger::EnemyGone { check_death } => order.enemy_gone(world, unit, check_death),
            #[cfg(not(test))]
            CastTrigger::ValidTarget => {
                let Some(class) =
                    super::tech_cases::Caster::read_in(world, unit, order.technology).and_then(|caster| caster.class)
                else {
                    return Self::Known(false);
                };
                class.handle.is_some()
                    && crate::tech::calamity_cast_world::Cast::prepare(world, class.handle, [Some(unit), None])
                        .is_some_and(|cast| cast.check(&[0.; 3], [order.x as u32, order.y as u32], true) == 0)
            }
            #[cfg(not(test))]
            CastTrigger::Facing => {
                use crate::combat::cg_query::{Aim, AimAt};
                let (caster, class) = super::rec::unit_and_class_in(world, unit).expect("a live unit");
                let class = class.expect("a unit's class").as_handle();
                let at = match order.target {
                    Held::Object(t) => AimAt::Target(Some(t)),
                    _ => {
                        let [x, y, _] = order.goal_location_in(world);
                        AimAt::Point([x, y])
                    }
                };
                return Self::Facing(Box::new(Aim::read(world, (Some(class), Some(unit)), caster, at)));
            }
            #[cfg(test)]
            CastTrigger::ValidTarget | CastTrigger::Facing => false,
            CastTrigger::Known(value) => value,
        })
    }

    pub(super) fn finish(self) -> bool {
        match self {
            Self::Known(value) => value,
            #[cfg(not(test))]
            Self::Facing(aim) => aim.faces(false),
        }
    }
}

/// `GE3DPoint::DistanceToSquared`
fn distance_squared(a: [f32; 3], b: [f32; 3]) -> f32 {
    let p = ee_base::math::types::Ge3DPoint { x: a[0], y: a[1], z: a[2] };
    p.distance_to_squared(ee_base::math::types::Ge3DPoint { x: b[0], y: b[1], z: b[2] })
}

/// A unit's id, or `none` without one.
fn id_or(held: Held, none: u32, host: &mut dyn CalamityHost, sim_world: &crate::World) -> u32 {
    match held {
        Held::Object(u) => host.unit_id(u, sim_world),
        _ => none,
    }
}

/// The checksum's part: the source's and target's ids, the tile and the technology.
pub fn checksum(goal: GoalId, host: &mut dyn CalamityHost, sim_world: &crate::World) -> i64 {
    checksum_of(state(host, goal, sim_world), |held| id_or(held, 0, host, sim_world))
}

pub(super) fn checksum_of(c: Cast, mut id: impl FnMut(Held) -> u32) -> i64 {
    let sum = id(c.source)
        .wrapping_add(id(c.target))
        .wrapping_add((c.x as u32).wrapping_add(c.y as u32).wrapping_add(c.technology as u32));
    i64::from(sum as i32)
}

/// The out-of-synch dump.
pub fn dump(goal: GoalId, host: &mut dyn CalamityHost, sim_world: &crate::World) {
    let c = state(host, goal, sim_world);
    let source = id_or(c.source, u32::MAX, host, sim_world);
    let target = id_or(c.target, u32::MAX, host, sim_world);
    host.append(&format!("OUT OF SYNCH DUMP:  EEUGCastCalamity Source Unit ID #{}\n", hex8(source)));
    host.append(&format!("OUT OF SYNCH DUMP:  EEUGCastCalamity Target Unit ID #{}\n", hex8(target)));
    host.append(&format!("OUT OF SYNCH DUMP:  EEUGCastCalamity Tile X: {}\n", c.x));
    host.append(&format!("OUT OF SYNCH DUMP:  EEUGCastCalamity Tile Y: {}\n", c.y));
    host.append(&format!("OUT OF SYNCH DUMP:  EEUGCastCalamity Calamity Type: {}\n", c.technology));
}

/// `GetDebugLine`: "cc: source,target,x,y,technology".
pub fn debug_line(goal: GoalId, host: &mut dyn CalamityHost, sim_world: &crate::World) {
    let c = state(host, goal, sim_world);
    let source = id_or(c.source, u32::MAX, host, sim_world) as i32;
    let target = id_or(c.target, u32::MAX, host, sim_world) as i32;
    host.append(&format!("cc: {source},{target},{},{},{}", c.x, c.y, c.technology));
}

/// `GetDebugText`: the target's class name, the tile and the technology.
pub fn debug_text(goal: GoalId, host: &mut dyn CalamityHost, sim_world: &crate::World) {
    let c = state(host, goal, sim_world);
    host.append("Casting Calamity");
    if let Held::Object(t) = c.target {
        host.append("Cast On Unit: ");
        host.append_class_name(t, sim_world);
        host.append("\n");
    }
    host.append(&format!("Calamity Location/Type: ({},{}) - Type:{}", c.x, c.y, c.technology));
}

/// `Save`'s part after the base goal's: the source's and target's ids (-1: none), the tile, the technology; the first
/// failing status.
pub fn save(goal: GoalId, host: &mut dyn CalamityHost, sim_world: &crate::World) -> i32 {
    let c = state(host, goal, sim_world);
    let source = id_or(c.source, u32::MAX, host, sim_world);
    let mut result = host.write_u32(source);
    if result != 0 {
        return result;
    }
    let target = id_or(c.target, u32::MAX, host, sim_world);
    result = host.write_u32(target);
    if result != 0 {
        return result;
    }
    result = host.write_i32(c.x);
    if result != 0 {
        return result;
    }
    result = host.write_i32(c.y);
    if result == 0 {
        result = host.write_i32(c.technology);
    }
    result
}

/// `Load`'s part after the base goal's: the two ids (resolved by `repair`), the tile, the technology; the first
/// failing status (the fields read so far kept).
pub fn load(goal: GoalId, host: &mut dyn CalamityHost, sim_world: &mut crate::World) -> i32 {
    load_state(state(host, goal, sim_world), goal, host, sim_world)
}

pub(super) fn load_state(mut c: Cast, goal: GoalId, host: &mut dyn CalamityHost, sim_world: &mut crate::World) -> i32 {
    let mut id = u32::MAX;
    let mut result = host.read_u32(&mut id);
    if result == 0 {
        c.source = Held::Saved(id);
        result = host.read_u32(&mut id);
        if result == 0 {
            c.target = Held::Saved(id);
            result = host.read_i32(&mut c.x);
            if result == 0 {
                result = host.read_i32(&mut c.y);
                if result == 0 {
                    result = host.read_i32(&mut c.technology);
                }
            }
        }
    }
    put(host, goal, c, sim_world);
    result
}

/// `RepairPointers`: the source (a complex unit) and the target (any unit) from their ids, referenced; 3 and both
/// cleared when the source is gone.
pub fn repair(goal: GoalId, host: &mut dyn CalamityHost, sim_world: &mut crate::World) -> i32 {
    host.repair_cast(goal, sim_world)
}

pub(super) fn restore(world: &mut crate::World, goal: GoalId) -> i32 {
    let mut cast = match GoalOrder::read_in(world.goals(), goal).body {
        super::rust_goal::BodySnapshot::Calamity(cast) => cast,
        _ => EMPTY,
    };
    let result = cast.repair_links(|id, lookup| super::goal_obj::retain_saved(world, id, lookup));
    GoalUpdate::Calamity(cast).apply_in(world.goals_mut(), goal);
    result
}

/// These operations consume the current body immediately. None can read
/// the goal after first invoking a callback.
pub(super) enum CastRead {
    Clone,
    Location,
    CalamityTargetLocation,
    Destination,
}
impl CastRead {
    pub(super) fn for_action(action: GoalAction) -> Option<Self> {
        Some(match action {
            GoalAction::Clone => Self::Clone,
            GoalAction::Location => Self::Location,
            GoalAction::CalamityTargetLocation => Self::CalamityTargetLocation,
            GoalAction::Destination => Self::Destination,
            _ => return None,
        })
    }

    pub(super) fn run(
        self,
        c: Cast,
        args: GoalArgs,
        io: &mut EeUnitsGoalIo,
        host: &mut dyn CalamityHost,
        sim_world: &mut crate::World,
    ) -> i64 {
        use crate::units::rust_goal::*;
        let point = |io: &mut EeUnitsGoalIo, p: [f32; 3]| io.f[..3].copy_from_slice(&p);
        match self {
            Self::Clone => {
                let copy = host.new_goal(GOAL_CAST_CALAMITY, args.copy(), sim_world);
                create(copy, c.source.object(), c.target.object(), c.x, c.y, c.technology, host, sim_world);
                io.goal = Some(copy);
            }
            Self::Location => point(io, goal_location_of(c, host, sim_world)),
            Self::CalamityTargetLocation => point(io, target_location_of(c, host, sim_world)),
            Self::Destination => {
                let p = target_location_of(c, host, sim_world);
                point(io, p);
                let Some(unit) = args.unit() else { return 0 };
                super::rust_goal::Destination::GroupOnly.reserve(host, unit, p, sim_world);
            }
        }
        0
    }
}

/// The goal's body `op` (rust_goal.rs `GoalAction`).
pub fn body(
    op: GoalAction,
    goal: GoalId,
    args: GoalArgs,
    io: &mut EeUnitsGoalIo,
    host: &mut dyn CalamityHost,
    sim_world: &mut crate::World,
) -> i64 {
    use crate::units::rust_goal::*;
    if let Some(read) = CastRead::for_action(op) {
        return read.run(state(host, goal, sim_world), args, io, host, sim_world);
    }
    match (op, args.unit()) {
        (GoalAction::NewCalamity, _) => {
            let (source, target) = args.units();
            create(goal, source, target, io.i[0] as i32, io.i[1] as i32, io.i[2] as i32, host, sim_world);
        }
        (GoalAction::CalamityNewEmpty, _) => put(host, goal, EMPTY, sim_world),
        (GoalAction::Destroy, _) => destroy(goal, host, sim_world),
        (GoalAction::Checksum, _) => return checksum(goal, host, sim_world),
        (GoalAction::Dump, _) => dump(goal, host, sim_world),
        (GoalAction::DebugLine, _) => debug_line(goal, host, sim_world),
        (GoalAction::DebugText, _) => debug_text(goal, host, sim_world),
        (GoalAction::StartAction, _) => return ACTION_REACQUIRE_GOAL,
        (GoalAction::SetOwner, unit) => set_owner(goal, unit, host, sim_world),
        (GoalAction::Step, Some(unit)) => step(goal, unit, host, sim_world),
        (GoalAction::Save, _) => return i64::from(save(goal, host, sim_world)),
        (GoalAction::Load, _) => return i64::from(load(goal, host, sim_world)),
        (GoalAction::Repair, _) => return i64::from(repair(goal, host, sim_world)),
        (GoalAction::Evaluate, Some(unit)) => return i64::from(evaluate(goal, unit, args.event(), host, sim_world)),
        (GoalAction::ReplaceUnit, _) => {
            let [old, new, _] = args.replace();
            replace_unit(goal, old, new, host, sim_world);
        }
        // GoalAction::Start: the original's is empty
        _ => {}
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tech::calamity_class::TargetKind;
    use crate::units::rust_goal::*;
    use std::collections::BTreeMap;

    #[test]
    fn cast_trigger_keeps_the_target_seen_when_reading_the_active_goal() {
        use crate::units::{
            cls_condition::{ActiveGoal, GoalTrigger},
            goal_obj,
        };
        let mut world = crate::World::new();
        world.goals_mut().enable_fixture_orders();
        let mut source = Box::new(crate::world::Unit::new(true));
        source.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        let (key, caster) = world.units_mut().insert(source, false);
        let mut target = Box::new(crate::world::Unit::new(false));
        target.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_UNIT;
        target.unit.mHitPoints = 0;
        let (_, target) = world.units_mut().insert(target, false);
        let goal = world.goals_mut().alloc(GOAL_CAST_CALAMITY, false, 0);
        let cast = Cast::new(UnitHandle::from_u64(caster), UnitHandle::from_u64(target), [2, 3], 5);
        world.goals_mut().get_mut(goal).unwrap().state = GoalKind::Calamity(cast);
        world.units_mut().get_mut(key).unwrap().complex.mActiveGoal = Some(goal);
        let event = TRIGGER_ENEMY_UNIT_DESTROYED;
        let active = ActiveGoal::read(&world, world.units().get(key), event as u32).unwrap();
        let GoalTrigger::Call(call) = active.trigger else { panic!("a cast samples its target") };
        world.goals_mut().get_mut(goal).unwrap().state = GoalKind::Calamity(EMPTY);
        let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        let targets = GoalArgs::Event(UnitHandle::from_u64(caster), event);
        assert_eq!(
            (&owner as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| call.invoke_in(&owner, targets, sim_world)),
            1
        );
        assert_eq!(
            (&owner as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| goal_obj::invoke_in(
                &owner,
                goal,
                GoalAction::Evaluate,
                targets,
                sim_world
            )),
            0
        );
    }

    #[test]
    fn repair_requires_a_live_source_before_retaining_a_held_target() {
        use crate::units::{
            goal_obj::{GoalLinks, GoalMutation, GoalSeed},
            rust_goal::GOAL_CAST_CALAMITY,
        };
        let mut world = crate::World::new();
        world.goals_mut().enable_fixture_orders();
        let (src, caster) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let (dst, target) = world.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
        world.unit_ids.register(10, UnitHandle::from_u64(caster));
        world.unit_ids.register(11, UnitHandle::from_u64(target));
        world.unit_ids.unregister(11, UnitHandle::from_u64(target));
        let saved = Cast { source: Held::Saved(10), target: Held::Saved(11), ..EMPTY };
        let goal = GoalSeed::Bare(GOAL_CAST_CALAMITY).insert_in(&mut world, true).unwrap();
        world.goals_mut().set_kind_state(goal, GoalKind::Calamity(saved));
        assert_eq!((goal, GoalLinks::SavedCast).prepare_in(&mut world), 0);
        assert_eq!(world.units().holders(src), Some(2));
        assert_eq!(world.units().holders(dst), Some(2));
        let fresh = GoalSeed::Cast(Cast::new(UnitHandle::from_u64(caster), UnitHandle::from_u64(target), [3, 4], 5))
            .insert_in(&mut world, true)
            .unwrap();
        assert!(
            matches!(world.goals().get(fresh).unwrap().state,GoalKind::Calamity(c) if c.x==3 && c.y==4 && c.technology==5)
        );
        world.unit_ids.unregister(10, UnitHandle::from_u64(caster));
        let missing = GoalSeed::Bare(GOAL_CAST_CALAMITY).insert_in(&mut world, false).unwrap();
        world.goals_mut().set_kind_state(missing, GoalKind::Calamity(saved));
        assert_eq!((missing, GoalLinks::SavedCast).prepare_in(&mut world), 3);
        assert!(
            matches!(world.goals().get(missing).unwrap().state,GoalKind::Calamity(c) if c.source==Held::None && c.target==Held::None)
        );
        assert_eq!(world.units().holders(src), Some(3));
        assert_eq!(world.units().holders(dst), Some(3));
    }

    #[test]
    fn dead_and_off_map_targets_do_not_need_a_live_caster_for_the_death_trigger() {
        let mut world = crate::World::new();
        let mut unit = Box::new(crate::world::Unit::new(false));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_UNIT;
        unit.unit.mHitPoints = 0;
        unit.rts.mTileX = 1;
        let (id, target) = world.units_mut().insert(unit, false);
        let order = Cast::new(None, UnitHandle::from_u64(target), [1, 2], 3);
        assert!(order.enemy_gone(&world, UnitHandle::fixture(999), true));
        let unit = world.units_mut().get_mut(id).unwrap();
        unit.unit.mHitPoints = 10;
        unit.rts.mTileX = TILE_NONE as _;
        assert!(order.enemy_gone(&world, UnitHandle::fixture(999), true));
        assert!(!EMPTY.enemy_gone(&world, UnitHandle::fixture(999), true));
    }

    #[test]
    fn only_a_live_special_cast_keeps_its_action_off_map() {
        use crate::units::cu_records::Query;
        let mut world = crate::World::new();
        let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        let idle = |world: &crate::World| Query::IdleOffMap.get(world, unit);
        assert_eq!(idle(&world), 0);
        let goal = world.goals_mut().alloc(GOAL_CAST_CALAMITY, true, 0);
        world.units_mut().get_mut(id).unwrap().complex.mGoalState = Some(goal);
        assert_eq!(idle(&world), 1);
        world.goals_mut().get_mut(goal).unwrap().state = GoalKind::Calamity(Cast { technology: 0x77c, ..EMPTY });
        assert_eq!(idle(&world), 0);
        world.goals_mut().remove(goal);
        assert_eq!(idle(&world), 1);
    }

    /// A world of units by handle (tile, position, id) with a calamity class and a log of the world calls.
    #[derive(Default)]
    struct World {
        log: Vec<String>,
        text: String,
        command: i64,
        file: Vec<i64>,
        reads: Vec<i64>,
        /// the class handle the technology resolves to (0: none), its mCalamity, GetCalamity()
        class: (u64, i64, i64),
        /// GetTargetKind, GetCost, mRange
        info: (Option<TargetKind>, i32, i32),
        volcano_unit: Option<i32>,
        made: bool,
        in_set: bool,
        stats_range: f32,
        distance: f32,
        height: f32,
        hp: i32,
        positions: BTreeMap<UnitHandle, [f32; 3]>,
    }
    const SOURCE: UnitHandle = UnitHandle::fixture(0x1100);
    const TARGET: UnitHandle = UnitHandle::fixture(0x2200);

    impl GoalHost for World {
        fn world_owner(&self) -> &dyn crate::world::game_hooks::GameWorld {
            crate::units::rust_goal::TEST_GOAL_OWNER
        }
        fn reference(&mut self, o: UnitHandle, _sim_world: &mut crate::World) {
            self.log.push(format!("ref {o:x}"));
        }
        fn dereference(&mut self, o: UnitHandle, _sim_world: &mut crate::World) {
            self.log.push(format!("deref {o:x}"));
        }
        fn unit_id(&mut self, u: UnitHandle, _sim_world: &crate::World) -> u32 {
            (u.raw() >> 8) as u32
        }
        fn unit_tile(&mut self, u: UnitHandle, _sim_world: &crate::World) -> (i64, i64) {
            let p = self.positions.get(&u).copied().unwrap_or_default();
            (p[0] as i64, p[1] as i64)
        }
        fn unit_valid(&mut self, _u: UnitHandle, _sim_world: &crate::World) -> bool {
            true
        }
        fn unit_command(&mut self, _u: UnitHandle, _sim_world: &crate::World) -> i64 {
            self.command
        }
        fn reset_path_attempts(&mut self, _g: GoalId, _sim_world: &mut crate::World) {}
        fn start_action(&mut self, u: UnitHandle, a: i64, _sim_world: &mut crate::World) {
            self.log.push(format!("start {u:x} {a}"));
        }
        fn unit_position(&mut self, u: UnitHandle, _sim_world: &crate::World) -> [f32; 3] {
            self.positions.get(&u).copied().unwrap_or_default()
        }
        fn tile_location(&mut self, x: i64, y: i64, _sim_world: &crate::World) -> [f32; 3] {
            [x as f32 + 0.5, y as f32 + 0.5, 2.0]
        }
        fn tell_group(&mut self, u: UnitHandle, p: [f32; 3]) {
            self.log.push(format!("tell {u:x} {p:?}"));
        }
        fn set_physics_action(&mut self, u: UnitHandle, a: i64) {
            self.log.push(format!("physics {u:x} {a}"));
        }
        fn set_animation(&mut self, u: UnitHandle, a: i64, _sim_world: &mut crate::World) {
            self.log.push(format!("animation {u:x} {a:x}"));
        }
        fn drop_path(&mut self, u: UnitHandle) {
            self.log.push(format!("drop path {u:x}"));
        }
        fn new_goal(&mut self, k: u8, a: bool, _sim_world: &mut crate::World) -> GoalId {
            self.log.push(format!("new goal {k} {a}"));
            GoalId::fixture(0xca57_0f00)
        }
        fn file_open(&mut self) -> bool {
            true
        }
        fn write_u32(&mut self, v: u32) -> i32 {
            self.file.push(i64::from(v));
            0
        }
        fn write_i32(&mut self, v: i32) -> i32 {
            self.file.push(i64::from(v));
            0
        }
        fn write_bool(&mut self, v: bool) -> i32 {
            self.file.push(i64::from(v));
            0
        }
        fn read_u32(&mut self, v: &mut u32) -> i32 {
            if self.reads.is_empty() {
                return 5;
            }
            *v = self.reads.remove(0) as u32;
            0
        }
        fn read_i32(&mut self, v: &mut i32) -> i32 {
            if self.reads.is_empty() {
                return 5;
            }
            *v = self.reads.remove(0) as i32;
            0
        }
        fn read_bool(&mut self, v: &mut bool) -> i32 {
            *v = self.reads.remove(0) != 0;
            0
        }
        fn append(&mut self, t: &str) {
            self.text.push_str(t);
        }
        fn append_class_name(&mut self, u: UnitHandle, _sim_world: &crate::World) {
            self.text.push_str(&format!("class of {u:x}"));
        }
    }

    impl World {
        fn calamity_class(&mut self, _u: UnitHandle, t: i32) -> Option<CastClass> {
            self.log.push(format!("class {t}"));
            (self.class.0 != 0).then_some(CastClass {
                index: self.class.1,
                calamity: self.class.2,
                target: self.info.0,
                cost: self.info.1,
                range: self.info.2,
                volcano_unit: self.volcano_unit,
            })
        }
    }
    impl CalamityHost for World {
        fn install_cast(&mut self, goal: GoalId, cast: Cast, sim_world: &mut crate::World) {
            for link in [cast.source, cast.target] {
                if let Held::Object(unit) = link {
                    self.reference(unit, sim_world);
                }
            }
            put(self, goal, cast, sim_world);
        }
        fn repair_cast(&mut self, goal: GoalId, sim_world: &mut crate::World) -> i32 {
            let mut c = state(self, goal, sim_world);
            let result = c.repair_links(|id, lookup| {
                let complex = matches!(lookup, crate::units::ffi::UnitLookup::Live);
                self.log.push(format!("find {id} {complex}"));
                let u = if id == 0x55 { 0 } else { u64::from(id) << 8 };
                if u != 0 {
                    self.reference(UnitHandle::from_u64(u).unwrap(), sim_world);
                }
                UnitHandle::from_u64(u)
            });
            put(self, goal, c, sim_world);
            result
        }
        fn next_step(&mut self, goal: GoalId, unit: UnitHandle, sim_world: &mut crate::World) -> Option<CastStep> {
            let step = state(self, goal, sim_world)
                .next_step(self.unit_command(unit, sim_world), |t| self.calamity_class(unit, t))?;
            if matches!(step, CastStep::Cast(_) | CastStep::Face) {
                self.set_physics_action(unit, 1);
            }
            Some(step)
        }
        fn place_volcano(&mut self, c: i32, u: UnitHandle, x: i32, y: i32, _sim_world: &mut crate::World) {
            self.log.push(format!("place {c:x} {u:x} {x} {y}"));
        }
        fn after_animation(&mut self, unit: UnitHandle, order: Option<Cast>, _sim_world: &mut crate::World) {
            let Some(order) = order else { return self.drop_path(unit) };
            self.set_physics_action(unit, 6);
            self.drop_path(unit);
            let Some(class) = self.calamity_class(unit, order.technology) else { return };
            let source = UnitHandle::opt_u64(order.source.object());
            let attempt = class.target.is_some();
            if let Some(target) = class.target {
                self.log.push(format!(
                    "create {} {} {source:x} {:x} {} {} {unit:x}",
                    target as i32,
                    class.calamity,
                    UnitHandle::opt_u64(order.target.object()),
                    order.x,
                    order.y
                ));
            }
            self.log.push(format!("saved group {source:x}"));
            if attempt && self.made {
                self.log.push(format!("power {unit:x} -{}", class.cost));
            }
        }
        fn unit_height(&mut self, _u: UnitHandle, _sim_world: &crate::World) -> f32 {
            self.height
        }
        fn complex_unit(&mut self, u: UnitHandle, _sim_world: &crate::World) -> Option<UnitHandle> {
            Some(u)
        }
        fn evaluate_cast(
            &mut self,
            goal: GoalId,
            unit: UnitHandle,
            trigger: CastTrigger,
            sim_world: &crate::World,
        ) -> bool {
            match trigger {
                CastTrigger::Range => self.in_cast_range(goal, unit, sim_world),
                CastTrigger::ValidTarget => self.can_cast_at(goal, unit, sim_world),
                CastTrigger::Facing => self.facing(goal, unit, sim_world),
                CastTrigger::EnemyGone { check_death } => self.enemy_gone(goal, unit, check_death, sim_world),
                CastTrigger::Known(value) => value,
            }
        }
    }
    impl World {
        fn can_cast_at(&mut self, goal: GoalId, unit: UnitHandle, sim_world: &crate::World) -> bool {
            let c = state(self, goal, sim_world);
            self.calamity_class(unit, c.technology).is_some() && c.x > 0
        }
        fn facing(&mut self, goal: GoalId, _unit: UnitHandle, sim_world: &crate::World) -> bool {
            match state(self, goal, sim_world).target {
                Held::Object(t) => {
                    self.log.push(format!("faces {t:x}"));
                    true
                }
                _ => {
                    let p = goal_location(goal, self, sim_world);
                    self.log.push(format!("faces {p:?}"));
                    false
                }
            }
        }
        fn in_cast_range(&mut self, goal: GoalId, unit: UnitHandle, sim_world: &crate::World) -> bool {
            let c = state(self, goal, sim_world);
            let class = self.calamity_class(unit, c.technology);
            let range = cast_range(class, self.in_set, || self.stats_range);
            let limit = range.wrapping_mul(range) as f32;
            match c.target {
                Held::Object(_) if range == 0 => {
                    self.log.push("contact".into());
                    true
                }
                Held::Object(_) => self.distance <= limit,
                _ => {
                    distance_squared(self.unit_position(unit, sim_world), target_location_of(c, self, sim_world))
                        <= limit
                }
            }
        }
        fn enemy_gone(&mut self, goal: GoalId, _unit: UnitHandle, check_death: bool, sim_world: &crate::World) -> bool {
            let Held::Object(t) = state(self, goal, sim_world).target else { return false };
            if check_death && (self.hp == 0 || self.unit_tile(t, sim_world).0 as i32 as i64 == TILE_NONE) {
                return true;
            }
            self.log.push("undetectable".into());
            false
        }
    }

    fn world() -> World {
        let mut w = World {
            class: (0xc1a5, 4, 40),
            info: (Some(TargetKind::Location), 75, 12),
            volcano_unit: Some(25),
            made: true,
            hp: 100,
            ..Default::default()
        };
        w.positions.insert(SOURCE, [10.0, 10.0, 0.0]);
        w.positions.insert(TARGET, [20.0, 10.0, 0.0]);
        w
    }

    #[test]
    fn the_cast_steps_place_cast_and_face() {
        let sim_world = &mut crate::World::new();
        let goal = GoalId::fixture(0xca57_0001);
        let mut w = world();
        create(goal, Some(SOURCE), None, 30, 40, 0x43d, &mut w, sim_world);
        assert_eq!(w.log, ["ref 1100"]);
        w.log.clear();
        w.command = ACTION_CALAMITY_PRE_CAST;
        step(goal, SOURCE, &mut w, sim_world);
        assert_eq!(w.log, ["class 1085", "place 19 1100 30 40"]);
        w.log.clear();
        w.volcano_unit = None;
        step(goal, SOURCE, &mut w, sim_world);
        assert_eq!(w.log, ["class 1085"]);
        w.log.clear();
        w.command = ACTION_CAST_CALAMITY;
        step(goal, SOURCE, &mut w, sim_world);
        assert_eq!(
            w.log,
            [
                "physics 1100 1",
                "animation 1100 b",
                "physics 1100 6",
                "drop path 1100",
                "class 1085",
                "create 2 40 1100 0 30 40 1100",
                "saved group 1100",
                "power 1100 -75"
            ]
        );
        // not made: no cost; an unknown target kind: no cast, the saved group still reset; no class: nothing more
        w.log.clear();
        w.made = false;
        step(goal, SOURCE, &mut w, sim_world);
        assert!(!w.log.iter().any(|l| l.starts_with("power")));
        w.log.clear();
        w.info.0 = None;
        step(goal, SOURCE, &mut w, sim_world);
        assert_eq!(w.log[5..], ["saved group 1100"]);
        w.log.clear();
        w.class.0 = 0;
        step(goal, SOURCE, &mut w, sim_world);
        assert_eq!(w.log, ["physics 1100 1", "animation 1100 b", "physics 1100 6", "drop path 1100", "class 1085"]);
        w.log.clear();
        w.command = ACTION_FACE_ENEMY_UNIT;
        step(goal, SOURCE, &mut w, sim_world);
        assert_eq!(w.log, ["physics 1100 1", "animation 1100 d", "drop path 1100"]);
        destroy(goal, &mut w, sim_world);
    }

    #[test]
    fn missing_cast_class_tests_the_current_target_position_at_default_range() {
        let mut world = crate::World::new();
        let [(source, _), (target, key)] = [0., 1000.].map(|x| {
            let mut u = Box::new(crate::world::Unit::new(true));
            u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            u.physical_model.location.m[0][3] = x;
            let (key, handle) = world.units_mut().insert(u, false);
            world.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
            (handle, key)
        });
        let cast = Cast {
            source: Held::Object(UnitHandle::from_u64(source).unwrap()),
            target: Held::Object(UnitHandle::from_u64(target).unwrap()),
            ..EMPTY
        };
        assert!(cast.in_range(&world, UnitHandle::from_u64(source).unwrap()));
        world.units_mut().get_mut(key).unwrap().physical_model.location.m[0][3] = 1001.;
        assert!(!cast.in_range(&world, UnitHandle::from_u64(source).unwrap()));
    }

    #[test]
    fn cast_range_preserves_wrapping_and_skips_unneeded_weapon_reads() {
        let class = CastClass { range: i32::MAX, ..Default::default() };
        assert_eq!(cast_range(None, false, || panic!("no class")), 1000);
        assert_eq!(cast_range(Some(class), false, || panic!("fixed range")), i32::MAX as u32);
        assert_eq!(cast_range(Some(class), true, || 1.), i32::MIN as u32);
    }

    #[test]
    fn the_triggers() {
        let sim_world = &mut crate::World::new();
        let goal = GoalId::fixture(0xca57_0002);
        let mut w = world();
        create(goal, Some(SOURCE), Some(TARGET), 3, 4, 0x43d, &mut w, sim_world);
        // still valid: the class's test at the tile
        assert!(evaluate(goal, SOURCE, TRIGGER_CALAMITY_TARGET_STILL_VALID, &mut w, sim_world));
        // facing: the target unit
        w.log.clear();
        assert!(evaluate(goal, SOURCE, TRIGGER_FACING_ENEMY_UNIT, &mut w, sim_world));
        assert_eq!(w.log, ["faces 2200"]);
        // in range: the class's range 12 squared against the unit distance
        w.distance = 144.0;
        assert!(evaluate(goal, SOURCE, TRIGGER_UNIT_IN_WEAPON_RANGE, &mut w, sim_world));
        w.distance = 144.5;
        assert!(!evaluate(goal, SOURCE, TRIGGER_UNIT_IN_WEAPON_RANGE, &mut w, sim_world));
        // the set adds the weapon range (lrintf: 2.5 -> 2): 14 squared
        w.in_set = true;
        w.stats_range = 2.5;
        w.distance = 196.0;
        assert!(evaluate(goal, SOURCE, TRIGGER_UNIT_IN_WEAPON_RANGE, &mut w, sim_world));
        // calamity 0x17: the weapon range alone; range 0 (lrintf 0.4): the contact test
        w.in_set = false;
        w.class.1 = 0x17;
        w.stats_range = 0.4;
        w.log.clear();
        assert!(evaluate(goal, SOURCE, TRIGGER_UNIT_IN_WEAPON_RANGE, &mut w, sim_world));
        assert_eq!(w.log, ["class 1085", "contact"]);
        // destroyed: hit points 0 or off the map; else the cloak test
        w.hp = 0;
        assert!(evaluate(goal, SOURCE, TRIGGER_ENEMY_UNIT_DESTROYED, &mut w, sim_world));
        w.hp = 5;
        w.log.clear();
        assert!(!evaluate(goal, SOURCE, TRIGGER_ENEMY_UNIT_DESTROYED, &mut w, sim_world));
        assert_eq!(w.log, ["undetectable"]);
        w.positions.insert(TARGET, [-10000.0, 0.0, 0.0]);
        assert!(evaluate(goal, SOURCE, TRIGGER_ENEMY_UNIT_DESTROYED, &mut w, sim_world));
        assert!(evaluate(goal, SOURCE, TRIGGER_UNIT_FACING_NOT_REQUIRED, &mut w, sim_world));
        assert!(!evaluate(goal, SOURCE, 1234, &mut w, sim_world));
        destroy(goal, &mut w, sim_world);

        // no target: the point tests; the source's height raises the target location
        let tile = GoalId::fixture(0xca57_0003);
        create(tile, Some(SOURCE), None, 13, 10, 0x43d, &mut w, sim_world);
        w.class = (0xc1a5, 4, 40);
        w.info = (Some(TargetKind::Location), 75, 3);
        w.height = 0.0;
        // from (10, 10, 0) to the tile's (13.5, 10.5, 2): 12.25 + 0.25 + 4 = 16.5 > 9
        assert!(!evaluate(tile, SOURCE, TRIGGER_UNIT_IN_WEAPON_RANGE, &mut w, sim_world));
        w.info.2 = 5;
        assert!(evaluate(tile, SOURCE, TRIGGER_UNIT_IN_WEAPON_RANGE, &mut w, sim_world));
        w.height = 7.0;
        assert_eq!(target_location(tile, &mut w, sim_world), [13.5, 10.5, 7.0]);
        assert_eq!(goal_location(tile, &mut w, sim_world), [13.5, 10.5, 2.0]);
        w.log.clear();
        assert!(!evaluate(tile, SOURCE, TRIGGER_FACING_ENEMY_UNIT, &mut w, sim_world));
        assert_eq!(w.log, ["faces [13.5, 10.5, 2.0]"]);
        assert!(!evaluate(tile, SOURCE, TRIGGER_ENEMY_UNIT_DESTROYED, &mut w, sim_world));
        // technology 0x77c: at the source
        let at_source = GoalId::fixture(0xca57_0004);
        create(at_source, Some(SOURCE), None, 13, 10, 0x77c, &mut w, sim_world);
        w.height = 0.0;
        assert_eq!(target_location(at_source, &mut w, sim_world), [10.0, 10.0, 0.0]);
        destroy(tile, &mut w, sim_world);
        destroy(at_source, &mut w, sim_world);
    }

    #[test]
    fn owner_replace_clone_texts() {
        let sim_world = &mut crate::World::new();
        let goal = GoalId::fixture(0xca57_0005);
        let mut w = world();
        create(goal, Some(SOURCE), Some(TARGET), 3, 4, 0x43d, &mut w, sim_world);
        w.log.clear();
        set_owner(goal, Some(UnitHandle::fixture(0x3300)), &mut w, sim_world);
        assert_eq!(w.log, ["deref 1100", "ref 3300"]);
        w.log.clear();
        replace_unit(goal, Some(UnitHandle::fixture(0x9999)), Some(UnitHandle::fixture(0x4400)), &mut w, sim_world);
        assert!(w.log.is_empty());
        replace_unit(goal, Some(TARGET), Some(UnitHandle::fixture(0x4400)), &mut w, sim_world);
        assert_eq!(w.log, ["deref 2200", "ref 4400"]);
        assert_eq!(fields(goal, sim_world), (0x43d, 3, 4, UnitHandle::from_u64(0x4400)));
        let mut io = EeUnitsGoalIo::default();
        w.log.clear();
        body(GoalAction::Clone, goal, GoalArgs::Copy(true), &mut io, &mut w, sim_world);
        let copy = io.goal.unwrap();
        assert_eq!(w.log, ["new goal 11 true", "ref 3300", "ref 4400"]);
        assert_eq!(fields(copy, sim_world), (0x43d, 3, 4, UnitHandle::from_u64(0x4400)));
        assert_eq!(checksum(goal, &mut w, sim_world), 0x33 + 0x44 + 3 + 4 + 0x43d);
        dump(goal, &mut w, sim_world);
        assert_eq!(
            w.text,
            "OUT OF SYNCH DUMP:  EEUGCastCalamity Source Unit ID #00000033\n\
             OUT OF SYNCH DUMP:  EEUGCastCalamity Target Unit ID #00000044\n\
             OUT OF SYNCH DUMP:  EEUGCastCalamity Tile X: 3\n\
             OUT OF SYNCH DUMP:  EEUGCastCalamity Tile Y: 4\n\
             OUT OF SYNCH DUMP:  EEUGCastCalamity Calamity Type: 1085\n"
        );
        w.text.clear();
        debug_line(goal, &mut w, sim_world);
        debug_text(goal, &mut w, sim_world);
        assert_eq!(
            w.text,
            "cc: 51,68,3,4,1085Casting CalamityCast On Unit: class of 4400\nCalamity Location/Type: (3,4) - Type:1085"
        );
        assert_eq!(body(GoalAction::StartAction, goal, GoalArgs::None, &mut io, &mut w, sim_world), 5001);
        w.log.clear();
        body(
            GoalAction::Destination,
            goal,
            GoalArgs::Unit(Some(UnitHandle::fixture(0x77))),
            &mut io,
            &mut w,
            sim_world,
        );
        assert_eq!(w.log, ["tell 77 [0.0, 0.0, 0.0]"]);
        // no target: -1 in the texts, the dump's id ffffffff
        let lone = GoalId::fixture(0xca57_0006);
        create(lone, Some(SOURCE), None, -3, 4, 7, &mut w, sim_world);
        w.text.clear();
        dump(lone, &mut w, sim_world);
        debug_line(lone, &mut w, sim_world);
        assert!(w.text.contains("Target Unit ID #ffffffff\n"));
        assert!(w.text.ends_with("cc: 17,-1,-3,4,7"));
        assert_eq!(checksum(lone, &mut w, sim_world), 0x11 - 3 + 4 + 7);
        for g in [goal, copy, lone] {
            destroy(g, &mut w, sim_world);
        }
    }

    #[test]
    fn save_load_repair() {
        let sim_world = &mut crate::World::new();
        let goal = GoalId::fixture(0xca57_0007);
        let mut w = world();
        create(goal, Some(SOURCE), Some(TARGET), -10, 20, 0x43d, &mut w, sim_world);
        assert_eq!(save(goal, &mut w, sim_world), 0);
        assert_eq!(w.file, [0x11, 0x22, -10, 20, 0x43d]);
        // a load into an empty goal, then the repair
        let other = GoalId::fixture(0xca57_0008);
        create_empty(other, sim_world);
        assert_eq!(fields(other, sim_world), (100000, -10000, -10000, None));
        w.reads = vec![0x11, 0x22, -10, 20, 0x43d];
        assert_eq!(load(other, &mut w, sim_world), 0);
        assert_eq!(fields(other, sim_world), (0x43d, -10, 20, None));
        w.log.clear();
        assert_eq!(repair(other, &mut w, sim_world), 0);
        assert_eq!(w.log, ["find 17 true", "ref 1100", "find 34 false", "ref 2200"]);
        assert_eq!(fields(other, sim_world).3, Some(TARGET));
        // a target id of -1: none; a source gone: 3 and both cleared; a source id of -1: 3
        let third = GoalId::fixture(0xca57_0009);
        create_empty(third, sim_world);
        w.reads = vec![0x11, 0xffff_ffff, 1, 2, 3];
        load(third, &mut w, sim_world);
        assert_eq!(repair(third, &mut w, sim_world), 0);
        assert_eq!(fields(third, sim_world).3, None);
        let fourth = GoalId::fixture(0xca57_000a);
        create_empty(fourth, sim_world);
        w.reads = vec![0x55, 0x22, 1, 2, 3];
        load(fourth, &mut w, sim_world);
        assert_eq!(repair(fourth, &mut w, sim_world), 3);
        assert_eq!(fields(fourth, sim_world).3, None);
        let fifth = GoalId::fixture(0xca57_000b);
        create_empty(fifth, sim_world);
        w.reads = vec![0xffff_ffff, 0x22, 1, 2, 3];
        load(fifth, &mut w, sim_world);
        w.log.clear();
        assert_eq!(repair(fifth, &mut w, sim_world), 3);
        assert!(w.log.is_empty());
        // a short file: the first failing status, the fields read so far kept
        let sixth = GoalId::fixture(0xca57_000c);
        create_empty(sixth, sim_world);
        w.reads = vec![0x11, 0x22, 9];
        assert_eq!(load(sixth, &mut w, sim_world), 5);
        assert_eq!(fields(sixth, sim_world), (100000, 9, -10000, None));
        for g in [goal, other, third, fourth, fifth, sixth] {
            destroy(g, &mut w, sim_world);
        }
    }
}
