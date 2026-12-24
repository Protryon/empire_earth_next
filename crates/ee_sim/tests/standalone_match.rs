//! Only fixed definitions belong to the caller for supported off-map units.
//! The archive restores simulation state in a different, unpublished world.
use ee_sim::{
    ids::{PlayerId, SavedUnitId, UnitId},
    scenario::{round::OfflineRound, stream::new_offline_manager},
    units::{
        game_over::OfflineVictory,
        kinds::EE_OBJECT_UNIT,
        tick_driver::offline::{MatchArchive, MatchSections, MatchUnits, Roster, Seat, Server},
    },
    world::{game_hooks::WorldStore, Unit},
    World,
};

fn human() -> PlayerId {
    PlayerId::new(1).unwrap()
}

fn install_unit(world: &mut World) -> UnitId {
    let mut unit = Box::new(Unit::new(false));
    unit.rts.object_kind.value = EE_OBJECT_UNIT;
    unit.rts.unit_id = SavedUnitId::from_parts(human(), 1).raw();
    unit.rts.player = Some(human());
    unit.unit.hit_points = 50;
    let (key, handle) = world.units_mut().insert(unit, false);
    let player = world.player_mut(human()).unwrap();
    player.rts.unit_count = 1;
    player.objects.first_unit = Some(handle);
    player.objects.last_unit = player.objects.first_unit;
    player.buckets[1].first = Some(handle);
    player.buckets[1].count = 1;
    key
}

fn source() -> (WorldStore, Server, OfflineRound) {
    let mut world = World::new();
    let mut seat = Seat::human(human());
    seat.next_unit = 77;
    seat.saved.resource_caps[3] = 712;
    Roster { seats: vec![seat], teams: vec![vec![human()]] }.install(&mut world).unwrap();
    let key = install_unit(&mut world);
    world.units_mut().get_mut(key).unwrap().unit.hit_points = 37;
    world.set_standalone_rate(4, 1.);
    world.install_legacy_physics(ee_sim::units::physics_save::EeUnitsPhysicsSaved {
        current_tick: 17,
        num_ticks_done: 16,
        ticks_to_process: 1,
        ..world.saved_physics()
    });
    world.restore_gameplay_seed(741);
    world.start_offline_projectiles();
    let manager = new_offline_manager(world.scenario_mut());
    let round = OfflineRound {
        victory: OfflineVictory {
            manager,
            enabled: false,
            cinematic: false,
            scenario: true,
            local: Some(human()),
            wonders: 0,
        },
        difficulty: 4,
        speed: 1.,
        time_of_day: 0.25,
    };
    let mut server = Server { time_of_day: round.time_of_day, yaw: 0.75, ..Default::default() };
    server.cursor.selection[1] = 9;
    drop(world.take_outputs());
    (WorldStore::new(world), server, round)
}

#[test]
fn restored_sections_rebind_before_turn_and_scenario_replay() {
    let (source, server, round) = source();
    source.update(|world| {
        let fields = &mut world.player_mut(human()).unwrap().fields;
        fields.tribute_fee = 0.25;
        fields.population_limit_bonus = 12;
    });
    let sections = MatchSections { terrain: false, units: MatchUnits::Player(human()), round: Some(&round), ai: false };
    let bytes = MatchArchive::save(&source, &server, sections).unwrap();
    let archive = MatchArchive::decode(&bytes).unwrap();
    assert!(archive.ai.is_none() && archive.terrain.is_none());
    let units = archive.units.as_ref().unwrap();
    assert_eq!(units.player(), Some(human()));
    let mut world = World::new();
    archive.roster.install(&mut world).unwrap();
    assert_eq!(world.player(human()).unwrap().saved.resource_caps[3], 712);
    assert!(units.restore(&mut world).is_err());
    units.install(&mut world).unwrap();
    assert!(units.install(&mut world).is_err());
    let seat = world.player(human()).unwrap();
    assert_eq!(seat.rts.unit_count, 1);
    assert_eq!(seat.rts.next_unique_id, 77);
    let unit = world.units().get_by_handle(seat.objects.first_unit).unwrap();
    assert_eq!(unit.unit.hit_points, 37);
    assert_eq!(unit.rts.unit_id, SavedUnitId::from_parts(human(), 1).raw());
    units.restore(&mut world).unwrap();
    let destination = WorldStore::new(world);
    // Installing a tech tree must not apply the saved bonus twice.
    destination.update(|world| {
        let fields = &mut world.player_mut(human()).unwrap().fields;
        assert_eq!(fields.tribute_fee, 0.25);
        assert_eq!(fields.population_limit_bonus, 12);
        fields.population_limit_bonus += 12;
    });
    let seed = destination.inspect(|world| world.gameplay_seed());
    assert_eq!(archive.restore_turn(&destination, None).err(), Some("restore the roster before the server turn"));
    assert_eq!(destination.inspect(|world| world.gameplay_seed()), seed);
    destination.update(|world| world.player_mut(human()).unwrap().fields.population_limit_bonus = 12);
    let resumed = archive.restore_turn(&destination, None).unwrap();
    let scenario = destination.update(|world| {
        let existing = new_offline_manager(world.scenario_mut());
        let restored = archive.restore_round(world).unwrap().unwrap();
        assert_ne!(existing, restored.victory.manager);
        restored
    });
    assert_eq!(resumed.cursor.selection[1], 9);
    assert_eq!(destination.inspect(|world| world.gameplay_seed()), 741);
    assert_eq!(destination.inspect(|world| world.saved_physics()).ticks_to_process, 1);
    let sections =
        MatchSections { terrain: false, units: MatchUnits::Player(human()), round: Some(&scenario), ai: false };
    assert_eq!(MatchArchive::save(&destination, &resumed, sections).unwrap(), bytes);
}

