//! `EEComplexUnit`'s world bodies over its members (the units' lane, round 7; were EEComplexUnit.cpp): the condition
//! target, the unit swaps, the sight's move, passability, reach and continents, the area tile and the nearest town, the
//! move to a location, growth, the area effects, the squadron goals, the build queue's pop, fanaticism, the held units,
//! contacts and the reference-counted links.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

mod contacts;
mod effects;
mod links;
mod release;
mod travel;
mod worksites;

use super::cu_transition::{Pause, UnitTransition};
use crate::astar::cm_query::PathRegion;
use crate::ids::{GoalId, PlayerHandle, TownHandle, UnitHandle};
use crate::tech::area_effect::{EeAreaEffectList, UnitEffectList};
use crate::tech::area_records::AreaLinks;
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::{Domains, EEUnitCategory};
use crate::units::cu_body::*;
use crate::units::cu_life::*;
use crate::units::cu_records::{Change, ClassField, Field, FinalRelease, FloatField, Link, LinkedUnit, Query};
use crate::units::rec::UnitRef;
use crate::world::graphic_effects::GraphicEffectId;
use ee_data::known;
use std::ops::ControlFlow;

pub use contacts::clear_contacts;
#[cfg(not(test))]
pub(crate) use contacts::clear_loaded_contacts;
#[cfg(not(test))]
pub(super) use contacts::ContactChange;
pub(super) use contacts::ContactDrain;
#[cfg(not(test))]
pub(super) use effects::graphic_in;
#[cfg(test)]
pub(crate) use effects::matching_graphic;
#[cfg(test)]
use effects::{collection, next_effect};
pub(super) use effects::{get_effect, EffectWork, UnitEffects};
pub use effects::{immunity_graphic, make_area_effects};
pub(crate) use effects::{immunity_graphic_in, PendingAreaIcon};
#[cfg(not(test))]
pub(super) use links::replace_link;
#[cfg(not(test))]
pub(crate) use links::return_to_base;
pub use links::{release_conversion_effect, set_blocking_unit, set_holder, set_home_base, set_last_resource};
pub(super) use links::{set_link, AttachedEffect, LinkChange, PendingLink};
#[cfg(test)]
pub use release::{release_held, release_held_units};
pub(super) use release::{HeldRelease, ReleasePause, UnitRelease};
#[cfg(test)]
pub(super) use release::{HolderCleanup, HolderPhase};
#[cfg(test)]
pub(super) use travel::find_nearest_town_with_capture;
#[cfg(test)]
use travel::TileReach;
pub use travel::{can_reach_tile, find_nearest_town, is_on_other_continent_than};
pub(crate) use travel::{different_planet, Continent};
#[cfg(test)]
pub use travel::{find_area_tile, is_on_other_continent, PlanetDestination};
pub(super) use travel::{is_passable_by, NearestTown};
#[cfg(not(test))]
pub(super) use worksites::drain_build_targets;
#[cfg(test)]
use worksites::BuildDrain;
pub use worksites::{clear_build_targets, BuildQueueStep};
pub(super) use worksites::{clear_production, TargetDrain};

/// the sight's off-map tile
/// the walk and swim animations
pub(super) const ANIMATION_WALK: i64 = 2;
pub(super) const ANIMATION_SWIM: i64 = 0xd;

struct S<'h, H: CuHost + ?Sized> {
    h: &'h mut H,
    unit: Option<UnitHandle>,
}

#[cfg(test)]
fn bits(v: f32) -> i64 {
    i64::from(v.to_bits())
}

/// `GetConditionTarget()`: the last attacker while it still attacks this unit (in reach with a clear line, or a
/// ground attack covering it); otherwise it is forgotten. The attacker or 0.
pub fn condition_target<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    use super::cu_records::{LastAttack, ShootsOverWalls, Threat};
    match h.read_record(unit, LastAttack, sim_world) {
        Threat::None => return None,
        Threat::Ground(last) => return Some(last),
        Threat::Direct(last)
            if h.in_reach_of(unit, Some(last), sim_world)
                && (h.read_record(unit, ShootsOverWalls, sim_world)
                    || !h.line_from_blocked([unit, Some(last)], sim_world)) =>
        {
            return Some(last)
        }
        Threat::Direct(_) | Threat::Forget => {}
    }
    release_links(h, unit, &[LinkSlot::LastAttacker], sim_world);
    h.read_record(unit, LinkedUnit::LastAttacker, sim_world)
}

