//! Unit tests of the effect types (`editor_effects*.rs`) over a recording host: no game, data or window.

use ee_sim::ids::ClassId;
use ee_sim::scenario::kinds::{ComputerAction, EffectKind, GameAction, PlayerAction};

use ee_sim::scenario::fields::EeScenarioEffectFields;

use crate::editor::editor_effects::*;
use crate::editor::editor_effects_more::AiTypes;

/// Use real editor drafts and scenario records with predictable labels and selector choices.
#[derive(Default)]
struct Mock {
    model: crate::editor::editor_form::SharedEditorModel,
    log: Vec<u32>,
    units: Vec<i32>,
    entry: Option<ScenarioElementId>,
    requested_names: Vec<NameList>,
    unit_types: Vec<ee_sim::units::uc_rest::ScenarioUnitType>,
    name_count: Option<usize>,
    behaviors: Vec<ee_data::tables::EeDataCpBehavior>,
}
impl Mock {
    fn set(&mut self, field: RecordText, text: &[u8], world: &mut ee_sim::World) {
        let id = *self.entry.get_or_insert_with(|| {
            world.scenario_mut().new_element(ee_sim::scenario::lists::ScenarioElementKind::Effects)
        });
        Edit::Text(field, text).apply(world.scenario_mut(), id).unwrap();
    }
    fn text(&self, field: RecordText, world: &ee_sim::World) -> Vec<u8> {
        field.value(world.scenario().element(self.entry.unwrap()).unwrap()).unwrap().bytes_vec()
    }
}

impl DetailHost for Mock {
    fn scenario_unit_types(&mut self, _sim_world: &ee_sim::World) -> Vec<ee_sim::units::uc_rest::ScenarioUnitType> {
        self.unit_types.clone()
    }

    fn target_names(&mut self, kind: NameList, _sim_world: &mut ee_sim::World) -> Vec<Vec<u8>> {
        self.requested_names.push(kind);
        (0..self.name_count.unwrap_or(4)).map(|i| format!("Target {i}").into_bytes()).collect()
    }

    fn string(&mut self, id: u32) -> Vec<u8> {
        self.log.push(id);
        format!("S{id}").into_bytes()
    }
    fn format_number(&mut self, id: u32, n: i32) -> Vec<u8> {
        format!("F{id}:{n}").into_bytes()
    }
    fn edit_list(&mut self, _: ListEdit, _: &mut ee_sim::World) {
        unreachable!()
    }
    fn unit_name(&mut self, id: i32, _: &ee_sim::World) -> u32 {
        self.units.push(id);
        0
    }
    fn behavior_count(&self) -> usize {
        self.behaviors.len()
    }
    fn behavior(&self, index: usize) -> ee_data::tables::EeDataCpBehavior {
        self.behaviors[index]
    }
    fn calamities(&mut self, _: &ee_sim::World) -> Vec<(u32, u32)> {
        vec![(10, 900), (12, 902)]
    }
}

fn run<R>(m: &mut Mock, e: &mut EeScenarioEffectFields, f: impl FnOnce(&mut Fx<Mock>) -> R) -> R {
    let mut c = Fx { model: m.model.clone(), entry: m.entry, h: m, fields: *e };
    let r = f(&mut c);
    *e = c.fields;
    r
}

#[test]
fn localized_number_preserves_percent_and_truncates_at_nul() {
    struct Labels;
    impl DetailHost for Labels {
        fn string(&mut self, _: u32) -> Vec<u8> {
            b"Player %02lu %%\0ignored".to_vec()
        }
        fn edit_list(&mut self, _: ListEdit, _: &mut ee_sim::World) {
            unreachable!()
        }
    }
    assert_eq!(Labels.format_number(1, 7), b"Player 07 %");
}

