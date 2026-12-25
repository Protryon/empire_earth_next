//! The decisions' and the walks' tests: hand-built records and fake worlds (every host call logged).

use std::collections::BTreeMap;

use crate::combat::decide::*;
use crate::combat::regions::TileRect;
use crate::combat::walks::*;
use crate::ids::UnitHandle;

fn convertible() -> EeCombatCanConvertIn {
    EeCombatCanConvertIn {
        enemy: 1,
        conversion_rate: 1.0,
        resistance: 0.5,
        target_hit_points: 10,
        attackable: 1,
        damage: 1.0,
        power: 100,
        cost: 50,
        range: 4.0,
        ..Default::default()
    }
}

#[test]
fn can_convert_follows_the_original_rules() {
    let base = convertible();
    assert_eq!(can_convert(&base), EeCombatCanConvertOut { result: 1, flag_written: 1, flag: 0 });
    // shielded: the flag is written and the result false
    let shielded = EeCombatCanConvertIn { shielded: 1, ..base };
    assert_eq!(can_convert(&shielded), EeCombatCanConvertOut { result: 0, flag_written: 1, flag: 1 });
    // a cyber priest or target: no shield test, the flag stays unwritten
    let cyber = EeCombatCanConvertIn { target_cyber: 1, shielded: 1, ..base };
    assert_eq!(can_convert(&cyber), EeCombatCanConvertOut { result: 1, flag_written: 0, flag: 0 });
    // early outs write nothing
    for i in [
        EeCombatCanConvertIn { same_player: 1, ..base },
        EeCombatCanConvertIn { enemy: 0, ..base },
        EeCombatCanConvertIn { conversion_rate: 0.0, ..base },
        EeCombatCanConvertIn { target_disabled: 1, ..base },
    ] {
        assert_eq!(can_convert(&i), EeCombatCanConvertOut::default());
    }
    // NaN rate goes on (`<= 0` is false), a protected disabled target too
    assert_eq!(can_convert(&EeCombatCanConvertIn { conversion_rate: f32::NAN, ..base }).result, 1);
    assert_eq!(can_convert(&EeCombatCanConvertIn { target_disabled: 1, target_protected: 1, ..base }).result, 1);
    // resistance 1: only a town center with the adaptation power (not a crusader's nor a building priest's)
    let resistant = EeCombatCanConvertIn { resistance: 1.0, ..base };
    assert_eq!(can_convert(&resistant).result, 0);
    let town = EeCombatCanConvertIn { target_town_center: 1, adaptation: 1, ..resistant };
    assert_eq!(can_convert(&town).result, 1);
    assert_eq!(can_convert(&EeCombatCanConvertIn { crusader: 1, ..town }).result, 0);
    // faith, damage, hit points, priests
    assert_eq!(can_convert(&EeCombatCanConvertIn { power: 49, ..base }).result, 0);
    assert_eq!(can_convert(&EeCombatCanConvertIn { power: 50, ..base }).result, 1);
    assert_eq!(can_convert(&EeCombatCanConvertIn { damage: 0.0, ..base }).result, 0);
    assert_eq!(can_convert(&EeCombatCanConvertIn { target_hit_points: 0, ..base }).result, 0);
    assert_eq!(can_convert(&EeCombatCanConvertIn { same_category: 1, ..base }).result, 0);
    assert_eq!(can_convert(&EeCombatCanConvertIn { same_category: 1, converts_priests: 1, ..base }).result, 1);
    // buildings: only town centers and settlements, with the power, from the Copper Age
    let building = EeCombatCanConvertIn { target_land_building: 1, ..base };
    assert_eq!(can_convert(&building).result, 0);
    let settlement = EeCombatCanConvertIn { target_settlement: 1, adaptation: 1, at_copper: 1, ..building };
    assert_eq!(can_convert(&settlement).result, 1);
    assert_eq!(can_convert(&EeCombatCanConvertIn { at_copper: 0, ..settlement }).result, 0);
    assert_eq!(can_convert(&EeCombatCanConvertIn { converts_buildings: 1, ..building }).result, 1);
    // a building priest: its range (3D, strict), no land priests without converts_priests
    let temple = EeCombatCanConvertIn { building_priest: 1, target_x: 3.0, target_z: 0.0, ..base };
    assert_eq!(can_convert(&temple).result, 1);
    assert_eq!(can_convert(&EeCombatCanConvertIn { target_x: 4.0, ..temple }).result, 0);
    assert_eq!(can_convert(&EeCombatCanConvertIn { target_x: 3.0, target_z: 3.0, ..temple }).result, 0);
    assert_eq!(can_convert(&EeCombatCanConvertIn { target_land_priest: 1, ..temple }).result, 0);
}

