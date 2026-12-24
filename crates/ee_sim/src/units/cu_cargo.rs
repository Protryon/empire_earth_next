//! `EEComplexUnit`'s production queue and cargo bodies over its members (the units' lane, round 6; were
//! EEComplexUnit.cpp): `UpdateJITManufacturing`, `CancelQueuedProduction`, `ToggleJITManufacturing`, `RemoveResearch`,
//! `ReplaceResearch`, `QueueResearchUncaptured`, `LoadCargo`, `GarrisonUnit`, `AddGarrison`, `KillCargo`,
//! `ReleaseCargo`, `ReplaceCargo`, `UnloadCargoAt`, `UnloadCargoAtTile`, `UnloadCargoNow`, `OrderRepair`,
//! `AddBuildTarget`, `AddContact`. The placement search uses [`CuCargoHost::find_placement`].

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use super::step::UnitStep;
use super::tech_cases::{queued_node, CurrentResearch};
use crate::ids::ClassId;
use crate::ids::TechnologyId;
use crate::ids::{TechNodeId, UnitClassHandle, UnitHandle};
use crate::tech_tree_ids::EETechKind;
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::{AiKind, Domains, EEUnitCategory};
use crate::units::cu_body::{CuHost, ProductionNotice};
#[cfg(test)]
use crate::units::cu_records::production_entry;
use crate::units::cu_records::{Change, ClassField, DeathSwap, Field, FloatField, Link, LinkedUnit, Query};
use crate::world::unit_fields::EeUnitsProductionEntry;
use ee_data::known;
use ee_data::mod_events::SimEvent;

/// `ee_units_uu_find_placement`'s arguments (the point is the origin: the callers' `thePoint(0, 0, 0)`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub unit: Option<UnitHandle>,
    pub x: u32,
    pub y: u32,
    pub size: i32,
    pub rings: i32,
    pub corners: bool,
    pub include_center: bool,
    pub face_point: bool,
    pub linked: bool,
}

#[cfg(not(test))]
impl Placement {
    pub(super) fn find(
        &self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        matrix: &mut [[f32; 4]; 4],
        sim_world: &crate::World,
    ) -> bool {
        let request = crate::units::uc_produce::FindPlacement {
            point: [0.; 3],
            unit: self.unit,
            class: None,
            x: self.x,
            y: self.y,
            size: self.size,
            rings: self.rings,
            flags: [self.corners, self.include_center, self.face_point, self.linked],
            target: None,
        };
        crate::units::uu_ffi::find_placement_of_in(owner, &request, matrix, sim_world)
    }
}

/// The production and cargo bodies' host: the statements, and the placement search.
pub trait CuCargoHost: CuHost {
    /// `ee_units_uu_find_placement(&origin, p.unit, 0, p.x, p.y, p.size, p.rings, ..., m, 0)`
    fn find_placement(&mut self, p: &Placement, m: &mut [[f32; 4]; 4], sim_world: &crate::World) -> bool;
}

/// A `long` member's value as the original held it.
fn long(value: i64) -> i32 {
    value as i32
}

/// A scenario ignores the hero limit. Read both rules from the same world
/// as the producing unit, before counting the player's other heroes.
#[derive(Clone, Copy)]
struct HeroLimit;

