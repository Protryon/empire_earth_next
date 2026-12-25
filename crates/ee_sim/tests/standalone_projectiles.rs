//! A server turn owns the retained generations and damage draws even if
//! every presentation record returned to its caller is discarded.
use ee_base::math::types::{Ge3DPoint, GeTransformation};
use ee_base::random::RandomStream;
use ee_data::tables::EeDataGraphicEffectFields;
use ee_sim::save_versions::SaveVersion;
use ee_sim::unit_ids::Domains;
use ee_sim::units::physics_save::EeUnitsPhysicsSaved;
use ee_sim::{
    geom::{
        graphic::GraphicGeometry,
        graphic_store::{GraphicDefinition, GraphicTable},
        model_info::ModelInfo,
        model_store::{CemFrame, CemModel, Counts},
    },
    ids::{ClassId, SavedUnitId, UnitHandle, UnitId},
    units::tick_driver::offline::{Server, Turn},
    world::{
        effects::{EffectPlace, EffectRequest},
        game_hooks::WorldStore,
        graphic_effects::EffectRow,
        outputs::Output,
        Unit, UnitClass, UnitClassUpgrade,
    },
    World,
};
use std::rc::Rc;

fn queue_two_ticks(world: &mut World) {
    world.install_legacy_physics(EeUnitsPhysicsSaved { ticks_to_process: 2, ..world.saved_physics() });
}

fn fixture(recycle: bool) -> (World, [(UnitId, UnitHandle); 2]) {
    let mut world = World::new();
    world.set_standalone_rate(1, 1.);
    world.publish_clock();
    world.restore_gameplay_seed(123);
    if recycle {
        let old = [0, 1].map(|_| world.units_mut().insert(Box::new(Unit::new(true)), false).0);
        for key in old {
            world.units_mut().remove(key);
        }
    }
    let mut table = GraphicTable::default();
    let mut model = GraphicDefinition::default();
    model.fields.media_index = 1;
    // One attack point and no weapon: shots start and end at the default point.
    let shape = CemModel {
        counts: Some(Counts { frame: 1, tag_point: 1, ..Default::default() }),
        tag_point_names: vec![b"attack".to_vec()],
        frames: vec![CemFrame {
            tag_points: vec![Ge3DPoint::new(1., 0., 2.)],
            transform: GeTransformation::IDENTITY,
            ..Default::default()
        }],
        ..Default::default()
    };
    let geometry = GraphicGeometry::from_model(&ModelInfo::from_cem(&shape, &[]));
    let handle = table.push_with_geometry(model, geometry);
    world.install_graphics(table);
    let mut stats = UnitClassUpgrade::new(None);
    stats.links.model = handle;
    stats.fields.max_velocity = 1.;
    let stats = Some(world.register_upgrade(stats));
    let class = ClassId::new(1);
    let mut space = UnitClass::new();
    space.fields.domains = Domains::SPACE;
    world.unit_classes_mut().insert(class, space);
    let units = [(1., 1), (11., 2)].map(|(y, raw)| {
        let mut unit = Box::new(Unit::new(true));
        unit.rts.object_kind = ee_sim::units::kinds::ObjectKind::ComplexUnit;
        unit.rts.unit_id = raw;
        unit.unit.unit_class = Some(class);
        unit.unit.hit_points = 1;
        unit.unit.stats = stats;
        unit.physical_model.location = GeTransformation::IDENTITY;
        unit.physical_model.location.m[1][3] = y;
        let (key, handle) = world.units_mut().insert(unit, false);
        world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
        world.units_mut().register_saved_id(SavedUnitId::new(raw), key);
        (key, handle)
    });
    let row = |kind, duration| {
        Some(EffectRow {
            fields: EeDataGraphicEffectFields {
                kind,
                param2: if matches!(kind, 0x3e | 0x29) { 0.25 } else { 0. },
                int_param1: if kind == 0x29 { 3 } else { 0 },
                param3: if kind == 0x29 { 0.1 } else { 0. },
                size: if kind == 0x29 { 0.5 } else { 0. },
                detail_level: if matches!(kind, 0xf | 0x10) { 2 } else { 0 },
                duration,
                param5: 0.75,
                param7: 0.75,
                ..Default::default()
            },
            object: None,
            linked: [3, 0, 0],
        })
    };
    let graphics = world.shared.graphic_effects.clone();
    graphics.replace(vec![
        None,
        row(0x21, 625),
        row(0x40, 1500),
        Some(EffectRow { fields: Default::default(), object: None, linked: [0; 3] }),
        row(0xf, 0),
        row(0x10, 0),
        row(0xd, 0),
        row(0x29, 0),
        row(0x2e, 1000),
        row(0x3a, 2000),
        row(0x3e, 0),
        row(0x3a, 30000),
    ]);
    (world, units)
}

fn icon(world: &World, index: u32, unit: UnitHandle) -> EffectRequest<'static> {
    EffectRequest {
        graphic_effect: world.shared.graphic_effects.id(index),
        place: EffectPlace::Unit { unit: Some(unit), keeps_unit: false, tag_point: 0, goal_index: 0 },
    }
}

#[test]
fn area_icons_without_a_manager_preserve_the_same_checkpoint_at_low_and_high_detail() {
    let run = |detail| {
        let (mut world, [(key, source), _]) = fixture(false);
        world.shared.graphic_effects.set_detail(detail);
        world.start_offline_projectiles();
        world.units_mut().get_mut(key).unwrap().complex.num_area_effects = 1;
        for index in [4, 5] {
            assert!(!world.create_effect(icon(&world, index, source)).handle.is_none());
        }
        // Discard all projections, even before the first physics tick.
        drop(world.take_outputs());
        let bytes = world.checkpoint_projectiles().unwrap();
        queue_two_ticks(&mut world);
        let store = Rc::new(WorldStore::new(world));
        assert!(Server::default().step(&store, None, Turn::default()).tick.unwrap().is_some());
        store.inspect(|w| {
            assert_eq!(w.units().holders(key), Some(2));
            assert_eq!(w.units().get(key).unwrap().complex.num_area_effects, 0);
            (bytes, w.checkpoint_projectiles().unwrap(), w.gameplay_seed())
        })
    };
    assert_eq!(run(0), run(2));
}

