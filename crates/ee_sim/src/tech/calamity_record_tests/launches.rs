//! A cast's launch: who is held, what is read live, and what the callbacks may change.

use super::*;

#[test]
fn location_cast_uses_tile_center_and_only_accepts_explicit_absent_caster() {
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::map::Map::new(1.0));
    map.rts.size = 2;
    map.reserve_tiles(1);
    map.reset_grid(4);
    let (slot, _) = map.take_next_tile(3.25).unwrap();
    map.set_grid_slot(1, 0, Some(slot));
    world.install_map(map);
    let class = ClassSnapshot {
        handle: Some(CalamityClassHandle::fixture(12)),
        kind: Some(Calamity::kCalamityVolcano),
        ..Default::default()
    };
    let order =
        CastOrder { class: CalamityId::new(9), caster: u32::MAX, player: 5, target: CastTarget::Location(1, 0) };
    let cast = order.resolve(&world, class).unwrap();
    assert_eq!((cast.caster, cast.player), (None, 5));
    let Destination::Location(p) = cast.target else { panic!("expected tile destination") };
    assert_eq!((p.x, p.y, p.z), (1.5, 0.5, 3.25));
    assert!(CastOrder { caster: 123, ..order }.resolve(&world, class).is_none());
    assert!(CastOrder { target: CastTarget::Location(-1, 0), ..order }.resolve(&world, class).is_none());
    assert!(order.resolve(&world, ClassSnapshot { kind: Some(Calamity::kCalamityCloaking), ..class }).is_none());
    let global = CastOrder { target: CastTarget::Global, ..order };
    assert!(global.resolve(&world, ClassSnapshot { kind: Some(Calamity::kCalamityCloaking), ..class }).is_none());
    let unit = CastOrder { target: CastTarget::Unit(19), ..order };
    assert!(unit.resolve(&world, ClassSnapshot { kind: Some(Calamity::kCalamityPlague), ..class }).is_none());
}

#[test]
fn casts_pin_only_the_emitting_database_and_record_creation_after_start() {
    use crate::app::capture::{record_bytes, tests::recorded_on};
    use crate::world::outputs::Output;
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.rts.size = 1;
    map.reserve_tiles(1);
    map.reset_grid(1);
    map.set_grid_slot(0, 0, Some(0));
    world.install_map(map);
    let db = world.shared.environment.calamities.clone();
    let mut other = CalamityClasses::default();
    let order =
        CastOrder { class: CalamityId::new(2), caster: u32::MAX, player: 5, target: CastTarget::Location(0, 0) };
    assert!(!order.issue(&mut world).accepted());
    assert!(world.take_outputs().is_none());
    for index in [&mut world.calamity_classes, &mut other] {
        let row =
            |handle| Some(ClassSnapshot { handle, kind: Some(Calamity::kCalamityAreaEffect), ..Default::default() });
        index.replace_classes(vec![
            row(Some(CalamityClassHandle::fixture(31))),
            None,
            row(Some(CalamityClassHandle::fixture(11))),
        ]);
    }

    use crate::world::game_hooks::{Access, LocalHost, WorldStore};
    struct Session(WorldStore);
    impl GameWorld for Session {
        fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
            Access::Connected(self)
        }
    }
    impl LocalHost for Session {
        fn store(&self) -> &WorldStore {
            &self.0
        }
        fn deliver(&self, batch: Vec<Output>) {
            for output in batch {
                if let Output::ObserveOrder(OrderObservation::Begin { .. }) = output {
                    self.0.shared().recording.commit(u32::from_le_bytes(*b"CALT"), b"start");
                }
            }
        }
    }
    let started = u32::from_le_bytes(*b"CALT");
    let status = u32::from_le_bytes(*b"CALS");
    let bytes = recorded_on("cast", db.recording.clone(), |_| {
        assert!(!CastOrder { class: CalamityId::new(1), ..order }.issue(&mut world).accepted());
        let admission = order.issue(&mut world);
        assert!(admission.accepted());
        let mut events = world.take_outputs().unwrap().into_iter();
        let Some(Output::ObserveCalamity(denied)) = events.next() else { panic!("missing rejected order") };
        assert!(denied.active(&world).is_none());
        denied.finish(&world);
        let start = admission.pending.as_ref().expect("pending area cast");
        assert!(events.next().is_none());
        assert!(start.request(&other).is_none());
        assert_eq!(other.unload(), 3);
        let (row, handle, cast) = start.request(&world.calamity_classes).unwrap();
        assert_eq!((row, handle, cast.player), (CalamityId::new(2), Some(CalamityClassHandle::fixture(11)), 5));
        assert!(matches!(cast.target, Destination::Location(_)));
        assert_eq!(Arc::strong_count(&start.classes), 2);
        let session = Session(WorldStore::new(world));
        assert!((&session as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| admission.finish(&session, sim_world)));
        assert_eq!(session.0.inspect(|w| w.active_casts.active_count()), 0);
        session
            .0
            .update(|world| assert_eq!([world.calamity_classes.unload(), world.calamity_classes.unload()], [3, 0]));
    });
    let calc = |class, created| {
        let fields = [1, class, u32::MAX, 0, 0, 0, 5, created];
        let payload = fields.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
        record_bytes(u32::from_le_bytes(*b"CALC"), &payload)
    };
    let failed =
        [Calamity::kCalamityAreaEffect as i32, 5, 0, 0].into_iter().flat_map(i32::to_le_bytes).collect::<Vec<_>>();
    assert_eq!(
        bytes,
        [calc(1, 0), record_bytes(started, b"start"), record_bytes(status, &failed), calc(2, 1)].concat()
    );
}

