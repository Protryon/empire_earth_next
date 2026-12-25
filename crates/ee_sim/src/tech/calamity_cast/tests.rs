use super::*;
use CastDecision::{Allowed, Immune, Refused};

#[derive(Default)]
struct Host {
    player: i32,
    hp: i32,
    power: i32,
    exists: bool,
    visible: bool,
    immune: bool,
    target: bool,
    location: bool,
    log: Vec<&'static str>,
    area: Option<([i32; 2], u32)>,
    valid_tile: bool,
    space: bool,
    same_continent: bool,
    terrain: Option<TerrainType>,
    blocked: bool,
    storm: bool,
    center: Option<[f32; 3]>,
    side: i32,
    edge: Option<[i32; 2]>,
    tiles: Vec<[i32; 2]>,
    blocked_at: Option<[i32; 2]>,
    radio_man: bool,
    free: bool,
}

impl CastQueries for Host {
    fn player_index(&mut self) -> i32 {
        self.log.push("player");
        self.player
    }
    fn hit_points(&mut self) -> i32 {
        self.log.push("health");
        self.hp
    }
    fn power(&mut self) -> i32 {
        self.log.push("power");
        self.power
    }
    fn exists(&mut self, _: [i32; 2]) -> bool {
        self.log.push("exists");
        self.exists
    }
    fn visible(&mut self, tile: [i32; 2]) -> bool {
        assert_eq!(tile, [4, 5]);
        self.log.push("visible");
        self.visible
    }
    fn immune(&mut self, tile: [i32; 2]) -> bool {
        assert_eq!(tile, [4, 5]);
        self.log.push("immune");
        self.immune
    }
    fn accepts_target(&mut self) -> bool {
        self.log.push("target");
        self.target
    }
    fn accepts_location(&mut self, tile: [i32; 2]) -> bool {
        assert_eq!(tile, [4, 5]);
        self.log.push("location");
        self.location
    }
}

impl LocationQueries for Host {
    fn area_on_map(&mut self, tile: [i32; 2], radius: u32) -> bool {
        self.log.push("area");
        self.area == Some((tile, radius))
    }
    fn valid_tile(&mut self, _: [i32; 2]) -> bool {
        self.valid_tile
    }
    fn space_map(&mut self) -> bool {
        self.space
    }
    fn same_continent(&mut self, _: [i32; 2]) -> bool {
        self.log.push("continent");
        self.same_continent
    }
    fn terrain(&mut self, _: [i32; 2]) -> Option<TerrainType> {
        self.terrain
    }
    fn blocked(&mut self, _: [i32; 2]) -> bool {
        self.blocked
    }
    fn storm_near(&mut self, center: [f32; 3]) -> bool {
        self.center = Some(center);
        self.storm
    }
    fn tile_size(&mut self) -> i32 {
        self.side
    }
    fn edge(&mut self, tile: [i32; 2]) -> bool {
        self.edge == Some(tile)
    }
    fn unblocked(&mut self, tile: [i32; 2]) -> bool {
        self.tiles.push(tile);
        self.blocked_at != Some(tile)
    }
    fn radio_man(&mut self) -> bool {
        self.radio_man
    }
    fn free(&mut self, _: [i32; 2]) -> bool {
        self.free
    }
}

fn cast(mode: EeCalamityCastMode) -> EeCalamityCast {
    EeCalamityCast {
        mode,
        tile: [4, 5],
        cost: 10,
        check: true,
        has_caster: true,
        blocked_by_immunity: true,
        ..Default::default()
    }
}

