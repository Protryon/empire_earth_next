//! Native effect-manager chunk. Restore flights, unit references and weather.
//! Consume other visual records by their saved layouts so they keep their
//! handle slots without requiring a renderer.
use super::{Attachment, Binding, EffectHandle, GraphicKind, Projectiles};
use crate::world::graphic_effects::GraphicEffectId;
use crate::{
    app::storm::archive::SavedFootprint,
    ids::{SavedUnitId, UnitHandle},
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

fn farm_surface(input: &mut NativeFields<'_>) -> Result<bool> {
    let vertices = input.number()?;
    if vertices == 0 {
        return Ok(false);
    }
    if vertices > crate::geom::farm::MAX_SURFACE_VERTICES {
        return Err("invalid native farm vertex count");
    }
    // The first value is the elevation of the local origin.
    for _ in 0..=vertices {
        if !f32::from_bits(input.number()?).is_finite() {
            return Err("invalid native farm height");
        }
    }
    Ok(true)
}

fn visual(input: &mut NativeFields<'_>, kind: GraphicKind, version: (u32, u32)) -> Result<()> {
    match kind.0 {
        2 | 0x3c => {
            // icon or goal
            skip(input, 4)?;
            if !input.flag()? {
                skip(input, 12)?;
            }
            if kind == GraphicKind(0x3c) {
                skip(input, 4)?;
            }
        }
        3 | 0x18 => {
            skip(input, 4)?;
            input.flag()?;
        } // exhaust or blast
        4 | 0x27 | 0x35 => {} // explosion, additive pass and damage vent have no tail
        5 | 0xd | 0x12 | 0x1b | 0x3f | 0x44 | 0x46 => skip(input, 4)?, // fire part or age
        6 | 7 | 9 => skip(input, 28)?, // impact, blood or muzzle flash
        8 | 0xa | 0xe | 0x31 => skip(input, 8)?, // lightning, plasma, fire trail or vortex
        0xb => skip(input, 24)?, // plume
        0xc => skip(input, 36)?, // plume with velocity
        0x14 => skip(input, 20)?, // smoke muzzle blast
        0x16 => skip(input, 56)?, // winter breath
        0x1a => {
            // earthquake
            skip(input, 16)?;
            input.flag()?;
            input.flag()?;
        }
        0x1e => skip(input, 12)?, // destruction smoke
        0x20 => {
            // volcano
            skip(input, 40)?;
            input.flag()?;
        }
        0x22 => skip(input, 68)?,       // ripple transform and age
        0x23 => skip(input, 12)?,       // disease
        0x24 => skip(input, 20)?,       // hurricane
        0x25 => skip(input, 32)?,       // linear projectile with no hit callback
        0x28 | 0x47 => skip(input, 8)?, // nuclear blast or energy wave
        0x29 => {
            // The standalone attachment tracks lifetime only. Consume the
            // complete game record, including the pose even for an orphan.
            skip(input, 28)?; // rectangle and center
            input.flag()?;
            input.flag()?;
            if crate::save_versions::EESaveHasFarmSway(version.0, version.1) {
                let phase = f32::from_bits(input.number()?);
                let frame = input.number()? as i32;
                crate::geom::farm::Sway::from_saved(phase, frame).ok_or("invalid native farm sway")?;
            }
            if crate::save_versions::EESaveHasFarmHeights(version.0, version.1) && farm_surface(input)? {
                farm_surface(input)?; // Only the ground exists during construction.
            }
        }
        0x2b | 0x2c => skip(input, 8)?, // smoke generators
        0x2d => {
            // marching line, optionally one unit at each end
            skip(input, 8)?;
            for _ in 0..2 {
                if input.flag()? {
                    input.number()?;
                }
            }
        }
        0x2e => skip(input, 28)?, // 2D particle
        0x2f => {
            // pulse wave
            skip(input, 12)?;
            input.flag()?;
        }
        0x30 => skip(input, 64)?,  // 2D trail
        0x32 => skip(input, 144)?, // ambient decal including four corners
        0x33 => {
            // citizen beam
            skip(input, 52)?;
            input.flag()?;
        }
        0x34 => {
            // wall gate flag, ten points, segment count, timer and placed flag
            input.flag()?;
            skip(input, 128)?;
            input.flag()?;
        }
        0x39 => skip(input, 36)?, // 3D particle
        0x3a => skip(input, 24)?, // emitter
        0x3e => {
            // damage controller, one or two child handles per part
            let width = if input.flag()? { 8 } else { 4 };
            for _ in 0..input.number()? {
                skip(input, width)?;
            }
            input.flag()?;
        }
        0x42 => skip(input, 16)?, // virus
        0x45 => {
            // shield
            skip(input, 16)?;
            input.flag()?;
        }
        0x43 => skip(input, 40)?, // pulse ball, including its two scales
        _ => return Err("unsupported native effect kind"),
    }
    Ok(())
}

struct Admission {
    binding: Binding,
    handle: EffectHandle,
    graphic: GraphicEffectId,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    flight: Option<Projectile>,
}

struct SavedEffect {
    keeps_unit: bool,
    kind: GraphicKind,
    graphic: GraphicEffectId,
    unit: u32,
    handle: EffectHandle,
    at: Ge3DPoint,
}

fn admission(
    world: &World,
    input: &mut NativeFields<'_>,
    saved: SavedEffect,
    version: (u32, u32),
) -> Result<Option<Admission>> {
    let SavedEffect { kind, graphic, unit, handle, at, keeps_unit } = saved;
    let mut binding = Binding { keeps_unit, attachment: None };
    let mut target = u32::MAX;
    let mut shot = ShotFlight { position: 0., speed: 0. };
    let mut path = Ge3DLine::default();
    let mut beam = Tracer::default();
    match kind.0 {
        0xd | 0x29 => {
            visual(input, kind, version)?;
            binding.attachment = Some(if kind.0 == 0xd { Attachment::Glow } else { Attachment::Farm });
        }
        0x2e => {
            skip(input, 12)?;
            let age = scalar(input)?;
            skip(input, 8)?;
            let last_time = scalar(input)?;
            let duration = world
                .shared
                .graphic_effects
                .read(graphic.handle(), |row| row.fields.mDuration)
                .ok_or("missing native particle definition")?;
            binding.attachment = Some(Attachment::Particle { age, last_time, duration });
        }
        0x3a => {
            skip(input, 12)?;
            binding.attachment = Some(Attachment::Emitter { time: scalar(input)? });
            skip(input, 8)?;
        }
        0x3e => {
            let paired = input.flag()?;
            let mut children = crate::world::effect_store::damage::Children::default();
            for _ in 0..input.number()? {
                children.primary.push(input.number()?);
                if paired {
                    children.secondary.push(input.number()?);
                }
            }
            binding.attachment = Some(Attachment::Damage { finished: input.flag()?, children });
        }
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
        .read(graphic.handle(), |row| (row.fields.mDetailLevel as u32, row.linked_id(0)))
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
    let flight = ProjectileClock::admit(kind, shot, &beam, table, Some(graphic))
        .map(|clock| clock.bind(Some(source), target).with_impact(linked, path, at, beam.target_point));
    Ok(Some(Admission {
        binding,
        handle,
        graphic,
        unit: world.units().key_of(source),
        target: target.and_then(|key| world.units().key_of(key)),
        flight,
    }))
}

impl World {
    /// Read the complete native manager before publishing holders. The
    /// returned footprints are paired with the environment chunk separately.
    pub fn restore_native_effects(&mut self, bytes: &[u8], version: (u32, u32)) -> Result<Vec<SavedFootprint>> {
        if self.offline_projectiles.is_some() || self.shared.effect_handles.last_reserved() != 0 {
            return Err("native effects require a fresh manager");
        }
        let mut input = NativeFields(bytes);
        let last = input.number()?;
        let mut previous = 0;
        let mut pending = Vec::new();
        let mut footprints = Vec::new();
        for _ in 0..input.number()? {
            let kind = GraphicKind(input.number()? as i32);
            let index = input.number()?;
            skip(&mut input, 8)?; // region
            let unit = input.number()?;
            let handle = input.number()?;
            let keeps_unit = input.flag()?;
            if handle <= previous || handle > last {
                return Err("invalid native effect handle order");
            }
            previous = handle;
            let at = match kind.0 {
                3..=0x10 | 0x12 | 0x14 | 0x16 | 0x22 | 0x2e..=0x32 | 0x3e => {
                    sprites(&mut input)?;
                    Ge3DPoint::default()
                }
                2
                | 0x18
                | 0x1a
                | 0x1b
                | 0x1e
                | 0x20
                | 0x21
                | 0x23..=0x2d
                | 0x33..=0x35
                | 0x39
                | 0x3a
                | 0x3c
                | 0x3d
                | 0x3f
                | 0x40
                | 0x42..=0x47 => transform(&mut input)?,
                _ => return Err("unsupported native effect kind"),
            };
            match kind.0 {
                0x2a | 0x3d => footprints.push(SavedFootprint::read(&mut input.0, handle, kind)?),
                0x21 | 0x26 | 0x40 | 0xf | 0x10 | 0xd | 0x29 | 0x2e | 0x3a | 0x3e => {
                    if unit == u32::MAX && matches!(kind.0, 0x2e | 0xd | 0x29 | 0x3a | 0x3e) {
                        visual(&mut input, kind, version)?;
                        continue;
                    }
                    let graphic = self.shared.graphic_effects.id(index).ok_or("missing native effect definition")?;
                    let saved = SavedEffect { keeps_unit, kind, graphic, unit, handle: EffectHandle(handle), at };
                    if let Some(effect) = admission(self, &mut input, saved, version)? {
                        pending.push(effect);
                    }
                }
                _ => visual(&mut input, kind, version)?,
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
        // A beam may hold the same unit twice. Reject any holder overflow
        // before adding the first reference or advancing the counter.
        let mut counts = std::collections::BTreeMap::new();
        for member in pending.iter().flat_map(|p| p.unit.into_iter().chain(p.target)) {
            let key = self.units().id_of_handle(member).ok_or("missing native effect endpoint")?;
            let count = counts.entry(key).or_insert(self.units().holders(key).ok_or("missing native effect holders")?);
            *count = count.checked_add(1).ok_or("native effect holder overflow")?;
        }
        manager.store.set_last_handle(last);
        manager.store.activate(&self.shared.effect_handles);
        self.offline_projectiles = Some(Box::new(manager));
        // Each admission prepends, just as the live loader visits saved
        // handles in ascending order and updates the newest first.
        for effect in pending {
            self.hold_effect(
                effect.graphic,
                effect.unit,
                effect.target,
                Some(effect.handle),
                effect.flight,
                effect.binding,
            );
        }
        Ok(footprints)
    }
}