#[test]
fn can_heal_needs_a_wounded_friend_in_the_set() {
    let base = EeCombatCanHealIn {
        has_set: 1,
        repairable: 1,
        hit_points: 50,
        maximum: 100,
        threshold: 0.5,
        same_player: 1,
        in_set: 1,
        ..Default::default()
    };
    assert_eq!(can_heal(&base), 1);
    assert_eq!(can_heal(&EeCombatCanHealIn { hit_points: 51, ..base }), 0);
    assert_eq!(can_heal(&EeCombatCanHealIn { same_unit: 1, ..base }), 0);
    assert_eq!(can_heal(&EeCombatCanHealIn { same_player: 0, ..base }), 0);
    assert_eq!(can_heal(&EeCombatCanHealIn { same_player: 0, allied: 1, ..base }), 1);
    assert_eq!(can_heal(&EeCombatCanHealIn { in_set: 0, ..base }), 0);
    assert_eq!(can_heal(&EeCombatCanHealIn { has_set: 0, ..base }), 0);
    assert_eq!(can_heal(&EeCombatCanHealIn { repairable: 0, ..base }), 0);
    // a zero maximum: 50 / 0 is infinite, above any threshold
    assert_eq!(can_heal(&EeCombatCanHealIn { maximum: 0, ..base }), 0);
}

#[test]
fn drop_point_scales_lowers_and_places() {
    let mut t = [[0.0f32; 4]; 4];
    t[0][0] = 1.0;
    t[1][1] = 1.0;
    t[2][2] = 1.0;
    t[3][3] = 1.0;
    t[0][3] = 10.0;
    t[1][3] = 20.0;
    t[2][3] = 1.0;
    let model = EeCombatDropIn {
        kind: DropKind::Model,
        offset: [1.0, 2.0, 4.0],
        scale: 0.5,
        built: 1,
        hit_points: 25,
        max_hit_points: 100,
        transformation: t,
        ..Default::default()
    };
    assert_eq!(drop_point(&model), EeCombatDropOut { x: 10.5, y: 21.0, z: 3.0 });
    // unbuilt: the height x hit points / maximum
    assert_eq!(drop_point(&EeCombatDropIn { built: 0, ..model }), EeCombatDropOut { x: 10.5, y: 21.0, z: 1.5 });
    let tile = EeCombatDropIn { kind: DropKind::Tile, tile_x: 3, tile_y: 7, tile_height: 2.25, ..Default::default() };
    assert_eq!(drop_point(&tile), EeCombatDropOut { x: 3.5, y: 7.5, z: 2.25 });
    assert_eq!(drop_point(&EeCombatDropIn { kind: DropKind::None, ..model }), EeCombatDropOut::default());
}

/// A world of walls: per tile, the height its top reaches (bare: true above the ground for any wall).
struct Walls {
    tops: BTreeMap<(i32, i32), f32>,
    line: Vec<(i32, i32)>,
    top: EeCombatTargetTop,
    log: Vec<String>,
}

