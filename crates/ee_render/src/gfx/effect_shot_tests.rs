//! `effect_shot.rs`'s tests: the pulse cannon ball's, tracers' and shells' virtuals over a mock host and the logging
//! rasterizer, and their Load and Save.

use super::*;
use crate::gfx::effect_file_mock::WordFile;
use crate::gfx::effect_record::{of, own, own_mut, seen};
use crate::gfx::effect_rising::effect3d;
use crate::gfx::effect_state::EeGfxEffectRecord;
use crate::gfx::effect_state::EffectBase;
use crate::gfx::effect_state::SaveVersion;
use crate::gfx::effect_state::Stop;
use crate::gfx::raster::{EeGfxModel, EeGfxTexture, LogRaster};
use ee_base::fs::Error;

#[derive(Default)]
struct Host {
    calls: Vec<String>,
    queue_stop: Option<Stop>,
}

impl Effect3DHost for Host {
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
    fn model_at(&mut self, index: u32) -> EeGfxModel {
        self.calls.push(format!("model {index}"));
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
        size: 2.0,
        duration: 50000,
        has_object: true,
        alpha_ref: 0.5,
        tick_time: 100.0,
        tick_seconds: 0.1,
        ..Default::default()
    }
}

fn run(op: EeGfxEffect3DOp, r: &mut EeGfxEffectRecord, g: &EeGfxGraphicFacts, h: &mut Host) -> (OpResult, LogRaster) {
    let mut x = LogRaster { fog: true, fog_value: 0.5, ..Default::default() };
    let result = x.drawn(op.draws(), |l| effect3d(op, r, g, h, l));
    (result, x)
}

/// A shot made from (1, 2, 3) to `end`.
fn made(kind: EffectKind, end: Ge3DPoint, h: &mut Host) -> EeGfxEffectRecord {
    let mut r = EeGfxEffectRecord::new(kind);
    let start = Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 };
    let mut create = EeGfxEffect3DOp::Create(None);
    if kind == EE_GFX_EFFECT_KIND_PULSE_CANNON_BALL {
        create = EeGfxEffect3DOp::CreateBetween { from: start, to: end };
    } else {
        own_mut!(r, Shot).path.start = start;
        own_mut!(r, Shot).path.direction = GeVector { x: end.x - start.x, y: end.y - start.y, z: end.z - start.z };
        own_mut!(r, Shot).speed = ShotFlight::launch(&own!(r, Shot).path, facts().duration).speed;
    }
    own_mut!(r, Shot).position = 9.0;
    let _ = run(create, &mut r, &facts(), h);
    r
}

#[test]
fn made_it_faces_along_its_path_at_the_duration_rate() {
    let mut h = Host::default();
    let b = made(EE_GFX_EFFECT_KIND_PULSE_CANNON_BALL, Ge3DPoint { x: 1.0, y: 12.0, z: 3.0 }, &mut h);
    let s = own!(b, Shot);
    assert_eq!(s.path.direction, GeVector { x: 0.0, y: 10.0, z: 0.0 });
    // 50000 * 0.00001 over a length of 10
    assert_eq!(s.speed, 0.5 / 10.0);
    assert_eq!((s.scale, s.glow_scale, s.position, s.location), (1.0, 0.1, 0.0, Ge3DPoint::default()));
    assert_eq!((b.base.bounding_radius, h.calls.as_slice()), (2.0, &["move".to_string()][..]));
    let t = b.base.transformation;
    assert_eq!((t.m[0][3], t.m[1][3], t.m[2][3], t.m[3]), (1.0, 2.0, 3.0, [0.0, 0.0, 0.0, 1.0]));
    // the same orientation the engine's SetOrientationYPR gives for the yaw and pitch of the direction
    let mut o = identity();
    o.set_orientation(
        ee_base::math::transform::RotationOrder::Ypr,
        um_arctan2(-0.0, 1.0),
        um_arccos(-0.0) - 1.5707964,
        0.0,
    );
    for i in 0..3 {
        assert_eq!(t.m[i][..3], o.m[i][..3]);
    }
    // a tracer keeps its scales and its colour
    let mut h = Host::default();
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_TRACERS);
    own_mut!(r, Shot).color = EeGfxColor { red: 1.0, green: 0.0, blue: 0.5 };
    own_mut!(r, Shot).path.direction = GeVector { x: 0.0, y: 0.0, z: 4.0 };
    // The admitted shot's speed survives a different visual duration.
    own_mut!(r, Shot).speed = ShotFlight::launch(&own!(r, Shot).path, 25_000).speed;
    let _ = run(EeGfxEffect3DOp::Create(None), &mut r, &facts(), &mut h);
    assert_eq!((own!(r, Shot).scale, own!(r, Shot).glow_scale, own!(r, Shot).color.blue), (0.0, 0.0, 0.5));
    assert_eq!(own!(r, Shot).speed, 0.25 / 4.0);
    assert_eq!(own!(r, Shot).path.direction.z, 4.0);
}

