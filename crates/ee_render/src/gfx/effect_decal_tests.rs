//! `effect_decal.rs`'s virtuals over the scripted host and the logging rasterizer.

use super::*;
use crate::gfx::effect_2d_mock::Host;
use crate::gfx::effect_draw::{drawn_effect, TestPictures};
use crate::gfx::effect_file_mock::TypedFile;
use crate::gfx::effect_record::{own, own_mut, EffectState};
use crate::gfx::effect_state::{EeGfxEffectRecord, EeGfxParticleTick, Stop, EE_GFX_EFFECT_KIND_PARTICLE_2D};
use crate::gfx::raster::LogRaster;
use ee_base::fs::Error;

/// One operation of the effect's family.
fn effect(op: EeGfxEffect3DOp, r: &mut EeGfxEffectRecord, g: &EeGfxGraphicFacts, h: &mut Host) -> OpResult {
    let EeGfxEffectRecord { base, own } = r;
    match own {
        EffectState::Decal(own) => decal(op, &mut EffectOf { base, own }, g, h),
        EffectState::Particle2d(own) => particle(op, &mut EffectOf { base, own }, g, h),
        other => panic!("another family: {other:?}"),
    }
}

/// Its `Load` or `Save`.
fn file(load: bool, r: &mut EeGfxEffectRecord, f: &mut TypedFile, version: SaveVersion, h: &mut Host) -> Result<()> {
    let EeGfxEffectRecord { base, own } = r;
    match own {
        EffectState::Decal(own) => decal_file(load, &mut EffectOf { base, own }, f, h),
        EffectState::Particle2d(own) => particle_file(load, &mut EffectOf { base, own }, f, version, h),
        other => panic!("another family: {other:?}"),
    }
}

#[test]
fn the_decal_sets_up_grows_fades_and_ages() {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_DECAL);
    own_mut!(r, Decal).transformation.m[0][3] = 4.0;
    own_mut!(r, Decal).transformation.m[1][3] = 5.0;
    own_mut!(r, Decal).transformation.m[2][3] = 6.0;
    own_mut!(r, Decal).size = 2.0;
    own_mut!(r, Decal).age = 0.05;
    own_mut!(r, Decal).rotation = 0.5;
    let mut h = Host::default();
    let mut x = LogRaster::default();
    let g = EeGfxGraphicFacts {
        size: 3.0,
        flag2: true,
        alpha: 0.5,
        param1: 0.75,
        tick_seconds: 0.1,
        duration: 1000,
        ..Default::default()
    };
    {
        assert_eq!(effect(EeGfxEffect3DOp::SetUp, &mut r, &g, &mut h), Ok(()));
        assert_eq!((r.base.position, r.base.bounding_radius), (Ge3DPoint { x: 4.0, y: 5.0, z: 6.0 }, 3.0));
        assert_eq!(effect(EeGfxEffect3DOp::Queue, &mut r, &g, &mut h), Ok(()));
        assert_eq!((own!(r, Decal).draw_age, own!(r, Decal).draw_size), (0.05, (0.05f32 * 10.0) * 2.0));
        drawn_effect(&mut x, &r, &g, &TestPictures::default());
        assert_eq!(x.calls[0], format!("sprite 1 4 5 6 color 1 1 1 rotation 0.5 size {} 0.5 0.75 0", 1.0f32));
        own_mut!(r, Decal).age = 0.9;
        let _ = effect(EeGfxEffect3DOp::Queue, &mut r, &g, &mut h);
        assert_eq!(own!(r, Decal).draw_size, 2.0);
        drawn_effect(&mut x, &r, &g, &TestPictures::default());
        assert!(x.calls[1].ends_with(&format!(" {} 0.75 0", 0.5f32 * ((1.0f32 - 0.9) * 5.0))));
        own_mut!(r, Decal).hidden = 1.0;
        drawn_effect(&mut x, &r, &g, &TestPictures::default());
        assert_eq!(x.calls.len(), 2);
        assert_eq!(effect(EeGfxEffect3DOp::Step, &mut r, &g, &mut h), Ok(()));
        assert_eq!(effect(EeGfxEffect3DOp::Step, &mut r, &g, &mut h), Err(Stop::Ended));
    }
    assert!(h.calls.contains(&"queue Ground".to_string()));
    let mut f = TypedFile::default();
    assert_eq!(file(false, &mut r, &mut f, SaveVersion::default(), &mut h), Ok(()));
    let mut back = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_DECAL);
    h.media = Some(Error::Failed);
    // the media's result is ignored
    assert_eq!(file(true, &mut back, &mut f, SaveVersion::default(), &mut h), Ok(()));
    assert_eq!(
        (own!(back, Decal).size, own!(back, Decal).age, own!(back, Decal).hidden),
        (2.0, own!(r, Decal).age, 0.0)
    );
}

