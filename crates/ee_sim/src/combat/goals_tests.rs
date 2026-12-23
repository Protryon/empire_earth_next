//! goals.rs: the trigger tests and steps over mock hosts (every lazy read and operation, in order).

use super::*;

/// Fixed answers per read code; the codes read, in order.
#[derive(Default)]
struct Answers {
    answers: Vec<(Read, u32)>,
    asked: Vec<Read>,
}

impl Answers {
    fn with(answers: &[(Read, u32)]) -> Self {
        Answers { answers: answers.to_vec(), asked: Vec::new() }
    }
}

impl Answers {
    fn answer(&mut self, tag: Read) -> u32 {
        self.asked.push(tag);
        self.answers.iter().find(|(c, _)| *c == tag).map_or(0, |(_, v)| *v)
    }
}

impl LocalConditions for Answers {
    type Surface = Read;
    fn surface(&mut self, water: bool) -> Self::Surface {
        if water {
            Read::WaterImpact
        } else {
            Read::GroundImpact
        }
    }
    type Aim = FacingCheck;
    type Reach = ReachTest;
    fn reach(&mut self, test: ReachTest) -> Self::Reach {
        test
    }
    fn aim(&mut self, check: FacingCheck) -> Self::Aim {
        check
    }
    fn line_of_sight(&mut self) -> f32 {
        f32::from_bits(self.answer(Read::LineOfSight))
    }
    fn seen(&mut self) -> bool {
        self.answer(Read::Seen) != 0
    }
    fn distance_squared(&mut self) -> f32 {
        f32::from_bits(self.answer(Read::DistanceSquared))
    }
    fn gate_closed(&mut self) -> bool {
        self.answer(Read::GateClosed) != 0
    }
    fn heal_in_range(&mut self) -> bool {
        self.answer(Read::HealInRange) != 0
    }
    fn bordering(&mut self) -> bool {
        self.answer(Read::Bordering) != 0
    }
    fn enemy_in_range(&mut self) -> bool {
        self.answer(Read::EnemyInRange) != 0
    }
    fn repairable(&mut self) -> bool {
        self.answer(Read::Repairable) != 0
    }
}
impl Triggers for Answers {
    type Aim = FacingCheck;
    fn faces(&mut self, _: FacingCheck, aim: Self::Aim) -> bool {
        self.answer(aim.tag()) != 0
    }

    type Reach = ReachTest;
    fn resolve_reach(&mut self, test: ReachTest, _sim_world: &mut crate::World) -> bool {
        self.answer(test.tag()) != 0
    }
    fn line_blocked(&mut self, _sim_world: &crate::World) -> bool {
        self.answer(Read::LineBlocked) != 0
    }

    fn base(&mut self, _sim_world: &mut crate::World) -> i32 {
        self.answer(Read::Base) as i32
    }
    fn can_reach_tile(&mut self, _sim_world: &mut crate::World) -> bool {
        self.answer(Read::CanReachTile) != 0
    }

    type Surface = Read;
    fn finish_impact(&mut self, surface: Self::Surface, _sim_world: &mut crate::World) -> bool {
        self.answer(surface) != 0
    }
}
fn rec(kind: CombatGoal, event: Trigger) -> EeCombatConditionIn {
    EeCombatConditionIn { kind: kind as i32, event: event as u32, goal_kind: -1, ..Default::default() }
}

fn target(mut r: EeCombatConditionIn) -> EeCombatConditionIn {
    r.has_target = 1;
    r.target_hp = 100;
    r.target_max_hp = 200;
    r.target_tile = [10, 12];
    r.goal_tile = [10, 12];
    r.target_complex = 1;
    r
}

fn run(
    mut r: EeCombatConditionIn,
    answers: &[(Read, u32)],
    sim_world: &mut crate::World,
) -> (EeCombatConditionOut, Vec<Read>, EeCombatConditionIn) {
    let mut host = Answers::with(answers);
    let kinds = [
        CombatGoal::AttackUnit,
        CombatGoal::AttackGround,
        CombatGoal::Heal,
        CombatGoal::Projectile,
        CombatGoal::Missile,
        CombatGoal::Torpedo,
    ];
    let kind = kinds[r.kind as usize];
    let out = if let Some(test) = ImpactTest::select(kind, r.event) {
        let found = host.answer(Read::ImpactUnit) != 0;
        test.resolve(&mut r, found, || host.answer(Read::Targetable) != 0)
    } else {
        let pending = prepare(kind, &mut r, &mut host);
        condition(kind, &mut r, &mut host, pending, sim_world)
    };
    (out, host.asked, r)
}

fn result(r: EeCombatConditionIn, answers: &[(Read, u32)], sim_world: &mut crate::World) -> i32 {
    run(r, answers, sim_world).0.result
}

#[test]
fn facing_logs_after_release_and_only_when_movement_is_positive() {
    let sim_world = &mut crate::World::new();
    let mut rec = target(rec(CombatGoal::AttackUnit, Trigger::kTriggerEnemyUnitMoving));
    let mut host = Answers::with(&[(Read::FacesMoving, 1)]);
    for speed in [0., -1., f32::NAN] {
        rec.target_velocity = speed;
        assert!(matches!(prepare(CombatGoal::AttackUnit, &mut rec, &mut host), Condition::Done(false)));
    }
    rec.target_velocity = 0.1;
    let pending = prepare(CombatGoal::AttackUnit, &mut rec, &mut host);
    assert!(host.asked.is_empty());
    assert_eq!(rec.reads, 0);
    let result = condition(CombatGoal::AttackUnit, &mut rec, &mut host, pending, sim_world);
    assert_eq!(result.result, 0);
    assert_eq!(host.asked, [Read::FacesMoving]);
    assert_eq!(rec.reads, 1);
    assert_eq!(rec.log[0], EeCombatRead { code: Read::FacesMoving as i32, value: 1 });
}

