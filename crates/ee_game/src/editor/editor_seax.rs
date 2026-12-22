//! Editor action sequences. Paint uses typed reads, placement checks and elevation changes.

use ee_base::fs::FileHandle;

use crate::editor::editor_ids::{EE_SCREENS_SE_RB_UNIT_TYPES_OTHER_TECH_LIST, EE_SCREENS_SE_RB_UNIT_TYPES_TECH_LIST};
use crate::editor::editor_whole::{
    SewElevation, EE_SCREENS_SEW_OP_ADD_PENDING, EE_SCREENS_SEW_OP_BUILD_GATE, EE_SCREENS_SEW_OP_MAP_DIMENSIONS,
    EE_SCREENS_SEW_OP_MINIMAP_REDRAW, EE_SCREENS_SEW_OP_MINIMAP_SET, EE_SCREENS_SEW_OP_NEW_MAP,
    EE_SCREENS_SEW_OP_PAINT_AREA, EE_SCREENS_SEW_OP_PAUSE, EE_SCREENS_SEW_OP_PLAN_WALL, EE_SCREENS_SEW_OP_PLAYER,
    EE_SCREENS_SEW_OP_POST_AMBIENT_PAINT, EE_SCREENS_SEW_OP_POST_SCREEN_EVENT, EE_SCREENS_SEW_OP_QUICK_SAVE,
    EE_SCREENS_SEW_OP_RESET, EE_SCREENS_SEW_OP_RESUME, EE_SCREENS_SEW_OP_TECH_FILL, EE_SCREENS_SEW_OP_TILE_WATER,
    EE_SCREENS_SEW_OP_UNIT_PLAYER,
};

// ---- the statements (`ee_screenscpp_seax(op, p, q, t, i, f)`; a pointer comes back as the result)

