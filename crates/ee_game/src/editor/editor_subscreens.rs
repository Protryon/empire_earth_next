//! The condition and effect pages own the current type. The editor model
//! carries the requested type while the previous type hides, so a callback can still
//! access its old fields. Release the model lock before calling the host.

// the entry's `c_ulong`/`c_long` fields are 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use std::sync::atomic::{AtomicU32, Ordering};

use crate::editor::editor_conditions::{ConditionTypes, Cx};
use crate::editor::editor_effects::*;
use crate::editor::editor_form::SharedEditorModel;
use crate::editor::editor_object::{
    EE_SCREENS_SEOB_SM_DELETE, EE_SCREENS_SEOB_SM_DOWN, EE_SCREENS_SEOB_SM_DUPLICATE, EE_SCREENS_SEOB_SM_NEW,
    EE_SCREENS_SEOB_SM_SORT, EE_SCREENS_SEOB_SM_UP,
};
use crate::editor::editor_players::SeplHost;
use crate::editor::editor_records::Fields;

// ---- the screens' slots (`ee_screens_secd_call`'s and `ee_screens_sefx_call`'s `what`)

pub const CHOOSE_EFFECT_RADIO: u32 = 18;
pub const EE_SCREENS_SESC_SORT: u32 = 1;
pub const EE_SCREENS_SESC_MOVE_DOWN: u32 = 2;
pub const EE_SCREENS_SESC_MOVE_UP: u32 = 3;
pub const EE_SCREENS_SESC_DELETE: u32 = 4;
pub const EE_SCREENS_SESC_DUPLICATE: u32 = 5;
pub const EE_SCREENS_SESC_NEW: u32 = 6;
pub const EE_SCREENS_SESC_ACTIVATE: u32 = 7;
pub const EE_SCREENS_SESC_STORE: u32 = 8;
pub const EE_SCREENS_SESC_LOAD: u32 = 10;
pub const EE_SCREENS_SESC_REFRESH: u32 = 12;
/// `ChangeConditionType` / `ChangeEffectType`; `ChangeEffectAction`.
pub const EE_SCREENS_SESC_CHANGE_TYPE: u32 = 13;
pub const EE_SCREENS_SESC_CHANGE_ACTION: u32 = 14;
pub const EE_SCREENS_SESC_AI_ATTRIBUTE: u32 = 15;

/// Scenario type IDs, including the two built-in entries (ID 0) which have no selector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TriggerTypes {
    pub condition: u32,
    pub effect: u32,
}

