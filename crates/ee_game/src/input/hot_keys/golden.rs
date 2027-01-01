//! The hot key events against the real C++: a scratch driver (`build/sc8/hotkeys_driver.cpp`) ran the unmodified
//! `EEUIEHotKeyEvents.cpp` over a fake current player (8 units: some without a complex unit, some parts of another,
//! carried or contained; their classes, stats, commands, goals and locations; the selected group, the saved groups
//! and the group buttons), the keyboard's Shift, the map under the view's centre, the camera, the mini map, the
//! alarm sound (loaded for the second half) and the communications: one session of 2,000 cases, each perturbing the
//! units (printed), then firing one event drawn from the creators' arguments and a few more (`golden_hot_keys.txt`).
//! The replay builds the host's unit records from the printed units the way `hud_views::hot_key_units` does and
//! prints what the driver's fakes print for each host call. The driver relinked over `EEScreens.cpp` and this crate
//! prints the same file, and the same on seeds 2-4 at 25,000 cases.

use super::*;
use ee_sim::ids::FamilyId;
use ee_sim::unit_ids::EEUnitCategory;

const GOLDEN: &[u8] = include_bytes!("../golden_hot_keys.txt");

/// A printed unit.
#[derive(Clone, Default)]
struct Unit {
    complex: i64,
    hp: i32,
    tile: bool,
    id: u32,
    unit_type: ClassId,
    category: EEUnitCategory,
    family: FamilyId,
    ammo: u32,
    command: i64,
    velocity: u32,
    max_hp: i32,
    commandable: bool,
    tile_x: i64,
    disabled: bool,
    previous: i64,
    goal: Option<EEUnitGoalKind>,
    container: i64,
    at: [u32; 3],
    selected: bool,
}

#[derive(Default)]
struct World {
    out: Vec<String>,
    shift: i64,
    on_map: bool,
    target: (u32, u32),
    center: (u32, u32),
    first: i64,
    alarm: bool,
    units: Vec<Unit>,
    following: bool,
    walk: ee_hud::cycle::Walk,
}

impl World {
    fn line(&mut self, text: String) {
        self.out.push(text);
    }
}

impl HotKeyHost for World {
    fn update_selection(&mut self, _: &mut ee_sim::World) {
        self.line("  updateselection -1 1".into());
    }
    fn reset_saved(&mut self, _: &mut ee_sim::World) {
        self.line("  savedreset 20 1".into());
    }
    fn send(&mut self, selection: Selection) {
        match selection {
            Selection::Group { action, group } => match action {
                GroupAction::Select { add } => self.line(format!("  local 132 255 {group} {}", u8::from(add))),
                GroupAction::AddSelection => self.line(format!("  local 130 255 {group}")),
                GroupAction::Create => self.line(format!("  local 131 255 {group}")),
            },
            Selection::SelectUnit(id) => self.line(format!("  local 72 255 {id}")),
            Selection::AddUnit(id) => self.line(format!("  local 118 255 {id}")),
        }
    }
    fn refresh_group(&mut self, group: u8, _: &ee_sim::World) {
        self.line(format!("  firstunit -> {}", self.first));
        self.line(format!("  groupbutton {} {}", 0xd4 + group, self.first));
    }
    fn player_event(&mut self, _: &mut ee_sim::World) {
        self.line("  postaction".into());
    }
    fn shift_value(&mut self) -> i32 {
        self.line("  keyentity 225".into());
        self.shift as i32
    }
    fn alarm(&mut self) {
        if self.alarm {
            self.line("  play 77 1 0 1 0 0".into());
        }
    }
    fn center(&mut self, index: usize, _sim_world: &mut ee_sim::World) {
        let c = self.units[index].complex as usize;
        let at = self.units[c].at;
        self.line("  camchanged".into());
        self.line(format!("  camlocation {:08x} {:08x} {:08x} 0 1", at[0], at[1], at[2]));
        self.line("  minimaprefresh".into());
        self.following = false;
    }
    fn idle_walk<R>(&mut self, step: impl FnOnce(&mut ee_hud::cycle::Walk) -> R) -> R {
        step(&mut self.walk)
    }
    fn units(&mut self, distances: bool, _sim_world: &ee_sim::World) -> Vec<EeScreensHotKeyUnit> {
        let (mut tx, mut ty) = (f32::from_bits(self.target.0), f32::from_bits(self.target.1));
        if distances {
            self.line(format!("  locationat {:08x} {:08x} 1 -> {}", self.center.0, self.center.1, self.on_map as i32));
            if !self.on_map {
                self.line("  tileat".into());
                tx = tx as i32 as f32 + 0.5;
                ty = ty as i32 as f32 + 0.5;
            }
        }
        let us = &self.units;
        us.iter()
            .map(|u| {
                let mut r = EeScreensHotKeyUnit { unit_id: u.id, ..Default::default() };
                if u.complex < 0 {
                    return r;
                }
                let c = &us[u.complex as usize];
                r.has_complex = true;
                r.alive = u.hp > 0;
                r.on_tile = u.tile;
                if u.hp > 0 && u.tile {
                    r.complex_id = c.id;
                    r.unit_type = u.unit_type;
                    r.category = u.category;
                    r.command = EEUnitActionID::from_id(c.command.max(0) as u32).unwrap_or_default();
                    r.max_velocity = f32::from_bits(u.velocity);
                }
                r.selected = c.selected;
                r.c_airplane = matches!(
                    c.category,
                    EEUnitCategory::kUnitCategoryAirplane | EEUnitCategory::kUnitCategoryPlanetSpaceship
                );
                r.c_hit_points = c.hp;
                r.c_commandable = c.commandable;
                r.c_on_tile = c.tile_x != -10000;
                r.c_contained = c.container >= 0;
                r.c_disabled = c.disabled;
                r.c_has_previous_part = c.previous >= 0;
                r.c_goal_kind = c.goal.map(Some);
                r.c_family = c.family;
                r.c_ammo = c.ammo;
                r.c_type = c.unit_type;
                r.c_max_hit_points = c.max_hp;
                if distances {
                    let at = if c.container >= 0 { us[c.container as usize].at } else { c.at };
                    let dx = f32::from_bits(at[0]) - tx;
                    let dy = f32::from_bits(at[1]) - ty;
                    let dz = 0.0f32; // (both points at z 0, as the host sets them)
                    r.distance = dx * dx + dy * dy + dz * dz;
                }
                r
            })
            .collect()
    }
}

