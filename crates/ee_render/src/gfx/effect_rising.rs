//! The teleport (kind 0x3f) and the time warp (kind 0x44) whole in Rust (`EEE3DTeleport`, `EEE3DTimeWarp`, deleted): a
//! model on a unit that rises or sinks over the effect's duration, launching the effect's two linked line effects from
//! the far end of its span when it is made, and drawn with the terrain fully transparent with z writes (a depth-only
//! mask). `effect_live.rs` answers for the graphic object and the world; the draw goes through the rasterizer table
//! (`raster.rs`). Their age is the aged record's, their step `effect_aged::timed_step`, their Load and Save
//! `load_aged`/`save_aged`.

use crate::gfx::effect_aged::{load_aged, save_aged, timed_step, EeGfxEffectAged, EeGfxTimedTick};
use crate::gfx::effect_draw::{EffectPictures, EffectQueue, Look, Shown};
use crate::gfx::effect_host::EffectHost;
use crate::gfx::effect_op::{EeGfxGraphicFacts, EffectOp, EffectStart};
use crate::gfx::effect_state::{identity, EffectOf, OpResult};
use ee_base::fs::{FileIo, Result};
use ee_base::math::types::{Ge3DPoint, GeVector};
use ee_sim::world::graphic_effects::GraphicKind;

use crate::gfx::draw_list::DrawList;
use crate::gfx::lighting::EeGfxLighting;

/// The time warp starts this far below the unit when it rises.
const TIME_WARP_DROP: f32 = 0.2;

/// What the teleport and the time warp ask.
pub trait RisingHost: EffectHost {
    fn unit_position(&mut self) -> Ge3DPoint;
    fn model_height(&mut self) -> f32;
    fn create_line(&mut self, start: &Ge3DPoint, direction: &GeVector, linked: u32);
}

/// The teleport's and time warp's virtuals.
pub(crate) fn rising<H: RisingHost>(
    op: EffectOp,
    r: &mut EffectOf<'_, EeGfxEffectAged>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
) -> OpResult {
    let warp = r.base.kind == GraphicKind::TIME_WARP;
    match op {
        EffectOp::Start(EffectStart::OnUnit(_)) => {
            let &EeGfxGraphicFacts { param1: speed, flag1: sinking, .. } = g;
            if warp {
                // the warp's age starts at zero (the original left it unset)
                r.own.age = 0.0;
            }
            let mut point = h.unit_position();
            let mut t = identity();
            t.m[0][3] = point.x;
            t.m[1][3] = point.y;
            t.m[2][3] = point.z;
            let height = h.model_height() * g.size;
            if sinking {
                t.m[2][3] = if warp { point.z - TIME_WARP_DROP } else { point.z };
                point.z = point.z + height;
            } else {
                t.m[2][3] = point.z - height;
            }
            r.base.transformation = t;
            h.move_to_transformation(r.base);
            r.base.bounding_radius = g.size;
            let direction = GeVector { x: 0.0, y: 0.0, z: if sinking { -speed } else { speed } };
            h.create_line(&point, &direction, 1);
            h.create_line(&point, &direction, 2);
            Ok(())
        }
        EffectOp::Repair => Ok(h.load_media()?),
        EffectOp::SetUp => {
            let _ = h.load_media();
            if !warp {
                r.own.age = 0.0;
            }
            r.base.bounding_radius = g.size;
            Ok(())
        }
        EffectOp::Queue => {
            h.base_queue(r.base)?;
            {
                r.own.draw_age = r.own.age;
                let t = r.base.transformation;
                r.own.location = Ge3DPoint { x: t.m[0][3], y: t.m[1][3], z: t.m[2][3] };
            }
            h.queue(EffectQueue::of(r.base.kind));
            Ok(())
        }
        EffectOp::Step => {
            let tick = EeGfxTimedTick {
                tick_seconds: g.tick_seconds,
                tick_time: g.tick_time,
                duration: g.duration,
                speed: if warp { g.param1 } else { g.param2 },
                sinking: g.flag1,
            };
            if timed_step(r.base, r.own, &tick)? {
                h.move_to_transformation(r.base);
            }
            Ok(())
        }
        EffectOp::Start(_) | EffectOp::Rebuild => Ok(()),
    }
}

