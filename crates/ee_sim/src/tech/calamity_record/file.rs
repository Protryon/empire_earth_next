//! The numbers of a calamity in a saved game, and their checksum.

use super::*;

/// `Reset`'s numbers (the C++ releases the units and sounds, clears the class, the effect generations and the effect
/// handle).
pub fn reset(f: &mut EeCalamityFields) {
    f.epicenter_factor = 1.0;
    f.has_target_location = false;
    f.has_target_unit = false;
    f.originating_unit_id = !0;
    f.time_alive = 0.0;
    f.target_unit_id = !0;
    f.discrete_update_time = 0.0;
    f.initialized = false;
    f.int_place_holder1 = 0;
    f.time_elapsed_since_last_update = 0.0;
    f.int_place_holder2 = 0;
    f.bool_place_holder1 = false;
    f.bool_place_holder2 = false;
    f.height = 0.0;
    f.player_number = 0;
    f.float_place_holder1 = 0.0;
    f.float_place_holder2 = 0.0;
}

/// A float's bits as the C++'s `*reinterpret_cast<int32_t*>` read them, widened to `long`.
fn bits(value: f32) -> i32 {
    value.to_bits() as i32 as i32
}

/// `GetOutOfSynchChecksum`: the target location's and the float members' bit patterns, the tile, ids, placeholders,
/// player and flags, summed as the C++'s `long` (wrapping; the tile's `unsigned long`s converted).
pub fn checksum(f: &EeCalamityFields, target: [f32; 3], tile: [u32; 2]) -> i32 {
    let flags = [f.bool_place_holder1, f.bool_place_holder2, f.initialized, f.has_target_location, f.has_target_unit];
    let mut sum = bits(target[0]).wrapping_add(bits(target[1]));
    let mut rest = bits(target[2])
        .wrapping_add(tile[0] as i32)
        .wrapping_add(tile[1] as i32)
        .wrapping_add(f.int_place_holder1)
        .wrapping_add(f.int_place_holder2)
        .wrapping_add(f.target_unit_id as i32)
        .wrapping_add(f.originating_unit_id as i32)
        .wrapping_add(f.player_number as i32);
    for flag in flags {
        rest = rest.wrapping_add(flag as i32);
    }
    sum = sum.wrapping_add(rest);
    for value in [
        f.float_place_holder1,
        f.float_place_holder2,
        f.height,
        f.discrete_update_time,
        f.time_elapsed_since_last_update,
    ] {
        sum = sum.wrapping_add(bits(value));
    }
    sum
}

/// Primitive file operations shared by calamities and area effects.
pub trait CalamityIo {
    fn read_ulong(&mut self, out: &mut u32) -> i32;
    fn read_long(&mut self, out: &mut i32) -> i32;
    fn read_f32(&mut self, out: &mut f32) -> i32;
    fn read_bool(&mut self, out: &mut bool) -> i32;
    fn write_ulong(&mut self, value: u32) -> i32;
    fn write_long(&mut self, value: i32) -> i32;
    fn write_f32(&mut self, value: f32) -> i32;
    fn write_bool(&mut self, value: bool) -> i32;
}

/// Linked records in a calamity save. Only a file with a live calamity implements these operations.
pub trait CalamityFile: CalamityIo {
    fn rectangle(&mut self) -> i32;
    fn target_location(&mut self) -> i32;
    fn shake_location(&mut self) -> i32;
    fn effect_generation(&mut self) -> i32;
    fn class(&mut self) -> i32;
    fn tile_x(&mut self) -> i32;
    fn tile_y(&mut self) -> i32;
    fn effect_handle(&mut self) -> i32;
    fn target_id(&mut self, sim_world: &crate::World) -> u32;
    fn caster_id(&mut self, sim_world: &crate::World) -> u32;
}

pub(crate) fn read_ulong<H: CalamityIo>(h: &mut H, field: &mut u32) -> i32 {
    h.read_ulong(field)
}

pub(crate) fn read_long<H: CalamityIo>(h: &mut H, field: &mut i32) -> i32 {
    h.read_long(field)
}

pub(crate) fn read_f32<H: CalamityIo>(h: &mut H, field: &mut f32) -> i32 {
    h.read_f32(field)
}