#[test]
fn target_names_follow_the_requested_scenario_list_and_return_owned_labels() {
    let sim_world = &mut ee_sim::World::new();
    let mut m = Mock { name_count: Some(3), ..Mock::default() };
    let mut effect = EeScenarioEffectFields::default();
    let objects = run(&mut m, &mut effect, |fx| fx.names(NameList::Objects, sim_world));
    m.name_count = Some(0);
    assert!(run(&mut m, &mut effect, |fx| fx.names(NameList::Areas, sim_world)).is_empty());
    assert_eq!(objects, [b"Target 0".to_vec(), b"Target 1".to_vec(), b"Target 2".to_vec()]);
    assert_eq!(m.requested_names, [NameList::Objects, NameList::Areas]);
}

#[test]
fn no_effect_never_touches_form_controls() {
    let sim_world = &mut ee_sim::World::new();
    let (mut m, mut e) = (Mock::default(), EeScenarioEffectFields::default());
    let types = run(&mut m, &mut e, EffectTypes::new);
    m.log.clear();
    run(&mut m, &mut e, |c| types.call(c, Some(EffectKind::None), DetailEvent::Show, sim_world));
    assert!(m.log.is_empty());
}

#[test]
fn trigger_store_keeps_fields_without_a_selection() {
    let sim_world = &mut ee_sim::World::new();
    let (mut m, mut e) =
        (Mock::default(), EeScenarioEffectFields { trigger: 7, trigger_state: 2, ..Default::default() });
    let types = run(&mut m, &mut e, EffectTypes::new);
    run(&mut m, &mut e, |c| {
        types.call(c, Some(EffectKind::Trigger), DetailEvent::Show, sim_world);
        c.select_target(0, 4);
    });
    run(&mut m, &mut e, |c| types.call(c, Some(EffectKind::Trigger), DetailEvent::Store, sim_world));
    // The mock has four entries, so line four is invalid and neither field should change.
    assert_eq!((e.trigger, e.trigger_state), (7, 2));
    run(&mut m, &mut e, |c| {
        c.select_target(0, 3);
        types.call(c, Some(EffectKind::Trigger), DetailEvent::Store, sim_world);
    });
    assert_eq!((e.trigger, e.trigger_state), (3, 2));
}

#[test]
fn player_diplomacy_names_both_players_and_the_stance() {
    let sim_world = &mut ee_sim::World::new();
    let (mut m, mut e) = (Mock::default(), EeScenarioEffectFields::default());
    let types = run(&mut m, &mut e, EffectTypes::new);
    m.set(RecordText::EffectName, b"<Effect1>", sim_world);
    run(&mut m, &mut e, |c| {
        for picker in &mut c.model.edit().trigger_draft.effect_players {
            picker.count = 2;
        }
        c.player_flags(0, 0xde);
        c.player_flags(1, 0x99);
        c.set_player(0, 2);
        c.set_player(1, 8);
        c.show_choice(5, [435.0, 713.0], 100, vec![b"Allied".to_vec(), b"Enemy".to_vec()]);
    });
    types.player.action.set(Some(PlayerAction::Diplomacy));
    run(&mut m, &mut e, |c| types.call(c, Some(EffectKind::Player), DetailEvent::UpdateName, sim_world));
    let first = IDS_TRIGGER_PLAYER_EFFECT_FIRST + 3;
    let want = format!("<S{first} S{} F{}:2 Allied>", 2 + IDS_TRIGGER_PLAYER_FIRST, IDS_TRIGGER_PLAYER);
    assert_eq!(m.text(RecordText::EffectName, sim_world), want.as_bytes());
    assert_eq!(&*m.model.edit().trigger_draft.name, &want.as_bytes()[..want.len().min(28)]);
}

#[test]
fn a_named_effect_is_not_renamed() {
    let sim_world = &mut ee_sim::World::new();
    let (mut m, mut e) = (Mock::default(), EeScenarioEffectFields::default());
    let types = run(&mut m, &mut e, EffectTypes::new);
    m.set(RecordText::EffectName, b"Mine", sim_world);
    for &kind in EffectKind::ALL {
        run(&mut m, &mut e, |c| types.call(c, Some(kind), DetailEvent::UpdateName, sim_world));
    }
    assert_eq!(m.text(RecordText::EffectName, sim_world), b"Mine");
    assert!(m.model.edit().trigger_draft.name.is_empty());
}

