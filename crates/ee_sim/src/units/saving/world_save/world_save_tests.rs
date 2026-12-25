//! The save protocol over mock I/O and first-tick repairs on live simulation records.

use super::*;
use crate::ids::{MapHandle, PlayerHandle, UnitHandle};
use crate::unit_ids::EEUnitGoalKind;
use crate::units::save_prim::Primitive;
use std::collections::VecDeque;

fn unit(id: u32) -> UnitHandle {
    UnitHandle::from_u64(0x100 + u64::from(id)).unwrap()
}

/// A forest: its address, its renewal, its tiles.
type Forest = (u64, u32, Vec<(i32, i32)>);

#[derive(Default)]
struct World {
    file: VecDeque<i64>,
    reads: usize,
    fail_read: Option<usize>,
    version: SaveVersion,
    chain: Vec<UnitHandle>,
    steps: [Vec<UnitHandle>; 3],
    forests: Vec<Forest>,
    ai: SavedSchedule,
    ai_restore: Option<(usize, SavedSchedule)>,
    tiles: Vec<Vec<UnitHandle>>,
    players: Vec<Vec<UnitHandle>>,
    ghosts: Vec<UnitHandle>,
    after: Vec<Pending>,
    ghost_cleanup_at: Option<usize>,
    destination: Box<crate::World>,
    parts: Vec<(bool, WorldPart)>,
}

impl World {
    fn unit_id(&self, u: UnitHandle) -> u32 {
        (u.raw() - 0x100) as u32
    }

    fn ghost_find(&self, id: u32) -> Option<EeUnitsWorldGhost> {
        self.destination.world_save_ghosts.records.iter().find(|r| r.id == id).copied()
    }
}

impl SaveIo for World {
    fn transfer(&mut self, field: Primitive<'_>) -> ee_base::fs::Result<()> {
        use Primitive::*;
        match field {
            WriteU32(v) => self.file.push_back(i64::from(v)),
            WriteI32(v) => self.file.push_back(i64::from(v)),
            WriteF32(v) => self.file.push_back(i64::from(v.to_bits())),
            WriteBool(v) => self.file.push_back(i64::from(v)),
            read => {
                self.reads += 1;
                if self.fail_read == Some(self.reads) {
                    return ee_base::fs::Error::check(2);
                }
                let Some(v) = self.file.pop_front() else { return ee_base::fs::Error::check(2) };
                match read {
                    ReadU32(out) => *out = v as u32,
                    ReadI32(out) => *out = v as i32,
                    ReadF32(out) => *out = f32::from_bits(v as u32),
                    ReadBool(out) => *out = v as u8 != 0,
                    _ => panic!("unexpected world field {read:?}"),
                }
            }
        }
        Ok(())
    }
}

#[test]
fn pending_replants_keep_order_and_do_not_consume_legacy_world_data() {
    let mut io = World::default();
    let ids = [0x0300_0ab6, 0x8000_0002, 0x0300_0ab6];
    assert_eq!(write_replants(&mut io, &ids), Ok(()));
    assert_eq!(read_replants(&mut io, SaveVersion::minor(289)), Ok(Vec::new()));
    assert_eq!(io.reads, 0);
    assert_eq!(read_replants(&mut io, SaveVersion::minor(290)), Ok(ids.to_vec()));
    assert!(io.file.is_empty());
    assert_eq!(write_replants(&mut io, &[]), Ok(()));
    assert_eq!(read_replants(&mut io, SaveVersion::minor(290)), Ok(Vec::new()));
}

#[test]
fn a_truncated_or_selection_based_replant_list_never_restores_partial_orders() {
    let mut io = World::default();
    assert_eq!(write_replants(&mut io, &[u32::MAX]), Err(fs::Error::Failed));
    assert!(io.file.is_empty());
    io.file.extend([2, 17, -1]);
    assert!(read_replants(&mut io, SaveVersion::minor(290)).is_err());
    io.file.extend([2, 17]);
    assert_eq!(read_replants(&mut io, SaveVersion::minor(290)), Err(fs::Error::AlreadyExists));
}

#[test]
fn the_rule_header_reads_all_three_fields_before_returning_the_first_error() {
    for fail_read in 2..=4 {
        let mut file =
            World { file: VecDeque::from([1, 42, 12, 1, 0]), fail_read: Some(fail_read), ..Default::default() };
        assert_eq!(PlayerRules::load(&mut file, true), Err(fs::Error::AlreadyExists));
        assert_eq!(file.reads, 4);
    }
}

#[test]
fn only_tiles_and_regions_keep_writing_after_an_error_and_keep_the_first_status() {
    #[derive(Default)]
    struct Writer(Vec<u32>);
    impl SaveIo for Writer {
        fn transfer(&mut self, field: Primitive<'_>) -> fs::Result<()> {
            let Primitive::WriteU32(word) = field else { panic!("expected a word") };
            self.0.push(word);
            match self.0.len() {
                2 => Err(fs::Error::Other(-27)),
                3 => Err(fs::Error::NotWritable),
                _ => Ok(()),
            }
        }
    }
    for (order, expected) in [
        (SavedOrder::Tiles(vec![(7, vec![21, 22])]), vec![1, 7, 2, 21, 22]),
        (SavedOrder::Regions(vec![3, 7, 5, 0]), vec![3, 7, 5, 0]),
        (SavedOrder::Players(vec![vec![21, 22]]), vec![1, 2]),
        (SavedOrder::Units { chain: vec![21, 22], steps: Default::default() }, vec![2, 21]),
    ] {
        let mut file = Writer::default();
        assert_eq!(order.write(&mut file), Err(fs::Error::Other(-27)));
        assert_eq!(file.0, expected);
    }
}

impl WorldHost for World {
    fn after_load(&mut self, pending: Pending, _sim_world: &mut crate::World) {
        self.after.push(pending);
    }
    fn version(&self) -> SaveVersion {
        self.version
    }
    fn load_part(&mut self, part: WorldPart, _areas: bool, _sim_world: &mut crate::World) -> fs::Result<()> {
        self.parts.push((true, part));
        Ok(())
    }
    fn save_part(&mut self, part: WorldPart, _sim_world: &mut crate::World) {
        self.parts.push((false, part));
    }
    fn order(&self, section: OrderSection, _sim_world: &crate::World) -> SavedOrder {
        match section {
            OrderSection::Units => SavedOrder::Units {
                chain: self.chain.iter().map(|&u| self.unit_id(u)).collect(),
                steps: self.steps.each_ref().map(|list| list.iter().map(|&u| self.unit_id(u)).collect()),
            },
            OrderSection::Tiles => SavedOrder::Tiles(
                TileLists::snapshot(self.tiles.len() as u32, None, |i| &self.tiles[i as usize])
                    .ids(|u| self.unit_id(u)),
            ),
            OrderSection::Regions => SavedOrder::Regions(vec![2, 3, 2, 7, u32::MAX, 5, 0]),
            OrderSection::Players => SavedOrder::Players(
                self.players.iter().map(|list| list.iter().map(|&u| self.unit_id(u)).collect()).collect(),
            ),
        }
    }
    fn timers(&self, _sim_world: &crate::World) -> SavedTimers {
        SavedTimers {
            forests: self
                .forests
                .iter()
                .filter(|(id, time, _)| *id != 0 && *time != 0)
                .map(|(_, time, points)| (*time, points.clone()))
                .collect(),
            schedule: self.ai,
        }
    }
    fn after_load_ai_schedule(&mut self, saved: SavedSchedule, _sim_world: &mut crate::World) {
        assert!(self.ai_restore.replace((self.after.len(), saved)).is_none());
    }
    fn ghosts(&self, _sim_world: &crate::World) -> (Vec<UnitHandle>, usize) {
        (self.ghosts.clone(), 1)
    }
    fn ghost_fields(&self, u: UnitHandle, complex: bool, _sim_world: &crate::World) -> EeUnitsWorldGhost {
        EeUnitsWorldGhost {
            id: self.unit_id(u),
            unit_type: Some(ClassId::new(7)),
            player: 2,
            hit_points: 50,
            tile_x: 3,
            tile_y: 4,
            is_built: true,
            resource_type: 1,
            resource_amount: 125,
            placement: [[1.5; 4]; 4],
            is_complex: complex,
            model_scale: complex.then_some(1.228_499_3),
        }
    }
    fn install_ghosts(&mut self, records: Vec<EeUnitsWorldGhost>, _sim_world: &mut crate::World) {
        install_ghost_records(&mut self.destination, records);
        assert!(self.ghost_cleanup_at.replace(self.after.len()).is_none());
    }
}

