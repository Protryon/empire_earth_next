//! Live unit-list traversal for the computer player.
use super::CpHandle;
use crate::cp::Selection;
use crate::unit_ids::EEUnitGoalKind;
use crate::world::{PlayerView, UnitView};
use crate::World;

/// Resolve the head together with the first scan. Once a callback can run,
/// resume with the prefetched successor, never from a re-read list head.
pub(super) enum Scan {
    Head(Option<crate::ids::UnitHandle>),
    Next(Option<crate::ids::UnitId>),
}

/// A borrowed walk can be paired with a second list for an uninterrupted
/// comparison. Only the cursor survives between callbacks.
pub(super) struct Walk<'w, 's> {
    world: &'w crate::World,
    cursor: &'s mut Scan,
}

impl<'s> Selection for &'s mut Scan {
    type Matched<'w> = Walk<'w, 's>;

    fn select_in(self, world: &crate::World) -> Option<Self::Matched<'_>> {
        Some(Walk { world, cursor: self })
    }
}

impl<'w> Iterator for Walk<'w, '_> {
    type Item = UnitView<'w>;

    fn next(&mut self) -> Option<Self::Item> {
        let unit = match *self.cursor {
            Scan::Head(handle) => UnitView::from_world_handle(self.world, handle),
            Scan::Next(next) => UnitView::from_world_id(self.world, next?),
        };
        *self.cursor = Scan::Next(unit.and_then(|unit| unit.next_in(self.world)?.unit_id()));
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
    Published(crate::world::view::ArenaView<'w>),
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
        world.standalone_speed().map(|_| Self::Installed(world))
    }

    pub(super) fn num_players(self) -> u64 {
        match self {
            Self::Published(view) => view.num_players(),
            Self::Installed(_) => crate::ids::PlayerId::MAX_SLOTS as u64,
        }
    }

    pub(crate) fn player(self, slot: usize) -> Option<PlayerView<'w>> {
        match self {
            Self::Published(view) => view.player(slot),
            Self::Installed(world) => PlayerView::from_world(world, crate::ids::PlayerId::from_index(slot)?),
        }
    }

    pub(super) fn computer(self, player: PlayerView<'_>) -> Option<CpHandle> {
        match self {
            Self::Published(_) => CpHandle::published(player),
            Self::Installed(_) => CpHandle::for_player(player.player()),
        }
    }

    pub(super) fn time(self) -> i32 {
        match self {
            Self::Published(view) => view.game_time() as i32,
            Self::Installed(world) => world.saved_physics().game_time,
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
        UnitView::from_world_handle(
            world,
            crate::units::player_units::find_bucket_unit(world.units(), bucket, id.raw()),
        )
    }
}

#[test]
fn remembered_tower_does_not_resolve_a_saved_unit_before_publication() {
    let mut world = crate::World::new();
    let saved = 0x0100_0007;
    let (key, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    world.units_mut().get_mut(key).unwrap().rts.unit_id = saved;
    world.units_mut().register_saved_id(crate::ids::SavedUnitId::new(saved), key);
    assert_eq!(UnitView::from_world_saved_id(&world, saved).unwrap().unit_id(), Some(key));
    assert!(roster_unit(&world, saved as i32).is_none());
    let mut player = Box::new(crate::world::Player::new());
    let mut current = Box::new(crate::world::Unit::new(true));
    current.rts.unit_id = saved;
    let (live, handle) = world.units_mut().insert(current, false);
    player.buckets[7].first = Some(handle);
    player.buckets[7].count = 1;
    world.set_player(crate::ids::PlayerId::new(1).unwrap(), player);
    assert!(roster_unit(&world, saved as i32).is_none());
    world.set_standalone_rate(1, 1.);
    assert_eq!(roster_unit(&world, saved as i32).unwrap().unit_id(), Some(live));
}

/// Citizens can hunt by attacking an animal directly or gathering it.
/// Only follow the live target in this World's current goal record.
pub(super) fn citizen_target<'w>(world: &'w crate::World, citizen: &UnitView<'_>) -> Option<UnitView<'w>> {
    let goal = world.goals().get(citizen.complex_fields().active_goal?)?;
    let target = match (goal.kind, &goal.state) {
        (EEUnitGoalKind::kGoalGather, _) => crate::units::gather::resource_of_in(world, citizen.active_goal_id()),
        (EEUnitGoalKind::kGoalAttackUnit, crate::world::GoalKind::AttackUnit(a)) => a.target,
        _ => return None,
    };
    UnitView::from_world_handle(world, target)
}

/// A hunter can be attacking or gathering an animal. Missing targets stay unclassified.
pub(super) fn targets_animal(world: &crate::World, citizen: &UnitView<'_>) -> bool {
    citizen_target(world, citizen)
        .filter(UnitView::is_unit)
        .and_then(|u| u.class_in(world))
        .is_some_and(|k| k.family() == ee_data::known::family::ANIMAL)
}

#[test]
fn citizen_hunting_uses_the_active_goal_in_the_supplied_world() {
    use crate::world::{GoalKind, Unit};
    let mut world = crate::World::new();
    let (id, citizen) = world.units_mut().insert(Box::new(Unit::new(true)), false);
    world.units_mut().get_mut(id).unwrap().rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    let (target, prey) = world.units_mut().insert(Box::new(Unit::new(true)), false);
    let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalAttackUnit, false, 0);
    world.units_mut().get_mut(id).unwrap().complex.active_goal = Some(goal);
    world.goals_mut().get_mut(goal).unwrap().state =
        GoalKind::AttackUnit(crate::combat::goal_attack::EeCombatAttackGoal {
            target: Some(prey),
            ..Default::default()
        });
    let citizen = UnitView::from_world_handle(&world, citizen).unwrap();
    assert_eq!(citizen_target(&world, &citizen).unwrap().key(), prey);
    assert!(citizen_target(&crate::World::new(), &citizen).is_none());
    assert!(!targets_animal(&world, &citizen));

    let key = citizen.key();
    let class = crate::ids::ClassId::new(3);
    let unit = world.units_mut().get_mut(target).unwrap();
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    unit.unit.unit_class = Some(class);
    for (family, hunting) in [(ee_data::known::family::BUILDING, false), (ee_data::known::family::ANIMAL, true)] {
        let mut data = crate::world::UnitClass::new();
        data.fields.family = family;
        world.unit_classes_mut().insert(class, data);
        let c = UnitView::from_world_handle(&world, key).unwrap();
        assert_eq!(targets_animal(&world, &c), hunting);
    }
}

