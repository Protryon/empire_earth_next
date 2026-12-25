//! The casts' ticks, their edits and their ends.

use super::*;

#[test]
fn disaster_commit_publishes_geometry_but_keeps_camera_and_sound_changes() {
    let owner: &dyn GameWorld = &crate::world::game_hooks::TestOwner::default();
    let db = Calamities::default();
    let class = ClassSnapshot {
        kind: Some(Calamity::kCalamityEarthquake),
        handle: Some(CalamityClassHandle::fixture(8)),
        ..Default::default()
    };
    let snapshot = owner.update(|world| {
        activate_fixture(&mut world.active_casts, class.kind.unwrap(), 8);
        world.active_casts.order(0).unwrap()
    });
    let handle = snapshot.0;
    let mut step = db.disaster_step(owner, &class, 0, snapshot);
    step.fields.time_alive = 12.;
    step.links.rectangle.left = 4.;
    step.links.target_location.x = 7.;
    step.links.effect_handle.value = 31;
    owner.update(|world| {
        world.active_casts.edit_order(0, handle, |live| {
            live.fields.epicenter_factor = 0.75;
            live.links.shake_location.x = 3.;
            live.links.sound = node(5);
        })
    });
    owner.update(|sim_world| step.commit(sim_world));
    let (_, _, fields, links) = owner.inspect(|world| world.active_casts.order(0).unwrap());
    assert_eq!((fields.time_alive, fields.epicenter_factor), (12., 0.75));
    assert_eq!((links.rectangle.left, links.target_location.x), (4., 7.));
    assert_eq!((links.effect_handle.value, links.shake_location.x, links.sound), (31, 3., node(5)));
}

#[test]
fn warp_commit_keeps_new_sound_nodes_and_the_original_return_tile() {
    use crate::world::game_hooks::TestOwner;
    let owner = TestOwner(std::sync::Mutex::new(crate::World::new()));
    let class = ClassSnapshot { kind: Some(Calamity::kCalamityTimeWarp), ..Default::default() };
    let mut head = CalamityHead::empty();
    head.tail.tile_place_holder1 = EeCalamityTile { x: 2, y: 9 };
    let mut step = UnitSpell::read(&owner, class, CastHandle::fixture(1), &head, true);
    assert_eq!(step.tile, head.tail.tile_place_holder1);
    assert_eq!(step.handle, CastHandle::fixture(1));
    assert!(step.capture);
    head.links.sound = node(7);
    head.links.secondary_sound = node(8);
    step.fields.bool_place_holder1 = true;
    step.links.target_location = Ge3DPoint::new(5., 8., 3.);
    step.links.effect_handle.value = 94;
    step.write(&mut head);
    assert!(head.fields.bool_place_holder1);
    assert_eq!(head.links.effect_handle.value, 94);
    assert_eq!(head.links.target_location, step.links.target_location);
    assert_eq!((head.links.sound, head.links.secondary_sound), (node(7), node(8)));
    assert_eq!(head.tail.tile_place_holder1, step.tile);
}

#[test]
fn expiry_stays_visible_through_stop_and_visits_new_casts_without_skipping_a_slot() {
    let mut world = crate::World::new();
    let db = world.shared.environment.calamities.clone();
    let volcano = activate_fixture(&mut world.active_casts, Calamity::kCalamityVolcano, 1);
    let warp = activate_fixture(&mut world.active_casts, Calamity::kCalamityTimeWarp, 2);
    let owner = crate::world::game_hooks::WorldStore::new(world);
    let mut hurricane = None;
    let mut tick = CalamityTick::begin(&db, 50.);
    let mut visits = vec![];
    while let Some(cast) = owner.inspect(|w| tick.current(&w.active_casts)) {
        let handle = cast.handle;
        visits.push((cast.slot(), handle));
        let status = if handle == warp { 0 } else { 7 };
        let fields = EeCalamityFields { time_alive: 50., ..Default::default() };
        if let Some(retiring) = cast.updated(0., &fields, 50., status) {
            assert_eq!(retiring.handle(), handle);
            if handle == volcano {
                assert!(owner.inspect(|w| w.active_casts.is_active(Calamity::kCalamityVolcano)));
                hurricane =
                    Some(owner.update(|w| activate_fixture(&mut w.active_casts, Calamity::kCalamityHurricane, 3)));
            }
            retiring.finish(&owner);
        }
    }
    assert_eq!(visits, [(0, volcano), (0, warp), (1, hurricane.unwrap())]);
    assert_eq!(owner.inspect(|w| w.active_casts.active_handles()), [warp]);
}

