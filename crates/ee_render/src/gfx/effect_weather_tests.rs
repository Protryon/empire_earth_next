//! `effect_weather.rs`'s virtuals: a rain and a snow over a mock map and the logging rasterizer.

use super::*;
use crate::gfx::effect_beam::EeGfxBeamUnit;
use crate::gfx::effect_common::with_storm;
use crate::gfx::effect_file_mock::WordFile;
use crate::gfx::effect_record::{of, own, own_mut};
use crate::gfx::effect_rising::{effect3d, effect3d_file};
use crate::gfx::effect_state::EeGfxEffectRecord;
use crate::gfx::effect_state::EffectBase;
use crate::gfx::effect_state::EffectRandom;
use crate::gfx::effect_state::SaveVersion;
use crate::gfx::effect_state::Stop;
use crate::gfx::effect_storm::EeGfxStormDrop;
use crate::gfx::raster::{EeGfxModel, EeGfxTexture, LogRaster};
use ee_base::fs::Error;
use ee_base::math::types::GeVector;
use std::sync::Arc;

/// A map of land tiles 0..20 square at height x + y (water where x is 7); steps go one tile in x towards the target.
#[derive(Default)]
struct Host {
    rng: Arc<EffectRandom>,
    calls: Vec<String>,
    base: Option<Stop>,
}

impl Effect3DHost for Host {
    fn effect_random(&self) -> Arc<EffectRandom> {
        Arc::clone(&self.rng)
    }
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
        self.base.map_or(Ok(()), Err)
    }
    fn queue(&mut self, index: u32) {
        self.calls.push(format!("queue {index}"));
    }
    fn load_media(&mut self) -> Result<()> {
        Ok(())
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
    fn storm_is_water(&mut self, x: i32, _y: i32) -> bool {
        x == 7
    }
    fn storm_ground_z(&mut self, x: i32, y: i32) -> f32 {
        (x + y) as f32
    }
    fn storm_ripple(&mut self, x: f32, y: f32) {
        self.calls.push(format!("ripple {x} {y}"));
    }
    fn rain_sounds(&mut self, _r: &EffectOf<'_, EeGfxEffectStorm>, start: bool, rumble: i32) {
        self.calls.push(format!("sounds {start} {rumble}"));
    }
    fn orbital_model(&mut self, _: u32) -> EeGfxModel {
        EeGfxModel::NULL
    }
}

/// A storm of `kind` over tiles (2..5, 3) as the tiles' constructor makes it.
fn storm(kind: EffectKind, h: &mut Host) -> Box<EeGfxEffectRecord> {
    let mut r = Box::new(EeGfxEffectRecord::new(kind));
    let tiles = [[2, 3], [3, 3], [4, 3], [5, 3]];
    own_mut!(r, Storm).set_tiles(&tiles);
    let _ = call(EeGfxEffect3DOp::Create(None), &mut r, &facts(), h, &mut LogRaster::default());
    r
}

fn facts() -> EeGfxGraphicFacts {
    EeGfxGraphicFacts {
        param1: 2.0,
        param2: 8.0,
        param3: 1.0,
        duration: 1000,
        int_param1: 11,
        int_param2: 12,
        int_param3: 13,
        tick_time: 100.0,
        world_speed: 1.0,
        has_object: true,
        alpha_ref: 0.25,
        ..Default::default()
    }
}

fn call(
    op: EeGfxEffect3DOp,
    r: &mut EeGfxEffectRecord,
    g: &EeGfxGraphicFacts,
    h: &mut Host,
    x: &mut LogRaster,
) -> OpResult {
    x.drawn(op.draws(), |l| effect3d(op, r, g, h, l))
}

#[test]
fn rain_creation_advances_only_its_hosts_random_stream() {
    let mut first = Host::default();
    let mut second = Host::default();
    let seed = second.rng.random_seed();
    drop(storm(EE_GFX_EFFECT_KIND_RAIN, &mut first));
    let after_one = first.rng.random_seed();
    assert_ne!(after_one, seed);
    assert_eq!(second.rng.random_seed(), seed);

    drop(storm(EE_GFX_EFFECT_KIND_RAIN, &mut second));
    assert_eq!(second.rng.random_seed(), after_one);
    assert_eq!(first.rng.random_seed(), after_one);
}

