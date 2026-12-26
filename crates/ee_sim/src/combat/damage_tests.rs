use super::*;
use crate::combat::query_views::{Field, FixtureReads, QueryReads, ReadKey};
use crate::combat::reads::Link;
use crate::combat::reads::QueryHost;
use crate::combat::EeCombatDamageOut;
use crate::game_ids::ResourceType;
use crate::ids::FamilyId;
use crate::ids::PlayerHandle;
use crate::unit_ids::Domains;
use ee_base::math::types::GeTransformation;
use ee_data::known;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Event {
    Factors,
    Elevation,
    Weapon,
    Immunity,
    Hit,
    React,
    Experience,
    Food,
    Damage,
    Area,
    EndHit,
}

const UNIT: Option<UnitHandle> = Some(UnitHandle::fixture(0x100));
const TARGET: Option<UnitHandle> = Some(UnitHandle::fixture(0x200));
const OTHER: Option<UnitHandle> = Some(UnitHandle::fixture(0x300));
const PLAYER: Option<PlayerHandle> = Some(PlayerHandle::fixture(0x9000));
const ENEMY: Option<PlayerHandle> = Some(PlayerHandle::fixture(0x9100));

/// A world of plain values: reads by (code, object), handles by (code, object), the C++'s damage part (to-hit 1,
/// the weapon factor 1, armour `armor`, minimum 1), each tile's unit list, every operation logged; a hit takes its
/// amount off the reads' hit points.
struct World {
    reads: BTreeMap<(Field, u64), u32>,
    links: BTreeMap<(Link, Option<UnitHandle>), Option<UnitHandle>>,
    players: BTreeMap<Option<UnitHandle>, Option<PlayerHandle>>,
    class: HitClass,
    armor: f32,
    elevation: f32,
    tiles: BTreeMap<(i32, i32), Vec<UnitHandle>>,
    effect: bool,
    log: Vec<(Event, Option<UnitHandle>, Option<UnitHandle>, i32)>,
    records: Vec<EeCombatDamageIn>,
    victims: Vec<UnitHandle>,
}

impl World {
    fn new() -> World {
        let mut w = World {
            reads: BTreeMap::new(),
            links: BTreeMap::new(),
            players: BTreeMap::new(),
            class: HitClass::default(),
            armor: 2.0,
            elevation: 1.5,
            tiles: BTreeMap::new(),
            effect: false,
            log: Vec::new(),
            records: Vec::new(),
            victims: Vec::new(),
        };
        for (unit, player, id) in [(UNIT, PLAYER, 1), (TARGET, ENEMY, 2), (OTHER, ENEMY, 2)] {
            w.players.insert(unit, player);
            w.links.insert((Link::Complex, unit), unit);
            w.reads.insert((Field::PlayerId, player.number()), id);
            w.reads.insert((Field::HitPoints, unit.number()), 100);
        }
        // the attacker's player is at war with player 2
        w.reads.insert((Field::Enemy, PLAYER.number()), 1);
        w.set_class(10.0, 0.0);
        w
    }
    fn set_class(&mut self, attack: f32, radius: f32) {
        self.class.attack = attack;
        self.class.radius = radius;
        self.class.dead_food_share = 0.25;
    }
    fn set(&mut self, code: Field, object: impl ReadKey, value: u32) {
        self.reads.insert((code, object.number()), value);
    }
    fn ops(&self) -> Vec<Event> {
        self.log.iter().map(|l| l.0).collect()
    }
}

impl FixtureReads for World {
    fn sample(&mut self, code: Field, object: u64, arg: i32) -> u32 {
        if code == Field::Enemy {
            // only the attacker's player's table: at war with every other id but its own
            return u32::from(object == PLAYER.number() && arg != 1 && self.reads.get(&(code, object)) == Some(&1));
        }
        if code == Field::Targetable {
            return 1;
        }
        if code == Field::Armor {
            return self.armor.to_bits();
        }
        self.reads.get(&(code, object)).copied().unwrap_or(0)
    }
}
impl QueryHost for World {
    fn complex_unit(&mut self, object: Option<UnitHandle>, _sim_world: &crate::World) -> Option<UnitHandle> {
        self.links.get(&(Link::Complex, object)).copied().flatten()
    }
    fn unit_owner(&mut self, object: Option<UnitHandle>) -> Option<UnitHandle> {
        self.links.get(&(Link::Owner, object)).copied().flatten()
    }
    fn goal_target(&mut self, object: Option<UnitHandle>) -> Option<UnitHandle> {
        self.links.get(&(Link::GoalTarget, object)).copied().flatten()
    }
    fn unit_player(&mut self, object: Option<UnitHandle>, _sim_world: &crate::World) -> Option<PlayerHandle> {
        self.players.get(&object).copied().flatten()
    }
    fn attack_target(&mut self) -> Option<UnitHandle> {
        None
    }
    fn set_weapon_tag(&mut self, _object: Option<UnitHandle>, _tag: u32) {}
    fn ignore_target(&mut self, _object: Option<UnitHandle>) {}
    fn location(&mut self, _object: Option<UnitHandle>) -> GeTransformation {
        GeTransformation::IDENTITY
    }
    fn footprint_tile(&mut self, _object: Option<UnitHandle>) -> (i32, i32) {
        (0, 0)
    }
}

