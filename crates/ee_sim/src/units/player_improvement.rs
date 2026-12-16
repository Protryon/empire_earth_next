//! Read the linked class, upgrade and queue from the same player. A payment
//! can change all three, so the queue edit after payment resolves them again.
use super::*;
use crate::units::player_upgrades::{ClassAt, Quote, UpgradeLevel};

#[derive(Clone, Copy)]
pub(super) struct Order {
    pub unit_type: u32,
    pub index: i32,
}

impl Order {
    fn queue(self, fields: &EeUnitsPlayerFields) -> &[u32] {
        fields.mQueued.map.get(&self.unit_type).map_or(&[], |entry| entry.1.as_slice())
    }

    pub fn progress(self, base: i32, queue: &[u32]) -> (i32, i32) {
        let waiting = queue.iter().skip(1).filter(|&&x| x == self.index as u32).count() as i32;
        let running = i32::from(queue.first().copied() == Some(self.index as u32));
        (base.wrapping_add(waiting).wrapping_add(running), waiting)
    }
}

pub(super) struct Progress(pub Order);
impl PlayerQuery for Progress {
    type Output = Option<(i32, i32)>;
    fn read(self, world: &crate::World, player: u64) -> Self::Output {
        let order = self.0;
        let level = UpgradeLevel(order.unit_type, order.index).read(world, player)?;
        Some(order.progress(level, order.queue(&world.player_by_handle(player)?.fields)))
    }
}

pub(super) struct Offer {
    pub tech: i32,
    pub improvement: Improvement,
    pub level: i32,
    pub points: i32,
}

impl Offer {
    pub fn can_improve(&self) -> bool {
        let i = self.improvement;
        i.step > 0. && i.can_upgrade && i.cost.wrapping_add(i.total) <= i.points_max && i.level <= i.max_level
    }

    pub fn maxed(&self) -> bool {
        let i = self.improvement;
        i.cost.wrapping_add(self.points) > i.points_max || self.level > i.max_level
    }

    pub fn can_buy(&self, affordable: impl FnOnce(i32, f32) -> bool) -> Result<bool, Rejection> {
        let i = self.improvement;
        if !(i.step > 0. && i.can_upgrade) {
            return Ok(false);
        }
        // CanBuy alone compares the improvement points as unsigned words.
        if i.cost.wrapping_add(self.points) as u32 > i.points_max as u32 || self.level > i.max_level {
            return Err(Rejection::Improvements);
        }
        if affordable(self.tech, self.level as f32 * i.factor) {
            Ok(true)
        } else {
            Err(Rejection::Construction)
        }
    }
}

impl PlayerQuery for Order {
    type Output = Option<Offer>;
    fn read(self, world: &crate::World, player: u64) -> Self::Output {
        let class = ClassAt(self.unit_type as usize).read(world, player)?;
        if class.tech == crate::tech::tree::TECH_NONE {
            return None;
        }
        let (table, quote) = Quote(self.unit_type, self.index).read(world, player)?;
        let row = world.data.upgrade_by_addr(table);
        let limit = ee_data::world_constants::EEWorldConstant::kWorldUnitImprovementPointsMax;
        let improvement = quote.priced(self.index as usize, row.as_ref(), world.data.entry(limit as u32).mLongValue);
        let queue = self.queue(&world.player_by_handle(player)?.fields);
        let (level, _) = self.progress(improvement.level, queue);
        let points = queue
            .iter()
            .fold(improvement.total, |total, &item| total.wrapping_add(crate::units::improve::cost(item as i32)));
        Some(Offer { tech: class.tech, improvement, level, points })
    }
}

pub(super) struct ClassCharge {
    pub class: u64,
    pub index: i32,
}
impl PlayerQuery for ClassCharge {
    type Output = (u32, Option<(u64, f32)>);
    fn read(self, world: &crate::World, player: u64) -> Self::Output {
        let unit_type =
            crate::units::rec::ClassRef::Handle(self.class).resolve(world).map_or(0, |c| c.fields.mUnitType);
        (unit_type, Charge(Order { unit_type, index: self.index }).read(world, player))
    }
}

pub(super) struct Charge(pub Order);
impl PlayerQuery for Charge {
    type Output = Option<(u64, f32)>;
    fn read(self, world: &crate::World, player: u64) -> Self::Output {
        let class = ClassAt(self.0.unit_type as usize).read(world, player)?;
        if !class.improvements || class.tech == crate::tech::tree::TECH_NONE {
            return None;
        }
        let node = PlayerNode(class.tech).read(world, player)?;
        // A missing upgrade has factor zero and level -1.
        let scale = self.0.read(world, player).map_or(-0.0, |o| o.improvement.factor * o.level as f32);
        Some((node.to_raw(), scale))
    }
}

pub(super) struct CheckBuy(pub Order);
impl PlayerQuery for CheckBuy {
    type Output = Result<bool, Rejection>;
    fn read(self, world: &crate::World, player: u64) -> Self::Output {
        let Some(offer) = self.0.read(world, player) else { return Ok(false) };
        offer.can_buy(|tech, scale| {
            let Some(id) = PlayerNode(tech).read(world, player) else { return false };
            let price = Price { node: id.to_raw(), unit_class: 0 };
            payment::PriceCheck { price, check: Afford::Scaled(scale), count: 1 }.read(world, player)
        })
    }
}

pub(super) fn duration(world: &crate::World, index: u32, second: bool) -> i32 {
    let row = ee_data::world_constants::EEWorldConstant::kWorldImprovementTimeAreaEffect as u32;
    let entry = world.data.entry(row.wrapping_add(index));
    if second {
        entry.mLongValue2 as i32
    } else {
        entry.mLongValue
    }
}

