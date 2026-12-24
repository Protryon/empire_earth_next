//! `effect_hurricane.rs`'s tests: the hurricane's virtuals over a mock host and the logging rasterizer.

use super::*;
use crate::gfx::effect_beam::EeGfxBeamUnit;
use crate::gfx::effect_file_mock::WordFile;
use crate::gfx::effect_orbit::{EeGfxAnimation, EeGfxOrbital, EeGfxOrbitals};
use crate::gfx::effect_record::{own, own_mut};
use crate::gfx::effect_rising::{effect3d, effect3d_file};
use crate::gfx::effect_state::EeGfxEffectRecord;
use crate::gfx::effect_state::EffectBase;
use crate::gfx::effect_state::SaveVersion;
use crate::gfx::effect_state::Stop;
use crate::gfx::raster::{EeGfxModel, EeGfxTexture, LogRaster};
use ee_base::fs::Error;
use ee_base::math::types::{Ge3DPoint, GeTransformation, GeVector};

#[derive(Default)]
struct Host {
    rng: std::sync::Arc<EffectRandom>,
    calls: Vec<String>,
    queue_stop: Option<Stop>,
    orbitals: Vec<EeGfxOrbital>,
    spawns: u32,
    spawn_stop: Option<Stop>,
}

impl Effect3DHost for Host {
    fn effect_random(&self) -> std::sync::Arc<EffectRandom> {
        self.rng.clone()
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
    fn beam_unit(&mut self) -> EeGfxBeamUnit {
        EeGfxBeamUnit::default()
    }
    fn beam_hidden(&mut self) -> bool {
        false
    }
    fn place_linked(&mut self, _point: &Ge3DPoint) {}
    fn orbital_count(&mut self) -> u32 {
        self.orbitals.len() as u32
    }
    fn orbital(&mut self, index: u32) -> EeGfxOrbital {
        self.orbitals[index as usize]
    }
    fn unit_location(&mut self) -> GeTransformation {
        self.calls.push("location".into());
        let mut t = identity();
        t.m[0][3] = 5.0;
        t.m[1][3] = 6.0;
        t.m[2][3] = 7.0;
        t
    }
    fn animation(&mut self) -> EeGfxAnimation {
        EeGfxAnimation { start: 2, frame_time: 100, frame_count: 4 }
    }
    fn animation_sound(&mut self, frame: u32, changed: bool) {
        self.calls.push(format!("sound {frame} {changed}"));
    }
    fn spawn_count(&mut self) -> u32 {
        self.spawns
    }
    fn spawn_at(&mut self, index: u32, frame: u32) -> Ge3DPoint {
        self.calls.push(format!("tag {index} {frame}"));
        Ge3DPoint { x: index as f32, y: frame as f32, z: 1.0 }
    }
    fn spawn(&mut self, point: &Ge3DPoint) -> OpResult {
        self.calls.push(format!("spawn {} {} {}", point.x, point.y, point.z));
        self.spawn_stop.map_or(Ok(()), Err)
    }
    fn orbital_model(&mut self, _: u32) -> EeGfxModel {
        EeGfxModel::NULL
    }
}

fn host() -> Host {
    let o = |speed| EeGfxOrbital { speed, angle: 0.5 };
    Host { orbitals: vec![o(1.0), o(-2.0)], ..Default::default() }
}

fn facts() -> EeGfxGraphicFacts {
    EeGfxGraphicFacts {
        size: 1.5,
        duration: 1000,
        tick_seconds: 0.5,
        tick_time: 250.0,
        has_unit: true,
        unit_hit_points: 10,
        has_object: true,
        alpha_ref: 0.5,
        int_param1: 400,
        int_param2: 100,
        ..Default::default()
    }
}

fn run(op: EeGfxEffect3DOp, r: &mut EeGfxEffectRecord, g: &EeGfxGraphicFacts, h: &mut Host) -> (OpResult, LogRaster) {
    let mut x = LogRaster::default();
    let result = x.drawn(op.draws(), |l| effect3d(op, r, g, h, l));
    (result, x)
}

fn list(r: &EeGfxEffectRecord) -> &EeGfxOrbitals {
    own!(r, Hurricane).orbit.orbitals.as_deref().unwrap()
}

fn made(h: &mut Host) -> EeGfxEffectRecord {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_HURRICANE);
    assert_eq!(run(EeGfxEffect3DOp::Create(None), &mut r, &facts(), h).0, Ok(()));
    assert_eq!(run(EeGfxEffect3DOp::SetUp, &mut r, &facts(), h).0, Err(Stop::Failed(Error::NotFound)));
    r
}