/// `ReplaceUnit(old, new)`: the old unit in the cargo replaced (references moved, the new one's container this
/// unit), and this unit relinked to the new one if the old one was its previous part.
#[cfg(test)]
pub fn replace_unit<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    old: Option<UnitHandle>,
    new: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    let s = &mut S { h, unit };
    let mut i = s.h.read_record(s.unit, Query::CargoCount, sim_world) - 1;
    while i >= 0 {
        if s.h.read_record(s.unit, LinkedUnit::Cargo(i as u32 as usize), sim_world) != old {
            i -= 1;
            continue;
        }
        s.h.cargo_dereference_at(s.unit, i, sim_world);
        s.h.write_record(s.unit, Change::Link(Link::CargoAt(i as usize), new), sim_world);
        s.h.reference_other(s.unit, new, sim_world);
        let container = s.h.read_peer(s.unit, new, LinkedUnit::Container, sim_world);
        if container != unit {
            if container.is_some() {
                s.h.dereference(s.unit, container, sim_world);
            }
            s.h.write_peer(s.unit, new, Change::Link(Link::Container, s.unit), sim_world);
            s.h.reference_unit(s.unit, sim_world);
        }
        break;
    }
    if s.h.read_record(s.unit, LinkedUnit::PreviousPart, sim_world) == old {
        s.h.relink_inactive_part(s.unit, new, sim_world);
    }
}

/// A replacement can rewrite the current slot, append goals or remove
/// an entire queue. Retain the indices and the goal's identity, never a
/// reference into a queue, across that callback.
#[derive(Default)]
struct ReplacementWalk {
    queue: usize,
    index: usize,
    pair: usize,
    previous: Option<Option<GoalId>>,
}

trait ReplacementQueues {
    fn count(&mut self) -> usize;
    fn goal(&mut self, slot: (usize, usize)) -> Option<Option<GoalId>>;
    fn changed(&mut self, slot: (usize, usize), goal: Option<GoalId>) -> bool;
}

impl ReplacementQueues for Option<&crate::world::Unit> {
    fn count(&mut self) -> usize {
        self.map_or(0, |u| u.goal_queue_count())
    }
    fn goal(&mut self, (queue, index): (usize, usize)) -> Option<Option<GoalId>> {
        self.as_ref()?.owned_goal_queue(queue)?.goal(index)
    }
    fn changed(&mut self, (queue, index): (usize, usize), goal: Option<GoalId>) -> bool {
        self.and_then(|u| u.owned_goal_queue(queue)).is_some_and(|q| q.goal(index) != Some(goal))
    }
}

#[cfg(test)]
impl<H: CuHost + ?Sized> ReplacementQueues for (&mut H, Option<UnitHandle>, &mut crate::World) {
    fn count(&mut self) -> usize {
        self.0.goal_queue_count(self.1, self.2)
    }
    fn goal(&mut self, (queue, index): (usize, usize)) -> Option<Option<GoalId>> {
        (index < self.0.queue_goal_count(self.1, queue, self.2))
            .then(|| self.0.queue_goal_at(self.1, (queue, index), self.2))
    }
    fn changed(&mut self, slot: (usize, usize), goal: Option<GoalId>) -> bool {
        self.0.goal_changed(self.1, goal, slot, self.2)
    }
}

/// The old unit and the one that takes its place.
type UnitPair = (Option<UnitHandle>, Option<UnitHandle>);

