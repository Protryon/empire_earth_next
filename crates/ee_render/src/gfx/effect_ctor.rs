//! The effects' constructors by the manager's entry points (the original leaves' of the graphic effect's kind; in
//! Rust since the graphics + LLE cluster's second round, from `EEEffectHost.cpp`): each attaches the effect to its
//! unit and graphic effect (`effect_obj.rs`), puts the entry's points, units and the unit's reads into its record and
//! calls its class's constructor (`effect_rising.rs`, `effect_2d.rs`). The units, their classes, stats, owners and
//! physical models are read through `ee_sim::world`'s views and `effect_reads.rs`' layout; the shooters' weapon
//! points stay the units' C++ (`EECombatEffectWeaponPoint`, with its CBEW capture).

// the C longs' widths differ by platform (a cast to the same type on Windows)
#![allow(clippy::unnecessary_cast)]

use crate::gfx::effect_reads::EffectScope;

use ee_base::math::types::{Ge3DLine, Ge3DPoint, GeTransformation};
use ee_data::tables::EeDataGraphicEffectFields;
use ee_sim::world::UnitView;

use crate::gfx::effect_obj::{self as obj, world, EffectArg, EffectId};
use crate::gfx::effect_reads::{self, Gobj};
use crate::gfx::effect_rising::EeGfxEffect3DOp;
use crate::gfx::effect_state::{EeGfxAmbientNew, EeGfxEffectRecord};
use crate::gfx::manager_obj::EeGfxEffectArgs;
use ee_sim::world::effect_store::EffectEntry;

const SMOKE: i32 = 0x1e;
const PARTICLE_2D: i32 = 0x2e;
const MULTI_EFFECT: i32 = 0x3b;
const LIGHT_GLOW: i32 = 0xd;
const CONFIRMATION: i32 = 0x41;
const EMITTER: i32 = 0x3a;
const PARTICLE_3D: i32 = 0x39;
const VELOCITY_PARTICLE: i32 = 0xc;
const SMOKE_MUZZLE_BLAST: i32 = 0x14;
const PROJECTILE_2D: i32 = 0x30;
const TRACER_BEAM: i32 = 0x40;
const CITIZEN_BEAM: i32 = 0x33;
const TRACERS: i32 = 0x21;
const SHELLS: i32 = 0x26;
const WINTER_BREATH: i32 = 0x16;
const MARCHING_LINE: i32 = 0x2d;
const DECAL: i32 = 0x32;
/// the high-arc shooter's target lift (the smoke muzzle blast's)
const TARGET_LIFT: f32 = 15.0;

/// `f` over the new effect's record.
fn edit<R>(e: EffectId, f: impl FnOnce(&mut EeGfxEffectRecord) -> R) -> R {
    obj::with_record(e, f).expect("a live effect")
}

fn call(token: EffectScope<'_>, e: EffectId, op: EeGfxEffect3DOp, arg: EffectArg) {
    obj::call_op(token, e, op, arg);
}

fn attach(token: EffectScope<'_>, e: EffectId, unit: u64, g: u64, slot: i32, keeps_unit: bool) {
    obj::ee_gfx_effect_attach(token, e, unit, g, slot, keeps_unit);
}

fn position(t: &GeTransformation) -> Ge3DPoint {
    Ge3DPoint { x: t.x(), y: t.y(), z: t.z() }
}

/// Only copied facts cross the boundary between validating the effect entry
/// and calling media, model, visibility and unit-reference services.
#[derive(Clone, Copy)]
pub(crate) enum Geometry {
    Direct,
    Smoke { at: Ge3DPoint, radius: f32 },
    Particle { at: Option<Ge3DPoint>, tile: (i64, i64), half: f32 },
    Beam { tag: i32 },
    Shot { target: effect_reads::Physical, color: [f32; 3] },
    Breath { physical: effect_reads::Physical, animation: usize, unit_type: u64, moving: bool },
    Projectile { target: effect_reads::Physical, high_arc: bool },
}

