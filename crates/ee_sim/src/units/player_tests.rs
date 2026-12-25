use super::*;
use crate::game_ids::EEImprovementKind::*;
use crate::game_ids::ResourceType;
use crate::ids::TechnologyId;
use crate::units::player_stats::Statistic;
use std::cell::RefCell;
use std::rc::Rc;

type NodeRow = (i32, bool, i64, i32, i32, i32, bool, Vec<i32>, [i32; 7]);
type ClassRow = (ClassId, i32, i64, i32, bool, bool, bool);
type UpgradeRow = (i64, [i32; 13], [i32; 13], i32, bool);

/// A player's world: tech nodes by id (their node data and costs by resource), unit classes, upgrades (level, cost
/// per improvement), the resources the takes and adds change, and the calls made.
#[derive(Default)]
struct World {
    /// id -> (makes unit, unit class, cost resource, required statistic, required value, available,
    /// unit classes, costs [7])
    nodes: Vec<NodeRow>,
    /// type -> (tech, weight, population, teleporter, hero, improvements)
    classes: Vec<ClassRow>,
    /// type -> (level per improvement, cost per improvement, total cost, can upgrade)
    upgrades: Vec<UpgradeRow>,
    scale: i32,
    metallurgy: bool,
    iron_after_gold_debit: Option<i32>,
    extra: i32,
    limit: i32,
    limit_checks: usize,
    hero_checks: Vec<(bool, bool)>,
    heroes: i32,
    scenario: bool,
    local: bool,
    points_max: i32,
    max_level: i32,
    step: f32,
    factor: f32,
    saved: Rc<RefCell<EeUnitsPlayerSaved>>,
    log: Vec<String>,
}

impl World {
    fn node_at(&self, ptr: Option<crate::ids::TechNodeId>) -> &NodeRow {
        &self.nodes[crate::ids::TechNodeId::tag(ptr) as usize - 1]
    }
    fn upgrade(&self, t: i64) -> Option<&UpgradeRow> {
        self.upgrades.iter().find(|u| u.0 == t)
    }
}

/// The node with this place in the test world's table, counted from 1.
fn tree_node(place: u64) -> Option<crate::ids::TechNodeId> {
    crate::ids::TechNodeId::tagged(place)
}

impl PlayerHost for World {
    fn population_limit(&mut self) -> i32 {
        self.limit_checks += 1;
        self.limit
    }
    fn extra_population(&mut self, _: ClassId) -> i32 {
        self.extra
    }
    fn hero_count(&mut self, living: bool, orders: bool) -> i32 {
        self.hero_checks.push((living, orders));
        self.heroes
    }
    fn can_afford(&mut self, _: Option<crate::ids::TechNodeId>, _: ClassId, _: i32) -> bool {
        self.log.push("can afford".into());
        true
    }

    fn local(&self) -> bool {
        self.local
    }
    fn class(&mut self, t: ClassId) -> Option<Class> {
        let c = self.classes.iter().find(|c| c.0 == t)?;
        Some(Class {
            handle: crate::ids::UnitClassHandle::from_u64(t.raw().into()),
            tech: Some(TechnologyId::new(c.1)),
            weight: c.2,
            population: c.3,
            teleporter: c.4,
            hero: c.5,
            improvements: c.6,
        })
    }
    fn improvement(&mut self, order: Order) -> Option<Improvement> {
        let u = self.upgrade(order.unit_type.raw().into())?;
        Some(Improvement {
            can_upgrade: u.4,
            cost: u.2[order.kind as usize],
            total: u.3,
            level: u.1[order.kind as usize],
            max_level: self.max_level,
            points_max: self.points_max,
            step: if order.kind == kImprovementRepair { 0. } else { self.step },
            factor: self.factor,
        })
    }
    fn level(&mut self, order: Order) -> Option<i32> {
        Some(self.upgrade(order.unit_type.raw().into())?.1[order.kind as usize])
    }
    fn queued_cost(&mut self, order: Order) -> i32 {
        self.upgrade(order.unit_type.raw().into()).map_or(0, |u| u.2[order.kind as usize])
    }
    fn pay_upgrade(&mut self, _: &dyn crate::world::game_hooks::GameWorld, order: Order) {
        self.log.push(format!("pay improvement {:?}", order.words()));
    }
    fn improvement_time(&mut self, _: EEImprovementKind, second: bool) -> i32 {
        if second {
            2000
        } else {
            1000
        }
    }

    fn refresh_group(&mut self) {
        self.log.push("jit".into());
    }
    fn is_scenario_game(&self) -> bool {
        self.scenario
    }