impl crate::units::cu_records::RecordQuery for HeroLimit {
    type Value = Option<i32>;

    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> Self::Value {
        if super::player::Scenario::enabled(world, crate::world::WorldView::header_of(world)) {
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
struct HeroClass(ClassId);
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
struct ResearchAdmission(TechNodeId);

enum Eligibility {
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
        let kind = super::tech_cases::node_class(world, Some(node));
        if kind.is_some_and(|kind| HeroClass(kind).resolve(world, unit)) {
            return HeroLimit.resolve(world, unit).map_or(Eligibility::Allowed, Eligibility::CheckHeroes);
        }
        Eligibility::Allowed
    }

    #[cfg(test)]
    fn recorded(
        self,
        peer: Option<u64>,
        mut read: impl FnMut(super::cu_records::Trace, u64, i64) -> i64,
    ) -> Eligibility {
        use super::cu_records::Trace;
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
fn finish_paid_research(world: &mut crate::World, node: TechNodeId) -> bool {
    let data = world.tech().node_data(node).map(|d| &d.fields);
    let class = data.and_then(|d| world.class(d.unit_class?));
    if class.is_some() || data.is_some_and(|d| d.kind() == Some(EETechKind::kTechKindRepeatable)) {
        return false;
    }
    world.tech_mut().fields_mut(node).is_allowed = false;
    true
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HeroSlot {
    Reserve,
    Release,
}

impl HeroSlot {
    fn next(self, heroes: i32) -> Option<i32> {
        match self {
            Self::Reserve => Some(heroes.wrapping_add(1)),
            Self::Release => (heroes > 0).then_some(heroes.wrapping_sub(1)),
        }
    }
    fn apply_node(self, step: &mut UnitStep<'_>, node: Option<TechNodeId>) {
        if let Some(made) = super::tech_cases::node_class(step.world, node) {
            self.apply_in(step, HeroClass(made));
        }
    }

    #[cfg(test)]
    fn apply(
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
    fn apply_in(self, step: &mut UnitStep<'_>, class: HeroClass) {
        use super::cu_records::RecordQuery;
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
        let made = super::tech_cases::node_class(step.world, node);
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
struct QueueTail {
    changed: bool,
}

enum Tail {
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
struct Jit {
    refunded: bool,
    changed: bool,
}

impl Jit {
    /// A refund may change the queue. Pop the live tail only after it
    /// returns, then prepare exactly one more refund on the same borrow.
    fn advance(
        &mut self,
        mut step: UnitStep<'_>,
    ) -> std::ops::ControlFlow<Option<ProductionNotice>, Option<TechNodeId>> {
        use super::cu_records::RecordQuery;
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
pub(super) fn release_queued_hero<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    node: Option<TechNodeId>,
    sim_world: &mut crate::World,
) {
    HeroSlot::Release.apply(h, unit, node, sim_world);
}

impl UnitStep<'_> {
    pub(super) fn release_current_hero(&mut self) -> Option<CurrentResearch> {
        let current = CurrentResearch::read(self.world, self.handle?)?;
        if current.node().is_some() {
            HeroSlot::Release.apply_node(self, current.node());
        }
        Some(current)
    }

    fn cancel_order(&mut self, technology: TechnologyId) -> Option<TechNodeId> {
        let node = queued_node(self.world, self.handle, technology);
        Refund::Cancel.release_in(self, node);
        node
    }

    fn production_orders(&mut self) -> Option<&mut Vec<EeUnitsProductionEntry>> {
        Some(&mut self.world.units_mut().get_mut(self.key?)?.complex.build_queue)
    }

    /// The refund can replace the queue. Remove just this entry before
    /// returning to the host and resolve the next one after the callback.
    fn take_order(&mut self) -> Option<TechnologyId> {
        let queue = self.production_orders()?;
        if queue.is_empty() {
            return None;
        }
        Some(queue.remove(0).technology)
    }

    /// Drain the unchanged prefix and its first match. The host must
    /// refund that one match before inspecting the remaining queue.
    fn remove_until(
        &mut self,
        technology: TechnologyId,
        keep_next: bool,
        kept: &mut Vec<EeUnitsProductionEntry>,
    ) -> Option<TechnologyId> {
        let queue = self.production_orders()?;
        let count = if keep_next {
            queue
                .iter()
                .position(|entry| super::uu_reads::is_same_research(entry.technology, technology))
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

    fn restore_orders(&mut self, kept: Vec<EeUnitsProductionEntry>) {
        let Some(queue) = self.production_orders() else { return };
        *queue = kept;
    }

    pub(super) fn replace_orders(mut self, technology: TechnologyId, new: Option<TechnologyId>) {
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
enum Cancellation {
    Queued,
    Current,
    Matching { technology: TechnologyId, all: bool, refunded: bool, kept: Vec<EeUnitsProductionEntry> },
}

#[derive(Debug, PartialEq)]
enum RefundTarget {
    Queued(Option<TechNodeId>),
    Current(Option<TechNodeId>),
}

trait CancellationQueue {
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
            let class = super::rec::unit_and_class_in(self.world, self.handle)?.1?;
            if !super::cls_dispatch::is_land_building(class.fields.category) {
                return None;
            }
        }
        let current = TechnologyId::from_record(long(Query::Research.get(self.world, self.handle)))?;
        if matching.is_some_and(|tech| !super::uu_reads::is_same_research(current, tech)) {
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
            if search && super::uu_reads::is_same_research(entry.technology, technology) {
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
        if matching.is_some_and(|tech| !super::uu_reads::is_same_research(current, tech)) {
            return None;
        }
        let node = h.current_node(*unit, sim_world);
        Refund::Cancel.release(*h, *unit, node, sim_world);
        Some(node)
    }
}

impl Cancellation {
    fn advance(&mut self, mut queue: impl CancellationQueue) -> Option<RefundTarget> {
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
    fn run(self, h: &mut (impl CuHost + ?Sized), unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        ProductionQueue::Cancel(self).run(h, unit, sim_world);
    }
    #[cfg(test)]
    fn run(mut self, h: &mut (impl CuHost + ?Sized), unit: Option<UnitHandle>, sim_world: &mut crate::World) {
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
        use super::cu_records::RecordQuery;
        use super::player::PlayerQuery;
        use super::player_econ::game::{Heroes, Purchase};
        use super::player_units::HeroTotal;
        use crate::cp::player_game::AffordQuery;
        let offer = super::tech_cases::ResearchOffer(technology).resolve(step.world, unit);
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
        let entry = super::cu_records::production_entry(technology, i64::from(flag));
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
                        let prefix = super::cu_more::research_prefix(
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
            super::cu_body::refund_order(world, unit, node, 1.);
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

    fn run(
        mut self,
        h: &mut (impl CuHost + ?Sized),
        source: impl Into<super::step::StepUnit>,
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
                super::tech_cases::ResearchChange::Cancel.run(owner, unit, sim_world);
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
pub(super) fn queue_order(
    h: &mut impl CuHost,
    unit: u32,
    technology: TechnologyId,
    front: bool,
    sim_world: &mut crate::World,
) {
    ProductionQueue::Enqueue { technology, front, capture: true }.run(h, super::step::StepUnit::Live(unit), sim_world);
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
    pub(super) fn finish_replacement(mut self, technology: TechnologyId, new: Option<TechnologyId>) {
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
        super::tech_cases::ResearchChange::Replace { technology, new }.run(h.world_owner(), unit, sim_world);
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
            let node = h.read_record(unit, super::tech_cases::ResearchOffer(technology), sim_world).node;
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
                    super::cu_records::Trace::NodeKind,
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

/// Map removal can run selection and effect callbacks. Resolve the current
/// carrier class and the passenger's latest off-map entry only afterwards.
#[derive(Clone, Copy)]
pub(super) enum Stow {
    Load { preserve_population: bool },
    Garrison,
}

impl Stow {
    fn reason(self, carrier: impl FnOnce() -> (bool, Option<ClassId>)) -> Option<i32> {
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
    pub(super) fn apply(self, world: &mut crate::World, unit: Option<UnitHandle>, cargo: Option<UnitHandle>) {
        let reason = self.reason(|| {
            let class = super::rec::unit_and_class_in(world, unit).and_then(|(_, c)| c);
            (
                class.is_some_and(|c| c.fields.is_transport()),
                super::cu_records::unit_type_in(Query::Class(ClassField::UnitType).get(world, unit)),
            )
        });
        if let Some((cargo, reason)) = cargo.zip(reason) {
            super::player_lists::set_reason_in(world, cargo, reason);
        }
        if matches!(self, Self::Load { preserve_population: false }) {
            super::uck_dispatch::adjust_population(world, unit, cargo, false);
        }
    }
    fn finish(
        self,
        h: &mut (impl CuHost + ?Sized),
        unit: Option<UnitHandle>,
        cargo: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        #[cfg(not(test))]
        super::cu_misc::board_passenger(h, unit, cargo, self, sim_world);
        #[cfg(test)]
        {
            use super::cu_records::Trace;
            let info =
                h.record(Trace::OffMapInfo, unit, UnitHandle::opt_u64(cargo), 0, 0, &mut [0.; 4], sim_world) as u64;
            if info == 0 {
                return;
            }
            let reason = self.reason(|| {
                (
                    h.record(Trace::IsTransport, unit, 0, 0, 0, &mut [0.; 4], sim_world) != 0,
                    super::cu_records::unit_type_in(h.read_record(unit, Query::Class(ClassField::UnitType), sim_world)),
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
fn announce_cargo(event: SimEvent, unit: Option<UnitHandle>, cargo: Option<UnitHandle>, sim_world: &mut crate::World) {
    if sim_world.hears(event) {
        let cargo = sim_world.script_unit(cargo);
        sim_world.announce_unit(event, unit, &[cargo]);
    }
}

enum AdmissionRequest {
    Ready(Admission),
    /// Resolve the new base object’s aircraft link during the capacity check.
    Fighter(Option<UnitHandle>),
}

impl AdmissionRequest {
    /// Return the affected unit on success. An adjustment changes only
    /// the carrier. Boarding also prepares the passenger for map removal.
    fn begin(self, mut step: UnitStep<'_>) -> Option<Option<UnitHandle>> {
        let admission = match self {
            Self::Ready(request) => request,
            Self::Fighter(created) => {
                Admission::Load { cargo: super::rec::complex_of(step.world, created), ignore_room: true }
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
        super::cu_misc::prepare_departure(UnitStep::for_tick(step.world, cargo));
        Some(cargo)
    }
}

fn retain_passenger(step: &mut UnitStep<'_>, cargo: Option<UnitHandle>) {
    UnitStep::for_tick(step.world, cargo).retain();
    if LinkedUnit::Container.get(step.world, cargo) != step.handle {
        Change::Link(Link::Container, step.handle).apply(step.world, cargo);
        step.retain();
    }
}

#[cfg(not(test))]
pub(super) fn load_fighter(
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
pub(super) fn take_over_load(step: &mut UnitStep<'_>, other: Option<UnitHandle>) {
    use super::rec;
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
enum Admission {
    Load { cargo: Option<UnitHandle>, ignore_room: bool },
    Garrison(Option<UnitHandle>),
    Adjust { amount: i32, population: i32 },
}

impl Admission {
    fn apply(self, _h: &mut (impl CuHost + ?Sized), unit: Option<UnitHandle>, sim_world: &mut crate::World) -> bool {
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
    fn update(&self, r: &mut impl AdmissionRecords) -> bool {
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

trait AdmissionRecords {
    fn read(&mut self, query: Query) -> i32;
    fn cargo(&mut self, unit: Option<UnitHandle>, query: Query) -> i32;
    fn garrison_weight(&mut self, cargo: Option<UnitHandle>) -> (i32, i32);
    fn store(&mut self, change: Change);
}
impl AdmissionRecords for super::step::UnitStep<'_> {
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
pub(super) enum CargoLoss {
    Garrison(Option<UnitHandle>),
    Passengers { killed: Option<Option<UnitHandle>> },
}

impl CargoLoss {
    fn count(&self, swap: impl FnOnce(DeathSwap) -> Option<i32>) -> Option<super::cu_body::DeathCount> {
        use super::cu_body::DeathCount;
        match *self {
            Self::Garrison(dead) => Some(DeathCount::Garrison { dead }),
            Self::Passengers { killed } => {
                let dead = killed?;
                let kind = swap(DeathSwap(Some(dead)))?;
                (kind != 1).then_some(DeathCount::Cargo { dead, special: (5..=8).contains(&kind) })
            }
        }
    }

    pub(super) fn advance(&self, step: UnitStep<'_>) -> Option<Option<UnitHandle>> {
        use super::cu_records::RecordQuery;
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
    fn finish(self, h: &mut (impl CuHost + ?Sized), unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        super::cu_world::UnitRelease::Cargo { loss: self, dying: false }.run_release(h, unit.into(), sim_world);
    }

    #[cfg(test)]
    fn finish(mut self, h: &mut (impl CuHost + ?Sized), unit: Option<UnitHandle>, sim_world: &mut crate::World) {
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
enum CargoIndex {
    First(Option<UnitHandle>),
    Last(Option<UnitHandle>),
}

impl CargoIndex {
    fn find(self, count: usize, mut at: impl FnMut(usize) -> Option<UnitHandle>) -> Option<usize> {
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

/// A release returns the passenger's population now. An unload already
/// returned it before placement. Capture selection after the list edit and
/// post the notice before either holder can be released.
enum Removal {
    Release,
    Unload(usize),
}

impl Removal {
    fn apply(self, step: &mut UnitStep<'_>, cargo: Option<UnitHandle>) -> Option<bool> {
        use super::cu_records::RecordQuery;
        let index = match self {
            Self::Release => {
                let index = CargoIndex::Last(cargo).resolve(step.world, step.handle)?;
                super::uck_dispatch::adjust_population(step.world, step.handle, cargo, true);
                index
            }
            Self::Unload(index) => index,
        };
        Some(step.change(Change::UnloadCargo { cargo, index }))
    }

    /// A passenger invalidation names only the passenger. Resolve its
    /// current container in the edit that removes its last matching slot.
    fn remove_from(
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
    fn finish(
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
fn prepare_unload(step: &mut UnitStep<'_>, index: usize) -> (Option<UnitHandle>, bool) {
    let cargo = LinkedUnit::Cargo(index).get(step.world, step.handle);
    let alive = long(Query::HitPoints.get(step.world, cargo)) > 0;
    if alive {
        super::uck_dispatch::adjust_population(step.world, step.handle, cargo, true);
    }
    (cargo, alive)
}

/// Each phase completes under the transport borrow until a destructor
/// needs to run. It sees the old link and room before the replacement.
pub(super) enum CargoTransfer {
    Replace { old: Option<UnitHandle>, new: Option<UnitHandle> },
    Relink { old: Option<UnitHandle>, new: Option<UnitHandle> },
}

/// A replacement keeps its original carrier across passenger and container
/// destructors. The old passenger's live container is read after its release.
pub(super) struct PassengerReplacement {
    carrier: Option<UnitHandle>,
    phase: TransferStep,
}

impl PassengerReplacement {
    pub(super) fn new(carrier: Option<UnitHandle>, transfer: CargoTransfer) -> Self {
        Self { carrier, phase: TransferStep::Begin(transfer) }
    }

    pub(super) fn advance(self, world: &mut crate::World) -> Option<(Self, super::cu_records::FinalRelease)> {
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
enum TransferEnd<'a> {
    Plain,
    CheckPart(Option<UnitHandle>),
    Land { yaw: f32, orders: &'a mut super::ucb_release::ReleaseOrders },
}

enum TransferStep {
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

enum TransferCallback {
    Place { cargo: Option<UnitHandle>, location: [[f32; 4]; 4], lift: Option<f32> },
    Release(super::cu_records::FinalRelease),
    Panel(crate::world::ui_posts::IconRefresh),
    Idle(Option<UnitHandle>),
}

#[derive(Clone, Copy)]
struct Landing {
    cargo: Option<UnitHandle>,
    index: usize,
}

enum UnloadPhase {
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
        use super::cu_records::RecordQuery;
        if !Domains::from_bits(Query::Class(ClassField::Domains).get(step.world, self.cargo) as u8).has(Domains::AIR) {
            return None;
        }
        if let Some(key) = step.world.units().id_of_handle(self.cargo) {
            super::uu_cloak::assign_planet(step.world, key);
        }
        let air_base = super::rec::unit_and_class_in(step.world, step.handle)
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
                    && super::cu_records::unit_type_in(read(Query::Class(ClassField::UnitType)))
                        != Some(known::unit::SP15_SPACE_FIGHTER)))
    }
}

struct Swap {
    index: usize,
    room: i32,
    new: Option<UnitHandle>,
}

impl CargoTransfer {
    #[cfg(not(test))]
    pub(super) fn run(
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

    fn prepare(self, step: &mut UnitStep<'_>) -> TransferStep {
        use super::cu_records::RecordQuery;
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
    fn run(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        end: TransferEnd<'_>,
        sim_world: &mut crate::World,
    ) -> Option<Option<UnitHandle>> {
        Transfer::Single(self).run(owner, unit, end, sim_world)
    }

    fn advance(
        mut self,
        mut step: UnitStep<'_>,
        end: &mut TransferEnd<'_>,
    ) -> std::ops::ControlFlow<Option<Option<UnitHandle>>, (Self, TransferCallback)> {
        use super::cu_records::FinalRelease;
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
                        unit.and_then(|unit| super::player_units::selected_panel_in(step.world, unit, None))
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
                        **orders = super::ucb_release::ReleaseOrders::landed(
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

pub(super) fn release_passenger<H: CuHost + ?Sized>(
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
pub(super) fn unload_by_id(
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
pub(super) fn release_from_building(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    id: u32,
    location: &[[f32; 4]; 4],
    yaw: f32,
    sim_world: &mut crate::World,
) -> (Option<UnitHandle>, super::ucb_release::ReleaseOrders) {
    let mut orders = super::ucb_release::ReleaseOrders::Return;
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
                    && super::cu_records::unit_type_in(h.read_peer(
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
fn identity() -> [[f32; 4]; 4] {
    let mut m = [[0.0; 4]; 4];
    for (i, row) in m.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    m
}

pub(super) fn transport_handle(cls: &crate::world::UnitClass) -> Option<UnitClassHandle> {
    let kinds = crate::units::kinds::class_kinds_of(cls.fields.category);
    if kinds.is(crate::units::kinds::ClassKinds::TRANSPORT) {
        Some(cls.as_handle())
    } else {
        None
    }
}

/// Resolve the carrier class and cargo link from the same generation
/// as the selected passenger. Record the room check before testing life.
#[derive(Debug, PartialEq, Eq)]
pub struct RoomCheck {
    pub(super) class: Option<UnitClassHandle>,
    pub(super) complex: Option<UnitHandle>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Passenger {
    index: i64,
    cargo: Option<UnitHandle>,
    check: Option<RoomCheck>,
}

impl Passenger {
    pub(crate) fn aboard(world: &crate::World, carrier: Option<UnitHandle>, cargo: Option<UnitHandle>) -> Option<Self> {
        use super::cu_records::RecordQuery;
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
enum UnloadSlot {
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
struct UnloadStart;
impl super::cu_records::RecordQuery for UnloadStart {
    type Value = bool;
    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> bool {
        super::rec::unit_and_class_in(world, unit)
            .and_then(|(_, c)| c)
            .is_some_and(|c| c.fields.is_transport() && transport_handle(c).is_some())
    }
    #[cfg(test)]
    fn recorded(self, _: Option<u64>, mut read: impl FnMut(super::cu_records::Trace, u64, i64) -> i64) -> bool {
        use super::cu_records::Trace;
        read(Trace::IsTransport, 0, 0) != 0 && read(Trace::TransportClass, 0, 0) != 0
    }
}

/// Placement callbacks may have changed both the manifest and class.
/// Only a carrier that began as a transport uses a class-specific message.
#[derive(Clone, Copy)]
pub(super) struct UnloadFailure {
    pub(super) transport: bool,
}
impl super::cu_records::RecordQuery for UnloadFailure {
    type Value = Option<i32>;
    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> Self::Value {
        let (carrier, class) = super::rec::unit_and_class_in(world, unit)?;
        if carrier.complex.cargo.is_empty() {
            return None;
        }
        if !self.transport {
            return Some(-1);
        }
        Some(
            class
                .filter(|c| transport_handle(c).is_some())
                .map_or(0, |c| super::cls_dispatch::unload_message(c.fields.category)),
        )
    }
    #[cfg(test)]
    fn recorded(self, _: Option<u64>, mut read: impl FnMut(super::cu_records::Trace, u64, i64) -> i64) -> Self::Value {
        if Query::CargoCount.recorded(None, &mut read) == 0 {
            return None;
        }
        Some(if self.transport { read(super::cu_records::Trace::UnloadFailedText, 0, 0) as i32 } else { -1 })
    }
}

/// Recheck life after the room callback. A live passenger's search parameters
/// all come from the same carrier generation before the placement callback.
#[derive(Clone, Copy)]
struct UnloadSearch {
    cargo: Option<UnitHandle>,
    transport: bool,
    at: Option<(i64, i64, bool)>,
}

impl UnloadSearch {
    fn placement(self, range: f32, linked: bool, mut read: impl FnMut(Query) -> i64) -> Placement {
        let (x, y, size, corners) = match self.at {
            Some((x, y, corners)) => (x, y, 1, corners),
            None => (
                read(Query::TileX),
                read(Query::TileY),
                read(Query::Class(ClassField::TileSize)) as i32,
                read(Query::InUnitSet(99)) != 0,
            ),
        };
        Placement {
            unit: self.cargo,
            x: x as u32,
            y: y as u32,
            size,
            rings: ee_base::math::um::lrintf(range),
            corners,
            include_center: true,
            face_point: false,
            linked,
        }
    }
}
impl super::cu_records::RecordQuery for UnloadSearch {
    type Value = Option<Placement>;
    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> Self::Value {
        if long(Query::HitPoints.get(world, self.cargo)) <= 0 {
            return None;
        }
        let class = super::rec::unit_and_class_in(world, unit).and_then(|(_, c)| c);
        let range = if self.transport {
            class.map_or(0., |c| c.fields.unload_range)
        } else {
            FloatField::Range.resolve(world, unit)
        };
        let linked = self.at.is_none() && self.transport && class.is_some_and(|c| c.fields.domains.has(Domains::SEA));
        Some(self.placement(range, linked, |q| q.get(world, unit)))
    }
    #[cfg(test)]
    fn recorded(self, _: Option<u64>, mut read: impl FnMut(super::cu_records::Trace, u64, i64) -> i64) -> Self::Value {
        use super::cu_records::Trace;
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
struct UnloadWalk {
    index: Option<i64>,
    arrival: Option<Option<UnitHandle>>,
}

enum UnloadAction {
    #[cfg(not(test))]
    Arrival(super::uu_cases::Attachment),
    #[cfg(test)]
    Arrival(Option<UnitHandle>),
    Passenger(Passenger),
    Done,
}

impl super::cu_records::RecordQuery for UnloadWalk {
    type Value = UnloadAction;
    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> Self::Value {
        if let Some(cargo) = self.arrival {
            if Query::Class(ClassField::UnloadsAnywhere).get(world, unit) != 0 {
                #[cfg(not(test))]
                let cargo = super::uu_cases::Attachment::capture(world, cargo);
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
    fn recorded(self, _: Option<u64>, mut read: impl FnMut(super::cu_records::Trace, u64, i64) -> i64) -> Self::Value {
        if let Some(cargo) = self.arrival {
            if super::cu_records::unit_type_in(Query::Class(ClassField::UnitType).recorded(None, &mut read))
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
enum Manifest {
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
    fn next(&mut self, world: &crate::World, unit: Option<UnitHandle>) -> UnloadAction {
        use super::cu_records::RecordQuery;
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
    fn failure(&self, world: &mut crate::World, unit: Option<UnitHandle>) -> Option<super::player_events::EventBatch> {
        use super::{
            cu_records::RecordQuery,
            player_events::{EventBatch, UnitAlert},
        };
        match *self {
            Self::Tile { transport: Some(transport), .. } => {
                let text = UnloadFailure { transport }.resolve(world, unit)?;
                unit.map(|unit| EventBatch::unit(world, unit, UnitAlert::Text(text)))
            }
            Self::NoPower([x, y]) => {
                let player = world.player_key(super::rec::unit_in(world, unit)?.rts.player?)?;
                Some(EventBatch::message(player, (x, y), 0x274e))
            }
            _ => None,
        }
    }

    /// Remember a teleporter arrival only for the tile walk. The initial
    /// matrix is a value so aircraft altitude changes cannot leak to the next search.
    fn placed(&mut self, cargo: Option<UnitHandle>, index: usize, location: [[f32; 4]; 4]) -> TransferStep {
        if let Self::Tile { walk, .. } = self {
            walk.arrival = Some(cargo);
        }
        TransferStep::StartUnload { index, location }
    }

    #[cfg(not(test))]
    fn run(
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
enum Transfer {
    Single(TransferStep),
    Manifest(Manifest),
}

#[cfg(not(test))]
struct CargoPass {
    manifest: Option<Manifest>,
    phase: Option<TransferStep>,
    events: Option<super::player_events::EventBatch>,
}

#[cfg(not(test))]
enum Callback {
    Transfer(TransferCallback),
    Search { placement: Placement, cargo: Option<UnitHandle>, index: usize },
    Arrival(super::uu_cases::Attachment),
    Event(super::player_events::EventBoundary),
    Publish,
}

#[cfg(not(test))]
impl CargoPass {
    fn advance(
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
    fn run(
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
                    if placement.find(owner, &mut matrix, sim_world) {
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
    fn deliver(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        match self {
            Self::Place { cargo, mut location, lift } => {
                if let Some(height) = lift {
                    location[2][3] += height;
                }
                super::u12a_small::game::set_transformation_of(owner, cargo, &location, true, sim_world);
            }
            Self::Release(last) => last.finish(owner, sim_world),
            Self::Panel(panel) => panel.deliver(sim_world),
            Self::Idle(cargo) => {
                super::cu_body::CommandChange::Start { unit: cargo, action: EEUnitActionID::kActionIdle }
                    .run(owner, sim_world);
                super::uck_kinds::game::current_action(owner, cargo, false, sim_world);
            }
        }
    }
}

#[cfg(not(test))]
pub(super) fn unload_stored(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    Manifest::Stored { first: None }.run(owner, unit, sim_world).unwrap_or(None)
}

#[cfg(not(test))]
pub(super) fn evacuate(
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
pub(super) fn no_power(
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
                    super::cu_records::Trace::TeleportInEffect,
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
    placement: Option<Placement>,
}

impl ImmediateUnload {
    #[cfg(not(test))]
    pub(crate) fn prepare(world: &mut crate::World, unit: Option<UnitHandle>, passenger: Passenger) -> Option<Self> {
        use super::cu_records::RecordQuery;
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
        use super::cu_records::RecordQuery;
        let Passenger { cargo, index, check } = passenger;
        if let Some(check) = check {
            if !transport || !super::ucn_noted::has_room_in(world, check.class, unit, check.complex) {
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
fn unload_cargo_now<H: CuCargoHost + ?Sized>(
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

#[derive(Clone, Copy)]
struct BuildTarget;
impl crate::units::cu_records::RecordQuery for BuildTarget {
    type Value = Option<Option<UnitHandle>>;
    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> Self::Value {
        let id = crate::units::rec::unit_in(world, unit)?.complex.goal_state?;
        let goal = world.goals().get(id)?;
        if goal.kind != crate::unit_ids::EEUnitGoalKind::kGoalBuildRepair {
            return None;
        }
        Some(match &goal.state {
            crate::world::GoalKind::Build(b) => b.target(),
            _ => None,
        })
    }
    #[cfg(test)]
    fn recorded(
        self,
        _: Option<u64>,
        mut read: impl FnMut(crate::units::cu_records::Trace, u64, i64) -> i64,
    ) -> Self::Value {
        use crate::units::cu_records::Trace;
        (read(Trace::GoalIsBuild, 0, 0) != 0).then(|| UnitHandle::from_u64(read(Trace::BuildGoalTarget, 0, 0) as u64))
    }
}

/// Retain a new queue entry before storing the link. A repair moves an
/// existing entry without taking another holder.
trait BuildQueue {
    fn query<Q: crate::units::cu_records::RecordQuery>(&mut self, query: Q) -> Q::Value;
    fn hold(&mut self, target: Option<UnitHandle>);
    fn edit(&mut self, change: Change);

    fn save_current(&mut self) {
        if let Some(current) = self.query(BuildTarget) {
            self.hold(current);
            self.edit(Change::Link(Link::PrependTarget, current));
        }
    }

    fn prioritize(&mut self, target: Option<UnitHandle>) {
        let at = self.query(Query::BuildQueueIndex(target));
        if at < 0 {
            self.hold(target);
        } else {
            self.edit(Change::Field(Field::RemoveTarget(at as usize)));
        }
        self.edit(Change::Link(Link::PrependTarget, target));
        self.edit(Change::Field(Field::ClearShiftQueued));
    }

    fn append(&mut self, target: Option<UnitHandle>) {
        if self.query(Query::BuildQueueIndex(target)) < 0 {
            self.hold(target);
            self.edit(Change::Link(Link::AppendTarget, target));
        }
    }
}

impl BuildQueue for UnitStep<'_> {
    fn query<Q: crate::units::cu_records::RecordQuery>(&mut self, query: Q) -> Q::Value {
        query.resolve(self.world, self.handle)
    }
    fn hold(&mut self, target: Option<UnitHandle>) {
        UnitStep::for_tick(self.world, target).retain();
    }
    fn edit(&mut self, change: Change) {
        self.change(change);
    }
}

#[cfg(test)]
impl<H: CuHost + ?Sized> BuildQueue for (&mut H, Option<UnitHandle>) {
    fn query<Q: crate::units::cu_records::RecordQuery>(&mut self, query: Q) -> Q::Value {
        let sim_world = &mut crate::World::new();
        self.0.read_record(self.1, query, sim_world)
    }
    fn hold(&mut self, target: Option<UnitHandle>) {
        let sim_world = &mut crate::World::new();
        self.0.reference_other(self.1, target, sim_world);
    }
    fn edit(&mut self, change: Change) {
        let sim_world = &mut crate::World::new();
        self.0.write_record(self.1, change, sim_world);
    }
}

/// Group orders follow the selected part to its worker. Farm assignments
/// and direct calls already name the worker. Resolve both IDs in the same
/// edit that retains the target or saves the interrupted repair.
#[derive(Clone, Copy)]
pub(super) enum BuildOrder {
    Direct { unit: Option<UnitHandle>, target: Option<UnitHandle> },
    Live { unit: u32, target: u32 },
    Linked { part: u32, target: u32 },
}

enum BuildAction {
    Append,
    Repair,
    AfterDelivery,
    Prioritize,
}

struct Repair {
    worker: Option<UnitHandle>,
    target: Option<UnitHandle>,
    finished: Option<(super::goals::QueuePass, Option<super::goals::Callback>)>,
}

impl BuildOrder {
    fn source(self) -> super::step::StepUnit {
        use super::step::StepUnit;
        match self {
            Self::Direct { unit, .. } => StepUnit::Handle(unit),
            Self::Live { unit, .. } => StepUnit::Live(unit),
            Self::Linked { part, .. } => StepUnit::Live(part),
        }
    }

    fn prepare(self, step: UnitStep<'_>, action: BuildAction) -> Option<Repair> {
        let part = step.handle;
        let worker =
            if matches!(self, Self::Linked { .. }) { super::rec::complex_of(step.world, Some(part?)) } else { part };
        let target = match self {
            Self::Direct { target, .. } => target,
            Self::Live { target, .. } | Self::Linked { target, .. } => {
                super::ffi::UnitLookup::Live.resolve_in(step.world, target)
            }
        };
        let mut queue = UnitStep::for_tick(step.world, worker);
        match action {
            BuildAction::Append => {
                queue.append(target);
                if matches!(self, Self::Linked { .. }) {
                    super::eu_more::record::UnitEdit::QueueShiftBuild.apply_in(queue.world, part);
                }
                None
            }
            BuildAction::Repair | BuildAction::AfterDelivery => {
                if matches!(action, BuildAction::Repair) {
                    queue.save_current();
                    // Pending outputs can change the queue before DropFinishedGoals.
                    if queue.world.has_outputs() {
                        return Some(Repair { worker, target, finished: None });
                    }
                }
                let finished = super::goals::QueuePass::begin_finished(queue.world, worker);
                Some(Repair { worker, target, finished: Some(finished) })
            }
            BuildAction::Prioritize => {
                queue.prioritize(target);
                None
            }
        }
    }

    fn issue(self, world: &mut crate::World, action: BuildAction) -> Option<Repair> {
        self.prepare(UnitStep::resolve(world, self.source()), action)
    }

    #[cfg(not(test))]
    pub(super) fn append(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        self.run(&mut super::cu_body::game::Game::for_owner(owner), BuildAction::Append, sim_world);
    }

    #[cfg(not(test))]
    pub(super) fn repair(self, h: &mut (impl CuHost + ?Sized), sim_world: &mut crate::World) {
        self.run(h, BuildAction::Repair, sim_world);
    }

    #[cfg(not(test))]
    fn run(mut self, h: &mut (impl CuHost + ?Sized), mut action: BuildAction, sim_world: &mut crate::World) {
        while let Some(Repair { worker, target, finished }) =
            h.world_owner().update_in(sim_world, |world| self.issue(world, action))
        {
            // Callbacks can replace either saved ID. Keep the resolved
            // handles, but re-read queue contents after each interruption.
            self = Self::Direct { unit: worker, target };
            let Some((pass, callback)) = finished else {
                action = BuildAction::AfterDelivery;
                continue;
            };
            pass.resume(h.world_owner(), worker, callback, sim_world);
            interrupt_worker(h, worker, sim_world);
            action = BuildAction::Prioritize;
        }
    }
}

/// `OrderRepair(target)`: save the current target before interrupting its goal.
/// The callbacks may change the queue, so resolve the target's index afterwards.
pub fn order_repair<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    #[cfg(test)]
    {
        (&mut *h, unit).save_current();
        h.drop_finished_goals(unit, sim_world);
        interrupt_worker(h, unit, sim_world);
        (h, unit).prioritize(target);
    }
    #[cfg(not(test))]
    BuildOrder::Direct { unit, target }.repair(h, sim_world);
}
fn interrupt_worker<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    h.clear_goals(unit, sim_world);
    h.start_action(unit, EEUnitActionID::kActionIdle, sim_world);
    h.action_changed(unit, sim_world);
}

/// `AddBuildTarget(target)`: append unless already queued.
pub fn add_build_target<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    #[cfg(test)]
    (h, unit).append(target);
    #[cfg(not(test))]
    BuildOrder::Direct { unit, target }.run(h, BuildAction::Append, sim_world);
}

/// `AddContact(other)`: `other` added to the contacts unless there.
pub(super) fn add_contact_in(world: &mut crate::World, unit: Option<UnitHandle>, other: Option<UnitHandle>) {
    let Some(peer) = other else { return };
    if Query::ContactMissing(other).get(world, unit) != 0 {
        super::step::UnitStep::for_tick(world, other).retain();
        Change::Field(Field::AddContact(peer)).apply(world, unit);
    }
}

#[cfg(test)]
pub fn add_contact<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    other: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    let Some(peer) = other else { return };
    if h.read_record(unit, Query::ContactMissing(other), sim_world) != 0 {
        h.reference_other(unit, other, sim_world);
        h.write_record(unit, Change::Field(Field::AddContact(peer)), sim_world);
    }
}

#[cfg(test)]
#[path = "cu_cargo_tests.rs"]
mod tests;
