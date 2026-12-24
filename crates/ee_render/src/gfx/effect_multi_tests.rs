//! `effect_multi.rs`'s tests: the multi-effect's virtuals over a mock host and the logging rasterizer.

use super::*;
use crate::gfx::effect_beam::EeGfxBeamUnit;
use crate::gfx::effect_file_mock::NoFile;
use crate::gfx::effect_rising::{effect3d, effect3d_file};
use crate::gfx::effect_state::EeGfxEffectRecord;
use crate::gfx::effect_state::EffectBase;
use crate::gfx::effect_state::SaveVersion;
use crate::gfx::effect_state::Stop;
use crate::gfx::raster::{EeGfxModel, EeGfxTexture, LogRaster};
use ee_base::fs::{Error, Result};
use ee_base::math::types::{Ge3DPoint, GeVector};

#[derive(Default)]
struct Host {
    calls: Vec<String>,
}

impl Effect3DHost for Host {
    fn unit_position(&mut self) -> Ge3DPoint {
        self.calls.push("position".into());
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
        Ok(())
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
    fn beam_unit(&mut self) -> EeGfxBeamUnit {
        EeGfxBeamUnit::default()
    }
    fn beam_hidden(&mut self) -> bool {
        false
    }
    fn place_linked(&mut self, _point: &Ge3DPoint) {}
    fn create_linked(&mut self, index: u32) {
        self.calls.push(format!("linked {index}"));
    }
    fn orbital_model(&mut self, _: u32) -> EeGfxModel {
        EeGfxModel::NULL
    }
}

fn run(op: EeGfxEffect3DOp, r: &mut EeGfxEffectRecord, g: &EeGfxGraphicFacts, h: &mut Host) -> (OpResult, Vec<String>) {
    let mut x = LogRaster::default();
    let res = x.drawn(op.draws(), |l| effect3d(op, r, g, h, l));
    (res, x.calls)
}

#[test]
fn the_multi_effect_starts_its_linked_effects_through_every_entry_point() {
    for op in [
        EeGfxEffect3DOp::Create(None),
        EeGfxEffect3DOp::CreateAt(Ge3DPoint::default()),
        EeGfxEffect3DOp::CreateLine(Default::default()),
    ] {
        for third in [false, true] {
            let mut h = Host::default();
            let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_MULTI_EFFECT);
            let g = EeGfxGraphicFacts { has_linked3: third, has_linked1: false, ..Default::default() };
            let (res, draws) = run(op, &mut r, &g, &mut h);
            assert_eq!(res, Ok(()));
            assert!(draws.is_empty());
            let want: Vec<String> =
                if third { vec!["linked 1", "linked 2", "linked 3"] } else { vec!["linked 1", "linked 2"] }
                    .into_iter()
                    .map(String::from)
                    .collect();
            assert_eq!(h.calls, want);
            assert_eq!(r, EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_MULTI_EFFECT));
        }
    }
}

#[test]
fn the_multi_effect_is_never_queued_or_drawn_and_ends_at_its_first_step() {
    let mut h = Host::default();
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_MULTI_EFFECT);
    let g = EeGfxGraphicFacts { has_linked3: true, ..Default::default() };
    assert_eq!(run(EeGfxEffect3DOp::SetUp, &mut r, &g, &mut h).0, Ok(()));
    assert_eq!(run(EeGfxEffect3DOp::Queue, &mut r, &g, &mut h).0, Err(Stop::Unseen));
    for op in [
        EeGfxEffect3DOp::DrawPass2,
        EeGfxEffect3DOp::DrawPass3,
        EeGfxEffect3DOp::DrawPass4,
        EeGfxEffect3DOp::DrawPass5,
        EeGfxEffect3DOp::DrawPass6,
        EeGfxEffect3DOp::Repair,
    ] {
        assert_eq!(run(op, &mut r, &g, &mut h), (Ok(()), vec![]));
    }
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut r, &g, &mut h).0, Err(Stop::Ended));
    assert!(h.calls.is_empty());
    assert_eq!(r, EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_MULTI_EFFECT));
}

#[test]
fn the_multi_effect_loads_and_saves_only_the_base() {
    let mut h = Host::default();
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_MULTI_EFFECT);
    for base in [Ok(()), Err(Error::AlreadyOpen)] {
        assert_eq!(
            effect3d_file(EeGfxEffect3DOp::Load, base, &mut r, &mut NoFile, SaveVersion::minor(268), &mut h),
            base
        );
        assert_eq!(
            effect3d_file(EeGfxEffect3DOp::Save, base, &mut r, &mut NoFile, SaveVersion::minor(268), &mut h),
            base
        );
    }
    assert!(h.calls.is_empty());
}