#[test]
fn icons_follow_the_swapped_unit_and_consume_counts_only_in_effect_order() {
    use ee_sim::{app::active::flush_world, world::outputs::UnitSwap};
    for started in [false, true] {
        let (mut world, [(old, from), (new, _)]) = fixture(false);
        if started {
            world.start_offline_projectiles();
        }
        let oldest = world.create_effect(icon(&world, 4, from)).handle;
        let newest = world.create_effect(icon(&world, 5, from)).handle;
        assert!(!oldest.is_none() && !newest.is_none());
        let canceled = world.create_effect(icon(&world, 4, from)).handle;
        world.destroy_effect(canceled);
        assert!(world.queue_unit_swap(UnitSwap { old, new }));
        world.units_mut().get_mut(old).unwrap().complex.num_area_effects = 1;
        world.units_mut().get_mut(new).unwrap().complex.num_area_effects = 1;
        let store = Rc::new(WorldStore::new(world));
        store.update(|sim_world| flush_world(store.as_ref(), sim_world));
        let mut server = Server::default();
        let state = || {
            store.inspect(|w| {
                [old, new]
                    .map(|id| (w.units().get(id).unwrap().complex.num_area_effects, w.units().holders(id).unwrap()))
            })
        };
        assert!(server.step(&store, None, Turn::default()).tick.unwrap().is_none());
        assert_eq!(state(), [(1, 1), (1, 4)]);
        store.update(queue_two_ticks);
        assert!(server.step(&store, None, Turn::default()).tick.unwrap().is_some());
        assert_eq!(state(), [(1, 1), (0, 2)]);
        // The newest live icon consumed the count and the oldest survived.
        store.update(|w| w.destroy_effect(oldest));
        assert!(server.step(&store, None, Turn::default()).tick.unwrap().is_some());
        assert_eq!(state(), [(1, 1), (0, 1)]);
    }
}

#[test]
fn an_icon_checkpoint_rejects_a_second_endpoint_before_adding_any_holders() {
    let (mut world, [(_, from), _]) = fixture(false);
    world.start_offline_projectiles();
    let active = world.create_effect(icon(&world, 4, from)).handle;
    assert!(!active.is_none());
    drop(world.take_outputs());
    let bytes = world.checkpoint_projectiles().unwrap();
    let mut invalid = bytes.clone();
    // The target immediately precedes the empty destruction queue.
    let target = invalid.len() - 8;
    assert_eq!(invalid[target..target + 4], u32::MAX.to_le_bytes());
    invalid[target..target + 4].copy_from_slice(&2u32.to_le_bytes());
    let (mut restored, [(a, _), (b, _)]) = fixture(true);
    assert!(restored.restore_projectiles(&invalid).is_err());
    assert_eq!([a, b].map(|id| restored.units().holders(id)), [Some(1), Some(1)]);
    restored.restore_projectiles(&bytes).unwrap();
    assert_eq!([a, b].map(|id| restored.units().holders(id)), [Some(2), Some(1)]);
    assert_eq!(restored.checkpoint_projectiles().unwrap(), bytes);
}

#[test]
fn direct_idle_turn_installs_queued_projectiles_exactly_once_before_drawing() {
    use ee_sim::units::tick_driver::offline::{advance, Inputs};
    let (mut world, [(a, from), (b, to)]) = fixture(false);
    let request = EffectRequest {
        graphic_effect: world.shared.graphic_effects.id(1),
        place: EffectPlace::BetweenUnits { from: Some(from), to: Some(to) },
    };
    let shot = world.create_effect(request).handle;
    let store = Rc::new(WorldStore::new(world));
    for _ in 0..2 {
        assert!(advance(&store, Inputs::default()).unwrap().is_none());
        store.inspect(|world| {
            assert_eq!(world.gameplay_seed(), 123);
            assert_eq!(world.saved_physics().num_ticks_done, 0);
            assert_eq!([a, b].map(|id| world.units().holders(id).unwrap()), [1, 2]);
        });
    }
    let outputs = store.update(World::take_outputs).unwrap();
    assert_eq!(outputs, [Output::Effect { request, reserved: Some(shot) }]);
}

#[test]
fn idle_cancellation_and_impact_retain_the_right_endpoints_without_rendering() {
    let (mut world, [(a, from), (b, to)]) = fixture(false);
    let graphics = world.shared.graphic_effects.clone();
    let mut draws = RandomStream::default();
    draws.set_seed(123);
    let request = |i| EffectRequest {
        graphic_effect: graphics.id(i),
        place: EffectPlace::BetweenUnits { from: Some(from), to: Some(to) },
    };
    let shot = world.create_effect(request(1)).handle;
    let store = Rc::new(WorldStore::new(world));
    let mut server = Server::default();
    let step = server.step(&store, None, Turn::default());
    assert!(step.tick.unwrap().is_none());
    assert_eq!(step.outputs, [Output::Effect { request: request(1), reserved: Some(shot) }]);
    let holders = || store.inspect(|world| [a, b].map(|id| world.units().holders(id).unwrap()));
    assert_eq!(holders(), [1, 2]);
    let canceled = store.update(|world| {
        let id = world.create_effect(request(2)).handle;
        world.destroy_effect(id);
        id
    });
    assert_eq!(holders(), [2, 3]);
    let step = server.step(&store, None, Turn::default());
    assert!(step.tick.unwrap().is_none());
    assert_eq!(
        step.outputs,
        [Output::Effect { request: request(2), reserved: Some(canceled) }, Output::DestroyEffect(canceled)]
    );
    assert_eq!(holders(), [2, 3]);
    let beam = store.update(|world| world.create_effect(request(2)).handle);
    assert_eq!(holders(), [3, 4]);
    store.update(queue_two_ticks);
    let first = server.step(&store, None, Turn::default());
    assert!(first.tick.unwrap().is_some());
    assert!(first.outputs.contains(&Output::Effect { request: request(2), reserved: Some(beam) }));
    assert_eq!(holders(), [2, 3]);
    for _ in 0..2 {
        draws.generate();
    } // physics tick and wind
    assert_eq!(store.inspect(|world| world.gameplay_seed()), draws.seed());
    let second = server.step(&store, None, Turn::default());
    assert!(second.tick.unwrap().is_some());
    let impacts: Vec<_> = second
        .outputs
        .iter()
        .filter_map(|event| match event {
            Output::Effect {
                request: EffectRequest { graphic_effect, place: EffectPlace::Placed { at } },
                reserved: None,
            } if *graphic_effect == graphics.id(3) => Some(*at),
            _ => None,
        })
        .collect();
    assert_eq!(impacts, [Ge3DPoint::new(1., 11., 2.), Ge3DPoint::new(1., 7.25, 2.)]);
    assert_eq!(holders(), [1, 1]);
    for _ in 0..6 {
        draws.generate();
    } // physics, wind and two rolls
    assert_eq!(store.inspect(|world| world.gameplay_seed()), draws.seed());
}

