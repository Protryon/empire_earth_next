use super::*;
use crate::combat::goal_objects::test_file::Field;
use crate::combat::goal_objects::test_file::File;
use crate::ids::GoalId;
use crate::ids::{ClassId, PlayerId};
use crate::units::goal_obj::GoalFile;
use crate::world::{Player, Unit, UnitClass};

#[derive(Default)]
struct World {
    session: std::sync::Arc<crate::world::game_hooks::TestOwner>,
    file: File<3>,
    told: Option<(Option<UnitHandle>, [u32; 3])>,
    actors: [Option<UnitHandle>; 4],
    retarget: Option<(Option<GoalId>, Option<UnitHandle>)>,
}

impl World {
    fn holders(&self, handle: Option<UnitHandle>) -> u32 {
        self.session().inspect(|w| w.units().holders(w.units().id_of_handle(handle).unwrap()).unwrap())
    }
    fn attacks(&self) -> (i32, u32) {
        self.session().inspect(|w| {
            let p = w.player(PlayerId::new(1).unwrap()).unwrap();
            (p.fields.mNumAttacks, p.saved.mCombatState)
        })
    }
    fn attackers(&self) -> u32 {
        self.session().inspect(|w| rec::unit_in(w, UnitHandle::opt_u64(self.actors[2])).unwrap().complex.mNumAttackers)
    }
}

impl GoalHost for World {
    fn session(&self) -> &dyn crate::world::game_hooks::GameWorld {
        self.session.as_ref()
    }
    fn file(&mut self) -> impl GoalFile + '_ {
        &mut self.file
    }
    fn firing_position(
        &mut self,
        _: Option<UnitHandle>,
        _: Option<UnitHandle>,
        point: &mut [f32; 3],
        sim_world: &mut crate::World,
    ) {
        if let Some((goal, next)) = self.retarget.take() {
            set_target(self, goal, next, sim_world);
        }
        point[2] = 7.;
    }
    fn tell_group(&mut self, u: Option<UnitHandle>, point: [u32; 3]) {
        self.told = Some((u, point));
    }
}

fn world() -> World {
    let mut w = World::default();
    w.actors = (w.session().update(|world| {
        let mut player = Box::new(Player::new());
        player.rts.mPlayerID = 1;
        let own = PlayerId::new(1).unwrap();
        world.set_player(own, player);
        let handles = [11u16, 22, 33, 44].map(|n| {
            let mut u = Box::new(Unit::new(true));
            u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            u.rts.mPlayer = Some(own);
            u.rts.mUnitID = u32::from(n);
            u.rts.mTileNode = crate::ids::TileNodeHandle::from_u64(1);
            let class = ClassId::new(n);
            world.unit_classes_mut().insert(class, UnitClass::new());
            u.unit.mUnitClass = Some(class);
            u.unit.mHitPoints = 50;
            let (key, handle) = world.units_mut().insert(u, false);
            world.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
            world.unit_ids.register(u32::from(n), handle as usize);
            handle
        });
        let parent = world.units().id_of_handle(handles[2]);
        let target = rec::unit_mut_in(world, handles[1]).unwrap();
        target.rts.mTileX = 5;
        target.rts.mTileY = 6;
        target.unit.mComplexUnit = parent;
        handles
    }))
    .map(UnitHandle::from_u64);
    w
}

#[test]
fn create_counts_references_and_tiles_and_destroy_undoes_them() {
    let goal = Some(GoalId::fixture(0x7001));
    let mut w = world();
    let [attacker, target, _, _] = w.actors;
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| create(&mut w, goal, attacker, target, true, sim_world));
    let a = (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| attack_of_for(w.session.as_ref(), goal, sim_world));
    assert_eq!((a.attacker, a.target, a.tile, a.convert, a.sidestep), (attacker, target, [5, 6], 1, 0));
    assert_eq!(a.location, [5.5f32.to_bits(), 6.5f32.to_bits(), 0]);
    assert_eq!(w.holders(target), 2);
    assert_eq!(w.attackers(), 1);
    assert_eq!(w.attacks(), (1, 2));
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| destroy(&mut w, goal, sim_world));
    assert_eq!(w.holders(target), 1);
    assert_eq!(w.attackers(), 0);
    assert_eq!(w.attacks(), (0, 1));
    assert_eq!(
        (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| attack_of_for(
            w.session.as_ref(),
            goal,
            sim_world
        )),
        EeCombatAttackGoal::default()
    );
}

