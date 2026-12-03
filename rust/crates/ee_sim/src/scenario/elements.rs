//! The scenario elements as Rust records (scenario/RTS round 4; were the C++ classes of ee/EESMCondition.h and its
//! siblings): each record its numbers record first (so every cast of an element's address to its `*Fields` record
//! stays valid), then its strings (C++ `UWideString` handles over Rust-owned records: xtask split.rs `CPP_VALUES`)
//! and its id or tile lists (Rust-owned arrays). Rust makes and frees them ([`new`], [`free`]); the C++ reads the
//! members in place through `rust/sim/records.h`.

#![allow(non_snake_case)]

use std::ffi::c_void;
use std::os::raw::c_ulong;

use ee_base::ustring::{
    ee_uwstring_assign, ee_uwstring_assign_text, ee_uwstring_new, ee_uwstring_new_copy, EeUWideStringObj,
};

use crate::scenario::area_fields::{EeScenarioAreaFields, EeScenarioAreaPoint};
use crate::scenario::fields::{
    condition_defaults, effect_defaults, object_defaults, EeScenarioConditionFields, EeScenarioEffectFields,
    EeScenarioMessageFields, EeScenarioObjectFields, EeScenarioTConditionWrapper, EeScenarioTEffectWrapper,
    EeScenarioTriggerFields,
};
use crate::scenario::lists::{
    EE_SCENARIO_LIST_AREAS, EE_SCENARIO_LIST_CONDITIONS, EE_SCENARIO_LIST_EFFECTS, EE_SCENARIO_LIST_OBJECTS,
    EE_SCENARIO_LIST_PENDING, EE_SCENARIO_LIST_TRIGGERS,
};
use crate::scenario::manager::EeScenarioUnitClassMedia;
use crate::world::unit_arrays::RawArray;

/// `UWideString()`.
fn wide() -> EeUWideStringObj {
    EeUWideStringObj { rec: ee_uwstring_new() }
}

/// One trigger condition of the scenario (`EESMCondition`; the original's sizeof 0x88): its numbers, its name, text
/// and chat text (the editor's condition screen, the Chat Contains test).
#[repr(C)]
#[derive(Debug)]
pub struct EESMCondition {
    pub mFields: EeScenarioConditionFields,
    /// the condition screen's name edit box
    pub mName: EeUWideStringObj,
    /// the condition screen's text edit box
    pub mText: EeUWideStringObj,
    /// EESETSCTChatMessage's chat text
    pub mChatText: EeUWideStringObj,
}

impl EESMCondition {
    /// The constructor's: a player-attribute condition with default players, attribute and operator, and no trigger
    /// or time tests (fields.rs [`condition_defaults`]), the strings empty.
    pub fn boxed() -> *mut EESMCondition {
        Box::into_raw(Box::new(EESMCondition {
            mFields: condition_defaults(),
            mName: wide(),
            mText: wide(),
            mChatText: wide(),
        }))
    }
    /// The strings in the save's order (name, text, chat text), each as its handle's address.
    pub fn strings(&mut self) -> Vec<*mut c_void> {
        [&mut self.mName, &mut self.mText, &mut self.mChatText]
            .map(|s| s as *mut EeUWideStringObj as *mut c_void)
            .to_vec()
    }
    /// The destructor's: the strings and the record freed.
    ///
    /// # Safety
    /// `p` was made by [`EESMCondition::boxed`] and is not used again.
    unsafe fn delete(p: *mut EESMCondition) {
        // SAFETY: the caller's contract
        let mut b = unsafe { Box::from_raw(p) };
        // SAFETY: the record's own strings, freed once
        unsafe {
            b.mName.free();
            b.mText.free();
            b.mChatText.free();
        }
    }
}

/// An area's tile cache (`std::vector<U2DPoint<long>>` until scenario/RTS round 4): a Rust-owned array, grown
/// through a `Vec` made of its parts ([`RawArray`]).
#[repr(C)]
#[derive(Debug)]
pub struct EeScenarioAreaTiles {
    pub mData: *mut EeScenarioAreaPoint,
    pub mCount: usize,
    pub mCapacity: usize,
}

impl RawArray for EeScenarioAreaTiles {
    type T = EeScenarioAreaPoint;
    fn parts(&mut self) -> (&mut *mut EeScenarioAreaPoint, &mut usize, &mut usize) {
        (&mut self.mData, &mut self.mCount, &mut self.mCapacity)
    }
    fn data(&self) -> (*mut EeScenarioAreaPoint, usize) {
        (self.mData, self.mCount)
    }
}

fn empty_tiles() -> EeScenarioAreaTiles {
    EeScenarioAreaTiles { mData: std::ptr::null_mut(), mCount: 0, mCapacity: 0 }
}

/// One scenario area (`EESMArea`): its numbers (the anchor, the rectangle, the cached centre tile, the select mode,
/// the tile time, the id, the two flags), its name and text, and its tile cache.
#[repr(C)]
#[derive(Debug)]
pub struct EESMArea {
    pub mFields: EeScenarioAreaFields,
    /// the area screen's name
    pub mName: EeUWideStringObj,
    /// the area screen's text
    pub mText: EeUWideStringObj,
    /// the tile cache (`GetTiles`, rebuilt when empty or unread for 3000 ticks)
    pub mTiles: EeScenarioAreaTiles,
}