#[test]
fn a_destroyed_target_and_the_hidden_test_it_falls_into() {
    let sim_world = &mut crate::World::new();
    let base = target(rec(CombatGoal::AttackUnit, Trigger::kTriggerEnemyUnitDestroyed));
    assert_eq!(result(EeCombatConditionIn { target_hp: 0, ..base }, &[], sim_world), 1);
    assert_eq!(result(EeCombatConditionIn { target_tile: [OFF_MAP, 3], ..base }, &[], sim_world), 1);
    assert_eq!(result(base, &[], sim_world), 0);
    let hidden = EeCombatConditionIn { target_cloakable: 1, target_cloaked: 1, target_enemy: 1, ..base };
    assert_eq!(result(hidden, &[], sim_world), 1, "a living cloaked enemy counts as destroyed");
    assert_eq!(result(EeCombatConditionIn { target_cloak_radius: 3, ..hidden }, &[], sim_world), 0);
    assert_eq!(result(EeCombatConditionIn { target_same_player: 1, ..hidden }, &[], sim_world), 0);
    assert_eq!(result(EeCombatConditionIn { target_enemy: 0, ..hidden }, &[], sim_world), 0);
    assert_eq!(
        result(EeCombatConditionIn { event: Trigger::kTriggerEnemyUnitUndetectable as u32, ..hidden }, &[], sim_world),
        1
    );
    assert_eq!(
        result(
            EeCombatConditionIn { event: Trigger::kTriggerEnemyUnitUndetectable as u32, has_target: 0, ..hidden },
            &[],
            sim_world
        ),
        0
    );
    let (_, asked, r) = run(hidden, &[], sim_world);
    assert!(asked.is_empty());
    assert_eq!(r.reads, 0);
}

#[test]
fn the_weapon_range_test_of_a_converting_crusader_is_the_range_to_hit() {
    let sim_world = &mut crate::World::new();
    let base = target(rec(CombatGoal::AttackUnit, Trigger::kTriggerUnitInWeaponRange));
    let (out, asked, r) =
        run(EeCombatConditionIn { convert: 1, crusader: 1, ..base }, &[(Read::InRangeToHit, 1)], sim_world);
    assert_eq!((out.result, asked), (1, vec![Read::InRangeToHit]));
    assert_eq!((r.reads, r.log[0]), (1, EeCombatRead { code: Read::InRangeToHit as i32, value: 1 }));
    let (out, asked, _) = run(EeCombatConditionIn { convert: 1, ..base }, &[(Read::InRangeToHit, 1)], sim_world);
    assert_eq!((out.result, asked), (0, vec![Read::InReach]));
}

#[test]
fn the_sight_tests_read_the_line_of_sight_only_when_the_original_does() {
    let sim_world = &mut crate::World::new();
    let base = target(rec(CombatGoal::AttackUnit, Trigger::kTriggerEnemyUnitNoLongerVisible));
    let los = (Read::LineOfSight, 4.0f32.to_bits());
    // a human player's unit: no line of sight read
    let (out, asked, _) = run(EeCombatConditionIn { human: 1, ..base }, &[los], sim_world);
    assert_eq!((out.result, asked), (1, vec![Read::Seen]));
    // a computer's: the range past the line of sight, then the seen test
    let (out, asked, r) = run(EeCombatConditionIn { range: 5.0, ..base }, &[los, (Read::Seen, 1)], sim_world);
    assert_eq!((out.result, asked), (0, vec![Read::LineOfSight, Read::Seen]));
    assert_eq!(r.log[0].value, 4.0f32.to_bits());
    let (out, asked, _) = run(EeCombatConditionIn { range: 4.0, ..base }, &[los], sim_world);
    assert_eq!((out.result, asked), (0, vec![Read::LineOfSight]));
    // left the line of sight: the seen test past it, else the squared distance against its square
    let left = EeCombatConditionIn { event: Trigger::kTriggerEnemyUnitLeftLOS as u32, ..base };
    let (out, asked, _) = run(EeCombatConditionIn { range: 5.0, ..left }, &[los], sim_world);
    assert_eq!((out.result, asked), (1, vec![Read::LineOfSight, Read::Seen]));
    let far = (Read::DistanceSquared, 16.5f32.to_bits());
    let (out, asked, _) = run(EeCombatConditionIn { range: 1.0, ..left }, &[los, far], sim_world);
    assert_eq!((out.result, asked), (1, vec![Read::LineOfSight, Read::DistanceSquared]));
    assert_eq!(
        result(
            EeCombatConditionIn { range: 1.0, ..left },
            &[los, (Read::DistanceSquared, 16.0f32.to_bits())],
            sim_world
        ),
        0
    );
}

