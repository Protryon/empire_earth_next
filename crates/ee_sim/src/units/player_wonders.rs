//! Retaining or releasing the list reference can dispatch to the unit's class.
//! Resolve the timer, statistic and power together after that operation. Only
//! hit point and sight callbacks need to resume the walk in a fresh world.

use super::*;
use crate::units::player::{PlayerBacking, PlayerQuery, WonderFactors};
use crate::units::player_upgrades::{UpgradeAt, UpgradeLink};
use crate::units::player_views::{InSet, PlayerAt, Players};
use crate::world::game_hooks::GameWorld;

#[derive(Clone, Copy)]
struct Power {
    kind: i32,
    set: i32,
    add: bool,
}

impl Power {
    fn of(u: &EeUnitsPlayerUnit, add: bool) -> Self {
        Self { kind: u.wonder_bonus, set: u.wonder_unit_set, add }
    }

    fn apply(self, fields: &mut EeUnitsPlayerFields, saved: &mut EeUnitsPlayerSaved) {
        match self.kind {
            1 => fields.mAreaConversion = self.add,
            2..=5 => {}
            6 => {
                fields.mHealsUnits = self.add;
                if self.add {
                    saved.mHealTimer = EE_UNITS_PLAYER_HEAL_INTERVAL;
                }
            }
            _ => return,
        }
        if self.add {
            fields.mWonderState.powers.push(self.kind);
        } else {
            fields.mWonderState.remove_power(self.kind);
        }
    }

    fn apply_in(self, world: &mut crate::World, player: u64) {
        if self.kind == 4 {
            share_bonus_in(world, true);
        }
        let healed =
            (self.kind == 6 && self.add).then(|| crate::app::unit_sets::set_handle_in(world, self.set as u32 as usize));
        let pl = world.player_by_handle_mut(player).expect("wonder owner");
        self.apply(&mut pl.fields, &mut pl.saved);
        if self.kind == 6 {
            pl.objects.mHealedUnitSet =
                crate::units::player_objects::UnitSetHandle::from_raw(healed.unwrap_or(0) as usize);
        }
        if self.kind == 4 {
            share_bonus_in(world, false);
        }
    }
}

/// The first entry grants a power. Removing an uncounted type leaves -1,
/// and the final zero stays visible until all power callbacks return.
fn transition(state: &mut EeUnitsPlayerWonders, unit: &EeUnitsPlayerUnit, add: bool) -> bool {
    let kind = unit.unit_type as i32;
    if add {
        match state.counts.get_mut(&kind) {
            Some(n) => {
                *n = n.wrapping_add(1);
                false
            }
            None => {
                state.counts.insert(kind, 1);
                true
            }
        }
    } else {
        let n = state.counts.entry(kind).or_insert(0);
        *n = n.wrapping_sub(1);
        *n == 0
    }
}

#[derive(Clone, Copy)]
struct Change {
    unit: u64,
    add: bool,
    loading: bool,
}

impl Change {
    fn apply(self, world: &mut crate::World, player: u64) -> Option<(Power, i32)> {
        if !self.loading {
            let time = if self.add {
                crate::world::WorldView::from_world(world).map(|v| v.game_time() as u32)
            } else {
                Some(0)
            };
            if let (Some(t), Some(u)) = (time, crate::units::rec::unit_mut_in(world, self.unit)) {
                u.complex.mCloaked = t;
            }
            let wonders = crate::units::player_stats::series(player, 0x10);
            if self.add {
                wonders.raise_in(world, 1);
            } else {
                wonders.lower_in(world, 1);
            }
        }
        let u = crate::units::player_views::unit_info(world, self.unit);
        let kind = u.unit_type as i32;
        let state = &mut world.player_by_handle_mut(player).expect("wonder owner").fields.mWonderState;
        if !transition(state, &u, self.add) {
            return None;
        }
        let power = Power::of(&u, self.add);
        power.apply_in(world, player);
        if matches!(power.kind, 2 | 5) {
            return Some((power, kind));
        }
        if !self.add {
            world.player_by_handle_mut(player).unwrap().fields.mWonderState.counts.remove(&kind);
        }
        None
    }
}

enum Walk {
    Start(Change),
    Health(HitPoints),
    Sight(Enemies),
}

enum Callback {
    Health { slot: usize, up: u64, ty: i64, amount: f32 },
    Sight(u64),
}

impl Walk {
    /// Keep the zero count visible throughout callbacks. In particular,
    /// decide that there are no more enemies only after sharing returns.
    fn next(&mut self, world: &mut crate::World, player: u64, cleanup: &mut Option<i32>) -> Option<Callback> {
        if let Self::Start(change) = self {
            let (power, kind) = change.apply(world, player)?;
            *cleanup = (!power.add).then_some(kind);
            *self = if power.kind == 2 {
                Self::Health(HitPoints { set: power.set, next: 0 })
            } else {
                Self::Sight(Enemies::default())
            };
        }
        let callback = match self {
            Self::Start(_) => unreachable!(),
            Self::Health(scan) => scan.read(world, player),
            Self::Sight(scan) => scan.read(world, player).map(Callback::Sight),
        };
        if callback.is_none() {
            if let Some(kind) = cleanup.take() {
                world.player_by_handle_mut(player).expect("wonder owner").fields.mWonderState.counts.remove(&kind);
            }
        }
        callback
    }
}

