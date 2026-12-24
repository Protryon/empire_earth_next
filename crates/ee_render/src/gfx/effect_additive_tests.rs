//! `effect_additive.rs`'s tests: the additive pass's virtuals over a mock host and the logging rasterizer.

use super::*;
use crate::gfx::effect_beam::EeGfxBeamUnit;
use crate::gfx::effect_file_mock::NoFile;
use crate::gfx::effect_record::{own, own_mut};
use crate::gfx::effect_rising::{effect3d, effect3d_file};
use crate::gfx::effect_state::EeGfxEffectRecord;
use crate::gfx::effect_state::EffectBase;
use crate::gfx::effect_state::SaveVersion;
use crate::gfx::effect_state::Stop;
use crate::gfx::raster::{EeGfxModel, EeGfxTexture, LogRaster};
use ee_base::fs::Error;
use ee_base::fs::Result;
use ee_base::math::types::GeVector;

#[derive(Default)]
struct Host {
    calls: Vec<String>,
    queue_stop: Option<Stop>,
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
        self.queue_stop.map_or(Ok(()), Err)
    }
    fn queue(&mut self, index: u32) {
        self.calls.push(format!("queue {index}"));
    }
    fn load_media(&mut self) -> Result<()> {
        self.calls.push("media".into());
        Err(Error::NotFound)
    }
    fn model(&mut self) -> EeGfxModel {
        EeGfxModel::NULL
    }
    fn texture(&mut self) -> EeGfxTexture {
        self.calls.push("texture".into());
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
    fn unit_model_media(&mut self) -> Result<()> {
        self.calls.push("unit media".into());
        Err(Error::NotOpen)
    }
    fn unit_scale(&mut self) -> f32 {
        self.calls.push("scale".into());
        2.0
    }
    fn unit_location(&mut self) -> GeTransformation {
        self.calls.push("location".into());
        let mut t = identity();
        t.m[0][3] = 5.0;
        t.m[1][3] = 6.0;
        t.m[2][3] = 7.0;
        t
    }
    fn unit_model_radius(&mut self) -> f32 {
        self.calls.push("radius".into());
        1.5
    }
    fn unit_frame(&mut self) -> EeGfxUnitFrame {
        self.calls.push("frame".into());
        EeGfxUnitFrame { frame: 9, animation: 2 }
    }
    fn unit_model_at(&mut self, index: u32) -> EeGfxModel {
        self.calls.push(format!("model {index}"));
        EeGfxModel::NULL
    }
    fn orbital_model(&mut self, _: u32) -> EeGfxModel {
        EeGfxModel::NULL
    }
}

fn facts() -> EeGfxGraphicFacts {
    EeGfxGraphicFacts { has_object: true, alpha_ref: 0.5, has_unit: true, unit_hit_points: 10, ..Default::default() }
}

fn run(op: EeGfxEffect3DOp, r: &mut EeGfxEffectRecord, g: &EeGfxGraphicFacts, h: &mut Host) -> (OpResult, LogRaster) {
    let mut x = LogRaster { fog: true, fog_value: 0.25, ..Default::default() };
    let result = x.drawn(op.draws(), |l| effect3d(op, r, g, h, l));
    (result, x)
}