impl EESMArea {
    /// The constructor's: an unnamed rectangle-mode area with no rectangle or anchor and no cached centre tile.
    pub fn boxed() -> *mut EESMArea {
        Box::into_raw(Box::new(EESMArea {
            mFields: EeScenarioAreaFields::defaults(),
            mName: wide(),
            mText: wide(),
            mTiles: empty_tiles(),
        }))
    }
    /// The strings in the save's order (name, text).
    pub fn strings(&mut self) -> Vec<*mut c_void> {
        [&mut self.mName, &mut self.mText].map(|s| s as *mut EeUWideStringObj as *mut c_void).to_vec()
    }
    /// # Safety
    /// As [`EESMCondition::delete`].
    unsafe fn delete(p: *mut EESMArea) {
        // SAFETY: the caller's contract
        let mut b = unsafe { Box::from_raw(p) };
        // SAFETY: the record's own strings, freed once
        unsafe {
            b.mName.free();
            b.mText.free();
        }
        b.mTiles.free();
    }
}

/// An object's unit ids (`std::vector<unsigned long>` until scenario/RTS round 4): a Rust-owned array.
#[repr(C)]
#[derive(Debug)]
pub struct EeScenarioObjectUnits {
    pub mData: *mut c_ulong,
    pub mCount: usize,
    pub mCapacity: usize,
}

impl RawArray for EeScenarioObjectUnits {
    type T = c_ulong;
    fn parts(&mut self) -> (&mut *mut c_ulong, &mut usize, &mut usize) {
        (&mut self.mData, &mut self.mCount, &mut self.mCapacity)
    }
    fn data(&self) -> (*mut c_ulong, usize) {
        (self.mData, self.mCount)
    }
}

/// One trigger effect of the scenario (`EESMEffect`; the original's sizeof 0x194): its numbers, its object list
/// (the ids of the scenario objects it acts on), and its nine strings (`mS3C` is neither saved, copied nor reset).
#[repr(C)]
#[derive(Debug)]
pub struct EESMEffect {
    pub mFields: EeScenarioEffectFields,
    /// the object ids (Load/Save: unsigned long elements)
    pub mObjects: EeScenarioObjectUnits,
    pub mName: EeUWideStringObj,
    pub mText: EeUWideStringObj,
    pub mS3C: EeUWideStringObj,
    pub mMessage: EeUWideStringObj,
    pub mS64: EeUWideStringObj,
    pub mS78: EeUWideStringObj,
    pub mNewName: EeUWideStringObj,
    pub mFileName: EeUWideStringObj,
    pub mDescription: EeUWideStringObj,
}

impl EESMEffect {
    /// The constructor's (`Reset`): the eight texts set to "", the default numbers, no objects.
    pub fn boxed() -> *mut EESMEffect {
        let mut e = Box::new(EESMEffect {
            mFields: effect_defaults(),
            mObjects: EeScenarioObjectUnits { mData: std::ptr::null_mut(), mCount: 0, mCapacity: 0 },
            mName: wide(),
            mText: wide(),
            mS3C: wide(),
            mMessage: wide(),
            mS64: wide(),
            mS78: wide(),
            mNewName: wide(),
            mFileName: wide(),
            mDescription: wide(),
        });
        for s in e.texts() {
            // SAFETY: the new effect's own string; "" a C string
            unsafe { ee_uwstring_assign_text(s.rec, c"".as_ptr()) };
        }
        Box::into_raw(e)
    }
    /// The eight texts Reset, Copy, Load and Save touch, in the save's order (name, text, message, s64, s78, new
    /// name, file name, description).
    pub fn texts(&mut self) -> [&mut EeUWideStringObj; 8] {
        [
            &mut self.mName,
            &mut self.mText,
            &mut self.mMessage,
            &mut self.mS64,
            &mut self.mS78,
            &mut self.mNewName,
            &mut self.mFileName,
            &mut self.mDescription,
        ]
    }
    /// The texts as their handles' addresses (the stream's string slots).
    pub fn strings(&mut self) -> Vec<*mut c_void> {
        self.texts().map(|s| s as *mut EeUWideStringObj as *mut c_void).to_vec()
    }
    /// `Copy(*from)`: the eight texts, the numbers and the object list (a copy onto itself changes nothing).
    ///
    /// # Safety
    /// Both are live effects (possibly the same one).
    pub unsafe fn copy(to: *mut EESMEffect, from: *const EESMEffect) {
        if std::ptr::eq(to, from) {
            return;
        }
        // SAFETY: the caller's contract: two distinct live effects
        let (to, from) = unsafe { (&mut *to, &*from) };
        let sources = [
            from.mName.rec,
            from.mText.rec,
            from.mMessage.rec,
            from.mS64.rec,
            from.mS78.rec,
            from.mNewName.rec,
            from.mFileName.rec,
            from.mDescription.rec,
        ];
        for (d, s) in to.texts().into_iter().zip(sources) {
            // SAFETY: two live strings
            unsafe { ee_uwstring_assign(d.rec, s) };
        }
        to.mFields = from.mFields;
        to.mObjects.assign(from.mObjects.as_slice());
    }
    /// # Safety
    /// As [`EESMCondition::delete`].
    unsafe fn delete(p: *mut EESMEffect) {
        // SAFETY: the caller's contract
        let mut b = unsafe { Box::from_raw(p) };
        // SAFETY: the record's own strings, freed once
        unsafe {
            for s in b.texts() {
                s.free();
            }
            b.mS3C.free();
        }
        b.mObjects.free();
    }
}

