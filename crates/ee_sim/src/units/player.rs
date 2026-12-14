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
//! The virtuals the computer player overrides (`ScaleCost`, `TakeResource`, `AddResource`, `CanAfford`,
//! `GetExtraPopulation`, `GetPopulationLimit`, `GetHeroCount`, `PayImprovement`) are host calls, so its overrides run
//! as before; the tech nodes' `GetCost` (the TCST capture's) is called in the original's order and count.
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

use crate::tech::{
    nodes::{EeTechNodeOp, EeTechTreeOp},
    tree_objects as tree,
};
use std::ffi::c_void;

pub use crate::world::player_fields::{EeUnitsPlayerFields, EeUnitsQueued};

#[cfg(test)]
use crate::units::player_save::EeUnitsPlayerSaved;
use crate::units::player_save::{
    EeUnitsPlayerSaveIo, EE_UNITS_PLAYER_SAVE_READ_ULONG, EE_UNITS_PLAYER_SAVE_WRITE_ULONG,
};
use crate::units::player_stats::EeUnitsPlayerStats;

/// `kTributeFee`
pub const EE_UNITS_PLAYER_TRIBUTE_FEE: f32 = 0.4;
/// `kNoUnitClass`
pub const EE_UNITS_PLAYER_NO_UNIT_CLASS: u32 = 0xffff_ffff;
/// `kTechNone`
pub const EE_UNITS_PLAYER_TECH_NONE: i32 = 100_000;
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

/// One host call's values: the arguments in `i`/`f`, the answers back in them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsPlayerIo {
    pub i: [i64; 8],
    pub f: [f32; 2],
}

// ---- the host's operations
/// the reason text `i[1]` (1 the maximum built, 2 the hero limit, 3 the population limit, 4 the construction's
/// resources, 5 the research's, 6 the improvements' maximum) into the `UWideString*` `i[0]`
pub const EE_UNITS_PLAYER_REASON: i32 = 16;

const REASON_MAXIMUM_BUILT: i64 = 1;
const REASON_HERO_LIMIT: i64 = 2;
const REASON_POPULATION: i64 = 3;
const REASON_CONSTRUCTION: i64 = 4;
const REASON_RESEARCH: i64 = 5;
const REASON_IMPROVEMENTS: i64 = 6;

/// The player's C++ side: one call per operation.
pub trait PlayerHost {
    fn node(&mut self, tech: i32) -> i64 {
        tree::handle(tree::tree_get(self.live().read(PlayerTree), tech))
    }
    fn node_info(&mut self, node: i64) -> Node {
        tree::from_handle(node)
            .and_then(|id| {
                crate::tech::store::with(|store| {
                    let data = store.node_data(id)?;
                    let d = &data.fields;
                    Some(Node {
                        makes_unit: d.mMakesUnit,
                        unit_class: d.mUnitClass as i64,
                        cost_resource: d.mCostResource as i32,
                        required_statistic: d.mRequiredStatistic as i32,
                        required_value: d.mRequiredStatisticValue as i32,
                        kind: d.mKind as i32,
                        unit_classes: data.unit_classes().len() as i64,
                        researched: store.fields(id).mIsResearched,
                    })
                })
            })
            .unwrap_or_default()
    }
    fn node_class(&mut self, node: i64, index: usize) -> i64 {
        i64::from(tree::unit_class(tree::from_handle(node).expect("live node"), index))
    }
    fn available(&mut self, node: i64) -> bool {
        tree::walk_node(tree::from_handle(node).expect("live node"), EeTechNodeOp::IsAvailable, 0, false, 0) != 0
    }
    fn availability_flag(&mut self, node: i64) -> bool {
        super::rec::update_node(node as u64, |n| n.mIsAvailable)
    }
    fn set_available(&mut self, tech: i32, on: bool) {
        tree::walk_tree(self.live().read(PlayerTree), EeTechTreeOp::SetNodeAvailable, tech, i32::from(on), 0);
    }
    fn research(&mut self, tech: i32) {
        tree::walk_tree(self.live().read(PlayerTree), EeTechTreeOp::Research, tech, 0, 0);
    }
    fn allow(&mut self, tech: i64, on: bool) {
        let node = self.node(tech as i32);
        if node != 0 {
            super::rec::update_node(node as u64, |n| n.mIsAllowed = on);
        }
    }
    fn obsolete(&mut self, tech: i64) -> bool {
        tree::from_handle(self.node(tech as i32)).is_some_and(tree::is_obsolete)
    }
    fn citizen_contains(&mut self, unit_type: u32) -> bool {
        let node = self.node(crate::tech_tree_ids::EETechTreeTechID::kTechCitizen as i32);
        tree::with_node_data(tree::from_handle(node).expect("the citizen"), |d| d.contains_class(unit_type as i32))
            .expect("the citizen's data")
    }
    fn cost(&mut self, node: i64, resource: i32, unit_class: i32) -> i32 {
        let cost = self.live().read(Price { node: tree::from_handle(node).expect("live node"), unit_class });
        cost.resource(resource, 1.0)
    }
    fn scale_cost(&mut self, cost: i32) -> i32 {
        with_player(self.live().player as u64, |pl| {
            pl.computer.as_deref().map_or(cost, |cp| cp.fields.scale_cost(cost))
        })
        .unwrap_or(cost)
    }
    fn civ_power(&mut self, power: i32) -> bool {
        super::player_civ::has_power(self.live().player as usize, power)
    }
    fn take(&mut self, resource: i32, amount: i32) {
        let p = self.live().player as u64;
        if with_player_mut(p, |pl| super::player_objects::take_resource(pl, i64::from(resource), amount)) == Some(true)
        {
            #[cfg(not(test))]
            crate::cp::player_game::ee_cp_pl_take_resource(p, resource, amount);
            #[cfg(test)]
            panic!("test requested the computer player's resource accounting");
        }
    }
    fn add(&mut self, resource: i32, amount: i32) {
        #[cfg(not(test))]
        super::player_kind::ee_units_player_add_resource(self.live().player, resource, amount);
        #[cfg(test)]
        panic!("unexpected resource credit {resource} {amount}");
    }
    fn lower_stat(&mut self, series: i32, value: i32) {
        #[cfg(not(test))]
        super::player_stats::player_record(self.live().player as u64, 2, i64::from(series), i64::from(value));
        #[cfg(test)]
        panic!("unexpected statistic debit {series} {value}");
    }

