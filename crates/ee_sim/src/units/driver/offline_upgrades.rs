//! Optional full match section for per-player class upgrades. Fixed class
//! definitions and media belong to the destination. Restore after installing
//! civilizations and research, before binding unit stats and health.
//!
//! Each seat lists one-based record numbers in table order, with zero for
//! empty slots. Number by first use, including shared records across seats.
//! This preserves aliasing without encoding process-local stats handles.
//! EEUP v2 appends the model for each unique record. The class default may
//! differ from the player's researched model, whose frames drive animation.
use super::sections::{put_bytes, Reader};
use crate::ids::{AreaEffectId, GraphicObjectHandle};
use crate::{
    ids::{ClassId, PlayerId, StatsHandle},
    wide_text::WideText,
    world::{stats_fields::EeUnitsUnitClassUpgradeFields as Fields, UnitClassUpgrade},
    World,
};
use std::collections::BTreeMap;

const MAGIC: &[u8; 5] = b"EEUP\x01";
const WITH_MODELS: &[u8; 5] = b"EEUP\x02";
const MAX_CLASSES: usize = u16::MAX as usize + 1;

type Seats = Vec<(PlayerId, Vec<u32>)>;
type Definition = Option<(ClassId, ClassId)>;

fn tables(world: &World) -> Result<(Seats, Vec<StatsHandle>), &'static str> {
    let mut indices = BTreeMap::new();
    let mut handles = Vec::new();
    let mut seats = Vec::new();
    for (id, player) in world.players() {
        let table = &player.objects.upgrades;
        if table.len() > MAX_CLASSES {
            return Err("oversized upgrade table");
        }
        let mut slots = Vec::with_capacity(table.len());
        for &handle in table {
            let index = handle.map_or(0, |handle| {
                *indices.entry(handle).or_insert_with(|| {
                    handles.push(handle);
                    handles.len() as u32
                })
            });
            slots.push(index);
        }
        seats.push((id, slots));
    }
    Ok((seats, handles))
}

fn installed(world: &World, handle: StatsHandle) -> Result<(&UnitClassUpgrade, Definition), &'static str> {
    let upgrade = world.upgrade(handle).ok_or("missing installed upgrade")?;
    let base = match upgrade.class_id() {
        Some(id) => Some((id, world.class(id).ok_or("missing upgrade definition")?.fields.unit_type)),
        None => None,
    };
    Ok((upgrade, base))
}

fn check_levels(levels: &[i32; 16]) -> Result<(), &'static str> {
    if levels.iter().any(|&level| level < 1) {
        return Err("invalid upgrade improvement level");
    }
    Ok(())
}

// When several slots name the same graphic, the first is canonical.
// Checking this on both ends also rejects a destination that collapses
// distinct models with the same media ID onto a single handle.
fn model_slots(world: &World) -> BTreeMap<GraphicObjectHandle, usize> {
    let mut slots = BTreeMap::new();
    for (index, &handle) in world.data().media.iter().enumerate() {
        if let Some(handle) = GraphicObjectHandle::from_raw(handle) {
            slots.entry(handle).or_insert(index);
        }
    }
    slots
}

enum Model {
    Prepared, // v1 kept the destination's model
    Empty,
    Graphic { slot: u32, media: i32 },
}

impl Model {
    fn read(input: &mut Reader<'_>) -> Result<Self, &'static str> {
        if !flag(input)? {
            return Ok(Self::Empty);
        }
        let slot = u32::from_le_bytes(input.read()?);
        let media = i32::from_le_bytes(input.read()?);
        if media == 0 {
            return Err("invalid upgrade model");
        }
        Ok(Self::Graphic { slot, media })
    }

    fn bind(
        &self,
        world: &World,
        slots: &BTreeMap<GraphicObjectHandle, usize>,
        prepared: Option<GraphicObjectHandle>,
    ) -> Result<Option<GraphicObjectHandle>, &'static str> {
        match *self {
            Self::Prepared => Ok(prepared),
            Self::Empty => Ok(None),
            Self::Graphic { slot, media } => {
                let model = GraphicObjectHandle::from_media_index(world.data(), slot);
                if model.and_then(|handle| slots.get(&handle).copied()) != Some(slot as usize)
                    || world.graphics().fields(model).map(|r| r.media_index) != Some(media)
                {
                    return Err("upgrade model mismatch");
                }
                Ok(model)
            }
        }
    }
}