    fn node(&mut self, tech: TechnologyId) -> Option<crate::ids::TechNodeId> {
        self.nodes.iter().position(|n| n.0 == tech.raw()).and_then(|p| tree_node(p as u64 + 1))
    }
    fn node_info(&mut self, node: Option<crate::ids::TechNodeId>) -> Node {
        let n = self.node_at(node);
        Node {
            makes_unit: n.1,
            unit_class: ClassId::from_record(n.2 as i32),
            cost_resource: ResourceType::new(n.3),
            required_statistic: Statistic::from_number(n.4),
            required_value: n.5,
            kind: Some(EETechKind::kTechKindNone),
            has_producer: !n.7.is_empty(),
        }
    }
    fn available(&mut self, node: Option<crate::ids::TechNodeId>) -> bool {
        self.node_at(node).6
    }
    fn cost(&mut self, node: Option<crate::ids::TechNodeId>, resource: ResourceType, _: Option<ClassId>) -> i32 {
        self.log.push(format!("cost {} {}", self.node_at(node).0, resource.raw()));
        self.node_at(node).8[resource.index()]
    }
    fn scale_cost(&mut self, cost: i32) -> i32 {
        cost * self.scale
    }
    fn civ_power(&mut self, power: crate::ids::CivPower) -> bool {
        assert_eq!(power, ee_data::known::civ_power::METALLURGY);
        self.metallurgy
    }
    fn take(&mut self, resource: ResourceType, amount: i32) {
        self.saved.borrow_mut().resource_caps[resource.index()] -= amount;
        if resource == ResourceType::GOLD {
            if let Some(iron) = self.iron_after_gold_debit.take() {
                self.saved.borrow_mut().resource_caps[ResourceType::IRON.index()] = iron;
            }
        }
        self.log.push(format!("take {} {amount}", resource.raw()));
    }
    fn add(&mut self, resource: ResourceType, amount: i32) {
        self.saved.borrow_mut().resource_caps[resource.index()] += amount;
        self.log.push(format!("add {} {amount}", resource.raw()));
    }
    fn lower_stat(&mut self, series: Statistic, value: i32) {
        self.log.push(format!("lower {} {value}", series.index()));
    }
}

struct Run {
    w: World,
    fields: Box<EeUnitsPlayerFields>,
    stats: Box<EeUnitsPlayerStats>,
}

impl Run {
    fn new(w: World) -> Self {
        let mut fields = Box::new(EeUnitsPlayerFields::default());
        reset_fields(&mut fields, 3, 5);
        Run { w, fields, stats: Box::default() }
    }
    fn caps(&mut self, caps: [i32; 7]) -> &mut Self {
        self.w.saved.borrow_mut().resource_caps = caps;
        self
    }
    fn p<R>(&mut self, body: impl FnOnce(&mut Player<World>) -> R) -> R {
        let saved = Rc::clone(&self.w.saved);
        let fields = Rc::new(RefCell::new(std::mem::take(&mut *self.fields)));
        let res = body(&mut Player {
            h: &mut self.w,
            backing: PlayerBacking::Test { saved, fields: Rc::clone(&fields), stats: Some(&self.stats) },
        });
        *self.fields = fields.take();
        res
    }
}

fn node(id: i32, costs: [i32; 7]) -> NodeRow {
    (id, false, 0, 0, 0, 0, true, vec![], costs)
}

#[test]
fn reset_sets_the_members_and_leaves_the_queue() {
    let mut f = EeUnitsPlayerFields { num_heroes: 9, damage_from: [4; 17], instant_build: true, ..Default::default() };
    f.queued.map.insert(ClassId::new(7), (1.5, vec![kImprovementArrowArmor]));
    reset_fields(&mut f, 7, 8);
    assert_eq!((f.conversion_factor, f.tribute_fee, f.hero_limit, f.num_heroes), (1.0, 0.4, 1, 0));
    assert_eq!((f.max_starting_citizens, f.mining_limit, f.hack_unit_class), (7, 8, None));
    assert_eq!(f.damage_from, [0; 17]);
    assert!(!f.instant_build && f.queued.map.contains_key(&ClassId::new(7)));
}

#[test]
fn the_scaled_cost_adds_its_epsilon_and_truncates_and_metallurgy_pools_iron_and_gold() {
    let mut r = Run::new(World { nodes: vec![node(1000, [0, 0, 10, 0, 0, 50, 50])], scale: 1, ..Default::default() });
    r.caps([0, 0, 15, 0, 0, 30, 80]);
    // food 10 * 1.5 = 15 (+ 0.0001: 15); gold 75 > 30
    assert!(!r.p(|p| p.can_afford_scaled(tree_node(1), None, 1.5, 1)));
    // the costs asked in order, stopping at the gold
    assert_eq!(r.w.log, ["cost 1000 2", "cost 1000 3", "cost 1000 4", "cost 1000 5"]);
    r.w.metallurgy = true;
    r.w.log.clear();
    // gold short: iron 75 and gold 75 against 30 + 80 = 110 < 150, still short
    assert!(!r.p(|p| p.can_afford_scaled(tree_node(1), None, 1.5, 1)));
    assert_eq!(r.w.log[4..], ["cost 1000 6", "cost 1000 5"]);
    r.caps([0, 0, 15, 0, 0, 30, 130]);
    assert!(r.p(|p| p.can_afford_scaled(tree_node(1), None, 1.5, 1)));
    // a count multiplies each scaled cost
    assert!(!r.p(|p| p.can_afford_scaled(tree_node(1), None, 1.0, 2)));
    assert_eq!(trunc_long(f32::NAN), i32::MIN);
    assert_eq!(trunc_long(-2.9), -2);
}

