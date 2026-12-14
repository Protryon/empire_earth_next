use super::*;
use crate::units::save_prim::Primitive;
use std::collections::{BTreeMap, VecDeque};

/// Reference counts by unit, the calls in order, the world's units by id (id = unit / 0x10).
#[derive(Default)]
struct Units {
    counts: BTreeMap<u64, i64>,
    calls: Vec<RefChange>,
    world: Vec<u64>,
}

impl ListReferences for Units {
    fn change(&mut self, change: RefChange) {
        self.calls.push(change);
        match change {
            RefChange::Retain(ListReference::Unit(value)) => *self.counts.entry(value).or_default() += 1,
            RefChange::Release(ListReference::Unit(value)) => *self.counts.entry(value).or_default() -= 1,
            _ => {}
        }
    }
}
impl UnitLookup for Units {
    fn unit_id(&mut self, value: u64) -> u32 {
        (value / 0x10) as u32
    }
    fn unit_by_id(&mut self, id: u32) -> u64 {
        self.world.iter().copied().find(|&u| u / 0x10 == u64::from(id)).unwrap_or(0)
    }
}

#[test]
fn replacing_a_patrol_releases_before_retaining_outside_the_list_borrow() {
    let mut lists = EeUnitsPlayerLists::default();
    let mut changes = Vec::new();
    lists.add(&mut changes, EE_UNITS_LISTS_PATROLS, 7);
    lists.apply(&mut changes, EE_UNITS_LISTS_PATROLS, ListOp::Replace(7, 9));
    assert_eq!(
        changes,
        [
            RefChange::Retain(ListReference::Patrol(7)),
            RefChange::Release(ListReference::Patrol(7)),
            RefChange::Retain(ListReference::Patrol(9))
        ]
    );
}

#[derive(Default)]
struct File {
    words: VecDeque<i64>,
    fail_read: Option<usize>,
    reads: usize,
}

impl SaveIo for File {
    fn transfer(&mut self, field: Primitive<'_>) -> i32 {
        use Primitive::*;
        match field {
            WriteU32(_) | WriteI32(_) => {
                self.words.push_back(match field {
                    WriteU32(v) => i64::from(v),
                    WriteI32(v) => i64::from(v),
                    _ => unreachable!(),
                });
            }
            ReadU32(_) | ReadI32(_) => {
                self.reads += 1;
                if self.fail_read == Some(self.reads) {
                    return 3;
                }
                let Some(v) = self.words.pop_front() else { return 2 };
                match field {
                    ReadU32(out) => *out = v as u32,
                    ReadI32(out) => *out = v as i32,
                    _ => unreachable!(),
                }
            }
            _ => panic!("unexpected field {field:?}"),
        }
        0
    }
}
#[test]
fn the_unit_lists_add_once_with_a_reference_and_release_from_the_last() {
    let mut h = Units::default();
    let mut l = EeUnitsPlayerLists::default();
    assert!(l.add(&mut h, EE_UNITS_LISTS_STRANDED, 0x100));
    assert!(!l.add(&mut h, EE_UNITS_LISTS_STRANDED, 0x100));
    assert!(l.add(&mut h, EE_UNITS_LISTS_REPATROL, 0x200));
    assert!(l.add(&mut h, EE_UNITS_LISTS_REPATROL, 0x300));
    assert_eq!(h.counts[&0x100], 1);
    l.clear(&mut h, EE_UNITS_LISTS_REPATROL, true);
    assert!(l.lists[EE_UNITS_LISTS_REPATROL as usize].is_empty());
    assert_eq!(
        &h.calls[h.calls.len() - 2..],
        &[RefChange::Release(ListReference::Unit(0x300)), RefChange::Release(ListReference::Unit(0x200))]
    );
    // the stranded list cleared without its references (KillStrandedUnits dereferences them itself)
    l.clear(&mut h, EE_UNITS_LISTS_STRANDED, false);
    assert_eq!(h.counts[&0x100], 1);
}

#[test]
fn the_id_and_media_lists_push_find_and_remove() {
    let mut h = Units::default();
    let mut l = EeUnitsPlayerLists::default();
    assert!(l.add(&mut h, EE_UNITS_LISTS_LOADED_IDS, 7));
    assert!(l.add(&mut h, EE_UNITS_LISTS_LOADED_IDS, 7));
    assert_eq!(l.lists[EE_UNITS_LISTS_LOADED_IDS as usize], vec![7, 7]);
    assert!(l.has(EE_UNITS_LISTS_LOADED_IDS, 7) && !l.has(EE_UNITS_LISTS_LOADED_IDS, 8));
    assert!(!l.add(&mut h, EE_UNITS_LISTS_MEDIA, 0));
    assert!(l.add(&mut h, EE_UNITS_LISTS_MEDIA, 0x50));
    assert!(l.add(&mut h, EE_UNITS_LISTS_MEDIA, 0x60));
    assert!(l.remove(EE_UNITS_LISTS_MEDIA, 0x50));
    assert!(!l.remove(EE_UNITS_LISTS_MEDIA, 0x50));
    assert_eq!(l.lists[EE_UNITS_LISTS_MEDIA as usize], vec![0x60]);
    assert!(!l.add(&mut h, 99, 1));
    assert!(h.calls.is_empty());
}

