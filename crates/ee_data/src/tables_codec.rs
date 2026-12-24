//! Safe little-endian binary record codec for `tables.rs` `Db*` structs (zero `unsafe`).

use crate::tables::*;

pub(crate) struct LeReader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> LeReader<'a> {
    pub(crate) fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }
    fn align(&mut self, a: usize) {
        let rem = self.pos % a;
        if rem != 0 {
            self.pos += a - rem;
        }
    }
    fn take<const N: usize>(&mut self) -> [u8; N] {
        let end = self.pos + N;
        let mut buf = [0u8; N];
        if end <= self.bytes.len() {
            buf.copy_from_slice(&self.bytes[self.pos..end]);
        } else if self.pos < self.bytes.len() {
            let avail = self.bytes.len() - self.pos;
            buf[..avail].copy_from_slice(&self.bytes[self.pos..]);
        }
        self.pos = end;
        buf
    }
    pub(crate) fn read<T: LeCodec>(&mut self) -> T {
        self.align(T::ALIGN);
        T::read_le(self)
    }
}

pub(crate) struct LeWriter {
    buf: Vec<u8>,
}

impl LeWriter {
    pub(crate) fn new(cap: usize) -> Self {
        Self { buf: Vec::with_capacity(cap) }
    }
    fn align(&mut self, a: usize) {
        let rem = self.buf.len() % a;
        if rem != 0 {
            self.buf.resize(self.buf.len() + (a - rem), 0);
        }
    }
    pub(crate) fn write<T: LeCodec>(&mut self, v: &T) {
        self.align(T::ALIGN);
        v.write_le(self);
    }
    pub(crate) fn finish(mut self, size: usize) -> Vec<u8> {
        debug_assert!(self.buf.len() <= size);
        self.buf.resize(size, 0);
        self.buf
    }
}

