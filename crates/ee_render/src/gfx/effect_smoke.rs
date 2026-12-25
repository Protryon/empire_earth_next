//! The smoke generators: on a unit or at a point, the damage smoke on a unit's tag points, and the destruction smoke at a
//! destroyed unit. They draw nothing themselves; each step may send out puffs. The tick's facts come from the graphic
//! effect and the host (`smoke_unit`: the unit's place, command and health and, for the damage smoke, its tag points at
//! its frame, read once a step).
//!
//! Steps and saves belong to the simulation: the timers are saved, the puffs' random draws come from the effects'
//! generator.

use crate::gfx::effect_host::{EffectHost, RandomHost};
use crate::gfx::effect_state::{identity, EffectOf, OpResult, Stop};
use ee_base::fs::{FileIo, Result};
use ee_base::math::types::Ge3DPoint;
use ee_sim::world::effect_store::smoke;
use ee_sim::world::effect_store::smoke::Emission;
pub use ee_sim::world::effect_store::smoke::{
    Smoke as EeGfxEffectSmoke, SmokeSetUp as EeGfxSmokeSetUp, SmokeTick as EeGfxSmokeTick,
};
use ee_sim::world::effects::EffectRandom;
use ee_sim::world::graphic_effects::GraphicKind;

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
    fn smoke_unit(&mut self, kind: GraphicKind) -> EeGfxSmokeUnit;
}

