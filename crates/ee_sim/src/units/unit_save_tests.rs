use super::stream::{Field::*, Tape};
use super::*;
use crate::game_ids::ResourceType;

#[derive(Default)]
struct Mock {
    tape: Tape,
    ids: Vec<SavedId>,
}
impl SaveIo for Mock {
    fn transfer(&mut self, field: crate::units::save_prim::Primitive<'_>) -> ee_base::fs::Result<()> {
        self.tape.transfer(field)
    }
}
impl Writer for Mock {
    fn id(&mut self, key: SavedId) -> i64 {
        self.ids.push(key);
        1000
    }
    fn maximum(&mut self, key: Maximum) -> i64 {
        match key {
            Maximum::HitPoints => 50,
            Maximum::FlightTime => 20,
            Maximum::Garrison => 4,
            Maximum::Power => 0,
        }
    }
    fn scale(&mut self) -> f32 {
        0.5
    }
    fn save_build_queue(&mut self) -> i32 {
        self.tape.write(Part("build_queue"))
    }
    fn save_citizen_queue(&mut self) -> i32 {
        self.tape.write(Part("citizen_queue"))
    }
    fn save_cargo(&mut self) -> i32 {
        self.tape.write(Part("cargo"))
    }
    fn save_waypoints(&mut self) -> i32 {
        self.tape.write(Part("waypoints"))
    }
    fn save_turret_angles(&mut self) -> i32 {
        self.tape.write(Part("turret_angles"))
    }
    fn queue_count(&self) -> usize {
        3
    }
    fn save_goal_queues(&mut self, count: usize) -> i32 {
        assert_eq!(count, 3);
        self.tape.write(Part("goal_queues"))
    }
    fn save_held_units(&mut self) -> i32 {
        self.tape.write(Part("held_units"))
    }
    fn save_unit_variables(&mut self) -> i32 {
        self.tape.write(Part("unit_variables"))
    }
    fn save_ignored_targets(&mut self, _: &[EeUnitsIgnoredTarget]) -> i32 {
        self.tape.write(Part("ignored_targets"))
    }
    fn save_bounded_path_tiles(&mut self) -> i32 {
        self.tape.write(Part("bounded_path_tiles"))
    }
    fn save_contacts(&mut self) -> i32 {
        self.tape.write(Part("contacts"))
    }
    fn save_projectile_start(&mut self, _: Ge3DPoint) -> i32 {
        self.tape.write(Part("projectile_start"))
    }
    fn save_location(&mut self) -> i32 {
        self.tape.write(Part("location"))
    }
    fn save_angular_velocity(&mut self, _: GeOrientation) -> i32 {
        self.tape.write(Part("angular_velocity"))
    }
    fn save_orientation(&mut self, _: GeOrientation) -> i32 {
        self.tape.write(Part("orientation"))
    }
    fn save_pair(&mut self, _: U2DPointFloat) -> i32 {
        self.tape.write(Part("pair"))
    }
    fn save_color(&mut self, _: GeColor) -> i32 {
        self.tape.write(Part("color"))
    }
    fn save_fire_effect(&mut self, _: u32) -> i32 {
        self.tape.write(Part("fire_effect"))
    }
    fn save_path(&mut self) -> i32 {
        self.tape.write(Part("path"))
    }
    fn save_last_map_position(&mut self, _: Ge3DPoint) -> i32 {
        self.tape.write(Part("last_map_position"))
    }
}
fn records() -> (EeUnitsRtsUnitFields, EeUnitsUnitFields, EeUnitsComplexUnitFields) {
    let rts = EeUnitsRtsUnitFields {
        tile_xy: Some([12, -10000]),
        unit_id: 0x0200_0031,
        is_queued_for_delete: true,
        is_editor_selected: true,
        is_valid: true,
        ..Default::default()
    };
    let unit = EeUnitsUnitFields {
        resource_type: ResourceType::WOOD,
        hit_points: 25,
        resource_amount: 400,
        ..Default::default()
    };
    let cx = EeUnitsComplexUnitFields {
        collision_tile: crate::world::unit_fields::EeUnitsTilePoint { x: 7, y: 8 },
        initial_contact_location: Ge3DPoint { x: 1.5, y: 2.5, z: 3.5 },
        height: 2.0,
        last_hit_points: 10,
        flight_time: 5,
        garrison_count: 3,
        power: 7,
        is_built: true,
        collision_state: 9,
        planet_id: 2,
        u32c: 77,
        next_trigger_time: 0xffff_0000,
        ..Default::default()
    };
    (rts, unit, cx)
}

