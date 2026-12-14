//! Scenario streams carry a file, a typed record target, and the save version.
//! Nested records borrow their fields only for the duration of each read or write.

// `c_ulong` and `c_long` are 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use super::lists::{
    EE_SCENARIO_LIST_AREAS, EE_SCENARIO_LIST_CONDITIONS, EE_SCENARIO_LIST_EFFECTS, EE_SCENARIO_LIST_OBJECTS,
    EE_SCENARIO_LIST_PENDING, EE_SCENARIO_LIST_TRIGGERS,
};
use super::{save, store};
use crate::ids::{ScenarioElementId, ScenarioManagerId};
use crate::world::unit_arrays::VecMember;
use ee_base::fs::{CppFile, FsFile};

/// Typed scenario element list identifier for [`Stream`] load/save operations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScenarioElementKind {
    Triggers,
    Conditions,
    Effects,
    Objects,
    Areas,
    Pending,
}

impl ScenarioElementKind {
    pub const fn code(self) -> u32 {
        match self {
            Self::Triggers => EE_SCENARIO_LIST_TRIGGERS,
            Self::Conditions => EE_SCENARIO_LIST_CONDITIONS,
            Self::Effects => EE_SCENARIO_LIST_EFFECTS,
            Self::Objects => EE_SCENARIO_LIST_OBJECTS,
            Self::Areas => EE_SCENARIO_LIST_AREAS,
            Self::Pending => EE_SCENARIO_LIST_PENDING,
        }
    }
}

/// The trigger's condition entries (`EESMTConditionWrapper`) and effect entries (`EESMTEffectWrapper`).
pub const EE_SCENARIO_ENTRIES_CONDITIONS: u32 = 0;
pub const EE_SCENARIO_ENTRIES_EFFECTS: u32 = 1;

/// One trigger entry: the NOT flag (0/1) or the delay, the operator, the condition or effect index.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScenarioEntry {
    pub first: u32,
    pub op: i32,
    pub value: u32,
}

/// A save's file and the object's strings and lists.
pub trait Stream {
    fn read_ulong(&mut self, value: &mut u32) -> i32;
    fn read_long(&mut self, value: &mut i32) -> i32;
    fn read_float(&mut self, value: &mut f32) -> i32;
    fn read_bool(&mut self, value: &mut bool) -> i32;
    fn write_ulong(&mut self, value: u32) -> i32;
    fn write_long(&mut self, value: i32) -> i32;
    fn write_float(&mut self, value: f32) -> i32;
    fn write_bool(&mut self, value: bool) -> i32;
    fn load_string(&mut self, slot: u32) -> i32;
    fn save_string(&mut self, slot: u32) -> i32;
    fn list_clear(&mut self, slot: u32);
    fn list_push(&mut self, slot: u32, value: u32);
    fn list_count(&mut self, slot: u32) -> u32;
    fn list_at(&mut self, slot: u32, index: u32) -> u32;
    fn entry_count(&mut self, _slot: u32) -> u32 {
        0
    }
    fn entry_at(&mut self, _slot: u32, _index: u32) -> EeScenarioEntry {
        EeScenarioEntry::default()
    }
    fn entry_set(&mut self, _slot: u32, _index: u32, _entry: EeScenarioEntry) {}
    fn element_load(&mut self, _kind: ScenarioElementKind) -> i32 {
        0
    }
    fn element_save(&mut self, _kind: ScenarioElementKind, _index: u32) -> i32 {
        0
    }
    fn element_count(&mut self, _kind: ScenarioElementKind) -> u32 {
        0
    }
    fn media(&mut self, _save: bool) -> i32 {
        0
    }
    fn messages(&mut self, _save: bool) -> i32 {
        0
    }
}

enum StreamTarget<'a> {
    Element(crate::ids::ScenarioElementId),
    ManagerStrings(crate::ids::ScenarioManagerId),
    ManagerMedia(crate::ids::ScenarioManagerId),
    ManagerMessage(crate::ids::ScenarioManagerId, usize),
    Media(&'a mut crate::scenario::elements::EESMMediaStrings),
}