impl WorldHost for World {
    fn capture_damage(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        input: &EeCombatDamageIn,
        _output: &EeCombatDamageOut,
    ) {
        self.log.push((Event::Damage, unit, target, 0));
        self.records.push(*input);
    }
    fn capture_area(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        victims: &[UnitHandle],
        _tile: [i32; 2],
        _radius: f32,
        _friendly: bool,
        _sim_world: &crate::World,
    ) {
        self.log.push((Event::Area, unit, target, 0));
        self.victims = victims.to_vec();
    }
}

struct TestArea<'a> {
    world: &'a World,
    source: Option<UnitHandle>,
}
impl AreaRead for TestArea<'_> {
    fn occupants(&self, x: i32, y: i32) -> Vec<UnitHandle> {
        self.world.tiles.get(&(x, y)).cloned().unwrap_or_default()
    }
    fn parent(&self, unit: UnitHandle) -> Option<UnitHandle> {
        Some(unit)
    }
    fn distance(&self, unit: UnitHandle) -> f32 {
        f32::from_bits(self.world.reads.get(&(Field::DistanceSquared, Some(unit).number())).copied().unwrap_or(0))
    }
    fn targetable(&self, _: UnitHandle) -> bool {
        true
    }
    fn same_player(&self, other: UnitHandle) -> bool {
        let player = |u| self.world.players.get(&u).copied().flatten();
        player(self.source) == player(Some(other))
    }
}
impl World {
    fn immune(&mut self, unit: Option<UnitHandle>, victim: Option<UnitHandle>) -> bool {
        if self.unit_type(unit) != Some(known::unit::VOLCANO_PROJECTILE) || victim.is_none() {
            return false;
        }
        self.log.push((Event::Immunity, victim, None, 0));
        self.effect
    }
}

