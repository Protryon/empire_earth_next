//! Rain and snow presentation. The simulation supplies the moving tiles.
//! The legacy effect archive stores their positions alongside the drops,
//! flakes, thunder timer and presentation parameters.

use ee_base::fs::{Error, FileIo, Result};
use ee_base::math::types::Ge3DPoint;
use ee_base::math::um;
use ee_sim::world::graphic_effects::GraphicKind;

use crate::gfx::effect_state::{load_point, save_point, EffectBase, EffectOf, EffectRandom, OpResult, Stop};

/// The rain's ms to full strength, its spawn density and its thunder delay.
const RAIN_FADE_TIME: f32 = 6500.0;
const RAIN_DENSITY: f32 = 0.4;
const RAIN_RUMBLE_DELAY: f32 = 9000.0;
/// The snow's ms to full strength, its spawn density, a flake's chance to turn, its drift and its spin per tick.
const SNOW_FADE_TIME: f32 = 500.0;
const SNOW_DENSITY: f32 = 0.2;
const SNOW_TURN_CHANCE: f32 = 0.05;
const SNOW_DRIFT: f32 = 0.005;
const SNOW_SPIN: f32 = 0.043633234;
/// A drop's random turn (2 pi as the original's float).
const TWO_PI: f32 = 6.2831855;
/// At most this many new drops a tick, none while more than `MAX_DROPS` fall.
const MAX_NEW_DROPS: u32 = 0x41;
const MAX_DROPS: usize = 0x578;

/// A storm's state (`EEE3DStorm`'s, `EEE3DRain`'s and `EEE3DSnow`'s plain members).
#[derive(Clone, Debug, PartialEq)]
pub struct EeGfxEffectStorm {
    /// the tiles and the drops (owned: made on first use, freed with the record)
    pub lists: Option<Box<EeGfxStormLists>>,
    /// `center`: the tiles' mean (saved)
    pub center_x: i32,
    pub center_y: i32,
    /// `mFallSpeed`, `mSpawnHeight`, `mDensity`: the graphic effect's params 1-3
    pub fall_speed: f32,
    pub spawn_height: f32,
    pub density: f32,
    /// `intensity` (1; saved; the weather event sets it)
    pub intensity: f32,
    /// `duration` (ms; 5000 until the graphic effect's is read)
    pub duration: u32,
    /// `mElapsedTime` (ms; saved)
    pub elapsed: f32,
    /// `mIsRestored`: loaded this tick (the rain's sound restarts)
    pub restored: bool,
    /// `mIsSustained`: the weather event keeps it going (saved)
    pub sustained: bool,
    /// `mDropCount` / `mFlakeCount`: drops spawned so far (saved)
    pub count: u32,
    /// `mLoadedDrops` / `mLoadedFlakes`: the saved number of drops, respawned by RepairPointers
    pub loaded: u32,
    /// the rain's `mRumbleDelay`: ms to the next thunder (saved)
    pub rumble_delay: f32,
    /// `model`: the drop or flake model the set-up builds (built in Rust; dereferenced with the effect)
    pub model: crate::gfx::raster::EeGfxModel,
    /// the rain's `sound_id`, `mRumbleID1`, `mRumbleID2`: the graphic effect's int params 1-3 (sound object ids)
    pub sounds: [u32; 3],
    /// the drops `Queue` copied for this frame's draw (owned: made by the first queue, freed with the record)
    pub draws: Option<Box<EeGfxStormDraws>>,
}

impl Default for EeGfxEffectStorm {
    fn default() -> EeGfxEffectStorm {
        EeGfxEffectStorm {
            lists: None,
            center_x: 0,
            center_y: 0,
            fall_speed: 0.0,
            spawn_height: 0.0,
            density: 0.0,
            intensity: 1.0,
            duration: 5000,
            elapsed: 0.0,
            restored: false,
            sustained: false,
            count: 0,
            loaded: 0,
            rumble_delay: 0.0,
            model: crate::gfx::raster::EeGfxModel::None,
            sounds: [0; 3],
            draws: None,
        }
    }
}

/// A falling drop or flake (`EE3DRainDrop`, `EEE3DSnowFlake`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeGfxStormDrop {
    pub position: Ge3DPoint,
    /// the ground it melts or splashes at (0 over water)
    pub ground_z: f32,
    /// a random turn (the flake's spin)
    pub angle: f32,
    /// the rain's drop is over water (it may ripple)
    pub water: bool,
    /// the flake's sideways drift (x, y in -1..1)
    pub drift: Ge3DPoint,
}

/// A storm's tiles (`tiles`) and its drops or flakes (`mDrops`, `mFlakes`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EeGfxStormLists {
    pub tiles: Vec<[i32; 2]>,
    pub drops: Vec<EeGfxStormDrop>,
}

