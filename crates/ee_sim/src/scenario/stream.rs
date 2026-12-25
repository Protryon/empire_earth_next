//! Scenario streams carry a file, a typed record target, and the save version.
//! The concrete file reads and writes memory or disk without game callbacks.
//! A manager and all its children reborrow one scenario store and one file.
//! Capture delivery belongs to the caller after the stream has finished.

// `c_ulong` and `c_long` are 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

pub use super::lists::ScenarioElementKind;
use super::save;
use super::store::ScenarioStore;
use crate::ids::{ClassId, ScenarioElementId, ScenarioManagerId};
use crate::save_versions::LoadSource;
use ee_base::fs::{Error, FsFile, FsWrite, GameFile, MemoryBuffer};

use super::trigger_members::TriggerList;
use ee_base::fs::ResultCode as _;

/// One trigger entry: the NOT flag (0/1) or the delay, the operator, the condition or effect index.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScenarioEntry {
    pub first: u32,
    pub op: i32,
    pub value: u32,
}

/// A text of a saved element, a dialog message or the scenario manager.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SavedText {
    Name,
    Text,
    /// A condition's.
    ChatText,
    /// An effect's, to [`Self::Description`].
    Message,
    S64,
    S78,
    NewName,
    FileName,
    Description,
    /// A dialog message's.
    Sound,
    /// The manager's.
    ExportName,
    LastChat,
    /// One of the scenario's seven media strings.
    Media(u32),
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
    fn load_string(&mut self, text: SavedText) -> i32;
    fn save_string(&mut self, text: SavedText) -> i32;
    fn list_clear(&mut self);
    fn list_push(&mut self, value: u32);
    fn list_count(&mut self) -> u32;
    fn list_at(&mut self, index: u32) -> u32;
    fn entry_set(&mut self, _slot: TriggerList, _index: u32, _entry: EeScenarioEntry) {}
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

#[derive(Clone, Copy)]
enum StreamTarget {
    Element(ScenarioElementId),
    Manager(ScenarioManagerId, LoadSource),
    Message(ScenarioManagerId, usize),
}

/// Check lengths before allocating from an untrusted snapshot. GameFile
/// keeps the legacy loader's partial-read and error behavior.
pub(super) trait ScenarioFile: FsFile + FsWrite {
    fn remaining_bytes(&self) -> Option<&[u8]> {
        None
    }

    fn load_text(&mut self, text: &mut crate::wide_text::WideText) -> ee_base::fs::Result<()>
    where
        Self: Sized,
    {
        if !text.is_null() {
            if let Some(bytes) = self.remaining_bytes() {
                let size = bytes.first_chunk::<4>().ok_or(Error::EndOfFile)?;
                if u32::from_le_bytes(*size) as usize > bytes.len() - 4 {
                    return Err(Error::EndOfFile);
                }
            }
        }
        text.load(self)
    }
}

impl ScenarioFile for GameFile {}

impl ScenarioFile for MemoryBuffer {
    fn remaining_bytes(&self) -> Option<&[u8]> {
        Some(&self.contents()[self.position() as usize..])
    }
}

struct EeScenarioStream<'a, F = GameFile> {
    store: &'a mut ScenarioStore,
    file: &'a mut F,
    target: StreamTarget,
    version: (u32, u32),
}

impl<F: ScenarioFile> EeScenarioStream<'_, F> {
    fn manager_id(&self) -> ScenarioManagerId {
        let StreamTarget::Manager(id, _) = self.target else { panic!("expected manager stream") };
        id
    }
    fn element_id(&self) -> ScenarioElementId {
        let StreamTarget::Element(id) = self.target else { panic!("expected element stream") };
        id
    }
    fn id_list(&mut self) -> &mut super::elements::EeScenarioObjectUnits {
        let id = self.element_id();
        self.store.element_mut(id).and_then(|e| e.id_list_mut()).expect("object or effect list")
    }
    fn string(&mut self, which: SavedText, save: bool) -> i32 {
        let text = match self.target {
            StreamTarget::Element(id) => self.store.element_mut(id).and_then(|e| e.string_mut(which)),
            StreamTarget::Manager(id, _) => self.store.manager_mut(id).and_then(|m| match which {
                SavedText::ExportName => Some(&mut m.data.export_file_name),
                SavedText::LastChat => Some(&mut m.data.last_chat_text),
                _ => None,
            }),
            StreamTarget::Message(id, index) => self.store.manager_mut(id).and_then(|m| {
                let message = &mut m.messages.items[index];
                match which {
                    SavedText::Text => Some(&mut message.text),
                    SavedText::Sound => Some(&mut message.sound),
                    _ => None,
                }
            }),
        };
        let Some(text) = text else { return 0 };
        if save {
            text.save(self.file).code()
        } else {
            self.file.load_text(text).code()
        }
    }

    fn message(&mut self, index: usize, save: bool) -> i32 {
        let id = self.manager_id();
        let fields = self.store.manager(id).expect("live manager").messages.items[index].fields;
        let mut n = save::MessageNumbers {
            scroll_speed: fields.scroll_speed,
            unit_type: fields.unit_type.raw().into(),
            duration: fields.duration,
            unit_id: fields.unit_id,
            cinematic: fields.is_cinematic,
        };
        let (major, minor) = self.version;
        let mut child = EeScenarioStream {
            store: self.store,
            file: self.file,
            target: StreamTarget::Message(id, index),
            version: self.version,
        };
        let result = save::message_io(&mut child, &mut n, major, minor, save);
        if !save {
            let fields = &mut self.store.manager_mut(id).expect("live manager").messages.items[index].fields;
            fields.scroll_speed = n.scroll_speed;
            fields.unit_type = ClassId::from_saved(n.unit_type.cast_signed());
            fields.duration = n.duration;
            fields.unit_id = n.unit_id;
            fields.is_cinematic = n.cinematic;
        }
        result
    }
}

