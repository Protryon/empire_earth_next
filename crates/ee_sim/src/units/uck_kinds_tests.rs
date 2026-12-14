use super::*;
use crate::units::uc_mock::Mock;

#[test]
fn action_changed_runs_its_kind_or_the_shots_members() {
    let mut h = Mock::default().answer(EE_UNITS_UCK_KINDS, EE_CLASS_KIND_LAND as i64);
    action_changed(&mut h, 1, 2);
    assert_eq!(h.args(EE_UNITS_UCK_ACTION_CHANGED), [(0, i64::from(EE_UNITS_ACTION_LAND), 0)]);
    let mut h = Mock::default().answer(EE_UNITS_UCK_KINDS, EE_CLASS_KIND_PROJECTILE as i64);
    action_changed(&mut h, 1, 2);
    assert!(h.has(EE_UNITS_UCK_PROJECTILE_ACTION_CHANGED));
    assert!(!h.has(EE_UNITS_UCK_ACTION_CHANGED));
}

#[test]
fn update_runs_a_sequence_or_a_member() {
    let mut h = Mock::default().answer(EE_UNITS_UCK_KINDS, EE_CLASS_KIND_NAVAL as i64);
    update(&mut h, 1, 2);
    assert_eq!(h.args(EE_UNITS_UCK_UPDATE), [(0, i64::from(EE_UNITS_UPDATE_NAVAL), 0)]);
    // the temple's priest update only once built, dead or in physics action 2
    let mut h = Mock::default().answer(EE_UNITS_UCK_KINDS, EE_CLASS_KIND_BUILDING_PRIEST as i64);
    update(&mut h, 1, 2);
    assert!(!h.has(EE_UNITS_UCK_PRIEST_UPDATE));
    let mut h = Mock::default()
        .answer(EE_UNITS_UCK_KINDS, EE_CLASS_KIND_BUILDING_PRIEST as i64)
        .answer(EE_UNITS_UCK_PRIEST_UPDATES, 1);
    update(&mut h, 1, 2);
    assert!(h.has(EE_UNITS_UCK_PRIEST_UPDATE));
    let mut h = Mock::default().answer(EE_UNITS_UCK_KINDS, 0);
    update(&mut h, 1, 2);
    assert_eq!(h.ops(), [EE_UNITS_UCK_KINDS]);
}

#[test]
fn stepped_updates_match_the_class_dispatch_table_and_keep_the_initial_frame() {
    let mut u = Box::new(crate::world::Unit::new(true));
    let mut class = crate::world::UnitClass::new();
    u.rts.mUnitID = 83;
    for category in 0..=256 {
        class.fields.mCategory = category;
        u.physical_model.frame = 0xffff_fffb;
        let step = ClassUpdate::read(&u, &class);
        u.physical_model.frame = 1;

        let mut regular = Mock::default()
            .answer(EE_UNITS_UCK_KINDS, class_kinds_of(category) as i64)
            .answer(EE_UNITS_UCK_PRIEST_UPDATES, 1);
        update(&mut regular, class.as_handle(), u.as_handle());

        let mut stepped = Mock::default().answer(EE_UNITS_UCK_PRIEST_UPDATES, 1);
        let mut sequence = None;
        step.run(&mut stepped, |kind, handle, target| {
            assert_eq!(handle, class.as_handle());
            assert_eq!((target.unit, target.id, target.frame), (u.as_handle(), 83, 0xffff_fffb));
            sequence = Some(kind);
            false
        });
        let mut expected = regular.ops();
        assert_eq!(expected.remove(0), EE_UNITS_UCK_KINDS);
        if let Some(kind) = sequence {
            assert_eq!(expected, [EE_UNITS_UCK_UPDATE]);
            assert_eq!(regular.args(EE_UNITS_UCK_UPDATE), [(0, i64::from(kind), 0)]);
            assert!(stepped.ops().is_empty());
        } else {
            assert_eq!(stepped.ops(), expected);
        }
    }
}

#[test]
fn effects_run_on_their_conditions() {
    let mut h =
        Mock::default().answer(EE_UNITS_UCK_KINDS, EE_CLASS_KIND_BUILDING as i64).answer(EE_UNITS_UCK_RIPPLES_DUE_4, 1);
    update_effects(&mut h, 1, 2);
    assert_eq!(h.ops(), [EE_UNITS_UCK_KINDS, EE_UNITS_UCK_RIPPLES_DUE_4, EE_UNITS_UCK_UPDATE_RIPPLES]);
    let mut h = Mock::default().answer(EE_UNITS_UCK_KINDS, EE_CLASS_KIND_MISSILE as i64);
    update_effects(&mut h, 1, 2);
    assert!(!h.has(EE_UNITS_UCK_UPDATE_TRAIL));
}