impl Default for TriggerTypes {
    fn default() -> Self {
        Self { condition: C_PLAYER_ATTRIBUTE, effect: 1 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeChoice {
    Condition(u32),
    Effect(u32),
}

impl TypeChoice {
    pub fn select(self, types: &mut TriggerTypes) -> bool {
        match self {
            Self::Condition(id @ 2..=7) => types.condition = id,
            Self::Effect(id @ 1..=6) => types.effect = id,
            _ => return false,
        }
        true
    }
}

/// `kSMConditionAlwaysTrue`, `Object`, `PlayerAttribute`, `PlayerTechnology`, `TriggerAttribute`,
/// `PlayerDiplomacy`, `ChatMessageContains`.
const C_ALWAYS_TRUE: u32 = 0;
const C_OBJECT: u32 = 1;
const C_PLAYER_ATTRIBUTE: u32 = 2;
const C_PLAYER_TECHNOLOGY: u32 = 3;
const C_TRIGGER_ATTRIBUTE: u32 = 4;
const C_PLAYER_DIPLOMACY: u32 = 5;
const C_CHAT_MESSAGE: u32 = 7;

/// An entry: its packed scenario store id (the host's `EE_SCREENS_SEET_OP_ENTRY`); its record is read and written in
/// the store by that id (`with_cx`, `with_fx`), never through an address.
type Entry = Option<usize>;

/// One call's context of a screen over the types' host: the controls and the entry, the types' handle. It carries no
/// record: the entry's numbers are only reached through `with_cx` / `with_fx`.
/// Writes an editor body's copy of an entry's numbers back to the store, when the body changed them: the original
/// wrote through its pointer to the entry. The body's host calls write only the entry's texts and objects (never these
/// numbers), so the store's numbers are still `before` here.
fn write_back_numbers<F: Copy, K: PartialEq + core::fmt::Debug>(
    stored: &mut F,
    before: F,
    local: F,
    key: impl Fn(F) -> K,
) {
    if key(local) != key(before) {
        debug_assert_eq!(key(*stored), key(before), "an entry's numbers changed under the editor's copy");
        *stored = local;
    }
}

/// A copied effect can contain a NaN in the float slot of an inactive type.
/// Compare its stored bits so a change of payload or a signed zero is also preserved.
fn effect_key(
    mut fields: ee_sim::scenario::fields::EeScenarioEffectFields,
) -> (u32, ee_sim::scenario::fields::EeScenarioEffectFields) {
    let bits = fields.mFloatValue.to_bits();
    fields.mFloatValue = 0.0;
    (bits, fields)
}

fn at<H: SeplHost + ?Sized, F: Default>(h: &mut H, model: SharedEditorModel, entry: Entry) -> Fx<'_, H, F> {
    Fx { h, model, effect: entry.unwrap_or(0), fields: F::default() }
}

/// `Load`'s first lines: the trigger tab's text box shown, its name and text boxes set to the entry's.
fn show_texts<H: SeplHost + ?Sized, F>(c: &mut Fx<H, F>, sim_world: &mut ee_sim::World) {
    c.tscreen(EE_SCREENS_SEET_TS_SHOW_TEXT, sim_world);
    let name = c.effect_text(EE_SCREENS_SEET_S_NAME, sim_world);
    c.set_name_box(&name, sim_world);
    let text = c.effect_text(EE_SCREENS_SEET_S_TEXT, sim_world);
    c.set_text_box(&text, sim_world);
}

/// `Store`'s first lines: the entry named and described from the trigger tab's boxes.
fn store_texts<H: SeplHost + ?Sized, F>(c: &mut Fx<H, F>, sim_world: &mut ee_sim::World) {
    let name = c.name_box(sim_world);
    c.set_effect_text(EE_SCREENS_SEET_S_NAME, &name, sim_world);
    let text = c.text_box(sim_world);
    c.set_effect_text(EE_SCREENS_SEET_S_TEXT, &text, sim_world);
}

/// The list operation of a slot (`EE_SCREENS_SESC_SORT` .. `_NEW`) on the entry `k`: the host's operation and
/// entry, `None` for another slot.
fn list_op(what: u32, k: i32) -> Option<(i32, i32)> {
    Some(match what {
        EE_SCREENS_SESC_SORT => (EE_SCREENS_SEOB_SM_SORT, 0),
        EE_SCREENS_SESC_MOVE_DOWN => (EE_SCREENS_SEOB_SM_DOWN, k),
        EE_SCREENS_SESC_MOVE_UP => (EE_SCREENS_SEOB_SM_UP, k),
        EE_SCREENS_SESC_DELETE => (EE_SCREENS_SEOB_SM_DELETE, k),
        EE_SCREENS_SESC_DUPLICATE => (EE_SCREENS_SEOB_SM_DUPLICATE, k),
        EE_SCREENS_SESC_NEW => (EE_SCREENS_SEOB_SM_NEW, 0),
        _ => return None,
    })
}

// ---- the condition screen

/// The model-backed condition screen (`EESETSCondition`).
#[derive(Debug)]
pub struct ConditionScreen {
    owner: &'static crate::sim_world::WorldCell,
    pub types: ConditionTypes,
    pub ty: AtomicU32,
}

impl ConditionScreen {
    pub(crate) fn new(owner: &'static crate::sim_world::WorldCell, index: &mut u32, model: SharedEditorModel) -> Self {
        *index += 25; // Retain the original form positions of the following screens.
        Self { owner, types: ConditionTypes::new(model), ty: AtomicU32::new(C_OBJECT) }
    }

    fn with_cx<H: SeplHost + ?Sized, R>(
        &self,
        h: &mut H,
        entry: Entry,
        f: impl FnOnce(&mut Cx<'_, H>, &mut ee_sim::World) -> R,
        sim_world: &mut ee_sim::World,
    ) -> R {
        // the entry's numbers: a copy out of the scenario store by the entry's id (the default for none or one gone),
        // as the body runs host calls that take the World (the store) themselves; what the body changed is written
        // back, as the original wrote through its pointer (`write_back_numbers`)
        let id = entry.and_then(|e| ee_sim::ids::ScenarioElementId::from_raw(e as u64));
        let before = id.and_then(|id| Fields::read(self.owner, id, sim_world)?.condition()).unwrap_or_default();
        let mut c = Fx { h, model: self.types.model.clone(), effect: entry.unwrap_or(0), fields: before };
        let r = f(&mut c, sim_world);
        let local = c.fields;
        if let Some(id) = id {
            ({
                let world = &mut *sim_world;
                if let Some(c) = world.scenario_mut().element_mut(id).and_then(|element| element.as_condition_mut()) {
                    write_back_numbers(&mut c.mFields, before, local, std::convert::identity);
                }
            });
        }
        r
    }

    fn cx<'a, H: SeplHost + ?Sized>(&self, h: &'a mut H, entry: Entry) -> Cx<'a, H> {
        at(h, self.types.model.clone(), entry)
    }

    fn entry<H: SeplHost + ?Sized>(&self, h: &mut H, sel: i32, sim_world: &mut ee_sim::World) -> Entry {
        self.cx(h, None).entry(sel.wrapping_add(1), sim_world)
    }

    fn type_call<H: SeplHost + ?Sized>(&self, h: &mut H, slot: u32, entry: Entry, sim_world: &mut ee_sim::World) {
        self.with_cx(
            h,
            entry,
            |c, sim_world| self.types.call(c, self.ty.load(Ordering::Relaxed), slot, sim_world),
            sim_world,
        );
    }

    /// The screen's slot `what` (`EE_SCREENS_SESC_*`) with the trigger tab's selection `sel` (`mSelection`).
    pub fn call<H: SeplHost + ?Sized>(&self, h: &mut H, what: u32, sel: i32, sim_world: &mut ee_sim::World) {
        if let Some((op, k)) = list_op(what, sel.wrapping_add(1)) {
            self.cx(h, None).list(op, k, sim_world);
            return;
        }
        match what {
            EE_SCREENS_SESC_ACTIVATE => {
                {
                    let mut c = self.cx(h, None);
                    let n = c.player_count(sim_world);
                    c.tscreen(EE_SCREENS_SEET_TS_HIDE_TEXT, sim_world);
                    c.tscreen(EE_SCREENS_SEET_TS_SHOW_ALPHA_SORT, sim_world);
                    self.types.model.lock().trigger_draft.condition_players.count = Some(n.max(0) as u32);
                }
                if self.ty.load(Ordering::Relaxed) == C_ALWAYS_TRUE || self.ty.load(Ordering::Relaxed) == C_OBJECT {
                    self.ty.store(C_PLAYER_ATTRIBUTE, Ordering::Relaxed);
                    self.types.model.lock().trigger_types.condition = C_PLAYER_ATTRIBUTE;
                }
                self.type_call(h, EE_SCREENS_SEET_SHOW, None, sim_world);
                self.refresh(h, sel, sim_world);
            }
            EE_SCREENS_SESC_STORE => {
                // the original reads a missing condition: nothing here
                let Some(e) = self.entry(h, sel, sim_world) else { return };
                self.with_cx(
                    h,
                    Some(e),
                    |c, sim_world| {
                        if c.fields.mType != C_ALWAYS_TRUE as u32 {
                            store_texts(c, sim_world);
                            self.types.call(c, self.ty.load(Ordering::Relaxed), EE_SCREENS_SEET_STORE, sim_world);
                            c.fields.mType = self.ty.load(Ordering::Relaxed) as u32;
                        }
                    },
                    sim_world,
                );
            }
            EE_SCREENS_SESC_LOAD => self.load(h, sel, sim_world),
            EE_SCREENS_SESC_REFRESH => self.refresh(h, sel, sim_world),
            EE_SCREENS_SESC_CHANGE_TYPE => {
                let e = self.entry(h, sel, sim_world);
                let ty = self.types.model.lock().trigger_types.condition;
                if ty == self.ty.load(Ordering::Relaxed) {
                    return;
                }
                self.type_call(h, EE_SCREENS_SEET_HIDE, None, sim_world);
                self.ty.store(ty, Ordering::Relaxed);
                self.type_call(h, EE_SCREENS_SEET_SHOW, None, sim_world);
                // the original loads a missing condition: not here
                if e.is_some() {
                    self.type_call(h, EE_SCREENS_SEET_LOAD, e, sim_world);
                }
                self.refresh(h, sel, sim_world);
            }
            _ => {}
        }
    }

    /// `Load`: the selected condition's name and text, its type shown and loaded (an object condition keeps its
    /// own screen).
    fn load<H: SeplHost + ?Sized>(&self, h: &mut H, sel: i32, sim_world: &mut ee_sim::World) {
        let Some(e) = self.entry(h, sel, sim_world) else { return };
        let entry_ty = self.with_cx(
            h,
            Some(e),
            |c, sim_world| {
                show_texts(c, sim_world);
                c.fields.mType
            },
            sim_world,
        );
        if self.ty.load(Ordering::Relaxed) != entry_ty as u32 {
            self.type_call(h, EE_SCREENS_SEET_HIDE, None, sim_world);
            self.ty.store(entry_ty as u32, Ordering::Relaxed);
            self.types.model.lock().trigger_types.condition = entry_ty;
            if entry_ty != C_OBJECT as u32 {
                self.type_call(h, EE_SCREENS_SEET_SHOW, None, sim_world);
            }
        }
        if entry_ty != C_OBJECT as u32 {
            self.type_call(h, EE_SCREENS_SEET_LOAD, Some(e), sim_world);
            self.refresh(h, sel, sim_world);
        }
    }

    /// `RefreshControls`: a condition still named `<...>` renamed from its type, player, chat text or trigger.
    fn refresh<H: SeplHost + ?Sized>(&self, h: &mut H, sel: i32, sim_world: &mut ee_sim::World) {
        let Some(e) = self.entry(h, sel, sim_world) else { return };
        let mut c = self.cx(h, Some(e));
        if !default_named(&mut c, sim_world) {
            return;
        }
        let ty = self.ty.load(Ordering::Relaxed);
        let type_name = c.string(ty.wrapping_add(IDS_TRIGGER_CONDITION_TYPE_BASE), sim_world);
        let mut name = first_word(&type_name).to_vec();
        if ty == C_PLAYER_TECHNOLOGY || ty == C_PLAYER_DIPLOMACY || ty == C_PLAYER_ATTRIBUTE {
            let p = self.types.model.lock().trigger_draft.condition_players.player(0);
            let player = player_name(&mut c, p, sim_world);
            name.push(b' ');
            name.extend_from_slice(&player);
        }
        match ty {
            C_CHAT_MESSAGE => {
                name.extend_from_slice(b"=\"");
                let text = self.types.model.lock().trigger_draft.chat.clone();
                name.extend_from_slice(&text);
                name.push(b'"');
            }
            C_TRIGGER_ATTRIBUTE => {
                name.extend_from_slice(self.types.model.lock().trigger_draft.condition_trigger.name());
            }
            _ => {}
        }
        let mut full = b"<".to_vec();
        full.extend_from_slice(&name);
        full.push(b'>');
        rename(&mut c, &full, sim_world);
    }
}

// ---- the effect screen

/// The effect screen (`EESETSEffect`): its controls, types and current type.
#[derive(Debug)]
pub struct EffectScreen {
    owner: &'static crate::sim_world::WorldCell,
    pub types: EffectTypes,
    pub ty: AtomicU32,
}

impl EffectScreen {
    pub(crate) fn new<H: SeplHost + ?Sized>(
        owner: &'static crate::sim_world::WorldCell,
        h: &mut H,
        index: &mut u32,
        model: SharedEditorModel,
    ) -> EffectScreen {
        // Retain the logical indices of the 49 parameter controls and the title and selector.
        model.lock().trigger_draft.effect_slider_start = Some(*index + 40);
        *index += 51;
        let types = EffectTypes::new(&mut at(h, model, None));
        EffectScreen { owner, types, ty: AtomicU32::new(1) }
    }

