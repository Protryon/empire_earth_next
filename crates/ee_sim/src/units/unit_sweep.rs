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

use crate::ids::{UnitClassHandle, UnitHandle};
use crate::world::{PlayerView, UnitView};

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

// ee/EEUnitClassIDs.h
const TYPE_AIRPORT: i64 = ee_data::known::unit::B_AIRPORT as i64;
const TYPE_DOCK: i64 = ee_data::known::unit::B_DOCK as i64;
const TYPE_NAVY_YARD: i64 = ee_data::known::unit::B_NAVY_YARD as i64;
const TYPE_CARRIER: i64 = ee_data::known::unit::S11_ENTERPRISE_AIRCRAFT_CARRIER as i64;
const TYPE_SPACE_CARRIER: i64 = ee_data::known::unit::SP15_SPACE_CARRIER as i64;
const CATEGORY_PROJECTILE: u64 = 9;
const CATEGORY_BOMB: u64 = 0xb;
const CATEGORY_MISSILE: u64 = 0xc;
const CATEGORY_TORPEDO: u64 = 0x14;
const CATEGORY_NAVAL_BUILDING: u64 = 0x15;
const CATEGORY_SPACE_BUILDING: u64 = 0x20;
const MOVEMENT_SEA: u8 = 4;
const MOVEMENT_SPACE: u8 = 8;

/// The producers, by their index in a player's row; an aircraft's air traffic type t is produced by `TRAFFIC[t]`.
const AIRPORT: usize = 0;
const DOCK: usize = 1;
const CARRIER: usize = 3;
const SPACE_CARRIER: usize = 4;
const PRODUCER_TYPES: [i64; 5] = [TYPE_AIRPORT, TYPE_DOCK, TYPE_NAVY_YARD, TYPE_CARRIER, TYPE_SPACE_CARRIER];
const TRAFFIC: [Option<usize>; 5] = [None, Some(AIRPORT), Some(CARRIER), Some(2), Some(SPACE_CARRIER)];

/// The tiles of the rings around (cx, cy) in the sweep's order: each ring's row y - r, then its sides, then row y + r.
pub fn ring_tiles(cx: i64, cy: i64, rings: i64) -> Vec<(i64, i64)> {
    let mut out = Vec::new();
    for r in 1..=rings {
        for y in cy - r..=cy + r {
            let step = if y == cy - r || y == cy + r { 1 } else { 2 * r };
            let mut x = cx - r;
            while x <= cx + r {
                out.push((x, y));
                x += step;
            }
        }
    }
    out
}

/// Whether a class (its host info, category) is one of the swept models'.
pub fn swept(info: ClassInfo, category: u64) -> bool {
    if info.building || info.land_building {
        return false;
    }
    if !matches!(info.model, Some(1 | 2 | 5 | 9 | 11)) {
        return false;
    }
    !matches!(
        category,
        CATEGORY_PROJECTILE
            | CATEGORY_BOMB
            | CATEGORY_MISSILE
            | CATEGORY_TORPEDO
            | CATEGORY_NAVAL_BUILDING
            | CATEGORY_SPACE_BUILDING
    )
}

/// The producer row a class comes from (None: the anchor; Some(None): none).
pub fn producer_for(aircraft: bool, traffic: i64, domains: u8) -> Option<Option<usize>> {
    if aircraft {
        return Some(if (1..=4).contains(&traffic) { TRAFFIC[traffic as usize] } else { None });
    }
    if domains & MOVEMENT_SPACE != 0 {
        return Some(Some(SPACE_CARRIER));
    }
    if domains & MOVEMENT_SEA != 0 {
        return Some(Some(DOCK));
    }
    None
}

/// The target of a new unit: (space carrier, carrier, dock, town) as the next player's.
pub fn target_of(
    domains: u8,
    class_index: usize,
    space: Option<UnitHandle>,
    carrier: Option<UnitHandle>,
    dock: Option<UnitHandle>,
    town: UnitHandle,
) -> UnitHandle {
    let target = if domains & MOVEMENT_SPACE != 0 {
        space
    } else if domains & MOVEMENT_SEA != 0 {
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
    let (x, y) = u.tile_xy();
    [x as f32 + 0.5, y as f32 + 0.5, u.tile_in(world).map_or(0.0, |tile| tile.height())]
}

fn anchor(world: &crate::World, player: PlayerView<'_>) -> Option<UnitHandle> {
    let mut first = None;
    for u in player.units_in(world) {
        let Some(complex) = u.complex_unit_in(world) else { continue };
        if u.hit_points() <= 0 || !u.has_tile_node() || u.tile_xy().0 == -10000 {
            continue;
        }
        if complex
            .class_in(world)
            .is_some_and(|class| crate::units::cls_dispatch::is_building(class.category() as usize))
        {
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
    id: u32,
    index: usize,
) -> Option<(UnitClassHandle, (i64, i64))> {
    if producer_in(world, id).is_some() {
        return None;
    }
    let class = world.unit_classes().handle_at(index)?;
    Some((class, (i64::from(anchor.rts.mTileX), i64::from(anchor.rts.mTileY))))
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
        ids: &[u32; 5],
    ) -> Option<(usize, i64, UnitClassHandle, (i64, i64))> {
        self.anchor = self.anchor.or_else(|| anchor(world, player));
        let unit = world.units().get_by_handle(self.anchor)?;
        while let Some(&ty) = PRODUCER_TYPES.get(self.next) {
            let i = self.next;
            self.next += 1;
            if let Some((class, origin)) = producer_plan(world, unit, ids[i], ty as usize) {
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
    domains: u8,
    pub producer: Producer,
    before: u32,
}

fn producer_in(world: &crate::World, id: u32) -> Option<UnitHandle> {
    if id == 0 {
        return None;
    }
    UnitView::from_world_saved_id(world, id)
        .or_else(|| UnitView::from_world_handle(world, world.unit_store.object_of(id)?))
        .filter(|u| u.hit_points() > 0 && u.has_tile_node() && u.tile_xy().0 != -10000)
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
    producers: &[u32; 5],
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
            building: cls_dispatch::is_building(f.mCategory as usize),
            land_building: cls_dispatch::is_land_building(f.mCategory as usize),
            aircraft: cls_dispatch::is_aircraft(class),
            model: class.links.mPhysicsModel.map(|k| k as u8),
        };
        if !swept(info, u64::from(f.mCategory)) {
            continue;
        }
        let from = match producer_for(info.aircraft, i64::from(f.mAirTrafficType), f.mDomains) {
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
            domains: f.mDomains,
            producer: Producer {
                unit: from,
                class: world
                    .units()
                    .get_by_handle(from)
                    .and_then(|u| world.class(u.unit.mUnitClass?))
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
    let stats = crate::ids::StatsHandle::opt_u64(product.unit_fields().mStats);
    let attack = world.upgrade(stats).is_some_and(|s| s.fields.mAttack > 0.0);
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
    pub fn start(w: &crate::World, first: usize, end: usize, opponent: &[u32; 5], town: UnitHandle) -> Self {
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
        producers: &[u32; 5],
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
