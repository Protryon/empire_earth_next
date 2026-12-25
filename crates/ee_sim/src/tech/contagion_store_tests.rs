use super::*;
use crate::ids::{CalamityClassHandle, CastHandle, UnitHandle};
use crate::tech::contagion_save::ContagionNumber;
use crate::world::game_hooks::WorldStore;
use crate::world::graphic_effects::GraphicEffectId;
use ee_base::fs::spec::TempSpec;

#[test]
fn unit_snapshot_distinguishes_a_part_from_its_complex_owner() {
    let mut world = crate::World::new();
    let pid = crate::ids::PlayerId::new(1).unwrap();
    world.set_player(pid, Box::new(crate::world::Player::new()));
    let (id, owner) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let mut part = Box::new(crate::world::Unit::new(false));
    part.rts.unit_id = 27;
    part.rts.player = Some(pid);
    part.unit.hit_points = 1;
    part.unit.complex_unit = Some(id);
    let (part_id, unit) = world.units_mut().insert(part, false);
    let snapshot = unit_in(&world, Some(unit));
    assert_eq!(snapshot, ContagionUnit { alive: true, complex: Some(owner), id: 27, player: world.player_key(pid) });
    world.units_mut().get_mut(part_id).unwrap().unit.hit_points = 0;
    assert!(!unit_in(&world, Some(unit)).alive);
    world.units_mut().remove(part_id);
    assert_eq!(unit_in(&world, Some(unit)), ContagionUnit::default());
    assert!(snapshot.alive);
}

#[test]
fn the_near_area_floors_each_side() {
    assert_eq!(TileRect::around([10.5, 20.25], 2.0), TileRect::from([8, 18, 12, 22]));
    assert_eq!(TileRect::around([0.5, 0.5], 1.0), TileRect::from([-1, -1, 1, 1]));
}

fn functor(tag: usize) -> Option<CalamityClassHandle> {
    Some(CalamityClassHandle::fixture(tag))
}

fn cast(tag: usize) -> Option<CastHandle> {
    Some(CastHandle::fixture(tag))
}

/// Record the functor calls, capture events and file bytes.
#[derive(Default)]
struct Log {
    log: Vec<String>,
    file: Vec<u8>,
    at: usize,
}

// Fixture callbacks only append to the replay log. Exercise the live admission
// paths and commit the helper while the fixture still owns the arena.
fn finish_admission<W: ContagionRuntime>(
    world: &mut crate::World,
    io: &mut W,
    unit: Option<UnitHandle>,
    pending: Option<ActiveHelper>,
) {
    if let Some(active) = pending {
        let id = unit_in(world, unit).id / 0x11;
        io.log().push(format!("infect {id}"));
        active.finish(&mut world.contagions);
    }
}

pub(in crate::tech) fn create<W: ContagionRuntime>(
    w: &mut ContagionSession<'_, W>,
    source: InfectionSource,
    target: Option<UnitHandle>,
) -> i32 {
    let flags = w.io.class_flags(source.calamity);
    w.owner.update(|world| {
        let (id, pending) = create_in(world, source, flags, target);
        finish_admission(world, &mut w.io, target, pending);
        id
    })
}

pub(in crate::tech) fn add_target<W: ContagionRuntime>(w: &mut ContagionSession<'_, W>, id: i32, target: UnitHandle) {
    w.owner.update(|world| {
        let pending = admit_target(world, id, target);
        finish_admission(world, &mut w.io, Some(target), pending);
    });
}

fn number(owner: &dyn GameWorld, unit: UnitHandle) -> u32 {
    owner.inspect(|world| unit_in(world, Some(unit)).id / 0x11)
}

impl<W: ContagionRuntime> ContagionSession<'_, W> {
    pub(in crate::tech) fn infect(
        &mut self,
        _functor: Option<CalamityClassHandle>,
        unit: UnitHandle,
        _calamity: Option<CastHandle>,
        sim_world: &mut crate::World,
    ) {
        let unit = unit_in(sim_world, Some(unit)).id / 0x11;
        self.io.log().push(format!("infect {unit}"));
    }
    pub(super) fn cure(
        &mut self,
        _helper: &EeContagionHelper,
        unit: UnitHandle,
        flags: u32,
        sim_world: &mut crate::World,
    ) {
        mark(sim_world.units_mut(), unit, flags, false);
        let unit = unit_in(sim_world, Some(unit)).id / 0x11;
        self.io.log().push(format!("cure {unit}"));
    }
    pub(super) fn apply(
        &mut self,
        _functor: Option<CalamityClassHandle>,
        unit: UnitHandle,
        _calamity: Option<CastHandle>,
        elapsed: f32,
        world: &crate::World,
    ) {
        let unit = unit_in(world, Some(unit)).id / 0x11;
        self.io.log().push(format!("apply {unit} {elapsed}"));
    }
    pub(super) fn functor_update(
        &mut self,
        _functor: Option<CalamityClassHandle>,
        _calamity: Option<CastHandle>,
        elapsed: f32,
        _: &mut crate::World,
    ) {
        self.io.log().push(format!("update {elapsed}"));
    }
}

