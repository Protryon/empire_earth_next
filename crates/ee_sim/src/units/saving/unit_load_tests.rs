use super::*;
use crate::game_ids::ResourceType;
use crate::ids::{GoalId, UnitHandle};

use crate::units::unit_save::*;
use crate::world::unit_fields::{EeUnitsEffectHandle, EeUnitsIgnoredTarget};

/// A file of primitive values: the saves push, the loads pop (a read past the end fails, leaving the old value);
/// Math codecs transfer typed values separately from the primitive stream.
#[derive(Default)]
struct File {
    sections: Vec<&'static str>,
    loaded: Option<Box<crate::world::Unit>>,
    data: std::collections::VecDeque<(i64, u32, u8)>,
    log: Vec<&'static str>,
    fail_at: Option<usize>,
    reads: usize,
    rotations: std::collections::VecDeque<GeOrientation>,
    projectile: Ge3DPoint,
    map: Ge3DPoint,
    pair: U2DPointFloat,
    color: GeColor,
}

impl crate::units::save_prim::SaveIo for File {
    fn transfer(&mut self, field: crate::units::save_prim::Primitive<'_>) -> ee_base::fs::Result<()> {
        use crate::units::save_prim::Primitive::*;
        let slot = match field {
            WriteU32(v) => (i64::from(v), 0, 0),
            WriteI32(v) => (i64::from(v), 0, 0),
            WriteF32(v) => (0, v.to_bits(), 0),
            WriteBool(v) => (0, 0, u8::from(v)),
            WriteU16(v) => (i64::from(v), 0, 0),
            read => {
                self.log.push(match &read {
                    ReadU32(_) => "u32",
                    ReadI32(_) => "i32",
                    ReadU16(_) => "u16",
                    ReadF32(_) => "f32",
                    ReadBool(_) => "bool",
                    _ => unreachable!(),
                });
                self.reads += 1;
                if self.fail_at == Some(self.reads) {
                    return Err(ee_base::fs::Error::Native);
                }
                let Some((i, f, b)) = self.data.pop_front() else { return Err(ee_base::fs::Error::Native) };
                match read {
                    ReadU32(v) => *v = i as u32,
                    ReadI32(v) => *v = i as i32,
                    ReadU16(v) => *v = i as u16,
                    ReadF32(v) => *v = f32::from_bits(f),
                    ReadBool(v) => *v = b != 0,
                    _ => unreachable!(),
                }
                return Ok(());
            }
        };
        self.data.push_back(slot);
        Ok(())
    }
}
impl crate::units::dop_load::Restore for File {
    fn edit(&mut self, edit: crate::units::dop_records::UnitEdit, _sim_world: &mut crate::World) {
        edit.apply(self.loaded.get_or_insert_with(|| Box::new(crate::world::Unit::new(true))));
    }
}