#[test]
fn task_area_lists_the_actions_then_the_calamities() {
    let sim_world = &mut ee_sim::World::new();
    let (mut m, mut e) =
        (Mock::default(), EeScenarioEffectFields { object_action: 6, task_action: 18, ..Default::default() });
    let types = run(&mut m, &mut e, EffectTypes::new);
    run(&mut m, &mut e, |c| types.call(c, Some(EffectKind::Object), DetailEvent::Load, sim_world));
    let mut want: Vec<i32> = (IDS_NORMAL..=IDS_TRIGGER_GARRISON).map(|id| (id - 0x72bf) as i32).collect();
    want.extend([16, 18]);
    assert_eq!(types.object.to_area.snapshot(), want);
    // the stored action 18 (the calamity class 2, id 12) is the last line
    assert_eq!(m.model.edit().trigger_draft.effect_choices[4].selected, Some(want.len() as u32 - 1));
    m.model.edit().trigger_draft.effect_choices[4].select(0);
    run(&mut m, &mut e, |c| types.call(c, Some(EffectKind::Object), DetailEvent::Store, sim_world));
    assert_eq!(e.task_action, want[0] as u32);
}

#[test]
fn attribute_ranges_hide_an_empty_range_and_scale_the_float() {
    let sim_world = &mut ee_sim::World::new();
    let (mut m, mut e) = (Mock::default(), EeScenarioEffectFields::default());
    m.behaviors = vec![ee_data::tables::EeDataCpBehavior {
        is_settable: true,
        int_value1_max: 10,
        int_value2_min: 5,
        int_value2_max: 5,
        float_slider_max: 50,
        ..Default::default()
    }];
    let ai = AiTypes::default();
    ai.attributes.replace(vec![0]);
    for field in &mut m.model.edit().trigger_draft.effect_captions {
        field.visible = true;
    }
    run(&mut m, &mut e, |c| ai.show_ranges(c, 0, sim_world));
    let captions = m.model.edit().trigger_draft.effect_captions.clone();
    assert_eq!(&*captions[5].text, b"0:10");
    assert_eq!(&*captions[11].text, b"0:50");
    let hidden: Vec<_> = captions.iter().enumerate().filter_map(|(index, c)| (!c.visible).then_some(index)).collect();
    assert_eq!(hidden, [7, 8, 9]);
    assert!(!m.model.edit().trigger_draft.effect_sliders[1].visible);
    // a scale of 0 reads as 1
    assert_eq!(m.model.edit().trigger_draft.effect_sliders[2].role, SliderRole::Attribute { label: 12, scale: 1 });
    let help = m.model.edit().trigger_draft.effect_help;
    assert_eq!(help.hit(10, 692), Some(0x96e));
    assert_eq!(help.hit(135, 713), Some(0x9a6));
    assert_eq!(help.hit(136, 712), Some(0x96f));
    assert_eq!(help.hit(185, 733), Some(0x970));
    assert_eq!(help.hit(186, 733), None);
    assert_eq!(help.hit(220, 692), None);
    assert_eq!(help.hit(405, 713), Some(0x9a8));
    assert_eq!(help.string_id(0x9a8), Some(28500));
    assert_eq!(help.string_id(0x976), Some(28500));
    assert_eq!(help.string_id(0x9a7), Some(0));
    // out of range: nothing
    let n = m.log.len();
    run(&mut m, &mut e, |c| ai.show_ranges(c, u32::MAX, sim_world));
    assert_eq!(m.log.len(), n);
    ai.action.set(Some(ComputerAction::Variable));
    run(&mut m, &mut e, |c| ai.call(c, DetailEvent::Hide, sim_world));
    assert_eq!(m.model.edit().trigger_draft.effect_help, Default::default());
}

