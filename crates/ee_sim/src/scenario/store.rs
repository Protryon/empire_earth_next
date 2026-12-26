//! Scenario managers own dialog messages by value. The simulation keeps
//! elements and trigger wrappers in generational arenas. The UI receives
//! detached copies of dialogs and manages their lifetime independently.
//! Read the manager and its entries together using [`ScenarioLists`]. Never call the game while the store is borrowed.

use crate::wide_text::WideText;

use crate::arena::Arena;
use crate::ids::{ClassId, ScenarioCondEntryId, ScenarioEffEntryId, ScenarioElementId, ScenarioManagerId};
use crate::scenario::elements::{
    EESMArea, EESMCondition, EESMEffect, EESMMediaStrings, EESMObject, EESMTrigger, EeScenarioManagerData,
    EeScenarioMessages, EeScenarioStrings,
};
use crate::scenario::fields::{EeScenarioTConditionWrapper, EeScenarioTEffectWrapper};
use crate::scenario::lists::ScenarioElementKind;
use crate::scenario::manager::{EeScenarioLists, EeScenarioManagerFields, EeScenarioTimedQueue};
use crate::scenario::stream::SavedText;

/// One scenario element owned by [`ScenarioStore`].
#[derive(Debug)]
pub enum ScenarioElement {
    Trigger(EESMTrigger),
    Condition(EESMCondition),
    Area(EESMArea),
    Object(EESMObject),
    Effect(Box<EESMEffect>),
}

impl ScenarioElement {
    pub fn as_trigger(&self) -> Option<&EESMTrigger> {
        match self {
            Self::Trigger(t) => Some(t),
            _ => None,
        }
    }
    pub fn as_trigger_mut(&mut self) -> Option<&mut EESMTrigger> {
        match self {
            Self::Trigger(t) => Some(t),
            _ => None,
        }
    }
    pub fn as_condition(&self) -> Option<&EESMCondition> {
        match self {
            Self::Condition(c) => Some(c),
            _ => None,
        }
    }
    pub fn as_condition_mut(&mut self) -> Option<&mut EESMCondition> {
        match self {
            Self::Condition(c) => Some(c),
            _ => None,
        }
    }
    pub fn as_area(&self) -> Option<&EESMArea> {
        match self {
            Self::Area(a) => Some(a),
            _ => None,
        }
    }
    pub fn as_area_mut(&mut self) -> Option<&mut EESMArea> {
        match self {
            Self::Area(a) => Some(a),
            _ => None,
        }
    }
    pub fn as_object(&self) -> Option<&EESMObject> {
        match self {
            Self::Object(o) => Some(o),
            _ => None,
        }
    }
    pub fn as_object_mut(&mut self) -> Option<&mut EESMObject> {
        match self {
            Self::Object(o) => Some(o),
            _ => None,
        }
    }
    pub fn as_effect(&self) -> Option<&EESMEffect> {
        match self {
            Self::Effect(e) => Some(e),
            _ => None,
        }
    }
    pub fn as_effect_mut(&mut self) -> Option<&mut EESMEffect> {
        match self {
            Self::Effect(e) => Some(e),
            _ => None,
        }
    }

    pub fn name(&self) -> &WideText {
        match self {
            Self::Trigger(t) => &t.name,
            Self::Condition(c) => &c.name,
            Self::Area(a) => &a.name,
            Self::Object(o) => &o.name,
            Self::Effect(e) => &e.name,
        }
    }

    pub fn name_mut(&mut self) -> &mut WideText {
        match self {
            Self::Trigger(t) => &mut t.name,
            Self::Condition(c) => &mut c.name,
            Self::Area(a) => &mut a.name,
            Self::Object(o) => &mut o.name,
            Self::Effect(e) => &mut e.name,
        }
    }

    pub fn id(&self) -> u32 {
        match self {
            Self::Trigger(t) => t.fields.id,
            Self::Condition(c) => c.fields.id,
            Self::Area(a) => a.fields.id,
            Self::Object(o) => o.fields.l64,
            Self::Effect(e) => e.fields.id,
        }
    }

