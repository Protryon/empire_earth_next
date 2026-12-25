//! Units that come out, one by one, and the cargo handed to a replacement.

use super::*;

/// A release returns the passenger's population now. An unload already
/// returned it before placement. Capture selection after the list edit and
/// post the notice before either holder can be released.
pub(super) enum Removal {
    Release,
    Unload(usize),
}

impl Removal {
    pub(super) fn apply(self, step: &mut UnitStep<'_>, cargo: Option<UnitHandle>) -> Option<bool> {
        use super::super::cu_records::RecordQuery;
        let index = match self {
            Self::Release => {
                let index = CargoIndex::Last(cargo).resolve(step.world, step.handle)?;
                super::super::uck_dispatch::adjust_population(step.world, step.handle, cargo, true);
                index
            }
            Self::Unload(index) => index,
        };
        Some(step.change(Change::UnloadCargo { cargo, index }))
    }

    /// A passenger invalidation names only the passenger. Resolve its
    /// current container in the edit that removes its last matching slot.
    pub(super) fn remove_from(
        self,
        step: &mut UnitStep<'_>,
        transport: Option<Option<UnitHandle>>,
        cargo: Option<UnitHandle>,
    ) -> Option<(Option<UnitHandle>, bool)> {
        let unit = transport.unwrap_or_else(|| LinkedUnit::Container.get(step.world, cargo));
        if transport.is_none() && unit.is_none() {
            return None;
        }
        let retained = if transport.is_some() {
            self.apply(step, cargo)?
        } else {
            self.apply(&mut UnitStep::for_tick(step.world, unit), cargo)?
        };
        Some((unit, retained))
    }

    #[cfg(test)]
    pub(super) fn finish(
        self,
        h: &mut (impl CuHost + ?Sized),
        transport: Option<Option<UnitHandle>>,
        cargo: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Option<(Option<UnitHandle>, bool)> {
        let unit = transport?;
        let index = match self {
            Self::Release => {
                let index = h.read_record(unit, CargoIndex::Last(cargo), sim_world)?;
                h.cargo_removed(unit, cargo, sim_world);
                index
            }
            Self::Unload(index) => index,
        };
        let retained = h.write_record(unit, Change::UnloadCargo { cargo, index }, sim_world);
        h.notice_if_selected(unit, None, sim_world);
        Some((unit, retained))
    }
}

/// Unloading leaves the slot in place while transformation and activity
/// callbacks run. Dead passengers do not change the population.
pub(super) fn prepare_unload(step: &mut UnitStep<'_>, index: usize) -> (Option<UnitHandle>, bool) {
    let cargo = LinkedUnit::Cargo(index).get(step.world, step.handle);
    let alive = long(Query::HitPoints.get(step.world, cargo)) > 0;
    if alive {
        super::super::uck_dispatch::adjust_population(step.world, step.handle, cargo, true);
    }
    (cargo, alive)
}

/// Each phase completes under the transport borrow until a destructor
/// needs to run. It sees the old link and room before the replacement.
pub(in crate::units) enum CargoTransfer {
    Replace { old: Option<UnitHandle>, new: Option<UnitHandle> },
    Relink { old: Option<UnitHandle>, new: Option<UnitHandle> },
}

/// A replacement keeps its original carrier across passenger and container
/// destructors. The old passenger's live container is read after its release.
pub(in crate::units) struct PassengerReplacement {
    carrier: Option<UnitHandle>,
    phase: TransferStep,
}

impl PassengerReplacement {
    pub(in crate::units) fn new(carrier: Option<UnitHandle>, transfer: CargoTransfer) -> Self {
        Self { carrier, phase: TransferStep::Begin(transfer) }
    }

