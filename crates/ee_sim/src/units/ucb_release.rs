//! The buildings' unit bodies over their C++ statements (the units' lane, round 7; were EEUnitClassBuildings.cpp):
//! `BuildingSelectUnitToRelease`, `NavalBuildingSelectUnitToRelease`, `ReleaseUnit` (an air base's, dock's or
//! carrier's exiting unit placed, given its goals and sent off), `BuildingUnitCreated`, `UpdateArmed`,
//! `PriestVirtualB8` (the temple's tick), `BuildingCreateUnit`/`BuildingCreateUnitAt`, the mining and space
//! buildings' creations, `BuildingGetSurroundingTiles`, `EEGetWallPiecePart`. Building-specific operations act on typed snapshots. Queue
//! entries are read again after callbacks, which can change the queues.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::ids::{GoalId, UnitClassHandle, UnitHandle};
use crate::units::uc_body::*;
use crate::units::uc_create::*;
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::GeTransformation;
use ee_base::math::um::{floor, floor_unsigned, um_cos};
use std::f32::consts::{FRAC_PI_2, PI};

const FAMILY_AIRCRAFT: i64 = 5;
const FAMILY_SPACE_FIGHTER: i64 = 0x39;
const FAMILY_BOMBER: i64 = 0x14;
const ACTION_FIND_UNEXPLORED_AREA: u32 = 11002;
const ACTION_TAKEOFF: u32 = 1000;
const ACTION_ATTACK_ENEMY_UNIT: u32 = 2001;
const ACTION_ATTACK_LOCATION: u32 = 2002;
const ACTION_TRACK_ENEMY_UNIT: u32 = 2011;
const ACTION_WAIT_FOR_RELOAD: u32 = 2021;
#[cfg(test)]
const ACTION_UNIT_ROTTING: u32 = 6002;
const ACTION_RESOURCES_ROTTING: u32 = 6001;
const ACTION_CONVERT_ENEMY_UNIT: u32 = 2004;
const UNIT_TYPE_PARATROOPER_PLANE: i64 = ee_data::known::unit::A_PARATROOPER_PLANE as i64;
const UNIT_TYPE_NAVY_YARD: i64 = ee_data::known::unit::B_NAVY_YARD as i64;
const UNIT_TYPE_DOCK: i64 = ee_data::known::unit::B_DOCK as i64;
const UNIT_TYPE_AIRPORT: i64 = ee_data::known::unit::B_AIRPORT as i64;
const UNIT_TYPE_SPACE_DOCK: i64 = ee_data::known::unit::B_SPACE_DOCK as i64;
const UNIT_TYPE_CAMERA_OBJECT: i64 = ee_data::known::unit::X_CAMERA_OBJECT as i64;
const CATEGORY_NAVAL_BUILDING: i64 = 0x15;
const CATEGORY_SPACE_BUILDING: i64 = 0x20;
const CATEGORY_AIRPLANE: i64 = 3;
const CATEGORY_PLANET_SPACESHIP: i64 = 0x22;
/// `kBuildingLift` (a building sits just above the ground)
const BUILDING_LIFT: f32 = 0.001;
/// the yaws of the four map quarters (kQuarterYaws; the exiting unit's by its base's facing)
const FACING_YAWS: [f32; 4] = [0.0, PI, -FRAC_PI_2, FRAC_PI_2];
const HALF_PI: f32 = FRAC_PI_2;

