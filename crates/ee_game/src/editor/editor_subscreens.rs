//! The condition and effect pages own the current type. The editor model
//! carries the requested type while the previous type hides, so a callback can still
//! access its old fields. Release the model lock before calling the host.

// the entry's `c_ulong`/`c_long` fields are 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use ee_sim::scenario::kinds::{ConditionKind, EffectKind};

use crate::editor::editor_conditions::{ConditionTypes, Cx};
use crate::editor::editor_effects::*;
use crate::editor::editor_form::SharedEditorModel;
use crate::editor::editor_records::Fields;
use crate::editor::editor_tsubs::PageEvent;

/// The types of the selected entries, the two built-in entries' among them, which have no selector. None for a number
/// that no version of the game knew.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TriggerTypes {
    pub condition: Option<ConditionKind>,
    pub effect: Option<EffectKind>,
}

impl Default for TriggerTypes {
    fn default() -> Self {
        Self { condition: Some(ConditionKind::PlayerAttribute), effect: Some(EffectKind::Object) }
    }
}

/// The types that the condition page and the effect page offer, in the order of their menus.
pub const CONDITION_CHOICES: [ConditionKind; 6] = [
    ConditionKind::PlayerAttribute,
    ConditionKind::PlayerTechnology,
    ConditionKind::TriggerAttribute,
    ConditionKind::PlayerDiplomacy,
    ConditionKind::GameAttribute,
    ConditionKind::ChatContains,
];
pub const EFFECT_CHOICES: [EffectKind; 6] = [
    EffectKind::Object,
    EffectKind::Player,
    EffectKind::Trigger,
    EffectKind::Media,
    EffectKind::Game,
    EffectKind::Computer,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeChoice {
    Condition(ConditionKind),
    Effect(EffectKind),
}

impl TypeChoice {
    pub fn select(self, types: &mut TriggerTypes) -> bool {
        match self {
            Self::Condition(kind) if CONDITION_CHOICES.contains(&kind) => types.condition = Some(kind),
            Self::Effect(kind) if EFFECT_CHOICES.contains(&kind) => types.effect = Some(kind),
            _ => return false,
        }
        true
    }
}

type Entry = Option<ScenarioElementId>;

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

fn at<H: DetailHost + ?Sized, F: Default>(h: &mut H, model: SharedEditorModel, entry: Entry) -> Fx<'_, H, F> {
    Fx { h, model, entry, fields: F::default() }
}

/// `Load`'s first lines: the trigger tab's text box shown, its name and text boxes set to the entry's.
fn show_texts<H: DetailHost + ?Sized, F>(c: &mut Fx<H, F>, fields: [RecordText; 2], sim_world: &mut ee_sim::World) {
    let name = c.record_text(fields[0], sim_world);
    let text = c.record_text(fields[1], sim_world);
    let mut model = c.model.edit();
    model.trigger_toolbar.description_visible = true;
    model.trigger_draft.set(false, &name);
    model.trigger_draft.set(true, &text);
}

fn store_texts<H: DetailHost + ?Sized, F>(c: &mut Fx<H, F>, fields: [RecordText; 2], sim_world: &mut ee_sim::World) {
    let (name, text) = {
        let draft = &c.model.edit().trigger_draft;
        (draft.name.clone(), draft.description.clone())
    };
    c.set_record_text(fields[0], &name, sim_world);
    c.set_record_text(fields[1], &text, sim_world);
}

// ---- the condition screen

/// The model-backed condition screen (`EESETSCondition`).
#[derive(Debug)]
pub struct ConditionScreen {
    owner: &'static crate::sim_world::WorldCell,
    pub types: ConditionTypes,
    pub ty: Shown<ConditionKind>,
}

impl ConditionScreen {
    pub(crate) fn new(owner: &'static crate::sim_world::WorldCell, index: &mut u32, model: SharedEditorModel) -> Self {
        *index += 25; // Retain the original form positions of the following screens.
        Self { owner, types: ConditionTypes::new(model), ty: Shown::new(ConditionKind::Object) }
    }