    fn with_fx<H: SeplHost + ?Sized, R>(
        &self,
        h: &mut H,
        entry: Entry,
        f: impl FnOnce(&mut Fx<'_, H>, &mut ee_sim::World) -> R,
        sim_world: &mut ee_sim::World,
    ) -> R {
        // as the condition screen's: the entry's numbers a copy out of the scenario store by id, the body's changes
        // written back (the Switch Trigger type's Change Action sets `mTrigger` / `mTriggerState` here)
        let id = entry.and_then(|e| ee_sim::ids::ScenarioElementId::from_raw(e as u64));
        let before = id.and_then(|id| Fields::read(self.owner, id, sim_world)?.effect()).unwrap_or_default();
        let mut c = Fx { h, model: self.types.model.clone(), effect: entry.unwrap_or(0), fields: before };
        let r = f(&mut c, sim_world);
        let local = c.fields;
        if let Some(id) = id {
            ({
                let world = &mut *sim_world;
                if let Some(ef) = world.scenario_mut().element_mut(id).and_then(|element| element.as_effect_mut()) {
                    write_back_numbers(&mut ef.mFields, before, local, effect_key);
                }
            });
        }
        r
    }

    fn fx<'a, H: SeplHost + ?Sized>(&self, h: &'a mut H, entry: Entry) -> Fx<'a, H> {
        at(h, self.types.model.clone(), entry)
    }

