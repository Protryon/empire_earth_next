//! The event effects' arithmetic and dispatch (`src/Empire Earth/Scenario Manager/EEEvent.cpp`). An effect record
//! (`EEEventEffect`, a dbeffects row) changes a value in one of three ways, tested in this order: an offset added to
//! the current value, a factor of the class's base value added to the current value, or a value set outright; with
//! all three 0 the float form gives 0 and the integer form 0.

use crate::game_ids::{ArmorKind, TerrainType};
use crate::ids::{ClassId, TechnologyId};
use crate::tech::{ftol, um_ceil};
use crate::tech_tree_ids::EETechEffectKind;

/// The three ways an effect changes a value (`EEEventEffect::mValue`, `offset`, `factor`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeTechEffectValues {
    pub value: f32,
    pub offset: f32,
    pub factor: f32,
}

/// `EEApplyEventEffect(float, float, EEEventEffect*)`: `base + offset`, `value * factor + base`, or the set value.
pub fn apply_f32(value: f32, base: f32, effect: &EeTechEffectValues) -> f32 {
    if effect.offset != 0.0 {
        base + effect.offset
    } else if effect.factor != 0.0 {
        value * effect.factor + base
    } else if effect.value != 0.0 {
        effect.value
    } else {
        0.0
    }
}

/// `EEApplyEventEffect(long, long, EEEventEffect*)`: as [`apply_f32`] on integers; the offset and the set value are cast
/// toward zero, the factor's product rounded up by 0.0001 first.
pub fn apply_i32(value: i32, base: i32, effect: &EeTechEffectValues) -> i32 {
    if effect.offset != 0.0 {
        ftol(effect.offset).wrapping_add(base)
    } else if effect.factor != 0.0 {
        ftol(value as f32 * effect.factor + 0.0001).wrapping_add(base)
    } else if effect.value != 0.0 {
        ftol(effect.value)
    } else {
        0
    }
}

/// `ApplyEventGatherRate`: one gather time of an upgrade: the offset added, the factor of the class's time added, or
/// the value set; unchanged when all three are 0.
pub fn gather_time(current: i32, class_time: i32, effect: &EeTechEffectValues) -> i32 {
    if effect.offset != 0.0 {
        current.wrapping_add(ftol(effect.offset))
    } else if effect.factor != 0.0 {
        current.wrapping_add(ftol(class_time as f32 * effect.factor))
    } else if effect.value != 0.0 {
        ftol(effect.value)
    } else {
        current
    }
}

/// Attribute 6: the new maximum hit points. The base is the class's hit points scaled by the game variant's factor for
/// the unit type, the current maximum the upgrade's; never below 1.
pub fn max_hit_points(
    class_hit_points: i32,
    variant_factor: f32,
    old_maximum: u32,
    effect: &EeTechEffectValues,
) -> i32 {
    let base = ftol((variant_factor + 1.0) * class_hit_points as f32);
    let maximum = apply_i32(base, old_maximum as i32, effect);
    if maximum <= 1 {
        1
    } else {
        maximum
    }
}

/// Attributes 6 and 10: a unit's hit points (or flight time) kept in proportion to the new maximum,
/// `(float)UMCeil((float)value / oldMaximum * newMaximum)`; the caller casts it toward zero.
pub fn rescale(value: i32, old_maximum: u32, new_maximum: i32) -> f32 {
    um_ceil(value as f32 / old_maximum as f32 * new_maximum as f32) as f32
}

/// Attribute 23: the player's population limit bonus plus the offset.
pub fn population_bonus(bonus: i32, effect: &EeTechEffectValues) -> i32 {
    bonus.wrapping_add(ftol(effect.offset))
}

/// Attribute 42's terrain types (`terrain_type`): 0..16.
pub fn terrain_type_valid(terrain: TerrainType) -> bool {
    (0..TerrainType::COUNT).contains(&terrain.raw())
}

/// Attribute 42 and the pathfinding functor: a terrain type allowed (its bit set) or forbidden in an upgrade's mask.
pub fn terrain_mask(mask: u32, terrain: TerrainType, allowed: bool) -> u32 {
    if allowed {
        mask | terrain.bit()
    } else {
        mask & !terrain.bit()
    }
}

