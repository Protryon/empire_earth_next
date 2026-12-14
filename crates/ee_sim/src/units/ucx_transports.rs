//! The transports' unit bodies over their C++ statements (the units' lane, round 7; were EEUnitClassTransports.cpp):
//! `TransportFindBoardingLocation` (the searches the unit utilities' Rust, as the C++ called them),
//! `TransportUnitCreated`, `TransportUnloadAt`, `LandTransportBadlyHurt`, `HelicopterTransportUnitCreated`,
//! `EEHelicopterTransportPathToGoal`, `SpaceTransportUnitCreated`, `SpaceTransportAddToTile`/`RemoveFromTile`,
//! `SpaceshipVirtual78`, `FortressHasRoom`, `FortressUnitCreated`, `FortressUnloadAt`.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::units::uc_body::*;
use crate::units::uc_create::*;
use crate::units::uc_produce::*;
use crate::units::ucg_ground::UcgRust;
use ee_base::math::types::GeTransformation;
use ee_base::math::um::{floor_unsigned, lrintf};

/// `gFortressUnloadCost` (0x4c8fa4, a word never written: units round 22, was EEUnitClass.cpp's): the faith a
/// teleporter spends per full unload
pub const FORTRESS_UNLOAD_COST: u16 = 100;
const MOVEMENT_LAND: u8 = 2;
const UNIT_TYPE_SIEGE04_TOWER: i64 = 0x67;
const UNIT_TYPE_SIEGE06_HEAVY_TOWER: i64 = 0x134;
const UNIT_TYPE_TELEPORTER: i64 = 0x313;
const GOAL_EXPLORE: u8 = crate::unit_ids::EEUnitGoalKind::kGoalExplore as u8;

#[derive(Default, Clone, Copy)]
pub struct Boarding {
    domains: u8,
    velocity: f32,
    size: i32,
}

#[derive(Default, Clone, Copy)]
pub struct Fortress {
    unit_type: i64,
    power: i32,
    capacity: i32,
}

pub trait UcxRust: UcRust + UcgRust {
    fn boarding(&self, cargo: u64) -> Boarding;
    fn pick_adjacent(&mut self, transport: u64, cargo: u64, out: &mut [f32; 3]) -> bool;
    fn passengers(&self, unit: u64) -> Vec<u64>;
    fn unload_now(&mut self, unit: u64, cargo: u64);
    fn unload(&mut self, unit: u64, tile: [i32; 2], tower: bool);
    fn height_at(&mut self, class: u64, unit: u64, at: [f32; 3]) -> f32;
    fn destination(&mut self, unit: u64, goal: u64) -> [f32; 3];
    fn landing_point(&mut self, unit: u64, target: &mut [f32; 3]);
    fn total_population(&self, unit: u64) -> i32;
    fn clear_built(&mut self, unit: u64);
    fn fortress(&self, unit: u64) -> Fortress;
    fn unload_event(&mut self, unit: u64, tile: [i32; 2]);
}

/// `TransportFindBoardingLocation(transport, cargo, location, out)`: where cargo leaves the transport (a tile around
/// it for a unit that cannot move, else a free placement near the location; water for non-land units); whether one
/// was found. `out` is the caller's point (written as the original wrote it).
pub fn boarding_location<H: UcxRust + ?Sized>(
    h: &mut H,
    class: u64,
    transport: u64,
    cargo: u64,
    location: [f32; 3],
    out: &mut [f32; 3],
) -> bool {
    let mut s = S { h: &mut *h, class, unit: transport };
    let boarding = s.h.boarding(cargo);
    if boarding.velocity <= 0.0 {
        return s.h.pick_adjacent(transport, cargo, out);
    }
    let allow_water = boarding.domains & MOVEMENT_LAND == 0;
    let mut position = [0.0f32; 3];
    s.point(EE_UNITS_UC_POSITION, transport, 0, 0, &mut position);
    let y = floor_unsigned(location[1]);
    let x = floor_unsigned(location[0]);
    let mut t = GeTransformation::IDENTITY;
    let p = FindPlacement {
        point: position,
        unit: transport,
        class: 0,
        x,
        y,
        size: boarding.size,
        rings: 1,
        flags: [false, allow_water, false, true],
        target: 0,
    };
    let found = h.find_placement(&p, &mut t.m);
    *out = if found { [t.m[0][3], t.m[1][3], t.m[2][3]] } else { location };
    found
}

/// `TransportUnitCreated(unit)`: a new transport set up as any unit, with its class's resource type and amount.
pub fn transport_created<H: UcHost + ?Sized>(h: &mut H, class: u64, unit: u64) {
    base_unit_created(&mut *h, class, unit);
    h.edit_unit(unit, UnitEdit::ResourceFrom(class));
}

