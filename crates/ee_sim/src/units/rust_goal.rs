//! Goal behavior shared by movement, gathering, building and combat.
//! Goals run in their owning arena. Presentation requests are published as world outputs.

// `c_long` and `c_ulong` are 32 bits on Windows and 64 elsewhere: the views' casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::ids::{GoalId, PatrolGroupId, PlayerHandle, UnitClassHandle, UnitHandle};
use crate::units::uc_body::UnitEdit;
use crate::units::{
    goal_obj::{self, GoalFile},
    goals,
};

use crate::units::build::{BuildHost, WorkSite, GOAL_BUILD_REPAIR};
use crate::units::calamity::{CalamityHost, CastClass};
use crate::units::explore::ExploreHost;
use crate::units::gather::{GatherHost, GatherUnit, GOAL_GATHER};
use crate::units::load::{LoadClass, LoadHost, LoadUnit, GOAL_LOAD_GARRISON, GOAL_LOAD_TRANSPORT};
use crate::units::location::GOAL_LOCATION;
use crate::units::patrol::PatrolHost;
use crate::units::unload::{Carrier, Departure, UnloadHost, UNIT_TYPE_TELEPORTER};

/// What a unit or group field of a goal holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held<T = UnitHandle> {
    None,
    /// a live object (referenced)
    Object(T),
    /// a saved id read by `Load`, resolved by `RepairPointers`
    Saved(u32),
}

impl<T> Held<T> {
    /// the live object, 0 otherwise
    pub fn object(self) -> Option<T> {
        match self {
            Held::Object(o) => Some(o),
            _ => None,
        }
    }

