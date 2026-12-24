//! `effect_shockwave.rs`'s virtuals: the 2D shockwave over a mock host and the logging rasterizer.

use super::*;
use crate::gfx::effect_2d::{effect2d, effect2d_file};
use crate::gfx::effect_confirm::{EeGfxConfirmGoal, EeGfxConfirmUnit};
use crate::gfx::effect_file_mock::WordFile;
use crate::gfx::effect_record::{own, own_mut};
use crate::gfx::effect_state::EeGfxEffectRecord;
use crate::gfx::effect_state::EffectBase;
use crate::gfx::effect_state::SaveVersion;
use crate::gfx::effect_state::Stop;
use crate::gfx::effect_state::EE_GFX_EFFECT_KIND_SHOCKWAVE;
use crate::gfx::effect_vent::EeGfxFrames;
use crate::gfx::raster::{EeGfxModel, EeGfxTexture, LogRaster};
use ee_base::fs::Error;

#[derive(Default)]
struct Host {
    calls: Vec<String>,
    base: Option<Stop>,
    media: Option<Error>,
}

impl Effect2DHost for Host {
    fn base_queue(&mut self, _r: &mut EffectBase) -> OpResult {
        self.calls.push("base".into());
        self.base.map_or(Ok(()), Err)
    }
    fn queue(&mut self, index: u32) {
        self.calls.push(format!("queue {index}"));
    }
    fn load_media(&mut self) -> Result<()> {
        panic!("the shockwave loads its media through object_media")
    }
    fn frames(&mut self, _index: u32) -> EeGfxFrames {
        EeGfxFrames::default()
    }
    fn move_to_point(&mut self, _r: &mut EffectBase, _at: Ge3DPoint) {
        self.calls.push("move".into());
    }
    fn model(&mut self) -> EeGfxModel {
        EeGfxModel::NULL
    }
    fn selection_size(&mut self) -> f32 {
        0.0
    }
    fn confirm_enemy(&mut self) -> bool {
        false
    }
    fn confirm_goal(&mut self, _goal_index: u32, _tile: [i32; 2]) -> EeGfxConfirmGoal {
        EeGfxConfirmGoal::NoUnit
    }
    fn confirm_unit(&mut self) -> EeGfxConfirmUnit {
        EeGfxConfirmUnit::default()
    }
    fn unit_location(&mut self) -> GeTransformation {
        GeTransformation::default()
    }
    fn terrain_z(&mut self, _x: f32, _y: f32) -> f32 {
        0.0
    }
    fn spawn_point(&mut self, kind: TagKind) -> Ge3DPoint {
        self.calls.push(format!("spawn {}", kind.0));
        Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 }
    }
    fn object_media(&mut self) -> Result<()> {
        self.calls.push("media".into());
        self.media.map_or(Ok(()), Err)
    }
    fn object_texture(&mut self, index: u32) -> EeGfxTexture {
        self.calls.push(format!("texture {index}"));
        EeGfxTexture::NONE
    }
    fn orbital_model(&mut self, _: u32) -> EeGfxModel {
        EeGfxModel::NULL
    }
}

fn facts() -> EeGfxGraphicFacts {
    EeGfxGraphicFacts {
        size: 4.0,
        start_size: 1.0,
        duration: 1000,
        tick_seconds: 0.25,
        has_object: true,
        alpha_ref: 0.5,
        has_unit: true,
        ..Default::default()
    }
}

fn run(op: EeGfxEffect3DOp, r: &mut EeGfxEffectRecord, g: &EeGfxGraphicFacts, h: &mut Host) -> (OpResult, LogRaster) {
    let mut x = LogRaster { fog: true, fog_value: 0.5, ..Default::default() };
    // SAFETY: a live record, not otherwise borrowed during the call
    let result = x.drawn(op.draws(), |l| effect2d(op, r, g, h, l));
    (result, x)
}