#[test]
fn cast_holds_the_caster_first_and_samples_the_live_target_afterwards() {
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, Player, Unit, WorldView};
    let mut w = crate::World::new();
    let mut header = FakeWorld::default();
    let mut player = Box::new(Player::new());
    let seat = crate::ids::PlayerId::new(1).unwrap();
    let [caster, target] = [1usize, 2].map(|n| {
        let mut unit = Box::new(Unit::new(true));
        unit.rts.player = Some(seat);
        unit.rts.unit_id = 0x0100_0000 + n as u32;
        let (key, handle) = w.units_mut().insert(unit, false);
        player.buckets[n].first = Some(handle);
        player.buckets[n].count = 1;
        key
    });
    header.rts.num_players = 2;
    header.rts.players[1] = Some(w.name_player(&mut player));
    w.set_player(seat, player);
    GameSession::publish(&mut w, WorldView::fixture(&header).fixture_records());
    let db = w.shared.environment.calamities.clone();
    w.calamity_classes.replace_classes(vec![Some(ClassSnapshot {
        handle: Some(CalamityClassHandle::fixture(17)),
        kind: Some(Calamity::kCalamityTimeWarp),
        ..Default::default()
    })]);
    let order =
        CastOrder { class: CalamityId::new(0), caster: 0x0100_0001, target: CastTarget::Unit(0x0100_0002), player: 4 };
    let admission = order.issue(&mut w);
    assert!(admission.accepted());
    let start = admission.pending.expect("warp starts in simulation");
    assert!(w.take_outputs().is_none());
    let targeting = start.begin(&mut w).unwrap();
    assert_eq!((targeting.head.links.class, targeting.missing_caster), (Some(CalamityClassHandle::fixture(17)), false));
    assert_eq!((w.units().holders(caster), w.units().holders(target)), (Some(2), Some(1)));
    let unit = w.units_mut().get_mut(target).unwrap();
    unit.rts.tile_xy = Some([5, 6]);
    unit.unit.hit_points = 12;
    unit.unit.complex_unit = Some(target);
    let cast = targeting.bind_target(&mut w);
    let head = w.active_casts.head(cast.handle);
    assert_eq!((head.tail.tile_place_holder1.x, head.tail.tile_place_holder1.y), (5, 6));
    assert_eq!((head.links.target_location.x, head.links.target_location.y), (5., 6.));
    assert_eq!(w.units().holders(target), Some(2));
    assert!(!cast.create_helper);
    let fields = w.active_casts.head(cast.handle).fields;
    assert_eq!((fields.originating_unit_id, fields.target_unit_id), (order.caster, 0x0100_0002));
    assert!(fields.has_target_unit);
    assert_eq!(fields.player_number, 0);
    w.active_casts.head_mut(cast.handle).fields.player_number = start.order.player;
    activate_fixture(&mut w.active_casts, Calamity::kCalamityLeprosy, 71);
    let (handle, slot) = w.active_casts.activate(cast.handle, cast.class);
    assert_eq!(slot, 1);
    assert_eq!(w.active_casts.last_active(Calamity::kCalamityTimeWarp), Some(handle));
    assert_eq!(w.active_casts.order(slot as usize).unwrap().2.player_number, 4);
    start.finish(&w);
}

