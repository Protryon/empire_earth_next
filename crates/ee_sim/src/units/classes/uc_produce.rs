//! `EEUnitClass::ProduceUnit` over its host (the units' lane, round 6; was EEUnitClass.cpp): the population check, an
//! aircraft or projectile loaded into its producer (or the air traffic's cargo), any other unit placed by the producer
//! (a ship at its dock, by its queued goal's point), its yaw aligned, its cloak, and the producer's queued goals handed
//! on (clones, build targets, garrisons, a location moved onto standable ground, a citizen's attack turned into
//! gathering), the creation sound and effect.
use crate::ids::{GoalId, UnitClassHandle, UnitHandle};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitGoalKind;
use crate::unit_ids::{Domains, EEUnitCategory};
use crate::units::uu_tiles::TileSquare;
use crate::units::{uc_body::*, unit_queries::UnitQueries};
use ee_base::math::um::floor;
use ee_data::known;

/// `k447AFC` (the location's rings per outer sphere)
const RINGS_PER_SPHERE: f32 = 10.0;

/// Input to `find_placement_of_in`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FindPlacement {
    pub point: [f32; 3],
    pub unit: Option<UnitHandle>,
    pub class: Option<UnitClassHandle>,
    pub footprint: TileSquare,
    pub rings: i32,
    pub corners: bool,
    pub include_center: bool,
    pub face_point: bool,
    pub linked: bool,
    pub target: Option<UnitHandle>,
}

impl FindPlacement {
    fn for_order(unit: Option<UnitHandle>, point: [f32; 3], sphere: f32, [x, y]: [i32; 2]) -> Self {
        Self {
            point,
            unit,
            class: None,
            footprint: TileSquare::new([x, y], 1),
            rings: ee_base::math::um::lrintf(sphere * RINGS_PER_SPHERE),
            corners: true,
            include_center: true,
            face_point: true,
            linked: false,
            target: None,
        }
    }
}

/// Probe from the requested destination back toward the spawned unit.
/// Each probe emits a capture record, so stop at the first usable tile.
fn order_tile(line: Vec<(i32, i32)>, mut stand: impl FnMut([i32; 2]) -> bool) -> Option<[i32; 2]> {
    line.into_iter().rev().map(|(x, y)| [x, y]).find(|&tile| stand(tile))
}

/// The unit utilities' Rust the body calls (their FFI functions, as the C++ called them).
pub trait UcRust: UcHost {
    fn find_placement(&mut self, p: &FindPlacement, m: &mut [[f32; 4]; 4], sim_world: &crate::World) -> bool;
}

fn identity() -> [[f32; 4]; 4] {
    let mut m = [[0.0; 4]; 4];
    for (i, row) in m.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    m
}

#[derive(Default)]
pub struct TrafficLoad {
    pub control: Option<crate::ids::AtcId>,
    pub used: i32,
    pub capacity: i32,
}

impl TrafficLoad {
    fn read(world: &crate::World, producer: Option<UnitHandle>, traffic: i32) -> Self {
        let control = world
            .units()
            .get_by_handle(producer)
            .and_then(|unit| crate::units::atc::ControllerSlot::from_type(traffic)?.for_unit(world, unit));
        let load = control.and_then(|id| world.atcs().get(id));
        Self { control, used: load.map_or(0, |a| a.used_cargo), capacity: load.map_or(0, |a| a.max_cargo) }
    }
}

/// Resolve the producer's capacity and produced class together. Query the
/// live airport's free weight only if its recorded load fits.
pub enum Boarding {
    Local { capacity: i32, room: i32 },
    Airport(TrafficLoad),
}

impl Boarding {
    fn fits(self, weight: i32, free: impl FnOnce(Option<crate::ids::AtcId>) -> i32) -> bool {
        match self {
            Self::Airport(TrafficLoad { control, used, capacity }) => {
                used.wrapping_add(weight) <= capacity && free(control) >= weight
            }
            Self::Local { capacity, room } => weight.wrapping_sub(room).wrapping_add(capacity) <= capacity,
        }
    }

    fn read(world: &crate::World, unit: Option<UnitHandle>, product: Option<&crate::world::UnitClass>) -> Option<Self> {
        let product = product?;
        let producer = crate::units::rec::unit_and_class_in(world, unit);
        let base = producer.and_then(|(_, class)| class);
        let category = product.fields.category;
        let missile = category == EEUnitCategory::kUnitCategoryMissile
            && base.is_some_and(|c| c.fields.unit_type == known::unit::CP_MISSILE_BASE);
        if !missile
            && !crate::units::cls_dispatch::is_aircraft(product)
            && category != EEUnitCategory::kUnitCategoryProjectile
        {
            return None;
        }
        let traffic = product.fields.air_traffic_type;
        Some(if traffic != 0 {
            Self::Airport(TrafficLoad::read(world, unit, traffic))
        } else {
            Self::Local {
                capacity: base.map_or(0, |c| c.fields.transport_capacity),
                room: producer.map_or(0, |(u, _)| u.complex.cargo_room),
            }
        })
    }
}