impl DamageHost for World {
    fn record_factors(&self, _: &DamageSample) {}
    fn sample_damage(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        call: &EeCombatDamageCall,
        sim_world: &crate::World,
    ) -> DamageSample {
        let factors = call.form != EEDamageForm::kDamageDirect || call.attack > 0.;
        self.log.push((Event::Factors, unit, target, i32::from(factors)));
        let player = self.unit_player(unit, sim_world);
        let other = self.unit_player(target, sim_world);
        let id = self.player_id(other);
        let mut input = EeCombatDamageIn {
            form: call.form,
            attack: call.attack,
            attack_factor: if factors { 1. } else { 0. },
            weapon_factor: if factors { 1. } else { 0. },
            armor: self.armor,
            elevation: 1.,
            same_player: i32::from(player == other),
            allied: i32::from(!self.is_enemy(player, id)),
            herd: i32::from(self.has_herd(unit)),
            friendly_factor: call.friendly_factor,
            minimum_damage: 1,
            fanatic_factor: 2.,
            elevation_step: 1.,
            ally_factor: 0.5,
            herd_ally_factor: 0.1,
            trample_damage: 5,
            trample_threshold: 1.,
            ..Default::default()
        };
        if call.form != EEDamageForm::kDamageTrample && hit_factor(&input) > 0. {
            let complex = self.complex_unit(target, sim_world);
            self.log.push((Event::Elevation, unit, complex, 0));
            input.elevation = self.elevation;
            let owner = self.unit_owner(unit);
            input.fanatic =
                i32::from(call.form == EEDamageForm::kDamageDirect && self.cloak_timer(owner.or(unit)) != 0);
        }
        DamageSample::evaluate(input, self.hit_points(target), 0)
    }
    fn advance_hit(&mut self, plan: &mut HitPlan, phase: HitPhase, sim_world: &mut crate::World) -> HitStep {
        match phase {
            HitPhase::Scan(previous) => self.deliver(previous, sim_world),
            HitPhase::Finish(strike) => {
                self.deliver(strike, sim_world);
                self.log.push((Event::EndHit, plan.unit, plan.target, 0));
                return HitStep::Done(HitResult::Complete);
            }
        }
        let (unit, target) = (plan.unit, plan.target);
        if plan.scan.is_none() {
            if plan.kind == HitKind::Obstacle
                && self.unit_player(unit, sim_world) == self.unit_player(target, sim_world)
            {
                return HitStep::Done(HitResult::Friendly);
            }
            let complex = target.and_then(|_| self.complex_unit(target, sim_world));
            if self.immune(unit, complex) {
                return HitStep::Direct;
            }
            self.log.push((Event::Weapon, unit, None, 0));
            plan.start(complex, self.class, [self.tile_x(unit), self.tile_y(unit)]);
        }
        if let Some(scan) = &mut plan.scan {
            if let Some(victim) = scan.next(&TestArea { world: self, source: unit }) {
                if !self.immune(unit, Some(victim)) {
                    plan.sample = Some(self.sample_damage(unit, Some(victim), &plan.splash_call(), sim_world));
                }
                return HitStep::Splash(victim);
            }
            self.capture_area(
                unit,
                target,
                &scan.victims,
                plan.tile,
                plan.class.radius,
                plan.class.friendly_factor > 0.,
                sim_world,
            );
        }
        plan.prepare_direct(|call| self.sample_damage(unit, target, call, sim_world));
        HitStep::Direct
    }
}
impl World {
    fn deliver(&mut self, strike: Option<Strike>, sim_world: &mut crate::World) {
        if let Some(Strike { hit, react, hunt }) = strike {
            let Hit { source, target, amount, .. } = hit;
            self.log.push((Event::Hit, target, source, amount));
            let hp = self.reads.entry((Field::HitPoints, UnitHandle::opt_u64(target))).or_default();
            *hp = (*hp as i32 - amount).max(0) as u32;
            if react {
                self.log.push((Event::React, target, source, amount));
            }

            if self.hit_points(hit.target) <= 0 {
                self.log.push((Event::Experience, hit.source, None, 0));
            }
            if let Some(hunt) = hunt {
                let v = hunt.victim;
                let record = EeCombatStoredUnit {
                    object: v,
                    hit_points: self.hit_points(v),
                    category: self.category(v),
                    resource_type: ResourceType::from_saved(self.resource_type(sim_world, v)),
                    resource_amount: self.resource_amount(v),
                    ..Default::default()
                };
                if let Some(food) = hunt.remaining(hit.before, &record) {
                    self.log.push((Event::Food, v, None, food));
                }
            }
        }
    }
}
fn direct(attack: f32) -> EeCombatDamageCall {
    EeCombatDamageCall {
        form: EEDamageForm::kDamageDirect,
        attack,
        ammo: 3,
        weapon: 1,
        friendly_factor: 0.0,
        amount: 0,
    }
}

// ---- ComputeDamage

#[test]
fn the_damage_record_takes_the_cpps_part_then_the_players_and_the_elevation() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    // (10 - 2) x 1.5 = 12
    assert_eq!(compute_damage(&mut w, UNIT, TARGET, &direct(10.0), sim_world), Some(12));
    let i = w.records[0];
    assert_eq!(
        (i.form, i.attack, i.attack_factor, i.armor, i.elevation),
        (EEDamageForm::kDamageDirect, 10.0, 1.0, 2.0, 1.5)
    );
    assert_eq!((i.same_player, i.allied, i.herd, i.fanatic), (0, 0, 0, 0));
    assert_eq!(w.ops(), vec![Event::Factors, Event::Elevation, Event::Damage]);
    // the ammunition and the weapon to the C++, the elevation of the target's complex unit
    assert_eq!(w.log[0].2, TARGET);
    assert_eq!(w.log[1].2, TARGET);
}

#[test]
fn a_direct_hit_without_attack_reads_no_elevation_and_does_nothing() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    assert_eq!(compute_damage(&mut w, UNIT, TARGET, &direct(0.0), sim_world), None);
    assert_eq!((w.records[0].attack_factor, w.records[0].elevation), (0.0, 1.0));
    assert_eq!(w.ops(), vec![Event::Factors, Event::Damage]);
}

