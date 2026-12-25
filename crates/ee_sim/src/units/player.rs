//! The player's economy and improvements (`EEPlayer`, EEPlayer.cpp): the members after the saved record
//! (`EeUnitsPlayerFields`), the queued improvements by unit type (`queued`), and the decisions over them in the
//! original's order over one host ([`PlayerHost`]):
//!
//! - the costs: `CanAffordScaled`, `CanAffordSingleResource` (one resource, or iron and gold together with the
//!   metallurgy power, and the required statistic), `CanAfford`, `CanAffordTechnology`, `CanProduce` (the
//!   population, the teleporter and the hero limits, the cost, a listed producer), `Pay`, `PayImprovement`,
//!   `RefundTechnology`, `RefundImprovement`;
//! - the improvements: `GetImprovementLevel` (the upgrade's level and the queued ones), `CountQueuedImprovements`,
//!   `CanImprove`, `CanBuy`, `IsImprovementMaxed`, `QueueImprovement`, `RemoveQueuedImprovement`,
//!   `AdvanceImprovement`, the queue's erase and move, the portrait's progress, `RepairPointers`' requeue, the tick's
//!   walk (player_tick.rs) and the saved game's entries (player_save.rs's operations answered here).
//!
//! Each affordability check reads one world. Payments and refunds edit the live
//! stock and statistics together. Each resource still calls GetCost at its
//! original position so TCST and income records preserve their order.
//!
//! Kept: the `+ 0.0001f` of the scaled and improvement costs (none in `Pay`'s), the costs' `long` products wrapping,
//! `CanBuy`'s unsigned compare with the improvement points' maximum where `CanImprove` and `IsImprovementMaxed`
//! compare signed, `PayImprovement`'s gold-and-iron cover without the metallurgy test, `RemoveQueuedImprovement`'s
//! refund at the full cost. Defined where the original was not: a node, class or upgrade missing where the
//! original dereferenced it answers "cannot" (a crash before), the portrait's improvement of an empty queue is 0x10
//! (none) where the original read past it.
//!
//! Determinism: the original's `float` operations in order (no FMA), `(long)` of a float as `cvttss2si`, no random
//! draw; the map in key order (`std::map`'s). No Rust reference to the record or the queue lives across a host call
//! that can reach them (the requeue and the tick take theirs again after each call).

#![allow(clippy::unnecessary_cast)]

mod queries;

use crate::game_ids::{EEImprovementKind, ResourceType};
use crate::ids::{ClassId, PlayerHandle, TechNodeId, TechnologyId, UnitHandle};
use crate::tech::nodes::BoundTree;
use crate::tech_tree_ids::EETechKind;
#[cfg(test)]
use crate::unit_ids::EEUnitCategory;
use ee_data::known;

pub use crate::world::player_fields::{EeUnitsPlayerFields, EeUnitsQueued};

use crate::units::player_save::EeUnitsPlayerSaved;
#[cfg(test)]
use crate::units::player_stats::EeUnitsPlayerStats;
use crate::units::save_prim::SaveIo;

pub use queries::current_upgrade_name;
#[cfg(test)]
use queries::{Candidate, NodeAvailable};
pub(super) use queries::{
    CitizenContains, CompletedWonder, CurrentPlayer, GrantAction, RemovedWonder, RepairCost, Scenario, UnitGrant,
};
use queries::{NodeInfo, PlayerNode, Production};
pub(crate) use queries::{PlayerMutation, PlayerQuery};

/// `kTributeFee`
pub const EE_UNITS_PLAYER_TRIBUTE_FEE: f32 = 0.4;

/// `Reset`'s stores into the record (the queue untouched).
pub fn reset_fields(r: &mut EeUnitsPlayerFields, starting_citizens: i32, mining_limit: i32) {
    r.conversion_factor = 1.0;
    r.num_heroes = 0;
    r.hero_limit = 1;
    r.num_heroes_in_production = 0;
    r.tribute_fee = EE_UNITS_PLAYER_TRIBUTE_FEE;
    r.tribute_held = [0; 5];
    r.share_bonus = 0;
    r.population_limit_bonus = 0;
    r.bb44 = false;
    r.instant_build = false;
    r.jit_manufacturing = false;
    r.laf0 = 0;
    r.heals_units = false;
    r.max_starting_citizens = starting_citizens;
    r.mining_limit = mining_limit;
    r.area_conversion = false;
    r.behind_firewall = false;
    r.bb42 = false;
    r.shift_mode = false;
    r.last_acknowledgement_time = 0;
    r.last_acknowledged_group = 0;
    r.earthquake_shaken = false;
    r.num_teleporters = 0;
    r.damage_from = [0; 17];
    r.num_attacks = 0;
    r.hack_unit_class = None;
}

/// String table entries for rejected production and improvement requests.
#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rejection {
    MaximumBuilt = 23001,
    HeroLimit = 23000,
    Population = 10059,
    Construction = 10042,
    Research = 10061,
    Improvements = 10060,
}

/// Player decisions and effects. Tests can supply a focused model for each subsystem.
pub trait PlayerHost {
    #[cfg(test)]
    fn changes(&mut self) -> &mut dyn super::player_units::UnitChanges {
        panic!("unexpected player unit mutation")
    }
    #[cfg(not(test))]
    fn changes(&mut self) -> &mut dyn super::player_units::UnitChanges;

