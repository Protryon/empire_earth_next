//! Where the cargo of a carrier can stand, and the unloading at a tile.

use super::*;

/// Resolve the carrier class and cargo link from the same generation
/// as the selected passenger. Record the room check before testing life.
#[derive(Debug, PartialEq, Eq)]
pub struct RoomCheck {
    pub(in crate::units) class: Option<UnitClassHandle>,
    pub(in crate::units) complex: Option<UnitHandle>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Passenger {
    pub(super) index: i64,
    pub(super) cargo: Option<UnitHandle>,
    pub(super) check: Option<RoomCheck>,
}

impl Passenger {
    pub(crate) fn aboard(world: &crate::World, carrier: Option<UnitHandle>, cargo: Option<UnitHandle>) -> Option<Self> {
        use super::super::cu_records::RecordQuery;
        UnloadSlot::LastMatch(cargo).resolve(world, carrier)
    }

    #[cfg(test)]
    fn can_unload(
        self,
        h: &mut (impl CuHost + ?Sized),
        unit: Option<UnitHandle>,
        transport: bool,
        sim_world: &mut crate::World,
    ) -> bool {
        self.check.is_none_or(|check| transport && h.transport_has_room(unit, check, sim_world))
    }
}

#[derive(Clone, Copy)]
pub(super) enum UnloadSlot {
    At(usize),
    LastMatch(Option<UnitHandle>),
}

impl crate::units::cu_records::RecordQuery for UnloadSlot {
    type Value = Option<Passenger>;

    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> Self::Value {
        let units = world.units();
        let carrier = units.get_by_handle(unit)?;
        let slots = &carrier.complex.cargo;
        let index = match self {
            Self::At(i) => i,
            Self::LastMatch(handle) => CargoIndex::Last(handle).find(slots.len(), |i| units.key_of(slots[i]?))?,
        };
        let cargo = slots.get(index)?.and_then(|id| units.key_of(id));
        let check =
            carrier.unit.unit_class.and_then(|id| world.class(id)).filter(|class| class.fields.is_transport()).map(
                |class| RoomCheck {
                    class: transport_handle(class),
                    complex: units.get_by_handle(cargo).and_then(|u| units.key_of(u.unit.complex_unit?)),
                },
            );
        Some(Passenger { index: index as i64, cargo, check })
    }
    #[cfg(test)]
    fn recorded(
        self,
        _: Option<u64>,
        mut read: impl FnMut(crate::units::cu_records::Trace, u64, i64) -> i64,
    ) -> Self::Value {
        use crate::units::cu_records::Trace;
        let (index, cargo) = match self {
            Self::At(i) => (i as i64, LinkedUnit::Cargo(i).recorded(None, &mut read)),
            Self::LastMatch(handle) => {
                let index = CargoIndex::Last(handle).recorded(None, &mut read)? as i64;
                (index, handle)
            }
        };
        let check = (read(Trace::IsTransport, 0, 0) != 0).then_some(RoomCheck { class: None, complex: cargo });
        Some(Passenger { index, cargo, check })
    }
}

/// Transport eligibility stays fixed over a search. Room checks and placement
/// can change both units before the next passenger is considered.
#[derive(Clone, Copy)]
pub(super) struct UnloadStart;

impl super::super::cu_records::RecordQuery for UnloadStart {
    type Value = bool;
    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> bool {
        super::super::rec::unit_and_class_in(world, unit)
            .and_then(|(_, c)| c)
            .is_some_and(|c| c.fields.is_transport() && transport_handle(c).is_some())
    }
    #[cfg(test)]
    fn recorded(self, _: Option<u64>, mut read: impl FnMut(super::super::cu_records::Trace, u64, i64) -> i64) -> bool {
        use super::super::cu_records::Trace;
        read(Trace::IsTransport, 0, 0) != 0 && read(Trace::TransportClass, 0, 0) != 0
    }
}

/// Placement callbacks may have changed both the manifest and class.
/// Only a carrier that began as a transport uses a class-specific message.
#[derive(Clone, Copy)]
pub(in crate::units) struct UnloadFailure {
    pub(in crate::units) transport: bool,
}

impl super::super::cu_records::RecordQuery for UnloadFailure {
    type Value = Option<i32>;
    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> Self::Value {
        let (carrier, class) = super::super::rec::unit_and_class_in(world, unit)?;
        if carrier.complex.cargo.is_empty() {
            return None;
        }
        if !self.transport {
            return Some(-1);
        }
        Some(
            class
                .filter(|c| transport_handle(c).is_some())
                .map_or(0, |c| super::super::cls_dispatch::unload_message(c.fields.category)),
        )
    }
    #[cfg(test)]
    fn recorded(
        self,
        _: Option<u64>,
        mut read: impl FnMut(super::super::cu_records::Trace, u64, i64) -> i64,
    ) -> Self::Value {
        if Query::CargoCount.recorded(None, &mut read) == 0 {
            return None;
        }
        Some(if self.transport { read(super::super::cu_records::Trace::UnloadFailedText, 0, 0) as i32 } else { -1 })
    }
}

/// Recheck life after the room callback. A live passenger's search parameters
/// all come from the same carrier generation before the placement callback.
#[derive(Clone, Copy)]
pub(super) struct UnloadSearch {
    pub(super) cargo: Option<UnitHandle>,
    pub(super) transport: bool,
    pub(super) at: Option<(i64, i64, bool)>,
}

impl UnloadSearch {
    fn placement(self, range: f32, linked: bool, mut read: impl FnMut(Query) -> i64) -> FindPlacement {
        let (x, y, size, corners) = match self.at {
            Some((x, y, corners)) => (x, y, 1, corners),
            None => (
                read(Query::TileX),
                read(Query::TileY),
                read(Query::Class(ClassField::TileSize)) as i32,
                read(Query::InUnitSet(99)) != 0,
            ),
        };
        FindPlacement {
            point: [0.0; 3],
            unit: self.cargo,
            class: None,
            target: None,
            footprint: crate::units::uu_tiles::TileSquare::new([x as i32, y as i32], size),
            rings: ee_base::math::um::lrintf(range),
            corners,
            include_center: true,
            face_point: false,
            linked,
        }
    }
}

impl super::super::cu_records::RecordQuery for UnloadSearch {
    type Value = Option<FindPlacement>;
    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> Self::Value {
        if long(Query::HitPoints.get(world, self.cargo)) <= 0 {
            return None;
        }
        let class = super::super::rec::unit_and_class_in(world, unit).and_then(|(_, c)| c);
        let range = if self.transport {
            class.map_or(0., |c| c.fields.unload_range)
        } else {
            FloatField::Range.resolve(world, unit)
        };
        let linked = self.at.is_none() && self.transport && class.is_some_and(|c| c.fields.domains.has(Domains::SEA));
        Some(self.placement(range, linked, |q| q.get(world, unit)))
    }
    #[cfg(test)]
    fn recorded(
        self,
        _: Option<u64>,
        mut read: impl FnMut(super::super::cu_records::Trace, u64, i64) -> i64,
    ) -> Self::Value {
        use super::super::cu_records::Trace;
        if long(Query::HitPoints.recorded(Some(UnitHandle::opt_u64(self.cargo)), &mut read)) <= 0 {
            return None;
        }
        let range = if self.transport {
            f32::from_bits(read(Trace::TransportUnloadRange, 0, 0) as u32)
        } else {
            FloatField::Range.recorded(None, &mut read)
        };
        let linked = self.at.is_none()
            && self.transport
            && Domains::from_bits(read(Trace::TransportDomains, 0, 0) as u8).has(Domains::SEA);
        Some(self.placement(range, linked, |q| q.recorded(None, &mut read)))
    }
}

/// Unloading can replace the carrier. Only a live teleporter needs an
/// effect callback before the next slot or final manifest check.
#[derive(Clone, Copy)]
pub(super) struct UnloadWalk {
    pub(super) index: Option<i64>,
    pub(super) arrival: Option<Option<UnitHandle>>,
}

pub(super) enum UnloadAction {
    #[cfg(not(test))]
    Arrival(super::super::uu_cases::Attachment),
    #[cfg(test)]
    Arrival(Option<UnitHandle>),
    Passenger(Passenger),
    Done,
}

impl super::super::cu_records::RecordQuery for UnloadWalk {
    type Value = UnloadAction;
    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> Self::Value {
        if let Some(cargo) = self.arrival {
            if Query::Class(ClassField::UnloadsAnywhere).get(world, unit) != 0 {
                #[cfg(not(test))]
                let cargo = super::super::uu_cases::Attachment::capture(world, cargo);
                return UnloadAction::Arrival(cargo);
            }
        }
        let index = self.index.unwrap_or_else(|| Query::CargoCount.get(world, unit) - 1);
        if index >= 0 {
            if let Some(passenger) = UnloadSlot::At(index as usize).resolve(world, unit) {
                return UnloadAction::Passenger(passenger);
            }
        }
        UnloadAction::Done
    }
    #[cfg(test)]
    fn recorded(
        self,
        _: Option<u64>,
        mut read: impl FnMut(super::super::cu_records::Trace, u64, i64) -> i64,
    ) -> Self::Value {
        if let Some(cargo) = self.arrival {
            if super::super::cu_records::unit_type_in(Query::Class(ClassField::UnitType).recorded(None, &mut read))
                == Some(known::unit::B_TELEPORTER)
            {
                return UnloadAction::Arrival(cargo);
            }
        }
        let index = self.index.unwrap_or_else(|| Query::CargoCount.recorded(None, &mut read) - 1);
        if index >= 0 {
            if let Some(passenger) = UnloadSlot::At(index as usize).recorded(None, &mut read) {
                return UnloadAction::Passenger(passenger);
            }
        }
        UnloadAction::Done
    }
}

/// Tile unloads scan backwards, re-reading the slot after each callback.
/// A damaged carrier instead walks the original handles in forward order.
/// A stored missile uses the first cargo handle but removes its last match.
pub(super) enum Manifest {
    Tile {
        walk: UnloadWalk,
        at: (i64, i64, bool),
        transport: Option<bool>,
    },
    Evacuate(std::vec::IntoIter<Option<UnitHandle>>),
    Stored {
        first: Option<Option<UnitHandle>>,
    },
    #[cfg(not(test))]
    NoPower([i32; 2]),
}

impl Manifest {
    pub(super) fn next(&mut self, world: &crate::World, unit: Option<UnitHandle>) -> UnloadAction {
        use super::super::cu_records::RecordQuery;
        match self {
            Self::Tile { walk, transport, .. } => {
                transport.get_or_insert_with(|| UnloadStart.resolve(world, unit));
                let action = walk.resolve(world, unit);
                walk.arrival = None;
                if let UnloadAction::Passenger(passenger) = &action {
                    walk.index = Some(passenger.index - 1);
                }
                action
            }
            Self::Evacuate(passengers) => passengers
                .find_map(|cargo| Passenger::aboard(world, unit, cargo).map(UnloadAction::Passenger))
                .unwrap_or(UnloadAction::Done),
            Self::Stored { first } => {
                if first.is_some() {
                    return UnloadAction::Done;
                }
                let cargo = crate::world::UnitView::from_world_handle(world, unit).and_then(|u| u.cargo_key(0));
                *first = Some(cargo);
                Passenger::aboard(world, unit, cargo).map_or(UnloadAction::Done, UnloadAction::Passenger)
            }
            #[cfg(not(test))]
            Self::NoPower(_) => UnloadAction::Done,
        }
    }

