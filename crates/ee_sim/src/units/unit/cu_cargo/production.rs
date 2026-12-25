//! The queue of a building: research, heroes and what is paid back.

use super::*;

/// A `long` member's value as the original held it.
pub(super) fn long(value: i64) -> i32 {
    value as i32
}

/// A scenario ignores the hero limit. Read both rules from the same world
/// as the producing unit, before counting the player's other heroes.
#[derive(Clone, Copy)]
pub(super) struct HeroLimit;

impl crate::units::cu_records::RecordQuery for HeroLimit {
    type Value = Option<i32>;

    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> Self::Value {
        if super::super::player::Scenario::enabled(world, crate::world::WorldView::header_of(world)) {
            return None;
        }
        Some(
            crate::units::rec::unit_in(world, unit)
                .and_then(|u| world.player(u.rts.player?))
                .map_or(0, |p| p.fields.hero_limit),
        )
    }

    #[cfg(test)]
    fn recorded(
        self,
        peer: Option<u64>,
        mut read: impl FnMut(crate::units::cu_records::Trace, u64, i64) -> i64,
    ) -> Self::Value {
        (read(crate::units::cu_records::Trace::ScenarioGame, 0, 0) == 0)
            .then(|| long(Query::HeroLimit.recorded(peer, read)))
    }
}

/// The unit type in a recorded answer; neither -1 nor 0 names one.
#[cfg(test)]
fn made_class(number: i32) -> Option<ClassId> {
    ClassId::from_record(number).filter(|&class| class != ClassId::default())
}

#[derive(Clone, Copy)]
pub(super) struct HeroClass(pub(super) ClassId);

impl crate::units::cu_records::RecordQuery for HeroClass {
    type Value = bool;
    fn resolve(self, world: &crate::World, _unit: Option<UnitHandle>) -> bool {
        world.class(self.0).is_some_and(|class| class.fields.ai_kind == AiKind::HERO)
    }
    #[cfg(test)]
    fn recorded(
        self,
        peer: Option<u64>,
        mut read: impl FnMut(crate::units::cu_records::Trace, u64, i64) -> i64,
    ) -> bool {
        let class = UnitClassHandle::from_u64(Query::LookupClass(Some(self.0)).recorded(peer, &mut read) as u64);
        class.is_some()
            && Query::SelectedClass(class, ClassField::AiKind).recorded(peer, read) == i64::from(AiKind::HERO.number())
    }
}

/// The affordability check runs first. Read the live node, class and
/// scenario limit together, then count heroes only if required.
#[derive(Clone, Copy)]
pub(super) struct ResearchAdmission(pub(super) TechNodeId);

pub(super) enum Eligibility {
    Disallowed,
    Allowed,
    CheckHeroes(i32),
}

impl crate::units::cu_records::RecordQuery for ResearchAdmission {
    type Value = Eligibility;

    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> Eligibility {
        let node = self.0;
        if !world.tech().fields(node).is_allowed {
            return Eligibility::Disallowed;
        }
        let kind = super::super::tech_cases::node_class(world, Some(node));
        if kind.is_some_and(|kind| HeroClass(kind).resolve(world, unit)) {
            return HeroLimit.resolve(world, unit).map_or(Eligibility::Allowed, Eligibility::CheckHeroes);
        }
        Eligibility::Allowed
    }

    #[cfg(test)]
    fn recorded(
        self,
        peer: Option<u64>,
        mut read: impl FnMut(super::super::cu_records::Trace, u64, i64) -> i64,
    ) -> Eligibility {
        use super::super::cu_records::Trace;
        if read(Trace::NodeAllowed, TechNodeId::tag(self.0), 0) == 0 {
            return Eligibility::Disallowed;
        }
        let kind = long(read(Trace::NodeUnitClass, TechNodeId::tag(self.0), 0));
        if made_class(kind).is_some_and(|kind| HeroClass(kind).recorded(peer, &mut read)) {
            return HeroLimit.recorded(peer, read).map_or(Eligibility::Allowed, Eligibility::CheckHeroes);
        }
        Eligibility::Allowed
    }
}