/// `new EESMEffect` (a default effect, freed by [`ee_scenario_effect_free`]).
#[no_mangle]
pub extern "C" fn ee_scenario_effect_new() -> *mut EESMEffect {
    EESMEffect::boxed()
}

/// `delete e` of an effect (NULL: nothing).
///
/// # Safety
/// `e` is NULL or an effect [`ee_scenario_effect_new`] made, not used again.
#[no_mangle]
pub unsafe extern "C" fn ee_scenario_effect_free(e: *mut EESMEffect) {
    if !e.is_null() {
        // SAFETY: the caller's contract
        unsafe { EESMEffect::delete(e) };
    }
}

/// An id list (an object's units, an effect's objects) becomes the `count` ids at `ids`.
///
/// # Safety
/// `list` is a live list; `ids` points to `count` ids (or `count` is 0).
#[no_mangle]
pub unsafe extern "C" fn ee_scenario_ids_assign(list: *mut EeScenarioObjectUnits, ids: *const c_ulong, count: usize) {
    let ids = if count == 0 {
        &[][..]
    } else {
        // SAFETY: the caller's contract
        unsafe { std::slice::from_raw_parts(ids, count) }
    };
    // SAFETY: the caller's contract
    unsafe { (*list).assign(ids) };
}

/// `list.push_back(id)`.
///
/// # Safety
/// `list` is a live list.
#[no_mangle]
pub unsafe extern "C" fn ee_scenario_ids_push(list: *mut EeScenarioObjectUnits, id: c_ulong) {
    // SAFETY: the caller's contract
    unsafe { (*list).push(id) };
}

/// A trigger's condition entries (`std::vector<EESMTConditionWrapper*>` until scenario/RTS round 4): a Rust-owned
/// array of boxed entries (an entry's address stays the same while the editor holds it).
#[repr(C)]
#[derive(Debug)]
pub struct EeScenarioConditionEntries {
    pub mData: *mut *mut EeScenarioTConditionWrapper,
    pub mCount: usize,
    pub mCapacity: usize,
}

impl RawArray for EeScenarioConditionEntries {
    type T = *mut EeScenarioTConditionWrapper;
    fn parts(&mut self) -> (&mut *mut Self::T, &mut usize, &mut usize) {
        (&mut self.mData, &mut self.mCount, &mut self.mCapacity)
    }
    fn data(&self) -> (*mut Self::T, usize) {
        (self.mData, self.mCount)
    }
}

/// A trigger's effect entries (`std::vector<EESMTEffectWrapper*>` until scenario/RTS round 4), as the conditions'.
#[repr(C)]
#[derive(Debug)]
pub struct EeScenarioEffectEntries {
    pub mData: *mut *mut EeScenarioTEffectWrapper,
    pub mCount: usize,
    pub mCapacity: usize,
}

impl RawArray for EeScenarioEffectEntries {
    type T = *mut EeScenarioTEffectWrapper;
    fn parts(&mut self) -> (&mut *mut Self::T, &mut usize, &mut usize) {
        (&mut self.mData, &mut self.mCount, &mut self.mCapacity)
    }
    fn data(&self) -> (*mut Self::T, usize) {
        (self.mData, self.mCount)
    }
}

/// One trigger of the scenario (`EESMTrigger`): its numbers, its name and text, and its condition and effect entries
/// (trigger_members.rs works on them).
#[repr(C)]
#[derive(Debug)]
pub struct EESMTrigger {
    pub mFields: EeScenarioTriggerFields,
    pub mName: EeUWideStringObj,
    pub mText: EeUWideStringObj,
    pub mConditions: EeScenarioConditionEntries,
    pub mEffects: EeScenarioEffectEntries,
}

impl EESMTrigger {
    /// The constructor's: an enabled, non-looping trigger with one empty condition entry and one empty effect entry
    /// (trigger_members.rs `construct`).
    pub fn boxed() -> *mut EESMTrigger {
        let t = Box::into_raw(Box::new(EESMTrigger {
            mFields: EeScenarioTriggerFields::default(),
            mName: wide(),
            mText: wide(),
            mConditions: EeScenarioConditionEntries { mData: std::ptr::null_mut(), mCount: 0, mCapacity: 0 },
            mEffects: EeScenarioEffectEntries { mData: std::ptr::null_mut(), mCount: 0, mCapacity: 0 },
        }));
        crate::scenario::trigger_members::construct(&mut crate::scenario::trigger_members::game, t as usize as i64);
        t
    }
    /// The strings in the save's order (name, text).
    pub fn strings(&mut self) -> Vec<*mut c_void> {
        [&mut self.mName, &mut self.mText].map(|s| s as *mut EeUWideStringObj as *mut c_void).to_vec()
    }
    /// # Safety
    /// As [`EESMCondition::delete`].
    unsafe fn delete(p: *mut EESMTrigger) {
        // every entry freed, the last first (the destructor's)
        crate::scenario::trigger_members::destroy(&mut crate::scenario::trigger_members::game, p as usize as i64);
        // SAFETY: the caller's contract
        let mut b = unsafe { Box::from_raw(p) };
        // SAFETY: the record's own strings, freed once
        unsafe {
            b.mName.free();
            b.mText.free();
        }
        b.mConditions.free();
        b.mEffects.free();
    }
}