/// Snapshot taken before selecting a passenger or assigning its rally goals.
#[derive(Default, Clone, Copy)]
pub struct Passenger {
    id: i32,
    healed: bool,
    human: bool,
    detached: bool,
    goal: Option<GoalId>,
    family: i64,
    category: i64,
    paratrooper: bool,
    unit_type: i64,
}
#[derive(Default, Clone, Copy)]
pub struct Exit {
    id: u32,
    traffic: i32,
    facing: u32,
    category: i64,
    unit_type: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Rally {
    Attack,
    Explore,
    Location,
    #[default]
    Other,
}

pub trait BuildingActions: UcbRust + TickHost {
    #[cfg(not(test))]
    fn attach_mine(&mut self, mine: Option<UnitHandle>, origin: [i32; 2], size: i32, sim_world: &mut crate::World);
    #[cfg(test)]
    fn try_mine(&mut self, mine: Option<UnitHandle>, other: Option<UnitHandle>) -> bool;
    fn return_to_base(&mut self, unit: Option<UnitHandle>, cargo: Option<UnitHandle>, sim_world: &mut crate::World);
    /// Returns whether regeneration should run after any healing work.
    #[cfg(test)]
    fn update_healing(&mut self, class: Option<UnitClassHandle>, unit: Option<UnitHandle>) -> bool;
}

pub trait UcbRust {
    #[cfg(test)]
    fn select_passenger(
        &mut self,
        unit: Option<UnitHandle>,
        naval: bool,
        sim_world: &mut crate::World,
    ) -> Option<Departure>;
    #[cfg(test)]
    fn passenger(&self, cargo: Option<UnitHandle>) -> Passenger;
    #[cfg(test)]
    fn clear_orders(&mut self, cargo: Option<UnitHandle>, refresh: bool);
    #[cfg(test)]
    fn queued_order(&self, unit: Option<UnitHandle>, slot: (usize, usize)) -> Option<RallyOrder>;
    #[cfg(test)]
    fn alive(&self, target: Option<UnitHandle>) -> bool;
    fn unload_goal(&mut self, cargo: Option<UnitHandle>, at: [i32; 2], sim_world: &mut crate::World) -> GoalId;
    #[cfg(test)]
    fn exit(&self, unit: Option<UnitHandle>) -> Exit;
    #[cfg(test)]
    fn position_passenger(
        &mut self,
        unit: Option<UnitHandle>,
        id: u32,
        matrix: &mut GeTransformation,
        position: &mut [f32; 3],
    );
    fn unload(
        &mut self,
        unit: Option<UnitHandle>,
        id: u32,
        location: &GeTransformation,
        yaw: f32,
        sim_world: &mut crate::World,
    ) -> (Option<UnitHandle>, ReleaseOrders);
    fn set_home(&mut self, cargo: Option<UnitHandle>, base: u64, sim_world: &mut crate::World);
    fn clear_built(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn finish_building(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    );
    #[cfg(test)]
    fn quarter(&mut self, at: [i32; 2]) -> i32;
    #[cfg(test)]
    fn runway(&mut self, unit: Option<UnitHandle>) -> ([i32; 2], i32);
    #[cfg(test)]
    fn base_surrounding(
        &mut self,
        objects: (Option<UnitClassHandle>, Option<UnitHandle>),
        tiles: &mut Vec<[i32; 2]>,
        corners: i64,
        append: bool,
    );
    #[cfg(test)]
    fn disabled(&mut self, unit: Option<UnitHandle>) -> bool;
    #[cfg(test)]
    fn moving(&mut self, unit: Option<UnitHandle>) -> bool;
    fn turn_turrets(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn converting(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool;
    fn end_conversion(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    );

    /// `ee_units_uu_block_ring(corners, x, y, width, height, tiles, append, 0)`
    #[cfg(test)]
    fn block_ring(&mut self, corners: i32, ring: [i32; 4], tiles: &mut Vec<[i32; 2]>, append: bool);
}

/// The queue a released aircraft's rally goal waits in (by its family): 1 fighters, 2 bombers, 4 paratroopers, 3
/// else
fn family_queue(family: i64, paratrooper: bool) -> usize {
    if family == FAMILY_AIRCRAFT || family == FAMILY_SPACE_FIGHTER {
        1
    } else if family == FAMILY_BOMBER {
        if paratrooper {
            4
        } else {
            2
        }
    } else {
        3
    }
}

fn passenger_state(w: &crate::World, u: &crate::world::Unit, class: Option<&crate::world::UnitClass>) -> Passenger {
    let stats = crate::ids::StatsHandle::opt_u64(u.unit.mStats);
    let hp = w.upgrade(stats).map_or(0, |stats| stats.fields.mMaxHitPoints as i64);
    let player = u.rts.mPlayer.and_then(|id| w.player(id));
    Passenger {
        id: u.rts.mUnitID as i32,
        healed: u.unit.mHitPoints as i64 == hp,
        human: player.is_some_and(|p| p.kind.mKind == crate::units::player_kind::EeUnitsPlayerKindTag::Human),
        detached: u.complex.mIsDetachedFromAI,
        goal: u.complex.mGoalState,
        family: class.map_or(0, |c| i64::from(c.fields.mFamily)),
        category: class.map_or(0, |c| i64::from(c.fields.mCategory)),
        paratrooper: class.is_some_and(|c| c.fields.mIsParatrooperBomber),
        unit_type: class.map_or(0, |c| i64::from(c.fields.mUnitType)),
    }
}

/// Goal identity, type and position belong to the same version of a queue.
/// A zero entry is distinct from running past the end of the queue.
#[derive(Clone, Copy)]
pub struct RallyOrder {
    goal: Option<GoalId>,
    rally: Rally,
    last: bool,
}

impl RallyOrder {
    fn read(world: &crate::World, unit: Option<UnitHandle>, (queue, index): (usize, usize)) -> Option<Self> {
        use crate::unit_ids::EEUnitGoalKind as K;
        let entries = super::rec::unit_in(world, unit)?.owned_goal_queue(queue)?;
        let goal = entries.goal(index)?;
        let k = super::goal_obj::goal_kind_at_in(world, goal);
        let rally = if k == K::kGoalAttackUnit as u8 {
            Rally::Attack
        } else if k == K::kGoalExplore as u8 {
            Rally::Explore
        } else if k == K::kGoalLocation as u8 || k == K::kGoalHealUnit as u8 {
            Rally::Location
        } else {
            Rally::Other
        };
        Some(Self { goal, rally, last: index + 1 == entries.len() })
    }

    pub(super) fn first(world: &crate::World, unit: Option<UnitHandle>) -> Option<Rally> {
        Self::read(world, unit, (1, 0)).filter(|order| order.goal.is_some()).map(|order| order.rally)
    }
}

pub struct Departure {
    cargo: Option<UnitHandle>,
    id: Option<i32>,
    refresh: bool,
    rally: Option<Rally>,
}

/// Borrow the full garrison for the selection. Only order cleanup and
/// starting exploration can re-enter the simulation.
trait Garrison {
    fn count(&self, unit: Option<UnitHandle>) -> usize;
    fn occupant(&self, unit: Option<UnitHandle>, index: usize) -> Option<(Option<UnitHandle>, Passenger)>;
    fn computer(&self, unit: Option<UnitHandle>) -> bool;
    fn rally_ready(&mut self, unit: Option<UnitHandle>, queue: usize) -> bool;
    fn first_rally(&self, unit: Option<UnitHandle>) -> Option<Rally>;

    fn choose(&mut self, unit: Option<UnitHandle>, naval: bool) -> Option<Departure> {
        for index in 0..self.count(unit) {
            let Some((cargo, p)) = self.occupant(unit, index) else { continue };
            if !p.healed {
                continue;
            }
            if naval {
                let ready = p.human
                    && [cargo, unit].into_iter().any(|h| self.first_rally(h).is_some_and(|r| r != Rally::Other));
                if ready || (self.computer(unit) && p.goal.is_some()) {
                    return Some(Departure { cargo, id: Some(p.id), refresh: false, rally: None });
                }
                continue;
            }
            let leave = p.human && self.rally_ready(unit, family_queue(p.family, p.paratrooper));
            let id = (leave || p.goal.is_some()).then_some(p.id);
            let refresh = p.goal.is_some() && p.human && !p.detached;
            let rally = if refresh { None } else { self.first_rally(cargo) };
            if id.is_some() || rally.is_some() {
                return Some(Departure { cargo, id, refresh, rally });
            }
        }
        None
    }
}

impl Garrison for &crate::World {
    fn count(&self, unit: Option<UnitHandle>) -> usize {
        super::rec::unit_in(self, unit).map_or(0, |u| u.complex.mCargo.len())
    }
    fn occupant(&self, unit: Option<UnitHandle>, index: usize) -> Option<(Option<UnitHandle>, Passenger)> {
        let id = super::rec::unit_in(self, unit)?.complex.mCargo.get(index).copied().flatten()?;
        let u = self.units().get(id)?;
        Some((u.key(), passenger_state(self, u, u.unit.mUnitClass.and_then(|id| self.class(id)))))
    }
    fn computer(&self, unit: Option<UnitHandle>) -> bool {
        crate::world::UnitView::from_world_handle(self, unit)
            .and_then(|u| u.player_in(self))
            .is_some_and(|p| p.computer_player_handle() != 0)
    }
    fn rally_ready(&mut self, unit: Option<UnitHandle>, queue: usize) -> bool {
        super::goals::with_queue_in(self, unit, queue, |q| {
            let shift = crate::world::UnitView::from_world_handle(self, q.unit)
                .and_then(|u| u.player_in(self))
                .is_some_and(|p| p.player().fields.mShiftMode);
            !shift && q.goal(0).unwrap_or_default().is_some()
        })
        .unwrap_or(false)
    }
    fn first_rally(&self, unit: Option<UnitHandle>) -> Option<Rally> {
        RallyOrder::first(self, unit)
    }
}

/// Reserve the departing passenger before dropping the world borrow. Clearing
/// either goal queue can release references and re-enter the simulation.
pub(super) fn reserve_departure(world: &mut crate::World, unit: Option<UnitHandle>, naval: bool) -> Option<Departure> {
    let choice = (&*world).choose(unit, naval)?;
    if let Some(id) = choice.id {
        UnitEdit::ExitingUnit(id).apply_in(world, unit);
    }
    Some(choice)
}

#[cfg(test)]
fn select<H: UcHost + UcbRust + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    naval: bool,
    sim_world: &mut crate::World,
) -> bool {
    let Some(choice) = h.select_passenger(unit, naval, sim_world) else { return false };
    if let Some(id) = choice.id {
        h.edit_unit(unit, UnitEdit::ExitingUnit(id), sim_world);
    }
    finish_selection(h, unit, choice, sim_world);
    true
}

pub(super) fn finish_selection<H: UcHost + UcbRust + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    choice: Departure,
    sim_world: &mut crate::World,
) {
    let Departure { cargo, refresh, rally, .. } = choice;
    #[cfg(not(test))]
    let rally = super::goals::QueuePass::clear_passenger(
        h.action_owner(),
        (UnitHandle::opt_u64(cargo), UnitHandle::opt_u64(unit)),
        refresh,
        rally,
        sim_world,
    );
    #[cfg(test)]
    let rally = if refresh {
        h.clear_orders(cargo, true);
        h.queued_order(cargo, (1, 0)).filter(|order| order.goal.is_some()).map(|order| order.rally)
    } else {
        rally
    };
    if let Some(rally) = rally {
        #[cfg(test)]
        {
            h.clear_orders(cargo, false);
            let id = h.passenger(cargo).id;
            h.edit_unit(unit, UnitEdit::ExitingUnit(id), sim_world);
        }
        if rally == Rally::Explore {
            h.start_unit_action(cargo, ACTION_FIND_UNEXPLORED_AREA, sim_world);
            h.unit_action_changed(cargo, sim_world);
        }
    }
}

#[cfg(test)]
pub fn select_to_release<H: UcHost + UcbRust + ?Sized>(
    h: &mut H,
    _class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> bool {
    select(h, unit, false, sim_world)
}

#[cfg(test)]
pub fn naval_select_to_release<H: UcHost + UcbRust + ?Sized>(
    h: &mut H,
    _class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> bool {
    select(h, unit, true, sim_world)
}

/// A suitable attack on a live target can be cloned. Otherwise issue a move order.
fn attack_destination(world: &crate::World, goal: Option<GoalId>, suits: bool) -> Option<[i32; 2]> {
    let target = world.goals().get(goal).and_then(|g| match &g.state {
        crate::world::GoalKind::AttackUnit(attack)
            if g.kind == crate::unit_ids::EEUnitGoalKind::kGoalAttackUnit as u8 =>
        {
            super::rec::unit_in(world, UnitHandle::opt_u64(attack.target))
        }
        _ => None,
    });
    match target {
        Some(u) if suits && u.unit.mHitPoints > 0 => None,
        Some(u) => Some([u.rts.mTileX, u.rts.mTileY]),
        None => Some([0, 0]),
    }
}

/// A copy of a rally goal for `cargo`: an attack it suits on a living target cloned, else a move to the target's
/// tile; another goal it suits cloned, else a move to its location (`position` keeps it)
fn copy_goal<H: crate::units::uc_body::UnitActionHost + UcbRust + ?Sized>(
    h: &mut H,
    order: RallyOrder,
    cargo: Option<UnitHandle>,
    position: &mut [f32; 3],
    sim_world: &mut crate::World,
) -> Option<GoalId> {
    let goal = order.goal;
    if goal.is_some() && order.rally == Rally::Attack {
        let suits = h.goal_suits(goal, cargo, sim_world);
        // Suitability can change the target. Resolve the attack and the fallback tile together afterward.
        #[cfg(not(test))]
        let destination = h.map_records(|world| attack_destination(world, goal, suits), sim_world);
        #[cfg(test)]
        let destination = {
            let target = h.attack_unit_target(goal);
            if suits && target.is_some() && h.alive(target) {
                None
            } else {
                Some(h.tile_coords(target, sim_world))
            }
        };
        if let Some(tile) = destination {
            let [x, y] = tile.map(|v| v as f32);
            Some(h.new_location_2d([x, y], sim_world))
        } else {
            h.clone_goal(goal, sim_world)
        }
    } else if h.goal_suits(goal, cargo, sim_world) {
        h.clone_goal(goal, sim_world)
    } else {
        h.read_goal_location(goal, position, sim_world);
        Some(h.new_location(*position, sim_world))
    }
}

/// A paratrooper plane's drop at `target`: an unload where the tile is free, else a move there
fn drop_goal<H: UcHost + UcbRust + ?Sized>(
    h: &mut H,
    cargo: Option<UnitHandle>,
    target: [f32; 3],
    last: bool,
    sim_world: &mut crate::World,
) -> GoalId {
    if last && crate::units::uc_rest::tile_free(h, floor_unsigned(target[0]), floor_unsigned(target[1]), sim_world) {
        h.unload_goal(cargo, [target[0] as i32, target[1] as i32], sim_world)
    } else {
        h.new_location(target, sim_world)
    }
}

impl Exit {
    fn read(world: &crate::World, unit: Option<UnitHandle>) -> Self {
        let Some((u, class)) = super::rec::unit_and_class_in(world, unit) else { return Self::default() };
        Self {
            id: u.complex.mExitingUnitID as u32,
            traffic: class.map_or(0, |c| c.fields.mAirTrafficType),
            facing: u.complex.mFacing as u32,
            category: class.map_or(0, |c| i64::from(c.fields.mCategory)),
            unit_type: class.map_or(0, |c| i64::from(c.fields.mUnitType)),
        }
    }
}

pub enum ReleaseOrders {
    Own(RallyOrder),
    Return,
    Rally { queue: usize, goal: Option<GoalId> },
    Drop(GoalId),
    Takeoff,
}

impl ReleaseOrders {
    /// Unloading can change both the passenger and the building. Resolve
    /// the current passenger before orienting it and choosing rally orders.
    pub(super) fn landed(
        world: &mut crate::World,
        unit: Option<UnitHandle>,
        cargo: Option<UnitHandle>,
        yaw: f32,
    ) -> Self {
        UnitEdit::Orientation(ee_base::math::types::GeOrientation { yaw, pitch: 0., roll: 0. }).apply_in(world, cargo);
        if let Some(id) = world.units().id_of_handle(cargo) {
            super::uu_cloak::assign_planet(world, id);
        }
        Self::read(world, unit, cargo)
    }

    fn read(world: &crate::World, unit: Option<UnitHandle>, cargo: Option<UnitHandle>) -> Self {
        let exit = Exit::read(world, unit);
        if let Some(order) = RallyOrder::read(world, cargo, (1, 0)) {
            return Self::Own(order);
        }
        let p =
            super::rec::unit_and_class_in(world, cargo).map(|(u, c)| passenger_state(world, u, c)).unwrap_or_default();
        Self::for_passenger(exit, p, |queue| {
            super::goals::with_queue_in(world, unit, queue, |q| q.goal(0)).flatten().flatten()
        })
    }

    fn for_passenger(exit: Exit, p: Passenger, first: impl FnOnce(usize) -> Option<GoalId>) -> Self {
        let carrier = matches!(exit.category, CATEGORY_NAVAL_BUILDING | CATEGORY_SPACE_BUILDING) && exit.traffic != 0;
        let queue = if carrier {
            1
        } else if exit.unit_type == UNIT_TYPE_NAVY_YARD {
            2
        } else if matches!(p.category, CATEGORY_AIRPLANE | CATEGORY_PLANET_SPACESHIP) {
            family_queue(p.family, p.paratrooper)
        } else {
            0
        };
        let mut goal = if queue == 0 { None } else { first(queue) };
        if !p.human || goal.is_none() {
            if p.goal.is_some() {
                goal = p.goal;
            }
            if goal.is_none() {
                return Self::Return;
            }
        }
        if !p.detached && (p.human || p.goal.is_none()) {
            Self::Rally { queue, goal }
        } else if let Some(own) = p.goal.filter(|_| !p.human && p.unit_type == UNIT_TYPE_PARATROOPER_PLANE) {
            Self::Drop(own)
        } else {
            Self::Takeoff
        }
    }
}

/// Goal cloning, assigning and clearing can all change the next entry.
fn next_order<H: UcHost + UcbRust + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    slot: (usize, usize),
    sim_world: &crate::World,
) -> Option<RallyOrder> {
    #[cfg(test)]
    {
        h.queued_order(unit, slot)
    }
    #[cfg(not(test))]
    h.map_records(|world| RallyOrder::read(world, unit, slot), sim_world)
}

/// A model tag is evaluated outside the world borrow. The passenger frame
/// and both scale factors must refer to the same manifest entry.
struct PassengerExit {
    cargo: Option<UnitHandle>,
    frame: u32,
    carrier_scale: Option<f32>,
    flight: Option<(f32, f32)>,
}

impl PassengerExit {
    fn read(world: &crate::World, unit: Option<UnitHandle>, id: u32) -> Option<Self> {
        let cargo = super::cu_records::LinkedUnit::Passenger(i64::from(id)).get(world, unit);
        let (passenger, class) = super::rec::unit_and_class_in(world, cargo)?;
        let scale = |u: &crate::world::Unit| {
            world.upgrade(crate::ids::StatsHandle::opt_u64(u.unit.mStats)).map(|s| s.fields.mScale)
        };
        Some(Self {
            cargo,
            frame: passenger.physical_model.frame,
            carrier_scale: scale(super::rec::unit_in(world, unit)?),
            flight: scale(passenger).zip(class.map(|c| c.fields.mCruiseAltitude)),
        })
    }
}

/// `ReleaseUnit(unit)`: the exiting unit placed at the exit (runway, water or tag point), given the building's
/// rally goals or its own (else loaded back) and sent off from this home base.
pub fn release_unit<H: UcCreateRust + BuildingActions + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    #[cfg(not(test))]
    let (mut t, exit, [x, y], size, height, passenger) = h.map_records(
        |world| {
            let exit = Exit::read(world, unit);
            let record = super::rec::unit_in(world, unit);
            let t = record.map_or(GeTransformation::IDENTITY, |u| u.physical_model.location);
            let at = record.map_or([0, 0], |u| [u.rts.mTileX, u.rts.mTileY]);
            let size = world.unit_classes().by_handle(class).map_or(0, |c| c.fields.mTileSize);
            let height = if exit.traffic == 3 || exit.id == u32::MAX {
                0.
            } else {
                super::rec::TileSource::Unit(UnitHandle::opt_u64(unit)).in_world(world).map_or(0., |tile| tile.height())
            };
            let passenger = if exit.id == u32::MAX || matches!(exit.traffic, 1 | 3) {
                None
            } else {
                PassengerExit::read(world, unit, exit.id)
                    .map(|passenger| (passenger, crate::units::host_fwd::UnitModel::linked(world, record)))
            };
            (t, exit, at, size as f32, height, passenger)
        },
        sim_world,
    );
    #[cfg(test)]
    let (mut t, exit, [x, y], size, height) = {
        let mut t = GeTransformation::IDENTITY;
        h.read_transform(unit, &mut t.m, sim_world);
        let exit = h.exit(unit);
        if exit.id == u32::MAX {
            return;
        }
        (
            t,
            exit,
            h.tile_coords(unit, sim_world),
            h.class_profile(class, sim_world).tile_size as f32,
            if exit.traffic == 3 { 0. } else { h.unit_ground_height(unit) },
        )
    };
    let cargo_id = exit.id;
    if cargo_id == u32::MAX {
        return;
    }
    let water = exit.traffic == 3;
    let mut position = [x as f32 + size * 0.5, y as f32 + size * 0.5, height];
    let yaw;
    if exit.traffic == 1 || water {
        yaw = FACING_YAWS[exit.facing.min(3) as usize];
        if water {
            position[0] -= 2.0 * um_cos(HALF_PI - yaw);
            position[1] += 2.0 * um_cos(yaw);
        }
    } else {
        yaw = t.orientation().yaw;
        #[cfg(test)]
        h.position_passenger(unit, cargo_id, &mut t, &mut position);
        #[cfg(not(test))]
        if let Some((exit, model)) = passenger {
            let mounts = model.graphics.weapons(model.handle, model.animation);
            if let Some(tag) = mounts.chain(0, exit.frame) {
                if let Some(scale) = exit.carrier_scale {
                    crate::geom::graphic::scale(&mut t, scale);
                }
                let point = t.apply_point(tag.offset());
                position = [point.x, point.y, point.z];
            }
            if let Some((scale, cruise)) = exit.flight {
                h.edit_unit(exit.cargo, UnitEdit::ModelScale(scale * ((position[2] * 0.5) / cruise + 0.5)), sim_world);
            }
        }
    }
    t.m[0][3] = position[0];
    t.m[1][3] = position[1];
    t.m[2][3] = position[2];
    t.set_orientation(RotationOrder::Ypr, yaw, 0.0, 0.0);
    let (cargo, orders) = h.unload(unit, cargo_id, &t, yaw, sim_world);
    match orders {
        ReleaseOrders::Own(first) => {
            let mut own_order = Some(first);
            let mut i = 0;
            while let Some(queued) = own_order {
                let copy = copy_goal(h, queued, cargo, &mut position, sim_world);
                h.queue_goal(cargo, copy, sim_world);
                i += 1;
                own_order = next_order(h, cargo, (1, i), sim_world);
            }
        }
        ReleaseOrders::Return => {
            h.return_to_base(unit, cargo, sim_world);
            h.edit_unit(unit, UnitEdit::ExitingUnit(-1), sim_world);
            return;
        }
        ReleaseOrders::Rally { queue, mut goal } => {
            h.clear_goal_queue(cargo, sim_world);
            let mut i = 0usize;
            while let Some(rally) = next_order(h, unit, (queue, i), sim_world) {
                if queue == 4 {
                    if rally.goal.is_some() {
                        let mut target = [0.0f32; 3];
                        h.read_goal_location(rally.goal, &mut target, sim_world);
                        goal = Some(drop_goal(h, cargo, target, rally.last, sim_world));
                    }
                } else {
                    goal = copy_goal(h, rally, cargo, &mut position, sim_world);
                }
                h.queue_goal(cargo, goal, sim_world);
                i += 1;
            }
        }
        ReleaseOrders::Takeoff => {}
        ReleaseOrders::Drop(own) => {
            let mut target = [0.0f32; 3];
            h.read_goal_location(Some(own), &mut target, sim_world);
            let copy = drop_goal(h, cargo, target, true, sim_world);
            h.queue_goal(cargo, Some(copy), sim_world);
        }
    }
    h.set_home(cargo, UnitHandle::opt_u64(unit), sim_world);
    h.start_unit_action(cargo, ACTION_TAKEOFF, sim_world);
    h.unit_action_changed(cargo, sim_world);
    h.edit_unit(unit, UnitEdit::ExitingUnit(-1), sim_world);
}

/// `BuildingUnitCreated(unit)`: a new building set up (built, its resource stock, regeneration); an airport turned
/// to its map quarter, a navy yard's facing, a space dock's yaw.
pub fn unit_created<H: UcHost + UcbRust + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    h.clear_built(unit, sim_world);
    crate::units::uc_create::base_unit_created(h, class, unit, sim_world);
    h.finish_building(class, unit, sim_world);
}

/// The setup edits have no callbacks between the stock, timer and orientation.
/// The airport and dock keep the translation produced by the creation action.
fn finish_building<S>(
    site: &mut S,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    mut edit: impl FnMut(&mut S, Option<UnitHandle>, UnitEdit),
    facing: impl FnOnce(&mut S) -> BuildingFacing,
) {
    edit(site, unit, UnitEdit::ResourceFrom(class));
    edit(site, unit, UnitEdit::RegenerationTimer(1000));
    let (mut t, yaw) = match facing(site) {
        BuildingFacing::Airport(t, quarter) => {
            edit(site, unit, UnitEdit::Facing(quarter as u32));
            (t, FACING_YAWS[quarter as usize])
        }
        BuildingFacing::NavyYard(value) => {
            edit(site, unit, UnitEdit::Facing(value as u32));
            return;
        }
        BuildingFacing::Dock(t, yaw) => (t, yaw),
        BuildingFacing::Unchanged => return,
    };
    t.set_orientation(RotationOrder::Ypr, yaw, 0., 0.);
    edit(site, unit, UnitEdit::Transform(t.m));
}

enum BuildingFacing {
    Airport(GeTransformation, i32),
    NavyYard(i32),
    Dock(GeTransformation, f32),
    Unchanged,
}

/// The attack frame's fire for the attacking commands (`track`: the tracking one too)
fn is_firing_command(command: u32, track: bool) -> bool {
    command == ACTION_ATTACK_ENEMY_UNIT
        || command == ACTION_ATTACK_LOCATION
        || command == ACTION_WAIT_FOR_RELOAD
        || (track && command == ACTION_TRACK_ENEMY_UNIT)
}

/// `UpdateArmed(unit)`: an armed building's tick (physics, turrets, timers, animation, sound), its fire on the
/// attack frame; disabled ones and standing foundations skipped.
pub fn update_armed<H: TickHost + UcbRust + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    #[cfg(not(test))]
    let Some((frame, physics)) = h.start_tick(class, unit, TickStart::Armed, sim_world) else {
        return;
    };
    #[cfg(test)]
    let (frame, physics) = {
        let frame = h.animation_frame(unit, sim_world);
        if h.disabled(unit) && h.living(unit, sim_world) {
            return;
        }
        if h.foundation(unit, sim_world) && h.living(unit, sim_world) && !h.moving(unit) {
            return;
        }
        (frame, h.class_profile(class, sim_world).physics && h.tile_coords(unit, sim_world)[0] != -10000)
    };
    if physics {
        h.step_physics(class, unit, sim_world);
        h.turn_turrets(unit, sim_world);
    }
    h.advance_orbitals(unit, sim_world);
    h.advance_camouflage(class, unit, sim_world);
    h.advance_combat_timers(unit, sim_world);
    let attack = crate::units::uc_anim::animate(h, class, unit, sim_world);
    let command = h.finish_tick(unit.into(), Some(class), Some(CommandTick::Body), sim_world);
    if is_firing_command(command, true) {
        crate::units::uc_anim::fire_on_attack_frame(h, class, unit, attack, frame, sim_world);
    }
}

