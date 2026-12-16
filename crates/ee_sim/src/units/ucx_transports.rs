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
use ee_base::math::types::GeTransformation;
use ee_base::math::um::{floor_unsigned, lrintf};

/// `gFortressUnloadCost` (0x4c8fa4, a word never written: units round 22, was EEUnitClass.cpp's): the faith a
/// teleporter spends per full unload
pub const FORTRESS_UNLOAD_COST: u16 = 100;
const MOVEMENT_LAND: u8 = 2;
const UNIT_TYPE_SIEGE04_TOWER: i64 = 0x67;
const UNIT_TYPE_SIEGE06_HEAVY_TOWER: i64 = 0x134;
const UNIT_TYPE_TELEPORTER: i64 = 0x313;

pub(super) enum Boarding {
    Adjacent,
    Moving { domains: u8, size: i32, position: [f32; 3] },
}

impl Boarding {
    pub(super) fn read(world: &crate::World, transport: u64, cargo: u64) -> Self {
        let Some((unit, class)) = super::rec::unit_and_class_in(world, cargo) else { return Self::Adjacent };
        let stats = crate::ids::StatsHandle::opt_u64(unit.unit.mStats);
        if world.upgrade(stats).is_none_or(|s| s.fields.mMaxVelocity <= 0.) {
            return Self::Adjacent;
        }
        Self::Moving {
            domains: class.map_or(0, |c| c.fields.mDomains),
            size: class.map_or(0, |c| c.fields.mTileSize),
            position: super::unit_geom::position_of_in(world, transport),
        }
    }
}

/// Prepared as part of the unload goal's carrier read. A teleporter's
/// occupied capacity is measured again after the unloading callback.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum UnloadPlan {
    Unsupported,
    InsufficientPower,
    Transport { tower: bool },
    Teleport { occupied: u32 },
}

impl UnloadPlan {
    pub(super) fn read(unit: &crate::world::UnitView<'_>, class: Option<&crate::world::ClassView<'_>>) -> Self {
        use super::kinds::{class_kinds_of, EE_CLASS_KIND_FORTRESS, EE_CLASS_KIND_TRANSPORT};
        let Some(class) = class else { return Self::Unsupported };
        let fields = &class.unit_class().fields;
        let kinds = class_kinds_of(fields.mCategory);
        let kind = i64::from(fields.mUnitType);
        if kinds & EE_CLASS_KIND_FORTRESS != 0 && kind == UNIT_TYPE_TELEPORTER {
            let motion = unit.complex_fields();
            return if motion.mPower < i32::from(FORTRESS_UNLOAD_COST) {
                Self::InsufficientPower
            } else {
                Self::Teleport { occupied: (fields.mTransportCapacity as u32).wrapping_sub(motion.mCargoRoom as u32) }
            };
        }
        if kinds & (EE_CLASS_KIND_TRANSPORT | EE_CLASS_KIND_FORTRESS) == 0 {
            return Self::Unsupported;
        }
        Self::Transport { tower: matches!(kind, UNIT_TYPE_SIEGE04_TOWER | UNIT_TYPE_SIEGE06_HEAVY_TOWER) }
    }

    pub(super) fn run(self, h: &mut impl TransportCargo, unit: u64, tile: [i32; 2]) -> Option<UnloadCharge> {
        match self {
            Self::Unsupported => {}
            Self::InsufficientPower => h.unload_event(unit, tile),
            Self::Transport { tower } => h.unload(unit, tile, tower),
            Self::Teleport { occupied } => {
                h.unload(unit, tile, false);
                return Some(UnloadCharge { unit, occupied });
            }
        }
        None
    }
}

pub(super) struct UnloadCharge {
    unit: u64,
    occupied: u32,
}

impl UnloadCharge {
    pub(super) fn apply_in(self, world: &mut crate::World) {
        let Some((unit, class)) = super::rec::unit_and_class_in(world, self.unit) else { return };
        let capacity = class.map_or(0, |c| c.fields.mTransportCapacity);
        let after = (capacity as u32).wrapping_sub(unit.complex.mCargoRoom as u32);
        if self.occupied != after {
            let fraction = self.occupied.wrapping_sub(after) as f32 / capacity as f32;
            let power = unit.complex.mPower.wrapping_sub(lrintf(fraction * f32::from(FORTRESS_UNLOAD_COST)) as i32);
            UnitEdit::Power(power).apply_in(world, self.unit);
        }
    }
}

