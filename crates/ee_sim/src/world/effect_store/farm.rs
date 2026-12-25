//! Farms own collision meshes even in games with no drawing thread. A
//! projectile can intersect a row of crops before touching the ground.
use super::{Attachment, GraphicEffectId, UnitId};
use crate::{
    geom::farm::{
        crop_frame, crop_variant, FarmField, FarmGeometry, FarmHeights, Surface, Sway, SwayCircle, MAX_SURFACE_VERTICES,
    },
    World,
};
use ee_base::fs::{self, Error, FsFile, FsWrite, MemoryBuffer};

type Result<T> = std::result::Result<T, &'static str>;

pub(super) struct Record {
    pub bounds: [f32; 4],
    pub center: [i32; 2],
    pub sway: Sway,
    pub heights: Option<FarmHeights>,
}

#[derive(Debug, Clone, Copy)]
struct Crops {
    rows: u32,
    height: f32,
    interval: f32,
    radius: f32,
    loops: bool,
}

impl Crops {
    fn read(world: &World, graphic: GraphicEffectId, variant: i32, size: i32) -> Result<Self> {
        let (fields, object) =
            world.shared.graphic_effects.read(graphic, |row| (row.fields, row.object)).ok_or("missing farm graphic")?;
        let rows = u32::try_from(fields.int_param1).map_err(|_| "invalid farm row count")?;
        let side = size as u32;
        if rows == 0
            || rows > MAX_SURFACE_VERTICES / (2 * side * (side + 1))
            || ![fields.size, fields.param2, fields.param3].into_iter().all(f32::is_finite)
        {
            return Err("invalid farm parameters");
        }
        let loops = world.graphics().fields(object).is_some_and(|g| g.loops[crop_frame(variant) as usize]);
        if !loops && fields.param2 <= 0. {
            return Err("invalid farm sway interval");
        }
        Ok(Self { rows, height: fields.size, interval: fields.param2, radius: fields.param3, loops })
    }
}

#[derive(Debug)]
pub(super) struct Field {
    layout: FarmField,
    center: [i32; 2],
    crops: Crops,
    geometry: FarmGeometry,
    sown: bool,
    sway: Sway,
}

fn tile_size(world: &World, unit: UnitId) -> Option<i32> {
    let actor = world.units().get(unit)?;
    let size = world.class(actor.unit.unit_class?)?.fields.tile_size;
    (1..=255).contains(&size).then_some(size)
}

fn center(tile: [i32; 2], size: i32) -> [i32; 2] {
    tile.map(|v| v.wrapping_add((size + 1) / 2))
}

/// A new placement awaits its first step. Native repair rebuilds crops
/// for a completed owner. A portable archive records the exact previous
/// step, even immediately before construction or a move is processed.
enum Source {
    Placed(i32),
    Native,
    Checkpoint,
}

impl Record {
    pub(super) fn bind(self, world: &World, unit: UnitId, graphic: GraphicEffectId) -> Result<Option<Box<Field>>> {
        self.build(world, unit, graphic, Source::Native)
    }

