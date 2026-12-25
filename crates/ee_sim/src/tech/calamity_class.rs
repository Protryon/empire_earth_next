//! Calamity class data, simulation snapshots and resource lifetimes.
//!
//! Every class's numbers are one record, [`EeCalamityClassFields`], that `EECalamityClass` derives from: the base
//! members with their C++ names and types, then the union of the subclasses' numbers (each name is one class's member,
//! or the same member of several classes; the area effects' and the leprosy's radius in tiles is `radius_tiles`, the
//! teleport's float damage share `damage_share`, the functors' constructor arguments the classes kept in locals
//! `spread_time` and `functor_flag`). The class's effects, sounds and functor are members of the base
//! (`graphic_effect1..4`, `sound`, `secondary_sound`, `functor`).
//!
//! What each class did in its own overrides is a table by its enum (`class_enum`, the `EECalamityEnum`):
//! - [`get_mode`]: how `Initialize` fetched each effect and sound (unconditionally, when the id is not 0, when it is
//!   above 0), [`fill`]: the numbers `Initialize` computed from the db record and the effects;
//! - [`ClassSnapshot::assets`] and [`ClassSnapshot::releases`]: `LoadMedia`'s, `UnloadMedia`'s and the destructor's steps in each class's order;
//! - [`sound_mode`]: `PlaySound`; [`functor_kind`]: the contagion functor `Initialize` made; [`target_kind`]: the
//!   base class the manager makes for the kind;
//! - [`reset`]: `Reset(calamity)`; [`cast_fields`] and [`targets_by_functor`]: `IsValidLocation` and `IsValidTarget`.
//!
//! Arithmetic as the C++ (RUST_PLAN 2.1): the `unsigned long` sums wrap, the conversions to `float` round to nearest,
//! `UMFloatToLong` is the UCRT's `lrintf`.

// the records keep the C++ member names; c_long/c_ulong are 32 bits on Windows: the casts are needed elsewhere
#![allow(clippy::unnecessary_cast)]

use super::contagion_functor::{ContagionFunctor, EeContagionFunctorFields};
use crate::game_ids::EECalamityEnum as Calamity;
use crate::game_ids::TerrainType;
use crate::ids::{CalamityClassHandle, CalamityId, ClassId};
use crate::world::graphic_effects::GraphicEffectId;

/// One record of `db\dbcalamity.dat` as `EECalamityManager::LoadCalamityClasses` reads it (`EECalamityData`, the C++
/// name of this record; 236 bytes on every target). Gap-free, from the file itself (36 records of 0xec bytes): the
/// name, then floats, ids and flags. Field names are provisional unless a reader names them.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeCalamityData {
    /// +0x00 ("Undefined", "Global Warming", ... "Special Location")
    pub label: [u8; 100],
    /// +0x64 (line of sight: the bonus)
    pub float_param1: f32,
    /// +0x68 (plague: functor argument)
    pub float_param2: f32,
    /// +0x6c (earthquake Initialize 0xb0765)
    pub quake_minimum_strength: f32,
    /// +0x70 (earthquake Initialize)
    pub quake_strength: f32,
    /// +0x74 (0 in every record)
    pub unused1: f32,
    /// +0x78 -> EECalamityClass +0x1c (rounded)
    pub range: f32,
    /// +0x7c (128..: the record's id)
    pub unused_database_id: i32,
    /// +0x80 -> +0x18 (an enum, as the class member it fills)
    pub id: i32,
    /// +0x84 -> +0x08
    pub class_enum: i32,
    /// +0x88
    pub unused_target_kind: i32,
    /// +0x8c -> +0x04 (as float)
    pub life_time: i32,
    /// +0x90 (1 in every record)
    pub unused2: i32,
    /// +0x94 EEGraphicEffect table index (area effects: +0x28)
    pub graphic_effect_id1: i32,
    /// +0x98 (area effects: +0x2c)
    pub graphic_effect_id2: i32,
    /// +0x9c (mind control: +0x30)
    pub graphic_effect_id3: i32,
    /// +0xa0 (time warp: +0x34)
    pub graphic_effect_id4: i32,
    /// +0xa4 (0 in every record)
    pub unused3: i32,
    /// +0xa8 (0)
    pub unused4: i32,
    /// +0xac (0)
    pub unused5: i32,
    /// +0xb0 (drop object: the unit class to drop)
    pub unit_class_index: Option<ClassId>,
    /// +0xb4 (area effects: +0x44)
    pub int_param1: i32,
    /// +0xb8 (area effects: +0x3c)
    pub int_param2: i32,
    /// +0xbc (area effects: functor argument)
    pub int_param3: i32,
    /// +0xc0 (fire: functor argument)
    pub int_param4: i32,
    /// +0xc4 (earthquake Initialize)
    pub int_param5: i32,
    /// +0xc8 (hurricane: the map area its location needs)
    pub int_param6: i32,
    /// +0xcc (1 in 31 of 36 records)
    pub unused6: bool,
    /// +0xcd (extra damage: functor argument)
    pub bool_param1: bool,
    /// +0xce (0 in every record)
    pub unused7: bool,
    /// +0xcf (0)
    pub unused8: bool,
    /// +0xd0 -> +0x26
    pub is_cast_by_all_selected: bool,
    /// +0xd1 -> +0x25
    pub is_blocked_by_immunity: bool,
    /// +0xd4 EESoundObject table index (area effects: +0x34)
    pub sound_id: i32,
    /// +0xd8 (plague: its second sound)
    pub secondary_sound_id: i32,
    /// +0xdc -> +0x20
    pub cost: i32,
    /// +0xe0 -> +0x10
    pub unit_set: u32,
    /// +0xe4 -> +0x14
    pub name_id: i32,
    /// +0xe8 -> +0x24
    pub unused_class_flag: bool,
}