#[test]
fn a_cloaked_owner_makes_a_fanatic_hit_and_an_ally_takes_a_share() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    w.links.insert((Link::Owner, UNIT), OTHER);
    w.set(Field::CloakTimer, OTHER, 500);
    compute_damage(&mut w, UNIT, TARGET, &direct(10.0), sim_world);
    assert_eq!(w.records[0].fanatic, 1);
    // splash is never fanatic
    let splash = EeCombatDamageCall { form: EEDamageForm::kDamageSplash, ..direct(10.0) };
    compute_damage(&mut w, UNIT, TARGET, &splash, sim_world);
    assert_eq!(w.records[1].fanatic, 0);
    // the own player's unit
    w.players.insert(TARGET, PLAYER);
    w.set(Field::Herd, UNIT, 1);
    compute_damage(&mut w, UNIT, TARGET, &direct(10.0), sim_world);
    assert_eq!((w.records[2].same_player, w.records[2].allied, w.records[2].herd), (1, 1, 1));
}

#[test]
fn the_trample_reads_no_elevation() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    let trample = EeCombatDamageCall { form: EEDamageForm::kDamageTrample, ..direct(10.0) };
    assert_eq!(compute_damage(&mut w, UNIT, TARGET, &trample, sim_world), Some(5));
    assert_eq!(w.records[0].elevation, 1.0);
    assert!(!w.ops().contains(&Event::Elevation));
}

// ---- ApplyHit

#[test]
fn a_hit_damages_the_target_and_its_class_reacts() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    apply_hit(&mut w, UNIT, TARGET, HitKind::Direct, sim_world);
    let ops = w.ops();
    assert_eq!(
        ops,
        vec![Event::Weapon, Event::Factors, Event::Elevation, Event::Damage, Event::Hit, Event::React, Event::EndHit,]
    );
    assert_eq!(w.log[4], (Event::Hit, TARGET, UNIT, 12));
    assert_eq!(w.log[5], (Event::React, TARGET, UNIT, 12));
    // a class with a shot effect: no reaction
    let mut w = World::new();
    w.class.shot_effect = true;
    apply_hit(&mut w, UNIT, TARGET, HitKind::Direct, sim_world);
    assert!(!w.ops().contains(&Event::React));
    // no target: only the capture
    let mut w = World::new();
    apply_hit(&mut w, UNIT, None, HitKind::Direct, sim_world);
    assert_eq!(w.ops(), vec![Event::Weapon, Event::EndHit]);
}

#[test]
fn the_volcano_projectile_only_plays_the_targets_effect() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    w.set(Field::UnitType, UNIT, known::unit::VOLCANO_PROJECTILE.raw().into());
    w.effect = true;
    apply_hit(&mut w, UNIT, TARGET, HitKind::Direct, sim_world);
    assert_eq!(w.ops(), vec![Event::Immunity, Event::EndHit]);
    // without the effect it hits as any shot
    w.effect = false;
    w.log.clear();
    apply_hit(&mut w, UNIT, TARGET, HitKind::Direct, sim_world);
    assert!(w.ops().contains(&Event::Hit));
}

#[test]
fn a_kill_counts_and_a_hunted_animal_keeps_a_share_of_its_food() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    w.set(Field::HitPoints, TARGET, 5);
    w.set(Field::Category, TARGET, EEUnitCategory::kUnitCategoryLand as u32);
    w.set(Field::ResourceType, TARGET, ResourceType::FOOD.saved());
    w.set(Field::ResourceAmount, TARGET, 150);
    apply_hit(&mut w, UNIT, TARGET, HitKind::Direct, sim_world);
    let ops = w.ops();
    assert_eq!(&ops[ops.len() - 3..], &[Event::Experience, Event::Food, Event::EndHit]);
    // lrintf(150 x 0.25 = 37.5) = 38 (to even)
    assert_eq!(w.log[w.log.len() - 2], (Event::Food, TARGET, None, 38));
    // a citizen's kill leaves the food whole; a unit already dead before the hit too
    for (category, before) in [(EEUnitCategory::kUnitCategoryLandCitizen, 5), (EEUnitCategory::kUnitCategoryAmbient, 0)]
    {
        let mut w = World::new();
        w.class.category = Some(category);
        w.set(Field::HitPoints, TARGET, before);
        w.set(Field::Category, TARGET, EEUnitCategory::kUnitCategoryLand as u32);
        w.set(Field::ResourceType, TARGET, ResourceType::FOOD.saved());
        w.set(Field::ResourceAmount, TARGET, 150);
        apply_hit(&mut w, UNIT, TARGET, HitKind::Direct, sim_world);
        assert!(!w.ops().contains(&Event::Food));
    }
}