#[test]
fn restored_flight_rebinds_generations_and_preserves_remaining_ticks_and_fifo() {
    let (mut world, [(a, from), (b, to)]) = fixture(false);
    world.start_offline_projectiles();
    let launch = |w: &mut World, index| {
        w.create_effect(EffectRequest {
            graphic_effect: w.shared.graphic_effects.id(index),
            place: EffectPlace::BetweenUnits { from: Some(from), to: Some(to) },
        })
        .handle
    };
    launch(&mut world, 1);
    launch(&mut world, 2);
    let canceled = launch(&mut world, 2);
    assert!(world.checkpoint_projectiles().is_err()); // outputs still queued
    queue_two_ticks(&mut world);
    let live = Rc::new(WorldStore::new(world));
    let mut server = Server::default();
    assert!(server.step(&live, None, Turn::default()).tick.unwrap().is_some());
    live.update(|w| {
        w.destroy_effect(canceled);
        drop(w.take_outputs());
    });
    let bytes = live.inspect(World::checkpoint_projectiles).unwrap();
    let (mut other, [(c, _), (d, _)]) = fixture(true);
    assert_ne!(a, c);
    assert_ne!(b, d);
    other.install_legacy_physics(live.inspect(|world| world.saved_physics()));
    other.restore_gameplay_seed(live.inspect(|world| world.gameplay_seed()));

    // A late parse failure must not transfer even the first holder.
    for cut in 0..bytes.len() {
        assert!(other.restore_projectiles(&bytes[..cut]).is_err());
    }
    let mut trailing = bytes.clone();
    trailing.push(0);
    assert!(other.restore_projectiles(&trailing).is_err());
    assert_eq!([c, d].map(|key| other.units().holders(key).unwrap()), [1, 1]);
    other.restore_projectiles(&bytes).unwrap();
    assert!(other.restore_projectiles(&bytes).is_err());
    assert_eq!([c, d].map(|key| other.units().holders(key).unwrap()), [3, 4]);
    assert_eq!(other.checkpoint_projectiles().unwrap(), bytes);

    let restored = Rc::new(WorldStore::new(other));
    let finish = |store: &Rc<WorldStore>, server: &mut Server, keys: [UnitId; 2]| {
        let tick = server.step(store, None, Turn::default());
        assert!(tick.tick.unwrap().is_some());
        let points: Vec<_> = tick
            .outputs
            .into_iter()
            .filter_map(|output| match output {
                Output::Effect { request: EffectRequest { place: EffectPlace::Placed { at }, .. }, .. } => Some(at),
                _ => None,
            })
            .collect();
        store.inspect(|w| {
            assert_eq!(keys.map(|id| w.units().holders(id).unwrap()), [1, 1]);
            (
                points,
                w.units().get(keys[1]).unwrap().complex.roll.to_bits(),
                w.gameplay_seed(),
                w.checkpoint_projectiles().unwrap(),
            )
        })
    };
    let expected = finish(&live, &mut server, [a, b]);
    assert_eq!(expected.0.len(), 2);
    assert_eq!(finish(&restored, &mut Server::default(), [c, d]), expected);
}

#[test]
fn missing_ambiguous_or_exhausted_unit_cannot_partially_restore() {
    let (mut src, [(_, from), (_, to)]) = fixture(false);
    src.start_offline_projectiles();
    src.create_effect(EffectRequest {
        graphic_effect: src.shared.graphic_effects.id(2),
        place: EffectPlace::BetweenUnits { from: Some(from), to: Some(to) },
    });
    drop(src.take_outputs());
    let bytes = src.checkpoint_projectiles().unwrap();
    let (mut dest, [(a, _), (b, _)]) = fixture(true);
    dest.units_mut().set_holders(b, u32::MAX);
    assert!(dest.restore_projectiles(&bytes).is_err());
    assert_eq!(dest.units().holders(a), Some(1));
    dest.units_mut().set_holders(b, 1);
    let mut duplicate = Box::new(Unit::new(true));
    duplicate.rts.unit_id = 2;
    let extra = dest.units_mut().insert(duplicate, false).0;
    assert!(dest.restore_projectiles(&bytes).is_err());
    dest.units_mut().remove(extra);
    dest.units_mut().remove(b);
    assert!(dest.restore_projectiles(&bytes).is_err());
    assert_eq!(dest.units().holders(a), Some(1));
}

#[test]
fn a_beam_does_not_repeat_an_impact_that_preceded_the_checkpoint() {
    let install = |w: &World, duration| {
        w.shared.graphic_effects.replace(vec![
            None,
            Some(EffectRow {
                fields: EeDataGraphicEffectFields { kind: 0x40, duration, param7: 0.25, ..Default::default() },
                object: None,
                linked: [2, 0, 0],
            }),
            Some(EffectRow { fields: Default::default(), object: None, linked: [0; 3] }),
        ]);
    };
    let (mut src, [(_, unit), _]) = fixture(false);
    install(&src, 1500);
    src.create_effect(EffectRequest {
        graphic_effect: src.shared.graphic_effects.id(1),
        place: EffectPlace::UnitToPoint { unit: Some(unit), at: Ge3DPoint::new(4., 5., 6.), goal_index: 0 },
    });
    queue_two_ticks(&mut src);
    let store = Rc::new(WorldStore::new(src));
    let first = Server::default().step(&store, None, Turn::default());
    assert!(first.tick.unwrap().is_some());
    assert!(first.outputs.iter().any(|event| matches!(event, Output::Effect { reserved: None, .. })));
    let bytes = store.inspect(World::checkpoint_projectiles).unwrap();
    let (mut other, [(id, _), _]) = fixture(true);
    install(&other, 3000);
    assert!(other.restore_projectiles(&bytes).is_err());
    assert_eq!(other.units().holders(id), Some(1));
    install(&other, 1500);
    other.install_legacy_physics(store.inspect(|world| world.saved_physics()));
    other.restore_gameplay_seed(store.inspect(|world| world.gameplay_seed()));
    other.restore_projectiles(&bytes).unwrap();
    assert_eq!(other.units().holders(id), Some(2));
    let restored = Rc::new(WorldStore::new(other));
    let last = Server::default().step(&restored, None, Turn::default());
    assert!(last.tick.unwrap().is_some());
    assert!(!last.outputs.iter().any(|event| matches!(event, Output::Effect { .. })));
    assert_eq!(restored.inspect(|w| w.units().holders(id)), Some(1));
}

#[test]
fn startup_replays_completed_swaps_in_launch_order() {
    use ee_sim::{app::active::flush_world, world::outputs::UnitSwap};
    for started in [false, true] {
        let (mut world, [(source, from), (victim, to)]) = fixture(false);
        if started {
            world.start_offline_projectiles();
        }
        let table = world.shared.graphic_effects.clone();
        let launch = |index| EffectRequest {
            graphic_effect: table.id(index),
            place: EffectPlace::BetweenUnits { from: Some(from), to: Some(to) },
        };
        world.create_effect(launch(1));
        world.create_effect(launch(2));
        let swap = UnitSwap { old: victim, new: source };
        assert!(world.queue_unit_swap(swap));
        let store = Rc::new(WorldStore::new(world));
        store.update(|sim_world| flush_world(store.as_ref(), sim_world));
        // This beam is newer than the swap. It keeps its original target.
        store.update(|w| w.create_effect(launch(2)));
        let mut server = Server::default();
        store.update(queue_two_ticks);
        let first = server.step(&store, None, Turn::default());
        assert!(first.tick.unwrap().is_some());
        assert!(first.outputs.windows(2).any(|events| events == [Output::SwapCamera(swap), Output::SwapEffects(swap)]));
        let holders = || store.inspect(|w| [source, victim].map(|id| w.units().holders(id).unwrap()));
        // Shot attachment, first beam attachment and target, second beam attachment.
        assert_eq!(holders(), [5, 2]);
        let last = server.step(&store, None, Turn::default());
        assert!(last.tick.unwrap().is_some());
        let hits: Vec<_> = last
            .outputs
            .iter()
            .filter_map(|event| match event {
                Output::Effect { request: EffectRequest { place: EffectPlace::Placed { at }, .. }, .. } => Some(at.y),
                _ => None,
            })
            .collect();
        // Both beams use the current target transform. The shot keeps its path.
        assert_eq!(hits, [11., 1., 7.25]);
        assert_eq!(holders(), [1, 1]);
    }
}