/// `TransportUnloadAt(transport, x, y)`: the cargo unloaded at a tile (siege towers with the tower flag set).
pub fn unload_at<H: UcxRust + ?Sized>(h: &mut H, class: u64, transport: u64, x: i64, y: i64) {
    let tower = matches!(h.class_profile(class).signed_type(), UNIT_TYPE_SIEGE04_TOWER | UNIT_TYPE_SIEGE06_HEAVY_TOWER);
    h.unload(transport, [x as i32, y as i32], tower);
}

/// `LandTransportBadlyHurt(unit)`: all cargo unloaded at once.
pub fn badly_hurt<H: UcxRust + ?Sized>(h: &mut H, unit: u64) {
    let transport = h.complex_handle(unit);
    // Unloading changes the passenger list. Keep the original order, skipping holes.
    for one in h.passengers(transport) {
        if one != 0 {
            h.unload_now(transport, one);
        }
    }
}

/// The new unit lifted to its flying height (the helicopter's and the spaceship's creation tail), from the location
/// it had before its set up
fn lift<H: UcxRust + ?Sized>(s: &mut S<'_, H>, t: &mut GeTransformation) {
    let unit = s.unit;
    let z = s.h.height_at(s.class, unit, [t.m[0][3], t.m[1][3], t.m[2][3]]);
    t.m[2][3] = z;
    s.h.apply_transform(unit, &t.m);
    s.h.edit_unit(unit, UnitEdit::Height(z));
}

/// `HelicopterTransportUnitCreated(unit)`: a new transport helicopter set up as a transport, lifted to its flying
/// height.
pub fn helicopter_created<H: UcxRust + ?Sized>(h: &mut H, class: u64, unit: u64) {
    let mut t = GeTransformation::IDENTITY;
    h.read_transform(unit, &mut t.m);
    transport_created(&mut *h, class, unit);
    lift(&mut S { h, class, unit }, &mut t);
}

/// `SpaceshipVirtual78(unit)`: a new spaceship set up as any unit, lifted to its flying height.
pub fn spaceship_created<H: UcxRust + ?Sized>(h: &mut H, class: u64, unit: u64) {
    let mut t = GeTransformation::IDENTITY;
    h.read_transform(unit, &mut t.m);
    base_unit_created(&mut *h, class, unit);
    lift(&mut S { h, class, unit }, &mut t);
}

/// `SpaceTransportUnitCreated(unit)`: a new space transport at its flying height, with the class's resource.
pub fn space_created<H: UcxRust + ?Sized>(h: &mut H, class: u64, unit: u64) {
    spaceship_created(&mut *h, class, unit);
    h.edit_unit(unit, UnitEdit::ResourceFrom(class));
}

/// `SpaceTransportAddToTile(unit)` (`add`) / `SpaceTransportRemoveFromTile(unit)`: the transport on (off) its own
/// tile only.
pub fn space_tile<H: UcxRust + ?Sized>(h: &mut H, class: u64, unit: u64, add: bool) {
    let mut s = S { h, class, unit: 0 };
    let complex = s.h.complex_handle(unit);
    let ([x, y], _) = s.h.tile_status(unit);
    let tile = s.abc(EE_UNITS_UC_GET_TILE, 0, i64::from(x), i64::from(y)) as u64;
    if tile != 0 {
        s.h.tile_membership(tile, complex, add);
    }
}

/// `EEHelicopterTransportPathToGoal(class, unit)`: the path to the goal's destination (an explore goal's at the
/// cruise altitude), at its landing point.
pub fn helicopter_path<H: UcHost + UcxRust + ?Sized>(h: &mut H, class: u64, unit: u64) {
    let mut s = S { h: &mut *h, class, unit };
    let mut position = [0.0f32; 3];
    s.point(EE_UNITS_UC_LOCATION, unit, 0, 0, &mut position);
    let goal = s.h.current_goal(s.unit);
    let mut target = s.h.destination(unit, goal);
    if s.h.goal_type(goal) == GOAL_EXPLORE {
        target[2] = s.h.class_profile(class).cruise;
    }
    h.landing_point(unit, &mut target);
    h.path_toward(unit, position, target, false);
}

/// `FortressHasRoom(unit, cargo)`: whether the player's population has room for the cargo's cost.
pub fn fortress_has_room<H: UcxRust + ?Sized>(h: &mut H, class: u64, unit: u64, cargo: u64) -> bool {
    let mut s = S { h, class, unit };
    let cargo_class = s.a(EE_UNITS_UC_CLASS_OF, cargo) as u64;
    let total = s.h.total_population(unit);
    let cost = s.h.class_profile(cargo_class).weight;
    total.wrapping_add(cost) <= s.s(EE_UNITS_UC_POPULATION_LIMIT) as i32
}

/// `FortressUnitCreated(unit)`: a new fortress set up as built, with a 1 s regeneration timer.
pub fn fortress_created<H: UcxRust + ?Sized>(h: &mut H, class: u64, unit: u64) {
    h.clear_built(unit);
    base_unit_created(&mut *h, class, unit);
    let s = S { h, class, unit };
    s.h.edit_unit(s.unit, UnitEdit::RegenerationTimer(1000));
}

