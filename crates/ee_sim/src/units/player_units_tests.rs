use super::*;
use crate::ids::{PlayerHandle, UnitHandle};
use crate::units::player::Node;
use crate::units::player_stats::EeUnitsPlayerStats;

/// A player's world: its units by address (1..), their order, the tech nodes (id -> node kind, made class), the
/// classes that are heroes, the state bits, and every call but the reads.
#[derive(Default)]
struct World {
    units: Vec<EeUnitsPlayerUnit>,
    order: Vec<u64>,
    nodes: Vec<(i32, i32, i64)>,
    heroes: Vec<i64>,
    citizens: Vec<u32>,
    state: crate::units::player::PlayState,
    players: u32,
    me: u32,
    obsolete: bool,
    upgrades: Vec<i64>,
    set: Vec<i64>,
    pending: Vec<i32>,
    log: Vec<String>,
    /// the upgrade's values before and after its level change, the complex units' flight time and power
    upgrade: Option<[i32; 4]>,
    changed: Option<[i32; 4]>,
    values: (i32, i32),
}

impl UnitChanges for World {
    fn register(&mut self, unit: UnitHandle, keep: bool) {
        self.log.push(format!("register {unit} {keep}"));
    }
    fn activate(&mut self, unit: UnitHandle) {
        self.log.push(format!("activate {unit}"));
    }
    fn placed(&mut self, _: &dyn crate::world::game_hooks::GameWorld, unit: UnitHandle, _sim_world: &mut crate::World) {
        self.log.push(format!("placed {unit}"));
    }
    fn reset_deaths(&mut self, unit: UnitHandle) {
        self.log.push(format!("reset_deaths {unit}"));
    }
    fn join_town(
        &mut self,
        _: &dyn crate::world::game_hooks::GameWorld,
        unit: UnitHandle,
        _sim_world: &mut crate::World,
    ) {
        self.log.push(format!("join_town {unit}"));
    }
    fn join_herd(
        &mut self,
        _: &dyn crate::world::game_hooks::GameWorld,
        unit: UnitHandle,
        _sim_world: &mut crate::World,
    ) {
        self.log.push(format!("join_herd {unit}"));
    }
    fn leave_town(
        &mut self,
        _: &dyn crate::world::game_hooks::GameWorld,
        unit: UnitHandle,
        _sim_world: &mut crate::World,
    ) {
        self.log.push(format!("leave_town {unit}"));
    }
    fn leave_herd(
        &mut self,
        _: &dyn crate::world::game_hooks::GameWorld,
        unit: UnitHandle,
        _sim_world: &mut crate::World,
    ) {
        self.log.push(format!("leave_herd {unit}"));
    }
    fn remove_site(&mut self, _: &dyn crate::world::game_hooks::GameWorld, unit: UnitHandle) {
        self.log.push(format!("remove_site {unit}"));
    }
    fn lost(&mut self, unit: UnitHandle) {
        self.log.push(format!("lost {unit}"));
    }
    fn pulse(&mut self, unit: UnitHandle, _sim_world: &mut crate::World) {
        self.log.push(format!("pulse {unit}"));
    }
    fn wall(
        &mut self,
        _owner: &dyn crate::world::game_hooks::GameWorld,
        unit: UnitHandle,
        remove: bool,
        _sim_world: &mut crate::World,
    ) {
        self.log.push(format!("wall {unit} {remove}"));
    }
    fn recompute(&mut self) {
        self.log.push("recompute".into());
    }
    fn remove_tree(&mut self, _owner: &dyn crate::world::game_hooks::GameWorld, unit: UnitHandle) {
        self.log.push(format!("remove_tree {unit}"));
    }
    fn camouflage(&mut self, on: bool, _sim_world: &mut crate::World) {
        self.log.push(format!("camouflage {on}"));
    }
    fn register_wonder(&mut self, _: &dyn crate::world::game_hooks::GameWorld, unit: UnitHandle) {
        self.log.push(format!("register_wonder {unit}"));
    }
    fn clear_footprint(&mut self, _: &dyn crate::world::game_hooks::GameWorld, unit: UnitHandle) {
        self.log.push(format!("clear_footprint {unit}"));
    }
    fn wonder(&mut self, _: &dyn crate::world::game_hooks::GameWorld, unit: UnitHandle, add: bool) {
        self.log.push(format!("wonder {unit} {add}"));
    }
    fn heal_set(&mut self, index: Option<u32>) {
        self.log.push(format!("heal_set {index:?}"));
    }
    fn hit_points(&mut self, unit: UnitHandle, value: i32) {
        self.log.push(format!("hit_points {unit} {value}"));
    }
}
impl PlayerHost for World {
    fn changes(&mut self) -> &mut dyn UnitChanges {
        self
    }
    fn next_unit(&mut self, previous: Option<UnitHandle>) -> Option<UnitHandle> {
        let index = previous
            .map_or(0, |previous| self.order.iter().position(|&u| u == previous.raw_u64()).map_or(0, |i| i + 1));
        self.order.get(index).copied().and_then(UnitHandle::from_u64)
    }
    fn player_count(&mut self) -> u32 {
        self.players
    }
    fn player_id(&mut self) -> u32 {
        self.me
    }
    fn player_at(&mut self, index: u32) -> u64 {
        100 + u64::from(index)
    }
    fn pending_population(&mut self) -> i32 {
        self.pending.iter().copied().fold(0, i32::wrapping_add)
    }
    fn set_contains(&mut self, _: i32, t: u32) -> bool {
        self.set.contains(&i64::from(t))
    }
    fn container_category(&mut self, u: UnitHandle) -> i32 {
        if u.raw() == 99 {
            CATEGORY_FORTRESS
        } else {
            0
        }
    }
    fn node(&mut self, tech: i32) -> u64 {
        self.nodes.iter().position(|n| n.0 == tech).map_or(0, |p| p as u64 + 1)
    }
    fn node_info(&mut self, node: u64) -> Node {
        let n = self.nodes[node as usize - 1];
        Node::for_test(n.1, n.2)
    }
    fn citizen_contains(&mut self, unit_type: u32) -> bool {
        self.citizens.contains(&unit_type)
    }
    fn obsolete(&mut self, _: i64) -> bool {
        self.obsolete
    }
    fn civ_power(&mut self, _: i32) -> bool {
        false
    }
    fn allow(&mut self, tech: i64, on: bool) {
        self.log.push(format!("allow {tech} {on}"));
    }
    fn unit_technology(&mut self, _: &dyn crate::world::game_hooks::GameWorld, unit: UnitHandle) {
        let u = self.unit_info(unit);
        let tech = u.technology;
        self.log.push(format!("available {tech} true"));
        if u.complex.is_some() && u.built && self.players > 0 {
            self.log.push(format!("research {tech}"));
        }
        if self.node(tech) != 0 {
            self.log.push(format!("available {tech} false"));
        }
    }
    fn local(&self) -> bool {
        true
    }
    fn request_sharing(
        &mut self,
        _: &dyn crate::world::game_hooks::GameWorld,
        other: u64,
        add: bool,
        _sim_world: &mut crate::World,
    ) {
        self.log.push(format!("request {other} {add}"));
    }
    fn complex_sight(
        &mut self,
        _: &dyn crate::world::game_hooks::GameWorld,
        u: UnitHandle,
        on: bool,
        _sim_world: &mut crate::World,
    ) {
        self.log.push(format!("sight {u} {on}"));
    }

    fn class(&mut self, t: i64) -> Option<crate::units::player::Class> {
        Some(crate::units::player::Class { hero: self.heroes.contains(&t), ..Default::default() })
    }
    fn upgrade_values(&mut self, _: i32) -> Option<[i32; 4]> {
        self.upgrade
    }
    fn upgrade_type(&mut self, slot: usize) -> Option<Option<u32>> {
        self.upgrades.get(slot).map(|&v| u32::try_from(v).ok())
    }
    fn unit_node(&mut self, u: UnitHandle) -> u64 {
        self.order.first().map_or(0, |_| {
            let tech = self.units[u.raw() - 1].technology;
            self.nodes.iter().position(|n| n.0 == tech).map_or(0, |p| p as u64 + 1)
        })
    }
    fn play_state(&mut self) -> crate::units::player::PlayState {
        self.state
    }
    fn refresh_group(&mut self) {
        self.log.push("jit".into());
    }
    fn foundation(&mut self, _: UnitHandle) -> bool {
        false
    }
    fn share_bonus(&mut self, remove: bool) {
        self.log.push(format!("share {remove}"));
    }
    fn wonder_factors(&mut self, _: i64) -> (f32, f32) {
        (0.5, 100.)
    }
    fn upgrade_hit_points(&mut self, i: usize, value: f32) {
        self.log.push(format!("hp {i} {value}"));
    }
    fn change_level(&mut self, kind: i32, improvement: i32, delta: i32) -> Option<(i32, i32)> {
        let [base, flight, power, hp] = self.upgrade?;
        let capacity = (improvement == 8).then_some(if base > 0 { flight } else { power });
        self.log.push(format!("level {kind} {improvement} {delta}"));
        self.upgrade = self.changed;
        if let Some(old) = capacity.filter(|&v| v != 0) {
            let target = Capacity::from_stats(self.changed.unwrap_or_default());
            let (key, value) = match target {
                Capacity::Flight(_) => ("flight", self.values.0),
                Capacity::Power(_) => ("power", self.values.1),
            };
            for (_, u) in self.improved_units(kind as u32) {
                if let Some(complex) = u.complex {
                    self.log.push(format!("{key} {complex} {}", target.scale(value, old)));
                }
            }
        }
        (improvement == 9 && hp != 0).then_some((hp, self.changed.unwrap_or_default()[3]))
    }
    fn unit_info(&mut self, unit: UnitHandle) -> EeUnitsPlayerUnit {
        self.units[unit.raw() - 1]
    }
}