    pub fn id_mut(&mut self) -> &mut u32 {
        match self {
            Self::Trigger(t) => &mut t.fields.id,
            Self::Condition(c) => &mut c.fields.id,
            Self::Area(a) => &mut a.fields.id,
            Self::Object(o) => &mut o.fields.l64,
            Self::Effect(e) => &mut e.fields.id,
        }
    }

    /// The text of this element, `None` when its kind has no such text.
    pub fn string_mut(&mut self, text: SavedText) -> Option<&mut WideText> {
        if text == SavedText::Name {
            return Some(self.name_mut());
        }
        Some(match (self, text) {
            (Self::Condition(c), SavedText::Text) => &mut c.text,
            (Self::Condition(c), SavedText::ChatText) => &mut c.chat_text,
            (Self::Area(a), SavedText::Text) => &mut a.text,
            (Self::Trigger(t), SavedText::Text) => &mut t.text,
            (Self::Effect(e), SavedText::Text) => &mut e.text,
            (Self::Effect(e), SavedText::Message) => &mut e.message,
            (Self::Effect(e), SavedText::S64) => &mut e.s64,
            (Self::Effect(e), SavedText::S78) => &mut e.s78,
            (Self::Effect(e), SavedText::NewName) => &mut e.new_name,
            (Self::Effect(e), SavedText::FileName) => &mut e.file_name,
            (Self::Effect(e), SavedText::Description) => &mut e.description,
            _ => return None,
        })
    }

    /// The element's id list (`units` for an object, `objects` for an effect).
    pub fn id_list_mut(&mut self) -> Option<&mut crate::scenario::elements::EeScenarioObjectUnits> {
        match self {
            Self::Object(o) => Some(&mut o.units),
            Self::Effect(e) => Some(&mut e.objects),
            _ => None,
        }
    }

    /// Frees the element's owned `UWideString` handles and vectors.
    pub fn destroy(&mut self) {
        match self {
            Self::Trigger(t) => t.destroy(),
            Self::Condition(c) => c.destroy(),
            Self::Area(a) => a.destroy(),
            Self::Object(o) => o.destroy(),
            Self::Effect(e) => e.destroy(),
        }
    }
}

/// The cinematic's saved camera key (`EEScenarioManager::mK008`, an `EECameraKey`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScenarioCameraKey {
    pub view_turn: ee_base::math::types::GeTransformation,
    pub offset_turn: ee_base::math::types::GeTransformation,
    pub offset: ee_base::math::types::Ge3DPoint,
    pub focus: ee_base::math::types::Ge3DPoint,
    pub wait: f32,
    pub rate: f32,
    pub changed: bool,
}

impl Default for ScenarioCameraKey {
    fn default() -> Self {
        Self {
            view_turn: ee_base::math::types::GeTransformation::IDENTITY,
            offset_turn: ee_base::math::types::GeTransformation::IDENTITY,
            offset: ee_base::math::types::Ge3DPoint { x: 0.0, y: 0.0, z: 0.0 },
            focus: ee_base::math::types::Ge3DPoint { x: 0.0, y: 0.0, z: 0.0 },
            wait: 0.0,
            rate: 0.0,
            changed: false,
        }
    }
}

/// Camera state retained while a cinematic plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SavedCamera {
    pub key: ScenarioCameraKey,
    pub mode: i32,
    pub zoom: f32,
}

/// One scenario manager (`EEScenarioManager`) owned by [`ScenarioStore`].
#[derive(Debug)]
pub struct ScenarioManager {
    /// The published game saves this in its world header. Standalone
    /// rounds retain it with their own manager until the final exit.
    pub(crate) speed_before_cinematic: Option<f32>,
    pub fields: EeScenarioManagerFields,
    pub camera_key: ScenarioCameraKey,
    pub lists: EeScenarioLists,
    pub timed: EeScenarioTimedQueue,
    pub data: EeScenarioManagerData,
    pub messages: EeScenarioMessages,
    /// how long the voices are, as the host measured them (`shared_messages`)
    pub(super) voices: std::collections::BTreeMap<u32, u32>,
    pub(super) voices_restored: bool,
    pub media_strings: EESMMediaStrings,
}

