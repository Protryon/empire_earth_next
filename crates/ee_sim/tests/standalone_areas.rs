//! The active area archive contains saved unit IDs and indices only. A
//! receiving world regenerates templates and owners before its first tick.
use ee_base::fs::{field_io::FileFieldIo, spec::MemoryFile, FileHandle, MemoryBuffer};
use ee_sim::ids::{CalamityClassHandle, UnitHandle};
use ee_sim::units::physics_save::EeUnitsPhysicsSaved;
use ee_sim::{
    ids::{AreaEffectHandle, PlayerId, UnitId},
    tech::{
        area_effect::{EeAreaEffectData, EE_AREA_EFFECT_HEALING, EE_AREA_EFFECT_MORALE_FROM_BUILDINGS},
        area_effect_save::{EeAreaEffectRunning, EeAreaEffectSavedRef},
        area_records::AreaVariant,
    },
    units::kinds::EE_OBJECT_COMPLEX_UNIT,
    world::{
        game_hooks::{LoadQueue, WorldStore},
        graphic_effects::EffectRow,
        Player, Unit,
    },
    World,
};

#[test]
fn native_area_templates_preserve_disabled_slots_and_reject_truncated_rows() {
    let mut world = World::new();
    let mut row = [0; std::mem::size_of::<EeAreaEffectData>()];
    let mut bytes = 2u32.to_le_bytes().to_vec();
    bytes.extend(row);
    let id = std::mem::offset_of!(EeAreaEffectData, mID);
    row[id..id + 4].copy_from_slice(&7i32.to_le_bytes());
    bytes.extend(row);
    assert!(world.install_native_area_templates(&bytes[..bytes.len() - 1]).is_err());
    world.install_native_area_templates(&bytes).unwrap();
    assert!(world.area_template(0).is_none());
    assert_eq!(world.area_template(1).unwrap().fields.mID, 7);
    assert!(world.install_native_area_templates(&bytes).is_err());
}

#[test]
fn gate_proximity_uses_installed_unit_regions_and_ground_distance() {
    use ee_sim::units::uu_ffi::units_near_in;
    let mut w = World::new();
    let mut map = Box::new(ee_sim::world::Map::new(1.));
    map.rts.mSize = 8;
    map.init_unit_regions(1, 8);
    let mut add = |x: f32, y: f32| {
        let mut u = Box::new(Unit::new(true));
        u.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
        u.rts.mTileX = x as i32;
        u.rts.mTileY = y as i32;
        u.physical_model.location.m[0][3] = x;
        u.physical_model.location.m[1][3] = y;
        let (_, handle) = w.units_mut().insert(u, false);
        map.unit_regions_mut().unwrap().add(0, 0, ee_sim::ids::UnitHandle::from_u64(handle));
        handle
    };
    let boundary = add(5.5, 3.);
    let inside = add(3., 4.);
    add(5., 5.);
    w.install_map(map);
    let center = [3., 3., 10.];
    assert!(units_near_in(&w, center, 2.5).is_empty());
    w.set_standalone_rate(2, 1.);
    assert_eq!(units_near_in(&w, center, 2.5), [inside, boundary]);
}

fn load_areas(file: &mut impl ee_sim::tech::calamity_record::CalamityIo, target: &WorldStore) -> i32 {
    match EeAreaEffectRunning::load_from(file) {
        Ok(state) => {
            target.update(|world| world.fixups.restore_areas(state));
            0
        }
        Err(code) => code,
    }
}

fn replace_healing_template(
    world: &mut World,
    heal: AreaEffectHandle,
    modify: impl FnOnce(&mut ee_sim::tech::area_effect::EeAreaEffectTemplateFields),
) {
    let areas = &world.shared.areas;
    let t = world.area_template(1).unwrap();
    let mut fields = t.fields;
    modify(&mut fields);
    let replacement = areas.template_from_parts(fields, t.links);
    world.area_templates[1] = Some(replacement.clone());
    world.area_effects.effects.update(heal, |e| e.template = Some(replacement.into()));
}

const ID: u32 = 0x0200_0007;

fn session(graphic: Option<EffectRow>) -> (WorldStore, UnitId, [AreaEffectHandle; 2]) {
    session_after(0, graphic)
}

/// Two worlds number their records alike, so a destination leaves out the first serials: a handle of the source is then
/// foreign to it.
fn session_after(serial: u32, graphic: Option<EffectRow>) -> (WorldStore, UnitId, [AreaEffectHandle; 2]) {
    let mut world = World::new();
    world.skip_handles(serial);
    let mut data = ee_data::tables::SimulationData::default();
    data.variants.push(Default::default());
    world.install_data(data.into());
    let player = PlayerId::new(2).unwrap();
    let mut u = Box::new(Unit::new(true));
    u.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
    u.rts.mUnitID = ID;
    u.rts.mPlayer = Some(player);
    let (key, handle) = world.units_mut().insert(u, false);
    world.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
    let mut p = Box::new(Player::new());
    p.rts.mPlayerID = 2;
    p.lists = Some(Box::default());
    p.rts.mUnitCount = 1;
    p.objects.mFirstUnit = ee_sim::ids::UnitHandle::from_u64(handle);
    p.objects.mLastUnit = p.objects.mFirstUnit;
    p.buckets[7].first = ee_sim::ids::UnitHandle::from_u64(handle);
    p.buckets[7].count = 1;
    world.set_player(player, p);
    world.initialize_player_groups(player);
    let store = WorldStore::new(world);
    if let Some(row) = graphic {
        store.shared().graphic_effects.replace(vec![None, Some(row)]);
    }
    let areas = &store.shared().areas;
    let handle = UnitHandle::from_u64(handle).unwrap();
    let effects = [EE_AREA_EFFECT_MORALE_FROM_BUILDINGS, EE_AREA_EFFECT_HEALING].map(|kind| {
        let graphic = i32::from(kind == EE_AREA_EFFECT_HEALING);
        let template = areas.make_template(
            &EeAreaEffectData { mID: 1, mKind: kind, mGraphicEffect: graphic, ..Default::default() },
            None,
        );
        let variant = store.update(|world| {
            let index = world.area_templates.len() as u32;
            world.area_templates.push(template);
            AreaVariant::capture(world, index)
        });
        store.update(|sim_world| areas.install_generated(&store, handle, variant, sim_world).unwrap())
    });
    // A repeated generated effect must resolve to its last index.
    store.update(|world| {
        world.area_effects.effects.retain(effects[1]);
        world.units_mut().get_mut(key).unwrap().complex.mAreaEffects.items.push(effects[1]);
    });
    (store, key, effects)
}