#[test]
fn the_particle_moves_in_the_queue_and_steps_to_the_move() {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_PARTICLE_2D);
    own_mut!(r, Particle2d).particle.velocity = Ge3DPoint { x: 1.0, y: 0.0, z: 0.0 };
    own_mut!(r, Particle2d).particle.duration = 1000.0;
    let mut h =
        Host { tick: EeGfxParticleTick { now: 100.0, duration: 1000, ..Default::default() }, ..Default::default() };
    let mut x = LogRaster::default();
    let g = EeGfxGraphicFacts {
        size: 3.0,
        start_size: 1.0,
        param1: 0.8,
        param2: 0.5,
        param5: 0.1,
        param6: 0.2,
        param7: 0.3,
        int_param1: 1,
        ..Default::default()
    };
    {
        assert_eq!(effect(EeGfxEffect3DOp::SetUp, &mut r, &g, &mut h), Ok(()));
        // Fixed orientation consumes only the brightness draw.
        let mut expected = ee_base::random::URandom::new(1);
        expected.generate();
        assert_eq!(h.random.random_seed(), expected.seed);
        assert_eq!(
            (r.base.bounding_radius, own!(r, Particle2d).particle.yaw, own!(r, Particle2d).particle.brightness),
            (3.0, 0.0, 0.5)
        );
        assert_eq!(effect(EeGfxEffect3DOp::Queue, &mut r, &g, &mut h), Ok(()));
        assert!(own!(r, Particle2d).display().moved);
        assert_eq!(own!(r, Particle2d).display().draw_position.x, 0.1);
        assert_eq!((own!(r, Particle2d).particle.age, own!(r, Particle2d).particle.last_time), (0.0, 0.0));
        drawn_effect(&mut x, &r, &g, &TestPictures::default());
        assert_eq!(
            x.calls[0],
            format!(
                "sprite 2 0.1 0 0 color 0.1 0.2 0.3 rotation 0 size {} {} 0.5 0",
                2.0f32 * 0.1 + 1.0,
                (1.0f32 - 0.1) * 0.8
            )
        );
        let g1 = EeGfxGraphicFacts { flag1: true, ..g };
        drawn_effect(&mut x, &r, &g1, &TestPictures::default());
        assert!(x.calls[1].starts_with("sprite 0 "));
        assert_eq!(effect(EeGfxEffect3DOp::Step, &mut r, &g, &mut h), Ok(()));
        assert_eq!(r.base.display_position(r.base.position).x, 0.1);
        assert_eq!(r.base.position.x, 0.0);
        assert!(!own!(r, Particle2d).display().moved);
        h.tick.now = 2000.0;
        assert_eq!(effect(EeGfxEffect3DOp::Step, &mut r, &g, &mut h), Err(Stop::Ended));
    }
    assert_eq!(h.calls.iter().filter(|c| *c == "move").count(), 1);
    let mut f = TypedFile::default();
    assert_eq!(file(false, &mut r, &mut f, SaveVersion::default(), &mut h), Ok(()));
    let mut back = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_PARTICLE_2D);
    back.base.position = Ge3DPoint { x: 9.0, y: 8.0, z: 7.0 };
    h.tick.duration = 1500;
    assert_eq!(file(true, &mut back, &mut f, SaveVersion::new(1, 0), &mut h), Ok(()));
    assert_eq!(
        (own!(back, Particle2d).particle.draw_position, own!(back, Particle2d).particle.duration),
        (back.base.position, 1500.0)
    );
    assert_eq!(own!(back, Particle2d).particle.velocity, own!(r, Particle2d).particle.velocity);
}
