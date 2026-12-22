//! Recorded statement streams of the composed host cases (`editor_seax.rs`).

use super::*;
use crate::editor::editor_actions::EE_SCREENS_SEU_SELECT;
use crate::editor::editor_elevation::ElevationTool;
use crate::editor::editor_whole::EE_SCREENS_SEW_OP_POST;

type Answer = Box<dyn FnMut(u32, &mut SeaxArgs) -> isize>;

/// Records every statement (op, p, q, the first integers) and answers it from the closure.
struct Rec {
    units: Vec<u64>,
    pending: Vec<usize>,
    pending_reads: Vec<usize>,
    queued: Vec<usize>,
    tool: ElevationTool,
    calls: Vec<(u32, usize, usize, [i32; 5])>,
    answer: Answer,
    files: Vec<(usize, Vec<u8>)>,
    input: Vec<Vec<u8>>,
}

impl Rec {
    fn new(answer: impl FnMut(u32, &mut SeaxArgs) -> isize + 'static) -> Self {
        Rec {
            units: Vec::new(),
            pending: Vec::new(),
            pending_reads: Vec::new(),
            queued: Vec::new(),
            tool: ElevationTool::Hills,
            calls: Vec::new(),
            answer: Box::new(answer),
            files: Vec::new(),
            input: Vec::new(),
        }
    }
    fn ops(&self) -> Vec<u32> {
        self.calls.iter().map(|c| c.0).collect()
    }
}

impl SeaxHost for Rec {
    fn pending_unit(&mut self, player: usize, index: usize, _sim_world: &ee_sim::World) -> Option<usize> {
        assert_eq!(player, 10);
        self.pending_reads.push(index);
        self.pending.get(index).copied()
    }
    fn queue_pending(&mut self, player: usize, index: usize, _sim_world: &mut ee_sim::World) {
        assert_eq!(player, 10);
        let last = self.calls.last().unwrap();
        assert_eq!((last.0, last.1), (EE_SCREENS_SEAX_UNIT_LOAD_MEDIA, self.pending[index]));
        self.queued.push(index);
        if index == 0 {
            self.pending.push(21);
        }
    }
    fn snapshot_units(&mut self, x: i32, y: i32, _world: &ee_sim::World) -> Vec<u64> {
        assert_eq!((x, y), (3, 4));
        self.units.clone()
    }

    fn elevation_tool(&self) -> ElevationTool {
        self.tool
    }

    // The spec ops are recorded as statements on the spec's number (the answer to `_SPEC_NEW` numbers it).
    fn new_spec(&mut self) -> FileHandle {
        let sim_world = &mut ee_sim::World::new();
        FileHandle::from_raw(self.x(EE_SCREENS_SEAX_SPEC_NEW, &mut SeaxArgs::new(0, 0, &[], &[]), sim_world) as usize)
    }

    fn spec_directory(&mut self, spec: FileHandle) {
        let sim_world = &mut ee_sim::World::new();
        self.x(EE_SCREENS_SEAX_SPEC_DIRECTORY, &mut SeaxArgs::new(spec.raw(), 0, &[], &[]), sim_world);
    }

    fn open_spec(&mut self, spec: FileHandle) -> ee_base::fs::Result<()> {
        let sim_world = &mut ee_sim::World::new();
        let r = self.x(EE_SCREENS_SEAX_SPEC_OPEN, &mut SeaxArgs::new(spec.raw(), 0, &[], &[]), sim_world);
        ee_base::fs::Error::check(r as i32)
    }

    fn close_spec(&mut self, spec: FileHandle) {
        let sim_world = &mut ee_sim::World::new();
        self.x(EE_SCREENS_SEAX_SPEC_CLOSE, &mut SeaxArgs::new(spec.raw(), 0, &[], &[]), sim_world);
    }

    fn delete_spec(&mut self, spec: FileHandle) {
        let sim_world = &mut ee_sim::World::new();
        self.x(EE_SCREENS_SEAX_SPEC_DELETE, &mut SeaxArgs::new(spec.raw(), 0, &[], &[]), sim_world);
    }

    fn read_file(&mut self, spec: FileHandle, buf: &mut [u8]) -> usize {
        let data = &mut self.input[spec.raw() - 1];
        let n = buf.len().min(data.len());
        buf[..n].copy_from_slice(&data[..n]);
        data.drain(..n);
        n
    }