    pub(in crate::units) fn advance(
        self,
        world: &mut crate::World,
    ) -> Option<(Self, super::super::cu_records::FinalRelease)> {
        use std::ops::ControlFlow;
        let carrier = self.carrier;
        match self.phase.advance(UnitStep::for_tick(world, carrier), &mut TransferEnd::Plain) {
            ControlFlow::Break(_) => None,
            ControlFlow::Continue((phase, TransferCallback::Release(last))) => Some((Self { carrier, phase }, last)),
            ControlFlow::Continue(_) => unreachable!("replacement only releases references"),
        }
    }
}

/// A building chooses rally orders only after the passenger's final
/// release. Other callers only need the retained handle or the part link.
pub(super) enum TransferEnd<'a> {
    Plain,
    CheckPart(Option<UnitHandle>),
    Land { yaw: f32, orders: &'a mut super::super::ucb_release::ReleaseOrders },
}

pub(super) enum TransferStep {
    Admit(AdmissionRequest),
    Passenger { id: i64, location: [[f32; 4]; 4] },
    StartUnload { index: usize, location: [[f32; 4]; 4] },
    OnGround { passenger: Landing, location: [[f32; 4]; 4] },
    Begin(CargoTransfer),
    Remove { transport: Option<Option<UnitHandle>>, cargo: Option<UnitHandle>, kind: Removal },
    Unload(Landing, UnloadPhase),
    ReleaseUnloaded { cargo: Option<UnitHandle>, retained: bool },
    Unloaded(Option<Option<UnitHandle>>),
    ReleaseReplaced { old: Option<UnitHandle>, index: usize, new: Option<UnitHandle> },
    ReleasePassenger { cargo: Option<UnitHandle>, swap: Option<Swap> },
    ReleaseContainer { cargo: Option<UnitHandle>, swap: Option<Swap> },
    Detach { cargo: Option<UnitHandle>, swap: Option<Swap> },
    Relink { index: usize, new: Option<UnitHandle> },
    Attach(Option<UnitHandle>),
    Done,
}

pub(super) enum TransferCallback {
    Place { cargo: Option<UnitHandle>, location: [[f32; 4]; 4], lift: Option<f32> },
    Release(super::super::cu_records::FinalRelease),
    Panel(crate::world::ui_posts::IconRefresh),
    Idle(Option<UnitHandle>),
}

#[derive(Clone, Copy)]
pub(super) struct Landing {
    cargo: Option<UnitHandle>,
    index: usize,
}

pub(super) enum UnloadPhase {
    Placed,
    ClearBeforeIdle,
    CheckIdle,
    AfterIdle,
    ClearAfterIdle,
}

impl Landing {
    /// The placement callback may have changed either class or moved the
    /// passenger to another tile. Sample the planet and altitude afterwards.
    fn lift(self, step: &mut UnitStep<'_>) -> Option<f32> {
        use super::super::cu_records::RecordQuery;
        if !Domains::from_bits(Query::Class(ClassField::Domains).get(step.world, self.cargo) as u8).has(Domains::AIR) {
            return None;
        }
        if let Some(key) = step.world.units().id_of_handle(self.cargo) {
            super::super::uu_cloak::assign_planet(step.world, key);
        }
        let air_base = super::super::rec::unit_and_class_in(step.world, step.handle)
            .and_then(|(_, c)| c)
            .is_some_and(|c| c.fields.is_air_base());
        (!air_base).then(|| FloatField::CruiseAltitude.resolve(step.world, self.cargo))
    }