impl LineHost for Walls {
    fn start_height(&mut self, bare: bool, _sim_world: &crate::World) -> f32 {
        self.log.push(format!("start {bare}"));
        1.0
    }
    fn tile_line(&mut self, [from_x, from_y]: [i32; 2], [to_x, to_y]: [i32; 2]) -> Vec<(i32, i32)> {
        self.log.push(format!("line {from_x},{from_y} {to_x},{to_y}"));
        self.line.clone()
    }
    fn target_top(&mut self, _sim_world: &crate::World) -> EeCombatTargetTop {
        self.log.push("top".into());
        self.top
    }
    fn tile_top_above(&mut self, x: i32, y: i32, height: f32, bare: bool) -> bool {
        self.log.push(format!("above {x},{y} {height} {bare}"));
        self.tops.get(&(x, y)).is_some_and(|&t| t > height)
    }
}

fn walls(line: &[(i32, i32)], tops: &[((i32, i32), f32)]) -> Walls {
    Walls {
        tops: tops.iter().copied().collect(),
        line: line.to_vec(),
        top: EeCombatTargetTop {
            present: 1,
            box_top: 2.0,
            scale: 1.0,
            built: 0,
            hit_points: 50,
            max_hit_points: 100,
            z: 3.0,
        },
        log: Vec::new(),
    }
}

#[test]
fn line_of_fire_rises_from_the_weapon_to_the_top() {
    let sim_world = &mut crate::World::new();
    // from (0,0) to (4,0): three tiles between, the shot from z 1 to 2 * 0.5 + 3 = 4 in four steps
    let input = EeCombatLineIn { from: [0, 0], to: [4, 0], target_alive: true, ..Default::default() };
    let mut w = walls(&[(1, 0), (2, 0), (3, 0)], &[]);
    assert_eq!(line_blocked(&input, &mut w, sim_world), EeCombatLineOut { blocked: false, last: [3, 0] });
    assert_eq!(
        w.log,
        ["start false", "line 0,0 4,0", "top", "above 1,0 1.75 false", "above 2,0 2.5 false", "above 3,0 3.25 false"]
    );
    // a wall at (2,0) reaching 2.6 stops the shot there
    let mut w = walls(&[(1, 0), (2, 0), (3, 0)], &[((2, 0), 2.6)]);
    assert_eq!(line_blocked(&input, &mut w, sim_world), EeCombatLineOut { blocked: true, last: [2, 0] });
    assert_eq!(w.log.len(), 5);
    // bare (melee): no top, the height stays the start's
    let mut w = walls(&[(1, 0), (2, 0), (3, 0)], &[((3, 0), 1.5)]);
    let bare = EeCombatLineIn { bare: true, ..input };
    assert_eq!(line_blocked(&bare, &mut w, sim_world), EeCombatLineOut { blocked: true, last: [3, 0] });
    assert_eq!(w.log[..3], ["start true", "line 0,0 4,0", "above 1,0 1 true"]);
}

#[test]
fn a_reversed_shot_keeps_the_axes_and_the_first_of_two_blockers() {
    let world = &mut crate::World::new();
    let input = EeCombatLineIn { from: [2, -4], to: [-2, -4], target_alive: true, bare: true, ..Default::default() };
    let mut host = walls(&[(1, -4), (0, -4), (-1, -4)], &[((0, -4), 3.0), ((-1, -4), 4.0)]);
    assert_eq!(line_blocked(&input, &mut host, world), EeCombatLineOut { blocked: true, last: [0, -4] });
    assert_eq!(host.log, ["start true", "line 2,-4 -2,-4", "above 1,-4 1 true", "above 0,-4 1 true"]);
}

