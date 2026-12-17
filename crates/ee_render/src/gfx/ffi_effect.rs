//! The C interface of `effect_state.rs`: the effects' records, their base classes' Load and Save, their region, the
//! effects' random generator and the smoke generators. Each call works on a copy of the record and writes it back
//! when it returns, so no Rust reference to the record lives across the C++'s callbacks (the file, the parts, the
//! world).

use ee_base::fs::FileHandle;
use std::ffi::c_void;

use ee_base::math::types::Ge3DPoint;

use crate::gfx::effect_state::{
    self, DamagedHost, EeGfxAmbientNew, EeGfxDamagedTick, EeGfxEffectLists, EeGfxEffectRecord, EffectFile,
    ParticleGround,
};
use crate::gfx::effect_storm::{self, EeGfxStormDraw, EeGfxStormLists, StormHost};

/// The C++ glue's view of an `FSFile&` for the effects (the typed reads and writes, each the `FSFile` call of that
/// type; `context` is the file's handle).
pub struct EeGfxEffectFile {
    pub context: FileHandle,
    pub is_open: fn(file: FileHandle) -> bool,
    pub read_u32: fn(file: FileHandle, value: &mut u32) -> i32,
    pub read_i32: fn(file: FileHandle, value: &mut i32) -> i32,
    pub read_f32: fn(file: FileHandle, value: &mut f32) -> i32,
    pub read_bool: fn(file: FileHandle, value: &mut bool) -> i32,
    pub write_u32: fn(file: FileHandle, value: u32) -> i32,
    pub write_i32: fn(file: FileHandle, value: i32) -> i32,
    pub write_f32: fn(file: FileHandle, value: f32) -> i32,
    pub write_bool: fn(file: FileHandle, value: bool) -> i32,
}

pub(crate) struct File<'a>(pub(crate) &'a EeGfxEffectFile);

impl EffectFile for File<'_> {
    fn is_open(&mut self) -> bool {
        (self.0.is_open)(self.0.context)
    }
    fn read_u32(&mut self, v: &mut u32) -> i32 {
        (self.0.read_u32)(self.0.context, v)
    }
    fn read_i32(&mut self, v: &mut i32) -> i32 {
        (self.0.read_i32)(self.0.context, v)
    }
    fn read_f32(&mut self, v: &mut f32) -> i32 {
        (self.0.read_f32)(self.0.context, v)
    }
    fn read_bool(&mut self, v: &mut bool) -> i32 {
        (self.0.read_bool)(self.0.context, v)
    }
    fn write_u32(&mut self, v: u32) -> i32 {
        (self.0.write_u32)(self.0.context, v)
    }
    fn write_i32(&mut self, v: i32) -> i32 {
        (self.0.write_i32)(self.0.context, v)
    }
    fn write_f32(&mut self, v: f32) -> i32 {
        (self.0.write_f32)(self.0.context, v)
    }
    fn write_bool(&mut self, v: bool) -> i32 {
        (self.0.write_bool)(self.0.context, v)
    }
}

/// The world a smoke generator calls into (`context`: the effect).
pub struct EeGfxSmokeHost {
    pub context: *mut c_void,
    pub tag_point: fn(context: *mut c_void, index: u32, point: *mut Ge3DPoint),
    pub place: fn(context: *mut c_void, point: *const Ge3DPoint) -> i32,
    pub line: fn(context: *mut c_void, start: *const Ge3DPoint, direction: *const Ge3DPoint),
}

/// The damage controller's lists taken out of the record for `f` (empty when it has none yet), then put back (made
/// on first use).
fn with_lists<T>(r: &mut EeGfxEffectRecord, f: impl FnOnce(&mut bool, &mut EeGfxEffectLists) -> T) -> T {
    let mut lists = r.damaged.lists.as_deref_mut().map(std::mem::take).unwrap_or_default();
    let res = f(&mut r.damaged.finished, &mut lists);
    **r.damaged.lists.get_or_insert_with(Box::default) = lists;
    res
}