#[test]
fn the_attack_goals_plain_triggers() {
    let sim_world = &mut crate::World::new();
    let base = target(rec(CombatGoal::AttackUnit, Trigger::kTriggerInvalid));
    let at = |sim_world: &mut crate::World, event: Trigger, r: EeCombatConditionIn| {
        result(EeCombatConditionIn { event: event as u32, ..r }, &[(Read::LineBlocked, 1)], sim_world)
    };
    assert_eq!(
        at(sim_world, Trigger::kTriggerUnitNotOnMap, EeCombatConditionIn { target_tile: [OFF_MAP, 0], ..base }),
        1
    );
    assert_eq!(at(sim_world, Trigger::kTriggerUnitNotOnMap, base), 0);
    assert_eq!(
        at(
            sim_world,
            Trigger::kTriggerReadyToFireAgain,
            EeCombatConditionIn { reload_timer: 5, reload_time: 5, ..base }
        ),
        1
    );
    assert_eq!(
        at(
            sim_world,
            Trigger::kTriggerReadyToFireAgain,
            EeCombatConditionIn { reload_timer: 4, reload_time: 5, ..base }
        ),
        0
    );
    assert_eq!(at(sim_world, Trigger::kTriggerAttackerIsRangedUnit, EeCombatConditionIn { range: 1.0, ..base }), 0);
    assert_eq!(at(sim_world, Trigger::kTriggerAttackerIsRangedUnit, EeCombatConditionIn { range: 1.5, ..base }), 1);
    let building = EeCombatConditionIn { target_land_building: 1, ..base };
    assert_eq!(at(sim_world, Trigger::kTriggerTargetIsNotDefensiveBuilding, building), 1);
    assert_eq!(
        at(
            sim_world,
            Trigger::kTriggerTargetIsNotDefensiveBuilding,
            EeCombatConditionIn { target_attack: 2.0, ..building }
        ),
        0
    );
    assert_eq!(
        at(sim_world, Trigger::kTriggerTargetIsNotDefensiveBuilding, EeCombatConditionIn { has_target: 0, ..building }),
        0
    );
    assert_eq!(at(sim_world, Trigger::kTriggerBlockedByWall, base), 1);
    let (out, asked, _) = run(
        EeCombatConditionIn { event: Trigger::kTriggerBlockedByWall as u32, fire_over_walls: 1, ..base },
        &[],
        sim_world,
    );
    assert_eq!((out.result, asked.len()), (0, 0), "a unit firing over walls asks nothing");
    assert_eq!(
        at(
            sim_world,
            Trigger::kTriggerEnemyIsBuilding,
            EeCombatConditionIn { target_family: EEUnitFamily::kUnitFamilyBuilding as u32, ..base }
        ),
        1
    );
    assert_eq!(at(sim_world, Trigger::kTriggerEnemyIsBuilding, base), 0);
    // cease fire: never at war with an enemy's unit; otherwise unless the unit is in a herd
    let enemy = EeCombatConditionIn { target_enemy: 1, ..base };
    assert_eq!(at(sim_world, Trigger::kTriggerCeaseFire, enemy), 0);
    assert_eq!(at(sim_world, Trigger::kTriggerCeaseFire, base), 1);
    assert_eq!(at(sim_world, Trigger::kTriggerCeaseFire, EeCombatConditionIn { herd: 1, ..base }), 0);
    assert_eq!(at(sim_world, Trigger::kTriggerCeaseFire, EeCombatConditionIn { target_same_player: 1, ..enemy }), 1);
    let moved = EeCombatConditionIn { target_tile: [11, 12], ..base };
    assert_eq!(
        (at(sim_world, Trigger::kTriggerEnemyUnitMoved, moved), at(sim_world, Trigger::kTriggerEnemyUnitMoved, base)),
        (1, 0)
    );
    assert_eq!(
        (
            at(sim_world, Trigger::kTriggerEnemyUnitHasNotMovedOneTile, moved),
            at(sim_world, Trigger::kTriggerEnemyUnitHasNotMovedOneTile, base)
        ),
        (0, 1)
    );
    // moving: a living complex target with speed the unit does not face
    let moving = EeCombatConditionIn { event: Trigger::kTriggerEnemyUnitMoving as u32, target_velocity: 0.5, ..base };
    assert_eq!(run(moving, &[], sim_world).1, vec![Read::FacesMoving]);
    assert_eq!(result(moving, &[], sim_world), 1);
    assert_eq!(result(moving, &[(Read::FacesMoving, 1)], sim_world), 0);
    assert!(run(EeCombatConditionIn { target_velocity: 0.0, ..moving }, &[], sim_world).1.is_empty());
    assert!(run(EeCombatConditionIn { target_complex: 0, ..moving }, &[], sim_world).1.is_empty());
    // the common goal: only the facing-not-required trigger
    assert_eq!(at(sim_world, Trigger::kTriggerUnitFacingNotRequired, base), 1);
    assert_eq!(result(EeCombatConditionIn { event: 77, ..base }, &[], sim_world), 0);
}

#[test]
fn reach_checks_read_their_result_only_after_goal_preparation() {
    let sim_world = &mut crate::World::new();
    for (event, code) in [
        (Trigger::kTriggerUnitInWeaponRange, Read::InReach),
        (Trigger::kTriggerEnemyUnitReachable, Read::StillReachable),
    ] {
        let mut host = Answers::with(&[(code, 1)]);
        let mut record = target(rec(CombatGoal::AttackUnit, event));
        let pending = prepare(CombatGoal::AttackUnit, &mut record, &mut host);
        assert!(host.asked.is_empty());
        assert_eq!(condition(CombatGoal::AttackUnit, &mut record, &mut host, pending, sim_world).result, 1);
        assert_eq!(host.asked, [code]);
    }
}

