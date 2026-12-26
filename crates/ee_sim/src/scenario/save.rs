//! The scenario elements' `Load` and `Save` (scenario files and saved games): each value through the stream in the
//! original's order, the original's version tests and fix-ups, stopping at the first error as its
//! `if (theResult == kErrorOK)` chains did.

use crate::save_versions::SaveVersion;
use crate::scenario::fields::*;
use crate::scenario::ftol;
use crate::scenario::kinds::{EffectAction, Join, MediaKind, PlayerAction};
use crate::scenario::stream::{EeScenarioEntry, SavedText, Seq, Stream};
use crate::scenario::trigger_members::TriggerList;
use ee_base::fs::ResultCode as _;

/// `EESMEffect::Load`: a later player action moves down by 2 (then to Victory) whatever the read gave; files before
/// 0.0xcd number the unit attributes after Construction Complete 3 lower; the object list is replaced.
pub fn effect_load<S: Stream>(s: &mut S, f: &mut EeScenarioEffectFields, version: SaveVersion) -> i32 {
    let mut q = Seq::new(s);
    q.string(SavedText::Name);
    q.string(SavedText::Text);
    q.ulong(&mut f.duration);
    q.string(SavedText::Message);
    q.string(SavedText::S64);
    q.string(SavedText::S78);
    q.string(SavedText::NewName);
    q.string(SavedText::FileName);
    q.string(SavedText::Description);
    q.ulong(&mut f.player_attribute);
    q.ulong(&mut f.diplomacy);
    q.ulong(&mut f.message_player);
    q.ulong(&mut f.new_owner);
    q.ulong(&mut f.player);
    q.ulong(&mut f.diplomacy_player);
    q.ulong(&mut f.media_action);
    q.ulong(&mut f.ulf4);
    q.ulong(&mut f.player_action);
    // a later player action moves down by 2, then to Victory (0)
    if f.player_action >= PlayerAction::ALL.len() as u32 {
        f.player_action -= 2;
    }
    if f.player_action >= PlayerAction::ALL.len() as u32 {
        f.player_action = 0;
    }
    q.ulong(&mut f.trigger_state);
    q.ulong(&mut f.kind);
    q.ulong(&mut f.object_action);
    q.long(&mut f.technology);
    q.ulong(&mut f.placed_effect);
    q.ulong(&mut f.place_area);
    q.ulong(&mut f.place_object);
    q.ulong(&mut f.daylight_hour);
    q.ulong(&mut f.cycle_time);
    q.ulong(&mut f.game_action);
    q.ulong(&mut f.text_object);
    q.ulong(&mut f.attribute);
    if q.ok() && version < SaveVersion::minor(0xcd) && f.attribute > ATTRIBUTE_CONSTRUCTION_COMPLETE {
        f.attribute += 3;
    }
    q.long(&mut f.attribute_player);
    q.ulong(&mut f.attribute_unit_type);
    q.ulong(&mut f.attribute_unit);
    q.ulong(&mut f.attribute_mode);
    q.ulong(&mut f.attribute_amount);
    q.ulong(&mut f.object);
    q.ulong(&mut f.stance);
    q.ulong(&mut f.task_action);
    q.ulong(&mut f.task_area);
    q.ulong(&mut f.task_object);
    q.ulong(&mut f.civ_points);
    q.ulong(&mut f.player_attribute_mode);
    q.ulong(&mut f.player_attribute_amount);
    q.ulong(&mut f.location_area);
    q.ulong(&mut f.location_object);
    q.ulong(&mut f.trigger);
    q.bool(&mut f.b18d);
    q.bool(&mut f.is_clear_text);
    q.bool(&mut f.uses_location_area);
    q.bool(&mut f.uses_percent);
    q.bool(&mut f.is_add_technology);
    q.bool(&mut f.uses_place_area);
    q.bool(&mut f.b193);
    q.ulong(&mut f.ai_action);
    q.ulong(&mut f.target_area);
    q.ulong(&mut f.ai_attribute);
    q.bool(&mut f.is_on);
    q.float(&mut f.float_value);
    q.long(&mut f.int_value1);
    q.long(&mut f.int_value2);
    q.list_replace();
    q.ulong(&mut f.uld0);
    q.ulong(&mut f.target_object);
    q.ulong(&mut f.ai_toggle);
    q.bool(&mut f.uses_target_area);
    q.bool(&mut f.is_add_target);
    q.ulong(&mut f.id);
    q.bool(&mut f.is_attack);
    q.bool(&mut f.uses_favorites);
    q.r
}