const PART_ORDER: [WorldPart; 11] = [
    WorldPart::PathRunning,
    WorldPart::AreaEffects,
    WorldPart::ExperimentTimers,
    WorldPart::Towns,
    WorldPart::ContinentRegions,
    WorldPart::ResourceState,
    WorldPart::PathSearches,
    WorldPart::ActiveGroups,
    WorldPart::GraphSearches,
    WorldPart::TechAllowed,
    WorldPart::TileTypes,
];
fn sample() -> World {
    World {
        version: SaveFeature::TileTypes.introduced(),
        chain: vec![unit(5), unit(2), unit(9)],
        steps: [vec![unit(2), unit(5)], vec![unit(9)], vec![]],
        forests: vec![(0x900, 1200, vec![(1, 2), (1, 3)]), (0x901, 0, vec![(4, 4)]), (0x902, 3400, vec![(8, -1)])],
        ai: SavedSchedule { next_player: 1, next_time: 4500 },
        tiles: [vec![], vec![5, 2], vec![9], vec![2, u32::MAX, 9]]
            .map(|ids| ids.into_iter().map(unit).collect())
            .into(),
        players: vec![vec![], vec![unit(2), unit(0x82), unit(5)]],
        ghosts: vec![unit(40), unit(41)],
        ..Default::default()
    }
}

#[test]
fn the_save_writes_every_part_in_order() {
    let sim_world = &mut crate::World::new();
    let mut w = sample();
    save_live(&mut w, sim_world);
    let words: Vec<i64> = w.file.iter().copied().collect();
    const NONE: i64 = u32::MAX as i64;
    let f15 = 1.5f32.to_bits() as i64;
    let mut expect = vec![
        3, 5, 2, 9, // the chain
        2, 2, 5, 1, 9, 0, // the stepped lists
        2, 1200, 2, 1, 2, 1, 3, 3400, 1, 8, -1, // the forests with a renewal
        1, 4500, // the schedule
        2, 1, 2, 5, 2, 3, 3, 2, NONE, 9, // the tiles of two units or more
        2, 3, 2, 7, NONE, 5, 0, // the regions' words
        2, // two ghosts, the first complex
        40, 7, 2, 50, 3, 4, 1,
    ];
    expect.extend(std::iter::repeat_n(f15, 16));
    expect.extend([1, 125, 1]);
    expect.extend([41, 7, 2, 50, 3, 4, 0]);
    expect.extend(std::iter::repeat_n(0, 16));
    expect.extend([1, 125, 0]);
    expect.extend([2, 0, 3, 2, 0x82, 5]); // the players' lists
    assert_eq!(words, expect);
    let parts: Vec<_> = w.parts.iter().map(|p| p.1).collect();
    assert_eq!(parts, PART_ORDER[..11]);
}

#[test]
fn a_load_reads_the_parts_and_queues_their_restores_in_order() {
    let sim_world = &mut crate::World::new();
    let mut w = sample();
    save_live(&mut w, sim_world);
    let mut l = World { file: w.file.clone(), version: SaveFeature::TileTypes.introduced(), ..Default::default() };
    assert_eq!(load_live(&mut l, sim_world), Ok(()));
    assert!(l.file.is_empty());
    assert_eq!(l.parts.iter().map(|p| p.1).collect::<Vec<_>>(), PART_ORDER[..11]);
    let pending = &l.after;
    assert_eq!(pending.len(), 5);
    assert_eq!(pending[0], Pending::UnitOrder(vec![5, 2, 9], [vec![2, 5], vec![9], vec![]]));
    assert_eq!(pending[1], Pending::Forests(vec![(1200, vec![(1, 2), (1, 3)]), (3400, vec![(8, -1)])]));
    assert_eq!(l.ai_restore, Some((2, SavedSchedule { next_player: 1, next_time: 4500 })));
    assert_eq!(pending[2], Pending::TileOrder(vec![(1, vec![5, 2]), (3, vec![2, u32::MAX, 9])]));
    assert_eq!(pending[3], Pending::RegionOrder(vec![(3, vec![7, u32::MAX]), (5, vec![])]));
    assert_eq!(l.ghost_cleanup_at, Some(4));
    assert_eq!(pending[4], Pending::PlayerUnitOrder(vec![vec![], vec![2, 0x82, 5]]));
    let found = l.ghost_find(41).expect("ghost 41");
    assert!(!found.is_complex && !found.is_built);
    assert_eq!((found.unit_type, found.hit_points, found.resource_amount), (Some(ClassId::new(7)), 50, 125));
    let found = l.ghost_find(40).expect("ghost 40");
    assert!(found.is_complex && found.is_built && found.placement[3][3] == 1.5);
    assert!(l.ghost_find(42).is_none());
    clear_ghost_records(&mut l.destination);
    assert!(l.ghost_find(40).is_none());
}

#[test]
fn complex_ghost_scale_survives_a_round_trip_without_shifting_legacy_or_simple_records() {
    let sim_world = &mut crate::World::new();
    for feature in [SaveFeature::TileTypes, SaveFeature::GhostScale] {
        let mut saved = sample();
        saved.version = feature.introduced();
        save_live(&mut saved, sim_world);
        let mut loaded = World { file: saved.file, version: feature.introduced(), ..Default::default() };
        assert_eq!(load_live(&mut loaded, sim_world), Ok(()));
        assert!(loaded.file.is_empty());
        let ghost = loaded.ghost_find(40).unwrap();
        assert!(loaded.ghost_find(41).unwrap().model_scale.is_none());
        let mut animal = Box::new(crate::world::Unit::new(true));
        animal.physical_model.scale = 1.;
        let (id, handle) = loaded.destination.units_mut().insert(animal, false);
        ghost.apply(&mut loaded.destination, handle);
        let scale = loaded.destination.units().get(id).unwrap().physical_model.scale;
        assert_eq!(scale, if feature == SaveFeature::GhostScale { 1.228_499_3 } else { 1. });
    }
}

#[test]
fn truncated_ghosts_leave_the_destination_and_cleanup_queue_unchanged() {
    let sim_world = &mut crate::World::new();
    let mut old = World::default();
    let mut other = World::default();
    let ghost = EeUnitsWorldGhost { id: 34, ..Default::default() };
    install_ghost_records(&mut old.destination, vec![ghost]);
    old.file = VecDeque::from([1, 79]);
    assert_eq!(load_ghosts(&mut old, true, true, sim_world), Err(fs::Error::AlreadyExists));
    assert_eq!(old.ghost_find(34), Some(ghost));
    assert!(old.ghost_cleanup_at.is_none());
    // The last field of the first complex ghost is its scale from 0.285.
    let mut saved = sample();
    saved.version = SaveFeature::GhostScale.introduced();
    saved.ghosts.truncate(1);
    save_ghosts(&mut saved, sim_world);
    saved.file.pop_back();
    old.file = saved.file;
    old.version = saved.version;
    assert_eq!(load_ghosts(&mut old, true, true, sim_world), Err(fs::Error::AlreadyExists));
    assert_eq!(old.ghost_find(34), Some(ghost));
    assert!(old.ghost_cleanup_at.is_none());
    other.file.push_back(0);
    assert_eq!(load_ghosts(&mut other, true, true, sim_world), Ok(()));
    assert_eq!(other.ghost_cleanup_at, Some(0));
    assert_eq!(old.ghost_find(34), Some(ghost));
    assert!(other.ghost_find(34).is_none());
}

#[test]
fn graph_searches_existed_before_the_groups_that_precede_them_in_the_file() {
    use WorldPart::{ActiveGroups, GraphSearches};
    for (minor, tail) in [(277, &[][..]), (278, &[GraphSearches]), (279, &[ActiveGroups, GraphSearches])] {
        let mut world = crate::World::new();
        let mut saved = sample();
        saved.version = SaveVersion::minor(minor);
        save_live(&mut saved, &mut world);
        let mut loaded = World { file: saved.file, version: saved.version, ..Default::default() };
        assert_eq!(load_live(&mut loaded, &mut world), Ok(()));
        let expected: Vec<_> = PART_ORDER[..7].iter().chain(tail).copied().collect();
        for parts in [saved.parts, loaded.parts] {
            assert_eq!(parts.iter().map(|p| p.1).collect::<Vec<_>>(), expected, "0.{minor}");
        }
    }
}