impl File {
    fn update(&mut self, f: impl FnOnce(&mut Unit)) {
        f(self.loaded.get_or_insert_with(|| Box::new(Unit::new(true))))
    }
}
impl Loader for File {
    fn restore_pose(&mut self, pose: SavedPose, _sim_world: &mut crate::World) {
        self.update(|u| {
            u.physical_model.scale = pose.scale;
            pose.install(u);
        })
    }
    fn release_attacker(&mut self, _sim_world: &mut crate::World) {
        self.update(|u| u.complex.last_attacker = None)
    }
    fn release_owner(&mut self, _sim_world: &mut crate::World) {
        self.update(|u| u.complex.owner = None)
    }
    fn waypoints(&mut self, _: &mut crate::units::waypoints::EeUnitsWaypoints) -> i32 {
        self.sections.push("waypoints");
        0
    }
    fn goal_queues(&mut self, _sim_world: &mut crate::World) -> i32 {
        self.sections.push("goals");
        0
    }
    fn last_map_position(&mut self, v: &mut Ge3DPoint) -> ee_base::fs::Result<()> {
        *v = self.map;
        self.sections.push("map");
        Ok(())
    }
    fn projectile_start(&mut self, v: &mut Ge3DPoint) -> ee_base::fs::Result<()> {
        *v = self.projectile;
        Ok(())
    }
    fn location(&mut self, _sim_world: &mut crate::World) -> i32 {
        0
    }
    fn orientation(&mut self, v: &mut GeOrientation) -> i32 {
        *v = self.rotations.pop_front().unwrap_or_default();
        0
    }
    fn pair(&mut self, v: &mut U2DPointFloat) -> i32 {
        *v = self.pair;
        0
    }
    fn color(&mut self, v: &mut GeColor) -> i32 {
        *v = self.color;
        0
    }
    fn path(&mut self, _sim_world: &mut crate::World) -> i32 {
        0
    }
}
impl Writer for File {
    fn maximum(&mut self, _: Maximum) -> i64 {
        100
    }
    fn id(&mut self, key: SavedId) -> i64 {
        match key {
            SavedId::PatrolGroup => 502,
            SavedId::LastResource => 515,
            SavedId::BlockingUnit => 0x0200_00ed,
            SavedId::Herd => 512,
            SavedId::ConversionEffect => 9,
            SavedId::HealEffect => 10,
            _ => 500,
        }
    }
    fn scale(&mut self) -> f32 {
        0.
    }
    fn save_build_queue(&mut self) -> i32 {
        self.data.push_back((0, 0, 0));
        0
    }
    fn save_citizen_queue(&mut self) -> i32 {
        self.data.push_back((0, 0, 0));
        0
    }
    fn save_cargo(&mut self) -> i32 {
        self.data.push_back((0, 0, 0));
        0
    }
    fn save_waypoints(&mut self) -> i32 {
        0
    }
    fn save_turret_angles(&mut self) -> i32 {
        self.data.push_back((0, 0, 0));
        0
    }
    fn save_goal_queues(&mut self, _count: usize) -> i32 {
        0
    }
    fn save_held_units(&mut self) -> i32 {
        self.data.push_back((0, 0, 0));
        0
    }
    fn save_unit_variables(&mut self) -> i32 {
        self.data.push_back((0, 0, 0));
        0
    }
    fn save_ignored_targets(&mut self, _: &[EeUnitsIgnoredTarget]) -> i32 {
        self.data.push_back((0, 0, 0));
        0
    }
    fn save_bounded_path_tiles(&mut self) -> i32 {
        self.data.push_back((0, 0, 0));
        0
    }
    fn save_contacts(&mut self) -> i32 {
        self.data.push_back((0, 0, 0));
        0
    }
    fn save_projectile_start(&mut self, v: Ge3DPoint) -> i32 {
        self.projectile = v;
        0
    }
    fn save_location(&mut self) -> i32 {
        0
    }
    fn save_angular_velocity(&mut self, v: GeOrientation) -> i32 {
        self.rotations.push_back(v);
        0
    }
    fn save_orientation(&mut self, v: GeOrientation) -> i32 {
        self.rotations.push_back(v);
        0
    }
    fn save_pair(&mut self, v: U2DPointFloat) -> i32 {
        self.pair = v;
        0
    }
    fn save_color(&mut self, v: GeColor) -> i32 {
        self.color = v;
        0
    }
    fn save_fire_effect(&mut self, v: u32) -> i32 {
        self.write_ulong(v).code()
    }
    fn save_path(&mut self) -> i32 {
        0
    }
    fn save_last_map_position(&mut self, v: Ge3DPoint) -> i32 {
        self.map = v;
        0
    }
}
fn records() -> (EeUnitsRtsUnitFields, EeUnitsUnitFields, EeUnitsComplexUnitFields) {
    let rts = EeUnitsRtsUnitFields {
        tile_xy: Some([40, 41]),
        unit_id: 0x0300_0102,
        is_queued_for_delete: true,
        is_valid: true,
        ..Default::default()
    };
    let unit = EeUnitsUnitFields {
        resource_type: ResourceType::FOOD,
        hit_points: 50,
        resource_amount: 300,
        ..Default::default()
    };
    let cx = EeUnitsComplexUnitFields {
        conversion_effect: EeUnitsEffectHandle { value: 9 },
        heal_effect: EeUnitsEffectHandle { value: 10 },
        fire_effect: EeUnitsEffectHandle { value: 11 },
        color: GeColor { red: 0.25, green: 0.5, blue: 0.75 },
        u0dc: U2DPointFloat { x: 5., y: -2. },
        projectile_start: Ge3DPoint { x: 7., ..Default::default() },
        last_map_position: Ge3DPoint { y: 8., ..Default::default() },
        angular_velocity: GeOrientation { roll: -1., ..Default::default() },
        orientation: GeOrientation { pitch: 1., ..Default::default() },
        height: 1.25,
        velocity: 3.5,
        f220: 6.25,
        current_research: None,
        animation: 7,
        facing: 3,
        launch_yaw: 0.5,
        exiting_unit_id: -1,
        reload_timer: 250,
        rotting_away_time: 9,
        heal_search_timer: 0.75,
        ammunition: 4,
        times_updated: 1234,
        conversion_start_time: 77,
        collision_state: 0x102,
        is_commandable: true,
        is_built: true,
        opacity: 0.5,
        is_cloaked: true,
        num_area_effects: 2,
        garrison_population: 5,
        is_paid_for: true,
        gate_direction: 1,
        open_fraction: 0.25,
        growth: 2.0,
        num_attackers: 3,
        power_regen_timer: 600,
        is_cloakable: true,
        initial_contact_location: ee_base::math::types::Ge3DPoint { x: 1.25, y: -2.5, z: 3.75 },
        initial_contact_heading: 1.5,
        experience: 12,
        is_foundation: true,
        formation_rank: 2,
        water_state: 1,
        cloaked: 15,
        camouflage_timer: 8,
        is_special_attack: true,
        disabled_reason: Some(crate::ids::CalamityId::new(4)),
        planet_id: 3,
        sight: 1.0,
        u32c: 99,
        last_hit_points: 25,
        flight_time: 0,
        power: 50,
        ..Default::default()
    };
    (rts, unit, cx)
}

