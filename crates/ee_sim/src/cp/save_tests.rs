use super::*;
use crate::cp::file::test_file::Bytes;

#[test]
fn truncated_town_section_keeps_each_transferred_coordinate() {
    let mut bytes = Bytes::default();
    assert_eq!(town_section(&mut SaveFile::new(&mut bytes), &mut [-17, 35], false), OK);
    for (size, expected) in [(0, [1, 2]), (4, [-17, 2]), (8, [-17, 35])] {
        let mut prefix = Bytes { data: bytes.data[..size].to_vec(), at: 0 };
        let mut tile = [1, 2];
        let result = town_section(&mut SaveFile::new(&mut prefix), &mut tile, true);
        assert_eq!(result == OK, size == 8);
        assert_eq!(tile, expected);
    }
}

/// The host of the tests: a byte file, the placement's block as one marker word, a list of centre "records" (one
/// word each; the record's own lists hold as many centres).
#[derive(Default)]
struct Host {
    file: Bytes,
    sections: TestSections,
}
#[derive(Default)]
struct TestSections {
    tile: [i32; 2],
    centers: Vec<u32>,
    log: Vec<Section>,
}
#[derive(Debug, PartialEq)]
enum Section {
    PlacementSave,
    PlacementLoad,
    CenterSave(usize),
    CenterLoad,
    SetTile,
}
const PLACEMENT: u32 = 0x9191_9191;
impl Sections for TestSections {
    fn load_placement(&mut self, file: &mut SaveFile, _sim_world: &mut crate::World) -> i32 {
        self.log.push(Section::PlacementLoad);
        let (r, w) = file.read_ulong(0);
        assert_eq!(w, PLACEMENT);
        r
    }
    fn save_placement(&mut self, file: &mut SaveFile, _sim_world: &mut crate::World) -> i32 {
        self.log.push(Section::PlacementSave);
        file.write_ulong(PLACEMENT)
    }
    fn town_tile(&self) -> [i32; 2] {
        self.tile
    }
    fn set_town_tile(&mut self, tile: [i32; 2], _sim_world: &mut crate::World) {
        self.log.push(Section::SetTile);
        self.tile = tile
    }
    fn load_center(&mut self, file: &mut SaveFile, _sim_world: &mut crate::World) -> i32 {
        self.log.push(Section::CenterLoad);
        let (r, w) = file.read_ulong(0);
        self.centers.push(w);
        r
    }
    fn save_center(&mut self, file: &mut SaveFile, index: usize, _sim_world: &mut crate::World) -> i32 {
        self.log.push(Section::CenterSave(index));
        file.write_ulong(self.centers[index])
    }
}

/// A record whose every field has its own value (the k-th field: k + 1, as a word, a float k + 0.5, or a bool of
/// k's parity).
macro_rules! set_distinct {
    ($f:ident, $k:ident; $($n:ident),* $(,)?) => {
        $( $f.$n = distinct_of(&$f.$n, $k); $k += 1; )*
    };
}

fn save_of(f: &EeCpFields, h: &mut Host, minor: u32, time: u32, sim_world: &mut crate::World) -> i32 {
    save(&mut h.sections, &mut SaveFile::new(&mut h.file), f, SaveVersion::minor(minor), time, OK, sim_world)
}

/// A record with lists: `centers` centres and the history.
fn with_lists(mut f: EeCpFields, centers: usize, history: &[(u16, i32)]) -> EeCpFields {
    let l = crate::cp::lists::EeCpLists {
        centers: (0..centers).map(|_| crate::cp::lists::new_center()).collect(),
        history: history.iter().map(|&(a, b)| (ClassId::new(a), b)).collect(),
        ..Default::default()
    };
    f.lists = Some(Box::new(l));
    f
}

fn history_of(f: &EeCpFields) -> Vec<(u16, i32)> {
    f.lists().history.iter().map(|&(a, b)| (a.raw(), b)).collect()
}

fn fresh() -> EeCpFields {
    with_lists(EeCpFields::default(), 0, &[])
}

