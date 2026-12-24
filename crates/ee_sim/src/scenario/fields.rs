//! The scenario elements' numbers as records the C++ classes derive from (`class EESMEffect : public
//! EeScenarioEffectFields`, ee/EESMEffect.h; the condition's and the object's the same): the fields keep their C++
//! names and types (`unsigned long`, `long`, `float`, `bool`), so every C++ reader is unchanged, and the defaults,
//! saves and index upkeep are these functions. The strings and id lists stay members of the C++ class (the
//! [`crate::stream`] reaches them by slot).

// `c_ulong` and `c_long` are 32 bits on Windows and 64 elsewhere: the casts to the 32-bit records are needed there
#![allow(clippy::unnecessary_cast)]

use crate::scenario::condition::EeScenarioCondition;
use crate::scenario::kinds::{Comparison, ConditionKind, EffectKind, Join};
use crate::scenario::lists::ScenarioElementKind;
use crate::scenario::object::EeScenarioObjectFilter;

impl From<&EeScenarioConditionFields> for EeScenarioCondition {
    /// The condition's test record (each field as the C++'s 32-bit cast).
    fn from(c: &EeScenarioConditionFields) -> Self {
        EeScenarioCondition {
            kind: ConditionKind::from_code(c.kind),
            op: Comparison::from_code(c.operator),
            difficulty: c.difficulty as u32,
            diplomacy: c.diplomacy as u32,
            attribute: c.attribute as u32,
            other_attribute: c.other_attribute as u32,
            technology: c.technology as i32,
            amount: c.amount as u32,
            object_index: c.object_index as u32,
            player: c.player as u32,
            other_player: c.other_player as u32,
            min_time: c.min_time as u32,
            max_time: c.max_time as u32,
            hour: c.hour as u32,
            trigger: c.trigger as u32,
            is_trigger_on: c.is_trigger_on,
            has_trigger_fired: c.has_trigger_fired,
            uses_difficulty: c.uses_difficulty,
            uses_elapsed_time: c.uses_elapsed_time,
            uses_hour: c.uses_hour,
            uses_player_attribute: c.uses_player_attribute,
        }
    }
}

impl From<&EeScenarioObjectFields> for EeScenarioObjectFilter {
    /// The object's class filter (class, family, parent as the C++'s 32-bit casts).
    fn from(o: &EeScenarioObjectFields) -> Self {
        EeScenarioObjectFilter { class: o.class as u32, family: o.family as u32, parent: o.parent as u32 }
    }
}

/// `EESMEffect`'s numbers, in the class's order.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeScenarioEffectFields {
    pub player_attribute: u32,
    pub diplomacy: u32,
    pub uld0: u32,
    pub message_player: u32,
    pub new_owner: u32,
    pub player: u32,
    pub diplomacy_player: u32,
    pub ai_action: u32,
    pub ai_attribute: u32,
    pub ai_toggle: u32,
    pub media_action: u32,
    pub ulf4: u32,
    pub player_action: u32,
    pub trigger_state: u32,
    pub kind: u32,
    pub object_action: u32,
    pub attribute_mode: u32,
    pub technology: i32,
    pub float_value: f32,
    pub int_value1: i32,
    pub int_value2: i32,
    pub attribute_player: i32,
    pub target_area: u32,
    pub target_object: u32,
    pub placed_effect: u32,
    pub place_area: u32,
    pub place_object: u32,
    pub daylight_hour: u32,
    pub cycle_time: u32,
    pub game_action: u32,
    pub duration: u32,
    pub text_object: u32,
    pub attribute: u32,
    pub attribute_amount: u32,
    pub attribute_unit_type: u32,
    pub attribute_unit: u32,
    pub object: u32,
    pub stance: u32,
    pub task_action: u32,
    pub task_area: u32,
    pub task_object: u32,
    pub civ_points: u32,
    pub player_attribute_mode: u32,
    pub player_attribute_amount: u32,
    pub location_area: u32,
    pub location_object: u32,
    pub trigger: u32,
    pub id: u32,
    pub is_on: bool,
    pub uses_target_area: bool,
    pub is_attack: bool,
    pub uses_favorites: bool,
    pub is_add_target: bool,
    pub b18d: bool,
    pub is_clear_text: bool,
    pub uses_location_area: bool,
    pub uses_percent: bool,
    pub is_add_technology: bool,
    pub uses_place_area: bool,
    pub b193: bool,
}

