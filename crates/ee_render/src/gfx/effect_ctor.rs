//! The effects' constructors by the manager's entry points (the original leaves' of the graphic effect's kind; in
//! Rust since the graphics + LLE cluster's second round, from `EEEffectHost.cpp`): each attaches the effect to its
//! unit and graphic effect (`effect_obj.rs`), puts the entry's points, units and the unit's reads into its record and
//! calls its class's constructor (`effect_rising.rs`, `effect_2d.rs`). The units, their classes, stats, owners and
//! physical models are read through `ee_sim::world`'s views and `effect_reads.rs`' layout; the simulation resolves
//! weapon and attack points from the session model records and records CBEW.

// the C longs' widths differ by platform (a cast to the same type on Windows)
#![allow(clippy::unnecessary_cast)]

use crate::gfx::effect_kinds::EffectKind;
use crate::gfx::effect_reads::{EffectScope, GraphicEffectId};

use ee_base::math::types::{Ge3DLine, Ge3DPoint, GeTransformation};
use ee_data::tables::EeDataGraphicEffectFields;
use ee_sim::ids::UnitHandle;
use ee_sim::world::UnitView;

use crate::gfx::effect_obj::{self as obj, EffectArg, EffectRef};
use crate::gfx::effect_reads::{self, Gobj};
use crate::gfx::effect_rising::EeGfxEffect3DOp;
use crate::gfx::effect_state::{EeGfxAmbientNew, EeGfxEffectRecord};
use crate::gfx::manager_obj::EeGfxEffectArgs;
use ee_sim::world::effect_store::{
    launch::{self, WeaponSite},
    projectile::ProjectileView,
    tracer::{Projectile, ProjectileLaunch},
    EffectEntry,
};

const SMOKE: EffectKind = EffectKind(0x1e);
const PARTICLE_2D: EffectKind = EffectKind(0x2e);
const MULTI_EFFECT: EffectKind = EffectKind(0x3b);
const LIGHT_GLOW: EffectKind = EffectKind(0xd);
const CONFIRMATION: EffectKind = EffectKind(0x41);
const EMITTER: EffectKind = EffectKind(0x3a);
const PARTICLE_3D: EffectKind = EffectKind(0x39);
const VELOCITY_PARTICLE: EffectKind = EffectKind(0xc);
const SMOKE_MUZZLE_BLAST: EffectKind = EffectKind(0x14);
const PROJECTILE_2D: EffectKind = EffectKind(0x30);
#[cfg(test)]
const TRACER_BEAM: EffectKind = EffectKind(0x40);
const CITIZEN_BEAM: EffectKind = EffectKind(0x33);
const WINTER_BREATH: EffectKind = EffectKind(0x16);
const MARCHING_LINE: EffectKind = EffectKind(0x2d);
const DECAL: EffectKind = EffectKind(0x32);
/// the high-arc shooter's target lift (the smoke muzzle blast's)
const TARGET_LIFT: f32 = 15.0;

/// `f` over the new effect's record.
fn edit<R>(e: EffectRef<'_>, f: impl FnOnce(&mut EeGfxEffectRecord) -> R) -> R {
    obj::with_record(e, f).expect("a live effect")
}

fn call(token: EffectScope<'_>, e: EffectRef<'_>, op: EeGfxEffect3DOp, arg: EffectArg, sim_world: &mut ee_sim::World) {
    obj::call_op(token, e, op, arg, sim_world);
}