/// `EESMEffect::Save`: the civ points from minor version 0x2a, the byte after Uses Place Area from 0x14.
pub fn effect_save<S: Stream>(s: &mut S, f: &EeScenarioEffectFields, version: SaveVersion) -> i32 {
    let mut q = Seq::new(s);
    q.put_string(SavedText::Name);
    q.put_string(SavedText::Text);
    q.put_ulong(f.duration);
    q.put_string(SavedText::Message);
    q.put_string(SavedText::S64);
    q.put_string(SavedText::S78);
    q.put_string(SavedText::NewName);
    q.put_string(SavedText::FileName);
    q.put_string(SavedText::Description);
    q.put_ulong(f.player_attribute);
    q.put_ulong(f.diplomacy);
    q.put_ulong(f.message_player);
    q.put_ulong(f.new_owner);
    q.put_ulong(f.player);
    q.put_ulong(f.diplomacy_player);
    q.put_ulong(f.media_action);
    q.put_ulong(f.ulf4);
    q.put_ulong(f.player_action);
    q.put_ulong(f.trigger_state);
    q.put_ulong(f.kind);
    q.put_ulong(f.object_action);
    q.put_long(f.technology);
    q.put_ulong(f.placed_effect);
    q.put_ulong(f.place_area);
    q.put_ulong(f.place_object);
    q.put_ulong(f.daylight_hour);
    q.put_ulong(f.cycle_time);
    q.put_ulong(f.game_action);
    q.put_ulong(f.text_object);
    q.put_ulong(f.attribute);
    q.put_long(f.attribute_player);
    q.put_ulong(f.attribute_unit_type);
    q.put_ulong(f.attribute_unit);
    q.put_ulong(f.attribute_mode);
    q.put_ulong(f.attribute_amount);
    q.put_ulong(f.object);
    q.put_ulong(f.stance);
    q.put_ulong(f.task_action);
    q.put_ulong(f.task_area);
    q.put_ulong(f.task_object);
    if version >= SaveVersion::minor(0x2a) {
        q.put_ulong(f.civ_points);
    }
    q.put_ulong(f.player_attribute_mode);
    q.put_ulong(f.player_attribute_amount);
    q.put_ulong(f.location_area);
    q.put_ulong(f.location_object);
    q.put_ulong(f.trigger);
    q.put_bool(f.b18d);
    q.put_bool(f.is_clear_text);
    q.put_bool(f.uses_location_area);
    q.put_bool(f.uses_percent);
    q.put_bool(f.is_add_technology);
    q.put_bool(f.uses_place_area);
    if version >= SaveVersion::minor(0x14) {
        q.put_bool(f.b193);
    }
    q.put_ulong(f.ai_action);
    q.put_ulong(f.target_area);
    q.put_ulong(f.ai_attribute);
    q.put_bool(f.is_on);
    q.put_float(f.float_value);
    q.put_long(f.int_value1);
    q.put_long(f.int_value2);
    q.put_list();
    q.put_ulong(f.uld0);
    q.put_ulong(f.target_object);
    q.put_ulong(f.ai_toggle);
    q.put_bool(f.uses_target_area);
    q.put_bool(f.is_add_target);
    q.put_ulong(f.id);
    q.put_bool(f.is_attack);
    q.put_bool(f.uses_favorites);
    q.r
}

/// `EESMCondition::Load`: the chat text's own result is ignored; a diplomacy above 1 becomes 1 (whatever its read
/// gave).
pub fn condition_load<S: Stream>(s: &mut S, f: &mut EeScenarioConditionFields) -> i32 {
    let mut q = Seq::new(s);
    q.string(SavedText::Name);
    q.string(SavedText::Text);
    if q.ok() {
        q.s.load_string(SavedText::ChatText);
        q.ulong(&mut f.kind);
    }
    q.ulong(&mut f.object_index);
    q.ulong(&mut f.player);
    q.ulong(&mut f.attribute);
    q.ulong(&mut f.operator);
    q.ulong(&mut f.amount);
    q.ulong(&mut f.other_player);
    q.ulong(&mut f.other_attribute);
    q.long(&mut f.technology);
    q.ulong(&mut f.trigger);
    q.bool(&mut f.is_trigger_on);
    q.bool(&mut f.has_trigger_fired);
    q.bool(&mut f.uses_player_attribute);
    q.ulong(&mut f.max_time);
    q.ulong(&mut f.min_time);
    q.ulong(&mut f.hour);
    q.bool(&mut f.uses_difficulty);
    q.bool(&mut f.uses_elapsed_time);
    q.bool(&mut f.uses_hour);
    q.ulong(&mut f.difficulty);
    if q.ok() {
        q.ulong(&mut f.diplomacy);
        if f.diplomacy >= 2 {
            f.diplomacy = 1;
        }
    }
    q.ulong(&mut f.id);
    q.r
}

/// `EESMCondition::Save`.
pub fn condition_save<S: Stream>(s: &mut S, f: &EeScenarioConditionFields) -> i32 {
    let mut q = Seq::new(s);
    q.put_string(SavedText::Name);
    q.put_string(SavedText::Text);
    q.put_string(SavedText::ChatText);
    q.put_ulong(f.kind);
    q.put_ulong(f.object_index);
    q.put_ulong(f.player);
    q.put_ulong(f.attribute);
    q.put_ulong(f.operator);
    q.put_ulong(f.amount);
    q.put_ulong(f.other_player);
    q.put_ulong(f.other_attribute);
    q.put_long(f.technology);
    q.put_ulong(f.trigger);
    q.put_bool(f.is_trigger_on);
    q.put_bool(f.has_trigger_fired);
    q.put_bool(f.uses_player_attribute);
    q.put_ulong(f.max_time);
    q.put_ulong(f.min_time);
    q.put_ulong(f.hour);
    q.put_bool(f.uses_difficulty);
    q.put_bool(f.uses_elapsed_time);
    q.put_bool(f.uses_hour);
    q.put_ulong(f.difficulty);
    q.put_ulong(f.diplomacy);
    q.put_ulong(f.id);
    q.r
}