const _: () = assert!(core::mem::size_of::<EeCalamityData>() == 236);

impl EeCalamityData {
    /// Decode a little-endian database record without copying padding or
    /// constructing an invalid Rust boolean from a noncanonical flag.
    pub fn from_db_bytes(bytes: &[u8; std::mem::size_of::<Self>()]) -> Self {
        use std::mem::offset_of;
        let word = |at: usize| bytes[at..at + 4].try_into().unwrap();
        Self {
            label: std::array::from_fn(|i| bytes[offset_of!(Self, label) + i]),
            float_param1: f32::from_le_bytes(word(offset_of!(Self, float_param1))),
            float_param2: f32::from_le_bytes(word(offset_of!(Self, float_param2))),
            quake_minimum_strength: f32::from_le_bytes(word(offset_of!(Self, quake_minimum_strength))),
            quake_strength: f32::from_le_bytes(word(offset_of!(Self, quake_strength))),
            unused1: f32::from_le_bytes(word(offset_of!(Self, unused1))),
            range: f32::from_le_bytes(word(offset_of!(Self, range))),
            unused_database_id: i32::from_le_bytes(word(offset_of!(Self, unused_database_id))),
            id: i32::from_le_bytes(word(offset_of!(Self, id))),
            class_enum: i32::from_le_bytes(word(offset_of!(Self, class_enum))),
            unused_target_kind: i32::from_le_bytes(word(offset_of!(Self, unused_target_kind))),
            life_time: i32::from_le_bytes(word(offset_of!(Self, life_time))),
            unused2: i32::from_le_bytes(word(offset_of!(Self, unused2))),
            graphic_effect_id1: i32::from_le_bytes(word(offset_of!(Self, graphic_effect_id1))),
            graphic_effect_id2: i32::from_le_bytes(word(offset_of!(Self, graphic_effect_id2))),
            graphic_effect_id3: i32::from_le_bytes(word(offset_of!(Self, graphic_effect_id3))),
            graphic_effect_id4: i32::from_le_bytes(word(offset_of!(Self, graphic_effect_id4))),
            unused3: i32::from_le_bytes(word(offset_of!(Self, unused3))),
            unused4: i32::from_le_bytes(word(offset_of!(Self, unused4))),
            unused5: i32::from_le_bytes(word(offset_of!(Self, unused5))),
            unit_class_index: ClassId::from_record(i32::from_le_bytes(word(offset_of!(Self, unit_class_index)))),
            int_param1: i32::from_le_bytes(word(offset_of!(Self, int_param1))),
            int_param2: i32::from_le_bytes(word(offset_of!(Self, int_param2))),
            int_param3: i32::from_le_bytes(word(offset_of!(Self, int_param3))),
            int_param4: i32::from_le_bytes(word(offset_of!(Self, int_param4))),
            int_param5: i32::from_le_bytes(word(offset_of!(Self, int_param5))),
            int_param6: i32::from_le_bytes(word(offset_of!(Self, int_param6))),
            unused6: bytes[offset_of!(Self, unused6)] != 0,
            bool_param1: bytes[offset_of!(Self, bool_param1)] != 0,
            unused7: bytes[offset_of!(Self, unused7)] != 0,
            unused8: bytes[offset_of!(Self, unused8)] != 0,
            is_cast_by_all_selected: bytes[offset_of!(Self, is_cast_by_all_selected)] != 0,
            is_blocked_by_immunity: bytes[offset_of!(Self, is_blocked_by_immunity)] != 0,
            sound_id: i32::from_le_bytes(word(offset_of!(Self, sound_id))),
            secondary_sound_id: i32::from_le_bytes(word(offset_of!(Self, secondary_sound_id))),
            cost: i32::from_le_bytes(word(offset_of!(Self, cost))),
            unit_set: u32::from_le_bytes(word(offset_of!(Self, unit_set))),
            name_id: i32::from_le_bytes(word(offset_of!(Self, name_id))),
            unused_class_flag: bytes[offset_of!(Self, unused_class_flag)] != 0,
        }
    }
}

#[test]
fn database_flags_and_words_do_not_depend_on_padding() {
    let mut bytes = [0; std::mem::size_of::<EeCalamityData>()];
    bytes[128..132].copy_from_slice(&(-27i32).to_le_bytes());
    bytes[std::mem::offset_of!(EeCalamityData, bool_param1)] = 255;
    bytes[std::mem::offset_of!(EeCalamityData, sound_id) - 1] = 47;
    let record = EeCalamityData::from_db_bytes(&bytes);
    assert_eq!(record.id, -27);
    assert!(record.bool_param1);
    assert!(!record.is_blocked_by_immunity);
    assert_eq!(record.sound_id, 0);
}

impl Default for EeCalamityData {
    fn default() -> Self {
        Self {
            label: [0; 100],
            float_param1: 0.0,
            float_param2: 0.0,
            quake_minimum_strength: 0.0,
            quake_strength: 0.0,
            unused1: 0.0,
            range: 0.0,
            unused_database_id: 0,
            id: 0,
            class_enum: 0,
            unused_target_kind: 0,
            life_time: 0,
            unused2: 0,
            graphic_effect_id1: 0,
            graphic_effect_id2: 0,
            graphic_effect_id3: 0,
            graphic_effect_id4: 0,
            unused3: 0,
            unused4: 0,
            unused5: 0,
            unit_class_index: Some(ClassId::default()),
            int_param1: 0,
            int_param2: 0,
            int_param3: 0,
            int_param4: 0,
            int_param5: 0,
            int_param6: 0,
            unused6: false,
            bool_param1: false,
            unused7: false,
            unused8: false,
            is_cast_by_all_selected: false,
            is_blocked_by_immunity: false,
            sound_id: 0,
            secondary_sound_id: 0,
            cost: 0,
            unit_set: 0,
            name_id: 0,
            unused_class_flag: false,
        }
    }
}