    fn set_file(&mut self, spec: FileHandle, file: &[u8]) {
        self.files.push((spec.raw(), file.to_vec()));
    }

    fn x(&mut self, op: u32, a: &mut SeaxArgs, _sim_world: &mut ee_sim::World) -> isize {
        self.calls.push((op, a.p, a.q, [a.i[0], a.i[1], a.i[2], a.i[3], a.i[4]]));
        (self.answer)(op, a)
    }
}

#[test]
fn painting_stops_only_its_camera_between_the_follow_flags() {
    let sim_world = &mut ee_sim::World::new();
    let camera = std::sync::Arc::new(ee_sim::world::camera_targets::CameraTargets::default());
    let other = ee_sim::world::camera_targets::CameraTargets::default();
    camera.set_following(true);
    other.set_following(true);
    let observed = camera.clone();
    let mut h = Rec::new(move |op, _| {
        assert_eq!(observed.following(), op == EE_SCREENS_SEAX_FOLLOW_529066);
        0
    });
    stop_following(&mut h, &camera, sim_world);
    assert_eq!(h.ops(), [EE_SCREENS_SEAX_FOLLOW_529066, EE_SCREENS_SEAX_FOLLOW_529068]);
    assert!(!camera.following());
    assert!(other.following());
}

#[test]
fn sea_point_terrain_and_plant() {
    let sim_world = &mut ee_sim::World::new();
    let mut h = Rec::new(|op, a| match op {
        EE_SCREENS_SEAX_MESH_VALID_POINT => isize::from(a.i[0] == 1),
        EE_SCREENS_SEAX_MESH_Z => {
            a.f[0] = 2.5;
            0
        }
        EE_SCREENS_SEAX_TERRAIN_AMBIENTS_ONLY => 1,
        EE_SCREENS_SEAX_TERRAIN_NUM_CLASSES => 4,
        EE_SCREENS_SEAX_TERRAIN_CHANCE => 30,
        EE_SCREENS_SEAX_PLANT_CAN_PLACE => 0,
        _ => 0,
    });
    assert_eq!(point_height(&mut h, [0, 0], sim_world), None);
    assert_eq!(h.ops(), [EE_SCREENS_SEAX_MESH_VALID_POINT]);
    assert_eq!(point_height(&mut h, [1, 0], sim_world), Some(2.5));
    h.calls.clear();
    assert_eq!(ambient(&mut h, 7, sim_world), AmbientUnits { chance: 30, classes: 4, only: true });
    h.calls.clear();
    plant(&mut h, 5, [6, 7], sim_world);
    assert_eq!(h.calls, [(EE_SCREENS_SEAX_PLANT_CAN_PLACE, 0, 0, [5, 6, 7, 0, 0])]);
}

#[test]
fn sea_elevation_mode_and_raise_through_the_longs() {
    let sim_world = &mut ee_sim::World::new();
    let mut longs = [0i64; 4];
    let mut h = Rec::new(move |op, a| match op {
        EE_SCREENS_SEAX_LONG_SET => {
            longs[a.i[0] as usize] = i64::from(a.i[1]);
            0
        }
        EE_SCREENS_SEAX_RAISE => {
            assert_eq!((a.f, a.i[0]), ([1.0, 2.0, 3.0, 4.0], 1));
            longs = [longs[0] - 1, longs[1] + 1, longs[2] - 2, longs[3] + 2];
            0
        }
        EE_SCREENS_SEAX_LONG_GET => longs[a.i[0] as usize] as isize,
        _ => 0,
    });
    for tool in ElevationTool::ALL {
        h.tool = tool;
        assert_eq!(h.elevation_tool(), tool);
    }
    assert!(h.calls.is_empty());
    let result = raise(
        &mut h,
        SeaRect { left: 10, right: 20, top: 30, bottom: 40 },
        ElevationChange { raise: true, height: 1., plateau: 2., slope: 3., roughness: 4. },
        sim_world,
    );
    assert_eq!(result, SeaRect { left: 9, right: 21, top: 28, bottom: 42 });
}