impl ReplacementWalk {
    fn next(&mut self, mut queues: impl ReplacementQueues, pairs: &[UnitPair]) -> Option<(Option<GoalId>, UnitPair)> {
        if let Some(goal) = self.previous.take() {
            if !queues.changed((self.queue, self.index), goal) && self.pair < pairs.len() {
                let pair = pairs[self.pair];
                self.pair += 1;
                self.previous = Some(goal);
                return Some((goal, pair));
            }
            self.index += 1;
        }
        while self.queue < queues.count() {
            if let Some(goal) = queues.goal((self.queue, self.index)) {
                self.previous = Some(goal);
                self.pair = 1;
                return Some((goal, pairs[0]));
            }
            self.queue += 1;
            self.index = 0;
        }
        None
    }
}

/// Advance from each player-owned complex unit directly to its first
/// replacement. A goal callback can rewrite the queue and cargo edits may
/// remove the unit, so only keep the handles and walk positions between them.
#[cfg(not(test))]
pub(super) fn replace_player_units(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: crate::ids::PlayerHandle,
    pairs: &[UnitPair],
    sim_world: &mut crate::World,
) -> Option<crate::ids::GroupId> {
    use super::group_obj::GroupRecords;
    use std::ops::ControlFlow::{Break, Continue};
    let mut selection = None;
    let mut previous = None;
    let mut current = None;
    let mut walk = ReplacementWalk::default();
    let mut host = super::cu_body::game::Game::for_owner(owner);
    while let Some(next) = (|world: &crate::World| {
        selection.get_or_insert_with(|| world.selection_pair(player).active);
        if pairs.is_empty() {
            return None;
        }
        let unit = (*current.get_or_insert_with(|| super::player_body::next_complex_unit(world, player, previous)))?;
        let source = super::unit_queries::UnitQueries { unit: Some(unit), class: None }.resolve(world);
        let Some((goal, pair)) = walk.next(source.unit(), pairs) else {
            let cargo = Query::CargoCount.get(world, unit) > 0 || LinkedUnit::Container.get(world, unit).is_some();
            return Some(Break((unit, cargo)));
        };
        let record = super::goal_obj::GoalRecord::in_world(world, goal);
        let call = record.prepare(goal, super::rust_goal::GoalAction::ReplaceUnit).2;
        Some(Continue((unit, call, pair)))
    })(sim_world)
    {
        match next {
            Continue((unit, call, pair)) => call.replace_for(owner, Some(unit), [pair.0, pair.1], sim_world),
            Break((unit, cargo)) => {
                finish_replacement(&mut host, Some(unit), pairs, cargo, sim_world);
                previous = Some(unit);
                current = None;
                walk = ReplacementWalk::default();
            }
        }
    }
    selection.expect("player selection sampled before replacement")
}

#[cfg(test)]
/// `ReplaceUnits(pairs)`: the replaced units (old -> new) swapped in the goals, the cargo and parts, and the build
/// queue. Each build target uses the first matching pair.
pub fn replace_units<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    pairs: &[UnitPair],
    sim_world: &mut crate::World,
) {
    if pairs.is_empty() {
        return;
    }
    let mut walk = ReplacementWalk::default();
    let cargo = {
        while let Some((goal, pair)) = walk.next((&mut *h, unit, &mut *sim_world), pairs) {
            h.goal_replace(unit, goal, pair, sim_world);
        }
        h.read_record(unit, Query::CargoCount, sim_world) > 0
            || h.read_record(unit, LinkedUnit::Container, sim_world).is_some()
    };

    finish_replacement(h, unit, pairs, cargo, sim_world);
}

fn finish_replacement<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    pairs: &[UnitPair],
    cargo: bool,
    sim_world: &mut crate::World,
) {
    if cargo {
        for &(old, new) in pairs {
            #[cfg(not(test))]
            if (super::cu_cargo::CargoTransfer::Relink { old, new }).run(h.world_owner(), unit, sim_world) {
                h.relink_inactive_part(unit, new, sim_world);
            }
            #[cfg(test)]
            replace_unit(h, unit, old, new, sim_world);
        }
    }
    let mut targets = Vec::new();
    loop {
        let target = pop_build_target(h, unit, sim_world);
        if target.is_none() {
            break;
        }
        targets.push(target);
    }
    for mut target in targets {
        for &(old, new) in pairs {
            if old == target {
                target = new;
                break;
            }
        }
        h.add_build_target_unit(unit, target, sim_world);
    }
}

