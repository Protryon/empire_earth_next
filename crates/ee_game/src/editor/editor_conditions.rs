//! The scenario editor's condition pages. The trigger draft supplies every field to the iced
//! view. Loading and storing translate between the draft and the scenario entry. Release model
//! locks before host calls, which may re-enter the editor.

// the entry's `c_ulong`/`c_long` fields are 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use ee_sim::scenario::fields::EeScenarioConditionFields;
use ee_sim::scenario::kinds::ConditionKind;

use crate::editor::editor_effects::*;
use crate::editor::editor_form::SharedEditorModel;
use crate::editor::editor_tscreen::ConditionChoice;

/// One call's context over a condition.
pub type Cx<'a, H> = Fx<'a, H, EeScenarioConditionFields>;

/// The condition pages reuse caption positions. Hidden captions keep their last text and
/// alignment for the editor replay, but do not participate in layout.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConditionCaptions {
    pub items: [ConditionCaption; 4],
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConditionCaption {
    pub rect: [i32; 4],
    pub visible: bool,
    pub alignment: Option<TextAlignment>,
    text: CaptionText,
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
enum CaptionText {
    #[default]
    Empty,
    Localized(u32),
    Hour,
}

impl ConditionCaption {
    pub fn text(&self, hour: i32, translate: impl FnOnce(u32) -> String) -> String {
        match self.text {
            CaptionText::Empty => String::new(),
            CaptionText::Localized(id) => translate(id),
            CaptionText::Hour => hour.to_string(),
        }
    }
}

impl ConditionCaptions {
    fn hide(&mut self, ty: Option<ConditionKind>) {
        for caption in &mut self.items {
            caption.visible = false;
        }
        if matches!(ty, Some(ConditionKind::PlayerDiplomacy | ConditionKind::GameAttribute)) {
            self.items[1].alignment = Some(TextAlignment::Left);
            self.items[2].alignment = Some(TextAlignment::Left);
        }
    }

    fn show(&mut self, ty: Option<ConditionKind>) {
        use CaptionText::{Hour, Localized};
        let mut put = |index: usize, text, x: i32, y: i32, width: i32, center: bool| {
            let caption = &mut self.items[index];
            caption.rect = [x, y, x + width, y + 20];
            caption.visible = true;
            caption.text = text;
            if center {
                caption.alignment = Some(TextAlignment::Center);
            }
        };
        let title = match ty {
            Some(ConditionKind::PlayerAttribute) => {
                put(2, Localized(IDS_S), 155, 646, 10, true);
                IDS_PLAYER_ATTRIBUTE_CONDITION_DETAILS
            }
            Some(ConditionKind::PlayerTechnology) => {
                put(1, Localized(IDS_HAS_RESEARCHED), 163, 646, 200, false);
                IDS_PLAYER_CONDITION_DETAILS
            }
            Some(ConditionKind::TriggerAttribute) => {
                put(1, Localized(IDS_TRIGGER_EDITOR_TRIGGER), 14, 641, 290, false);
                IDS_TRIGGER_CONDITION_ATTRIBUTES
            }
            Some(ConditionKind::PlayerDiplomacy) => {
                put(1, Localized(IDS_DIPLOMACY_TOWARDS), 163, 644, 323, true);
                put(2, Localized(IDS_IS), 314, 666, 20, true);
                put(3, Localized(IDS_SE_PLAYER), 4, 644, 150, false);
                IDS_DIPLOMACY_CONDITION_DETAILS
            }
            Some(ConditionKind::GameAttribute) => {
                put(1, Localized(IDS_TRIGGER_EDITOR_MIN), 264, 668, 60, true);
                put(2, Localized(IDS_TRIGGER_EDITOR_MAX), 334, 668, 60, true);
                put(3, Hour, 594, 668, 20, true);
                IDS_GAME_CONDITION_DETAILS
            }
            Some(ConditionKind::ChatContains) => IDS_GAME_CHAT,
            Some(ConditionKind::AlwaysTrue | ConditionKind::Object) | None => return,
        };
        put(0, Localized(title), 4, 616, 300, false);
    }
}

/// The shared condition draft and the technologies listed on first display.
#[derive(Debug, Default)]
pub struct ConditionTypes {
    pub(crate) model: SharedEditorModel,
    pub techs: ChoiceIds,
}

impl ConditionTypes {
    pub(crate) fn new(model: SharedEditorModel) -> Self {
        Self { model, ..Default::default() }
    }

    /// The type `ty`'s slot (`DetailEvent::Store`, `_HIDE`, `_LOAD`, `_SHOW`).
    pub fn call<H: DetailHost + ?Sized>(
        &self,
        c: &mut Cx<H>,
        ty: Option<ConditionKind>,
        slot: DetailEvent,
        sim_world: &mut ee_sim::World,
    ) {
        match slot {
            DetailEvent::Show => self.model.lock().trigger_draft.condition_captions.show(ty),
            DetailEvent::Hide => {
                let mut model = self.model.lock();
                model.trigger_draft.condition_captions.hide(ty);
                model.trigger_draft.condition_players.lines = [None; 2];
                for choice in &mut model.trigger_draft.choices {
                    choice.visible = false;
                }
            }
            _ => {}
        }
        match ty {
            Some(ConditionKind::PlayerAttribute) => self.player_attribute(c, slot, sim_world),
            Some(ConditionKind::PlayerTechnology) => self.player_technology(c, slot, sim_world),
            Some(ConditionKind::TriggerAttribute) => trigger_attribute(c, &self.model, slot, sim_world),
            Some(ConditionKind::PlayerDiplomacy) => diplomacy(c, &self.model, slot, sim_world),
            Some(ConditionKind::GameAttribute) => game(c, &self.model, slot, sim_world),
            Some(ConditionKind::ChatContains) => chat(c, &self.model, slot, sim_world),
            // The editor model hides the built-in entry controls.
            Some(ConditionKind::AlwaysTrue | ConditionKind::Object) | None => {}
        }
    }

    /// `EESETSCTPlayerResearch`: a player has researched a technology.
    fn player_technology<H: DetailHost + ?Sized>(
        &self,
        c: &mut Cx<H>,
        slot: DetailEvent,
        sim_world: &mut ee_sim::World,
    ) {
        match slot {
            DetailEvent::Store => {
                c.fields.mPlayer = self.model.lock().trigger_draft.condition_players.player(0);
                // the original indexes its list with an unset selection when there is none: kept then
                if let Some(s) = self.model.lock().trigger_draft.choices[0].selected {
                    if let Some(t) = self.techs.get(s as usize) {
                        c.fields.mTechnology = t as i32;
                    }
                }
            }
            DetailEvent::Load => {
                let (p, t) = (c.fields.mPlayer, c.fields.mTechnology);
                self.model.lock().trigger_draft.condition_players.set_player(0, p);
                let line = self.techs.position(t as i32).unwrap_or(0);
                self.model.lock().trigger_draft.choices[0].select(line);
            }
            DetailEvent::Show => {
                // listed on the first Show of this object (made with every scenario editor)
                let choice = ConditionChoice::new(c.technology_lines(&self.techs, sim_world), [163, 676, 413, 694]);
                self.model.lock().trigger_draft.choices[0] = choice;
            }
            _ => {}
        }
    }

    /// `EESETSCTPlayerResource`: a player's attribute against an amount or another player's attribute.
    fn player_attribute<H: DetailHost + ?Sized>(
        &self,
        c: &mut Cx<H>,
        slot: DetailEvent,
        sim_world: &mut ee_sim::World,
    ) {
        match slot {
            DetailEvent::Store => {
                c.fields.mPlayer = self.model.lock().trigger_draft.condition_players.player(0);
                if let Some(s) = self.model.lock().trigger_draft.choices[0].selected {
                    c.fields.mAttribute = s as u32;
                }
                if let Some(s) = self.model.lock().trigger_draft.choices[1].selected {
                    c.fields.mOperator = s as u32;
                }
                c.fields.mAmount = self.model.lock().trigger_draft.number(0);
                c.fields.mOtherPlayer = self.model.lock().trigger_draft.condition_players.player(1);
                if let Some(s) = self.model.lock().trigger_draft.choices[2].selected {
                    c.fields.mOtherAttribute = s as u32;
                }
                c.fields.mUsesPlayerAttribute = self.model.lock().trigger_draft.compare_player_attribute;
            }
            DetailEvent::Load => {
                let e = c.fields;
                self.model.lock().trigger_draft.condition_players.set_player(0, e.mPlayer);
                self.model.lock().trigger_draft.choices[0].select(e.mAttribute as usize);
                self.model.lock().trigger_draft.choices[1].select(e.mOperator as usize);
                self.model.lock().trigger_draft.set_number(0, &e.mAmount.to_string());
                self.model.lock().trigger_draft.condition_players.set_player(1, e.mOtherPlayer);
                self.model.lock().trigger_draft.choices[2].select(e.mOtherAttribute as usize);
                self.model.lock().trigger_draft.set_comparison(e.mUsesPlayerAttribute);
            }
            DetailEvent::Show => {
                let first = ConditionChoice::new(attribute_names(c, sim_world), [167, 646, 292, 664]);
                let second = ConditionChoice { rect: [506, 670, 631, 688], ..first.clone() };
                let operators = ConditionChoice::new(
                    (0..5).map(|i| c.string(IDS_TRIGGER_COMPARISON_FIRST + i, sim_world)),
                    [297, 646, 347, 664],
                );
                self.model.lock().trigger_draft.choices = [first, operators, second];
                self.model.lock().trigger_draft.set_number(0, "0");
                self.model.lock().trigger_draft.set_comparison(false);
            }
            _ => {}
        }
    }
}

/// The player attribute type's attributes: the resources, ten variables ("Variable0".."Variable9"), each resource
/// sent and received, the statistics (two of them under the last statistic's name), the player settings.
fn attribute_names<H: DetailHost + ?Sized>(c: &mut Cx<H>, sim_world: &mut ee_sim::World) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    for id in IDS_TRIGGER_RESOURCE_FIRST..=IDS_TRIGGER_RESOURCE_FIRST + 10 {
        out.push(c.string(id, sim_world));
    }
    let variable = c.string(IDS_VARIABLE, sim_world);
    for i in 0..10 {
        let mut v = variable.clone();
        v.extend_from_slice(i.to_string().as_bytes());
        out.push(v);
    }
    for id in IDS_RESOURCE_NAME_FIRST..=IDS_RESOURCE_NAME_IRON {
        let name = c.string(id, sim_world);
        for what in [IDS_SENT, IDS_RECEIVED] {
            let word = c.string(what, sim_world);
            let mut v = name.clone();
            v.push(b' ');
            v.extend_from_slice(&word);
            out.push(v);
        }
    }
    for id in IDS_BUILDINGS_LOST..=IDS_STAT_FOR_FUTURE_USE6 {
        let k = id - IDS_VARIABLE;
        out.push(c.string(if k != 0x16 && k != 0x17 { id } else { IDS_STAT_FOR_FUTURE_USE6 }, sim_world));
    }
    for id in IDS_TRIGGER_PLAYER_SETTING_FIRST..=IDS_TRIGGER_PLAYER_SETTING_FIRST + 5 {
        out.push(c.string(id, sim_world));
    }
    out
}