#[test]
fn optional_sections_are_explicit_and_failed_capture_cannot_drop_a_requested_part() {
    let (source, server, _) = source();
    let save =
        |units, ai| MatchArchive::save(&source, &server, MatchSections { terrain: false, units, round: None, ai });
    assert!(save(MatchUnits::Player(PlayerId::new(2).unwrap()), false).is_err());
    assert!(save(MatchUnits::All, true).is_err());
    let complete = save(MatchUnits::All, false).unwrap();
    let full = MatchArchive::decode(&complete).unwrap();
    assert!(full.units.unwrap().player().is_none());
    let bytes = save(MatchUnits::External, false).unwrap();
    let archive = MatchArchive::decode(&bytes).unwrap();
    assert!(archive.units.is_none() && archive.ai.is_none());
    assert!(archive.restore_round(&mut World::new()).unwrap().is_none());
}

#[test]
fn truncated_misplaced_and_mismatched_sections_are_rejected() {
    let (source, server, round) = source();
    let sections = MatchSections { terrain: false, units: MatchUnits::Player(human()), round: Some(&round), ai: false };
    let bytes = MatchArchive::save(&source, &server, sections).unwrap();
    for end in 0..bytes.len() {
        assert!(MatchArchive::decode(&bytes[..end]).is_err());
    }
    let mut bad = bytes.clone();
    bad.push(0);
    assert!(MatchArchive::decode(&bad).is_err());
    bad.clone_from(&bytes);
    bad[5..9].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(MatchArchive::decode(&bad).is_err());
    let two = PlayerId::new(2).unwrap();
    let mut other_seat = Seat::human(two);
    other_seat.next_unit = 77;
    let other = Roster { seats: vec![other_seat], teams: vec![vec![two]] }.encode().unwrap();
    bad.clone_from(&bytes);
    assert_eq!(u32::from_le_bytes(bytes[5..9].try_into().unwrap()) as usize, other.len());
    bad[9..9 + other.len()].copy_from_slice(&other);
    assert_eq!(MatchArchive::decode(&bad).err(), Some("ordinary unit seat missing from roster"));
    for section in [b"EEMA", b"EERS", b"EEU1", b"EETR", b"EERN"] {
        bad.clone_from(&bytes);
        let start = bytes.windows(4).position(|p| p == section).unwrap();
        bad[start] = 0;
        assert!(MatchArchive::decode(&bad).is_err());
    }
}

