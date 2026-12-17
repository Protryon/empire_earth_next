//! Tracer endpoint lookup, event delivery, queued draw data and save format.
//! The simulation owns beam geometry and the transition for each tick.

use ee_base::math::types::{Ge3DPoint, GeTransformation};

use crate::gfx::draw_list::DrawList;
use crate::gfx::effect_rising::{EeGfxEffect3DOp, EeGfxGraphicFacts, Effect3DHost};
use crate::gfx::effect_state::{load_point, save_point, EeGfxEffectRecord, EffectFile};
use crate::gfx::lighting::EeGfxLighting;
use crate::gfx::raster::{BLEND_INV_SRC_ALPHA, BLEND_ONE, BLEND_SRC_ALPHA, ZBUFFER_TEST_ONLY};
use ee_sim::world::effect_store::tracer::{self, TracerTick};

/// `kEffect3DTracerBeam`
pub const EE_GFX_EFFECT_KIND_TRACER_BEAM: i32 = 0x40;

/// `kErrorOK`.
const OK: i32 = 0;

pub use ee_sim::world::effect_store::tracer::Tracer as EeGfxEffectTracer;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TracerDraw {
    pub age: f32,
    pub length: f32,
    pub scroll: f32,
    pub width: f32,
}

/// The beam's two ends as the C++ finds them on the units (`Aim` before `tracer::aim`), and whether it has a target unit.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeGfxTracerEnds {
    pub start: Ge3DPoint,
    pub end: Ge3DPoint,
    pub has_target: bool,
}

/// `Aim`: the ends from the host, the beam between them at the record's age (grown by param 5, shrunk after param
/// 6), its length and transformation (`SetTransformation`: the record's, then the host's `move_to`); whether the beam
/// has a target unit.
///
/// # Safety
/// As `effect_rising::effect3d`.
fn aim<H: Effect3DHost>(r: &mut EeGfxEffectRecord, g: &EeGfxGraphicFacts, h: &mut H) -> bool {
    let ends = h.tracer_ends(r.tracer.weapon_tag_point as u32, r.tracer.target_point);
    // SAFETY (every access below): the function's contract; no reference to the record is kept across a host call
    let a = tracer::aim(ends.start, ends.end, r.tracer.age, g.param5, g.param6);
    {
        r.tracer.length = a.length;
        r.transformation = a.transform;
    }
    h.move_to_transformation(r);
    ends.has_target
}

