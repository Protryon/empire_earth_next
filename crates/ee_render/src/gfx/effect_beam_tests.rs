//! `effect_beam.rs`'s tests: the citizen beam's virtuals over a mock host and the logging rasterizer, its Load and
//! Save.

use super::*;
use crate::gfx::effect_file_mock::WordFile;
use crate::gfx::effect_record::{of, own, own_mut, seen};
use crate::gfx::effect_rising::{effect3d, effect3d_file};
use crate::gfx::effect_state::EeGfxEffectRecord;
use crate::gfx::effect_state::EffectBase;
use crate::gfx::effect_state::SaveVersion;
use crate::gfx::raster::{EeGfxModel, EeGfxTexture, LogRaster};
use ee_base::fs::Error;
use ee_base::math::types::GeVector;

#[derive(Default)]
struct Host {
    calls: Vec<String>,
    unit: EeGfxBeamUnit,
    hidden: bool,
    media: Option<Error>,
}

impl Effect3DHost for Host {
    fn unit_position(&mut self) -> Ge3DPoint {
        Ge3DPoint::default()
    }
    fn model_height(&mut self) -> f32 {
        0.0
    }
    fn move_to(&mut self, _r: &mut EffectBase, _at: Ge3DPoint) {
        self.calls.push("move".into());
    }
    fn create_line(&mut self, _s: &Ge3DPoint, _d: &GeVector, _l: u32) {}
    fn base_queue(&mut self, _r: &mut EffectBase) -> OpResult {
        Ok(())
    }
    fn queue(&mut self, index: u32) {
        self.calls.push(format!("queue {index}"));
    }
    fn load_media(&mut self) -> Result<()> {
        self.calls.push("media".into());
        self.media.map_or(Ok(()), Err)
    }
    fn model(&mut self) -> EeGfxModel {
        EeGfxModel::NULL
    }
    fn texture(&mut self) -> EeGfxTexture {
        EeGfxTexture::NONE
    }
    fn follow_unit(&mut self, _r: &mut EffectBase) {}
    fn model_at(&mut self, _index: u32) -> EeGfxModel {
        EeGfxModel::NULL
    }
    fn beam_start(&mut self) -> Ge3DPoint {
        self.calls.push("start".into());
        Ge3DPoint { x: 1.0, y: 1.0, z: 1.0 }
    }
    fn beam_unit(&mut self) -> EeGfxBeamUnit {
        self.unit
    }
    fn beam_hidden(&mut self) -> bool {
        self.calls.push("hidden?".into());
        self.hidden
    }
    fn place_linked(&mut self, p: &Ge3DPoint) {
        self.calls.push(format!("place {} {} {}", p.x, p.y, p.z));
    }
    fn orbital_model(&mut self, _: u32) -> EeGfxModel {
        EeGfxModel::NULL
    }
}

fn facts() -> EeGfxGraphicFacts {
    EeGfxGraphicFacts {
        size: 2.0,
        param1: 3.0,
        has_object: true,
        alpha_ref: 0.5,
        int_param1: 4,
        int_param2: 10,
        int_param3: 20,
        game_time_bits: 1234,
        ..Default::default()
    }
}

fn run(op: EeGfxEffect3DOp, r: &mut EeGfxEffectRecord, g: &EeGfxGraphicFacts, h: &mut Host) -> (OpResult, LogRaster) {
    let mut x = LogRaster { fog: true, fog_value: 0.5, ..Default::default() };
    let result = x.drawn(op.draws(), |l| effect3d(op, r, g, h, l));
    (result, x)
}

fn made(h: &mut Host) -> EeGfxEffectRecord {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_CITIZEN_BEAM);
    own_mut!(r, Beam).active = true;
    let _ = run(EeGfxEffect3DOp::CreateAt(Ge3DPoint { x: 1.0, y: 5.0, z: -2.0 }), &mut r, &facts(), h);
    r
}

#[test]
fn made_it_is_off_with_its_end_raised() {
    let mut h = Host::default();
    let mut r = made(&mut h);
    assert_eq!((own!(r, Beam).end, own!(r, Beam).active), (Ge3DPoint { x: 1.0, y: 5.0, z: 1.0 }, false));
    // unaimed, its line is GE3DLine()'s: from the origin along +x (saved so)
    assert_eq!((own!(r, Beam).path.start, own!(r, Beam).path.direction.x), (Ge3DPoint::default(), 1.0));
    assert_eq!(run(EeGfxEffect3DOp::SetUp, &mut r, &facts(), &mut h).0, Ok(()));
    assert_eq!((r.base.bounding_radius, h.calls.as_slice()), (2.0, &["media".to_string()][..]));
}

