use super::*;
use crate::ids::{ClassId, PlayerId};
use crate::scenario::event::{EeScenarioEvEffect, EeScenarioEvent, EvTable, EventRoster};
use ee_data::tables::SimulationData;

const SWORD: i32 = 1;
const GUARD: i32 = 2;
const BOW: i32 = 3;
/// The technologies that make them.
const MAKES: i32 = 1000;
const UPGRADE: i32 = 1010;
const NAME: i32 = 700;

/// A player with the upgrades of the premade civilization `England`, whose tag replaces swords by guards and draws
/// bows as guards in the epochs 2 and 3.
fn world() -> (crate::World, crate::ids::PlayerHandle, TechTreeId) {
    let mut world = crate::World::new();
    for unit_type in 0..4 {
        let mut class = UnitClass::new();
        class.fields.mUnitType = unit_type;
        class.fields.mTechnology = MAKES + unit_type as i32;
        class.fields.mScale = 1. + unit_type as f32;
        class.links.mModel = crate::world::unit_class_fields::GraphicObjectHandle::from_raw(900 + unit_type as usize);
        world.unit_classes_mut().insert(ClassId::new(unit_type as u16), class);
    }
    let effect = |to| EeScenarioEvEffect {
        mKind: EETechEffectKind::kTechEffectConvertUnits as i32,
        mNewUnitClass: to,
        ..Default::default()
    };
    let event = |effects: &[i32]| EeScenarioEvent { effects: effects.to_vec(), mNumEffects: 1, ..Default::default() };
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
        store.fields_mut(node).mData = Some(data);
        store.fields_mut(node).mTree = Some(tree);
        store.fields_mut(node).mObsoleteEpoch = 99;
        let data = store.data_mut(data).unwrap();
        data.fields.mID = id;
        data.fields.mUnitClass = unit_type;
        data.fields.mMakesUnit = event == 0;
        data.fields.mResearchedEvent = event;
        data.fields.mCosts = [id; 7];
        data.fields.mNameID = id;
        data.classes.classes = vec![id as u32];
        store.lists_mut(epoch).unwrap().nodes.insert(id, node);
        store.register_node_epoch(id, 0);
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
        premades: vec![("Austria".into(), vec![5]), ("England".into(), vec![5, 9])],
        ..Default::default()
    };
    world.install_data(SimulationData { civilizations: mods.into(), ..Default::default() }.into());

    let slot = PlayerId::new(1).unwrap();
    let mut player = Box::new(Player::new());
    player.objects.mTechnologies = Some(tree);
    player.civilization.mPurchasedUpgrades.push(9);
    player.civilization.mPurchasedUpgrades.push(5);
    world.set_player(slot, player);
    let handle = world.player_key(slot).unwrap();
    (world, handle, tree)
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
    world.player_by_handle_mut(player).unwrap().civilization.mReplacedUnits.push(replaced());
    assert!(asked(&world).is_empty());
    // another civilization has not the tag
    let civilization = &mut world.player_by_handle_mut(player).unwrap().civilization;
    civilization.mReplacedUnits.clear();
    civilization.mPurchasedUpgrades.push(6);
    assert!(asked(&world).is_empty());
}

#[test]
fn the_technology_makes_the_new_unit_for_its_player_alone() {
    let (mut world, _, tree) = world();
    let node = |world: &crate::World, id| world.tech().tree_get(tree, id).unwrap();
    let maker = node(&world, MAKES + SWORD);
    let shared = world.tech().fields(maker).mData.unwrap();
    let count = world.tech().data_count();
    assert!(world.replace_technology(tree, replaced()));

    let store = world.tech();
    let data = store.node_data(maker).unwrap();
    assert_eq!((data.fields.mID, data.fields.mUnitClass), (MAKES + SWORD, GUARD));
    // the price and the name are the new unit's, the place in the tree and the buildings the old one's
    assert_eq!((data.fields.mCosts, data.fields.mNameID), ([MAKES + GUARD; 7], MAKES + GUARD));
    assert_eq!(data.classes.classes, [(MAKES + SWORD) as u32]);
    assert_eq!(store.data(shared).unwrap().fields.mUnitClass, SWORD);
    assert!(store.fields(node(&world, MAKES + GUARD)).mScenEditorObsoleted);
    // only the upgrade that makes nothing but swords is one into guards now
    assert_eq!(store.node_data(node(&world, UPGRADE)).unwrap().fields.mNameID, NAME);
    assert_eq!(store.node_data(node(&world, UPGRADE + 1)).unwrap().fields.mNameID, UPGRADE + 1);

    // once: the technology makes swords no more
    assert!(!world.replace_technology(tree, replaced()));
    assert_eq!(world.tech().data_count(), count + 2);
}