#[test]
fn resetting_the_arena_discards_area_holders_but_keeps_templates_for_restore() {
    use ee_sim::tech::area_records::AreaCheckpoint;
    use std::sync::Arc;

    let (store, key, [morale, heal]) = session(None);
    let (checkpoint, template) = store.update(|world| {
        for effect in [morale, heal, heal] {
            world.area_effects.effects.retain(effect);
        }
        world.active_area_effects.items.extend([heal, morale]);
        world.units_mut().get_mut(key).unwrap().complex.mAffectingAreaEffects.items.push(heal);
        (AreaCheckpoint::capture(world).unwrap(), Arc::downgrade(world.area_template(1).unwrap()))
    });
    assert_eq!(template.strong_count(), 2);
    store.update(World::clear);
    let (key, handle) = store.update(|world| {
        assert!(world.active_area_effects.is_empty());
        assert_eq!(template.strong_count(), 1);
        assert!(Arc::ptr_eq(world.area_template(1).unwrap(), &template.upgrade().unwrap()));
        let mut unit = Box::new(Unit::new(true));
        unit.rts.mUnitID = ID;
        let (key, handle) = world.units_mut().insert(unit, false);
        world.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
        assert_eq!(world.units().holders(key), Some(1));
        (key, handle)
    });
    store.update(|sim_world| checkpoint.restore(sim_world).unwrap().deliver(&store, sim_world));
    store.inspect(|world| {
        assert_eq!(world.units().holders(key), Some(3));
        assert_eq!(AreaCheckpoint::capture(world).unwrap(), checkpoint);
        for &effect in world.active_area_effects.items() {
            assert_eq!(world.area_effects.fields(effect).mUnit.unwrap().raw_u64(), handle);
        }
    });
}

fn encode(store: &WorldStore) -> MemoryFile {
    let state = store.inspect(|world| world.shared.areas.running(world));
    let mut file = MemoryFile::new(MemoryBuffer::new(64, true, 1));
    FileHandle::lend_memory(&mut file, |handle| state.save_to(&mut FileFieldIo(handle)));
    file
}

#[test]
fn saved_active_and_affecting_links_rebind_in_order_and_release_the_new_owner_once() {
    let (source, key, [morale, heal]) = session(None);
    source.update(|world| {
        world.area_effects.effects.update(morale, |effect| {
            effect.fields.mDirty = true;
            effect.fields.mCount = 4;
            effect.fields.mLocation.x = 1.5;
            effect.fields.mLocation.y = -2.;
        });
        for effect in [morale, heal, morale, heal, morale] {
            world.area_effects.effects.retain(effect);
        }
        world.active_area_effects.items.extend([morale, heal, morale]);
        world.units_mut().get_mut(key).unwrap().complex.mAffectingAreaEffects.items.extend([heal, morale]);
        let saved = world.shared.areas.running(world);
        assert_eq!(saved.units.len(), 1);
        assert_eq!(saved.units[0].affecting[0], EeAreaEffectSavedRef { mOwner: ID, mIndex: 2 });
    });
    let mut file = encode(&source);
    let (target, key, [new_morale, new_heal]) = session_after(9, None);
    assert_ne!(morale, new_morale);
    drop(source);

    let shared = target.shared();
    let areas = &shared.areas;
    let bytes = file.state().contents();
    let short = MemoryBuffer::over((&bytes[..bytes.len() - 1]).into(), 64, true);
    assert_ne!(load_areas(&mut FileFieldIo(short), &target), 0);
    assert!(target.inspect(|world| world.fixups.is_empty()));

    for _ in 0..2 {
        file.state_mut().rewind();
        let status = FileHandle::lend_memory(&mut file, |handle| load_areas(&mut FileFieldIo(handle), &target));
        assert_eq!(status, 0);
        assert!(target.update(|sim_world| LoadQueue::records_for(&target, sim_world).next().is_none()));
        assert_eq!(encode(&target).state().contents(), file.state().contents());
        target.inspect(|world| {
            let record = world.area_effects.fields(new_morale);
            assert_eq!((record.mDirty, record.mCount, record.mLocation.x, record.mLocation.y), (true, 4, 1.5, -2.));
            assert_eq!(world.active_area_effects.items, [new_morale, new_heal, new_morale]);
            for effect in [new_morale, new_heal] {
                assert_eq!(world.area_effects.effects.read(effect, |e| e.count.mReferenceCount), 4);
            }
        });
    }

    // Remove the generated references first. The last affecting and active
    // releases must then dereference the owner outside the queue's world edit.
    let owned = target.update(|world| {
        assert_eq!(world.units().holders(key), Some(3));
        std::mem::take(&mut world.units_mut().get_mut(key).unwrap().complex.mAreaEffects.items)
    });
    for effect in owned {
        target.update(|sim_world| areas.release(&target, effect, sim_world));
    }
    let mut empty = EeAreaEffectRunning::default();
    empty.add_unit(ID);
    target.update(|world| world.fixups.restore_areas(empty));
    assert!(target.update(|sim_world| LoadQueue::records_for(&target, sim_world).next().is_none()));
    target.inspect(|world| {
        assert_eq!(world.units().holders(key), Some(1));
        assert_eq!(areas.running(world), EeAreaEffectRunning::default());
    });
}

