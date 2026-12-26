//! Goal behavior shared by movement, gathering, building and combat.
//! Goals run in their owning arena. Presentation requests are published as world outputs.

use crate::save_versions::{SaveFeature, SaveVersion};
mod actions;
mod build_unit;
mod cargo;
mod casts;
mod gathering;
mod sites;

use crate::game_ids::EECalamityEnum as Calamity;
use crate::game_ids::ResourceType;
use crate::ids::CalamityId;
use crate::ids::TechnologyId;
use crate::ids::{ClassId, FamilyId};
use crate::ids::{GoalId, PatrolGroupId, PlayerHandle, UnitClassHandle, UnitHandle};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitGoalKind;
use crate::unit_ids::{EEUnitCategory, EEUnitTriggerID};
use crate::units::uc_body::UnitEdit;
use crate::units::{
    goal_obj::{self, GoalFile},
    goals,
};
use ee_data::known;

use crate::tech::calamity_class::TargetKind;
use crate::units::build::{BuildHost, WorkSite};
use crate::units::calamity::{CalamityHost, CastClass};
use crate::units::explore::ExploreHost;
use crate::units::gather::{GatherHost, GatherUnit};
use crate::units::load::{LoadClass, LoadHost, LoadUnit};
use crate::units::patrol::PatrolHost;
use crate::units::unload::{Carrier, Departure, UnloadHost};

pub(super) use actions::{run_goal_in, run_record_in};
pub use actions::{GoalAction, GoalArgs};
#[cfg(not(test))]
pub(crate) use build_unit::class_drop_site;
pub use build_unit::EeUnitsBuildUnit;
pub(super) use build_unit::{
    build_unit_in, building_node_in, building_technology_in, player_human_in, work_outer_in, work_site_in,
};
use build_unit::{distance_squared_2d, inner_sphere, read_unit_for, same_player_in, transport_kind};
pub(super) use cargo::{carrier_in, load_class_in, restore_carrier_in, saved_complex};
pub(super) use casts::{replacement_for, StorageAction, StorageRequest};
#[cfg(test)]
use casts::{BeginCastStep, CastAim, PendingCast};
pub(super) use gathering::{is_naval_citizen, resource_in_reach};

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
                    step.notice_foreign(target);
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
                    Self::claim(goal, state, search.run(owner, Some(unit), sim_world))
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
                                    Facing::Square(square) => {
                                        cu_more::face_toward_square(game, Some(unit), square, sim_world)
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
                                create_from_slot(
                                    owner,
                                    known::unit::RES_EAGLE,
                                    tree.tile,
                                    crate::ids::PlayerId::GAIA,
                                    sim_world,
                                )
                                .unwrap_or_else(|| {
                                    create_unit(
                                        owner,
                                        None,
                                        None,
                                        tree.tile,
                                        crate::ids::PlayerId::GAIA,
                                        false,
                                        sim_world,
                                    )
                                })
                            };
                            #[cfg(test)]
                            let handle = None;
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
    /// a unit's `unit_id`, `tile_x`/`tile_y`, `is_valid`, its command's type (0: none)
    fn unit_id(&mut self, unit: UnitHandle, sim_world: &crate::World) -> u32;
    fn unit_tile(&mut self, unit: UnitHandle, sim_world: &crate::World) -> (i64, i64);
    fn unit_valid(&mut self, unit: UnitHandle, sim_world: &crate::World) -> bool;
    fn unit_command(&mut self, unit: UnitHandle, sim_world: &crate::World) -> EEUnitActionID;
    /// the goal's `SetPathAttempts(0)`; the unit's `StartAction(a)` and its class's `ActionChanged`
    fn reset_path_attempts(&mut self, goal: GoalId, sim_world: &mut crate::World);
    fn start_action(&mut self, unit: UnitHandle, action: EEUnitActionID, sim_world: &mut crate::World);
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
    fn new_goal(&mut self, kind: EEUnitGoalKind, arg: bool, sim_world: &mut crate::World) -> GoalId;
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
}

/// `EEUnitGoal::EvaluateCondition`
pub fn base_condition(event: EEUnitTriggerID) -> bool {
    event == EEUnitTriggerID::kTriggerUnitFacingNotRequired
}

/// Shared scalar results from goal requests.
#[derive(Default)]
pub struct EeUnitsGoalIo {
    pub i: [i64; 8],
    pub f: [f32; 8],
    /// The goal made by [`GoalAction::Clone`].
    pub goal: Option<GoalId>,
}