/// A drop to draw this frame (`EE3DRainDraw`, `EE3DSnowDraw`: `Queue` copies the drops).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeGfxStormDraw {
    pub position: Ge3DPoint,
    pub angle: f32,
    pub water: bool,
}

/// The drops to draw this frame (`mDraws`): written by `Queue` under the world's lock, read by the draw pass, apart
/// from the drops the simulation steps.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EeGfxStormDraws {
    pub draws: Vec<EeGfxStormDraw>,
}

/// The world a storm reads and calls into.
pub trait StormHost {
    /// the tile is deep or shallow water (false off the map)
    fn is_water(&mut self, x: i32, y: i32) -> bool;
    /// the terrain mesh's `GetZ(x, y)`
    fn ground_z(&mut self, x: i32, y: i32) -> f32;
}

pub trait RainHost: StormHost {
    /// the land ripple placed where a drop hit the water (`CreatePlacedEffect`)
    fn ripple(&mut self, x: f32, y: f32);
}

/// The storm's tiles over the given ones (the constructor; the record holds the other defaults).
pub fn storm_new(lists: &mut EeGfxStormLists, tiles: &[[i32; 2]]) {
    lists.tiles.clear();
    lists.tiles.extend_from_slice(tiles);
}

/// The rain's constructor: the first thunder within 2.25 s.
pub fn rain_new(rng: &EffectRandom, r: &mut EffectOf<'_, EeGfxEffectStorm>) {
    r.own.rumble_delay = rng.random_float(0.0, 0.25) * RAIN_RUMBLE_DELAY;
}

/// The tiles' mean the original divides as unsigned.
fn mean(sum: i32, count: usize) -> i32 {
    ((sum as u32 as u64) / count as u64) as i32
}

/// `EEE3DStorm::GetCenter`: the centre becomes the tiles' mean; the point on the terrain there for the caller's
/// `SetTransformation` (none without tiles).
pub fn storm_center<H: StormHost>(
    r: &mut EffectOf<'_, EeGfxEffectStorm>,
    l: &EeGfxStormLists,
    host: &mut H,
) -> Option<Ge3DPoint> {
    if l.tiles.is_empty() {
        return None;
    }
    let mut sx = 0i32;
    let mut sy = 0i32;
    for t in l.tiles.iter().rev() {
        sx = sx.wrapping_add(t[0]);
        sy = sy.wrapping_add(t[1]);
    }
    let s = &mut *r.own;
    s.center_y = mean(sy, l.tiles.len());
    s.center_x = mean(sx, l.tiles.len());
    let z = host.ground_z(s.center_x, s.center_y);
    Some(Ge3DPoint { x: s.center_x as f32, y: s.center_y as f32, z })
}

/// `SetUp` (the rain's and the snow's, one body): the tiles' mean as floats, the radius reaching the farthest tile
/// in x or y; the point on the terrain there for the caller's `SetTransformation`.
pub fn storm_set_up<H: StormHost>(
    r: &mut EffectOf<'_, EeGfxEffectStorm>,
    l: &EeGfxStormLists,
    host: &mut H,
) -> Ge3DPoint {
    let mut sx = 0i32;
    let mut sy = 0i32;
    for t in &l.tiles {
        sx = sx.wrapping_add(t[0]);
        sy = sy.wrapping_add(t[1]);
    }
    let n = l.tiles.len() as f32;
    let cx = sx as f32 / n;
    let cy = sy as f32 / n;
    let z = host.ground_z(um::floor(cx), um::floor(cy));
    let mut radius = 0.0f32;
    for t in &l.tiles {
        let d = (t[0] as f32 - cx).abs();
        if d > radius {
            radius = d;
        }
        let d = (t[1] as f32 - cy).abs();
        if d > radius {
            radius = d;
        }
    }
    r.base.bounding_radius = radius;
    Ge3DPoint { x: cx, y: cy, z }
}

/// `AddDrop` / `AddFlake`: a drop at a random point of a random tile at the spawn height, falling to the ground (0
/// over water); a flake also draws its drift.
pub fn add_drop<H: StormHost>(
    rng: &EffectRandom,
    r: &EffectOf<'_, EeGfxEffectStorm>,
    l: &mut EeGfxStormLists,
    host: &mut H,
) {
    if l.tiles.is_empty() {
        return;
    }
    let index = rng.random_long(0, (l.tiles.len() as i32).wrapping_sub(1));
    let tile = l.tiles[(index.max(0) as usize).min(l.tiles.len() - 1)];
    let rx = rng.random_float(0.0, 1.0);
    let x = tile[0] as f32 + rx;
    let ry = rng.random_float(0.0, 1.0);
    let y = tile[1] as f32 + ry;
    let water = host.is_water(tile[0], tile[1]);
    let ground_z = if water { 0.0 } else { host.ground_z(tile[0], tile[1]) };
    let angle = ry * TWO_PI;
    let mut drift = Ge3DPoint::default();
    if r.base.kind == GraphicKind::SNOW {
        drift.x = rng.random_float(-1.0, 1.0);
        drift.y = rng.random_float(-1.0, 1.0);
    }
    l.drops.push(EeGfxStormDrop { position: Ge3DPoint { x, y, z: r.own.spawn_height }, ground_z, angle, water, drift });
}