#[test]
fn tile_units_climb_to_the_first_part_and_reference_each() {
    let sim_world = &mut ee_sim::World::new();
    // Only unit 11 is on a tile, so climb its parts to 13.
    let mut h = Rec::new(|op, a| match (op, a.p) {
        (EE_SCREENS_SEAX_UNIT_ON_TILE, 11) => 1,
        (EE_SCREENS_SEAX_UNIT_PREVIOUS_PART, 11) => 12,
        (EE_SCREENS_SEAX_UNIT_PREVIOUS_PART, 12) => 13,
        (EE_SCREENS_SEAX_UNIT_PATH_POINT, 21) => 1,
        _ => 0,
    });
    h.units = vec![11, 21];
    assert_eq!(tile_units(&mut h, 3, 4, sim_world), [(13, false), (21, true)]);
    let refs: Vec<usize> = h.calls.iter().filter(|c| c.0 == EE_SCREENS_SEAX_UNIT_REFERENCE).map(|c| c.1).collect();
    assert_eq!(refs, [13, 21]);
    // off the map: nothing
    let mut none = Rec::new(|_, _| 0);
    assert!(tile_units(&mut none, 3, 4, sim_world).is_empty());
    assert!(none.ops().is_empty());
}

#[test]
fn removal_empties_a_resource_first_and_releases_last() {
    let sim_world = &mut ee_sim::World::new();
    let mut h = Rec::new(|op, _| isize::from(op == EE_SCREENS_SEAX_UNIT_RESOURCE));
    remove_unit(&mut h, 9, sim_world);
    assert_eq!(
        h.ops(),
        [
            EE_SCREENS_SEAX_UNIT_RESOURCE,
            EE_SCREENS_SEAX_UNIT_EMPTY,
            EE_SCREENS_SEAX_UNIT_KILL,
            EE_SCREENS_SEAX_UNIT_PLAYER_KILL,
            EE_SCREENS_SEAX_UNIT_DEREFERENCE
        ]
    );
    let mut h = Rec::new(|_, _| 0);
    assert_eq!(seu(&mut h, EE_SCREENS_SEU_REMOVE_SIMPLE, 9, 0, 0.0, sim_world), Some(0));
    assert_eq!(h.ops(), [EE_SCREENS_SEAX_UNIT_RESOURCE, EE_SCREENS_SEAX_UNIT_KILL, EE_SCREENS_SEAX_UNIT_PLAYER_KILL]);
}

#[test]
fn sew_pause_waits_with_both_locks_let_go() {
    let sim_world = &mut ee_sim::World::new();
    let mut polls = 0;
    let mut h = Rec::new(move |op, _| {
        if op == EE_SCREENS_SEAX_GRAPHICS_PAUSED {
            polls += 1;
            return isize::from(polls == 3);
        }
        0
    });
    let (mut i, mut f) = ([0i32; 8], [0f32; 4]);
    assert_eq!(sew(&mut h, EE_SCREENS_SEW_OP_PAUSE, 0, &mut i, &mut f, sim_world), Some(0));
    assert_eq!(
        h.ops(),
        [
            EE_SCREENS_SEAX_PAUSE_POST,
            EE_SCREENS_SEAX_WORLD_WRITE_UNLOCK,
            EE_SCREENS_SEAX_UI_UNLOCK,
            EE_SCREENS_SEAX_GRAPHICS_PAUSED,
            EE_SCREENS_SEAX_SLEEP,
            EE_SCREENS_SEAX_GRAPHICS_PAUSED,
            EE_SCREENS_SEAX_SLEEP,
            EE_SCREENS_SEAX_GRAPHICS_PAUSED,
            EE_SCREENS_SEAX_UI_LOCK,
            EE_SCREENS_SEAX_WORLD_WRITE_LOCK
        ]
    );
}