    /// Simulation-only test doubles can override the operations they exercise.
    #[cfg(test)]
    fn live(&self) -> &FnHost {
        panic!("test requested a live player")
    }
    #[cfg(not(test))]
    fn live(&self) -> &FnHost;
    #[cfg(test)]
    fn diplomacy(&mut self) -> &mut dyn super::player_diplomacy::Diplomacy {
        panic!("test host does not implement diplomacy")
    }
    #[cfg(not(test))]
    fn diplomacy(&mut self) -> &mut dyn super::player_diplomacy::Diplomacy;
    fn request_sharing(&mut self, other: i64, add: bool) {
        let h = self.live();
        if let Some(refs) = refs_of(h.resolve(other)) {
            with_ref(&refs, |p| p.sight_sharer(h.player as i64, add));
        }
    }
    fn complex_sight(&mut self, unit: u64, on: bool) {
        #[cfg(not(test))]
        super::player_diplomacy::set_sight(super::rec::complex_handle(unit), on);
        #[cfg(test)]
        panic!("unexpected complex sight {unit} {on}");
    }
    fn local(&self) -> bool {
        #[cfg(not(test))]
        return super::cu_view::current_player() == Some(self.live().player as u64);
        #[cfg(test)]
        panic!("test did not provide a local player");
    }
    fn play_state(&mut self) -> PlayState {
        self.live().f.play_state()
    }
    fn refresh_group(&mut self) {
        self.live().f.refresh_group();
    }
    fn play_slavery_sound(&mut self) {
        self.live().f.play_slavery_sound();
    }
    fn redraw_minimap(&mut self) {
        self.live().f.redraw_minimap();
    }
    fn foundation(&mut self, unit: u64) -> bool {
        crate::units::rec::with_complex_unit(unit, |u| u.complex.mIsFoundation).unwrap_or(false)
    }
    fn change_level(&mut self, unit_type: i32, improvement: i32, delta: i32) {
        let handle = super::player_upgrades::upgrade(self.live().player as u64, unit_type.into());
        crate::world::unit_class_upgrade::with_upgrade_and_classes_mut(handle, |u, (c, proj)| {
            super::improvement::change_level_with_classes(u, c, proj, improvement, delta);
        });
    }
    fn share_bonus(&mut self, remove: bool) {
        #[cfg(not(test))]
        super::player_units::share_bonus(remove);
        #[cfg(test)]
        panic!("unexpected share bonus {remove}");
    }
    fn wonder_factors(&mut self, unit_type: i64) -> (f32, f32) {
        let factor = self.live().f.variant_factor(unit_type);
        let row = ee_data::world_constants::EEWorldConstant::kWorldWonderHitPointBonus;
        (factor, ee_data::tables::ee_data_world_entry(row as u32).mFloatValue)
    }
    fn upgrade_hit_points(&mut self, index: usize, value: f32) {
        let (up, kind) = self.live().read(super::player_upgrades::UpgradeLink(index));
        #[cfg(not(test))]
        super::uu_body::upgrade_hit_points(
            &mut super::uu_body::game::Game::new(()),
            up,
            kind,
            value,
            self.live().player as u64,
        );
        #[cfg(test)]
        panic!("unexpected upgrade {up} {kind} {value}");
    }
    fn class(&mut self, t: i64) -> Option<Class> {
        self.live().read(super::player_upgrades::ClassAt(t as usize))
    }
    fn upgrade_values(&mut self, t: i32) -> Option<[i32; 4]> {
        self.live().read(super::player_upgrades::UpgradeStats(t as usize))
    }
    fn upgrade_type(&mut self, slot: usize) -> Option<Option<u32>> {
        self.live().read(super::player_upgrades::UpgradeAt(slot))
    }
    fn population_limit(&mut self) -> i32 {
        #[cfg(not(test))]
        return self.live().refs().population_limit(0);
        #[cfg(test)]
        panic!("missing population limit")
    }
    fn extra_population(&mut self, _: i64) -> i32 {
        1
    }
    fn hero_count(&mut self, living: bool, requests: bool) -> i32 {
        #[cfg(not(test))]
        return self.live().refs().hero_count(living, requests);
        #[cfg(test)]
        panic!("missing hero count {living} {requests}")
    }
    fn can_afford(&mut self, node: u64, unit_type: i32, count: i32) -> bool {
        #[cfg(not(test))]
        return self.live().refs().can_afford(node, unit_type, count);
        #[cfg(test)]
        panic!("missing affordability {node} {unit_type} {count}")
    }
    fn level(&mut self, t: u32, index: i32) -> Option<i32> {
        self.live().read(super::player_upgrades::UpgradeLevel(t, index))
    }
    fn improvement(&mut self, t: u32, index: i32) -> Option<Improvement> {
        let (table, quote) = self.live().read(super::player_upgrades::Quote(t, index))?;
        let row = ee_data::tables::upgrade_by_addr(table);
        let limit = ee_data::world_constants::EEWorldConstant::kWorldUnitImprovementPointsMax;
        Some(quote.priced(
            index as usize,
            row.as_ref(),
            ee_data::tables::ee_data_world_entry(limit as u32).mLongValue as i32,
        ))
    }
    fn queued_cost(&mut self, _: u32, index: i32) -> i32 {
        super::improve::cost(index)
    }
    fn improvement_time(&mut self, index: u32, second: bool) -> i32 {
        let row = ee_data::world_constants::EEWorldConstant::kWorldImprovementTimeAreaEffect as u32;
        let entry = ee_data::tables::ee_data_world_entry(row.wrapping_add(index));
        if second {
            entry.mLongValue2 as i32
        } else {
            entry.mLongValue as i32
        }
    }
    fn pay_upgrade(&mut self, t: u32, index: i32) {
        let class = self.class(t.into()).map_or(0, |c| c.handle);
        #[cfg(not(test))]
        super::player_kind::pay_improvement(self.live().player as u64, class, index);
        #[cfg(test)]
        panic!("unexpected payment {class} {index}");
    }
    fn produce(&mut self, source: u64, made: usize) -> bool {
        let Some((class, complex, unit)) = self.live().read(super::player_upgrades::Production { source, made }) else {
            return false;
        };
        #[cfg(not(test))]
        return super::uc_produce::produce_unit(
            &mut super::uc_body::game::Game::default(),
            class,
            complex,
            unit,
            false,
        );
        #[cfg(test)]
        panic!("unexpected production {class} {complex} {unit}");
    }
    fn unit_node(&mut self, unit: u64) -> i64 {
        use crate::tech::tree_objects as to;
        self.live()
            .read(super::player_upgrades::UnitTechnology(unit))
            .map_or(0, |(tree, technology)| to::handle(to::tree_get(to::tree_raw(tree), technology)))
    }

