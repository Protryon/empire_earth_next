//! Energy wall host queries, save format and queued appearance. The
//! simulation determines post geometry, scan timing and neighbor order.

use crate::gfx::effect_kinds::EffectKind;
use crate::gfx::effect_state::SaveVersion;
use ee_base::math::types::Ge3DPoint;
use ee_sim::world::effect_store::wall::EnergyWall;

use crate::gfx::draw_list::DrawList;
use crate::gfx::effect_rising::{EeGfxEffect3DOp, EeGfxGraphicFacts, Effect3DHost};
use crate::gfx::effect_state::{load_point, save_point, EeGfxEffectRecord, EffectFile};
use crate::gfx::effects::EeGfxColor;

/// `kEffect3DEnergyWall`
pub const EE_GFX_EFFECT_KIND_ENERGY_WALL: EffectKind = EffectKind(0x34);

/// `kErrorOK`.
const OK: i32 = 0;

/// Saved simulation state alongside the renderer's queued appearance.
#[derive(Clone, Debug, PartialEq)]
pub struct EeGfxEffectWall {
    pub state: EnergyWall,
    /// The free camera rescans neighbors for display only. Never replace the
    /// saved segment heights and mask between simulation scans.
    free_camera: Option<Box<EnergyWall>>,
    /// `mSeen`: seen only through a doppelganger since the last queue (the texture frame restarts)
    pub seen: bool,
    /// `mAlpha`, `mGateAlpha`: the strips' and the gate's (the queue's)
    pub alpha: f32,
    pub gate_alpha: f32,
    /// `mTextureOffset`: the animation frame's (the queue's)
    pub offset_u: f32,
    pub offset_v: f32,
    /// `mColor`: the owner's (the queue's; `GEColor()`'s white before)
    pub color: EeGfxColor,
}

impl Default for EeGfxEffectWall {
    fn default() -> EeGfxEffectWall {
        EeGfxEffectWall {
            state: EnergyWall::default(),
            free_camera: None,
            seen: false,
            alpha: 0.0,
            gate_alpha: 0.0,
            offset_u: 0.0,
            offset_v: 0.0,
            color: EeGfxColor { red: 1.0, green: 1.0, blue: 1.0 },
        }
    }
}

/// The friendly wall pieces a segment reaches.
pub trait WallHost {
    /// the height of the last living, finished wall piece or gate side part of the wall's owner on the tile
    fn wall_piece(&mut self, x: i32, y: i32) -> Option<f32>;
}

/// `FindSegments`: the segments towards the friendly wall pieces around each post, their ends raised to the piece
/// (`height`: the graphic effect's `GetParam6()`).
fn wall_find_segments<H: WallHost>(wall: &mut EnergyWall, height: f32, host: &mut H) {
    for segment in wall.search() {
        let [x, y] = segment.tile;
        if let Some(z) = host.wall_piece(x, y) {
            wall.connect(segment, height, z);
        }
    }
}

/// `Step`'s timer (after the C++ placed an unplaced wall): whether the segments are due again (every 500 ms).
pub fn wall_step(r: &mut EeGfxEffectRecord, tick_time: f32) -> bool {
    r.wall.state.scan_due(tick_time)
}

/// `Load`'s own reads (0.250 on) after `EEEffect3D::Load`'s and the graphic's media load (`media`: its result, the
/// reads only after it succeeded): the gate flag, the ten points, the segments, the timer, the placed flag; the
/// first error.
pub fn load_wall<F: EffectFile>(r: &mut EeGfxEffectRecord, f: &mut F, media: i32) -> i32 {
    let w = &mut r.wall;
    let mut res = media;
    if res == OK {
        res = f.read_bool(&mut w.state.gate);
    }
    if res == OK {
        for p in &mut w.state.points {
            res = load_point(f, p);
            if res != OK {
                break;
            }
        }
    }
    if res == OK {
        res = f.read_u32(&mut w.state.segments);
    }
    if res == OK {
        res = f.read_i32(&mut w.state.timer);
    }
    if res == OK {
        res = f.read_bool(&mut w.state.placed);
    }
    res
}

/// `LoadOldVersion`'s reads (files before 0.250) after the media load: two points, a float, the placed flag (all
/// dropped), the gate flag, 18 points (dropped), the segments, the timer; the wall is placed again.
pub fn load_wall_old<F: EffectFile>(r: &mut EeGfxEffectRecord, f: &mut F, media: i32) -> i32 {
    let w = &mut r.wall;
    let mut res = media;
    let mut point = Ge3DPoint::default();
    if res == OK {
        res = load_point(f, &mut point);
        if res == OK {
            res = load_point(f, &mut point);
        }
    }
    if res == OK {
        let mut value = 0.0f32;
        res = f.read_f32(&mut value);
    }
    if res == OK {
        res = f.read_bool(&mut w.state.placed);
    }
    if res == OK {
        res = f.read_bool(&mut w.state.gate);
        if res == OK {
            for _ in 0..18 {
                res = load_point(f, &mut point);
                if res != OK {
                    break;
                }
            }
            if res == OK {
                res = f.read_u32(&mut w.state.segments);
            }
            if res == OK {
                res = f.read_i32(&mut w.state.timer);
            }
        }
    } else {
        w.state.gate = false;
    }
    w.state.placed = false;
    res
}