    #[cfg(not(test))]
    fn failure(
        &self,
        world: &mut crate::World,
        unit: Option<UnitHandle>,
    ) -> Option<super::super::player_events::EventBatch> {
        use super::super::{
            cu_records::RecordQuery,
            player_events::{EventBatch, UnitAlert},
        };
        match *self {
            Self::Tile { transport: Some(transport), .. } => {
                let text = UnloadFailure { transport }.resolve(world, unit)?;
                unit.map(|unit| EventBatch::unit(world, unit, UnitAlert::Text(text)))
            }
            Self::NoPower([x, y]) => {
                let player = world.player_key(super::super::rec::unit_in(world, unit)?.rts.player?)?;
                Some(EventBatch::message(player, (x, y), 0x274e))
            }
            _ => None,
        }
    }

    /// Remember a teleporter arrival only for the tile walk. The initial
    /// matrix is a value so aircraft altitude changes cannot leak to the next search.
    pub(super) fn placed(&mut self, cargo: Option<UnitHandle>, index: usize, location: [[f32; 4]; 4]) -> TransferStep {
        if let Self::Tile { walk, .. } = self {
            walk.arrival = Some(cargo);
        }
        TransferStep::StartUnload { index, location }
    }

    #[cfg(not(test))]
    pub(super) fn run(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Option<Option<UnitHandle>> {
        Transfer::Manifest(self).run(owner, unit, TransferEnd::Plain, sim_world)
    }
}

/// Manifest scans and single-passenger transfers share a continuation.
/// Only placement, release, action and notification callbacks interrupt
/// the scan. Dead passengers need no placement search.
#[cfg(not(test))]
pub(super) enum Transfer {
    Single(TransferStep),
    Manifest(Manifest),
}

#[cfg(not(test))]
struct CargoPass {
    manifest: Option<Manifest>,
    phase: Option<TransferStep>,
    events: Option<super::super::player_events::EventBatch>,
}

#[cfg(not(test))]
pub(super) enum Callback {
    Transfer(TransferCallback),
    Search { placement: FindPlacement, cargo: Option<UnitHandle>, index: usize },
    Arrival(super::super::uu_cases::Attachment),
    Event(super::super::player_events::EventBoundary),
    Publish,
}

#[cfg(not(test))]
impl CargoPass {
    pub(super) fn advance(
        &mut self,
        world: &mut crate::World,
        unit: Option<UnitHandle>,
        end: &mut TransferEnd<'_>,
    ) -> std::ops::ControlFlow<Option<Option<UnitHandle>>, Callback> {
        use std::ops::ControlFlow::{Break, Continue};
        loop {
            if let Some(current) = self.phase.take() {
                match current.advance(UnitStep::for_tick(world, unit), end) {
                    Break(result) if self.manifest.is_none() => return Break(result),
                    Break(_) if world.has_outputs() => return Continue(Callback::Publish),
                    Break(_) => {}
                    Continue((next, callback)) => {
                        self.phase = Some(next);
                        return Continue(Callback::Transfer(callback));
                    }
                }
            }
            let scan = self.manifest.as_mut().expect("passenger scan");
            if let Some(batch) = &mut self.events {
                return match batch.advance(world) {
                    Some(event) => Continue(Callback::Event(event)),
                    None => Break(None),
                };
            }
            match scan.next(world, unit) {
                UnloadAction::Arrival(target) => return Continue(Callback::Arrival(target)),
                UnloadAction::Passenger(passenger) => {
                    let plan = match scan {
                        Manifest::Tile { transport: Some(transport), at, .. } => {
                            ImmediateUnload::prepare_at(world, unit, passenger, *transport, Some(*at))
                        }
                        _ => ImmediateUnload::prepare(world, unit, passenger),
                    };
                    let Some(ImmediateUnload { cargo, index, placement }) = plan else { continue };
                    if let Some(placement) = placement {
                        return Continue(Callback::Search { placement, cargo, index: index as u32 as usize });
                    }
                    self.phase = Some(TransferStep::Remove { transport: Some(unit), cargo, kind: Removal::Release });
                    if world.has_outputs() {
                        return Continue(Callback::Publish);
                    }
                }
                UnloadAction::Done => {
                    if let Manifest::Stored { first } = scan {
                        // A failed placement still returns the original missile.
                        return Break(*first);
                    }
                    self.events = scan.failure(world, unit);
                    if self.events.is_none() {
                        return Break(None);
                    }
                }
            }
        }
    }
}

#[cfg(not(test))]
impl Transfer {
    pub(super) fn run(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        mut end: TransferEnd<'_>,
        sim_world: &mut crate::World,
    ) -> Option<Option<UnitHandle>> {
        use std::ops::ControlFlow::{Break, Continue};
        let (manifest, phase) = match self {
            Self::Single(step) => (None, Some(step)),
            Self::Manifest(manifest) => (Some(manifest), None),
        };
        let mut pass = CargoPass { manifest, phase, events: None };
        let mut matrix = identity();
        loop {
            let call = owner.update_in(sim_world, |world| pass.advance(world, unit, &mut end));
            let callback = match call {
                Break(result) => return result,
                Continue(callback) => callback,
            };
            match callback {
                Callback::Transfer(transfer) => transfer.deliver(owner, sim_world),
                Callback::Search { placement, cargo, index } => {
                    // Only the tile walk reuses the previous placement.
                    if !matches!(pass.manifest, Some(Manifest::Tile { .. })) {
                        matrix = identity();
                    }
                    if crate::units::uu_ffi::find_placement_of_in(owner, &placement, &mut matrix, sim_world) {
                        pass.phase = Some(pass.manifest.as_mut().expect("passenger scan").placed(cargo, index, matrix));
                    }
                }
                Callback::Arrival(target) => target.emit(
                    owner,
                    crate::game_ids::EEGraphicEffectID::kGraphicEffectCalamityTeleportIn,
                    false,
                    sim_world,
                ),
                Callback::Event(event) => event.deliver(owner, sim_world),
                Callback::Publish => {}
            }
        }
    }
}

#[cfg(not(test))]
impl TransferCallback {
    pub(super) fn deliver(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        match self {
            Self::Place { cargo, mut location, lift } => {
                if let Some(height) = lift {
                    location[2][3] += height;
                }
                super::super::u12a_small::game::set_transformation_of(owner, cargo, &location, true, sim_world);
            }
            Self::Release(last) => last.finish(owner, sim_world),
            Self::Panel(panel) => panel.deliver(sim_world),
            Self::Idle(cargo) => {
                super::super::cu_body::CommandChange::Start { unit: cargo, action: EEUnitActionID::kActionIdle }
                    .run(owner, sim_world);
                super::super::uck_kinds::game::current_action(owner, cargo, false, sim_world);
            }
        }
    }
}

#[cfg(not(test))]
pub(in crate::units) fn unload_stored(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    Manifest::Stored { first: None }.run(owner, unit, sim_world).unwrap_or(None)
}

#[cfg(not(test))]
pub(in crate::units) fn evacuate(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    passengers: Vec<Option<UnitHandle>>,
    sim_world: &mut crate::World,
) {
    if !passengers.is_empty() {
        Manifest::Evacuate(passengers.into_iter()).run(owner, unit, sim_world);
    }
}

#[cfg(not(test))]
pub(in crate::units) fn no_power(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    tile: [i32; 2],
    sim_world: &mut crate::World,
) {
    Manifest::NoPower(tile).run(owner, unit, sim_world);
}

/// Scan the current passengers from the tail, preserving the starting
/// transport eligibility even if a placement changes the carrier class.
#[cfg(not(test))]
pub fn unload_cargo_at_tile<H: CuCargoHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    x: i64,
    y: i64,
    corners: bool,
    sim_world: &mut crate::World,
) {
    let walk = UnloadWalk { index: None, arrival: None };
    Manifest::Tile { walk, transport: None, at: (x, y, corners) }.run(h.world_owner(), unit, sim_world);
}

#[cfg(test)]
/// `UnloadCargoAtTile(x, y, corners)`: every cargo unit that fits near the tile unloaded (from the back; a
/// teleporter's with the teleport effect), dead ones released; an unload-failed event when any stay aboard.
pub fn unload_cargo_at_tile<H: CuCargoHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    x: i64,
    y: i64,
    corners: bool,
    sim_world: &mut crate::World,
) {
    let mut m = identity();
    let transport = h.read_record(unit, UnloadStart, sim_world);
    let mut walk = UnloadWalk { index: None, arrival: None };
    loop {
        let action = h.read_record(unit, walk, sim_world);
        walk.arrival = None;
        let passenger = match action {
            UnloadAction::Arrival(target) => {
                h.record(
                    super::super::cu_records::Trace::TeleportInEffect,
                    unit,
                    UnitHandle::opt_u64(target),
                    0,
                    0,
                    &mut [0.; 4],
                    sim_world,
                );
                continue;
            }
            UnloadAction::Done => break,
            UnloadAction::Passenger(p) => p,
        };
        let cargo = passenger.cargo;
        let i = passenger.index;
        walk.index = Some(i - 1);
        if !passenger.can_unload(h, unit, transport, sim_world) {
            continue;
        }
        let search = UnloadSearch { cargo, transport, at: Some((x, y, corners)) };
        if let Some(p) = h.read_record(unit, search, sim_world) {
            if h.find_placement(&p, &mut m, sim_world) {
                h.unload_cargo_at(unit, i, &m, sim_world);
                walk.arrival = Some(cargo);
            }
        } else {
            h.release_cargo(unit, cargo, sim_world);
        }
    }
    h.report_unload_failure(unit, transport, sim_world);
}

