use super::*;
use crate::ids::{CivUpgrade, ClassId, PlayerId};
use crate::scenario::event::{EeScenarioEvEffect, EeScenarioEvent, EvTable, EventRoster};
use ee_data::tables::SimulationData;

const SWORD: ClassId = ClassId::new(1);
const GUARD: ClassId = ClassId::new(2);
const BOW: ClassId = ClassId::new(3);
/// The technologies that make them.
const MAKES: i32 = 1000;
const UPGRADE: i32 = 1010;
const SWORDS: i32 = MAKES + 1;
const GUARDS: i32 = MAKES + 2;
const BOWS: i32 = MAKES + 3;
const NAME: i32 = 700;

/// A player with the upgrades of the premade civilization `England`, whose tag replaces swords by guards and draws
/// bows as guards in the epochs 2 and 3.
fn world() -> (crate::World, crate::ids::PlayerHandle, TechTreeId) {
    let mut world = crate::World::new();
    for unit_type in 0..4 {
        let mut class = UnitClass::new();
        class.fields.unit_type = ClassId::new(unit_type as u16);
        class.fields.technology = Some(TechnologyId::new(MAKES + unit_type));
        class.fields.scale = 1. + unit_type as f32;
        class.links.model = crate::ids::GraphicObjectHandle::from_raw(900 + unit_type as usize);
        world.unit_classes_mut().insert(ClassId::new(unit_type as u16), class);
    }
    let effect = |to: ClassId| EeScenarioEvEffect {
        kind: EETechEffectKind::kTechEffectConvertUnits as i32,
        new_unit_class: Some(to),
        ..Default::default()
    };
    let event = |effects: &[i32]| EeScenarioEvent { effects: effects.to_vec(), num_effects: 1, ..Default::default() };
    let events = vec![event(&[]), event(&[0]), event(&[0, 1])];
    EvTable::from_records(events, vec![effect(SWORD), effect(GUARD)]).install_in(world.tech_mut());

    let store = world.tech_mut();
    store.epochs.count = 1;
    let tree = store.new_tree();
    store.initialize_tree(tree);
    let epoch = store.tree_fields(tree).epochs()[0];
    let mut node = |id: i32, unit_type: i32, event: i32| {
        let node = store.new_node(false);
        let data = store.new_data();
        store.fields_mut(node).data = Some(data);
        store.fields_mut(node).tree = Some(tree);
        store.fields_mut(node).obsolete_epoch = 99;
        let data = store.data_mut(data).unwrap();
        data.fields.id = TechnologyId::new(id);
        data.fields.unit_class = ClassId::from_record(unit_type);
        data.fields.makes_unit = event == 0;
        data.fields.researched_event = event;
        data.fields.costs = [id; 7];
        data.fields.name_id = id;
        data.classes.classes = vec![ClassId::new(id as u16)];
        store.lists_mut(epoch).unwrap().nodes.insert(TechnologyId::new(id), node);
        store.register_node_epoch(TechnologyId::new(id), 0);
    };
    for unit_type in 1..4 {
        node(MAKES + unit_type, unit_type, 0);
    }
    node(UPGRADE, -1, 1);
    node(UPGRADE + 1, -1, 2);

    let shown = |button| Some(button);
    let guards = Trait {
        name: "a/guards".into(),
        tags: vec!["england".into()],
        replacements: vec![Replacement { old: SWORD, new: GUARD, button: shown(40), upgrade_name: Some(NAME) }],
        looks: vec![Look { unit: BOW, model: LookModel::Unit(GUARD), epochs: vec![2, 3], button: shown(41) }],
        ..Default::default()
    };
    // (declared later, so that it says nothing of swords)
    let late = Trait {
        replacements: vec![Replacement { old: SWORD, new: BOW, button: None, upgrade_name: None }],
        name: "a/late".into(),
        ..guards.clone()
    };
    let mods = CivilizationMods {
        traits: vec![guards, late],
        premades: vec![("Austria".into(), vec![upgrade(5)]), ("England".into(), vec![upgrade(5), upgrade(9)])],
        ..Default::default()
    };
    world.install_data(SimulationData { civilizations: mods.into(), ..Default::default() }.into());

    let slot = PlayerId::new(1).unwrap();
    let mut player = Box::new(Player::new());
    player.objects.technologies = Some(tree);
    player.civilization.purchased_upgrades.push(upgrade(9));
    player.civilization.purchased_upgrades.push(upgrade(5));
    world.set_player(slot, player);
    let handle = world.player_key(slot).unwrap();
    (world, handle, tree)
}

fn upgrade(level: u32) -> CivUpgrade {
    CivUpgrade::new(0, level)
}

fn replaced() -> ReplacedUnit {
    ReplacedUnit { old: SWORD, new: GUARD }
}

#[test]
fn the_first_trait_of_the_civilization_s_tags_replaces_a_unit_once() {
    let (mut world, player, _) = world();
    let mods = world.data().civilizations.clone();
    let asked = |world: &crate::World| -> Vec<_> {
        wanted(&mods, world.player_by_handle(player).unwrap(), None).iter().map(|r| (r.old, r.new)).collect()
    };
    assert_eq!(asked(&world), [(SWORD, GUARD)]);
    world.player_by_handle_mut(player).unwrap().civilization.replaced_units.push(replaced());
    assert!(asked(&world).is_empty());
    // another civilization has not the tag
    let civilization = &mut world.player_by_handle_mut(player).unwrap().civilization;
    civilization.replaced_units.clear();
    civilization.purchased_upgrades.push(upgrade(6));
    assert!(asked(&world).is_empty());
}

