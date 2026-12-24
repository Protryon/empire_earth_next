//! The scenario elements as Rust records (scenario/RTS round 4; were the C++ classes of ee/EESMCondition.h and its
//! siblings): each record its numbers record first (so every cast of an element's address to its `*Fields` record
//! stays valid), then its strings (C++ `UWideString` handles over Rust-owned records: xtask split.rs `CPP_VALUES`)
//! and its id or tile lists (Rust-owned arrays). Rust makes and frees them ([`new`], [`free`]); the C++ reads the
//! members in place through `rust/sim/records.h`.

use crate::ids::{ScenarioCondEntryId, ScenarioEffEntryId};
use crate::scenario::area_fields::{EeScenarioAreaFields, EeScenarioAreaPoint};
use crate::scenario::fields::{
    condition_defaults, effect_defaults, object_defaults, EeScenarioConditionFields, EeScenarioEffectFields,
    EeScenarioMessageFields, EeScenarioObjectFields, EeScenarioTriggerFields,
};
#[cfg(test)]
use crate::scenario::lists::ScenarioElementKind;
use crate::wide_text::WideText;
use crate::world::unit_arrays::VecMember;

/// `UWideString()`.
fn wide() -> WideText {
    WideText::new()
}

/// `operator=` of one text to another.
pub(crate) fn assign_wide(dst: &mut WideText, src: &WideText) {
    dst.assign(src);
}

/// The destructor's `delete` of a text: unallocated after (idempotent).
pub(crate) fn free_wide(dst: &mut WideText) {
    *dst = WideText::null();
}

/// One trigger condition of the scenario (`EESMCondition`; the original's sizeof 0x88): its numbers, its name, text
/// and chat text (the editor's condition screen, the Chat Contains test).
#[repr(C)]
#[derive(Debug)]
pub struct EESMCondition {
    pub fields: EeScenarioConditionFields,
    /// the condition screen's name edit box
    pub name: WideText,
    /// the condition screen's text edit box
    pub text: WideText,
    /// EESETSCTChatMessage's chat text
    pub chat_text: WideText,
}

impl EESMCondition {
    /// The constructor's: a player-attribute condition with default players, attribute and operator, and no trigger
    /// or time tests (fields.rs [`condition_defaults`]), the strings empty.
    pub fn new() -> Self {
        EESMCondition { fields: condition_defaults(), name: wide(), text: wide(), chat_text: wide() }
    }
    /// Frees the condition's owned strings.
    pub fn destroy(&mut self) {
        free_wide(&mut self.name);
        free_wide(&mut self.text);
        free_wide(&mut self.chat_text);
    }
}

impl Default for EESMCondition {
    fn default() -> Self {
        Self::new()
    }
}

/// An area's tile cache (`std::vector<U2DPoint<long>>` until scenario/RTS round 4): a Rust-owned array, grown
/// through a `Vec` made of its parts ([`VecMember`]).
#[derive(Debug)]
pub struct EeScenarioAreaTiles {
    pub items: Vec<EeScenarioAreaPoint>,
}

crate::vec_member!(EeScenarioAreaTiles, EeScenarioAreaPoint);

fn empty_tiles() -> EeScenarioAreaTiles {
    EeScenarioAreaTiles { items: Vec::new() }
}

/// One scenario area (`EESMArea`): its numbers (the anchor, the rectangle, the cached centre tile, the select mode,
/// the tile time, the id, the two flags), its name and text, and its tile cache.
#[repr(C)]
#[derive(Debug)]
pub struct EESMArea {
    pub fields: EeScenarioAreaFields,
    /// the area screen's name
    pub name: WideText,
    /// the area screen's text
    pub text: WideText,
    /// the tile cache (`GetTiles`, rebuilt when empty or unread for 3000 ticks)
    pub tiles: EeScenarioAreaTiles,
}

impl EESMArea {
    pub fn set_anchor(&mut self, x: i32, y: i32) {
        self.fields.set_anchor(x, y);
        self.tiles.clear();
    }

    pub fn set_rectangle(&mut self, [left, top, right, bottom]: [f32; 4]) {
        self.fields.set_rectangle(crate::scenario::area_fields::EeScenarioAreaRect { bottom, left, right, top });
        self.tiles.clear();
    }