#[test]
fn the_tech_flags_follow_the_graph_searches_from_0_282_only() {
    let sim_world = &mut crate::World::new();
    // The last version before tech flags has both active groups and graph searches.
    let mut w = sample();
    w.version = SaveVersion::minor(281);
    save_live(&mut w, sim_world);
    assert_eq!(w.parts.iter().map(|p| p.1).collect::<Vec<_>>(), PART_ORDER[..9]);
    let mut l = World { file: w.file.clone(), version: w.version, ..Default::default() };
    assert_eq!(load_live(&mut l, sim_world), Ok(()));
    assert_eq!(l.parts.iter().map(|p| p.1).collect::<Vec<_>>(), PART_ORDER[..9]);
    // 0.282: the tech flags last, after the graph searches
    let mut n = World { file: w.file.clone(), version: SaveFeature::TechAllowed.introduced(), ..Default::default() };
    assert_eq!(load_live(&mut n, sim_world), Ok(()));
    assert_eq!(n.parts.len(), 10);
    assert_eq!(n.parts.last(), Some(&(true, WorldPart::TechAllowed)));
}

#[test]
fn the_tile_types_follow_the_tech_flags_from_0_283_only() {
    let sim_world = &mut crate::World::new();
    // a 0.282 save (the predicates up to the tech flags): no tile types part either way
    let mut w = sample();
    w.version = SaveFeature::TechAllowed.introduced();
    save_live(&mut w, sim_world);
    assert_eq!(w.parts.iter().map(|p| p.1).collect::<Vec<_>>(), PART_ORDER[..10]);
    let mut l = World { file: w.file.clone(), version: SaveFeature::TechAllowed.introduced(), ..Default::default() };
    assert_eq!(load_live(&mut l, sim_world), Ok(()));
    assert_eq!(l.parts.iter().map(|p| p.1).collect::<Vec<_>>(), PART_ORDER[..10]);
    // 0.283: the tile types last, after the tech flags
    let mut s = sample();
    s.version = SaveFeature::TileTypes.introduced();
    save_live(&mut s, sim_world);
    assert_eq!(s.parts.last(), Some(&(false, WorldPart::TileTypes)));
    let mut n = World { file: s.file.clone(), version: SaveFeature::TileTypes.introduced(), ..Default::default() };
    assert_eq!(load_live(&mut n, sim_world), Ok(()));
    assert_eq!(n.parts.len(), 11);
    assert_eq!(n.parts.last(), Some(&(true, WorldPart::TileTypes)));
}

#[test]
fn schedule_restore_validates_the_loaded_roster_before_changing_the_deadline() {
    let mut schedule = SavedSchedule::default();
    let valid = SavedSchedule { next_player: 2, next_time: 99 };
    schedule.restore(valid, 3).unwrap();
    for count in [0, 3] {
        let err = schedule.restore(SavedSchedule { next_player: count, next_time: 5 }, count as usize).unwrap_err();
        assert!(err.contains("loaded computer players"));
        assert_eq!(schedule, valid);
    }
}

#[test]
fn partial_schedule_is_not_queued() {
    let sim_world = &mut crate::World::new();
    let mut w = World { file: VecDeque::from([1, 4500]), fail_read: Some(2), ..Default::default() };
    assert!(load_ai_schedule(&mut w, sim_world).is_err());
    assert!(w.ai_restore.is_none());
}

#[test]
fn a_failed_read_stops_the_parts_after_it() {
    let sim_world = &mut crate::World::new();
    let mut w = sample();
    save_live(&mut w, sim_world);
    // the first forest's last tile read (the 17th) fails: no forests' restore, no later part
    let mut l = World {
        file: w.file.clone(),
        version: SaveFeature::TileTypes.introduced(),
        fail_read: Some(17),
        ..Default::default()
    };
    assert!(load_live(&mut l, sim_world).is_err());
    assert_eq!(l.after.len(), 1);
    assert!(l.parts.is_empty());
    // a save without the running state: the order and the forests only
    let mut v = sample();
    v.version = SaveVersion::default();
    save_live(&mut v, sim_world);
    assert_eq!(v.file.len(), 21);
    let mut l = World { file: v.file.clone(), ..Default::default() };
    assert_eq!(load_live(&mut l, sim_world), Ok(()));
    assert_eq!(l.after.len(), 2);
}

#[test]
fn short_order_sections_stop_before_the_next_field_and_never_publish_partial_ids() {
    let sim_world = &mut crate::World::new();
    use OrderSection::*;
    for section in [Units, Tiles, Regions, Players] {
        let mut stream = sample();
        assert_eq!(stream.order(section, sim_world).write(&mut stream), Ok(()));
        for fail_at in 1..=stream.file.len() {
            let mut read = World { file: stream.file.clone(), fail_read: Some(fail_at), ..Default::default() };
            assert_eq!(section.load(&mut read, sim_world), Err(fs::Error::AlreadyExists));
            assert_eq!(read.reads, fail_at);
            assert!(read.after.is_empty());
        }
    }
}

fn loaded(ids: &[u32]) -> crate::World {
    let mut w = crate::World::new();
    let seat = crate::ids::PlayerId::new(0).unwrap();
    let mut player = Box::new(crate::world::Player::new());
    let mut previous = None;
    let mut after = crate::world::unit::Before::Head;
    for &id in ids {
        let mut u = Box::new(crate::world::Unit::new(true));
        u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        u.rts.unit_id = id;
        u.rts.player = Some(seat);
        u.rts.tile_xy.get_or_insert_default()[0] = if id == 9 { 3 } else { 1 };
        u.rts.is_valid = true;
        u.tile_node = Some(Default::default());
        u.rts.previous = previous;
        let (key, h) = w.units_mut().insert(u, false);
        w.unit_ids.register(id, h);
        if let Some(k) = previous {
            w.units_mut().get_mut(k).unwrap().rts.next = Some(key)
        } else {
            player.objects.first_unit = Some(h);
        }
        player.objects.last_unit = Some(h);
        previous = Some(key);
        let b = &mut player.buckets[id as usize & 127];
        if b.count == 0 {
            b.first = Some(h);
        }
        b.count += 1;
        crate::units::placement::link_in(&mut w, h, after);
        after = crate::world::unit::Before::Unit(h);
    }
    player.rts.unit_count = ids.len() as u32;
    w.set_player(seat, player);
    w
}

#[test]
fn native_unit_order_rejects_bad_rows_before_acquiring_holders() {
    let mut w = loaded(&[2, 5, 12, 9]);
    let keys = [2, 5, 9, 12].map(|id| {
        let handle = restored_unit(&w, id);
        let key = w.unit_id_of_handle(handle).unwrap();
        crate::units::placement::Change::Unlink.apply_in(&mut w, handle);
        w.units_mut().get_mut(key).unwrap().rts.tile_node = Some(key);
        key
    });
    // A detached node can have an active entry even while off the map.
    w.units_mut().get_mut(keys[3]).unwrap().rts.tile_xy = None;
    let chain = vec![5, 2, 9];
    let lists = [vec![12, 2], vec![5], vec![2]];
    for bad in [
        Pending::UnitOrder(vec![5, 5, 9], lists.clone()),
        Pending::UnitOrder(vec![9, 5], lists.clone()),
        Pending::UnitOrder(vec![2, 7], lists.clone()),
        Pending::UnitOrder(chain.clone(), [vec![2], vec![5], vec![77]]),
        Pending::UnitOrder(chain.clone(), [vec![2, 2], vec![], vec![]]),
    ] {
        assert!(bad.stage_unit_order(&mut w).is_err());
        assert!(chain_ids(&w).is_empty());
        assert_eq!(keys.map(|key| w.units().holders(key)), [Some(1); 4]);
    }
    let saved = Pending::UnitOrder(chain.clone(), lists.clone());
    saved.clone().stage_unit_order(&mut w).unwrap();
    assert!(saved.stage_unit_order(&mut w).is_err());
    assert_eq!(OrderSection::Units.capture(&w), SavedOrder::Units { chain, steps: lists });
    assert_eq!(keys.map(|key| w.units().holders(key)), [Some(4), Some(2), Some(1), Some(3)]);
    assert_eq!(w.active_lists.active, [2, 12].into_iter().collect());
}