fn unit(unit_type: u32) -> EeUnitsPlayerUnit {
    EeUnitsPlayerUnit { complex: None, unit_type, population: 1, hit_points: 10, ..Default::default() }
}

/// The unit the tables number `n`.
fn h(n: u64) -> UnitHandle {
    UnitHandle::from_u64(n).unwrap()
}

/// the unit at address `n` with itself as its complex unit
fn complex(n: u64, mut u: EeUnitsPlayerUnit) -> EeUnitsPlayerUnit {
    u.complex = Some(h(n));
    u.first_part = true;
    u
}

struct Records {
    saved: Box<EeUnitsPlayerSaved>,
    fields: Box<EeUnitsPlayerFields>,
    stats: EeUnitsPlayerStats,
}

impl Records {
    fn new() -> Self {
        Records { saved: Box::default(), fields: Box::default(), stats: EeUnitsPlayerStats::default() }
    }
    fn run<R>(&mut self, w: &mut World, body: impl FnOnce(&mut Player<World>) -> R) -> R {
        let saved = std::rc::Rc::new(std::cell::RefCell::new(std::mem::take(&mut *self.saved)));
        let fields = std::rc::Rc::new(std::cell::RefCell::new(std::mem::take(&mut *self.fields)));
        let mut p = Player {
            h: w,
            backing: crate::units::player::PlayerBacking::Test {
                saved: std::rc::Rc::clone(&saved),
                fields: std::rc::Rc::clone(&fields),
                stats: Some(&self.stats),
            },
        };
        let res = body(&mut p);
        *self.saved = saved.take();
        *self.fields = fields.take();
        res
    }
}

#[test]
fn add_unit_counts_population_vital_units_and_the_first_capitol() {
    let sim_world = &mut crate::World::new();
    let mut w = World { players: 3, citizens: vec![TYPE_CAPITOL], nodes: vec![(500, 0, 0)], ..Default::default() };
    let mut capitol = complex(1, unit(TYPE_CAPITOL));
    capitol.population = 0;
    capitol.technology = 500;
    capitol.land_building = true;
    capitol.built = true;
    let mut king = complex(2, unit(0x40));
    king.vital = true;
    king.population = 2;
    w.units = vec![capitol, king];
    let mut r = Records::new();
    r.run(&mut w, |p| {
        p.add_unit(
            &crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new())),
            h(1),
            false,
            sim_world,
        );
        p.add_unit(
            &crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new())),
            h(2),
            true,
            sim_world,
        );
    });
    assert_eq!(r.saved.mPopulationCount, 2);
    assert_eq!(r.saved.mEndOfGameCount, 1, "the king (not a land building) is vital");
    assert_eq!(r.saved.mNumCapitols, 1);
    assert_eq!(
        w.log[..9],
        [
            "register 1 false", // RTSPlayer::AddUnit
            "activate 1",       // activated (active class, first part, on the map)
            "available 500 true",
            "research 500",        // built: researched
            "available 500 false", // made unavailable again (it was)
            "placed 1",            // UnitPlaced
            "jit",                 // the first capitol: the JIT buttons
            "allow 1028 true",
            "allow 1025 false",
        ]
    );
    assert_eq!(w.log[9], "allow 1053 false");
    assert_eq!(w.log[10], "reset_deaths 1", "the dead units' statistic");
}

#[test]
fn add_unit_with_the_settlement_obsolete_allows_the_town_center() {
    let sim_world = &mut crate::World::new();
    let mut w = World { players: 3, citizens: vec![TYPE_CAPITOL], obsolete: true, ..Default::default() };
    w.units = vec![unit(TYPE_CAPITOL)];
    let mut r = Records::new();
    r.run(&mut w, |p| {
        p.add_unit(
            &crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new())),
            h(1),
            false,
            sim_world,
        )
    });
    let allows: Vec<&String> = w.log.iter().filter(|l| l.starts_with("allow ")).collect();
    assert_eq!(allows, ["allow 1025 true", "allow 1053 false"]);
    assert!(!w.log.iter().any(|l| l.starts_with("reset_deaths ")), "no complex unit: no statistic");
    // the shutdown skips it
    let mut w = World {
        players: 3,
        citizens: vec![TYPE_CAPITOL],
        state: crate::units::player::PlayState { shutdown: true, ..Default::default() },
        ..Default::default()
    };
    w.units = vec![unit(TYPE_CAPITOL)];
    r.run(&mut w, |p| {
        p.add_unit(
            &crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new())),
            h(1),
            false,
            sim_world,
        )
    });
    assert_eq!(r.saved.mNumCapitols, 2);
    assert!(!w.log.iter().any(|l| l.starts_with("allow ")));
}

#[test]
fn unit_placed_counts_heroes_and_teleporters_and_joins_the_town_and_herd() {
    let sim_world = &mut crate::World::new();
    let owner = &crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new()));
    let mut w = World {
        state: crate::units::player::PlayState { game_screen: true, ..Default::default() },
        ..Default::default()
    };
    let mut hero = complex(1, unit(0x50));
    hero.ai_kind = AI_KIND_HERO;
    let mut gate = complex(2, unit(TYPE_TELEPORTER));
    gate.category = CATEGORY_GATE;
    w.units = vec![hero, gate];
    let mut r = Records::new();
    r.run(&mut w, |p| {
        p.unit_placed(owner, h(1), sim_world);
        p.unit_placed(owner, h(2), sim_world);
    });
    assert_eq!((r.fields.mNumHeroes, r.fields.mNumTeleporters), (1, 1));
    assert_eq!(w.log, ["join_town 1", "join_herd 1", "join_town 2", "join_herd 2", "wall 2 false"]);
    // while loading nothing
    w.state.loading = true;
    w.log.clear();
    r.run(&mut w, |p| p.unit_placed(owner, h(1), sim_world));
    assert!(w.log.is_empty());
    assert_eq!(r.fields.mNumHeroes, 1);
}

#[test]
fn unit_taken_undoes_the_counts_and_the_last_capitol_allows_one_again() {
    let sim_world = &mut crate::World::new();
    let owner = &crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new()));
    let mut w = World {
        state: crate::units::player::PlayState { game_screen: true, ..Default::default() },
        citizens: vec![TYPE_TOWN_CENTER],
        ..Default::default()
    };
    let mut center = complex(1, unit(TYPE_TOWN_CENTER));
    center.land_building = true;
    center.vital = true;
    center.built = true;
    center.blocks_tile = true;
    w.units = vec![center];
    let mut r = Records::new();
    r.saved.mPopulationCount = 5;
    r.saved.mEndOfGameCount = 1;
    r.saved.mNumVitalBuildings = 1;
    r.saved.mNumCapitols = 1;
    r.run(&mut w, |p| p.unit_taken(owner, h(1), false, sim_world));
    assert_eq!((r.saved.mPopulationCount, r.saved.mEndOfGameCount, r.saved.mNumVitalBuildings), (4, 0, 0));
    assert_eq!(r.saved.mNumCapitols, 0);
    assert_eq!(
        w.log,
        [
            "lost 1",           // the game log
            "camouflage false", // the last vital building: camouflage off
            "leave_town 1",     // out of its town
            "leave_herd 1",     // and its herd
            "jit",              // the last capitol: the JIT buttons
            "allow 1053 true",
            "allow 1028 false",
            "wall 1 true", // the walls
        ]
    );
}

#[test]
fn unit_taken_of_a_tree_removes_its_forest_tile_and_an_unbuilt_wall_its_site() {
    let sim_world = &mut crate::World::new();
    let owner = &crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new()));
    let mut w = World {
        state: crate::units::player::PlayState { game_screen: true, ..Default::default() },
        ..Default::default()
    };
    let mut tree = unit(0x60);
    tree.tree = true;
    tree.blocks_tile = true;
    tree.population = 0;
    let mut wall = complex(2, unit(0x61));
    wall.wall = true;
    wall.on_tile = true;
    wall.land_building = true;
    wall.population = 0;
    w.units = vec![tree, wall];
    let mut r = Records::new();
    r.run(&mut w, |p| {
        p.unit_taken(owner, h(1), true, sim_world);
        p.unit_taken(owner, h(2), true, sim_world);
    });
    assert_eq!(w.log, ["wall 1 true", "remove_tree 1", "leave_town 2", "leave_herd 2", "remove_site 2"]);
    // while the world clears, no town and no walls
    w.state.clearing = true;
    w.log.clear();
    r.run(&mut w, |p| p.unit_taken(owner, h(1), true, sim_world));
    assert!(w.log.is_empty());
}

#[test]
fn unit_completed_registers_the_wonder_before_camouflage_and_footprint() {
    let sim_world = &mut crate::World::new();
    let owner = &crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new()));
    let mut w = World {
        state: crate::units::player::PlayState { game_screen: true, ..Default::default() },
        players: 3,
        nodes: vec![(900, NODE_KIND_WONDER, 0)],
        ..Default::default()
    };
    let mut wonder = complex(1, unit(0x70));
    wonder.technology = 900;
    wonder.land_building = true;
    wonder.vital = true;
    w.units = vec![wonder];
    let mut r = Records::new();
    r.run(&mut w, |p| p.unit_completed(owner, h(1), sim_world));
    assert_eq!((r.saved.mEndOfGameCount, r.saved.mNumVitalBuildings), (1, 1));
    assert_eq!(w.log, ["register_wonder 1", "camouflage true", "clear_footprint 1", "join_town 1"]);
}

