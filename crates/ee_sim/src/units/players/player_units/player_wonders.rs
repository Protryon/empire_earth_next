//! Retaining or releasing the list reference can dispatch to the unit's class.
//! Resolve the timer, statistic and power together after that operation. Only
//! hit point and sight callbacks need to resume the walk in a fresh world.

use super::*;
use crate::ids::ClassId;
use crate::ids::{PlayerHandle, UnitHandle};
use crate::tech_tree_ids::EETechKind;
#[cfg(test)]
use crate::units::player::PlayerBacking;
use crate::units::player::PlayerQuery;
use crate::units::player_stats::Statistic;
use crate::units::player_views::{PlayerAt, Players};
use crate::world::game_hooks::GameWorld;

#[derive(Clone, Copy)]
struct Grant {
    /// None for a wonder that does nothing for its player
    power: Option<WonderPower>,
    set: i32,
    add: bool,
}

impl Grant {
    fn of(u: &EeUnitsPlayerUnit, add: bool) -> Self {
        Self { power: u.wonder_power, set: u.wonder_unit_set, add }
    }

    fn apply(self, fields: &mut EeUnitsPlayerFields, saved: &mut EeUnitsPlayerSaved) {
        let Some(power) = self.power else { return };
        match power {
            WonderPower::AreaConversion => fields.area_conversion = self.add,
            WonderPower::HitPoints | WonderPower::FarSight | WonderPower::Population | WonderPower::EnemySight => {}
            WonderPower::Healing => {
                fields.heals_units = self.add;
                if self.add {
                    saved.heal_timer = EE_UNITS_PLAYER_HEAL_INTERVAL;
                }
            }
        }
        if self.add {
            fields.wonder_state.powers.push(power);
        } else {
            fields.wonder_state.remove_power(power);
        }
    }

    fn apply_in(self, world: &mut crate::World, player: PlayerHandle) {
        if self.power == Some(WonderPower::Population) {
            share_bonus_in(world, true);
        }
        let healed = (self.power == Some(WonderPower::Healing) && self.add)
            .then(|| crate::app::unit_sets::set_handle_in(world, self.set as u32 as usize))
            .flatten();
        let pl = world.player_by_handle_mut(player).expect("wonder owner");
        self.apply(&mut pl.fields, &mut pl.saved);
        if self.power == Some(WonderPower::Healing) {
            pl.objects.healed_unit_set = healed;
        }
        if self.power == Some(WonderPower::Population) {
            share_bonus_in(world, false);
        }
    }
}