    fn build(
        self,
        world: &World,
        unit: UnitId,
        graphic: GraphicEffectId,
        source: Source,
    ) -> Result<Option<Box<Field>>> {
        // A manager may be restored without terrain to replay only effect
        // lifetimes. In a match, require a complete, usable footprint.
        let Some(map) = world.map() else { return Ok(None) };
        let actor = world.units().get(unit).ok_or("missing farm owner")?;
        let owner =
            world.units().get(actor.unit.complex_unit.ok_or("missing complex farm")?).ok_or("missing complex farm")?;
        let size = tile_size(world, unit).ok_or("invalid farm tile size")?;
        let [left, mut top, mut right, bottom] = self.bounds;
        let span = (size - 1) as f32;
        // The native repair clamps legacy rectangles to the current class.
        if matches!(source, Source::Native) && right - left > span && bottom - top > span {
            right = left + span;
            top = bottom - span;
        }
        if ![left, top, right, bottom].into_iter().all(|v| v >= 0. && v <= u16::MAX as f32 && v.fract() == 0.)
            || right - left != span
            || bottom - top != span
        {
            return Err("invalid farm footprint");
        }
        let layout = FarmField { left, top, right, bottom, row_length: size + 1, tile_size: size as f32 };
        let variant = match source {
            Source::Placed(variant) => variant,
            _ => owner.complex.cloaked as i32,
        };
        let crops = Crops::read(world, graphic, variant, size)?;
        let terrain = &map.terrain;
        for y in top as u32..=bottom as u32 + 1 {
            for x in left as u32..=right as u32 + 1 {
                if !terrain.is_valid_point(x, y)
                    || terrain.point(x, y).normal.is_none()
                    || (x <= right as u32 && y <= bottom as u32 && !terrain.is_valid_tile(x, y))
                {
                    return Err("missing farm terrain");
                }
            }
        }
        let (mut surface, _) = Surface::ground(&layout, terrain, None);
        if let Some(heights) = &self.heights {
            if heights.ground.vertices.len() != layout.ground_counts().1 as usize
                || heights.crops.as_ref().is_some_and(|h| h.vertices.len() != layout.crop_counts(crops.rows).1 as usize)
            {
                return Err("invalid farm surface dimensions");
            }
            surface.restore_collision_heights(&heights.ground);
        }
        let mut field = Field {
            layout,
            crops,
            center: self.center,
            geometry: FarmGeometry::new(surface),
            sway: self.sway,
            sown: false,
        };
        let sow = match source {
            Source::Placed(_) => false,
            Source::Native => owner.complex.is_built,
            Source::Checkpoint => self.heights.as_ref().is_some_and(|h| h.crops.is_some()),
        };
        if sow {
            field.sow(terrain, self.heights.as_ref().and_then(|h| h.crops.as_ref()));
            if field.sway.frame.is_some() {
                let circle = SwayCircle::new(layout.tile_size, crops.radius);
                field.geometry.apply_sway(&circle, &field.sway, &layout);
            }
        }
        Ok(Some(Box::new(field)))
    }
}

impl Field {
    fn sow(&mut self, terrain: &crate::terrain::TerrainField, heights: Option<&crate::geom::farm::SurfaceHeights>) {
        let (mut surface, _) = Surface::crops(&self.layout, self.crops.rows, self.crops.height, terrain, None);
        if let Some(h) = heights {
            surface.restore_collision_heights(h);
        }
        self.geometry.replace_crops(surface);
        self.sown = true;
    }

    fn signature(&self) -> [u32; 6] {
        let c = self.crops;
        [
            self.layout.tile_size.to_bits(),
            c.rows,
            c.height.to_bits(),
            c.interval.to_bits(),
            c.radius.to_bits(),
            u32::from(c.loops),
        ]
    }

    pub(super) fn write(&self, file: &mut MemoryBuffer) -> fs::Result<()> {
        let f = self.layout;
        for v in [f.left, f.top, f.right, f.bottom] {
            file.write_f32(v)?;
        }
        for v in self.center {
            file.write_i32(v)?;
        }
        for word in self.signature() {
            file.write_u32(word)?;
        }
        file.write_f32(self.sway.phase)?;
        file.write_i32(self.sway.saved_frame())?;
        FarmHeights::write(file, Some(&self.geometry.heights()))
    }

    pub(super) fn read(
        file: &mut MemoryBuffer,
        world: &World,
        unit: UnitId,
        graphic: GraphicEffectId,
    ) -> fs::Result<Box<Self>> {
        let bounds = [file.read_f32()?, file.read_f32()?, file.read_f32()?, file.read_f32()?];
        let center = [file.read_i32()?, file.read_i32()?];
        let mut signature = [0; 6];
        for word in &mut signature {
            *word = file.read_u32()?;
        }
        let sway = Sway::from_saved(file.read_f32()?, file.read_i32()?).ok_or(Error::Failed)?;
        let heights = FarmHeights::read(file)?.ok_or(Error::Failed)?;
        let row = Record { bounds, center, sway, heights: Some(heights) };
        let field =
            row.build(world, unit, graphic, Source::Checkpoint).map_err(|_| Error::Failed)?.ok_or(Error::Failed)?;
        if field.signature() != signature {
            return Err(Error::Failed);
        }
        Ok(field)
    }

