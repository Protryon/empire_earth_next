//! The active area archive contains saved unit IDs and indices only. A
//! receiving world regenerates templates and owners before its first tick.
use ee_base::fs::{field_io::FileFieldIo, spec::MemoryFile, FileHandle, MemoryBuffer};
use ee_sim::{
    ids::{AreaEffectHandle, PlayerId, UnitId},
    tech::{
        area_effect::{EeAreaEffectData, EE_AREA_EFFECT_HEALING, EE_AREA_EFFECT_MORALE_FROM_BUILDINGS},
        area_effect_save::{EeAreaEffectRunning, EeAreaEffectSavedRef},
        area_records::AreaVariant,
    },
    units::{kinds::EE_OBJECT_COMPLEX_UNIT, player_objects::UnitPtrHandle},
    world::{game_hooks::WorldStore, Player, Unit},
    World,
};

const ID: u32 = 0x0200_0007;

fn session() -> (WorldStore, UnitId, [AreaEffectHandle; 2]) {
    let mut world = World::new();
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
    p.objects.mFirstUnit = UnitPtrHandle::from_raw(handle as usize);
    p.objects.mLastUnit = p.objects.mFirstUnit;
    p.buckets[7].first = handle as usize;
    p.buckets[7].count = 1;
    world.set_player(player, p);
    world.initialize_player_groups(player);
    let store = WorldStore::new(world);
    let areas = &store.shared().areas;
    let effects = [EE_AREA_EFFECT_MORALE_FROM_BUILDINGS, EE_AREA_EFFECT_HEALING].map(|kind| {
        let index = areas.manager.lock().unwrap().mTemplates.len() as u32;
        areas.append_template(&EeAreaEffectData { mID: 1, mKind: kind, ..Default::default() }, None);
        let variant = store.inspect(AreaVariant::capture);
        areas.install_generated(&store, index, handle, variant).unwrap()
    });
    // A repeated generated effect must resolve to its last index.
    areas.effects.retain(effects[1].raw());
    store.update(|world| world.units_mut().get_mut(key).unwrap().complex.mAreaEffects.items.push(effects[1]));
    (store, key, effects)
}

fn encode(store: &WorldStore) -> MemoryFile {
    let state = store.inspect(|world| world.shared.areas.running(world));
    let mut file = MemoryFile::new(MemoryBuffer::new(64, true, 1));
    FileHandle::lend_memory(&mut file, |handle| state.save_to(&mut FileFieldIo(handle)));
    file
}

#[test]
fn saved_active_and_affecting_links_rebind_in_order_and_release_the_new_owner_once() {
    let (source, key, [morale, heal]) = session();
    source.update(|world| {
        let areas = &world.shared.areas;
        areas.effects.update(morale.raw(), |effect| {
            effect.fields.mDirty = true;
            effect.fields.mCount = 4;
            effect.fields.mLocation.x = 1.5;
            effect.fields.mLocation.y = -2.;
        });
        for effect in [morale, heal, morale, heal, morale] {
            areas.effects.retain(effect.raw());
        }
        areas.manager.lock().unwrap().mEffects.items.extend([morale, heal, morale]);
        world.units_mut().get_mut(key).unwrap().complex.mAffectingAreaEffects.items.extend([heal, morale]);
        let saved = world.shared.areas.running(world);
        assert_eq!(saved.units.len(), 1);
        assert_eq!(saved.units[0].affecting[0], EeAreaEffectSavedRef { mOwner: ID, mIndex: 2 });
    });
    let mut file = encode(&source);
    let (target, key, [new_morale, new_heal]) = session();
    assert_ne!(morale, new_morale);
    drop(source);

    let shared = target.shared();
    let areas = &shared.areas;
    let bytes = file.state().contents();
    let short = MemoryBuffer::over((&bytes[..bytes.len() - 1]).into(), 64, true);
    assert_ne!(EeAreaEffectRunning::load_queued(&mut FileFieldIo(short), &shared.fixups), 0);
    assert!(shared.fixups.is_empty());

    for _ in 0..2 {
        file.state_mut().rewind();
        let status = FileHandle::lend_memory(&mut file, |handle| {
            EeAreaEffectRunning::load_queued(&mut FileFieldIo(handle), &shared.fixups)
        });
        assert_eq!(status, 0);
        assert!(shared.fixups.records_for(&target).next().is_none());
        assert_eq!(encode(&target).state().contents(), file.state().contents());
        let record = areas.fields(new_morale.raw());
        assert_eq!((record.mDirty, record.mCount, record.mLocation.x, record.mLocation.y), (true, 4, 1.5, -2.));
        assert_eq!(areas.manager.lock().unwrap().mEffects.items, [new_morale, new_heal, new_morale]);
        for effect in [new_morale, new_heal] {
            assert_eq!(areas.effects.read(effect.raw(), |e| e.count.mReferenceCount), 4);
        }
    }

    // Remove the generated references first. The last affecting and active
    // releases must then dereference the owner outside the queue's world edit.
    let owned = target.update(|world| {
        assert_eq!(world.units().holders(key), Some(3));
        std::mem::take(&mut world.units_mut().get_mut(key).unwrap().complex.mAreaEffects.items)
    });
    for effect in owned {
        areas.release(&target, effect);
    }
    let mut empty = EeAreaEffectRunning::default();
    empty.add_unit(ID);
    shared.fixups.restore_areas(empty);
    assert!(shared.fixups.records_for(&target).next().is_none());
    target.inspect(|world| {
        assert_eq!(world.units().holders(key), Some(1));
        assert_eq!(areas.running(world), EeAreaEffectRunning::default());
    });
}