/// The terrain a bouncing particle asks (`gWorld.mMap->mTerrainMesh`; `context`: unused).
pub struct EeGfxParticleGround {
    pub context: *mut c_void,
    pub is_valid_tile: fn(context: *mut c_void, x: u32, y: u32) -> bool,
    pub is_space_tile: fn(context: *mut c_void, x: u32, y: u32) -> bool,
    pub mesh_z: fn(context: *mut c_void, x: f32, y: f32) -> f32,
    pub mesh_normal: fn(context: *mut c_void, x: f32, y: f32, normal: *mut Ge3DPoint),
}

pub(crate) struct Ground<'a>(pub(crate) &'a EeGfxParticleGround);

fn flat_valid(_c: *mut c_void, _x: u32, _y: u32) -> bool {
    true
}
fn flat_space(_c: *mut c_void, _x: u32, _y: u32) -> bool {
    false
}
fn flat_z(_c: *mut c_void, _x: f32, _y: f32) -> f32 {
    0.0
}
fn flat_normal(_c: *mut c_void, _x: f32, _y: f32, n: *mut Ge3DPoint) {
    // SAFETY: the caller's out pointer
    unsafe { *n = Ge3DPoint { x: 0.0, y: 0.0, z: 1.0 } };
}

/// Flat ground at height 0 everywhere (the tests' hosts' particle ground).
pub(crate) fn flat_ground() -> EeGfxParticleGround {
    EeGfxParticleGround {
        context: std::ptr::null_mut(),
        is_valid_tile: flat_valid,
        is_space_tile: flat_space,
        mesh_z: flat_z,
        mesh_normal: flat_normal,
    }
}

impl ParticleGround for Ground<'_> {
    fn is_valid_tile(&mut self, x: u32, y: u32) -> bool {
        (self.0.is_valid_tile)(self.0.context, x, y)
    }
    fn is_space_tile(&mut self, x: u32, y: u32) -> bool {
        (self.0.is_space_tile)(self.0.context, x, y)
    }
    fn mesh_z(&mut self, x: f32, y: f32) -> f32 {
        (self.0.mesh_z)(self.0.context, x, y)
    }
    fn mesh_normal(&mut self, x: f32, y: f32) -> Ge3DPoint {
        let mut n = Ge3DPoint::default();
        (self.0.mesh_normal)(self.0.context, x, y, &mut n);
        n
    }
}

/// `EEE2DBattlefieldAmbient`'s constructor at a point (its draws and the terrain's corners).
pub fn ee_gfx_effect_ambient_new(
    rng: &effect_state::EffectRandom,
    r: &mut EeGfxEffectRecord,
    at: Ge3DPoint,
    n: &EeGfxAmbientNew,
    ground: &EeGfxParticleGround,
) {
    effect_state::ambient_new(rng, r, at, n, &mut Ground(ground));
}

/// `EEEDamagedEffect::Step`: 7 when it ends. The lists are out of the record while the host creates and destroys.
pub fn damaged_step(r: &mut EeGfxEffectRecord, tick: &EeGfxDamagedTick, host: &mut impl DamagedHost) -> i32 {
    with_lists(r, |finished, lists| effect_state::damaged_step(finished, lists, tick, host))
}

/// `EEEDamagedEffect::Load`'s own reads.
pub fn load_damaged(r: &mut EeGfxEffectRecord, file: &EeGfxEffectFile, major: u32, minor: u32) -> i32 {
    with_lists(r, |finished, lists| effect_state::load_damaged(finished, lists, &mut File(file), major, minor))
}

/// `EEEDamagedEffect::Save`'s own writes (`has_linked2`: the graphic effect's linked effect 2 is set).
pub fn save_damaged(r: &mut EeGfxEffectRecord, file: &EeGfxEffectFile, has_linked2: bool) -> i32 {
    with_lists(r, |finished, lists| effect_state::save_damaged(*finished, lists, &mut File(file), has_linked2))
}

