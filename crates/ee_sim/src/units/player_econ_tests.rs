use super::*;
use crate::game_ids::EEImprovementKind::*;
use crate::game_ids::ResourceType;
use crate::ids::TechNodeId;
use crate::ids::TechnologyId;
use crate::units::player_save::EeUnitsPlayerSaved;
use crate::world::player_fields::EeUnitsPlayerFields;

/// A player whose every node costs 10 of each resource.
#[derive(Default)]
struct Host {
    calls: Vec<&'static str>,
}

impl PlayerHost for Host {
    fn class(&mut self, _: ClassId) -> Option<crate::units::player::Class> {
        None
    }
    fn node(&mut self, tech: TechnologyId) -> Option<TechNodeId> {
        self.calls.push("node");
        TechNodeId::tagged((i64::from(tech.raw()) + 1000) as u64)
    }
    fn cost(&mut self, _: Option<TechNodeId>, _: ResourceType, _: Option<ClassId>) -> i32 {
        self.calls.push("cost");
        10
    }
    fn scale_cost(&mut self, cost: i32) -> i32 {
        self.calls.push("scale");
        cost
    }
    fn available(&mut self, _: Option<TechNodeId>) -> bool {
        self.calls.push("available");
        false
    }
    fn civ_power(&mut self, _: crate::ids::CivPower) -> bool {
        self.calls.push("power");
        false
    }
    fn node_info(&mut self, _: Option<TechNodeId>) -> crate::units::player::Node {
        self.calls.push("info");
        Default::default()
    }
    fn take(&mut self, _: ResourceType, _: i32) {
        self.calls.push("take");
    }
    fn add(&mut self, _: ResourceType, _: i32) {
        self.calls.push("add");
    }
}

#[derive(Default)]
struct Econ {
    on: bool,
    session: EconCapture,
    records: Vec<Vec<i32>>,
}

impl EconHost for Econ {
    fn enter_decision(&mut self, _: &crate::World) -> bool {
        self.session.enter()
    }
    fn leave_decision(&mut self, _: &crate::World) {
        self.session.leave();
    }
    fn capturing(&mut self, _: &crate::World) -> bool {
        self.on && self.session.on_tick_thread()
    }
    fn commit(&mut self, record: &[i32]) {
        self.records.push(record.to_vec());
    }
    fn node_id(&mut self, node: Option<TechNodeId>) -> i32 {
        node.map_or(-1, |node| TechNodeId::tag(node) as i32 - 1000)
    }
    fn reason_text(&mut self, _: &mut ByteText, _: Option<Rejection>) -> i32 {
        12
    }
    fn player_record(&mut self, payment: Option<Option<TechNodeId>>, _sim_world: &crate::World) -> Balance {
        Balance { player: 3, caps: [1, 2, 3, 4, 5], population: 9, technology: payment.map(|node| self.node_id(node)) }
    }
}

fn with_player(f: impl FnOnce(&mut Player<Host>)) {
    let saved = std::rc::Rc::new(std::cell::RefCell::new(EeUnitsPlayerSaved {
        resource_caps: [0, 0, 100, 100, 100, 100, 100],
        ..Default::default()
    }));
    let fields = std::rc::Rc::new(std::cell::RefCell::new(EeUnitsPlayerFields {
        num_heroes: 42,
        num_heroes_in_production: 7,
        ..Default::default()
    }));
    let mut h = Host::default();
    let mut p = Player { h: &mut h, backing: crate::units::player::PlayerBacking::Test { saved, fields, stats: None } };
    f(&mut p);
}

#[test]
fn the_outermost_decision_on_the_ticks_thread_records_its_fields() {
    let sim_world = &mut crate::World::new();
    with_player(|p| {
        let mut e = Econ { on: true, ..Default::default() };
        e.session.note_tick();
        assert!((Economy { p, e: &mut e }).can_afford(
            &crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new())),
            TechNodeId::tagged(1005),
            (Some(ClassId::new(4)), 1),
            sim_world
        ));
        assert_eq!(e.records, vec![vec![2, 3, 5, 4, 1, 1, -1, 1, 2, 3, 4, 5, 9]]);
        // the hero count asks player_units.rs
        assert_eq!(Economy { p, e: &mut e }.heroes(true, false, sim_world), 42);
        assert_eq!(e.records[1], vec![21, 3, 1, 0, 42, -1, 1, 2, 3, 4, 5, 9]);
    });
}