#[test]
fn set_up_and_queue() {
    let mut h = Host::default();
    let mut b = made(EE_GFX_EFFECT_KIND_PULSE_CANNON_BALL, Ge3DPoint { x: 1.0, y: 12.0, z: 3.0 }, &mut h);
    assert_eq!(run(EeGfxEffect3DOp::SetUp, &mut b, &facts(), &mut h).0, Err(Stop::Failed(Error::NotFound)));
    own_mut!(b, Shot).position = 0.25;
    own_mut!(b, Shot).scale = 1.25;
    own_mut!(b, Shot).glow_scale = 0.5;
    assert_eq!(run(EeGfxEffect3DOp::Queue, &mut b, &facts(), &mut h).0, Ok(()));
    let s = own!(b, Shot);
    assert_eq!((s.draw_position, s.draw_scale, s.draw_glow_scale), (0.25, 1.25, 0.5));
    assert_eq!(s.location, Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 });
    h.queue_stop = Some(Stop::Unseen);
    own_mut!(b, Shot).position = 0.75;
    assert_eq!(run(EeGfxEffect3DOp::Queue, &mut b, &facts(), &mut h).0, Err(Stop::Unseen));
    assert_eq!(own!(b, Shot).draw_position, 0.25);
    assert_eq!(h.calls[1..], ["media", "queue 4"]);
}

#[test]
fn the_ball_draws_itself_and_its_glow_additively() {
    let mut h = Host::default();
    let mut b = made(EE_GFX_EFFECT_KIND_PULSE_CANNON_BALL, Ge3DPoint { x: 1.0, y: 12.0, z: 3.0 }, &mut h);
    own_mut!(b, Shot).location = Ge3DPoint { x: 4.0, y: 5.0, z: 6.0 };
    own_mut!(b, Shot).draw_scale = 1.25;
    own_mut!(b, Shot).draw_glow_scale = 0.5;
    let (result, x) = run(EeGfxEffect3DOp::DrawPass6, &mut b, &facts(), &mut h);
    assert_eq!(result, Ok(()));
    assert_eq!(
        x.calls,
        [
            "alpharef 0.5",
            "zbuffer 2",
            "blend 1 1",
            "shading 0",
            "lighting White",
            "texture",
            "fogfactor 4 5 6 1",
            "transform 4 5 6",
            "scale 2.5",
            "ambient 0.5 0.5 0.5",
            "draw 1",
            "transform 4 5 6",
            "scale 1",
            "texture",
            "draw 1",
            "fog 1"
        ]
    );
    assert_eq!(h.calls.last().map(String::as_str), Some("model 1"));
    for op in [EeGfxEffect3DOp::DrawPass2, EeGfxEffect3DOp::DrawPass4, EeGfxEffect3DOp::DrawPass5] {
        assert_eq!(run(op, &mut b, &facts(), &mut h).1.calls.len(), 0);
    }
}