/// Manager index for a fresh lookup or an existing class retained by a goal.
#[derive(Clone, Copy, Debug)]
pub enum ClassKey {
    Index(CalamityId),
    Handle(Option<CalamityClassHandle>),
}

/// A class as the game loaded it: its numbers and media, and the timers and numbers its contagions share. The
/// simulation reads its [`ClassSnapshot`].
#[derive(Clone, Copy, Debug, Default)]
pub struct CalamityClassRecord {
    pub fields: EeCalamityClassFields,
    pub functor: Option<ContagionFunctor>,
}

/// Immutable simulation data and opaque resource handles. Only the game
/// dereferences resource handles and owns their lifetime.
#[derive(Clone, Copy, Debug, Default)]
pub struct ClassSnapshot {
    pub cast: crate::tech::calamity_cast::EeCalamityCast,
    pub handle: Option<CalamityClassHandle>,
    pub kind: Option<Calamity>,
    pub lifetime: f32,
    pub range: i32,
    pub cost: i32,
    pub cast_by_all: bool,
    pub unit_set: u32,
    pub class_flags: u32,
    pub radius_tiles: u32,
    pub area_delay: u32,
    pub area_time2: i32,
    /// Initial values only. A running helper owns its discrete update count.
    pub functor: Option<ContagionFunctor>,
    /// The class whose contagions these are, when it has some.
    pub functor_handle: Option<CalamityClassHandle>,
    pub unit_class: Option<ClassId>,
    pub radii: [f32; 2],
    pub radius: f32,
    pub damage: i32,
    pub start_size: f32,
    pub storm_delay: u32,
    pub storm_tick_time: u32,
    pub volcano_delay: u32,
    pub meteor_minimum_interval: f32,
    pub meteor_maximum_interval: f32,
    pub crack_count: i32,
    pub quake_tick_time: i32,
    pub quake_shake: i32,
    pub quake_duration: f32,
    pub quake_shake_interval: f32,
    pub quake_volume: f32,
    pub quake_quake_volume: f32,
    pub quake_minimum_factor: f32,
    pub quake_quake_minimum_factor: f32,
    pub quake_speed: f32,
    pub quake_falloff: f32,
    pub quake_source_speed: f32,
    pub sight_bonus: f32,
    pub morale_delay: i32,
    pub bomb_time2: u32,
    pub bomb_time3: u32,
    /// Search radius for returning to a free tile, separate from casting range.
    pub placement_range: i32,
    pub teleport_hold_time: i32,
    pub teleport_damage_share: f32,
    pub warp_depart_time: i32,
    pub warp_away_time: i32,
    pub positive: bool,
    pub effects: [Option<GraphicEffectId>; 4],
    pub sounds: [Option<crate::ids::SoundObjectHandle>; 2],
}

impl ClassSnapshot {
    pub fn read(handle: Option<CalamityClassHandle>, fields: &EeCalamityClassFields) -> Self {
        use crate::tech::calamity_cast::{EeCalamityCast, EeCalamityCastMode as Mode};
        let mut cast = EeCalamityCast {
            mode: match fields.class_enum.map(target_kind) {
                Some(TargetKind::Global) => Mode::Global,
                Some(TargetKind::Location) => Mode::Location,
                _ if fields.class_enum == Some(Calamity::kCalamitySpecialAttack) => Mode::SpecialAttack,
                _ => Mode::Unit,
            },
            class_enum: fields.class_enum,
            cost: fields.cost,
            blocked_by_immunity: fields.is_blocked_by_immunity,
            ..Default::default()
        };
        cast_fields(fields, &mut cast, TerrainType::SPACE);
        let functor = fields
            .class_enum
            .and_then(functor_kind)
            .map(|kind| ContagionFunctor::from_fields(fields, EeContagionFunctorFields::new(fields, kind)));
        Self {
            cast,
            handle,
            kind: fields.class_enum,
            lifetime: fields.life_time,
            range: fields.range,
            cost: fields.cost,
            cast_by_all: fields.is_cast_by_all_selected,
            unit_set: fields.unit_set,
            class_flags: fields.class_flags,
            radius_tiles: fields.radius_tiles,
            area_delay: fields.effect1_duration,
            area_time2: fields.effect2_time,
            functor,
            functor_handle: fields.functor,
            unit_class: fields.unit_class_index,
            radii: [fields.minimum_radius, fields.maximum_radius],
            radius: fields.radius,
            damage: fields.damage,
            start_size: fields.start_size,
            storm_delay: fields.storm_delay,
            storm_tick_time: fields.tick_time as u32,
            volcano_delay: fields.volcano_delay,
            meteor_minimum_interval: fields.minimum_interval,
            meteor_maximum_interval: fields.maximum_interval,
            crack_count: fields.crack_count,
            quake_tick_time: fields.tick_time,
            quake_shake: fields.shake,
            quake_duration: fields.duration,
            quake_shake_interval: fields.shake_interval,
            quake_volume: fields.volume,
            quake_quake_volume: fields.quake_volume,
            quake_minimum_factor: fields.minimum_factor,
            quake_quake_minimum_factor: fields.quake_minimum_factor,
            quake_speed: fields.speed,
            quake_falloff: fields.falloff,
            quake_source_speed: fields.source_speed,
            sight_bonus: fields.sight_bonus,
            morale_delay: fields.effect_duration,
            bomb_time2: fields.effect_time2,
            bomb_time3: fields.effect_time3,
            placement_range: fields.placement_range,
            teleport_hold_time: fields.hold_time,
            teleport_damage_share: fields.damage_share,
            warp_depart_time: fields.depart_time,
            warp_away_time: fields.away_time,
            positive: fields.positive,
            effects: [fields.graphic_effect1, fields.graphic_effect2, fields.graphic_effect3, fields.graphic_effect4],
            sounds: [fields.sound, fields.secondary_sound],
        }
    }
}