    fn entry<H: SeplHost + ?Sized>(&self, h: &mut H, sel: i32, sim_world: &mut ee_sim::World) -> Entry {
        self.fx(h, None).entry(sel.wrapping_add(1), sim_world)
    }

    fn type_call<H: SeplHost + ?Sized>(&self, h: &mut H, slot: u32, entry: Entry, sim_world: &mut ee_sim::World) {
        self.with_fx(
            h,
            entry,
            |c, sim_world| self.types.call(c, self.ty.load(Ordering::Relaxed), slot, sim_world),
            sim_world,
        );
    }

    /// The screen's slot `what` (`EE_SCREENS_SESC_*`) with the trigger tab's selection `sel` (`mSelection`).
    pub fn call<H: SeplHost + ?Sized>(&self, h: &mut H, what: u32, sel: i32, sim_world: &mut ee_sim::World) {
        if let Some((op, k)) = list_op(what, sel.wrapping_add(1)) {
            self.fx(h, None).list(op, k, sim_world);
            if what == EE_SCREENS_SESC_DELETE {
                self.type_call(h, EE_SCREENS_SEET_HIDE, None, sim_world);
            }
            return;
        }
        match what {
            CHOOSE_EFFECT_RADIO => self.fx(h, None).choose_radio(sel as usize, sim_world),
            EE_SCREENS_SESC_ACTIVATE => {
                {
                    let mut c = self.fx(h, None);
                    let n = c.player_count(sim_world);
                    for picker in &mut c.model.lock().trigger_draft.effect_players {
                        picker.count = n as u32;
                    }
                }
                self.type_call(h, EE_SCREENS_SEET_SHOW, None, sim_world);
                let mut c = self.fx(h, None);
                c.tscreen(EE_SCREENS_SEET_TS_HIDE_TEXT, sim_world);
                c.tscreen(EE_SCREENS_SEET_TS_SHOW_ALPHA_SORT, sim_world);
            }
            EE_SCREENS_SESC_STORE => {
                // the original reads a missing effect: nothing here
                let Some(e) = self.entry(h, sel, sim_world) else { return };
                self.with_fx(
                    h,
                    Some(e),
                    |c, sim_world| {
                        store_texts(c, sim_world);
                        self.types.call(c, self.ty.load(Ordering::Relaxed), EE_SCREENS_SEET_STORE, sim_world);
                        c.fields.mType = self.ty.load(Ordering::Relaxed) as u32;
                    },
                    sim_world,
                );
            }
            EE_SCREENS_SESC_LOAD => self.load(h, sel, sim_world),
            EE_SCREENS_SESC_REFRESH => {
                if let Some(e) = self.entry(h, sel, sim_world) {
                    self.type_call(h, EE_SCREENS_SEET_UPDATE_NAME, Some(e), sim_world);
                }
            }
            EE_SCREENS_SESC_CHANGE_TYPE => {
                let e = self.entry(h, sel, sim_world);
                let ty = self.types.model.lock().trigger_types.effect;
                if ty == self.ty.load(Ordering::Relaxed) {
                    return;
                }
                self.type_call(h, EE_SCREENS_SEET_HIDE, None, sim_world);
                self.ty.store(ty, Ordering::Relaxed);
                self.type_call(h, EE_SCREENS_SEET_SHOW, None, sim_world);
                // the original loads a missing effect: not here
                if e.is_some() {
                    self.type_call(h, EE_SCREENS_SEET_LOAD, e, sim_world);
                }
            }
            EE_SCREENS_SESC_AI_ATTRIBUTE => {
                let mut c = self.fx(h, None);
                let line = c.choice(1).selected.unwrap_or(u32::MAX);
                self.types.ai.show_ranges(&mut c, line, sim_world);
            }
            EE_SCREENS_SESC_CHANGE_ACTION => {
                // the original passes a missing effect on: not here
                let e = self.entry(h, sel, sim_world);
                if e.is_some() {
                    self.type_call(h, EE_SCREENS_SEET_CHANGE_ACTION, e, sim_world);
                }
            }
            _ => {}
        }
    }

