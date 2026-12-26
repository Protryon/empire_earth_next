//! Units that go into a carrier or a building.

use super::*;

/// Map removal can run selection and effect callbacks. Resolve the current
/// carrier class and the passenger's latest off-map entry only afterwards.
#[derive(Clone, Copy)]
pub(in crate::units) enum Stow {
    Load { preserve_population: bool },
    Garrison,
}

impl Stow {
    pub(super) fn reason(self, carrier: impl FnOnce() -> (bool, Option<ClassId>)) -> Option<i32> {
        match self {
            Self::Garrison => Some(7),
            Self::Load { .. } => match carrier() {
                (true, Some(known::unit::B_FORTRESS)) => Some(6),
                (true, _) => Some(1),
                (false, Some(known::unit::B_AIRPORT)) => Some(5),
                _ => None,
            },
        }
    }
    pub(in crate::units) fn apply(self, world: &mut crate::World, unit: Option<UnitHandle>, cargo: Option<UnitHandle>) {
        let reason = self.reason(|| {
            let class = super::super::rec::unit_and_class_in(world, unit).and_then(|(_, c)| c);
            (
                class.is_some_and(|c| c.fields.is_transport()),
                super::super::cu_records::unit_type_in(Query::Class(ClassField::UnitType).get(world, unit)),
            )
        });
        if let Some((cargo, reason)) = cargo.zip(reason) {
            super::super::player_lists::set_reason_in(world, cargo, reason);
        }
        if matches!(self, Self::Load { preserve_population: false }) {
            super::super::uck_dispatch::adjust_population(world, unit, cargo, false);
        }
    }
    pub(super) fn finish(
        self,
        h: &mut (impl CuHost + ?Sized),
        unit: Option<UnitHandle>,
        cargo: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        #[cfg(not(test))]
        super::super::cu_misc::board_passenger(h, unit, cargo, self, sim_world);
        #[cfg(test)]
        {
            use super::super::cu_records::Trace;
            let info =
                h.record(Trace::OffMapInfo, unit, UnitHandle::opt_u64(cargo), 0, 0, &mut [0.; 4], sim_world) as u64;
            if info == 0 {
                return;
            }
            let reason = self.reason(|| {
                (
                    h.record(Trace::IsTransport, unit, 0, 0, 0, &mut [0.; 4], sim_world) != 0,
                    super::super::cu_records::unit_type_in(h.read_record(
                        unit,
                        Query::Class(ClassField::UnitType),
                        sim_world,
                    )),
                )
            });
            if let Some(reason) = reason {
                h.record(Trace::SetOffMapReason, None, info, i64::from(reason), 0, &mut [0.; 4], sim_world);
            }
        }
    }
}

/// `LoadCargo(cargo, ignore_room, arg3)`: 0 when the living cargo fits (or the room is ignored): its weight
/// taken, it is aboard (referenced, contained), off the map with its reason, the class told; else 7.
pub fn load_cargo<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    cargo: Option<UnitHandle>,
    ignore_room: bool,
    arg3: bool,
    sim_world: &mut crate::World,
) -> i64 {
    if !(Admission::Load { cargo, ignore_room }).apply(h, unit, sim_world) {
        return 7;
    }
    finish_load(h, unit, cargo, arg3, sim_world);
    0
}

/// Tells the mods what a carrier took aboard or set down. Cargo that is lost with it, or dies aboard, is not set down.
pub(super) fn announce_cargo(
    event: SimEvent,
    unit: Option<UnitHandle>,
    cargo: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    if sim_world.hears(event) {
        let cargo = sim_world.script_unit(cargo);
        sim_world.announce_unit(event, unit, &[cargo]);
    }
}

pub(super) enum AdmissionRequest {
    Ready(Admission),
    /// Resolve the new base object’s aircraft link during the capacity check.
    Fighter(Option<UnitHandle>),
}

