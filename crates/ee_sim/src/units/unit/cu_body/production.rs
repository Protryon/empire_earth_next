//! The work of a building: its orders, their start and their end.

use super::*;

/// Admission reads no callbacks. Resolve the aircraft capacity and citizen
/// eligibility together before drawing, then reread availability on a hit.
pub(super) struct Product {
    pub(super) scale: f32,
    pub(super) citizen: bool,
}

impl Product {
    pub(super) fn admit(t: super::super::unit_queries::Target<'_>, node: TechNodeId) -> Option<Self> {
        let Some((_, class, scale)) = super::super::tech_cases::ProductStats(node).resolve(t.world, t.handle) else {
            return Some(Self { scale: 1., citizen: false });
        };
        Self::admit_class(t, class, scale)
    }

    pub(super) fn admit_class(
        t: super::super::unit_queries::Target<'_>,
        class: Option<UnitClassHandle>,
        scale: f32,
    ) -> Option<Self> {
        use super::super::rec::ClassRef;
        let world = t.world;
        let unit = t.handle;
        let selected = if class.is_some() {
            Some(ClassRef::Handle(class))
        } else {
            t.unit().and_then(|u| u.unit.unit_class).map(ClassRef::Slot)
        };
        let selected = selected.and_then(|id| id.resolve(world));
        if selected.is_some_and(|aircraft| {
            crate::units::cls_dispatch::is_aircraft(aircraft)
                && aircraft.fields.weight > Query::AtcCargoRoom(class).get(world, unit) as i32
        }) {
            return None;
        }
        Some(Self { scale, citizen: selected.is_some_and(|unit| unit.fields.unit_type == known::unit::CITIZEN) })
    }

    #[cfg(test)]
    pub(super) fn recorded(
        h: &mut (impl CuHost + ?Sized),
        unit: Option<UnitHandle>,
        node: TechNodeId,
        sim_world: &mut crate::World,
    ) -> Option<Self> {
        use super::super::cu_records::Trace;
        let Some((kind, class, scale)) = h.read_record(unit, super::super::tech_cases::ProductStats(node), sim_world)
        else {
            return Some(Self { scale: 1., citizen: false });
        };
        if h.record(Trace::ClassIsAircraft, unit, UnitClassHandle::opt_u64(class), 0, 0, &mut [0.; 4], sim_world) != 0 {
            let weight = h.read_record(unit, Query::SelectedClass(class, ClassField::Weight), sim_world) as i32;
            if weight > h.read_record(unit, Query::AtcCargoRoom(class), sim_world) as i32 {
                return None;
            }
        }
        let selected = UnitClassHandle::from_u64(h.read_record(unit, Query::LookupClass(kind), sim_world) as u64);
        let citizen = h.read_record(unit, Query::SelectedClass(selected, ClassField::UnitType), sim_world)
            == i64::from(known::unit::CITIZEN.raw());
        Some(Self { scale, citizen })
    }
}

/// A random draw may run a trace observer. Resolve both the replacement
/// citizen and its technology in a fresh borrow after that draw.
#[derive(Clone, Copy)]
struct FemaleCitizen;

impl RecordQuery for FemaleCitizen {
    type Value = Option<TechnologyId>;
    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> Self::Value {
        use super::super::player::PlayerQuery;
        let class = world.class(known::unit::FEMALE_CITIZEN)?;
        let technology = class.fields.technology?;
        let node = crate::tech::nodes::PlayerTechnology(technology)
            .query_in(world, super::super::player_units::Roster::OwnerOf(unit))?;
        world.tech_available(node).then_some(technology)
    }
    #[cfg(test)]
    fn recorded(
        self,
        peer: Option<u64>,
        mut read: impl FnMut(super::super::cu_records::Trace, u64, i64) -> i64,
    ) -> Self::Value {
        use super::super::cu_records::Trace;
        let other = Query::LookupClass(Some(known::unit::FEMALE_CITIZEN)).recorded(peer, &mut read) as u64;
        let other = UnitClassHandle::from_u64(other)?;
        let field = Query::SelectedClass(Some(other), ClassField::Technology);
        let technology = field.recorded(peer, &mut read);
        if read(Trace::ResearchNode, 0, technology) == 0 {
            return None;
        }
        let technology = field.recorded(peer, &mut read);
        let available = read(Trace::ResearchNode, 0, technology) as u64;
        if read(Trace::NodeAvailable, available, 0) == 0 {
            return None;
        }
        TechnologyId::from_record(field.recorded(peer, read) as i32)
    }
}

