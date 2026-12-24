//! `effect_aged.rs`'s tests: the water splash's and screen flash's virtuals over a mock host and the logging
//! rasterizer.

use super::*;
use crate::gfx::effect_file_mock::WordFile;
use crate::gfx::effect_record::{own, own_mut};
use crate::gfx::effect_rising::{effect3d, effect3d_file};
use crate::gfx::effect_state::EeGfxEffectRecord;
use crate::gfx::effect_state::EffectBase;
use crate::gfx::effect_state::SaveVersion;
use crate::gfx::effect_state::Stop;
use crate::gfx::effect_state::EE_GFX_EFFECT_KIND_WATER_SPLASH;
use crate::gfx::raster::{EeGfxModel, EeGfxTexture, LogRaster};
use ee_base::fs::Error;
use ee_base::fs::Result;
use ee_base::math::types::{Ge3DPoint, GeVector};

#[derive(Default)]
struct Host {
    calls: Vec<String>,
    queue_stop: Option<Stop>,
}

impl Effect3DHost for Host {
    fn unit_position(&mut self) -> Ge3DPoint {
        Ge3DPoint::default()
    }
    fn complex_position(&mut self) -> Ge3DPoint {
        self.calls.push("position".into());
        Ge3DPoint { x: 7.0, y: 8.0, z: 9.0 }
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
        EeGfxTexture::NONE
    }
    fn follow_unit(&mut self, _r: &mut EffectBase) {}
    fn model_at(&mut self, _index: u32) -> EeGfxModel {
        EeGfxModel::NULL
    }
    fn beam_start(&mut self) -> Ge3DPoint {
        Ge3DPoint::default()
    }
    fn beam_unit(&mut self) -> crate::gfx::effect_beam::EeGfxBeamUnit {
        crate::gfx::effect_beam::EeGfxBeamUnit::default()
    }
    fn beam_hidden(&mut self) -> bool {
        false
    }
    fn place_linked(&mut self, _point: &Ge3DPoint) {}
    fn orbital_model(&mut self, _: u32) -> EeGfxModel {
        EeGfxModel::NULL
    }
}

fn facts() -> EeGfxGraphicFacts {
    EeGfxGraphicFacts {
        size: 3.0,
        start_size: 1.0,
        duration: 1000,
        tick_seconds: 0.25,
        has_object: true,
        alpha_ref: 0.5,
        ..Default::default()
    }
}

fn run(op: EeGfxEffect3DOp, r: &mut EeGfxEffectRecord, g: &EeGfxGraphicFacts, h: &mut Host) -> (OpResult, LogRaster) {
    let mut x = LogRaster { fog: true, fog_value: 0.5, ..Default::default() };
    x.camera.m[0][0] = 2.0;
    let result = x.drawn(op.draws(), |l| effect3d(op, r, g, h, l));
    (result, x)
}

#[test]
fn the_splash_is_placed_queued_and_aged() {
    let mut h = Host::default();
    let mut s = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_WATER_SPLASH);
    let at = Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 };
    let _ = run(EeGfxEffect3DOp::CreateAt(at), &mut s, &facts(), &mut h);
    assert_eq!(
        (s.base.transformation.m[0][3], s.base.transformation.m[1][3], s.base.transformation.m[2][3]),
        (1.0, 2.0, 3.0)
    );
    // the set-up's result is the media's
    assert_eq!(run(EeGfxEffect3DOp::SetUp, &mut s, &facts(), &mut h).0, Err(Stop::Failed(Error::NotFound)));
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut s, &facts(), &mut h).0, Ok(()));
    assert_eq!(own!(s, Aged).age, 0.25);
    assert_eq!(run(EeGfxEffect3DOp::Queue, &mut s, &facts(), &mut h).0, Ok(()));
    assert_eq!(own!(s, Aged).draw_age, 0.25);
    h.queue_stop = Some(Stop::Unseen);
    own_mut!(s, Aged).age = 0.5;
    assert_eq!(run(EeGfxEffect3DOp::Queue, &mut s, &facts(), &mut h).0, Err(Stop::Unseen));
    assert_eq!(own!(s, Aged).draw_age, 0.25);
    assert_eq!(h.calls, ["move", "media", "queue 4"]);
    // it ends past 1 (the flash at 1)
    own_mut!(s, Aged).age = 0.75;
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut s, &facts(), &mut h).0, Ok(()));
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut s, &facts(), &mut h).0, Err(Stop::Ended));
    let mut f = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_SCREEN_FLASH);
    own_mut!(f, Aged).age = 0.75;
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut f, &facts(), &mut h).0, Err(Stop::Ended));
}