/// `EESETSCTChatMessage`: a chat message contains a text.
fn chat<H: DetailHost + ?Sized>(
    c: &mut Cx<H>,
    model: &SharedEditorModel,
    slot: DetailEvent,
    sim_world: &mut ee_sim::World,
) {
    match slot {
        DetailEvent::Store => {
            let text = model.lock().trigger_draft.chat.clone();
            c.set_record_text(RecordText::ConditionChat, &text, sim_world);
        }
        DetailEvent::Load => {
            let text = c.record_text(RecordText::ConditionChat, sim_world);
            model.lock().trigger_draft.set_chat(&text);
        }
        DetailEvent::Show => {
            model.lock().trigger_draft.set_chat(b"");
        }
        _ => {}
    }
}

/// `EESETSCTDiplomacy`: a player's diplomacy towards another.
fn diplomacy<H: DetailHost + ?Sized>(
    c: &mut Cx<H>,
    model: &SharedEditorModel,
    slot: DetailEvent,
    sim_world: &mut ee_sim::World,
) {
    match slot {
        DetailEvent::Store => {
            c.fields.mPlayer = model.lock().trigger_draft.condition_players.player(0);
            c.fields.mOtherPlayer = model.lock().trigger_draft.condition_players.player(1);
            if let Some(s) = model.lock().trigger_draft.choices[0].selected {
                c.fields.mDiplomacy = s as u32;
            }
        }
        DetailEvent::Load => {
            let e = c.fields;
            model.lock().trigger_draft.condition_players.set_player(0, e.mPlayer);
            model.lock().trigger_draft.condition_players.set_player(1, e.mOtherPlayer);
            model.lock().trigger_draft.choices[0].select(e.mDiplomacy as usize);
        }
        DetailEvent::Show => {
            let choice = ConditionChoice::new(
                (IDS_ALLIED..=IDS_TRIGGER_ENEMY).map(|id| c.string(id, sim_world)),
                [336, 666, 486, 684],
            );
            model.lock().trigger_draft.choices[0] = choice;
        }
        _ => {}
    }
}

