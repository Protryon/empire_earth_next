//! The unit's stats set by `Init` over a local [`crate::World`]: the upgrade of the player `Init` was given.

use super::*;
use crate::ids::{ClassId, PlayerId, StatsHandle, UnitHandle};
use crate::world::game_hooks::{with_world, with_world_mut};
use crate::world::player::Player;
use crate::world::unit::Unit;
use crate::world::unit_class::UnitClass;

/// The upgrades (fake addresses) at unit type 2 of the old world's player 1 and of the reload's.
const OLD_UPGRADE: Option<StatsHandle> = Some(StatsHandle::fixture(0x0a1d_0000));
const NEW_UPGRADE: Option<StatsHandle> = Some(StatsHandle::fixture(0x0e40_0000));

fn player(upgrade: Option<StatsHandle>) -> Box<Player> {
    let mut p = Box::new(Player::new());
    p.rts.player_id = PlayerId::new(1).unwrap();
    p.objects.upgrades = vec![None, None, upgrade];
    p
}

fn stats(unit: UnitHandle) -> Option<StatsHandle> {
    with_world(|w| crate::units::rec::unit_in(w, unit).unwrap().unit.stats)
}

/// A reload (`ReloadSavedGame`) loads its game state while the old world is up: the loaded player 1 is staged but
/// the world's slot 1 is still the old world's player, freed by the clear that follows. A loaded unit's `Init`
/// (`mPlayer = player; mStats = mPlayer->mUnitClassUpgrades[type]`) must take the loaded player's upgrade, not the
/// upgrade of whatever player its id names (the scenario editor's Return to Editor read a freed upgrade's model).
#[test]
fn init_stats_are_the_given_players_while_a_reload_shares_the_id() {
    let id = PlayerId::new(1).unwrap();
    let class = ClassId::new(3);
    let loaded = player(NEW_UPGRADE);
    let (loaded_handle, unit) = with_world_mut(|w| {
        let mut c = UnitClass::new();
        c.fields.unit_type = ClassId::new(2);
        w.unit_classes_mut().insert(class, c);
        w.set_player(id, player(OLD_UPGRADE));
        let loaded_handle = w.register_unplaced_player(loaded);
        w.stage_player(id, loaded_handle); // occupied: the old player still answers the id
        let (uid, handle) = w.units_mut().insert(Box::new(Unit::new(true)), true);
        let u = w.units_mut().get_mut(uid).unwrap();
        u.rts.player = Some(id);
        u.unit.unit_class = Some(class);
        (loaded_handle, handle)
    });
    assert_eq!(with_world(|w| w.player_key(id)), with_world(|w| w.player(id).unwrap().key()));

    assert_eq!(with_world_mut(|w| assign_stats_in(w, unit, Some(loaded_handle))), Some(()));
    assert_eq!(stats(unit), NEW_UPGRADE);
    // without a player given: the unit's own player (the id's)
    assert_eq!(with_world_mut(|w| assign_stats_in(w, unit, None)), Some(()));
    assert_eq!(stats(unit), OLD_UPGRADE);
    with_world_mut(|w| {
        let _ = w.take_player_by_addr(loaded_handle);
        w.clear();
    });
}

