//! Read the linked class, upgrade and queue from the same player. A payment
//! can change all three, so the queue edit after payment resolves them again.
use super::*;
use crate::ids::{PlayerHandle, TechNodeId, UnitClassHandle, UnitHandle};
use crate::units::player_upgrades::{ClassAt, Quote, UpgradeLevel};

#[derive(Clone, Copy)]
pub(crate) struct Order {
    pub unit_type: u32,
    pub index: i32,
}

impl Order {
    #[cfg(not(test))]
    pub(crate) fn level_in(self, world: &crate::World, player: Option<PlayerHandle>) -> i32 {
        let level = Progress(self).read(world, player).map_or(-1, |(level, _)| level);
        crate::units::player_econ::game::record_level(world, player, self, level);
        level
    }

    /// Prefer a waiting entry over the running one. Recount after every
    /// removal because the last matching order may now be running.
    pub(crate) fn cancel_next(self, world: &mut crate::World, player: PlayerHandle) {
        let waiting = Progress(self).read(world, Some(player)).map_or(0, |(_, count)| count);
        #[cfg(not(test))]
        crate::units::player_econ::game::record_waiting(world, Some(player), self, waiting);
        let not_running = waiting != 0;
        PlayerEdit { world, player }.cancel(self, not_running);
        #[cfg(not(test))]
        crate::units::player_econ::game::record_removal(world, Some(player), self, not_running);
    }

    pub(super) fn enqueue(self, queue: &mut EeUnitsQueued, front: bool) {
        let list = &mut queue.entry(self.unit_type).1;
        if front {
            list.insert(0, self.index as u32);
        } else {
            list.push(self.index as u32);
        }
    }

    fn queue(self, fields: &EeUnitsPlayerFields) -> &[u32] {
        fields.mQueued.map.get(&self.unit_type).map_or(&[], |entry| entry.1.as_slice())
    }

    pub fn progress(self, base: i32, queue: &[u32]) -> (i32, i32) {
        let waiting = queue.iter().skip(1).filter(|&&x| x == self.index as u32).count() as i32;
        let running = i32::from(queue.first().copied() == Some(self.index as u32));
        (base.wrapping_add(waiting).wrapping_add(running), waiting)
    }
}

pub(in crate::units) struct Progress(pub Order);
impl PlayerQuery for Progress {
    type Output = Option<(i32, i32)>;
    fn read(self, world: &crate::World, player: Option<crate::ids::PlayerHandle>) -> Self::Output {
        let order = self.0;
        let level = UpgradeLevel(order.unit_type, order.index).read(world, player)?;
        Some(order.progress(level, order.queue(&world.player_by_handle(player)?.fields)))
    }
}

pub(crate) struct Offer {
    pub class: UnitClassHandle,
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

    /// Saved orders have already spent their resources. Recheck the class,
    /// levels and upgrade points against the current rules, even at zero stock.
    pub(super) fn can_resume(&self) -> bool {
        matches!(self.can_buy(|_, _| true), Ok(Some(_)))
    }

    pub fn can_buy(&self, affordable: impl FnOnce(i32, f32) -> bool) -> Result<Option<UnitClassHandle>, Rejection> {
        let i = self.improvement;
        if !(i.step > 0. && i.can_upgrade) {
            return Ok(None);
        }
        // CanBuy alone compares the improvement points as unsigned words.
        if i.cost.wrapping_add(self.points) as u32 > i.points_max as u32 || self.level > i.max_level {
            return Err(Rejection::Improvements);
        }
        if affordable(self.tech, self.level as f32 * i.factor) {
            Ok(Some(self.class))
        } else {
            Err(Rejection::Construction)
        }
    }
}