#[test]
fn the_unit_order_relinks_the_chain_and_sets_the_stepped_lists() {
    use crate::world::game_hooks::{LoadQueue, TestOwner};
    let mut w = loaded(&[5, 2, 9]);
    w.fixups.restore_world(Pending::UnitOrder(vec![5, 2, 9], [vec![2, 5], vec![9], vec![]]));
    w.fixups.restore_world(Pending::UnitOrder(vec![2, 5, 9], [vec![5, 9, 5], vec![], vec![2]]));
    let owner = TestOwner(std::sync::Mutex::new(w));
    assert!(LoadQueue::records_for(&owner).next().is_none());
    let mut w = owner.0.lock().unwrap();
    assert!(w.fixups.is_empty());
    assert_eq!(chain_ids(&w), [2, 5, 9]);
    assert_eq!(StepList::SAVE_ORDER.map(|list| active_ffi::active_list_in(&w, list)), [vec![5, 9], vec![], vec![2]]);
    assert_eq!(
        [5, 2, 9].map(|id| w.units().holders(w.unit_id_of_handle(restored_unit(&w, id)).unwrap()).unwrap()),
        [3, 2, 3]
    );
    assert!(w.active_lists.active.contains(&9));
    assert!(!w.active_lists.active.contains(&2));
    let warnings = Pending::UnitOrder(vec![9, 5, 2], [vec![5, 9, 77], vec![], vec![2]]).apply(&mut w).unwrap().warnings;
    assert!(warnings.contains("loaded units are not the saved ones"));
    assert!(warnings.contains("saved stepped unit 77"));
    assert_eq!(chain_ids(&w), [2, 5, 9]);
    // A unit named twice leaves the chain as it is, too.
    let warnings = Pending::UnitOrder(vec![2, 2, 9], [vec![5, 9], vec![], vec![2]]).apply(&mut w).unwrap().warnings;
    assert!(warnings.contains("loaded units are not the saved ones"));
    assert_eq!(chain_ids(&w), [2, 5, 9]);
}

/// A map of two by two tiles, with these units on the tile at (1, 0).
fn map_with(world: &mut crate::World, ids: &[u32], terrain: &[i32; 4]) -> Option<MapHandle> {
    let mut map = crate::world::Map::new(1.0);
    map.rts.size = 2;
    map.reserve_tiles(4);
    map.reset_grid(4);
    for (x, y) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        let (index, _) = map.take_next_tile(0.).unwrap();
        map.set_grid_slot(x, y, Some(index));
    }
    for &id in ids {
        map.tile_by_grid_index_mut(1).unwrap().add_unit_raw(restored_unit(world, id).unwrap());
    }
    let map = Some(world.install_map(Box::new(map)));
    restore_terrain(world, map, terrain);
    map
}

#[test]
fn the_orders_and_the_terrain_of_one_world_come_back_in_another() {
    let mut saved = loaded(&[5, 2, 9]);
    let from = map_with(&mut saved, &[5, 2], &[3, 3, 7, 4]);
    for (list, ids) in StepList::SAVE_ORDER.into_iter().zip([&[2, 5][..], &[9], &[]]) {
        active_ffi::active_set_list_in(&mut saved, list, ids);
    }
    // The same units under other handles, on a map with another one.
    let mut world = loaded(&[2, 5, 9]);
    world.install_map(Box::new(crate::world::Map::new(1.0)));
    let to = map_with(&mut world, &[2, 5], &[1; 4]);
    assert_ne!([5, 2].map(|id| restored_unit(&saved, id)), [5, 2].map(|id| restored_unit(&world, id)));
    assert_ne!(from, to);

    for section in [OrderSection::Units, OrderSection::Tiles] {
        assert_ne!(section.capture(&world), section.capture(&saved));
        let mut file = World::default();
        assert_eq!(section.capture(&saved).write(&mut file), Ok(()));
        let pending = section.read(&mut file).unwrap();
        assert!(file.file.is_empty());
        assert!(pending.apply(&mut world).is_none(), "no warning and no last release");
        assert_eq!(section.capture(&world), section.capture(&saved));
    }
    // The unit added last is first on its tile.
    assert_eq!(TileLists::save(&world, to), [(1, vec![2, 5])]);

    let (size, runs) = terrain_runs(&saved, from);
    let types: Vec<_> = runs.iter().flat_map(|&(count, kind)| std::iter::repeat_n(kind, count as usize)).collect();
    restore_terrain(&mut world, to, &types);
    assert_eq!(terrain_runs(&world, to), (size, runs));
    // No map: nothing to save and nothing to put back.
    assert_eq!(terrain_runs(&world, None), (0, Vec::new()));
    assert!(TileLists::save(&world, None).is_empty());
}

#[test]
fn last_release_pauses_before_deactivation_and_list_publication() {
    let mut w = loaded(&[2, 5]);
    let handle = restored_unit(&w, 2);
    let key = w.unit_id_of_handle(handle).unwrap();
    w.units_mut().set_holders(key, 2);
    active_ffi::active_set_list_in(&mut w, StepList::Update, &[2]);
    active_ffi::set_active_in(&mut w, 2, true);
    let pause = Pending::UnitOrder(vec![2, 5], [vec![5], vec![], vec![]]).apply(&mut w).unwrap();
    let (release, resume) = pause.resume.unwrap();
    assert_eq!(release.unit, handle);
    assert!(w.active_lists.active.contains(&2));
    assert_eq!(active_ffi::active_list_in(&w, StepList::Update), [2]);
    assert!(resume.advance(&mut w, String::new()).is_none());
    assert!(!w.active_lists.active.contains(&2));
    assert_eq!(active_ffi::active_list_in(&w, StepList::Update), [5]);
}

/// What a load leaves for the first tick is right for a game: nothing happens in between. The scenario editor has no
/// ticks. There the load must end at once, or the first tick of the scenario's test takes back what the author did since.
#[test]
fn an_authors_changes_outlive_the_first_tick_only_when_the_load_has_ended() {
    use crate::ids::{PlayerId, TechnologyId};
    use crate::world::game_hooks::{LoadQueue, TestOwner};

    #[derive(Debug, PartialEq)]
    struct State {
        stepped: Vec<u32>,
        terrain: Vec<(u32, i32)>,
        technology_allowed: bool,
        rules: (i32, i32, bool),
        clock: u32,
        seed: u32,
    }
    let seat = PlayerId::new(0).unwrap();
    let after_the_first_tick = |load_ends_in_the_editor: bool| {
        let mut w = loaded(&[2, 5]);
        let map = map_with(&mut w, &[], &[1; 4]);
        let store = w.tech_mut();
        let tree = store.new_tree();
        let epoch = store.prepare_epoch(tree, 0);
        let node = store.prepare_node(epoch);
        store.node_data_mut(node).unwrap().fields.id = TechnologyId::new(1000);
        store.index_database_node(epoch, 0, node);
        w.player_mut(seat).unwrap().objects.technologies = Some(tree);

        // The file's work for the first tick.
        w.fixups.restore_world(Pending::UnitOrder(vec![2, 5], [vec![2], vec![], vec![]]));
        w.fixups.restore_terrain(vec![3; 4]);
        w.fixups.restore_technologies(vec![vec![1000]]);
        let rules = PlayerRules { population_bonus: 5, gatherer_limit: 6, instant_build: true, ..Default::default() };
        w.fixups.restore_world(Pending::PlayerRules(vec![rules]));
        w.fixups.restore_tick(41, 7);
        let owner = TestOwner(std::sync::Mutex::new(w));
        let first_tick = || assert!(LoadQueue::records_for(&owner).next().is_none());
        if load_ends_in_the_editor {
            first_tick();
        }

        // The author places a unit, paints the map, allows a technology and changes the player's rules; the test starts
        // its own clock.
        let mut w = owner.0.lock().unwrap();
        active_ffi::active_set_list_in(&mut w, StepList::Update, &[2, 5]);
        for id in [2, 5] {
            let key = w.unit_id_of_handle(restored_unit(&w, id)).unwrap();
            active_ffi::set_active_in(&mut w, id, true);
            w.units_mut().set_holders(key, 3);
        }
        restore_terrain(&mut w, map, &[8; 4]);
        w.tech_mut().fields_mut(node).is_allowed = true;
        let fields = &mut w.player_mut(seat).unwrap().fields;
        (fields.share_bonus, fields.mining_limit, fields.instant_build) = (50, 60, false);
        w.restore_physics_tick(0, 70);
        drop(w);
        first_tick();

        let w = owner.0.lock().unwrap();
        let fields = &w.player(seat).unwrap().fields;
        State {
            stepped: active_ffi::active_list_in(&w, StepList::Update),
            terrain: terrain_runs(&w, map).1,
            technology_allowed: w.tech().fields(node).is_allowed,
            rules: (fields.share_bonus, fields.mining_limit, fields.instant_build),
            clock: w.saved_physics().current_tick,
            seed: w.gameplay_seed(),
        }
    };
    let author = State {
        stepped: vec![2, 5],
        terrain: vec![(4, 8)],
        technology_allowed: true,
        rules: (50, 60, false),
        clock: 0,
        seed: 70,
    };
    let file = State {
        stepped: vec![2],
        terrain: vec![(4, 3)],
        technology_allowed: false,
        rules: (5, 6, true),
        clock: 41,
        seed: 7,
    };
    assert_eq!([true, false].map(after_the_first_tick), [author, file]);
}

