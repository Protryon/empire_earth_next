//! The computer player's own bodies over the placement tests' fake world.

use super::events::*;
use super::fields::EeCpFields;
use super::place_host::{CitizenTarget, EeCpUnitInfo, PlaceHost, Tile};
use super::placement_tests::{era, Fake};
use super::player_ops::Domain;
use crate::ai::switches::AiCheats;
use crate::game_ids::ResourceType;
use crate::ids::ClassId;
use crate::ids::TechnologyId;
use crate::ids::{CenterHandle, PlayerHandle, PlayerId, UnitHandle};
use crate::rmap::kinds::MapCharacteristics;
use crate::unit_ids::EEUnitCategory;
use ee_data::known;

impl Fake {
    fn human_seats(&self) -> Vec<PlayerHandle> {
        self.players
            .iter()
            .enumerate()
            .skip(1)
            .filter(|(_, p)| p.0)
            .map(|(i, _)| PlayerHandle::fixture(0x500 + i))
            .collect()
    }
    fn policy(&self, deathmatch: bool) -> PopulationPolicy {
        PopulationPolicy::resolve(
            &self.rec,
            100,
            deathmatch,
            || self.wonder_teams.iter().any(|&won| won),
            || self.human_seats(),
        )
    }
    fn group_resources(&mut self) -> Option<Resources> {
        let list = self
            .units
            .iter()
            .copied()
            .enumerate()
            .map(|(i, u)| (UnitHandle::fixture(i + 1), u))
            .filter(|(id, _)| !self.own.contains(id))
            .collect::<Vec<_>>();
        resources_near_town(self.layout(), list, |town, unit, tile| {
            let region = |tiles: &[Tile]| dominant_region(tiles.iter().map(|t| if t[0] < 10 { 1 } else { 2 }));
            region(&[town]) == region(&self.square_ring_tiles(tile, 1))
                || self.citizen_connected(town, CitizenTarget::Unit(unit))
        })
    }
}

impl PlayerHost for Fake {
    fn with_fields<R>(&mut self, f: impl FnOnce(&mut EeCpFields) -> R) -> R {
        f(&mut self.rec)
    }
    fn center_create(&mut self, _unit: Option<UnitHandle>) -> CenterHandle {
        CenterHandle::fixture(1)
    }
    fn center_list(&mut self, _center: CenterHandle, _front: bool) {}
    fn center_is_within(&mut self, _center: CenterHandle, _unit: UnitHandle) -> bool {
        false
    }
    fn center_add(&mut self, _center: CenterHandle, _unit: UnitHandle) {}
    fn center_contains(&mut self, _center: CenterHandle, _unit: UnitHandle) -> bool {
        false
    }
    fn center_adopt(&mut self, _center: CenterHandle, _unit: UnitHandle) {}
    fn center_set_main(&mut self, _center: CenterHandle, _unit: UnitHandle) {}
    fn center_get_center(&mut self, _center: CenterHandle, _tile: &mut Tile) {}
    fn center_set_active(&mut self, _center: CenterHandle, _active: bool) {}
    fn centers_sort(&mut self, _from: Tile) {}
}

#[test]
fn path_region_ignores_holes_and_prefers_the_lowest_id_on_ties() {
    assert_eq!(dominant_region([0, 0, 0]), 0);
    assert_eq!(dominant_region([9, 0, 9, 7, 8, 0, 7, 0]), 7);
    assert_eq!(dominant_region([9, 9, 7]), 9);
}

#[test]
fn population_exemption_differs_from_an_empty_roster() {
    let mut h = Fake::default();
    assert_eq!(h.policy(false), PopulationPolicy::Humans { own: 100, players: vec![] });
    assert_eq!(h.policy(true), PopulationPolicy::OwnLimit(100));
    h.wonder_teams = vec![true];
    h.players = vec![(false, 0), (true, 1)];
    assert_eq!(h.policy(false), PopulationPolicy::OwnLimit(100));
    h.rec.ignore_others = true;
    assert_eq!(h.policy(false), PopulationPolicy::KeepCap);
    assert_eq!(h.human_seats(), vec![PlayerHandle::fixture(0x501)]);
}

