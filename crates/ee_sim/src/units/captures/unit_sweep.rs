//! TEST ONLY: the units sweep of EE-SIM --unit-sweep (the simulation capture's units profile, tools/sim_capture.py;
//! the physics models' lane, round 2), moved whole from EEPhysicsSweep.cpp (the units' lane, round 5). No game of
//! the other capture profiles steps an airplane, a submarine, a sea animal or a spaceship (and a helicopter only in
//! the calamity game), so every five game minutes this sweep makes every player such units and sends them at the
//! next player: the models' bodies (pm_air.rs, pm_ground.rs) and the carrier planes' deck walk run in a played game,
//! and PMST records them.
//!
//! Each call, for every player with a unit on the map (its anchor: its first living building there, else its first
//! living unit): first its producers, each made once and again after its death, built, at the first tile around the
//! anchor (rings out to 40) where `EECanPlaceOnTile` takes it: an airport, a dock, a navy yard, an aircraft carrier
//! (on water) and a space carrier (in space; a map without water or space has none of those). Then one unit of
//! every second class of the swept models (airplane, helicopter, submarine, sea animal, spaceship; not the
//! buildings, shots, bombs, missiles and torpedoes), the half by the call and player, produced as the game produces
//! it (`EEUnitClass::ProduceUnit`): aircraft into the producer of their air traffic type (airport, carrier, navy
//! yard, space carrier), sea units at the dock, space units at the space carrier, the rest at the anchor. Each new
//! unit then gets one goal at the next player: armed units attack (aircraft and helicopters the anchor, or the
//! carrier every second class; sea units the carrier, else the dock; space units the space carrier), the others move
//! to it. Everything is in the unit and class tables' order and draws no random number of its own.
//!
//! Placement and completion can each change the arena, so the sweep
//! passes stable unit IDs across those boundaries and resolves them again.

use crate::ids::{ClassId, SavedUnitId};
use crate::ids::{UnitClassHandle, UnitHandle};
use crate::unit_ids::{Domains, EEUnitCategory};
use crate::world::{PlayerView, UnitView};
use ee_data::known;

#[derive(Clone, Copy, Default)]
pub struct ClassInfo {
    pub building: bool,
    pub land_building: bool,
    pub aircraft: bool,
    pub model: Option<u8>,
}

/// The producing unit and its class, resolved together before issuing the order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Producer {
    pub unit: UnitHandle,
    pub class: Option<UnitClassHandle>,
}

pub enum Order {
    Attack(Option<UnitHandle>),
    Move([f32; 3]),
}

pub enum Command {
    Produce(Production),
    Issue(UnitHandle, Order),
}

/// The producers, by their index in a player's row; an aircraft's air traffic type t is produced by `TRAFFIC[t]`.
const AIRPORT: usize = 0;
const DOCK: usize = 1;
const CARRIER: usize = 3;
const SPACE_CARRIER: usize = 4;
const PRODUCER_TYPES: [ClassId; 5] = [
    known::unit::B_AIRPORT,
    known::unit::B_DOCK,
    known::unit::B_NAVY_YARD,
    known::unit::S11_ENTERPRISE_AIRCRAFT_CARRIER,
    known::unit::SP15_SPACE_CARRIER,
];
/// Each player retains saved identities across placement and production.
/// Resolve a producer in the current arena before issuing an order.
pub type ProducerIds = [Option<SavedUnitId>; PRODUCER_TYPES.len()];

const TRAFFIC: [Option<usize>; 5] = [None, Some(AIRPORT), Some(CARRIER), Some(2), Some(SPACE_CARRIER)];

/// Visit each perimeter from top to bottom and left to right. A producer
/// stops at the first usable tile, usually well before the outer ring.
/// Widen the signed origin before adding offsets at either map edge.
pub fn ring_tiles(origin: [i32; 2], rings: u16) -> impl Iterator<Item = (i64, i64)> {
    let [cx, cy] = origin.map(i64::from);
    (1..=rings).flat_map(move |radius| {
        let r = i64::from(radius);
        (-r..=r).flat_map(move |dy| {
            let step = if dy.abs() == r { 1 } else { 2 * usize::from(radius) };
            (-r..=r).step_by(step).map(move |dx| (cx + dx, cy + dy))
        })
    })
}

