//! `effect_orbit.rs`'s tests: the orbiting effects' virtuals over a mock host and the logging rasterizer.

use super::*;
use crate::gfx::effect_beam::EeGfxBeamUnit;
use crate::gfx::effect_file_mock::WordFile;
use crate::gfx::effect_record::{own, own_mut};
use crate::gfx::effect_rising::{effect3d, effect3d_file};
use crate::gfx::effect_state::EeGfxEffectRecord;
use crate::gfx::effect_state::EffectBase;
use crate::gfx::effect_state::EffectRandom;
use crate::gfx::effect_state::SaveVersion;
use crate::gfx::effect_state::Stop;
use crate::gfx::raster::{EeGfxTexture, LogRaster};
use ee_base::fs::Error;

#[derive(Default)]
struct Host {
    rng: std::sync::Arc<EffectRandom>,
    calls: Vec<String>,
    queue_stop: Option<Stop>,
    orbitals: Vec<EeGfxOrbital>,
    animation: EeGfxAnimation,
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
    fn follow_unit(&mut self, _r: &mut EffectBase) {
        self.calls.push("follow".into());
    }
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
    fn unit_location(&mut self) -> ee_base::math::types::GeTransformation {
        self.calls.push("location".into());
        let mut t = identity();
        t.m[0][3] = 5.0;
        t.m[1][3] = 6.0;
        t.m[2][3] = 7.0;
        t
    }
    fn animation(&mut self) -> EeGfxAnimation {
        self.animation
    }
    fn animation_sound(&mut self, frame: u32, changed: bool) {
        self.calls.push(format!("sound {frame} {changed}"));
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
        ..Default::default()
    }
}

fn run(op: EeGfxEffect3DOp, r: &mut EeGfxEffectRecord, g: &EeGfxGraphicFacts, h: &mut Host) -> (OpResult, LogRaster) {
    let mut x = LogRaster::default();
    let result = x.drawn(op.draws(), |l| effect3d(op, r, g, h, l));
    (result, x)
}

fn list(r: &EeGfxEffectRecord) -> &EeGfxOrbitals {
    own!(r, Orbit).orbit.orbitals.as_deref().unwrap()
}

#[test]
fn an_orbital_turns_at_its_speed_wrapped_to_pi() {
    let mut o = EeGfxOrbital { speed: 2.0, angle: 3.0 };
    o.update(0.5);
    assert_eq!(o.angle, 4.0 - TWO_PI);
    o.speed = -20.0;
    o.update(1.0);
    assert_eq!(o.angle, ((((4.0 - TWO_PI) - 20.0) + TWO_PI + TWO_PI) + TWO_PI) + TWO_PI);
}

fn projectile(h: &mut Host) -> EeGfxEffectRecord {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_LINEAR_PROJECTILE);
    let (from, to) = (Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 }, Ge3DPoint { x: 5.0, y: 2.0, z: 1.0 });
    let _ = run(EeGfxEffect3DOp::CreateBetween { from, to }, &mut r, &facts(), h);
    r
}