/// Allocate the built-in slots skipped by the scenario file format without
/// looking up localized names, publishing a world or opening a game file.
pub fn new_offline_manager(store: &mut ScenarioStore) -> ScenarioManagerId {
    let id = store.new_manager();
    super::lists::reset_offline(store, id);
    id
}

/// The current saved-game manager payload, without a chunk or file header.
/// Only the fields persisted by the game's codec are included.
pub fn manager_save_bytes(store: &mut ScenarioStore, id: ScenarioManagerId) -> ee_base::fs::Result<Vec<u8>> {
    use ScenarioElementKind::*;
    let lists = &store.manager(id).ok_or(Error::NotFound)?.lists;
    // The wire counts subtract the built-ins. Reject an uninitialized
    // manager before this subtraction can wrap.
    if [Conditions, Effects, Objects].iter().any(|&kind| lists.list(kind).is_empty()) || lists.list(Areas).len() < 2 {
        return Err(Error::Failed);
    }
    let mut file = MemoryBuffer::new(1024, true, 1);
    Error::check(manager_save_in(store, id, &mut file, crate::save_versions::CURRENT))?;
    Ok(file.contents().to_vec())
}

/// Restore one complete current manager payload as a fresh manager. A failed
/// read discards all of its children without resetting any live manager.
pub fn manager_load_bytes(
    store: &mut ScenarioStore,
    bytes: &[u8],
    source: LoadSource,
) -> ee_base::fs::Result<ScenarioManagerId> {
    manager_load_version(store, bytes, crate::save_versions::CURRENT, source)
}

/// A native save supplies its original manager version in the directory.
pub(crate) fn manager_load_version(
    store: &mut ScenarioStore,
    bytes: &[u8],
    version: (u32, u32),
    source: LoadSource,
) -> ee_base::fs::Result<ScenarioManagerId> {
    let mut file = MemoryBuffer::over(bytes.into(), 1024, true);
    let id = new_offline_manager(store);
    let code = manager_load_in(store, id, &mut file, version, source);
    if code != 0 || file.position() as usize != bytes.len() {
        store.remove_manager(id);
        Error::check(code)?;
        return Err(Error::Failed);
    }
    Ok(id)
}

/// Stage the clock and timed entries before borrowing the manager's child records.
pub(super) fn manager_save_in(
    store: &mut ScenarioStore,
    id: ScenarioManagerId,
    file: &mut impl ScenarioFile,
    version: (u32, u32),
) -> i32 {
    let manager = store.manager(id).expect("live manager");
    let fields = manager.fields;
    let entries = manager.timed.entries.clone();
    let target = StreamTarget::Manager(id, LoadSource::SavedGame);
    let mut stream = EeScenarioStream { store, file, target, version };
    super::manager::save(&mut stream, &fields, &entries, version.1)
}

/// A scenario starts without the saved game's pending effects. Keep all
/// decoded timed entries and partial field changes if a later read fails.
pub(super) fn manager_load_in(
    store: &mut ScenarioStore,
    id: ScenarioManagerId,
    file: &mut impl ScenarioFile,
    version: (u32, u32),
    source: LoadSource,
) -> i32 {
    let mut fields = store.manager(id).expect("live manager").fields;
    let minor = version.1;
    let mut entries = Vec::new();
    let target = StreamTarget::Manager(id, source);
    let mut stream = EeScenarioStream { store, file, target, version };
    let result = super::manager::load(&mut stream, &mut fields, minor, Some(&mut entries));
    let manager = store.manager_mut(id).expect("live manager");
    manager.fields = fields;
    manager.timed.entries.extend(entries);
    result
}

