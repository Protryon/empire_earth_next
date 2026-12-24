//! `effect_particles.rs`'s virtuals: a particle, an emitter and a marching line over a mock host and the logging
//! rasterizer.

use super::*;
use crate::gfx::effect_common::EeGfxParticleGround;
use crate::gfx::effect_draw::{drawn_effect, EffectQueue, TestPictures};
use crate::gfx::effect_file_mock::WordFile;
use crate::gfx::effect_host::ParticleHost;
use crate::gfx::effect_record::{own, own_mut, EffectState};
use crate::gfx::effect_state::{
    EeGfxEffectRecord, EeGfxParticleTick, EffectBase, EffectRandom, Stop, EE_GFX_EFFECT_KIND_PARTICLE_3D,
};
use crate::gfx::raster::{EeGfxModel, EeGfxTexture, LogRaster};
use ee_base::fs::Error;
use ee_sim::world::effect_store::emitter::EmitterUnit as EeGfxEmitterUnit;

#[derive(Default)]
struct Host {
    random: std::sync::Arc<EffectRandom>,
    calls: Vec<String>,
    base: Option<Stop>,
    unit: EeGfxEmitterUnit,
    ids: [Option<u32>; 2],
}

impl EffectHost for Host {
    fn base_queue(&mut self, _r: &mut EffectBase) -> OpResult {
        self.base.map_or(Ok(()), Err)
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

impl ParticleHost for Host {
    fn particle_tick(&mut self, p: Ge3DPoint) -> EeGfxParticleTick {
        EeGfxParticleTick { now: 500.0, position: p, duration: 1000, ..Default::default() }
    }
    fn particle_ground(&mut self) -> EeGfxParticleGround<'_> {
        EeGfxParticleGround::Flat
    }
}

impl RandomHost for Host {
    fn effect_random(&self) -> std::sync::Arc<EffectRandom> {
        self.random.clone()
    }
}

impl EmitterHost for Host {
    fn line(&mut self, _s: Ge3DPoint, _d: Ge3DPoint) -> OpResult {
        self.calls.push("line".into());
        Ok(())
    }
}

impl ParticleEmitterHost for Host {
    fn emitter_place(&mut self, _r: &mut EffectBase) {
        self.calls.push("place".into());
    }
    fn emitter_unit(&mut self, _tag_point: u32) -> EeGfxEmitterUnit {
        self.unit
    }
    fn emitter_sound(&mut self, p: &Ge3DPoint, first: bool) {
        self.calls.push(format!("sound {} {first}", p.x));
    }
}

impl MarchingLineHost for Host {
    fn effect_queue(&mut self, _r: &mut EffectBase) -> OpResult {
        self.base.map_or(Ok(()), Err)
    }
    fn march_media(&mut self) {
        self.calls.push("march media".into());
    }
    fn march_ends(&mut self, from: &Ge3DPoint, to: &Ge3DPoint) -> [Ge3DPoint; 2] {
        [*from, *to]
    }
    fn march_set_unit(&mut self, end: LineEnd, id: u32) {
        self.calls.push(format!("unit {} {id}", end as u32));
    }
    fn march_unit_id(&mut self, end: LineEnd) -> Option<u32> {
        self.ids[end as usize]
    }
}

fn call(op: EeGfxEffect3DOp, r: &mut EeGfxEffectRecord, g: &EeGfxGraphicFacts, h: &mut Host) -> OpResult {
    effect(op, r, g, h)
}

/// The graphic object's model and texture.
fn pictures() -> TestPictures {
    TestPictures { model: EeGfxModel::test_loaded(5), texture: EeGfxTexture::for_test(6), ..Default::default() }
}

/// One operation of the effect's family.
fn effect(op: EeGfxEffect3DOp, r: &mut EeGfxEffectRecord, g: &EeGfxGraphicFacts, h: &mut Host) -> OpResult {
    let EeGfxEffectRecord { base, own } = r;
    match own {
        EffectState::Particle3d(own) => particle(op, &mut EffectOf { base, own }, g, h),
        EffectState::Emitter(own) => emitter(op, &mut EffectOf { base, own }, g, h),
        EffectState::March(own) => march(op, &mut EffectOf { base, own }, g, h),
        other => panic!("another family: {other:?}"),
    }
}

/// Its `Load` or `Save`.
fn file(
    load: bool,
    before: Result<()>,
    r: &mut EeGfxEffectRecord,
    f: &mut WordFile,
    version: SaveVersion,
    h: &mut Host,
) -> Result<()> {
    let EeGfxEffectRecord { base, own } = r;
    match own {
        EffectState::Particle3d(own) => particle_file(load, &mut EffectOf { base, own }, f, version, h),
        EffectState::Emitter(own) => emitter_file(load, &mut EffectOf { base, own }, f),
        EffectState::March(own) => march_file(load, before, &mut EffectOf { base, own }, f, h),
        other => panic!("another family: {other:?}"),
    }
}

#[test]
fn a_particle_starts_at_its_point_with_the_clock_and_duration() {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_PARTICLE_3D);
    let at = Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 };
    let mut h = Host::default();
    let g = EeGfxGraphicFacts { duration: 900, ..Default::default() };
    let _ = call(EeGfxEffect3DOp::CreateAt(at), &mut r, &g, &mut h);
    assert_eq!(own!(r, Particle3d).particle.draw_position, at);
    assert_eq!((own!(r, Particle3d).particle.last_time, own!(r, Particle3d).particle.duration), (500.0, 900.0));
    assert_eq!(r.base.transformation.m[2][3], 3.0);
    assert_eq!(h.calls, vec!["move"]);
}