/// Only a technology with no class and a non-upgrade kind needs to
/// be disabled after payment and announced to the UI.
pub(super) fn finish_paid_research(world: &mut crate::World, node: TechNodeId) -> bool {
    let data = world.tech().node_data(node).map(|d| &d.fields);
    let class = data.and_then(|d| world.class(d.unit_class?));
    if class.is_some() || data.is_some_and(|d| d.kind() == Some(EETechKind::kTechKindRepeatable)) {
        return false;
    }
    world.tech_mut().fields_mut(node).is_allowed = false;
    true
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum HeroSlot {
    Reserve,
    Release,
}

impl HeroSlot {
    pub(super) fn next(self, heroes: i32) -> Option<i32> {
        match self {
            Self::Reserve => Some(heroes.wrapping_add(1)),
            Self::Release => (heroes > 0).then_some(heroes.wrapping_sub(1)),
        }
    }
    fn apply_node(self, step: &mut UnitStep<'_>, node: Option<TechNodeId>) {
        if let Some(made) = super::super::tech_cases::node_class(step.world, node) {
            self.apply_in(step, HeroClass(made));
        }
    }

    #[cfg(test)]
    pub(super) fn apply(
        self,
        h: &mut (impl CuHost + ?Sized),
        unit: Option<UnitHandle>,
        node: Option<TechNodeId>,
        sim_world: &mut crate::World,
    ) {
        let Some(made) = made_class(long(h.node_unit_class(unit, node, sim_world))) else { return };
        if !h.read_record(unit, HeroClass(made), sim_world) {
            return;
        }
        if self == Self::Release && long(h.read_record(unit, Query::HeroesInProduction, sim_world)) <= 0 {
            return;
        }
        if let Some(next) = self.next(long(h.read_record(unit, Query::HeroesInProduction, sim_world))) {
            h.write_record(unit, Change::HeroesInProduction(next), sim_world);
        }
    }
    pub(super) fn apply_in(self, step: &mut UnitStep<'_>, class: HeroClass) {
        use super::super::cu_records::RecordQuery;
        if !class.resolve(step.world, step.handle) {
            return;
        }
        let Some(player) = step.key.and_then(|id| step.world.units().get(id)?.rts.player) else {
            return;
        };
        let Some(owner) = step.world.player_mut(player) else {
            return;
        };
        if let Some(next) = self.next(owner.fields.num_heroes_in_production) {
            owner.fields.num_heroes_in_production = next;
        }
    }
}

/// Cancelling restores every node. JIT restores technologies only and
/// reports a change for the notification after the last refund.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Refund {
    Cancel,
    Jit,
}

impl Refund {
    fn release_in(self, step: &mut UnitStep<'_>, node: Option<TechNodeId>) -> bool {
        let made = super::super::tech_cases::node_class(step.world, node);
        if self == Self::Cancel || made.is_none() {
            step.world.tech_mut().fields_mut(node.expect("live node")).is_allowed = true;
        }
        if let Some(made) = made {
            HeroSlot::Release.apply_in(step, HeroClass(made));
        }
        made.is_none()
    }

    #[cfg(test)]
    fn release(
        self,
        h: &mut (impl CuHost + ?Sized),
        unit: Option<UnitHandle>,
        node: Option<TechNodeId>,
        sim_world: &mut crate::World,
    ) -> bool {
        if self == Self::Cancel {
            h.set_node_allowed(unit, node, true, sim_world);
            HeroSlot::Release.apply(h, unit, node, sim_world);
            return false;
        }
        if made_class(long(h.node_unit_class(unit, node, sim_world))).is_none() {
            h.set_node_allowed(unit, node, true, sim_world);
            return true;
        }
        HeroSlot::Release.apply(h, unit, node, sim_world);
        false
    }
}

/// The last entry must be read again after each refund. When the queue
/// empties, retain its owner instead of acquiring it again to notify the UI.
#[derive(Clone, Copy)]
pub(super) struct QueueTail {
    pub(super) changed: bool,
}