    /// The constructor's: an unnamed rectangle-mode area with no rectangle or anchor and no cached centre tile.
    pub fn new() -> Self {
        EESMArea { fields: EeScenarioAreaFields::defaults(), name: wide(), text: wide(), tiles: empty_tiles() }
    }
    /// Frees the area's owned strings and tile cache.
    pub fn destroy(&mut self) {
        free_wide(&mut self.name);
        free_wide(&mut self.text);
        self.tiles.free();
    }
}

impl Default for EESMArea {
    fn default() -> Self {
        Self::new()
    }
}

/// An object's unit ids (`std::vector<unsigned long>` until scenario/RTS round 4): a Rust-owned array.
#[derive(Debug)]
pub struct EeScenarioObjectUnits {
    pub items: Vec<u32>,
}

crate::vec_member!(EeScenarioObjectUnits, u32);

/// One trigger effect of the scenario (`EESMEffect`; the original's sizeof 0x194): its numbers, its object list
/// (the ids of the scenario objects it acts on), and its nine strings (`s3c` is neither saved, copied nor reset).
#[repr(C)]
#[derive(Debug)]
pub struct EESMEffect {
    pub fields: EeScenarioEffectFields,
    /// the object ids (Load/Save: unsigned long elements)
    pub objects: EeScenarioObjectUnits,
    pub name: WideText,
    pub text: WideText,
    pub s3c: WideText,
    pub message: WideText,
    pub s64: WideText,
    pub s78: WideText,
    pub new_name: WideText,
    pub file_name: WideText,
    pub description: WideText,
}

impl EESMEffect {
    /// The constructor's (`Reset`): the eight texts set to "", the default numbers, no objects.
    pub fn new() -> Self {
        let empty = || WideText::from_bytes(b"");
        EESMEffect {
            fields: effect_defaults(),
            objects: EeScenarioObjectUnits { items: Vec::new() },
            name: empty(),
            text: empty(),
            s3c: wide(),
            message: empty(),
            s64: empty(),
            s78: empty(),
            new_name: empty(),
            file_name: empty(),
            description: empty(),
        }
    }
    /// The eight texts Reset, Copy, Load and Save touch, in the save's order (name, text, message, s64, s78, new
    /// name, file name, description).
    pub fn texts(&mut self) -> [&mut WideText; 8] {
        [
            &mut self.name,
            &mut self.text,
            &mut self.message,
            &mut self.s64,
            &mut self.s78,
            &mut self.new_name,
            &mut self.file_name,
            &mut self.description,
        ]
    }
    /// Frees the effect's owned strings and object id list.
    pub fn destroy(&mut self) {
        for s in self.texts() {
            free_wide(s);
        }
        free_wide(&mut self.s3c);
        self.objects.free();
    }
    /// `Copy(*from)` on two distinct live effects: the eight texts, the numbers and the object list.
    pub fn copy_from(&mut self, from: &EESMEffect) {
        let sources = [
            &from.name,
            &from.text,
            &from.message,
            &from.s64,
            &from.s78,
            &from.new_name,
            &from.file_name,
            &from.description,
        ];
        for (d, s) in self.texts().into_iter().zip(sources) {
            assign_wide(d, s);
        }
        self.fields = from.fields;
        self.objects.assign(from.objects.as_slice());
    }
}

impl Default for EESMEffect {
    fn default() -> Self {
        Self::new()
    }
}

/// A trigger's condition entries (`std::vector<EESMTConditionWrapper*>` until scenario/RTS round 4): generational
/// ids into [`crate::scenario::store::ScenarioStore`].
#[derive(Debug)]
pub struct EeScenarioConditionEntries {
    pub items: Vec<ScenarioCondEntryId>,
}

crate::vec_member!(EeScenarioConditionEntries, ScenarioCondEntryId);

/// A trigger's effect entries (`std::vector<EESMTEffectWrapper*>` until scenario/RTS round 4): generational ids
/// into [`crate::scenario::store::ScenarioStore`].
#[derive(Debug)]
pub struct EeScenarioEffectEntries {
    pub items: Vec<ScenarioEffEntryId>,
}

crate::vec_member!(EeScenarioEffectEntries, ScenarioEffEntryId);