fn attach(
    token: EffectScope<'_>,
    e: EffectRef<'_>,
    unit: Option<UnitHandle>,
    g: Option<GraphicEffectId>,
    kind: EffectKind,
    keeps_unit: bool,
    sim_world: &mut ee_sim::World,
) {
    e.attach(token, unit, g, kind, keeps_unit, sim_world);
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
    Launch(ProjectileLaunch),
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
    use EffectEntry::{BetweenUnits, Unit};
    let kind = EffectKind(graphic.mKind as i32);
    if let Some(launch) = ProjectileLaunch::prepare(world, entry, kind.graphic(), from, to) {
        return Geometry::Launch(launch);
    }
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

fn graphic(
    token: EffectScope<'_>,
    e: EffectRef<'_>,
    unit: Option<UnitHandle>,
    sim_world: &ee_sim::World,
) -> Option<Gobj> {
    Gobj::of(token.session.graphics.active(), (e.world().unit_graphic)(obj::effect_units(e), unit, sim_world))
}

fn launch_projectile(
    token: EffectScope<'_>,
    e: EffectRef<'_>,
    args: &EeGfxEffectArgs,
    fields: &EeDataGraphicEffectFields,
    launch: ProjectileLaunch,
    sim_world: &mut ee_sim::World,
) -> Projectile {
    use ee_sim::world::effects::{EffectPlace, EffectRequest};
    let kind = EffectKind(fields.mKind as i32);
    let (from, to, g) = (args.unit, args.to_unit, args.graphic_effect);
    match launch {
        ProjectileLaunch::Beam { .. } => {
            attach(token, e, from, g, kind, false, sim_world);
            if args.entry == EffectEntry::BetweenUnits {
                let target_id = obj::effect_units(e).retain_effect_unit(UnitHandle::opt_u64(to), sim_world);
                e.with(|fx| fx.head.target = obj::EffectUnitSlot::held(to, target_id));
            }
        }
        ProjectileLaunch::Shot { .. } => attach(token, e, to, g, kind, false, sim_world),
    }
    let place = match args.entry {
        EffectEntry::BetweenUnits => {
            EffectPlace::BetweenUnits { from: UnitHandle::opt_u64(from), to: UnitHandle::opt_u64(to) }
        }
        EffectEntry::UnitToPoint => {
            EffectPlace::UnitToPoint { unit: UnitHandle::opt_u64(from), at: args.at, goal_index: args.goal_index }
        }
        _ => unreachable!("projectile entry"),
    };
    let request = EffectRequest { graphic_effect: effect_reads::graphic_handle(g) as u64, place };
    let (projectile, view) = effect_reads::EffectUnit { token, handle: from, id: None }
        .with_views(sim_world, |views| launch.resolve(views.world, request))
        .expect("admitted projectile");
    edit(e, |r| match view {
        ProjectileView::Shot { path, flight, color } => {
            r.shot.path = path;
            r.shot.speed = flight.speed;
            r.shot.color = crate::gfx::effects::EeGfxColor { red: color[0], green: color[1], blue: color[2] };
        }
        ProjectileView::Beam { tag, point } => {
            r.tracer.target_point = point;
            r.tracer.weapon_tag_point = tag;
        }
    });
    call(token, e, EeGfxEffect3DOp::Create, EffectArg::None, sim_world);
    projectile
}

fn weapon_point(
    token: EffectScope<'_>,
    unit: Option<UnitHandle>,
    site: WeaponSite,
    sim_world: &ee_sim::World,
) -> (Ge3DPoint, bool) {
    effect_reads::EffectUnit { token, handle: unit, id: None }
        .read(sim_world, |world, unit| launch::weapon_point(world, &unit, site))
}

/// The 2D particle's start at a point, moving along `velocity` when given, for its graphic effect's duration from now.
fn start_particle(
    token: EffectScope<'_>,
    e: EffectRef<'_>,
    at: Ge3DPoint,
    velocity: Option<Ge3DPoint>,
    sim_world: &ee_sim::World,
) {
    e.set_position(at);
    let now = (e.world().tick)(token, sim_world).game_clock;
    let duration = token.graphic(obj::graphic_effect_of(e)).fields().mDuration as f32;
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
fn place_at(token: EffectScope<'_>, e: EffectRef<'_>, at: Ge3DPoint, sim_world: &mut ee_sim::World) {
    let kind = edit(e, |r| r.kind);
    if kind == PARTICLE_2D {
        start_particle(token, e, at, None, sim_world);
        return;
    }
    if kind == DECAL {
        let f = token.graphic(obj::graphic_effect_of(e)).fields();
        let n = EeGfxAmbientNew {
            start_size: f.mStartSize,
            size: f.mSize,
            int_param1: f.mIntParam1 as i32,
            flag1: f.mFlag1,
        };
        let ground =
            crate::gfx::effect_common::EeGfxParticleGround::Terrain(crate::gfx::effect_reads::terrain(sim_world));
        edit(e, |r| r.init_ambient(&token.session.effect_random, at, &n, &ground));
        return;
    }
    let is_2d = obj::is_2d_of(e);
    edit(e, |r| if is_2d { r.sprite.start = at } else { r.aged.location = at });
    call(token, e, EeGfxEffect3DOp::CreateAt, EffectArg::Point(at), sim_world);
}

/// On a unit: the destruction smoke at its location, spread over half its class's scale; the 2D particle at it or
/// its tile's centre on the ground (0 off the map); the multi-effect's own unit is none (its linked effects are made
/// on the unit); the light glow keeps its unit when asked, the confirmation shows goal queue `goal`, the emitter
/// follows tag point `tag`.
fn on_unit(
    token: EffectScope<'_>,
    e: EffectRef<'_>,
    args: &EeGfxEffectArgs,
    graphic: &EeDataGraphicEffectFields,
    geometry: Geometry,
    sim_world: &mut ee_sim::World,
) {
    let kind = EffectKind(graphic.mKind as i32);
    let (unit, g, keeps, tag, goal) =
        (args.unit, args.graphic_effect, args.keeps_unit, args.tag_point, args.goal_index);
    if let Geometry::Smoke { at, radius } = geometry {
        attach(token, e, None, g, kind, false, sim_world);
        place_at(token, e, at, sim_world);
        edit(e, |r| r.smoke.radius = radius);
        return;
    }
    if let Geometry::Particle { at, tile, half } = geometry {
        attach(token, e, unit, g, kind, false, sim_world);
        let at = match at {
            Some(p) => p,
            None => {
                let (x, y) = (half + tile.0 as i32 as f32, half + tile.1 as i32 as f32);
                let terrain = crate::gfx::effect_reads::terrain(sim_world);
                let z = if terrain.is_valid_tile(tile.0 as _, tile.1 as _) { terrain.mesh_z(x, y) } else { 0.0 };
                Ge3DPoint { x, y, z }
            }
        };
        start_particle(token, e, at, None, sim_world);
        return;
    }
    attach(token, e, if kind == MULTI_EFFECT { None } else { unit }, g, kind, kind == LIGHT_GLOW && keeps, sim_world);
    if kind == CONFIRMATION {
        edit(e, |r| r.confirm.goal_index = goal);
    }
    call(token, e, EeGfxEffect3DOp::Create, EffectArg::Unit(unit), sim_world);
    if kind == EMITTER {
        edit(e, |r| r.emitter.tag_point = tag as u32);
    }
}

/// From a unit to a point: the confirmation there; the smoke muzzle blast and the 2D projectile from the unit's weapon
/// point; the pulse cannon ball from its weapon point, the citizen beam towards it.
fn unit_to_point(
    token: EffectScope<'_>,
    e: EffectRef<'_>,
    args: &EeGfxEffectArgs,
    graphic: &EeDataGraphicEffectFields,
    sim_world: &mut ee_sim::World,
) {
    let kind = EffectKind(graphic.mKind as i32);
    let (unit, target, g, goal) = (args.unit, args.at, args.graphic_effect, args.goal_index);
    if kind == SMOKE_MUZZLE_BLAST || kind == PROJECTILE_2D {
        attach(token, e, None, g, kind, false, sim_world);
        let (start, _) = weapon_point(
            token,
            unit,
            if kind == PROJECTILE_2D { WeaponSite::ProjectileToPoint } else { WeaponSite::BlastToPoint },
            sim_world,
        );
        edit(e, |r| r.sprite.start = start);
        edit(e, |r| r.sprite.draw_position = target);
        call(token, e, EeGfxEffect3DOp::CreateBetween, EffectArg::None, sim_world);
        return;
    }
    attach(token, e, unit, g, kind, false, sim_world);
    if kind == CONFIRMATION {
        edit(e, |r| r.position = target);
        edit(e, |r| r.confirm.goal_index = goal);
        call(token, e, EeGfxEffect3DOp::CreateAt, EffectArg::None, sim_world);
        return;
    }
    if kind == CITIZEN_BEAM {
        edit(e, |r| r.shot.end = target);
    } else {
        let start = weapon_point(token, unit, WeaponSite::PulseBall, sim_world).0;
        edit(e, |r| r.shot.path.start = start);
        edit(e, |r| r.shot.location = target);
    }
    call(token, e, EeGfxEffect3DOp::Create, EffectArg::None, sim_world);
}

/// The unit's mouth under `t`, with the offsets of the cavalry archer, the chariot archer, the bronze spear cavalry
/// and the knight (`EEE2DWinterBreath::GetMouthPoint`).
fn mouth_point(unit_type: u64, t: &GeTransformation) -> Ge3DPoint {
    const CAVALRY_ARCHER: u64 = ee_data::known::unit::ARCH06_CAVALRY_ARCHER as u64;
    const CHARIOT_ARCHER: u64 = ee_data::known::unit::ARCH04_CHARIOT_ARCHER as u64;
    const BRONZE_SPEAR_CAVALRY: u64 = ee_data::known::unit::CAV04_BRONZE_SPEAR_CAVALRY as u64;
    const KNIGHT: u64 = ee_data::known::unit::CAV06_KNIGHT as u64;
    let (y, z) = match unit_type {
        CAVALRY_ARCHER => (0.465, 0.385),
        CHARIOT_ARCHER => (0.872, 0.465),
        BRONZE_SPEAR_CAVALRY | KNIGHT => (0.272, 0.235),
        _ => (0.4, 0.405),
    };
    t.apply_point(Ge3DPoint { x: 0.0, y, z })
}

/// Winter breath at `from`'s mouth tag point (or its mouth by unit type), its scaled location, whether the tag list was found
/// and whether it moves; the smoke muzzle blast and the 2D projectile from `from`'s weapon tag point to `to`'s model
/// point on its scaled location, the blast's 15 higher for a high-arc shooter.
fn between_units(
    token: EffectScope<'_>,
    e: EffectRef<'_>,
    args: &EeGfxEffectArgs,
    fields: &EeDataGraphicEffectFields,
    geometry: Geometry,
    sim_world: &mut ee_sim::World,
) {
    let kind = EffectKind(fields.mKind as i32);
    let (from, to, g) = (args.unit, args.to_unit, args.graphic_effect);
    attach(token, e, None, g, kind, false, sim_world);
    if let Geometry::Breath { physical, animation, unit_type, moving } = geometry {
        let mut t = physical.location;
        let mouths =
            graphic(token, e, from, sim_world).and_then(|g| g.tag_points(animation, effect_reads::TagKind::MOUTH));
        crate::gfx::tags::scale(&mut t, physical.scale);
        let at = match mouths.as_ref() {
            Some(list) => effect_reads::tag_point_in(&token.graphics.media().models, list, 0, physical.frame, &t, None),
            None => mouth_point(unit_type, &t),
        };
        let flag = mouths.is_some();
        edit(e, |r| {
            r.sprite.start = at;
            r.aged.transformation = t;
            r.sprite.flag = flag;
            r.sprite.shrinking = moving;
        });
        call(token, e, EeGfxEffect3DOp::CreateBetween, EffectArg::None, sim_world);
        return;
    }
    let projectile = kind == PROJECTILE_2D;
    let Geometry::Projectile { target, high_arc } = geometry else { unreachable!("validated between-units effect") };
    let mut t = target.location;
    let (start, _) = weapon_point(
        token,
        from,
        if projectile { WeaponSite::ProjectileBetweenUnits } else { WeaponSite::BlastBetweenUnits },
        sim_world,
    );
    crate::gfx::tags::scale(&mut t, target.scale);
    let mut end = t.apply_point(graphic(token, e, to, sim_world).map(|g| g.default_point()).unwrap_or_default());
    if high_arc {
        end.z += TARGET_LIFT;
    }
    edit(e, |r| r.sprite.start = start);
    edit(e, |r| r.sprite.draw_position = end);
    call(token, e, EeGfxEffect3DOp::CreateBetween, EffectArg::None, sim_world);
}

/// The effect of an entry point: between two points the marching line (no set-up call), the linear projectile from
/// the start to the end, the earthquake's crack; along a line the 2D particle at its start with its direction as
/// velocity, the velocity particle, the 3D particle and the emitter at its start moving along it, the multi-effect's
/// linked effects along it; rain and snow over the tiles, centred on them; the water ripple at a transformation, the
/// battlefield decal at its point.
pub(crate) fn construct<'a>(
    units: &'static obj::SharedOwner,
    token: EffectScope<'a>,
    a: &EeGfxEffectArgs,
    fields: &EeDataGraphicEffectFields,
    geometry: Geometry,
    sim_world: &mut ee_sim::World,
) -> (EffectRef<'a>, Option<Projectile>) {
    let kind = EffectKind(fields.mKind as i32);
    let e = EffectRef::new((token.effects().world().regions)(sim_world), units, token.graphics);
    let g = a.graphic_effect;
    if let Geometry::Launch(launch) = geometry {
        return (e, Some(launch_projectile(token, e, a, fields, launch, sim_world)));
    }
    match a.entry {
        EffectEntry::Unit => on_unit(token, e, a, fields, geometry, sim_world),
        EffectEntry::BetweenUnits => between_units(token, e, a, fields, geometry, sim_world),
        EffectEntry::UnitToPoint => unit_to_point(token, e, a, fields, sim_world),
        EffectEntry::Placed => {
            attach(token, e, None, g, kind, false, sim_world);
            place_at(token, e, a.at, sim_world);
        }
        EffectEntry::Transformation => {
            attach(token, e, None, g, kind, false, sim_world);
            if kind == DECAL {
                place_at(token, e, position(&a.transformation), sim_world);
            } else {
                edit(e, |r| r.aged.transformation = a.transformation);
                call(token, e, EeGfxEffect3DOp::CreateTransformation, EffectArg::None, sim_world);
            }
        }
        EffectEntry::Line => {
            attach(token, e, None, g, kind, false, sim_world);
            let line: Ge3DLine = a.line;
            let d = line.direction;
            let velocity = Ge3DPoint { x: d.x, y: d.y, z: d.z };
            if kind == PARTICLE_2D {
                start_particle(token, e, line.start, Some(velocity), sim_world);
                return (e, None);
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
            call(token, e, EeGfxEffect3DOp::CreateLine, EffectArg::Line(line), sim_world);
        }
        EffectEntry::Between => {
            attach(token, e, None, g, kind, false, sim_world);
            if kind == MARCHING_LINE {
                edit(e, |r| r.march.from = a.at);
                edit(e, |r| r.march.to = a.to);
            } else {
                edit(e, |r| r.shot.path.start = a.at);
                edit(e, |r| r.shot.location = a.to);
                call(token, e, EeGfxEffect3DOp::Create, EffectArg::None, sim_world);
            }
        }
        EffectEntry::Weather => {
            attach(token, e, None, g, kind, false, sim_world);
            edit(e, |r| r.init_storm(a.tiles));
            call(token, e, EeGfxEffect3DOp::Create, EffectArg::None, sim_world);
        }
    }
    (e, None)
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
        let prepare = |entry, kind: EffectKind| {
            geometry(
                &w,
                entry,
                &EeDataGraphicEffectFields { mKind: kind.0 as _, ..Default::default() },
                from.as_ref(),
                to.as_ref(),
            )
        };
        assert!(matches!(prepare(UnitToPoint, TRACER_BEAM), Geometry::Launch(ProjectileLaunch::Beam { tag: 11 })));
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