pub(super) fn capture(world: &World) -> Result<Vec<u8>, &'static str> {
    let (seats, handles) = tables(world)?;
    if seats.iter().all(|(_, slots)| slots.is_empty()) {
        return Ok(Vec::new());
    }
    let mut out = WITH_MODELS.to_vec();
    out.push(seats.len() as u8);
    for (id, slots) in seats {
        out.push(id.raw());
        out.extend((slots.len() as u32).to_le_bytes());
        for index in slots {
            out.extend(index.to_le_bytes());
        }
    }
    let slots = model_slots(world);
    let mut models = Vec::new();
    for handle in handles {
        let (upgrade, base) = installed(world, handle)?;
        out.push(u8::from(base.is_some()));
        if let Some((id, kind)) = base {
            out.extend(id.raw().to_le_bytes());
            out.extend(u32::from(kind.raw()).to_le_bytes());
        }
        check_levels(&upgrade.levels)?;
        for level in upgrade.levels {
            out.extend(level.to_le_bytes());
        }
        out.extend(upgrade.total_cost.to_le_bytes());
        out.push(u8::from(!upgrade.name().is_null()));
        if !upgrade.name().is_null() {
            put_bytes(&mut out, upgrade.name().bytes())?;
        }
        write_stats(&mut out, &upgrade.fields);
        let model = upgrade.links.model;
        models.push(u8::from(model.is_some()));
        if let Some(model) = model {
            let slot = slots.get(&model).and_then(|&i| u32::try_from(i).ok()).ok_or("unlisted upgrade model")?;
            let media = world.graphics().fields(model).ok_or("missing upgrade model")?.media_index;
            if media == 0 {
                return Err("invalid upgrade model");
            }
            models.extend(slot.to_le_bytes());
            models.extend(media.to_le_bytes());
        }
    }
    out.extend(models);
    Ok(out)
}

struct Row<'a> {
    model: Model,
    base: Definition,
    levels: [i32; 16],
    total_cost: i32,
    name: Option<&'a [u8]>,
    stats: Fields,
}

fn flag(input: &mut Reader<'_>) -> Result<bool, &'static str> {
    match input.read()? {
        [0] => Ok(false),
        [1] => Ok(true),
        _ => Err("invalid upgrade flag"),
    }
}

fn decode(bytes: &[u8]) -> Result<(Seats, Vec<Row<'_>>), &'static str> {
    let with_models = bytes.starts_with(WITH_MODELS);
    let header = if with_models { WITH_MODELS } else { MAGIC };
    let mut input = Reader(bytes.strip_prefix(header).ok_or("invalid upgrade archive")?);
    let [count] = input.read()?;
    let mut seats = Vec::new();
    let mut records = 0u32;
    let mut previous = None;
    for _ in 0..count {
        let [seat] = input.read()?;
        let id = PlayerId::new(seat).ok_or("invalid upgrade seat")?;
        if previous.is_some_and(|prior| prior >= id) {
            return Err("unordered upgrade seats");
        }
        previous = Some(id);
        let len = u32::from_le_bytes(input.read()?) as usize;
        if len > MAX_CLASSES || len > input.0.len() / 4 {
            return Err("invalid upgrade table length");
        }
        let mut slots = Vec::with_capacity(len);
        for _ in 0..len {
            let index = u32::from_le_bytes(input.read()?);
            if index > records + 1 {
                return Err("invalid upgrade record reference");
            }
            records = records.max(index);
            slots.push(index);
        }
        seats.push((id, slots));
    }
    if seats.iter().all(|(_, slots)| slots.is_empty()) {
        return Err("empty upgrade tables");
    }
    let mut rows = Vec::new();
    for _ in 0..records {
        let base = if flag(&mut input)? {
            let id = ClassId::new(u16::from_le_bytes(input.read()?));
            let kind = ClassId::from_record(i32::from_le_bytes(input.read()?)).ok_or("invalid upgrade unit type")?;
            Some((id, kind))
        } else {
            None
        };
        let mut levels = [0; 16];
        for level in &mut levels {
            *level = i32::from_le_bytes(input.read()?);
        }
        check_levels(&levels)?;
        let total_cost = i32::from_le_bytes(input.read()?);
        let name = if flag(&mut input)? {
            let name = input.bytes()?;
            if name.contains(&0) {
                return Err("embedded nul in upgrade name");
            }
            Some(name)
        } else {
            None
        };
        let stats = read_stats(&mut input)?;
        rows.push(Row { base, levels, total_cost, name, stats, model: Model::Prepared });
    }
    if with_models {
        for row in &mut rows {
            row.model = Model::read(&mut input)?;
        }
    }
    if !input.0.is_empty() {
        return Err("trailing upgrade bytes");
    }
    Ok((seats, rows))
}

pub(super) fn validate(bytes: &[u8]) -> Result<(), &'static str> {
    if bytes.is_empty() {
        return Ok(());
    }
    decode(bytes).map(|_| ())
}

pub(super) fn install(world: &mut World, bytes: &[u8]) -> Result<(), &'static str> {
    if bytes.is_empty() {
        return Ok(());
    }
    let (saved, rows) = decode(bytes)?;
    let (current, handles) = tables(world)?;
    if current != saved {
        return Err("upgrade table bindings differ");
    }
    // Check every seat and class before modifying even the first record.
    let slots = model_slots(world);
    let mut models = Vec::with_capacity(handles.len());
    for (&handle, row) in handles.iter().zip(&rows) {
        let (upgrade, base) = installed(world, handle)?;
        if base != row.base {
            return Err("upgrade definition differs");
        }
        models.push(row.model.bind(world, &slots, upgrade.links.model)?);
    }
    for ((handle, row), model) in handles.into_iter().zip(rows).zip(models) {
        let upgrade = world.upgrade_mut(handle).expect("validated installed upgrade");
        upgrade.links.model = model;
        upgrade.levels = row.levels;
        upgrade.total_cost = row.total_cost;
        *upgrade.name_mut() = row.name.map_or_else(WideText::null, WideText::from_bytes);
        upgrade.fields = row.stats;
    }
    Ok(())
}