    /// `Load`: the selected effect's name and text, its type shown and loaded.
    fn load<H: SeplHost + ?Sized>(&self, h: &mut H, sel: i32, sim_world: &mut ee_sim::World) {
        let Some(e) = self.entry(h, sel, sim_world) else { return };
        let entry_ty = self.with_fx(
            h,
            Some(e),
            |c, sim_world| {
                show_texts(c, sim_world);
                c.fields.mType
            },
            sim_world,
        );
        self.type_call(h, EE_SCREENS_SEET_HIDE, None, sim_world);
        self.ty.store(entry_ty as u32, Ordering::Relaxed);
        self.types.model.lock().trigger_types.effect = entry_ty;
        if (1..=6).contains(&entry_ty) {
            self.type_call(h, EE_SCREENS_SEET_SHOW, None, sim_world);
        }
        self.type_call(h, EE_SCREENS_SEET_LOAD, Some(e), sim_world);
    }
}

#[cfg(test)]
mod tests {
    use ee_sim::scenario::fields::EeScenarioEffectFields;

    use super::*;

    /// A host logging each op, answering an entry (a scenario store effect of type `ty`) and a combo box selection.
    struct Log {
        owner: &'static crate::sim_world::WorldCell,
        ops: Vec<(u32, [usize; 3], [i32; 4])>,
        effect: ee_sim::ids::ScenarioElementId,
    }