#[test]
fn a_nested_decision_and_an_idle_capture_record_nothing() {
    let sim_world = &mut crate::World::new();
    with_player(|p| {
        let mut e = Econ::default();
        e.session.note_tick();
        Economy { p, e: &mut e }.total_population(false, false, sim_world);
        assert!(e.records.is_empty());
        e.on = true;
        {
            let outer = Decision::new(&mut e, sim_world);
            for _ in 0..2 {
                Economy { p, e: outer.host }.total_population(false, false, sim_world);
            }
            assert!(outer.host.records.is_empty());
            outer.finish(Trace::Repair, &[], 0, sim_world);
        }
        assert_eq!(e.records.len(), 1);
        Economy { p, e: &mut e }.total_population(false, false, sim_world);
        assert_eq!(e.records.len(), 2);
    });
}

#[test]
fn another_thread_does_not_record() {
    let sim_world = &mut crate::World::new();
    with_player(|p| {
        let mut e = Econ { on: true, ..Default::default() };
        std::thread::scope(|scope| {
            scope.spawn(|| e.session.note_tick()).join().unwrap();
        });
        Economy { p, e: &mut e }.total_population(false, false, sim_world);
        assert!(e.records.is_empty());
    });
}

#[test]
fn repair_uses_the_other_units_class_price_scaled_by_the_damaged_units_health() {
    let sim_world = &mut crate::World::new();
    use crate::units::player::{refs_of, with_ref};
    let mut w = crate::World::new();
    let tech = w.tech_mut();
    let tree = tech.new_tree();
    let epoch = tech.new_node(true);
    let data = tech.new_data();
    tech.fields_mut(epoch).tree = Some(tree);
    tech.fields_mut(epoch).data = Some(data);
    tech.tree_fields_mut(tree).epochs_mut().push(epoch);
    let data = tech.data_mut(data).unwrap();
    data.fields.id = TechnologyId::new(0);
    data.fields.costs = [0, 0, 90, 0, 0, 0, 0];
    data.classes.costs.push((ClassId::new(9), [0, 0, 10, 0, 0, 0, 0]));
    let [damaged, other] = [6, 9].map(|ty| {
        let id = crate::ids::ClassId::new(ty);
        let mut class = crate::world::unit_class::UnitClass::new();
        class.fields.unit_type = ClassId::new(ty as u16);
        class.fields.technology = Some(TechnologyId::new(0));
        w.unit_classes_mut().insert(id, class);
        let mut unit = Box::new(crate::world::Unit::new(false));
        unit.unit.unit_class = Some(id);
        let mut stats = crate::world::UnitClassUpgrade::new(Some(id));
        stats.fields.max_hit_points = if ty == 6 { 200 } else { 20 };
        unit.unit.stats = Some(w.register_upgrade(stats));
        w.units_mut().insert(unit, false).1
    });
    let mut pl = Box::new(crate::world::Player::new());
    pl.objects.technologies = Some(tree);
    pl.saved.resource_caps[2] = 5;
    let player = w.register_unplaced_player(pl);
    let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(w));
    let refs = refs_of(&owner, Some(player)).unwrap();
    with_ref(&refs, |p| {
        let mut e = Econ { on: true, ..Default::default() };
        e.session.note_tick();
        assert!((Economy { p, e: &mut e }).can_repair((Some(damaged), other), 100, sim_world));
        assert!(!(Economy { p, e: &mut e }).can_repair((Some(damaged), other), 200, sim_world));
        assert_eq!(&e.records[0][..6], &[18, 3, 6, 9, 100, 1]);
        assert_eq!(&e.records[1][..6], &[18, 3, 6, 9, 200, 0]);
        // A site that fell while the builder thought about it is not one the player cannot pay for.
        assert!((Economy { p, e: &mut e }).can_repair((None, other), 0, sim_world));
        assert_eq!(&e.records[2][..6], &[18, 3, 0, 9, 0, 1]);
    });
}

#[test]
fn a_classless_payment_records_minus_one() {
    let sim_world = &mut crate::World::new();
    with_player(|p| {
        let mut e = Econ { on: true, ..Default::default() };
        e.session.note_tick();
        Economy { p, e: &mut e }.pay_improvement(None, kImprovementGunArmor, sim_world);
        assert_eq!(&e.records[0][..5], &[7, 3, -1, 3, 0]);
        assert!(p.h.calls.is_empty(), "no class: nothing paid");
    });
}

#[test]
fn the_reason_text_is_measured_for_the_three_text_decisions() {
    let sim_world = &mut crate::World::new();
    with_player(|p| {
        let mut e = Econ { on: true, ..Default::default() };
        e.session.note_tick();
        let order = ImprovementOrder { unit_type: ClassId::new(1), kind: kImprovementArrowArmor };
        Economy { p, e: &mut e }.can_improve(order, Some(&mut ByteText::new()), sim_world);
        let r = &e.records[0];
        assert_eq!(r[2..5], [1, 2, 1]);
        assert_eq!(r[6], 12);
    });
}