/// The parent and percent flag use only the minor word, even in a later major version.
/// The attribute fix-up below uses the full version.
///
/// `EESMObject::Load`: the units are appended (the list is not cleared); the parent from minor version 0x2a, the
/// percent flag from 0x15; files before 0.0xcd number the attributes after Construction Complete 3 lower.
pub fn object_load<S: Stream>(s: &mut S, f: &mut EeScenarioObjectFields, version: SaveVersion) -> i32 {
    let mut q = Seq::new(s);
    q.string(SavedText::Name);
    let mut count: u32 = 0;
    let mut unit: u32 = 0;
    q.ulong(&mut count);
    if q.ok() {
        let mut i: u32 = 0;
        while i < count {
            q.r = q.s.read_ulong(&mut unit);
            if !q.ok() {
                break;
            }
            q.s.list_push(unit);
            i += 1;
        }
    }
    q.bool(&mut f.is_select_on_map);
    q.ulong(&mut f.owner);
    q.ulong(&mut f.family);
    q.ulong(&mut f.class);
    if version.minor >= 0x2a {
        q.ulong(&mut f.parent);
    }
    q.ulong(&mut f.min_count);
    q.ulong(&mut f.max_count);
    q.bool(&mut f.is_dynamic);
    q.ulong(&mut f.in_area_check);
    q.ulong(&mut f.near_check);
    q.ulong(&mut f.has_attribute_check);
    q.ulong(&mut f.visible_by_check);
    q.ulong(&mut f.has_state_check);
    q.ulong(&mut f.selected_by_check);
    q.ulong(&mut f.area);
    q.ulong(&mut f.near_mode);
    q.ulong(&mut f.near_object);
    q.ulong(&mut f.attribute);
    if q.ok() && version < SaveVersion::minor(0xcd) && f.attribute > ATTRIBUTE_CONSTRUCTION_COMPLETE {
        f.attribute += 3;
    }
    q.ulong(&mut f.attribute_min);
    q.ulong(&mut f.attribute_max);
    q.ulong(&mut f.visible_by_player);
    q.ulong(&mut f.state);
    q.ulong(&mut f.selected_by_player);
    if version.minor >= 0x15 {
        q.bool(&mut f.is_attribute_percent);
    }
    q.ulong(&mut f.l64);
    q.r
}

/// `EESMObject::Save` (the parent from minor version 0x2a, the percent flag from 0x15).
pub fn object_save<S: Stream>(s: &mut S, f: &EeScenarioObjectFields, version: SaveVersion) -> i32 {
    let mut q = Seq::new(s);
    q.put_string(SavedText::Name);
    q.put_list();
    q.put_bool(f.is_select_on_map);
    q.put_ulong(f.owner);
    q.put_ulong(f.family);
    q.put_ulong(f.class);
    if version.minor >= 0x2a {
        q.put_ulong(f.parent);
    }
    q.put_ulong(f.min_count);
    q.put_ulong(f.max_count);
    q.put_bool(f.is_dynamic);
    q.put_ulong(f.in_area_check);
    q.put_ulong(f.near_check);
    q.put_ulong(f.has_attribute_check);
    q.put_ulong(f.visible_by_check);
    q.put_ulong(f.has_state_check);
    q.put_ulong(f.selected_by_check);
    q.put_ulong(f.area);
    q.put_ulong(f.near_mode);
    q.put_ulong(f.near_object);
    q.put_ulong(f.attribute);
    q.put_ulong(f.attribute_min);
    q.put_ulong(f.attribute_max);
    q.put_ulong(f.visible_by_player);
    q.put_ulong(f.state);
    q.put_ulong(f.selected_by_player);
    if version.minor >= 0x15 {
        q.put_bool(f.is_attribute_percent);
    }
    q.put_ulong(f.l64);
    q.r
}

/// `EESMTrigger::Load`: the settings, then the condition entries and the effect entries (each as `SetX` and
/// `SetXOperator` do: a non-end operator on the last entry appends one); an id of -1 becomes 0. The entries' locals
/// carry over from one entry to the next, as the original's. An entry after the one that ends its list is an error.
pub fn trigger_load<S: Stream>(s: &mut S, f: &mut EeScenarioTriggerFields) -> i32 {
    let mut not = false;
    let mut count: u32 = 0;
    let mut op: u32 = 0;
    let mut value: u32 = 0;
    let mut delay: u32 = 0;
    let mut q = Seq::new(s);
    q.string(SavedText::Name);
    q.string(SavedText::Text);
    q.bool(&mut f.is_on);
    q.bool(&mut f.is_looping);
    q.bool(&mut f.has_fired);
    q.bool(&mut f.is_in_cinematic);
    q.ulong(&mut f.condition_duration);
    q.ulong(&mut f.condition_start_time);
    q.ulong(&mut f.id);
    q.ulong(&mut count);
    if !q.ok() {
        return q.r;
    }
    let ended = |i: u32, op: u32| i > 0 && Join::from_code(op as i32) == Join::End;
    let mut i: u32 = 0;
    while i < count {
        if ended(i, op) {
            return ee_base::fs::Error::Failed.code();
        }
        let mut r = q.s.read_bool(&mut not);
        if r == 0 {
            r = q.s.read_ulong(&mut op);
            if r == 0 {
                r = q.s.read_ulong(&mut value);
            }
        }
        if is_none32(value) {
            value = 0;
        }
        if r != 0 {
            return r;
        }
        q.s.entry_set(TriggerList::Conditions, i, EeScenarioEntry { first: not as u32, op: op as i32, value });
        i += 1;
    }
    let mut r = q.s.read_ulong(&mut count);
    if r == 0 {
        let mut i: u32 = 0;
        while i < count {
            if ended(i, op) {
                return ee_base::fs::Error::Failed.code();
            }
            r = q.s.read_ulong(&mut delay);
            if r == 0 {
                r = q.s.read_ulong(&mut op);
                if r == 0 {
                    r = q.s.read_ulong(&mut value);
                }
            }
            if is_none32(value) {
                value = 0;
            }
            if r != 0 {
                return r;
            }
            q.s.entry_set(TriggerList::Effects, i, EeScenarioEntry { first: delay, op: op as i32, value });
            i += 1;
        }
    }
    r
}