/// An index into the seven gather times of a class or its upgrade.
/// These slots have their own numbering in the effects table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GatherSlot(u8);

impl GatherSlot {
    pub(super) fn new(index: i32) -> Option<Self> {
        (0..7).contains(&index).then_some(Self(index as u8))
    }

    pub(crate) fn index(self) -> usize {
        self.0 as usize
    }
}

/// A player effect applies once. Class effects apply to each selected upgrade.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectAttribute {
    Player(PlayerAttribute),
    Class(ClassAttributeOp),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerAttribute {
    /// 23: the population limit bonus ([`population_bonus`])
    PopulationBonus,
    /// 38: the tribute fee, set to the factor
    TributeFee,
    /// 39: the player's flag `bb44`
    PlayerFlag,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassAttributeOp {
    /// An unrecognized attribute returns 9.
    Unknown,
    /// Attributes 22, 24, 25, 34 and 35 do nothing.
    Nothing,
    /// 1: attack (float; the class's integer attack as the base value)
    Attack,
    /// 2: reload time (integer)
    ReloadTime,
    /// 3: range (float, through `SetRange`)
    Range,
    /// 4: line of sight (float), the player's units of the type off the sight grid and back
    LineOfSight,
    /// 5: area effect (float)
    AreaEffect,
    /// 6: maximum hit points ([`max_hit_points`]), the living built units rescaled
    MaxHitPoints,
    /// 9: maximum velocity (float, through `SetMaxVelocity`)
    MaxVelocity,
    /// 10: flight time (integer), the flying units rescaled
    FlightTime,
    /// 11: leadership (float; the class's integer leadership as the base value)
    Leadership,
    /// Attributes 16 through 21 use the integer class armor as the base.
    Armor(ArmorKind),
    /// Attributes 26 through 29 and 31 through 33 change one [`gather_time`].
    GatherTime(GatherSlot),
    /// 36: converts priests
    ConvertsPriests,
    /// 37: converts buildings
    ConvertsBuildings,
    /// 40: the area effect template, the living units' area effects rebuilt
    AreaEffectTemplate,
    /// 41: power regeneration (integer)
    PowerRegeneration,
    /// 42: a terrain type allowed or forbidden ([`terrain_mask`])
    Terrain,
    /// 43: regeneration (integer)
    Regeneration,
    /// 44: power (integer)
    Power,
    /// 45: the upgrade's name, the string `lrintf(value)`
    Name,
}

/// Resolve the attribute number in a table record before selecting its targets.
pub fn attribute(attribute: i32) -> EffectAttribute {
    use ClassAttributeOp::*;
    EffectAttribute::Class(match attribute {
        1 => Attack,
        2 => ReloadTime,
        3 => Range,
        4 => LineOfSight,
        5 => AreaEffect,
        6 => MaxHitPoints,
        9 => MaxVelocity,
        10 => FlightTime,
        11 => Leadership,
        16 => Armor(ArmorKind::Shock),
        17 => Armor(ArmorKind::Pierce),
        18 => Armor(ArmorKind::Arrow),
        19 => Armor(ArmorKind::Gun),
        20 => Armor(ArmorKind::Missile),
        21 => Armor(ArmorKind::Laser),
        22 | 24 | 25 | 34 | 35 => Nothing,
        23 => return EffectAttribute::Player(PlayerAttribute::PopulationBonus),
        26 => GatherTime(GatherSlot(0)),
        27 => GatherTime(GatherSlot(1)),
        28 => GatherTime(GatherSlot(2)),
        29 => GatherTime(GatherSlot(3)),
        31 => GatherTime(GatherSlot(4)),
        32 => GatherTime(GatherSlot(5)),
        33 => GatherTime(GatherSlot(6)),
        36 => ConvertsPriests,
        37 => ConvertsBuildings,
        38 => return EffectAttribute::Player(PlayerAttribute::TributeFee),
        39 => return EffectAttribute::Player(PlayerAttribute::PlayerFlag),
        40 => AreaEffectTemplate,
        41 => PowerRegeneration,
        42 => Terrain,
        43 => Regeneration,
        44 => Power,
        45 => Name,
        _ => Unknown,
    })
}

/// `EEEvent::RunEffect`'s dispatch: which handler runs an effect of a kind.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeTechEffectHandler {
    /// a bad effect index, or an effect that does not run while a saved game loads: the result 9
    Refused = 0,
    /// an unknown kind: the result 3
    UnknownKind,
    /// the result 0 without a handler (kind 22; kind 19 while events are off or a saved game loads)
    Nothing,
    /// kind 7: `EEEventKind7` (an empty handler)
    Kind7,
    /// kind 2: `ApplyEventAttribute`
    Attribute,
    /// kind 8: `SetEventPrerequisite`
    Prerequisite,
    /// kind 9: `MakeEventTechnologyObsolete`
    Obsolete,
    /// kind 6: `SetEventUnitModel`
    UnitModel,
    /// kinds 12..14: `SetEventTechTreeMedia`
    TechTreeMedia,
    /// kind 10: `ResearchEventTechnology`
    Research,
    /// kind 1: `SetEventButton`
    Button,
    /// kind 11: `PlayEventSound`
    Sound,
    /// kinds 15..18, 20, 21: `SetEventUnitSound`
    UnitSound,
    /// kind 19: `ConvertEventUnits`
    ConvertUnits,
}