impl ScenarioManager {
    pub fn saved_camera(&self) -> SavedCamera {
        SavedCamera { key: self.camera_key, mode: self.fields.saved_camera_mode, zoom: self.fields.saved_zoom }
    }

    pub fn save_camera(&mut self, saved: SavedCamera) {
        self.camera_key = saved.key;
        self.fields.saved_camera_mode = saved.mode;
        self.fields.saved_zoom = saved.zoom;
    }

    pub fn new() -> Self {
        Self {
            speed_before_cinematic: None,
            fields: EeScenarioManagerFields::default(),
            camera_key: ScenarioCameraKey::default(),
            lists: EeScenarioLists::default(),
            timed: EeScenarioTimedQueue::default(),
            data: EeScenarioManagerData {
                export_file_name: WideText::new(),
                last_chat_text: WideText::new(),
                import_errors: EeScenarioStrings { items: Vec::new() },
            },
            messages: EeScenarioMessages { items: Vec::new() },
            voices: Default::default(),
            voices_restored: false,
            media_strings: EESMMediaStrings::new(),
        }
    }

    /// Frees the manager's owned strings, messages, and media/error lists.
    pub fn destroy(&mut self) {
        self.messages.free();
        self.data.free();
        crate::scenario::elements::free_wide(&mut self.data.export_file_name);
        crate::scenario::elements::free_wide(&mut self.data.last_chat_text);
        self.media_strings.destroy();
    }
}

impl Default for ScenarioManager {
    fn default() -> Self {
        Self::new()
    }
}

/// Generational arena storage for scenario managers, elements and trigger wrappers.
#[derive(Debug, Default)]
pub struct ScenarioStore {
    capture_rounds: u32,
    /// Presentation order across manager replacements and scenario resets.
    pub(super) dialog_serial: u64,
    pub(super) shared_manager: Option<ScenarioManagerId>,
    /// A loaded world's queue until the scenario chunk is available.
    pub(super) saved_messages: super::shared_messages::SavedMessages,
    managers: Arena<ScenarioManagerId, ScenarioManager>,
    elements: Arena<ScenarioElementId, ScenarioElement>,
    cond_entries: Arena<ScenarioCondEntryId, EeScenarioTConditionWrapper>,
    eff_entries: Arena<ScenarioEffEntryId, EeScenarioTEffectWrapper>,
}

impl ScenarioStore {
    pub(super) fn next_capture_round(&mut self) -> u32 {
        self.capture_rounds = self.capture_rounds.wrapping_add(1);
        self.capture_rounds
    }

    pub fn new() -> Self {
        Self::default()
    }

    pub fn new_manager(&mut self) -> ScenarioManagerId {
        self.managers.insert(ScenarioManager::new())
    }

    /// Update every occurrence of the saved unit ID in this manager's objects.
    /// No callbacks occur during this pass.
    pub(crate) fn replace_unit(&mut self, manager: ScenarioManagerId, old: u32, new: u32) {
        let Some(manager) = self.managers.get(manager) else { return };
        for &id in manager.lists.list(ScenarioElementKind::Objects) {
            let object = self.elements.get_mut(id).and_then(ScenarioElement::as_object_mut).expect("live object");
            for unit in &mut object.units.items {
                if *unit == old {
                    *unit = new;
                }
            }
        }
    }

    pub fn remove_manager(&mut self, id: ScenarioManagerId) {
        if self.shared_manager == Some(id) {
            self.shared_manager = None;
        }
        if let Some(mut m) = self.managers.remove(id) {
            for list in &mut m.lists.lists {
                for eid in std::mem::take(list) {
                    self.remove_element(eid);
                }
            }
            m.destroy();
        }
    }

    pub fn manager(&self, id: ScenarioManagerId) -> Option<&ScenarioManager> {
        self.managers.get(id)
    }

    pub fn manager_mut(&mut self, id: ScenarioManagerId) -> Option<&mut ScenarioManager> {
        self.managers.get_mut(id)
    }

