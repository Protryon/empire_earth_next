//! Native effect-manager chunk. Restore flights, unit references and weather.
//! Consume other visual records by their saved layouts so they keep their
//! handle slots without requiring a renderer.
use super::{farm, Attachment, Binding, EffectHandle, GraphicKind, Projectiles};
use crate::save_versions::{SaveFeature, SaveVersion};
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

fn farm_surface(input: &mut NativeFields<'_>) -> Result<Option<crate::geom::farm::SurfaceHeights>> {
    let vertices = input.number()?;
    if vertices == 0 {
        return Ok(None);
    }
    if vertices > crate::geom::farm::MAX_SURFACE_VERTICES {
        return Err("invalid native farm vertex count");
    }
    let mut height = || {
        let z = f32::from_bits(input.number()?);
        z.is_finite().then_some(z).ok_or("invalid native farm height")
    };
    let base_z = height()?;
    let vertices = (0..vertices).map(|_| height()).collect::<Result<_>>()?;
    Ok(Some(crate::geom::farm::SurfaceHeights { base_z, vertices }))
}

/// Consume the complete record even for an orphan. The first crop
/// mesh is absent until the unit completes construction.
fn farm_record(input: &mut NativeFields<'_>, version: SaveVersion) -> Result<farm::Record> {
    use crate::geom::farm::{FarmHeights, Sway};
    let bounds = [scalar(input)?, scalar(input)?, scalar(input)?, scalar(input)?];
    let center = point(input)?;
    input.flag()?;
    input.flag()?;
    let sway = if version.has(SaveFeature::FarmSway) {
        let phase = f32::from_bits(input.number()?);
        let frame = input.number()? as i32;
        Sway::from_saved(phase, frame).ok_or("invalid native farm sway")?
    } else {
        Sway::default()
    };
    let heights = if version.has(SaveFeature::FarmHeights) {
        match farm_surface(input)? {
            Some(ground) => Some(FarmHeights { ground, crops: farm_surface(input)? }),
            None => None,
        }
    } else {
        None
    };
    Ok(farm::Record { bounds, center: [center.x, center.y].map(ee_base::math::um::floor), sway, heights })
}