/// `gUserInterface->PostAction(p)` (an `EEAction*`).
pub const EE_SCREENS_SEAX_POST_ACTION: u32 = 3000;
/// The action p released.
pub const EE_SCREENS_SEAX_DEREFERENCE_ACTION: u32 = 3001;
/// -> the kept dimension i0.
pub const EE_SCREENS_SEAX_LONG_GET: u32 = 3014;
/// -> the screen event i0 (`EECreateScreenEvent`); the event p posted; released.
pub const EE_SCREENS_SEAX_SCREEN_EVENT_NEW: u32 = 3030;
pub const EE_SCREENS_SEAX_EVENT_POST: u32 = 3031;
pub const EE_SCREENS_SEAX_EVENT_DEREFERENCE: u32 = 3032;
/// The tech list of id i0 filled with the lines i1..i2.
pub const EE_SCREENS_SEAX_TECH_FILL: u32 = 3035;
/// The editor's paint area `GERectangle(left i0, top i1, right i2, bottom i3)`.
pub const EE_SCREENS_SEAX_PAINT_AREA: u32 = 3036;
/// The pause's statements: posted; the world's write lock and the UI copy lock let go; -> paused; `PlatSleep(1)`;
/// the locks taken again.
pub const EE_SCREENS_SEAX_PAUSE_POST: u32 = 3037;
pub const EE_SCREENS_SEAX_WORLD_WRITE_UNLOCK: u32 = 3038;
pub const EE_SCREENS_SEAX_UI_UNLOCK: u32 = 3039;
pub const EE_SCREENS_SEAX_GRAPHICS_PAUSED: u32 = 3040;
pub const EE_SCREENS_SEAX_SLEEP: u32 = 3041;
pub const EE_SCREENS_SEAX_UI_LOCK: u32 = 3042;
pub const EE_SCREENS_SEAX_WORLD_WRITE_LOCK: u32 = 3043;
/// The world reset; a new scenario manager; a new environment manager.
pub const EE_SCREENS_SEAX_WORLD_RESET: u32 = 3044;
pub const EE_SCREENS_SEAX_NEW_SCENARIO_MANAGER: u32 = 3045;
pub const EE_SCREENS_SEAX_NEW_ENVIRONMENT_MANAGER: u32 = 3046;
/// -> a new map (i0..i3); verified; set as the world's.
pub const EE_SCREENS_SEAX_MAP_NEW: u32 = 3047;
pub const EE_SCREENS_SEAX_MAP_VERIFY: u32 = 3048;
pub const EE_SCREENS_SEAX_MAP_SET: u32 = 3049;
/// The mesh tile (i0, i1) water when i2; the tile's height f0.
pub const EE_SCREENS_SEAX_MESH_SET_WATER: u32 = 3050;
pub const EE_SCREENS_SEAX_TILE_SET_HEIGHT: u32 = 3051;
/// Create a terrain paint for i0 with its initial area in i1..i4.
pub const EE_SCREENS_SEAX_PAINT_NEW: u32 = 3052;
/// The minimap: given the map; `EEUIMiniMap::Update`; `RedrawAll`; `Redraw`; `Refresh`.
pub const EE_SCREENS_SEAX_MINIMAP_SET_MAP: u32 = 3054;
pub const EE_SCREENS_SEAX_MINIMAP_UPDATE: u32 = 3055;
pub const EE_SCREENS_SEAX_MINIMAP_REDRAW_ALL: u32 = 3056;
pub const EE_SCREENS_SEAX_MINIMAP_REDRAW: u32 = 3057;
pub const EE_SCREENS_SEAX_MINIMAP_REFRESH: u32 = 3058;
/// The renderer: the scene released; made again; resumed.
pub const EE_SCREENS_SEAX_GRAPHICS_RELEASE_SCENE: u32 = 3059;
pub const EE_SCREENS_SEAX_GRAPHICS_INITIALISE_SCENE: u32 = 3060;
pub const EE_SCREENS_SEAX_GRAPHICS_RESUME: u32 = 3061;
/// Look up the dimensions of map size i0 in the active rules.
pub const EE_SCREENS_SEAX_OPTIONS_DIMENSIONS: u32 = 3065;
/// -> the player i0 (`EEPlayer*`); p's observer flag, whether it is human, its tech tree's start epoch.
pub const EE_SCREENS_SEAX_PLAYER: u32 = 3067;
pub const EE_SCREENS_SEAX_PLAYER_OBSERVER: u32 = 3068;
pub const EE_SCREENS_SEAX_PLAYER_HUMAN: u32 = 3069;
pub const EE_SCREENS_SEAX_PLAYER_START_EPOCH: u32 = 3070;
/// The random map: its players cleared, the player i0 added; the location zeroed; `CreateRandomMap(epoch i2,
/// the players, local i0, the generator of style i1, the seed, the map, the location)`; the location's x, y, z.
pub const EE_SCREENS_SEAX_PLAYERS_CLEAR: u32 = 3071;
pub const EE_SCREENS_SEAX_PLAYERS_PUSH: u32 = 3072;
pub const EE_SCREENS_SEAX_POINT_ZERO: u32 = 3073;
pub const EE_SCREENS_SEAX_RANDOM_MAP: u32 = 3075;
pub const EE_SCREENS_SEAX_POINT_X: u32 = 3076;
pub const EE_SCREENS_SEAX_POINT_Y: u32 = 3077;
pub const EE_SCREENS_SEAX_POINT_Z: u32 = 3078;
/// Load unit media, test for a built land building, and load its class buttons.
pub const EE_SCREENS_SEAX_UNIT_LOAD_MEDIA: u32 = 3082;
pub const EE_SCREENS_SEAX_UNIT_BUILT_LAND_BUILDING: u32 = 3084;
pub const EE_SCREENS_SEAX_PLAYER_LOAD_BUTTONS: u32 = 3085;
/// The wall plan's list cleared; `EEPlanWall` from (f0, f1) to (f2, f3) of the player i0's class of the technology i1.
pub const EE_SCREENS_SEAX_WALLS_CLEAR: u32 = 3086;
pub const EE_SCREENS_SEAX_PLAN_WALL: u32 = 3087;
/// `EEBuildGate` on the tile (i0, i1) for the player i2, the technology i3, the direction i4.
pub const EE_SCREENS_SEAX_BUILD_GATE: u32 = 3092;
/// -> the world's unit of id i0 (an `RTSUnit*`); -> p's player's id.
pub const EE_SCREENS_SEAX_UNIT_BY_ID: u32 = 3093;
pub const EE_SCREENS_SEAX_RTS_UNIT_PLAYER_ID: u32 = 3094;
/// Elevation file lifecycle. Reads borrow a bounded slice through `SeaxHost::read_file`.
pub const EE_SCREENS_SEAX_SPEC_NEW: u32 = 3097;
pub const EE_SCREENS_SEAX_SPEC_DIRECTORY: u32 = 3098;
pub const EE_SCREENS_SEAX_SPEC_OPEN: u32 = 3100;