#[test]
fn a_friendly_obstacle_skips_both_damage_and_hit_capture() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    w.players.insert(TARGET, PLAYER);
    assert_eq!(apply_hit(&mut w, UNIT, TARGET, HitKind::Obstacle, sim_world), HitResult::Friendly);
    assert!(w.log.is_empty());
    assert_eq!(apply_hit(&mut w, UNIT, TARGET, HitKind::Direct, sim_world), HitResult::Complete);
    assert_eq!(w.ops().last(), Some(&Event::EndHit));
}

#[test]
fn immediate_settlement_is_limited_to_direct_misses_and_empty_targets() {
    let mut plan = HitPlan::new(UNIT, TARGET, HitKind::Direct);
    assert!(!plan.needs_delivery());
    for attack in [0., -1., 10.] {
        for factor in [0., -0.5, 0.5, f32::NAN] {
            let input = EeCombatDamageIn {
                form: EEDamageForm::kDamageDirect,
                attack,
                attack_factor: factor,
                weapon_factor: 1.,
                ..Default::default()
            };
            plan.sample = Some(DamageSample::evaluate(input, 7, 1));
            assert_eq!(plan.needs_delivery(), attack > 0. && (factor > 0. || factor.is_nan()));
        }
    }
}

#[test]
fn direct_damage_samples_at_entry_or_after_the_last_splash() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    w.set(Field::HitPoints, TARGET, 45);
    let mut direct = HitPlan::new(UNIT, TARGET, HitKind::Direct);
    assert_eq!(w.advance_hit(&mut direct, HitPhase::Scan(None), sim_world), HitStep::Direct);
    assert_eq!(direct.sample.unwrap().before, 45);
    w.set_class(10., 1.);
    w.tiles.insert((0, 0), OTHER.into_iter().collect());
    let mut splash = HitPlan::new(UNIT, TARGET, HitKind::Direct);
    assert_eq!(w.advance_hit(&mut splash, HitPhase::Scan(None), sim_world), HitStep::Splash(OTHER.unwrap()));
    assert_eq!(splash.sample.take().unwrap().before, 100);
    w.set(Field::HitPoints, TARGET, 12);
    assert_eq!(w.advance_hit(&mut splash, HitPhase::Scan(None), sim_world), HitStep::Direct);
    assert_eq!(splash.sample.unwrap().before, 12);
    assert!(w.ops().contains(&Event::Area));
    w.tiles.clear();
    let mut empty = HitPlan::new(UNIT, None, HitKind::Direct);
    assert_eq!(w.advance_hit(&mut empty, HitPhase::Scan(None), sim_world), HitStep::Direct);
    assert!(empty.sample.is_none());
}

// ---- ApplyAreaDamage

#[test]
fn the_splash_hits_each_unit_around_once_and_rounds_the_food_up() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    w.set_class(10.0, 1.0);
    w.class.splash_category = Some(EEUnitCategory::kUnitCategoryAirplane);
    w.set(Field::TileX, UNIT, 4);
    w.set(Field::TileY, UNIT, 4);
    // the target (counted as hit), another unit twice (two tiles), the attacker's own unit (no friendly factor)
    const OWN: Option<UnitHandle> = Some(UnitHandle::fixture(0x400));
    w.players.insert(OWN, PLAYER);
    w.tiles.insert((4, 4), [TARGET, OTHER, OWN].into_iter().flatten().collect());
    w.tiles.insert((5, 4), OTHER.into_iter().collect());
    w.set(Field::HitPoints, OTHER, 5);
    w.set(Field::Category, OTHER, EEUnitCategory::kUnitCategoryLand as u32);
    w.set(Field::ResourceType, OTHER, ResourceType::FOOD.saved());
    w.set(Field::ResourceAmount, OTHER, 150);
    apply_hit(&mut w, UNIT, TARGET, HitKind::Direct, sim_world);
    assert_eq!(w.victims, OTHER.into_iter().collect::<Vec<_>>());
    assert_eq!(w.log.iter().filter(|row| row.0 == Event::EndHit).count(), 1);
    assert_eq!(w.log.last(), Some(&(Event::EndHit, UNIT, TARGET, 0)));
    let takes: Vec<_> = w.log.iter().filter(|l| l.0 == Event::Hit).map(|l| (l.1, l.3)).collect();
    // splash: (10 - 2) x 1.5 = 12 on the other unit, then the direct hit on the target
    assert_eq!(takes, vec![(OTHER, 12), (TARGET, 12)]);
    // UMCeil(37.5) = 38
    assert!(w.log.contains(&(Event::Food, OTHER, None, 38)));
    let capture = w.log.iter().find(|l| l.0 == Event::Area).unwrap();
    assert_eq!((capture.1, capture.2), (UNIT, TARGET));
    // the splash's damage records come first, the target's last
    assert_eq!(
        w.records.iter().map(|r| r.form).collect::<Vec<_>>(),
        vec![EEDamageForm::kDamageSplash, EEDamageForm::kDamageDirect]
    );
}