struct Match {
    store: std::rc::Rc<WorldStore>,
    generator: UnitId,
    target: UnitId,
    round: ee_sim::scenario::round::OfflineRound,
}

impl Match {
    fn new(radius: f32, graphic: Option<EffectRow>) -> Self {
        use ee_sim::{
            app::unit_sets,
            units::{game_over::OfflineVictory, player_kind::EeUnitsPlayerKindTag},
            world::{Map, UnitClassUpgrade},
        };
        let (store, generator, [_, heal]) = session(graphic);
        let (target, manager) = store.update(|world| {
            let mut sets = vec![unit_sets::DbUnitSet::default(); 6];
            sets[4].mID = 4;
            sets[5].mID = 5;
            unit_sets::ReplaceSets(&sets).apply_in(world);
            replace_healing_template(world, heal, |t| {
                t.mUnitSet = 4;
                t.mShape = 1;
                t.mMode = 2;
                t.mRadius = radius;
                t.mLevel = 3;
            });
            let mut stats = UnitClassUpgrade::new(None);
            stats.fields.mMaxHitPoints = 100;
            stats.fields.mAreaEffectScale = 1.;
            let stats = Some(world.register_upgrade(stats));
            let slot = PlayerId::new(2).unwrap();
            let (target, handle) = world.units_mut().insert(Box::new(Unit::new(true)), false);
            let unit = world.units_mut().get_mut(target).unwrap();
            unit.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
            unit.rts.mUnitID = ID + 1;
            unit.rts.mPlayer = Some(slot);
            unit.rts.mPrevious = Some(generator);
            unit.unit.mComplexUnit = Some(target);
            unit.unit.mStats = stats;
            unit.unit.mHitPoints = 10;
            unit.complex.mIsBuilt = true;
            let unit = world.units_mut().get_mut(generator).unwrap();
            unit.rts.mNext = Some(target);
            unit.unit.mStats = stats;
            unit.unit.mHitPoints = 100;
            unit.complex.mIsBuilt = true;
            unit.physical_model.location.m[0][3] = 0.5;
            let player = world.player_mut(slot).unwrap();
            player.rts.mUnitCount = 2;
            player.kind.mKind = EeUnitsPlayerKindTag::Human;
            player.objects.mLastUnit = ee_sim::ids::UnitHandle::from_u64(handle);
            player.buckets[8].first = ee_sim::ids::UnitHandle::from_u64(handle);
            player.buckets[8].count = 1;
            let mut map = Box::new(Map::new(1.));
            map.rts.mSize = 1;
            map.init_unit_regions(1, 1);
            map.unit_regions_mut().unwrap().add(0, 0, ee_sim::ids::UnitHandle::from_u64(handle));
            world.install_map(map);
            let manager = ee_sim::scenario::stream::new_offline_manager(world.scenario_mut());
            world.set_standalone_rate(2, 1.);
            (target, manager)
        });
        let victory =
            OfflineVictory { manager, enabled: false, cinematic: true, scenario: true, local: None, wonders: 0 };
        let round = ee_sim::scenario::round::OfflineRound { victory, difficulty: 1, time_of_day: 0., speed: 1. };
        Self { store: store.into(), generator, target, round }
    }

    fn interval(&mut self, expected_hp: i32) -> EeAreaEffectRunning {
        use ee_sim::units::tick_driver::offline::{advance, Inputs};
        self.store.update(|world| {
            world.install_legacy_physics(EeUnitsPhysicsSaved { mTicksToProcess: 4, ..world.saved_physics() })
        });
        for tick in 1..=4 {
            let input = Inputs { round: Some(&mut self.round), scenario_game: true, ..Default::default() };
            assert_eq!(advance(&self.store, input).unwrap().unwrap().area_due, tick == 4);
        }
        self.store.inspect(|world| {
            assert_eq!(world.units().get(self.target).unwrap().unit.mHitPoints, expected_hp);
            world.shared.areas.running(world)
        })
    }

    fn retire(&self) {
        let owned = self.store.update(|world| {
            std::mem::take(&mut world.units_mut().get_mut(self.generator).unwrap().complex.mAreaEffects.items)
        });
        for effect in owned {
            self.store.update(|sim_world| self.store.shared().areas.release(self.store.as_ref(), effect, sim_world));
        }
    }
}