#[test]
fn bordering_and_enemy_search_finish_within_the_borrowed_goal() {
    for (event, code) in [
        (Trigger::kTriggerUnitOnTileBorderingTarget, Read::Bordering),
        (Trigger::kTriggerEnemyUnitInLOS, Read::EnemyInRange),
    ] {
        let mut host = Answers::with(&[(code, 1)]);
        let mut record = target(rec(CombatGoal::AttackUnit, event));
        assert!(matches!(prepare(CombatGoal::AttackUnit, &mut record, &mut host), Condition::Done(true)));
        assert_eq!(host.asked, [code]);
    }
}

#[test]
fn the_attack_goals_host_triggers_are_one_read_each() {
    let sim_world = &mut crate::World::new();
    for (event, code) in [
        (Trigger::kTriggerEnemyUnitInsideFiringArch, Read::FacesArch),
        (Trigger::kTriggerFacingEnemyUnit, Read::Faces),
        (Trigger::kTriggerUnitOnTileBorderingTarget, Read::Bordering),
        (Trigger::kTriggerTargetIsSpecialEnemy, Read::GateClosed),
        (Trigger::kTriggerEnemyUnitReachable, Read::StillReachable),
        (Trigger::kTriggerEnemyUnitInLOS, Read::EnemyInRange),
    ] {
        let r = target(rec(CombatGoal::AttackUnit, event));
        assert_eq!(run(r, &[(code, 1)], sim_world).0.result, 1);
        let (out, asked, _) = run(r, &[], sim_world);
        assert_eq!((out.result, asked), (0, vec![code]));
    }
}

#[test]
fn the_attack_ground_goals_triggers() {
    let sim_world = &mut crate::World::new();
    let base = rec(CombatGoal::AttackGround, Trigger::kTriggerInvalid);
    let mut at = |event: Trigger, r: EeCombatConditionIn, a: &[(Read, u32)]| {
        run(EeCombatConditionIn { event: event as u32, ..r }, a, sim_world)
    };
    assert_eq!(at(Trigger::kTriggerLocationInWeaponRange, base, &[(Read::CanReachTile, 1)]).0.result, 1);
    assert_eq!(at(Trigger::kTriggerLocationInsideFiringArch, base, &[]).1, vec![Read::FacesPoint]);
    assert_eq!(at(Trigger::kTriggerAttackerIsRangedUnit, EeCombatConditionIn { range: 2.0, ..base }, &[]).0.result, 1);
    // ready to fire: the timer at 0 (not the attack goal's timer against the reload time)
    assert_eq!(at(Trigger::kTriggerReadyToFireAgain, EeCombatConditionIn { reload_time: 9, ..base }, &[]).0.result, 1);
    assert_eq!(
        at(Trigger::kTriggerReadyToFireAgain, EeCombatConditionIn { reload_timer: 9, reload_time: 9, ..base }, &[])
            .0
            .result,
        0
    );
    assert_eq!(
        at(Trigger::kTriggerFlyOffMapAfterAttack, EeCombatConditionIn { paratrooper_bomber: 1, ..base }, &[]).0.result,
        1
    );
    assert_eq!(at(Trigger::kTriggerUnitFacingNotRequired, base, &[]).0.result, 1);
    assert!(at(Trigger::kTriggerUnitFacingNotRequired, base, &[]).1.is_empty());
}

#[test]
fn the_heal_goals_triggers() {
    let sim_world = &mut crate::World::new();
    let base = target(rec(CombatGoal::Heal, Trigger::kTriggerInvalid));
    let mut at = |event: Trigger, r: EeCombatConditionIn, a: &[(Read, u32)]| {
        run(EeCombatConditionIn { event: event as u32, ..r }, a, sim_world)
    };
    // out of sight: only a human player's healer asks
    assert_eq!(at(Trigger::kTriggerHealeeNoLongerVisible, base, &[]).1.len(), 0);
    assert_eq!(at(Trigger::kTriggerHealeeNoLongerVisible, base, &[]).0.result, 0);
    let human = EeCombatConditionIn { human: 1, ..base };
    assert_eq!(at(Trigger::kTriggerHealeeNoLongerVisible, human, &[]).0.result, 1);
    assert_eq!(at(Trigger::kTriggerHealeeNoLongerVisible, human, &[(Read::Seen, 1)]).0.result, 0);
    assert_eq!(at(Trigger::kTriggerHealeeDestroyed, EeCombatConditionIn { target_hp: 0, ..base }, &[]).0.result, 1);
    assert_eq!(at(Trigger::kTriggerHealeeDestroyed, base, &[]).0.result, 0);
    assert_eq!(at(Trigger::kTriggerFacingHealee, base, &[]).1, vec![Read::Faces]);
    assert_eq!(at(Trigger::kTriggerGoalIsHeal, base, &[]).0.result, 1);
    assert_eq!(at(Trigger::kTriggerHealeeInHealingRange, base, &[]).1, vec![Read::HealInRange]);
    // needs healing: repairable, at or below the threshold (100 of 200), not an enemy's
    let needs = EeCombatConditionIn { heal_threshold: 0.5, ..base };
    let rep = [(Read::Repairable, 1)];
    assert_eq!(at(Trigger::kTriggerTargetNeedsHealing, needs, &rep).0.result, 1);
    assert_eq!(
        at(Trigger::kTriggerTargetNeedsHealing, EeCombatConditionIn { target_hp: 101, ..needs }, &rep).0.result,
        0
    );
    assert_eq!(
        at(Trigger::kTriggerTargetNeedsHealing, EeCombatConditionIn { target_enemy_of: 1, ..needs }, &rep).0.result,
        0
    );
    let ours = EeCombatConditionIn { target_enemy_of: 1, target_same_player: 1, ..needs };
    assert_eq!(at(Trigger::kTriggerTargetNeedsHealing, ours, &rep).0.result, 1);
    let (out, asked, _) = at(Trigger::kTriggerTargetNeedsHealing, needs, &[]);
    assert_eq!((out.result, asked), (0, vec![Read::Repairable]));
    // the location goal's test for the others
    let (out, asked, _) = at(Trigger::kTriggerUnitFacingNotRequired, base, &[(Read::Base, 1)]);
    assert_eq!((out.result, asked), (1, vec![Read::Base]));
}