#[cfg(not(test))]
fn producer(world: &crate::World, handle: Option<UnitHandle>) -> (Option<PlayerHandle>, Option<crate::ids::ClassId>) {
    let Some((unit, class)) = super::super::rec::unit_and_class_in(world, handle) else { return (None, None) };
    (unit.rts.player.and_then(|id| world.player_key(id)), class.map(|c| c.fields.unit_type))
}

#[cfg(not(test))]
pub(in crate::units) fn refund_order(
    world: &mut crate::World,
    unit: Option<UnitHandle>,
    node: Option<TechNodeId>,
    fraction: f32,
) {
    let (player, kind) = producer(world, unit);
    super::super::player_econ::game::refund_in(world, player, node, kind, fraction);
}

pub(super) trait ProductionRecords {
    fn read<Q: RecordQuery>(&mut self, query: Q) -> Q::Value;
    fn admit(&mut self, front: &Front) -> Option<Product>;
    fn edit(&mut self, node: TechNodeId, field: Field) -> Option<ProductionNotice>;
    fn refund(&mut self, node: TechNodeId);
    fn remove_started(&mut self);
}

#[cfg(not(test))]
impl ProductionRecords for super::super::step::UnitStep<'_> {
    fn read<Q: RecordQuery>(&mut self, query: Q) -> Q::Value {
        query.resolve(self.world, self.handle)
    }
    fn admit(&mut self, front: &Front) -> Option<Product> {
        let (player, kind) = producer(self.world, self.handle);
        let order = (Some(front.tech), kind, 1);
        if !player
            .is_some_and(|player| super::super::player_kind::can_produce_in(self.world, player, order, false, 2, None))
        {
            return None;
        }
        let target = super::super::unit_queries::UnitQueries { unit: self.handle, class: None }.resolve(self.world);
        Product::admit(target, front.node)
    }
    fn edit(&mut self, node: TechNodeId, field: Field) -> Option<ProductionNotice> {
        self.change(Change::Field(field));
        super::super::tech_cases::node_class(self.world, Some(node)).is_none().then(ProductionNotice::new)
    }
    fn refund(&mut self, node: TechNodeId) {
        refund_order(self.world, self.handle, Some(node), 1.);
    }
    fn remove_started(&mut self) {
        self.change(Change::Field(Field::RemoveProduction(0)));
    }
}

#[cfg(test)]
impl<H: CuHost + ?Sized> ProductionRecords for (&mut H, Option<UnitHandle>, &mut crate::World) {
    fn read<Q: RecordQuery>(&mut self, query: Q) -> Q::Value {
        self.0.read_record(self.1, query, self.2)
    }
    fn admit(&mut self, front: &Front) -> Option<Product> {
        if !self.0.can_produce(self.1, front.tech, self.2) {
            return None;
        }
        Product::recorded(self.0, self.1, front.node, self.2)
    }
    fn edit(&mut self, node: TechNodeId, field: Field) -> Option<ProductionNotice> {
        let notice = self.0.production_edit(self.1, field, self.2);
        (self.0.node_unit_class(self.1, Some(node), self.2) as i32 <= 0).then_some(notice)
    }
    fn refund(&mut self, node: TechNodeId) {
        self.0.refund_technology(self.1, Some(node), 1., self.2);
    }
    fn remove_started(&mut self) {
        self.0.write_record(self.1, Change::Field(Field::RemoveProduction(0)), self.2);
    }
}