#[test]
fn update_capture_uses_the_live_slot_and_post_update_time() {
    use crate::app::capture::{record_bytes, tests::recorded_on};
    let db = Arc::new(Calamities::default());
    let mut active = ActiveCasts::default();
    activate_fixture(&mut active, Calamity::kCalamityVolcano, 17);
    let bytes = recorded_on("calamity_tick", db.recording.clone(), |_| {
        let mut tick = CalamityTick::begin(&db, 250.);
        let cast = tick.current(&active).unwrap();
        let fields = EeCalamityFields { player_number: 3, time_alive: 5000., ..Default::default() };
        assert!(cast.updated(4750., &fields, 9000., 0).is_none());
    });
    let words = [9, 3, 4750f32.to_bits(), 250f32.to_bits(), 5000f32.to_bits(), 9000f32.to_bits(), 0];
    let payload = words.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
    assert_eq!(bytes, record_bytes(u32::from_le_bytes(*b"CALU"), &payload));
}

#[test]
fn destruction_preserves_links_during_release() {
    let mut head = CalamityHead::empty();
    head.links.class = Some(CalamityClassHandle::fixture(77));
    let mut release = Destruction::default();
    assert_eq!(release.advance(&mut head.links), Some(Release::StopSounds));
    assert_eq!(release.advance(&mut head.links), Some(Release::ReleaseSounds));
    assert_eq!(head.links.class, None);
    assert_eq!(release.advance(&mut head.links), None);
    head.links.class = Some(CalamityClassHandle::fixture(77));
    head.links.target_unit = Some(UnitHandle::fixture(31));
    head.links.caster_unit = Some(UnitHandle::fixture(41));
    let mut release = Destruction::default();
    assert_eq!(release.advance(&mut head.links), Some(Release::StopSounds));
    assert_eq!(release.advance(&mut head.links), Some(Release::Unit(UnitHandle::fixture(31))));
    assert_eq!(head.links.target_unit, Some(UnitHandle::fixture(31)));
    assert_eq!(head.links.class, None);
    // A final release can replace the caster before its own release.
    head.links.caster_unit = Some(UnitHandle::fixture(42));
    assert_eq!(release.advance(&mut head.links), Some(Release::Unit(UnitHandle::fixture(42))));
    assert_eq!(head.links.target_unit, None);
    assert_eq!(release.advance(&mut head.links), Some(Release::ReleaseSounds));
    assert_eq!(head.links.caster_unit, None);
    assert_eq!(release.advance(&mut head.links), None);
}

#[test]
fn owned_order_addresses_and_slot_order_survive_growth_and_removal() {
    let mut db = ActiveCasts::default();
    let class = ClassSnapshot {
        kind: Some(Calamity::kCalamitySpecialAttack),
        handle: Some(CalamityClassHandle::fixture(92)),
        ..Default::default()
    };
    let make = || {
        let mut head = Box::new(CalamityHead::empty());
        head.links.class = Some(CalamityClassHandle::fixture(92));
        head.links.target_unit = Some(UnitHandle::fixture(103));
        head.fields.player_number = 4;
        head
    };
    let first = activate_fixture(&mut db, Calamity::kCalamityHurricane, 17);
    let (address, slot) = db.activate_order(make(), &class);
    assert_eq!(slot, 1);
    for _ in 0..64 {
        db.activate_order(make(), &class);
    }
    assert_eq!(db.active_handle(1), Some(address));
    assert_eq!(db.order(0).unwrap().0, first);
    db.remove_active(0);
    let (handle, kind, fields, links) = db.order(0).unwrap();
    assert_eq!((handle, kind), (address, Calamity::kCalamitySpecialAttack));
    assert_eq!((fields.player_number, links.target_unit), (4, Some(UnitHandle::fixture(103))));
    assert_eq!(db.head(address).links.target_unit, Some(UnitHandle::fixture(103)));
    assert!(db.get(first).is_none());
    db.clear_active();
    assert_eq!(db.active_count(), 0);
}