// The last version before the live-state extension. These tests isolate the base record.
const BASE: SaveVersion = SaveVersion::minor(253);

fn saved(version: SaveVersion) -> File {
    let (rts, unit, cx) = records();
    let mut f = File::default();
    assert_eq!(unit_save(&mut f, &rts, &unit, version), 0);
    assert_eq!(complex_save_rest(&mut f, &cx, version), 0);
    f.log.clear();
    f
}

#[test]
fn the_turn_order_keeps_its_number_and_no_other_number_loads() {
    let save = |order| {
        let (_, _, mut cx) = records();
        cx.current_physics_order = order;
        let mut file = File::default();
        assert_eq!(complex_save_rest(&mut file, &cx, BASE), 0);
        file.data
    };
    let load = |data: &std::collections::VecDeque<(i64, u32, u8)>| {
        let mut file = File { data: data.clone(), ..File::default() };
        let mut loaded = EeUnitsComplexUnitFields::default();
        let status = complex_load_rest(&mut file, &mut loaded, BASE, 0, None, &mut crate::World::new());
        (status, loaded.current_physics_order, file.data.len())
    };
    let left = save(TurnOrder::Left);
    let place = left.iter().zip(&save(TurnOrder::Ahead)).position(|(a, b)| a != b).unwrap();
    for (number, order) in [(0, TurnOrder::Left), (1, TurnOrder::Right), (5, TurnOrder::Ahead)] {
        let mut data = left.clone();
        data[place].0 = number;
        assert_eq!(save(order), data);
        assert_eq!(load(&data), (0, order, 0));
    }
    for number in [2, 3, 4, 6, i64::from(u32::MAX)] {
        let mut data = left.clone();
        data[place].0 = number;
        assert_ne!(load(&data).0, 0, "{number}");
    }
}

#[test]
fn collision_push_deadline_round_trips_only_in_new_saves() {
    for (minor, expected) in [(287, 0), (288, 2_860_500)] {
        let version = SaveVersion::minor(minor);
        let (_, _, mut cx) = records();
        cx.push_immune_until = 2_860_500;
        let mut file = File::default();
        assert_eq!(complex_save_rest(&mut file, &cx, version), 0);
        let mut loaded = EeUnitsComplexUnitFields { push_immune_until: 99, ..Default::default() };
        let mut world = crate::World::new();
        assert_eq!(complex_load_rest(&mut file, &mut loaded, version, 0, None, &mut world), 0);
        crate::units::dop_load::live_state(&mut file, true, Vec::new()).unwrap();
        assert_eq!(loaded.push_immune_until, expected);
        assert!(file.data.is_empty());
    }
}

#[test]
fn the_roll_pack_and_shift_marks_round_trip_only_in_new_saves() {
    for (minor, kept) in [(296, false), (297, true)] {
        let version = SaveVersion::minor(minor);
        let (_, _, mut cx) = records();
        (cx.roll, cx.is_packed, cx.has_shift_queued_build) = (-0.15, true, true);
        let mut file = File::default();
        assert_eq!(complex_save_rest(&mut file, &cx, version), 0);
        let mut loaded = EeUnitsComplexUnitFields::default();
        let mut world = crate::World::new();
        assert_eq!(complex_load_rest(&mut file, &mut loaded, version, 0, None, &mut world), 0);
        crate::units::dop_load::live_state(&mut file, true, Vec::new()).unwrap();
        let expected = if kept { (-0.15, true, true) } else { (0.0, false, false) };
        assert_eq!((loaded.roll, loaded.is_packed, loaded.has_shift_queued_build), expected);
        assert!(file.data.is_empty());
    }
}

#[test]
fn a_blocking_unit_is_deferred_until_rosters_are_available() {
    for minor in [290, 291] {
        let version = SaveVersion::minor(minor);
        let (_, _, cx) = records();
        let mut file = File::default();
        assert_eq!(complex_save_rest(&mut file, &cx, version), 0);
        let mut loaded = EeUnitsComplexUnitFields::default();
        let mut world = crate::World::new();
        assert_eq!(complex_load_rest(&mut file, &mut loaded, version, 0, None, &mut world), 0);
        crate::units::dop_load::live_state(&mut file, true, Vec::new()).unwrap();
        let unit = file.loaded.unwrap();
        assert_eq!(unit.complex.blocking_unit, None);
        let saved = unit.pending_load_refs().unwrap().blocking_unit;
        assert_eq!(saved.map(crate::ids::SavedUnitId::raw), (minor == 291).then_some(0x0200_00ed));
        assert!(file.data.is_empty());
    }
}