#[test]
fn the_projectile_flies_from_one_point_to_the_other() {
    let mut h = host();
    let mut r = projectile(&mut h);
    let mut expected = ee_base::random::URandom::new(1);
    assert_eq!(h.rng.random_seed(), expected.next_in_series());
    assert_eq!(own!(r, Orbit).shot.path.direction, GeVector { x: 4.0, y: 0.0, z: -2.0 });
    assert_eq!((own!(r, Orbit).shot.location, r.base.bounding_radius), (Ge3DPoint::default(), 1.5));
    assert_eq!(
        (r.base.transformation.m[0][3], r.base.transformation.m[1][3], r.base.transformation.m[2][3]),
        (1.0, 2.0, 3.0)
    );
    // about one duration: 1000 / (d +- d / 8) / 1000 per ms
    assert!(
        own!(r, Orbit).shot.speed > 1.0 / 1125.0 - 1e-9 && own!(r, Orbit).shot.speed < 1.0 / 875.0 + 1e-9,
        "{}",
        own!(r, Orbit).shot.speed
    );
    // the set-up copies the graphic's orbitals at random angles
    assert_eq!(run(EeGfxEffect3DOp::SetUp, &mut r, &facts(), &mut h).0, Err(Stop::Failed(Error::NotFound)));
    assert_eq!(own!(r, Orbit).orbit.count, 2);
    let o = list(&r);
    assert_eq!((o.list.len(), o.angles.as_slice()), (2, [0.0, 0.0].as_slice()));
    assert!(o.list.iter().all(|o| o.angle >= 0.0 && o.angle < TWO_PI && o.angle != 0.5));
    for orbital in &o.list {
        assert_eq!(orbital.angle, expected.generate() * TWO_PI);
    }
    assert_eq!(h.rng.random_seed(), expected.seed);
    // a step turns them and moves along the path
    own_mut!(r, Orbit).shot.speed = 0.002;
    let before = list(&r).list[0].angle;
    h.calls.clear();
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut r, &facts(), &mut h).0, Ok(()));
    assert_eq!(own!(r, Orbit).shot.position, 0.5);
    assert_eq!((r.base.transformation.m[0][3], r.base.transformation.m[2][3]), (3.0, 2.0));
    let mut turned = EeGfxOrbital { speed: 1.0, angle: before };
    turned.update(0.5);
    assert_eq!(list(&r).list[0].angle, turned.angle);
    // the queue keeps the position, the place and the angles
    assert_eq!(run(EeGfxEffect3DOp::Queue, &mut r, &facts(), &mut h).0, Ok(()));
    assert_eq!(
        (own!(r, Orbit).shot.draw_position, own!(r, Orbit).shot.location),
        (0.5, Ge3DPoint { x: 3.0, y: 2.0, z: 2.0 })
    );
    assert_eq!(list(&r).angles[0], turned.angle);
    assert_eq!(h.calls, ["move", "queue 3"]);
    // past the end: 7 at 1, unmoved
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut r, &facts(), &mut h).0, Ok(()));
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut r, &facts(), &mut h).0, Err(Stop::Ended));
    assert_eq!((own!(r, Orbit).shot.position, r.base.transformation.m[0][3]), (1.0, 5.0));
}

#[test]
fn the_projectile_draws_its_orbitals_and_fades_at_the_end() {
    let mut h = host();
    let mut r = projectile(&mut h);
    let _ = run(EeGfxEffect3DOp::SetUp, &mut r, &facts(), &mut h);
    own_mut!(r, Orbit).shot.location = Ge3DPoint { x: 7.0, y: 8.0, z: 9.0 };
    own_mut!(r, Orbit).shot.draw_position = 0.5;
    let (result, x) = run(EeGfxEffect3DOp::DrawPass5, &mut r, &facts(), &mut h);
    assert_eq!(result, Ok(()));
    assert_eq!(
        x.calls,
        [
            "alpharef 0.5",
            "zbuffer 2",
            "blend 4 5",
            "lighting Prelit",
            "transform 7 8 9",
            "shading 0",
            "scale 1.5",
            "pre 1",
            "pre 1",
            "own texture",
            "draw 1"
        ]
    );
    own_mut!(r, Orbit).shot.draw_position = 0.9;
    let (_, x) = run(EeGfxEffect3DOp::DrawPass5, &mut r, &facts(), &mut h);
    assert_eq!(x.calls[10..], [format!("opacity {}", (1.0f32 - 0.9) * 5.0), "draw 1".into()]);
    for op in [EeGfxEffect3DOp::DrawPass2, EeGfxEffect3DOp::DrawPass4, EeGfxEffect3DOp::DrawPass6] {
        let (result, x) = run(op, &mut r, &facts(), &mut h);
        assert_eq!((result, x.calls.len()), (Ok(()), 0));
    }
}

#[test]
fn the_projectile_saves_and_loads_its_way_and_turns_new_orbitals() {
    let mut h = host();
    let mut r = projectile(&mut h);
    own_mut!(r, Orbit).shot.position = 0.25;
    let mut m = WordFile::default();
    assert_eq!(
        effect3d_file(EeGfxEffect3DOp::Save, Err(Error::AlreadyOpen), &mut r, &mut m, SaveVersion::default(), &mut h),
        Ok(())
    );
    assert_eq!(m.items.len(), 8);
    let mut back = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_LINEAR_PROJECTILE);
    h.calls.clear();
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
    let mut expected = ee_base::random::URandom::new(1);
    expected.generate(); // projectile speed
    for orbital in &list(&back).list {
        assert_eq!(orbital.angle, expected.generate() * TWO_PI);
    }
    assert_eq!(h.rng.random_seed(), expected.seed);
    assert_eq!(h.calls, ["media"]);
    assert_eq!(
        (own!(back, Orbit).shot.position, own!(back, Orbit).shot.speed, own!(back, Orbit).shot.path),
        (0.25, own!(r, Orbit).shot.speed, own!(r, Orbit).shot.path)
    );
    assert_eq!((own!(back, Orbit).orbit.count, list(&back).list.len()), (2, 2));
    // a short file: the first error
    let mut short = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_LINEAR_PROJECTILE);
    assert_eq!(
        effect3d_file(
            EeGfxEffect3DOp::Load,
            Ok(()),
            &mut short,
            &mut WordFile::new(m.items[..3].to_vec()),
            SaveVersion::default(),
            &mut h
        ),
        Err(Error::EndOfFile)
    );
    // the record frees its orbitals
    drop((back, short));
}

