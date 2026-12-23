//! Retaining or releasing the list reference can dispatch to the unit's class.
//! Resolve the timer, statistic and power together after that operation. Only
//! hit point and sight callbacks need to resume the walk in a fresh world.

use super::*;
use crate::ids::{PlayerHandle, UnitHandle};
#[cfg(test)]
use crate::units::player::PlayerBacking;
use crate::units::player::PlayerQuery;
use crate::units::player_views::{PlayerAt, Players};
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

    fn apply_in(self, world: &mut crate::World, player: PlayerHandle) {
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
    unit: UnitHandle,
    add: bool,
    loading: bool,
}

impl Change {
    fn apply(self, world: &mut crate::World, player: PlayerHandle) -> Option<(Power, i32)> {
        if !self.loading {
            let time = if self.add {
                crate::world::WorldView::from_world(world)
                    .map(|v| v.game_time() as u32)
                    .or_else(|| world.standalone_time_and_speed().map(|(time, _)| time))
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
    Power(Change),
    Sight(Enemies),
    Finished,
}

enum Callback {
    FinalRelease(crate::units::cu_records::FinalRelease),
    Health(crate::units::uu_body::WonderHealth),
    Sight(PlayerHandle),
}

impl Walk {
    /// Keep the zero count visible throughout callbacks. Recheck enemies
    /// after sharing and finish health changes before removing the count.
    fn next(&mut self, world: &mut crate::World, player: PlayerHandle, cleanup: &mut Option<i32>) -> Option<Callback> {
        if let Self::Start(change) = *self {
            *self = Self::Power(change);
            if !change.loading {
                if let Some(release) = crate::units::player_lists::change_wonder(world, player, change.unit, change.add)
                {
                    return Some(Callback::FinalRelease(release));
                }
            }
        }
        if let Self::Power(change) = self {
            let (power, kind) = change.apply(world, player)?;
            *cleanup = (!power.add).then_some(kind);
            if power.kind == 2 {
                *self = Self::Finished;
                return Some(Callback::Health(crate::units::uu_body::WonderHealth { set: power.set, next: 0 }));
            }
            *self = Self::Sight(Enemies::default());
        }
        if let Self::Sight(scan) = self {
            if let Some(other) = scan.read(world, Some(player)) {
                return Some(Callback::Sight(other));
            }
        }
        if let Some(kind) = cleanup.take() {
            world.player_by_handle_mut(player).expect("wonder owner").fields.mWonderState.counts.remove(&kind);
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
    type Output = Option<PlayerHandle>;
    fn read(self, world: &crate::World, player: Option<PlayerHandle>) -> Option<PlayerHandle> {
        let pl = world.player_by_handle(player)?;
        let me = *self.own_id.get_or_insert_with(|| pl.raw_id());
        let count = Players.read(world, player);
        while self.last + 1 < count {
            self.last += 1;
            if self.last != me && pl.saved.mEnemies.get(self.last as usize) == Some(&1) {
                let other = PlayerAt(self.last).read(world, player);
                if other.is_some() {
                    return other;
                }
            }
        }
        None
    }
}

/// Keep the recipient pinned while the unit can change during a callback.
/// Only a callback interrupts a roster edit. The surrounding operation
/// continues in the same world once the power is settled.
pub(crate) struct Pending {
    player: PlayerHandle,
    add: bool,
    walk: Walk,
    cleanup: Option<i32>,
}

pub(crate) struct Pause {
    active: Pending,
    call: Callback,
}

impl Pending {
    /// Disable uses the complex unit and its current player, including a
    /// staged player. An ordinary building has no wonder list entry.
    pub(crate) fn disabled(world: &crate::World, unit: UnitHandle) -> Option<Self> {
        let player = Roster::OwnerOf(Some(unit)).resolve_key(world)?;
        crate::units::player::RemovedWonder(unit).read(world, Some(player)).then(|| Self::removed(player, unit))
    }

    /// On restoration the action callback may have changed the owner or
    /// class. Check the original part against the installed player's tree,
    /// then register the current complex link.
    pub(crate) fn restored(world: &crate::World, target: UnitHandle) -> Option<Self> {
        let part = crate::units::rec::unit_in(world, target)?;
        let class = world.class(part.unit.mUnitClass?)?;
        let tree = world.player(part.rts.mPlayer?)?.objects.mTechnologies?;
        let node = world.tech().tree_get(tree, class.fields.mTechnology)?;
        if world.tech().node_data(node)?.fields.mKind != NODE_KIND_WONDER {
            return None;
        }
        let player = Roster::OwnerOf(Some(target)).resolve_key(world)?;
        let unit = world.units().key_of(part.unit.mComplexUnit?)?;
        Some(Self::added(player, unit, false))
    }

    pub(in crate::units) fn added(player: PlayerHandle, unit: UnitHandle, loading: bool) -> Self {
        Self { player, add: true, walk: Walk::Start(Change { unit, loading, add: true }), cleanup: None }
    }

    pub(super) fn removed(player: PlayerHandle, unit: UnitHandle) -> Self {
        Self { player, add: false, walk: Walk::Start(Change { unit, loading: false, add: false }), cleanup: None }
    }

    pub(crate) fn advance(mut self, world: &mut crate::World) -> Option<Pause> {
        let call = self.walk.next(world, self.player, &mut self.cleanup)?;
        Some(Pause { active: self, call })
    }
}

impl Pause {
    pub(crate) fn resume(self, owner: &dyn GameWorld, sim_world: &mut crate::World) -> Pending {
        let Self { active, call } = self;
        match call {
            Callback::FinalRelease(release) => {
                #[cfg(not(test))]
                release.finish(owner, sim_world);
                #[cfg(test)]
                panic!("final wonder release for {:?} needs a game host", release.unit);
            }
            Callback::Health(scan) => {
                #[cfg(not(test))]
                scan.apply(owner, active.player.raw_u64(), active.add, sim_world);
                #[cfg(test)]
                {
                    let mut scan = scan;
                    let mut refs = crate::units::player::refs_of(owner, Some(active.player)).expect("wonder owner");
                    while let Some((_, _, amount)) = refs.read(&mut scan) {
                        refs.upgrade_hit_points(scan.next - 1, if active.add { amount } else { -amount });
                    }
                }
            }
            Callback::Sight(other) => {
                let mut refs = crate::units::player::refs_of(owner, Some(active.player)).expect("wonder owner");
                refs.request_sharing(owner, other.raw_u64(), active.add, sim_world);
            }
        }
        active
    }
}

#[cfg(test)]
impl<H: PlayerHost + ?Sized> Player<'_, H> {
    pub fn add_wonder(&mut self, owner: &dyn GameWorld, unit: UnitHandle, loading: bool, sim_world: &mut crate::World) {
        self.change_wonder(owner, Change { unit, loading, add: true }, sim_world);
    }

    pub fn remove_wonder(&mut self, owner: &dyn GameWorld, unit: UnitHandle, sim_world: &mut crate::World) {
        self.change_wonder(owner, Change { unit, loading: false, add: false }, sim_world);
    }

    fn change_wonder(&mut self, owner: &dyn GameWorld, change: Change, sim_world: &mut crate::World) {
        let Change { unit, loading, add } = change;
        if !loading {
            self.h.changes().wonder(owner, unit, add);
        }
        let u = self.unit(unit);
        let kind = u.unit_type as i32;
        if self.wonders(|w| transition(w, &u, add)) {
            self.fixture_power(owner, Power::of(&u, add), sim_world);
            if !add {
                self.wonders(|w| w.counts.remove(&kind));
            }
        }
    }

    pub(super) fn add_wonder_power(&mut self, owner: &dyn GameWorld, unit: UnitHandle, sim_world: &mut crate::World) {
        let u = self.unit(unit);
        self.fixture_power(owner, Power::of(&u, true), sim_world);
    }
    pub(super) fn remove_wonder_power(
        &mut self,
        owner: &dyn GameWorld,
        unit: UnitHandle,
        sim_world: &mut crate::World,
    ) {
        let u = self.unit(unit);
        self.fixture_power(owner, Power::of(&u, false), sim_world);
    }
    fn fixture_power(&mut self, owner: &dyn GameWorld, power: Power, sim_world: &mut crate::World) {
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
                            self.h.request_sharing(owner, other, power.add, sim_world);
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
    fn population_wonder_uses_the_installed_limit_across_empty_slots_and_resets_with_the_match() {
        use crate::ids::PlayerId;
        use crate::units::player_econ::PopulationRules;
        let mut world = crate::World::new();
        let mut data = ee_data::tables::SimulationData::default();
        let row = ee_data::world_constants::EEWorldConstant::kWorldWonderPopulationBonus as usize;
        data.world_entries.resize_with(row + 1, Default::default);
        data.world_entries[row].mFloatValue = 0.25;
        data.world_entries[row].mFloatValue2 = 0.5;
        world.install_data(data.into());
        world.population_rules =
            Some(PopulationRules { player_limit: 80, deathmatch: false, lobby_difficulty: 0, wonders_to_win: 1 });
        let slots = [1, 4, 7].map(|id| PlayerId::new(id).unwrap());
        for slot in slots {
            let mut player = Box::new(Player::new());
            player.rts.mPlayerID = u32::from(slot.raw());
            player.fields.mShareBonus = 3;
            player.saved.mEnemies[4] = u32::from(slot.index() == 7);
            world.set_player(slot, player);
        }
        let holder = world.player_handle(slots[1]);
        for (add, expected) in [(true, [23, 23, -37]), (false, [3, 3, 3])] {
            Power { kind: 4, set: 0, add }.apply_in(&mut world, PlayerHandle::from_u64(holder).unwrap());
            assert_eq!(slots.map(|id| world.player(id).unwrap().fields.mShareBonus), expected);
        }
        world.clear();
        assert!(world.population_rules.is_none());
    }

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
    fn installed_sight_wonder_walk_resumes_across_sparse_seats_and_live_stances() {
        use crate::ids::PlayerId;
        use crate::units::player_lists::PlayerList;
        use crate::world::game_hooks::WorldStore;
        let mut world = crate::World::new();
        let [owner, first, last] = [1, 4, 16].map(|i| PlayerId::new(i).unwrap());
        for id in [owner, first, last] {
            let mut seat = Box::new(Player::new());
            seat.rts.mPlayerID = u32::from(id.raw());
            seat.lists = None;
            world.set_player(id, seat);
        }
        let player = world.player_handle(owner);
        world.player_mut(owner).unwrap().saved.mEnemies.fill(1);
        let walk = |add| Pending {
            player: PlayerHandle::from_u64(player).unwrap(),
            add,
            walk: Walk::Sight(Enemies::default()),
            cleanup: None,
        };
        assert!(walk(true).advance(&mut world).is_none());
        world.set_standalone_rate(2, 1.);
        let store = WorldStore::new(world);
        let first_pause = store.update(|w| walk(true).advance(w)).unwrap();
        let next = (&store as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| first_pause.resume(&store, sim_world));
        store.update(|w| {
            assert_eq!(w.player(first).unwrap().lists.as_ref().unwrap()[PlayerList::SightSharers], [player]);
            w.player_mut(owner).unwrap().saved.mEnemies[last.index()] = 0;
            assert!(next.advance(w).is_none());
            assert!(w.player(last).unwrap().lists.is_none());
            w.player_mut(owner).unwrap().saved.mEnemies[last.index()] = 1;
        });
        let mut remove = walk(false);
        while let Some(pause) = store.update(|w| remove.advance(w)) {
            remove = (&store as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| pause.resume(&store, sim_world));
        }
        store.inspect(|w| {
            assert!(w.player(first).unwrap().lists.as_ref().unwrap()[PlayerList::SightSharers].is_empty());
            assert!(w.player(last).unwrap().lists.is_none());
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
    fn removing_a_final_wonder_holder_pauses_before_changing_its_power() {
        use crate::units::player_lists::PlayerList;
        let mut world = crate::World::new();
        let (_, unit) = world.units_mut().insert(Box::new(Unit::new(false)), false);
        let mut p = Box::new(Player::new());
        p.lists = Some(Box::default());
        p.lists.as_mut().unwrap()[PlayerList::Wonders].push(unit);
        p.fields.mWonderState.counts.insert(42, 1);
        let player = world.register_unplaced_player(p);
        let pause = Pending::removed(player, unit).advance(&mut world).expect("last holder");
        let Callback::FinalRelease(release) = pause.call else { panic!("expected teardown") };
        assert_eq!(release.unit, crate::ids::UnitHandle::from_u64(unit));
        assert!(matches!(pause.active.walk, Walk::Power(Change { unit: pending, add: false, .. }) if pending == unit));
        let owner = world.player_by_handle(player).unwrap();
        assert!(owner.lists.as_ref().unwrap()[PlayerList::Wonders].is_empty());
        assert_eq!(owner.fields.mWonderState.counts[&42], 1);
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

        assert!(Pending::added(player, unit, true).advance(&mut world).is_none());
        assert_eq!(world.units().holders(id), Some(1), "loaded list already owns its reference");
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