/// `EESMCondition`'s numbers, in the class's order.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScenarioConditionFields {
    pub kind: u32,
    pub operator: u32,
    pub difficulty: u32,
    pub diplomacy: u32,
    pub attribute: u32,
    pub other_attribute: u32,
    pub technology: i32,
    pub amount: u32,
    pub object_index: u32,
    pub player: u32,
    pub other_player: u32,
    pub min_time: u32,
    pub max_time: u32,
    pub hour: u32,
    pub trigger: u32,
    pub id: u32,
    pub is_trigger_on: bool,
    pub has_trigger_fired: bool,
    pub uses_difficulty: bool,
    pub uses_elapsed_time: bool,
    pub uses_hour: bool,
    pub uses_player_attribute: bool,
}

/// `EESMTrigger`'s numbers, in the class's order (its condition and effect entries stay the C++'s).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScenarioTriggerFields {
    pub condition_duration: u32,
    pub condition_start_time: u32,
    pub id: u32,
    pub is_on: bool,
    pub has_fired: bool,
    pub is_looping: bool,
    pub is_in_cinematic: bool,
}

/// One condition entry of a trigger (`EESMTConditionWrapper`; elements.rs `EESMTrigger` boxes it
/// value-initialized: every field 0, the operator `Join::End`): the condition's index,
/// the operator to the next entry, the negation.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScenarioTConditionWrapper {
    pub value: u32,
    pub operator: Join,
    pub is_not: bool,
}

/// One effect entry of a trigger (`EESMTEffectWrapper`; boxed value-initialized
/// as the condition's): the operator to the next entry, the delay, the effect's index.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScenarioTEffectWrapper {
    pub operator: Join,
    pub delay: u32,
    pub effect_index: u32,
}

/// `EESMArea`'s saved values (a copy the C++ fills from its members and stores back): the anchor tile, the
/// rectangle, the flags, the select mode, the tiles' time and the id.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeScenarioAreaSave {
    pub anchor_x: i32,
    pub anchor_y: i32,
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub has_rectangle: bool,
    pub has_anchor: bool,
    pub select_mode: u32,
    pub tiles_time: u32,
    pub id: u32,
}

/// `EESMDialogMessage`'s numbers, in the class's order (the text and the sound stay members of the C++ class).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EeScenarioMessageFields {
    pub scroll_speed: i32,
    pub unit_type: u32,
    pub duration: u32,
    pub unit_id: u32,
    pub is_cinematic: bool,
}

impl Default for EeScenarioMessageFields {
    /// The constructor's: no scroll speed (-1), the rest 0.
    fn default() -> Self {
        EeScenarioMessageFields { scroll_speed: -1, unit_type: 0, duration: 0, unit_id: 0, is_cinematic: false }
    }
}

/// `EESMObject`'s numbers, in the class's order.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScenarioObjectFields {
    pub owner: u32,
    pub family: u32,
    pub class: u32,
    pub min_count: u32,
    pub max_count: u32,
    pub area: u32,
    pub near_mode: u32,
    pub near_object: u32,
    pub parent: u32,
    pub attribute: u32,
    pub attribute_min: u32,
    pub attribute_max: u32,
    pub visible_by_player: u32,
    pub state: u32,
    pub selected_by_player: u32,
    pub l64: u32,
    pub in_area_check: u32,
    pub near_check: u32,
    pub has_attribute_check: u32,
    pub visible_by_check: u32,
    pub has_state_check: u32,
    pub selected_by_check: u32,
    pub is_select_on_map: bool,
    pub is_dynamic: bool,
    pub is_attribute_percent: bool,
}