pub(crate) fn read_bool<H: CalamityIo>(h: &mut H, field: &mut bool) -> i32 {
    h.read_bool(field)
}

pub(crate) fn write_ulong<H: CalamityIo>(h: &mut H, value: u32) -> i32 {
    h.write_ulong(value)
}

pub(crate) fn write_long<H: CalamityIo>(h: &mut H, value: i32) -> i32 {
    h.write_long(value)
}

pub(crate) fn write_f32<H: CalamityIo>(h: &mut H, value: f32) -> i32 {
    h.write_f32(value)
}

pub(crate) fn write_bool<H: CalamityIo>(h: &mut H, value: bool) -> i32 {
    h.write_bool(value)
}

fn check(result: i32) -> Result<(), i32> {
    if result == 0 {
        Ok(())
    } else {
        Err(result)
    }
}

fn header(file: &mut impl CalamityFile) -> Result<(), i32> {
    check(file.rectangle())?;
    check(file.target_location())?;
    check(file.shake_location())?;
    check(file.effect_generation())
}

fn tile_and_effect(file: &mut impl CalamityFile) -> Result<(), i32> {
    check(file.tile_x())?;
    check(file.tile_y())?;
    check(file.effect_handle())
}

pub fn load(file: &mut impl CalamityFile, f: &mut EeCalamityFields) -> i32 {
    load_fields(file, f).err().unwrap_or(0)
}

pub(super) fn load_fields(file: &mut impl CalamityFile, f: &mut EeCalamityFields) -> Result<(), i32> {
    header(file)?;
    check(file.read_ulong(&mut f.target_unit_id))?;
    check(file.class())?;
    check(file.read_f32(&mut f.epicenter_factor))?;
    check(file.read_f32(&mut f.float_place_holder1))?;
    check(file.read_f32(&mut f.float_place_holder2))?;
    check(file.read_f32(&mut f.height))?;
    check(file.read_long(&mut f.int_place_holder1))?;
    check(file.read_long(&mut f.int_place_holder2))?;
    check(file.read_f32(&mut f.time_alive))?;
    check(file.read_ulong(&mut f.originating_unit_id))?;
    check(file.read_ulong(&mut f.player_number))?;
    check(file.read_f32(&mut f.discrete_update_time))?;
    check(file.read_f32(&mut f.time_elapsed_since_last_update))?;
    tile_and_effect(file)?;
    check(file.read_bool(&mut f.bool_place_holder1))?;
    check(file.read_bool(&mut f.bool_place_holder2))?;
    check(file.read_bool(&mut f.initialized))?;
    check(file.read_bool(&mut f.has_target_location))?;
    check(file.read_bool(&mut f.has_target_unit))
}

pub fn save(file: &mut impl CalamityFile, f: &EeCalamityFields, sim_world: &crate::World) -> i32 {
    save_fields(file, f, sim_world).err().unwrap_or(0)
}

pub(super) fn save_fields(
    file: &mut impl CalamityFile,
    f: &EeCalamityFields,
    sim_world: &crate::World,
) -> Result<(), i32> {
    header(file)?;
    let target = file.target_id(sim_world);
    check(file.write_ulong(target))?;
    check(file.class())?;
    check(file.write_f32(f.epicenter_factor))?;
    check(file.write_f32(f.float_place_holder1))?;
    check(file.write_f32(f.float_place_holder2))?;
    check(file.write_f32(f.height))?;
    check(file.write_long(f.int_place_holder1))?;
    check(file.write_long(f.int_place_holder2))?;
    check(file.write_f32(f.time_alive))?;
    let caster = file.caster_id(sim_world);
    check(file.write_ulong(caster))?;
    check(file.write_ulong(f.player_number))?;
    check(file.write_f32(f.discrete_update_time))?;
    check(file.write_f32(f.time_elapsed_since_last_update))?;
    tile_and_effect(file)?;
    check(file.write_bool(f.bool_place_holder1))?;
    check(file.write_bool(f.bool_place_holder2))?;
    check(file.write_bool(f.initialized))?;
    check(file.write_bool(f.has_target_location))?;
    check(file.write_bool(f.has_target_unit))
}
