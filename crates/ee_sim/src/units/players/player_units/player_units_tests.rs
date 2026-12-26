use super::*;
use crate::game_ids::EEImprovementKind::*;
use crate::ids::TechnologyId;
use crate::ids::{PlayerHandle, TechNodeId, UnitHandle};
use crate::units::player::{ImprovementOrder, Node};
use crate::units::player_stats::EeUnitsPlayerStats;
use crate::units::player_upgrades::UpgradeLimits;
use ee_data::known;

/// A player's world: its units by address (1..), their order, the tech nodes (id -> node kind, made class), the
/// classes that are heroes, the state bits, and every call but the reads.
#[derive(Default)]
struct World {
    units: Vec<EeUnitsPlayerUnit>,
    order: Vec<u64>,
    nodes: Vec<(i32, i32, i32)>,
    heroes: Vec<ClassId>,
    citizens: Vec<ClassId>,
    state: crate::units::player::PlayState,
    players: u32,
    me: u32,
    obsolete: bool,
    upgrades: Vec<Option<ClassId>>,
    set: Vec<ClassId>,
    pending: Vec<i32>,
    log: Vec<String>,
    /// the upgrade's values before and after its level change, the complex units' flight time and power
    upgrade: Option<UpgradeLimits>,
    changed: Option<UpgradeLimits>,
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
    fn player_at(&mut self, index: u32) -> Option<PlayerHandle> {
        Some(PlayerHandle::fixture(100 + index as usize))
    }
    fn pending_population(&mut self) -> i32 {
        self.pending.iter().copied().fold(0, i32::wrapping_add)
    }
    fn set_contains(&mut self, _: i32, t: ClassId) -> bool {
        self.set.contains(&t)
    }
    fn container_category(&mut self, u: UnitHandle) -> Option<EEUnitCategory> {
        (u.raw() == 99).then_some(EEUnitCategory::kUnitCategoryFortress)
    }
    fn node(&mut self, tech: TechnologyId) -> Option<TechNodeId> {
        self.nodes.iter().position(|n| n.0 == tech.raw()).and_then(|p| TechNodeId::tagged(p as u64 + 1))
    }
    fn node_info(&mut self, node: Option<TechNodeId>) -> Node {
        let n = self.nodes[TechNodeId::tag(node) as usize - 1];
        Node::for_test(EETechKind::from_id(n.1 as u32), ClassId::from_record(n.2))
    }
    fn citizen_contains(&mut self, unit_type: ClassId) -> bool {
        self.citizens.contains(&unit_type)
    }
    fn obsolete(&mut self, _: TechnologyId) -> bool {
        self.obsolete
    }
    fn civ_power(&mut self, _: crate::ids::CivPower) -> bool {
        false
    }
    fn allow(&mut self, tech: TechnologyId, on: bool) {
        self.log.push(format!("allow {} {on}", tech.raw()));
    }
    fn unit_technology(&mut self, _: &dyn crate::world::game_hooks::GameWorld, unit: UnitHandle) {
        let u = self.unit_info(unit);
        let tech = TechnologyId::to_record(u.technology);
        self.log.push(format!("available {tech} true"));
        if u.complex.is_some() && u.built && self.players > 0 {
            self.log.push(format!("research {tech}"));
        }
        if u.technology.and_then(|tech| self.node(tech)).is_some() {
            self.log.push(format!("available {tech} false"));
        }
    }
    fn local(&self) -> bool {
        true
    }
    fn request_sharing(
        &mut self,
        _: &dyn crate::world::game_hooks::GameWorld,
        other: PlayerHandle,
        add: bool,
        _sim_world: &mut crate::World,
    ) {
        self.log.push(format!("request {} {add}", other.raw()));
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

    fn class(&mut self, t: ClassId) -> Option<crate::units::player::Class> {
        Some(crate::units::player::Class { hero: self.heroes.contains(&t), ..Default::default() })
    }
    fn has_upgrade_stats(&mut self, _: ClassId) -> bool {
        self.upgrade.is_some()
    }
    fn upgrade_type(&mut self, slot: usize) -> Option<Option<ClassId>> {
        self.upgrades.get(slot).copied()
    }
    fn unit_node(&mut self, u: UnitHandle) -> Option<TechNodeId> {
        self.order.first()?;
        self.units[u.fixture_tag() - 1].technology.and_then(|tech| self.node(tech))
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
    fn wonder_factors(&mut self, _: ClassId) -> (f32, f32) {
        (0.5, 100.)
    }
    fn upgrade_hit_points(&mut self, i: usize, value: f32) {
        self.log.push(format!("hp {i} {value}"));
    }
    fn change_level(&mut self, order: ImprovementOrder, delta: i32) -> Option<StatChange> {
        let [kind, improvement] = order.words();
        let before = self.upgrade?;
        let capacity = (improvement == 8).then_some(before.capacity.maximum());
        self.log.push(format!("level {kind} {improvement} {delta}"));
        self.upgrade = self.changed;
        if let Some(old) = capacity.filter(|&v| v != 0) {
            let target = self.changed.map_or(Capacity::Power(0), |stats| stats.capacity);
            let (key, value) = match target {
                Capacity::Flight(_) => ("flight", self.values.0),
                Capacity::Power(_) => ("power", self.values.1),
            };
            for (_, u) in self.improved_units(order.unit_type) {
                if let Some(complex) = u.complex {
                    self.log.push(format!("{key} {complex} {}", target.scale(value, old)));
                }
            }
        }
        (improvement == 9 && before.hit_points != 0)
            .then_some(StatChange { old: before.hit_points, new: self.changed.map_or(0, |stats| stats.hit_points) })
    }
    fn unit_info(&mut self, unit: UnitHandle) -> EeUnitsPlayerUnit {
        self.units[unit.fixture_tag() - 1]
    }
}

fn unit(unit_type: ClassId) -> EeUnitsPlayerUnit {
    EeUnitsPlayerUnit { complex: None, unit_type, population: 1, hit_points: 10, on_map: true, ..Default::default() }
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
    let mut w =
        World { players: 3, citizens: vec![known::unit::B_CAPITOL], nodes: vec![(500, 0, 0)], ..Default::default() };
    let mut capitol = complex(1, unit(known::unit::B_CAPITOL));
    capitol.population = 0;
    capitol.technology = Some(TechnologyId::new(500));
    capitol.land_building = true;
    capitol.built = true;
    let mut king = complex(2, unit(ClassId::new(0x40)));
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
    assert_eq!(r.saved.population_count, 2);
    assert_eq!(r.saved.end_of_game_count, 1, "the king (not a land building) is vital");
    assert_eq!(r.saved.num_capitols, 1);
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
    let mut w = World { players: 3, citizens: vec![known::unit::B_CAPITOL], obsolete: true, ..Default::default() };
    w.units = vec![unit(known::unit::B_CAPITOL)];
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
        citizens: vec![known::unit::B_CAPITOL],
        state: crate::units::player::PlayState { shutdown: true, ..Default::default() },
        ..Default::default()
    };
    w.units = vec![unit(known::unit::B_CAPITOL)];
    r.run(&mut w, |p| {
        p.add_unit(
            &crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new())),
            h(1),
            false,
            sim_world,
        )
    });
    assert_eq!(r.saved.num_capitols, 2);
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
    let mut hero = complex(1, unit(ClassId::new(0x50)));
    hero.ai_kind = AiKind::HERO;
    let mut gate = complex(2, unit(known::unit::B_TELEPORTER));
    gate.category = Some(EEUnitCategory::kUnitCategoryGate);
    w.units = vec![hero, gate];
    let mut r = Records::new();
    r.run(&mut w, |p| {
        p.unit_placed(owner, h(1), sim_world);
        p.unit_placed(owner, h(2), sim_world);
    });
    assert_eq!((r.fields.num_heroes, r.fields.num_teleporters), (1, 1));
    assert_eq!(w.log, ["join_town 1", "join_herd 1", "join_town 2", "join_herd 2", "wall 2 false"]);
    // while loading nothing
    w.state.loading = true;
    w.log.clear();
    r.run(&mut w, |p| p.unit_placed(owner, h(1), sim_world));
    assert!(w.log.is_empty());
    assert_eq!(r.fields.num_heroes, 1);
}