    #[cfg(test)]
    fn node(&mut self, tech: TechnologyId) -> Option<TechNodeId> {
        self.live().read(PlayerNode(tech))
    }
    #[cfg(test)]
    fn node_info(&mut self, node: Option<TechNodeId>) -> Node {
        node.and_then(|id| self.live().read(NodeInfo(id))).unwrap_or_default()
    }
    #[cfg(test)]
    fn available(&mut self, node: Option<TechNodeId>) -> bool {
        self.live().read(NodeAvailable(node.expect("live node")))
    }
    #[cfg(test)]
    fn unit_technology(&mut self, _: &dyn crate::world::game_hooks::GameWorld, unit: UnitHandle) {
        panic!("unexpected unit grant {unit}")
    }
    #[cfg(test)]
    fn allow(&mut self, tech: TechnologyId, on: bool) {
        panic!("unexpected tech change {tech:?} {on}");
    }
    #[cfg(test)]
    fn obsolete(&mut self, tech: TechnologyId) -> bool {
        panic!("unexpected settlement check {tech:?}");
    }
    #[cfg(test)]
    fn citizen_contains(&mut self, unit_type: ClassId) -> bool {
        panic!("unexpected citizen check {unit_type:?}");
    }
    #[cfg(test)]
    fn cost(&mut self, node: Option<TechNodeId>, resource: ResourceType, unit_class: Option<ClassId>) -> i32 {
        panic!("missing cost {node:?} {resource:?} {unit_class:?}")
    }
    #[cfg(test)]
    fn scale_cost(&mut self, cost: i32) -> i32 {
        panic!("missing cost scale {cost}")
    }
    #[cfg(test)]
    fn civ_power(&mut self, power: crate::ids::CivPower) -> bool {
        panic!("missing test civilization power {power:?}")
    }
    #[cfg(test)]
    fn take(&mut self, resource: ResourceType, amount: i32) {
        panic!("unexpected resource debit {resource:?} {amount}");
    }
    #[cfg(test)]
    fn add(&mut self, resource: ResourceType, amount: i32) {
        panic!("unexpected resource credit {resource:?} {amount}");
    }
    #[cfg(test)]
    fn lower_stat(&mut self, series: crate::units::player_stats::Statistic, value: i32) {
        panic!("unexpected statistic debit {series:?} {value}");
    }

    /// Simulation-only test doubles can override the operations they exercise.
    #[cfg(test)]
    fn live(&self) -> &EeUnitsPlayerRefs<'_> {
        panic!("test requested a live player")
    }
    #[cfg(not(test))]
    fn live(&self) -> &EeUnitsPlayerRefs<'_>;
    fn request_sharing(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        other: PlayerHandle,
        add: bool,
        sim_world: &mut crate::World,
    ) {
        let h = self.live();
        if let Some(refs) = refs_of(owner, Some(h.resolve(Some(other)))) {
            with_ref(&refs, |p| p.sight_sharer(owner, h.handle(), add, sim_world));
        }
    }
    fn complex_sight(
        &mut self,
        session: &dyn crate::world::game_hooks::GameWorld,
        unit: UnitHandle,
        on: bool,
        sim_world: &mut crate::World,
    ) {
        #[cfg(not(test))]
        {
            super::unit_calls::game::sight_here_in(session, unit, on, sim_world);
        }
        #[cfg(test)]
        {
            let _ = session;
            panic!("unexpected complex sight {unit} {on}");
        }
    }
    #[cfg(test)]
    fn local(&self) -> bool {
        panic!("test did not provide a local player");
    }
    #[cfg(test)]
    fn play_state(&mut self) -> PlayState {
        self.live().read(CurrentPlay)
    }
    #[cfg(test)]
    fn refresh_group(&mut self) {
        self.live().owner.update(|world| crate::world::ui_posts::UiPost::RefreshGroup.queue(world));
    }
    #[cfg(test)]
    fn foundation(&mut self, unit: UnitHandle) -> bool {
        self.live().owner.inspect(|world| {
            world
                .units()
                .get_by_handle(unit)
                .and_then(|u| world.units().get(u.unit.complex_unit?))
                .is_some_and(|u| u.complex.is_foundation)
        })
    }
    /// A level edit returns the old and new maximum only when hit points
    /// need a second pass through the unit callbacks.
    #[cfg(test)]
    fn change_level(&mut self, order: Order, delta: i32) -> Option<(i32, i32)> {
        panic!("unexpected improvement {order:?} {delta}")
    }
    #[cfg(test)]
    fn share_bonus(&mut self, remove: bool) {
        panic!("unexpected share bonus {remove}");
    }
    #[cfg(test)]
    fn wonder_factors(&mut self, unit_type: ClassId) -> (f32, f32) {
        self.live().read(WonderFactors(unit_type))
    }
    #[cfg(test)]
    fn upgrade_hit_points(&mut self, index: usize, value: f32) {
        panic!("unexpected upgrade {index} {value}");
    }
    #[cfg(test)]
    fn class(&mut self, t: ClassId) -> Option<Class> {
        self.live().read(super::player_upgrades::ClassAt(t))
    }
    #[cfg(test)]
    fn upgrade_values(&mut self, t: ClassId) -> Option<[i32; 4]> {
        self.live().read(super::player_upgrades::UpgradeStats(t))
    }
    #[cfg(test)]
    fn upgrade_type(&mut self, slot: usize) -> Option<Option<ClassId>> {
        self.live().read(super::player_upgrades::UpgradeAt(slot))
    }
    #[cfg(test)]
    fn population_limit(&mut self) -> i32 {
        panic!("missing population limit")
    }
    #[cfg(test)]
    fn extra_population(&mut self, _: ClassId) -> i32 {
        1
    }
    #[cfg(test)]
    fn hero_count(&mut self, living: bool, requests: bool) -> i32 {
        panic!("missing hero count {living} {requests}")
    }
    #[cfg(test)]
    fn can_afford(&mut self, node: Option<TechNodeId>, unit_type: ClassId, count: i32) -> bool {
        panic!("missing affordability {node:?} {unit_type:?} {count}")
    }
    #[cfg(test)]
    fn level(&mut self, order: Order) -> Option<i32> {
        panic!("unexpected level {order:?}")
    }
    #[cfg(test)]
    fn improvement(&mut self, order: Order) -> Option<Improvement> {
        panic!("unexpected improvement {order:?}")
    }
    #[cfg(test)]
    fn queued_cost(&mut self, order: Order) -> i32 {
        super::improve::cost(order.kind)
    }
    #[cfg(test)]
    fn improvement_time(&mut self, kind: EEImprovementKind, second: bool) -> i32 {
        panic!("unexpected improvement time {kind:?} {second}")
    }
    #[cfg(test)]
    fn pay_upgrade(&mut self, _: &dyn crate::world::game_hooks::GameWorld, order: Order) {
        panic!("unexpected payment {order:?}");
    }
    #[cfg(test)]
    fn unit_node(&mut self, unit: UnitHandle) -> Option<TechNodeId> {
        panic!("unexpected unit technology lookup {unit}")
    }

    /// Scenario games ignore the normal hero cap.
    #[cfg(test)]
    fn is_scenario_game(&self) -> bool {
        self.live().read(Scenario)
    }

    #[cfg(test)]
    fn next_unit(&mut self, previous: Option<UnitHandle>) -> Option<UnitHandle> {
        panic!("missing test unit chain after {previous:?}");
    }
    #[cfg(test)]
    fn player_count(&mut self) -> u32 {
        self.live().read(super::player_views::Players)
    }
    #[cfg(test)]
    fn player_id(&mut self) -> u32 {
        self.live().owner.inspect(|w| with_player_in(w, self.live().handle(), |pl| pl.raw_id())).unwrap_or(0)
    }
    #[cfg(test)]
    fn player_at(&mut self, index: u32) -> Option<PlayerHandle> {
        self.live().read(super::player_views::PlayerAt(index))
    }
    #[cfg(test)]
    fn counts_death(&mut self, unit: UnitHandle) -> bool {
        self.unit_info(unit).complex.is_some()
    }
    #[cfg(test)]
    fn pending_population(&mut self) -> i32 {
        panic!("no pending queue")
    }
    #[cfg(test)]
    fn set_contains(&mut self, set: i32, t: ClassId) -> bool {
        self.live().read(super::player_views::InSet(set, t))
    }
    #[cfg(test)]
    fn container_category(&mut self, unit: UnitHandle) -> Option<EEUnitCategory> {
        panic!("no container category for {unit}");
    }
    /// Snapshot of unit `unit` for player bookkeeping.
    #[cfg(test)]
    fn unit_info(&mut self, _unit: UnitHandle) -> crate::units::player_units::EeUnitsPlayerUnit {
        crate::units::player_units::EeUnitsPlayerUnit::default()
    }
    /// Resolve one link and its bookkeeping record. The next link must be read
    /// after any intervening callback that could change the owner's unit list.
    #[cfg(test)]
    fn next_unit_info(
        &mut self,
        previous: Option<UnitHandle>,
    ) -> Option<(UnitHandle, crate::units::player_units::EeUnitsPlayerUnit)> {
        let unit = self.next_unit(previous);
        unit.map(|unit| (unit, self.unit_info(unit)))
    }
    #[cfg(test)]
    fn improved_units(&mut self, unit_type: ClassId) -> Vec<(UnitHandle, super::player_units::EeUnitsPlayerUnit)> {
        let mut units = Vec::new();
        let mut previous = None;
        while let Some((x, u)) = self.next_unit_info(previous) {
            previous = Some(x);
            if u.unit_type == unit_type {
                units.push((x, u));
            }
        }
        units
    }
}

