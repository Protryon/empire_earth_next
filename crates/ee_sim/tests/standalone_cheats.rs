//! Exercise accepted cheat actions without the application or a published roster.
use ee_sim::app::cheats::CheatAction;
use ee_sim::game_ids::ResourceType;
use ee_sim::ids::PlayerId;
use ee_sim::world::game_hooks::WorldStore;
use ee_sim::world::{Player, Unit, UnitClassUpgrade};

#[test]
fn repairs_follow_the_players_chain_and_skip_dead_units() {
    let store = WorldStore::default();
    let slot = PlayerId::new(1).unwrap();
    let (first, dead, last) = store.update(|w| {
        let mut stats = UnitClassUpgrade::new(None);
        stats.fields.max_hit_points = 47;
        stats.fields.power = 31;
        stats.fields.flight_time = 22;
        let stats = Some(w.register_upgrade(stats));
        let mut add = |hp, regen, next| {
            let mut u = Box::new(Unit::new(true));
            u.unit.stats = stats;
            u.unit.hit_points = hp;
            u.rts.next = next;
            u.complex.power_regen_timer = regen;
            u.complex.power = 7;
            u.complex.flight_time = 0;
            u.complex.is_commandable = false;
            let (id, handle) = w.units_mut().insert(u, false);
            w.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);
            (id, handle)
        };
        let (last, _) = add(5, 0, None);
        let (dead, _) = add(0, 1, Some(last));
        let (first, handle) = add(1, 1, Some(dead));
        let mut player = Box::new(Player::new());
        player.objects.first_unit = Some(handle);
        w.set_player(slot, player);
        (first, dead, last)
    });
    for action in [CheatAction::Refuel, CheatAction::RestorePower, CheatAction::Heal] {
        assert_eq!(store.update(|sim_world| action.apply(&store, slot, sim_world)), None);
    }
    store.inspect(|w| {
        let state = |id| {
            let u = w.units().get(id).unwrap();
            (u.unit.hit_points, u.complex.power, u.complex.flight_time, u.complex.is_commandable)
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
            (p.saved.resource_caps[3], p.fields.instant_build)
        })
    };
    assert_eq!(store.update(|sim_world| CheatAction::ToggleInstantBuild.apply(&store, slot, sim_world)), None);
    assert_eq!(
        store.update(|sim_world| CheatAction::AddResource(ResourceType::WOOD, 1000).apply(&store, slot, sim_world)),
        None
    );
    assert_eq!(state(&store), (1000, true));
    assert_eq!(state(&other), (0, false));
    assert_eq!(
        store.update(|sim_world| CheatAction::ClearResource(ResourceType::WOOD).apply(&store, slot, sim_world)),
        None
    );
    assert_eq!(store.update(|sim_world| CheatAction::ToggleInstantBuild.apply(&store, slot, sim_world)), None);
    assert_eq!(state(&store), (0, false));
}

#[test]
fn research_clears_queues_only_for_present_classes_even_without_an_upgrade() {
    use ee_sim::game_ids::EEImprovementKind::kImprovementShockArmor;
    use ee_sim::ids::ClassId;
    use ee_sim::world::UnitClass;

    let store = WorldStore::default();
    let id = PlayerId::new(1).unwrap();
    store.update(|world| {
        let mut player = Box::new(Player::new());
        for ty in 2..=4 {
            player.fields.queued.entry(ClassId::new(ty)).1.push(kImprovementShockArmor);
        }
        world.unit_classes_mut().insert(ClassId::new(2), UnitClass::new());
        world.unit_classes_mut().insert(ClassId::new(4), UnitClass::new());
        world.set_player(id, player);
    });
    assert_eq!(store.update(|sim_world| CheatAction::ResearchAll.apply(&store, id, sim_world)), None);
    store.inspect(|world| {
        let queue = &world.player(id).unwrap().fields.queued;
        assert_eq!(queue.first_improvement(ClassId::new(2)), None);
        assert_eq!(queue.first_improvement(ClassId::new(3)), Some(kImprovementShockArmor));
        assert_eq!(queue.first_improvement(ClassId::new(4)), None);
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
        gaia.rts.slot = 5;
        world.set_player(PlayerId::new(0).unwrap(), gaia);
    });
    assert!(command(0xb, true).is_none());
    store.update(|world| {
        let mut player = Box::new(Player::new());
        player.rts.slot = 5;
        world.set_player(slot, player);
    });
    assert!(command(0xb, false).is_none());
    assert!(command(0x17, false).is_none());
    let mut grant = command(0xb, true).unwrap();
    assert_eq!(store.update(|sim_world| grant.advance(&store, sim_world)), None);
    assert_eq!(store.update(|sim_world| grant.advance(&store, sim_world)), None);
    store.inspect(|world| {
        assert_eq!(world.player(slot).unwrap().saved.resource_caps[2..], [100000; 5]);
        assert_eq!(world.player(PlayerId::new(0).unwrap()).unwrap().saved.resource_caps[2..], [0; 5]);
    });
    let mut list = command(0x17, true).unwrap();
    assert_eq!(store.update(|sim_world| list.advance(&store, sim_world)), Some(CheatOutput::List));
    assert_eq!(store.update(|sim_world| list.advance(&store, sim_world)), None);
}
