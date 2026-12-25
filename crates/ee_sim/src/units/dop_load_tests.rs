use super::*;
use crate::units::save_prim::Primitive;
use crate::world::Unit;

#[derive(Default)]
struct File {
    data: std::collections::VecDeque<i64>,
    floats: std::collections::VecDeque<f32>,
    unit: Option<Box<Unit>>,
    reads: Vec<char>,
    nested: Option<Box<File>>,
}
impl File {
    fn unit(&mut self) -> &mut Unit {
        self.unit.get_or_insert_with(|| Box::new(Unit::new(true)))
    }
}
impl SaveIo for File {
    fn transfer(&mut self, field: Primitive<'_>) -> ee_base::fs::Result<()> {
        let value = match field {
            Primitive::ReadI32(v) => {
                self.reads.push('i');
                self.data.pop_front().map(|x| *v = x as i32)
            }
            Primitive::ReadU32(v) => {
                self.reads.push('u');
                if let Some(inner) = self.nested.as_deref_mut() {
                    let (status, queue) = build_queue(inner, 0xf8);
                    assert_eq!(status, 0);
                    inner.unit().complex.build_queue = queue;
                }
                self.data.pop_front().map(|x| *v = x as u32)
            }
            Primitive::ReadF32(v) => self.floats.pop_front().map(|x| *v = x),
            _ => panic!("unexpected field {field:?}"),
        };
        value.ok_or(ee_base::fs::Error::Native)
    }
}
impl Restore for File {
    fn edit(&mut self, edit: UnitEdit, _sim_world: &mut crate::World) {
        edit.apply(self.unit());
    }
}

#[test]
fn build_flags_are_local_to_each_load_and_absent_before_0xf8() {
    let mut f = File {
        data: [1, 44, -1].into(),
        nested: Some(Box::new(File { data: [1, 33, 7].into(), ..Default::default() })),
        ..Default::default()
    };
    let entry = |tech, flag| EeUnitsProductionEntry { technology: tech, flag };
    assert_eq!(build_queue(&mut f, 0xf8), (0, vec![entry(TechnologyId::new(44), -1)]));
    assert_eq!(f.nested.as_mut().unwrap().unit().complex.build_queue, [entry(TechnologyId::new(33), 7)]);
    assert_eq!(f.reads, ['i', 'i', 'u']);
    f.data = [2, 10, 11].into();
    assert_eq!(build_queue(&mut f, 0xf7), (0, vec![entry(TechnologyId::new(10), 0), entry(TechnologyId::new(11), 0)]));
    f.nested = None;
    f.data = [3, 10].into();
    assert_eq!(build_queue(&mut f, 0xf8), (1, vec![]));
    f.data = [2, 42, 3, 5].into();
    assert_eq!(build_queue(&mut f, 0xf8), (1, vec![entry(TechnologyId::new(42), 3)]));
}

#[test]
fn the_id_lists_carry_the_value_through() {
    let mut f = File { data: [2, 7, 8].into(), ..Default::default() };
    let mut value = 99;
    assert_eq!(ids(&mut f, &mut value), (0, vec![7, 8]));
    assert_eq!(value, 8);
    f.data = [2].into();
    assert_eq!(ids(&mut f, &mut value), (1, vec![]));
    assert_eq!(value, 8);
    f.data = [2, 12].into();
    assert_eq!(ids(&mut f, &mut value), (1, vec![12]));
    assert_eq!(value, 12);
}

#[test]
fn the_held_units_set_even_a_failed_read_and_leave_on_the_next() {
    let sim_world = &mut crate::World::new();
    let mut f = File { data: [3, 7].into(), ..Default::default() };
    let mut value = 4;
    assert_eq!(held_units(&mut f, &mut value, sim_world), (1, true));
    let ids = &f.unit().pending_load_refs().unwrap().held_units;
    assert_eq!(ids.len(), 3);
    assert_eq!(&ids[..2], &[7, 7]);
    f.data = [-1, 7].into();
    assert_eq!(held_units(&mut f, &mut value, sim_world), (1, true));
    f.data = [1].into();
    assert_eq!(held_units(&mut f, &mut value, sim_world), (1, false));
    assert_eq!(f.unit().pending_load_refs().unwrap().held_units, [7]);
}

#[test]
fn the_unit_variables_go_to_their_slots() {
    let sim_world = &mut crate::World::new();
    let mut f = File { data: [2, 30, 31].into(), ..Default::default() };
    f.unit().complex.unit_variables = vec![0, 0, 9];
    let mut state = 0;
    assert_eq!(unit_variables(&mut f, &mut state, sim_world), 0);
    assert_eq!(state, 31);
    assert_eq!(f.unit().complex.unit_variables, [30, 31, 9]);
    f.data = [4, 1, 2, 3, 4].into();
    assert_eq!(unit_variables(&mut f, &mut state, sim_world), 1);
    assert_eq!(f.unit().complex.unit_variables, [30, 31, 9]);
}

#[test]
fn the_live_state_returns_contacts_only_after_a_complete_read() {
    // next frame, AI state, trigger time, 1 attacker (6), 1 tile (2), then the running state's 7, 2 contacts
    let longs = [5, 6, 7, 1, 1, 2, 3, 4, 50, 60, 1, 8, 9, 100, 0, 3, 100000, 20, 0, 40, 2, 71, 72];
    let mut f = File { data: longs.into(), floats: [0.5, 1.0, 0.25, 0.75, 2.0].into(), ..Default::default() };
    let state = live_state(&mut f, true, vec![0.5]).unwrap();
    assert!(state.running);
    assert_eq!(state.frame, 100);
    assert_eq!(state.bounded_path_tiles, [(8, 9)]);
    assert!(f.data.is_empty() && f.floats.is_empty());
    assert_eq!(state.turret_angles, [0.5]);
    assert_eq!(state.contacts.as_deref(), Some(&[71u32, 72][..]));
    // No running state, no contacts.
    let mut f = File { data: [5, 6, 7, 0, 0].into(), floats: [0.0; 5].into(), ..Default::default() };
    assert_eq!(live_state(&mut f, false, vec![]).unwrap().contacts, None);
    // a failed read registers nothing
    let mut f = File { data: [5].into(), floats: [0.0; 5].into(), ..Default::default() };
    assert_eq!(live_state(&mut f, true, vec![]), Err(1));
}