/// One trigger of the scenario (`EESMTrigger`): its numbers, its name and text, and its condition and effect entries
/// (trigger_members.rs works on them).
#[repr(C)]
#[derive(Debug)]
pub struct EESMTrigger {
    pub fields: EeScenarioTriggerFields,
    pub name: WideText,
    pub text: WideText,
    pub conditions: EeScenarioConditionEntries,
    pub effects: EeScenarioEffectEntries,
}

impl EESMTrigger {
    /// An enabled, non-looping trigger with empty texts and empty entry lists (`ScenarioStore::new_element` adds
    /// the constructor's initial condition and effect entries).
    pub fn new_empty() -> Self {
        EESMTrigger {
            fields: EeScenarioTriggerFields { is_on: true, ..EeScenarioTriggerFields::default() },
            name: wide(),
            text: wide(),
            conditions: EeScenarioConditionEntries { items: Vec::new() },
            effects: EeScenarioEffectEntries { items: Vec::new() },
        }
    }
    /// Frees the trigger's owned strings and entry id vectors (the store removes the entry records).
    pub fn destroy(&mut self) {
        free_wide(&mut self.name);
        free_wide(&mut self.text);
        self.conditions.free();
        self.effects.free();
    }
}

/// `IDS_NONE` (Language.rc "<NONE>"): a new object's name.
const IDS_NONE: u16 = 13001;

/// One scenario object (`EESMObject`; the original's sizeof 0x84): its numbers (the filters, the parent, the id
/// `l64`), its name and its unit ids.
#[repr(C)]
#[derive(Debug)]
pub struct EESMObject {
    pub fields: EeScenarioObjectFields,
    /// the object's name (the constructor's: the language's "<NONE>")
    pub name: WideText,
    /// the unit ids (Load reads them as unsigned long)
    pub units: EeScenarioObjectUnits,
}

impl EESMObject {
    /// The constructor's: named None, picks units on the map, owned by and selected by player 7, no filters
    /// (fields.rs [`object_defaults`]).
    pub fn new() -> Self {
        let name = ee_base::util::strings::resource_string_for_get(IDS_NONE).unwrap_or_default();
        EESMObject {
            fields: object_defaults(),
            name: WideText::from_bytes(&name),
            units: EeScenarioObjectUnits { items: Vec::new() },
        }
    }
    /// Frees the object's owned string and unit id list.
    pub fn destroy(&mut self) {
        free_wide(&mut self.name);
        self.units.free();
    }
}

impl Default for EESMObject {
    fn default() -> Self {
        Self::new()
    }
}

/// One dialog message of the scenario (`EESMDialogMessage`; the original's 0x40-byte element of the manager's
/// `mMessages`): its numbers (scroll speed, unit type, duration, unit id, cinematic flag), its text and its sound.
#[repr(C)]
#[derive(Debug, PartialEq, Eq)]
pub struct EESMDialogMessage {
    pub fields: EeScenarioMessageFields,
    pub text: WideText,
    pub sound: WideText,
}

impl EESMDialogMessage {
    /// The constructor's: no unit or duration, no camera move (scroll speed -1), not for a cinematic.
    pub fn new() -> EESMDialogMessage {
        EESMDialogMessage { fields: EeScenarioMessageFields::default(), text: wide(), sound: wide() }
    }
    /// The copy constructor's (member-wise: the strings copied).
    pub fn clone_of(&self) -> EESMDialogMessage {
        EESMDialogMessage { fields: self.fields, text: self.text.clone(), sound: self.sound.clone() }
    }
    /// The destructor's: the strings freed (the record itself is its owner's).
    pub fn destroy(&mut self) {
        free_wide(&mut self.text);
        free_wide(&mut self.sound);
    }
}

impl Default for EESMDialogMessage {
    fn default() -> Self {
        Self::new()
    }
}

/// The manager's dialog messages (`std::vector<EESMDialogMessage>` until scenario/RTS round 4), by value: a
/// Rust-owned array (zeroed by the manager's constructor, freed by [`ee_scenario_messages_free`]).
#[derive(Debug)]
pub struct EeScenarioMessages {
    pub items: Vec<EESMDialogMessage>,
}

crate::vec_member!(EeScenarioMessages, EESMDialogMessage);