/// `Save`'s own writes after `EEEffect3D::Save`'s.
pub fn save_wall<F: EffectFile>(r: &EeGfxEffectRecord, f: &mut F) -> i32 {
    let w = &r.wall;
    let mut res = f.write_bool(w.state.gate);
    if res != OK {
        return res;
    }
    for p in &w.state.points {
        res = save_point(f, p);
        if res != OK {
            return res;
        }
    }
    res = f.write_u32(w.state.segments);
    if res != OK {
        return res;
    }
    res = f.write_i32(w.state.timer);
    if res != OK {
        return res;
    }
    f.write_bool(w.state.placed)
}

/// The segment search over the effect host's wall pieces.
struct Pieces<'a, H: Effect3DHost>(&'a mut H);

impl<H: Effect3DHost> WallHost for Pieces<'_, H> {
    fn wall_piece(&mut self, x: i32, y: i32) -> Option<f32> {
        self.0.wall_piece(x, y)
    }
}

/// `Place`: the posts (a gate's two end parts, else the unit) raised by param 6, the segment ends, the effect at the
/// unit's place with its location's orientation, its bounding radius.
fn place<H: Effect3DHost>(r: &mut EeGfxEffectRecord, g: &EeGfxGraphicFacts, h: &mut H) {
    let position = h.complex_position();
    let posts = h.wall_gate_posts();
    r.wall.state.place_posts(position, posts, g.param6);
    let mut t = h.unit_location();
    let at = h.complex_position();
    t.m[0][3] = at.x;
    t.m[1][3] = at.y;
    t.m[2][3] = at.z;
    r.transformation = t;
    h.move_to_transformation(r);
    r.bounding_radius = 2.828;
}

/// `FindSegments` (the posts' friendly wall pieces through the host).
fn find_segments<H: Effect3DHost>(r: &mut EeGfxEffectRecord, g: &EeGfxGraphicFacts, h: &mut H) {
    // SAFETY: the virtuals' contract; the host's wall pieces do not read the record
    wall_find_segments(&mut r.wall.state, g.param6, &mut Pieces(h))
}

/// The energy wall's virtuals (kind 0x34, `EEE3DEnergyWall`, deleted):
/// - made on a unit, it is placed and finds its segments; a load-time wall unplaced by an old file is placed again
///   at its next step, and the segments are found again every 500 ms;
/// - queued (4) once placed: its segments again under a free camera, a gate's alpha by how open it is, the alpha
///   (0 for a cloaked enemy), the owner's colour and the texture frame (a random one under a free camera, 0 once
///   after the wall was seen only through a doppelganger, else the game time);
/// - pass 6: a ground strip from each post to each segment end found, and across a gate.
///
/// # Safety
/// As `effect_rising::effect3d`.
pub fn wall<H: Effect3DHost>(
    op: EeGfxEffect3DOp,
    r: &mut EeGfxEffectRecord,
    g: &EeGfxGraphicFacts,
    h: &mut H,
    x: &mut DrawList,
) -> i32 {
    match op {
        EeGfxEffect3DOp::Create => {
            place(r, g, h);
            find_segments(r, g, h);
            0
        }
        EeGfxEffect3DOp::SetUp => h.load_media(),
        EeGfxEffect3DOp::Queue => {
            // SAFETY (every access below): the function's contract; no reference lives across a host call
            if !r.wall.state.placed {
                return 0;
            }
            let res = h.base_queue(r);
            if res != 0 {
                return res;
            }
            if g.free_camera {
                let wall = r.wall.free_camera.get_or_insert_with(Box::default);
                **wall = r.wall.state;
                wall_find_segments(wall, g.param6, &mut Pieces(h));
            } else {
                r.wall.free_camera = None;
            }
            if let Some(open) = h.gate_open() {
                r.wall.gate_alpha = (1.0 - open) * (g.param3 - g.param2) + g.param2;
            }
            r.wall.alpha = g.param3;
            if h.unit_hidden() {
                {
                    r.wall.alpha = 0.0;
                    r.wall.gate_alpha = 0.0;
                }
            }
            let color = h.player_color();
            r.wall.color = color;
            let frame = if g.free_camera {
                ee_base::math::um::lrintf(r.frame_random(g.game_time_bits).generate() * 32.0)
            } else if r.wall.seen {
                r.wall.seen = false;
                0
            } else {
                g.game_time_bits as i32
            };
            let w = &mut r.wall;
            w.offset_u = (frame & 7) as f32 * 0.14;
            w.offset_v = (frame >> 2 & 7) as f32 * 0.14;
            h.queue(4);
            0
        }
        EeGfxEffect3DOp::DrawPass6 => {
            let w = &r.wall;
            let state = w.free_camera.as_deref().unwrap_or(&w.state);
            let size = (g.param4, g.param5);
            let offset = (w.offset_u, w.offset_v);
            for i in 1..5 {
                if state.segments & (1 << i) != 0 {
                    x.ground_strip(
                        &state.points[0],
                        &state.points[i],
                        g.param1,
                        w.color,
                        offset,
                        size,
                        w.alpha,
                        1.0,
                        g.alpha_ref,
                    );
                }
            }
            if !state.gate {
                return 0;
            }
            x.ground_strip(
                &state.points[0],
                &state.points[9],
                g.param1,
                w.color,
                offset,
                size,
                w.gate_alpha,
                1.0,
                g.alpha_ref,
            );
            for i in 5..9 {
                if state.segments & (1 << i) != 0 {
                    x.ground_strip(
                        &state.points[9],
                        &state.points[i],
                        g.param1,
                        w.color,
                        offset,
                        size,
                        w.alpha,
                        1.0,
                        g.alpha_ref,
                    );
                }
            }
            0
        }
        EeGfxEffect3DOp::Step => {
            if !r.wall.state.placed {
                place(r, g, h);
            }
            if wall_step(r, g.tick_time) {
                find_segments(r, g, h);
            }
            0
        }
        _ => 0,
    }
}