pub(super) enum ProductionPhase {
    Start,
    Refund(TechNodeId),
    SetTime(ProductionTime),
    RemoveStarted,
}

pub(super) enum ProductionPause {
    Notice(ProductionNotice, ProductionPhase),
    Play { technology: TechnologyId, time: ProductionTime, citizen: bool },
}

impl ProductionPhase {
    /// An unavailable entry is removed before notifying and refunded afterwards,
    /// including the last entry. Only recheck Built once an available item is found.
    pub(super) fn advance(mut self, records: &mut impl ProductionRecords) -> Option<ProductionPause> {
        loop {
            let front = match self {
                Self::Start => {
                    let front = records.read(ProductionFront::Start)?;
                    if front.available {
                        let product = records.admit(&front)?;
                        return Some(ProductionPause::Play {
                            technology: front.tech,
                            time: ProductionTime { node: front.node, flags: front.flags, scale: product.scale },
                            citizen: product.citizen,
                        });
                    }
                    front
                }
                Self::Refund(node) => {
                    records.refund(node);
                    let next = records.read(ProductionFront::AfterRefund)?;
                    if next.available {
                        self = Self::Start;
                        continue;
                    }
                    next
                }
                Self::SetTime(time) => {
                    let duration = records.read(time);
                    if let Some(notice) = records.edit(time.node, Field::ProductionTime(duration)) {
                        return Some(ProductionPause::Notice(notice, Self::RemoveStarted));
                    }
                    records.remove_started();
                    return None;
                }
                Self::RemoveStarted => {
                    records.remove_started();
                    return None;
                }
            };
            self = Self::Refund(front.node);
            if let Some(notice) = records.edit(front.node, Field::RemoveProduction(0)) {
                return Some(ProductionPause::Notice(notice, self));
            }
        }
    }
}

/// `StartProduction()`: draw the citizen variant when the decision is made.
/// Observers, media and UI notices run outside the borrow and can change the queue.
pub fn start_production<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    let mut phase = ProductionPhase::Start;
    loop {
        #[cfg(not(test))]
        let action = {
            use crate::world::game_hooks::DrawStep;
            let mut phase = Some(phase);
            h.world_owner().draw_phase(
                |world, resumed: Option<((TechnologyId, ProductionTime), f32)>| {
                    let choose = |world: &crate::World, technology, time, draw| {
                        let technology = if draw >= 0.5 {
                            FemaleCitizen.resolve(world, unit).unwrap_or(technology)
                        } else {
                            technology
                        };
                        Some(ProductionPause::Play { technology, time, citizen: false })
                    };
                    if let Some(((technology, time), draw)) = resumed {
                        return DrawStep::Read(choose(world, technology, time, draw));
                    }
                    let mut step = super::super::step::UnitStep::for_tick(world, unit);
                    match phase.take().expect("production phase").advance(&mut step) {
                        Some(ProductionPause::Play { technology, time, citizen: true }) => {
                            match step.world.try_gameplay_draw() {
                                Ok(draw) => DrawStep::Done(choose(step.world, technology, time, draw)),
                                Err(wait) => DrawStep::Wait((technology, time), wait),
                            }
                        }
                        action => DrawStep::Done(action),
                    }
                },
                sim_world,
            )
        };
        #[cfg(test)]
        let action = phase.advance(&mut (&mut *h, unit, &mut *sim_world));
        phase = match action {
            None => return,
            Some(ProductionPause::Notice(notice, next)) => {
                h.post_jit(notice, sim_world);
                next
            }
            Some(ProductionPause::Play { technology, time, citizen }) => {
                #[cfg(not(test))]
                debug_assert!(!citizen, "citizen choice resolved with the draw");
                #[cfg(test)]
                let technology = if citizen {
                    let draw = f32::from_bits(h.record(
                        super::super::cu_records::Trace::Random,
                        unit,
                        0,
                        0,
                        0,
                        &mut [0.; 4],
                        sim_world,
                    ) as u32);
                    if draw >= 0.5 {
                        h.read_record(unit, FemaleCitizen, sim_world).unwrap_or(technology)
                    } else {
                        technology
                    }
                } else {
                    technology
                };
                h.play_effect(unit, Some(technology), sim_world);
                ProductionPhase::SetTime(time)
            }
        };
    }
}