/// `EESMTrigger::Save`: the settings, the condition entries (NOT flag, operator, index), the effect entries (delay,
/// operator, index); the effects' count is written only after no error.
pub fn trigger_save<S: Stream>(
    s: &mut S,
    f: &EeScenarioTriggerFields,
    conditions: &[EeScenarioEntry],
    effects: &[EeScenarioEntry],
) -> i32 {
    let mut q = Seq::new(s);
    q.put_string(SavedText::Name);
    q.put_string(SavedText::Text);
    q.put_bool(f.is_on);
    q.put_bool(f.is_looping);
    q.put_bool(f.has_fired);
    q.put_bool(f.is_in_cinematic);
    q.put_ulong(f.condition_duration);
    q.put_ulong(f.condition_start_time);
    q.put_ulong(f.id);
    q.put_ulong(conditions.len() as u32);
    for e in conditions {
        q.put_bool(e.first != 0);
        q.put_ulong(e.op as u32);
        q.put_ulong(e.value);
        if !q.ok() {
            return q.r;
        }
    }
    q.put_ulong(effects.len() as u32);
    for e in effects {
        q.put_ulong(e.first);
        q.put_ulong(e.op as u32);
        q.put_ulong(e.value);
        if !q.ok() {
            return q.r;
        }
    }
    q.r
}

/// `EESMArea::Load`: the anchor read as two floats (stored, cut toward zero, only when both read), the rectangle's
/// four floats (stored only when all four read), the flags, the select mode, the tiles' time and the id.
pub fn area_load<S: Stream>(s: &mut S, a: &mut EeScenarioAreaSave) -> i32 {
    let mut q = Seq::new(s);
    q.string(SavedText::Name);
    q.string(SavedText::Text);
    if q.ok() {
        let mut x = a.anchor_x as f32;
        let mut y = 0.0f32;
        q.r = q.s.read_float(&mut x);
        if q.ok() {
            y = a.anchor_y as f32;
            q.r = q.s.read_float(&mut y);
        }
        if q.ok() {
            a.anchor_x = ftol(x);
            a.anchor_y = ftol(y);
        }
    }
    if q.ok() {
        let (mut left, mut top, mut right, mut bottom) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        q.float(&mut left);
        q.float(&mut top);
        q.float(&mut right);
        q.float(&mut bottom);
        if q.ok() {
            (a.left, a.top, a.right, a.bottom) = (left, top, right, bottom);
        }
    }
    q.bool(&mut a.has_rectangle);
    q.bool(&mut a.has_anchor);
    q.ulong(&mut a.select_mode);
    q.ulong(&mut a.tiles_time);
    q.ulong(&mut a.id);
    q.r
}

/// `EESMArea::Save`.
pub fn area_save<S: Stream>(s: &mut S, a: &EeScenarioAreaSave) -> i32 {
    let mut q = Seq::new(s);
    q.put_string(SavedText::Name);
    q.put_string(SavedText::Text);
    q.put_float(a.anchor_x as f32);
    q.put_float(a.anchor_y as f32);
    q.put_float(a.left);
    q.put_float(a.top);
    q.put_float(a.right);
    q.put_float(a.bottom);
    q.put_bool(a.has_rectangle);
    q.put_bool(a.has_anchor);
    q.put_ulong(a.select_mode);
    q.put_ulong(a.tiles_time);
    q.put_ulong(a.id);
    q.r
}

/// `EESMMediaStrings::Load` (`save` false) or `Save`: the seven strings in order, stopping at the first error.
pub fn media_strings<S: Stream>(s: &mut S, save: bool) -> i32 {
    let mut q = Seq::new(s);
    for text in (0..7).map(SavedText::Media) {
        if save {
            q.put_string(text);
        } else {
            q.string(text);
        }
    }
    q.r
}

/// `EESMDialogMessage::Load` (`save` false: the text, the unit type, the sound, the duration,
/// the unit, the scroll speed, and from version 0.200 on the cinematic flag) or `::Save` (all of them): the first
/// error.
pub fn message_io<S: Stream>(s: &mut S, n: &mut MessageNumbers, version: SaveVersion, save: bool) -> i32 {
    let mut q = Seq::new(s);
    if save {
        q.put_string(SavedText::Text);
        q.put_ulong(n.unit_type);
        q.put_string(SavedText::Sound);
        q.put_ulong(n.duration);
        q.put_ulong(n.unit_id);
        q.put_long(n.scroll_speed);
        q.put_bool(n.cinematic);
        return q.r;
    }
    q.string(SavedText::Text);
    q.ulong(&mut n.unit_type);
    q.string(SavedText::Sound);
    q.ulong(&mut n.duration);
    q.ulong(&mut n.unit_id);
    q.long(&mut n.scroll_speed);
    if version >= SaveVersion::minor(200) {
        q.bool(&mut n.cinematic);
    }
    q.r
}