    /// a live object or none
    pub fn of(object: Option<T>) -> Self {
        object.map_or(Held::None, Held::Object)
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

/// Changes to a goal that share the unit's destination reservation.
/// All tile selection and nearby-target callbacks have finished by this point.
pub(super) enum Destination {
    GroupOnly,
    Build { goal: GoalId, state: super::build::Build },
    Gather(GoalId),
    Load(GoalId),
    Explore { goal: GoalId, state: super::explore::Explore, target: Option<UnitHandle> },
}

impl Destination {
    pub(super) fn reserve(
        self,
        host: &mut dyn GoalHost,
        unit: UnitHandle,
        point: [f32; 3],
        sim_world: &mut crate::World,
    ) {
        GoalPhase::Reserve(self, point).run(host.world_owner(), unit, sim_world);
        #[cfg(test)]
        host.tell_group(unit, point);
    }

    fn apply(self, mut step: super::step::UnitStep<'_>, point: [f32; 3]) {
        let (goal, edit) = match self {
            Self::GroupOnly => {
                step.reserve_destination(point);
                return;
            }
            Self::Build { goal, state } => (goal, GoalUpdate::Build(state)),
            Self::Gather(goal) => (goal, GoalUpdate::Gather(super::gather::Edit::Destination(point))),
            Self::Load(goal) => (goal, GoalUpdate::Manifest(super::load::Edit::Destination(point))),
            Self::Explore { goal, state, target } => {
                // Exploration announces its claim before publishing the finished search.
                if let Some(target) = target {
                    step.notice_foreign(target.raw_u64());
                }
                let world = step.reserve_destination(point);
                GoalUpdate::Explore { state, reset_attempts: true }.apply_in(world.goals_mut(), goal);
                return;
            }
        };
        edit.apply_in(step.world.goals_mut(), goal);
        step.reserve_destination(point);
    }
}

/// The continuation of a unit's goal after animation, target selection,
/// depletion or boarding. Only the calls below can interrupt a phase.
enum GoalPhase {
    Reserve(Destination, [f32; 3]),
    Explore(GoalId, super::explore::Explore),
    Cast(Option<super::calamity::Cast>),
    Gather(Option<UnitHandle>, super::world::GatherStep),
    #[cfg(not(test))]
    Sound(i64),
}

enum GoalPause {
    #[cfg(not(test))]
    Search {
        goal: GoalId,
        state: super::explore::Explore,
        search: Box<super::uu_search::game::PreparedSearch>,
    },
    Cast(crate::tech::calamity_record::CastAdmission),
    Gather(Option<UnitHandle>, super::world::GatherCall),
}

impl GoalPhase {
    fn advance(self, world: &mut crate::World, unit: UnitHandle) -> Option<GoalPause> {
        use super::step::UnitStep;
        match self {
            Self::Reserve(destination, point) => destination.apply(UnitStep::for_tick(world, unit), point),
            Self::Explore(goal, state) => {
                // With no search candidates, commit the destination now.
                #[cfg(not(test))]
                if let Some(search) = super::uu_body::game::Search::Explore.prepare(UnitStep::for_tick(world, unit)) {
                    return Some(GoalPause::Search { goal, state, search: Box::new(search) });
                }
                return Self::claim(goal, state, None).advance(world, unit);
            }
            Self::Cast(Some(order)) => {
                return UnitStep::for_tick(world, unit).cast_after_animation(order).map(GoalPause::Cast)
            }
            Self::Cast(None) => {
                UnitStep::for_tick(world, unit).drop_path();
            }
            Self::Gather(resource, phase) => {
                return phase
                    .advance(UnitStep::for_tick(world, unit), resource)
                    .map(|call| GoalPause::Gather(resource, call))
            }
            #[cfg(not(test))]
            Self::Sound(sound) => super::goal_view::play_unit_sound(world, unit, sound),
        }
        None
    }

    fn claim(goal: GoalId, state: super::explore::Explore, target: Option<UnitHandle>) -> Self {
        let (x, y) = state.tile();
        Self::Reserve(Destination::Explore { goal, state, target }, [x as f32 + 0.5, y as f32 + 0.5, 0.0])
    }

    fn run(mut self, owner: &dyn crate::world::game_hooks::GameWorld, unit: UnitHandle, sim_world: &mut crate::World) {
        use super::world::{GatherCall, GatherStep};
        loop {
            let Some(call) = owner.update_in(sim_world, |world| self.advance(world, unit)) else { return };
            self = match call {
                #[cfg(not(test))]
                GoalPause::Search { goal, state, search } => {
                    Self::claim(goal, state, UnitHandle::from_u64(search.run(owner, unit.raw_u64(), sim_world)))
                }
                GoalPause::Cast(cast) => {
                    cast.finish(owner, sim_world);
                    return;
                }
                GoalPause::Gather(resource, call) => Self::Gather(
                    resource,
                    match call {
                        GatherCall::Turn(facing) => {
                            #[cfg(not(test))]
                            {
                                use crate::units::{cu_more, world::Facing};
                                let game = &mut super::cu_body::game::Game::for_owner(owner);
                                match facing {
                                    Facing::Point(target) => {
                                        cu_more::face_point_target(game, Some(unit), target, sim_world)
                                    }
                                    Facing::Square { x, y, size } => {
                                        cu_more::face_toward_square(game, Some(unit), x, y, size, sim_world)
                                    }
                                }
                            }
                            #[cfg(test)]
                            let _ = facing;
                            GatherStep::Begin
                        }
                        GatherCall::Release(link, last) => {
                            #[cfg(not(test))]
                            last.finish(owner, sim_world);
                            #[cfg(test)]
                            let _ = last;
                            GatherStep::Relink(link)
                        }
                        GatherCall::Tree(tree) => {
                            #[cfg(not(test))]
                            let handle = {
                                use crate::units::uck_dispatch::game::{create_from_slot, create_unit};
                                const TYPE_RES_EAGLE: u16 = ee_data::known::unit::RES_EAGLE as u16;
                                create_from_slot(
                                    owner,
                                    crate::ids::ClassId::new(TYPE_RES_EAGLE),
                                    tree.tile,
                                    0,
                                    sim_world,
                                )
                                .unwrap_or_else(|| create_unit(owner, None, 0, tree.tile, 0, false, sim_world))
                                    as u64
                            };
                            #[cfg(test)]
                            let handle = 0;
                            GatherStep::Created(tree, handle)
                        }
                    },
                ),
            };
        }
    }
}

/// The host calls every goal class makes (the FFI adapter; the tests' mocks).
pub trait GoalHost {
    /// Session that owns all reads, mutations, and callbacks for this goal.
    fn world_owner(&self) -> &dyn crate::world::game_hooks::GameWorld;
    /// Unit holder changes only. Patrol groups have their own lifetime.
    fn reference(&mut self, unit: UnitHandle, sim_world: &mut crate::World);
    fn dereference(&mut self, unit: UnitHandle, sim_world: &mut crate::World);
    /// a unit's `mUnitID`, `mTileX`/`mTileY`, `mIsValid`, its command's type (0: none)
    fn unit_id(&mut self, unit: UnitHandle, sim_world: &crate::World) -> u32;
    fn unit_tile(&mut self, unit: UnitHandle, sim_world: &crate::World) -> (i64, i64);
    fn unit_valid(&mut self, unit: UnitHandle, sim_world: &crate::World) -> bool;
    fn unit_command(&mut self, unit: UnitHandle, sim_world: &crate::World) -> i64;
    /// the goal's `SetPathAttempts(0)`; the unit's `StartAction(a)` and its class's `ActionChanged`
    fn reset_path_attempts(&mut self, goal: GoalId, sim_world: &mut crate::World);
    fn start_action(&mut self, unit: UnitHandle, action: i64, sim_world: &mut crate::World);
    /// a unit's `GetPosition`; the map's `GetTileLocation(x, y)`
    fn unit_position(&mut self, unit: UnitHandle, sim_world: &crate::World) -> [f32; 3];
    fn tile_location(&mut self, x: i64, y: i64, sim_world: &crate::World) -> [f32; 3];
    /// Test recorder for destination announcements.
    #[cfg(test)]
    fn tell_group(&mut self, _unit: UnitHandle, _point: [f32; 3]) {}
    // Test hosts observe physics changes in their own event log.
    #[cfg(test)]
    fn set_physics_action(&mut self, _unit: UnitHandle, _action: i64) {}
    fn set_animation(&mut self, unit: UnitHandle, animation: i64, sim_world: &mut crate::World);
    #[cfg(test)]
    fn drop_path(&mut self, _unit: UnitHandle) {
        unreachable!("fixture-only path observer")
    }
    /// a new `EEUGRust` of the kind (`new EEUGRust(kind, arg)`, its state not made yet)
    fn new_goal(&mut self, kind: u8, arg: bool, sim_world: &mut crate::World) -> GoalId;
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
    fn append_class_name(&mut self, unit: UnitHandle, sim_world: &crate::World);
}

/// `kTriggerUnitFacingNotRequired`: the base goal's one trigger
pub const TRIGGER_UNIT_FACING_NOT_REQUIRED: i64 = 9014;

/// `EEUnitGoal::EvaluateCondition`
pub fn base_condition(event: i64) -> bool {
    event == TRIGGER_UNIT_FACING_NOT_REQUIRED
}

/// Shared scalar results from goal requests.
#[derive(Default)]
pub struct EeUnitsGoalIo {
    pub i: [i64; 8],
    pub f: [f32; 8],
    /// The goal made by [`GoalAction::Clone`].
    pub goal: Option<GoalId>,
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

/// The base goal's action, flags, ID, times, number of attempted paths and whether its path's end made it inactive.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GoalBase {
    pub action: u32,
    pub b1c: bool,
    pub id: u32,
    pub b1d: bool,
    pub start_time: u32,
    pub creation_time: u32,
    pub path_attempts: i32,
    pub inactive: bool,
}

/// `kGoalHealUnit`: before save version 0.297 its Save and Load wrote and read no base record (`EEUGHealUnit`'s own)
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
        if result == 0 && crate::save_versions::EESaveHasInactiveGoals(major, minor) {
            result = h.read_bool(&mut f.inactive);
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
    if result == 0 && crate::save_versions::EESaveHasInactiveGoals(major, minor) {
        result = h.write_bool(f.inactive);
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
    Final(super::FinalRelease),
    Destroy(u8),
    Reference(UnitHandle),
    Release(UnitHandle),
    ReleaseAll(Vec<UnitHandle>),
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
    pub(super) fn apply(self, goal: impl Into<Option<GoalId>>, sim_world: &mut crate::World) -> GoalEffect {
        use goal_obj::GoalMutation;
        (goal.into(), self).commit_for(TEST_GOAL_OWNER, sim_world)
    }
    pub(super) fn apply_for(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        goal: impl Into<Option<GoalId>>,
        sim_world: &mut crate::World,
    ) -> GoalEffect {
        use goal_obj::GoalMutation;
        (goal.into(), self).commit_for(owner, sim_world)
    }
    pub(super) fn apply_in(self, goals: &mut crate::world::goal::Goals, goal: impl Into<Option<GoalId>>) -> GoalEffect {
        let goal = goal.into();
        use crate::world::GoalKind;
        match self {
            Self::Detach => return goals.take_kind_state(goal).map_or(GoalEffect::Done, GoalEffect::Detached),
            Self::Delete => return goal_obj::retire_in(goals, goal),
            Self::FreeSlot => {
                goals.remove(goal);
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
                if let Some(g) = goals.get_mut(goal) {
                    g.is_active = active
                }
            }
            Self::Restore(f) => {
                let Some(g) = goals.get_mut(goal) else { return GoalEffect::Restored(BodySnapshot::Other) };
                g.action = f.action;
                g.b1c = f.b1c;
                g.id = f.id;
                g.b1d = f.b1d;
                g.start_time = f.start_time;
                g.creation_time = f.creation_time;
                g.path_attempts = f.path_attempts;
                g.is_active = !f.inactive;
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
            inactive: !g.is_active,
        }
    }
}
/// A unit's fields the build/repair goal reads (the complex unit's own only for
/// a complex unit).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsBuildUnit {
    /// `mComplexUnit`, `mUnitClass`, `mPlayer`; the first of the complex unit's linked parts (`mPreviousPart`
    /// walked), its `mNextPart`
    pub complex: Option<UnitHandle>,
    pub unit_class: Option<UnitClassHandle>,
    pub player: Option<PlayerHandle>,
    pub first: Option<UnitHandle>,
    pub next: Option<UnitHandle>,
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
    unit: UnitHandle,
    f: impl FnOnce(&crate::World, &crate::world::UnitView<'_>) -> R,
    sim_world: &crate::World,
) -> R {
    super::unit_geom::geometry_for(owner, unit, |world, view| Some(f(world, view)), sim_world).expect("a unit handle")
}

/// The utilities still name lists of units by their numbers.
#[cfg(not(test))]
fn raw_units(units: &[UnitHandle]) -> Vec<u64> {
    units.iter().map(|unit| unit.raw_u64()).collect()
}

fn same_player_in(world: &crate::World, u: &crate::world::UnitView, other: Option<UnitHandle>) -> bool {
    let other = crate::world::UnitView::from_world_handle(world, other).expect("a unit handle");
    u.player_in(world).map(|p| p.key()) == other.player_in(world).map(|p| p.key())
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
const UNIT_TYPE_MECH_ZEUS_PROTOTYPE: u64 = ee_data::known::unit::X_MECH_ZEUS_PROTOTYPE as u64;
const UNIT_TYPE_FARM: u64 = ee_data::known::unit::B_FARM as u64;
/// `kUnitCategoryNavalCitizen`
const CATEGORY_NAVAL_CITIZEN: u64 = 0x16;
const UNIT_TYPE_DOCK: u64 = ee_data::known::unit::B_DOCK as u64;
const UNIT_TYPE_NAVY_YARD: u64 = ee_data::known::unit::B_NAVY_YARD as u64;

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

pub(super) fn work_outer_in<'a>(
    world: &'a crate::World,
    target: &crate::world::UnitView<'a>,
) -> Option<crate::world::UnitView<'a>> {
    let complex = target.complex_unit_in(world)?;
    Some(first_part(world, complex.complex_unit_in(world)).unwrap_or(complex))
}

pub(super) fn work_site_in(world: &crate::World, target: &crate::world::UnitView) -> WorkSite {
    let Some(outer) = work_outer_in(world, target) else { return WorkSite::default() };
    let max_hit_points = outer.stats().map_or(0, |stats| stats.upgrade().fields.mMaxHitPoints as i32);
    let can_work = (outer.hit_points() as i32) < max_hit_points && !world.in_cinematic();
    WorkSite { outer: Some(outer.key()), max_hit_points, can_work }
}

pub(super) fn building_technology_in(
    world: &crate::World,
    player: Option<PlayerHandle>,
    class: &crate::world::UnitClass,
) -> i32 {
    let player = world.player_by_handle(player);
    world.unit_classes().at(class.fields.mUnitType as usize).map_or(TECH_NONE, |t| world.technology_of(player, t))
}
pub(super) fn building_node_in(
    world: &crate::World,
    player: Option<PlayerHandle>,
    technology: i32,
) -> Option<crate::ids::TechNodeId> {
    world
        .player_by_handle(player)
        .and_then(|p| p.objects.mTechnologies)
        .and_then(|id| world.tech().tree_get(id, technology))
}

pub(super) fn build_unit_in(world: &crate::World, u: &crate::world::UnitView, basic: bool) -> EeUnitsBuildUnit {
    let mut f = EeUnitsBuildUnit::default();
    let class = u.class_in(world);
    let player = u.player_in(world);
    f.complex = u.complex_key_in(world);
    f.unit_class = class.map(|c| c.handle());
    f.player = player.map(|p| p.key());
    if let Some(c) = class {
        f.unit_type = c.unit_type() as i32;
        f.tile_size = c.tile_size() as i32;
        f.category = c.category() as i32;
        f.table_technology = building_technology_in(world, f.player, c.unit_class());
    }
    let (x, y) = u.tile_xy();
    f.tile_x = x as i32;
    f.tile_y = y as i32;
    if basic {
        return f;
    }
    let complex = u.complex_unit_in(world);
    f.first = first_part(world, complex).map(|v| v.key());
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
        f.next = u.next_part_id().and_then(|id| world.units().key_of(id));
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
const LIGHTHOUSE_AT_ALEXANDRIA: i32 = ee_data::known::unit::W_LIGHTHOUSE_AT_ALEXANDRIA;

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
    fn begin_action(&self, unit: UnitHandle, action: i64, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        super::cu_body::start_action(
            &mut super::cu_body::game::Game::for_owner(self.owner),
            unit.into(),
            action as i32 as i64,
            sim_world,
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
    fn reference(&mut self, unit: UnitHandle, sim_world: &mut crate::World) {
        #[cfg(test)]
        let _ = unit;
        #[cfg(not(test))]
        super::cu_fwd_view::add_unit_ref_in(self.owner, unit.into(), sim_world);
    }
    fn dereference(&mut self, unit: UnitHandle, sim_world: &mut crate::World) {
        #[cfg(test)]
        let _ = unit;
        #[cfg(not(test))]
        super::cu_fwd_view::release_unit_ref_in(self.owner, unit.into(), sim_world);
    }
    fn unit_id(&mut self, unit: UnitHandle, sim_world: &crate::World) -> u32 {
        read_unit_for(self.owner, unit, |_, u| u.id(), sim_world)
    }
    fn unit_tile(&mut self, unit: UnitHandle, sim_world: &crate::World) -> (i64, i64) {
        read_unit_for(self.owner, unit, |_, u| u.tile_xy(), sim_world)
    }
    fn unit_valid(&mut self, unit: UnitHandle, sim_world: &crate::World) -> bool {
        read_unit_for(self.owner, unit, |_, u| u.valid(), sim_world)
    }
    fn unit_command(&mut self, unit: UnitHandle, sim_world: &crate::World) -> i64 {
        read_unit_for(self.owner, unit, |_, u| i64::from(u.command_type()), sim_world)
    }
    fn reset_path_attempts(&mut self, goal: GoalId, sim_world: &mut crate::World) {
        GoalUpdate::Attempts { value: 0, explicit_host: true }.apply_for(self.owner, goal, sim_world);
    }
    fn start_action(&mut self, unit: UnitHandle, action: i64, sim_world: &mut crate::World) {
        self.begin_action(unit, action, sim_world);
        super::world::WorldHost::action_changed(self, unit, sim_world);
    }
    fn unit_position(&mut self, unit: UnitHandle, sim_world: &crate::World) -> [f32; 3] {
        super::unit_geom::position_of_for(self.owner, unit, sim_world)
    }
    fn tile_location(&mut self, x: i64, y: i64, sim_world: &crate::World) -> [f32; 3] {
        super::rec::MapSource::Active(0)
            .read(self.owner, |_, map| map.tile_location(x as i32, y as i32), sim_world)
            .flatten()
            .unwrap_or_default()
    }
    fn set_animation(&mut self, unit: UnitHandle, animation: i64, sim_world: &mut crate::World) {
        crate::units::uu_direct::with_game(self.owner, |g| {
            g.set_animation(unit.raw_u64(), animation as i32, sim_world)
        });
    }
    fn new_goal(&mut self, kind: u8, arg: bool, sim_world: &mut crate::World) -> GoalId {
        goal_obj::goal_new_for(self.owner, kind, arg, sim_world)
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
    fn append_class_name(&mut self, unit: UnitHandle, sim_world: &crate::World) {
        let _ =
            super::rec::with_unit_class_in(self.owner, unit, |_, class| self.host.append(class.name_str()), sim_world);
    }
}

impl PatrolHost for OpHost<'_> {
    fn release_route(&mut self, group: PatrolGroupId, sim_world: &mut crate::World) {
        #[cfg(test)]
        let _ = group;
        #[cfg(not(test))]
        pg::game_dereference(self.owner, group.to_raw(), sim_world);
    }
    fn details(
        &mut self,
        goal: GoalId,
        info: super::patrol::RouteInfo,
        sim_world: &crate::World,
    ) -> (super::patrol::Patrol, super::patrol::RouteDetails) {
        goal_obj::read_goal(self.owner, goal, |record| info.read(record), sim_world)
    }
}

struct PendingCast {
    class: u32,
    caster: u32,
    payer: Option<UnitHandle>,
    target: CastAim,
}

enum CastAim {
    Unit(Option<UnitHandle>),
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
    fn from_goal(mode: i64, handle: Option<UnitHandle>, tile: (i32, i32)) -> Self {
        match mode {
            3 => Self::Unit(handle),
            2 => Self::Location(tile.0, tile.1),
            _ => Self::Global,
        }
    }
}

/// Capture class and original owner together before replacement can transfer ownership.
pub(super) fn replacement_for(
    world: &crate::World,
    unit: UnitHandle,
    index: i32,
) -> Option<super::uu_body::Replacement> {
    let class = world.unit_classes().handle_at(index as usize)?;
    let player = world
        .units()
        .get_by_handle(unit)
        .and_then(|u| u.rts.mPlayer)
        .and_then(|id| world.player_by_handle(world.player_handle(id)))
        .map_or(0, |p| i64::from(p.rts.mPlayerID));
    Some(super::uu_body::Replacement { unit: unit.raw_u64(), class: Some(class), player })
}

const ACTION_FIND_STORAGE: u32 = 4021;
const ACTION_FIND_NEW_STORAGE: u32 = 4007;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum StorageAction {
    Clear(crate::ids::GroupId),
    Search(Option<UnitClassHandle>, bool),
}

/// Which class and order to use at entry to FindStorage. A dispatched
/// class is authoritative. The two goal paths instead resolve the worker
/// under the same borrow as the search.
#[derive(Clone, Copy)]
pub(super) enum StorageRequest {
    Dispatched { class: Option<UnitClassHandle>, any: bool },
    Worker { any: bool },
    Released { command: u32 },
    Cleared,
}

impl StorageRequest {
    pub(super) fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> StorageAction {
        let view = |unit: Option<UnitHandle>| {
            unit.and_then(|unit| crate::world::UnitView::from_world_handle(world, unit)).expect("a unit handle")
        };
        match self {
            Self::Dispatched { class, any } => StorageAction::Search(class, any),
            Self::Worker { any } => StorageAction::Search(super::rec::unit_class_handle_in(world, unit), any),
            Self::Released { command } => {
                let u = view(unit);
                StorageAction::after_release(world, &u, command)
            }
            Self::Cleared => {
                let u = view(unit);
                let (class, renew) = StorageAction::search(world, &u);
                StorageAction::Search(class, renew)
            }
        }
    }
}

impl StorageAction {
    fn after_release(world: &crate::World, u: &crate::world::UnitView, command: u32) -> Self {
        if matches!(command, ACTION_FIND_STORAGE | ACTION_FIND_NEW_STORAGE) && !player_human_in(world, u) {
            if let Some(cp) = u.player_in(world).and_then(|p| world.player_by_handle(p.computer_player_handle())) {
                if let Some(group) =
                    cp.objects.mActiveGroup.filter(|&id| world.groups().get(id).is_some_and(|g| !g.units.is_empty()))
                {
                    return Self::Clear(group);
                }
            }
        }
        let (class, renew) = Self::search(world, u);
        Self::Search(class, renew)
    }

    fn search(world: &crate::World, u: &crate::world::UnitView) -> (Option<UnitClassHandle>, bool) {
        (u.class_in(world).map(|c| c.handle()), u.command_type() == ACTION_FIND_NEW_STORAGE)
    }
}

impl CastClass {
    pub(super) fn read_in(world: &crate::World, unit: UnitHandle, technology: i32) -> Option<Self> {
        let caster = super::tech_cases::Caster::read_in(world, unit.raw_u64(), technology)?;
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
    fn cast_after_animation(
        mut self,
        order: super::calamity::Cast,
    ) -> Option<crate::tech::calamity_record::CastAdmission> {
        UnitEdit::PhysicsAction(6).apply_in(self.world, self.handle);
        self.drop_path();
        let class = CastClass::read_in(self.world, self.handle?, order.technology())?;
        let source = order.source.object();
        let admission = matches!(class.target, 1..=3).then(|| {
            let cast = PendingCast {
                class: class.calamity as u32,
                caster: self.world.units().get_by_handle(source).map_or(0, |u| u.rts.mUnitID),
                payer: self.handle,
                target: CastAim::from_goal(class.target, order.target.object(), (order.x, order.y)),
            }
            .resolve(self.world);
            cast.issue(self.world)
        });
        // Count the attempt even on rejection. Charge only admitted casts,
        // before any conscription can change the caster or its owner.
        super::player_stats::series(super::player_units::Roster::OwnerOf(UnitHandle::opt_u64(source)), 6)
            .raise_in(self.world, 1);
        if matches!(&admission, Some(cast) if cast.accepted()) {
            if let Some(unit) = self.goal_unit() {
                unit.complex.mPower = unit.complex.mPower.wrapping_sub(class.cost);
            }
        }
        admission
    }
}

/// Select the command and enter its physics state before animation can
/// change the caster, the goal, or the terrain under the target.
struct BeginCastStep {
    unit: UnitHandle,
    goal: GoalId,
}

impl goal_obj::GoalMutation for BeginCastStep {
    type Pending = Option<super::calamity::CastStep>;
    fn prepare_in(self, world: &mut crate::World) -> Self::Pending {
        use super::calamity::{Cast, CastStep};
        let Self { unit, goal } = self;
        let cast = Cast::from_record(&goal_obj::GoalRecord::in_world(world, goal));
        let command = crate::world::UnitView::from_world_handle(world, unit).expect("a unit handle").command_type();
        let step = cast.next_step(i64::from(command), |technology| CastClass::read_in(world, unit, technology))?;
        if matches!(step, CastStep::Cast(_) | CastStep::Face) {
            UnitEdit::PhysicsAction(1).apply_in(world, unit);
        }
        Some(step)
    }
}

impl CalamityHost for OpHost<'_> {
    fn next_step(
        &mut self,
        goal: GoalId,
        unit: UnitHandle,
        sim_world: &mut crate::World,
    ) -> Option<super::calamity::CastStep> {
        use goal_obj::GoalMutation;
        BeginCastStep { unit, goal }.commit_for(self.owner, sim_world)
    }
    fn place_volcano(&mut self, unit_class: i32, unit: UnitHandle, x: i32, y: i32, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        {
            let site = super::uu_world::ClearanceSite::Volcano { caster: unit.raw_u64(), kind: unit_class, at: [x, y] };
            super::uu_ffi::step_aside_in(self.owner, site, sim_world);
        }
        #[cfg(test)]
        {
            let _ = (unit_class, unit, x, y);
        }
    }
    fn after_animation(
        &mut self,
        unit: UnitHandle,
        order: Option<super::calamity::Cast>,
        sim_world: &mut crate::World,
    ) {
        GoalPhase::Cast(order).run(self.owner, unit, sim_world);
    }
    fn evaluate_cast(
        &mut self,
        goal: GoalId,
        unit: UnitHandle,
        trigger: super::calamity::CastTrigger,
        sim_world: &crate::World,
    ) -> bool {
        // Fallback for actions dispatched without a prepared unit and event.
        goal_obj::read_goal(
            self.owner,
            goal,
            |record| super::calamity::CastCondition::read(record, unit, trigger),
            sim_world,
        )
        .finish()
    }
    fn unit_height(&mut self, unit: UnitHandle, sim_world: &crate::World) -> f32 {
        read_unit_for(self.owner, unit, |_, u| u.height(), sim_world)
    }
    fn complex_unit(&mut self, unit: UnitHandle, sim_world: &crate::World) -> Option<UnitHandle> {
        read_unit_for(self.owner, unit, |world, u| u.complex_key_in(world), sim_world)
    }
}

impl ExploreHost for OpHost<'_> {
    fn nearby_fish(&mut self, unit: UnitHandle, sim_world: &mut crate::World) -> Option<UnitHandle> {
        #[cfg(not(test))]
        {
            // The normal gather search checks ownership of vision, the
            // resource type, remaining stock, space and reachability.
            let range =
                read_unit_for(self.owner, unit, |_, u| super::unit_geom::line_of_sight(u).ceil() as i32 + 2, sim_world);
            UnitHandle::from_u64(
                ResourceSearch {
                    unit: unit.raw_u64(),
                    resource: 0,
                    kind: super::world::RESOURCE_FOOD as u32,
                    taken: &[],
                    farms: false,
                }
                .around(self.owner, unit.raw_u64(), range, sim_world)
                .0,
            )
        }
        #[cfg(test)]
        {
            let _ = (unit, sim_world);
            None
        }
    }

    fn finish_search(
        &mut self,
        goal: GoalId,
        state: crate::units::explore::Explore,
        claim: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        if let Some(unit) = claim {
            GoalPhase::Explore(goal, state).run(self.owner, unit, sim_world);
        } else {
            GoalUpdate::Explore { state, reset_attempts: true }.apply_for(self.owner, goal, sim_world);
        }
    }
    fn scan_rings(
        &mut self,
        unit: UnitHandle,
        search: &mut super::explore::Explore,
        sim_world: &mut crate::World,
    ) -> super::explore::RingOutcome {
        let Some((rings, shuffle)) = read_unit_for(
            self.owner,
            unit,
            |w, u| {
                let rings = search.rings_in(w, u)?;
                Some((rings, w.gameplay_shuffle()))
            },
            sim_world,
        ) else {
            return super::explore::RingOutcome::Fallback;
        };
        rings.scan(
            self,
            unit,
            search,
            |host, (x, y), ring, sim_world| {
                // Capture the ring before shuffling. Later rings retain the initial
                // session even if a path check or draw observer reenters.
                let mut tiles: Vec<_> = crate::units::uu_direct::square_ring_tiles(sim_world, x, y, ring)
                    .into_iter()
                    .map(|t| (t[0], t[1]))
                    .collect();
                if !shuffle.apply(host.owner, &mut tiles, sim_world) {
                    tiles.clear();
                }
                tiles
            },
            sim_world,
        )
    }
    fn fallback(
        &mut self,
        unit: UnitHandle,
        search: &mut super::explore::Explore,
        sim_world: &mut crate::World,
    ) -> Option<(i32, i32)> {
        use super::explore::Fallback;
        let (plan, session) =
            read_unit_for(self.owner, unit, |w, u| (search.fallback_in(w, u), w.shared.clone()), sim_world);
        match plan {
            Fallback::OnMap(choice) => choice?.point_for(self.owner, &session, sim_world),
            Fallback::OffMap { limits } => super::explore::off_map(limits, |lo, hi| {
                let draw = self.owner.draw_after_delivery(&session, sim_world)?;
                Some(ee_base::random::RandomStream::integer_from_draw(draw, lo, hi))
            }),
        }
    }
    fn probe(
        &mut self,
        candidate: super::explore::Candidate,
        sim_world: &mut crate::World,
    ) -> super::explore::TileOutcome {
        #[cfg(not(test))]
        return crate::astar::request::probe_exploration(self.owner, candidate, sim_world);
        #[cfg(test)]
        super::uu_cases::read_records_in(
            self.owner,
            |view| {
                use super::explore::TileOutcome;
                if let std::ops::ControlFlow::Break(outcome) = candidate.admit(view.0) {
                    return outcome;
                }
                if super::explore::same_area(view.0, candidate.from, candidate.to) {
                    TileOutcome::Reachable
                } else {
                    TileOutcome::Blocked
                }
            },
            sim_world,
        )
    }
    fn begin_search(
        &mut self,
        goal: GoalId,
        unit: UnitHandle,
        sim_world: &crate::World,
    ) -> Option<super::explore::Explore> {
        let (mut search, lighthouse) = read_unit_for(
            self.owner,
            unit,
            |world, u| {
                let (search, player) = super::explore::Explore::start_in(world, u, goal)?;
                let lighthouse = player.map(|player| {
                    #[cfg(not(test))]
                    return super::uu_ffi::PlayerUnits::collect(
                        world,
                        LIGHTHOUSE_AT_ALEXANDRIA,
                        player,
                        &mut Vec::new(),
                    );
                    #[cfg(test)]
                    u.player_in(world).is_some_and(|p| {
                        p.id() as i32 == player
                            && p.units_in(world).any(|member| {
                                member.class_in(world).is_some_and(|c| c.unit_type() as i32 == LIGHTHOUSE_AT_ALEXANDRIA)
                            })
                    })
                });
                Some((search, lighthouse))
            },
            sim_world,
        )?;
        if let Some(lighthouse) = lighthouse {
            #[cfg(not(test))]
            let lighthouse = lighthouse.record(sim_world) > 0;
            search.lighthouse(lighthouse);
        }
        Some(search)
    }
}

impl crate::units::world::WorldHost for OpHost<'_> {
    fn build_area(
        &mut self,
        unit: Option<UnitHandle>,
        range: super::world::BuildRange,
        sim_world: &crate::World,
    ) -> (EeUnitsBuildUnit, Vec<UnitHandle>) {
        #[cfg(not(test))]
        return super::uu_cases::read_records_in(
            self.owner,
            |records| {
                let world = records.0;
                let record = unit.map_or_else(EeUnitsBuildUnit::default, |unit| {
                    let view = crate::world::UnitView::from_world_handle(world, unit).expect("a unit handle");
                    build_unit_in(world, &view, false)
                });
                let (center, radius) = range.circle(&record);
                let units = super::uu_ffi::units_in_radius_in(world, center, radius);
                (record, units.into_iter().filter_map(UnitHandle::from_u64).collect())
            },
            sim_world,
        );
        #[cfg(test)]
        {
            let _ = (unit, range);
            unreachable!("live region query")
        }
    }
    fn action_changed(&mut self, unit: UnitHandle, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        {
            // Starting an action may replace the class.
            super::uck_kinds::game::current_action(self.owner, unit.raw_u64(), true, sim_world);
        }
        #[cfg(test)]
        {
            let _ = unit;
        }
    }
    fn new_build_goal(
        &mut self,
        player: Option<PlayerHandle>,
        target: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> GoalId {
        super::goal_calls::build_in(self.owner, false, player, target, sim_world)
    }
    fn set_gather_storage(&mut self, goal: GoalId, storage: Option<UnitHandle>, sim_world: &mut crate::World) {
        let mut io = EeUnitsGoalIo::default();
        crate::units::gather::body(
            GoalAction::GatherSetStorage,
            goal,
            GoalArgs::Unit(storage),
            &mut io,
            self,
            sim_world,
        );
    }
}

/// Read the goal's resource, classify it and gather the inputs to the
/// fish search together. Facing the target and drawing both allow reentry.
struct StartNavalSearch {
    unit: UnitHandle,
    goal: GoalId,
}

impl goal_obj::GoalMutation for StartNavalSearch {
    type Pending =
        std::ops::ControlFlow<super::world::NavalAction, (UnitHandle, crate::world::game_hooks::PendingDraw)>;

    fn prepare_in(self, world: &mut crate::World) -> Self::Pending {
        use super::world::NavalAction;
        use std::ops::ControlFlow::{Break, Continue};
        let Self { unit, goal } = self;
        let Some(resource) = super::gather::resource_of_in(world, goal) else { return Break(NavalAction::Idle) };
        let target = crate::world::UnitView::from_world_handle(world, resource).expect("a unit handle");
        let kind = target.class_in(world).map_or(0, |class| class.unit_type() as i32);
        let worker = crate::world::UnitView::from_world_handle(world, unit).expect("a unit handle");
        let computer = worker.player_in(world).is_some_and(|p| p.has_computer_player());
        if let Some(action) = NavalAction::immediate(Some(resource), kind, computer, || {
            let range = crate::units::physics::lrintf(unit_line_of_sight(&worker) * 5.);
            (target.resource_type() as u32, range)
        }) {
            return Break(action);
        }
        let wait = world.defer_gameplay_draw();
        UnitEdit::PhysicsAction(4).apply_in(world, unit);
        Continue((resource, wait))
    }
}

impl crate::units::world::GatheringHost for OpHost<'_> {
    fn harvest(
        &mut self,
        unit: UnitHandle,
        resource: Option<UnitHandle>,
        sim_world: &crate::World,
    ) -> super::world::Harvest {
        use super::world::Harvest;
        super::unit_queries::UnitQueries { unit, class: None }.inspect_target_for(
            self.owner,
            |worker| {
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
            },
            sim_world,
        )
    }
    fn take_hit(&mut self, resource: Option<UnitHandle>, unit: UnitHandle, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        {
            use super::cu_records::{FloatField, RecordQuery};
            let damage =
                ee_base::math::um::lrintf(FloatField::Attack.live_in(self.owner, unit.into(), sim_world)) as i64;
            super::eu_hit::game::run_take_hit(
                self.owner,
                (UnitHandle::opt_u64(resource), unit.raw_u64()),
                damage,
                0,
                1,
                sim_world,
            );
        }
        #[cfg(test)]
        {
            let _ = (resource, unit);
        }
    }
    fn finish_work(
        &mut self,
        unit: UnitHandle,
        resource: Option<UnitHandle>,
        take: bool,
        sim_world: &mut crate::World,
    ) {
        use super::world::GatherStep;
        let phase = if take {
            // Depletion may retire the worker or change its previous resource.
            #[cfg(not(test))]
            super::eu_body::game::deplete_resource_in(self.owner, UnitHandle::opt_u64(resource), 1, sim_world);
            GatherStep::Credit
        } else {
            GatherStep::Regrow
        };
        GoalPhase::Gather(resource, phase).run(self.owner, unit, sim_world);
    }
    fn prepare_tools(&mut self, unit: UnitHandle, sim_world: &mut crate::World) -> bool {
        #[cfg(not(test))]
        {
            super::cu_misc::prepare_tools(
                &mut super::cu_body::game::Game::for_owner(self.owner),
                unit.into(),
                sim_world,
            )
        }
        #[cfg(test)]
        {
            let _ = unit;
            false
        }
    }
    fn adopt_resource(
        &mut self,
        unit: UnitHandle,
        resource: Option<UnitHandle>,
        work: super::world::AdoptResource,
        sim_world: &mut crate::World,
    ) {
        GoalPhase::Gather(resource, super::world::GatherStep::Adopt(work)).run(self.owner, unit, sim_world);
    }
    fn find_fish(
        &mut self,
        unit: UnitHandle,
        search: super::world::FishSearch,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        let super::world::FishSearch { fish, kind, range } = search;
        #[cfg(not(test))]
        {
            UnitHandle::from_u64(
                ResourceSearch { unit: unit.raw_u64(), resource: fish, kind, taken: &[], farms: true }
                    .around(self.owner, fish, range, sim_world)
                    .0,
            )
        }
        #[cfg(test)]
        {
            let _ = (unit, fish, range, kind);
            None
        }
    }
    fn naval_start(
        &mut self,
        unit: UnitHandle,
        goal: GoalId,
        sim_world: &mut crate::World,
    ) -> super::world::NavalAction {
        use super::world::NavalAction;
        use goal_obj::GoalMutation;
        use std::ops::ControlFlow::{Break, Continue};
        match (StartNavalSearch { unit, goal }).commit_for(self.owner, sim_world) {
            Break(done) => done,
            Continue((resource, wait)) => {
                self.face_target(unit, Some(resource), sim_world);
                wait.finish(self.owner, sim_world).map_or(NavalAction::Idle, NavalAction::Wait)
            }
        }
    }
    fn can_fire_over_walls(&mut self, unit: UnitHandle, sim_world: &crate::World) -> bool {
        read_unit_for(
            self.owner,
            unit,
            |_, u| u.stats().is_some_and(|s| s.upgrade().fields.mCanFireOverWalls),
            sim_world,
        )
    }
}

impl OpHost<'_> {
    /// The class predicate for CanLoad and CanUnloadAt is distinct from
    /// the kind mask used by the rendezvous and unload methods.
    fn transport_class(&self, unit: UnitHandle, sim_world: &crate::World) -> Option<UnitClassHandle> {
        super::rec::with_unit_and_class_in(
            self.owner,
            unit,
            |_, _, class| class.filter(|c| c.fields.is_transport()).map(|c| c.as_handle()),
            sim_world,
        )
        .flatten()
    }
}

/// Recover saved transport links. A held unit can exist without a complex
/// unit, which the save format treats differently from a missing unit.
pub(super) fn saved_complex(world: &crate::World, id: u32) -> Option<UnitHandle> {
    let unit = UnitHandle::from_raw(super::ffi::UnitLookup::Held.resolve_in(world, id))?;
    crate::world::UnitView::from_world_handle(world, unit).expect("a unit handle").complex_key_in(world)
}

pub(super) fn carrier_in(world: &crate::World, unit: UnitHandle, u: &crate::world::UnitView<'_>) -> Carrier {
    let class = u.class_in(world);
    let (x, y) = u.tile_xy();
    Carrier {
        unit,
        class: class.as_ref().map(|c| c.handle()),
        kind: transport_kind(class.as_ref()),
        unloading: super::ucx_transports::UnloadPlan::read(u, class.as_ref()),
        teleporter: class.as_ref().is_some_and(|c| c.unit_type() as i64 == UNIT_TYPE_TELEPORTER),
        range: class.as_ref().map_or(0.0, |c| c.unload_range()),
        tile: (x as i32, y as i32),
        count: u.cargo_len() as u32,
        first: UnitHandle::opt_u64(u.cargo_id(0).and_then(|id| world.units().key_of(id))),
    }
}

pub(super) fn restore_carrier_in(world: &mut crate::World, id: u32) -> Option<Carrier> {
    let unit = saved_complex(world, id)?;
    if let Some(key) = world.units().id_of_handle(unit) {
        world.units_mut().add_holder(key);
    }
    let view = crate::world::UnitView::from_world_handle(world, unit).expect("a unit handle");
    Some(carrier_in(world, unit, &view))
}

impl UnloadHost for OpHost<'_> {
    fn carrier(&mut self, unit: UnitHandle, sim_world: &crate::World) -> Carrier {
        read_unit_for(self.owner, unit, |w, u| carrier_in(w, unit, u), sim_world)
    }
    fn departure(&mut self, unit: UnitHandle, sim_world: &crate::World) -> Departure {
        read_unit_for(
            self.owner,
            unit,
            |world, u| {
                if u.cargo_len() == 0 {
                    return Departure::Empty;
                }
                Departure::loaded((!player_human_in(world, u)).then(|| {
                    let cargo = u.cargo_in(world, 0).expect("a transport's first cargo");
                    cargo.class_in(world).expect("a unit's class").category() as i64
                }))
            },
            sim_world,
        )
    }
    fn can_unload_at(&mut self, unit: Option<UnitHandle>, tile: (i32, i32), sim_world: &crate::World) -> bool {
        #[cfg(not(test))]
        return match unit.and_then(|unit| self.transport_class(unit, sim_world)) {
            Some(class) => super::ucn_noted::can_unload_at(
                self.owner,
                crate::units::unit_queries::UnitQueries { class: Some(class), unit: unit },
                tile.into(),
                sim_world,
            ),
            None => super::uc_rest::tile_free(
                &mut super::uc_body::game::Game::for_owner(self.owner),
                tile.0 as u32,
                tile.1 as u32,
                sim_world,
            ),
        };
        #[cfg(test)]
        {
            let _ = (unit, tile);
            false
        }
    }
    fn find_unload_tiles(
        &mut self,
        unit: Option<UnitHandle>,
        tiles: &mut [(i32, i32); 4],
        sim_world: &mut crate::World,
    ) {
        #[cfg(not(test))]
        {
            let [destination, unload, first, stop] = tiles.map(<[i32; 2]>::from);
            let class = super::cu_fwd_view::class_for(self.owner, unit.into(), sim_world);
            let [unload, first, stop] = super::ucn_noted::unload_tiles(
                self.owner,
                crate::units::unit_queries::UnitQueries { class, unit: unit },
                destination,
                [unload, first, stop],
                sim_world,
            );
            *tiles = [destination, unload, first, stop].map(Into::into);
        }
        #[cfg(test)]
        let _ = (unit, tiles);
    }
    fn can_unload_near(&mut self, carrier: Carrier, tiles: &mut [(i32, i32); 3], sim_world: &mut crate::World) -> bool {
        #[cfg(not(test))]
        return super::ucn_noted::can_unload_near(
            self.owner,
            crate::units::unit_queries::UnitQueries { class: carrier.class, unit: Some(carrier.unit) },
            carrier.first,
            tiles.map(Into::into),
            sim_world,
        );
        #[cfg(test)]
        {
            let _ = (carrier, tiles);
            false
        }
    }
    fn same_player(&mut self, unit: UnitHandle, other: UnitHandle, sim_world: &crate::World) -> bool {
        read_unit_for(self.owner, unit, |w, u| same_player_in(w, u, Some(other)), sim_world)
    }
    fn hit_points(&mut self, unit: UnitHandle, sim_world: &crate::World) -> i32 {
        read_unit_for(self.owner, unit, |_, u| u.hit_points() as i32, sim_world)
    }
    fn start_action_only(&mut self, unit: UnitHandle, action: i64, sim_world: &mut crate::World) {
        self.begin_action(unit, action, sim_world);
    }
    fn fire_cargo(&mut self, carrier: Carrier, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        super::ucn_noted::fire_shot(
            self.owner,
            crate::units::unit_queries::UnitQueries { class: carrier.class, unit: Some(carrier.unit) },
            sim_world,
        );
        #[cfg(test)]
        let _ = carrier;
    }
    fn unload_at(&mut self, carrier: Carrier, tile: (i32, i32), sim_world: &mut crate::World) -> Carrier {
        #[cfg(not(test))]
        {
            use super::eu_more::UnitRecords;
            let mut host = super::uc_body::game::Game::for_owner(self.owner);
            if let Some(charge) = carrier.unloading.run(&mut host, carrier.unit.raw_u64(), [tile.0, tile.1], sim_world)
            {
                return host.records.records(
                    |world| {
                        charge.apply_in(world);
                        let view =
                            crate::world::UnitView::from_world_handle(world, carrier.unit).expect("a unit handle");
                        carrier_in(world, carrier.unit, &view)
                    },
                    sim_world,
                );
            }
        }
        #[cfg(test)]
        let _ = tile;
        self.carrier(carrier.unit, sim_world)
    }
    fn unload_sound(&mut self, unit: UnitHandle, space: bool, sim_world: &mut crate::World) {
        LoadHost::play_sound(self, unit, super::unload::sound_id(space), sim_world);
    }
}

pub(super) fn load_class_in(world: &crate::World, u: &crate::world::UnitView) -> LoadClass {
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
    fn load_class(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> LoadClass {
        let Some(unit) = unit else { return LoadClass::default() };
        read_unit_for(self.owner, unit, load_class_in, sim_world)
    }
    fn load_unit(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> LoadUnit {
        let Some(unit) = unit else { return LoadUnit::default() };
        read_unit_for(
            self.owner,
            unit,
            |world, view| {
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
            },
            sim_world,
        )
    }
    fn unit_location(&mut self, unit: UnitHandle, sim_world: &crate::World) -> [f32; 3] {
        read_unit_for(self.owner, unit, |world, u| u.location_in(world), sim_world)
    }
    fn line_blocked(&mut self, from: (i32, i32), to: (i32, i32), sim_world: &crate::World) -> bool {
        crate::units::uu_direct::line_blocked(self.owner, from.0, from.1, to.0, to.1, sim_world)
    }
    fn transport_kind(&mut self, unit: UnitHandle, sim_world: &crate::World) -> i64 {
        read_unit_for(self.owner, unit, |world, u| transport_kind(u.class_in(world).as_ref()), sim_world)
    }
    fn can_load(&mut self, container: UnitHandle, unit: UnitHandle, sim_world: &mut crate::World) -> bool {
        #[cfg(not(test))]
        return self.transport_class(container, sim_world).is_some_and(|class| {
            super::ucn_noted::can_load(
                self.owner,
                crate::units::unit_queries::UnitQueries { class: Some(class), unit: Some(container) },
                unit.raw_u64(),
                sim_world,
            )
        });
        #[cfg(test)]
        {
            let _ = (container, unit);
            false
        }
    }
    fn boarding_location(
        &mut self,
        unit: UnitHandle,
        container: UnitHandle,
        location: [f32; 3],
        out: &mut [f32; 3],
        sim_world: &crate::World,
    ) {
        #[cfg(not(test))]
        {
            *out = super::ucn_noted::boarding_location(
                self.owner,
                unit.raw_u64(),
                container.raw_u64(),
                location,
                *out,
                sim_world,
            );
        }
        #[cfg(test)]
        let _ = (unit, container, location, out);
    }
    fn pick_tile_near(
        &mut self,
        unit: UnitHandle,
        container: UnitHandle,
        out: &mut [f32; 3],
        sim_world: &crate::World,
    ) -> bool {
        crate::units::uu_direct::pick_adjacent(self.owner, (unit.raw_u64(), container.raw_u64()), out, sim_world)
    }
    fn rendezvous_tiles(
        &mut self,
        container: Option<UnitHandle>,
        units: &[UnitHandle],
        base: bool,
        tiles: &mut [(i32, i32); 2],
        sim_world: &crate::World,
    ) {
        if base {
            let Some(container) = container else { return };
            let (x, y) = self.unit_tile(container, sim_world);
            *tiles = [(x as i32, y as i32); 2];
            return;
        }
        #[cfg(not(test))]
        {
            use super::kinds::{class_kinds_of, EE_CLASS_KIND_TRANSPORT};
            let class = super::rec::with_unit_and_class_in(
                self.owner,
                container,
                |_, _, class| {
                    class
                        .filter(|c| class_kinds_of(c.fields.mCategory) & EE_CLASS_KIND_TRANSPORT != 0)
                        .map(|c| c.as_handle())
                },
                sim_world,
            )
            .unwrap_or_default();
            let [transport, passenger] = super::ucn_noted::rendezvous_tiles(
                self.owner,
                crate::units::unit_queries::UnitQueries { class, unit: container },
                &raw_units(units),
                tiles.map(Into::into),
                sim_world,
            );
            *tiles = [transport.into(), passenger.into()];
        }
        #[cfg(test)]
        let _ = units;
    }
    fn center_offset(&mut self, container: UnitHandle, point: &mut [f32; 2], sim_world: &mut crate::World) {
        let (x, y) = crate::units::uu_direct::with_game(self.owner, |g| {
            g.center_offset(container.raw_u64(), point[0], point[1], sim_world)
        });
        *point = [x, y];
    }
    fn garrison_plan(
        &mut self,
        container: Option<UnitHandle>,
        sim_world: &crate::World,
    ) -> (LoadClass, Option<(i32, bool)>) {
        let Some(container) = container else { return Default::default() };
        read_unit_for(
            self.owner,
            container,
            |world, u| {
                let class = load_class_in(world, u);
                let upgrade =
                    super::tech_cases::garrison_upgrade(world, container.raw_u64(), class.garrison_technology);
                (class, upgrade)
            },
            sim_world,
        )
    }
    fn contains_passenger(&mut self, container: UnitHandle, unit: UnitHandle, sim_world: &crate::World) -> bool {
        read_unit_for(
            self.owner,
            container,
            |world, u| crate::units::load::contains_in(world, u.active_goal_id(), unit),
            sim_world,
        )
    }
    fn remove_passenger(
        &mut self,
        container: UnitHandle,
        unit: UnitHandle,
        current_kind: Option<u8>,
        sim_world: &mut crate::World,
    ) {
        use crate::units::dop_records::RecordUpdate;
        let removal = crate::units::load::RemovePassenger { unit: unit, current_kind };
        let effect = removal.commit_in(self.owner, container, sim_world);
        crate::units::load::apply_references(effect, self, sim_world);
    }
    fn replacement(
        &mut self,
        old: UnitHandle,
        new: Option<UnitHandle>,
        check_queue: Option<UnitHandle>,
        sim_world: &crate::World,
    ) -> super::load::Replacement {
        use super::load::Replacement;
        read_unit_for(
            self.owner,
            old,
            |world, old| {
                let same = same_player_in(world, old, new);
                let queued = check_queue
                    .and_then(|owner| world.units().get_by_handle(owner))
                    .and_then(|u| u.owned_goal_queue(1))
                    .and_then(|queue| queue.goal(0))
                    .and_then(|goal| world.goals().get(goal));
                if queued.is_some_and(|goal| goal.kind == GOAL_LOAD_GARRISON) {
                    Replacement::ClearGarrison
                } else if same {
                    Replacement::SamePlayer
                } else {
                    Replacement::OtherPlayer
                }
            },
            sim_world,
        )
    }
    fn clear_goals(&mut self, unit: UnitHandle, index: i64, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        super::cu_life::clear_goals(
            &mut super::cu_body::game::Game::for_owner(self.owner),
            unit.into(),
            index as i32 as i64,
            sim_world,
        );
        #[cfg(test)]
        let _ = (unit, index);
    }
    fn holder(&mut self, unit: UnitHandle, sim_world: &crate::World) -> Option<UnitHandle> {
        read_unit_for(self.owner, unit, |world, u| u.container_id().and_then(|id| world.units().key_of(id)), sim_world)
    }
    fn deposit(&mut self, unit: UnitHandle, container: Option<UnitHandle>, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        if super::goal_split::deposit_allowed(self.owner, unit, container, sim_world) {
            super::uu_direct::deposit_load(self.owner, unit.raw_u64(), UnitHandle::opt_u64(container), sim_world);
        }
        #[cfg(test)]
        let _ = (unit, container);
    }
    fn garrison_unit(&mut self, container: UnitHandle, unit: UnitHandle, sim_world: &mut crate::World) -> bool {
        #[cfg(not(test))]
        {
            super::cu_cargo::garrison_unit(
                &mut super::cu_body::game::Game::for_owner(self.owner),
                container.into(),
                unit.into(),
                sim_world,
            )
        }
        #[cfg(test)]
        {
            let _ = (container, unit);
            false
        }
    }
    fn load_cargo(&mut self, container: UnitHandle, unit: UnitHandle, sim_world: &mut crate::World) -> i64 {
        #[cfg(not(test))]
        {
            super::cu_cargo::load_cargo(
                &mut super::cu_body::game::Game::for_owner(self.owner),
                container.into(),
                unit.into(),
                false,
                false,
                sim_world,
            ) as i32 as i64
        }
        #[cfg(test)]
        {
            let _ = (container, unit);
            0
        }
    }
    fn carried(&mut self, container: UnitHandle, unit: UnitHandle, garrison: bool, sim_world: &crate::World) -> bool {
        read_unit_for(
            self.owner,
            container,
            |world, carrier| {
                if carrier.hit_points() <= 0 {
                    return false;
                }
                if garrison {
                    crate::world::UnitView::from_world_handle(world, unit).expect("a unit handle").hit_points() <= 0
                } else {
                    carrier
                        .complex_fields()
                        .mCargo
                        .iter()
                        .any(|&cargo| cargo.and_then(|id| world.units().key_of(id)) == Some(unit))
                }
            },
            sim_world,
        )
    }
    fn play_sound(&mut self, unit: UnitHandle, sound: i64, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        {
            GoalPhase::Sound(sound).run(self.owner, unit, sim_world);
        }
        #[cfg(test)]
        {
            let _ = (unit, sound);
        }
    }
    fn loading_action(
        &mut self,
        goal: GoalId,
        unit: UnitHandle,
        sim_world: &mut crate::World,
    ) -> Option<super::load::LoadingAction> {
        super::load::LoadingAction::begin(self.owner, goal, unit, sim_world)
    }
    fn replace_class(&mut self, replacement: super::uu_body::Replacement, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        super::uu_body::game::replace_for_owner(self.owner, replacement, sim_world);
        #[cfg(test)]
        let _ = replacement;
    }
    fn hit_points(&mut self, unit: UnitHandle, sim_world: &crate::World) -> i32 {
        read_unit_for(self.owner, unit, |_, u| u.hit_points() as i32, sim_world)
    }
    fn write_f32(&mut self, value: f32) -> i32 {
        self.file().write_f32(value)
    }
    fn read_f32(&mut self, value: &mut f32) -> i32 {
        self.file().read_f32(value)
    }
}

impl BuildHost for OpHost<'_> {
    fn build_unit(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> EeUnitsBuildUnit {
        let Some(unit) = unit else { return EeUnitsBuildUnit::default() };
        read_unit_for(self.owner, unit, |w, u| build_unit_in(w, u, false), sim_world)
    }
    fn identity(&mut self, goal: GoalId, sim_world: &crate::World) -> super::build::BuildIdentity {
        goal_obj::read_goal(self.owner, goal, super::build::BuildIdentity::read, sim_world)
    }
    #[cfg(test)]
    fn count_builder(&mut self, unit: UnitHandle, change: super::build::BuilderChange) {
        self.owner.update(|world| change.update(world, Some(unit)));
    }
    #[cfg(test)]
    fn complete_building(&mut self, _worker: UnitHandle, _outer: UnitHandle, _target_type: i32) {}
    fn play_effect(&mut self, unit: UnitHandle, effect: i32, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        {
            super::cu_misc::play_effect(
                &mut super::cu_body::game::Game::for_owner(self.owner),
                unit.into(),
                i64::from(effect),
                sim_world,
            );
        }
        #[cfg(test)]
        {
            let _ = (unit, effect);
        }
    }
    #[cfg(test)]
    fn finish_production(&mut self, unit: UnitHandle, goal: GoalId) -> bool {
        self.owner.update(|world| {
            let unit = super::step::UnitStep::for_tick(world, unit).goal_unit().expect("a unit handle");
            unit.complex.mProductionTime = 0;
            unit.complex.mGoalState == Some(goal)
        })
    }
    fn face_target(&mut self, unit: UnitHandle, target: Option<UnitHandle>, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        {
            super::cu_more::face_target(
                &mut super::cu_body::game::Game::for_owner(self.owner),
                unit.into(),
                target.into(),
                sim_world,
            );
        }
        #[cfg(test)]
        {
            let _ = (unit, target);
        }
    }
    #[cfg(test)]
    fn fill_parts(&mut self, _outer: UnitHandle) {}
    fn next_free_tile(
        &mut self,
        unit: UnitHandle,
        target: Option<UnitHandle>,
        sim_world: &crate::World,
    ) -> Option<[f32; 3]> {
        let mut p = [0.0; 3];
        crate::units::uu_direct::find_next_free_tile(
            self.owner,
            unit.raw_u64(),
            UnitHandle::opt_u64(target),
            &mut p,
            sim_world,
        )
        .then_some(p)
    }
    fn remove_foundation(&mut self, outer: UnitHandle, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        super::cu_body::kill(
            &mut super::cu_body::game::Game::for_owner(self.owner),
            outer.into(),
            false,
            false,
            false,
            sim_world,
        );
        #[cfg(test)]
        let _ = outer;
    }
    fn location_goal(&mut self, unit: UnitHandle, point: [f32; 3], sim_world: &mut crate::World) {
        goals::force_move(self.owner, unit, point, sim_world);
    }
    fn help_build_nearby(&mut self, unit: UnitHandle, target: UnitHandle, sim_world: &mut crate::World) {
        crate::units::world::help_build_nearby(self, unit, target, sim_world);
    }
    fn tend_next_farm(&mut self, unit: UnitHandle, target: Option<UnitHandle>, sim_world: &mut crate::World) {
        crate::units::gather_world::tend_next_farm(self, unit, target, sim_world);
    }
    fn gather_near(&mut self, unit: UnitHandle, target: UnitHandle, sim_world: &mut crate::World) {
        crate::units::gather_world::gather_near_building(self, unit, target, sim_world);
    }
    fn build_event(&mut self, goal: GoalId, sim_world: &mut crate::World) {
        use super::eu_more::{Game, UnitRecords};
        let mut records = Game::for_owner(self.owner);
        let mut events = None;
        while let Some(boundary) = records.records(
            |world| events.get_or_insert_with(|| super::build::site_events(world, goal)).advance(world),
            sim_world,
        ) {
            boundary.deliver(self.owner, sim_world);
        }
    }
    fn abandon_building(&mut self, _unit: UnitHandle, _target: Option<UnitHandle>) {
        // (main's stage 6: the C++ build manager is gone; the Lua verbs send builders to the foundations left
        // without one, data/ai/lib/verbs.lua)
    }
    fn assign_gather(
        &mut self,
        worker: UnitHandle,
        resource: Option<UnitHandle>,
        storage: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        goals::WorkerOrder::Gather { worker, resource, storage }.assign(self.owner, sim_world);
    }
    fn set_goal(&mut self, unit: UnitHandle, goal: GoalId, queue: i32, flag: i32, sim_world: &mut crate::World) {
        if let Ok(index) = usize::try_from(flag) {
            goals::unit_set_goal_in(
                self.owner,
                unit,
                goals::QueueEntry { goal: Some(goal), index },
                queue != 0,
                sim_world,
            );
        }
    }
    fn nearest_site(&mut self, unit: UnitHandle, sim_world: &crate::World) -> Option<UnitHandle> {
        #[cfg(not(test))]
        {
            UnitHandle::from_u64(super::unit_queries::UnitQueries { unit: Some(unit), class: None }.inspect_link_for(
                self.owner,
                |world, record| {
                    let player = record.and_then(|u| world.player_key(u.rts.mPlayer?));
                    player.map_or(0, |player| {
                        super::player_body::nearest_construction_site(world, player, unit.raw_u64())
                    })
                },
                sim_world,
            ))
        }
        #[cfg(test)]
        {
            let _ = unit;
            None
        }
    }
    fn clear_site(&mut self, target: UnitHandle, sim_world: &mut crate::World) {
        crate::units::uu_direct::clear_site(self.owner, target.raw_u64(), sim_world);
    }
    fn friendly(&mut self, player: Option<PlayerHandle>, unit: UnitHandle, sim_world: &crate::World) -> bool {
        // the unit is the player's, or the player is not at war with its owner
        read_unit_for(
            self.owner,
            unit,
            |world, u| {
                let owner = u.player_in(world).expect("a unit's player");
                // A staged player can be absent from the installed player slots.
                crate::world::PlayerView::from_world_handle(world, player)
                    .is_some_and(|p| owner.key() == p.key() || p.enemy(owner.id() as usize) == 0)
            },
            sim_world,
        )
    }
    #[cfg(test)]
    fn foundation_started(&mut self, _site: (Option<UnitHandle>, UnitHandle), _node: u64) {}
    fn goal_arg(&mut self, goal: GoalId, sim_world: &crate::World) -> bool {
        goal_obj::GoalOrder::read_for(self.owner, goal, sim_world).base.is_some_and(|base| base.b1c)
    }
    fn deposit(&mut self, unit: UnitHandle, target: Option<UnitHandle>, sim_world: &mut crate::World) {
        LoadHost::deposit(self, unit, target, sim_world);
    }
    fn write_f32(&mut self, value: f32) -> i32 {
        self.file().write_f32(value)
    }
    fn read_f32(&mut self, value: &mut f32) -> i32 {
        self.file().read_f32(value)
    }
}

impl crate::units::location::LocationHost for OpHost<'_> {
    fn start_location(
        &mut self,
        unit: UnitHandle,
        destination: super::location::EeUnitsLocationGoal,
        sim_world: &mut crate::World,
    ) {
        let command = super::cu_body::MovementCommand::Location(destination);
        #[cfg(not(test))]
        super::cu_body::CommandChange::Movement { unit: unit.into(), command }.run(self.owner, sim_world);
        #[cfg(test)]
        {
            let world = &mut *sim_world;
            command.request(&mut super::step::UnitStep::for_tick(world, unit))
        };
        super::world::WorldHost::action_changed(self, unit, sim_world);
    }
    fn unit_transformation(
        &mut self,
        unit: UnitHandle,
        sim_world: &crate::World,
    ) -> ee_base::math::types::GeTransformation {
        ee_base::math::types::GeTransformation {
            m: read_unit_for(self.owner, unit, |world, u| u.transform_in(world), sim_world),
        }
    }
    fn set_transformation(
        &mut self,
        unit: UnitHandle,
        t: &ee_base::math::types::GeTransformation,
        sim_world: &mut crate::World,
    ) {
        crate::units::uu_direct::with_game(self.owner, |g| g.set_transformation(unit.raw_u64(), t, sim_world));
    }
    fn goal_queue_len(&mut self, unit: UnitHandle, sim_world: &crate::World) -> i64 {
        goals::queue_len(unit, 0, sim_world).unwrap_or_default() as i64
    }
    fn write_f32(&mut self, value: f32) -> i32 {
        self.file().write_f32(value)
    }
    fn read_f32(&mut self, value: &mut f32) -> i32 {
        self.file().read_f32(value)
    }
}

#[cfg(not(test))]
use super::ucn_noted::ResourceSearch;

/// Use one path snapshot for the endpoint, the reach test and activation.
struct GatherPath {
    unit: UnitHandle,
    goal: GoalId,
}

impl goal_obj::GoalMutation for GatherPath {
    type Pending = ();
    fn prepare_in(self, world: &mut crate::World) {
        use super::gather::PathEnd;
        let Self { unit, goal } = self;
        let worker = world.units().get_by_handle(unit).expect("a live worker");
        let point = worker
            .waypoints
            .as_deref()
            .and_then(|path| path.back())
            .expect("the unit's path has a last waypoint")
            .location;
        let end = super::gather::state_in(world, goal).path_end(point, |storage| {
            let s = crate::world::UnitView::from_world_handle(world, storage).expect("a unit handle");
            let c = s.complex_unit_in(world).expect("a storage's complex unit");
            let range = inner_sphere(world, &s) * std::f32::consts::SQRT_2;
            distance_squared_2d(world, &c, point[0], point[1]) <= range * range
        });
        let active = match end {
            PathEnd::Active(flag) => flag,
            PathEnd::Resource(resource) => {
                super::uu_direct::within_reach_in(world, unit.raw_u64(), resource.raw_u64(), Some(point))
            }
        };
        GoalUpdate::Active(active).apply_in(world.goals_mut(), goal);
    }
}

impl GatherHost for OpHost<'_> {
    fn gather_unit(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> GatherUnit {
        let Some(unit) = unit else { return GatherUnit::default() };
        read_unit_for(self.owner, unit, GatherUnit::read, sim_world)
    }
    fn farm_tile(&mut self, farm: UnitHandle, near: UnitHandle, sim_world: &crate::World) -> (i32, i32) {
        // the farm's footprint (noted) sorted the MSVC way by EETileDistanceLess(near's tile): the nearest first
        let (mut tiles, (cx, cy)) = read_unit_for(
            self.owner,
            near,
            |world, n| (super::uu_direct::footprint_in(world, farm.raw_u64()), n.tile_xy()),
            sim_world,
        );
        let d = |t: &[i32; 2]| {
            let dy = (cy as i32).wrapping_sub(t[1]);
            let dx = (cx as i32).wrapping_sub(t[0]);
            dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy))
        };
        crate::units::msvc_sort::sort_by(&mut tiles, |a, b| d(a) < d(b));
        (tiles[0][0], tiles[0][1])
    }
    fn resource_spot(
        &mut self,
        unit: UnitHandle,
        resource: UnitHandle,
        out: &mut [f32; 3],
        sim_world: &crate::World,
    ) -> bool {
        crate::units::uu_direct::find_resource_spot(self.owner, unit.raw_u64(), resource.raw_u64(), out, sim_world)
    }
    fn next_resource(
        &mut self,
        unit: UnitHandle,
        resource: Option<UnitHandle>,
        kind: i32,
        passed: &[UnitHandle],
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        #[cfg(not(test))]
        {
            UnitHandle::from_u64(
                ResourceSearch {
                    unit: unit.raw_u64(),
                    resource: UnitHandle::opt_u64(resource),
                    kind: kind as u32,
                    taken: &raw_units(passed),
                    farms: true,
                }
                .near_worker(self.owner, sim_world),
            )
        }
        #[cfg(test)]
        {
            let _ = (unit, resource, kind, passed);
            None
        }
    }
    fn find_storage(&mut self, unit: UnitHandle, new: bool, sim_world: &mut crate::World) -> Option<UnitHandle> {
        #[cfg(not(test))]
        {
            UnitHandle::from_u64(StorageRequest::Worker { any: new }.find(self.owner, unit.raw_u64(), sim_world))
        }
        #[cfg(test)]
        {
            let _ = (unit, new);
            None
        }
    }
    fn free_tile(
        &mut self,
        unit: UnitHandle,
        storage: UnitHandle,
        out: &mut [f32; 3],
        sim_world: &crate::World,
    ) -> bool {
        crate::units::uu_direct::find_next_free_tile(self.owner, unit.raw_u64(), storage.raw_u64(), out, sim_world)
    }
    fn tile_height(&mut self, unit: UnitHandle, sim_world: &crate::World) -> f32 {
        read_unit_for(self.owner, unit, |world, u| u.tile_in(world).expect("a unit's tile").height(), sim_world)
    }
    fn at_resource_spot(&mut self, unit: UnitHandle, resource: Option<UnitHandle>, sim_world: &crate::World) -> bool {
        resource.is_some_and(|resource| {
            read_unit_for(
                self.owner,
                unit,
                |mut world, _| super::gather_world::at_resource_spot(&mut world, unit, Some(resource)),
                sim_world,
            )
        })
    }
    fn next_farm(&mut self, unit: UnitHandle, resource: Option<UnitHandle>, sim_world: &mut crate::World) {
        crate::units::gather_world::next_farm(self, unit, resource, sim_world);
    }
    fn storage_search(
        &mut self,
        unit: UnitHandle,
        command: u32,
        sim_world: &mut crate::World,
    ) -> Option<Option<UnitHandle>> {
        // ReleaseFireEffect may change the command. Only its pre-release
        // value determines whether the AI selection is cleared.
        #[cfg(not(test))]
        super::cu_misc::release_fire_effect(
            &mut super::cu_body::game::Game::for_owner(self.owner),
            unit.into(),
            sim_world,
        );
        #[cfg(not(test))]
        let found = StorageRequest::Released { command }.find(self.owner, unit.raw_u64(), sim_world);
        #[cfg(test)]
        let found = {
            let _ = (unit, command);
            0
        };
        (found != u64::MAX).then(|| UnitHandle::from_u64(found))
    }
    fn gather_spot(
        &mut self,
        unit: UnitHandle,
        resource: Option<UnitHandle>,
        sim_world: &crate::World,
    ) -> Option<[f32; 3]> {
        // EEGatherFindSpot (gather_spot.rs; the goal host's case once)
        #[cfg(not(test))]
        return crate::units::gather_spot::game_find_spot(
            self.owner,
            unit.raw_u64(),
            UnitHandle::opt_u64(resource),
            sim_world,
        );
        #[cfg(test)]
        {
            let _ = (unit, resource);
            None
        }
    }
    fn begin_gathering(&mut self, unit: UnitHandle, resource: UnitHandle, sim_world: &mut crate::World) {
        crate::units::world::begin_gathering(self, unit, resource, sim_world);
    }
    fn deposit_load(&mut self, unit: UnitHandle, storage: Option<UnitHandle>, sim_world: &mut crate::World) {
        crate::units::uu_direct::deposit_load(self.owner, unit.raw_u64(), UnitHandle::opt_u64(storage), sim_world);
    }
    fn next_tree(
        &mut self,
        unit: UnitHandle,
        resource: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        #[cfg(not(test))]
        {
            UnitHandle::from_u64(super::uu_gather_tree::game::ee_units_gather_next_tree(
                self.owner,
                unit.raw_u64(),
                UnitHandle::opt_u64(resource),
                sim_world,
            ))
        }
        #[cfg(test)]
        {
            let _ = (unit, resource);
            None
        }
    }
    fn build_farms(&mut self, unit: UnitHandle, goal: GoalId, sim_world: &mut crate::World) {
        crate::units::world::build_farms(self, unit, goal, sim_world);
    }
    fn hunt(&mut self, unit: UnitHandle, (goal, resource): (GoalId, UnitHandle), sim_world: &mut crate::World) -> bool {
        let order = goals::WorkerOrder::Hunt { worker: unit, goal, resource };
        if !order.assign(self.owner, sim_world) {
            return false;
        }
        self.start_action(unit, i64::from(goals::WorkerOrder::HUNT_ACTION), sim_world);
        true
    }
    fn set_gathered(&mut self, unit: UnitHandle, resource: Option<UnitHandle>, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        {
            super::cu_misc::set_gathered_resource(
                &mut super::cu_body::game::Game::for_owner(self.owner),
                unit.into(),
                resource.into(),
                sim_world,
            );
        }
        #[cfg(test)]
        {
            let _ = (unit, resource);
        }
    }
    fn gather_room(
        &mut self,
        unit: UnitHandle,
        resource: Option<UnitHandle>,
        arrival: Option<super::gather::Arrival>,
        sim_world: &mut crate::World,
    ) -> bool {
        super::cu_misc::gather_room(self.owner, unit.into(), resource.into(), arrival, sim_world)
    }
    fn path_taken(&mut self, goal: GoalId, unit: UnitHandle, sim_world: &mut crate::World) {
        use goal_obj::GoalMutation;
        GatherPath { unit, goal }.commit_for(self.owner, sim_world);
    }
    fn at_resource(&mut self, unit: UnitHandle, resource: UnitHandle, sim_world: &mut crate::World) -> bool {
        // IsAtResource: on its farm's tile or within reach of another resource; a land gatherer faces it
        let (result, naval) = read_unit_for(
            self.owner,
            unit,
            |world, u| {
                let resource = crate::world::UnitView::from_world_handle(world, resource).expect("a unit handle");
                let farm = resource.class_in(world).is_some_and(|c| c.unit_type() == UNIT_TYPE_FARM);
                let occupied = farm.then(|| {
                    let (x, y) = u.tile_xy();
                    super::rec::MapSource::Order
                        .select(world)
                        .and_then(|map| map.tile(x, y))
                        .is_some_and(|tile| tile.has_unit(resource.handle()))
                });
                let reached = occupied.unwrap_or_else(|| {
                    super::uu_direct::within_reach_in(world, unit.raw_u64(), resource.handle(), None)
                });
                (reached, u.class_in(world).is_some_and(|c| c.category() == CATEGORY_NAVAL_CITIZEN))
            },
            sim_world,
        );
        if result && !naval {
            BuildHost::face_target(self, unit, Some(resource), sim_world);
        }
        result
    }
    fn at_storage(&mut self, unit: UnitHandle, storage: UnitHandle, sim_world: &crate::World) -> bool {
        // IsAtStorage: within the storage's inner radius squared times sqrt 2 (DistanceSquaredTo: y first)
        read_unit_for(
            self.owner,
            storage,
            |world, s| {
                let c = s.complex_unit_in(world).expect("a storage's complex unit");
                let (a, b) = (
                    c.location_in(world),
                    crate::world::UnitView::from_world_handle(world, unit).expect("a unit handle").location_in(world),
                );
                let dy = a[1] - b[1];
                let dx = a[0] - b[0];
                let range = inner_sphere(world, s);
                dx * dx + dy * dy <= range * range * std::f32::consts::SQRT_2
            },
            sim_world,
        )
    }
    fn line_to_unit_blocked(&mut self, unit: UnitHandle, target: UnitHandle, sim_world: &crate::World) -> bool {
        #[cfg(not(test))]
        {
            super::uu_line::line_blocked_for(self.owner, unit.raw_u64(), target.raw_u64(), sim_world)
        }
        #[cfg(test)]
        {
            let _ = (unit, target);
            false
        }
    }
    fn accessible(&mut self, unit: UnitHandle, resource: Option<UnitHandle>, sim_world: &crate::World) -> bool {
        // EEGatherAccessible (gather_spot.rs; the goal host's case once)
        #[cfg(not(test))]
        return crate::units::gather_spot::game_accessible(
            self.owner,
            unit.raw_u64(),
            UnitHandle::opt_u64(resource),
            sim_world,
        );
        #[cfg(test)]
        {
            let _ = (unit, resource);
            false
        }
    }
    fn path_length(&mut self, unit: UnitHandle, tile: (i32, i32), sim_world: &mut crate::World) -> f32 {
        crate::units::uu_direct::path_length_to(self.owner, unit.raw_u64(), [tile.0, tile.1], 0x10, false, sim_world)
    }
    fn gather_work(&mut self, unit: UnitHandle, resource: Option<UnitHandle>, sim_world: &mut crate::World) {
        crate::units::world::gather_work(self, unit, resource, sim_world);
    }
    fn naval_search(
        &mut self,
        unit: UnitHandle,
        goal: GoalId,
        sim_world: &mut crate::World,
    ) -> (i64, Option<UnitHandle>) {
        crate::units::world::naval_search(self, unit, goal, sim_world)
    }
    fn reset_active_path(&mut self, unit: UnitHandle, finished: Option<GoalId>, sim_world: &mut crate::World) {
        use crate::units::dop_records::RecordUpdate;
        crate::units::gather::ResetPath(finished).commit_in(self.owner, unit, sim_world);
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
    /// `SetTarget(a)`, `RetargetGatePart`
    SetTarget,
    RetargetGate,
    /// Heal unit `a`.
    NewHeal,
    /// Allocate an empty heal record for a saved game.
    HealNewEmpty,
}

/// What an action on a goal is done with: each action reads the form its caller makes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum GoalArgs {
    /// The action needs nothing but the goal.
    #[default]
    None,
    /// The unit that runs the goal, or the one the goal gets.
    Unit(Option<UnitHandle>),
    /// Two units in the order the action names them: attacker and target, resource and storage.
    Units(Option<UnitHandle>, Option<UnitHandle>),
    /// A trigger asked about the unit that runs the goal.
    Event(Option<UnitHandle>, i64),
    /// `old` became `new`; `owner` is the unit whose queue holds the goal.
    Replace { old: Option<UnitHandle>, new: Option<UnitHandle>, owner: Option<UnitHandle> },
    /// A building to build or repair for a player.
    Site { player: Option<PlayerHandle>, building: Option<UnitHandle> },
    /// A patrol's route and the point it goes to first.
    Route { group: Option<PatrolGroupId>, point: Option<UnitHandle> },
    /// A save's major and minor version.
    Version(u32, u32),
    /// The new goal's construction argument.
    Copy(bool),
    /// A place in the goal's unit list.
    Index(usize),
    /// The path attempts to set.
    Attempts(i32),
}

