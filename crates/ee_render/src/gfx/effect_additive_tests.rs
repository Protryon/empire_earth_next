//! `effect_additive.rs`'s tests: the additive pass's virtuals over a mock host and the logging rasterizer.

use super::*;
use crate::gfx::effect_draw::{drawn_effect, EffectQueue, TestPictures};
use crate::gfx::effect_op::EffectStart;
use crate::gfx::effect_record::{of, own, own_mut};
use crate::gfx::effect_state::{EeGfxEffectRecord, EffectBase, Stop};
use crate::gfx::raster::LogRaster;
use ee_base::fs::{Error, Result};
use ee_base::math::types::Ge3DPoint;
use ee_sim::world::graphic_effects::GraphicKind;

#[derive(Default)]
struct Host {
    calls: Vec<String>,
    queue_stop: Option<Stop>,
}

impl EffectHost for Host {
    fn base_queue(&mut self, _r: &mut EffectBase) -> OpResult {
        self.queue_stop.map_or(Ok(()), Err)
    }
    fn queue(&mut self, queue: EffectQueue) {
        self.calls.push(format!("queue {queue:?}"));
    }
    fn load_media(&mut self) -> Result<()> {
        self.calls.push("media".into());
        Err(Error::NotFound)
    }
    fn move_to(&mut self, _r: &mut EffectBase, _at: Ge3DPoint) {
        self.calls.push("move".into());
    }
}

impl PlaceHost for Host {
    fn unit_location(&mut self) -> GeTransformation {
        self.calls.push("location".into());
        let mut t = identity();
        t.m[0][3] = 5.0;
        t.m[1][3] = 6.0;
        t.m[2][3] = 7.0;
        t
    }
}

impl AdditiveHost for Host {
    fn unit_model_media(&mut self) -> Result<()> {
        self.calls.push("unit media".into());
        Err(Error::NotOpen)
    }
    fn unit_scale(&mut self) -> f32 {
        self.calls.push("scale".into());
        2.0
    }
    fn unit_model_radius(&mut self) -> f32 {
        self.calls.push("radius".into());
        1.5
    }
    fn unit_frame(&mut self) -> EeGfxUnitFrame {
        self.calls.push("frame".into());
        EeGfxUnitFrame { frame: 9, animation: 2 }
    }
}

fn facts() -> EeGfxGraphicFacts {
    EeGfxGraphicFacts { has_object: true, alpha_ref: 0.5, has_unit: true, unit_hit_points: 10, ..Default::default() }
}

fn run(op: EffectOp, r: &mut EeGfxEffectRecord, g: &EeGfxGraphicFacts, h: &mut Host) -> (OpResult, LogRaster) {
    let x = LogRaster { fog: true, fog_value: 0.25, ..Default::default() };
    let result = additive(op, of!(r, Additive), g, h);
    (result, x)
}

fn draw(r: &EeGfxEffectRecord, g: &EeGfxGraphicFacts, pictures: &TestPictures) -> LogRaster {
    let mut x = LogRaster { fog: true, fog_value: 0.25, ..Default::default() };
    drawn_effect(&mut x, r, g, pictures);
    x
}

#[test]
fn the_pass_follows_its_unit_and_queues_its_frame() {
    let mut h = Host::default();
    let mut r = EeGfxEffectRecord::new(GraphicKind::ADDITIVE_PASS);
    assert_eq!(run(EffectOp::Start(EffectStart::OnUnit(None)), &mut r, &facts(), &mut h).0, Ok(()));
    assert_eq!(*own!(r, Additive), EeGfxEffectPass::default());
    // the set-up's result is the unit model's media's, the graphic's ignored
    assert_eq!(run(EffectOp::SetUp, &mut r, &facts(), &mut h).0, Err(Stop::Failed(Error::NotOpen)));
    assert_eq!(h.calls, ["media", "unit media", "scale", "location", "move", "radius"]);
    assert_eq!((own!(r, Additive).scale, r.base.bounding_radius, r.base.transformation.m[1][3]), (2.0, 3.0, 6.0));
    h.calls.clear();
    assert_eq!(run(EffectOp::Queue, &mut r, &facts(), &mut h).0, Ok(()));
    assert_eq!(h.calls, ["frame", "queue Units"]);
    assert_eq!((own!(r, Additive).frame, own!(r, Additive).model_index, own!(r, Additive).draw_scale), (9, 2, 2.0));
    assert_eq!(own!(r, Additive).draw_transformation, r.base.transformation);
    // a refused queue copies nothing
    h.calls.clear();
    h.queue_stop = Some(Stop::Unseen);
    own_mut!(r, Additive).scale = 8.0;
    assert_eq!(run(EffectOp::Queue, &mut r, &facts(), &mut h).0, Err(Stop::Unseen));
    assert_eq!((h.calls.len(), own!(r, Additive).draw_scale), (0, 2.0));
    // a step follows the unit; a dead unit ends it untouched
    h.calls.clear();
    assert_eq!(run(EffectOp::Step, &mut r, &facts(), &mut h).0, Ok(()));
    assert_eq!(h.calls, ["scale", "location", "move", "radius"]);
    h.calls.clear();
    let dead = EeGfxGraphicFacts { unit_hit_points: 0, ..facts() };
    assert_eq!(run(EffectOp::Step, &mut r, &dead, &mut h).0, Err(Stop::Ended));
    assert!(h.calls.is_empty());
    // the repair after a load takes the unit's model and scale
    own_mut!(r, Additive).scale = 0.0;
    assert_eq!(run(EffectOp::Repair, &mut r, &facts(), &mut h).0, Err(Stop::Failed(Error::NotOpen)));
    assert_eq!(h.calls, ["unit media", "scale"]);
    assert_eq!(own!(r, Additive).scale, 2.0);
}

#[test]
fn the_draw_redraws_the_unit_model_additively() {
    let mut r = EeGfxEffectRecord::new(GraphicKind::ADDITIVE_PASS);
    own_mut!(r, Additive).draw_transformation.m[0][3] = 4.0;
    own_mut!(r, Additive).frame = 6;
    own_mut!(r, Additive).model_index = 3;
    own_mut!(r, Additive).draw_scale = 1.25;
    let pictures = TestPictures::default();
    let x = draw(&r, &facts(), &pictures);
    assert_eq!(pictures.take_asked(), ["unit model 3", "texture 0"]);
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
            "draw 1"
        ]
    );
    let g = EeGfxGraphicFacts { has_object: false, ..facts() };
    assert_eq!(draw(&r, &g, &TestPictures::default()).calls[0], "alpharef 0");
}

#[test]
fn save_is_the_base_and_load_the_base_then_the_media() {
    let mut h = Host::default();
    assert_eq!(additive_file(false, Ok(()), &mut h), Ok(()));
    assert_eq!(additive_file(false, Err(Error::AlreadyOpen), &mut h), Err(Error::AlreadyOpen));
    assert!(h.calls.is_empty());
    assert_eq!(additive_file(true, Err(Error::AlreadyOpen), &mut h), Err(Error::AlreadyOpen));
    assert!(h.calls.is_empty());
    assert_eq!(additive_file(true, Ok(()), &mut h), Err(Error::NotFound));
    assert_eq!(h.calls, ["media"]);
}
