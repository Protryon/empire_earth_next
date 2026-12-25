use super::*;

const FIRST: PlayerId = PlayerId::new(1).unwrap();

/// A mock world: the towns by player (None an empty slot) and a file of words and byte runs.
#[derive(Default)]
struct Mock {
    counter: i32,
    towns: Vec<Vec<Option<SavedTown>>>,
    file: Vec<i64>,
    bytes: Vec<Vec<u8>>,
    at: usize,
    at_bytes: usize,
    fail_after: Option<usize>,
    made: Vec<SavedTown>,
    log: Vec<String>,
    unreadable_id: Option<i32>,
}

impl SaveIo for Mock {
    fn transfer(&mut self, field: crate::units::save_prim::Primitive<'_>) -> i32 {
        use crate::units::save_prim::Primitive::*;
        let word = match field {
            WriteI32(v) => i64::from(v),
            WriteU32(v) => i64::from(v),
            WriteBool(v) => i64::from(v),
            _ => {
                let Some(&word) = self.file.get(self.at) else { return 1 };
                self.at += 1;
                match field {
                    ReadI32(v) => *v = word as i32,
                    ReadU32(v) => *v = word as u32,
                    ReadBool(v) => *v = word != 0,
                    _ => panic!("unexpected town field"),
                }
                return OK;
            }
        };
        if self.fail_after == Some(self.file.len()) {
            return 1;
        }
        self.file.push(word);
        OK
    }
}
impl FilePrims for Mock {
    fn read_bytes(&mut self, bytes: &mut [u8], read: &mut u32) -> i32 {
        let run = self.bytes.get(self.at_bytes).map_or(&[][..], Vec::as_slice);
        self.at_bytes += 1;
        let n = run.len().min(bytes.len());
        bytes[..n].copy_from_slice(&run[..n]);
        *read = n as u32;
        OK
    }
    fn write_bytes(&mut self, bytes: &[u8], written: &mut u32) -> i32 {
        self.bytes.push(bytes.to_vec());
        *written = bytes.len() as u32;
        OK
    }
}
impl TownHost for Mock {
    fn occupied(&mut self, p: PlayerId) -> Vec<usize> {
        self.towns[p.index()].iter().enumerate().filter_map(|(i, t)| t.as_ref().map(|_| i)).collect()
    }
    fn snapshot(&mut self, p: PlayerId, t: usize) -> SavedTown {
        self.towns[p.index()][t].clone().unwrap()
    }
    fn stage(&mut self, _: PlayerId, saved: &SavedTown) -> bool {
        if Some(saved.id) == self.unreadable_id {
            return false;
        }
        self.made.push(saved.clone());
        true
    }
    fn discard(&mut self) {
        self.made.clear();
        self.log.push("discard".into());
    }
    fn commit(&mut self, p: PlayerId) {
        self.towns[p.index()].extend(self.made.drain(..).map(Some));
        self.log.push("commit".into());
    }
    fn restore(&mut self, p: PlayerId, t: usize, saved: &SavedTown) {
        let town = self.towns[p.index()][t].as_mut().unwrap();
        town.id = saved.id;
        town.counters = saved.counters;
        town.near_water = saved.near_water;
        town.near_map_edge = saved.near_map_edge;
    }
    fn reorder(&mut self, p: PlayerId, order: &[usize]) {
        let old = std::mem::take(&mut self.towns[p.index()]);
        self.towns[p.index()] = order.iter().map(|&s| old[s].clone()).collect();
        self.log.push(format!("reorder {order:?}"));
    }
    fn debug(&mut self, text: &str) {
        self.log.push(text.into());
    }
}
fn save(host: &mut Mock) -> i32 {
    let players = host.towns.iter().map(|slots| slots.iter().flatten().cloned().collect()).collect();
    let counter = host.counter;
    write(host, counter, players)
}

fn town(id: i32, hull: &[(i32, i32)], area: &[u8]) -> SavedTown {
    SavedTown {
        id,
        hull: hull.to_vec(),
        counters: [id, 1, 2, 3, 4, 5, 6, 7],
        near_water: id % 2 == 0,
        near_map_edge: false,
        area: area.to_vec(),
        continent: 3,
    }
}

fn world() -> Mock {
    Mock {
        counter: 41,
        towns: vec![vec![], vec![Some(town(7, &[(1, 2), (3, 4)], &[9, 8])), None, Some(town(8, &[(5, 6)], &[]))]],
        ..Default::default()
    }
}