pub(crate) fn geometry(
    world: &ee_sim::World,
    entry: EffectEntry,
    graphic: &EeDataGraphicEffectFields,
    from: Option<&UnitView<'_>>,
    to: Option<&UnitView<'_>>,
) -> Geometry {
    use EffectEntry::{BetweenUnits, Unit, UnitToPoint};
    let kind = graphic.mKind as i32;
    let source = || from.expect("the entry's unit");
    let class = || &source().class_in(world).expect("the unit's class").unit_class().fields;
    let shooter = || source().complex_unit_in(world).expect("the shooter's complex unit");
    let target =
        || effect_reads::physical(&to.and_then(|u| u.complex_unit_in(world)).expect("the target's complex unit"));
    match (entry, kind) {
        (Unit, SMOKE) => {
            Geometry::Smoke { at: position(&effect_reads::physical(&shooter()).location), radius: class().mScale * 0.5 }
        }
        (Unit, PARTICLE_2D) => Geometry::Particle {
            at: source().complex_unit_in(world).map(|c| position(&effect_reads::physical(&c).location)),
            tile: source().tile_xy(),
            half: class().mTileSize as f32 * 0.5,
        },
        (UnitToPoint | BetweenUnits, TRACER_BEAM) => {
            Geometry::Beam { tag: shooter().complex_fields().mWeaponTagPoint as i32 }
        }
        (BetweenUnits, TRACERS | SHELLS) => {
            Geometry::Shot { target: target(), color: source().player_in(world).map_or([0.0; 3], |p| p.color()) }
        }
        (BetweenUnits, WINTER_BREATH) => {
            let c = shooter();
            Geometry::Breath {
                physical: effect_reads::physical(&c),
                animation: effect_reads::animation(&c),
                unit_type: class().mUnitType as u64,
                moving: c.complex_fields().mVelocity != 0.0,
            }
        }
        (BetweenUnits, SMOKE_MUZZLE_BLAST | PROJECTILE_2D) => Geometry::Projectile {
            target: target(),
            high_arc: kind == SMOKE_MUZZLE_BLAST
                && (class().mShootsHigh
                    || (source().stats().is_some_and(|s| s.upgrade().fields.mCanFireOverWalls)
                        && shooter().complex_fields().mIsFiringHigh)),
        },
        _ => Geometry::Direct,
    }
}

fn graphic(e: EffectId, unit: u64) -> Gobj {
    Gobj((world().unit_graphic)(obj::effect_units(e), unit) as usize)
}

/// `PickPoint()` of a unit's graphic: one of its attack points by the game time, else its default point.
fn pick_point(e: EffectId, unit: u64) -> Ge3DPoint {
    let g = graphic(e, unit);
    let time = (world().tick)().game_time;
    g.pick(time as i32).unwrap_or_else(|| g.default_point())
}

/// The shooter's weapon point (`EECombatEffectWeaponPoint` at `site`: with the tag points at its animation when
/// `test_list` finds them, else assumed) and whether its model has such points.
fn weapon_point(e: EffectId, unit: u64, site: i32, test_list: bool) -> (Ge3DPoint, bool) {
    let mut tagged = false;
    let p = (world().weapon_point)(obj::effect_units(e), unit, site, test_list, &mut tagged);
    (p, tagged)
}

/// The 2D particle's start at a point, moving along `velocity` when given, for its graphic effect's duration from now.
fn start_particle(token: EffectScope<'_>, e: EffectId, at: Ge3DPoint, velocity: Option<Ge3DPoint>) {
    obj::ee_gfx_effect_set_position(e, at);
    let now = (world().tick)().game_clock;
    let duration = token.graphic(obj::graphic_effect_of(e) as usize).fields().mDuration as f32;
    edit(e, |r| {
        r.particle.draw_position = at;
        if let Some(v) = velocity {
            r.particle.velocity = v;
        }
        r.particle.last_time = now;
        r.particle.duration = duration;
    });
}