/// `IDS_NONE` (Language.rc "<NONE>"): a new object's name.
const IDS_NONE: u16 = 13001;

/// One scenario object (`EESMObject`; the original's sizeof 0x84): its numbers (the filters, the parent, the id
/// `mL64`), its name and its unit ids.
#[repr(C)]
#[derive(Debug)]
pub struct EESMObject {
    pub mFields: EeScenarioObjectFields,
    /// the object's name (the constructor's: the language's "<NONE>")
    pub mName: EeUWideStringObj,
    /// the unit ids (Load reads them as unsigned long)
    pub mUnits: EeScenarioObjectUnits,
}

impl EESMObject {
    /// The constructor's: named None, picks units on the map, owned by and selected by player 7, no filters
    /// (fields.rs [`object_defaults`]).
    pub fn boxed() -> *mut EESMObject {
        let name = ee_base::util::strings::resource_string_for_get(IDS_NONE).unwrap_or_default();
        Box::into_raw(Box::new(EESMObject {
            mFields: object_defaults(),
            mName: EeUWideStringObj::from_bytes(&name),
            mUnits: EeScenarioObjectUnits { mData: std::ptr::null_mut(), mCount: 0, mCapacity: 0 },
        }))
    }
    /// The name's slot (the save's one string).
    pub fn strings(&mut self) -> Vec<*mut c_void> {
        vec![&mut self.mName as *mut EeUWideStringObj as *mut c_void]
    }
    /// # Safety
    /// As [`EESMCondition::delete`].
    unsafe fn delete(p: *mut EESMObject) {
        // SAFETY: the caller's contract
        let mut b = unsafe { Box::from_raw(p) };
        // SAFETY: the record's own string, freed once
        unsafe { b.mName.free() };
        b.mUnits.free();
    }
}

/// One dialog message of the scenario (`EESMDialogMessage`; the original's 0x40-byte element of the manager's
/// `mMessages`): its numbers (scroll speed, unit type, duration, unit id, cinematic flag), its text and its sound.
#[repr(C)]
#[derive(Debug)]
pub struct EESMDialogMessage {
    pub mFields: EeScenarioMessageFields,
    pub mText: EeUWideStringObj,
    pub mSound: EeUWideStringObj,
}

impl EESMDialogMessage {
    /// The constructor's: no unit or duration, no camera move (scroll speed -1), not for a cinematic.
    pub fn new() -> EESMDialogMessage {
        EESMDialogMessage { mFields: EeScenarioMessageFields::default(), mText: wide(), mSound: wide() }
    }
    /// The copy constructor's (member-wise: the strings copied).
    pub fn clone_of(&self) -> EESMDialogMessage {
        // SAFETY: the message's live strings
        let copy = |s: &EeUWideStringObj| EeUWideStringObj { rec: unsafe { ee_uwstring_new_copy(s.rec) } };
        EESMDialogMessage { mFields: self.mFields, mText: copy(&self.mText), mSound: copy(&self.mSound) }
    }
    /// The strings in the save's order (text, sound).
    pub fn strings(&mut self) -> Vec<*mut c_void> {
        [&mut self.mText, &mut self.mSound].map(|s| s as *mut EeUWideStringObj as *mut c_void).to_vec()
    }
    /// The destructor's: the strings freed (the record itself is its owner's).
    ///
    /// # Safety
    /// The strings are live and not used again.
    pub unsafe fn destroy(&mut self) {
        // SAFETY: the caller's contract
        unsafe {
            self.mText.free();
            self.mSound.free();
        }
    }
}

impl Default for EESMDialogMessage {
    fn default() -> Self {
        Self::new()
    }
}

/// `new EESMDialogMessage(*m)` (the UI's posted copy, freed by [`ee_scenario_message_free`]).
///
/// # Safety
/// `m` is a live message.
#[no_mangle]
pub unsafe extern "C" fn ee_scenario_message_clone(m: *const EESMDialogMessage) -> *mut EESMDialogMessage {
    // SAFETY: the caller's contract
    Box::into_raw(Box::new(unsafe { (*m).clone_of() }))
}

/// `delete m` of a message [`ee_scenario_message_clone`] made (NULL: nothing).
///
/// # Safety
/// `m` is NULL or such a message, not used again.
#[no_mangle]
pub unsafe extern "C" fn ee_scenario_message_free(m: *mut EESMDialogMessage) {
    if m.is_null() {
        return;
    }
    // SAFETY: the caller's contract
    unsafe {
        let mut b = Box::from_raw(m);
        b.destroy();
    }
}

/// The manager's dialog messages (`std::vector<EESMDialogMessage>` until scenario/RTS round 4), by value: a
/// Rust-owned array (zeroed by the manager's constructor, freed by [`ee_scenario_messages_free`]).
#[repr(C)]
#[derive(Debug)]
pub struct EeScenarioMessages {
    pub mData: *mut EESMDialogMessage,
    pub mCount: usize,
    pub mCapacity: usize,
}