/// `(long)` of a float: `cvttss2si` (the integer indefinite, `c_long::MIN`, for NaN and out of range).
pub fn trunc_long(v: f32) -> i32 {
    let min = i32::MIN as f32;
    if v.is_nan() || v < min || v >= -min {
        i32::MIN
    } else {
        v as i32
    }
}

/// The player may have this technology made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Approved {
    /// what it is; `None` for a number of the table that names no kind
    pub(crate) kind: Option<EETechKind>,
}

/// Economic and production data copied under one tech store borrow.
#[derive(Clone, Copy, Debug, Default)]
pub struct Node {
    makes_unit: bool,
    pub(crate) unit_class: Option<ClassId>,
    cost_resource: ResourceType,
    required_statistic: Option<crate::units::player_stats::Statistic>,
    required_value: i32,
    pub(crate) kind: Option<EETechKind>,
    has_producer: bool,
}
#[cfg(test)]
impl Node {
    pub(crate) fn for_test(kind: Option<EETechKind>, unit_class: Option<ClassId>) -> Self {
        Self { kind, unit_class, ..Default::default() }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Class {
    pub(crate) handle: Option<crate::ids::UnitClassHandle>,
    pub(crate) tech: Option<TechnologyId>,
    pub(crate) weight: i64,
    pub(crate) population: i32,
    pub(crate) teleporter: bool,
    pub(crate) hero: bool,
    pub(crate) improvements: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Improvement {
    pub(crate) can_upgrade: bool,
    pub(crate) cost: i32,
    pub(crate) total: i32,
    pub(crate) level: i32,
    pub(crate) max_level: i32,
    pub(crate) points_max: i32,
    pub(crate) step: f32,
    pub(crate) factor: f32,
}

/// Backing storage for [`Player`]'s saved/fields/stats records.
pub enum PlayerBacking<'a> {
    /// Live player resolved by handle against the session in `PlayerHost::live`.
    World(PlayerHandle),
    /// Unit-test backing over owned `RefCell` records (safe even when a mock host mutates `saved` during `call`).
    #[cfg(test)]
    Test {
        saved: std::rc::Rc<std::cell::RefCell<EeUnitsPlayerSaved>>,
        fields: std::rc::Rc<std::cell::RefCell<EeUnitsPlayerFields>>,
        stats: Option<&'a EeUnitsPlayerStats>,
    },
    #[cfg(not(test))]
    #[doc(hidden)]
    _Marker(std::marker::PhantomData<&'a ()>),
}

/// Gold and iron share one balance check when metallurgy is active.
struct Metals {
    gold: i32,
    iron: i32,
}

impl Metals {
    fn read(saved: &EeUnitsPlayerSaved) -> Self {
        Self {
            gold: saved.resource_caps[ResourceType::GOLD.index()],
            iron: saved.resource_caps[ResourceType::IRON.index()],
        }
    }

    fn covers(&self, cost: i32) -> bool {
        self.gold.wrapping_add(self.iron) >= cost
    }
}

#[path = "player_improvement.rs"]
mod improvement;
pub(super) use improvement::Advance;
#[cfg(test)]
use improvement::Offer;
pub use improvement::Order as ImprovementOrder;
use improvement::Order;
#[cfg(not(test))]
pub(super) use improvement::{CheckBuy, Progress};

/// A live player and the world it belongs to, borrowed until the next callback.
pub struct PlayerEdit<'w> {
    pub(crate) world: &'w mut crate::World,
    pub(super) player: PlayerHandle,
}
impl PlayerEdit<'_> {
    pub(super) fn repair_selection(&mut self) -> Option<super::group_obj::SelectionCopy> {
        self.requeue();
        super::group_obj::SelectionCopy::for_player(self.world, self.world, self.player)
    }

    /// Computer players may initialize their population cap during a check.
    /// Keep the candidate, the cap and the nested economic traces together.
    /// Return the accepted node's kind so a computer player can apply its
    /// final restriction without a second lookup after recording the base result.
    #[cfg(not(test))]
    pub(super) fn approved_production(
        &mut self,
        (tech, unit_class, count): (Option<TechnologyId>, Option<ClassId>, i32),
        check_cost: bool,
        wonder_mode: i32,
        reason: &mut Option<Rejection>,
    ) -> Option<Approved> {
        let price = check_cost.then_some((unit_class, count));
        let candidate = Production(tech?).read(self.world, Some(self.player))?;
        candidate.check(self, price, wonder_mode, reason)
    }

    #[cfg(not(test))]
    pub(super) fn refund_technology(&mut self, node: Option<TechNodeId>, unit_class: Option<ClassId>, fraction: f32) {
        self.settle(Price { node, unit_class }, Payment::Refund { fraction, improvement: None });
    }

    pub(crate) fn run<R>(
        _owner: &dyn crate::world::game_hooks::GameWorld,
        player: PlayerHandle,
        edit: impl FnOnce(&mut PlayerEdit<'_>) -> R,
        sim_world: &mut crate::World,
    ) -> R {
        edit(&mut PlayerEdit { world: sim_world, player })
    }
}

#[path = "player_payment.rs"]
mod payment;

/// Resolve the pre-decision technology ID before evaluating either price path.
pub(crate) struct AffordQuote {
    pub node: Option<TechNodeId>,
    pub unit_class: Option<ClassId>,
    pub count: i32,
}
impl PlayerQuery for AffordQuote {
    type Output = (i32, bool);
    fn read(self, world: &crate::World, player: Option<PlayerHandle>) -> Self::Output {
        let Self { node, unit_class, count } = self;
        let id = super::player_econ::technology_id(world, node);
        let price = Price { node, unit_class };
        let allowed = price.can_afford(world, player, count);
        (id, allowed)
    }
}

pub use payment::Price;
#[cfg(test)]
use payment::TestAccount;
use payment::{Account, Afford, Payment};

/// The decisions over the host and the player's records.
pub struct Player<'a, H: PlayerHost + ?Sized> {
    pub h: &'a mut H,
    pub backing: PlayerBacking<'a>,
}

impl<'a, H: PlayerHost + ?Sized> Player<'a, H> {
    #[cfg(test)]
    pub(crate) fn fields_ref<R>(&mut self, f: impl FnOnce(&EeUnitsPlayerFields) -> R) -> R {
        match &self.backing {
            PlayerBacking::World(handle) => self
                .h
                .live()
                .owner
                .inspect(|w| with_player_in(w, *handle, |pl| f(&pl.fields)))
                .expect("player: player handle not in World"),
            #[cfg(test)]
            PlayerBacking::Test { fields, .. } => f(&fields.borrow()),
            #[cfg(not(test))]
            PlayerBacking::_Marker(_) => unreachable!(),
        }
    }
    #[cfg(test)]
    fn queued_ref<R>(&mut self, f: impl FnOnce(&EeUnitsQueued) -> R) -> R {
        self.fields_ref(|fl| f(&fl.queued))
    }
    #[cfg(test)]
    fn queued_mut<R>(&mut self, f: impl FnOnce(&mut EeUnitsQueued) -> R, sim_world: &mut crate::World) -> R {
        match &self.backing {
            PlayerBacking::World(player) => {
                PlayerEdit::run(self.h.live().owner, *player, |edit| f(edit.queue()), sim_world)
            }
            #[cfg(test)]
            PlayerBacking::Test { fields, .. } => f(&mut fields.borrow_mut().queued),
            #[cfg(not(test))]
            PlayerBacking::_Marker(_) => unreachable!(),
        }
    }
    #[cfg(test)]
    fn check_price(&mut self, price: Price, count: i32, check: Afford) -> bool {
        if price.node.is_none() {
            return false;
        }
        match &self.backing {
            PlayerBacking::World(_) => self.h.live().read(payment::PriceCheck { price, check, count }),
            #[cfg(test)]
            PlayerBacking::Test { .. } => check.test(&mut TestAccount { player: self, price }, count),
            #[cfg(not(test))]
            PlayerBacking::_Marker(_) => unreachable!(),
        }
    }

