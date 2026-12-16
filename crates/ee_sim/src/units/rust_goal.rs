//! Goal behavior shared by movement, gathering, building and combat.
//! Goals run in their owning arena. Presentation requests are published as world outputs.

// `c_long` and `c_ulong` are 32 bits on Windows and 64 elsewhere: the views' casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::units::uc_body::UnitEdit;
use crate::units::{
    goal_obj::{self, GoalFile},
    goals,
};

use crate::units::build::{BuildHost, WorkSite, GOAL_BUILD_REPAIR};
use crate::units::calamity::{CalamityHost, CastClass};
use crate::units::explore::ExploreHost;
use crate::units::gather::{GatherHost, GOAL_GATHER};
use crate::units::load::{LoadClass, LoadHost, LoadUnit, GOAL_LOAD_GARRISON, GOAL_LOAD_TRANSPORT};
use crate::units::location::GOAL_LOCATION;
use crate::units::patrol::PatrolHost;
use crate::units::unload::{Carrier, Departure, UnloadHost, UNIT_TYPE_TELEPORTER};

/// What a unit or group field of a goal holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    None,
    /// a live object (referenced)
    Object(u64),
    /// a saved id read by `Load`, resolved by `RepairPointers`
    Saved(u32),
}

impl Held {
    /// the live object, 0 otherwise
    pub fn object(self) -> u64 {
        match self {
            Held::Object(o) => o,
            _ => 0,
        }
    }

    /// a live object or none
    pub fn of(object: u64) -> Held {
        if object == 0 {
            Held::None
        } else {
            Held::Object(object)
        }
    }

    /// the id `RepairPointers` reads back (`USavedID`): a saved id, -1 for none (a live object: not -1)
    pub fn saved_id(self) -> u32 {
        match self {
            Held::Saved(id) => id,
            Held::Object(_) => u32::MAX - 1,
            Held::None => 0,
        }
    }
}

/// The in-crate mock hosts share the existing per-thread test world.
#[cfg(test)]
pub(super) const TEST_GOAL_OWNER: &dyn crate::world::game_hooks::GameWorld = &crate::astar::world_view::RegisteredWorld;

/// The host calls every goal class makes (the FFI adapter; the tests' mocks).
pub trait GoalHost {
    /// Session that owns all reads, mutations, and callbacks for this goal.
    fn world_owner(&self) -> &dyn crate::world::game_hooks::GameWorld;
    /// Unit holder changes only. Patrol groups have their own lifetime.
    fn reference(&mut self, unit: u64);
    fn dereference(&mut self, unit: u64);
    /// a unit's `mUnitID`, `mTileX`/`mTileY`, `mIsValid`, its command's type (0: none)
    fn unit_id(&mut self, unit: u64) -> u32;
    fn unit_tile(&mut self, unit: u64) -> (i64, i64);
    fn unit_valid(&mut self, unit: u64) -> bool;
    fn unit_command(&mut self, unit: u64) -> i64;
    /// the goal's `SetPathAttempts(0)`; the unit's `StartAction(a)` and its class's `ActionChanged`
    fn reset_path_attempts(&mut self, goal: u64);
    fn start_action(&mut self, unit: u64, action: i64);
    /// Resolve and retain the same registry entry. Live lookups exclude
    /// invalidated units while held references can still name them.
    fn retain_saved_unit(&mut self, id: u32, lookup: super::ffi::UnitLookup) -> u64 {
        use super::step::{StepUnit, UnitStep};
        let key = match lookup {
            super::ffi::UnitLookup::Live => StepUnit::Live(id),
            super::ffi::UnitLookup::Held => StepUnit::Held(id),
        };
        UnitStep::for_owner(self.world_owner(), key, |mut step| {
            step.retain();
            step.handle
        })
    }
    /// a unit's `GetPosition`; the map's `GetTileLocation(x, y)`
    fn unit_position(&mut self, unit: u64) -> [f32; 3];
    fn tile_location(&mut self, x: i64, y: i64) -> [f32; 3];
    /// the unit's active group's `TellGroup(unit, point)` when it has one
    fn tell_group(&mut self, unit: u64, point: [f32; 3]);
    /// the unit's `SetCurrentPhysicsAction(a)`, `SetAnimation(a, -1, 0)`, `DropPath()`
    fn set_physics_action(&mut self, unit: u64, action: i64);
    fn set_animation(&mut self, unit: u64, animation: i64);
    fn drop_path(&mut self, unit: u64);
    /// a new `EEUGRust` of the kind (`new EEUGRust(kind, arg)`, its state not made yet)
    fn new_goal(&mut self, kind: u8, arg: bool) -> u64;
    /// the file's `GetIsOpen()` and its typed calls (`unsigned long`, `long`, `bool`); a read takes the value the
    /// field held and gives back what the file left in it
    fn file_open(&mut self) -> bool;
    fn write_u32(&mut self, value: u32) -> i32;
    fn write_i32(&mut self, value: i32) -> i32;
    fn write_bool(&mut self, value: bool) -> i32;
    fn read_u32(&mut self, value: &mut u32) -> i32;
    fn read_i32(&mut self, value: &mut i32) -> i32;
    fn read_bool(&mut self, value: &mut bool) -> i32;
    /// text onto the debug text or the out-of-synch dump; a unit's class name (`mUnitClass->mName`)
    fn append(&mut self, text: &str);
    fn append_class_name(&mut self, unit: u64);
}

/// `kTriggerUnitFacingNotRequired`: the base goal's one trigger
pub const TRIGGER_UNIT_FACING_NOT_REQUIRED: i64 = 9014;

/// `EEUnitGoal::EvaluateCondition`
pub fn base_condition(event: i64) -> bool {
    event == TRIGGER_UNIT_FACING_NOT_REQUIRED
}

/// Shared scalar and collection results from goal requests.
#[derive(Default)]
pub struct EeUnitsGoalIo {
    pub i: [i64; 8],
    pub f: [f32; 8],

    /// Handles (units) handed with the operation: the load goals' units.
    pub list: Vec<u64>,
}

/// Load/save file, debug string and per-command out-of-sync dump buffer.
/// The callback borrows this context only for the duration of the command.
#[derive(Debug, Default)]
pub struct EeUnitsGoalContext {
    pub file: ee_base::fs::FileHandle,
    pub dump: std::cell::RefCell<String>,
}

/// Per-operation serialization and diagnostic buffers.
#[derive(Default)]
pub struct EeUnitsGoalHost {
    pub context: EeUnitsGoalContext,
}

impl EeUnitsGoalHost {
    pub(crate) fn append(&self, text: &str) {
        self.context.dump.borrow_mut().push_str(text);
    }
}

/// The base goal's action, flags, ID, times and number of attempted paths.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GoalBase {
    pub action: u32,
    pub b1c: bool,
    pub id: u32,
    pub b1d: bool,
    pub start_time: u32,
    pub creation_time: u32,
    pub path_attempts: i32,
}

/// `kGoalHealUnit`: its Save and Load write and read no base record (`EEUGHealUnit`'s own)
pub const GOAL_HEAL_UNIT: u8 = 15;

/// `EEUnitGoal::Load` (0x23c6d1): the action, then by version the flags, the id (0 before minor 100 or after a
/// failed read), the start and creation times and the path attempts. Return the first read error. Every read gets the field's value in and
/// takes what the file left in it.
pub fn base_load<H: GoalHost + ?Sized>(h: &mut H, major: u32, minor: u32, f: &mut GoalBase) -> i32 {
    let has_attempts = crate::save_versions::EESaveHasGoalPathAttempts(major, minor);
    if !has_attempts {
        f.path_attempts = 0;
    }
    let mut result = h.read_u32(&mut f.action);
    if major == 0 && minor <= 14 {
        return result;
    }
    if result == 0 {
        result = h.read_bool(&mut f.b1c);
    }
    if minor >= 100 && result == 0 {
        result = h.read_u32(&mut f.id);
    } else {
        f.id = 0;
    }
    if major > 0 || minor >= 135 {
        if result == 0 {
            result = h.read_bool(&mut f.b1d);
        }
        if result == 0 && (major > 0 || minor >= 157) {
            result = h.read_u32(&mut f.start_time);
        }
        if result == 0 && (major > 0 || minor >= 164) {
            result = h.read_u32(&mut f.creation_time);
        }
        if result == 0 && has_attempts {
            result = h.read_i32(&mut f.path_attempts);
        }
    }
    result
}

/// `EEUnitGoal::Save` (0x23c7bd): the action, flags, id, both times and versioned path attempt count.
pub fn base_save<H: GoalHost + ?Sized>(h: &mut H, major: u32, minor: u32, f: &GoalBase) -> i32 {
    let mut result = h.write_u32(f.action);
    if result == 0 {
        result = h.write_bool(f.b1c);
    }
    if result == 0 {
        result = h.write_u32(f.id);
    }
    if result == 0 {
        result = h.write_bool(f.b1d);
    }
    if result == 0 {
        result = h.write_u32(f.start_time);
    }
    if result == 0 {
        result = h.write_u32(f.creation_time);
    }
    if result == 0 && crate::save_versions::EESaveHasGoalPathAttempts(major, minor) {
        result = h.write_i32(f.path_attempts);
    }
    result
}

/// Retain fixed-size fields or an immutable manifest. An order never
/// copies passenger lists or the sparse set of rejected destinations.
#[derive(Default)]
pub(super) enum BodySnapshot {
    #[default]
    Other,
    Heal([u32; 3]),
    Explore(crate::units::explore::Explore),
    Load(std::sync::Arc<crate::units::load::Load>),
    Unload(crate::units::unload::Unload),
    Build(crate::units::build::Build),
    Calamity(crate::units::calamity::Cast),
    Gather(crate::units::gather::Gather),
    Patrol(crate::units::patrol::Patrol),
    Location(crate::units::location::EeUnitsLocationGoal),
}

impl BodySnapshot {
    #[inline]
    pub(super) fn from_state(state: &crate::world::GoalKind) -> Self {
        use crate::world::GoalKind;
        match state {
            GoalKind::Build(b) => Self::Build(*b),
            GoalKind::Calamity(c) => Self::Calamity(*c),
            GoalKind::Gather(g) => Self::Gather(*g),
            GoalKind::Patrol(p) => Self::Patrol(*p),
            GoalKind::Location(l) => Self::Location(*l),
            GoalKind::Heal(h) => Self::Heal(h.location),
            GoalKind::Explore(e) => Self::Explore(e.clone()),
            GoalKind::Load(l) => Self::Load(l.clone()),
            GoalKind::Unload(u) => Self::Unload(*u),
            _ => Self::Other,
        }
    }
}

/// Only owned data and reference changes may survive a goal edit.
/// A reference callback may reenter and change the same goal.
pub(super) enum GoalEffect {
    Done,
    Restored(BodySnapshot),
    Detached(crate::world::GoalKind),
    Destroy(u8),
    Reference(u64),
    Release(u64),
    ReleaseAll(Vec<u64>),
}

/// Loading the six serialized fields must preserve the runtime active flag.
/// Gathering changes only that flag.
pub(super) enum GoalUpdate {
    Restore(GoalBase),
    /// Remove only the body, leaving the arena slot to its owner.
    Detach,
    /// Start retirement and return any pending callbacks.
    Delete,
    /// Finish retirement by generation, after any callbacks.
    FreeSlot,
    Path(crate::units::location::PathEdit),
    Gather(crate::units::gather::Edit),
    Manifest(crate::units::load::Edit),
    Unload(crate::units::unload::Unload),
    Build(crate::units::build::Build),
    Calamity(crate::units::calamity::Cast),
    Patrol(crate::units::patrol::Patrol),
    Active(bool),
    Attempts {
        value: i32,
        explicit_host: bool,
    },
    Explore {
        state: crate::units::explore::Explore,
        reset_attempts: bool,
    },
    ExploreTile(crate::astar::continent_grid::TilePoint),
}

impl GoalUpdate {
    #[cfg(test)]
    pub(super) fn apply(self, goal: u64) -> GoalEffect {
        use goal_obj::GoalMutation;
        (goal, self).commit_for(TEST_GOAL_OWNER)
    }
    pub(super) fn apply_for(self, owner: &dyn crate::world::game_hooks::GameWorld, goal: u64) -> GoalEffect {
        use goal_obj::GoalMutation;
        (goal, self).commit_for(owner)
    }
    pub(super) fn apply_in(self, goals: &mut crate::world::goal::Goals, goal: u64) -> GoalEffect {
        use crate::world::GoalKind;
        match self {
            Self::Detach => return goals.take_kind_state(goal).map_or(GoalEffect::Done, GoalEffect::Detached),
            Self::Delete => return goal_obj::retire_in(goals, goal),
            Self::FreeSlot => {
                goals.remove_raw(goal);
            }
            Self::Path(edit) => edit.apply_in(goals, goal),
            Self::Gather(edit) => edit.apply_in(goals, goal),
            Self::Manifest(edit) => return edit.apply_in(goals, goal),
            Self::Unload(state) => goals.set_kind_state(goal, GoalKind::Unload(state)),
            Self::Build(state) => goals.set_kind_state(goal, GoalKind::Build(state)),
            Self::Calamity(state) => goals.set_kind_state(goal, GoalKind::Calamity(state)),
            Self::Patrol(state) => goals.set_kind_state(goal, GoalKind::Patrol(state)),
            Self::Attempts { value, explicit_host } => {
                goal_obj::update_attempts(goals, goal, value, None, explicit_host);
            }
            Self::Explore { state, reset_attempts } => {
                goals.set_kind_state(goal, crate::world::GoalKind::Explore(state));
                if reset_attempts {
                    goal_obj::update_attempts(goals, goal, 0, None, true);
                }
            }
            Self::ExploreTile(tile) => crate::units::explore::set_tile_in(goals, goal, tile),
            Self::Active(active) => {
                if let Some(g) = goals.get_raw_mut(goal) {
                    g.is_active = active
                }
            }
            Self::Restore(f) => {
                let Some(g) = goals.get_raw_mut(goal) else { return GoalEffect::Restored(BodySnapshot::Other) };
                g.action = f.action;
                g.b1c = f.b1c;
                g.id = f.id;
                g.b1d = f.b1d;
                g.start_time = f.start_time;
                g.creation_time = f.creation_time;
                g.path_attempts = f.path_attempts;
                return GoalEffect::Restored(BodySnapshot::from_state(&g.state));
            }
        }
        GoalEffect::Done
    }
}

impl From<goal_obj::GoalBaseSnapshot> for GoalBase {
    fn from(g: goal_obj::GoalBaseSnapshot) -> Self {
        GoalBase {
            action: g.action,
            b1c: g.b1c,
            id: g.id,
            b1d: g.b1d,
            start_time: g.start_time,
            creation_time: g.creation_time,
            path_attempts: g.path_attempts,
        }
    }
}
/// A unit's fields the build/repair goal reads (the complex unit's own only for
/// a complex unit).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsBuildUnit {
    /// `mComplexUnit`, `mUnitClass`, `mPlayer`; the first of the complex unit's linked parts (`mPreviousPart`
    /// walked), its `mNextPart`
    pub complex: u64,
    pub unit_class: u64,
    pub player: u64,
    pub first: u64,
    pub next: u64,
    /// the class's type, tile size, category; `gUnitClassTable[type]`'s technology (`kTechNone` without one)
    pub unit_type: i32,
    pub tile_size: i32,
    pub category: i32,
    pub table_technology: i32,
    /// `mHitPoints`, `mStats->mMaxHitPoints`, `mNumBuilders`, the tile, the command's type (0: none)
    pub hit_points: i32,
    pub max_hit_points: i32,
    pub builders: i32,
    pub tile_x: i32,
    pub tile_y: i32,
    pub command: i32,
    /// `mStats->mRepairRate`, `mStats->mWorkRate`, `mStats->mBuildTimeScale`, `GetLineOfSight()`, the physical
    /// model's location
    pub repair_rate: i32,
    pub work_rate: i32,
    pub build_time_scale: f32,
    pub line_of_sight: f32,
    pub location: [f32; 3],
    /// `mIsBuilt`, `mTileNode`, `mTile`, `mIsValid`, `mIsPaidFor`, `IsFoundation()`
    pub built: bool,
    pub tile_node: bool,
    pub tile: bool,
    pub valid: bool,
    pub paid_for: bool,
    pub foundation: bool,
    /// the class's `mIsWall`, `mIsTower`, `IsDropSite()`
    pub wall: bool,
    pub tower: bool,
    pub drop_site: bool,
    /// the player's `mInstantBuild`, `IsHuman()`, `mComputerPlayer != NULL`; the unit's `mHasShiftQueuedBuild`
    pub instant_build: bool,
    pub human: bool,
    pub computer: bool,
    pub shift_queued_build: bool,
    /// the gather goal's: `mResourceType`, `mResourceAmount`, `mStats->mCarryAmount`, the class's `mFamily` and
    /// `mIsTree`, the complex unit's `mStats->mMaxVelocity > 0`, `mIsDisabled`
    pub resource_type: i32,
    pub resource_amount: i32,
    pub carry_amount: i32,
    pub family: i32,
    pub is_tree: bool,
    pub moving: bool,
    pub disabled: bool,
    /// the class's `IsLandBuilding()` (round 22: the world searches)
    pub land_building: bool,
    /// the complex unit's `mAnimation` (the gathering)
    pub animation: i32,
}

