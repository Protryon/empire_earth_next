//! Read the linked class, upgrade and queue from the same player. A payment
//! can change all three, so the queue edit after payment resolves them again.
use super::*;
use crate::game_ids::EEImprovementKind;
use crate::ids::{ClassId, PlayerHandle, TechNodeId, TechnologyId, UnitClassHandle, UnitHandle};
use crate::units::improvement::StatChange;
use crate::units::player_upgrades::{ClassAt, Quote, UpgradeLevel};

/// One level of one improvement for a player's units of one type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Order {
    pub unit_type: ClassId,
    pub kind: EEImprovementKind,
}

impl Order {
    /// The two words of the economy's recording.
    pub(in crate::units) fn words(self) -> [i32; 2] {
        [self.unit_type.raw().into(), self.kind as i32]
    }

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
            list.insert(0, self.kind);
        } else {
            list.push(self.kind);
        }
    }

    fn queue(self, fields: &EeUnitsPlayerFields) -> &[EEImprovementKind] {
        fields.queued.map.get(&self.unit_type).map_or(&[], |entry| entry.1.as_slice())
    }

    pub fn progress(self, base: i32, queue: &[EEImprovementKind]) -> (i32, i32) {
        let waiting = queue.iter().skip(1).filter(|&&x| x == self.kind).count() as i32;
        let running = i32::from(queue.first().copied() == Some(self.kind));
        (base.wrapping_add(waiting).wrapping_add(running), waiting)
    }
}

pub(in crate::units) struct Progress(pub Order);
impl PlayerQuery for Progress {
    type Output = Option<(i32, i32)>;
    fn read(self, world: &crate::World, player: Option<crate::ids::PlayerHandle>) -> Self::Output {
        let order = self.0;
        let level = UpgradeLevel(order).read(world, player)?;
        Some(order.progress(level, order.queue(&world.player_by_handle(player)?.fields)))
    }
}

pub(crate) struct Offer {
    pub class: UnitClassHandle,
    pub tech: TechnologyId,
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

    pub fn can_buy(
        &self,
        affordable: impl FnOnce(TechnologyId, f32) -> bool,
    ) -> Result<Option<UnitClassHandle>, Rejection> {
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
        let class = ClassAt(self.unit_type).read(world, player)?;
        let tech = class.tech?;
        let (table, quote) = Quote(self).read(world, player)?;
        let row = table.and_then(|table| table.fields(&world.data));
        let limit = ee_data::world_constants::EEWorldConstant::kWorldUnitImprovementPointsMax;
        let improvement = quote.priced(self.kind, row.as_ref(), world.data.entry(limit as u32).long_value);
        let queue = self.queue(&world.player_by_handle(player)?.fields);
        let (level, _) = self.progress(improvement.level, queue);
        let points =
            queue.iter().fold(improvement.total, |total, &item| total.wrapping_add(crate::units::improve::cost(item)));
        Some(Offer { class: class.handle?, tech, improvement, level, points })
    }
}

pub(super) struct ClassCharge {
    pub class: UnitClassHandle,
    pub kind: EEImprovementKind,
}
impl PlayerQuery for ClassCharge {
    /// The class's type, `None` when the class is gone, and what one more level costs.
    type Output = (Option<ClassId>, Option<(TechNodeId, f32)>);
    fn read(self, world: &crate::World, player: Option<crate::ids::PlayerHandle>) -> Self::Output {
        let unit_type =
            crate::units::rec::ClassRef::Handle(Some(self.class)).resolve(world).map(|c| c.fields.unit_type);
        let charge = unit_type.and_then(|unit_type| Charge(Order { unit_type, kind: self.kind }).read(world, player));
        (unit_type, charge)
    }
}