pub(super) enum Tail {
    Technology(TechnologyId),
    Empty(Option<ProductionNotice>),
}

impl crate::units::cu_records::RecordQuery for QueueTail {
    type Value = Tail;
    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> Tail {
        match crate::units::rec::unit_in(world, unit).and_then(|u| u.complex.build_queue.last()) {
            Some(entry) => Tail::Technology(entry.technology),
            None => Tail::Empty((self.changed && !world.shared.shutting_down()).then(ProductionNotice::new)),
        }
    }
    #[cfg(test)]
    fn recorded(
        self,
        peer: Option<u64>,
        mut read: impl FnMut(crate::units::cu_records::Trace, u64, i64) -> i64,
    ) -> Tail {
        if Query::QueueSize.recorded(peer, &mut read) == 0 {
            Tail::Empty(
                (self.changed && read(crate::units::cu_records::Trace::ShuttingDown, 0, 0) == 0)
                    .then(ProductionNotice::new),
            )
        } else {
            Tail::Technology(TechnologyId::new(long(Query::BackTech.recorded(peer, read))))
        }
    }
}

#[derive(Default)]
pub(super) struct Jit {
    pub(super) refunded: bool,
    pub(super) changed: bool,
}

impl Jit {
    /// A refund may change the queue. Pop the live tail only after it
    /// returns, then prepare exactly one more refund on the same borrow.
    pub(super) fn advance(
        &mut self,
        mut step: UnitStep<'_>,
    ) -> std::ops::ControlFlow<Option<ProductionNotice>, Option<TechNodeId>> {
        use super::super::cu_records::RecordQuery;
        use std::ops::ControlFlow;
        if self.refunded {
            Change::Field(Field::PopQueue).apply(step.world, step.handle);
        } else if let Some(current) = step.handle.and_then(|unit| CurrentResearch::read(step.world, unit)) {
            let node = current.node();
            if node.is_some() {
                self.changed |= Refund::Jit.release_in(&mut step, node);
            }
        }
        match (QueueTail { changed: self.changed }).resolve(step.world, step.handle) {
            Tail::Empty(notice) => ControlFlow::Break(notice),
            Tail::Technology(id) => {
                let node = queued_node(step.world, step.handle, id);
                if node.is_some() {
                    self.changed |= Refund::Jit.release_in(&mut step, node);
                }
                self.refunded = true;
                ControlFlow::Continue(node)
            }
        }
    }
}

/// `UpdateJITManufacturing()`: the current research and the whole build queue released and refunded (the queue
/// from the back).
pub fn update_jit<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    #[cfg(not(test))]
    ProductionQueue::Jit(Jit::default()).run(h, unit, sim_world);
    #[cfg(test)]
    let notice = {
        let mut changed = false;
        let node = h.current_node(unit, sim_world);
        if node.is_some() && Refund::Jit.release(h, unit, node, sim_world) {
            changed = true;
        }
        loop {
            let technology = match h.read_record(unit, QueueTail { changed }, sim_world) {
                Tail::Technology(id) => id,
                Tail::Empty(notice) => break notice,
            };
            let node = h.research_node(unit, technology, sim_world);
            if node.is_some() && Refund::Jit.release(h, unit, node, sim_world) {
                changed = true;
            }
            h.refund_technology(unit, node, 1.0, sim_world);
            h.write_record(unit, Change::Field(Field::PopQueue), sim_world);
        }
    };
    #[cfg(test)]
    if let Some(notice) = notice {
        h.post_jit(notice, sim_world);
    }
}

#[cfg(test)]
pub(in crate::units) fn release_queued_hero<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    node: Option<TechNodeId>,
    sim_world: &mut crate::World,
) {
    HeroSlot::Release.apply(h, unit, node, sim_world);
}

