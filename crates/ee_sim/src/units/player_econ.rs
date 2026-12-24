//! The player's economy and improvement decisions as `EEPlayer`'s members call them, each with its TEST ONLY PLEC
//! record (the world lane, round 2: were EEPlayer.cpp's members over `EEPlayerEconScope`): the outermost decision on
//! the thread that runs the players' ticks (the PLST capture's) records its kind, the
//! player's id, its arguments, its result, its reason text's length (-1 without one), then the player's resources
//! and population after it. A decision another one calls (`CanAffordScaled` inside `CanAffordRepair`) is not
//! recorded. The decisions are player.rs's and player_units.rs's.

#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64

#[cfg(test)]
use crate::game_ids::EEImprovementKind;
use crate::ids::{ClassId, PlayerHandle, TechNodeId};
use crate::tech::pricing::producer_number;
#[cfg(test)]
use crate::units::player::ImprovementOrder;
use std::thread::{self, ThreadId};

use crate::units::player::{Player, PlayerHost, PlayerQuery, Rejection};

use ee_base::ustring::ByteText;

/// The base limit is independent of the computer player's difficulty cap.
/// Apply both bonuses with the same wrapping arithmetic as the saved fields.
pub(crate) fn base_population_limit(world: &crate::World, player: &crate::world::Player) -> i32 {
    let limit = population_settings(world).map_or(0, |(_, limit)| limit);
    with_population_bonuses(player, limit)
}

/// The roster bound and its per-player share come from the same match.
/// Installed slots may have gaps, so use the arena bound rather than its length.
pub(super) fn population_settings(world: &crate::World) -> Option<(usize, i32)> {
    if let Some(view) = crate::world::WorldView::from_world(world) {
        return Some((view.num_players() as usize, view.player_population_limit() as i32));
    }
    Some((crate::ids::PlayerId::MAX_SLOTS, world.population_rules?.player_limit))
}

fn with_population_bonuses(player: &crate::world::Player, limit: i32) -> i32 {
    let fields = &player.fields;
    let bonus = fields.population_limit_bonus.wrapping_add(fields.share_bonus);
    bonus.wrapping_add(limit)
}

/// Session inputs otherwise read from the running match's headers.
/// The base is the per-player limit before civilization and team bonuses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PopulationRules {
    pub player_limit: i32,
    pub deathmatch: bool,
    pub lobby_difficulty: u32,
    pub wonders_to_win: u32,
}

impl PopulationRules {
    pub fn limit_for(self, player: &crate::world::Player) -> i32 {
        with_population_bonuses(player, self.player_limit)
    }
}

#[test]
fn base_population_uses_the_published_limit_and_both_bonuses() {
    use crate::world::WorldView;
    let mut world = crate::World::new();
    let mut p = crate::world::Player::new();
    p.fields.share_bonus = 3;
    p.fields.population_limit_bonus = 4;
    assert_eq!(base_population_limit(&world, &p), 7);
    world.population_rules =
        Some(PopulationRules { player_limit: 50, deathmatch: false, lobby_difficulty: 2, wonders_to_win: 1 });
    assert_eq!(base_population_limit(&world, &p), 57);
    let mut header = crate::world::view_tests::FakeWorld::default();
    header.rts.player_population_limit = 123;
    crate::world::game_hooks::GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
    assert_eq!(base_population_limit(&world, &p), 130);
    p.fields.population_limit_bonus = i32::MAX;
    assert_eq!(base_population_limit(&world, &p), i32::MAX.wrapping_add(126));
}

/// Stable PLEC trace identifiers. They never select the operation to run.
#[derive(Clone, Copy)]
enum Trace {
    #[cfg(not(test))]
    Produce = 1,
    Afford = 2,
    Pay = 6,
    #[cfg(test)]
    PayImprovement = 7,
    Refund = 8,
    Buy = 10,
    Improve = 11,
    Maxed = 12,
    Level = 13,
    CountQueued = 14,
    Advance = 15,
    #[cfg(not(test))]
    Queue = 16,
    #[cfg(not(test))]
    Remove = 17,
    Repair = 18,
    Population = 19,
    Heroes = 21,
    Apply = 22,
}