impl super::super::step::UnitStep<'_> {
    /// No callbacks occur while removing a foundation. Follow live
    /// generation keys until the chain ends or a link is stale.
    fn clear_built_parts(self) {
        let mut next = self.key;
        while let Some(key) = next {
            let Some(part) = self.world.units_mut().get_mut(key) else {
                break;
            };
            part.complex.is_built = false;
            next = part.complex.next_part;
        }
    }

    fn pay_part(&mut self) -> Option<crate::ids::UnitId> {
        let record = self.world.units_mut().get_mut(self.key?)?;
        record.complex.is_paid_for = true;
        record.complex.next_part
    }
}

#[derive(Clone, Copy)]
pub(super) enum PartPhase {
    ResolveComplex,
    Clear,
    Inspect,
    Build(Option<PlayerHandle>),
    Notify(Option<PlayerHandle>),
    Completed,
    Pay,
    Finished,
}

#[cfg_attr(test, derive(Debug, PartialEq))]
pub(super) enum PartAction {
    Sight {
        on: bool,
        #[cfg(not(test))]
        source: (super::super::sight_host::PreparedSight, [u32; 2]),
    },
    Notify {
        player: Option<PlayerHandle>,
        #[cfg(not(test))]
        computer: Option<crate::cp::place_game::EeCpPlaceCtx>,
    },
    Publish,
    #[cfg(not(test))]
    Site(super::super::goal_view::SitePhase),
    Done,
}

pub(super) struct Completion {
    pub(super) part: Option<UnitHandle>,
    pub(super) phase: PartPhase,
    pub(super) update_sight: bool,
}

impl Completion {
    /// Sight changes can alter the building. Keep the original player, but
    /// resolve the airport type and controller only after sight is restored.
    pub(super) fn advance(
        &mut self,
        mut step: super::super::step::UnitStep<'_>,
        finish: impl FnOnce(&mut crate::World) -> PartAction,
    ) -> PartAction {
        loop {
            match self.phase {
                PartPhase::ResolveComplex => {
                    let Some(key) = step.key.and_then(|id| step.world.units().get(id)?.unit.complex_unit) else {
                        return PartAction::Done;
                    };
                    step = super::super::step::UnitStep::retained(step.world, key);
                    self.part = step.handle;
                    self.phase = PartPhase::Inspect;
                    continue;
                }
                PartPhase::Clear => {
                    step.clear_built_parts();
                    return PartAction::Done;
                }
                PartPhase::Inspect => {
                    let Some(part) = step.key.and_then(|id| step.world.units().get(id)) else {
                        self.phase = PartPhase::Finished;
                        continue;
                    };
                    if !part.complex.is_built {
                        self.phase = PartPhase::Build(super::super::rec::player_key_in(step.world, part.rts.player));
                        if self.update_sight
                            && part
                                .unit
                                .unit_class
                                .and_then(|id| step.world.class(id))
                                .is_some_and(|c| super::super::cls_dispatch::is_land_building(c.fields.category))
                        {
                            if let Some(action) = Self::sight(&step, false) {
                                return action;
                            }
                        }
                        continue;
                    }
                }
                PartPhase::Build(player) => {
                    step.change(Change::Field(Field::Built(true)));
                    self.phase = PartPhase::Notify(player);
                    if self.update_sight {
                        if let Some(action) = Self::sight(&step, true) {
                            return action;
                        }
                    }
                    continue;
                }
                PartPhase::Notify(player) => {
                    if let Some(player) = player {
                        self.phase = PartPhase::Completed;
                        #[cfg(not(test))]
                        let computer = {
                            let traffic = Query::Class(ClassField::AirTrafficType).get(step.world, self.part);
                            if traffic != 0 {
                                let airport = step.world.units().id_of_handle(self.part);
                                let control = super::super::uc_view::player_atc(step.world, Some(player), traffic);
                                if let Some((control, airport)) = control.zip(airport) {
                                    super::super::atc::add_airport_in(step.world, control, airport);
                                }
                            }
                            crate::cp::player_game::computer_context(step.world, player)
                        };
                        return PartAction::Notify {
                            player: Some(player),
                            #[cfg(not(test))]
                            computer,
                        };
                    }
                    self.phase = PartPhase::Pay;
                    continue;
                }
                PartPhase::Completed => {
                    self.phase = PartPhase::Pay;
                    let kind = super::super::cu_records::unit_type_in(
                        Query::Class(ClassField::UnitType).get(step.world, self.part),
                    );
                    if matches!(kind, Some(known::unit::B_GRANARY_IMPROVED | known::unit::B_GRANARY)) {
                        step.world.request_replant(step.id);
                        return PartAction::Publish;
                    }
                    continue;
                }
                PartPhase::Pay => {}
                PartPhase::Finished => return finish(step.world),
            }
            let Some(next) = step.pay_part() else {
                self.phase = PartPhase::Finished;
                continue;
            };
            let world = step.world;
            step = super::super::step::UnitStep::retained(world, next);
            self.part = step.handle;
            self.phase = PartPhase::Inspect;
        }
    }