impl ContagionRuntime for Log {
    fn functor(
        &self,
        _: Option<CalamityClassHandle>,
        _: &crate::World,
    ) -> crate::tech::contagion_functor::ContagionFunctor {
        Default::default()
    }
    fn class_flags(&mut self, _: Option<CastHandle>) -> u32 {
        0x20
    }
    fn log(&mut self) -> &mut Vec<String> {
        &mut self.log
    }
}

impl ContagionIo for Log {
    fn calamity_checksum(&mut self, calamity: Option<CastHandle>, _: &crate::World) -> i32 {
        CastHandle::opt_raw(calamity) as i32 * 1000
    }
    fn calamity_dump(&mut self, calamity: Option<CastHandle>, _: &crate::World) -> String {
        format!("[calamity {}]\n", CastHandle::opt_raw(calamity))
    }
    fn number(&mut self, _file: &mut GameFile, number: ContagionNumber<'_>) -> i32 {
        let mut read = || {
            let bytes: [u8; 4] = self.file.get(self.at..self.at + 4)?.try_into().unwrap();
            self.at += 4;
            Some(u32::from_le_bytes(bytes))
        };
        match number {
            ContagionNumber::ReadUlong(v) => match read() {
                Some(word) => *v = word,
                None => return 1,
            },
            ContagionNumber::ReadLong(v) => match read() {
                Some(word) => *v = word as i32,
                None => return 1,
            },
            ContagionNumber::ReadFloat(v) => match read() {
                Some(word) => *v = f32::from_bits(word),
                None => return 1,
            },
            ContagionNumber::WriteUlong(v) => self.file.extend_from_slice(&v.to_le_bytes()),
            ContagionNumber::WriteLong(v) => self.file.extend_from_slice(&(v as u32).to_le_bytes()),
            ContagionNumber::WriteFloat(v) => self.file.extend_from_slice(&v.to_le_bytes()),
        }
        0
    }
}

fn world() -> (WorldStore, [UnitHandle; 4]) {
    use crate::app::unit_sets::{DbUnitSet, ReplaceSets};
    let mut w = crate::World::new();
    // The fixture's default functor uses slot zero, a set with no exclusions.
    ReplaceSets(&[DbUnitSet { id: 1, ..Default::default() }]).apply_in(&mut w);
    for (id, other) in [(1, 2), (2, 1)] {
        let mut player = Box::new(crate::world::Player::new());
        player.rts.player_id = crate::ids::PlayerId::from_index(id as usize).unwrap();
        player.saved.enemies[other] = 1;
        w.set_player(crate::ids::PlayerId::new(id as u8).unwrap(), player);
    }
    let handles = [1, 2, 3, 4].map(|index| {
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.unit_id = index * 0x11;
        unit.rts.player = crate::ids::PlayerId::new(if index <= 2 { 1 } else { 2 });
        unit.unit.hit_points = i32::from(index != 3);
        let (id, handle) = w.units_mut().insert(unit, false);
        w.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);
        handle
    });
    (WorldStore::new(w), handles)
}

fn held(owner: &WorldStore, unit: UnitHandle) -> (u32, u32) {
    owner.inspect(|world| {
        let arena = world.units();
        let id = arena.id_of_handle(unit).unwrap();
        (arena.holders(id).unwrap(), arena.get(id).unwrap().complex.calamity_flags)
    })
}

#[test]
fn a_helper_holds_live_units_once_and_releases_them_with_a_cure() {
    let (arena, u) = world();
    let mut w = ContagionSession::new(&arena, Log::default());
    let mut m = EeContagionManager::default();
    let id = arena.update(|sim_world| m.create(&mut w, functor(50), cast(9), Some(u[0]), sim_world));
    assert_eq!(id, 1);
    let h = m.helper_mut(1).unwrap();
    assert!(arena.update(|sim_world| h.add_unit(&mut w, u[1], true, sim_world)));
    assert!(!arena.update(|sim_world| h.add_unit(&mut w, u[1], true, sim_world)), "held already");
    assert!(!arena.update(|sim_world| h.add_unit(&mut w, u[2], true, sim_world)), "dead");
    assert!(arena.update(|sim_world| h.add_unit(&mut w, u[3], false, sim_world)));
    assert_eq!(h.units, vec![u[0], u[1], u[3]]);
    assert_eq!(held(&arena, u[0]), (2, 0x20));
    assert_eq!(w.io.log, ["infect 1", "infect 2"]);
    assert_eq!(held(&arena, u[3]), (2, 0x20));
    w.io.log.clear();
    assert!(arena.update(|sim_world| m.destroy(&mut w, id, sim_world)));
    assert!(m.helpers.is_empty());
    assert_eq!(w.io.log, ["cure 1", "cure 2", "cure 4"]);
    for unit in [u[0], u[1], u[3]] {
        assert_eq!(held(&arena, unit), (1, 0));
    }
}