    /// Scenario games ignore the normal hero cap.
    fn is_scenario_game(&self) -> bool {
        crate::world::view::world_options(false).mIsScenarioGame
    }

    fn call(&mut self, op: i32, io: &mut EeUnitsPlayerIo) -> i64;

    fn ask(&mut self, op: i32, args: &[i64]) -> i64 {
        let mut io = EeUnitsPlayerIo::default();
        io.i[..args.len()].copy_from_slice(args);
        self.call(op, &mut io)
    }
    fn info(&mut self, op: i32, args: &[i64]) -> (i64, EeUnitsPlayerIo) {
        let mut io = EeUnitsPlayerIo::default();
        io.i[..args.len()].copy_from_slice(args);
        (self.call(op, &mut io), io)
    }
    fn next_unit(&mut self, previous: i64) -> i64 {
        super::player_units::UnitQuery::Next { player: self.live().player as u64, previous: previous as u64 }
            .read(|_, unit| unit as i64)
            .unwrap_or(0)
    }
    fn next_complex(&mut self, previous: i64) -> i64 {
        #[cfg(not(test))]
        return super::player_body::next_complex_unit(
            &mut super::group_host::GameGroups,
            self.live().player as u64,
            previous as u64,
        ) as i64;
        #[cfg(test)]
        panic!("no complex iterator for {previous}");
    }
    fn player_count(&mut self) -> i64 {
        self.live().read(super::player_views::Players)
    }
    fn player_id(&mut self) -> i64 {
        with_player(self.live().player as u64, |pl| i64::from(pl.raw_id())).unwrap_or(0)
    }
    fn player_at(&mut self, index: i64) -> i64 {
        self.live().read(super::player_views::PlayerAt(index))
    }
    fn swapped_out(&mut self, unit: u64) -> bool {
        #[cfg(not(test))]
        return crate::app::active::swap_kind(unit) == 3;
        #[cfg(test)]
        panic!("no swap for {unit}");
    }
    fn queue_tech(&mut self, unit: u64, i: usize) -> i32 {
        super::player_units::UnitQuery::Unit(unit)
            .read(|w, h| crate::world::UnitView::from_world_handle(w, h)?.build_queue_technology(i))
            .flatten()
            .unwrap_or(0) as i32
    }
    fn pending_population(&mut self) -> i32 {
        self.live().read(super::player_views::PendingPopulation)
    }
    fn set_contains(&mut self, set: i32, t: u32) -> bool {
        self.live().read(super::player_views::InSet(set, t))
    }
    fn container_category(&mut self, unit: u64) -> i32 {
        super::player_units::UnitQuery::Unit(unit)
            .read(|w, h| Some(crate::world::UnitView::from_world_handle(w, h)?.class_in(w)?.category() as i32))
            .flatten()
            .unwrap_or(0)
    }
    fn complex_values(&mut self, unit: u64) -> [i32; 2] {
        super::player_units::UnitQuery::Unit(unit)
            .read(|w, h| {
                crate::world::UnitView::from_world_handle(w, h)
                    .map(|u| [u.complex_fields().mFlightTime, u.power() as i32])
            })
            .flatten()
            .unwrap_or_default()
    }
    fn generate(&mut self) -> f32 {
        #[cfg(not(test))]
        return super::uc_view::physics_generate();
        #[cfg(test)]
        panic!("test requested the live random stream")
    }
    /// Snapshot of unit `unit` for player bookkeeping.
    fn unit_info(&mut self, _unit: u64) -> crate::units::player_units::EeUnitsPlayerUnit {
        crate::units::player_units::EeUnitsPlayerUnit::default()
    }
    /// Resolve one link and its bookkeeping record. The next link must be read
    /// after any intervening callback that could change the owner's unit list.
    fn next_unit_info(&mut self, previous: i64) -> Option<(i64, crate::units::player_units::EeUnitsPlayerUnit)> {
        let unit = self.next_unit(previous);
        (unit != 0).then(|| (unit, self.unit_info(unit as u64)))
    }
    /// Moves patrol goals referencing any group in `old` onto `town`'s patrol group and dereferences `old` (through
    /// the host's own operations; the default was an empty body that dropped the move for any host not overriding it).
    fn town_repatrol(&mut self, town: i64, old: &[i64]) {
        let mut call = |op: i32, io: &mut EeUnitsPlayerIo| self.call(op, io);
        crate::units::player_split_more::town_repatrol(town, old, &mut call);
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
    /// Live `World`-owned player looked up by handle in short `with_world` / `with_world_mut` windows.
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

/// The decisions over the host and the player's records.
pub struct Player<'a, H: PlayerHost + ?Sized> {
    pub h: &'a mut H,
    pub backing: PlayerBacking<'a>,
}

impl<'a, H: PlayerHost + ?Sized> Player<'a, H> {
    fn cap(&mut self, resource: i32) -> i32 {
        usize::try_from(resource).ok().and_then(|r| self.saved_ref(|s| s.mResourceCaps.get(r).copied())).unwrap_or(0)
    }
    pub(crate) fn fields_ref<R>(&mut self, f: impl FnOnce(&EeUnitsPlayerFields) -> R) -> R {
        match &self.backing {
            PlayerBacking::World(handle) => {
                with_player(*handle, |pl| f(&pl.fields)).expect("player: player handle not in World")
            }
            #[cfg(test)]
            PlayerBacking::Test { fields, .. } => f(&fields.borrow()),
            #[cfg(not(test))]
            PlayerBacking::_Marker(_) => unreachable!(),
        }
    }
    fn queued_ref<R>(&mut self, f: impl FnOnce(&EeUnitsQueued) -> R) -> R {
        self.fields_ref(|fl| f(&fl.mQueued))
    }
    fn queued_mut<R>(&mut self, f: impl FnOnce(&mut EeUnitsQueued) -> R) -> R {
        self.fields_mut(|fl| f(&mut fl.mQueued))
    }
    fn stats_last(&mut self, series: usize) -> u32 {
        match &self.backing {
            PlayerBacking::World(handle) => with_player(*handle, |pl| pl.stats_store.last(series)).unwrap_or(0),
            #[cfg(test)]
            PlayerBacking::Test { stats, .. } => stats.map_or(0, |s| s.last(series)),
            #[cfg(not(test))]
            PlayerBacking::_Marker(_) => 0,
        }
    }

