use super::*;
use crate::combat::goal_objects::test_file::Field;
use crate::combat::goal_objects::test_file::File;
use crate::combat::goal_objects::Attacker;
use crate::units::goal_obj::GoalFile;
use std::collections::BTreeMap;

/// A mock world of units by handle: tile, location tile, complex unit, parts, flags, family, category, hit points,
/// id, a file and the last group notification.
#[derive(Default)]
struct World {
    session: crate::world::game_hooks::TestOwner,
    units: BTreeMap<u64, Unit>,
    file: File<3>,
    told: Option<(u64, [u32; 3])>,
    attacks: BTreeMap<u64, (u32, i32)>,
}

#[derive(Clone, Default)]
struct Unit {
    on_tile: bool,
    tile: [i32; 2],
    complex: u64,
    parts: u8,
    flags: Attacker,
    family: u32,
    category: u32,
    hp: i32,
    id: u32,
    attackers: u32,
    refs: i32,
    velocity: f32,
}

impl World {
    fn unit(&mut self, h: u64) -> &mut Unit {
        self.units.entry(h).or_default()
    }
}

impl GoalHost for World {
    fn session(&self) -> &dyn crate::world::game_hooks::GameWorld {
        &self.session
    }
    fn file(&mut self) -> impl GoalFile + '_ {
        &mut self.file
    }
    fn allocate_goal(&mut self, _kind: u8, _arg: bool) -> u64 {
        panic!("unexpected goal allocation")
    }
    fn on_tile(&mut self, u: u64) -> bool {
        self.unit(u).on_tile
    }
    fn complex(&mut self, u: u64) -> u64 {
        self.unit(u).complex
    }
    fn attacker(&mut self, u: u64) -> Attacker {
        self.unit(u).flags
    }
    fn attackers(&mut self, u: u64) -> u32 {
        self.unit(u).attackers
    }
    fn add_attacker(&mut self, u: u64) {
        self.unit(u).attackers += 1;
    }
    fn remove_attacker(&mut self, u: u64) {
        self.unit(u).attackers -= 1;
    }
    fn linked_parts(&mut self, u: u64) -> u8 {
        self.unit(u).parts
    }
    fn attack_part(&mut self, _: u64, _: u64) -> u64 {
        0x900
    }
    fn verify_target(&mut self, _: u64, _: u64) {}
    fn reference(&mut self, u: u64) {
        self.unit(u).refs += 1;
    }
    fn dereference(&mut self, u: u64) {
        self.unit(u).refs -= 1;
    }
    fn tile(&mut self, u: u64) -> [i32; 2] {
        self.unit(u).tile
    }
    fn category(&mut self, u: u64) -> u32 {
        self.unit(u).category
    }
    fn hit_points(&mut self, u: u64) -> i32 {
        self.unit(u).hp
    }
    fn unit_id(&mut self, u: u64) -> u32 {
        self.unit(u).id
    }
    fn attack_activity(&mut self, u: u64, target: u64, activity: AttackActivity) {
        if !activity.counts(self.unit(target).family) {
            return;
        }
        let e = self.attacks.entry(u).or_default();
        if activity == AttackActivity::End {
            e.0 -= 1;
            if e.0 == 0 {
                e.1 = 1;
            }
        } else {
            if e.0 == 0 && activity != (AttackActivity::Restore { live: true }) {
                e.1 = 2;
            }
            e.0 += 1;
        }
    }
    fn restore_attacker(&mut self, id: u32, target: u64, live: bool) -> u64 {
        let unit = self.restore_target(id);
        if unit != 0 {
            self.attack_activity(unit, target, AttackActivity::Restore { live });
        }
        unit
    }
    fn restore_target(&mut self, id: u32) -> u64 {
        self.units.iter().find(|(_, u)| u.id == id).map_or(0, |(handle, _)| *handle)
    }
    fn velocity(&mut self, u: u64) -> f32 {
        self.unit(u).velocity
    }
    fn attack_position(&mut self, _: u64, _: u64, firing: bool, point: &mut [f32; 3]) {
        if firing {
            point[2] = 7.0;
        } else {
            *point = [1.; 3];
        }
    }
    fn tell_group(&mut self, u: u64, point: [u32; 3]) {
        self.told = Some((u, point));
    }
}

const ATTACKER: u64 = 0x100;
const TARGET: u64 = 0x200;
const COMPLEX: u64 = 0x300;

fn world() -> World {
    let mut w = World::default();
    *w.unit(ATTACKER) = Unit { id: 11, tile: [3, 4], ..Default::default() };
    *w.unit(TARGET) =
        Unit { on_tile: true, complex: COMPLEX, id: 22, hp: 50, family: 1, tile: [5, 6], ..Default::default() };
    *w.unit(COMPLEX) = Unit { id: 22, ..Default::default() };
    w
}