#[test]
fn local_arena_views_and_launcher_upgrades_use_only_the_supplied_world() {
    let mut w = crate::World::new();
    let id = PlayerId::new(1).unwrap();
    let normal = ClassId::new(3);
    let launcher = ClassId::new(4);
    for (class, ty) in [(normal, 2), (launcher, 1)] {
        let mut c = UnitClass::new();
        c.fields.unit_type = ClassId::new(ty as u16);
        w.unit_classes_mut().insert(class, c);
    }
    let mut owner = player(OLD_UPGRADE);
    let mut upgrade = crate::world::unit_class_upgrade::UnitClassUpgrade::new(Some(launcher));
    upgrade.fields.launch_speed = 17.5;
    owner.objects.upgrades[1] = Some(w.register_upgrade(upgrade));
    w.set_player(id, owner);
    let (uid, handle) = w.units_mut().insert(Box::new(Unit::new(true)), true);
    let u = w.units_mut().get_mut(uid).unwrap();
    u.rts.player = Some(id);
    u.unit.unit_class = Some(normal);
    u.complex.launcher_class = Some(launcher);
    assert_eq!(crate::world::UnitView::from_world_handle(&w, handle).unwrap().key(), handle);
    assert_eq!(class_upgrade_in(&w, handle, None), Some(OLD_UPGRADE));
    let shot = launcher_in(&w, handle).unwrap();
    assert_eq!(shot.unit_type, ClassId::new(1));
    assert_eq!(shot.speed, Some(17.5));
    w.player_mut(id).unwrap().objects.upgrades.clear();
    assert_eq!(class_upgrade_in(&w, handle, None), Some(None));
    assert_eq!(launcher_in(&w, handle).unwrap().speed, None);
    w.units_mut().remove(uid);
    assert!(crate::world::UnitView::from_world_handle(&w, handle).is_none());
    assert_eq!(class_upgrade_in(&w, handle, None), None);
}

#[test]
fn class_and_upgrade_queries_distinguish_missing_slots_from_empty_upgrades() {
    let mut w = crate::World::new();
    let id = ClassId::new(2);
    let mut class = UnitClass::new();
    class.fields.technology = Some(TechnologyId::new(1025));
    class.fields.weight = 2;
    class.fields.unit_type = ClassId::new(0x313);
    class.fields.ai_kind = crate::unit_ids::AiKind::HERO;
    let handle = w.unit_classes_mut().insert(id, class);
    let up = w.register_upgrade(crate::world::UnitClassUpgrade::new(Some(id)));
    let p = w.register_unplaced_player(player(Some(up)));
    for missing in [1, 3, u16::MAX].map(ClassId::new) {
        assert!(ClassAt(missing).read(&w, Some(p)).is_none());
        let order = ImprovementOrder { unit_type: missing, kind: EEImprovementKind::kImprovementGunArmor };
        assert!(Quote(order).read(&w, Some(p)).is_none());
    }
    let c = ClassAt(id).read(&w, Some(p)).unwrap();
    assert_eq!(
        c,
        Class {
            handle: Some(handle),
            tech: Some(TechnologyId::new(1025)),
            weight: 2,
            population: 2,
            teleporter: true,
            hero: true,
            improvements: false
        }
    );
    assert_eq!(UpgradeAt(3).read(&w, Some(p)), None);
    assert_eq!(UpgradeAt(1).read(&w, Some(p)), Some(None));
    assert_eq!(UpgradeAt(2).read(&w, Some(p)), Some(Some(ClassId::new(0x313))));
}

#[test]
fn improvement_reads_the_upgrades_linked_class_and_copies_its_values() {
    let mut w = crate::World::new();
    let mut source = UnitClass::new();
    source.fields.flight_time = 11;
    w.unit_classes_mut().insert(ClassId::new(2), source);
    let linked = ClassId::new(3);
    let mut class = UnitClass::new();
    class.fields.attack = 7;
    w.unit_classes_mut().insert(linked, class);
    let mut upgrade = crate::world::UnitClassUpgrade::new(Some(linked));
    upgrade.levels[1] = 3;
    upgrade.total_cost = 90;
    upgrade.fields.flight_time = 13;
    upgrade.fields.power = 15;
    upgrade.fields.max_hit_points = 18;
    let up = w.register_upgrade(upgrade);
    let p = w.register_unplaced_player(player(Some(up)));
    let attack = EEImprovementKind::kImprovementAttack;
    let order = ImprovementOrder { unit_type: ClassId::new(2), kind: attack };
    let limits = |w: &crate::World| UpgradeStats(order.unit_type).read(w, Some(p));
    assert_eq!(limits(&w), Some(UpgradeLimits { capacity: Capacity::Flight(13), hit_points: 18 }));
    for no_flight in [0, -1] {
        w.class_mut(order.unit_type).unwrap().fields.flight_time = no_flight;
        assert_eq!(limits(&w), Some(UpgradeLimits { capacity: Capacity::Power(15), hit_points: 18 }));
    }
    w.class_mut(order.unit_type).unwrap().fields.flight_time = 11;
    assert_eq!(UpgradeLevel(order).read(&w, Some(p)), Some(3));
    let (address, q) = Quote(order).read(&w, Some(p)).unwrap();
    assert_eq!(address, None);
    let mut table = ee_data::tables::upgrade_default();
    table.max_level = 5;
    table.factors[1].offset = 0.5;
    table.factors[1].scale = 1.5;
    table.factors[12] = table.factors[1];
    assert_eq!(
        q.priced(attack, Some(&table), 20),
        Improvement {
            can_upgrade: true,
            cost: 2,
            total: 90,
            level: 3,
            max_level: 5,
            points_max: 20,
            step: 0.5,
            factor: 1.5
        }
    );
    let repair = q.priced(EEImprovementKind::kImprovementRepair, Some(&table), 20);
    assert_eq!((repair.step, repair.factor), (0., 1.5));
    let missing = q.priced(attack, None, 20);
    assert_eq!((missing.step, missing.factor, missing.max_level), (0., 0., 0));
    w.player_by_handle_mut(p).unwrap().objects.upgrades.clear();
    assert_eq!(Quote(order).read(&w, Some(p)), None);
    assert_eq!(UpgradeLevel(order).read(&w, Some(p)), None);
}

