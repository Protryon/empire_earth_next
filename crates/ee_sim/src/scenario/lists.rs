//! The manager's element lists as the scenario editor changes them (`EEScenarioManager`'s `Sort*`, `New*`,
//! `Move*Up`/`Move*Down`, `Delete*`, `Duplicate*`, the name lists and the id searches) and the index upkeep that
//! follows each change: the `Renumber*` (a swap or a delete) and `Remap*` (an old-to-new map) broadcasts over every
//! element that refers to the list, the element classes' own `Renumber*`/`Remap*` and `EERemapID` included.
//!
//! List edits release their record borrows before invoking operations that can re-enter the manager.

use super::store::ScenarioStore;
use crate::ids::{ScenarioElementId, ScenarioManagerId};

#[cfg(not(test))]
use crate::scenario::condition::choose_player_recorded;
use crate::scenario::fields::{
    self, EeScenarioConditionFields, EeScenarioEffectFields, EeScenarioObjectFields, EE_SCENARIO_RENUMBER_AREAS,
    EE_SCENARIO_RENUMBER_OBJECTS, EE_SCENARIO_RENUMBER_TRIGGERS,
};
#[cfg(not(test))]
use crate::scenario::host::Host;
use crate::scenario::manager::{EeScenarioManagerFields, EeScenarioTimedQueue, EeScenarioUnitClassMedia};

/// Manager list slots shared by the editor, replay fixtures and save stream.
/// Pending effects occupy the sixth slot and are not normally editable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum ScenarioElementKind {
    Triggers = 0,
    Conditions = 1,
    Effects = 2,
    Objects = 3,
    Areas = 4,
    Pending = 5,
}
impl ScenarioElementKind {
    pub const EDITABLE: [Self; 5] = [Self::Triggers, Self::Conditions, Self::Effects, Self::Objects, Self::Areas];
    /// The manager historically maps every out-of-range slot to its pending list.
    pub fn from_slot(slot: u32) -> Self {
        Self::EDITABLE.get(slot as usize).copied().unwrap_or(Self::Pending)
    }
    pub const fn code(self) -> u32 {
        self as u32
    }
}

/// Name views in the editor's fixture order. User views exclude the built-in
/// entries, and user conditions also exclude generated object conditions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum NameList {
    Triggers = 0,
    Conditions = 1,
    UserConditions = 2,
    Effects = 3,
    UserEffects = 4,
    Objects = 5,
    UserObjects = 6,
    Areas = 7,
    UserAreas = 8,
}

impl NameList {
    pub const ALL: [Self; 9] = [
        Self::Triggers,
        Self::Conditions,
        Self::UserConditions,
        Self::Effects,
        Self::UserEffects,
        Self::Objects,
        Self::UserObjects,
        Self::Areas,
        Self::UserAreas,
    ];
}

/// The localized strings for `IDS_COPY`, `IDS_EXISTS` and the built-in names
/// (`IDS_ALWAYS_TRUE`, `IDS_DO_NOTHING`, `IDS_NONE`, `IDS_OFF_MAP`, `IDS_PREVIOUS_LOCATION`).
pub const EE_SCENARIO_STRING_COPY: usize = 0;
pub const EE_SCENARIO_STRING_EXISTS: usize = 1;
pub const EE_SCENARIO_STRING_ALWAYS_TRUE: usize = 2;
pub const EE_SCENARIO_STRING_DO_NOTHING: usize = 3;
pub const EE_SCENARIO_STRING_NONE: usize = 4;
pub const EE_SCENARIO_STRING_OFF_MAP: usize = 5;
pub const EE_SCENARIO_STRING_PREVIOUS_LOCATION: usize = 6;
/// Their string ids (`IDS_COPY` .. `IDS_PREVIOUS_LOCATION`, ee/EEStringIDs.h).
pub(crate) const EE_SCENARIO_STRING_IDS: [usize; 7] = [13002, 13003, 13004, 13005, 13001, 13006, 13007];

/// `kSMConditionObject`: an object's Exists condition (they stay at the end of the conditions).
const CONDITION_OBJECT: u32 = 1;
/// The "deleted" new index of a renumbering (32 bits set, as the indices read from a scenario).
const DELETED: u32 = 0xffff_ffff;

/// Generational handle. A missing slot or unsuccessful search yields None.
pub type Element = Option<ScenarioElementId>;

/// Editor operations borrow the manager and element arenas for the entire edit.
pub trait Lists {
    fn count(&mut self, list: ScenarioElementKind) -> usize;
    fn at(&mut self, list: ScenarioElementKind, index: usize) -> Element;
    fn set(&mut self, list: ScenarioElementKind, index: usize, element: Element);
    fn insert(&mut self, list: ScenarioElementKind, index: usize, element: Element);
    fn erase(&mut self, list: ScenarioElementKind, index: usize);
    fn push(&mut self, list: ScenarioElementKind, element: Element);
    fn create(&mut self, list: ScenarioElementKind) -> Element;
    fn copy(&mut self, list: ScenarioElementKind, from: usize, to: Element);
    fn destroy(&mut self, list: ScenarioElementKind, element: Element);
    fn name(&mut self, list: ScenarioElementKind, element: Element) -> Vec<u8>;
    fn set_name(&mut self, list: ScenarioElementKind, element: Element, name: &[u8]);
    fn id(&mut self, list: ScenarioElementKind, element: Element) -> u32;
    fn set_id(&mut self, list: ScenarioElementKind, element: Element, id: u32);
    fn with_condition(&mut self, element: Element, f: &mut dyn FnMut(&mut EeScenarioConditionFields));
    fn with_effect(&mut self, element: Element, f: &mut dyn FnMut(&mut EeScenarioEffectFields));
    fn with_object(&mut self, element: Element, f: &mut dyn FnMut(&mut EeScenarioObjectFields));
    /// An effect's object list.
    fn with_effect_objects(&mut self, element: Element, f: &mut dyn FnMut(&mut [u32]));
    fn edit_references(&mut self, effects: bool, edit: &mut dyn FnMut(&mut u32));
    /// The language's string `which` (`EE_SCENARIO_STRING_*`).
    fn resource(&mut self, which: usize) -> Vec<u8>;
    fn with_manager(&mut self, f: &mut dyn FnMut(&mut EeScenarioManagerFields));
    fn with_timed(&mut self, f: &mut dyn FnMut(&mut EeScenarioTimedQueue));
}

/// `sprintf("%ld")` of an `unsigned long` id or counter.
fn num(value: u32) -> Vec<u8> {
    (value as i32).to_string().into_bytes()
}