fn work_out_population(h: &mut Fake) {
    let cap = population_cap(
        h.policy(false),
        &h.rec,
        [1.0, 1.0],
        |player| h.players[player.fixture_tag() - 0x500].1,
        || h.cheats.has(AiCheats::POPULATION_BAND),
    );
    if let Some(cap) = cap {
        h.rec.population_cap = cap;
    }
}

#[test]
fn population_counts_all_humans_before_consulting_band_even_when_disabled() {
    let fields = EeCpFields { pop_limit_adjustment_easy: 100, ..Default::default() };
    let queries = std::cell::RefCell::new(Vec::new());
    let policy = PopulationPolicy::Humans {
        own: 100,
        players: vec![PlayerHandle::fixture(8), PlayerHandle::fixture(4), PlayerHandle::fixture(2)],
    };
    assert_eq!(
        population_cap(
            policy,
            &fields,
            [1.0, 1.0],
            |player| {
                queries.borrow_mut().push(player.raw());
                85
            },
            || {
                assert_eq!(*queries.borrow(), [8, 4, 2]);
                false
            }
        ),
        Some(100)
    );
}

#[test]
fn population_cap_scales_and_respects_exemptions() {
    let mut h = Fake::default();
    h.rec.pop_limit_adjustment_easy = 100;
    h.players = vec![(false, 0), (true, 60), (false, 500)];
    // without the band cheat no pull toward the human population
    work_out_population(&mut h);
    assert_eq!(h.rec.population_cap, 100);
    h.cheats = AiCheats::POPULATION_BAND;
    work_out_population(&mut h);
    assert_eq!(h.rec.population_cap, 80);
    // the difficulty's scale, capped by the own limit
    h.rec.pop_limit_adjustment_easy = 50;
    work_out_population(&mut h);
    assert_eq!(h.rec.population_cap, 40);
    h.rec.pop_limit_adjustment_easy = 200;
    work_out_population(&mut h);
    assert_eq!(h.rec.population_cap, 100);
    // another team winning by wonders: the own limit
    h.rec.pop_limit_adjustment_easy = 50;
    h.wonder_teams = vec![false, true];
    work_out_population(&mut h);
    assert_eq!(h.rec.population_cap, 100);
    // ignoring the others: unchanged
    h.rec.ignore_others = true;
    h.rec.population_cap = 7;
    work_out_population(&mut h);
    assert_eq!(h.rec.population_cap, 7);
}

#[test]
fn group_resources_uses_ring_majority_and_counts_only_productive_fish() {
    let mut h = Fake { town: Some([1, 1]), ..Default::default() };
    let near = h.add(known::unit::RES_FORAGE_BUSH, [9, 5], false);
    h.add(known::unit::RES_FORAGE_BUSH, [10, 5], false);
    h.set([9, 5], super::placement_tests::WATER);
    h.set([10, 5], super::placement_tests::WATER);
    h.add(known::unit::RES_FISH, [12, 5], false);
    h.add(known::unit::RES_FISH, [13, 5], false);
    h.units[3].resource_amount = 0;
    let Resources { units, fish, .. } = h.group_resources().unwrap();
    assert_eq!(units, [near]);
    assert_eq!(fish, 1);
}

#[test]
fn regroup_uses_the_scanned_fishing_threshold_even_if_the_roster_changed() {
    let mut h = Fake { town: Some([1, 1]), ..Default::default() };
    let mut layout = h.layout();
    layout.map_flags = Some(MapCharacteristics::ISLANDS);
    for (fish, expected) in [(10, true), (9, false)] {
        regroup(&mut h, Resources { layout, town: [1, 1], units: vec![], fish });
        assert_eq!(h.rec.uses_fishing, expected);
    }
    layout.has_gaia = false;
    regroup(&mut h, Resources { layout, town: [1, 1], units: vec![], fish: 10 });
    assert!(!h.rec.uses_fishing);
}