    fn with_cx<H: DetailHost + ?Sized, R>(
        &self,
        h: &mut H,
        entry: Entry,
        f: impl FnOnce(&mut Cx<'_, H>, &mut ee_sim::World) -> R,
        sim_world: &mut ee_sim::World,
    ) -> R {
        // the entry's numbers: a copy out of the scenario store by the entry's id (the default for none or one gone),
        // as the body runs host calls that take the World (the store) themselves; what the body changed is written
        // back, as the original wrote through its pointer (`write_back_numbers`)
        let before = entry.and_then(|id| Fields::read(self.owner, id, sim_world)?.condition()).unwrap_or_default();
        let mut c = Fx { h, model: self.types.model.clone(), entry, fields: before };
        let r = f(&mut c, sim_world);
        let local = c.fields;
        if let Some(id) = entry {
            ({
                let world = &mut *sim_world;
                if let Some(c) = world.scenario_mut().element_mut(id).and_then(|element| element.as_condition_mut()) {
                    write_back_numbers(&mut c.mFields, before, local, std::convert::identity);
                }
            });
        }
        r
    }

    fn cx<'a, H: DetailHost + ?Sized>(&self, h: &'a mut H, entry: Entry) -> Cx<'a, H> {
        at(h, self.types.model.clone(), entry)
    }

    fn entry<H: DetailHost + ?Sized>(&self, h: &mut H, sel: u32, sim_world: &mut ee_sim::World) -> Entry {
        h.entry(sel.wrapping_add(1), sim_world)
    }

    fn type_call<H: DetailHost + ?Sized>(
        &self,
        h: &mut H,
        slot: DetailEvent,
        entry: Entry,
        sim_world: &mut ee_sim::World,
    ) {
        self.with_cx(h, entry, |c, sim_world| self.types.call(c, self.ty.get(), slot, sim_world), sim_world);
    }

    /// What the trigger tab asks of the page with its selection `sel`.
    pub fn event<H: DetailHost + ?Sized>(&self, h: &mut H, event: PageEvent, sel: u32, sim_world: &mut ee_sim::World) {
        if let Some(edit) = event.list_edit(sel.wrapping_add(1)) {
            h.edit_list(edit, sim_world);
            return;
        }
        match event {
            PageEvent::Activate => {
                {
                    let n = h.player_count();
                    let mut model = self.types.model.edit();
                    model.trigger_toolbar.description_visible = false;
                    model.trigger_toolbar.alpha_sort_visible = true;
                    model.trigger_draft.condition_players.count = Some(n.max(0) as u32);
                }
                if matches!(self.ty.get(), Some(ConditionKind::AlwaysTrue | ConditionKind::Object)) {
                    let first = Some(ConditionKind::PlayerAttribute);
                    self.ty.set(first);
                    self.types.model.edit().trigger_types.condition = first;
                }
                self.type_call(h, DetailEvent::Show, None, sim_world);
                self.refresh(h, sel, sim_world);
            }
            PageEvent::Store => {
                // the original reads a missing condition: nothing here
                let Some(e) = self.entry(h, sel, sim_world) else { return };
                self.with_cx(
                    h,
                    Some(e),
                    |c, sim_world| {
                        if !c.fields.is(ConditionKind::AlwaysTrue) {
                            store_texts(c, [RecordText::ConditionName, RecordText::ConditionText], sim_world);
                            self.types.call(c, self.ty.get(), DetailEvent::Store, sim_world);
                            if let Some(kind) = self.ty.get() {
                                c.fields.mType = kind.code();
                            }
                        }
                    },
                    sim_world,
                );
            }
            PageEvent::Load => self.load(h, sel, sim_world),
            PageEvent::Refresh => self.refresh(h, sel, sim_world),
            _ => {}
        }
    }

    /// `ChangeConditionType`: the type chosen in the shared model shown, the entry loaded into it.
    pub fn change_type<H: DetailHost + ?Sized>(&self, h: &mut H, sel: u32, sim_world: &mut ee_sim::World) {
        let e = self.entry(h, sel, sim_world);
        let ty = self.types.model.edit().trigger_types.condition;
        if ty == self.ty.get() {
            return;
        }
        self.type_call(h, DetailEvent::Hide, None, sim_world);
        self.ty.set(ty);
        self.type_call(h, DetailEvent::Show, None, sim_world);
        // the original loads a missing condition: not here
        if e.is_some() {
            self.type_call(h, DetailEvent::Load, e, sim_world);
        }
        self.refresh(h, sel, sim_world);
    }

    /// `Load`: the selected condition's name and text, its type shown and loaded (an object condition keeps its
    /// own screen).
    fn load<H: DetailHost + ?Sized>(&self, h: &mut H, sel: u32, sim_world: &mut ee_sim::World) {
        let Some(e) = self.entry(h, sel, sim_world) else { return };
        let entry_ty = self.with_cx(
            h,
            Some(e),
            |c, sim_world| {
                show_texts(c, [RecordText::ConditionName, RecordText::ConditionText], sim_world);
                ConditionKind::from_code(c.fields.mType)
            },
            sim_world,
        );
        if self.ty.get() != entry_ty {
            self.type_call(h, DetailEvent::Hide, None, sim_world);
            self.ty.set(entry_ty);
            self.types.model.edit().trigger_types.condition = entry_ty;
            if entry_ty != Some(ConditionKind::Object) {
                self.type_call(h, DetailEvent::Show, None, sim_world);
            }
        }
        if entry_ty != Some(ConditionKind::Object) {
            self.type_call(h, DetailEvent::Load, Some(e), sim_world);
            self.refresh(h, sel, sim_world);
        }
    }

    /// `RefreshControls`: a condition still named `<...>` renamed from its type, player, chat text or trigger.
    fn refresh<H: DetailHost + ?Sized>(&self, h: &mut H, sel: u32, sim_world: &mut ee_sim::World) {
        let Some(e) = self.entry(h, sel, sim_world) else { return };
        let mut c = self.cx(h, Some(e));
        if c.record_text(RecordText::ConditionName, sim_world).first() != Some(&b'<') {
            return;
        }
        let Some(ty) = self.ty.get() else { return };
        let type_name = c.string(ty.code() + IDS_TRIGGER_CONDITION_TYPE_BASE, sim_world);
        let mut name = first_word(&type_name).to_vec();
        if matches!(
            ty,
            ConditionKind::PlayerTechnology | ConditionKind::PlayerDiplomacy | ConditionKind::PlayerAttribute
        ) {
            let p = self.types.model.edit().trigger_draft.condition_players.player(0);
            let player = player_name(&mut c, p, sim_world);
            name.push(b' ');
            name.extend_from_slice(&player);
        }
        match ty {
            ConditionKind::ChatContains => {
                name.extend_from_slice(b"=\"");
                let text = self.types.model.edit().trigger_draft.chat.clone();
                name.extend_from_slice(&text);
                name.push(b'"');
            }
            ConditionKind::TriggerAttribute => {
                name.extend_from_slice(self.types.model.edit().trigger_draft.condition_trigger.name());
            }
            _ => {}
        }
        let mut full = b"<".to_vec();
        full.extend_from_slice(&name);
        full.push(b'>');
        c.set_record_text(RecordText::ConditionName, &full, sim_world);
        c.set_name_box(&full);
    }
}

