//! Exercise accepted cheat actions without the application or a published roster.
use ee_sim::app::cheats::CheatAction;
use ee_sim::ids::{PlayerId, StatsHandle};
use ee_sim::units::player_objects::UnitPtrHandle;
use ee_sim::world::game_hooks::WorldStore;
use ee_sim::world::{Player, Unit, UnitClassUpgrade};

#[test]
fn repairs_follow_the_players_chain_and_skip_dead_units() {
    let store = WorldStore::default();
    let (first, dead, last) = store.update(|w| {
        let mut stats = UnitClassUpgrade::new(None);
        stats.fields.mMaxHitPoints = 47;
        stats.fields.mPower = 31;
        stats.fields.mFlightTime = 22;
        let stats = StatsHandle::from_u64(w.register_upgrade(stats));
        let mut add = |hp, regen, next| {
            let mut u = Box::new(Unit::new(true));
            u.unit.mStats = stats;
            u.unit.mHitPoints = hp;
            u.rts.mNext = next;
            u.complex.mPowerRegenTimer = regen;
            u.complex.mPower = 7;
            u.complex.mFlightTime = 0;
            u.complex.mIsCommandable = false;
            let (id, handle) = w.units_mut().insert(u, false);
            w.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
            (id, handle)
        };
        let (last, _) = add(5, 0, None);
        let (dead, _) = add(0, 1, Some(last));
        let (first, handle) = add(1, 1, Some(dead));
        let mut player = Box::new(Player::new());
        player.objects.mFirstUnit = UnitPtrHandle::from_raw(handle as usize);
        w.set_player(PlayerId::new(1).unwrap(), player);
        (first, dead, last)
    });
    for action in [CheatAction::Refuel, CheatAction::RestorePower, CheatAction::Heal] {
        assert_eq!(store.update(|sim_world| action.apply(&store, 1, sim_world)), None);
    }
    store.inspect(|w| {
        let state = |id| {
            let u = w.units().get(id).unwrap();
            (u.unit.mHitPoints, u.complex.mPower, u.complex.mFlightTime, u.complex.mIsCommandable)
        };
        assert_eq!(state(first), (47, 31, 22, false));
        assert_eq!(state(dead), (0, 7, 0, false));
        assert_eq!(state(last), (47, 7, 22, false));
    });
}

#[test]
fn accepted_resources_and_build_mode_are_local_to_one_simulation() {
    let slot = PlayerId::new(2).unwrap();
    let store = WorldStore::default();
    let other = WorldStore::default();
    for session in [&store, &other] {
        session.update(|world| {
            world.set_player(slot, Box::new(Player::new()));
        });
    }
    let state = |session: &WorldStore| {
        session.inspect(|w| {
            let p = w.player(slot).unwrap();
            (p.saved.mResourceCaps[3], p.fields.mInstantBuild)
        })
    };
    assert_eq!(store.update(|sim_world| CheatAction::ToggleInstantBuild.apply(&store, 2, sim_world)), None);
    assert_eq!(store.update(|sim_world| CheatAction::AddResource(3, 1000).apply(&store, 2, sim_world)), None);
    assert_eq!(state(&store), (1000, true));
    assert_eq!(state(&other), (0, false));
    assert_eq!(store.update(|sim_world| CheatAction::ClearResource(3).apply(&store, 2, sim_world)), None);
    assert_eq!(store.update(|sim_world| CheatAction::ToggleInstantBuild.apply(&store, 2, sim_world)), None);
    assert_eq!(state(&store), (0, false));
}

#[test]
fn research_clears_queues_only_for_present_classes_even_without_an_upgrade() {
    use ee_sim::ids::ClassId;
    use ee_sim::world::UnitClass;

    let store = WorldStore::default();
    let id = PlayerId::new(1).unwrap();
    store.update(|world| {
        let mut player = Box::new(Player::new());
        for ty in 2..=4 {
            player.fields.mQueued.entry(ty).1.push(7);
        }
        world.unit_classes_mut().insert(ClassId::new(2), UnitClass::new());
        world.unit_classes_mut().insert(ClassId::new(4), UnitClass::new());
        world.set_player(id, player);
    });
    assert_eq!(store.update(|sim_world| CheatAction::ResearchAll.apply(&store, 1, sim_world)), None);
    store.inspect(|world| {
        let queue = &world.player(id).unwrap().fields.mQueued;
        assert_eq!(queue.first_improvement(2), 0x10);
        assert_eq!(queue.first_improvement(3), 7);
        assert_eq!(queue.first_improvement(4), 0x10);
    });
}

#[test]
fn admitted_cheats_require_permission_and_a_live_non_gaia_sender() {
    use ee_sim::app::cheats::CheatOutput;
    use ee_sim::netmsg::bodies::AcceptedCheat;

    let store = WorldStore::default();
    let slot = PlayerId::new(3).unwrap();
    let command =
        |code, enabled| store.inspect(|world| AcceptedCheat { slot: 5, code, parameter: 0 }.resolve(world, enabled));
    store.update(|world| {
        let mut gaia = Box::new(Player::new());
        gaia.rts.mSlot = 5;
        world.set_player(PlayerId::new(0).unwrap(), gaia);
    });
    assert!(command(0xb, true).is_none());
    store.update(|world| {
        let mut player = Box::new(Player::new());
        player.rts.mSlot = 5;
        world.set_player(slot, player);
    });
    assert!(command(0xb, false).is_none());
    assert!(command(0x17, false).is_none());
    let mut grant = command(0xb, true).unwrap();
    assert_eq!(store.update(|sim_world| grant.advance(&store, sim_world)), None);
    assert_eq!(store.update(|sim_world| grant.advance(&store, sim_world)), None);
    store.inspect(|world| {
        assert_eq!(world.player(slot).unwrap().saved.mResourceCaps[2..], [100000; 5]);
        assert_eq!(world.player(PlayerId::new(0).unwrap()).unwrap().saved.mResourceCaps[2..], [0; 5]);
    });
    let mut list = command(0x17, true).unwrap();
    assert_eq!(store.update(|sim_world| list.advance(&store, sim_world)), Some(CheatOutput::List));
    assert_eq!(store.update(|sim_world| list.advance(&store, sim_world)), None);
}