/// Resolve linked fields under the same borrow as the unit. No host calls or
/// independent arena lookups may run inside the read.
fn read_unit_for<R>(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: u64,
    f: impl FnOnce(&crate::World, &crate::world::UnitView<'_>) -> R,
) -> R {
    super::unit_geom::geometry_for(owner, unit, |world, view| Some(f(world, view))).expect("a unit handle")
}

fn same_player_in(world: &crate::World, u: &crate::world::UnitView, other: u64) -> bool {
    let other = crate::world::UnitView::from_world_handle(world, other).expect("a unit handle");
    u.player_in(world).map(|p| p.handle()) == other.player_in(world).map(|p| p.handle())
}

/// The unit's class's kinds: 1 a transport, 2 an airplane (`EEUnitClassOfKind`, by its category)
fn transport_kind(class: Option<&crate::world::view::ClassView>) -> i64 {
    use crate::units::kinds::{class_kinds_of, EE_CLASS_KIND_AIRPLANE, EE_CLASS_KIND_TRANSPORT};
    let category = class.map_or(u64::MAX, |c| c.category());
    let kinds = u32::try_from(category).map_or(0, class_kinds_of);
    i64::from(kinds & EE_CLASS_KIND_TRANSPORT != 0) | i64::from(kinds & EE_CLASS_KIND_AIRPLANE != 0) << 1
}

/// `inUnit->mPlayer->IsHuman()` (a virtual: the unit utilities' host)
pub(super) fn player_human_in(world: &crate::World, u: &crate::world::UnitView) -> bool {
    u.player_in(world).is_some_and(|p| world.player_by_handle(p.handle()).is_some_and(crate::world::Player::is_human))
}

/// The squared 2D distance of the complex unit's location to a point, x first (`DistanceSquared2D`)
fn distance_squared_2d(world: &crate::World, u: &crate::world::UnitView, x: f32, y: f32) -> f32 {
    let l = u.location_in(world);
    (l[0] - x) * (l[0] - x) + (l[1] - y) * (l[1] - y)
}

/// The class's `mInnerCollisionSphere`
fn inner_sphere(world: &crate::World, u: &crate::world::UnitView) -> f32 {
    u.class_in(world).map_or(0.0, |c| c.unit_class().fields.mInnerCollisionSphere)
}

/// `kTechNone`; `kUnitTypeMechZeusPrototype`, `kUnitTypeFarm`, `kUnitTypeDock`, `kUnitTypeNavyYard`
const TECH_NONE: i32 = 100_000;
const UNIT_TYPE_MECH_ZEUS_PROTOTYPE: u64 = 0xc2;
const UNIT_TYPE_FARM: u64 = 0x2a;
/// `kUnitCategoryNavalCitizen`
const CATEGORY_NAVAL_CITIZEN: u64 = 0x16;
const UNIT_TYPE_DOCK: u64 = 0x24;
const UNIT_TYPE_NAVY_YARD: u64 = 0x41;

/// `EEUnitClass::IsDropSite()`
pub(crate) fn class_drop_site(c: &crate::world::view::ClassView) -> bool {
    let t = c.unit_type();
    let resource: i32 = c.unit_class().fields.mResourceType;
    t == UNIT_TYPE_MECH_ZEUS_PROTOTYPE
        || c.land_building()
            && t != UNIT_TYPE_FARM
            && t != UNIT_TYPE_DOCK
            && t != UNIT_TYPE_NAVY_YARD
            && resource > 0
            && resource < 7
}

fn first_part<'a>(
    world: &'a crate::World,
    mut first: Option<crate::world::UnitView<'a>>,
) -> Option<crate::world::UnitView<'a>> {
    while let Some(p) = first.and_then(|v| crate::world::UnitView::from_world_id(world, v.previous_part_id()?)) {
        first = Some(p);
    }
    first
}

fn work_site_in(world: &crate::World, target: &crate::world::UnitView) -> WorkSite {
    let Some(complex) = target.complex_unit_in(world) else {
        return WorkSite::default();
    };
    let outer = first_part(world, complex.complex_unit_in(world)).unwrap_or(complex);
    let max_hit_points = outer.stats().map_or(0, |stats| stats.upgrade().fields.mMaxHitPoints as i32);
    let can_work = (outer.hit_points() as i32) < max_hit_points
        && !crate::world::WorldView::from_world(world).is_some_and(|view| view.in_cinematic());
    WorkSite { outer: outer.handle(), max_hit_points, can_work }
}

pub(super) fn build_unit_in(world: &crate::World, u: &crate::world::UnitView, basic: bool) -> EeUnitsBuildUnit {
    let mut f = EeUnitsBuildUnit::default();
    let class = u.class_in(world);
    let player = u.player_in(world);
    f.complex = u.complex_unit_handle_in(world);
    f.unit_class = class.map_or(0, |c| c.handle());
    f.player = player.map_or(0, |p| p.handle());
    if let Some(c) = class {
        f.unit_type = c.unit_type() as i32;
        f.tile_size = c.tile_size() as i32;
        f.category = c.category() as i32;
        f.table_technology = world
            .unit_classes()
            .handle_at(c.unit_type() as usize)
            .and_then(|handle| crate::world::ClassView::from_world_handle(world, handle))
            .map_or(TECH_NONE, |t| t.technology() as i32);
    }
    let (x, y) = u.tile_xy();
    f.tile_x = x as i32;
    f.tile_y = y as i32;
    if basic {
        return f;
    }
    let complex = u.complex_unit_in(world);
    f.first = first_part(world, complex).map_or(0, |v| v.handle());
    f.hit_points = u.hit_points() as i32;
    if let Some(s) = u.stats() {
        let sf = &s.upgrade().fields;
        f.max_hit_points = sf.mMaxHitPoints as i32;
        f.repair_rate = sf.mRepairRate as i32;
        f.work_rate = sf.mWorkRate as i32;
        f.build_time_scale = sf.mBuildTimeScale;
        f.carry_amount = sf.mCarryAmount as i32;
    }
    f.tile_node = u.has_tile_node();
    f.tile = u.tile_in(world).is_some();
    f.valid = u.valid();
    if let Some(c) = class {
        f.wall = c.wall();
        f.tower = c.unit_class().fields.mIsTower;
        f.drop_site = class_drop_site(&c);
        f.land_building = c.land_building();
        f.family = c.family() as i32;
        f.is_tree = c.tree();
    }
    if let Some(p) = player {
        f.human = world.player_by_handle(p.handle()).is_some_and(crate::world::Player::is_human);
        f.instant_build = p.player().fields.mInstantBuild;
        f.computer = p.has_computer_player();
    }
    if u.is_complex() {
        let c = u.complex_fields();
        f.foundation = c.mIsFoundation;
        f.animation = c.mAnimation as i32;
        f.next = world.units().handle_of_opt(u.next_part_id());
        f.builders = c.mNumBuilders as i32;
        f.command = u.command_type() as i32;
        // `GetLineOfSight()`: the stats' line of sight and the unit's own
        f.line_of_sight = unit_line_of_sight(u);
        f.location = u.location();
        f.built = u.is_built();
        f.paid_for = c.mIsPaidFor;
        f.shift_queued_build = c.mHasShiftQueuedBuild;
        f.disabled = c.mIsDisabled;
    }
    f.resource_type = u.resource_type() as i32;
    f.resource_amount = u.resource_amount() as i32;
    f.moving = complex.and_then(|c| c.stats()).is_some_and(|s| s.upgrade().fields.mMaxVelocity > 0.0);
    f
}

/// `EEComplexUnit::GetLineOfSight()`: the stats' line of sight and the unit's own.
fn unit_line_of_sight(u: &crate::world::UnitView) -> f32 {
    u.stats().map_or(0.0, |s| s.upgrade().fields.mLineOfSight) + u.sight()
}

/// `kUnitTypeLighthouseAtAlexandria` (the owns-lighthouse test)
const LIGHTHOUSE_AT_ALEXANDRIA: i32 = 0x3b;

#[cfg(not(test))]
use crate::units::patrol_group as pg;

/// A goal operation borrows its context and the arena that prepared it.
pub struct OpHost<'a> {
    host: &'a EeUnitsGoalHost,
    owner: &'a dyn crate::world::game_hooks::GameWorld,
}

impl<'a> OpHost<'a> {
    pub(crate) const fn with_owner(
        table: &'a EeUnitsGoalHost,
        owner: &'a dyn crate::world::game_hooks::GameWorld,
    ) -> Self {
        Self { host: table, owner }
    }
}

impl<'w> super::step::UnitStep<'w> {
    /// Goal writes address the generation resolved by this step, including
    /// held units. A callback requires a fresh step before another write.
    fn goal_unit(self) -> Option<&'w mut crate::world::Unit> {
        self.world.units_mut().get_mut(self.key?)
    }
}

impl OpHost<'_> {
    fn begin_action(&self, unit: u64, action: i64) {
        #[cfg(not(test))]
        super::cu_body::start_action(
            &mut super::cu_body::game::Game::for_owner(self.owner),
            unit,
            action as i32 as i64,
        );
        #[cfg(test)]
        let _ = (unit, action);
    }
    fn file(&self) -> ee_base::fs::FileHandle {
        self.host.context.file
    }
}

impl GoalHost for OpHost<'_> {
    fn world_owner(&self) -> &dyn crate::world::game_hooks::GameWorld {
        self.owner
    }
    fn reference(&mut self, unit: u64) {
        #[cfg(test)]
        let _ = unit;
        #[cfg(not(test))]
        super::cu_fwd_view::add_unit_ref_in(self.owner, unit);
    }
    fn dereference(&mut self, unit: u64) {
        #[cfg(test)]
        let _ = unit;
        #[cfg(not(test))]
        super::cu_fwd_view::release_unit_ref_in(self.owner, unit);
    }
    fn unit_id(&mut self, unit: u64) -> u32 {
        read_unit_for(self.owner, unit, |_, u| u.id())
    }
    fn unit_tile(&mut self, unit: u64) -> (i64, i64) {
        read_unit_for(self.owner, unit, |_, u| u.tile_xy())
    }
    fn unit_valid(&mut self, unit: u64) -> bool {
        read_unit_for(self.owner, unit, |_, u| u.valid())
    }
    fn unit_command(&mut self, unit: u64) -> i64 {
        read_unit_for(self.owner, unit, |_, u| i64::from(u.command_type()))
    }
    fn reset_path_attempts(&mut self, goal: u64) {
        GoalUpdate::Attempts { value: 0, explicit_host: true }.apply_for(self.owner, goal);
    }
    fn start_action(&mut self, unit: u64, action: i64) {
        self.begin_action(unit, action);
        super::world::WorldHost::action_changed(self, unit);
    }
    fn unit_position(&mut self, unit: u64) -> [f32; 3] {
        super::unit_geom::position_of_for(self.owner, unit)
    }
    fn tile_location(&mut self, x: i64, y: i64) -> [f32; 3] {
        super::rec::MapSource::Active(0)
            .read(self.owner, |_, map| map.tile_location(x as i32, y as i32))
            .flatten()
            .unwrap_or_default()
    }
    fn tell_group(&mut self, unit: u64, point: [f32; 3]) {
        super::step::UnitStep::for_owner(self.owner, unit, |step| step.reserve_destination(point));
    }
    fn set_physics_action(&mut self, unit: u64, action: i64) {
        super::step::UnitStep::for_owner(self.owner, unit, |step| {
            if let Some(unit) = step.goal_unit() {
                unit.complex.mCurrentPhysicsAction = action as u32;
            }
        });
    }
    fn set_animation(&mut self, unit: u64, animation: i64) {
        crate::units::uu_direct::with_game(self.owner, |g| g.set_animation(unit, animation as i32));
    }
    fn drop_path(&mut self, unit: u64) {
        super::step::UnitStep::for_owner(self.owner, unit, |mut step| step.drop_path());
    }
    fn new_goal(&mut self, kind: u8, arg: bool) -> u64 {
        goal_obj::goal_new_for(self.owner, kind, arg)
    }
    fn file_open(&mut self) -> bool {
        self.file().is_open()
    }
    fn write_u32(&mut self, value: u32) -> i32 {
        self.file().write_u32(value)
    }
    fn write_i32(&mut self, value: i32) -> i32 {
        self.file().write_i32(value)
    }
    fn write_bool(&mut self, value: bool) -> i32 {
        self.file().write_bool(value)
    }
    fn read_u32(&mut self, value: &mut u32) -> i32 {
        self.file().read_u32(value)
    }
    fn read_i32(&mut self, value: &mut i32) -> i32 {
        self.file().read_i32(value)
    }
    fn read_bool(&mut self, value: &mut bool) -> i32 {
        self.file().read_bool(value)
    }
    fn append(&mut self, text: &str) {
        self.host.append(text);
    }
    fn append_class_name(&mut self, unit: u64) {
        let _ = super::rec::with_unit_class_in(self.owner, unit, |_, class| self.host.append(class.name_str()));
    }
}

impl PatrolHost for OpHost<'_> {
    fn release_route(&mut self, group: u64) {
        #[cfg(test)]
        let _ = group;
        #[cfg(not(test))]
        pg::game_dereference(self.owner, group);
    }
    fn advance(&mut self, goal: u64, unit: u64) -> Option<(crate::units::patrol::Patrol, u64)> {
        read_unit_for(self.owner, unit, |world, u| crate::units::patrol::advance_in(world, goal, u))
    }
    fn details(
        &mut self,
        goal: u64,
        info: super::patrol::RouteInfo,
    ) -> (super::patrol::Patrol, super::patrol::RouteDetails) {
        goal_obj::read_goal(self.owner, goal, |record| info.read(record))
    }
    fn nearest_for(&mut self, group: u64, unit: u64) -> u64 {
        read_unit_for(self.owner, unit, |world, u| {
            let (x, y) = u.tile_xy();
            world.patrol_groups().get_raw(group).map_or(0, |route| route.closest(world.units(), [x as i32, y as i32]))
        })
    }
}

struct PendingCast {
    class: u32,
    caster: u32,
    payer: u64,
    target: CastAim,
}

enum CastAim {
    Unit(u64),
    Location(i32, i32),
    Global,
}

impl PendingCast {
    /// Resolve only the requested target. Location and global casts can
    /// carry a stale handle, and the paying unit need not be the caster.
    fn resolve(self, world: &crate::World) -> crate::tech::calamity_record::CastOrder {
        use crate::tech::calamity_record::{CastOrder, CastTarget};
        let player = crate::world::UnitView::from_world_handle(world, self.payer)
            .and_then(|u| u.player_in(world))
            .map_or(0, |p| p.id());
        let target = match self.target {
            CastAim::Unit(handle) => {
                CastTarget::Unit(crate::world::UnitView::from_world_handle(world, handle).expect("a unit handle").id())
            }
            CastAim::Location(x, y) => CastTarget::Location(x, y),
            CastAim::Global => CastTarget::Global,
        };
        CastOrder { class: self.class, caster: self.caster, player, target }
    }
}

impl CastAim {
    fn from_goal(mode: i64, handle: u64, tile: (i32, i32)) -> Self {
        match mode {
            3 => Self::Unit(handle),
            2 => Self::Location(tile.0, tile.1),
            _ => Self::Global,
        }
    }
}