#[test]
fn sew_paint_quick_save_tech_fill_and_dimensions() {
    let sim_world = &mut ee_sim::World::new();
    let mut h = Rec::new(|op, _| match op {
        EE_SCREENS_SEAX_PAINT_NEW => 55,
        EE_SCREENS_SEAX_LONG_GET => 160,
        _ => 0,
    });
    let (mut i, mut f) = ([3, 128, 0, 0, 0, 0, 0, 0], [0f32; 4]);
    sew(&mut h, EE_SCREENS_SEW_OP_POST_AMBIENT_PAINT, 0, &mut i, &mut f, sim_world);
    assert_eq!(
        h.calls,
        [
            (EE_SCREENS_SEAX_PAINT_NEW, 0, 0, [3, 0, 127, 127, 0]),
            (EE_SCREENS_SEAX_POST_ACTION, 55, 0, [0; 5]),
            (EE_SCREENS_SEAX_DEREFERENCE_ACTION, 55, 0, [0; 5])
        ]
    );
    h.calls.clear();
    sew(&mut h, EE_SCREENS_SEW_OP_QUICK_SAVE, 77, &mut i, &mut f, sim_world);
    assert_eq!(h.ops(), [EE_SCREENS_SEAX_POST_ACTION]);
    assert!(h.calls.iter().all(|c| c.1 == 77));
    h.calls.clear();
    let mut i = [0, 4, 9, 0, 0, 0, 0, 0];
    sew(&mut h, EE_SCREENS_SEW_OP_TECH_FILL, 0, &mut i, &mut f, sim_world);
    assert_eq!(h.calls, [(EE_SCREENS_SEAX_TECH_FILL, 0, 0, [EE_SCREENS_SE_RB_UNIT_TYPES_OTHER_TECH_LIST, 4, 9, 0, 0])]);
    h.calls.clear();
    let mut i = [2, 0, 0, 0, 0, 0, 0, 0];
    sew(&mut h, EE_SCREENS_SEW_OP_MAP_DIMENSIONS, 0, &mut i, &mut f, sim_world);
    assert_eq!(
        h.calls,
        [
            (EE_SCREENS_SEAX_OPTIONS_DIMENSIONS, 0, 0, [2, 0, 0, 0, 0]),
            (EE_SCREENS_SEAX_LONG_GET, 0, 0, [0; 5]),
            (EE_SCREENS_SEAX_LONG_GET, 0, 0, [1, 0, 0, 0, 0]),
        ]
    );
    assert_eq!(&i[..2], &[160, 160]);
    assert_eq!(sew(&mut h, EE_SCREENS_SEW_OP_POST, 0, &mut i, &mut f, sim_world), None);
}

#[test]
fn sew_players_and_pending_units() {
    let sim_world = &mut ee_sim::World::new();
    // Queuing unit 20 appends unit 21, a built building, to player 1 (handle 10).
    let mut h = Rec::new(|op, a| match op {
        EE_SCREENS_SEAX_PLAYER => {
            if a.i[0] == 1 {
                10
            } else {
                0
            }
        }
        EE_SCREENS_SEAX_UNIT_BUILT_LAND_BUILDING => isize::from(a.p == 21),
        EE_SCREENS_SEAX_PLAYER_HUMAN => 1,
        EE_SCREENS_SEAX_PLAYER_START_EPOCH => 3,
        _ => 0,
    });
    let (mut i, mut f) = ([0i32; 8], [0f32; 4]);
    assert_eq!(sew(&mut h, EE_SCREENS_SEW_OP_PLAYER, 0, &mut i, &mut f, sim_world), Some(0));
    i[0] = 1;
    assert_eq!(sew(&mut h, EE_SCREENS_SEW_OP_PLAYER, 0, &mut i, &mut f, sim_world), Some(1));
    assert_eq!(&i[..4], &[1, 0, 1, 3]);
    h.calls.clear();
    h.pending.push(20);
    sew(&mut h, EE_SCREENS_SEW_OP_ADD_PENDING, 0, &mut i, &mut f, sim_world);
    let buttons: Vec<_> = h.calls.iter().filter(|c| c.0 == EE_SCREENS_SEAX_PLAYER_LOAD_BUTTONS).collect();
    assert_eq!(buttons, [&(EE_SCREENS_SEAX_PLAYER_LOAD_BUTTONS, 10, 21, [0; 5])]);
    assert_eq!(h.pending_reads, [0, 1, 2]);
    assert_eq!(h.queued, [0, 1]);
}