#[test]
fn a_load_reads_back_what_the_save_wrote() {
    let sim_world = &mut crate::World::new();
    let mut f = saved(BASE);
    let (rts, _, cx) = records();
    let mut r2 = EeUnitsRtsUnitFields { is_editor_selected: true, ..Default::default() };
    let mut u2 = EeUnitsUnitFields::default();
    let mut c2 = EeUnitsComplexUnitFields::default();
    let base = unit_load(&mut f, &mut r2, &mut u2);
    assert_eq!(base, 0);
    assert_eq!(complex_load_rest(&mut f, &mut c2, BASE, base, None, sim_world), 0);
    assert_eq!(r2, EeUnitsRtsUnitFields { is_editor_selected: false, ..rts });
    assert_eq!((u2.resource_type, u2.resource_amount), (ResourceType::FOOD, 300));
    // the fractions' bits wait in the longs for FinishLoad: 50 / 100, 25 / 100, 50 / 100; a zero flight time 0
    assert_eq!(u2.hit_points as u32, 0.5f32.to_bits());
    assert_eq!(c2.last_hit_points as u32, 0.25f32.to_bits());
    assert_eq!(c2.power as u32, 0.5f32.to_bits());
    assert_eq!(c2.flight_time, 0);
    // every other saved member is back (the running state's exact counters are the C++ live section's)
    let expect = EeUnitsComplexUnitFields {
        last_hit_points: c2.last_hit_points,
        power: c2.power,
        initial_contact_heading: cx.initial_contact_heading,
        ..cx
    };
    assert_eq!(c2, expect);
    let u = f.loaded.as_ref().unwrap();
    let pending = u.pending_load_refs().unwrap();
    assert_eq!((pending.patrol_group, pending.last_resource), (502, 515));
    assert_eq!(crate::ids::HerdHandle::opt_raw(u.complex.herd), 512);
    assert!(f.data.is_empty());
    assert_eq!(f.sections, ["waypoints", "goals", "map"]);
}

#[test]
fn a_failed_read_goes_on_at_the_original_labels() {
    let sim_world = &mut crate::World::new();
    // the height fails: on at LoadFlags (the conversion start time is the next read), whose reads then run dry
    let full = saved(BASE);
    // the reads before the height: the base unit's 6 and the unit's 4, the three queues' counts, the firing flag, the scale, the frame, the
    // collision tile's 2, the launcher class, the 5 part ids, the action and the turret count
    let height_at = 6 + 4 + 3 + 3 + 2 + 1 + 5 + 2 + 1;
    let mut f = File { data: full.data.clone(), fail_at: Some(height_at), ..Default::default() };
    let mut r2 = EeUnitsRtsUnitFields::default();
    let mut u2 = EeUnitsUnitFields::default();
    let mut c2 = EeUnitsComplexUnitFields::default();
    let base = unit_load(&mut f, &mut r2, &mut u2);
    complex_load_rest(&mut f, &mut c2, BASE, base, None, sim_world);
    // On height failure, the flags tail starts with conversion time.
    assert_eq!(f.log[height_at], "u32");
    assert_eq!(c2.velocity, 0.0);
    // EEUnit::Load failing: straight to LoadFinalVersions (no section)
    let mut f = File::default();
    let mut c3 = EeUnitsComplexUnitFields { is_special_attack: true, sight: 2.0, ..Default::default() };
    let old = SaveVersion::minor(0xe0);
    assert_eq!(complex_load_rest(&mut f, &mut c3, old, 7, None, sim_world), 7);
    assert!(f.log.is_empty());
    assert!(!c3.is_special_attack && c3.sight == 0.0 && c3.planet_id == 0);
}

#[test]
fn old_saves_take_their_eras_reads() {
    let sim_world = &mut crate::World::new();
    // 0x1b: the legacy flags instead of the opacity and the cloak; none of the late versions' reads
    let old = SaveVersion::minor(0x1b);
    let mut f = File::default();
    for _ in 0..400 {
        f.data.push_back((1, 0, 1));
    }
    let mut c = EeUnitsComplexUnitFields { opacity: 0.5, formation_rank: 9, ..Default::default() };
    assert_eq!(complex_load_rest(&mut f, &mut c, old, 0, None, sim_world), 0);
    assert_eq!(c.opacity, 0.5);
    assert_eq!(c.formation_rank, 9);
    assert!(!c.is_cloaked && !c.is_foundation);
    assert!(!f.sections.contains(&"map"));
    // the RTS part up to 0.6 reads the same order as later (only its save differs)
    let mut f = saved(BASE);
    let mut r = EeUnitsRtsUnitFields::default();
    assert_eq!(rts_load(&mut f, &mut r), 0);
    assert_eq!((r.tile_xy, r.unit_id), (Some([40, 41]), 0x0300_0102));
}

/// a fraction's bits as a load leaves them in a `long` (its first four bytes)
fn held(fraction: f32) -> i32 {
    fraction.to_bits() as i32
}