#[test]
fn loading_stance_selects_the_line_without_a_toolkit_event() {
    let sim_world = &mut ee_sim::World::new();
    let (mut m, mut e) =
        (Mock::default(), EeScenarioEffectFields { stance: 2, object_action: 7, ..Default::default() });
    let types = run(&mut m, &mut e, EffectTypes::new);
    m.log.clear();
    run(&mut m, &mut e, |c| types.call(c, Some(EffectKind::Object), DetailEvent::Load, sim_world));
    let draft = &m.model.edit().trigger_draft;
    assert_eq!(draft.effect_choices[5].selected, Some(2));
    assert_eq!(draft.effect_choices[5].lines.len(), (IDS_AGGRESSIVE - IDS_TRIGGER_UNIT_BEHAVIOR_FIRST + 1) as usize);
}

#[test]
fn the_action_menu_loads_and_stores_the_selected_family_action() {
    let sim_world = &mut ee_sim::World::new();
    let (mut m, mut e) = (Mock::default(), EeScenarioEffectFields { game_action: 6, ..Default::default() });
    let types = run(&mut m, &mut e, EffectTypes::new);
    run(&mut m, &mut e, |c| types.call(c, Some(EffectKind::Game), DetailEvent::Show, sim_world));
    run(&mut m, &mut e, |c| types.call(c, Some(EffectKind::Game), DetailEvent::Load, sim_world));
    assert_eq!(types.game.action.get(), Some(GameAction::AmbientWeather));
    assert_eq!(m.model.edit().trigger_draft.effect_choices[0].selected, Some(6));
    m.model.edit().trigger_draft.effect_choices[0].select(1);
    run(&mut m, &mut e, |c| types.call(c, Some(EffectKind::Game), DetailEvent::Store, sim_world));
    assert_eq!((e.game_action, types.game.action.get()), (1, Some(GameAction::DayNightCycle)));
}

#[test]
fn civilization_points_round_trip_through_the_effect_draft() {
    let sim_world = &mut ee_sim::World::new();
    let (mut m, mut e) = (Mock::default(), EeScenarioEffectFields::default());
    let types = run(&mut m, &mut e, EffectTypes::new);
    e.player_action = 6;
    run(&mut m, &mut e, |c| types.call(c, Some(EffectKind::Player), DetailEvent::Show, sim_world));
    run(&mut m, &mut e, |c| types.call(c, Some(EffectKind::Player), DetailEvent::Load, sim_world));
    m.model.edit().trigger_draft.effect_amount.text = "300".into();
    run(&mut m, &mut e, |c| types.call(c, Some(EffectKind::Player), DetailEvent::Store, sim_world));
    assert_eq!(e.civ_points, 300);
    m.model.edit().trigger_draft.effect_amount.text = "".into();
    run(&mut m, &mut e, |c| types.call(c, Some(EffectKind::Player), DetailEvent::Load, sim_world));
    assert_eq!(m.model.edit().trigger_draft.effect_amount.value(), 300);
}

