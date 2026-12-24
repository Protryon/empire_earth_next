//! `effect_decal.rs`'s virtuals over the scripted host and the logging rasterizer.

use super::*;
use crate::gfx::effect_2d::{effect2d, effect2d_file};
use crate::gfx::effect_2d_mock::Host;
use crate::gfx::effect_file_mock::TypedFile;
use crate::gfx::effect_record::{own, own_mut};
use crate::gfx::effect_state::EeGfxEffectRecord;
use crate::gfx::effect_state::EeGfxParticleTick;
use crate::gfx::effect_state::Stop;
use crate::gfx::raster::LogRaster;
use ee_base::fs::Error;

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
    // SAFETY (each call): the record is live and only reached through this pointer during the call
    {
        assert_eq!(
            x.drawn(EeGfxEffect3DOp::SetUp.draws(), |l| effect2d(EeGfxEffect3DOp::SetUp, &mut r, &g, &mut h, l)),
            Ok(())
        );
        assert_eq!((r.base.position, r.base.bounding_radius), (Ge3DPoint { x: 4.0, y: 5.0, z: 6.0 }, 3.0));
        assert_eq!(
            x.drawn(EeGfxEffect3DOp::Queue.draws(), |l| effect2d(EeGfxEffect3DOp::Queue, &mut r, &g, &mut h, l)),
            Ok(())
        );
        assert_eq!((own!(r, Decal).draw_age, own!(r, Decal).draw_size), (0.05, (0.05f32 * 10.0) * 2.0));
        let _ = x
            .drawn(EeGfxEffect3DOp::DrawPass2.draws(), |l| effect2d(EeGfxEffect3DOp::DrawPass2, &mut r, &g, &mut h, l));
        assert_eq!(x.calls[0], format!("sprite 1 4 5 6 color 1 1 1 rotation 0.5 size {} 0.5 0.75 0", 1.0f32));
        own_mut!(r, Decal).age = 0.9;
        let _ = x.drawn(EeGfxEffect3DOp::Queue.draws(), |l| effect2d(EeGfxEffect3DOp::Queue, &mut r, &g, &mut h, l));
        assert_eq!(own!(r, Decal).draw_size, 2.0);
        let _ = x
            .drawn(EeGfxEffect3DOp::DrawPass2.draws(), |l| effect2d(EeGfxEffect3DOp::DrawPass2, &mut r, &g, &mut h, l));
        assert!(x.calls[1].ends_with(&format!(" {} 0.75 0", 0.5f32 * ((1.0f32 - 0.9) * 5.0))));
        own_mut!(r, Decal).hidden = 1.0;
        let _ = x
            .drawn(EeGfxEffect3DOp::DrawPass2.draws(), |l| effect2d(EeGfxEffect3DOp::DrawPass2, &mut r, &g, &mut h, l));
        assert_eq!(x.calls.len(), 2);
        assert_eq!(
            x.drawn(EeGfxEffect3DOp::Step.draws(), |l| effect2d(EeGfxEffect3DOp::Step, &mut r, &g, &mut h, l)),
            Ok(())
        );
        assert_eq!(
            x.drawn(EeGfxEffect3DOp::Step.draws(), |l| effect2d(EeGfxEffect3DOp::Step, &mut r, &g, &mut h, l)),
            Err(Stop::Ended)
        );
    }
    assert!(h.calls.contains(&"queue 0".to_string()));
    let mut f = TypedFile::default();
    assert_eq!(effect2d_file(EeGfxEffect3DOp::Save, &mut r, &mut f, SaveVersion::default(), &mut h), Ok(()));
    let mut back = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_DECAL);
    h.media = Some(Error::Failed);
    // the media's result is ignored
    assert_eq!(effect2d_file(EeGfxEffect3DOp::Load, &mut back, &mut f, SaveVersion::default(), &mut h), Ok(()));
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
    // SAFETY (each call): as above
    {
        assert_eq!(
            x.drawn(EeGfxEffect3DOp::SetUp.draws(), |l| effect2d(EeGfxEffect3DOp::SetUp, &mut r, &g, &mut h, l)),
            Ok(())
        );
        // Fixed orientation consumes only the brightness draw.
        let mut expected = ee_base::random::URandom::new(1);
        expected.generate();
        assert_eq!(h.random.random_seed(), expected.seed);
        assert_eq!(
            (r.base.bounding_radius, own!(r, Particle2d).particle.yaw, own!(r, Particle2d).particle.brightness),
            (3.0, 0.0, 0.5)
        );
        assert_eq!(
            x.drawn(EeGfxEffect3DOp::Queue.draws(), |l| effect2d(EeGfxEffect3DOp::Queue, &mut r, &g, &mut h, l)),
            Ok(())
        );
        assert!(own!(r, Particle2d).display().moved);
        assert_eq!(own!(r, Particle2d).display().draw_position.x, 0.1);
        assert_eq!((own!(r, Particle2d).particle.age, own!(r, Particle2d).particle.last_time), (0.0, 0.0));
        let _ = x
            .drawn(EeGfxEffect3DOp::DrawPass6.draws(), |l| effect2d(EeGfxEffect3DOp::DrawPass6, &mut r, &g, &mut h, l));
        assert_eq!(
            x.calls[0],
            format!(
                "sprite 2 0.1 0 0 color 0.1 0.2 0.3 rotation 0 size {} {} 0.5 0",
                2.0f32 * 0.1 + 1.0,
                (1.0f32 - 0.1) * 0.8
            )
        );
        let g1 = EeGfxGraphicFacts { flag1: true, ..g };
        let _ = x.drawn(EeGfxEffect3DOp::DrawPass6.draws(), |l| {
            effect2d(EeGfxEffect3DOp::DrawPass6, &mut r, &g1, &mut h, l)
        });
        assert!(x.calls[1].starts_with("sprite 0 "));
        assert_eq!(
            x.drawn(EeGfxEffect3DOp::Step.draws(), |l| effect2d(EeGfxEffect3DOp::Step, &mut r, &g, &mut h, l)),
            Ok(())
        );
        assert_eq!(r.base.display_position(r.base.position).x, 0.1);
        assert_eq!(r.base.position.x, 0.0);
        assert!(!own!(r, Particle2d).display().moved);
        h.tick.now = 2000.0;
        assert_eq!(
            x.drawn(EeGfxEffect3DOp::Step.draws(), |l| effect2d(EeGfxEffect3DOp::Step, &mut r, &g, &mut h, l)),
            Err(Stop::Ended)
        );
    }
    assert_eq!(h.calls.iter().filter(|c| *c == "move").count(), 1);
    let mut f = TypedFile::default();
    assert_eq!(effect2d_file(EeGfxEffect3DOp::Save, &mut r, &mut f, SaveVersion::default(), &mut h), Ok(()));
    let mut back = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_PARTICLE_2D);
    back.base.position = Ge3DPoint { x: 9.0, y: 8.0, z: 7.0 };
    h.tick.duration = 1500;
    assert_eq!(effect2d_file(EeGfxEffect3DOp::Load, &mut back, &mut f, SaveVersion::new(1, 0), &mut h), Ok(()));
    assert_eq!(
        (own!(back, Particle2d).particle.draw_position, own!(back, Particle2d).particle.duration),
        (back.base.position, 1500.0)
    );
    assert_eq!(own!(back, Particle2d).particle.velocity, own!(r, Particle2d).particle.velocity);
}