/// The energy wall's `Load` (after the base's, whose result is ignored: the media's result, then the wall's reads,
/// the files before 0.250 through `load_wall_old`) and `Save` (the base's error stops it).
#[allow(clippy::too_many_arguments)]
pub fn wall_file<H: Effect3DHost, F: EffectFile>(
    load: bool,
    base: i32,
    r: &mut EeGfxEffectRecord,
    f: &mut F,
    version: SaveVersion,
    h: &mut H,
) -> i32 {
    if !load {
        return if base != OK { base } else { save_wall(r, f) };
    }
    let media = h.load_media();
    if version < SaveVersion::minor(0xfa) {
        load_wall_old(r, f, media)
    } else {
        load_wall(r, f, media)
    }
}

#[cfg(test)]
#[path = "effect_wall_tests.rs"]
mod effect_tests;

#[cfg(test)]
mod tests {
    use super::*;

    /// Wall pieces at height 2 on the tiles left of and above-left of (10, 10) and at height 5 left of (20, 10).
    struct Map(Vec<(i32, i32)>);

    impl WallHost for Map {
        fn wall_piece(&mut self, x: i32, y: i32) -> Option<f32> {
            self.0.push((x, y));
            match (x, y) {
                (9, 10) | (9, 9) => Some(2.0),
                (19, 10) => Some(5.0),
                _ => None,
            }
        }
    }

    fn wall(gate: bool) -> EeGfxEffectRecord {
        let mut r = EeGfxEffectRecord::new(EffectKind(0x37));
        r.wall.state.points[0] = Ge3DPoint { x: 10.5, y: 10.5, z: 1.0 };
        r.wall.state.points[9] = Ge3DPoint { x: 20.5, y: 10.5, z: 1.0 };
        r.wall.state.gate = gate;
        r.wall.state.segments = 0xff;
        r.wall.state.timer = 77;
        r.wall.state.place();
        r
    }

    #[test]
    fn place_sets_the_ends_around_the_posts() {
        let r = wall(false);
        assert_eq!((r.wall.state.timer, r.wall.state.segments, r.wall.state.placed), (0, 0, true));
        assert_eq!((r.wall.state.points[1].x, r.wall.state.points[1].y), (9.5, 10.5));
        assert_eq!((r.wall.state.points[4].x, r.wall.state.points[4].y), (11.5, 9.5));
        assert_eq!(r.wall.state.points[5], Ge3DPoint::default());
        let g = wall(true);
        assert_eq!((g.wall.state.points[6].x, g.wall.state.points[6].y), (19.5, 9.5));
        assert_eq!((g.wall.state.points[8].x, g.wall.state.points[8].y), (21.5, 9.5));
    }