fn distinct() -> EeCpFields {
    let mut f = EeCpFields::default();
    let mut k = 0u32;
    // through the save's field lists: every saved field (the unsaved ones keep 0)
    seg_a!(set_distinct, f, k);
    seg_b!(set_distinct, f, k);
    seg_c!(set_distinct, f, k);
    seg_d!(set_distinct, f, k);
    seg_e!(set_distinct, f, k);
    seg_f!(set_distinct, f, k);
    seg_g!(set_distinct, f, k);
    seg_h!(set_distinct, f, k);
    seg_i!(set_distinct, f, k);
    set_distinct!(f, k; is_enable_time_set, next_attack_time, next_expansion_time, population_cap, regroup_pending,
        next_population_time, last_damaged_time);
    f
}

/// The bytes a field takes in the file (a `long` is 4 bytes on every data model).
trait FileSize {
    const SIZE: usize;
}
impl FileSize for i32 {
    const SIZE: usize = 4;
}
impl FileSize for u32 {
    const SIZE: usize = 4;
}
impl FileSize for ClassId {
    const SIZE: usize = 4;
}
impl FileSize for f32 {
    const SIZE: usize = 4;
}
impl FileSize for bool {
    const SIZE: usize = 1;
}
fn size_of_field<T: FileSize>(_: &T) -> usize {
    T::SIZE
}
macro_rules! add_size {
    ($f:expr, $n_bytes:ident; $($n:ident),* $(,)?) => {
        $( $n_bytes += size_of_field(&$f.$n); )*
    };
}

trait Distinct {
    fn distinct(k: u32) -> Self;
}
impl Distinct for i32 {
    fn distinct(k: u32) -> Self {
        (k + 1) as i32
    }
}
impl Distinct for u32 {
    fn distinct(k: u32) -> Self {
        k + 1
    }
}
impl Distinct for ClassId {
    fn distinct(k: u32) -> Self {
        ClassId::new((k + 1) as u16)
    }
}
impl Distinct for f32 {
    fn distinct(k: u32) -> Self {
        k as f32 + 0.5
    }
}
impl Distinct for bool {
    fn distinct(k: u32) -> Self {
        k % 2 == 1
    }
}
fn distinct_of<T: Distinct>(_: &T, k: u32) -> T {
    T::distinct(k)
}

fn load_into(f: &mut EeCpFields, h: &mut Host, minor: u32, out: &mut EeCpLoaded, sim_world: &mut crate::World) -> i32 {
    load(&mut h.sections, &mut SaveFile::new(&mut h.file), f, SaveVersion::minor(minor), OK, out, sim_world)
}

#[test]
fn accepted_computer_layouts_skip_the_retired_managers() {
    for minor in 0..=305 {
        let expected = match minor {
            229..=250 => Some(ComputerLayout::Retail),
            281.. => Some(ComputerLayout::Lua),
            _ => None,
        };
        assert_eq!(layout(SaveVersion::minor(minor)), expected, "0.{minor}");
    }
    assert_eq!(layout(SaveVersion::new(1, 0)), Some(ComputerLayout::Lua));
}

#[test]
fn prior_error_precedes_a_refused_version_and_resets_the_pending_load() {
    let mut host = Host::default();
    let mut out = EeCpLoaded { running: true, favorites_ok: true, ..Default::default() };
    let r = load(
        &mut host.sections,
        &mut SaveFile::new(&mut host.file),
        &mut fresh(),
        SaveVersion::minor(280),
        0xa,
        &mut out,
        &mut crate::World::new(),
    );
    assert_eq!(r, 0xa);
    assert_eq!(host.file.at, 0);
    assert!(host.sections.log.is_empty());
    assert!(!out.running && !out.favorites_ok);
}

