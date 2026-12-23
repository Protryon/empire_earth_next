//! The transports' unit bodies over their C++ statements (the units' lane, round 7; were EEUnitClassTransports.cpp):
//! `TransportFindBoardingLocation` (the searches the unit utilities' Rust, as the C++ called them),
//! `TransportUnitCreated`, `TransportUnloadAt`, `LandTransportBadlyHurt`, `HelicopterTransportUnitCreated`,
//! `EEHelicopterTransportPathToGoal`, `SpaceTransportUnitCreated`, `SpaceTransportAddToTile`/`RemoveFromTile`,
//! `SpaceshipVirtual78`, `FortressHasRoom`, `FortressUnitCreated`, `FortressUnloadAt`.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::ids::{UnitClassHandle, UnitHandle};
use crate::units::uc_body::*;
use crate::units::uc_create::*;
use crate::units::uc_produce::*;
use ee_base::math::types::GeTransformation;
use ee_base::math::um::{floor_unsigned, lrintf};

/// `gFortressUnloadCost` (0x4c8fa4, a word never written: units round 22, was EEUnitClass.cpp's): the faith a
/// teleporter spends per full unload
pub const FORTRESS_UNLOAD_COST: u16 = 100;
const MOVEMENT_LAND: u8 = 2;
const UNIT_TYPE_SIEGE04_TOWER: i64 = ee_data::known::unit::SIEGE04_TOWER as i64;
const UNIT_TYPE_SIEGE06_HEAVY_TOWER: i64 = ee_data::known::unit::SIEGE06_HEAVY_TOWER as i64;
const UNIT_TYPE_TELEPORTER: i64 = ee_data::known::unit::B_TELEPORTER as i64;

pub(super) enum Boarding {
    Adjacent,
    Moving { domains: u8, size: i32, position: [f32; 3] },
}

impl Boarding {
    pub(super) fn read(world: &crate::World, transport: Option<UnitHandle>, cargo: Option<UnitHandle>) -> Self {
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

    pub(super) fn run(
        self,
        h: &mut impl TransportCargo,
        unit: Option<UnitHandle>,
        tile: [i32; 2],
        sim_world: &mut crate::World,
    ) -> Option<UnloadCharge> {
        match self {
            Self::Unsupported => {}
            Self::InsufficientPower => h.unload_event(unit, tile, sim_world),
            Self::Transport { tower } => h.unload(unit, tile, tower, sim_world),
            Self::Teleport { occupied } => {
                h.unload(unit, tile, false, sim_world);
                return Some(UnloadCharge { unit, occupied });
            }
        }
        None
    }
}

pub(super) struct UnloadCharge {
    unit: Option<UnitHandle>,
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
    fn pick_adjacent(
        &mut self,
        transport: Option<UnitHandle>,
        cargo: Option<UnitHandle>,
        out: &mut [f32; 3],
        sim_world: &crate::World,
    ) -> bool;
    fn unload(&mut self, unit: Option<UnitHandle>, tile: [i32; 2], tower: bool, sim_world: &mut crate::World);
    fn unload_event(&mut self, unit: Option<UnitHandle>, tile: [i32; 2], sim_world: &mut crate::World);
}
pub trait UcxRust: UcHost {
    fn evacuate(&mut self, unit: Option<UnitHandle>, passengers: Vec<UnitHandle>, sim_world: &mut crate::World);
    fn clear_built(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
}

/// `TransportFindBoardingLocation(transport, cargo, location, out)`: where cargo leaves the transport (a tile around
/// it for a unit that cannot move, else a free placement near the location; water for non-land units); whether one
/// was found. `out` is the caller's point (written as the original wrote it).
pub(super) fn boarding_location<H: TransportCargo + ?Sized>(
    h: &mut H,
    boarding: Boarding,
    transport: Option<UnitHandle>,
    cargo: Option<UnitHandle>,
    location: [f32; 3],
    out: &mut [f32; 3],
    sim_world: &crate::World,
) -> bool {
    let Boarding::Moving { domains, size, position } = boarding else {
        return h.pick_adjacent(transport, cargo, out, sim_world);
    };
    let allow_water = domains & MOVEMENT_LAND == 0;
    let y = floor_unsigned(location[1]);
    let x = floor_unsigned(location[0]);
    let mut t = GeTransformation::IDENTITY;
    let p = FindPlacement {
        point: position,
        unit: transport,
        class: None,
        x,
        y,
        size,
        rings: 1,
        flags: [false, allow_water, false, true],
        target: None,
    };
    let found = h.find_placement(&p, &mut t.m, sim_world);
    *out = if found { [t.m[0][3], t.m[1][3], t.m[2][3]] } else { location };
    found
}

/// `TransportUnitCreated(unit)`: a new transport set up as any unit, with its class's resource type and amount.
pub fn transport_created<H: UcHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    base_unit_created(&mut *h, class, unit, sim_world);
    h.edit_unit(unit, UnitEdit::ResourceFrom(class), sim_world);
}

/// The hit check and passenger list come from the same unit generation.
/// Unloading can change the list or even remove a passenger.
pub(super) struct UnloadPassengers {
    transport: Option<UnitHandle>,
    passengers: Vec<UnitHandle>,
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
        let passengers = transport
            .complex
            .mCargo
            .iter()
            .filter_map(|&id| UnitHandle::from_u64(world.units().handle_of(id?)?))
            .collect();
        Some(Self { transport: UnitHandle::from_u64(transport.as_handle()), passengers })
    }