#[test]
fn restored_global_and_local_healing_follow_the_same_placement_and_retirement_ticks() {
    for radius in [0., 2.] {
        let mut live = Match::new(radius, None);
        // The selection runs during a cinematic. The healing pass waits.
        let initial = live.interval(10);
        assert_eq!(initial.units[0].own[0].mX, 0.5);
        assert_eq!(initial.units[1].affecting.len(), 1);
        assert_eq!(initial.active.len(), 3);
        let mut file = encode(&live.store);
        let mut replay = Match::new(radius, None);
        let saved = live.store.inspect(|world| world.saved_physics());
        replay.store.update(|world| world.install_legacy_physics(saved));
        let seed = live.store.inspect(|world| world.gameplay_seed());
        replay.store.update(|world| world.restore_gameplay_seed(seed));
        file.state_mut().rewind();
        assert_eq!(
            FileHandle::lend_memory(&mut file, |file| load_areas(&mut FileFieldIo(file), replay.store.as_ref())),
            0
        );
        assert!(replay
            .store
            .update(|sim_world| LoadQueue::records_for(replay.store.as_ref(), sim_world).next().is_none()));
        assert_eq!(replay.store.inspect(|world| world.shared.areas.running(world)), initial);

        for game in [&mut live, &mut replay] {
            game.round.victory.cinematic = false;
            game.store.update(|world| {
                world.units_mut().get_mut(game.generator).unwrap().physical_model.location.m[0][3] = 0.75
            });
        }
        let moved = live.interval(16);
        assert_eq!(moved.units[0].own[1].mX, 0.75);
        assert_eq!(replay.interval(16), moved);
        for game in [&mut live, &mut replay] {
            game.retire();
            assert_eq!(game.store.inspect(|w| w.units().holders(game.generator)), Some(3));
            assert_eq!(game.interval(16), EeAreaEffectRunning::default());
            assert_eq!(game.store.inspect(|w| w.units().holders(game.generator)), Some(1));
        }
        assert_eq!(
            replay.store.inspect(|world| world.gameplay_seed()),
            live.store.inspect(|world| world.gameplay_seed())
        );
    }
}

#[test]
fn local_healing_with_installed_terrain_does_not_wait_for_graphics() {
    use ee_sim::{
        astar::{cm::EeAStarCmRecord, pm},
        world::{
            effects::{EffectPlace, EffectRequest},
            outputs::Output,
        },
    };
    let mut missing = Match::new(2., None);
    let mut queued = Match::new(2., Some(EffectRow { fields: Default::default(), object: 0, linked: [0; 3] }));
    for game in [&mut missing, &mut queued] {
        game.store.update(|world| world.restore_gameplay_seed(17));
        game.round.victory.cinematic = false;
        game.store.update(|world| {
            // Unlike set four, this set requires a surface region query.
            let heal = world.units().get(game.generator).unwrap().complex.mAreaEffects.items[1];
            replace_healing_template(world, heal, |t| t.mUnitSet = 5);
            let map = world.map_mut().unwrap();
            map.reserve_tiles(1);
            map.reset_grid(1);
            let (index, _) = map.take_next_tile(0.).unwrap();
            map.set_grid_slot(0, 0, Some(index));
            let mut terrain = EeAStarCmRecord::new();
            terrain.width = 1;
            terrain.height = 1;
            terrain.sub_sector_ids = Some(vec![0].into());
            pm::install_standalone(world, terrain);
        });
    }

    for hp in [16, 22] {
        assert_eq!(queued.interval(hp), missing.interval(hp));
    }
    for game in [&missing, &queued] {
        game.retire();
    }
    assert_eq!(queued.interval(22), missing.interval(22));
    assert_eq!(
        queued.store.inspect(|world| world.gameplay_seed()),
        missing.store.inspect(|world| world.gameplay_seed())
    );

    // Graphics are requested per generated link before strongest-effect selection.
    // The renderer can remain disconnected through both intervals and retirement.
    let target = queued.store.inspect(|w| w.units().get(queued.target).unwrap().as_handle());
    let request = EffectRequest {
        graphic_effect: queued.store.shared().graphic_effects.get(1) as u64,
        place: EffectPlace::Unit {
            unit: ee_sim::ids::UnitHandle::from_u64(target),
            keeps_unit: false,
            tag_point: 0,
            goal_index: 0,
        },
    };
    assert_ne!(request.graphic_effect, 0);
    let effects = |game: &Match| {
        game.store
            .update(World::take_outputs)
            .unwrap_or_default()
            .into_iter()
            .filter(|o| matches!(o, Output::Effect { .. }))
            .collect::<Vec<_>>()
    };
    assert!(effects(&missing).is_empty());
    assert_eq!(effects(&queued), (0..4).map(|_| Output::Effect { request, reserved: None }).collect::<Vec<_>>());
}