#[test]
fn a_single_resource_needs_the_required_statistic() {
    let mut n = node(1001, [0, 0, 40, 40, 0, 0, 0]);
    n.3 = 2;
    n.4 = 0x18;
    n.5 = 3;
    let mut r = Run::new(World { nodes: vec![n], scale: 1, ..Default::default() });
    r.caps([0, 0, 50, 0, 0, 0, 0]);
    // food covers its 40, but the statistic is 0 < 3
    assert!(!r.p(|p| p.can_afford_single(tree_node(1), None, 1)));
    r.stats.set(Statistic::TilesExplored, 3, 1, crate::units::player_stats::Recording::On);
    assert!(r.p(|p| p.can_afford_single(tree_node(1), None, 1)));
    // CanAfford: all resources (wood 40 > 0) fail, the single one holds
    assert!(r.p(|p| p.can_afford(tree_node(1), None, 1)));
    // no required value: never
    r.w.nodes[0].5 = 0;
    assert!(!r.p(|p| p.can_afford_single(tree_node(1), None, 1)));
}

#[test]
fn pay_takes_the_single_resource_and_lowers_the_statistic() {
    let sim_world = &mut crate::World::new();
    let mut n = node(1001, [0, 0, 40, 40, 0, 0, 0]);
    n.3 = 2;
    n.4 = 0x18;
    n.5 = 3;
    let mut r = Run::new(World { nodes: vec![n], scale: 1, ..Default::default() });
    r.caps([0, 0, 50, 0, 0, 0, 0]);
    r.stats.set(Statistic::TilesExplored, 3, 1, crate::units::player_stats::Recording::On);
    r.p(|p| p.pay(tree_node(1), None, 0.5, sim_world));
    assert_eq!(r.w.saved.borrow().resource_caps[2], 30);
    assert!(r.w.log.contains(&"lower 24 3".to_string()));
}

#[test]
fn pay_takes_every_resource_or_nothing_past_a_short_one_and_metallurgy_covers_gold_with_iron() {
    let sim_world = &mut crate::World::new();
    let mut r = Run::new(World { nodes: vec![node(1002, [0, 0, 10, 20, 0, 30, 0])], scale: 1, ..Default::default() });
    r.caps([0, 0, 100, 100, 0, 100, 100]);
    r.p(|p| p.pay(tree_node(1), None, 1.0, sim_world));
    assert_eq!(r.w.saved.borrow().resource_caps, [0, 0, 90, 80, 0, 70, 100]);
    // gold short (30 > 20): with metallurgy, gold 20 and iron 10
    r.caps([0, 0, 100, 100, 0, 20, 100]);
    r.w.metallurgy = true;
    r.p(|p| p.pay(tree_node(1), None, 1.0, sim_world));
    assert_eq!(r.w.saved.borrow().resource_caps, [0, 0, 90, 80, 0, 0, 90]);
    // wood short: nothing taken
    r.caps([0, 0, 100, 10, 0, 100, 100]);
    r.p(|p| p.pay(tree_node(1), None, 1.0, sim_world));
    assert_eq!(r.w.saved.borrow().resource_caps, [0, 0, 100, 10, 0, 100, 100]);
}

#[test]
fn can_produce_checks_population_teleporter_heroes_cost_and_a_producer() {
    let mut n = node(1003, [0; 7]);
    n.1 = true;
    n.2 = 40;
    n.7 = vec![1];
    let mut r = Run::new(World {
        nodes: vec![n],
        classes: vec![(ClassId::new(40), 1003, 1, 2, false, true, false)],
        scale: 1,
        limit: 10,
        heroes: 1,
        ..Default::default()
    });
    r.w.saved.borrow_mut().population_count = 9;
    // 2 + 9 > 0 + 10, and 9 == 10 - 1 but 11 > 10: over the limit
    let mut reason = None;
    assert_eq!(r.p(|p| p.approved_production((Some(TechnologyId::new(1003)), None, 1), false, 3, &mut reason)), None);
    assert_eq!(reason.take(), Some(Rejection::Population));
    assert_eq!(r.w.limit_checks, 3);
    assert!(r.w.hero_checks.is_empty());
    r.w.extra = 1;
    // the hero limit (1 hero of 1)
    r.w.log.clear();
    assert_eq!(r.p(|p| p.approved_production((Some(TechnologyId::new(1003)), None, 1), false, 3, &mut reason)), None);
    assert_eq!(reason.take(), Some(Rejection::HeroLimit));
    assert_eq!(r.w.limit_checks, 4);
    assert_eq!(r.p(|p| p.approved_production((Some(TechnologyId::new(1003)), None, 1), true, 1, &mut None)), None);
    assert_eq!(r.p(|p| p.approved_production((Some(TechnologyId::new(1003)), None, 1), true, 2, &mut None)), None);
    assert_eq!(r.w.hero_checks, [(true, true), (false, true), (true, false)]);
    assert!(r.w.log.is_empty());
    // no wonder mode: no hero test; the cost asked through the virtual CanAfford
    r.w.log.clear();
    assert_eq!(
        r.p(|p| p.approved_production((Some(TechnologyId::new(1003)), None, 1), true, 0, &mut reason)),
        Some(Approved { kind: Some(EETechKind::kTechKindNone) })
    );
    assert_eq!(r.w.log, ["can afford"]);
    // a scenario game ignores the hero limit
    r.w.scenario = true;
    assert_eq!(
        r.p(|p| p.approved_production((Some(TechnologyId::new(1003)), None, 1), false, 3, &mut None)),
        Some(Approved { kind: Some(EETechKind::kTechKindNone) })
    );
    r.w.scenario = false;
    assert_eq!(r.p(|p| p.approved_production((Some(TechnologyId::new(1003)), None, 1), false, 3, &mut None)), None);
    // the teleporter: one
    r.w.classes[0].4 = true;
    r.fields.num_teleporters = 1;
    assert_eq!(r.p(|p| p.approved_production((Some(TechnologyId::new(1003)), None, 1), false, 3, &mut None)), None);
    // an unavailable node or one without a unit class: no
    r.w.nodes[0].6 = false;
    assert_eq!(r.p(|p| p.approved_production((Some(TechnologyId::new(1003)), None, 1), false, 3, &mut None)), None);
    r.w.nodes[0].6 = true;
    r.w.nodes[0].1 = false;
    // The listed producer has no class record. Presence alone suffices.
    assert_eq!(
        r.p(|p| p.approved_production((Some(TechnologyId::new(1003)), None, 1), false, 3, &mut None)),
        Some(Approved { kind: Some(EETechKind::kTechKindNone) })
    );
    r.w.nodes[0].7.clear();
    assert_eq!(r.p(|p| p.approved_production((Some(TechnologyId::new(1003)), None, 1), false, 3, &mut None)), None);
}