#[test]
fn admission_checks_power_then_the_target_tile_then_immunity() {
    let mut h = Host { player: 2, hp: 5, power: 10, exists: true, visible: true, ..Host::default() };
    let c = cast(EeCalamityCastMode::Base);
    assert_eq!(can_cast_at(&mut h, &c), Allowed);
    assert_eq!(h.log, ["player", "health", "power", "exists", "visible", "immune"]);
    h.immune = true;
    assert_eq!(can_cast_at(&mut h, &c), Immune);
    h.visible = false;
    assert_eq!(can_cast_at(&mut h, &c), Refused);
    assert_eq!(h.log.last(), Some(&"visible"));
    h.power = 9;
    assert_eq!(can_cast_at(&mut h, &c), Refused);
    assert_eq!(h.log.last(), Some(&"power"));
    h.log.clear();
    assert_eq!(can_cast_at(&mut h, &EeCalamityCast { check: false, ..c }), Refused);
    assert_eq!(h.log, ["player"]);
    h.log.clear();
    assert_eq!(can_cast_at(&mut h, &cast(EeCalamityCastMode::Global)), Allowed);
    assert!(h.log.is_empty());
    h.immune = false;
    assert_eq!(can_cast_at(&mut h, &EeCalamityCast { has_caster: false, ..c }), Allowed);
    assert_eq!(h.log, ["exists", "immune"]);
    assert_eq!([Allowed, Refused, Immune].map(CastDecision::number), [0, 1, 2]);
}

#[test]
fn special_attacks_bypass_only_immunity() {
    let mut h = Host { exists: true, visible: true, ..Host::default() };
    let location = cast(EeCalamityCastMode::Location);
    assert_eq!(can_cast_at(&mut h, &location), Refused);
    h.location = true;
    assert_eq!(can_cast_at(&mut h, &location), Allowed);
    let unit = cast(EeCalamityCastMode::Unit);
    assert_eq!(can_cast_at(&mut h, &unit), Refused);
    h.target = true;
    assert_eq!(can_cast_at(&mut h, &unit), Allowed);
    h.immune = true;
    assert_eq!(can_cast_at(&mut h, &unit), Immune);
    assert_eq!(h.log.last(), Some(&"immune"));
    let special = cast(EeCalamityCastMode::SpecialAttack);
    assert_eq!(can_cast_at(&mut h, &special), Allowed);
    h.target = false;
    assert_eq!(can_cast_at(&mut h, &special), Refused);
    assert_eq!(h.log.last(), Some(&"target"));
    h.log.clear();
    h.target = true;
    h.player = 1;
    assert_eq!(can_cast_at(&mut h, &special), Refused);
    assert_eq!(h.log, ["player", "health"]);
}

#[test]
fn targets_by_class() {
    let enemy = TargetFacts { on_map: true, enemy: true, in_set: true, built: true, ..Default::default() };
    let check = |class, target| valid_target(Some(class), target);
    assert!(check(Calamity::kCalamityLogicBomb, enemy));
    assert!(!check(Calamity::kCalamityLogicBomb, TargetFacts { disabled: true, ..enemy }));
    assert!(!check(Calamity::kCalamityLogicBomb, TargetFacts { volcano: true, ..enemy }));
    assert!(check(Calamity::kCalamityDropObject, TargetFacts { disabled: true, ..enemy }));
    assert!(!check(Calamity::kCalamityDropObject, TargetFacts { foundation: true, ..enemy }));
    let struck = TargetFacts { enemy: true, in_set: true, ..Default::default() };
    assert!(check(Calamity::kCalamitySpecialAttack, struck));
    assert!(!check(Calamity::kCalamitySpecialAttack, TargetFacts { same_player: true, ..struck }));
    let own = TargetFacts { on_map: true, same_player: true, in_set: true, ..Default::default() };
    assert!(check(Calamity::kCalamityConscription, own));
    assert!(!check(Calamity::kCalamityConscription, TargetFacts { is_caster: true, ..own }));
    assert!(check(Calamity::kCalamityTimeWarp, own));
    assert!(!check(Calamity::kCalamityTimeWarp, TargetFacts { is_caster: true, ..own }));
    let listed = TargetFacts { in_set: true, ..Default::default() };
    assert!(check(Calamity::kCalamityMorale, TargetFacts { on_map: true, ..listed }));
    assert!(!check(Calamity::kCalamityMorale, listed));
}