#[test]
fn checkpoint_preserves_the_area_clock_and_retiring_aliases_without_replaying_healing() {
    use ee_sim::tech::area_records::{AreaCheckpoint, AreaCheckpointError};
    use ee_sim::units::tick_driver::offline::{advance, Inputs};
    let step = |game: &mut Match| {
        game.store.update(|world| {
            world.install_legacy_physics(EeUnitsPhysicsSaved { mTicksToProcess: 1, ..world.saved_physics() })
        });
        let inputs = Inputs { round: Some(&mut game.round), scenario_game: true, ..Default::default() };
        advance(&game.store, inputs).unwrap().unwrap().area_due
    };
    let capture = |game: &Match| game.store.inspect(AreaCheckpoint::capture).unwrap();
    let empty = |hp| {
        let mut game = Match::new(2., None);
        game.retire();
        game.round.victory.cinematic = false;
        game.store.update(|w| w.units_mut().get_mut(game.target).unwrap().unit.mHitPoints = hp);
        game
    };
    let mut live = Match::new(2., None);
    live.round.victory.cinematic = false;
    live.interval(16);
    assert!(!step(&mut live));
    let bytes = capture(&live).encode().unwrap();
    for end in 0..bytes.len() {
        assert!(AreaCheckpoint::decode(&bytes[..end]).is_err());
    }
    let checkpoint = AreaCheckpoint::decode(&bytes).unwrap();
    assert_eq!(
        live.store.update(|world| checkpoint.restore(world)).unwrap_err(),
        AreaCheckpointError::DestinationOccupied
    );
    let mut replay = empty(16);
    replay.store.update(|sim_world| checkpoint.restore(sim_world).unwrap().deliver(&replay.store, sim_world));
    assert_eq!(capture(&replay).encode().unwrap(), bytes);
    for game in [&mut live, &mut replay] {
        game.store.inspect(|world| {
            let generated = world.units().get(game.generator).unwrap().complex.mAreaEffects.items();
            assert_eq!(generated[1], generated[2]);
            assert_eq!(world.units().holders(game.generator), Some(3));
        });
        assert!(!step(game));
        assert!(!step(game));
        assert!(step(game));
        assert_eq!(game.store.inspect(|w| w.units().get(game.target).unwrap().unit.mHitPoints), 22);
        game.retire();
    }
    // Both references on the generator are gone. The active and affecting
    // lists must keep the exact same records alive until the next area tick.
    let retired = capture(&live);
    assert_eq!(capture(&replay), retired);
    let mut late = empty(22);
    let restored = AreaCheckpoint::decode(&retired.encode().unwrap()).unwrap();
    late.store.update(|sim_world| restored.restore(sim_world).unwrap().deliver(&late.store, sim_world));
    assert_eq!(capture(&late), retired);
    for game in [&mut live, &mut replay, &mut late] {
        assert_eq!(game.store.inspect(|w| w.units().holders(game.generator)), Some(3));
        assert_eq!(game.interval(22), EeAreaEffectRunning::default());
        assert_eq!(game.store.inspect(|w| w.units().holders(game.generator)), Some(1));
    }
}

#[test]
fn area_restore_checks_all_templates_before_taking_holders() {
    use ee_sim::tech::area_records::{AreaCheckpoint, AreaCheckpointError};
    let source = Match::new(2., None);
    let checkpoint = source.store.inspect(AreaCheckpoint::capture).unwrap();
    let target = Match::new(2., None);
    target.retire();
    let second = target.store.update(|world| {
        world.install_legacy_physics(EeUnitsPhysicsSaved { mAreaEffectsClock: 875., ..world.saved_physics() });
        let t = world.area_template(1).unwrap();
        let mut fields = t.fields;
        fields.mID += 1;
        let bad = world.shared.areas.template_from_parts(fields, t.links);
        world.area_templates[1].replace(bad).unwrap()
    });
    assert_eq!(
        target.store.update(|world| checkpoint.restore(world)).unwrap_err(),
        AreaCheckpointError::InvalidTemplate
    );
    assert_eq!(target.store.inspect(|world| world.saved_physics()).mAreaEffectsClock, 875.);
    assert_eq!(target.store.inspect(|w| w.units().holders(target.generator)), Some(1));
    target.store.update(|w| w.area_templates[1] = Some(second));
    target.store.update(|sim_world| checkpoint.restore(sim_world).unwrap().deliver(&target.store, sim_world));
    assert_eq!(target.store.inspect(AreaCheckpoint::capture).unwrap(), checkpoint);
}

#[test]
fn restored_effect_graph_is_complete_before_template_loads() {
    use ee_sim::tech::area_records::AreaCheckpoint;
    let source = Match::new(2., None);
    let checkpoint = source.store.inspect(AreaCheckpoint::capture).unwrap();
    let target = Match::new(2., Some(EffectRow { fields: Default::default(), object: 0, linked: [0; 3] }));
    target.retire();
    let loads = target.store.update(|world| {
        let loads = checkpoint.restore(world).unwrap();
        let generated = world.units().get(target.generator).unwrap().complex.mAreaEffects.items();
        assert_eq!(generated[1], generated[2]);
        assert_eq!(world.units().holders(target.generator), Some(3));
        assert_eq!(AreaCheckpoint::capture(world).unwrap(), checkpoint);
        loads
    });
    target.store.update(|sim_world| loads.deliver(&target.store, sim_world));
    assert_eq!(target.store.inspect(AreaCheckpoint::capture).unwrap(), checkpoint);
    target.retire();
    assert_eq!(target.store.inspect(|world| world.units().holders(target.generator)), Some(1));
}