pub(super) struct EeScenarioStream<'a> {
    file: CppFile,
    target: StreamTarget<'a>,
    major: u32,
    minor: u32,
}

fn with_target_stream<R>(
    file: CppFile,
    target: StreamTarget<'_>,
    major: u32,
    minor: u32,
    f: impl FnOnce(&mut EeScenarioStream<'_>) -> R,
) -> R {
    f(&mut EeScenarioStream { file, target, major, minor })
}

impl EeScenarioStream<'_> {
    pub(super) fn for_manager(file: CppFile, mid: ScenarioManagerId, major: u32, minor: u32) -> Self {
        Self { file, target: StreamTarget::ManagerStrings(mid), major, minor }
    }
    fn manager_id(&self) -> ScenarioManagerId {
        let StreamTarget::ManagerStrings(id) = self.target else { panic!("expected manager stream") };
        id
    }
    fn element_id(&self) -> ScenarioElementId {
        let StreamTarget::Element(id) = self.target else { panic!("expected element stream") };
        id
    }
    fn id_list<R: Default>(&mut self, f: impl FnOnce(&mut super::elements::EeScenarioObjectUnits) -> R) -> R {
        store::with_element_mut(self.element_id(), |e| e.id_list_mut().map(f)).flatten().unwrap_or_default()
    }
    fn string(&mut self, slot: u32, save: bool) -> i32 {
        use crate::wide_text::WideText;
        let mut file = self.file;
        let io_str = |s: &mut WideText, file: &mut CppFile| if save { s.save(file) } else { s.load(file) };
        match &mut self.target {
            StreamTarget::Element(id) => {
                store::with_element_mut(*id, |elem| elem.string_mut(slot).map_or(0, |s| io_str(s, &mut file)))
                    .unwrap_or(0)
            }
            StreamTarget::ManagerStrings(mid) => store::with_manager_mut(*mid, |mgr| {
                let s = if slot == 0 { &mut mgr.data.mExportFileName } else { &mut mgr.data.mLastChatText };
                io_str(s, &mut file)
            })
            .unwrap_or(0),
            StreamTarget::ManagerMedia(mid) => store::with_manager_mut(*mid, |mgr| {
                // The save stream has seven fields. Trigger text sections use a different order.
                io_str(mgr.media_strings.string(slot as usize), &mut file)
            })
            .unwrap_or(0),
            StreamTarget::ManagerMessage(mid, msg_idx) => {
                let msg_idx = *msg_idx;
                store::with_manager_mut(*mid, |mgr| {
                    let msg = &mut mgr.messages.as_mut_slice()[msg_idx];
                    let s = if slot == 0 { &mut msg.mText } else { &mut msg.mSound };
                    io_str(s, &mut file)
                })
                .unwrap_or(0)
            }
            StreamTarget::Media(media) => io_str(media.string(slot as usize), &mut file),
        }
    }
}

/// Save or load just one element, committing partial fields even if the file ended early.
pub(super) fn record_io(
    kind: ScenarioElementKind,
    id: ScenarioElementId,
    file: CppFile,
    major: u32,
    minor: u32,
    save: bool,
) -> i32 {
    with_target_stream(file, StreamTarget::Element(id), major, minor, |stream| match kind {
        ScenarioElementKind::Conditions => {
            let mut fields = store::with_condition(id, |r| r.mFields).expect("live condition");
            let result =
                if save { save::condition_save(stream, &fields) } else { save::condition_load(stream, &mut fields) };
            if !save {
                store::with_condition_mut(id, |r| r.mFields = fields);
            }
            result
        }
        ScenarioElementKind::Effects | ScenarioElementKind::Pending => {
            let mut fields = store::with_effect(id, |r| r.mFields).expect("live effect");
            let result = if save {
                save::effect_save(stream, &fields, major, minor)
            } else {
                save::effect_load(stream, &mut fields, major, minor)
            };
            if !save {
                store::with_effect_mut(id, |r| r.mFields = fields);
            }
            result
        }
        ScenarioElementKind::Objects => {
            let mut fields = store::with_object(id, |r| r.mFields).expect("live object");
            let result = if save {
                save::object_save(stream, &fields, minor)
            } else {
                save::object_load(stream, &mut fields, major, minor)
            };
            if !save {
                store::with_object_mut(id, |r| r.mFields = fields);
            }
            result
        }
        ScenarioElementKind::Triggers => {
            let mut fields = store::with_trigger(id, |r| r.mFields).expect("live trigger");
            let result =
                if save { save::trigger_save(stream, &fields) } else { save::trigger_load(stream, &mut fields) };
            if !save {
                store::with_trigger_mut(id, |r| r.mFields = fields);
            }
            result
        }
        ScenarioElementKind::Areas => {
            let mut fields = store::with_area(id, |r| r.mFields.save_record()).expect("live area");
            let result = if save { save::area_save(stream, &fields) } else { save::area_load(stream, &mut fields) };
            store::with_area_mut(id, |r| r.mFields.store_save_record(&fields));
            result
        }
    })
}