impl Scan {
    pub(super) fn new(player: &PlayerView<'_>) -> Self {
        Self::Head(player.player().objects.first_unit)
    }

    pub(super) fn exhausted(&self) -> bool {
        matches!(self, Self::Head(None) | Self::Next(None))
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
    units.get_mut(tree).unwrap().rts.next = Some(soldier);
    let mut cursor = Scan::Head(Some(start));
    assert_eq!((&mut cursor).select_in(&world).unwrap().next().unwrap().key(), start);
    let units = world.units_mut();
    units.get_mut(tree).unwrap().rts.next = None;
    units.get_mut(soldier).unwrap().rts.next = Some(cargo);
    let visited: Vec<_> = (&mut cursor).select_in(&world).unwrap().map(|u| u.key()).collect();
    assert_eq!(visited, [second, last]);
    assert!(matches!(cursor, Scan::Next(None)));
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
fn scan_world() -> (ScanOwner, crate::ids::UnitHandle, crate::ids::UnitHandle) {
    let mut world = crate::World::new();
    let units = world.units_mut();
    let (tree, first) = units.insert(Box::new(crate::world::Unit::new(false)), false);
    let (soldier, second) = units.insert(Box::new(crate::world::Unit::new(true)), true);
    units.get_mut(tree).unwrap().rts.next = Some(soldier);
    (ScanOwner(std::sync::Mutex::new(world)), first, second)
}

#[test]
fn tile_scan_skips_stale_entries_without_entering_the_player_chain() {
    let (local, tree, soldier) = scan_world();
    let mut tile = crate::world::map::Tile::default();
    tile.add_unit_raw(tree);
    tile.add_unit_raw(crate::ids::UnitHandle::fixture(usize::MAX));
    tile.add_unit_raw(soldier);
    let world = local.0.lock().unwrap();
    let handles: Vec<_> =
        crate::world::TileView::from_tile(&tile).units_in(&world).flatten().map(|u| u.key()).collect();
    assert_eq!(handles, [soldier, tree]);
}

#[test]
fn paired_scans_keep_separate_heads_and_stop_after_the_last_consumed_link() {
    let (local, tree, soldier) = scan_world();
    let owner: &dyn crate::world::game_hooks::GameWorld = &local;
    let mut player = crate::world::Player::new();
    assert!(Scan::new(&PlayerView::from_player(&player)).exhausted());
    player.objects.first_unit = Some(tree);
    let view = PlayerView::from_player(&player);
    let mut first = Scan::new(&view);
    let mut second = Scan::new(&view);
    let pair = owner.inspect(|world| {
        (&mut first, &mut second).read_in(world, |_, (mut a, mut b)| {
            let _ = a.next();
            (a.next().map(|u| u.key()), b.next().map(|u| u.key()))
        })
    });
    assert_eq!(pair, Some((Some(soldier), Some(tree))));
    assert!(first.exhausted());
    assert!(!second.exhausted());
    let remaining = owner.inspect(|world| (&mut second).select_in(world).unwrap().next().map(|u| u.key()));
    assert_eq!(remaining, Some(soldier));
    assert!(second.exhausted());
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
        units.get_mut(id).unwrap().rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    }
    units.get_mut(missing).unwrap().rts.object_kind = crate::units::kinds::ObjectKind::Unit;
    let u = units.get_mut(dead).unwrap();
    u.rts.next = Some(missing);
    u.unit.hit_points = 0;
    u.unit.complex_unit = Some(dead);
    let u = units.get_mut(missing).unwrap();
    u.rts.next = Some(alive);
    u.unit.hit_points = 100;
    u.unit.complex_unit = None;
    let u = units.get_mut(alive).unwrap();
    u.unit.hit_points = 1;
    u.unit.complex_unit = Some(target);
    let mut player = crate::world::Player::new();
    player.objects.first_unit = Some(head);
    let pairs: Vec<_> = living(&world, PlayerView::from_player(&player)).map(|(u, c)| (u.key(), c.key())).collect();
    assert_eq!(pairs, [(handle, complex)]);
}