/// Whether `kind` is a smoke generator's.
pub fn is_smoke(kind: GraphicKind) -> bool {
    kind == GraphicKind::SMOKE_GENERATOR || kind == GraphicKind::DAMAGE_SMOKE || kind == GraphicKind::DESTRUCTION_SMOKE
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
            if r.base.kind != GraphicKind::DESTRUCTION_SMOKE {
                return Ok(());
            }
            let s = EeGfxSmokeSetUp { radius_unit: g.param1, speed: g.param2, lines_per_unit: g.int_param1 };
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
                shortest_interval: g.time1,
                longest_interval: g.time2,
                spread: g.param1,
                health_limit: g.param2,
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

/// `EEE3DSmokeGenerator::Load` after `EEEffect3D::Load` (result ignored): the times; kind 0x1e (the destruction
/// smoke) then the radius, whose result it returns (the generator's ignored).
pub fn load_smoke<F: FileIo>(r: &mut EffectOf<'_, EeGfxEffectSmoke>, f: &mut F) -> Result<()> {
    let s = &mut *r.own;
    let times = f.read_f32().and_then(|time| {
        s.time = time;
        s.since_emit = f.read_f32()?;
        Ok(())
    });
    if r.base.kind != GraphicKind::DESTRUCTION_SMOKE {
        return times;
    }
    s.radius = f.read_f32()?;
    Ok(())
}

/// `EEE3DSmokeGenerator::Save` after `EEEffect3D::Save` (result ignored); kind 0x1e then the radius.
pub fn save_smoke<F: FileIo>(r: &EffectOf<'_, EeGfxEffectSmoke>, f: &mut F) -> Result<()> {
    let times = f.write_f32(r.own.time).and_then(|()| f.write_f32(r.own.since_emit));
    if r.base.kind == GraphicKind::DESTRUCTION_SMOKE {
        return f.write_f32(r.own.radius);
    }
    times
}

/// `kActionDead`.
pub const EE_GFX_EFFECT_ACTION_DEAD: i32 = smoke::DEAD;

/// The world a smoke generator's tick and set-up call into (in order: each puff is created before the next one's
/// draws, as the original).
pub trait SmokeHost {
    /// the damage smoke's tag point `i` (`GetPoint(frame, the scaled location)`)
    fn tag_point(&mut self, i: u32) -> Ge3DPoint;
    /// `CreatePlacedEffect(point, mLinkedEffect1, NULL)`; its result
    fn place(&mut self, point: Ge3DPoint) -> OpResult;
    /// `CreateLineEffect(line, mLinkedEffect1, NULL)`
    fn line(&mut self, start: Ge3DPoint, direction: Ge3DPoint);
}

/// `EEE3DSmokeGenerator::Step` (and the damage smoke's): 7 when it ends.
pub fn smoke_step<H: SmokeHost>(
    rng: &EffectRandom,
    r: &mut EffectOf<'_, EeGfxEffectSmoke>,
    t: &EeGfxSmokeTick,
    host: &mut H,
) -> OpResult {
    let transform = r.base.transformation;
    let origin = Ge3DPoint { x: transform.x(), y: transform.y(), z: transform.z() };
    let step = r.own.step(r.base.kind, origin, t, rng);
    let mut result = if step.expired { Err(Stop::Ended) } else { Ok(()) };
    match step.emission {
        Emission::None => {}
        Emission::Puff(point) => {
            let _ = host.place(point);
        }
        Emission::DamageAtUnit(center) => result = host.place(t.damage_puff(center, rng)),
        Emission::DamageAtTags(count) => {
            for i in 0..count {
                let center = host.tag_point(i);
                result = host.place(t.damage_puff(center, rng));
            }
        }
    }
    step.complete(r.own);
    result
}

/// `EEE3DDestructionSmoke::SetUp`: lines from the centre out in random directions, more for a bigger radius; the
/// other smoke generators set up nothing. 0.
pub fn smoke_set_up<H: SmokeHost>(
    rng: &EffectRandom,
    r: &EffectOf<'_, EeGfxEffectSmoke>,
    s: &EeGfxSmokeSetUp,
    host: &mut H,
) -> OpResult {
    let t = r.base.transformation;
    let center = Ge3DPoint { x: t.x(), y: t.y(), z: t.z() };
    for (start, direction) in s.lines(r.base.kind, r.own.radius, center, rng) {
        host.line(start, direction);
    }
    Ok(())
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
        fn smoke_unit(&mut self, _kind: GraphicKind) -> EeGfxSmokeUnit {
            self.unit
        }
    }

    fn call(op: EffectOp, r: &mut EeGfxEffectRecord, g: &EeGfxGraphicFacts, h: &mut Host) -> OpResult {
        smoke(op, of!(r, Smoke), g, h)
    }

    #[test]
    fn a_placed_smoke_stands_at_its_point_and_draws_nothing() {
        let mut r = EeGfxEffectRecord::new(GraphicKind::SMOKE_GENERATOR);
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
        let mut r = EeGfxEffectRecord::new(GraphicKind::SMOKE_GENERATOR);
        let mut h =
            Host { unit: EeGfxSmokeUnit { has_unit: true, command: 3, ..Default::default() }, ..Default::default() };
        let g = EeGfxGraphicFacts { tick_seconds: 0.125, duration: 10, ..Default::default() };
        assert_eq!(call(EffectOp::Step, &mut r, &g, &mut h), Ok(()));
        assert_eq!(own!(r, Smoke).time, 125.0);
        h.unit.command = crate::gfx::effect_smoke::EE_GFX_EFFECT_ACTION_DEAD;
        assert_eq!(call(EffectOp::Step, &mut r, &g, &mut h), Err(Stop::Ended));
    }

    #[test]
    fn the_destruction_smoke_launches_lines() {
        let mut r = EeGfxEffectRecord::new(GraphicKind::DESTRUCTION_SMOKE);
        own_mut!(r, Smoke).radius = 2.0;
        let mut h = Host::default();
        let g = EeGfxGraphicFacts { param1: 1.0, param2: 0.5, int_param1: 2, ..Default::default() };
        assert_eq!(call(EffectOp::SetUp, &mut r, &g, &mut h), Ok(()));
        assert_eq!(h.calls.iter().filter(|c| c.starts_with("line")).count(), 4);
    }
}