#[test]
fn a_particle_sets_up_its_radius_and_media() {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_PARTICLE_3D);
    let mut h = Host::default();
    let g = EeGfxGraphicFacts { size: 2.5, int_param1: 1, param2: 0.5, ..Default::default() };
    assert_eq!(call(EeGfxEffect3DOp::SetUp, &mut r, &g, &mut h), Ok(()));
    assert_eq!(r.base.bounding_radius, 2.5);
    assert_eq!((own!(r, Particle3d).particle.yaw, own!(r, Particle3d).particle.pitch), (0.0, 0.0));
    assert_eq!(h.calls, vec!["media"]);
}

#[test]
fn a_particle_draws_fading_or_additive_and_restores_the_model() {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_PARTICLE_3D);
    own_mut!(r, Particle3d).particle.draw_age = 0.5;
    own_mut!(r, Particle3d).particle.brightness = 0.8;
    let g = EeGfxGraphicFacts {
        size: 3.0,
        start_size: 1.0,
        param1: 0.5,
        has_object: true,
        alpha_ref: 0.1,
        ..Default::default()
    };
    let mut x = LogRaster { fog: true, fog_value: 0.5, ..Default::default() };
    drawn_effect(&mut x, &r, &g, &pictures());
    assert!(x.calls.contains(&"opacity 0.25".to_string()), "{:?}", x.calls);
    assert!(x.calls.contains(&"scale 2".to_string()), "{:?}", x.calls);
    assert_eq!(x.calls.last().unwrap(), "draw 1");
    let g = EeGfxGraphicFacts { flag1: true, ..g };
    let mut x = LogRaster { fog: true, fog_value: 0.5, ..Default::default() };
    drawn_effect(&mut x, &r, &g, &pictures());
    assert!(x.calls.contains(&"blend 1 1".to_string()), "{:?}", x.calls);
    assert!(x.calls.contains(&"ambient 0.2 0.2 0.2".to_string()), "{:?}", x.calls);
}

#[test]
fn a_particle_loads_its_position_and_duration_after_its_state() {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_PARTICLE_3D);
    own_mut!(r, Particle3d).particle.age = 12.0;
    r.base.transformation.m[0][3] = 4.0;
    let mut h = Host::default();
    let mut f = WordFile::default();
    assert_eq!(file(false, Err(Error::NotFound), &mut r, &mut f, SaveVersion::new(1, 0), &mut h), Ok(()));
    let mut l = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_PARTICLE_3D);
    l.base.transformation.m[0][3] = 4.0;
    assert_eq!(file(true, Err(Error::NotFound), &mut l, &mut f, SaveVersion::new(1, 0), &mut h), Ok(()));
    assert_eq!(
        (
            own!(l, Particle3d).particle.age,
            own!(l, Particle3d).particle.draw_position.x,
            own!(l, Particle3d).particle.duration
        ),
        (12.0, 4.0, 1000.0)
    );
    assert_eq!(h.calls, vec!["media"]);
}