/// Capture class and original owner together before replacement can transfer ownership.
pub(super) fn replacement_for(world: &crate::World, unit: u64, index: i32) -> Option<super::uu_body::Replacement> {
    let class = world.unit_classes().handle_at(index as usize)?;
    let player = world
        .units()
        .get_by_handle(unit)
        .and_then(|u| u.rts.mPlayer)
        .and_then(|id| world.player_by_handle(world.player_handle(id)))
        .map_or(0, |p| i64::from(p.rts.mPlayerID));
    Some(super::uu_body::Replacement { unit, class, player })
}

const ACTION_FIND_STORAGE: u32 = 4021;
const ACTION_FIND_NEW_STORAGE: u32 = 4007;

#[derive(Debug, PartialEq, Eq)]
enum StorageAction {
    Clear(u64),
    Search(u64, bool),
}

impl StorageAction {
    fn after_release(world: &crate::World, u: &crate::world::UnitView, command: u32) -> Self {
        if matches!(command, ACTION_FIND_STORAGE | ACTION_FIND_NEW_STORAGE) && !player_human_in(world, u) {
            if let Some(cp) = u.player_in(world).and_then(|p| world.player_by_handle(p.computer_player_handle())) {
                let group = cp.objects.mActiveGroup.raw() as u64;
                if group != 0 && world.groups().get_raw(group).is_some_and(|g| !g.units.is_empty()) {
                    return Self::Clear(group);
                }
            }
        }
        let (class, renew) = Self::search(world, u);
        Self::Search(class, renew)
    }

    fn search(world: &crate::World, u: &crate::world::UnitView) -> (u64, bool) {
        (u.class_in(world).map_or(0, |c| c.handle()), u.command_type() == ACTION_FIND_NEW_STORAGE)
    }
}

impl CastClass {
    fn read_in(world: &crate::World, unit: u64, technology: i32) -> Option<Self> {
        let caster = super::tech_cases::Caster::read_in(world, unit, technology)?;
        let class = caster.class?;
        (class.handle != 0).then_some(Self {
            index: i64::from(caster.index),
            calamity: i64::from(caster.index),
            target: i64::from(crate::tech::calamity_class::ee_calamity_class_target_kind(class.kind)),
            cost: class.cost,
            range: class.range,
            volcano_unit: (class.kind == crate::tech::calamity_update::kind::VOLCANO).then_some(class.unit_class),
        })
    }
}

impl super::step::UnitStep<'_> {
    fn cast_after_animation(mut self, order: super::calamity::Cast) {
        UnitEdit::PhysicsAction(6).apply_in(self.world, self.handle);
        self.drop_path();
        let Some(class) = CastClass::read_in(self.world, self.handle, order.technology()) else { return };
        let source = order.source.object();
        let made = matches!(class.target, 1..=3) && {
            let cast = PendingCast {
                class: class.calamity as u32,
                caster: self.world.units().get_by_handle(source).map_or(0, |u| u.rts.mUnitID),
                payer: self.handle,
                target: CastAim::from_goal(class.target, order.target.object(), (order.x, order.y)),
            }
            .resolve(self.world);
            // Start is an ordered world output. The attempt and payment
            // can be committed before releasing this same borrow.
            cast.issue(self.world)
        };
        super::player_stats::series(super::player_units::Roster::OwnerOf(source), 6).raise_in(self.world, 1);
        if made {
            if let Some(unit) = self.goal_unit() {
                unit.complex.mPower = unit.complex.mPower.wrapping_sub(class.cost);
            }
        }
    }
}

impl CalamityHost for OpHost<'_> {
    fn calamity_class(&mut self, unit: u64, technology: i32) -> Option<CastClass> {
        super::unit_queries::UnitQueries { unit, class: 0 }
            .inspect_link_for(self.owner, |world, _| CastClass::read_in(world, unit, technology))
    }
    fn place_volcano(&mut self, unit_class: i32, unit: u64, x: i32, y: i32) {
        #[cfg(not(test))]
        {
            let (class, player) =
                super::unit_queries::UnitQueries { unit, class: 0 }.inspect_link_for(self.owner, |w, caster| {
                    let class = usize::try_from(unit_class)
                        .ok()
                        .and_then(|index| w.unit_classes().handle_at(index))
                        .unwrap_or(0);
                    let owner = caster.and_then(|u| u.rts.mPlayer);
                    (class, super::rec::player_handle_in(w, owner))
                });
            super::uu_ffi::step_aside_in(self.owner, 0, class, player, [x, y], true);
        }
        #[cfg(test)]
        {
            let _ = (unit_class, unit, x, y);
        }
    }
    fn cast(&mut self, unit: u64, order: super::calamity::Cast) {
        super::step::UnitStep::for_owner(self.owner, unit, |step| step.cast_after_animation(order));
    }
    fn can_cast_at(&mut self, unit: u64, technology: i32, tile: [i32; 2]) -> bool {
        #[cfg(not(test))]
        {
            use crate::tech::calamity_cast_world::Cast;
            super::unit_queries::UnitQueries { unit, class: 0 }.inspect_link_for(self.owner, |world, _| {
                let Some(class) =
                    super::tech_cases::Caster::read_in(world, unit, technology).and_then(|caster| caster.class)
                else {
                    return false;
                };
                class.handle != 0
                    && Cast::prepare(world, [class.handle, unit, 0])
                        .is_some_and(|cast| cast.check(&[0.; 3], tile.map(|v| v as u32), true) == 0)
            })
        }
        #[cfg(test)]
        {
            let _ = (unit, technology, tile);
            false
        }
    }
    fn faces_target(&mut self, unit: u64, target: u64) -> bool {
        #[cfg(not(test))]
        {
            let class = super::cu_fwd_view::class_for(self.owner, unit);
            super::ucn_noted::ee_units_ucn_faces_target(self.owner, class, unit, target, false)
        }
        #[cfg(test)]
        {
            let _ = (unit, target);
            false
        }
    }
    fn faces_point(&mut self, unit: u64, point: [f32; 3]) -> bool {
        #[cfg(not(test))]
        {
            let class = super::cu_fwd_view::class_for(self.owner, unit);
            super::ucn_noted::ee_units_ucn_faces_point(self.owner, class, unit, point[0], point[1], false)
        }
        #[cfg(test)]
        {
            let _ = (unit, point);
            false
        }
    }
    fn unit_in_set(&mut self, unit: u64, set: i64) -> bool {
        // gUnitSetManager.GetSet((long)set) != NULL && its Contains(the class's type) (the unit sets are Rust)
        #[cfg(not(test))]
        return read_unit_for(self.owner, unit, |world, u| {
            let kind = u.class_in(world).map_or(0, |c| c.unit_type()) as u32;
            crate::app::unit_sets::contains_in(world, set as i32 as u32 as usize, kind)
        });
        #[cfg(test)]
        {
            let _ = (unit, set);
            false
        }
    }
    fn stats_range(&mut self, unit: u64) -> f32 {
        read_unit_for(self.owner, unit, |_, u| u.stats().expect("a unit's stats").range())
    }
    fn contact_range(&mut self, unit: u64, target: u64) -> bool {
        #[cfg(not(test))]
        {
            let distance = super::goal_split::contact_distance(self.owner, unit, target);
            crate::combat::cg_query::in_contact_range_for(self.owner, unit, target, distance)
        }
        #[cfg(test)]
        {
            let _ = (unit, target);
            false
        }
    }
    fn distance_to_unit(&mut self, unit: u64, target: u64) -> f32 {
        crate::units::unit_geom::distance_squared_to_unit_of_for(self.owner, unit, target)
    }
    fn unit_height(&mut self, unit: u64) -> f32 {
        read_unit_for(self.owner, unit, |_, u| u.height())
    }
    fn hit_points(&mut self, unit: u64) -> i32 {
        read_unit_for(self.owner, unit, |_, u| u.hit_points() as i32)
    }
    fn undetectable(&mut self, unit: u64, target: u64) -> bool {
        // the target cloaked, an enemy's, and not a cloak detector itself
        read_unit_for(self.owner, unit, |world, u| {
            let Some(v) = crate::world::UnitView::from_world_handle(world, target) else { return false };
            let Some(c) = v.complex_unit_in(world) else { return false };
            let (Some(mine), Some(theirs)) = (u.player_in(world), v.player_in(world)) else { return false };
            c.cloakable()
                && c.cloaked()
                && theirs.handle() != mine.handle()
                && mine.enemy(theirs.id() as usize) != 0
                && v.class_in(world).is_some_and(|k| k.unit_class().fields.mCloakRadius == 0)
        })
    }
    fn complex_unit(&mut self, unit: u64) -> u64 {
        read_unit_for(self.owner, unit, |world, u| u.complex_unit_handle_in(world))
    }
}

impl ExploreHost for OpHost<'_> {
    fn finish_search(&mut self, goal: u64, state: crate::units::explore::Explore) {
        GoalUpdate::Explore { state, reset_attempts: true }.apply_for(self.owner, goal);
    }
    fn rings(&mut self, unit: u64, search: &mut super::explore::Explore) -> Option<super::explore::RingSearch> {
        read_unit_for(self.owner, unit, |w, u| search.rings_in(w, u))
    }
    fn fallback(&mut self, unit: u64, search: &mut super::explore::Explore) -> super::explore::Fallback {
        use super::explore::Fallback;
        match read_unit_for(self.owner, unit, |w, u| search.fallback_in(w, u)) {
            Fallback::OnMap(choice) => Fallback::OnMap(choice.and_then(|choice| {
                use crate::cp::Selection;
                match choice.choose() {
                    std::ops::ControlFlow::Break(result) => result,
                    std::ops::ControlFlow::Continue(area) => {
                        let sample = area.read_for(self.owner, |_, sample| sample)?;
                        let point = sample.draw();
                        Some((point.mX, point.mY))
                    }
                }
            })),
            Fallback::OffMap { limits, random } => Fallback::OffMap { limits, random },
        }
    }
    fn ring_tiles(
        &mut self,
        (x, y): (i32, i32),
        ring: i32,
        random: &ee_base::random::RandomStream,
        recording: &crate::app::capture::Recording,
    ) -> Vec<(i32, i32)> {
        // EEGetSquareRingTiles (noted), then EEAIRandomShuffle over the physics' draws
        let mut tiles: Vec<(i32, i32)> = crate::units::uu_direct::square_ring_tiles(recording, x, y, ring)
            .into_iter()
            .map(|t| (t[0], t[1]))
            .collect();
        crate::units::uu_direct::ai_random_shuffle(&mut tiles, |lo, hi| random.generate_int(lo, hi));
        tiles
    }
    fn tile_screen(&mut self, unit: u64, (x, y): (i32, i32), rejected: bool) -> bool {
        super::unit_queries::UnitQueries { unit, class: 0 }.inspect_target_for(self.owner, |target| {
            let world = target.world;
            let Some(tile) = crate::world::WorldView::from_world(world)
                .and_then(|v| v.map())
                .and_then(|m| m.tile(i64::from(x), i64::from(y)))
            else {
                return true;
            };
            let border = world.map().is_some_and(|map| {
                let m = &map.rts;
                let h = m.mL195610;
                x + y == m.mL195608 || y - x == h || x + y == m.mL19560C || x - y == h
            });
            if border || crate::units::tile_sight::VisibleTile(tile.handle()).for_owner(world, unit) {
                return true;
            }
            let u = target.view();
            let class = u.as_ref().and_then(|u| u.class_in(world));
            let airborne = class.as_ref().is_some_and(|c| c.domains() & 1 != 0)
                && (!crate::astar::world_view::published_map(world).is_some_and(|m| m.terrain.is_space_map())
                    || u.as_ref().zip(class.as_ref()).is_some_and(|(u, c)| {
                        crate::units::cls_answers::can_move_on_terrain(
                            &c.unit_class().fields,
                            u.stats().map(|s| &s.upgrade().fields),
                            12,
                        )
                    }));
            let cell = [x as f32 + 0.5, y as f32 + 0.5, 0.0];
            airborne
                || rejected
                || u.and_then(|u| u.active_group_id())
                    .and_then(|id| world.groups().get(id))
                    .is_some_and(|group| crate::units::ag::is_cell_taken(world, group, cell))
        })
    }
    fn can_stand(&mut self, unit: u64, (x, y): (i32, i32)) -> bool {
        crate::units::uu_direct::can_stand_on(self.owner, x, y, unit)
    }
    fn reachable(&mut self, unit: u64, from: (i32, i32), to: (i32, i32)) -> bool {
        #[cfg(not(test))]
        {
            crate::astar::request::reachable_for_exploration(self.owner, unit, from, to)
        }
        #[cfg(test)]
        {
            let _ = unit;
            super::uu_cases::read_records_in(self.owner, |view| super::explore::same_area(view.0, from, to))
        }
    }
    fn random(&mut self, low: i32, high: i32, random: &ee_base::random::RandomStream) -> i32 {
        random.generate_int(low, high)
    }
    fn notice_foreign(&mut self, unit: u64) {
        #[cfg(not(test))]
        {
            let target = super::uu_body::game::Search::Explore.run(self.owner, unit);
            if target != 0 {
                super::step::UnitStep::for_owner(self.owner, unit, |step| step.notice_foreign(target));
            }
        }
        #[cfg(test)]
        {
            let _ = unit;
        }
    }
    fn begin_search(&mut self, goal: u64, unit: u64) -> Option<super::explore::Explore> {
        let (mut search, player) =
            read_unit_for(self.owner, unit, |w, u| super::explore::Explore::start_in(w, u, goal))?;
        if let Some(player) = player {
            #[cfg(not(test))]
            let owns =
                super::uu_ffi::player_units_of_type_in(self.owner, LIGHTHOUSE_AT_ALEXANDRIA, player, &mut Vec::new())
                    > 0;
            #[cfg(test)]
            let owns = read_unit_for(self.owner, unit, |world, u| {
                u.player_in(world).is_some_and(|p| {
                    p.id() as i32 == player
                        && p.units_in(world).any(|member| {
                            member.class_in(world).is_some_and(|c| c.unit_type() as i32 == LIGHTHOUSE_AT_ALEXANDRIA)
                        })
                })
            });
            search.lighthouse(owns);
        }
        Some(search)
    }
}

impl crate::units::world::WorldHost for OpHost<'_> {
    fn build_area(&mut self, unit: u64, range: super::world::BuildRange) -> (EeUnitsBuildUnit, Vec<u64>) {
        #[cfg(not(test))]
        return super::uu_cases::read_records_in(self.owner, |records| {
            let world = records.0;
            let record = if unit == 0 {
                EeUnitsBuildUnit::default()
            } else {
                let view = crate::world::UnitView::from_world_handle(world, unit).expect("a unit handle");
                build_unit_in(world, &view, false)
            };
            let (center, radius) = range.circle(&record);
            (record, super::uu_ffi::units_in_radius_in(world, center, radius))
        });
        #[cfg(test)]
        {
            let _ = (unit, range);
            unreachable!("live region query")
        }
    }
    fn footprint_tiles(&mut self, unit: u64) -> Vec<(i32, i32)> {
        crate::units::uu_direct::footprint_tiles(self.owner, unit).into_iter().map(|t| (t[0], t[1])).collect()
    }
    fn footprint_units(&mut self, unit: u64) -> Vec<u64> {
        crate::units::uu_direct::units_on(self.owner, &crate::units::uu_direct::footprint_tiles(self.owner, unit))
    }
    fn blocking_units(&mut self, player: u64, unit_type: i32, x: i32, y: i32) -> Vec<u64> {
        crate::units::uu_direct::tile_units_standing(self.owner, player, unit_type, [x, y], 2)
    }
    fn movable_units(&mut self, player: u64, unit_type: i32, x: i32, y: i32) -> Vec<u64> {
        crate::units::uu_direct::tile_units_standing(self.owner, player, unit_type, [x, y], 1)
    }
    fn tile_standing(&mut self, unit: u64, player: u64, unit_type: i32) -> i32 {
        crate::units::uu_direct::tile_unit_standing(self.owner, unit, player, unit_type, false)
    }
    fn action_changed(&mut self, unit: u64) {
        #[cfg(not(test))]
        {
            // Starting an action may replace the class.
            super::uck_kinds::game::current_action(self.owner, unit, true);
        }
        #[cfg(test)]
        {
            let _ = unit;
        }
    }
    fn new_build_goal(&mut self, player: u64, target: u64) -> u64 {
        // EEUGRust::NewBuildRepair(player, target, false): the object, then the build body's constructor
        let goal = self.new_goal(GOAL_BUILD_REPAIR, false);
        let mut io = EeUnitsGoalIo::default();
        crate::units::build::body(GoalAction::NewBuild, goal, player, target, &mut io, self);
        goal
    }
    fn set_gather_storage(&mut self, goal: u64, storage: u64) {
        let mut io = EeUnitsGoalIo::default();
        crate::units::gather::body(GoalAction::GatherSetStorage, goal, storage, 0, &mut io, self);
    }
}