/// A dialog message's numbers as values ([`message_io`]'s).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MessageNumbers {
    pub scroll_speed: i32,
    pub unit_type: u32,
    pub duration: u32,
    pub unit_id: u32,
    pub cinematic: bool,
}

/// The sound file names of a saved `PS_TAG_SCENARIO` chunk's effects that play a sound or send a dialogue, in the
/// file's order, without allocating or mutating [`crate::World`] or [`crate::scenario::store::ScenarioStore`].
pub fn scan_effect_sounds(file: &mut dyn ee_base::fs::FsFile, version: SaveVersion) -> Result<Vec<Vec<u8>>, i32> {
    struct FileScan<'a> {
        file: &'a mut dyn ee_base::fs::FsFile,
        version: SaveVersion,
        reading_effect: bool,
        file_name: Vec<u8>,
        sounds: Vec<Vec<u8>>,
    }

    impl Stream for FileScan<'_> {
        fn read_ulong(&mut self, value: &mut u32) -> i32 {
            self.file.read_u32().store_in(value)
        }
        fn read_long(&mut self, value: &mut i32) -> i32 {
            let mut u = 0u32;
            let r = self.file.read_u32().store_in(&mut u);
            if r == 0 {
                *value = u as i32;
            }
            r
        }
        fn read_float(&mut self, value: &mut f32) -> i32 {
            let mut u = 0u32;
            let r = self.file.read_u32().store_in(&mut u);
            if r == 0 {
                *value = f32::from_bits(u);
            }
            r
        }
        fn read_bool(&mut self, value: &mut bool) -> i32 {
            let mut b = [0u8; 1];
            match self.file.read_bytes(&mut b) {
                Err(e) => e.code(),
                Ok(1) => {
                    *value = b[0] != 0;
                    0
                }
                Ok(_) => ee_base::fs::Error::Failed.code(),
            }
        }
        fn write_ulong(&mut self, _: u32) -> i32 {
            ee_base::fs::Error::Failed.code()
        }
        fn write_long(&mut self, _: i32) -> i32 {
            ee_base::fs::Error::Failed.code()
        }
        fn write_float(&mut self, _: f32) -> i32 {
            ee_base::fs::Error::Failed.code()
        }
        fn write_bool(&mut self, _: bool) -> i32 {
            ee_base::fs::Error::Failed.code()
        }
        fn load_string(&mut self, which: SavedText) -> i32 {
            let mut text = crate::wide_text::WideText::new();
            let r = text.load(self.file);
            if r == Ok(()) && self.reading_effect && which == SavedText::FileName {
                self.file_name = text.bytes_vec();
            }
            r.code()
        }
        fn save_string(&mut self, _: SavedText) -> i32 {
            ee_base::fs::Error::Failed.code()
        }
        fn list_clear(&mut self) {}
        fn list_push(&mut self, _: u32) {}
        fn list_count(&mut self) -> u32 {
            0
        }
        fn list_at(&mut self, _: u32) -> u32 {
            0
        }
        fn element_load(&mut self, kind: crate::scenario::stream::ScenarioElementKind) -> i32 {
            use crate::scenario::stream::ScenarioElementKind;
            match kind {
                ScenarioElementKind::Triggers => trigger_load(self, &mut EeScenarioTriggerFields::default()),
                ScenarioElementKind::Conditions => condition_load(self, &mut EeScenarioConditionFields::default()),
                ScenarioElementKind::Effects => {
                    self.reading_effect = true;
                    self.file_name.clear();
                    let mut f = effect_defaults();
                    let r = effect_load(self, &mut f, self.version);
                    self.reading_effect = false;
                    let sound =
                        matches!(f.action(), Some(EffectAction::Media(MediaKind::PlaySound | MediaKind::SendDialogue)));
                    if r == 0 && sound {
                        self.sounds.push(std::mem::take(&mut self.file_name));
                    }
                    r
                }
                ScenarioElementKind::Objects => object_load(self, &mut EeScenarioObjectFields::default(), self.version),
                ScenarioElementKind::Areas => area_load(self, &mut EeScenarioAreaSave::default()),
                ScenarioElementKind::Pending => effect_load(self, &mut effect_defaults(), self.version),
            }
        }
        fn media(&mut self, save: bool) -> i32 {
            media_strings(self, save)
        }
        fn messages(&mut self, save: bool) -> i32 {
            let mut count = 0u32;
            let mut r = self.read_ulong(&mut count);
            let mut i = 0u32;
            while i < count && r == 0 {
                r = message_io(self, &mut MessageNumbers::default(), self.version, save);
                i += 1;
            }
            r
        }
    }

    let mut scan = FileScan { file, version, reading_effect: false, file_name: Vec::new(), sounds: Vec::new() };
    let mut mgr_fields = crate::scenario::manager::EeScenarioManagerFields::default();
    let r = crate::scenario::manager::load(&mut scan, &mut mgr_fields, version.minor, None);
    if r == 0 {
        Ok(scan.sounds)
    } else {
        Err(r)
    }
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)] // the tests set a few fields of a sample
mod tests {
    use super::*;
    use crate::scenario::stream::Bytes;