pub(super) struct Charge(pub Order);
impl PlayerQuery for Charge {
    type Output = Option<(TechNodeId, f32)>;
    fn read(self, world: &crate::World, player: Option<crate::ids::PlayerHandle>) -> Self::Output {
        let class = ClassAt(self.0.unit_type).read(world, player)?;
        if !class.improvements {
            return None;
        }
        let node = PlayerNode(class.tech?).read(world, player)?;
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
            let price = Price { node: Some(id), unit_class: None };
            payment::PriceCheck { price, check: Afford::Scaled(scale), count: 1 }.read(world, player)
        })
    }
}

pub(super) fn duration(world: &crate::World, kind: EEImprovementKind, second: bool) -> i32 {
    let row = ee_data::world_constants::EEWorldConstant::kWorldImprovementTimeAreaEffect as u32;
    let entry = world.data.entry(row + kind as u32);
    if second {
        entry.long_value2 as i32
    } else {
        entry.long_value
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
    pub(in crate::units) fn pay_technology(
        &mut self,
        node: Option<TechNodeId>,
        unit_class: Option<ClassId>,
        fraction: f32,
    ) {
        self.settle(Price { node, unit_class }, Payment::Technology(fraction));
    }

    #[cfg(not(test))]
    pub(in crate::units) fn buy_and_queue(&mut self, order: Order) {
        let Ok(Some(class)) = CheckBuy(order).read(self.world, Some(self.player)) else { return };
        let scope = Some(self.player)
            .and_then(|buyer| crate::cp::player_game::improvement_scope(self.world, buyer, class, order.kind));
        self.pay_class(class, order.kind);
        if let Some(scope) = scope {
            scope.finish_event(self.world);
        }
        order.enqueue(self.queue(), false);
    }

    pub(super) fn pay_class(&mut self, class: UnitClassHandle, kind: EEImprovementKind) -> Option<ClassId> {
        let (unit_type, charge) = ClassCharge { class, kind }.read(self.world, Some(self.player));
        if let Some((node, scale)) = charge {
            self.settle(Price { node: Some(node), unit_class: None }, Payment::Improvement(scale));
        }
        unit_type
    }
    pub(super) fn pay_order(&mut self, order: Order) {
        if let Some((node, scale)) = Charge(order).read(self.world, Some(self.player)) {
            self.settle(Price { node: Some(node), unit_class: None }, Payment::Improvement(scale));
        }
    }
    pub(super) fn queue(&mut self) -> &mut EeUnitsQueued {
        &mut self.world.player_by_handle_mut(self.player).expect("improvement owner").fields.queued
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
                Price { node: Some(node), unit_class: None },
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
            for kind in list {
                let order = Order { unit_type, kind };
                if order.read(self.world, Some(self.player)).as_ref().is_some_and(Offer::can_resume) {
                    order.enqueue(self.queue(), false);
                }
            }
            if self.queue().entry(unit_type).1.is_empty() {
                self.queue().map.remove(&unit_type);
            }
        }
    }

    pub(in crate::units) fn advance(&mut self, unit_type: ClassId) -> Advance {
        let world = &mut *self.world;
        let player = self.player;
        let fields = &world.player_by_handle(player).expect("improvement owner").fields;
        let Some(entry) = fields.queued.map.get(&unit_type) else { return Advance::Missing };
        let Some(&kind) = entry.1.first() else { return Advance::Empty };
        if ClassAt(unit_type).read(world, Some(player)).is_none() {
            return Advance::Empty;
        }
        let order = Order { unit_type, kind };
        let Some(offer) = order.read(world, Some(player)).filter(Offer::can_improve) else {
            return Advance::Missing;
        };
        let time = if fields.instant_build { 1. } else { duration(world, kind, offer.improvement.level != 1) as f32 };
        world.player_by_handle_mut(player).unwrap().fields.queued.entry(unit_type).0 = time;
        if CurrentPlayer.read(world, Some(player)) == Some(player) {
            crate::world::ui_posts::UiPost::RefreshGroup.queue(world);
        }
        Advance::Started
    }

    pub(super) fn change_level(&mut self, order: Order, delta: i32) -> Option<StatChange> {
        use crate::units::player_upgrades::UpgradeStats;
        let world = &mut *self.world;
        let unit_type = order.unit_type;
        let before = UpgradeStats(unit_type).read(world, Some(self.player))?;
        let handle = *world.player_by_handle(self.player)?.objects.upgrades.get(unit_type.index())?;
        let (upgrade, classes, data) = world.upgrade_with_data_mut(handle)?;
        let (class, projectile) = upgrade.linked_classes(classes);
        crate::units::improvement::change_level_with_classes(data, upgrade, class, projectile, order.kind, delta);
        match order.kind {
            EEImprovementKind::kImprovementFlightTimeOrPower => {
                use crate::units::player_units::{Capacity, ImprovedUnits};
                let after = UpgradeStats(unit_type)
                    .read(world, Some(self.player))
                    .map_or(Capacity::Power(0), |stats| stats.capacity);
                after.rescale(world, self.player, ImprovedUnits(unit_type), before.capacity.maximum());
                None
            }
            EEImprovementKind::kImprovementHitPoints if before.hit_points != 0 => {
                Some(StatChange { old: before.hit_points, new: upgrade.fields.max_hit_points })
            }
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
    maximum: StatChange,
}

impl HealthChange {
    fn resume(&mut self, world: &mut crate::World) -> Option<LevelNotice> {
        for unit in self.units.by_ref() {
            let u = crate::units::player_views::unit_info(world, unit);
            let Some(value) = u.rescaled_health(self.maximum) else { continue };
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
        u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        u.unit.complex_unit = Some(id);
        u.unit.hit_points = hp;
        u.complex.is_built = built;
        (id, handle)
    });
    let mut change = HealthChange {
        units: units.map(|(_, handle)| handle).to_vec().into_iter(),
        maximum: StatChange { old: 10, new: 15 },
    };
    assert!(change.resume(&mut world).is_none());
    assert_eq!(units.map(|(id, _)| world.units().get(id).unwrap().unit.hit_points), [5, 7, 0]);
}

impl<H: PlayerHost + ?Sized> Player<'_, H> {
    pub(in crate::units) fn apply_level(
        &mut self,
        session: &dyn crate::world::game_hooks::GameWorld,
        player: PlayerHandle,
        order: Order,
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
        let raises_sight = order.kind == EEImprovementKind::kImprovementRange;
        let mut before = raises_sight;
        let unit_type = order.unit_type;
        let advance = |world: &mut crate::World, before: &mut bool, health: &mut Option<HealthChange>| {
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
                crate::units::player_upgrades::UpgradeStats(unit_type).read(edit.world, Some(player))?;
                *before = false;
                let units = sight(edit);
                if !units.is_empty() {
                    return Some(LevelNotice::Sight(units, false));
                }
            }
            let change = edit.change_level(order, if lower { -1 } else { 1 });
            if raises_sight {
                return Some(LevelNotice::Sight(sight(edit), true));
            }
            let maximum = change?;
            let units = ImprovedUnits(unit_type)
                .read(edit.world, Some(player))
                .into_iter()
                .map(|(unit, _)| unit)
                .collect::<Vec<_>>()
                .into_iter();
            health.insert(HealthChange { units, maximum }).resume(edit.world)
        };
        loop {
            let notice = sim_world.prepare_update(|_world| {
                #[cfg(not(test))]
                if let Some(capture) = first.take() {
                    trace = Some(capture.start(_world, Some(player)));
                }
                let before = &mut before;
                let health = &mut health;
                ControlFlow::<Option<LevelNotice>, _>::Continue(move |world: &mut crate::World| {
                    advance(world, before, health)
                })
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
            trace.finish(order, lower, sim_world);
        }
    }
}

impl Order {
    pub(super) fn remove(self, queue: &mut EeUnitsQueued, not_running: bool) -> Option<usize> {
        let entry = queue.map.get_mut(&self.unit_type)?;
        let skip = usize::from(not_running);
        let at = entry.1.iter().skip(skip).position(|&x| x == self.kind)? + skip;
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
