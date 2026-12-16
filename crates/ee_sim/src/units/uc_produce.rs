//! `EEUnitClass::ProduceUnit` over its C++ statements (the units' lane, round 6; was EEUnitClass.cpp): the
//! population check, an aircraft or projectile loaded into its producer (or the air traffic's cargo), any other
//! unit placed by the producer (a ship at its dock, by its queued goal's point), its yaw aligned, its cloak, and
//! the producer's queued goals handed on (clones, build targets, garrisons, a location moved onto standable
//! ground, a citizen's attack turned into gathering), the creation sound and effect.
use crate::units::{uc_body::*, unit_queries::UnitQueries};

const UNIT_TYPE_CP_MISSILE_BASE: u32 = 0x2ed;
const UNIT_TYPE_AIRPORT: i64 = 0x42;
const UNIT_TYPE_NAVY_YARD: u32 = 0x41;
const CATEGORY_MISSILE: i64 = 0xc;
const CATEGORY_PROJECTILE: i64 = 9;
#[cfg(not(test))]
const CATEGORY_LAND_CITIZEN: i64 = 6;
#[cfg(not(test))]
const CATEGORY_NAVAL_CITIZEN: i64 = 0x16;
const FAMILY_HELICOPTER: i64 = 0x10;
const MOVEMENT_SEA: i64 = 4;
const MOVEMENT_SPACE: i64 = 8;
const GOAL_LOCATION: u8 = crate::unit_ids::EEUnitGoalKind::kGoalLocation as u8;
const GOAL_ATTACK_UNIT: u8 = crate::unit_ids::EEUnitGoalKind::kGoalAttackUnit as u8;
const GOAL_BUILD_REPAIR: u8 = crate::unit_ids::EEUnitGoalKind::kGoalBuildRepair as u8;
const GOAL_LOAD_GARRISON: u8 = crate::unit_ids::EEUnitGoalKind::kGoalLoadGarrison as u8;
/// `k447AFC` (the location's rings per outer sphere)
const RINGS_PER_SPHERE: f32 = 10.0;

/// Input to `find_placement_of_in`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FindPlacement {
    pub point: [f32; 3],
    pub unit: u64,
    pub class: u64,
    pub x: u32,
    pub y: u32,
    pub size: i32,
    pub rings: i32,
    pub flags: [bool; 4],
    pub target: u64,
}

/// The unit utilities' Rust the body calls (their FFI functions, as the C++ called them).
pub trait UcRust: UcHost {
    fn find_placement(&mut self, p: &FindPlacement, m: &mut [[f32; 4]; 4]) -> bool;
}

fn identity() -> [[f32; 4]; 4] {
    let mut m = [[0.0; 4]; 4];
    for (i, row) in m.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    m
}

/// `UMFloor` (cu_body.rs's)
fn floor(value: f32) -> i32 {
    let rounded = ee_base::math::um::lrintf(value);
    if rounded as f32 > value {
        rounded.wrapping_sub(1)
    } else {
        rounded
    }
}

#[derive(Default)]
pub struct TrafficLoad {
    pub control: Option<crate::ids::AtcId>,
    pub used: i32,
    pub capacity: i32,
}

impl TrafficLoad {
    fn read(world: &crate::World, producer: u64, traffic: i32) -> Self {
        let control = world
            .units()
            .get_by_handle(producer)
            .and_then(|unit| crate::units::atc::controller(world, unit, i64::from(traffic)));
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

    fn read(world: &crate::World, unit: u64, product: Option<&crate::world::UnitClass>) -> Option<Self> {
        let product = product?;
        let producer = crate::units::rec::unit_and_class_in(world, unit);
        let base = producer.and_then(|(_, class)| class);
        let category = i64::from(product.fields.mCategory);
        let missile =
            category == CATEGORY_MISSILE && base.is_some_and(|c| c.fields.mUnitType == UNIT_TYPE_CP_MISSILE_BASE);
        if !missile && !crate::units::cls_dispatch::is_aircraft(product) && category != CATEGORY_PROJECTILE {
            return None;
        }
        let traffic = product.fields.mAirTrafficType;
        Some(if traffic != 0 {
            Self::Airport(TrafficLoad::read(world, unit, traffic))
        } else {
            Self::Local {
                capacity: base.map_or(0, |c| c.fields.mTransportCapacity),
                room: producer.map_or(0, |(u, _)| u.complex.mCargoRoom),
            }
        })
    }
}

/// Only an airport attack resolves its target directly. Other orders can
/// invoke goal logic, so request their location after releasing the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Orientation {
    None,
    Goal { first: u64, face: bool },
    Attack([f32; 3]),
}