    #[test]
    fn a_dialog_message_round_trips_and_old_files_have_no_cinematic_flag() {
        let n = MessageNumbers { scroll_speed: -3, unit_type: 17, duration: 4000, unit_id: 99, cinematic: true };
        let mut b = Bytes::default();
        b.set_strings([(SavedText::Text, b"hi"), (SavedText::Sound, b"snd")]);
        assert_eq!(message_io(&mut b, &mut n.clone(), SaveVersion::new(0, 200), true), 0);
        let data = b.data;
        assert_eq!(data, b"\x03\0\0\0hi\0\x11\0\0\0\x04\0\0\0snd\0\xa0\x0f\0\0\x63\0\0\0\xfd\xff\xff\xff\x01");
        let mut r = Bytes::over(data.clone());
        let mut got = MessageNumbers::default();
        assert_eq!(message_io(&mut r, &mut got, SaveVersion::new(0, 200), false), 0);
        assert_eq!(got, n);
        assert_eq!(r.strings, b.strings);
        // 0.199: the same reads without the flag (it stays as it was)
        let mut r = Bytes::over(data[..data.len() - 1].to_vec());
        let mut old = MessageNumbers::default();
        assert_eq!(message_io(&mut r, &mut old, SaveVersion::new(0, 199), false), 0);
        assert_eq!(old, MessageNumbers { cinematic: false, ..n });
        // a short file stops at the first error
        let mut r = Bytes::over(vec![]);
        assert_ne!(message_io(&mut r, &mut MessageNumbers::default(), SaveVersion::new(1, 0), false), 0);
    }

    fn effect_sample() -> EeScenarioEffectFields {
        let mut f = effect_defaults();
        f.kind = 5;
        f.player_action = 3;
        f.technology = -2;
        f.float_value = 1.25;
        f.int_value1 = -7;
        f.attribute = 20;
        f.id = 0x1234;
        f.b193 = true;
        f.uses_favorites = true;
        f
    }

    #[test]
    fn an_effect_round_trips_with_its_strings_and_list() {
        let f = effect_sample();
        let mut b = Bytes::default();
        use SavedText::*;
        let texts = [Name, Text, Message, S64, S78, NewName, FileName, Description];
        b.strings = texts.into_iter().zip((0..8).map(|i| format!("s{i}").into_bytes())).collect();
        b.ids = vec![3, 1, 4];
        assert_eq!(effect_save(&mut b, &f, SaveVersion::new(0, 0x100)), 0);
        // 8 strings of 3+4 bytes, 48 longs and floats, 12 bools, the list's count and 3 ids
        assert_eq!(b.data.len(), 8 * 7 + 48 * 4 + 12 + 4 * 4);
        let mut r = Bytes::over(b.data.clone());
        r.ids = vec![9, 9];
        let mut g = effect_defaults();
        assert_eq!(effect_load(&mut r, &mut g, SaveVersion::new(0, 0x100)), 0);
        assert_eq!(g, f);
        assert_eq!(r.ids, vec![3, 1, 4]);
        assert_eq!(r.strings, b.strings);
        assert_eq!(r.at, r.data.len());
    }

    #[test]
    fn effect_versions_and_fix_ups() {
        let f = effect_sample();
        let mut b = Bytes::default();
        // before 0x14 neither the civ points nor the byte after Uses Place Area are written
        assert_eq!(effect_save(&mut b, &f, SaveVersion::new(0, 0x10)), 0);
        let mut full = Bytes::default();
        effect_save(&mut full, &f, SaveVersion::new(0, 0x100));
        assert_eq!(full.data.len() - b.data.len(), 5);
        // an old file's attribute after Construction Complete moves up 3; the player action 13 down 2
        let mut g = f;
        g.player_action = 13;
        let mut c = Bytes::default();
        effect_save(&mut c, &g, SaveVersion::new(1, 0));
        let mut r = Bytes::over(c.data.clone());
        let mut h = effect_defaults();
        assert_eq!(effect_load(&mut r, &mut h, SaveVersion::new(0, 0xcc)), 0);
        assert_eq!((h.attribute, h.player_action), (23, 11));
        let mut r = Bytes::over(c.data.clone());
        let mut h = effect_defaults();
        effect_load(&mut r, &mut h, SaveVersion::new(1, 0));
        assert_eq!((h.attribute, h.player_action), (20, 11));
    }

    #[test]
    fn a_short_effect_stops_at_its_first_error_but_fixes_the_player_action() {
        let mut g = effect_sample();
        g.player_action = 50;
        let mut c = Bytes::default();
        effect_save(&mut c, &g, SaveVersion::new(0, 0x100));
        // cut inside the trigger state, after the player action
        let cut = 8 * 7 + 4 * 10;
        let mut r = Bytes::over(c.data[..cut + 2].to_vec());
        let mut h = effect_defaults();
        assert_eq!(effect_load(&mut r, &mut h, SaveVersion::new(0, 0x100)), 9);
        assert_eq!(h.player_action, 0);
        assert_eq!(h.trigger_state, effect_defaults().trigger_state);
        assert_eq!(h.id, 0);
    }

