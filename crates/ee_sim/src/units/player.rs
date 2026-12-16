//! The player's economy and improvements (`EEPlayer`, EEPlayer.cpp): the members the C++ class kept after the saved
//! record (`EeUnitsPlayerFields`, a record `EEPlayer` derives from: their C++ names and types, so every reader, the
//! classic AI's among them, is unchanged), the queued improvements by unit type as a Rust map the record points to
//! (`mQueued`), and the decisions over them as the C++ bodies in their order over one host ([`PlayerHost`], the
//! C++ `EEPlayerHost`'s operations):
//!
//! - the costs: `CanAffordScaled`, `CanAffordSingleResource` (one resource, or iron and gold together with the
//!   metallurgy power, and the required statistic), `CanAfford`, `CanAffordTechnology`, `CanProduce` (the
//!   population, the teleporter and the hero limits, the cost, a researched producer), `Pay`, `PayImprovement`,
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

#![allow(non_snake_case)]
#![allow(clippy::unnecessary_cast)]

use crate::tech::nodes::BoundTree;
use std::ffi::c_void;

pub use crate::world::player_fields::{EeUnitsPlayerFields, EeUnitsQueued};

use crate::units::player_save::EeUnitsPlayerSaved;
#[cfg(test)]
use crate::units::player_stats::EeUnitsPlayerStats;
use crate::units::save_prim::SaveIo;

/// `kTributeFee`
pub const EE_UNITS_PLAYER_TRIBUTE_FEE: f32 = 0.4;
/// `kNoUnitClass`
pub const EE_UNITS_PLAYER_NO_UNIT_CLASS: u32 = 0xffff_ffff;
const GOLD: i32 = 5;
const IRON: i32 = 6;