    /// Allocates a new element of list `kind` (`ScenarioElementKind`).
    pub fn new_element(&mut self, kind: ScenarioElementKind) -> ScenarioElementId {
        let elem = match kind {
            ScenarioElementKind::Conditions => ScenarioElement::Condition(EESMCondition::new()),
            ScenarioElementKind::Areas => ScenarioElement::Area(EESMArea::new()),
            ScenarioElementKind::Objects => ScenarioElement::Object(EESMObject::new()),
            ScenarioElementKind::Effects | ScenarioElementKind::Pending => ScenarioElement::Effect(Box::default()),
            ScenarioElementKind::Triggers => {
                let mut t = EESMTrigger::new_empty();
                let c = self.cond_entries.insert(EeScenarioTConditionWrapper::default());
                let e = self.eff_entries.insert(EeScenarioTEffectWrapper::default());
                t.conditions.items.push(c);
                t.effects.items.push(e);
                ScenarioElement::Trigger(t)
            }
        };
        self.elements.insert(elem)
    }

    /// AddV134Effect snapshots the source at queue time. No game callback is
    /// involved, so the flag check, allocation and append share one borrow.
    pub fn add_pending_copy(&mut self, manager: ScenarioManagerId, effect: Option<ScenarioElementId>) {
        if self.manager(manager).expect("live manager").fields.b234 {
            return;
        }
        let mut copy = EESMEffect::new();
        if let Some(source) = effect.and_then(|id| self.element(id)) {
            copy.copy_from(source.as_effect().expect("pending source is an effect"));
        }
        let id = self.elements.insert(ScenarioElement::Effect(Box::new(copy)));
        self.manager_mut(manager).unwrap().lists.list_mut(ScenarioElementKind::Pending).push(id);
    }

    /// Detach an owned list, then destroy each record in list order, including
    /// any nested trigger entries. Pending references are cleared separately.
    pub(super) fn delete_list(&mut self, manager: ScenarioManagerId, kind: ScenarioElementKind) {
        let Some(owner) = self.manager_mut(manager) else { return };
        for id in std::mem::take(owner.lists.list_mut(kind)) {
            self.remove_element(id);
        }
    }

    /// Removes and destroys element `id` (and for a trigger, removes its condition/effect entries).
    pub fn remove_element(&mut self, id: ScenarioElementId) {
        let Some(mut elem) = self.elements.remove(id) else {
            return;
        };
        if let ScenarioElement::Trigger(ref mut t) = elem {
            while let Some(c) = t.conditions.items.pop() {
                let _ = self.cond_entries.remove(c);
            }
            while let Some(e) = t.effects.items.pop() {
                let _ = self.eff_entries.remove(e);
            }
        }
        elem.destroy();
    }

    pub fn element(&self, id: ScenarioElementId) -> Option<&ScenarioElement> {
        self.elements.get(id)
    }

    pub fn element_mut(&mut self, id: ScenarioElementId) -> Option<&mut ScenarioElement> {
        self.elements.get_mut(id)
    }

    /// `to->Copy(*from)` of two elements of the Rust record kind `kind`.
    pub(super) fn copy_element(
        &mut self,
        kind: ScenarioElementKind,
        (to_id, from_id): (ScenarioElementId, ScenarioElementId),
    ) {
        use crate::world::unit_arrays::VecMember;
        if matches!(kind, ScenarioElementKind::Triggers) {
            self.copy_trigger(to_id, from_id);
            return;
        }
        let Some((dst, src)) = self.get2_mut(to_id, from_id) else { return };
        match kind {
            ScenarioElementKind::Areas => {
                let (to, src) = (dst.as_area_mut().unwrap(), src.as_area().unwrap());
                super::elements::assign_wide(&mut to.name, &src.name);
                super::elements::assign_wide(&mut to.text, &src.text);
                to.fields.copy_from(&src.fields);
            }
            ScenarioElementKind::Objects => {
                let (to, src) = (dst.as_object_mut().unwrap(), src.as_object().unwrap());
                super::elements::assign_wide(&mut to.name, &src.name);
                to.fields = src.fields;
                if src.fields.is_select_on_map {
                    to.units.assign(src.units.as_slice());
                }
            }
            ScenarioElementKind::Effects | ScenarioElementKind::Pending => {
                dst.as_effect_mut().unwrap().copy_from(src.as_effect().unwrap());
            }
            _ => {
                let (to, src) = (dst.as_condition_mut().unwrap(), src.as_condition().unwrap());
                super::elements::assign_wide(&mut to.name, &src.name);
                super::elements::assign_wide(&mut to.text, &src.text);
                super::elements::assign_wide(&mut to.chat_text, &src.chat_text);
                to.fields = src.fields;
            }
        }
    }