    #[test]
    fn a_condition_round_trips_and_clamps_its_diplomacy() {
        let mut f = condition_defaults();
        f.technology = -3;
        f.diplomacy = 5;
        f.uses_hour = true;
        f.id = 77;
        let mut b = Bytes::default();
        b.set_strings([(SavedText::Name, b"a"), (SavedText::Text, b"bb"), (SavedText::ChatText, b"chat")]);
        assert_eq!(condition_save(&mut b, &f), 0);
        assert_eq!(b.data.len(), (4 + 2) + (4 + 3) + (4 + 5) + 16 * 4 + 6);
        let mut r = Bytes::over(b.data.clone());
        let mut g = condition_defaults();
        assert_eq!(condition_load(&mut r, &mut g), 0);
        f.diplomacy = 1;
        assert_eq!(g, f);
        assert_eq!(r.strings, b.strings);
    }

    #[test]
    fn an_object_appends_its_units_and_round_trips_by_version() {
        let mut f = object_defaults();
        f.parent = 3;
        f.attribute = 17;
        f.is_attribute_percent = true;
        f.l64 = 9;
        let mut b = Bytes::default();
        b.set_strings([(SavedText::Name, b"obj")]);
        b.ids = vec![11, 12];
        assert_eq!(object_save(&mut b, &f, SaveVersion::minor(0x100)), 0);
        let mut r = Bytes::over(b.data.clone());
        r.ids = vec![10];
        let mut g = object_defaults();
        assert_eq!(object_load(&mut r, &mut g, SaveVersion::new(1, 0x100)), 0);
        assert_eq!(g, f);
        assert_eq!(r.ids, vec![10, 11, 12]);
        // before 0x15: no parent, no percent flag, and the attribute moves up 3
        let mut old = Bytes::default();
        old.set_strings([(SavedText::Name, b"obj")]);
        object_save(&mut old, &f, SaveVersion::minor(0x14));
        assert_eq!(b.data.len() - old.data.len(), 4 + 1 + 8);
        let mut r = Bytes::over(old.data.clone());
        let mut g = object_defaults();
        assert_eq!(object_load(&mut r, &mut g, SaveVersion::new(0, 0x14)), 0);
        assert_eq!((g.parent, g.attribute, g.is_attribute_percent), (0, 20, false));

        // The same short record under a new major keeps the original attribute.
        let mut r = Bytes::over(old.data);
        let mut g = object_defaults();
        assert_eq!(object_load(&mut r, &mut g, SaveVersion::new(1, 0x14)), 0);
        assert_eq!((g.parent, g.attribute, g.is_attribute_percent), (0, 17, false));
    }

    #[test]
    fn a_trigger_round_trips_its_entries_and_maps_none_to_0() {
        let f = EeScenarioTriggerFields {
            condition_duration: 5,
            condition_start_time: 9,
            id: 3,
            is_on: true,
            is_in_cinematic: true,
            ..Default::default()
        };
        let mut b = Bytes::default();
        b.set_strings([(SavedText::Name, b"t"), (SavedText::Text, b"")]);
        let e = |first, op, value| EeScenarioEntry { first, op, value };
        let conditions = [e(1, 1, 4), e(0, 0, 0xffff_ffff)];
        let effects = [e(30, 2, 1), e(0, 0, 2)];
        assert_eq!(trigger_save(&mut b, &f, &conditions, &effects), 0);
        // 2 strings (6 + 5), 4 bools, 3 numbers, 2 counts, 2 conditions of 9 bytes, 2 effects of 12
        assert_eq!(b.data.len(), 11 + 4 + 12 + 8 + 18 + 24);
        let mut r = Bytes::over(b.data.clone());
        r.entries = [vec![EeScenarioEntry::default()], vec![EeScenarioEntry::default()]];
        let mut g = EeScenarioTriggerFields::default();
        assert_eq!(trigger_load(&mut r, &mut g), 0);
        assert_eq!(g, f);
        assert_eq!(r.entries[0], vec![e(1, 1, 4), e(0, 0, 0)]);
        assert_eq!(r.entries[1], vec![e(30, 2, 1), e(0, 0, 2)]);
        // a cut file returns its error at the entry it stops in
        let mut r = Bytes::over(b.data[..40].to_vec());
        r.entries = [vec![EeScenarioEntry::default()], vec![EeScenarioEntry::default()]];
        assert_eq!(trigger_load(&mut r, &mut EeScenarioTriggerFields::default()), 9);
        assert_eq!(r.entries[0].len(), 2);
    }

    #[test]
    fn an_area_stores_its_anchor_only_when_both_read_and_cuts_toward_zero() {
        let a = EeScenarioAreaSave {
            anchor_x: -3,
            anchor_y: 7,
            left: 1.5,
            top: 2.0,
            right: 9.25,
            bottom: 4.0,
            has_rectangle: true,
            select_mode: 2,
            tiles_time: 11,
            id: 6,
            ..Default::default()
        };
        let mut b = Bytes::default();
        b.set_strings([(SavedText::Name, b"a"), (SavedText::Text, b"b")]);
        assert_eq!(area_save(&mut b, &a), 0);
        let mut r = Bytes::over(b.data.clone());
        let mut g = EeScenarioAreaSave::default();
        assert_eq!(area_load(&mut r, &mut g), 0);
        assert_eq!(g, a);
        // an anchor of -2.7 is -2; a file cut inside the rectangle keeps the old rectangle
        let mut data = b.data.clone();
        data[12..16].copy_from_slice(&(-2.7f32).to_bits().to_le_bytes());
        let mut r = Bytes::over(data[..26].to_vec());
        let mut g = EeScenarioAreaSave { left: 8.0, ..Default::default() };
        assert_eq!(area_load(&mut r, &mut g), 9);
        assert_eq!((g.anchor_x, g.anchor_y, g.left), (-2, 7, 8.0));
    }