pub(crate) trait LeCodec: Sized {
    const ALIGN: usize;
    fn read_le(r: &mut LeReader<'_>) -> Self;
    fn write_le(&self, w: &mut LeWriter);
    fn zeroed_le() -> Self;
}

impl LeCodec for u8 {
    const ALIGN: usize = 1;
    fn read_le(r: &mut LeReader<'_>) -> Self {
        u8::from_le_bytes(r.take::<1>())
    }
    fn write_le(&self, w: &mut LeWriter) {
        w.buf.extend_from_slice(&self.to_le_bytes());
    }
    fn zeroed_le() -> Self {
        0
    }
}
impl LeCodec for i8 {
    const ALIGN: usize = 1;
    fn read_le(r: &mut LeReader<'_>) -> Self {
        i8::from_le_bytes(r.take::<1>())
    }
    fn write_le(&self, w: &mut LeWriter) {
        w.buf.extend_from_slice(&self.to_le_bytes());
    }
    fn zeroed_le() -> Self {
        0
    }
}
impl LeCodec for u16 {
    const ALIGN: usize = 2;
    fn read_le(r: &mut LeReader<'_>) -> Self {
        u16::from_le_bytes(r.take::<2>())
    }
    fn write_le(&self, w: &mut LeWriter) {
        w.buf.extend_from_slice(&self.to_le_bytes());
    }
    fn zeroed_le() -> Self {
        0
    }
}
impl LeCodec for i16 {
    const ALIGN: usize = 2;
    fn read_le(r: &mut LeReader<'_>) -> Self {
        i16::from_le_bytes(r.take::<2>())
    }
    fn write_le(&self, w: &mut LeWriter) {
        w.buf.extend_from_slice(&self.to_le_bytes());
    }
    fn zeroed_le() -> Self {
        0
    }
}
impl LeCodec for u32 {
    const ALIGN: usize = 4;
    fn read_le(r: &mut LeReader<'_>) -> Self {
        u32::from_le_bytes(r.take::<4>())
    }
    fn write_le(&self, w: &mut LeWriter) {
        w.buf.extend_from_slice(&self.to_le_bytes());
    }
    fn zeroed_le() -> Self {
        0
    }
}
impl LeCodec for i32 {
    const ALIGN: usize = 4;
    fn read_le(r: &mut LeReader<'_>) -> Self {
        i32::from_le_bytes(r.take::<4>())
    }
    fn write_le(&self, w: &mut LeWriter) {
        w.buf.extend_from_slice(&self.to_le_bytes());
    }
    fn zeroed_le() -> Self {
        0
    }
}
impl LeCodec for f32 {
    const ALIGN: usize = 4;
    fn read_le(r: &mut LeReader<'_>) -> Self {
        f32::from_le_bytes(r.take::<4>())
    }
    fn write_le(&self, w: &mut LeWriter) {
        w.buf.extend_from_slice(&self.to_le_bytes());
    }
    fn zeroed_le() -> Self {
        0.0
    }
}

impl<T: LeCodec, const N: usize> LeCodec for [T; N] {
    const ALIGN: usize = T::ALIGN;
    fn read_le(r: &mut LeReader<'_>) -> Self {
        core::array::from_fn(|_| T::read_le(r))
    }
    fn write_le(&self, w: &mut LeWriter) {
        for x in self {
            x.write_le(w);
        }
    }
    fn zeroed_le() -> Self {
        core::array::from_fn(|_| T::zeroed_le())
    }
}

macro_rules! impl_le_record {
    ($name:ident { $($field:ident),* $(,)? }) => {
        impl $name {
            /// The size of a record.
            pub const SIZE: usize = core::mem::size_of::<Self>();

            pub fn from_bytes(bytes: &[u8]) -> Self {
                let mut r = LeReader::new(bytes);
                Self { $($field: r.read(),)* }
            }
            pub fn zeroed() -> Self {
                Self { $($field: LeCodec::zeroed_le(),)* }
            }
            pub fn to_bytes(&self) -> Vec<u8> {
                let mut w = LeWriter::new(core::mem::size_of::<Self>());
                $(w.write(&self.$field);)*
                w.finish(core::mem::size_of::<Self>())
            }
        }
    };
}

impl_le_record!(DbAnimal {
    label,
    unused_database_id,
    animal_id,
    unit_type,
    min_herd_size,
    max_herd_size,
    breeds,
    min_birth_interval,
    max_birth_interval,
    has_leader,
    unused_flag1,
    unused_list_value1,
    unused_list_value2,
    unused_list_value3,
    unused_list_value4,
    unused_is_predator,
    unused_factor,
    min_hunt_interval,
    max_hunt_interval,
    min_roam_margin,
    max_roam_margin,
    min_graze_time,
    max_graze_time,
    unused_is_flightless,
    is_predator,
    unused_fights_back,
    has_parental_vengeance,
    has_group_attack,
    has_group_flee,
    newborn_growth,
    growth_step,
    grow_interval,
    herd_radius,
    min_rest_interval,
    max_rest_interval,
    unused_predator_flee_chance,
    min_follow_interval,
    max_follow_interval,
    media,
    sound1,
    sound2,
    sound3,
    _gapF4,
});

impl_le_record!(DbUnitBehavior {
    label,
    unused_database_id,
    index,
    can_move_freely,
    can_pursue_past_initial_contact_los,
    can_target_enemies,
    returns_to_initial_contact_location,
    can_flee,
    melee_can_move_freely,
    ranged_can_move_freely,
    _gap73,
});

impl_le_record!(DbToHit { label, unused_database_id, unused_index, percents });

impl_le_record!(DbStartingResources { label, unused_database_id, index, name_id, food, wood, stone, gold, iron });

impl_le_record!(DbUpgrade {
    label,
    attack_step,
    hit_points_step,
    speed_step,
    range_step,
    shock_armor_step,
    arrow_armor_step,
    pierce_armor_step,
    gun_armor_step,
    laser_armor_step,
    missile_armor_step,
    flight_time_step,
    leadership_step,
    area_effect_step,
    transport_step,
    attack_cost,
    hit_points_cost,
    speed_cost,
    range_cost,
    shock_armor_cost,
    arrow_armor_cost,
    pierce_armor_cost,
    gun_armor_cost,
    laser_armor_cost,
    missile_armor_cost,
    flight_time_cost,
    leadership_cost,
    repair_cost,
    area_effect_cost,
    transport_cost,
    max_level,
    unused1,
    index,
    unused2,
    unused3,
    has_repair_step,
});

impl_le_record!(DbColor {
    label,
    unused_database_id,
    unused_index,
    color_red,
    color_green,
    color_blue,
    color2_red,
    color2_green,
    color2_blue,
    color4_red,
    color4_green,
    color4_blue,
    _gap90,
});

impl_le_record!(DbAiTargeting {
    label,
    unused_database_id,
    unused_index,
    attacker_bonus,
    unused_weight,
    in_range_bonus,
    faster_target_bonus,
    stronger_target_bonus,
    preferred_unit_type,
    to_hit_weight,
    proximity_weight,
    immobile_target_bonus,
    unused1,
    unused2,
    unused3,
    max_value,
});

impl_le_record!(DbTerrainType {
    label,
    unused_database_id,
    id,
    first_color,
    last_color,
    name_id,
    unused_palette_index,
    is_in_editor,
});

impl_le_record!(DbGameVariant {
    label,
    unused_database_id,
    index,
    factor0,
    set0,
    factor1,
    set1,
    factor2,
    set2,
    factor3,
    set3,
    factor4,
    set4,
    factor5,
    set5,
    factor6,
    set6,
    factor7,
    set7,
    factor8,
    set8,
    factor9,
    set9,
    deposit_factor,
    epoch_cost_factor,
    work_time_factor,
    morale_bonus,
    name_id,
    first_epoch_cost_factor,
    second_epoch_cost_factor,
    cost_set_factor,
    cost_set,
    earthquake_damage_factor,
    unused1,
    unused2,
    unused3,
    unused4,
    unused5,
    unused6,
    unused7,
    unused8,
    unused9,
    unused10,
    selectable,
    unused11,
});

impl_le_record!(DbTerrain {
    name,
    id,
    texture_id,
    name_id,
    texture_tile_coverage,
    terrain_type,
    columns,
    rows,
    is_water,
    has_alpha,
    is_in_editor,
    color_type,
    first,
    last,
    ambient_unit_chance,
    water_animation_period,
    water_depth,
    red,
    green,
    blue,
    _gapBC,
    is_ambients_only,
});

impl_le_record!(DbCliffTerrain { name, index, first_terrain, last_terrain, unused_value, unused_flag });

impl_le_record!(DbButton { label, file_name, id, row, column, position, hot_key });

impl_le_record!(DbDamageTable { label, unused_database_id, unused_index, damage });

impl_le_record!(DbSound {
    label,
    unused_database_id,
    unused_index,
    max_instances,
    category,
    unused_priority,
    looping,
    volume,
    _gap80,
});

impl_le_record!(DbGraphicEffect {
    label,
    unused_database_id,
    id,
    kind,
    tag_point_kind,
    media_index,
    start_size,
    height,
    alpha,
    time1,
    time2,
    duration,
    int_param1,
    int_param2,
    int_param3,
    linked_effect_index1,
    linked_effect_index2,
    linked_effect_index3,
    name_string_id,
    param1,
    param2,
    param3,
    param4,
    param5,
    param6,
    param7,
    param8,
    param9,
    param10,
    param11,
    emit_position_spread,
    flag1,
    flag2,
    is_scenario_listed,
    is_emit_flat,
    ends_with_unit_or_duration,
    detail_level,
});

impl_le_record!(DbMusic {
    unused_database_id,
    unused_index,
    label,
    file_name,
    reverb_gain,
    reverb_high_freq_rt_ratio,
    reverb_mix,
    reverb_time,
    _gapB0,
    in_epoch,
    _gapC3,
});

impl_le_record!(DbGraphicObject {
    label,
    unused_database_id,
    media_index,
    is_drawn,
    unused_building_value1,
    unused_building_value2,
    shares_frames0,
    first_frame0,
    last_frame0,
    frame_time0,
    loops0,
    unused_hold_time0,
    sound1_frame0,
    sound2_frame0,
    sound1_index0,
    sound2_index0,
    is_speed_scaled0,
    shares_frames13,
    first_frame13,
    last_frame13,
    frame_time13,
    loops13,
    hold_time13,
    sound1_frame13,
    sound2_frame13,
    sound1_index13,
    sound2_index13,
    is_speed_scaled13,
    shares_frames7,
    first_frame7,
    last_frame7,
    frame_time7,
    loops7,
    hold_time7,
    sound1_frame7,
    sound2_frame7,
    sound1_index7,
    sound2_index7,
    is_speed_scaled7,
    shares_frames8,
    first_frame8,
    last_frame8,
    frame_time8,
    loops8,
    hold_time8,
    sound1_frame8,
    sound2_frame8,
    sound1_index8,
    sound2_index8,
    is_speed_scaled8,
    shares_frames4,
    first_frame4,
    last_frame4,
    frame_time4,
    loops4,
    hold_time4,
    is_speed_scaled4,
    shares_frames5,
    first_frame5,
    last_frame5,
    frame_time5,
    loops5,
    hold_time5,
    is_speed_scaled5,
    shares_frames12,
    first_frame12,
    last_frame12,
    frame_time12,
    loops12,
    hold_time12,
    sound1_frame12,
    sound2_frame12,
    sound1_index12,
    sound2_index12,
    is_speed_scaled12,
    shares_frames11,
    first_frame11,
    last_frame11,
    frame_time11,
    loops11,
    hold_time11,
    sound1_frame11,
    sound2_frame11,
    sound1_index11,
    sound2_index11,
    is_speed_scaled11,
    shares_frames9,
    first_frame9,
    last_frame9,
    frame_time9,
    loops9,
    hold_time9,
    sound1_frame9,
    sound2_frame9,
    sound1_index9,
    sound2_index9,
    is_speed_scaled9,
    shares_frames10,
    first_frame10,
    last_frame10,
    frame_time10,
    loops10,
    hold_time10,
    sound1_frame10,
    sound2_frame10,
    sound1_index10,
    sound2_index10,
    is_speed_scaled10,
    shares_frames6,
    first_frame6,
    last_frame6,
    frame_time6,
    loops6,
    hold_time6,
    sound1_frame6,
    sound2_frame6,
    sound1_index6,
    sound2_index6,
    is_speed_scaled6,
    shares_frames3,
    first_frame3,
    last_frame3,
    frame_time3,
    loops3,
    hold_time3,
    sound1_frame3,
    sound2_frame3,
    sound1_index3,
    sound2_index3,
    is_speed_scaled3,
    shares_frames1,
    first_frame1,
    last_frame1,
    frame_time1,
    loops1,
    hold_time1,
    sound1_frame1,
    sound2_frame1,
    sound1_index1,
    sound2_index1,
    is_speed_scaled1,
    shares_frames2,
    first_frame2,
    last_frame2,
    frame_time2,
    loops2,
    hold_time2,
    sound1_frame2,
    sound2_frame2,
    sound1_index2,
    sound2_index2,
    is_speed_scaled2,
    unused_is_building,
    unused_is_sprite,
    _gap291,
    unused_dummy_value,
    unused_base_graphic,
    alpha_reference,
    unused_building_index,
    _gap2A8,
    kind,
    has_alpha,
    opacity,
    _gap2B8,
    mip_map_bias,
    num_mip_levels_to_drop,
    max_mip_levels_to_drop,
    create_mip_maps,
});

impl_le_record!(EeDataWorldEntry {
    float_value,
    float_value2,
    unused_database_id,
    unused_index,
    long_value,
    long_value2,
    unused,
});

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_codecs_match_struct_sizes() {
        assert_eq!(DbAnimal::zeroed().to_bytes().len(), core::mem::size_of::<DbAnimal>());
        assert_eq!(DbUnitBehavior::zeroed().to_bytes().len(), core::mem::size_of::<DbUnitBehavior>());
        assert_eq!(DbToHit::zeroed().to_bytes().len(), core::mem::size_of::<DbToHit>());
        assert_eq!(DbStartingResources::zeroed().to_bytes().len(), core::mem::size_of::<DbStartingResources>());
        assert_eq!(DbUpgrade::zeroed().to_bytes().len(), core::mem::size_of::<DbUpgrade>());
        assert_eq!(DbColor::zeroed().to_bytes().len(), core::mem::size_of::<DbColor>());
        assert_eq!(DbAiTargeting::zeroed().to_bytes().len(), core::mem::size_of::<DbAiTargeting>());
        assert_eq!(DbTerrainType::zeroed().to_bytes().len(), core::mem::size_of::<DbTerrainType>());
        assert_eq!(DbGameVariant::zeroed().to_bytes().len(), core::mem::size_of::<DbGameVariant>());
        assert_eq!(DbTerrain::zeroed().to_bytes().len(), core::mem::size_of::<DbTerrain>());
        assert_eq!(DbCliffTerrain::zeroed().to_bytes().len(), core::mem::size_of::<DbCliffTerrain>());
        assert_eq!(DbButton::zeroed().to_bytes().len(), core::mem::size_of::<DbButton>());
        assert_eq!(DbDamageTable::zeroed().to_bytes().len(), core::mem::size_of::<DbDamageTable>());
        assert_eq!(DbSound::zeroed().to_bytes().len(), core::mem::size_of::<DbSound>());
        assert_eq!(DbGraphicEffect::zeroed().to_bytes().len(), core::mem::size_of::<DbGraphicEffect>());
        assert_eq!(DbMusic::zeroed().to_bytes().len(), core::mem::size_of::<DbMusic>());
        assert_eq!(DbGraphicObject::zeroed().to_bytes().len(), core::mem::size_of::<DbGraphicObject>());
        assert_eq!(EeDataWorldEntry::zeroed().to_bytes().len(), core::mem::size_of::<EeDataWorldEntry>());
    }
}