    fn reason(&mut self, reason: i64, kind: i64) {
        if reason != 0 {
            self.h.ask(EE_UNITS_PLAYER_REASON, &[reason, kind]);
        }
    }
    fn tech_of(&mut self, unit_type: i64) -> (Option<Class>, i32) {
        let class = self.h.class(unit_type);
        let tech = class.map_or(EE_UNITS_PLAYER_TECH_NONE, |c| c.tech);
        (class, tech)
    }

    /// `ScaleCost((long)(GetCost(r) * scale + 0.0001f)) * count`
    fn scaled_cost(&mut self, node: i64, resource: i32, unit_class: i32, scale: f32, count: i32) -> i32 {
        let cost = self.h.cost(node, resource, unit_class) as f32 * scale + 0.0001;
        self.h.scale_cost(trunc_long(cost)).wrapping_mul(count)
    }

    /// `CanAffordScaled`: every resource covers its scaled cost (with metallurgy iron and gold together).
    pub fn can_afford_scaled(&mut self, node: i64, unit_class: i32, scale: f32, count: i32) -> bool {
        if node == 0 {
            return false;
        }
        let mut result = true;
        let mut i: i32 = 2;
        while i < 7 && result {
            let amount = self.cap(i);
            result = amount >= self.scaled_cost(node, i, unit_class, scale, count);
            if !result
                && (i == 6 || i == 5)
                && self.h.civ_power(crate::tech_consts::EECivPowerID::kCivPowerMetallurgy as i32)
            {
                let cost = self
                    .scaled_cost(node, IRON, unit_class, scale, count)
                    .wrapping_add(self.scaled_cost(node, GOLD, unit_class, scale, count));
                if self.cap(IRON).wrapping_add(self.cap(GOLD)) >= cost {
                    result = true;
                }
            }
            i += 1;
        }
        result
    }

    /// `CanAffordSingleResource`: the node's cost resource alone (or any one of the five, or iron and gold together
    /// with metallurgy) covers the cost, and the required statistic is reached.
    pub fn can_afford_single(&mut self, node: i64, unit_class: i32, count: i32) -> bool {
        if node == 0 {
            return false;
        }
        let n = self.h.node_info(node);
        let mut result = false;
        if n.cost_resource == 0 || n.required_value == 0 {
            return false;
        }
        if n.cost_resource != 1 && {
            let have = self.cap(n.cost_resource);
            let cost = self.h.cost(node, n.cost_resource, unit_class);
            have >= self.h.scale_cost(cost).wrapping_mul(count)
        } {
            result = true;
        } else {
            let mut i: i32 = 2;
            while i < 7 && !result {
                let amount = self.cap(i);
                let cost = self.h.cost(node, i, unit_class);
                result = amount >= self.h.scale_cost(cost).wrapping_mul(count);
                if !result
                    && (i == 6 || i == 5)
                    && self.h.civ_power(crate::tech_consts::EECivPowerID::kCivPowerMetallurgy as i32)
                {
                    let iron = self.h.cost(node, IRON, unit_class) as f32 + 0.0001;
                    let iron = self.h.scale_cost(trunc_long(iron)).wrapping_mul(count);
                    let gold = self.h.cost(node, GOLD, unit_class) as f32 + 0.0001;
                    let cost = iron.wrapping_add(self.h.scale_cost(trunc_long(gold)).wrapping_mul(count));
                    if self.cap(IRON).wrapping_add(self.cap(GOLD)) >= cost {
                        result = true;
                    }
                }
                i += 1;
            }
        }
        if result {
            let last = usize::try_from(n.required_statistic).map_or(0, |s| self.stats_last(s));
            if last < n.required_value as u32 {
                result = false;
            }
        }
        result
    }

    /// `EEPlayer::CanAfford`: the scaled cost at 1, else a single resource.
    pub fn can_afford(&mut self, node: i64, unit_type: i32, count: i32) -> bool {
        self.can_afford_scaled(node, unit_type, 1.0, count) || self.can_afford_single(node, unit_type, count)
    }

    /// `CanAffordTechnology`
    pub fn can_afford_technology(&mut self, tech: i32, scale: f32, reason: i64) -> bool {
        let node = self.h.node(tech);
        let result = self.can_afford_scaled(node, 0, scale, 1);
        if !result {
            self.reason(reason, REASON_CONSTRUCTION);
        }
        result
    }