/// `kSMUnitAttributeConstructionComplete`: files before 0.0xcd number the attributes after it 3 lower.
pub const ATTRIBUTE_CONSTRUCTION_COMPLETE: u32 = 16;

/// `EESMEffect::Reset`'s numbers: an object Create effect, 20 s, player 7, the defaults of each action.
pub fn effect_defaults() -> EeScenarioEffectFields {
    EeScenarioEffectFields {
        duration: 0x14,
        message_player: 7,
        new_owner: 7,
        player: 7,
        diplomacy_player: 8,
        kind: EffectKind::Object.code(),
        daylight_hour: 0xf,
        attribute_player: -1,
        attribute_unit: u32::MAX,
        civ_points: 1,
        is_clear_text: true,
        uses_location_area: true,
        is_add_technology: true,
        uses_place_area: true,
        uld0: 8,
        is_add_target: true,
        ..Default::default()
    }
}

/// `EESMCondition`'s constructor's numbers: a player-attribute condition, players 7 and 8, attribute 2, operator 2,
/// difficulty 1.
pub fn condition_defaults() -> EeScenarioConditionFields {
    EeScenarioConditionFields {
        kind: ConditionKind::PlayerAttribute.code(),
        player: 7,
        attribute: 2,
        operator: Comparison::Equal.code(),
        other_player: 8,
        other_attribute: 2,
        difficulty: 1,
        ..Default::default()
    }
}

/// `EESMObject`'s constructor's numbers: picked on the map, owner and selecting player 7, one unit, dynamic.
pub fn object_defaults() -> EeScenarioObjectFields {
    EeScenarioObjectFields {
        is_select_on_map: true,
        owner: 7,
        selected_by_player: 7,
        min_count: 1,
        max_count: 1,
        is_dynamic: true,
        ..Default::default()
    }
}

/// `UIsNone32`: all 32 low bits set.
#[inline]
pub fn is_none32(value: u32) -> bool {
    value as u32 == u32::MAX
}

/// One index's upkeep after entries `old` and `new` swap, or after `old` is deleted (`new` none): the reference to
/// `old` follows it (to 0 on a delete), one to `new` goes to `old`, and on a delete a later one moves down.
pub fn renumber(index: &mut u32, old: u32, new: u32) {
    let value = *index;
    if value == old {
        *index = if !is_none32(new) { new } else { 0 };
    } else if value == new {
        *index = old;
    } else if is_none32(new) && value > old {
        *index = value - 1;
    }
}

/// The effect's references to entries of a list, in the original's order (the object list's entries after these: the C++
/// passes them to [`renumber`] one by one).
pub fn effect_renumber(f: &mut EeScenarioEffectFields, list: ScenarioElementKind, old: u32, new: u32) {
    match list {
        ScenarioElementKind::Areas => {
            renumber(&mut f.task_area, old, new);
            renumber(&mut f.target_area, old, new);
            renumber(&mut f.place_area, old, new);
            renumber(&mut f.location_area, old, new);
        }
        ScenarioElementKind::Objects => {
            renumber(&mut f.object, old, new);
            renumber(&mut f.location_object, old, new);
            renumber(&mut f.task_object, old, new);
            renumber(&mut f.place_object, old, new);
            renumber(&mut f.target_object, old, new);
        }
        ScenarioElementKind::Triggers => renumber(&mut f.trigger, old, new),
        _ => {}
    }
}

/// The condition's references to entries of a list (objects: its object index; triggers: its trigger).
pub fn condition_renumber(f: &mut EeScenarioConditionFields, list: ScenarioElementKind, old: u32, new: u32) {
    match list {
        ScenarioElementKind::Objects => renumber(&mut f.object_index, old, new),
        ScenarioElementKind::Triggers => renumber(&mut f.trigger, old, new),
        _ => {}
    }
}