impl PlayerQuery for Order {
    type Output = Option<Offer>;
    fn read(self, world: &crate::World, player: Option<crate::ids::PlayerHandle>) -> Self::Output {
        let class = ClassAt(self.unit_type as usize).read(world, player)?;
        if class.tech == crate::tech::tree::TECH_NONE {
            return None;
        }
        let (table, quote) = Quote(self.unit_type, self.index).read(world, player)?;
        let row = table.and_then(|table| table.fields(&world.data));
        let limit = ee_data::world_constants::EEWorldConstant::kWorldUnitImprovementPointsMax;
        let improvement = quote.priced(self.index as usize, row.as_ref(), world.data.entry(limit as u32).mLongValue);
        let queue = self.queue(&world.player_by_handle(player)?.fields);
        let (level, _) = self.progress(improvement.level, queue);
        let points = queue
            .iter()
            .fold(improvement.total, |total, &item| total.wrapping_add(crate::units::improve::cost(item as i32)));
        Some(Offer { class: class.handle?, tech: class.tech, improvement, level, points })
    }
}

pub(super) struct ClassCharge {
    pub class: UnitClassHandle,
    pub index: i32,
}
impl PlayerQuery for ClassCharge {
    type Output = (u32, Option<(TechNodeId, f32)>);
    fn read(self, world: &crate::World, player: Option<crate::ids::PlayerHandle>) -> Self::Output {
        let unit_type =
            crate::units::rec::ClassRef::Handle(Some(self.class)).resolve(world).map_or(0, |c| c.fields.mUnitType);
        (unit_type, Charge(Order { unit_type, index: self.index }).read(world, player))
    }
}

pub(super) struct Charge(pub Order);
impl PlayerQuery for Charge {
    type Output = Option<(TechNodeId, f32)>;
    fn read(self, world: &crate::World, player: Option<crate::ids::PlayerHandle>) -> Self::Output {
        let class = ClassAt(self.0.unit_type as usize).read(world, player)?;
        if !class.improvements || class.tech == crate::tech::tree::TECH_NONE {
            return None;
        }
        let node = PlayerNode(class.tech).read(world, player)?;
        // A missing upgrade has factor zero and level -1.
        let scale = self.0.read(world, player).map_or(-0.0, |o| o.improvement.factor * o.level as f32);
        Some((node, scale))
    }
}