impl AdmissionRequest {
    /// Return the affected unit on success. An adjustment changes only
    /// the carrier. Boarding also prepares the passenger for map removal.
    pub(super) fn begin(self, mut step: UnitStep<'_>) -> Option<Option<UnitHandle>> {
        let admission = match self {
            Self::Ready(request) => request,
            Self::Fighter(created) => {
                Admission::Load { cargo: super::super::rec::complex_of(step.world, created), ignore_room: true }
            }
        };
        if !admission.update(&mut step) {
            return None;
        }
        let cargo = match admission {
            Admission::Load { cargo, .. } => {
                retain_passenger(&mut step, cargo);
                cargo
            }
            Admission::Garrison(cargo) => cargo,
            Admission::Adjust { .. } => return Some(step.handle),
        };
        super::super::cu_misc::prepare_departure(UnitStep::for_tick(step.world, cargo));
        Some(cargo)
    }
}

pub(super) fn retain_passenger(step: &mut UnitStep<'_>, cargo: Option<UnitHandle>) {
    UnitStep::for_tick(step.world, cargo).retain();
    if LinkedUnit::Container.get(step.world, cargo) != step.handle {
        Change::Link(Link::Container, step.handle).apply(step.world, cargo);
        step.retain();
    }
}

#[cfg(not(test))]
pub(in crate::units) fn load_fighter(
    h: &mut impl CuHost,
    unit: Option<UnitHandle>,
    created: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    if let Some(cargo) = TransferStep::Admit(AdmissionRequest::Fighter(created)).run(
        h.world_owner(),
        unit,
        TransferEnd::Plain,
        sim_world,
    ) {
        finish_load(h, unit, cargo, false, sim_world);
    }
}

fn finish_load(
    h: &mut (impl CuHost + ?Sized),
    unit: Option<UnitHandle>,
    cargo: Option<UnitHandle>,
    arg3: bool,
    sim_world: &mut crate::World,
) {
    #[cfg(test)]
    {
        h.reference_other(unit, cargo, sim_world);
        if h.read_peer(unit, cargo, LinkedUnit::Container, sim_world) != unit {
            h.write_peer(unit, cargo, Change::Link(Link::Container, unit), sim_world);
            h.reference_unit(unit, sim_world);
        }
    }
    #[cfg(test)]
    h.take_off_map(unit, cargo, sim_world);
    Stow::Load { preserve_population: arg3 }.finish(h, unit, cargo, sim_world);
    #[cfg(test)]
    {
        h.cargo_added(unit, cargo, arg3, sim_world);
        h.notice_if_selected(unit, cargo, sim_world);
    }
    announce_cargo(SimEvent::CargoLoaded, unit, cargo, sim_world);
}

/// `GarrisonUnit(cargo)`: when its weight fits the garrison, it joins (weight and population), leaves the map
/// (reason 7), dies and counts as a dead unit.
pub fn garrison_unit<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    cargo: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> bool {
    if !Admission::Garrison(cargo).apply(h, unit, sim_world) {
        return false;
    }
    #[cfg(test)]
    h.take_off_map(unit, cargo, sim_world);
    Stow::Garrison.finish(h, unit, cargo, sim_world);
    h.kill_unit(cargo, sim_world);
    CargoLoss::Garrison(cargo).finish(h, unit, sim_world);
    true
}

/// `AddGarrison(amount, population)`: the weight added (never below 0) and the population set, if it fits.
pub fn add_garrison<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    amount: i64,
    population: i64,
    sim_world: &mut crate::World,
) -> bool {
    Admission::Adjust { amount: long(amount), population: long(population) }.apply(h, unit, sim_world)
}

/// A replacement starts with its class garrison. Admit only the excess
/// and clear the source even if the replacement lacks room for it.
pub(in crate::units) fn take_over_load(step: &mut UnitStep<'_>, other: Option<UnitHandle>) {
    use super::super::rec;
    let (amount, population) = rec::unit_and_class_in(step.world, step.handle)
        .map(|(_, class)| {
            let (count, pop) = rec::unit_in(step.world, other)
                .map_or((0, 0), |u| (u.complex.garrison_count, u.complex.garrison_population));
            (count - class.map_or(0, |c| c.fields.initial_garrison_count), pop)
        })
        .unwrap_or_default();
    Admission::Adjust { amount, population }.update(step);
    UnitStep::for_tick(step.world, other).change(Change::Field(Field::ClearGarrison));
}