#[test]
fn finish_load_turns_the_fractions_into_amounts() {
    let mut cx = crate::units::unit_fields::EeUnitsComplexUnitFields {
        last_hit_points: held(0.5),
        flight_time: held(0.0001),
        garrison_count: held(0.0),
        power: held(0.333_333_34),
        ..Default::default()
    };
    let input = EeUnitsFinishLoadIn { max_hit_points: 125, flight_time: 1000, garrison_capacity: 10, power: 300 };
    finish_fractions(&mut cx, &input);
    // 62.5 truncated; 0.1 truncated to 0, then 1 (not a zero fraction); 0 stays 0; 100.000_01 truncated
    assert_eq!((cx.last_hit_points, cx.flight_time, cx.garrison_count, cx.power), (62, 1, 0, 100));
}

#[test]
fn base_finish_load_waits_for_valid_class_and_player_stats() {
    use crate::ids::ClassId;
    use crate::units::step::UnitStep;
    use crate::world::{unit_class_upgrade::UnitClassUpgrade, Unit, UnitClass};
    let mut world = crate::World::new();
    let class = ClassId::new(4);
    let mut unit = Box::new(Unit::new(true));
    unit.unit.unit_class = Some(class);
    unit.unit.hit_points = held(0.5);
    let (id, handle) = world.units_mut().insert(unit, true);
    let stats = world.register_upgrade(UnitClassUpgrade::new(Some(class)));
    world.upgrade_mut(stats).unwrap().fields.max_hit_points = 125;
    world.units_mut().get_mut(id).unwrap().unit.stats = Some(stats);
    UnitStep::new(&mut world, handle, false).finish_load();
    assert_eq!(world.units().get(id).unwrap().unit.hit_points, held(0.5));
    world.unit_classes_mut().insert(class, UnitClass::new());
    world.units_mut().get_mut(id).unwrap().unit.stats = None;
    UnitStep::new(&mut world, handle, false).finish_load();
    assert_eq!(world.units().get(id).unwrap().unit.hit_points, held(0.5));
    world.units_mut().get_mut(id).unwrap().unit.stats = Some(stats);
    UnitStep::new(&mut world, handle, false).finish_load();
    assert_eq!(world.units().get(id).unwrap().unit.hit_points, 63);
}

#[test]
fn finish_load_rounds_the_units_hit_points() {
    let mut u = crate::units::unit_fields::EeUnitsUnitFields { hit_points: held(0.5), ..Default::default() };
    finish_hit_points(&mut u, 125);
    // 62.500_01 rounds to 63 (the truncating four give 62)
    assert_eq!(u.hit_points, 63);
    let mut u = crate::units::unit_fields::EeUnitsUnitFields { hit_points: held(0.001), ..Default::default() };
    finish_hit_points(&mut u, 100);
    assert_eq!(u.hit_points, 1);
}

#[test]
fn rts_load_normalizes_noncanonical_flag_bytes_before_views_read_them() {
    let mut f = File::default();
    f.data.extend([0, 0, 0, 2, 0, 255].map(|b| (0, 0, b)));
    let mut r = EeUnitsRtsUnitFields::default();
    assert_eq!(rts_load(&mut f, &mut r), 0);
    assert!(r.is_queued_for_delete);
    assert!(!r.is_editor_selected);
    assert!(r.is_valid);
}

/// Supply a hand-edited save to the real loader before passing the flag to
/// view fixtures. Writing a noncanonical byte into a Rust bool is invalid.
pub(crate) fn loaded_built_flag(true_byte: u8, sim_world: &mut crate::World) -> bool {
    let mut file = saved(BASE);
    for (_, _, byte) in &mut file.data {
        if *byte == 1 {
            *byte = true_byte;
        }
    }
    let mut rts = EeUnitsRtsUnitFields::default();
    let mut unit = EeUnitsUnitFields::default();
    let mut complex = EeUnitsComplexUnitFields::default();
    let base = unit_load(&mut file, &mut rts, &mut unit);
    assert_eq!(base, 0);
    assert_eq!(complex_load_rest(&mut file, &mut complex, BASE, base, None, sim_world), 0);
    complex.is_built
}

