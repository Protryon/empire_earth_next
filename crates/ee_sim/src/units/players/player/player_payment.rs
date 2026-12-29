//! One live account per operation. Price inputs are immutable while stock,
//! income and statistics can change between resource debits.
use super::*;
use crate::game_ids::ResourceType;
use crate::ids::{PlayerHandle, TechNodeId};
use crate::tech::pricing::{producer_number, PreparedCost};
use crate::units::player_stats::Statistic;
use ee_data::mod_events::{ScriptValue, SimEvent};

#[derive(Clone, Copy)]
pub struct Price {
    pub node: Option<TechNodeId>,
    /// What would make it; an improvement is priced without one.
    pub unit_class: Option<ClassId>,
}

/// Raw prices do not open an economy capture scope. A caller combining
/// admission and payment keeps both operations on its current ledger.
impl Price {
    /// Quote the same five amounts as PayImprovement, before a player
    /// with Metallurgy substitutes one metal for the other.
    pub(crate) fn improvement_cost(
        world: &crate::World,
        player: PlayerHandle,
        node: TechNodeId,
        scale: f32,
    ) -> [i32; 5] {
        let price = Self { node: Some(node), unit_class: None };
        let mut account = Account::new(world, Some(player), price);
        ResourceType::STOCKED.map(|resource| account.scaled_cost(resource, scale, 1))
    }

    /// The player, the technology and the producing unit type, as the mods have them.
    fn for_mods(self, world: &crate::World, player: Option<PlayerHandle>) -> [ScriptValue; 3] {
        let data = self.node.and_then(|node| world.tech().node_data(node));
        let technology = data.map_or(0, |data| data.fields.id.raw());
        let whole = |n: i32| ScriptValue::Whole(n.into());
        [world.script_player(player), whole(technology), whole(producer_number(self.unit_class))]
    }

    /// Whether a mod took the payment over: then nothing is taken.
    pub(super) fn paid_by_mod(self, world: &mut crate::World, player: Option<PlayerHandle>, fraction: f32) -> bool {
        if !world.hears(SimEvent::Payment) {
            return false;
        }
        let [player, technology, class] = self.for_mods(world, player);
        let args = [player, technology, class, ScriptValue::Number(fraction.into())];
        world.ask_mods(SimEvent::Payment, &args, ScriptValue::YesNo(true)) == ScriptValue::YesNo(false)
    }

    fn check(self, world: &crate::World, player: Option<PlayerHandle>, count: i32, check: Afford) -> bool {
        self.node.is_some() && PriceCheck { price: self, check, count }.read(world, player)
    }
    pub fn can_afford_scaled(self, world: &crate::World, player: Option<PlayerHandle>, scale: f32, count: i32) -> bool {
        self.check(world, player, count, Afford::Scaled(scale))
    }
    pub fn can_afford_single(self, world: &crate::World, player: Option<PlayerHandle>, count: i32) -> bool {
        self.check(world, player, count, Afford::Single)
    }
    pub fn can_afford(self, world: &crate::World, player: Option<PlayerHandle>, count: i32) -> bool {
        self.check(world, player, count, Afford::Either)
    }
}

pub(super) enum Afford {
    Scaled(f32),
    Single,
    Either,
}

pub(super) struct PriceCheck {
    pub price: Price,
    pub check: Afford,
    pub count: i32,
}
impl PlayerQuery for PriceCheck {
    type Output = bool;
    fn read(self, world: &crate::World, player: Option<crate::ids::PlayerHandle>) -> bool {
        self.check.test(&mut Account::new(world, player, self.price), self.count)
    }
}

impl Afford {
    pub(super) fn test(self, account: &mut impl Funds, count: i32) -> bool {
        match self {
            Self::Scaled(scale) => account.covers_scaled(scale, count),
            Self::Single => account.covers_single(count),
            Self::Either => account.covers_scaled(1., count) || account.covers_single(count),
        }
    }
}

pub(super) enum Payment {
    Technology(f32),
    Improvement(f32),
    Refund { fraction: f32, improvement: Option<f32> },
}

impl Payment {
    pub(super) fn apply(self, account: &mut impl Ledger) {
        match self {
            Self::Technology(fraction) => account.pay(fraction),
            Self::Improvement(scale) => account.pay_improvement(scale),
            Self::Refund { fraction, improvement } => {
                for i in ResourceType::STOCKED {
                    let cost = account.cost(i);
                    let cost = improvement.map_or(cost, |scale| trunc_long(cost as f32 * scale + 0.0001));
                    let amount = trunc_long(account.scale_cost(cost) as f32 * fraction);
                    account.add(i, amount);
                }
            }
        }
    }
}