#[test]
fn teleport_holds_then_jumps_and_ends_with_its_caster() {
    let class = ClassSnapshot {
        kind: Some(Calamity::kCalamityTeleport),
        lifetime: 5000.,
        teleport_hold_time: 2000,
        ..Default::default()
    };
    assert!(class.owns_media());
    let mut fields = EeCalamityFields { time_alive: 2990., ..Default::default() };
    let age = crate::tech::calamity::update_time_alive(fields.time_alive, 20., class.lifetime);
    assert!(!age.done);
    fields.time_alive = age.time_alive;
    let mut steps = fields.teleport_steps(&class, true).unwrap();
    assert_eq!(steps.next(), Some(TeleportStep::Hold));
    assert!(!fields.bool_place_holder1 && !fields.bool_place_holder2);
    fields.finish_teleport_step(TeleportStep::Hold);
    assert_eq!(steps.next(), Some(TeleportStep::Jump));
    assert!(fields.bool_place_holder1 && !fields.bool_place_holder2);
    fields.finish_teleport_step(TeleportStep::Jump);
    assert!(fields.bool_place_holder1 && fields.bool_place_holder2);
    assert!(steps.next().is_none());
    assert!(fields.teleport_steps(&class, true).unwrap().next().is_none());
    assert!(fields.teleport_steps(&class, false).is_none());
}

#[test]
fn quiet_bombs_and_warps_share_the_tick_edit_until_the_next_sound() {
    let mut world = crate::World::new();
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let target = world.units_mut().get_mut(id).unwrap();
    target.unit.hit_points = 10;
    target.unit.complex_unit = Some(id);
    let db = world.shared.environment.calamities.clone();
    let bomb = ClassSnapshot {
        kind: Some(Calamity::kCalamityLogicBomb),
        handle: Some(CalamityClassHandle::fixture(10)),
        bomb_time2: 40,
        bomb_time3: 50,
        lifetime: 100.,
        ..Default::default()
    };
    let warp = ClassSnapshot {
        kind: Some(Calamity::kCalamityTimeWarp),
        handle: Some(CalamityClassHandle::fixture(11)),
        warp_depart_time: 30,
        warp_away_time: 40,
        lifetime: 100.,
        ..Default::default()
    };
    let audible = ClassSnapshot {
        handle: Some(CalamityClassHandle::fixture(12)),
        sounds: [Some(crate::ids::SoundObjectHandle::fixture(9)), None],
        ..bomb
    };
    world.calamity_classes.replace_classes(vec![Some(bomb), Some(warp), Some(audible)]);
    for class in [bomb, warp, bomb, audible] {
        let mut head = Box::new(CalamityHead::empty());
        head.links.class = class.handle;
        head.links.target_unit = Some(unit);
        world.active_casts.activate_order(head, &class);
    }
    let owner = CountEdits(std::sync::Mutex::new((world, 0)));
    let mut tick = CalamityTick::begin(&db, 10.);
    assert!((&owner as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| tick.update_units(&owner, sim_world))
        .is_none());
    // The first edit reaches and ages the audible cast before delivery.
    // The second resumes its target check without a separate list lookup.
    assert_eq!(tick.slot, 4);
    assert_eq!(owner.0.lock().unwrap().1, 1);
    assert_eq!(
        (&owner as &dyn GameWorld).inspect(|w| [0, 1, 2, 3].map(|i| w.active_casts.order(i).unwrap().2.time_alive)),
        [10.; 4]
    );
}