#[test]
fn path_marker_partial_reads_and_early_failure() {
    let mut f = File::default();
    f.data.push_back((0, 0, 1));
    assert_eq!(pending_path(&mut f, |_| (0, [1, 2])), (0, None));
    f.data.push_back((0, 0, 0));
    assert_eq!(pending_path(&mut f, |_| (4, [7, 0])), (4, Some([7, 0])));
    assert_eq!(pending_path(&mut f, |_| panic!("tile after short read")), (1, Some([0, 0])));
}
#[test]
fn queue_load_stops_before_overflow_after_failure() {
    let mut f = File::default();
    f.data.push_back((3, 0, 0));
    let mut world = crate::World::new();
    let (_, unit) = world.units_mut().insert(Box::new(Unit::new(true)), false);
    let u = world.units_mut().get_by_handle_mut(unit).unwrap();
    for id in [0, 1] {
        u.push_owned_goal_queue(Box::new(EeUnitsGoalQueue {
            unit: Some(unit),
            goals: vec![GoalId::tagged(id)],
            ..Default::default()
        }));
    }
    let mut steps = Vec::new();
    let status = load_queues(
        &mut f,
        &mut world,
        |_, step, world| {
            steps.push(step.next);
            step.apply(world, unit)
        },
        |_, queue, _sim_world| {
            let q = queue.expect("no overflow reads after failure");
            q.goals.push(Some(GoalId::fixture(9)));
            if q.goals[0] == Some(GoalId::fixture(1)) {
                5
            } else {
                0
            }
        },
    );
    assert_eq!(status, 5);
    assert_eq!(steps, [Some(0), Some(1), None]);
    let u = world.units().get_by_handle(unit).unwrap();
    assert_eq!(u.owned_goal_queue(0).unwrap().goals, [None, GoalId::tagged(9)]);
    assert_eq!(u.owned_goal_queue(1).unwrap().goals, [1, 9].map(GoalId::tagged));
}
#[test]
fn scenario_scale_and_action_resolution() {
    assert_eq!(saved_scale(2.0, true, || Some(1.25)), 1.25);
    assert_eq!(saved_scale(2.0, false, || panic!("no class needed")), 2.0);
    assert_eq!(saved_scale(0.0, false, || None), 1.0);
    assert_eq!(saved_action(0, |id| id == EEUnitActionID::kActionInvalid), Some(EEUnitActionID::kActionIdle));
    assert_eq!(saved_action(5000, |_| false), None);
    assert_eq!(saved_action(1006, |_| true), Some(EEUnitActionID::kActionFly));
    assert_eq!(saved_action(7, |_| true), None, "no action has this number");
}
fn unit_at_depth(depth: crate::units::kinds::ObjectKind) -> Box<Unit> {
    let mut unit = Box::new(Unit::new(depth.is_complex()));
    unit.rts.object_kind = depth;
    unit
}

#[test]
fn arena_load_preserves_fields_across_complex_callbacks() {
    let sim_world = &mut crate::World::new();
    let h = crate::world::game_hooks::with_world_mut(|world| {
        world.units_mut().insert(unit_at_depth(crate::units::kinds::ObjectKind::ComplexUnit), false).1
    });
    let mut f = saved(BASE);
    assert_eq!(load_with(&mut f, &mut crate::units::eu_more::Game, h, BASE, sim_world), 0);
    assert_eq!(
        crate::units::rec::with_unit(h, |u| (u.rts.tile_or_far()[0], u.unit.resource_amount, u.complex.height)),
        Some((40, 300, 1.25))
    );
}

#[test]
fn queue_load_detaches_the_owner_and_distinguishes_an_extra_section() {
    let mut world = crate::World::new();
    let (_, unit) = world.units_mut().insert(Box::new(Unit::new(true)), false);
    let u = world.units_mut().get_by_handle_mut(unit).unwrap();
    u.push_owned_goal_queue(Box::new(EeUnitsGoalQueue {
        unit: Some(unit),
        goals: vec![Some(GoalId::fixture(57)), Some(GoalId::fixture(91))],
        ..Default::default()
    }));
    let old = TakeSavedQueue(0).apply(&mut world, unit).unwrap();
    assert_eq!(old.goals, [57, 91].map(GoalId::tagged));
    let current = world.units().get_by_handle(unit).unwrap().owned_goal_queue(0).unwrap();
    assert!(current.goals.is_empty());
    assert_eq!(current.unit, Some(unit));
    assert!(TakeSavedQueue(1).apply(&mut world, unit).is_none());
    assert!(TakeSavedQueue(0).apply(&mut world, UnitHandle::fixture(0xffff_0000)).is_none());
}

#[test]
fn base_fields_share_one_edit_and_stop_at_each_short_read() {
    let sim_world = &mut crate::World::new();
    struct Header {
        world: crate::World,
        visits: usize,
    }
    impl crate::units::eu_more::UnitRecords for Header {
        fn records<R>(&mut self, load: impl FnOnce(&mut crate::World) -> R, _sim_world: &mut crate::World) -> R {
            self.visits += 1;
            load(&mut self.world)
        }
    }

    for failure in 1..=10 {
        let mut stream = saved(BASE);
        stream.fail_at = Some(failure);
        let mut arena = Header { world: crate::World::new(), visits: 0 };
        let mut unit = unit_at_depth(crate::units::kinds::ObjectKind::Unit);
        unit.rts.is_editor_selected = true;
        unit.unit.hit_points = 91;
        unit.unit.resource_amount = 43;
        let (id, handle) = arena.world.units_mut().insert(unit, false);
        let status = load_with(&mut stream, &mut arena, handle, BASE, sim_world);
        assert_eq!((status, stream.reads, arena.visits), (1, failure, 1));
        assert!(arena.world.fixups.is_empty());
        let unit = arena.world.units().get(id).unwrap();
        assert_eq!(unit.rts.is_editor_selected, failure < 5);
        let hp = match failure {
            1..=7 => 91,
            8 => 0,
            _ => held(0.5),
        };
        assert_eq!(unit.unit.hit_points, hp);
        assert_eq!(unit.unit.resource_amount, if failure <= 9 { 43 } else { 300 });
    }
}