#[test]
fn production_preserves_the_kind_for_the_computer_filter() {
    let mut policy = World::default();
    for kind in [Some(EETechKind::kTechKindNone), Some(EETechKind::kTechKindCalamity), None] {
        let info = Node { kind, has_producer: true, ..Default::default() };
        let candidate = Candidate::new(tree_node(1), info, None, &Default::default(), &Default::default());
        assert_eq!(candidate.check(&mut policy, None, 0, &mut None), Some(Approved { kind }));
    }
}

/// The type `improving`'s class and upgrade are of.
const TYPE: ClassId = ClassId::new(40);

fn order(kind: EEImprovementKind) -> Order {
    Order { unit_type: TYPE, kind }
}

fn improving() -> Run {
    let mut levels = [0; 13];
    levels[3] = 1;
    let mut costs = [0; 13];
    costs[3] = 2;
    costs[4] = 3;
    Run::new(World {
        nodes: vec![node(1004, [0, 0, 100, 0, 0, 0, 0])],
        classes: vec![(ClassId::new(40), 1004, 1, 1, false, false, true)],
        upgrades: vec![(40, levels, costs, 1, true)],
        scale: 1,
        points_max: 10,
        max_level: 3,
        step: 0.5,
        factor: 0.5,
        ..Default::default()
    })
}

#[test]
fn the_level_counts_the_queue_and_can_buy_counts_its_points_and_cost() {
    let mut r = improving();
    r.fields.queued.map.insert(TYPE, (0.0, vec![kImprovementGunArmor, kImprovementLaserArmor, kImprovementGunArmor]));
    assert_eq!(r.p(|p| p.level(order(kImprovementGunArmor))), 3);
    assert_eq!(r.p(|p| p.count_queued(order(kImprovementGunArmor))), 1);
    assert_eq!(r.p(|p| p.level(Order { unit_type: ClassId::new(41), kind: kImprovementGunArmor })), -1);
    // points: 2 (its own) + 1 + 2 + 3 + 2 = 10 > 10 is false: 10 <= 10; the level 3 <= 3; the cost 100 * 3 * 0.5
    r.caps([0, 0, 149, 0, 0, 0, 0]);
    let mut reason = None;
    assert!(!r.p(|p| p.can_buy(order(kImprovementGunArmor), &mut reason)));
    assert_eq!(reason.take(), Some(Rejection::Construction));
    r.caps([0, 0, 150, 0, 0, 0, 0]);
    assert!(r.p(|p| p.can_buy(order(kImprovementGunArmor), &mut reason)));
    // one more queued: 12 points, the maximum
    r.fields.queued.map.get_mut(&TYPE).unwrap().1.push(kImprovementGunArmor);
    assert!(!r.p(|p| p.can_buy(order(kImprovementGunArmor), &mut reason)));
    assert_eq!(reason.take(), Some(Rejection::Improvements));
    assert!(r.p(|p| p.is_improvement_maxed(order(kImprovementGunArmor))));
    // CanImprove ignores the queue; improvement 12 has no step
    assert!(r.p(|p| p.can_improve(order(kImprovementGunArmor))));
    assert!(!r.p(|p| p.can_improve(order(kImprovementRepair))));
}