pub(super) fn media_io(media: &mut super::elements::EESMMediaStrings, file: CppFile, save: bool) -> i32 {
    with_target_stream(file, StreamTarget::Media(media), 0, 0, |stream| save::strings(stream, 7, save))
}

/// `EESMDialogMessage::Load` / `Save` for a manager's message at `index`.
fn manager_message_io(
    mid: crate::ids::ScenarioManagerId,
    index: usize,
    file: CppFile,
    (major, minor): (u32, u32),
    save: bool,
) -> i32 {
    let mut n = store::with_manager(mid, |mgr| {
        let message = &mgr.messages.as_slice()[index];
        save::MessageNumbers {
            scroll_speed: message.mFields.mScrollSpeed,
            unit_type: message.mFields.mUnitType,
            duration: message.mFields.mDuration,
            unit_id: message.mFields.mUnitID,
            cinematic: message.mFields.mIsCinematic,
        }
    })
    .expect("live manager");
    let r = with_target_stream(file, StreamTarget::ManagerMessage(mid, index), major, minor, |t| {
        save::message_io(t, &mut n, major, minor, save)
    });
    if !save {
        store::with_manager_mut(mid, |mgr| {
            let message = &mut mgr.messages.as_mut_slice()[index];
            message.mFields.mScrollSpeed = n.scroll_speed;
            message.mFields.mUnitType = n.unit_type;
            message.mFields.mDuration = n.duration;
            message.mFields.mUnitID = n.unit_id;
            message.mFields.mIsCinematic = n.cinematic;
        });
    }
    r
}