/// The emitter's line effects (`context`: the effect).
pub struct EeGfxEmitterHost {
    pub context: *mut c_void,
    pub line: fn(context: *mut c_void, start: *const Ge3DPoint, direction: *const Ge3DPoint) -> i32,
}

// ---- the weather storms (effect_storm.rs)

/// The world a storm reads and calls into (`context`: the effect).
#[derive(Clone, Copy)]
pub struct EeGfxStormHost {
    /// the map has the tile
    pub on_map: fn(x: i32, y: i32) -> bool,
    /// the tile is deep or shallow water (false off the map)
    pub is_water: fn(x: i32, y: i32) -> bool,
    /// the terrain mesh's `GetZ(x, y)`
    pub ground_z: fn(x: i32, y: i32) -> f32,
    /// `EEGetNextTile(from, EEGetTileDirection(from, to), 1)` into `out` (x, y)
    pub step_toward: fn(owner: &dyn ee_sim::world::game_hooks::GameWorld, from: [i32; 2], to: [i32; 2]) -> [i32; 2],
}

pub(crate) struct Storm<'a>(pub(crate) &'a EeGfxStormHost, &'a dyn ee_sim::world::game_hooks::GameWorld);

impl StormHost for Storm<'_> {
    fn on_map(&mut self, x: i32, y: i32) -> bool {
        (self.0.on_map)(x, y)
    }
    fn is_water(&mut self, x: i32, y: i32) -> bool {
        (self.0.is_water)(x, y)
    }
    fn ground_z(&mut self, x: i32, y: i32) -> f32 {
        (self.0.ground_z)(x, y)
    }
    fn step_toward(&mut self, from: [i32; 2], to: [i32; 2]) -> [i32; 2] {
        (self.0.step_toward)(self.1, from, to)
    }
}

/// Runs `f` on the record and the storm's lists taken out of it (empty when it has none yet), then puts them back
/// (made on first use).
pub(crate) fn with_storm<T>(
    r: &mut EeGfxEffectRecord,
    f: impl FnOnce(&mut EeGfxEffectRecord, &mut EeGfxStormLists) -> T,
) -> T {
    let mut lists = r.storm.lists.as_deref_mut().map(std::mem::take).unwrap_or_default();
    let res = f(r, &mut lists);
    **r.storm.lists.get_or_insert_with(Box::default) = lists;
    res
}

/// The lists of a record, read only (none when it has none).
fn storm_lists(r: &EeGfxEffectRecord) -> Option<&EeGfxStormLists> {
    r.storm.lists.as_deref()
}

/// `EEE3DStorm`'s constructor: the storm over `tiles`.
pub fn ee_gfx_storm_new(r: &mut EeGfxEffectRecord, tiles: &[[i32; 2]]) {
    with_storm(r, |_, l| effect_storm::storm_new(l, tiles))
}

/// `EEE3DRain`'s constructor: the first thunder's delay.
pub fn ee_gfx_rain_new(rng: &effect_state::EffectRandom, r: &mut EeGfxEffectRecord) {
    effect_storm::rain_new(rng, r);
}

/// `EEE3DStorm::Move` towards (`to_x`, `to_y`): whether it has tiles; `bounds` (left, top, right, bottom) and `out`
/// (the point on the terrain at the new centre) are set then.
pub fn ee_gfx_storm_move(
    r: &mut EeGfxEffectRecord,
    to_x: i32,
    to_y: i32,
    bounds: &mut [i32; 4],
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    host: &EeGfxStormHost,
    out: &mut Ge3DPoint,
) -> bool {
    match with_storm(r, |r, l| effect_storm::storm_move(r, l, [to_x, to_y], bounds, &mut Storm(host, owner))) {
        Some(p) => {
            *out = p;
            true
        }
        None => false,
    }
}

/// `EEE3DStorm::GetBounds`: whether it has tiles; `bounds` (left, top, right, bottom) is set then.
pub fn ee_gfx_storm_bounds(r: &EeGfxEffectRecord, bounds: &mut [i32; 4]) -> bool {
    let Some(l) = storm_lists(r) else {
        return false;
    };
    effect_storm::storm_bounds(l, bounds)
}

