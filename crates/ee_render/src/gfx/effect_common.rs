//! What the effects share around `effect_state.rs`: the effects' file over the game's (`EeGfxEffectFile`), the
//! terrain the particles bounce off, the weather storms' tiles and moves, the damage controller's lists, Load and
//! Save, and the smoke generators.

use ee_base::fs::FileHandle;
use std::ffi::c_void;

use ee_base::math::types::Ge3DPoint;

use crate::gfx::effect_state::{
    self, DamagedHost, EeGfxAmbientNew, EeGfxDamagedTick, EeGfxEffectLists, EeGfxEffectRecord, EffectFile,
    ParticleGround,
};
use crate::gfx::effect_storm::{self, EeGfxStormDraw, EeGfxStormLists};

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

/// The terrain a bouncing particle asks (`gWorld.mMap->mTerrainMesh`).
pub struct EeGfxParticleGround {
    pub is_valid_tile: fn(x: u32, y: u32) -> bool,
    pub is_space_tile: fn(x: u32, y: u32) -> bool,
    pub mesh_z: fn(x: f32, y: f32) -> f32,
    pub mesh_normal: fn(x: f32, y: f32) -> Ge3DPoint,
}

pub(crate) struct Ground<'a>(pub(crate) &'a EeGfxParticleGround);

fn flat_valid(_x: u32, _y: u32) -> bool {
    true
}
fn flat_space(_x: u32, _y: u32) -> bool {
    false
}
fn flat_z(_x: f32, _y: f32) -> f32 {
    0.0
}
fn flat_normal(_x: f32, _y: f32) -> Ge3DPoint {
    Ge3DPoint { x: 0.0, y: 0.0, z: 1.0 }
}

/// Flat ground at height 0 everywhere (the tests' hosts' particle ground).
pub(crate) fn flat_ground() -> EeGfxParticleGround {
    EeGfxParticleGround {
        is_valid_tile: flat_valid,
        is_space_tile: flat_space,
        mesh_z: flat_z,
        mesh_normal: flat_normal,
    }
}

impl ParticleGround for Ground<'_> {
    fn is_valid_tile(&mut self, x: u32, y: u32) -> bool {
        (self.0.is_valid_tile)(x, y)
    }
    fn is_space_tile(&mut self, x: u32, y: u32) -> bool {
        (self.0.is_space_tile)(x, y)
    }
    fn mesh_z(&mut self, x: f32, y: f32) -> f32 {
        (self.0.mesh_z)(x, y)
    }
    fn mesh_normal(&mut self, x: f32, y: f32) -> Ge3DPoint {
        (self.0.mesh_normal)(x, y)
    }
}

impl EeGfxEffectRecord {
    /// `EEE2DBattlefieldAmbient`'s constructor at a point (its draws and the terrain's corners).
    pub fn init_ambient(
        &mut self,
        rng: &effect_state::EffectRandom,
        at: Ge3DPoint,
        n: &EeGfxAmbientNew,
        ground: &EeGfxParticleGround,
    ) {
        effect_state::ambient_new(rng, self, at, n, &mut Ground(ground));
    }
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
    /// the tile is deep or shallow water (false off the map)
    pub is_water: fn(x: i32, y: i32) -> bool,
    /// the terrain mesh's `GetZ(x, y)`
    pub ground_z: fn(x: i32, y: i32) -> f32,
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

impl EeGfxEffectRecord {
    /// `EEE3DStorm`'s constructor: the storm over `tiles`.
    pub fn init_storm(&mut self, tiles: &[[i32; 2]]) {
        with_storm(self, |_, l| effect_storm::storm_new(l, tiles))
    }

    /// `EEE3DRain`'s constructor: the first thunder's delay.
    pub fn init_rain(&mut self, rng: &effect_state::EffectRandom) {
        effect_storm::rain_new(rng, self);
    }

    /// The legacy effect archive carries the weather manager's ordered tiles.
    /// Borrow them only while reconnecting the saved storm.
    pub fn storm_tiles(&self) -> &[[i32; 2]] {
        storm_lists(self).map_or(&[], |l| l.tiles.as_slice())
    }

    /// The storm's number of tiles (`mTiles.size()`).
    pub fn storm_tile_count(&self) -> u32 {
        storm_lists(self).map_or(0, |l| l.tiles.len() as u32)
    }

    /// The storm's number of drops or flakes (`mDrops.size()`, `mFlakes.size()`).
    pub fn storm_drop_count(&self) -> u32 {
        storm_lists(self).map_or(0, |l| l.drops.len() as u32)
    }

    /// `Queue`'s copy of the drops into `out`.
    pub fn storm_draws(&self, out: &mut [EeGfxStormDraw]) {
        if let Some(l) = storm_lists(self) {
            if !out.is_empty() {
                effect_storm::storm_draws(l, out);
            }
        }
    }

    /// The rain's thunder timer: 0, or the rumble sound (1 or 2) to play.
    pub fn rain_rumble(&mut self, rng: &effect_state::EffectRandom, tick_time: f32) -> i32 {
        effect_storm::rain_rumble(rng, self, tick_time)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storms_own_their_tiles_through_the_interface() {
        let mut r = EeGfxEffectRecord::new(effect_storm::EE_GFX_EFFECT_KIND_SNOW);
        assert_eq!(r.storm_tile_count(), 0);
        assert!(r.storm_tiles().is_empty());
        let tiles = [[1, 2], [3, 4]];
        r.init_storm(&tiles);
        assert_eq!(r.storm_tile_count(), 2);
        assert_eq!(r.storm_tiles(), tiles);
        r.init_storm(&[[2, 2], [4, 4]]);
        assert_eq!(r.storm_tiles(), [[2, 2], [4, 4]]);
        assert_eq!(r.storm_drop_count(), 0);
        r.storm_draws(&mut []);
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
