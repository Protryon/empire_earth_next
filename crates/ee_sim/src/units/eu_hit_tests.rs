use super::*;
use crate::ids::{PlayerHandle, UnitHandle};
use crate::units::host::Numbered;
use crate::world::graphic_effects::GraphicEffectId;
use ee_data::known;

/// The unit that shot the projectile.
const OWNER: UnitHandle = UnitHandle::fixture(51);

#[derive(Debug, PartialEq)]
enum Event {
    Forward(UnitHandle, Hit),
    Adjusted,
    Attacker(UnitHandle),
    BadlyHurt,
    Taken(u32, i32),
    Dealt(u32, i32),
    From(i32, i32),
    DamageEffect,
    Sparks,
    Blood,
    Points(i32),
    Timers,
    Loss(u32, Statistic),
    Kill,
    Explosion,
    Ping,
    Refresh,
}
use Event::*;

#[derive(Default)]
struct Mock {
    state: Defense,
    loss: super::Loss,
    icbm: bool,
    local: bool,
    events: Vec<Event>,
}

impl Combatant for Mock {
    fn defense(&mut self, hit: Hit, _sim_world: &mut crate::World) -> (Defense, i32) {
        let damage = if self.state.uses_modifiers(hit) {
            self.events.push(Adjusted);
            hit.damage - 2
        } else {
            hit.damage
        };
        (self.state, damage)
    }
    fn forward(&mut self, previous: UnitHandle, hit: Hit, _sim_world: &mut crate::World) {
        self.events.push(Forward(previous, hit))
    }
    fn respond(&mut self, hit: Hit, defense: Defense, damage: i32, _sim_world: &mut crate::World) {
        let source = match defense.entry(hit) {
            Entry::Visual => return self.impact(true),
            Entry::Enemy => self.remember_enemy(hit.attacker),
            Entry::Health => None,
        };
        let (outcome, tracers) =
            self.resolve_hit(hit, HealthChange { hit_points: defense.points, damage, source }, defense.complex);
        match outcome.reaction(tracers) {
            Reaction::Surface(sparks) => self.impact(sparks),
            Reaction::Kill => self.kill(),
            Reaction::None => {}
        }
        self.finish_damage(outcome, defense.complex);
    }
}

impl Mock {
    fn remember_enemy(&mut self, attacker: Option<UnitHandle>) -> Option<UnitHandle> {
        if attacker != Some(UnitHandle::fixture(8)) {
            return None;
        }
        self.events.push(Attacker(OWNER));
        Some(OWNER)
    }
    fn resolve_hit(&mut self, hit: Hit, change: HealthChange, complex: bool) -> (Damage, bool) {
        let HealthChange { hit_points, damage, source } = change;
        let result =
            crate::combat::hit_points(&crate::combat::EeCombatHitPointsIn { hit_points, damage, max_hit_points: 100 });
        if result.badly_hurt != 0 {
            self.events.push(BadlyHurt);
        }
        let points = result.hit_points;
        let tracers = source == Some(OWNER);
        let Hit { player, attacker, .. } = hit;
        self.events.push(Taken(player, damage));
        if player > 0 {
            self.events.push(Dealt(player, damage));
        }
        let (x, y) = event_origin((10, 11), attacker.map(|_| (3, 4)));
        self.events.push(From(x, y));
        if points > 0 {
            self.events.push(DamageEffect);
            return (Damage::Survived(points), tracers);
        }
        let loss = super::Loss { credited_player: Numbered::numbered(player as usize), ..self.loss };
        if let Some((player, series)) = loss.credit(player, complex) {
            self.events.push(Event::Loss(PlayerHandle::opt_raw(player) as u32, series));
        }
        (loss.outcome(points), tracers)
    }
    fn impact(&mut self, sparks: bool) {
        self.events.push(if sparks { Sparks } else { Blood })
    }
    fn kill(&mut self) {
        self.events.push(Kill)
    }
    fn finish_damage(&mut self, damage: Damage, complex: bool) {
        self.events.push(Points(damage.points()));
        if damage.resets_timers(complex) {
            self.events.push(Timers);
        }
        if damage.explodes(if self.icbm { known::unit::CP_ICBM } else { ClassId::new(0) }) {
            self.events.push(Explosion);
        }
        if self.local && self.loss.category != Some(EEUnitCategory::kUnitCategoryResource) {
            self.events.push(Ping);
        }
        if complex && self.local {
            self.events.push(Refresh);
        }
    }
}

fn alive() -> Mock {
    Mock { state: Defense { points: 100, complex: true, ..Default::default() }, ..Default::default() }
}
const HIT: Hit = Hit { attacker: Some(UnitHandle::fixture(8)), damage: 10, player: 2, mode: 1 };

#[test]
fn a_linked_part_passes_the_hit_to_its_first_part() {
    let sim_world = &mut crate::World::new();
    let mut h = alive();
    h.state.previous = Some(UnitHandle::fixture(9));
    take_hit(&mut h, HIT, sim_world);
    assert_eq!(h.events, [Forward(UnitHandle::fixture(9), HIT)]);
}