#[test]
fn fire_reserves_in_target_binding_and_publishes_only_after_infection() {
    struct Probe {
        edits: CountEdits,
    }
    impl GameWorld for Probe {
        fn write(&self, at: &'static std::panic::Location<'static>, edit: &mut dyn FnMut(&mut crate::World)) {
            self.edits.write(at, edit)
        }
        // The test functor reads its target during the initial infection.
        fn read(&self, _: &'static std::panic::Location<'static>, read: &mut dyn FnMut(&crate::World)) {
            let state = self.edits.0.try_lock().expect("release the target borrow before infection");
            assert_eq!(state.1, 1);
            assert_eq!(state.0.contagions.next_id, 1);
            assert!(state.0.contagions.helper(1).is_none());
            read(&state.0);
        }
    }
    for hp in [0, 12] {
        let mut world = crate::World::new();
        let (key, target) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let row = world.units_mut().get_mut(key).unwrap();
        row.unit.hit_points = hp;
        row.unit.complex_unit = Some(key);
        let db = world.shared.environment.calamities.clone();
        world.calamity_classes.replace_classes(vec![Some(ClassSnapshot {
            kind: Some(Calamity::kCalamityFire),
            handle: Some(CalamityClassHandle::fixture(78)),
            functor: Some(Default::default()),
            class_flags: 8,
            ..Default::default()
        })]);
        let start = CalamityStart {
            order: CastOrder { class: CalamityId::new(0), caster: u32::MAX, player: 4, target: CastTarget::Unit(1) },
            classes: world.calamity_classes.0.clone().unwrap(),
            cast: Some(ResolvedCast { caster: None, player: 4, target: Destination::Unit(key) }),
        };
        let owner = Probe { edits: CountEdits(std::sync::Mutex::new((world, 0))) };
        let (_, BoundCast::Prepared(cast)) = (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| CastBinding::New(&start).acquire(&owner, sim_world))
            .unwrap()
        else {
            panic!("expected a pending launch")
        };
        assert!(matches!(
            cast.launch,
            Some(CastLaunch::Infection(super::super::super::calamity_disease_fx::Launch::Targeted(true)))
        ));
        let state = owner.edits.0.lock().unwrap();
        let fields = state.0.active_casts.head(cast.handle).fields;
        assert_eq!((fields.player_number, fields.int_place_holder1), (4, 1));
        let helper = state.0.contagions.helper(1).unwrap();
        assert_eq!(helper.calamity, Some(cast.handle));
        assert_eq!(state.1, 1);
        if hp > 0 {
            assert_eq!(helper.units, [target]);
            assert_eq!(state.0.units().holders(key), Some(3));
        } else {
            assert!(helper.units.is_empty());
            assert_eq!(state.0.units().holders(key), Some(2));
        }
    }
}

#[test]
fn location_binding_needs_no_live_target_after_loading_media() {
    use crate::units::audio::SoundRecord;
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.rts.size = 1;
    map.reserve_tiles(1);
    map.reset_grid(1);
    let (slot, _) = map.take_next_tile(3.25).unwrap();
    map.set_grid_slot(0, 0, Some(slot));
    world.install_map(map);
    let sound = Arc::new(SoundRecord::new(Default::default()));
    world.shared.sounds.replace(
        [(crate::ids::SoundObjectHandle::fixture(7), Arc::downgrade(&sound), b"quake.wav".as_slice())].into_iter(),
    );
    world.calamity_classes.replace_classes(vec![Some(ClassSnapshot {
        kind: Some(Calamity::kCalamityEarthquake),
        handle: Some(CalamityClassHandle::fixture(1)),
        sounds: [Some(crate::ids::SoundObjectHandle::fixture(7)), None],
        ..Default::default()
    })]);
    let order =
        CastOrder { class: CalamityId::new(0), caster: u32::MAX, player: 0, target: CastTarget::Location(0, 0) };
    let start = order.issue(&mut world).pending.unwrap();
    let owner = CountEdits(std::sync::Mutex::new((world, 0)));
    let (_, BoundCast::Prepared(cast)) = (&owner as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| CastBinding::New(&start).acquire(&owner, sim_world))
        .unwrap()
    else {
        panic!("expected a pending launch")
    };
    let links = (&owner as &dyn GameWorld).inspect(|w| w.active_casts.head(cast.handle).links);
    assert_eq!(links.target_location, Ge3DPoint::new(0.5, 0.5, 3.25));
    assert!(cast.launch.is_none(), "a casterless quake has no origin to sample");
    // One acquisition and the sound delivery, without a third target edit.
    assert_eq!(owner.0.lock().unwrap().1, 1);
}