fn visual(input: &mut NativeFields<'_>, kind: GraphicKind, version: SaveVersion) -> Result<()> {
    match kind {
        GraphicKind::ICON | GraphicKind::GOAL => {
            // icon or goal
            skip(input, 4)?;
            if !input.flag()? {
                skip(input, 12)?;
            }
            if kind == GraphicKind::GOAL {
                skip(input, 4)?;
            }
        }
        GraphicKind::EXHAUST_TRAIL | GraphicKind::BLAST_WAVE => {
            skip(input, 4)?;
            input.flag()?;
        } // exhaust or blast
        GraphicKind::EXPLOSION | GraphicKind::ADDITIVE_PASS | GraphicKind::DAMAGE_VENT => {}
        GraphicKind::FIRE
        | GraphicKind::LIGHT_GLOW
        | GraphicKind::SHOCKWAVE
        | GraphicKind::WATER_SPLASH
        | GraphicKind::TELEPORT
        | GraphicKind::TIME_WARP
        | GraphicKind::SCREEN_FLASH => skip(input, 4)?, // fire part or age
        GraphicKind::IMPACT | GraphicKind::IMPACT_BLOOD | GraphicKind::MUZZLE_FLASH => skip(input, 28)?,
        GraphicKind::LIGHTNING | GraphicKind::PLASMA_PULSE | GraphicKind::FIRE_TRAIL | GraphicKind::VORTEX => {
            skip(input, 8)?
        }
        GraphicKind::SMOKE_PLUME => skip(input, 24)?,
        GraphicKind::VELOCITY_PARTICLE => skip(input, 36)?,
        GraphicKind::SMOKE_MUZZLE_BLAST => skip(input, 20)?,
        GraphicKind::WINTER_BREATH => skip(input, 56)?,
        GraphicKind::EARTHQUAKE => {
            // earthquake
            skip(input, 16)?;
            input.flag()?;
            input.flag()?;
        }
        GraphicKind::DESTRUCTION_SMOKE => skip(input, 12)?,
        GraphicKind::VOLCANO => {
            // volcano
            skip(input, 40)?;
            input.flag()?;
        }
        GraphicKind::WATER_RIPPLE => skip(input, 68)?, // ripple transform and age
        GraphicKind::DISEASE => skip(input, 12)?,
        GraphicKind::HURRICANE => skip(input, 20)?,
        GraphicKind::LINEAR_PROJECTILE => skip(input, 32)?, // linear projectile with no hit callback
        GraphicKind::NUCLEAR_EXPLOSION | GraphicKind::ENERGY_WAVE => skip(input, 8)?,
        GraphicKind::FARM => {
            farm_record(input, version)?;
        }
        GraphicKind::SMOKE_GENERATOR | GraphicKind::DAMAGE_SMOKE => skip(input, 8)?,
        GraphicKind::MARCHING_LINE => {
            // marching line, optionally one unit at each end
            skip(input, 8)?;
            for _ in 0..2 {
                if input.flag()? {
                    input.number()?;
                }
            }
        }
        GraphicKind::PARTICLE_2D => skip(input, 28)?,
        GraphicKind::PULSE_WAVE => {
            // pulse wave
            skip(input, 12)?;
            input.flag()?;
        }
        GraphicKind::PROJECTILE_2D => skip(input, 64)?,
        GraphicKind::DECAL => skip(input, 144)?, // ambient decal including four corners
        GraphicKind::CITIZEN_BEAM => {
            // citizen beam
            skip(input, 52)?;
            input.flag()?;
        }
        GraphicKind::ENERGY_WALL => {
            // wall gate flag, ten points, segment count, timer and placed flag
            input.flag()?;
            skip(input, 128)?;
            input.flag()?;
        }
        GraphicKind::PARTICLE_3D => skip(input, 36)?,
        GraphicKind::EMITTER => skip(input, 24)?,
        GraphicKind::DAMAGED => {
            // damage controller, one or two child handles per part
            let width = if input.flag()? { 8 } else { 4 };
            for _ in 0..input.number()? {
                skip(input, width)?;
            }
            input.flag()?;
        }
        GraphicKind::VIRUS => skip(input, 16)?,
        GraphicKind::SHIELD => {
            // shield
            skip(input, 16)?;
            input.flag()?;
        }
        GraphicKind::PULSE_CANNON_BALL => skip(input, 40)?,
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
    version: SaveVersion,
) -> Result<Option<Admission>> {
    let SavedEffect { kind, graphic, unit, handle, at, keeps_unit } = saved;
    let mut binding = Binding { keeps_unit, attachment: None };
    let mut target = u32::MAX;
    let mut shot = ShotFlight { position: 0., speed: 0. };
    let mut path = Ge3DLine::default();
    let mut beam = Tracer::default();
    let mut field = None;
    match kind {
        GraphicKind::LIGHT_GLOW => {
            visual(input, kind, version)?;
            binding.attachment = Some(Attachment::Glow);
        }
        GraphicKind::FARM => {
            field = Some(farm_record(input, version)?);
        }
        GraphicKind::PARTICLE_2D => {
            skip(input, 12)?;
            let age = scalar(input)?;
            skip(input, 8)?;
            let last_time = scalar(input)?;
            let duration = world
                .shared
                .graphic_effects
                .read(graphic, |row| row.fields.duration)
                .ok_or("missing native particle definition")?;
            binding.attachment = Some(Attachment::Particle { age, last_time, duration });
        }
        GraphicKind::EMITTER => {
            skip(input, 12)?;
            binding.attachment = Some(Attachment::Emitter { time: scalar(input)? });
            skip(input, 8)?;
        }
        GraphicKind::DAMAGED => {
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
        GraphicKind::TRACERS | GraphicKind::SHELLS => {
            shot.position = scalar(input)?;
            shot.speed = scalar(input)?;
            if !(0.0..=1.0).contains(&shot.position) || shot.speed <= 0. {
                return Err("invalid native shot progress");
            }
            path.start = point(input)?;
            path.direction = GeVector { x: scalar(input)?, y: scalar(input)?, z: scalar(input)? };
        }
        GraphicKind::TRACER_BEAM => {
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
        .read(graphic, |row| (row.fields.detail_level as u32, row.linked_id(0)))
        .ok_or("missing native effect definition")?;
    if !kind.is_area_icon() && detail > table.detail() {
        return Ok(None);
    }
    // RepairPointers removes an orphaned effect, without retaining either
    // endpoint. A beam aimed at a point has no target by design.
    let Some(source) = world.units().id_by_saved(SavedUnitId::new(unit)) else { return Ok(None) };
    if let Some(record) = field {
        binding.attachment = Some(Attachment::Farm(record.bind(world, source, graphic)?));
    }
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
    pub fn restore_native_effects(&mut self, bytes: &[u8], version: SaveVersion) -> Result<Vec<SavedFootprint>> {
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
            if !kind.loadable() {
                return Err("unsupported native effect kind");
            }
            let at = if kind.is_2d() {
                sprites(&mut input)?;
                Ge3DPoint::default()
            } else {
                transform(&mut input)?
            };
            match kind {
                GraphicKind::RAIN | GraphicKind::SNOW => {
                    footprints.push(SavedFootprint::read(&mut input.0, handle, kind)?)
                }
                GraphicKind::TRACERS
                | GraphicKind::SHELLS
                | GraphicKind::TRACER_BEAM
                | GraphicKind::SQUARE_ICONS
                | GraphicKind::CIRCULAR_ICONS
                | GraphicKind::LIGHT_GLOW
                | GraphicKind::FARM
                | GraphicKind::PARTICLE_2D
                | GraphicKind::EMITTER
                | GraphicKind::DAMAGED => {
                    if unit == u32::MAX
                        && matches!(
                            kind,
                            GraphicKind::PARTICLE_2D
                                | GraphicKind::LIGHT_GLOW
                                | GraphicKind::FARM
                                | GraphicKind::EMITTER
                                | GraphicKind::DAMAGED
                        )
                    {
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
        self.install_offline_farms();
        Ok(footprints)
    }
}