#[test]
fn line_of_fire_diagonal_corners_and_skips() {
    let sim_world = &mut crate::World::new();
    // a diagonal step blocked by both corner tiles at the corner height
    let input = EeCombatLineIn { from: [0, 0], to: [2, 2], target_alive: true, bare: true, ..Default::default() };
    let mut w = walls(&[(1, 1)], &[((1, 0), 5.0), ((0, 1), 5.0)]);
    assert_eq!(line_blocked(&input, &mut w, sim_world), EeCombatLineOut { blocked: true, last: [1, 0] });
    // the end: a diagonal last step into the target, both corners walled
    let mut w = walls(&[(1, 1)], &[((2, 1), 5.0), ((1, 2), 5.0)]);
    assert_eq!(line_blocked(&input, &mut w, sim_world), EeCombatLineOut { blocked: true, last: [2, 1] });
    // adjacent, dead or skipping: no walk, (0, 0)
    for i in [
        EeCombatLineIn { to: [1, 0], ..input },
        EeCombatLineIn { target_alive: false, ..input },
        EeCombatLineIn { skips_check: true, ..input },
    ] {
        let mut w = walls(&[(1, 1)], &[]);
        assert_eq!(line_blocked(&i, &mut w, sim_world), EeCombatLineOut { blocked: false, last: [0, 0] });
        assert!(w.log.is_empty());
    }
    // no tiles: step 0, the end test only
    let mut w = walls(&[], &[]);
    let far = EeCombatLineIn { bare: false, ..input };
    assert_eq!(line_blocked(&far, &mut w, sim_world), EeCombatLineOut { blocked: false, last: [0, 0] });
    assert_eq!(w.log, ["start false", "line 0,0 2,2", "top"]);
}

const fn unit(raw: usize) -> Option<UnitHandle> {
    UnitHandle::from_raw(raw)
}

fn units<const N: usize>(raw: [usize; N]) -> Vec<UnitHandle> {
    raw.into_iter().filter_map(unit).collect()
}

/// A map of tile lists; units are handles 100 + n.
struct Field {
    tiles: BTreeMap<(i32, i32), Vec<UnitHandle>>,
    distance: BTreeMap<UnitHandle, f32>,
    own: Vec<UnitHandle>,
    untargetable: Vec<UnitHandle>,
    log: Vec<String>,
}

impl AreaRead for Field {
    fn occupants(&self, x: i32, y: i32) -> Vec<UnitHandle> {
        self.tiles.get(&(x, y)).cloned().unwrap_or_default()
    }
    fn parent(&self, unit: UnitHandle) -> Option<UnitHandle> {
        Some(unit)
    }
    fn distance(&self, unit: UnitHandle) -> f32 {
        self.distance[&unit]
    }
    fn targetable(&self, unit: UnitHandle) -> bool {
        !self.untargetable.contains(&unit)
    }
    fn same_player(&self, unit: UnitHandle) -> bool {
        self.own.contains(&unit)
    }
}

fn area_victims(input: &EeCombatAreaIn, field: &mut Field) {
    let mut scan = AreaScan::new(*input);
    while let Some(unit) = scan.next(field) {
        field.log.push(format!("hit {}", unit.raw()));
    }
}

#[test]
fn splash_resumes_the_current_tile_but_reads_the_next_tile_after_damage() {
    let mut f = Field {
        tiles: [((0, 0), units([1, 2])), ((0, 1), units([3]))].into_iter().collect(),
        distance: [
            (UnitHandle::fixture(1), 0.),
            (UnitHandle::fixture(2), 0.),
            (UnitHandle::fixture(3), 0.),
            (UnitHandle::fixture(4), 0.),
        ]
        .into_iter()
        .collect(),
        own: vec![],
        untargetable: vec![],
        log: vec![],
    };
    let mut scan = AreaScan::new(EeCombatAreaIn { radius: 1., ..Default::default() });
    assert_eq!(scan.next(&f), unit(1));
    f.tiles.clear();
    f.tiles.insert((0, 1), units([1, 4]));
    assert_eq!(scan.next(&f), unit(2));
    assert_eq!(scan.next(&f), unit(4));
    assert_eq!(scan.next(&f), None);
    assert_eq!(scan.victims, units([1, 2, 4]));
}