#[test]
fn missing_plague_helper_advances_in_one_edit_but_capture_sees_the_old_age() {
    use crate::app::capture::tests::recorded_on;
    use crate::world::{
        game_hooks::{Access, LocalHost, WorldStore},
        outputs::Output,
    };
    struct Probe(WorldStore, std::sync::Mutex<Vec<f32>>);
    impl GameWorld for Probe {
        fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
            Access::Connected(self)
        }
    }
    impl LocalHost for Probe {
        fn store(&self) -> &WorldStore {
            &self.0
        }
        fn deliver_in(&self, batch: Vec<Output>, sim_world: &mut crate::World) {
            for record in batch {
                if let Output::ObserveOrder(OrderObservation::HelperUpdate { id, present }) = record {
                    assert_eq!((id, present), (9, false));
                    let age = {
                        let w = &mut *sim_world;
                        {
                            assert!(w.contagions.helper(id).is_none());
                            w.active_casts.order(0).unwrap().2.time_alive
                        }
                    };
                    self.1.lock().unwrap().push(age);
                }
            }
        }
    }
    let mut world = crate::World::new();
    let db = world.shared.environment.calamities.clone();
    let class = ClassSnapshot {
        kind: Some(Calamity::kCalamityPlague),
        handle: Some(CalamityClassHandle::fixture(3)),
        lifetime: 100.,
        ..Default::default()
    };
    world.calamity_classes.replace_classes(vec![Some(class)]);
    let mut head = Box::new(CalamityHead::empty());
    head.links.class = Some(CalamityClassHandle::fixture(3));
    head.fields.int_place_holder1 = -1;
    let (handle, _) = world.active_casts.activate_order(head, &class);
    let owner = CountEdits(std::sync::Mutex::new((world, 0)));
    for (id, age, edits) in [(-1, 10., 1), (9, 20., 2)] {
        owner.0.lock().unwrap().0.active_casts.edit_order(0, handle, |head| head.fields.int_place_holder1 = id);
        let completed = (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| CalamityTick::begin(&db, 10.).update_units(&owner, sim_world))
            .unwrap();
        assert_eq!(completed.fields.time_alive, age);
        assert_eq!(owner.0.lock().unwrap().1, edits);
    }
    let probe = Probe(WorldStore::new(owner.0.into_inner().unwrap().0), Default::default());
    recorded_on("missing plague helper", db.recording.clone(), |_| {
        let completed = (&probe as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| CalamityTick::begin(&db, 10.).update_units(&probe, sim_world))
            .unwrap();
        assert_eq!(completed.fields.time_alive, 30.);
    });
    assert_eq!(*probe.1.lock().unwrap(), [20.]);
    assert_eq!(probe.0.inspect(|w| w.active_casts.order(0).unwrap()).2.time_alive, 30.);
}

#[test]
fn releasing_a_prefix_preserves_casts_appended_during_teardown() {
    let mut casts = ActiveCasts::default();
    let first = activate_fixture(&mut casts, Calamity::kCalamityHurricane, 11);
    let second = activate_fixture(&mut casts, Calamity::kCalamityVolcano, 12);
    let mut classes = CalamityClasses::default();
    let mut single = ReleaseScope::Keep(0);
    let mut links = single.begin(&casts).unwrap();
    assert_eq!(links.links, 0..1);
    assert!(links.next_stop(&casts, true).is_none());
    single.finish(&classes, &mut casts);
    let class = ClassSnapshot {
        handle: Some(CalamityClassHandle::fixture(14)),
        kind: Some(Calamity::kCalamityTimeWarp),
        ..Default::default()
    };
    classes.replace_classes(vec![Some(class)]);
    let mut head = Box::new(CalamityHead::empty());
    head.links.class = Some(CalamityClassHandle::fixture(14));
    let mut restored = RepairedCasts(vec![None, Some(casts.issue(head))]);
    let next = restored.handles()[1].unwrap();
    let mut replace = ReleaseScope::Replace { count: 0, restored: Some(&mut restored) };
    let mut pass = replace.begin(&casts).unwrap();
    assert!(matches!(pass.next_stop(&casts,true),
        Some(StopEvent::Dispatch { slot: 0, snapshot: (h, ..), observe: true }) if h == first));
    let nested = activate_fixture(&mut casts, Calamity::kCalamityLogicBomb, 13);
    assert_eq!(casts.active_handles(), [first, second, nested]);
    assert!(matches!(pass.next_stop(&casts,false),
        Some(StopEvent::Dispatch { slot: 1, snapshot: (h, ..), observe: false }) if h == second));
    assert!(pass.next_stop(&casts, true).is_none());
    assert_eq!(pass.links, 0..2);
    replace.finish(&classes, &mut casts);
    assert_eq!(casts.active_handles(), [nested, next]);
    assert_eq!(restored.handles(), [None, None]);

    ReleaseScope::Retire { slot: 0, handle: nested }.finish(&classes, &mut casts);
    assert_eq!(casts.active_handles(), [next]);
}