#[test]
fn population_and_hero_totals_include_only_the_requested_categories() {
    let mut w = World::default();
    let mut garrisoned = complex(2, unit(0x30));
    garrisoned.container = Some(h(99));
    garrisoned.vital = true;
    garrisoned.land_building = true;
    garrisoned.built = true;
    let mut dead = complex(3, unit(0x31));
    dead.hit_points = 0;
    w.units = vec![complex(1, unit(TYPE_TELEPORTER)), garrisoned, dead, unit(0x32)];
    w.order = vec![1, 2, 3, 4];
    let mut r = Records::new();
    let mut totals = Population::default();
    for u in w.units.iter().filter(|u| u.complex.is_some()) {
        totals.count(u, u.container == Some(h(99)));
    }
    totals.save(&mut r.saved);
    assert_eq!((r.saved.mPopulationCount, r.saved.mEndOfGameCount, r.saved.mNumVitalBuildings), (1, 1, 1));
    r.fields.mNumHeroesInProduction = 2;
    w.pending = vec![3, 4];
    let totals = r.run(&mut w, |p| {
        (p.total_population(false, false), p.total_population(true, false), p.total_population(true, true))
    });
    assert_eq!(totals, (1, 8, 9));
    r.fields.mNumHeroes = 2;
    assert_eq!(
        r.run(&mut w, |p| (p.num_heroes(true, false), p.num_heroes(true, true), p.num_heroes(false, false))),
        (2, 4, 0)
    );
}

#[test]
fn wonders_count_per_type_and_grant_their_power_once() {
    let sim_world = &mut crate::World::new();
    let owner = &crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new()));
    let mut w = World { players: 4, me: 1, ..Default::default() };
    let mut sight = complex(1, unit(0x80));
    sight.wonder_bonus = 5;
    let sight2 = complex(2, sight);
    w.units = vec![sight, sight2];
    let mut r = Records::new();
    r.saved.mEnemies[2] = 1;
    r.saved.mEnemies[3] = 0;
    r.run(&mut w, |p| {
        p.add_wonder(owner, h(1), false, sim_world);
        p.add_wonder(owner, h(2), true, sim_world);
    });
    assert_eq!(r.fields.mWonderState.powers, [5]);
    assert_eq!(r.fields.mWonderState.counts.get(&0x80), Some(&2));
    assert_eq!(w.log, ["wonder 1 true", "request 102 true"], "the listing, then the one enemy shares its sight");
    w.log.clear();
    r.run(&mut w, |p| {
        p.remove_wonder(owner, h(1), sim_world);
        p.remove_wonder(owner, h(2), sim_world);
    });
    assert!(r.fields.mWonderState.powers.is_empty());
    assert!(r.fields.mWonderState.counts.is_empty());
    assert_eq!(w.log, ["wonder 1 false", "wonder 2 false", "request 102 false"]);
}

#[test]
fn wonder_powers_set_their_members() {
    let sim_world = &mut crate::World::new();
    let owner = &crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new()));
    let mut w = World { upgrades: vec![5, -1, 6, 7], set: vec![5, 7], ..Default::default() };
    let mut u = complex(1, unit(0x81));
    w.units = vec![u];
    let mut r = Records::new();
    for bonus in 1..=6 {
        u.wonder_bonus = bonus;
        w.units[0] = u;
        r.run(&mut w, |p| p.add_wonder_power(owner, h(1), sim_world));
    }
    assert_eq!(r.fields.mWonderState.powers, [1, 2, 3, 4, 5, 6]);
    assert!(r.fields.mAreaConversion && r.fields.mHealsUnits);
    assert_eq!(r.saved.mHealTimer, EE_UNITS_PLAYER_HEAL_INTERVAL);
    assert_eq!(w.log, ["hp 0 150", "hp 3 150", "share true", "share false", "heal_set Some(0)"]);
    w.log.clear();
    for bonus in [2, 4, 6, 1] {
        u.wonder_bonus = bonus;
        w.units[0] = u;
        r.run(&mut w, |p| p.remove_wonder_power(owner, h(1), sim_world));
    }
    assert_eq!(r.fields.mWonderState.powers, [3, 5]);
    assert!(!r.fields.mAreaConversion && !r.fields.mHealsUnits);
    assert_eq!(w.log, ["hp 0 -150", "hp 3 -150", "share true", "share false", "heal_set None"]);
    // a power not held: nothing to take
    u.wonder_bonus = 1;
    w.units[0] = u;
    r.run(&mut w, |p| p.remove_wonder_power(owner, h(1), sim_world));
    assert_eq!(r.fields.mWonderState.powers, [3, 5]);
    assert_eq!(w.log, ["hp 0 -150", "hp 3 -150", "share true", "share false", "heal_set None"]);
}

fn view(holds: bool, enemies: &[(usize, u32)]) -> Option<ShareView> {
    let mut v = ShareView { holds, enemies: [1; 17] };
    for &(j, s) in enemies {
        v.enemies[j] = s;
    }
    Some(v)
}

#[test]
fn share_balance_follows_who_holds_the_power() {
    // 1 holds it with no enemy holding it; 2 (1's ally) holds none: an ally holds it
    let players = vec![None, view(true, &[(2, 0)]), view(false, &[(1, 0)]), view(false, &[]), None];
    assert_eq!(share_balance(&players, 1), 1);
    assert_eq!(share_balance(&players, 2), 1);
    assert_eq!(share_balance(&players, 3), -1, "only an enemy holds it");
    assert_eq!(share_balance(&players, 4), 0, "no player");
    // an enemy holds it too: none
    let players = vec![None, view(true, &[]), view(true, &[])];
    assert_eq!(share_balance(&players, 1), 0);
    // allies and enemies both: none, in either order
    let players = vec![None, view(false, &[(2, 0)]), view(true, &[]), view(true, &[])];
    assert_eq!(share_balance(&players, 1), 0);
    let players = vec![None, view(false, &[(3, 0)]), view(true, &[]), view(true, &[])];
    assert_eq!(share_balance(&players, 1), 0);
    // stance 2 (neutral) counts neither way
    let players = vec![None, view(false, &[(2, 2)]), view(true, &[])];
    assert_eq!(share_balance(&players, 1), 0);
}

#[test]
fn share_change_truncates_the_products() {
    assert_eq!(share_change(1, false, 0.1, 0.05, 75), 7);
    assert_eq!(share_change(-1, false, 0.1, 0.05, 75), -3);
    assert_eq!(share_change(1, true, 0.1, 0.05, 75), -7);
    assert_eq!(share_change(-1, true, 0.1, 0.05, 75), 3);
    assert_eq!(share_change(0, false, 0.1, 0.05, 75), 0);
}

#[test]
fn the_share_bonus_entry_changes_every_present_player() {
    let mut a = Records::new();
    let mut b = Records::new();
    a.fields.mWonderState.powers.push(4);
    a.saved.mEnemies[2] = 0;
    b.saved.mEnemies[1] = 0;
    a.fields.mShareBonus = 1;
    let mut players = [None, Some((&*a.saved, &mut *a.fields)), Some((&*b.saved, &mut *b.fields))];
    share_bonus_records(&mut players, false, 0.25, 0.5, 100);
    assert_eq!((a.fields.mShareBonus, b.fields.mShareBonus), (26, 25));
    let mut players = [None, Some((&*a.saved, &mut *a.fields)), Some((&*b.saved, &mut *b.fields))];
    share_bonus_records(&mut players, true, 0.25, 0.5, 100);
    assert_eq!((a.fields.mShareBonus, b.fields.mShareBonus), (1, 0));
    assert_eq!(ee_units_wonders_count(&a.fields.mWonderState, 4), 1);
}

#[test]
fn an_improvement_rescales_the_units_of_its_type() {
    let sim_world = &mut crate::World::new();
    let mut w =
        World { upgrade: Some([0, 0, 40, 100]), changed: Some([0, 0, 50, 120]), values: (0, 30), ..Default::default() };
    let mut a = complex(1, unit(0x90));
    a.hit_points = 50;
    a.built = true;
    let mut unbuilt = complex(2, unit(0x90));
    unbuilt.hit_points = 50;
    let other = complex(3, unit(0x91));
    w.units = vec![a, unbuilt, other];
    w.order = vec![1, 2, 3];
    let mut r = Records::new();
    r.run(&mut w, |p| p.apply_improvement(&crate::units::player::UnusedWorld, 0x90, 9, false, sim_world));
    // 50 / 100 * 120 = 60; the unbuilt unit keeps its hit points
    assert_eq!(w.log, ["level 144 9 1", "hit_points 1 60"]);
    // the power (a class that does not fly): 30 / 40 * 50 = 37.5, truncated
    w.log.clear();
    w.upgrade = Some([0, 0, 40, 100]);
    r.run(&mut w, |p| p.apply_improvement(&crate::units::player::UnusedWorld, 0x90, 8, true, sim_world));
    assert_eq!(w.log, ["level 144 8 -1", "power 1 37", "power 2 37"]);
    // A flying class rescales the remaining flight time and leaves power alone.
    w.log.clear();
    w.values = (8, 30);
    w.upgrade = Some([1, 12, 40, 100]);
    w.changed = Some([1, 20, 50, 120]);
    r.run(&mut w, |p| p.apply_improvement(&crate::units::player::UnusedWorld, 0x90, 8, false, sim_world));
    assert_eq!(w.log, ["level 144 8 1", "flight 1 13", "flight 2 13"]);
    // the sight: off before, on after; another improvement only changes the level
    w.log.clear();
    r.run(&mut w, |p| {
        p.apply_improvement(&crate::units::player::UnusedWorld, 0x90, 11, false, sim_world);
        p.apply_improvement(&crate::units::player::UnusedWorld, 0x90, 3, false, sim_world);
    });
    assert_eq!(
        w.log,
        ["sight 1 false", "sight 2 false", "level 144 11 1", "sight 1 true", "sight 2 true", "level 144 3 1"]
    );
    // no upgrade: nothing
    w.log.clear();
    w.upgrade = None;
    r.run(&mut w, |p| p.apply_improvement(&crate::units::player::UnusedWorld, 0x90, 9, false, sim_world));
    assert!(w.log.is_empty());
}