#[test]
fn a_rain_stands_at_its_tiles_mean_and_waits_for_its_first_thunder() {
    let mut h = Host::default();
    h.rng.set_random_seed(5);
    let r = storm(EE_GFX_EFFECT_KIND_RAIN, &mut h);
    let s = &own!(r, Storm);
    assert_eq!((s.center_x, s.center_y), (3, 3));
    let t = r.base.transformation;
    assert_eq!((t.m[0][3], t.m[1][3], t.m[2][3]), (3.0, 3.0, 6.0));
    assert!(s.rumble_delay >= 0.0 && s.rumble_delay < 2250.0, "{}", s.rumble_delay);
    assert_eq!(h.calls, vec!["move"]);
}

#[test]
fn the_set_up_reads_the_settings_and_the_queue_builds_the_raindrop_once() {
    let mut h = Host::default();
    let mut r = storm(EE_GFX_EFFECT_KIND_RAIN, &mut h);
    h.calls.clear();
    let mut x = LogRaster::default();
    assert_eq!(call(EeGfxEffect3DOp::SetUp, &mut r, &facts(), &mut h, &mut x), Ok(()));
    let s = own!(r, Storm).clone();
    assert_eq!((s.fall_speed, s.spawn_height, s.density, s.duration), (2.0, 8.0, 1.0, 1000));
    assert_eq!(s.sounds, [11, 12, 13]);
    assert!(s.model.is_null() && x.calls.is_empty(), "the simulation builds no model");
    assert_eq!(r.base.bounding_radius, 1.5);
    assert_eq!(h.calls, vec!["move"]);
    assert_eq!(call(EeGfxEffect3DOp::Queue, &mut r, &facts(), &mut h, &mut x), Ok(()));
    assert_eq!(crate::gfx::raster::log_id(own!(r, Storm).model), 1);
    assert_eq!(
        x.calls,
        vec![
            "texture textures\\raindrop 16 true true -1 Clamp Modulate Modulate",
            "create EEE3DRainDropModel 1 3 1",
            "store 1 3 1",
            "ranges 1 1 3",
            "material opacity 0.47",
            "color 0.71 0.87 1",
            "texture",
            "normals",
            "bounds",
        ]
    );
    assert_eq!(x.model(x.made[0]).points[2], Ge3DPoint { x: 0.0, y: 0.0, z: 0.6 });
    assert_eq!(x.model(x.made[0]).triangles[0], [0, 1, 2]);
    x.calls.clear();
    let _ = call(EeGfxEffect3DOp::Repair, &mut r, &facts(), &mut h, &mut x);
    let _ = call(EeGfxEffect3DOp::Queue, &mut r, &facts(), &mut h, &mut x);
    assert!(x.calls.is_empty(), "{:?}", x.calls);
}

#[test]
fn the_snowflake_is_a_quad_without_a_tint_or_sounds() {
    let mut h = Host::default();
    let mut r = storm(EE_GFX_EFFECT_KIND_SNOW, &mut h);
    h.calls.clear();
    let mut x = LogRaster::default();
    let _ = call(EeGfxEffect3DOp::SetUp, &mut r, &facts(), &mut h, &mut x);
    assert_eq!(h.calls, vec!["move"]);
    let _ = call(EeGfxEffect3DOp::Queue, &mut r, &facts(), &mut h, &mut x);
    assert!(x.calls.contains(&"create EEE3DSnowFlakeModel 2 4 1".to_string()));
    assert!(x.calls.contains(&"material opacity 0.8".to_string()));
    assert!(!x.calls.iter().any(|c| c.starts_with("color")));
    assert_eq!(x.model(x.made[0]).triangles, vec![[0, 1, 2], [0, 2, 3]]);
    assert_eq!(own!(r, Storm).sounds, [0; 3]);
}

/// Puts drops into the storm's lists.
fn drops(r: &mut EeGfxEffectRecord, n: usize) {
    with_storm(of!(r, Storm), |_, l| {
        for i in 0..n {
            l.drops.push(EeGfxStormDrop {
                position: Ge3DPoint { x: i as f32, y: 1.0, z: 2.0 },
                angle: 0.5,
                ..Default::default()
            });
        }
    });
}