#[test]
fn cloak_release_keeps_the_flag_through_sound_and_clears_it_before_stopped() {
    use crate::tech::calamity_cloak::Callback;
    let mut world = crate::World::new();
    let (key, caster) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let cloak = activate_fixture(&mut world.active_casts, Calamity::kCalamityCloaking, 1);
    world.active_casts.edit_order(0, cloak, |head| head.links.caster_unit = Some(caster));
    let other = activate_fixture(&mut world.active_casts, Calamity::kCalamityTeleport, 2);
    let mut pass = ReleaseScope::Replace { count: 0, restored: None }.begin(&world.active_casts).unwrap();
    assert!(matches!(pass.advance_stop(&mut world, true), Some(StopEvent::Observe(h)) if h == cloak));
    world.units_mut().get_mut(key).unwrap().complex.cloaked = 1;
    assert!(matches!(pass.advance_stop(&mut world, true), Some(StopEvent::Cloak(Callback::Sound(h))) if h == cloak));
    assert_eq!(world.units().get(key).unwrap().complex.cloaked, 1);
    assert!(matches!(pass.advance_stop(&mut world, true), Some(StopEvent::Stopped(h)) if h == cloak));
    assert_eq!(world.units().get(key).unwrap().complex.cloaked, 0);
    assert!(
        matches!(pass.advance_stop(&mut world, false),Some(StopEvent::Dispatch {snapshot: (h, ..), ..}) if h == other)
    );
    assert_eq!(pass.links, 0..2);
}

#[test]
fn stopping_resamples_live_spells_once_and_skips_unobserved_special_orders() {
    let mut casts = ActiveCasts::default();
    activate_fixture(&mut casts, Calamity::kCalamitySpecialAttack, 1);
    let spell = activate_fixture(&mut casts, Calamity::kCalamityPlague, 2);
    let mut quiet = ReleaseScope::Replace { count: 0, restored: None }.begin(&casts).unwrap();
    assert!(matches!(quiet.next_stop(&casts, false), Some(StopEvent::Dispatch { slot: 1, observe: false, .. })));
    assert_eq!(quiet.links, 0..2);
    let mut pass = ReleaseScope::Retire { slot: 1, handle: spell }.begin(&casts).unwrap();
    assert!(matches!(pass.next_stop(&casts, true), Some(StopEvent::Observe(h)) if h == spell));
    casts.edit_order(1, spell, |head| head.fields.time_alive = 500.);
    let Some(StopEvent::Dispatch { slot, snapshot, observe: false }) = pass.next_stop(&casts, true) else {
        panic!("a single Stopping observation must precede the live spell read");
    };
    assert_eq!(slot, 1);
    assert_eq!(snapshot.2.time_alive, 0.);
    assert_eq!(casts.order(slot).unwrap().2.time_alive, 500.);
    assert!(pass.next_stop(&casts, true).is_none());
    assert_eq!(pass.links, 1..2);
}