#[test]
fn assetless_repair_holds_both_links_in_one_edit_of_the_issuing_session() {
    use crate::world::{Player, Unit};
    let mut world = crate::World::new();
    let seat = crate::ids::PlayerId::new(1).unwrap();
    let mut player = Box::new(Player::new());
    let keys = [1, 2].map(|n| {
        let mut unit = Box::new(Unit::new(true));
        unit.rts.player = Some(seat);
        unit.rts.unit_id = 0x0100_0000 + n as u32;
        let (id, handle) = world.units_mut().insert(unit, false);
        player.buckets[n].first = Some(handle);
        player.buckets[n].count = 1;
        id
    });
    world.set_player(seat, player);
    let class = ClassSnapshot {
        kind: Some(Calamity::kCalamityConscription),
        handle: Some(CalamityClassHandle::fixture(27)),
        ..Default::default()
    };
    world.calamity_classes.replace_classes(vec![Some(class)]);
    let saved = || {
        let mut head = CalamityHead::empty();
        head.links.class = Some(CalamityClassHandle::fixture(27));
        head.fields.originating_unit_id = 0x0100_0001;
        head.fields.has_target_unit = true;
        head.fields.target_unit_id = 0x0100_0002;
        head.fields.time_alive = 91.;
        vec![Some(head)]
    };
    let owner = CountEdits(std::sync::Mutex::new((world, 0)));
    let repaired = (&owner as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| RepairedCasts::repair(&owner, saved(), sim_world));
    let head = &repaired.0[0].as_ref().unwrap().head;
    let state = owner.0.lock().unwrap();
    assert_eq!(state.1, 1);
    assert_eq!(head.fields.time_alive, 91.);
    assert_eq!(keys.map(|id| state.0.units().holders(id)), [Some(2), Some(2)]);
    assert_eq!(keys.map(|id| state.0.units().key_of(id)), [head.links.caster_unit, head.links.target_unit]);
}

#[test]
fn admitted_area_effect_without_a_launch_is_never_queued_or_registered() {
    use crate::world::game_hooks::TestOwner;
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.rts.size = 2;
    map.reserve_tiles(1);
    map.reset_grid(4);
    let (slot, _) = map.take_next_tile(3.25).unwrap();
    map.set_grid_slot(1, 0, Some(slot));
    world.install_map(map);
    let db = world.shared.environment.calamities.clone();
    world.calamity_classes.replace_classes(vec![Some(ClassSnapshot {
        kind: Some(Calamity::kCalamityAreaEffect),
        handle: Some(CalamityClassHandle::fixture(17)),
        ..Default::default()
    })]);
    let order =
        CastOrder { class: CalamityId::new(0), caster: u32::MAX, target: CastTarget::Location(1, 0), player: 5 };
    let admission = order.issue(&mut world);
    assert!(admission.accepted());
    let (_, _, cast) = admission.pending.as_ref().unwrap().request(&world.calamity_classes).unwrap();
    let Destination::Location(point) = cast.target else { panic!("expected location") };
    assert_eq!(point, Ge3DPoint::new(1.5, 0.5, 3.25));
    assert!(world.take_outputs().is_none());
    let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(world));
    assert!(owner.update(|sim_world| admission.finish(owner, sim_world)));
    assert_eq!(owner.inspect(|w| w.active_casts.active_count()), 0);
    assert!(owner.update(crate::World::take_outputs).is_none());
}