impl UnitStep<'_> {
    pub(in crate::units) fn release_current_hero(&mut self) -> Option<CurrentResearch> {
        let current = CurrentResearch::read(self.world, self.handle?)?;
        if current.node().is_some() {
            HeroSlot::Release.apply_node(self, current.node());
        }
        Some(current)
    }

    pub(super) fn cancel_order(&mut self, technology: TechnologyId) -> Option<TechNodeId> {
        let node = queued_node(self.world, self.handle, technology);
        Refund::Cancel.release_in(self, node);
        node
    }

    fn production_orders(&mut self) -> Option<&mut Vec<EeUnitsProductionEntry>> {
        Some(&mut self.world.units_mut().get_mut(self.key?)?.complex.build_queue)
    }

    /// The refund can replace the queue. Remove just this entry before
    /// returning to the host and resolve the next one after the callback.
    pub(super) fn take_order(&mut self) -> Option<TechnologyId> {
        let queue = self.production_orders()?;
        if queue.is_empty() {
            return None;
        }
        Some(queue.remove(0).technology)
    }

    /// Drain the unchanged prefix and its first match. The host must
    /// refund that one match before inspecting the remaining queue.
    pub(super) fn remove_until(
        &mut self,
        technology: TechnologyId,
        keep_next: bool,
        kept: &mut Vec<EeUnitsProductionEntry>,
    ) -> Option<TechnologyId> {
        let queue = self.production_orders()?;
        let count = if keep_next {
            queue
                .iter()
                .position(|entry| super::super::uu_reads::is_same_research(entry.technology, technology))
                .unwrap_or(queue.len())
        } else {
            queue.len()
        };
        kept.extend(queue.drain(..count));
        if queue.is_empty() {
            return None;
        }
        Some(queue.remove(0).technology)
    }

    pub(super) fn restore_orders(&mut self, kept: Vec<EeUnitsProductionEntry>) {
        let Some(queue) = self.production_orders() else { return };
        *queue = kept;
    }

    pub(in crate::units) fn replace_orders(mut self, technology: TechnologyId, new: Option<TechnologyId>) {
        let Some(queue) = self.production_orders() else { return };
        for i in (0..queue.len()).rev() {
            if queue[i].technology == technology {
                match new {
                    Some(new) => queue[i].technology = new,
                    None => {
                        queue.remove(i);
                    }
                }
            }
        }
    }
}

/// The refund is the only callback in a queue pass. Keep the retained
/// prefix out of the queue until every requested refund has returned.
pub(super) enum Cancellation {
    Queued,
    Current,
    Matching { technology: TechnologyId, all: bool, refunded: bool, kept: Vec<EeUnitsProductionEntry> },
}

#[derive(Debug, PartialEq)]
pub(super) enum RefundTarget {
    Queued(Option<TechNodeId>),
    Current(Option<TechNodeId>),
}

pub(super) trait CancellationQueue {
    fn cancel_front(&mut self) -> Option<Option<TechNodeId>>;
    fn cancel_match(
        &mut self,
        technology: TechnologyId,
        search: bool,
        kept: &mut Vec<EeUnitsProductionEntry>,
    ) -> Option<Option<TechNodeId>>;
    fn restore(&mut self, kept: Vec<EeUnitsProductionEntry>);
    fn cancel_current(&mut self, matching: Option<TechnologyId>) -> Option<Option<TechNodeId>>;
}

impl CancellationQueue for UnitStep<'_> {
    fn cancel_front(&mut self) -> Option<Option<TechNodeId>> {
        let technology = self.take_order()?;
        Some(self.cancel_order(technology))
    }

    fn cancel_match(
        &mut self,
        technology: TechnologyId,
        search: bool,
        kept: &mut Vec<EeUnitsProductionEntry>,
    ) -> Option<Option<TechNodeId>> {
        let order = self.remove_until(technology, search, kept)?;
        Some(self.cancel_order(order))
    }

    fn restore(&mut self, kept: Vec<EeUnitsProductionEntry>) {
        self.restore_orders(kept);
    }

    fn cancel_current(&mut self, matching: Option<TechnologyId>) -> Option<Option<TechNodeId>> {
        if matching.is_some() {
            let class = super::super::rec::unit_and_class_in(self.world, self.handle)?.1?;
            if !super::super::cls_dispatch::is_land_building(class.fields.category) {
                return None;
            }
        }
        let current = TechnologyId::from_record(long(Query::Research.get(self.world, self.handle)))?;
        if matching.is_some_and(|tech| !super::super::uu_reads::is_same_research(current, tech)) {
            return None;
        }
        let node =
            self.handle.and_then(|unit| CurrentResearch::read(self.world, unit)).and_then(|current| current.node());
        Refund::Cancel.release_in(self, node);
        Some(node)
    }
}