#[test]
fn resource_scan_preserves_deposit_order_and_skips_unneeded_path_lookups() {
    let mut layout = Fake { town: Some([1, 2]), ..Default::default() }.layout();
    let forage = EeCpUnitInfo { unit_type: known::unit::RES_FORAGE_BUSH, resource_amount: 10, ..Default::default() };
    let gold = EeCpUnitInfo { resource_type: ResourceType::GOLD, ..forage };
    let [seven, three, two] = [7, 3, 2].map(UnitHandle::fixture);
    let resources = [(seven, gold), (three, EeCpUnitInfo { resource_amount: 0, ..gold }), (two, forage)];
    let mut seen = Vec::new();
    let Resources { units, .. } = resources_near_town(layout, resources, |_, unit, _| {
        seen.push(unit);
        unit == two
    })
    .unwrap();
    assert_eq!(seen, [seven, two]);
    assert_eq!(units, [two]);
    for flags in [MapCharacteristics::ISLANDS, MapCharacteristics::PLANETS] {
        layout.map_flags = Some(flags);
        let Resources { units, .. } = resources_near_town(layout, resources, |_, _, _| panic!("water map")).unwrap();
        assert_eq!(units, [seven, two]);
    }
    layout.town = None;
    assert!(resources_near_town(layout, resources, |_, _, _| panic!("unplaced town")).is_none());
}

#[test]
fn civilizations_by_epoch() {
    let mods = ee_data::traits::CivilizationMods::default();
    assert_eq!(named_civilization("Byzantine Rome", &mods), Some(b"Byzantine Rome".into()));
    assert_eq!(named_civilization("byzantine rome", &mods), Some(b"Byzantine Rome".into()));
    assert_eq!(named_civilization("../Rome", &mods), None);
    assert_eq!(civilizations(era(0), false, false), vec![0, 1, 2, 3, 4, 5]);
    assert_eq!(civilizations(era(0), true, false), vec![0, 3, 4, 5]);
    assert_eq!(civilizations(era(8), false, false), vec![6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17]);
    assert_eq!(civilizations(era(13), false, true), vec![12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22]);
    assert!(civilizations(era(15), false, false).is_empty());
    let mut world = crate::World::new();
    let mut expected = ee_base::random::RandomStream::default();
    let file = CP_CIVILIZATIONS[expected.generate_int(0, 5) as usize].trim_end_matches('\0');
    assert_eq!(choose_civilization(&mut world, 0, false, false), Some(file.as_bytes().into()));
    assert_eq!(choose_civilization(&mut world, 100_000, false, false), None);
    assert_eq!(choose_civilization(&mut world, 15, false, false), None);
    assert_eq!(world.gameplay_seed(), expected.seed());
    assert_eq!(CP_CIVILIZATIONS[21], "Japan\0");
}

#[test]
fn a_computer_may_have_a_mod_s_civilization_in_its_epochs() {
    use ee_data::traits::{CivilizationMods, DeclaredCivilization};
    let moors = DeclaredCivilization { file: "moors".into(), computers: Some((4, 7)), ..Default::default() };
    let hidden = DeclaredCivilization { file: "hidden".into(), computers: None, ..Default::default() };
    let mods = CivilizationMods { declared: vec![hidden, moors], ..Default::default() };
    assert_eq!(named_civilization("Moors", &mods), Some(b"moors".into()));
    let mut world = crate::World::new();
    world.install_data(ee_data::tables::SimulationData { civilizations: mods.into(), ..Default::default() }.into());
    let mut drawn = |epoch| -> std::collections::BTreeSet<_> {
        (0..400).filter_map(|_| choose_civilization(&mut world, epoch, false, false)).collect()
    };
    let (in_them, before) = (drawn(5), drawn(3));
    assert!(in_them.contains(&b"moors"[..]) && in_them.len() == civilizations(era(5), false, false).len() + 1);
    assert_eq!(before.len(), civilizations(era(3), false, false).len());
    assert!(!in_them.contains(&b"hidden"[..]) && !before.contains(&b"moors"[..]));
}