#[test]
fn idle_units_install_only_after_the_entire_roster_and_upgrade_table_validate() {
    use ee_sim::{
        ids::ClassId,
        units::tick_driver::offline::UnitArchive,
        world::{UnitClass, UnitClassUpgrade},
    };
    let class_id = ClassId::new(4);
    let setup = |world: &mut World| {
        let mut seat = Seat::human(human());
        seat.next_unit = 150;
        Roster { seats: vec![seat], teams: Vec::new() }.install(world).unwrap();
        let mut class = UnitClass::new();
        class.fields.is_complex = 1;
        class.fields.unit_type = ClassId::new(7);
        world.unit_classes_mut().insert(class_id, class);
    };
    let upgrade = |world: &mut World, hp| {
        let mut stats = UnitClassUpgrade::new(Some(class_id));
        stats.fields.max_hit_points = hp;
        let handle = world.register_upgrade(stats);
        let slots = &mut world.player_mut(human()).unwrap().objects.upgrades;
        slots.resize(8, None);
        slots[7] = Some(handle);
        Some(handle)
    };
    let mut source = World::new();
    setup(&mut source);
    let stats = upgrade(&mut source, 100);
    // Two IDs in the same bucket. List order is the reverse of saved-ID order.
    let head = install_unit(&mut source);
    let first = source.units_mut().get_mut(head).unwrap();
    first.rts.unit_id = SavedUnitId::from_parts(human(), 129).raw();
    let id = SavedUnitId::from_parts(human(), 1);
    let mut unit = Box::new(Unit::new(true));
    unit.rts.object_kind.value = ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    unit.rts.unit_id = id.raw();
    unit.rts.player = Some(human());
    unit.rts.previous = Some(head);
    unit.unit.unit_class = Some(class_id);
    unit.unit.stats = stats;
    unit.unit.hit_points = 78;
    unit.complex.reload_timer = 43;
    let (tail, handle) = source.units_mut().insert(unit, false);
    source.units_mut().get_mut(tail).unwrap().unit.complex_unit = Some(tail);
    source.units_mut().get_mut(head).unwrap().rts.next = Some(tail);
    source.units_mut().register_saved_id(id, tail);
    let seat = source.player_mut(human()).unwrap();
    seat.rts.unit_count = 2;
    seat.buckets[1].count = 2;
    seat.objects.last_unit = Some(handle);
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    let archive = UnitArchive::decode(&bytes).unwrap();
    let mut target = World::new();
    setup(&mut target);
    assert!(archive.install(&mut target).is_err());
    let _ = upgrade(&mut target, 99);
    assert!(archive.install(&mut target).is_err());
    assert!(target.units().is_empty());
    assert_eq!(target.player(human()).unwrap().rts.unit_count, 0);
    let stats = upgrade(&mut target, 100);
    archive.install(&mut target).unwrap();
    let player = target.player(human()).unwrap();
    assert_eq!(player.rts.unit_count, 2);
    assert_eq!(player.rts.next_unique_id, 150);
    assert_eq!(player.buckets[1].count, 2);
    let root = target.units().id_by_saved(id).unwrap();
    let unit = target.units().get(root).unwrap();
    assert_eq!(unit.unit.stats, stats);
    assert_eq!(unit.unit.complex_unit, Some(root));
    assert_eq!(unit.complex.reload_timer, 43);
    assert_eq!(unit.unit.hit_points, 78);
    assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
}

#[test]
fn legacy_rosters_start_at_zero_and_invalid_unit_cursors_are_rejected() {
    let mut roster = Roster { seats: vec![Seat::human(human())], teams: Vec::new() };
    let bytes = roster.encode().unwrap();
    assert!(bytes.starts_with(b"EERS\x01"));
    assert_eq!(Roster::decode(&bytes).unwrap().seats[0].next_unit, 0);
    roster.seats[0].next_unit = 0x100_0000;
    assert!(roster.encode().is_err());
}

#[test]
fn requested_terrain_cannot_be_omitted_on_a_mapless_match() {
    let (source, server, _) = source();
    let sections = MatchSections { units: MatchUnits::All, round: None, ai: false, terrain: true };
    assert!(MatchArchive::save(&source, &server, sections).is_err());
}

#[test]
fn a_matching_off_map_seat_requires_its_saved_ledger_and_units_before_time_advances() {
    let (source, server, _) = source();
    let sections = MatchSections { terrain: false, units: MatchUnits::Player(human()), round: None, ai: false };
    let bytes = MatchArchive::save(&source, &server, sections).unwrap();
    let archive = MatchArchive::decode(&bytes).unwrap();
    let target = WorldStore::default();
    target.update(|world| world.restore_gameplay_seed(91));
    let before = target.inspect(|world| world.saved_physics());
    let reject = || {
        assert!(archive.restore_turn(&target, None).is_err());
        assert_eq!(target.inspect(|world| world.saved_physics()), before);
        assert_eq!(target.inspect(|world| world.gameplay_seed()), 91);
    };
    reject();
    target.update(|world| archive.roster.install(world).unwrap());
    reject();
    let key = target.update(install_unit);
    reject();
    target.update(|world| {
        world.units_mut().get_mut(key).unwrap().unit.hit_points = 37;
        world.player_mut(human()).unwrap().saved.resource_caps[3] -= 1;
    });
    reject();
    target.update(|world| world.player_mut(human()).unwrap().saved.resource_caps[3] += 1);
    archive.restore_turn(&target, None).unwrap();
    assert_eq!(target.inspect(|world| world.gameplay_seed()), 741);
}