    pub fn get2_mut(
        &mut self,
        a: ScenarioElementId,
        b: ScenarioElementId,
    ) -> Option<(&mut ScenarioElement, &mut ScenarioElement)> {
        self.elements.get2_mut(a, b)
    }

    /// Remap all references in list order without detaching the wrappers from their arena.
    pub(super) fn edit_references(&mut self, id: ScenarioManagerId, effects: bool, edit: &mut dyn FnMut(&mut u32)) {
        let Some(manager) = self.managers.get(id) else { return };
        for &trigger in manager.lists.list(ScenarioElementKind::Triggers) {
            let Some(t) = self.elements.get(trigger).and_then(ScenarioElement::as_trigger) else { continue };
            if effects {
                for &key in &t.effects.items {
                    if let Some(e) = self.eff_entries.get_mut(key) {
                        edit(&mut e.effect_index);
                    }
                }
            } else {
                for &key in &t.conditions.items {
                    if let Some(c) = self.cond_entries.get_mut(key) {
                        edit(&mut c.value);
                    }
                }
            }
        }
    }

    /// Resolve the trigger once. Edits may grow either wrapper arena, but
    /// cannot invalidate the trigger itself or a different element.
    pub fn trigger_entries(&mut self, id: ScenarioElementId) -> TriggerEntries<'_> {
        self.try_trigger_entries(id).expect("live trigger")
    }

    pub(super) fn try_trigger_entries(&mut self, id: ScenarioElementId) -> Option<TriggerEntries<'_>> {
        let trigger = self.elements.get_mut(id)?.as_trigger_mut()?;
        Some(TriggerEntries { trigger, conditions: &mut self.cond_entries, effects: &mut self.eff_entries })
    }

    pub fn new_cond_entry(&mut self) -> ScenarioCondEntryId {
        self.cond_entries.insert(EeScenarioTConditionWrapper::default())
    }

    pub fn insert_cond_entry(&mut self, entry: EeScenarioTConditionWrapper) -> ScenarioCondEntryId {
        self.cond_entries.insert(entry)
    }

    pub fn remove_cond_entry(&mut self, id: ScenarioCondEntryId) -> Option<EeScenarioTConditionWrapper> {
        self.cond_entries.remove(id)
    }

    pub fn cond_entry(&self, id: ScenarioCondEntryId) -> Option<&EeScenarioTConditionWrapper> {
        self.cond_entries.get(id)
    }

    pub fn cond_entry_mut(&mut self, id: ScenarioCondEntryId) -> Option<&mut EeScenarioTConditionWrapper> {
        self.cond_entries.get_mut(id)
    }

    pub fn new_eff_entry(&mut self) -> ScenarioEffEntryId {
        self.eff_entries.insert(EeScenarioTEffectWrapper::default())
    }

    pub fn insert_eff_entry(&mut self, entry: EeScenarioTEffectWrapper) -> ScenarioEffEntryId {
        self.eff_entries.insert(entry)
    }

    pub fn remove_eff_entry(&mut self, id: ScenarioEffEntryId) -> Option<EeScenarioTEffectWrapper> {
        self.eff_entries.remove(id)
    }

    pub fn eff_entry(&self, id: ScenarioEffEntryId) -> Option<&EeScenarioTEffectWrapper> {
        self.eff_entries.get(id)
    }

    pub fn eff_entry_mut(&mut self, id: ScenarioEffEntryId) -> Option<&mut EeScenarioTEffectWrapper> {
        self.eff_entries.get_mut(id)
    }
}