    #[cfg(test)]
    pub fn can_afford_scaled(
        &mut self,
        node: Option<TechNodeId>,
        unit_class: Option<ClassId>,
        scale: f32,
        count: i32,
    ) -> bool {
        self.check_price(Price { node, unit_class }, count, Afford::Scaled(scale))
    }

    #[cfg(test)]
    pub fn can_afford_single(&mut self, node: Option<TechNodeId>, unit_class: Option<ClassId>, count: i32) -> bool {
        self.check_price(Price { node, unit_class }, count, Afford::Single)
    }

    #[cfg(test)]
    pub fn can_afford(&mut self, node: Option<TechNodeId>, unit_class: Option<ClassId>, count: i32) -> bool {
        self.check_price(Price { node, unit_class }, count, Afford::Either)
    }

    #[cfg(test)]
    pub fn approved_production(
        &mut self,
        (tech, unit_class, count): (Option<TechnologyId>, Option<ClassId>, i32),
        check_cost: bool,
        wonder_mode: i32,
        reason: &mut Option<Rejection>,
    ) -> Option<Approved> {
        let price = check_cost.then_some((unit_class, count));
        let candidate = match &self.backing {
            PlayerBacking::World(_) => self.h.live().read(Production(tech?))?,
            PlayerBacking::Test { saved, fields, .. } => {
                let node = self.h.node(tech?);
                if node.is_none() || !self.h.available(node) {
                    return None;
                }
                let info = self.h.node_info(node);
                let class = info.makes_unit.then(|| self.h.class(info.unit_class?)).flatten();
                Candidate::new(node, info, class, &saved.borrow(), &fields.borrow())
            }
        };
        candidate.check(self.h, price, wonder_mode, reason)
    }