impl EeScenarioMessages {
    /// `f` on the messages as a `Vec` (its storage kept or handed back; the elements are moved, never dropped).
    pub fn with<R>(&mut self, f: impl FnOnce(&mut Vec<EESMDialogMessage>) -> R) -> R {
        let mut v = if self.mData.is_null() || self.mCapacity == 0 {
            Vec::new()
        } else {
            // SAFETY: the parts of a Vec this function made
            unsafe { Vec::from_raw_parts(self.mData, self.mCount, self.mCapacity) }
        };
        let r = f(&mut v);
        let mut v = std::mem::ManuallyDrop::new(v);
        self.mCapacity = v.capacity();
        self.mCount = v.len();
        self.mData = if self.mCapacity == 0 { std::ptr::null_mut() } else { v.as_mut_ptr() };
        r
    }
    /// The messages.
    pub fn as_mut_slice(&mut self) -> &mut [EESMDialogMessage] {
        if self.mData.is_null() || self.mCount == 0 {
            return &mut [];
        }
        // SAFETY: `mCount` live messages at `mData`
        unsafe { std::slice::from_raw_parts_mut(self.mData, self.mCount) }
    }
    /// `resize(n)`: new messages default, the dropped ones destroyed.
    pub fn resize(&mut self, n: usize) {
        self.with(|v| {
            for mut m in v.drain(n.min(v.len())..) {
                // SAFETY: a message leaving the array
                unsafe { m.destroy() };
            }
            v.resize_with(n, EESMDialogMessage::new);
        });
    }
    /// `erase(begin() + i)`.
    pub fn erase(&mut self, i: usize) {
        let mut m = self.with(|v| v.remove(i));
        // SAFETY: the message left the array
        unsafe { m.destroy() };
    }
    /// `push_back(m)` (a copy).
    pub fn push_copy(&mut self, m: &EESMDialogMessage) {
        let copy = m.clone_of();
        self.with(|v| v.push(copy));
    }
}

/// The manager's destructor's: every message destroyed, the storage freed.
///
/// # Safety
/// `m` is the manager's live array.
#[no_mangle]
pub unsafe extern "C" fn ee_scenario_messages_free(m: *mut EeScenarioMessages) {
    // SAFETY: the caller's contract
    unsafe { (*m).resize(0) };
    // SAFETY: as above
    unsafe { (*m).with(|v| *v = Vec::new()) };
}

/// The manager's unit classes whose media the scenario loaded (`std::vector<EESMUnitClassMedia>` until scenario/RTS
/// round 4): a Rust-owned array.
#[repr(C)]
#[derive(Debug)]
pub struct EeScenarioMediaList {
    pub mData: *mut EeScenarioUnitClassMedia,
    pub mCount: usize,
    pub mCapacity: usize,
}

impl RawArray for EeScenarioMediaList {
    type T = EeScenarioUnitClassMedia;
    fn parts(&mut self) -> (&mut *mut Self::T, &mut usize, &mut usize) {
        (&mut self.mData, &mut self.mCount, &mut self.mCapacity)
    }
    fn data(&self) -> (*mut Self::T, usize) {
        (self.mData, self.mCount)
    }
}

/// A list of strings (`std::vector<UWideString>` until scenario/RTS round 4): a Rust-owned array of Rust-made
/// string handles.
#[repr(C)]
#[derive(Debug)]
pub struct EeScenarioStrings {
    pub mData: *mut EeUWideStringObj,
    pub mCount: usize,
    pub mCapacity: usize,
}

impl EeScenarioStrings {
    /// `f` on the strings as a `Vec` (its storage kept or handed back; the handles are moved, never dropped).
    fn with<R>(&mut self, f: impl FnOnce(&mut Vec<EeUWideStringObj>) -> R) -> R {
        let mut v = if self.mData.is_null() || self.mCapacity == 0 {
            Vec::new()
        } else {
            // SAFETY: the parts of a Vec this function made
            unsafe { Vec::from_raw_parts(self.mData, self.mCount, self.mCapacity) }
        };
        let r = f(&mut v);
        let mut v = std::mem::ManuallyDrop::new(v);
        self.mCapacity = v.capacity();
        self.mCount = v.len();
        self.mData = if self.mCapacity == 0 { std::ptr::null_mut() } else { v.as_mut_ptr() };
        r
    }
    /// The strings.
    pub fn as_slice(&self) -> &[EeUWideStringObj] {
        if self.mData.is_null() || self.mCount == 0 {
            return &[];
        }
        // SAFETY: `mCount` live handles at `mData`
        unsafe { std::slice::from_raw_parts(self.mData, self.mCount) }
    }
    /// `push_back(UWideString(text))`.
    pub fn push(&mut self, text: &[u8]) {
        let s = EeUWideStringObj::from_bytes(text);
        self.with(|v| v.push(s));
    }
    /// `clear()` (every string freed; the storage kept).
    pub fn clear(&mut self) {
        self.with(|v| {
            for mut s in v.drain(..) {
                // SAFETY: a handle leaving the list, freed once
                unsafe { s.free() };
            }
        });
    }
    /// The strings and the storage freed.
    pub fn free(&mut self) {
        self.clear();
        self.with(|v| *v = Vec::new());
    }
}