#[test]
fn cloning_counts_a_second_attacker_and_holds_its_own_reference() {
    let mut w = world();
    let [attacker, target, _, _] = w.actors;
    let source = w.session().update(|world| {
        world.goals_mut().enable_fixture_orders();
        Some(world.goals_mut().alloc(crate::combat::goal_dispatch::GOAL_ATTACK_UNIT, false, 0))
    });
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| create(&mut w, source, attacker, target, true, sim_world));
    let destination =
        w.session().update(|sim_world| crate::units::goal_obj::clone_goal_in(w.session(), source, sim_world));
    assert_ne!(destination, source);
    w.session().inspect(|world| {
        let record = world.goals().get(destination).unwrap();
        assert_eq!((record.kind, record.b1c), (crate::combat::goal_dispatch::GOAL_ATTACK_UNIT, false));
    });
    assert_eq!(
        (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| attack_of_for(w.session.as_ref(), destination, sim_world))
            .convert,
        1
    );
    assert_eq!((w.attackers(), w.holders(target)), (2, 3));
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| destroy(&mut w, destination, sim_world));
    assert_eq!((w.attackers(), w.holders(target)), (1, 2));
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| destroy(&mut w, source, sim_world));
}

#[test]
fn multipart_attacks_count_once_and_preserve_the_original_destination() {
    let goal = Some(GoalId::fixture(0x7002));
    let mut w = world();
    let [attacker, target, complex, part] = w.actors;
    w.session().update(|world| {
        let next = world.units().id_of_handle(part);
        rec::unit_mut_in(world, UnitHandle::opt_u64(complex)).unwrap().complex.mNextPart = next;
        rec::unit_mut_in(world, UnitHandle::opt_u64(part)).unwrap().unit.mComplexUnit =
            world.units().id_of_handle(complex);
        world.player_mut(PlayerId::new(1).unwrap()).unwrap().kind.mKind =
            crate::units::player_kind::EeUnitsPlayerKindTag::Human;
        world.class_mut(ClassId::new(44)).unwrap().fields.mFamily = FAMILY_ANIMAL;
    });
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| create(&mut w, goal, attacker, target, false, sim_world));
    assert_eq!(w.attackers(), 0);
    assert_eq!(w.attacks().0, 0);
    let a = (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| attack_of_for(w.session.as_ref(), goal, sim_world));
    assert_eq!(a.target, part);
    assert_eq!(a.location[0], 5.5f32.to_bits());
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| destroy(&mut w, goal, sim_world));
    w.session().update(|world| {
        world.player_mut(PlayerId::new(1).unwrap()).unwrap().kind.mKind =
            crate::units::player_kind::EeUnitsPlayerKindTag::Plain;
    });
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| create(&mut w, goal, attacker, target, false, sim_world));
    assert_eq!(w.attackers(), 1);
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| destroy(&mut w, goal, sim_world));
    assert_eq!(w.attackers(), 0);
    w.session().update(|world| world.class_mut(ClassId::new(11)).unwrap().fields.mCategory = 0xd);
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| create(&mut w, goal, attacker, target, false, sim_world));
    assert_eq!(
        (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| attack_of_for(w.session.as_ref(), goal, sim_world))
            .target,
        target
    );
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| destroy(&mut w, goal, sim_world));
}

#[test]
fn set_target_replace_and_gate() {
    let goal = Some(GoalId::fixture(0x7003));
    let mut w = world();
    let [attacker, target, complex, part] = w.actors;
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| create(&mut w, goal, attacker, target, false, sim_world));
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| set_target(&mut w, goal, None, sim_world));
    assert_eq!(
        (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| attack_of_for(w.session.as_ref(), goal, sim_world))
            .tile,
        [-10000, -10000]
    );
    assert_eq!(w.holders(target), 1);
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| set_target(&mut w, goal, target, sim_world));
    let last = (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| attack_of_for(w.session.as_ref(), goal, sim_world))
        .tile;
    w.session().update(|world| world.units_mut().get_by_handle_mut(complex).unwrap().rts.mTileX = 987);
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| replace_unit(&mut w, goal, complex, complex, sim_world));
    assert_eq!(
        (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| attack_of_for(w.session.as_ref(), goal, sim_world))
            .tile,
        last
    );
    assert_eq!(
        (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| attack_of_for(w.session.as_ref(), goal, sim_world))
            .target,
        complex
    );
    assert_eq!((w.holders(target), w.holders(complex)), (1, 2));
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| replace_unit(&mut w, goal, attacker, part, sim_world));
    assert_eq!(
        (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| attack_of_for(w.session.as_ref(), goal, sim_world))
            .attacker,
        part
    );
    w.session().update(|world| {
        world.class_mut(ClassId::new(33)).unwrap().fields.mCategory = CATEGORY_GATE;
        let next = world.units().id_of_handle(part);
        rec::unit_mut_in(world, UnitHandle::opt_u64(complex)).unwrap().complex.mNextPart = next;
    });
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| retarget_gate_part(&mut w, goal, sim_world));
    assert_eq!(
        (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| attack_of_for(w.session.as_ref(), goal, sim_world))
            .target,
        part
    );
    assert_eq!((w.holders(complex), w.holders(part)), (1, 2));
    (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| goal_drop(w.session.as_ref(), goal, sim_world));
}

