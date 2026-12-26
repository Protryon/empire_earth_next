//! unit_sweep.rs: the sweep's pure choices.

use super::*;

#[test]
fn a_search_can_stop_at_the_first_tile_even_at_a_signed_limit() {
    let origin = [i32::MIN, i32::MAX];
    assert_eq!(ring_tiles(origin, 0).next(), None);
    assert_eq!(ring_tiles(origin, u16::MAX).next(), Some((i64::from(i32::MIN) - 1, i64::from(i32::MAX) - 1)));
    let mut ring = ring_tiles([3, -8], 40);
    for r in 1_i64..=40 {
        for dy in -r..=r {
            for dx in -r..=r {
                if dx.abs().max(dy.abs()) == r {
                    assert_eq!(ring.next(), Some((3 + dx, -8 + dy)));
                }
            }
        }
    }
    assert_eq!(ring.next(), None);
}

#[test]
fn the_rings_go_row_sides_row() {
    let t: Vec<_> = ring_tiles([5, 5], 2).collect();
    assert_eq!(&t[..8], &[(4, 4), (5, 4), (6, 4), (4, 5), (6, 5), (4, 6), (5, 6), (6, 6)]);
    // ring 2: its top row of five, then the sides of the three middle rows, then the bottom row
    assert_eq!(t.len(), 8 + 16);
    assert_eq!(t[8], (3, 3));
    assert_eq!(t[13], (3, 4));
    assert_eq!(t[14], (7, 4));
}

#[test]
fn the_swept_models_and_categories() {
    let model = |kind| ClassInfo { model: Some(kind), ..ClassInfo::default() };
    assert!(swept(model(1), EEUnitCategory::kUnitCategoryLandTransport));
    assert!(swept(model(11), EEUnitCategory::kUnitCategoryLandTransport));
    assert!(!swept(ClassInfo::default(), EEUnitCategory::kUnitCategoryLandTransport), "no model");
    assert!(!swept(model(0), EEUnitCategory::kUnitCategoryLandTransport), "the land model");
    assert!(!swept(ClassInfo { building: true, ..model(1) }, EEUnitCategory::kUnitCategoryLandTransport), "a building");
    assert!(
        !swept(ClassInfo { land_building: true, ..model(2) }, EEUnitCategory::kUnitCategoryLandTransport),
        "a land building"
    );
    assert!(!swept(model(5), EEUnitCategory::kUnitCategoryTorpedo));
    assert!(!swept(model(9), EEUnitCategory::kUnitCategoryBomb));
}

#[test]
fn producers_by_traffic_and_domain() {
    assert_eq!(producer_for(true, 1, Domains::NONE), Some(Some(AIRPORT)));
    assert_eq!(producer_for(true, 3, Domains::NONE), Some(Some(2)));
    assert_eq!(producer_for(true, 0, Domains::NONE), Some(None));
    assert_eq!(producer_for(true, 5, Domains::NONE), Some(None));
    assert_eq!(producer_for(false, 0, Domains::SPACE | Domains::SEA), Some(Some(SPACE_CARRIER)));
    assert_eq!(producer_for(false, 0, Domains::SEA), Some(Some(DOCK)));
    assert_eq!(producer_for(false, 0, Domains::LAND), None);
}

#[test]
fn targets_fall_back_to_the_town() {
    let unit = UnitHandle::fixture;
    assert_eq!(target_of(Domains::SPACE, 0, Some(unit(9)), Some(unit(8)), Some(unit(7)), unit(6)), unit(9));
    assert_eq!(target_of(Domains::SPACE, 0, None, Some(unit(8)), Some(unit(7)), unit(6)), unit(6));
    assert_eq!(target_of(Domains::SEA, 0, Some(unit(9)), Some(unit(8)), Some(unit(7)), unit(6)), unit(8));
    assert_eq!(target_of(Domains::SEA, 0, Some(unit(9)), None, Some(unit(7)), unit(6)), unit(7));
    assert_eq!(target_of(Domains::AIR, 2, Some(unit(9)), Some(unit(8)), Some(unit(7)), unit(6)), unit(8));
    assert_eq!(target_of(Domains::AIR, 1, Some(unit(9)), Some(unit(8)), Some(unit(7)), unit(6)), unit(6));
    assert_eq!(target_of(Domains::AIR, 2, Some(unit(9)), None, Some(unit(7)), unit(6)), unit(6));
}