#[test]
fn random_map_builds_the_players_and_reads_the_location() {
    let sim_world = &mut ee_sim::World::new();
    let mut h = Rec::new(|op, a| {
        match op {
            EE_SCREENS_SEAX_POINT_X => a.f[0] = 1.0,
            EE_SCREENS_SEAX_POINT_Y => a.f[0] = 2.0,
            EE_SCREENS_SEAX_POINT_Z => a.f[0] = 3.0,
            _ => {}
        }
        0
    });
    assert_eq!(random_map(&mut h, &[2, 4], 1, 6, 3, 2, sim_world), [1.0, 2.0, 3.0]);
    assert_eq!(
        h.calls,
        [
            (EE_SCREENS_SEAX_PLAYERS_CLEAR, 0, 0, [0; 5]),
            (EE_SCREENS_SEAX_PLAYERS_PUSH, 0, 0, [2, 0, 0, 0, 0]),
            (EE_SCREENS_SEAX_PLAYERS_PUSH, 0, 0, [4, 0, 0, 0, 0]),
            (EE_SCREENS_SEAX_POINT_ZERO, 0, 0, [0; 5]),
            (EE_SCREENS_SEAX_RANDOM_MAP, 0, 0, [1, 6, 3, 2, 0]),
            (EE_SCREENS_SEAX_POINT_X, 0, 0, [0; 5]),
            (EE_SCREENS_SEAX_POINT_Y, 0, 0, [0; 5]),
            (EE_SCREENS_SEAX_POINT_Z, 0, 0, [0; 5]),
        ]
    );
}

#[test]
fn scan_reads_two_longs_as_sscanf() {
    assert_eq!(scan_two(b"128 64\r\n"), (128, 64));
    assert_eq!(scan_two(b"  12\t-1"), (12, u32::MAX));
    assert_eq!(scan_two(b"7"), (7, 0));
    assert_eq!(scan_two(b"x 7"), (0, 0));
}

#[test]
fn elevation_reads_the_pair_and_frees_both_specs() {
    // map spec 1, info spec 2; the info file reads "2 3"; the map file reads 12 bytes
    let mut specs = 0;
    let mut h = Rec::new(move |op, _| {
        if op == EE_SCREENS_SEAX_SPEC_NEW {
            specs += 1;
            specs
        } else {
            0
        }
    });
    h.input = vec![vec![1, 0, 0, 1, 255, 255, 0, 128, 255, 127, 0, 0], b"2 3".to_vec()];
    let settings = crate::editor::editor_map::MapElevation {
        file: b"Coast\xe9".to_vec(),
        water_cutoff: 12,
        water_depth: -24,
        land_height: 35,
        land_cutoff: 8,
    };
    let e = elevation(&mut h, Some(settings)).unwrap();
    assert_eq!(h.files, [(1, b"Coast\xe9.dat".to_vec()), (2, b"Coast\xe9.txt".to_vec())]);
    assert_eq!((e.width, e.height, e.data.len()), (2, 3, 6));
    assert_eq!([e.water_cutoff, e.water_depth, e.land_height, e.land_cutoff], [12, -24, 35, 8]);
    assert_eq!(e.data, [1, 256, -1, i16::MIN, i16::MAX, 0]);
    let tail: Vec<_> = h.calls.iter().rev().take(4).map(|c| (c.0, c.1)).collect();
    assert_eq!(
        tail,
        [
            (EE_SCREENS_SEAX_SPEC_DELETE, 1),
            (EE_SCREENS_SEAX_SPEC_DELETE, 2),
            (EE_SCREENS_SEAX_SPEC_CLOSE, 1),
            (EE_SCREENS_SEAX_SPEC_CLOSE, 2)
        ]
    );
    // nothing picked: nothing made
    let mut none = Rec::new(|_, _| 0);
    assert!(elevation(&mut none, None).is_none());
    assert!(none.ops().is_empty());
    assert!(none.files.is_empty());
}

#[test]
fn seu_rotation_kill_and_unload() {
    let sim_world = &mut ee_sim::World::new();
    let mut h = Rec::new(|op, a| match op {
        EE_SCREENS_SEAX_T_YPR => {
            assert_eq!(a.f[0], 1.5);
            0
        }
        _ => 0,
    });
    seu(&mut h, EE_SCREENS_SEU_ROTATE, 8, 0, 1.5, sim_world);
    assert_eq!(h.ops(), [EE_SCREENS_SEAX_T_FROM_LOCATION, EE_SCREENS_SEAX_T_YPR, EE_SCREENS_SEAX_T_APPLY]);
    h.calls.clear();
    seu(&mut h, EE_SCREENS_SEU_KILL_PART, 8, 9, 0.0, sim_world);
    assert_eq!(
        h.calls,
        [(EE_SCREENS_SEAX_COMPLEX_KILL, 8, 0, [0; 5]), (EE_SCREENS_SEAX_PLAYER_KILL_COMPLEX, 9, 8, [0; 5])]
    );
    h.calls.clear();
    seu(&mut h, EE_SCREENS_SEU_UNLOAD, 8, 3, 0.0, sim_world);
    assert_eq!(h.calls, [(EE_SCREENS_SEAX_COMPLEX_UNLOAD, 8, 3, [0; 5])]);
    h.calls.clear();
    seu(&mut h, EE_SCREENS_SEU_LEAVE_AIR_TRAFFIC, 8, 0, 0.0, sim_world);
    assert_eq!(h.ops(), [EE_SCREENS_SEAX_COMPLEX_ATC_AIRPORT]);
    assert_eq!(seu(&mut h, EE_SCREENS_SEU_SELECT, 8, 0, 0.0, sim_world), None);
}