#[test]
fn drop_launch_uses_the_original_target_position_without_reserving_a_handle() {
    use crate::world::{
        effects::{EffectPlace, EffectRequest},
        game_hooks::TestOwner,
        outputs::Output,
        Unit,
    };
    let mut world = crate::World::new();
    let (_, caster) = world.units_mut().insert(Box::new(Unit::new(true)), false);
    let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(world));
    let at = Ge3DPoint::new(4., 7., 0.);
    let mut links = CalamityHead::empty().links;
    links.target_location = at;
    let graphic = GraphicEffectId::from_handle(151);
    // With no caster or no launch effect the positional sound still plays at the origin.
    assert_eq!(owner.update(|sim_world| links.launch_drop(owner, graphic, false, sim_world)), Ge3DPoint::default());
    links.caster_unit = Some(caster);
    assert_eq!(owner.update(|sim_world| links.launch_drop(owner, None, false, sim_world)), Ge3DPoint::default());
    assert!(owner.update(crate::World::take_outputs).is_none());
    assert_eq!(owner.update(|sim_world| links.launch_drop(owner, graphic, false, sim_world)), at);
    let place = EffectPlace::UnitToPoint { unit: Some(caster), at, goal_index: 0 };
    let request = EffectRequest { graphic_effect: graphic, place };
    assert_eq!(owner.update(crate::World::take_outputs).unwrap(), [Output::Effect { request, reserved: None }]);
    assert_eq!(links.effect_handle.value, 0);
}