#[test]
fn a_reused_address_cannot_redirect_a_queued_launch_or_swap() {
    use ee_sim::world::outputs::UnitSwap;
    for started in [false, true] {
        let (mut world, [(source, from), (victim, to)]) = fixture(false);
        if started {
            world.start_offline_projectiles();
        }
        world.create_effect(EffectRequest {
            graphic_effect: world.shared.graphic_effects.id(2),
            place: EffectPlace::BetweenUnits { from: Some(from), to: Some(to) },
        });
        let removed = world.units_mut().remove(victim).unwrap();
        let (other, handle) = world.units_mut().insert(removed.unit, false);
        assert_eq!(handle, to);
        assert_ne!(other, victim);
        world.units_mut().get_mut(other).unwrap().unit.complex_unit = Some(other);
        assert!(!world.queue_unit_swap(UnitSwap { old: source, new: victim }));
        queue_two_ticks(&mut world);
        let store = Rc::new(WorldStore::new(world));
        let mut server = Server::default();
        let mut draws = RandomStream::default();
        draws.set_seed(123);
        for pass in 1..=2 {
            let step = server.step(&store, None, Turn::default());
            assert!(step.tick.unwrap().is_some());
            assert!(!step.outputs.iter().any(|event| matches!(event, Output::Effect { reserved: None, .. })));
            draws.generate();
            draws.generate();
            assert_eq!(store.inspect(|world| world.gameplay_seed()), draws.seed());
            store.inspect(|w| {
                assert_eq!(w.units().holders(other), Some(1));
                assert_eq!(w.units().holders(source), Some(if started && pass == 1 { 2 } else { 1 }));
            });
        }
    }
}

#[test]
fn match_installs_projectile_holds_only_when_the_turn_is_restored() {
    use ee_sim::{
        ids::PlayerId,
        units::tick_driver::offline::{MatchArchive, MatchSections, MatchUnits, Roster, Seat, UnitArchive},
    };

    // Both sessions install equivalent definitions, never the same handles.
    let player = PlayerId::new(1).unwrap();
    let content = |recycle, roster: &Roster| {
        let (mut w, units) = fixture(recycle);
        // Restore the same active icon under a different display preference.
        w.shared.graphic_effects.set_detail(if recycle { 2 } else { 0 });
        w.retire_clock();
        roster.install(&mut w).unwrap();
        let class = ClassId::new(1);
        let row = w.unit_classes_mut().get_mut(class).unwrap();
        row.fields.is_complex = 1;
        row.fields.unit_type = ClassId::new(1);
        let upgrade = w.units().get(units[0].0).unwrap().unit.stats;
        w.upgrade_mut(upgrade).unwrap().links.unit_class = Some(class);
        w.player_mut(player).unwrap().objects.upgrades = vec![None, upgrade];
        (w, units)
    };
    let roster = Roster { seats: vec![Seat::human(player)], teams: vec![vec![player]] };
    let (mut world, [(a, from), (b, to)]) = content(false, &roster);
    let ids = [1, 2].map(|i| SavedUnitId::from_parts(player, i));
    for ((key, handle), id) in [(a, from), (b, to)].into_iter().zip(ids) {
        let u = world.units_mut().get_mut(key).unwrap();
        u.rts.unit_id = id.raw();
        u.rts.player = Some(player);
        world.units_mut().register_saved_id(id, key);
        let bucket = &mut world.player_mut(player).unwrap().buckets[id.sequence() as usize];
        bucket.first = Some(handle);
        bucket.count = 1;
    }
    world.units_mut().get_mut(a).unwrap().rts.next = Some(b);
    world.units_mut().get_mut(b).unwrap().rts.previous = Some(a);
    let seat = world.player_mut(player).unwrap();
    seat.rts.unit_count = 2;
    seat.objects.first_unit = Some(from);
    seat.objects.last_unit = Some(to);

    world.start_offline_projectiles();
    let active_icon = world.create_effect(icon(&world, 5, from)).handle;
    assert!(!active_icon.is_none());
    for index in [1, 2] {
        world.create_effect(EffectRequest {
            graphic_effect: world.shared.graphic_effects.id(index),
            place: EffectPlace::BetweenUnits { from: Some(from), to: Some(to) },
        });
    }
    queue_two_ticks(&mut world);
    let live = Rc::new(WorldStore::new(world));
    let mut server = Server::default();
    assert!(server.step(&live, None, Turn::default()).tick.unwrap().is_some());
    live.update(|w| {
        // An admitted icon survived the first tick. A rebuild before
        // checkpoint requests its retirement on the following tick.
        w.units_mut().get_mut(a).unwrap().complex.num_area_effects = 1;
        // The beam follows the target. The shot continues along its initial line.
        w.units_mut().get_mut(b).unwrap().physical_model.location.m[1][3] = 23.;
        assert!(UnitArchive::capture(w).is_err());
        w.units_mut().add_holder(b).unwrap();
    });
    let save = |store: &WorldStore, server: &Server, units| {
        MatchArchive::save(store, server, MatchSections { units, ai: false, terrain: false, round: None })
    };
    // A real projectile must not mask any unrelated extra reference.
    assert!(save(&live, &server, MatchUnits::All).is_err());
    live.update(|w| assert_eq!(w.units_mut().release_holder(b), Some(3)));
    let bytes = save(&live, &server, MatchUnits::Roster).unwrap();
    let archive = MatchArchive::decode(&bytes).unwrap();
    let (mut world, stale) = content(true, &archive.roster);
    for (key, _) in stale {
        world.units_mut().remove(key).unwrap();
    }
    archive.units.as_ref().unwrap().install(&mut world).unwrap();
    let keys = ids.map(|id| world.units().id_by_saved(id).unwrap());
    assert_ne!(keys, [a, b]);
    let holds = |w: &World| keys.map(|key| w.units().holders(key).unwrap());
    assert_eq!(holds(&world), [1, 1]);
    let resumed = Rc::new(WorldStore::new(world));
    let mut restored = archive.restore_turn(&resumed, None).unwrap();
    assert_eq!(resumed.inspect(holds), [3, 3]);
    assert_eq!(resumed.inspect(|w| w.units().get(keys[0]).unwrap().complex.num_area_effects), 1);
    assert_eq!(save(&resumed, &restored, MatchUnits::Roster).unwrap(), bytes);

    let finish = |store: &Rc<WorldStore>, server: &mut Server| {
        let step = server.step(store, None, Turn::default());
        assert!(step.tick.unwrap().is_some());
        let impacts: Vec<_> = step
            .outputs
            .into_iter()
            .filter_map(|event| match event {
                Output::Effect { request: EffectRequest { place: EffectPlace::Placed { at }, .. }, .. } => Some(at),
                _ => None,
            })
            .collect();
        let roll = store.inspect(|w| {
            assert_eq!(w.units().get_by_saved(ids[0]).unwrap().complex.num_area_effects, 0);
            w.units().get_by_saved(ids[1]).unwrap().complex.roll
        });
        (impacts, roll.to_bits(), store.inspect(|world| world.gameplay_seed()))
    };
    let expected = finish(&live, &mut server);
    assert_eq!(expected.0, [Ge3DPoint::new(1., 23., 2.), Ge3DPoint::new(1., 7.25, 2.)]);
    assert_ne!(expected.1, 0);
    assert_eq!(finish(&resumed, &mut restored), expected);
    assert_eq!(resumed.inspect(holds), [1, 1]);

    // Recoil is simulation state. The next checkpoint must retain it
    // after both projectiles and all their endpoint holds have retired.
    let after = save(&live, &server, MatchUnits::All).unwrap();
    assert_eq!(save(&resumed, &restored, MatchUnits::All).unwrap(), after);
    let second = MatchArchive::decode(&after).unwrap();
    let (mut rebuilt, stale) = content(false, &second.roster);
    for (key, _) in stale {
        rebuilt.units_mut().remove(key).unwrap();
    }
    second.units.unwrap().install(&mut rebuilt).unwrap();
    assert_eq!(rebuilt.units().get_by_saved(ids[1]).unwrap().complex.roll.to_bits(), expected.1);
    let mut damaged = UnitArchive::capture(&rebuilt).unwrap().encode().unwrap();
    let tail = damaged.last_chunk_mut::<4>().unwrap();
    assert_eq!(*tail, expected.1.to_le_bytes());
    *tail = f32::INFINITY.to_le_bytes();
    assert!(UnitArchive::decode(&damaged).is_err());
    let rebuilt_key = rebuilt.units().id_by_saved(ids[1]).unwrap();
    rebuilt.units_mut().get_mut(rebuilt_key).unwrap().complex.roll = f32::NAN;
    assert!(UnitArchive::capture(&rebuilt).is_err());
}