/// The tracer beam's virtuals (`RepairPointers` is the C++'s: the target's saved id).
///
/// # Safety
/// As `effect_rising::effect3d`.
pub fn tracer<H: Effect3DHost>(
    op: EeGfxEffect3DOp,
    r: &mut EeGfxEffectRecord,
    g: &EeGfxGraphicFacts,
    h: &mut H,
    x: &mut DrawList,
) -> i32 {
    // SAFETY (every access below): the function's contract; no reference to the record is kept across a host call
    match op {
        // both constructors (0xfc3c5 on a unit, 0xfc49d at a point): the C++ set the target point and the weapon tag
        // point
        EeGfxEffect3DOp::Create => {
            r.tracer.restart();
            r.tracer_draw.age = 0.0;
            aim(r, g, h);
            0
        }
        // 0xfca62: the media, timed unless flag 1, the width from param 4, the radius from the size
        EeGfxEffect3DOp::SetUp => {
            let result = h.load_media();
            r.tracer.set_up(g.flag1, g.param4);
            r.bounding_radius = g.size;
            result
        }
        // 0xfc9d7: the draw copies, render queue 4
        EeGfxEffect3DOp::Queue => {
            let result = h.base_queue(r);
            if result == 0 {
                let b = r.tracer;
                r.tracer_draw = TracerDraw { age: b.age, length: b.length, scroll: b.scroll, width: b.width };
                h.queue(4);
            }
            result
        }
        // 0xfca9b: the beam model stretched, its fog and its vertices restored after
        EeGfxEffect3DOp::DrawPass6 => {
            let model = h.model();
            x.set_alpha_ref(if g.has_object { g.alpha_ref } else { 0.0 });
            let fog = x.get_fog();
            x.set_zbuffer(ZBUFFER_TEST_ONLY);
            x.set_shading_source(0);
            if g.flag2 {
                x.set_blending(BLEND_ONE, BLEND_ONE);
            } else {
                x.set_blending(BLEND_SRC_ALPHA, BLEND_INV_SRC_ALPHA);
            }
            x.lighting(EeGfxLighting::White);
            let texture = h.texture();
            x.model_own_texture(model, texture);
            let (t, b) = (r.transformation, r.tracer_draw);
            if g.flag2 {
                x.fog_factor(&Ge3DPoint { x: t.m[0][3], y: t.m[1][3], z: t.m[2][3] }, fog);
            }
            let mut scale = GeTransformation::default();
            scale.set_scale(g.size, g.size, g.size);
            x.model_transform(model, &t.compose(&scale));
            x.model_stretch(model, b.length, b.width, b.scroll);
            let result = x.model_draw(model, 1.0);
            x.set_fog(fog);
            x.model_unstretch(model);
            result
        }
        // 0xfd140: aimed again, then `Tracer::step`'s events
        EeGfxEffect3DOp::Step => {
            let has_target = aim(r, g, h);
            let tick = TracerTick {
                tick_time: g.tick_time,
                scroll_rate: g.param1,
                width_rate: g.param2,
                restart_width: g.param3,
                max_width: g.param4,
                hit_age: g.param5,
                impact_age: g.param7,
                duration: g.duration,
                has_impact: g.has_linked1,
                has_target,
            };
            let events = if let Some(tracer::ProjectileFrame::Beam(frame)) = g.projectile {
                r.tracer.project(&tick, frame)
            } else {
                r.tracer.step(&tick)
            };
            let mut result = 0;
            if events.impact {
                result = h.tracer_impact(r.tracer.target_point);
            }
            if let Some(hit) = events.hit {
                h.tracer_hit(hit);
            }
            if events.finished {
                result = 7;
            }
            result
        }
        _ => 0,
    }
}

/// `Load` (0xfcf21) and `Save` (0xfd04e) after `EEEffect3D`'s (`base`): the load ignores the base's result and stops at
/// the media's error (the weapon tag point then 0); the read target id goes to the host. The save stops at the base's
/// error.
pub fn tracer_file<H: Effect3DHost, F: EffectFile>(
    load: bool,
    base: i32,
    r: &mut EeGfxEffectRecord,
    f: &mut F,
    major: u32,
    minor: u32,
    h: &mut H,
) -> i32 {
    if !load {
        return if base != OK { base } else { save_tracer(r, f, h.tracer_target_id()) };
    }
    let media = h.load_media();
    if media != OK {
        r.tracer.weapon_tag_point = 0;
        return media;
    }
    let (mut id, mut read) = (0, false);
    let result = load_tracer(r, f, major, minor, &mut id, &mut read);
    if read {
        h.tracer_saved_target(id);
    }
    result
}

/// `EEE3DTracerBeam::Load`'s own reads after the graphic's media load succeeded: the target's saved id (`id`; `read`
/// once it was), the age, the timing, the length, the scroll, the width, the target point and (0.250 on) the weapon
/// tag point, which is 0 otherwise or after an earlier error; the first error.
pub fn load_tracer<F: EffectFile>(
    r: &mut EeGfxEffectRecord,
    f: &mut F,
    major: u32,
    minor: u32,
    id: &mut u32,
    read: &mut bool,
) -> i32 {
    let b = &mut r.tracer;
    let mut res = f.read_u32(id);
    if res == OK {
        *read = true;
        res = f.read_f32(&mut b.age);
        if res == OK {
            res = f.read_bool(&mut b.timed);
        }
        if res == OK {
            res = f.read_f32(&mut b.length);
        }
        if res == OK {
            res = f.read_f32(&mut b.scroll);
        }
        if res == OK {
            res = f.read_f32(&mut b.width);
        }
        if res == OK {
            res = load_point(f, &mut b.target_point);
        }
        if res == OK && (major > 0 || minor >= 0xfa) {
            return f.read_i32(&mut b.weapon_tag_point);
        }
    }
    b.weapon_tag_point = 0;
    res
}

