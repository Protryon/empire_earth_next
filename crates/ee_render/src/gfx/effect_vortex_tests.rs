//! `effect_vortex.rs`'s virtuals over a mock host and the logging rasterizer.

use super::*;
use crate::gfx::effect_draw::{drawn_effect, EffectQueue, TestPictures};
use crate::gfx::effect_file_mock::WordFile;
use crate::gfx::effect_orbit::EeGfxOrbital;
use crate::gfx::effect_record::{of, own, own_mut};
use crate::gfx::effect_state::{EeGfxEffectRecord, EffectBase};
use crate::gfx::raster::LogRaster;
use ee_sim::world::graphic_effects::GraphicKind;

#[derive(Default)]
struct Host {
    calls: Vec<String>,
}

impl EffectHost for Host {
    fn base_queue(&mut self, _r: &mut EffectBase) -> OpResult {
        Ok(())
    }
    fn queue(&mut self, queue: EffectQueue) {
        self.calls.push(format!("queue {queue:?}"));
    }
    fn load_media(&mut self) -> Result<()> {
        self.calls.push("media".into());
        Ok(())
    }
    fn move_to(&mut self, _r: &mut EffectBase, _at: Ge3DPoint) {
        self.calls.push("move".into());
    }
}

impl PlaceHost for Host {
    fn unit_location(&mut self) -> GeTransformation {
        GeTransformation::IDENTITY
    }
}

impl OrbitalHost for Host {
    fn orbital_count(&mut self) -> u32 {
        2
    }
    fn orbital(&mut self, i: u32) -> EeGfxOrbital {
        EeGfxOrbital { speed: 1.0 + i as f32, angle: 0.5 }
    }
}

impl VortexHost for Host {
    fn has_complex(&mut self) -> bool {
        false
    }
}

#[test]
fn vortex_spins_ages_and_fades() {
    let mut r = EeGfxEffectRecord::new(GraphicKind::VORTEX);
    let create = EffectOp::Start(EffectStart::At(Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 }));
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
    {
        let _ = vortex(create, of!(r, Vortex), &g, &mut h);
        assert_eq!(
            (r.base.position, own!(r, Vortex).sprite.start),
            (Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 }, Ge3DPoint::default())
        );
        let _ = vortex(EffectOp::SetUp, of!(r, Vortex), &g, &mut h);
        assert_eq!((own!(r, Vortex).sprite.angle, r.base.bounding_radius), (0.1, 2.0));
        for _ in 0..2 {
            assert_eq!(vortex(EffectOp::Step, of!(r, Vortex), &g, &mut h), Ok(()));
        }
        // 0.1 + 0.5 + 0.5 wraps once
        assert!((own!(r, Vortex).sprite.angle - 0.1).abs() < 1e-6);
        assert_eq!(own!(r, Vortex).sprite.age, 0.2);
        let _ = vortex(EffectOp::Queue, of!(r, Vortex), &g, &mut h);
        own_mut!(r, Vortex).sprite.draw_age = 0.95;
        drawn_effect(&mut x, &r, &g, &TestPictures::default());
    }
    assert_eq!(x.calls[5], "transform 1 2 3.2");
    assert!(x.calls.iter().any(|c| c.starts_with("opacity 0.49") || c.starts_with("opacity 0.50")));
    assert_eq!(x.calls.last().unwrap(), "draw 1");
    // a load copies the graphic's orbitals; the draw poses them
    let mut m = WordFile::default();
    let _ = vortex_file(false, of!(r, Vortex), &mut m, &mut h);
    let mut back = EeGfxEffectRecord::new(GraphicKind::VORTEX);
    assert_eq!(vortex_file(true, of!(back, Vortex), &mut m, &mut h), Ok(()));
    assert_eq!(
        (own!(back, Vortex).orbit.count, own!(back, Vortex).sprite.age, own!(back, Vortex).sprite.angle),
        (2, own!(r, Vortex).sprite.age, own!(r, Vortex).sprite.angle)
    );
    let mut x = LogRaster::default();
    // SAFETY: as above
    {
        drawn_effect(&mut x, &back, &g, &TestPictures::default());
        let _ = vortex(EffectOp::Step, of!(back, Vortex), &g, &mut h);
        assert_eq!(orbitals(&mut own_mut!(back, Vortex).orbit).list[1].angle, 0.7);
    }
    assert_eq!(x.calls.iter().filter(|c| c.starts_with("pre ")).count(), 2);
}