/// The editor's test of a scenario could begin with the step lists of an older load: units placed since then were in
/// no list, never moved, and were saved like that.
#[test]
fn placed_units_that_are_in_no_saved_list_move_again() {
    let order = |lists| Pending::UnitOrder(vec![2, 5, 12, 9], lists);
    let world = || {
        let mut w = loaded(&[2, 5, 12, 9]);
        let class = crate::ids::ClassId::new(1);
        w.unit_classes_mut().insert(class, crate::world::UnitClass::new());
        for id in [2, 5, 12, 9] {
            let key = w.unit_id_of_handle(restored_unit(&w, id)).unwrap();
            let unit = w.units_mut().get_mut(key).unwrap();
            unit.unit.complex_unit = Some(key);
            unit.unit.unit_class = Some(class);
            unit.unit.hit_points = if id == 12 { 0 } else { 10 };
        }
        w
    };
    let lists = |w: &crate::World| StepList::SAVE_ORDER.map(|list| active_ffi::active_list_in(w, list));

    let mut w = world();
    let placed: Vec<_> = chain_ids(&w).into_iter().filter(|&id| id != 12).collect();
    let warnings = order([vec![], vec![], vec![]]).apply(&mut w).unwrap().warnings;
    assert!(warnings.contains("3 placed units were in no saved list"), "{warnings}");
    let [stepped, ..] = lists(&w);
    assert_eq!(stepped.iter().copied().collect::<std::collections::BTreeSet<_>>(), placed.into_iter().collect());
    assert_eq!(w.active_lists.active, [2, 5, 9].into_iter().collect());
    let key = w.unit_id_of_handle(restored_unit(&w, 2)).unwrap();
    assert_eq!(w.units().holders(key), Some(3));

    // Whatever is stepped or queued stays as it was saved, and a dying unit is let be.
    let mut w = world();
    let saved = [vec![9], vec![5], vec![2]];
    assert!(order(saved.clone()).apply(&mut w).is_none());
    assert_eq!(lists(&w), saved);
}

#[test]
fn restore_players_without_a_published_header_preserves_bucket_neighbors_and_long_lists() {
    let mut w = loaded(&[2, 0x82, 5]);
    assert!(Pending::PlayerUnitOrder(vec![vec![5, 2]]).apply(&mut w).is_none());
    assert_eq!(crate::units::player_roster::unit_ids(&w, 0), [5, 2, 0x82]);
    for id in [2, 5] {
        assert!(restored_unit(&w, id).is_some());
    }
    let order: Vec<_> = (1..=70).collect();
    let mut w = loaded(&order);
    let reversed = order.into_iter().rev().collect::<Vec<_>>();
    assert!(Pending::PlayerUnitOrder(vec![reversed.clone()]).apply(&mut w).is_none());
    assert_eq!(crate::units::player_roster::unit_ids(&w, 0), reversed);
}

#[test]
fn ghost_creation_requires_a_live_class_and_player() {
    let record = EeUnitsWorldGhost { id: 42, ..Default::default() };
    assert!(GhostInit::new(record, None, Some(PlayerHandle::fixture(7))).is_none());
    assert!(GhostInit::new(record, Some(UnitClassHandle::fixture(12)), None).is_none());
    let init = GhostInit::new(record, Some(UnitClassHandle::fixture(12)), Some(PlayerHandle::fixture(7))).unwrap();
    assert_eq!(
        (init.record, init.class, init.player),
        (record, Some(UnitClassHandle::fixture(12)), PlayerHandle::fixture(7))
    );
    let mut world = crate::World::new();
    let GhostRequest::Ready(simple) = init.begin(&mut world) else { panic!("simple ctor reentered") };
    assert_eq!(simple.complex, None);
    assert!(simple.unit.is_some());
    assert!(matches!(request_ghost(&mut world,42),GhostRequest::Ready(ghost) if ghost==simple));
    let complex = GhostInit::new(
        EeUnitsWorldGhost { is_complex: true, ..record },
        Some(UnitClassHandle::fixture(12)),
        Some(PlayerHandle::fixture(7)),
    )
    .unwrap();
    assert!(matches!(complex.begin(&mut world), GhostRequest::Create(_)));
    assert_eq!(world.world_save_ghosts.made, [simple.unit.unwrap()]);
}

#[test]
fn ghost_keeps_its_last_tile_for_sight_without_occupying_it() {
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.rts.size = 4;
    map.reserve_tiles(1);
    map.reset_grid(16);
    let (slot, _) = map.take_next_tile(0.0).unwrap();
    map.set_grid_slot(2, 1, Some(slot));
    world.install_map(map);
    let pos = Some(crate::ids::TilePos::new(2, 1));
    for (id, is_complex, tile_x, tile_y, expected) in
        [(42, true, 2, 1, pos), (43, false, 2, 1, pos), (44, true, -10000, -10000, None), (45, true, 1, 2, None)]
    {
        let u = Box::new(crate::world::Unit::new(is_complex));
        let (_, handle) = world.units_mut().insert(u, false);
        let record = EeUnitsWorldGhost { id, is_complex, tile_x, tile_y, ..Default::default() };
        record.apply(&mut world, handle);
        let u = world.units().get_by_handle(handle).unwrap();
        assert_eq!(u.rts.tile, expected, "ghost {id}");
        assert!(!u.rts.is_valid);
    }
    assert!(world.map().unwrap().tile(2, 1).unwrap().is_units_empty());
}

#[test]
fn made_ghost_stays_resolvable_and_preserves_legacy_resources() {
    let mut world = crate::World::new();
    let mut u = Box::new(crate::world::unit::Unit::new(true));
    u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    u.unit.resource_amount = 128;
    let (_, h) = world.units_mut().insert(u, false);
    let mut g =
        EeUnitsWorldGhost { id: 42, is_complex: true, is_built: true, resource_type: u32::MAX, ..Default::default() };
    g.placement[1][3] = 42.0;
    let restored = g.apply(&mut world, h);
    assert_eq!(restored, GhostHandle { unit: Some(h), complex: Some(h) });
    assert!(matches!(request_ghost(&mut world, 42), GhostRequest::Ready(ghost) if ghost == restored));
    assert!(matches!(request_ghost(&mut world, 41), GhostRequest::Ready(ghost) if ghost == GhostHandle::default()));
    let u = crate::units::ffi::resolve_unit_in(&world, 42).unwrap();
    assert_eq!(u.key(), Some(h));
    assert!(!u.rts.is_valid);
    assert!(u.complex.is_built);
    assert_eq!(u.physical_model.location.m[1][3], 42.0);
    assert_eq!(u.unit.resource_amount, 128);
    world.units_mut().get_by_handle_mut(h).unwrap().rts.object_kind = crate::units::kinds::ObjectKind::Unit;
    assert!(
        matches!(request_ghost(&mut world, 42), GhostRequest::Ready(ghost) if ghost.unit == Some(h) && ghost.complex.is_none())
    );
}