/// Which of the rain's two thunders rolls: its place in the storm's `sounds`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thunder {
    First = 1,
    Second = 2,
}

/// The rain's thunder timer (`StartSounds`' part): the delay counts down by the tick; when it runs out, the next
/// is 5 to 14 s away.
pub fn rain_rumble(rng: &EffectRandom, r: &mut EffectOf<'_, EeGfxEffectStorm>, tick_time: f32) -> Option<Thunder> {
    r.own.rumble_delay -= tick_time;
    if r.own.rumble_delay > 0.0 {
        return None;
    }
    let which = if rng.random_long(0, 10) > 4 { Thunder::First } else { Thunder::Second };
    r.own.rumble_delay = um::floor(rng.random_float(0.0, 1.0) * RAIN_RUMBLE_DELAY).wrapping_add(5000) as f32;
    Some(which)
}

/// `UpdateDrops` / `UpdateFlakes`: new drops towards a count that ramps up (6.5 s for rain, 0.5 s for snow), then
/// keeps growing (at most 65 a tick, none above 1400); the drops fall (the snow by the tick over the game speed,
/// spinning and drifting), and those below the ground go (a rain drop over water ripples one time in 16).
fn update_drops<H: RainHost>(
    rng: &EffectRandom,
    r: &mut EffectOf<'_, EeGfxEffectStorm>,
    l: &mut EeGfxStormLists,
    tick_time: f32,
    game_speed: f32,
    host: &mut H,
) {
    let snow = r.base.kind == GraphicKind::SNOW;
    let s = &*r.own;
    let (elapsed, density, duration, sustained, spawned, intensity, fall_speed) =
        (s.elapsed, s.density, s.duration, s.sustained, s.count, s.intensity, s.fall_speed);
    let n = l.tiles.len() as f32;
    let (elapsed_s, target, fade) = if snow {
        let time = if elapsed < SNOW_FADE_TIME { elapsed } else { SNOW_FADE_TIME };
        (tick_time * 0.001 / game_speed, um::lrintf(time * 0.001 * n * density * SNOW_DENSITY), SNOW_FADE_TIME)
    } else {
        let time = if elapsed < RAIN_FADE_TIME { elapsed } else { RAIN_FADE_TIME };
        (tick_time * 0.001, um::lrintf(n * time * RAIN_DENSITY * density * 0.001), RAIN_FADE_TIME)
    };
    let mut extra = 0u32;
    if elapsed > fade {
        let v = n * (density * ((elapsed - fade) * 0.001));
        extra = um::lrintf(if v > 0.0 { v } else { 0.0 }) as u32;
    }
    let mut missing = 0u32;
    if duration as f32 > elapsed || sustained {
        missing = (target as u32).wrapping_sub(spawned).wrapping_add(extra);
        if (missing as i32) < 0 {
            missing = (missing as i32).wrapping_neg() as u32;
        }
    }
    let mut count = um::lrintf(missing as f32 * intensity) as u32;
    if count >= MAX_NEW_DROPS {
        count = MAX_NEW_DROPS;
    }
    if l.drops.len() > MAX_DROPS {
        count = 0;
    }
    for _ in 0..count {
        add_drop(rng, r, l, host);
        r.own.count = r.own.count.wrapping_add(1);
    }
    let fall = elapsed_s * fall_speed;
    let mut i = 0;
    while i < l.drops.len() {
        let d = &mut l.drops[i];
        let gone = if snow {
            d.position.z = fall + d.position.z;
            d.angle += SNOW_SPIN;
            if rng.random() < SNOW_TURN_CHANCE {
                d.drift.x = rng.random_float(-1.0, 1.0);
                d.drift.y = rng.random_float(-1.0, 1.0);
                d.drift.z = 0.0;
            }
            d.position.x = d.drift.x * SNOW_DRIFT + d.position.x;
            d.position.y = d.drift.y * SNOW_DRIFT + d.position.y;
            d.ground_z > d.position.z
        } else {
            d.position.z += fall;
            d.position.z < d.ground_z
        };
        if !gone {
            i += 1;
            continue;
        }
        let d = l.drops.remove(i);
        if !snow && rng.random_long(0, 15) == 0 && d.water {
            host.ripple(d.position.x, d.position.y);
        }
    }
}