#[test]
fn canceling_self_targeted_beams_releases_both_holds_without_recoil() {
    let (world, [(id, source), _]) = fixture(true);
    let store = Rc::new(WorldStore::new(world));
    let mut server = Server::default();
    assert!(server.step(&store, None, Turn::default()).tick.unwrap().is_none());
    store.update(|world| {
        let request = EffectRequest {
            graphic_effect: world.shared.graphic_effects.id(2),
            place: EffectPlace::BetweenUnits { from: Some(source), to: Some(source) },
        };
        for _ in 0..3 {
            let handle = world.create_effect(request).handle;
            assert!(!handle.is_none());
            world.destroy_effect(handle);
        }
        assert_eq!(world.units().holders(id), Some(7));
    });
    store.update(|world| {
        world.install_legacy_physics(EeUnitsPhysicsSaved { ticks_to_process: 1, ..world.saved_physics() })
    });
    assert!(server.step(&store, None, Turn::default()).tick.unwrap().is_some());
    store.inspect(|world| {
        assert_eq!(world.units().holders(id), Some(1));
        assert_eq!(world.units().get(id).unwrap().complex.roll, 0.);
    });
}

#[test]
fn canceled_beam_releases_its_source_but_skips_a_recycled_target_address() {
    let (world, [(id, source), (old, target)]) = fixture(false);
    let store = Rc::new(WorldStore::new(world));
    let mut server = Server::default();
    assert!(server.step(&store, None, Turn::default()).tick.unwrap().is_none());
    let replacement = store.update(|world| {
        let handle = world
            .create_effect(EffectRequest {
                graphic_effect: world.shared.graphic_effects.id(2),
                place: EffectPlace::BetweenUnits { from: Some(source), to: Some(target) },
            })
            .handle;
        assert!(!handle.is_none());
        world.destroy_effect(handle);
        assert_eq!([id, old].map(|key| world.units().holders(key)), [Some(2), Some(2)]);

        let payload = world.units_mut().remove(old).unwrap().unit;
        let (key, address) = world.units_mut().insert(payload, false);
        assert_eq!(address, target);
        assert_ne!(key, old);
        world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
        world.units_mut().register_saved_id(SavedUnitId::new(2), key);
        world.units_mut().add_holder(key).unwrap();
        world.install_legacy_physics(EeUnitsPhysicsSaved { ticks_to_process: 1, ..world.saved_physics() });
        key
    });
    assert!(server.step(&store, None, Turn::default()).tick.unwrap().is_some());
    store.inspect(|world| {
        assert_eq!(world.units().holders(id), Some(1));
        assert_eq!(world.units().holders(replacement), Some(2));
    });
}