#[test]
fn queue_pays_unless_paid_and_remove_refunds_and_stops_the_running_one() {
    let sim_world = &mut crate::World::new();
    let mut r = improving();
    r.caps([0, 0, 1000, 0, 0, 0, 0]);
    let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new()));
    r.p(|p| p.queue_improvement(order(kImprovementGunArmor), false, Some(&owner), sim_world));
    r.p(|p| p.queue_improvement(order(kImprovementLaserArmor), true, None, sim_world));
    assert_eq!(r.fields.queued.map[&TYPE].1, vec![kImprovementLaserArmor, kImprovementGunArmor]);
    assert_eq!(r.w.log.iter().filter(|l| l.starts_with("pay improvement")).count(), 1);
    r.fields.queued.map.get_mut(&TYPE).unwrap().0 = 5.0;
    // not the running one: 4 is running, so 4 is not found past it
    r.p(|p| p.remove_queued(&owner, order(kImprovementLaserArmor), true, sim_world));
    assert_eq!(r.fields.queued.map[&TYPE].1, vec![kImprovementLaserArmor, kImprovementGunArmor]);
    r.w.log.clear();
    r.p(|p| p.remove_queued(&owner, order(kImprovementLaserArmor), false, sim_world));
    assert_eq!(r.fields.queued.map[&TYPE], (0.0, vec![kImprovementGunArmor]));
    // the refund at the level after the removal: improvement 4's is 0 (none queued now), so nothing
    assert_eq!(r.w.log.iter().filter(|l| l.starts_with("add 2")).collect::<Vec<_>>(), ["add 2 0"]);
    r.p(|p| p.remove_queued(&owner, order(kImprovementGunArmor), false, sim_world));
    assert!(r.fields.queued.map.is_empty());
}

#[test]
fn advance_starts_the_first_improvement_for_its_level_and_reports_an_empty_queue() {
    let sim_world = &mut crate::World::new();
    let mut r = improving();
    r.w.local = true;
    r.fields.queued.map.insert(TYPE, (0.0, vec![kImprovementGunArmor]));
    assert!(!r.p(|p| p.advance(TYPE, sim_world)));
    // its level is 1: the first time
    assert_eq!(r.fields.queued.map[&TYPE].0, 1000.0);
    assert_eq!(r.w.log, ["jit"]);
    r.fields.instant_build = true;
    r.p(|p| p.advance(TYPE, sim_world));
    assert_eq!(r.fields.queued.map[&TYPE].0, 1.0);
    r.fields.queued.map.get_mut(&TYPE).unwrap().1.clear();
    assert!(r.p(|p| p.advance(TYPE, sim_world)));
    assert!(!r.p(|p| p.advance(ClassId::new(99), sim_world)));
}

#[test]
fn repair_keeps_already_paid_levels_and_progress_without_enough_resources_to_buy_again() {
    let sim_world = &mut crate::World::new();
    let mut r = improving();
    r.caps([0; 7]);
    let mut reason = None;
    assert!(!r.p(|p| p.can_buy(order(kImprovementGunArmor), &mut reason)));
    assert_eq!(reason, Some(Rejection::Construction));
    r.fields.queued.map.insert(TYPE, (7.0, vec![kImprovementGunArmor, kImprovementGunArmor, kImprovementGunArmor]));
    r.fields.queued.map.insert(ClassId::new(41), (0.0, vec![kImprovementGunArmor]));
    r.w.max_level = 2;
    r.p(|p| p.requeue(sim_world));
    // 40: the level may reach 2 (1 + 1 queued, then 2 <= 2), a third asks at 3 > 2; 41 has no class: erased
    assert_eq!(r.fields.queued.map.len(), 1);
    assert_eq!(r.fields.queued.map[&TYPE], (7.0, vec![kImprovementGunArmor, kImprovementGunArmor]));
    assert!(!r.w.log.iter().any(|l| l.starts_with("pay improvement")));
}

#[test]
fn pay_and_refund_improvement_at_the_queued_level() {
    let sim_world = &mut crate::World::new();
    let mut r = improving();
    r.caps([0, 0, 30, 0, 0, 0, 0]);
    // level 1 * 0.5: food 50; short: no cover outside gold and iron, so nothing taken for food
    r.p(|p| p.pay_improvement(order(kImprovementGunArmor), sim_world));
    assert_eq!(r.w.saved.borrow().resource_caps[2], 30);
    r.caps([0, 0, 60, 0, 0, 0, 0]);
    r.p(|p| p.pay_improvement(order(kImprovementGunArmor), sim_world));
    assert_eq!(r.w.saved.borrow().resource_caps[2], 10);
    r.p(|p| {
        p.refund_improvement(
            &crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new())),
            order(kImprovementGunArmor),
            0.5,
            sim_world,
        )
    });
    assert_eq!(r.w.saved.borrow().resource_caps[2], 35);
}

#[test]
fn events_that_are_not_in_the_file_are_an_error() {
    use crate::units::player_events::{load, EeUnitsPlayerEvents};
    let mut file = crate::units::save_prim::WordFile { words: vec![-1, 1, 2], at: 0 };
    let mut list = EeUnitsPlayerEvents::default();
    assert!(load(&mut list, &mut file).is_err());
    assert!(list.events.is_empty());
}