#[test]
fn transport_avoidance_requires_a_live_citizen_in_every_slot() {
    use crate::unit_ids::EEUnitCategory::kUnitCategoryLandTransport;
    let mut world = crate::World::new();
    let mut insert = |index, category| {
        let class_id = crate::ids::ClassId::new(index);
        let mut class = crate::world::UnitClass::new();
        class.fields.category = category;
        world.unit_classes_mut().insert(class_id, class);
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        unit.unit.unit_class = Some(class_id);
        world.units_mut().insert(unit, false)
    };
    let (boat_id, boat) = insert(1, kUnitCategoryLandTransport);
    let (citizen_id, citizen) = insert(2, EEUnitCategory::kUnitCategoryLandCitizen);
    let (soldier_id, soldier) = insert(3, EEUnitCategory::kUnitCategoryAmbient);
    assert!(avoids_enemies(&world, citizen));
    assert!(!avoids_enemies(&world, boat));
    assert!(!avoids_enemies(&world, soldier));
    world.units_mut().get_mut(boat_id).unwrap().complex.cargo.push(Some(citizen_id));
    assert!(avoids_enemies(&world, boat));
    world.units_mut().get_mut(boat_id).unwrap().complex.cargo.push(Some(soldier_id));
    assert!(!avoids_enemies(&world, boat));
    world.units_mut().get_mut(boat_id).unwrap().complex.cargo.pop();
    world.units_mut().remove(citizen_id).unwrap();
    assert!(!avoids_enemies(&world, boat));
}

#[test]
fn pending_epoch_checks_current_research_before_queue_and_skips_dead_buildings() {
    let mut world = crate::World::new();
    let mut player = crate::world::Player::new_computer();
    let class_id = crate::ids::ClassId::new(1);
    let mut class = crate::world::UnitClass::new();
    class.fields.category = crate::unit_ids::EEUnitCategory::kUnitCategoryBuilding;
    world.unit_classes_mut().insert(class_id, class);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    unit.unit.unit_class = Some(class_id);
    unit.unit.hit_points = 10;
    unit.complex.current_research = None;
    let (id, handle) = world.units_mut().insert(unit, false);
    world.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);
    player.objects.first_unit = Some(handle);
    assert_eq!(pending_epoch(&world, &player), None);
    world.units_mut().get_mut(id).unwrap().complex.build_queue.extend([2000, 7].map(|tech| {
        crate::world::unit_fields::EeUnitsProductionEntry { technology: TechnologyId::new(tech), flag: 0 }
    }));
    assert_eq!(pending_epoch(&world, &player), Some(TechnologyId::new(7)));
    world.units_mut().get_mut(id).unwrap().complex.current_research = Some(TechnologyId::new(4));
    assert_eq!(pending_epoch(&world, &player), Some(TechnologyId::new(4)));
    world.units_mut().get_mut(id).unwrap().unit.hit_points = 0;
    assert_eq!(pending_epoch(&world, &player), None);
}