    /// `LandTransportBadlyHurt`: unload the original list in order, skipping holes.
    pub(super) fn run(self, h: &mut (impl UcxRust + ?Sized), sim_world: &mut crate::World) {
        h.evacuate(self.transport, self.passengers, sim_world);
    }
}

/// Transport helicopters receive resources before lifting off. Space
/// transports receive them afterwards. Each uses its pose before UnitCreated.
#[derive(Clone, Copy)]
pub(super) enum Lift {
    Aircraft,
    HelicopterTransport,
    SpaceTransport,
}

impl Lift {
    pub(super) fn create<H: UcHost + ?Sized>(
        self,
        h: &mut H,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        mut pose: GeTransformation,
        #[cfg(test)] height: impl FnOnce(&mut H) -> f32,
        sim_world: &mut crate::World,
    ) {
        base_unit_created(h, class, unit, sim_world);
        let transport = matches!(self, Self::HelicopterTransport);
        #[cfg(not(test))]
        let z = h.action_owner().update_in(sim_world, |world| {
            if transport {
                UnitEdit::ResourceFrom(class).apply_in(world, unit);
            }
            let p = [pose.m[0][3], pose.m[1][3], pose.m[2][3]];
            super::ucn_noted::height_at_in(world, class, unit, p)
        });
        #[cfg(test)]
        let z = {
            if transport {
                h.edit_unit(unit, UnitEdit::ResourceFrom(class), sim_world);
            }
            height(h)
        };
        pose.m[2][3] = z;
        h.apply_transform(unit, &pose.m, sim_world);
        h.edit_unit(unit, UnitEdit::Height(z), sim_world);
        if matches!(self, Self::SpaceTransport) {
            h.edit_unit(unit, UnitEdit::ResourceFrom(class), sim_world);
        }
    }
}

/// `SpaceTransportAddToTile(unit)` (`add`) / `SpaceTransportRemoveFromTile(unit)`: the transport on (off) its own
/// tile only.
#[cfg(test)]
pub fn space_tile<H: crate::units::ucg_ground::TileHost + ?Sized>(
    h: &mut H,
    _class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    add: bool,
    sim_world: &crate::World,
) {
    let complex = h.complex_handle(unit, sim_world);
    let ([x, y], _) = h.tile_status(unit);
    let tile = h.tile_at([x, y]);
    if tile != 0 {
        h.tile_membership(tile, complex, add);
    }
}

