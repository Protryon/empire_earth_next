//! order_log.rs: the lines from records and worlds made up here.

use super::*;
use crate::ids::ClassId;
use crate::ids::TechnologyId;
use crate::ids::UnitHandle;
use crate::netmsg::records::EE_NETMSG_RECORD_BYTES;

fn player(id: u8) -> PlayerId {
    PlayerId::new(id).unwrap()
}

/// a record by member index
struct Fake(Vec<(u32, Vec<u8>)>);

impl OrderRecord for Fake {
    fn bytes(&self, index: u32, size: usize) -> Option<&[u8]> {
        self.0.iter().find(|(i, b)| *i == index && b.len() == size).map(|(_, b)| b.as_slice())
    }
}

fn i(index: u32, v: i32) -> (u32, Vec<u8>) {
    (index, v.to_le_bytes().to_vec())
}
fn f(index: u32, v: f32) -> (u32, Vec<u8>) {
    (index, v.to_le_bytes().to_vec())
}
fn b(index: u32, v: bool) -> (u32, Vec<u8>) {
    (index, vec![u8::from(v)])
}
fn pt(index: u32, x: f32, y: f32) -> (u32, Vec<u8>) {
    let mut v = x.to_le_bytes().to_vec();
    v.extend_from_slice(&y.to_le_bytes());
    (index, v)
}

fn member(class: u16, id: u32) -> GroupUnit {
    GroupUnit { class: ClassId::new(class), id: SavedUnitId::new(id) }
}

#[derive(Default)]
struct World {
    group: Vec<Option<GroupUnit>>,
    makes: Option<ClassId>,
}

impl OrderWorld for World {
    fn class_name(&self, class: Option<ClassId>) -> String {
        format!("c{}", ClassId::to_record(class))
    }
    fn tech_name(&self, tech: TechnologyId) -> String {
        format!("t{}", tech.raw())
    }
    fn target(&self, id: SavedUnitId) -> Option<Target> {
        assert!(id.raw() > 0 && id.raw() <= i32::MAX as u32);
        (id == SavedUnitId::new(7)).then_some(Target {
            class: ClassId::new(12),
            owner: Some(player(2)),
            tile: (30, 40),
        })
    }
    fn trained_unit_name(&self, _tech: TechnologyId) -> Option<String> {
        self.makes.map(|class| self.class_name(Some(class)))
    }
    fn group_units(&self) -> Vec<Option<GroupUnit>> {
        self.group.clone()
    }
}

#[test]
fn a_move_names_its_group_and_point() {
    let w = World { group: vec![Some(member(5, 100)), None, Some(member(3, 101)), Some(member(5, 102))], makes: None };
    let m = Fake(vec![f(2, 12.9), f(3, -3.5), b(4, true), b(6, false)]);
    let line = order_line(Kind::PathTo, &m, &w, 5000, player(1)).unwrap();
    assert_eq!(line, "EE-GAME 5000 p1 order verb=move units=4 classes=c3:1,c5:2 ids=100,101,102 at=12,-3 forced=1\n");
}

#[test]
fn an_attack_on_a_known_and_an_unknown_target() {
    let w = World::default();
    let line = order_line(Kind::AttackUnit, &Fake(vec![i(1, 7), b(2, true), b(3, true)]), &w, 1, player(3)).unwrap();
    assert_eq!(line, "EE-GAME 1 p3 order verb=convert units=0 classes=- ids=- target=7:c12:p2@30,40 queued=1\n");
    for id in [0, -1, i32::MIN, i32::MAX] {
        let line = order_line(Kind::RepairUnit, &Fake(vec![i(1, id)]), &w, 1, player(3)).unwrap();
        assert!(line.ends_with(&format!(" target={id}:-\n")), "{line}");
    }
}

