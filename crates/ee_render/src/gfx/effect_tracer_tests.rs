//! `effect_tracer.rs`'s virtuals: the tracer beam over a mock host and the logging rasterizer.

use super::*;
use crate::gfx::effect_beam::EeGfxBeamUnit;
use crate::gfx::effect_file_mock::WordFile;
use crate::gfx::effect_record::{own, own_mut};
use crate::gfx::effect_rising::{effect3d, effect3d_file};
use crate::gfx::effect_state::EeGfxEffectRecord;
use crate::gfx::effect_state::EffectBase;
use crate::gfx::effect_state::Stop;
use crate::gfx::raster::{EeGfxModel, EeGfxTexture, LogRaster};
use ee_base::fs::Error;
use ee_base::math::types::GeVector;

#[derive(Default)]
struct Host {
    calls: Vec<String>,
    base: Option<Stop>,
    media: Option<Error>,
    target: bool,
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
        self.calls.push("base".into());
        self.base.map_or(Ok(()), Err)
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
        Ge3DPoint::default()
    }
    fn beam_unit(&mut self) -> EeGfxBeamUnit {
        EeGfxBeamUnit::default()
    }
    fn beam_hidden(&mut self) -> bool {
        false
    }
    fn place_linked(&mut self, _point: &Ge3DPoint) {}
    fn tracer_ends(&mut self, _weapon: u32, _target_point: Ge3DPoint) -> EeGfxTracerEnds {
        self.calls.push("ends".into());
        EeGfxTracerEnds {
            start: Ge3DPoint { x: 1.0, y: 0.0, z: 2.0 },
            end: Ge3DPoint { x: 1.0, y: 8.0, z: 2.0 },
            has_target: self.target,
        }
    }
    fn tracer_saved_target(&mut self, id: u32) {
        self.calls.push(format!("saved {id}"));
    }
    fn tracer_target_id(&mut self) -> u32 {
        self.calls.push("id".into());
        42
    }
    fn orbital_model(&mut self, _: u32) -> EeGfxModel {
        EeGfxModel::NULL
    }
}

fn facts() -> EeGfxGraphicFacts {
    EeGfxGraphicFacts {
        size: 2.0,
        param1: 0.01,
        param2: 0.001,
        param3: 0.05,
        param4: 0.3,
        param5: 0.5,
        param6: 0.0,
        param7: 0.25,
        duration: 1000,
        has_object: true,
        alpha_ref: 0.75,
        tick_time: 100.0,
        has_linked1: true,
        ..Default::default()
    }
}

fn run(op: EeGfxEffect3DOp, r: &mut EeGfxEffectRecord, g: &EeGfxGraphicFacts, h: &mut Host) -> (OpResult, LogRaster) {
    let mut x = LogRaster { fog: true, ..Default::default() };
    let result = x.drawn(op.draws(), |l| effect3d(op, r, g, h, l));
    (result, x)
}

#[test]
fn made_it_starts_fresh_and_aims() {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_TRACER_BEAM);
    own_mut!(r, Tracer).tracer.age = 0.75;
    own_mut!(r, Tracer).tracer.timed = true;
    own_mut!(r, Tracer).tracer.impact_created = true;
    own_mut!(r, Tracer).tracer.scroll = 0.5;
    own_mut!(r, Tracer).draw.age = 0.5;
    let mut h = Host::default();
    // a fresh beam (age 0) grows from its start: length 0 at its start point
    assert_eq!(run(EeGfxEffect3DOp::Create(None), &mut r, &facts(), &mut h).0, Ok(()));
    assert_eq!(h.calls, ["ends", "move"]);
    assert_eq!(
        (
            own!(r, Tracer).tracer.age,
            own!(r, Tracer).tracer.timed,
            own!(r, Tracer).tracer.impact_created,
            own!(r, Tracer).tracer.scroll,
            own!(r, Tracer).draw.age
        ),
        (0.0, false, false, 0.0, 0.0)
    );
    assert_eq!(own!(r, Tracer).tracer.length, 0.0);
    assert_eq!(
        [r.base.transformation.m[0][3], r.base.transformation.m[1][3], r.base.transformation.m[2][3]],
        [1.0, 0.0, 2.0]
    );
    // grown: the whole beam, placed at its middle
    let mut h = Host::default();
    own_mut!(r, Tracer).tracer.age = 0.5;
    let _ = run(EeGfxEffect3DOp::Step, &mut r, &facts(), &mut h);
    assert_eq!(own!(r, Tracer).tracer.length, 8.0);
    assert_eq!(
        [r.base.transformation.m[0][3], r.base.transformation.m[1][3], r.base.transformation.m[2][3]],
        [1.0, 4.0, 2.0]
    );
}

#[test]
fn set_up_and_queue() {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_TRACER_BEAM);
    let mut h = Host { media: Some(Error::AlreadyOpen), ..Default::default() };
    assert_eq!(run(EeGfxEffect3DOp::SetUp, &mut r, &facts(), &mut h).0, Err(Stop::Failed(Error::AlreadyOpen)));
    assert_eq!((own!(r, Tracer).tracer.timed, own!(r, Tracer).tracer.width, r.base.bounding_radius), (true, 0.3, 2.0));
    let _ = run(EeGfxEffect3DOp::SetUp, &mut r, &EeGfxGraphicFacts { flag1: true, ..facts() }, &mut h);
    assert!(!own!(r, Tracer).tracer.timed);
    own_mut!(r, Tracer).tracer.age = 0.25;
    own_mut!(r, Tracer).tracer.length = 6.0;
    own_mut!(r, Tracer).tracer.scroll = 0.125;
    let mut h = Host { base: Some(Stop::Unseen), ..Default::default() };
    assert_eq!(run(EeGfxEffect3DOp::Queue, &mut r, &facts(), &mut h).0, Err(Stop::Unseen));
    assert_eq!((h.calls.len(), own!(r, Tracer).draw.length), (1, 0.0));
    h.base = None;
    assert_eq!(run(EeGfxEffect3DOp::Queue, &mut r, &facts(), &mut h).0, Ok(()));
    assert_eq!(h.calls, ["base", "base", "queue 4"]);
    assert_eq!(
        (
            own!(r, Tracer).draw.age,
            own!(r, Tracer).draw.length,
            own!(r, Tracer).draw.scroll,
            own!(r, Tracer).draw.width
        ),
        (0.25, 6.0, 0.125, 0.3)
    );
}