/// What a goal's operation reads or writes beside the world. The goal borrows it only for the operation.
pub trait GoalContext {
    /// Adds to the out-of-sync dump.
    fn append(&self, text: &str);
    /// The saved game's file. Only a goal's load and save have one.
    fn file(&self) -> std::cell::RefMut<'_, ee_base::fs::GameFile>;
}

/// A goal's load or save: its file.
pub(crate) struct GoalArchive<'f>(std::cell::RefCell<&'f mut ee_base::fs::GameFile>);

impl<'f> GoalArchive<'f> {
    pub(crate) fn new(file: &'f mut ee_base::fs::GameFile) -> Self {
        Self(std::cell::RefCell::new(file))
    }
}

impl GoalContext for GoalArchive<'_> {
    fn append(&self, _: &str) {}
    fn file(&self) -> std::cell::RefMut<'_, ee_base::fs::GameFile> {
        std::cell::RefMut::map(self.0.borrow_mut(), |file| &mut **file)
    }
}

/// The per-command out-of-sync dump buffer.
#[derive(Debug, Default)]
pub struct EeUnitsGoalContext {
    pub dump: std::cell::RefCell<String>,
}

/// Per-operation serialization and diagnostic buffers.
#[derive(Default)]
pub struct EeUnitsGoalHost {
    pub context: EeUnitsGoalContext,
}

impl GoalContext for EeUnitsGoalHost {
    fn append(&self, text: &str) {
        self.context.dump.borrow_mut().push_str(text);
    }
    fn file(&self) -> std::cell::RefMut<'_, ee_base::fs::GameFile> {
        unreachable!("only a goal's load and save have a file")
    }
}

/// The base goal's action, flags, ID, times, number of attempted paths and whether its path's end made it inactive.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GoalBase {
    pub action: EEUnitActionID,
    pub b1c: bool,
    pub id: u32,
    pub b1d: bool,
    pub start_time: u32,
    pub creation_time: u32,
    pub path_attempts: i32,
    pub inactive: bool,
}

/// `EEUnitGoal::Load` (0x23c6d1): the action, then by version the flags, the id (0 before minor 100 or after a
/// failed read), the start and creation times and the path attempts. Return the first read error. Every read gets the field's value in and
/// takes what the file left in it.
pub fn base_load<H: GoalHost + ?Sized>(h: &mut H, version: SaveVersion, f: &mut GoalBase) -> i32 {
    let has_attempts = version.has(SaveFeature::GoalPathAttempts);
    if !has_attempts {
        f.path_attempts = 0;
    }
    let mut action = f.action as u32;
    let mut result = h.read_u32(&mut action);
    f.action = EEUnitActionID::from_id(action).unwrap_or_default();
    if version <= SaveVersion::minor(14) {
        return result;
    }
    if result == 0 {
        result = h.read_bool(&mut f.b1c);
    }
    // The identifier depends on the minor word alone, even after a major change.
    if version.minor >= 100 && result == 0 {
        result = h.read_u32(&mut f.id);
    } else {
        f.id = 0;
    }
    if version >= SaveVersion::minor(135) {
        if result == 0 {
            result = h.read_bool(&mut f.b1d);
        }
        if result == 0 && version >= SaveVersion::minor(157) {
            result = h.read_u32(&mut f.start_time);
        }
        if result == 0 && version >= SaveVersion::minor(164) {
            result = h.read_u32(&mut f.creation_time);
        }
        if result == 0 && has_attempts {
            result = h.read_i32(&mut f.path_attempts);
        }
        if result == 0 && version.has(SaveFeature::InactiveGoals) {
            result = h.read_bool(&mut f.inactive);
        }
    }
    result
}