#[test]
fn the_queue_copies_the_drops_for_the_draw() {
    let mut h = Host::default();
    let mut r = storm(EE_GFX_EFFECT_KIND_RAIN, &mut h);
    let _ = call(EeGfxEffect3DOp::SetUp, &mut r, &facts(), &mut h, &mut LogRaster::default());
    drops(&mut r, 3);
    h.calls.clear();
    h.base = Some(Stop::Unseen);
    assert_eq!(call(EeGfxEffect3DOp::Queue, &mut r, &facts(), &mut h, &mut LogRaster::default()), Err(Stop::Unseen));
    assert!(h.calls.is_empty());
    h.base = None;
    assert_eq!(call(EeGfxEffect3DOp::Queue, &mut r, &facts(), &mut h, &mut LogRaster::default()), Ok(()));
    assert_eq!(h.calls, vec!["queue 4"]);
    drops(&mut r, 2);
    let mut x = LogRaster::default();
    let _ = call(EeGfxEffect3DOp::DrawPass6, &mut r, &facts(), &mut h, &mut x);
    // the frame draws the drops queued, not the ones added since
    assert_eq!(x.calls.iter().filter(|c| c.starts_with("draw")).count(), 3);
    assert_eq!(
        &x.calls[..6],
        ["alpharef 0.25", "zbuffer 2", "blend 4 5", "shading 0", "lighting Cloud", "lighting SceneFog"]
    );
    assert_eq!(x.calls[6], "transform 0 1 2");
}

#[test]
fn a_flake_fades_near_the_camera() {
    let mut h = Host::default();
    let mut r = storm(EE_GFX_EFFECT_KIND_SNOW, &mut h);
    let _ = call(EeGfxEffect3DOp::SetUp, &mut r, &facts(), &mut h, &mut LogRaster::default());
    drops(&mut r, 2);
    let _ = call(EeGfxEffect3DOp::Queue, &mut r, &facts(), &mut h, &mut LogRaster::default());
    let mut x = LogRaster::default();
    x.camera.m[0][3] = 0.5;
    x.camera.m[1][3] = 1.0;
    x.camera.m[2][3] = 2.0;
    let _ = call(EeGfxEffect3DOp::DrawPass6, &mut r, &facts(), &mut h, &mut x);
    let opacities: Vec<_> = x.calls.iter().filter(|c| c.starts_with("opacity")).cloned().collect();
    assert_eq!(opacities, vec!["opacity 0.5", "opacity 0.5"]);
}

#[test]
fn the_rain_starts_its_sound_then_steps_its_drops() {
    let mut h = Host::default();
    h.rng.set_random_seed(9);
    let mut r = storm(EE_GFX_EFFECT_KIND_RAIN, &mut h);
    let _ = call(EeGfxEffect3DOp::SetUp, &mut r, &facts(), &mut h, &mut LogRaster::default());
    h.calls.clear();
    assert_eq!(call(EeGfxEffect3DOp::Step, &mut r, &facts(), &mut h, &mut LogRaster::default()), Ok(()));
    assert!(h.calls[0].starts_with("sounds true"), "{:?}", h.calls);
    assert_eq!(own!(r, Storm).elapsed, 100.0);
    h.calls.clear();
    let _ = call(EeGfxEffect3DOp::Step, &mut r, &facts(), &mut h, &mut LogRaster::default());
    assert!(h.calls[0].starts_with("sounds false"), "{:?}", h.calls);
}

#[test]
fn a_storm_saves_and_loads_after_its_base() {
    let mut h = Host::default();
    let mut r = storm(EE_GFX_EFFECT_KIND_SNOW, &mut h);
    let mut f = WordFile::default();
    let rr = &mut *r;
    assert_eq!(
        effect3d_file(EeGfxEffect3DOp::Save, Err(Error::NotFound), rr, &mut f, SaveVersion::default(), &mut h),
        Err(Error::NotFound)
    );
    assert!(f.items.is_empty());
    assert_eq!(effect3d_file(EeGfxEffect3DOp::Save, Ok(()), rr, &mut f, SaveVersion::default(), &mut h), Ok(()));
    let mut l = Box::new(EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_SNOW));
    let lr = &mut *l;
    assert_eq!(effect3d_file(EeGfxEffect3DOp::Load, Ok(()), lr, &mut f, SaveVersion::default(), &mut h), Ok(()));
    assert_eq!((own!(lr, Storm).center_x, own!(lr, Storm).center_y), (3, 3));
    assert_eq!(own!(l, Storm).tiles().len(), 4);
}