#[test]
fn a_tracer_draws_in_colour_or_textured_dimming_past_half_way() {
    let mut h = Host::default();
    let mut r = made(EE_GFX_EFFECT_KIND_TRACERS, Ge3DPoint { x: 1.0, y: 12.0, z: 3.0 }, &mut h);
    own_mut!(r, Shot).color = EeGfxColor { red: 1.0, green: 0.25, blue: 0.0 };
    own_mut!(r, Shot).draw_position = 0.75;
    let g = EeGfxGraphicFacts { flag1: true, has_object: false, ..facts() };
    let (_, x) = run(EeGfxEffect3DOp::DrawPass6, &mut r, &g, &mut h);
    assert_eq!(x.calls[0], "alpharef 0");
    assert_eq!(x.calls[5], "color 1 0.25 0");
    // (1 - 0.75) * 0.5 * 2
    assert_eq!(x.calls[8..], ["scale 2", "ambient 0.25 0.25 0.25", "draw 1", "fog 1"]);
    own_mut!(r, Shot).draw_position = 0.25;
    let (_, x) = run(EeGfxEffect3DOp::DrawPass6, &mut r, &facts(), &mut h);
    assert_eq!((x.calls[5].as_str(), x.calls[9].as_str()), ("texture", "ambient 0.5 0.5 0.5"));
    // only the shells draw in pass 5
    assert_eq!(run(EeGfxEffect3DOp::DrawPass5, &mut r, &facts(), &mut h).1.calls.len(), 0);
}

#[test]
fn a_shell_fades_over_the_second_half_in_pass_5() {
    let mut h = Host::default();
    let mut r = made(EE_GFX_EFFECT_KIND_SHELLS, Ge3DPoint { x: 1.0, y: 12.0, z: 3.0 }, &mut h);
    own_mut!(r, Shot).location = Ge3DPoint { x: 7.0, y: 8.0, z: 9.0 };
    own_mut!(r, Shot).draw_position = 0.75;
    let (_, x) = run(EeGfxEffect3DOp::DrawPass5, &mut r, &facts(), &mut h);
    assert_eq!(
        x.calls,
        [
            "alpharef 0.5",
            "zbuffer 2",
            "blend 4 5",
            "shading 0",
            "lighting Unit",
            "texture",
            "transform 7 8 9",
            "scale 2",
            "opacity 0.5",
            "draw 1"
        ]
    );
    own_mut!(r, Shot).draw_position = 0.25;
    assert_eq!(run(EeGfxEffect3DOp::DrawPass5, &mut r, &facts(), &mut h).1.calls[8], "opacity 1");
    // and in pass 6 as a tracer
    assert_eq!(run(EeGfxEffect3DOp::DrawPass6, &mut r, &facts(), &mut h).1.calls.len(), 12);
}

#[test]
fn the_ball_pulses_along_its_path_then_explodes() {
    let mut h = Host::default();
    let mut b = made(EE_GFX_EFFECT_KIND_PULSE_CANNON_BALL, Ge3DPoint { x: 1.0, y: 12.0, z: 3.0 }, &mut h);
    // 100 ms at 0.05 a ms: 5 per tick is too far; slow it down to a tenth and a half per tick
    own_mut!(b, Shot).speed = 0.0015;
    let mut seen = vec![];
    loop {
        let result = run(EeGfxEffect3DOp::Step, &mut b, &facts(), &mut h).0;
        seen.push((own!(b, Shot).scale, own!(b, Shot).glow_scale));
        if result.is_err() {
            assert_eq!(result, Err(Stop::Ended));
            break;
        }
    }
    // positions 0.15, 0.3, 0.45, ... in f32 sums: 0.6 and 1.2 land just above, 1.5 just below
    assert_eq!(
        seen,
        [
            (1.25, 0.1),
            (1.0, 0.1),
            (1.0, 0.1),
            (1.25, 0.1),
            (1.25, 0.1),
            (1.0, 0.1),
            (2.0, 2.0),
            (4.0, 1.5),
            (16.0, 0.5),
            (32.0, 0.1),
            (32.0, 0.1)
        ]
    );
    // moved along the path while on it
    assert_eq!(h.calls.iter().filter(|c| *c == "move").count(), 1 + 6);
}

#[test]
fn a_tracer_hits_at_the_end() {
    let mut h = Host::default();
    let mut r = made(EE_GFX_EFFECT_KIND_TRACERS, Ge3DPoint { x: 1.0, y: 12.0, z: 3.0 }, &mut h);
    own_mut!(r, Shot).speed = 0.005;
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut r, &facts(), &mut h).0, Ok(()));
    assert_eq!(r.base.transformation.m[1][3], 2.0 + 10.0 * 0.5);
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut r, &facts(), &mut h).0, Ok(()));
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut r, &facts(), &mut h).0, Err(Stop::Ended));
    assert_eq!(r.base.transformation.m[1][3], 12.0);
}