pub struct TriggerEntries<'a> {
    pub(super) trigger: &'a mut EESMTrigger,
    pub(super) conditions: &'a mut Arena<ScenarioCondEntryId, EeScenarioTConditionWrapper>,
    pub(super) effects: &'a mut Arena<ScenarioEffEntryId, EeScenarioTEffectWrapper>,
}

/// The published manager, its lists and the element arenas from a single
/// world borrow. Missing managers have empty lists, and stale links resolve
/// to no record even after their arena slots have been reused.
pub struct ScenarioLists<'a> {
    store: &'a ScenarioStore,
    manager: Option<&'a ScenarioManager>,
}

impl<'a> ScenarioLists<'a> {
    /// Follow the installed manager, even when the caller retained a different
    /// manager for an earlier round. Reacquire after callbacks.
    pub fn current(world: &'a crate::World) -> Self {
        Self::new(world.scenario(), super::entry::current_manager_in(world))
    }

    pub(super) fn new(store: &'a ScenarioStore, id: Option<ScenarioManagerId>) -> Self {
        Self { store, manager: id.and_then(|id| store.manager(id)) }
    }

    pub fn manager(&self) -> Option<&'a ScenarioManager> {
        self.manager
    }

    pub fn list(&self, kind: ScenarioElementKind) -> &'a [ScenarioElementId] {
        self.manager.map_or(&[], |m| m.lists.list(kind).as_slice())
    }

    /// A capture observes elements by handle even before they are linked into the active lists.
    pub(super) fn by_id(&self, id: ScenarioElementId) -> Option<&'a ScenarioElement> {
        self.store.element(id)
    }

    pub(super) fn index_of(&self, kind: ScenarioElementKind, id: ScenarioElementId) -> Option<usize> {
        self.list(kind).iter().position(|&entry| entry == id)
    }

    pub fn element(&self, kind: ScenarioElementKind, index: usize) -> Option<&'a ScenarioElement> {
        self.store.element(*self.list(kind).get(index)?)
    }

    /// Identify and copy the test before evaluating it. Nested effects can
    /// change the list before capture records the result against this ID.
    pub(super) fn condition_test(
        &self,
        index: usize,
    ) -> Option<(ScenarioElementId, super::condition::EeScenarioCondition)> {
        let id = *self.list(ScenarioElementKind::Conditions).get(index)?;
        let condition = self.by_id(id).and_then(ScenarioElement::as_condition).expect("live condition");
        Some((id, (&condition.fields).into()))
    }

    pub fn area(&self, index: usize) -> Option<&'a EESMArea> {
        self.element(ScenarioElementKind::Areas, index)?.as_area()
    }

    pub fn object(&self, index: usize) -> Option<&'a EESMObject> {
        self.element(ScenarioElementKind::Objects, index)?.as_object()
    }

    pub fn object_by_id(&self, id: ScenarioElementId) -> Option<&'a EESMObject> {
        self.store.element(id)?.as_object()
    }

    pub fn trigger(&self, index: usize) -> Option<&'a EESMTrigger> {
        self.element(ScenarioElementKind::Triggers, index)?.as_trigger()
    }

    pub fn condition_entry(&self, id: ScenarioCondEntryId) -> Option<&'a EeScenarioTConditionWrapper> {
        self.store.cond_entry(id)
    }

    pub fn effect_entry(&self, id: ScenarioEffEntryId) -> Option<&'a EeScenarioTEffectWrapper> {
        self.store.eff_entry(id)
    }

    pub fn trigger_condition(&self, index: usize, entry: usize) -> Option<&'a EeScenarioTConditionWrapper> {
        self.condition_entry(*self.trigger(index)?.conditions.items.get(entry)?)
    }

    pub fn trigger_effect(&self, index: usize, entry: usize) -> Option<&'a EeScenarioTEffectWrapper> {
        self.effect_entry(*self.trigger(index)?.effects.items.get(entry)?)
    }
}