/// Scope shared by all player hosts writing one recording. A virtual call can
/// re-enter through a new host, including before the first tick is captured.
#[derive(Debug, Default)]
pub(crate) struct EconCapture {
    tick_thread: Option<ThreadId>,
    open: bool,
}

impl EconCapture {
    pub(crate) fn note_tick(&mut self) {
        self.tick_thread = Some(thread::current().id());
    }

    fn on_tick_thread(&self) -> bool {
        self.tick_thread == Some(thread::current().id())
    }

    fn enter(&mut self) -> bool {
        !std::mem::replace(&mut self.open, true)
    }

    fn leave(&mut self) {
        self.open = false;
    }
}

/// Resolve the controller and recording from the same player allocation.
/// Unlike the final balances, these are available before slot installation.
struct DecisionContext;

#[derive(Default)]
struct Participant {
    computer: bool,
    recording: Option<std::sync::Arc<crate::app::capture::Recording>>,
}

impl PlayerQuery for DecisionContext {
    type Output = Participant;
    fn read(self, world: &crate::World, player: Option<crate::ids::PlayerHandle>) -> Participant {
        crate::units::player::with_player_in(world, player, |pl| Participant {
            computer: pl.is_computer(),
            recording: pl.recording().filter(|owner| owner.active()).cloned(),
        })
        .unwrap_or_default()
    }
}

pub struct Balance {
    player: i32,
    caps: [i32; 5],
    population: i32,
    /// the technology's number, -1 for a node without data
    technology: Option<i32>,
}

/// The number of the node's technology as the records have it: -1 without data.
pub(super) fn technology_id(world: &crate::World, node: Option<TechNodeId>) -> i32 {
    node.and_then(|id| world.tech().node_data(id)).map_or(-1, |data| data.fields.id.raw())
}

/// Payments and refunds record the technology *after* settlement. Its ID
/// comes from the same snapshot as the installed player's final stock.
struct Receipt(Option<Option<TechNodeId>>);
impl PlayerQuery for Receipt {
    type Output = Balance;
    fn read(self, world: &crate::World, player: Option<crate::ids::PlayerHandle>) -> Balance {
        let technology = self.0.map(|node| technology_id(world, node));
        let (player, caps, population) =
            crate::units::player::with_player_in(world, crate::units::player::PlayerLookup::SlotOf(player), |pl| {
                (
                    pl.raw_id() as i32,
                    std::array::from_fn(|i| pl.saved.resource_caps[i + 2] as i32),
                    pl.saved.population_count as i32,
                )
            })
            .unwrap_or_default();
        Balance { player, caps, population, technology }
    }
}

pub trait EconHost {
    /// Claim the outer scope. Only its owner must leave.
    fn enter_decision(&mut self, sim_world: &crate::World) -> bool;
    fn leave_decision(&mut self, sim_world: &crate::World);
    /// Whether the recording is active and this thread owns its player ticks.
    fn capturing(&mut self, sim_world: &crate::World) -> bool;
    fn commit(&mut self, record: &[i32]);
    #[cfg(test)]
    fn node_id(&mut self, node: Option<TechNodeId>) -> i32;
    /// a `ByteText`'s `GetLength()`
    fn reason_text(&mut self, text: &mut ByteText, reason: Option<Rejection>) -> i32;
    /// the player's id, resources 2..6 and population
    fn player_record(&mut self, payment: Option<Option<TechNodeId>>, sim_world: &crate::World) -> Balance;
}