/// `Reset`'s stores into the record (the queue untouched).
pub fn reset_fields(r: &mut EeUnitsPlayerFields, starting_citizens: i32, mining_limit: i32) {
    r.mConversionFactor = 1.0;
    r.mNumHeroes = 0;
    r.mHeroLimit = 1;
    r.mNumHeroesInProduction = 0;
    r.mTributeFee = EE_UNITS_PLAYER_TRIBUTE_FEE;
    r.mShareBonus = 0;
    r.mPopulationLimitBonus = 0;
    r.mBB44 = false;
    r.mInstantBuild = false;
    r.mJITManufacturing = false;
    r.mLAF0 = 0;
    r.mHealsUnits = false;
    r.mMaxStartingCitizens = starting_citizens;
    r.mMiningLimit = mining_limit;
    r.mAreaConversion = false;
    r.mBehindFirewall = false;
    r.mBB42 = false;
    r.mShiftMode = false;
    r.mLastAcknowledgementTime = 0;
    r.mLastAcknowledgedGroup = 0;
    r.mEarthquakeShaken = false;
    r.mNumTeleporters = 0;
    r.mDamageFrom = [0; 17];
    r.mNumAttacks = 0;
    r.mHackUnitClass = EE_UNITS_PLAYER_NO_UNIT_CLASS;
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

    fn node(&mut self, tech: i32) -> u64 {
        self.live().read(PlayerNode(tech)).map_or(0, crate::ids::TechNodeId::to_raw)
    }
    fn node_info(&mut self, node: u64) -> Node {
        crate::ids::TechNodeId::from_raw(node).and_then(|id| self.live().read(NodeInfo(id))).unwrap_or_default()
    }
    fn node_class(&mut self, node: u64, index: usize) -> i32 {
        self.live().read(NodeClass(crate::ids::TechNodeId::from_raw(node).expect("live node"), index))
    }
    #[cfg(test)]
    fn available(&mut self, node: u64) -> bool {
        self.live().read(NodeAvailable(crate::ids::TechNodeId::from_raw(node).expect("live node")))
    }
    /// Grant the unit's technology temporarily. Availability and research
    /// can change both the unit and the player's tree, so each subsequent
    /// phase starts with current records.
    fn unit_technology(&mut self, owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) {
        let player = self.live().player as u64;
        let mut phase = UnitGrant::Begin;
        let source = super::unit_queries::UnitQueries { unit, class: 0 };
        while let Some((tree, action)) = source.inspect_target_for(owner, |target| phase.next(target, player)) {
            match action {
                GrantAction::Enable(tech) => {
                    tree.walk_in(owner).set_node_available(tech, true);
                }
                GrantAction::Research(tech) => {
                    tree.walk_in(owner).research(tech, None);
                }
                GrantAction::Disable(tech) => {
                    tree.walk_in(owner).set_node_available(tech, false);
                }
            };
            if matches!(phase, UnitGrant::Done) {
                break;
            }
        }
    }
    #[cfg(test)]
    fn allow(&mut self, tech: i64, on: bool) {
        panic!("unexpected tech change {tech} {on}");
    }
    #[cfg(test)]
    fn obsolete(&mut self, tech: i64) -> bool {
        panic!("unexpected settlement check {tech}");
    }
    #[cfg(test)]
    fn citizen_contains(&mut self, unit_type: u32) -> bool {
        panic!("unexpected citizen check {unit_type}");
    }
    #[cfg(test)]
    fn cost(&mut self, node: u64, resource: i32, unit_class: i32) -> i32 {
        panic!("missing cost {node} {resource} {unit_class}")
    }
    #[cfg(test)]
    fn scale_cost(&mut self, cost: i32) -> i32 {
        panic!("missing cost scale {cost}")
    }
    #[cfg(test)]
    fn civ_power(&mut self, power: i32) -> bool {
        panic!("missing test civilization power {power}")
    }
    #[cfg(test)]
    fn take(&mut self, resource: i32, amount: i32) {
        panic!("unexpected resource debit {resource} {amount}");
    }
    #[cfg(test)]
    fn add(&mut self, resource: i32, amount: i32) {
        panic!("unexpected resource credit {resource} {amount}");
    }
    #[cfg(test)]
    fn lower_stat(&mut self, series: i32, value: i32) {
        panic!("unexpected statistic debit {series} {value}");
    }

    /// Simulation-only test doubles can override the operations they exercise.
    #[cfg(test)]
    fn live(&self) -> &EeUnitsPlayerRefs<'_> {
        panic!("test requested a live player")
    }
    #[cfg(not(test))]
    fn live(&self) -> &EeUnitsPlayerRefs<'_>;
    fn request_sharing(&mut self, owner: &dyn crate::world::game_hooks::GameWorld, other: u64, add: bool) {
        let h = self.live();
        if let Some(refs) = refs_of(owner, h.resolve(other)) {
            with_ref(&refs, |p| p.sight_sharer(owner, h.player as u64, add));
        }
    }
    fn complex_sight(&mut self, session: &dyn crate::world::game_hooks::GameWorld, unit: u64, on: bool) {
        #[cfg(not(test))]
        {
            super::unit_calls::game::sight_here_in(session, unit, on);
        }
        #[cfg(test)]
        {
            let _ = session;
            panic!("unexpected complex sight {unit} {on}");
        }
    }
    fn local(&self) -> bool {
        #[cfg(not(test))]
        {
            let player = self.live().player as u64;
            self.live().read(CurrentPlayer) == Some(player)
        }
        #[cfg(test)]
        panic!("test did not provide a local player");
    }
    fn play_state(&mut self) -> PlayState {
        self.live().read(CurrentPlay)
    }
    #[cfg(test)]
    fn refresh_group(&mut self) {
        if let Some(ui) = self.live().read(GroupRefresh) {
            ui.refresh_group();
        }
    }
    #[cfg(test)]
    fn play_slavery_sound(&mut self) {
        let sounds = self.live().read(PlayerSounds);
        let sound = sounds.handle(crate::game_ids::EESoundID::kSoundSlavery as u32);
        sounds.play(self.live().owner, sound, super::audio::Playback::Once([1., 0., 1.]));
    }
    #[cfg(test)]
    fn foundation(&mut self, unit: u64) -> bool {
        super::player_units::UnitQuery::Unit(unit)
            .read_for(self.live().owner, |world, handle| {
                let u = world.units().get_by_handle(handle)?;
                Some(world.units().get(u.unit.mComplexUnit?)?.complex.mIsFoundation)
            })
            .flatten()
            .unwrap_or(false)
    }
    /// A level edit returns the old and new maximum only when hit points
    /// need a second pass through the unit callbacks.
    fn change_level(&mut self, unit_type: i32, improvement: i32, delta: i32) -> Option<(i32, i32)> {
        let session = self.live();
        let order = Order { unit_type: u32::try_from(unit_type).ok()?, index: improvement };
        PlayerEdit::run(session.owner, session.player as u64, |edit| edit.change_level(order, delta))
    }
    #[cfg(test)]
    fn share_bonus(&mut self, remove: bool) {
        panic!("unexpected share bonus {remove}");
    }
    #[cfg(test)]
    fn wonder_factors(&mut self, unit_type: i64) -> (f32, f32) {
        self.live().read(WonderFactors(unit_type as u32))
    }
    #[cfg(test)]
    fn upgrade_hit_points(&mut self, index: usize, value: f32) {
        panic!("unexpected upgrade {index} {value}");
    }
    fn class(&mut self, t: i64) -> Option<Class> {
        self.live().read(super::player_upgrades::ClassAt(t as usize))
    }
    fn upgrade_values(&mut self, t: i32) -> Option<[i32; 4]> {
        self.live().read(super::player_upgrades::UpgradeStats(t as usize))
    }
    #[cfg(test)]
    fn upgrade_type(&mut self, slot: usize) -> Option<Option<u32>> {
        self.live().read(super::player_upgrades::UpgradeAt(slot))
    }
    fn population_limit(&mut self, owner: &dyn crate::world::game_hooks::GameWorld) -> i32 {
        #[cfg(not(test))]
        return self.live().population_limit(owner);
        #[cfg(test)]
        {
            let _ = owner;
            panic!("missing population limit")
        }
    }
    fn extra_population(&mut self, _: i64) -> i32 {
        1
    }
    fn hero_count(&mut self, owner: &dyn crate::world::game_hooks::GameWorld, living: bool, requests: bool) -> i32 {
        #[cfg(not(test))]
        return self.live().hero_count(owner, living, requests);
        #[cfg(test)]
        {
            let _ = owner;
            panic!("missing hero count {living} {requests}")
        }
    }
    fn can_afford(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        node: u64,
        unit_type: i32,
        count: i32,
    ) -> bool {
        #[cfg(not(test))]
        return self.live().can_afford(owner, node, unit_type, count);
        #[cfg(test)]
        {
            let _ = owner;
            panic!("missing affordability {node} {unit_type} {count}")
        }
    }
    #[cfg(test)]
    fn level(&mut self, t: u32, index: i32) -> Option<i32> {
        panic!("unexpected level {t} {index}")
    }
    #[cfg(test)]
    fn improvement(&mut self, t: u32, index: i32) -> Option<Improvement> {
        panic!("unexpected improvement {t} {index}")
    }
    #[cfg(test)]
    fn queued_cost(&mut self, _: u32, index: i32) -> i32 {
        super::improve::cost(index)
    }
    #[cfg(test)]
    fn improvement_time(&mut self, index: u32, second: bool) -> i32 {
        panic!("unexpected improvement time {index} {second}")
    }
    #[cfg(test)]
    fn pay_upgrade(&mut self, _: &dyn crate::world::game_hooks::GameWorld, t: u32, index: i32) {
        panic!("unexpected payment {t} {index}");
    }
    fn produce(&mut self, owner: &dyn crate::world::game_hooks::GameWorld, source: u64, made: usize) -> bool {
        let source = super::unit_queries::UnitQueries { unit: source, class: 0 };
        let Some(production) = source.inspect_target_for(owner, |target| target.production(made)) else {
            return false;
        };
        #[cfg(not(test))]
        return super::uc_produce::produce_unit(
            &mut super::uc_body::game::Game::for_owner(owner),
            production.producer_class,
            production.producer,
            production.product_class,
            false,
        );
        #[cfg(test)]
        panic!("unexpected production {production:?}");
    }
    #[cfg(test)]
    fn unit_node(&mut self, unit: u64) -> u64 {
        panic!("unexpected unit technology lookup {unit}")
    }

    /// Scenario games ignore the normal hero cap.
    fn is_scenario_game(&self) -> bool {
        self.live().read(Scenario)
    }

    #[cfg(test)]
    fn next_unit(&mut self, previous: u64) -> u64 {
        panic!("missing test unit chain after {previous}");
    }
    #[cfg(test)]
    fn player_count(&mut self) -> u32 {
        self.live().read(super::player_views::Players)
    }
    #[cfg(test)]
    fn player_id(&mut self) -> u32 {
        self.live().owner.inspect(|w| with_player_in(w, self.live().player as u64, |pl| pl.raw_id())).unwrap_or(0)
    }
    #[cfg(test)]
    fn player_at(&mut self, index: u32) -> u64 {
        self.live().read(super::player_views::PlayerAt(index))
    }
    #[cfg(test)]
    fn counts_death(&mut self, unit: u64) -> bool {
        self.unit_info(unit).complex != 0
    }
    #[cfg(test)]
    fn pending_population(&mut self) -> i32 {
        panic!("no pending queue")
    }
    #[cfg(test)]
    fn set_contains(&mut self, set: i32, t: u32) -> bool {
        self.live().read(super::player_views::InSet(set, t))
    }
    #[cfg(test)]
    fn container_category(&mut self, unit: u64) -> i32 {
        panic!("no container category for {unit}");
    }
    /// Draw exactly once per matching producer. Release the world before
    /// advancing the stream, since its trace observer may reenter the game.
    fn next_producer(&mut self, previous: u64, producer: u32) -> Option<(u64, f32)> {
        let (unit, stream) = self.live().read(super::player_units::NextProducer { previous, producer })?;
        Some((unit, stream.generate()))
    }
    /// Snapshot of unit `unit` for player bookkeeping.
    fn unit_info(&mut self, _unit: u64) -> crate::units::player_units::EeUnitsPlayerUnit {
        crate::units::player_units::EeUnitsPlayerUnit::default()
    }
    /// Resolve one link and its bookkeeping record. The next link must be read
    /// after any intervening callback that could change the owner's unit list.
    #[cfg(test)]
    fn next_unit_info(&mut self, previous: u64) -> Option<(u64, crate::units::player_units::EeUnitsPlayerUnit)> {
        let unit = self.next_unit(previous);
        (unit != 0).then(|| (unit, self.unit_info(unit)))
    }
    #[cfg(not(test))]
    fn improved_units(&mut self, unit_type: u32) -> Vec<(u64, super::player_units::EeUnitsPlayerUnit)>;
    #[cfg(test)]
    fn improved_units(&mut self, unit_type: u32) -> Vec<(u64, super::player_units::EeUnitsPlayerUnit)> {
        let mut units = Vec::new();
        let mut previous = 0;
        while let Some((x, u)) = self.next_unit_info(previous) {
            previous = x;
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

/// Economic and production data copied under one tech store borrow.
#[derive(Clone, Copy, Debug, Default)]
pub struct Node {
    makes_unit: bool,
    pub(crate) unit_class: i64,
    cost_resource: i32,
    required_statistic: i32,
    required_value: i32,
    pub(crate) kind: i32,
    unit_classes: i64,
    researched: bool,
}
#[cfg(test)]
impl Node {
    pub(crate) fn for_test(kind: i32, unit_class: i64) -> Self {
        Self { kind, unit_class, ..Default::default() }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Class {
    pub(crate) handle: u64,
    pub(crate) tech: i32,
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
    World(u64),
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
        Self { gold: saved.mResourceCaps[GOLD as usize], iron: saved.mResourceCaps[IRON as usize] }
    }

    fn covers(&self, cost: i32) -> bool {
        self.gold.wrapping_add(self.iron) >= cost
    }
}

#[path = "player_improvement.rs"]
mod improvement;
use improvement::{Offer, Order};

/// A live player and the world it belongs to, borrowed until the next callback.
pub struct PlayerEdit<'w> {
    pub(super) world: &'w mut crate::World,
    pub(super) player: u64,
}
impl PlayerEdit<'_> {
    pub(super) fn run<R>(
        owner: &dyn crate::world::game_hooks::GameWorld,
        player: u64,
        edit: impl FnOnce(&mut PlayerEdit<'_>) -> R,
    ) -> R {
        owner.update(|world| edit(&mut PlayerEdit { world, player }))
    }
}

#[path = "player_payment.rs"]
mod payment;

/// Resolve the pre-decision technology ID before evaluating either price path.
pub(super) struct AffordQuote {
    pub node: u64,
    pub unit_class: i32,
    pub count: i32,
}
impl PlayerQuery for AffordQuote {
    type Output = (i32, bool);
    fn read(self, world: &crate::World, player: u64) -> Self::Output {
        let Self { node, unit_class, count } = self;
        let id = super::player_econ::technology_id(world, node);
        let price = Price { node, unit_class };
        let allowed = node != 0 && payment::PriceCheck { price, check: Afford::Either, count }.read(world, player);
        (id, allowed)
    }
}

#[cfg(test)]
use payment::TestAccount;
use payment::{Account, Afford, Payment, Price};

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
        self.fields_ref(|fl| f(&fl.mQueued))
    }
    fn queued_mut<R>(&mut self, f: impl FnOnce(&mut EeUnitsQueued) -> R) -> R {
        match &self.backing {
            PlayerBacking::World(player) => PlayerEdit::run(self.h.live().owner, *player, |edit| f(edit.queue())),
            #[cfg(test)]
            PlayerBacking::Test { fields, .. } => f(&mut fields.borrow_mut().mQueued),
            #[cfg(not(test))]
            PlayerBacking::_Marker(_) => unreachable!(),
        }
    }
    fn tech_of(&mut self, unit_type: i64) -> (Option<Class>, i32) {
        let class = self.h.class(unit_type);
        let tech = class.map_or(crate::tech::tree::TECH_NONE, |c| c.tech);
        (class, tech)
    }

    fn check_price(&mut self, price: Price, count: i32, check: Afford) -> bool {
        if price.node == 0 {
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

    pub fn can_afford_scaled(&mut self, node: u64, unit_class: i32, scale: f32, count: i32) -> bool {
        self.check_price(Price { node, unit_class }, count, Afford::Scaled(scale))
    }

    pub fn can_afford_single(&mut self, node: u64, unit_class: i32, count: i32) -> bool {
        self.check_price(Price { node, unit_class }, count, Afford::Single)
    }

    pub fn can_afford(&mut self, node: u64, unit_class: i32, count: i32) -> bool {
        self.check_price(Price { node, unit_class }, count, Afford::Either)
    }

    fn production_count(&mut self, count: ProductionCount) -> i32 {
        #[cfg(test)]
        if let PlayerBacking::Test { fields, saved, .. } = &self.backing {
            return match count {
                ProductionCount::Population => saved.borrow().mPopulationCount,
                ProductionCount::Teleporters => fields.borrow().mNumTeleporters,
                ProductionCount::HeroLimit => fields.borrow().mHeroLimit,
            };
        }
        self.h.live().read(count)
    }

    /// `EEPlayer::CanProduce`: an available node; a unit within the population limit (the computer player's extra),
    /// one teleporter, the hero limit by `wonder_mode`; the cost when `check_cost` (the virtual `CanAfford`); a
    /// researched unit class to make it.
    pub fn can_produce(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        (tech, unit_class, count): (i32, i32, i32),
        check_cost: bool,
        wonder_mode: i32,
        reason: &mut Option<Rejection>,
    ) -> bool {
        let Candidate { node, info: n, class, population } = match &self.backing {
            PlayerBacking::World(_) => {
                let Some(candidate) = self.h.live().read(Production(tech)) else { return false };
                candidate
            }
            #[cfg(test)]
            PlayerBacking::Test { saved, .. } => {
                let node = self.h.node(tech);
                if node == 0 || !self.h.available(node) {
                    return false;
                }
                let info = self.h.node_info(node);
                let class = info.makes_unit.then(|| self.h.class(info.unit_class)).flatten();
                Candidate { node, info, class, population: saved.borrow().mPopulationCount }
            }
            #[cfg(not(test))]
            PlayerBacking::_Marker(_) => unreachable!(),
        };
        let mut allowed = true;
        if let Some(class) = class {
            let fits = class.weight == 0
                || {
                    let need = class.population.wrapping_add(population);
                    let extra = self.h.extra_population(n.unit_class);
                    need <= extra.wrapping_add(self.h.population_limit(owner))
                }
                || (self.production_count(ProductionCount::Population)
                    == (self.h.population_limit(owner)).wrapping_sub(1)
                    && {
                        let need = class.population.wrapping_add(self.production_count(ProductionCount::Population));
                        let extra = self.h.extra_population(n.unit_class);
                        need <= extra.wrapping_add(self.h.population_limit(owner))
                    });
            if fits {
                if class.teleporter {
                    allowed = self.production_count(ProductionCount::Teleporters) < 1;
                    if !allowed {
                        *reason = Some(Rejection::MaximumBuilt);
                    }
                }
                if allowed && class.hero && !self.h.is_scenario_game() && wonder_mode != 0 {
                    let heroes = |me: &mut Self, a: bool, b: bool| me.h.hero_count(owner, a, b);
                    match wonder_mode {
                        3 => allowed = heroes(self, true, true) < self.production_count(ProductionCount::HeroLimit),
                        1 => allowed = heroes(self, false, true) < self.production_count(ProductionCount::HeroLimit),
                        2 => allowed = heroes(self, true, false) < self.production_count(ProductionCount::HeroLimit),
                        _ => {}
                    }
                    if !allowed {
                        *reason = Some(Rejection::HeroLimit);
                    }
                }
            } else {
                allowed = false;
                *reason = Some(Rejection::Population);
            }
        }
        if check_cost && allowed {
            allowed = self.h.can_afford(owner, node, unit_class, count);
            if !allowed {
                *reason = Some(if n.makes_unit { Rejection::Construction } else { Rejection::Research });
            }
        }
        if allowed {
            allowed = n.unit_classes > 0;
            let mut i = n.unit_classes - 1;
            while i >= 0 && !allowed {
                let unit_type = self.h.node_class(node, i as usize);
                let (_, tech) = self.tech_of(i64::from(unit_type));
                let producer = self.h.node(tech);
                allowed = producer != 0 && self.h.node_info(producer).researched;
                i -= 1;
            }
        }
        allowed
    }

    fn settle(&mut self, price: Price, payment: Payment, owner: Option<&dyn crate::world::game_hooks::GameWorld>) {
        match &self.backing {
            PlayerBacking::World(player) => {
                let owner = match owner {
                    Some(owner) => owner,
                    None => self.h.live().owner,
                };
                PlayerEdit::run(owner, *player, |edit| edit.settle(price, payment))
            }
            #[cfg(test)]
            PlayerBacking::Test { .. } => payment.apply(&mut TestAccount { player: self, price }),
            #[cfg(not(test))]
            PlayerBacking::_Marker(_) => unreachable!(),
        }
    }

    pub fn pay(&mut self, node: u64, unit_class: i32, fraction: f32) {
        if node != 0 {
            self.settle(Price { node, unit_class }, Payment::Technology(fraction), None);
        }
    }

    pub fn refund_technology(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        node: u64,
        unit_class: i32,
        fraction: f32,
    ) {
        self.settle(Price { node, unit_class }, Payment::Refund { fraction, improvement: None }, Some(owner));
    }

    /// The node and the cost scale of unit type `unit_type`'s improvement at its queued level (`PayImprovement`'s
    /// and `RefundImprovement`'s start), or None.
    fn improvement_scale(&mut self, unit_type: u32, improvement: i32) -> Option<(u64, f32)> {
        let order = Order { unit_type, index: improvement };
        #[cfg(test)]
        if matches!(&self.backing, PlayerBacking::Test { .. }) {
            let class = self.h.class(i64::from(unit_type))?;
            if !class.improvements || class.tech == crate::tech::tree::TECH_NONE {
                return None;
            }
            let node = self.h.node(class.tech);
            if node == 0 {
                return None;
            }
            let scale = self.offer(order).map_or(-0.0, |o| o.improvement.factor * o.level as f32);
            return Some((node, scale));
        }
        self.h.live().read(improvement::Charge(order))
    }

    pub(super) fn pay_class_improvement(&mut self, class: u64, index: i32) -> u32 {
        let session = self.h.live();
        PlayerEdit::run(session.owner, session.player as u64, |edit| edit.pay_class(class, index))
    }

    pub fn pay_improvement(&mut self, unit_type: u32, improvement: i32) {
        if let PlayerBacking::World(player) = self.backing {
            let order = Order { unit_type, index: improvement };
            return PlayerEdit::run(self.h.live().owner, player, |edit| edit.pay_order(order));
        }
        let Some((node, scale)) = self.improvement_scale(unit_type, improvement) else { return };
        self.settle(Price { node, unit_class: 0 }, Payment::Improvement(scale), None);
    }

    pub fn refund_improvement(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit_type: u32,
        improvement: i32,
        fraction: f32,
    ) {
        let Some((node, scale)) = self.improvement_scale(unit_type, improvement) else { return };
        self.settle(Price { node, unit_class: 0 }, Payment::Refund { fraction, improvement: Some(scale) }, Some(owner));
    }

    // ---- the improvements
    fn progress(&mut self, order: Order) -> Option<(i32, i32)> {
        #[cfg(test)]
        if matches!(&self.backing, PlayerBacking::Test { .. }) {
            let base = self.h.level(order.unit_type, order.index)?;
            return Some(self.queued_ref(|q| {
                let queue = q.map.get(&order.unit_type).map_or(&[][..], |entry| entry.1.as_slice());
                order.progress(base, queue)
            }));
        }
        self.h.live().read(improvement::Progress(order))
    }

    /// Include the running upgrade in the level but skip it in CountQueued.
    pub fn level(&mut self, unit_type: u32, improvement: i32) -> i32 {
        self.progress(Order { unit_type, index: improvement }).map_or(-1, |(level, _)| level)
    }

    pub fn count_queued(&mut self, unit_type: u32, improvement: i32) -> i32 {
        self.progress(Order { unit_type, index: improvement }).map_or(0, |(_, count)| count)
    }

    fn offer(&mut self, order: Order) -> Option<Offer> {
        #[cfg(test)]
        if matches!(&self.backing, PlayerBacking::Test { .. }) {
            let Order { unit_type, index } = order;
            let class = self.h.class(i64::from(unit_type))?;
            let tech = class.tech;
            if tech == crate::tech::tree::TECH_NONE {
                return None;
            }
            let improvement = self.h.improvement(unit_type, index)?;
            let queue = self.queued_ref(|q| q.map.get(&unit_type).map(|e| e.1.clone()).unwrap_or_default());
            let (level, _) = order.progress(improvement.level, &queue);
            let points = queue
                .into_iter()
                .fold(improvement.total, |total, item| total.wrapping_add(self.h.queued_cost(unit_type, item as i32)));
            return Some(Offer { class: class.handle, tech, improvement, level, points });
        }
        self.h.live().read(order)
    }

    pub fn can_improve(&mut self, unit_type: u32, improvement: i32) -> bool {
        self.offer(Order { unit_type, index: improvement }).as_ref().is_some_and(Offer::can_improve)
    }

    pub fn can_buy(&mut self, unit_type: u32, improvement: i32, reason: &mut Option<Rejection>) -> bool {
        self.purchase_class(Order { unit_type, index: improvement }, reason).is_some()
    }

    fn purchase_class(&mut self, order: Order, reason: &mut Option<Rejection>) -> Option<u64> {
        let result = match &self.backing {
            PlayerBacking::World(_) => self.h.live().read(improvement::CheckBuy(order)),
            #[cfg(test)]
            PlayerBacking::Test { .. } => {
                let offer = self.offer(order)?;
                offer.can_buy(|tech, scale| {
                    let node = self.h.node(tech);
                    self.can_afford_scaled(node, 0, scale, 1)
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

    pub fn is_improvement_maxed(&mut self, unit_type: u32, improvement: i32) -> bool {
        self.offer(Order { unit_type, index: improvement }).as_ref().is_none_or(Offer::maxed)
    }

    /// `QueueImprovement`: when it can be bought, paid (unless already) and queued at the back or the front.
    pub fn queue_improvement(
        &mut self,
        unit_type: u32,
        improvement: u32,
        front: bool,
        charge: Option<&dyn crate::world::game_hooks::GameWorld>,
    ) {
        let order = Order { unit_type, index: improvement as i32 };
        if let (PlayerBacking::World(player), None) = (&self.backing, charge) {
            return PlayerEdit::run(self.h.live().owner, *player, |edit| edit.enqueue_if_available(order, front));
        }
        // The quote resolves the payment class. Dispatch payment outside the
        // borrow, then look up the queue again in case that callback changed it.
        let Some(class) = self.purchase_class(order, &mut None) else { return };
        if let Some(owner) = charge {
            #[cfg(not(test))]
            super::player_kind::pay_improvement(owner, self.h.live().player as u64, class, order.index);
            #[cfg(test)]
            {
                let _ = class;
                self.h.pay_upgrade(owner, unit_type, order.index);
            }
        }
        self.queued_mut(|q| order.enqueue(q, front));
    }

    /// `RemoveQueuedImprovement`: the first queued `improvement` (past the running one with `not_running`) dropped and
    /// refunded; the timer stopped when it was the running one, the entry erased when empty.
    pub fn remove_queued(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit_type: u32,
        improvement: i32,
        not_running: bool,
    ) {
        let order = Order { unit_type, index: improvement };
        if let PlayerBacking::World(player) = self.backing {
            // A caller may explicitly direct the refund to another session.
            // Keep that split path in its original order.
            if std::ptr::addr_eq(self.h.live().owner, owner) {
                return PlayerEdit::run(owner, player, |edit| edit.cancel(order, not_running));
            }
        }
        let Some(at) = self.queued_mut(|queue| order.remove(queue, not_running)) else { return };
        self.refund_improvement(owner, unit_type, improvement, 1.0);
        self.queued_mut(|queue| order.finish_removal(queue, at));
    }

    /// `AdvanceImprovement`: the queue's first improvement started when it can be done (instantly with instant build,
    /// else the world's time for its level); true when the queue is empty.
    pub fn advance(&mut self, unit_type: u32) -> bool {
        match &self.backing {
            PlayerBacking::World(player) => {
                match PlayerEdit::run(self.h.live().owner, *player, |edit| edit.advance(unit_type)) {
                    improvement::Advance::Missing => false,
                    improvement::Advance::Empty => true,
                    improvement::Advance::Started(ui) => {
                        if let Some(ui) = ui {
                            ui.refresh_group();
                        }
                        false
                    }
                }
            }
            #[cfg(test)]
            PlayerBacking::Test { .. } => {
                let Some(first) = self.queued_ref(|q| q.map.get(&unit_type).map(|e| e.1.first().copied())) else {
                    return false;
                };
                let Some(improvement) = first.filter(|_| self.h.class(unit_type as i64).is_some()) else { return true };
                if !self.can_improve(unit_type, improvement as i32) {
                    return false;
                }
                let time = if self.fields_ref(|f| f.mInstantBuild) {
                    1.0
                } else {
                    let second = self.h.level(unit_type, improvement as i32) != Some(1);
                    self.h.improvement_time(improvement, second) as f32
                };
                self.queued_mut(|q| q.entry(unit_type).0 = time);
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
    pub fn requeue(&mut self) {
        if let PlayerBacking::World(player) = self.backing {
            return PlayerEdit::run(self.h.live().owner, player, |edit| edit.requeue());
        }
        let keys: Vec<u32> = self.queued_mut(|q| q.map.keys().copied().collect());
        for key in keys {
            let Some(list) = self.queued_mut(|q| q.map.get_mut(&key).map(|e| std::mem::take(&mut e.1))) else {
                continue;
            };
            for improvement in list {
                self.queue_improvement(key, improvement, false, None);
            }
            self.queued_mut(|q| {
                if q.map.get(&key).is_some_and(|e| e.1.is_empty()) {
                    q.map.remove(&key);
                }
            });
        }
    }
}

// ---- the saved game's queue (player_save.rs's QUEUED operations) and the tick's walk
/// `FSLoadVector<unsigned long>` into `list`: the size, then each element read into the last one's value.
pub fn load_list(list: &mut Vec<u32>, file: &mut impl SaveIo) -> i32 {
    let mut size = 0;
    let mut result = file.read_ulong(&mut size);
    let mut element = 0;
    for _ in 0..size {
        result = file.read_ulong(&mut element);
        list.push(element);
    }
    result
}

/// `FSSaveVector<unsigned long>`: the size, then each element until a write fails.
pub fn save_list(list: &[u32], file: &mut impl SaveIo) -> i32 {
    let mut result = file.write_ulong(list.len() as u32);
    for &x in list {
        if result != 0 {
            break;
        }
        result = file.write_ulong(x);
    }
    result
}

// ---- the C ABI
/// Game-owned inputs for the player. Every method finishes before the
/// simulation borrows another player, unit or upgrade record.
#[derive(Clone, Copy, Debug, Default)]
pub struct PlayState {
    pub loading: bool,
    pub game_screen: bool,
    pub clearing: bool,
    pub shutdown: bool,
    pub interface: bool,
}

pub(super) struct CurrentPlay;
impl PlayerQuery for CurrentPlay {
    type Output = PlayState;
    fn read(self, world: &crate::World, _: u64) -> PlayState {
        let view = crate::world::WorldView::from_world(world);
        PlayState {
            loading: view.as_ref().is_some_and(|w| w.loading_saved_game()),
            game_screen: view.as_ref().is_some_and(|w| w.game_screen_active()),
            clearing: view.as_ref().is_some_and(|w| w.clearing()),
            shutdown: world.shared.shutting_down(),
            interface: world.shared.ui.current().is_some(),
        }
    }
}

/// Hold only the endpoint while posting, never a world borrow.
struct GroupRefresh;
impl PlayerQuery for GroupRefresh {
    type Output = Option<std::sync::Arc<crate::world::ui_posts::UiPosts>>;
    fn read(self, world: &crate::World, _: u64) -> Self::Output {
        world.shared.ui.current()
    }
}

impl<H: PlayerHost + ?Sized> Player<'_, H> {
    pub(super) fn free_unit_due(&mut self) -> bool {
        fn tick(saved: &mut EeUnitsPlayerSaved) -> bool {
            saved.mFreeUnitCounter = saved.mFreeUnitCounter.wrapping_add(1);
            saved.mFreeUnitCounter >= saved.mFreeUnitInterval
        }
        use super::player_units::POWER_SLAVERY;
        match &self.backing {
            PlayerBacking::World(p) => PlayerEdit::run(self.h.live().owner, *p, |edit| {
                super::player_civ::has_power_in(edit.world, *p, POWER_SLAVERY)
                    && tick(&mut edit.world.player_by_handle_mut(*p).expect("free unit owner").saved)
            }),
            #[cfg(test)]
            PlayerBacking::Test { saved, .. } => self.h.civ_power(POWER_SLAVERY) && tick(&mut saved.borrow_mut()),
            #[cfg(not(test))]
            PlayerBacking::_Marker(_) => unreachable!(),
        }
    }

    pub(super) fn free_unit_created(&mut self) {
        fn extend(saved: &mut EeUnitsPlayerSaved) {
            saved.mFreeUnitInterval = saved.mFreeUnitInterval.wrapping_add(1);
        }
        match &self.backing {
            PlayerBacking::World(p) => {
                let owner = self.h.live().owner;
                let sounds = PlayerEdit::run(owner, *p, |edit| {
                    edit.world.player_by_handle_mut(*p).expect("free unit owner").saved.mFreeUnitCounter = 0;
                    if CurrentPlayer.read(edit.world, *p) == Some(*p) {
                        Some(PlayerSounds.read(edit.world, *p))
                    } else {
                        extend(&mut edit.world.player_by_handle_mut(*p).unwrap().saved);
                        None
                    }
                });
                if let Some(sounds) = sounds {
                    let sound = sounds.handle(crate::game_ids::EESoundID::kSoundSlavery as u32);
                    sounds.play(owner, sound, super::audio::Playback::Once([1., 0., 1.]));
                    PlayerEdit::run(owner, *p, |edit| {
                        extend(&mut edit.world.player_by_handle_mut(*p).expect("free unit owner").saved)
                    });
                }
            }
            #[cfg(test)]
            PlayerBacking::Test { saved, .. } => {
                saved.borrow_mut().mFreeUnitCounter = 0;
                if self.h.local() {
                    self.h.play_slavery_sound();
                }
                extend(&mut saved.borrow_mut());
            }
            #[cfg(not(test))]
            PlayerBacking::_Marker(_) => unreachable!(),
        }
    }
}

struct PlayerSounds;
impl PlayerQuery for PlayerSounds {
    type Output = std::sync::Arc<super::audio::Sounds>;
    fn read(self, world: &crate::World, _: u64) -> Self::Output {
        world.shared.sounds.clone()
    }
}

pub(super) struct WonderFactors(pub u32);
impl PlayerQuery for WonderFactors {
    type Output = (f32, f32);
    fn read(self, world: &crate::World, _: u64) -> Self::Output {
        let factor = super::player_civ::variant_factor(world, self.0);
        let row = ee_data::world_constants::EEWorldConstant::kWorldWonderHitPointBonus;
        (factor, world.data.entry(row as u32).mFloatValue)
    }
}

#[test]
fn improvement_times_follow_the_player_session() {
    use ee_data::tables::SimulationData;
    use ee_data::world_constants::EEWorldConstant;

    fn session(first: i32, second: u32) -> crate::World {
        let index = EEWorldConstant::kWorldImprovementTimeAreaEffect as usize + 2;
        let mut rows = vec![ee_data::tables::EeDataWorldEntry::default(); index + 1];
        rows[index].mLongValue = first;
        rows[index].mLongValue2 = second;
        let mut world = crate::World::new();
        world.install_data(SimulationData { world_entries: rows, ..Default::default() }.into());
        world
    }

    let first = session(7, 13);
    let second = session(21, 34);
    assert_eq!(improvement::duration(&first, 2, false), 7);
    assert_eq!(improvement::duration(&second, 2, true), 34);
    assert_eq!(improvement::duration(&second, 2, false), 21);
    assert_eq!(improvement::duration(&first, 2, true), 13);
}

#[test]
fn player_presentations_follow_their_own_world() {
    use std::sync::Arc;
    let first = crate::World::new();
    let second = crate::World::new();
    let ui = Arc::new(crate::world::ui_posts::UiPosts::new(None));
    first.shared.ui.register(&ui);
    assert!(CurrentPlay.read(&first, 0).interface);
    assert!(!CurrentPlay.read(&second, 0).interface);
    assert!(Arc::ptr_eq(&GroupRefresh.read(&first, 0).unwrap(), &ui));
    assert!(GroupRefresh.read(&second, 0).is_none());
    first.shared.ui.unregister(&ui);
    assert!(GroupRefresh.read(&first, 0).is_none());
    assert!(Arc::ptr_eq(&PlayerSounds.read(&first, 0), &first.shared.sounds));
    assert!(!Arc::ptr_eq(&PlayerSounds.read(&first, 0), &second.shared.sounds));
}

/// A registered handle addresses the allocation, including an unplaced
/// player. A slot lookup requires an installed player. During
/// reload a registered player can still be waiting for its slot.
#[derive(Clone, Copy)]
pub enum PlayerLookup {
    Handle(u64),
    SlotOf(u64),
    Roster(super::player_units::Roster),
}

impl From<super::player_units::Roster> for PlayerLookup {
    fn from(roster: super::player_units::Roster) -> Self {
        Self::Roster(roster)
    }
}

impl From<u64> for PlayerLookup {
    fn from(handle: u64) -> Self {
        Self::Handle(handle)
    }
}

impl PlayerLookup {
    fn missing(self) -> bool {
        matches!(self, Self::Handle(0) | Self::SlotOf(0))
    }

    fn get(self, world: &crate::World) -> Option<&crate::world::Player> {
        match self {
            Self::Handle(h) => world.player_by_handle(h),
            Self::Roster(source) => world.player_by_handle(source.resolve(world)),
            Self::SlotOf(h) => world.player(world.player_id_of_addr(h as usize)?),
        }
    }

    fn get_mut(self, world: &mut crate::World) -> Option<&mut crate::world::Player> {
        match self {
            Self::Handle(h) => world.player_by_handle_mut(h),
            Self::Roster(source) => world.player_by_handle_mut(source.resolve(world)),
            Self::SlotOf(h) => world.player_mut(world.player_id_of_addr(h as usize)?),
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
pub fn refs_of(owner: &dyn crate::world::game_hooks::GameWorld, player: u64) -> Option<EeUnitsPlayerRefs<'_>> {
    (player != 0).then_some(EeUnitsPlayerRefs { owner, player: player as *mut c_void })
}

/// UI callers can retain an empty slot and use the query's usual fallback.
pub fn ee_units_player_refs(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: *const c_void,
) -> EeUnitsPlayerRefs<'_> {
    EeUnitsPlayerRefs { owner, player: player.cast_mut() }
}

/// Player identity and the session it belongs to. Each operation resolves its own live records.
#[derive(Clone, Copy)]
pub struct EeUnitsPlayerRefs<'a> {
    pub owner: &'a dyn crate::world::game_hooks::GameWorld,
    pub player: *mut c_void,
}

/// The published slot can differ from the installed player during load.
/// Keep each view inside the borrow that resolved the participant.
fn published_for<R>(
    world: &crate::World,
    player: u64,
    read: impl FnOnce(crate::world::WorldView<'_>) -> R,
) -> Option<R> {
    let participant = world.player_by_handle(player)?;
    let records =
        crate::world::view::WorldPublication::for_player(Some(crate::world::PlayerView::from_player(participant)))
            .read();
    records.view().map(read)
}

struct CurrentPlayer;
impl PlayerQuery for CurrentPlayer {
    type Output = Option<u64>;
    fn read(self, world: &crate::World, player: u64) -> Self::Output {
        published_for(world, player, |view| view.current_player().map(|p| p.handle())).flatten()
    }
}

struct Scenario;
impl PlayerQuery for Scenario {
    type Output = bool;
    fn read(self, world: &crate::World, player: u64) -> bool {
        published_for(world, player, |view| view.game_options().get().mIsScenarioGame).unwrap_or(false)
    }
}

#[cfg(not(test))]
pub(super) fn scenario_for_player(owner: &dyn crate::world::game_hooks::GameWorld, player: u64) -> bool {
    refs_of(owner, player).is_some_and(|refs| refs.read(Scenario))
}

/// A query copies its result from a borrowed simulation world. A result
/// cannot borrow the world across subsequent operations or callbacks.
pub(crate) trait PlayerQuery: Sized {
    type Output;
    fn read(self, w: &crate::World, player: u64) -> Self::Output;
    fn query_in(self, w: &crate::World, player: impl Into<super::player_units::Roster>) -> Self::Output {
        let source = player.into();
        self.read(w, source.resolve(w))
    }
}

/// Resolve the published player, including a staged player during load,
/// together with the class and its corresponding upgrade.
pub fn current_upgrade_name(world: &crate::World, key: super::rec::ClassRef) -> Option<Vec<u8>> {
    let handle = super::player_units::Roster::Current.resolve(world);
    let player = world.player_by_handle(handle)?;
    let class = key.resolve(world)?;
    let upgrade = *player.objects.upgrades.get(class.fields.mUnitType as usize)?;
    Some(world.upgrade(upgrade)?.name().bytes_vec())
}

/// Like PlayerQuery, an edit returns owned data. This lets the next phase
/// invoke the game or resume a roster walk without retaining a world guard.
pub(crate) trait PlayerMutation: Sized {
    type Output;
    fn apply_in(self, world: &mut crate::World) -> Self::Output;
}

enum UnitGrant {
    Begin,
    Enabled { tech: i32, restore: bool },
    Restore(i32),
    Done,
}

enum GrantAction {
    Enable(i32),
    Research(i32),
    Disable(i32),
}

impl UnitGrant {
    /// Preserve the original technology and its availability. The unit and
    /// tree themselves may be replaced by either external operation.
    fn next(&mut self, source: super::unit_queries::Target<'_>, player: u64) -> Option<(BoundTree, GrantAction)> {
        let world = source.world;
        let id = world.player_by_handle(player)?.objects.mTechnologies?;
        let tree = BoundTree::resolve(world, id)?;
        let action = match *self {
            Self::Begin => {
                let tech =
                    source.unit().and_then(|u| world.class(u.unit.mUnitClass?)).map_or(0, |c| c.fields.mTechnology);
                let restore =
                    world.tech().tree_get(id, tech).is_some_and(|node| !world.tech().fields(node).mIsAvailable);
                *self = Self::Enabled { tech, restore };
                GrantAction::Enable(tech)
            }
            Self::Enabled { tech, restore } => {
                let built = source.view().and_then(|u| u.complex_unit_in(world)).is_some_and(|u| u.is_built());
                if built && super::player_views::Players.read(world, player) != 0 {
                    *self = if restore { Self::Restore(tech) } else { Self::Done };
                    GrantAction::Research(tech)
                } else if restore {
                    *self = Self::Done;
                    GrantAction::Disable(tech)
                } else {
                    return None;
                }
            }
            Self::Restore(tech) => {
                *self = Self::Done;
                GrantAction::Disable(tech)
            }
            Self::Done => return None,
        };
        Some((tree, action))
    }
}

pub(super) struct CompletedWonder(pub u64);

impl PlayerQuery for CompletedWonder {
    type Output = u64;
    fn read(self, w: &crate::World, p: u64) -> u64 {
        use super::player_units::{Roster, NODE_KIND_WONDER};
        let tech = super::player_views::unit_info(w, self.0).technology;
        let node = PlayerNode(tech).read(w, p).and_then(|id| NodeInfo(id).read(w, p));
        if node.is_some_and(|n| n.kind == NODE_KIND_WONDER) {
            Roster::OwnerOf(self.0).resolve(w)
        } else {
            0
        }
    }
}

struct PlayerNode(i32);
impl PlayerQuery for PlayerNode {
    type Output = Option<crate::ids::TechNodeId>;
    fn read(self, w: &crate::World, p: u64) -> Self::Output {
        w.tech().tree_get(w.player_by_handle(p)?.objects.mTechnologies?, self.0)
    }
}

/// Repair uses the damaged unit's technology but the other unit's
/// class price. Return both class codes for the trace with the decision.
pub(super) struct RepairCost {
    pub unit: u64,
    pub other: u64,
    pub amount: u32,
}
impl PlayerQuery for RepairCost {
    type Output = (i32, i32, bool);
    fn read(self, w: &crate::World, player: u64) -> Self::Output {
        let damaged = super::rec::unit_in(w, self.unit);
        let maximum = damaged
            .and_then(|u| w.upgrade(crate::ids::StatsHandle::opt_u64(u.unit.mStats)))
            .map_or(0, |s| s.fields.mMaxHitPoints as u32);
        let class = damaged.and_then(|u| w.class(u.unit.mUnitClass?));
        let tech = class.map_or(0, |c| c.fields.mTechnology);
        let unit_type = class.map_or(0, |c| c.fields.mUnitType as i32);
        let other_type = super::rec::unit_in(w, self.other)
            .and_then(|u| w.class(u.unit.mUnitClass?))
            .map_or(0, |c| c.fields.mUnitType as i32);
        let affordable = PlayerNode(tech).read(w, player).is_some_and(|node| {
            let scale = self.amount as f32 / maximum as f32;
            let price = Price { node: node.to_raw(), unit_class: other_type };
            Afford::Scaled(scale).test(&mut Account::new(w, player, price), 1)
        });
        (unit_type, other_type, affordable)
    }
}

/// A transferred unit may have a different technology owner from the
/// player whose inventory is being debited.
pub(super) struct RemovedWonder(pub u64);
impl PlayerQuery for RemovedWonder {
    type Output = bool;
    fn read(self, w: &crate::World, p: u64) -> bool {
        super::player_upgrades::UnitTechnology(self.0)
            .read(w, p)
            .and_then(|(tree, technology)| w.tech().tree_get(tree?, technology))
            .and_then(|node| w.tech().node_data(node))
            .is_some_and(|data| data.fields.mKind == super::player_units::NODE_KIND_WONDER)
    }
}

struct NodeInfo(crate::ids::TechNodeId);
impl PlayerQuery for NodeInfo {
    type Output = Option<Node>;
    fn read(self, w: &crate::World, _: u64) -> Self::Output {
        let store = w.tech();
        let data = store.node_data(self.0)?;
        let d = &data.fields;
        Some(Node {
            makes_unit: d.mMakesUnit,
            unit_class: d.mUnitClass as i64,
            cost_resource: d.mCostResource as i32,
            required_statistic: d.mRequiredStatistic as i32,
            required_value: d.mRequiredStatisticValue as i32,
            kind: d.mKind as i32,
            unit_classes: data.unit_classes().len() as i64,
            researched: store.fields(self.0).mIsResearched,
        })
    }
}

struct NodeClass(crate::ids::TechNodeId, usize);
impl PlayerQuery for NodeClass {
    type Output = i32;
    fn read(self, w: &crate::World, _: u64) -> i32 {
        w.tech().node_data(self.0).map_or(0, |d| d.unit_class(self.1))
    }
}

/// Resolve eligibility before consulting the computer player's population
/// policy. That call can reenter, so a retry reads the current population.
struct Production(i32);
struct Candidate {
    node: u64,
    info: Node,
    class: Option<Class>,
    population: i32,
}
impl PlayerQuery for Production {
    type Output = Option<Candidate>;
    fn read(self, w: &crate::World, p: u64) -> Self::Output {
        let id = PlayerNode(self.0).read(w, p)?;
        if !NodeAvailable(id).read(w, p) {
            return None;
        }
        let info = NodeInfo(id).read(w, p).unwrap_or_default();
        let class =
            if info.makes_unit { super::player_upgrades::ClassAt(info.unit_class as usize).read(w, p) } else { None };
        Some(Candidate { node: id.to_raw(), info, class, population: ProductionCount::Population.read(w, p) })
    }
}

#[derive(Clone, Copy)]
enum ProductionCount {
    Population,
    Teleporters,
    HeroLimit,
}
impl PlayerQuery for ProductionCount {
    type Output = i32;
    fn read(self, w: &crate::World, p: u64) -> i32 {
        let pl = w.player_by_handle(p).expect("production owner");
        match self {
            Self::Population => pl.saved.mPopulationCount,
            Self::Teleporters => pl.fields.mNumTeleporters,
            Self::HeroLimit => pl.fields.mHeroLimit,
        }
    }
}

struct NodeAvailable(crate::ids::TechNodeId);
impl PlayerQuery for NodeAvailable {
    type Output = bool;
    fn read(self, w: &crate::World, _: u64) -> bool {
        w.tech().is_available(self.0)
    }
}

pub(super) struct CitizenContains(pub(super) i32);
impl PlayerQuery for CitizenContains {
    type Output = bool;
    fn read(self, w: &crate::World, p: u64) -> bool {
        let node =
            PlayerNode(crate::tech_tree_ids::EETechTreeTechID::kTechCitizen as i32).read(w, p).expect("the citizen");
        w.tech().node_data(node).expect("the citizen's data").contains_class(self.0)
    }
}

impl EeUnitsPlayerRefs<'_> {
    pub(crate) fn resolve(&self, other: u64) -> u64 {
        if other == 0 {
            self.player as u64
        } else {
            other
        }
    }
    pub(crate) fn read<Q: PlayerQuery>(&self, q: Q) -> Q::Output {
        self.owner.inspect(|w| q.read(w, self.player as u64))
    }
}

impl PlayerHost for EeUnitsPlayerRefs<'_> {
    #[cfg(not(test))]
    fn changes(&mut self) -> &mut dyn super::player_units::UnitChanges {
        self
    }

    fn live(&self) -> &EeUnitsPlayerRefs<'_> {
        self
    }

    #[cfg(test)]
    fn counts_death(&mut self, unit: u64) -> bool {
        super::player_units::UnitQuery::Unit(unit)
            .read_for(self.owner, super::player_units::counts_death)
            .unwrap_or(false)
    }

    fn unit_info(&mut self, unit: u64) -> crate::units::player_units::EeUnitsPlayerUnit {
        crate::units::player_units::UnitQuery::Unit(unit)
            .bookkeeping(self.owner)
            .map(|(_, info)| info)
            .unwrap_or_default()
    }

    #[cfg(test)]
    fn next_unit_info(&mut self, previous: u64) -> Option<(u64, crate::units::player_units::EeUnitsPlayerUnit)> {
        crate::units::player_units::UnitQuery::Next { player: self.player as u64, previous }.bookkeeping(self.owner)
    }
    fn improved_units(&mut self, unit_type: u32) -> Vec<(u64, super::player_units::EeUnitsPlayerUnit)> {
        self.read(super::player_units::ImprovedUnits(unit_type))
    }
}

/// Run a synchronous operation with the player's typed bookkeeping and
/// registered services. No world borrow spans the operation or its callbacks.
pub fn with_ref<'a, R>(r: &EeUnitsPlayerRefs<'a>, body: impl FnOnce(&mut Player<EeUnitsPlayerRefs<'a>>) -> R) -> R {
    let mut h = *r;
    body(&mut Player { h: &mut h, backing: PlayerBacking::World(r.player as usize as u64) })
}

/// `RepairPointers`' improvement requeue on `r`.
#[cfg(not(test))]
pub(crate) fn requeue(r: &EeUnitsPlayerRefs<'_>) {
    with_ref(r, |p| p.requeue());
}

impl EeUnitsQueued {
    pub fn erase(&mut self, unit_type: u32) {
        self.map.remove(&unit_type);
    }

    pub fn move_improvements(&mut self, from: u32, to: u32) {
        if let Some(entry) = self.map.remove(&from) {
            self.map.insert(to, entry);
        }
    }

    /// The portrait uses 0x10 when no improvement is queued.
    pub fn first_improvement(&self, unit_type: u32) -> u32 {
        self.map.get(&unit_type).and_then(|entry| entry.1.first()).copied().unwrap_or(0x10)
    }
}

/// The portrait's progress of unit type `a` (its timer; 0 without an entry).
pub fn ee_units_queued_timer(q: &EeUnitsQueued, a: u32) -> f32 {
    q.map.get(&a).map_or(0.0, |e| e.0)
}

/// TEST ONLY: the capture's digest of a queue (PLST): FNV-1a 64 of the count, then per entry its key, timer, count and
/// improvements as words.
pub fn ee_units_queued_digest(q: &EeUnitsQueued) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    let mut word = |w: u32| {
        for b in w.to_le_bytes() {
            h = (h ^ u64::from(b)).wrapping_mul(0x100000001b3);
        }
    };
    word(q.map.len() as u32);
    for (&key, (time, list)) in &q.map {
        word(key);
        word(time.to_bits());
        word(list.len() as u32);
        for &x in list {
            word(x);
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