#[test]
fn goal_target_prefers_live_units_and_only_falls_back_for_a_missing_kind() {
    use crate::units::kinds::ObjectKind;
    let mut world = crate::World::new();
    let mut add = |kind| {
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.unit_id = 42;
        unit.rts.object_kind = kind;
        world.units_mut().insert(unit, false).1
    };
    let ghost = add(ObjectKind::ComplexUnit);
    let simple = add(ObjectKind::Unit);
    let complex = add(ObjectKind::ComplexUnit);
    world.world_save_ghosts.made.push(ghost);
    for (live, need_complex, expected) in [
        (None, false, ghost),
        (Some(simple), false, simple),
        (Some(simple), true, ghost),
        (Some(complex), true, complex),
    ] {
        assert!(
            matches!(saved_goal_target(&mut world,42,live,need_complex),GhostRequest::Ready(h) if h.unit==Some(expected))
        );
    }
    use crate::units::{gather, goal_obj::GoalMutation};
    let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalGather, false, 0);
    for target in [SavedTarget::Resource(42), SavedTarget::Storage(42)] {
        assert!(
            matches!(RestoreTarget{goal: Some(goal),target}.prepare_in(&mut world),TargetRestore::Installed(handle) if handle==Some(ghost))
        );
    }
    assert_eq!(gather::gather_units_in(&world, goal), (Some(ghost), Some(ghost)));
    let clear = RestoreTarget { goal: Some(goal), target: SavedTarget::Storage(41) };
    assert!(matches!(clear.prepare_in(&mut world), TargetRestore::Installed(None)));
    assert_eq!(gather::gather_units_in(&world, goal), (Some(ghost), None));
}

#[test]
fn match_reset_forgets_queued_contacts_ghosts_and_old_formation_handles() {
    use crate::formations::units::{formation_dereference_in, formation_new_in};
    use crate::formations::FormationKind;
    let mut world = crate::World::new();
    let old = formation_new_in(&mut world, FormationKind::LongLine);
    world.executing_local_selection = true;
    world.sight_updates_enabled = false;
    world.dop_contacts_loaded.push((UnitHandle::fixture(12), 42, vec![34]));
    world.world_save_ghosts.records.push(EeUnitsWorldGhost { id: 42, ..Default::default() });
    world.world_save_ghosts.made.push(UnitHandle::fixture(12));
    world.clear();
    assert!(!world.executing_local_selection);
    assert!(world.sight_updates_enabled);
    assert!(world.dop_contacts_loaded.is_empty());
    assert!(world.world_save_ghosts.records.is_empty());
    assert!(take_ghost_references(&mut world).is_empty());
    assert!(world.formations.is_empty());
    let new = formation_new_in(&mut world, FormationKind::LongLine);
    formation_dereference_in(&mut world, old);
    assert_eq!(world.formations.snapshot(new).unwrap().1, 1);
}

#[test]
fn first_tick_releases_temporary_references_before_discarding_ghost_records() {
    let mut world = crate::World::new();
    let ghost = EeUnitsWorldGhost { id: 42, ..Default::default() };
    world.world_save_ghosts.records.push(ghost);
    world.world_save_ghosts.made.extend([12, 34].map(UnitHandle::fixture));
    assert_eq!(take_ghost_references(&mut world), [12, 34].map(UnitHandle::fixture));
    assert_eq!(world.world_save_ghosts.records, [ghost]);
    // Any new references made by the destructors belong to a subsequent batch.
    world.world_save_ghosts.made.push(UnitHandle::fixture(56));
    clear_ghost_records(&mut world);
    assert!(world.world_save_ghosts.records.is_empty());
    assert_eq!(take_ghost_references(&mut world), [UnitHandle::fixture(56)]);
}

#[test]
fn tile_order_and_terrain_use_the_saved_grid_even_with_a_newer_map_installed() {
    use crate::world::{Map, Unit};
    let mut world = crate::World::new();
    let [first, second] = [11, 12].map(|id| {
        let mut unit = Box::new(Unit::new(true));
        unit.rts.unit_id = id;
        world.units_mut().insert(unit, false).1
    });
    let mut map = Map::new(1.0);
    map.rts.size = 2;
    map.reserve_tiles(4);
    map.reset_grid(4);
    for (x, y) in [(1, 1), (0, 0), (1, 0)] {
        let (index, _) = map.take_next_tile(2.5).unwrap();
        map.set_grid_slot(x, y, Some(index));
    }
    let tile = map.tile_by_grid_index_mut(1).unwrap();
    tile.add_unit_raw(second);
    tile.add_unit_raw(first);
    map.init_unit_regions(2, 1);
    let table = map.unit_regions_mut().unwrap();
    table.add(0, 0, Some(first));
    table.add(0, 0, Some(second));
    let saved = Some(world.install_map(Box::new(map)));
    let other = world.install_map(Box::new(Map::new(1.0)));
    restore_terrain(&mut world, saved, &[3, 3, 7, 4]);
    assert_eq!(terrain_runs(&world, saved), (2, vec![(2, 3), (1, -1), (1, 4)]));
    restore_terrain(&mut world, saved, &[-1, 9, 2, -1]);
    restore_terrain(&mut world, saved, &[1, 1]);
    assert_eq!(terrain_runs(&world, saved), (2, vec![(1, 3), (1, 9), (1, -1), (1, 4)]));
    assert_eq!(TileLists::save(&world, saved), [(1, vec![11, 12])]);
    let order = [(1, vec![12, 11]), (1, vec![12, 12]), (2, vec![]), (4, vec![]), (1, vec![11, 12])];
    let mut header = crate::world::view_tests::FakeWorld::default();
    header.rts.map = saved;
    crate::world::game_hooks::GameSession::publish(
        &mut world,
        crate::world::WorldView::fixture(&header).fixture_records(),
    );
    let diagnostics = Pending::TileOrder(order.into()).apply(&mut world).unwrap();
    assert!(diagnostics.warnings.contains("1 tiles"));
    assert!(Pending::RegionOrder(vec![(0, vec![12, 11]), (4, vec![]), (0, vec![11, 12])]).apply(&mut world).is_none());
    assert_eq!(
        world.map_by_handle(saved).unwrap().unit_regions_ref().unwrap().at(0).unwrap().as_slice(),
        [second, first].map(Some)
    );
    assert_eq!(TileLists::save(&world, saved), [(1, vec![12, 11])]);
    world.remove_map(other);
    world.remove_map(saved);
    assert_eq!(terrain_runs(&world, saved), (0, Vec::new()));
}

fn forest_fixture() -> (crate::World, crate::astar::cm::EeAStarCmRecord, crate::ids::AreaHandle) {
    use crate::astar::{
        cm::{EeAStarCmRecord, EeAStarCmTable as Table},
        continent::EeAStarContinentList,
        continent_grid::TilePoint,
    };
    let mut world = crate::World::new();
    let continent = world.areas_mut().alloc(Table::Continents).1;
    let forest = world.areas_mut().alloc(Table::Forests).1;
    world.areas_mut().continent_mut(continent).unwrap().rec.lists_mut().add_id(EeAStarContinentList::Forests, 1);
    let points = FOREST_TILES.map(|(x, y)| TilePoint { x, y });
    crate::astar::cm_host::area_create_in(&mut world, forest, &points);
    let mut manager = EeAStarCmRecord::new();
    manager.width = 4;
    manager.height = 4;
    manager.continent_ids = Some(Box::new([1; 16]));
    manager.tables_mut().tables[Table::Continents as usize] = vec![None, Some(continent)];
    manager.tables_mut().tables[Table::Forests as usize] = vec![None, Some(forest)];
    (world, manager, forest)
}

const FOREST_TILES: [(i32, i32); 5] = [(1, 1), (1, 3), (3, 1), (3, 3), (2, 2)];

#[test]
fn each_rebuilt_forest_keeps_the_saved_renewal_even_if_tiles_changed() {
    let (mut world, manager, forest) = forest_fixture();
    assert!(!restore_forests(&mut world, Some(&manager), &[(77, vec![(2, 2)])], ForestLayout::Rebuilt));
    assert_eq!(world.areas().forest(forest).unwrap().rec.next_renewal, 77);
    assert!(restore_forests(&mut world, Some(&manager), &[(88, FOREST_TILES.to_vec())], ForestLayout::Rebuilt));
    assert_eq!(world.areas().forest(forest).unwrap().rec.next_renewal, 88);
}