#[test]
fn a_cinematic_hit_only_sparks() {
    let sim_world = &mut crate::World::new();
    let mut h = alive();
    h.state.visual_only = true;
    take_hit(&mut h, HIT, sim_world);
    assert_eq!(h.events, [Sparks]);
    h.events.clear();
    h.state.points = 0;
    take_hit(&mut h, HIT, sim_world);
    assert!(h.events.is_empty());
}

#[test]
fn an_enemy_hit_adjusts_the_damage_and_remembers_the_attacker() {
    let sim_world = &mut crate::World::new();
    let mut h = alive();
    take_hit(&mut h, HIT, sim_world);
    assert_eq!(
        h.events,
        [Adjusted, Attacker(OWNER), Taken(2, 8), Dealt(2, 8), From(3, 4), DamageEffect, Blood, Points(92), Timers]
    );
}

#[test]
fn a_ground_hit_skips_the_modifiers() {
    let sim_world = &mut crate::World::new();
    let mut h = alive();
    take_hit(&mut h, Hit { damage: 10, mode: 2, ..Default::default() }, sim_world);
    assert_eq!(h.events, [Taken(0, 10), From(10, 11), DamageEffect, Sparks, Points(90), Timers]);
    assert_eq!(event_origin((10, 11), Some((-1, 5))), (10, 11));
}

#[test]
fn crossing_the_badly_hurt_threshold_unloads_before_the_survival_alert() {
    let sim_world = &mut crate::World::new();
    let mut h = alive();
    take_hit(&mut h, Hit { damage: 90, mode: 2, ..Default::default() }, sim_world);
    assert_eq!(h.events, [BadlyHurt, Taken(0, 90), From(10, 11), DamageEffect, Sparks, Points(10), Timers]);
    h.events.clear();
    h.state.points = 10;
    take_hit(&mut h, Hit { damage: 1, mode: 2, ..Default::default() }, sim_world);
    assert_eq!(h.events, [Taken(0, 1), From(10, 11), DamageEffect, Sparks, Points(9), Timers]);
}

#[test]
fn a_killing_hit_kills_and_counts_the_loss() {
    let sim_world = &mut crate::World::new();
    let mut h = alive();
    h.icbm = true;
    h.local = true;
    h.loss = super::Loss {
        category: Some(EEUnitCategory::kUnitCategoryAirplane),
        complex_category: Some(EEUnitCategory::kUnitCategoryGate),
        owner: 3,
        first: 0,
        ..Default::default()
    };
    take_hit(&mut h, Hit { attacker: None, damage: 200, player: 2, mode: 2 }, sim_world);
    assert_eq!(
        h.events,
        [
            BadlyHurt,
            Taken(2, 200),
            Dealt(2, 200),
            From(10, 11),
            Event::Loss(2, Statistic::BuildingsRazed),
            Kill,
            Points(0),
            Explosion,
            Ping,
            Refresh
        ]
    );
}

#[test]
fn a_dead_resource_just_drops_to_zero() {
    let sim_world = &mut crate::World::new();
    let mut h = alive();
    h.loss.category = Some(EEUnitCategory::kUnitCategoryResource);
    take_hit(&mut h, Hit { attacker: None, damage: 200, player: 2, mode: 2 }, sim_world);
    assert_eq!(h.events, [BadlyHurt, Taken(2, 200), Dealt(2, 200), From(10, 11), Points(0)]);
}

#[test]
fn targetability_and_attacker_identity_follow_the_projectile_owner() {
    use crate::ids::{ClassId, PlayerId, UnitId};
    use crate::world::{Player, Unit, UnitClass};
    let mut world = crate::World::new();
    let mine = PlayerId::new(1).unwrap();
    let theirs = PlayerId::new(2).unwrap();
    let mut player = Box::new(Player::new());
    player.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
    player.saved.enemies[2] = 1;
    world.set_player(mine, player);
    let mut player = Box::new(Player::new());
    player.rts.player_id = crate::ids::PlayerId::new(2).unwrap();
    world.set_player(theirs, player);
    let ordinary = ClassId::new(1);
    let projectile = ClassId::new(2);
    world.unit_classes_mut().insert(ordinary, UnitClass::new());
    let mut shot_class = UnitClass::new();
    shot_class.fields.category = EEUnitCategory::kUnitCategoryProjectile;
    world.unit_classes_mut().insert(projectile, shot_class);
    let mut add = |player, class| {
        let mut unit = Box::new(Unit::new(true));
        unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        unit.unit.unit_class = Some(class);
        unit.rts.tile_node = Some(UnitId::from_parts(1, u32::MAX));
        unit.rts.player = Some(player);
        let (id, handle) = world.units_mut().insert(unit, true);
        world.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);
        (id, handle)
    };
    let (victim, defender) = add(mine, ordinary);
    let (owner, shooter) = add(theirs, ordinary);
    let (missile, shot) = add(theirs, projectile);
    let select = |world: &crate::World| threat(world, world.units().get(victim).unwrap(), shot);
    assert!(select(&world).is_none());
    world.units_mut().get_mut(missile).unwrap().complex.owner = Some(owner);
    let target = select(&world).unwrap();
    assert_eq!((target.defender, target.attacker), (Some(defender), shooter));
    world.units_mut().remove(owner);
    world.units_mut().insert(Box::new(Unit::new(true)), true);
    assert!(select(&world).is_none());
}