#[test]
fn the_splash_draw_eases_flattens_and_fades() {
    let mut h = Host::default();
    let mut s = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_WATER_SPLASH);
    s.base.transformation.m[0][3] = 4.0;
    own_mut!(s, Aged).draw_age = 0.5;
    let (result, x) = run(EeGfxEffect3DOp::DrawPass6, &mut s, &facts(), &mut h);
    assert_eq!(result, Ok(()));
    // eased 1 - 0.5^2 = 0.75: written back, scale (3 - 1) * 0.75 + 1, flattened to 1 - 0.5^2
    assert_eq!(own!(s, Aged).draw_age, 0.75);
    assert_eq!(
        x.calls,
        [
            "alpharef 0.5",
            "zbuffer 2",
            "blend 4 5",
            "shading 0",
            "lighting Unit",
            "texture",
            "scale 2.5",
            "transform 4 0 0 scaled 1 1 0.75",
            "opacity 1",
            "draw 1"
        ]
    );
    // the last tenth fades; a zero size draws at the smallest scale
    own_mut!(s, Aged).draw_age = 0.8;
    let g = EeGfxGraphicFacts { size: 0.0, start_size: 0.0, has_object: false, ..facts() };
    let (_, x) = run(EeGfxEffect3DOp::DrawPass6, &mut s, &g, &mut h);
    let eased = 1.0 - (1.0f32 - 0.8) * (1.0 - 0.8);
    assert_eq!(x.calls[0], "alpharef 0");
    assert_eq!(x.calls[6], "scale 0.00001");
    assert_eq!(x.calls[8], format!("opacity {}", (1.0 - eased) * 10.0));
    for op in [EeGfxEffect3DOp::DrawPass2, EeGfxEffect3DOp::DrawPass4, EeGfxEffect3DOp::DrawPass5] {
        let (result, x) = run(op, &mut s, &facts(), &mut h);
        assert_eq!((result, x.calls.len()), (Ok(()), 0));
    }
}

#[test]
fn the_flash_sits_on_its_unit_and_draws_in_front() {
    let mut h = Host::default();
    let mut f = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_SCREEN_FLASH);
    own_mut!(f, Aged).age = 0.5;
    let _ = run(EeGfxEffect3DOp::Create(None), &mut f, &facts(), &mut h);
    assert_eq!(own!(f, Aged).age, 0.0);
    assert_eq!(run(EeGfxEffect3DOp::SetUp, &mut f, &facts(), &mut h).0, Err(Stop::Failed(Error::NotFound)));
    assert_eq!((f.base.transformation.m[0][3], f.base.transformation.m[2][3], f.base.bounding_radius), (7.0, 9.0, 3.0));
    assert_eq!(h.calls, ["position", "move", "media"]);
    own_mut!(f, Aged).draw_age = 0.5;
    let (result, x) = run(EeGfxEffect3DOp::DrawPass6, &mut f, &facts(), &mut h);
    assert_eq!(result, Ok(()));
    assert_eq!(
        x.calls,
        [
            "alpharef 0.5",
            "lighting White",
            "fogfactor 7 8 9 1",
            "ambient 0.375 0.375 0.375",
            "blend 1 1",
            "shading 0",
            "depth 0 0",
            "zbuffer 2",
            "zcompare 1",
            "color 1 1 1",
            "material opacity 1",
            "transform 7 8 9",
            "scale 3",
            "texture",
            "draw 1",
            "fog 1",
            "depth 0 1",
            "zbuffer 3",
            "zcompare 2"
        ]
    );
}

#[test]
fn both_save_and_load_their_age_ignoring_the_base_and_the_media() {
    for kind in [EE_GFX_EFFECT_KIND_WATER_SPLASH, EE_GFX_EFFECT_KIND_SCREEN_FLASH] {
        let mut h = Host::default();
        let mut r = EeGfxEffectRecord::new(kind);
        own_mut!(r, Aged).age = 0.625;
        let mut m = WordFile::default();
        assert_eq!(
            effect3d_file(
                EeGfxEffect3DOp::Save,
                Err(Error::AlreadyOpen),
                &mut r,
                &mut m,
                SaveVersion::default(),
                &mut h
            ),
            Ok(())
        );
        assert_eq!(m.items, [0.625f32.to_bits()]);
        let mut back = EeGfxEffectRecord::new(kind);
        assert_eq!(
            effect3d_file(
                EeGfxEffect3DOp::Load,
                Err(Error::AlreadyOpen),
                &mut back,
                &mut WordFile::new(m.items),
                SaveVersion::default(),
                &mut h
            ),
            Ok(())
        );
        assert_eq!((own!(back, Aged).age, h.calls.len()), (0.625, 1));
    }
}