/// `EESETSCTGame`: the difficulty, an elapsed time window and the hour.
fn game<H: DetailHost + ?Sized>(
    c: &mut Cx<H>,
    model: &SharedEditorModel,
    slot: DetailEvent,
    sim_world: &mut ee_sim::World,
) {
    match slot {
        DetailEvent::Store => {
            let [difficulty, elapsed, hour] = model.lock().trigger_draft.condition_checks;
            c.fields.mUsesDifficulty = difficulty;
            if let Some(s) = model.lock().trigger_draft.choices[0].selected {
                c.fields.mDifficulty = s as u32;
            }
            c.fields.mUsesElapsedTime = elapsed;
            {
                let model = model.lock();
                c.fields.mMinTime = model.trigger_draft.number(0);
                c.fields.mMaxTime = model.trigger_draft.number(1);
            }
            // a typed minimum above the maximum raises the maximum
            if c.fields.mMinTime > c.fields.mMaxTime {
                c.fields.mMaxTime = c.fields.mMinTime;
            }
            c.fields.mUsesHour = hour;
            c.fields.mHour = model.lock().trigger_draft.hour.value() as u32;
        }
        DetailEvent::Load => {
            let e = c.fields;
            model.lock().trigger_draft.choices[0].select(e.mDifficulty as usize);
            {
                let mut model = model.lock();
                model.trigger_draft.condition_checks = [e.mUsesDifficulty, e.mUsesElapsedTime, e.mUsesHour];
                model.trigger_draft.hour.set(e.mHour as i32);
                model.trigger_draft.set_number(0, &e.mMinTime.to_string());
                model.trigger_draft.set_number(1, &e.mMaxTime.to_string());
            }
            model.lock().trigger_draft.show_game_fields();
        }
        DetailEvent::Show => {
            let choice = ConditionChoice::new(
                (IDS_TRIGGER_EASY..=IDS_TRIGGER_HARD).map(|id| c.string(id, sim_world)),
                [14, 668, 214, 686],
            );
            model.lock().trigger_draft.choices[0] = choice;
            model.lock().trigger_draft.condition_numbers = ["0".into(), "0".into()];
            model.lock().trigger_draft.show_game_fields();
        }
        _ => {}
    }
}