#[test]
fn ids_go_on_from_the_last_and_a_loaded_game_keeps_its_helpers() {
    let arena = WorldStore::default();
    let mut w = ContagionSession::new(&arena, Log::default());
    let mut m = EeContagionManager::default();
    assert_eq!(
        (
            arena.update(|sim_world| m.create(&mut w, functor(50), cast(9), None, sim_world)),
            arena.update(|sim_world| m.create(&mut w, functor(50), cast(9), None, sim_world))
        ),
        (1, 2)
    );
    m.calamity_indexes.push(0);
    assert!(arena.update(|sim_world| m.destroy(&mut w, 1, sim_world)));
    assert_eq!(m.helpers.len(), 2, "nothing is destroyed while the loaded game awaits its pointers");
    m.calamity_indexes.clear();
    arena.update(|sim_world| m.destroy(&mut w, 1, sim_world));
    assert_eq!(m.helper(1).map(|h| h.fields.helper_id), None);
    assert!(m.helper(2).is_some());
}

#[test]
fn swaps_transfer_holders_and_flags_after_camera_before_effects() {
    use crate::world::{outputs::Output, Unit};
    let mut active = crate::World::new();
    let mut insert = |alive| {
        let mut unit = Unit::new(true);
        unit.unit.hit_points = i32::from(alive);
        let (id, handle) = active.units_mut().insert(Box::new(unit), false);
        let record = active.units_mut().get_mut(id).unwrap();
        record.unit.complex_unit = Some(id);
        record.complex.calamity_flags = 0x80;
        (id, handle)
    };
    let (a, old) = insert(true);
    let (b, new) = insert(true);
    let (_, dead) = insert(false);
    let mut helper = active.contagions.new_helper(InfectionSource { functor: functor(50), calamity: cast(9) }, 0x20);
    helper.units.push(old);
    active.units_mut().add_holder(a).unwrap();
    mark(active.units_mut(), old, 0x20, true);
    active.contagions.helpers.push(helper);

    let pair = active.begin_unit_swap(old, new);
    assert_eq!(active.take_outputs().unwrap(), [Output::SwapCamera(pair)]);
    assert_eq!(active.contagions.helper(1).unwrap().units, [old]);
    assert_eq!(active.units().holders(a), Some(2));
    active.finish_unit_swap(pair, None);
    assert_eq!(active.take_outputs().unwrap(), [Output::SwapEffects(pair)]);
    assert_eq!(active.contagions.helper(1).unwrap().units, [new]);
    assert_eq!(active.units().holders(a), Some(1));
    assert_eq!(active.units().holders(b), Some(2));
    assert_eq!(active.units().get(a).unwrap().complex.calamity_flags, 0x80);
    assert_eq!(active.units().get(b).unwrap().complex.calamity_flags, 0xa0);

    let pair = active.begin_unit_swap(old, dead);
    active.finish_unit_swap(pair, None);
    assert_eq!(active.contagions.helper(1).unwrap().units, [new]);
    let pair = active.begin_unit_swap(new, dead);
    active.finish_unit_swap(pair, None);
    assert!(active.contagions.helper(1).unwrap().units.is_empty());
    assert_eq!(active.units().holders(b), Some(1));
    assert_eq!(active.units().get(b).unwrap().complex.calamity_flags, 0x80);
}

#[test]
fn helper_callbacks_can_reenter_their_world_without_redirecting_other_sessions() {
    let (a, u) = world();
    let b = WorldStore::default();
    let mut w = ContagionSession::new(&a, Log::default());
    let mut other = ContagionSession::new(&b, Log::default());
    let id = create(&mut w, InfectionSource { functor: functor(50), calamity: cast(9) }, Some(u[0]));
    assert_eq!(create(&mut other, InfectionSource { functor: functor(52), calamity: cast(8) }, None), id);
    let active = a.update(|world| world.contagions.begin_update(id)).unwrap();
    assert_eq!(active.helper.class_flags, 0x20);
    assert!(a.inspect(|w| w.contagions.helper(id).unwrap().units.is_empty()));
    assert_eq!(create(&mut w, InfectionSource { functor: functor(51), calamity: cast(10) }, None), 2);
    assert_eq!(a.update(|world| active.finish(&mut world.contagions)), id);
    add_target(&mut w, id, u[1]);
    add_target(&mut w, id, u[1]);
    add_target(&mut w, id, u[2]);
    a.inspect(|world| {
        let list = world.contagions.helpers().map(|h| h.calamity).collect::<Vec<_>>();
        assert_eq!(list, [cast(9), cast(10)]);
        assert_eq!(world.contagions.helper(id).unwrap().units, [u[0], u[1]]);
    });
    assert!(a.update(|sim_world| destroy(&mut w, id, sim_world)));
    assert_eq!(w.io.log, ["infect 1", "infect 2", "cure 1", "cure 2"]);
    assert_eq!(b.inspect(|world| world.contagions.helper(id).unwrap().calamity), cast(8));
}