/// `PriestVirtualB8(unit)`: the temple's tick (its physics, effects, timers, animation, healing, regeneration,
/// power), its fire on the attack frame or its conversion; the conversion's effects hidden otherwise.
/// Return true when the final operation is a conversion. No cleanup follows it.
pub fn priest_update<H: BuildingActions + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> bool {
    let (frame, physics) = UnitTick::remember(h, class, unit, sim_world);
    if physics {
        h.step_physics(class, unit, sim_world);
        h.turn_turrets(unit, sim_world);
        h.advance_orbitals(unit, sim_world);
    }
    h.advance_effects(class, unit, sim_world);
    h.advance_combat_timers(unit, sim_world);
    h.advance_camouflage(class, unit, sim_world);
    let attack = crate::units::uc_anim::animate(h, class, unit, sim_world);
    crate::units::uc_body::refresh_sound(h, class, unit, sim_world);
    #[cfg(not(test))]
    h.heal(unit, crate::units::uc_anim::Healing::Priest(class), sim_world);
    #[cfg(test)]
    if h.update_healing(class, unit) {
        crate::units::uc_anim::regenerate(h, class, unit, sim_world);
    }
    let command = h.finish_tick(unit.into(), None, Some(CommandTick::Priest { class }), sim_world);
    if is_firing_command(command, false) {
        crate::units::uc_anim::fire_on_attack_frame(h, class, unit, attack, frame, sim_world);
    } else if command == ACTION_CONVERT_ENEMY_UNIT {
        return true;
    } else if command == ACTION_RESOURCES_ROTTING {
        return false;
    }
    if h.converting(unit, sim_world) {
        h.edit_unit(unit, UnitEdit::ClearConversionStart, sim_world);
    }
    h.end_conversion(class, unit, sim_world);
    false
}