#[test]
fn native_flights_keep_saved_handles_and_hit_newest_first_after_repair() {
    fn words(bytes: &mut Vec<u8>, values: &[u32]) {
        bytes.extend(values.iter().flat_map(|v| v.to_le_bytes()));
    }
    fn floats(bytes: &mut Vec<u8>, values: &[f32]) {
        bytes.extend(values.iter().flat_map(|v| v.to_le_bytes()));
    }

    let mut bytes = Vec::new();
    words(&mut bytes, &[21, 4]); // handle counter includes gaps
    for (kind, index, unit, handle) in [(0x21, 1, 2, 7), (0x40, 2, 1, 10), (0x40, 2, 1, 12)] {
        words(&mut bytes, &[kind, index, 0, 0, unit, handle]);
        bytes.push(1);
        let mut transform = GeTransformation::IDENTITY;
        transform.m[0][3] = 1.;
        transform.m[1][3] = 7.25;
        transform.m[2][3] = 2.;
        floats(&mut bytes, transform.m.as_flattened());
        floats(&mut bytes, &[1.]); // radius
        if kind == 0x21 {
            floats(&mut bytes, &[0.625, 0.000625, 1., 1., 2., 0., 10., 0.]);
        } else {
            words(&mut bytes, &[2]);
            floats(&mut bytes, &[0.5]);
            bytes.push(1);
            floats(&mut bytes, &[10., 0., 1., 1., 0., 2.]);
            words(&mut bytes, &[0]);
        }
    }
    // A cosmetic glow does not need a model but still occupies its slot.
    words(&mut bytes, &[0xd, 6, 0, 0, 2, 19]);
    bytes.push(1);
    words(&mut bytes, &[0; 6]);
    words(&mut bytes, &[3, 0, 19, 12]); // ignore null, cancel glow and newest beam

    let (mut world, [(a, from), (b, _)]) = fixture(true);
    for end in 0..bytes.len() {
        assert!(world.restore_native_effects(&bytes[..end], SaveVersion::minor(288)).is_err());
    }
    assert_eq!([a, b].map(|key| world.units().holders(key).unwrap()), [1, 1]);
    let mut unsupported = bytes.clone();
    unsupported[8..12].copy_from_slice(&0x41u32.to_le_bytes()); // never saved
    assert_eq!(
        world.restore_native_effects(&unsupported, SaveVersion::minor(288)).err(),
        Some("unsupported native effect kind")
    );
    // The beam and the shot both own the target. A final late overflow
    // must leave all holds and the saved handle counter uncommitted.
    assert!(world.units_mut().set_holders(b, u32::MAX - 1));
    assert_eq!(
        world.restore_native_effects(&bytes, SaveVersion::minor(288)).err(),
        Some("native effect holder overflow")
    );
    assert_eq!([a, b].map(|key| world.units().holders(key).unwrap()), [1, u32::MAX - 1]);
    assert!(world.units_mut().set_holders(b, 1));
    assert!(world.restore_native_effects(&bytes, SaveVersion::minor(288)).unwrap().is_empty());
    assert_eq!([a, b].map(|key| world.units().holders(key).unwrap()), [3, 5]);
    assert!(world.restore_native_effects(&bytes, SaveVersion::minor(288)).is_err());
    let graphic = world.shared.graphic_effects.id(3);
    queue_two_ticks(&mut world);
    let store = Rc::new(WorldStore::new(world));
    let turn = Server::default().step(&store, None, Turn::default());
    assert!(turn.tick.unwrap().is_some());
    let impacts: Vec<_> = turn
        .outputs
        .iter()
        .filter_map(|out| match out {
            Output::Effect {
                request: EffectRequest { graphic_effect, place: EffectPlace::Placed { at } },
                reserved: None,
            } if *graphic_effect == graphic => Some(*at),
            _ => None,
        })
        .collect();
    assert_eq!(impacts, [Ge3DPoint::new(1., 11., 2.), Ge3DPoint::new(1., 7.25, 2.)]);
    store.update(|world| {
        assert_eq!([a, b].map(|key| world.units().holders(key).unwrap()), [1, 1]);
        assert_eq!(world.create_effect(icon(world, 4, from)).handle.0, 22);
    });
}

fn field_world(recycle: bool) -> (World, UnitId, UnitHandle) {
    let (mut world, [(source, unit), _]) = fixture(recycle);
    world.class_mut(ClassId::new(1)).unwrap().fields.tile_size = 2;
    let actor = world.units_mut().get_mut(source).unwrap();
    actor.complex.is_built = true;
    actor.rts.tile_xy = Some([15, 15]);
    let mut map = Box::new(ee_sim::world::Map::new(1.));
    map.terrain.create_flat_mesh(16, 16);
    world.install_map(map);
    (world, source, unit)
}

fn farm_bytes(rows: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    let words = |bytes: &mut Vec<u8>, values: &[u32]| bytes.extend(values.iter().flat_map(|v| v.to_le_bytes()));
    words(&mut bytes, &[1, 1, 0x29, 7, 0, 0, 1, 1]);
    bytes.extend([0; 69]); // keep flag, transform and radius
    words(&mut bytes, &[15., 15., 16., 16., 16., 16., 0.].map(f32::to_bits));
    bytes.extend([0; 2]);
    words(&mut bytes, &[0.875f32.to_bits(), 12]);
    for count in [9, 12 * rows] {
        words(&mut bytes, &[count, 0.25f32.to_bits()]);
        for i in 0..count {
            words(&mut bytes, &[((i % 2) as f32 * 0.25 - 0.125).to_bits()]);
        }
    }
    words(&mut bytes, &[0]);
    bytes
}

#[test]
fn farm_collision_restores_the_saved_ground_and_bent_crops_without_advancing() {
    let (mut world, owner, _) = field_world(false);
    assert!(world.restore_native_effects(&farm_bytes(2), SaveVersion::minor(293)).is_err());
    assert!(world.units().get(owner).unwrap().physical_model.built.is_none());
    assert_eq!(world.units().holders(owner), Some(1));
    world.restore_native_effects(&farm_bytes(3), SaveVersion::minor(293)).unwrap();
    let pose = |world: &World, key| {
        let pm = &world.units().get(key).unwrap().physical_model;
        assert_eq!(pm.scale, 2.);
        assert!(pm.model.is_none());
        let built = pm.built.as_ref().unwrap();
        let mesh = built.mesh.as_ref().unwrap();
        (built.volumes, mesh.ground.clone(), mesh.crops().clone())
    };
    let initial = pose(&world, owner);
    let saved = world.checkpoint_projectiles().unwrap();
    assert_eq!(&saved[..4], b"PRJ3");
    let (mut next, other, _) = field_world(true);
    // Reject malformed definition, invalid heights and trailing data before
    // replacing a model or acquiring the first reference.
    let mut bad = saved.clone();
    let rows = 12 + 13 * 4 + 3 + 6 * 4 + 4;
    bad[rows..rows + 4].copy_from_slice(&4u32.to_le_bytes());
    assert!(next.restore_projectiles(&bad).is_err());
    let mut bad = saved.clone();
    let last = bad.len() - 8;
    bad[last..last + 4].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(next.restore_projectiles(&bad).is_err());
    assert!(next.restore_projectiles(&saved[..saved.len() - 1]).is_err());
    assert!(next.units().get(other).unwrap().physical_model.built.is_none());
    assert_eq!(next.units().holders(other), Some(1));
    next.restore_projectiles(&saved).unwrap();
    assert_eq!(pose(&next, other), initial);
    assert_eq!(next.checkpoint_projectiles().unwrap(), saved);
    let advance = |mut world: World, key| {
        queue_two_ticks(&mut world);
        let store = Rc::new(WorldStore::new(world));
        assert!(Server::default().step(&store, None, Turn::default()).tick.unwrap().is_some());
        store.inspect(|w| pose(w, key))
    };
    let advanced = advance(world, owner);
    assert_eq!(advance(next, other), advanced);
    assert_eq!(advanced.1, initial.1);
    assert_ne!(advanced.2, initial.2);
}