impl Stream for EeScenarioStream<'_> {
    fn read_ulong(&mut self, value: &mut u32) -> i32 {
        self.file.read_u32(value)
    }
    fn read_long(&mut self, value: &mut i32) -> i32 {
        self.file.read_i32(value)
    }
    fn read_float(&mut self, value: &mut f32) -> i32 {
        self.file.read_f32(value)
    }
    fn read_bool(&mut self, value: &mut bool) -> i32 {
        self.file.read_bool(value)
    }
    fn write_ulong(&mut self, value: u32) -> i32 {
        self.file.write_i32(value as i32)
    }
    fn write_long(&mut self, value: i32) -> i32 {
        self.file.write_i32(value)
    }
    fn write_float(&mut self, value: f32) -> i32 {
        self.file.write_f32(value)
    }
    fn write_bool(&mut self, value: bool) -> i32 {
        self.file.write_bool(value)
    }
    fn load_string(&mut self, slot: u32) -> i32 {
        self.string(slot, false)
    }
    fn save_string(&mut self, slot: u32) -> i32 {
        self.string(slot, true)
    }
    fn list_clear(&mut self, _slot: u32) {
        self.id_list(|v| v.clear());
    }
    fn list_push(&mut self, _slot: u32, value: u32) {
        self.id_list(|v| v.push(value));
    }
    fn list_count(&mut self, _slot: u32) -> u32 {
        self.id_list(|v| v.len() as u32)
    }
    fn list_at(&mut self, _slot: u32, index: u32) -> u32 {
        self.id_list(|v| v.as_slice()[index as usize])
    }
    fn entry_count(&mut self, slot: u32) -> u32 {
        let t = self.element_id();
        super::store::with(|s| s.entry_count(t, super::trigger_members::TriggerList::from_slot(slot))) as u32
    }
    fn entry_at(&mut self, slot: u32, index: u32) -> EeScenarioEntry {
        let t = self.element_id();
        super::store::with(|s| s.trigger_entry(t, super::trigger_members::TriggerList::from_slot(slot), index as usize))
    }
    fn entry_set(&mut self, slot: u32, index: u32, entry: EeScenarioEntry) {
        let t = self.element_id();
        super::store::with_mut(|s| {
            s.put_trigger_entry(t, super::trigger_members::TriggerList::from_slot(slot), index as usize, entry)
        });
    }
    fn element_load(&mut self, kind: ScenarioElementKind) -> i32 {
        use super::ids::EE_SCENARIO_SM_CONDITION_OBJECT;
        let id = store::new_element(kind.code()).expect("valid scenario list");
        let result = record_io(kind, id, self.file, self.major, self.minor, false);
        // The original drops conditions on object zero, and restores pending
        // effects only for saved games. Failed reads still free the new record.
        let keep = result == 0
            && match kind {
                ScenarioElementKind::Conditions => !store::with_condition(id, |c| {
                    c.mFields.mType == EE_SCENARIO_SM_CONDITION_OBJECT as u32 && c.mFields.mObjectIndex == 0
                })
                .unwrap_or(false),
                ScenarioElementKind::Pending => !store::with(store::ScenarioStore::loading_scenario),
                _ => true,
            };
        if keep {
            store::with_manager_mut(self.manager_id(), |mgr| mgr.lists.list_mut(kind.code()).push(id));
        } else {
            store::remove_element(id);
        }
        result
    }
    fn element_save(&mut self, kind: ScenarioElementKind, index: u32) -> i32 {
        let id = store::with_manager(self.manager_id(), |mgr| mgr.lists.list(kind.code())[index as usize])
            .expect("live manager");
        record_io(kind, id, self.file, self.major, self.minor, true)
    }
    fn element_count(&mut self, kind: ScenarioElementKind) -> u32 {
        store::with_manager(self.manager_id(), |mgr| mgr.lists.list(kind.code()).len() as u32).unwrap_or(0)
    }
    fn media(&mut self, save: bool) -> i32 {
        with_target_stream(self.file, StreamTarget::ManagerMedia(self.manager_id()), 0, 0, |stream| {
            save::strings(stream, 7, save)
        })
    }
    fn messages(&mut self, save: bool) -> i32 {
        let mid = self.manager_id();
        let mut count = 0;
        let mut result = if save {
            count = store::with_manager(mid, |mgr| mgr.messages.len() as u32).unwrap_or(0);
            self.write_ulong(count)
        } else {
            let r = self.read_ulong(&mut count);
            store::with_manager_mut(mid, |mgr| mgr.messages.resize(count as usize));
            r
        };
        for index in 0..count {
            if result != 0 {
                break;
            }
            result = manager_message_io(mid, index as usize, self.file, (self.major, self.minor), save);
        }
        result
    }
}

/// A run of reads or writes that stops at the first error, as the originals' `if (theResult == kErrorOK)` chains:
/// each step runs only while the result so far is 0, and the result is the first error.
pub struct Seq<'a, S: Stream> {
    pub s: &'a mut S,
    pub r: i32,
}