/// The capacity decision and its stores are atomic with respect to host
/// callbacks. Map removal and death handling follow it.
pub(super) enum Admission {
    Load { cargo: Option<UnitHandle>, ignore_room: bool },
    Garrison(Option<UnitHandle>),
    Adjust { amount: i32, population: i32 },
}

impl Admission {
    pub(super) fn apply(
        self,
        _h: &mut (impl CuHost + ?Sized),
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> bool {
        #[cfg(not(test))]
        {
            TransferStep::Admit(AdmissionRequest::Ready(self))
                .run(_h.world_owner(), unit, TransferEnd::Plain, sim_world)
                .is_some()
        }
        #[cfg(test)]
        {
            self.update(&mut (_h, unit))
        }
    }
    pub(super) fn update(&self, r: &mut impl AdmissionRecords) -> bool {
        enum Population {
            Increase(i32),
            Set(i32),
        }
        let (amount, mode) = match *self {
            Self::Load { cargo, ignore_room } => {
                let cost = r.cargo(cargo, Query::Class(ClassField::Weight));
                let room = r.read(Query::CargoRoom);
                if (room < cost && !ignore_room) || r.cargo(cargo, Query::HitPoints) <= 0 {
                    return false;
                }
                r.store(Change::Field(Field::CargoRoom(room.wrapping_sub(cost))));
                r.store(Change::Link(Link::AppendCargo, cargo));
                return true;
            }
            Self::Garrison(cargo) => {
                let (cost, value) = r.garrison_weight(cargo);
                (cost, Population::Increase(value))
            }
            Self::Adjust { amount, population } => (amount, Population::Set(population)),
        };
        let count = r.read(Query::GarrisonCount);
        let capacity = r.read(Query::Class(ClassField::GarrisonCapacity));
        if capacity.wrapping_sub(count) < amount {
            return false;
        }
        let count = count.wrapping_add(amount);
        r.store(Change::Field(Field::GarrisonCount(count)));
        let population = match mode {
            Population::Increase(weight) => r.read(Query::GarrisonPopulation).wrapping_add(weight),
            Population::Set(population) => {
                if count < 0 {
                    r.store(Change::Field(Field::GarrisonCount(0)));
                }
                population
            }
        };
        r.store(Change::Field(Field::GarrisonPopulation(population)));
        true
    }
}

pub(super) trait AdmissionRecords {
    fn read(&mut self, query: Query) -> i32;
    fn cargo(&mut self, unit: Option<UnitHandle>, query: Query) -> i32;
    fn garrison_weight(&mut self, cargo: Option<UnitHandle>) -> (i32, i32);
    fn store(&mut self, change: Change);
}

impl AdmissionRecords for super::super::step::UnitStep<'_> {
    fn read(&mut self, query: Query) -> i32 {
        long(query.get(self.world, self.handle))
    }
    fn cargo(&mut self, unit: Option<UnitHandle>, query: Query) -> i32 {
        long(query.get(self.world, unit))
    }
    fn garrison_weight(&mut self, cargo: Option<UnitHandle>) -> (i32, i32) {
        let weight = self.cargo(cargo, Query::Class(ClassField::Weight));
        (weight, weight)
    }
    fn store(&mut self, change: Change) {
        self.change(change);
    }
}

#[cfg(test)]
impl<H: CuHost + ?Sized> AdmissionRecords for (&mut H, Option<UnitHandle>) {
    fn read(&mut self, query: Query) -> i32 {
        let sim_world = &mut crate::World::new();
        long(self.0.read_record(self.1, query, sim_world))
    }
    fn cargo(&mut self, unit: Option<UnitHandle>, query: Query) -> i32 {
        let sim_world = &mut crate::World::new();
        long(self.0.read_peer(self.1, unit, query, sim_world))
    }
    fn garrison_weight(&mut self, cargo: Option<UnitHandle>) -> (i32, i32) {
        let weight = Query::Class(ClassField::Weight);
        (self.cargo(cargo, weight), self.cargo(cargo, weight))
    }
    fn store(&mut self, change: Change) {
        let sim_world = &mut crate::World::new();
        self.0.write_record(self.1, change, sim_world);
    }
}