fn location(class: Calamity) -> EeCalamityCast {
    EeCalamityCast { class_enum: Some(class), ..cast(EeCalamityCastMode::Location) }
}

#[test]
fn a_quake_checks_continents_only_on_a_valid_space_map_tile() {
    let mut h = Host { space: true, ..Host::default() };
    let quake = location(Calamity::kCalamityEarthquake);
    assert!(!valid_location(&mut h, &quake));
    assert!(h.log.is_empty());
    h.valid_tile = true;
    assert!(!valid_location(&mut h, &quake));
    h.same_continent = true;
    assert!(valid_location(&mut h, &quake));
    h.space = false;
    h.same_continent = false;
    assert!(valid_location(&mut h, &quake));
    assert_eq!(h.log, ["continent", "continent"]);
}

#[test]
fn storms_use_the_tile_center_and_the_actual_terrain_type() {
    let storm = EeCalamityCast { area: 3, ..location(Calamity::kCalamityHurricane) };
    let mut h = Host { area: Some(([4, 5], 3)), ..Host::default() };
    assert!(valid_location(&mut h, &storm));
    assert_eq!(h.center.take(), Some([4.5, 5.5, 0.0]));
    h.storm = true;
    assert!(!valid_location(&mut h, &storm));
    h.storm = false;
    h.center = None;
    h.terrain = Some(TerrainType::SPACE);
    assert!(!valid_location(&mut h, &storm));
    h.terrain = None;
    let water = EeCalamityCast { over_water: true, ..storm };
    assert!(!valid_location(&mut h, &water));
    assert_eq!(h.center, None);
    h.blocked = true;
    assert!(valid_location(&mut h, &water));
    let meteor = EeCalamityCast { space_terrain: TerrainType::CLIFF, ..location(Calamity::kCalamityMeteorStorm) };
    assert!(!valid_location(&mut h, &meteor));
    h.terrain = Some(TerrainType::CLIFF);
    assert!(valid_location(&mut h, &meteor));
}

#[test]
fn volcano_checks_all_columns_in_order_until_the_first_bad_tile() {
    let volcano = location(Calamity::kCalamityVolcano);
    let mut h = Host { exists: true, side: 3, ..Host::default() };
    assert!(valid_location(&mut h, &volcano));
    assert_eq!(h.tiles, [[3, 4], [3, 5], [3, 6], [4, 4], [4, 5], [4, 6], [5, 4], [5, 5], [5, 6]]);
    h.tiles.clear();
    h.edge = Some([4, 4]);
    assert!(!valid_location(&mut h, &volcano));
    assert_eq!(h.tiles, [[3, 4], [3, 5], [3, 6]]);
    h.tiles.clear();
    h.blocked_at = Some([-1, 0]);
    assert!(!valid_location(&mut h, &EeCalamityCast { tile: [0, 0], ..volcano }));
    assert_eq!(h.tiles, [[-1, -1], [-1, 0]]);
    h.tiles.clear();
    h.exists = false;
    assert!(!valid_location(&mut h, &volcano));
    assert!(h.tiles.is_empty());
}

#[test]
fn areas_round_up_and_teleport_and_radio_operators_check_their_own_tiles() {
    let mut h = Host { area: Some(([4, 5], 3)), ..Host::default() };
    for radius in [5, 6] {
        let area = EeCalamityCast { radius, ..location(Calamity::kCalamityAreaEffect) };
        assert!(valid_location(&mut h, &area));
    }
    let teleport = location(Calamity::kCalamityTeleport);
    assert!(!valid_location(&mut h, &teleport));
    h.area = Some(([4, 5], 2));
    assert!(valid_location(&mut h, &teleport));
    h.blocked = true;
    assert!(!valid_location(&mut h, &teleport));
    let special = location(Calamity::kCalamitySpecialLocation);
    assert!(valid_location(&mut h, &special));
    h.radio_man = true;
    assert!(!valid_location(&mut h, &special));
    h.free = true;
    assert!(valid_location(&mut h, &special));
}