#[test]
fn simulation_snapshot_uses_record_kind_not_manager_index() {
    let fields = EeCalamityClassFields {
        class_enum: Some(Calamity::kCalamityVolcano),
        cost: 75,
        range: 12,
        unit_set: 7,
        unit_class_index: Some(ClassId::new(25)),
        minimum_radius: 2.5,
        maximum_radius: 6.5,
        is_cast_by_all_selected: true,
        ..Default::default()
    };
    let class = ClassSnapshot::read(CalamityClassHandle::from_u64(123), &fields);
    assert_eq!(
        (class.handle, class.kind, class.cost, class.range),
        (CalamityClassHandle::from_u64(123), Some(Calamity::kCalamityVolcano), 75, 12)
    );
    assert_eq!((class.unit_set, class.unit_class, class.radii), (7, Some(ClassId::new(25)), [2.5, 6.5]));
    assert!(class.cast_by_all);
}

/// A calamity class's numbers (`EECalamityClass` derives from it). The base members first, in their order; then
/// (units round 15) its effects, sounds and contagion functor (owned), each set as its class's Initialize set it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeCalamityClassFields {
    pub life_time: f32,
    pub class_enum: Option<Calamity>,
    /// Each class's calamity flag bit (set on the units it holds).
    pub class_flags: u32,
    pub unit_set: u32,
    pub name_id: i32,
    /// The record's id (`EECalamityKind`).
    pub id: i32,
    pub range: i32,
    pub cost: i32,
    pub b24: bool,
    pub is_blocked_by_immunity: bool,
    pub is_cast_by_all_selected: bool,
    pub over_water: bool,
    pub positive: bool,
    pub functor_flag: bool,
    /// The earthquake's, the hurricane's, the leprosy's, the plague's and the fire's damage.
    pub damage: i32,
    /// The earthquake's and the hurricane's tick time.
    pub tick_time: i32,
    pub shake: i32,
    pub crack_count: i32,
    pub area: i32,
    /// The hurricane's, the volcano's, the meteor storm's and the drop object's unit class.
    pub unit_class_index: Option<ClassId>,
    /// The time warp's and the teleport's `EEFindPlacement` range.
    pub placement_range: i32,
    pub depart_time: i32,
    pub away_time: i32,
    pub hold_time: i32,
    /// The morale's effect duration.
    pub effect_duration: i32,
    /// The area effects' and the leprosy's first effect's duration.
    pub effect1_duration: u32,
    /// Height offset from the hurricane's second graphic or the volcano's first graphic.
    pub start_size: f32,
    /// The hurricane starts after its first graphic finishes.
    pub storm_delay: u32,
    /// The volcano starts at its first graphic's time1.
    pub volcano_delay: u32,
    pub effect2_time: i32,
    pub effect_time2: u32,
    pub effect_time3: u32,
    /// The area effects' and the leprosy's radius in tiles (their `radius`).
    pub radius_tiles: u32,
    /// The area effect's damage factor.
    pub damage_factor: i32,
    pub burn: i32,
    /// The functors' spread, update or damage time (a local of the classes' `Initialize`).
    pub spread_time: i32,
    pub l3c: i32,
    pub l40: i32,
    pub l48: i32,
    /// The teleport's share of the caster's hit points (its `damage_factor`).
    pub damage_share: f32,
    pub duration: f32,
    /// The earthquake's, the hurricane's, the fire's, the meteor storm's (and the plague functor's) radius.
    pub radius: f32,
    pub shake_interval: f32,
    pub volume: f32,
    pub quake_volume: f32,
    pub minimum_factor: f32,
    pub quake_minimum_factor: f32,
    pub speed: f32,
    pub source_speed: f32,
    pub falloff: f32,
    /// The fire's (and the plague functor's) chance.
    pub chance: f32,
    pub maximum_radius: f32,
    pub minimum_radius: f32,
    pub minimum_interval: f32,
    pub maximum_interval: f32,
    pub sight_bonus: f32,
    /// the record's effects +0x94..+0xa0
    pub graphic_effect1: Option<GraphicEffectId>,
    pub graphic_effect2: Option<GraphicEffectId>,
    pub graphic_effect3: Option<GraphicEffectId>,
    pub graphic_effect4: Option<GraphicEffectId>,
    /// the record's sounds +0xd4, +0xd8
    pub sound: Option<crate::ids::SoundObjectHandle>,
    pub secondary_sound: Option<crate::ids::SoundObjectHandle>,
    /// The class itself when it has contagions: they find their numbers under it.
    pub functor: Option<CalamityClassHandle>,
}