#[test]
fn create_counts_references_and_tiles_and_destroy_undoes_them() {
    let goal = 0x7001;
    let mut w = world();
    create(&mut w, goal, ATTACKER, TARGET, true);
    let a = attack_of_for(&w.session, goal);
    assert_eq!((a.attacker, a.target, a.tile, a.convert, a.sidestep), (ATTACKER, TARGET, [5, 6], 1, 0));
    assert_eq!(a.location, [5.5f32.to_bits(), 6.5f32.to_bits(), 0]);
    assert_eq!(w.units[&TARGET].refs, 1);
    assert_eq!(w.units[&COMPLEX].attackers, 1, "an AI attacker that is no projectile");
    assert_eq!(w.attacks[&ATTACKER], (1, 2), "the first attack: combat state 2");
    destroy(&mut w, goal);
    assert_eq!(w.units[&TARGET].refs, 0);
    assert_eq!(w.units[&COMPLEX].attackers, 0);
    assert_eq!(w.attacks[&ATTACKER], (0, 1), "the last attack ended: combat state 1");
    assert_eq!(attack_of_for(&w.session, goal), EeCombatAttackGoal::default(), "the record went");
}

#[test]
fn a_human_attacker_counts_no_attacker_and_an_animal_no_attack_and_a_carrier_gives_its_part() {
    let goal = 0x7002;
    let mut w = world();
    w.unit(ATTACKER).flags.human = true;
    // the attack part is the target the family is read of
    w.unit(0x900).family = FAMILY_ANIMAL;
    w.unit(COMPLEX).parts = 1;
    create(&mut w, goal, ATTACKER, TARGET, false);
    assert_eq!(w.units[&COMPLEX].attackers, 0);
    assert!(!w.attacks.contains_key(&ATTACKER));
    let a = attack_of_for(&w.session, goal);
    assert_eq!(a.target, 0x900, "the carrier's attack part");
    // the location is the original target's tile centre
    assert_eq!(a.location[0], 5.5f32.to_bits());
    goal_drop(&w.session, goal);
    // a priest takes the carrier itself
    let mut w = world();
    w.unit(ATTACKER).flags = Attacker { priest: true, ..Default::default() };
    w.unit(COMPLEX).parts = 1;
    create(&mut w, goal, ATTACKER, TARGET, false);
    assert_eq!(attack_of_for(&w.session, goal).target, TARGET);
    goal_drop(&w.session, goal);
}

#[test]
fn set_target_replace_and_gate() {
    let goal = 0x7003;
    let mut w = world();
    create(&mut w, goal, ATTACKER, TARGET, false);
    set_target(&mut w, goal, 0);
    assert_eq!(attack_of_for(&w.session, goal).tile, [-10000, -10000]);
    assert_eq!(w.units[&TARGET].refs, 0);
    set_target(&mut w, goal, TARGET);
    replace_unit(&mut w, goal, COMPLEX, 0x400);
    assert_eq!(attack_of_for(&w.session, goal).target, 0x400);
    assert_eq!((w.units[&TARGET].refs, w.units[&0x400].refs), (0, 1));
    replace_unit(&mut w, goal, ATTACKER, 0x500);
    assert_eq!(attack_of_for(&w.session, goal).attacker, 0x500);
    w.unit(0x400).category = CATEGORY_GATE;
    retarget_gate_part(&mut w, goal);
    assert_eq!(attack_of_for(&w.session, goal).target, 0x900);
    goal_drop(&w.session, goal);
}

#[test]
fn destination_leads_a_moving_target_and_keeps_a_partial_firing_point() {
    let goal = 0x7004;
    let mut w = world();
    create(&mut w, goal, ATTACKER, TARGET, false);
    let incoming = [2.0f32.to_bits(), 3.0f32.to_bits(), 4.0f32.to_bits()];
    let out = destination(&mut w, goal, ATTACKER, incoming);
    assert_eq!(out, [2.0f32.to_bits(), 3.0f32.to_bits(), 7.0f32.to_bits()], "firing: the caller's x, y kept");
    assert_eq!(attack_of_for(&w.session, goal).location, out);
    w.unit(COMPLEX).velocity = 0.5;
    w.unit(TARGET).tile = [8, 9];
    let out = destination(&mut w, goal, ATTACKER, incoming);
    assert_eq!(out, [1.0f32.to_bits(); 3]);
    assert_eq!(attack_of_for(&w.session, goal).tile, [8, 9], "the target's tile updated");
    assert_eq!(w.told, Some((ATTACKER, out)));
    goal_drop(&w.session, goal);
}