/// A dead unit adds the new footprint before clearing the old one.
/// Delivering the first change can replace the player or unit, so only
/// retain the old coordinates for the second lookup.
pub(super) enum SightChange {
    Toggle {
        at: Option<(u32, u32)>,
        on: bool,
    },
    /// `None`: off the map
    Move {
        from: Option<(i32, i32)>,
        to: Option<(i64, i64)>,
    },
}

#[derive(Debug, PartialEq)]
pub(super) enum SightPlan {
    Circle { player: Option<PlayerHandle>, path: [f32; 5] },
    Footprint { at: Option<(u32, u32)>, on: bool, remove: Option<(u32, u32)> },
}

impl SightChange {
    pub(super) fn plan(self, world: &crate::World, unit: Option<UnitHandle>) -> Option<SightPlan> {
        let (from, to) = match self {
            Self::Toggle { at, on } => return Some(SightPlan::Footprint { at, on, remove: None }),
            Self::Move { from, to } => (from, to),
        };
        let (player, radius) = super::uu_cases::View(world).sight_source(unit)?;
        let old = from.map(|(x, y)| (x as u32, y as u32));
        let new = to.map(|(x, y)| (x as u32, y as u32));
        let (from, to) = match (from, to) {
            (Some(from), Some(to)) => (from, to),
            (None, Some(_)) => return Some(SightPlan::Footprint { at: new, on: true, remove: None }),
            (Some(_), None) => return Some(SightPlan::Footprint { at: old, on: false, remove: None }),
            (None, None) => return None,
        };
        if Query::HitPoints.get(world, unit) <= 0 {
            return Some(SightPlan::Footprint { at: new, on: true, remove: old });
        }
        let size = Query::Class(ClassField::TileSize).get(world, unit);
        let offset = if size > 1 { size as i32 as f32 * 0.5 } else { 0.5 };
        let path = [
            from.0 as f32 + offset,
            from.1 as f32 + offset,
            to.0 as i32 as f32 + offset,
            to.1 as i32 as f32 + offset,
            radius,
        ];
        Some(SightPlan::Circle { player, path })
    }
}

/// A changed tile only affects waypoint height for fliers and the SP15.
pub(super) fn follows_height(mut field: impl FnMut(ClassField) -> i64) -> bool {
    Domains::from_bits(field(ClassField::Domains) as u8).has(Domains::AIR)
        || super::cu_records::unit_type_in(field(ClassField::UnitType)) == Some(known::unit::SP15_SPACE_FIGHTER)
}

/// The old tile and collision decision precede even the fast position write
/// for moves with tile updates disabled.
#[derive(Clone, Copy)]
pub(super) struct ContactMove {
    old_tile: Option<crate::ids::TileHandle>,
    moved: bool,
}
impl ContactMove {
    fn start(
        step: &mut super::step::UnitStep<'_>,
        to: Option<(i64, i64)>,
        update: bool,
    ) -> (Self, Option<super::eu_body::MoveOrigin>) {
        let row = step.key.and_then(|id| step.world.units().get(id));
        let old_tile = super::rec::tile_of(step.world, row.and_then(|u| u.rts.tile));
        let moved =
            row.is_some_and(|u| u.complex.is_collidable != 0 && to != u.rts.tile_xy.map(|xy| xy.map(i64::from).into()));
        let origin = super::eu_body::begin_move(step.world, step.unit(), to, update);
        (Self { old_tile, moved }, origin)
    }
}