impl Orientation {
    fn read(world: &crate::World, class: u64, first: u64) -> Self {
        if first == 0 {
            return Self::None;
        }
        let airport =
            world.unit_classes().by_handle(class).is_some_and(|c| i64::from(c.fields.mUnitType) == UNIT_TYPE_AIRPORT);
        if !airport || super::goal_obj::goal_kind_at_in(world, first as usize) != GOAL_ATTACK_UNIT {
            return Self::Goal { first, face: !airport };
        }
        let Some(crate::world::GoalKind::AttackUnit(attack)) = world.goals().kind_state(first) else {
            return Self::None;
        };
        let target = attack.target;
        if target == 0 {
            return Self::None;
        }
        let complex = super::rec::complex_handle_in(world, target);
        let container = super::rec::unit_in(world, complex)
            .and_then(|u| u.complex.mContainer)
            .and_then(|id| world.units().handle_of(id));
        Self::Attack(super::unit_geom::position_of_in(world, container.unwrap_or(target)))
    }
}

/// Ground placement must use the live producer after any goal callbacks.
pub struct ProductionSite {
    domains: u8,
    tile: [i32; 2],
    size: i32,
    human: bool,
}

impl ProductionSite {
    fn read(world: &crate::World, producer: UnitQueries, made: u64) -> Self {
        let target = producer.resolve(world);
        Self {
            domains: world.unit_classes().by_handle(made).map_or(0, |c| c.fields.mDomains),
            tile: target.unit().map_or([0; 2], |u| [u.rts.mTileX, u.rts.mTileY]),
            size: world.unit_classes().by_handle(producer.class).map_or(0, |c| c.fields.mTileSize),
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
        made: u64,
        (population, limit): (i32, i32),
        free: impl FnOnce(Option<crate::ids::AtcId>) -> i32,
    ) -> Option<Self> {
        let unit = producer.unit;
        let product = world.unit_classes().by_handle(made);
        let weight = product.map_or(0, |c| c.fields.mWeight);
        if population.wrapping_add(weight) > limit {
            return None;
        }
        if let Some(boarding) = Boarding::read(world, unit, product) {
            let fits = boarding.fits(weight, free);
            return fits.then_some(Self::Aboard);
        }
        let target = producer.resolve(world);
        let base = target.unit().and_then(|u| world.class(u.unit.mUnitClass?));
        let queue = if product.is_some_and(|c| i64::from(c.fields.mFamily) == FAMILY_HELICOPTER)
            && base.is_none_or(|c| c.fields.mUnitType != UNIT_TYPE_NAVY_YARD)
        {
            2
        } else {
            1
        };
        let rings = if target.owner().is_some_and(crate::world::Player::is_human) { 1 } else { 5 };
        let first = target.unit().and_then(|u| u.owned_goal_queue(queue)?.goal(0)).unwrap_or(0);
        Some(Self::Place { queue, rings, orientation: Orientation::read(world, producer.class, first) })
    }
}

pub trait Production: UcRust + crate::units::uc_body::UnitActionHost {
    fn population_limit(&mut self, unit: u64) -> i32;
    fn can_stand_on(&mut self, tile: [i32; 2], unit: u64) -> bool;
    fn dock_ship_placement(
        &mut self,
        point: [f32; 3],
        class: u64,
        unit: u64,
        face: bool,
        facing_only: bool,
        m: &mut [[f32; 4]; 4],
    ) -> bool;