fn fail(n: usize) -> Mock {
    Mock { tape: Tape { fail_at: Some(n), ..Default::default() }, ..Default::default() }
}
const NOW: EeUnitsUnitSaveIn = EeUnitsUnitSaveIn { major: 0, minor: 0x118, live_state: 1, running_state: 1 };

#[test]
fn base_unit_and_fraction_record_widths_and_order() {
    let (rts, unit, _) = records();
    let mut m = Mock::default();
    assert_eq!(unit_save(&mut m, &rts, &unit, &NOW), 0);
    assert_eq!(
        m.tape.log,
        [
            I32(12),
            I32(-10000),
            U32(0x02000031),
            Bool(true),
            Bool(false),
            Bool(true),
            U32(3),
            F32(0.5),
            I32(400),
            I32(0)
        ]
    );
    let mut old = Mock::default();
    assert_eq!(rts_save(&mut old, &rts, &EeUnitsUnitSaveIn { major: 0, minor: 6, ..Default::default() }), 0);
    assert_eq!(old.tape.log, [U32(0x02000031), I32(12), I32(-10000)]);
    let mut m = fail(2);
    assert_eq!(rts_save(&mut m, &rts, &NOW), 1);
    assert_eq!(m.tape.log.len(), 2);
}

#[test]
fn a_unit_off_the_map_writes_its_old_number_twice() {
    let rts = EeUnitsRtsUnitFields { tile_xy: None, ..records().0 };
    let mut m = Mock::default();
    assert_eq!(rts_save(&mut m, &rts, &NOW), 0);
    assert_eq!(m.tape.log[..2], [I32(-10000), I32(-10000)]);
}
#[test]
fn complex_unit_writes_every_section_in_order() {
    let (_, _, cx) = records();
    let mut m = Mock::default();
    assert_eq!(complex_save_rest(&mut m, &cx, &NOW), 0);
    let parts: Vec<_> = m.tape.log.iter().filter_map(|p| if let Part(name) = p { Some(*name) } else { None }).collect();
    assert_eq!(
        parts,
        [
            "build_queue",
            "citizen_queue",
            "cargo",
            "waypoints",
            "projectile_start",
            "location",
            "angular_velocity",
            "orientation",
            "turret_angles",
            "pair",
            "color",
            "goal_queues",
            "held_units",
            "fire_effect",
            "path",
            "unit_variables",
            "last_map_position",
            "ignored_targets",
            "bounded_path_tiles",
            "contacts"
        ]
    );
    use SavedId::*;
    assert_eq!(
        m.ids,
        [
            Frame,
            LauncherClass,
            PatrolGroup,
            PreviousPart,
            NextPart,
            HomeBase,
            Container,
            Command,
            GatheredResource,
            LastAttacker,
            Owner,
            Mine,
            ConversionEffect,
            HealEffect,
            Herd,
            Holder,
            Behavior,
            LastResource,
            Frame
        ]
    );
    for f in [F32(0.2), F32(0.25), F32(0.75), U32(0xffff_0000)] {
        assert!(m.tape.log.contains(&f));
    }
    assert_eq!(m.tape.log.len() - parts.len(), 116);
}
#[test]
fn failures_resume_at_the_original_labels() {
    let (_, _, cx) = records();
    let old = EeUnitsUnitSaveIn { live_state: 0, running_state: 0, ..NOW };
    let mut full = Mock::default();
    complex_save_rest(&mut full, &cx, &old);
    assert_eq!(full.tape.log.last(), Some(&U32(77)));
    let mut m = fail(4);
    assert_eq!(complex_save_rest(&mut m, &cx, &old), 0);
    assert_eq!(m.tape.log[4], Part("goal_queues"));
    let tile = full.tape.log.windows(2).position(|w| w == [I32(7), I32(8)]).unwrap() + 1;
    for n in [1, tile] {
        let mut m = fail(n);
        assert_eq!(complex_save_rest(&mut m, &cx, &old), 0);
        assert_eq!(m.tape.log, full.tape.log);
    }
    let index = |p| full.tape.log.iter().position(|x| *x == Part(p)).unwrap() + 1;
    let held = index("held_units");
    let mut m = fail(held);
    complex_save_rest(&mut m, &cx, &old);
    assert_eq!(m.tape.log[held], Part("unit_variables"));
    let mut m = fail(index("unit_variables"));
    assert_eq!(complex_save_rest(&mut m, &cx, &old), 1);
    assert_eq!(m.tape.log.last(), Some(&Part("unit_variables")));
}