// ---- the effect screen

/// The effect screen (`EESETSEffect`): its controls, types and current type.
#[derive(Debug)]
pub struct EffectScreen {
    owner: &'static crate::sim_world::WorldCell,
    pub types: EffectTypes,
    pub ty: Shown<EffectKind>,
}

impl EffectScreen {
    pub(crate) fn new<H: DetailHost + ?Sized>(
        owner: &'static crate::sim_world::WorldCell,
        h: &mut H,
        index: &mut u32,
        model: SharedEditorModel,
    ) -> EffectScreen {
        // Retain the logical indices of the 49 parameter controls and the title and selector.
        model.edit().trigger_draft.effect_slider_start = Some(*index + 40);
        *index += 51;
        let types = EffectTypes::new(&mut at(h, model, None));
        EffectScreen { owner, types, ty: Shown::new(EffectKind::Object) }
    }

    fn with_fx<H: DetailHost + ?Sized, R>(
        &self,
        h: &mut H,
        entry: Entry,
        f: impl FnOnce(&mut Fx<'_, H>, &mut ee_sim::World) -> R,
        sim_world: &mut ee_sim::World,
    ) -> R {
        // as the condition screen's: the entry's numbers a copy out of the scenario store by id, the body's changes
        // written back (the Switch Trigger type's Change Action sets `mTrigger` / `mTriggerState` here)
        let before = entry.and_then(|id| Fields::read(self.owner, id, sim_world)?.effect()).unwrap_or_default();
        let mut c = Fx { h, model: self.types.model.clone(), entry, fields: before };
        let r = f(&mut c, sim_world);
        let local = c.fields;
        if let Some(id) = entry {
            ({
                let world = &mut *sim_world;
                if let Some(ef) = world.scenario_mut().element_mut(id).and_then(|element| element.as_effect_mut()) {
                    write_back_numbers(&mut ef.mFields, before, local, effect_key);
                }
            });
        }
        r
    }

    fn fx<'a, H: DetailHost + ?Sized>(&self, h: &'a mut H, entry: Entry) -> Fx<'a, H> {
        at(h, self.types.model.clone(), entry)
    }

    fn entry<H: DetailHost + ?Sized>(&self, h: &mut H, sel: u32, sim_world: &mut ee_sim::World) -> Entry {
        h.entry(sel.wrapping_add(1), sim_world)
    }

    fn type_call<H: DetailHost + ?Sized>(
        &self,
        h: &mut H,
        slot: DetailEvent,
        entry: Entry,
        sim_world: &mut ee_sim::World,
    ) {
        self.with_fx(h, entry, |c, sim_world| self.types.call(c, self.ty.get(), slot, sim_world), sim_world);
    }

    /// What the trigger tab asks of the page with its selection `sel`.
    pub fn event<H: DetailHost + ?Sized>(&self, h: &mut H, event: PageEvent, sel: u32, sim_world: &mut ee_sim::World) {
        if let Some(edit) = event.list_edit(sel.wrapping_add(1)) {
            h.edit_list(edit, sim_world);
            if event == PageEvent::Delete {
                self.type_call(h, DetailEvent::Hide, None, sim_world);
            }
            return;
        }
        match event {
            PageEvent::Activate => {
                {
                    let n = h.player_count();
                    for picker in &mut self.types.model.edit().trigger_draft.effect_players {
                        picker.count = n as u32;
                    }
                }
                self.type_call(h, DetailEvent::Show, None, sim_world);
                let toolbar = &mut self.types.model.edit().trigger_toolbar;
                toolbar.description_visible = false;
                toolbar.alpha_sort_visible = true;
            }
            PageEvent::Store => {
                // the original reads a missing effect: nothing here
                let Some(e) = self.entry(h, sel, sim_world) else { return };
                self.with_fx(
                    h,
                    Some(e),
                    |c, sim_world| {
                        store_texts(c, [RecordText::EffectName, RecordText::EffectText], sim_world);
                        self.types.call(c, self.ty.get(), DetailEvent::Store, sim_world);
                        if let Some(kind) = self.ty.get() {
                            c.fields.mType = kind.code();
                        }
                    },
                    sim_world,
                );
            }
            PageEvent::Load => self.load(h, sel, sim_world),
            PageEvent::Refresh => {
                if let Some(e) = self.entry(h, sel, sim_world) {
                    self.type_call(h, DetailEvent::UpdateName, Some(e), sim_world);
                }
            }
            _ => {}
        }
    }

    /// `ChangeEffectType`: the type chosen in the shared model shown, the entry loaded into it.
    pub fn change_type<H: DetailHost + ?Sized>(&self, h: &mut H, sel: u32, sim_world: &mut ee_sim::World) {
        let e = self.entry(h, sel, sim_world);
        let ty = self.types.model.edit().trigger_types.effect;
        if ty == self.ty.get() {
            return;
        }
        self.type_call(h, DetailEvent::Hide, None, sim_world);
        self.ty.set(ty);
        self.type_call(h, DetailEvent::Show, None, sim_world);
        // the original loads a missing effect: not here
        if e.is_some() {
            self.type_call(h, DetailEvent::Load, e, sim_world);
        }
    }

    /// `ChangeEffectAction`: the type rearranged for the chosen action.
    pub fn change_action<H: DetailHost + ?Sized>(&self, h: &mut H, sel: u32, sim_world: &mut ee_sim::World) {
        // the original passes a missing effect on: not here
        let e = self.entry(h, sel, sim_world);
        if e.is_some() {
            self.type_call(h, DetailEvent::ChangeAction, e, sim_world);
        }
    }

    /// The AI effect's ranges for its chosen attribute.
    pub fn show_ai_attribute<H: DetailHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        let mut c = self.fx(h, None);
        let line = c.choice(1).selected.unwrap_or(u32::MAX);
        self.types.ai.show_ranges(&mut c, line, sim_world);
    }

    pub fn choose_radio<H: DetailHost + ?Sized>(&self, h: &mut H, index: usize, sim_world: &mut ee_sim::World) {
        self.fx(h, None).choose_radio(index, sim_world);
    }

    /// `Load`: the selected effect's name and text, its type shown and loaded.
    fn load<H: DetailHost + ?Sized>(&self, h: &mut H, sel: u32, sim_world: &mut ee_sim::World) {
        let Some(e) = self.entry(h, sel, sim_world) else { return };
        let entry_ty = self.with_fx(
            h,
            Some(e),
            |c, sim_world| {
                show_texts(c, [RecordText::EffectName, RecordText::EffectText], sim_world);
                EffectKind::from_code(c.fields.mType)
            },
            sim_world,
        );
        self.type_call(h, DetailEvent::Hide, None, sim_world);
        self.ty.set(entry_ty);
        self.types.model.edit().trigger_types.effect = entry_ty;
        if entry_ty.is_some_and(|kind| kind != EffectKind::None) {
            self.type_call(h, DetailEvent::Show, None, sim_world);
        }
        self.type_call(h, DetailEvent::Load, Some(e), sim_world);
    }
}