#[test]
fn a_splash_with_a_friendly_factor_hits_the_own_units() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    w.set_class(10.0, 1.0);
    w.class.friendly_factor = 0.5;
    const OWN: Option<UnitHandle> = Some(UnitHandle::fixture(0x400));
    w.players.insert(OWN, PLAYER);
    w.tiles.insert((0, 0), OWN.into_iter().collect());
    apply_hit(&mut w, UNIT, None, HitKind::Direct, sim_world);
    assert_eq!(w.victims, OWN.into_iter().collect::<Vec<_>>());
    assert_eq!(w.records[0].friendly_factor, 0.5);
    assert_eq!(w.records[0].same_player, 1);
}

#[test]
fn direct_and_splash_classes_diverge_only_for_the_special_weapon() {
    assert_eq!(
        hit_sources(Some(UnitClassHandle::fixture(3)), None, None),
        (Some(UnitClassHandle::fixture(3)), Some(UnitClassHandle::fixture(3)))
    );
    assert_eq!(
        hit_sources(Some(UnitClassHandle::fixture(3)), Some(UnitClassHandle::fixture(40)), None),
        (Some(UnitClassHandle::fixture(40)), Some(UnitClassHandle::fixture(40)))
    );
    assert_eq!(
        hit_sources(Some(UnitClassHandle::fixture(3)), None, Some(Some(UnitClassHandle::fixture(50)))),
        (Some(UnitClassHandle::fixture(50)), Some(UnitClassHandle::fixture(3)))
    );
    assert_eq!(
        hit_sources(
            Some(UnitClassHandle::fixture(3)),
            Some(UnitClassHandle::fixture(40)),
            Some(Some(UnitClassHandle::fixture(50)))
        ),
        (Some(UnitClassHandle::fixture(50)), Some(UnitClassHandle::fixture(40)))
    );
}