impl Default for EeCalamityClassFields {
    fn default() -> Self {
        Self {
            life_time: 0.0,
            class_enum: None,
            class_flags: 0,
            unit_set: 0,
            name_id: 0,
            id: 0,
            range: 0,
            cost: 0,
            b24: false,
            is_blocked_by_immunity: false,
            is_cast_by_all_selected: false,
            over_water: false,
            positive: false,
            functor_flag: false,
            damage: 0,
            tick_time: 0,
            shake: 0,
            crack_count: 0,
            area: 0,
            unit_class_index: Some(ClassId::default()),
            placement_range: 0,
            depart_time: 0,
            away_time: 0,
            hold_time: 0,
            effect_duration: 0,
            effect1_duration: 0,
            start_size: 0.0,
            storm_delay: 0,
            volcano_delay: 0,
            effect2_time: 0,
            effect_time2: 0,
            effect_time3: 0,
            radius_tiles: 0,
            damage_factor: 0,
            burn: 0,
            spread_time: 0,
            l3c: 0,
            l40: 0,
            l48: 0,
            damage_share: 0.0,
            duration: 0.0,
            radius: 0.0,
            shake_interval: 0.0,
            volume: 0.0,
            quake_volume: 0.0,
            minimum_factor: 0.0,
            quake_minimum_factor: 0.0,
            speed: 0.0,
            source_speed: 0.0,
            falloff: 0.0,
            chance: 0.0,
            maximum_radius: 0.0,
            minimum_radius: 0.0,
            minimum_interval: 0.0,
            maximum_interval: 0.0,
            sight_bonus: 0.0,
            graphic_effect1: None,
            graphic_effect2: None,
            graphic_effect3: None,
            graphic_effect4: None,
            sound: None,
            secondary_sound: None,
            functor: None,
        }
    }
}

/// What [`fill`] asks of the class's effects: which are set, each one's `duration`, `GetSize()` and `time1`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeCalamityClassMedia {
    pub present: [bool; 4],
    pub duration: [u32; 4],
    pub size: [f32; 4],
    pub time1: [u32; 4],
}

impl EeCalamityClassMedia {
    fn has(&self, effect: usize) -> bool {
        self.present[effect - 1]
    }
}

impl EeCalamityData {
    /// The kind the row's number names. A number that names none has no class.
    pub fn kind(&self) -> Option<Calamity> {
        Calamity::from_id(self.class_enum as u32)
    }
}