/// `RunEffect`: the handler of an effect. `known`: the index names an effect; `loading`: `gLoadingSavedGame`;
/// `run_on_load`: the effect's `run_on_load`; `events_enabled`: `gEventsEnabled`.
pub fn effect_handler(
    known: bool,
    kind: Option<EETechEffectKind>,
    loading: bool,
    run_on_load: u8,
    events_enabled: bool,
) -> EeTechEffectHandler {
    use EeTechEffectHandler as H;
    if !known || (loading && run_on_load != 1) {
        return H::Refused;
    }
    use EETechEffectKind::*;
    let Some(kind) = kind else { return H::UnknownKind };
    match kind {
        kTechEffectAttribute => H::Attribute,
        kTechEffectPrerequisite => H::Prerequisite,
        kTechEffectObsolete => H::Obsolete,
        kTechEffectUnitModel => H::UnitModel,
        kTechEffectBackground | kTechEffectBackground2 | kTechEffectBackground3 => H::TechTreeMedia,
        kTechEffectResearch => H::Research,
        kTechEffectButton => H::Button,
        kTechEffectEmpty7 => H::Kind7,
        kTechEffectNothing22 => H::Nothing,
        kTechEffectSound => H::Sound,
        kTechEffectAcknowledgeSound
        | kTechEffectCreationSound
        | kTechEffectDeathSound
        | kTechEffectSelectionSound
        | kTechEffectAcknowledgeSound2
        | kTechEffectSelectionSound2 => H::UnitSound,
        kTechEffectConvertUnits if events_enabled && !loading => H::ConvertUnits,
        kTechEffectConvertUnits => H::Nothing,
    }
}

/// What an effect reads of one unit it walks (`EEUnit` and its `EEComplexUnit`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeTechUnitView {
    pub unit_type: ClassId,
    pub hit_points: i32,
    /// The complex unit's flight time (0 without one).
    pub flight_time: i32,
    /// The unit has a complex unit.
    pub complex: bool,
    /// Its complex unit is built.
    pub built: bool,
    /// It is on a tile (`tile_node`).
    pub on_tile: bool,
    /// It is carried (`previous_part`).
    pub carried: bool,
}

/// Which walk of `ApplyEventAttribute` a unit is in (`unit_step`).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeTechUnitWalk {
    /// The player's units, for the hit point rescale (built ones only).
    HitPoints = 0,
    /// The pending units, for the hit point rescale (the built test at the write).
    PendingHitPoints,
    /// The player's or the pending units, for the flight time rescale.
    FlightTime,
}

/// One unit of a rescale walk: whether it is rescaled (`EVHP`), whether the new value is written, and the value.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeTechUnitStep {
    pub rescaled: bool,
    pub applies: bool,
    pub pad: [u8; 2],
    /// `rescale`'s amount.
    pub amount: f32,
    /// The amount's C cast (the value written).
    pub value: i32,
}