#[test]
fn a_shot_that_hits_a_unit_attacks_it() {
    let sim_world = &mut crate::World::new();
    let base = rec(CombatGoal::Projectile, Trigger::kTriggerProjectileHitUnit);
    let found = (Read::ImpactUnit, 1);
    let (out, asked, _) = run(base, &[found, (Read::Targetable, 1)], sim_world);
    assert_eq!(out, EeCombatConditionOut { result: 1, action: TriggerAction::AttackImpactUnit });
    assert_eq!(asked, vec![Read::ImpactUnit, Read::Targetable]);
    // a unit its class may not target: a hit without an attack
    assert_eq!(run(base, &[found], sim_world).0, EeCombatConditionOut { result: 1, action: TriggerAction::None });
    assert_eq!(run(base, &[], sim_world).0, EeCombatConditionOut::default());
    // the missile attacks anything it hits, and with nothing hit ends when its lifetime flag is 0
    let missile = EeCombatConditionIn { kind: CombatGoal::Missile as i32, ..base };
    let (out, asked, _) = run(missile, &[found], sim_world);
    assert_eq!(out, EeCombatConditionOut { result: 1, action: TriggerAction::AttackImpactUnit });
    assert_eq!(asked, vec![Read::ImpactUnit]);
    assert_eq!(run(missile, &[], sim_world).0.result, 1);
    assert_eq!(run(EeCombatConditionIn { cloaked: 1, ..missile }, &[], sim_world).0.result, 0);
}

#[test]
fn the_shots_other_triggers() {
    let sim_world = &mut crate::World::new();
    for kind in [CombatGoal::Projectile, CombatGoal::Missile] {
        let base = rec(kind, Trigger::kTriggerInvalid);
        let mut at = |event: Trigger, r: EeCombatConditionIn, a: &[(Read, u32)]| {
            run(EeCombatConditionIn { event: event as u32, ..r }, a, sim_world)
        };
        for event in [
            Trigger::kTriggerDyingAnimationFinished,
            Trigger::kTriggerResourcesRottedAway,
            Trigger::kTriggerUnitRottedAway,
        ] {
            let attacking = EeCombatConditionIn { goal_kind: EEUnitGoalKind::kGoalAttackUnit as i32, ..base };
            let (out, asked, _) = at(event, attacking, &[]);
            assert_eq!((out.result, asked.len()), (1, 0));
            assert_eq!(at(event, base, &[(Read::Base, 5)]).0.result, 1, "the base test's long as a flag");
            assert_eq!(at(event, base, &[]).0.result, 0);
        }
        assert_eq!(at(Trigger::kTriggerProjectileHitGround, base, &[(Read::GroundImpact, 1)]).0.result, 1);
        assert_eq!(at(Trigger::kTriggerProjectileHitWater, base, &[]).1, vec![Read::WaterImpact]);
        assert_eq!(at(Trigger::kTriggerNewTargetSelected, base, &[]).0.result, 1);
        // a target no longer valid: dead, or put into a container; only under an attack-unit goal
        let goal = target(EeCombatConditionIn { goal_kind: EEUnitGoalKind::kGoalAttackUnit as i32, ..base });
        assert_eq!(at(Trigger::kTriggerUnitTargetNoLongerValid, goal, &[]).0.result, 0);
        assert_eq!(
            at(Trigger::kTriggerUnitTargetNoLongerValid, EeCombatConditionIn { target_hp: 0, ..goal }, &[]).0.result,
            1
        );
        assert_eq!(
            at(Trigger::kTriggerUnitTargetNoLongerValid, EeCombatConditionIn { target_container: 1, ..goal }, &[])
                .0
                .result,
            1
        );
        let other = EeCombatConditionIn { goal_kind: 3, target_hp: 0, ..goal };
        assert_eq!(at(Trigger::kTriggerUnitTargetNoLongerValid, other, &[]).0.result, 0);
        // the base class's long, returned as it is
        let (out, asked, _) = run(EeCombatConditionIn { event: 4242, ..base }, &[(Read::Base, 7)], sim_world);
        assert_eq!((out.result, asked), (7, vec![Read::Base]));
    }
    // the flight time: the projectile's own test, the missile's goes to the base class
    let p = EeCombatConditionIn {
        event: Trigger::kTriggerFlightTimeAlarm as u32,
        flight_time: 3,
        flight_time_max: 3,
        ..rec(CombatGoal::Projectile, Trigger::kTriggerInvalid)
    };
    assert_eq!(run(p, &[], sim_world).0.result, 1);
    assert_eq!(run(EeCombatConditionIn { flight_time: 2, ..p }, &[], sim_world).0.result, 0);
    let (out, asked, _) =
        run(EeCombatConditionIn { kind: CombatGoal::Missile as i32, ..p }, &[(Read::Base, 0)], sim_world);
    assert_eq!((out.result, asked), (0, vec![Read::Base]));
    // space: nothing for the missile, the base class for the projectile
    let s = rec(CombatGoal::Missile, Trigger::kTriggerUnitHitSpace);
    assert!(run(s, &[], sim_world).1.is_empty());
    assert_eq!(
        run(EeCombatConditionIn { kind: CombatGoal::Projectile as i32, ..s }, &[], sim_world).1,
        vec![Read::Base]
    );
}