/// The number of a class's kind in the captures and the saves, 0 for none.
pub fn kind_number(kind: Option<Calamity>) -> i32 {
    kind.map_or(0, |kind| kind as i32)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fetch {
    Never,
    Always,
    Nonzero,
    Positive,
}
impl Fetch {
    pub fn accepts(self, id: i32) -> bool {
        match self {
            Self::Never => false,
            Self::Always => true,
            Self::Nonzero => id != 0,
            Self::Positive => id > 0,
        }
    }
}

/// How the class's `Initialize` fetched slot `slot` (effects 1-4 as 0-3, the sound 4, the secondary sound 5). An
/// effect it fetched it referenced (the C++ references a non-null one; the classes that referenced without a test
/// would have crashed on a null one).
pub fn get_mode(class_enum: Calamity, slot: usize) -> Fetch {
    use Fetch::*;
    let modes = match class_enum {
        Calamity::kCalamityAreaEffect => [Nonzero, Nonzero, Nonzero, Never, Nonzero, Never],
        Calamity::kCalamityAEExtraDamage => [Positive, Positive, Never, Never, Always, Never],
        Calamity::kCalamityAEMindControl => [Positive, Positive, Positive, Never, Always, Never],
        Calamity::kCalamityCloaking => [Nonzero, Never, Never, Never, Nonzero, Never],
        Calamity::kCalamityDropObject => [Nonzero, Nonzero, Nonzero, Never, Nonzero, Never],
        Calamity::kCalamityEarthquake => [Always, Always, Never, Never, Always, Never],
        Calamity::kCalamityFire => [Positive, Always, Never, Never, Always, Never],
        Calamity::kCalamityHurricane => [Nonzero, Nonzero, Nonzero, Never, Always, Never],
        Calamity::kCalamityLeprosy => [Always, Never, Never, Never, Always, Never],
        Calamity::kCalamityLogicBomb => [Nonzero, Nonzero, Nonzero, Never, Nonzero, Never],
        Calamity::kCalamityMeteorStorm => [Never, Never, Never, Never, Always, Never],
        Calamity::kCalamityMorale => [Positive, Never, Never, Never, Always, Always],
        Calamity::kCalamityPlague => [Always, Never, Never, Never, Always, Always],
        Calamity::kCalamityTeleport => [Positive, Positive, Never, Never, Always, Always],
        Calamity::kCalamityTimeWarp => [Nonzero, Nonzero, Nonzero, Nonzero, Always, Always],
        Calamity::kCalamityVolcano => [Always, Always, Always, Never, Always, Never],
        _ => [Never; 6],
    };
    modes.get(slot).copied().unwrap_or(Never)
}

/// The calamity flag each class's constructor set (`class_flags`; the units its contagion holds carry it).
pub fn class_flags(class_enum: Calamity) -> u32 {
    match class_enum {
        Calamity::kCalamityPlague => 1,
        Calamity::kCalamityLeprosy => 2,
        Calamity::kCalamityFire | Calamity::kCalamitySpecialAttack => 4,
        Calamity::kCalamityAEExtraDamage => 0x40,
        Calamity::kCalamityAEMindControl => 0x80,
        _ => 0,
    }
}

/// `EECalamityClass::Initialize`'s common fields (the base's own `Initialize`), and the class's flag.
pub fn initialize_base(out: &mut EeCalamityClassFields, data: &EeCalamityData) {
    out.class_enum = data.kind();
    out.life_time = data.life_time as f32;
    out.unit_set = data.unit_set as u32;
    out.cost = data.cost as i32;
    out.range = ee_base::math::um::lrintf(data.range) as i32;
    out.is_blocked_by_immunity = data.is_blocked_by_immunity;
    out.is_cast_by_all_selected = data.is_cast_by_all_selected;
    out.b24 = data.unused_class_flag;
    out.name_id = data.name_id as i32;
    out.id = data.id as i32;
    out.class_flags = data.kind().map_or(0, class_flags);
}

/// The numbers each class's `Initialize` set after the base's, from the record and its fetched effects (`media`).
/// An effect the class read without a test reads as 0 when it is missing (the original would have crashed).
pub fn fill(out: &mut EeCalamityClassFields, data: &EeCalamityData, media: &EeCalamityClassMedia) {
    let duration = |i: usize| media.duration[i - 1];
    match data.kind() {
        Some(Calamity::kCalamityAreaEffect) => {
            out.radius_tiles = data.int_param1 as u32;
            out.damage_factor = data.int_param2 as i32;
            out.spread_time = data.int_param3 as i32;
            out.effect1_duration = if media.has(1) { duration(1) as u32 } else { 600 };
        }
        Some(Calamity::kCalamityAEExtraDamage | Calamity::kCalamityAEMindControl) => {
            out.radius_tiles = data.int_param1 as u32;
            out.effect1_duration = if media.has(1) { duration(1) as u32 } else { 0 };
            if media.has(2) {
                out.effect2_time = if data.kind() == Some(Calamity::kCalamityAEExtraDamage) {
                    (duration(2) as u32).wrapping_add(out.effect1_duration) as i32
                } else {
                    out.effect1_duration as i32
                };
            }
            out.functor_flag = data.bool_param1;
        }
        Some(Calamity::kCalamityCloaking) => {
            if media.has(1) {
                out.life_time = duration(1) as u32 as f32;
            }
        }
        Some(Calamity::kCalamityDropObject) => out.unit_class_index = data.unit_class_index,
        Some(Calamity::kCalamityEarthquake) => {
            out.radius = media.size[0];
            out.minimum_factor = data.float_param1;
            out.volume = data.float_param2;
            out.quake_minimum_factor = data.quake_minimum_strength;
            out.quake_volume = data.quake_strength;
            out.source_speed = duration(2) as u32 as f32 * 0.01f32;
            out.falloff = 1.0f32 / data.int_param1 as f32;
            out.damage = data.int_param2 as i32;
            out.shake = data.int_param3 as i32;
            out.shake_interval = 1.0f32 / data.int_param4 as f32;
            out.tick_time = data.int_param5 as i32;
            out.crack_count = data.int_param6 as i32;
            out.duration = duration(1) as u32 as f32 * 0.001f32;
            out.speed = out.radius / out.duration;
        }
        Some(Calamity::kCalamityFire) => {
            out.burn = data.int_param2 as i32;
            out.damage = data.int_param3 as i32;
            out.spread_time = data.int_param4 as i32;
            out.radius = data.float_param1;
            out.chance = data.float_param2;
        }
        Some(Calamity::kCalamityHurricane) => {
            out.start_size = media.size[1];
            out.storm_delay = if media.has(1) { duration(1) } else { 0 };
            out.damage = data.int_param1 as i32;
            out.area = data.int_param6 as i32;
            out.tick_time = data.int_param2 as i32;
            out.radius = data.float_param1;
            out.unit_class_index = data.unit_class_index;
            out.over_water = data.bool_param1;
        }
        Some(Calamity::kCalamityLeprosy) => {
            out.radius_tiles = data.int_param1 as u32;
            out.damage = data.int_param2 as i32;
            out.spread_time = data.int_param3 as i32;
            out.effect1_duration = duration(1) as u32;
        }
        Some(Calamity::kCalamityLineOfSight) => out.sight_bonus = data.float_param1,
        Some(Calamity::kCalamityLogicBomb) => {
            out.effect_time2 = if media.has(1) { duration(1) as u32 } else { 600 };
            if media.has(2) {
                out.effect_time3 = (duration(2) as u32).wrapping_add(out.effect_time2);
            }
        }
        Some(Calamity::kCalamityMeteorStorm) => {
            out.life_time = data.life_time as f32;
            out.unit_class_index = data.unit_class_index;
            out.radius = data.float_param1;
            out.minimum_interval = data.int_param2 as f32;
            out.maximum_interval = data.int_param3 as f32;
        }
        Some(Calamity::kCalamityMorale) => {
            if media.has(1) {
                out.effect_duration = duration(1) as i32;
            }
            out.positive = data.bool_param1;
        }
        Some(Calamity::kCalamityPlague) => {
            out.damage = data.int_param1 as i32;
            out.radius = data.float_param1;
            out.spread_time = data.int_param2 as i32;
            out.chance = data.float_param2;
        }
        Some(Calamity::kCalamityTeleport) => {
            out.damage_share = data.float_param1;
            out.placement_range = data.int_param1 as i32;
            out.hold_time = if media.has(1) { duration(1) as i32 } else { 2000 };
        }
        Some(Calamity::kCalamityTimeWarp) => {
            out.placement_range = data.int_param1 as i32;
            if media.has(1) {
                out.depart_time = duration(1) as i32;
            }
            out.away_time = if media.has(2) { duration(2) as i32 } else { 3000 };
        }
        Some(Calamity::kCalamityVolcano) => {
            out.start_size = media.size[0];
            out.volcano_delay = media.time1[0];
            out.life_time = duration(1).wrapping_add(out.volcano_delay) as f32;
            out.l48 = data.int_param6 as i32;
            out.unit_class_index = data.unit_class_index;
            out.l3c = data.int_param2 as i32;
            out.l40 = data.int_param3 as i32;
            out.minimum_radius = data.int_param4 as f32;
            out.maximum_radius = data.int_param5 as f32;
        }
        _ => {}
    }
}

/// The contagion functor `Initialize` made ([`functor_kind`]), by the number the functor's own record starts with.
#[repr(u32)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FunctorKind {
    /// `EEFireFunctor(effect 2, burn, radius, chance, damage, spread_time, unit set, mode)`.
    Fire = 1,
    /// `EELeprosyFunctor(damage, spread_time, unit set, mode)`.
    Leprosy = 2,
    /// `EEPlagueFunctor(radius, chance, damage, spread_time, unit set, mode)`.
    Plague = 3,
    /// `EEAreaEffectFunctor(effect 2, effect 3, damage_factor, spread_time, unit set, mode)`: the base of the next two.
    #[default]
    AreaEffect = 4,
    /// `EEAEExtraDamageFunctor(unit set, mode, functor_flag)`.
    ExtraDamage = 5,
    /// `EEAEMindControlFunctor(effect 3, unit set, mode)`.
    MindControl = 6,
}