#[test]
fn the_slavery_power_makes_a_citizen_every_interval() {
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, WorldView};
    let mut world = crate::World::new();
    for ty in [TYPE_CAPITOL, TYPE_TOWN_CENTER, TYPE_CITIZEN as u32, TYPE_FEMALE_CITIZEN as u32] {
        let mut class = crate::world::UnitClass::new();
        class.fields.mUnitType = ty;
        world.unit_classes_mut().insert(crate::ids::ClassId::new(ty as u16), class);
    }
    let [center, capitol] = [TYPE_TOWN_CENTER, TYPE_CAPITOL].map(|ty| {
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.unit.mUnitClass = Some(crate::ids::ClassId::new(ty as u16));
        let (id, handle) = world.units_mut().insert_unit(unit, false);
        world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
        (id, handle)
    });
    world.units_mut().get_mut(center.0).unwrap().rts.mNext = Some(capitol.0);
    let mut pl = Box::new(crate::world::Player::new());
    pl.objects.mFirstUnit = crate::units::player_objects::UnitPtrHandle::from_raw(center.1.raw());
    pl.saved.mFreeUnitInterval = 2;
    let player = world.name_player(&mut pl);
    let mut header = FakeWorld::default();
    header.fields.mCurrentPlayer = 1;
    header.rts.mNumPlayers = 2;
    header.rts.mPlayers[1] = world.name_player(&mut pl).raw();
    GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
    world.set_player(crate::ids::PlayerId::new(1).unwrap(), pl);
    assert!(FreeUnitPower::Tick.advance(&mut world, player).is_none());
    assert_eq!(world.player_by_handle(player).unwrap().saved.mFreeUnitCounter, 0);
    crate::units::player_civ::grant_for_test(&mut world, player, POWER_SLAVERY);
    assert!(FreeUnitPower::Tick.advance(&mut world, player).is_none());
    assert_eq!(world.player_by_handle(player).unwrap().saved.mFreeUnitCounter, 1);
    use std::ops::ControlFlow::{Break, Continue};
    let seed = world.gameplay_seed();
    let mut phase = FreeUnitPower::Tick;
    for (producer, draw, made) in [(capitol.1, 0.7, TYPE_CITIZEN), (center.1, 0.2, TYPE_FEMALE_CITIZEN)] {
        let Some(Continue(cursor)) = phase.advance(&mut world, player) else { panic!("missing draw") };
        assert_eq!(cursor.previous, Some(producer));
        assert_eq!(world.gameplay_seed(), seed);
        let Some(Break(FreeUnitAction::Produce(cursor, order))) =
            FreeUnitPower::Drawn(cursor, draw).advance(&mut world, player)
        else {
            panic!("missing order")
        };
        assert_eq!(order.producer, producer.raw_u64());
        assert_eq!(order.product_class, world.unit_classes().handle_at(made as usize));
        phase = if producer == capitol.1 { FreeUnitPower::Search(cursor) } else { FreeUnitPower::Created };
    }
    let Some(Break(FreeUnitAction::Announce(sounds))) = phase.advance(&mut world, player) else {
        panic!("missing sound")
    };
    assert!(std::sync::Arc::ptr_eq(&sounds, &world.shared.sounds));
    let saved = &mut world.player_by_handle_mut(player).unwrap().saved;
    assert_eq!((saved.mFreeUnitCounter, saved.mFreeUnitInterval), (0, 2));
    // A sound callback may edit the interval before the final increment.
    saved.mFreeUnitInterval = 6;
    assert!(FreeUnitPower::Extend.advance(&mut world, player).is_none());
    assert_eq!(world.player_by_handle(player).unwrap().saved.mFreeUnitInterval, 7);
}

#[test]
fn free_unit_search_resumes_on_the_link_after_a_failed_production() {
    use super::super::player::PlayerQuery;
    let mut w = crate::World::new();
    let [first, second, replacement] = [TYPE_TOWN_CENTER, TYPE_CAPITOL, TYPE_CAPITOL].map(|ty| {
        let id = crate::ids::ClassId::new(ty as u16);
        if w.class(id).is_none() {
            let mut class = crate::world::unit_class::UnitClass::new();
            class.fields.mUnitType = ty;
            w.unit_classes_mut().insert(id, class);
        }
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.unit.mUnitClass = Some(id);
        w.units_mut().insert_unit(unit, false)
    });
    w.units_mut().get_mut(first.0).unwrap().rts.mNext = Some(second.0);
    let mut p = Box::new(crate::world::Player::new());
    p.objects.mFirstUnit = crate::units::player_objects::UnitPtrHandle::from_raw(first.1.raw());
    let player = w.register_unplaced_player(p);
    let find = |w: &crate::World, previous, producer| NextProducer { previous, producer }.read(w, Some(player));
    assert_eq!(find(&w, None, TYPE_CAPITOL), Some(second.1));
    assert_eq!(find(&w, Some(second.1), TYPE_CAPITOL), None);
    w.units_mut().get_mut(second.0).unwrap().rts.mNext = Some(replacement.0);
    assert_eq!(find(&w, Some(second.1), TYPE_CAPITOL), Some(replacement.1));
    assert_eq!(find(&w, None, TYPE_TOWN_CENTER), Some(first.1));
}

#[test]
fn staged_player_list_reads_one_link_at_a_time_in_its_own_world() {
    use crate::world::unit::Unit;
    let mut w = crate::World::new();
    let (first, head) = w.units_mut().insert_unit(Box::new(Unit::new(true)), true);
    let (last, tail) = w.units_mut().insert_unit(Box::new(Unit::new(true)), true);
    w.units_mut().get_mut(first).unwrap().rts.mNext = Some(last);
    let mut player = Box::new(crate::world::Player::new());
    player.objects.mFirstUnit = crate::units::player_objects::UnitPtrHandle::from_raw(head.raw());
    let player = w.register_unplaced_player(player);
    use super::super::player::PlayerQuery;
    let snapshot = |w: &crate::World| UnitList { source: Roster::Player(Some(player)), complex: false }.read(w, None);
    assert_eq!(snapshot(&w), [head, tail]);
    assert_eq!(next_unit_in(&w, player, None), Some(head));
    assert_eq!(next_unit_in(&w, player, Some(head)), Some(tail));
    assert_eq!(next_unit_in(&w, player, Some(tail)), None);
    w.units_mut().remove(last);
    assert_eq!(next_unit_in(&w, player, Some(head)), None);
    assert_eq!(next_unit_in(&w, player, Some(tail)), None);
    assert_eq!(snapshot(&w), [head]);
}

#[test]
fn next_bookkeeping_record_rereads_the_list_after_a_callback() {
    use crate::units::player_objects::UnitPtrHandle;
    use crate::world::unit::Unit;
    let mut w = crate::World::new();
    let mut insert = |hp| {
        let mut u = Box::new(Unit::new(true));
        u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        u.unit.mHitPoints = hp;
        w.units_mut().insert_unit(u, true)
    };
    let (first, head) = insert(2);
    let (second, _) = insert(11);
    let (replacement, next) = insert(23);
    w.units_mut().get_mut(first).unwrap().rts.mNext = Some(second);
    let mut player = Box::new(crate::world::Player::new());
    player.objects.mFirstUnit = UnitPtrHandle::from_raw(head.raw());
    let player = w.register_unplaced_player(player);
    let next_unit_info_in = |w: &crate::World, player, previous| unit_record(w, next_unit_in(w, player, previous)?);
    let (taken, unit) = next_unit_info_in(&w, player, None).unwrap();
    assert_eq!((taken, unit.hit_points), (head, 2));
    w.units_mut().get_mut(first).unwrap().rts.mNext = Some(replacement);
    let (taken, unit) = next_unit_info_in(&w, player, Some(head)).unwrap();
    assert_eq!((taken, unit.hit_points), (next, 23));
    assert_eq!(next_unit_info_in(&w, player, Some(next)), None);
    w.units_mut().remove(replacement);
    assert_eq!(next_unit_info_in(&w, player, Some(head)), None);
}

#[test]
fn arena_bucket_stops_at_count_and_stale_next_id() {
    use crate::world::unit::{Unit, Units};
    let mut units = Units::new();
    let (first_id, first) = units.insert_unit(Box::new(Unit::new(true)), false);
    let (second_id, second) = units.insert_unit(Box::new(Unit::new(true)), false);
    let head = units.get_mut(first_id).unwrap();
    head.rts.mNext = Some(second_id);
    head.rts.mUnitID = 7;
    units.get_mut(second_id).unwrap().rts.mUnitID = 135;
    assert_eq!(find_bucket_unit(&units, EeRtsUnitBucket { first: first.raw(), count: 1 }, 135), None);
    assert_eq!(find_bucket_unit(&units, EeRtsUnitBucket { first: first.raw(), count: 2 }, 135), Some(second));
    units.remove(second_id).unwrap();
    let (replacement, _) = units.insert_unit(Box::new(Unit::new(true)), false);
    units.get_mut(replacement).unwrap().rts.mUnitID = 135;
    assert_eq!(find_bucket_unit(&units, EeRtsUnitBucket { first: first.raw(), count: 2 }, 135), None);
}

