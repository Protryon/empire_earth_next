//! The computer player's own bodies over the placement tests' fake world.

use super::events::*;
use super::fields::EeCpFields;
use super::place_host::{PlaceHost, Tile};
use super::placement_tests::Fake;

impl PlayerHost for Fake {
    fn with_fields<R>(&mut self, f: impl FnOnce(&mut EeCpFields) -> R) -> R {
        f(&mut self.rec)
    }
    fn behavior_float(&mut self, _i: i32) -> f32 {
        1.0
    }
    fn base_population_limit(&mut self) -> i32 {
        100
    }
    fn is_deathmatch(&mut self) -> bool {
        false
    }
    fn cheat_on(&mut self, cheat: i32) -> bool {
        self.cheats & cheat != 0
    }
    fn human_players(&mut self, roster: HumanRoster) -> PopulationPolicy {
        roster.resolve(
            &self.rec,
            |_| self.wonder_teams.iter().any(|&won| won),
            || self.players.iter().enumerate().skip(1).filter(|(_, p)| p.0).map(|(i, _)| 0x500 + i as u64).collect(),
        )
    }
    fn player_population(&mut self, player: u64) -> i32 {
        self.players[(player - 0x500) as usize].1
    }
    fn path_region(&mut self, tiles: &[Tile]) -> u16 {
        dominant_region(tiles.iter().map(|t| if t[0] < 10 { 1 } else { 2 }))
    }
    fn unit_continent_at(&mut self, unit: u64) -> u64 {
        self.unit_continent(unit) as u64
    }
    fn center_create(&mut self, _unit: u64) -> u64 {
        0
    }
    fn center_list(&mut self, _center: u64, _front: bool) {}
    fn center_is_within(&mut self, _center: u64, _unit: u64) -> bool {
        false
    }
    fn center_add(&mut self, _center: u64, _unit: u64) {}
    fn center_contains(&mut self, _center: u64, _unit: u64) -> bool {
        false
    }
    fn center_adopt(&mut self, _center: u64, _unit: u64) {}
    fn center_set_main(&mut self, _center: u64, _unit: u64) {}
    fn center_get_center(&mut self, _center: u64, _tile: &mut Tile) {}
    fn center_set_active(&mut self, _center: u64, _active: bool) {}
    fn centers_sort(&mut self, _from: Tile) {}
    fn favorite_candidates(&mut self, _kind: i32, _epoch: i32) -> Vec<(i32, i32)> {
        let count = self.class_count() as usize;
        self.candidates.iter().take(count).flatten().copied().collect()
    }
    fn history_push(&mut self, unit_type: u32, epoch: i32) {
        self.history.push((unit_type, epoch));
    }
    fn obsolete_candidate(&mut self, unit: u64) -> Option<(u64, i32)> {
        let c = self.unit(unit).complex;
        if c == 0 {
            return None;
        }
        let ci = self.unit(c);
        (ci.hit_points > 0).then_some((c, ci.unit_type))
    }
    fn seen_by(&mut self, _unit: u64, _player: u64) -> bool {
        false
    }
    fn kill(&mut self, unit: u64) {
        self.units[unit as usize - 1].hit_points = 0;
    }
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
    let population = |deathmatch| HumanRoster::Population { player: 2, deathmatch };
    assert_eq!(h.human_players(population(false)), PopulationPolicy::Humans(vec![]));
    assert_eq!(h.human_players(population(true)), PopulationPolicy::OwnLimit);
    h.wonder_teams = vec![true];
    h.players = vec![(false, 0), (true, 1)];
    assert_eq!(h.human_players(population(false)), PopulationPolicy::OwnLimit);
    h.rec.mIgnoreOthers = true;
    assert_eq!(h.human_players(population(false)), PopulationPolicy::KeepCap);
    assert_eq!(h.human_players(HumanRoster::Retirement), PopulationPolicy::Humans(vec![0x501]));
}

#[test]
fn population_cap() {
    let mut h = Fake::default();
    h.rec.mPopLimitAdjustmentEasy = 100;
    h.players = vec![(false, 0), (true, 60), (false, 500)];
    // without the band cheat no pull toward the human population
    work_out_population(&mut h);
    assert_eq!(h.rec.mPopulationCap, 100);
    h.cheats = CP_CHEAT_POP_BAND;
    work_out_population(&mut h);
    assert_eq!(h.rec.mPopulationCap, 80);
    // the difficulty's scale, capped by the own limit
    h.rec.mPopLimitAdjustmentEasy = 50;
    work_out_population(&mut h);
    assert_eq!(h.rec.mPopulationCap, 40);
    h.rec.mPopLimitAdjustmentEasy = 200;
    work_out_population(&mut h);
    assert_eq!(h.rec.mPopulationCap, 100);
    // another team winning by wonders: the own limit
    h.rec.mPopLimitAdjustmentEasy = 50;
    h.wonder_teams = vec![false, true];
    work_out_population(&mut h);
    assert_eq!(h.rec.mPopulationCap, 100);
    // ignoring the others: unchanged
    h.rec.mIgnoreOthers = true;
    h.rec.mPopulationCap = 7;
    work_out_population(&mut h);
    assert_eq!(h.rec.mPopulationCap, 7);
}

#[test]
fn object_region_counts_the_ring() {
    let mut h = Fake::default();
    // the ring round (9, 5): x 8, 9 in area 1 (6 tiles), x 10 in area 2 (3 tiles)
    let u = h.add(0x61, [9, 5], false);
    assert_eq!(object_region(&mut h, u), 1);
    let u = h.add(0x61, [10, 5], false);
    assert_eq!(object_region(&mut h, u), 2);
}

