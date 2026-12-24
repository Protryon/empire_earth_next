//! `effect_trail.rs`'s virtuals over a mock host and the logging rasterizer.

use super::*;
use crate::gfx::effect_2d::{effect2d, effect2d_file};
use crate::gfx::effect_confirm::{EeGfxConfirmGoal, EeGfxConfirmUnit};
use crate::gfx::effect_file_mock::WordFile;
use crate::gfx::effect_record::own;
use crate::gfx::effect_state::identity;
use crate::gfx::effect_state::EeGfxEffectRecord;
use crate::gfx::effect_state::EffectBase;
use crate::gfx::effect_state::EffectRandom;
use crate::gfx::effect_state::SaveVersion;
use crate::gfx::effect_state::Stop;
use crate::gfx::effect_vent::EeGfxFrames;
use crate::gfx::raster::{EeGfxModel, LogRaster};
use ee_base::math::types::GeTransformation;

#[derive(Default)]
struct Host {
    random: std::sync::Arc<EffectRandom>,
    calls: Vec<String>,
    frames: EeGfxFrames,
}

impl Effect2DHost for Host {
    fn effect_random(&self) -> std::sync::Arc<EffectRandom> {
        self.random.clone()
    }
    fn base_queue(&mut self, _r: &mut EffectBase) -> OpResult {
        Ok(())
    }
    fn queue(&mut self, index: u32) {
        self.calls.push(format!("queue {index}"));
    }
    fn load_media(&mut self) -> Result<()> {
        panic!("not the trails'")
    }
    fn frames(&mut self, _index: u32) -> EeGfxFrames {
        self.frames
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
    fn wind(&mut self) -> Ge3DPoint {
        Ge3DPoint { x: 0.0, y: 0.0, z: 0.0 }
    }
    fn orbital_model(&mut self, _: u32) -> EeGfxModel {
        EeGfxModel::NULL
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

fn run(
    op: EeGfxEffect3DOp,
    r: &mut EeGfxEffectRecord,
    g: &EeGfxGraphicFacts,
    h: &mut Host,
    x: &mut LogRaster,
) -> OpResult {
    // SAFETY: the record is live and only reached through this pointer during the call
    x.drawn(op.draws(), |l| effect2d(op, r, g, h, l))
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
    let _ = run(EeGfxEffect3DOp::CreateBreath(mouth), &mut r, &g, &mut h, &mut x);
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
    let _ = run(EeGfxEffect3DOp::CreateBreath(nowhere), &mut q, &g, &mut h, &mut x);
    assert_eq!((own!(q, Trail).duration, own!(q, Trail).speed, own!(q, Trail).fade), (0, 0.0, 0.0));
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut q, &g, &mut h, &mut x), Err(Stop::Ended));
    // a step slows by the fade; a draw past both delays makes three puffs
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut r, &g, &mut h, &mut x), Ok(()));
    assert_eq!(own!(r, Trail).age, 100.0);
    let _ = run(EeGfxEffect3DOp::Queue, &mut r, &g, &mut h, &mut x);
    let _ = run(EeGfxEffect3DOp::DrawPass6, &mut r, &g, &mut h, &mut x);
    assert_eq!(x.calls.len(), 3);
    let mut m = WordFile::default();
    let _ = effect2d_file(EeGfxEffect3DOp::Save, &mut r, &mut m, SaveVersion::default(), &mut h);
    assert_eq!(m.items.len(), 14);
    let mut back = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_WINTER_BREATH);
    assert_eq!(effect2d_file(EeGfxEffect3DOp::Load, &mut back, &mut m, SaveVersion::default(), &mut h), Ok(()));
    assert_eq!(own!(back, Trail), own!(r, Trail));
}

#[test]
fn projectile_runs_its_line_in_the_duration() {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_LINEAR_PROJECTILE);
    let (from, to) = (Ge3DPoint { x: 1.0, y: 1.0, z: 0.0 }, Ge3DPoint { x: 4.0, y: 5.0, z: 0.0 });
    let mut h = Host { frames: EeGfxFrames { start: 1, time: 50, count: 3, last: 2 }, ..Default::default() };
    let mut x = LogRaster::default();
    let g = facts();
    let _ = run(EeGfxEffect3DOp::CreateBetween { from, to }, &mut r, &g, &mut h, &mut x);
    assert_eq!((r.base.position.x, own!(r, Trail).velocity), (1.0, Ge3DPoint { x: 3.0, y: 4.0, z: 0.0 }));
    let _ = run(EeGfxEffect3DOp::SetUp, &mut r, &g, &mut h, &mut x);
    // 1000 ms * 0.00001 over a length of 5
    assert_eq!((own!(r, Trail).frame, own!(r, Trail).speed), (1, 0.01 / 5.0));
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut r, &g, &mut h, &mut x), Ok(()));
    assert_eq!((own!(r, Trail).frame, own!(r, Trail).time), (0, 0.0));
    assert_eq!(r.base.position.x, 3.0 * own!(r, Trail).age + 1.0);
    let mut m = WordFile::default();
    let _ = effect2d_file(EeGfxEffect3DOp::Save, &mut r, &mut m, SaveVersion::default(), &mut h);
    assert_eq!(m.items.len(), 16);
    let mut back = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_LINEAR_PROJECTILE);
    assert_eq!(effect2d_file(EeGfxEffect3DOp::Load, &mut back, &mut m, SaveVersion::default(), &mut h), Ok(()));
    assert_eq!(
        (own!(back, Trail).start, own!(back, Trail).velocity, own!(back, Trail).age),
        (own!(r, Trail).start, own!(r, Trail).velocity, own!(r, Trail).age)
    );
    for _ in 0..600 {
        if run(EeGfxEffect3DOp::Step, &mut r, &g, &mut h, &mut x) == Err(Stop::Ended) {
            return;
        }
    }
    panic!("the projectile never arrived");
}