/// A live passenger needs a placement search. Dead passengers still
/// occupy a slot and must be released outside the roster borrow.
pub(crate) struct ImmediateUnload {
    cargo: Option<UnitHandle>,
    index: i64,
    placement: Option<FindPlacement>,
}

impl ImmediateUnload {
    #[cfg(not(test))]
    pub(crate) fn prepare(world: &mut crate::World, unit: Option<UnitHandle>, passenger: Passenger) -> Option<Self> {
        use super::super::cu_records::RecordQuery;
        let transport = UnloadStart.resolve(world, unit);
        Self::prepare_at(world, unit, passenger, transport, None)
    }

    #[cfg(not(test))]
    fn prepare_at(
        world: &mut crate::World,
        unit: Option<UnitHandle>,
        passenger: Passenger,
        transport: bool,
        at: Option<(i64, i64, bool)>,
    ) -> Option<Self> {
        use super::super::cu_records::RecordQuery;
        let Passenger { cargo, index, check } = passenger;
        if let Some(check) = check {
            if !transport || !super::super::ucn_noted::has_room_in(world, check.class, unit, check.complex) {
                return None;
            }
        }
        let placement = UnloadSearch { cargo, transport, at }.resolve(world, unit);
        Some(Self { cargo, index, placement })
    }