#[test]
fn a_replacing_unit_s_technology_is_the_one_that_makes_it() {
    let (mut world, player, _) = world();
    let made_by = |world: &crate::World, unit_type| {
        world.technology_of(world.player_by_handle(player), class_at(world, unit_type).unwrap())
    };
    assert_eq!(made_by(&world, GUARD), MAKES + GUARD);
    world.player_by_handle_mut(player).unwrap().civilization.mReplacedUnits.push(replaced());
    assert_eq!(made_by(&world, GUARD), MAKES + SWORD);
    assert_eq!(made_by(&world, BOW), MAKES + BOW);
}

#[test]
fn what_improves_the_old_unit_improves_the_new_one() {
    let (mut world, player, _) = world();
    let classes = |world: &crate::World, unit_type| -> Vec<_> {
        let e = EeScenarioEvEffect { mUnitClass: unit_type, mUnitSet: -1, ..Default::default() };
        let types = world.attribute_classes(player, &e).into_iter();
        types.map(|c| world.unit_classes().by_handle(c).unwrap().fields.mUnitType as i32).collect()
    };
    assert_eq!(classes(&world, SWORD), [SWORD]);
    world.player_by_handle_mut(player).unwrap().civilization.mReplacedUnits.push(replaced());
    assert_eq!(classes(&world, SWORD), [SWORD, GUARD]);
    assert_eq!(classes(&world, GUARD), [GUARD]);
}

#[test]
fn a_look_gives_its_model_and_size_in_its_epochs() {
    let (mut world, player, _) = world();
    let drawn = |world: &crate::World, unit_type, epoch| {
        world
            .drawn_as(world.player_by_handle(player).unwrap(), unit_type, epoch)
            .map(|d| (d.model.map(std::num::NonZeroUsize::get), d.scale))
    };
    assert_eq!(drawn(&world, BOW, 2), Some((Some(900 + GUARD as usize), 1. + GUARD as f32)));
    // out of them the unit is drawn as itself, at its own size
    assert_eq!(drawn(&world, BOW, 1), Some((None, 1. + BOW as f32)));
    assert_eq!(drawn(&world, SWORD, 2), None);

    let button = |world: &crate::World, unit_type, epoch| {
        world.shown_button(world.player_by_handle(player).unwrap(), unit_type, epoch)
    };
    assert_eq!([1, 2].map(|epoch| button(&world, BOW, epoch)), [None, Some(41)]);
    assert_eq!(button(&world, GUARD, 0), None);
    world.player_by_handle_mut(player).unwrap().civilization.mReplacedUnits.push(replaced());
    assert_eq!(button(&world, GUARD, 0), Some(40));
}

#[test]
fn the_computers_may_train_the_new_unit_by_the_old_technology_and_pay_it_once() {
    let (mut world, player, tree) = world();
    world.tech_mut().tree_fields_mut(tree).mPlayer =
        crate::units::player_objects::HumanPlayerHandle::from_raw(player.raw());
    let maker = |world: &crate::World, unit_type| world.tech().tree_get(tree, MAKES + unit_type).unwrap();
    for unit_type in [SWORD, GUARD] {
        let node = maker(&world, unit_type);
        world.tech_mut().fields_mut(node).mIsAvailable = true;
    }
    let units = |world: &crate::World| world.available_units(world.player_by_handle(player).unwrap(), tree);
    assert_eq!(units(&world), [(SWORD, maker(&world, SWORD)), (GUARD, maker(&world, GUARD))]);
    let cost = |world: &crate::World| crate::tech::sweep::sum_record(world, tree, MAKES + SWORD, 0)[2];
    assert_eq!(cost(&world), MAKES + SWORD);

    world.player_by_handle_mut(player).unwrap().civilization.mReplacedUnits.push(replaced());
    assert!(world.replace_technology(tree, replaced()));
    assert_eq!(units(&world), [(GUARD, maker(&world, SWORD))]);
    assert_eq!(cost(&world), MAKES + GUARD);
}