    fn create_for_producer(&mut self, unit: u64, class: u64, m: [[f32; 4]; 4]) -> u64;
    fn align_yaw(&mut self, unit: u64, placement: [[f32; 4]; 4], adjusted: &mut [[f32; 4]; 4]);
    fn production_site(&mut self, producer: UnitQueries, made: u64) -> ProductionSite;
    fn flies_over(&mut self, class: u64) -> bool;
    fn cloak_at_spawn(&mut self, created: u64);
    fn creation_sound(&mut self, producer: u64, created: u64);
    fn inherit_build_target(&mut self, created: u64, goal: u64);
    fn can_garrison(&mut self, created: u64) -> bool;
    fn load_container(&mut self, goal: u64) -> u64;
    fn add_to_load(&mut self, container: u64, created: u64);
    fn add_created(&mut self, goal: u64, created: u64);
    fn copy_order(&mut self, queued: u64, created: u64) -> u64 {
        let goal = self.clone_goal(queued);
        if matches!(self.goal_type(goal), 7 | 12) {
            self.add_created(goal, created);
        }
        goal
    }
    fn collision_sphere(&mut self, unit: u64) -> f32;
    fn is_citizen(&mut self, unit: u64) -> bool;
    fn gather_instead(&mut self, created: u64, attack: u64) -> Option<u64>;
    fn goal_action(&mut self, goal: u64) -> u32;
    fn production_population(&mut self, unit: u64) -> i32;
    fn production_route(&mut self, producer: UnitQueries, made: u64, budget: (i32, i32)) -> Option<ProductionRoute>;
    fn load_aircraft(&mut self, unit: u64, created: u64);
    fn create_carrier_aircraft(&mut self, carrier: u64);
    /// The recorded line goes from the created unit to the goal, including both ends.
    fn production_line(&mut self, created: u64, to: [i32; 2]) -> Vec<(i32, i32)>;
    fn set_goal_location(&mut self, goal: u64, [x, y, z]: [f32; 3]) {
        crate::units::goal_calls::location_goal_set_point_for(self.action_owner(), goal, [x, y, z]);
    }
}
/// `ProduceUnit(unit, made, arg)` of class `class`: whether `made` was produced (see the module).
pub fn produce_unit<H: Production + ?Sized>(h: &mut H, class: u64, unit: u64, made: u64, arg: bool) -> bool {
    let mut placement = identity();
    let mut adjusted = identity();
    let mut goal_point = [0.0f32; 3];
    let mut goal_position = [0.0f32; 3];
    // GetExtraPopulation grants one slot for every type.
    let limit = h.population_limit(unit).wrapping_add(1);
    let population = h.production_population(unit);
    let producer = UnitQueries { unit, class };
    let Some(route) = h.production_route(producer, made, (population, limit)) else {
        return false;
    };
    let created = if let ProductionRoute::Place { rings, orientation, .. } = route {
        let have_goal_point = match orientation {
            Orientation::None => false,
            Orientation::Goal { first, face } => {
                h.read_goal_location(first, &mut goal_point);
                face
            }
            Orientation::Attack(point) => {
                goal_point = point;
                true
            }
        };
        let site = h.production_site(producer, made);
        let domains = i64::from(site.domains);
        let placed = if domains & MOVEMENT_SEA != 0 {
            h.dock_ship_placement(goal_point, made, unit, have_goal_point, true, &mut placement)
        } else if domains & MOVEMENT_SPACE != 0 {
            h.dock_ship_placement(goal_point, made, unit, have_goal_point, false, &mut placement)
        } else {
            let [x, y] = site.tile.map(|v| v as u32);
            let find = FindPlacement {
                point: goal_point,
                unit: 0,
                class: made,
                x,
                y,
                size: site.size,
                rings,
                flags: [!site.human, false, have_goal_point, false],
                target: unit,
            };
            h.find_placement(&find, &mut placement)
        };
        if !placed {
            return false;
        }
        let created = h.create_for_producer(unit, made, placement);
        if i64::from(h.class_profile(made).domains) & MOVEMENT_SEA != 0 {
            h.align_yaw(created, placement, &mut adjusted);
        }
        if h.flies_over(made) {
            h.align_yaw(created, placement, &mut adjusted);
        }
        h.cloak_at_spawn(created);
        created
    } else {
        placement[0][3] = -10000.;
        placement[1][3] = -10000.;
        let created = h.create_for_producer(unit, made, placement);
        h.load_aircraft(unit, created);
        h.create_carrier_aircraft(created);
        created
    };
    if created == 0 {
        return false;
    }
    let live_queue = match route {
        ProductionRoute::Place { queue, .. } if h.first_queued_goal(unit, queue) != 0 => Some(queue),
        _ => None,
    };
    if let Some(queue) = live_queue {
        h.clear_goal_queue(created);
        // Earlier callbacks can change the producer's queue. Read one order at a time.
        let mut i = 0;
        while let Some(queued) = h.queued_goal_at(unit, (queue, i)) {
            i += 1;
            let mut goal: u64;
            if h.goal_suits(queued, created) {
                let kind = h.goal_type(queued);
                if kind == GOAL_BUILD_REPAIR {
                    h.inherit_build_target(created, queued);
                    continue;
                } else if kind == GOAL_LOAD_GARRISON {
                    if h.can_garrison(created) {
                        goal = h.copy_order(queued, created);
                        let container = h.load_container(queued);
                        h.add_to_load(container, created);
                    } else {
                        let container = h.load_container(queued);
                        if container == 0 {
                            continue;
                        }
                        goal_position = h.world_position(container);
                        goal = h.new_location(goal_position);
                    }
                } else {
                    goal = h.copy_order(queued, created);
                }
            } else {
                h.read_goal_location(queued, &mut goal_position);
                goal = h.new_location(goal_position);
            }
            if goal == 0 {
                continue;
            }
            if h.goal_type(goal) == GOAL_LOCATION {
                h.read_goal_location(goal, &mut goal_position);
                let line = h.production_line(created, [floor(goal_position[0]), floor(goal_position[1])]);
                if let Some((x, y)) = line.into_iter().rev().find(|&(x, y)| h.can_stand_on([x, y], created)) {
                    let sphere = h.collision_sphere(created);
                    let rings = ee_base::math::um::lrintf(sphere * RINGS_PER_SPHERE);
                    let find = FindPlacement {
                        point: h.physical_position(unit),
                        unit: created,
                        class: 0,
                        x: x as u32,
                        y: y as u32,
                        size: 1,
                        rings,
                        flags: [true, true, true, false],
                        target: 0,
                    };
                    if h.find_placement(&find, &mut adjusted) {
                        let at = [adjusted[0][3], adjusted[1][3], adjusted[2][3]];
                        h.set_goal_location(goal, at);
                    }
                }
            }
            if h.goal_type(goal) == GOAL_ATTACK_UNIT && h.is_citizen(created) {
                if let Some(gather) = h.gather_instead(created, goal) {
                    goal = gather;
                    h.edit_unit(created, UnitEdit::GatherBehavior);
                }
            }
            h.queue_goal(created, goal);
        }
        let current = h.current_goal(created);
        if current != 0 {
            let action = h.goal_action(current);
            h.start_unit_action(created, action);
            h.unit_action_changed(created);
        }
    }
    h.creation_sound(unit, created);
    if arg {
        h.stop_unit_effect(unit);
    }
    true
}

#[cfg(not(test))]
pub(crate) mod game {
    use super::*;