/// The cheat that researches everything and the HUD ask for the offer: a class that no technology makes has none.
#[test]
fn a_class_without_a_technology_offers_no_improvement() {
    let mut w = crate::World::new();
    let id = ClassId::new(2);
    let mut class = UnitClass::new();
    class.fields.attack = 7;
    class.fields.technology = Some(TechnologyId::new(1025));
    w.unit_classes_mut().insert(id, class);
    let up = w.register_upgrade(crate::world::UnitClassUpgrade::new(Some(id)));
    let p = w.register_unplaced_player(player(Some(up)));
    let order = ImprovementOrder { unit_type: id, kind: EEImprovementKind::kImprovementAttack };
    let offer = order.read(&w, Some(p)).expect("an offer for a class with a technology");
    assert_eq!(offer.tech, TechnologyId::new(1025));
    w.unit_classes_mut().get_mut(id).unwrap().fields.technology = None;
    assert!(order.read(&w, Some(p)).is_none());
}

#[test]
fn production_and_node_queries_copy_inputs_before_reentry() {
    let mut world = crate::World::new();
    let pid = PlayerId::new(1).unwrap();
    world.set_player(pid, player(None));
    let mut source = UnitClass::new();
    source.fields.technology = Some(TechnologyId::new(1025));
    let source_id = ClassId::new(3);
    let class = world.unit_classes_mut().insert(source_id, source);
    let made = world.unit_classes_mut().insert(ClassId::new(4), UnitClass::new());
    let (uid, handle) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    let unit = world.units_mut().get_mut(uid).unwrap();
    unit.rts.player = Some(pid);
    unit.unit.unit_class = Some(source_id);
    unit.unit.complex_unit = Some(uid);
    let source = crate::units::unit_queries::UnitQueries { unit: handle, class: None };
    let production = source.resolve(&world).production(4);
    let node = UnitTechnology(handle).read(&world, None);
    world.units_mut().remove(uid);
    assert_eq!(
        production,
        Some(Production { producer_class: class, producer: Some(handle), product_class: Some(made) })
    );
    assert_eq!(source.resolve(&world).production(4), None);
    assert_eq!(node, Some((None, Some(TechnologyId::new(1025)))));
}

#[test]
fn research_skips_holes_but_visits_classes_without_an_upgrade() {
    let mut world = crate::World::new();
    let owner = world.register_unplaced_player(player(NEW_UPGRADE));
    let first = world.unit_classes_mut().insert(ClassId::new(2), UnitClass::new());
    let second = world.unit_classes_mut().insert(ClassId::new(4), UnitClass::new());
    assert_eq!(
        next_research_class(&world, Some(owner), 0),
        Some(ResearchClass { id: ClassId::new(2), class: first, upgrade: NEW_UPGRADE })
    );
    assert_eq!(
        next_research_class(&world, Some(owner), 3),
        Some(ResearchClass { id: ClassId::new(4), class: second, upgrade: None })
    );
    assert_eq!(next_research_class(&world, Some(owner), 5), None);
}