    /// The first drop site determines a new field's crop variant. Repair
    /// uses the saved variant instead, even if the site has since moved.
    pub(super) fn start(world: &mut World, unit: UnitId, graphic: GraphicEffectId) -> Option<Box<Self>> {
        let size = tile_size(world, unit)?;
        let actor = world.units().get(unit)?;
        let tile = actor.rts.tile_xy?;
        let complex = actor.unit.complex_unit?;
        let first = crate::units::uu_ffi::farm_drop_sites_in(world, world.units().key_of(complex)).first().copied();
        let site = world.units().get_by_handle(first).and_then(|s| world.units().get(s.unit.complex_unit?));
        let variant = crop_variant(site.map(|site| site.rts.tile_or_far().into()));
        let [x, y] = tile.map(|v| v as f32);
        let record = Record {
            bounds: [x, y, x + size as f32 - 1., y + size as f32 - 1.],
            center: center(tile, size),
            sway: Sway::default(),
            heights: None,
        };
        let field = record.build(world, unit, graphic, Source::Placed(variant)).ok()??;
        world.units_mut().get_mut(complex)?.complex.cloaked = variant as u32;
        Some(field)
    }

    pub(super) fn installed_on(&self, world: &World, unit: UnitId) -> Option<UnitId> {
        let id = world.units().get(unit)?.unit.complex_unit?;
        let pm = &world.units().get(id)?.physical_model;
        (pm.model.is_none()
            && pm.scale == self.layout.tile_size
            && self.geometry.owns(pm.built.as_ref()?)
            && pm.built.as_ref()?.volumes == self.geometry.model().volumes)
            .then_some(id)
    }

    pub(super) fn install(&self, world: &mut World, unit: UnitId) {
        let Some(owner) = world.units().get(unit).and_then(|u| u.unit.complex_unit) else { return };
        let Some(unit) = world.units_mut().get_mut(owner) else { return };
        let pm = &mut unit.physical_model;
        pm.model = None;
        pm.scale = self.layout.tile_size;
        pm.built = Some(self.geometry.model());
    }

    pub(super) fn end(self, world: &mut World, unit: UnitId) {
        self.geometry.end(world.units().key_of(unit), world);
    }
}

impl World {
    /// Only a complete turn also saves the field that owns these triangles.
    pub(crate) fn farm_models(&self) -> std::collections::BTreeSet<UnitId> {
        self.offline_projectiles
            .iter()
            .flat_map(|session| session.holders.values())
            .filter_map(|held| {
                let Attachment::Farm(Some(field)) = held.binding.attachment.as_ref()? else { return None };
                field.installed_on(self, held.attachment)
            })
            .collect()
    }

    /// Install the saved pose after ordinary unit models have been rebound.
    /// Rebinding must not advance the sway phase.
    pub(crate) fn install_offline_farms(&mut self) {
        let Some(session) = self.offline_projectiles.take() else { return };
        for held in session.holders.values() {
            if let Some(Attachment::Farm(Some(field))) = &held.binding.attachment {
                field.install(self, held.attachment);
            }
        }
        self.offline_projectiles = Some(session);
    }
}

pub(super) fn step(
    slot: &mut Option<Box<Field>>,
    world: &mut World,
    unit: UnitId,
    graphic: GraphicEffectId,
    time: f32,
) {
    let Some(actor) = world.units().get(unit) else { return };
    let built = actor.unit.complex_unit.and_then(|id| world.units().get(id)).is_some_and(|u| u.complex.is_built);
    if let Some(tile) = actor.rts.tile_xy {
        if slot.as_deref().is_none_or(|f| center(tile, f.layout.row_length - 1) != f.center) {
            if let Some(new) = Field::start(world, unit, graphic) {
                *slot = Some(new);
            }
        }
    }
    let Some(field) = slot.as_mut() else { return };
    let circle = world
        .shared
        .effect_resources()
        .farm_sway
        .get_or_init(|| SwayCircle::new(field.layout.tile_size, field.crops.radius));
    if built && !field.sown {
        let Some(map) = world.map() else { return };
        field.sow(&map.terrain, None);
    }
    if built && !field.crops.loops {
        field.geometry.sway(circle, &mut field.sway, time / field.crops.interval, &field.layout);
    }
    field.install(world, unit);
}