/// Each decision borrows the same player and capture owner. Only the outermost
/// call on the tick thread appends to the trace.
pub struct Economy<'a, 'p, H: PlayerHost + ?Sized, E: EconHost + ?Sized> {
    p: &'a mut Player<'p, H>,
    e: &'a mut E,
}
impl<H: PlayerHost + ?Sized, E: EconHost + ?Sized> Economy<'_, '_, H, E> {
    #[cfg(test)]
    pub fn can_afford(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        node: Option<TechNodeId>,
        order: (Option<ClassId>, i32),
        sim_world: &crate::World,
    ) -> bool {
        let s = Decision::new(self.e, sim_world);
        let (ty, count) = order;
        let (id, ok) = match &self.p.backing {
            crate::units::player::PlayerBacking::World(player) => {
                let quote = crate::units::player::AffordQuote { node, unit_class: ty, count };
                crate::units::player::refs_of(owner, Some(*player)).map_or((-1, false), |refs| refs.read(quote))
            }
            #[cfg(test)]
            crate::units::player::PlayerBacking::Test { .. } => {
                (s.host.node_id(node), self.p.can_afford(node, ty, count))
            }
            #[cfg(not(test))]
            crate::units::player::PlayerBacking::_Marker(_) => unreachable!(),
        };
        s.finish(Trace::Afford, &[id, producer_number(ty), count], ok, sim_world)
    }
    #[cfg(test)]
    pub fn pay(self, node: Option<TechNodeId>, ty: Option<ClassId>, fraction: f32, sim_world: &mut crate::World) {
        let s = Decision::new(self.e, sim_world);
        self.p.pay(node, ty, fraction, sim_world);
        s.record(Trace::Pay, &[producer_number(ty), fraction.to_bits() as i32], 0, None, Some(node), sim_world);
    }
    #[cfg(test)]
    pub fn pay_improvement(
        self,
        class: Option<crate::ids::UnitClassHandle>,
        kind: EEImprovementKind,
        sim_world: &mut crate::World,
    ) {
        let s = Decision::new(self.e, sim_world);
        let ty = class.and_then(|class| self.p.pay_class_improvement(class, kind, sim_world));
        s.finish(Trace::PayImprovement, &[ty.map_or(-1, |ty| ty.raw().into()), kind as i32], 0, sim_world);
    }
    pub fn refund(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        node: Option<TechNodeId>,
        ty: Option<ClassId>,
        fraction: f32,
        sim_world: &mut crate::World,
    ) {
        let s = Decision::new(self.e, sim_world);
        self.p.refund_technology(owner, node, ty, fraction, sim_world);
        s.record(Trace::Refund, &[producer_number(ty), fraction.to_bits() as i32], 0, None, Some(node), sim_world);
    }
    #[cfg(test)]
    pub fn can_buy(self, order: ImprovementOrder, text: Option<&mut ByteText>, sim_world: &crate::World) -> bool {
        let s = Decision::new(self.e, sim_world);
        let mut why = None;
        let ok = self.p.can_buy(order, &mut why);
        let [ty, kind] = order.words();
        s.explain(Trace::Buy, &[ty, kind, text.is_some() as i32], ok, text, why, sim_world)
    }
    #[cfg(test)]
    pub fn can_improve(self, order: ImprovementOrder, text: Option<&mut ByteText>, sim_world: &crate::World) -> bool {
        let s = Decision::new(self.e, sim_world);
        let ok = self.p.can_improve(order);
        let [ty, kind] = order.words();
        s.explain(Trace::Improve, &[ty, kind, text.is_some() as i32], ok, text, None, sim_world)
    }
    #[cfg(test)]
    pub fn maxed(self, order: ImprovementOrder, sim_world: &crate::World) -> bool {
        let s = Decision::new(self.e, sim_world);
        s.finish(Trace::Maxed, &order.words(), self.p.is_improvement_maxed(order), sim_world)
    }
    #[cfg(test)]
    pub fn level(self, order: ImprovementOrder, sim_world: &crate::World) -> i32 {
        let s = Decision::new(self.e, sim_world);
        s.finish(Trace::Level, &order.words(), self.p.level(order), sim_world)
    }
    #[cfg(test)]
    pub fn queued(self, order: ImprovementOrder, sim_world: &crate::World) -> i32 {
        let s = Decision::new(self.e, sim_world);
        s.finish(Trace::CountQueued, &order.words(), self.p.count_queued(order), sim_world)
    }
    #[cfg(test)]
    pub fn advance(self, ty: ClassId, sim_world: &mut crate::World) -> bool {
        let s = Decision::new(self.e, sim_world);
        s.finish(Trace::Advance, &[ty.raw().into()], self.p.advance(ty, sim_world), sim_world)
    }
    #[cfg(test)]
    pub fn can_repair(
        self,
        (unit, other): (Option<crate::ids::UnitHandle>, crate::ids::UnitHandle),
        amount: u32,
        sim_world: &crate::World,
    ) -> bool {
        let s = Decision::new(self.e, sim_world);
        let (ty, other_type, ok) = self.p.h.live().read(super::player::RepairCost { unit, other, amount });
        s.finish(Trace::Repair, &[producer_number(ty), producer_number(other_type), amount as i32], ok, sim_world)
    }
    #[cfg(test)]
    pub fn total_population(self, pending: bool, garrisoned: bool, sim_world: &crate::World) -> i32 {
        let s = Decision::new(self.e, sim_world);
        s.finish(
            Trace::Population,
            &[pending as i32, garrisoned as i32],
            self.p.total_population(pending, garrisoned),
            sim_world,
        )
    }
    #[cfg(test)]
    pub fn heroes(self, living: bool, requests: bool, sim_world: &crate::World) -> i32 {
        let s = Decision::new(self.e, sim_world);
        s.finish(Trace::Heroes, &[living as i32, requests as i32], self.p.num_heroes(living, requests), sim_world)
    }
    #[cfg(test)]
    pub fn apply(
        self,
        session: &dyn crate::world::game_hooks::GameWorld,
        order: ImprovementOrder,
        lower: bool,
        sim_world: &mut crate::World,
    ) {
        let s = Decision::new(self.e, sim_world);
        self.p.apply_improvement(session, order, lower, sim_world);
        let [ty, kind] = order.words();
        s.finish(Trace::Apply, &[ty, kind, lower as i32], 0, sim_world);
    }
}