/// `BuildingCreateUnitAt(t, ...)`: docks and navy yards on the water plane, others (not the camera object) lifted
/// just above it.
pub fn create_unit_at<H: PlacementHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    m: [[f32; 4]; 4],
    player: i64,
    foundation: bool,
    creator: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    let placement = h.placement_world(class, player as usize, PlacementSite::Matrix, sim_world);
    let t = building_transform(GeTransformation { m }, placement.profile.unit_type);
    create_placed(h, class, t, placement, foundation, creator, sim_world)
}

fn building_transform(mut t: GeTransformation, unit_type: i64) -> GeTransformation {
    if unit_type == UNIT_TYPE_DOCK || unit_type == UNIT_TYPE_NAVY_YARD {
        t.m[2][3] = 0.0;
    } else if unit_type != UNIT_TYPE_CAMERA_OBJECT {
        t.m[2][3] += BUILDING_LIFT;
    }
    t
}

pub(super) fn building_site(
    unit_type: i64,
    [x, y]: [i32; 2],
    project: impl FnOnce([f32; 3]) -> Option<[f32; 3]>,
) -> [f32; 3] {
    let center = [x as f32 + 0.5, y as f32 + 0.5, 0.0];
    if matches!(unit_type, UNIT_TYPE_DOCK | UNIT_TYPE_NAVY_YARD) {
        return center;
    }
    let Some(mut ground) = project(center) else {
        return [-10000., -10000., 0.];
    };
    ground[2] += BUILDING_LIFT;
    ground
}

