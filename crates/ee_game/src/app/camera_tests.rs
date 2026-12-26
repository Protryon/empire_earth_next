//! camera.rs over a mock world: the units by id, a flat terrain of 10 x 10 tiles at height 1, the switches, the keys.

use crate::app::camera::*;
use ee_base::math::types::{Ge3DLine, Ge3DPlane, Ge3DPoint, GeTransformation, GeVector};
use ee_render::view::camera_math::EdgePlanes;
use ee_sim::ids::SavedUnitId;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Default)]
struct Unit {
    alive: bool,
    on_map: bool,
    hidden: bool,
    container: Option<u32>,
    point: Ge3DPoint,
    location: Option<GeTransformation>,
    follow: Option<f32>,
}

#[derive(Default)]
struct World {
    units: BTreeMap<u32, Unit>,
    slots: [Option<SavedUnitId>; 2],
    refs: BTreeMap<u32, i32>,
    keys: Vec<EeAppCameraKey>,
    switches: CameraSwitches,
    clipping: Option<(f32, f32)>,
    log: Vec<String>,
}

const HAS_MAP: CameraSwitches =
    CameraSwitches { free: false, far_rear: false, cinematic: false, orthographic: false, has_map: true };

fn unit(id: u32) -> Option<SavedUnitId> {
    Some(SavedUnitId::new(id))
}

impl World {
    fn new() -> Self {
        World { switches: HAS_MAP, ..Default::default() }
    }
    fn add(&mut self, id: u32, point: Ge3DPoint) {
        self.units.insert(id, Unit { alive: true, on_map: true, point, ..Default::default() });
    }
}

impl CameraHost for World {
    fn unit(&mut self, slot: CameraSlot, _sim_world: &ee_sim::World) -> Option<SavedUnitId> {
        self.slots[slot as usize].filter(|id| self.units.contains_key(&id.raw()))
    }
    fn set_unit(&mut self, slot: CameraSlot, id: Option<SavedUnitId>) {
        self.slots[slot as usize] = id;
    }
    fn reference(&mut self, id: SavedUnitId, _sim_world: &mut ee_sim::World) {
        *self.refs.entry(id.raw()).or_default() += 1;
        self.log.push(format!("ref {}", id.raw()));
    }
    fn dereference(&mut self, id: SavedUnitId, _sim_world: &mut ee_sim::World) {
        *self.refs.entry(id.raw()).or_default() -= 1;
        self.log.push(format!("deref {}", id.raw()));
    }
    fn unit_state(&mut self, id: SavedUnitId, _sim_world: &ee_sim::World) -> Option<CameraUnit> {
        self.units.get(&id.raw()).map(|u| CameraUnit { alive: u.alive, on_map: u.on_map })
    }
    fn container(&mut self, id: SavedUnitId, _sim_world: &ee_sim::World) -> SavedUnitId {
        self.units.get(&id.raw()).and_then(|u| u.container).map_or(id, SavedUnitId::new)
    }
    fn unit_point(&mut self, id: SavedUnitId, _sim_world: &ee_sim::World) -> Ge3DPoint {
        self.units[&id.raw()].point
    }
    fn unit_location(&mut self, id: SavedUnitId, _sim_world: &ee_sim::World) -> Option<GeTransformation> {
        self.units[&id.raw()].location
    }
    fn follow_rate(&mut self, id: SavedUnitId, _sim_world: &ee_sim::World) -> Option<f32> {
        self.units.get(&id.raw()).and_then(|u| u.follow)
    }
    fn hidden(&mut self, id: SavedUnitId, _sim_world: &ee_sim::World) -> bool {
        self.units.get(&id.raw()).is_some_and(|u| u.hidden)
    }
    fn key_count(&mut self) -> usize {
        self.keys.len()
    }
    fn key(&mut self, index: usize) -> EeAppCameraKey {
        self.keys[index]
    }
    fn clear_keys(&mut self) {
        self.keys.clear();
    }
    fn switches(&mut self, _: &ee_sim::World) -> CameraSwitches {
        self.switches
    }
    fn world_transformation(&mut self, _: &ee_sim::World) -> GeTransformation {
        GeTransformation::IDENTITY
    }
    fn world_camera_yaw(&mut self, _: &ee_sim::World) -> f32 {
        0.25
    }
    fn valid_tile(&mut self, x: f32, y: f32, _sim_world: &ee_sim::World) -> bool {
        (0.0..10.0).contains(&x) && (0.0..10.0).contains(&y)
    }
    fn valid_point(&mut self, x: f32, y: f32, sim_world: &ee_sim::World) -> bool {
        self.valid_tile(x, y, sim_world)
    }
    fn mesh_z(&mut self, _x: f32, _y: f32, _sim_world: &ee_sim::World) -> f32 {
        1.0
    }
    fn edge_planes(&mut self, _sim_world: &ee_sim::World) -> EdgePlanes {
        let plane =
            |px, py, nx, ny| Ge3DPlane { point: Ge3DPoint::new(px, py, 0.0), normal: GeVector::new(nx, ny, 0.0) };
        EdgePlanes {
            front: plane(0.0, 0.0, 0.0, 1.0),
            back: plane(0.0, 10.0, 0.0, -1.0),
            left: plane(0.0, 0.0, 1.0, 0.0),
            right: plane(10.0, 0.0, -1.0, 0.0),
        }
    }
    fn screen_line(&mut self, x: f32, y: f32) -> Ge3DLine {
        Ge3DLine { start: Ge3DPoint::new(x, y, 20.0), direction: GeVector::new(0.0, 1.0, -1.0) }
    }
    fn location_on_line(&mut self, line: &Ge3DLine, _sim_world: &ee_sim::World) -> Option<Ge3DPoint> {
        Some(Ge3DPoint::new(line.start.x, line.start.y, 1.0))
    }
    fn viewport(&mut self) -> (f32, f32, f32) {
        (5.0, 5.0, 1.0)
    }
    fn viewport_camera(&mut self) -> Ge3DPoint {
        Ge3DPoint::new(5.0, 5.0, 20.0)
    }
    fn front_clipping(&mut self) -> f32 {
        0.1
    }
    fn set_clipping(&mut self, front: f32, rear: f32) {
        self.clipping = Some((front, rear));
    }
}