#[test]
fn the_damage_controller_draws_and_sets_up_nothing() {
    let mut r = EeGfxEffectRecord::new(crate::gfx::effect_state::EE_GFX_EFFECT_KIND_DAMAGED);
    let mut h = Host::default();
    let mut x = LogRaster::default();
    let g = EeGfxGraphicFacts::default();
    // SAFETY (each call): the record is live and only reached through this pointer during the call
    {
        assert_eq!(
            x.drawn(EeGfxEffect3DOp::Create(None).draws(), |l| effect2d(
                EeGfxEffect3DOp::Create(None),
                &mut r,
                &g,
                &mut h,
                l
            )),
            Ok(())
        );
        assert_eq!(
            x.drawn(EeGfxEffect3DOp::SetUp.draws(), |l| effect2d(EeGfxEffect3DOp::SetUp, &mut r, &g, &mut h, l)),
            Ok(())
        );
        assert_eq!(
            x.drawn(EeGfxEffect3DOp::Queue.draws(), |l| effect2d(EeGfxEffect3DOp::Queue, &mut r, &g, &mut h, l)),
            Err(Stop::Unseen)
        );
        assert_eq!(
            x.drawn(EeGfxEffect3DOp::DrawPass2.draws(), |l| effect2d(
                EeGfxEffect3DOp::DrawPass2,
                &mut r,
                &g,
                &mut h,
                l
            )),
            Ok(())
        );
    }
    assert!(h.calls.is_empty() && x.calls.is_empty());
}