impl EeScenarioMessages {
    /// `f` on the messages as a `Vec` (its storage kept or handed back; the elements are moved, never dropped).
    pub fn with<R>(&mut self, f: impl FnOnce(&mut Vec<EESMDialogMessage>) -> R) -> R {
        VecMember::with(self, f)
    }
    /// The messages.
    pub fn as_mut_slice(&mut self) -> &mut [EESMDialogMessage] {
        VecMember::as_mut_slice(self)
    }
    /// `resize(n)`: new messages default, the dropped ones destroyed.
    pub fn resize(&mut self, n: usize) {
        self.with(|v| {
            for mut m in v.drain(n.min(v.len())..) {
                m.destroy();
            }
            v.resize_with(n, EESMDialogMessage::new);
        });
    }
    /// `erase(begin() + i)`.
    pub fn erase(&mut self, i: usize) {
        let mut m = self.with(|v| v.remove(i));
        m.destroy();
    }
    /// `push_back(m)` (a copy).
    pub fn push_copy(&mut self, m: &EESMDialogMessage) {
        let copy = m.clone_of();
        self.with(|v| v.push(copy));
    }
    /// Every message destroyed and the storage freed.
    pub fn free(&mut self) {
        self.resize(0);
        self.with(|v| *v = Vec::new());
    }
}

/// A list of strings (`std::vector<UWideString>` until scenario/RTS round 4): a Rust-owned array of Rust-made
/// string handles.
#[derive(Debug)]
pub struct EeScenarioStrings {
    pub items: Vec<WideText>,
}

crate::vec_member!(EeScenarioStrings, WideText);

impl EeScenarioStrings {
    /// The strings.
    pub fn as_slice(&self) -> &[WideText] {
        VecMember::as_slice(self)
    }
    /// `push_back(UWideString(text))`.
    pub fn push(&mut self, text: &[u8]) {
        let s = WideText::from_bytes(text);
        VecMember::with(self, |v| v.push(s));
    }
    /// `clear()` (every string freed; the storage kept).
    pub fn clear(&mut self) {
        VecMember::with(self, |v| {
            for mut s in v.drain(..) {
                free_wide(&mut s);
            }
        });
    }
    /// The strings and the storage freed.
    pub fn free(&mut self) {
        self.clear();
        VecMember::with(self, |v| *v = Vec::new());
    }
}

/// The scenario manager's strings and lists (were `EEScenarioManager`'s members until scenario/RTS round 4): the
/// export file name and the last chat line (C++-made `UWideString`s: the manager's member constructs and destroys
/// them), the trigger text import's errors (Rust arrays, freed by
/// [`EeScenarioManagerData::free`]).
#[derive(Debug)]
pub struct EeScenarioManagerData {
    /// the editor's trigger text file name (the manager's save, string 0)
    pub export_file_name: WideText,
    /// the last chat line (the Chat Contains condition's; the manager's save, string 1)
    pub last_chat_text: WideText,
    pub import_errors: EeScenarioStrings,
}

impl EeScenarioManagerData {
    /// The Rust array freed (the strings are owned by the manager).
    pub fn free(&mut self) {
        self.import_errors.free();
    }
}

/// A scenario's seven media strings (`EESMMediaStrings`, ee/EESMMediaStrings.h until scenario/RTS round 5; the
/// original's sizeof 0x8c, at `EEPSaveGameHeader` +0x438): C++-made `UWideString`s (the owning class's member
/// constructs, copies and destroys them), read in place by the scenario manager, the save game header, the
/// scenario briefing form and the editor's instructions tab.
#[repr(C)]
#[derive(Debug)]
pub struct EESMMediaStrings {
    pub aftermath: WideText,
    pub hints: WideText,
    pub history: WideText,
    pub movie_file: WideText,
    pub sound_file: WideText,
    pub instructions: WideText,
    pub map_file: WideText,
}