/// The storm's number of tiles (`mTiles.size()`).
pub fn ee_gfx_storm_tile_count(r: &EeGfxEffectRecord) -> u32 {
    storm_lists(r).map_or(0, |l| l.tiles.len() as u32)
}

/// The storm's number of drops or flakes (`mDrops.size()`, `mFlakes.size()`).
pub fn ee_gfx_storm_drop_count(r: &EeGfxEffectRecord) -> u32 {
    storm_lists(r).map_or(0, |l| l.drops.len() as u32)
}

/// `Queue`'s copy of the drops into `out`.
pub fn ee_gfx_storm_draws(r: &EeGfxEffectRecord, out: &mut [EeGfxStormDraw]) {
    if let Some(l) = storm_lists(r) {
        if !out.is_empty() {
            effect_storm::storm_draws(l, out);
        }
    }
}

/// The rain's thunder timer: 0, or the rumble sound (1 or 2) to play.
pub fn ee_gfx_rain_rumble(rng: &effect_state::EffectRandom, r: &mut EeGfxEffectRecord, tick_time: f32) -> i32 {
    effect_storm::rain_rumble(rng, r, tick_time)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on_map(x: i32, _: i32) -> bool {
        x >= 0
    }
    fn is_water(_: i32, _: i32) -> bool {
        false
    }
    fn ground_z(x: i32, y: i32) -> f32 {
        (x * 10 + y) as f32
    }
    fn step_toward(_: &dyn ee_sim::world::game_hooks::GameWorld, [fx, fy]: [i32; 2], [tx, ty]: [i32; 2]) -> [i32; 2] {
        [fx + (tx - fx).signum(), fy + (ty - fy).signum()]
    }

    #[test]
    fn storms_own_their_tiles_through_the_interface() {
        let owner = crate::gfx::effect_reads::tests::TestArena::new();
        let host = EeGfxStormHost { on_map, is_water, ground_z, step_toward };
        let mut r = EeGfxEffectRecord::new(effect_storm::EE_GFX_EFFECT_KIND_SNOW);
        assert_eq!(ee_gfx_storm_tile_count(&r), 0);
        let mut b = [7i32; 4];
        assert!(!ee_gfx_storm_bounds(&r, &mut b));
        let tiles = [[1, 2], [3, 4]];
        ee_gfx_storm_new(&mut r, &tiles);
        assert_eq!(ee_gfx_storm_tile_count(&r), 2);
        let center = with_storm(&mut r, |r, l| effect_storm::storm_center(r, l, &mut Storm(&host, &owner)));
        assert_eq!(center, Some(Ge3DPoint { x: 2.0, y: 3.0, z: 23.0 }));
        assert_eq!((r.storm.center_x, r.storm.center_y), (2, 3));
        let mut p = Ge3DPoint::default();
        assert!(ee_gfx_storm_bounds(&r, &mut b));
        assert_eq!(b, [1, 2, 3, 4]);
        assert!(ee_gfx_storm_move(&mut r, 5, 3, &mut b, &owner, &host, &mut p));
        assert_eq!((r.storm.center_x, r.storm.center_y), (3, 3));
        assert_eq!(ee_gfx_storm_drop_count(&r), 0);
        ee_gfx_storm_draws(&r, &mut []);
    }

    #[test]
    fn records_are_made_changed_and_reset() {
        let mut r = EeGfxEffectRecord::new(0x2b);
        r.tile_x = 4;
        r.handle = 9;
        assert_eq!(EeGfxEffectRecord::region_of(40.5, 3.0, 8), (5, 0));
        assert_eq!(EeGfxEffectRecord::region_of(47.9, 7.9, 8), (5, 0));
        r.transformation.m[0][0] = 3.0;
        r.init();
        assert_eq!((r.handle, r.tile_x, r.transformation.m[0][0]), (0, -1, 3.0));
        r.init_transformation();
        assert_eq!(r.transformation.m[0][0], 1.0);
    }
}