#[test]
fn area_victims_walk_columns_then_rows_once_each() {
    let mut f = Field {
        tiles: [
            ((4, 5), units([101, 102])),
            ((5, 4), units([103])),
            ((5, 5), units([104, 101])),
            ((6, 6), units([105])),
        ]
        .into_iter()
        .collect(),
        distance: [
            (UnitHandle::fixture(101), 1.0),
            (UnitHandle::fixture(102), 4.5),
            (UnitHandle::fixture(103), 1.0),
            (UnitHandle::fixture(104), 0.0),
            (UnitHandle::fixture(105), 2.0),
        ]
        .into_iter()
        .collect(),
        own: units([105]),
        untargetable: units([103]),
        log: Vec::new(),
    };
    // radius 1.5: ceil 2 tiles around (5, 5); 102 out of range, 103 untargetable, 105 own without friendly damage,
    // 101 once (also on the second tile), the target 104 counted as hit already
    let input = EeCombatAreaIn { tile_x: 5, tile_y: 5, radius: 1.5, friendly_factor: 0.0, target: unit(104) };
    area_victims(&input, &mut f);
    assert_eq!(f.log, ["hit 101"]);
    f.log.clear();
    let friendly = EeCombatAreaIn { friendly_factor: 0.5, target: None, ..input };
    area_victims(&friendly, &mut f);
    assert_eq!(f.log, ["hit 101", "hit 104", "hit 105"]);
}

/// Unit regions (2 x 2 tiles each): units are handles with an id, a tile and a size.
struct Regions {
    tiles: BTreeMap<Option<UnitHandle>, (i32, i32)>,
    big: Vec<Option<UnitHandle>>,
    screened: Vec<Option<UnitHandle>>,
    fails: BTreeMap<Option<UnitHandle>, Vec<&'static str>>,
    log: Vec<String>,
}

impl TargetHost for Regions {
    fn screen(
        &mut self,
        unit: Option<UnitHandle>,
        area: &TileRect,
        _sim_world: &mut crate::World,
    ) -> Option<RegionCandidate> {
        (area.contains(self.tiles[&unit].into()) && !self.screened.contains(&unit)).then_some(RegionCandidate {
            id: 1000 - UnitHandle::opt_raw(unit) as u32,
            multiple: self.big.contains(&unit),
        })
    }
    fn eligible(&mut self, t: Option<UnitHandle>, skip_kind: bool, _sim_world: &mut crate::World) -> bool {
        let kind_six = !skip_kind && self.check("tech_kind_6", t);
        let enemy = !self.check("not_enemy", t) && !self.check("disabled", t);
        let nature = enemy && self.check("nature", t);
        TargetCheck { kind_six, enemy, nature }.acceptable(|| self.check("attacked_by", t))
            && self.check("can_target_class", t)
            && !self.check("foundation", t)
            && self.check("seen", t)
            && !self.check("part_left_out", t)
            && self.check("can_attack_class", t)
            && !self.check("ignored", t)
    }
}

fn regions() -> Regions {
    Regions {
        tiles: [(unit(1), (0, 0)), (unit(2), (1, 1)), (unit(3), (2, 0)), (unit(4), (0, 2)), (unit(5), (5, 5))]
            .into_iter()
            .collect(),
        big: Vec::new(),
        screened: Vec::new(),
        fails: BTreeMap::new(),
        log: Vec::new(),
    }
}