#[test]
fn a_decision_retains_its_recording_when_the_player_changes_worlds() {
    use std::sync::Arc;

    let mut first = crate::World::new();
    let mut second = crate::World::new();
    let slot = crate::ids::PlayerId::new(1).unwrap();
    let player = Box::new(crate::world::Player::new());
    assert!(player.recording().is_none());
    let handle = first.register_unplaced_player(player);
    let owner = first.player_by_handle(handle).unwrap().recording().unwrap().clone();
    assert!(Arc::ptr_eq(&owner, &first.shared.recording));
    first.install_player_from_handle(slot, handle);
    assert!(Arc::ptr_eq(&owner, first.player(slot).unwrap().recording().unwrap()));
    second.set_player(slot, first.take_player(slot).unwrap());
    let next = second.player(slot).unwrap().recording().unwrap();
    assert!(Arc::ptr_eq(next, &second.shared.recording));
    assert!(!Arc::ptr_eq(next, &owner));
}

#[test]
fn recordings_on_one_thread_have_independent_tick_and_decision_ownership() {
    let sim_world = &mut crate::World::new();
    with_player(|p| {
        let mut first = Econ { on: true, ..Default::default() };
        let mut second = Econ { on: true, ..Default::default() };
        first.session.note_tick();
        let scope = Decision::new(&mut first, sim_world);
        Economy { p, e: &mut second }.heroes(false, false, sim_world);
        assert!(second.records.is_empty());
        second.session.note_tick();
        Economy { p, e: &mut second }.heroes(false, false, sim_world);
        assert_eq!(second.records.len(), 1);
        Economy { p, e: scope.host }.heroes(false, false, sim_world);
        assert!(scope.host.records.is_empty());
    });
}

#[test]
fn a_refund_captures_the_exact_fraction_after_crediting_all_five_resources() {
    let sim_world = &mut crate::World::new();
    with_player(|p| {
        let mut e = Econ { on: true, ..Default::default() };
        e.session.note_tick();
        Economy { p, e: &mut e }.refund(
            &crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new())),
            TechNodeId::tagged(1005),
            None,
            0.75,
            sim_world,
        );
        assert_eq!(p.h.calls.iter().filter(|&&c| c == "add").count(), 5);
        assert_eq!(e.records, [vec![8, 3, 5, 0, 0x3f400000, 0, -1, 1, 2, 3, 4, 5, 9]]);
    });
}

#[test]
fn payment_receipts_use_the_installed_stock_and_the_live_node_id() {
    let mut world = crate::World::new();
    let mut p = Box::new(crate::world::Player::new_computer());
    p.kind.kind = crate::units::player_kind::EeUnitsPlayerKindTag::Computer;
    p.saved.resource_caps = [99, 98, 5, 4, 3, 2, 1];
    p.saved.population_count = 15;
    let handle = world.register_unplaced_player(p);
    let node = world.tech_mut().new_node(true);
    let data = world.tech_mut().new_data();
    world.tech_mut().fields_mut(node).data = Some(data);
    world.tech_mut().data_mut(data).unwrap().fields.id = TechnologyId::new(37);
    assert_eq!(
        crate::units::player::AffordQuote { node: None, unit_class: Some(ClassId::new(8)), count: 1 }
            .read(&world, Some(handle)),
        (-1, false)
    );
    let participant = DecisionContext.read(&world, Some(handle));
    assert!(participant.computer);
    assert!(participant.recording.is_none());
    let pending = Receipt(Some(Some(node))).read(&world, Some(handle));
    assert_eq!((pending.technology, pending.caps), (Some(37), [0; 5]));
    world.install_player_from_handle(crate::ids::PlayerId::new(1).unwrap(), handle);
    world.tech_mut().data_mut(data).unwrap().fields.id = TechnologyId::new(58);
    let paid = Receipt(Some(Some(node))).read(&world, Some(handle));
    assert_eq!((paid.technology, paid.caps, paid.population), (Some(58), [5, 4, 3, 2, 1], 15));
    assert_eq!(Receipt(Some(None)).read(&world, Some(handle)).technology, Some(-1));
    assert_eq!(Receipt(None).read(&world, Some(handle)).technology, None);
}

#[test]
fn a_missing_payment_still_records_the_null_technology_sentinel() {
    let sim_world = &mut crate::World::new();
    with_player(|p| {
        let mut e = Econ { on: true, ..Default::default() };
        e.session.note_tick();
        Economy { p, e: &mut e }.pay(None, Some(ClassId::new(2)), 0.5, sim_world);
        assert!(p.h.calls.is_empty());
        assert_eq!(e.records, [vec![6, 3, -1, 2, 0x3f000000, 0, -1, 1, 2, 3, 4, 5, 9]]);
    });
}