#[test]
fn a_new_field_is_not_installed_until_its_first_tick() {
    let (mut world, owner, source) = field_world(false);
    world.start_offline_projectiles();
    assert!(!world.create_effect(icon(&world, 7, source)).handle.is_none());
    drop(world.take_outputs());
    assert!(world.units().get(owner).unwrap().physical_model.built.is_none());
    let bytes = world.checkpoint_projectiles().unwrap();
    assert_eq!(&bytes[..4], b"PRJ3");
    let (mut next, key, _) = field_world(true);
    next.restore_projectiles(&bytes).unwrap();
    assert!(next.units().get(key).unwrap().physical_model.built.is_none());
    assert_eq!(next.checkpoint_projectiles().unwrap(), bytes);
    queue_two_ticks(&mut next);
    let store = Rc::new(WorldStore::new(next));
    let mut server = Server::default();
    assert!(server.step(&store, None, Turn::default()).tick.unwrap().is_some());
    store.update(|world| {
        let unit = world.units_mut().get_mut(key).unwrap();
        let mesh = unit.physical_model.built.as_ref().unwrap().mesh.as_ref().unwrap();
        assert!(mesh.crops().frames[0].radius > 0.);
        unit.unit.hit_points = 0;
    });
    assert!(server.step(&store, None, Turn::default()).tick.unwrap().is_some());
    store.inspect(|world| {
        let pm = &world.units().get(key).unwrap().physical_model;
        assert!(pm.built.as_ref().unwrap().mesh.is_none());
        assert_eq!(world.units().holders(key), Some(1));
    });
}

#[test]
fn native_farms_consume_and_validate_the_pose_before_publishing() {
    let mut bytes = Vec::new();
    let words = |bytes: &mut Vec<u8>, values: &[u32]| bytes.extend(values.iter().flat_map(|v| v.to_le_bytes()));
    words(&mut bytes, &[2, 2]);
    let mut poses = Vec::new();
    // An orphan must still consume and validate its own complete record.
    for (unit, handle, frame) in [(u32::MAX, 1, 3), (1, 2, 0)] {
        words(&mut bytes, &[0x29, 7, 0, 0, unit, handle]);
        bytes.extend([0; 99]); // keep flag, transform, radius, rectangle, center and flags
        poses.push(bytes.len());
        words(&mut bytes, &[0.625f32.to_bits(), frame]);
    }
    words(&mut bytes, &[0]);
    let (mut world, [(source, _), _]) = fixture(false);
    for &offset in &poses {
        for (field, bad) in [(0, f32::NAN.to_bits()), (0, (-0.1f32).to_bits()), (4, 64), (4, (-2i32) as u32)] {
            let mut broken = bytes.clone();
            broken[offset + field..offset + field + 4].copy_from_slice(&bad.to_le_bytes());
            assert_eq!(
                world.restore_native_effects(&broken, SaveVersion::minor(289)).err(),
                Some("invalid native farm sway")
            );
        }
        assert!(world.restore_native_effects(&bytes[..offset + 7], SaveVersion::minor(289)).is_err());
    }
    assert_eq!(world.units().holders(source), Some(1));
    assert!(world.restore_native_effects(&bytes, SaveVersion::minor(289)).unwrap().is_empty());
    assert_eq!(world.units().holders(source), Some(2));
}