#[test]
fn units_in_area_walks_regions_from_their_backs() {
    let sim_world = &mut crate::World::new();
    let area = TileRect { left: 0, top: 0, right: 3, bottom: 3 };
    let mut r = regions();
    let mut grid = crate::combat::regions::EeCombatUnitRegions::new(2, 2);
    for (x, y, raw) in [(0, 0, 1), (0, 0, 2), (1, 0, 3), (0, 1, 4), (0, 1, 5)] {
        grid.add(x, y, unit(raw));
    }
    // column 0: region (0,0) back to front, then (0,1) (5 is outside the area); column 1: (1,0)
    assert_eq!(units_in_area(&area, &grid, &mut r, sim_world), [2, 1, 4, 3].map(unit));
    r.screened = vec![unit(1)];
    assert_eq!(units_in_area(&area, &grid, &mut r, sim_world), [2, 4, 3].map(unit));
    // a big unit: sorted by id (1000 - handle) and unique
    r.screened.clear();
    r.big = vec![unit(4)];
    grid.add(1, 0, unit(2));
    assert_eq!(units_in_area(&area, &grid, &mut r, sim_world), [4, 3, 2, 1].map(unit));
}

#[test]
fn choose_target_takes_the_first_that_passes_in_the_original_order() {
    let sim_world = &mut crate::World::new();
    let mut r = regions();
    r.fails = [(unit(1), vec!["not_enemy"]), (unit(2), vec!["nature", "attacked_by"])].into_iter().collect();
    assert_eq!(choose_target(&[1, 2, 3].map(unit), true, &mut r, sim_world), Some(2));
    assert_eq!(
        r.log,
        [
            "not_enemy 1",
            "not_enemy 2",
            "disabled 2",
            "nature 2",
            "attacked_by 2",
            "not_enemy 3",
            "disabled 3",
            "nature 3",
            "can_target_class 3",
            "foundation 3",
            "seen 3",
            "part_left_out 3",
            "can_attack_class 3",
            "ignored 3"
        ]
    );
    // the kind test: asked per candidate unless skipped; its last answer stays for the next candidates when skipped
    let mut r = regions();
    r.fails = [(unit(1), vec!["tech_kind_6"])].into_iter().collect();
    assert_eq!(choose_target(&[1, 3].map(unit), false, &mut r, sim_world), Some(1));
    assert_eq!(r.log[..4], ["tech_kind_6 1", "not_enemy 1", "disabled 1", "nature 1"]);
    assert_eq!(r.log[4], "tech_kind_6 3");
    let mut r = regions();
    r.fails = [(unit(3), vec!["ignored"]), (unit(4), vec!["seen"])].into_iter().collect();
    assert_eq!(choose_target(&[3, 4].map(unit), true, &mut r, sim_world), None);
    assert_eq!(choose_target(&[], true, &mut r, sim_world), None);
}

impl Regions {
    fn check(&mut self, test: &'static str, unit: Option<UnitHandle>) -> bool {
        self.log.push(format!("{test} {}", UnitHandle::opt_raw(unit)));
        // a test "fails" for the unit when listed: the negative tests (enemy, disabled...) answer true then
        let listed = self.fails.get(&unit).is_some_and(|v| v.contains(&test));
        match test {
            "attacked_by" | "can_target_class" | "seen" | "can_attack_class" => !listed,
            _ => listed,
        }
    }
}

#[test]
fn ranged_corners_use_half_a_step_then_the_last_height_and_stop_on_the_first_low_side() {
    let mut probes = Vec::new();
    let out = scan_obstructions([1, 1], [3, 3], [[2, 2]], 2.0, Some(4.0), |tile, z| {
        probes.push((tile, z));
        matches!(tile, [3, 2] | [2, 3])
    });
    assert_eq!(probes, [([2, 1], 4.0), ([2, 2], 6.0), ([3, 2], 6.0), ([2, 3], 6.0)]);
    assert_eq!(out, EeCombatLineOut { blocked: true, last: [3, 2] });
}

#[test]
fn a_level_walk_remembers_the_first_corner_tile_but_checks_both_sides_in_order() {
    let mut probes = Vec::new();
    let out = scan_obstructions([3, 3], [1, 1], [[2, 2]], 1.25, None, |tile, z| {
        probes.push((tile, z));
        true
    });
    assert_eq!(probes, [([2, 3], 1.25), ([3, 2], 1.25)]);
    assert_eq!(out, EeCombatLineOut { blocked: true, last: [2, 3] });
}