#[test]
fn snapshot_uses_the_original_unit_kind_and_records() {
    let (mut rts, unit, complex) = records();
    let mut u = Box::new(crate::world::Unit::new(true));
    u.unit = unit;
    for depth in [
        crate::units::kinds::ObjectKind::RtsUnit,
        crate::units::kinds::ObjectKind::Unit,
        crate::units::kinds::ObjectKind::ComplexUnit,
    ] {
        rts.object_kind = depth;
        u.rts = rts;
        u.complex = complex.clone();
        let snapshot = UnitSnapshot::capture(&u);
        u.rts.object_kind = crate::units::kinds::ObjectKind::RtsUnit;
        u.rts.unit_id = rts.unit_id.wrapping_add(1);
        u.complex.turret_angles.clear();
        u.complex.initial_contact_location.x = -7.;
        u.complex.collision_tile.x = -2;
        let mut expected = Mock::default();
        if !depth.is_unit() {
            assert_eq!(rts_save(&mut expected, &rts, &NOW), 0);
        } else {
            assert_eq!(unit_save(&mut expected, &rts, &unit, &NOW), 0);
        }
        if depth.is_complex() {
            assert_eq!(complex_save_rest(&mut expected, &complex, &NOW), 0);
        }
        let mut file = Mock::default();
        assert_eq!(snapshot.write(&mut file, &NOW), 0);
        assert_eq!(file.tape.log, expected.tape.log);
    }
}

#[test]
fn save_resumes_with_a_fresh_view_after_each_callback_and_overwrites_prior_errors() {
    let (mut rts, unit, complex) = records();
    rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    let snapshot = UnitSnapshot { rts, unit: Some(unit), complex: Some(complex) };
    let mut first = Mock::default();
    let cx = snapshot.complex.as_ref().unwrap();
    let SaveAction::Goals(3) = SavePhase::Begin(&snapshot).advance(&mut first, &NOW) else {
        panic!("expected goal queues")
    };
    assert!(!first.ids.contains(&SavedId::Herd));
    let mut after_goals = Mock::default();
    let SaveAction::Path = SavePhase::AfterGoals(cx, 8).advance(&mut after_goals, &NOW) else {
        panic!("expected path")
    };
    assert_eq!(after_goals.ids, [SavedId::Herd, SavedId::Holder]);
    assert_eq!(after_goals.tape.log.last(), Some(&Part("fire_effect")));
    let mut after_path = Mock::default();
    assert!(matches!(SavePhase::AfterPath(cx, 7).advance(&mut after_path, &NOW), SaveAction::Done(0)));
    assert_eq!(after_path.tape.log.first(), Some(&Part("unit_variables")));
    assert!(!after_path.ids.contains(&SavedId::Behavior));
}