/// Only an airport attack resolves its target directly. Other orders can
/// invoke goal logic, so request their location after releasing the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Orientation {
    None,
    Goal { first: GoalId, face: bool },
    Attack([f32; 3]),
}

impl Orientation {
    fn read(world: &crate::World, class: Option<UnitClassHandle>, first: Option<GoalId>) -> Self {
        let Some(first) = first else { return Self::None };
        let airport =
            world.unit_classes().by_handle(class).is_some_and(|c| c.fields.unit_type == known::unit::B_AIRPORT);
        if !airport || super::goal_obj::goal_kind_at_in(world, first) != Some(EEUnitGoalKind::kGoalAttackUnit) {
            return Self::Goal { first, face: !airport };
        }
        let Some(crate::world::GoalKind::AttackUnit(attack)) = world.goals().kind_state(first) else {
            return Self::None;
        };
        let Some(target) = attack.target else {
            return Self::None;
        };
        let complex = super::rec::complex_of(world, Some(target));
        let container = super::rec::unit_in(world, complex)
            .and_then(|u| u.complex.container)
            .and_then(|id| world.units().key_of(id));
        Self::Attack(super::unit_geom::position_of_in(world, container.unwrap_or(target)))
    }
}

/// Ground placement must use the live producer after any goal callbacks.
pub struct ProductionSite {
    domains: Domains,
    tile: [i32; 2],
    size: i32,
    human: bool,
}

impl ProductionSite {
    fn ground(
        &self,
        producer: Option<UnitHandle>,
        made: Option<UnitClassHandle>,
        point: [f32; 3],
        face: bool,
        rings: i32,
    ) -> FindPlacement {
        FindPlacement {
            point,
            unit: None,
            class: made,
            footprint: TileSquare::new(self.tile, self.size),
            rings,
            corners: !self.human,
            include_center: false,
            face_point: face,
            linked: false,
            target: producer,
        }
    }
    fn read(world: &crate::World, producer: UnitQueries, made: Option<UnitClassHandle>) -> Self {
        let target = producer.resolve(world);
        Self {
            domains: world.unit_classes().by_handle(made).map_or(Domains::NONE, |c| c.fields.domains),
            tile: target.unit().map_or([0; 2], |u| u.rts.tile_or_far()),
            size: world.unit_classes().by_handle(producer.class).map_or(0, |c| c.fields.tile_size),
            human: target.owner().is_some_and(crate::world::Player::is_human),
        }
    }
}

/// Decide admission after the population callbacks. Orders can change
/// during placement, so this records only the first order for orientation.
#[derive(Debug, PartialEq)]
pub enum ProductionRoute {
    Aboard,
    Place { queue: usize, rings: i32, orientation: Orientation },
}

impl ProductionRoute {
    fn read(
        world: &crate::World,
        producer: UnitQueries,
        made: Option<UnitClassHandle>,
        (population, limit): (i32, i32),
        free: impl FnOnce(Option<crate::ids::AtcId>) -> i32,
    ) -> Option<Self> {
        let unit = producer.unit;
        let product = world.unit_classes().by_handle(made);
        let weight = product.map_or(0, |c| c.fields.weight);
        if population.wrapping_add(weight) > limit {
            return None;
        }
        if let Some(boarding) = Boarding::read(world, unit, product) {
            let fits = boarding.fits(weight, free);
            return fits.then_some(Self::Aboard);
        }
        let target = producer.resolve(world);
        let base = target.unit().and_then(|u| world.class(u.unit.unit_class?));
        let queue = if product.is_some_and(|c| c.fields.family == ee_data::known::family::HELICOPTER)
            && base.is_none_or(|c| c.fields.unit_type != known::unit::B_NAVY_YARD)
        {
            2
        } else {
            1
        };
        let rings = if target.owner().is_some_and(crate::world::Player::is_human) { 1 } else { 5 };
        let first = target.unit().and_then(|u| u.owned_goal_queue(queue)?.goal(0)).unwrap_or(None);
        Some(Self::Place { queue, rings, orientation: Orientation::read(world, producer.class, first) })
    }
}

#[derive(Debug, PartialEq)]
pub enum Inheritance {
    Finished(Option<EEUnitActionID>),
    Build(Option<UnitHandle>),
    Board(Option<GoalId>),
    Approach([f32; 3]),
    Copy(Option<GoalId>),
    Move(Option<GoalId>),
    Skip,
}