/// `BuildingCreateUnit(x, y, ...)`: a building on a tile's centre (docks and navy yards at water level, off-map
/// tiles at the -10000 sentinel).
#[allow(clippy::too_many_arguments)]
pub fn create_unit<H: PlacementHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    x: i64,
    y: i64,
    player: i64,
    foundation: bool,
    creator: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    let mut t = GeTransformation::IDENTITY;
    let tile = [x as i32, y as i32];
    let mut point = [0.; 3];
    let placement = h.placement_world(class, player as usize, PlacementSite::Building(tile, &mut point), sim_world);
    [t.m[0][3], t.m[1][3], t.m[2][3]] = point;
    create_placed(h, class, t, placement, foundation, creator, sim_world)
}

/// Mining scans use widened bounds, unlike the wrapping footprint traversal.
fn mine_tiles([x, y]: [i32; 2], size: i32) -> impl Iterator<Item = [i32; 2]> {
    let (x, y, size) = (i64::from(x), i64::from(y), i64::from(size));
    (x..x + size).flat_map(move |i| (y..y + size).map(move |j| [i as i32, j as i32]))
}

/// No callback runs until the first eligible deposit is linked. Test each
/// deposit at its own position, not the tile that contained its handle.
fn mine_deposit(
    world: &crate::World,
    mine: Option<UnitHandle>,
    origin: [i32; 2],
    size: i32,
) -> Option<Option<UnitHandle>> {
    use super::rec::{self, MapSource};
    let published = MapSource::Published.select(world).map_or(0, |m| m.as_handle());
    let map = MapSource::Active(published).select(world)?;
    for [x, y] in mine_tiles(origin, size) {
        let Some(tile) = map.tile(x.into(), y.into()) else { continue };
        for other in tile.units().iter().map(|unit| unit.raw_u64()) {
            let Some(u) = rec::unit_in(world, other) else { continue };
            let at = (i64::from(u.rts.mTileX), i64::from(u.rts.mTileY));
            if super::eu_body::gather_class_in(world, (UnitHandle::opt_u64(mine), other), at, (false, false)).is_some()
            {
                return Some(UnitHandle::from_u64(other));
            }
        }
    }
    None
}