    /// `EEPlayer::CanProduce`: an available node; a unit within the population limit (the computer player's extra),
    /// one teleporter, the hero limit by `wonder_mode`; the cost when `check_cost` (the virtual `CanAfford`); a
    /// researched unit class to make it.
    pub fn can_produce(
        &mut self,
        tech: i32,
        unit_class: i32,
        count: i32,
        check_cost: bool,
        wonder_mode: i32,
        reason: i64,
    ) -> bool {
        let node = self.h.node(tech);
        if node == 0 || !self.h.available(node) {
            return false;
        }
        let n = self.h.node_info(node);
        let mut allowed = true;
        if n.makes_unit {
            if let Some(class) = self.h.class(n.unit_class) {
                let fits = class.weight == 0
                    || {
                        let need = class.population.wrapping_add(self.saved_ref(|s| s.mPopulationCount));
                        let extra = self.h.extra_population(n.unit_class);
                        need <= extra.wrapping_add(self.h.population_limit())
                    }
                    || (self.saved_ref(|s| s.mPopulationCount) == (self.h.population_limit()).wrapping_sub(1) && {
                        let need = class.population.wrapping_add(self.saved_ref(|s| s.mPopulationCount));
                        let extra = self.h.extra_population(n.unit_class);
                        need <= extra.wrapping_add(self.h.population_limit())
                    });
                if fits {
                    if class.teleporter {
                        allowed = self.fields_ref(|f| f.mNumTeleporters) < 1;
                        if !allowed {
                            self.reason(reason, REASON_MAXIMUM_BUILT);
                        }
                    }
                    if allowed && class.hero && !self.h.is_scenario_game() && wonder_mode != 0 {
                        let heroes = |me: &mut Self, a: bool, b: bool| me.h.hero_count(a, b);
                        match wonder_mode {
                            3 => allowed = heroes(self, true, true) < self.fields_ref(|f| f.mHeroLimit),
                            1 => allowed = heroes(self, false, true) < self.fields_ref(|f| f.mHeroLimit),
                            2 => allowed = heroes(self, true, false) < self.fields_ref(|f| f.mHeroLimit),
                            _ => {}
                        }
                        if !allowed {
                            self.reason(reason, REASON_HERO_LIMIT);
                        }
                    }
                } else {
                    allowed = false;
                    self.reason(reason, REASON_POPULATION);
                }
            }
        }
        if check_cost && allowed {
            allowed = self.h.can_afford(node as u64, unit_class, count);
            if !allowed {
                self.reason(reason, if n.makes_unit { REASON_CONSTRUCTION } else { REASON_RESEARCH });
            }
        }
        if allowed {
            allowed = n.unit_classes > 0;
            let mut i = n.unit_classes - 1;
            while i >= 0 && !allowed {
                let unit_type = self.h.node_class(node, i as usize);
                let (_, tech) = self.tech_of(unit_type);
                let producer = self.h.node(tech);
                allowed = producer != 0 && self.h.node_info(producer).researched;
                i -= 1;
            }
        }
        allowed
    }

    /// `TakeResource` of iron and gold for `cost`, the larger of the two paying what the other cannot.
    fn take_gold_and_iron(&mut self, cost: i32) {
        if self.cap(GOLD) >= self.cap(IRON) {
            let iron = self.cap(IRON);
            self.h.take(GOLD, cost.wrapping_sub(iron));
            let iron = self.cap(IRON);
            self.h.take(IRON, iron);
        } else {
            let gold = self.cap(GOLD);
            self.h.take(IRON, cost.wrapping_sub(gold));
            let gold = self.cap(GOLD);
            self.h.take(GOLD, gold);
        }
    }

    /// `ScaleCost((long)(GetCost(r) * fraction))` (`Pay`'s: no `+ 0.0001f`)
    fn pay_cost(&mut self, node: i64, resource: i32, unit_type: i32, fraction: f32) -> i32 {
        let cost = self.h.cost(node, resource, unit_type) as f32 * fraction;
        self.h.scale_cost(trunc_long(cost))
    }

    /// `EEPlayer::Pay`: a single resource's cost when it can be paid so (and the required statistic lowered), else
    /// each resource's, iron and gold covering each other with metallurgy.
    pub fn pay(&mut self, node: i64, unit_type: i32, fraction: f32) {
        if node == 0 {
            return;
        }
        if self.can_afford_single(node, unit_type, 1) {
            let n = self.h.node_info(node);
            if n.cost_resource == 1 {
                for i in 2..7 {
                    let cost = self.pay_cost(node, i, unit_type, fraction);
                    if self.cap(i) >= cost {
                        self.h.take(i, cost);
                        break;
                    }
                }
            } else {
                let cost = self.pay_cost(node, n.cost_resource, unit_type, fraction);
                let resource = n.cost_resource;
                if cost > self.cap(resource) {
                    if (resource == 5 || resource == 6)
                        && self.cap(GOLD).wrapping_add(self.cap(IRON)) >= cost
                        && self.h.civ_power(crate::tech_consts::EECivPowerID::kCivPowerMetallurgy as i32)
                    {
                        self.take_gold_and_iron(cost);
                    }
                } else {
                    self.h.take(resource, cost);
                }
            }
            self.h.lower_stat(n.required_statistic, n.required_value);
            return;
        }
        let mut insufficient = false;
        let mut only_interchangeable = true;
        for i in 2..7 {
            let cost = self.pay_cost(node, i, unit_type, fraction);
            if cost <= self.cap(i) {
                continue;
            }
            insufficient = true;
            if i != 6 && i != 5 {
                only_interchangeable = false;
                break;
            }
        }
        if insufficient {
            if only_interchangeable && self.h.civ_power(crate::tech_consts::EECivPowerID::kCivPowerMetallurgy as i32) {
                let gold = self.pay_cost(node, GOLD, unit_type, fraction);
                let iron = self.pay_cost(node, IRON, unit_type, fraction);
                let cost = gold.wrapping_add(iron);
                if self.cap(GOLD).wrapping_add(self.cap(IRON)) >= cost {
                    self.take_gold_and_iron(cost);
                    for i in 2..7 {
                        if i != 5 && i != 6 {
                            let other = self.pay_cost(node, i, unit_type, fraction);
                            self.h.take(i, other);
                        }
                    }
                }
            }
        } else {
            for i in 2..7 {
                let cost = self.pay_cost(node, i, unit_type, fraction);
                if cost > self.cap(i) {
                    return;
                }
                self.h.take(i, cost);
            }
        }
    }