/// One unit of the maximum hit point or flight time rescale (`ApplyEventAttribute`, attributes 6 and 9): the unit
/// of `class_type` qualifies as the C++'s loop tests it, its value in proportion to the new maximum.
pub fn unit_step(
    walk: EeTechUnitWalk,
    unit: &EeTechUnitView,
    class_type: ClassId,
    old_maximum: u32,
    new_maximum: i32,
) -> EeTechUnitStep {
    let EeTechUnitView { complex, built, .. } = *unit;
    let skip = match walk {
        EeTechUnitWalk::HitPoints => unit.unit_type != class_type || !(unit.hit_points > 0) || (complex && !built),
        EeTechUnitWalk::PendingHitPoints => unit.unit_type != class_type || !(unit.hit_points > 0),
        EeTechUnitWalk::FlightTime => unit.unit_type != class_type || !(unit.hit_points > 0) || !complex,
    };
    if skip {
        return EeTechUnitStep::default();
    }
    let current = if walk == EeTechUnitWalk::FlightTime { unit.flight_time } else { unit.hit_points };
    let amount = rescale(current, old_maximum, new_maximum);
    let applies = match walk {
        EeTechUnitWalk::HitPoints => unit.hit_points > 0,
        EeTechUnitWalk::PendingHitPoints => unit.hit_points > 0 && (!complex || built),
        EeTechUnitWalk::FlightTime => unit.flight_time > 0,
    };
    EeTechUnitStep { rescaled: true, applies, pad: [0; 2], amount, value: crate::tech::ftol(amount) }
}

/// The line of sight walk (attribute 3): the units of the class's type turn their sight off and on.
pub fn sight_applies(unit: &EeTechUnitView, class_type: ClassId) -> bool {
    unit.unit_type == class_type
}

/// `SetEventAreaEffect`'s walk: the living complex units of the class's type rebuild their area effects.
pub fn area_effect_applies(unit: &EeTechUnitView, class_type: ClassId) -> bool {
    unit.unit_type == class_type && unit.complex && unit.hit_points > 0
}

/// `ConvertEventUnits`' decisions around its walk.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeTechConversion {
    /// Only the given unit (in the effect's set, by a unit tech): else every unit of the class, after the upgrade
    /// levels and the queued technology are carried over.
    pub single: bool,
    /// The new class's tech node gets a research delay (one unit converted, the new class exists).
    pub delay_new_class: bool,
    /// The queued improvements move to the new class.
    pub move_queued: bool,
    /// The new units take their class's behaviour ([`is_conscription`]).
    pub set_behavior: bool,
}

/// Whether the technology calls citizens up as soldiers: conscription's upgrade, and a number that the tables have no
/// row for but the game always treated the same.
pub fn is_conscription(id: TechnologyId) -> bool {
    id == ee_data::known::tech::CONSCRIPTION_UPGRADE || id == TechnologyId::new(1043)
}

/// `ConvertEventUnits`: `has_unit` a unit was given, `in_set` it is in the effect's set (asked only for a unit
/// tech), `has_class` the new class exists, `id` the tech.
pub fn conversion(has_unit: bool, in_set: bool, has_class: bool, id: TechnologyId) -> EeTechConversion {
    let single = has_unit && in_set;
    EeTechConversion {
        single,
        delay_new_class: has_class && single,
        move_queued: !single,
        set_behavior: is_conscription(id),
    }
}