/// Save or load one element. A failed load commits fields already read.
pub(super) fn record_io_in(
    store: &mut ScenarioStore,
    kind: ScenarioElementKind,
    id: ScenarioElementId,
    file: &mut impl ScenarioFile,
    version: (u32, u32),
    save: bool,
) -> i32 {
    let (major, minor) = version;
    let mut stream = EeScenarioStream { store, file, target: StreamTarget::Element(id), version };
    let element = stream.store.element(id).expect("live scenario element");
    match kind {
        ScenarioElementKind::Conditions => {
            let mut fields = element.as_condition().expect("live condition").fields;
            if save {
                return save::condition_save(&mut stream, &fields);
            }
            let result = save::condition_load(&mut stream, &mut fields);
            stream.store.element_mut(id).unwrap().as_condition_mut().unwrap().fields = fields;
            result
        }
        ScenarioElementKind::Effects | ScenarioElementKind::Pending => {
            let mut fields = element.as_effect().expect("live effect").fields;
            if save {
                return save::effect_save(&mut stream, &fields, major, minor);
            }
            let result = save::effect_load(&mut stream, &mut fields, major, minor);
            stream.store.element_mut(id).unwrap().as_effect_mut().unwrap().fields = fields;
            result
        }
        ScenarioElementKind::Objects => {
            let mut fields = element.as_object().expect("live object").fields;
            if save {
                return save::object_save(&mut stream, &fields, minor);
            }
            let result = save::object_load(&mut stream, &mut fields, major, minor);
            stream.store.element_mut(id).unwrap().as_object_mut().unwrap().fields = fields;
            result
        }
        ScenarioElementKind::Triggers => {
            let mut fields = element.as_trigger().expect("live trigger").fields;
            if save {
                let entries = |slot| {
                    (0..stream.store.entry_count(id, slot))
                        .map(|index| stream.store.trigger_entry(id, slot, index))
                        .collect::<Vec<_>>()
                };
                let conditions = entries(TriggerList::Conditions);
                let effects = entries(TriggerList::Effects);
                return save::trigger_save(&mut stream, &fields, &conditions, &effects);
            }
            let result = save::trigger_load(&mut stream, &mut fields);
            stream.store.element_mut(id).unwrap().as_trigger_mut().unwrap().fields = fields;
            result
        }
        ScenarioElementKind::Areas => {
            let mut fields = element.as_area().expect("live area").fields.save_record();
            let result =
                if save { save::area_save(&mut stream, &fields) } else { save::area_load(&mut stream, &mut fields) };
            stream.store.element_mut(id).unwrap().as_area_mut().unwrap().fields.store_save_record(&fields);
            result
        }
    }
}

pub(super) fn media_io(media: &mut super::elements::EESMMediaStrings, file: &mut impl ScenarioFile, save: bool) -> i32 {
    for slot in 0..7 {
        let text = media.string(slot);
        let status = if save { text.save(file) } else { file.load_text(text) };
        if status != Ok(()) {
            return status.code();
        }
    }
    0
}