#[cfg(not(test))]
fn swim_animation(world: &crate::World, unit: Option<crate::ids::UnitId>) -> Option<(bool, i64)> {
    let unit = world.units().get(unit?)?;
    Some((super::pm_host::swim_state(world, unit)?, i64::from(unit.complex.animation)))
}
#[cfg(not(test))]
impl ContactMove {
    fn after_contacts(self, step: super::step::UnitStep<'_>) -> Option<(bool, i64)> {
        let (unit, key) = (step.handle, step.key);
        let world = step.world;
        if self.moved {
            super::cu_body::find_contacts_in(world, unit);
        }
        let position = key.and_then(|id| world.units().get(id)?.rts.tile);
        let tile = super::rec::tile_of(world, position);
        if tile != self.old_tile {
            if let Some((point, _)) = super::waypoints::list_in(world, unit).and_then(|path| path.path_start()) {
                if follows_height(|field| Query::Class(field).get(world, unit)) {
                    let class = super::rec::unit_class_handle_in(world, unit);
                    let height = super::ucn_noted::height_at_in(world, class, unit, point);
                    super::uc_body::UnitEdit::Height(height).apply_in(world, unit);
                }
            }
        }
        swim_animation(world, key)
    }
}

/// Contact release can replace the route. Resolve the live waypoint, flight
/// height and animation together once all contact callbacks have returned.
pub fn move_to_location<H: CuHost + ?Sized>(
    h: &mut H,
    unit: impl Into<UnitRef>,
    x: f32,
    y: f32,
    update: bool,
    sim_world: &mut crate::World,
) {
    let row = unit.into();
    let unit = row.handle;
    #[cfg(test)]
    let old_tile = h.unit_tile(unit, sim_world);
    let tx = h.floor_coordinate(unit, x, sim_world);
    let ty = h.floor_coordinate(unit, y, sim_world);
    // A place off the map has no tile.
    #[cfg(not(test))]
    let to =
        crate::world::unit_fields::EeUnitsRtsUnitFields::tile_from_numbers(tx, ty).map(|xy| xy.map(i64::from).into());
    #[cfg(test)]
    let movement = {
        let moved = h.read_record(unit, Query::Collidable, sim_world) != 0
            && (i64::from(tx) != h.read_record(unit, Query::TileX, sim_world)
                || i64::from(ty) != h.read_record(unit, Query::TileY, sim_world));
        h.move_to_update(unit, update, (tx, ty), sim_world);
        ContactMove { old_tile, moved }
    };
    #[cfg(test)]
    if movement.moved {
        clear_contacts(h, unit, sim_world);
        super::cu_body::find_contacts(h, unit, sim_world);
    }
    #[cfg(not(test))]
    let animation = ContactChange::Move { to, update }.run(h.world_owner(), row, None, sim_world);
    #[cfg(test)]
    let animation = {
        h.follow_waypoint(unit, movement.old_tile, sim_world);
        h.swim_animation(unit, sim_world)
    };
    match animation {
        Some((false, ANIMATION_WALK)) => h.set_animation_state(unit, ANIMATION_SWIM, sim_world),
        Some((true, ANIMATION_SWIM)) => h.set_animation_state(unit, ANIMATION_WALK, sim_world),
        _ => {}
    }
}

impl super::step::UnitStep<'_> {
    /// Update growth, model scale and the collision radius (minimum 0.05).
    pub(crate) fn grow(self, scale: f32) {
        use super::cu_records::RecordQuery;
        let Some(id) = self.key else { return };
        if scale == 1. && FloatField::Growth.resolve(self.world, self.handle) == 1. {
            return;
        }
        let model_scale = FloatField::Scale.resolve(self.world, self.handle);
        let sphere = FloatField::InnerSphere.resolve(self.world, self.handle);
        let Some(unit) = self.world.units_mut().get_mut(id) else { return };
        unit.complex.growth = scale;
        if scale >= 1. {
            unit.physical_model.scale = model_scale;
            unit.complex.collision_radius = sphere;
        } else {
            unit.physical_model.scale = model_scale * scale;
            if sphere > 0. {
                let radius = sphere * scale;
                unit.complex.collision_radius = if radius < 0.05 { 0.05 } else { radius };
            }
        }
    }
}