pub const EE_SCREENS_SEAX_SPEC_CLOSE: u32 = 3103;
pub const EE_SCREENS_SEAX_SPEC_DELETE: u32 = 3104;
/// Configure the save once, before the editor or the action queue can reference it.
pub(crate) fn prepare_quick_save(fields: &mut crate::commands::game_actions::EeScreensGaFields) {
    fields.mIsLoad = false;
    fields.mWriteToFile = true;
}

// Remaining action, placement and selection host ranges.
pub const EE_SCREENS_SEAX_SEW: u32 = 4400;

/// One statement's arguments: two objects, integers and floats (in and out).
#[derive(Clone, Debug, PartialEq)]
pub struct SeaxArgs {
    pub p: usize,
    pub q: usize,
    pub i: [i32; 8],
    pub f: [f32; 4],
}

impl SeaxArgs {
    fn new(p: usize, q: usize, ints: &[i32], floats: &[f32]) -> Self {
        let mut a = SeaxArgs { p, q, i: [0; 8], f: [0.0; 4] };
        a.i[..ints.len()].copy_from_slice(ints);
        a.f[..floats.len()].copy_from_slice(floats);
        a
    }
}

/// The statements' host (`ee_screenscpp_seax`).
pub trait SeaxHost {
    fn pending_unit(&mut self, player: usize, index: usize, sim_world: &ee_sim::World) -> Option<usize>;
    fn queue_pending(&mut self, player: usize, index: usize, sim_world: &mut ee_sim::World);
    /// The elevation files: a new spec (`_SPEC_NEW`) in the elevation maps' directory (`_SPEC_DIRECTORY`), its
    /// complete file name, its open for reading (`_SPEC_OPEN`), reads, close (`_SPEC_CLOSE`) and deletion
    /// (`_SPEC_DELETE`).
    fn new_spec(&mut self) -> FileHandle;
    fn spec_directory(&mut self, spec: FileHandle);
    fn set_file(&mut self, spec: FileHandle, file: &[u8]);
    fn open_spec(&mut self, spec: FileHandle) -> ee_base::fs::Result<()>;
    fn read_file(&mut self, spec: FileHandle, buf: &mut [u8]) -> usize;
    fn close_spec(&mut self, spec: FileHandle);
    fn delete_spec(&mut self, spec: FileHandle);
    fn x(&mut self, op: u32, a: &mut SeaxArgs, sim_world: &mut ee_sim::World) -> isize;
}

/// A statement on p, q and integers -> its result.
fn c<H: SeaxHost + ?Sized>(
    h: &mut H,
    op: u32,
    p: usize,
    q: usize,
    ints: &[i32],
    sim_world: &mut ee_sim::World,
) -> isize {
    h.x(op, &mut SeaxArgs::new(p, q, ints, &[]), sim_world)
}

/// A statement with floats in -> its arguments after (the floats out).
fn cf<H: SeaxHost + ?Sized>(
    h: &mut H,
    op: u32,
    p: usize,
    ints: &[i32],
    floats: &[f32],
    sim_world: &mut ee_sim::World,
) -> (isize, SeaxArgs) {
    let mut a = SeaxArgs::new(p, 0, ints, floats);
    let r = h.x(op, &mut a, sim_world);
    (r, a)
}

// ---- the whole actions' host (`ee_screenscpp_sew`)