#[test]
fn the_shots_answer_their_own_conditions() {
    let mut h = Mock::default().answer(EE_UNITS_UCK_CONDITION, -2).answer(EE_UNITS_UCK_MISSILE_CONDITION, 7);
    assert_eq!(evaluate_condition(&mut h, 1, 2, 30), 7);
    assert_eq!(h.args(EE_UNITS_UCK_MISSILE_CONDITION), [(0, 30, 0)]);
    let mut h = Mock::default().answer(EE_UNITS_UCK_CONDITION, 1);
    assert_eq!(evaluate_condition(&mut h, 1, 2, 30), 1);
}

#[test]
fn arrival_is_the_deepest_kinds_test() {
    let mut h = Mock::default().answer(EE_UNITS_UCK_KINDS, (EE_CLASS_KIND_AIR_ANIMAL | EE_CLASS_KIND_LANDABLE) as i64);
    has_arrived(&mut h, 1, 2, 0.5);
    assert_eq!(h.args(EE_UNITS_UCK_LANDING_ARRIVED), [(0, 1, 0)]);
    assert_eq!(h.floats_of(EE_UNITS_UCK_LANDING_ARRIVED)[0][0], 0.5);
    let mut h =
        Mock::default().answer(EE_UNITS_UCK_KINDS, EE_CLASS_KIND_NAVAL as i64).answer(EE_UNITS_UCK_NAVAL_ARRIVED, 1);
    assert!(has_arrived(&mut h, 1, 2, 0.5));
    let mut h = Mock::default();
    has_arrived(&mut h, 1, 2, 0.5);
    assert!(h.has(EE_UNITS_UCK_BASE_ARRIVED));
}

#[test]
fn transports_have_room_and_buildings_release() {
    let mut h = Mock::default().answer(EE_UNITS_UCK_KINDS, EE_CLASS_KIND_LAND_TRANSPORT as i64);
    assert!(has_room(&mut h, 1, 2, 3));
    let mut h = Mock::default().answer(EE_UNITS_UCK_KINDS, EE_CLASS_KIND_FORTRESS as i64);
    assert!(!has_room(&mut h, 1, 2, 3));
    assert_eq!(h.args(EE_UNITS_UCK_FORTRESS_HAS_ROOM), [(3, 0, 0)]);
    let mut h = Mock::default()
        .answer(EE_UNITS_UCK_KINDS, (EE_CLASS_KIND_BUILDING | EE_CLASS_KIND_NAVAL_BUILDING) as i64)
        .answer(EE_UNITS_UCK_NAVAL_SELECT, 1);
    assert!(select_to_release(&mut h, 1, 2));
    assert!(!h.has(EE_UNITS_UCK_BUILDING_SELECT));
    assert!(!select_to_release(&mut Mock::default(), 1, 2));
}

#[test]
fn boarding_and_surrounding_tiles_by_kind() {
    let mut h = Mock::default();
    assert!(!boarding_location(&mut h, 1, 2, 3, 4, 5));
    let mut h = Mock::default()
        .answer(EE_UNITS_UCK_KINDS, EE_CLASS_KIND_TRANSPORT as i64)
        .answer(EE_UNITS_UCK_BOARDING_LOCATION, 1);
    assert!(boarding_location(&mut h, 1, 2, 3, 4, 5));
    assert_eq!(h.args(EE_UNITS_UCK_BOARDING_LOCATION), [(3, 4, 5)]);
    let mut h = Mock::default().answer(EE_UNITS_UCK_KINDS, (EE_CLASS_KIND_GATE | EE_CLASS_KIND_BUILDING) as i64);
    surrounding_tiles(&mut h, 1, 2, 9, 1, 0);
    assert_eq!(h.args(EE_UNITS_UCK_GATE_SURROUNDING), [(9, 1, 0)]);
}

#[test]
fn both_priest_paths_report_a_final_conversion_only_when_requested() {
    let update = |update| ClassUpdate {
        update,
        class: 11,
        target: crate::units::upd_entry::UpdateTarget { unit: 12, id: 13, frame: 14 },
    };
    let basic = Update::Sequence(EE_UNITS_UPDATE_BASIC_PRIEST);
    for due in [false, true] {
        let mut temple =
            Mock::default().answer(EE_UNITS_UCK_PRIEST_UPDATES, 1).answer(EE_UNITS_UCK_PRIEST_UPDATE, i64::from(due));
        assert_eq!(update(Update::Priest).run(&mut temple, |_, _, _| unreachable!()), due);
        assert_eq!(temple.ops(), [EE_UNITS_UCK_PRIEST_UPDATES, EE_UNITS_UCK_PRIEST_UPDATE]);
        assert_eq!(
            update(basic).run(&mut Mock::default(), |kind, class, target| {
                assert_eq!((kind, class, target.unit), (EE_UNITS_UPDATE_BASIC_PRIEST, 11, 12));
                due
            }),
            due
        );
    }
}