#[cfg(test)]
pub fn set_growth<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, scale: f32, sim_world: &mut crate::World) {
    let s = &mut S { h, unit };
    if scale == 1.0 && s.h.read_record(s.unit, FloatField::Growth, sim_world) == 1.0 {
        return;
    }
    s.h.write_record(s.unit, Change::Field(Field::Growth(scale)), sim_world);
    if scale >= 1.0 {
        let model_scale = s.h.read_record(s.unit, FloatField::Scale, sim_world);
        s.h.edit_unit(unit, crate::units::uc_body::UnitEdit::ModelScale(model_scale), sim_world);
        let sphere = s.h.read_record(s.unit, FloatField::InnerSphere, sim_world);
        s.h.write_record(s.unit, Change::Field(Field::CollisionRadius(sphere)), sim_world);
    } else {
        let model_scale = s.h.read_record(s.unit, FloatField::Scale, sim_world) * scale;
        s.h.edit_unit(unit, crate::units::uc_body::UnitEdit::ModelScale(model_scale), sim_world);
        if s.h.read_record(s.unit, FloatField::InnerSphere, sim_world) > 0.0 {
            let radius = s.h.read_record(s.unit, FloatField::InnerSphere, sim_world)
                * s.h.read_record(s.unit, FloatField::Growth, sim_world);
            s.h.write_record(s.unit, Change::Field(Field::CollisionRadius(radius)), sim_world);
            if s.h.read_record(s.unit, FloatField::Radius, sim_world) < 0.05 {
                s.h.write_record(s.unit, Change::Field(Field::CollisionRadius(0.05)), sim_world);
            }
        }
    }
}

/// Freeze the queue range before the first goal callback.
#[derive(Clone, Copy)]
struct SquadronQueues;

impl super::cu_records::RecordQuery for SquadronQueues {
    type Value = std::ops::RangeInclusive<i64>;

    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> Self::Value {
        let power = known::civ_power::PARATROOPERS;
        let extra = super::player_civ::has_power_in(world, super::player_units::Roster::OwnerOf(unit), power);
        1..=3 + i64::from(extra)
    }

    #[cfg(test)]
    fn recorded(self, _: Option<u64>, mut read: impl FnMut(super::cu_records::Trace, u64, i64) -> i64) -> Self::Value {
        let extra = read(super::cu_records::Trace::HasParatroopers, 0, 0) != 0;
        1..=3 + i64::from(extra)
    }
}

/// `QueueSquadronGoals(goal, clone)`: the goal (or clones of it) queued on the squadron queues.
pub fn queue_squadron_goals<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    goal: Option<GoalId>,
    clone: bool,
    sim_world: &mut crate::World,
) {
    let s = &mut S { h, unit };
    for i in s.h.read_record(s.unit, SquadronQueues, sim_world) {
        let g = if !clone && i <= 1 { goal } else { s.h.goal_clone(s.unit, goal, sim_world) };
        if s.h.queued_goal(s.unit, i, sim_world).is_some() {
            s.h.queue_goal(s.unit, (g, i), sim_world);
        } else {
            s.h.set_goal(s.unit, g, (false, i), sim_world);
        }
    }
}

/// `SetSquadronGoals(goal, clone)`: the squadron queues' goals replaced by the goal or clones of it.
pub fn set_squadron_goals<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    goal: Option<GoalId>,
    clone: bool,
    sim_world: &mut crate::World,
) {
    for i in h.read_record(unit, SquadronQueues, sim_world) {
        clear_goals(h, unit, i, sim_world);
        let s = &mut S { h: &mut *h, unit };
        s.h.clear_goal_queue(s.unit, i as usize, sim_world);
        if !clone && i <= 1 {
            s.h.set_goal(s.unit, goal, (false, i), sim_world);
        } else {
            let g = s.h.goal_clone(s.unit, goal, sim_world);
            s.h.set_goal(s.unit, g, (false, i), sim_world);
        }
    }
}

mod area_collect;
#[cfg(not(test))]
pub(crate) use area_collect::Cursor as GeneratedEffects;