    impl Drop for Log {
        fn drop(&mut self) {
            self.owner.update(std::panic::Location::caller(), |world| world.scenario_mut().remove_element(self.effect));
        }
    }

    impl SeplHost for Log {
        fn op(
            &mut self,
            op: u32,
            args: [usize; 3],
            i: &mut [i32; 4],
            f: &mut [f32; 4],
            sim_world: &mut ee_sim::World,
        ) -> i32 {
            self.trigger(
                op,
                &mut crate::editor::editor_trigx::Statement { args, ..Default::default() },
                i,
                f,
                sim_world,
            )
        }

        fn trigger(
            &mut self,
            op: u32,
            call: &mut crate::editor::editor_trigx::Statement<'_>,
            i: &mut [i32; 4],
            _f: &mut [f32; 4],
            _sim_world: &mut ee_sim::World,
        ) -> i32 {
            self.ops.push((op, call.args, *i));
            match op {
                EE_SCREENS_SEET_OP_ENTRY => call.found(self.effect.to_raw() as usize),
                _ => 0,
            }
        }
    }

    fn log(owner: &'static crate::sim_world::WorldCell, ty: u32) -> Log {
        let effect = owner.update(std::panic::Location::caller(), |world| {
            let store = world.scenario_mut();
            let effect = store.new_element(ee_sim::scenario::lists::ScenarioElementKind::Effects);
            let e = store.element_mut(effect).unwrap().as_effect_mut().unwrap();
            e.mFields = EeScenarioEffectFields { mType: ty, ..Default::default() };
            effect
        });
        Log { owner, ops: Vec::new(), effect }
    }