#[test]
fn saved_forest_requires_one_exact_tile_set() {
    use crate::astar::{cm::EeAStarCmTable as Table, continent::EeAStarContinentList, continent_grid::TilePoint};
    let (mut world, mut manager, _) = forest_fixture();
    assert!(restore_forests(&mut world, Some(&manager), &[], ForestLayout::Saved));
    for row in [
        (0, FOREST_TILES.to_vec()),
        (17, vec![]),
        (17, vec![(2, 2)]),
        (17, vec![(2, 2); 5]),
        (17, vec![(1, 1), (1, 3), (3, 1), (3, 3), (0, 0)]),
    ] {
        assert!(!restore_forests(&mut world, Some(&manager), &[row], ForestLayout::Saved));
    }
    let continent = manager.table_at(Table::Continents, 1);
    let other = world.areas_mut().alloc(Table::Forests).1;
    world.areas_mut().continent_mut(continent).unwrap().rec.lists_mut().add_id(EeAStarContinentList::Forests, 2);
    manager.tables_mut().tables[Table::Forests as usize].push(Some(other));
    let points = [(0, 0), (0, 1), (0, 2), (0, 3), (1, 0)].map(|(x, y)| TilePoint { x, y });
    crate::astar::cm_host::area_create_in(&mut world, other, &points);
    assert!(!restore_forests(
        &mut world,
        Some(&manager),
        &[(17, vec![(1, 1), (1, 3), (3, 1), (3, 3), (0, 0)])],
        ForestLayout::Saved
    ));
}

#[test]
fn saved_deadline_controls_standalone_regrowth_and_tile_removal() {
    use crate::astar::{cm_io, cm_passes, cm_queries, cm_world::Regrowth, continent_grid::TilePoint, pm};
    let (mut world, manager, forest) = forest_fixture();
    let rows = [(77, FOREST_TILES.to_vec()), (88, FOREST_TILES.to_vec())];
    assert!(restore_forests(&mut world, Some(&manager), &rows, ForestLayout::Saved));
    let mut map = Box::new(crate::world::Map::new(1.));
    map.rts.size = 4;
    map.reserve_tiles(1);
    map.reset_grid(16);
    let (slot, _) = map.take_next_tile(0.).unwrap();
    map.set_grid_slot(2, 2, Some(slot));
    map.tile_mut(2, 2).unwrap().set_ai_value(20);
    world.install_map(map);
    let _snapshot = pm::install_standalone(&mut world, manager);
    world.set_standalone_rate(20, 1.);
    let mut tree = Box::new(crate::world::Unit::new(false));
    tree.rts.tile_xy = Some([2, 2]);
    let (id, tree) = world.units_mut().insert(tree, false);
    world.restore_gameplay_seed(1);
    assert_eq!(cm_queries::forest_at_in(&world, TilePoint { x: 2, y: 2 }), Some(forest));
    for time in [87, 88] {
        world.install_legacy_physics(crate::units::physics_save::EeUnitsPhysicsSaved {
            game_time: time,
            ..world.saved_physics()
        });
        assert_eq!(Regrowth::begin(&mut world, Some(tree), None).is_some(), time == 88);
        assert_eq!(world.gameplay_seed() == 1, time == 87);
    }
    cm_passes::remove_player_forest_tile(&mut world, Some(tree));
    assert_eq!(cm_queries::forest_at_in(&world, TilePoint { x: 2, y: 2 }), None);
    assert_eq!(cm_io::area_tile_count_in(&world, forest), 4);
    assert_eq!(crate::astar::cm_host::ai_value(&world, 2, 2), 10);
    assert_eq!(world.units().holders(id), Some(1));
}

/// A scenario trigger's population bonus and gatherer limit, and the instant building cheat, went back to the
/// civilization's values when a game was loaded.
#[test]
fn a_players_changed_rules_return_after_the_loads_own_passes() {
    use crate::{ids::PlayerId, world::Player};
    let mut w = crate::World::new();
    for (slot, rules) in [(1, (12, 9, true)), (3, (-4, 2, false))] {
        let mut player = Box::new(Player::new());
        (player.fields.share_bonus, player.fields.mining_limit, player.fields.instant_build) = rules;
        w.set_player(PlayerId::from_index(slot).unwrap(), player);
    }
    let rules = |w: &crate::World, slot| {
        let f = &w.player(PlayerId::from_index(slot).unwrap()).unwrap().fields;
        (f.share_bonus, f.mining_limit, f.instant_build)
    };
    // An epoch under research is locked, and a technology of the next epoch still lacks the epoch.
    let store = w.tech_mut();
    let tree = store.new_tree();
    let epoch = store.prepare_epoch(tree, 0);
    let node = store.prepare_node(epoch);
    store.node_data_mut(node).unwrap().fields.id = TechnologyId::new(1000);
    store.index_database_node(epoch, 0, node);
    w.player_mut(PlayerId::from_index(3).unwrap()).unwrap().objects.technologies = Some(tree);
    let set = |w: &mut crate::World, states: [(bool, bool, u8); 2]| {
        for (id, state) in [epoch, node].into_iter().zip(states) {
            let f = w.tech_mut().fields_mut(id);
            (f.is_allowed, f.is_available, f.prerequisite_flags) = state;
        }
    };
    let techs = |w: &crate::World| {
        [epoch, node].map(|id| {
            let f = w.tech().fields(id);
            (f.is_allowed, f.is_available, f.prerequisite_flags)
        })
    };
    let (played, loaded) = ([(false, true, 0), (true, false, 30)], [(true, true, 0), (true, true, 31)]);
    set(&mut w, played);
    for (feature, kept) in [(SaveFeature::GhostScale, false), (SaveFeature::PlayerRules, true)] {
        let mut file = sample();
        file.version = feature.introduced();
        save_live(&mut file, &mut w);
        assert_eq!(load_live(&mut file, &mut w), Ok(()));
        assert!(file.file.is_empty());
        for slot in [1, 3] {
            let f = &mut w.player_mut(PlayerId::from_index(slot).unwrap()).unwrap().fields;
            (f.share_bonus, f.mining_limit, f.instant_build) = (7, 6, false);
        }
        set(&mut w, loaded);
        for pending in file.after.drain(..).filter(|p| matches!(p, Pending::PlayerRules(_))) {
            assert!(pending.apply(&mut w).is_none());
        }
        let expected = if kept { [(12, 9, true), (-4, 2, false)] } else { [(7, 6, false); 2] };
        assert_eq!([rules(&w, 1), rules(&w, 3)], expected);
        assert_eq!(techs(&w), if kept { played } else { loaded });
        set(&mut w, played);
        // the next round saves the triggers' values again
        for (slot, value) in [(1, (12, 9, true)), (3, (-4, 2, false))] {
            let f = &mut w.player_mut(PlayerId::from_index(slot).unwrap()).unwrap().fields;
            (f.share_bonus, f.mining_limit, f.instant_build) = value;
        }
    }
}