/// `PopBuildTarget()`: the citizen's build queue popped until a still-valid unit comes out (0 when it runs out).
pub fn pop_build_target<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    #[cfg(not(test))]
    {
        drain_build_targets(h.world_owner(), super::step::StepUnit::Handle(unit), TargetDrain::Pop, sim_world)
    }
    #[cfg(test)]
    loop {
        let (target, valid) = (h.read_record(unit, Query::TargetCount, sim_world) > 0).then(|| {
            let target = h.read_record(unit, LinkedUnit::BuildTarget(0), sim_world);
            h.write_record(unit, Change::Field(Field::RemoveTarget(0)), sim_world);
            (target, h.read_peer(unit, target, Query::Valid, sim_world) != 0)
        })?;
        h.dereference(unit, target, sim_world);
        if valid && target.is_some() {
            return target;
        }
    }
}

impl super::step::UnitStep<'_> {
    /// Remove the entry before releasing its holder. Even a stale link must
    /// leave the queue, and popping the last entry keeps the shift flag.
    fn pop_target(&mut self) -> Option<(Option<UnitHandle>, bool)> {
        let queue = &mut self.world.units_mut().get_mut(self.key?)?.complex.citizen_build_queue;
        if queue.is_empty() {
            return None;
        }
        let target = queue.remove(0).and_then(|id| self.world.units().get(id));
        Some(target.map_or((None, false), |unit| (unit.key(), unit.rts.is_valid)))
    }
}

/// Spend health and start the fanaticism timer during member admission.
/// If the selected unit needs an icon refresh, tint it after that callback.
pub(crate) fn go_fanatic(
    world: &mut crate::World,
    unit: Option<UnitHandle>,
) -> Option<crate::world::ui_posts::IconRefresh> {
    use ee_data::world_constants::EEWorldConstant;
    let key = world.units().id_of_handle(unit)?;
    if world.units().get(key)?.complex.cloaked != 0 {
        return None;
    }
    let rule = world.data.entry(EEWorldConstant::kWorldFanaticism as u32);
    let time = world.simulation_time_ms();
    let record = world.units_mut().get_mut(key)?;
    record.complex.cloaked = time.wrapping_add(rule.long_value as u32);
    let points = ((1.0 - rule.float_value) * record.unit.hit_points as f32) as i32;
    if let Some(ui) = super::eu_body::set_points_in(world, unit, i64::from(points.max(1))) {
        return Some(ui);
    }
    super::uc_body::UnitEdit::Tinted(true).apply_in(world, unit);
    None
}

/// `CanDelete()`: whether the unit may be deleted (a built unit of the citizen tech's types not with one capitol).
pub fn can_delete(world: &crate::World, unit: Option<UnitHandle>) -> bool {
    Query::Deletable.get(world, unit) != 0
        && !(unit.is_some_and(|unit| super::tech_cases::citizen_tech_has_type(world, unit))
            && Query::Built.get(world, unit) != 0
            && Query::Capitols.get(world, unit) == 1)
}

impl super::step::UnitStep<'_> {
    /// An explicit holder can differ from the unit's own reciprocal link.
    /// Remove only the first match and defer any destructor until after removal.
    pub(crate) fn detach_held(
        self,
        holder: Option<Option<UnitHandle>>,
    ) -> (bool, Option<super::cu_records::FinalRelease>) {
        let holder = holder.unwrap_or_else(|| LinkedUnit::Holder.get(self.world, self.handle));
        let index = Query::FindHeld(self.handle).get(self.world, holder);
        let Ok(index) = usize::try_from(index) else { return (false, None) };
        super::step::UnitStep::for_tick(self.world, holder).change(Change::Field(Field::RemoveHeld(index)));
        (true, super::cu_records::FinalRelease::take(self.world, self.handle))
    }
}

/// `SetPatrolGroup(group)`: the unit's patrol group (reference counted).
pub fn set_patrol_group<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    group: Option<crate::ids::PatrolGroupId>,
    sim_world: &mut crate::World,
) {
    #[cfg(not(test))]
    if let Some(unit) = unit {
        super::patrol_group::relink_point(h.world_owner(), unit, group, sim_world);
    }
    #[cfg(test)]
    {
        let old = crate::ids::PatrolGroupId::tagged(h.read_record(unit, Query::PatrolGroup, sim_world) as u64);
        if let Some(old) = old {
            h.patrol_dereference(unit, old, sim_world);
        }
        h.write_record(unit, Change::PatrolGroup(group), sim_world);
    }
}

