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
use crate::{
    ids::{ClassId, PlayerId},
    wide_text::WideText,
    world::{
        stats_fields::EeUnitsUnitClassUpgradeFields as Fields, unit_class_fields::GraphicObjectHandle, UnitClassUpgrade,
    },
    World,
};
use std::collections::BTreeMap;

const MAGIC: &[u8; 5] = b"EEUP\x01";
const WITH_MODELS: &[u8; 5] = b"EEUP\x02";
const MAX_CLASSES: usize = u16::MAX as usize + 1;

type Seats = Vec<(PlayerId, Vec<u32>)>;
type Definition = Option<(ClassId, u32)>;

fn tables(world: &World) -> Result<(Seats, Vec<u64>), &'static str> {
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
            let index = if handle == 0 {
                0
            } else {
                *indices.entry(handle).or_insert_with(|| {
                    handles.push(handle);
                    handles.len() as u32
                })
            };
            slots.push(index);
        }
        seats.push((id, slots));
    }
    Ok((seats, handles))
}

fn installed(world: &World, handle: u64) -> Result<(&UnitClassUpgrade, Definition), &'static str> {
    let upgrade = world.upgrade(handle).ok_or("missing installed upgrade")?;
    if upgrade.pending_media.is_some() || upgrade.pending_buttons.is_some() {
        return Err("unfinished upgrade media load");
    }
    let base = match upgrade.class_id() {
        Some(id) => Some((id, world.class(id).ok_or("missing upgrade definition")?.fields.mUnitType)),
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
fn model_slots(world: &World) -> BTreeMap<usize, usize> {
    let mut slots = BTreeMap::new();
    for (index, &handle) in world.data().media.iter().enumerate() {
        if handle != 0 {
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
        slots: &BTreeMap<usize, usize>,
        prepared: GraphicObjectHandle,
    ) -> Result<GraphicObjectHandle, &'static str> {
        match *self {
            Self::Prepared => Ok(prepared),
            Self::Empty => Ok(GraphicObjectHandle::NONE),
            Self::Graphic { slot, media } => {
                let model = GraphicObjectHandle::from_media_index(world.data(), slot);
                if slots.get(&model.raw()).copied() != Some(slot as usize)
                    || world.shared.graphics.fields(model.raw() as u64).map(|r| r.mMediaIndex) != Some(media)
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
            out.extend(kind.to_le_bytes());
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
        let model = upgrade.links.mModel;
        models.push(u8::from(!model.is_null()));
        if !model.is_null() {
            let slot = slots.get(&model.raw()).and_then(|&i| u32::try_from(i).ok()).ok_or("unlisted upgrade model")?;
            let media =
                world.shared.graphics.fields(upgrade.model_handle()).ok_or("missing upgrade model")?.mMediaIndex;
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
            Some((ClassId::new(u16::from_le_bytes(input.read()?)), u32::from_le_bytes(input.read()?)))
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
        models.push(row.model.bind(world, &slots, upgrade.links.mModel)?);
    }
    for ((handle, row), model) in handles.into_iter().zip(rows).zip(models) {
        let upgrade = world.upgrade_mut(handle).expect("validated installed upgrade");
        upgrade.links.mModel = model;
        upgrade.levels = row.levels;
        upgrade.total_cost = row.total_cost;
        *upgrade.name_mut() = row.name.map_or_else(WideText::null, WideText::from_bytes);
        upgrade.fields = Fields {
            mMediaCount: upgrade.fields.mMediaCount,
            mButtonLoadCount: upgrade.fields.mButtonLoadCount,
            ..row.stats
        };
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
            for value in fields.mArmor {
                out.extend(value.to_le_bytes());
            }
            $(out.extend(fields.$integer.to_le_bytes());)+
            out.extend(fields.mTerrainMask.to_le_bytes());
            for value in fields.mAreaEffectTemplates.into_iter().chain(fields.mGatherTimes) {
                out.extend(value.to_le_bytes());
            }
            $(out.push(fields.$flag.into());)+
        }

        fn read_stats(input: &mut Reader<'_>) -> Result<Fields, &'static str> {
            Ok(Fields {
                $($float: f32::from_le_bytes(input.read()?),)+
                mArmor: {
                    let mut armor = [0.; 6];
                    for value in &mut armor {
                        *value = f32::from_le_bytes(input.read()?);
                    }
                    armor
                },
                $($integer: i32::from_le_bytes(input.read()?),)+
                mTerrainMask: u32::from_le_bytes(input.read()?),
                mAreaEffectTemplates: integers(input)?,
                mGatherTimes: integers(input)?,
                $($flag: flag(input)?,)+
                mMediaCount: 0,
                mButtonLoadCount: 0,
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
    floats: mAreaEffectScale, mConversionResistance, mConversionRate, mCostScale, mBuildTimeScale,
        mScale, mRange, mAreaEffect, mLineOfSight, mAcceleration, mMaxVelocity, mAngularAcceleration,
        mMaxAngularVelocity, mTurretMaxAngularVelocity, mBC, mLaunchSpeed, mInverseAcceleration,
        mInverseAngularAcceleration, mInverseMaxAngularVelocity, mInverseMaxVelocity,
        mInverseTurretMaxAngularVelocity, mAttack, mLeadership, mCameraFocus;
    integers: mWonderUnitSet, mPowerRegeneration, mFlightTime, mWorkRate, mReloadTime, mMaxObjectCarry,
        mRepairRate, mMaxHitPoints, mPower, mCarryAmount, mHealingPoints, mRegeneration;
    flags: mCanFireOverWalls, mBuildsOnElevation, mConvertsBuildings, mConvertsPriests, mIsInitialized;
}