    fn settle(
        &mut self,
        price: Price,
        payment: Payment,
        owner: Option<&dyn crate::world::game_hooks::GameWorld>,
        sim_world: &mut crate::World,
    ) {
        match &self.backing {
            PlayerBacking::World(player) => {
                let owner = match owner {
                    Some(owner) => owner,
                    None => self.h.live().owner,
                };
                PlayerEdit::run(owner, *player, |edit| edit.settle(price, payment), sim_world)
            }
            #[cfg(test)]
            PlayerBacking::Test { .. } => payment.apply(&mut TestAccount { player: self, price }),
            #[cfg(not(test))]
            PlayerBacking::_Marker(_) => unreachable!(),
        }
    }

    /// Test and debit a single reservation against the same player ledger.
    pub fn try_pay(
        &mut self,
        node: Option<TechNodeId>,
        unit_class: Option<ClassId>,
        sim_world: &mut crate::World,
    ) -> bool {
        if node.is_none() {
            return false;
        }
        let session = self.h.live();
        PlayerEdit::run(
            session.owner,
            session.handle(),
            |edit| {
                let price = Price { node, unit_class };
                if !price.can_afford(edit.world, Some(edit.player), 1) {
                    return false;
                }
                edit.settle(price, Payment::Technology(1.));
                true
            },
            sim_world,
        )
    }
    pub fn pay(
        &mut self,
        node: Option<TechNodeId>,
        unit_class: Option<ClassId>,
        fraction: f32,
        sim_world: &mut crate::World,
    ) {
        if node.is_some() {
            self.settle(Price { node, unit_class }, Payment::Technology(fraction), None, sim_world);
        }
    }

    pub fn refund_technology(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        node: Option<TechNodeId>,
        unit_class: Option<ClassId>,
        fraction: f32,
        sim_world: &mut crate::World,
    ) {
        self.settle(
            Price { node, unit_class },
            Payment::Refund { fraction, improvement: None },
            Some(owner),
            sim_world,
        );
    }

    /// The node and the cost scale of an improvement at its queued level (`PayImprovement`'s
    /// and `RefundImprovement`'s start), or None.
    #[cfg(test)]
    fn improvement_scale(&mut self, order: Order) -> Option<(TechNodeId, f32)> {
        #[cfg(test)]
        if matches!(&self.backing, PlayerBacking::Test { .. }) {
            let class = self.h.class(order.unit_type)?;
            if !class.improvements {
                return None;
            }
            let node = self.h.node(class.tech?)?;
            let scale = self.offer(order).map_or(-0.0, |o| o.improvement.factor * o.level as f32);
            return Some((node, scale));
        }
        self.h.live().read(improvement::Charge(order))
    }

    #[cfg(test)]
    pub(super) fn pay_class_improvement(
        &mut self,
        class: crate::ids::UnitClassHandle,
        kind: EEImprovementKind,
        sim_world: &mut crate::World,
    ) -> Option<ClassId> {
        let session = self.h.live();
        PlayerEdit::run(session.owner, session.handle(), |edit| edit.pay_class(class, kind), sim_world)
    }

    pub fn pay_improvement(&mut self, order: Order, sim_world: &mut crate::World) {
        if let PlayerBacking::World(player) = self.backing {
            PlayerEdit::run(self.h.live().owner, player, |edit| edit.pay_order(order), sim_world);
            #[cfg(test)]
            return;
        }
        #[cfg(test)]
        if let Some((node, scale)) = self.improvement_scale(order) {
            self.settle(Price { node: Some(node), unit_class: None }, Payment::Improvement(scale), None, sim_world);
        }
    }

    #[cfg(test)]
    pub fn refund_improvement(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        order: Order,
        fraction: f32,
        sim_world: &mut crate::World,
    ) {
        let Some((node, scale)) = self.improvement_scale(order) else { return };
        self.settle(
            Price { node: Some(node), unit_class: None },
            Payment::Refund { fraction, improvement: Some(scale) },
            Some(owner),
            sim_world,
        );
    }