/// The functor the class's `Initialize` made last (its mode: 2 when the class is blocked by immunity, else 3).
pub fn functor_kind(class_enum: Calamity) -> Option<FunctorKind> {
    Some(match class_enum {
        Calamity::kCalamityAreaEffect => FunctorKind::AreaEffect,
        Calamity::kCalamityAEExtraDamage => FunctorKind::ExtraDamage,
        Calamity::kCalamityAEMindControl => FunctorKind::MindControl,
        Calamity::kCalamityFire => FunctorKind::Fire,
        Calamity::kCalamityLeprosy => FunctorKind::Leprosy,
        Calamity::kCalamityPlague => FunctorKind::Plague,
        _ => return None,
    })
}

/// What a class is cast at ([`target_kind`]), by its `GetTargetKind`: the class's record holds the number.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetKind {
    /// `EEGlobalCalamityClass`: nothing (the cloaking, the line of sight).
    Global = 1,
    /// `EELocationCalamityClass`: a tile.
    Location = 2,
    /// `EEUnitCalamityClass`: a unit.
    Unit = 3,
}

/// The base `EECalamityManager::LoadCalamityClasses` makes for a record's kind (the base each `EECC*` class derived
/// from). The numbers 1, 2, 5, 6, 11 and 12 have no class.
pub fn target_kind(class_enum: Calamity) -> TargetKind {
    match class_enum {
        Calamity::kCalamityCloaking | Calamity::kCalamityLineOfSight => TargetKind::Global,
        Calamity::kCalamityEarthquake
        | Calamity::kCalamityHurricane
        | Calamity::kCalamityLeprosy
        | Calamity::kCalamityVolcano
        | Calamity::kCalamityTeleport
        | Calamity::kCalamityAreaEffect
        | Calamity::kCalamityAEExtraDamage
        | Calamity::kCalamityAEMindControl
        | Calamity::kCalamityMeteorStorm
        | Calamity::kCalamitySpecialLocation => TargetKind::Location,
        Calamity::kCalamityPlague
        | Calamity::kCalamityFire
        | Calamity::kCalamityMorale
        | Calamity::kCalamityTimeWarp
        | Calamity::kCalamitySpecialAttack
        | Calamity::kCalamityConscription
        | Calamity::kCalamityLogicBomb
        | Calamity::kCalamityDropObject => TargetKind::Unit,
    }
}