/// A unit's printed fields: `[i cN hpN tN idN tyN caN faN amN cmdN vH mhpN coN txN diN ppN gN gkN inN at H H H selN]`.
fn read_unit(text: &str) -> Unit {
    let v: Vec<&str> = text.split(' ').collect();
    let n = |w: &str, p: &str| w.strip_prefix(p).unwrap_or_else(|| panic!("{w} {p}")).parse::<i64>().unwrap();
    let hex = |w: &str| u32::from_str_radix(w, 16).unwrap();
    Unit {
        complex: n(v[1], "c"),
        hp: n(v[2], "hp") as i32,
        tile: n(v[3], "t") != 0,
        id: n(v[4], "id") as u32,
        unit_type: ClassId::new(n(v[5], "ty") as u16),
        category: EEUnitCategory::from_id(n(v[6], "ca") as u32).unwrap(),
        family: FamilyId::new(n(v[7], "fa") as i32),
        ammo: n(v[8], "am") as u32,
        command: n(v[9], "cmd"),
        velocity: hex(v[10].strip_prefix('v').unwrap()),
        max_hp: n(v[11], "mhp") as i32,
        commandable: n(v[12], "co") != 0,
        tile_x: n(v[13], "tx"),
        disabled: n(v[14], "di") != 0,
        previous: n(v[15], "pp"),
        goal: (n(v[16], "g") != 0).then(|| EEUnitGoalKind::from_id(n(v[17], "gk") as u32).unwrap()),
        container: n(v[18], "in"),
        at: [hex(v[20]), hex(v[21]), hex(v[22])],
        selected: n(v[23], "sel") != 0,
    }
}

fn read_state(w: &mut World, line: &str) {
    let (head, units) = line.split_once(" units").unwrap();
    let v: Vec<&str> = head.split_whitespace().collect();
    let at = |key: &str| v.iter().position(|x| *x == key).unwrap() + 1;
    let hex = |s: &str| u32::from_str_radix(s, 16).unwrap();
    w.shift = v[at("shift")].parse().unwrap();
    w.on_map = v[at("onmap")] == "1";
    w.target = (hex(v[at("target")]), hex(v[at("target") + 1]));
    w.center = (hex(v[at("center")]), hex(v[at("center") + 1]));
    w.first = v[at("first")].parse().unwrap();
    w.alarm = v[at("alarm")] == "1";
    w.units = units.split('[').skip(1).map(|u| read_unit(u.trim().trim_end_matches(']'))).collect();
}