#[test]
fn the_list_io_reads_and_writes_until_a_failure() {
    use crate::units::save_prim::{Primitive, WordFile};
    let mut words = WordFile { words: vec![2, 7, 9], at: 0 };
    let mut list = vec![kImprovementAttack];
    assert_eq!(load_list(&mut list, &mut words), Ok(()));
    let loaded = [kImprovementAttack, kImprovementShockArmor, kImprovementHitPoints];
    assert_eq!(list, loaded);
    let mut short = WordFile { words: vec![-1, 4], at: 0 };
    assert_eq!(load_list(&mut list, &mut short), Err(ee_base::fs::Error::AlreadyOpen));
    assert_eq!(list[..3], loaded);
    assert_eq!(list[3..], [kImprovementLaserArmor]);
    // 13 and 16 name no improvement
    for unnamed in [13, 16] {
        let mut file = WordFile { words: vec![3, 2, unnamed, 15], at: 0 };
        list.clear();
        assert_eq!(load_list(&mut list, &mut file), Err(ee_base::fs::Error::Failed));
        assert_eq!((&list[..], file.at), (&[kImprovementArrowArmor][..], 3), "{unnamed}");
    }
    let mut out = WordFile::default();
    assert_eq!(save_list(&[kImprovementLaserArmor, kImprovementMissileArmor], &mut out), Ok(()));
    assert_eq!(out.words, [2, 4, 5]);
    struct Fails(usize);
    impl SaveIo for Fails {
        fn transfer(&mut self, field: Primitive<'_>) -> ee_base::fs::Result<()> {
            assert!(matches!(field, Primitive::WriteU32(_)));
            self.0 += 1;
            if self.0 == 2 {
                ee_base::fs::Error::check(5)
            } else {
                Ok(())
            }
        }
    }
    let mut fails = Fails(0);
    assert_eq!(
        save_list(&[kImprovementLaserArmor, kImprovementMissileArmor], &mut fails),
        Err(ee_base::fs::Error::AlreadyOpen)
    );
    assert_eq!(fails.0, 2);
}

#[test]
fn the_queue_ffi_erases_moves_and_reads() {
    let mut q = EeUnitsQueued::default();
    q.map.insert(ClassId::new(3), (2.5, vec![kImprovementHitPoints, kImprovementAttack]));
    assert_eq!(queued_timer(&q, ClassId::new(3)), 2.5);
    assert_eq!(queued_timer(&q, ClassId::new(4)), 0.0);
    assert_eq!(q.first_improvement(ClassId::new(3)), Some(kImprovementHitPoints));
    assert_eq!(q.first_improvement(ClassId::new(4)), None);
    q.move_improvements(ClassId::new(3), ClassId::new(8));
    assert_eq!(q.map.keys().copied().collect::<Vec<_>>(), [ClassId::new(8)]);
    let d = queued_digest(&q);
    q.erase(ClassId::new(8));
    assert!(q.map.is_empty());
    assert_ne!(d, queued_digest(&q));
}

#[test]
fn staged_handle_and_installed_slot_remain_distinct_during_reload() {
    let mut world = crate::World::new();
    let id = crate::ids::PlayerId::new(1).unwrap();
    let staged = world.register_unplaced_player(Box::new(crate::world::Player::new()));
    let slot = PlayerLookup::SlotOf(Some(staged));
    let handle = PlayerLookup::Handle(Some(staged));
    assert!(slot.get(&world).is_none());
    world.stage_player(id, staged);
    assert!(slot.get_mut(&mut world).is_none());
    handle.get_mut(&mut world).unwrap().rts.player_id = crate::ids::PlayerId::new(7).unwrap();
    assert!(slot.get(&world).is_none());
    assert_eq!(handle.get(&world).unwrap().raw_id(), 7);
    world.install_player_from_handle(id, staged);
    assert_eq!(slot.get(&world).unwrap().raw_id(), 7);
    slot.get_mut(&mut world).unwrap().rts.player_id = crate::ids::PlayerId::new(3).unwrap();
    assert_eq!(handle.get(&world).unwrap().raw_id(), 3);
}

#[test]
fn equal_metals_debit_gold_first_and_refresh_iron_after_the_callback() {
    let mut run = Run::new(World { iron_after_gold_debit: Some(12), ..World::default() });
    run.caps([0, 0, 0, 0, 0, 20, 20]);
    run.p(|p| {
        let metals = p.saved_ref(Metals::read);
        use super::payment::Ledger;
        let price = Price { node: None, unit_class: None };
        TestAccount { player: p, price }.take_gold_and_iron(30, metals);
    });
    assert_eq!(run.w.log, ["take 5 10", "take 6 12"]);
    assert_eq!(run.w.saved.borrow().resource_caps, [0, 0, 0, 0, 0, 10, 0]);
}

#[test]
fn player_handle_follows_installation_only_in_its_own_world() {
    use crate::world::game_hooks::TestOwner;
    use std::sync::Mutex;

    let mut world = crate::World::new();
    let slot = crate::ids::PlayerId::new(1).unwrap();
    let mut player = Box::new(crate::world::Player::new());
    player.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
    let handle = world.register_unplaced_player(player);
    world.stage_player(slot, handle);
    let session = TestOwner(Mutex::new(world));
    let other = TestOwner(Mutex::new(crate::World::new()));
    let mut refs = refs_of(&session, Some(handle)).unwrap();

    assert_eq!(refs.player_id(), 1);
    assert_eq!(refs_of(&other, Some(handle)).unwrap().player_id(), 0);
    with_ref(&refs, |p| {
        p.fields_mut(|f| f.num_heroes = 3);
        p.saved_mut(|s| s.resource_caps[2] = 19);
    });
    session.0.lock().unwrap().install_player_from_handle(slot, handle);
    with_ref(&refs, |p| {
        assert_eq!(p.num_heroes(true, true), 3);
        assert_eq!(p.num_heroes(false, true), 0);
        assert_eq!(p.fields_ref(|f| f.num_heroes), 3);
        assert_eq!(p.saved_ref(|s| s.resource_caps[2]), 19);
    });
}