impl Inheritance {
    /// BuildFields and LoadFields only return held handles and populate scratch IO.
    /// Read those targets with the order, after Suits has finished.
    fn suitable(world: &crate::World, queued: Option<GoalId>, created: Option<UnitHandle>) -> Self {
        let Some(order) = world.goals().get(queued) else { return Self::Copy(queued) };
        match order.kind {
            EEUnitGoalKind::kGoalBuildRepair => Self::Build(match &order.state {
                crate::world::GoalKind::Build(build) => build.target(),
                _ => None,
            }),
            EEUnitGoalKind::kGoalLoadGarrison => {
                if crate::units::rec::unit_and_class_in(world, created)
                    .is_some_and(|(_, class)| class.is_some_and(|c| c.fields.can_garrison))
                {
                    return Self::Board(queued);
                }
                match &order.state {
                    crate::world::GoalKind::Load(load) if load.container().is_some() => {
                        Self::Approach(crate::units::unit_geom::position_of_in(world, load.container()))
                    }
                    _ => Self::Skip,
                }
            }
            _ => Self::Copy(queued),
        }
    }
}

/// Resolve the location callback before placing the inherited order. The
/// callback may replace the goal, so check its current kind after placement.
pub enum OrderStep<'a> {
    Inspect([f32; 3]),
    Place { producer: Option<UnitHandle>, to: [i32; 2], adjusted: &'a mut [[f32; 4]; 4] },
}

pub enum Adjustment {
    Place([f32; 3]),
    Gather(GoalId),
    Keep,
}

/// Movement callbacks can alter both the class and the position between passes.
enum SpawnAlignment {
    Ship,
    Flight,
    Done,
}
impl SpawnAlignment {
    #[cfg(not(test))]
    fn advance(
        &mut self,
        world: &mut crate::World,
        product: UnitQueries,
        placement: [[f32; 4]; 4],
    ) -> Option<[[f32; 4]; 4]> {
        let created = product.unit;
        if let Some(transform) = self.next_transform(world, product, placement) {
            return Some(transform);
        }
        let unit = crate::world::UnitView::from_world_handle(world, created)?;
        let (x, y) = unit.tile_or_far();
        let player = unit.player_in(world).map_or(0, |p| p.id());
        if world
            .area_effects
            .spawn_cloak_in(world, created?, player, ee_base::math::types::Ge2DPoint { x: x as f32, y: y as f32 })
            .covered_in(world)
        {
            crate::units::player_rest::CloakChange::Cloakable(true).apply_in(world.units_mut(), created);
        }
        None
    }

    fn next_transform(
        &mut self,
        world: &crate::World,
        product: UnitQueries,
        placement: [[f32; 4]; 4],
    ) -> Option<[[f32; 4]; 4]> {
        use ee_base::math::{transform::RotationOrder, types::GeTransformation};
        loop {
            let align = match self {
                Self::Ship => {
                    *self = Self::Flight;
                    world.unit_classes().by_handle(product.class).is_some_and(|c| c.fields.domains.has(Domains::SEA))
                }
                Self::Flight => {
                    *self = Self::Done;
                    world
                        .unit_classes()
                        .by_handle_or_pending(product.class)
                        .is_some_and(|c| crate::units::cls_dispatch::flies_over(c.fields.category, c.fields.domains))
                }
                Self::Done => return None,
            };
            if align {
                let mut transform = crate::units::rec::unit_in(world, product.unit)?.physical_model.location;
                let yaw = GeTransformation { m: placement }.orientation().yaw;
                transform.set_orientation(RotationOrder::Ypr, yaw, 0., 0.);
                return Some(transform.m);
            }
        }
    }
}

pub trait Production: UcRust + crate::units::uc_body::UnitActionHost {
    #[cfg(test)]
    fn dock_ship_placement(
        &mut self,
        point: [f32; 3],
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        face: bool,
        facing_only: bool,
        m: &mut [[f32; 4]; 4],
    ) -> bool;

