//! The smoke generators whole in Rust on `EEE3DRust` (`EEE3DSmokeGenerator`, 0xf9871..0xf9b6d with the destruction
//! smoke's 0xebbfd/0xebc56 and the damage smoke's 0xea75c, deleted): kind 0x2b on a unit or at a point, 0x2c the
//! damage smoke on a unit's tag points and 0x1e the destruction smoke at a destroyed unit. Their set-up, tick and files
//! were already Rust (`effect_state.rs`'s `smoke_set_up`, `smoke_step`, `load_smoke`, `save_smoke`); this is the
//! class: the constructors' placing, the queue that draws nothing (10), and the tick's facts gathered from the
//! graphic effect and the host (`smoke_unit`: the unit's place, command and health and, for the damage smoke, its
//! tag points of kind 0 at its frame in its scaled location, read once a step, as the original).
//!
//! Step, Load and Save are simulation-side (the timers are saved, the puffs' random draws come from the effects'
//! generator): RUST_PLAN 2.1.

use crate::gfx::effect_host::{EffectHost, RandomHost};
use crate::gfx::effect_kinds::EffectKind;
use crate::gfx::effect_state::{
    identity, load_smoke, save_smoke, smoke_set_up, smoke_step, EeGfxEffectSmoke, EeGfxSmokeSetUp, EeGfxSmokeTick,
    EffectOf, OpResult, SmokeHost, Stop, EE_GFX_EFFECT_KIND_DAMAGE_SMOKE, EE_GFX_EFFECT_KIND_DESTRUCTION_SMOKE,
    EE_GFX_EFFECT_KIND_SMOKE_GENERATOR,
};
use ee_base::fs::{FileIo, Result};
use ee_base::math::types::Ge3DPoint;

use crate::gfx::effect_op::{EeGfxGraphicFacts, EffectOp, EffectStart};

/// What a smoke generator's tick reads of its unit (`smoke_unit`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeGfxSmokeUnit {
    pub has_unit: bool,
    /// the unit's physical model's position
    pub position: Ge3DPoint,
    /// the damage smoke's: its command's `kind` (0 without one); the others': `GetCommandType()`
    pub command: i32,
    /// the damage smoke's: the unit's hit points and its stats' maximum, its tag points of kind 0
    pub hit_points: i32,
    pub max_hit_points: i32,
    pub has_tag_points: bool,
    pub tag_point_count: u32,
}

/// What the smoke generators ask.
pub trait SmokeGeneratorHost: EffectHost + RandomHost + SmokeHost {
    fn smoke_unit(&mut self, kind: EffectKind) -> EeGfxSmokeUnit;
}

/// Whether `kind` is a smoke generator's.
pub fn is_smoke(kind: EffectKind) -> bool {
    kind == EE_GFX_EFFECT_KIND_SMOKE_GENERATOR
        || kind == EE_GFX_EFFECT_KIND_DAMAGE_SMOKE
        || kind == EE_GFX_EFFECT_KIND_DESTRUCTION_SMOKE
}

/// The smoke generators' virtuals.
pub fn smoke<H: SmokeGeneratorHost>(
    op: EffectOp,
    r: &mut EffectOf<'_, EeGfxEffectSmoke>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
) -> OpResult {
    match op {
        // 0x4f98b4: at a fixed point
        EffectOp::Start(EffectStart::At(p)) => {
            {
                let mut t = identity();
                t.m[0][3] = p.x;
                t.m[1][3] = p.y;
                t.m[2][3] = p.z;
                r.base.transformation = t;
            }
            h.move_to_transformation(r.base);
            Ok(())
        }
        // 0x4ebc56: the destruction smoke's lines; the others set up nothing
        EffectOp::SetUp => {
            if r.base.kind != EE_GFX_EFFECT_KIND_DESTRUCTION_SMOKE {
                return Ok(());
            }
            let s = EeGfxSmokeSetUp { param1: g.param1, param2: g.param2, int_param1: g.int_param1 };
            smoke_set_up(&h.effect_random(), &*r, &s, h)
        }
        // 0x4f9a1b: the puffs (the damage smoke's 0xea75c at its unit's tag points)
        EffectOp::Step => {
            let u = h.smoke_unit(r.base.kind);
            let t = EeGfxSmokeTick {
                tick_seconds: g.tick_seconds,
                tick_time: g.tick_time,
                has_unit: u.has_unit,
                unit_position: u.position,
                unit_command: u.command,
                hit_points: u.hit_points,
                max_hit_points: u.max_hit_points,
                duration: g.duration,
                time1: g.time1,
                time2: g.time2,
                param1: g.param1,
                param2: g.param2,
                has_tag_points: u.has_tag_points,
                tag_point_count: u.tag_point_count,
            };
            smoke_step(&h.effect_random(), r, &t, h)
        }
        // nothing to draw (ICF-folded into 0x1020dc)
        EffectOp::Queue => Err(Stop::Unseen),
        EffectOp::Start(_) | EffectOp::Repair | EffectOp::Rebuild => Ok(()),
    }
}