#[cfg(test)]
impl<H: CuHost + ?Sized> CancellationQueue for (&mut H, Option<UnitHandle>) {
    fn cancel_front(&mut self) -> Option<Option<TechNodeId>> {
        let sim_world = &mut crate::World::new();
        let (h, unit) = self;
        if h.read_record(*unit, Query::QueueSize, sim_world) == 0 {
            return None;
        }
        let tech = TechnologyId::new(long(h.read_record(*unit, Query::Technology(0), sim_world)));
        h.write_record(*unit, Change::Field(Field::RemoveProduction(0)), sim_world);
        let node = h.research_node(*unit, tech, sim_world);
        Refund::Cancel.release(*h, *unit, node, sim_world);
        Some(h.research_node(*unit, tech, sim_world))
    }

    fn cancel_match(
        &mut self,
        technology: TechnologyId,
        search: bool,
        kept: &mut Vec<EeUnitsProductionEntry>,
    ) -> Option<Option<TechNodeId>> {
        let sim_world = &mut crate::World::new();
        let (h, unit) = self;
        while h.read_record(*unit, Query::QueueSize, sim_world) != 0 {
            let front = TechnologyId::new(long(h.read_record(*unit, Query::Technology(0), sim_world)));
            let entry = production_entry(front, h.read_record(*unit, Query::FrontFlag, sim_world));
            h.write_record(*unit, Change::Field(Field::RemoveProduction(0)), sim_world);
            if search && super::super::uu_reads::is_same_research(entry.technology, technology) {
                let node = h.research_node(*unit, entry.technology, sim_world);
                Refund::Cancel.release(*h, *unit, node, sim_world);
                return Some(h.research_node(*unit, entry.technology, sim_world));
            }
            kept.push(entry);
        }
        None
    }

    fn restore(&mut self, kept: Vec<EeUnitsProductionEntry>) {
        let sim_world = &mut crate::World::new();
        self.0.write_record(self.1, Change::Field(Field::ClearQueue), sim_world);
        for entry in kept {
            self.0.write_record(self.1, Change::Field(Field::AppendProduction(entry)), sim_world);
        }
    }

    fn cancel_current(&mut self, matching: Option<TechnologyId>) -> Option<Option<TechNodeId>> {
        let sim_world = &mut crate::World::new();
        let (h, unit) = self;
        if matching.is_some() && !h.is_land_building(*unit, sim_world) {
            return None;
        }
        let current = TechnologyId::from_record(long(h.read_record(*unit, Query::Research, sim_world)))?;
        if matching.is_some_and(|tech| !super::super::uu_reads::is_same_research(current, tech)) {
            return None;
        }
        let node = h.current_node(*unit, sim_world);
        Refund::Cancel.release(*h, *unit, node, sim_world);
        Some(node)
    }
}

impl Cancellation {
    pub(super) fn advance(&mut self, mut queue: impl CancellationQueue) -> Option<RefundTarget> {
        let matching = match self {
            Self::Queued => return queue.cancel_front().map(RefundTarget::Queued),
            Self::Current => None,
            Self::Matching { technology, all, refunded, kept } => {
                if let Some(node) = queue.cancel_match(*technology, !*refunded || *all, kept) {
                    *refunded = true;
                    return Some(RefundTarget::Queued(node));
                }
                if *refunded || !kept.is_empty() {
                    queue.restore(std::mem::take(kept));
                }
                if *refunded && !*all {
                    return None;
                }
                Some(*technology)
            }
        };
        queue.cancel_current(matching).map(RefundTarget::Current)
    }