#[test]
fn message_camera_turns_only_when_asked_to_face_the_subject() {
    let no_location = Ge3DPoint::new(-10000.0, 0.0, 0.0);
    for subject in [unit(0), unit(37), None] {
        let follow = EeAppCameraMove::for_message(subject, 13, false);
        assert_eq!(
            follow,
            EeAppCameraMove {
                unit_a: subject,
                location_a: no_location,
                flag_a: true,
                duration: 13.0,
                unit_b: None,
                location_b: no_location,
                flag_b: false,
                zoom: 0.1,
                turn_yaw: 0.0,
                turn_pitch: 0.0,
            }
        );
        let face = EeAppCameraMove::for_message(subject, 13, true);
        assert_eq!(face, EeAppCameraMove { unit_b: subject, turn_yaw: f32::from_bits(0x4049_0fdb), ..follow });
    }
}

#[test]
fn the_constructor_is_the_originals() {
    let c = EeAppCameraFields::default();
    assert_eq!((c.zoom, c.path_index, c.mode, c.target_point.x), (0.5, -1, 0, -10000.0));
    assert_eq!((c.start_view_turn.w, c.view, c.locked), (1.0, GeTransformation::IDENTITY, false));
    assert_eq!(std::mem::size_of::<EeAppCameraKey>(), 0xa4);
}

#[test]
fn set_location_follows_the_terrain_and_jumps_when_immediate() {
    let sim_world = &mut ee_sim::World::new();
    let mut c = EeAppCameraFields::default();
    let mut w = World::new();
    set_location(&mut c, &mut w, Ge3DPoint::new(3.0, 4.0, 9.0), true, true, sim_world);
    assert_eq!(c.end_focus, Ge3DPoint::new(3.0, 4.0, 1.4));
    assert_eq!(c.start_focus, c.end_focus);
    assert_eq!(c.fraction, 0.0);
    // off the map: the minimum height
    set_location(&mut c, &mut w, Ge3DPoint::new(30.0, 4.0, 9.0), false, true, sim_world);
    assert_eq!(c.end_focus.z, 0.4);
    assert_ne!(c.start_focus, c.end_focus);
    // a playing path refuses
    c.locked = true;
    set_location(&mut c, &mut w, Ge3DPoint::new(1.0, 1.0, 1.0), true, false, sim_world);
    assert_eq!(c.end_focus.x, 30.0);
}