/// The `ee_screenscpp_sew` op answered by its statements, `None` for the C++'s own (and for the random map:
/// [`random_map`]).
pub fn sew<H: SeaxHost + ?Sized>(
    h: &mut H,
    op: u32,
    p: usize,
    i: &mut [i32; 8],
    f: &mut [f32; 4],
    sim_world: &mut ee_sim::World,
) -> Option<i32> {
    match op {
        EE_SCREENS_SEW_OP_POST_SCREEN_EVENT => {
            let event = c(h, EE_SCREENS_SEAX_SCREEN_EVENT_NEW, 0, 0, &[i[0]], sim_world) as usize;
            c(h, EE_SCREENS_SEAX_EVENT_POST, event, 0, &[], sim_world);
            c(h, EE_SCREENS_SEAX_EVENT_DEREFERENCE, event, 0, &[], sim_world);
        }
        EE_SCREENS_SEW_OP_QUICK_SAVE => {
            c(h, EE_SCREENS_SEAX_POST_ACTION, p, 0, &[], sim_world);
        }
        EE_SCREENS_SEW_OP_TECH_FILL => {
            let list = if i[0] != 0 {
                EE_SCREENS_SE_RB_UNIT_TYPES_TECH_LIST
            } else {
                EE_SCREENS_SE_RB_UNIT_TYPES_OTHER_TECH_LIST
            };
            c(h, EE_SCREENS_SEAX_TECH_FILL, 0, 0, &[list, i[1], i[2]], sim_world);
        }
        EE_SCREENS_SEW_OP_PAINT_AREA => {
            c(h, EE_SCREENS_SEAX_PAINT_AREA, 0, 0, &[i[0], i[1], i[2], i[3]], sim_world);
        }
        EE_SCREENS_SEW_OP_PAUSE => {
            c(h, EE_SCREENS_SEAX_PAUSE_POST, 0, 0, &[], sim_world);
            c(h, EE_SCREENS_SEAX_WORLD_WRITE_UNLOCK, 0, 0, &[], sim_world);
            c(h, EE_SCREENS_SEAX_UI_UNLOCK, 0, 0, &[], sim_world);
            while c(h, EE_SCREENS_SEAX_GRAPHICS_PAUSED, 0, 0, &[], sim_world) == 0 {
                c(h, EE_SCREENS_SEAX_SLEEP, 0, 0, &[], sim_world);
            }
            c(h, EE_SCREENS_SEAX_UI_LOCK, 0, 0, &[], sim_world);
            c(h, EE_SCREENS_SEAX_WORLD_WRITE_LOCK, 0, 0, &[], sim_world);
        }
        EE_SCREENS_SEW_OP_RESET => {
            c(h, EE_SCREENS_SEAX_WORLD_RESET, 0, 0, &[], sim_world);
            c(h, EE_SCREENS_SEAX_NEW_SCENARIO_MANAGER, 0, 0, &[], sim_world);
            c(h, EE_SCREENS_SEAX_NEW_ENVIRONMENT_MANAGER, 0, 0, &[], sim_world);
        }
        EE_SCREENS_SEW_OP_NEW_MAP => {
            let map = c(h, EE_SCREENS_SEAX_MAP_NEW, 0, 0, &[i[0], i[1], i[2], i[3]], sim_world) as usize;
            c(h, EE_SCREENS_SEAX_MAP_VERIFY, map, 0, &[], sim_world);
            c(h, EE_SCREENS_SEAX_MAP_SET, map, 0, &[], sim_world);
        }
        EE_SCREENS_SEW_OP_TILE_WATER => {
            c(h, EE_SCREENS_SEAX_MESH_SET_WATER, 0, 0, &[i[0], i[1], i[2]], sim_world);
            cf(h, EE_SCREENS_SEAX_TILE_SET_HEIGHT, 0, &[i[0], i[1]], &[f[0]], sim_world);
        }
        EE_SCREENS_SEW_OP_POST_AMBIENT_PAINT => {
            let last = i[1].wrapping_sub(1);
            let paint = c(h, EE_SCREENS_SEAX_PAINT_NEW, 0, 0, &[i[0], 0, last, last, 0], sim_world) as usize;
            c(h, EE_SCREENS_SEAX_POST_ACTION, paint, 0, &[], sim_world);
            c(h, EE_SCREENS_SEAX_DEREFERENCE_ACTION, paint, 0, &[], sim_world);
        }
        EE_SCREENS_SEW_OP_MINIMAP_SET => {
            c(h, EE_SCREENS_SEAX_MINIMAP_SET_MAP, 0, 0, &[], sim_world);
            c(h, EE_SCREENS_SEAX_MINIMAP_UPDATE, 0, 0, &[], sim_world);
        }
        EE_SCREENS_SEW_OP_MINIMAP_REDRAW => {
            c(h, EE_SCREENS_SEAX_MINIMAP_REDRAW_ALL, 0, 0, &[], sim_world);
            c(h, EE_SCREENS_SEAX_MINIMAP_REDRAW, 0, 0, &[], sim_world);
            c(h, EE_SCREENS_SEAX_MINIMAP_REFRESH, 0, 0, &[], sim_world);
        }
        EE_SCREENS_SEW_OP_RESUME => {
            c(h, EE_SCREENS_SEAX_GRAPHICS_RELEASE_SCENE, 0, 0, &[], sim_world);
            c(h, EE_SCREENS_SEAX_GRAPHICS_INITIALISE_SCENE, 0, 0, &[], sim_world);
            c(h, EE_SCREENS_SEAX_GRAPHICS_RESUME, 0, 0, &[], sim_world);
        }
        EE_SCREENS_SEW_OP_MAP_DIMENSIONS => {
            c(h, EE_SCREENS_SEAX_OPTIONS_DIMENSIONS, 0, 0, &[i[0]], sim_world);
            i[0] = c(h, EE_SCREENS_SEAX_LONG_GET, 0, 0, &[0], sim_world) as i32;
            i[1] = c(h, EE_SCREENS_SEAX_LONG_GET, 0, 0, &[1], sim_world) as i32;
        }
        EE_SCREENS_SEW_OP_PLAYER => {
            let player = c(h, EE_SCREENS_SEAX_PLAYER, 0, 0, &[i[0]], sim_world) as usize;
            if player == 0 {
                return Some(0);
            }
            i[1] = c(h, EE_SCREENS_SEAX_PLAYER_OBSERVER, player, 0, &[], sim_world) as i32;
            i[2] = c(h, EE_SCREENS_SEAX_PLAYER_HUMAN, player, 0, &[], sim_world) as i32;
            i[3] = c(h, EE_SCREENS_SEAX_PLAYER_START_EPOCH, player, 0, &[], sim_world) as i32;
            return Some(1);
        }
        EE_SCREENS_SEW_OP_ADD_PENDING => {
            let player = c(h, EE_SCREENS_SEAX_PLAYER, 0, 0, &[i[0]], sim_world) as usize;
            if player == 0 {
                return Some(0);
            }
            let mut j: usize = 0;
            while let Some(unit) = h.pending_unit(player, j, sim_world) {
                c(h, EE_SCREENS_SEAX_UNIT_LOAD_MEDIA, unit, 0, &[], sim_world);
                h.queue_pending(player, j, sim_world);
                if c(h, EE_SCREENS_SEAX_UNIT_BUILT_LAND_BUILDING, unit, 0, &[], sim_world) != 0 {
                    c(h, EE_SCREENS_SEAX_PLAYER_LOAD_BUTTONS, player, unit, &[], sim_world);
                }
                j += 1;
            }
        }
        EE_SCREENS_SEW_OP_PLAN_WALL => {
            c(h, EE_SCREENS_SEAX_WALLS_CLEAR, 0, 0, &[], sim_world);
            cf(h, EE_SCREENS_SEAX_PLAN_WALL, 0, &[i[0], i[1]], &[f[0], f[1], f[2], f[3]], sim_world);
        }
        EE_SCREENS_SEW_OP_BUILD_GATE => {
            c(h, EE_SCREENS_SEAX_BUILD_GATE, 0, 0, &[i[0], i[1], i[2], i[3], i[4]], sim_world);
        }
        EE_SCREENS_SEW_OP_UNIT_PLAYER => {
            let unit = c(h, EE_SCREENS_SEAX_UNIT_BY_ID, 0, 0, &[i[0]], sim_world) as usize;
            if unit == 0 {
                return Some(0);
            }
            i[1] = c(h, EE_SCREENS_SEAX_RTS_UNIT_PLAYER_ID, unit, 0, &[], sim_world) as i32;
            return Some(1);
        }
        _ => return None,
    }
    Some(0)
}