fn cat(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

/// The number of characters (`UWideString::GetLength`, ee_plat_core's `PlatMbsLen`).
fn chars(s: &[u8]) -> usize {
    ee_base::plat_core::utf8::char_len(s)
}

/// `inString[index]`: the first byte of character `index` (0 out of range).
fn char_at(s: &[u8], index: usize) -> u8 {
    if index >= chars(s) {
        return 0;
    }
    s[ee_base::plat_core::utf8::bytes_of_chars(s, index)]
}

/// The first `count` characters (`CopyString(s, count)`).
fn first_chars(s: &[u8], count: usize) -> &[u8] {
    &s[..ee_base::plat_core::utf8::bytes_of_chars(s, count)]
}

/// Without its first character (`PlatMbsNInc(s, 1)`).
fn after_first(s: &[u8]) -> &[u8] {
    &s[ee_base::plat_core::utf8::bytes_of_chars(s, 1)..]
}

/// The `Duplicate*` name's stem: a bracketed name ("<name>", over 2 characters) loses its brackets (the closing one
/// only when it is there).
fn stem(name: &[u8]) -> Vec<u8> {
    let mut stem = name.to_vec();
    if chars(&stem) > 2 && char_at(&stem, 0) == b'<' {
        stem = after_first(&stem).to_vec();
        let n = chars(&stem);
        if char_at(&stem, n.wrapping_sub(1)) == b'>' {
            stem = first_chars(&stem, n - 1).to_vec();
        }
    }
    stem
}

/// The first condition that is an object's (its index, the count when none): the user conditions end there.
fn first_object_condition<L: Lists + ?Sized>(l: &mut L) -> usize {
    let n = l.count(ScenarioElementKind::Conditions);
    (0..n)
        .find(|&i| {
            let e = l.at(ScenarioElementKind::Conditions, i);
            let mut is_obj = false;
            l.with_condition(e, &mut |c| is_obj = c.mType == CONDITION_OBJECT);
            is_obj
        })
        .unwrap_or(n)
}

fn snapshot<L: Lists + ?Sized>(l: &mut L, list: ScenarioElementKind) -> Vec<Element> {
    (0..l.count(list)).map(|i| l.at(list, i)).collect()
}

/// The old-to-new map of a reordered list (`EESMIDMap`: from new index `from` on, each element's old place).
fn map_of<L: Lists + ?Sized>(l: &mut L, list: ScenarioElementKind, old: &[Element], from: usize) -> Vec<(u32, u32)> {
    let mut map: Vec<(u32, u32)> = Vec::new();
    for new in from..l.count(list) {
        let e = l.at(list, new);
        if let Some(o) = old.iter().position(|&x| x == e) {
            if !map.iter().any(|&(k, _)| k == o as u32) {
                map.push((o as u32, new as u32));
            }
        }
    }
    map.sort_by_key(|&(k, _)| k);
    map
}

/// `EERemapID`: the index through the map, 0 when the map has no entry.
fn remap_id(id: &mut u32, map: &[(u32, u32)]) {
    *id = map.binary_search_by_key(id, |&(k, _)| k).map_or(0, |i| map[i].1);
}

/// `std::stable_sort` of `list[from..to]` by name (`UWideString::operator<`: `PlatMbsCmp`, byte order).
fn sort_range<L: Lists + ?Sized>(l: &mut L, list: ScenarioElementKind, from: usize, to: usize) {
    if from >= to {
        return;
    }
    let mut named: Vec<(Vec<u8>, Element)> = (from..to)
        .map(|i| {
            let e = l.at(list, i);
            (l.name(list, e), e)
        })
        .collect();
    named.sort_by(|a, b| a.0.cmp(&b.0));
    for (k, (_, e)) in named.into_iter().enumerate() {
        l.set(list, from + k, e);
    }
}

/// An index change of `list`'s entries passed to every element that refers to the list (`Renumber*`: `old` and
/// `new` swapped, or `old` deleted when `new` is [`DELETED`]).
pub fn renumber<L: Lists + ?Sized>(l: &mut L, list: ScenarioElementKind, old: u32, new: u32) {
    match list {
        ScenarioElementKind::Triggers | ScenarioElementKind::Objects | ScenarioElementKind::Areas => {
            let kind = match list {
                ScenarioElementKind::Triggers => EE_SCENARIO_RENUMBER_TRIGGERS,
                ScenarioElementKind::Objects => EE_SCENARIO_RENUMBER_OBJECTS,
                _ => EE_SCENARIO_RENUMBER_AREAS,
            };
            if list != ScenarioElementKind::Areas {
                for i in 0..l.count(ScenarioElementKind::Conditions) {
                    let e = l.at(ScenarioElementKind::Conditions, i);
                    l.with_condition(e, &mut |c| fields::condition_renumber(c, kind, old, new));
                }
            }
            for effects in [ScenarioElementKind::Effects, ScenarioElementKind::Objects, ScenarioElementKind::Pending] {
                if effects == ScenarioElementKind::Objects {
                    if list == ScenarioElementKind::Triggers {
                        continue;
                    }
                    for i in 0..l.count(ScenarioElementKind::Objects) {
                        let e = l.at(ScenarioElementKind::Objects, i);
                        l.with_object(e, &mut |o| fields::object_renumber(o, kind, old, new));
                    }
                    continue;
                }
                for i in 0..l.count(effects) {
                    let e = l.at(effects, i);
                    l.with_effect(e, &mut |ef| fields::effect_renumber(ef, kind, old, new));
                    if list == ScenarioElementKind::Objects {
                        l.with_effect_objects(e, &mut |objs| {
                            for id in objs {
                                fields::renumber(id, old, new);
                            }
                        });
                    }
                }
            }
        }
        ScenarioElementKind::Conditions | ScenarioElementKind::Effects => {
            let effects = list == ScenarioElementKind::Effects;
            l.edit_references(effects, &mut |id| fields::renumber(id, old, new));
            if effects {
                l.with_timed(&mut |q| q.renumber(old, new));
            }
        }
        _ => {}
    }
}

/// An old-to-new map of `list`'s indices applied to every element that refers to the list (`Remap*`).
pub fn remap<L: Lists + ?Sized>(l: &mut L, list: ScenarioElementKind, map: &[(u32, u32)]) {
    match list {
        ScenarioElementKind::Triggers | ScenarioElementKind::Objects | ScenarioElementKind::Areas => {
            if list != ScenarioElementKind::Areas {
                for i in 0..l.count(ScenarioElementKind::Conditions) {
                    let e = l.at(ScenarioElementKind::Conditions, i);
                    l.with_condition(e, &mut |c| {
                        remap_id(
                            if list == ScenarioElementKind::Triggers { &mut c.mTrigger } else { &mut c.mObjectIndex },
                            map,
                        );
                    });
                }
            }
            for effects in [ScenarioElementKind::Effects, ScenarioElementKind::Objects, ScenarioElementKind::Pending] {
                if effects == ScenarioElementKind::Objects {
                    if list == ScenarioElementKind::Triggers {
                        continue;
                    }
                    for i in 0..l.count(ScenarioElementKind::Objects) {
                        let e = l.at(ScenarioElementKind::Objects, i);
                        l.with_object(e, &mut |o| {
                            if list == ScenarioElementKind::Areas {
                                remap_id(&mut o.mArea, map);
                            } else {
                                remap_id(&mut o.mParent, map);
                                remap_id(&mut o.mNearObject, map);
                            }
                        });
                    }
                    continue;
                }
                for i in 0..l.count(effects) {
                    let e = l.at(effects, i);
                    l.with_effect(e, &mut |f| match list {
                        ScenarioElementKind::Areas => {
                            for id in [&mut f.mTaskArea, &mut f.mTargetArea, &mut f.mPlaceArea, &mut f.mLocationArea] {
                                remap_id(id, map);
                            }
                        }
                        ScenarioElementKind::Objects => {
                            for id in [
                                &mut f.mObject,
                                &mut f.mLocationObject,
                                &mut f.mTaskObject,
                                &mut f.mPlaceObject,
                                &mut f.mTargetObject,
                            ] {
                                remap_id(id, map);
                            }
                        }
                        _ => remap_id(&mut f.mTrigger, map),
                    });
                    if list == ScenarioElementKind::Objects {
                        l.with_effect_objects(e, &mut |objs| {
                            for id in objs {
                                remap_id(id, map);
                            }
                        });
                    }
                }
            }
        }
        ScenarioElementKind::Conditions | ScenarioElementKind::Effects => {
            let effects = list == ScenarioElementKind::Effects;
            l.edit_references(effects, &mut |id| remap_id(id, map));
            if effects {
                let olds: Vec<u32> = map.iter().map(|&(k, _)| k).collect();
                let news: Vec<u32> = map.iter().map(|&(_, v)| v).collect();
                l.with_timed(&mut |q| q.remap(&olds, &news));
            }
        }
        _ => {}
    }
}

/// `Sort*`: the user entries by name, then every reference remapped. Areas from 2 (the built-ins first), effects
/// from 1 (Do Nothing first, the timed effects dropped), objects from 1 (None first; then the object conditions by
/// name and the conditions remapped), conditions from 1 to the first object condition, triggers all.
pub fn sort<L: Lists + ?Sized>(l: &mut L, list: ScenarioElementKind) {
    let old = snapshot(l, list);
    let n = old.len();
    match list {
        ScenarioElementKind::Areas => {
            sort_range(l, list, 2, n);
            let map = map_of(l, list, &old, 0);
            remap(l, list, &map);
        }
        ScenarioElementKind::Conditions => {
            let end = first_object_condition(l);
            sort_range(l, list, 1, end);
            let map = map_of(l, list, &old, 0);
            remap(l, list, &map);
        }
        ScenarioElementKind::Effects => {
            l.with_timed(&mut |q| q.entries.clear());
            sort_range(l, list, 1, n);
            let map = map_of(l, list, &old, 1);
            remap(l, list, &map);
        }
        ScenarioElementKind::Objects => {
            let old_conditions = snapshot(l, ScenarioElementKind::Conditions);
            sort_range(l, list, 1, n);
            let start = first_object_condition(l);
            sort_range(l, ScenarioElementKind::Conditions, start, old_conditions.len());
            let map = map_of(l, list, &old, 1);
            remap(l, list, &map);
            let map = map_of(l, ScenarioElementKind::Conditions, &old_conditions, 1);
            remap(l, ScenarioElementKind::Conditions, &map);
        }
        ScenarioElementKind::Triggers => {
            sort_range(l, list, 0, n);
            let map = map_of(l, list, &old, 0);
            remap(l, list, &map);
        }
        _ => {}
    }
}

/// The counter of the list's ids (`mNextTriggerID` ...).
fn next_id(m: &mut EeScenarioManagerFields, list: ScenarioElementKind) -> &mut u32 {
    match list {
        ScenarioElementKind::Triggers => &mut m.mNextTriggerID,
        ScenarioElementKind::Conditions => &mut m.mNextConditionID,
        ScenarioElementKind::Effects => &mut m.mNextEffectID,
        ScenarioElementKind::Objects => &mut m.mNextObjectID,
        _ => &mut m.mNextAreaID,
    }
}

/// `++counter`.
fn bump<L: Lists + ?Sized>(l: &mut L, list: ScenarioElementKind) -> u32 {
    let mut out = 0;
    l.with_manager(&mut |m| {
        let id = next_id(m, list);
        *id = id.wrapping_add(1);
        out = *id;
    });
    out
}

/// An object's Exists condition, appended (`NewObject` and `DuplicateObject` name it themselves).
fn add_object_condition<L: Lists + ?Sized>(l: &mut L) -> Element {
    let c = l.create(ScenarioElementKind::Conditions);
    l.push(ScenarioElementKind::Conditions, c);
    c
}

/// `New*`: a new element named "<KindN>" (N the counter before its increment, the id the counter after); a
/// condition goes before the object conditions (the conditions remapped), an object gets its Exists condition
/// (not the first object, None). Returns the element.
pub fn new<L: Lists + ?Sized>(l: &mut L, list: ScenarioElementKind) -> Element {
    let kind: &[u8] = match list {
        ScenarioElementKind::Triggers => b"Trigger",
        ScenarioElementKind::Conditions => b"Condition",
        ScenarioElementKind::Effects => b"Effect",
        ScenarioElementKind::Objects => {
            let o = l.create(list);
            let id = bump(l, list);
            l.set_id(list, o, id);
            l.push(list, o);
            if l.count(list) <= 1 {
                return o;
            }
            let c = add_object_condition(l);
            let id = bump(l, ScenarioElementKind::Conditions);
            let exists = l.resource(EE_SCENARIO_STRING_EXISTS);
            let object_name = l.name(list, o);
            l.set_name(
                ScenarioElementKind::Conditions,
                c,
                &cat(&[b"<", &num(id), b":", &object_name, b" ", &exists, b">"]),
            );
            l.set_id(ScenarioElementKind::Conditions, c, id);
            let n = l.count(list);
            l.with_condition(c, &mut |f| {
                f.mType = CONDITION_OBJECT;
                f.mObjectIndex = (n - 1) as u32;
            });
            return o;
        }
        _ => b"Area",
    };
    let old = if list == ScenarioElementKind::Conditions { snapshot(l, list) } else { Vec::new() };
    let at = if list == ScenarioElementKind::Conditions { first_object_condition(l) } else { 0 };
    let mut counter = 0;
    l.with_manager(&mut |m| counter = *next_id(m, list));
    let id = bump(l, list);
    let e = l.create(list);
    l.set_name(list, e, &cat(&[b"<", kind, &num(counter), b">"]));
    l.set_id(list, e, id);
    if list == ScenarioElementKind::Conditions {
        l.insert(list, at, e);
        let map = map_of(l, list, &old, 0);
        remap(l, list, &map);
    } else {
        l.push(list, e);
    }
    e
}

/// `Move*Up` (`up`) or `Move*Down`: the entry swapped with its neighbour and the references renumbered; nothing for
/// a built-in entry, the first user entry moved up, the last moved down, a condition moved down onto an object
/// condition. An object's Exists condition moves with it. An index past the end does nothing (the original read
/// and wrote past the vector).
pub fn move_entry<L: Lists + ?Sized>(l: &mut L, list: ScenarioElementKind, index: u32, up: bool) {
    let n = l.count(list) as u32;
    if index >= n {
        return;
    }
    let other = if up {
        let first = match list {
            ScenarioElementKind::Areas => 3,
            ScenarioElementKind::Triggers => 1,
            _ => 2,
        };
        if index < first {
            return;
        }
        index - 1
    } else {
        let first = match list {
            ScenarioElementKind::Areas => 2,
            ScenarioElementKind::Triggers => 0,
            _ => 1,
        };
        if index < first || index == n - 1 {
            return;
        }
        if list == ScenarioElementKind::Conditions && index + 1 >= first_object_condition(l) as u32 {
            return;
        }
        index + 1
    };
    let (i, j) = (index as usize, other as usize);
    let a = l.at(list, i);
    let b = l.at(list, j);
    l.set(list, i, b);
    l.set(list, j, a);
    if list == ScenarioElementKind::Objects {
        let count = l.count(ScenarioElementKind::Conditions);
        let end = if up { count } else { count.saturating_sub(1) };
        for k in 1..end {
            let c = l.at(ScenarioElementKind::Conditions, k);
            let mut matched = false;
            l.with_condition(c, &mut |f| matched = f.mType == CONDITION_OBJECT && f.mObjectIndex == index);
            if !matched {
                continue;
            }
            let k2 = if up { k - 1 } else { k + 1 };
            let d = l.at(ScenarioElementKind::Conditions, k2);
            l.set(ScenarioElementKind::Conditions, k, d);
            l.set(ScenarioElementKind::Conditions, k2, c);
            renumber(l, ScenarioElementKind::Conditions, k as u32, k2 as u32);
            break;
        }
    }
    renumber(l, list, index, other);
}

/// `Delete*`: the entry erased and freed and the references renumbered (references to it become 0); an effect's
/// timed entries go first, an object's Exists condition after it. False (nothing done) for a built-in entry (the
/// first two areas, Always True, Do Nothing, None) or an index past the end (the original erased past the vector).
pub fn delete<L: Lists + ?Sized>(l: &mut L, list: ScenarioElementKind, index: u32) -> bool {
    let first = match list {
        ScenarioElementKind::Areas => 2,
        ScenarioElementKind::Triggers => 0,
        _ => 1,
    };
    if index < first || index >= l.count(list) as u32 {
        return false;
    }
    let i = index as usize;
    let e = l.at(list, i);
    if list == ScenarioElementKind::Effects {
        l.with_timed(&mut |q| q.remove_effect(index as i32));
    }
    l.erase(list, i);
    l.destroy(list, e);
    if list == ScenarioElementKind::Objects {
        for k in 1..l.count(ScenarioElementKind::Conditions) {
            let c = l.at(ScenarioElementKind::Conditions, k);
            let mut matched = false;
            l.with_condition(c, &mut |f| matched = f.mType == CONDITION_OBJECT && f.mObjectIndex == index);
            if matched {
                delete(l, ScenarioElementKind::Conditions, k as u32);
                break;
            }
        }
    }
    renumber(l, list, index, DELETED);
    true
}

/// `Duplicate*`: a copy of entry `index` named "<stem_Copy>" with the next id, appended (a condition inserted
/// before the object conditions, the conditions remapped; an object named "stem_Copy" when its name was not
/// bracketed, with its own "name Exists" condition). Returns the copy, or None for an index past the end.
pub fn duplicate<L: Lists + ?Sized>(l: &mut L, list: ScenarioElementKind, index: u32) -> Element {
    if index >= l.count(list) as u32 {
        return None;
    }
    let i = index as usize;
    let old = if list == ScenarioElementKind::Conditions { snapshot(l, list) } else { Vec::new() };
    let at = if list == ScenarioElementKind::Conditions { first_object_condition(l) } else { 0 };
    let source = l.at(list, i);
    let name = l.name(list, source);
    let copy = l.resource(EE_SCENARIO_STRING_COPY);
    let new_name = if list == ScenarioElementKind::Objects && !(chars(&name) > 2 && char_at(&name, 0) == b'<') {
        cat(&[&name, b"_", &copy])
    } else if list == ScenarioElementKind::Objects {
        // the original's own strip: a name without its closing bracket keeps its opening one
        let stripped = after_first(&name);
        let n = chars(stripped);
        let stem = if char_at(stripped, n.wrapping_sub(1)) == b'>' {
            first_chars(stripped, n - 1).to_vec()
        } else {
            name.clone()
        };
        cat(&[b"<", &stem, b"_", &copy, b">"])
    } else {
        cat(&[b"<", &stem(&name), b"_", &copy, b">"])
    };
    let e = l.create(list);
    l.copy(list, i, e);
    l.set_name(list, e, &new_name);
    let id = bump(l, list);
    l.set_id(list, e, id);
    match list {
        ScenarioElementKind::Conditions => {
            l.insert(list, at, e);
            let map = map_of(l, list, &old, 0);
            remap(l, list, &map);
        }
        ScenarioElementKind::Objects => {
            l.push(list, e);
            let c = add_object_condition(l);
            let exists = l.resource(EE_SCENARIO_STRING_EXISTS);
            let object_name = l.name(list, e);
            l.set_name(ScenarioElementKind::Conditions, c, &cat(&[&object_name, b" ", &exists]));
            let n = l.count(list);
            l.with_condition(c, &mut |f| {
                f.mType = CONDITION_OBJECT;
                f.mObjectIndex = (n - 1) as u32;
            });
            let id = bump(l, ScenarioElementKind::Conditions);
            l.set_id(ScenarioElementKind::Conditions, c, id);
        }
        _ => l.push(list, e),
    }
    e
}

/// `Find*ByID` (conditions, effects, objects by `mL64`): the first matching element, if any.
pub fn find<L: Lists + ?Sized>(l: &mut L, list: ScenarioElementKind, id: i32) -> Element {
    for i in 0..l.count(list) {
        let e = l.at(list, i);
        if l.id(list, e) == id as u32 {
            return e;
        }
    }
    None
}

/// Write the object and its generated condition names in the same store.
/// An unlinked object has index -1 and matches a condition of index 0xffffffff.
pub(super) fn set_object_name(
    store: &mut ScenarioStore,
    manager: Option<ScenarioManagerId>,
    object: ScenarioElementId,
    name: &[u8],
) {
    let o = store.element_mut(object).and_then(|e| e.as_object_mut()).expect("live object");
    o.mName.assign_bytes(name);
    let label = cat(&[o.mName.bytes(), b" Exists"]);
    let Some(manager) = manager.and_then(|id| store.manager(id)) else { return };
    let index = manager
        .lists
        .list(ScenarioElementKind::Objects)
        .iter()
        .position(|&id| id == object)
        .map_or(u32::MAX, |i| i as u32);
    let conditions = manager.lists.list(ScenarioElementKind::Conditions).clone();
    for id in conditions.into_iter().skip(1) {
        let Some(c) = store.element_mut(id).and_then(|e| e.as_condition_mut()) else { continue };
        if c.mFields.mType == CONDITION_OBJECT && c.mFields.mObjectIndex == index {
            c.mName.assign_bytes(&label);
        }
    }
}

/// Follow parents up to the root or a missing slot. A repeated object,
/// including the edited object itself, breaks the link back to the root.
pub(super) fn set_parent(
    store: &mut ScenarioStore,
    manager: Option<ScenarioManagerId>,
    object: ScenarioElementId,
    parent: i32,
) {
    let mut value = parent as u32;
    if let Some(manager) = manager.and_then(|id| store.manager(id)) {
        let list = manager.lists.list(ScenarioElementKind::Objects);
        let mut visited = vec![object];
        let mut next = value;
        while let Some(&id) = list.get(next as usize) {
            if Some(&id) == list.first() {
                break;
            }
            if visited.contains(&id) {
                value = 0;
                break;
            }
            visited.push(id);
            let Some(o) = store.element(id).and_then(|e| e.as_object()) else {
                value = 0;
                break;
            };
            next = o.mFields.mParent;
        }
    }
    store.element_mut(object).and_then(|e| e.as_object_mut()).expect("live object").mFields.mParent = value;
}

/// `GetObjectIndex`: the element's place in the list, -1 when it is not there.
pub fn index_of<L: Lists + ?Sized>(l: &mut L, list: ScenarioElementKind, element: Element) -> i32 {
    (0..l.count(list)).find(|&i| l.at(list, i) == element).map_or(-1, |i| i as i32)
}

/// The `Get*Names` lists, each name "[id]"-prefixed while the manager shows debug ids. The user lists leave out the
/// built-ins (and the object conditions); the conditions' list first renames each object condition
/// "<object name Exists>" (English text, as the original).
pub fn names_in(
    store: &mut super::store::ScenarioStore,
    manager: crate::ids::ScenarioManagerId,
    which: NameList,
) -> Vec<Vec<u8>> {
    let (list, from) = match which {
        NameList::Triggers => (ScenarioElementKind::Triggers, 0),
        NameList::Conditions => (ScenarioElementKind::Conditions, 0),
        NameList::UserConditions => (ScenarioElementKind::Conditions, 1),
        NameList::Effects => (ScenarioElementKind::Effects, 0),
        NameList::UserEffects => (ScenarioElementKind::Effects, 1),
        NameList::Objects => (ScenarioElementKind::Objects, 0),
        NameList::UserObjects => (ScenarioElementKind::Objects, 1),
        NameList::Areas => (ScenarioElementKind::Areas, 0),
        NameList::UserAreas => (ScenarioElementKind::Areas, 2),
    };
    let Some(owner) = store.manager(manager) else { return Vec::new() };
    let debug = owner.fields.mShowDebugIDs;
    let count = owner.lists.list(list).len();
    let mut out = Vec::with_capacity(count.saturating_sub(from));
    for i in from..count {
        // Only condition names can change. Neither the manager nor its list is
        // released while the names are copied into the editor's result.
        let lists = &store.manager(manager).unwrap().lists;
        let id = lists.list(list)[i];
        if list == ScenarioElementKind::Conditions {
            if let Some(c) =
                store.element(id).and_then(|e| e.as_condition()).filter(|c| c.mFields.mType == CONDITION_OBJECT)
            {
                if which == NameList::UserConditions {
                    continue;
                }
                if let Some(&object) = lists.list(ScenarioElementKind::Objects).get(c.mFields.mObjectIndex as usize) {
                    let name = store.element(object).map_or(&[][..], |o| o.name().bytes());
                    let label = cat(&[b"<", name, b" Exists>"]);
                    store.element_mut(id).unwrap().name_mut().assign_bytes(&label);
                }
            }
        }
        let e = store.element(id);
        let mut item = if debug { cat(&[b"[", &num(e.map_or(0, |e| e.id())), b"]"]) } else { Vec::new() };
        if let Some(e) = e {
            item.extend_from_slice(e.name().bytes());
        }
        out.push(item);
    }
    out
}

/// The editor can target a staged manager. Object names still propagate
/// to the published manager, matching the original SetName behavior.
pub struct LiveLists<'a> {
    store: &'a mut ScenarioStore,
    manager: ScenarioManagerId,
    current: Option<ScenarioManagerId>,
}