#[test]
fn targeted_launch_uses_bound_units_without_another_edit_or_read() {
    for kind in [
        Calamity::kCalamityLogicBomb,
        Calamity::kCalamityMorale,
        Calamity::kCalamityDropObject,
        Calamity::kCalamityConscription,
        Calamity::kCalamityTimeWarp,
        Calamity::kCalamityEarthquake,
        Calamity::kCalamityCloaking,
    ] {
        let mut world = crate::World::new();
        let (key, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        let unit = world.units_mut().get_mut(key).unwrap();
        unit.unit.complex_unit = Some(key);
        unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        unit.unit.hit_points = 10;
        let caster = matches!(kind, Calamity::kCalamityEarthquake | Calamity::kCalamityCloaking).then_some(key);
        let db = world.shared.environment.calamities.clone();
        world.calamity_classes.replace_classes(vec![Some(ClassSnapshot {
            kind: Some(kind),
            handle: Some(CalamityClassHandle::fixture(1)),
            ..Default::default()
        })]);
        let start = CalamityStart {
            order: CastOrder {
                class: CalamityId::new(0),
                caster: if caster.is_some() { 1 } else { u32::MAX },
                player: 7,
                target: CastTarget::Unit(1),
            },
            classes: world.calamity_classes.0.clone().unwrap(),
            cast: Some(ResolvedCast { caster, player: 7, target: Destination::Unit(key) }),
        };
        let owner = CountEdits(std::sync::Mutex::new((world, 0)));
        if matches!(kind, Calamity::kCalamityMorale | Calamity::kCalamityDropObject) {
            assert!((&owner as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| (CastAdmission {
                accepted: true,
                pending: Some(start)
            })
            .finish(&owner, sim_world)));
            let state = owner.0.lock().unwrap();
            assert_eq!(state.1, 1);
            assert_eq!(state.0.units().holders(key), Some(2));
            let (_, actual, fields, links) = state.0.active_casts.order(0).unwrap();
            assert_eq!((actual, fields.player_number, links.effect_handle.value), (kind, 7, 0));
            continue;
        }
        let (_, BoundCast::Prepared(cast)) = (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| CastBinding::New(&start).acquire(&owner, sim_world))
            .unwrap()
        else {
            panic!("expected a pending launch")
        };
        assert_eq!((&owner as &dyn GameWorld).inspect(|w| w.active_casts.head(cast.handle).fields.player_number), 7);
        assert!(matches!(
            (kind, cast.launch),
            (Calamity::kCalamityLogicBomb, Some(CastLaunch::Bomb(Some(_))))
                | (Calamity::kCalamityConscription, Some(CastLaunch::Conscript(_)))
                | (
                    Calamity::kCalamityTimeWarp,
                    Some(CastLaunch::Warp(super::super::super::calamity_warp::Launch::Disabled(_)))
                )
                | (Calamity::kCalamityEarthquake, Some(CastLaunch::Quake(Some(_))))
                | (Calamity::kCalamityCloaking, Some(CastLaunch::Cloak(Some(_))))
        ));
        let state = owner.0.lock().unwrap();
        assert_eq!(state.1, 1);
        assert_eq!(state.0.units().holders(key), Some(if caster.is_some() { 3 } else { 2 }));
        assert_eq!(state.0.units().get(key).unwrap().complex.is_disabled, kind == Calamity::kCalamityTimeWarp);
    }
}

#[test]
fn bomb_checks_protection_after_the_begin_observer_returns() {
    use crate::app::capture::tests::recorded_on;
    use crate::world::game_hooks::{Access, LocalHost, WorldStore};
    use crate::world::outputs::Output;
    struct Session(WorldStore, crate::ids::UnitId);
    impl GameWorld for Session {
        fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
            Access::Connected(self)
        }
    }
    impl LocalHost for Session {
        fn store(&self) -> &WorldStore {
            &self.0
        }
        fn deliver_in(&self, batch: Vec<Output>, sim_world: &mut crate::World) {
            for output in batch {
                if matches!(output, Output::ObserveOrder(OrderObservation::Begin { .. })) {
                    {
                        let world = &mut *sim_world;
                        {
                            assert_eq!(world.units().holders(self.1), Some(2));
                            let target = &mut world.units_mut().get_mut(self.1).unwrap().complex;
                            target.is_disabled = true;
                            target.disabled_reason = Some(ee_data::known::calamity::MIND_CONTROL);
                        }
                    };
                }
            }
        }
    }
    let mut world = crate::World::new();
    let (key, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
    let db = world.shared.environment.calamities.clone();
    world.calamity_classes.replace_classes(vec![Some(ClassSnapshot {
        kind: Some(Calamity::kCalamityLogicBomb),
        handle: Some(CalamityClassHandle::fixture(1)),
        ..Default::default()
    })]);
    let start = CalamityStart {
        order: CastOrder { class: CalamityId::new(0), caster: u32::MAX, player: 7, target: CastTarget::Unit(1) },
        classes: world.calamity_classes.0.clone().unwrap(),
        cast: Some(ResolvedCast { caster: None, player: 7, target: Destination::Unit(key) }),
    };
    recorded_on("bomb protection", db.recording.clone(), |_| {
        let owner = Session(WorldStore::new(world), key);
        let (_, BoundCast::Prepared(cast)) = (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| CastBinding::New(&start).acquire(&owner, sim_world))
            .unwrap()
        else {
            panic!("expected a pending launch")
        };
        assert!(matches!(cast.launch, Some(CastLaunch::Bomb(None))));
    });
}

#[test]
fn bomb_preserves_the_launch_point_across_reentrant_capture() {
    use crate::app::capture::tests::recorded_on;
    use crate::world::{
        effects::EffectPlace,
        game_hooks::{Access, LocalHost, WorldStore},
        outputs::Output,
    };
    struct Session(WorldStore, crate::ids::UnitId, std::sync::Mutex<Vec<&'static str>>);
    impl GameWorld for Session {
        fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
            Access::Connected(self)
        }
    }
    impl LocalHost for Session {
        fn store(&self) -> &WorldStore {
            &self.0
        }
        fn deliver_in(&self, batch: Vec<Output>, sim_world: &mut crate::World) {
            for output in batch {
                let event = match output {
                    Output::ObserveOrder(OrderObservation::Begin { .. }) => "begin",
                    Output::ObserveOrder(OrderObservation::StartPoint(at)) => {
                        assert_eq!(at.x, 7.);
                        {
                            let world = &mut *sim_world;
                            world.units_mut().get_mut(self.1).unwrap().rts.tile_xy.get_or_insert_default()[0] = 42
                        };
                        "point"
                    }
                    Output::Effect { request, .. } => {
                        assert!(matches!(request.place,EffectPlace::UnitToPoint{at,..} if at.x==7.));
                        "effect"
                    }
                    _ => continue,
                };
                self.2.lock().unwrap().push(event);
            }
        }
    }
    let mut world = crate::World::new();
    let (key, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let unit = world.units_mut().get_mut(key).unwrap();
    unit.unit.complex_unit = Some(key);
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    unit.unit.hit_points = 10;
    unit.rts.tile_xy.get_or_insert_default()[0] = 7;
    let graphic = Some(
        world
            .shared
            .graphic_effects
            .fixture(ee_data::tables::EeDataGraphicEffectFields { kind: 0x14, ..Default::default() }, None),
    );
    let db = world.shared.environment.calamities.clone();
    world.calamity_classes.replace_classes(vec![Some(ClassSnapshot {
        kind: Some(Calamity::kCalamityLogicBomb),
        handle: Some(CalamityClassHandle::fixture(1)),
        effects: [graphic, None, None, None],
        ..Default::default()
    })]);
    let start = CalamityStart {
        order: CastOrder { class: CalamityId::new(0), caster: 1, player: 7, target: CastTarget::Unit(1) },
        classes: world.calamity_classes.0.clone().unwrap(),
        cast: Some(ResolvedCast { caster: Some(key), player: 7, target: Destination::Unit(key) }),
    };
    recorded_on("bomb point", db.recording.clone(), |_| {
        let owner = Session(WorldStore::new(world), key, Default::default());
        let (_, BoundCast::Prepared(cast)) = (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| CastBinding::New(&start).acquire(&owner, sim_world))
            .unwrap()
        else {
            panic!("expected a pending launch")
        };
        assert!(matches!(cast.launch, Some(CastLaunch::Bomb(Some(_)))));
        assert_eq!(*owner.2.lock().unwrap(), ["begin", "point", "effect"]);
    });
}

#[test]
fn bomb_mark_precedes_disable_and_the_effect_can_relink_the_target() {
    use crate::app::capture::tests::recorded_on;
    use crate::world::{
        game_hooks::{Access, LocalHost, WorldStore},
        outputs::Output,
        Unit,
    };
    struct Session {
        store: WorldStore,

        part: crate::ids::UnitId,
        next: crate::ids::UnitId,
        events: std::sync::Mutex<Vec<&'static str>>,
    }
    impl GameWorld for Session {
        fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
            Access::Connected(self)
        }
    }
    impl LocalHost for Session {
        fn store(&self) -> &WorldStore {
            &self.store
        }
        fn deliver_in(&self, batch: Vec<Output>, sim_world: &mut crate::World) {
            for record in batch {
                let (_, _, fields, links) = {
                    let w = &mut *sim_world;
                    w.active_casts.order(0).unwrap()
                };
                let event = match record {
                    Output::ObserveOrder(OrderObservation::BombMark) => {
                        assert!(fields.bool_place_holder1 && !fields.bool_place_holder2);
                        "mark"
                    }
                    Output::Effect { reserved: None, .. } => {
                        assert!(!fields.bool_place_holder2);
                        "placed"
                    }
                    Output::ObserveOrder(OrderObservation::BombDisable) => {
                        assert!(fields.bool_place_holder2);
                        "disable"
                    }
                    Output::Effect { reserved: Some(_), .. } => {
                        assert_eq!(links.effect_handle.value, 0);
                        {
                            let w = &mut *sim_world;
                            w.units_mut().get_mut(self.part).unwrap().unit.complex_unit = Some(self.next)
                        };
                        "reserved"
                    }
                    _ => continue,
                };
                self.events.lock().unwrap().push(event);
            }
        }
    }
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.));
    map.terrain.create_flat_mesh(8, 8);
    world.install_map(map);
    let [first, next] = [(); 2].map(|_| {
        let mut unit = Box::new(Unit::new(true));
        unit.unit.hit_points = 3;
        unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        world.units_mut().insert(unit, false).0
    });
    let mut unit = Box::new(Unit::new(false));
    unit.unit.complex_unit = Some(first);
    let (part, target) = world.units_mut().insert(unit, false);
    let graphic = Some(
        world
            .shared
            .graphic_effects
            .fixture(ee_data::tables::EeDataGraphicEffectFields { kind: 2, ..Default::default() }, None),
    );
    let db = world.shared.environment.calamities.clone();
    let class = ClassSnapshot {
        handle: Some(CalamityClassHandle::fixture(1)),
        kind: Some(Calamity::kCalamityLogicBomb),
        effects: [None, graphic, graphic, None],
        lifetime: 100.,
        bomb_time2: 5,
        bomb_time3: 10,
        ..Default::default()
    };
    let mut head = Box::new(CalamityHead::empty());
    head.fields.time_alive = 12.;
    head.links.target_unit = Some(target);
    head.links.target_location = Ge3DPoint::new(4., 4., 0.);
    head.links.class = Some(CalamityClassHandle::fixture(1));
    let (handle, _) = world.active_casts.activate_order(head, &class);
    world.calamity_classes.replace_classes(vec![Some(class)]);
    let owner = Session { store: WorldStore::new(world), part, next, events: Default::default() };
    recorded_on("bomb tick", db.recording.clone(), |_| {
        for _ in 0..2 {
            let completed = (&owner as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| CalamityTick::begin(&db, 12.).update_units(&owner, sim_world))
                .unwrap();
            assert_eq!(completed.handle, handle);
            assert_eq!(completed.kind, Calamity::kCalamityLogicBomb);
            assert_eq!(completed.result, 0);
            assert!(completed.capture);
            assert_eq!(completed.before + 12., completed.fields.time_alive);
            assert_eq!(completed.lifetime, 100.);
        }
    });
    assert_eq!(*owner.events.lock().unwrap(), ["mark", "placed", "disable", "reserved"]);
    assert_eq!(owner.store.inspect(|w| w.active_casts.order(0).unwrap()).3.effect_handle.value, 1);
    owner.store.inspect(|w| {
        assert!(!w.units().get(first).unwrap().complex.is_disabled);
        assert!(w.units().get(next).unwrap().complex.is_disabled);
    });
}