#[test]
fn load_depth_edits_only_the_requested_blocks_in_the_supplied_arena() {
    let sim_world = &mut crate::World::new();
    for depth in [
        crate::units::kinds::ObjectKind::RtsUnit,
        crate::units::kinds::ObjectKind::Unit,
        crate::units::kinds::ObjectKind::ComplexUnit,
    ] {
        let mut world = crate::World::new();
        let (id, handle) = world.units_mut().insert(unit_at_depth(depth), false);
        let before = world.units().get(id).unwrap();
        let (amount, height) = (before.unit.resource_amount, before.complex.height);
        let mut file = saved(BASE);
        assert_eq!(load_with(&mut file, &mut world, handle, BASE, sim_world), 0);
        let after = world.units().get(id).unwrap();
        assert_eq!(after.rts.tile_or_far()[0], 40);
        assert_eq!(after.unit.resource_amount, if depth.is_unit() { 300 } else { amount });
        assert_eq!(after.complex.height, if depth.is_complex() { 1.25 } else { height });
    }
}

#[test]
fn truncated_contact_keeps_unread_coordinates_in_the_target_arena() {
    let sim_world = &mut crate::World::new();
    let mut file = saved(BASE);
    let floats: Vec<_> = file.data.iter().map(|&(_, bits, _)| bits).collect();
    let contact = [1.25_f32, -2.5, 3.75].map(f32::to_bits);
    let start = floats.windows(3).position(|values| values == contact).expect("saved contact");
    file.data.truncate(start + 1);

    let mut world = crate::World::new();
    let mut unit = unit_at_depth(crate::units::kinds::ObjectKind::ComplexUnit);
    unit.complex.initial_contact_location = Ge3DPoint { x: 9., y: 8., z: 7. };
    let (id, handle) = world.units_mut().insert(unit, false);
    assert_ne!(load_with(&mut file, &mut world, handle, BASE, sim_world), 0);
    let location = world.units().get(id).unwrap().complex.initial_contact_location;
    assert_eq!(location, Ge3DPoint { x: 1.25, y: 8., z: 7. });
}

#[test]
fn unit_writer_and_reader_consume_the_same_extensions_at_each_boundary() {
    let mut sim_world = crate::World::new();
    for minor in [253, 254, 255, 256, 257, 280, 287, 288, 290, 291, 296, 297, 304] {
        let version = SaveVersion::minor(minor);
        let mut world = crate::World::new();
        let (_, handle) = world.units_mut().insert(unit_at_depth(crate::units::kinds::ObjectKind::ComplexUnit), false);
        let mut file = saved(version);
        file.data.push_back((111_222, 0, 0));
        assert_eq!(load_with(&mut file, &mut world, handle, version, &mut sim_world), 0, "0.{minor}");
        assert_eq!(file.data.pop_front(), Some((111_222, 0, 0)), "0.{minor}");
        assert!(file.data.is_empty(), "0.{minor}");
    }
}

#[test]
fn live_contacts_are_staged_only_after_the_last_id_is_read() {
    let sim_world = &mut crate::World::new();
    for complete in [false, true] {
        let mut world = crate::World::new();
        let (_, handle) = world.units_mut().insert(unit_at_depth(crate::units::kinds::ObjectKind::ComplexUnit), false);
        let mut file = saved(BASE);
        // Five floats, three counters, empty attacker and path lists, seven running counters.
        file.data.extend([(0, 0, 0); 17]);
        file.data.extend([(2, 0, 0), (71, 0, 0)]);
        if complete {
            file.data.push_back((72, 0, 0));
        }
        let version = SaveVersion::minor(280);
        let status = load_with(&mut file, &mut world, handle, version, sim_world);
        assert_eq!(status == 0, complete);
        assert!(file.data.is_empty());
        if complete {
            assert!(!world.fixups.is_empty());
            let id = world.units().get_by_handle(handle).unwrap().rts.unit_id;
            assert_eq!(world.dop_contacts_loaded, [(handle, id, vec![71, 72])]);
        } else {
            assert!(world.fixups.is_empty());
            assert!(world.dop_contacts_loaded.is_empty());
        }
    }
}

#[test]
fn turret_load_keeps_decoded_angles_and_zeroes_unread_slots() {
    let mut file = File::default();
    file.write_float(-3.25).unwrap();
    let mut cx = EeUnitsComplexUnitFields { turret_angles: vec![7., 8., 9.], ..Default::default() };
    assert_eq!(load_turrets(&mut file, &mut cx, 3), 1);
    assert_eq!(cx.num_turret_angles, 3);
    assert_eq!(cx.turret_angles, [-3.25, 0., 0.]);
    assert_eq!(file.reads, 2);
    assert_eq!(load_turrets(&mut file, &mut cx, 0), 0);
    assert_eq!(cx.num_turret_angles, 0);
    assert!(cx.turret_angles.is_empty());
}