    fn automated_citizen(self, world: &crate::World) -> bool {
        citizen(Query::Class(ClassField::Category).get(world, self.cargo)) && Query::IsHuman.get(world, self.cargo) == 0
    }
    fn needs_idle(self, world: &crate::World) -> bool {
        let read = |q: Query| q.get(world, self.cargo);
        long(read(Query::HitPoints)) > 0
            && (read(Query::IsHuman) != 0
                || (!Domains::from_bits(read(Query::Class(ClassField::Domains)) as u8).has(Domains::AIR)
                    && super::super::cu_records::unit_type_in(read(Query::Class(ClassField::UnitType)))
                        != Some(known::unit::SP15_SPACE_FIGHTER)))
    }
}

pub(super) struct Swap {
    index: usize,
    room: i32,
    new: Option<UnitHandle>,
}

impl CargoTransfer {
    #[cfg(not(test))]
    pub(in crate::units) fn run(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> bool {
        let end = match self {
            Self::Relink { old, .. } => TransferEnd::CheckPart(old),
            _ => TransferEnd::Plain,
        };
        TransferStep::Begin(self).run(owner, unit, end, sim_world).is_some()
    }

    pub(super) fn prepare(self, step: &mut UnitStep<'_>) -> TransferStep {
        use super::super::cu_records::RecordQuery;
        match self {
            Self::Replace { old, new } => {
                let Some(index) = CargoIndex::First(old).resolve(step.world, step.handle) else {
                    return TransferStep::Done;
                };
                let weight = Query::Class(ClassField::Weight);
                let cost = long(weight.get(step.world, new));
                let room =
                    long(Query::CargoRoom.get(step.world, step.handle)).wrapping_add(long(weight.get(step.world, old)));
                step.change(Change::Field(Field::CargoRoom(room)));
                TransferStep::ReleasePassenger {
                    cargo: old,
                    swap: Some(Swap { index, room: room.wrapping_sub(cost).max(0), new }),
                }
            }
            Self::Relink { old, new } => {
                let Some(index) = CargoIndex::Last(old).resolve(step.world, step.handle) else {
                    return TransferStep::Done;
                };
                TransferStep::ReleaseReplaced { old, index, new }
            }
        }
    }
}

impl TransferStep {
    #[cfg(not(test))]
    pub(super) fn run(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        end: TransferEnd<'_>,
        sim_world: &mut crate::World,
    ) -> Option<Option<UnitHandle>> {
        Transfer::Single(self).run(owner, unit, end, sim_world)
    }