impl GoalArgs {
    /// The unit that runs the goal, or the first unit of a pair.
    pub fn unit(self) -> Option<UnitHandle> {
        match self {
            Self::Unit(unit) | Self::Units(unit, _) | Self::Event(unit, _) => unit,
            _ => None,
        }
    }
    pub fn units(self) -> (Option<UnitHandle>, Option<UnitHandle>) {
        match self {
            Self::Units(first, second) => (first, second),
            _ => (self.unit(), None),
        }
    }
    pub fn event(self) -> i64 {
        match self {
            Self::Event(_, event) => event,
            _ => 0,
        }
    }
    /// The old unit, the new one and the goal's owner.
    pub fn replace(self) -> [Option<UnitHandle>; 3] {
        match self {
            Self::Replace { old, new, owner } => [old, new, owner],
            _ => [None; 3],
        }
    }
    pub fn site(self) -> (Option<PlayerHandle>, Option<UnitHandle>) {
        match self {
            Self::Site { player, building } => (player, building),
            _ => (None, None),
        }
    }
    pub fn route(self) -> (Option<PatrolGroupId>, Option<UnitHandle>) {
        match self {
            Self::Route { group, point } => (group, point),
            _ => (None, None),
        }
    }
    pub fn version(self) -> (u32, u32) {
        match self {
            Self::Version(major, minor) => (major, minor),
            _ => (0, 0),
        }
    }
    pub fn copy(self) -> bool {
        matches!(self, Self::Copy(true))
    }
    pub fn index(self) -> usize {
        match self {
            Self::Index(index) => index,
            _ => 0,
        }
    }
    pub fn attempts(self) -> i32 {
        match self {
            Self::Attempts(count) => count,
            _ => 0,
        }
    }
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
    goal: Option<GoalId>,
    args: GoalArgs,
    io: &mut EeUnitsGoalIo,
    host: &EeUnitsGoalHost,
    sim_world: &mut crate::World,
) -> i64 {
    let h = OpHost::with_owner(host, owner);
    if matches!(dispatch.0, GoalAction::Save | GoalAction::Load) {
        let base = goal_obj::GoalOrder::read_for(owner, goal, sim_world).base.map(GoalBase::from).unwrap_or_default();
        return run_record_in(h, dispatch, goal, args, io, base, sim_world);
    }
    run_kind_in(h, dispatch, goal, args, io, sim_world)
}