fn visit_pending(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: u64,
    pass: PendingPass,
    mut visit: impl FnMut(PendingPass, u64),
) {
    let mut cursor = PendingCursor::new(pass, false);
    while let Some((pass, unit)) = owner.update(|world| cursor.next(world, PlayerHandle::from_u64(player).unwrap())) {
        visit(pass, unit.raw_u64());
    }
}

#[test]
fn pending_entries_are_reloaded_after_each_add() {
    use crate::units::player_lists::{EeUnitsPlayerLists, PlayerList};
    let owner: &dyn crate::world::game_hooks::GameWorld =
        &crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new()));
    let mut pl = Box::new(crate::world::Player::new());
    let mut lists = Box::<EeUnitsPlayerLists>::default();
    lists[PlayerList::Pending] = vec![11, 12];
    pl.lists = Some(lists);
    let player = owner.update(|w| w.register_unplaced_player(pl));
    let mut seen = Vec::new();
    visit_pending(owner, player.raw_u64(), PendingPass::Add { release: false }, |_, unit| {
        seen.push(unit);
        if unit == 11 {
            owner.update(|world| {
                crate::units::player::with_player_mut_in(world, player, |p| {
                    p.lists.as_deref_mut().unwrap()[PlayerList::Pending].push(13)
                })
            });
        }
    });
    assert_eq!(seen, [11, 12, 13]);
    owner.update(|w| assert_eq!(pending_unit(w, player, 3), None));
    // an entry without a unit does not end the walk
    owner.update(|w| {
        w.player_by_handle_mut(player).unwrap().lists.as_deref_mut().unwrap()[PlayerList::Pending][1] = 0;
    });
    seen.clear();
    visit_pending(owner, player.raw_u64(), PendingPass::Add { release: false }, |_, unit| seen.push(unit));
    assert_eq!(seen, [11, 13]);
    owner.update(|w| {
        assert_eq!(UnitQuery::Pending { player: Some(player), index: 2 }.resolve(w), UnitHandle::from_u64(13));
        assert_eq!(UnitQuery::Pending { player: Some(player), index: 3 }.resolve(w), None);
    });
    owner.update(|w| drop(w.take_player_by_addr(player.raw())));
}

#[test]
fn pending_groups_and_units_transition_together_but_callbacks_may_append() {
    use crate::units::player_lists::PlayerList;
    let owner: &dyn crate::world::game_hooks::GameWorld =
        &crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new()));
    use PendingPass::{Add, Release};
    let mut pl = Box::new(crate::world::Player::new());
    let groups = pl.group_lists.get_or_insert_with(Default::default);
    groups.pending.push(crate::ids::GroupId::from_parts(20, 1));
    pl.lists = Some(Box::default());
    pl.lists.as_deref_mut().unwrap()[PlayerList::Pending].push(1);
    let player = owner.update(|w| w.register_unplaced_player(pl));
    let mut seen = Vec::new();
    let add = Add { release: true };
    visit_pending(owner, player.raw_u64(), add, |pass, u| {
        seen.push((pass, u));
        owner.update(|world| {
            crate::units::player::with_player_mut_in(world, player, |p| {
                let groups = p.group_lists.as_ref().unwrap();
                assert_eq!(groups.running, [crate::ids::GroupId::from_parts(20, 1)]);
                assert_eq!(groups.pending.is_empty(), pass == Release);
                if pass == Release && u == 1 {
                    p.lists.as_deref_mut().unwrap()[PlayerList::Pending].push(2);
                }
            })
        });
    });
    assert_eq!(seen, [(add, 1), (Release, 1), (Release, 2)]);
    owner.update(|w| assert_eq!(pending_unit(w, player, 0), None));
    owner.update(|world| {
        crate::units::player::with_player_mut_in(world, player, |p| {
            p.group_lists.as_mut().unwrap().pending.push(crate::ids::GroupId::from_parts(21, 1))
        })
    });
    visit_pending(owner, player.raw_u64(), add, |_, _| panic!("no units queued"));
    owner.update(|w| {
        let p = w.take_player_by_addr(player.raw()).unwrap();
        let groups = p.group_lists.as_ref().unwrap();
        assert_eq!(groups.running, [crate::ids::GroupId::from_parts(20, 1), crate::ids::GroupId::from_parts(21, 1)]);
        assert!(groups.pending.is_empty());
    });
}

#[test]
fn kills_are_queued_once_unless_forced() {
    use crate::units::player_lists::{EeUnitsPlayerLists, PlayerList};
    let mut w = crate::World::new();
    let mut pl = Box::new(crate::world::Player::new());
    pl.lists = Some(Box::<EeUnitsPlayerLists>::default());
    let player = w.register_unplaced_player(pl);
    let (_, u) = w.units_mut().insert_unit(Box::new(crate::world::unit::Unit::new(true)), false);
    let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(w));
    for force in [false, false, true] {
        assert_eq!(
            (&owner as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| RosterEdit::Kill(force).run(&owner, player, u, sim_world)),
            None
        );
    }
    let w = owner.0.lock().unwrap();
    assert!(w.units().get_by_handle(u).unwrap().rts.mIsQueuedForDelete);
    assert_eq!(
        w.player_by_handle(player).unwrap().lists.as_deref().unwrap()[PlayerList::Killed],
        [u.raw_u64(), u.raw_u64()]
    );
}

#[test]
fn rts_checksum_writes_the_name_then_both_fixed_tags() {
    let mut p = crate::world::Player::new();
    p.rts.mPlayerID = 2;
    p.rts.mUnitCount = 2;
    p.rts.mNextUniqueID = 0x81;
    let mut out = ee_base::error::checksum::ErrorChecksum::new(true);
    checksum(&p, &mut out);
    assert_eq!(out.entries.len(), 3);
    assert!(out.entries[0].description.starts_with(b"UWideString ("));
    assert_eq!(out.entries[1].description, b"RTSPlayer-HashChecksum");
    assert_eq!(out.entries[1].checksum, 0);
    assert_eq!(out.entries[2].description, b"RTSPlayer");
    assert_eq!(out.entries[2].checksum, 151);
}

#[test]
fn player_unit_uses_the_staged_owners_bucket_and_never_crosses_its_boundary() {
    use crate::world::unit::Unit;
    let mut w = crate::World::new();
    let [first, second, last] = [0x0200_007f, 0x0200_00ff, 0x0200_0080].map(|id| {
        let mut unit = Box::new(Unit::new(true));
        unit.rts.mUnitID = id;
        w.units_mut().insert_unit(unit, false)
    });
    w.units_mut().get_mut(first.0).unwrap().rts.mNext = Some(second.0);
    w.units_mut().get_mut(second.0).unwrap().rts.mNext = Some(last.0);
    w.units_mut().get_mut(last.0).unwrap().rts.mPrevious = Some(second.0);
    let mut p = Box::new(crate::world::Player::new());
    p.buckets[0x7f] = EeRtsUnitBucket { first: first.1.raw(), count: 2 };
    p.buckets[0] = EeRtsUnitBucket { first: last.1.raw(), count: 1 };
    let player = w.register_unplaced_player(p);
    let lookup = |id| UnitQuery::ById { player: Some(player), id }.resolve(&w);
    assert_eq!(lookup(0x0200_00ff), Some(second.1));
    assert_eq!(lookup(0x0200_0080), Some(last.1));
    assert_eq!(lookup(0x0200_0001), None);
    assert_eq!(player_unit_in(&w, player, 0x0200_00ff).unwrap().key(), Some(second.1));
    assert!(player_unit_in(&w, player, 0x0200_0001).is_none());
    assert_eq!(UnitQuery::Previous(last.1).resolve(&w), Some(second.1));
}

#[test]
fn pending_tile_uses_the_supplied_map_and_preserves_off_map_coordinates() {
    use crate::units::player_lists::{EeUnitsPlayerLists, PlayerList};
    use crate::world::{Map, Unit};
    let mut w = crate::World::new();
    let mut map = Box::new(Map::new(1.0));
    map.rts.mSize = 8;
    map.reserve_tiles(1);
    map.reset_grid(64);
    let (slot, _) = map.take_next_tile(0.0).unwrap();
    map.set_grid_slot(4, 5, Some(slot));
    let staged = w.install_map(map);
    let active = w.install_map(Box::new(Map::new(1.0)));
    let (id, unit) = w.units_mut().insert_unit(Box::new(Unit::new(false)), false);
    let mut pl = Box::new(crate::world::Player::new());
    let mut lists = Box::<EeUnitsPlayerLists>::default();
    lists[PlayerList::Pending].push(unit.raw_u64());
    pl.lists = Some(lists);
    let player = w.register_unplaced_player(pl);
    let mut check = |map, x, y| {
        let f = &mut w.units_mut().get_mut(id).unwrap().rts;
        f.mTileX = x;
        f.mTileY = y;
        let mut pending = PendingPlacements::new(player);
        assert_eq!(pending.next_in(&mut w, map), Some(PendingPlacement { unit, linked: false }));
        assert_eq!(pending.next_in(&mut w, map), None);
        let f = &w.units().get(id).unwrap().rts;
        (f.mTileX, f.mTileY, f.mTile)
    };
    assert_eq!(check(staged, 4, 5), (4, 5, Some(crate::ids::TilePos::new(4, 5))));
    assert_eq!(check(staged, -10000, 5), (-10000, 5, None));
    assert_eq!(check(staged, 4, -10000), (4, -10000, None));
    assert_eq!(check(staged, -3, 5), (-10000, -10000, None));
    assert_eq!(check(staged, 4, 4), (-10000, -10000, None));
    assert_eq!(check(active, 4, 5), (-10000, -10000, None));
    w.remove_map(staged);
    w.units_mut().get_mut(id).unwrap().rts.mTileX = 4;
    w.units_mut().get_mut(id).unwrap().rts.mTileY = 5;
    let mut pending = PendingPlacements::new(player);
    assert_eq!(pending.next_in(&mut w, staged).unwrap().unit, unit);
    assert!(pending.next_in(&mut w, staged).is_none());
    w.player_by_handle_mut(player).unwrap().lists.as_deref_mut().unwrap()[PlayerList::Pending].push(unit.raw_u64());
    w.units_mut().get_mut(id).unwrap().rts.mTileNode = crate::ids::TileNodeHandle::from_u64(5);
    assert_eq!(pending.next_in(&mut w, staged), Some(PendingPlacement { unit, linked: true }));
    assert_eq!(w.units().get(id).unwrap().rts.mTileX, -10000);
}