/// `Step` (after the rain's sounds): the drops, the storm's age; ends once its duration has passed unless sustained
/// (the snow also waits for its last flake).
pub fn storm_step<H: RainHost>(
    rng: &EffectRandom,
    r: &mut EffectOf<'_, EeGfxEffectStorm>,
    l: &mut EeGfxStormLists,
    tick_time: f32,
    game_speed: f32,
    host: &mut H,
) -> OpResult {
    update_drops(rng, r, l, tick_time, game_speed, host);
    r.own.elapsed += tick_time;
    let ended = r.own.elapsed >= r.own.duration as f32
        && !r.own.sustained
        && (r.base.kind != GraphicKind::SNOW || l.drops.is_empty());
    r.own.restored = false;
    if ended {
        Err(Stop::Ended)
    } else {
        Ok(())
    }
}

/// `RepairPointers`' part (after the C++ read the graphic effect again): the saved number of drops respawned at
/// random heights, the storm restored.
pub fn storm_repair<H: StormHost>(
    rng: &EffectRandom,
    r: &mut EffectOf<'_, EeGfxEffectStorm>,
    l: &mut EeGfxStormLists,
    host: &mut H,
) {
    for _ in 0..r.own.loaded {
        add_drop(rng, r, l, host);
    }
    for d in &mut l.drops {
        d.position.z = rng.random() * r.own.spawn_height;
    }
    r.own.loaded = 0;
    r.own.restored = true;
}

/// `U2DPoint<long>::Load(FSFile&)`: 4 on a closed file.
use ee_sim::app::storm::archive::{load_footprint, save_footprint};

/// `EEE3DStorm::Load`'s and the leaf's own reads after `EEEffect3D::Load`'s: the age, the tiles, the centre, the
/// intensity, the sustained flag; the count, the rain's thunder delay, a position (discarded), the radius and the
/// number of drops to respawn; the first error.
pub fn load_storm<F: FileIo>(r: &mut EffectOf<'_, EeGfxEffectStorm>, l: &mut EeGfxStormLists, f: &mut F) -> Result<()> {
    let s = &mut *r.own;
    s.elapsed = f.read_f32()?;
    load_footprint(f, &mut l.tiles, &mut s.center_x, &mut s.center_y)?;
    s.intensity = f.read_f32()?;
    s.sustained = f.read_bool()?;
    s.count = f.read_u32()?;
    if r.base.kind == GraphicKind::RAIN {
        s.rumble_delay = f.read_f32()?;
    }
    load_point(f)?;
    r.base.bounding_radius = f.read_f32()?;
    s.loaded = f.read_u32()?;
    if s.loaded as usize > MAX_DROPS + MAX_NEW_DROPS as usize {
        s.loaded = 0;
        return Err(Error::Failed);
    }
    Ok(())
}

/// `EEE3DStorm::Save`'s and the leaf's own writes after `EEEffect3D::Save`'s (the position from the
/// transformation); the first error.
pub fn save_storm<F: FileIo>(r: &EffectOf<'_, EeGfxEffectStorm>, l: &EeGfxStormLists, f: &mut F) -> Result<()> {
    let s = &*r.own;
    f.write_f32(s.elapsed)?;
    save_footprint(f, &l.tiles, [s.center_x, s.center_y])?;
    f.write_f32(s.intensity)?;
    f.write_bool(s.sustained)?;
    f.write_u32(s.count)?;
    if r.base.kind == GraphicKind::RAIN {
        f.write_f32(s.rumble_delay)?;
    }
    let t = &r.base.transformation.m;
    save_point(f, &Ge3DPoint { x: t[0][3], y: t[1][3], z: t[2][3] })?;
    f.write_f32(r.base.bounding_radius)?;
    f.write_u32(l.drops.len() as u32)
}

/// `Queue`'s copy of the drops into the draw list (as many as fit in `out`).
pub fn storm_draws(l: &EeGfxStormLists, out: &mut [EeGfxStormDraw]) {
    for (o, d) in out.iter_mut().zip(&l.drops) {
        *o = EeGfxStormDraw { position: d.position, angle: d.angle, water: d.water };
    }
}

/// A weather effect can be omitted by graphics detail or retire before
/// its storm. The legacy save still needs its geometry at the same handle.
pub struct ArchivedStorm {
    pub handle: u32,
    pub graphic_id: i32,
    pub rain: bool,
    pub tiles: Vec<[i32; 2]>,
    pub center: [i32; 2],
    pub intensity: f32,
    pub radius: f32,
}