#[test]
fn turn_replay_rebinds_placements_and_releases_retiring_effects_on_the_original_tick() {
    use ee_sim::{
        units::tick_driver::offline::{Server, Turn},
        world::{
            effects::{EffectPlace, EffectRequest},
            outputs::Output,
        },
    };

    fn fixture(media: bool) -> Match {
        let row = media.then(|| EffectRow { fields: Default::default(), object: 0, linked: [0; 3] });
        Match::new(2., row)
    }

    // The turn archive expects the receiver to supply unit state and
    // scenario inputs. Only the archive may restore effect links or ticks.
    fn resume(game: &Match, bytes: &[u8], media: bool) -> (Match, Server) {
        let mut next = fixture(media);
        next.retire();
        let (position, hp) = game.store.inspect(|world| {
            (
                world.units().get(game.generator).unwrap().physical_model.location,
                world.units().get(game.target).unwrap().unit.mHitPoints,
            )
        });
        next.store.update(|world| {
            world.units_mut().get_mut(next.generator).unwrap().physical_model.location = position;
            world.units_mut().get_mut(next.target).unwrap().unit.mHitPoints = hp;
        });
        next.round.victory.cinematic = game.round.victory.cinematic;
        let driver = Server::restore_turn(&next.store, bytes, None).unwrap();
        assert_eq!(driver.checkpoint_turn(&next.store).unwrap(), bytes);
        (next, driver)
    }

    fn tick(game: &mut Match, server: &mut Server, n: usize, media: bool) -> Vec<u8> {
        match n {
            5 => {
                game.round.victory.cinematic = false;
                game.store.update(|w| {
                    w.units_mut().get_mut(game.generator).unwrap().physical_model.location.m[0][3] = 0.75;
                });
            }
            9 => game.retire(),
            _ => {}
        }
        let input = Turn { scenario_game: true, round: Some(&mut game.round), ..Default::default() };
        let step = server.step(&game.store, None, input);
        assert_eq!(step.tick.unwrap().unwrap().area_due, n.is_multiple_of(4));
        let target = game.store.inspect(|w| {
            let target = w.units().get(game.target).unwrap();
            assert_eq!(target.unit.mHitPoints, if n < 8 { 10 } else { 16 });
            assert_eq!(target.complex.mAffectingAreaEffects.items.len(), usize::from((4..12).contains(&n)));
            assert_eq!(w.units().holders(game.generator), Some(if n < 12 { 3 } else { 1 }));
            assert_eq!(w.active_area_effects.items.len(), if (4..12).contains(&n) { 3 } else { 0 });
            if let Some(&effect) = w.active_area_effects.items.first() {
                let fields = w.area_effects.fields(effect);
                assert_eq!(fields.mLocation.x, if n < 8 { 0.5 } else { 0.75 });
                assert_eq!(fields.mUnit.unwrap().raw_u64(), w.units().handle_of(game.generator).unwrap());
            }
            target.as_handle()
        });
        // Both generated aliases request a graphic, even though only one
        // healing link wins. Placements must use the receiving session's IDs.
        let placements = step.outputs.into_iter().filter(|o| matches!(o, Output::Effect { .. })).collect::<Vec<_>>();
        if media && matches!(n, 4 | 8) {
            let request = EffectRequest {
                graphic_effect: game.store.shared().graphic_effects.get(1) as u64,
                place: EffectPlace::Unit {
                    unit: ee_sim::ids::UnitHandle::from_u64(target),
                    keeps_unit: false,
                    tag_point: 0,
                    goal_index: 0,
                },
            };
            assert_eq!(
                placements,
                [Output::Effect { request, reserved: None }, Output::Effect { request, reserved: None }]
            );
        } else {
            assert!(placements.is_empty());
        }
        server.checkpoint_turn(&game.store).unwrap()
    }

    let mut reference = fixture(true);
    reference.store.update(|world| {
        world.start_offline_projectiles();
        world.install_legacy_physics(EeUnitsPhysicsSaved { mTicksToProcess: 13, ..world.saved_physics() })
    });
    let mut uninterrupted = Server::default();
    let bytes = uninterrupted.checkpoint_turn(&reference.store).unwrap();
    let mut restored = [true, false].map(|media| (media, resume(&reference, &bytes, media)));
    for n in 1..=13 {
        let expected = tick(&mut reference, &mut uninterrupted, n, true);
        for (media, run) in &mut restored {
            let actual = tick(&mut run.0, &mut run.1, n, *media);
            assert_eq!(actual, expected, "area replay at tick {n}");
            // Before first placement, while active, while waiting on the
            // old active list, and after the final release.
            if matches!(n, 1 | 5 | 9 | 12) {
                *run = resume(&run.0, &actual, *media);
            }
        }
    }
}

mod match_effects {
    use super::*;
    use ee_sim::{
        ids::ClassId,
        tech::{
            calamity_class::{ClassSnapshot, EeCalamityClassFields},
            calamity_record::{CastOrder, CastTarget},
        },
        units::tick_driver::offline::{MatchArchive, MatchSections, MatchUnits, Server, UnitArchive},
        world::{UnitClass, UnitClassUpgrade},
    };

    fn fixture() -> Match {
        let mut game = Match::new(0., None);
        game.round.victory.cinematic = false;
        game.store.update(|world| {
            // The global effect needs no synthetic region entry. Both units
            // are off-map and use the same installed class in each session.
            world.map_mut().unwrap().init_unit_regions(1, 1);
            let morale = |handle, positive, delay, lifetime| {
                let fields = EeCalamityClassFields {
                    mClassEnum: 13,
                    mPositive: positive,
                    mEffectDuration: delay,
                    mLifeTime: lifetime,
                    ..Default::default()
                };
                Some(ClassSnapshot::read(handle, &fields))
            };
            let plague = EeCalamityClassFields {
                mClassEnum: 7,
                mClassFlags: ee_sim::tech::calamity_class::class_flags(7),
                mLifeTime: 10.,
                mSpreadTime: 1000,
                ..Default::default()
            };
            let cloak = EeCalamityClassFields { mClassEnum: 23, mLifeTime: 10., ..Default::default() };
            let template = world.shared.areas.template_from_parts(
                ee_sim::tech::area_effect::EeAreaEffectTemplateFields {
                    mKind: ee_sim::tech::area_effect::EE_AREA_EFFECT_CLOAKING,
                    mRadius: 4.,
                    mShape: 2,
                    mMode: 1,
                    ..Default::default()
                },
                Default::default(),
            );
            world.area_templates.resize(0x2f, None);
            world.area_templates[0x2e] = Some(template);
            world.calamity_classes.replace_classes(vec![
                morale(CalamityClassHandle::from_u64(1), true, 1500, 5000.),
                morale(CalamityClassHandle::from_u64(2), false, 2500, 7000.),
                Some(ClassSnapshot::read(CalamityClassHandle::from_u64(3), &plague)),
                Some(ClassSnapshot::read(CalamityClassHandle::from_u64(4), &cloak)),
            ]);
            let id = ClassId::new(5);
            let mut class = UnitClass::new();
            class.fields.mIsComplex = 1;
            class.fields.mIsDeletable = true;
            world.unit_classes_mut().insert(id, class);
            let mut stats = UnitClassUpgrade::new(Some(id));
            stats.fields.mMaxHitPoints = 100;
            stats.fields.mAreaEffectScale = 1.;
            let stats = Some(world.register_upgrade(stats));
            for key in [game.generator, game.target] {
                let unit = world.units_mut().get_mut(key).unwrap();
                unit.unit.mUnitClass = Some(id);
                unit.unit.mStats = stats;
            }
        });
        game
    }