#[cfg(test)]
mod tests {
    use ee_sim::scenario::fields::EeScenarioEffectFields;

    use super::*;

    /// Use real scenario records and capture list edits and selection lookups.
    struct Log {
        owner: &'static crate::sim_world::WorldCell,
        edits: Vec<ListEdit>,
        lookups: Vec<u32>,
        player_requests: usize,
        effect: ee_sim::ids::ScenarioElementId,
    }

    impl Drop for Log {
        fn drop(&mut self) {
            self.owner.update(std::panic::Location::caller(), |world| world.scenario_mut().remove_element(self.effect));
        }
    }

    impl DetailHost for Log {
        fn string(&mut self, _: u32) -> Vec<u8> {
            Vec::new()
        }
        fn entry(&mut self, index: u32, _: &ee_sim::World) -> Option<ScenarioElementId> {
            self.lookups.push(index);
            Some(self.effect)
        }
        fn edit_list(&mut self, edit: ListEdit, _: &mut ee_sim::World) {
            self.edits.push(edit)
        }
        fn player_count(&mut self) -> i32 {
            self.player_requests += 1;
            0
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
        Log { owner, edits: Vec::new(), lookups: Vec::new(), player_requests: 0, effect }
    }

    fn effect_type(h: &Log, sim_world: &ee_sim::World) -> u32 {
        Fields::read(h.owner, h.effect, sim_world).unwrap().effect().unwrap().mType
    }