/// `MiningBuildingCreateUnitAt(t, ...)`: a mine (a building) tied to the first resource under its footprint it can
/// gather.
pub fn mining_create_unit_at<H: PlacementHost + BuildingActions + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    m: [[f32; 4]; 4],
    player: i64,
    foundation: bool,
    creator: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    let placement = h.placement_world(class, player as usize, PlacementSite::Matrix, sim_world);
    create_mine(h, class, GeTransformation { m }, placement, foundation, creator, sim_world)
}

fn create_mine<H: PlacementHost + BuildingActions + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    t: GeTransformation,
    placement: PlacementWorld,
    foundation: bool,
    creator: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    let origin = [floor(t.m[0][3]), floor(t.m[1][3])];
    let size = placement.profile.tile_size;
    let t = building_transform(t, placement.profile.unit_type);
    let mine = create_placed(h, class, t, placement, foundation, creator, sim_world);
    #[cfg(not(test))]
    h.attach_mine(mine, origin, size, sim_world);
    #[cfg(test)]
    for xy in mine_tiles(origin, size) {
        let tile = h.tile_at(xy);
        if tile != 0
            && h.snapshot_units(tile)
                .into_iter()
                .any(|other| other != 0 && h.try_mine(mine, UnitHandle::from_u64(other)))
        {
            break;
        }
    }
    mine
}

