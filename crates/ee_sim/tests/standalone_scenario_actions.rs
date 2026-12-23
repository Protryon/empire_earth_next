//! Scenario actions run with installed simulation data and no game header or presentation sink.
use ee_sim::units::physics_save::EeUnitsPhysicsSaved;
use ee_sim::{
    app::storm::{new_fields, StormState, STORM_SNOW},
    ids::{PlayerId, TechNodeId},
    scenario::{
        effect::{apply_offline, EffectError},
        fields::EeScenarioEffectFields,
        lists::ScenarioElementKind::{Effects, Pending},
    },
    units::{game_over::OfflineVictory, player_kind::EeUnitsPlayerKindTag, player_objects::HumanPlayerHandle},
    world::{game_hooks::WorldStore, Player},
    World,
};

struct Session {
    owner: WorldStore,
    victory: OfflineVictory,
}

impl Session {
    fn new() -> Self {
        let mut world = World::new();
        for id in [1, 2] {
            let mut player = Box::new(Player::new());
            player.kind.mKind = EeUnitsPlayerKindTag::Human;
            player.rts.mPlayerID = u32::from(id);
            world.set_player(PlayerId::new(id).unwrap(), player);
        }
        world.restore_gameplay_seed(73);
        world.set_standalone_rate(16, 1.);
        world.install_legacy_physics(EeUnitsPhysicsSaved { mGameTime: 900, ..world.saved_physics() });
        let store = world.scenario_mut();
        let manager = store.new_manager();
        store.manager_mut(manager).unwrap().fields.mB234 = false;
        let victory = OfflineVictory {
            manager,
            enabled: false,
            cinematic: false,
            scenario: true,
            local: PlayerId::new(1),
            wonders: 0,
        };
        Self { owner: WorldStore::new(world), victory }
    }

    fn install_tree(&self, slot: PlayerId) -> TechNodeId {
        self.owner.update(|world| {
            let handle = world.player_handle(slot);
            let tree = world.tech_mut().new_tree();
            world.player_mut(slot).unwrap().objects.mTechnologies = Some(tree);
            let tech = world.tech_mut();
            let epoch = tech.prepare_epoch(tree, 0);
            tech.node_data_mut(epoch).unwrap().fields.mID = 0;
            let node = tech.prepare_node(epoch);
            let d = &mut tech.node_data_mut(node).unwrap().fields;
            d.mID = 1001;
            d.mKind = 4;
            d.mMakesUnit = false;
            d.mUnitClass = 0;
            d.mCountsTowardEpoch = false;
            let f = tech.fields_mut(node);
            f.mScenEditorObsoleted = true;
            f.mIsObsolete = true;
            tech.index_database_node(epoch, 0, node);
            tech.finish_database(tree, 1);
            let fields = tech.tree_fields_mut(tree);
            fields.mPlayer = HumanPlayerHandle::from_raw(handle as usize);
            fields.mPlayerIndex = i32::from(slot.raw());
            fields.mEpochsBeforeWonders = 3;
            node
        })
    }

    fn execute(&mut self, fields: EeScenarioEffectFields) -> Result<(), EffectError> {
        let id = self.owner.update(|world| {
            let store = world.scenario_mut();
            let id = store.new_element(Effects);
            store.element_mut(id).unwrap().as_effect_mut().unwrap().mFields = fields;
            store.manager_mut(self.victory.manager).unwrap().lists.list_mut(Effects).push(id);
            id
        });
        self.owner.update(|sim_world| apply_offline(&self.owner, &mut self.victory, id, false, &mut 0., sim_world))
    }

    fn pending(&self) -> Vec<(i32, bool)> {
        self.owner.inspect(|world| {
            let store = world.scenario();
            store
                .manager(self.victory.manager)
                .unwrap()
                .lists
                .list(Pending)
                .iter()
                .map(|&id| {
                    let e = store.element(id).unwrap().as_effect().unwrap().mFields;
                    (e.mTechnology, e.mIsAddTechnology)
                })
                .collect()
        })
    }
}