impl<'a, S: Stream> Seq<'a, S> {
    pub fn new(s: &'a mut S) -> Self {
        Seq { s, r: 0 }
    }
    pub fn ok(&self) -> bool {
        self.r == 0
    }
    pub fn ulong(&mut self, v: &mut u32) {
        if self.r == 0 {
            self.r = self.s.read_ulong(v);
        }
    }
    pub fn long(&mut self, v: &mut i32) {
        if self.r == 0 {
            self.r = self.s.read_long(v);
        }
    }
    pub fn float(&mut self, v: &mut f32) {
        if self.r == 0 {
            self.r = self.s.read_float(v);
        }
    }
    pub fn bool(&mut self, v: &mut bool) {
        if self.r == 0 {
            self.r = self.s.read_bool(v);
        }
    }
    pub fn string(&mut self, slot: u32) {
        if self.r == 0 {
            self.r = self.s.load_string(slot);
        }
    }
    pub fn put_ulong(&mut self, v: u32) {
        if self.r == 0 {
            self.r = self.s.write_ulong(v);
        }
    }
    pub fn put_long(&mut self, v: i32) {
        if self.r == 0 {
            self.r = self.s.write_long(v);
        }
    }
    pub fn put_float(&mut self, v: f32) {
        if self.r == 0 {
            self.r = self.s.write_float(v);
        }
    }
    pub fn put_bool(&mut self, v: bool) {
        if self.r == 0 {
            self.r = self.s.write_bool(v);
        }
    }
    pub fn put_string(&mut self, slot: u32) {
        if self.r == 0 {
            self.r = self.s.save_string(slot);
        }
    }
    /// A list read as the effect's (the original's): its count into a local, the list cleared, then each element
    /// pushed until a read fails.
    pub fn list_replace(&mut self, slot: u32) {
        if self.r != 0 {
            return;
        }
        let mut count: u32 = 0;
        self.r = self.s.read_ulong(&mut count);
        if self.r != 0 {
            return;
        }
        self.s.list_clear(slot);
        let mut i: u32 = 0;
        while i < count {
            let mut value: u32 = 0;
            self.r = self.s.read_ulong(&mut value);
            if self.r != 0 {
                break;
            }
            self.s.list_push(slot, value);
            i += 1;
        }
    }
    /// A list written as the effect's and the object's: its count, then each element until a write fails.
    pub fn put_list(&mut self, slot: u32) {
        if self.r != 0 {
            return;
        }
        let count = self.s.list_count(slot);
        self.r = self.s.write_ulong(count);
        if self.r != 0 {
            return;
        }
        let mut i: u32 = 0;
        while i < count {
            let value = self.s.list_at(slot, i);
            self.r = self.s.write_ulong(value);
            if self.r != 0 {
                break;
            }
            i += 1;
        }
    }
}

/// TEST ONLY: a stream over bytes, the file's fixed widths (4-byte `long`s, 1-byte `bool`s, a string as its 4-byte
/// size with the NUL and its bytes), the strings and lists as slots; a read past the end fails (9) and leaves the
/// value.
#[cfg(test)]
#[derive(Default)]
pub struct Bytes {
    pub data: Vec<u8>,
    pub at: usize,
    pub strings: Vec<Vec<u8>>,
    pub lists: Vec<Vec<u32>>,
    pub entries: [Vec<EeScenarioEntry>; 2],
    /// The manager's element lists: each element is one 4-byte value in the file.
    pub elements: [Vec<u32>; 6],
    /// The media strings' and the messages' stand-ins: one 4-byte value each.
    pub media: u32,
    pub messages: u32,
    /// The number of element loads after which an element load fails (9); `None` never.
    pub fail_element_after: Option<usize>,
}