#[test]
fn captured_quiet_cast_registers_only_after_started() {
    use crate::app::capture::tests::recorded_on;
    use crate::world::game_hooks::{Access, LocalHost, WorldStore};
    use crate::world::outputs::Output;
    struct Probe(WorldStore, std::sync::Mutex<Vec<OrderObservation>>);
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
            for output in batch {
                if let Output::ObserveOrder(event) = output {
                    let active = {
                        let w = &mut *sim_world;
                        w.active_casts.active_handle(0)
                    };
                    if let OrderObservation::Saved { handle, .. } = &event {
                        assert_eq!(active, Some(*handle));
                    } else {
                        assert_eq!(active, None);
                    }
                    self.1.lock().unwrap().push(event);
                }
            }
        }
    }
    for kind in [Calamity::kCalamityMorale, Calamity::kCalamityDropObject] {
        let mut world = crate::World::new();
        let (key, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        let db = world.shared.environment.calamities.clone();
        world.calamity_classes.replace_classes(vec![Some(ClassSnapshot {
            kind: Some(kind),
            handle: Some(CalamityClassHandle::fixture(1)),
            ..Default::default()
        })]);
        let start = CalamityStart {
            order: CastOrder { class: CalamityId::new(0), caster: u32::MAX, player: 7, target: CastTarget::Unit(1) },
            classes: world.calamity_classes.0.clone().unwrap(),
            cast: Some(ResolvedCast { caster: None, player: 7, target: Destination::Unit(key) }),
        };
        let owner = Probe(WorldStore::new(world), Default::default());
        recorded_on("quiet start", db.recording.clone(), |_| {
            let admission = CastAdmission { accepted: true, pending: Some(start) };
            assert!((&owner as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| admission.finish(&owner, sim_world)));
        });
        let handle = owner.0.inspect(|w| w.active_casts.active_handle(0).unwrap());
        assert_eq!(
            *owner.1.lock().unwrap(),
            [
                OrderObservation::Begin { handle },
                OrderObservation::Started { handle, started: true },
                OrderObservation::Saved { handle, slot: 0 }
            ]
        );
    }
}