#[test]
fn quiet_timers_share_one_edit_including_the_first_morale_increment() {
    let mut world = crate::World::new();
    let (key, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let unit = world.units_mut().get_mut(key).unwrap();
    unit.unit.hit_points = 1;
    unit.unit.complex_unit = Some(key);
    let db = world.shared.environment.calamities.clone();
    let kinds = [
        Calamity::kCalamityCloaking,
        Calamity::kCalamityTeleport,
        Calamity::kCalamityMorale,
        Calamity::kCalamityLineOfSight,
        Calamity::kCalamityDropObject,
    ];
    let mut classes = Vec::new();
    for kind in kinds {
        let class = ClassSnapshot {
            kind: Some(kind),
            handle: CalamityClassHandle::from_u64(classes.len() as u64 + 1),
            teleport_hold_time: 30,
            morale_delay: 10,
            positive: true,
            lifetime: 100.,
            ..Default::default()
        };
        let mut head = Box::new(CalamityHead::empty());
        head.links.class = class.handle;
        head.links.target_unit = Some(handle);
        head.links.caster_unit = Some(handle);
        world.active_casts.activate_order(head, &class);
        classes.push(Some(class));
    }
    world.calamity_classes.replace_classes(classes);
    let owner = CountEdits(std::sync::Mutex::new((world, 0)));
    for interval in 1..=2 {
        let mut tick = CalamityTick::begin(&db, 10.);
        assert!((&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| tick.update_units(&owner, sim_world))
            .is_none());
        assert_eq!(tick.slot, kinds.len());
        let state = owner.0.lock().unwrap();
        assert_eq!(state.1, interval);
        assert_eq!(state.0.units().get(key).unwrap().complex.positive_morale, 1);
        for slot in 0..kinds.len() {
            let fields = state.0.active_casts.order(slot).unwrap().2;
            assert_eq!(fields.time_alive, interval as f32 * 10.);
            assert_eq!(fields.bool_place_holder1, slot == 2);
        }
    }
}

#[test]
fn jump_capture_can_kill_the_caster_after_hold_without_repeating_either_action() {
    use crate::app::capture::tests::recorded_on;
    use crate::world::{
        game_hooks::{Access, LocalHost, WorldStore},
        outputs::Output,
    };
    struct Probe(WorldStore);
    impl GameWorld for Probe {
        fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
            Access::Connected(self)
        }
    }
    impl LocalHost for Probe {
        fn store(&self) -> &WorldStore {
            &self.0
        }
        fn deliver_in(&self, batch: Vec<Output>, sim_world: &mut crate::World) {
            for record in batch {
                if let Output::ObserveOrder(OrderObservation::TeleportJump) = record {
                    {
                        let w = &mut *sim_world;
                        {
                            let (_, _, fields, links) = w.active_casts.order(0).unwrap();
                            assert!(fields.bool_place_holder1 && !fields.bool_place_holder2);
                            w.units_mut().get_by_handle_mut(links.caster_unit).unwrap().unit.hit_points = 0;
                        }
                    };
                }
            }
        }
    }
    let mut world = crate::World::new();
    let (_, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
    world.units_mut().get_by_handle_mut(handle).unwrap().unit.hit_points = 1;
    let db = world.shared.environment.calamities.clone();
    let class = ClassSnapshot {
        kind: Some(Calamity::kCalamityTeleport),
        handle: Some(CalamityClassHandle::fixture(19)),
        lifetime: 10.,
        teleport_hold_time: 3,
        ..Default::default()
    };
    world.calamity_classes.replace_classes(vec![Some(class)]);
    let mut head = Box::new(CalamityHead::empty());
    head.links.class = class.handle;
    head.links.caster_unit = Some(handle);
    world.active_casts.activate_order(head, &class);
    let owner = Probe(WorldStore::new(world));
    recorded_on("teleport jump", db.recording.clone(), |_| {
        let first = (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| CalamityTick::begin(&db, 7.).update_units(&owner, sim_world))
            .unwrap();
        assert_eq!(first.result, 0);
        assert!(first.fields.bool_place_holder1 && first.fields.bool_place_holder2);
        let next = (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| CalamityTick::begin(&db, 1.).update_units(&owner, sim_world))
            .unwrap();
        assert_eq!(next.result, 7);
    });
}

#[test]
fn quiet_sweep_hands_off_the_original_disaster_before_any_later_spell() {
    let mut world = crate::World::new();
    let db = world.shared.environment.calamities.clone();
    let sight = ClassSnapshot {
        handle: Some(CalamityClassHandle::fixture(12)),
        kind: Some(Calamity::kCalamityLineOfSight),
        lifetime: 100.,
        ..Default::default()
    };
    let storm = ClassSnapshot {
        handle: Some(CalamityClassHandle::fixture(13)),
        kind: Some(Calamity::kCalamityHurricane),
        ..sight
    };
    world.calamity_classes.replace_classes(vec![Some(sight), Some(storm)]);
    let [_, expected, _] = [sight, storm, sight].map(|class| {
        let mut head = Box::new(CalamityHead::empty());
        head.links.class = class.handle;
        world.active_casts.activate_order(head, &class).0
    });
    let owner = CountEdits(std::sync::Mutex::new((world, 0)));
    let mut tick = CalamityTick::begin(&db, 3.);
    let Some(unit_tick::Next::Outside((handle, kind, fields, _))) =
        (&owner as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| tick.sweep(&owner, sim_world))
    else {
        panic!("expected the hurricane before the second sight cast");
    };
    assert_eq!((tick.slot, handle, kind, fields.time_alive), (1, expected, Calamity::kCalamityHurricane, 0.));
    let state = owner.0.lock().unwrap();
    assert_eq!(state.1, 1);
    assert_eq!([0, 1, 2].map(|i| state.0.active_casts.order(i).unwrap().2.time_alive), [3., 0., 0.]);
}

#[test]
fn morale_without_a_reserved_effect_releases_its_counter_and_link_in_one_edit() {
    use crate::tech::calamity_orders::EffectEnd;
    let mut world = crate::World::new();
    let (id, target) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let unit = world.units_mut().get_mut(id).unwrap();
    unit.unit.complex_unit = Some(id);
    unit.complex.positive_morale = 1;
    let handle = activate_fixture(&mut world.active_casts, Calamity::kCalamityMorale, 1);
    let owner = CountEdits(std::sync::Mutex::new((world, 0)));
    (&owner as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        EffectEnd::Morale { target, positive: true, applied: true, effect: 0 }
            .retire(Some((0, handle)))
            .finish(&owner, false, sim_world)
    });
    let (world, edits) = owner.0.into_inner().unwrap();
    assert_eq!(edits, 1);
    assert_eq!(world.units().get(id).unwrap().complex.positive_morale, 0);
    assert_eq!(world.active_casts.order(0).unwrap().3.effect_handle.value, 0);
}