/// A C++ enumerator's value (`NAME = value,`) in the header `path` (from the repository's root).
fn cpp_enumerator(path: &str, name: &str) -> i64 {
    let path = format!("{}/../../{path}", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    for line in String::from_utf8_lossy(&text).lines() {
        if let [n, "=", v, ..] = line.split_whitespace().collect::<Vec<_>>().as_slice() {
            if *n == name {
                let v = v.trim_end_matches(',');
                return match v.strip_prefix("0x") {
                    Some(h) => i64::from_str_radix(h, 16).unwrap(),
                    None => v.parse().unwrap(),
                };
            }
        }
    }
    panic!("{name} not in {path}")
}

#[test]
fn the_message_ids_equal_the_cpp_enumerators() {
    // (once EESEARust.cpp's static_asserts)
    use crate::editor::editor_actions::*;
    let m = |n| cpp_enumerator("crates/ee_sim/src/message_ids.rs", n);
    assert_eq!(m("kMessageSelectUnit"), EE_SCREENS_SEU_MSG_SELECT_UNIT as i64);
    assert_eq!(m("kMessageAddUnitToSelectedGroup"), EE_SCREENS_SEU_MSG_ADD_UNIT as i64);
    assert_eq!(m("kMessageAlwaysAddUnitToSelectedGroup"), EE_SCREENS_SEU_MSG_ALWAYS_ADD_UNIT as i64);
    assert_eq!(m("kMessageUnselectAllUnits"), EE_SCREENS_SEU_MSG_UNSELECT_ALL as i64);
    assert_eq!(m("kMessageSelectUnits"), EE_SCREENS_SEU_MSG_SELECT_UNITS as i64);
    assert_eq!(m("kMessageAddUnitsToSelectedGroup"), EE_SCREENS_SEU_MSG_ADD_UNITS as i64);
    assert_eq!(m("kMessageAddAndRemoveUnitsFromSelectedGroup"), EE_SCREENS_SEU_MSG_ADD_REMOVE_UNITS as i64);
}

#[test]
fn preparing_a_quick_save_overrides_load_flags_but_keeps_the_payload() {
    let mut fields = crate::commands::game_actions::EeScreensGaFields::zeroed(
        crate::commands::game_actions::ActionKind::EditorQuick,
    );
    fields.mIsLoad = true;
    fields.mWriteToFile = false;
    fields.mX = 23;
    prepare_quick_save(&mut fields);
    assert!(!fields.mIsLoad);
    assert!(fields.mWriteToFile);
    assert_eq!((fields.mKind, fields.mX), (crate::commands::game_actions::ActionKind::EditorQuick, 23));
}

#[test]
fn elevation_rejects_truncated_and_overflowing_sizes_and_decodes_across_reads() {
    let mut host = Rec::new(|_, _| 0);
    assert!(read_heights(&mut host, FileHandle::from_raw(1), u32::MAX, 2).is_none());
    assert!(read_heights(&mut host, FileHandle::from_raw(1), 0, 42).is_none());
    host.input = vec![vec![1, 2, 3]];
    assert!(read_heights(&mut host, FileHandle::from_raw(1), 2, 1).is_none());
    let mut data = vec![0; 8192];
    data.extend_from_slice(&(-234i16).to_le_bytes());
    host.input = vec![data];
    let heights = read_heights(&mut host, FileHandle::from_raw(1), 4097, 1).unwrap();
    assert_eq!(heights.len(), 4097);
    assert_eq!(heights.last(), Some(&-234));
}