fn technology(add: bool) -> EeScenarioEffectFields {
    EeScenarioEffectFields {
        mType: 2,
        mPlayerAction: 5,
        mPlayer: 7,
        mTechnology: 1001,
        mIsAddTechnology: add,
        ..Default::default()
    }
}

/// The weather manager a test numbers so.
fn weather_key(number: usize) -> ee_sim::ids::EnvironmentHandle {
    ee_sim::ids::EnvironmentHandle::from_raw(number).expect("0 is no handle")
}

#[test]
fn technology_changes_walk_the_player_tree_and_queue_independent_copies() {
    let mut s = Session::new();
    let node = s.install_tree(PlayerId::new(1).unwrap());
    s.execute(technology(true)).unwrap();
    s.owner.inspect(|world| {
        let tech = world.tech();
        let f = tech.fields(node);
        assert!(f.mIsResearched && f.mIsAvailable);
        assert!(!f.mIsObsolete && !f.mScenEditorObsoleted);
        assert_eq!(tech.tree_fields(f.mTree.unwrap()).mEpochsBeforeWonders, 0);
        assert_eq!(world.player(PlayerId::new(1).unwrap()).unwrap().stats_store.last(0x13), 1);
    });
    assert_eq!(s.pending(), [(1001, true)]);
    s.execute(technology(false)).unwrap();
    assert!(s.owner.inspect(|world| world.tech().fields(node).mIsObsolete));
    assert_eq!(s.pending(), [(1001, true), (1001, false)]);
}

#[test]
fn slot_linked_tree_grants_and_accounts_for_the_correct_player_without_terrain() {
    use ee_sim::tech::{nodes::BoundTree, tree_objects::build_time};
    let mut s = Session::new();
    let slot = PlayerId::new(1).unwrap();
    let node = s.install_tree(slot);
    let (tree, epoch) = s.owner.update(|world| {
        let store = world.tech_mut();
        let tree = store.fields(node).mTree.unwrap();
        let fields = store.tree_fields_mut(tree);
        fields.mPlayer = HumanPlayerHandle::NONE;
        fields.mPlayerIndex = 2;
        let epoch = fields.epoch(0).unwrap();
        store.node_data_mut(epoch).unwrap().fields.mBuildTime = 321;
        (tree, epoch)
    });

    // A valid but unrelated player slot cannot authorize a grant.
    assert_eq!(s.execute(technology(true)), Err(EffectError::Unsupported { kind: 2, action: 5 }));
    assert!(s.pending().is_empty());
    let bound = s.owner.update(|world| {
        assert!(!world.tech().fields(node).mIsResearched);
        world.tech_mut().tree_fields_mut(tree).mPlayerIndex = 1;
        assert_eq!(build_time(world, epoch), 321);
        BoundTree::resolve(world, tree).unwrap()
    });
    s.execute(technology(true)).unwrap();
    assert_eq!(s.pending(), [(1001, true)]);
    s.owner.update(|world| {
        let next = world.tech_mut().prepare_epoch(tree, 1);
        world.tech_mut().node_data_mut(next).unwrap().fields.mID = 1;
    });
    s.owner.update(|sim_world| bound.walk_in(&s.owner).reset_epoch_range(1, 1, sim_world));
    s.owner.inspect(|world| {
        assert!(world.tech().fields(node).mIsResearched);
        let stats = &world.player(slot).unwrap().stats_store;
        assert_eq!((stats.last(0x13), stats.last(0xc)), (1, 1));
        let other = &world.player(PlayerId::new(2).unwrap()).unwrap().stats_store;
        assert_eq!((other.last(0x13), other.last(0xc)), (0, 0));
    });
}