fn sick_host() -> Host {
    Host { animation: EeGfxAnimation { start: 2, frame_time: 100, frame_count: 4 }, ..host() }
}

#[test]
fn the_disease_plays_its_animation_on_its_unit_until_its_time_is_up() {
    let mut h = sick_host();
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_DISEASE);
    assert_eq!(run(EeGfxEffect3DOp::Create(None), &mut r, &facts(), &mut h).0, Ok(()));
    assert_eq!(run(EeGfxEffect3DOp::SetUp, &mut r, &facts(), &mut h).0, Err(Stop::Failed(Error::NotFound)));
    // the orbitals keep the graphic's angles (no draw)
    assert_eq!(
        (own!(r, Orbit).orbit.frame, own!(r, Orbit).orbit.time, own!(r, Orbit).aged.age, r.base.bounding_radius),
        (2, 0.0, 0.0, 1.5)
    );
    assert_eq!(list(&r).list[1].angle, 0.5);
    assert_eq!(h.calls, ["media", "location", "move"]);
    assert_eq!(r.base.transformation.m[0][3], 5.0);
    h.calls.clear();
    // 250 ms of 1000: 2.5 frames of 100 ms round to 2 (half to even), 50 ms left, frame (2 + 2) % 4
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut r, &facts(), &mut h).0, Ok(()));
    assert_eq!((own!(r, Orbit).aged.age, own!(r, Orbit).orbit.time, own!(r, Orbit).orbit.frame), (0.25, 50.0, 0));
    assert_eq!(h.calls, ["location", "move", "sound 0 true"]);
    let mut turned = EeGfxOrbital { speed: 1.0, angle: 0.5 };
    turned.update(0.5);
    assert_eq!(list(&r).list[0].angle, turned.angle);
    // under a frame: the same frame, no change
    h.calls.clear();
    let short = EeGfxGraphicFacts { tick_time: 25.0, ..facts() };
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut r, &short, &mut h).0, Ok(()));
    assert_eq!((own!(r, Orbit).orbit.time, own!(r, Orbit).orbit.frame), (75.0, 0));
    assert_eq!(h.calls.last().unwrap(), "sound 0 false");
    turned.update(0.5);
    // the queue keeps the frame, age, place and angles
    h.calls.clear();
    assert_eq!(run(EeGfxEffect3DOp::Queue, &mut r, &facts(), &mut h).0, Ok(()));
    assert_eq!(
        (own!(r, Orbit).orbit.draw_frame, own!(r, Orbit).aged.draw_age, own!(r, Orbit).aged.location.y),
        (0, own!(r, Orbit).aged.age, 6.0)
    );
    assert_eq!(list(&r).angles[0], turned.angle);
    assert_eq!(h.calls, ["queue 3"]);
    // a dead unit or the end of its time: 7, untouched
    h.calls.clear();
    let dead = EeGfxGraphicFacts { unit_hit_points: 0, ..facts() };
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut r, &dead, &mut h).0, Err(Stop::Ended));
    assert!(h.calls.is_empty());
    own_mut!(r, Orbit).aged.age = 0.9;
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut r, &facts(), &mut h).0, Err(Stop::Ended));
    assert_eq!((own!(r, Orbit).aged.age, h.calls.len()), (0.9 + 0.25, 0));
}