impl crate::units::world::GatheringHost for OpHost<'_> {
    fn harvest(&mut self, unit: u64, resource: u64) -> super::world::Harvest {
        use super::world::Harvest;
        super::unit_queries::UnitQueries { unit, class: 0 }.inspect_target_for(self.owner, |worker| {
            let world = worker.world;
            let u = worker.view();
            let r = crate::world::UnitView::from_world_handle(world, resource);
            let class = r.as_ref().and_then(|r| r.class_in(world));
            Harvest {
                worker_category: u.as_ref().and_then(|v| v.class_in(world)).map_or(0, |c| c.category() as i32),
                animation: u.filter(|v| v.is_complex()).map_or(0, |v| v.complex_fields().mAnimation as i32),
                category: class.as_ref().map_or(0, |c| c.category() as i32),
                hit_points: r.as_ref().map_or(0, |v| v.hit_points() as i32),
                resource_type: r.as_ref().map_or(0, |v| v.resource_type() as i32),
                unit_type: class.map_or(0, |c| c.unit_type() as i32),
            }
        })
    }
    fn take_hit(&mut self, resource: u64, unit: u64) {
        #[cfg(not(test))]
        {
            use super::cu_records::{FloatField, RecordQuery};
            let damage = ee_base::math::um::lrintf(FloatField::Attack.live_in(self.owner, unit)) as i64;
            super::eu_hit::game::run_take_hit(self.owner, (resource, unit), damage, 0, 1);
        }
        #[cfg(test)]
        {
            let _ = (resource, unit);
        }
    }
    fn take_one(&mut self, resource: u64, unit: u64) {
        #[cfg(not(test))]
        {
            // Depletion can reenter. Read the gatherer only after that completes.
            super::eu_body::game::deplete_resource_in(self.owner, resource, 1);
            let change = super::step::UnitStep::for_owner(self.owner, unit, |step| step.credit_gatherer(resource));
            change.apply(&mut super::cu_body::game::Game::for_owner(self.owner), unit);
        }
        #[cfg(test)]
        {
            let _ = (resource, unit);
        }
    }
    fn regrow(&mut self, resource: u64, unit: u64) {
        #[cfg(not(test))]
        {
            super::eu_more::regrow_forest(&mut super::eu_more::game::Game::for_owner(self.owner), resource, unit);
        }
        #[cfg(test)]
        {
            let _ = (resource, unit);
        }
    }
    fn work_timer(&mut self, unit: u64, resource: u64) {
        super::step::UnitStep::for_owner(self.owner, unit, |step| {
            super::goal_split::GatherTime::start(step.world, unit, resource)
        });
    }
    fn prepare_tools(&mut self, unit: u64) -> bool {
        #[cfg(not(test))]
        {
            super::cu_misc::prepare_tools(&mut super::cu_body::game::Game::for_owner(self.owner), unit)
        }
        #[cfg(test)]
        {
            let _ = unit;
            false
        }
    }
    fn mining_beam(&mut self, unit: u64, resource: u64) {
        #[cfg(not(test))]
        {
            use crate::world::effects::{EffectPlace, EffectRequest};
            super::step::UnitStep::for_owner(self.owner, unit, |step| {
                let [x, y, z] = super::unit_geom::position_of_in(step.world, resource);
                let graphic_effect = step
                    .world
                    .shared
                    .graphic_effects
                    .get(crate::game_ids::EEGraphicEffectID::kGraphicEffectSpaceCitizenMiningBeam as u32)
                    as u64;
                step.world.emit_effect(EffectRequest {
                    graphic_effect,
                    place: EffectPlace::UnitToPoint {
                        unit,
                        at: ee_base::math::types::Ge3DPoint { x, y, z },
                        goal_index: 0,
                    },
                });
                // Enqueuing the beam cannot call back into the simulation.
                if let Some(unit) = step.goal_unit() {
                    unit.complex.mFireEffect.mValue = 0;
                }
            });
        }
        #[cfg(test)]
        {
            let _ = (unit, resource);
        }
    }
    fn adopt_resource(&mut self, unit: u64, resource_type: i32, face: Option<u64>) {
        use crate::units::{dop_records::RecordUpdate, world::AdoptResource};
        let facing = AdoptResource { kind: resource_type, face }.commit_in(self.owner, unit);
        #[cfg(not(test))]
        {
            use crate::units::{cu_more, world::Facing};
            let game = &mut crate::units::cu_body::game::Game::for_owner(self.owner);
            match facing {
                None => {}
                Some(Facing::Point(target)) => cu_more::face_point_target(game, unit, target),
                Some(Facing::Square { x, y, size }) => cu_more::face_toward_square(game, unit, x, y, size),
            }
        }
        #[cfg(test)]
        let _ = facing;
    }
    fn find_fish(&mut self, unit: u64, fish: u64) -> u64 {
        // the naval citizen's FindResourceOfKind around the fish: five times its sight, the fish's type
        let (range, kind) = read_unit_for(self.owner, unit, |world, u| {
            let range = crate::units::physics::lrintf(unit_line_of_sight(u) * 5.0);
            let fish = crate::world::UnitView::from_world_handle(world, fish).expect("a unit handle");
            (range, fish.resource_type() as i32)
        });
        crate::units::gather_world::GatherWorldHost::resource_of_kind(self, unit, fish, fish, range, kind, &[], true)
    }
    fn naval_start(&mut self, unit: u64) -> (bool, std::sync::Arc<ee_base::random::RandomStream>) {
        super::unit_queries::UnitQueries { unit, class: 0 }.inspect_target_for(self.owner, |target| {
            let computer = unit != 0
                && target
                    .view()
                    .expect("a unit handle")
                    .player_in(target.world)
                    .is_some_and(|p| p.has_computer_player());
            (computer, target.world.shared.random.clone())
        })
    }
    fn can_fire_over_walls(&mut self, unit: u64) -> bool {
        read_unit_for(self.owner, unit, |_, u| u.stats().is_some_and(|s| s.upgrade().fields.mCanFireOverWalls))
    }
}

impl OpHost<'_> {
    /// The class predicate for CanLoad and CanUnloadAt is distinct from
    /// the kind mask used by the rendezvous and unload methods.
    fn transport_class(&self, unit: u64) -> Option<u64> {
        super::rec::with_unit_and_class_in(self.owner, unit, |_, _, class| {
            class.filter(|c| c.fields.is_transport()).map(|c| c.as_handle())
        })
        .flatten()
    }
}

/// Recover saved transport links. A held unit can exist without a complex
/// unit, which the save format treats differently from a missing unit.
pub(super) fn saved_complex(world: &crate::World, id: u32) -> Option<u64> {
    let unit = super::ffi::UnitLookup::Held.resolve_in(world, id) as u64;
    if unit == 0 {
        return None;
    }
    let view = crate::world::UnitView::from_world_handle(world, unit).expect("a unit handle");
    Some(view.complex_unit_handle_in(world))
}

fn carrier_in(world: &crate::World, unit: u64, u: &crate::world::UnitView<'_>) -> Carrier {
    let class = u.class_in(world);
    let (x, y) = u.tile_xy();
    Carrier {
        unit,
        class: class.as_ref().map_or(0, |c| c.handle()),
        kind: transport_kind(class.as_ref()),
        teleporter: class.as_ref().is_some_and(|c| c.unit_type() as i64 == UNIT_TYPE_TELEPORTER),
        range: class.as_ref().map_or(0.0, |c| c.unload_range()),
        tile: (x as i32, y as i32),
        count: u.cargo_len() as u32,
        first: world.units().handle_of_opt(u.cargo_id(0)),
    }
}

struct RestoreCarrier(u32);
impl super::goal_obj::GoalMutation for RestoreCarrier {
    type Pending = Option<Carrier>;
    fn prepare_in(self, world: &mut crate::World) -> Option<Carrier> {
        let unit = saved_complex(world, self.0)?;
        if let Some(key) = world.units().id_of_handle(unit) {
            world.units_mut().add_holder(key);
        }
        let view = crate::world::UnitView::from_world_handle(world, unit).expect("a unit handle");
        Some(carrier_in(world, unit, &view))
    }
}

impl UnloadHost for OpHost<'_> {
    fn restore_carrier(&mut self, id: u32) -> Option<Carrier> {
        use super::goal_obj::GoalMutation;
        RestoreCarrier(id).commit_for(self.owner)
    }
    fn carrier(&mut self, unit: u64) -> Carrier {
        read_unit_for(self.owner, unit, |w, u| carrier_in(w, unit, u))
    }
    fn departure(&mut self, unit: u64) -> Departure {
        read_unit_for(self.owner, unit, |world, u| {
            if u.cargo_len() == 0 {
                return Departure::Empty;
            }
            Departure::loaded((!player_human_in(world, u)).then(|| {
                let cargo = u.cargo_in(world, 0).expect("a transport's first cargo");
                cargo.class_in(world).expect("a unit's class").category() as i64
            }))
        })
    }
    fn can_unload_at(&mut self, unit: u64, tile: (i32, i32)) -> bool {
        #[cfg(not(test))]
        return match self.transport_class(unit) {
            Some(class) => super::ucn_noted::ee_units_ucn_can_unload_at(self.owner, class, unit, tile.0, tile.1),
            None => super::uc_rest::tile_free(
                &mut super::uc_body::game::Game::for_owner(self.owner),
                tile.0 as u32,
                tile.1 as u32,
            ),
        };
        #[cfg(test)]
        {
            let _ = (unit, tile);
            false
        }
    }
    fn find_unload_tiles(&mut self, unit: u64, tiles: &mut [(i32, i32); 4]) {
        #[cfg(not(test))]
        {
            let [destination, mut unload, mut first, mut stop] = tiles.map(<[i32; 2]>::from);
            let class = super::cu_fwd_view::class_for(self.owner, unit);
            super::ucn_noted::ee_units_ucn_unload_tiles(
                self.owner,
                class,
                unit,
                destination,
                &mut unload,
                &mut first,
                &mut stop,
            );
            *tiles = [destination, unload, first, stop].map(Into::into);
        }
        #[cfg(test)]
        let _ = (unit, tiles);
    }
    fn can_unload_near(&mut self, carrier: Carrier, tiles: &mut [(i32, i32); 3]) -> bool {
        #[cfg(not(test))]
        return super::ucn_noted::ee_units_ucn_can_unload_near(
            self.owner,
            carrier.class,
            carrier.unit,
            carrier.first,
            tiles[0].into(),
            tiles[1].into(),
            tiles[2].into(),
        );
        #[cfg(test)]
        {
            let _ = (carrier, tiles);
            false
        }
    }
    fn same_player(&mut self, unit: u64, other: u64) -> bool {
        read_unit_for(self.owner, unit, |w, u| same_player_in(w, u, other))
    }
    fn hit_points(&mut self, unit: u64) -> i32 {
        read_unit_for(self.owner, unit, |_, u| u.hit_points() as i32)
    }
    fn start_action_only(&mut self, unit: u64, action: i64) {
        self.begin_action(unit, action);
    }
    fn fire_cargo(&mut self, carrier: Carrier) {
        #[cfg(not(test))]
        super::ucn_noted::ee_units_ucn_fire_shot(self.owner, carrier.class, carrier.unit);
        #[cfg(test)]
        let _ = carrier;
    }
    fn unload_at(&mut self, carrier: Carrier, tile: (i32, i32)) {
        #[cfg(not(test))]
        super::uck_dispatch::game::unload_at(
            self.owner,
            carrier.class,
            carrier.unit,
            i64::from(tile.0),
            i64::from(tile.1),
        );
        #[cfg(test)]
        let _ = (carrier, tile);
    }
    fn unload_sound(&mut self, unit: u64, space: bool) {
        LoadHost::play_sound(self, unit, super::unload::sound_id(space));
    }
}