impl<'a> LiveLists<'a> {
    #[cfg(not(test))]
    pub fn in_world(world: &'a mut crate::World, manager: ScenarioManagerId) -> Self {
        let current = super::entry::current_manager_in(world);
        Self { store: world.scenario_mut(), manager, current }
    }

    fn edit(&mut self, list: ScenarioElementKind, f: impl FnOnce(&mut Vec<ScenarioElementId>)) {
        if let Some(m) = self.store.manager_mut(self.manager) {
            f(m.lists.list_mut(list));
        }
    }
}

impl Lists for LiveLists<'_> {
    fn count(&mut self, list: ScenarioElementKind) -> usize {
        self.store.manager(self.manager).map_or(0, |m| m.lists.list(list).len())
    }
    fn at(&mut self, list: ScenarioElementKind, index: usize) -> Element {
        self.store.manager(self.manager)?.lists.list(list).get(index).copied()
    }
    fn set(&mut self, list: ScenarioElementKind, index: usize, element: Element) {
        self.edit(list, |v| v[index] = element.expect("live scenario element"));
    }
    fn insert(&mut self, list: ScenarioElementKind, index: usize, element: Element) {
        self.edit(list, |v| v.insert(index, element.expect("live scenario element")));
    }
    fn erase(&mut self, list: ScenarioElementKind, index: usize) {
        self.edit(list, |v| {
            v.remove(index);
        });
    }
    fn push(&mut self, list: ScenarioElementKind, element: Element) {
        self.edit(list, |v| v.push(element.expect("live scenario element")));
    }
    fn create(&mut self, list: ScenarioElementKind) -> Element {
        Some(self.store.new_element(list))
    }
    fn copy(&mut self, list: ScenarioElementKind, from: usize, to: Element) {
        let src = self.store.manager(self.manager).expect("live manager").lists.list(list)[from];
        self.store.copy_element(list, (to.expect("live scenario element"), src));
    }
    fn destroy(&mut self, _list: ScenarioElementKind, element: Element) {
        if let Some(id) = element {
            self.store.remove_element(id);
        }
    }
    fn name(&mut self, _list: ScenarioElementKind, element: Element) -> Vec<u8> {
        self.store.element(element.expect("live scenario element")).map(|e| e.name().bytes_vec()).unwrap_or_default()
    }
    fn set_name(&mut self, list: ScenarioElementKind, element: Element, name: &[u8]) {
        let name = name.split(|b| *b == 0).next().unwrap_or_default();
        let id = element.expect("live scenario element");
        if list == ScenarioElementKind::Objects {
            set_object_name(self.store, self.current, id, name);
        } else if let Some(e) = self.store.element_mut(id) {
            e.name_mut().assign_bytes(name);
        }
    }
    fn id(&mut self, _list: ScenarioElementKind, element: Element) -> u32 {
        self.store.element(element.expect("live scenario element")).map_or(0, super::store::ScenarioElement::id)
    }
    fn set_id(&mut self, _list: ScenarioElementKind, element: Element, value: u32) {
        if let Some(e) = self.store.element_mut(element.expect("live scenario element")) {
            *e.id_mut() = value;
        }
    }
    fn with_condition(&mut self, element: Element, f: &mut dyn FnMut(&mut EeScenarioConditionFields)) {
        if let Some(c) =
            self.store.element_mut(element.expect("live scenario element")).and_then(|e| e.as_condition_mut())
        {
            f(&mut c.mFields);
        }
    }
    fn with_effect(&mut self, element: Element, f: &mut dyn FnMut(&mut EeScenarioEffectFields)) {
        if let Some(e) = self.store.element_mut(element.expect("live scenario element")).and_then(|e| e.as_effect_mut())
        {
            f(&mut e.mFields);
        }
    }
    fn with_object(&mut self, element: Element, f: &mut dyn FnMut(&mut EeScenarioObjectFields)) {
        if let Some(o) = self.store.element_mut(element.expect("live scenario element")).and_then(|e| e.as_object_mut())
        {
            f(&mut o.mFields);
        }
    }
    fn with_effect_objects(&mut self, element: Element, f: &mut dyn FnMut(&mut [u32])) {
        use crate::world::unit_arrays::VecMember;
        if let Some(e) = self.store.element_mut(element.expect("live scenario element")).and_then(|e| e.as_effect_mut())
        {
            f(e.mObjects.as_mut_slice());
        }
    }
    fn edit_references(&mut self, effects: bool, edit: &mut dyn FnMut(&mut u32)) {
        self.store.edit_references(self.manager, effects, edit);
    }
    fn resource(&mut self, which: usize) -> Vec<u8> {
        resource_name(EE_SCENARIO_STRING_IDS[which] as u16)
    }
    fn with_manager(&mut self, f: &mut dyn FnMut(&mut EeScenarioManagerFields)) {
        if let Some(m) = self.store.manager_mut(self.manager) {
            f(&mut m.fields);
        }
    }
    fn with_timed(&mut self, f: &mut dyn FnMut(&mut EeScenarioTimedQueue)) {
        if let Some(m) = self.store.manager_mut(self.manager) {
            f(&mut m.timed);
        }
    }
}