/// `EEUnitGoal::Save` (0x23c7bd): the action, flags, id, both times and versioned path attempt count.
pub fn base_save<H: GoalHost + ?Sized>(h: &mut H, version: SaveVersion, f: &GoalBase) -> i32 {
    let mut result = h.write_u32(f.action as u32);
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
    if result == 0 && version.has(SaveFeature::GoalPathAttempts) {
        result = h.write_i32(f.path_attempts);
    }
    if result == 0 && version.has(SaveFeature::InactiveGoals) {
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
    Destroy(EEUnitGoalKind),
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

/// `EEComplexUnit::GetLineOfSight()`: the stats' line of sight and the unit's own.
fn unit_line_of_sight(u: &crate::world::UnitView) -> f32 {
    u.stats().map_or(0.0, |s| s.upgrade().fields.line_of_sight) + u.sight()
}

#[cfg(not(test))]
use crate::units::patrol_group as pg;

/// A goal operation borrows its context and the arena that prepared it.
pub struct OpHost<'a> {
    host: &'a dyn GoalContext,
    owner: &'a dyn crate::world::game_hooks::GameWorld,
}

impl<'a> OpHost<'a> {
    pub(crate) const fn with_owner(
        table: &'a dyn GoalContext,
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
    fn begin_action(&self, unit: UnitHandle, action: EEUnitActionID, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        super::cu_body::start_action(
            &mut super::cu_body::game::Game::for_owner(self.owner),
            unit.into(),
            action,
            sim_world,
        );
        #[cfg(test)]
        let _ = (unit, action);
    }
    fn file(&self) -> std::cell::RefMut<'_, ee_base::fs::GameFile> {
        self.host.file()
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
        read_unit_for(self.owner, unit, |_, u| u.tile_or_far(), sim_world)
    }
    fn unit_valid(&mut self, unit: UnitHandle, sim_world: &crate::World) -> bool {
        read_unit_for(self.owner, unit, |_, u| u.valid(), sim_world)
    }
    fn unit_command(&mut self, unit: UnitHandle, sim_world: &crate::World) -> EEUnitActionID {
        read_unit_for(self.owner, unit, |_, u| u.command_type(), sim_world)
    }
    fn reset_path_attempts(&mut self, goal: GoalId, sim_world: &mut crate::World) {
        GoalUpdate::Attempts { value: 0, explicit_host: true }.apply_for(self.owner, goal, sim_world);
    }
    fn start_action(&mut self, unit: UnitHandle, action: EEUnitActionID, sim_world: &mut crate::World) {
        self.begin_action(unit, action, sim_world);
        super::world::WorldHost::action_changed(self, unit, sim_world);
    }
    fn unit_position(&mut self, unit: UnitHandle, sim_world: &crate::World) -> [f32; 3] {
        super::unit_geom::position_of_for(self.owner, unit, sim_world)
    }
    fn tile_location(&mut self, x: i64, y: i64, sim_world: &crate::World) -> [f32; 3] {
        super::rec::MapSource::Active(None)
            .read(self.owner, |_, map| map.tile_location(x as i32, y as i32), sim_world)
            .flatten()
            .unwrap_or_default()
    }
    fn set_animation(&mut self, unit: UnitHandle, animation: i64, sim_world: &mut crate::World) {
        crate::units::uu_direct::with_game(self.owner, |g| g.set_animation(Some(unit), animation as i32, sim_world));
    }
    fn new_goal(&mut self, kind: EEUnitGoalKind, arg: bool, sim_world: &mut crate::World) -> GoalId {
        goal_obj::goal_new_for(self.owner, kind, arg, sim_world)
    }
    fn file_open(&mut self) -> bool {
        GoalFile::is_open(&mut self.file())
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
}

impl PatrolHost for OpHost<'_> {
    fn release_route(&mut self, group: PatrolGroupId, sim_world: &mut crate::World) {
        #[cfg(test)]
        let _ = group;
        #[cfg(not(test))]
        pg::game_dereference(self.owner, group, sim_world);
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

impl ExploreHost for OpHost<'_> {
    fn nearby_fish(&mut self, unit: UnitHandle, sim_world: &mut crate::World) -> Option<UnitHandle> {
        #[cfg(not(test))]
        {
            // The normal gather search checks ownership of vision, the
            // resource type, remaining stock, space and reachability.
            let range =
                read_unit_for(self.owner, unit, |_, u| super::unit_geom::line_of_sight(u).ceil() as i32 + 2, sim_world);
            ResourceSearch { unit, resource: None, kind: ResourceType::FOOD, taken: &[], farms: false }
                .around(self.owner, unit, range, sim_world)
                .0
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
                let mut tiles: Vec<_> = crate::units::uu_direct::square_ring_tiles(sim_world, [x, y], ring)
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
                        known::unit::W_LIGHTHOUSE_AT_ALEXANDRIA,
                        player,
                        &mut Vec::new(),
                    );
                    #[cfg(test)]
                    u.player_in(world).is_some_and(|p| {
                        p.id() as i32 == player
                            && p.units_in(world).any(|member| {
                                member
                                    .class_in(world)
                                    .is_some_and(|c| c.unit_type() == known::unit::W_LIGHTHOUSE_AT_ALEXANDRIA)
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
                (record, units)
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
            super::uck_kinds::game::current_action(self.owner, Some(unit), true, sim_world);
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

#[cfg(not(test))]
use super::ucn_noted::ResourceSearch;

/// `%08lx` of an `unsigned long`
pub fn hex8(value: u32) -> String {
    format!("{value:08x}")
}

#[cfg(test)]
#[path = "rust_goal_work_site_tests.rs"]
mod work_site_tests;

#[cfg(test)]
#[path = "rust_goal_archive_tests.rs"]
mod archive_tests;