/// Gold and iron, which pay for each other with metallurgy.
fn is_metal(resource: ResourceType) -> bool {
    resource == ResourceType::GOLD || resource == ResourceType::IRON
}

pub(super) trait Funds {
    fn cost(&mut self, resource: ResourceType) -> i32;
    fn scale_cost(&mut self, cost: i32) -> i32;
    fn cap(&self, resource: ResourceType) -> i32;
    fn metals(&self) -> Metals;
    fn metallurgy(&mut self) -> bool;
    fn node_info(&mut self) -> Node;
    fn stats_last(&self, series: Statistic) -> u32;
    /// The mods' word on whether the player can pay.
    fn after_mods(&self, _check: Afford, _count: i32, affordable: bool) -> bool {
        affordable
    }
    /// `ScaleCost((long)(GetCost(r) * scale + 0.0001f)) * count`
    fn scaled_cost(&mut self, resource: ResourceType, scale: f32, count: i32) -> i32 {
        let cost = self.cost(resource) as f32 * scale + 0.0001;
        self.scale_cost(trunc_long(cost)).wrapping_mul(count)
    }

    /// `CanAffordScaled`: every resource covers its scaled cost (with metallurgy iron and gold together).
    fn covers_scaled(&mut self, scale: f32, count: i32) -> bool {
        let mut result = true;
        for i in ResourceType::STOCKED {
            if !result {
                break;
            }
            let amount = self.cap(i);
            result = amount >= self.scaled_cost(i, scale, count);
            if !result && is_metal(i) && self.metallurgy() {
                let cost = self.scaled_cost(ResourceType::IRON, scale, count).wrapping_add(self.scaled_cost(
                    ResourceType::GOLD,
                    scale,
                    count,
                ));
                if self.metals().covers(cost) {
                    result = true;
                }
            }
        }
        self.after_mods(Afford::Scaled(scale), count, result)
    }

    /// `CanAffordSingleResource`: the node's cost resource alone (or any one of the five, or iron and gold together
    /// with metallurgy) covers the cost, and the required statistic is reached.
    fn covers_single(&mut self, count: i32) -> bool {
        let n = self.node_info();
        let mut result = false;
        if n.cost_resource == ResourceType::NONE || n.required_value == 0 {
            return self.after_mods(Afford::Single, count, false);
        }
        if n.cost_resource != ResourceType::ANY && {
            let have = self.cap(n.cost_resource);
            let cost = self.cost(n.cost_resource);
            have >= self.scale_cost(cost).wrapping_mul(count)
        } {
            result = true;
        } else {
            for i in ResourceType::STOCKED {
                if result {
                    break;
                }
                let amount = self.cap(i);
                let cost = self.cost(i);
                result = amount >= self.scale_cost(cost).wrapping_mul(count);
                if !result && is_metal(i) && self.metallurgy() {
                    let iron = self.cost(ResourceType::IRON) as f32 + 0.0001;
                    let iron = self.scale_cost(trunc_long(iron)).wrapping_mul(count);
                    let gold = self.cost(ResourceType::GOLD) as f32 + 0.0001;
                    let cost = iron.wrapping_add(self.scale_cost(trunc_long(gold)).wrapping_mul(count));
                    if self.metals().covers(cost) {
                        result = true;
                    }
                }
            }
        }
        if result {
            let last = n.required_statistic.map_or(0, |s| self.stats_last(s));
            if last < n.required_value as u32 {
                result = false;
            }
        }
        self.after_mods(Afford::Single, count, result)
    }
}

pub(super) trait Ledger: Funds {
    fn take(&mut self, resource: ResourceType, amount: i32);
    fn add(&mut self, resource: ResourceType, amount: i32);
    fn lower_stat(&mut self, series: Statistic, value: i32);
    /// `TakeResource` of iron and gold for `cost`, the larger of the two paying what the other cannot.
    fn take_gold_and_iron(&mut self, cost: i32, metals: Metals) {
        let (larger, smaller, balance) = if metals.gold >= metals.iron {
            (ResourceType::GOLD, ResourceType::IRON, metals.iron)
        } else {
            (ResourceType::IRON, ResourceType::GOLD, metals.gold)
        };
        self.take(larger, cost.wrapping_sub(balance));
        // The first debit may have changed the other balance.
        let remaining = self.cap(smaller);
        self.take(smaller, remaining);
    }

