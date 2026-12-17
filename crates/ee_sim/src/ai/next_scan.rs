//! Live unit-list traversal for the computer player.
use super::CpHandle;
use crate::cp::Selection;
use crate::world::{PlayerView, RecordRead, UnitView};
use crate::World;

/// Resolve the head together with the first scan. Once a callback can run,
/// resume with the prefetched successor, never from a re-read list head.
pub(super) enum Scan<'t> {
    Head(&'t RecordRead<'t>, u64),
    Next(Option<UnitView<'t>>),
}

/// A borrowed walk can be paired with a second list for an uninterrupted
/// comparison. Only the cursor survives between callbacks.
pub(super) struct Walk<'w, 's, 't> {
    world: &'w crate::World,
    cursor: &'s mut Scan<'t>,
}

impl<'s, 't> Selection for &'s mut Scan<'t> {
    type Matched<'w> = Walk<'w, 's, 't>;

    fn select_in(self, world: &crate::World) -> Option<Self::Matched<'_>> {
        Some(Walk { world, cursor: self })
    }
}

impl<'t> Iterator for Walk<'_, '_, 't> {
    type Item = UnitView<'t>;

    fn next(&mut self) -> Option<Self::Item> {
        let unit = match *self.cursor {
            Scan::Head(token, handle) => UnitView::of_handle_in(token, self.world, handle),
            Scan::Next(next) => next,
        };
        *self.cursor = Scan::Next(unit.and_then(|unit| unit.next_in(self.world)));
        unit
    }
}

/// Walk the published player's list under an uninterrupted arena borrow.
/// Both records stay tied to the World and cannot escape into a callback.
pub(super) fn living<'w>(
    world: &'w crate::World,
    player: PlayerView<'w>,
) -> impl Iterator<Item = (UnitView<'w>, UnitView<'w>)> + 'w {
    player.units_in(world).filter_map(move |unit| {
        if unit.hit_points() <= 0 {
            return None;
        }
        Some((unit, unit.complex_unit_in(world)?))
    })
}

/// Only a running standalone session can use installed seats directly.
/// During game setup a staged player must wait for roster publication.
#[derive(Clone, Copy)]
pub(crate) enum Roster<'w> {
    Published(crate::world::WorldView<'w>),
    Installed(&'w World),
}

impl<'w> Roster<'w> {
    pub(crate) fn current(world: &'w World) -> Option<Self> {
        if let Some(view) = crate::world::WorldView::from_world(world) {
            return Some(Self::Published(view));
        }
        #[cfg(not(test))]
        if world.ai_schedule.installed {
            return Some(Self::Installed(world));
        }
        world.shared.clock.standalone_speed().map(|_| Self::Installed(world))
    }

    pub(super) fn num_players(self) -> u64 {
        match self {
            Self::Published(view) => view.num_players(),
            Self::Installed(_) => crate::ids::PlayerId::MAX_SLOTS as u64,
        }
    }

    pub(super) fn player(self, slot: usize) -> Option<PlayerView<'w>> {
        match self {
            Self::Published(view) => view.player(slot),
            Self::Installed(world) => PlayerView::from_world(world, crate::ids::PlayerId::from_index(slot)?),
        }
    }

    pub(super) fn computer(self, player: PlayerView<'_>) -> Option<CpHandle> {
        match self {
            Self::Published(_) => {
                let cp = CpHandle(player.computer_player_handle());
                (!cp.is_null()).then_some(cp)
            }
            Self::Installed(_) => player.player().computer().map(|_| CpHandle(player.handle())),
        }
    }

    pub(super) fn time(self) -> i32 {
        match self {
            Self::Published(view) => view.game_time() as i32,
            Self::Installed(world) => world.shared.clock.saved().mGameTime,
        }
    }
}

/// Memory and Lua targets resolve a player's current hash bucket. Saved
/// IDs may refer to another generation of the unit while a map reloads.
pub(super) fn roster_unit(world: &World, id: i32) -> Option<UnitView<'_>> {
    Roster::current(world)?.unit(world, crate::ids::SavedUnitId::new(id as u32))
}

impl Roster<'_> {
    pub(crate) fn unit<'w>(self, world: &'w World, id: crate::ids::SavedUnitId) -> Option<UnitView<'w>> {
        let slot = id.player_slot();
        if u64::from(slot) >= self.num_players() {
            return None;
        }
        let player = self.player(usize::from(slot))?;
        let bucket = player.player().buckets[id.raw() as usize & 0x7f];
        let handle = crate::units::player_units::find_bucket_unit(world.units(), bucket, id.raw());
        UnitView::from_world_handle(world, handle as u64)
    }
}