    fn effect_type(h: &Log, sim_world: &ee_sim::World) -> u32 {
        Fields::read(h.owner, h.effect, sim_world).unwrap().effect().unwrap().mType
    }

    #[test]
    fn model_selectors_keep_the_following_control_indices() {
        let owner = crate::sim_world::cell();
        struct Empty;
        impl SeplHost for Empty {
            fn op(
                &mut self,
                _: u32,
                _: [usize; 3],
                _: &mut [i32; 4],
                _: &mut [f32; 4],
                _sim_world: &mut ee_sim::World,
            ) -> i32 {
                0
            }
        }
        let mut index = 151;
        let model = SharedEditorModel::default();
        let _condition = ConditionScreen::new(owner, &mut index, model.clone());
        assert_eq!(index, 176);
        let _effect = EffectScreen::new(owner, &mut Empty, &mut index, model.clone());
        assert_eq!(model.lock().trigger_draft.effect_slider_start, Some(216));
        assert_eq!(index, 227);
    }

    #[test]
    fn effect_edits_preserve_float_payloads_and_other_fields() {
        let mut stored = EeScenarioEffectFields { mFloatValue: f32::from_bits(0x7fc0_0012), ..Default::default() };
        let before = stored;
        let mut local = before;
        local.mPlayer = 4;
        super::write_back_numbers(&mut stored, before, local, super::effect_key);
        assert_eq!(stored.mPlayer, 4);
        assert_eq!(stored.mFloatValue.to_bits(), 0x7fc0_0012);
        for bits in [0x7fc0_0013, 0, 0x8000_0000] {
            let before = stored;
            local.mFloatValue = f32::from_bits(bits);
            super::write_back_numbers(&mut stored, before, local, super::effect_key);
            assert_eq!(stored.mFloatValue.to_bits(), bits);
        }
    }

    #[test]
    fn list_slots_pass_the_entry_after_the_selection() {
        assert_eq!(list_op(EE_SCREENS_SESC_MOVE_UP, 5), Some((EE_SCREENS_SEOB_SM_UP, 5)));
        assert_eq!(list_op(EE_SCREENS_SESC_SORT, 5), Some((EE_SCREENS_SEOB_SM_SORT, 0)));
        assert_eq!(list_op(EE_SCREENS_SESC_LOAD, 5), None);
        let screen = EffectScreen { ty: AtomicU32::new(3), owner: crate::sim_world::cell(), types: Default::default() };
        let mut h = log(screen.owner, 0);
        screen.owner.command(|sim_world| screen.call(&mut h, EE_SCREENS_SESC_ACTIVATE, 0, sim_world));
        assert!(screen.types.model.lock().trigger_draft.effect_choices[5].bounds.is_some());
        h.ops.clear();
        assert!(screen.types.model.lock().trigger_draft.effect_captions[..3].iter().all(|label| label.visible));
        screen.owner.command(|sim_world| screen.call(&mut h, EE_SCREENS_SESC_DELETE, 2, sim_world));
        assert_eq!(h.ops[0].0, EE_SCREENS_SEET_OP_LIST);
        assert_eq!((h.ops[0].2[2], h.ops[0].2[3]), (EE_SCREENS_SEOB_SM_DELETE, 3));
        assert!(screen.types.model.lock().trigger_draft.effect_choices[5].bounds.is_none());
        assert_eq!(h.ops.len(), 1);
        let draft = &screen.types.model.lock().trigger_draft;
        assert!(draft.effect_captions[..3].iter().all(|label| !label.visible));
    }

    #[test]
    fn effect_store_writes_the_type_and_the_texts() {
        let screen = EffectScreen { ty: AtomicU32::new(0), owner: crate::sim_world::cell(), types: Default::default() };
        let mut h = log(screen.owner, 4);
        screen.owner.command(|sim_world| screen.call(&mut h, EE_SCREENS_SESC_STORE, 0, sim_world));
        // the type written back to the effect in the scenario store, by its id
        assert_eq!(screen.owner.command(|sim_world| effect_type(&h, sim_world)), 0);
        let ops: Vec<u32> = h.ops.iter().map(|o| o.0).collect();
        assert_eq!(
            ops,
            [
                EE_SCREENS_SEET_OP_ENTRY,
                EE_SCREENS_SEET_OP_NAME_BOX,
                EE_SCREENS_SEET_OP_SET_EFFECT_TEXT,
                EE_SCREENS_SEET_OP_TEXT_BOX,
                EE_SCREENS_SEET_OP_SET_EFFECT_TEXT
            ]
        );
    }