    fn create_for_producer(
        &mut self,
        unit: Option<UnitHandle>,
        class: Option<UnitClassHandle>,
        m: [[f32; 4]; 4],
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle>;
    fn finish_placement(
        &mut self,
        product: UnitQueries,
        placement: [[f32; 4]; 4],
        adjusted: &mut [[f32; 4]; 4],
        sim_world: &mut crate::World,
    );
    #[cfg(test)]
    fn production_site(
        &mut self,
        producer: UnitQueries,
        made: Option<UnitClassHandle>,
        sim_world: &crate::World,
    ) -> ProductionSite;
    #[cfg(not(test))]
    fn place_product(
        &mut self,
        producer: UnitQueries,
        made: Option<UnitClassHandle>,
        orientation: ([f32; 3], bool),
        rings: i32,
        placement: &mut [[f32; 4]; 4],
        sim_world: &mut crate::World,
    ) -> bool;
    fn creation_sound(
        &mut self,
        producer: Option<UnitHandle>,
        created: Option<UnitHandle>,
        sim_world: &mut crate::World,
    );
    fn next_order(
        &mut self,
        producer: Option<UnitHandle>,
        queue: usize,
        index: &mut usize,
        created: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Inheritance;
    fn inherit_build_target(
        &mut self,
        created: Option<UnitHandle>,
        target: Option<UnitHandle>,
        sim_world: &mut crate::World,
    );
    fn copy_order(
        &mut self,
        queued: Option<GoalId>,
        created: Option<UnitHandle>,
        board: bool,
        sim_world: &mut crate::World,
    ) -> Option<GoalId>;
    fn adjust_order(
        &mut self,
        created: Option<UnitHandle>,
        goal: Option<GoalId>,
        step: OrderStep<'_>,
        sim_world: &mut crate::World,
    ) -> Adjustment;
    fn production_route(
        &mut self,
        producer: UnitQueries,
        made: Option<UnitClassHandle>,
        sim_world: &mut crate::World,
    ) -> Option<ProductionRoute>;
    fn load_aircraft(&mut self, unit: Option<UnitHandle>, created: Option<UnitHandle>, sim_world: &mut crate::World);
    fn create_carrier_aircraft(&mut self, carrier: Option<UnitHandle>, sim_world: &mut crate::World);
}
/// `ProduceUnit(unit, made, arg)` of class `class`: whether `made` was produced (see the module).
pub fn produce_unit<H: Production + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    made: Option<UnitClassHandle>,
    arg: bool,
    sim_world: &mut crate::World,
) -> bool {
    let mut placement = identity();
    let mut adjusted = identity();
    let mut goal_point = [0.0f32; 3];
    let mut goal_position = [0.0f32; 3];
    let producer = UnitQueries { unit, class };
    let Some(route) = h.production_route(producer, made, sim_world) else {
        return false;
    };
    let created = if let ProductionRoute::Place { rings, orientation, .. } = route {
        let have_goal_point = match orientation {
            Orientation::None => false,
            Orientation::Goal { first, face } => {
                h.read_goal_location(Some(first), &mut goal_point, sim_world);
                face
            }
            Orientation::Attack(point) => {
                goal_point = point;
                true
            }
        };
        #[cfg(not(test))]
        let placed = h.place_product(producer, made, (goal_point, have_goal_point), rings, &mut placement, sim_world);
        #[cfg(test)]
        let placed = {
            let site = h.production_site(producer, made, sim_world);
            let domains = site.domains;
            if domains.has(Domains::SEA | Domains::SPACE) {
                h.dock_ship_placement(
                    goal_point,
                    made,
                    unit,
                    have_goal_point,
                    domains.has(Domains::SEA),
                    &mut placement,
                )
            } else {
                h.find_placement(
                    &site.ground(unit, made, goal_point, have_goal_point, rings),
                    &mut placement,
                    sim_world,
                )
            }
        };
        if !placed {
            return false;
        }
        let created = h.create_for_producer(unit, made, placement, sim_world);
        h.finish_placement(UnitQueries { unit: created, class: made }, placement, &mut adjusted, sim_world);
        created
    } else {
        placement[0][3] = -10000.;
        placement[1][3] = -10000.;
        let created = h.create_for_producer(unit, made, placement, sim_world);
        h.load_aircraft(unit, created, sim_world);
        h.create_carrier_aircraft(created, sim_world);
        created
    };
    if created.is_none() {
        return false;
    }
    let live_queue = match route {
        ProductionRoute::Place { queue, .. } if h.first_queued_goal(unit, queue, sim_world).is_some() => Some(queue),
        _ => None,
    };
    if let Some(queue) = live_queue {
        h.clear_goal_queue(created, sim_world);
        // Earlier callbacks can change the producer's queue. Read one order at a time.
        let mut i = 0;
        loop {
            let mut goal = match h.next_order(unit, queue, &mut i, created, sim_world) {
                Inheritance::Finished(action) => {
                    if let Some(action) = action {
                        h.start_unit_action(created, action, sim_world);
                        h.unit_action_changed(created, sim_world);
                    }
                    break;
                }
                Inheritance::Build(target) => {
                    h.inherit_build_target(created, target, sim_world);
                    continue;
                }
                Inheritance::Board(queued) => h.copy_order(queued, created, true, sim_world),
                Inheritance::Approach(point) => {
                    goal_position = point;
                    Some(h.new_location(goal_position, sim_world))
                }
                Inheritance::Skip => continue,
                Inheritance::Copy(queued) => h.copy_order(queued, created, false, sim_world),
                Inheritance::Move(queued) => {
                    h.read_goal_location(queued, &mut goal_position, sim_world);
                    Some(h.new_location(goal_position, sim_world))
                }
            };
            if goal.is_none() {
                continue;
            }
            let mut adjustment = h.adjust_order(created, goal, OrderStep::Inspect(goal_position), sim_world);
            if let Adjustment::Place(point) = adjustment {
                goal_position = point;
                let to = [floor(point[0]), floor(point[1])];
                adjustment = h.adjust_order(
                    created,
                    goal,
                    OrderStep::Place { producer: unit, to, adjusted: &mut adjusted },
                    sim_world,
                );
            }
            if let Adjustment::Gather(gather) = adjustment {
                goal = Some(gather);
                h.edit_unit(created, UnitEdit::GatherBehavior, sim_world);
            }
            h.queue_goal(created, goal, sim_world);
        }
    } else if matches!(route, ProductionRoute::Place { .. }) {
        if let Some(goal) = default_fishing_order(sim_world, created) {
            h.queue_goal(created, Some(goal), sim_world);
            h.start_unit_action(created, EEUnitActionID::kActionFindNewResource, sim_world);
            h.unit_action_changed(created, sim_world);
        }
    }
    h.creation_sound(unit, created, sim_world);
    if arg {
        h.stop_unit_effect(unit, sim_world);
    }
    true
}

/// Give a new human fishing boat one initial job when its dock has no
/// rally orders. This is a launch decision, so Stop and move remain final.
fn default_fishing_order(world: &mut crate::World, created: Option<UnitHandle>) -> Option<GoalId> {
    let (boat, class) = rec::unit_and_class_in(world, created)?;
    if class?.fields.category != EEUnitCategory::kUnitCategoryNavalCitizen
        || !world.player(boat.rts.player?)?.is_human()
        || !boat.owned_goal_queue(0)?.is_empty()
    {
        return None;
    }
    goal_obj::GoalSeed::Gather { resource: None, storage: None }.insert_in(world, false)
}

use crate::units::{goal_obj, rec, rust_goal::GoalAction};
enum QueueStep {
    Assign(Inheritance),
    Test(Option<GoalId>, goal_obj::GoalCall),
    Start(goal_obj::GoalCall),
}
impl QueueStep {
    /// No delivery intervenes between the end of the producer queue
    /// and selecting the created unit's initial action.
    fn read(
        world: &crate::World,
        producer: Option<UnitHandle>,
        queue: usize,
        index: usize,
        created: Option<UnitHandle>,
        accepted: Option<Option<GoalId>>,
    ) -> Self {
        if let Some(goal) = accepted {
            let order = Inheritance::suitable(world, goal, created);
            if order != Inheritance::Skip {
                return Self::Assign(order);
            }
        }
        let queued = rec::unit_in(world, producer).and_then(|u| u.owned_goal_queue(queue)?.goal(index));
        if let Some(goal) = queued {
            return Self::Test(goal, goal_obj::GoalRecord::in_world(world, goal).prepare(goal, GoalAction::Suits).2);
        }
        let goal = rec::unit_in(world, created).and_then(|u| u.complex.goal_state);
        if goal.is_none() {
            return Self::Assign(Inheritance::Finished(None));
        }
        Self::Start(goal_obj::GoalRecord::in_world(world, goal).prepare(goal, GoalAction::StartAction).2)
    }
}

// Ships launched at different docks have no shared formation. Reserve the
// endpoints of earlier launches as well as berths already in use, so the
// normal terrain search can keep looking past the first occupied point.
fn ship_berths(world: &crate::World, created: Option<UnitHandle>) -> Vec<([f32; 3], f32)> {
    let Some(ship) = crate::world::UnitView::from_world_handle(world, created) else { return vec![] };
    let Some(class) = ship.class_in(world) else { return vec![] };
    if class.category() != EEUnitCategory::kUnitCategoryNaval {
        return vec![];
    }
    let Some(owner) = ship.player_in(world) else { return vec![] };
    let width = class.unit_class().fields.outer_collision_sphere;
    // Docks can finish on the same tick, before the new ships join the owner's list.
    let launches = owner.pending_units().iter().filter_map(|&id| crate::world::UnitView::from_world_handle(world, id));
    owner
        .units_in(world)
        .chain(launches)
        .filter_map(|peer| {
            if peer.key() == ship.key()
                || !peer.is_complex()
                || peer.hit_points() <= 0
                || peer.container_key().is_some()
            {
                return None;
            }
            let peer_class = peer.class_in(world)?;
            if peer_class.category() != EEUnitCategory::kUnitCategoryNaval {
                return None;
            }
            let point = match world.goals().kind_state(peer.active_goal_id().or_else(|| peer.goal_id())) {
                Some(crate::world::GoalKind::Location(goal)) if !goal.auto_waypoint => goal.location,
                None if peer.complex_fields().velocity == 0. => peer.location_in(world),
                _ => return None,
            };
            let gap = (width + peer_class.unit_class().fields.outer_collision_sphere) * 0.5;
            Some((point, gap * gap))
        })
        .collect()
}

fn berth_free(berths: &[([f32; 3], f32)], [x, y, _]: [f32; 3]) -> bool {
    berths.iter().all(|&([px, py, _], gap2)| {
        let (dx, dy) = (x - px, y - py);
        dx * dx + dy * dy >= gap2
    })
}

#[cfg(not(test))]
pub(crate) mod game {
    use super::*;