/// `list.push_back(UWideString(text))`.
///
/// # Safety
/// `list` is a live list, `text` a C string.
#[no_mangle]
pub unsafe extern "C" fn ee_scenario_strings_push_text(list: *mut EeScenarioStrings, text: *const std::ffi::c_char) {
    // SAFETY: the caller's contract
    unsafe { (*list).push(std::ffi::CStr::from_ptr(text).to_bytes()) };
}

/// `list.clear()`.
///
/// # Safety
/// `list` is a live list.
#[no_mangle]
pub unsafe extern "C" fn ee_scenario_strings_clear(list: *mut EeScenarioStrings) {
    // SAFETY: the caller's contract
    unsafe { (*list).clear() };
}

/// The scenario manager's strings and lists (were `EEScenarioManager`'s members until scenario/RTS round 4): the
/// export file name and the last chat line (C++-made `UWideString`s: the manager's member constructs and destroys
/// them), the unit classes whose media `Prepare` loaded, the trigger text import's errors (Rust arrays, freed by
/// [`ee_scenario_manager_data_free`]).
#[repr(C)]
#[derive(Debug)]
pub struct EeScenarioManagerData {
    /// the editor's trigger text file name (the manager's save, string 0)
    pub mExportFileName: EeUWideStringObj,
    /// the last chat line (the Chat Contains condition's; the manager's save, string 1)
    pub mLastChatText: EeUWideStringObj,
    pub mUnitClassMedia: EeScenarioMediaList,
    pub mImportErrors: EeScenarioStrings,
}

/// The manager's destructor's: the two arrays freed (the strings are the C++ member's).
///
/// # Safety
/// `d` is the manager's live record.
#[no_mangle]
pub unsafe extern "C" fn ee_scenario_manager_data_free(d: *mut EeScenarioManagerData) {
    // SAFETY: the caller's contract
    unsafe {
        (*d).mUnitClassMedia.free();
        (*d).mImportErrors.free();
    }
}

/// A scenario's seven media strings (`EESMMediaStrings`, ee/EESMMediaStrings.h until scenario/RTS round 5; the
/// original's sizeof 0x8c, at `EEPSaveGameHeader` +0x438): C++-made `UWideString`s (the owning class's member
/// constructs, copies and destroys them), read in place by the scenario manager, the save game header, the
/// scenario briefing form and the editor's instructions tab.
#[repr(C)]
#[derive(Debug)]
pub struct EESMMediaStrings {
    pub mAftermath: EeUWideStringObj,
    pub mHints: EeUWideStringObj,
    pub mHistory: EeUWideStringObj,
    pub mMovieFile: EeUWideStringObj,
    pub mSoundFile: EeUWideStringObj,
    pub mInstructions: EeUWideStringObj,
    pub mMapFile: EeUWideStringObj,
}

impl EESMMediaStrings {
    /// String `k` in the save's order (aftermath, hints, history, movie, sound, instructions, map: the original's
    /// `sStrings`; past the end: the map).
    pub fn string(&mut self, k: usize) -> &mut EeUWideStringObj {
        match k {
            0 => &mut self.mAftermath,
            1 => &mut self.mHints,
            2 => &mut self.mHistory,
            3 => &mut self.mMovieFile,
            4 => &mut self.mSoundFile,
            5 => &mut self.mInstructions,
            _ => &mut self.mMapFile,
        }
    }
    /// The trigger text file's section `k` (the original's `GetSection`: 0 the hints, 1 the aftermath, 2 the
    /// history, else the instructions).
    pub fn section(&mut self, k: usize) -> &mut EeUWideStringObj {
        match k {
            0 => &mut self.mHints,
            1 => &mut self.mAftermath,
            2 => &mut self.mHistory,
            _ => &mut self.mInstructions,
        }
    }
}

/// `m->GetSection(k)`: the address of the media strings' section `k` (a `UWideString`).
///
/// # Safety
/// `m` is live media strings.
#[no_mangle]
pub unsafe extern "C" fn ee_scenario_media_section(m: *mut EESMMediaStrings, k: c_ulong) -> *mut c_void {
    // SAFETY: the caller's contract
    unsafe { (*m).section(k as usize) as *mut EeUWideStringObj as *mut c_void }
}

/// The element at `p` as its record (`T` the list's), borrowed until the next call that may free it.
///
/// # Safety
/// `p` is a live element of the record `T`.
pub unsafe fn of<'a, T>(p: *mut c_void) -> &'a mut T {
    // SAFETY: the caller's contract
    unsafe { &mut *(p as *mut T) }
}

/// Whether `kind` names a list of elements (`EE_SCENARIO_LIST_*`: every element is a Rust record).
pub fn is_record(kind: u32) -> bool {
    matches!(
        kind,
        EE_SCENARIO_LIST_TRIGGERS
            | EE_SCENARIO_LIST_CONDITIONS
            | EE_SCENARIO_LIST_AREAS
            | EE_SCENARIO_LIST_OBJECTS
            | EE_SCENARIO_LIST_EFFECTS
            | EE_SCENARIO_LIST_PENDING
    )
}