#[test]
fn the_torpedo_ignores_water_and_hands_the_rest_to_the_missile() {
    let sim_world = &mut crate::World::new();
    let base = rec(CombatGoal::Torpedo, Trigger::kTriggerInvalid);
    let (out, asked, _) =
        run(EeCombatConditionIn { event: Trigger::kTriggerProjectileHitWater as u32, ..base }, &[], sim_world);
    assert_eq!((out.result, asked.len()), (0, 0));
    assert_eq!(
        run(
            EeCombatConditionIn { event: Trigger::kTriggerProjectileHitGround as u32, ..base },
            &[(Read::GroundImpact, 1)],
            sim_world
        )
        .0
        .result,
        1
    );
    let (out, asked, _) = run(
        EeCombatConditionIn { event: Trigger::kTriggerProjectileHitUnit as u32, ..base },
        &[(Read::Base, 1)],
        sim_world,
    );
    assert_eq!((out, asked), (EeCombatConditionOut { result: 1, action: TriggerAction::None }, vec![Read::Base]));
}

#[test]
fn the_read_log_keeps_the_first_four_and_counts_them_all() {
    let mut r = rec(CombatGoal::AttackUnit, Trigger::kTriggerInvalid);
    let mut host = Answers::default();
    let mut reads = Reads { rec: &mut r, host: &mut host };
    for tag in [Read::LineOfSight, Read::InRangeToHit, Read::InReach, Read::Seen, Read::FacesArch, Read::Faces] {
        reads.record(tag, 0);
    }
    assert_eq!(r.reads, 6);
    assert_eq!(r.log.map(|e| e.code), [1, 2, 3, 4]);
    let mut full = EeCombatConditionIn { reads: 4, ..rec(CombatGoal::AttackUnit, Trigger::kTriggerInvalid) };
    let mut host = Answers::default();
    Reads { rec: &mut full, host: &mut host }.record(Read::FacesArch, 1);
    assert_eq!((full.reads, full.log), (5, [EeCombatRead::default(); 4]));
}

// ---- the steps

/// Answers per operation; the operations issued with their arguments.
#[derive(Default)]
struct World {
    answers: Vec<(Step, i32)>,
    issued: Vec<(Step, i32)>,
}

impl Actions for World {
    fn turn_animation(&mut self) -> Option<i32> {
        self.answer(Step::PhysicsAction, 1);
        (self.answer(Step::Faces, 0) == 0).then(|| self.answer(Step::Animation, 0))
    }
    fn set_animation(&mut self, arg: i32, _sim_world: &mut crate::World) {
        self.answer(Step::SetAnimation, arg);
    }
    fn drop_path(&mut self, end: PathEnd) {
        match end {
            PathEnd::Turn => {}
            PathEnd::FaceGround => {
                self.answer(Step::PhysicsAction, 1);
            }
            PathEnd::Attack => {
                self.answer(Step::SearchTimer, 0);
            }
        }
        self.answer(Step::DropPath, 0);
        if matches!(end, PathEnd::Attack) {
            self.answer(Step::PathAttempts, 0);
        }
    }
    fn retarget_gate(&mut self, _sim_world: &mut crate::World) {
        self.answer(Step::RetargetGate, 0);
    }
    fn shot_frames(&mut self, source: ShotSource) -> (i32, i32) {
        self.answer(Step::PhysicsAction, 1);
        let set = match source {
            ShotSource::Unit => self.answer(Step::AttackFrameSet, 0),
            ShotSource::Ground { over_walls: true } if self.answer(Step::FiringHigh, 0) != 0 => HIGH_FIRING_ANIMATION,
            ShotSource::Ground { .. } => 0,
        };
        (set, self.answer(Step::SoundFrame, set))
    }
    fn fire_or_reload(&mut self, sound: i32, reload: i32, _sim_world: &mut crate::World) -> i32 {
        let frame = self.answer(Step::Frame, 0);
        if sound == frame {
            self.answer(Step::FireShot, 0);
        } else {
            self.answer(Step::ReloadTimer, reload);
        }
        frame
    }
}
impl World {
    fn answer(&mut self, op: Step, arg: i32) -> i32 {
        self.issued.push((op, arg));
        self.answers.iter().find(|(o, _)| *o == op).map_or(0, |(_, v)| *v)
    }
}