#[test]
fn a_save_loads_back_as_pending_towns() {
    let mut w = world();
    assert_eq!(save(&mut w), OK);
    // counter, players, player 0's count, player 1's count, then the towns
    assert_eq!(&w.file[..4], &[41, 2, 0, 2]);
    assert_eq!(w.bytes, vec![vec![9u8, 8]]);
    let mut r = Mock { file: w.file.clone(), bytes: w.bytes.clone(), ..Default::default() };
    let (result, pending) = load(&mut r, true);
    assert_eq!(result, OK);
    let mut arena = crate::World::new();
    pending.unwrap().install(&mut arena);
    let pending = arena.pending_towns.clone().unwrap();
    let other = crate::World::new();
    assert!(other.fixups.is_empty(), "towns leaked to another game");
    assert!(!arena.fixups.is_empty());
    crate::world::game_hooks::LoadQueue::run(&mut arena);
    assert!(arena.fixups.is_empty());
    assert!(arena.pending_towns.is_none());
    assert_eq!(pending.counter, 41);
    assert!(!pending.players.contains_key(&PlayerId::GAIA), "a player without towns has no entry");
    assert_eq!(pending.players[&FIRST], vec![town(7, &[(1, 2), (3, 4)], &[9, 8]), town(8, &[(5, 6)], &[])]);
}

#[test]
fn a_list_past_the_seats_is_read_and_left_out() {
    let mut w = Mock { towns: vec![vec![]; 18], ..world() };
    w.towns[16] = vec![Some(town(7, &[], &[]))];
    w.towns[17] = vec![Some(town(8, &[], &[]))];
    assert_eq!(save(&mut w), OK);
    let (result, pending) = load(&mut w, true);
    let players = pending.unwrap().players;
    assert_eq!((result, players.len()), (OK, 1));
    assert_eq!(players[&PlayerId::new(16).unwrap()], vec![town(7, &[], &[])]);
}

#[test]
fn a_failed_read_keeps_nothing_pending_and_a_short_area_is_beyond_the_end() {
    let mut w = world();
    save(&mut w);
    let mut r = Mock { file: w.file[..w.file.len() - 2].to_vec(), bytes: w.bytes.clone(), ..Default::default() };
    let (result, pending) = load(&mut r, true);
    assert_ne!(result, OK);
    assert!(pending.is_none());
    let mut r = Mock { file: w.file.clone(), bytes: vec![vec![9u8]], ..Default::default() };
    assert_eq!(load(&mut r, true).0, BEYOND_END);
}

#[test]
fn a_save_stops_at_the_first_failed_write() {
    let mut w = Mock { fail_after: Some(3), ..world() };
    assert_eq!(save(&mut w), 1);
    assert_eq!(w.file.len(), 3);
}

#[test]
fn the_towns_are_made_from_the_save_or_none_when_one_cannot_be_read() {
    let pending = PendingTowns {
        players: BTreeMap::from([(FIRST, vec![town(7, &[], &[1]), town(8, &[], &[2])])]),
        counter: 9,
        areas: true,
    };
    let mut w = Mock { towns: vec![vec![], vec![]], ..Default::default() };
    assert!(make(&mut w, Some(&pending), FIRST));
    assert_eq!(w.towns[1].iter().map(|t| t.as_ref().unwrap().id).collect::<Vec<_>>(), [7, 8]);
    assert_eq!(w.towns[1][1].as_ref().unwrap().area, [2]);
    let mut w = Mock { towns: vec![vec![], vec![]], unreadable_id: Some(8), ..Default::default() };
    assert!(!make(&mut w, Some(&pending), FIRST));
    assert!(w.towns[1].is_empty());
    assert_eq!(w.log[1], "discard");
    assert!(w.log[0].contains("player 1's saved town 8 could not be read"));
    assert!(!make(&mut w, Some(&PendingTowns { areas: false, ..pending.clone() }), FIRST), "no areas: rebuilt");
    assert!(!make(&mut w, None, FIRST));
}

#[test]
fn rebuilt_towns_take_the_saved_ids_and_order_by_hull() {
    let pending = PendingTowns {
        players: BTreeMap::from([(FIRST, vec![town(20, &[(5, 6)], &[]), town(21, &[(1, 2), (3, 4)], &[])])]),
        counter: 50,
        areas: false,
    };
    let mut w = world();
    restore_counter(&mut w.counter, Some(&pending));
    apply(&mut w, Some(&pending), FIRST);
    assert_eq!(w.counter, 50);
    let ids: Vec<i32> = w.towns[1].iter().map(|t| t.as_ref().unwrap().id).collect();
    assert_eq!(ids, [20, 21], "matched and put in the saved order");
    assert_eq!(w.log, ["reorder [2, 0]"]);
    // one saved town unmatched: ids taken where matched, the order kept
    let pending = PendingTowns {
        players: BTreeMap::from([(FIRST, vec![town(30, &[(9, 9)], &[]), town(31, &[(1, 2), (3, 4)], &[])])]),
        ..pending
    };
    let mut w = world();
    restore_counter(&mut w.counter, Some(&pending));
    apply(&mut w, Some(&pending), FIRST);
    let ids: Vec<i32> = w.towns[1].iter().flatten().map(|t| t.id).collect();
    assert_eq!(ids, [31, 8]);
    assert!(w.log[0].contains("player 1 rebuilt 2 towns, 1 of the 2 saved ones"));
    let mut w = world();
    restore_counter(&mut w.counter, None);
    apply(&mut w, None, FIRST);
    assert_eq!(w.counter, 41, "nothing pending: the counter is the game's");
}