struct HitPoints {
    set: i32,
    next: usize,
}

impl PlayerQuery for &mut HitPoints {
    type Output = Option<Callback>;
    fn read(self, world: &crate::World, player: u64) -> Self::Output {
        while let Some(kind) = UpgradeAt(self.next).read(world, player) {
            let slot = self.next;
            self.next += 1;
            if let Some(ty) = kind.filter(|&ty| InSet(self.set, ty).read(world, player)) {
                let (factor, bonus) = WonderFactors(ty).read(world, player);
                let (up, kind) = UpgradeLink(slot).read(world, player);
                return Some(Callback::Health {
                    slot,
                    up,
                    ty: kind.map_or(0, |id| i64::from(id.raw())),
                    amount: (factor + 1.) * bonus,
                });
            }
        }
        None
    }
}

#[derive(Default)]
struct Enemies {
    own_id: Option<u32>,
    last: u32,
}

impl PlayerQuery for &mut Enemies {
    type Output = Option<u64>;
    fn read(self, world: &crate::World, player: u64) -> Option<u64> {
        let pl = world.player_by_handle(player)?;
        let me = *self.own_id.get_or_insert_with(|| pl.raw_id());
        let count = Players.read(world, player);
        while self.last + 1 < count {
            self.last += 1;
            if self.last != me && pl.saved.mEnemies.get(self.last as usize) == Some(&1) {
                let other = PlayerAt(self.last).read(world, player);
                if other != 0 {
                    return Some(other);
                }
            }
        }
        None
    }
}

impl<H: PlayerHost + ?Sized> Player<'_, H> {
    pub fn add_wonder(&mut self, owner: &dyn GameWorld, unit: u64, loading: bool) {
        self.change_wonder(owner, Change { unit, loading, add: true });
    }

    pub fn remove_wonder(&mut self, owner: &dyn GameWorld, unit: u64) {
        self.change_wonder(owner, Change { unit, loading: false, add: false });
    }

    fn change_wonder(&mut self, owner: &dyn GameWorld, change: Change) {
        let Change { unit, add, loading } = change;
        match &self.backing {
            PlayerBacking::World(player) => {
                #[cfg(not(test))]
                if !loading {
                    use crate::units::player_lists::{player_op_in, ListOp, PlayerList};
                    let op = if add { ListOp::Add(unit) } else { ListOp::Remove(unit) };
                    player_op_in(owner, *player, PlayerList::Wonders, op);
                }
                #[cfg(test)]
                assert!(loading, "live reference changes require a game host");
                let mut walk = Walk::Start(change);
                let mut cleanup = None;
                while let Some(call) = owner.update(|world| walk.next(world, *player, &mut cleanup)) {
                    match call {
                        Callback::Health { slot, up, ty, amount } => {
                            let amount = if add { amount } else { -amount };
                            #[cfg(not(test))]
                            {
                                let _ = slot;
                                crate::units::uu_body::upgrade_hit_points(owner, up, ty, amount, *player);
                            }
                            #[cfg(test)]
                            {
                                let _ = (up, ty);
                                self.h.upgrade_hit_points(slot, amount);
                            }
                        }
                        Callback::Sight(other) => self.h.request_sharing(owner, other, add),
                    }
                }
            }
            #[cfg(test)]
            PlayerBacking::Test { .. } => {
                if !loading {
                    self.h.changes().wonder(owner, unit, add);
                }
                let u = self.unit(unit);
                let kind = u.unit_type as i32;
                if self.wonders(|w| transition(w, &u, add)) {
                    self.fixture_power(owner, Power::of(&u, add));
                    if !add {
                        self.wonders(|w| w.counts.remove(&kind));
                    }
                }
            }
            #[cfg(not(test))]
            PlayerBacking::_Marker(_) => unreachable!(),
        }
    }
}