fn plan(
    kind: CombatGoal,
    command: Command,
    fire_over_walls: i32,
    answers: &[(Step, i32)],
    sim_world: &mut crate::World,
) -> (Vec<(Step, i32)>, EeCombatStepIn) {
    let mut r = EeCombatStepIn {
        kind: kind as i32,
        command: command as u32,
        reload_time: 1500,
        fire_over_walls,
        ..Default::default()
    };
    let mut world = World { answers: answers.to_vec(), issued: Vec::new() };
    step(StepAction::select(kind, &r), &mut r, &mut world, sim_world);
    let logged: Vec<_> = r.log[..r.count as usize].iter().map(|o| (o.op, o.arg)).collect();
    assert_eq!(logged, world.issued.iter().map(|&(o, arg)| (o as i32, arg)).collect::<Vec<_>>());
    (world.issued, r)
}

#[test]
fn path_end_resets_only_the_fields_owned_by_the_current_action() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let goal = world.goals_mut().alloc(crate::unit_ids::EEUnitGoalKind::kGoalLocation as u8, true, 9);
    world.goals_mut().get_mut(goal).unwrap().path_attempts = 3;
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.complex.mCurrentPhysicsAction = 2;
    unit.complex.mTargetSearchTimer = 17;
    unit.complex.mCollisionResolutionCount = 5.;
    let (id, _) = world.units_mut().insert(unit, false);
    PathEnd::FaceGround.apply(UnitStep::retained(&mut world, id), Some(goal));
    let record = &world.units().get(id).unwrap().complex;
    assert_eq!(record.mCurrentPhysicsAction, 1);
    assert_eq!(record.mCollisionResolutionCount, 0.);
    assert_eq!(record.mTargetSearchTimer, 17);
    assert_eq!(world.goals().get(goal).unwrap().path_attempts, 3);

    world.units_mut().get_mut(id).unwrap().complex.mCurrentPhysicsAction = 2;
    PathEnd::Attack.apply(UnitStep::retained(&mut world, id), Some(goal));
    let record = &world.units().get(id).unwrap().complex;
    assert_eq!(record.mCurrentPhysicsAction, 2);
    assert_eq!(record.mTargetSearchTimer, 0);
    assert_eq!(world.goals().get(goal).unwrap().path_attempts, 0);
}

#[test]
fn the_attack_step_fires_on_the_sets_sound_frame_else_draws_a_reload_timer() {
    let sim_world = &mut crate::World::new();
    let frames = [(Step::AttackFrameSet, 3), (Step::SoundFrame, 7), (Step::Frame, 7)];
    let (issued, r) = plan(CombatGoal::AttackUnit, Command::kActionAttackEnemyUnit, 0, &frames, sim_world);
    assert_eq!(
        issued,
        vec![
            (Step::PhysicsAction, 1),
            (Step::AttackFrameSet, 0),
            (Step::SoundFrame, 3),
            (Step::SetAnimation, 3),
            (Step::Frame, 0),
            (Step::FireShot, 0),
            (Step::SearchTimer, 0),
            (Step::DropPath, 0),
            (Step::PathAttempts, 0),
        ]
    );
    // reads keep their answers, actions 0
    assert_eq!(r.log[1].value, 3);
    assert_eq!(r.log[2].value, 7);
    assert_eq!(r.log[5].value, 0);
    let (issued, _) = plan(CombatGoal::AttackUnit, Command::kActionAttackEnemyUnit, 0, &frames[..2], sim_world);
    assert_eq!(issued[5], (Step::ReloadTimer, 1500));
}

#[test]
fn the_facing_steps_turn_until_they_face() {
    let sim_world = &mut crate::World::new();
    let turning = [
        (Step::PhysicsAction, 1),
        (Step::Faces, 0),
        (Step::Animation, 0),
        (Step::SetAnimation, TURNING_ANIMATION),
        (Step::DropPath, 0),
    ];
    for (kind, command) in
        [(CombatGoal::AttackUnit, Command::kActionFaceEnemyUnit), (CombatGoal::Heal, Command::kActionTurnToFaceHealee)]
    {
        assert_eq!(plan(kind, command, 0, &[], sim_world).0, turning);
        // already turning: no new animation; facing: no animation read
        let (issued, _) = plan(kind, command, 0, &[(Step::Animation, TURNING_ANIMATION)], sim_world);
        assert_eq!(issued, [turning[0], turning[1], turning[2], turning[4]]);
        let (issued, _) = plan(kind, command, 0, &[(Step::Faces, 1)], sim_world);
        assert_eq!(issued, [turning[0], turning[1], turning[4]]);
    }
    assert!(plan(CombatGoal::Heal, Command::kActionFaceEnemyUnit, 0, &[], sim_world).0.is_empty());
    assert_eq!(
        plan(CombatGoal::AttackUnit, Command::kActionChangeTargetForSpecialEnemy, 0, &[], sim_world).0,
        [(Step::RetargetGate, 0)]
    );
    assert!(plan(CombatGoal::AttackUnit, Command::kActionAttackLocation, 0, &[], sim_world).0.is_empty());
}