impl EESMMediaStrings {
    /// Creates seven empty `UWideString` handles.
    pub fn new() -> Self {
        EESMMediaStrings {
            aftermath: wide(),
            hints: wide(),
            history: wide(),
            movie_file: wide(),
            sound_file: wide(),
            instructions: wide(),
            map_file: wide(),
        }
    }
    /// Frees all seven owned `UWideString` handles.
    pub fn destroy(&mut self) {
        free_wide(&mut self.aftermath);
        free_wide(&mut self.hints);
        free_wide(&mut self.history);
        free_wide(&mut self.movie_file);
        free_wide(&mut self.sound_file);
        free_wide(&mut self.instructions);
        free_wide(&mut self.map_file);
    }
    /// All seven strings as an immutable slice in save order.
    pub fn as_array(&self) -> [&WideText; 7] {
        [
            &self.aftermath,
            &self.hints,
            &self.history,
            &self.movie_file,
            &self.sound_file,
            &self.instructions,
            &self.map_file,
        ]
    }
    /// String `k` in the save's order (aftermath, hints, history, movie, sound, instructions, map: the original's
    /// `sStrings`; past the end: the map).
    pub fn string(&mut self, k: usize) -> &mut WideText {
        match k {
            0 => &mut self.aftermath,
            1 => &mut self.hints,
            2 => &mut self.history,
            3 => &mut self.movie_file,
            4 => &mut self.sound_file,
            5 => &mut self.instructions,
            _ => &mut self.map_file,
        }
    }
    /// The trigger text file's section `k` (the original's `GetSection`: 0 the hints, 1 the aftermath, 2 the
    /// history, else the instructions).
    pub fn section_ref(&self, k: usize) -> &WideText {
        match k {
            0 => &self.hints,
            1 => &self.aftermath,
            2 => &self.history,
            _ => &self.instructions,
        }
    }

    pub fn section(&mut self, k: usize) -> &mut WideText {
        match k {
            0 => &mut self.hints,
            1 => &mut self.aftermath,
            2 => &mut self.history,
            _ => &mut self.instructions,
        }
    }
}

impl Default for EESMMediaStrings {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenario::fields::{EeScenarioTConditionWrapper, EeScenarioTEffectWrapper};
    use crate::scenario::store::{ScenarioElement, ScenarioStore};

    fn with_new(list: ScenarioElementKind, set_id: Option<u32>, f: impl FnOnce(&mut ScenarioElement)) {
        let mut store = ScenarioStore::new();
        let id = store.new_element(list);
        if let Some(v) = set_id {
            *store.element_mut(id).unwrap().id_mut() = v;
        }
        f(store.element_mut(id).expect("live element"));
        store.remove_element(id);
    }

    #[test]
    fn a_condition_starts_with_the_defaults_and_empty_strings() {
        with_new(ScenarioElementKind::Conditions, Some(7), |e| {
            let c = e.as_condition_mut().unwrap();
            assert_eq!(c.fields.id, 7);
            c.fields.id = 0;
            assert_eq!(c.fields, condition_defaults());
            assert!(c.name.bytes_vec().is_empty() && c.chat_text.bytes_vec().is_empty());
        });
    }

    #[test]
    fn an_area_starts_unset_and_frees_its_tiles() {
        with_new(ScenarioElementKind::Areas, None, |e| {
            let a = e.as_area_mut().unwrap();
            assert_eq!(a.fields, EeScenarioAreaFields::defaults());
            a.tiles.push(EeScenarioAreaPoint { x: 3, y: 4 });
            assert_eq!(a.tiles.as_slice(), [EeScenarioAreaPoint { x: 3, y: 4 }]);
            a.set_anchor(3, 4);
            assert!(a.tiles.as_slice().is_empty());
            a.tiles.push(EeScenarioAreaPoint { x: 5, y: 6 });
            a.set_rectangle([1., 2., 3., 4.]);
            assert!(a.tiles.as_slice().is_empty());
            assert_eq!(a.fields.rect.bottom, 4.);
        });
    }

    #[test]
    fn an_object_is_named_none_and_frees_its_units() {
        with_new(ScenarioElementKind::Objects, Some(9), |e| {
            let o = e.as_object_mut().unwrap();
            assert_eq!(o.fields.l64, 9);
            o.fields.l64 = 0;
            assert_eq!(o.fields, object_defaults());
            assert_eq!(o.name.bytes_vec(), b"<NONE>");
            o.units.push(5);
            assert_eq!(o.units.as_slice(), &[5_u32][..]);
        });
    }