    // ---- the improvements
    #[cfg(test)]
    fn progress(&mut self, order: Order) -> Option<(i32, i32)> {
        #[cfg(test)]
        if matches!(&self.backing, PlayerBacking::Test { .. }) {
            let base = self.h.level(order)?;
            return Some(self.queued_ref(|q| {
                let queue = q.map.get(&order.unit_type).map_or(&[][..], |entry| entry.1.as_slice());
                order.progress(base, queue)
            }));
        }
        self.h.live().read(improvement::Progress(order))
    }

    /// Include the running upgrade in the level but skip it in CountQueued.
    #[cfg(test)]
    pub fn level(&mut self, order: Order) -> i32 {
        self.progress(order).map_or(-1, |(level, _)| level)
    }

    #[cfg(test)]
    pub fn count_queued(&mut self, order: Order) -> i32 {
        self.progress(order).map_or(0, |(_, count)| count)
    }

    #[cfg(test)]
    fn offer(&mut self, order: Order) -> Option<Offer> {
        #[cfg(test)]
        if matches!(&self.backing, PlayerBacking::Test { .. }) {
            let unit_type = order.unit_type;
            let class = self.h.class(unit_type)?;
            let tech = class.tech?;
            let improvement = self.h.improvement(order)?;
            let queue = self.queued_ref(|q| q.map.get(&unit_type).map(|e| e.1.clone()).unwrap_or_default());
            let (level, _) = order.progress(improvement.level, &queue);
            let points = queue.into_iter().fold(improvement.total, |total, kind| {
                total.wrapping_add(self.h.queued_cost(Order { unit_type, kind }))
            });
            return Some(Offer { class: class.handle?, tech, improvement, level, points });
        }
        self.h.live().read(order)
    }

    #[cfg(test)]
    pub fn can_improve(&mut self, order: Order) -> bool {
        self.offer(order).as_ref().is_some_and(Offer::can_improve)
    }

    #[cfg(test)]
    pub fn can_buy(&mut self, order: Order, reason: &mut Option<Rejection>) -> bool {
        self.purchase_class(order, reason).is_some()
    }

    #[cfg(test)]
    fn purchase_class(&mut self, order: Order, reason: &mut Option<Rejection>) -> Option<crate::ids::UnitClassHandle> {
        let result = match &self.backing {
            PlayerBacking::World(_) => self.h.live().read(improvement::CheckBuy(order)),
            #[cfg(test)]
            PlayerBacking::Test { .. } => {
                let offer = self.offer(order)?;
                offer.can_buy(|tech, scale| {
                    let node = self.h.node(tech);
                    self.can_afford_scaled(node, None, scale, 1)
                })
            }
            #[cfg(not(test))]
            PlayerBacking::_Marker(_) => unreachable!(),
        };
        result.unwrap_or_else(|why| {
            *reason = Some(why);
            None
        })
    }

    #[cfg(test)]
    pub fn is_improvement_maxed(&mut self, order: Order) -> bool {
        self.offer(order).as_ref().is_none_or(Offer::maxed)
    }

    /// `QueueImprovement`: when it can be bought, paid (unless already) and queued at the back or the front.
    #[cfg(test)]
    pub fn queue_improvement(
        &mut self,
        order: Order,
        front: bool,
        charge: Option<&dyn crate::world::game_hooks::GameWorld>,
        sim_world: &mut crate::World,
    ) {
        if let (PlayerBacking::World(player), None) = (&self.backing, charge) {
            return PlayerEdit::run(
                self.h.live().owner,
                *player,
                |edit| edit.enqueue_if_available(order, front),
                sim_world,
            );
        }
        if self.purchase_class(order, &mut None).is_none() {
            return;
        }
        if let Some(owner) = charge {
            self.h.pay_upgrade(owner, order);
        }
        self.queued_mut(|q| order.enqueue(q, front), sim_world);
    }

    /// `RemoveQueuedImprovement`: the first queued `improvement` (past the running one with `not_running`) dropped and
    /// refunded; the timer stopped when it was the running one, the entry erased when empty.
    #[cfg(test)]
    pub fn remove_queued(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        order: Order,
        not_running: bool,
        sim_world: &mut crate::World,
    ) {
        if let PlayerBacking::World(player) = self.backing {
            // A caller may explicitly direct the refund to another session.
            // Keep that split path in its original order.
            if std::ptr::addr_eq(self.h.live().owner, owner) {
                return PlayerEdit::run(owner, player, |edit| edit.cancel(order, not_running), sim_world);
            }
        }
        let Some(at) = self.queued_mut(|queue| order.remove(queue, not_running), sim_world) else { return };
        self.refund_improvement(owner, order, 1.0, sim_world);
        self.queued_mut(|queue| order.finish_removal(queue, at), sim_world);
    }

    /// `AdvanceImprovement`: the queue's first improvement started when it can be done (instantly with instant build,
    /// else the world's time for its level); true when the queue is empty.
    #[cfg(test)]
    pub fn advance(&mut self, unit_type: ClassId, sim_world: &mut crate::World) -> bool {
        match &self.backing {
            PlayerBacking::World(player) => {
                match PlayerEdit::run(self.h.live().owner, *player, |edit| edit.advance(unit_type), sim_world) {
                    improvement::Advance::Missing => false,
                    improvement::Advance::Empty => true,
                    improvement::Advance::Started => false,
                }
            }
            #[cfg(test)]
            PlayerBacking::Test { .. } => {
                let Some(first) = self.queued_ref(|q| q.map.get(&unit_type).map(|e| e.1.first().copied())) else {
                    return false;
                };
                let Some(kind) = first.filter(|_| self.h.class(unit_type).is_some()) else { return true };
                let order = Order { unit_type, kind };
                if !self.can_improve(order) {
                    return false;
                }
                let time = if self.fields_ref(|f| f.instant_build) {
                    1.0
                } else {
                    let second = self.h.level(order) != Some(1);
                    self.h.improvement_time(kind, second) as f32
                };
                self.queued_mut(|q| q.entry(unit_type).0 = time, sim_world);
                if self.h.local() {
                    self.h.refresh_group();
                }
                false
            }
            #[cfg(not(test))]
            PlayerBacking::_Marker(_) => unreachable!(),
        }
    }

