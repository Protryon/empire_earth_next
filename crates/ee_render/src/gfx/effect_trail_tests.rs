//! `effect_trail.rs`'s virtuals over a mock host and the logging rasterizer.

use super::*;
use crate::gfx::effect_draw::{drawn_effect, EffectQueue, TestPictures};
use crate::gfx::effect_file_mock::WordFile;
use crate::gfx::effect_host::{FramesHost, RandomHost, WindHost};
use crate::gfx::effect_record::{of, own};
use crate::gfx::effect_state::{identity, EeGfxEffectRecord, EffectBase, EffectRandom, Stop};
use crate::gfx::effect_vent::EeGfxFrames;
use crate::gfx::raster::LogRaster;

#[derive(Default)]
struct Host {
    random: std::sync::Arc<EffectRandom>,
    calls: Vec<String>,
    frames: EeGfxFrames,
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

impl RandomHost for Host {
    fn effect_random(&self) -> std::sync::Arc<EffectRandom> {
        self.random.clone()
    }
}

impl FramesHost for Host {
    fn frames(&mut self, _index: u32) -> EeGfxFrames {
        self.frames
    }
}

impl WindHost for Host {
    fn wind(&mut self) -> Ge3DPoint {
        Ge3DPoint { x: 0.0, y: 0.0, z: 0.0 }
    }
}

fn facts() -> EeGfxGraphicFacts {
    EeGfxGraphicFacts {
        size: 2.0,
        start_size: 1.0,
        duration: 1000,
        tick_seconds: 0.1,
        tick_time: 100.0,
        param1: 10.0,
        param2: 400.0,
        param3: 0.5,
        time1: 50,
        alpha: 0.5,
        ..Default::default()
    }
}

fn run(op: EeGfxEffect3DOp, r: &mut EeGfxEffectRecord, g: &EeGfxGraphicFacts, h: &mut Host) -> OpResult {
    // SAFETY: the record is live and only reached through this pointer during the call
    trail(op, of!(r, Trail), g, h)
}

#[test]
fn breath_takes_its_timings_from_the_mouth_and_the_move() {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_WINTER_BREATH);
    let at = Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 };
    let mouth = Breath { at, location: identity(), tagged: true, moving: true };
    let mut h = Host::default();
    h.random.set_random_seed(4);
    let mut x = LogRaster::default();
    let g = facts();
    let _ = run(EeGfxEffect3DOp::CreateBreath(mouth), &mut r, &g, &mut h);
    assert_eq!((own!(r, Trail).duration, own!(r, Trail).speed, own!(r, Trail).slow_down), (550, 10.5, 460.0));
    assert_eq!(r.base.position, Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 });
    assert_eq!(
        (own!(r, Trail).start, own!(r, Trail).flag, own!(r, Trail).shrinking),
        (Ge3DPoint::default(), false, false)
    );
    let half = std::f32::consts::FRAC_1_SQRT_2;
    assert!((own!(r, Trail).velocity.y - half).abs() < 1e-6 && (own!(r, Trail).velocity.z + half).abs() < 1e-6);
    // without the tag list: inert
    let nowhere = Breath { at: Ge3DPoint::default(), location: identity(), tagged: false, moving: false };
    let mut q = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_WINTER_BREATH);
    let _ = run(EeGfxEffect3DOp::CreateBreath(nowhere), &mut q, &g, &mut h);
    assert_eq!((own!(q, Trail).duration, own!(q, Trail).speed, own!(q, Trail).fade), (0, 0.0, 0.0));
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut q, &g, &mut h), Err(Stop::Ended));
    // a step slows by the fade; a draw past both delays makes three puffs
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut r, &g, &mut h), Ok(()));
    assert_eq!(own!(r, Trail).age, 100.0);
    let _ = run(EeGfxEffect3DOp::Queue, &mut r, &g, &mut h);
    drawn_effect(&mut x, &r, &g, &TestPictures::default());
    assert_eq!(x.calls.len(), 3);
    let mut m = WordFile::default();
    let _ = trail_file(false, of!(r, Trail), &mut m, &mut h);
    assert_eq!(m.items.len(), 14);
    let mut back = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_WINTER_BREATH);
    assert_eq!(trail_file(true, of!(back, Trail), &mut m, &mut h), Ok(()));
    assert_eq!(own!(back, Trail), own!(r, Trail));
}

#[test]
fn projectile_runs_its_line_in_the_duration() {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_LINEAR_PROJECTILE);
    let (from, to) = (Ge3DPoint { x: 1.0, y: 1.0, z: 0.0 }, Ge3DPoint { x: 4.0, y: 5.0, z: 0.0 });
    let mut h = Host { frames: EeGfxFrames { start: 1, time: 50, count: 3, last: 2 }, ..Default::default() };
    let g = facts();
    let _ = run(EeGfxEffect3DOp::CreateBetween { from, to }, &mut r, &g, &mut h);
    assert_eq!((r.base.position.x, own!(r, Trail).velocity), (1.0, Ge3DPoint { x: 3.0, y: 4.0, z: 0.0 }));
    let _ = run(EeGfxEffect3DOp::SetUp, &mut r, &g, &mut h);
    // 1000 ms * 0.00001 over a length of 5
    assert_eq!((own!(r, Trail).frame, own!(r, Trail).speed), (1, 0.01 / 5.0));
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut r, &g, &mut h), Ok(()));
    assert_eq!((own!(r, Trail).frame, own!(r, Trail).time), (0, 0.0));
    assert_eq!(r.base.position.x, 3.0 * own!(r, Trail).age + 1.0);
    let mut m = WordFile::default();
    let _ = trail_file(false, of!(r, Trail), &mut m, &mut h);
    assert_eq!(m.items.len(), 16);
    let mut back = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_LINEAR_PROJECTILE);
    assert_eq!(trail_file(true, of!(back, Trail), &mut m, &mut h), Ok(()));
    assert_eq!(
        (own!(back, Trail).start, own!(back, Trail).velocity, own!(back, Trail).age),
        (own!(r, Trail).start, own!(r, Trail).velocity, own!(r, Trail).age)
    );
    for _ in 0..600 {
        if run(EeGfxEffect3DOp::Step, &mut r, &g, &mut h) == Err(Stop::Ended) {
            return;
        }
    }
    panic!("the projectile never arrived");
}