/// Only the base is captured before the stream callbacks. The kind-specific
/// body resolves its own live state after the final base field has transferred.
pub(super) fn run_record_in(
    mut h: OpHost<'_>,
    dispatch: (GoalAction, u8),
    goal: Option<GoalId>,
    args: GoalArgs,
    io: &mut EeUnitsGoalIo,
    base: GoalBase,
    sim_world: &mut crate::World,
) -> i64 {
    let owner = h.owner;
    let version = args.version();
    if dispatch.1 == GOAL_HEAL_UNIT && !crate::save_versions::EESaveHasHealGoals(version.0, version.1) {
        return run_kind_in(h, dispatch, goal, args, io, sim_world);
    }
    if dispatch.0 == GoalAction::Save {
        let result = base_save(&mut h, version.0, version.1, &base);
        if result != 0 {
            return i64::from(result);
        }
    } else {
        let mut fields = base;
        let result = base_load(&mut h, version.0, version.1, &mut fields);
        let restored = GoalUpdate::Restore(fields).apply_for(owner, goal, sim_world);
        let GoalEffect::Restored(start) = restored else { unreachable!("base field restoration returns the body") };
        if result != 0 {
            return i64::from(result);
        }
        let Some(goal) = goal else { return run_kind_in(h, dispatch, None, args, io, sim_world) };
        match (dispatch.1, start) {
            (GOAL_EXPLORE, BodySnapshot::Explore(search)) => {
                return i64::from(crate::units::explore::load_state(search, goal, &mut h, sim_world));
            }
            (GOAL_UNLOAD_TRANSPORT, BodySnapshot::Unload(u)) => {
                return u.run_in(owner, GoalAction::Load, goal, args, io, &mut h, sim_world)
            }
            (GOAL_BUILD_REPAIR, BodySnapshot::Build(b)) => {
                return i64::from(crate::units::build::load_state(b, goal, version, &mut h, sim_world))
            }
            (GOAL_CAST_CALAMITY, BodySnapshot::Calamity(c)) => {
                return i64::from(crate::units::calamity::load_state(c, goal, &mut h, sim_world))
            }
            (GOAL_GATHER, BodySnapshot::Gather(g)) => {
                return i64::from(crate::units::gather::load_state(g, goal, &mut h, sim_world))
            }
            (GOAL_LOCATION, BodySnapshot::Location(l)) => {
                return i64::from(crate::units::location::load_state(l, goal, version, &mut h, sim_world))
            }
            _ => {}
        }
    }
    run_kind_in(h, dispatch, goal, args, io, sim_world)
}