/// The object's references to entries of a list (areas: its area; objects: its parent, then its near object).
pub fn object_renumber(f: &mut EeScenarioObjectFields, list: ScenarioElementKind, old: u32, new: u32) {
    match list {
        ScenarioElementKind::Areas => renumber(&mut f.area, old, new),
        ScenarioElementKind::Objects => {
            renumber(&mut f.parent, old, new);
            renumber(&mut f.near_object, old, new);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trigger_entries_start_at_zero_with_the_end_operator() {
        let c = EeScenarioTConditionWrapper::default();
        let e = EeScenarioTEffectWrapper::default();
        assert_eq!((c.value, c.operator, c.is_not), (0, Join::End, false));
        assert_eq!((e.operator, e.delay, e.effect_index), (Join::End, 0, 0));
    }

    #[test]
    fn message_defaults_are_the_constructors() {
        let m = EeScenarioMessageFields::default();
        assert_eq!((m.scroll_speed, m.unit_type, m.duration, m.unit_id, m.is_cinematic), (-1, 0, 0, 0, false));
    }

    #[test]
    fn renumber_follows_a_swap_and_a_delete() {
        let none = u32::MAX;
        let mut i: u32 = 3;
        renumber(&mut i, 3, 5);
        assert_eq!(i, 5);
        renumber(&mut i, 3, 5);
        assert_eq!(i, 3);
        renumber(&mut i, 3, none);
        assert_eq!(i, 0);
        let mut j: u32 = 7;
        renumber(&mut j, 3, none);
        assert_eq!(j, 6);
        renumber(&mut j, 9, none);
        assert_eq!(j, 6);
        // a none read from a file (32 bits) is none too
        let mut k: u32 = 4;
        renumber(&mut k, 2, 0xffff_ffff as u32);
        assert_eq!(k, 3);
        // a swap leaves an unrelated index
        renumber(&mut k, 1, 2);
        assert_eq!(k, 3);
    }

    #[test]
    fn the_defaults_are_the_constructors() {
        let e = effect_defaults();
        assert_eq!((e.duration, e.kind, e.daylight_hour, e.uld0, e.civ_points), (20, 1, 15, 8, 1));
        assert_eq!((e.attribute_player, is_none32(e.attribute_unit), e.player, e.diplomacy_player), (-1, true, 7, 8));
        assert!(e.is_add_target && e.is_clear_text && e.uses_location_area && e.is_add_technology && e.uses_place_area);
        assert!(!e.is_on && !e.b18d && !e.b193 && !e.uses_percent && e.float_value == 0.0);
        let c = condition_defaults();
        assert_eq!((c.kind, c.player, c.other_player, c.attribute, c.operator, c.difficulty), (2, 7, 8, 2, 2, 1));
        let o = object_defaults();
        assert_eq!((o.owner, o.selected_by_player, o.min_count, o.max_count), (7, 7, 1, 1));
        assert!(o.is_select_on_map && o.is_dynamic && !o.is_attribute_percent);
    }

    #[test]
    fn the_effect_renumbers_its_references_by_kind() {
        let mut f = EeScenarioEffectFields { task_area: 4, place_area: 2, object: 4, trigger: 4, ..Default::default() };
        effect_renumber(&mut f, ScenarioElementKind::Areas, 2, u32::MAX);
        assert_eq!((f.task_area, f.place_area, f.object, f.trigger), (3, 0, 4, 4));
        effect_renumber(&mut f, ScenarioElementKind::Triggers, 4, 1);
        assert_eq!(f.trigger, 1);
        let mut o = EeScenarioObjectFields { parent: 1, near_object: 2, area: 2, ..Default::default() };
        object_renumber(&mut o, ScenarioElementKind::Objects, 1, 2);
        assert_eq!((o.parent, o.near_object, o.area), (2, 1, 2));
        let mut c = EeScenarioConditionFields { object_index: 5, trigger: 5, ..Default::default() };
        condition_renumber(&mut c, ScenarioElementKind::Objects, 0, u32::MAX);
        assert_eq!((c.object_index, c.trigger), (4, 5));
    }
}