#[cfg(test)]
impl Bytes {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        if self.at + n > self.data.len() {
            return None;
        }
        self.at += n;
        Some(&self.data[self.at - n..self.at])
    }
    fn u32(&mut self) -> Option<u32> {
        self.take(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
}

#[cfg(test)]
impl Stream for Bytes {
    fn read_ulong(&mut self, value: &mut u32) -> i32 {
        match self.u32() {
            Some(v) => {
                *value = v as u32;
                0
            }
            None => 9,
        }
    }
    fn read_long(&mut self, value: &mut i32) -> i32 {
        match self.u32() {
            Some(v) => {
                *value = v as i32 as i32;
                0
            }
            None => 9,
        }
    }
    fn read_float(&mut self, value: &mut f32) -> i32 {
        match self.u32() {
            Some(v) => {
                *value = f32::from_bits(v);
                0
            }
            None => 9,
        }
    }
    fn read_bool(&mut self, value: &mut bool) -> i32 {
        match self.take(1) {
            Some(b) => {
                *value = b[0] != 0;
                0
            }
            None => 9,
        }
    }
    fn write_ulong(&mut self, value: u32) -> i32 {
        self.data.extend_from_slice(&(value as u32).to_le_bytes());
        0
    }
    fn write_long(&mut self, value: i32) -> i32 {
        self.data.extend_from_slice(&(value as i32).to_le_bytes());
        0
    }
    fn write_float(&mut self, value: f32) -> i32 {
        self.data.extend_from_slice(&value.to_bits().to_le_bytes());
        0
    }
    fn write_bool(&mut self, value: bool) -> i32 {
        self.data.push(value as u8);
        0
    }
    fn load_string(&mut self, slot: u32) -> i32 {
        let Some(size) = self.u32() else { return 9 };
        let Some(b) = self.take(size as usize) else { return 9 };
        let text = b.iter().take_while(|&&c| c != 0).copied().collect();
        self.slot(slot);
        self.strings[slot as usize] = text;
        0
    }
    fn save_string(&mut self, slot: u32) -> i32 {
        self.slot(slot);
        let text = self.strings[slot as usize].clone();
        self.data.extend_from_slice(&(text.len() as u32 + 1).to_le_bytes());
        self.data.extend_from_slice(&text);
        self.data.push(0);
        0
    }
    fn list_clear(&mut self, slot: u32) {
        self.list(slot).clear();
    }
    fn list_push(&mut self, slot: u32, value: u32) {
        self.list(slot).push(value);
    }
    fn list_count(&mut self, slot: u32) -> u32 {
        self.list(slot).len() as u32
    }
    fn list_at(&mut self, slot: u32, index: u32) -> u32 {
        self.list(slot)[index as usize]
    }
    fn entry_count(&mut self, slot: u32) -> u32 {
        self.entries[slot as usize].len() as u32
    }
    fn entry_at(&mut self, slot: u32, index: u32) -> EeScenarioEntry {
        self.entries[slot as usize][index as usize]
    }
    fn entry_set(&mut self, slot: u32, index: u32, entry: EeScenarioEntry) {
        let list = &mut self.entries[slot as usize];
        let i = index as usize;
        list[i].first = entry.first;
        list[i].value = entry.value;
        if i == list.len() - 1 && entry.op != 0 {
            list.push(EeScenarioEntry::default());
        }
        list[i].op = entry.op;
    }
    fn element_load(&mut self, kind: ScenarioElementKind) -> i32 {
        if let Some(n) = self.fail_element_after.as_mut() {
            if *n == 0 {
                return 9;
            }
            *n -= 1;
        }
        let Some(v) = self.u32() else { return 9 };
        self.elements[kind.code() as usize].push(v);
        0
    }
    fn element_save(&mut self, kind: ScenarioElementKind, index: u32) -> i32 {
        let v = self.elements[kind.code() as usize][index as usize];
        self.data.extend_from_slice(&v.to_le_bytes());
        0
    }
    fn element_count(&mut self, kind: ScenarioElementKind) -> u32 {
        self.elements[kind.code() as usize].len() as u32
    }
    fn media(&mut self, save: bool) -> i32 {
        if save {
            self.data.extend_from_slice(&self.media.to_le_bytes());
            0
        } else {
            match self.u32() {
                Some(v) => {
                    self.media = v;
                    0
                }
                None => 9,
            }
        }
    }
    fn messages(&mut self, save: bool) -> i32 {
        if save {
            self.data.extend_from_slice(&self.messages.to_le_bytes());
            0
        } else {
            match self.u32() {
                Some(v) => {
                    self.messages = v;
                    0
                }
                None => 9,
            }
        }
    }
}

#[cfg(test)]
impl Bytes {
    fn slot(&mut self, slot: u32) {
        while self.strings.len() <= slot as usize {
            self.strings.push(Vec::new());
        }
    }
    fn list(&mut self, slot: u32) -> &mut Vec<u32> {
        while self.lists.len() <= slot as usize {
            self.lists.push(Vec::new());
        }
        &mut self.lists[slot as usize]
    }
    /// A reader over `data`.
    pub fn over(data: Vec<u8>) -> Self {
        Bytes { data, ..Default::default() }
    }
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)] // the tests set a few fields of a sample
mod tests {
    use super::*;