#[test]
fn unit_taken_undoes_the_counts_and_the_last_capitol_allows_one_again() {
    let sim_world = &mut crate::World::new();
    let owner = &crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new()));
    let mut w = World {
        state: crate::units::player::PlayState { game_screen: true, ..Default::default() },
        citizens: vec![known::unit::B_TOWN_CENTER],
        ..Default::default()
    };
    let mut center = complex(1, unit(known::unit::B_TOWN_CENTER));
    center.land_building = true;
    center.vital = true;
    center.built = true;
    center.blocks_tile = true;
    w.units = vec![center];
    let mut r = Records::new();
    r.saved.population_count = 5;
    r.saved.end_of_game_count = 1;
    r.saved.num_vital_buildings = 1;
    r.saved.num_capitols = 1;
    r.run(&mut w, |p| p.unit_taken(owner, h(1), false, sim_world));
    assert_eq!((r.saved.population_count, r.saved.end_of_game_count, r.saved.num_vital_buildings), (4, 0, 0));
    assert_eq!(r.saved.num_capitols, 0);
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
    let mut tree = unit(ClassId::new(0x60));
    tree.tree = true;
    tree.blocks_tile = true;
    tree.population = 0;
    let mut wall = complex(2, unit(ClassId::new(0x61)));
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
        nodes: vec![(900, EETechKind::kTechKindWonder as i32, 0)],
        ..Default::default()
    };
    let mut wonder = complex(1, unit(ClassId::new(0x70)));
    wonder.technology = Some(TechnologyId::new(900));
    wonder.land_building = true;
    wonder.vital = true;
    w.units = vec![wonder];
    let mut r = Records::new();
    r.run(&mut w, |p| p.unit_completed(owner, h(1), sim_world));
    assert_eq!((r.saved.end_of_game_count, r.saved.num_vital_buildings), (1, 1));
    assert_eq!(w.log, ["register_wonder 1", "camouflage true", "clear_footprint 1", "join_town 1"]);
}

#[test]
fn population_and_hero_totals_include_only_the_requested_categories() {
    let mut w = World::default();
    let mut garrisoned = complex(2, unit(ClassId::new(0x30)));
    garrisoned.container = Some(h(99));
    garrisoned.vital = true;
    garrisoned.land_building = true;
    garrisoned.built = true;
    let mut dead = complex(3, unit(ClassId::new(0x31)));
    dead.hit_points = 0;
    w.units = vec![complex(1, unit(known::unit::B_TELEPORTER)), garrisoned, dead, unit(ClassId::new(0x32))];
    w.order = vec![1, 2, 3, 4];
    let mut r = Records::new();
    let mut totals = Population::default();
    for u in w.units.iter().filter(|u| u.complex.is_some()) {
        totals.count(u, u.container == Some(h(99)));
    }
    totals.save(&mut r.saved);
    assert_eq!((r.saved.population_count, r.saved.end_of_game_count, r.saved.num_vital_buildings), (1, 1, 1));
    r.fields.num_heroes_in_production = 2;
    w.pending = vec![3, 4];
    let totals = r.run(&mut w, |p| {
        (p.total_population(false, false), p.total_population(true, false), p.total_population(true, true))
    });
    assert_eq!(totals, (1, 8, 9));
    r.fields.num_heroes = 2;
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
    let mut sight = complex(1, unit(ClassId::new(0x80)));
    sight.wonder_power = Some(WonderPower::EnemySight);
    let sight2 = complex(2, sight);
    w.units = vec![sight, sight2];
    let mut r = Records::new();
    r.saved.enemies[2] = 1;
    r.saved.enemies[3] = 0;
    r.run(&mut w, |p| {
        p.add_wonder(owner, h(1), false, sim_world);
        p.add_wonder(owner, h(2), true, sim_world);
    });
    assert_eq!(r.fields.wonder_state.powers, [WonderPower::EnemySight]);
    assert_eq!(r.fields.wonder_state.counts.get(&ClassId::new(0x80)), Some(&2));
    assert_eq!(w.log, ["wonder 1 true", "request 102 true"], "the listing, then the one enemy shares its sight");
    w.log.clear();
    r.run(&mut w, |p| {
        p.remove_wonder(owner, h(1), sim_world);
        p.remove_wonder(owner, h(2), sim_world);
    });
    assert!(r.fields.wonder_state.powers.is_empty());
    assert!(r.fields.wonder_state.counts.is_empty());
    assert_eq!(w.log, ["wonder 1 false", "wonder 2 false", "request 102 false"]);
}

#[test]
fn wonder_powers_set_their_members() {
    let sim_world = &mut crate::World::new();
    let owner = &crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new()));
    let mut w = World {
        upgrades: [5, -1, 6, 7].map(ClassId::from_record).to_vec(),
        set: [5, 7].map(ClassId::new).to_vec(),
        ..Default::default()
    };
    let mut u = complex(1, unit(ClassId::new(0x81)));
    w.units = vec![u];
    let mut r = Records::new();
    // 0 and 7 name no power
    for bonus in 0..=7 {
        u.wonder_power = WonderPower::from_record(bonus);
        w.units[0] = u;
        r.run(&mut w, |p| p.add_wonder_power(owner, h(1), sim_world));
    }
    assert_eq!(r.fields.wonder_state.powers, [1, 2, 3, 4, 5, 6].map(|n| WonderPower::from_record(n).unwrap()));
    assert!(r.fields.area_conversion && r.fields.heals_units);
    assert_eq!(r.saved.heal_timer, EE_UNITS_PLAYER_HEAL_INTERVAL);
    assert_eq!(w.log, ["hp 0 150", "hp 3 150", "share true", "share false", "heal_set Some(0)"]);
    w.log.clear();
    for bonus in [2, 4, 6, 1] {
        u.wonder_power = WonderPower::from_record(bonus);
        w.units[0] = u;
        r.run(&mut w, |p| p.remove_wonder_power(owner, h(1), sim_world));
    }
    assert_eq!(r.fields.wonder_state.powers, [WonderPower::FarSight, WonderPower::EnemySight]);
    assert!(!r.fields.area_conversion && !r.fields.heals_units);
    assert_eq!(w.log, ["hp 0 -150", "hp 3 -150", "share true", "share false", "heal_set None"]);
    // a power not held: nothing to take
    u.wonder_power = Some(WonderPower::AreaConversion);
    w.units[0] = u;
    r.run(&mut w, |p| p.remove_wonder_power(owner, h(1), sim_world));
    assert_eq!(r.fields.wonder_state.powers, [WonderPower::FarSight, WonderPower::EnemySight]);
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
    a.fields.wonder_state.powers.push(WonderPower::Population);
    a.saved.enemies[2] = 0;
    b.saved.enemies[1] = 0;
    a.fields.share_bonus = 1;
    let mut players = [None, Some((&*a.saved, &mut *a.fields)), Some((&*b.saved, &mut *b.fields))];
    share_bonus_records(&mut players, false, 0.25, 0.5, 100);
    assert_eq!((a.fields.share_bonus, b.fields.share_bonus), (26, 25));
    let mut players = [None, Some((&*a.saved, &mut *a.fields)), Some((&*b.saved, &mut *b.fields))];
    share_bonus_records(&mut players, true, 0.25, 0.5, 100);
    assert_eq!((a.fields.share_bonus, b.fields.share_bonus), (1, 0));
    assert_eq!(a.fields.wonder_state.count(WonderPower::Population), 1);
}