    /// `RepairPointers`' requeue: each entry's improvements queued again (already paid), an entry left empty erased.
    #[cfg(test)]
    fn requeue(&mut self, sim_world: &mut crate::World) {
        let keys: Vec<ClassId> = self.queued_mut(|q| q.map.keys().copied().collect(), sim_world);
        for key in keys {
            let Some(list) = self.queued_mut(|q| q.map.get_mut(&key).map(|e| std::mem::take(&mut e.1)), sim_world)
            else {
                continue;
            };
            for kind in list {
                let order = Order { unit_type: key, kind };
                if self.offer(order).as_ref().is_some_and(Offer::can_resume) {
                    self.queued_mut(|q| order.enqueue(q, false), sim_world);
                }
            }
            self.queued_mut(
                |q| {
                    if q.map.get(&key).is_some_and(|e| e.1.is_empty()) {
                        q.map.remove(&key);
                    }
                },
                sim_world,
            );
        }
    }
}

// ---- the saved game's queue (player_save.rs's QUEUED operations) and the tick's walk
/// `FSLoadVector<unsigned long>` into `list`: the size, then each element, up to the first read error or a number
/// that names no improvement.
pub fn load_list(list: &mut Vec<EEImprovementKind>, file: &mut impl SaveIo) -> i32 {
    let mut size = 0;
    let mut result = file.read_ulong(&mut size);
    let mut element = 0;
    for _ in 0..size {
        if result != 0 {
            break;
        }
        result = file.read_ulong(&mut element);
        if result == 0 {
            match EEImprovementKind::from_id(element) {
                Some(kind) => list.push(kind),
                None => result = ee_base::fs::Error::Failed.code(),
            }
        }
    }
    result
}

/// `FSSaveVector<unsigned long>`: the size, then each element until a write fails.
pub fn save_list(list: &[EEImprovementKind], file: &mut impl SaveIo) -> i32 {
    let mut result = file.write_ulong(list.len() as u32);
    for &x in list {
        if result != 0 {
            break;
        }
        result = file.write_ulong(x as u32);
    }
    result
}

// ---- the game's inputs
/// Game-owned inputs for the player. Every method finishes before the
/// simulation borrows another player, unit or upgrade record.
#[derive(Clone, Copy, Debug, Default)]
pub struct PlayState {
    pub loading: bool,
    pub game_screen: bool,
    pub clearing: bool,
    pub shutdown: bool,
}

pub(super) struct CurrentPlay;
impl PlayerQuery for CurrentPlay {
    type Output = PlayState;
    fn read(self, world: &crate::World, _: Option<PlayerHandle>) -> PlayState {
        let view = crate::world::WorldView::from_world(world);
        PlayState {
            loading: view.as_ref().map_or(world.native_restore, |w| w.loading_saved_game()),
            game_screen: view.as_ref().is_some_and(|w| w.game_screen_active()),
            clearing: view.as_ref().is_some_and(|w| w.clearing()),
            shutdown: world.shared.shutting_down(),
        }
    }
}

pub(super) struct PlayerSounds;
impl PlayerQuery for PlayerSounds {
    type Output = std::sync::Arc<super::audio::Sounds>;
    fn read(self, world: &crate::World, _: Option<PlayerHandle>) -> Self::Output {
        world.shared.sounds.clone()
    }
}

pub(super) struct WonderFactors(pub ClassId);
impl PlayerQuery for WonderFactors {
    type Output = (f32, f32);
    fn read(self, world: &crate::World, _: Option<PlayerHandle>) -> Self::Output {
        let factor = super::player_civ::variant_factor(world, self.0);
        let row = ee_data::world_constants::EEWorldConstant::kWorldWonderHitPointBonus;
        (factor, world.data.entry(row as u32).float_value)
    }
}

#[test]
fn improvement_times_follow_the_player_session() {
    use ee_data::tables::SimulationData;
    use ee_data::world_constants::EEWorldConstant;

    fn session(first: i32, second: u32) -> crate::World {
        let index = EEWorldConstant::kWorldImprovementTimeAreaEffect as usize + 2;
        let mut rows = vec![ee_data::tables::EeDataWorldEntry::default(); index + 1];
        rows[index].long_value = first;
        rows[index].long_value2 = second;
        let mut world = crate::World::new();
        world.install_data(SimulationData { world_entries: rows, ..Default::default() }.into());
        world
    }

    let kind = EEImprovementKind::kImprovementArrowArmor;
    let first = session(7, 13);
    let second = session(21, 34);
    assert_eq!(improvement::duration(&first, kind, false), 7);
    assert_eq!(improvement::duration(&second, kind, true), 34);
    assert_eq!(improvement::duration(&second, kind, false), 21);
    assert_eq!(improvement::duration(&first, kind, true), 13);
}

#[test]
fn player_presentations_follow_their_own_world() {
    use std::sync::Arc;
    let first = crate::World::new();
    let second = crate::World::new();
    assert!(Arc::ptr_eq(&PlayerSounds.read(&first, None), &first.shared.sounds));
    assert!(!Arc::ptr_eq(&PlayerSounds.read(&first, None), &second.shared.sounds));
}

/// A registered handle addresses the allocation, including an unplaced
/// player. A slot lookup requires an installed player. During
/// reload a registered player can still be waiting for its slot.
#[derive(Clone, Copy)]
pub enum PlayerLookup {
    Handle(Option<PlayerHandle>),
    SlotOf(Option<PlayerHandle>),
    Roster(super::player_units::Roster),
}

impl From<super::player_units::Roster> for PlayerLookup {
    fn from(roster: super::player_units::Roster) -> Self {
        Self::Roster(roster)
    }
}

impl From<PlayerHandle> for PlayerLookup {
    fn from(handle: PlayerHandle) -> Self {
        Self::Handle(Some(handle))
    }
}

impl From<Option<PlayerHandle>> for PlayerLookup {
    fn from(handle: Option<PlayerHandle>) -> Self {
        Self::Handle(handle)
    }
}

impl PlayerLookup {
    fn missing(self) -> bool {
        matches!(self, Self::Handle(None) | Self::SlotOf(None))
    }