#[test]
fn live_prices_use_class_costs_and_charge_the_required_statistic_once() {
    let mut world = crate::World::new();
    let tech = world.tech_mut();
    let tree = tech.new_tree();
    let node = tech.new_node(false);
    let data = tech.new_data();
    tech.fields_mut(node).tree = Some(tree);
    tech.fields_mut(node).data = Some(data);
    let data = tech.data_mut(data).unwrap();
    data.fields.cost_resource = 2;
    data.fields.required_statistic = 3;
    data.fields.required_statistic_value = 4;
    data.fields.costs = [0, 0, 90, 90, 90, 90, 90];
    data.classes.costs.push((ClassId::new(9), [0, 0, 20, 30, 40, 50, 60]));

    let mut pl = Box::new(crate::world::Player::new());
    pl.objects.technologies = Some(tree);
    pl.saved.resource_caps[2] = 35;
    pl.stats_store.set(Statistic::UnitsKilled, 7, 0, crate::units::player_stats::Recording::On);
    let player = world.register_unplaced_player(pl);
    use std::panic::Location;
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Session {
        world: std::sync::Mutex<crate::World>,
        reads: AtomicUsize,
        writes: AtomicUsize,
    }
    impl crate::world::game_hooks::GameWorld for Session {
        fn read(&self, _: &'static Location<'static>, f: &mut dyn FnMut(&crate::World)) {
            self.reads.fetch_add(1, Ordering::Relaxed);
            f(&self.world.try_lock().unwrap());
        }
        fn write(&self, _: &'static Location<'static>, f: &mut dyn FnMut(&mut crate::World)) {
            self.writes.fetch_add(1, Ordering::Relaxed);
            f(&mut self.world.try_lock().unwrap());
        }
    }
    let owner =
        Session { world: std::sync::Mutex::new(world), reads: AtomicUsize::new(0), writes: AtomicUsize::new(0) };
    let refs = refs_of(&owner, Some(player)).unwrap();
    let producer = Some(ClassId::new(9));
    with_ref(&refs, |p| {
        assert!(p.can_afford(Some(node), producer, 1));
        (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| p.pay(Some(node), producer, 0.5, sim_world));
        assert!(!p.can_afford_single(Some(node), producer, 1));
        // A failed reservation rechecks the current stock and statistic
        // inside the edit, without debiting either or opening a nested read.
        assert!(!(&owner as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| p.try_pay(
            Some(node),
            producer,
            sim_world
        )));
    });
    assert_eq!(owner.reads.into_inner(), 2);
    assert_eq!(owner.writes.into_inner(), 2);
    let world = owner.world.into_inner().unwrap();
    let p = world.player_by_handle(player).unwrap();
    assert_eq!(p.saved.resource_caps[2], 25);
    assert_eq!(p.stats_store.last(Statistic::UnitsKilled), 3);
}

#[test]
fn improvement_progress_reads_the_current_queue_and_upgrade() {
    let mut w = crate::World::new();
    let class = crate::ids::ClassId::new(2);
    w.unit_classes_mut().insert(class, crate::world::unit_class::UnitClass::new());
    let mut up = crate::world::UnitClassUpgrade::new(Some(class));
    up.levels[1] = 3;
    let upgrade = w.register_upgrade(up);
    let mut p = Box::new(crate::world::Player::new());
    p.objects.upgrades = vec![None, None, Some(upgrade)];
    p.fields
        .queued
        .map
        .insert(ClassId::new(2), (0., vec![kImprovementAttack, kImprovementArrowArmor, kImprovementAttack]));
    let player = w.register_unplaced_player(p);
    let order = Order { unit_type: class, kind: kImprovementAttack };
    assert_eq!(improvement::Progress(order).read(&w, Some(player)), Some((5, 1)));
    w.player_by_handle_mut(player).unwrap().objects.upgrades.clear();
    assert_eq!(improvement::Progress(order).read(&w, Some(player)), None);
    let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(w));
    assert!(matches!(
        (&owner as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| PlayerEdit::run(
            &owner,
            player,
            |edit| edit.advance(class),
            sim_world
        )),
        improvement::Advance::Missing
    ));
}

#[test]
fn only_purchase_compares_wrapped_improvement_points_as_unsigned() {
    let offer = Offer {
        class: crate::ids::UnitClassHandle::fixture(17),
        tech: TechnologyId::new(1),
        level: 1,
        points: i32::MAX,
        improvement: Improvement {
            can_upgrade: true,
            cost: 1,
            total: i32::MAX,
            level: 1,
            max_level: 1,
            points_max: 50,
            step: 1.,
            factor: 1.,
        },
    };
    assert!(offer.can_improve());
    assert!(!offer.maxed());
    assert!(matches!(offer.can_buy(|_, _| panic!("must reject before pricing")), Err(Rejection::Improvements)));
}