#[test]
fn native_farms_validate_saved_heights_before_publishing_holders() {
    let mut bytes = Vec::new();
    let words = |bytes: &mut Vec<u8>, values: &[u32]| bytes.extend(values.iter().flat_map(|v| v.to_le_bytes()));
    words(&mut bytes, &[3, 3]);
    let mut surfaces = Vec::new();
    // A complete field, a ground-only record and an orphan with no mesh.
    for (handle, unit, counts) in [(1, 1, &[9, 36][..]), (2, u32::MAX, &[9, 0]), (3, u32::MAX, &[0])] {
        words(&mut bytes, &[0x29, 7, 0, 0, unit, handle]);
        bytes.extend([0; 99]);
        words(&mut bytes, &[0.625f32.to_bits(), 3]);
        for &count in counts {
            words(&mut bytes, &[count]);
            if count > 0 {
                surfaces.push((bytes.len(), count as usize));
                words(&mut bytes, &[0.25f32.to_bits()]);
                words(&mut bytes, &vec![(-0.125f32).to_bits(); count as usize]);
            }
        }
    }
    words(&mut bytes, &[0]);
    let (mut world, [(source, _), _]) = fixture(false);
    for (start, count) in surfaces {
        let last = start + 4 * count;
        for (offset, value, error) in [
            (start - 4, u32::MAX, "invalid native farm vertex count"),
            (start, f32::NAN.to_bits(), "invalid native farm height"),
            (last, f32::INFINITY.to_bits(), "invalid native farm height"),
        ] {
            let mut broken = bytes.clone();
            broken[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
            assert_eq!(world.restore_native_effects(&broken, SaveVersion::minor(293)).err(), Some(error));
        }
        assert!(world.restore_native_effects(&bytes[..last + 3], SaveVersion::minor(293)).is_err());
    }
    assert_eq!(world.units().holders(source), Some(1));
    assert!(world.restore_native_effects(&bytes, SaveVersion::minor(293)).unwrap().is_empty());
    assert_eq!(world.units().holders(source), Some(2));
}

#[test]
fn saved_attachments_follow_swaps_and_release_on_death_expiry_or_cancellation() {
    use ee_sim::{
        app::active::flush_world,
        world::{effects::EffectHandle, outputs::UnitSwap},
    };
    fn words(bytes: &mut Vec<u8>, values: &[u32]) {
        bytes.extend(values.iter().flat_map(|v| v.to_le_bytes()));
    }

    let mut bytes = Vec::new();
    words(&mut bytes, &[12, 6]);
    for (kind, index, unit, handle, keeps_unit) in [
        (0xd, 6, 1, 1, true),
        (0x29, 7, 1, 3, false),
        (0xd, 6, 1, 5, false),
        (0xd, 6, 41, 8, true), // stale unit, discarded at repair
        (0x2e, 8, 1, 11, false),
        (0x3a, 9, 2, 12, false),
    ] {
        words(&mut bytes, &[kind, index, 0, 0, unit, handle]);
        bytes.push(u8::from(keeps_unit));
        match kind {
            0x3a => {
                bytes.extend([0; 80]); // transform, radius and velocity
                words(&mut bytes, &[1000f32.to_bits(), 0, 0]); // one second left
            }
            0x29 => bytes.extend([0; 98]),     // transform, radius, farm fields
            0xd => words(&mut bytes, &[0; 6]), // empty sprite list and age
            _ => {
                words(&mut bytes, &[0; 8]); // empty sprite list and velocity
                words(&mut bytes, &[2000f32.to_bits(), 0, 0, 0]); // overdue particle
            }
        }
    }
    words(&mut bytes, &[0]);
    let (mut world, [(source, _), _]) = fixture(false);
    assert!(world.restore_native_effects(&bytes, SaveVersion::minor(288)).unwrap().is_empty());
    assert_eq!(world.units().holders(source), Some(5));
    let checkpoint = world.checkpoint_projectiles().unwrap();
    let (mut resumed, [(old, _), (new, _)]) = fixture(true);
    resumed.restore_projectiles(&checkpoint).unwrap();
    assert_eq!(resumed.checkpoint_projectiles().unwrap(), checkpoint);
    assert!(resumed.queue_unit_swap(UnitSwap { old, new }));
    let store = Rc::new(WorldStore::new(resumed));
    store.update(|sim_world| flush_world(store.as_ref(), sim_world));
    let holders = || store.inspect(|w| [old, new].map(|key| w.units().holders(key).unwrap()));
    // The farm and the pinned glow stayed with the original.
    assert_eq!(holders(), [3, 4]);
    store.update(|w| {
        queue_two_ticks(w);
        w.units_mut().get_mut(old).unwrap().unit.hit_points = 0;
    });
    let mut server = Server::default();
    assert!(server.step(&store, None, Turn::default()).tick.unwrap().is_some());
    // Emitter survives at exactly its duration and expires on the next step.
    assert_eq!(holders(), [1, 3]);
    store.update(|w| w.destroy_effect(EffectHandle(5)));
    assert!(server.step(&store, None, Turn::default()).tick.unwrap().is_some());
    assert_eq!(holders(), [1, 1]);
}

#[test]
fn healing_a_saved_damage_controller_drains_both_emitters_on_the_following_tick() {
    fn words(bytes: &mut Vec<u8>, values: &[u32]) {
        bytes.extend(values.iter().flat_map(|v| v.to_le_bytes()));
    }
    let mut bytes = Vec::new();
    words(&mut bytes, &[3, 3, 0x3e, 10, 0, 0, 1, 1]);
    bytes.push(0);
    words(&mut bytes, &[0; 5]);
    bytes.push(1); // paired children
    words(&mut bytes, &[1, 2, 3]);
    bytes.push(0); // controller not yet finished
    for handle in [2, 3] {
        words(&mut bytes, &[0x3a, 11, 0, 0, 1, handle]);
        bytes.push(0);
        bytes.extend([0; 92]); // transform, radius, emitter fields
    }
    words(&mut bytes, &[0]);

    let (mut world, _) = fixture(false);
    assert!(world.restore_native_effects(&bytes, SaveVersion::minor(288)).unwrap().is_empty());
    let checkpoint = world.checkpoint_projectiles().unwrap();
    let (mut restored, [(id, _), _]) = fixture(true);
    restored.restore_projectiles(&checkpoint).unwrap();
    assert_eq!(restored.checkpoint_projectiles().unwrap(), checkpoint);
    let stats = restored.units().get(id).unwrap().unit.stats;
    restored.upgrade_mut(stats).unwrap().fields.max_hit_points = 100;
    restored.units_mut().get_mut(id).unwrap().unit.hit_points = 100;
    queue_two_ticks(&mut restored);
    let mut server = Server::default();
    let store = Rc::new(WorldStore::new(restored));
    let holders = || store.inspect(|w| w.units().holders(id).unwrap());
    assert_eq!(holders(), 4);
    assert!(server.step(&store, None, Turn::default()).tick.unwrap().is_some());
    assert_eq!(holders(), 4);
    assert!(server.step(&store, None, Turn::default()).tick.unwrap().is_some());
    assert_eq!(holders(), 1);
}

#[test]
fn unit_effects_keep_their_generations_before_and_after_server_startup() {
    for started in [false, true] {
        let (mut world, [(source, unit), _]) = fixture(false);
        if started {
            world.start_offline_projectiles();
        }
        let handles = [6, 7, 8, 9, 10].map(|index| world.create_effect(icon(&world, index, unit)).handle);
        assert!(handles.iter().all(|handle| !handle.is_none()));
        world.start_offline_projectiles();
        drop(world.take_outputs());
        assert_eq!(world.units().holders(source), Some(6));
        let checkpoint = world.checkpoint_projectiles().unwrap();

        let (mut resumed, [(id, _), _]) = fixture(true);
        resumed.restore_projectiles(&checkpoint).unwrap();
        assert_eq!(resumed.checkpoint_projectiles().unwrap(), checkpoint);
        assert_eq!(resumed.units().holders(id), Some(6));
        for handle in handles {
            resumed.destroy_effect(handle);
        }
        queue_two_ticks(&mut resumed);
        let store = Rc::new(WorldStore::new(resumed));
        assert!(Server::default().step(&store, None, Turn::default()).tick.unwrap().is_some());
        store.inspect(|w| assert_eq!(w.units().holders(id), Some(1)));
    }
}

#[test]
fn native_beam_past_threshold_keeps_its_pending_impact_across_portable_restore() {
    fn words(bytes: &mut Vec<u8>, values: &[u32]) {
        bytes.extend(values.iter().flat_map(|v| v.to_le_bytes()));
    }

    let mut native = Vec::new();
    words(&mut native, &[7, 1, 0x40, 2, 0, 0, 1, 7]);
    native.push(1);
    native.extend(GeTransformation::IDENTITY.m.as_flattened().iter().flat_map(|v| v.to_le_bytes()));
    words(&mut native, &[1f32.to_bits(), u32::MAX, 0.875f32.to_bits()]);
    native.push(1);
    // Timed point beam, past the 0.75 threshold. Native records have no
    // impact-created flag, so the next tick will issue an impact even on expiry.
    native.extend([10f32, 0., 1., 4., 5., 6.].into_iter().flat_map(f32::to_le_bytes));
    words(&mut native, &[0, 0]);
    let (mut source, [(a, _), _]) = fixture(false);
    source.restore_native_effects(&native, SaveVersion::minor(288)).unwrap();
    let bytes = source.checkpoint_projectiles().unwrap();
    let (mut target, [(b, _), _]) = fixture(true);
    assert_ne!(a, b);
    // One tag followed by the impact point and empty cancellation queue.
    let tag = bytes.len() - 17;
    assert_eq!(bytes[tag], 2);
    for invalid in [0, 3] {
        let mut bad = bytes.clone();
        bad[tag] = invalid;
        assert!(target.restore_projectiles(&bad).is_err());
        assert_eq!(target.units().holders(b), Some(1));
    }
    target.restore_projectiles(&bytes).unwrap();
    assert_eq!(target.checkpoint_projectiles().unwrap(), bytes);
    for (mut world, source) in [(source, a), (target, b)] {
        assert_eq!(world.units().holders(source), Some(2));
        queue_two_ticks(&mut world);
        let store = Rc::new(WorldStore::new(world));
        let mut server = Server::default();
        let mut impacts = Vec::new();
        for _ in 0..2 {
            let turn = server.step(&store, None, Turn::default());
            assert!(turn.tick.unwrap().is_some());
            impacts.extend(turn.outputs.into_iter().filter_map(|output| match output {
                Output::Effect { request: EffectRequest { place: EffectPlace::Placed { at }, .. }, reserved: None } => {
                    Some(at)
                }
                _ => None,
            }));
            assert_eq!(store.inspect(|w| w.units().holders(source)), Some(1));
        }
        assert_eq!(impacts, [Ge3DPoint::new(4., 5., 6.)]);
    }
}