    /// `RefundTechnology`: each resource's cost times `fraction` added back.
    pub fn refund_technology(&mut self, node: i64, unit_type: i32, fraction: f32) {
        for i in 2..7 {
            let cost = self.h.cost(node, i, unit_type);
            let amount = trunc_long(self.h.scale_cost(cost) as f32 * fraction);
            self.h.add(i, amount);
        }
    }

    /// The node and the cost scale of unit type `unit_type`'s improvement at its queued level (`PayImprovement`'s
    /// and `RefundImprovement`'s start), or None.
    fn improvement_scale(&mut self, unit_type: u32, improvement: i32) -> Option<(i64, f32)> {
        let (class, tech) = self.tech_of(unit_type as i64);
        if class.is_none() || tech == EE_UNITS_PLAYER_TECH_NONE {
            return None;
        }
        let node = self.h.node(tech);
        if node == 0 || !class.is_some_and(|c| c.improvements) {
            return None;
        }
        let factor = self.h.improvement(unit_type, improvement).map_or(0.0, |i| i.factor);
        Some((node, factor * self.level(unit_type, improvement) as f32))
    }

    /// `ScaleCost((long)(GetCost(r, 0) * scale + 0.0001f))`
    fn improvement_cost(&mut self, node: i64, resource: i32, scale: f32) -> i32 {
        let cost = self.h.cost(node, resource, 0) as f32 * scale + 0.0001;
        self.h.scale_cost(trunc_long(cost))
    }

    /// `EEPlayer::PayImprovement`: each resource's cost at the queued level; a short gold or iron paid by the other.
    pub fn pay_improvement(&mut self, unit_type: u32, improvement: i32) {
        let Some((node, scale)) = self.improvement_scale(unit_type, improvement) else { return };
        for i in 2..7 {
            let cost = self.improvement_cost(node, i, scale);
            if self.cap(i).wrapping_sub(cost) < 0 {
                if i == 6 {
                    let iron = self.cap(IRON);
                    self.h.take(GOLD, cost.wrapping_sub(iron));
                    let iron = self.cap(IRON);
                    self.h.take(i, iron);
                } else if i == 5 {
                    let gold = self.cap(GOLD);
                    self.h.take(IRON, cost.wrapping_sub(gold));
                    let gold = self.cap(GOLD);
                    self.h.take(i, gold);
                }
            } else {
                self.h.take(i, cost);
            }
        }
    }

    /// `RefundImprovement`: each resource's cost at the queued level times `fraction` added back.
    pub fn refund_improvement(&mut self, unit_type: u32, improvement: i32, fraction: f32) {
        let Some((node, scale)) = self.improvement_scale(unit_type, improvement) else { return };
        for i in 2..7 {
            let cost = trunc_long(self.h.cost(node, i, 0) as f32 * scale + 0.0001);
            let amount = trunc_long(self.h.scale_cost(cost) as f32 * fraction);
            self.h.add(i, amount);
        }
    }

    // ---- the improvements
    /// `GetImprovementLevel`: the upgrade's level plus the queued ones (-1 without an upgrade).
    pub fn level(&mut self, unit_type: u32, improvement: i32) -> i32 {
        let Some(level) = self.h.level(unit_type, improvement) else { return -1 };
        let queued = self.queued_ref(|q| {
            q.map.get(&unit_type).map_or(0, |e| e.1.iter().filter(|&&x| x == improvement as u32).count())
        });
        level.wrapping_add(queued as i32)
    }

    /// `CountQueuedImprovements`: the queued ones past the first.
    pub fn count_queued(&mut self, unit_type: u32, improvement: i32) -> i32 {
        if self.h.level(unit_type, improvement).is_none() {
            return 0;
        }
        self.queued_ref(|q| {
            q.map.get(&unit_type).map_or(0, |e| e.1.iter().skip(1).filter(|&&x| x == improvement as u32).count()) as i32
        })
    }

    /// The improvement points of the upgrade and its queue (`mTotalCost` plus each queued improvement's cost).
    fn points(&mut self, unit_type: u32, total: i32) -> i32 {
        let queue = self.queued_ref(|q| q.map.get(&unit_type).map(|e| e.1.clone()).unwrap_or_default());
        let mut points = total;
        for x in queue {
            points = points.wrapping_add(self.h.queued_cost(unit_type, x as i32));
        }
        points
    }

    /// `CanImprove`: allowed, upgradable, within the improvement points and the maximum level (the queue not counted).
    pub fn can_improve(&mut self, unit_type: u32, improvement: i32) -> bool {
        let (class, tech) = self.tech_of(unit_type as i64);
        if class.is_none() || tech == EE_UNITS_PLAYER_TECH_NONE {
            return false;
        }
        let Some(i) = self.h.improvement(unit_type, improvement) else { return false };
        i.step > 0.0 && i.can_upgrade && i.cost.wrapping_add(i.total) <= i.points_max && i.level <= i.max_level
    }

    /// `CanBuy`: as `CanImprove` with the queue counted (unsigned), then the cost at the queued level affordable.
    pub fn can_buy(&mut self, unit_type: u32, improvement: i32, reason: i64) -> bool {
        let (class, tech) = self.tech_of(unit_type as i64);
        if class.is_none() || tech == EE_UNITS_PLAYER_TECH_NONE {
            return false;
        }
        let Some(i) = self.h.improvement(unit_type, improvement) else { return false };
        if !(i.step > 0.0 && i.can_upgrade) {
            return false;
        }
        let points = self.points(unit_type, i.total);
        if (i.cost.wrapping_add(points) as u32) <= i.points_max as u32
            && self.level(unit_type, improvement) <= i.max_level
        {
            let level = self.level(unit_type, improvement);
            return self.can_afford_technology(tech, level as f32 * i.factor, reason);
        }
        self.reason(reason, REASON_IMPROVEMENTS);
        false
    }