/// Seed 804, 8,232,398 ms. The Composite Bow had two attack improvements when the player reached the Dark Age.
/// Replaying its levels on load rounded one hit against a Longbow down to 14 instead of 15.
#[test]
fn improved_stats_preserve_damage_rounding_after_the_load_replays_the_levels() {
    use crate::combat::{damage, EeCombatDamageIn};
    use crate::game_ids::EEDamageForm;
    use crate::ids::{ClassId, PlayerId};
    use crate::world::{Player, UnitClass, UnitClassUpgrade};
    let id = ClassId::new(15);
    let seat = PlayerId::from_index(2).unwrap();
    let build = |played: bool| {
        let mut w = crate::World::new();
        let mut class = UnitClass::new();
        class.fields.max_velocity = 0.5;
        class.fields.acceleration = 2.;
        w.unit_classes_mut().insert(id, class);
        let mut upgrade = UnitClassUpgrade::new(Some(id));
        upgrade.levels[1] = 3;
        upgrade.levels[2] = 2;
        upgrade.fields.attack = if played { 19.500002 } else { 19.5 };
        if played {
            upgrade.fields.armor = [0., 3., 7., 0., 0., 0.];
            upgrade.fields.max_velocity = 0.75;
            upgrade.fields.range = 6.;
            upgrade.fields.line_of_sight = 9.;
        } else {
            // The same class gets another handle in the receiving world.
            w.register_upgrade(UnitClassUpgrade::new(None));
        }
        let key = w.register_upgrade(upgrade);
        let mut player = Box::new(Player::new());
        player.objects.upgrades = vec![None; id.index() + 1];
        player.objects.upgrades[id.index()] = Some(key);
        w.set_player(seat, player);
        (w, key)
    };
    let hit = |attack| {
        damage(&EeCombatDamageIn {
            form: EEDamageForm::kDamageDirect,
            attack,
            attack_factor: 1.,
            weapon_factor: 1.,
            armor: 5.,
            elevation: 1.,
            ..Default::default()
        })
        .amount
    };
    let (mut played, original) = build(true);
    let stats = played.upgrade(original).unwrap().fields;
    assert_eq!(hit(stats.attack), 15);
    for (feature, kept) in [(SaveFeature::SharedFormations, false), (SaveFeature::ImprovedStats, true)] {
        let mut file = sample();
        file.version = feature.introduced();
        save_live(&mut file, &mut played);
        let (mut loaded, key) = build(false);
        assert_ne!(original, key);
        assert_eq!(load_live(&mut file, &mut loaded), Ok(()));
        assert!(file.file.is_empty());
        assert_eq!(hit(loaded.upgrade(key).unwrap().fields.attack), 14);
        for pending in file.after.drain(..).filter(|p| matches!(p, Pending::PlayerRules(_))) {
            assert!(pending.apply(&mut loaded).is_none());
        }
        let f = &loaded.upgrade(key).unwrap().fields;
        assert_eq!(hit(f.attack), if kept { 15 } else { 14 });
        if kept {
            assert_eq!(f.attack.to_bits(), stats.attack.to_bits());
            assert_eq!(f.armor, stats.armor);
            assert_eq!((f.range, f.line_of_sight), (6., 9.));
            assert_eq!((f.max_velocity, f.acceleration), (0.75, 3.));
        }
    }
}

#[test]
fn technology_speed_without_bought_levels_survives_research_replay() {
    use crate::ids::{ClassId, PlayerId};
    use crate::units::stats::set_max_velocity;
    use crate::world::{Player, UnitClass, UnitClassUpgrade};

    let id = ClassId::new(32);
    let seat = PlayerId::from_index(2).unwrap();
    let build = |speed| {
        let mut w = crate::World::new();
        let mut class = UnitClass::new();
        class.fields.max_velocity = 0.5;
        class.fields.acceleration = 1.2;
        class.fields.angular_acceleration = 0.7;
        class.fields.max_angular_velocity = 1.;
        class.fields.turret_max_angular_velocity = 1.;
        let mut upgrade = UnitClassUpgrade::new(Some(id));
        upgrade.levels.fill(1);
        set_max_velocity(&mut upgrade.fields, &class.fields, speed);
        w.unit_classes_mut().insert(id, class);
        let key = w.register_upgrade(upgrade);
        let mut player = Box::new(Player::new());
        player.objects.upgrades = vec![None; id.index() + 1];
        player.objects.upgrades[id.index()] = Some(key);
        w.set_player(seat, player);
        (w, key)
    };
    let (plain, key) = build(0.5);
    assert!(ImprovedStats::capture(&plain, plain.upgrade(key).unwrap()).is_none());

    // Both citizen classes in seed 1846 acquired these adjacent speeds in different orders.
    let (mut played, key) = build(0.65000004);
    let original = played.upgrade(key).unwrap().fields;
    let mut file = sample();
    file.version = SaveFeature::ImprovedStats.introduced();
    save_live(&mut file, &mut played);
    let (mut loaded, key) = build(0.65);
    assert_eq!(load_live(&mut file, &mut loaded), Ok(()));
    assert!(file.file.is_empty());
    assert_ne!(loaded.upgrade(key).unwrap().fields.acceleration, original.acceleration);
    for pending in file.after.drain(..).filter(|p| matches!(p, Pending::PlayerRules(_))) {
        assert!(pending.apply(&mut loaded).is_none());
    }
    let f = &loaded.upgrade(key).unwrap().fields;
    assert_eq!(f.max_velocity.to_bits(), original.max_velocity.to_bits());
    assert_eq!(f.acceleration.to_bits(), original.acceleration.to_bits());
    assert_eq!(f.angular_acceleration.to_bits(), original.angular_acceleration.to_bits());
    assert_eq!(f.inverse_max_velocity.to_bits(), original.inverse_max_velocity.to_bits());
}

#[test]
fn improved_stats_reject_unknown_class_numbers_nonfinite_values_and_short_records() {
    let valid = [15, 0, 19.500002f32.to_bits(), 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    let read = |words: &[u32]| {
        let mut file = sample();
        file.file.extend(words.iter().copied().map(i64::from));
        ImprovedStats::load(&mut file)
    };
    assert!(read(&valid).is_ok());
    for n in 0..valid.len() {
        assert!(read(&valid[..n]).is_err());
    }
    for (offset, value) in [(0, 65536), (2, f32::NAN.to_bits()), (12, f32::INFINITY.to_bits())] {
        let mut bad = valid;
        bad[offset] = value;
        assert!(read(&bad).is_err());
    }
}

/// The groups of a player's orders share the selection's formation, so an order turns it for the paths of the others.
/// A load gave each group a copy.
#[test]
fn groups_that_shared_a_formation_share_it_after_a_load() {
    use crate::formations::units::{formation_fields_in, formation_fields_mut_in, replace_group_in, FormationSource};
    use crate::formations::FormationKind;
    use crate::units::group_obj::EeUnitsPlayerGroups;
    use crate::{ids::PlayerId, world::group::GroupKind, world::Group, world::Player};
    let seat = PlayerId::from_index(2).unwrap();
    // The selection, a hot-key group, two running groups and a pending one. The load gives each its own formation.
    let build = || {
        let mut w = crate::World::new();
        let mut player = Box::new(Player::new());
        let ids: [_; 5] = std::array::from_fn(|i| {
            let kind = [GroupKind::Selected, GroupKind::Saved, GroupKind::Active][i.min(2)];
            let id = w.groups_mut().alloc(Group { kind, ..Default::default() });
            replace_group_in(&mut w, id, FormationSource::New(FormationKind::StaggeredLine));
            id
        });
        player.objects.active_group = Some(ids[0]);
        player.objects.groups[4] = Some(ids[1]);
        player.group_lists =
            Some(EeUnitsPlayerGroups { running: vec![ids[2], ids[3]], pending: vec![ids[4]], ..Default::default() });
        w.set_player(seat, player);
        (w, ids)
    };
    let formation = |w: &crate::World, id| w.groups().get(id).unwrap().formation;
    for (feature, kept) in [(SaveFeature::PlayerRules, false), (SaveFeature::SharedFormations, true)] {
        let (mut played, ids) = build();
        let shared = formation(&played, ids[0]);
        for id in [ids[2], ids[4]] {
            replace_group_in(&mut played, id, FormationSource::Shared(shared));
        }
        let fields = formation_fields_mut_in(&mut played, shared);
        (fields.center, fields.heading, fields.min_radius) = ([77.5, 37.5, 0.25], 1.5, 2.);
        fields.orientation[0][1] = -0.5;
        let fields = *fields;
        let mut file = sample();
        file.version = feature.introduced();
        save_live(&mut file, &mut played);
        let (mut loaded, ids) = build();
        assert_eq!(load_live(&mut file, &mut loaded), Ok(()));
        assert!(file.file.is_empty());
        for pending in file.after.drain(..).filter(|p| matches!(p, Pending::SharedFormations(_))) {
            assert!(pending.apply(&mut loaded).is_none());
        }
        let shared = formation(&loaded, ids[0]);
        assert_eq!([ids[2], ids[4]].map(|id| formation(&loaded, id) == shared), [kept; 2]);
        assert!([ids[1], ids[3]].iter().all(|&id| formation(&loaded, id) != shared));
        assert_eq!(*formation_fields_in(&loaded, shared) == fields, kept);
        // The groups hold the only references.
        assert_eq!(loaded.formations.snapshot(shared.unwrap()).unwrap().1, if kept { 3 } else { 1 });
    }
}