#[test]
fn a_save_loads_back_to_the_same_record_with_the_kept_differences() {
    let sim_world = &mut crate::World::new();
    let mut f = with_lists(distinct(), 3, &[(20, -1), (242, 7)]);
    f.next_attack_time = 70_000;
    f.next_expansion_time = 5_000; // before the clock: saved wrapped
    f.is_enable_time_set = true;
    let mut h =
        Host { sections: TestSections { centers: vec![11, 12, 13], ..Default::default() }, ..Default::default() };
    assert_eq!(save_of(&f, &mut h, 283, 60_000, sim_world), OK);
    // the words: the two markers, 197 shared fields (some bools), the four specials, 3 centres, the history, the
    // running state
    let mut back = Host { file: Bytes { data: h.file.data.clone(), at: 0 }, ..Default::default() };
    let mut g = fresh();
    let mut out = EeCpLoaded::default();
    assert_eq!(load_into(&mut g, &mut back, 283, &mut out, sim_world), OK);
    assert_eq!(back.file.at, back.file.data.len(), "read to the end");
    assert_eq!(back.sections.centers, vec![11, 12, 13]);
    assert_eq!(history_of(&g), vec![(20, -1), (242, 7)]);
    // the enable-time flag is saved as false, the times relative to the clock (RestoreManagers rebases them)
    assert!(!g.is_enable_time_set);
    assert_eq!(g.next_attack_time, 10_000);
    assert_eq!(g.next_expansion_time, 5_000u32.wrapping_sub(60_000));
    // the running state goes to `out`, not the record
    assert_eq!(
        out,
        EeCpLoaded {
            favorites_ok: true,
            running: true,
            population_cap: f.population_cap,
            enable_time_set: true,
            regroup_pending: f.regroup_pending,
            next_population_time: f.next_population_time,
            last_damaged_time: f.last_damaged_time,
        }
    );
    let mut want = f;
    want.lists = g.lists.clone();
    want.is_enable_time_set = false;
    want.next_attack_time = 10_000;
    want.next_expansion_time = g.next_expansion_time;
    want.population_cap = 0;
    want.regroup_pending = false;
    want.next_population_time = 0;
    want.last_damaged_time = 0;
    assert_eq!(g, want);
    assert_eq!(h.sections.log[0], Section::PlacementSave);
}

#[test]
fn the_block_starts_with_the_original_s_fields_in_order() {
    let sim_world = &mut crate::World::new();
    let f = with_lists(distinct(), 0, &[]);
    let mut h = Host::default();
    assert_eq!(save_of(&f, &mut h, 283, 0, sim_world), OK);
    let d = &h.file.data;
    let w = |at: usize| u32::from_le_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]]);
    assert_eq!(w(0), PLACEMENT);
    // lbd4, favorite_land_type, next_enable_time, then false, then three bools
    assert_eq!((w(4), w(8), w(12)), (f.lbd4, f.favorite_land_type.raw().into(), f.next_enable_time));
    assert_eq!(&d[16..20], &[0, u8::from(f.building_damaged), u8::from(f.citizen_damaged), u8::from(f.is_started)]);
    assert_eq!(w(20), f.next_attack_time);
    assert_eq!(d[24], u8::from(f.active));
    assert_eq!(w(25), 0, "no centres");
    assert_eq!(d[29], u8::from(f.uses_fishing));
    assert_eq!(f32::from_le_bytes([d[30], d[31], d[32], d[33]]), f.unit_cost_medium);
    // the whole block: the placement's marker, the shared fields by their file sizes, the enable flag, the two times,
    // the two counts, the running state's 3 words and 2 bools
    let mut n = 4 + 1 + 2 * 4 + 2 * 4 + 3 * 4 + 2;
    seg_a!(add_size, f, n);
    seg_b!(add_size, f, n);
    seg_c!(add_size, f, n);
    seg_d!(add_size, f, n);
    seg_e!(add_size, f, n);
    seg_f!(add_size, f, n);
    seg_g!(add_size, f, n);
    seg_h!(add_size, f, n);
    seg_i!(add_size, f, n);
    assert_eq!(d.len(), n);
}