#[test]
fn resume_recreates_the_scenario_after_binding_the_turn_without_a_script_controller() {
    let (source, server, round) = source();
    let sections = || MatchSections { terrain: false, units: MatchUnits::All, round: Some(&round), ai: false };
    let bytes = MatchArchive::save(&source, &server, sections()).unwrap();
    let saved = MatchArchive::decode(&bytes).unwrap();
    let target = WorldStore::default();
    target.update(|world| {
        saved.roster.install(world).unwrap();
        saved.units.as_ref().unwrap().install(world).unwrap();
    });
    let (server, restored) = saved.resume(&target, None, None).unwrap();
    let restored = restored.unwrap();
    assert_eq!(restored.victory.local, Some(human()));
    assert_eq!(restored.difficulty, 4);
    assert_eq!(server.cursor.selection[1], 9);
    let sections = MatchSections { round: Some(&restored), ..sections() };
    assert_eq!(MatchArchive::save(&target, &server, sections).unwrap(), bytes);
}

#[test]
fn queued_improvements_resume_only_after_binding_the_correct_upgrade_classes() {
    use ee_sim::game_ids::EEImprovementKind::{kImprovementAttack, kImprovementHitPoints};
    use ee_sim::{ids::ClassId, world::UnitClassUpgrade};
    let orders = vec![kImprovementHitPoints, kImprovementAttack, kImprovementHitPoints];
    let bind = |world: &mut World, class| {
        let handle = world.register_upgrade(UnitClassUpgrade::new(Some(ClassId::new(class))));
        world.player_mut(human()).unwrap().objects.upgrades.push(Some(handle));
    };
    let (source, server, _) = source();
    source.update(|world| {
        bind(world, 0);
        bind(world, 1);
        let queue = &mut world.player_mut(human()).unwrap().fields.queued;
        queue.map.insert(ClassId::new(0), (0., vec![]));
        queue.map.insert(ClassId::new(1), (12.5, orders.clone()));
    });
    let sections = || MatchSections { terrain: false, units: MatchUnits::Player(human()), round: None, ai: false };
    let bytes = MatchArchive::save(&source, &server, sections()).unwrap();
    let archive = MatchArchive::decode(&bytes).unwrap();
    let mut world = World::new();
    archive.roster.install(&mut world).unwrap();
    archive.units.as_ref().unwrap().install(&mut world).unwrap();
    let queue = &world.player(human()).unwrap().fields.queued;
    assert_eq!(queue.map[&ClassId::new(0)], (0., vec![]));
    assert_eq!(queue.map[&ClassId::new(1)], (12.5, orders));
    let target = WorldStore::new(world);
    let clock = target.inspect(|world| world.saved_physics());
    let reject = || {
        assert_eq!(archive.restore_turn(&target, None).err(), Some("missing improvement class"));
        assert_eq!(target.inspect(|world| world.saved_physics()), clock);
    };
    reject();
    target.update(|world| {
        bind(world, 0);
        bind(world, 0);
    });
    reject();
    target.update(|world| {
        world.player_mut(human()).unwrap().objects.upgrades.pop();
        bind(world, 1);
    });
    let restored = archive.restore_turn(&target, None).unwrap();
    assert_eq!(MatchArchive::save(&target, &restored, sections()).unwrap(), bytes);
}