/// `Load` or `Save`; the base's error stops both.
pub(crate) fn rising_file<F: FileIo>(
    load: bool,
    before: Result<()>,
    r: &mut EffectOf<'_, EeGfxEffectAged>,
    f: &mut F,
) -> Result<()> {
    before?;
    if load {
        load_aged(r, f)
    } else {
        save_aged(r, f)
    }
}

/// The teleport and the time warp: fully transparent, writing only the depth.
pub(crate) fn draw(
    r: Shown<'_, EeGfxEffectAged>,
    g: &EeGfxGraphicFacts,
    pictures: &dyn EffectPictures,
    x: &mut DrawList,
) {
    let model = pictures.model();
    x.look(Look { lighting: EeGfxLighting::White, ..Look::SOLID }, g);
    x.set_alpha_testing(false);
    x.model_opacity(model, 0.0);
    let (location, mut t) = (r.own.location, r.base.transformation);
    x.fog_factor(&location);
    t.place(&location);
    x.model_transform(model, &t);
    x.model_scale(model, g.size);
    x.model_draw(model, 1.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::effect_draw::{drawn_effect, EffectQueue, TestPictures};
    use crate::gfx::effect_host::EffectHost;
    use crate::gfx::effect_record::{of, own, own_mut};
    use crate::gfx::effect_state::{EeGfxEffectRecord, EffectBase, Stop};
    use crate::gfx::raster::LogRaster;

    #[derive(Default)]
    struct Host {
        calls: Vec<String>,
        queue_stop: Option<Stop>,
    }

    impl EffectHost for Host {
        fn base_queue(&mut self, _r: &mut EffectBase) -> OpResult {
            self.queue_stop.map_or(Ok(()), Err)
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

    impl RisingHost for Host {
        fn unit_position(&mut self) -> Ge3DPoint {
            Ge3DPoint { x: 10.0, y: 20.0, z: 3.0 }
        }
        fn model_height(&mut self) -> f32 {
            2.0
        }
        fn create_line(&mut self, s: &Ge3DPoint, d: &GeVector, linked: u32) {
            self.calls.push(format!("line {} {} {} {} {linked}", s.x, s.y, s.z, d.z));
        }
    }

    fn facts() -> EeGfxGraphicFacts {
        EeGfxGraphicFacts {
            size: 1.5,
            param1: 4.0,
            param2: 8.0,
            flag1: true,
            duration: 1000,
            has_object: true,
            alpha_ref: 0.25,
            tick_seconds: 0.125,
            tick_time: 125.0,
            ..Default::default()
        }
    }

    fn run(op: EffectOp, r: &mut EeGfxEffectRecord, g: &EeGfxGraphicFacts, h: &mut Host) -> (OpResult, LogRaster) {
        let x = LogRaster { fog: true, ..Default::default() };
        let result = rising(op, of!(r, Rising), g, h);
        (result, x)
    }

    fn draw(r: &EeGfxEffectRecord, g: &EeGfxGraphicFacts, pictures: &TestPictures) -> LogRaster {
        let mut x = LogRaster { fog: true, ..Default::default() };
        drawn_effect(&mut x, r, g, pictures);
        x
    }

    #[test]
    fn made_on_a_unit_they_launch_two_lines_from_the_far_end() {
        let mut h = Host::default();
        let mut w = EeGfxEffectRecord::new(GraphicKind::TIME_WARP);
        own_mut!(w, Rising).age = 7.0;
        let _ = run(EffectOp::Start(EffectStart::OnUnit(None)), &mut w, &facts(), &mut h);
        // rising: the warp starts 0.2 below the unit, the lines go down from the model's top
        assert_eq!((w.base.transformation.m[0][3], w.base.transformation.m[2][3]), (10.0, 3.0 - 0.2));
        assert_eq!((own!(w, Rising).age, w.base.bounding_radius), (0.0, 1.5));
        assert_eq!(h.calls, ["move", "line 10 20 6 -4 1", "line 10 20 6 -4 2"]);
        let mut p = EeGfxEffectRecord::new(GraphicKind::TELEPORT);
        let mut h = Host::default();
        let _ = run(
            EffectOp::Start(EffectStart::OnUnit(None)),
            &mut p,
            &EeGfxGraphicFacts { flag1: false, ..facts() },
            &mut h,
        );
        // sinking: the model starts one height below the unit, the lines go up from the unit
        assert_eq!(p.base.transformation.m[2][3], 0.0);
        assert_eq!(h.calls[1], "line 10 20 3 4 1");
    }

    #[test]
    fn set_up_queue_and_step() {
        let mut h = Host::default();
        let mut p = EeGfxEffectRecord::new(GraphicKind::TELEPORT);
        own_mut!(p, Rising).age = 5.0;
        let _ = run(EffectOp::SetUp, &mut p, &facts(), &mut h);
        assert_eq!((own!(p, Rising).age, p.base.bounding_radius), (0.0, 1.5));
        p.base.transformation.m[1][3] = 9.0;
        own_mut!(p, Rising).age = 3.0;
        assert_eq!(run(EffectOp::Queue, &mut p, &facts(), &mut h).0, Ok(()));
        assert_eq!((own!(p, Rising).draw_age, own!(p, Rising).location.y), (3.0, 9.0));
        h.queue_stop = Some(Stop::Unseen);
        assert_eq!(run(EffectOp::Queue, &mut p, &facts(), &mut h).0, Err(Stop::Unseen));
        assert_eq!(h.calls, ["media", "queue Terrain"]);
        // the teleport sinks (flag 1) by param 2; the step moves it through the host
        own_mut!(p, Rising).age = 0.0;
        assert_eq!(run(EffectOp::Step, &mut p, &facts(), &mut h).0, Ok(()));
        assert_eq!((own!(p, Rising).age, p.base.transformation.m[2][3]), (125.0, -1.0));
        assert_eq!(h.calls.last().map(String::as_str), Some("move"));
        own_mut!(p, Rising).age = 1000.0;
        assert_eq!(run(EffectOp::Step, &mut p, &facts(), &mut h).0, Err(Stop::Ended));
        let mut w = EeGfxEffectRecord::new(GraphicKind::TIME_WARP);
        own_mut!(w, Rising).age = 5.0;
        let _ = run(EffectOp::SetUp, &mut w, &facts(), &mut h);
        assert_eq!(own!(w, Rising).age, 5.0);
        let _ = run(EffectOp::Step, &mut w, &facts(), &mut h);
        assert_eq!(w.base.transformation.m[2][3], -0.5);
    }

    #[test]
    fn the_draw_masks_the_depth() {
        let mut p = EeGfxEffectRecord::new(GraphicKind::TELEPORT);
        own_mut!(p, Rising).location = Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 };
        let x = draw(&p, &facts(), &TestPictures::default());
        assert_eq!(
            x.calls,
            [
                "alpharef 0.25",
                "zbuffer 3",
                "blend 4 5",
                "shading 0",
                "lighting White",
                "alphatest 0",
                "opacity 0",
                "fogfactor 1 2 3 1",
                "transform 1 2 3",
                "scale 1.5",
                "draw 1"
            ]
        );
        let x = draw(&p, &EeGfxGraphicFacts { has_object: false, ..facts() }, &TestPictures::default());
        assert_eq!(x.calls[0], "alpharef 0");
    }
}