#[test]
fn remembered_tower_does_not_resolve_a_saved_unit_before_publication() {
    let mut world = crate::World::new();
    let saved = 0x0100_0007;
    let (key, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    world.units_mut().get_mut(key).unwrap().rts.mUnitID = saved;
    world.units_mut().register_saved_id(crate::ids::SavedUnitId::new(saved), key);
    assert_eq!(UnitView::from_world_saved_id(&world, saved).unwrap().unit_id(), Some(key));
    assert!(roster_unit(&world, saved as i32).is_none());
    let mut player = Box::new(crate::world::Player::new());
    let mut current = Box::new(crate::world::Unit::new(true));
    current.rts.mUnitID = saved;
    let (live, handle) = world.units_mut().insert(current, false);
    player.buckets[7].first = handle as usize;
    player.buckets[7].count = 1;
    world.set_player(crate::ids::PlayerId::new(1).unwrap(), player);
    assert!(roster_unit(&world, saved as i32).is_none());
    world.shared.clock.set_standalone_rate(1, 1.);
    assert_eq!(roster_unit(&world, saved as i32).unwrap().unit_id(), Some(live));
}

/// Citizens can hunt by attacking an animal directly or gathering it.
/// Only follow the live target in this World's current goal record.
pub(super) fn citizen_target<'w>(world: &'w crate::World, citizen: &UnitView<'_>) -> Option<UnitView<'w>> {
    use crate::combat::goal_dispatch::GOAL_ATTACK_UNIT;
    use crate::units::gather::GOAL_GATHER;
    let goal = world.goals().get(citizen.complex_fields().mActiveGoal?)?;
    let target = match (goal.kind, &goal.state) {
        (GOAL_GATHER, _) => crate::units::gather::resource_of_in(world, citizen.active_goal_handle()),
        (GOAL_ATTACK_UNIT, crate::world::GoalKind::AttackUnit(a)) => a.target,
        _ => return None,
    };
    UnitView::from_world_handle(world, target)
}

#[test]
fn citizen_hunting_uses_the_active_goal_in_the_supplied_world() {
    use crate::combat::goal_dispatch::GOAL_ATTACK_UNIT;
    use crate::world::{GoalKind, Unit};
    let mut world = crate::World::new();
    let (id, citizen) = world.units_mut().insert(Box::new(Unit::new(true)), false);
    world.units_mut().get_mut(id).unwrap().rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    let (_, prey) = world.units_mut().insert(Box::new(Unit::new(true)), false);
    let goal = world.goals_mut().alloc(GOAL_ATTACK_UNIT, false, 0);
    world.units_mut().get_mut(id).unwrap().complex.mActiveGoal = Some(goal);
    world.goals_mut().get_mut(goal).unwrap().state =
        GoalKind::AttackUnit(crate::combat::goal_attack::EeCombatAttackGoal { target: prey, ..Default::default() });
    let citizen = UnitView::from_world_handle(&world, citizen).unwrap();
    assert_eq!(citizen_target(&world, &citizen).unwrap().handle(), prey);
    assert!(citizen_target(&crate::World::new(), &citizen).is_none());
}

impl<'t> Scan<'t> {
    pub(super) fn new(token: &'t RecordRead<'t>, player: &PlayerView<'_>) -> Self {
        Self::Head(token, player.player().objects.mFirstUnit.raw() as u64)
    }

    /// Advance along player links: read the successor before processing
    /// the current unit. Skip nonmatches under the same borrow and release
    /// the World before the caller can invoke a host callback.
    pub(super) fn next_matching<R>(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        mut select: impl FnMut(&crate::World, UnitView<'t>) -> Option<R>,
    ) -> Option<R> {
        if matches!(self, Self::Head(_, 0) | Self::Next(None)) {
            return None;
        }
        self.read_for(owner, |world, mut units| units.find_map(|unit| select(world, unit)))?
    }
}

#[test]
fn scan_prefetches_one_successor_and_reads_later_links_after_the_host() {
    // Exercise a private arena: this must follow links in the borrowed
    // World even if a different game is installed on the thread.
    let mut world = crate::World::new();
    let units = world.units_mut();
    let (tree, start) = units.insert(Box::new(crate::world::Unit::new(false)), false);
    let (soldier, second) = units.insert(Box::new(crate::world::Unit::new(true)), false);
    let (cargo, last) = units.insert(Box::new(crate::world::Unit::new(true)), false);
    units.get_mut(tree).unwrap().rts.mNext = Some(soldier);
    RecordRead::scope(|token| {
        let mut cursor = Scan::Head(token, start);
        assert_eq!((&mut cursor).select_in(&world).unwrap().next().unwrap().handle(), start);
        let units = world.units_mut();
        units.get_mut(tree).unwrap().rts.mNext = None;
        units.get_mut(soldier).unwrap().rts.mNext = Some(cargo);
        let visited: Vec<_> = (&mut cursor).select_in(&world).unwrap().map(|u| u.handle()).collect();
        assert_eq!(visited, [second, last]);
        assert!(matches!(cursor, Scan::Next(None)));
    });
}

#[cfg(test)]
struct ScanOwner(std::sync::Mutex<crate::World>);

#[cfg(test)]
impl crate::world::game_hooks::GameWorld for ScanOwner {
    fn read(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&crate::World)) {
        f(&self.0.try_lock().expect("non-reentrant scan"));
    }
    fn write(&self, _: &'static std::panic::Location<'static>, _: &mut dyn FnMut(&mut crate::World)) {
        panic!("unit scans only read the supplied world");
    }
}

#[cfg(test)]
fn scan_world() -> (ScanOwner, u64, u64) {
    let mut world = crate::World::new();
    let units = world.units_mut();
    let (tree, first) = units.insert(Box::new(crate::world::Unit::new(false)), false);
    let (soldier, second) = units.insert(Box::new(crate::world::Unit::new(true)), true);
    units.get_mut(tree).unwrap().rts.mNext = Some(soldier);
    (ScanOwner(std::sync::Mutex::new(world)), first, second)
}

#[test]
fn tile_scan_skips_stale_entries_without_entering_the_player_chain() {
    let (local, tree, soldier) = scan_world();
    let mut tile = crate::world::map::Tile::default();
    tile.add_unit_raw(tree);
    tile.add_unit_raw(0);
    tile.add_unit_raw(soldier);
    let world = local.0.lock().unwrap();
    let handles: Vec<_> =
        crate::world::TileView::from_tile(&tile).units_in(&world).flatten().map(|u| u.handle()).collect();
    assert_eq!(handles, [soldier, tree]);
}

#[test]
fn paired_scans_keep_separate_heads_and_stop_after_the_last_consumed_link() {
    let (local, tree, soldier) = scan_world();
    let owner: &dyn crate::world::game_hooks::GameWorld = &local;
    RecordRead::scope(|token| {
        let mut player = crate::world::Player::new();
        player.objects.mFirstUnit = crate::units::player_objects::UnitPtrHandle::from_raw(tree as usize);
        let view = PlayerView::from_player(&player);
        let mut first = Scan::new(token, &view);
        let mut second = Scan::new(token, &view);
        let pair = owner.inspect(|world| {
            (&mut first, &mut second).read_in(world, |_, (mut a, mut b)| {
                let _ = a.next();
                (a.next().map(|u| u.handle()), b.next().map(|u| u.handle()))
            })
        });
        assert_eq!(pair, Some((Some(soldier), Some(tree))));
        assert_eq!(second.next_matching(owner, |_, u| Some(u.handle())), Some(soldier));
    });
}

#[test]
fn living_walk_skips_dead_and_missing_complex_links_without_losing_the_next_unit() {
    let mut world = crate::World::new();
    let units = world.units_mut();
    let (dead, head) = units.insert(Box::new(crate::world::Unit::new(true)), false);
    let (missing, _) = units.insert(Box::new(crate::world::Unit::new(false)), false);
    let (alive, handle) = units.insert(Box::new(crate::world::Unit::new(true)), false);
    let (target, complex) = units.insert(Box::new(crate::world::Unit::new(true)), false);
    for id in [dead, alive, target] {
        units.get_mut(id).unwrap().rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    }
    units.get_mut(missing).unwrap().rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_UNIT;
    let u = units.get_mut(dead).unwrap();
    u.rts.mNext = Some(missing);
    u.unit.mHitPoints = 0;
    u.unit.mComplexUnit = Some(dead);
    let u = units.get_mut(missing).unwrap();
    u.rts.mNext = Some(alive);
    u.unit.mHitPoints = 100;
    u.unit.mComplexUnit = None;
    let u = units.get_mut(alive).unwrap();
    u.unit.mHitPoints = 1;
    u.unit.mComplexUnit = Some(target);
    let mut player = crate::world::Player::new();
    player.objects.mFirstUnit = crate::units::player_objects::UnitPtrHandle::from_raw(head as usize);
    let pairs: Vec<_> =
        living(&world, PlayerView::from_player(&player)).map(|(u, c)| (u.handle(), c.handle())).collect();
    assert_eq!(pairs, [(handle, complex)]);
}