#[test]
fn a_scheduled_shot_uses_the_manager_deadline_even_with_a_stale_draw_record() {
    let sim_world = &mut ee_sim::World::new();
    use ee_sim::world::effect_store::tracer::ProjectileClock;
    use ee_sim::world::effect_store::{EffectAction, EffectStore, EffectTick, EffectUpdate};

    let mut h = Host::default();
    let mut r = made(EE_GFX_EFFECT_KIND_SHELLS, Ge3DPoint { x: 1.0, y: 12.0, z: 3.0 }, &mut h);
    let mut store = EffectStore::new();
    let clock = ProjectileClock::Shot(ShotFlight { position: 0.75, speed: 0.25 });
    store.admit(
        1,
        true,
        0,
        Some(clock.bind(None, None).with_impact(
            crate::gfx::effect_reads::GraphicEffectId::from_handle(0x77),
            own!(r, Shot).path,
            Ge3DPoint::default(),
            Ge3DPoint::default(),
        )),
    );
    own_mut!(r, Shot).speed = 0.0;
    for result in [Ok(()), Err(Stop::Ended)] {
        let mut update = EffectUpdate::new(EffectTick { tick_time: 1., ..Default::default() });
        assert_eq!(update.advance(&mut store), Some(EffectAction::UpdateGoals));
        let Some(EffectAction::Step(1, tick)) = update.advance(&mut store) else { panic!("shot") };
        assert_eq!(tick.linked_impact.map(|i| i.graphic.handle()), result.is_err().then_some(0x77));
        if let Some(impact) = tick.linked_impact {
            assert_eq!(impact.fixed_position(), Some(Ge3DPoint::new(1., 12., 3.)));
        }
        let g = EeGfxGraphicFacts { projectile: tick.projectile, ..facts() };
        assert_eq!(run(EeGfxEffect3DOp::Step, &mut r, &g, &mut h).0, result);
        assert_eq!(r.base.transformation.m[1][3], 12.0);
        update.finish_step(&crate::gfx::effect_obj::tests::MockUnits, result.is_err().then_some(1), sim_world);
    }
}

#[test]
fn they_save_and_load_the_path_and_the_balls_scales() {
    let mut h = Host::default();
    let mut b = made(EE_GFX_EFFECT_KIND_PULSE_CANNON_BALL, Ge3DPoint { x: 1.0, y: 12.0, z: 3.0 }, &mut h);
    own_mut!(b, Shot).position = 0.5;
    own_mut!(b, Shot).scale = 4.0;
    own_mut!(b, Shot).glow_scale = 1.5;
    let mut m = WordFile::default();
    assert_eq!(save_shot(seen!(b, Shot), &mut m), Ok(()));
    assert_eq!(m.items.len(), 2 + 6 + 2);
    let mut back = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_PULSE_CANNON_BALL);
    assert_eq!(load_shot(of!(back, Shot), &mut WordFile::new(m.items.clone())), Ok(()));
    let (s, t) = (own!(back, Shot), own!(b, Shot));
    assert_eq!((s.position, s.speed, s.path, s.scale, s.glow_scale), (t.position, t.speed, t.path, 4.0, 1.5));
    // a tracer's has no scales; a short file stops at the first error
    let mut r = made(EE_GFX_EFFECT_KIND_TRACERS, Ge3DPoint { x: 1.0, y: 12.0, z: 3.0 }, &mut h);
    own_mut!(r, Shot).scale = 4.0;
    let mut m = WordFile::default();
    assert_eq!(save_shot(seen!(r, Shot), &mut m), Ok(()));
    assert_eq!(m.items.len(), 8);
    let mut back = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_TRACERS);
    assert_eq!(load_shot(of!(back, Shot), &mut WordFile::new(m.items[..5].to_vec())), Err(Error::EndOfFile));
    assert_eq!((own!(back, Shot).path.start, own!(back, Shot).path.direction.x), (own!(r, Shot).path.start, 0.0));
    // the media is loaded first through the host, and its result ignored
    let mut f = WordFile::new(m.items.clone());
    let mut h = Host::default();
    let res = crate::gfx::effect_rising::effect3d_file(
        EeGfxEffect3DOp::Load,
        Err(Error::NotOpen),
        &mut back,
        &mut f,
        SaveVersion::default(),
        &mut h,
    );
    assert_eq!((res, h.calls.as_slice()), (Ok(()), &["media".to_string()][..]));
}