pub trait TransportCargo: UcRust {
    fn pick_adjacent(&mut self, transport: u64, cargo: u64, out: &mut [f32; 3]) -> bool;
    fn unload(&mut self, unit: u64, tile: [i32; 2], tower: bool);
    fn unload_event(&mut self, unit: u64, tile: [i32; 2]);
}
pub trait UcxRust: UcHost {
    fn unload_now(&mut self, unit: u64, cargo: u64);
    fn height_at(&mut self, class: u64, unit: u64, at: [f32; 3]) -> f32;
    fn clear_built(&mut self, unit: u64);
}

/// `TransportFindBoardingLocation(transport, cargo, location, out)`: where cargo leaves the transport (a tile around
/// it for a unit that cannot move, else a free placement near the location; water for non-land units); whether one
/// was found. `out` is the caller's point (written as the original wrote it).
pub(super) fn boarding_location<H: TransportCargo + ?Sized>(
    h: &mut H,
    boarding: Boarding,
    transport: u64,
    cargo: u64,
    location: [f32; 3],
    out: &mut [f32; 3],
) -> bool {
    let Boarding::Moving { domains, size, position } = boarding else {
        return h.pick_adjacent(transport, cargo, out);
    };
    let allow_water = domains & MOVEMENT_LAND == 0;
    let y = floor_unsigned(location[1]);
    let x = floor_unsigned(location[0]);
    let mut t = GeTransformation::IDENTITY;
    let p = FindPlacement {
        point: position,
        unit: transport,
        class: 0,
        x,
        y,
        size,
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

/// The hit check and passenger list come from the same unit generation.
/// Unloading can change the list or even remove a passenger.
pub(super) struct UnloadPassengers {
    transport: u64,
    passengers: Vec<u64>,
}

impl UnloadPassengers {
    pub(super) fn read(
        world: &crate::World,
        unit: &crate::world::Unit,
        class: Option<&crate::world::UnitClass>,
    ) -> Option<Self> {
        use super::kinds::{class_kinds_of, EE_CLASS_KIND_LAND_TRANSPORT};
        if class_kinds_of(class?.fields.mCategory) & EE_CLASS_KIND_LAND_TRANSPORT == 0 {
            return None;
        }
        let transport = world.units().get(unit.unit.mComplexUnit?)?;
        let passengers = transport.complex.mCargo.iter().map(|&id| world.units().handle_of_opt(id)).collect();
        Some(Self { transport: transport.as_handle(), passengers })
    }

    /// `LandTransportBadlyHurt`: unload the original list in order, skipping holes.
    pub(super) fn run(self, h: &mut (impl UcxRust + ?Sized)) {
        for one in self.passengers {
            if one != 0 {
                h.unload_now(self.transport, one);
            }
        }
    }
}

/// The new unit lifted to its flying height (the helicopter's and the spaceship's creation tail), from the location
/// it had before its set up
fn lift<H: UcxRust + ?Sized>(h: &mut H, class: u64, unit: u64, t: &mut GeTransformation) {
    let z = h.height_at(class, unit, [t.m[0][3], t.m[1][3], t.m[2][3]]);
    t.m[2][3] = z;
    h.apply_transform(unit, &t.m);
    h.edit_unit(unit, UnitEdit::Height(z));
}

/// `HelicopterTransportUnitCreated(unit)`: a new transport helicopter set up as a transport, lifted to its flying
/// height.
pub fn helicopter_created<H: UcxRust + ?Sized>(h: &mut H, class: u64, unit: u64) {
    let mut t = GeTransformation::IDENTITY;
    h.read_transform(unit, &mut t.m);
    transport_created(&mut *h, class, unit);
    lift(h, class, unit, &mut t);
}

/// `SpaceshipVirtual78(unit)`: a new spaceship set up as any unit, lifted to its flying height.
pub fn spaceship_created<H: UcxRust + ?Sized>(h: &mut H, class: u64, unit: u64) {
    let mut t = GeTransformation::IDENTITY;
    h.read_transform(unit, &mut t.m);
    base_unit_created(&mut *h, class, unit);
    lift(h, class, unit, &mut t);
}

/// `SpaceTransportUnitCreated(unit)`: a new space transport at its flying height, with the class's resource.
pub fn space_created<H: UcxRust + ?Sized>(h: &mut H, class: u64, unit: u64) {
    spaceship_created(&mut *h, class, unit);
    h.edit_unit(unit, UnitEdit::ResourceFrom(class));
}

/// `SpaceTransportAddToTile(unit)` (`add`) / `SpaceTransportRemoveFromTile(unit)`: the transport on (off) its own
/// tile only.
#[cfg(test)]
pub fn space_tile<H: crate::units::ucg_ground::TileHost + ?Sized>(h: &mut H, _class: u64, unit: u64, add: bool) {
    let complex = h.complex_handle(unit);
    let ([x, y], _) = h.tile_status(unit);
    let tile = h.tile_at([x, y]);
    if tile != 0 {
        h.tile_membership(tile, complex, add);
    }
}

pub trait HelicopterPath: UcHost + crate::units::ucg_ground::PathToward {
    fn destination(&mut self, unit: u64, goal: u64) -> [f32; 3];
    fn landing_point(&mut self, unit: u64, target: &mut [f32; 3]);
}

/// `EEHelicopterTransportPathToGoal(class, unit)`: the path to the goal's destination (an explore goal's at the
/// cruise altitude), at its landing point.
pub fn helicopter_path<H: HelicopterPath + ?Sized>(h: &mut H, class: u64, unit: u64) {
    #[cfg(not(test))]
    let (position, goal, _) = h.map_records(|world| super::uc_rest::flight_origin(world, unit));
    #[cfg(test)]
    let (position, goal) = (h.physical_position(unit), h.current_goal(unit));
    let mut target = h.destination(unit, goal);
    super::uc_rest::explore_altitude(h, class, goal, &mut target);
    h.landing_point(unit, &mut target);
    h.path_toward(unit, position, target, false);
}

/// `FortressUnitCreated(unit)`: a new fortress set up as built, with a 1 s regeneration timer.
pub fn fortress_created<H: UcxRust + ?Sized>(h: &mut H, class: u64, unit: u64) {
    h.clear_built(unit);
    base_unit_created(&mut *h, class, unit);
    h.edit_unit(unit, UnitEdit::RegenerationTimer(1000));
}

#[cfg(not(test))]
pub(crate) mod game {
    use super::*;
    use crate::units::{cu_body, cu_cargo, rec, uca_air::UcaRust};
    impl crate::units::ucg_ground::PathToward for crate::units::uc_body::game::SessionGame<'_> {
        fn path_toward(&mut self, unit: u64, from: [f32; 3], to: [f32; 3], snap: bool) {
            UcaRust::path_toward(self, unit, from, to, snap)
        }
    }
    impl HelicopterPath for crate::units::uc_body::game::SessionGame<'_> {
        fn destination(&mut self, unit: u64, goal: u64) -> [f32; 3] {
            let mut target = [0.0; 3];
            UcaRust::destination(self, unit, goal, &mut target);
            target
        }
        fn landing_point(&mut self, unit: u64, target: &mut [f32; 3]) {
            UcaRust::landing_point(self, unit, target)
        }
    }
    impl TransportCargo for crate::units::uc_body::game::SessionGame<'_> {
        fn pick_adjacent(&mut self, transport: u64, cargo: u64, out: &mut [f32; 3]) -> bool {
            crate::units::uu_direct::pick_adjacent(self.records.owner, (transport, cargo), out)
        }
        fn unload(&mut self, unit: u64, [x, y]: [i32; 2], tower: bool) {
            cu_cargo::unload_cargo_at_tile(
                &mut cu_body::game::Game::for_owner(self.records.owner),
                unit,
                i64::from(x),
                i64::from(y),
                tower,
            );
        }
        fn unload_event(&mut self, unit: u64, [x, y]: [i32; 2]) {
            use crate::units::{eu_more::UnitRecords, player_events::EventBatch};
            let mut events = None;
            while let Some(boundary) = self.records.records(|world| {
                let batch = events.get_or_insert_with(|| {
                    let slot = rec::unit_in(world, unit).and_then(|u| u.rts.mPlayer);
                    EventBatch::message(rec::player_handle_in(world, slot), (x, y), 0x274e)
                });
                batch.advance(world)
            }) {
                boundary.deliver(self.records.owner);
            }
        }
    }
    impl UcxRust for crate::units::uc_body::game::SessionGame<'_> {
        fn unload_now(&mut self, unit: u64, cargo: u64) {
            cu_cargo::unload_cargo_now(&mut cu_body::game::Game::for_owner(self.records.owner), unit, cargo);
        }
        fn height_at(&mut self, class: u64, unit: u64, point: [f32; 3]) -> f32 {
            self.map_records(|world| crate::units::ucn_noted::height_at_in(world, class, unit, point))
        }
        fn clear_built(&mut self, unit: u64) {
            cu_body::game::clear_built(self.records.owner, unit)
        }
    }
}

#[cfg(test)]
#[path = "ucx_transports_tests.rs"]
pub(crate) mod tests;