#[test]
fn firing_callback_can_replace_target_before_destination_commit() {
    let mut w = world();
    let goal = Some(GoalId::fixture(0x7005));
    let [attacker, target, _, next] = w.actors;
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| create(&mut w, goal, attacker, target, false, sim_world));
    w.session().update(|world| rec::unit_mut_in(world, UnitHandle::opt_u64(next)).unwrap().rts.mTileX = 23);
    w.retarget = Some((goal, next));
    let (out, _) = (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        destination(&mut w, (goal, crate::combat::goal_dispatch::GOAL_ATTACK_UNIT), attacker, [0; 3], sim_world)
    });
    let after = (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| attack_of_for(w.session.as_ref(), goal, sim_world));
    assert_eq!((after.target, after.tile[0], after.location), (next, 23, out));
    assert_eq!((w.holders(target), w.holders(next)), (1, 2));
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| destroy(&mut w, goal, sim_world));
}

#[test]
fn destination_leads_a_moving_target_and_keeps_a_partial_firing_point() {
    let goal = Some(GoalId::fixture(0x7004));
    let mut w = world();
    let [attacker, target, complex, _] = w.actors;
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| create(&mut w, goal, attacker, target, false, sim_world));
    let incoming = [2.0f32.to_bits(), 3.0f32.to_bits(), 4.0f32.to_bits()];
    let (out, _) = (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        destination(&mut w, (goal, crate::combat::goal_dispatch::GOAL_ATTACK_UNIT), attacker, incoming, sim_world)
    });
    assert_eq!(out, [2.0f32.to_bits(), 3.0f32.to_bits(), 7.0f32.to_bits()]);
    assert_eq!(
        (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| attack_of_for(w.session.as_ref(), goal, sim_world))
            .location,
        out
    );
    w.session().update(|world| {
        rec::unit_mut_in(world, UnitHandle::opt_u64(complex)).unwrap().complex.mVelocity = 0.5;
        let u = rec::unit_mut_in(world, UnitHandle::opt_u64(target)).unwrap();
        u.physical_model.location.m[0][3] = 8.5;
        u.physical_model.location.m[1][3] = 9.5;
        u.physical_model.location.m[2][3] = 2.0;
        u.rts.mTileX = 8;
        u.rts.mTileY = 9;
    });
    let (out, _) = (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        destination(&mut w, (goal, crate::combat::goal_dispatch::GOAL_ATTACK_UNIT), attacker, incoming, sim_world)
    });
    assert_eq!(out, [8.5f32, 9.5, 2.0].map(f32::to_bits));
    assert_eq!(
        (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| attack_of_for(w.session.as_ref(), goal, sim_world))
            .tile,
        [8, 9]
    );
    assert_eq!(w.told, Some((attacker, out)));
    (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| goal_drop(w.session.as_ref(), goal, sim_world));
}