    fn active_load(world: &crate::World, queued: Option<GoalId>) -> Option<goal_obj::GoalCall> {
        let source = world.goals().get(queued)?;
        let (EEUnitGoalKind::kGoalLoadGarrison, crate::world::GoalKind::Load(manifest)) = (source.kind, &source.state)
        else {
            return None;
        };
        let active = rec::unit_in(world, manifest.container())?.complex.active_goal?;
        let order = goal_obj::GoalRecord::in_world(world, active);
        (order.base?.kind == EEUnitGoalKind::kGoalLoadGarrison)
            .then(|| order.prepare(Some(active), GoalAction::LoadAddUnit).2)
    }

    fn gather_target(
        world: &crate::World,
        created: Option<UnitHandle>,
        order: goal_obj::GoalRecord<'_>,
    ) -> Option<Option<UnitHandle>> {
        let (_, class) = rec::unit_and_class_in(world, created)?;
        if !matches!(
            class?.fields.category,
            EEUnitCategory::kUnitCategoryLandCitizen | EEUnitCategory::kUnitCategoryNavalCitizen
        ) {
            return None;
        }
        let crate::world::GoalKind::AttackUnit(attack) = order.kind? else { return None };
        let target = attack.target;
        let record = rec::unit_in(world, target)?;
        let tile = record.rts.tile_or_far().map(i64::from).into();
        crate::units::eu_body::gather_class_in(world, (created, target), tile, (false, true))?;
        Some(target)
    }
    fn place(world: &crate::World, request: FindPlacement, matrix: &mut [[f32; 4]; 4]) -> bool {
        let mut transform = ee_base::math::types::GeTransformation { m: *matrix };
        let berths = ship_berths(world, request.unit);
        let found = crate::units::uu_ffi::place_at(
            &mut crate::units::uu_cases::View(world),
            request,
            &mut transform,
            world,
            |point| berth_free(&berths, point),
        );
        *matrix = transform.m;
        found
    }