    #[test]
    fn model_selectors_keep_the_following_control_indices() {
        let owner = crate::sim_world::cell();
        let mut empty = log(owner, 0);
        let mut index = 151;
        let model = SharedEditorModel::default();
        let _condition = ConditionScreen::new(owner, &mut index, model.clone());
        assert_eq!(index, 176);
        let _effect = EffectScreen::new(owner, &mut empty, &mut index, model.clone());
        assert_eq!(model.edit().trigger_draft.effect_slider_start, Some(216));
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
        let screen = EffectScreen {
            ty: Shown::new(EffectKind::Trigger),
            owner: crate::sim_world::cell(),
            types: Default::default(),
        };
        let mut h = log(screen.owner, 0);
        screen.owner.command(|sim_world| screen.event(&mut h, PageEvent::Activate, 0, sim_world));
        assert!(screen.types.model.edit().trigger_draft.effect_choices[5].bounds.is_some());
        h.edits.clear();
        assert!(screen.types.model.edit().trigger_draft.effect_captions[..3].iter().all(|label| label.visible));
        screen.owner.command(|sim_world| screen.event(&mut h, PageEvent::Delete, 2, sim_world));
        assert_eq!(h.edits, [ListEdit::Delete(3)]);
        assert!(screen.types.model.edit().trigger_draft.effect_choices[5].bounds.is_none());
        assert!(h.lookups.is_empty());
        let draft = &screen.types.model.edit().trigger_draft;
        assert!(draft.effect_captions[..3].iter().all(|label| !label.visible));
    }