    #[test]
    fn file_scalars_keep_the_saved_bytes_and_bypass_record_dispatch() {
        use ee_base::fs::{spec::EeFsMemFileObj, EeFsMemFile};
        let mut memory = EeFsMemFileObj::new(EeFsMemFile::new(1000, true, 1));
        let file = CppFile(std::ptr::from_mut(&mut memory).cast());
        let mid = store::new_manager();
        let mut stream = EeScenarioStream::for_manager(file, mid, 1, 0);
        assert_eq!(stream.write_ulong(0x81234567), 0);
        assert_eq!(stream.write_long(-2), 0);
        assert_eq!(stream.write_float(1.25), 0);
        assert_eq!(stream.write_bool(true), 0);
        assert_eq!(stream.write_bool(false), 0);
        assert_eq!(
            memory.state().contents(),
            &[0x67, 0x45, 0x23, 0x81, 0xfe, 0xff, 0xff, 0xff, 0, 0, 0xa0, 0x3f, 1, 0]
        );
        assert_eq!(stream.file.set_position(0, 0, false), 0);
        let (mut u, mut i, mut f, mut flag) = (0, 0, 0., false);
        assert_eq!(stream.read_ulong(&mut u), 0);
        assert_eq!(stream.read_long(&mut i), 0);
        assert_eq!(stream.read_float(&mut f), 0);
        assert_eq!((u, i, f), (0x81234567, -2, 1.25));
        assert_eq!(stream.read_bool(&mut flag), 0);
        assert!(flag);
        assert_eq!(stream.read_bool(&mut flag), 0);
        assert!(!flag);
        assert_ne!(stream.read_long(&mut i), 0);
        store::remove_manager(mid);
    }

