//! Standalone checkpoints resume a live controller between turns. Keep
//! deadlines absolute and retain initialized rules which native load takes
//! from the current database. The roster owns the seat and population data.
use super::{EeCpFields, Prim, SaveFile, OK};
use crate::ids::ClassId;
use crate::units::save_prim::{NativeFields, Primitive, SaveIo};

// Reuse the native field order, with the remaining live scalars appended.
// Keep center membership, danger zones and kill-list ownership separate.
macro_rules! fields {
    ($visit:ident, $($args:tt)*) => {
        seg_a!($visit, $($args)*);
        seg_b!($visit, $($args)*);
        seg_c!($visit, $($args)*);
        seg_d!($visit, $($args)*);
        seg_e!($visit, $($args)*);
        seg_f!($visit, $($args)*);
        seg_g!($visit, $($args)*);
        seg_h!($visit, $($args)*);
        seg_i!($visit, $($args)*);
        $visit!($($args)*;
            next_attack_time, next_expansion_time, last_damaged_time, is_enable_time_set, regroup_pending,
            epoch_catch_up_easy, epoch_catch_up_hard, epoch_catch_up_deathmatch, tower_spacing,
            dm_attack_frequency_modifier_easy, dm_attack_frequency_modifier_medium, dm_attack_frequency_modifier_hard,
            dm_initial_attack_modifier_easy, dm_initial_attack_modifier_medium, dm_initial_attack_modifier_hard,
            lcc4, lcc8, lccc, lcd0, lcd4, seed, ld48, ld4c, ld50, ld54,
            epoch_catch_up_min, epoch_catch_up_max, anti_air_max, tower_max, extra_resources,
            town_center_upgrade_timer, units_per_anti_air_building, units_per_tower, capitol_upgrade_timer,
            island_expansion_timer_easy, island_expansion_timer_medium, island_expansion_timer_hard, lf24,
            replace_on_load,
        );
    };
}

macro_rules! copy {
    ($to:ident, $from:ident; $($name:ident,)*) => {
        $($to.$name = $from.$name;)*
    };
}

#[derive(Default)]
struct Bytes(Vec<u8>);

impl SaveIo for Bytes {
    fn transfer(&mut self, field: Primitive<'_>) -> ee_base::fs::Result<()> {
        match field {
            Primitive::WriteU32(v) => self.0.extend(v.to_le_bytes()),
            Primitive::WriteI32(v) => self.0.extend(v.to_le_bytes()),
            Primitive::WriteF32(v) if v.is_finite() => self.0.extend(v.to_le_bytes()),
            Primitive::WriteBool(v) => self.0.push(v.into()),
            _ => return Err(ee_base::fs::Error::Failed),
        }
        Ok(())
    }
}

pub(crate) fn encode(live: &EeCpFields) -> Result<Vec<u8>, &'static str> {
    if live.lists.as_ref().is_some_and(|l| !l.kill.is_empty()) {
        return Err("pending AI unit removals");
    }
    // Three roster fields also occur in the native stream. Reserve their
    // positions as zero, so there is only one source of each value.
    let mut snapshot = EeCpFields::default();
    fields!(copy, snapshot, live);
    snapshot.difficulty = 0;
    snapshot.is_started = false;
    snapshot.active = false;
    let mut bytes = Bytes::default();
    let file = &mut SaveFile::new(&mut bytes);
    let mut status = OK;
    fields!(save_fields, file, status, snapshot);
    if status != OK {
        return Err("invalid AI controller fields");
    }
    let history = live.lists.as_deref().map_or(&[][..], |l| l.history.as_slice());
    if history.is_empty() && bytes.0.iter().all(|&v| v == 0) {
        return Ok(Vec::new());
    }
    for &(unit, epoch) in history {
        bytes.0.extend(u32::from(unit.raw()).to_le_bytes());
        bytes.0.extend(epoch.to_le_bytes());
    }
    Ok(bytes.0)
}

pub(crate) fn decode(bytes: &[u8]) -> Result<Box<EeCpFields>, &'static str> {
    let mut input = NativeFields(bytes);
    let file = &mut SaveFile::new(&mut input);
    let mut status = OK;
    let mut snapshot = Box::new(EeCpFields { lists: Some(Default::default()), ..Default::default() });
    fields!(load_fields, file, status, snapshot);
    if status != OK {
        return Err("invalid AI controller fields");
    }
    while !input.0.is_empty() {
        let unit_type = ClassId::from_record(input.number()?.cast_signed()).ok_or("invalid AI controller fields")?;
        snapshot.lists_mut().history.push((unit_type, input.number()? as i32));
    }
    // Also checks finite floats, the reserved positions and empty blocks.
    if encode(&snapshot)? != bytes {
        return Err("noncanonical AI controller fields");
    }
    Ok(snapshot)
}

pub(crate) fn apply(live: &mut EeCpFields, saved: &EeCpFields) {
    let (difficulty, started, active) = (live.difficulty, live.is_started, live.active);
    fields!(copy, live, saved);
    (live.difficulty, live.is_started, live.active) = (difficulty, started, active);
    live.lists_mut().history.clone_from(&saved.lists().history);
}