#[test]
fn pending_queue_pauses_before_effects_and_resumes_with_units_added_by_the_callback() {
    use crate::units::player_lists::{EeUnitsPlayerLists, PlayerList};
    use crate::world::Unit;
    let mut w = crate::World::new();
    let (_, a) = w.units_mut().insert_unit(Box::new(Unit::new(false)), false);
    let (id, b) = w.units_mut().insert_unit(Box::new(Unit::new(false)), false);
    w.units_mut().get_mut(id).unwrap().rts.mTileNode = crate::ids::TileNodeHandle::from_u64(5);
    let mut owner = Box::new(crate::world::Player::new());
    let mut lists = Box::<EeUnitsPlayerLists>::default();
    lists[PlayerList::Pending].extend([a.raw_u64(), b.raw_u64()]);
    owner.lists = Some(lists);
    let player = w.register_unplaced_player(owner);
    let tree = w.tech_mut().new_tree();
    let bound = crate::tech::nodes::BoundTree::resolve(&w, tree).unwrap();
    let mut startup = PlayerStartup::new(player, bound, Some((3, 9)));
    assert_eq!(startup.resume_in(&mut w, 0, true), Some(b));
    assert_eq!(w.tech().tree_fields(tree).mCurrentEpoch, 3);
    w.tech_mut().tree_fields_mut(tree).mCurrentEpoch = 4;
    assert_eq!(w.active_lists.placements, [(a.raw_u64(), 0)]);
    let (_, c) = w.units_mut().insert_unit(Box::new(Unit::new(false)), false);
    w.player_by_handle_mut(player).unwrap().lists.as_deref_mut().unwrap()[PlayerList::Pending].push(c.raw_u64());
    assert_eq!(startup.resume_in(&mut w, 0, true), None);
    assert_eq!(w.tech().tree_fields(tree).mCurrentEpoch, 4);
    assert_eq!(w.active_lists.placements, [(a.raw_u64(), 0), (b.raw_u64(), 0), (c.raw_u64(), 0)]);
    EditorPending { player, index: 3 }.queue_in(&mut w);
    assert_eq!(w.active_lists.placements.len(), 3);
    let mut loaded = PendingPlacements::new(player);
    assert_eq!(loaded.queue_in(&mut w, 0, false), None);
    assert_eq!(&w.active_lists.placements[3..], &[(a.raw_u64(), 0), (b.raw_u64(), 0), (c.raw_u64(), 0)]);
    w.player_by_handle_mut(player).unwrap().lists.as_deref_mut().unwrap()[PlayerList::Pending][1] = c.raw_u64();
    EditorPending { player, index: 1 }.queue_in(&mut w);
    assert_eq!(&w.active_lists.placements[6..], &[(c.raw_u64(), 0)]);
}

#[test]
fn population_reads_the_supplied_player_and_skips_noncomplex_units() {
    use super::super::player::PlayerQuery;
    use crate::units::player_objects::UnitPtrHandle;
    let mut w = crate::World::new();
    let class = crate::ids::ClassId::new(5);
    let mut cls = crate::world::unit_class::UnitClass::new();
    cls.fields.mWeight = 7;
    w.unit_classes_mut().insert(class, cls);
    let (first, head) = w.units_mut().insert_unit(Box::new(crate::world::Unit::new(false)), false);
    let (second, tail) = w.units_mut().insert_unit(Box::new(crate::world::Unit::new(true)), false);
    w.units_mut().get_mut(first).unwrap().rts.mNext = Some(second);
    w.units_mut().get_mut(first).unwrap().rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_UNIT;
    let u = w.units_mut().get_mut(second).unwrap();
    u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    u.unit.mComplexUnit = Some(second);
    u.unit.mUnitClass = Some(class);
    u.unit.mHitPoints = 1;
    let mut p = Box::new(crate::world::Player::new());
    p.objects.mFirstUnit = UnitPtrHandle::from_raw(head.raw());
    p.objects.mLastUnit = UnitPtrHandle::from_raw(tail.raw());
    let player = w.register_unplaced_player(p);
    let mut observer = Box::new(crate::world::Player::new());
    observer.rts.mObserverMode = true;
    let observer = w.register_unplaced_player(observer);
    let mut limit = -1;
    let roster = [player, observer];
    update_population_limit(&mut w, &[observer], 800, &mut limit, true);
    assert_eq!(limit, 0);
    update_population_limit(&mut w, &roster, 800, &mut limit, false);
    assert_eq!(limit, 800);
    w.player_by_handle_mut(observer).unwrap().saved.mGameResult = 1;
    update_population_limit(&mut w, &roster, 801, &mut limit, false);
    assert_eq!(limit, 400);
    assert_eq!(Population::scan(&w, player).units, 7);
    let mut gaia = Box::new(crate::world::Player::new());
    gaia.saved.mPopulationCount = 15;
    let gaia = w.register_unplaced_player(gaia);
    w.player_by_handle_mut(observer).unwrap().saved.mPopulationCount = 22;
    update_population_limit(&mut w, &roster, 800, &mut limit, false);
    assert_eq!(w.player_by_handle(observer).unwrap().saved.mPopulationCount, 22);
    update_population_limit(&mut w, &roster, 800, &mut limit, true);
    assert_eq!(w.player_by_handle(gaia).unwrap().saved.mPopulationCount, 15);
    assert_eq!(w.player_by_handle(player).unwrap().saved.mPopulationCount, 7);
    assert_eq!(w.player_by_handle(observer).unwrap().saved.mPopulationCount, 0);

    assert_eq!(Removal::Population { swapped: false }.advance(&mut w, player, tail), Some(RosterCall::Town(tail)));
    assert_eq!(w.player_by_handle(player).unwrap().saved.mPopulationCount, 0);
    RecountRoster(&[player]).apply_in(&mut w);

    let fortress = crate::ids::ClassId::new(8);
    let mut cls = crate::world::unit_class::UnitClass::new();
    cls.fields.mCategory = CATEGORY_FORTRESS as _;
    w.unit_classes_mut().insert(fortress, cls);
    w.units_mut().get_mut(first).unwrap().unit.mUnitClass = Some(fortress);
    w.units_mut().get_mut(second).unwrap().complex.mContainer = Some(first);
    assert_eq!(Population::scan(&w, player).units, 0);
    RecountRoster(&[player]).apply_in(&mut w);
    assert_eq!(w.player_by_handle(player).unwrap().saved.mPopulationCount, 0);
    let mut lists = Box::<super::super::player_lists::EeUnitsPlayerLists>::default();
    lists[super::super::player_lists::PlayerList::Pending].push(tail.raw_u64());
    w.player_by_handle_mut(player).unwrap().lists = Some(lists);
    use super::super::player_views::TotalPopulation;
    let total = |w: &crate::World, pending, garrisoned| TotalPopulation { pending, garrisoned }.read(w, Some(player));
    assert_eq!(total(&w, true, true), 7, "pending uses an installed slot only");
    w.install_player_from_handle(crate::ids::PlayerId::new(2).unwrap(), player);
    assert_eq!(total(&w, true, true), 14);
    assert_eq!(total(&w, true, false), 7);
    w.units_mut().get_mut(second).unwrap().complex.mContainer = None;
    w.units_mut().get_mut(second).unwrap().unit.mHitPoints = 0;
    assert_eq!(Population::scan(&w, player).units, 0);
}

#[test]
fn camera_projects_both_coordinates_and_resolves_tile_on_the_supplied_map() {
    use ee_base::math::types::Ge3DPoint;
    let mut w = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.rts.mSize = 8;
    map.reserve_tiles(1);
    map.reset_grid(64);
    let (slot, _) = map.take_next_tile(0.0).unwrap();
    map.set_grid_slot(4, 5, Some(slot));
    let map = w.install_map(map);
    let (id, unit) = w.units_mut().insert_unit(Box::new(crate::world::Unit::new(false)), false);
    CameraPlacement { unit, map, point: Ge3DPoint { x: 4.5, y: 5.5, z: 0.0 } }.place(&mut w);
    let f = &w.units().get(id).unwrap().rts;
    assert_eq!((f.mTileX, f.mTileY, f.mTile), (4, 5, Some(crate::ids::TilePos::new(4, 5))));
    CameraPlacement { unit, map, point: Ge3DPoint { x: -2.5, y: 8.5, z: 0.0 } }.place(&mut w);
    let f = &w.units().get(id).unwrap().rts;
    assert_eq!((f.mTileX, f.mTileY, f.mTile), (-10000, -10000, None));
}