/// A new element of list `kind` (a Rust record kind: [`is_record`]).
pub fn new(kind: u32) -> *mut c_void {
    match kind {
        EE_SCENARIO_LIST_CONDITIONS => EESMCondition::boxed() as *mut c_void,
        EE_SCENARIO_LIST_AREAS => EESMArea::boxed() as *mut c_void,
        EE_SCENARIO_LIST_OBJECTS => EESMObject::boxed() as *mut c_void,
        EE_SCENARIO_LIST_EFFECTS | EE_SCENARIO_LIST_PENDING => EESMEffect::boxed() as *mut c_void,
        EE_SCENARIO_LIST_TRIGGERS => EESMTrigger::boxed() as *mut c_void,
        _ => std::ptr::null_mut(),
    }
}

/// Frees the element `p` of list `kind` (NULL: nothing).
///
/// # Safety
/// `p` is NULL or an element [`new`] made for `kind`, not used again.
pub unsafe fn free(kind: u32, p: *mut c_void) {
    if p.is_null() {
        return;
    }
    // SAFETY: the caller's contract
    unsafe {
        match kind {
            EE_SCENARIO_LIST_CONDITIONS => EESMCondition::delete(p as *mut EESMCondition),
            EE_SCENARIO_LIST_AREAS => EESMArea::delete(p as *mut EESMArea),
            EE_SCENARIO_LIST_OBJECTS => EESMObject::delete(p as *mut EESMObject),
            EE_SCENARIO_LIST_EFFECTS | EE_SCENARIO_LIST_PENDING => EESMEffect::delete(p as *mut EESMEffect),
            EE_SCENARIO_LIST_TRIGGERS => EESMTrigger::delete(p as *mut EESMTrigger),
            _ => {}
        }
    }
}

/// The element `p`'s name (`mName`).
///
/// # Safety
/// `p` is a live element of list `kind` (a record kind).
pub unsafe fn name<'a>(kind: u32, p: *mut c_void) -> &'a mut EeUWideStringObj {
    // SAFETY: the caller's contract
    unsafe {
        match kind {
            EE_SCENARIO_LIST_AREAS => &mut of::<EESMArea>(p).mName,
            EE_SCENARIO_LIST_OBJECTS => &mut of::<EESMObject>(p).mName,
            EE_SCENARIO_LIST_EFFECTS | EE_SCENARIO_LIST_PENDING => &mut of::<EESMEffect>(p).mName,
            EE_SCENARIO_LIST_TRIGGERS => &mut of::<EESMTrigger>(p).mName,
            _ => &mut of::<EESMCondition>(p).mName,
        }
    }
}