    /// `ScaleCost((long)(GetCost(r) * fraction))` (`Pay`'s: no `+ 0.0001f`)
    fn pay_cost(&mut self, resource: ResourceType, fraction: f32) -> i32 {
        let cost = self.cost(resource) as f32 * fraction;
        self.scale_cost(trunc_long(cost))
    }

    /// `EEPlayer::Pay`: a single resource's cost when it can be paid so (and the required statistic lowered), else
    /// each resource's, iron and gold covering each other with metallurgy.
    fn pay(&mut self, fraction: f32) {
        if self.covers_single(1) {
            let n = self.node_info();
            if n.cost_resource == ResourceType::ANY {
                for i in ResourceType::STOCKED {
                    let cost = self.pay_cost(i, fraction);
                    if self.cap(i) >= cost {
                        self.take(i, cost);
                        break;
                    }
                }
            } else {
                let cost = self.pay_cost(n.cost_resource, fraction);
                let resource = n.cost_resource;
                if cost > self.cap(resource) {
                    if is_metal(resource) && self.metals().covers(cost) && self.metallurgy() {
                        let metals = self.metals();
                        self.take_gold_and_iron(cost, metals);
                    }
                } else {
                    self.take(resource, cost);
                }
            }
            if let Some(stat) = n.required_statistic {
                self.lower_stat(stat, n.required_value);
            }
            return;
        }
        let mut insufficient = false;
        let mut only_interchangeable = true;
        for i in ResourceType::STOCKED {
            let cost = self.pay_cost(i, fraction);
            if cost <= self.cap(i) {
                continue;
            }
            insufficient = true;
            if !is_metal(i) {
                only_interchangeable = false;
                break;
            }
        }
        if insufficient {
            if only_interchangeable && self.metallurgy() {
                let gold = self.pay_cost(ResourceType::GOLD, fraction);
                let iron = self.pay_cost(ResourceType::IRON, fraction);
                let cost = gold.wrapping_add(iron);
                let metals = self.metals();
                if metals.covers(cost) {
                    self.take_gold_and_iron(cost, metals);
                    for i in ResourceType::STOCKED {
                        if !is_metal(i) {
                            let other = self.pay_cost(i, fraction);
                            self.take(i, other);
                        }
                    }
                }
            }
        } else {
            for i in ResourceType::STOCKED {
                let cost = self.pay_cost(i, fraction);
                if cost > self.cap(i) {
                    return;
                }
                self.take(i, cost);
            }
        }
    }

    /// `EEPlayer::PayImprovement`: each resource's cost at the queued level; a short gold or iron paid by the other.
    fn pay_improvement(&mut self, scale: f32) {
        for i in ResourceType::STOCKED {
            let cost = self.scaled_cost(i, scale, 1);
            let balance = self.cap(i);
            if balance.wrapping_sub(cost) < 0 {
                if is_metal(i) {
                    let other = if i == ResourceType::IRON { ResourceType::GOLD } else { ResourceType::IRON };
                    self.take(other, cost.wrapping_sub(balance));
                    let remaining = self.cap(i);
                    self.take(i, remaining);
                }
            } else {
                self.take(i, cost);
            }
        }
    }
}

pub(super) struct Account<W> {
    world: W,
    player: Option<PlayerHandle>,
    price: Price,
    prepared: Option<PreparedCost>,
}

impl<W> Account<W> {
    pub(super) fn new(world: W, player: Option<PlayerHandle>, price: Price) -> Self {
        Self { world, player, price, prepared: None }
    }
}

fn balance(saved: &EeUnitsPlayerSaved, resource: ResourceType) -> i32 {
    saved.resource_caps.get(resource.index()).copied().unwrap_or(0)
}

impl<W: std::borrow::Borrow<crate::World>> Account<W> {
    fn player(&self) -> &crate::world::Player {
        self.world.borrow().player_by_handle(self.player).expect("live resource owner")
    }
}