#[test]
fn the_off_map_records_find_the_last_remove_and_repair() {
    let mut h = Units::default();
    let mut l = EeUnitsPlayerLists::default();
    l.off_map_add(&mut h, 0, 1, 2, 3);
    assert!(l.off_map.is_empty());
    l.off_map_add(&mut h, 0x110, 4, 5, 600);
    l.off_map_add(&mut h, 0x120, 6, 7, 700);
    l.off_map_add(&mut h, 0x110, 8, 9, 800);
    assert_eq!(h.counts[&0x110], 2);
    let r = l.off_map_find(0x110).unwrap();
    assert_eq!((r.mLocation, r.mTime), ([8, 9], 800));
    r.mReason = 5;
    assert!(l.off_map_find(0).is_none() && l.off_map_find(0x130).is_none());
    l.off_map_remove(&mut h, 0x110);
    assert_eq!(h.counts[&0x110], 1);
    assert_eq!(l.off_map.len(), 2);
    assert_eq!(l.off_map_find(0x110).unwrap().mTime, 600);
    // the repair: the ids back to units, the gone one dropped
    for r in l.off_map.iter_mut() {
        r.mUnit = RtsUnitHandle::from_raw((r.mUnit.raw() as u64 / 0x10) as usize);
    }
    h.world = vec![0x120];
    l.off_map_repair(&mut h);
    assert_eq!(l.off_map.len(), 1);
    assert_eq!(l.off_map[0].mUnit.raw() as u64, 0x120);
    assert_eq!(h.counts[&0x120], 2);
    l.off_map_clear(&mut h);
    assert!(l.off_map.is_empty());
    assert_eq!(h.counts[&0x120], 1);
}

#[test]
fn an_off_map_record_saves_and_loads_its_words() {
    let mut h = Units::default();
    let r = EeUnitsOffMapInfo { mLocation: [12, -3], mUnit: RtsUnitHandle::from_raw(0x450), mTime: 99, mReason: 4 };
    let mut f = File::default();
    assert_eq!(off_map_save(&r, &mut h, &mut f), 0);
    assert_eq!(f.words, [0x45, 12, -3, 99, 4]);
    let none = EeUnitsOffMapInfo::default();
    let mut g = File::default();
    off_map_save(&none, &mut h, &mut g);
    assert_eq!(g.words[0], u32::MAX as i64);
    let mut back = EeUnitsOffMapInfo::default();
    assert_eq!(off_map_load(&mut back, &mut f), 0);
    assert_eq!((back.mUnit.raw() as u64, back.mLocation, back.mTime, back.mReason), (0x45, [12, -3], 99, 4));
    // a failed read: the id kept, the error returned, the rest untouched
    let mut bad = File { words: [7, 1, 2, 3, 4].into(), fail_read: Some(2), reads: 0 };
    let mut part = EeUnitsOffMapInfo::default();
    assert_eq!(off_map_load(&mut part, &mut bad), 3);
    assert_eq!((part.mUnit.raw() as u64, part.mLocation), (7, [0, 0]));
}

#[test]
fn scenario_towns_require_a_live_player_list_entry_and_town() {
    use crate::world::game_hooks::with_world_mut;
    let vertex = crate::astar::hull::EeHullPoint::new(27, -4);
    let (player, town) = with_world_mut(|world| {
        let mut p = Box::new(crate::world::Player::new());
        let town = world.towns_mut().alloc_town(p.as_handle()).1;
        let record = world.towns_mut().get_mut(town).unwrap();
        record.area.area.hull_center.x = 19;
        record.area.area.hull.push(vertex);
        record.town.mTownID = 16;
        p.lists = Some(Box::default());
        p.lists.as_mut().unwrap().lists[EE_UNITS_LISTS_TOWNS as usize].extend([0, town]);
        let view = crate::world::PlayerView::from_player(&p);
        assert_eq!(view.list(EE_UNITS_LISTS_TOWNS), &[0, town]);
        (world.register_unplaced_player(p), town)
    });
    let center_x = |index| with_player_town(player, index, |area| area.hull_center.x);
    assert_eq!(center_x(0), None);
    assert_eq!(center_x(1), Some(19));
    assert_eq!(center_x(2), None);
    let snapshot = player_town_snapshots(player);
    assert_eq!(snapshot.len(), 1);
    assert_eq!(snapshot[0].0.mTownID, 16);
    with_world_mut(|world| {
        world.towns_mut().remove_town(town).unwrap();
    });
    assert_eq!(center_x(1), None);
    assert!(player_town_snapshots(player).is_empty());
    assert_eq!(snapshot[0].1, [vertex]);
    with_world_mut(|world| {
        world.take_player_by_addr(player as usize).unwrap();
    });
    assert_eq!(center_x(1), None);
    assert_eq!(active_group(player).raw(), 0);
}