/// `EEE3DTracerBeam::Save`'s own writes after `EEEffect3D::Save`'s (`id`: the target's, -1 for none).
pub fn save_tracer<F: EffectFile>(r: &EeGfxEffectRecord, f: &mut F, id: u32) -> i32 {
    let b = &r.tracer;
    let mut res = f.write_u32(id);
    if res == OK {
        res = f.write_f32(b.age);
    }
    if res == OK {
        res = f.write_bool(b.timed);
    }
    if res == OK {
        res = f.write_f32(b.length);
    }
    if res == OK {
        res = f.write_f32(b.scroll);
    }
    if res == OK {
        res = f.write_f32(b.width);
    }
    if res == OK {
        res = save_point(f, &b.target_point);
    }
    if res == OK {
        res = f.write_i32(b.weapon_tag_point);
    }
    res
}

#[cfg(test)]
#[path = "effect_tracer_tests.rs"]
mod virtual_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mem {
        items: Vec<(char, u32)>,
        at: usize,
    }

    impl Mem {
        fn read(&mut self, ty: char) -> Result<u32, i32> {
            let Some(&(t, v)) = self.items.get(self.at) else { return Err(3) };
            assert_eq!(t, ty, "item {}", self.at);
            self.at += 1;
            Ok(v)
        }
    }

    impl EffectFile for Mem {
        fn is_open(&mut self) -> bool {
            true
        }
        fn read_u32(&mut self, v: &mut u32) -> i32 {
            self.read('u').map(|x| *v = x).err().unwrap_or(0)
        }
        fn read_i32(&mut self, v: &mut i32) -> i32 {
            self.read('i').map(|x| *v = x as i32).err().unwrap_or(0)
        }
        fn read_f32(&mut self, v: &mut f32) -> i32 {
            self.read('f').map(|x| *v = f32::from_bits(x)).err().unwrap_or(0)
        }
        fn read_bool(&mut self, v: &mut bool) -> i32 {
            self.read('b').map(|x| *v = x != 0).err().unwrap_or(0)
        }
        fn write_u32(&mut self, v: u32) -> i32 {
            self.items.push(('u', v));
            0
        }
        fn write_i32(&mut self, v: i32) -> i32 {
            self.items.push(('i', v as u32));
            0
        }
        fn write_f32(&mut self, v: f32) -> i32 {
            self.items.push(('f', v.to_bits()));
            0
        }
        fn write_bool(&mut self, v: bool) -> i32 {
            self.items.push(('b', v as u32));
            0
        }
    }

    #[test]
    fn save_and_load_with_and_without_the_weapon_tag_point() {
        let mut r = EeGfxEffectRecord::new(0x40);
        r.tracer = EeGfxEffectTracer {
            target_point: Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 },
            scroll: 0.25,
            age: 0.5,
            length: 7.0,
            width: 0.2,
            timed: true,
            impact_created: true,
            weapon_tag_point: 3,
        };
        let mut m = Mem::default();
        assert_eq!(save_tracer(&r, &mut m, 0xffff_ffff), 0);
        let types: String = m.items.iter().map(|x| x.0).collect();
        assert_eq!(types, "ufbffffffi");
        let mut back = EeGfxEffectRecord::new(0x40);
        let (mut id, mut read) = (0, false);
        assert_eq!(load_tracer(&mut back, &mut m, 0, 0xfa, &mut id, &mut read), 0);
        assert!(read);
        assert_eq!(id, 0xffff_ffff);
        let mut want = r.tracer;
        want.impact_created = false;
        assert_eq!(back.tracer, want);
        // before 0.250: no weapon tag point read, it is 0
        m.at = 0;
        let mut old = EeGfxEffectRecord::new(0x40);
        old.tracer.weapon_tag_point = 9;
        assert_eq!(load_tracer(&mut old, &mut m, 0, 0xf9, &mut id, &mut read), 0);
        assert_eq!(old.tracer.weapon_tag_point, 0);
        assert_eq!(m.at, 9);
        // an empty file: no id, the tag point 0
        let mut e = Mem::default();
        let mut none = EeGfxEffectRecord::new(0x40);
        none.tracer.weapon_tag_point = 9;
        let mut read2 = false;
        assert_eq!(load_tracer(&mut none, &mut e, 1, 0, &mut id, &mut read2), 3);
        assert!(!read2);
        assert_eq!(none.tracer.weapon_tag_point, 0);
    }
}