#[test]
fn admission_publishes_immediately_only_when_no_infection_must_run() {
    let (arena, u) = world();
    let source = InfectionSource { functor: functor(50), calamity: cast(9) };
    let pending = arena.update(|world| {
        let (first, nothing) = create_in(world, source, 0x20, None);
        assert!(nothing.is_none());
        assert!(world.contagions.helper(first).is_some());
        let (second, pending) = create_in(world, source, 0x20, Some(u[0]));
        assert!(world.contagions.helper(second).is_none());
        assert_eq!(world.contagions.next_id, second);
        pending.unwrap()
    });
    assert_eq!(held(&arena, u[0]), (2, 0x20));
    let id = arena.update(|world| pending.finish(&mut world.contagions));
    arena.update(|world| {
        let nothing = admit_target(world, id, u[0]);
        assert!(nothing.is_none());
        assert_eq!(world.contagions.helper(id).unwrap().units, [u[0]]);
    });
    assert_eq!(held(&arena, u[0]), (2, 0x20));
}

#[test]
fn archives_keep_order_duplicates_and_null_ids_after_the_live_arena_changes() {
    let (arena, u) = world();
    let archive = arena.update(|world| {
        let mut helper = world.contagions.new_helper(InfectionSource { functor: functor(50), calamity: cast(9) }, 0);
        // A unit that no longer exists is saved as id 0.
        let gone = UnitHandle::fixture(usize::MAX);
        helper.units = vec![u[1], gone, u[1], u[0]];
        world.contagions.helpers.push(helper);
        world.contagions.archive(world.units())
    });
    arena.update(|world| {
        world.units_mut().get_by_handle_mut(u[1]).unwrap().rts.unit_id = 1;
        world.contagions.helpers.clear();
    });
    let mut io = Log::default();
    assert_eq!(
        archive.save(
            &mut io,
            GameFile::of_temp(&mut TempSpec::new()),
            SaveVersion::minor(273),
            &[CastHandle::fixture(3), CastHandle::fixture(9)]
        ),
        0
    );
    let words: Vec<u32> = io.file.as_chunks::<4>().0.iter().copied().map(u32::from_le_bytes).collect();
    assert_eq!(words, [1, 1, 4, 0x22, 0, 0x22, 0x11, 1, 0, 0, 1]);
    assert_eq!(arena.inspect(|world| archive.checksum(&mut io, world)), 9000 + 0x22 * 2 + 0x11 + 2);
}

#[test]
fn the_checksums_add_the_unit_ids_the_calamity_the_id_and_the_timer() {
    let (arena, u) = world();
    let mut w = ContagionSession::new(&arena, Log::default());
    let mut m = EeContagionManager::default();
    arena.update(|sim_world| m.create(&mut w, functor(50), cast(2), Some(u[0]), sim_world));
    arena.update(|sim_world| m.helper_mut(1).unwrap().add_unit(&mut w, u[1], false, sim_world));
    m.helper_mut(1).unwrap().fields.time_since_last_spread = 1.5;
    let expected = 1 + 1.5f32.to_bits() as i32 + 0x11 + 0x22 + 2000;
    let archive = arena.inspect(|world| m.archive(world.units()));
    assert_eq!(arena.inspect(|world| archive.helpers().next().unwrap().checksum(&mut w.io, world)), expected);
    assert_eq!(arena.inspect(|world| archive.checksum(&mut w.io, world)), expected + 1);
}

#[test]
fn the_dump_writes_the_helpers_their_units_and_calamities() {
    let sim_world = &mut crate::World::new();
    let (arena, u) = world();
    let mut w = ContagionSession::new(&arena, Log::default());
    let mut m = EeContagionManager::default();
    arena.update(|sim_world| m.create(&mut w, functor(50), cast(9), Some(u[1]), sim_world));
    let archive = arena.inspect(|world| m.archive(world.units()));
    assert_eq!(
        archive.dump(&mut w.io, sim_world),
        "\nOUT OF SYNCH DUMP:  Contangion Manager Dump\n\nOUT OF SYNCH DUMP:  Contangion Manager Help list size 1\n\
         \nOUT OF SYNCH DUMP:  Contangion Helper id is 1\nOUT OF SYNCH DUMP:  Contangion Helper time since last spread: \
         0.000000\nOUT OF SYNCH DUMP:  Contangion Helper unit list size is 1\nOUT OF SYNCH DUMP:  Contangion Helper Unit \
         ID for index 0 is #00000022\n[calamity 9]\nOUT OF SYNCH DUMP:  EEContagionManager-Unique Number is 1\n"
    );
}