/// `EERandomMap::CreateRandomMap` for the players (indices), the local index
/// `local`, the generator of `style`, the start `epoch`, the map `size` -> the camera's location.
pub fn random_map<H: SeaxHost + ?Sized>(
    h: &mut H,
    players: &[i32],
    local: i32,
    style: i32,
    epoch: i32,
    size: i32,
    sim_world: &mut ee_sim::World,
) -> [f32; 3] {
    c(h, EE_SCREENS_SEAX_PLAYERS_CLEAR, 0, 0, &[], sim_world);
    for &player in players {
        c(h, EE_SCREENS_SEAX_PLAYERS_PUSH, 0, 0, &[player], sim_world);
    }
    c(h, EE_SCREENS_SEAX_POINT_ZERO, 0, 0, &[], sim_world);
    c(h, EE_SCREENS_SEAX_RANDOM_MAP, 0, 0, &[local, style, epoch, size], sim_world);
    let x = cf(h, EE_SCREENS_SEAX_POINT_X, 0, &[], &[], sim_world).1.f[0];
    let y = cf(h, EE_SCREENS_SEAX_POINT_Y, 0, &[], &[], sim_world).1.f[0];
    let z = cf(h, EE_SCREENS_SEAX_POINT_Z, 0, &[], &[], sim_world).1.f[0];
    [x, y, z]
}