    fn get(self, world: &crate::World) -> Option<&crate::world::Player> {
        match self {
            Self::Handle(h) => world.player_by_handle(h),
            Self::Roster(source) => world.player_by_handle(source.resolve_key(world)),
            Self::SlotOf(h) => world.player(world.player_id_of_addr(h)?),
        }
    }

    fn get_mut(self, world: &mut crate::World) -> Option<&mut crate::world::Player> {
        match self {
            Self::Handle(h) => world.player_by_handle_mut(h),
            Self::Roster(source) => world.player_by_handle_mut(source.resolve_key(world)),
            Self::SlotOf(h) => world.player_mut(world.player_id_of_addr(h)?),
        }
    }
}

/// Project a live player from `world`.
pub fn with_player_in<R>(
    world: &crate::World,
    player: impl Into<PlayerLookup>,
    f: impl FnOnce(&crate::world::Player) -> R,
) -> Option<R> {
    let key = player.into();
    if key.missing() {
        return None;
    }
    key.get(world).map(f)
}

/// Update a live player in `world` through the same allocation or slot selection as `with_player_in`.
pub fn with_player_mut_in<R>(
    world: &mut crate::World,
    player: impl Into<PlayerLookup>,
    f: impl FnOnce(&mut crate::world::Player) -> R,
) -> Option<R> {
    let key = player.into();
    if key.missing() {
        return None;
    }
    key.get_mut(world).map(f)
}

/// Optional simulation callers have no player before a slot is assigned.
/// The handle also covers staged players during loading.
pub fn refs_of(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: Option<PlayerHandle>,
) -> Option<EeUnitsPlayerRefs<'_>> {
    Some(EeUnitsPlayerRefs { owner, player: player? })
}

/// Player identity and the session it belongs to. Each operation resolves its own live records.
#[derive(Clone, Copy)]
pub struct EeUnitsPlayerRefs<'a> {
    pub owner: &'a dyn crate::world::game_hooks::GameWorld,
    player: PlayerHandle,
}

/// The published slot can differ from the installed player during load.
/// Keep each view inside the borrow that resolved the participant.
fn with_player_view<R>(
    world: &crate::World,
    player: Option<PlayerHandle>,
    read: impl FnOnce(Option<crate::world::WorldView<'_>>) -> R,
) -> Option<R> {
    let participant = world.player_by_handle(player)?;
    let records =
        crate::world::view::WorldPublication::for_player(Some(crate::world::PlayerView::from_player(participant)));
    Some(read(records.view_in(world)))
}

/// Run a synchronous operation with the player's typed bookkeeping and
/// registered services. No world borrow spans the operation or its callbacks.
pub fn with_ref<'a, R>(r: &EeUnitsPlayerRefs<'a>, body: impl FnOnce(&mut Player<EeUnitsPlayerRefs<'a>>) -> R) -> R {
    let mut h = *r;
    body(&mut Player { h: &mut h, backing: PlayerBacking::World(r.handle()) })
}

impl EeUnitsQueued {
    pub fn erase(&mut self, unit_type: ClassId) {
        self.map.remove(&unit_type);
    }

    pub fn move_improvements(&mut self, from: ClassId, to: ClassId) {
        if let Some(entry) = self.map.remove(&from) {
            self.map.insert(to, entry);
        }
    }

    /// The improvement the unit type works on, if any.
    pub fn first_improvement(&self, unit_type: ClassId) -> Option<EEImprovementKind> {
        self.map.get(&unit_type).and_then(|entry| entry.1.first()).copied()
    }
}

/// The portrait's progress of unit type `a` (its timer; 0 without an entry).
pub fn queued_timer(q: &EeUnitsQueued, a: ClassId) -> f32 {
    q.map.get(&a).map_or(0.0, |e| e.0)
}

/// TEST ONLY: the capture's digest of a queue (PLST): FNV-1a 64 of the count, then per entry its key, timer, count and
/// improvements as words.
pub fn queued_digest(q: &EeUnitsQueued) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    let mut word = |w: u32| {
        for b in w.to_le_bytes() {
            h = (h ^ u64::from(b)).wrapping_mul(0x100000001b3);
        }
    };
    word(q.map.len() as u32);
    for (&key, (time, list)) in &q.map {
        word(key.raw().into());
        word(time.to_bits());
        word(list.len() as u32);
        for &x in list {
            word(x as u32);
        }
    }
    h
}

/// Recorders own their players and must never access a live world.
#[cfg(test)]
pub(crate) struct UnusedWorld;
#[cfg(test)]
impl crate::world::game_hooks::GameWorld for UnusedWorld {
    fn read(&self, _: &'static std::panic::Location<'static>, _: &mut dyn FnMut(&crate::World)) {
        unreachable!()
    }
    fn write(&self, _: &'static std::panic::Location<'static>, _: &mut dyn FnMut(&mut crate::World)) {
        unreachable!()
    }
}

#[cfg(test)]
#[path = "player_tests.rs"]
mod tests;