/// A live class loads and unloads the same assets in the same order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassAsset {
    Effect(GraphicEffectId),
    Sound(crate::ids::SoundObjectHandle),
    Unit(Option<ClassId>),
    Buttons(Option<ClassId>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Release {
    Sample(crate::ids::SoundObjectHandle),
    Functor,
}

// The longest list (volcano) holds four effects, a sound, a unit and its buttons.
fn ordered<T: Copy, const N: usize>(assets: [Option<T>; N]) -> [Option<T>; 7] {
    const {
        assert!(N <= 7);
    }
    let mut items = [None; 7];
    items[..N].copy_from_slice(&assets);
    items
}

impl ClassSnapshot {
    /// The target id a running cast holds, from the one in its save. A storm or a volcano is bound to its own unit
    /// before the unit gets an id, so the cast names none. The save needs the id to find the unit again.
    pub(super) fn named_target(&self, saved: u32) -> u32 {
        if self.kind.map(target_kind) == Some(TargetKind::Unit) {
            saved
        } else {
            u32::MAX
        }
    }

    pub fn assets(&self) -> impl Iterator<Item = ClassAsset> {
        use ClassAsset::*;
        let [e1, e2, e3, e4] = self.effects.map(|effect| effect.map(Effect));
        let [sound, secondary] = self.sounds.map(|sound| sound.map(Sound));
        let [unit, buttons] = [Unit(self.unit_class), Buttons(self.unit_class)].map(Some);
        let items = match self.kind {
            Some(Calamity::kCalamityCloaking) => ordered([e1, sound]),
            Some(
                Calamity::kCalamityAreaEffect
                | Calamity::kCalamityAEExtraDamage
                | Calamity::kCalamityAEMindControl
                | Calamity::kCalamityDropObject
                | Calamity::kCalamityLogicBomb,
            ) => ordered([e1, e2, e3, sound]),
            Some(Calamity::kCalamityEarthquake) => ordered([e2, e1, sound]),
            Some(Calamity::kCalamityFire) => ordered([e1, e2, sound]),
            Some(Calamity::kCalamityHurricane) => ordered([e2, e3, sound, unit, buttons]),
            Some(Calamity::kCalamityLeprosy) => ordered([e1, sound]),
            Some(Calamity::kCalamityMeteorStorm) => ordered([sound, unit]),
            Some(Calamity::kCalamityMorale) => ordered([e1, sound, secondary]),
            Some(Calamity::kCalamityPlague) => ordered([e1, sound, secondary]),
            Some(Calamity::kCalamityTeleport) => ordered([e2, e1, sound, secondary]),
            Some(Calamity::kCalamityTimeWarp) => ordered([e1, e2, e3, e4, sound, secondary]),
            Some(Calamity::kCalamityVolcano) => ordered([e1, e2, e3, e4, sound, unit, buttons]),
            _ => ordered([]),
        };
        items.into_iter().flatten()
    }
    /// What the class owns. Its effects belong to the db table.
    pub fn releases(&self) -> Option<Release> {
        match self.kind {
            Some(
                Calamity::kCalamityAreaEffect
                | Calamity::kCalamityAEExtraDamage
                | Calamity::kCalamityAEMindControl
                | Calamity::kCalamityFire
                | Calamity::kCalamityLeprosy
                | Calamity::kCalamityPlague,
            ) => Some(Release::Functor),
            Some(Calamity::kCalamityVolcano) => self.sounds[0].map(Release::Sample),
            _ => None,
        }
    }
}
#[test]
fn preload_preserves_class_order_and_skips_absent_media() {
    use ClassAsset::*;
    let effect = |handle| Effect(GraphicEffectId::from_handle(handle).unwrap());
    let sound = |handle| Sound(crate::ids::SoundObjectHandle::fixture(handle));
    let mut row = ClassSnapshot {
        kind: Some(Calamity::kCalamityHurricane),
        effects: [11, 22, 33, 0].map(GraphicEffectId::from_handle),
        sounds: [55, 66].map(crate::ids::SoundObjectHandle::from_raw),
        unit_class: Some(ClassId::new(77)),
        ..Default::default()
    };
    assert_eq!(
        row.assets().collect::<Vec<_>>(),
        [effect(22), effect(33), sound(55), Unit(row.unit_class), Buttons(row.unit_class)]
    );
    row.kind = Some(Calamity::kCalamityTimeWarp);
    row.effects[1] = None;
    assert_eq!(row.assets().collect::<Vec<_>>(), [effect(11), effect(33), sound(55), sound(66)]);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Playback {
    Silent,
    Node,
    AtTarget,
}

/// What the class's `PlaySound` did.
pub fn sound_mode(class_enum: Calamity) -> Playback {
    match class_enum {
        Calamity::kCalamityEarthquake | Calamity::kCalamityHurricane | Calamity::kCalamityVolcano => Playback::Node,
        Calamity::kCalamityMeteorStorm => Playback::AtTarget,
        _ => Playback::Silent,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Phase {
    Start,
    Stop,
    Update { elapsed: f32 },
}

/// The calamity's members a class's `Reset(calamity)` reads and sets, in and out, and the target unit's view.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeCalamityReset {
    /// In: the calamity has a target unit; its tile (`None` off the map) and hit points.
    pub has_target: bool,
    pub target_tile: Option<[i32; 2]>,
    pub target_hit_points: i32,
    /// In and out: the calamity's placeholders and remembered tile.
    pub bool1: bool,
    pub bool2: bool,
    pub float1: f32,
    pub int1: i32,
    pub int2: i32,
    pub tile_x: i32,
    pub tile_y: i32,
    /// Out: `int1` is to be a new contagion helper of the class's functor for the calamity and its target.
    pub create_helper: bool,
}

/// `Reset(calamity)` of the class.
pub fn reset(class_enum: Calamity, r: &mut EeCalamityReset) {
    match class_enum {
        Calamity::kCalamityAEExtraDamage | Calamity::kCalamityAEMindControl | Calamity::kCalamityTeleport => {
            r.bool1 = false;
            r.bool2 = false;
        }
        Calamity::kCalamityEarthquake => r.float1 = 0.0,
        Calamity::kCalamityFire | Calamity::kCalamityPlague => r.create_helper = true,
        Calamity::kCalamityHurricane => r.int1 = 0,
        Calamity::kCalamityLeprosy | Calamity::kCalamityMorale => r.bool1 = false,
        Calamity::kCalamityTimeWarp => {
            if r.has_target {
                if let Some([x, y]) = r.target_tile.filter(|_| r.target_hit_points > 0) {
                    r.tile_x = x;
                    r.tile_y = y;
                    r.bool1 = false;
                    r.bool2 = false;
                } else {
                    r.int2 = -1;
                    r.bool1 = true;
                    r.bool2 = true;
                }
            }
            r.float1 = 0.0;
        }
        _ => {}
    }
}

/// Whether the unit class's `IsValidTarget` asked its functor (`CanInfect`) instead of the shared rule.
pub fn targets_by_functor(class_enum: Calamity) -> bool {
    matches!(class_enum, Calamity::kCalamityFire | Calamity::kCalamityPlague)
}

/// The location class's own fields of its `IsValidLocation` question (`EeCalamityCast`): the radius in tiles, the
/// hurricane's water flag and map area, the meteor storm's space terrain (`space_terrain`, the C++'s
/// `TerrainType::SPACE`); and the unit class it places (the hurricane's and the volcano's).
pub fn cast_fields(
    fields: &EeCalamityClassFields,
    cast: &mut crate::tech::calamity_cast::EeCalamityCast,
    space_terrain: TerrainType,
) -> Option<ClassId> {
    match fields.class_enum {
        Some(
            Calamity::kCalamityAreaEffect
            | Calamity::kCalamityAEExtraDamage
            | Calamity::kCalamityAEMindControl
            | Calamity::kCalamityLeprosy,
        ) => {
            cast.radius = fields.radius_tiles as u32;
            None
        }
        Some(Calamity::kCalamityHurricane) => {
            cast.over_water = fields.over_water;
            cast.area = fields.area as i32;
            fields.unit_class_index
        }
        Some(Calamity::kCalamityMeteorStorm) => {
            cast.space_terrain = space_terrain;
            None
        }
        Some(Calamity::kCalamityVolcano) => fields.unit_class_index,
        _ => None,
    }
}

#[cfg(test)]
#[path = "calamity_class_tests.rs"]
mod tests;
