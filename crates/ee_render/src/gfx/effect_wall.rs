//! Energy wall host queries, save format and queued appearance. The
//! simulation determines post geometry, scan timing and neighbor order.

use crate::gfx::effect_kinds::EffectKind;
use crate::gfx::effect_state::{OpResult, SaveVersion};
use ee_base::fs::{FileIo, Result};
use ee_sim::world::effect_store::wall::EnergyWall;

use crate::gfx::draw_list::DrawList;
use crate::gfx::effect_rising::{EeGfxEffect3DOp, EeGfxGraphicFacts, Effect3DHost};
use crate::gfx::effect_state::{load_point, save_point, EffectOf};
use crate::gfx::effects::EeGfxColor;

/// `kEffect3DEnergyWall`
pub const EE_GFX_EFFECT_KIND_ENERGY_WALL: EffectKind = EffectKind(0x34);

/// Saved simulation state alongside the renderer's queued appearance.
#[derive(Clone, Debug, PartialEq)]
pub struct EeGfxEffectWall {
    pub state: EnergyWall,
    /// The free camera rescans neighbors for display only. Never replace the
    /// saved segment heights and mask between simulation scans.
    free_camera: Option<Box<EnergyWall>>,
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
pub fn wall_step(r: &mut EffectOf<'_, EeGfxEffectWall>, tick_time: f32) -> bool {
    r.own.state.scan_due(tick_time)
}

/// `Load`'s own reads (0.250 on) after `EEEffect3D::Load`'s and the graphic's media load (`media`: its result, the
/// reads only after it succeeded): the gate flag, the ten points, the segments, the timer, the placed flag; the
/// first error.
pub fn load_wall<F: FileIo>(r: &mut EffectOf<'_, EeGfxEffectWall>, f: &mut F) -> Result<()> {
    let w = &mut r.own.state;
    w.gate = f.read_bool()?;
    for p in &mut w.points {
        *p = load_point(f)?;
    }
    w.segments = f.read_u32()?;
    w.timer = f.read_i32()?;
    w.placed = f.read_bool()?;
    Ok(())
}

/// `LoadOldVersion`'s reads (files before 0.250) after the media load: two points, a float, the placed flag (all
/// dropped), the gate flag, 18 points (dropped), the segments, the timer; the wall is placed again.
pub fn load_wall_old<F: FileIo>(r: &mut EffectOf<'_, EeGfxEffectWall>, f: &mut F) -> Result<()> {
    let w = &mut r.own.state;
    w.placed = false;
    let mut dropped = || {
        load_point(f)?;
        load_point(f)?;
        f.read_f32()?;
        f.read_bool()
    };
    if let Err(error) = dropped() {
        w.gate = false;
        return Err(error);
    }
    w.gate = f.read_bool()?;
    for _ in 0..18 {
        load_point(f)?;
    }
    w.segments = f.read_u32()?;
    w.timer = f.read_i32()?;
    Ok(())
}

/// `Save`'s own writes after `EEEffect3D::Save`'s.
pub fn save_wall<F: FileIo>(r: &EffectOf<'_, EeGfxEffectWall>, f: &mut F) -> Result<()> {
    let w = &r.own.state;
    f.write_bool(w.gate)?;
    w.points.iter().try_for_each(|p| save_point(f, p))?;
    f.write_u32(w.segments)?;
    f.write_i32(w.timer)?;
    f.write_bool(w.placed)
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
fn place<H: Effect3DHost>(r: &mut EffectOf<'_, EeGfxEffectWall>, g: &EeGfxGraphicFacts, h: &mut H) {
    let position = h.complex_position();
    let posts = h.wall_gate_posts();
    r.own.state.place_posts(position, posts, g.param6);
    let mut t = h.unit_location();
    let at = h.complex_position();
    t.m[0][3] = at.x;
    t.m[1][3] = at.y;
    t.m[2][3] = at.z;
    r.base.transformation = t;
    h.move_to_transformation(r.base);
    r.base.bounding_radius = 2.828;
}

/// `FindSegments` (the posts' friendly wall pieces through the host).
fn find_segments<H: Effect3DHost>(r: &mut EffectOf<'_, EeGfxEffectWall>, g: &EeGfxGraphicFacts, h: &mut H) {
    wall_find_segments(&mut r.own.state, g.param6, &mut Pieces(h))
}

/// The energy wall's virtuals (kind 0x34, `EEE3DEnergyWall`, deleted):
/// - made on a unit, it is placed and finds its segments; a load-time wall unplaced by an old file is placed again
///   at its next step, and the segments are found again every 500 ms;
/// - queued (4) once placed: its segments again under a free camera, a gate's alpha by how open it is, the alpha
///   (0 for a cloaked enemy), the owner's colour and the texture frame (a random one under a free camera, 0 once
///   after the wall was seen only through a doppelganger, else the game time);
/// - pass 6: a ground strip from each post to each segment end found, and across a gate.
pub fn wall<H: Effect3DHost>(
    op: EeGfxEffect3DOp,
    r: &mut EffectOf<'_, EeGfxEffectWall>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
    x: &mut DrawList,
) -> OpResult {
    match op {
        EeGfxEffect3DOp::Create(_) => {
            place(r, g, h);
            find_segments(r, g, h);
            Ok(())
        }
        EeGfxEffect3DOp::SetUp => Ok(h.load_media()?),
        EeGfxEffect3DOp::Queue => {
            if !r.own.state.placed {
                return Ok(());
            }
            h.base_queue(r.base)?;
            if g.free_camera {
                let wall = r.own.free_camera.get_or_insert_with(Box::default);
                **wall = r.own.state;
                wall_find_segments(wall, g.param6, &mut Pieces(h));
            } else {
                r.own.free_camera = None;
            }
            if let Some(open) = h.gate_open() {
                r.own.gate_alpha = (1.0 - open) * (g.param3 - g.param2) + g.param2;
            }
            r.own.alpha = g.param3;
            if h.unit_hidden() {
                {
                    r.own.alpha = 0.0;
                    r.own.gate_alpha = 0.0;
                }
            }
            let color = h.player_color();
            r.own.color = color;
            let frame = if g.free_camera {
                ee_base::math::um::lrintf(r.base.frame_random(g.game_time_bits).generate() * 32.0)
            } else if std::mem::take(&mut r.base.remembered) {
                0
            } else {
                g.game_time_bits as i32
            };
            let w = &mut *r.own;
            w.offset_u = (frame & 7) as f32 * 0.14;
            w.offset_v = (frame >> 2 & 7) as f32 * 0.14;
            h.queue(4);
            Ok(())
        }
        EeGfxEffect3DOp::DrawPass6 => {
            let w = &*r.own;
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
                return Ok(());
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
            Ok(())
        }
        EeGfxEffect3DOp::Step => {
            if !r.own.state.placed {
                place(r, g, h);
            }
            if wall_step(r, g.tick_time) {
                find_segments(r, g, h);
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// The energy wall's `Load` (after the base's, whose result is ignored: the media's result, then the wall's reads,
/// the files before 0.250 through `load_wall_old`) and `Save` (the base's error stops it).
#[allow(clippy::too_many_arguments)]
pub fn wall_file<H: Effect3DHost, F: FileIo>(
    load: bool,
    base: Result<()>,
    r: &mut EffectOf<'_, EeGfxEffectWall>,
    f: &mut F,
    version: SaveVersion,
    h: &mut H,
) -> Result<()> {
    if !load {
        base?;
        return save_wall(r, f);
    }
    let media = h.load_media();
    if version < SaveVersion::minor(0xfa) {
        if media.is_err() {
            (r.own.state.gate, r.own.state.placed) = (false, false);
        }
        media?;
        load_wall_old(r, f)
    } else {
        media?;
        load_wall(r, f)
    }
}

#[cfg(test)]
#[path = "effect_wall_tests.rs"]
mod effect_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::effect_file_mock::TypedFile;
    use crate::gfx::effect_record::{of, own, own_mut, seen};
    use crate::gfx::effect_state::EeGfxEffectRecord;
    use ee_base::fs::Error;
    use ee_base::math::types::Ge3DPoint;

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
        let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_ENERGY_WALL);
        own_mut!(r, Wall).state.points[0] = Ge3DPoint { x: 10.5, y: 10.5, z: 1.0 };
        own_mut!(r, Wall).state.points[9] = Ge3DPoint { x: 20.5, y: 10.5, z: 1.0 };
        own_mut!(r, Wall).state.gate = gate;
        own_mut!(r, Wall).state.segments = 0xff;
        own_mut!(r, Wall).state.timer = 77;
        own_mut!(r, Wall).state.place();
        r
    }

    #[test]
    fn place_sets_the_ends_around_the_posts() {
        let r = wall(false);
        assert_eq!((own!(r, Wall).state.timer, own!(r, Wall).state.segments, own!(r, Wall).state.placed), (0, 0, true));
        assert_eq!((own!(r, Wall).state.points[1].x, own!(r, Wall).state.points[1].y), (9.5, 10.5));
        assert_eq!((own!(r, Wall).state.points[4].x, own!(r, Wall).state.points[4].y), (11.5, 9.5));
        assert_eq!(own!(r, Wall).state.points[5], Ge3DPoint::default());
        let g = wall(true);
        assert_eq!((own!(g, Wall).state.points[6].x, own!(g, Wall).state.points[6].y), (19.5, 9.5));
        assert_eq!((own!(g, Wall).state.points[8].x, own!(g, Wall).state.points[8].y), (21.5, 9.5));
    }

    #[test]
    fn segments_reach_the_owners_pieces() {
        let mut r = wall(false);
        let mut m = Map(Vec::new());
        wall_find_segments(&mut own_mut!(r, Wall).state, 0.5, &mut m);
        assert_eq!(m.0, vec![(9, 10), (9, 9), (10, 9), (11, 9)]);
        assert_eq!(own!(r, Wall).state.segments, 0b110);
        assert_eq!((own!(r, Wall).state.points[1].z, own!(r, Wall).state.points[2].z), (2.5, 2.5));
        let mut g = wall(true);
        let mut m = Map(Vec::new());
        wall_find_segments(&mut own_mut!(g, Wall).state, 0.5, &mut m);
        assert_eq!(m.0.len(), 8);
        assert_eq!(own!(g, Wall).state.segments, 0b10_0110);
        assert_eq!(own!(g, Wall).state.points[5].z, 5.5);
    }

    #[test]
    fn the_timer_runs_every_500_ms() {
        let mut r = wall(false);
        assert!(wall_step(of!(r, Wall), 100.9));
        assert_eq!(own!(r, Wall).state.timer, 500);
        for _ in 0..4 {
            assert!(!wall_step(of!(r, Wall), 100.9));
        }
        assert!(wall_step(of!(r, Wall), 100.9));
    }

    #[test]
    fn save_and_load_round_trip() {
        let mut r = wall(true);
        own_mut!(r, Wall).state.segments = 0b1010;
        own_mut!(r, Wall).state.timer = 123;
        let mut m = TypedFile::default();
        assert_eq!(save_wall(seen!(r, Wall), &mut m), Ok(()));
        assert_eq!(m.items.len(), 1 + 30 + 3);
        let mut back = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_ENERGY_WALL);
        assert_eq!(load_wall(of!(back, Wall), &mut m), Ok(()));
        assert_eq!(own!(back, Wall), own!(r, Wall));
    }

    #[test]
    fn old_files_drop_their_points_and_place_again() {
        let mut m = TypedFile::default();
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
        let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_ENERGY_WALL);
        assert_eq!(load_wall_old(of!(r, Wall), &mut m), Ok(()));
        assert_eq!(m.at, m.items.len());
        assert_eq!(
            (
                own!(r, Wall).state.gate,
                own!(r, Wall).state.placed,
                own!(r, Wall).state.segments,
                own!(r, Wall).state.timer
            ),
            (true, false, 0b11, 250)
        );
        assert_eq!(own!(r, Wall).state.points, [Ge3DPoint::default(); 10]);
        // a short file before the gate flag: no gate
        let mut short = TypedFile { items: vec![('f', 0)], ..TypedFile::default() };
        let mut s = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_ENERGY_WALL);
        own_mut!(s, Wall).state.gate = true;
        assert_eq!(load_wall_old(of!(s, Wall), &mut short), Err(Error::EndOfFile));
        assert!(!own!(s, Wall).state.gate);
    }
}