#[test]
fn an_emitter_draws_nothing_and_moves_itself_without_a_unit() {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_EMITTER);
    let at = Ge3DPoint { x: 1.0, y: 1.0, z: 1.0 };
    let mut h = Host::default();
    let g = EeGfxGraphicFacts { duration: 1000, tick_seconds: 0.25, param8: 0.0, int_param3: 2, ..Default::default() };
    let _ = call(EeGfxEffect3DOp::CreateAt(at), &mut r, &g, &mut h);
    assert_eq!(call(EeGfxEffect3DOp::Queue, &mut r, &g, &mut h), Err(Stop::Unseen));
    h.calls.clear();
    assert_eq!(call(EeGfxEffect3DOp::Step, &mut r, &g, &mut h), Ok(()));
    assert_eq!(h.calls, vec!["move", "sound 1 true", "line", "line"]);
    assert!(own!(r, Emitter).stepped);
    h.calls.clear();
    for _ in 0..4 {
        let _ = call(EeGfxEffect3DOp::Step, &mut r, &g, &mut h);
    }
    assert_eq!(call(EeGfxEffect3DOp::Step, &mut r, &g, &mut h), Err(Stop::Ended));
    assert!(h.calls.contains(&"sound 1 false".to_string()));
}

#[test]
fn an_emitter_ends_with_its_dead_unit() {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_EMITTER);
    let mut h = Host {
        unit: EeGfxEmitterUnit { has_unit: true, complex: true, dead: true, ..Default::default() },
        ..Default::default()
    };
    let g = EeGfxGraphicFacts { duration: 1000, flag1: true, flag2: true, ..Default::default() };
    let _ = call(EeGfxEffect3DOp::Create(None), &mut r, &g, &mut h);
    assert_eq!(h.calls, vec!["place"]);
    assert_eq!(call(EeGfxEffect3DOp::Step, &mut r, &g, &mut h), Err(Stop::Ended));
}

#[test]
fn a_marching_line_draws_a_fading_screen_line_and_ages() {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_MARCHING_LINE);
    own_mut!(r, March).from = Ge3DPoint { x: 1.0, y: 0.0, z: 0.0 };
    own_mut!(r, March).to = Ge3DPoint { x: 2.0, y: 0.0, z: 0.0 };
    let mut h = Host::default();
    let g = EeGfxGraphicFacts { duration: 300, tick_time: 100.0, ..Default::default() };
    let mut x = LogRaster::default();
    assert_eq!(call(EeGfxEffect3DOp::Queue, &mut r, &g, &mut h), Ok(()));
    assert_eq!(own!(r, March).draw_to.x, 2.0);
    drawn_effect(&mut x, &r, &g, &pictures());
    assert!(x.calls.iter().any(|c| c.starts_with("line ")), "{:?}", x.calls);
    assert_eq!(call(EeGfxEffect3DOp::Step, &mut r, &g, &mut h), Ok(()));
    assert_eq!(call(EeGfxEffect3DOp::Step, &mut r, &g, &mut h), Ok(()));
    assert_eq!(call(EeGfxEffect3DOp::Step, &mut r, &g, &mut h), Err(Stop::Ended));
}

#[test]
fn a_marching_line_saves_its_units_ids() {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_MARCHING_LINE);
    own_mut!(r, March).time = 5.0;
    let mut h = Host { ids: [None, Some(9)], ..Default::default() };
    let mut f = WordFile::default();
    assert_eq!(file(false, Ok(()), &mut r, &mut f, SaveVersion::new(1, 0), &mut h), Ok(()));
    assert_eq!(f.items, vec![5.0f32.to_bits(), 0, 0, 1, 9]);
    let mut l = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_MARCHING_LINE);
    assert_eq!(file(true, Ok(()), &mut l, &mut f, SaveVersion::new(1, 0), &mut h), Ok(()));
    assert_eq!(own!(l, March).time, 5.0);
    assert_eq!(h.calls, vec!["unit 1 9"]);
    assert_eq!(file(true, Err(Error::NotFound), &mut l, &mut f, SaveVersion::new(1, 0), &mut h), Err(Error::NotFound));
}