    pub(crate) fn run(
        self,
        h: &mut (impl CuCargoHost + ?Sized),
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> bool {
        self.place(h, unit, &mut identity(), sim_world)
    }

    fn place(
        self,
        h: &mut (impl CuCargoHost + ?Sized),
        unit: Option<UnitHandle>,
        matrix: &mut [[f32; 4]; 4],
        sim_world: &mut crate::World,
    ) -> bool {
        let Some(placement) = self.placement else {
            h.release_cargo(unit, self.cargo, sim_world);
            return true;
        };
        if !h.find_placement(&placement, matrix, sim_world) {
            return false;
        }
        h.unload_cargo_at(unit, self.index, matrix, sim_world);
        true
    }
}

/// `UnloadCargoNow(cargo)`: unload next to the transport or release a dead passenger.
#[cfg(test)]
pub(super) fn unload_cargo_now<H: CuCargoHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    cargo: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> bool {
    let transport = h.read_record(unit, UnloadStart, sim_world);
    let Some(passenger) = h.read_record(unit, UnloadSlot::LastMatch(cargo), sim_world) else { return false };
    let index = passenger.index;
    if !passenger.can_unload(h, unit, transport, sim_world) {
        return false;
    }
    let placement = h.read_record(unit, UnloadSearch { cargo, transport, at: None }, sim_world);
    ImmediateUnload { cargo, index, placement }.run(h, unit, sim_world)
}
