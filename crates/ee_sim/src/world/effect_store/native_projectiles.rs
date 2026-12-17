//! Current native effect-manager chunk. Only shots, beams, area icons and
//! weather have simulation state. Consume visual records by their saved
//! layouts so they keep their handle slots without requiring a renderer.
use super::{EffectHandle, GraphicKind, Projectiles};
use crate::{
    app::storm::archive::SavedFootprint,
    ids::SavedUnitId,
    units::save_prim::NativeFields,
    world::effect_store::tracer::{Projectile, ProjectileClock, ShotFlight, Tracer},
    World,
};
use ee_base::math::types::{Ge3DLine, Ge3DPoint, GeVector};

type Result<T> = std::result::Result<T, &'static str>;

fn skip(input: &mut NativeFields<'_>, n: usize) -> Result<()> {
    input.0 = input.0.get(n..).ok_or("truncated native effect payload")?;
    Ok(())
}

fn scalar(input: &mut NativeFields<'_>) -> Result<f32> {
    let value = f32::from_bits(input.number()?);
    value.is_finite().then_some(value).ok_or("invalid native flight coordinate")
}

fn point(input: &mut NativeFields<'_>) -> Result<Ge3DPoint> {
    Ok(Ge3DPoint::new(scalar(input)?, scalar(input)?, scalar(input)?))
}

fn sprites(input: &mut NativeFields<'_>) -> Result<()> {
    skip(input, 16)?; // position, radius
    for _ in 0..input.number()? {
        skip(input, 24)?; // point, tag, frame, time
        input.flag()?;
    }
    Ok(())
}

fn transform(input: &mut NativeFields<'_>) -> Result<Ge3DPoint> {
    // GETransformation is row major. Only translation survives in a shot.
    let mut coordinate = || {
        skip(input, 12)?;
        scalar(input)
    };
    let at = Ge3DPoint::new(coordinate()?, coordinate()?, coordinate()?);
    skip(input, 20)?; // final row, radius
    Ok(at)
}

fn visual(input: &mut NativeFields<'_>, kind: u32) -> Result<()> {
    match kind {
        2 | 0x3c => {
            // icon or goal
            skip(input, 4)?;
            if !input.flag()? {
                skip(input, 12)?;
            }
            if kind == 0x3c {
                skip(input, 4)?;
            }
        }
        3 | 0x18 => {
            skip(input, 4)?;
            input.flag()?;
        } // exhaust or blast
        4 => {}                        // explosion has no tail
        5 | 0xd => skip(input, 4)?,    // fire part or glow age
        6 | 7 | 9 => skip(input, 28)?, // impact, blood or muzzle flash
        8 | 0xa => skip(input, 8)?,    // lightning or plasma
        0xb => skip(input, 24)?,       // plume
        0xc => skip(input, 36)?,       // plume with velocity
        0x14 => skip(input, 20)?,      // smoke muzzle blast
        0x1e => skip(input, 12)?,      // destruction smoke
        0x22 => skip(input, 68)?,      // ripple transform and age
        0x29 => {
            // farm rectangle, center and rebuild flags
            skip(input, 28)?;
            input.flag()?;
            input.flag()?;
        }
        0x2b | 0x2c => skip(input, 8)?, // smoke generators
        0x2e => skip(input, 28)?,       // 2D particle
        0x32 => skip(input, 144)?,      // ambient decal including four corners
        0x39 => skip(input, 36)?,       // 3D particle
        0x3a => skip(input, 24)?,       // emitter
        0x3e => {
            // damage controller, one or two child handles per part
            let width = if input.flag()? { 8 } else { 4 };
            for _ in 0..input.number()? {
                skip(input, width)?;
            }
            input.flag()?;
        }
        0x43 => skip(input, 40)?, // pulse ball, including its two scales
        _ => return Err("unsupported native effect kind"),
    }
    Ok(())
}

struct Admission {
    handle: EffectHandle,
    graphic: usize,
    unit: u64,
    target: Option<u64>,
    flight: Option<Projectile>,
}

struct SavedEffect {
    kind: GraphicKind,
    graphic: usize,
    unit: u32,
    handle: EffectHandle,
    at: Ge3DPoint,
}