    fn order_placement(
        world: &crate::World,
        producer: Option<UnitHandle>,
        created: Option<UnitHandle>,
        to: [i32; 2],
    ) -> Option<FindPlacement> {
        use crate::units::uu::PlacementReader;
        let view = &mut crate::units::uu_cases::View(world);
        let from = rec::unit_in(view.0, created).map_or([0; 2], |u| u.rts.tile_or_far());
        let capture = crate::units::uu_line::CombatCapture::new(&view.0.shared.recording);
        let line = crate::units::uu_line::tile_line_recorded(
            crate::app::capture_record::Record::commit,
            &capture,
            from,
            to,
            true,
            true,
        );
        let map = view.map_handle();
        let at = order_tile(line, |point| {
            let tile = view.tile_handle(map, point);
            crate::units::uu_ffi::stand_check(view, point, created, tile, world)
        })?;
        let radius = rec::unit_and_class_in(view.0, created)
            .and_then(|(_, class)| class)
            .map_or(0., |class| class.fields.outer_collision_sphere);
        let origin = rec::unit_in(view.0, producer).map_or([0.; 3], |u| {
            let m = &u.physical_model.location.m;
            [m[0][3], m[1][3], m[2][3]]
        });
        Some(FindPlacement::for_order(created, origin, radius, at))
    }