#[test]
fn action_and_update_match_original_class_priorities() {
    let actions = [
        Action::Sequence(EE_UNITS_ACTION_BASE),
        Action::Sequence(EE_UNITS_ACTION_BASE),
        Action::Sequence(EE_UNITS_ACTION_BUILDING),
        Action::Sequence(EE_UNITS_ACTION_AIRPLANE),
        Action::Sequence(EE_UNITS_ACTION_NAVAL),
        Action::Sequence(EE_UNITS_ACTION_LAND),
        Action::Sequence(EE_UNITS_ACTION_CITIZEN),
        Action::Sequence(EE_UNITS_ACTION_HELICOPTER),
        Action::Sequence(EE_UNITS_ACTION_LAND),
        Action::Projectile,
        Action::Sequence(EE_UNITS_ACTION_SUBMERGED_NAVAL),
        Action::Projectile,
        Action::Missile,
        Action::Sequence(EE_UNITS_ACTION_BASIC_PRIEST),
        Action::Sequence(EE_UNITS_ACTION_BASIC_PRIEST),
        Action::Sequence(EE_UNITS_ACTION_LAND),
        Action::Sequence(EE_UNITS_ACTION_BASE),
        Action::Sequence(EE_UNITS_ACTION_HELICOPTER_TRANSPORT),
        Action::Sequence(EE_UNITS_ACTION_BASE),
        Action::Sequence(EE_UNITS_ACTION_BUILDING),
        Action::Missile,
        Action::Sequence(EE_UNITS_ACTION_BUILDING),
        Action::Sequence(EE_UNITS_ACTION_CITIZEN),
        Action::Sequence(EE_UNITS_ACTION_LAND),
        Action::Sequence(EE_UNITS_ACTION_MINING_BUILDING),
        Action::Sequence(EE_UNITS_ACTION_GATE),
        Action::Sequence(EE_UNITS_ACTION_HELICOPTER_PRIEST),
        Action::Sequence(EE_UNITS_ACTION_SUBMERGED_NAVAL),
        Action::Sequence(EE_UNITS_ACTION_AIR_ANIMAL),
        Action::Sequence(EE_UNITS_ACTION_BASE),
        Action::Sequence(EE_UNITS_ACTION_BUILDING_PRIEST),
        Action::Sequence(EE_UNITS_ACTION_SPACESHIP),
        Action::Sequence(EE_UNITS_ACTION_BUILDING),
        Action::Sequence(EE_UNITS_ACTION_BASE),
        Action::Sequence(EE_UNITS_ACTION_PLANET_SPACESHIP),
    ];
    let updates = [
        Update::Sequence(EE_UNITS_UPDATE_AMBIENT),
        Update::None,
        Update::Sequence(EE_UNITS_UPDATE_BUILDING),
        Update::Sequence(EE_UNITS_UPDATE_LANDABLE),
        Update::Sequence(EE_UNITS_UPDATE_NAVAL),
        Update::Sequence(EE_UNITS_UPDATE_LAND),
        Update::Sequence(EE_UNITS_UPDATE_LAND_CITIZEN),
        Update::Sequence(EE_UNITS_UPDATE_HELICOPTER),
        Update::Sequence(EE_UNITS_UPDATE_LAND),
        Update::Projectile,
        Update::Sequence(EE_UNITS_UPDATE_SUBMERGED_NAVAL),
        Update::Bomb,
        Update::Missile,
        Update::Sequence(EE_UNITS_UPDATE_BASIC_PRIEST),
        Update::Sequence(EE_UNITS_UPDATE_BASIC_PRIEST),
        Update::Sequence(EE_UNITS_UPDATE_LAND),
        Update::Sequence(EE_UNITS_UPDATE_LAND_TRANSPORT),
        Update::Sequence(EE_UNITS_UPDATE_HELICOPTER_TRANSPORT),
        Update::Sequence(EE_UNITS_UPDATE_TRANSPORT),
        Update::Sequence(EE_UNITS_UPDATE_BUILDING),
        Update::Torpedo,
        Update::Sequence(EE_UNITS_UPDATE_NAVAL_BUILDING),
        Update::Sequence(EE_UNITS_UPDATE_NAVAL_CITIZEN),
        Update::Sequence(EE_UNITS_UPDATE_LAND),
        Update::Sequence(EE_UNITS_UPDATE_MINING_BUILDING),
        Update::Sequence(EE_UNITS_UPDATE_GATE),
        Update::Sequence(EE_UNITS_UPDATE_BASIC_PRIEST),
        Update::Sequence(EE_UNITS_UPDATE_SUBMERGED_NAVAL),
        Update::Sequence(EE_UNITS_UPDATE_AIR_ANIMAL),
        Update::Sequence(EE_UNITS_UPDATE_FORTRESS),
        Update::Priest,
        Update::Sequence(EE_UNITS_UPDATE_SPACESHIP),
        Update::Sequence(EE_UNITS_UPDATE_SPACE_BUILDING),
        Update::Sequence(EE_UNITS_UPDATE_TRANSPORT),
        Update::Sequence(EE_UNITS_UPDATE_LANDABLE),
    ];
    for (i, &k) in EE_UNIT_CLASS_KINDS.iter().enumerate() {
        assert_eq!(&action_for(k), actions.get(i).unwrap_or(&Action::Sequence(EE_UNITS_ACTION_BASE)));
        assert_eq!(&update_for(k), updates.get(i).unwrap_or(&Update::None));
    }
}