/// `kSMConditionAlwaysTrue`, `kSMEffectNone`: the built-in condition's and effect's types.
const CONDITION_ALWAYS_TRUE: u32 = 0;
const EFFECT_NONE: u32 = 0;

fn resource_name(id: u16) -> Vec<u8> {
    match ee_base::util::strings::resource_string_for_get(id) {
        Some(text) => text.strip_suffix(b"\0").unwrap_or(&text).to_vec(),
        None => {
            ee_base::error::record_native_error(1814);
            Vec::new()
        }
    }
}

/// Rebuild each list immediately after dropping its old elements. Element
/// handles depend on this allocation order. Pending IDs are detached last.
pub(super) fn reset(store: &mut ScenarioStore, manager: ScenarioManagerId, current: Option<ScenarioManagerId>) {
    reset_lists(store, manager, current, true);
}

/// Built-in names come from the game resource table and are omitted from
/// the archive. Offline callers only need the same slots and sentinel values.
pub(super) fn reset_offline(store: &mut ScenarioStore, manager: ScenarioManagerId) {
    reset_lists(store, manager, None, false);
}

fn reset_lists(
    store: &mut ScenarioStore,
    manager: ScenarioManagerId,
    current: Option<ScenarioManagerId>,
    localized: bool,
) {
    use ScenarioElementKind::*;
    let Some(m) = store.manager_mut(manager) else {
        return;
    };
    m.speed_before_cinematic = None;
    super::manager::reset(&mut m.fields, &mut m.timed);
    store.delete_list(manager, Triggers);
    for (kind, name) in [
        (Conditions, EE_SCENARIO_STRING_ALWAYS_TRUE),
        (Effects, EE_SCENARIO_STRING_DO_NOTHING),
        (Objects, EE_SCENARIO_STRING_NONE),
        (Areas, EE_SCENARIO_STRING_OFF_MAP),
        (Areas, EE_SCENARIO_STRING_PREVIOUS_LOCATION),
    ] {
        if name != EE_SCENARIO_STRING_PREVIOUS_LOCATION {
            store.delete_list(manager, kind);
        }
        let id = store.new_element(kind);
        let text = if localized { resource_name(EE_SCENARIO_STRING_IDS[name] as u16) } else { Vec::new() };
        if kind == Objects {
            set_object_name(store, current, id, &text);
        } else {
            let e = store.element_mut(id).unwrap();
            e.name_mut().assign_bytes(&text);
            match kind {
                Conditions => e.as_condition_mut().unwrap().mFields.mType = CONDITION_ALWAYS_TRUE,
                Effects => e.as_effect_mut().unwrap().mFields.mType = EFFECT_NONE,
                Areas => {
                    let anchor = if name == EE_SCENARIO_STRING_OFF_MAP { -10000 } else { -1 };
                    let area = e.as_area_mut().unwrap();
                    area.mFields.set_anchor(anchor, anchor);
                    area.mTiles.items.clear();
                }
                _ => unreachable!("manager built-in"),
            }
        }
        store.manager_mut(manager).unwrap().lists.list_mut(kind).push(id);
    }
    store.manager_mut(manager).unwrap().lists.list_mut(Pending).clear();
}