/// The shortcut of a driver's kind.
fn shortcut_of(kind: &[&str]) -> Shortcut {
    let n = |i: usize| kind[i].parse::<u32>().unwrap();
    let group = |action| Shortcut::Group { action, group: n(1) as u8 };
    match kind[0] {
        "select_group" => group(GroupAction::Select { add: n(2) != 0 }),
        "add_to_group" => group(GroupAction::AddSelection),
        "create_group" => group(GroupAction::Create),
        "player_event" => Shortcut::PlayerEvent,
        "aircraft" => Shortcut::Aircraft(Aircraft::ALL[n(1) as usize]),
        "unit_selection" => Shortcut::units(Some(ClassId::new(n(1) as u16)), n(2) != 0, n(3) != 0, n(4) != 0),
        other => panic!("kind {other}"),
    }
}

#[test]
fn golden_hot_keys() {
    let sim_world = &mut ee_sim::World::new();
    let text = String::from_utf8(GOLDEN.to_vec()).unwrap().replace("\r\n", "\n");
    let mut cases: Vec<Vec<&str>> = Vec::new();
    for line in text.lines() {
        if line.starts_with("case ") {
            cases.push(Vec::new());
        }
        cases.last_mut().unwrap().push(line);
    }
    assert_eq!(cases.len(), 2000);
    let mut w = World::default();
    let mut nearest = 0;
    let mut kinds = std::collections::BTreeSet::new();
    for (n, case) in cases.iter().enumerate() {
        let kind: Vec<&str> = case[0].split(' ').skip(2).collect();
        kinds.insert(kind[0].to_string());
        // port: the next idle citizen is the nearest one, not the next by id.
        if kind[0] == "unit_selection" && kind[2] != "0" && kind[4] == "0" {
            nearest += 1;
            continue;
        }
        read_state(&mut w, case[1]);
        w.out.clear();
        w.following = true;
        shortcut_of(&kind).run(&mut w, sim_world);
        w.line("  result 0".into());
        let after = format!("  after following {}", w.following as i32);
        w.line(after);
        let expected = &case[2..];
        for (i, e) in expected.iter().enumerate() {
            assert!(i < w.out.len(), "case {n} ({}): missing line {i}: {e}", case[0]);
            assert_eq!(w.out[i], *e, "case {n} ({}) line {i}", case[0]);
        }
        assert_eq!(w.out.len(), expected.len(), "case {n}: extra lines {:?}", &w.out[expected.len()..]);
    }
    assert_eq!(kinds.len(), 6);
    assert_eq!(nearest, 88);
}

#[test]
fn hud_idle_citizen_uses_captured_shift() {
    let sim_world = &mut ee_sim::World::new();
    let unit = Unit {
        id: 17,
        hp: 1,
        tile: true,
        category: EEUnitCategory::kUnitCategoryLandCitizen,
        command: EEUnitActionID::kActionIdle as i64,
        ..Unit::default()
    };
    for (shift, expected) in [(true, "  local 118 255 17"), (false, "  local 72 255 17")] {
        let mut h = World { shift: i64::from(!shift), units: vec![unit.clone()], ..World::default() };
        IdleUnit::Citizen.select(&mut h, shift, sim_world);
        assert!(h.out.iter().any(|s| s == expected));
        assert!(!h.out.iter().any(|s| s == "  keyentity 225"));
    }
}

#[test]
fn tab_visits_the_idle_citizens_from_the_view_outwards() {
    let sim_world = &mut ee_sim::World::new();
    let citizen = |index, id, x: f32| Unit {
        complex: index,
        id,
        hp: 1,
        tile: true,
        category: EEUnitCategory::kUnitCategoryLandCitizen,
        command: EEUnitActionID::kActionIdle as i64,
        container: -1,
        at: [x.to_bits(), 0, 0],
        ..Unit::default()
    };
    let units = vec![citizen(0, 17, 80.), citizen(1, 18, 12.), citizen(2, 19, 10.)];
    let mut h = World { on_map: true, target: (9f32.to_bits(), 0), units, ..World::default() };
    for expected in [19, 18, 17, 18] {
        h.out.clear();
        Shortcut::units(Some(known::unit::CITIZEN), true, false, false).run(&mut h, sim_world);
        assert!(h.out.contains(&format!("  local 72 255 {expected}")), "{expected}: {:?}", h.out);
        assert!(h.out.iter().any(|s| s == "  camchanged"));
        // the selection and the view follow
        for unit in &mut h.units {
            unit.selected = unit.id == expected;
            if unit.selected {
                h.target.0 = unit.at[0];
            }
        }
    }
}