    #[test]
    fn effect_store_writes_the_type_and_the_texts() {
        let screen = EffectScreen {
            ty: Shown::new(EffectKind::None),
            owner: crate::sim_world::cell(),
            types: Default::default(),
        };
        let mut h = log(screen.owner, 4);
        {
            let draft = &mut screen.types.model.edit().trigger_draft;
            draft.set(false, b"Entry");
            draft.set(true, b"Description");
        }
        screen.owner.command(|sim_world| screen.event(&mut h, PageEvent::Store, 0, sim_world));
        // the type written back to the effect in the scenario store, by its id
        assert_eq!(screen.owner.command(|sim_world| effect_type(&h, sim_world)), 0);
        assert_eq!(h.lookups, [1]);
        screen.owner.command(|world| {
            assert_eq!(RecordText::EffectName.read(screen.owner, h.effect, world).unwrap(), b"Entry");
            assert_eq!(RecordText::EffectText.read(screen.owner, h.effect, world).unwrap(), b"Description");
        });
    }

    /// The Switch Trigger type's Change Action stores the picked trigger and state into the effect in the scenario
    /// store (the original wrote through; a copy without the write-back lost them).
    #[test]
    fn switch_trigger_change_action_writes_the_trigger_and_state_back() {
        let owner = crate::sim_world::cell();
        let screen = EffectScreen { ty: Shown::new(EffectKind::Trigger), owner, types: Default::default() };
        let mut h = log(screen.owner, 3);
        screen.owner.command(|sim_world| screen.event(&mut h, PageEvent::Activate, 0, sim_world));
        screen.types.model.edit().trigger_draft.effect_choices[5].select(3);
        {
            let target = &mut screen.types.model.edit().trigger_draft.effect_targets.choices[0];
            target.lines = vec![Vec::new(); 6].into();
            target.select(5);
        }
        screen.owner.command(|sim_world| screen.change_action(&mut h, 0, sim_world));
        let numbers =
            screen.owner.command(|sim_world| Fields::read(owner, h.effect, sim_world)).unwrap().effect().unwrap();
        assert_eq!((numbers.mTrigger, numbers.mTriggerState, numbers.mType), (5, 3, 3));
    }

    #[test]
    fn change_type_does_nothing_for_the_shown_type() {
        let screen = EffectScreen {
            ty: Shown::new(EffectKind::Trigger),
            owner: crate::sim_world::cell(),
            types: Default::default(),
        };
        screen.types.model.edit().trigger_types.effect = Some(EffectKind::Trigger);
        let mut h = log(screen.owner, 0);
        screen.owner.command(|sim_world| screen.change_type(&mut h, 0, sim_world));
        assert_eq!(h.lookups, [1]);
        assert_eq!(screen.ty.get(), Some(EffectKind::Trigger));
        // The newly requested type hides the current one before it loads.
        screen.types.model.edit().trigger_types.effect = Some(EffectKind::Object);
        let mut h = log(screen.owner, 0);
        screen.owner.command(|sim_world| screen.change_type(&mut h, 0, sim_world));
        assert_eq!(screen.ty.get(), Some(EffectKind::Object));
    }