#[test]
fn save_load_and_restore_round_trip_the_helpers_on_their_calamities() {
    let (arena, u) = world();
    let mut w = ContagionSession::new(&arena, Log::default());
    let mut m = EeContagionManager::default();
    arena.update(|sim_world| m.create(&mut w, functor(50), cast(40), Some(u[0]), sim_world));
    arena.update(|sim_world| m.helper_mut(1).unwrap().add_unit(&mut w, u[1], false, sim_world));
    m.helper_mut(1).unwrap().fields.time_since_last_update = 2.5;
    arena.update(|sim_world| m.create(&mut w, functor(50), cast(30), None, sim_world));
    assert_eq!(
        arena.inspect(|world| m.archive(world.units())).save(
            &mut w.io,
            GameFile::of_temp(&mut TempSpec::new()),
            SaveVersion::minor(273),
            &[CastHandle::fixture(30), CastHandle::fixture(40)]
        ),
        0
    );
    let words: Vec<u32> = w.io.file.chunks(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect();
    assert_eq!(words[..7], [2, 1, 2, 0x11, 0x22, 1, 0], "count, the calamity index, the unit ids, the id, ...");

    let mut loaded = EeContagionManager::default();
    w.io.at = 0;
    assert_eq!(
        arena.update(|sim_world| loaded.load(
            &mut w,
            GameFile::of_temp(&mut TempSpec::new()),
            SaveVersion::minor(273),
            sim_world
        )),
        0
    );
    assert_eq!((loaded.next_id, loaded.calamity_indexes.clone()), (2, vec![1, 0]));
    assert_eq!(loaded.helper_mut(1).unwrap().unit_ids, vec![0x11, 0x22]);
    assert_eq!(loaded.helper_mut(1).unwrap().fields.time_since_last_update, 2.5);
    assert!(loaded.helper_mut(1).unwrap().units.is_empty());

    // unit 0x22 is gone; the second helper's calamity (index 0) too
    let mut record = crate::world::view_tests::FakeWorld::default();
    let mut player = Box::new(crate::world::Player::new());
    player.buckets[0x11].first = Some(u[0]);
    player.buckets[0x11].count = 1;
    record.rts.num_players = 1;
    record.rts.players[0] = Some(arena.update(|world| world.register_unplaced_player(player)));
    let records = crate::world::WorldView::fixture(&record).fixture_records();
    arena.update(|world| crate::world::game_hooks::GameSession::publish(world, records));
    let source = HelperSource { calamity: cast(40), functor: functor(140), class_flags: 0x20 };
    arena.update(|sim_world| loaded.restore(&mut w, &[None, Some(source)], sim_world));
    assert_eq!(held(&arena, u[0]), (3, 0x20));
    assert_eq!(held(&arena, u[1]), (2, 0x20));
    assert_eq!(loaded.helpers.len(), 1);
    let h = loaded.helper_mut(1).unwrap();
    assert_eq!((h.units.clone(), h.calamity, h.functor, h.class_flags), (vec![u[0]], cast(40), functor(140), 0x20));
    assert!(h.unit_ids.is_empty() && loaded.calamity_indexes.is_empty());
}

#[test]
fn a_save_fails_on_a_calamity_that_is_not_active() {
    let arena = WorldStore::default();
    let mut w = ContagionSession::new(&arena, Log::default());
    let mut m = EeContagionManager::default();
    arena.update(|sim_world| m.create(&mut w, functor(50), cast(40), None, sim_world));
    assert_eq!(
        arena.inspect(|world| m.archive(world.units())).save(
            &mut w.io,
            GameFile::of_temp(&mut TempSpec::new()),
            SaveVersion::minor(272),
            &[]
        ),
        9
    );
}

#[test]
fn an_old_helper_has_no_update_timer() {
    let arena = WorldStore::default();
    let mut w = ContagionSession::new(&arena, Log::default());
    let mut h = EeContagionHelper::new(functor(50), cast(9));
    h.fields = EeContagionHelperFields { helper_id: 5, time_since_last_spread: 1.0, time_since_last_update: 2.0 };
    arena.inspect(|world| h.archive(world.units())).save(&mut w.io, GameFile::of_temp(&mut TempSpec::new()));
    let mut old = EeContagionHelper::default();
    w.io.at = 0;
    assert_eq!(old.load(&mut w, GameFile::of_temp(&mut TempSpec::new()), SaveVersion::minor(230)), 0);
    assert_eq!(
        old.fields,
        EeContagionHelperFields { helper_id: 5, time_since_last_spread: 1.0, time_since_last_update: 0.0 }
    );
}

#[test]
fn an_update_applies_the_living_drops_the_dead_and_spreads_to_enemies_in_range() {
    let (arena, u) = world();
    let mut w = ContagionSession::new(&arena, Log::default());
    let mut h = EeContagionHelper::new(functor(50), cast(9));
    arena.update(|sim_world| h.add_unit(&mut w, u[0], false, sim_world));
    arena.update(|sim_world| h.add_unit(&mut w, u[1], false, sim_world));
    arena.update(|world| {
        let id = world.units().id_of_handle(u[1]).unwrap();
        world.units_mut().get_mut(id).unwrap().unit.hit_points = 0;
    });
    w.io.log.clear();
    let skip = EeContagionParams { spread_time: 1000, skips_spread: true, ..Default::default() };
    arena.update(|world| world.restore_gameplay_seed(42));
    arena.update(|sim_world| h.update(&mut w, &skip, 10.0, sim_world));
    assert_eq!(arena.inspect(|world| world.gameplay_seed()), 42);
    assert_eq!(w.io.log, ["event 10 0 0", "update 10", "event 5 17 0", "apply 1 10", "event 6 34 0", "cure 2"]);
    assert_eq!(h.units, vec![u[0]]);
    assert_eq!((h.fields.time_since_last_spread, h.fields.time_since_last_update), (10.0, 10.0));

    // A spread takes unit 4 from the other player, near unit 1.
    w.io.log.clear();
    let spread = EeContagionParams { spread_time: 0, chance: 1000.0, radius: 2.0, ..Default::default() };
    w.nearby = vec![u[3]];
    arena.update(|sim_world| h.update(&mut w, &spread, 10.0, sim_world));
    let mut expected = ee_base::random::LcgRandom { seed: 42, ..Default::default() };
    expected.generate();
    assert_eq!(arena.inspect(|world| world.gameplay_seed()), expected.seed);
    assert_eq!(h.units, vec![u[0], u[3]]);
    assert!(w.io.log.contains(&"event 4 68 1".to_string()) && w.io.log.contains(&"infect 4".to_string()));
    assert_eq!(h.fields.time_since_last_update, 0.0);
}

#[test]
fn dead_part_removal_records_the_part_and_clears_only_its_complex_owners_helper_bit() {
    let (arena, u) = world();
    let mut session = ContagionSession::new(&arena, Log::default());
    let mut helper = EeContagionHelper::new(functor(50), cast(9));
    helper.class_flags = 0x20;
    arena.update(|w| {
        let complex = w.units().id_of_handle(u[1]).unwrap();
        w.units_mut().get_mut(complex).unwrap().complex.calamity_flags = 0x80;
        w.units_mut().get_by_handle_mut(u[0]).unwrap().unit.complex_unit = Some(complex);
    });
    assert!(arena.update(|sim_world| helper.add_unit(&mut session, u[0], false, sim_world)));
    assert_eq!(held(&arena, u[1]).1, 0xa0);
    arena.update(|w| w.units_mut().get_by_handle_mut(u[0]).unwrap().unit.hit_points = 0);
    session.io.log.clear();
    let skip = EeContagionParams { spread_time: 1000, skips_spread: true, ..Default::default() };
    arena.update(|sim_world| helper.update(&mut session, &skip, 10., sim_world));
    assert_eq!(session.io.log, ["event 10 0 0", "update 10", "event 6 17 0", "cure 1"]);
    assert!(helper.units.is_empty());
    assert_eq!(held(&arena, u[0]), (1, 0));
    assert_eq!(held(&arena, u[1]).1, 0x80);
}

#[test]
fn held_distance_uses_the_complex_link_and_handles_missing_units() {
    let mut world = crate::World::new();
    let [source, held, near] = [99., 3., 7.].map(|x| {
        let mut u = Box::new(crate::world::unit::Unit::new(true));
        u.physical_model.location.m[0][3] = x;
        world.units_mut().insert(u, true)
    });
    world.units_mut().get_mut(source.0).unwrap().unit.complex_unit = Some(held.0);
    assert_eq!(held_distance_in(&world, Some(source.1), near.1), 16.);
    assert_eq!(held_distance_in(&world, Some(source.1), UnitHandle::fixture(usize::MAX)), 9.);
    world.units_mut().remove(held.0);
    assert_eq!(held_distance_in(&world, Some(source.1), near.1), 49.);
}

#[test]
fn immunity_records_the_block_before_emitting_a_unit_effect() {
    use crate::tech::area_effect::{EeAreaEffectFields, EeAreaEffectTemplateFields, EeAreaEffectTemplateLinks};
    use crate::tech_consts::EEAreaEffectKind;
    use crate::world::effects::{EffectPlace, EffectRequest};
    use crate::world::heads::AreaEffectHead;
    use crate::world::outputs::Output;
    let (arena, u) = world();
    let mut w = ContagionSession::new(&arena, Log::default());
    let record = arena.inspect(|world| unit_in(world, Some(u[0])));
    assert!(!arena.update(|world| w.immune_in(world, record)));
    arena.update(|world| {
        let records = &world.shared.areas;
        let template = records.template_from_parts(
            EeAreaEffectTemplateFields {
                kind: Some(EEAreaEffectKind::kAreaEffectCalamityImmunity),
                ..Default::default()
            },
            EeAreaEffectTemplateLinks { graphic_effect: GraphicEffectId::from_handle(77), ..Default::default() },
        );
        let effect = world.area_effects.effects.insert(AreaEffectHead {
            template: Some(template.clone().into()),
            count: Default::default(),
            fields: EeAreaEffectFields::default(),
        });
        world.units_mut().get_by_handle_mut(u[0]).unwrap().complex.affecting_area_effects.items.push(effect);
    });
    assert!(arena.update(|world| w.immune_in(world, record)));
    assert_eq!(w.io.log, ["event 4 17 2"]);
    assert_eq!(
        arena.update(crate::World::take_outputs).unwrap(),
        [Output::Effect {
            request: EffectRequest {
                graphic_effect: GraphicEffectId::from_handle(77),
                place: EffectPlace::Unit { unit: Some(u[0]), keeps_unit: false, tag_point: 0, goal_index: 0 }
            },
            reserved: None,
        }]
    );
}

#[test]
fn spread_waits_past_the_boundary_and_drops_dead_units_without_skipping_the_next() {
    let (arena, u) = world();
    let mut w = ContagionSession::new(&arena, Log::default());
    let mut h = EeContagionHelper::new(functor(50), cast(9));
    for index in [0, 1, 3] {
        assert!(arena.update(|sim_world| h.add_unit(&mut w, u[index], false, sim_world)));
    }
    arena.update(|world| world.units_mut().get_by_handle_mut(u[1]).unwrap().unit.hit_points = 0);
    let mut p = EeContagionParams { spread_time: 1000, skips_spread: true, ..Default::default() };
    h.fields.time_since_last_spread = 950.;
    h.fields.time_since_last_update = 50.;
    arena.update(|sim_world| h.update(&mut w, &p, 50., sim_world));
    assert_eq!((h.fields.time_since_last_spread, h.fields.time_since_last_update), (1000., 100.));
    assert_eq!(
        w.io.log,
        [
            "event 10 0 0",
            "update 50",
            "event 5 17 0",
            "apply 1 50",
            "event 6 34 0",
            "cure 2",
            "event 5 68 0",
            "apply 4 50",
        ]
    );
    w.io.log.clear();
    arena.update(|sim_world| h.update(&mut w, &p, 1., sim_world));
    assert_eq!((h.fields.time_since_last_spread, h.fields.time_since_last_update), (1., 0.));
    assert_eq!(w.io.log[0], "event 2 0 0");
    p.spread_time = 0;
    w.io.log.clear();
    arena.update(|sim_world| h.update(&mut w, &p, 0., sim_world));
    assert_eq!(w.io.log[0], "event 2 0 0");
}

#[test]
fn candidates_are_recorded_in_order_before_any_new_infection() {
    let (arena, u) = world();
    let mut w = ContagionSession::new(&arena, Log::default());
    let mut h = EeContagionHelper::new(functor(50), cast(9));
    assert!(arena.update(|sim_world| h.add_unit(&mut w, u[0], false, sim_world)));
    h.fields.time_since_last_spread = 100.;
    h.fields.time_since_last_update = 400.;
    arena.update(|world| {
        world.units_mut().get_by_handle_mut(u[1]).unwrap().physical_model.location.m[0][3] = 3.;
    });
    w.nearby = vec![u[1], u[3], u[1]];
    let p = EeContagionParams {
        spread_time: 100,
        chance: 3.,
        radius: 3.,
        allies_only: true,
        blocked_by_immunity: true,
        ..Default::default()
    };
    arena.update(|world| world.restore_gameplay_seed(42));
    arena.update(|sim_world| h.update(&mut w, &p, 1., sim_world));
    let mut expected = ee_base::random::LcgRandom { seed: 42, ..Default::default() };
    expected.generate();
    expected.generate();
    assert_eq!(arena.inspect(|world| world.gameplay_seed()), expected.seed);
    assert_eq!(h.units, [u[0], u[1]]);
    assert_eq!(
        w.io.log,
        [
            "event 1 0 0",
            "event 3 34 7",
            "event 3 68 1",
            "event 3 34 7",
            "event 4 34 1",
            "infect 2",
            "event 4 34 3",
            "event 10 0 0",
            "update 1",
            "event 5 17 0",
            "apply 1 1",
            "event 5 34 0",
            "apply 2 1",
        ]
    );
    assert_eq!(h.fields.time_since_last_update, 0.);
}

#[test]
fn a_missing_functor_set_rejects_candidates_before_the_draw() {
    let (arena, u) = world();
    arena.update(crate::app::unit_sets::clear_in);
    let mut w = ContagionSession::new(&arena, Log::default());
    let mut h = EeContagionHelper::new(functor(50), cast(9));
    assert!(arena.update(|sim_world| h.add_unit(&mut w, u[0], false, sim_world)));
    w.nearby = vec![u[1]];
    arena.update(|world| world.restore_gameplay_seed(73));
    arena.update(|sim_world| h.update(&mut w, &EeContagionParams::default(), 10., sim_world));
    assert_eq!(arena.inspect(|world| world.gameplay_seed()), 73);
    assert_eq!(w.io.log[1], "event 3 34 0");
    assert_eq!(h.units, [u[0]]);
}

#[test]
fn a_spread_observer_can_move_the_target_before_the_distance_check() {
    let (arena, u) = world();
    let mut w = ContagionSession::new(&arena, Log::default());
    let mut helper = EeContagionHelper::new(functor(50), cast(9));
    assert!(arena.update(|sim_world| helper.add_unit(&mut w, u[0], false, sim_world)));
    helper.fields.time_since_last_update = 1000.;
    w.nearby = vec![u[1]];
    arena.update(|world| world.restore_gameplay_seed(42));

    arena.update(|world| {
        world.observe_draws(move |_, world| {
            world.ignore_draws();
            world.units_mut().get_by_handle_mut(u[1]).unwrap().physical_model.location.m[0][3] = 20.;
        });
    });
    let params = EeContagionParams { chance: 2., radius: 3., ..Default::default() };
    arena.update(|sim_world| helper.update(&mut w, &params, 1., sim_world));
    assert_eq!(helper.units, [u[0]]);
    assert_eq!(w.io.log[1], "event 3 34 3");
    assert_eq!(held(&arena, u[1]), (1, 0));
}

#[test]
fn admission_rechecks_health_after_candidate_draws_without_advancing_random_again() {
    let (arena, u) = world();
    let mut w = ContagionSession::new(&arena, Log::default());
    let mut h = EeContagionHelper::new(functor(50), cast(9));
    assert!(arena.update(|sim_world| h.add_unit(&mut w, u[0], false, sim_world)));
    w.nearby = vec![u[1], u[3]];
    arena.update(|world| world.restore_gameplay_seed(42));
    let params = EeContagionParams { chance: 2., radius: 10., ..Default::default() };
    let mut spread = Spread {
        helper: &mut h,
        session: &mut w,
        blocked_by_immunity: params.blocked_by_immunity,
        skip: false,
        scan: Some(CandidateWalk::new(&params, 1000., Default::default())),
        pending: Default::default(),
    };
    for expected in [(u[1], 34), (u[3], 68)] {
        let Some(SpreadPause::Draw { unit, id }) = arena.update(|world| spread.advance(world)) else {
            panic!("candidate should request a draw");
        };
        assert_eq!((unit, id), expected);
        assert!(spread.session.io.log.is_empty());
        spread.scan.as_mut().unwrap().previous = Some((unit, id, arena.update(|world| world.draw())));
    }
    let seed = arena.inspect(|world| world.gameplay_seed());
    let before = held(&arena, u[3]);
    assert!(matches!(arena.update(|world| spread.advance(world)), Some(SpreadPause::Infect(unit)) if unit == u[1]));
    arena.update(|world| world.units_mut().get_by_handle_mut(u[3]).unwrap().unit.hit_points = 0);
    assert!(arena.update(|world| spread.advance(world)).is_none());
    assert_eq!(arena.inspect(|world| world.gameplay_seed()), seed);
    assert_eq!(held(&arena, u[3]), before);
    assert_eq!(h.units, [u[0], u[1]]);
    assert!(w.io.log.ends_with(&["event 4 68 1".to_owned(), "event 10 0 0".to_owned()]));
}

impl EeContagionHelper {
    /// `AddUnit`: a live unit not yet held is referenced, marked and infected if asked; whether it was added.
    pub(super) fn add_unit<W: ContagionRuntime>(
        &mut self,
        w: &mut ContagionSession<'_, W>,
        unit: UnitHandle,
        notify: bool,
        sim_world: &mut crate::World,
    ) -> bool {
        if !{
            let world = &mut *sim_world;
            self.add_in(world.units_mut(), unit)
        } {
            return false;
        }
        if notify {
            w.infect(self.functor, unit, self.calamity, sim_world);
        }
        true
    }
}

#[test]
fn a_live_spell_needs_only_the_runtime_for_its_entire_lifetime() {
    let sim_world = &mut crate::World::new();
    fn run(
        owner: &dyn GameWorld,
        runtime: impl ContagionRuntime,
        targets: [UnitHandle; 2],
        _sim_world: &mut crate::World,
    ) {
        let mut session = ContagionSession::new(owner, runtime);
        let id = create(&mut session, InfectionSource { functor: functor(50), calamity: cast(9) }, Some(targets[0]));
        add_target(&mut session, id, targets[1]);
        let mut active = owner.update(|w| w.contagions.begin_update(id)).unwrap();
        let params = EeContagionParams { spread_time: 50, ..Default::default() };
        owner.update(|sim_world| active.helper.update(&mut session, &params, 2., sim_world));
        assert_eq!(active.helper.units, targets);
        assert_eq!(active.helper.fields.time_since_last_update, 2.);
        owner.update(|w| active.finish(&mut w.contagions));
        assert!(owner.update(|sim_world| destroy(&mut session, id, sim_world)));
    }

    let (arena, [a, b, ..]) = world();
    run(&arena, Log::default(), [a, b], sim_world);
    assert_eq!(held(&arena, a), (1, 0));
    assert_eq!(held(&arena, b), (1, 0));
    assert!(arena.inspect(|w| w.contagions.helpers().next().is_none()));
}

#[test]
fn admission_publishes_rejected_targets_but_keeps_new_infections_pending() {
    let (store, units) = world();
    store.update(|world| {
        let source = InfectionSource { functor: functor(50), calamity: cast(9) };
        let (empty, rejected) = create_in(world, source, 0, Some(units[2]));
        assert!(rejected.is_none());
        assert!(world.contagions.helper(empty).unwrap().units.is_empty());
        let (id, admitted) = create_in(world, source, 0, Some(units[0]));
        assert!(world.contagions.helper(id).is_none());
        admitted.unwrap().finish(&mut world.contagions);
        assert!(admit_target(world, id, units[0]).is_none());
        assert_eq!(world.contagions.helper(id).unwrap().units, [units[0]]);
        let pending = admit_target(world, id, units[1]).unwrap();
        assert!(world.contagions.helper(id).unwrap().units.is_empty());
        pending.finish(&mut world.contagions);
        assert_eq!(world.contagions.helper(id).unwrap().units, &units[..2]);
    });
}

#[test]
fn the_records_numbers_of_the_events_stay() {
    use super::ContagionEventKind::*;
    let kinds = [Spread, UpdateUnits, Candidate, New, Apply, Remove, Damage, Infect, Cure, FunctorUpdate];
    assert_eq!(kinds.map(|kind| kind as i32), [1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
}