/// `kSMEffectObject`, `kSMObjectActionCreate`.
const EFFECT_OBJECT: u32 = 1;
const OBJECT_ACTION_CREATE: u32 = 0;

/// Freeze the number of triggers at entry and each trigger's length when
/// reached. Each subsequent effect still comes from its live wrapper.
#[derive(Default)]
pub struct MediaCursor {
    triggers: Option<std::ops::Range<usize>>,
    trigger: Option<ScenarioElementId>,
    entries: std::ops::Range<usize>,
}

pub struct CreateMedia {
    owner: i32,
    class: i32,
}

impl CreateMedia {
    fn selected(self, players: &[i32]) -> Option<EeScenarioUnitClassMedia> {
        let &[player] = players else { return None };
        (self.class != 0).then_some(EeScenarioUnitClassMedia { mPlayer: player, mUnitClass: self.class })
    }

    /// Draws and SMCP observe the session outside the startup edit, even
    /// for classes that will subsequently be rejected by the catalog.
    pub(super) fn prepare(
        self,
        world: &crate::World,
        scene: super::world_views::ScenarioContext<'_>,
    ) -> Result<Option<EeScenarioUnitClassMedia>, Self> {
        if scene.capturing() || world.has_outputs() {
            return Err(self);
        }
        match scene.player_choice(self.owner.into(), world).fixed() {
            Ok(players) => Ok(self.selected(&players)),
            Err(_) => Err(self),
        }
    }

    #[cfg(not(test))]
    pub(super) fn choose(self, host: &mut impl Host, sim_world: &mut crate::World) -> Option<EeScenarioUnitClassMedia> {
        let (_, players) = choose_player_recorded(host, self.owner, false, true, sim_world);
        self.selected(&players)
    }
}

impl EeScenarioUnitClassMedia {
    /// Resolve both records after the player choice, which can reenter
    /// gameplay. A missing seat keeps the original zero-handle load.
    pub(super) fn bind(self, world: &crate::World, scene: super::world_views::ScenarioContext<'_>) -> Option<u64> {
        world.unit_classes().at(usize::try_from(self.mUnitClass).ok()?)?;
        Some(
            scene
                .roster_slot(self.mPlayer as u32 as usize, world)
                .and_then(|slot| slot.resolve(world))
                .unwrap_or_default(),
        )
    }
}