#[test]
fn arena_damage_binds_both_players_and_orders_factor_and_elevation_records() {
    use crate::combat::capture::{records, replay, tag};
    use crate::ids::{ClassId, PlayerId};
    use crate::world::{Player, Unit, UnitClass, UnitClassUpgrade, WorldView};
    let mut header = crate::world::view_tests::FakeWorld::default();
    let mut w = crate::World::new();
    let mut data = ee_data::tables::SimulationData::default();
    data.hit_factors[2][1] = 0.5;
    w.install_data(std::sync::Arc::new(data));
    crate::combat::damage_table::DamageTables::build(&[[1; crate::combat::DAMAGE_COLUMNS]], 1., 1., 1.)
        .apply_in(&mut w);
    let class_id = ClassId::new(1);
    let mut class = UnitClass::new();
    class.fields.weapon = 2;
    class.fields.family = FamilyId::new(0);
    let class = w.unit_classes_mut().insert(class_id, class);
    let mut stats = UnitClassUpgrade::new(Some(class_id));
    stats.fields.armor[1] = 2.5;
    let stats = Some(w.register_upgrade(stats));
    let [source, target] = [1u8, 2].map(|n| {
        let slot = PlayerId::new(n).unwrap();
        let mut player = Box::new(Player::new());
        player.rts.player_id = crate::ids::PlayerId::new(n).unwrap();
        player.saved.enemies[2] = 1;
        w.set_player(slot, player);
        header.rts.players[slot.index()] = Some(w.player(slot).unwrap().handle());
        let mut u = Box::new(Unit::new(true));
        u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        u.rts.player = Some(slot);
        u.unit.hit_points = 12;
        u.unit.stats = stats;
        u.unit.unit_class = Some(class_id);
        let (id, h) = w.units_mut().insert(u, false);
        w.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);
        h
    });
    header.rts.num_players = 3;
    crate::world::game_hooks::GameSession::publish(&mut w, WorldView::fixture(&header).fixture_records());
    let (owner_id, _) = w.units_mut().insert(Box::new(Unit::new(true)), false);
    let owner = w.units_mut().get_mut(owner_id).unwrap();
    owner.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    owner.complex.cloaked = 4;
    w.units_mut().get_by_handle_mut(source).unwrap().complex.owner = Some(owner_id);
    let sample = DamageSample::read(&w, Some(class), [Some(source), Some(target)], &direct(10.));
    let i = sample.input;
    assert_eq!((sample.before, sample.player, i.same_player, i.allied, i.fanatic), (12, 1, 0, 0, 1));
    assert_eq!((i.attack_factor, i.weapon_factor, i.armor), (1., 0.5, 2.5));
    let bytes = crate::app::capture::tests::recorded_as("combat-hit-phase", |recording| {
        let trace = crate::combat::captured::FormulaTrace::for_session(
            &crate::world::game_hooks::SharedWorld::with_recording(recording.clone()),
        );
        sample.record(&trace);
        trace.record(b"CBDM", &i, &damage(&i));
    });
    let records = records(&bytes).unwrap();
    assert_eq!(records.iter().map(|r| r.tag).collect::<Vec<_>>(), [tag(b"CBAF"), tag(b"CBEL"), tag(b"CBDM")]);
    for record in &records {
        assert_eq!(replay(record), Some(Ok(true)));
    }
    let empty = DamageSample::read(&w, Some(class), [Some(source), Some(target)], &direct(0.));
    assert!(empty.factor.is_none() && empty.elevation.is_none());
    let trample = DamageSample::read(
        &w,
        Some(class),
        [Some(source), Some(target)],
        &EeCombatDamageCall { form: EEDamageForm::kDamageTrample, ..direct(10.) },
    );
    assert!(trample.factor.is_some() && trample.elevation.is_none());
    let mut mover = UnitClass::new();
    mover.fields.ammo_type = 3;
    mover.fields.weapon = 1;
    let mover = w.unit_classes_mut().insert(ClassId::new(2), mover);
    assert_eq!(
        trample_in(&w, Some(source), Some(target), w.unit_classes().by_handle(mover), 10.),
        (trample.out.hit != 0).then_some(trample.out.amount)
    );
    w.units_mut().remove(owner_id);
    let renewed = DamageSample::read(&w, Some(class), [Some(source), Some(target)], &direct(10.));
    assert_eq!(renewed.input.fanatic, 0);
}

#[test]
fn settlement_reads_post_reaction_health_and_rounds_food_by_hit_kind() {
    use crate::world::{Unit, UnitClass};
    let mut world = crate::World::new();
    let id = crate::ids::ClassId::new(7);
    let mut class = UnitClass::new();
    class.fields.category = EEUnitCategory::kUnitCategoryLand;
    world.unit_classes_mut().insert(id, class);
    let (source_key, source) = world.units_mut().insert(Box::new(Unit::new(true)), false);
    let mut animal = Box::new(Unit::new(true));
    animal.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    animal.unit.hit_points = 7;
    animal.unit.resource_type = ResourceType::FOOD;
    animal.unit.unit_class = Some(id);
    animal.unit.resource_amount = 149;
    let (key, target) = world.units_mut().insert(animal, false);
    let hit = Hit { source: Some(source), target: Some(target), player: 1, before: 7, amount: 8 };
    assert_eq!(hit.player, 1);
    let hunt =
        Hunt { victim: Some(target), category: Some(EEUnitCategory::kUnitCategoryAmbient), share: 0.25, splash: false };
    hit.settle_in(&mut world, Some(source_key), Some(hunt));
    assert_eq!(world.units().get(key).unwrap().unit.resource_amount, 149);
    assert_eq!(world.units().get_by_handle(source).unwrap().complex.experience, 0);
    world.units_mut().get_mut(key).unwrap().unit.hit_points = 0;
    hit.settle_in(&mut world, Some(source_key), Some(hunt));
    assert_eq!(world.units().get(key).unwrap().unit.resource_amount, 37);
    assert_eq!(world.units().get_by_handle(source).unwrap().complex.experience, 1);
    world.units_mut().get_mut(key).unwrap().unit.resource_amount = 149;
    hit.settle_in(&mut world, Some(source_key), Some(Hunt { splash: true, ..hunt }));
    assert_eq!(world.units().get(key).unwrap().unit.resource_amount, 38);

    // A reaction may change the animal's resource or replace the direct
    // target. A hunt checks the animal's new state in either case.
    world.units_mut().get_mut(key).unwrap().unit.resource_type = ResourceType::WOOD;
    world.units_mut().get_mut(key).unwrap().unit.resource_amount = 149;
    hit.settle_in(&mut world, Some(source_key), Some(hunt));
    assert_eq!(world.units().get(key).unwrap().unit.resource_amount, 149);
    world.units_mut().get_mut(key).unwrap().unit.resource_type = ResourceType::FOOD;
    let separate = Hit { target: Some(source), ..hit };
    separate.settle_in(&mut world, None, Some(hunt));
    assert_eq!(world.units().get(key).unwrap().unit.resource_amount, 37);

    // A reaction may remove the attacker. The animal still yields food.
    world.units_mut().remove(source_key);
    world.units_mut().get_mut(key).unwrap().unit.resource_amount = 149;
    hit.settle_in(&mut world, None, Some(hunt));
    assert_eq!(world.units().get(key).unwrap().unit.resource_amount, 37);
}