#[test]
fn retirement_checks_installed_difficulty_obsolescence_and_human_visibility() {
    use crate::ids::ClassId;
    use crate::units::{player_econ::PopulationRules, player_kind::EeUnitsPlayerKindTag};
    use crate::world::{Map, Player, Unit, UnitClass};
    let mut world = crate::World::new();
    let mut data = ee_data::tables::SimulationData::default();
    data.rules.game_options.difficulties.resize(2, Default::default());
    data.rules.game_options.difficulties[0].ai_cheats = 0;
    data.rules.game_options.difficulties[1].ai_cheats = 64;
    world.install_data(data.into());
    world.install_map(Box::new(Map::new(1.)));
    let slot = PlayerId::new(1).unwrap();
    let observer = PlayerId::new(7).unwrap();
    let store = world.tech_mut();
    let tree = store.new_tree();
    let epoch = store.prepare_epoch(tree, 0);
    let node = store.prepare_node(epoch);
    store.node_data_mut(node).unwrap().fields.id = TechnologyId::new(120);
    store.index_database_node(epoch, 0, node);
    store.finish_database(tree, 1);
    store.tree_fields_mut(tree).current_epoch = 9;
    store.fields_mut(node).is_obsolete = true;
    let class = ClassId::new(1);
    let mut row = UnitClass::new();
    row.fields.unit_type = ClassId::new(0x8b);
    row.fields.technology = Some(TechnologyId::new(120));
    world.unit_classes_mut().insert(class, row);
    let mut unit = Box::new(Unit::new(true));
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    unit.rts.player = Some(slot);
    unit.unit.hit_points = 10;
    unit.unit.unit_class = Some(class);
    let (key, handle) = world.units_mut().insert(unit, false);
    world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
    let mut player = Box::new(Player::new_computer());
    player.kind.kind = EeUnitsPlayerKindTag::Computer;
    player.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
    player.objects.technologies = Some(tree);
    player.objects.first_unit = Some(handle);
    let owner = world.name_player(&mut player);
    world.set_player(slot, player);
    let mut human = Box::new(Player::new());
    human.kind.kind = EeUnitsPlayerKindTag::Human;
    human.rts.player_id = crate::ids::PlayerId::new(7).unwrap();
    human.rts.save_vis_map = true;
    world.set_player(observer, human);

    assert!(retirement_targets(&world, owner, PlayerId::new(1).unwrap()).is_empty());
    world.population_rules =
        Some(PopulationRules { player_limit: 100, deathmatch: false, lobby_difficulty: 1, wonders_to_win: 1 });
    assert_eq!(retirement_targets(&world, owner, PlayerId::new(1).unwrap()), [handle]);
    world.player_mut(observer).unwrap().rts.save_vis_map = false;
    assert!(retirement_targets(&world, owner, PlayerId::new(1).unwrap()).is_empty());
    world.player_mut(observer).unwrap().rts.save_vis_map = true;
    world.tech_mut().fields_mut(node).is_obsolete = false;
    world.tech_mut().fields_mut(node).obsolete_epoch = 9 + 1;
    assert!(retirement_targets(&world, owner, PlayerId::new(1).unwrap()).is_empty());
}

#[test]
fn retirement_visibility_stops_at_first_viewer_in_roster_order() {
    let mut queries = Vec::new();
    let retired = CP_RETIRED_TYPES[0];
    let units = [(7, retired), (3, ClassId::new(0)), (6, retired), (2, retired)]
        .map(|(unit, ty)| (UnitHandle::fixture(unit), ty));
    assert_eq!(
        unseen_retirements(&[PlayerHandle::fixture(9), PlayerHandle::fixture(4)], units.into_iter(), |unit, seat| {
            queries.push((unit.raw(), seat.raw()));
            unit.raw() == 6
        }),
        vec![UnitHandle::fixture(7), UnitHandle::fixture(2)]
    );
    assert_eq!(queries, [(7, 9), (7, 4), (6, 9), (2, 9), (2, 4)]);
    assert!(unseen_retirements(&[], std::iter::from_fn(|| panic!("roster scanned")), |_, _| false).is_empty());
}

#[test]
fn favorite_history_records_the_retained_type_when_no_class_passes() {
    use crate::units::player::PlayerMutation;
    let mut world = crate::World::new();
    let mut p = Box::new(crate::world::Player::new_computer());
    p.computer_mut().unwrap().fields.lists = Some(Box::default());
    let player = world.register_unplaced_player(p);
    for selected in [Some(ClassId::new(23)), None] {
        FavoriteChoice { player, domain: Domain::Sea, selected }.apply_in(&mut world);
    }
    let fields = &world.player_by_handle(player).unwrap().computer().unwrap().fields;
    assert_eq!(fields.favorite_sea_type, ClassId::new(23));
    assert_eq!(fields.lists().history, [(ClassId::new(23), 0); 2]);
}