    pub(super) fn advance(
        mut self,
        mut step: UnitStep<'_>,
        end: &mut TransferEnd<'_>,
    ) -> std::ops::ControlFlow<Option<Option<UnitHandle>>, (Self, TransferCallback)> {
        use super::super::cu_records::FinalRelease;
        use std::ops::ControlFlow;
        loop {
            let (release, next) = match self {
                Self::Admit(request) => return ControlFlow::Break(request.begin(step)),
                Self::Begin(request) => {
                    self = request.prepare(&mut step);
                    continue;
                }
                Self::Passenger { id, location } => {
                    let slot = Query::PassengerIndex(id).get(step.world, step.handle);
                    self = match usize::try_from(slot) {
                        Ok(index) => Self::StartUnload { index, location },
                        Err(_) => Self::Unloaded(None),
                    };
                    continue;
                }
                Self::StartUnload { index, location } => {
                    let (cargo, alive) = prepare_unload(&mut step, index);
                    let passenger = Landing { cargo, index };
                    if alive {
                        return ControlFlow::Continue((
                            Self::OnGround { passenger, location },
                            TransferCallback::Place { cargo, location, lift: None },
                        ));
                    }
                    self = Self::Unload(passenger, UnloadPhase::CheckIdle);
                    continue;
                }
                Self::OnGround { passenger, location } => {
                    self = Self::Unload(passenger, UnloadPhase::Placed);
                    if let Some(height) = passenger.lift(&mut step) {
                        return ControlFlow::Continue((
                            self,
                            TransferCallback::Place { cargo: passenger.cargo, location, lift: Some(height) },
                        ));
                    }
                    continue;
                }
                Self::Unload(passenger, phase) => {
                    use UnloadPhase::*;
                    let Landing { cargo, index } = passenger;
                    let remove = Self::Remove { transport: Some(step.handle), cargo, kind: Removal::Unload(index) };
                    let container = || LinkedUnit::Container.get(step.world, cargo);
                    match phase {
                        Placed => {
                            if LinkedUnit::PreviousPart.get(step.world, cargo).is_none() {
                                // (cargo that is gone counts as on the map)
                                let on_map =
                                    step.world.units().get_by_handle(cargo).is_none_or(|u| u.rts.tile_xy.is_some());
                                crate::app::active_ffi::queue_unit_in(step.world, cargo, on_map);
                            }
                            self = Self::Unload(passenger, CheckIdle);
                            continue;
                        }
                        CheckIdle if passenger.automated_citizen(step.world) => {
                            (container(), Self::Unload(passenger, ClearBeforeIdle))
                        }
                        ClearBeforeIdle | CheckIdle => {
                            if matches!(phase, ClearBeforeIdle) {
                                Change::Link(Link::Container, None).apply(step.world, cargo);
                            }
                            self = Self::Unload(passenger, AfterIdle);
                            if passenger.needs_idle(step.world) {
                                return ControlFlow::Continue((self, TransferCallback::Idle(cargo)));
                            }
                            continue;
                        }
                        // Action callbacks can replace the passenger's class and container.
                        AfterIdle if !passenger.automated_citizen(step.world) => {
                            (container(), Self::Unload(passenger, ClearAfterIdle))
                        }
                        AfterIdle | ClearAfterIdle => {
                            if matches!(phase, ClearAfterIdle) {
                                Change::Link(Link::Container, None).apply(step.world, cargo);
                            }
                            self = remove;
                            continue;
                        }
                    }
                }
                Self::Remove { transport, cargo, kind } => {
                    let unload = matches!(kind, Removal::Unload(_));
                    let Some((unit, retained)) = kind.remove_from(&mut step, transport, cargo) else {
                        return ControlFlow::Break(None);
                    };
                    self = if unload {
                        Self::ReleaseUnloaded { cargo, retained }
                    } else {
                        Self::ReleasePassenger { cargo, swap: None }
                    };
                    if let Some(panel) =
                        unit.and_then(|unit| super::super::player_units::selected_panel_in(step.world, unit, None))
                    {
                        return ControlFlow::Continue((self, TransferCallback::Panel(panel)));
                    }
                    continue;
                }
                Self::ReleaseUnloaded { cargo, retained } => {
                    announce_cargo(SimEvent::CargoUnloaded, step.handle, cargo, step.world);
                    (cargo, Self::Unloaded(retained.then_some(cargo)))
                }
                Self::Unloaded(retained) => {
                    if let TransferEnd::Land { yaw, orders } = end {
                        **orders = super::super::ucb_release::ReleaseOrders::landed(
                            step.world,
                            step.handle,
                            retained.unwrap_or_default(),
                            *yaw,
                        );
                    }
                    return ControlFlow::Break(retained);
                }
                Self::ReleasePassenger { cargo, swap } => (cargo, Self::ReleaseContainer { cargo, swap }),
                Self::ReleaseContainer { cargo, swap } => {
                    let carrier = LinkedUnit::Container.get(step.world, cargo);
                    (carrier, Self::Detach { cargo, swap })
                }
                Self::Detach { cargo, swap } => {
                    Change::Link(Link::Container, None).apply(step.world, cargo);
                    if let Some(Swap { index, new, room }) = swap {
                        step.change(Change::Link(Link::CargoAt(index), new));
                        step.change(Change::Field(Field::CargoRoom(room)));
                        retain_passenger(&mut step, new);
                    }
                    self = Self::Done;
                    continue;
                }
                Self::ReleaseReplaced { old, index, new } => (old, Self::Relink { index, new }),
                Self::Relink { index, new } => {
                    step.change(Change::Link(Link::CargoAt(index), new));
                    UnitStep::for_tick(step.world, new).retain();
                    let carrier = LinkedUnit::Container.get(step.world, new);
                    if carrier == step.handle {
                        self = Self::Done;
                        continue;
                    }
                    (carrier, Self::Attach(new))
                }
                Self::Attach(new) => {
                    Change::Link(Link::Container, step.handle).apply(step.world, new);
                    step.retain();
                    self = Self::Done;
                    continue;
                }
                Self::Done => {
                    return ControlFlow::Break(match *end {
                        TransferEnd::CheckPart(old) if LinkedUnit::PreviousPart.get(step.world, step.handle) == old => {
                            Some(old)
                        }
                        _ => None,
                    });
                }
            };
            if let Some(last) = FinalRelease::take(step.world, release) {
                return ControlFlow::Continue((next, TransferCallback::Release(last)));
            }
            self = next;
        }
    }
}

/// `ReleaseCargo(cargo)`: the cargo taken off the list (the class told, its weight given back), released.
pub fn release_cargo<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    cargo: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    release_passenger(h, Some(unit), cargo, sim_world);
}

pub(in crate::units) fn release_passenger<H: CuHost + ?Sized>(
    h: &mut H,
    transport: Option<Option<UnitHandle>>,
    cargo: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    #[cfg(not(test))]
    {
        TransferStep::Remove { transport, cargo, kind: Removal::Release }.run(
            h.world_owner(),
            transport.unwrap_or(cargo),
            TransferEnd::Plain,
            sim_world,
        );
    }
    #[cfg(test)]
    {
        let Some((unit, _)) = Removal::Release.finish(h, transport, cargo, sim_world) else { return };
        h.dereference(unit, cargo, sim_world);
        h.unit_container_dereference(cargo, sim_world);
        h.write_peer(unit, cargo, Change::Link(Link::Container, None), sim_world);
    }
}

/// `ReplaceCargo(old, new)`: `new` takes `old`'s place aboard (the room adjusted, never below 0).
#[cfg(test)]
pub fn replace_cargo<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    old: Option<UnitHandle>,
    new: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    let index = h.read_record(unit, CargoIndex::First(old), sim_world);
    let cost = long(h.read_peer(unit, new, Query::Class(ClassField::Weight), sim_world));
    let Some(index) = index else { return };
    let room = long(h.read_record(unit, Query::CargoRoom, sim_world)).wrapping_add(long(h.read_peer(
        unit,
        old,
        Query::Class(ClassField::Weight),
        sim_world,
    )));
    h.write_record(unit, Change::Field(Field::CargoRoom(room)), sim_world);
    h.dereference(unit, old, sim_world);
    h.unit_container_dereference(old, sim_world);
    h.write_peer(unit, old, Change::Link(Link::Container, None), sim_world);
    h.write_record(unit, Change::Link(Link::CargoAt(index), new), sim_world);
    let room = room.wrapping_sub(cost);
    h.write_record(unit, Change::Field(Field::CargoRoom(room)), sim_world);
    h.write_record(unit, Change::Field(Field::CargoRoom(if room > 0 { room } else { 0 })), sim_world);
    h.reference_other(unit, new, sim_world);
    if h.read_peer(unit, new, LinkedUnit::Container, sim_world) != unit {
        h.write_peer(unit, new, Change::Link(Link::Container, unit), sim_world);
        h.reference_unit(unit, sim_world);
    }
}