#[test]
fn the_live_state_is_put_back_on_the_world_unit_only() {
    use crate::units::rec::with_unit_in;
    use crate::world::{
        game_hooks::{GameWorld, TestOwner},
        Unit,
    };
    let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(crate::World::new()));
    let unit = owner.update(|w| {
        let mut u = Box::new(Unit::new(true));
        u.complex.turret_angles = vec![3., 4.];
        w.units_mut().insert(u, false).1
    });
    let mut s = EeUnitsLiveState {
        contacts: None,
        animation_fraction: 0.75,
        next_frame: -1,
        collision_radius: 2.5,
        push_velocity_x: -1.,
        push_velocity_y: 0.5,
        f24c: 7.,
        ai_state: 7,
        next_trigger_time: 981,
        ignored_targets: vec![[1, 2, 3, 4, -1, 6]],
        bounded_path_tiles: vec![(5, -9)],
        running: true,
        frame: 33,
        flight_time: -5,
        rotting_away_time: 6,
        current_research: -2,
        last_hit_points: 321,
        garrison_count: 4,
        power: 11,
        turret_angles: vec![0.25, 0.75],
    };
    type Parts = Box<dyn FnOnce(&dyn GameWorld) -> usize + Send>;
    let restore = |current, state, parts: Parts| {
        let angles = owner.update(|w| live_apply(w, unit, current, state));
        if let Some(commit) = angles.and_then(|angles| angles.limit(parts(owner))) {
            owner.update(|w| commit.apply(w));
        }
    };
    restore(None, s.clone(), Box::new(|_| panic!("stale unit")));
    assert!(owner
        .update(|sim_world| with_unit_in(owner, unit, |u| u.complex.ignored_targets.is_empty(), sim_world))
        .unwrap());
    restore(
        Some(unit),
        s.clone(),
        Box::new(move |owner| {
            // Model lookup can re-enter after the scalar and list edits.
            owner
                .inspect(|world| with_unit_in(owner, unit, |u| assert_eq!(u.physical_model.frame, 33), world))
                .unwrap();
            1
        }),
    );
    owner
        .update(|sim_world| {
            with_unit_in(
                owner,
                unit,
                |u| {
                    let x = &u.complex;
                    assert_eq!((x.animation_fraction, x.next_frame, x.collision_radius), (0.75, -1, 2.5));
                    assert_eq!(
                        (x.push_velocity_x, x.push_velocity_y, x.f24c, x.ai_state, x.next_trigger_time),
                        (-1., 0.5, 7., 7, 981)
                    );
                    assert_eq!(
                        (
                            x.flight_time,
                            x.rotting_away_time,
                            x.current_research,
                            x.last_hit_points,
                            x.garrison_count,
                            x.power
                        ),
                        (-5, 6, Some(TechnologyId::new(-2)), 321, 4, 11)
                    );
                    let target = &x.ignored_targets[0];
                    assert_eq!(
                        (target.tile_x, target.tile_y, target.from_x, target.from_y, target.unit_id, target.time),
                        (1, 2, 3, 4, u32::MAX, 6)
                    );
                    assert_eq!(x.bounded_path_tiles, [EeUnitsTilePoint { x: 5, y: -9 }]);
                    assert_eq!(x.turret_angles, [0.25, 4.]);
                },
                sim_world,
            )
        })
        .unwrap();
    s.running = false;
    s.frame = 0;
    s.power = 0;
    s.ignored_targets.clear();
    s.bounded_path_tiles.clear();
    s.turret_angles.push(1.25);
    restore(Some(unit), s, Box::new(|_| 3));
    owner
        .update(|sim_world| {
            with_unit_in(
                owner,
                unit,
                |u| {
                    assert_eq!((u.physical_model.frame, u.complex.power), (33, 11));
                    assert!(u.complex.ignored_targets.is_empty() && u.complex.bounded_path_tiles.is_empty());
                    assert_eq!(u.complex.turret_angles, [0.25, 0.75]);
                },
                sim_world,
            )
        })
        .unwrap();
}

#[test]
fn model_lookup_can_replace_the_unit_before_angle_restoration() {
    use crate::world::Unit;
    let mut world = crate::World::new();
    let (old, unit) = world.units_mut().insert(Box::new(Unit::new(true)), false);
    let state = EeUnitsLiveState { turret_angles: vec![4.], ..Default::default() };
    let post = live_apply(&mut world, unit, Some(unit), state).unwrap();
    let mut old_record = world.units_mut().remove(old).unwrap();
    old_record.unit.complex.turret_angles = vec![8.];
    let (new, handle) = world.units_mut().insert(old_record.unit, false);
    assert_eq!(handle, unit);
    assert_ne!(new, old);
    let owner: &dyn crate::world::game_hooks::GameWorld =
        &crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
    owner.update(|w| post.limit(1).unwrap().apply(w));
    owner.inspect(|w| assert_eq!(w.units().get(new).unwrap().complex.turret_angles, [8.]));
}