#[test]
fn depleted_resources_and_surviving_parts_do_not_trigger_kill_effects() {
    assert!(!Damage::Depleted.explodes(known::unit::CP_ICBM));
    assert!(!Damage::Survived(2).explodes(known::unit::CP_ICBM));
    assert!(!Damage::Killed(-1).explodes(known::unit::CP_ICBM));
    assert!(!Damage::Survived(2).resets_timers(false));
    assert!(!Damage::Depleted.resets_timers(true));
}

#[test]
fn resource_and_friendly_losses_never_credit_an_attacker() {
    let mut loss = super::Loss {
        category: Some(EEUnitCategory::kUnitCategoryResource),
        owner: 1,
        credited_player: Some(PlayerHandle::fixture(10)),
        ..Default::default()
    };
    assert_eq!(loss.credit(2, true), None);
    loss.category = Some(EEUnitCategory::kUnitCategoryBuilding);
    loss.complex_category = Some(EEUnitCategory::kUnitCategoryGate);
    assert_eq!(loss.credit(1, true), None);
    assert_eq!(loss.credit(2, false), None);
    assert_eq!(loss.credit(2, true), Some((Some(PlayerHandle::fixture(10)), Statistic::BuildingsRazed)));
    loss.first = 1;
    assert_eq!(loss.credit(2, true), None);
}

#[test]
fn the_last_attacker_moves_its_reference_and_waits_for_final_release() {
    let mut world = crate::World::new();
    let mut add = || world.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
    let (victim, defender) = add();
    let (first, a) = add();
    let (second, b) = add();
    let old = Threat { defender: Some(defender), attacker: a };
    let new = Threat { defender: Some(defender), attacker: b };
    assert!(old.remember(&mut world).is_none());
    assert!(old.remember(&mut world).is_none());
    assert_eq!(world.units().holders(first), Some(2));
    assert!(new.remember(&mut world).is_none());
    assert_eq!(world.units().holders(first), Some(1));
    assert_eq!(world.units().holders(second), Some(2));
    assert_eq!(world.units().get(victim).unwrap().complex.last_attacker, Some(second));

    assert_eq!(world.units_mut().release_holder(second), Some(1));
    let release = old.remember(&mut world).unwrap();
    assert_eq!(release.unit, Some(b));
    assert_eq!(world.units().get(victim).unwrap().complex.last_attacker, Some(second));
    assert_eq!(world.units().holders(first), Some(1));
    world.units_mut().remove(second);
    old.install(&mut world);
    assert_eq!(world.units().get(victim).unwrap().complex.last_attacker, Some(first));
    assert_eq!(world.units().holders(first), Some(2));
}

#[test]
fn hit_graphics_follow_the_live_gate_tail_and_current_class() {
    use crate::ids::ClassId;
    use crate::world::{Unit, UnitClass};
    let mut world = crate::World::new();
    let id = ClassId::new(1);
    let mut class = UnitClass::new();
    class.links.impact_blood_effect = GraphicEffectId::from_handle(21);
    class.links.damage_effect = GraphicEffectId::from_handle(22);
    let class = world.unit_classes_mut().insert(id, class);
    let (head, unit) = world.units_mut().insert(Box::new(Unit::new(true)), false);
    let (tail, _) = world.units_mut().insert(Box::new(Unit::new(true)), false);
    let (other, replacement) = world.units_mut().insert(Box::new(Unit::new(true)), false);
    let record = world.units_mut().get_mut(head).unwrap();
    record.unit.complex_unit = Some(head);
    record.unit.unit_class = Some(id);
    record.complex.next_part = Some(tail);
    world.units_mut().get_mut(tail).unwrap().complex.previous_part = Some(head);
    assert_eq!(
        Impact::Surface { sparks: true }.read(&world, unit),
        Some((Some(unit), GraphicEffectId::from_handle(21)))
    );
    assert_eq!(Impact::GateTail.read(&world, unit), Some((Some(unit), GraphicEffectId::from_handle(22))));
    world.units_mut().get_mut(tail).unwrap().complex.previous_part = Some(other);
    let links = &mut world.unit_classes_mut().by_handle_mut(class).unwrap().links;
    links.damage_effect = GraphicEffectId::from_handle(23);
    links.impact_sparks_effect = GraphicEffectId::from_handle(24);
    assert_eq!(
        Impact::Surface { sparks: true }.read(&world, unit),
        Some((Some(unit), GraphicEffectId::from_handle(24)))
    );
    assert_eq!(
        Impact::Surface { sparks: false }.read(&world, unit),
        Some((Some(unit), GraphicEffectId::from_handle(21)))
    );
    assert_eq!(Impact::GateTail.read(&world, unit), Some((Some(replacement), GraphicEffectId::from_handle(23))));
    world.units_mut().remove(other);
    assert_eq!(Impact::GateTail.read(&world, unit), Some((None, GraphicEffectId::from_handle(23))));
}