#[test]
fn the_virus_follows_its_unit_and_scrolls_its_texture() {
    let mut h = sick_host();
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_VIRUS);
    let _ = run(EeGfxEffect3DOp::SetUp, &mut r, &facts(), &mut h);
    assert_eq!(h.calls, ["media", "follow"]);
    h.calls.clear();
    let g = EeGfxGraphicFacts { param1: 0.005, ..facts() };
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut r, &g, &mut h).0, Ok(()));
    assert_eq!(own!(r, Orbit).orbit.scroll, 0.005f32 * 250.0 - 1.0);
    assert_eq!(h.calls, ["follow", "sound 0 true"]);
    let back = EeGfxGraphicFacts { param1: -0.005, ..facts() };
    let _ = run(EeGfxEffect3DOp::Step, &mut r, &back, &mut h);
    assert_eq!(own!(r, Orbit).orbit.scroll, (0.005f32 * 250.0 - 1.0) + -0.005 * 250.0 + 1.0);
    let _ = run(EeGfxEffect3DOp::Queue, &mut r, &facts(), &mut h);
    assert_eq!(own!(r, Orbit).orbit.draw_scroll, own!(r, Orbit).orbit.scroll);
}

#[test]
fn the_disease_and_the_virus_draw_their_frame_and_orbitals_fading_at_the_end() {
    for kind in [EE_GFX_EFFECT_KIND_DISEASE, EE_GFX_EFFECT_KIND_VIRUS] {
        let mut h = sick_host();
        let mut r = EeGfxEffectRecord::new(kind);
        let _ = run(EeGfxEffect3DOp::SetUp, &mut r, &facts(), &mut h);
        own_mut!(r, Orbit).aged.location = Ge3DPoint { x: 7.0, y: 8.0, z: 9.0 };
        own_mut!(r, Orbit).orbit.draw_frame = 3;
        own_mut!(r, Orbit).orbit.draw_scroll = 0.25;
        own_mut!(r, Orbit).aged.draw_age = 0.95;
        let (result, x) = run(EeGfxEffect3DOp::DrawPass5, &mut r, &facts(), &mut h);
        assert_eq!(result, Ok(()));
        let fade = format!("opacity {}", (1.0f32 - 0.95) * 10.0);
        let mut want = vec!["alpharef 0.5", "zbuffer 3", "blend 4 5", "shading 0", "lighting Unit", "transform 7 8 9"];
        want.extend(["frame 3", "scale 1.5", "scroll u 0.25", "pre 1", "pre 1", "own texture"]);
        want.extend([fade.as_str(), "draw 1"]);
        if kind == EE_GFX_EFFECT_KIND_DISEASE {
            want.retain(|c| !c.contains(" u"));
        }
        assert_eq!(x.calls, want);
        for op in [EeGfxEffect3DOp::DrawPass2, EeGfxEffect3DOp::DrawPass4, EeGfxEffect3DOp::DrawPass6] {
            let (result, x) = run(op, &mut r, &facts(), &mut h);
            assert_eq!((result, x.calls.len()), (Ok(()), 0));
        }
    }
}

#[test]
fn the_disease_and_the_virus_save_and_load_time_frame_age_and_scroll() {
    for (kind, words) in [(EE_GFX_EFFECT_KIND_DISEASE, 3), (EE_GFX_EFFECT_KIND_VIRUS, 4)] {
        let mut h = sick_host();
        let mut r = EeGfxEffectRecord::new(kind);
        own_mut!(r, Orbit).orbit.time = 12.5;
        own_mut!(r, Orbit).orbit.frame = 3;
        own_mut!(r, Orbit).aged.age = 0.5;
        own_mut!(r, Orbit).orbit.scroll = 0.75;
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
        assert_eq!(m.items.len(), words);
        let mut back = EeGfxEffectRecord::new(kind);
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
        assert_eq!(
            (own!(back, Orbit).orbit.time, own!(back, Orbit).orbit.frame, own!(back, Orbit).aged.age),
            (12.5, 3, 0.5)
        );
        assert_eq!(own!(back, Orbit).orbit.scroll, if words == 4 { 0.75 } else { 0.0 });
        assert_eq!((own!(back, Orbit).orbit.count, list(&back).list[0].angle), (2, 0.5));
        let mut short = EeGfxEffectRecord::new(kind);
        assert_eq!(
            effect3d_file(
                EeGfxEffect3DOp::Load,
                Ok(()),
                &mut short,
                &mut WordFile::new(m.items[..2].to_vec()),
                SaveVersion::default(),
                &mut h
            ),
            Err(Error::EndOfFile)
        );
    }
}

#[test]
fn the_update_wraps_the_angle() {
    let angle = advance_orbital(3.0, 1.0, 0.5);
    assert!((angle - (3.5 - 6.2831855)).abs() < 1e-6);
}