#[test]
fn suits_an_enemy_target() {
    let goal = 0x7005;
    let mut w = world();
    use crate::ids::{ClassId, PlayerId};
    use crate::world::{Player, UnitClass};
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
    put(w.session(), goal, EeCombatAttackGoal { attacker, target, ..Default::default() });
    assert!(suits(&mut w, goal, attacker), "enemy is identified by saved player ID");
    w.session().update(|world| world.units_mut().get_by_handle_mut(attacker).unwrap().rts.mPlayer = Some(two));
    assert!(!suits(&mut w, goal, attacker), "same player");
    w.session().update(|world| {
        world.units_mut().get_by_handle_mut(attacker).unwrap().rts.mPlayer = Some(one);
        world.player_mut(one).unwrap().saved.mEnemies[3] = 0;
    });
    assert!(!suits(&mut w, goal, attacker), "not at war");
    w.session().update(|world| {
        world.player_mut(one).unwrap().saved.mEnemies[3] = 1;
        world.class_mut(shooter).unwrap().fields.mAmmoType = 0;
        world.class_mut(victim).unwrap().fields.mFamily = 0;
    });
    assert!(!suits(&mut w, goal, attacker), "missing damage row");
    w.session().update(|world| {
        world.unit_classes_mut().damage =
            crate::combat::damage_table::DamageTables::build(&[[100; crate::combat::DAMAGE_COLUMNS]], 1., 1., 1.);
    });
    assert!(suits(&mut w, goal, attacker));
    w.session().update(|world| world.class_mut(victim).unwrap().fields.mIsFlare = true);
    assert!(!suits(&mut w, goal, attacker), "flare");
    goal_drop(&w.session, goal);
    assert!(!suits(&mut w, goal, attacker), "no target");
}

#[test]
fn save_load_round_trip_with_and_without_the_live_state() {
    let goal = 0x7006;
    let mut w = world();
    create(&mut w, goal, ATTACKER, TARGET, true);
    let mut a = attack_of_for(&w.session, goal);
    a.sidestep = 2;
    put(&w.session, goal, a);
    assert_eq!(save(&mut w, goal, true, false), 0);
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
    let loaded = 0x7007;
    create_empty(&w.session, loaded);
    assert_eq!(load(&mut w, loaded, 0, 0x110, true), 0);
    let b = attack_of_for(&w.session, loaded);
    assert_eq!((b.target, b.attacker, b.tile, b.convert, b.location, b.sidestep), (22, 11, a.tile, 1, a.location, 2));
    // RepairPointers: the ids back to units, the target referenced, the attack counted
    assert_eq!(repair(&mut w, loaded, true), 0);
    let b = attack_of_for(&w.session, loaded);
    assert_eq!((b.target, b.attacker), (TARGET, ATTACKER));
    assert_eq!(w.units[&TARGET].refs, 2);
    // a dead target without the ghosts' format: -1, and RepairPointers clears both
    w.unit(TARGET).hp = 0;
    w.file.fields.clear();
    assert_eq!(save(&mut w, goal, false, false), 0);
    assert_eq!(w.file.fields.len(), 5, "no live state");
    assert_eq!(w.file.fields[0], Field::U32(u32::MAX));
    w.file.read_at = 0;
    let old = 0x7008;
    create_empty(&w.session, old);
    // a save before 0.238 has no convert flag
    w.file.fields.remove(4);
    assert_eq!(load(&mut w, old, 0, 0xed, false), 0);
    assert_eq!(attack_of_for(&w.session, old).convert, 0);
    assert_eq!(repair(&mut w, old, false), 3);
    assert_eq!((attack_of_for(&w.session, old).target, attack_of_for(&w.session, old).attacker), (0, 0));
    // a failed read stops at its place
    w.file.read_at = 0;
    w.file.fail_at = Some(1);
    let failed = 0x7009;
    create_empty(&w.session, failed);
    assert_eq!(load(&mut w, failed, 0, 0x110, false), 3);
    assert_eq!(
        (attack_of_for(&w.session, failed).target, attack_of_for(&w.session, failed).attacker),
        (0xffff_ffff, 0)
    );
    for g in [goal, loaded, old, failed] {
        goal_drop(&w.session, g);
    }
}

#[test]
fn the_checksum_sums_bits_ids_and_tile() {
    let goal = 0x700a;
    let mut w = world();
    create(&mut w, goal, ATTACKER, TARGET, false);
    let a = attack_of_for(&w.session, goal);
    let want = (a.location[0] as i32)
        .wrapping_add(a.location[1] as i32)
        .wrapping_add(a.location[2] as i32)
        .wrapping_add(11)
        .wrapping_add(22)
        .wrapping_add(5 + 6);
    assert_eq!(checksum(&mut w, goal), want);
    goal_drop(&w.session, goal);
}

#[test]
fn a_sidestep_updates_both_counters_even_when_the_goals_alias() {
    let mut world = crate::World::new();
    let attack = world.goals_mut().alloc(crate::combat::goal_dispatch::GOAL_ATTACK_UNIT, true, 0);
    let raw = attack.to_raw();
    let goal = world.goals_mut().get_mut(attack).unwrap();
    goal.path_attempts = i32::MAX;
    goal.state = GoalKind::AttackUnit(EeCombatAttackGoal { target: 77, sidestep: u32::MAX, ..Default::default() });
    Sidestep::Completed { path: raw }.apply_in(&mut world, raw);
    assert_eq!(world.goals().get(attack).unwrap().path_attempts, i32::MAX.wrapping_add(8));
    for (step, expected) in [(None, 0), (Some(Sidestep::Blocked), 1), (Some(Sidestep::Reset), 0)] {
        if let Some(step) = step {
            step.apply_in(&mut world, raw);
        }
        let GoalKind::AttackUnit(state) = &world.goals().get(attack).unwrap().state else { panic!() };
        assert_eq!((state.target, state.sidestep), (77, expected));
    }
}