/// `EESETSCTTriggerAttribute`: a trigger is on or has fired.
fn trigger_attribute<H: DetailHost + ?Sized>(
    c: &mut Cx<H>,
    model: &SharedEditorModel,
    slot: DetailEvent,
    sim_world: &mut ee_sim::World,
) {
    match slot {
        DetailEvent::Store => {
            if let Some(s) = model.lock().trigger_draft.condition_trigger.selected {
                c.fields.mTrigger = s as u32;
            }
            let [on, fired, _] = model.lock().trigger_draft.condition_checks;
            c.fields.mIsTriggerOn = on;
            c.fields.mHasTriggerFired = fired;
        }
        DetailEvent::Load => {
            let e = c.fields;
            model.lock().trigger_draft.condition_trigger.select(e.mTrigger as usize);
            model.lock().trigger_draft.condition_checks[..2].copy_from_slice(&[e.mIsTriggerOn, e.mHasTriggerFired]);
        }
        DetailEvent::Show => {
            let names = c.names(NameList::Triggers, sim_world);
            model.lock().trigger_draft.condition_trigger =
                crate::editor::editor_tscreen::ConditionTrigger { names: names.into(), selected: None };
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Track requests for localized labels and technology choices.
    #[derive(Default)]
    struct Rec {
        strings: Vec<u32>,
        tech_requests: Vec<Vec<i32>>,
        chat: Vec<u8>,
    }

    impl DetailHost for Rec {
        fn technologies(&mut self, kept: &[i32], _sim_world: &mut ee_sim::World) -> Vec<(i32, Vec<u8>)> {
            self.tech_requests.push(kept.to_vec());
            let ids = if kept.is_empty() { &[100, 101, 102][..] } else { kept };
            ids.iter().map(|&id| (id, format!("s{id}").into_bytes())).collect()
        }

        fn string(&mut self, id: u32) -> Vec<u8> {
            self.strings.push(id);
            format!("s{id}").into_bytes()
        }
        fn edit_list(&mut self, _: ListEdit, _: &mut ee_sim::World) {
            unreachable!()
        }
    }

    fn run(
        ty: ConditionKind,
        slot: DetailEvent,
        fields: &mut EeScenarioConditionFields,
        types: &ConditionTypes,
        sim_world: &mut ee_sim::World,
    ) -> Rec {
        let mut h = Rec::default();
        let id = sim_world.scenario_mut().new_element(ee_sim::scenario::lists::ScenarioElementKind::Conditions);
        let mut c = Cx { model: types.model.clone(), h: &mut h, entry: Some(id), fields: *fields };
        c.set_record_text(RecordText::ConditionChat, b"caf\xe9", sim_world);
        types.call(&mut c, Some(ty), slot, sim_world);
        *fields = c.fields;
        h.chat = c.record_text(RecordText::ConditionChat, sim_world);
        sim_world.scenario_mut().remove_element(id);
        h
    }

    #[test]
    fn changing_page_hides_previous_text_and_resets_alignments() {
        let mut captions = ConditionCaptions::default();
        captions.show(Some(ConditionKind::GameAttribute));
        assert_eq!(captions.items[3].text(12, |_| unreachable!()), "12");
        captions.hide(Some(ConditionKind::GameAttribute));
        captions.show(Some(ConditionKind::ChatContains));
        assert_eq!(captions.items.map(|c| c.visible), [true, false, false, false]);
        assert_eq!(captions.items[1].alignment, Some(TextAlignment::Left));
        assert_eq!(captions.items[3].alignment, Some(TextAlignment::Center));
        assert_eq!(captions.items[0].text(0, |id| id.to_string()), IDS_GAME_CHAT.to_string());
    }

    #[test]
    fn condition_trigger_preserves_source_bytes_and_ignores_missing_rows() {
        let sim_world = &mut ee_sim::World::new();
        let types = ConditionTypes::default();
        let mut f = EeScenarioConditionFields { mTrigger: 1, ..Default::default() };
        types.model.lock().trigger_draft.condition_trigger.names = vec![b"<First>".to_vec(), vec![0xe9]].into();
        run(ConditionKind::TriggerAttribute, DetailEvent::Load, &mut f, &types, sim_world);
        {
            let mut model = types.model.lock();
            let target = &mut model.trigger_draft.condition_trigger;
            assert_eq!(target.name(), &[0xe9]);
            target.select(7);
            assert_eq!(target.selected, Some(1));
            target.select(0);
        }
        run(ConditionKind::TriggerAttribute, DetailEvent::Store, &mut f, &types, sim_world);
        assert_eq!(f.mTrigger, 0);
    }

    #[test]
    fn game_and_trigger_checks_reload_independently() {
        let sim_world = &mut ee_sim::World::new();
        let types = ConditionTypes::default();
        let mut f = EeScenarioConditionFields {
            mUsesDifficulty: true,
            mUsesHour: true,
            mHasTriggerFired: true,
            ..Default::default()
        };
        run(ConditionKind::GameAttribute, DetailEvent::Load, &mut f, &types, sim_world);
        assert!(types.model.lock().trigger_draft.choices[0].visible);
        let captions = types.model.lock().trigger_draft.condition_captions;
        assert!(!captions.items[1].visible && !captions.items[2].visible && captions.items[3].visible);
        run(ConditionKind::TriggerAttribute, DetailEvent::Load, &mut f, &types, sim_world);
        assert_eq!(types.model.lock().trigger_draft.condition_checks, [false, true, true]);
        f.mHasTriggerFired = false;
        run(ConditionKind::TriggerAttribute, DetailEvent::Store, &mut f, &types, sim_world);
        assert!(!f.mIsTriggerOn && f.mHasTriggerFired);
    }

    #[test]
    fn game_hour_drag_and_page_preserve_thumb_and_clamp_edges() {
        let sim_world = &mut ee_sim::World::new();
        let types = ConditionTypes::default();
        let mut f = EeScenarioConditionFields { mHour: 14, ..Default::default() };
        run(ConditionKind::GameAttribute, DetailEvent::Load, &mut f, &types, sim_world);
        {
            let mut m = types.model.lock();
            let hour = &mut m.trigger_draft.hour;
            assert_eq!(hour.thumb(), [542, 668, 561, 687]);
            hour.drag(544);
            assert_eq!(hour.value(), 14);
            assert_eq!(hour.thumb()[0], 544);
            hour.page(543, 670);
            assert_eq!(hour.value(), 13);
            hour.page(500, 600);
            assert_eq!(hour.value(), 13);
            hour.drag(1);
            assert_eq!(hour.value(), 0);
            hour.drag(600);
            assert_eq!(hour.value(), 23);
            hour.page(591, 680);
            assert_eq!(hour.value(), 23);
        }
        run(ConditionKind::GameAttribute, DetailEvent::Store, &mut f, &types, sim_world);
        assert_eq!(f.mHour, 23);
    }

    #[test]
    fn game_store_raises_the_maximum_and_reads_the_hour() {
        let sim_world = &mut ee_sim::World::new();
        let mut f = EeScenarioConditionFields::default();
        let types = ConditionTypes::default();
        types.model.lock().trigger_draft.condition_checks = [true; 3];
        types.model.lock().trigger_draft.hour.set(9);
        types.model.lock().trigger_draft.choices[0].selected = Some(2);
        types.model.lock().trigger_draft.condition_numbers = ["7".into(), "3".into()];
        run(ConditionKind::GameAttribute, DetailEvent::Store, &mut f, &types, sim_world);
        assert!(f.mUsesDifficulty && f.mUsesElapsedTime && f.mUsesHour);
        assert_eq!((f.mDifficulty, f.mMinTime, f.mMaxTime, f.mHour), (2, 7, 7, 9));
    }

    #[test]
    fn research_lists_once_and_stores_the_picked_technology() {
        let sim_world = &mut ee_sim::World::new();
        let types = ConditionTypes::default();
        let mut f = EeScenarioConditionFields::default();
        let h = run(ConditionKind::PlayerTechnology, DetailEvent::Show, &mut f, &types, sim_world);
        assert_eq!(types.techs.snapshot(), vec![100, 101, 102]);
        assert_eq!(h.tech_requests, [Vec::<i32>::new()]);
        assert_eq!(&*types.model.lock().trigger_draft.choices[0].lines, &["s100", "s101", "s102"]);
        let h = run(ConditionKind::PlayerTechnology, DetailEvent::Show, &mut f, &types, sim_world);
        assert_eq!(h.tech_requests, [vec![100, 101, 102]]);
        types.model.lock().trigger_draft.choices[0].select(2);
        types.model.lock().trigger_draft.condition_players.count = Some(2);
        types.model.lock().trigger_draft.condition_players.set_player(0, 3);
        run(ConditionKind::PlayerTechnology, DetailEvent::Store, &mut f, &types, sim_world);
        assert_eq!((f.mPlayer, f.mTechnology), (3, 102));
        // a technology not in the list loads as the first line
        f.mTechnology = 5;
        run(ConditionKind::PlayerTechnology, DetailEvent::Load, &mut f, &types, sim_world);
        assert_eq!(types.model.lock().trigger_draft.choices[0].selected, Some(0));
    }

    #[test]
    fn attribute_list_has_the_originals_entries() {
        let sim_world = &mut ee_sim::World::new();
        let types = ConditionTypes::default();
        let mut f = EeScenarioConditionFields::default();
        run(ConditionKind::PlayerAttribute, DetailEvent::Show, &mut f, &types, sim_world);
        let model = types.model.lock();
        let choices = &model.trigger_draft.choices;
        let lines = &choices[0].lines;
        assert!(std::sync::Arc::ptr_eq(lines, &choices[2].lines));
        // 11 resources, 10 variables, 5 resources sent and received, 30 statistics, 6 settings; both combo boxes
        let n = 11 + 10 + 10 + (IDS_STAT_FOR_FUTURE_USE6 - IDS_BUILDINGS_LOST + 1) as usize + 6;
        assert_eq!(lines.len(), n);
        assert_eq!(lines[11], format!("s{IDS_VARIABLE}0"));
        assert_eq!(lines[21], format!("s{IDS_RESOURCE_NAME_FIRST} s{IDS_SENT}"));
        // statistics 0x16 and 0x17 past the variable string read the last statistic's name
        let stat = |id: u32| lines[31 + (id - IDS_BUILDINGS_LOST) as usize].clone();
        assert_eq!(stat(IDS_VARIABLE + 0x16), format!("s{IDS_STAT_FOR_FUTURE_USE6}"));
        assert_eq!(stat(IDS_VARIABLE + 0x15), format!("s{}", IDS_VARIABLE + 0x15));
    }

    #[test]
    fn condition_player_selectors_round_trip_groups_and_numbered_players() {
        let sim_world = &mut ee_sim::World::new();
        let types = ConditionTypes::default();
        types.model.lock().trigger_draft.condition_players.count = Some(2);
        let mut f = EeScenarioConditionFields { mPlayer: 2, mOtherPlayer: 8, ..Default::default() };
        run(ConditionKind::PlayerDiplomacy, DetailEvent::Load, &mut f, &types, sim_world);
        {
            let mut m = types.model.lock();
            let players = &mut m.trigger_draft.condition_players;
            assert_eq!(players.lines, [Some(1), Some(6)]);
            players.select(0, 5);
            players.select(1, 3);
            players.select(1, 7);
        }
        run(ConditionKind::PlayerDiplomacy, DetailEvent::Store, &mut f, &types, sim_world);
        assert_eq!((f.mPlayer, f.mOtherPlayer), (7, 4));
    }

    #[test]
    fn player_attribute_load_and_store_follow_the_comparison_mode() {
        let sim_world = &mut ee_sim::World::new();
        let types = ConditionTypes::default();
        let mut f = EeScenarioConditionFields { mUsesPlayerAttribute: true, ..Default::default() };
        for compare in [true, false] {
            f.mUsesPlayerAttribute = compare;
            run(ConditionKind::PlayerAttribute, DetailEvent::Load, &mut f, &types, sim_world);
            assert_eq!(types.model.lock().trigger_draft.compare_player_attribute, compare);
            assert_eq!(types.model.lock().trigger_draft.choices[2].visible, compare);
            f.mUsesPlayerAttribute = !compare;
            run(ConditionKind::PlayerAttribute, DetailEvent::Store, &mut f, &types, sim_world);
            assert_eq!(f.mUsesPlayerAttribute, compare);
        }
    }

    #[test]
    fn attribute_edits_survive_a_switch_to_diplomacy_and_back() {
        let sim_world = &mut ee_sim::World::new();
        let types = ConditionTypes::default();
        types.model.lock().trigger_draft.condition_players.count = Some(2);
        let mut attribute = EeScenarioConditionFields {
            mPlayer: 7,
            mOtherPlayer: 8,
            mAttribute: 23,
            mOperator: 3,
            mAmount: 150,
            mOtherAttribute: 40,
            mUsesPlayerAttribute: true,
            ..Default::default()
        };
        run(ConditionKind::PlayerAttribute, DetailEvent::Show, &mut attribute, &types, sim_world);
        run(ConditionKind::PlayerAttribute, DetailEvent::Load, &mut attribute, &types, sim_world);
        {
            let mut model = types.model.lock();
            let draft = &mut model.trigger_draft;
            assert_eq!(draft.condition_players.lines, [Some(5), Some(6)]);
            assert_eq!(draft.choices.each_ref().map(|c| c.selected), [Some(23), Some(3), Some(40)]);
            assert!(draft.choices.iter().all(|c| c.visible));
            draft.set_comparison(false);
            assert!(!draft.choices[2].visible);
            draft.choices[0].select(15);
            draft.choices[1].select(4);
            draft.set_number(0, "1234567");
        }
        run(ConditionKind::PlayerAttribute, DetailEvent::Store, &mut attribute, &types, sim_world);
        assert_eq!((attribute.mAttribute, attribute.mOperator, attribute.mAmount), (15, 4, 123456));
        assert!(!attribute.mUsesPlayerAttribute);
        assert_eq!(attribute.mOtherAttribute, 40);
        run(ConditionKind::PlayerAttribute, DetailEvent::Hide, &mut attribute, &types, sim_world);
        let mut diplomacy =
            EeScenarioConditionFields { mPlayer: 2, mOtherPlayer: 7, mDiplomacy: 1, ..Default::default() };
        run(ConditionKind::PlayerDiplomacy, DetailEvent::Show, &mut diplomacy, &types, sim_world);
        run(ConditionKind::PlayerDiplomacy, DetailEvent::Load, &mut diplomacy, &types, sim_world);
        {
            let mut model = types.model.lock();
            let draft = &mut model.trigger_draft;
            assert_eq!(draft.condition_players.lines, [Some(1), Some(5)]);
            assert_eq!(draft.choices.each_ref().map(|c| c.visible), [true, false, false]);
            assert_eq!(draft.choices[0].selected, Some(1));
            draft.choices[0].select(0);
            draft.choices[0].select(100);
        }
        run(ConditionKind::PlayerDiplomacy, DetailEvent::Store, &mut diplomacy, &types, sim_world);
        assert_eq!((diplomacy.mPlayer, diplomacy.mOtherPlayer, diplomacy.mDiplomacy), (2, 7, 0));
        run(ConditionKind::PlayerDiplomacy, DetailEvent::Hide, &mut diplomacy, &types, sim_world);
        run(ConditionKind::PlayerAttribute, DetailEvent::Show, &mut attribute, &types, sim_world);
        run(ConditionKind::PlayerAttribute, DetailEvent::Load, &mut attribute, &types, sim_world);
        let model = types.model.lock();
        let draft = &model.trigger_draft;
        assert_eq!(draft.condition_players.lines, [Some(5), Some(6)]);
        assert_eq!(draft.choices.each_ref().map(|c| c.selected), [Some(15), Some(4), Some(40)]);
        assert_eq!(draft.number(0), 123456);
        assert!(!draft.choices[2].visible);
    }

    #[test]
    fn chat_load_and_store_preserve_original_bytes_and_clear_new_entries() {
        let sim_world = &mut ee_sim::World::new();
        let types = ConditionTypes::default();
        let mut fields = EeScenarioConditionFields::default();
        run(ConditionKind::ChatContains, DetailEvent::Show, &mut fields, &types, sim_world);
        run(ConditionKind::ChatContains, DetailEvent::Load, &mut fields, &types, sim_world);
        assert_eq!(&*types.model.lock().trigger_draft.chat, b"caf\xe9");
        let saved = run(ConditionKind::ChatContains, DetailEvent::Store, &mut fields, &types, sim_world);
        assert_eq!(saved.chat, b"caf\xe9");
        types.model.lock().trigger_draft.set_chat(b"first\r\nsecond");
        let edited = run(ConditionKind::ChatContains, DetailEvent::Store, &mut fields, &types, sim_world);
        assert_eq!(edited.chat, b"first");
        run(ConditionKind::ChatContains, DetailEvent::Hide, &mut fields, &types, sim_world);
        run(ConditionKind::ChatContains, DetailEvent::Show, &mut fields, &types, sim_world);
        assert!(types.model.lock().trigger_draft.chat.is_empty());
    }

    #[test]
    fn always_true_never_touches_form_controls() {
        let sim_world = &mut ee_sim::World::new();
        let mut f = EeScenarioConditionFields::default();
        let h = run(ConditionKind::AlwaysTrue, DetailEvent::Show, &mut f, &ConditionTypes::default(), sim_world);
        assert!(h.strings.is_empty() && h.tech_requests.is_empty());
        let h = run(ConditionKind::AlwaysTrue, DetailEvent::Store, &mut f, &ConditionTypes::default(), sim_world);
        assert!(h.strings.is_empty() && h.tech_requests.is_empty());
    }
}