/// Each kill may change the manifest and replacement lists. Account for
/// that death before choosing the next passenger from the live tail.
pub(in crate::units) enum CargoLoss {
    Garrison(Option<UnitHandle>),
    Passengers { killed: Option<Option<UnitHandle>> },
}

impl CargoLoss {
    pub(super) fn count(
        &self,
        swap: impl FnOnce(DeathSwap) -> Option<i32>,
    ) -> Option<super::super::cu_body::DeathCount> {
        use super::super::cu_body::DeathCount;
        match *self {
            Self::Garrison(dead) => Some(DeathCount::Garrison { dead }),
            Self::Passengers { killed } => {
                let dead = killed?;
                let kind = swap(DeathSwap(Some(dead)))?;
                (kind != 1).then_some(DeathCount::Cargo { dead, special: (5..=8).contains(&kind) })
            }
        }
    }

    pub(in crate::units) fn advance(&self, step: UnitStep<'_>) -> Option<Option<UnitHandle>> {
        use super::super::cu_records::RecordQuery;
        if let Some(count) = self.count(|swap| swap.resolve(step.world, step.handle)) {
            count.apply(step.world, step.handle);
        }
        if matches!(self, Self::Garrison(_)) {
            return None;
        }
        let units = step.world.units();
        let tail = *units.get_by_handle(step.handle)?.complex.cargo.last()?;
        Some(tail.and_then(|id| units.key_of(id)))
    }

    #[cfg(not(test))]
    pub(super) fn finish(self, h: &mut (impl CuHost + ?Sized), unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        super::super::cu_world::UnitRelease::Cargo { loss: self, dying: false }.run_release(h, unit.into(), sim_world);
    }

    #[cfg(test)]
    pub(super) fn finish(
        mut self,
        h: &mut (impl CuHost + ?Sized),
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        loop {
            let next = {
                if let Some(count) = self.count(|swap| h.read_record(unit, swap, sim_world)) {
                    h.record_death(unit, count, sim_world);
                }
                if matches!(self, Self::Garrison(_)) || h.read_record(unit, Query::CargoCount, sim_world) == 0 {
                    return;
                }
                let last = h.read_record(unit, Query::CargoCount, sim_world) - 1;
                Some(h.read_record(unit, LinkedUnit::Cargo(last as u32 as usize), sim_world))
            };
            let Some(cargo) = next else { return };
            h.kill_unit(cargo, sim_world);
            self = Self::Passengers { killed: Some(cargo) };
        }
    }
}

/// `KillCargo()`: every cargo unit killed (from the back) and counted in its player's statistics.
pub fn kill_cargo<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    CargoLoss::Passengers { killed: None }.finish(h, unit, sim_world);
}

/// Replacement searches from the front. Release and immediate unloading
/// search from the back, even when several slots refer to the same passenger.
#[derive(Clone, Copy)]
pub(super) enum CargoIndex {
    First(Option<UnitHandle>),
    Last(Option<UnitHandle>),
}

impl CargoIndex {
    pub(super) fn find(self, count: usize, mut at: impl FnMut(usize) -> Option<UnitHandle>) -> Option<usize> {
        match self {
            Self::First(handle) => (0..count).find(|&i| at(i) == handle),
            Self::Last(handle) => (0..count).rev().find(|&i| at(i) == handle),
        }
    }
}

impl crate::units::cu_records::RecordQuery for CargoIndex {
    type Value = Option<usize>;
    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> Self::Value {
        let units = world.units();
        let slots = &units.get_by_handle(unit)?.complex.cargo;
        self.find(slots.len(), |i| units.key_of(slots[i]?))
    }
    #[cfg(test)]
    fn recorded(
        self,
        _: Option<u64>,
        mut read: impl FnMut(crate::units::cu_records::Trace, u64, i64) -> i64,
    ) -> Self::Value {
        let count = Query::CargoCount.recorded(None, &mut read);
        self.find(count.try_into().ok()?, |i| LinkedUnit::Cargo(i).recorded(None, &mut read))
    }
}