    #[test]
    fn segments_reach_the_owners_pieces() {
        let mut r = wall(false);
        let mut m = Map(Vec::new());
        wall_find_segments(&mut r.wall.state, 0.5, &mut m);
        assert_eq!(m.0, vec![(9, 10), (9, 9), (10, 9), (11, 9)]);
        assert_eq!(r.wall.state.segments, 0b110);
        assert_eq!((r.wall.state.points[1].z, r.wall.state.points[2].z), (2.5, 2.5));
        let mut g = wall(true);
        let mut m = Map(Vec::new());
        wall_find_segments(&mut g.wall.state, 0.5, &mut m);
        assert_eq!(m.0.len(), 8);
        assert_eq!(g.wall.state.segments, 0b10_0110);
        assert_eq!(g.wall.state.points[5].z, 5.5);
    }

    #[test]
    fn the_timer_runs_every_500_ms() {
        let mut r = wall(false);
        assert!(wall_step(&mut r, 100.9));
        assert_eq!(r.wall.state.timer, 500);
        for _ in 0..4 {
            assert!(!wall_step(&mut r, 100.9));
        }
        assert!(wall_step(&mut r, 100.9));
    }

    #[derive(Default)]
    struct Mem {
        items: Vec<(char, u32)>,
        at: usize,
    }

    impl Mem {
        fn read(&mut self, ty: char) -> Result<u32, i32> {
            let Some(&(t, v)) = self.items.get(self.at) else { return Err(3) };
            assert_eq!(t, ty, "item {}", self.at);
            self.at += 1;
            Ok(v)
        }
    }

    impl EffectFile for Mem {
        fn is_open(&mut self) -> bool {
            true
        }
        fn read_u32(&mut self, v: &mut u32) -> i32 {
            self.read('u').map(|x| *v = x).err().unwrap_or(0)
        }
        fn read_i32(&mut self, v: &mut i32) -> i32 {
            self.read('i').map(|x| *v = x as i32).err().unwrap_or(0)
        }
        fn read_f32(&mut self, v: &mut f32) -> i32 {
            self.read('f').map(|x| *v = f32::from_bits(x)).err().unwrap_or(0)
        }
        fn read_bool(&mut self, v: &mut bool) -> i32 {
            self.read('b').map(|x| *v = x != 0).err().unwrap_or(0)
        }
        fn write_u32(&mut self, v: u32) -> i32 {
            self.items.push(('u', v));
            0
        }
        fn write_i32(&mut self, v: i32) -> i32 {
            self.items.push(('i', v as u32));
            0
        }
        fn write_f32(&mut self, v: f32) -> i32 {
            self.items.push(('f', v.to_bits()));
            0
        }
        fn write_bool(&mut self, v: bool) -> i32 {
            self.items.push(('b', v as u32));
            0
        }
    }

    #[test]
    fn save_and_load_round_trip() {
        let mut r = wall(true);
        r.wall.state.segments = 0b1010;
        r.wall.state.timer = 123;
        let mut m = Mem::default();
        assert_eq!(save_wall(&r, &mut m), 0);
        assert_eq!(m.items.len(), 1 + 30 + 3);
        let mut back = EeGfxEffectRecord::new(EffectKind(0x37));
        assert_eq!(load_wall(&mut back, &mut m, 0), 0);
        assert_eq!(back.wall, r.wall);
        // a failed media load: nothing read
        let mut none = EeGfxEffectRecord::new(EffectKind(0x37));
        let mut m2 = Mem::default();
        assert_eq!(load_wall(&mut none, &mut m2, 6), 6);
        assert_eq!(m2.at, 0);
    }

    #[test]
    fn old_files_drop_their_points_and_place_again() {
        let mut m = Mem::default();
        for _ in 0..6 {
            m.items.push(('f', 1.0f32.to_bits()));
        }
        m.items.push(('f', 0));
        m.items.push(('b', 1));
        m.items.push(('b', 1));
        for _ in 0..54 {
            m.items.push(('f', 2.0f32.to_bits()));
        }
        m.items.push(('u', 0b11));
        m.items.push(('i', 250));
        let mut r = EeGfxEffectRecord::new(EffectKind(0x37));
        assert_eq!(load_wall_old(&mut r, &mut m, 0), 0);
        assert_eq!(m.at, m.items.len());
        assert_eq!(
            (r.wall.state.gate, r.wall.state.placed, r.wall.state.segments, r.wall.state.timer),
            (true, false, 0b11, 250)
        );
        assert_eq!(r.wall.state.points, [Ge3DPoint::default(); 10]);
        // a short file before the gate flag: no gate
        let mut short = Mem { items: vec![('f', 0)], at: 0 };
        let mut s = EeGfxEffectRecord::new(EffectKind(0x37));
        s.wall.state.gate = true;
        assert_eq!(load_wall_old(&mut s, &mut short, 0), 3);
        assert!(!s.wall.state.gate);
    }
}