struct Match {
    store: std::sync::Arc<WorldStore>,
    generator: UnitId,
    target: UnitId,
    round: ee_sim::scenario::round::OfflineRound,
}

impl Match {
    fn new(radius: f32) -> Self {
        use ee_sim::{
            app::unit_sets,
            ids::StatsHandle,
            units::{game_over::OfflineVictory, player_kind::EeUnitsPlayerKindTag},
            world::{Map, UnitClassUpgrade},
        };
        let (store, generator, [_, heal]) = session();
        let (target, manager) = store.update(|world| {
            let mut row = vec![0u8; unit_sets::ee_unit_sets_record_size()];
            for _ in 0..4 {
                unit_sets::load_record_in(world, &row);
            }
            row[0x68] = 1;
            unit_sets::load_record_in(world, &row);
            unit_sets::link_in(world);
            let areas = &world.shared.areas;
            let template = areas.fields(heal.raw()).mTemplate.unwrap();
            areas.templates.update(template.raw(), |t| {
                t.fields.mUnitSet = 4;
                t.fields.mShape = 1;
                t.fields.mMode = 2;
                t.fields.mRadius = radius;
                t.fields.mLevel = 3;
            });
            let mut stats = UnitClassUpgrade::new(None);
            stats.fields.mMaxHitPoints = 100;
            stats.fields.mAreaEffectScale = 1.;
            let stats = StatsHandle::from_u64(world.register_upgrade(stats));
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
            player.objects.mLastUnit = UnitPtrHandle::from_raw(handle as usize);
            player.buckets[8].first = handle as usize;
            player.buckets[8].count = 1;
            let mut map = Box::new(Map::new(1.));
            map.rts.mSize = 1;
            map.init_unit_regions(1, 1);
            map.unit_regions_mut().unwrap().add(0, 0, handle);
            world.install_map(map);
            (target, world.scenario_mut().new_manager())
        });
        store.shared().clock.set_standalone_rate(2, 1.);
        let victory =
            OfflineVictory { manager, enabled: false, cinematic: true, scenario: true, local: None, wonders: 0 };
        let round = ee_sim::scenario::round::OfflineRound { victory, difficulty: 1, time_of_day: 0., speed: 1. };
        Self { store: store.into(), generator, target, round }
    }

    fn interval(&mut self, expected_hp: i32) -> EeAreaEffectRunning {
        use ee_sim::units::tick_driver::offline::{advance, Inputs};
        self.store.shared().clock.update(|c| c.mTicksToProcess = 4);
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
            self.store.shared().areas.release(self.store.as_ref(), effect);
        }
    }
}

#[test]
fn restored_global_and_local_healing_follow_the_same_placement_and_retirement_ticks() {
    for radius in [0., 2.] {
        let mut live = Match::new(radius);
        // The selection runs during a cinematic. The healing pass waits.
        let initial = live.interval(10);
        assert_eq!(initial.units[0].own[0].mX, 0.5);
        assert_eq!(initial.units[1].affecting.len(), 1);
        assert_eq!(initial.active.len(), 3);
        let mut file = encode(&live.store);
        let mut replay = Match::new(radius);
        let shared = replay.store.shared();
        shared.clock.update(|c| *c = live.store.shared().clock.saved());
        shared.random.set_seed(live.store.shared().random.seed());
        file.state_mut().rewind();
        assert_eq!(
            FileHandle::lend_memory(&mut file, |file| EeAreaEffectRunning::load_queued(
                &mut FileFieldIo(file),
                &shared.fixups
            )),
            0
        );
        assert!(shared.fixups.records_for(replay.store.as_ref()).next().is_none());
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
        assert_eq!(shared.random.seed(), live.store.shared().random.seed());
    }
}