pub(in crate::units) struct CheckBuy(pub Order);
impl PlayerQuery for CheckBuy {
    type Output = Result<Option<UnitClassHandle>, Rejection>;
    fn read(self, world: &crate::World, player: Option<crate::ids::PlayerHandle>) -> Self::Output {
        let Some(offer) = self.0.read(world, player) else { return Ok(None) };
        offer.can_buy(|tech, scale| {
            let Some(id) = PlayerNode(tech).read(world, player) else { return false };
            let price = Price { node: Some(id), unit_class: 0 };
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

pub(in crate::units) enum Advance {
    Missing,
    Empty,
    /// The local player's group panel refreshes.
    Started,
}

impl PlayerEdit<'_> {
    pub(super) fn settle(&mut self, price: Price, payment: Payment) {
        if let Payment::Technology(fraction) = payment {
            if price.paid_by_mod(self.world, Some(self.player), fraction) {
                return;
            }
        }
        payment.apply(&mut Account::new(&mut *self.world, Some(self.player), price));
    }
    #[cfg(not(test))]
    pub(in crate::units) fn pay_technology(&mut self, node: Option<TechNodeId>, unit_class: i32, fraction: f32) {
        self.settle(Price { node, unit_class }, Payment::Technology(fraction));
    }

    #[cfg(not(test))]
    pub(in crate::units) fn buy_and_queue(&mut self, order: Order) {
        let Ok(Some(class)) = CheckBuy(order).read(self.world, Some(self.player)) else { return };
        let scope = Some(self.player)
            .and_then(|buyer| crate::cp::player_game::improvement_scope(self.world, buyer, class, order.index));
        self.pay_class(class, order.index);
        if let Some(scope) = scope {
            scope.finish_event(self.world);
        }
        order.enqueue(self.queue(), false);
    }

    pub(super) fn pay_class(&mut self, class: UnitClassHandle, index: i32) -> u32 {
        let (unit_type, charge) = ClassCharge { class, index }.read(self.world, Some(self.player));
        if let Some((node, scale)) = charge {
            self.settle(Price { node: Some(node), unit_class: 0 }, Payment::Improvement(scale));
        }
        unit_type
    }
    pub(super) fn pay_order(&mut self, order: Order) {
        if let Some((node, scale)) = Charge(order).read(self.world, Some(self.player)) {
            self.settle(Price { node: Some(node), unit_class: 0 }, Payment::Improvement(scale));
        }
    }
    pub(super) fn queue(&mut self) -> &mut EeUnitsQueued {
        &mut self.world.player_by_handle_mut(self.player).expect("improvement owner").fields.mQueued
    }

    #[cfg(test)]
    pub(super) fn enqueue_if_available(&mut self, order: Order, front: bool) {
        if matches!(CheckBuy(order).read(self.world, Some(self.player)), Ok(Some(_))) {
            order.enqueue(self.queue(), front);
        }
    }

    /// Price from the reduced queue, but reset the timer only after the refund.
    pub(super) fn cancel(&mut self, order: Order, not_running: bool) {
        let Some(at) = order.remove(self.queue(), not_running) else { return };
        if let Some((node, scale)) = Charge(order).read(self.world, Some(self.player)) {
            self.settle(
                Price { node: Some(node), unit_class: 0 },
                Payment::Refund { fraction: 1., improvement: Some(scale) },
            );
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
                if order.read(self.world, Some(self.player)).as_ref().is_some_and(Offer::can_resume) {
                    order.enqueue(self.queue(), false);
                }
            }
            if self.queue().entry(unit_type).1.is_empty() {
                self.queue().map.remove(&unit_type);
            }
        }
    }

    pub(in crate::units) fn advance(&mut self, unit_type: u32) -> Advance {
        let world = &mut *self.world;
        let player = self.player;
        let fields = &world.player_by_handle(player).expect("improvement owner").fields;
        let Some(entry) = fields.mQueued.map.get(&unit_type) else { return Advance::Missing };
        let Some(&index) = entry.1.first() else { return Advance::Empty };
        if ClassAt(unit_type as usize).read(world, Some(player)).is_none() {
            return Advance::Empty;
        }
        let order = Order { unit_type, index: index as i32 };
        let Some(offer) = order.read(world, Some(player)).filter(Offer::can_improve) else {
            return Advance::Missing;
        };
        let time = if fields.mInstantBuild { 1. } else { duration(world, index, offer.improvement.level != 1) as f32 };
        world.player_by_handle_mut(player).unwrap().fields.mQueued.entry(unit_type).0 = time;
        if CurrentPlayer.read(world, Some(player)) == Some(player) {
            crate::world::ui_posts::UiPost::RefreshGroup.queue(world);
        }
        Advance::Started
    }

    pub(super) fn change_level(&mut self, order: Order, delta: i32) -> Option<(i32, i32)> {
        use crate::units::player_upgrades::UpgradeStats;
        let world = &mut *self.world;
        let index = order.unit_type as usize;
        let [base, flight, power, old] = UpgradeStats(index).read(world, Some(self.player))?;
        let handle = *world.player_by_handle(self.player)?.objects.upgrades.get(index)?;
        let (upgrade, classes, data) = world.upgrade_with_data_mut(handle)?;
        let (class, projectile) = upgrade.linked_classes(classes);
        crate::units::improvement::change_level_with_classes(data, upgrade, class, projectile, order.index, delta);
        match order.index {
            8 => {
                let capacity = if base > 0 { flight } else { power };
                let stats = UpgradeStats(index).read(world, Some(self.player)).unwrap_or_default();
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

/// A sight sweep snapshots complex handles. A hit point sweep only
/// snapshots membership, since earlier notifications may change health.
enum LevelNotice {
    Sight(Vec<UnitHandle>, bool),
    Selected(crate::world::ui_posts::IconRefresh),
}

struct HealthChange {
    units: std::vec::IntoIter<UnitHandle>,
    old: i32,
    new: i32,
}

impl HealthChange {
    fn resume(&mut self, world: &mut crate::World) -> Option<LevelNotice> {
        for unit in self.units.by_ref() {
            let u = crate::units::player_views::unit_info(world, unit);
            let Some(value) = u.rescaled_health(self.old, self.new) else { continue };
            if let Some(ui) = crate::units::eu_body::set_points_in(world, Some(unit), i64::from(value)) {
                return Some(LevelNotice::Selected(ui));
            }
        }
        None
    }
}

#[cfg(test)]
#[test]
fn health_upgrade_rounds_up_and_skips_unfinished_and_dead_units() {
    let mut world = crate::World::new();
    let units = [(3, true), (7, false), (0, true)].map(|(hp, built)| {
        let (id, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let u = world.units_mut().get_mut(id).unwrap();
        u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        u.unit.mComplexUnit = Some(id);
        u.unit.mHitPoints = hp;
        u.complex.mIsBuilt = built;
        (id, UnitHandle::from_u64(handle).unwrap())
    });
    let mut change = HealthChange { units: units.map(|(_, handle)| handle).to_vec().into_iter(), old: 10, new: 15 };
    assert!(change.resume(&mut world).is_none());
    assert_eq!(units.map(|(id, _)| world.units().get(id).unwrap().unit.mHitPoints), [5, 7, 0]);
}

impl<H: PlayerHost + ?Sized> Player<'_, H> {
    pub(in crate::units) fn apply_level(
        &mut self,
        session: &dyn crate::world::game_hooks::GameWorld,
        player: PlayerHandle,
        (unit_type, index): (i32, i32),
        lower: bool,
        sim_world: &mut crate::World,
    ) {
        use crate::units::player_units::ImprovedUnits;
        use std::ops::ControlFlow;
        #[cfg(not(test))]
        let mut capture = crate::units::player_econ::game::GameEcon::improvement(session, Some(player));
        #[cfg(not(test))]
        let mut first = Some(&mut capture);
        #[cfg(not(test))]
        let mut trace = None;
        let mut health: Option<HealthChange> = None;
        let mut before = index == 11;
        let advance =
            |world: &mut crate::World, unit_type: u32, before: &mut bool, health: &mut Option<HealthChange>| {
                let order = Order { unit_type, index };
                let edit = &mut PlayerEdit { world, player };
                let sight = |edit: &PlayerEdit<'_>| {
                    ImprovedUnits(unit_type)
                        .read(edit.world, Some(player))
                        .into_iter()
                        .filter_map(|(_, u)| u.complex)
                        .collect::<Vec<_>>()
                };
                if let Some(pass) = health {
                    return pass.resume(edit.world);
                }
                if *before {
                    crate::units::player_upgrades::UpgradeStats(unit_type as usize).read(edit.world, Some(player))?;
                    *before = false;
                    let units = sight(edit);
                    if !units.is_empty() {
                        return Some(LevelNotice::Sight(units, false));
                    }
                }
                let change = edit.change_level(order, if lower { -1 } else { 1 });
                if index == 11 {
                    return Some(LevelNotice::Sight(sight(edit), true));
                }
                let (old, new) = change?;
                let units = ImprovedUnits(unit_type)
                    .read(edit.world, Some(player))
                    .into_iter()
                    .map(|(unit, _)| unit)
                    .collect::<Vec<_>>()
                    .into_iter();
                health.insert(HealthChange { units, old, new }).resume(edit.world)
            };
        loop {
            let notice = sim_world.prepare_update(|_world| {
                #[cfg(not(test))]
                if let Some(capture) = first.take() {
                    trace = Some(capture.start(_world, Some(player)));
                }
                // An invalid type still produces a capture, without draining pending outputs.
                let Ok(ty) = u32::try_from(unit_type) else { return ControlFlow::Break(None) };
                let before = &mut before;
                let health = &mut health;
                ControlFlow::Continue(move |world: &mut crate::World| advance(world, ty, before, health))
            });
            match notice {
                None => break,
                Some(LevelNotice::Sight(units, on)) => {
                    for unit in units {
                        self.h.complex_sight(session, unit, on, sim_world);
                    }
                    if on {
                        break;
                    }
                }
                Some(LevelNotice::Selected(ui)) => {
                    ui.deliver(sim_world);
                }
            }
        }
        #[cfg(not(test))]
        if let Some(trace) = trace {
            trace.finish(unit_type, index, lower, sim_world);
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