    impl Production for crate::units::uc_body::game::SessionGame<'_> {
        fn place_product(
            &mut self,
            producer: UnitQueries,
            made: Option<UnitClassHandle>,
            (point, face): ([f32; 3], bool),
            rings: i32,
            placement: &mut [[f32; 4]; 4],
            sim_world: &mut crate::World,
        ) -> bool {
            use crate::units::eu_more::UnitRecords;
            self.records.records(
                |world| {
                    let site = ProductionSite::read(world, producer, made);
                    let domains = site.domains;
                    if !domains.has(Domains::SEA | Domains::SPACE) {
                        let request = site.ground(producer.unit, made, point, face, rings);
                        return place(world, request, placement);
                    }
                    crate::units::uu_ffi::dock_ship_placement_in(
                        world,
                        point,
                        (made, producer.unit),
                        (face, domains.has(Domains::SEA)),
                        placement,
                    )
                },
                sim_world,
            )
        }

        fn create_for_producer(
            &mut self,
            unit: Option<UnitHandle>,
            class: Option<UnitClassHandle>,
            m: [[f32; 4]; 4],
            sim_world: &mut crate::World,
        ) -> Option<UnitHandle> {
            crate::units::uck_dispatch::game::produce_at(self.records.owner, unit, class, m, sim_world)
        }
        fn finish_placement(
            &mut self,
            product: UnitQueries,
            placement: [[f32; 4]; 4],
            adjusted: &mut [[f32; 4]; 4],
            sim_world: &mut crate::World,
        ) {
            let mut alignment = SpawnAlignment::Ship;
            let created = product.unit;
            use crate::units::eu_more::UnitRecords;
            while let Some(transform) =
                self.records.records(|world| alignment.advance(world, product, placement), sim_world)
            {
                *adjusted = transform;
                self.apply_transform(created, adjusted, sim_world);
            }
        }
        fn creation_sound(
            &mut self,
            producer: Option<UnitHandle>,
            created: Option<UnitHandle>,
            sim_world: &mut crate::World,
        ) {
            use crate::units::audio::{self, Playback};
            use crate::units::cu_records::RecordQuery;
            #[derive(Clone, Copy)]
            struct LocalCreation(Option<UnitHandle>);
            impl RecordQuery for LocalCreation {
                type Value = Option<audio::Cue>;
                fn resolve(self, world: &crate::World, producer: Option<UnitHandle>) -> Self::Value {
                    let local = crate::units::cu_view::LocalOwnership.resolve(world, producer);
                    audio::UnitCue::Creation.resolve(world, self.0).filter(|_| local.owner == local.viewer)
                }
            }
            if let Some(cue) = LocalCreation(created).live_in(self.records.owner, producer, sim_world) {
                cue.play(self.records.owner, Playback::DefaultVolume, sim_world);
            }
        }
        fn inherit_build_target(
            &mut self,
            created: Option<UnitHandle>,
            target: Option<UnitHandle>,
            sim_world: &mut crate::World,
        ) {
            crate::units::cu_cargo::add_build_target(
                &mut crate::units::cu_body::game::Game::for_owner(self.records.owner),
                created,
                target,
                sim_world,
            );
        }
        fn next_order(
            &mut self,
            producer: Option<UnitHandle>,
            queue: usize,
            index: &mut usize,
            created: Option<UnitHandle>,
            sim_world: &mut crate::World,
        ) -> Inheritance {
            let owner = self.records.owner;
            let mut accepted = None;
            loop {
                let phase = self.map_records(
                    |world| QueueStep::read(world, producer, queue, *index, created, accepted.take()),
                    sim_world,
                );
                match phase {
                    QueueStep::Assign(order) => return order,
                    QueueStep::Start(call) => {
                        let action = call.invoke_in(owner, crate::units::rust_goal::GoalArgs::None, sim_world);
                        return Inheritance::Finished(EEUnitActionID::from_id(action as u32));
                    }
                    QueueStep::Test(goal, suits) => {
                        *index += 1;
                        if suits.invoke_in(owner, crate::units::rust_goal::GoalArgs::Unit(created), sim_world) == 0 {
                            return Inheritance::Move(goal);
                        }
                        accepted = Some(goal);
                    }
                }
            }
        }
        fn copy_order(
            &mut self,
            queued: Option<GoalId>,
            created: Option<UnitHandle>,
            board: bool,
            sim_world: &mut crate::World,
        ) -> Option<GoalId> {
            let goal = self.clone_goal(queued, sim_world);
            let mut notify = Some(goal);
            let mut boarding = board.then_some(queued);
            // A clone can replace the queued order. AddCreatedUnit can then
            // change the container again, so resume only after that call.
            while notify.is_some() || boarding.is_some() {
                let call = self.map_records(
                    |world| {
                        if let Some(copy) = notify.take() {
                            let order = goal_obj::GoalRecord::in_world(world, copy);
                            if matches!(
                                order.base.map(|base| base.kind),
                                Some(EEUnitGoalKind::kGoalLoadTransport | EEUnitGoalKind::kGoalLoadGarrison)
                            ) {
                                return Some(order.prepare(copy, GoalAction::AddCreatedUnit).2);
                            }
                        }
                        active_load(world, boarding.take()?)
                    },
                    sim_world,
                );
                if let Some(call) = call {
                    call.invoke_in(self.records.owner, crate::units::rust_goal::GoalArgs::Unit(created), sim_world);
                }
            }
            goal
        }
        fn adjust_order(
            &mut self,
            created: Option<UnitHandle>,
            goal: Option<GoalId>,
            step: OrderStep<'_>,
            sim_world: &mut crate::World,
        ) -> Adjustment {
            let owner = self.records.owner;
            use crate::units::eu_more::UnitRecords;
            let (location, gather) = self.records.records(
                |world| {
                    let seed = match step {
                        OrderStep::Inspect(point) => Some(point),
                        OrderStep::Place { producer, to, adjusted } => {
                            if order_placement(world, producer, created, to)
                                .is_some_and(|request| place(world, request, adjusted))
                            {
                                let at = [adjusted[0][3], adjusted[1][3], adjusted[2][3]];
                                crate::units::goal_calls::location_goal_set_point_in(world, goal, at);
                            }
                            None
                        }
                    };
                    let order = goal_obj::GoalRecord::in_world(world, goal);
                    match order.base.map(|g| g.kind) {
                        Some(EEUnitGoalKind::kGoalLocation) => {
                            (seed.map(|point| (point, order.prepare(goal, GoalAction::Location).2)), None)
                        }
                        Some(EEUnitGoalKind::kGoalAttackUnit) => {
                            let gather = gather_target(world, created, order).map(|resource| {
                                goal_obj::GoalSeed::Gather { resource, storage: None }
                                    .insert_in(world, true)
                                    .expect("a gather goal accepts absent targets")
                            });
                            (None, gather)
                        }
                        _ => (None, None),
                    }
                },
                sim_world,
            );
            if let Some((point, call)) = location {
                return Adjustment::Place(call.point_for_owner(owner, point, sim_world));
            }
            let Some(gather) = gather else { return Adjustment::Keep };
            goal_obj::delete_goal_in(owner, goal, sim_world);
            Adjustment::Gather(gather)
        }
        fn production_route(
            &mut self,
            producer: UnitQueries,
            made: Option<UnitClassHandle>,
            sim_world: &mut crate::World,
        ) -> Option<ProductionRoute> {
            use crate::units::eu_more::UnitRecords;
            self.records.records(
                |world| {
                    let player = rec::player_key_in(world, producer.resolve(world).unit().and_then(|u| u.rts.player));
                    // Production records any computer cap recount before population.
                    // One extra slot for every product, as the original's EEPlayer. Its computer player had 50 for
                    // citizens while it filled a garrison or a fortress was due (docs/progress/base-class-calls.md).
                    let limit = crate::cp::player_game::production_limit(world, player).wrapping_add(1);
                    let population = crate::units::player_econ::game::population_in(
                        world,
                        player,
                        crate::units::player_views::TotalPopulation { pending: true, garrisoned: false },
                    );
                    ProductionRoute::read(world, producer, made, (population, limit), |control| {
                        let airport = world.units().id_of_handle(producer.unit);
                        control.map_or(0, |id| {
                            airport.map_or(-1, |airport| crate::units::atc::airport_room(world, id, airport))
                        })
                    })
                },
                sim_world,
            )
        }
        fn load_aircraft(
            &mut self,
            unit: Option<UnitHandle>,
            created: Option<UnitHandle>,
            sim_world: &mut crate::World,
        ) {
            crate::units::cu_cargo::load_cargo(
                &mut crate::units::cu_body::game::Game::for_owner(self.records.owner),
                unit,
                created,
                true,
                false,
                sim_world,
            );
        }
        fn create_carrier_aircraft(&mut self, carrier: Option<UnitHandle>, sim_world: &mut crate::World) {
            let plan = self.map_records(
                |world| {
                    let (_, class) = rec::unit_and_class_in(world, carrier)?;
                    class?
                        .fields
                        .is_paratrooper_bomber
                        .then(|| crate::units::uca_air::CarrierLoad::read(world, carrier, None))
                },
                sim_world,
            );
            if let Some(plan) = plan {
                crate::units::uca_air::carrier_aircraft(self, carrier, plan, sim_world);
            }
        }
    }
    impl UcRust for crate::units::uc_body::game::SessionGame<'_> {
        fn find_placement(&mut self, p: &FindPlacement, m: &mut [[f32; 4]; 4], sim_world: &crate::World) -> bool {
            crate::units::uu_ffi::find_placement_of_in(self.records.owner, p, m, sim_world)
        }
    }
}

#[cfg(test)]
#[path = "uc_produce_tests.rs"]
mod tests;