/// Whether a class's answer to `ClassField::Category` is one of the citizens'.
fn citizen(category: i64) -> bool {
    matches!(
        EEUnitCategory::from_id(category as u32),
        Some(EEUnitCategory::kUnitCategoryLandCitizen | EEUnitCategory::kUnitCategoryNavalCitizen)
    )
}

/// `if (c->mContainer) c->mContainer->Dereference(); c->mContainer = NULL;`
#[cfg(test)]
fn drop_container<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    cargo: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    if h.read_peer(unit, cargo, LinkedUnit::Container, sim_world).is_some() {
        h.unit_container_dereference(cargo, sim_world);
    }
    h.write_peer(unit, cargo, Change::Link(Link::Container, None), sim_world);
}

#[cfg(not(test))]
pub(in crate::units) fn unload_by_id(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    id: i64,
    location: &[[f32; 4]; 4],
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    TransferStep::Passenger { id, location: *location }
        .run(owner, unit, TransferEnd::Plain, sim_world)
        .unwrap_or_default()
}

#[cfg(not(test))]
pub(in crate::units) fn release_from_building(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    id: u32,
    location: &[[f32; 4]; 4],
    yaw: f32,
    sim_world: &mut crate::World,
) -> (Option<UnitHandle>, super::super::ucb_release::ReleaseOrders) {
    let mut orders = super::super::ucb_release::ReleaseOrders::Return;
    let end = TransferEnd::Land { yaw, orders: &mut orders };
    let cargo = TransferStep::Passenger { id: i64::from(id), location: *location }.run(owner, unit, end, sim_world);
    (cargo.unwrap_or_default(), orders)
}