// Keep the write and read order in one list. The exhaustive initializer
// requires a decision about each new field. Reciprocals may be infinite,
// and rounding or recomputing them would change the simulation.
macro_rules! stats_codec {
    (floats: $($float:ident),+; integers: $($integer:ident),+; flags: $($flag:ident),+;) => {
        fn write_stats(out: &mut Vec<u8>, fields: &Fields) {
            $(out.extend(fields.$float.to_le_bytes());)+
            for value in fields.armor {
                out.extend(value.to_le_bytes());
            }
            $(out.extend(fields.$integer.to_le_bytes());)+
            out.extend(fields.terrain_mask.to_le_bytes());
            for value in fields.area_effect_templates.map(AreaEffectId::raw).into_iter().chain(fields.gather_times) {
                out.extend(value.to_le_bytes());
            }
            $(out.push(fields.$flag.into());)+
        }

        fn read_stats(input: &mut Reader<'_>) -> Result<Fields, &'static str> {
            Ok(Fields {
                $($float: f32::from_le_bytes(input.read()?),)+
                armor: {
                    let mut armor = [0.; 6];
                    for value in &mut armor {
                        *value = f32::from_le_bytes(input.read()?);
                    }
                    armor
                },
                $($integer: i32::from_le_bytes(input.read()?),)+
                terrain_mask: u32::from_le_bytes(input.read()?),
                area_effect_templates: integers(input)?.map(AreaEffectId::new),
                gather_times: integers(input)?,
                $($flag: flag(input)?,)+
            })
        }
    }
}

fn integers<const N: usize>(input: &mut Reader<'_>) -> Result<[i32; N], &'static str> {
    let mut values = [0; N];
    for value in &mut values {
        *value = i32::from_le_bytes(input.read()?);
    }
    Ok(values)
}

stats_codec! {
    floats: area_effect_scale, conversion_resistance, conversion_rate, cost_scale, build_time_scale,
        scale, range, area_effect, line_of_sight, acceleration, max_velocity, angular_acceleration,
        max_angular_velocity, turret_max_angular_velocity, bc, launch_speed, inverse_acceleration,
        inverse_angular_acceleration, inverse_max_angular_velocity, inverse_max_velocity,
        inverse_turret_max_angular_velocity, attack, leadership, camera_focus;
    integers: wonder_unit_set, power_regeneration, flight_time, work_rate, reload_time, max_object_carry,
        repair_rate, max_hit_points, power, carry_amount, healing_points, regeneration;
    flags: can_fire_over_walls, builds_on_elevation, converts_buildings, converts_priests, is_initialized;
}