#[test]
fn only_applying_to_a_live_player_restores_the_saved_town_sequence() {
    let mut w = crate::World::new();
    w.area_ids.town = 90;
    w.area_ids.herd = 17;
    let mut player = Box::new(crate::world::Player::new());
    player.rts.player_id = crate::ids::PlayerId::new(4).unwrap();
    let p = w.register_unplaced_player(player);
    w.pending_towns = Some(std::sync::Arc::new(PendingTowns { counter: 12, ..Default::default() }));
    assert!(prepare(&mut w, crate::ids::PlayerHandle::fixture(999), true).is_none());
    let staged = prepare(&mut w, p, false).unwrap();
    assert_eq!(staged.player.raw(), 4);
    assert_eq!(w.area_ids.town, 90);
    let applied = prepare(&mut w, p, true).unwrap();
    assert_eq!(w.area_ids.town, 12);
    assert_eq!(w.area_ids.herd, 17);
    w.pending_towns = None;
    assert_eq!(applied.towns.unwrap().counter, 12);
    w.pending_towns = Some(std::sync::Arc::new(PendingTowns { counter: -1, ..Default::default() }));
    assert!(prepare(&mut w, p, true).is_some());
    assert_eq!(w.area_ids.town, 12);
}

#[test]
fn aborting_a_restore_drops_its_towns_before_the_next_game() {
    let mut world = crate::World::new();
    PendingTowns::default().install(&mut world);
    let saved = std::sync::Arc::downgrade(world.pending_towns.as_ref().unwrap());
    world.fixups.discard();
    assert!(world.fixups.is_empty());
    world.clear();
    assert!(saved.upgrade().is_none());
}

#[test]
fn borrowed_archive_skips_empty_slots_and_stages_areas_before_registration() {
    use crate::astar::cm::EeAStarCmRecord;
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, WorldView};

    let mut header = Box::new(FakeWorld::default());
    let manager = EeAStarCmRecord::new();
    let mut world = crate::World::new();
    let mut owner = Box::new(crate::world::Player::new());
    owner.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
    owner.lists = Some(Box::default());
    let player = world.register_unplaced_player(owner);
    let (_, town) = world.towns_mut().alloc_town(player);
    let record = world.towns_mut().get_mut(town).unwrap();
    record.area.area.area_type = Some(crate::astar::kinds::AreaType::Town);
    record.town.town_id = 42;
    record.town.continent = 7;
    record.town.num_wonders = 3;
    world.player_by_handle_mut(player).unwrap().lists.as_mut().unwrap().towns.extend([None, Some(town)]);
    header.rts.num_players = 2;
    header.rts.players[1] = Some(player);
    GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
    world.area_ids.town = 95;

    let TownArchive { counter, players } = TownArchive::capture(&world);
    world.area_ids.town = 96;
    assert_eq!(counter, 95);
    assert!(players[0].is_empty());
    assert_eq!(players[1].len(), 1);
    assert_eq!(players[1][0].id, 42);
    assert_eq!(players[1][0].area, crate::astar::cm_io::area_bytes(&world, town));
    let mut file = Mock::default();
    assert_eq!(write(&mut file, counter, players), OK);
    let (result, pending) = load(&mut file, true);
    assert_eq!(result, OK);
    let mut pending = pending.unwrap();
    let mut corrupt = pending.players[&FIRST][0].clone();
    corrupt.id = 43;
    corrupt.area.push(0);
    pending.players.get_mut(&FIRST).unwrap().push(corrupt);
    world.player_by_handle_mut(player).unwrap().lists.as_mut().unwrap().towns.clear();
    world.area_ids.town = 2;
    world.pending_towns = Some(std::sync::Arc::new(pending.clone()));
    let (made, diagnostic) = repair_in(&mut world, player, false);
    assert!(!made);
    assert!(diagnostic.unwrap().contains("43"));
    assert!(world.player_by_handle(player).unwrap().lists.as_ref().unwrap().towns.is_empty());
    assert_eq!(world.area_ids.town, 2);

    pending.players.get_mut(&FIRST).unwrap().pop();
    world.pending_towns = Some(std::sync::Arc::new(pending));
    world.continent_record = Some(std::sync::Arc::new(manager));
    assert_eq!(repair_in(&mut world, player, false), (true, None));
    let manager = world.continent_record.take().unwrap();
    let list = &world.player_by_handle(player).unwrap().lists.as_ref().unwrap().towns;
    assert_eq!(list.len(), 1);
    let restored = list[0];
    let record = world.towns().get(restored).unwrap();
    assert_eq!(manager.tables().area(record.area.area.serial), restored.map(crate::ids::AreaRef::Town));
    assert_eq!((record.town.town_id, record.town.continent, record.town.num_wonders), (42, 7, 3));
    world.towns_mut().get_mut(restored).unwrap().town.town_id = 11;
    assert_eq!(repair_in(&mut world, player, true), (true, None));
    assert_eq!(world.towns().get(restored).unwrap().town.town_id, 42);
    assert_eq!(world.area_ids.town, 95);
}