#[test]
fn a_units_wave_stands_at_a_tag_point() {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_SHOCKWAVE);
    own_mut!(r, Shockwave).draw_age = 0.5;
    let mut h = Host { media: Some(Error::NotFound), ..Default::default() };
    let _ = run(EeGfxEffect3DOp::Create(None), &mut r, &facts(), &mut h);
    assert_eq!(own!(r, Shockwave).draw_age, 0.0);
    assert_eq!(run(EeGfxEffect3DOp::SetUp, &mut r, &facts(), &mut h).0, Err(Stop::Failed(Error::NotFound)));
    assert_eq!(h.calls, ["spawn 4", "move", "media"]);
    assert_eq!((r.base.position, r.base.bounding_radius), (Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 }, 4.0));
    // at a point: placed by the constructor
    let mut h = Host::default();
    let mut p = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_SHOCKWAVE);
    let _ = run(EeGfxEffect3DOp::SetUp, &mut p, &EeGfxGraphicFacts { has_unit: false, ..facts() }, &mut h);
    assert_eq!(h.calls, ["media"]);
}

#[test]
fn queue_and_step() {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_SHOCKWAVE);
    own_mut!(r, Shockwave).age = 0.25;
    let mut h = Host { base: Some(Stop::Unseen), ..Default::default() };
    assert_eq!(run(EeGfxEffect3DOp::Queue, &mut r, &facts(), &mut h).0, Err(Stop::Unseen));
    assert_eq!(own!(r, Shockwave).draw_age, 0.0);
    h.base = None;
    let _ = run(EeGfxEffect3DOp::Queue, &mut r, &facts(), &mut h);
    assert_eq!((own!(r, Shockwave).draw_age, h.calls.last().map(String::as_str)), (0.25, Some("queue 4")));
    let mut results = Vec::new();
    for _ in 0..4 {
        results.push(run(EeGfxEffect3DOp::Step, &mut r, &facts(), &mut h).0);
    }
    assert_eq!(results, [Ok(()), Ok(()), Ok(()), Err(Stop::Ended)]);
}

#[test]
fn the_draw_swells_and_fades() {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_SHOCKWAVE);
    r.base.position = Ge3DPoint { x: 5.0, y: 6.0, z: 7.0 };
    own_mut!(r, Shockwave).draw_age = 0.75;
    let mut h = Host::default();
    let (result, x) = run(EeGfxEffect3DOp::DrawPass6, &mut r, &facts(), &mut h);
    assert_eq!(result, Ok(()));
    // eased out: 1 - (1/16)^2 of the way from 1 to 4; past half way the light fades: (1 - 0.75) x 0.5 x 2
    let scale = 3.0 * (1.0 - (0.0625f32 * 0.0625)) + 1.0;
    assert_eq!(
        x.calls,
        [
            "alpharef 0.5".to_string(),
            "zbuffer 2".into(),
            "blend 1 1".into(),
            "shading 0".into(),
            "lighting White".into(),
            "texture".into(),
            "transform 5 6 7".into(),
            format!("scale {scale}"),
            "fogfactor 5 6 7 1".into(),
            "ambient 0.25 0.25 0.25".into(),
            "draw 1".into(),
            "fog 1".into()
        ]
    );
    // young and eased in (flag 1): the fog factor's light, (1/4)^2 of the way
    own_mut!(r, Shockwave).draw_age = 0.25;
    let (_, x) = run(EeGfxEffect3DOp::DrawPass6, &mut r, &EeGfxGraphicFacts { flag1: true, ..facts() }, &mut h);
    let fade = 0.75f32 * 0.75;
    assert_eq!(x.calls[7], format!("scale {}", 3.0 * (fade * fade) + 1.0));
    assert_eq!(x.calls[9], "ambient 0.5 0.5 0.5");
}

#[test]
fn load_and_save_the_age() {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_SHOCKWAVE);
    own_mut!(r, Shockwave).age = 0.375;
    let mut h = Host::default();
    let mut f = WordFile::new(Vec::new());
    assert_eq!(effect2d_file(EeGfxEffect3DOp::Save, &mut r, &mut f, SaveVersion::default(), &mut h), Ok(()));
    assert_eq!(f.items, [0.375f32.to_bits()]);
    let mut back = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_SHOCKWAVE);
    assert_eq!(effect2d_file(EeGfxEffect3DOp::Load, &mut back, &mut f, SaveVersion::default(), &mut h), Ok(()));
    assert_eq!((own!(back, Shockwave).age, h.calls.as_slice()), (0.375, ["media".to_string()].as_slice()));
    // a short file: the read's error (the media's result ignored)
    let mut h = Host { media: Some(Error::AlreadyOpen), ..Default::default() };
    assert_eq!(
        effect2d_file(EeGfxEffect3DOp::Load, &mut back, &mut f, SaveVersion::default(), &mut h),
        Err(Error::EndOfFile)
    );
}