fn run_kind_in(
    mut h: OpHost<'_>,
    dispatch: (GoalAction, u8),
    goal: Option<GoalId>,
    args: GoalArgs,
    io: &mut EeUnitsGoalIo,
    sim_world: &mut crate::World,
) -> i64 {
    let (op, kind) = dispatch;
    let owner = h.owner;
    if op == GoalAction::UnfinishedFarm {
        let farm = args.unit().and_then(|unit| crate::units::world::unfinished_farm(&mut h, unit, sim_world));
        return UnitHandle::opt_u64(farm) as i64;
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
        return crate::combat::goal_dispatch::run_combat_goal(owner, (op, kind), goal, args, io, h.host, sim_world);
    }
    let Some(goal) = goal else { return 0 };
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
        GOAL_LOCATION => crate::units::location::body(op, goal, args, io, &mut h, sim_world),
        GOAL_PATROL => crate::units::patrol::body(op, goal, args, io, &mut h, sim_world),
        GOAL_CAST_CALAMITY => crate::units::calamity::body(op, goal, args, io, &mut h, sim_world),
        GOAL_EXPLORE => crate::units::explore::body(op, goal, args, io, &mut h, sim_world),
        GOAL_UNLOAD_TRANSPORT => crate::units::unload::body_in(owner, op, goal, args, io, &mut h, sim_world),
        GOAL_LOAD_TRANSPORT | GOAL_LOAD_GARRISON => {
            crate::units::load::body(op, kind, goal, args, io, &mut h, sim_world)
        }
        GOAL_BUILD_REPAIR => crate::units::build::body(op, goal, args, io, &mut h, sim_world),
        GOAL_GATHER => crate::units::gather::body(op, goal, args, io, &mut h, sim_world),
        _ => 0,
    }
}