impl<F: ScenarioFile> Stream for EeScenarioStream<'_, F> {
    fn read_ulong(&mut self, value: &mut u32) -> i32 {
        self.file.read_u32().store_in(value)
    }
    fn read_long(&mut self, value: &mut i32) -> i32 {
        self.file.read_i32().store_in(value)
    }
    fn read_float(&mut self, value: &mut f32) -> i32 {
        self.file.read_f32().store_in(value)
    }
    fn read_bool(&mut self, value: &mut bool) -> i32 {
        self.file.read_bool().store_in(value)
    }
    fn write_ulong(&mut self, value: u32) -> i32 {
        self.file.write_i32(value as i32).code()
    }
    fn write_long(&mut self, value: i32) -> i32 {
        self.file.write_i32(value).code()
    }
    fn write_float(&mut self, value: f32) -> i32 {
        self.file.write_f32(value).code()
    }
    fn write_bool(&mut self, value: bool) -> i32 {
        self.file.write_bool(value).code()
    }
    fn load_string(&mut self, text: SavedText) -> i32 {
        self.string(text, false)
    }
    fn save_string(&mut self, text: SavedText) -> i32 {
        self.string(text, true)
    }
    fn list_clear(&mut self) {
        self.id_list().items.clear();
    }
    fn list_push(&mut self, value: u32) {
        self.id_list().items.push(value);
    }
    fn list_count(&mut self) -> u32 {
        self.id_list().items.len() as u32
    }
    fn list_at(&mut self, index: u32) -> u32 {
        self.id_list().items[index as usize]
    }
    fn entry_set(&mut self, slot: TriggerList, index: u32, entry: EeScenarioEntry) {
        let id = self.element_id();
        self.store.trigger_entries(id).put(slot, index as usize, entry);
    }
    fn element_load(&mut self, kind: ScenarioElementKind) -> i32 {
        use super::kinds::ConditionKind;
        let mid = self.manager_id();
        let id = self.store.new_element(kind);
        let result = record_io_in(self.store, kind, id, self.file, self.version, false);
        // The original drops conditions on object zero, and restores pending
        // effects only for saved games. Failed reads still free the new record.
        let keep = result == 0
            && match kind {
                ScenarioElementKind::Conditions => !self
                    .store
                    .element(id)
                    .and_then(|e| e.as_condition())
                    .is_some_and(|c| c.fields.is(ConditionKind::Object) && c.fields.object_index == 0),
                ScenarioElementKind::Pending => matches!(self.target, StreamTarget::Manager(_, LoadSource::SavedGame)),
                _ => true,
            };
        if keep {
            self.store.manager_mut(mid).expect("live manager").lists.list_mut(kind).push(id);
        } else {
            self.store.remove_element(id);
        }
        result
    }
    fn element_save(&mut self, kind: ScenarioElementKind, index: u32) -> i32 {
        let id = self.store.manager(self.manager_id()).expect("live manager").lists.list(kind)[index as usize];
        record_io_in(self.store, kind, id, self.file, self.version, true)
    }
    fn element_count(&mut self, kind: ScenarioElementKind) -> u32 {
        self.store.manager(self.manager_id()).expect("live manager").lists.list(kind).len() as u32
    }
    fn media(&mut self, save: bool) -> i32 {
        let id = self.manager_id();
        let media = &mut self.store.manager_mut(id).expect("live manager").media_strings;
        media_io(media, self.file, save)
    }
    fn messages(&mut self, save: bool) -> i32 {
        let id = self.manager_id();
        let mut count = 0;
        let mut result = if save {
            count = self.store.manager(id).expect("live manager").messages.items.len() as u32;
            self.write_ulong(count)
        } else {
            let result = self.read_ulong(&mut count);
            // A message has at least the lengths of its two strings.
            if self.file.bytes_left().is_some_and(|left| count as usize > left / 8) {
                return Error::EndOfFile.code();
            }
            self.store.manager_mut(id).expect("live manager").messages.resize(count as usize);
            result
        };
        for index in 0..count {
            if result != 0 {
                break;
            }
            result = self.message(index as usize, save);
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
    pub fn string(&mut self, text: SavedText) {
        if self.r == 0 {
            self.r = self.s.load_string(text);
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
    pub fn put_string(&mut self, text: SavedText) {
        if self.r == 0 {
            self.r = self.s.save_string(text);
        }
    }
    /// A list read as the effect's (the original's): its count into a local, the list cleared, then each element
    /// pushed until a read fails.
    pub fn list_replace(&mut self) {
        if self.r != 0 {
            return;
        }
        let mut count: u32 = 0;
        self.r = self.s.read_ulong(&mut count);
        if self.r != 0 {
            return;
        }
        self.s.list_clear();
        let mut i: u32 = 0;
        while i < count {
            let mut value: u32 = 0;
            self.r = self.s.read_ulong(&mut value);
            if self.r != 0 {
                break;
            }
            self.s.list_push(value);
            i += 1;
        }
    }
    /// A list written as the effect's and the object's: its count, then each element until a write fails.
    pub fn put_list(&mut self) {
        if self.r != 0 {
            return;
        }
        let count = self.s.list_count();
        self.r = self.s.write_ulong(count);
        if self.r != 0 {
            return;
        }
        let mut i: u32 = 0;
        while i < count {
            let value = self.s.list_at(i);
            self.r = self.s.write_ulong(value);
            if self.r != 0 {
                break;
            }
            i += 1;
        }
    }
}

/// TEST ONLY: a stream over bytes, the file's fixed widths (4-byte `long`s, 1-byte `bool`s, a string as its 4-byte
/// size with the NUL and its bytes), the strings and one id list; a read past the end fails (9) and leaves the
/// value.
#[cfg(test)]
#[derive(Default)]
pub struct Bytes {
    pub data: Vec<u8>,
    pub at: usize,
    pub strings: std::collections::BTreeMap<SavedText, Vec<u8>>,
    pub ids: Vec<u32>,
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
    fn load_string(&mut self, text: SavedText) -> i32 {
        let Some(size) = self.u32() else { return 9 };
        let Some(b) = self.take(size as usize) else { return 9 };
        let bytes = b.iter().take_while(|&&c| c != 0).copied().collect();
        self.strings.insert(text, bytes);
        0
    }
    fn save_string(&mut self, text: SavedText) -> i32 {
        let text = self.strings.entry(text).or_default().clone();
        self.data.extend_from_slice(&(text.len() as u32 + 1).to_le_bytes());
        self.data.extend_from_slice(&text);
        self.data.push(0);
        0
    }
    fn list_clear(&mut self) {
        self.ids.clear();
    }
    fn list_push(&mut self, value: u32) {
        self.ids.push(value);
    }
    fn list_count(&mut self) -> u32 {
        self.ids.len() as u32
    }
    fn list_at(&mut self, index: u32) -> u32 {
        self.ids[index as usize]
    }
    fn entry_set(&mut self, slot: TriggerList, index: u32, entry: EeScenarioEntry) {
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
    pub fn set_strings<const N: usize>(&mut self, strings: [(SavedText, &[u8]); N]) {
        self.strings = strings.map(|(text, bytes)| (text, bytes.to_vec())).into();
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
        scenario_file(false, |stream, _| {
            assert_eq!(stream.write_ulong(0x81234567), 0);
            assert_eq!(stream.write_long(-2), 0);
            assert_eq!(stream.write_float(1.25), 0);
            assert_eq!(stream.write_bool(true), 0);
            assert_eq!(stream.write_bool(false), 0);
            assert_eq!(stream.file.as_file_mut().set_position(0, 0, false), Ok(()));
            let mut bytes = [0u8; 14];
            assert_eq!(stream.file.read_bytes(&mut bytes).code(), 0);
            assert_eq!(&bytes, &[0x67, 0x45, 0x23, 0x81, 0xfe, 0xff, 0xff, 0xff, 0, 0, 0xa0, 0x3f, 1, 0]);
            assert_eq!(stream.file.as_file_mut().set_position(0, 0, false), Ok(()));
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
        });
    }

    fn scenario_file(scenario: bool, test: impl FnOnce(&mut EeScenarioStream<'_>, ScenarioManagerId)) {
        use ee_base::fs::{spec::MemoryFile, MemoryBuffer};
        let owner = crate::scenario::world_views::TestOwner::new();
        let mut memory = MemoryFile::new(MemoryBuffer::new(1024, true, 1));
        {
            let file = GameFile::of_memory(&mut memory);
            // The non-reentrant fixture catches any attempt to reacquire the World
            // during scalar, child record, or manager I/O.
            let source = if scenario { LoadSource::Scenario } else { LoadSource::SavedGame };
            owner.update(|world| {
                let store = world.scenario_mut();
                let mid = store.new_manager();
                test(
                    &mut EeScenarioStream {
                        store,
                        file,
                        target: StreamTarget::Manager(mid, source),
                        version: (1, 300),
                    },
                    mid,
                );
                store.remove_manager(mid);
            });
        }
    }

    #[test]
    fn media_uses_all_seven_strings_in_save_order() {
        scenario_file(false, |s, mid| {
            {
                let mgr = s.store.manager_mut(mid).unwrap();
                mgr.media_strings.aftermath.assign_str("A");
                mgr.media_strings.hints.assign_str("H");
                mgr.media_strings.map_file.assign_str("X");
            }
            assert_eq!(s.media(true), 0);
            let mut expected = vec![2, 0, 0, 0, b'A', 0, 2, 0, 0, 0, b'H', 0];
            expected.extend([1, 0, 0, 0, 0].repeat(4));
            expected.extend([2, 0, 0, 0, b'X', 0]);
            assert_eq!(s.file.as_file_mut().set_position(0, 0, false), Ok(()));
            let mut read = vec![0; expected.len()];
            assert_eq!(s.file.read_bytes(&mut read).code(), 0);
            assert_eq!(read, expected);
            // Standalone campaign media uses the same bytes as a manager record.
            let mut media = super::super::elements::EESMMediaStrings::new();
            assert_eq!(s.file.as_file_mut().set_position(0, 0, false), Ok(()));
            assert_eq!(media_io(&mut media, s.file, false), 0);
            assert_eq!(media.aftermath.bytes(), b"A");
            assert_eq!(media.hints.bytes(), b"H");
            assert_eq!(media.map_file.bytes(), b"X");
            media.destroy();
            s.store.manager_mut(mid).unwrap().media_strings.hints.assign_str("changed");
            assert_eq!(s.file.as_file_mut().set_position(0, 0, false), Ok(()));
            assert_eq!(s.media(false), 0);
            assert_eq!(s.store.manager(mid).unwrap().media_strings.hints.bytes(), b"H");
        });
    }

    #[test]
    fn elements_keep_valid_triggers_and_drop_object_zero_and_scenario_pending() {
        use ScenarioElementKind::*;
        for (kind, scenario, keep) in
            [(Triggers, true, true), (Conditions, false, false), (Pending, true, false), (Pending, false, true)]
        {
            scenario_file(scenario, |s, mid| {
                let id = {
                    let store = &mut *s.store;
                    let id = store.new_element(kind);
                    if kind == Conditions {
                        let c = store.element_mut(id).unwrap().as_condition_mut().unwrap();
                        c.fields.kind = super::super::kinds::ConditionKind::Object.code();
                        c.fields.object_index = 0;
                    } else if kind == Triggers {
                        use super::super::trigger_members::TriggerList;
                        {
                            let t = store.element_mut(id).unwrap().as_trigger_mut().unwrap();
                            t.name.assign_str("start");
                            t.text.assign_str("objective");
                            t.fields.id = 37;
                        }
                        let mut entries = store.trigger_entries(id);
                        entries.set_condition(0, true, 8);
                        entries.set_operator(TriggerList::Effects, 0, super::super::kinds::Join::And);
                        entries.set_effect(1, u32::MAX, 17);
                    }
                    id
                };
                assert_eq!(record_io_in(s.store, kind, id, s.file, s.version, true), 0);
                s.store.remove_element(id);
                assert_eq!(s.file.as_file_mut().set_position(0, 0, false), Ok(()));
                assert_eq!(s.element_load(kind), 0);
                assert_eq!(s.element_count(kind), u32::from(keep));
                if kind == Triggers {
                    let store = &*s.store;
                    let loaded = store.manager(mid).unwrap().lists.list(kind)[0];
                    use super::super::trigger_members::TriggerList;
                    let tr = store.element(loaded).unwrap().as_trigger().unwrap();
                    assert_eq!(tr.name.bytes(), b"start");
                    assert_eq!(tr.text.bytes(), b"objective");
                    assert_eq!(tr.fields.id, 37);
                    assert_eq!(
                        store.trigger_entry(loaded, TriggerList::Conditions, 0),
                        EeScenarioEntry { first: 1, value: 8, op: 0 }
                    );
                    assert_eq!(
                        store.trigger_entry(loaded, TriggerList::Effects, 1),
                        EeScenarioEntry { first: u32::MAX, value: 17, op: 0 }
                    );
                }
                assert_ne!(s.element_load(kind), 0);
                assert_eq!(s.element_count(kind), u32::from(keep));
            });
        }
    }

    #[test]
    fn a_trigger_with_entries_after_the_end_of_a_list_does_not_load() {
        use super::super::fields::EeScenarioTriggerFields;
        let e = |op| EeScenarioEntry { first: 0, op, value: 1 };
        let load = |conditions: &[EeScenarioEntry], effects: &[EeScenarioEntry]| {
            let mut result = -1;
            scenario_file(false, |s, _| {
                let id = s.store.new_element(ScenarioElementKind::Triggers);
                {
                    let mut stream = EeScenarioStream {
                        store: &mut *s.store,
                        file: &mut *s.file,
                        target: StreamTarget::Element(id),
                        version: s.version,
                    };
                    let fields = EeScenarioTriggerFields::default();
                    assert_eq!(save::trigger_save(&mut stream, &fields, conditions, effects), 0);
                }
                s.store.remove_element(id);
                assert_eq!(s.file.as_file_mut().set_position(0, 0, false), Ok(()));
                result = s.element_load(ScenarioElementKind::Triggers);
                assert_eq!(s.element_count(ScenarioElementKind::Triggers), u32::from(result == 0));
            });
            result
        };
        assert_eq!(load(&[e(1), e(2), e(0)], &[e(7), e(0)]), 0);
        assert_eq!(load(&[e(0)], &[e(1)]), 0);
        let failed = Error::Failed.code();
        assert_eq!(load(&[e(1), e(0), e(0)], &[]), failed);
        assert_eq!(load(&[e(0)], &[e(0), e(1)]), failed);
    }

    #[test]
    fn more_messages_than_the_file_can_hold_do_not_load() {
        for count in [2, u32::MAX] {
            scenario_file(false, |s, mid| {
                assert_eq!((s.write_ulong(count), s.write_ulong(0), s.write_ulong(0)), (0, 0, 0));
                assert_eq!(s.file.as_file_mut().set_position(0, 0, false), Ok(()));
                assert_eq!(s.messages(false), Error::EndOfFile.code());
                assert!(s.store.manager(mid).unwrap().messages.items.is_empty());
            });
        }
    }

    #[test]
    fn messages_resize_first_then_stop_at_an_incomplete_record() {
        scenario_file(false, |s, mid| {
            {
                let m = s.store.manager_mut(mid).unwrap();
                m.messages.resize(1);
                let msg = &mut m.messages.as_mut_slice()[0];
                msg.text.assign_str("dialog");
                msg.fields.unit_type = ClassId::new(97);
                msg.fields.is_cinematic = true;
            }
            assert_eq!(s.messages(true), 0);
            assert_eq!(s.file.as_file_mut().set_position(0, 0, false), Ok(()));
            // A three-message count followed by only the first complete record.
            assert_eq!(s.write_ulong(3), 0);
            assert_eq!(s.file.as_file_mut().set_position(0, 0, false), Ok(()));
            s.store.manager_mut(mid).unwrap().messages.resize(0);
            assert_ne!(s.messages(false), 0);
            let msgs = &s.store.manager(mid).unwrap().messages.items;
            assert_eq!(msgs.len(), 3);
            assert_eq!(msgs[0].text.bytes(), b"dialog");
            assert_eq!(msgs[0].fields.unit_type, ClassId::new(97));
            assert!(msgs[0].fields.is_cinematic);
            assert_eq!(msgs[2].fields.scroll_speed, -1);
        });
    }

    #[test]
    fn offline_snapshot_round_trips_timed_and_pending_effects_across_stores() {
        use ScenarioElementKind::*;
        let mut source = ScenarioStore::new();
        let id = new_offline_manager(&mut source);
        let effect = source.new_element(Effects);
        let pending = source.new_element(Pending);
        let manager = source.manager_mut(id).unwrap();
        manager.lists.list_mut(Effects).push(effect);
        manager.lists.list_mut(Pending).push(pending);
        manager.fields.time = 120.5;
        manager.fields.trigger_timer = 45.;
        manager.timed.add(1, 150, true);
        manager.timed.add(0, 150, false);
        let timed = manager.timed.entries.clone();
        manager.messages.resize(1);
        manager.messages.items[0].text.assign_str("Rivière");
        manager.media_strings.hints.assign_str("cross");
        let bytes = manager_save_bytes(&mut source, id).unwrap();
        drop(source);

        let mut store = ScenarioStore::new();
        let saved = manager_load_bytes(&mut store, &bytes, LoadSource::SavedGame).unwrap();
        let scenario = manager_load_bytes(&mut store, &bytes, LoadSource::Scenario).unwrap();
        assert!(store.manager(scenario).unwrap().lists.list(Pending).is_empty());
        let loaded = store.manager(saved).unwrap();
        assert_eq!(loaded.lists.list(Effects).len(), 2);
        assert_eq!(loaded.lists.list(Pending).len(), 1);
        assert_eq!(loaded.timed.entries, timed);
        assert_eq!((loaded.fields.time, loaded.fields.trigger_timer), (120.5, 45.));
        assert_eq!(loaded.messages.items[0].text.bytes(), "Rivière".as_bytes());
        assert_eq!(loaded.media_strings.hints.bytes(), b"cross");
        assert_eq!(manager_save_bytes(&mut store, saved).unwrap(), bytes);
    }

    #[test]
    fn invalid_snapshots_leave_the_running_manager_intact() {
        let mut store = ScenarioStore::new();
        let uninitialized = store.new_manager();
        assert_eq!(manager_save_bytes(&mut store, uninitialized), Err(Error::Failed));
        let live = new_offline_manager(&mut store);
        store.manager_mut(live).unwrap().timed.add(0, 500, true);
        let bytes = manager_save_bytes(&mut store, live).unwrap();
        for end in [0, 28, bytes.len() - 1] {
            assert!(manager_load_bytes(&mut store, &bytes[..end], LoadSource::SavedGame).is_err());
        }
        // The tail is the dialog count followed by two empty strings.
        for offset in [12, 8, 4] {
            let mut invalid = bytes.clone();
            let start = bytes.len() - offset;
            invalid[start..start + 4].copy_from_slice(&u32::MAX.to_le_bytes());
            assert!(manager_load_bytes(&mut store, &invalid, LoadSource::SavedGame).is_err());
        }
        let mut extra = bytes.clone();
        extra.push(0);
        assert_eq!(manager_load_bytes(&mut store, &extra, LoadSource::SavedGame), Err(Error::Failed));
        assert_eq!(manager_save_bytes(&mut store, live).unwrap(), bytes);
    }

    #[test]
    fn manager_round_trip_keeps_lists_timers_messages_and_strings_in_the_same_store() {
        use ScenarioElementKind::*;
        scenario_file(false, |s, mid| {
            super::super::lists::reset(s.store, mid, Some(mid));
            let object = s.store.new_element(Objects);
            let obj = s.store.element_mut(object).unwrap().as_object_mut().unwrap();
            obj.name.assign_str("ships");
            obj.units.items = vec![7, 13];
            let manager = s.store.manager_mut(mid).unwrap();
            manager.lists.list_mut(Objects).push(object);
            manager.timed.add(3, 88, true);
            manager.fields.time = 29.;
            manager.messages.resize(1);
            manager.messages.items[0].sound.assign_str("voice");
            manager.data.last_chat_text.assign_str("done");
            manager.media_strings.instructions.assign_str("sail");
            s.version = crate::save_versions::CURRENT;
            let bytes = manager_save_bytes(s.store, mid).unwrap();
            assert_eq!(manager_save_in(s.store, mid, s.file, s.version), 0);
            assert_eq!(s.file.as_file().length().unwrap() as usize, bytes.len());
            assert_eq!(s.file.as_file_mut().set_position(0, 0, false), Ok(()));
            let mut written = vec![0; bytes.len()];
            s.file.read_value(&mut written).unwrap();
            assert_eq!(written, bytes);
            assert_eq!(s.file.as_file_mut().set_position(0, 0, false), Ok(()));
            let copy = s.store.new_manager();
            super::super::lists::reset(s.store, copy, Some(copy));
            assert_eq!(manager_load_in(s.store, copy, s.file, s.version, LoadSource::SavedGame), 0);
            let manager = s.store.manager(copy).unwrap();
            assert_eq!(manager.fields.time, 29.);
            assert_eq!(manager.timed.entries, s.store.manager(mid).unwrap().timed.entries);
            assert_eq!(manager.messages.items[0].sound.bytes(), b"voice");
            assert_eq!(manager.data.last_chat_text.bytes(), b"done");
            assert_eq!(manager.media_strings.instructions.bytes(), b"sail");
            let objects = manager.lists.list(Objects);
            assert_eq!(objects.len(), 2);
            assert_ne!(objects[1], object);
            let object = s.store.element(objects[1]).unwrap().as_object().unwrap();
            assert_eq!(object.name.bytes(), b"ships");
            assert_eq!(object.units.items, [7, 13]);
            s.store.remove_manager(copy);
        });
    }

    #[test]
    fn pending_effects_depend_on_each_load_even_when_the_same_world_is_reused() {
        use ScenarioElementKind::Pending;
        scenario_file(false, |s, mid| {
            super::super::lists::reset(s.store, mid, Some(mid));
            let pending = s.store.new_element(Pending);
            s.store.manager_mut(mid).unwrap().lists.list_mut(Pending).push(pending);
            assert_eq!(manager_save_in(s.store, mid, s.file, s.version), 0);
            let copy = s.store.new_manager();
            for source in [LoadSource::SavedGame, LoadSource::Scenario, LoadSource::SavedGame] {
                super::super::lists::reset(s.store, copy, Some(copy));
                assert_eq!(s.file.as_file_mut().set_position(0, 0, false), Ok(()));
                assert_eq!(manager_load_in(s.store, copy, s.file, s.version, source), 0);
                let loaded = s.store.manager(copy).unwrap().lists.list(Pending);
                assert_eq!(loaded.len(), usize::from(source == LoadSource::SavedGame));
            }
            s.store.remove_manager(copy);
        });
    }

    #[test]
    fn truncated_timed_queue_retains_only_complete_entries() {
        scenario_file(false, |s, mid| {
            // Empty editable lists, two timed entries, and no clock or flag for the second.
            for word in [0, 0, 0, 0, 0, 2, 9, 500] {
                assert_eq!(s.write_ulong(word), 0);
            }
            assert_eq!(s.write_bool(true), 0);
            assert_eq!(s.write_ulong(10), 0);
            assert_eq!(s.file.as_file_mut().set_position(0, 0, false), Ok(()));
            assert_ne!(manager_load_in(s.store, mid, s.file, s.version, LoadSource::SavedGame), 0);
            let entries = &s.store.manager(mid).unwrap().timed.entries;
            assert_eq!(entries.len(), 1);
            assert_eq!((entries[0].effect_index, entries[0].time), (9, 500));
            assert!(entries[0].is_in_cinematic);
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
        b.ids = vec![5, 6, 0xffff_ffff];
        let mut s = Seq::new(&mut b);
        s.put_list();
        assert_eq!(s.r, 0);
        let data = b.data.clone();
        assert_eq!(data.len(), 16);
        let mut r = Bytes::over(data[..12].to_vec());
        r.ids = vec![1, 2, 3, 4];
        let mut s = Seq::new(&mut r);
        s.list_replace();
        assert_eq!(s.r, 9);
        assert_eq!(r.ids, vec![5, 6]);
    }
}