#[test]
fn missing_candidate_tree_rejects_before_player_shuffle_or_research() {
    let mut s = Session::new();
    let a = s.install_tree(PlayerId::new(1).unwrap());
    let random_human = EeScenarioEffectFields { mPlayer: 1, ..technology(true) };
    let seed = s.owner.inspect(|world| world.gameplay_seed());
    assert_eq!(s.execute(random_human), Err(EffectError::Unsupported { kind: 2, action: 5 }));
    assert_eq!(s.owner.inspect(|world| world.gameplay_seed()), seed);
    assert!(s.pending().is_empty());
    assert!(!s.owner.inspect(|world| world.tech().fields(a).mIsResearched));
    let b = s.install_tree(PlayerId::new(2).unwrap());
    s.execute(random_human).unwrap();
    let mut rng = ee_base::random::URandom::new(seed);
    let first = rng.generate_int(0, 1) == 1;
    assert_eq!(s.owner.inspect(|world| world.gameplay_seed()), rng.seed);
    s.owner.inspect(|world| {
        assert_eq!(world.tech().fields(a).mIsResearched, first);
        assert_eq!(world.tech().fields(b).mIsResearched, !first);
    });
    assert_eq!(s.pending(), [(1001, true)]);
}

#[test]
fn ambient_weather_retires_only_installed_storms_and_can_be_reenabled() {
    let mut s = Session::new();
    let off = EeScenarioEffectFields { mType: 5, mGameAction: 6, mIsOn: false, ..Default::default() };
    assert_eq!(s.execute(off), Err(EffectError::Unsupported { kind: 5, action: 6 }));
    s.owner.update(|world| {
        let env = &mut world.storms;
        env.install_manager(weather_key(1));
        for manager in [weather_key(1), weather_key(2)] {
            env.add_state(
                manager,
                manager.raw() * 11,
                StormState { fields: new_fields(STORM_SNOW), ..Default::default() },
            );
        }
        env.add_state(weather_key(1), 33, StormState { fields: new_fields(STORM_SNOW), ..Default::default() });
    });
    s.execute(off).unwrap();
    s.execute(off).unwrap();
    assert_eq!(s.owner.inspect(|world| world.storms.enabled_manager()), None);
    s.owner.inspect(|world| {
        assert!(world.storms.storm_handles(weather_key(1)).is_empty());
        assert_eq!(world.storms.storm_handles(weather_key(2)), [22]);
    });
    s.execute(EeScenarioEffectFields { mIsOn: true, ..off }).unwrap();
    assert_eq!(s.owner.inspect(|world| world.storms.enabled_manager()), Some(weather_key(1)));
    use ee_sim::world::{environment::WeatherProjection, outputs::Output::ScenarioWeather};
    assert_eq!(
        s.owner.update(World::take_outputs).unwrap(),
        [
            ScenarioWeather(WeatherProjection {
                manager: weather_key(1),
                enabled: false,
                removed: vec![33, 11],
                visuals: vec![]
            }),
            ScenarioWeather(WeatherProjection {
                manager: weather_key(1),
                enabled: true,
                removed: vec![],
                visuals: vec![]
            }),
        ]
    );
    s.owner.inspect(|world| {
        assert!(world.storms.storm_handles(weather_key(1)).is_empty());
        assert_eq!(world.storms.storm_handles(weather_key(2)), [22]);
    });
}

#[test]
fn retired_classic_ai_actions_are_inert_but_unknown_actions_still_fail() {
    let mut s = Session::new();
    let seed = s.owner.inspect(|world| world.gameplay_seed());
    for action in 0..=3 {
        s.execute(EeScenarioEffectFields { mType: 6, mAIAction: action, mPlayer: 1, ..Default::default() }).unwrap();
    }
    assert_eq!(
        s.execute(EeScenarioEffectFields { mType: 6, mAIAction: 7, ..Default::default() }),
        Err(EffectError::Unsupported { kind: 6, action: 7 })
    );
    assert_eq!(s.owner.inspect(|world| world.gameplay_seed()), seed);
    assert!(s.pending().is_empty());
}