#[test]
fn production_uses_list_order_and_rechecks_the_current_arena() {
    use crate::ids::ClassId;
    use crate::world::{unit::Unit, unit_class::UnitClass, unit_class_upgrade::UnitClassUpgrade};
    let mut world = crate::World::new();
    let class_id = ClassId::new(4);
    let handle = world.unit_classes_mut().insert(class_id, UnitClass::new());
    let mut armed = UnitClassUpgrade::new(Some(class_id));
    armed.fields.attack = 10.0;
    let stats = world.register_upgrade(armed);
    let mut insert = |id| {
        let mut u = Box::new(Unit::new(true));
        u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        u.rts.unit_id = id;
        u.unit.unit_class = Some(class_id);
        let (uid, h) = world.units_mut().insert(u, true);
        world.units_mut().get_mut(uid).unwrap().unit.complex_unit = Some(uid);
        (uid, h)
    };
    let (first, head) = insert(12);
    let (second, tail) = insert(11);
    let (last, _) = insert(10);
    world.units_mut().get_mut(first).unwrap().rts.next = Some(second);
    let unit = world.units_mut().get_mut(second).unwrap();
    unit.rts.next = Some(last);
    unit.unit.stats = Some(stats);
    let mut player = crate::world::Player::new();
    player.objects.first_unit = Some(head);
    let p = PlayerView::from_player(&player);
    assert_eq!(produced_unit(&world, p, handle, 10), Some((tail, true)));
    assert_eq!(produced_unit(&world, p, handle, 11), Some((head, false)));
    assert_eq!(produced_unit(&world, p, handle, 12), None);
    let mut classes = 5..9;
    let mut failed = 0;
    let request = Production {
        class: handle,
        index: 3,
        domains: Domains::AIR,
        producer: Producer { unit: head, class: None },
        before: 10,
    };
    let next = next_production(&world, p, head, &ProducerIds::default(), &mut classes, Some(request), &mut failed);
    assert!(matches!(next, Some(ProductionStep::Order { unit, attack: true, .. }) if unit == tail));
    assert_eq!((classes.start, failed), (5, 0)); // order runs before scanning another class
    world.units_mut().remove(second);
    assert_eq!(produced_unit(&world, p, handle, 10), Some((head, false)));
}

#[test]
fn production_resumes_after_callbacks_and_rechecks_the_producer() {
    use crate::ids::{ClassId, SavedUnitId};
    use crate::world::{unit::Unit, unit_class::UnitClass};
    let mut world = crate::World::new();
    for index in [2, 4] {
        let mut class = UnitClass::new();
        class.fields.air_traffic_type = 1;
        class.fields.category = EEUnitCategory::kUnitCategoryAirplane;
        class.links.physics_model = Some(crate::units::pm::Kind::Airplane);
        world.unit_classes_mut().insert(ClassId::new(index), class);
    }
    let mut airport = Box::new(Unit::new(true));
    airport.unit.hit_points = 1;
    airport.unit.unit_class = Some(ClassId::new(2));
    airport.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    airport.rts.unit_id = 42;
    airport.rts.tile_xy = Some([0, 0]);
    let (id, handle) = world.units_mut().insert(airport, false);
    let u = world.units_mut().get_mut(id).unwrap();
    u.unit.complex_unit = Some(id);
    u.rts.tile_node = Some(id);
    world.units_mut().register_saved_id(SavedUnitId::new(42), id);
    assert_eq!(producer_in(&world, None), None);
    assert_eq!(producer_in(&world, Some(SavedUnitId::new(42))), Some(handle));
    let mut owner = crate::world::Player::new();
    owner.objects.first_unit = Some(handle);
    let player = PlayerView::from_player(&owner);
    assert_eq!(anchor(&world, player), Some(handle));
    let mut producers = ProducerIds::default();
    producers[AIRPORT] = Some(SavedUnitId::new(42));
    let mut failed = 0;
    let mut classes = (0..world.class_count()).step_by(2);
    let anchor = world.units().get(id).unwrap();
    assert_eq!(producer_plan(&world, anchor, producers[AIRPORT], 2), None);
    assert_eq!(producer_plan(&world, anchor, None, 3), None);
    let Some(ProductionStep::Produce(plan)) =
        next_production(&world, player, UnitHandle::fixture(100), &producers, &mut classes, None, &mut failed)
    else {
        panic!("expected the first producer request")
    };
    assert_eq!(plan.producer.class, Some(plan.class));
    assert_eq!((plan.producer.unit, plan.index, plan.before), (handle, 2, 42));
    assert_eq!(failed, 0);
    world.units_mut().get_mut(id).unwrap().unit.hit_points = 0;
    assert_eq!(super::anchor(&world, player), None);
    let replacement = producer_plan(&world, world.units().get(id).unwrap(), producers[AIRPORT], 2).unwrap();
    assert_eq!(replacement.0, plan.class);
    // The first producer reported success without adding a unit. The same
    // scan must count that miss and the second class's now-dead producer.
    assert_eq!(
        next_production(&world, player, UnitHandle::fixture(100), &producers, &mut classes, Some(plan), &mut failed),
        None
    );
    assert_eq!(failed, 2);
}