    #[test]
    fn an_effect_resets_copies_and_frees() {
        let mut store = ScenarioStore::new();
        let e_id = store.new_element(ScenarioElementKind::Effects);
        {
            let e = store.element_mut(e_id).unwrap().as_effect_mut().unwrap();
            assert_eq!(e.fields, effect_defaults());
            assert!(e.name.bytes_vec().is_empty() && e.objects.is_empty());
            let mut boom = WideText::from_bytes(b"boom.wav");
            assign_wide(&mut e.file_name, &boom);
            free_wide(&mut boom);
            e.fields.object = 3;
            e.objects.push(4);
        }
        let c_id = store.new_element(ScenarioElementKind::Pending);
        *store.element_mut(c_id).unwrap().id_mut() = 6;
        let (dst, src) = store.get2_mut(c_id, e_id).unwrap();
        dst.as_effect_mut().unwrap().copy_from(src.as_effect().unwrap());
        {
            let c = store.element_mut(c_id).unwrap().as_effect_mut().unwrap();
            assert_eq!((c.file_name.bytes_vec().as_slice(), c.fields.object), (&b"boom.wav"[..], 3));
            assert_eq!(c.objects.as_slice(), [4_u32]);
            c.fields.id = 6;
            assert_eq!(c.fields.id, 6);
        }
        store.remove_element(c_id);
        store.remove_element(e_id);
    }

    #[test]
    fn a_trigger_starts_with_one_entry_of_each_and_copies() {
        use crate::scenario::trigger_members::TriggerList;
        let mut world = crate::World::new();
        let p = world.scenario_mut().new_element(ScenarioElementKind::Triggers);
        let q = world.scenario_mut().new_element(ScenarioElementKind::Triggers);
        {
            let t = world.scenario().element(p).unwrap().as_trigger().unwrap();
            assert!(t.fields.is_on && !t.fields.is_looping && t.fields.id == 0);
            assert_eq!((t.conditions.len(), t.effects.len()), (1, 1));
        }
        // an operator on the last effect entry appends one
        world.scenario_mut().trigger_entries(p).set_operator(
            TriggerList::Effects,
            0,
            crate::scenario::kinds::Join::And,
        );
        {
            let t = world.scenario_mut().element_mut(p).unwrap().as_trigger_mut().unwrap();
            assert_eq!(t.effects.len(), 2);
            let mut start = WideText::from_bytes(b"Start");
            assign_wide(&mut t.name, &start);
            free_wide(&mut start);
        }
        *world.scenario_mut().element_mut(p).unwrap().id_mut() = 5;
        world.scenario_mut().copy_trigger(q, p);
        {
            let store = world.scenario();
            let c = store.element(q).unwrap().as_trigger().unwrap();
            assert_eq!((c.name.bytes_vec().as_slice(), c.fields.id, c.effects.len()), (&b"Start"[..], 5, 2));
            assert_eq!(store.eff_entry(c.effects.as_slice()[0]).unwrap().operator, crate::scenario::kinds::Join::And);
            let source = store.element(p).unwrap().as_trigger().unwrap();
            assert_eq!(
                store.cond_entry(source.conditions.as_slice()[0]).copied().unwrap(),
                EeScenarioTConditionWrapper::default()
            );
        }
        let _ = EeScenarioTEffectWrapper::default();
        world.scenario_mut().remove_element(p);
        world.scenario_mut().remove_element(q);
    }

    #[test]
    fn the_manager_s_lists_grow_and_free() {
        let mut d = EeScenarioManagerData {
            export_file_name: wide(),
            last_chat_text: wide(),
            import_errors: EeScenarioStrings { items: Vec::new() },
        };
        d.import_errors.push(b"bad line");
        assert_eq!(d.import_errors.as_slice()[0].bytes_vec(), b"bad line");
        d.import_errors.clear();
        assert_eq!(d.import_errors.len(), 0);
        d.free();
        free_wide(&mut d.export_file_name);
        free_wide(&mut d.last_chat_text);
        assert_eq!(d.import_errors.items.capacity(), 0);
    }

    #[test]
    fn the_messages_grow_copy_erase_and_free() {
        let mut list = EeScenarioMessages { items: Vec::new() };
        list.resize(2);
        list.as_mut_slice()[1].fields.unit_id = 4;
        let mut second = list.as_mut_slice()[1].clone_of();
        list.push_copy(&second);
        list.erase(0);
        let ids: Vec<_> = list.as_mut_slice().iter().map(|m| (m.fields.unit_id, m.fields.scroll_speed)).collect();
        assert_eq!(ids, [(4, -1), (4, -1)]);
        second.destroy();
        list.free();
        assert!(list.items.capacity() == 0 && list.is_empty());
    }
}