#[test]
fn shifted_build_repair_and_granary_orders_show_the_queue_in_the_log() {
    let w = World::default();
    for (kind, verb) in [(Kind::SmartFarmers, "farm"), (Kind::RepairUnit, "repair")] {
        let line = order_line(kind, &Fake(vec![i(1, 7), b(2, true)]), &w, 1, player(1)).unwrap();
        assert!(line.contains(&format!("verb={verb} ")), "{line}");
        assert!(line.ends_with(" target=7:c12:p2@30,40 queued=1\n"), "{line}");
    }
    let build = Fake(vec![pt(1, 20.0, 12.0), i(2, 9), b(3, true)]);
    let line = order_line(Kind::BuildUnit, &build, &w, 1, player(1)).unwrap();
    assert!(line.ends_with(" at=20,12 queued=1\n"), "{line}");
}

#[test]
fn multi_building_training_names_the_selection_and_keeps_the_target() {
    let mut w = World {
        group: vec![Some(member(12, 7)), Some(member(3, 11)), Some(member(3, 12))],
        makes: Some(ClassId::new(44)),
    };
    let m = Fake(vec![i(1, 7), i(2, 600), b(3, true)]);
    let line = order_line(Kind::ResearchTechnology, &m, &w, 2, player(1)).unwrap();
    assert_eq!(
        line,
        "EE-GAME 2 p1 order verb=train units=3 classes=c12:1,c3:2 ids=7,11,12 target=7:c12:p2@30,40 class=c44 times=5\n"
    );
    w.makes = None;
    let line = order_line(Kind::ResearchTechnology, &m, &w, 2, player(1)).unwrap();
    assert_eq!(line, "EE-GAME 2 p1 order verb=research target=7:c12:p2@30,40 tech=t600 times=5\n");
}

#[test]
fn research_of_a_unit_is_training_and_not_the_group() {
    let mut w = World { group: vec![Some(member(1, 9))], makes: Some(ClassId::new(44)) };
    let m = Fake(vec![i(1, 7), i(2, 600), b(3, true)]);
    let line = order_line(Kind::ResearchTechnology, &m, &w, 2, player(1)).unwrap();
    assert_eq!(line, "EE-GAME 2 p1 order verb=train target=7:c12:p2@30,40 class=c44 times=5\n");
    w.makes = None;
    let line =
        order_line(Kind::BuildWall, &Fake(vec![pt(1, 1.0, 2.0), pt(2, 3.0, 4.0), i(3, 9)]), &w, 2, player(1)).unwrap();
    assert_eq!(line, "EE-GAME 2 p1 order verb=wall units=1 classes=c1:1 ids=9 tech=t9 at=1,2 at=3,4\n");
}

#[test]
fn improvement_orders_name_the_stat_and_preserve_the_wire_index() {
    let w = World::default();
    for (kind, name) in [(11, "range"), (9, "hit_points"), (13, "unknown")] {
        let m = Fake(vec![i(1, 7), i(2, kind)]);
        let line = order_line(Kind::ImproveUnit, &m, &w, 5000, player(2)).unwrap();
        assert_eq!(
            line,
            format!("EE-GAME 5000 p2 order verb=improve target=7:c12:p2@30,40 improvement={kind} stat={name}\n")
        );
    }
}

#[test]
fn other_messages_are_not_logged() {
    assert!(order_line(Kind::Chat, &Fake(vec![]), &World::default(), 0, player(1)).is_none());
}

#[test]
fn ids_stop_after_24() {
    let w = World { group: (0..26).map(|k| Some(member(1, k))).collect(), makes: None };
    let s = units(&w);
    assert!(s.starts_with(" units=26 classes=c1:26 ids=0,1,"), "{s}");
    assert!(s.ends_with(",22,23,..."), "{s}");
}

#[test]
fn a_selection_is_logged_when_it_changes() {
    let mut last = Vec::new();
    let mut w = World { group: vec![Some(member(2, 5))], makes: None };
    assert_eq!(
        select_line(&mut last, player(1), &units(&w), 9).unwrap(),
        "EE-GAME 9 p1 select units=1 classes=c2:1 ids=5\n"
    );
    assert!(select_line(&mut last, player(1), &units(&w), 10).is_none());
    w.group.clear();
    assert!(select_line(&mut last, player(1), &units(&w), 11).is_some());
}