#[test]
fn failed_bomb_returns_both_holders_in_one_edit_without_registering_a_slot() {
    let mut world = crate::World::new();
    let (key, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let unit = world.units_mut().get_mut(key).unwrap();
    unit.unit.complex_unit = Some(key);
    unit.complex.is_disabled = true;
    unit.complex.disabled_reason = Some(ee_data::known::calamity::MIND_CONTROL);
    let db = world.shared.environment.calamities.clone();
    world.calamity_classes.replace_classes(vec![Some(ClassSnapshot {
        kind: Some(Calamity::kCalamityLogicBomb),
        handle: Some(CalamityClassHandle::fixture(1)),
        ..Default::default()
    })]);
    let start = CalamityStart {
        order: CastOrder { class: CalamityId::new(0), caster: 1, player: 7, target: CastTarget::Unit(1) },
        classes: world.calamity_classes.0.clone().unwrap(),
        cast: Some(ResolvedCast { caster: Some(key), player: 7, target: Destination::Unit(key) }),
    };
    let owner = CountEdits(std::sync::Mutex::new((world, 0)));
    let admission = CastAdmission { accepted: true, pending: Some(start) };
    assert!(
        (&owner as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| admission.finish(&owner, sim_world))
    );
    let (world, edits) = owner.0.into_inner().unwrap();
    assert_eq!(edits, 1);
    assert_eq!(world.units().holders(key), Some(1));
    assert_eq!(world.active_casts.active_count(), 0);
}