impl<W: std::borrow::Borrow<crate::World>> Funds for Account<W> {
    fn cost(&mut self, resource: ResourceType) -> i32 {
        // A single-resource check may reject the node without ever pricing
        // it. Prepare lazily and record each actual GetCost in the original order.
        let price = self.prepared.get_or_insert_with(|| {
            let id = self.price.node.expect("live node");
            PreparedCost::in_world(self.world.borrow(), id, self.price.unit_class)
        });
        price.resource(self.world.borrow(), resource, 1.)
    }
    fn scale_cost(&mut self, cost: i32) -> i32 {
        self.player().computer.as_deref().map_or(cost, |cp| cp.fields.scale_cost(cost))
    }
    fn cap(&self, resource: ResourceType) -> i32 {
        balance(&self.player().saved, resource)
    }
    fn metals(&self) -> Metals {
        Metals::read(&self.player().saved)
    }
    fn metallurgy(&mut self) -> bool {
        crate::units::player_civ::has_power_in(self.world.borrow(), self.player, METALLURGY)
    }
    fn node_info(&mut self) -> Node {
        self.price.node.and_then(|id| NodeInfo(id).read(self.world.borrow(), self.player)).unwrap_or_default()
    }
    fn stats_last(&self, series: Statistic) -> u32 {
        self.player().stats_store.last(series)
    }
    fn after_mods(&self, check: Afford, count: i32, affordable: bool) -> bool {
        let world = self.world.borrow();
        if !world.hears(SimEvent::CanAfford) {
            return affordable;
        }
        let (scale, single) = match check {
            Afford::Scaled(scale) => (scale, false),
            _ => (1., true),
        };
        let [player, technology, class] = self.price.for_mods(world, self.player);
        let (scale, count) = (ScriptValue::Number(scale.into()), ScriptValue::Whole(count.into()));
        let args = [player, technology, class, scale, count, ScriptValue::YesNo(single)];
        world.inquire_yes(SimEvent::CanAfford, &args, affordable)
    }
}

const METALLURGY: crate::ids::CivPower = ee_data::known::civ_power::METALLURGY;

impl Ledger for Account<&mut crate::World> {
    fn take(&mut self, resource: ResourceType, amount: i32) {
        if let Some(player) = self.player {
            crate::units::player_kind::charge_resource_in(self.world, player, resource, amount);
        }
    }
    fn add(&mut self, resource: ResourceType, amount: i32) {
        if let Some(player) = self.player {
            crate::units::player_kind::add_resource_in(self.world, player, resource, amount);
        }
    }
    fn lower_stat(&mut self, series: Statistic, value: i32) {
        crate::units::player_stats::series(self.player, series).lower_in(self.world, value);
    }
}

#[cfg(test)]
pub(super) struct TestAccount<'a, 'p, H: PlayerHost + ?Sized> {
    pub player: &'a mut Player<'p, H>,
    pub price: Price,
}

#[cfg(test)]
impl<H: PlayerHost + ?Sized> Funds for TestAccount<'_, '_, H> {
    fn cost(&mut self, resource: ResourceType) -> i32 {
        self.player.h.cost(self.price.node, resource, self.price.unit_class)
    }
    fn scale_cost(&mut self, cost: i32) -> i32 {
        self.player.h.scale_cost(cost)
    }
    fn cap(&self, resource: ResourceType) -> i32 {
        let PlayerBacking::Test { saved, .. } = &self.player.backing else { unreachable!() };
        balance(&saved.borrow(), resource)
    }
    fn metals(&self) -> Metals {
        let PlayerBacking::Test { saved, .. } = &self.player.backing else { unreachable!() };
        Metals::read(&saved.borrow())
    }
    fn metallurgy(&mut self) -> bool {
        self.player.h.civ_power(METALLURGY)
    }
    fn node_info(&mut self) -> Node {
        self.player.h.node_info(self.price.node)
    }
    fn stats_last(&self, series: Statistic) -> u32 {
        let PlayerBacking::Test { stats, .. } = &self.player.backing else { unreachable!() };
        stats.map_or(0, |s| s.last(series))
    }
}

#[cfg(test)]
impl<H: PlayerHost + ?Sized> Ledger for TestAccount<'_, '_, H> {
    fn take(&mut self, resource: ResourceType, amount: i32) {
        self.player.h.take(resource, amount);
    }
    fn add(&mut self, resource: ResourceType, amount: i32) {
        self.player.h.add(resource, amount);
    }
    fn lower_stat(&mut self, series: Statistic, value: i32) {
        self.player.h.lower_stat(series, value);
    }
}