#[test]
fn ambient_weather_uses_the_draft_through_store_hide_and_load() {
    let sim_world = &mut ee_sim::World::new();
    let (mut m, mut e) = (Mock::default(), EeScenarioEffectFields::default());
    let types = run(&mut m, &mut e, EffectTypes::new);
    e.game_action = 6;
    run(&mut m, &mut e, |c| types.call(c, Some(EffectKind::Game), DetailEvent::Show, sim_world));
    run(&mut m, &mut e, |c| types.call(c, Some(EffectKind::Game), DetailEvent::Show, sim_world));
    run(&mut m, &mut e, |c| types.call(c, Some(EffectKind::Game), DetailEvent::Load, sim_world));
    assert_eq!(m.model.edit().trigger_draft.effect_checks[0].bounds, Some([220, 666, 419, 685]));
    m.model.edit().trigger_draft.effect_checks[0].checked = true;
    run(&mut m, &mut e, |c| types.call(c, Some(EffectKind::Game), DetailEvent::Store, sim_world));
    assert!(e.is_on);
    run(&mut m, &mut e, |c| types.call(c, Some(EffectKind::Game), DetailEvent::Hide, sim_world));
    assert!(m.model.edit().trigger_draft.effect_checks[0].bounds.is_none());
    m.model.edit().trigger_draft.effect_checks[0].checked = false;
    run(&mut m, &mut e, |c| types.call(c, Some(EffectKind::Game), DetailEvent::Show, sim_world));
    run(&mut m, &mut e, |c| types.call(c, Some(EffectKind::Game), DetailEvent::Load, sim_world));
    assert!(m.model.edit().trigger_draft.effect_checks[0].checked);
}

#[test]
fn media_dialogue_and_message_keep_independent_multiline_drafts() {
    let sim_world = &mut ee_sim::World::new();
    let (mut m, mut e) = (Mock::default(), EeScenarioEffectFields { media_action: 2, ..Default::default() });
    let media = crate::editor::editor_effects_more::MediaTypes::default();
    m.set(RecordText::EffectMessage, b"first\nsecond", sim_world);
    m.set(RecordText::EffectFile, b"voice.wav", sim_world);
    run(&mut m, &mut e, |c| {
        media.call(c, DetailEvent::Load, sim_world);
        assert_eq!(&*c.edit_text(EffectText::Dialogue), b"first\nsecond");
        assert_eq!(&*c.edit_text(EffectText::Line), b"voice.wav");
        c.set_edit_text(EffectText::Dialogue, b"one\ntwo\nthree");
        media.call(c, DetailEvent::Store, sim_world);
    });
    assert_eq!(m.text(RecordText::EffectMessage, sim_world), b"one\ntwo\nthree");
    assert_eq!(m.text(RecordText::EffectFile, sim_world), b"voice.wav");
    assert!(m.model.edit().trigger_draft.effect_text.iter().all(|field| !field.visible));
    e.media_action = 3;
    run(&mut m, &mut e, |c| {
        media.call(c, DetailEvent::Load, sim_world);
        assert_eq!(&*c.edit_text(EffectText::Message), b"one\ntwo\nthree");
        c.set_edit_text(EffectText::Message, b"chat");
        assert_eq!(&*c.edit_text(EffectText::Dialogue), b"one\ntwo\nthree");
        media.call(c, DetailEvent::Store, sim_world);
    });
    assert_eq!(m.text(RecordText::EffectMessage, sim_world), b"chat");
}

#[test]
fn camera_and_flare_keep_independent_area_and_object_selections() {
    let world = &mut ee_sim::World::new();
    let (mut m, mut e) = (Mock::default(), EeScenarioEffectFields::default());
    let types = run(&mut m, &mut e, EffectTypes::new);
    e.player_action = PlayerAction::ScriptCamera.code();
    e.uses_location_area = true;
    e.location_area = 2;
    e.location_object = 9;
    e.uses_target_area = false;
    e.target_area = 10;
    e.target_object = 3;
    run(&mut m, &mut e, |c| {
        let event =
            |c: &mut Fx<Mock>, slot, world: &mut ee_sim::World| types.call(c, Some(EffectKind::Player), slot, world);
        event(c, DetailEvent::Show, world);
        event(c, DetailEvent::Load, world);
        assert_eq!((c.target(1).selected, c.target(2).selected), (Some(2), Some(3)));
        c.choose_radio(1, world);
        c.select_target(1, 1);
        c.choose_radio(2, world);
        c.select_target(2, 2);
        event(c, DetailEvent::Store, world);
        event(c, DetailEvent::Hide, world);
    });
    assert!(!e.uses_location_area && e.uses_target_area);
    assert_eq!((e.location_area, e.location_object, e.target_area, e.target_object), (2, 1, 2, 3));

    // A flare with no targets can change its mode without replacing
    // the previous choice or changing the camera's other selector.
    m.name_count = Some(0);
    e.player_action = PlayerAction::MiniMapFlare.code();
    run(&mut m, &mut e, |c| {
        types.call(c, Some(EffectKind::Player), DetailEvent::Load, world);
        assert_eq!(c.target(1).selected, None);
        c.choose_radio(0, world);
        types.call(c, Some(EffectKind::Player), DetailEvent::Store, world);
    });
    assert!(e.uses_location_area && e.uses_target_area);
    assert_eq!((e.location_area, e.location_object, e.target_area, e.target_object), (2, 1, 2, 3));
}