/// `Load` or `Save`; the base's result is ignored.
pub(crate) fn smoke_file<F: FileIo>(load: bool, r: &mut EffectOf<'_, EeGfxEffectSmoke>, f: &mut F) -> Result<()> {
    if load {
        load_smoke(r, f)
    } else {
        save_smoke(r, f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::effect_host::{EffectHost, RandomHost};
    use crate::gfx::effect_record::{of, own, own_mut};
    use crate::gfx::effect_state::{EeGfxEffectRecord, EffectBase, EffectRandom};
    use ee_base::fs::Result;

    #[derive(Default)]
    struct Host {
        random: std::sync::Arc<EffectRandom>,
        calls: Vec<String>,
        unit: EeGfxSmokeUnit,
    }

    impl EffectHost for Host {
        fn base_queue(&mut self, _r: &mut EffectBase) -> OpResult {
            Ok(())
        }
        fn queue(&mut self, _queue: crate::gfx::effect_draw::EffectQueue) {}
        fn load_media(&mut self) -> Result<()> {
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

    impl SmokeHost for Host {
        fn tag_point(&mut self, i: u32) -> Ge3DPoint {
            Ge3DPoint { x: i as f32, y: 0.0, z: 0.0 }
        }
        fn place(&mut self, p: Ge3DPoint) -> OpResult {
            self.calls.push(format!("place {}", p.z));
            Ok(())
        }
        fn line(&mut self, s: Ge3DPoint, d: Ge3DPoint) {
            self.calls.push(format!("line {} {} {}", s.x, d.x, d.y));
        }
    }

    impl SmokeGeneratorHost for Host {
        fn smoke_unit(&mut self, _kind: EffectKind) -> EeGfxSmokeUnit {
            self.unit
        }
    }

    fn call(op: EffectOp, r: &mut EeGfxEffectRecord, g: &EeGfxGraphicFacts, h: &mut Host) -> OpResult {
        smoke(op, of!(r, Smoke), g, h)
    }

    #[test]
    fn a_placed_smoke_stands_at_its_point_and_draws_nothing() {
        let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_SMOKE_GENERATOR);
        let at = Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 };
        let mut h = Host::default();
        let g = EeGfxGraphicFacts::default();
        assert_eq!(call(EffectOp::Start(EffectStart::At(at)), &mut r, &g, &mut h), Ok(()));
        assert_eq!((r.base.transformation.m[0][3], r.base.transformation.m[2][3]), (1.0, 3.0));
        assert_eq!(call(EffectOp::Queue, &mut r, &g, &mut h), Err(Stop::Unseen));
        assert_eq!(call(EffectOp::SetUp, &mut r, &g, &mut h), Ok(()));
        assert_eq!(h.calls, vec!["move"]);
    }

    #[test]
    fn a_smoke_on_a_dead_unit_ends() {
        let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_SMOKE_GENERATOR);
        let mut h =
            Host { unit: EeGfxSmokeUnit { has_unit: true, command: 3, ..Default::default() }, ..Default::default() };
        let g = EeGfxGraphicFacts { tick_seconds: 0.125, duration: 10, ..Default::default() };
        assert_eq!(call(EffectOp::Step, &mut r, &g, &mut h), Ok(()));
        assert_eq!(own!(r, Smoke).time, 125.0);
        h.unit.command = crate::gfx::effect_state::EE_GFX_EFFECT_ACTION_DEAD;
        assert_eq!(call(EffectOp::Step, &mut r, &g, &mut h), Err(Stop::Ended));
    }

    #[test]
    fn the_destruction_smoke_launches_lines() {
        let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_DESTRUCTION_SMOKE);
        own_mut!(r, Smoke).radius = 2.0;
        let mut h = Host::default();
        let g = EeGfxGraphicFacts { param1: 1.0, param2: 0.5, int_param1: 2, ..Default::default() };
        assert_eq!(call(EffectOp::SetUp, &mut r, &g, &mut h), Ok(()));
        assert_eq!(h.calls.iter().filter(|c| c.starts_with("line")).count(), 4);
    }
}