    /// `IsImprovementMaxed`: past the improvement points or the maximum level with the queue counted.
    pub fn is_improvement_maxed(&mut self, unit_type: u32, improvement: i32) -> bool {
        let (class, tech) = self.tech_of(unit_type as i64);
        if class.is_none() || tech == EE_UNITS_PLAYER_TECH_NONE {
            return true;
        }
        let Some(i) = self.h.improvement(unit_type, improvement) else { return true };
        let points = self.points(unit_type, i.total);
        !(i.cost.wrapping_add(points) <= i.points_max && self.level(unit_type, improvement) <= i.max_level)
    }

    /// `QueueImprovement`: when it can be bought, paid (unless already) and queued at the back or the front.
    pub fn queue_improvement(&mut self, unit_type: u32, improvement: u32, front: bool, paid: bool) {
        if self.h.class(unit_type as i64).is_none() || !self.can_buy(unit_type, improvement as i32, 0) {
            return;
        }
        if !paid {
            self.h.pay_upgrade(unit_type, improvement as i32);
        }
        self.queued_mut(|q| {
            let list = &mut q.entry(unit_type).1;
            if front {
                list.insert(0, improvement);
            } else {
                list.push(improvement);
            }
        });
    }

    /// `RemoveQueuedImprovement`: the first queued `improvement` (past the running one with `not_running`) dropped and
    /// refunded; the timer stopped when it was the running one, the entry erased when empty.
    pub fn remove_queued(&mut self, unit_type: u32, improvement: i32, not_running: bool) {
        let Some(at) = self.queued_mut(|q| {
            let entry = q.map.get_mut(&unit_type)?;
            let skip = usize::from(not_running);
            let at = entry.1.iter().skip(skip).position(|&x| x == improvement as u32).map(|p| p + skip)?;
            entry.1.remove(at);
            Some(at)
        }) else {
            return;
        };
        self.refund_improvement(unit_type, improvement, 1.0);
        self.queued_mut(|q| {
            let entry = q.entry(unit_type);
            if at == 0 {
                entry.0 = 0.0;
            }
            if entry.1.is_empty() {
                q.map.remove(&unit_type);
            }
        });
    }