#[test]
fn it_turns_on_in_the_animation_window_aiming_once() {
    let mut h = Host { unit: EeGfxBeamUnit { complex: true, animation: 4, frame: 10 }, ..Default::default() };
    let mut r = made(&mut h);
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut r, &facts(), &mut h).0, Ok(()));
    // from (1, 1, 1) to (1, 5, 1): a quarter out at y 1.25, the middle at 1.5, the line unnormalized
    assert_eq!(h.calls, ["hidden?", "start", "move", "place 1 1.5 1"]);
    assert_eq!(
        (own!(r, Beam).path.direction, r.base.transformation.m[1][3]),
        (GeVector { x: 0.0, y: 4.0, z: 0.0 }, 1.25)
    );
    // 1234 & 7 = 2: 1 - 0.06
    assert!(own!(r, Beam).active);
    assert_eq!(own!(r, Beam).scale, (1.0 - 2.0 * 0.03) * 2.0);
    // already on: no new aim
    h.calls.clear();
    let _ = run(EeGfxEffect3DOp::Step, &mut r, &facts(), &mut h);
    assert_eq!(h.calls, ["hidden?"]);
    // out of the window (frame 20, another animation, not complex) it goes off and keeps its scale
    for u in [
        EeGfxBeamUnit { complex: true, animation: 4, frame: 20 },
        EeGfxBeamUnit { complex: true, animation: 3, frame: 12 },
        EeGfxBeamUnit { complex: false, animation: 4, frame: 12 },
    ] {
        h.unit = u;
        own_mut!(r, Beam).active = true;
        let _ = run(EeGfxEffect3DOp::Step, &mut r, &facts(), &mut h);
        assert!(!own!(r, Beam).active);
    }
    // a hidden enemy's: off, not aimed
    h.unit = EeGfxBeamUnit { complex: true, animation: 4, frame: 19 };
    h.hidden = true;
    h.calls.clear();
    let _ = run(EeGfxEffect3DOp::Step, &mut r, &facts(), &mut h);
    assert_eq!((own!(r, Beam).active, h.calls.as_slice()), (false, &["hidden?".to_string()][..]));
}

#[test]
fn queued_on_it_draws_additively() {
    let mut h = Host::default();
    let mut r = made(&mut h);
    r.base.transformation.m[0][3] = 7.0;
    own_mut!(r, Beam).scale = 1.5;
    let _ = run(EeGfxEffect3DOp::Queue, &mut r, &facts(), &mut h);
    assert_eq!((own!(r, Beam).draw_active, own!(r, Beam).location.x), (false, 7.0));
    assert_eq!(run(EeGfxEffect3DOp::DrawPass6, &mut r, &facts(), &mut h).1.calls.len(), 0);
    own_mut!(r, Beam).active = true;
    let _ = run(EeGfxEffect3DOp::Queue, &mut r, &facts(), &mut h);
    let (_, x) = run(EeGfxEffect3DOp::DrawPass6, &mut r, &facts(), &mut h);
    assert_eq!(
        x.calls,
        [
            "alpharef 0.5",
            "zbuffer 2",
            "shading 0",
            "blend 1 1",
            "lighting White",
            "own texture",
            "fogfactor 7 0 0 1",
            "transform 7 0 0",
            "scale 1.5",
            "ambient 0.5 0.5 0.5",
            "draw 1",
            "fog 1"
        ]
    );
    assert_eq!(h.calls.last().map(String::as_str), Some("queue 4"));
}

#[test]
fn it_saves_and_loads_its_end_line_middle_and_flag() {
    let mut h = Host { unit: EeGfxBeamUnit { complex: true, animation: 4, frame: 10 }, ..Default::default() };
    let mut r = made(&mut h);
    let _ = run(EeGfxEffect3DOp::Step, &mut r, &facts(), &mut h);
    let mut m = WordFile::default();
    assert_eq!(save_beam(seen!(r, Beam), &mut m), Ok(()));
    assert_eq!(m.items.len(), 1 + 3 + 6 + 3 + 1);
    // the base's error stops the save
    let mut none = WordFile::default();
    assert_eq!(
        effect3d_file(EeGfxEffect3DOp::Save, Err(Error::NotOpen), &mut r, &mut none, SaveVersion::default(), &mut h),
        Err(Error::NotOpen)
    );
    assert!(none.items.is_empty());
    let mut back = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_CITIZEN_BEAM);
    assert_eq!(load_beam(of!(back, Beam), &mut WordFile::new(m.items.clone())), Ok(()));
    let (s, t) = (*own!(back, Beam), *own!(r, Beam));
    assert_eq!((s.end, s.path, s.middle, s.active), (t.end, t.path, t.middle, true));
    // the media's error stops the load before any read
    let mut f = WordFile::new(m.items);
    h.media = Some(Error::NotFound);
    assert_eq!(
        effect3d_file(EeGfxEffect3DOp::Load, Ok(()), &mut back, &mut f, SaveVersion::default(), &mut h),
        Err(Error::NotFound)
    );
    assert_eq!(f.at, 0);
}