/// The scope is open until the decision's record. The World is free in between,
/// for nested decisions too.
#[must_use]
struct Decision<'a, E: EconHost + ?Sized> {
    host: &'a mut E,
    outer: bool,
}

impl<'a, E: EconHost + ?Sized> Decision<'a, E> {
    fn new(host: &'a mut E, sim_world: &crate::World) -> Self {
        let outer = host.enter_decision(sim_world);
        Self { host, outer }
    }
}

impl<E: EconHost + ?Sized> Decision<'_, E> {
    fn explain(
        self,
        trace: Trace,
        args: &[i32],
        ok: bool,
        mut text: Option<&mut ByteText>,
        why: Option<Rejection>,
        sim_world: &crate::World,
    ) -> bool {
        if let (Some(slot), Some(reason)) = (text.as_deref_mut(), why) {
            self.host.reason_text(slot, Some(reason));
        }
        self.record(trace, args, ok.into(), text, None, sim_world);
        ok
    }
    fn finish<R: Copy + Into<i32>>(self, trace: Trace, args: &[i32], result: R, sim_world: &crate::World) -> R {
        self.record(trace, args, result.into(), None, None, sim_world);
        result
    }
    fn record(
        mut self,
        trace: Trace,
        args: &[i32],
        result: i32,
        text: Option<&mut ByteText>,
        payment: Option<Option<TechNodeId>>,
        sim_world: &crate::World,
    ) {
        if !self.outer {
            return;
        }
        if self.host.capturing(sim_world) {
            self.commit(trace, args, result, text, payment, sim_world);
        }
        self.host.leave_decision(sim_world);
    }
    fn commit(
        &mut self,
        trace: Trace,
        args: &[i32],
        result: i32,
        text: Option<&mut ByteText>,
        payment: Option<Option<TechNodeId>>,
        sim_world: &crate::World,
    ) {
        let Balance { player, caps, population, technology } = self.host.player_record(payment, sim_world);
        let mut out = Vec::with_capacity(args.len() + 10);
        out.extend([trace as i32, player]);
        out.extend(technology);
        out.extend_from_slice(args);
        out.push(result);
        out.push(text.map_or(-1, |slot| self.host.reason_text(slot, None)));
        out.extend_from_slice(&caps);
        out.push(population);
        self.host.commit(&out);
    }
}