/// Whether a class (its host info, category) is one of the swept models'.
pub fn swept(info: ClassInfo, category: EEUnitCategory) -> bool {
    if info.building || info.land_building {
        return false;
    }
    if !matches!(info.model, Some(1 | 2 | 5 | 9 | 11)) {
        return false;
    }
    !matches!(
        category,
        EEUnitCategory::kUnitCategoryProjectile
            | EEUnitCategory::kUnitCategoryBomb
            | EEUnitCategory::kUnitCategoryMissile
            | EEUnitCategory::kUnitCategoryTorpedo
            | EEUnitCategory::kUnitCategoryNavalBuilding
            | EEUnitCategory::kUnitCategorySpaceBuilding
    )
}

/// The producer row a class comes from (None: the anchor; Some(None): none).
pub fn producer_for(aircraft: bool, traffic: i64, domains: Domains) -> Option<Option<usize>> {
    if aircraft {
        return Some(if (1..=4).contains(&traffic) { TRAFFIC[traffic as usize] } else { None });
    }
    if domains.has(Domains::SPACE) {
        return Some(Some(SPACE_CARRIER));
    }
    if domains.has(Domains::SEA) {
        return Some(Some(DOCK));
    }
    None
}

/// The target of a new unit: (space carrier, carrier, dock, town) as the next player's.
pub fn target_of(
    domains: Domains,
    class_index: usize,
    space: Option<UnitHandle>,
    carrier: Option<UnitHandle>,
    dock: Option<UnitHandle>,
    town: UnitHandle,
) -> UnitHandle {
    let target = if domains.has(Domains::SPACE) {
        space
    } else if domains.has(Domains::SEA) {
        carrier.or(dock)
    } else if class_index & 2 != 0 {
        carrier
    } else {
        None
    };
    target.unwrap_or(town)
}

fn position(world: &crate::World, target: UnitHandle) -> [f32; 3] {
    let Some(u) = UnitView::from_world_handle(world, target) else { return [0.0; 3] };
    if u.is_complex() {
        return u.location_in(world);
    }
    let (x, y) = u.tile_or_far();
    [x as f32 + 0.5, y as f32 + 0.5, u.tile_in(world).map_or(0.0, |tile| tile.height())]
}

fn anchor(world: &crate::World, player: PlayerView<'_>) -> Option<UnitHandle> {
    let mut first = None;
    for u in player.units_in(world) {
        let Some(complex) = u.complex_unit_in(world) else { continue };
        if u.hit_points() <= 0 || !u.has_tile_node() || u.tile_xy().is_none() {
            continue;
        }
        if complex.class_in(world).is_some_and(|class| crate::units::cls_dispatch::is_building(class.category())) {
            return Some(complex.key());
        }
        first = first.or(Some(complex.key()));
    }
    first
}

/// The previous producer, its replacement class and the placement origin must
/// belong to the same arena. Never retain these borrows across placement.
fn producer_plan(
    world: &crate::World,
    anchor: &crate::world::Unit,
    id: Option<SavedUnitId>,
    index: usize,
) -> Option<(UnitClassHandle, [i32; 2])> {
    if producer_in(world, id).is_some() {
        return None;
    }
    let class = world.unit_classes().handle_at(index)?;
    Some((class, anchor.rts.tile_or_far()))
}

/// Select the first anchor once, then validate its live unit after
/// each placement. The driver owns the callback and the saved IDs.
#[derive(Default)]
pub struct ProducerPlans {
    anchor: Option<UnitHandle>,
    next: usize,
}
impl ProducerPlans {
    pub fn anchor(&self) -> Option<UnitHandle> {
        self.anchor
    }
    pub fn next(
        &mut self,
        world: &crate::World,
        player: PlayerView<'_>,
        ids: &ProducerIds,
    ) -> Option<(usize, ClassId, UnitClassHandle, [i32; 2])> {
        self.anchor = self.anchor.or_else(|| anchor(world, player));
        let unit = world.units().get_by_handle(self.anchor)?;
        while let Some(&ty) = PRODUCER_TYPES.get(self.next) {
            let i = self.next;
            self.next += 1;
            if let Some((class, origin)) = producer_plan(world, unit, ids[i], ty.index()) {
                return Some((i, ty, class, origin));
            }
        }
        None
    }
}

/// Do not retain class or unit references across ProduceUnit or the
/// following placement and order callbacks.
#[derive(Debug, PartialEq)]
pub struct Production {
    pub class: UnitClassHandle,
    index: usize,
    domains: Domains,
    pub producer: Producer,
    before: u32,
}

fn producer_in(world: &crate::World, id: Option<SavedUnitId>) -> Option<UnitHandle> {
    let id = id?.raw();
    UnitView::from_world_saved_id(world, id)
        .or_else(|| UnitView::from_world_handle(world, world.unit_store.object_of(id)?))
        .filter(|u| u.hit_points() > 0 && u.has_tile_node() && u.tile_xy().is_some())
        .and_then(|u| u.complex_unit_in(world))
        .map(|u| u.key())
}