#[test]
fn hero_recount_uses_the_owners_tree_and_ignores_dead_producers() {
    use crate::units::player_objects::UnitPtrHandle;
    let mut w = crate::World::new();
    let mut class = crate::world::unit_class::UnitClass::new();
    class.fields.mAIKind = AI_KIND_HERO;
    class.fields.mUnitType = TYPE_TELEPORTER;
    let id = crate::ids::ClassId::new(5);
    w.unit_classes_mut().insert(id, class);
    let store = w.tech_mut();
    let tree = store.new_tree();
    let epoch = store.new_node(true);
    let data = store.new_data();
    let fields = &mut store.data_mut(data).unwrap().fields;
    fields.mID = 0;
    fields.mUnitClass = 5;
    store.fields_mut(epoch).mData = Some(data);
    store.tree_fields_mut(tree).epochs_mut().push(epoch);
    let (unit, handle) = w.units_mut().insert_unit(Box::new(crate::world::Unit::new(true)), false);
    let u = w.units_mut().get_mut(unit).unwrap();
    u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    u.unit.mComplexUnit = Some(unit);
    u.unit.mUnitClass = Some(id);
    u.unit.mHitPoints = 1;
    u.complex.mCurrentResearch = 0;
    u.complex.mBuildQueue.push(Default::default());
    let mut p = Box::new(crate::world::Player::new());
    p.objects.mFirstUnit = UnitPtrHandle::from_raw(handle.raw());
    p.objects.mTechnologies = Some(tree);
    let player = w.register_unplaced_player(p);
    let recount = |w: &mut crate::World| {
        RecountHeroes(player).apply_in(w);
        let fields = &w.player_by_handle(player).unwrap().fields;
        (fields.mNumHeroes, fields.mNumHeroesInProduction, fields.mNumTeleporters)
    };
    assert_eq!(recount(&mut w), (1, 2, 1));
    w.player_by_handle_mut(player).unwrap().objects.mTechnologies = None;
    assert_eq!(recount(&mut w), (1, 0, 1));
    w.units_mut().get_mut(unit).unwrap().unit.mHitPoints = 0;
    assert_eq!(recount(&mut w), (0, 0, 0));
}

#[test]
fn deferred_owner_follows_staged_installed_and_removed_players() {
    use crate::units::player_lists::{EeUnitsPlayerLists, PlayerList};
    let mut world = crate::World::new();
    let slot = crate::ids::PlayerId::new(2).unwrap();
    let mut u = Box::new(crate::world::Unit::new(true));
    u.rts.mPlayer = Some(slot);
    let (_, handle) = world.units_mut().insert_unit(u, false);
    let source = || Roster::OwnerOf(Some(handle));
    let query = super::super::unit_queries::UnitQueries { unit: handle, class: None };

    assert_eq!(source().resolve(&world), 0);
    assert_eq!(queue_kill_in(&mut world, source(), handle, false), None);
    assert!(!world.units().get_by_handle(handle).unwrap().rts.mIsQueuedForDelete);
    let mut player = Box::new(crate::world::Player::new());
    player.rts.mPlayerID = 7;
    player.lists = Some(Box::<EeUnitsPlayerLists>::default());
    let staged = world.register_unplaced_player(player);
    world.stage_player(slot, staged.raw());
    assert_eq!(source().resolve_key(&world), Some(staged));
    assert_eq!(query.resolve(&world).owner().unwrap().raw_id(), 7);
    assert_eq!(queue_kill_in(&mut world, source(), handle, false), Some(()));
    world.install_player_from_handle(slot, staged);
    assert_eq!(source().resolve_key(&world), Some(staged));
    assert_eq!(queue_kill_in(&mut world, source(), handle, false), Some(()));
    assert_eq!(world.player(slot).unwrap().lists.as_deref().unwrap()[PlayerList::Killed], [handle.raw_u64()]);
    world.take_player(slot);
    assert_eq!(source().resolve(&world), 0);
    assert!(query.resolve(&world).owner().is_none());
    assert_eq!(queue_kill_in(&mut world, source(), handle, true), None);
}

#[test]
fn swaps_debit_population_without_logging_a_loss() {
    use crate::ids::ClassId;
    use crate::world::{Unit, UnitClass};
    let mut w = crate::World::new();
    let mut owner = Box::new(crate::world::Player::new());
    owner.rts.mPlayerID = 1;
    owner.saved.mPopulationCount = 6;
    let player = w.register_unplaced_player(owner);
    let mut class = UnitClass::new();
    class.fields.mCategory = 6;
    class.fields.mWeight = 3;
    w.unit_classes_mut().insert(ClassId::new(0), class);
    let mut victim = Box::new(Unit::new(true));
    victim.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    victim.unit.mUnitClass = Some(ClassId::new(0));
    let (id, unit) = w.units_mut().insert_unit(victim, false);
    w.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
    w.shared.log.start();
    for (swapped, population, lost) in [(true, 3, 0), (false, 0, 1)] {
        assert_eq!(Removal::Population { swapped }.advance(&mut w, player, unit), Some(RosterCall::Town(unit)));
        assert_eq!(w.player_by_handle(player).unwrap().saved.mPopulationCount, population);
        assert_eq!(w.shared.log.take(1).lost, [lost, 0, 0]);
    }
}

#[test]
fn capacity_changes_touch_only_matching_complex_units_in_the_supplied_roster() {
    use crate::units::player_objects::UnitPtrHandle;
    let mut world = crate::World::new();
    let class = crate::ids::ClassId::new(7);
    let mut record = crate::world::UnitClass::new();
    record.fields.mUnitType = 7;
    world.unit_classes_mut().insert(class, record);
    let [a, b, c] = [true, false, true].map(|matches| {
        let (id, handle) = world.units_mut().insert_unit(Box::new(crate::world::Unit::new(true)), false);
        let u = world.units_mut().get_mut(id).unwrap();
        u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        u.unit.mComplexUnit = Some(id);
        u.unit.mUnitClass = matches.then_some(class);
        u.complex.mFlightTime = 8;
        u.complex.mPower = 30;
        (id, handle)
    });
    world.units_mut().get_mut(a.0).unwrap().rts.mNext = Some(b.0);
    let mut player = Box::new(crate::world::Player::new());
    player.objects.mFirstUnit = UnitPtrHandle::from_raw(a.1.raw());
    player.objects.mLastUnit = UnitPtrHandle::from_raw(b.1.raw());
    let handle = world.register_unplaced_player(player);
    Capacity::Flight(20).rescale(&mut world, handle, ImprovedUnits(7), 12);
    Capacity::Power(50).rescale(&mut world, handle, ImprovedUnits(7), 40);
    Capacity::Power(0).rescale(&mut world, handle, ImprovedUnits(7), 0);
    assert_eq!(
        [a, b, c].map(|(id, _)| {
            let record = &world.units().get(id).unwrap().complex;
            (record.mFlightTime, record.mPower)
        }),
        [(13, 37), (8, 30), (8, 30)]
    );
}

#[test]
fn live_capitol_permissions_change_only_for_the_first_and_last_unit() {
    let mut world = crate::World::new();
    let store = world.tech_mut();
    let global = store.global_tree();
    store.grow_epochs(global, 1);
    let tree = store.create_player_tree();
    store.grow_epochs(tree, 1);
    let epoch = store.tree_fields(tree).epochs()[0];
    let citizen = crate::tech_tree_ids::EETechTreeTechID::kTechCitizen as i64;
    let [_, capitol, settlement, center] = [citizen, TECH_CAPITOL, TECH_SETTLEMENT, TECH_TOWN_CENTER].map(|id| {
        let node = store.new_node(id == TECH_SETTLEMENT);
        let data = store.new_data();
        let record = store.data_mut(data).unwrap();
        record.fields.mID = id as i32;
        if id == citizen {
            record.classes.classes.push(TYPE_CAPITOL);
        }
        store.fields_mut(node).mData = Some(data);
        store.index_database_node(epoch, 0, node);
        node
    });
    let mut pl = Box::new(crate::world::Player::new());
    pl.objects.mTechnologies = Some(tree);
    let player = world.register_unplaced_player(pl);
    let class = crate::ids::ClassId::new(1);
    let mut definition = crate::world::unit_class::UnitClass::new();
    definition.fields.mUnitType = TYPE_CAPITOL;
    world.unit_classes_mut().insert(class, definition);
    let (id, unit) = world.units_mut().insert_unit(Box::new(crate::world::Unit::new(false)), false);
    world.units_mut().get_mut(id).unwrap().rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_UNIT;
    world.units_mut().get_mut(id).unwrap().unit.mUnitClass = Some(class);
    let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
    let flags = || {
        let w = owner.0.lock().unwrap();
        [capitol, settlement, center].map(|node| w.tech().fields(node).mIsAllowed)
    };
    assert_eq!(
        (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| RosterEdit::Account(CapitolChange::Placed).run(&owner, player, unit, sim_world)),
        None
    );
    assert_eq!(flags(), [false, true, false]);
    owner.0.lock().unwrap().tech_mut().fields_mut(settlement).mIsAllowed = false;
    assert_eq!(
        (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| RosterEdit::Account(CapitolChange::Placed).run(&owner, player, unit, sim_world)),
        None
    );
    assert_eq!(
        (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| RosterEdit::Remove(Removal::Counts).run(&owner, player, unit, sim_world)),
        None
    );
    assert_eq!(owner.0.lock().unwrap().player_by_handle(player).unwrap().saved.mNumCapitols, 1);
    assert_eq!(flags(), [false, false, false]);
    assert_eq!(
        (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| RosterEdit::Account(CapitolChange::Taken).run(&owner, player, unit, sim_world)),
        None
    );
    assert_eq!(flags(), [true, false, false]);
}