#[test]
fn splash_reads_a_parts_current_parent_and_ground_distance() {
    use crate::world::Unit;
    let mut world = crate::World::new();
    let mut add = |x: f32, y: f32| {
        let mut u = Box::new(Unit::new(true));
        u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        u.physical_model.location.m[0][3] = x;
        u.physical_model.location.m[1][3] = y;
        let (id, handle) = world.units_mut().insert(u, false);
        (id, handle)
    };
    let (_, unit) = add(3., 4.);
    let (key, other) = add(6., 8.);
    let (part, handle) = add(0., 0.);
    world.units_mut().get_mut(part).unwrap().unit.complex_unit = Some(key);
    let area = AreaMap { world: &world, unit: Some(unit) };
    assert_eq!(area.parent(handle), Some(other));
    assert_eq!(area.distance(other), 25.);
    world.units_mut().remove(key);
    assert_eq!(AreaMap { world: &world, unit: Some(unit) }.parent(handle), None);
}

#[test]
fn direct_damage_defers_settlement_until_after_the_recoil_observer() {
    use crate::world::{Unit, UnitClass, UnitClassUpgrade};
    let mut world = crate::World::new();
    let class = crate::ids::ClassId::new(2);
    let mut ship = UnitClass::new();
    ship.fields.domains = Domains::SPACE;
    world.unit_classes_mut().insert(class, ship);
    let (attacker, source) = world.units_mut().insert(Box::new(Unit::new(true)), false);
    let mut stats = UnitClassUpgrade::new(None);
    stats.fields.max_velocity = 1.;
    let mut victim = Box::new(Unit::new(true));
    victim.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    victim.unit.stats = Some(world.register_upgrade(stats));
    victim.unit.hit_points = 5;
    victim.unit.unit_class = Some(class);
    let (key, target) = world.units_mut().insert(victim, false);
    world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
    let hit = Hit { source: Some(source), target: Some(target), player: 1, before: 6, amount: 1 };
    let strike = Strike { hit, react: true, hunt: None };
    world.restore_gameplay_seed(1);
    world.observe_draws(|_, world| world.ignore_draws());
    let store = crate::world::game_hooks::WorldStore::new(world);
    let draw = store.update(|world| strike.settle(world, Some(attacker), None)).expect_err("observed draw");
    assert_eq!(store.inspect(|world| world.gameplay_seed()), 1);
    let roll = (&store as &dyn crate::world::game_hooks::GameWorld).update(|world| draw.finish(&store, world)).unwrap();
    store.update(|world| {
        // Reuse the same address before settlement. The attacker still sees
        // the kill, but the replacement must not inherit the old target's roll.
        let mut victim = world.units_mut().remove(key).unwrap().unit;
        victim.unit.hit_points = 0;
        let (next, handle) = world.units_mut().insert(victim, false);
        assert_eq!(handle, target);
        assert_ne!(next, key);
        assert!(matches!(strike.settle(world, Some(attacker), Some(roll)), Ok(true)));
        assert_eq!(world.units().get(next).unwrap().complex.roll, 0.);
        assert_eq!(world.units().get(attacker).unwrap().complex.experience, 1);
        assert_eq!(world.gameplay_seed(), 1_210_316_419);
    });
}