    #[cfg(not(test))]
    pub(super) fn run(self, h: &mut (impl CuHost + ?Sized), unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        ProductionQueue::Cancel(self).run(h, unit, sim_world);
    }
    #[cfg(test)]
    pub(super) fn run(
        mut self,
        h: &mut (impl CuHost + ?Sized),
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        loop {
            let refund = self.advance((&mut *h, unit));
            match refund {
                None => break,
                Some(RefundTarget::Queued(node)) => h.refund_technology(unit, node, 1.0, sim_world),
                Some(RefundTarget::Current(node)) => {
                    h.refund_technology(unit, node, 1.0, sim_world);
                    h.play_effect(unit, None, sim_world);
                    h.write_record(unit, Change::Field(Field::ProductionTime(0)), sim_world);
                    break;
                }
            }
        }
    }
}

/// Enqueue and cancellation settle the unit's queue, the owning player's
/// ledger and the node's eligibility together. Only post UI and capture
/// after settlement, when observers can inspect the updated queue.
#[cfg(not(test))]
enum ProductionQueue {
    Enqueue { technology: TechnologyId, front: bool, capture: bool },
    Jit(Jit),
    Cancel(Cancellation),
}

#[cfg(not(test))]
enum Outcome {
    Done(Option<ProductionNotice>),
    StopResearch(UnitHandle),
}

#[cfg(not(test))]
struct QueueTrace {
    record: crate::app::capture_record::Record,
    unit: Option<UnitHandle>,
    size: Option<u32>,
}

#[cfg(not(test))]
impl ProductionQueue {
    /// None when it cannot be bought; else what the panels are told, if anything.
    fn buy(mut step: UnitStep<'_>, technology: TechnologyId, front: bool) -> Option<Option<ProductionNotice>> {
        let unit = step.handle;
        use super::super::cu_records::RecordQuery;
        use super::super::player::PlayerQuery;
        use super::super::player_econ::game::{Heroes, Purchase};
        use super::super::player_units::HeroTotal;
        use crate::cp::player_game::AffordQuery;
        let offer = super::super::tech_cases::ResearchOffer(technology).resolve(step.world, unit);
        let query = AffordQuery { node: offer.node, unit_type: offer.kind, count: 1 };
        let purchase = Purchase { query, base: false };
        if offer.player.is_none() || !purchase.read(step.world, offer.player) {
            return None;
        }
        let node = offer.node.expect("live node");
        match ResearchAdmission(node).resolve(step.world, unit) {
            Eligibility::Disallowed => return None,
            Eligibility::CheckHeroes(limit) => {
                let heroes = Heroes(HeroTotal { living: true, orders: true });
                if heroes.read(step.world, offer.player) >= limit {
                    return None;
                }
            }
            Eligibility::Allowed => {}
        }
        let flag = Query::JitManufacturing.get(step.world, unit) != 0;
        let entry = super::super::cu_records::production_entry(technology, i64::from(flag));
        let edit = if front { Field::PrependProduction(entry) } else { Field::AppendProduction(entry) };
        Change::Field(edit).apply(step.world, unit);
        let notice = ProductionNotice::new();
        HeroSlot::Reserve.apply_node(&mut step, offer.node);
        if let Some(player) = offer.player {
            crate::cp::player_game::pay_in(step.world, player, offer.node, offer.kind, 1.);
        }
        Some(finish_paid_research(step.world, node).then_some(notice))
    }