#[test]
fn civilizations_by_epoch() {
    assert_eq!(civilizations(0, false, false), vec![0, 1, 2, 3, 4, 5]);
    assert_eq!(civilizations(0, true, false), vec![0, 3, 4, 5]);
    assert_eq!(civilizations(8, false, false), vec![6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17]);
    assert_eq!(civilizations(13, false, true), vec![12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22]);
    assert!(civilizations(15, false, false).is_empty());
    let mut h = Fake { random_value: 1, ..Default::default() };
    assert_eq!(choose_civilization(&mut h, 0, false, false), Some(1));
    assert_eq!(h.draws, vec![5]);
    assert_eq!(choose_civilization(&mut h, CP_TECH_NONE, false, false), None);
    assert_eq!(CP_CIVILIZATIONS[21], "Japan\0");
}

#[test]
fn favorite_by_line() {
    let mut h = Fake { epoch: 3, ..Default::default() };
    h.candidates = vec![None, Some((5, 40)), Some((2, 41)), Some((5, 42)), Some((0, 43))];
    h.rec.mFavoriteLandType = 9;
    // the lines by AI kind: {2: [41], 5: [40, 42]}; kind 0 never makes a line
    h.random_value = 1;
    choose_favorite(&mut h, EE_CP_FAVORITE_LAND);
    assert_eq!(h.rec.mFavoriteLandType, 42);
    assert_eq!(h.draws, vec![1, 1]);
    assert_eq!(h.history, vec![(42, 3)]);
    // none passes: the type as it was, still a history entry
    h.candidates.clear();
    choose_favorite(&mut h, EE_CP_FAVORITE_SEA);
    assert_eq!(h.rec.mFavoriteSeaType, 0);
    assert_eq!(h.history, vec![(42, 3), (0, 3)]);
}

#[test]
fn transport_avoidance_requires_a_live_citizen_in_every_slot() {
    use crate::unit_ids::EEUnitCategory::kUnitCategoryLandTransport;
    let mut world = crate::World::new();
    let mut insert = |index, category| {
        let class_id = crate::ids::ClassId::new(index);
        let mut class = crate::world::UnitClass::new();
        class.fields.mCategory = category;
        world.unit_classes_mut().insert(class_id, class);
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.unit.mUnitClass = Some(class_id);
        world.units_mut().insert(unit, false)
    };
    let (boat_id, boat) = insert(1, kUnitCategoryLandTransport as u32);
    let (citizen_id, citizen) = insert(2, CP_CATEGORY_LAND_CITIZEN as u32);
    let (soldier_id, soldier) = insert(3, 0);
    assert!(avoids_enemies(&world, citizen));
    assert!(!avoids_enemies(&world, boat));
    assert!(!avoids_enemies(&world, soldier));
    world.units_mut().get_mut(boat_id).unwrap().complex.mCargo.push(Some(citizen_id));
    assert!(avoids_enemies(&world, boat));
    world.units_mut().get_mut(boat_id).unwrap().complex.mCargo.push(Some(soldier_id));
    assert!(!avoids_enemies(&world, boat));
    world.units_mut().get_mut(boat_id).unwrap().complex.mCargo.pop();
    world.units_mut().remove(citizen_id).unwrap();
    assert!(!avoids_enemies(&world, boat));
}

#[test]
fn pending_epoch_checks_current_research_before_queue_and_skips_dead_buildings() {
    let mut world = crate::World::new();
    let mut player = crate::world::Player::new_computer();
    let class_id = crate::ids::ClassId::new(1);
    let mut class = crate::world::UnitClass::new();
    class.fields.mCategory = crate::unit_ids::EEUnitCategory::kUnitCategoryBuilding as u32;
    world.unit_classes_mut().insert(class_id, class);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    unit.unit.mUnitClass = Some(class_id);
    unit.unit.mHitPoints = 10;
    unit.complex.mCurrentResearch = CP_TECH_NONE;
    let (id, handle) = world.units_mut().insert(unit, false);
    world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
    player.objects.mFirstUnit = crate::units::player_objects::UnitPtrHandle::from_raw(handle as usize);
    assert_eq!(pending_epoch(&world, &player), CP_TECH_NONE);
    world.units_mut().get_mut(id).unwrap().complex.mBuildQueue.extend(
        [2000, 7].map(|tech| crate::world::unit_fields::EeUnitsProductionEntry { mTechnology: tech, mFlag: 0 }),
    );
    assert_eq!(pending_epoch(&world, &player), 7);
    world.units_mut().get_mut(id).unwrap().complex.mCurrentResearch = 4;
    assert_eq!(pending_epoch(&world, &player), 4);
    world.units_mut().get_mut(id).unwrap().unit.mHitPoints = 0;
    assert_eq!(pending_epoch(&world, &player), CP_TECH_NONE);
}

#[test]
fn retire_kills_the_unseen_obsolete() {
    let mut h = Fake { epoch: CP_EPOCH_WW1, ..Default::default() };
    let knight = h.add(0x8b, [1, 1], true);
    let other = h.add(0x30, [2, 2], true);
    h.players = vec![(false, 0), (true, 10)];
    retire_obsolete_units(&mut h);
    assert_eq!(h.units[knight as usize - 1].hit_points, 10);
    h.cheats = CP_CHEAT_RETIRE;
    retire_obsolete_units(&mut h);
    assert_eq!(h.units[knight as usize - 1].hit_points, 0);
    assert_eq!(h.units[other as usize - 1].hit_points, 10);
}