/// A unit of `ConvertEventUnits`' walk: 0 dead (skipped), 1 kept (a carried unit on a tile), 2 replaced.
pub fn conversion_unit(unit: &EeTechUnitView) -> u32 {
    if !(unit.hit_points > 0) {
        0
    } else if !unit.on_tile || !unit.carried {
        2
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fx(value: f32, offset: f32, factor: f32) -> EeTechEffectValues {
        EeTechEffectValues { value, offset, factor }
    }

    #[test]
    fn the_float_form_tests_offset_then_factor_then_value() {
        assert_eq!(apply_f32(10.0, 12.0, &fx(3.0, 2.0, 0.5)), 14.0);
        assert_eq!(apply_f32(10.0, 12.0, &fx(3.0, 0.0, 0.5)), 17.0);
        assert_eq!(apply_f32(10.0, 12.0, &fx(3.0, 0.0, 0.0)), 3.0);
        assert_eq!(apply_f32(10.0, 12.0, &fx(0.0, 0.0, 0.0)), 0.0);
        assert_eq!(apply_f32(10.0, 12.0, &fx(0.0, -12.0, 0.0)), 0.0);
        // -0.0 compares equal to 0: the next way is taken
        assert_eq!(apply_f32(10.0, 12.0, &fx(1.0, -0.0, 0.0)), 1.0);
        // the product, then the sum, in f32
        let v = 0.1f32;
        assert_eq!(apply_f32(v, 0.2, &fx(0.0, 0.0, 0.3)).to_bits(), (v * 0.3 + 0.2).to_bits());
    }

    #[test]
    fn the_integer_form_truncates_and_rounds_the_product_up_a_little() {
        assert_eq!(apply_i32(10, 12, &fx(3.0, 2.9, 0.5)), 14);
        assert_eq!(apply_i32(10, 12, &fx(3.0, -2.9, 0.5)), 10);
        assert_eq!(apply_i32(10, 12, &fx(3.0, 0.0, 0.5)), 17);
        // 0.7 * 10 = 6.9999995 in f32; + 0.0001 makes it 7
        assert_eq!(apply_i32(10, 0, &fx(0.0, 0.0, 0.7)), 7);
        assert_eq!(apply_i32(10, 12, &fx(3.7, 0.0, 0.0)), 3);
        assert_eq!(apply_i32(10, 12, &fx(0.0, 0.0, 0.0)), 0);
        assert_eq!(apply_i32(10, i32::MAX, &fx(0.0, 1.0, 0.0)), i32::MIN);
        assert_eq!(apply_i32(10, 0, &fx(0.0, f32::NAN, 0.0)), i32::MIN);
    }

    #[test]
    fn gather_times_add_or_set() {
        assert_eq!(gather_time(100, 80, &fx(0.0, -10.5, 0.0)), 90);
        assert_eq!(gather_time(100, 80, &fx(0.0, 0.0, -0.25)), 80);
        assert_eq!(gather_time(100, 80, &fx(55.9, 0.0, 0.0)), 55);
        assert_eq!(gather_time(100, 80, &fx(0.0, 0.0, 0.0)), 100);
    }

    #[test]
    fn maximum_hit_points_scale_the_class_and_stay_positive() {
        assert_eq!(max_hit_points(100, 0.0, 100, &fx(0.0, 0.0, 0.2)), 120);
        assert_eq!(max_hit_points(100, 0.5, 150, &fx(0.0, 0.0, 0.2)), 180);
        assert_eq!(max_hit_points(100, 0.0, 100, &fx(0.0, -500.0, 0.0)), 1);
        assert_eq!(max_hit_points(100, 0.0, 100, &fx(0.0, 0.0, 0.0)), 1);
        assert_eq!(max_hit_points(100, 0.0, 100, &fx(250.0, 0.0, 0.0)), 250);
    }

    #[test]
    fn rescaling_keeps_the_proportion_rounded_up() {
        assert_eq!(rescale(50, 100, 120), 60.0);
        assert_eq!(rescale(33, 100, 120), 40.0); // 39.6 -> 40
        assert_eq!(rescale(1, 3, 2), 1.0); // 0.6666 -> 1
        assert_eq!(rescale(0, 100, 120), 0.0);
        assert_eq!(rescale(7, 10, 15).to_bits(), 11.0f32.to_bits()); // 10.5: lrintf 10, then up
    }

    #[test]
    fn terrain_masks() {
        assert_eq!(terrain_mask(0, TerrainType::new(3), true), 8);
        assert_eq!(terrain_mask(8, TerrainType::new(3), true), 8);
        assert_eq!(terrain_mask(0xff, TerrainType::new(3), false), 0xf7);
        assert_eq!(terrain_mask(0, TerrainType::new(16), true), 0x10000);
        assert!(terrain_type_valid(TerrainType::LAND) && terrain_type_valid(TerrainType::new(16)));
        assert!(!terrain_type_valid(TerrainType::new(-1)) && !terrain_type_valid(TerrainType::new(17)));
        assert_eq!(population_bonus(5, &fx(0.0, 10.9, 0.0)), 15);
    }

    #[test]
    fn attributes_map_to_the_stats() {
        use ClassAttributeOp as Op;
        use EffectAttribute::{Class, Player};
        assert_eq!(attribute(1), Class(Op::Attack));
        let slots = [0, 2, 1, 3, 5, 4];
        for (number, slot) in (16..=21).zip(slots) {
            let Class(Op::Armor(kind)) = attribute(number) else { panic!("missing armor {number}") };
            assert_eq!(kind.index(), slot);
        }
        for (slot, number) in [26, 27, 28, 29, 31, 32, 33].into_iter().enumerate() {
            let Class(Op::GatherTime(kind)) = attribute(number) else { panic!("missing gather time {number}") };
            assert_eq!(kind.index(), slot);
            assert_eq!(GatherSlot::new(slot as i32), Some(kind));
        }
        for n in [-1, 7, 256, i32::MAX] {
            assert_eq!(GatherSlot::new(n), None);
        }
        for a in [7, 8, 12, 13, 14, 15, 30, 46, -1, 0] {
            assert_eq!(attribute(a), Class(Op::Unknown), "{a}");
        }
        for a in [22, 24, 25, 34, 35] {
            assert_eq!(attribute(a), Class(Op::Nothing));
        }
        assert_eq!(attribute(23), Player(PlayerAttribute::PopulationBonus));
        assert_eq!(attribute(38), Player(PlayerAttribute::TributeFee));
        assert_eq!(attribute(39), Player(PlayerAttribute::PlayerFlag));
    }

    #[test]
    fn effects_dispatch_by_kind() {
        use EETechEffectKind as Kind;
        use EeTechEffectHandler as H;
        assert_eq!(effect_handler(false, Some(Kind::kTechEffectAttribute), false, 0, true), H::Refused);
        assert_eq!(effect_handler(true, Some(Kind::kTechEffectAttribute), true, 0, true), H::Refused);
        assert_eq!(effect_handler(true, Some(Kind::kTechEffectAttribute), true, 1, true), H::Attribute);
        assert_eq!(effect_handler(true, Some(Kind::kTechEffectConvertUnits), false, 0, true), H::ConvertUnits);
        assert_eq!(effect_handler(true, Some(Kind::kTechEffectConvertUnits), false, 0, false), H::Nothing);
        assert_eq!(effect_handler(true, Some(Kind::kTechEffectConvertUnits), true, 1, true), H::Nothing);
        assert_eq!(effect_handler(true, Some(Kind::kTechEffectEmpty7), false, 0, true), H::Kind7);
        assert_eq!(effect_handler(true, Some(Kind::kTechEffectNothing22), false, 0, true), H::Nothing);
        assert_eq!(effect_handler(true, Kind::from_id(13), false, 0, true), H::TechTreeMedia);
        assert_eq!(effect_handler(true, Kind::from_id(20), false, 0, true), H::UnitSound);
        assert_eq!(effect_handler(true, Kind::from_id(19 + 4), false, 0, true), H::UnknownKind);
        assert_eq!(effect_handler(true, Kind::from_id(0), false, 0, true), H::UnknownKind);
        assert_eq!(effect_handler(true, Kind::from_id(3), false, 0, true), H::UnknownKind);
    }
    #[test]
    fn rescale_walks_take_the_units_the_cpp_loops_take() {
        let unit = |unit_type, hit_points, flight_time, of: EeTechUnitView| EeTechUnitView {
            unit_type,
            hit_points,
            flight_time,
            ..of
        };
        let plain = EeTechUnitView::default();
        let complex = EeTechUnitView { complex: true, ..plain };
        let built = EeTechUnitView { built: true, ..complex };
        // a built unit of the class: rescaled 50 of 100 -> 150, written
        let s = unit_step(EeTechUnitWalk::HitPoints, &unit(ClassId::new(7), 50, 0, built), ClassId::new(7), 100, 150);
        assert!(s.rescaled && s.applies);
        assert_eq!((s.amount, s.value), (rescale(50, 100, 150), crate::tech::ftol(rescale(50, 100, 150))));
        // another class, a dead unit, an unbuilt complex unit: not visited
        assert!(
            !unit_step(EeTechUnitWalk::HitPoints, &unit(ClassId::new(8), 50, 0, built), ClassId::new(7), 100, 150)
                .rescaled
        );
        assert!(
            !unit_step(EeTechUnitWalk::HitPoints, &unit(ClassId::new(7), 0, 0, built), ClassId::new(7), 100, 150)
                .rescaled
        );
        assert!(
            !unit_step(EeTechUnitWalk::HitPoints, &unit(ClassId::new(7), 50, 0, complex), ClassId::new(7), 100, 150)
                .rescaled
        );
        // a pending unbuilt unit is rescaled but not written
        let s = unit_step(
            EeTechUnitWalk::PendingHitPoints,
            &unit(ClassId::new(7), 50, 0, complex),
            ClassId::new(7),
            100,
            150,
        );
        assert!(s.rescaled && !s.applies);
        // a plain (not complex) pending unit is written
        assert!(
            unit_step(
                EeTechUnitWalk::PendingHitPoints,
                &unit(ClassId::new(7), 50, 0, plain),
                ClassId::new(7),
                100,
                150
            )
            .applies
        );
        // flight time: complex units only, written while it flies
        let s =
            unit_step(EeTechUnitWalk::FlightTime, &unit(ClassId::new(7), 10, 300, complex), ClassId::new(7), 600, 900);
        assert!(s.rescaled && s.applies);
        assert_eq!(s.value, crate::tech::ftol(rescale(300, 600, 900)));
        assert!(
            !unit_step(EeTechUnitWalk::FlightTime, &unit(ClassId::new(7), 10, 0, complex), ClassId::new(7), 600, 900)
                .applies
        );
        assert!(
            !unit_step(EeTechUnitWalk::FlightTime, &unit(ClassId::new(7), 10, 300, plain), ClassId::new(7), 600, 900)
                .rescaled
        );
    }

    #[test]
    fn sight_area_and_conversion_walks() {
        let unit = |unit_type, hit_points, of: EeTechUnitView| EeTechUnitView { unit_type, hit_points, ..of };
        let plain = EeTechUnitView::default();
        let complex = EeTechUnitView { complex: true, ..plain };
        let on_tile = EeTechUnitView { on_tile: true, ..plain };
        assert!(sight_applies(&unit(ClassId::new(3), 0, plain), ClassId::new(3)));
        assert!(!sight_applies(&unit(ClassId::new(4), 10, plain), ClassId::new(3)));
        assert!(area_effect_applies(&unit(ClassId::new(3), 1, complex), ClassId::new(3)));
        assert!(!area_effect_applies(&unit(ClassId::new(3), 1, plain), ClassId::new(3)));
        assert!(!area_effect_applies(&unit(ClassId::new(3), 0, complex), ClassId::new(3)));
        let c = conversion(true, true, true, TechnologyId::new(0x413));
        assert_eq!(c, EeTechConversion { single: true, delay_new_class: true, move_queued: false, set_behavior: true });
        let c = conversion(true, false, true, TechnologyId::new(5));
        assert_eq!(
            c,
            EeTechConversion { single: false, delay_new_class: false, move_queued: true, set_behavior: false }
        );
        assert!(conversion(false, true, true, TechnologyId::new(0x138d)).set_behavior);
        assert!(!conversion(true, true, false, TechnologyId::new(1)).delay_new_class);
        assert_eq!(conversion_unit(&unit(ClassId::new(1), 0, plain)), 0);
        assert_eq!(conversion_unit(&unit(ClassId::new(1), 5, on_tile)), 2);
        assert_eq!(conversion_unit(&unit(ClassId::new(1), 5, EeTechUnitView { carried: true, ..plain })), 2);
        assert_eq!(conversion_unit(&unit(ClassId::new(1), 5, EeTechUnitView { carried: true, ..on_tile })), 1);
    }
}