#[test]
fn follow_references_the_unit_and_drops_the_old_one() {
    let sim_world = &mut ee_sim::World::new();
    let mut c = EeAppCameraFields::default();
    let mut w = World::new();
    w.add(7, Ge3DPoint::new(2.0, 2.0, 1.0));
    w.add(8, Ge3DPoint::new(6.0, 6.0, 1.0));
    follow(&mut c, &mut w, unit(7), false, 1.0, 0.0, 0.0, sim_world);
    assert_eq!(w.slots, [unit(7), None]);
    assert_eq!(c.end_focus, Ge3DPoint::new(2.0, 2.0, 1.0));
    follow(&mut c, &mut w, unit(8), true, 1.0, 0.0, 0.0, sim_world);
    assert_eq!(w.slots, [unit(8); 2]);
    assert!(c.follows_unit_b);
    assert_eq!((w.refs[&7], w.refs[&8]), (0, 2));
    // a hidden unit is refused
    w.units.get_mut(&7).unwrap().hidden = true;
    follow(&mut c, &mut w, unit(7), false, 1.0, 0.0, 0.0, sim_world);
    assert_eq!(w.slots, [unit(8); 2]);
}

#[test]
fn a_contained_unit_is_followed_through_its_container() {
    let sim_world = &mut ee_sim::World::new();
    let mut c = EeAppCameraFields::default();
    let mut w = World::new();
    w.add(3, Ge3DPoint::new(1.0, 1.0, 1.0));
    w.add(4, Ge3DPoint::new(5.0, 5.0, 1.0));
    w.units.get_mut(&3).unwrap().container = Some(4);
    follow(&mut c, &mut w, unit(3), false, 0.0, 0.0, 0.0, sim_world);
    assert_eq!(w.slots[0], unit(4));
    assert_eq!(c.end_focus, Ge3DPoint::new(5.0, 5.0, 1.0));
    // a zero duration jumps
    assert!(c.changed);
}

#[test]
fn update_drops_lost_units_and_steps_the_move() {
    let sim_world = &mut ee_sim::World::new();
    let mut c = EeAppCameraFields::default();
    let mut w = World::new();
    w.add(5, Ge3DPoint::new(4.0, 4.0, 1.0));
    follow(&mut c, &mut w, unit(5), false, 1.0, 0.0, 0.0, sim_world);
    let r = update(&mut c, &mut w, 0.01, sim_world);
    assert_eq!(r, CameraUpdate::View);
    assert!(c.fraction > 0.0 && c.fraction <= 1.0);
    w.units.get_mut(&5).unwrap().alive = false;
    update(&mut c, &mut w, 0.01, sim_world);
    assert_eq!(w.slots[0], None);
    assert_eq!(w.log.last().unwrap(), "deref 5");
    // no map: nothing more
    w.switches = CameraSwitches::default();
    assert_eq!(update(&mut c, &mut w, 0.01, sim_world), CameraUpdate::Same);
    // orthographic: the rectangle's size
    w.switches = CameraSwitches { orthographic: true, ..HAS_MAP };
    set_changed(&mut c);
    assert!(matches!(update(&mut c, &mut w, 0.01, sim_world), CameraUpdate::Flat(size) if size > 0.0));
}

#[test]
fn a_path_plays_its_keys_and_waits_out_each() {
    let sim_world = &mut ee_sim::World::new();
    let mut c = EeAppCameraFields::default();
    let mut w = World::new();
    for i in 0..2 {
        w.keys.push(EeAppCameraKey {
            focus: Ge3DPoint::new(i as f32 + 1.0, 1.0, 1.0),
            wait: 0.5,
            rate: 1.0,
            changed: true,
            ..Default::default()
        });
    }
    start_path(&mut c, &mut w, sim_world);
    assert!(c.locked);
    assert_eq!((c.path_index, c.end_focus.x), (0, 1.0));
    update(&mut c, &mut w, 0.1, sim_world); // the jump
    assert_eq!(c.fraction, 1.0);
    for _ in 0..6 {
        update(&mut c, &mut w, 0.1, sim_world);
    }
    assert_eq!((c.path_index, c.end_focus.x), (1, 2.0));
    // a locked camera refuses moves
    let before = c;
    scroll(&mut c, &mut w, 1.0, 0.0, sim_world);
    assert_eq!(c, before);
    for _ in 0..8 {
        update(&mut c, &mut w, 0.1, sim_world);
    }
    assert!(!c.locked);
    assert!(w.keys.is_empty());
}

