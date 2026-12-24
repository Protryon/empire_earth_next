//! `effect_vortex.rs`'s virtuals over a mock host and the logging rasterizer.

use super::*;
use crate::gfx::effect_2d::{effect2d, effect2d_file};
use crate::gfx::effect_confirm::{EeGfxConfirmGoal, EeGfxConfirmUnit};
use crate::gfx::effect_file_mock::WordFile;
use crate::gfx::effect_orbit::EeGfxOrbital;
use crate::gfx::effect_record::{own, own_mut};
use crate::gfx::effect_state::EeGfxEffectRecord;
use crate::gfx::effect_state::EffectBase;
use crate::gfx::effect_state::SaveVersion;
use crate::gfx::effect_vent::EeGfxFrames;
use crate::gfx::raster::{EeGfxModel, LogRaster};

#[derive(Default)]
struct Host {
    calls: Vec<String>,
}

impl Effect2DHost for Host {
    fn base_queue(&mut self, _r: &mut EffectBase) -> OpResult {
        Ok(())
    }
    fn queue(&mut self, index: u32) {
        self.calls.push(format!("queue {index}"));
    }
    fn load_media(&mut self) -> Result<()> {
        panic!("not the vortex's")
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
        GeTransformation::IDENTITY
    }
    fn terrain_z(&mut self, _x: f32, _y: f32) -> f32 {
        0.0
    }
    fn object_media(&mut self) -> Result<()> {
        self.calls.push("media".into());
        Ok(())
    }
    fn orbital_count(&mut self) -> u32 {
        2
    }
    fn orbital(&mut self, i: u32) -> EeGfxOrbital {
        EeGfxOrbital { speed: 1.0 + i as f32, angle: 0.5 }
    }
    fn orbital_model(&mut self, _: u32) -> EeGfxModel {
        EeGfxModel::NULL
    }
}

#[test]
fn vortex_spins_ages_and_fades() {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_VORTEX);
    let create = EeGfxEffect3DOp::CreateAt(Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 });
    let mut h = Host::default();
    let mut x = LogRaster::default();
    let g = EeGfxGraphicFacts {
        size: 2.0,
        duration: 1000,
        tick_time: 100.0,
        tick_seconds: 0.1,
        param1: 0.005,
        ..Default::default()
    };
    // SAFETY (each call): the record is live and only reached through this pointer during the call
    {
        let _ = x.drawn(create.draws(), |l| effect2d(create, &mut r, &g, &mut h, l));
        assert_eq!(
            (r.base.position, own!(r, Vortex).sprite.start),
            (Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 }, Ge3DPoint::default())
        );
        let _ = x.drawn(EeGfxEffect3DOp::SetUp.draws(), |l| effect2d(EeGfxEffect3DOp::SetUp, &mut r, &g, &mut h, l));
        assert_eq!((own!(r, Vortex).sprite.angle, r.base.bounding_radius), (0.1, 2.0));
        for _ in 0..2 {
            assert_eq!(
                x.drawn(EeGfxEffect3DOp::Step.draws(), |l| effect2d(EeGfxEffect3DOp::Step, &mut r, &g, &mut h, l)),
                Ok(())
            );
        }
        // 0.1 + 0.5 + 0.5 wraps once
        assert!((own!(r, Vortex).sprite.angle - 0.1).abs() < 1e-6);
        assert_eq!(own!(r, Vortex).sprite.age, 0.2);
        let _ = x.drawn(EeGfxEffect3DOp::Queue.draws(), |l| effect2d(EeGfxEffect3DOp::Queue, &mut r, &g, &mut h, l));
        own_mut!(r, Vortex).sprite.draw_age = 0.95;
        let _ = x
            .drawn(EeGfxEffect3DOp::DrawPass5.draws(), |l| effect2d(EeGfxEffect3DOp::DrawPass5, &mut r, &g, &mut h, l));
    }
    assert_eq!(x.calls[5], "transform 1 2 3.2");
    assert!(x.calls.iter().any(|c| c.starts_with("opacity 0.49") || c.starts_with("opacity 0.50")));
    assert_eq!(x.calls.last().unwrap(), "draw 1");
    // a load copies the graphic's orbitals; the draw poses them
    let mut m = WordFile::default();
    let _ = effect2d_file(EeGfxEffect3DOp::Save, &mut r, &mut m, SaveVersion::default(), &mut h);
    let mut back = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_VORTEX);
    assert_eq!(effect2d_file(EeGfxEffect3DOp::Load, &mut back, &mut m, SaveVersion::default(), &mut h), Ok(()));
    assert_eq!(
        (own!(back, Vortex).orbit.count, own!(back, Vortex).sprite.age, own!(back, Vortex).sprite.angle),
        (2, own!(r, Vortex).sprite.age, own!(r, Vortex).sprite.angle)
    );
    let mut x = LogRaster::default();
    // SAFETY: as above
    {
        let _ = x.drawn(EeGfxEffect3DOp::DrawPass5.draws(), |l| {
            effect2d(EeGfxEffect3DOp::DrawPass5, &mut back, &g, &mut h, l)
        });
        let _ = x.drawn(EeGfxEffect3DOp::Step.draws(), |l| effect2d(EeGfxEffect3DOp::Step, &mut back, &g, &mut h, l));
        assert_eq!(orbitals(&mut own_mut!(back, Vortex).orbit).list[1].angle, 0.7);
    }
    assert_eq!(x.calls.iter().filter(|c| c.starts_with("pre ")).count(), 2);
}