#[test]
fn a_refused_version_reads_nothing_and_every_lua_only_version_has_the_running_state() {
    let sim_world = &mut crate::World::new();
    let f = with_lists(distinct(), 0, &[]);
    let mut h = Host::default();
    assert_eq!(save_of(&f, &mut h, 283, 0, sim_world), OK);
    // 0.251-0.280 (the C++ managers' blocks with the port's additions) and before 0.229 fail at once
    for minor in [255, 280, 0xe4] {
        let mut back = Host { file: Bytes { data: h.file.data.clone(), at: 0 }, ..Default::default() };
        let mut g = fresh();
        let mut out = EeCpLoaded { favorites_ok: true, ..Default::default() };
        assert_eq!(load_into(&mut g, &mut back, minor, &mut out, sim_world), FAILED, "minor {minor}");
        assert_eq!((back.file.at, back.sections.log.len()), (0, 0), "nothing read");
        assert_eq!(out, EeCpLoaded::default());
    }
    // 0.281 on: the same block, the running state included (0.256 on)
    let mut back = Host { file: Bytes { data: h.file.data.clone(), at: 0 }, ..Default::default() };
    let mut g = fresh();
    let mut out = EeCpLoaded::default();
    assert_eq!(load_into(&mut g, &mut back, 281, &mut out, sim_world), OK);
    assert_eq!(back.file.at, back.file.data.len());
    assert!(out.favorites_ok && out.running);
}

#[test]
fn a_short_file_keeps_the_first_error_and_the_history_s_first_values_are_read_on() {
    let sim_world = &mut crate::World::new();
    let f = with_lists(distinct(), 0, &[(1, 2), (3, 4), (5, 6)]);
    let mut h = Host::default();
    assert_eq!(save_of(&f, &mut h, 283, 0, sim_world), OK);
    // cut inside the history's second entry's second value
    // the history's count (3) and first entry (1, 2)
    let d = &h.file.data;
    let at = (0..d.len() - 12).find(|&i| d[i..i + 12] == [3, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0]).expect("the history");
    let mut back =
        Host { file: Bytes { data: h.file.data[..at + 4 + 8 + 4 + 2].to_vec(), at: 0 }, ..Default::default() };
    let mut g = fresh();
    let mut out = EeCpLoaded::default();
    assert_eq!(load_into(&mut g, &mut back, 283, &mut out, sim_world), 0xa);
    // the first entry whole, the second's first value, its second not; the third's first read again (it fails too)
    assert_eq!(history_of(&g), vec![(1, 2), (3, 0), (0, 0)]);
    assert!(!out.favorites_ok && !out.running);
}

#[test]
fn first_tick_restores_favorites_before_running_state_only_for_the_loaded_player() {
    use crate::units::player::PlayerMutation;
    let mut world = crate::World::new();
    let slot = crate::ids::PlayerId::new(2).unwrap();
    let new_player = || {
        let mut p = Box::new(crate::world::Player::new_computer());
        p.rts.player_id = crate::ids::PlayerId::new(2).unwrap();
        p.computer_mut().unwrap().fields.lists = Some(Box::default());
        p
    };
    let mut p = new_player();
    let player = world.name_player(&mut p);
    world.set_player(slot, p);
    let loaded = || {
        let mut snapshot =
            EeCpFields { favorite_land_type: ClassId::new(87), lists: Some(Box::default()), ..Default::default() };
        snapshot.lists_mut().history.push((ClassId::new(3), 4));
        LoadedPlayer {
            player,
            snapshot,
            loaded: EeCpLoaded { favorites_ok: true, running: true, population_cap: 88, ..Default::default() },
            live: true,
        }
    };
    loaded().apply_in(&mut world);
    let f = &mut world.computer_player_mut(slot).unwrap().fields;
    f.favorite_land_type = ClassId::new(1);
    f.population_cap = 2;
    f.lists_mut().history.clear();
    let mut seen = Vec::new();
    crate::world::game_hooks::LoadQueue::run_with(&mut world, |world, task| {
        assert!(task.apply(world).is_none());
        let f = &world.computer_player(slot).unwrap().fields;
        seen.push((f.favorite_land_type, f.population_cap, f.lists().history.clone()));
    });
    let (land, history) = (ClassId::new(87), vec![(ClassId::new(3), 4)]);
    assert_eq!(seen, [(land, 2, history.clone()), (land, 88, history)]);
    loaded().apply_in(&mut world);
    let old = world.set_player(slot, new_player()).unwrap();
    crate::world::game_hooks::LoadQueue::run(&mut world);
    let f = &world.computer_player(slot).unwrap().fields;
    assert_ne!(f.favorite_land_type, ClassId::new(87));
    assert_ne!(f.population_cap, 88);
    assert!(f.lists().history.is_empty());
    drop(old);
}