#[test]
fn the_hurricane_sets_up_on_its_unit_at_a_tenth_of_its_size() {
    let mut h = host();
    let r = made(&mut h);
    let o = &own!(r, Hurricane).orbit;
    assert_eq!((o.frame, o.time, o.spawn_time, o.draw_frame, o.scale), (2, 0.0, 0.0, 0, 0.1));
    assert_eq!((o.count, list(&r).list[1].angle, r.base.bounding_radius), (2, 0.5, 1.5));
    assert_eq!(h.calls, ["media", "location", "move"]);
    assert_eq!(r.base.transformation.m[1][3], 6.0);
}

#[test]
fn the_hurricane_grows_spawns_and_plays_its_animation() {
    let mut h = Host { spawns: 3, spawn_stop: Some(Stop::Unseen), ..host() };
    let mut r = made(&mut h);
    h.calls.clear();
    // the spawn timer is due at once: one tag point (one draw), the linked effect's result, a new timer (one draw)
    let g = EeGfxGraphicFacts { has_linked1: true, ..facts() };
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut r, &g, &mut h).0, Err(Stop::Unseen));
    let mut expected = ee_base::random::URandom::new(1);
    expected.generate(); // tag
    let timer = (0.5 - expected.generate()) * 100.0 + 400.0;
    assert_eq!(own!(r, Hurricane).orbit.spawn_time, timer);
    assert_eq!(h.rng.random_seed(), expected.seed);
    assert_eq!(own!(r, Hurricane).age, 0.25);
    assert_eq!(own!(r, Hurricane).orbit.scale, 0.1f32 + 250.0 / 2000.0);
    assert!(
        own!(r, Hurricane).orbit.spawn_time >= 350.0 && own!(r, Hurricane).orbit.spawn_time <= 450.0,
        "{}",
        own!(r, Hurricane).orbit.spawn_time
    );
    // 2.5 frames of 100 ms round to 2, frame (2 + 2) % 4; the spawn read the old frame
    assert_eq!((own!(r, Hurricane).orbit.time, own!(r, Hurricane).orbit.frame), (50.0, 0));
    assert_eq!(h.calls.len(), 5);
    assert_eq!(h.calls[..2], ["location", "move"]);
    assert!(h.calls[2].starts_with("tag ") && h.calls[2].ends_with(" 2"), "{}", h.calls[2]);
    assert!(h.calls[3].starts_with("spawn "));
    assert_eq!(h.calls[4], "sound 0 true");
    // not due: no spawn, the timer runs down; without a linked effect nothing is placed
    h.calls.clear();
    let timer = own!(r, Hurricane).orbit.spawn_time;
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut r, &facts(), &mut h).0, Ok(()));
    assert_eq!(own!(r, Hurricane).orbit.spawn_time, timer - 250.0);
    assert!(!h.calls.iter().any(|c| c.starts_with("spawn")));
    // past 30% of its time: full size
    let _ = run(EeGfxEffect3DOp::Step, &mut r, &facts(), &mut h);
    assert_eq!(own!(r, Hurricane).orbit.scale, 1.0);
    // a graphic without tag points of kind 6: the origin, no draw
    let mut none = Host { spawns: 0, ..host() };
    let mut q = made(&mut none);
    none.calls.clear();
    let _ = run(EeGfxEffect3DOp::Step, &mut q, &g, &mut none);
    assert_eq!(none.calls[2], "spawn 0 0 0");
    // the timer's one draw
    let mut timer_only = ee_base::random::URandom::new(1);
    assert_eq!(none.rng.random_seed(), timer_only.next_in_series());
    assert_eq!(h.rng.random_seed(), expected.seed);
}

#[test]
fn the_hurricane_shrinks_after_its_unit_dies() {
    let mut h = host();
    let mut r = made(&mut h);
    own_mut!(r, Hurricane).orbit.scale = 0.2;
    h.calls.clear();
    let dead = EeGfxGraphicFacts { unit_hit_points: 0, ..facts() };
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut r, &dead, &mut h).0, Ok(()));
    assert_eq!(own!(r, Hurricane).orbit.scale, 0.1);
    assert!(h.calls.is_empty());
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut r, &dead, &mut h).0, Err(Stop::Ended));
    // under the limit by less than a step: down to a tenth
    own_mut!(r, Hurricane).orbit.scale = 0.15;
    let _ = run(EeGfxEffect3DOp::Step, &mut r, &dead, &mut h);
    assert_eq!(own!(r, Hurricane).orbit.scale, 0.1);
}