/// `FindPassenger(id)`: the cargo unit of an id, or 0.
pub fn find_passenger<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    id: i64,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    h.read_record(unit, LinkedUnit::Passenger(id), sim_world)
}

/// `UnloadCargoByID(id, location)`: the cargo unit of an id unloaded at the location; what `UnloadCargoAt` answers,
/// or 0.
pub fn unload_cargo_by_id<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    id: i64,
    location: &[[f32; 4]; 4],
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    #[cfg(not(test))]
    {
        super::cu_cargo::unload_by_id(h.world_owner(), unit, id, location, sim_world)
    }
    #[cfg(test)]
    {
        let index = h.read_record(unit, Query::PassengerIndex(id), sim_world);
        if index < 0 {
            None
        } else {
            h.unload_cargo_at_index(unit, index, location, sim_world)
        }
    }
}

/// The timer and its source stats belong to the same unit generation.
/// Publish the cached table range before the random draw can reenter.
pub(crate) struct Reload {
    owner: Option<crate::ids::UnitId>,
    time: i32,
    limits: (f32, f32),
    check_high: bool,
}

pub(crate) struct ReloadTimer {
    owner: Option<crate::ids::UnitId>,
    timer: i32,
    check_high: bool,
}

impl ReloadTimer {
    /// Commit only to the generation that supplied the timer. A draw can also
    /// change the firing mode, so sample it again before the second draw.
    pub(crate) fn commit(self, step: &mut super::step::UnitStep<'_>) -> Option<Reload> {
        step.change(Change::ReloadTimer { owner: self.owner, timer: self.timer });
        if self.check_high && crate::combat::world::high_shot(step.world, step.handle) {
            Reload::prepare(step, crate::combat::world::ReloadSource::HighShot, Reload::range)
        } else {
            None
        }
    }
}

impl Reload {
    pub(crate) fn range(data: &ee_data::tables::SimulationData) -> (f32, f32) {
        use ee_data::world_constants::EEWorldConstant as W;
        let row = data.entry(W::kWorldReloadTimeRandomRange as u32);
        (row.float_value, row.float_value2)
    }

    pub(crate) fn prepare(
        step: &mut super::step::UnitStep<'_>,
        source: crate::combat::world::ReloadSource,
        range: impl FnOnce(&ee_data::tables::SimulationData) -> (f32, f32),
    ) -> Option<Self> {
        use crate::combat::{store, world::ReloadSource};
        let (time, check_high) = match source {
            ReloadSource::Goal(time) => (time, false),
            _ => {
                let unit = store::unit_of_in(step.world, step.handle).unwrap_or_default();
                // An ordinary shot with time still on its clock skips the
                // first draw. Its high-shot check needs no new borrow.
                let source = if matches!(source, ReloadSource::Expired) && unit.reload_timer != 0 {
                    if !crate::combat::world::high_shot(step.world, step.handle) {
                        return None;
                    }
                    ReloadSource::HighShot
                } else {
                    source
                };
                let time = source.duration(unit.reload_timer, || {
                    store::stats_of_in(step.world, unit.stats).map_or(0, |stats| stats.reload_time)
                })?;
                (time, matches!(source, ReloadSource::Expired))
            }
        };
        let data = &step.world.data;
        let limits = *step.world.reload_range.get_or_insert_with(|| range(data));
        Some(Self { owner: step.key, time, limits, check_high })
    }

    pub(crate) fn sampled(self, draw: f32) -> ReloadTimer {
        let (min, max) = self.limits;
        let factor = draw * (max - min) + min;
        let timer = ee_base::math::um::lrintf(factor * self.time as f32);
        ReloadTimer { owner: self.owner, timer, check_high: self.check_high }
    }
}

#[cfg(test)]
#[path = "cu_world_tests.rs"]
mod tests;