    fn scenario_file(test: impl FnOnce(&mut EeScenarioStream<'_>, ScenarioManagerId)) {
        use ee_base::fs::{spec::EeFsMemFileObj, EeFsMemFile};
        let mut memory = EeFsMemFileObj::new(EeFsMemFile::new(1024, true, 1));
        let file = CppFile(std::ptr::from_mut(&mut memory).cast());
        let mid = store::new_manager();
        test(&mut EeScenarioStream::for_manager(file, mid, 1, 300), mid);
        store::remove_manager(mid);
    }

    #[test]
    fn media_uses_all_seven_strings_in_save_order() {
        scenario_file(|s, mid| {
            store::with_manager_mut(mid, |mgr| {
                mgr.media_strings.mAftermath.assign_str("A");
                mgr.media_strings.mHints.assign_str("H");
                mgr.media_strings.mMapFile.assign_str("X");
            });
            assert_eq!(s.media(true), 0);
            let mut expected = vec![2, 0, 0, 0, b'A', 0, 2, 0, 0, 0, b'H', 0];
            expected.extend([1, 0, 0, 0, 0].repeat(4));
            expected.extend([2, 0, 0, 0, b'X', 0]);
            assert_eq!(s.file.set_position(0, 0, false), 0);
            let mut read = vec![0; expected.len()];
            assert_eq!(s.file.read_bytes(&mut read).0, 0);
            assert_eq!(read, expected);
            // Standalone campaign media uses the same bytes as a manager record.
            let mut media = super::super::elements::EESMMediaStrings::new();
            assert_eq!(s.file.set_position(0, 0, false), 0);
            assert_eq!(media_io(&mut media, s.file, false), 0);
            assert_eq!(media.mAftermath.bytes(), b"A");
            assert_eq!(media.mHints.bytes(), b"H");
            assert_eq!(media.mMapFile.bytes(), b"X");
            media.destroy();
            store::with_manager_mut(mid, |m| m.media_strings.mHints.assign_str("changed"));
            assert_eq!(s.file.set_position(0, 0, false), 0);
            assert_eq!(s.media(false), 0);
            store::with_manager(mid, |m| assert_eq!(m.media_strings.mHints.bytes(), b"H"));
        });
    }

    #[test]
    fn elements_keep_valid_triggers_and_drop_object_zero_and_scenario_pending() {
        use ScenarioElementKind::*;
        for (kind, scenario, keep) in
            [(Triggers, true, true), (Conditions, false, false), (Pending, true, false), (Pending, false, true)]
        {
            scenario_file(|s, _| {
                let id = store::new_element(kind.code()).unwrap();
                if kind == Conditions {
                    store::with_condition_mut(id, |c| {
                        c.mFields.mType = super::super::ids::EE_SCENARIO_SM_CONDITION_OBJECT as u32;
                        c.mFields.mObjectIndex = 0;
                    });
                } else if kind == Triggers {
                    use super::super::trigger_members::TriggerList;
                    store::with_mut(|store| {
                        store.set_trigger_condition(id, 0, true, 8);
                        store.set_trigger_operator(id, TriggerList::Effects, 0, 1);
                        store.set_trigger_effect(id, 1, u32::MAX, 17);
                    });
                }
                assert_eq!(record_io(kind, id, s.file, s.major, s.minor, true), 0);
                store::remove_element(id);
                assert_eq!(s.file.set_position(0, 0, false), 0);
                assert_eq!(store::during_load(scenario, || s.element_load(kind)), 0);
                assert_eq!(s.element_count(kind), u32::from(keep));
                if kind == Triggers {
                    let mid = s.manager_id();
                    let loaded = store::with_manager(mid, |m| m.lists.list(kind.code())[0]).unwrap();
                    store::with(|store| {
                        use super::super::trigger_members::TriggerList;
                        assert_eq!(
                            store.trigger_entry(loaded, TriggerList::Conditions, 0),
                            EeScenarioEntry { first: 1, value: 8, op: 0 }
                        );
                        assert_eq!(
                            store.trigger_entry(loaded, TriggerList::Effects, 1),
                            EeScenarioEntry { first: u32::MAX, value: 17, op: 0 }
                        );
                    });
                }
                assert_ne!(s.element_load(kind), 0);
                assert_eq!(s.element_count(kind), u32::from(keep));
            });
        }
    }

    #[test]
    fn messages_resize_first_then_stop_at_an_incomplete_record() {
        scenario_file(|s, mid| {
            store::with_manager_mut(mid, |m| {
                m.messages.resize(1);
                let msg = &mut m.messages.as_mut_slice()[0];
                msg.mText.assign_str("dialog");
                msg.mFields.mUnitType = 97;
                msg.mFields.mIsCinematic = true;
            });
            assert_eq!(s.messages(true), 0);
            assert_eq!(s.file.set_position(0, 0, false), 0);
            // A three-message count followed by only the first complete record.
            assert_eq!(s.write_ulong(3), 0);
            assert_eq!(s.file.set_position(0, 0, false), 0);
            store::with_manager_mut(mid, |m| m.messages.resize(0));
            assert_ne!(s.messages(false), 0);
            store::with_manager(mid, |m| {
                let msgs = m.messages.as_slice();
                assert_eq!(msgs.len(), 3);
                assert_eq!(msgs[0].mText.bytes(), b"dialog");
                assert_eq!(msgs[0].mFields.mUnitType, 97);
                assert!(msgs[0].mFields.mIsCinematic);
                assert_eq!(msgs[2].mFields.mScrollSpeed, -1);
            });
        });
    }

    #[test]
    fn a_seq_stops_at_the_first_error_and_keeps_it() {
        let mut b = Bytes::over(vec![1, 0, 0, 0, 2, 0]);
        let mut s = Seq::new(&mut b);
        let (mut x, mut y, mut z) = (7 as u32, 8 as u32, 9 as u32);
        s.ulong(&mut x);
        s.ulong(&mut y);
        s.ulong(&mut z);
        assert_eq!((x, y, z, s.r), (1, 8, 9, 9));
    }

    #[test]
    fn lists_round_trip_and_a_short_list_stops_with_what_it_read() {
        let mut b = Bytes::default();
        b.lists = vec![vec![], vec![5, 6, 0xffff_ffff]];
        let mut s = Seq::new(&mut b);
        s.put_list(1);
        assert_eq!(s.r, 0);
        let data = b.data.clone();
        assert_eq!(data.len(), 16);
        let mut r = Bytes::over(data[..12].to_vec());
        r.lists = vec![vec![], vec![1, 2, 3, 4]];
        let mut s = Seq::new(&mut r);
        s.list_replace(1);
        assert_eq!(s.r, 9);
        assert_eq!(r.lists[1], vec![5, 6]);
    }
}