#[derive(Debug, PartialEq)]
enum ProductionStep {
    Produce(Production),
    Order { request: Production, unit: UnitHandle, attack: bool },
}

/// Scan in table order until the first request that needs a host call. The
/// next scan starts after this request and observes any changes it made.
fn next_production(
    world: &crate::World,
    player: PlayerView<'_>,
    anchor: UnitHandle,
    producers: &ProducerIds,
    classes: &mut impl Iterator<Item = usize>,
    pending: Option<Production>,
    failed: &mut i64,
) -> Option<ProductionStep> {
    use crate::units::cls_dispatch;
    // The host reported success. Only a matching new unit needs an order.
    // Otherwise the same post-callback state can supply the next request.
    if let Some(request) = pending {
        if let Some((unit, attack)) = produced_unit(world, player, request.class, request.before) {
            return Some(ProductionStep::Order { request, unit, attack });
        }
        *failed += 1;
    }
    for index in classes {
        let Some(class) = world.unit_classes().at(index) else { continue };
        let f = &class.fields;
        let info = ClassInfo {
            building: cls_dispatch::is_building(f.category),
            land_building: cls_dispatch::is_land_building(f.category),
            aircraft: cls_dispatch::is_aircraft(class),
            model: class.links.physics_model.map(|k| k as u8),
        };
        if !swept(info, f.category) {
            continue;
        }
        let from = match producer_for(info.aircraft, i64::from(f.air_traffic_type), f.domains) {
            None => Some(anchor),
            Some(Some(i)) => producer_in(world, producers[i]),
            Some(None) => None,
        };
        let Some(from) = from else {
            *failed += 1;
            continue;
        };
        let before = player.units_in(world).map(|u| u.id()).max().unwrap_or(0);
        return Some(ProductionStep::Produce(Production {
            class: class.as_handle(),
            index,
            domains: f.domains,
            producer: Producer {
                unit: from,
                class: world
                    .units()
                    .get_by_handle(from)
                    .and_then(|u| world.class(u.unit.unit_class?))
                    .map(|c| c.as_handle()),
            },
            before,
        }));
    }
    None
}

/// Production may have inserted several units or changed the list head. The sweep
/// picks the last matching new complex unit in list order, not the highest ID.
fn produced_unit(
    world: &crate::World,
    player: PlayerView<'_>,
    class: UnitClassHandle,
    before: u32,
) -> Option<(UnitHandle, bool)> {
    let mut product = None;
    for unit in player.units_in(world) {
        if unit.id() > before && unit.class_in(world).is_some_and(|c| c.handle() == class) {
            if let Some(complex) = unit.complex_unit_in(world) {
                product = Some(complex);
            }
        }
    }
    let product = product?;
    let stats = product.unit_fields().stats;
    let attack = world.upgrade(stats).is_some_and(|s| s.fields.attack > 0.0);
    Some((product.key(), attack))
}

/// Keep the initial targets and class range for this player. Each
/// command resumes with a fresh borrow, including a failed production.
pub struct Orders {
    candidates: std::iter::StepBy<std::ops::Range<usize>>,
    targets: [Option<UnitHandle>; 3],
    town: UnitHandle,
}

impl Orders {
    pub fn start(w: &crate::World, first: usize, end: usize, opponent: &ProducerIds, town: UnitHandle) -> Self {
        Self {
            candidates: (first..end).step_by(2),
            targets: [CARRIER, DOCK, SPACE_CARRIER].map(|i| producer_in(w, opponent[i])),
            town,
        }
    }

    pub fn next(
        &mut self,
        w: &crate::World,
        player: PlayerView<'_>,
        anchor: UnitHandle,
        producers: &ProducerIds,
        pending: Option<Production>,
        failed: &mut i64,
    ) -> Option<Command> {
        Some(match next_production(w, player, anchor, producers, &mut self.candidates, pending, failed)? {
            ProductionStep::Produce(request) => Command::Produce(request),
            ProductionStep::Order { request, unit, attack } => {
                let [carrier, dock, space] = self.targets;
                let target = target_of(request.domains, request.index, space, carrier, dock, self.town);
                Command::Issue(
                    unit,
                    if attack { Order::Attack(Some(target)) } else { Order::Move(position(w, target)) },
                )
            }
        })
    }
}

#[cfg(test)]
#[path = "unit_sweep_tests.rs"]
mod tests;