    fn save(game: &Match, server: &Server, units: MatchUnits) -> Result<Vec<u8>, &'static str> {
        let _ = game.store.update(World::take_outputs);
        let sections = MatchSections { units, round: Some(&game.round), ai: false, terrain: false };
        MatchArchive::save(&game.store, server, sections)
    }

    fn resume(bytes: &[u8]) -> (Match, Server) {
        let mut game = fixture();
        game.retire();
        let archive = MatchArchive::decode(bytes).unwrap();
        game.store.update(|world| archive.units.as_ref().unwrap().restore(world)).unwrap();
        assert_eq!(game.store.inspect(|world| world.units().holders(game.generator)), Some(1));
        let (server, round) = archive.resume(&game.store, None, None).unwrap();
        game.round = round.unwrap();
        assert_eq!(save(&game, &server, MatchUnits::All).unwrap(), bytes);
        (game, server)
    }

    #[test]
    fn complete_match_rebinds_shared_area_effects_until_the_last_retirement_tick() {
        let mut live = fixture();
        let server = Server::default();
        live.interval(16);
        assert!(live.store.inspect(UnitArchive::capture).is_err());
        assert!(save(&live, &server, MatchUnits::Player(PlayerId::new(2).unwrap())).is_err());
        let bytes = save(&live, &server, MatchUnits::All).unwrap();
        let (mut replay, replay_server) = resume(&bytes);
        replay.store.inspect(|world| {
            let own = world.units().get(replay.generator).unwrap().complex.mAreaEffects.items();
            assert_eq!(own.len(), 3);
            assert_eq!(own[1], own[2]);
            assert_eq!(world.units().get(replay.target).unwrap().complex.mAffectingAreaEffects.items(), &[own[1]]);
            assert_eq!(world.units().holders(replay.generator), Some(3));
        });
        assert_eq!(live.interval(22), replay.interval(22));
        live.retire();
        replay.retire();
        let retiring = save(&live, &server, MatchUnits::All).unwrap();
        assert_eq!(save(&replay, &replay_server, MatchUnits::All).unwrap(), retiring);
        let (mut late, _) = resume(&retiring);
        for game in [&mut live, &mut replay, &mut late] {
            assert_eq!(game.store.inspect(|world| world.units().holders(game.generator)), Some(3));
            assert!(game.store.inspect(UnitArchive::capture).is_err());
            assert_eq!(game.interval(22), EeAreaEffectRunning::default());
            assert_eq!(game.store.inspect(|world| world.units().holders(game.generator)), Some(1));
            game.store.inspect(UnitArchive::capture).unwrap();
        }
    }

    fn tick(game: &Match, elapsed: f32) {
        use ee_sim::tech::calamity_record::CalamityTick;
        let shared = game.store.shared();
        game.store.update(|sim_world| {
            CalamityTick::begin(&shared.environment.calamities, elapsed).advance(game.store.as_ref(), sim_world)
        });
    }

    #[test]
    fn cloak_expires_once_without_removing_other_areas_or_camouflage() {
        let live = fixture();
        let admission = live.store.update(|world| {
            world.start_offline_projectiles();
            let target = &mut world.units_mut().get_mut(live.target).unwrap().complex;
            target.mIsCloakable = true;
            target.mIsCloaked = true;
            target.mCanBeHidden = true;
            target.mCamouflageTimer = 91;
            target.mU32C = 103;
            CastOrder { class: 3, caster: ID, player: 2, target: CastTarget::Global }.issue(world)
        });
        assert!(live.store.update(|sim_world| admission.finish(live.store.as_ref(), sim_world)));
        tick(&live, 7.);
        let server = Server::default();
        let (replay, replay_server) = resume(&save(&live, &server, MatchUnits::All).unwrap());
        for game in [&live, &replay] {
            tick(game, 2.);
            game.store.inspect(|world| {
                let caster = &world.units().get(game.generator).unwrap().complex;
                assert_eq!(caster.mCloaked, 1);
                assert_eq!(caster.mAreaEffects.items.len(), 4);
                assert_eq!(world.units().holders(game.generator), Some(5));
            });
            tick(game, 1.);
            game.store.inspect(|world| {
                let caster = &world.units().get(game.generator).unwrap().complex;
                assert_eq!(caster.mCloaked, 0);
                assert_eq!(caster.mAreaEffects.items.len(), 3);
                assert_eq!(world.units().holders(game.generator), Some(3));
                let target = &world.units().get(game.target).unwrap().complex;
                assert!(target.mCanBeHidden && target.mIsCloakable && target.mIsCloaked);
                assert_eq!((target.mCamouflageTimer, target.mU32C), (91, 103));
            });
        }
        assert_eq!(
            save(&live, &server, MatchUnits::All).unwrap(),
            save(&replay, &replay_server, MatchUnits::All).unwrap()
        );
    }

    #[test]
    fn plague_target_and_helper_hold_separate_references_through_restoration() {
        let live = fixture();
        live.retire();
        let admission = live.store.update(|world| {
            world.start_offline_projectiles();
            let target = world.units_mut().get_mut(live.target).unwrap();
            target.rts.mIsValid = true;
            target.complex.mCalamityFlags = 0x80;
            target.complex.mIsDeletable = true;
            CastOrder { class: 2, caster: ID, player: 2, target: CastTarget::Unit(ID + 1) }.issue(world)
        });
        assert!(live.store.update(|sim_world| admission.finish(live.store.as_ref(), sim_world)));
        let server = Server::default();
        tick(&live, 9.);
        let bytes = save(&live, &server, MatchUnits::All).unwrap();
        let (replay, restored_server) = resume(&bytes);
        for game in [&live, &replay] {
            game.store.inspect(|world| {
                let target = world.units().get(game.target).unwrap();
                let helper = world.contagions.helper(1).unwrap();
                assert_eq!(helper.units, UnitHandle::list(vec![target.as_handle()]));
                assert_eq!(target.complex.mCalamityFlags, 0x81);
                assert!(!target.complex.mIsDeletable);
                assert_eq!(world.units().holders(game.generator), Some(2));
                assert_eq!(world.units().holders(game.target), Some(3));
            });
            tick(game, 1.);
            game.store.inspect(|world| {
                let target = world.units().get(game.target).unwrap();
                assert_eq!(world.contagions.helpers().len(), 0);
                assert_eq!(target.complex.mCalamityFlags, 0x80);
                assert!(target.complex.mIsDeletable);
                assert_eq!(world.units().holders(game.generator), Some(1));
                assert_eq!(world.units().holders(game.target), Some(1));
            });
        }
        assert_eq!(
            save(&live, &server, MatchUnits::All).unwrap(),
            save(&replay, &restored_server, MatchUnits::All).unwrap()
        );
    }

    #[test]
    fn healing_and_overlapping_morale_resume_without_reapplying_or_losing_bonuses() {
        fn check(game: &Match, counts: [i32; 2], generator: u32, target: u32) {
            game.store.inspect(|world| {
                let state = &world.units().get(game.target).unwrap().complex;
                assert_eq!([state.mPositiveMorale, state.mNegativeMorale], counts);
                assert_eq!(state.mCalamityFlags, 0x80);
                assert_eq!(world.units().holders(game.generator), Some(generator));
                assert_eq!(world.units().holders(game.target), Some(target));
            });
        }
        let mut live = fixture();
        let server = Server::default();
        live.store.update(|world| {
            let target = &mut world.units_mut().get_mut(live.target).unwrap().complex;
            target.mPositiveMorale = 2;
            target.mNegativeMorale = 1;
            target.mCalamityFlags = 0x80;
        });
        // The source also generates healing. The negative cast retains its
        // own target twice, once as caster and once as recipient.
        for (class, caster) in [(0, ID), (1, ID + 1)] {
            let order = CastOrder { class, caster, player: 2, target: CastTarget::Unit(ID + 1) };
            let admission = live.store.update(|world| order.issue(world));
            assert!(live.store.update(|sim_world| admission.finish(live.store.as_ref(), sim_world)));
        }
        live.interval(16);
        check(&live, [3, 1], 4, 4);
        let bytes = save(&live, &server, MatchUnits::All).unwrap();
        let (mut early, early_server) = resume(&bytes);
        check(&early, [3, 1], 4, 4);
        assert_eq!(live.interval(22), early.interval(22));
        check(&early, [3, 2], 4, 4);
        let bytes = save(&live, &server, MatchUnits::All).unwrap();
        assert_eq!(save(&early, &early_server, MatchUnits::All).unwrap(), bytes);
        let (mut late, _) = resume(&bytes);
        for game in [&mut live, &mut early, &mut late] {
            check(game, [3, 2], 4, 4);
            game.retire();
            assert_eq!(game.interval(22), EeAreaEffectRunning::default());
            check(game, [2, 2], 1, 3);
            assert!(game.store.inspect(UnitArchive::capture).is_err());
            game.interval(22);
            check(game, [2, 1], 1, 1);
            game.store.inspect(UnitArchive::capture).unwrap();
        }
    }
}

#[test]
fn area_capture_rejects_dangling_and_uncounted_aliases_without_claiming_a_holder() {
    use ee_sim::tech::area_records::{AreaCheckpoint, AreaCheckpointError};
    let (store, source, [morale, heal]) = session(None);
    let owned = store.update(|world| {
        // Deliberately omit the corresponding retain.
        world.active_area_effects.items.push(heal);
        assert_eq!(AreaCheckpoint::capture(world).unwrap_err(), AreaCheckpointError::InvalidReference);
        world.active_area_effects.items.clear();
        assert_eq!(world.units().holders(source), Some(3));
        std::mem::take(&mut world.units_mut().get_mut(source).unwrap().complex.mAreaEffects.items)
    });
    for handle in owned {
        store.update(|sim_world| store.shared().areas.release(&store, handle, sim_world));
    }
    store.update(|world| {
        world.active_area_effects.items.push(morale);
        assert_eq!(AreaCheckpoint::capture(world).unwrap_err(), AreaCheckpointError::InvalidReference);
        world.active_area_effects.items.clear();
        assert_eq!(world.units().holders(source), Some(1));
        AreaCheckpoint::capture(world).unwrap();
    });
}