/// `%08lx` of an `unsigned long`
pub fn hex8(value: u32) -> String {
    format!("{value:08x}")
}

impl crate::units::gather_world::GatherWorldHost for OpHost<'_> {
    fn start_only(&mut self, unit: UnitHandle, action: i64, sim_world: &mut crate::World) {
        self.begin_action(unit, action, sim_world);
    }
    fn choose_farm(
        &mut self,
        search: super::gather_world::FarmChoice,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        use super::goal_obj::GoalMutation;
        let (target, notes) = search.commit_for(self.owner, sim_world);
        notes.publish(sim_world);
        target
    }
    fn find_mine(
        &mut self,
        search: &super::gather_world::MineSearch,
        taken: &[UnitHandle],
        sim_world: &mut crate::World,
    ) -> (Option<UnitHandle>, Option<UnitHandle>) {
        #[cfg(not(test))]
        {
            use super::gather_world::{NEAR_BUILDING_KIND, NEAR_BUILDING_RANGE};
            let (nearest, taken) = ResourceSearch {
                unit: search.worker.raw_u64(),
                resource: 0,
                kind: NEAR_BUILDING_KIND as u32,
                taken: &raw_units(taken),
                farms: false,
            }
            .around(self.owner, UnitHandle::opt_u64(search.storage), NEAR_BUILDING_RANGE, sim_world);
            (UnitHandle::from_u64(nearest), taken.and_then(UnitHandle::from_u64))
        }
        #[cfg(test)]
        {
            let _ = (search, taken);
            (None, taken.first().copied())
        }
    }
    fn assign_mine(
        &mut self,
        search: &mut super::gather_world::MineSearch,
        resource: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> bool {
        goals::WorkerOrder::Mine { search, resource }.assign(self.owner, sim_world)
    }
}

#[cfg(test)]
mod work_site_tests {
    use super::*;

    #[test]
    fn shift_queue_skips_current_and_automatic_waypoints_but_facing_counts_every_slot() {
        use crate::units::location::{EeUnitsLocationGoal, LocationHost};
        let mut world = crate::World::new();
        let current = world.goals_mut().alloc(GOAL_BUILD_REPAIR, false, 0);
        let another = world.goals_mut().alloc(GOAL_BUILD_REPAIR, false, 0);
        let auto = world.goals_mut().alloc(GOAL_LOCATION, false, 0);
        let ordinary = world.goals_mut().alloc(GOAL_LOCATION, false, 0);
        for (id, auto_waypoint) in [(auto, true), (ordinary, false)] {
            world.goals_mut().set_kind_state(
                id,
                crate::world::GoalKind::Location(EeUnitsLocationGoal { auto_waypoint, ..Default::default() }),
            );
        }
        let mut cases = Vec::new();
        for (queue, other) in [
            (vec![], false),
            (vec![Some(current)], false),
            (vec![Some(auto), Some(current)], false),
            (vec![Some(current), Some(ordinary)], true),
            (vec![Some(current), Some(auto), Some(another)], true),
        ] {
            let mut unit = Box::new(crate::world::Unit::new(true));
            world.units_mut().name(&mut unit);
            goals::grow_unit_goal_queues(&mut unit, 1);
            unit.owned_goal_queue_mut(0).unwrap().goals.clone_from(&queue);
            let (_, handle) = world.units_mut().insert(unit, true);
            cases.push((handle, queue, other));
        }
        let session = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        let table = EeUnitsGoalHost::default();
        let mut host = OpHost::with_owner(&table, &session);
        for (handle, queue, expected) in cases {
            assert_eq!(
                host.owner.update(|sim_world| host.goal_queue_len(UnitHandle::from_u64(handle).unwrap(), sim_world)),
                queue.len() as i64
            );
            (&session as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| {
                    crate::units::rec::with_world_unit_in(
                        &session,
                        handle,
                        |world, _, u| {
                            assert_eq!(
                                crate::units::build::other_goal_queued(
                                    world,
                                    UnitHandle::from_u64(handle).unwrap(),
                                    current
                                ),
                                expected
                            );
                            assert_eq!(u.owned_goal_queue(0).unwrap().goals, queue);
                        },
                        sim_world,
                    )
                })
                .expect("queued worker");
        }
    }