/// At a point: the 2D particle's start; the battlefield decal's size and corners on the terrain; the others' point
/// for their class (a 2D kind's `sprite.start`, a 3D kind's `aged.location`).
fn place_at(token: EffectScope<'_>, e: EffectId, at: Ge3DPoint) {
    let kind = edit(e, |r| r.kind);
    if kind == PARTICLE_2D {
        start_particle(token, e, at, None);
        return;
    }
    if kind == DECAL {
        let f = token.graphic(obj::graphic_effect_of(e) as usize).fields();
        let n = EeGfxAmbientNew {
            start_size: f.mStartSize,
            size: f.mSize,
            int_param1: f.mIntParam1 as i32,
            flag1: f.mFlag1,
        };
        let ground = obj::ee_gfx_particle_ground();
        edit(e, |r| {
            crate::gfx::effect_common::ee_gfx_effect_ambient_new(&token.session.effect_random, r, at, &n, &ground)
        });
        return;
    }
    let is_2d = obj::is_2d_of(e);
    edit(e, |r| if is_2d { r.sprite.start = at } else { r.aged.location = at });
    call(token, e, EeGfxEffect3DOp::CreateAt, EffectArg::Point(at));
}

/// On a unit: the destruction smoke at its location, spread over half its class's scale; the 2D particle at it or
/// its tile's centre on the ground (0 off the map); the multi-effect's own unit is none (its linked effects are made
/// on the unit); the light glow keeps its unit when asked, the confirmation shows goal queue `goal`, the emitter
/// follows tag point `tag`.
fn on_unit(
    token: EffectScope<'_>,
    e: EffectId,
    args: &EeGfxEffectArgs,
    graphic: &EeDataGraphicEffectFields,
    geometry: Geometry,
) {
    let kind = graphic.mKind as i32;
    let (unit, g, keeps, tag, goal) =
        (args.unit, args.graphic_effect, args.keeps_unit, args.tag_point, args.goal_index);
    if let Geometry::Smoke { at, radius } = geometry {
        attach(token, e, 0, g, kind, false);
        place_at(token, e, at);
        edit(e, |r| r.smoke.radius = radius);
        return;
    }
    if let Geometry::Particle { at, tile, half } = geometry {
        attach(token, e, unit, g, kind, false);
        let at = match at {
            Some(p) => p,
            None => {
                let (x, y) = (half + tile.0 as i32 as f32, half + tile.1 as i32 as f32);
                let terrain = (world().terrain)();
                let z = if terrain.is_valid_tile(tile.0 as _, tile.1 as _) { terrain.mesh_z(x, y) } else { 0.0 };
                Ge3DPoint { x, y, z }
            }
        };
        start_particle(token, e, at, None);
        return;
    }
    attach(token, e, if kind == MULTI_EFFECT { 0 } else { unit }, g, kind, kind == LIGHT_GLOW && keeps);
    if kind == CONFIRMATION {
        edit(e, |r| r.confirm.goal_index = goal);
    }
    call(token, e, EeGfxEffect3DOp::Create, EffectArg::Unit(unit));
    if kind == EMITTER {
        edit(e, |r| r.emitter.tag_point = tag as u32);
    }
}