#[test]
fn a_selection_is_remembered_per_player_up_to_the_last_slot() {
    let mut last = Vec::new();
    assert!(select_line(&mut last, player(16), "", 1).is_none());
    let units = " units=0";
    assert!(select_line(&mut last, player(1), units, 1).is_some());
    assert_eq!(select_line(&mut last, player(16), units, u32::MAX).unwrap(), "EE-GAME 4294967295 p16 select units=0\n");
    assert!(select_line(&mut last, player(1), units, 3).is_none());
    assert!(PlayerId::new(64).is_none());
}

#[test]
fn the_wire_reads_by_the_record_layout() {
    // a PathTo record's members as the codec lays them out
    let kind = Kind::PathTo;
    let mut rec = [0u8; EE_NETMSG_RECORD_BYTES];
    let x = record_member(kind, 2).unwrap();
    assert_eq!(x.size, 4);
    rec[x.offset..x.offset + 4].copy_from_slice(&7.5f32.to_le_bytes());
    let w = Wire { kind, record: &rec };
    assert_eq!(w.f32(2), 7.5);
    assert!(w.bytes(2, 1).is_none());
}

#[test]
fn a_borrowed_log_resolves_saved_targets_and_keeps_empty_group_slots() {
    let mut world = crate::World::new();
    let class_id = crate::ids::ClassId::new(1);
    let mut class = crate::world::UnitClass::new();
    class.fields.unit_type = ClassId::new(44);
    world.unit_classes_mut().insert(class_id, class);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    unit.unit.unit_class = Some(class_id);
    unit.rts.unit_id = 74;
    unit.rts.tile_xy = Some([5, 8]);
    let (key, handle) = world.units_mut().insert(unit, false);
    world.units_mut().register_saved_id(crate::ids::SavedUnitId::new(91), key);
    let group = world
        .groups_mut()
        .alloc(crate::world::Group { units: vec![handle, UnitHandle::fixture(999)], ..Default::default() });
    let mut player = crate::world::Player::new();
    player.objects.active_group = Some(group);
    let game = Game { world: &world, player: PlayerView::from_player(&player) };
    assert_eq!(game.group_units(), vec![Some(member(44, 74)), None]);
    assert_eq!(game.target(SavedUnitId::new(91)), Some(Target { class: ClassId::new(44), owner: None, tile: (5, 8) }));
    world.groups_mut().remove(group);
    assert!(Game { world: &world, player: PlayerView::from_player(&player) }.group_units().is_empty());
}

#[test]
fn the_physics_log_keeps_selection_and_order_framing_separate() {
    use crate::units::player_kind::EeUnitsPlayerKindTag::{Computer, Human};

    let mut world = crate::World::new();
    let mut human = crate::world::Player::new();
    human.rts.player_id = player(16);
    human.kind.kind = Human;
    let kind = MessageKind::Game(Kind::GoFanatic);
    let render = |world: &mut crate::World, person: &crate::world::Player, framing| {
        order_log(world, PlayerView::from_player(person), kind, &[], 27, framing).and_then(|entry| entry.finish(world))
    };
    assert_eq!(
        render(&mut world, &human, Framing::Selection).unwrap(),
        "EE-GAME 27 p16 select units=0 classes=- ids=-\n"
    );
    for framing in [Framing::Command, Framing::Raw] {
        assert_eq!(
            render(&mut world, &human, framing).unwrap(),
            "EE-GAME 27 p16 order verb=fanatic units=0 classes=- ids=-\n"
        );
    }
    assert!(render(&mut world, &human, Framing::Selection).is_none());
    human.kind.kind = Computer;
    assert!(render(&mut world, &human, Framing::Command).is_none());
}

#[test]
fn missing_members_keep_their_place_in_the_id_limit() {
    let mut group = vec![None; 23];
    group.extend([Some(member(3, u32::MAX)), Some(member(5, 7))]);
    let w = World { group, makes: None };
    assert_eq!(units(&w), " units=25 classes=c3:1,c5:1 ids=4294967295,...");
}