fn load_class_in(world: &crate::World, u: &crate::world::UnitView) -> LoadClass {
    let Some(c) = u.class_in(world) else { return LoadClass::default() };
    let f = &c.unit_class().fields;
    LoadClass {
        garrison_capacity: f.mGarrisonCapacity as i32,
        transport_capacity: f.mTransportCapacity as i32,
        weight: f.mWeight as i32,
        garrison_technology: f.mGarrisonTechnology as i32,
        unit_type: c.unit_type() as i64,
        can_garrison: f.mCanGarrison,
        tile_size: c.tile_size() as i32,
        load_range: f.mLoadRange,
        inner_sphere: f.mInnerCollisionSphere,
    }
}
impl LoadHost for OpHost<'_> {
    fn load_class(&mut self, unit: u64) -> LoadClass {
        if unit == 0 {
            return LoadClass::default();
        }
        read_unit_for(self.owner, unit, load_class_in)
    }
    fn load_unit(&mut self, unit: u64) -> LoadUnit {
        if unit == 0 {
            return LoadUnit::default();
        }
        read_unit_for(self.owner, unit, |world, view| {
            let c = view.complex_fields();
            let no_waypoints = world
                .units()
                .get_by_handle(unit)
                .expect("a unit handle")
                .waypoints
                .as_deref()
                .is_none_or(|w| w.is_empty());
            LoadUnit {
                garrison_count: c.mGarrisonCount,
                cargo_room: c.mCargoRoom,
                hit_points: view.hit_points() as i32,
                disabled: c.mIsDisabled,
                no_waypoints,
            }
        })
    }
    fn unit_location(&mut self, unit: u64) -> [f32; 3] {
        read_unit_for(self.owner, unit, |world, u| u.location_in(world))
    }
    fn line_blocked(&mut self, from: (i32, i32), to: (i32, i32)) -> bool {
        crate::units::uu_direct::line_blocked(self.owner, from.0, from.1, to.0, to.1)
    }
    fn transport_kind(&mut self, unit: u64) -> i64 {
        read_unit_for(self.owner, unit, |world, u| transport_kind(u.class_in(world).as_ref()))
    }
    fn can_load(&mut self, container: u64, unit: u64) -> bool {
        #[cfg(not(test))]
        return self
            .transport_class(container)
            .is_some_and(|class| super::ucn_noted::ee_units_ucn_can_load(self.owner, class, container, unit));
        #[cfg(test)]
        {
            let _ = (container, unit);
            false
        }
    }
    fn boarding_location(&mut self, unit: u64, container: u64, location: [f32; 3], out: &mut [f32; 3]) {
        #[cfg(not(test))]
        {
            super::ucn_noted::ee_units_ucn_boarding_location(self.owner, unit, container, &location, out);
        }
        #[cfg(test)]
        let _ = (unit, container, location, out);
    }
    fn pick_tile_near(&mut self, unit: u64, container: u64, out: &mut [f32; 3]) -> bool {
        crate::units::uu_direct::pick_adjacent(self.owner, (unit, container), out)
    }
    fn rendezvous_tiles(&mut self, container: u64, units: &[u64], base: bool, tiles: &mut [(i32, i32); 2]) {
        if base {
            let (x, y) = self.unit_tile(container);
            *tiles = [(x as i32, y as i32); 2];
            return;
        }
        #[cfg(not(test))]
        {
            use super::kinds::{class_kinds_of, EE_CLASS_KIND_TRANSPORT};
            let class = super::rec::with_unit_and_class_in(self.owner, container, |_, _, class| {
                class
                    .filter(|c| class_kinds_of(c.fields.mCategory) & EE_CLASS_KIND_TRANSPORT != 0)
                    .map_or(0, |c| c.as_handle())
            })
            .unwrap_or_default();
            let [mut transport, mut passenger] = tiles.map(<[i32; 2]>::from);
            super::ucn_noted::ee_units_ucn_rendezvous_tiles(
                self.owner,
                class,
                units,
                container,
                &mut transport,
                &mut passenger,
            );
            *tiles = [transport.into(), passenger.into()];
        }
        #[cfg(test)]
        let _ = units;
    }
    fn center_offset(&mut self, container: u64, point: &mut [f32; 2]) {
        let (x, y) = crate::units::uu_direct::with_game(self.owner, |g| g.center_offset(container, point[0], point[1]));
        *point = [x, y];
    }
    fn garrison_plan(&mut self, container: u64) -> (LoadClass, Option<(i32, bool)>) {
        if container == 0 {
            return Default::default();
        }
        read_unit_for(self.owner, container, |world, u| {
            let class = load_class_in(world, u);
            let upgrade = super::tech_cases::garrison_upgrade(world, container, class.garrison_technology);
            (class, upgrade)
        })
    }
    fn contains_passenger(&mut self, container: u64, unit: u64) -> bool {
        read_unit_for(self.owner, container, |world, u| {
            crate::units::load::contains_in(world, u.active_goal_handle(), unit)
        })
    }
    fn remove_passenger(&mut self, container: u64, unit: u64, current_kind: Option<u8>) {
        use crate::units::dop_records::RecordUpdate;
        let removal = crate::units::load::RemovePassenger { unit, current_kind };
        let effect = removal.commit_in(self.owner, container);
        crate::units::load::apply_references(effect, self);
    }
    fn replacement(&mut self, old: u64, new: u64, check_queue: Option<u64>) -> super::load::Replacement {
        use super::load::Replacement;
        read_unit_for(self.owner, old, |world, old| {
            let same = same_player_in(world, old, new);
            let queued = check_queue
                .and_then(|owner| world.units().get_by_handle(owner))
                .and_then(|u| u.owned_goal_queue(1))
                .and_then(|queue| queue.goal(0))
                .and_then(|goal| world.goals().get_raw(goal));
            if queued.is_some_and(|goal| goal.kind == GOAL_LOAD_GARRISON) {
                Replacement::ClearGarrison
            } else if same {
                Replacement::SamePlayer
            } else {
                Replacement::OtherPlayer
            }
        })
    }
    fn clear_goals(&mut self, unit: u64, index: i64) {
        #[cfg(not(test))]
        super::cu_life::clear_goals(&mut super::cu_body::game::Game::for_owner(self.owner), unit, index as i32 as i64);
        #[cfg(test)]
        let _ = (unit, index);
    }
    fn holder(&mut self, unit: u64) -> u64 {
        read_unit_for(self.owner, unit, |world, u| world.units().handle_of_opt(u.container_id()))
    }
    fn deposit(&mut self, unit: u64, container: u64) {
        #[cfg(not(test))]
        if super::goal_split::deposit_allowed(self.owner, unit, container) {
            super::uu_direct::deposit_load(self.owner, unit, container);
        }
        #[cfg(test)]
        let _ = (unit, container);
    }
    fn garrison_unit(&mut self, container: u64, unit: u64) -> bool {
        #[cfg(not(test))]
        {
            super::cu_cargo::garrison_unit(&mut super::cu_body::game::Game::for_owner(self.owner), container, unit)
        }
        #[cfg(test)]
        {
            let _ = (container, unit);
            false
        }
    }
    fn load_cargo(&mut self, container: u64, unit: u64) -> i64 {
        #[cfg(not(test))]
        {
            super::cu_cargo::load_cargo(
                &mut super::cu_body::game::Game::for_owner(self.owner),
                container,
                unit,
                false,
                false,
            ) as i32 as i64
        }
        #[cfg(test)]
        {
            let _ = (container, unit);
            0
        }
    }
    fn carried(&mut self, container: u64, unit: u64, garrison: bool) -> bool {
        read_unit_for(self.owner, container, |world, carrier| {
            if carrier.hit_points() <= 0 {
                return false;
            }
            if garrison {
                crate::world::UnitView::from_world_handle(world, unit).expect("a unit handle").hit_points() <= 0
            } else {
                carrier.complex_fields().mCargo.iter().any(|&cargo| world.units().handle_of_opt(cargo) == unit)
            }
        })
    }
    fn play_sound(&mut self, unit: u64, sound: i64) {
        #[cfg(not(test))]
        {
            super::goal_view::play_unit_sound(self.owner, unit, sound);
        }
        #[cfg(test)]
        {
            let _ = (unit, sound);
        }
    }
    fn loading_action(&mut self, goal: u64, unit: u64) -> Option<super::load::LoadingAction> {
        super::uu_cases::read_records_in(self.owner, |view| super::load::LoadingAction::read(view.0, goal, unit))
    }
    fn replace_class(&mut self, replacement: super::uu_body::Replacement) {
        #[cfg(not(test))]
        super::uu_body::game::replace_for_owner(self.owner, replacement);
        #[cfg(test)]
        let _ = replacement;
    }
    fn begin_waiting(&mut self, unit: u64) -> Option<i64> {
        super::step::UnitStep::for_owner(self.owner, unit, |step| {
            let world = step.world;
            UnitEdit::PhysicsAction(3).apply_in(world, unit);
            let view =
                (unit != 0).then(|| crate::world::UnitView::from_world_handle(world, unit).expect("a unit handle"));
            let animation = view.as_ref().map_or(0, |u| u.complex_fields().mAnimation as i64);
            super::load::waiting_animation(animation, &world.shared.random, || {
                view.expect("a unit handle").stats().is_some_and(|s| s.upgrade().fields.mCanFireOverWalls)
            })
        })
    }
    fn hit_points(&mut self, unit: u64) -> i32 {
        read_unit_for(self.owner, unit, |_, u| u.hit_points() as i32)
    }
    fn write_f32(&mut self, value: f32) -> i32 {
        self.file().write_f32(value)
    }
    fn read_f32(&mut self, value: &mut f32) -> i32 {
        self.file().read_f32(value)
    }
}

impl BuildHost for OpHost<'_> {
    fn build_unit(&mut self, unit: u64) -> EeUnitsBuildUnit {
        if unit == 0 {
            return EeUnitsBuildUnit::default();
        }
        read_unit_for(self.owner, unit, |w, u| build_unit_in(w, u, false))
    }
    fn build_unit_basic(&mut self, unit: u64) -> EeUnitsBuildUnit {
        if unit == 0 {
            return EeUnitsBuildUnit::default();
        }
        read_unit_for(self.owner, unit, |w, u| build_unit_in(w, u, true))
    }
    fn building_technology(&mut self, unit: u64, player: u64) -> (EeUnitsBuildUnit, u64) {
        if unit == 0 {
            return Default::default();
        }
        read_unit_for(self.owner, unit, |world, view| {
            let fields = build_unit_in(world, view, true);
            let node = world
                .player_by_handle(player)
                .and_then(|p| p.objects.mTechnologies)
                .and_then(|id| world.tech().tree_get(id, fields.table_technology))
                .map_or(0, crate::ids::TechNodeId::to_raw);
            (fields, node)
        })
    }
    fn compute_amount(&mut self, work: super::build::BuildAmount) -> i32 {
        use super::goal_obj::GoalMutation;
        work.commit_for(self.owner)
    }
    fn schedule(&mut self, worker: u64, schedule: super::build::BuildSchedule) {
        super::step::UnitStep::for_owner(self.owner, worker, |step| schedule.commit(step));
    }
    fn identity(&mut self, goal: u64) -> super::build::BuildIdentity {
        goal_obj::read_goal(self.owner, goal, super::build::BuildIdentity::read)
    }
    fn count_builder(&mut self, unit: u64, change: super::build::BuilderChange) {
        super::step::UnitStep::for_owner(self.owner, unit, |step| {
            let Some(row) = step.goal_unit() else {
                // Joining was a best-effort edit. Leaving reads a live site first.
                assert!(unit == 0 || matches!(change, super::build::BuilderChange::Join), "a unit handle");
                return;
            };
            let complex = row.rts.mObjectKind.mValue == super::kinds::EE_OBJECT_COMPLEX_UNIT;
            change.apply(&mut row.complex.mNumBuilders, complex);
        });
    }
    fn attack_part(&mut self, unit: u64, target: u64) -> u64 {
        crate::units::uu_direct::attack_part(self.owner, unit, target)
    }
    fn in_work_reach(&mut self, unit: u64, target: u64) -> bool {
        #[cfg(not(test))]
        {
            crate::combat::cg_query::cgq_in_work_reach(self.owner, unit, target)
        }
        #[cfg(test)]
        {
            let _ = (unit, target);
            false
        }
    }
    fn surrounding_tiles(&mut self, target: u64) -> Vec<(i32, i32)> {
        #[cfg(not(test))]
        {
            let mut tiles = Vec::new();
            super::unit_queries::UnitQueries { unit: target, class: 0 }.inspect_link_for(self.owner, |world, unit| {
                let class =
                    unit.and_then(|u| world.class(u.unit.mUnitClass?)).map_or(0, crate::world::UnitClass::as_handle);
                super::ucn_noted::surrounding_tiles_in(world, (class, target), &mut tiles, 1, false);
            });
            tiles.into_iter().map(|[x, y]| (x, y)).collect()
        }
        #[cfg(test)]
        {
            let _ = target;
            Vec::new()
        }
    }
    fn complete_building(&mut self, worker: u64, outer: u64, target_type: i32) {
        #[cfg(not(test))]
        {
            super::goal_view::complete_building(self.owner, (worker, outer), target_type);
        }
        #[cfg(test)]
        {
            let _ = (worker, outer, target_type);
        }
    }
    fn play_effect(&mut self, unit: u64, effect: i32) {
        #[cfg(not(test))]
        {
            super::cu_misc::play_effect(
                &mut super::cu_body::game::Game::for_owner(self.owner),
                unit,
                i64::from(effect),
            );
        }
        #[cfg(test)]
        {
            let _ = (unit, effect);
        }
    }
    fn finish_production(&mut self, unit: u64, goal: u64) -> bool {
        super::step::UnitStep::for_owner(self.owner, unit, |step| {
            let unit = step.goal_unit().expect("a unit handle");
            unit.complex.mProductionTime = 0;
            unit.complex.mGoalState.map_or(0, crate::ids::GoalId::to_raw) == goal
        })
    }
    fn face_target(&mut self, unit: u64, target: u64) {
        #[cfg(not(test))]
        {
            super::cu_more::face_target(&mut super::cu_body::game::Game::for_owner(self.owner), unit, target);
        }
        #[cfg(test)]
        {
            let _ = (unit, target);
        }
    }
    fn fill_parts(&mut self, outer: u64) {
        #[cfg(not(test))]
        {
            let mut current = outer;
            while let Some((part, maximum)) = super::goal_split::next_part_health(self.owner, current) {
                if let Some(points) = maximum {
                    super::eu_body::game::set_hit_points_in(self.owner, part, points);
                }
                current = part;
            }
        }
        #[cfg(test)]
        {
            let _ = outer;
        }
    }
    fn next_free_tile(&mut self, unit: u64, target: u64) -> Option<[f32; 3]> {
        let mut p = [0.0; 3];
        crate::units::uu_direct::find_next_free_tile(self.owner, unit, target, &mut p).then_some(p)
    }
    fn cancel_foundation(&mut self, outer: u64, worker: u64, node: u64) {
        #[cfg(not(test))]
        {
            super::goal_view::cancel_foundation(self.owner, (outer, worker), node);
        }
        #[cfg(test)]
        {
            let _ = (outer, worker, node);
        }
    }
    fn location_goal(&mut self, unit: u64, point: [f32; 3]) {
        goals::force_move(self.owner, unit, point);
    }
    fn help_build_nearby(&mut self, unit: u64, target: u64) {
        crate::units::world::help_build_nearby(self, unit, target);
    }
    fn tend_next_farm(&mut self, unit: u64, target: u64) {
        crate::units::gather_world::tend_next_farm(self, unit, target);
    }
    fn gather_near(&mut self, unit: u64, target: u64) {
        crate::units::gather_world::gather_near_building(self, unit, target);
    }
    fn gate_side_part(&mut self, target: u64) -> bool {
        #[cfg(not(test))]
        {
            crate::combat::cg_context::side_part_for(self.owner, target).unwrap_or(false)
        }
        #[cfg(test)]
        {
            let _ = target;
            false
        }
    }
    fn build_event(&mut self, goal: u64) {
        use super::eu_more::{Game, UnitRecords};
        let mut records = Game::for_owner(self.owner);
        let mut events = None;
        while let Some(boundary) =
            records.records(|world| events.get_or_insert_with(|| super::build::site_events(world, goal)).advance(world))
        {
            boundary.deliver(self.owner);
        }
    }
    fn abandon_building(&mut self, _unit: u64, _target: u64) {
        // (main's stage 6: the C++ build manager is gone; the Lua verbs send builders to the foundations left
        // without one, data/ai/lib/verbs.lua)
    }
    fn halt(&mut self, unit: u64, action: i64) {
        // `SetCurrentPhysicsAction((long)action)`, `SetVelocity(0.0f)`, `mAngularVelocity = GEOrientation()`
        crate::units::step::UnitStep::for_owner(self.owner, unit, |step| step.halt_goal(action as i32 as u32));
    }
    fn site_taken(&mut self, target: u64, player: u64, target_type: i32) -> bool {
        crate::units::world::site_taken(self, target, player, target_type)
    }
    fn footprint_clear(&mut self, target: u64, player: u64, target_type: i32) -> bool {
        crate::units::world::footprint_clear(self, target, player, target_type)
    }
    fn site_free(&mut self, target: u64, player: u64, target_type: i32) -> bool {
        crate::units::world::site_free(self, target, player, target_type)
    }
    fn other_goal_queued(&mut self, unit: u64, goal: u64) -> bool {
        super::rec::with_world_unit_in(self.owner, unit, |world, _, u| {
            u.owned_goal_queue(0).is_some_and(|queue| {
                queue.goals.iter().any(|&other| other != goal && !goals::auto_waypoint_in(world.goals(), other))
            })
        })
        .unwrap_or(false)
    }
    fn work_target(&mut self, goal: u64) -> Option<(u64, EeUnitsBuildUnit, u32)> {
        use super::goal_obj::GoalMutation;
        super::build::NextWork(goal).commit_for(self.owner)
    }
    fn new_gather(&mut self, resource: u64, storage: u64, arg: bool) -> u64 {
        crate::units::goal_calls::gather_in(self.owner, arg, resource, storage)
    }
    fn set_goal(&mut self, unit: u64, goal: u64, queue: i32, flag: i32) {
        if let Ok(index) = usize::try_from(flag) {
            goals::unit_set_goal_in(self.owner, unit, goals::QueueEntry { goal, index }, queue != 0);
        }
    }
    fn nearest_site(&mut self, unit: u64) -> u64 {
        #[cfg(not(test))]
        {
            super::unit_queries::UnitQueries { unit, class: 0 }.inspect_link_for(self.owner, |world, record| {
                let player = super::rec::player_handle_in(world, record.and_then(|u| u.rts.mPlayer));
                super::player_body::nearest_construction_site(world, player, unit)
            })
        }
        #[cfg(test)]
        {
            let _ = unit;
            0
        }
    }
    fn clear_site(&mut self, target: u64) {
        crate::units::uu_direct::clear_site(self.owner, target);
    }
    fn can_produce(&mut self, target: u64, outer: u64) -> bool {
        #[cfg(not(test))]
        {
            let (player, technology) = super::unit_queries::UnitQueries { unit: target, class: 0 }.inspect_link_for(
                self.owner,
                |world, builder| {
                    let player = super::rec::player_handle_in(world, builder.and_then(|u| u.rts.mPlayer));
                    let technology = super::rec::unit_and_class_in(world, outer)
                        .and_then(|(_, c)| c)
                        .map_or(0, |c| c.fields.mTechnology);
                    (player, technology)
                },
            );
            super::player_kind::can_produce(self.owner, player, (technology, 0x20, 1), true, 3, None)
        }
        #[cfg(test)]
        {
            let _ = (target, outer);
            false
        }
    }
    fn can_afford_repair(&mut self, unit: u64, outer: u64, amount: i32) -> bool {
        #[cfg(not(test))]
        {
            let owner = super::cu_fwd_view::owner_in(self.owner, unit);
            super::player::refs_of(self.owner, owner)
                .is_some_and(|refs| refs.economy(|e| e.can_repair((outer, unit), amount as u32)))
        }
        #[cfg(test)]
        {
            let _ = (unit, outer, amount);
            false
        }
    }
    fn friendly(&mut self, player: u64, unit: u64) -> bool {
        // the unit is the player's, or the player is not at war with its owner
        read_unit_for(self.owner, unit, |world, u| {
            let owner = u.player_in(world).expect("a unit's player");
            // A staged player can be absent from the installed player slots.
            crate::world::PlayerView::from_world_handle(world, player)
                .is_some_and(|p| owner.handle() == p.handle() || p.enemy(owner.id() as usize) == 0)
        })
    }
    fn work_site(&mut self, target: u64) -> WorkSite {
        if target == 0 {
            return WorkSite::default();
        }
        read_unit_for(self.owner, target, work_site_in)
    }
    fn payment(&mut self, work: super::build::WorkPayment) -> (super::build::Build, Option<u64>) {
        use super::goal_obj::GoalMutation;
        work.commit_for(self.owner)
    }
    fn pay(&mut self, player: u64, node: u64, fraction: f32) {
        #[cfg(not(test))]
        {
            super::player_kind::pay(self.owner, player, node, 0x20, fraction);
        }
        #[cfg(test)]
        {
            let _ = (player, node, fraction);
        }
    }
    fn set_hit_points(&mut self, unit: u64, hit_points: i32) {
        #[cfg(not(test))]
        {
            super::eu_body::game::set_hit_points_in(self.owner, unit, i64::from(hit_points));
        }
        #[cfg(test)]
        {
            let _ = (unit, hit_points);
        }
    }
    fn foundation_started(&mut self, site: (u64, u64), node: u64) {
        #[cfg(not(test))]
        super::goal_view::foundation_started(self.owner, site, node);
        #[cfg(test)]
        let _ = (site, node);
    }
    fn goal_arg(&mut self, goal: u64) -> bool {
        goal_obj::GoalOrder::read_for(self.owner, goal).base.is_some_and(|base| base.b1c)
    }
    fn deposit(&mut self, unit: u64, target: u64) {
        LoadHost::deposit(self, unit, target);
    }
    fn write_f32(&mut self, value: f32) -> i32 {
        self.file().write_f32(value)
    }
    fn read_f32(&mut self, value: &mut f32) -> i32 {
        self.file().read_f32(value)
    }
}