#[test]
fn an_improvement_rescales_the_units_of_its_type() {
    let sim_world = &mut crate::World::new();
    let mut w = World {
        upgrade: Some(UpgradeLimits { capacity: Capacity::Power(40), hit_points: 100 }),
        changed: Some(UpgradeLimits { capacity: Capacity::Power(50), hit_points: 120 }),
        values: (0, 30),
        ..Default::default()
    };
    let mut a = complex(1, unit(ClassId::new(0x90)));
    a.hit_points = 50;
    a.built = true;
    let mut unbuilt = complex(2, unit(ClassId::new(0x90)));
    unbuilt.hit_points = 50;
    let other = complex(3, unit(ClassId::new(0x91)));
    w.units = vec![a, unbuilt, other];
    w.order = vec![1, 2, 3];
    let mut r = Records::new();
    let order = |kind| ImprovementOrder { unit_type: ClassId::new(0x90), kind };
    r.run(&mut w, |p| {
        p.apply_improvement(&crate::units::player::UnusedWorld, order(kImprovementHitPoints), false, sim_world)
    });
    // 50 / 100 * 120 = 60; the unbuilt unit keeps its hit points
    assert_eq!(w.log, ["level 144 9 1", "hit_points 1 60"]);
    // the power (a class that does not fly): 30 / 40 * 50 = 37.5, truncated
    w.log.clear();
    w.upgrade = Some(UpgradeLimits { capacity: Capacity::Power(40), hit_points: 100 });
    r.run(&mut w, |p| {
        p.apply_improvement(&crate::units::player::UnusedWorld, order(kImprovementFlightTimeOrPower), true, sim_world)
    });
    assert_eq!(w.log, ["level 144 8 -1", "power 1 37", "power 2 37"]);
    // A flying class rescales the remaining flight time and leaves power alone.
    w.log.clear();
    w.values = (8, 30);
    w.upgrade = Some(UpgradeLimits { capacity: Capacity::Flight(12), hit_points: 100 });
    w.changed = Some(UpgradeLimits { capacity: Capacity::Flight(20), hit_points: 120 });
    r.run(&mut w, |p| {
        p.apply_improvement(&crate::units::player::UnusedWorld, order(kImprovementFlightTimeOrPower), false, sim_world)
    });
    assert_eq!(w.log, ["level 144 8 1", "flight 1 13", "flight 2 13"]);
    // the sight: off before, on after; another improvement only changes the level
    w.log.clear();
    r.run(&mut w, |p| {
        p.apply_improvement(&crate::units::player::UnusedWorld, order(kImprovementRange), false, sim_world);
        p.apply_improvement(&crate::units::player::UnusedWorld, order(kImprovementGunArmor), false, sim_world);
    });
    assert_eq!(
        w.log,
        ["sight 1 false", "sight 2 false", "level 144 11 1", "sight 1 true", "sight 2 true", "level 144 3 1"]
    );
    // no upgrade: nothing
    w.log.clear();
    w.upgrade = None;
    r.run(&mut w, |p| {
        p.apply_improvement(&crate::units::player::UnusedWorld, order(kImprovementHitPoints), false, sim_world)
    });
    assert!(w.log.is_empty());
}

#[test]
fn the_slavery_power_makes_a_citizen_every_interval() {
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, WorldView};
    let mut world = crate::World::new();
    for ty in [known::unit::B_CAPITOL, known::unit::B_TOWN_CENTER, known::unit::CITIZEN, known::unit::FEMALE_CITIZEN] {
        let mut class = crate::world::UnitClass::new();
        class.fields.unit_type = ty;
        world.unit_classes_mut().insert(ty, class);
    }
    let [center, capitol] = [known::unit::B_TOWN_CENTER, known::unit::B_CAPITOL].map(|ty| {
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.unit.unit_class = Some(ty);
        let (id, handle) = world.units_mut().insert(unit, false);
        world.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);
        (id, handle)
    });
    world.units_mut().get_mut(center.0).unwrap().rts.next = Some(capitol.0);
    let mut pl = Box::new(crate::world::Player::new());
    pl.objects.first_unit = Some(center.1);
    pl.saved.free_unit_interval = 2;
    let player = world.name_player(&mut pl);
    let mut header = FakeWorld::default();
    header.fields.current_player = 1;
    header.rts.num_players = 2;
    header.rts.players[1] = Some(world.name_player(&mut pl));
    GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
    world.set_player(crate::ids::PlayerId::new(1).unwrap(), pl);
    assert!(FreeUnitPower::Tick.advance(&mut world, player).is_none());
    assert_eq!(world.player_by_handle(player).unwrap().saved.free_unit_counter, 0);
    crate::units::player_civ::grant_for_test(&mut world, player, known::civ_power::SLAVERY);
    assert!(FreeUnitPower::Tick.advance(&mut world, player).is_none());
    assert_eq!(world.player_by_handle(player).unwrap().saved.free_unit_counter, 1);
    use std::ops::ControlFlow::{Break, Continue};
    let seed = world.gameplay_seed();
    let mut phase = FreeUnitPower::Tick;
    for (producer, draw, made) in [(capitol.1, 0.7, known::unit::CITIZEN), (center.1, 0.2, known::unit::FEMALE_CITIZEN)]
    {
        let Some(Continue(cursor)) = phase.advance(&mut world, player) else { panic!("missing draw") };
        assert_eq!(cursor.previous, Some(producer));
        assert_eq!(world.gameplay_seed(), seed);
        let Some(Break(FreeUnitAction::Produce(cursor, order))) =
            FreeUnitPower::Drawn(cursor, draw).advance(&mut world, player)
        else {
            panic!("missing order")
        };
        assert_eq!(order.producer, Some(producer));
        assert_eq!(order.product_class, world.unit_classes().handle_at(made.index()));
        phase = if producer == capitol.1 { FreeUnitPower::Search(cursor) } else { FreeUnitPower::Created };
    }
    let Some(Break(FreeUnitAction::Announce(sounds))) = phase.advance(&mut world, player) else {
        panic!("missing sound")
    };
    assert!(std::sync::Arc::ptr_eq(&sounds, &world.shared.sounds));
    let saved = &mut world.player_by_handle_mut(player).unwrap().saved;
    assert_eq!((saved.free_unit_counter, saved.free_unit_interval), (0, 2));
    // A sound callback may edit the interval before the final increment.
    saved.free_unit_interval = 6;
    assert!(FreeUnitPower::Extend.advance(&mut world, player).is_none());
    assert_eq!(world.player_by_handle(player).unwrap().saved.free_unit_interval, 7);
}