    use crate::units::rec;
    use crate::units::{goal_obj, rust_goal::GoalAction};
    impl Production for crate::units::uc_body::game::SessionGame<'_> {
        fn population_limit(&mut self, unit: u64) -> i32 {
            crate::units::player_econ::unit_population_limit(self.records.owner, unit)
        }
        fn can_stand_on(&mut self, tile: [i32; 2], unit: u64) -> bool {
            crate::units::uu_ffi::can_stand_on_in(self.records.owner, tile, unit)
        }
        fn dock_ship_placement(
            &mut self,
            point: [f32; 3],
            class: u64,
            unit: u64,
            face: bool,
            facing_only: bool,
            m: &mut [[f32; 4]; 4],
        ) -> bool {
            crate::units::uu_ffi::dock_ship_placement_in(
                self.records.owner,
                point,
                (class, unit),
                (face, facing_only),
                m,
            )
        }

        fn create_for_producer(&mut self, unit: u64, class: u64, m: [[f32; 4]; 4]) -> u64 {
            crate::units::uck_dispatch::game::produce_at(self.records.owner, unit, class, m)
        }
        fn align_yaw(&mut self, unit: u64, placement: [[f32; 4]; 4], adjusted: &mut [[f32; 4]; 4]) {
            use ee_base::math::{transform::RotationOrder, types::GeTransformation};
            let Some(mut adj) = rec::with_unit_in(self.records.owner, unit, |u| u.physical_model.location) else {
                return;
            };
            let yaw = GeTransformation { m: placement }.orientation().yaw;
            adj.set_orientation(RotationOrder::Ypr, yaw, 0., 0.);
            *adjusted = adj.m;
            self.apply_transform(unit, adjusted);
        }
        fn production_site(&mut self, producer: UnitQueries, made: u64) -> ProductionSite {
            self.map_records(|world| ProductionSite::read(world, producer, made))
        }
        fn flies_over(&mut self, class: u64) -> bool {
            crate::units::cls_dispatch::class_flies_over(class)
        }
        fn cloak_at_spawn(&mut self, created: u64) {
            crate::units::step::UnitStep::for_owner(self.records.owner, created, |step| {
                let world = step.world;
                let Some(unit) = step.key.and_then(|key| crate::world::UnitView::from_world_id(world, key)) else {
                    return;
                };
                let (x, y) = unit.tile_xy();
                let player = unit.player_in(world).map_or(0, |p| p.id());
                if world
                    .shared
                    .areas
                    .spawn_cloak_in(
                        world,
                        created,
                        player,
                        ee_base::math::types::Ge2DPoint { x: x as f32, y: y as f32 },
                    )
                    .covered_in(world)
                {
                    crate::units::player_rest::CloakChange::Cloakable(true).apply_in(world.units_mut(), created);
                }
            });
        }
        fn creation_sound(&mut self, producer: u64, created: u64) {
            use crate::units::audio::{self, Playback};
            use crate::units::cu_records::RecordQuery;
            #[derive(Clone, Copy)]
            struct LocalCreation(u64);
            impl RecordQuery for LocalCreation {
                type Value = Option<audio::Cue>;
                fn resolve(self, world: &crate::World, producer: u64) -> Self::Value {
                    let local = crate::units::cu_view::LocalOwnership.resolve(world, producer);
                    (local.owner == local.viewer.unwrap_or_default())
                        .then(|| audio::UnitCue::Creation.resolve(world, self.0))
                }
            }
            if let Some(cue) =
                LocalCreation(created).live_in(self.records.owner, producer).filter(|cue| cue.handle != 0)
            {
                cue.play(self.records.owner, Playback::DefaultVolume);
            }
        }
        fn inherit_build_target(&mut self, created: u64, goal: u64) {
            let target = goal_obj::invoke_in(self.records.owner, goal, GoalAction::BuildFields, (0, 0));
            crate::units::cu_cargo::add_build_target(
                &mut crate::units::cu_body::game::Game::for_owner(self.records.owner),
                created,
                target as u64,
            );
        }
        fn can_garrison(&mut self, created: u64) -> bool {
            rec::with_unit_and_class_in(self.records.owner, created, |_, _, c| c.is_some_and(|c| c.fields.mCanGarrison))
                .unwrap_or_default()
        }
        fn load_container(&mut self, goal: u64) -> u64 {
            let goal = if self.goal_type(goal) == GOAL_LOAD_GARRISON { goal } else { 0 };
            goal_obj::invoke_in(self.records.owner, goal, GoalAction::LoadFields, (0, 0)) as u64
        }
        fn add_to_load(&mut self, container: u64, created: u64) {
            let active = rec::with_unit_in(self.records.owner, container, |u| u.complex.mActiveGoal).flatten();
            if let Some(active) = active {
                let raw = active.to_raw();
                if self.goal_type(raw) == GOAL_LOAD_GARRISON {
                    goal_obj::invoke_in(self.records.owner, raw, GoalAction::LoadAddUnit, (created, 0));
                }
            }
        }
        fn add_created(&mut self, goal: u64, created: u64) {
            goal_obj::invoke_in(self.records.owner, goal, GoalAction::AddCreatedUnit, (created, 0));
        }
        fn collision_sphere(&mut self, unit: u64) -> f32 {
            rec::with_unit_and_class_in(self.records.owner, unit, |_, _, c| {
                c.map_or(0.0, |c| c.fields.mOuterCollisionSphere)
            })
            .unwrap_or_default()
        }
        fn is_citizen(&mut self, unit: u64) -> bool {
            rec::with_unit_and_class_in(self.records.owner, unit, |_, _, c| {
                c.is_some_and(|c| {
                    matches!(i64::from(c.fields.mCategory), CATEGORY_LAND_CITIZEN | CATEGORY_NAVAL_CITIZEN)
                })
            })
            .unwrap_or_default()
        }
        fn gather_instead(&mut self, created: u64, attack: u64) -> Option<u64> {
            let owner = self.records.owner;
            let target = self.map_records(|world| {
                let crate::world::GoalKind::AttackUnit(order) = world.goals().kind_state(attack)? else { return None };
                let target = order.target;
                let record = rec::unit_in(world, target)?;
                let tile = (i64::from(record.rts.mTileX), i64::from(record.rts.mTileY));
                crate::units::eu_body::gather_class_in(world, (created, target), tile, (false, true))?;
                Some(target)
            })?;
            let gather = crate::units::goal_calls::gather_in(owner, true, target, 0);
            goal_obj::delete_goal_in(owner, attack);
            Some(gather)
        }
        fn goal_action(&mut self, goal: u64) -> u32 {
            goal_obj::invoke_in(self.records.owner, goal, GoalAction::StartAction, (0, 0)) as u32
        }
        fn production_population(&mut self, unit: u64) -> i32 {
            let player = crate::units::unit_queries::UnitQueries { unit, class: 0 }
                .inspect_target_for(self.records.owner, |t| {
                    rec::player_handle_in(t.world, t.unit().and_then(|u| u.rts.mPlayer))
                });
            crate::cp::player_world::total_population(self.records.owner, player, true, false) as i32
        }
        fn production_route(
            &mut self,
            producer: UnitQueries,
            made: u64,
            budget: (i32, i32),
        ) -> Option<ProductionRoute> {
            self.map_records(|world| {
                ProductionRoute::read(world, producer, made, budget, |control| {
                    control.map_or(0, |id| {
                        crate::units::atc::airport_room(world, id, crate::units::host_fwd::p(producer.unit))
                    })
                })
            })
        }
        fn load_aircraft(&mut self, unit: u64, created: u64) {
            crate::units::cu_cargo::load_cargo(
                &mut crate::units::cu_body::game::Game::for_owner(self.records.owner),
                unit,
                created,
                true,
                false,
            );
        }
        fn create_carrier_aircraft(&mut self, carrier: u64) {
            let plan = self.map_records(|world| {
                let (_, class) = rec::unit_and_class_in(world, carrier)?;
                class?.fields.mIsParatrooperBomber.then(|| crate::units::uca_air::CarrierLoad::read(world, carrier, -1))
            });
            if let Some(plan) = plan {
                crate::units::uca_air::carrier_aircraft(self, carrier, plan);
            }
        }
        fn production_line(&mut self, created: u64, [x, y]: [i32; 2]) -> Vec<(i32, i32)> {
            let (from, capture) = crate::units::uu_cases::read_records_in(self.records.owner, |view| {
                let from = rec::unit_in(view.0, created).map_or([0; 2], |u| [u.rts.mTileX, u.rts.mTileY]);
                (from, crate::units::uu_line::CombatCapture::new(&view.0.shared.recording))
            });
            crate::units::uu_line::tile_line_recorded(
                crate::app::capture_record::Record::commit,
                &capture,
                from,
                [x, y],
                true,
                true,
            )
        }
    }
    impl UcRust for crate::units::uc_body::game::SessionGame<'_> {
        fn find_placement(&mut self, p: &FindPlacement, m: &mut [[f32; 4]; 4]) -> bool {
            crate::units::uu_ffi::find_placement_of_in(self.records.owner, p, m)
        }
    }
}

#[cfg(test)]
#[path = "uc_produce_tests.rs"]
mod tests;