/// The element `p`'s id (`mID`).
///
/// # Safety
/// As [`name`].
pub unsafe fn id<'a>(kind: u32, p: *mut c_void) -> &'a mut c_ulong {
    // SAFETY: the caller's contract
    unsafe {
        match kind {
            EE_SCENARIO_LIST_AREAS => &mut of::<EESMArea>(p).mFields.mID,
            EE_SCENARIO_LIST_OBJECTS => &mut of::<EESMObject>(p).mFields.mL64,
            EE_SCENARIO_LIST_EFFECTS | EE_SCENARIO_LIST_PENDING => &mut of::<EESMEffect>(p).mFields.mID,
            EE_SCENARIO_LIST_TRIGGERS => &mut of::<EESMTrigger>(p).mFields.mID,
            _ => &mut of::<EESMCondition>(p).mFields.mID,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_condition_starts_with_the_defaults_and_empty_strings() {
        let p = new(EE_SCENARIO_LIST_CONDITIONS);
        // SAFETY: the condition just made
        unsafe {
            let c = of::<EESMCondition>(p);
            assert_eq!(c.mFields, condition_defaults());
            assert!(c.mName.bytes().is_empty() && c.mChatText.bytes().is_empty());
            *id(EE_SCENARIO_LIST_CONDITIONS, p) = 7;
            assert_eq!(c.mFields.mID, 7);
            free(EE_SCENARIO_LIST_CONDITIONS, p);
        }
    }

    #[test]
    fn an_area_starts_unset_and_frees_its_tiles() {
        let p = new(EE_SCENARIO_LIST_AREAS);
        // SAFETY: the area just made
        unsafe {
            let a = of::<EESMArea>(p);
            assert_eq!(a.mFields, EeScenarioAreaFields::defaults());
            a.mTiles.push(EeScenarioAreaPoint { mX: 3, mY: 4 });
            assert_eq!(a.mTiles.as_slice(), [EeScenarioAreaPoint { mX: 3, mY: 4 }]);
            free(EE_SCENARIO_LIST_AREAS, p);
        }
    }

    #[test]
    fn an_object_is_named_none_and_frees_its_units() {
        let p = new(EE_SCENARIO_LIST_OBJECTS);
        // SAFETY: the object just made
        unsafe {
            let o = of::<EESMObject>(p);
            assert_eq!(o.mFields, object_defaults());
            assert_eq!(o.mName.bytes(), b"<NONE>");
            o.mUnits.push(5);
            *id(EE_SCENARIO_LIST_OBJECTS, p) = 9;
            assert_eq!((o.mUnits.as_slice(), o.mFields.mL64), (&[5 as c_ulong][..], 9));
            free(EE_SCENARIO_LIST_OBJECTS, p);
        }
    }

    #[test]
    fn an_effect_resets_copies_and_frees() {
        let p = new(EE_SCENARIO_LIST_EFFECTS);
        let q = new(EE_SCENARIO_LIST_PENDING);
        // SAFETY: the effects just made
        unsafe {
            let e = of::<EESMEffect>(p);
            assert_eq!(e.mFields, effect_defaults());
            assert!(e.mName.bytes().is_empty() && e.mObjects.is_empty());
            ee_uwstring_assign_text(e.mFileName.rec, c"boom.wav".as_ptr());
            e.mFields.mObject = 3;
            ee_scenario_ids_push(&mut e.mObjects, 4);
            EESMEffect::copy(q as *mut EESMEffect, p as *const EESMEffect);
            EESMEffect::copy(q as *mut EESMEffect, q as *const EESMEffect);
            let c = of::<EESMEffect>(q);
            assert_eq!((c.mFileName.bytes(), c.mFields.mObject), (&b"boom.wav"[..], 3));
            assert_eq!(c.mObjects.as_slice(), [4 as c_ulong]);
            *id(EE_SCENARIO_LIST_PENDING, q) = 6;
            assert_eq!(c.mFields.mID, 6);
            free(EE_SCENARIO_LIST_EFFECTS, p);
            free(EE_SCENARIO_LIST_PENDING, q);
        }
    }

    #[test]
    fn a_trigger_starts_with_one_entry_of_each_and_copies() {
        use crate::scenario::trigger_members::{member, EE_SCENARIO_TRM_COPY, EE_SCENARIO_TRM_SET_OPERATOR};
        let p = new(EE_SCENARIO_LIST_TRIGGERS);
        let q = new(EE_SCENARIO_LIST_TRIGGERS);
        // SAFETY: the triggers just made
        unsafe {
            let t = of::<EESMTrigger>(p);
            assert!(t.mFields.mIsOn && !t.mFields.mIsLooping && t.mFields.mID == 0);
            assert_eq!((t.mConditions.len(), t.mEffects.len()), (1, 1));
            assert_eq!(*t.mConditions.as_slice()[0], EeScenarioTConditionWrapper::default());
            // an operator on the last effect entry appends one
            let g = &mut crate::scenario::trigger_members::game;
            member(g, p as usize as i64, EE_SCENARIO_TRM_SET_OPERATOR, 1, 0, 1, 0);
            assert_eq!(t.mEffects.len(), 2);
            ee_uwstring_assign_text(t.mName.rec, c"Start".as_ptr());
            *id(EE_SCENARIO_LIST_TRIGGERS, p) = 5;
            member(g, q as usize as i64, EE_SCENARIO_TRM_COPY, 0, p as usize as i64, 0, 0);
            let c = of::<EESMTrigger>(q);
            assert_eq!((c.mName.bytes(), c.mFields.mID, c.mEffects.len()), (&b"Start"[..], 5, 2));
            assert_eq!((*c.mEffects.as_slice()[0]).mOperator, 1);
            free(EE_SCENARIO_LIST_TRIGGERS, p);
            free(EE_SCENARIO_LIST_TRIGGERS, q);
        }
    }

    #[test]
    fn the_manager_s_lists_grow_and_free() {
        let mut d = EeScenarioManagerData {
            mExportFileName: wide(),
            mLastChatText: wide(),
            mUnitClassMedia: EeScenarioMediaList { mData: std::ptr::null_mut(), mCount: 0, mCapacity: 0 },
            mImportErrors: EeScenarioStrings { mData: std::ptr::null_mut(), mCount: 0, mCapacity: 0 },
        };
        d.mImportErrors.push(b"bad line");
        d.mUnitClassMedia.push(EeScenarioUnitClassMedia { mPlayer: 2, mUnitClass: 7 });
        assert_eq!(d.mImportErrors.as_slice()[0].bytes(), b"bad line");
        d.mImportErrors.clear();
        assert_eq!((d.mImportErrors.mCount, d.mUnitClassMedia.len()), (0, 1));
        // SAFETY: the record's own arrays and strings, freed once
        unsafe {
            ee_scenario_manager_data_free(&mut d);
            d.mExportFileName.free();
            d.mLastChatText.free();
        }
        assert!(d.mUnitClassMedia.mData.is_null() && d.mImportErrors.mData.is_null());
    }

    #[test]
    fn the_messages_grow_copy_erase_and_free() {
        let mut list = EeScenarioMessages { mData: std::ptr::null_mut(), mCount: 0, mCapacity: 0 };
        list.resize(2);
        list.as_mut_slice()[1].mFields.mUnitID = 4;
        let second = list.as_mut_slice()[1].clone_of();
        list.push_copy(&second);
        list.erase(0);
        let ids: Vec<_> = list.as_mut_slice().iter().map(|m| (m.mFields.mUnitID, m.mFields.mScrollSpeed)).collect();
        assert_eq!(ids, [(4, -1), (4, -1)]);
        // SAFETY: the copy and the array, freed once
        unsafe {
            ee_scenario_message_free(Box::into_raw(Box::new(second)));
            ee_scenario_messages_free(&mut list);
        }
        assert!(list.mData.is_null() && list.mCount == 0);
    }
}