#[test]
fn table_bounds_and_class_presence_are_distinct_during_load() {
    let mut w = crate::World::new();
    let owner = {
        let mut class = UnitClass::new();
        class.fields.unit_type = ClassId::new(42);
        class.fields.is_complex = 1;
        w.unit_classes_mut().insert(ClassId::new(3), class);
        let mut pl = player(OLD_UPGRADE);
        pl.objects.upgrades.extend([None, NEW_UPGRADE]);
        w.register_unplaced_player(pl)
    };
    let hole = SlotAt(2).read(&w, Some(owner));
    assert_eq!((hole.count, hole.handle, hole.details, hole.upgrade), (4, None, None, OLD_UPGRADE));
    let present = SlotAt(3).read(&w, None);
    assert!(present.handle.is_some());
    assert_eq!(present.details, Some((ClassId::new(42), 1)));
    assert_eq!(SlotAt(4).read(&w, Some(owner)).upgrade, None);
    assert_eq!(SlotAt(usize::MAX).read(&w, None).details, None);
}

#[test]
fn unit_and_launcher_stats_require_a_live_upgrade() {
    use crate::world::UnitClassUpgrade;
    let (unit, weapon, base) = with_world_mut(|w| {
        let owner = PlayerId::new(1).unwrap();
        let [normal, launcher] = [1, 2].map(|ty| {
            let mut class = UnitClass::new();
            class.fields.unit_type = ClassId::new(ty as u16);
            let id = ClassId::new(ty as u16);
            w.unit_classes_mut().insert(id, class);
            id
        });
        let mut base = UnitClassUpgrade::new(Some(normal));
        base.fields.max_hit_points = 164;
        let mut weapon = UnitClassUpgrade::new(Some(launcher));
        weapon.fields.launch_speed = 25.5;
        let weapon = w.register_upgrade(weapon);
        let mut pl = player(Some(weapon));
        let base = w.register_upgrade(base);
        pl.objects.upgrades[1] = Some(base);
        w.set_player(owner, pl);
        let mut u = Box::new(Unit::new(true));
        u.rts.player = Some(owner);
        u.unit.unit_class = Some(normal);
        u.complex.launcher_class = Some(launcher);
        (w.units_mut().insert(u, false).1, weapon, base)
    });
    assert_eq!(with_world(|w| max_hit_points_in(w, unit)), Some(164));
    assert_eq!(with_world(|w| launcher_in(w, unit).unwrap().speed), Some(25.5));
    with_world_mut(|w| drop(w.remove_upgrade(weapon)));
    assert_eq!(with_world(|w| launcher_in(w, unit).unwrap().speed), None);
    with_world_mut(|w| {
        w.clear();
        drop(w.remove_upgrade(base));
        w.clear_unit_classes();
    });
}

#[test]
fn next_upgrade_skips_stale_slots_and_rechecks_the_table_after_changes() {
    let mut world = crate::World::new();
    let class = ClassId::new(3);
    world.unit_classes_mut().insert(class, UnitClass::new());
    let first = world.register_upgrade(crate::world::UnitClassUpgrade::new(None));
    let second = world.register_upgrade(crate::world::UnitClassUpgrade::new(Some(class)));
    let mut p = player(Some(first));
    p.objects.upgrades.push(Some(second));
    p.objects.upgrades.push(Some(first));
    let owner = world.register_unplaced_player(p);
    assert_eq!(NextUpgrade(0).find(&world, Some(owner)), Some((2, first, None)));
    assert_eq!(NextUpgrade(3).find(&world, Some(owner)), Some((3, second, Some(class))));
    assert!(NextUpgrade(4).find(&world, Some(owner)).is_none());
    world.remove_upgrade(first);
    assert_eq!(NextUpgrade(0).find(&world, Some(owner)), Some((3, second, Some(class))));
    world.clear_unit_classes();
    assert!(NextUpgrade(0).find(&world, Some(owner)).is_none());
}