#[test]
fn free_unit_search_resumes_on_the_link_after_a_failed_production() {
    use super::super::player::PlayerQuery;
    let mut w = crate::World::new();
    let [first, second, replacement] = [known::unit::B_TOWN_CENTER, known::unit::B_CAPITOL, known::unit::B_CAPITOL]
        .map(|ty| {
            let id = ty;
            if w.class(id).is_none() {
                let mut class = crate::world::unit_class::UnitClass::new();
                class.fields.unit_type = ty;
                w.unit_classes_mut().insert(id, class);
            }
            let mut unit = Box::new(crate::world::Unit::new(true));
            unit.unit.unit_class = Some(id);
            w.units_mut().insert(unit, false)
        });
    w.units_mut().get_mut(first.0).unwrap().rts.next = Some(second.0);
    let mut p = Box::new(crate::world::Player::new());
    p.objects.first_unit = Some(first.1);
    let player = w.register_unplaced_player(p);
    let find = |w: &crate::World, previous, producer| NextProducer { previous, producer }.read(w, Some(player));
    assert_eq!(find(&w, None, known::unit::B_CAPITOL), Some(second.1));
    assert_eq!(find(&w, Some(second.1), known::unit::B_CAPITOL), None);
    w.units_mut().get_mut(second.0).unwrap().rts.next = Some(replacement.0);
    assert_eq!(find(&w, Some(second.1), known::unit::B_CAPITOL), Some(replacement.1));
    assert_eq!(find(&w, None, known::unit::B_TOWN_CENTER), Some(first.1));
}

#[test]
fn staged_player_list_reads_one_link_at_a_time_in_its_own_world() {
    use crate::world::unit::Unit;
    let mut w = crate::World::new();
    let (first, head) = w.units_mut().insert(Box::new(Unit::new(true)), true);
    let (last, tail) = w.units_mut().insert(Box::new(Unit::new(true)), true);
    w.units_mut().get_mut(first).unwrap().rts.next = Some(last);
    let mut player = Box::new(crate::world::Player::new());
    player.objects.first_unit = Some(head);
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
    use crate::world::unit::Unit;
    let mut w = crate::World::new();
    let mut insert = |hp| {
        let mut u = Box::new(Unit::new(true));
        u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        u.unit.hit_points = hp;
        w.units_mut().insert(u, true)
    };
    let (first, head) = insert(2);
    let (second, _) = insert(11);
    let (replacement, next) = insert(23);
    w.units_mut().get_mut(first).unwrap().rts.next = Some(second);
    let mut player = Box::new(crate::world::Player::new());
    player.objects.first_unit = Some(head);
    let player = w.register_unplaced_player(player);
    let next_unit_info_in = |w: &crate::World, player, previous| unit_record(w, next_unit_in(w, player, previous)?);
    let (taken, unit) = next_unit_info_in(&w, player, None).unwrap();
    assert_eq!((taken, unit.hit_points), (head, 2));
    w.units_mut().get_mut(first).unwrap().rts.next = Some(replacement);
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
    let (first_id, first) = units.insert(Box::new(Unit::new(true)), false);
    let (second_id, second) = units.insert(Box::new(Unit::new(true)), false);
    let head = units.get_mut(first_id).unwrap();
    head.rts.next = Some(second_id);
    head.rts.unit_id = 7;
    units.get_mut(second_id).unwrap().rts.unit_id = 135;
    assert_eq!(find_bucket_unit(&units, EeRtsUnitBucket { first: Some(first), count: 1 }, 135), None);
    assert_eq!(find_bucket_unit(&units, EeRtsUnitBucket { first: Some(first), count: 2 }, 135), Some(second));
    units.remove(second_id).unwrap();
    let (replacement, _) = units.insert(Box::new(Unit::new(true)), false);
    units.get_mut(replacement).unwrap().rts.unit_id = 135;
    assert_eq!(find_bucket_unit(&units, EeRtsUnitBucket { first: Some(first), count: 2 }, 135), None);
}

fn visit_pending(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: PlayerHandle,
    pass: PendingPass,
    mut visit: impl FnMut(PendingPass, u64),
) {
    let mut cursor = PendingCursor::new(pass, false);
    while let Some((pass, unit)) = owner.update(|world| cursor.next(world, player)) {
        visit(pass, unit.raw_u64());
    }
}

#[test]
fn pending_entries_are_reloaded_after_each_add() {
    use crate::units::player_lists::EeUnitsPlayerLists;
    let owner: &dyn crate::world::game_hooks::GameWorld =
        &crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new()));
    let mut pl = Box::new(crate::world::Player::new());
    let mut lists = Box::<EeUnitsPlayerLists>::default();
    lists.pending = [11, 12].map(UnitHandle::fixture).to_vec();
    pl.lists = Some(lists);
    let player = owner.update(|w| w.register_unplaced_player(pl));
    let mut seen = Vec::new();
    visit_pending(owner, player, PendingPass::Add { release: false }, |_, unit| {
        seen.push(unit);
        if unit == 11 {
            owner.update(|world| {
                crate::units::player::with_player_mut_in(world, player, |p| {
                    p.lists.as_deref_mut().unwrap().pending.push(UnitHandle::fixture(13))
                })
            });
        }
    });
    assert_eq!(seen, [11, 12, 13]);
    owner.update(|w| assert_eq!(pending_unit(w, player, 3), None));
    owner.update(|w| {
        assert_eq!(UnitQuery::Pending { player: Some(player), index: 2 }.resolve(w), Some(UnitHandle::fixture(13)));
        assert_eq!(UnitQuery::Pending { player: Some(player), index: 3 }.resolve(w), None);
    });
    owner.update(|w| drop(w.take_player_by_addr(player)));
}