    fn sight(step: &super::super::step::UnitStep<'_>, on: bool) -> Option<PartAction> {
        #[cfg(test)]
        if step.world.units().get(step.key?)?.rts.object_kind != super::super::kinds::ObjectKind::ComplexUnit {
            return None;
        }
        Some(PartAction::Sight {
            on,
            #[cfg(not(test))]
            source: super::super::sight_host::PreparedSight::complex(step.world, step.handle, None)?,
        })
    }

    #[cfg(not(test))]
    fn advance_site(
        &mut self,
        world: &mut crate::World,
        site: Option<(Option<PlayerHandle>, Option<UnitHandle>)>,
        phase: super::super::goal_view::SitePhase,
    ) -> PartAction {
        let step = super::super::step::UnitStep::for_tick(world, self.part);
        // The last payment and site inspection share a borrow.
        // A wall callback or queued cue returns to Finished without
        // repaying parts or repeating the class notifications.
        self.advance(step, |world| {
            site.and_then(|site| phase.advance(world, site)).map_or(PartAction::Done, PartAction::Site)
        })
    }

    #[cfg(not(test))]
    pub(super) fn run(
        mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        site: Option<(Option<PlayerHandle>, Option<UnitHandle>)>,
        sim_world: &mut crate::World,
    ) {
        use super::super::goal_view::SitePhase;
        let building = self.part;
        let mut phase = SitePhase::Start;
        loop {
            let action = self.advance_site(sim_world, site, phase);
            match action {
                PartAction::Site(next) => {
                    if matches!(next, SitePhase::AfterWall) {
                        super::super::uu_body::space_energy_wall(
                            &mut super::super::uu_body::game::Game::for_owner(owner),
                            building,
                            false,
                            sim_world,
                        );
                    }
                    phase = next;
                }
                PartAction::Sight { on, source: (prepared, at) } => prepared.run(owner, at, on, sim_world),
                PartAction::Notify { player, computer } => match (computer, self.part) {
                    (Some(ctx), Some(part)) => crate::cp::player_game::unit_completed_in(owner, ctx, part, sim_world),
                    (None, Some(part)) => {
                        if let Some(player) = player {
                            super::super::player_kind::own_unit_completed(owner, player, part, sim_world);
                        }
                    }
                    (_, None) => {}
                },
                PartAction::Publish => owner.flush_outputs_in(sim_world),
                PartAction::Done => return,
            }
        }
    }
}