/// From a unit to a point: the confirmation there; the smoke muzzle blast and the 2D projectile from the unit's weapon
/// point; the pulse cannon ball from its weapon point, the citizen beam towards it, the tracer beam to it.
fn unit_to_point(
    token: EffectScope<'_>,
    e: EffectId,
    args: &EeGfxEffectArgs,
    graphic: &EeDataGraphicEffectFields,
    geometry: Geometry,
) {
    let kind = graphic.mKind as i32;
    let (unit, target, g, goal) = (args.unit, args.at, args.graphic_effect, args.goal_index);
    if kind == SMOKE_MUZZLE_BLAST || kind == PROJECTILE_2D {
        attach(token, e, 0, g, kind, false);
        let (start, _) =
            if kind == PROJECTILE_2D { weapon_point(e, unit, 2, true) } else { weapon_point(e, unit, 5, false) };
        edit(e, |r| r.sprite.start = start);
        edit(e, |r| r.sprite.draw_position = target);
        call(token, e, EeGfxEffect3DOp::CreateBetween, EffectArg::None);
        return;
    }
    attach(token, e, unit, g, kind, false);
    if kind == CONFIRMATION {
        edit(e, |r| r.position = target);
        edit(e, |r| r.confirm.goal_index = goal);
        call(token, e, EeGfxEffect3DOp::CreateAt, EffectArg::None);
        return;
    }
    if let Geometry::Beam { tag } = geometry {
        edit(e, |r| r.tracer.target_point = target);
        edit(e, |r| r.tracer.weapon_tag_point = tag);
    } else if kind == CITIZEN_BEAM {
        edit(e, |r| r.shot.end = target);
    } else {
        let start = weapon_point(e, unit, 6, true).0;
        edit(e, |r| r.shot.path.start = start);
        edit(e, |r| r.shot.location = target);
    }
    call(token, e, EeGfxEffect3DOp::Create, EffectArg::None);
}

/// The unit's mouth under `t`, with the offsets of the cavalry archer, the chariot archer, the bronze spear cavalry
/// and the knight (`EEE2DWinterBreath::GetMouthPoint`).
fn mouth_point(unit_type: u64, t: &GeTransformation) -> Ge3DPoint {
    let (y, z) = match unit_type {
        0xb => (0.465, 0.385),
        0xc => (0.872, 0.465),
        0x89 | 0x8b => (0.272, 0.235),
        _ => (0.4, 0.405),
    };
    t.apply_point(Ge3DPoint { x: 0.0, y, z })
}

/// Between two units: the tracer beam of `from` on `to`, referenced, aimed at a point picked on its model; the tracers
/// and shells on `to` from `from`'s weapon point to a point of `to`'s model in `from`'s player colour; the winter
/// breath at `from`'s mouth tag point (or its mouth by unit type), its scaled location, whether the tag list was found
/// and whether it moves; the smoke muzzle blast and the 2D projectile from `from`'s weapon tag point to `to`'s model
/// point on its scaled location, the blast's 15 higher for a high-arc shooter.
fn between_units(
    token: EffectScope<'_>,
    e: EffectId,
    args: &EeGfxEffectArgs,
    fields: &EeDataGraphicEffectFields,
    geometry: Geometry,
) {
    let kind = fields.mKind as i32;
    let (from, to, g) = (args.unit, args.to_unit, args.graphic_effect);
    if let Geometry::Beam { tag } = geometry {
        attach(token, e, from, g, kind, false);
        let units = obj::effect_units(e);
        let target_id = if to == 0 { None } else { units.retain_effect_unit(to) };
        crate::gfx::effect_arena::with(e, |fx| (fx.head.target, fx.head.target_id) = (to, target_id));
        if to != 0 {
            let target_point = pick_point(e, to);
            edit(e, |r| r.tracer.target_point = target_point);
        }
        edit(e, |r| r.tracer.weapon_tag_point = tag);
        call(token, e, EeGfxEffect3DOp::Create, EffectArg::None);
        return;
    }
    if let Geometry::Shot { target, color: c } = geometry {
        attach(token, e, to, g, kind, false);
        let mut t = target.location;
        let (start, tagged) = weapon_point(e, from, 7, true);
        edit(e, |r| r.shot.path.start = start);
        if tagged {
            crate::gfx::tags::scale(&mut t, target.scale);
        }
        let end = t.apply_point(pick_point(e, to));
        edit(e, |r| r.shot.location = end);
        edit(e, |r| r.shot.color = crate::gfx::effects::EeGfxColor { red: c[0], green: c[1], blue: c[2] });
        call(token, e, EeGfxEffect3DOp::Create, EffectArg::None);
        return;
    }
    attach(token, e, 0, g, kind, false);
    if let Geometry::Breath { physical, animation, unit_type, moving } = geometry {
        let mut t = physical.location;
        let mouths = graphic(e, from).tag_points(animation, 0x16);
        crate::gfx::tags::scale(&mut t, physical.scale);
        let at = match mouths {
            Some(list) => effect_reads::tag_point(list, 0, physical.frame, &t, None),
            None => mouth_point(unit_type, &t),
        };
        let flag = mouths.is_some();
        edit(e, |r| {
            r.sprite.start = at;
            r.aged.transformation = t;
            r.sprite.flag = flag;
            r.sprite.shrinking = moving;
        });
        call(token, e, EeGfxEffect3DOp::CreateBetween, EffectArg::None);
        return;
    }
    let projectile = kind == PROJECTILE_2D;
    let Geometry::Projectile { target, high_arc } = geometry else { unreachable!("validated between-units effect") };
    let mut t = target.location;
    let (start, _) = weapon_point(e, from, if projectile { 1 } else { 4 }, projectile);
    crate::gfx::tags::scale(&mut t, target.scale);
    let mut end = t.apply_point(graphic(e, to).default_point());
    if high_arc {
        end.z += TARGET_LIFT;
    }
    edit(e, |r| r.sprite.start = start);
    edit(e, |r| r.sprite.draw_position = end);
    call(token, e, EeGfxEffect3DOp::CreateBetween, EffectArg::None);
}