impl crate::units::location::LocationHost for OpHost<'_> {
    fn unit_category(&mut self, unit: u64) -> i64 {
        read_unit_for(self.owner, unit, |world, u| u.class_in(world).map_or(0, |c| c.category() as i64))
    }
    fn unit_transformation(&mut self, unit: u64) -> ee_base::math::types::GeTransformation {
        ee_base::math::types::GeTransformation { m: read_unit_for(self.owner, unit, |world, u| u.transform_in(world)) }
    }
    fn set_transformation(&mut self, unit: u64, t: &ee_base::math::types::GeTransformation) {
        crate::units::uu_direct::with_game(self.owner, |g| g.set_transformation(unit, t));
    }
    fn set_target_search_timer(&mut self, unit: u64, value: i64) {
        super::step::UnitStep::for_owner(self.owner, unit, |step| {
            if let Some(unit) = step.goal_unit() {
                unit.complex.mTargetSearchTimer = value as i32;
            }
        });
    }
    fn goal_queue_len(&mut self, unit: u64) -> i64 {
        goals::queue_len(self.owner, unit, 0).unwrap_or_default() as i64
    }
    fn write_f32(&mut self, value: f32) -> i32 {
        self.file().write_f32(value)
    }
    fn read_f32(&mut self, value: &mut f32) -> i32 {
        self.file().read_f32(value)
    }
}

/// The search can revisit several centers. Preserve the caller's list and
/// the citizen's original class across all attempts.
#[cfg(not(test))]
struct ResourceSearch<'a> {
    unit: u64,
    class: u64,
    category: u32,
    resource: u64,
    kind: u32,
    taken: &'a [u64],
    farms: bool,
}
#[cfg(not(test))]
impl ResourceSearch<'_> {
    fn around(&self, owner: &dyn crate::world::game_hooks::GameWorld, center: u64, range: i32) -> u64 {
        super::ucn_noted::ee_units_ucn_resource_of_kind(
            owner,
            self.class,
            self.category,
            self.unit,
            center,
            self.resource,
            range,
            self.kind,
            self.taken,
            self.farms,
        )
    }
}

impl GatherHost for OpHost<'_> {
    fn farm_tile(&mut self, farm: u64, near: u64) -> (i32, i32) {
        // the farm's footprint (noted) sorted the MSVC way by EETileDistanceLess(near's tile): the nearest first
        let mut tiles = crate::units::uu_direct::footprint_tiles(self.owner, farm);
        let (cx, cy) = read_unit_for(self.owner, near, |_, n| n.tile_xy());
        let d = |t: &[i32; 2]| {
            let dy = (cy as i32).wrapping_sub(t[1]);
            let dx = (cx as i32).wrapping_sub(t[0]);
            dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy))
        };
        crate::units::msvc_sort::sort_by(&mut tiles, |a, b| d(a) < d(b));
        (tiles[0][0], tiles[0][1])
    }
    fn resource_spot(&mut self, unit: u64, resource: u64, out: &mut [f32; 3]) -> bool {
        crate::units::uu_direct::find_resource_spot(self.owner, unit, resource, out)
    }
    fn next_resource(&mut self, unit: u64, resource: u64, kind: i32, passed: &[u64]) -> u64 {
        #[cfg(not(test))]
        {
            use super::uc_rest::ResourceOrigin;
            use crate::astar::cm_unit::ReachCheck;
            let (origin, check) = super::rec::with_unit_and_class_in(self.owner, unit, |world, citizen, class| {
                let origin = ResourceOrigin::read(world, citizen, class);
                let check = (origin.storage != 0).then(|| {
                    let (_, x, y) = crate::astar::cm_queries::unit_facts_in(world, unit);
                    ReachCheck::read(world, origin.storage, (x, y))
                });
                (origin, check)
            })
            .unwrap_or_default();
            // Complete any continent callbacks before searching either center.
            let reachable = check.is_some_and(|check| check.finish(self.owner));
            let search = ResourceSearch {
                class: origin.class,
                category: origin.category,
                unit,
                resource,
                kind: kind as u32,
                taken: passed,
                farms: true,
            };
            origin.search(unit, reachable, |center, range| search.around(self.owner, center, range))
        }
        #[cfg(test)]
        {
            let _ = (unit, resource, kind, passed);
            0
        }
    }
    fn find_storage(&mut self, unit: u64, new: bool) -> u64 {
        #[cfg(not(test))]
        {
            let class = super::cu_fwd_view::class_for(self.owner, unit);
            super::ucn_noted::ee_units_ucn_find_storage(self.owner, class, unit, new)
        }
        #[cfg(test)]
        {
            let _ = (unit, new);
            0
        }
    }
    fn free_tile(&mut self, unit: u64, storage: u64, out: &mut [f32; 3]) -> bool {
        crate::units::uu_direct::find_next_free_tile(self.owner, unit, storage, out)
    }
    fn tile_height(&mut self, unit: u64) -> f32 {
        read_unit_for(self.owner, unit, |world, u| u.tile_in(world).expect("a unit's tile").height())
    }
    fn at_resource_spot(&mut self, unit: u64, resource: u64) -> bool {
        crate::units::gather_world::at_resource_spot(self, unit, resource)
    }
    fn next_farm(&mut self, unit: u64, resource: u64) {
        crate::units::gather_world::next_farm(self, unit, resource);
    }
    fn storage_search(&mut self, unit: u64) -> Option<u64> {
        // ReleaseFireEffect may change the command. Only its pre-release
        // value determines whether the AI selection is cleared.
        let command = self.unit_command(unit) as u32;
        #[cfg(not(test))]
        super::cu_misc::release_fire_effect(&mut super::cu_body::game::Game::for_owner(self.owner), unit);
        let next = read_unit_for(self.owner, unit, |w, u| StorageAction::after_release(w, u, command));
        let (class, renew) = match next {
            StorageAction::Clear(group) => {
                #[cfg(not(test))]
                super::group_obj::clear(
                    &mut super::group_host::GameGroups::for_owner(self.owner),
                    group as usize as *mut _,
                );
                #[cfg(test)]
                let _ = group;
                // Clearing the group can issue new orders or replace the class.
                read_unit_for(self.owner, unit, StorageAction::search)
            }
            StorageAction::Search(class, renew) => (class, renew),
        };
        #[cfg(not(test))]
        let found = super::ucn_noted::ee_units_ucn_find_storage(self.owner, class, unit, renew);
        #[cfg(test)]
        let found = {
            let _ = (class, renew);
            0
        };
        (found != u64::MAX).then_some(found)
    }
    fn gather_spot(&mut self, unit: u64, resource: u64) -> Option<[f32; 3]> {
        // EEGatherFindSpot (gather_spot.rs; the goal host's case once)
        #[cfg(not(test))]
        return crate::units::gather_spot::game_find_spot(self.owner, unit, resource);
        #[cfg(test)]
        {
            let _ = (unit, resource);
            None
        }
    }
    fn begin_gathering(&mut self, unit: u64, resource: u64) {
        crate::units::world::begin_gathering(self, unit, resource);
    }
    fn deposit_load(&mut self, unit: u64, storage: u64) {
        crate::units::uu_direct::deposit_load(self.owner, unit, storage);
    }
    fn next_tree(&mut self, unit: u64, resource: u64) -> u64 {
        #[cfg(not(test))]
        {
            super::uu_gather_tree::game::ee_units_gather_next_tree(self.owner, unit, resource)
        }
        #[cfg(test)]
        {
            let _ = (unit, resource);
            0
        }
    }
    fn build_farms(&mut self, unit: u64, goal: u64) {
        crate::units::world::build_farms(self, unit, goal);
    }
    fn hunt(&mut self, unit: u64, (goal, resource): (u64, u64)) -> bool {
        use super::goals::{unit_set_goal_in, QueueEntry};
        const HUNT_ACTION: i32 = 0x7e0;
        // Arriving, testing the animal and copying the goal flag do not
        // invoke callbacks. Attack construction may re-enter the same goal.
        let Some(arg) = super::step::UnitStep::for_owner(self.owner, unit, |step| {
            let world = step.world;
            UnitEdit::PhysicsAction(0).apply_in(world, unit);
            let arg = goal_obj::goal_base_in(world, goal).is_some_and(|base| base.b1c);
            let target = crate::world::UnitView::from_world_handle(world, resource).expect("a unit handle");
            (target.hit_points() > 0
                && super::rec::unit_and_class_in(world, unit)
                    .and_then(|(_, class)| class)
                    .is_some_and(|class| super::script::class_action(world, class, HUNT_ACTION) != 0))
            .then_some(arg)
        }) else {
            return false;
        };
        let goal = super::goal_calls::attack_in(self.owner, arg, unit, resource, false);
        unit_set_goal_in(self.owner, unit, QueueEntry { index: 0, goal }, true);
        self.start_action(unit, i64::from(HUNT_ACTION));
        true
    }
    fn set_gathered(&mut self, unit: u64, resource: u64) {
        #[cfg(not(test))]
        {
            super::cu_misc::set_gathered_resource(
                &mut super::cu_body::game::Game::for_owner(self.owner),
                unit,
                resource,
            );
        }
        #[cfg(test)]
        {
            let _ = (unit, resource);
        }
    }
    fn gather_room(&mut self, unit: u64, resource: u64) -> bool {
        super::step::UnitStep::for_owner(self.owner, resource, |step| step.has_gather_room(unit))
    }
    fn last_waypoint(&mut self, unit: u64) -> [f32; 3] {
        super::rec::with_unit_in(self.owner, unit, |u| u.waypoints.as_deref()?.back().map(|wp| wp.location))
            .flatten()
            .expect("the unit's path has a last waypoint")
    }
    fn resource_reach(&mut self, unit: u64, resource: u64, point: [f32; 3]) -> bool {
        crate::units::uu_direct::within_reach_of(self.owner, point, unit, resource)
    }
    fn storage_reach(&mut self, storage: u64, point: [f32; 3]) -> bool {
        // IsStorageInReach: within the storage's inner radius times sqrt 2, squared
        read_unit_for(self.owner, storage, |world, s| {
            let c = s.complex_unit_in(world).expect("a storage's complex unit");
            let range = inner_sphere(world, s) * std::f32::consts::SQRT_2;
            distance_squared_2d(world, &c, point[0], point[1]) <= range * range
        })
    }
    fn set_active(&mut self, goal: u64, active: bool) {
        GoalUpdate::Active(active).apply_for(self.owner, goal);
    }
    fn at_resource(&mut self, unit: u64, resource: u64) -> bool {
        // IsAtResource: on its farm's tile or within reach of another resource; a land gatherer faces it
        let (on_tile, farm) = read_unit_for(self.owner, unit, |world, u| {
            let (x, y) = u.tile_xy();
            let resource = crate::world::UnitView::from_world_handle(world, resource).expect("a unit handle");
            let farm = resource.class_in(world).map_or(0, |c| c.unit_type()) == UNIT_TYPE_FARM;
            let on_tile = crate::units::rec::MapSource::Published
                .select(world)
                .and_then(|map| map.tile(x, y))
                .is_some_and(|tile| tile.units().contains(&resource.handle()));
            (on_tile, farm)
        });
        let result = if farm { on_tile } else { crate::units::uu_direct::within_reach(self.owner, unit, resource) };
        let naval = read_unit_for(self.owner, unit, |world, u| u.class_in(world).map_or(0, |c| c.category()))
            == CATEGORY_NAVAL_CITIZEN;
        if result && !naval {
            BuildHost::face_target(self, unit, resource);
        }
        result
    }
    fn at_storage(&mut self, unit: u64, storage: u64) -> bool {
        // IsAtStorage: within the storage's inner radius squared times sqrt 2 (DistanceSquaredTo: y first)
        read_unit_for(self.owner, storage, |world, s| {
            let c = s.complex_unit_in(world).expect("a storage's complex unit");
            let (a, b) = (
                c.location_in(world),
                crate::world::UnitView::from_world_handle(world, unit).expect("a unit handle").location_in(world),
            );
            let dy = a[1] - b[1];
            let dx = a[0] - b[0];
            let range = inner_sphere(world, s);
            dx * dx + dy * dy <= range * range * std::f32::consts::SQRT_2
        })
    }
    fn line_to_unit_blocked(&mut self, unit: u64, target: u64) -> bool {
        #[cfg(not(test))]
        {
            super::uu_line::line_blocked_for(self.owner, unit, target)
        }
        #[cfg(test)]
        {
            let _ = (unit, target);
            false
        }
    }
    fn accessible(&mut self, unit: u64, resource: u64) -> bool {
        // EEGatherAccessible (gather_spot.rs; the goal host's case once)
        #[cfg(not(test))]
        return crate::units::gather_spot::game_accessible(self.owner, unit, resource);
        #[cfg(test)]
        {
            let _ = (unit, resource);
            false
        }
    }
    fn path_length(&mut self, unit: u64, tile: (i32, i32)) -> f32 {
        crate::units::uu_direct::path_length_to(self.owner, unit, [tile.0, tile.1], 0x10, false)
    }
    fn gather_work(&mut self, unit: u64, resource: u64) {
        crate::units::world::gather_work(self, unit, resource);
    }
    fn naval_search(&mut self, unit: u64, resource: u64) -> (i64, u64) {
        crate::units::world::naval_search(self, unit, resource)
    }
    fn reset_active_path(&mut self, unit: u64, finished: Option<u64>) {
        use crate::units::dop_records::RecordUpdate;
        crate::units::gather::ResetPath(finished).commit_in(self.owner, unit);
    }
}