/// `UnloadCargoAt(index, location)`: the living cargo placed (an aircraft at cruise altitude unless at an air base),
/// activated, idle; it leaves the list and its container; the answer is the cargo when something else still
/// references it, else 0.
pub fn unload_cargo_at<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    index: i64,
    location: &[[f32; 4]; 4],
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    #[cfg(not(test))]
    {
        TransferStep::StartUnload { index: index as u32 as usize, location: *location }
            .run(h.world_owner(), unit, TransferEnd::Plain, sim_world)
            .unwrap_or_default()
    }
    #[cfg(test)]
    {
        let (cargo, alive) = {
            let cargo = h.read_record(unit, LinkedUnit::Cargo(index as u32 as usize), sim_world);
            (cargo, long(h.read_peer(unit, cargo, Query::HitPoints, sim_world)) > 0)
        };
        if alive {
            h.cargo_unloaded(unit, cargo, sim_world);
            h.set_unit_transformation(unit, cargo, location, sim_world);
            if Domains::from_bits(h.read_peer(unit, cargo, Query::Class(ClassField::Domains), sim_world) as u8)
                .has(Domains::AIR)
            {
                h.set_land_planet(cargo, sim_world);
                if !h.is_air_base(unit, sim_world) {
                    // a copy of the location at cruise altitude (units round 14: was EECuSetTransformationAtZ)
                    let mut t = *location;
                    t[2][3] += h.read_peer(unit, cargo, FloatField::CruiseAltitude, sim_world);
                    h.set_unit_transformation(unit, cargo, &t, sim_world);
                }
            }
            h.unloaded_activity(unit, cargo, sim_world);
        }
        let category = h.read_peer(unit, cargo, Query::Class(ClassField::Category), sim_world);
        if h.read_peer(unit, cargo, Query::IsHuman, sim_world) == 0 && citizen(category) {
            drop_container(h, unit, cargo, sim_world);
        }
        if long(h.read_peer(unit, cargo, Query::HitPoints, sim_world)) > 0
            && (h.read_peer(unit, cargo, Query::IsHuman, sim_world) != 0
                || (!Domains::from_bits(h.read_peer(unit, cargo, Query::Class(ClassField::Domains), sim_world) as u8)
                    .has(Domains::AIR)
                    && super::super::cu_records::unit_type_in(h.read_peer(
                        unit,
                        cargo,
                        Query::Class(ClassField::UnitType),
                        sim_world,
                    )) != Some(known::unit::SP15_SPACE_FIGHTER)))
        {
            h.unit_start_action(cargo, EEUnitActionID::kActionIdle, sim_world);
            h.unit_action_changed(unit, cargo, sim_world);
        }
        let category = h.read_peer(unit, cargo, Query::Class(ClassField::Category), sim_world);
        if h.read_peer(unit, cargo, Query::IsHuman, sim_world) != 0 || !citizen(category) {
            drop_container(h, unit, cargo, sim_world);
        }
        let retained = Removal::Unload(index as usize)
            .finish(h, Some(unit), cargo, sim_world)
            .is_some_and(|(_, retained)| retained);
        h.dereference(unit, cargo, sim_world);
        if retained {
            cargo
        } else {
            None
        }
    }
}

/// The identity (`GETransformation()`): the callers' placement before the search writes it.
pub(super) fn identity() -> [[f32; 4]; 4] {
    let mut m = [[0.0; 4]; 4];
    for (i, row) in m.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    m
}

pub(in crate::units) fn transport_handle(cls: &crate::world::UnitClass) -> Option<UnitClassHandle> {
    let kinds = crate::units::kinds::class_kinds_of(cls.fields.category);
    if kinds.is(crate::units::kinds::ClassKinds::TRANSPORT) {
        Some(cls.as_handle())
    } else {
        None
    }
}