/// The dialog carries a unit type. Its portrait follows the current player's
/// live upgrade, even if the player changed after the dialog was posted.
pub fn dialog_portrait_in(world: &crate::World, unit_type: ClassId) -> Option<crate::ids::ButtonHandle> {
    let player = crate::world::WorldView::header_of(world)?.current_player_key()?;
    dialog_portrait_for(world, unit_type, player)
}

fn dialog_portrait_for(
    world: &crate::World,
    unit_type: ClassId,
    player: crate::ids::PlayerHandle,
) -> Option<crate::ids::ButtonHandle> {
    world.class(unit_type)?;
    let upgrade = *world.player_by_handle(player)?.objects.upgrades.get(unit_type.index())?;
    world.upgrade(upgrade)?.links.button
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenario::trigger_members::TriggerEffect;

    #[test]
    fn matching_scenario_handles_stay_local_to_each_owners_arena() {
        let mut first = crate::World::new();
        let mut second = crate::World::new();
        let manager = first.scenario_mut().new_manager();
        let element = first.scenario_mut().new_element(ScenarioElementKind::Effects);
        assert_eq!(manager, second.scenario_mut().new_manager());
        assert_eq!(element, second.scenario_mut().new_element(ScenarioElementKind::Effects));
        for (world, number) in [(&mut first, 3), (&mut second, 7)] {
            let store = world.scenario_mut();
            *store.element_mut(element).unwrap().id_mut() = number;
            store.manager_mut(manager).unwrap().fields.time = number as f32;
        }
        first.scenario_mut().remove_manager(manager);
        first.scenario_mut().remove_element(element);
        assert!(first.scenario().element(element).is_none());
        assert!(first.scenario().manager(manager).is_none());
        assert_eq!(second.scenario().element(element).unwrap().id(), 7);
        assert_eq!(second.scenario().manager(manager).unwrap().fields.time, 7.0);
    }

    #[test]
    fn placement_resolves_the_current_area_but_keeps_the_original_object_generation() {
        use ScenarioElementKind::{Areas, Objects};
        let mut store = ScenarioStore::default();
        let manager = store.new_manager();
        let object = store.new_element(Objects);
        store.manager_mut(manager).unwrap().lists.list_mut(Objects).push(object);
        let area = store.new_element(Areas);
        store.manager_mut(manager).unwrap().lists.list_mut(Areas).push(area);
        store.element_mut(object).unwrap().as_object_mut().unwrap().fields.area = 0;
        let lists = ScenarioLists::new(&store, Some(manager));
        let row = lists.object(0).unwrap();
        assert!(std::ptr::eq(row, lists.object_by_id(object).unwrap()));
        assert!(lists.area(row.fields.area as usize).is_some());
        store.remove_element(area);
        let _replacement = store.new_element(Areas);
        let lists = ScenarioLists::new(&store, Some(manager));
        assert!(lists.area(0).is_none());
        assert!(lists.object_by_id(object).is_some());
        assert!(lists.object_by_id(area).is_none());
    }

    #[test]
    fn dialog_portrait_validates_class_slot_and_live_upgrade_in_its_world() {
        use crate::ids::{ButtonHandle, ClassId, PlayerId};
        use crate::world::{Player, UnitClass, UnitClassUpgrade};
        let mut world = crate::World::new();
        let class = ClassId::new(2);
        world.unit_classes_mut().insert(class, UnitClass::new());
        let upgrade = world.register_upgrade(UnitClassUpgrade::new(Some(class)));
        let mut player = Box::new(Player::new());
        let handle = world.name_player(&mut player);
        player.objects.upgrades = vec![Some(upgrade); 3];
        world.set_player(PlayerId::new(1).unwrap(), player);
        let portrait = |world: &crate::World, kind| dialog_portrait_for(world, kind, handle).map(|button| button.raw());
        assert_eq!(portrait(&world, class), None);
        world.upgrade_mut(upgrade).unwrap().links.button = Some(ButtonHandle::fixture(123));
        assert_eq!(portrait(&world, class), Some(123));
        for invalid in [1, u16::MAX].map(ClassId::new) {
            assert_eq!(portrait(&world, invalid), None);
        }
        world.remove_upgrade(upgrade);
        assert_eq!(portrait(&world, class), None);
    }

    #[test]
    fn scoped_lists_resolve_trigger_links_only_in_the_selected_generation() {
        use ScenarioElementKind::Triggers;
        let mut store = ScenarioStore::new();
        let manager = store.new_manager();
        let trigger = store.new_element(Triggers);
        let condition = store.element(trigger).unwrap().as_trigger().unwrap().conditions.items[0];
        store.trigger_entries(trigger).set_condition(0, true, 77);
        store.trigger_entries(trigger).set_effect(0, TriggerEffect { delay: 4, effect: 88 });
        store.manager_mut(manager).unwrap().lists.list_mut(Triggers).push(trigger);
        let view = ScenarioLists::new(&store, Some(manager));
        assert_eq!(view.trigger_condition(0, 0).unwrap().value, 77);
        assert_eq!(view.trigger_effect(0, 0).unwrap().effect_index, 88);
        assert!(view.trigger_effect(0, 1).is_none());
        assert!(ScenarioLists::new(&store, None).trigger(0).is_none());
        store.remove_cond_entry(condition);
        let replacement = store.new_cond_entry();
        assert!(ScenarioLists::new(&store, Some(manager)).trigger_condition(0, 0).is_none());
        store.edit_references(manager, false, &mut |n| *n += 1);
        store.edit_references(manager, true, &mut |n| *n += 1);
        assert_eq!(store.cond_entry(replacement).unwrap().value, EeScenarioTConditionWrapper::default().value);
        assert_eq!(ScenarioLists::new(&store, Some(manager)).trigger_effect(0, 0).unwrap().effect_index, 89);
        store.remove_cond_entry(replacement);
        store.delete_list(manager, Triggers);
        store.remove_manager(manager);
        let next = store.new_manager();
        assert!(ScenarioLists::new(&store, Some(manager)).manager.is_none());
        assert!(ScenarioLists::new(&store, Some(next)).list(Triggers).is_empty());
        store.remove_manager(next);
    }

    #[test]
    fn deleting_list_releases_trigger_entries_and_keeps_unrelated_records() {
        use ScenarioElementKind::{Conditions, Triggers};
        let mut store = ScenarioStore::new();
        let manager = store.new_manager();
        let first = store.new_element(Triggers);
        let second = store.new_element(Triggers);
        let other = store.new_element(Conditions);
        let cond = store.new_cond_entry();
        let effect = store.new_eff_entry();
        let trigger = store.element_mut(first).unwrap().as_trigger_mut().unwrap();
        trigger.conditions.items.push(cond);
        trigger.effects.items.push(effect);
        let lists = &mut store.manager_mut(manager).unwrap().lists;
        lists.list_mut(Triggers).extend([first, second]);
        lists.list_mut(Conditions).push(other);
        store.delete_list(manager, Triggers);
        assert!(store.manager(manager).unwrap().lists.list(Triggers).is_empty());
        assert!(store.element(first).is_none() && store.element(second).is_none());
        assert!(store.cond_entry(cond).is_none() && store.eff_entry(effect).is_none());
        let replacement = store.new_element(Triggers);
        store.manager_mut(manager).unwrap().lists.list_mut(Triggers).push(second);
        store.delete_list(manager, Triggers);
        assert!(store.element(replacement).is_some());
        assert!(store.element(other).is_some());
        store.remove_element(replacement);
        store.remove_manager(manager);
    }

    #[test]
    fn world_owns_scenario_store() {
        let mut w = crate::world::World::new();
        let mgr = w.scenario_mut().new_manager();
        assert!(w.scenario().manager(mgr).is_some());
        let trig = w.scenario_mut().new_element(ScenarioElementKind::Triggers);
        assert!(w.scenario().element(trig).and_then(ScenarioElement::as_trigger).is_some());
        w.scenario_mut().remove_element(trig);
        assert!(w.scenario().element(trig).is_none());
        w.scenario_mut().remove_manager(mgr);
        assert!(w.scenario().manager(mgr).is_none());
    }
}