    #[test]
    fn replacement_reads_only_the_front_of_the_requested_queue() {
        let mut world = crate::World::new();
        let another = world.goals_mut().alloc(GOAL_BUILD_REPAIR, false, 0);
        let garrison = world.goals_mut().alloc(GOAL_LOAD_GARRISON, false, 0);
        let mut cases = Vec::new();
        for (queue, kind) in [
            (vec![], -1),
            (vec![None, Some(garrison)], -1),
            (vec![Some(garrison), Some(another)], i64::from(GOAL_LOAD_GARRISON)),
            (vec![Some(another), Some(garrison)], i64::from(GOAL_BUILD_REPAIR)),
        ] {
            let mut unit = Box::new(crate::world::Unit::new(true));
            world.units_mut().name(&mut unit);
            goals::grow_unit_goal_queues(&mut unit, 2);
            unit.owned_goal_queue_mut(0).unwrap().goals.push(Some(another));
            unit.owned_goal_queue_mut(1).unwrap().goals.clone_from(&queue);
            let (_, handle) = world.units_mut().insert(unit, true);
            cases.push((handle, queue, kind));
        }
        let session = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        let table = EeUnitsGoalHost::default();
        let mut host = OpHost::with_owner(&table, &session);
        use super::super::load::Replacement;
        let (old, new) = (cases[0].0, cases[1].0);
        assert_eq!(
            host.owner.update(|sim_world| host.replacement(
                UnitHandle::from_u64(old).unwrap(),
                UnitHandle::from_u64(new),
                None,
                sim_world
            )),
            Replacement::SamePlayer
        );
        for (handle, queue, kind) in cases {
            let expected = if kind == i64::from(GOAL_LOAD_GARRISON) {
                Replacement::ClearGarrison
            } else {
                Replacement::SamePlayer
            };
            assert_eq!(
                host.owner.update(|sim_world| host.replacement(
                    UnitHandle::from_u64(old).unwrap(),
                    UnitHandle::from_u64(new),
                    Some(UnitHandle::from_u64(handle).unwrap()),
                    sim_world
                )),
                expected
            );
            assert_eq!(
                host.owner.update(|sim_world| host.replacement(
                    UnitHandle::from_u64(old).unwrap(),
                    UnitHandle::from_u64(new),
                    None,
                    sim_world
                )),
                Replacement::SamePlayer
            );
            assert_eq!(
                (&session as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
                    crate::units::rec::with_unit_in(
                        &session,
                        handle,
                        |u| u.owned_goal_queue(1).unwrap().goals.clone(),
                        sim_world,
                    )
                }),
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
        u.complex.mTargetSearchTimer = -1;
        let (key, unit) = world.units_mut().insert(u, false);
        let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        let table = EeUnitsGoalHost::default();
        let mut host = OpHost::with_owner(&table, &owner);
        host.count_builder(UnitHandle::from_u64(unit).unwrap(), BuilderChange::Join);
        let mut destination = crate::units::location::EeUnitsLocationGoal {
            location: [40., 5., 0.],
            forced_move: true,
            ..Default::default()
        };
        host.owner.update(|sim_world| host.start_location(UnitHandle::from_u64(unit).unwrap(), destination, sim_world));
        host.owner.inspect(|w| {
            let c = &w.units().get(key).unwrap().complex;
            assert_eq!(c.mNumBuilders, i32::MIN);
            assert_eq!(c.mTargetSearchTimer, -1);
        });
        destination.forced_move = false;
        host.owner.update(|sim_world| host.start_location(UnitHandle::from_u64(unit).unwrap(), destination, sim_world));
        assert_eq!(host.owner.inspect(|w| w.units().get(key).unwrap().complex.mTargetSearchTimer), 0);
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
        assert!(!host.finish_production(UnitHandle::from_u64(handle).unwrap(), original));
        host.count_builder(UnitHandle::from_u64(handle).unwrap(), BuilderChange::Leave);
        host.count_builder(UnitHandle::from_u64(handle).unwrap(), BuilderChange::Join);
        host.owner.inspect(|world| {
            let c = &world.units().get(key).unwrap().complex;
            assert_eq!(c.mProductionTime, 0);
            assert_eq!(c.mGoalState, Some(replacement));
            assert_eq!(c.mNumBuilders, 1);
        });
        assert!(host.finish_production(UnitHandle::from_u64(handle).unwrap(), replacement));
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
        host.owner.update(|world| {
            assert_eq!(goal_obj::retain_saved(world, 9, UnitLookup::Live), None);
            assert_eq!(world.units().holders(key), Some(before));
            assert_eq!(goal_obj::retain_saved(world, 9, UnitLookup::Held), UnitHandle::from_u64(handle));
            assert_eq!(world.units().holders(key), Some(before + 1));
        });
        assert_eq!(
            host.owner.inspect(|w| super::super::explore::area_bounds(w, UnitHandle::from_u64(handle).unwrap())),
            None
        );
        assert!(host.owner.inspect(|w| crate::units::explore::screened(
            w,
            UnitHandle::from_u64(handle).unwrap(),
            (3, 4),
            false
        )));
        let mut expected =
            ee_base::random::LcgRandom { seed: host.owner.inspect(|w| w.gameplay_seed()), ..Default::default() };
        expected.generate_int(0, -1);
        expected.generate_int(0, -1);
        assert_eq!(
            host.owner.update(|sim_world| host.fallback(
                UnitHandle::from_u64(handle).unwrap(),
                &mut Default::default(),
                sim_world
            )),
            Some((-2, 0))
        );
        assert_eq!(host.owner.inspect(|w| w.gameplay_seed()), expected.seed);
    }

    #[test]
    fn installed_exploration_draws_twice() {
        let mut world = crate::World::new();
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        let (key, handle) = world.units_mut().insert(unit, false);
        world.restore_gameplay_seed(27);
        world.observe_draws(move |_, world| assert!(world.units().get(key).is_some()));
        let store = std::rc::Rc::new(crate::world::game_hooks::WorldStore::new(world));
        let table = EeUnitsGoalHost::default();
        let mut host = OpHost::with_owner(&table, store.as_ref());
        assert_eq!(
            host.owner.update(|sim_world| host.fallback(
                UnitHandle::from_u64(handle).unwrap(),
                &mut Default::default(),
                sim_world
            )),
            Some((-2, 0))
        );
        let mut expected = ee_base::random::URandom::new(27);
        expected.generate();
        expected.generate();
        assert_eq!(store.inspect(|world| world.gameplay_seed()), expected.seed);
    }

    #[test]
    fn installed_exploration_and_farm_goals_use_order_tiles_only_after_admission() {
        use crate::{
            ids::ClassId,
            world::{Map, Unit, UnitClass},
        };
        let mut world = crate::World::new();
        let mut farm = Box::new(Unit::new(true));
        farm.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        let class = ClassId::new(42);
        let mut row = UnitClass::new();
        row.fields.mUnitType = 42;
        world.unit_classes_mut().insert(class, row);
        farm.unit.mUnitClass = Some(class);
        let (_, farm) = world.units_mut().insert(farm, false);
        let mut worker = Box::new(Unit::new(true));
        worker.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        worker.rts.mTileX = 3;
        worker.rts.mTileY = 4;
        let (_, worker) = world.units_mut().insert(worker, false);
        let mut map = Box::new(Map::new(1.));
        map.rts.mSize = 8;
        map.reserve_tiles(2);
        map.reset_grid(64);
        for y in [3, 4] {
            let (tile, _) = map.take_next_tile(0.).unwrap();
            map.set_grid_slot(3, y, Some(tile));
        }
        map.tile_mut(3, 4).unwrap().add_unit_raw(farm);
        world.install_map(map);
        let session = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        let table = EeUnitsGoalHost::default();
        let mut host = OpHost::with_owner(&table, &session);
        // During loading the map alone cannot supply gameplay records.
        assert!(host.owner.inspect(|w| crate::units::explore::screened(
            w,
            UnitHandle::from_u64(worker).unwrap(),
            (3, 4),
            false
        )));
        assert!(!host.owner.update(|sim_world| host.at_resource(
            UnitHandle::from_u64(worker).unwrap(),
            UnitHandle::from_u64(farm).unwrap(),
            sim_world
        )));
        host.owner.update(|w| w.set_standalone_rate(10, 1.));
        assert!(!host.owner.inspect(|w| crate::units::explore::screened(
            w,
            UnitHandle::from_u64(worker).unwrap(),
            (3, 4),
            false
        )));
        assert!(host.owner.inspect(|w| crate::units::explore::screened(
            w,
            UnitHandle::from_u64(worker).unwrap(),
            (3, 4),
            true
        )));
        assert!(host.owner.inspect(|w| crate::units::explore::screened(
            w,
            UnitHandle::from_u64(worker).unwrap(),
            (3, 3),
            false
        )));
        assert!(host.owner.update(|sim_world| host.at_resource(
            UnitHandle::from_u64(worker).unwrap(),
            UnitHandle::from_u64(farm).unwrap(),
            sim_world
        )));
        host.owner.update(|w| w.units_mut().get_by_handle_mut(worker).unwrap().rts.mTileY = 3);
        assert!(!host.owner.update(|sim_world| host.at_resource(
            UnitHandle::from_u64(worker).unwrap(),
            UnitHandle::from_u64(farm).unwrap(),
            sim_world
        )));
    }

    #[test]
    fn only_the_cast_and_face_commands_enter_cast_physics() {
        use goal_obj::GoalMutation;
        for (kind, expected) in [(2017, 1), (2012, 1), (0, 6)] {
            let mut world = crate::World::new();
            let mut caster = Box::new(crate::world::Unit::new(true));
            caster.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            caster.complex.mCurrentPhysicsAction = 6;
            caster.complex.mCommand = Some(crate::units::script::fixture_command(&mut world, kind));
            let (key, unit) = world.units_mut().insert(caster, true);
            let action = BeginCastStep { unit: UnitHandle::from_u64(unit).unwrap(), goal: GoalId::fixture(1) }
                .prepare_in(&mut world);
            assert_eq!(action.is_some(), kind != 0);
            assert_eq!(world.units().get(key).unwrap().complex.mCurrentPhysicsAction, expected);
        }
    }

    #[test]
    fn missing_cast_class_stops_the_caster_without_spending_power() {
        let mut world = crate::World::new();
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.complex.mPower = 9;
        let (key, handle) = world.units_mut().insert(unit, false);
        let admission = super::super::step::UnitStep::for_tick(&mut world, handle)
            .cast_after_animation(super::super::calamity::EMPTY);
        assert!(admission.is_none());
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
            PendingCast {
                class: 17,
                caster: 0x104,
                payer: UnitHandle::from_u64(unit),
                target: CastAim::from_goal(kind, target, (30, -31)),
            }
            .resolve(&world)
        };
        let expected = CastOrder { class: 17, caster: 0x104, player: 3, target: CastTarget::Unit(0x206) };
        assert_eq!(cast(3, UnitHandle::from_u64(target)), expected);
        assert_eq!(cast(2, None), CastOrder { target: CastTarget::Location(30, -31), ..expected });
        assert_eq!(cast(1, None), CastOrder { target: CastTarget::Global, ..expected });
        let class = world.unit_classes_mut().insert(crate::ids::ClassId::new(5), crate::world::UnitClass::new());
        assert!(replacement_for(&world, UnitHandle::from_u64(unit).unwrap(), -1).is_none());
        let request = replacement_for(&world, UnitHandle::from_u64(unit).unwrap(), 5).unwrap();
        assert_eq!((request.unit, request.class, request.player), (unit, Some(class), 3));
    }

    #[test]
    fn storage_clears_only_nonempty_ai_groups_then_uses_the_current_order() {
        use crate::units::player_kind::EeUnitsPlayerKindTag;
        use crate::units::player_objects::ComputerPlayerHandle;
        let mut world = crate::World::new();
        let owner = crate::ids::PlayerId::new(1).unwrap();
        let cp_id = crate::ids::PlayerId::new(2).unwrap();
        let group = world.groups_mut().alloc(Default::default());
        let mut cp = Box::new(crate::world::Player::new());
        cp.objects.mActiveGroup = Some(group);
        let mut player = Box::new(crate::world::Player::new());
        player.kind.mKind = EeUnitsPlayerKindTag::Computer;
        player.objects.mComputerPlayer = ComputerPlayerHandle::from_raw(world.name_player(&mut cp).raw());
        world.set_player(owner, player);
        world.set_player(cp_id, cp);
        let mut worker = Box::new(crate::world::Unit::new(true));
        worker.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        worker.rts.mPlayer = Some(owner);
        worker.complex.mCommand = Some(crate::units::script::fixture_command(&mut world, ACTION_FIND_NEW_STORAGE));
        let (_, unit) = world.units_mut().insert(worker, true);
        let next = |world: &crate::World, command| {
            StorageRequest::Released { command }.resolve(world, UnitHandle::from_u64(unit))
        };
        assert_eq!(
            StorageRequest::Worker { any: false }.resolve(&world, UnitHandle::from_u64(unit)),
            StorageAction::Search(None, false)
        );
        assert_eq!(
            StorageRequest::Dispatched { class: Some(UnitClassHandle::fixture(73)), any: true }
                .resolve(&world, UnitHandle::from_u64(unit)),
            StorageAction::Search(Some(UnitClassHandle::fixture(73)), true)
        );
        assert_eq!(next(&world, ACTION_FIND_STORAGE), StorageAction::Search(None, true));
        world.groups_mut().get_mut(group).unwrap().units.push(crate::ids::UnitHandle::from_u64(unit).unwrap());
        assert_eq!(next(&world, ACTION_FIND_STORAGE), StorageAction::Clear(group));
        // A group callback may reselect units. Never clear the group twice.
        assert_eq!(
            StorageRequest::Cleared.resolve(&world, UnitHandle::from_u64(unit)),
            StorageAction::Search(None, true)
        );
        assert_eq!(next(&world, 0), StorageAction::Search(None, true));
        world.player_mut(owner).unwrap().kind.mKind = EeUnitsPlayerKindTag::Human;
        assert_eq!(next(&world, ACTION_FIND_NEW_STORAGE), StorageAction::Search(None, true));
    }