/// The first entry grants a power. Removing an uncounted type leaves -1,
/// and the final zero stays visible until all power callbacks return.
fn transition(state: &mut EeUnitsPlayerWonders, unit: &EeUnitsPlayerUnit, add: bool) -> bool {
    let kind = unit.unit_type;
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
    fn apply(self, world: &mut crate::World, player: PlayerHandle) -> Option<(Grant, ClassId)> {
        if !self.loading {
            let time = if self.add {
                crate::world::WorldView::from_world(world)
                    .map(|v| v.game_time() as u32)
                    .or_else(|| world.standalone_time_and_speed().map(|(time, _)| time))
            } else {
                Some(0)
            };
            if let (Some(t), Some(u)) = (time, crate::units::rec::unit_mut_in(world, self.unit)) {
                u.complex.cloaked = t;
            }
            let wonders = crate::units::player_stats::series(player, Statistic::Wonders);
            if self.add {
                wonders.raise_in(world, 1);
            } else {
                wonders.lower_in(world, 1);
            }
        }
        let u = crate::units::player_views::unit_info(world, self.unit);
        let kind = u.unit_type;
        let state = &mut world.player_by_handle_mut(player).expect("wonder owner").fields.wonder_state;
        if !transition(state, &u, self.add) {
            return None;
        }
        let grant = Grant::of(&u, self.add);
        grant.apply_in(world, player);
        if matches!(grant.power, Some(WonderPower::HitPoints | WonderPower::EnemySight)) {
            return Some((grant, kind));
        }
        if !self.add {
            world.player_by_handle_mut(player).unwrap().fields.wonder_state.counts.remove(&kind);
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
    fn next(
        &mut self,
        world: &mut crate::World,
        player: PlayerHandle,
        cleanup: &mut Option<ClassId>,
    ) -> Option<Callback> {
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
            let (grant, kind) = change.apply(world, player)?;
            *cleanup = (!grant.add).then_some(kind);
            if grant.power == Some(WonderPower::HitPoints) {
                *self = Self::Finished;
                return Some(Callback::Health(crate::units::uu_body::WonderHealth { set: grant.set, next: 0 }));
            }
            *self = Self::Sight(Enemies::default());
        }
        if let Self::Sight(scan) = self {
            if let Some(other) = scan.read(world, Some(player)) {
                return Some(Callback::Sight(other));
            }
        }
        if let Some(kind) = cleanup.take() {
            world.player_by_handle_mut(player).expect("wonder owner").fields.wonder_state.counts.remove(&kind);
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
            if self.last != me && pl.saved.enemies.get(self.last as usize) == Some(&1) {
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
    cleanup: Option<ClassId>,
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
        let class = world.class(part.unit.unit_class?)?;
        let tree = world.player(part.rts.player?)?.objects.technologies?;
        let node = world.tech().tree_get(tree, class.fields.technology?)?;
        if world.tech().node_data(node)?.fields.kind() != Some(EETechKind::kTechKindWonder) {
            return None;
        }
        let player = Roster::OwnerOf(Some(target)).resolve_key(world)?;
        let unit = world.units().key_of(part.unit.complex_unit?)?;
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
                scan.apply(owner, Some(active.player), active.add, sim_world);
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
                refs.request_sharing(owner, other, active.add, sim_world);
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
        let kind = u.unit_type;
        if self.wonders(|w| transition(w, &u, add)) {
            self.fixture_power(owner, Grant::of(&u, add), sim_world);
            if !add {
                self.wonders(|w| w.counts.remove(&kind));
            }
        }
    }

    pub(super) fn add_wonder_power(&mut self, owner: &dyn GameWorld, unit: UnitHandle, sim_world: &mut crate::World) {
        let u = self.unit(unit);
        self.fixture_power(owner, Grant::of(&u, true), sim_world);
    }
    pub(super) fn remove_wonder_power(
        &mut self,
        owner: &dyn GameWorld,
        unit: UnitHandle,
        sim_world: &mut crate::World,
    ) {
        let u = self.unit(unit);
        self.fixture_power(owner, Grant::of(&u, false), sim_world);
    }
    fn fixture_power(&mut self, owner: &dyn GameWorld, grant: Grant, sim_world: &mut crate::World) {
        if grant.power == Some(WonderPower::Population) {
            self.h.share_bonus(true);
        }
        let PlayerBacking::Test { fields, saved, .. } = &self.backing else { unreachable!() };
        grant.apply(&mut fields.borrow_mut(), &mut saved.borrow_mut());
        match grant.power {
            Some(WonderPower::HitPoints) => {
                let mut i = 0;
                while let Some(kind) = self.h.upgrade_type(i) {
                    if let Some(ty) = kind.filter(|t| self.h.set_contains(grant.set, *t)) {
                        let (factor, bonus) = self.h.wonder_factors(ty);
                        let value = (factor + 1.) * bonus;
                        self.h.upgrade_hit_points(i, if grant.add { value } else { -value });
                    }
                    i += 1;
                }
            }
            Some(WonderPower::Population) => self.h.share_bonus(false),
            Some(WonderPower::EnemySight) => {
                let me = self.h.player_id();
                let mut p = 1;
                while p < self.h.player_count() {
                    if p != me && self.saved_ref(|s| s.enemies.get(p as usize).copied()) == Some(1) {
                        if let Some(other) = self.h.player_at(p) {
                            self.h.request_sharing(owner, other, grant.add, sim_world);
                        }
                    }
                    p += 1;
                }
            }
            Some(WonderPower::Healing) => self.h.changes().heal_set(grant.add.then_some(grant.set as u32)),
            Some(WonderPower::AreaConversion | WonderPower::FarSight) | None => {}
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
        data.world_entries[row].float_value = 0.25;
        data.world_entries[row].float_value2 = 0.5;
        world.install_data(data.into());
        world.population_rules =
            Some(PopulationRules { player_limit: 80, deathmatch: false, lobby_difficulty: 0, wonders_to_win: 1 });
        let slots = [1, 4, 7].map(|id| PlayerId::new(id).unwrap());
        for slot in slots {
            let mut player = Box::new(Player::new());
            player.rts.player_id = slot;
            player.fields.share_bonus = 3;
            player.saved.enemies[4] = u32::from(slot.index() == 7);
            world.set_player(slot, player);
        }
        let holder = world.player_key(slots[1]).unwrap();
        for (add, expected) in [(true, [23, 23, -37]), (false, [3, 3, 3])] {
            Grant { power: Some(WonderPower::Population), set: 0, add }.apply_in(&mut world, holder);
            assert_eq!(slots.map(|id| world.player(id).unwrap().fields.share_bonus), expected);
        }
        world.clear();
        assert!(world.population_rules.is_none());
    }

    #[test]
    fn healing_wonder_updates_the_owners_set_timer_and_powers_together() {
        use crate::app::unit_sets::{DbUnitSet, ReplaceSets};
        use crate::world::game_hooks::WorldStore;

        let mut world = crate::World::new();
        ReplaceSets(&[DbUnitSet::default(), DbUnitSet { id: 1, ..Default::default() }]).apply_in(&mut world);
        let player = world.register_unplaced_player(Box::new(crate::world::Player::new()));
        let store = WorldStore::new(world);
        store.update(|world| Grant { power: Some(WonderPower::Healing), set: 1, add: true }.apply_in(world, player));
        store.update(|world| {
            let p = world.player_by_handle_mut(player).unwrap();
            assert!(p.fields.heals_units);
            assert_eq!(p.objects.healed_unit_set, Some(crate::ids::UnitSetHandle::fixture(2)));
            assert_eq!(p.saved.heal_timer, EE_UNITS_PLAYER_HEAL_INTERVAL);
            assert_eq!(p.fields.wonder_state.powers, [WonderPower::Healing]);
            p.saved.heal_timer = 3.0;
        });
        store.update(|world| Grant { power: Some(WonderPower::Healing), set: 1, add: false }.apply_in(world, player));
        store.inspect(|world| {
            let p = world.player_by_handle(player).unwrap();
            assert!(!p.fields.heals_units);
            assert!(p.objects.healed_unit_set.is_none());
            assert_eq!(p.saved.heal_timer, 3.0);
            assert!(p.fields.wonder_state.powers.is_empty());
        });
    }

    #[test]
    fn installed_sight_wonder_walk_resumes_across_sparse_seats_and_live_stances() {
        use crate::ids::PlayerId;
        use crate::world::game_hooks::WorldStore;
        let mut world = crate::World::new();
        let [owner, first, last] = [1, 4, 16].map(|i| PlayerId::new(i).unwrap());
        for id in [owner, first, last] {
            let mut seat = Box::new(Player::new());
            seat.rts.player_id = id;
            seat.lists = None;
            world.set_player(id, seat);
        }
        let player = world.player_key(owner).unwrap();
        world.player_mut(owner).unwrap().saved.enemies.fill(1);
        let walk = |add| Pending { player, add, walk: Walk::Sight(Enemies::default()), cleanup: None };
        assert!(walk(true).advance(&mut world).is_none());
        world.set_standalone_rate(2, 1.);
        let store = WorldStore::new(world);
        let first_pause = store.update(|w| walk(true).advance(w)).unwrap();
        let next = (&store as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| first_pause.resume(&store, sim_world));
        store.update(|w| {
            assert_eq!(w.player(first).unwrap().lists.as_ref().unwrap().sight_sharers, [player]);
            w.player_mut(owner).unwrap().saved.enemies[last.index()] = 0;
            assert!(next.advance(w).is_none());
            assert!(w.player(last).unwrap().lists.is_none());
            w.player_mut(owner).unwrap().saved.enemies[last.index()] = 1;
        });
        let mut remove = walk(false);
        while let Some(pause) = store.update(|w| remove.advance(w)) {
            remove = (&store as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| pause.resume(&store, sim_world));
        }
        store.inspect(|w| {
            assert!(w.player(first).unwrap().lists.as_ref().unwrap().sight_sharers.is_empty());
            assert!(w.player(last).unwrap().lists.is_none());
        });
    }

    #[test]
    fn sight_walk_removes_only_the_finished_wonders_count() {
        let mut world = crate::World::new();
        let mut p = Box::new(Player::new());
        p.fields.wonder_state.counts.insert(ClassId::new(77), 0);
        p.fields.wonder_state.counts.insert(ClassId::new(78), 2);
        let player = world.register_unplaced_player(p);
        let mut walk = Walk::Sight(Enemies::default());
        let mut cleanup = Some(ClassId::new(77));
        assert!(walk.next(&mut world, player, &mut cleanup).is_none());
        assert_eq!(cleanup, None);
        let counts = &world.player_by_handle(player).unwrap().fields.wonder_state.counts;
        assert!(!counts.contains_key(&ClassId::new(77)));
        assert_eq!(counts[&ClassId::new(78)], 2);
    }

    #[test]
    fn removing_a_final_wonder_holder_pauses_before_changing_its_power() {
        let mut world = crate::World::new();
        let (_, unit) = world.units_mut().insert(Box::new(Unit::new(false)), false);
        let mut p = Box::new(Player::new());
        p.lists = Some(Box::default());
        p.lists.as_mut().unwrap().wonders.push(unit);
        p.fields.wonder_state.counts.insert(ClassId::new(42), 1);
        let player = world.register_unplaced_player(p);
        let pause = Pending::removed(player, unit).advance(&mut world).expect("last holder");
        let Callback::FinalRelease(release) = pause.call else { panic!("expected teardown") };
        assert_eq!(release.unit, Some(unit));
        assert!(matches!(pause.active.walk, Walk::Power(Change { unit: pending, add: false, .. }) if pending == unit));
        let owner = world.player_by_handle(player).unwrap();
        assert!(owner.lists.as_ref().unwrap().wonders.is_empty());
        assert_eq!(owner.fields.wonder_state.counts[&ClassId::new(42)], 1);
    }

    #[test]
    fn loaded_wonder_preserves_timer_and_counted_statistics_until_removal() {
        let mut world = crate::World::new();
        let id = ClassId::new(3);
        let mut class = crate::world::unit_class::UnitClass::new();
        class.fields.unit_type = ClassId::new(77);
        class.fields.wonder_power = Some(WonderPower::AreaConversion);
        world.unit_classes_mut().insert(id, class);
        let mut unit = Box::new(Unit::new(true));
        unit.complex.cloaked = 123;
        unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        unit.unit.unit_class = Some(id);
        let (id, unit) = world.units_mut().insert(unit, false);
        world.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);
        let mut p = Box::new(Player::new());
        p.stats_store.clear();
        p.stats_store.set(Statistic::Wonders, 1, 1, crate::units::player_stats::Recording::On);
        let player = world.register_unplaced_player(p);

        assert!(Pending::added(player, unit, true).advance(&mut world).is_none());
        assert_eq!(world.units().holders(id), Some(1), "loaded list already owns its reference");
        let pl = world.player_by_handle(player).unwrap();
        assert_eq!(pl.stats_store.last(Statistic::Wonders), 1);
        assert_eq!(pl.fields.wonder_state.counts[&ClassId::new(77)], 1);
        assert!(pl.fields.area_conversion);
        assert_eq!(world.units().get_by_handle(unit).unwrap().complex.cloaked, 123);

        let remove = Change { unit, add: false, loading: false };
        assert!(remove.apply(&mut world, player).is_none());
        let pl = world.player_by_handle(player).unwrap();
        assert_eq!(pl.stats_store.last(Statistic::Wonders), 0);
        assert!(pl.fields.wonder_state.counts.is_empty());
        assert!(!pl.fields.area_conversion);
        assert_eq!(world.units().get_by_handle(unit).unwrap().complex.cloaked, 0);

        remove.apply(&mut world, player);
        assert_eq!(world.player_by_handle(player).unwrap().fields.wonder_state.counts[&ClassId::new(77)], -1);
    }
}