/// Goal bodies shared by unit and combat kinds. Kind identifiers remain
/// part of saved games. These requests never cross the file boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GoalAction {
    Destroy,
    /// `b`: the base goal's `GetB1C()`; the new goal's handle
    Clone,
    Dump,
    Checksum,
    DebugLine,
    DebugText,
    /// `io.f`: the location
    Location,
    /// `a`: the unit; `io.f`: the destination (the unit's active group told)
    Destination,
    StartAction,
    SetOwner,
    Step,
    Load,
    /// `a`, `b`: the save's major and minor version
    Save,
    Repair,
    Start,
    /// `a`: the unit, `b`: the event; 0 or 1
    Evaluate,
    /// `a`: the old complex unit, `b`: the new one, `io.i[0]` the unit whose goal it is
    ReplaceUnit,
    /// `GetMaxPathAttempts` (the base goal's 3 but for the unload's 9)
    MaxPathAttempts,
    /// `a`: the unit; `Suits` (true but for the unload)
    Suits,
    /// `a`: the new path attempt count (`SetPathAttempts`, after the base goal's; nothing more for these kinds)
    SetPathAttempts,
    /// `a`: the unit; `AddCreatedUnit` and `Abandon` (the base goal's do nothing)
    AddCreatedUnit,
    Abandon,
    /// a patrol: `a` the group (0: a new empty one), `b` the point
    NewPatrol,
    PatrolTarget,
    PatrolGroup,
    PatrolSetGroup,
    PatrolNewEmpty,
    /// a cast: `a` the source, `b` the target, `io.i` the tile x, y and the technology
    NewCalamity,
    /// `io.f`: where the calamity goes
    CalamityTargetLocation,
    /// the load's empty cast
    CalamityNewEmpty,
    NewExplore,
    /// `io.i`: the tile x, y (out; in for the set)
    ExploreTile,
    ExploreSetTile,
    /// an unload: `a` the transport, `io.i` the tile
    NewUnload,
    UnloadNewEmpty,
    UnloadSetTransport,
    UnloadCanUnload,
    /// the transport (the result), `io.i` the unload tile
    UnloadFields,
    /// `io.i`: a new unload tile, the unload tiles found for it
    UnloadSetDestination,
    /// the transport dropped without its release
    UnloadForgetTransport,
    /// a load goal of the kind: `a` the container, `io.list` the units (already sorted by id, no duplicates)
    NewLoad,
    LoadNewEmpty,
    /// `a`: a unit to load (referenced, unless listed)
    LoadAddUnit,
    /// `a`: the index; the unit
    LoadUnitAt,
    /// the container (the result), `io.i`: the container and unit tiles, the garrison's valid flag, the unit count
    LoadFields,

    /// `a`: the unit; `Work` (the base goal's does nothing)
    Work,
    /// `a`: the unit; `PathTaken` (the base goal's does nothing)
    PathTaken,
    /// a build/repair goal: `a` the player, `b` the building
    NewBuild,
    BuildNewEmpty,
    /// the building (the result), `io.i`: its type, technology, tech tree node and class
    BuildFields,
    /// `IsBuildSiteTaken`
    BuildSiteTaken,
    /// a gather goal: `a` the resource, `b` the storage
    NewGather,
    GatherNewEmpty,
    /// the resource (the result), `io.i`: the storage, the gathering and waiting flags; `io.f` the destination
    GatherFields,
    /// `a`: the new resource, storage (`SetResource`, `SetStorage`)
    GatherSetResource,
    GatherSetStorage,
    /// `a`: the unit; `FindGatherSpot`
    GatherFindSpot,
    /// a location goal: `io.f` the location and yaw, `io.i` the forced-move, facing, auto-waypoint flags and the group
    /// path state (no group movement)
    NewLocation,
    /// `a`: the unit; `FaceYaw` (0 or 1)
    FaceYaw,
    /// `a`: the unit; `FindUnfinishedFarm` (any kind; world.rs): the settlement or 0
    UnfinishedFarm,

    /// a new attack on the ground at `io.f`
    NewGround,
    /// Attack target `b` with unit `a`.
    NewAttack {
        convert: bool,
    },
    /// Allocate an empty attack record for a saved game.
    AttackNewEmpty,
    /// `SetTarget(a)`, `RetargetGatePart`, `UpdateTargetTile`
    SetTarget,
    RetargetGate,
    UpdateTile,
    /// Heal unit `a`.
    NewHeal,
    /// Allocate an empty heal record for a saved game.
    HealNewEmpty,
}
/// `kGoalUnloadTransport`, `kGoalPatrol`, `kGoalExplore`, `kGoalCastCalamity`
pub const GOAL_UNLOAD_TRANSPORT: u8 = 8;
pub const GOAL_PATROL: u8 = 9;
pub const GOAL_EXPLORE: u8 = 10;
pub const GOAL_CAST_CALAMITY: u8 = 11;

/// One body of a Rust goal: `op` (`GoalAction`) on the goal object `goal` of kind `kind` (`a`, `b`, `io` as
/// the operation takes them); its result (a handle, a status, a checksum or a flag; 0 otherwise).
///
/// Safe internal dispatch for all Rust goal kinds (units + combat).
pub(super) fn run_goal_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    dispatch: (GoalAction, u8),
    goal: u64,
    targets: (u64, u64),
    io: &mut EeUnitsGoalIo,
    host: &EeUnitsGoalHost,
) -> i64 {
    let h = OpHost::with_owner(host, owner);
    let (op, kind) = dispatch;
    if matches!(op, GoalAction::Save | GoalAction::Load) && kind != GOAL_HEAL_UNIT {
        let base = goal_obj::GoalOrder::read_for(owner, goal).base.map(GoalBase::from).unwrap_or_default();
        return run_record_in(h, dispatch, goal, targets, io, base);
    }
    run_kind_in(h, dispatch, goal, targets, io)
}

/// Only the base is captured before the stream callbacks. The kind-specific
/// body resolves its own live state after the final base field has transferred.
pub(super) fn run_record_in(
    mut h: OpHost<'_>,
    dispatch: (GoalAction, u8),
    goal: u64,
    targets: (u64, u64),
    io: &mut EeUnitsGoalIo,
    base: GoalBase,
) -> i64 {
    let owner = h.owner;
    let version = (targets.0 as u32, targets.1 as u32);
    if dispatch.0 == GoalAction::Save {
        let result = base_save(&mut h, version.0, version.1, &base);
        if result != 0 {
            return i64::from(result);
        }
    } else {
        let mut fields = base;
        let result = base_load(&mut h, version.0, version.1, &mut fields);
        let restored = GoalUpdate::Restore(fields).apply_for(owner, goal);
        let GoalEffect::Restored(start) = restored else { unreachable!("base field restoration returns the body") };
        if result != 0 {
            return i64::from(result);
        }
        match (dispatch.1, start) {
            (GOAL_EXPLORE, BodySnapshot::Explore(search)) => {
                return i64::from(crate::units::explore::load_state(search, goal, &mut h));
            }
            (GOAL_UNLOAD_TRANSPORT, BodySnapshot::Unload(u)) => {
                return u.run_in(owner, GoalAction::Load, goal, targets, io, &mut h)
            }
            (GOAL_BUILD_REPAIR, BodySnapshot::Build(b)) => {
                return i64::from(crate::units::build::load_state(b, goal, version, &mut h))
            }
            (GOAL_CAST_CALAMITY, BodySnapshot::Calamity(c)) => {
                return i64::from(crate::units::calamity::load_state(c, goal, &mut h))
            }
            (GOAL_GATHER, BodySnapshot::Gather(g)) => {
                return i64::from(crate::units::gather::load_state(g, goal, &mut h))
            }
            (GOAL_LOCATION, BodySnapshot::Location(l)) => {
                return i64::from(crate::units::location::load_state(l, goal, version, &mut h))
            }
            _ => {}
        }
    }
    run_kind_in(h, dispatch, goal, targets, io)
}

fn run_kind_in(
    mut h: OpHost<'_>,
    dispatch: (GoalAction, u8),
    goal: u64,
    targets: (u64, u64),
    io: &mut EeUnitsGoalIo,
) -> i64 {
    let (op, kind) = dispatch;
    let (a, b) = targets;
    let owner = h.owner;
    if op == GoalAction::UnfinishedFarm {
        return crate::units::world::unfinished_farm(&mut h, a) as i64;
    }
    if !matches!(
        kind,
        GOAL_LOCATION
            | GOAL_PATROL
            | GOAL_CAST_CALAMITY
            | GOAL_EXPLORE
            | GOAL_UNLOAD_TRANSPORT
            | GOAL_LOAD_TRANSPORT
            | GOAL_LOAD_GARRISON
            | GOAL_BUILD_REPAIR
            | GOAL_GATHER
    ) {
        return crate::combat::goal_dispatch::run_combat_goal(owner, (op, kind), goal, (a, b), io, h.host);
    }
    // the base goal's answers for the classes that keep them
    if kind != GOAL_UNLOAD_TRANSPORT
        && kind != GOAL_LOAD_TRANSPORT
        && kind != GOAL_LOAD_GARRISON
        && kind != GOAL_BUILD_REPAIR
        && kind != GOAL_GATHER
    {
        match op {
            GoalAction::MaxPathAttempts => return 3,
            GoalAction::Suits => return 1,
            _ => {}
        }
    }
    match kind {
        GOAL_LOCATION => crate::units::location::body(op, goal, a, b, io, &mut h),
        GOAL_PATROL => crate::units::patrol::body(op, goal, a, b, io, &mut h),
        GOAL_CAST_CALAMITY => crate::units::calamity::body(op, goal, a, b, io, &mut h),
        GOAL_EXPLORE => crate::units::explore::body(op, goal, a, b, io, &mut h),
        GOAL_UNLOAD_TRANSPORT => crate::units::unload::body_in(owner, op, goal, (a, b), io, &mut h),
        GOAL_LOAD_TRANSPORT | GOAL_LOAD_GARRISON => crate::units::load::body(op, kind, goal, a, b, io, &mut h),
        GOAL_BUILD_REPAIR => crate::units::build::body(op, goal, a, b, io, &mut h),
        GOAL_GATHER => crate::units::gather::body(op, goal, a, b, io, &mut h),
        _ => 0,
    }
}

/// `%08lx` of an `unsigned long`
pub fn hex8(value: u32) -> String {
    format!("{value:08x}")
}

impl crate::units::gather_world::GatherWorldHost for OpHost<'_> {
    fn start_only(&mut self, unit: u64, action: i64) {
        self.begin_action(unit, action);
    }
    fn choose_farm(&mut self, search: super::gather_world::FarmChoice) -> Option<u64> {
        use super::goal_obj::GoalMutation;
        let (target, notes) = search.commit_for(self.owner);
        notes.publish();
        target
    }
    #[allow(clippy::too_many_arguments)]
    fn resource_of_kind(
        &mut self,
        unit: u64,
        center: u64,
        resource: u64,
        range: i32,
        kind: i32,
        taken: &[u64],
        farms: bool,
    ) -> u64 {
        #[cfg(not(test))]
        {
            let (class, category) = super::rec::with_unit_and_class_in(self.owner, unit, |_, _, c| {
                c.map(|c| (c.as_handle(), c.fields.mCategory))
            })
            .flatten()
            .unwrap_or_default();
            ResourceSearch { class, category, unit, resource, kind: kind as u32, taken, farms }
                .around(self.owner, center, range)
        }
        #[cfg(test)]
        {
            let _ = (unit, center, resource, range, kind, taken, farms);
            0
        }
    }
    fn mine_full(&mut self, player: u64, resource: u64) -> bool {
        super::step::UnitStep::for_owner(self.owner, resource, |step| step.mine_full(player))
    }
    fn gather_owner(&mut self, unit: u64) -> (u64, std::sync::Arc<ee_base::random::RandomStream>) {
        read_unit_for(self.owner, unit, |world, u| {
            (u.player_in(world).map_or(0, |p| p.handle()), world.shared.random.clone())
        })
    }
    fn shuffle_units(&mut self, units: &mut [u64], random: &ee_base::random::RandomStream) {
        crate::units::uu_direct::ai_random_shuffle(units, |lo, hi| random.generate_int(lo, hi));
    }
    fn squared_distance_to_unit(&mut self, complex: u64, other: u64) -> f32 {
        crate::units::unit_geom::distance_squared_to_unit_of_for(self.owner, complex, other)
    }
    fn resource_spots(&mut self, resource: u64) -> Vec<(i32, i32)> {
        crate::units::uu_direct::resource_spots(self.owner, resource).into_iter().map(|t| (t[0], t[1])).collect()
    }
    fn place_on_tile(&mut self, unit: u64, class: u64, x: i32, y: i32) -> bool {
        crate::units::uu_direct::place_on_tile(self.owner, unit, class, [x, y])
    }
}

#[cfg(test)]
mod work_site_tests {
    use super::*;

    #[test]
    fn shift_queue_skips_current_and_automatic_waypoints_but_facing_counts_every_slot() {
        use crate::units::location::{EeUnitsLocationGoal, LocationHost};
        let mut world = crate::World::new();
        let current = world.goals_mut().alloc(GOAL_BUILD_REPAIR, false, 0).to_raw();
        let another = world.goals_mut().alloc(GOAL_BUILD_REPAIR, false, 0).to_raw();
        let auto = world.goals_mut().alloc(GOAL_LOCATION, false, 0).to_raw();
        let ordinary = world.goals_mut().alloc(GOAL_LOCATION, false, 0).to_raw();
        for (id, auto_waypoint) in [(auto, true), (ordinary, false)] {
            world.goals_mut().set_kind_state(
                id,
                crate::world::GoalKind::Location(EeUnitsLocationGoal { auto_waypoint, ..Default::default() }),
            );
        }
        let mut cases = Vec::new();
        for (queue, other) in [
            (vec![], false),
            (vec![current], false),
            (vec![auto, current], false),
            (vec![current, ordinary], true),
            (vec![current, auto, another], true),
        ] {
            let mut unit = Box::new(crate::world::Unit::new(true));
            goals::grow_unit_goal_queues(&mut unit, 1);
            unit.owned_goal_queue_mut(0).unwrap().goals.clone_from(&queue);
            let (_, handle) = world.units_mut().insert(unit, true);
            cases.push((handle, queue, other));
        }
        let session = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        let table = EeUnitsGoalHost::default();
        let mut host = OpHost::with_owner(&table, &session);
        for (handle, queue, expected) in cases {
            assert_eq!(host.goal_queue_len(handle), queue.len() as i64);
            assert_eq!(host.other_goal_queued(handle, current), expected);
            assert_eq!(
                crate::units::rec::with_unit_in(&session, handle, |u| u.owned_goal_queue(0).unwrap().goals.clone()),
                Some(queue)
            );
        }
    }

    #[test]
    fn replacement_reads_only_the_front_of_the_requested_queue() {
        let mut world = crate::World::new();
        let another = world.goals_mut().alloc(GOAL_BUILD_REPAIR, false, 0).to_raw();
        let garrison = world.goals_mut().alloc(GOAL_LOAD_GARRISON, false, 0).to_raw();
        let mut cases = Vec::new();
        for (queue, kind) in [
            (vec![], -1),
            (vec![0, garrison], -1),
            (vec![garrison, another], i64::from(GOAL_LOAD_GARRISON)),
            (vec![another, garrison], i64::from(GOAL_BUILD_REPAIR)),
        ] {
            let mut unit = Box::new(crate::world::Unit::new(true));
            goals::grow_unit_goal_queues(&mut unit, 2);
            unit.owned_goal_queue_mut(0).unwrap().goals.push(another);
            unit.owned_goal_queue_mut(1).unwrap().goals.clone_from(&queue);
            let (_, handle) = world.units_mut().insert(unit, true);
            cases.push((handle, queue, kind));
        }
        let session = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        let table = EeUnitsGoalHost::default();
        let mut host = OpHost::with_owner(&table, &session);
        use super::super::load::Replacement;
        let (old, new) = (cases[0].0, cases[1].0);
        assert_eq!(host.replacement(old, new, Some(0)), Replacement::SamePlayer);
        for (handle, queue, kind) in cases {
            let expected = if kind == i64::from(GOAL_LOAD_GARRISON) {
                Replacement::ClearGarrison
            } else {
                Replacement::SamePlayer
            };
            assert_eq!(host.replacement(old, new, Some(handle)), expected);
            assert_eq!(host.replacement(old, new, None), Replacement::SamePlayer);
            assert_eq!(
                crate::units::rec::with_unit_in(&session, handle, |u| u.owned_goal_queue(1).unwrap().goals.clone()),
                Some(queue)
            );
        }
    }