impl MediaCursor {
    /// Keep each completed load before advancing. A media callback may have
    /// changed an object, replaced an effect or retired the whole manager.
    pub fn resume(
        &mut self,
        store: &mut ScenarioStore,
        manager: ScenarioManagerId,
        loaded: Option<EeScenarioUnitClassMedia>,
    ) -> Option<CreateMedia> {
        use ScenarioElementKind::*;
        let m = store.manager_mut(manager)?;
        if let Some(loaded) = loaded {
            m.data.mUnitClassMedia.items.push(loaded);
        }
        let triggers = self.triggers.get_or_insert_with(|| 0..m.lists.list(Triggers).len());
        let lists = super::store::ScenarioLists::new(store, Some(manager));
        loop {
            if let Some(index) = self.entries.next() {
                let Some(trigger) = self.trigger.and_then(|id| store.element(id)).and_then(|e| e.as_trigger()) else {
                    continue;
                };
                let Some(&entry) = trigger.mEffects.items.get(index) else {
                    continue;
                };
                let effect = store.eff_entry(entry).map_or(0, |e| e.mEffectIndex as usize);
                let Some(e) = lists.element(Effects, effect).and_then(|e| e.as_effect()) else {
                    continue;
                };
                let e = &e.mFields;
                if e.mType != EFFECT_OBJECT || e.mObjectAction != OBJECT_ACTION_CREATE {
                    continue;
                }
                let Some(object) = lists.object(e.mObject as usize) else {
                    continue;
                };
                let fields = &object.mFields;
                if !fields.mIsSelectOnMap {
                    return Some(CreateMedia { owner: fields.mOwner as i32, class: fields.mClass as i32 });
                }
            } else {
                let index = triggers.next()?;
                self.trigger = lists.list(Triggers).get(index).copied();
                self.entries = 0..lists.trigger(index).map_or(0, |t| t.mEffects.items.len());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each fixture row is a generation-one slot.
    #[derive(Default)]
    struct Mock {
        lists: [Vec<usize>; 6],
        names: Vec<Vec<u8>>,
        ids: Vec<u32>,
        conditions: Vec<EeScenarioConditionFields>,
        effects: Vec<EeScenarioEffectFields>,
        objects: Vec<EeScenarioObjectFields>,
        effect_objects: Vec<Vec<u32>>,
        entries: Vec<[Vec<u32>; 2]>,
        destroyed: Vec<usize>,
        manager: EeScenarioManagerFields,
        timed: EeScenarioTimedQueue,
    }

    fn el(n: usize) -> Element {
        Some(ScenarioElementId::from_parts(n as u32, 1))
    }
    fn un(e: Element) -> usize {
        e.unwrap().slot_index()
    }

    impl Mock {
        fn add(&mut self, list: ScenarioElementKind, name: &str) -> usize {
            let n = self.names.len();
            self.names.push(name.as_bytes().to_vec());
            self.ids.push(n as u32 + 100);
            self.conditions.push(EeScenarioConditionFields::default());
            self.effects.push(EeScenarioEffectFields::default());
            self.objects.push(EeScenarioObjectFields::default());
            self.effect_objects.push(Vec::new());
            self.entries.push([Vec::new(), Vec::new()]);
            self.lists[list as usize].push(n);
            n
        }
        fn populate(&self, store: &mut super::super::store::ScenarioStore) -> crate::ids::ScenarioManagerId {
            let manager = store.new_manager();
            store.manager_mut(manager).unwrap().fields.mShowDebugIDs = self.manager.mShowDebugIDs;
            for kind in ScenarioElementKind::EDITABLE {
                for &source in &self.lists[kind as usize] {
                    let id = store.new_element(kind);
                    let element = store.element_mut(id).unwrap();
                    if let Some(condition) = element.as_condition_mut() {
                        condition.mFields = self.conditions[source];
                    }
                    if let Some(object) = element.as_object_mut() {
                        object.mFields = self.objects[source];
                    }
                    if let Some(effect) = element.as_effect_mut() {
                        effect.mFields = self.effects[source];
                    }
                    *element.id_mut() = self.ids[source];
                    element.name_mut().assign_bytes(&self.names[source]);
                    if kind == ScenarioElementKind::Triggers {
                        let mut entries = store.trigger_entries(id);
                        for (i, &effect) in self.entries[source][1].iter().enumerate() {
                            if i != 0 {
                                entries.set_operator(super::super::trigger_members::TriggerList::Effects, i - 1, 1);
                            }
                            entries.set_effect(i, 0, effect);
                        }
                    }
                    store.manager_mut(manager).unwrap().lists.list_mut(kind).push(id);
                }
            }
            manager
        }
        fn list_names(&self, list: ScenarioElementKind) -> Vec<String> {
            self.lists[list as usize].iter().map(|&n| String::from_utf8(self.names[n].clone()).unwrap()).collect()
        }
    }

    impl Lists for Mock {
        fn count(&mut self, list: ScenarioElementKind) -> usize {
            self.lists[list as usize].len()
        }
        fn at(&mut self, list: ScenarioElementKind, index: usize) -> Element {
            self.lists[list as usize].get(index).and_then(|&n| el(n))
        }
        fn set(&mut self, list: ScenarioElementKind, index: usize, element: Element) {
            self.lists[list as usize][index] = un(element);
        }
        fn insert(&mut self, list: ScenarioElementKind, index: usize, element: Element) {
            self.lists[list as usize].insert(index, un(element));
        }
        fn erase(&mut self, list: ScenarioElementKind, index: usize) {
            self.lists[list as usize].remove(index);
        }
        fn push(&mut self, list: ScenarioElementKind, element: Element) {
            self.lists[list as usize].push(un(element));
        }
        fn create(&mut self, list: ScenarioElementKind) -> Element {
            let n = self.add(list, "None");
            self.lists[list as usize].pop();
            self.ids[n] = 0;
            el(n)
        }
        fn copy(&mut self, list: ScenarioElementKind, from: usize, to: Element) {
            let f = self.lists[list as usize][from];
            let t = un(to);
            self.names[t] = self.names[f].clone();
            self.ids[t] = self.ids[f];
            self.conditions[t] = self.conditions[f];
            self.effects[t] = self.effects[f];
            self.objects[t] = self.objects[f];
            self.effect_objects[t] = self.effect_objects[f].clone();
        }
        fn destroy(&mut self, _list: ScenarioElementKind, element: Element) {
            self.destroyed.push(un(element));
        }
        fn name(&mut self, _list: ScenarioElementKind, element: Element) -> Vec<u8> {
            self.names[un(element)].clone()
        }
        fn set_name(&mut self, _list: ScenarioElementKind, element: Element, name: &[u8]) {
            self.names[un(element)] = name.to_vec();
        }
        fn id(&mut self, _list: ScenarioElementKind, element: Element) -> u32 {
            self.ids[un(element)]
        }
        fn set_id(&mut self, _list: ScenarioElementKind, element: Element, id: u32) {
            self.ids[un(element)] = id;
        }
        fn with_condition(&mut self, element: Element, f: &mut dyn FnMut(&mut EeScenarioConditionFields)) {
            f(&mut self.conditions[un(element)]);
        }
        fn with_effect(&mut self, element: Element, f: &mut dyn FnMut(&mut EeScenarioEffectFields)) {
            f(&mut self.effects[un(element)]);
        }
        fn with_object(&mut self, element: Element, f: &mut dyn FnMut(&mut EeScenarioObjectFields)) {
            f(&mut self.objects[un(element)]);
        }
        fn with_effect_objects(&mut self, element: Element, f: &mut dyn FnMut(&mut [u32])) {
            f(&mut self.effect_objects[un(element)]);
        }
        fn edit_references(&mut self, effects: bool, edit: &mut dyn FnMut(&mut u32)) {
            for t in 0..self.count(ScenarioElementKind::Triggers) {
                let e = un(self.at(ScenarioElementKind::Triggers, t));
                for id in &mut self.entries[e][effects as usize] {
                    edit(id);
                }
            }
        }
        fn resource(&mut self, which: usize) -> Vec<u8> {
            let names = ["Copy", "Exists", "Always True", "Do Nothing", "None", "Off Map", "Previous Location"];
            names[which].as_bytes().to_vec()
        }
        fn with_manager(&mut self, f: &mut dyn FnMut(&mut EeScenarioManagerFields)) {
            f(&mut self.manager);
        }
        fn with_timed(&mut self, f: &mut dyn FnMut(&mut EeScenarioTimedQueue)) {
            f(&mut self.timed);
        }
    }

    #[test]
    fn borrowed_edits_keep_trigger_references_and_generations_consistent() {
        let mut fixture = base();
        fixture.add(E, "Zulu");
        fixture.add(E, "Alpha");
        let trigger = fixture.add(T, "Watch");
        fixture.entries[trigger][1] = vec![1, 2];
        let mut store = ScenarioStore::default();
        let manager = fixture.populate(&mut store);
        let mut lists = LiveLists { store: &mut store, manager, current: Some(manager) };
        let original = lists.at(E, 1);
        sort(&mut lists, E);
        assert_eq!(index_of(&mut lists, E, original), 2);
        let view = super::super::store::ScenarioLists::new(lists.store, Some(manager));
        assert_eq!(view.trigger_effect(0, 0).unwrap().mEffectIndex, 2);
        assert_eq!(view.trigger_effect(0, 1).unwrap().mEffectIndex, 1);
        let copy = duplicate(&mut lists, E, 2).unwrap();
        assert_ne!(Some(copy), original);
        assert!(delete(&mut lists, E, 2));
        assert!(lists.store.element(original.unwrap()).is_none());
        assert_eq!(lists.at(E, 2), Some(copy));
        assert_eq!(index_of(&mut lists, E, original), -1);
        let view = super::super::store::ScenarioLists::new(lists.store, Some(manager));
        assert_eq!(view.trigger_effect(0, 0).unwrap().mEffectIndex, 0);
        assert_eq!(view.trigger_effect(0, 1).unwrap().mEffectIndex, 1);
    }

    #[test]
    fn manager_slots_match_the_editor_and_capture_order() {
        for (slot, view) in NameList::ALL.into_iter().enumerate() {
            assert_eq!(slot, view as usize);
        }
        use ScenarioElementKind::*;
        for (slot, kind) in [Triggers, Conditions, Effects, Objects, Areas, Pending].into_iter().enumerate() {
            assert_eq!(kind.code(), slot as u32);
            assert_eq!(ScenarioElementKind::from_slot(slot as u32), kind);
        }
        assert_eq!(ScenarioElementKind::from_slot(u32::MAX), Pending);
    }

    const T: ScenarioElementKind = ScenarioElementKind::Triggers;
    const C: ScenarioElementKind = ScenarioElementKind::Conditions;
    const E: ScenarioElementKind = ScenarioElementKind::Effects;
    const O: ScenarioElementKind = ScenarioElementKind::Objects;
    const A: ScenarioElementKind = ScenarioElementKind::Areas;

    /// A scenario's built-ins: two areas, Always True, Do Nothing, the None object.
    fn base() -> Mock {
        let mut m = Mock::default();
        m.add(A, "Off Map");
        m.add(A, "Entire Map");
        m.add(C, "Always True");
        m.add(E, "Do Nothing");
        m.add(O, "None");
        m
    }

    #[test]
    fn media_choice_suspends_for_draws_and_rechecks_the_roster_and_catalog_afterwards() {
        use crate::scenario::{trigger_members::OfflineTrigger, world_views::ScenarioContext};
        let mut world = crate::World::new();
        let slot = crate::ids::PlayerId::new(1).unwrap();
        world.set_player(slot, Box::new(crate::world::Player::new()));
        world.unit_classes_mut().insert(crate::ids::ClassId::new(3), crate::world::UnitClass::new());
        let manager = world.scenario_mut().new_manager();
        let scene = ScenarioContext {
            offline: Some(OfflineTrigger { manager, difficulty: 0, time_of_day: 0., cinematic: false }),
            ..Default::default()
        };
        let fixed = || CreateMedia { owner: 7, class: 3 };
        let selected = fixed().prepare(&world, scene).ok().flatten().unwrap();
        assert_eq!(selected.bind(&world, scene), Some(world.player_handle(slot)));
        assert!(CreateMedia { owner: 5, class: 0 }.prepare(&world, scene).is_err());
        crate::app::capture::tests::recorded_as("scenario-media-choice", |recording| {
            let captured = ScenarioContext { recording: Some(recording), ..scene };
            assert!(fixed().prepare(&world, captured).is_err());
        });

        let retired = world.take_player(slot).unwrap();
        assert_eq!(selected.bind(&world, scene), Some(0));
        world.set_player(slot, Box::new(crate::world::Player::new()));
        assert_ne!(world.player_handle(slot), retired.as_handle());
        assert_eq!(selected.bind(&world, scene), Some(world.player_handle(slot)));
        world.unit_classes_mut().clear();
        assert!(selected.bind(&world, scene).is_none());
    }

    #[test]
    fn prepare_loads_the_media_of_one_player_creates() {
        let mut m = base();
        // effects: 0 Do Nothing; 1 create of object 1 (player 3, class 30); 2 create of object 2 (on the map);
        // 3 create of object 3 (class 60, no such class)
        let o1 = m.add(O, "o1");
        m.objects[o1].mOwner = 9;
        m.objects[o1].mClass = 30;
        let o2 = m.add(O, "o2");
        m.objects[o2].mOwner = 9;
        m.objects[o2].mClass = 31;
        m.objects[o2].mIsSelectOnMap = true;
        let o3 = m.add(O, "o3");
        m.objects[o3].mOwner = 9;
        m.objects[o3].mClass = 60;
        for object in 1..4 {
            let e = m.add(E, "create");
            m.effects[e].mType = EFFECT_OBJECT;
            m.effects[e].mObjectAction = OBJECT_ACTION_CREATE;
            m.effects[e].mObject = object;
        }
        let t = m.add(T, "t");
        m.entries[t][1] = vec![0, 1, 2, 3, 1];
        let mut store = ScenarioStore::default();
        let manager = m.populate(&mut store);
        let mut world = crate::World::new();
        let slot = crate::ids::PlayerId::new(3).unwrap();
        world.set_player(slot, Box::new(crate::world::Player::new()));
        for id in [30, 32] {
            world.unit_classes_mut().insert(crate::ids::ClassId::new(id), crate::world::UnitClass::new());
        }
        let scene = super::super::world_views::ScenarioContext {
            offline: Some(super::super::trigger_members::OfflineTrigger {
                manager,
                difficulty: 0,
                time_of_day: 0.,
                cinematic: false,
            }),
            ..Default::default()
        };
        let mut cursor = MediaCursor::default();
        let mut loaded = None;
        let mut choices = 0;
        while let Some(candidate) = cursor.resume(&mut store, manager, loaded.take()) {
            choices += 1;
            loaded =
                candidate.prepare(&world, scene).ok().expect("fixed owner").filter(|m| m.bind(&world, scene).is_some());
            if choices == 1 {
                // The first load changes the last effect's source before it is visited.
                let object = store.manager(manager).unwrap().lists.list(O)[1];
                store.element_mut(object).unwrap().as_object_mut().unwrap().mFields.mClass = 32;
            }
        }
        let media = &store.manager(manager).unwrap().data.mUnitClassMedia.items;
        assert_eq!(choices, 3);
        assert_eq!(media.iter().map(|m| (m.mPlayer, m.mUnitClass)).collect::<Vec<_>>(), [(3, 30), (3, 32)]);
        store.remove_manager(manager);
        assert!(cursor.resume(&mut store, manager, None).is_none());
    }

    #[test]
    fn reset_leaves_the_built_ins() {
        let mut m = base();
        m.add(T, "t");
        m.add(C, "c");
        let mut store = ScenarioStore::new();
        let mid = m.populate(&mut store);
        let manager = store.manager_mut(mid).unwrap();
        manager.timed.add(1, 50, false);
        manager.fields.mTime = 36.;
        let old = manager.lists.list(T)[0];
        let pending = store.new_element(ScenarioElementKind::Pending);
        store.manager_mut(mid).unwrap().lists.list_mut(ScenarioElementKind::Pending).push(pending);
        reset(&mut store, mid, Some(mid));
        assert!(store.element(old).is_none());
        assert!(store.element(pending).is_some());
        let manager = store.manager(mid).unwrap();
        assert!(manager.timed.entries.is_empty());
        assert_eq!(manager.fields.mTime, 0.);
        let lists = &manager.lists;
        assert!(lists.list(T).is_empty());
        assert!(lists.list(ScenarioElementKind::Pending).is_empty());
        let names =
            |kind| lists.list(kind).iter().map(|&id| store.element(id).unwrap().name().bytes_vec()).collect::<Vec<_>>();
        assert_eq!(names(C), [b"Always True".to_vec()]);
        assert_eq!(names(E), [b"Do Nothing".to_vec()]);
        assert_eq!(names(O), [b"<NONE>".to_vec()]);
        assert_eq!(names(A), [b"Off Map".to_vec(), b"Previous Location".to_vec()]);
        let anchors = lists
            .list(A)
            .iter()
            .map(|&id| store.element(id).unwrap().as_area().unwrap().mFields.mAnchor)
            .map(|a| (a.mX, a.mY))
            .collect::<Vec<_>>();
        assert_eq!(anchors, [(-10000, -10000), (-1, -1)]);
        assert_eq!(
            store.element(lists.list(C)[0]).unwrap().as_condition().unwrap().mFields.mType,
            CONDITION_ALWAYS_TRUE
        );
    }

    #[test]
    fn new_names_ids_and_the_object_condition() {
        let mut m = base();
        m.manager.mNextAreaID = 4;
        new(&mut m, A);
        assert_eq!(m.list_names(A)[2], "<Area4>");
        let a = un(m.at(A, 2));
        assert_eq!(m.ids[a], 5);
        assert_eq!(m.manager.mNextAreaID, 5);
        new(&mut m, O);
        assert_eq!(m.manager.mNextObjectID, 1);
        assert_eq!(m.list_names(C), ["Always True", "<1:None Exists>"]);
        let c = m.at(C, 1);
        assert_eq!((m.conditions[un(c)].mType, m.conditions[un(c)].mObjectIndex), (1, 1));
        // a user condition goes before the object conditions; the triggers' entries follow
        let t = m.add(T, "<Trigger0>");
        m.entries[t][0] = vec![0, 1];
        new(&mut m, C);
        assert_eq!(m.list_names(C), ["Always True", "<Condition1>", "<1:None Exists>"]);
        assert_eq!(m.entries[t][0], vec![0, 2]);
    }

    #[test]
    fn the_first_object_gets_no_condition() {
        let mut m = Mock::default();
        new(&mut m, O);
        assert_eq!(m.count(C), 0);
        assert_eq!(m.manager.mNextObjectID, 1);
    }

    #[test]
    fn sort_keeps_the_built_ins_and_remaps() {
        let mut m = base();
        let e1 = m.add(E, "<b>");
        let e2 = m.add(E, "<a>");
        let t = m.add(T, "t");
        m.entries[t][1] = vec![0, 1, 2];
        m.effects[e1].mTrigger = 0;
        m.timed.add(1, 5, false);
        sort(&mut m, E);
        assert_eq!(m.list_names(E), ["Do Nothing", "<a>", "<b>"]);
        assert_eq!(m.entries[t][1], vec![0, 2, 1]);
        assert!(m.timed.entries.is_empty());
        let _ = e2;
        // areas: from 2; byte order ("<Area1>" before "<Area1_Copy>" before "<Area2>")
        m.add(A, "<Area2>");
        m.add(A, "<Area1_Copy>");
        m.add(A, "<Area1>");
        m.effects[e1].mTaskArea = 4;
        sort(&mut m, A);
        assert_eq!(m.list_names(A)[2..], ["<Area1>", "<Area1_Copy>", "<Area2>"]);
        assert_eq!(m.effects[e1].mTaskArea, 2);
    }

    #[test]
    fn sort_objects_sorts_their_conditions_too() {
        let mut m = base();
        new(&mut m, O);
        new(&mut m, O);
        let (o1, o2) = (un(m.at(O, 1)), un(m.at(O, 2)));
        m.names[o1] = b"z".to_vec();
        m.names[o2] = b"a".to_vec();
        let (c1, c2) = (un(m.at(C, 1)), un(m.at(C, 2)));
        m.names[c1] = b"z Exists".to_vec();
        m.names[c2] = b"a Exists".to_vec();
        sort(&mut m, O);
        assert_eq!(m.list_names(O), ["None", "a", "z"]);
        assert_eq!(m.list_names(C), ["Always True", "a Exists", "z Exists"]);
        assert_eq!(m.conditions[c2].mObjectIndex, 1);
        assert_eq!(m.conditions[c1].mObjectIndex, 2);
    }

    #[test]
    fn moves_respect_the_built_ins_and_carry_the_object_condition() {
        let mut m = base();
        m.add(A, "a");
        m.add(A, "b");
        move_entry(&mut m, A, 2, true);
        move_entry(&mut m, A, 1, false);
        move_entry(&mut m, A, 3, false);
        assert_eq!(m.list_names(A)[2..], ["a", "b"]);
        move_entry(&mut m, A, 2, false);
        assert_eq!(m.list_names(A)[2..], ["b", "a"]);
        new(&mut m, O);
        new(&mut m, O);
        let c1 = un(m.at(C, 1));
        move_entry(&mut m, O, 1, false);
        assert_eq!(m.conditions[c1].mObjectIndex, 2);
        assert_eq!(un(m.at(C, 2)), c1);
        move_entry(&mut m, O, 2, true);
        assert_eq!(m.conditions[c1].mObjectIndex, 1);
        assert_eq!(un(m.at(C, 1)), c1);
        // a condition never moves down onto an object condition
        new(&mut m, C);
        let before = m.list_names(C);
        move_entry(&mut m, C, 1, false);
        assert_eq!(m.list_names(C), before);
        move_entry(&mut m, O, 9, false);
    }

    #[test]
    fn delete_renumbers_and_drops_the_object_condition() {
        let mut m = base();
        new(&mut m, O);
        new(&mut m, O);
        let e = m.add(E, "e");
        m.effects[e].mObject = 2;
        m.effect_objects[e] = vec![1, 2];
        m.timed.add(1, 5, false);
        assert!(!delete(&mut m, O, 0));
        assert!(delete(&mut m, O, 1));
        assert_eq!(m.count(O), 2);
        assert_eq!(m.count(C), 2);
        assert_eq!(m.effects[e].mObject, 1);
        assert_eq!(m.effect_objects[e], vec![0, 1]);
        assert_eq!(m.destroyed.len(), 2);
        assert!(delete(&mut m, E, 1));
        assert!(m.timed.entries.is_empty());
        assert!(!delete(&mut m, A, 1));
        assert!(!delete(&mut m, A, 7));
    }

    #[test]
    fn duplicate_names() {
        let mut m = base();
        m.add(A, "<Area3>");
        duplicate(&mut m, A, 2);
        assert_eq!(m.list_names(A)[3], "<Area3_Copy>");
        m.add(T, "<xy");
        duplicate(&mut m, T, 0);
        assert_eq!(m.list_names(T)[1], "<xy_Copy>");
        m.add(T, "<x");
        duplicate(&mut m, T, 2);
        assert_eq!(m.list_names(T)[3], "<<x_Copy>");
        // objects: unbracketed names get no brackets; an unclosed one keeps its opening bracket
        duplicate(&mut m, O, 0);
        assert_eq!(m.list_names(O)[1], "None_Copy");
        assert_eq!(m.list_names(C)[1], "None_Copy Exists");
        let o = m.add(O, "<ab");
        duplicate(&mut m, O, 2);
        assert_eq!(m.list_names(O)[3], "<<ab_Copy>");
        let _ = o;
        // two characters are not stripped; multi-byte names count characters
        m.add(E, "<>");
        duplicate(&mut m, E, 1);
        assert_eq!(m.list_names(E)[2], "<<>_Copy>");
        m.add(E, "<é>");
        duplicate(&mut m, E, 3);
        assert_eq!(m.list_names(E)[4], "<é_Copy>");
    }

    #[test]
    fn names_with_debug_ids_and_the_object_conditions_renamed() {
        let mut m = base();
        new(&mut m, O);
        new(&mut m, C);
        let mut store = super::super::store::ScenarioStore::new();
        let mid = m.populate(&mut store);
        let result = names_in(&mut store, mid, NameList::UserConditions);
        assert_eq!(result, vec![b"<Condition1>".to_vec()]);
        store.manager_mut(mid).unwrap().fields.mShowDebugIDs = true;
        let result = names_in(&mut store, mid, NameList::Conditions);
        let out: Vec<String> = result.iter().map(|s| String::from_utf8(s.clone()).unwrap()).collect();
        assert_eq!(out, ["[102]Always True", "[2]<Condition1>", "[1]<None Exists>"]);
        let condition = store.manager(mid).unwrap().lists.list(C)[2];
        assert_eq!(store.element(condition).unwrap().name().bytes(), b"<None Exists>");
        let result = names_in(&mut store, mid, NameList::UserAreas);
        store.remove_manager(mid);
        assert!(result.is_empty());
    }

    #[test]
    fn name_queries_own_their_bytes_and_stop_at_the_first_nul() {
        let mut m = base();
        m.add(T, "First\0hidden");
        let mut store = super::super::store::ScenarioStore::new();
        let mid = m.populate(&mut store);
        let first = names_in(&mut store, mid, NameList::Triggers);
        let trigger = store.manager(mid).unwrap().lists.list(T)[0];
        store.element_mut(trigger).unwrap().name_mut().assign_bytes(b"Second");
        assert_eq!(names_in(&mut store, mid, NameList::Triggers), [b"Second".to_vec()]);
        store.remove_manager(mid);
        assert!(names_in(&mut store, mid, NameList::Triggers).is_empty());
        assert_eq!(first, [b"First".to_vec()]);
    }

    #[test]
    fn parents_never_loop_and_conditions_follow_a_rename() {
        let mut m = base();
        new(&mut m, O);
        new(&mut m, O);
        new(&mut m, O);
        let mut store = ScenarioStore::new();
        let mid = m.populate(&mut store);
        let objects = store.manager(mid).unwrap().lists.list(O);
        let (a, b, c) = (objects[1], objects[2], objects[3]);
        for (id, parent, expected) in [(a, 2, 2), (b, 3, 3), (c, 1, 0), (c, 0, 0), (a, 3, 3), (a, 1, 0), (a, 77, 77)] {
            set_parent(&mut store, Some(mid), id, parent);
            assert_eq!(store.element(id).unwrap().as_object().unwrap().mFields.mParent, expected);
        }
        set_object_name(&mut store, Some(mid), b, b"bee");
        let list = store.manager(mid).unwrap().lists.list(C);
        assert_eq!(store.element(list[2]).unwrap().name().bytes(), b"bee Exists");
        assert_eq!(store.element(list[1]).unwrap().name().bytes(), b"<1:None Exists>");
    }

    #[test]
    fn find_and_index_of() {
        let mut m = base();
        let o = m.add(O, "x");
        m.ids[o] = 7;
        assert_eq!(find(&mut m, O, 7), el(o));
        assert!(find(&mut m, O, 8).is_none());
        assert_eq!(index_of(&mut m, O, el(o)), 1);
        assert_eq!(index_of(&mut m, O, el(99)), -1);
    }

    #[test]
    fn remap_id_defaults_to_zero() {
        let map = [(1, 3), (2, 1), (3, 2)];
        let mut id: u32 = 2;
        remap_id(&mut id, &map);
        assert_eq!(id, 1);
        id = 9;
        remap_id(&mut id, &map);
        assert_eq!(id, 0);
    }
}