#[test]
fn the_pass_follows_its_unit_and_queues_its_frame() {
    let mut h = Host::default();
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_ADDITIVE_PASS);
    assert_eq!(run(EeGfxEffect3DOp::Create(None), &mut r, &facts(), &mut h).0, Ok(()));
    assert_eq!(*own!(r, Additive), EeGfxEffectPass::default());
    // the set-up's result is the unit model's media's, the graphic's ignored
    assert_eq!(run(EeGfxEffect3DOp::SetUp, &mut r, &facts(), &mut h).0, Err(Stop::Failed(Error::NotOpen)));
    assert_eq!(h.calls, ["media", "unit media", "scale", "location", "move", "radius"]);
    assert_eq!((own!(r, Additive).scale, r.base.bounding_radius, r.base.transformation.m[1][3]), (2.0, 3.0, 6.0));
    h.calls.clear();
    assert_eq!(run(EeGfxEffect3DOp::Queue, &mut r, &facts(), &mut h).0, Ok(()));
    assert_eq!(h.calls, ["frame", "queue 3"]);
    assert_eq!((own!(r, Additive).frame, own!(r, Additive).model_index, own!(r, Additive).draw_scale), (9, 2, 2.0));
    assert_eq!(own!(r, Additive).draw_transformation, r.base.transformation);
    // a refused queue copies nothing
    h.calls.clear();
    h.queue_stop = Some(Stop::Unseen);
    own_mut!(r, Additive).scale = 8.0;
    assert_eq!(run(EeGfxEffect3DOp::Queue, &mut r, &facts(), &mut h).0, Err(Stop::Unseen));
    assert_eq!((h.calls.len(), own!(r, Additive).draw_scale), (0, 2.0));
    // a step follows the unit; a dead unit ends it untouched
    h.calls.clear();
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut r, &facts(), &mut h).0, Ok(()));
    assert_eq!(h.calls, ["scale", "location", "move", "radius"]);
    h.calls.clear();
    let dead = EeGfxGraphicFacts { unit_hit_points: 0, ..facts() };
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut r, &dead, &mut h).0, Err(Stop::Ended));
    assert!(h.calls.is_empty());
    // the repair after a load takes the unit's model and scale
    own_mut!(r, Additive).scale = 0.0;
    assert_eq!(run(EeGfxEffect3DOp::Repair, &mut r, &facts(), &mut h).0, Err(Stop::Failed(Error::NotOpen)));
    assert_eq!(h.calls, ["unit media", "scale"]);
    assert_eq!(own!(r, Additive).scale, 2.0);
}

#[test]
fn the_draw_redraws_the_unit_model_additively() {
    let mut h = Host::default();
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_ADDITIVE_PASS);
    own_mut!(r, Additive).draw_transformation.m[0][3] = 4.0;
    own_mut!(r, Additive).frame = 6;
    own_mut!(r, Additive).model_index = 3;
    own_mut!(r, Additive).draw_scale = 1.25;
    let (result, x) = run(EeGfxEffect3DOp::DrawPass5, &mut r, &facts(), &mut h);
    assert_eq!(result, Ok(()));
    assert_eq!(h.calls, ["model 3", "texture"]);
    assert_eq!(
        x.calls,
        [
            "alpharef 0.5",
            "zbuffer 2",
            "blend 1 1",
            "shading 0",
            "lighting White",
            "fogfactor 4 0 0 1",
            "ambient 0.25 0.25 0.25",
            "texture",
            "frame 6",
            "scale 1.25",
            "transform 4 0 0",
            "draw 1",
            "fog 1"
        ]
    );
    let g = EeGfxGraphicFacts { has_object: false, ..facts() };
    assert_eq!(run(EeGfxEffect3DOp::DrawPass5, &mut r, &g, &mut h).1.calls[0], "alpharef 0");
    for op in [EeGfxEffect3DOp::DrawPass2, EeGfxEffect3DOp::DrawPass4, EeGfxEffect3DOp::DrawPass6] {
        let (result, x) = run(op, &mut r, &facts(), &mut h);
        assert_eq!((result, x.calls.len()), (Ok(()), 0));
    }
}

#[test]
fn save_is_the_base_and_load_the_base_then_the_media() {
    let mut h = Host::default();
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_ADDITIVE_PASS);
    assert_eq!(
        effect3d_file(EeGfxEffect3DOp::Save, Ok(()), &mut r, &mut NoFile, SaveVersion::default(), &mut h),
        Ok(())
    );
    assert_eq!(
        effect3d_file(
            EeGfxEffect3DOp::Save,
            Err(Error::AlreadyOpen),
            &mut r,
            &mut NoFile,
            SaveVersion::default(),
            &mut h
        ),
        Err(Error::AlreadyOpen)
    );
    assert!(h.calls.is_empty());
    assert_eq!(
        effect3d_file(
            EeGfxEffect3DOp::Load,
            Err(Error::AlreadyOpen),
            &mut r,
            &mut NoFile,
            SaveVersion::default(),
            &mut h
        ),
        Err(Error::AlreadyOpen)
    );
    assert!(h.calls.is_empty());
    assert_eq!(
        effect3d_file(EeGfxEffect3DOp::Load, Ok(()), &mut r, &mut NoFile, SaveVersion::default(), &mut h),
        Err(Error::NotFound)
    );
    assert_eq!(h.calls, ["media"]);
}