    #[test]
    fn waiting_changes_physics_and_only_draws_for_a_new_animation() {
        let mut world = crate::World::new();
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.complex.mAnimation = 8;
        unit.complex.mCommand = Some(crate::units::script::fixture_command(&mut world, 12011));
        let goal = world.goals_mut().alloc(GOAL_LOAD_TRANSPORT, false, 0);
        world.goals_mut().set_kind_state(
            goal,
            crate::world::GoalKind::Load(crate::units::load::Load::empty(GOAL_LOAD_TRANSPORT).into()),
        );
        let (key, handle) = world.units_mut().insert(unit, true);
        world.restore_gameplay_seed(8000);
        let session = std::sync::Arc::new(crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world)));
        let table = EeUnitsGoalHost::default();
        let mut host = OpHost::with_owner(&table, session.as_ref());
        assert!(host
            .owner
            .update(|sim_world| host.loading_action(goal, UnitHandle::from_u64(handle).unwrap(), sim_world))
            .is_none());
        {
            let mut world = session.0.try_lock().unwrap();
            assert_eq!(world.gameplay_seed(), 8000);
            assert_eq!(world.units().get(key).unwrap().complex.mCurrentPhysicsAction, 3);
            world.units_mut().get_mut(key).unwrap().complex.mAnimation = 0;
        }
        assert!(matches!(
            host.owner.update(|sim_world| host.loading_action(goal, UnitHandle::from_u64(handle).unwrap(), sim_world)),
            Some(crate::units::load::LoadingAction::Animate(8))
        ));
        let after_one = ee_base::random::URandom::new(8000).next_in_series();
        host.owner.update(|world| {
            assert_eq!(world.gameplay_seed(), after_one);
            world.restore_gameplay_seed(8000);
            world.observe_draws(move |_, world| {
                assert_eq!(world.units().get(key).unwrap().complex.mCurrentPhysicsAction, 3);
                let mut stats = crate::world::UnitClassUpgrade::new(None);
                stats.fields.mCanFireOverWalls = true;
                let handle = crate::ids::StatsHandle::from_u64(world.register_upgrade(stats));
                world.units_mut().get_mut(key).unwrap().unit.mStats = handle;
            });
        });
        assert!(matches!(
            host.owner.update(|sim_world| host.loading_action(goal, UnitHandle::from_u64(handle).unwrap(), sim_world)),
            Some(crate::units::load::LoadingAction::Animate(7))
        ));
        assert_eq!(host.owner.inspect(|world| world.gameplay_seed()), after_one);
    }

    #[test]
    fn naval_search_reads_the_goals_fish_and_the_workers_sight_without_waiting() {
        use super::super::{
            gather,
            world::{GatheringHost, NavalAction},
        };
        let mut world = crate::World::new();
        let class = crate::ids::ClassId::new(42);
        let mut row = crate::world::UnitClass::new();
        row.fields.mUnitType = 0x13b;
        world.unit_classes_mut().insert(class, row);
        let mut target = Box::new(crate::world::Unit::new(false));
        target.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_UNIT;
        target.unit.mUnitClass = Some(class);
        target.unit.mResourceType = 3;
        let (_, target) = world.units_mut().insert(target, false);
        let mut worker = Box::new(crate::world::Unit::new(true));
        worker.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        worker.complex.mSight = 7.;
        worker.complex.mCurrentPhysicsAction = 6;
        let (key, worker) = world.units_mut().insert(worker, false);
        let goal = world.goals_mut().alloc(gather::GOAL_GATHER, false, 0);
        let session = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        let table = EeUnitsGoalHost::default();
        let mut host = OpHost::with_owner(&table, &session);
        assert!(matches!(
            host.owner.update(|sim_world| host.naval_start(UnitHandle::from_u64(worker).unwrap(), goal, sim_world)),
            NavalAction::Idle
        ));
        gather::Edit::Resource(Held::Object(UnitHandle::from_u64(target).unwrap()))
            .apply_in(session.0.lock().unwrap().goals_mut(), goal);
        assert!(
            matches!(host.owner.update(|sim_world| host.naval_start(UnitHandle::from_u64(worker).unwrap(), goal, sim_world)), NavalAction::FindFish(crate::units::world::FishSearch { fish, kind: 3, range: 35 }) if fish == target)
        );
        assert_eq!(session.0.lock().unwrap().units().get(key).unwrap().complex.mCurrentPhysicsAction, 6);
    }

    #[test]
    fn naval_wait_commits_physics_before_the_animation_draw() {
        use super::super::world::{GatheringHost, NavalAction};
        let mut world = crate::World::new();
        let mut worker = Box::new(crate::world::Unit::new(true));
        worker.rts.mObjectKind.mValue = super::super::kinds::EE_OBJECT_COMPLEX_UNIT;
        let (key, worker) = world.units_mut().insert(worker, false);
        let mut resource = Box::new(crate::world::Unit::new(false));
        resource.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_UNIT;
        let (_, resource) = world.units_mut().insert(resource, false);
        let goal = world.goals_mut().alloc(crate::units::gather::GOAL_GATHER, false, 0);
        crate::units::gather::Edit::Resource(Held::Object(UnitHandle::from_u64(resource).unwrap()))
            .apply_in(world.goals_mut(), goal);
        world.restore_gameplay_seed(8000);
        world.observe_draws(move |_, world| {
            assert_eq!(world.units().get(key).unwrap().complex.mCurrentPhysicsAction, 4);
        });
        let session = std::sync::Arc::new(crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world)));
        let table = EeUnitsGoalHost::default();
        let mut host = OpHost::with_owner(&table, session.as_ref());
        let NavalAction::Wait(draw) =
            host.owner.update(|sim_world| host.naval_start(UnitHandle::from_u64(worker).unwrap(), goal, sim_world))
        else {
            panic!("worker must wait")
        };
        let mut expected = ee_base::random::URandom::new(8000);
        assert_eq!(draw, expected.generate());
        assert_eq!(host.owner.inspect(|world| world.gameplay_seed()), expected.seed);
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
        let before = host.owner.update(|sim_world| {
            host.harvest(UnitHandle::from_u64(worker).unwrap(), UnitHandle::from_u64(animal), sim_world)
        });
        assert_eq!((before.animation, before.hit_points, before.resource_type), (11, 4, 2));
        host.owner.update(|w| w.units_mut().get_mut(key).unwrap().unit.mHitPoints = 0);
        assert_eq!(
            host.owner
                .update(|sim_world| host.harvest(
                    UnitHandle::from_u64(worker).unwrap(),
                    UnitHandle::from_u64(animal),
                    sim_world
                ))
                .hit_points,
            0
        );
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
        assert!(host.owner.update(|sim_world| host.carried(
            UnitHandle::from_u64(unit).unwrap(),
            UnitHandle::from_u64(passenger).unwrap(),
            false,
            sim_world
        )));
        assert!(host.owner.update(|sim_world| host.carried(
            UnitHandle::from_u64(unit).unwrap(),
            UnitHandle::from_u64(passenger).unwrap(),
            true,
            sim_world
        )));
        assert!(!host.owner.update(|sim_world| host.carried(
            UnitHandle::from_u64(passenger).unwrap(),
            UnitHandle::from_u64(unit).unwrap(),
            false,
            sim_world
        )));
        let holders = host.owner.inspect(|w| w.units().holders(key).unwrap());
        let restored = restore_carrier_in(&mut session.0.lock().unwrap(), 11).unwrap();
        assert_eq!((restored.unit, restored.range), (UnitHandle::from_u64(unit).unwrap(), 3.25));
        assert!(restore_carrier_in(&mut session.0.lock().unwrap(), 12).is_none());
        assert_eq!(host.owner.inspect(|w| w.units().holders(key)), Some(holders + 1));
        assert_eq!(
            host.owner.update(|sim_world| host.transport_class(UnitHandle::from_u64(unit).unwrap(), sim_world)),
            Some(ship_class)
        );
        let before = host.owner.update(|sim_world| host.carrier(UnitHandle::from_u64(unit).unwrap(), sim_world));
        assert_eq!(before.unloading, super::super::ucx_transports::UnloadPlan::Transport { tower: false });
        assert_eq!(
            (before.unit, before.class, before.first, before.count),
            (UnitHandle::from_u64(unit).unwrap(), Some(ship_class), passenger, 1)
        );
        assert_eq!(
            (before.range, before.kind, before.teleporter),
            (3.25, super::super::unload::TRANSPORT_CLASS, false)
        );
        assert_eq!(
            host.owner.update(|sim_world| host.departure(UnitHandle::from_u64(unit).unwrap(), sim_world)),
            Departure::Recalculate
        );
        let mut tiles = [(0, 0); 2];
        host.owner.update(|sim_world| {
            host.rendezvous_tiles(
                UnitHandle::from_u64(unit),
                &[UnitHandle::from_u64(passenger).unwrap()],
                true,
                &mut tiles,
                sim_world,
            )
        });
        assert_eq!(tiles, [(-7, 31); 2]);
        host.owner.update(|world| {
            let ship = world.units_mut().get_mut(key).unwrap();
            ship.complex.mCargo.clear();
            ship.unit.mUnitClass = Some(citizen_id);
        });
        assert!(!host.owner.update(|sim_world| host.carried(
            UnitHandle::from_u64(unit).unwrap(),
            UnitHandle::from_u64(passenger).unwrap(),
            false,
            sim_world
        )));
        assert_eq!(
            host.owner.update(|sim_world| host.transport_class(UnitHandle::from_u64(unit).unwrap(), sim_world)),
            None
        );
        assert_eq!(
            host.owner.update(|sim_world| host.departure(UnitHandle::from_u64(unit).unwrap(), sim_world)),
            Departure::Empty
        );
        let after = host.owner.update(|sim_world| host.carrier(UnitHandle::from_u64(unit).unwrap(), sim_world));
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
        assert_eq!(host.owner.update(|sim_world| host.load_class(None, sim_world)), LoadClass::default());
        let initial = host.owner.update(|sim_world| host.load_class(UnitHandle::from_u64(handle), sim_world));
        assert_eq!((initial.transport_capacity, initial.load_range), (15, 3.5));
        host.owner.update(|world| world.units_mut().get_mut(key).unwrap().unit.mUnitClass = None);
        assert_eq!(
            host.owner.update(|sim_world| host.load_class(UnitHandle::from_u64(handle), sim_world)),
            LoadClass::default()
        );
    }

    #[test]
    fn site_uses_the_first_part_and_only_owned_players_report_human() {
        let mut world = crate::World::new();
        let owner = crate::ids::PlayerId::new(1).unwrap();
        let mut human = Box::new(crate::world::Player::new());
        human.kind.mKind = crate::units::player_kind::EeUnitsPlayerKindTag::Human;
        let owner_handle = world.name_player(&mut human);
        world.stage_player(owner, owner_handle.raw());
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
        assert_eq!(work_site_in(&world, &view).outer, UnitHandle::from_u64(first_handle));
        assert!(!build_unit_in(&world, &view, false).human);
        world.set_player(owner, human);
        let view = crate::world::UnitView::from_world_handle(&world, handle).unwrap();
        assert!(build_unit_in(&world, &view, false).human);
        assert!(!build_unit_in(&world, &view, true).human);
    }

    #[test]
    fn the_gather_read_agrees_with_the_full_one() {
        let mut world = crate::World::new();
        let id = crate::ids::ClassId::new(4);
        let mut class = crate::world::UnitClass::new();
        class.fields.mUnitType = 77;
        world.unit_classes_mut().insert(id, class);
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        (unit.rts.mIsValid, unit.rts.mTileX, unit.rts.mTileY) = (true, 5, 9);
        (unit.unit.mHitPoints, unit.unit.mResourceType, unit.unit.mResourceAmount) = (31, 2, 14);
        unit.unit.mUnitClass = Some(id);
        unit.complex.mIsDisabled = true;
        let (_, handle) = world.units_mut().insert(unit, true);
        let view = crate::world::UnitView::from_world_handle(&world, handle).unwrap();
        let read = GatherUnit::read(&world, &view);
        assert_eq!(read, build_unit_in(&world, &view, false).into());
        assert_eq!((read.unit_type, read.resource_amount, read.disabled), (77, 14, true));
    }
}

#[cfg(test)]
mod archive_tests {
    use super::*;
    use crate::units::location::EeUnitsLocationGoal;
    use crate::world::{goal::Goals, GoalKind};

    /// A priest walks to the point it was sent to, and an order of the player keeps it from fleeing: a loaded heal goal
    /// must be the saved one, not a fresh order to (0, 0).
    #[test]
    fn a_heal_goal_is_the_same_order_after_a_save() {
        use crate::combat::goal_heal::EeCombatHealGoal;
        use ee_base::fs::{spec::MemoryFile, FileHandle, MemoryBuffer};
        for target in [true, false] {
            for (minor, whole) in [(296, false), (297, true)] {
                let mut world = crate::World::new();
                world.goals_mut().enable_fixture_orders();
                let mut unit = Box::new(crate::world::Unit::new(true));
                unit.rts.mUnitID = 41;
                let (_, patient) = world.units_mut().insert(unit, true);
                let heal = EeCombatHealGoal {
                    target: if target { crate::ids::UnitHandle::from_u64(patient) } else { None },
                    saved: None,
                    elapsed: 640,
                    location: [3f32, 4., 5.].map(f32::to_bits),
                };
                let saved = world.goals_mut().alloc(GOAL_HEAL_UNIT, true, 900);
                world.goals_mut().set_kind_state(saved, GoalKind::Heal(heal));
                let base = GoalBase {
                    action: 16002,
                    b1c: true,
                    id: 77,
                    b1d: true,
                    start_time: 1000,
                    creation_time: 900,
                    path_attempts: 2,
                    inactive: true,
                };
                GoalUpdate::Restore(base).apply_in(world.goals_mut(), saved);
                let loaded = world.goals_mut().alloc(GOAL_HEAL_UNIT, false, 0);
                let fresh = GoalBase::from(goal_obj::goal_base_in(&world, loaded).unwrap());
                world.goals_mut().set_kind_state(loaded, GoalKind::Heal(EeCombatHealGoal::default()));
                let mut file = MemoryFile::new(MemoryBuffer::new(256, true, 1));
                FileHandle::lend_memory(&mut file, |file| {
                    for (goal, action) in [(saved, GoalAction::Save), (loaded, GoalAction::Load)] {
                        file.set_position(0, 0, false).unwrap();
                        let (kind, call) = goal_obj::GoalCall::queue_entry(TEST_GOAL_OWNER, goal, action, &world);
                        assert_eq!(kind, GOAL_HEAL_UNIT);
                        assert_eq!(call.archive_in(TEST_GOAL_OWNER, file, (0, minor), &mut world), 0);
                    }
                    let end = file.length().unwrap();
                    assert_eq!(file.position().unwrap() as u32, end, "the load reads what the save wrote");
                });
                let goal = world.goals().get(loaded).unwrap();
                let GoalKind::Heal(state) = goal.state else { panic!() };
                assert_eq!(
                    goal_obj::goal_base_in(&world, loaded).map(GoalBase::from),
                    Some(if whole { base } else { fresh })
                );
                let (id, elapsed) = if target { (41, 640) } else { (0, 0) };
                let location = if whole { heal.location } else { [0; 3] };
                assert_eq!(
                    state,
                    EeCombatHealGoal { target: None, saved: std::num::NonZeroU32::new(id), elapsed, location }
                );
            }
        }
    }

    #[test]
    fn body_load_starts_from_the_live_state_after_base_field_callbacks() {
        let mut arena = Goals::new();
        let id = arena.alloc(GOAL_LOCATION, true, 0);
        let handle = id;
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