#[test]
fn scroll_leaves_the_free_camera_and_stays_on_the_map() {
    let sim_world = &mut ee_sim::World::new();
    let mut c = EeAppCameraFields::default();
    let mut w = World::new();
    set_location(&mut c, &mut w, Ge3DPoint::new(9.5, 5.0, 0.0), true, true, sim_world);
    c.mode = 3;
    c.view.set_orientation(ee_base::math::transform::RotationOrder::Ypr, 1.0, -0.5, 0.0);
    scroll(&mut c, &mut w, 3.0, 0.0, sim_world);
    assert_eq!(c.mode, 0);
    assert!(c.end_focus.x <= 10.0 && c.end_focus.x >= 0.0);
    assert!(c.changed);
    // in a cinematic the free camera stays
    c.mode = 3;
    w.switches.cinematic = true;
    scroll(&mut c, &mut w, 0.5, 0.0, sim_world);
    assert_eq!(c.mode, 3);
}

#[test]
fn the_clipping_distances_reach_the_viewport() {
    let c = EeAppCameraFields::default();
    let mut w = World::new();
    let sim_world = ee_sim::World::new();
    set_clipping_distances(&c, &mut w, &sim_world);
    let (front, rear) = w.clipping.unwrap();
    assert!(front >= 0.1 && rear == 35.0);
    w.switches.orthographic = true;
    w.switches.free = true;
    set_clipping_distances(&c, &mut w, &sim_world);
    assert_eq!(w.clipping.unwrap(), (0.1, 85.0));
}

#[test]
fn revolve_and_rotate_turn_one_turn_each() {
    let sim_world = &mut ee_sim::World::new();
    let mut c = EeAppCameraFields::default();
    let mut w = World::new();
    revolve(&mut c, &mut w, 0.5, 0.0, sim_world);
    assert!(c.end_view_turn != c.end_offset_turn);
    let view = c.end_view_turn;
    rotate(&mut c, &mut w, 0.25, 0.0, sim_world);
    // the view turn is the same (through its matrix and back)
    assert!((c.end_view_turn.w - view.w).abs() < 1e-6 && (c.end_view_turn.z - view.z).abs() < 1e-6);
    assert!(c.end_offset_turn.w < 1.0);
}

#[test]
fn set_zoom_moves_the_offset_and_set_mode_keeps_the_zoom() {
    let sim_world = &mut ee_sim::World::new();
    let mut c = EeAppCameraFields::default();
    let mut w = World::new();
    set_zoom(&mut c, &mut w, 1.0, sim_world);
    assert!((c.end_offset.y - -20.5).abs() < 1e-5);
    w.switches.far_rear = true;
    set_mode(&mut c, &mut w, 1, sim_world);
    assert_eq!((c.mode, c.zoom), (1, 1.0));
    assert!((c.end_offset.y - -42.0).abs() < 1e-5);
    set_zoom(&mut c, &mut w, -0.5, sim_world);
    assert_eq!(c.end_offset.y, 0.1);
}