    /// The Switch Trigger type's Change Action stores the picked trigger and state into the effect in the scenario
    /// store (the original wrote through; a copy without the write-back lost them).
    #[test]
    fn switch_trigger_change_action_writes_the_trigger_and_state_back() {
        let owner = crate::sim_world::cell();
        let screen = EffectScreen { ty: AtomicU32::new(3), owner, types: Default::default() };
        let mut h = log(screen.owner, 3);
        screen.owner.command(|sim_world| screen.call(&mut h, EE_SCREENS_SESC_ACTIVATE, 0, sim_world));
        screen.types.model.lock().trigger_draft.effect_choices[5].select(3);
        {
            let target = &mut screen.types.model.lock().trigger_draft.effect_targets.choices[0];
            target.lines = vec![Vec::new(); 6].into();
            target.select(5);
        }
        screen.owner.command(|sim_world| screen.call(&mut h, EE_SCREENS_SESC_CHANGE_ACTION, 0, sim_world));
        let numbers =
            screen.owner.command(|sim_world| Fields::read(owner, h.effect, sim_world)).unwrap().effect().unwrap();
        assert_eq!((numbers.mTrigger, numbers.mTriggerState, numbers.mType), (5, 3, 3));
    }

    #[test]
    fn change_type_does_nothing_for_the_shown_type() {
        let screen = EffectScreen { ty: AtomicU32::new(3), owner: crate::sim_world::cell(), types: Default::default() };
        screen.types.model.lock().trigger_types.effect = 3;
        let mut h = log(screen.owner, 0);
        screen.owner.command(|sim_world| screen.call(&mut h, EE_SCREENS_SESC_CHANGE_TYPE, 0, sim_world));
        assert_eq!(h.ops.len(), 1);
        assert_eq!(screen.ty.load(Ordering::Relaxed), 3);
        // The newly requested type hides the current one before it loads.
        screen.types.model.lock().trigger_types.effect = 1;
        let mut h = log(screen.owner, 0);
        screen.owner.command(|sim_world| screen.call(&mut h, EE_SCREENS_SESC_CHANGE_TYPE, 0, sim_world));
        assert_eq!(screen.ty.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn effect_load_publishes_the_builtin_type() {
        let screen = EffectScreen { ty: AtomicU32::new(3), owner: crate::sim_world::cell(), types: Default::default() };
        let mut h = log(screen.owner, 0);
        screen.owner.command(|sim_world| screen.call(&mut h, EE_SCREENS_SESC_LOAD, 0, sim_world));
        assert_eq!(screen.ty.load(Ordering::Relaxed), 0);
        assert_eq!(screen.types.model.lock().trigger_types.effect, 0);
    }

    #[test]
    fn only_six_types_per_page_are_selectable() {
        let mut types = TriggerTypes::default();
        for n in 0..=8 {
            assert_eq!(TypeChoice::Condition(n).select(&mut types), (2..=7).contains(&n));
            assert_eq!(TypeChoice::Effect(n).select(&mut types), (1..=6).contains(&n));
        }
        assert_eq!(types, TriggerTypes { condition: 7, effect: 6 });
    }

    #[test]
    fn condition_activate_switches_object_to_player_attribute() {
        let screen = ConditionScreen {
            ty: AtomicU32::new(C_OBJECT),
            owner: crate::sim_world::cell(),
            types: Default::default(),
        };
        let mut h = log(screen.owner, 0);
        screen.owner.command(|sim_world| screen.call(&mut h, EE_SCREENS_SESC_ACTIVATE, 0, sim_world));
        assert_eq!(screen.ty.load(Ordering::Relaxed), C_PLAYER_ATTRIBUTE);
        assert!(h.ops.iter().any(|o| o.0 == EE_SCREENS_SEET_OP_PLAYER_COUNT));
    }
}