#[test]
fn match_rules_preserve_native_limits_without_recounting_or_overwriting_the_ledger() {
    use ee_sim::{app::options_fields::EeAppOptionsFields, units::player_econ::PopulationRules};
    let (source, server, _) = source();
    let options = EeAppOptionsFields {
        game_speed: 3,
        load_type: 2,
        map_size: 4,
        epoch_start: 15,
        epoch_end: 14,
        variant: 2,
        resources: 4,
        unit_limit: 1201,
        wonders_for_victory: 5,
        difficulty: 2,
        campaign_checksum: 0xfedc_1234,
        victory: true,
        lock_teams: false,
        lock_speed: true,
        lock_difficulty: true,
        reveal_map: false,
        cheat_codes: true,
        record_games: false,
        allow_custom_civs: true,
        b407: true,
        is_multiplayer: false,
        is_scenario_game: false,
    };
    let population = PopulationRules { player_limit: 600, deathmatch: true, lobby_difficulty: 2, wonders_to_win: 5 };
    source.update(|world| {
        world.standalone_options = Some(options);
        world.population_rules = Some(population);
        let seat = world.player_mut(human()).unwrap();
        seat.saved.pop_limit = 42;
        seat.saved.population_count = 73;
        seat.fields.population_limit_bonus = 12;
    });
    let sections = || MatchSections { terrain: false, units: MatchUnits::All, round: None, ai: false };
    let bytes = MatchArchive::save(&source, &server, sections()).unwrap();
    assert!(bytes.starts_with(b"EEMA\x03"));
    let archive = MatchArchive::decode(&bytes).unwrap();
    let target = WorldStore::default();
    target.update(|world| {
        archive.roster.install(world).unwrap();
        archive.units.as_ref().unwrap().install(world).unwrap();
    });
    let resumed = archive.restore_turn(&target, None).unwrap();
    target.inspect(|world| {
        assert_eq!(world.standalone_options, Some(options));
        assert_eq!(world.population_rules, Some(population));
        let player = world.player(human()).unwrap();
        assert_eq!((player.saved.pop_limit, player.saved.population_count), (42, 73));
        assert_eq!(world.population_rules.unwrap().limit_for(player), 612);
    });
    assert_eq!(MatchArchive::save(&target, &resumed, sections()).unwrap(), bytes);

    // One flags byte, eleven numeric options, ten booleans and thirteen population bytes.
    let start = bytes.len() - 68;
    // An older checkpoint has the same options and population payload, with no lock bit.
    assert_eq!(bytes[start], 3 | 8);
    let mut unlocked = bytes.clone();
    unlocked[start] = 3;
    let mut world = World::new();
    MatchArchive::decode(&unlocked).unwrap().install_rules(&mut world);
    assert_eq!(world.standalone_options, Some(EeAppOptionsFields { lock_difficulty: false, ..options }));

    for end in start..bytes.len() {
        assert!(MatchArchive::decode(&bytes[..end]).is_err());
    }
    for (offset, value) in [(0, 0), (0, 7), (0, 8), (0, 0x80), (45, 2), (54, 2), (59, 2), (32, 0xff), (58, 0xff)] {
        let mut bad = bytes.clone();
        bad[start + offset] = value;
        assert!(MatchArchive::decode(&bad).is_err());
    }
    let mut trailing = bytes;
    trailing[start - 4..start].copy_from_slice(&69u32.to_le_bytes());
    trailing.push(0);
    assert!(MatchArchive::decode(&trailing).is_err());
}

#[test]
fn variant_only_matches_retain_their_selection_and_old_matches_leave_inputs_to_the_caller() {
    use ee_sim::world::view::game_variant_id;
    let (source, server, _) = source();
    let sections = || MatchSections { terrain: false, units: MatchUnits::External, round: None, ai: false };
    let legacy = MatchArchive::save(&source, &server, sections()).unwrap();
    assert!(legacy.starts_with(b"EEMA\x01"));
    let mut world = World::new();
    world.set_game_variant(3);
    MatchArchive::decode(&legacy).unwrap().install_rules(&mut world);
    assert_eq!(game_variant_id(&world), 3);

    source.update(|world| world.set_game_variant(2));
    let mut bytes = MatchArchive::save(&source, &server, sections()).unwrap();
    MatchArchive::decode(&bytes).unwrap().install_rules(&mut world);
    assert_eq!(game_variant_id(&world), 2);
    assert_eq!(world.standalone_options, None);
    assert_eq!(world.population_rules, None);
    let end = bytes.len();
    bytes[end - 4..].fill(0);
    assert!(MatchArchive::decode(&bytes).is_err());
}

#[test]
fn per_seat_progress_requires_all_units_and_an_intact_envelope() {
    let (store, server, _) = source();
    let sections = |units| MatchSections { terrain: false, units, round: None, ai: false };
    for scope in [MatchUnits::Player(human()), MatchUnits::External, MatchUnits::Roster] {
        assert!(MatchArchive::save_with_progress(&store, &server, sections(scope)).is_err());
    }
    let bytes = MatchArchive::save_with_progress(&store, &server, sections(MatchUnits::All)).unwrap();
    assert!(bytes.starts_with(b"EEMA\x04"));
    for end in bytes.len() - 12..bytes.len() {
        assert!(MatchArchive::decode(&bytes[..end]).is_err());
    }
    let mut trailing = bytes.clone();
    trailing.push(0);
    assert!(MatchArchive::decode(&trailing).is_err());
    let archive = MatchArchive::decode(&bytes).unwrap();
    let mut world = World::new();
    archive.roster.install(&mut world).unwrap();
    archive.install_rules(&mut world);
    archive.install_progress(&mut world).unwrap();
    archive.units.as_ref().unwrap().install(&mut world).unwrap();
    let dest = WorldStore::new(world);
    let resumed = archive.restore_turn(&dest, None).unwrap();
    assert_eq!(MatchArchive::save_with_progress(&dest, &resumed, sections(MatchUnits::All)).unwrap(), bytes);
}