#[test]
fn the_technology_makes_the_new_unit_for_its_player_alone() {
    let (mut world, _, tree) = world();
    let node = |world: &crate::World, id| world.tech().tree_get(tree, TechnologyId::new(id)).unwrap();
    let maker = node(&world, SWORDS);
    let shared = world.tech().fields(maker).data.unwrap();
    let count = world.tech().data_count();
    assert!(world.replace_technology(tree, replaced()));

    let store = world.tech();
    let data = store.node_data(maker).unwrap();
    assert_eq!((data.fields.id.raw(), data.fields.unit_class), (SWORDS, Some(GUARD)));
    // the price and the name are the new unit's, the place in the tree and the buildings the old one's
    assert_eq!((data.fields.costs, data.fields.name_id), ([GUARDS; 7], GUARDS));
    assert_eq!(data.classes.classes, [ClassId::new(SWORDS as u16)]);
    assert_eq!(store.data(shared).unwrap().fields.unit_class, Some(SWORD));
    assert!(store.fields(node(&world, GUARDS)).scen_editor_obsoleted);
    // only the upgrade that makes nothing but swords is one into guards now
    assert_eq!(store.node_data(node(&world, UPGRADE)).unwrap().fields.name_id, NAME);
    assert_eq!(store.node_data(node(&world, UPGRADE + 1)).unwrap().fields.name_id, UPGRADE + 1);

    // once: the technology makes swords no more
    assert!(!world.replace_technology(tree, replaced()));
    assert_eq!(world.tech().data_count(), count + 2);
}

#[test]
fn a_replacing_unit_s_technology_is_the_one_that_makes_it() {
    let (mut world, player, _) = world();
    let made_by = |world: &crate::World, unit_type| {
        world.technology_of(world.player_by_handle(player), world.class(unit_type).unwrap()).map(TechnologyId::raw)
    };
    assert_eq!(made_by(&world, GUARD), Some(GUARDS));
    world.player_by_handle_mut(player).unwrap().civilization.replaced_units.push(replaced());
    assert_eq!(made_by(&world, GUARD), Some(SWORDS));
    assert_eq!(made_by(&world, BOW), Some(BOWS));
}

#[test]
fn what_improves_the_old_unit_improves_the_new_one() {
    let (mut world, player, _) = world();
    let classes = |world: &crate::World, unit_type: ClassId| -> Vec<_> {
        let e = EeScenarioEvEffect { unit_class: Some(unit_type), unit_set: -1, ..Default::default() };
        let types = world.attribute_classes(player, &e).into_iter();
        types.map(|c| world.unit_classes().by_handle(c).unwrap().fields.unit_type).collect()
    };
    assert_eq!(classes(&world, SWORD), [SWORD]);
    world.player_by_handle_mut(player).unwrap().civilization.replaced_units.push(replaced());
    assert_eq!(classes(&world, SWORD), [SWORD, GUARD]);
    assert_eq!(classes(&world, GUARD), [GUARD]);
}

#[test]
fn a_look_gives_its_model_and_size_in_its_epochs() {
    let (mut world, player, _) = world();
    let drawn = |world: &crate::World, unit_type, epoch| {
        world
            .drawn_as(world.player_by_handle(player).unwrap(), unit_type, epoch)
            .map(|d| (d.model.map(crate::ids::GraphicObjectHandle::raw), d.scale))
    };
    assert_eq!(drawn(&world, BOW, 2), Some((Some(902), 3.)));
    // out of them the unit is drawn as itself, at its own size
    assert_eq!(drawn(&world, BOW, 1), Some((None, 4.)));
    assert_eq!(drawn(&world, SWORD, 2), None);

    let button = |world: &crate::World, unit_type, epoch| {
        world.shown_button(world.player_by_handle(player).unwrap(), unit_type, epoch)
    };
    assert_eq!([1, 2].map(|epoch| button(&world, BOW, epoch)), [None, Some(41)]);
    assert_eq!(button(&world, GUARD, 0), None);
    world.player_by_handle_mut(player).unwrap().civilization.replaced_units.push(replaced());
    assert_eq!(button(&world, GUARD, 0), Some(40));
}

#[test]
fn the_computers_may_train_the_new_unit_by_the_old_technology_and_pay_it_once() {
    let (mut world, player, tree) = world();
    world.tech_mut().tree_fields_mut(tree).player = Some(player);
    let maker = |world: &crate::World, unit_type: ClassId| {
        world.tech().tree_get(tree, TechnologyId::new(MAKES + i32::from(unit_type.raw()))).unwrap()
    };
    for unit_type in [SWORD, GUARD] {
        let node = maker(&world, unit_type);
        world.tech_mut().fields_mut(node).is_available = true;
    }
    let units = |world: &crate::World| world.available_units(world.player_by_handle(player).unwrap(), tree);
    assert_eq!(units(&world), [(SWORD, maker(&world, SWORD)), (GUARD, maker(&world, GUARD))]);
    let cost =
        |world: &crate::World| crate::tech::sweep::sum_record(world, tree, Some(TechnologyId::new(SWORDS)), None)[2];
    assert_eq!(cost(&world), SWORDS);

    world.player_by_handle_mut(player).unwrap().civilization.replaced_units.push(replaced());
    assert!(world.replace_technology(tree, replaced()));
    assert_eq!(units(&world), [(GUARD, maker(&world, SWORD))]);
    assert_eq!(cost(&world), GUARDS);
}