#[cfg(test)]
impl<H: PlayerHost + ?Sized> Player<'_, H> {
    pub(super) fn add_wonder_power(&mut self, owner: &dyn GameWorld, unit: u64) {
        let u = self.unit(unit);
        self.fixture_power(owner, Power::of(&u, true));
    }
    pub(super) fn remove_wonder_power(&mut self, owner: &dyn GameWorld, unit: u64) {
        let u = self.unit(unit);
        self.fixture_power(owner, Power::of(&u, false));
    }
    fn fixture_power(&mut self, owner: &dyn GameWorld, power: Power) {
        if power.kind == 4 {
            self.h.share_bonus(true);
        }
        let PlayerBacking::Test { fields, saved, .. } = &self.backing else { unreachable!() };
        power.apply(&mut fields.borrow_mut(), &mut saved.borrow_mut());
        match power.kind {
            2 => {
                let mut i = 0;
                while let Some(kind) = self.h.upgrade_type(i) {
                    if let Some(ty) = kind.filter(|t| self.h.set_contains(power.set, *t)) {
                        let (factor, bonus) = self.h.wonder_factors(ty.into());
                        let value = (factor + 1.) * bonus;
                        self.h.upgrade_hit_points(i, if power.add { value } else { -value });
                    }
                    i += 1;
                }
            }
            4 => self.h.share_bonus(false),
            5 => {
                let me = self.h.player_id();
                let mut p = 1;
                while p < self.h.player_count() {
                    if p != me && self.saved_ref(|s| s.mEnemies.get(p as usize).copied()) == Some(1) {
                        let other = self.h.player_at(p);
                        if other != 0 {
                            self.h.request_sharing(owner, other, power.add);
                        }
                    }
                    p += 1;
                }
            }
            6 => self.h.changes().heal_set(power.add.then_some(power.set as u32)),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Player, Unit};

    #[test]
    fn healing_wonder_updates_the_owners_set_timer_and_powers_together() {
        use crate::app::unit_sets::{DbUnitSet, ReplaceSets};
        use crate::world::game_hooks::WorldStore;

        let mut world = crate::World::new();
        ReplaceSets(&[DbUnitSet::default(), DbUnitSet { mID: 1, ..Default::default() }]).apply_in(&mut world);
        let player = world.register_unplaced_player(Box::new(crate::world::Player::new()));
        let store = WorldStore::new(world);
        store.update(|world| Power { kind: 6, set: 1, add: true }.apply_in(world, player));
        store.update(|world| {
            let p = world.player_by_handle_mut(player).unwrap();
            assert!(p.fields.mHealsUnits);
            assert_eq!(p.objects.mHealedUnitSet.raw(), 2);
            assert_eq!(p.saved.mHealTimer, EE_UNITS_PLAYER_HEAL_INTERVAL);
            assert_eq!(p.fields.mWonderState.powers, [6]);
            p.saved.mHealTimer = 3.0;
        });
        store.update(|world| Power { kind: 6, set: 1, add: false }.apply_in(world, player));
        store.inspect(|world| {
            let p = world.player_by_handle(player).unwrap();
            assert!(!p.fields.mHealsUnits);
            assert!(p.objects.mHealedUnitSet.is_null());
            assert_eq!(p.saved.mHealTimer, 3.0);
            assert!(p.fields.mWonderState.powers.is_empty());
        });
    }

    #[test]
    fn sight_walk_removes_only_the_finished_wonders_count() {
        let mut world = crate::World::new();
        let mut p = Box::new(Player::new());
        p.fields.mWonderState.counts.insert(77, 0);
        p.fields.mWonderState.counts.insert(78, 2);
        let player = world.register_unplaced_player(p);
        let mut walk = Walk::Sight(Enemies::default());
        let mut cleanup = Some(77);
        assert!(walk.next(&mut world, player, &mut cleanup).is_none());
        assert_eq!(cleanup, None);
        let counts = &world.player_by_handle(player).unwrap().fields.mWonderState.counts;
        assert!(!counts.contains_key(&77));
        assert_eq!(counts[&78], 2);
    }

    #[test]
    fn loaded_wonder_preserves_timer_and_counted_statistics_until_removal() {
        let mut world = crate::World::new();
        let id = crate::ids::ClassId::new(3);
        let mut class = crate::world::unit_class::UnitClass::new();
        class.fields.mUnitType = 77;
        class.fields.mWonderBonus = 1;
        world.unit_classes_mut().insert(id, class);
        let mut unit = Box::new(Unit::new(true));
        unit.complex.mCloaked = 123;
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.unit.mUnitClass = Some(id);
        let (id, unit) = world.units_mut().insert(unit, false);
        world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
        let mut p = Box::new(Player::new());
        p.stats_store.clear();
        p.stats_store.set(0x10, 1, 1, 0);
        let player = world.register_unplaced_player(p);

        let load = Change { unit, add: true, loading: true };
        assert!(load.apply(&mut world, player).is_none());
        let pl = world.player_by_handle(player).unwrap();
        assert_eq!(pl.stats_store.last(0x10), 1);
        assert_eq!(pl.fields.mWonderState.counts[&77], 1);
        assert!(pl.fields.mAreaConversion);
        assert_eq!(world.units().get_by_handle(unit).unwrap().complex.mCloaked, 123);

        let remove = Change { unit, add: false, loading: false };
        assert!(remove.apply(&mut world, player).is_none());
        let pl = world.player_by_handle(player).unwrap();
        assert_eq!(pl.stats_store.last(0x10), 0);
        assert!(pl.fields.mWonderState.counts.is_empty());
        assert!(!pl.fields.mAreaConversion);
        assert_eq!(world.units().get_by_handle(unit).unwrap().complex.mCloaked, 0);

        remove.apply(&mut world, player);
        assert_eq!(world.player_by_handle(player).unwrap().fields.mWonderState.counts[&77], -1);
    }
}