#[test]
fn pending_groups_and_units_transition_together_but_callbacks_may_append() {
    let owner: &dyn crate::world::game_hooks::GameWorld =
        &crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new()));
    use PendingPass::{Add, Release};
    let mut pl = Box::new(crate::world::Player::new());
    let groups = pl.group_lists.get_or_insert_with(Default::default);
    groups.pending.push(crate::ids::GroupId::from_parts(20, 1));
    pl.lists = Some(Box::default());
    pl.lists.as_deref_mut().unwrap().pending.push(UnitHandle::fixture(1));
    let player = owner.update(|w| w.register_unplaced_player(pl));
    let mut seen = Vec::new();
    let add = Add { release: true };
    visit_pending(owner, player, add, |pass, u| {
        seen.push((pass, u));
        owner.update(|world| {
            crate::units::player::with_player_mut_in(world, player, |p| {
                let groups = p.group_lists.as_ref().unwrap();
                assert_eq!(groups.running, [crate::ids::GroupId::from_parts(20, 1)]);
                assert_eq!(groups.pending.is_empty(), pass == Release);
                if pass == Release && u == 1 {
                    p.lists.as_deref_mut().unwrap().pending.push(UnitHandle::fixture(2));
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
    visit_pending(owner, player, add, |_, _| panic!("no units queued"));
    owner.update(|w| {
        let p = w.take_player_by_addr(player).unwrap();
        let groups = p.group_lists.as_ref().unwrap();
        assert_eq!(groups.running, [crate::ids::GroupId::from_parts(20, 1), crate::ids::GroupId::from_parts(21, 1)]);
        assert!(groups.pending.is_empty());
    });
}

#[test]
fn kills_are_queued_once_unless_forced() {
    use crate::units::player_lists::EeUnitsPlayerLists;
    let mut w = crate::World::new();
    let mut pl = Box::new(crate::world::Player::new());
    pl.lists = Some(Box::<EeUnitsPlayerLists>::default());
    let player = w.register_unplaced_player(pl);
    let (_, u) = w.units_mut().insert(Box::new(crate::world::unit::Unit::new(true)), false);
    let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(w));
    for force in [false, false, true] {
        assert_eq!(
            (&owner as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| RosterEdit::Kill(force).run(&owner, player, u, sim_world)),
            None
        );
    }
    let w = owner.0.lock().unwrap();
    assert!(w.units().get_by_handle(u).unwrap().rts.is_queued_for_delete);
    assert_eq!(w.player_by_handle(player).unwrap().lists.as_deref().unwrap().killed, [u, u]);
}

#[test]
fn rts_checksum_writes_the_name_then_both_fixed_tags() {
    let mut p = crate::world::Player::new();
    p.rts.player_id = crate::ids::PlayerId::new(2).unwrap();
    p.rts.unit_count = 2;
    p.rts.next_unique_id = 0x81;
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
        unit.rts.unit_id = id;
        w.units_mut().insert(unit, false)
    });
    w.units_mut().get_mut(first.0).unwrap().rts.next = Some(second.0);
    w.units_mut().get_mut(second.0).unwrap().rts.next = Some(last.0);
    w.units_mut().get_mut(last.0).unwrap().rts.previous = Some(second.0);
    let mut p = Box::new(crate::world::Player::new());
    p.buckets[0x7f] = EeRtsUnitBucket { first: Some(first.1), count: 2 };
    p.buckets[0] = EeRtsUnitBucket { first: Some(last.1), count: 1 };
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
    use crate::units::player_lists::EeUnitsPlayerLists;
    use crate::world::{Map, Unit};
    let mut w = crate::World::new();
    let mut map = Box::new(Map::new(1.0));
    map.rts.size = 8;
    map.reserve_tiles(1);
    map.reset_grid(64);
    let (slot, _) = map.take_next_tile(0.0).unwrap();
    map.set_grid_slot(4, 5, Some(slot));
    let staged = Some(w.install_map(map));
    let active = Some(w.install_map(Box::new(Map::new(1.0))));
    let (id, unit) = w.units_mut().insert(Box::new(Unit::new(false)), false);
    let mut pl = Box::new(crate::world::Player::new());
    let mut lists = Box::<EeUnitsPlayerLists>::default();
    lists.pending.push(unit);
    pl.lists = Some(lists);
    let player = w.register_unplaced_player(pl);
    let mut check = |map, tile| {
        let f = &mut w.units_mut().get_mut(id).unwrap().rts;
        f.tile_xy = tile;
        let mut pending = PendingPlacements::new(player);
        assert_eq!(pending.next_in(&mut w, map), Some(PendingPlacement { unit, linked: false }));
        assert_eq!(pending.next_in(&mut w, map), None);
        let f = &w.units().get(id).unwrap().rts;
        (f.tile_xy, f.tile)
    };
    assert_eq!(check(staged, Some([4, 5])), (Some([4, 5]), Some(crate::ids::TilePos::new(4, 5))));
    assert_eq!(check(staged, None), (None, None));
    assert_eq!(check(staged, Some([-3, 5])), (None, None));
    assert_eq!(check(staged, Some([4, 4])), (None, None));
    assert_eq!(check(active, Some([4, 5])), (None, None));
    w.remove_map(staged);
    w.units_mut().get_mut(id).unwrap().rts.tile_xy = Some([4, 5]);
    let mut pending = PendingPlacements::new(player);
    assert_eq!(pending.next_in(&mut w, staged).unwrap().unit, unit);
    assert!(pending.next_in(&mut w, staged).is_none());
    w.player_by_handle_mut(player).unwrap().lists.as_deref_mut().unwrap().pending.push(unit);
    w.units_mut().get_mut(id).unwrap().rts.tile_node = Some(crate::ids::UnitId::from_parts(1, u32::MAX));
    assert_eq!(pending.next_in(&mut w, staged), Some(PendingPlacement { unit, linked: true }));
    assert_eq!(w.units().get(id).unwrap().rts.tile_or_far()[0], -10000);
}

#[test]
fn pending_queue_pauses_before_effects_and_resumes_with_units_added_by_the_callback() {
    use crate::units::player_lists::EeUnitsPlayerLists;
    use crate::world::Unit;
    let mut w = crate::World::new();
    let (_, a) = w.units_mut().insert(Box::new(Unit::new(false)), false);
    let (id, b) = w.units_mut().insert(Box::new(Unit::new(false)), false);
    w.units_mut().get_mut(id).unwrap().rts.tile_node = Some(crate::ids::UnitId::from_parts(1, u32::MAX));
    let mut owner = Box::new(crate::world::Player::new());
    let mut lists = Box::<EeUnitsPlayerLists>::default();
    lists.pending.extend([a, b]);
    owner.lists = Some(lists);
    let player = w.register_unplaced_player(owner);
    let tree = w.tech_mut().new_tree();
    let bound = crate::tech::nodes::BoundTree::resolve(&w, tree).unwrap();
    let mut startup = PlayerStartup::new(player, bound, Some((3, 9)));
    assert_eq!(startup.resume_in(&mut w, None, true), Some(b));
    assert_eq!(w.tech().tree_fields(tree).current_epoch, 3);
    w.tech_mut().tree_fields_mut(tree).current_epoch = 4;
    assert_eq!(w.active_lists.placements, [(a, None)]);
    let (_, c) = w.units_mut().insert(Box::new(Unit::new(false)), false);
    w.player_by_handle_mut(player).unwrap().lists.as_deref_mut().unwrap().pending.push(c);
    assert_eq!(startup.resume_in(&mut w, None, true), None);
    assert_eq!(w.tech().tree_fields(tree).current_epoch, 4);
    assert_eq!(w.active_lists.placements, [(a, None), (b, None), (c, None)]);
    EditorPending { player, index: 3 }.queue_in(&mut w);
    assert_eq!(w.active_lists.placements.len(), 3);
    let mut loaded = PendingPlacements::new(player);
    assert_eq!(loaded.queue_in(&mut w, None, false), None);
    assert_eq!(&w.active_lists.placements[3..], &[(a, None), (b, None), (c, None)]);
    w.player_by_handle_mut(player).unwrap().lists.as_deref_mut().unwrap().pending[1] = c;
    EditorPending { player, index: 1 }.queue_in(&mut w);
    assert_eq!(&w.active_lists.placements[6..], &[(c, None)]);
}

#[test]
fn population_reads_the_supplied_player_and_skips_noncomplex_units() {
    use super::super::player::PlayerQuery;
    let mut w = crate::World::new();
    let class = crate::ids::ClassId::new(5);
    let mut cls = crate::world::unit_class::UnitClass::new();
    cls.fields.weight = 7;
    w.unit_classes_mut().insert(class, cls);
    let (first, head) = w.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
    let (second, tail) = w.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    w.units_mut().get_mut(first).unwrap().rts.next = Some(second);
    w.units_mut().get_mut(first).unwrap().rts.object_kind = crate::units::kinds::ObjectKind::Unit;
    let u = w.units_mut().get_mut(second).unwrap();
    u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    u.unit.complex_unit = Some(second);
    u.unit.unit_class = Some(class);
    u.unit.hit_points = 1;
    let mut p = Box::new(crate::world::Player::new());
    p.objects.first_unit = Some(head);
    p.objects.last_unit = Some(tail);
    let player = w.register_unplaced_player(p);
    let mut observer = Box::new(crate::world::Player::new());
    observer.rts.observer_mode = true;
    let observer = w.register_unplaced_player(observer);
    let mut limit = -1;
    let roster = [player, observer];
    update_population_limit(&mut w, &[observer], 800, &mut limit, true);
    assert_eq!(limit, 0);
    update_population_limit(&mut w, &roster, 800, &mut limit, false);
    assert_eq!(limit, 800);
    w.player_by_handle_mut(observer).unwrap().saved.game_result = 1;
    update_population_limit(&mut w, &roster, 801, &mut limit, false);
    assert_eq!(limit, 400);
    assert_eq!(Population::scan(&w, player).units, 7);
    let mut gaia = Box::new(crate::world::Player::new());
    gaia.saved.population_count = 15;
    let gaia = w.register_unplaced_player(gaia);
    w.player_by_handle_mut(observer).unwrap().saved.population_count = 22;
    update_population_limit(&mut w, &roster, 800, &mut limit, false);
    assert_eq!(w.player_by_handle(observer).unwrap().saved.population_count, 22);
    update_population_limit(&mut w, &roster, 800, &mut limit, true);
    assert_eq!(w.player_by_handle(gaia).unwrap().saved.population_count, 15);
    assert_eq!(w.player_by_handle(player).unwrap().saved.population_count, 7);
    assert_eq!(w.player_by_handle(observer).unwrap().saved.population_count, 0);

    assert_eq!(Removal::Population { swapped: false }.advance(&mut w, player, tail), Some(RosterCall::Town(tail)));
    assert_eq!(w.player_by_handle(player).unwrap().saved.population_count, 0);
    RecountRoster(&[player]).apply_in(&mut w);

    let fortress = crate::ids::ClassId::new(8);
    let mut cls = crate::world::unit_class::UnitClass::new();
    cls.fields.category = EEUnitCategory::kUnitCategoryFortress;
    w.unit_classes_mut().insert(fortress, cls);
    w.units_mut().get_mut(first).unwrap().unit.unit_class = Some(fortress);
    w.units_mut().get_mut(second).unwrap().complex.container = Some(first);
    assert_eq!(Population::scan(&w, player).units, 0);
    RecountRoster(&[player]).apply_in(&mut w);
    assert_eq!(w.player_by_handle(player).unwrap().saved.population_count, 0);
    let mut lists = Box::<super::super::player_lists::EeUnitsPlayerLists>::default();
    lists.pending.push(tail);
    w.player_by_handle_mut(player).unwrap().lists = Some(lists);
    use super::super::player_views::TotalPopulation;
    let total = |w: &crate::World, pending, garrisoned| TotalPopulation { pending, garrisoned }.read(w, Some(player));
    assert_eq!(total(&w, true, true), 7, "pending uses an installed slot only");
    w.install_player_from_handle(crate::ids::PlayerId::new(2).unwrap(), player);
    assert_eq!(total(&w, true, true), 14);
    assert_eq!(total(&w, true, false), 7);
    w.units_mut().get_mut(second).unwrap().complex.container = None;
    w.units_mut().get_mut(second).unwrap().unit.hit_points = 0;
    assert_eq!(Population::scan(&w, player).units, 0);
}

#[test]
fn camera_projects_both_coordinates_and_resolves_tile_on_the_supplied_map() {
    use ee_base::math::types::Ge3DPoint;
    let mut w = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.rts.size = 8;
    map.reserve_tiles(1);
    map.reset_grid(64);
    let (slot, _) = map.take_next_tile(0.0).unwrap();
    map.set_grid_slot(4, 5, Some(slot));
    let map = Some(w.install_map(map));
    let (id, unit) = w.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
    CameraPlacement { unit, map, point: Ge3DPoint { x: 4.5, y: 5.5, z: 0.0 } }.place(&mut w);
    let f = &w.units().get(id).unwrap().rts;
    assert_eq!((f.tile_xy, f.tile), (Some([4, 5]), Some(crate::ids::TilePos::new(4, 5))));
    CameraPlacement { unit, map, point: Ge3DPoint { x: -2.5, y: 8.5, z: 0.0 } }.place(&mut w);
    let f = &w.units().get(id).unwrap().rts;
    assert_eq!((f.tile_xy, f.tile), (None, None));
}

#[test]
fn hero_recount_uses_the_owners_tree_and_ignores_dead_producers() {
    let mut w = crate::World::new();
    let mut class = crate::world::unit_class::UnitClass::new();
    class.fields.ai_kind = AiKind::HERO;
    class.fields.unit_type = known::unit::B_TELEPORTER;
    let id = crate::ids::ClassId::new(5);
    w.unit_classes_mut().insert(id, class);
    let store = w.tech_mut();
    let tree = store.new_tree();
    let epoch = store.new_node(true);
    let data = store.new_data();
    let fields = &mut store.data_mut(data).unwrap().fields;
    fields.id = TechnologyId::new(0);
    fields.unit_class = Some(ClassId::new(5));
    store.fields_mut(epoch).data = Some(data);
    store.tree_fields_mut(tree).epochs_mut().push(epoch);
    let (unit, handle) = w.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let u = w.units_mut().get_mut(unit).unwrap();
    u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    u.unit.complex_unit = Some(unit);
    u.unit.unit_class = Some(id);
    u.unit.hit_points = 1;
    u.complex.current_research = Some(TechnologyId::new(0));
    u.complex.build_queue.push(Default::default());
    let mut p = Box::new(crate::world::Player::new());
    p.objects.first_unit = Some(handle);
    p.objects.technologies = Some(tree);
    let player = w.register_unplaced_player(p);
    let recount = |w: &mut crate::World| {
        RecountHeroes(player).apply_in(w);
        let fields = &w.player_by_handle(player).unwrap().fields;
        (fields.num_heroes, fields.num_heroes_in_production, fields.num_teleporters)
    };
    assert_eq!(recount(&mut w), (1, 2, 1));
    w.player_by_handle_mut(player).unwrap().objects.technologies = None;
    assert_eq!(recount(&mut w), (1, 0, 1));
    w.units_mut().get_mut(unit).unwrap().unit.hit_points = 0;
    assert_eq!(recount(&mut w), (0, 0, 0));
}

#[test]
fn deferred_owner_follows_staged_installed_and_removed_players() {
    use crate::units::player_lists::EeUnitsPlayerLists;
    let mut world = crate::World::new();
    let slot = crate::ids::PlayerId::new(2).unwrap();
    let mut u = Box::new(crate::world::Unit::new(true));
    u.rts.player = Some(slot);
    let (_, handle) = world.units_mut().insert(u, false);
    let source = || Roster::OwnerOf(Some(handle));
    let query = super::super::unit_queries::UnitQueries { unit: handle, class: None };

    assert_eq!(source().resolve_key(&world), None);
    assert_eq!(queue_kill_in(&mut world, source(), handle, false), None);
    assert!(!world.units().get_by_handle(handle).unwrap().rts.is_queued_for_delete);
    let mut player = Box::new(crate::world::Player::new());
    player.rts.player_id = crate::ids::PlayerId::new(7).unwrap();
    player.lists = Some(Box::<EeUnitsPlayerLists>::default());
    let staged = world.register_unplaced_player(player);
    world.stage_player(slot, staged);
    assert_eq!(source().resolve_key(&world), Some(staged));
    assert_eq!(query.resolve(&world).owner().unwrap().raw_id(), 7);
    assert_eq!(queue_kill_in(&mut world, source(), handle, false), Some(()));
    world.install_player_from_handle(slot, staged);
    assert_eq!(source().resolve_key(&world), Some(staged));
    assert_eq!(queue_kill_in(&mut world, source(), handle, false), Some(()));
    assert_eq!(world.player(slot).unwrap().lists.as_deref().unwrap().killed, [handle]);
    world.take_player(slot);
    assert_eq!(source().resolve_key(&world), None);
    assert!(query.resolve(&world).owner().is_none());
    assert_eq!(queue_kill_in(&mut world, source(), handle, true), None);
}

#[test]
fn swaps_debit_population_without_logging_a_loss() {
    use crate::ids::ClassId;
    use crate::world::{Unit, UnitClass};
    let mut w = crate::World::new();
    let mut owner = Box::new(crate::world::Player::new());
    owner.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
    owner.saved.population_count = 6;
    let player = w.register_unplaced_player(owner);
    let mut class = UnitClass::new();
    class.fields.category = EEUnitCategory::kUnitCategoryLandCitizen;
    class.fields.weight = 3;
    w.unit_classes_mut().insert(ClassId::new(0), class);
    let mut victim = Box::new(Unit::new(true));
    victim.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    victim.unit.unit_class = Some(ClassId::new(0));
    let (id, unit) = w.units_mut().insert(victim, false);
    w.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);
    w.shared.log.start();
    for (swapped, population, lost) in [(true, 3, 0), (false, 0, 1)] {
        assert_eq!(Removal::Population { swapped }.advance(&mut w, player, unit), Some(RosterCall::Town(unit)));
        assert_eq!(w.player_by_handle(player).unwrap().saved.population_count, population);
        assert_eq!(w.shared.log.take(1).lost, [lost, 0, 0]);
    }
}

#[test]
fn capacity_changes_touch_only_matching_complex_units_in_the_supplied_roster() {
    let mut world = crate::World::new();
    let class = crate::ids::ClassId::new(7);
    let mut record = crate::world::UnitClass::new();
    record.fields.unit_type = ClassId::new(7);
    world.unit_classes_mut().insert(class, record);
    let [a, b, c] = [true, false, true].map(|matches| {
        let (id, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let u = world.units_mut().get_mut(id).unwrap();
        u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        u.unit.complex_unit = Some(id);
        u.unit.unit_class = matches.then_some(class);
        u.complex.flight_time = 8;
        u.complex.power = 30;
        (id, handle)
    });
    world.units_mut().get_mut(a.0).unwrap().rts.next = Some(b.0);
    let mut player = Box::new(crate::world::Player::new());
    player.objects.first_unit = Some(a.1);
    player.objects.last_unit = Some(b.1);
    let handle = world.register_unplaced_player(player);
    Capacity::Flight(20).rescale(&mut world, handle, ImprovedUnits(ClassId::new(7)), 12);
    Capacity::Power(50).rescale(&mut world, handle, ImprovedUnits(ClassId::new(7)), 40);
    Capacity::Power(0).rescale(&mut world, handle, ImprovedUnits(ClassId::new(7)), 0);
    assert_eq!(
        [a, b, c].map(|(id, _)| {
            let record = &world.units().get(id).unwrap().complex;
            (record.flight_time, record.power)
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
    let citizen = known::tech::CITIZEN;
    let [_, capitol, settlement, center] =
        [citizen, known::tech::B_CAPITOL, known::tech::B_SETTLEMENT, known::tech::B_TOWN_CENTER].map(|id| {
            let node = store.new_node(id == known::tech::B_SETTLEMENT);
            let data = store.new_data();
            let record = store.data_mut(data).unwrap();
            record.fields.id = id;
            if id == citizen {
                record.classes.classes.push(known::unit::B_CAPITOL);
            }
            store.fields_mut(node).data = Some(data);
            store.index_database_node(epoch, 0, node);
            node
        });
    let mut pl = Box::new(crate::world::Player::new());
    pl.objects.technologies = Some(tree);
    let player = world.register_unplaced_player(pl);
    let class = crate::ids::ClassId::new(1);
    let mut definition = crate::world::unit_class::UnitClass::new();
    definition.fields.unit_type = known::unit::B_CAPITOL;
    world.unit_classes_mut().insert(class, definition);
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
    world.units_mut().get_mut(id).unwrap().rts.object_kind = crate::units::kinds::ObjectKind::Unit;
    world.units_mut().get_mut(id).unwrap().unit.unit_class = Some(class);
    let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
    let flags = || {
        let w = owner.0.lock().unwrap();
        [capitol, settlement, center].map(|node| w.tech().fields(node).is_allowed)
    };
    assert_eq!(
        (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| RosterEdit::Account(CapitolChange::Placed).run(&owner, player, unit, sim_world)),
        None
    );
    assert_eq!(flags(), [false, true, false]);
    owner.0.lock().unwrap().tech_mut().fields_mut(settlement).is_allowed = false;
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
    assert_eq!(owner.0.lock().unwrap().player_by_handle(player).unwrap().saved.num_capitols, 1);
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
    map.rts.size = 2;
    world.install_map(map);
    let kind = crate::ids::ClassId::new(0);
    let mut class = crate::world::UnitClass::new();
    class.fields.is_tree = true;
    world.unit_classes_mut().insert(kind, class);
    let mut tree = Box::new(crate::world::Unit::new(false));
    tree.rts.object_kind = crate::units::kinds::ObjectKind::Unit;
    tree.unit.unit_class = Some(kind);
    let (_, handle) = world.units_mut().insert(tree, false);
    world.set_standalone_rate(2, 1.);
    assert_eq!(Removal::Forest.advance(&mut world, player, handle), None);
    let mut grid = crate::astar::cm::EeAStarCmRecord::new();
    grid.width = 2;
    grid.height = 2;
    crate::astar::pm::install_standalone(&mut world, grid);
    assert_eq!(Removal::Forest.advance(&mut world, player, handle), Some(RosterCall::Forest));
    world.class_mut(kind).unwrap().fields.is_tree = false;
    assert_eq!(Removal::Forest.advance(&mut world, player, handle), None);
}

#[test]
fn removal_rechecks_the_live_complex_and_class_after_membership_callbacks() {
    use crate::ids::ClassId;
    use crate::world::{Unit, UnitClass};
    let mut world = crate::World::new();
    let mut owner = Box::new(crate::world::Player::new());
    owner.saved.population_count = 9;
    owner.fields.num_heroes = 1;
    owner.fields.num_teleporters = 1;
    let player = world.register_unplaced_player(owner);
    let mut class = UnitClass::new();
    class.fields.category = EEUnitCategory::kUnitCategoryLandCitizen;
    class.fields.weight = 3;
    let kind = ClassId::new(0);
    world.unit_classes_mut().insert(kind, class);
    let [(id, unit), (replacement, other)] = [(); 2].map(|_| {
        let mut u = Box::new(Unit::new(true));
        u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        u.unit.unit_class = Some(kind);
        let (id, handle) = world.units_mut().insert(u, false);
        world.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);
        (id, handle)
    });
    assert_eq!(Removal::Population { swapped: true }.advance(&mut world, player, unit), Some(RosterCall::Town(unit)));
    world.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(replacement);
    assert_eq!(Removal::Herd.advance(&mut world, player, unit), Some(RosterCall::Herd(other)));
    let class = &mut world.class_mut(kind).unwrap().fields;
    class.ai_kind = AiKind::HERO;
    class.unit_type = known::unit::B_TELEPORTER;
    assert_eq!(Removal::Counts.advance(&mut world, player, unit), Some(RosterCall::Account { site: None }));
    let pl = world.player_by_handle(player).unwrap();
    assert_eq!(pl.saved.population_count, 6);
    assert_eq!((pl.fields.num_heroes, pl.fields.num_teleporters), (0, 0));
}

#[test]
fn newborn_placement_requires_an_active_map_and_an_installed_roster() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let player = world.register_unplaced_player(Box::new(crate::world::Player::new()));
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let u = world.units_mut().get_mut(id).unwrap();
    u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    u.unit.complex_unit = Some(id);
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
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let u = world.units_mut().get_mut(id).unwrap();
    u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    u.unit.complex_unit = Some(id);
    u.complex.is_foundation = true;
    assert_eq!(note_placement(UnitStep::for_tick(&mut world, unit), Some(player)), Some((Some(unit), true)));

    world.units_mut().get_mut(id).unwrap().complex.is_foundation = false;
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
    class.fields.ai_kind = AiKind::HERO;
    class.fields.unit_type = known::unit::B_TELEPORTER;
    class.fields.category = EEUnitCategory::kUnitCategoryGate;
    let id = crate::ids::ClassId::new(3);
    world.unit_classes_mut().insert(id, class);
    let (key, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let row = world.units_mut().get_mut(key).unwrap();
    row.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    row.unit.complex_unit = Some(key);
    row.unit.unit_class = Some(id);
    row.complex.is_foundation = true;
    assert_eq!(note_placement(UnitStep::for_tick(&mut world, handle), Some(player)), None);
    let mut header = FakeWorld::default();
    header.fields.game_screen_active = true;
    GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
    assert_eq!(note_placement(UnitStep::for_tick(&mut world, handle), Some(player)), Some((Some(handle), true)));
    let f = &world.player_by_handle(player).unwrap().fields;
    assert_eq!((f.num_heroes, f.num_teleporters), (1, 1));
    assert_eq!(WallUpdate::Placed.timing(&world, handle), None);
    world.units_mut().get_mut(key).unwrap().complex.is_foundation = false;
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
    definition.fields.unit_type = known::unit::B_CAPITOL;
    definition.fields.category = EEUnitCategory::kUnitCategoryBuilding;
    definition.fields.is_vital = true;
    world.unit_classes_mut().insert(class, definition);
    for first in [true, false] {
        let mut unit = Box::new(Unit::new(true));
        unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        unit.unit.unit_class = Some(class);
        let (_, handle) = world.units_mut().insert(unit, true);
        let result = register_completion(&mut UnitStep::for_tick(&mut world, handle), Some(player), None);
        assert!(matches!(result, Break((known::unit::B_CAPITOL, camouflage)) if camouflage == first));
    }
    assert_eq!(world.player_by_handle(player).unwrap().saved.num_vital_buildings, 2);
}

#[test]
fn stranded_cleanup_queues_before_release_and_resumes_at_the_previous_live_slot() {
    let mut world = crate::World::new();
    let mut pl = Box::new(crate::world::Player::new());
    pl.lists = Some(Box::default());
    let player = world.register_unplaced_player(pl);
    let mut insert = || world.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
    let (_, first) = insert();
    let (_, last) = insert();
    let (key, other) = insert();
    world.units_mut().add_holder(key);
    let list = &mut world.player_by_handle_mut(player).unwrap().lists.as_deref_mut().unwrap().stranded;
    list.extend([first, last]);
    let mut cleanup = StrandedCleanup::new(player);
    assert!(matches!(cleanup.advance(&mut world), Some(StrandedAction::Kill(target)) if target.handle == last));
    assert!(!world.units().get_by_handle(last).unwrap().rts.is_queued_for_delete);
    let Some(StrandedAction::Release(release)) = cleanup.advance(&mut world) else { panic!("last reference") };
    assert_eq!(release.unit, Some(last));
    assert!(world.units().get_by_handle(last).unwrap().rts.is_queued_for_delete);
    let lists = world.player_by_handle_mut(player).unwrap().lists.as_deref_mut().unwrap();
    assert_eq!(lists.killed, [last]);
    // During destruction the first slot changes and an entry is appended.
    lists.stranded[0] = other;
    lists.stranded.push(first);
    assert!(matches!(cleanup.advance(&mut world), Some(StrandedAction::Kill(target)) if target.handle == other));
    assert!(cleanup.advance(&mut world).is_none());
    assert_eq!(world.units().holders(key), Some(1));
    let lists = world.player_by_handle(player).unwrap().lists.as_deref().unwrap();
    assert_eq!(lists.killed, [last, other]);
    assert!(lists.stranded.is_empty());
}
