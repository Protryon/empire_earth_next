//! Exercise production scenario scheduling without a renderer or game output sink.
use ee_sim::{
    app::options_fields::EeAppOptionsFields,
    ids::PlayerId,
    records::{EeRtsWorldFields, EeWorldFields},
    scenario::{
        entry::{run_offline_round, Offline, Startup},
        lists::ScenarioElementKind::{Effects, Pending},
        manager::EeScenarioTimedEntry,
        round::TRIGGER_INTERVAL,
    },
    units::player_kind::EeUnitsPlayerKindTag,
    world::{
        game_hooks::{GameSession, WorldStore},
        view::{PublishedWorld, WorldRead, WorldRecords},
        Player,
    },
    World,
};

#[derive(Default)]
struct Header {
    rts: EeRtsWorldFields,
    fields: EeWorldFields,
    options: EeAppOptionsFields,
    lobby: EeAppOptionsFields,
}

fn address<T>(record: &T) -> usize {
    std::ptr::from_ref(record).expose_provenance()
}

#[test]
fn pending_and_timed_effects_advance_without_a_game_callback() {
    // Published records remain at stable addresses for the life of the store.
    let mut header = Box::<Header>::default();
    let mut world = World::new();
    let mut human = Box::<Player>::default();
    human.rts.mPlayerID = 1;
    human.rts.mObserverMode = false;
    human.kind.mKind = EeUnitsPlayerKindTag::Human;
    header.rts.mNumPlayers = 2;
    header.rts.mPlayers[1] = std::ptr::from_mut(human.as_mut()).cast();
    world.set_player(PlayerId::new(1).unwrap(), human);

    let store = world.scenario_mut();
    let id = store.new_manager();
    header.fields.mScenarioManager = std::ptr::with_exposed_provenance_mut(id.to_raw() as usize);
    for (list, hour) in [(Pending, 0), (Effects, 12)] {
        let effect = store.new_element(list);
        let fields = &mut store.element_mut(effect).unwrap().as_effect_mut().unwrap().mFields;
        fields.mType = 5;
        fields.mGameAction = 0;
        fields.mDaylightHour = hour;
        store.manager_mut(id).unwrap().lists.list_mut(list).push(effect);
    }
    // This published world has no legacy environment pointer. The pending
    // action targets the simulation manager installed below.
    let weather = store.new_element(Pending);
    let fields = &mut store.element_mut(weather).unwrap().as_effect_mut().unwrap().mFields;
    fields.mType = 5;
    fields.mGameAction = 6;
    fields.mIsOn = false;
    store.manager_mut(id).unwrap().lists.list_mut(Pending).push(weather);
    let manager = store.manager_mut(id).unwrap();
    manager.fields.mB234 = true;
    manager.fields.mIsMovingCamera = true;
    manager.messages.resize(2);
    manager.timed.entries.push(EeScenarioTimedEntry { mTime: 100, ..Default::default() });
    let publication = PublishedWorld {
        records: WorldRecords {
            object: address(header.as_ref()),
            rts: address(&header.rts),
            fields: address(&header.fields),
            game_options: address(&header.options),
            lobby_options: address(&header.lobby),
        },
        clock: world.shared.clock.clone(),
    };
    GameSession::publish(&mut world, publication.clone());
    let owner = WorldStore::new(world);
    let read = WorldRead::from_store(&owner, &publication);
    let view = read.view().unwrap();
    let shared = owner.shared();

    shared.environment.install_manager(1);
    Startup::new(view, &owner, &shared).apply_pending::<Offline>();
    assert_eq!(shared.environment.enabled_manager(), None);
    assert_eq!(view.fields().get().mTimeOfDay, 0.75);
    owner.inspect(|world| {
        let manager = world.scenario().manager(id).unwrap();
        assert!(!manager.fields.mB234);
        assert_eq!(manager.fields.mTriggerTimer, TRIGGER_INTERVAL);
    });

    let tick = || run_offline_round(id, 1, view, &owner, &shared, 1., 0.1);
    tick();
    assert_eq!(view.fields().get().mTimeOfDay, 0.25);
    let first = owner.inspect(|world| {
        let manager = world.scenario().manager(id).unwrap();
        assert_eq!((manager.fields.mTime, manager.fields.mTriggerTimer), (100., 0.));
        assert!(manager.timed.entries.is_empty());
        assert_eq!(manager.messages.items.len(), 1);
        manager.fields.mShowingDialog.unwrap()
    });
    tick();
    owner.update(|world| {
        let manager = world.scenario().manager(id).unwrap();
        assert_eq!(manager.messages.items.len(), 1);
        assert_eq!((manager.fields.mTime, manager.fields.mTriggerTimer), (200., 100.));
        assert!(first.complete(world, id));
    });
    tick();
    owner.inspect(|world| {
        let manager = world.scenario().manager(id).unwrap();
        assert!(manager.messages.items.is_empty());
        assert_ne!(manager.fields.mShowingDialog.unwrap(), first);
        assert_eq!((manager.fields.mTime, manager.fields.mTriggerTimer), (300., 200.));
    });
}