#[test]
fn dereference_callbacks_release_each_reference_once_even_when_changing_target() {
    let sim_world = &mut ee_sim::World::new();
    type DerefHook = Box<dyn FnOnce(&mut CallbackWorld, &mut ee_sim::World)>;
    struct CallbackWorld {
        inner: World,
        on_deref: Option<DerefHook>,
    }
    impl CameraHost for CallbackWorld {
        fn unit(&mut self, slot: CameraSlot, sim_world: &ee_sim::World) -> Option<SavedUnitId> {
            self.inner.unit(slot, sim_world)
        }
        fn set_unit(&mut self, slot: CameraSlot, id: Option<SavedUnitId>) {
            self.inner.set_unit(slot, id);
        }
        fn reference(&mut self, id: SavedUnitId, sim_world: &mut ee_sim::World) {
            self.inner.reference(id, sim_world);
        }
        fn dereference(&mut self, id: SavedUnitId, sim_world: &mut ee_sim::World) {
            self.inner.dereference(id, sim_world);
            if let Some(cb) = self.on_deref.take() {
                cb(self, sim_world);
            }
        }
        fn unit_state(&mut self, id: SavedUnitId, sim_world: &ee_sim::World) -> Option<CameraUnit> {
            self.inner.unit_state(id, sim_world)
        }
        fn container(&mut self, id: SavedUnitId, sim_world: &ee_sim::World) -> SavedUnitId {
            self.inner.container(id, sim_world)
        }
        fn unit_point(&mut self, id: SavedUnitId, sim_world: &ee_sim::World) -> Ge3DPoint {
            self.inner.unit_point(id, sim_world)
        }
        fn unit_location(&mut self, id: SavedUnitId, sim_world: &ee_sim::World) -> Option<GeTransformation> {
            self.inner.unit_location(id, sim_world)
        }
        fn follow_rate(&mut self, id: SavedUnitId, sim_world: &ee_sim::World) -> Option<f32> {
            self.inner.follow_rate(id, sim_world)
        }
        fn hidden(&mut self, id: SavedUnitId, sim_world: &ee_sim::World) -> bool {
            self.inner.hidden(id, sim_world)
        }
        fn key_count(&mut self) -> usize {
            self.inner.key_count()
        }
        fn key(&mut self, index: usize) -> EeAppCameraKey {
            self.inner.key(index)
        }
        fn clear_keys(&mut self) {
            self.inner.clear_keys();
        }
        fn switches(&mut self, sim_world: &ee_sim::World) -> CameraSwitches {
            self.inner.switches(sim_world)
        }
        fn world_transformation(&mut self, sim_world: &ee_sim::World) -> GeTransformation {
            self.inner.world_transformation(sim_world)
        }
        fn world_camera_yaw(&mut self, sim_world: &ee_sim::World) -> f32 {
            self.inner.world_camera_yaw(sim_world)
        }
        fn valid_tile(&mut self, x: f32, y: f32, sim_world: &ee_sim::World) -> bool {
            self.inner.valid_tile(x, y, sim_world)
        }
        fn valid_point(&mut self, x: f32, y: f32, sim_world: &ee_sim::World) -> bool {
            self.inner.valid_point(x, y, sim_world)
        }
        fn mesh_z(&mut self, x: f32, y: f32, sim_world: &ee_sim::World) -> f32 {
            self.inner.mesh_z(x, y, sim_world)
        }
        fn edge_planes(&mut self, sim_world: &ee_sim::World) -> EdgePlanes {
            self.inner.edge_planes(sim_world)
        }
        fn screen_line(&mut self, x: f32, y: f32) -> Ge3DLine {
            self.inner.screen_line(x, y)
        }
        fn location_on_line(&mut self, line: &Ge3DLine, sim_world: &ee_sim::World) -> Option<Ge3DPoint> {
            self.inner.location_on_line(line, sim_world)
        }
        fn viewport(&mut self) -> (f32, f32, f32) {
            self.inner.viewport()
        }
        fn viewport_camera(&mut self) -> Ge3DPoint {
            self.inner.viewport_camera()
        }
        fn front_clipping(&mut self) -> f32 {
            self.inner.front_clipping()
        }
        fn set_clipping(&mut self, front: f32, rear: f32) {
            self.inner.set_clipping(front, rear);
        }
    }

    let mut c = EeAppCameraFields::default();
    let mut w = CallbackWorld { inner: World::new(), on_deref: None };
    w.inner.add(1, Ge3DPoint::new(1.0, 1.0, 1.0));
    w.inner.add(2, Ge3DPoint::new(3.0, 3.0, 1.0));
    w.inner.add(3, Ge3DPoint::new(5.0, 5.0, 1.0));

    // Reentrant clear + follow during clear_unit_a keeps the replacement target and drops 1 once.
    follow(&mut c, &mut w, unit(1), true, 1.0, 0.0, 0.0, sim_world);
    assert_eq!((w.inner.slots, w.inner.refs[&1]), ([unit(1); 2], 2));
    w.on_deref = Some(Box::new(|host, sim_world| {
        clear_unit_a(host, sim_world);
        let mut nested = EeAppCameraFields::default();
        follow(&mut nested, host, unit(2), true, 1.0, 0.0, 0.0, sim_world);
    }));
    clear_unit_a(&mut w, sim_world);
    assert_eq!(w.inner.slots, [unit(2); 2]);
    assert_eq!((w.inner.refs[&1], w.inner.refs[&2]), (0, 2));

    // Reentrant target switch during follow/move_to releases the intermediate target once too.
    w.on_deref = Some(Box::new(|host, sim_world| {
        let mut nested = EeAppCameraFields::default();
        follow(&mut nested, host, unit(1), true, 1.0, 0.0, 0.0, sim_world);
    }));
    follow(&mut c, &mut w, unit(3), true, 1.0, 0.0, 0.0, sim_world);
    assert_eq!(w.inner.slots, [unit(3); 2]);
    assert_eq!((w.inner.refs[&1], w.inner.refs[&2], w.inner.refs[&3]), (0, 0, 2));

    clear_unit_a(&mut w, sim_world);
    clear_unit_b(&mut c, &mut w, sim_world);
    assert_eq!(w.inner.slots, [None; 2]);
    assert_eq!((w.inner.refs[&1], w.inner.refs[&2], w.inner.refs[&3]), (0, 0, 0));
}