#[test]
fn effect_pairs_refill_the_matching_selector_only_on_a_change() {
    let sim_world = &mut ee_sim::World::new();
    let (mut m, mut e) = (Mock::default(), EeScenarioEffectFields::default());
    run(&mut m, &mut e, |c| {
        for k in 0..4 {
            radio(c, k, IDS_USE_AREA, 220.0, 641.0);
        }
        c.bind_camera(CameraTarget::Location);
        c.bind_camera(CameraTarget::Facing);
        c.choose_radio(0, sim_world);
        c.choose_radio(3, sim_world);
        c.choose_radio(3, sim_world);
        c.bind_pair(0, RadioAction::Scenario);
        c.choose_radio(1, sim_world);
        c.choose_radio(0, sim_world);
        c.hide_radio(1);
        c.choose_radio(1, sim_world);
    });
    let kinds = m.requested_names;
    assert_eq!(kinds, [NameList::Areas, NameList::Objects, NameList::Objects, NameList::Areas]);
    let targets = m.model.edit().trigger_draft.effect_targets.clone();
    assert_eq!(targets.pages.map(|page| page as u32), [0, 4, 3, 4]);
    assert_eq!(targets.choices[1].selected, Some(0));
    assert_eq!(targets.choices[2].selected, Some(0));
    assert!(m.model.edit().trigger_draft.effect_radios[0].checked);
}

/// Replay the legacy form's two radio events through the current model and
/// return the display state or area/object flag that the control supplied.
pub(super) fn replay_effect_radio(action: RadioAction, first: bool, sim_world: &mut ee_sim::World) -> bool {
    let (mut m, mut e) = (Mock::default(), EeScenarioEffectFields::default());
    run(&mut m, &mut e, |c| {
        for k in 0..2 {
            radio(c, k, IDS_USE_AREA, 220.0, 641.0);
        }
        c.bind_pair(0, action);
        c.choose_radio(usize::from(!first), sim_world);
    });
    match action {
        RadioAction::Message => m.model.edit().trigger_draft.effect_text[EffectText::Line as usize].visible,
        RadioAction::Place => m.requested_names[0] == NameList::Areas,
        _ => unreachable!(),
    }
}

#[test]
fn military_group_round_trips_object_ids_through_the_effect_host() {
    let sim_world = &mut ee_sim::World::new();
    let id = sim_world.scenario_mut().new_element(ee_sim::scenario::lists::ScenarioElementKind::Effects);
    let mut m = Mock { entry: Some(id), ..Mock::default() };
    Edit::Objects(&[2]).apply(sim_world.scenario_mut(), id).unwrap();
    let mut e = EeScenarioEffectFields { ai_action: 1, ..Default::default() };
    let types = run(&mut m, &mut e, EffectTypes::new);
    run(&mut m, &mut e, |c| types.call(c, Some(EffectKind::Computer), DetailEvent::Show, sim_world));
    run(&mut m, &mut e, |c| types.call(c, Some(EffectKind::Computer), DetailEvent::Load, sim_world));
    {
        let group = &mut m.model.edit().trigger_draft.military;
        assert_eq!(group.lines(0), ["Target 1", "Target 3"]);
        group.move_line(0, 1);
        group.move_line(1, 0);
    }
    run(&mut m, &mut e, |c| types.call(c, Some(EffectKind::Computer), DetailEvent::Store, sim_world));
    assert_eq!(sim_world.scenario().element(id).unwrap().as_effect().unwrap().objects.items, [3]);
    m.model.edit().trigger_draft.military = Default::default();
    run(&mut m, &mut e, |c| types.call(c, Some(EffectKind::Computer), DetailEvent::Load, sim_world));
    assert_eq!(m.model.edit().trigger_draft.military.lines(1), ["Target 3"]);
}