#[test]
fn suits_an_enemy_target() {
    let goal = Some(GoalId::fixture(0x7005));
    let w = world();
    let one = PlayerId::new(1).unwrap();
    let two = PlayerId::new(2).unwrap();
    let shooter = ClassId::new(0);
    let victim = ClassId::new(1);
    let (attacker, target) = w.session().update(|world| {
        let mut own = Box::new(Player::new());
        own.rts.mPlayerID = 1;
        own.saved.mEnemies[3] = 1;
        let mut other = Box::new(Player::new());
        other.rts.mPlayerID = 3;
        world.set_player(one, own);
        world.set_player(two, other);
        let mut class = UnitClass::new();
        class.fields.mAmmoType = -1;
        world.unit_classes_mut().insert(shooter, class);
        world.unit_classes_mut().insert(victim, UnitClass::new());
        let mut add = |player, class| {
            let mut unit = Box::new(crate::world::Unit::new(true));
            unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            unit.rts.mPlayer = Some(player);
            unit.unit.mUnitClass = Some(class);
            world.units_mut().insert(unit, false).1
        };
        (add(one, shooter), add(two, victim))
    });
    w.session().update(|sim_world| {
        put(
            w.session(),
            goal,
            EeCombatAttackGoal {
                attacker: UnitHandle::from_u64(attacker),
                target: UnitHandle::from_u64(target),
                ..Default::default()
            },
            sim_world,
        )
    });
    let suits = |sim_world: &crate::World| {
        read_goal(w.session(), goal, |record| record.suits(UnitHandle::from_u64(attacker)), sim_world)
    };
    assert!(w.session().inspect(|world| suits(world)), "enemy is identified by saved player ID");
    w.session().update(|world| world.units_mut().get_by_handle_mut(attacker).unwrap().rts.mPlayer = Some(two));
    assert!(!w.session().inspect(|world| suits(world)), "same player");
    w.session().update(|world| {
        world.units_mut().get_by_handle_mut(attacker).unwrap().rts.mPlayer = Some(one);
        world.player_mut(one).unwrap().saved.mEnemies[3] = 0;
    });
    assert!(!w.session().inspect(|world| suits(world)), "not at war");
    w.session().update(|world| {
        world.player_mut(one).unwrap().saved.mEnemies[3] = 1;
        world.class_mut(shooter).unwrap().fields.mAmmoType = 0;
        world.class_mut(victim).unwrap().fields.mFamily = 0;
    });
    assert!(!w.session().inspect(|world| suits(world)), "missing damage row");
    w.session().update(|world| {
        world.unit_classes_mut().damage =
            crate::combat::damage_table::DamageTables::build(&[[100; crate::combat::DAMAGE_COLUMNS]], 1., 1., 1.);
    });
    assert!(w.session().inspect(|world| suits(world)));
    w.session().update(|world| world.class_mut(victim).unwrap().fields.mIsFlare = true);
    assert!(!w.session().inspect(|world| suits(world)), "flare");
    (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| goal_drop(w.session.as_ref(), goal, sim_world));
    assert!(!w.session().inspect(|world| suits(world)), "no target");
}

#[test]
fn save_and_checksum_distinguish_absent_and_unresolved_handles() {
    let sim_world = &mut crate::World::new();
    let mut w = world();
    let goal = Some(GoalId::fixture(0x70ff));
    for (handle, expected) in [(None, NO_ID), (UnitHandle::from_raw(0xdead), 0)] {
        put(
            w.session(),
            goal,
            EeCombatAttackGoal { attacker: handle, target: handle, ..Default::default() },
            sim_world,
        );
        assert_eq!(checksum(&mut w, goal, sim_world), 0);
        w.file.fields.clear();
        assert_eq!(save(&mut w, goal, false, true, sim_world), 0);
        assert_eq!(&w.file.fields[..2], &[Field::U32(expected), Field::U32(expected)]);
    }
}

#[test]
fn save_load_round_trip_with_and_without_the_live_state() {
    let goal = Some(GoalId::fixture(0x7006));
    let mut w = world();
    let [attacker, target, _, _] = w.actors;
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| create(&mut w, goal, attacker, target, true, sim_world));
    let mut a = (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| attack_of_for(w.session.as_ref(), goal, sim_world));
    a.sidestep = 2;
    (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| put(w.session.as_ref(), goal, a, sim_world));
    assert_eq!(
        (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| save(&mut w, goal, true, false, sim_world)),
        0
    );
    assert_eq!(
        w.file.fields,
        [
            Field::U32(22),
            Field::U32(11),
            Field::I32(a.tile[0]),
            Field::I32(a.tile[1]),
            Field::Bool(true),
            Field::Float(a.location[0]),
            Field::Float(a.location[1]),
            Field::Float(a.location[2]),
            Field::U32(2)
        ]
    );
    let loaded = Some(GoalId::fixture(0x7007));
    (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| create_empty(w.session.as_ref(), loaded, sim_world));
    assert_eq!(
        (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| load(&mut w, loaded, 0, 0x110, true, sim_world)),
        0
    );
    let b = (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| attack_of_for(w.session.as_ref(), loaded, sim_world));
    assert_eq!((b.target, b.attacker, b.saved), (None, None, Some(SavedAttack { target: 22, attacker: 11 })));
    assert_eq!((b.tile, b.convert, b.location, b.sidestep), (a.tile, 1, a.location, 2));
    // RepairPointers: the ids back to units, the target referenced, the attack counted
    assert_eq!(
        (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| repair(&mut w, loaded, true, sim_world)),
        0
    );
    let b = (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| attack_of_for(w.session.as_ref(), loaded, sim_world));
    assert_eq!((b.target, b.attacker, b.saved), (target, attacker, None));
    assert_eq!(w.holders(target), 3);
    assert_eq!(w.attackers(), 1, "repair restores the saved count without incrementing it");
    // a dead target without the ghosts' format: -1, and RepairPointers clears both
    w.session().update(|world| rec::unit_mut_in(world, UnitHandle::opt_u64(target)).unwrap().unit.mHitPoints = 0);
    w.file.fields.clear();
    assert_eq!(
        (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| save(&mut w, goal, false, false, sim_world)),
        0
    );
    assert_eq!(w.file.fields.len(), 5, "no live state");
    assert_eq!(w.file.fields[0], Field::U32(u32::MAX));
    w.file.read_at = 0;
    let old = Some(GoalId::fixture(0x7008));
    (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| create_empty(w.session.as_ref(), old, sim_world));
    // a save before 0.238 has no convert flag
    w.file.fields.remove(4);
    assert_eq!(
        (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| load(&mut w, old, 0, 0xed, false, sim_world)),
        0
    );
    assert_eq!(
        (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| attack_of_for(w.session.as_ref(), old, sim_world))
            .convert,
        0
    );
    assert_eq!(
        (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| repair(&mut w, old, false, sim_world)),
        3
    );
    assert_eq!(
        (
            (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| attack_of_for(w.session.as_ref(), old, sim_world))
                .target,
            (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| attack_of_for(w.session.as_ref(), old, sim_world))
                .attacker
        ),
        (None, None)
    );
    // a failed read stops at its place
    w.file.read_at = 0;
    w.file.fail_at = Some(1);
    let failed = Some(GoalId::fixture(0x7009));
    (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| create_empty(w.session.as_ref(), failed, sim_world));
    assert_eq!(
        (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| load(&mut w, failed, 0, 0x110, false, sim_world)),
        3
    );
    assert_eq!(
        (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| attack_of_for(w.session.as_ref(), failed, sim_world))
            .saved,
        Some(SavedAttack { target: 0xffff_ffff, attacker: 0 })
    );
    for g in [goal, loaded, old, failed] {
        (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| goal_drop(w.session.as_ref(), g, sim_world));
    }
}