#[test]
fn short_effect_read_seeds_from_the_record_after_reentry() {
    let sim_world = &mut crate::World::new();
    struct Reader {
        unit: UnitHandle,
        first: bool,
    }
    impl SaveIo for Reader {
        fn transfer(&mut self, field: crate::units::save_prim::Primitive<'_>) -> ee_base::fs::Result<()> {
            let crate::units::save_prim::Primitive::ReadU32(value) = field else { unreachable!() };
            if self.first {
                self.first = false;
                crate::units::rec::with_unit_mut(self.unit, |u| u.complex.heal_effect.value = 0xabcd_1234).unwrap();
                *value = 72;
                Ok(())
            } else {
                assert_eq!(crate::units::rec::with_unit(self.unit, |u| u.complex.conversion_effect.value), Some(72));
                *value = (*value & 0xffff_0000) | 19;
                ee_base::fs::Error::check(4)
            }
        }
    }
    let handle = crate::world::game_hooks::with_world_mut(|w| w.units_mut().insert(Box::new(Unit::new(true)), false).1);
    let mut records = crate::units::eu_more::Game;
    let mut cx = ArenaUnit { records: &mut records, handle };
    assert_eq!(load_effects(&mut Reader { unit: handle, first: true }, &mut cx, sim_world), 4);
    assert_eq!(crate::units::rec::with_unit(handle, |u| u.complex.heal_effect.value), Some(0xabcd_0013));
}

#[test]
fn pose_short_reads_keep_the_carried_link_but_reset_the_action_word() {
    let sim_world = &mut crate::World::new();
    fn read(words: &[i64], sim_world: &mut crate::World) -> SavedPose {
        let mut f = File::default();
        f.data.extend(words.iter().map(|&word| (word, 0, 0)));
        let mut rd = R { host: &mut f, value: 13, fraction: 0., flag: 0, state: 0, minor: BASE.minor };
        let (status, pose) = read_pose(&mut rd, &mut EeUnitsComplexUnitFields::default(), 2., sim_world);
        assert_eq!(status, 1);
        pose
    }
    let mut world = crate::World::new();
    let (_, unit) = world.units_mut().insert(Box::new(Unit::new(true)), false);
    let u = world.units_mut().get_by_handle_mut(unit).unwrap();
    u.pending_load_refs_mut().next_part = 555;
    let pose = read(&[7, -2, 3, 0, 42], sim_world);
    assert_eq!(pose.action, None);
    let target = PoseTarget { unit, source: LoadSource::SavedGame, version: SaveVersion::CURRENT };
    assert_eq!(pose.apply(&mut world, target), None);
    let u = world.units().get_by_handle(unit).unwrap();
    assert_eq!((u.physical_model.scale, u.physical_model.frame), (2., 7));
    assert_eq!((u.complex.collision_tile.x, u.complex.collision_tile.y), (-2, 3));
    let links = u.pending_load_refs().unwrap();
    assert_eq!((links.patrol_group, links.previous_part, links.next_part), (42, 42, 555));

    assert_eq!(read(&[7, -2, 3, 0, 42, 43, 44, 45, 46], sim_world).action, Some(0));
    let failed_frame = read(&[], sim_world);
    assert_eq!(failed_frame.frame, 13);
    assert_eq!(failed_frame.collision, None);
}

#[test]
fn only_a_running_game_marks_an_explicitly_empty_command() {
    use crate::units::kinds::ObjectKind;
    use LoadSource::{SavedGame, Scenario};

    for (source, version, action, idle) in [
        (SavedGame, SaveVersion::minor(256), 0, false),
        (SavedGame, SaveVersion::CURRENT, 0, false),
        (SavedGame, SaveVersion::minor(255), 0, true),
        (Scenario, SaveVersion::CURRENT, 0, true),
        (SavedGame, SaveVersion::CURRENT, 7, true),
    ] {
        let mut world = crate::World::new();
        let mut record = Box::new(Unit::new(true));
        record.rts.object_kind = ObjectKind::ComplexUnit;
        record.unit.unit_class = Some(crate::ids::ClassId::new(1));
        let (_, unit) = world.units_mut().insert(record, true);
        let pose =
            SavedPose { scale: 1., frame: 0, collision: None, launcher: None, links: [None; 5], action: Some(action) };
        assert_eq!(pose.apply(&mut world, PoseTarget { unit, source, version }), None);
        let saved = world.units().get_by_handle(unit).unwrap().pending_load_refs();
        assert_eq!(saved.is_some_and(|refs| refs.no_command), !idle, "{source:?} {version:?} {action}");
    }
}