#[test]
fn effect_caption_moves_and_keeps_alignment_and_value_when_hidden() {
    let sim_world = &mut ee_sim::World::new();
    let (mut m, mut e) = (Mock::default(), EeScenarioEffectFields::default());
    run(&mut m, &mut e, |c| {
        label(c, 3, 20549, 100., 50., 150., 20., sim_world);
        c.align(3, TextAlignment::Right);
        c.locate(Caption, 3, 220., 601.);
        assert_eq!(c.rect(Caption, 3), [220., 601., 370., 621.]);
        {
            let draft = &c.model.edit().trigger_draft;
            let field = &draft.effect_captions[3];
            assert_eq!(&*field.text, b"S20549");
            assert!(field.visible);
            assert_eq!(field.alignment, Some(TextAlignment::Right));
        }
        c.number(3, -423);
        c.hide(Caption, 3);
        assert_eq!(c.text_int(3), -423);
        assert!(!c.model.edit().trigger_draft.effect_captions[3].visible);
    });
}

#[test]
fn favorite_unit_choices_keep_class_order_and_prefer_air_for_mixed_domains() {
    let sim_world = &mut ee_sim::World::new();
    use ee_sim::unit_ids::Domains;
    use ee_sim::units::uc_rest::ScenarioUnitType;
    let mut m = Mock {
        unit_types: [(17, 5), (13, 2), (8, 4), (9, 0x81)]
            .map(|(unit_type, domains)| ScenarioUnitType {
                unit_type: ClassId::new(unit_type),
                domains: Domains::from_bits(domains),
            })
            .to_vec(),
        ..Default::default()
    };
    let mut e = EeScenarioEffectFields { ai_action: 6, object: 9, int_value1: 13, int_value2: 8, ..Default::default() };
    let ai = AiTypes::default();
    run(&mut m, &mut e, |c| ai.call(c, DetailEvent::Load, sim_world));
    assert_eq!(m.units, [17, 9, 13, 8]);
    let draft = &m.model.edit().trigger_draft;
    assert_eq!(draft.effect_choices[1].selected, Some(1));
    assert_eq!(draft.effect_choices[2].selected, Some(0));
    assert_eq!(draft.effect_choices[3].selected, Some(0));
}

#[test]
fn effect_objects_clear_and_stale_ids_cannot_overwrite_replacements() {
    use ee_sim::scenario::lists::ScenarioElementKind::Effects;
    let world = &mut ee_sim::World::new();
    let id = world.scenario_mut().new_element(Effects);
    let mut host = Mock { entry: Some(id), ..Default::default() };
    run(&mut host, &mut EeScenarioEffectFields::default(), |c| {
        c.set_objects(&[5, 9, u32::MAX], world);
        assert_eq!(c.objects(world), [5, 9, u32::MAX]);
        c.set_objects(&[], world);
        assert!(c.objects(world).is_empty());
        world.scenario_mut().remove_element(id);
        let replacement = world.scenario_mut().new_element(Effects);
        c.set_objects(&[2], world);
        c.set_record_text(RecordText::EffectName, b"stale", world);
        let effect = world.scenario().element(replacement).unwrap().as_effect().unwrap();
        assert!(effect.objects.items.is_empty());
        assert!(effect.name.bytes_vec().is_empty());
    });
}