    #[test]
    fn media_strings_stop_at_the_first_error() {
        let mut b = Bytes::default();
        b.strings = (0..7).map(|i| (SavedText::Media(i), vec![b'a' + i as u8])).collect();
        assert_eq!(media_strings(&mut b, true), 0);
        let mut r = Bytes::over(b.data[..14].to_vec());
        assert_eq!(media_strings(&mut r, false), 9);
        assert_eq!(r.strings.len(), 2);
    }

    #[test]
    fn the_scan_gives_the_files_of_the_effects_that_play_a_sound() {
        use ee_base::fs::{FsWrite, MemoryBuffer};

        struct MemWriter<'a> {
            mem: &'a mut MemoryBuffer,
            /// Every other text is empty.
            sound: &'a [u8],
        }
        impl Stream for MemWriter<'_> {
            fn read_ulong(&mut self, _: &mut u32) -> i32 {
                9
            }
            fn read_long(&mut self, _: &mut i32) -> i32 {
                9
            }
            fn read_float(&mut self, _: &mut f32) -> i32 {
                9
            }
            fn read_bool(&mut self, _: &mut bool) -> i32 {
                9
            }
            fn write_ulong(&mut self, v: u32) -> i32 {
                self.mem.write_u32(v).code()
            }
            fn write_long(&mut self, v: i32) -> i32 {
                self.mem.write_u32(v as u32).code()
            }
            fn write_float(&mut self, v: f32) -> i32 {
                self.mem.write_u32(v.to_bits()).code()
            }
            fn write_bool(&mut self, v: bool) -> i32 {
                self.mem.write_bytes(&[u8::from(v)]).code()
            }
            fn load_string(&mut self, _: SavedText) -> i32 {
                9
            }
            fn save_string(&mut self, text: SavedText) -> i32 {
                let bytes = if text == SavedText::FileName { self.sound } else { b"" };
                crate::wide_text::WideText::from_bytes(bytes).save(self.mem).code()
            }
            fn list_clear(&mut self) {}
            fn list_push(&mut self, _: u32) {}
            fn list_count(&mut self) -> u32 {
                0
            }
            fn list_at(&mut self, _: u32) -> u32 {
                0
            }
        }

        let mut mem = MemoryBuffer::new(1024, true, 1);
        let write_u32 = |m: &mut MemoryBuffer, v: u32| assert_eq!(m.write_u32(v), Ok(()));
        // no triggers or conditions; a player's effect has the media action 0 too, but plays nothing
        let effects: [(EffectAction, &[u8]); 4] = [
            (EffectAction::Player(PlayerAction::Victory), b"unused.wav"),
            (EffectAction::Media(MediaKind::PlaySound), b"horn.wav"),
            (EffectAction::Media(MediaKind::ChangeText), b"text.wav"),
            (EffectAction::Media(MediaKind::SendDialogue), b"speech.mp3"),
        ];
        write_u32(&mut mem, 0);
        write_u32(&mut mem, 0);
        write_u32(&mut mem, effects.len() as u32);
        for (action, sound) in effects {
            let mut eff = effect_defaults();
            eff.set_action(action);
            let mut w = MemWriter { mem: &mut mem, sound };
            assert_eq!(effect_save(&mut w, &eff, SaveVersion::new(1, 0x2a)), 0);
        }
        // 0 objects, 0 areas, 0 timed entries, 0 pending effects
        for _ in 0..4 {
            write_u32(&mut mem, 0);
        }
        // 5 next-id counters + 2 floats
        for _ in 0..7 {
            write_u32(&mut mem, 0);
        }
        // 7 media strings
        {
            let mut w = MemWriter { mem: &mut mem, sound: b"" };
            assert_eq!(media_strings(&mut w, true), 0);
        }
        // minor >= 0x14: is_moving_camera (bool), start_x (f32), start_y (f32), show_debug_ids (bool)
        assert_eq!(mem.write_bytes(&[0]).code(), 0);
        write_u32(&mut mem, 0);
        write_u32(&mut mem, 0);
        assert_eq!(mem.write_bytes(&[0]).code(), 0);
        // 0 dialog messages
        write_u32(&mut mem, 0);
        // export name + last chat strings
        {
            let mut w = MemWriter { mem: &mut mem, sound: b"" };
            for text in [SavedText::ExportName, SavedText::LastChat] {
                assert_eq!(w.save_string(text), 0);
            }
        }
        assert_eq!(mem.set_position(0, 0), Ok(()));

        let scanned = scan_effect_sounds(&mut mem, SaveVersion::new(1, 0x2a)).expect("valid scenario chunk");
        assert_eq!(scanned, [b"horn.wav".to_vec(), b"speech.mp3".to_vec()]);
    }
}