/// The effect of an entry point: between two points the marching line (no set-up call), the linear projectile from
/// the start to the end, the earthquake's crack; along a line the 2D particle at its start with its direction as
/// velocity, the velocity particle, the 3D particle and the emitter at its start moving along it, the multi-effect's
/// linked effects along it; rain and snow over the tiles, centred on them; the water ripple at a transformation, the
/// battlefield decal at its point.
pub(crate) fn construct(
    units: &'static obj::EffectOwner,
    token: EffectScope<'_>,
    a: &EeGfxEffectArgs,
    fields: &EeDataGraphicEffectFields,
    geometry: Geometry,
) -> EffectId {
    let kind = fields.mKind as i32;
    let e = obj::ee_gfx_effect_new(units);
    let g = a.graphic_effect;
    match a.entry {
        EffectEntry::Unit => on_unit(token, e, a, fields, geometry),
        EffectEntry::BetweenUnits => between_units(token, e, a, fields, geometry),
        EffectEntry::UnitToPoint => unit_to_point(token, e, a, fields, geometry),
        EffectEntry::Placed => {
            attach(token, e, 0, g, kind, false);
            place_at(token, e, a.at);
        }
        EffectEntry::Transformation => {
            attach(token, e, 0, g, kind, false);
            if kind == DECAL {
                place_at(token, e, position(&a.transformation));
            } else {
                edit(e, |r| r.aged.transformation = a.transformation);
                call(token, e, EeGfxEffect3DOp::CreateTransformation, EffectArg::None);
            }
        }
        EffectEntry::Line => {
            attach(token, e, 0, g, kind, false);
            let line: Ge3DLine = a.line;
            let d = line.direction;
            let velocity = Ge3DPoint { x: d.x, y: d.y, z: d.z };
            if kind == PARTICLE_2D {
                start_particle(token, e, line.start, Some(velocity));
                return e;
            }
            if kind == VELOCITY_PARTICLE {
                edit(e, |r| r.sprite.start = line.start);
                edit(e, |r| r.sprite.velocity = velocity);
            } else if kind == PARTICLE_3D || kind == EMITTER {
                edit(e, |r| r.aged.location = line.start);
                if kind == PARTICLE_3D {
                    edit(e, |r| r.particle.velocity = velocity);
                } else {
                    edit(e, |r| r.emitter.velocity = velocity);
                }
            }
            call(token, e, EeGfxEffect3DOp::CreateLine, EffectArg::Line(line));
        }
        EffectEntry::Between => {
            attach(token, e, 0, g, kind, false);
            if kind == MARCHING_LINE {
                edit(e, |r| r.march.from = a.at);
                edit(e, |r| r.march.to = a.to);
            } else {
                edit(e, |r| r.shot.path.start = a.at);
                edit(e, |r| r.shot.location = a.to);
                call(token, e, EeGfxEffect3DOp::Create, EffectArg::None);
            }
        }
        EffectEntry::Weather => {
            attach(token, e, 0, g, kind, false);
            let tiles: &[[i32; 2]] = if a.tiles.is_null() || a.tile_count == 0 {
                &[]
            } else {
                // SAFETY: the entry's tiles: `tile_count` x, y pairs its caller keeps for the call
                unsafe { std::slice::from_raw_parts(a.tiles.cast::<[i32; 2]>(), a.tile_count as usize) }
            };
            edit(e, |r| crate::gfx::effect_common::ee_gfx_storm_new(r, tiles));
            call(token, e, EeGfxEffect3DOp::Create, EffectArg::None);
        }
    }
    e
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prepare_reads_the_source_flags_and_the_targets_model_before_callbacks() {
        use ee_sim::world::{unit::Unit, unit_class::UnitClass};
        use EffectEntry::{BetweenUnits, UnitToPoint};
        let mut w = ee_sim::World::new();
        let class_id = ee_sim::ids::ClassId::new(2);
        let mut class = UnitClass::new();
        class.fields.mShootsHigh = true;
        w.unit_classes_mut().insert(class_id, class);
        let [a, b] = [1, 2].map(|n| {
            let mut u = Box::new(Unit::new(true));
            u.unit.mUnitClass = Some(class_id);
            u.rts.mObjectKind.mValue = 2;
            u.physical_model.frame = n;
            u.complex.mWeaponTagPoint = n + 10;
            let (id, _) = w.units_mut().insert(u, true);
            w.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
            id
        });
        let from = UnitView::from_world_id(&w, a);
        let to = UnitView::from_world_id(&w, b);
        let prepare = |entry, kind| {
            geometry(
                &w,
                entry,
                &EeDataGraphicEffectFields { mKind: kind as _, ..Default::default() },
                from.as_ref(),
                to.as_ref(),
            )
        };
        assert!(matches!(prepare(UnitToPoint, TRACER_BEAM), Geometry::Beam { tag: 11 }));
        assert!(
            matches!(prepare(BetweenUnits, WINTER_BREATH), Geometry::Breath { physical, .. } if physical.frame == 1)
        );
        for (kind, expected) in [(PROJECTILE_2D, false), (SMOKE_MUZZLE_BLAST, true)] {
            let Geometry::Projectile { target, high_arc } = prepare(BetweenUnits, kind) else {
                panic!("projectile geometry")
            };
            assert_eq!((target.frame, high_arc), (2, expected));
        }
    }

    #[test]
    fn the_mouth_offsets_follow_the_unit_type() {
        let mut t = GeTransformation::IDENTITY;
        t.m[0][3] = 10.0;
        assert_eq!(mouth_point(0xb, &t), Ge3DPoint { x: 10.0, y: 0.465, z: 0.385 });
        assert_eq!(mouth_point(0xc, &t), Ge3DPoint { x: 10.0, y: 0.872, z: 0.465 });
        assert_eq!(mouth_point(0x89, &t), mouth_point(0x8b, &t));
        assert_eq!(mouth_point(0x50, &t), Ge3DPoint { x: 10.0, y: 0.4, z: 0.405 });
    }
}