/// `MiningBuildingCreateUnit(x, y, ...)`: a mine on a tile, at the tile's height (0 off the map).
#[allow(clippy::too_many_arguments)]
pub fn mining_create_unit<H: PlacementHost + BuildingActions + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    x: i64,
    y: i64,
    player: i64,
    foundation: bool,
    creator: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    let mut t = GeTransformation::IDENTITY;
    let placement =
        h.placement_world(class, player as usize, PlacementSite::Mine([x as i32, y as i32], &mut t.m[2][3]), sim_world);
    t.m[0][3] = x as i32 as f32;
    t.m[1][3] = y as i32 as f32;
    create_mine(h, class, t, placement, foundation, creator, sim_world)
}

/// `SpaceBuildingCreateUnitAt(t, ...)` / `SpaceBuildingCreateUnit(x, y, ...)`: a space building at the cruise
/// altitude.
pub fn space_create_unit<H: PlacementHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    t: &mut GeTransformation,
    player: i64,
    foundation: bool,
    creator: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    let placement = h.placement_world(class, player as usize, PlacementSite::Matrix, sim_world);
    t.m[2][3] = placement.profile.cruise;
    create_placed(h, class, *t, placement, foundation, creator, sim_world)
}

/// `BuildingGetSurroundingTiles(unit, tiles, corners, append)`: the tiles around a building; an airport's include
/// its runway (four times its size toward its facing).
#[cfg(test)]
pub fn surrounding_tiles<H: UcHost + UcbRust + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    tiles: &mut Vec<[i32; 2]>,
    corners: i64,
    append: bool,
    sim_world: &mut crate::World,
) {
    if !append {
        tiles.clear();
    }
    if h.class_profile(class, sim_world).unit_type != UNIT_TYPE_AIRPORT {
        h.base_surrounding((class, unit), tiles, corners, append);
        return;
    }
    let ([x, y], size) = h.runway(unit);
    let ring = runway_ring([x, y], size, h.quarter([x, y]));
    h.block_ring(corners as i32, ring, tiles, append);
}

/// The runway is four class tiles long. Retain the original floating
/// point bounds and floor order for each orientation.
fn runway_ring([x, y]: [i32; 2], size: i32, quarter: i32) -> [i32; 4] {
    let (mut top, mut left, mut bottom, mut right) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    match quarter {
        0 => {
            left = x as f32;
            right = x.wrapping_add(size) as f32;
            bottom = y as f32;
            top = y.wrapping_add(size.wrapping_mul(4)) as f32;
        }
        1 => {
            left = x as f32;
            right = x.wrapping_add(size) as f32;
            bottom = y.wrapping_add(size.wrapping_mul(-3)) as f32;
            top = y.wrapping_add(size) as f32;
        }
        2 => {
            left = x as f32;
            right = x.wrapping_add(size.wrapping_mul(4)) as f32;
            bottom = y as f32;
            top = y.wrapping_add(size) as f32;
        }
        3 => {
            left = x.wrapping_add(size.wrapping_mul(-3)) as f32;
            right = x.wrapping_add(size) as f32;
            bottom = y as f32;
            top = y.wrapping_add(size) as f32;
        }
        _ => {}
    }
    [floor(left), floor(bottom), floor(right - left), floor(bottom - top).wrapping_neg()]
}

/// `EEGetWallPiecePart(index, flag)`: the model part of a wall piece kind (0..8) and whether it is a corner (0, 2,
/// 6, 8).
pub fn wall_piece_part(index: i64) -> (i64, bool) {
    let corner = index == 0 || index == 2 || index == 6 || index == 8;
    let part = match index {
        0 | 3 => 3,
        1 | 2 => 0,
        5 | 8 => 2,
        _ => 1,
    };
    (part, corner)
}

#[cfg(not(test))]
pub(crate) mod game {
    use super::*;