#[test]
fn two_worlds_isolate_staged_and_installed_cp_selections_and_restores() {
    use crate::cp::{Owner, Selection};
    use crate::units::player::PlayerMutation;
    let mut first = crate::World::new();
    let mut second = crate::World::new();
    let slot = crate::ids::PlayerId::new(1).unwrap();
    let make_cp = |land: u16| {
        let mut p = Box::new(crate::world::Player::new_computer());
        p.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
        let f = &mut p.computer_mut().unwrap().fields;
        f.favorite_land_type = ClassId::new(land);
        f.lists = Some(Box::default());
        p
    };

    let mut first_live = make_cp(11);
    let first_live_handle = first.name_player(&mut first_live);
    first.set_player(slot, first_live);
    let first_staged_handle = first.register_unplaced_player(make_cp(12));

    let second_staged_handle = second.register_unplaced_player(make_cp(22));
    second.stage_player(slot, second_staged_handle);

    // Same slot index in both worlds resolves only installed players for `Slot`/`Installed`,
    // while `Owner::Player` also finds staged players in its owning world only.
    assert_eq!(Owner::Slot(1).select_in(&first).unwrap().handle(), first_live_handle);
    assert!(Owner::Slot(1).select_in(&second).is_none());
    assert!(Owner::Installed(second_staged_handle).select_in(&second).is_none());
    assert_eq!(
        Owner::Player(first_staged_handle).select_in(&first).unwrap().computer().unwrap().fields.favorite_land_type,
        ClassId::new(12)
    );
    assert!(Owner::Player(first_staged_handle).select_in(&second).is_none());

    second.install_player_from_handle(slot, second_staged_handle);
    LoadedPlayer {
        player: first_live_handle,
        snapshot: EeCpFields {
            favorite_land_type: ClassId::new(51),
            lists: Some(Box::default()),
            ..Default::default()
        },
        loaded: EeCpLoaded { favorites_ok: true, running: true, population_cap: 61, ..Default::default() },
        live: true,
    }
    .apply_in(&mut first);
    LoadedPlayer {
        player: second_staged_handle,
        snapshot: EeCpFields {
            favorite_land_type: ClassId::new(71),
            lists: Some(Box::default()),
            ..Default::default()
        },
        loaded: EeCpLoaded { favorites_ok: true, running: true, population_cap: 81, ..Default::default() },
        live: true,
    }
    .apply_in(&mut second);

    first.computer_player_mut(slot).unwrap().fields.favorite_land_type = ClassId::default();
    second.computer_player_mut(slot).unwrap().fields.favorite_land_type = ClassId::default();
    crate::world::game_hooks::LoadQueue::run(&mut first);
    assert!(first.fixups.is_empty());
    assert!(!second.fixups.is_empty());
    // Running `first`'s fixup queue leaves `second`'s pending restore untouched.
    assert_eq!(first.computer_player(slot).unwrap().fields.favorite_land_type, ClassId::new(51));
    assert_eq!(first.computer_player(slot).unwrap().fields.population_cap, 61);
    assert_eq!(second.computer_player(slot).unwrap().fields.favorite_land_type, ClassId::new(0));

    crate::world::game_hooks::LoadQueue::run(&mut second);
    assert_eq!(second.computer_player(slot).unwrap().fields.favorite_land_type, ClassId::new(71));
    assert_eq!(second.computer_player(slot).unwrap().fields.population_cap, 81);
    assert_eq!(first.computer_player(slot).unwrap().fields.favorite_land_type, ClassId::new(51));
}