#[test]
fn the_draw_stretches_the_model_and_restores_it() {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_TRACER_BEAM);
    r.base.transformation.m[0][3] = 3.0;
    r.base.transformation.m[1][3] = 4.0;
    own_mut!(r, Tracer).draw.length = 6.0;
    own_mut!(r, Tracer).draw.width = 0.5;
    own_mut!(r, Tracer).draw.scroll = 0.25;
    let mut h = Host::default();
    let (result, x) = run(EeGfxEffect3DOp::DrawPass6, &mut r, &facts(), &mut h);
    assert_eq!(result, Ok(()));
    assert_eq!(
        x.calls,
        [
            "alpharef 0.75",
            "zbuffer 2",
            "shading 0",
            "blend 4 5",
            "lighting White",
            "own texture",
            "transform 3 4 0",
            "stretch 6 0.5 0.25",
            "draw 1",
            "fog 1",
        ]
    );
    // additive under flag 2, with the fog factor at the beam; without a graphic object the alpha reference is 0
    let g = EeGfxGraphicFacts { flag2: true, has_object: false, ..facts() };
    let (_, x) = run(EeGfxEffect3DOp::DrawPass6, &mut r, &g, &mut h);
    assert_eq!(
        &x.calls[..7],
        ["alpharef 0", "zbuffer 2", "shading 0", "blend 1 1", "lighting White", "own texture", "fogfactor 3 4 0 1"]
    );
    for op in
        [EeGfxEffect3DOp::DrawPass2, EeGfxEffect3DOp::DrawPass3, EeGfxEffect3DOp::DrawPass4, EeGfxEffect3DOp::DrawPass5]
    {
        let (result, x) = run(op, &mut r, &facts(), &mut h);
        assert_eq!((result, x.calls.len()), (Ok(()), 0));
    }
}

#[test]
fn a_timed_beam_projects_the_impact_flag_and_ends() {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_TRACER_BEAM);
    own_mut!(r, Tracer).tracer.timed = true;
    let mut h = Host { target: true, ..Default::default() };
    let g = EeGfxGraphicFacts { tick_time: 125.0, param5: 0.55, ..facts() };
    let mut results = Vec::new();
    for _ in 0..9 {
        results.push(run(EeGfxEffect3DOp::Step, &mut r, &g, &mut h).0);
    }
    assert_eq!(results, [Ok(()), Ok(()), Ok(()), Ok(()), Ok(()), Ok(()), Ok(()), Ok(()), Err(Stop::Ended)]);
    assert!(own!(r, Tracer).tracer.impact_created);
    // each step aims first
    assert_eq!(&h.calls[..3], ["ends", "move", "ends"]);
    // A beam aimed at a point still places the linked effect.
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_TRACER_BEAM);
    own_mut!(r, Tracer).tracer.timed = true;
    let mut h = Host::default();
    for _ in 0..11 {
        let _ = run(EeGfxEffect3DOp::Step, &mut r, &facts(), &mut h);
    }
    assert!(own!(r, Tracer).tracer.impact_created);
}

#[test]
fn load_and_save_through_the_host() {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_TRACER_BEAM);
    own_mut!(r, Tracer).tracer.age = 0.5;
    own_mut!(r, Tracer).tracer.weapon_tag_point = 2;
    let mut h = Host::default();
    let mut f = WordFile::default();
    // the save stops at the base's error
    assert_eq!(
        effect3d_file(EeGfxEffect3DOp::Save, Err(Error::NotOpen), &mut r, &mut f, SaveVersion::minor(0x10c), &mut h),
        Err(Error::NotOpen)
    );
    assert!(f.items.is_empty() && h.calls.is_empty());
    assert_eq!(effect3d_file(EeGfxEffect3DOp::Save, Ok(()), &mut r, &mut f, SaveVersion::minor(0x10c), &mut h), Ok(()));
    assert_eq!((f.items[0], f.items[1], f.items.len()), (42, 0.5f32.to_bits(), 10));
    // the load ignores the base's result; its target id goes to the host
    let mut back = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_TRACER_BEAM);
    let mut h = Host::default();
    assert_eq!(
        effect3d_file(EeGfxEffect3DOp::Load, Err(Error::NotOpen), &mut back, &mut f, SaveVersion::minor(0x10c), &mut h),
        Ok(())
    );
    assert_eq!(h.calls, ["media", "saved 42"]);
    assert_eq!((own!(back, Tracer).tracer.age, own!(back, Tracer).tracer.weapon_tag_point), (0.5, 2));
    // the media's error stops it: no id, the weapon tag point 0
    let mut h = Host { media: Some(Error::Other(6)), ..Default::default() };
    f.at = 0;
    assert_eq!(
        effect3d_file(EeGfxEffect3DOp::Load, Ok(()), &mut back, &mut f, SaveVersion::minor(0x10c), &mut h),
        Err(Error::Other(6))
    );
    assert_eq!((h.calls.len(), own!(back, Tracer).tracer.weapon_tag_point, f.at), (1, 0, 0));
}