    /// `AdvanceImprovement`: the queue's first improvement started when it can be done (instantly with instant build,
    /// else the world's time for its level); true when the queue is empty.
    pub fn advance(&mut self, unit_type: u32) -> bool {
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

    /// `RepairPointers`' requeue: each entry's improvements queued again (already paid), an entry left empty erased.
    pub fn requeue(&mut self) {
        let keys: Vec<u32> = self.queued_mut(|q| q.map.keys().copied().collect());
        for key in keys {
            let Some(list) = self.queued_mut(|q| q.map.get_mut(&key).map(|e| std::mem::take(&mut e.1))) else {
                continue;
            };
            for improvement in list {
                self.queue_improvement(key, improvement, false, true);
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
pub fn load_list<F: FnMut(i32, &mut EeUnitsPlayerSaveIo) -> i32>(list: &mut Vec<u32>, mut prim: F) -> i32 {
    let mut io = EeUnitsPlayerSaveIo::default();
    let mut result = prim(EE_UNITS_PLAYER_SAVE_READ_ULONG, &mut io);
    let size = io.i as u32;
    let mut element = EeUnitsPlayerSaveIo::default();
    for _ in 0..size {
        result = prim(EE_UNITS_PLAYER_SAVE_READ_ULONG, &mut element);
        list.push(element.i as u32);
    }
    result
}

/// `FSSaveVector<unsigned long>`: the size, then each element until a write fails.
pub fn save_list<F: FnMut(i32, &mut EeUnitsPlayerSaveIo) -> i32>(list: &[u32], mut prim: F) -> i32 {
    let mut result =
        prim(EE_UNITS_PLAYER_SAVE_WRITE_ULONG, &mut EeUnitsPlayerSaveIo { i: list.len() as i64, ..Default::default() });
    for &x in list {
        if result != 0 {
            break;
        }
        result = prim(EE_UNITS_PLAYER_SAVE_WRITE_ULONG, &mut EeUnitsPlayerSaveIo { i: x as i64, ..Default::default() });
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
    pub victory: bool,
    pub interface: bool,
}

pub trait PlayerServices: Sync {
    fn play_state(&self) -> PlayState;
    fn refresh_group(&self);
    fn play_slavery_sound(&self);
    fn redraw_minimap(&self);
    fn variant_factor(&self, unit_type: i64) -> f32;
}

static PLAYER_HOST: std::sync::OnceLock<&'static dyn PlayerServices> = std::sync::OnceLock::new();
pub fn ee_units_player_set_host(host: &'static dyn PlayerServices) {
    let _ = PLAYER_HOST.set(host);
}

/// Runs `f` on a live `World`-owned `Player` handle (placed or unplaced).
#[track_caller]
pub fn with_player<R>(player: u64, f: impl FnOnce(&crate::world::player::Player) -> R) -> Option<R> {
    if player == 0 {
        return None;
    }
    crate::world::game_hooks::with_world(|w| w.player_by_handle(player).map(f))
}

/// Runs `f` mutably on a live `World`-owned `Player` handle (placed or unplaced).
#[track_caller]
pub fn with_player_mut<R>(player: u64, f: impl FnOnce(&mut crate::world::player::Player) -> R) -> Option<R> {
    if player == 0 {
        return None;
    }
    crate::world::game_hooks::with_world_mut(|w| w.player_by_handle_mut(player).map(f))
}

/// `EEPlayerRefs(player)`: the player, the registered host and its statistics' series (None before a player was made).
pub fn refs_of(player: u64) -> Option<EeUnitsPlayerRefs> {
    let host = PLAYER_HOST.get().copied()?;
    let stats = with_player(player, |pl| pl.statistics.mStats.as_ptr().cast_const()).unwrap_or(std::ptr::null());
    Some(EeUnitsPlayerRefs { player: player as usize as *mut c_void, host, stats })
}

/// `EEPlayerRefs(player)` for the C++ (ee/EEPlayer.h's inline constructor; player/tech round 13: was EEPlayer.cpp's):
/// [`refs_of`] of a made player.
pub fn ee_units_player_refs(player: *const c_void) -> EeUnitsPlayerRefs {
    refs_of(player as usize as u64).expect("EEPlayerRefs before any player was made")
}

/// What a call needs: the player (the host's context), the host and the statistics.
#[derive(Clone, Copy)]
pub struct EeUnitsPlayerRefs {
    pub player: *mut c_void,
    pub host: &'static dyn PlayerServices,
    pub stats: *const EeUnitsPlayerStats,
}

/// A query copies its result from a borrowed simulation world. A result
/// cannot borrow the world across subsequent operations or callbacks.
pub(crate) trait PlayerQuery: Sized {
    type Output;
    fn read(self, w: &crate::World, player: u64) -> Self::Output;
    fn query(self, player: u64) -> Self::Output {
        crate::world::game_hooks::with_world(|w| self.read(w, player))
    }
}

struct PlayerTree;
impl PlayerQuery for PlayerTree {
    type Output = usize;
    fn read(self, w: &crate::World, p: u64) -> usize {
        tree::tree_raw(w.player_by_handle(p).and_then(|pl| pl.objects.mTechnologies))
    }
}
struct Price {
    node: crate::ids::TechNodeId,
    unit_class: i32,
}
impl PlayerQuery for Price {
    type Output = crate::tech::pricing::PreparedCost;
    fn read(self, w: &crate::World, _: u64) -> Self::Output {
        Self::Output::in_world(w, self.node, self.unit_class)
    }
}

impl FnHost {
    #[cfg(not(test))]
    fn refs(&self) -> EeUnitsPlayerRefs {
        EeUnitsPlayerRefs { player: self.player, host: self.f, stats: self.stats }
    }
    pub(crate) fn resolve(&self, other: i64) -> u64 {
        if other == 0 {
            self.player as u64
        } else {
            other as u64
        }
    }
    pub(crate) fn read<Q: PlayerQuery>(&self, q: Q) -> Q::Output {
        q.query(self.player as u64)
    }
}

pub struct FnHost {
    player: *mut c_void,
    f: &'static dyn PlayerServices,
    /// the player's statistics (its refs' `stats`: EEPlayer's virtuals in Rust, player_native.rs)
    stats: *const EeUnitsPlayerStats,
}

impl PlayerHost for FnHost {
    #[cfg(not(test))]
    fn diplomacy(&mut self) -> &mut dyn super::player_diplomacy::Diplomacy {
        self
    }
    fn live(&self) -> &FnHost {
        self
    }

    fn unit_info(&mut self, unit: u64) -> crate::units::player_units::EeUnitsPlayerUnit {
        crate::units::player_units::UnitQuery::Unit(unit).bookkeeping().map(|(_, info)| info).unwrap_or_default()
    }

    fn next_unit_info(&mut self, previous: i64) -> Option<(i64, crate::units::player_units::EeUnitsPlayerUnit)> {
        crate::units::player_units::UnitQuery::Next { player: self.player as u64, previous: previous as u64 }
            .bookkeeping()
    }

    fn call(&mut self, op: i32, io: &mut EeUnitsPlayerIo) -> i64 {
        #[cfg_attr(test, allow(unused_variables))]
        let (player, f, stats) = (self.player, self.f, self.stats);
        let direct = |op: i32, io: &mut EeUnitsPlayerIo| -> Option<i64> {
            if let Some(v) = crate::units::player_views::answer(player as u64, op, io) {
                return Some(v);
            }
            #[cfg(not(test))]
            if let Some(v) = crate::units::player_native::player(op, player as u64, io, (f, stats as usize)) {
                return Some(v);
            }
            None
        };
        if let Some(v) = direct(op, io) {
            return v;
        }
        let mut call = |op: i32, io: &mut EeUnitsPlayerIo| {
            direct(op, io).or_else(|| crate::units::player_lists::answer_player(player as u64, op, &io.i)).unwrap_or(0)
        };
        // the compound operations as the C++'s one-statement ones (player_split.rs, player_split_more.rs)
        if let Some(v) = crate::units::player_split::split(op, io, &mut call) {
            return v;
        }
        if let Some(v) = crate::units::player_split_more::split(op, io, &mut call) {
            return v;
        }
        call(op, io)
    }
}

/// Runs `body` over the player of `r`.
pub(crate) fn with_ref<R>(r: &EeUnitsPlayerRefs, body: impl FnOnce(&mut Player<FnHost>) -> R) -> R {
    let mut h = FnHost { player: r.player, f: r.host, stats: r.stats };
    body(&mut Player { h: &mut h, backing: PlayerBacking::World(r.player as usize as u64) })
}

/// `RepairPointers`' improvement requeue on `r`.
#[cfg(not(test))]
pub(crate) fn requeue(r: &EeUnitsPlayerRefs) {
    with_ref(r, |p| p.requeue());
}

/// The queue's own operations on unit type `a`: `what` 0 `EraseQueuedImprovements`, 1 `MoveQueuedImprovements(a, b)`,
/// 2 the portrait's improvement (the result: the first queued, 0x10 none).
pub fn ee_units_queued_op(q: &mut EeUnitsQueued, what: u32, a: u32, b: u32) -> u32 {
    match what {
        0 => {
            q.map.remove(&a);
        }
        1 => {
            if let Some(entry) = q.map.remove(&a) {
                q.map.insert(b, entry);
            }
        }
        _ => return q.map.get(&a).map_or(0x10, |e| e.1.first().copied().unwrap_or(0x10)),
    }
    0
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

#[cfg(test)]
#[path = "player_tests.rs"]
mod tests;