pub(super) enum Advance {
    Missing,
    Empty,
    Started(Option<std::sync::Arc<crate::world::ui_posts::UiPosts>>),
}

/// Queue edits and their costs belong to one player. A paid purchase still
/// dispatches the player's virtual payment before it publishes the new entry.
pub(super) struct EconomyEdit<'w> {
    pub(super) world: &'w mut crate::World,
    player: u64,
}
impl EconomyEdit<'_> {
    pub(super) fn run<R>(
        owner: &dyn crate::world::game_hooks::GameWorld,
        player: u64,
        edit: impl FnOnce(&mut EconomyEdit<'_>) -> R,
    ) -> R {
        owner.update(|world| edit(&mut EconomyEdit { world, player }))
    }
    pub(super) fn settle(&mut self, price: Price, payment: Payment) {
        payment.apply(&mut Account::new(&mut *self.world, self.player, price));
    }
    pub(super) fn pay_class(&mut self, class: u64, index: i32) -> u32 {
        let (unit_type, charge) = ClassCharge { class, index }.read(self.world, self.player);
        if let Some((node, scale)) = charge {
            self.settle(Price { node, unit_class: 0 }, Payment::Improvement(scale));
        }
        unit_type
    }
    pub(super) fn pay_order(&mut self, order: Order) {
        if let Some((node, scale)) = Charge(order).read(self.world, self.player) {
            self.settle(Price { node, unit_class: 0 }, Payment::Improvement(scale));
        }
    }
    pub(super) fn queue(&mut self) -> &mut EeUnitsQueued {
        &mut self.world.player_by_handle_mut(self.player).expect("improvement owner").fields.mQueued
    }

    /// Price from the reduced queue, but reset the timer only after the refund.
    pub(super) fn cancel(&mut self, order: Order, not_running: bool) {
        let Some(at) = order.remove(self.queue(), not_running) else { return };
        if let Some((node, scale)) = Charge(order).read(self.world, self.player) {
            self.settle(Price { node, unit_class: 0 }, Payment::Refund { fraction: 1., improvement: Some(scale) });
        }
        order.finish_removal(self.queue(), at);
    }

    /// Each accepted order changes the quoted level of its successors.
    /// Repair never charges a second time and therefore has no callback.
    pub(super) fn requeue(&mut self) {
        let keys: Vec<_> = self.queue().map.keys().copied().collect();
        for unit_type in keys {
            let list = std::mem::take(&mut self.queue().entry(unit_type).1);
            for item in list {
                let order = Order { unit_type, index: item as i32 };
                if matches!(CheckBuy(order).read(self.world, self.player), Ok(true)) {
                    self.queue().entry(unit_type).1.push(item);
                }
            }
            if self.queue().entry(unit_type).1.is_empty() {
                self.queue().map.remove(&unit_type);
            }
        }
    }

    pub(super) fn advance(&mut self, unit_type: u32) -> Advance {
        let world = &mut *self.world;
        let player = self.player;
        let fields = &world.player_by_handle(player).expect("improvement owner").fields;
        let Some(entry) = fields.mQueued.map.get(&unit_type) else { return Advance::Missing };
        let Some(&index) = entry.1.first() else { return Advance::Empty };
        if ClassAt(unit_type as usize).read(world, player).is_none() {
            return Advance::Empty;
        }
        let order = Order { unit_type, index: index as i32 };
        let Some(offer) = order.read(world, player).filter(Offer::can_improve) else { return Advance::Missing };
        let time = if fields.mInstantBuild { 1. } else { duration(world, index, offer.improvement.level != 1) as f32 };
        world.player_by_handle_mut(player).unwrap().fields.mQueued.entry(unit_type).0 = time;
        Advance::Started(if CurrentPlayer.read(world, player) == Some(player) {
            GroupRefresh.read(world, player)
        } else {
            None
        })
    }

    pub(super) fn change_level(&mut self, order: Order, delta: i32) -> Option<(i32, i32)> {
        use crate::units::player_upgrades::UpgradeStats;
        let world = &mut *self.world;
        let index = order.unit_type as usize;
        let [base, flight, power, old] = UpgradeStats(index).read(world, self.player)?;
        let handle = *world.player_by_handle(self.player)?.objects.upgrades.get(index)?;
        let (upgrade, classes, data) = world.upgrade_with_data_mut(handle)?;
        let (class, projectile) = upgrade.linked_classes(classes);
        crate::units::improvement::change_level_with_classes(data, upgrade, class, projectile, order.index, delta);
        match order.index {
            8 => {
                let capacity = if base > 0 { flight } else { power };
                let stats = UpgradeStats(index).read(world, self.player).unwrap_or_default();
                crate::units::player_units::Capacity::from_stats(stats).rescale(
                    world,
                    self.player,
                    crate::units::player_units::ImprovedUnits(order.unit_type),
                    capacity,
                );
                None
            }
            9 if old != 0 => Some((old, upgrade.fields.mMaxHitPoints)),
            _ => None,
        }
    }
}

impl Order {
    pub(super) fn remove(self, queue: &mut EeUnitsQueued, not_running: bool) -> Option<usize> {
        let entry = queue.map.get_mut(&self.unit_type)?;
        let skip = usize::from(not_running);
        let at = entry.1.iter().skip(skip).position(|&x| x == self.index as u32)? + skip;
        entry.1.remove(at);
        Some(at)
    }
    pub(super) fn finish_removal(self, queue: &mut EeUnitsQueued, at: usize) {
        let entry = queue.entry(self.unit_type);
        if at == 0 {
            entry.0 = 0.;
        }
        if entry.1.is_empty() {
            queue.map.remove(&self.unit_type);
        }
    }
}