    use crate::units::{cu_body, cu_world, rec, uc_rest, ucn_noted, ucp_people, uu_cloak};
    fn tile(world: &crate::World, unit: Option<UnitHandle>) -> [i32; 2] {
        rec::unit_in(world, unit).map(|u| [u.rts.mTileX, u.rts.mTileY]).unwrap_or_default()
    }
    impl BuildingActions for crate::units::uc_body::game::SessionGame<'_> {
        fn attach_mine(&mut self, mine: Option<UnitHandle>, origin: [i32; 2], size: i32, sim_world: &mut crate::World) {
            use crate::units::{
                cu_records::{Link, LinkedUnit},
                step::StepUnit,
            };
            cu_world::replace_link(
                self.records.owner,
                StepUnit::ComplexOf(mine),
                |world, complex| {
                    let next = mine_deposit(world, mine, origin, size)?;
                    Some(cu_world::LinkChange {
                        previous: LinkedUnit::Mine.get(world, complex),
                        next,
                        link: Link::Mine,
                    })
                },
                sim_world,
            );
        }
        fn return_to_base(
            &mut self,
            unit: Option<UnitHandle>,
            cargo: Option<UnitHandle>,
            sim_world: &mut crate::World,
        ) {
            crate::units::cu_cargo::load_cargo(
                &mut cu_body::game::Game::for_owner(self.records.owner),
                unit,
                cargo,
                false,
                false,
                sim_world,
            );
            if let Some(cargo) = cargo {
                crate::units::atc::cancel_takeoff(self.records.owner, cargo, sim_world);
            }
        }
    }

    impl UcbRust for crate::units::uc_body::game::SessionGame<'_> {
        fn unload_goal(&mut self, cargo: Option<UnitHandle>, at: [i32; 2], sim_world: &mut crate::World) -> GoalId {
            crate::units::goal_calls::unload_in(self.records.owner, false, cargo, at, sim_world)
        }
        fn unload(
            &mut self,
            unit: Option<UnitHandle>,
            id: u32,
            location: &GeTransformation,
            yaw: f32,
            sim_world: &mut crate::World,
        ) -> (Option<UnitHandle>, ReleaseOrders) {
            let (cargo, orders) = crate::units::cu_cargo::release_from_building(
                self.records.owner,
                unit,
                id,
                &location.m,
                yaw,
                sim_world,
            );
            (cargo, orders)
        }
        fn set_home(&mut self, cargo: Option<UnitHandle>, base: u64, sim_world: &mut crate::World) {
            cu_world::set_home_base(
                &mut cu_body::game::Game::for_owner(self.records.owner),
                cargo,
                UnitHandle::from_u64(base),
                sim_world,
            )
        }
        fn clear_built(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
            cu_body::game::clear_built(self.records.owner, unit, sim_world);
        }
        fn finish_building(
            &mut self,
            class: Option<UnitClassHandle>,
            unit: Option<UnitHandle>,
            sim_world: &mut crate::World,
        ) {
            use crate::units::eu_more::UnitRecords;
            self.records.records(
                |world| {
                    finish_building(
                        world,
                        class,
                        unit,
                        |world, unit, edit| {
                            edit.apply_in(world, unit);
                        },
                        |world| {
                            let kind = ClassProfile::in_world(world, class).unwrap_or_default().unit_type;
                            let matrix = || {
                                rec::unit_in(world, unit)
                                    .map_or(GeTransformation::IDENTITY, |u| u.physical_model.location)
                            };
                            match kind {
                                UNIT_TYPE_AIRPORT => {
                                    let [x, y] = tile(world, unit);
                                    BuildingFacing::Airport(matrix(), ucn_noted::facing_quarter_in(world, x, y))
                                }
                                UNIT_TYPE_NAVY_YARD => {
                                    let [x, y] = tile(world, unit);
                                    BuildingFacing::NavyYard(ucn_noted::navy_yard_facing_in(world, x, y))
                                }
                                UNIT_TYPE_SPACE_DOCK => {
                                    let [x, y] = tile(world, unit);
                                    BuildingFacing::Dock(
                                        matrix(),
                                        uu_cloak::space_dock_yaw(&mut &*world, x.wrapping_add(1), y.wrapping_add(1)),
                                    )
                                }
                                _ => BuildingFacing::Unchanged,
                            }
                        },
                    );
                },
                sim_world,
            );
        }
        fn turn_turrets(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
            self.update_turrets(unit, sim_world);
        }

        fn converting(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool {
            rec::with_unit_in(self.records.owner, unit, |u| u.complex.mConversionStartTime != 0, sim_world)
                .unwrap_or(false)
        }
        fn end_conversion(
            &mut self,
            class: Option<UnitClassHandle>,
            unit: Option<UnitHandle>,
            sim_world: &mut crate::World,
        ) {
            cu_world::release_conversion_effect(
                &mut cu_body::game::Game::for_owner(self.records.owner),
                unit,
                sim_world,
            );
            ucp_people::game::hide_effects(self, class, unit, sim_world);
        }
    }

    pub(crate) fn collect_surrounding(
        world: &crate::World,
        objects: (Option<UnitClassHandle>, Option<UnitHandle>),
        corners: i32,
        append: bool,
        tiles: &mut Vec<[i32; 2]>,
    ) {
        let airport = world
            .unit_classes()
            .by_handle(objects.0)
            .is_some_and(|c| i64::from(c.fields.mUnitType) == UNIT_TYPE_AIRPORT);
        if !airport {
            let objects = (objects.0, objects.1);
            return uc_rest::game::base_ring(world, objects, corners, append, tiles);
        }
        if !append {
            tiles.clear();
        }
        let ([x, y], size) = uc_rest::linked_parts(world, objects.1)
            .next()
            .map(|head| {
                let size = head.unit.mUnitClass.and_then(|id| world.class(id)).map_or(0, |c| c.fields.mTileSize);
                ([head.rts.mTileX, head.rts.mTileY], size)
            })
            .unwrap_or_default();
        let ring = runway_ring([x, y], size, ucn_noted::facing_quarter_in(world, x, y));
        crate::units::uu_ffi::block_ring_in(world, corners, ring, tiles, append, false);
    }
}

#[cfg(test)]
#[path = "ucb_release_tests.rs"]
pub(crate) mod tests;