pub(super) fn advance_queue(world: &mut crate::World, player: Option<PlayerHandle>, key: ClassId) -> bool {
    use crate::units::player::{Advance, PlayerEdit};
    let Some(player) = player else { return false };
    #[cfg(not(test))]
    let participant = DecisionContext.read(world, Some(player));
    let remove = match (PlayerEdit { world, player }).advance(key) {
        Advance::Missing | Advance::Started => false,
        Advance::Empty => true,
    };
    #[cfg(not(test))]
    game::record_advance(world, Some(player), participant, key, remove);
    remove
}

#[cfg(not(test))]
pub mod game {
    use super::*;
    use crate::app::{capture, capture_record};
    use crate::ids::TechnologyId;
    use crate::units::player::{with_ref, EeUnitsPlayerRefs};

    enum BalanceSource<'a> {
        Live(&'a dyn crate::world::game_hooks::GameWorld, Option<PlayerHandle>),
        Borrowed(&'a crate::World, Option<PlayerHandle>),
        Production(PlayerHandle),
    }

    pub struct GameEcon<'a> {
        source: BalanceSource<'a>,
        owner: Option<std::sync::Arc<capture::Recording>>,
    }

    impl EconHost for GameEcon<'_> {
        fn enter_decision(&mut self, sim_world: &crate::World) -> bool {
            self.owner.is_some() && sim_world.capture_scopes.economy.borrow_mut().enter()
        }
        fn leave_decision(&mut self, sim_world: &crate::World) {
            sim_world.capture_scopes.economy.borrow_mut().leave();
        }
        fn capturing(&mut self, sim_world: &crate::World) -> bool {
            self.owner.is_some() && sim_world.capture_scopes.economy.borrow().on_tick_thread()
        }
        fn commit(&mut self, record: &[i32]) {
            let Some(owner) = self.owner.as_ref() else { return };
            let mut r = capture_record::Record::for_recording(u32::from_le_bytes(*b"PLEC"), owner.clone());
            for &v in record {
                r.i32(v);
            }
            r.commit();
        }
        fn reason_text(&mut self, text: &mut ByteText, reason: Option<Rejection>) -> i32 {
            let label = if let Some(rejection) = reason {
                let Some(bytes) = ee_base::util::strings::resource_string_for_get(rejection as u16) else {
                    return -1;
                };
                Some(bytes)
            } else {
                None
            };
            if let Some(bytes) = label {
                text.assign_bytes(&bytes[..bytes.len() - 1]);
            }
            text.char_count() as i32
        }
        fn player_record(&mut self, payment: Option<Option<TechNodeId>>, sim_world: &crate::World) -> Balance {
            match &self.source {
                // Apply and Advance can call back into the game before the receipt.
                BalanceSource::Live(_owner, player) => Receipt(payment).read(sim_world, *player),
                BalanceSource::Borrowed(world, player) => Receipt(payment).read(world, *player),
                BalanceSource::Production(player) => Receipt(payment).read(sim_world, Some(*player)),
            }
        }
    }

    // CountQueued and Remove are separate PLEC records. Snapshot the first
    // balance before settling the refund, and the second one afterwards.
    fn borrowed_host(world: &crate::World, player: Option<PlayerHandle>) -> GameEcon<'_> {
        GameEcon {
            source: BalanceSource::Borrowed(world, player),
            owner: DecisionContext.read(world, player).recording,
        }
    }

    use crate::units::player::ImprovementOrder;

    /// Production may initialize a population cap. Keep the outer decision
    /// open around hero, population and affordability checks so each nested
    /// PLEC stays suppressed, then sample the final balance in this edit.
    pub(crate) fn approved_production(
        world: &mut crate::World,
        player: Option<PlayerHandle>,
        order: (Option<TechnologyId>, Option<ClassId>, i32),
        check: bool,
        wonder: i32,
        text: Option<&mut ByteText>,
    ) -> Option<crate::units::player::Approved> {
        let player = player?;
        let mut host = GameEcon {
            owner: DecisionContext.read(world, Some(player)).recording,
            source: BalanceSource::Production(player),
        };
        let decision = Decision::new(&mut host, world);
        let mut edit = crate::units::player::PlayerEdit { world, player };
        let mut why = None;
        let approved = edit.approved_production(order, check, wonder, &mut why);
        let (tech, class, count) = order;
        decision.explain(
            Trace::Produce,
            &[
                TechnologyId::to_record(tech),
                producer_number(class),
                count,
                check as i32,
                wonder,
                text.is_some() as i32,
            ],
            approved.is_some(),
            text,
            why,
            world,
        );
        approved
    }

    /// Settlement only credits stock and income. Sample the technology
    /// and final balance before the disband effect can reenter gameplay.
    pub(crate) fn refund_in(
        world: &mut crate::World,
        player: Option<PlayerHandle>,
        node: Option<TechNodeId>,
        kind: Option<ClassId>,
        fraction: f32,
    ) {
        let Some(player) = player else { return };
        crate::units::player::PlayerEdit { world, player }.refund_technology(node, kind, fraction);
        let mut host = borrowed_host(world, Some(player));
        Decision::new(&mut host, world).record(
            Trace::Refund,
            &[producer_number(kind), fraction.to_bits() as i32],
            0,
            None,
            Some(node),
            world,
        );
    }

    pub(crate) fn can_repair_in(
        world: &crate::World,
        player: Option<PlayerHandle>,
        (unit, other): (Option<crate::ids::UnitHandle>, crate::ids::UnitHandle),
        amount: u32,
    ) -> bool {
        let mut host = borrowed_host(world, player);
        let decision = Decision::new(&mut host, world);
        let (ty, other_type, ok) = crate::units::player::RepairCost { unit, other, amount }.read(world, player);
        decision.finish(Trace::Repair, &[producer_number(ty), producer_number(other_type), amount as i32], ok, world)
    }

    /// No economy call or callback occurs inside settlement. Like refund,
    /// record the technology and final balances after all ledger entries.
    pub(crate) fn pay_in(
        world: &mut crate::World,
        player: PlayerHandle,
        node: Option<TechNodeId>,
        unit_type: Option<ClassId>,
        fraction: f32,
    ) {
        if node.is_some() {
            crate::units::player::PlayerEdit { world, player }.pay_technology(node, unit_type, fraction);
        }
        let mut host = borrowed_host(world, Some(player));
        Decision::new(&mut host, world).record(
            Trace::Pay,
            &[producer_number(unit_type), fraction.to_bits() as i32],
            0,
            None,
            Some(node),
            world,
        );
    }

    /// Queue is the outer PLEC decision. The nested payment emits only
    /// its own computer event, before the new entry is visible.
    pub(crate) fn queue_in(world: &mut crate::World, player: PlayerHandle, order: ImprovementOrder) {
        crate::units::player::PlayerEdit { world, player }.buy_and_queue(order);
        let mut host = borrowed_host(world, Some(player));
        let [ty, kind] = order.words();
        Decision::new(&mut host, world).finish(Trace::Queue, &[ty, kind, 0, 0], 0, world);
    }

    /// Read-only decisions and their PLEC balances use one player snapshot.
    pub struct EconomyView<'a> {
        pub world: &'a crate::World,
        pub player: Option<PlayerHandle>,
    }
    impl EconomyView<'_> {
        pub fn can_buy(&self, order: ImprovementOrder, text: Option<&mut ByteText>, sim_world: &crate::World) -> bool {
            let mut host = borrowed_host(self.world, self.player);
            let decision = Decision::new(&mut host, sim_world);
            let check = crate::units::player::CheckBuy(order).read(self.world, self.player);
            let ok = matches!(check, Ok(Some(_)));
            let [ty, kind] = order.words();
            decision.explain(Trace::Buy, &[ty, kind, text.is_some() as i32], ok, text, check.err(), sim_world)
        }
        pub fn maxed(&self, order: ImprovementOrder, sim_world: &crate::World) -> bool {
            let mut host = borrowed_host(self.world, self.player);
            let decision = Decision::new(&mut host, sim_world);
            let maxed = order.read(self.world, self.player).is_none_or(|offer| offer.maxed());
            decision.finish(Trace::Maxed, &order.words(), maxed, sim_world)
        }
        pub fn level(&self, order: ImprovementOrder) -> i32 {
            order.level_in(self.world, self.player)
        }
        pub fn queued(&self, order: ImprovementOrder) -> i32 {
            let count =
                crate::units::player::Progress(order).read(self.world, self.player).map_or(0, |(_, count)| count);
            record_waiting(self.world, self.player, order, count);
            count
        }
        pub fn total_population(&self, pending: bool, garrisoned: bool) -> i32 {
            population_in(self.world, self.player, crate::units::player_views::TotalPopulation { pending, garrisoned })
        }
    }

    pub(crate) fn can_buy_in(
        world: &crate::World,
        player: Option<PlayerHandle>,
        order: ImprovementOrder,
        text: &mut ByteText,
    ) -> bool {
        EconomyView { world, player }.can_buy(order, Some(text), world)
    }

    /// ResearchAll needs the same traced CanImprove decision as the live
    /// economy, but the class walk already holds the player's world.
    pub(crate) fn can_improve_in(world: &crate::World, player: Option<PlayerHandle>, order: ImprovementOrder) -> bool {
        let mut host = borrowed_host(world, player);
        let decision = Decision::new(&mut host, world);
        let allowed = order.read(world, player).is_some_and(|offer| offer.can_improve());
        let [ty, kind] = order.words();
        decision.finish(Trace::Improve, &[ty, kind, 0], allowed, world)
    }

    pub(in crate::units) fn record_level(
        world: &crate::World,
        player: Option<PlayerHandle>,
        order: ImprovementOrder,
        level: i32,
    ) {
        let mut host = borrowed_host(world, player);
        Decision::new(&mut host, world).finish(Trace::Level, &order.words(), level, world);
    }

    pub(in crate::units) fn record_waiting(
        world: &crate::World,
        player: Option<PlayerHandle>,
        order: ImprovementOrder,
        count: i32,
    ) {
        let mut host = borrowed_host(world, player);
        Decision::new(&mut host, world).finish(Trace::CountQueued, &order.words(), count, world);
    }

    pub(in crate::units) fn record_removal(
        world: &crate::World,
        player: Option<PlayerHandle>,
        order: ImprovementOrder,
        not_running: bool,
    ) {
        let mut host = borrowed_host(world, player);
        let [ty, kind] = order.words();
        Decision::new(&mut host, world).finish(Trace::Remove, &[ty, kind, not_running as i32], 0, world);
    }

    /// Counting pending and garrisoned units is read-only. Reuse the
    /// economy decision scope so a nested population query stays silent.
    pub(crate) fn population_in(
        world: &crate::World,
        player: Option<PlayerHandle>,
        query: crate::units::player_views::TotalPopulation,
    ) -> i32 {
        let mut host = borrowed_host(world, player);
        let decision = Decision::new(&mut host, world);
        let flags = [i32::from(query.pending), i32::from(query.garrisoned)];
        let count = query.read(world, player);
        decision.finish(Trace::Population, &flags, count, world)
    }

    use crate::cp::player_game::{self, AffordQuery};
    use crate::units::player_units::HeroTotal;

    // Keep the decision trace and its final balances on the same player
    // record. Controller overrides bypass the base trace as before.
    pub(crate) fn affordable(world: &crate::World, player: Option<PlayerHandle>, query: AffordQuery) -> bool {
        let AffordQuery { node, unit_type, count } = query;
        let mut host = borrowed_host(world, player);
        let decision = Decision::new(&mut host, world);
        let quote = crate::units::player::AffordQuote { node, unit_class: unit_type, count };
        let (id, ok) = if player.is_none() { (-1, false) } else { quote.read(world, player) };
        decision.finish(Trace::Afford, &[id, producer_number(unit_type), count], ok, world)
    }

    pub(crate) struct Purchase {
        pub(crate) query: AffordQuery,
        pub(crate) base: bool,
    }
    impl PlayerQuery for Purchase {
        type Output = bool;
        fn read(self, world: &crate::World, player: Option<crate::ids::PlayerHandle>) -> bool {
            if !self.base
                && world
                    .player_by_handle(player)
                    .is_some_and(|p| p.is_computer() && player_game::free_epoch(world, p, self.query.node))
            {
                return true;
            }
            affordable(world, player, self.query)
        }
    }

    pub(in crate::units) struct Heroes(pub HeroTotal);
    impl PlayerQuery for Heroes {
        type Output = i32;
        fn read(self, world: &crate::World, player: Option<crate::ids::PlayerHandle>) -> i32 {
            let participant = DecisionContext.read(world, player);
            let HeroTotal { living, orders } = self.0;
            if participant.computer {
                return world
                    .player_by_handle(player)
                    .map_or(0, |p| player_game::count_heroes_in(world, p, living, orders));
            }
            let mut host = GameEcon { source: BalanceSource::Borrowed(world, player), owner: participant.recording };
            let decision = Decision::new(&mut host, world);
            let count = self.0.read(world, player);
            decision.finish(Trace::Heroes, &[living as i32, orders as i32], count, world)
        }
    }

    pub(super) fn record_advance(
        world: &crate::World,
        player: Option<PlayerHandle>,
        participant: Participant,
        key: ClassId,
        remove: bool,
    ) {
        let mut host = GameEcon { source: BalanceSource::Borrowed(world, player), owner: participant.recording };
        Decision::new(&mut host, world).finish(Trace::Advance, &[key.raw().into()], remove, world);
    }

    /// Capture starts in the first level edit. It spans visibility and
    /// selection callbacks, so the final balance must be resolved afterwards.
    pub(in crate::units) struct ImprovementTrace<'a, 's>(Decision<'a, GameEcon<'s>>);

    impl<'s> GameEcon<'s> {
        pub(in crate::units) fn improvement(
            owner: &'s dyn crate::world::game_hooks::GameWorld,
            player: Option<PlayerHandle>,
        ) -> Self {
            Self { source: BalanceSource::Live(owner, player), owner: None }
        }
        pub(in crate::units) fn start(
            &mut self,
            world: &crate::World,
            player: Option<PlayerHandle>,
        ) -> ImprovementTrace<'_, 's> {
            self.owner = DecisionContext.read(world, player).recording;
            ImprovementTrace(Decision::new(self, world))
        }
    }
    impl ImprovementTrace<'_, '_> {
        pub(in crate::units) fn finish(self, order: ImprovementOrder, lower: bool, sim_world: &crate::World) {
            let [ty, kind] = order.words();
            self.0.finish(Trace::Apply, &[ty, kind, lower as i32], 0, sim_world);
        }
    }
    impl EeUnitsPlayerRefs<'_> {
        pub fn apply_improvement(&self, order: ImprovementOrder, lower: bool, sim_world: &mut crate::World) {
            with_ref(self, |p| p.apply_improvement(self.owner, order, lower, sim_world));
        }
    }
}

#[cfg(test)]
#[path = "player_econ_tests.rs"]
mod tests;