#[test]
fn the_attack_ground_step_fires_high_over_walls() {
    let sim_world = &mut crate::World::new();
    let (issued, _) = plan(CombatGoal::AttackGround, Command::kActionFaceLocation, 0, &[], sim_world);
    assert_eq!(issued, [(Step::PhysicsAction, 1), (Step::DropPath, 0)]);
    // no firing-high read for a unit that cannot fire over walls: set 0
    let (issued, _) =
        plan(CombatGoal::AttackGround, Command::kActionAttackLocation, 0, &[(Step::FiringHigh, 1)], sim_world);
    assert_eq!(issued[1], (Step::SoundFrame, 0));
    let (issued, _) =
        plan(CombatGoal::AttackGround, Command::kActionAttackEnemyUnit, 1, &[(Step::FiringHigh, 1)], sim_world);
    assert_eq!(
        &issued[..4],
        [
            (Step::PhysicsAction, 1),
            (Step::FiringHigh, 0),
            (Step::SoundFrame, HIGH_FIRING_ANIMATION),
            (Step::SetAnimation, HIGH_FIRING_ANIMATION),
        ]
    );
    // the sound frame 0 equals the frame 0: a shot
    assert!(issued.contains(&(Step::FireShot, 0)));
    let (issued, _) = plan(CombatGoal::AttackGround, Command::kActionAttackLocation, 1, &[], sim_world);
    assert_eq!(issued[2], (Step::SoundFrame, 0));
}

#[test]
fn the_step_log_keeps_the_first_twelve_and_counts_them_all() {
    let mut r = EeCombatStepIn::default();
    let mut world = World::default();
    let mut p = Plan { rec: &mut r, host: &mut world };
    for op in 1..=14 {
        p.log(Step::SearchTimer, op * 10, 0);
    }
    assert_eq!(r.count, 14);
    assert_eq!(r.log[11], EeCombatStepOp { op: 12, arg: 120, value: 0 });
}

#[test]
fn captured_tags_and_signed_base_results_keep_their_wire_values() {
    let sim_world = &mut crate::World::new();
    let (out, _, trigger) =
        run(rec(CombatGoal::Torpedo, Trigger::kTriggerProjectileHitUnit), &[(Read::Base, u32::MAX)], sim_world);
    assert_eq!(out.result, -1);
    assert_eq!(trigger.kind, 5);
    assert_eq!(trigger.log[0], EeCombatRead { code: 14, value: u32::MAX });
    let (_, _, shot) =
        run(rec(CombatGoal::Projectile, Trigger::kTriggerProjectileHitUnit), &[(Read::ImpactUnit, 1)], sim_world);
    assert_eq!((shot.kind, shot.reads), (3, 2));
    assert_eq!(shot.log[..2], [EeCombatRead { code: 19, value: 1 }, EeCombatRead { code: 20, value: 0 }]);
    let (_, step) =
        plan(CombatGoal::AttackUnit, Command::kActionAttackEnemyUnit, 0, &[(Step::SoundFrame, 4)], sim_world);
    assert_eq!(step.kind, 0);
    assert_eq!(step.log[..9].iter().map(|entry| entry.op).collect::<Vec<_>>(), [1, 7, 8, 4, 9, 11, 12, 5, 13]);
}

#[test]
fn goal_command_stops_only_the_turn_or_shot_before_animation_delivery() {
    let mut world = crate::World::new();
    let (key, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    for (kind, command, stops) in [
        (CombatGoal::AttackUnit, Command::kActionChangeTargetForSpecialEnemy, false),
        (CombatGoal::AttackUnit, Command::kActionFaceEnemyUnit, true),
        (CombatGoal::Heal, Command::kActionTurnToFaceHealee, true),
        (CombatGoal::AttackGround, Command::kActionAttackLocation, true),
        (CombatGoal::AttackUnit, Command::kActionAttackEnemyUnit, true),
        (CombatGoal::AttackGround, Command::kActionAttackEnemyUnit, true),
        (CombatGoal::Heal, Command::kActionAttackLocation, false),
    ] {
        let row = world.units_mut().get_mut(key).unwrap();
        row.complex.mAnimation = 6;
        row.complex.mCurrentPhysicsAction = 3;
        let action = StepAction::select(kind, &EeCombatStepIn { command: command as u32, ..Default::default() });
        let anim = action.stop(&mut crate::units::step::UnitStep::retained(&mut world, key));
        assert_eq!(anim, if stops { 6 } else { 0 });
        assert_eq!(world.units().get(key).unwrap().complex.mCurrentPhysicsAction, if stops { 1 } else { 3 });
    }
}

#[test]
fn surface_impacts_record_only_after_the_goal_borrow() {
    let sim_world = &mut crate::World::new();
    for kind in [CombatGoal::Projectile, CombatGoal::Missile, CombatGoal::Torpedo] {
        for (event, tag) in [
            (Trigger::kTriggerProjectileHitGround, Read::GroundImpact),
            (Trigger::kTriggerProjectileHitWater, Read::WaterImpact),
        ] {
            let mut record = rec(kind, event);
            let mut host = Answers::with(&[(tag, 1)]);
            let sample = prepare(kind, &mut record, &mut host);
            assert_eq!(record.reads, 0);
            assert!(host.asked.is_empty());
            let out = condition(kind, &mut record, &mut host, sample, sim_world);
            let ignored = kind == CombatGoal::Torpedo && event == Trigger::kTriggerProjectileHitWater;
            assert_eq!(out.result, i32::from(!ignored));
            assert_eq!(record.reads, i32::from(!ignored));
            if !ignored {
                assert_eq!(record.log[0].code, tag as i32);
                assert_eq!(host.asked, [tag]);
            }
        }
    }
}