#[test]
fn tree_removal_needs_an_active_match_and_its_forest_grid() {
    let mut world = crate::World::new();
    let player = world.register_unplaced_player(Box::new(crate::world::Player::new()));
    let mut map = Box::new(crate::world::Map::new(1.));
    map.rts.mSize = 2;
    world.install_map(map);
    let kind = crate::ids::ClassId::new(0);
    let mut class = crate::world::UnitClass::new();
    class.fields.mIsTree = true;
    world.unit_classes_mut().insert(kind, class);
    let mut tree = Box::new(crate::world::Unit::new(false));
    tree.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_UNIT;
    tree.unit.mUnitClass = Some(kind);
    let (_, handle) = world.units_mut().insert_unit(tree, false);
    world.set_standalone_rate(2, 1.);
    assert_eq!(Removal::Forest.advance(&mut world, player, handle), None);
    let mut grid = crate::astar::cm::EeAStarCmRecord::new();
    grid.width = 2;
    grid.height = 2;
    crate::astar::pm::install_standalone(&mut world, grid);
    assert_eq!(Removal::Forest.advance(&mut world, player, handle), Some(RosterCall::Forest));
    world.class_mut(kind).unwrap().fields.mIsTree = false;
    assert_eq!(Removal::Forest.advance(&mut world, player, handle), None);
}

#[test]
fn removal_rechecks_the_live_complex_and_class_after_membership_callbacks() {
    use crate::ids::ClassId;
    use crate::world::{Unit, UnitClass};
    let mut world = crate::World::new();
    let mut owner = Box::new(crate::world::Player::new());
    owner.saved.mPopulationCount = 9;
    owner.fields.mNumHeroes = 1;
    owner.fields.mNumTeleporters = 1;
    let player = world.register_unplaced_player(owner);
    let mut class = UnitClass::new();
    class.fields.mCategory = 6;
    class.fields.mWeight = 3;
    let kind = ClassId::new(0);
    world.unit_classes_mut().insert(kind, class);
    let [(id, unit), (replacement, other)] = [(); 2].map(|_| {
        let mut u = Box::new(Unit::new(true));
        u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        u.unit.mUnitClass = Some(kind);
        let (id, handle) = world.units_mut().insert_unit(u, false);
        world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
        (id, handle)
    });
    assert_eq!(Removal::Population { swapped: true }.advance(&mut world, player, unit), Some(RosterCall::Town(unit)));
    world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(replacement);
    assert_eq!(Removal::Herd.advance(&mut world, player, unit), Some(RosterCall::Herd(other)));
    let class = &mut world.class_mut(kind).unwrap().fields;
    class.mAIKind = AI_KIND_HERO;
    class.mUnitType = TYPE_TELEPORTER;
    assert_eq!(Removal::Counts.advance(&mut world, player, unit), Some(RosterCall::Account { site: None }));
    let pl = world.player_by_handle(player).unwrap();
    assert_eq!(pl.saved.mPopulationCount, 6);
    assert_eq!((pl.fields.mNumHeroes, pl.fields.mNumTeleporters), (0, 0));
}

#[test]
fn newborn_placement_requires_an_active_map_and_an_installed_roster() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let player = world.register_unplaced_player(Box::new(crate::world::Player::new()));
    let (id, unit) = world.units_mut().insert_unit(Box::new(crate::world::Unit::new(true)), true);
    let u = world.units_mut().get_mut(id).unwrap();
    u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    u.unit.mComplexUnit = Some(id);
    let placement = |w: &mut crate::World| note_placement(UnitStep::for_tick(w, unit), Some(player));
    world.install_map(Box::new(crate::world::Map::new(1.)));
    world.set_standalone_rate(2, 1.);
    assert_eq!(placement(&mut world), None);
    world.player_by_handle_mut(player).unwrap().lists = Some(Box::default());
    world.native_restore = true;
    assert_eq!(placement(&mut world), None);
    world.native_restore = false;
    assert_eq!(placement(&mut world), Some((Some(unit), false)));
}

#[test]
fn foundation_defers_town_admission_until_completion_on_the_current_roster() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    world.install_map(Box::new(crate::world::Map::new(1.)));
    world.set_standalone_rate(16, 1.);
    let player = world.register_unplaced_player(Box::new(crate::world::Player::new()));
    world.player_by_handle_mut(player).unwrap().lists = Some(Box::default());
    let (id, unit) = world.units_mut().insert_unit(Box::new(crate::world::Unit::new(true)), true);
    let u = world.units_mut().get_mut(id).unwrap();
    u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    u.unit.mComplexUnit = Some(id);
    u.complex.mIsFoundation = true;
    assert_eq!(note_placement(UnitStep::for_tick(&mut world, unit), Some(player)), Some((Some(unit), true)));

    world.units_mut().get_mut(id).unwrap().complex.mIsFoundation = false;
    assert_eq!(placement_work(&world, Some(player)), PlacementWork::Roster);
    world.native_restore = true;
    assert_eq!(placement_work(&world, Some(player)), PlacementWork::Skip);
    world.native_restore = false;
    world.player_by_handle_mut(player).unwrap().lists = None;
    assert_eq!(placement_work(&world, Some(player)), PlacementWork::Skip);
}

#[test]
fn placement_counts_on_screen_once_and_wall_rechecks_the_foundation_after_callbacks() {
    use crate::units::step::UnitStep;
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, WorldView};
    let mut world = crate::World::new();
    let player = world.register_unplaced_player(Box::new(crate::world::Player::new()));
    let mut class = crate::world::UnitClass::new();
    class.fields.mAIKind = AI_KIND_HERO;
    class.fields.mUnitType = TYPE_TELEPORTER;
    class.fields.mCategory = CATEGORY_GATE as _;
    let id = crate::ids::ClassId::new(3);
    world.unit_classes_mut().insert(id, class);
    let (key, handle) = world.units_mut().insert_unit(Box::new(crate::world::Unit::new(true)), true);
    let row = world.units_mut().get_mut(key).unwrap();
    row.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    row.unit.mComplexUnit = Some(key);
    row.unit.mUnitClass = Some(id);
    row.complex.mIsFoundation = true;
    assert_eq!(note_placement(UnitStep::for_tick(&mut world, handle), Some(player)), None);
    let mut header = FakeWorld::default();
    header.fields.mGameScreenActive = true;
    GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
    assert_eq!(note_placement(UnitStep::for_tick(&mut world, handle), Some(player)), Some((Some(handle), true)));
    let f = &world.player_by_handle(player).unwrap().fields;
    assert_eq!((f.mNumHeroes, f.mNumTeleporters), (1, 1));
    assert_eq!(WallUpdate::Placed.timing(&world, handle), None);
    world.units_mut().get_mut(key).unwrap().complex.mIsFoundation = false;
    assert_eq!(WallUpdate::Placed.timing(&world, handle), Some(false));
    assert_eq!(WallUpdate::Completed.timing(&world, handle), Some(true));
    assert_eq!(WallUpdate::Explicit(false).timing(&world, handle), Some(false));
}

#[test]
fn completion_only_requests_camouflage_for_the_first_vital_building() {
    use crate::units::step::UnitStep;
    use crate::world::{Unit, UnitClass};
    use std::ops::ControlFlow::Break;
    let mut world = crate::World::new();
    let player = world.register_unplaced_player(Box::new(crate::world::Player::new()));
    let class = crate::ids::ClassId::new(1);
    let mut definition = UnitClass::new();
    definition.fields.mUnitType = TYPE_CAPITOL;
    definition.fields.mCategory = 2;
    definition.fields.mIsVital = true;
    world.unit_classes_mut().insert(class, definition);
    for first in [true, false] {
        let mut unit = Box::new(Unit::new(true));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.unit.mUnitClass = Some(class);
        let (_, handle) = world.units_mut().insert_unit(unit, true);
        let result = register_completion(&mut UnitStep::for_tick(&mut world, handle), Some(player), None);
        assert!(matches!(result, Break((TYPE_CAPITOL, camouflage)) if camouflage == first));
    }
    assert_eq!(world.player_by_handle(player).unwrap().saved.mNumVitalBuildings, 2);
}

#[test]
fn stranded_cleanup_queues_before_release_and_resumes_at_the_previous_live_slot() {
    use crate::units::player_lists::PlayerList;
    let mut world = crate::World::new();
    let mut pl = Box::new(crate::world::Player::new());
    pl.lists = Some(Box::default());
    let player = world.register_unplaced_player(pl);
    let mut insert = || world.units_mut().insert_unit(Box::new(crate::world::Unit::new(false)), false);
    let (_, first) = insert();
    let (_, last) = insert();
    let (key, other) = insert();
    world.units_mut().add_holder(key);
    let list = &mut world.player_by_handle_mut(player).unwrap().lists.as_deref_mut().unwrap()[PlayerList::Stranded];
    list.extend([first.raw_u64(), 0, last.raw_u64()]);
    let mut cleanup = StrandedCleanup::new(player);
    assert!(matches!(cleanup.advance(&mut world), Some(StrandedAction::Kill(target)) if target.handle == last));
    assert!(!world.units().get_by_handle(last).unwrap().rts.mIsQueuedForDelete);
    let Some(StrandedAction::Release(release)) = cleanup.advance(&mut world) else { panic!("last reference") };
    assert_eq!(release.unit, Some(last));
    assert!(world.units().get_by_handle(last).unwrap().rts.mIsQueuedForDelete);
    let lists = world.player_by_handle_mut(player).unwrap().lists.as_deref_mut().unwrap();
    assert_eq!(lists[PlayerList::Killed], [last.raw_u64()]);
    // During destruction the first slot changes and an entry is appended.
    lists[PlayerList::Stranded][0] = other.raw_u64();
    lists[PlayerList::Stranded].push(first.raw_u64());
    assert!(matches!(cleanup.advance(&mut world), Some(StrandedAction::Kill(target)) if target.handle == other));
    assert!(cleanup.advance(&mut world).is_none());
    assert_eq!(world.units().holders(key), Some(1));
    let lists = world.player_by_handle(player).unwrap().lists.as_deref().unwrap();
    assert_eq!(lists[PlayerList::Killed], [last.raw_u64(), other.raw_u64()]);
    assert!(lists[PlayerList::Stranded].is_empty());
}