/// The two numbers `sscanf("%ld%ld")` reads from the line (0 for one it cannot read), as the original's unsigned
/// longs (32 bits).
fn scan_two(line: &[u8]) -> (u32, u32) {
    let mut at = 0;
    let mut one = || -> Option<u32> {
        while at < line.len() && matches!(line[at], b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r') {
            at += 1;
        }
        let negative = at < line.len() && line[at] == b'-';
        if at < line.len() && (line[at] == b'-' || line[at] == b'+') {
            at += 1;
        }
        let start = at;
        let mut value: i64 = 0;
        while at < line.len() && line[at].is_ascii_digit() {
            value = value.wrapping_mul(10).wrapping_add(i64::from(line[at] - b'0'));
            at += 1;
        }
        if at == start {
            return None;
        }
        Some((if negative { value.wrapping_neg() } else { value }) as u32)
    };
    match one() {
        None => (0, 0),
        Some(width) => (width, one().unwrap_or(0)),
    }
}

/// Elevation maps contain signed little-endian samples. Decode bounded reads so an
/// incomplete file cannot force an allocation based solely on its dimensions.
fn read_heights(h: &mut (impl SeaxHost + ?Sized), map: FileHandle, width: u32, height: u32) -> Option<Vec<i16>> {
    let mut remaining = width.checked_mul(height)?.checked_mul(2)? as usize;
    if remaining == 0 {
        return None;
    }
    let mut data = Vec::new();
    let mut buf = [0u8; 8192];
    while remaining > 0 {
        let n = remaining.min(buf.len());
        if h.read_file(map, &mut buf[..n]) != n {
            return None;
        }
        data.extend(buf[..n].as_chunks::<2>().0.iter().copied().map(i16::from_le_bytes));
        remaining -= n;
    }
    Some(data)
}

/// The map tab's picked elevation file pair (`data\Scenarios\Elevation Maps\NAME.dat` and `.txt`: "WIDTH HEIGHT",
/// then the shorts) read whole, with the tab's water cutoff and depth, land height and cutoff (the original
/// `ee_screenscpp_sew_elevation`); `None` when none is picked or the files do not read whole.
pub(crate) fn elevation<H: SeaxHost + ?Sized>(
    h: &mut H,
    input: Option<crate::editor::editor_map::MapElevation>,
) -> Option<SewElevation> {
    let mut input = input?;
    let map = h.new_spec();
    let info = h.new_spec();
    h.spec_directory(map);
    let base = input.file.len();
    input.file.extend_from_slice(b".dat");
    h.set_file(map, &input.file);
    h.spec_directory(info);
    input.file.truncate(base);
    input.file.extend_from_slice(b".txt");
    h.set_file(info, &input.file);
    let mut result = None;
    if h.open_spec(map).is_ok() {
        if h.open_spec(info).is_ok() {
            let mut line = [0u8; 32];
            let read = h.read_file(info, &mut line);
            let (width, height) = scan_two(&line[..read.min(line.len())]);
            if let Some(data) = read_heights(h, map, width, height) {
                result = Some(SewElevation {
                    width,
                    height,
                    data,
                    water_cutoff: input.water_cutoff,
                    water_depth: input.water_depth,
                    land_height: input.land_height,
                    land_cutoff: input.land_cutoff,
                });
            }
            h.close_spec(info);
        }
        h.close_spec(map);
    }
    h.delete_spec(info);
    h.delete_spec(map);
    result
}

#[cfg(test)]
#[path = "editor_seax_tests.rs"]
mod tests;