fn admission(world: &World, input: &mut NativeFields<'_>, saved: SavedEffect) -> Result<Option<Admission>> {
    let SavedEffect { kind, graphic, unit, handle, at } = saved;
    let mut target = u32::MAX;
    let mut shot = ShotFlight { position: 0., speed: 0. };
    let mut path = Ge3DLine::default();
    let mut beam = Tracer::default();
    match kind.0 {
        0x21 | 0x26 => {
            shot.position = scalar(input)?;
            shot.speed = scalar(input)?;
            if !(0.0..=1.0).contains(&shot.position) || shot.speed <= 0. {
                return Err("invalid native shot progress");
            }
            path.start = point(input)?;
            path.direction = GeVector { x: scalar(input)?, y: scalar(input)?, z: scalar(input)? };
        }
        0x40 => {
            target = input.number()?;
            beam.age = scalar(input)?;
            beam.timed = input.flag()?;
            beam.length = scalar(input)?;
            beam.scroll = scalar(input)?;
            beam.width = scalar(input)?;
            beam.target_point = point(input)?;
            beam.weapon_tag_point = input.number()? as i32;
        }
        _ => skip(input, 16)?, // marching icon angle, speed, count and type
    }
    let table = &world.shared.graphic_effects;
    let (detail, linked) = table
        .read(graphic, |row| (row.fields.mDetailLevel as u32, row.linked[0]))
        .ok_or("missing native effect definition")?;
    if !kind.is_area_icon() && detail > table.detail() {
        return Ok(None);
    }
    // RepairPointers removes an orphaned effect, without retaining either
    // endpoint. A beam aimed at a point has no target by design.
    let Some(source) = world.units().id_by_saved(SavedUnitId::new(unit)) else { return Ok(None) };
    let target = if target == u32::MAX {
        None
    } else {
        let Some(key) = world.units().id_by_saved(SavedUnitId::new(target)) else { return Ok(None) };
        Some(key)
    };
    let flight = ProjectileClock::admit(kind, shot, &beam, table, graphic)
        .map(|clock| clock.bind(Some(source), target).with_impact(linked as u64, path, at, beam.target_point));
    Ok(Some(Admission {
        handle,
        graphic,
        unit: world.units().handle_of(source).unwrap(),
        target: target.and_then(|key| world.units().handle_of(key)),
        flight,
    }))
}

impl World {
    /// Read the complete native manager before publishing holders. The
    /// returned footprints are paired with the environment chunk separately.
    pub fn restore_native_effects(&mut self, bytes: &[u8]) -> Result<Vec<SavedFootprint>> {
        if self.offline_projectiles.is_some() || self.shared.effect_handles.last_reserved() != 0 {
            return Err("native effects require a fresh manager");
        }
        let mut input = NativeFields(bytes);
        let last = input.number()?;
        let mut previous = 0;
        let mut pending = Vec::new();
        let mut footprints = Vec::new();
        for _ in 0..input.number()? {
            let kind = input.number()?;
            let index = input.number()?;
            skip(&mut input, 8)?; // region
            let unit = input.number()?;
            let handle = input.number()?;
            input.flag()?; // keeps unit
            if handle <= previous || handle > last {
                return Err("invalid native effect handle order");
            }
            previous = handle;
            let at = match kind {
                3..=0x10 | 0x12 | 0x14 | 0x16 | 0x22 | 0x2e..=0x32 | 0x3e => {
                    sprites(&mut input)?;
                    Ge3DPoint::default()
                }
                _ => transform(&mut input)?,
            };
            match kind {
                0x2a | 0x3d => footprints.push(SavedFootprint::read(&mut input.0, handle, kind)?),
                0x21 | 0x26 | 0x40 | 0xf | 0x10 => {
                    let graphic = self.shared.graphic_effects.get(index);
                    let saved =
                        SavedEffect { kind: GraphicKind(kind as i32), graphic, unit, handle: EffectHandle(handle), at };
                    if let Some(effect) = admission(self, &mut input, saved)? {
                        pending.push(effect);
                    }
                }
                _ => visual(&mut input, kind)?,
            }
        }
        let mut manager = Projectiles::default();
        for _ in 0..input.number()? {
            let handle = input.number()?;
            if handle != 0 {
                manager.store.queue_destroy(handle);
            }
        }
        if !input.0.is_empty() {
            return Err("trailing native effects data");
        }
        manager.store.set_last_handle(last);
        manager.store.activate(&self.shared.effect_handles);
        self.offline_projectiles = Some(Box::new(manager));
        // Each admission prepends, just as the live loader visits saved
        // handles in ascending order and updates the newest first.
        for effect in pending {
            self.hold_effect(effect.graphic, effect.unit, effect.target, Some(effect.handle), effect.flight);
        }
        Ok(footprints)
    }
}