#[test]
fn the_checksum_sums_bits_ids_and_tile() {
    let goal = Some(GoalId::fixture(0x700a));
    let mut w = world();
    let [attacker, target, _, _] = w.actors;
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| create(&mut w, goal, attacker, target, false, sim_world));
    let a = (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| attack_of_for(w.session.as_ref(), goal, sim_world));
    let want = (a.location[0] as i32)
        .wrapping_add(a.location[1] as i32)
        .wrapping_add(a.location[2] as i32)
        .wrapping_add(11)
        .wrapping_add(22)
        .wrapping_add(5 + 6);
    assert_eq!(
        (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| checksum(&mut w, goal, sim_world)),
        want
    );
    (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| goal_drop(w.session.as_ref(), goal, sim_world));
}

#[test]
fn a_sidestep_updates_both_counters_even_when_the_goals_alias() {
    let mut world = crate::World::new();
    let attack = world.goals_mut().alloc(crate::combat::goal_dispatch::GOAL_ATTACK_UNIT, true, 0);
    let goal = world.goals_mut().get_mut(attack).unwrap();
    goal.path_attempts = i32::MAX;
    goal.state = GoalKind::AttackUnit(EeCombatAttackGoal {
        target: UnitHandle::from_raw(77),
        sidestep: u32::MAX,
        ..Default::default()
    });
    Sidestep::Completed { path: Some(attack) }.apply_in(&mut world, Some(attack));
    assert_eq!(world.goals().get(attack).unwrap().path_attempts, i32::MAX.wrapping_add(8));
    for (step, expected) in [(None, 0), (Some(Sidestep::Blocked), 1), (Some(Sidestep::Reset), 0)] {
        if let Some(step) = step {
            step.apply_in(&mut world, Some(attack));
        }
        let GoalKind::AttackUnit(state) = &world.goals().get(attack).unwrap().state else { panic!() };
        assert_eq!((state.target, state.sidestep), (UnitHandle::from_raw(77), expected));
    }
}

fn save(h: &mut impl GoalHost, goal: Option<GoalId>, live: bool, ghosts: bool, sim_world: &crate::World) -> i32 {
    let snapshot = read_goal(h.session(), goal, AttackSnapshot::from_record, sim_world);
    save_snapshot(h, snapshot, live, ghosts)
}
fn load(
    h: &mut impl GoalHost,
    goal: Option<GoalId>,
    major: u32,
    minor: u32,
    live: bool,
    sim_world: &mut crate::World,
) -> i32 {
    let state = attack_of_for(h.session(), goal, sim_world);
    load_snapshot(h, goal, state, (major, minor), live, sim_world)
}