#[test]
fn the_first_cast_edit_resets_viewers_once_even_on_an_empty_tick() {
    use crate::ids::PlayerId;
    use crate::world::game_hooks::WorldStore;
    let mut world = crate::World::new();
    let nature = PlayerId::new(0).unwrap();
    let last = PlayerId::new(16).unwrap();
    for id in [nature, last] {
        let mut player = Box::new(crate::world::Player::new());
        player.fields.earthquake_shaken = true;
        world.set_player(id, player);
    }
    let db = world.shared.environment.calamities.clone();
    let store = WorldStore::new(world);
    let mut tick = CalamityTick::begin(&db, 1.);
    assert!((&store as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| tick.sweep(&store, sim_world))
        .is_none());
    store.update(|world| {
        assert!(world.player(nature).unwrap().fields.earthquake_shaken);
        assert!(!world.player(last).unwrap().fields.earthquake_shaken);
        world.player_mut(last).unwrap().fields.earthquake_shaken = true;
    });
    assert!((&store as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| tick.sweep(&store, sim_world))
        .is_none());
    assert!(store.inspect(|world| world.player(last).unwrap().fields.earthquake_shaken));
    assert!((&store as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| CalamityTick::begin(&db, 1.).sweep(&store, sim_world))
        .is_none());
    assert!(!store.inspect(|world| world.player(last).unwrap().fields.earthquake_shaken));
}

#[test]
fn warp_stop_uses_post_observation_complex_and_commits_dead_target_immediately() {
    use crate::tech::calamity_warp;
    use crate::world::{game_hooks::TestOwner, Unit};
    let owner = TestOwner::default();
    let mut world = crate::World::new();
    let db = world.shared.environment.calamities.clone();
    let class = ClassSnapshot {
        kind: Some(Calamity::kCalamityTimeWarp),
        handle: Some(CalamityClassHandle::fixture(1)),
        ..Default::default()
    };
    let handle = activate_fixture(&mut world.active_casts, Calamity::kCalamityTimeWarp, 1);
    let (part, target) = world.units_mut().insert(Box::new(Unit::new(false)), false);
    let [(old, _), (new, live)] = [0, 1].map(|_| {
        let mut unit = Box::new(Unit::new(true));
        unit.unit.hit_points = 10;
        unit.complex.is_tinted = true;
        world.units_mut().insert(unit, false)
    });
    world.units_mut().get_mut(part).unwrap().unit.complex_unit = Some(old);
    world.active_casts.edit_order(0, handle, |head| head.links.target_unit = Some(target));
    let mut pass = ReleaseScope::Retire { slot: 0, handle }.begin(&world.active_casts).unwrap();
    assert!(matches!(pass.advance_stop(&mut world,true),Some(StopEvent::Observe(h)) if h==handle));
    world.units_mut().get_mut(part).unwrap().unit.complex_unit = Some(new);
    assert!(matches!(pass.advance_stop(&mut world, true), Some(StopEvent::Dispatch { observe: false, .. })));
    let mut step = db.unit_spell_in(&world, &owner, &class, 0);
    assert_eq!(calamity_warp::prepare_stop(&mut world, &mut step), Some(live));
    assert!(world.units().get(old).unwrap().complex.is_tinted);
    assert!(!world.units().get(new).unwrap().complex.is_tinted);
    world.units_mut().get_mut(new).unwrap().unit.hit_points = 0;
    assert_eq!(calamity_warp::prepare_stop(&mut world, &mut step), None);
    assert_eq!(world.active_casts.order(0).unwrap().2.int_place_holder2, -1);
}