    /// `told`: the technologies that the mods hear of, once the queue and the payments are settled.
    fn settle(
        &mut self,
        step: UnitStep<'_>,
        told: &mut Vec<(SimEvent, TechnologyId)>,
    ) -> (Outcome, Option<QueueTrace>) {
        use std::ops::ControlFlow::{Break, Continue};
        let mut trace = None;
        let unit = step.handle;
        let world = step.world;
        let outcome = loop {
            let step = UnitStep::for_tick(world, unit);
            let refund = match self {
                Self::Enqueue { technology, front, capture } => {
                    if *capture && step.capture {
                        let prefix = super::super::cu_more::research_prefix(
                            step.world.shared.recording.clone(),
                            *technology,
                            *front,
                            |query| query.get(step.world, unit),
                        );
                        trace = Some(prefix);
                    }
                    let bought = Self::buy(step, *technology, *front);
                    if bought.is_some() {
                        told.push((SimEvent::ResearchQueued, *technology));
                    }
                    break Outcome::Done(bought.flatten());
                }
                Self::Jit(jit) => match jit.advance(step) {
                    Continue(node) => RefundTarget::Queued(node),
                    Break(notice) => break Outcome::Done(notice),
                },
                Self::Cancel(cancel) => match cancel.advance(step) {
                    Some(refund) => refund,
                    None => break Outcome::Done(None),
                },
            };
            let (RefundTarget::Queued(node) | RefundTarget::Current(node)) = refund;
            if let (Self::Cancel(Cancellation::Matching { .. }), RefundTarget::Queued(_)) = (&*self, &refund) {
                let id = node.and_then(|n| world.tech().node_data(n)).map(|d| d.fields.id);
                told.extend(id.map(|id| (SimEvent::ResearchCancelled, id)));
            }
            super::super::cu_body::refund_order(world, unit, node, 1.);
            if matches!(refund, RefundTarget::Current(_)) {
                break unit.map_or(Outcome::Done(None), Outcome::StopResearch);
            }
        };
        let trace = trace.map(|record| {
            // Without a refresh or pending output nothing can change the
            // queue between the purchase and its capture.
            let size = (matches!(outcome, Outcome::Done(None)) && !world.has_outputs())
                .then(|| Query::QueueSize.get(world, unit) as u32);
            QueueTrace { record, unit, size }
        });
        (outcome, trace)
    }

    pub(super) fn run(
        mut self,
        h: &mut (impl CuHost + ?Sized),
        source: impl Into<super::super::step::StepUnit>,
        sim_world: &mut crate::World,
    ) {
        let owner = h.world_owner();
        let (producer, told, outcome, trace) = owner.update_in(sim_world, |world| {
            let step = UnitStep::resolve(world, source);
            let (producer, mut told) = (step.handle, Vec::new());
            let (outcome, trace) = self.settle(step, &mut told);
            (producer, told, outcome, trace)
        });
        match outcome {
            Outcome::Done(Some(notice)) => h.post_jit(notice, sim_world),
            Outcome::Done(None) => {}
            Outcome::StopResearch(unit) => {
                super::super::tech_cases::ResearchChange::Cancel.run(owner, unit, sim_world);
            }
        }
        if let Some(QueueTrace { mut record, unit, size }) = trace {
            // A group refresh can reenter queue editing. Read the tail
            // from the original producer handle after that callback.
            record.u32(size.unwrap_or_else(|| h.read_record(unit, Query::QueueSize, sim_world) as u32));
            record.commit();
        }
        for (event, technology) in told {
            sim_world.announce_unit(
                event,
                producer,
                &[ee_data::mod_events::ScriptValue::Whole(technology.raw().into())],
            );
        }
    }
}

#[cfg(not(test))]
pub(in crate::units) fn queue_order(
    h: &mut impl CuHost,
    unit: u32,
    technology: TechnologyId,
    front: bool,
    sim_world: &mut crate::World,
) {
    ProductionQueue::Enqueue { technology, front, capture: true }.run(
        h,
        super::super::step::StepUnit::Live(unit),
        sim_world,
    );
}

pub fn cancel_queued_production<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    Cancellation::Queued.run(h, unit, sim_world);
}

pub fn toggle_jit<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    Cancellation::Current.run(h, unit, sim_world);
}

pub fn remove_research<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    technology: TechnologyId,
    remove_all: i64,
    sim_world: &mut crate::World,
) {
    Cancellation::Matching { technology, all: remove_all as u8 != 0, refunded: false, kept: Vec::new() }
        .run(h, unit, sim_world);
}