    #[test]
    fn effect_load_publishes_the_builtin_type() {
        let screen = EffectScreen {
            ty: Shown::new(EffectKind::Trigger),
            owner: crate::sim_world::cell(),
            types: Default::default(),
        };
        let mut h = log(screen.owner, 0);
        screen.owner.command(|sim_world| screen.event(&mut h, PageEvent::Load, 0, sim_world));
        assert_eq!(screen.ty.get(), Some(EffectKind::None));
        assert_eq!(screen.types.model.edit().trigger_types.effect, Some(EffectKind::None));
    }

    #[test]
    fn only_six_types_per_page_are_selectable() {
        let mut types = TriggerTypes::default();
        for &kind in ConditionKind::ALL {
            assert_eq!(TypeChoice::Condition(kind).select(&mut types), kind.code() >= 2);
        }
        for &kind in EffectKind::ALL {
            assert_eq!(TypeChoice::Effect(kind).select(&mut types), kind.code() >= 1);
        }
        let last = TriggerTypes { condition: Some(ConditionKind::ChatContains), effect: Some(EffectKind::Computer) };
        assert_eq!(types, last);
    }

    #[test]
    fn condition_refresh_updates_generated_names_and_preserves_custom_names() {
        struct Labels(ScenarioElementId);
        impl DetailHost for Labels {
            fn entry(&mut self, index: u32, _: &ee_sim::World) -> Option<ScenarioElementId> {
                assert_eq!(index, 1);
                Some(self.0)
            }
            fn string(&mut self, id: u32) -> Vec<u8> {
                match id {
                    IDS_TRIGGER_PLAYER => b"Player %lu".to_vec(),
                    _ if id == IDS_TRIGGER_CONDITION_TYPE_BASE + ConditionKind::PlayerAttribute.code() => {
                        b"Player-Attribute".to_vec()
                    }
                    _ => panic!("unexpected string {id}"),
                }
            }
            fn edit_list(&mut self, _: ListEdit, _: &mut ee_sim::World) {
                unreachable!()
            }
        }
        let screen = ConditionScreen {
            ty: Shown::new(ConditionKind::PlayerAttribute),
            owner: crate::sim_world::cell(),
            types: Default::default(),
        };
        {
            let players = &mut screen.types.model.edit().trigger_draft.condition_players;
            players.count = Some(2);
            players.set_player(0, 7);
        }
        let world = &mut ee_sim::World::new();
        let id = world.scenario_mut().new_element(ee_sim::scenario::lists::ScenarioElementKind::Conditions);
        let mut host = Labels(id);
        for (old, want) in [("<Condition1>", "<Player-Attribute Player 1>"), ("Custom", "Custom")] {
            Edit::Text(RecordText::ConditionName, old.as_bytes()).apply(world.scenario_mut(), id).unwrap();
            screen.types.model.edit().trigger_draft.set(false, old.as_bytes());
            screen.refresh(&mut host, 0, world);
            assert_eq!(RecordText::ConditionName.read(screen.owner, id, world).unwrap(), want.as_bytes());
            assert_eq!(&*screen.types.model.edit().trigger_draft.name, want.as_bytes());
        }
    }

    #[test]
    fn condition_activate_switches_object_to_player_attribute() {
        let screen = ConditionScreen {
            ty: Shown::new(ConditionKind::Object),
            owner: crate::sim_world::cell(),
            types: Default::default(),
        };
        let mut h = log(screen.owner, 0);
        screen.owner.command(|sim_world| screen.event(&mut h, PageEvent::Activate, 0, sim_world));
        assert_eq!(screen.ty.get(), Some(ConditionKind::PlayerAttribute));
        assert_eq!(h.player_requests, 1);
    }
}