pub trait HelicopterPath: UcHost + crate::units::ucg_ground::PathToward {
    #[cfg(test)]
    fn destination(&mut self, unit: Option<UnitHandle>, goal: Option<crate::ids::GoalId>) -> [f32; 3];
    #[cfg(test)]
    fn landing_point(&mut self, unit: Option<UnitHandle>, target: &mut [f32; 3]);
}

/// `EEHelicopterTransportPathToGoal(class, unit)`: the path to the goal's destination (an explore goal's at the
/// cruise altitude), at its landing point.
pub fn helicopter_path<H: HelicopterPath + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    #[cfg(not(test))]
    super::uc_rest::Helicopter::Transport.approach(h, class, unit, sim_world);
    #[cfg(test)]
    let (position, target) = {
        let (position, goal) = (h.physical_position(unit, sim_world), h.current_goal(unit, sim_world));
        let mut target = h.destination(unit, goal);
        super::uc_rest::explore_altitude(h, class, goal, &mut target, sim_world);
        h.landing_point(unit, &mut target);
        (position, target)
    };
    #[cfg(test)]
    h.path_toward(unit, position, target, false, sim_world);
}

/// `FortressUnitCreated(unit)`: a new fortress set up as built, with a 1 s regeneration timer.
pub fn fortress_created<H: UcxRust + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    h.clear_built(unit, sim_world);
    base_unit_created(&mut *h, class, unit, sim_world);
    h.edit_unit(unit, UnitEdit::RegenerationTimer(1000), sim_world);
}

#[cfg(not(test))]
pub(crate) mod game {
    use super::*;
    use crate::units::{cu_body, cu_cargo, uca_air::UcaRust};
    impl crate::units::ucg_ground::PathToward for crate::units::uc_body::game::SessionGame<'_> {
        fn path_toward(
            &mut self,
            unit: Option<UnitHandle>,
            from: [f32; 3],
            to: [f32; 3],
            snap: bool,
            sim_world: &mut crate::World,
        ) {
            UcaRust::path_toward(self, unit, from, to, snap, sim_world)
        }
    }
    impl HelicopterPath for crate::units::uc_body::game::SessionGame<'_> {}
    impl TransportCargo for crate::units::uc_body::game::SessionGame<'_> {
        fn pick_adjacent(
            &mut self,
            transport: Option<UnitHandle>,
            cargo: Option<UnitHandle>,
            out: &mut [f32; 3],
            sim_world: &crate::World,
        ) -> bool {
            crate::units::uu_direct::pick_adjacent(self.records.owner, (transport, cargo), out, sim_world)
        }
        fn unload(&mut self, unit: Option<UnitHandle>, [x, y]: [i32; 2], tower: bool, sim_world: &mut crate::World) {
            cu_cargo::unload_cargo_at_tile(
                &mut cu_body::game::Game::for_owner(self.records.owner),
                unit,
                i64::from(x),
                i64::from(y),
                tower,
                sim_world,
            );
        }
        fn unload_event(&mut self, unit: Option<UnitHandle>, [x, y]: [i32; 2], sim_world: &mut crate::World) {
            cu_cargo::no_power(self.records.owner, unit, [x, y], sim_world);
        }
    }
    impl UcxRust for crate::units::uc_body::game::SessionGame<'_> {
        fn evacuate(&mut self, unit: Option<UnitHandle>, passengers: Vec<UnitHandle>, sim_world: &mut crate::World) {
            let passengers = passengers.into_iter().map(Some).collect();
            cu_cargo::evacuate(self.records.owner, unit, passengers, sim_world);
        }
        fn clear_built(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
            cu_body::game::clear_built(self.records.owner, unit, sim_world)
        }
    }
}

#[cfg(test)]
#[path = "ucx_transports_tests.rs"]
pub(crate) mod tests;