impl UnitStep<'_> {
    pub(in crate::units) fn finish_replacement(mut self, technology: TechnologyId, new: Option<TechnologyId>) {
        if let Some(new) = new {
            let node = queued_node(self.world, self.handle, new);
            if node.is_some() {
                HeroSlot::Reserve.apply_node(&mut self, node);
            }
        } else {
            self.change(Change::Field(Field::ProductionTime(0)));
        }
        self.replace_orders(technology, new);
    }
}

/// `ReplaceResearch(technology, new)`: the current research's effect switched (a hero counted), the queued
/// entries of `technology` renamed (or, for no new technology, dropped), from the back.
pub fn replace_research<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    technology: TechnologyId,
    new: Option<TechnologyId>,
    sim_world: &mut crate::World,
) {
    #[cfg(not(test))]
    if let Some(unit) = unit {
        super::super::tech_cases::ResearchChange::Replace { technology, new }.run(h.world_owner(), unit, sim_world);
    }
    #[cfg(test)]
    {
        let current = TechnologyId::from_record(long(h.read_record(unit, Query::Research, sim_world)));
        let replace_current = current == Some(technology);
        if replace_current {
            h.play_effect(unit, new, sim_world);
            if let Some(new) = new {
                let node = h.research_node(unit, new, sim_world);
                if node.is_some() {
                    HeroSlot::Reserve.apply(h, unit, node, sim_world);
                }
            } else {
                h.write_record(unit, Change::Field(Field::ProductionTime(0)), sim_world);
            }
        }
        let size = h.read_record(unit, Query::QueueSize, sim_world);
        if size as u64 == 0 {
            return;
        }
        let mut i = size - 1;
        while i >= 0 {
            if long(h.read_record(unit, Query::Technology(i as usize), sim_world)) == technology.raw() {
                if let Some(new) = new {
                    h.write_record(unit, Change::Field(Field::QueueTechnology(i as usize, new)), sim_world);
                } else {
                    h.write_record(unit, Change::Field(Field::RemoveProduction(i as usize)), sim_world);
                }
            }
            i -= 1;
        }
    }
}

/// `QueueResearchUncaptured(technology, front)`: an affordable, allowed entry (a hero within the limit) queued and
/// paid; a technology (no unit class, not kind 3) is no longer allowed.
pub fn queue_research<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    technology: TechnologyId,
    front: bool,
    sim_world: &mut crate::World,
) {
    #[cfg(not(test))]
    ProductionQueue::Enqueue { technology, front, capture: false }.run(h, unit, sim_world);
    #[cfg(test)]
    {
        let (node, notice) = {
            let node = h.read_record(unit, super::super::tech_cases::ResearchOffer(technology), sim_world).node;
            if !h.can_afford(unit, node, sim_world) {
                return;
            }
            match h.read_record(unit, ResearchAdmission(node.expect("live node")), sim_world) {
                Eligibility::Disallowed => return,
                Eligibility::CheckHeroes(limit) if h.hero_count(unit, sim_world) >= limit => return,
                _ => {}
            }
            let flag = h.read_record(unit, Query::JitManufacturing, sim_world) != 0;
            let entry = crate::units::cu_records::production_entry(technology, i64::from(flag));
            let notice = h.production_edit(
                unit,
                if front { Field::PrependProduction(entry) } else { Field::AppendProduction(entry) },
                sim_world,
            );
            HeroSlot::Reserve.apply(h, unit, node, sim_world);
            h.pay(unit, node, sim_world);
            (node, notice)
        };
        let changed = {
            let made = ClassId::from_record(long(h.node_unit_class(unit, node, sim_world)));
            let no_class = made.is_none() || h.read_record(unit, Query::LookupClass(made), sim_world) == 0;
            if no_class
                && h.record(
                    super::super::cu_records::Trace::NodeKind,
                    unit,
                    TechNodeId::tag(node),
                    0,
                    0,
                    &mut [0.0; 4],
                    sim_world,
                ) != 3
            {
                h.set_node_allowed(unit, node, false, sim_world);
                true
            } else {
                false
            }
        };
        if changed {
            h.post_jit(notice, sim_world);
        }
    }
}