#[test]
fn granting_technology_rechecks_construction_after_enabling_the_original_class() {
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, WorldView};
    let mut world = crate::World::new();
    let mut header = FakeWorld::default();
    header.rts.num_players = 2;
    GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
    let mut p = Box::new(crate::world::Player::new());
    p.objects.technologies = Some(world.tech_mut().create_player_tree());
    let player = world.register_unplaced_player(p);
    let mut class = crate::world::UnitClass::new();
    class.fields.technology = Some(TechnologyId::new(1025));
    let class_id = crate::ids::ClassId::new(3);
    world.unit_classes_mut().insert(class_id, class);
    let (key, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let unit = world.units_mut().get_mut(key).unwrap();
    unit.unit.unit_class = Some(class_id);
    unit.unit.complex_unit = Some(key);
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    unit.complex.is_built = false;
    let source = crate::units::unit_queries::UnitQueries { unit: handle, class: None };
    let mut grant = UnitGrant::Begin;
    assert!(
        matches!(grant.next(source.resolve(&world), player), Some((_, GrantAction::Enable(id))) if id.raw() == 1025)
    );
    let unit = world.units_mut().get_mut(key).unwrap();
    unit.unit.unit_class = None;
    unit.complex.is_built = true;
    assert!(
        matches!(grant.next(source.resolve(&world), player), Some((_, GrantAction::Research(id))) if id.raw() == 1025)
    );
    assert!(grant.next(source.resolve(&world), player).is_none());
}

#[test]
fn installed_grants_wait_for_admission_and_respect_empty_publication() {
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, WorldView};
    let header = FakeWorld::default();
    let mut world = crate::World::new();
    let slot = crate::ids::PlayerId::new(7).unwrap();
    let mut p = Box::new(crate::world::Player::new());
    p.rts.player_id = slot;
    p.objects.technologies = Some(world.tech_mut().create_player_tree());
    let player = world.name_player(&mut p);
    world.set_player(slot, p);
    let mut class = crate::world::UnitClass::new();
    class.fields.technology = Some(TechnologyId::new(1025));
    let class_id = crate::ids::ClassId::new(3);
    world.unit_classes_mut().insert(class_id, class);
    let (key, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let unit = world.units_mut().get_mut(key).unwrap();
    unit.rts.player = Some(slot);
    unit.unit.unit_class = Some(class_id);
    unit.unit.complex_unit = Some(key);
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    unit.complex.is_built = true;
    let source = crate::units::unit_queries::UnitQueries { unit: handle, class: None };
    let research = |w: &crate::World| {
        let mut grant = UnitGrant::Begin;
        assert!(
            matches!(grant.next(source.resolve(w), player), Some((_, GrantAction::Enable(id))) if id.raw() == 1025)
        );
        matches!(grant.next(source.resolve(w), player), Some((_, GrantAction::Research(id))) if id.raw() == 1025)
    };
    assert!(!research(&world));
    world.set_standalone_rate(2, 1.);
    assert!(research(&world));
    world.units_mut().get_mut(key).unwrap().complex.is_built = false;
    assert!(!research(&world));
    world.units_mut().get_mut(key).unwrap().complex.is_built = true;
    GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
    assert!(!research(&world));
}

#[test]
fn live_cancellation_and_queue_repair_each_publish_once() {
    use crate::world::game_hooks::GameWorld;
    use std::panic::Location;
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Mutex,
    };
    struct Session {
        world: Mutex<crate::World>,
        writes: AtomicUsize,
    }
    impl GameWorld for Session {
        fn read(&self, _: &'static Location<'static>, _: &mut dyn FnMut(&crate::World)) {
            panic!("queue decisions must share the edit")
        }
        fn write(&self, _: &'static Location<'static>, apply: &mut dyn FnMut(&mut crate::World)) {
            self.writes.fetch_add(1, Ordering::Relaxed);
            apply(&mut self.world.try_lock().unwrap());
        }
    }
    let mut world = crate::World::new();
    let mut pl = Box::new(crate::world::Player::new());
    pl.fields
        .queued
        .map
        .insert(ClassId::new(2), (3., vec![kImprovementAttack, kImprovementAttack, kImprovementArrowArmor]));
    pl.fields.queued.map.insert(ClassId::new(3), (7., vec![kImprovementMissileArmor]));
    let player = world.register_unplaced_player(pl);
    let owner = Session { world: Mutex::new(world), writes: AtomicUsize::new(0) };
    let order = Order { unit_type: ClassId::new(2), kind: kImprovementAttack };
    let current = || owner.world.lock().unwrap().player_by_handle(player).unwrap().fields.queued.map.clone();
    let refs = refs_of(&owner, Some(player)).unwrap();
    with_ref(&refs, |p| {
        (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| p.remove_queued(&owner, order, true, sim_world));
        assert_eq!(current()[&order.unit_type], (3., vec![kImprovementAttack, kImprovementArrowArmor]));
        (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| p.remove_queued(&owner, order, false, sim_world));
        assert_eq!(current()[&order.unit_type], (0., vec![kImprovementArrowArmor]));
        // A prepaid order still checks availability before touching the queue.
        (&owner as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            p.queue_improvement(Order { kind: kImprovementMissileArmor, ..order }, true, None, sim_world)
        });
        assert_eq!(current()[&order.unit_type], (0., vec![kImprovementArrowArmor]));
        // A missing sight upgrade must return before invoking any callbacks.
        (&owner as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            p.apply_improvement(&owner, Order { kind: kImprovementRange, ..order }, false, sim_world)
        });
        // Neither class exists in the newly loaded database.
        (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| PlayerEdit::run(&owner, player, |edit| edit.requeue(), sim_world));
        assert!(current().is_empty());
    });
    assert_eq!(owner.writes.load(Ordering::Relaxed), 5);
}