#[test]
fn screen_fades_are_local_and_fading_to_black_requires_a_cinematic() {
    use ee_sim::world::outputs::Output;
    let mut s = Session::new();
    let fade = |recipient, visible| EeScenarioEffectFields {
        mType: 2,
        mPlayerAction: if visible { 7 } else { 8 },
        mPlayer: recipient,
        ..Default::default()
    };
    s.execute(fade(7, false)).unwrap();
    s.execute(fade(8, true)).unwrap();
    assert_eq!(s.owner.update(World::take_outputs), None);
    s.execute(fade(7, true)).unwrap();
    s.victory.cinematic = true;
    s.execute(fade(8, false)).unwrap();
    s.execute(fade(7, false)).unwrap();
    assert_eq!(
        s.owner.update(World::take_outputs).unwrap(),
        [
            Output::ScenarioFade { visible: true, duration_ms: 3000 },
            Output::ScenarioFade { visible: false, duration_ms: 3000 },
        ]
    );
}

#[test]
fn points_and_departure_notices_follow_commits_and_respect_the_defeat_guard() {
    use ee_sim::world::outputs::{
        CinematicCue::{AudioLatency, HideMessages, Letterbox},
        Output::{Cinematic, ScenarioNotice as Notice},
        ScenarioNotice::{BlinkCivilization, LocalPlayerOut, SeatOut},
    };
    let mut s = Session::new();
    let action = |player, action| EeScenarioEffectFields {
        mType: 2,
        mPlayerAction: action,
        mPlayer: player,
        mCivPoints: 42,
        ..Default::default()
    };
    s.execute(action(8, 6)).unwrap();
    s.owner.inspect(|world| {
        let civ = &world.player(PlayerId::new(2).unwrap()).unwrap().civilization;
        assert_eq!(civ.mAvailablePoints, 42);
        assert!(!civ.mNoPointsAdded);
    });
    s.owner.update(|world| {
        assert_eq!(world.take_outputs(), Some(vec![Notice(BlinkCivilization)]));
        world.defeat_guard.configure(true);
    });
    s.execute(action(7, 2)).unwrap();
    assert_eq!(s.owner.update(World::take_outputs), None);
    s.execute(action(8, 0)).unwrap();
    assert_eq!(s.owner.update(World::take_outputs), Some(vec![Notice(SeatOut(2))]));
    s.victory.cinematic = true;
    s.execute(action(7, 0)).unwrap();
    assert_eq!(
        s.owner.update(World::take_outputs).unwrap(),
        [
            Notice(SeatOut(1)),
            Cinematic(AudioLatency(100)),
            Cinematic(HideMessages),
            Cinematic(Letterbox { enabled: false, duration_ms: 3000 }),
            Notice(LocalPlayerOut),
        ]
    );
    s.execute(action(7, 0)).unwrap();
    assert_eq!(s.owner.update(World::take_outputs), None);
}

#[test]
fn visibility_redraws_the_minimap_only_for_the_local_seat() {
    use ee_sim::world::outputs::{Output, ScenarioNotice};
    let mut s = Session::new();
    let visibility = |player, action| EeScenarioEffectFields {
        mType: 2,
        mPlayerAction: action,
        mPlayer: player,
        ..Default::default()
    };
    s.execute(visibility(8, 9)).unwrap();
    s.execute(visibility(7, 9)).unwrap();
    s.owner.inspect(|world| assert!(world.players().all(|(_, p)| p.rts.mSeesAll)));
    s.execute(visibility(7, 10)).unwrap();
    s.owner.inspect(|world| assert!(!world.player(PlayerId::new(1).unwrap()).unwrap().rts.mSeesAll));
    assert_eq!(
        s.owner.update(World::take_outputs).unwrap(),
        [Output::ScenarioNotice(ScenarioNotice::RedrawMinimap), Output::ScenarioNotice(ScenarioNotice::RedrawMinimap),]
    );
}