/// `FortressUnloadAt(transport, x, y)`: a teleporter needs its unload cost in faith and spends it in proportion to
/// the cargo unloaded (else warns its owner); other fortresses unload as transports.
pub fn fortress_unload_at<H: UcxRust + ?Sized>(h: &mut H, class: u64, transport: u64, x: i64, y: i64) {
    let mut s = S { h: &mut *h, class, unit: transport };
    let fortress = s.h.fortress(transport);
    if fortress.unit_type != UNIT_TYPE_TELEPORTER {
        unload_at(h, class, transport, x, y);
        return;
    }
    let cost = FORTRESS_UNLOAD_COST;
    if fortress.power < i32::from(cost) {
        s.h.unload_event(transport, [x as i32, y as i32]);
        return;
    }
    let before = (fortress.capacity as u32).wrapping_sub(s.s(EE_UNITS_UC_CARGO_ROOM) as u32);
    unload_at(&mut *h, class, transport, x, y);
    let mut s = S { h, class, unit: transport };
    let fortress = s.h.fortress(transport);
    let capacity = fortress.capacity;
    let after = (capacity as u32).wrapping_sub(s.s(EE_UNITS_UC_CARGO_ROOM) as u32);
    if before != after {
        let fraction = before.wrapping_sub(after) as f32 / capacity as f32;
        let power = fortress.power;
        s.h.edit_unit(s.unit, UnitEdit::Power(power.wrapping_sub(lrintf(fraction * f32::from(cost)) as i32)));
    }
}

#[cfg(not(test))]
pub(crate) mod game {
    use super::*;
    use crate::units::{cu_body, cu_cargo, host_fwd, rec, uc_body::game::Game, uca_air::UcaRust};
    impl UcxRust for Game {
        fn boarding(&self, cargo: u64) -> Boarding {
            rec::with_unit_and_class(cargo, |w, u, class| {
                let stats = crate::ids::StatsHandle::opt_u64(u.unit.mStats);
                Boarding {
                    domains: class.map_or(0, |c| c.fields.mDomains),
                    size: class.map_or(0, |c| c.fields.mTileSize),
                    velocity: w.upgrade(stats).map_or(0.0, |s| s.fields.mMaxVelocity),
                }
            })
            .unwrap_or_default()
        }
        fn pick_adjacent(&mut self, transport: u64, cargo: u64, out: &mut [f32; 3]) -> bool {
            let tiles = crate::units::uu_ffi::tiles_around(transport, cargo, 1, 0, false);
            crate::units::uu_ffi::pick_tile_near(&tiles, transport, cargo, false, out)
        }
        fn passengers(&self, unit: u64) -> Vec<u64> {
            crate::units::unit_geom::with_unit(unit, |u| (0..u.cargo_len()).map(|i| u.cargo_handle(i)).collect())
                .unwrap_or_default()
        }
        fn unload_now(&mut self, unit: u64, cargo: u64) {
            cu_cargo::unload_cargo_now(&mut cu_body::game::Game::default(), unit, cargo);
        }
        fn unload(&mut self, unit: u64, [x, y]: [i32; 2], tower: bool) {
            cu_cargo::unload_cargo_at_tile(
                &mut cu_body::game::Game::default(),
                unit,
                i64::from(x),
                i64::from(y),
                tower,
            );
        }
        fn height_at(&mut self, class: u64, unit: u64, [x, y, z]: [f32; 3]) -> f32 {
            crate::units::ucn_noted::ee_units_ucn_height_at(class, unit, x, y, z)
        }
        fn destination(&mut self, unit: u64, goal: u64) -> [f32; 3] {
            let mut target = [0.0; 3];
            UcaRust::destination(self, unit, goal, &mut target);
            target
        }
        fn landing_point(&mut self, unit: u64, target: &mut [f32; 3]) {
            UcaRust::landing_point(self, unit, target)
        }
        fn total_population(&self, unit: u64) -> i32 {
            crate::cp::player_world::total_population(rec::unit_player_handle(unit), false, false) as i32
        }
        fn clear_built(&mut self, unit: u64) {
            cu_body::game::clear_built(unit)
        }
        fn fortress(&self, unit: u64) -> Fortress {
            rec::with_unit_and_class(unit, |_, u, class| Fortress {
                unit_type: class.map_or(0, |c| i64::from(c.fields.mUnitType)),
                capacity: class.map_or(0, |c| c.fields.mTransportCapacity),
                power: u.complex.mPower as i32,
            })
            .unwrap_or_default()
        }
        fn unload_event(&mut self, unit: u64, [x, y]: [i32; 2]) {
            host_fwd::add_event(rec::unit_player_handle(unit), x, y, host_fwd::NO_SOURCE, 2, 0x274e);
        }
    }
}

#[cfg(test)]
#[path = "ucx_transports_tests.rs"]
pub(crate) mod tests;