impl ArchivedStorm {
    pub(super) fn save<F: FileIo>(self, file: &mut F) -> Result<()> {
        use crate::gfx::effect_state::{save_3d, save_base};
        let kind = if self.rain { GraphicKind::RAIN } else { GraphicKind::SNOW };
        let mut base = EffectBase::new(kind);
        base.handle = self.handle;
        let [x, y] = self.center;
        base.region = Some((x, y));
        base.transformation.m[0][3] = x as f32;
        base.transformation.m[1][3] = y as f32;
        base.bounding_radius = self.radius;
        let mut storm = EeGfxEffectStorm {
            center_x: x,
            center_y: y,
            intensity: self.intensity,
            sustained: true,
            ..Default::default()
        };
        file.write_u32(kind.0 as u32)?;
        save_base(&base, file, self.graphic_id, None)?;
        save_3d(&base, file)?;
        let record = EffectOf { base: &mut base, own: &mut storm };
        save_storm(&record, &EeGfxStormLists { tiles: self.tiles, drops: Vec::new() }, file)
    }
}

/// Runs `f` on the storm and its lists taken out of it (empty when it has none yet), then puts them back (made on
/// first use).
pub(crate) fn with_storm<T>(
    r: &mut EffectOf<'_, EeGfxEffectStorm>,
    f: impl FnOnce(&mut EffectOf<'_, EeGfxEffectStorm>, &mut EeGfxStormLists) -> T,
) -> T {
    let mut lists = r.own.lists.as_deref_mut().map(std::mem::take).unwrap_or_default();
    let res = f(r, &mut lists);
    **r.own.lists.get_or_insert_with(Box::default) = lists;
    res
}

impl EeGfxEffectStorm {
    /// `EEE3DStorm`'s constructor: the storm over `tiles`.
    pub fn set_tiles(&mut self, tiles: &[[i32; 2]]) {
        storm_new(self.lists.get_or_insert_with(Box::default), tiles)
    }

    /// The legacy effect archive carries the weather manager's ordered tiles.
    /// Borrow them only while reconnecting the saved storm.
    pub fn tiles(&self) -> &[[i32; 2]] {
        self.lists.as_deref().map_or(&[], |l| l.tiles.as_slice())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::effect_file_mock::TypedFile;
    use crate::gfx::effect_record::{of, own, own_mut, seen};
    use crate::gfx::effect_state::EeGfxEffectRecord;
    use ee_base::random::URandom;

    /// A map of land tiles at height x + y, water where x is 7, 0..20 square; the moves step one tile in x towards
    /// the target and the ripples are kept.
    #[derive(Default)]
    struct World {
        ripples: Vec<(f32, f32)>,
        calls: Vec<char>,
    }

    impl StormHost for World {
        fn is_water(&mut self, x: i32, _y: i32) -> bool {
            self.calls.push('w');
            x == 7
        }
        fn ground_z(&mut self, x: i32, y: i32) -> f32 {
            self.calls.push('z');
            (x + y) as f32
        }
    }
    impl RainHost for World {
        fn ripple(&mut self, x: f32, y: f32) {
            self.ripples.push((x, y));
        }
    }

    fn storm(kind: GraphicKind, tiles: &[[i32; 2]]) -> (EeGfxEffectRecord, EeGfxStormLists) {
        let r = EeGfxEffectRecord::new(kind);
        let mut l = EeGfxStormLists::default();
        storm_new(&mut l, tiles);
        (r, l)
    }

    /// The original's `GetEffectRandomLong` over a generator of its own.
    fn long(g: &mut URandom, min: i32, max: i32) -> i32 {
        let v = um::lrintf(g.generate() * (max - min) as f32 + min as f32);
        v.min(max)
    }

    #[test]
    fn defaults_and_center() {
        let (mut r, l) = storm(GraphicKind::RAIN, &[[4, 5], [6, 9], [2, 7]]);
        assert_eq!(own!(r, Storm).intensity, 1.0);
        assert_eq!(own!(r, Storm).duration, 5000);
        let mut w = World::default();
        let p = storm_center(of!(r, Storm), &l, &mut w).unwrap();
        assert_eq!((own!(r, Storm).center_x, own!(r, Storm).center_y), (4, 7));
        assert_eq!(p, Ge3DPoint { x: 4.0, y: 7.0, z: 11.0 });
        let empty = EeGfxStormLists::default();
        assert!(storm_center(of!(r, Storm), &empty, &mut w).is_none());
        assert_eq!((own!(r, Storm).center_x, own!(r, Storm).center_y), (4, 7));
    }

    #[test]
    fn set_up_center_and_radius() {
        let (mut r, l) = storm(GraphicKind::RAIN, &[[3, 4], [4, 4], [6, 5]]);
        let mut w = World::default();
        let p = storm_set_up(of!(r, Storm), &l, &mut w);
        let cx = 13.0f32 / 3.0;
        let cy = 13.0f32 / 3.0;
        assert_eq!((p.x, p.y), (cx, cy));
        assert_eq!(p.z, 8.0);
        assert_eq!(r.base.bounding_radius, (6.0 - cx).abs());
    }

    #[test]
    fn drops_spawn_fall_and_ripple_in_the_original_draw_order() {
        let rng = EffectRandom::default();
        rng.set_random_seed(77);
        let (mut r, mut l) = storm(GraphicKind::RAIN, &[[7, 1], [3, 2]]);
        own_mut!(r, Storm).fall_speed = -40.0;
        own_mut!(r, Storm).spawn_height = 10.0;
        own_mut!(r, Storm).density = 1.0;
        own_mut!(r, Storm).duration = 100_000;
        let mut w = World::default();
        let mut g = URandom { seed: 77 };
        // tick 1: elapsed 0: no target, no extra
        assert_eq!(storm_step(&rng, of!(r, Storm), &mut l, 100.0, 1.0, &mut w), Ok(()));
        assert!(l.drops.is_empty());
        assert_eq!(rng.random_seed(), 77);
        // tick 2 at 100 ms: target lrintf(2 * 100 * 0.4 * 1 * 0.001) = 0
        own_mut!(r, Storm).elapsed = 5000.0;
        // target lrintf(2 * 5000 * 0.4 * 0.001) = 4
        assert_eq!(storm_step(&rng, of!(r, Storm), &mut l, 100.0, 1.0, &mut w), Ok(()));
        assert_eq!(own!(r, Storm).count, 4);
        assert_eq!(l.drops.len(), 4);
        for d in &l.drops {
            let i = long(&mut g, 0, 1);
            let tile = [[7, 1], [3, 2]][i as usize];
            let rx = g.generate_range(0.0, 1.0);
            let ry = g.generate_range(0.0, 1.0);
            assert_eq!(d.position.x, tile[0] as f32 + rx);
            assert_eq!(d.position.y, tile[1] as f32 + ry);
            assert_eq!(d.angle, ry * TWO_PI);
            assert_eq!(d.water, tile[0] == 7);
            // fell 4 by the same tick
            assert_eq!(d.position.z, 10.0 + 0.1 * -40.0);
            assert_eq!(d.ground_z, if d.water { 0.0 } else { (tile[0] + tile[1]) as f32 });
        }
        assert_eq!(own!(r, Storm).elapsed, 5100.0);
        // the drops reach the ground (z 6 - 8 = -2): each draws 0..15, a water one ripples on 0
        own_mut!(r, Storm).fall_speed = -80.0;
        own_mut!(r, Storm).duration = 0;
        let drops = l.drops.clone();
        assert_eq!(storm_step(&rng, of!(r, Storm), &mut l, 100.0, 1.0, &mut w), Err(Stop::Ended));
        let mut ripples = Vec::new();
        for d in &drops {
            if long(&mut g, 0, 15) == 0 && d.water {
                ripples.push((d.position.x, d.position.y));
            }
        }
        assert!(l.drops.is_empty());
        assert_eq!(w.ripples, ripples);
        assert_eq!(rng.random_seed(), g.seed);
    }

    #[test]
    fn missing_count_is_unsigned_and_capped() {
        let rng = EffectRandom::default();
        let (mut r, mut l) = storm(GraphicKind::RAIN, &[[3, 3]]);
        own_mut!(r, Storm).density = 1.0;
        own_mut!(r, Storm).elapsed = 6500.0;
        own_mut!(r, Storm).count = 10;
        own_mut!(r, Storm).fall_speed = 0.0;
        own_mut!(r, Storm).spawn_height = 100.0;
        own_mut!(r, Storm).duration = 10_000_000;
        let mut w = World::default();
        // target lrintf(1 * 6500 * 0.4 * 0.001) = 3: missing |3 - 10| = 7
        let _ = storm_step(&rng, of!(r, Storm), &mut l, 0.0, 1.0, &mut w);
        assert_eq!(own!(r, Storm).count, 17);
        assert_eq!(l.drops.len(), 7);
        // far behind: at most 65
        own_mut!(r, Storm).count = 0;
        own_mut!(r, Storm).elapsed = 6500.0 + 1_000_000.0;
        let _ = storm_step(&rng, of!(r, Storm), &mut l, 0.0, 1.0, &mut w);
        assert_eq!(own!(r, Storm).count, 65);
        // none above 1400 drops
        l.drops.resize(1401, EeGfxStormDrop::default());
        let _ = storm_step(&rng, of!(r, Storm), &mut l, 0.0, 1.0, &mut w);
        assert_eq!(own!(r, Storm).count, 65);
        // past its duration and not sustained: none
        l.drops.clear();
        own_mut!(r, Storm).duration = 0;
        own_mut!(r, Storm).elapsed = 10.0;
        assert_eq!(storm_step(&rng, of!(r, Storm), &mut l, 0.0, 1.0, &mut w), Err(Stop::Ended));
        assert!(l.drops.is_empty());
        own_mut!(r, Storm).sustained = true;
        assert_eq!(storm_step(&rng, of!(r, Storm), &mut l, 0.0, 1.0, &mut w), Ok(()));
        assert!(!l.drops.is_empty());
    }

    #[test]
    fn snow_drifts_spins_and_waits_for_its_last_flake() {
        let rng = EffectRandom::default();
        rng.set_random_seed(5);
        let (mut r, mut l) = storm(GraphicKind::SNOW, &[[2, 2]]);
        own_mut!(r, Storm).spawn_height = 3.0;
        own_mut!(r, Storm).fall_speed = -1.0;
        let mut w = World::default();
        let mut g = URandom { seed: 5 };
        add_drop(&rng, seen!(r, Storm), &mut l, &mut w);
        let i = long(&mut g, 0, 0);
        assert_eq!(i, 0);
        let rx = g.generate_range(0.0, 1.0);
        let ry = g.generate_range(0.0, 1.0);
        let dx = g.generate_range(-1.0, 1.0);
        let dy = g.generate_range(-1.0, 1.0);
        let d = l.drops[0];
        assert_eq!(d.position, Ge3DPoint { x: 2.0 + rx, y: 2.0 + ry, z: 3.0 });
        assert_eq!(d.drift, Ge3DPoint { x: dx, y: dy, z: 0.0 });
        assert_eq!(d.ground_z, 4.0);
        own_mut!(r, Storm).duration = 0;
        // game speed 2: half the fall, below the ground 4 from 3 - 0.5: gone, and over (past its duration, no flake)
        assert_eq!(storm_step(&rng, of!(r, Storm), &mut l, 1000.0, 2.0, &mut w), Err(Stop::Ended));
        if g.generate() < SNOW_TURN_CHANCE {
            g.generate_range(-1.0, 1.0);
            g.generate_range(-1.0, 1.0);
        }
        assert!(l.drops.is_empty());
        assert_eq!(rng.random_seed(), g.seed);
        // a flake above the ground drifts and spins
        l.drops.push(EeGfxStormDrop {
            position: Ge3DPoint { x: 1.0, y: 1.0, z: 9.0 },
            ground_z: 0.0,
            angle: 0.5,
            water: false,
            drift: Ge3DPoint { x: 1.0, y: -1.0, z: 0.0 },
        });
        assert_eq!(storm_step(&rng, of!(r, Storm), &mut l, 1000.0, 1.0, &mut w), Ok(()));
        let f = l.drops[0];
        assert_eq!(f.position.z, 8.0);
        assert_eq!(f.angle, 0.5 + SNOW_SPIN);
        let turned = g.generate() < SNOW_TURN_CHANCE;
        let (mx, my) = if turned { (g.generate_range(-1.0, 1.0), g.generate_range(-1.0, 1.0)) } else { (1.0, -1.0) };
        assert_eq!(f.position.x, mx * SNOW_DRIFT + 1.0);
        assert_eq!(f.position.y, my * SNOW_DRIFT + 1.0);
    }

    #[test]
    fn rumble_timer() {
        let rng = EffectRandom::default();
        rng.set_random_seed(9);
        let mut r = EeGfxEffectRecord::new(GraphicKind::RAIN);
        let mut g = URandom { seed: 9 };
        rain_new(&rng, of!(r, Storm));
        assert_eq!(own!(r, Storm).rumble_delay, g.generate_range(0.0, 0.25) * RAIN_RUMBLE_DELAY);
        own_mut!(r, Storm).rumble_delay = 150.0;
        assert_eq!(rain_rumble(&rng, of!(r, Storm), 100.0), None);
        assert_eq!(own!(r, Storm).rumble_delay, 50.0);
        let which = rain_rumble(&rng, of!(r, Storm), 100.0);
        assert_eq!(which, Some(if long(&mut g, 0, 10) > 4 { Thunder::First } else { Thunder::Second }));
        let next = (um::floor(g.generate_range(0.0, 1.0) * RAIN_RUMBLE_DELAY) + 5000) as f32;
        assert_eq!(own!(r, Storm).rumble_delay, next);
        assert_eq!(rng.random_seed(), g.seed);
    }

    #[test]
    fn repair_respawns_at_random_heights() {
        let rng = EffectRandom::default();
        rng.set_random_seed(31);
        let (mut r, mut l) = storm(GraphicKind::RAIN, &[[1, 1], [2, 2]]);
        own_mut!(r, Storm).loaded = 3;
        own_mut!(r, Storm).spawn_height = 20.0;
        let mut w = World::default();
        let mut g = URandom { seed: 31 };
        storm_repair(&rng, of!(r, Storm), &mut l, &mut w);
        assert_eq!(l.drops.len(), 3);
        for _ in 0..3 {
            long(&mut g, 0, 1);
            g.generate_range(0.0, 1.0);
            g.generate_range(0.0, 1.0);
        }
        for d in &l.drops {
            assert_eq!(d.position.z, g.generate() * 20.0);
        }
        assert_eq!(own!(r, Storm).loaded, 0);
        assert!(own!(r, Storm).restored);
        assert_eq!(own!(r, Storm).count, 0);
        assert_eq!(rng.random_seed(), g.seed);
    }

    #[test]
    fn save_and_load_round_trip_both_kinds() {
        for kind in [GraphicKind::RAIN, GraphicKind::SNOW] {
            let (mut r, mut l) = storm(kind, &[[1, 2], [3, 4]]);
            own_mut!(r, Storm).elapsed = 1234.5;
            own_mut!(r, Storm).center_x = 2;
            own_mut!(r, Storm).center_y = 3;
            own_mut!(r, Storm).intensity = 0.75;
            own_mut!(r, Storm).sustained = true;
            own_mut!(r, Storm).count = 42;
            own_mut!(r, Storm).rumble_delay = 777.0;
            r.base.transformation.m[0][3] = 2.0;
            r.base.transformation.m[1][3] = 3.0;
            r.base.transformation.m[2][3] = 1.5;
            r.base.bounding_radius = 1.25;
            l.drops.resize(5, EeGfxStormDrop::default());
            let mut m = TypedFile::default();
            assert_eq!(save_storm(seen!(r, Storm), &l, &mut m), Ok(()));
            let types: String = m.items.iter().map(|x| x.0).collect();
            let rain = if kind == GraphicKind::RAIN { "f" } else { "" };
            assert_eq!(types, format!("fuiiiiiifbu{rain}ffffu"));
            let mut back = EeGfxEffectRecord::new(kind);
            let mut bl = EeGfxStormLists::default();
            assert_eq!(load_storm(of!(back, Storm), &mut bl, &mut m), Ok(()));
            assert_eq!(bl.tiles, l.tiles);
            assert!(bl.drops.is_empty());
            assert_eq!(own!(back, Storm).elapsed, 1234.5);
            assert_eq!((own!(back, Storm).center_x, own!(back, Storm).center_y), (2, 3));
            assert_eq!(own!(back, Storm).intensity, 0.75);
            assert!(own!(back, Storm).sustained);
            assert_eq!(own!(back, Storm).count, 42);
            assert_eq!(own!(back, Storm).rumble_delay, if kind == GraphicKind::RAIN { 777.0 } else { 0.0 });
            assert_eq!(back.base.bounding_radius, 1.25);
            assert_eq!(own!(back, Storm).loaded, 5);
            // the most drops that fall at a time, and one more
            for (drops, loaded) in [(1465, Ok(())), (1466, Err(Error::Failed))] {
                l.drops.resize(drops, EeGfxStormDrop::default());
                let mut m = TypedFile::default();
                assert_eq!(save_storm(seen!(r, Storm), &l, &mut m), Ok(()));
                assert_eq!(load_storm(of!(back, Storm), &mut EeGfxStormLists::default(), &mut m), loaded);
            }
            l.drops.truncate(5);
            // a failed write stops there; a failed read too, the tiles read so far kept
            let mut f = TypedFile { fail_at: Some(3), ..TypedFile::default() };
            assert_eq!(save_storm(seen!(r, Storm), &l, &mut f), Err(Error::Failed));
            assert_eq!(f.items.len(), 3);
            let mut g = TypedFile { items: m.items.clone(), fail_at: Some(4), ..TypedFile::default() };
            let mut gl = EeGfxStormLists::default();
            let mut short = EeGfxEffectRecord::new(kind);
            assert_eq!(load_storm(of!(short, Storm), &mut gl, &mut g), Err(Error::EndOfFile));
            assert_eq!(gl.tiles, vec![[1, 2]]);
        }
    }

    #[test]
    fn draws_copy_the_drops() {
        let mut l = EeGfxStormLists::default();
        l.drops.push(EeGfxStormDrop {
            position: Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 },
            ground_z: 0.0,
            angle: 0.5,
            water: true,
            drift: Ge3DPoint::default(),
        });
        let mut out = [EeGfxStormDraw::default(); 1];
        storm_draws(&l, &mut out);
        assert_eq!(out[0], EeGfxStormDraw { position: Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 }, angle: 0.5, water: true });
    }

    #[test]
    fn storms_own_their_tiles() {
        let mut storm = EeGfxEffectStorm::default();
        assert!(storm.tiles().is_empty());
        let tiles = [[1, 2], [3, 4]];
        storm.set_tiles(&tiles);
        assert_eq!(storm.tiles(), tiles);
        storm.set_tiles(&[[2, 2], [4, 4]]);
        assert_eq!(storm.tiles(), [[2, 2], [4, 4]]);
        assert!(storm.lists.expect("made with the tiles").drops.is_empty());
    }
}