#[test]
fn the_hurricane_queues_in_four_and_draws_with_clockwise_culling() {
    let mut h = host();
    let mut r = made(&mut h);
    own_mut!(r, Hurricane).orbit.scale = 0.5;
    own_mut!(r, Hurricane).orbit.frame = 3;
    h.calls.clear();
    assert_eq!(run(EeGfxEffect3DOp::Queue, &mut r, &facts(), &mut h).0, Ok(()));
    assert_eq!(h.calls, ["queue 4"]);
    assert_eq!((own!(r, Hurricane).orbit.draw_frame, own!(r, Hurricane).orbit.draw_scale), (3, 0.5));
    assert_eq!(own!(r, Hurricane).location, Ge3DPoint { x: 5.0, y: 6.0, z: 7.0 });
    assert_eq!(list(&r).angles, [0.5, 0.5]);
    let (result, x) = run(EeGfxEffect3DOp::DrawPass6, &mut r, &facts(), &mut h);
    assert_eq!(result, Ok(()));
    assert_eq!(
        x.calls,
        [
            "alpharef 0.5",
            "culling 1",
            "zbuffer 3",
            "blend 4 5",
            "shading 0",
            "lighting Unit",
            "transform 5 6 7",
            "frame 3",
            "scale 0.75",
            "pre 0.877545",
            "pre 0.877545",
            "own texture",
            "draw 1",
            "culling 0"
        ]
    );
    // a failed base queue: nothing kept or queued
    h.calls.clear();
    h.queue_stop = Some(Stop::Unseen);
    own_mut!(r, Hurricane).orbit.frame = 1;
    assert_eq!(run(EeGfxEffect3DOp::Queue, &mut r, &facts(), &mut h).0, Err(Stop::Unseen));
    assert_eq!((h.calls.len(), own!(r, Hurricane).orbit.draw_frame), (0, 3));
    for op in [EeGfxEffect3DOp::DrawPass2, EeGfxEffect3DOp::DrawPass4, EeGfxEffect3DOp::DrawPass5] {
        let (result, x) = run(op, &mut r, &facts(), &mut h);
        assert_eq!((result, x.calls.len()), (Ok(()), 0));
    }
}

#[test]
fn the_hurricane_saves_and_loads_time_frame_timer_age_and_scale() {
    let mut h = host();
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_HURRICANE);
    own_mut!(r, Hurricane).orbit.time = 12.5;
    own_mut!(r, Hurricane).orbit.frame = 3;
    own_mut!(r, Hurricane).orbit.spawn_time = 40.0;
    own_mut!(r, Hurricane).age = 0.5;
    own_mut!(r, Hurricane).orbit.scale = 0.75;
    let mut m = WordFile::default();
    assert_eq!(
        effect3d_file(EeGfxEffect3DOp::Save, Err(Error::AlreadyOpen), &mut r, &mut m, SaveVersion::default(), &mut h),
        Ok(())
    );
    assert_eq!(m.items.len(), 5);
    let mut back = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_HURRICANE);
    assert_eq!(
        effect3d_file(
            EeGfxEffect3DOp::Load,
            Err(Error::AlreadyOpen),
            &mut back,
            &mut WordFile::new(m.items.clone()),
            SaveVersion::default(),
            &mut h
        ),
        Ok(())
    );
    assert_eq!(h.calls, ["media"]);
    let o = &own!(back, Hurricane).orbit;
    assert_eq!((o.time, o.frame, o.spawn_time, own!(back, Hurricane).age, o.scale), (12.5, 3, 40.0, 0.5, 0.75));
    assert_eq!((o.count, list(&back).list[0].angle), (2, 0.5));
    let mut short = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_HURRICANE);
    assert_eq!(
        effect3d_file(
            EeGfxEffect3DOp::Load,
            Ok(()),
            &mut short,
            &mut WordFile::new(m.items[..4].to_vec()),
            SaveVersion::default(),
            &mut h
        ),
        Err(Error::EndOfFile)
    );
    assert_eq!(own!(short, Hurricane).orbit.time, 12.5);
}