    #[test]
    fn goal_updates_preserve_signed_timer_values_and_builder_overflow() {
        use crate::units::{build::BuilderChange, location::LocationHost};
        let mut world = crate::World::new();
        let mut u = Box::new(crate::world::Unit::new(true));
        u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        u.complex.mNumBuilders = i32::MAX;
        let (key, unit) = world.units_mut().insert(u, false);
        let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        let table = EeUnitsGoalHost::default();
        let mut host = OpHost::with_owner(&table, &owner);
        host.count_builder(unit, BuilderChange::Join);
        host.set_target_search_timer(unit, -1);
        host.owner.inspect(|w| {
            let c = &w.units().get(key).unwrap().complex;
            assert_eq!(c.mNumBuilders, i32::MIN);
            assert_eq!(c.mTargetSearchTimer, -1);
        });
    }

    #[test]
    fn completion_resets_production_but_keeps_a_replacement_order() {
        use crate::units::build::BuilderChange;
        let mut world = crate::World::new();
        let original = world.goals_mut().alloc(GOAL_BUILD_REPAIR, false, 0);
        let replacement = world.goals_mut().alloc(GOAL_LOCATION, false, 0);
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.complex.mGoalState = Some(replacement);
        unit.complex.mProductionTime = 50;
        unit.complex.mNumBuilders = 0;
        let (key, handle) = world.units_mut().insert(unit, false);
        let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        let table = EeUnitsGoalHost::default();
        let mut host = OpHost::with_owner(&table, &owner);
        assert!(!host.finish_production(handle, original.to_raw()));
        host.count_builder(handle, BuilderChange::Leave);
        host.count_builder(handle, BuilderChange::Join);
        host.owner.inspect(|world| {
            let c = &world.units().get(key).unwrap().complex;
            assert_eq!(c.mProductionTime, 0);
            assert_eq!(c.mGoalState, Some(replacement));
            assert_eq!(c.mNumBuilders, 1);
        });
        assert!(host.finish_production(handle, replacement.to_raw()));
    }

    #[test]
    fn live_goals_distinguish_held_units_and_screen_missing_map_data() {
        let mut world = crate::World::new();
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        let (key, handle) = world.units_mut().insert(unit, false);
        let before = world.units().holders(key).unwrap();
        world.unit_ids.register(9, handle as usize);
        assert!(world.unit_ids.unregister(9, handle as usize));
        let session = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        let table = EeUnitsGoalHost::default();
        let mut host = OpHost::with_owner(&table, &session);
        use crate::units::ffi::UnitLookup;
        assert_eq!(host.retain_saved_unit(9, UnitLookup::Live), 0);
        assert_eq!(host.owner.inspect(|w| w.units().holders(key)), Some(before));
        assert_eq!(host.retain_saved_unit(9, UnitLookup::Held), handle);
        assert_eq!(host.owner.inspect(|w| w.units().holders(key)), Some(before + 1));
        assert_eq!(host.owner.inspect(|w| super::super::explore::area_bounds(w, handle)), None);
        assert!(host.tile_screen(handle, (3, 4), false));
        assert!(matches!(
            host.fallback(handle, &mut Default::default()),
            super::super::explore::Fallback::OffMap { .. }
        ));
    }

    #[test]
    fn missing_cast_class_stops_the_caster_without_spending_power() {
        let mut world = crate::World::new();
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.complex.mPower = 9;
        let (key, handle) = world.units_mut().insert(unit, false);
        super::super::step::UnitStep::for_tick(&mut world, handle).cast_after_animation(super::super::calamity::EMPTY);
        let caster = &world.units().get(key).unwrap().complex;
        assert_eq!((caster.mCurrentPhysicsAction, caster.mPower), (6, 9));
    }

    #[test]
    fn casts_use_the_paying_units_player_and_only_read_a_unit_target_for_unit_casts() {
        use crate::tech::calamity_record::{CastOrder, CastTarget};
        let mut world = crate::World::new();
        let owner = crate::ids::PlayerId::new(1).unwrap();
        let mut payer = Box::new(crate::world::Player::new());
        payer.rts.mPlayerID = 3;
        world.set_player(owner, payer);
        let mut paying_unit = Box::new(crate::world::Unit::new(true));
        paying_unit.rts.mPlayer = Some(owner);
        let (_, unit) = world.units_mut().insert(paying_unit, false);
        let mut victim = Box::new(crate::world::Unit::new(true));
        victim.rts.mUnitID = 0x206;
        let (_, target) = world.units_mut().insert(victim, false);
        let cast = |kind, target| {
            PendingCast { class: 17, caster: 0x104, payer: unit, target: CastAim::from_goal(kind, target, (30, -31)) }
                .resolve(&world)
        };
        let expected = CastOrder { class: 17, caster: 0x104, player: 3, target: CastTarget::Unit(0x206) };
        assert_eq!(cast(3, target), expected);
        assert_eq!(cast(2, 0), CastOrder { target: CastTarget::Location(30, -31), ..expected });
        assert_eq!(cast(1, 0), CastOrder { target: CastTarget::Global, ..expected });
        let class = world.unit_classes_mut().insert(crate::ids::ClassId::new(5), crate::world::UnitClass::new());
        assert!(replacement_for(&world, unit, -1).is_none());
        let request = replacement_for(&world, unit, 5).unwrap();
        assert_eq!((request.unit, request.class, request.player), (unit, class, 3));
    }

    #[test]
    fn storage_clears_only_nonempty_ai_groups_then_uses_the_current_order() {
        use crate::units::player_kind::EeUnitsPlayerKindTag;
        use crate::units::player_objects::{ComputerPlayerHandle, SelectedGroupHandle};
        let mut world = crate::World::new();
        let owner = crate::ids::PlayerId::new(1).unwrap();
        let cp_id = crate::ids::PlayerId::new(2).unwrap();
        let group = world.groups_mut().alloc(Default::default());
        let mut cp = Box::new(crate::world::Player::new());
        cp.objects.mActiveGroup = SelectedGroupHandle::from_raw(group.to_raw() as usize);
        let mut player = Box::new(crate::world::Player::new());
        player.kind.mKind = EeUnitsPlayerKindTag::Computer;
        player.objects.mComputerPlayer = ComputerPlayerHandle::from_raw(cp.as_handle() as usize);
        world.set_player(owner, player);
        world.set_player(cp_id, cp);
        let command = Box::new(crate::units::script::Action::new(ACTION_FIND_NEW_STORAGE));
        let mut worker = Box::new(crate::world::Unit::new(true));
        worker.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        worker.rts.mPlayer = Some(owner);
        worker.complex.mCommand = crate::ids::ActionHandle::from_raw(std::ptr::from_ref(command.as_ref()) as usize);
        let (_, unit) = world.units_mut().insert(worker, true);
        let next = |world: &crate::World, command| {
            let u = crate::world::UnitView::from_world_handle(world, unit).unwrap();
            StorageAction::after_release(world, &u, command)
        };
        assert_eq!(next(&world, ACTION_FIND_STORAGE), StorageAction::Search(0, true));
        world.groups_mut().get_mut(group).unwrap().units.push(unit);
        assert_eq!(next(&world, ACTION_FIND_STORAGE), StorageAction::Clear(group.to_raw()));
        assert_eq!(next(&world, 0), StorageAction::Search(0, true));
        world.player_mut(owner).unwrap().kind.mKind = EeUnitsPlayerKindTag::Human;
        assert_eq!(next(&world, ACTION_FIND_NEW_STORAGE), StorageAction::Search(0, true));
    }

    #[test]
    fn waiting_changes_physics_and_only_draws_for_a_new_animation() {
        let mut world = crate::World::new();
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.complex.mAnimation = 8;
        let (key, handle) = world.units_mut().insert(unit, true);
        let session = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        let table = EeUnitsGoalHost::default();
        let mut host = OpHost::with_owner(&table, &session);
        session.0.lock().unwrap().shared.random.set_seed(8000);
        assert_eq!(host.begin_waiting(handle), None);
        {
            let mut world = session.0.try_lock().unwrap();
            assert_eq!(world.shared.random.seed(), 8000);
            assert_eq!(world.units().get(key).unwrap().complex.mCurrentPhysicsAction, 3);
            world.units_mut().get_mut(key).unwrap().complex.mAnimation = 0;
        }
        assert_eq!(host.begin_waiting(handle), Some(8));
        assert_eq!(
            session.0.lock().unwrap().shared.random.seed(),
            ee_base::random::URandom::new(8000).next_in_series()
        );
    }

    #[test]
    fn harvesting_refreshes_the_resource_after_a_hit() {
        use super::super::world::GatheringHost;
        let mut world = crate::World::new();
        let mut worker = Box::new(crate::world::Unit::new(true));
        worker.rts.mObjectKind.mValue = super::super::kinds::EE_OBJECT_COMPLEX_UNIT;
        worker.complex.mAnimation = 11;
        let (_, worker) = world.units_mut().insert(worker, false);
        let mut animal = Box::new(crate::world::Unit::new(false));
        animal.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_UNIT;
        animal.unit.mHitPoints = 4;
        animal.unit.mResourceType = 2;
        let (key, animal) = world.units_mut().insert(animal, false);
        let session = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        let table = EeUnitsGoalHost::default();
        let mut host = OpHost::with_owner(&table, &session);
        let before = host.harvest(worker, animal);
        assert_eq!((before.animation, before.hit_points, before.resource_type), (11, 4, 2));
        host.owner.update(|w| w.units_mut().get_mut(key).unwrap().unit.mHitPoints = 0);
        assert_eq!(host.harvest(worker, animal).hit_points, 0);
    }

    #[test]
    fn carrier_reads_follow_the_first_passenger_and_live_class() {
        use crate::ids::ClassId;
        use crate::world::{Unit, UnitClass};
        let mut world = crate::World::new();
        let ship_id = ClassId::new(1);
        let mut ship = UnitClass::new();
        ship.fields.mCategory = 0x12;
        ship.fields.mUnloadRange = 3.25;
        let ship_class = world.unit_classes_mut().insert(ship_id, ship);
        let citizen_id = ClassId::new(2);
        let mut citizen = UnitClass::new();
        citizen.fields.mCategory = 6;
        world.unit_classes_mut().insert(citizen_id, citizen);
        let mut passenger = Box::new(Unit::new(true));
        passenger.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        passenger.unit.mHitPoints = 0;
        passenger.unit.mUnitClass = Some(citizen_id);
        let (first, passenger) = world.units_mut().insert(passenger, true);
        let mut ship = Box::new(Unit::new(true));
        ship.rts.mObjectKind.mValue = super::super::kinds::EE_OBJECT_COMPLEX_UNIT;
        ship.rts.mTileX = -7;
        ship.rts.mTileY = 31;
        ship.unit.mUnitClass = Some(ship_id);
        ship.unit.mHitPoints = 1;
        ship.complex.mCargo.push(Some(first));
        let (key, unit) = world.units_mut().insert(ship, true);
        world.units_mut().get_mut(first).unwrap().unit.mComplexUnit = Some(key);
        world.unit_ids.register(11, passenger as usize);
        let session = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        let table = EeUnitsGoalHost::default();
        let mut host = OpHost::with_owner(&table, &session);
        assert!(host.carried(unit, passenger, false));
        assert!(host.carried(unit, passenger, true));
        assert!(!host.carried(passenger, unit, false));
        let holders = host.owner.inspect(|w| w.units().holders(key).unwrap());
        let restored = host.restore_carrier(11).unwrap();
        assert_eq!((restored.unit, restored.range), (unit, 3.25));
        assert!(host.restore_carrier(12).is_none());
        assert_eq!(host.owner.inspect(|w| w.units().holders(key)), Some(holders + 1));
        assert_eq!(host.transport_class(unit), Some(ship_class));
        let before = host.carrier(unit);
        assert_eq!((before.unit, before.class, before.first, before.count), (unit, ship_class, passenger, 1));
        assert_eq!(
            (before.range, before.kind, before.teleporter),
            (3.25, super::super::unload::TRANSPORT_CLASS, false)
        );
        assert_eq!(host.departure(unit), Departure::Recalculate);
        let mut tiles = [(0, 0); 2];
        host.rendezvous_tiles(unit, &[passenger], true, &mut tiles);
        assert_eq!(tiles, [(-7, 31); 2]);
        host.owner.update(|world| {
            let ship = world.units_mut().get_mut(key).unwrap();
            ship.complex.mCargo.clear();
            ship.unit.mUnitClass = Some(citizen_id);
        });
        assert!(!host.carried(unit, passenger, false));
        assert_eq!(host.transport_class(unit), None);
        assert_eq!(host.departure(unit), Departure::Empty);
        let after = host.carrier(unit);
        assert_eq!((after.count, after.first, after.kind), (0, 0, 0));
    }

    #[test]
    fn load_class_follows_the_units_current_class() {
        let mut world = crate::World::new();
        let id = crate::ids::ClassId::new(0);
        let mut class = crate::world::UnitClass::new();
        class.fields.mTransportCapacity = 15;
        class.fields.mLoadRange = 3.5;
        world.unit_classes_mut().insert(id, class);
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.unit.mUnitClass = Some(id);
        let (key, handle) = world.units_mut().insert(unit, true);
        let session = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        let table = EeUnitsGoalHost::default();
        let mut host = OpHost::with_owner(&table, &session);
        assert_eq!(host.load_class(0), LoadClass::default());
        let initial = host.load_class(handle);
        assert_eq!((initial.transport_capacity, initial.load_range), (15, 3.5));
        host.owner.update(|world| world.units_mut().get_mut(key).unwrap().unit.mUnitClass = None);
        assert_eq!(host.load_class(handle), LoadClass::default());
    }

    #[test]
    fn site_uses_the_first_part_and_only_owned_players_report_human() {
        let mut world = crate::World::new();
        let owner = crate::ids::PlayerId::new(1).unwrap();
        let mut human = Box::new(crate::world::Player::new());
        human.kind.mKind = crate::units::player_kind::EeUnitsPlayerKindTag::Human;
        world.stage_player(owner, human.as_handle() as usize);
        let (first, first_handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let (second, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        for id in [first, second] {
            world.units_mut().get_mut(id).unwrap().rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        }
        let target = world.units_mut().get_mut(second).unwrap();
        target.rts.mPlayer = Some(owner);
        target.unit.mComplexUnit = Some(second);
        target.complex.mPreviousPart = Some(first);
        let view = crate::world::UnitView::from_world_handle(&world, handle).unwrap();
        assert_eq!(work_site_in(&world, &view).outer, first_handle);
        assert!(!build_unit_in(&world, &view, false).human);
        world.set_player(owner, human);
        let view = crate::world::UnitView::from_world_handle(&world, handle).unwrap();
        assert!(build_unit_in(&world, &view, false).human);
        assert!(!build_unit_in(&world, &view, true).human);
    }
}

#[cfg(test)]
mod archive_tests {
    use super::*;
    use crate::units::location::EeUnitsLocationGoal;
    use crate::world::{goal::Goals, GoalKind};

    #[test]
    fn body_load_starts_from_the_live_state_after_base_field_callbacks() {
        let mut arena = Goals::new();
        let id = arena.alloc(GOAL_LOCATION, true, 0);
        let handle = id.to_raw();
        arena.set_kind_state(handle, GoalKind::Location(EeUnitsLocationGoal::default()));
        let base = GoalBase { action: 14, id: 77, ..Default::default() };
        // A stream callback can update the live goal between the initial
        // dispatch and the last base field. Older versions omit some fields.
        let updated = EeUnitsLocationGoal { forced_move: true, location: [9., -7., 3.], ..Default::default() };
        arena.set_kind_state(handle, GoalKind::Location(updated));
        let start = GoalUpdate::Restore(base).apply_in(&mut arena, handle);
        assert!(matches!(start,GoalEffect::Restored(BodySnapshot::Location(location)) if location==updated));
        let record = arena.get(id).unwrap();
        assert!(record.is_active);
        assert_eq!(record.id, 77);
        arena.remove(id);
        let replacement = arena.alloc(GOAL_LOCATION, false, 0);
        let current_id = arena.get(replacement).unwrap().id;
        assert!(matches!(
            GoalUpdate::Restore(base).apply_in(&mut arena, handle),
            GoalEffect::Restored(BodySnapshot::Other)
        ));
        assert_eq!(arena.get(replacement).unwrap().id, current_id);
    }
}
