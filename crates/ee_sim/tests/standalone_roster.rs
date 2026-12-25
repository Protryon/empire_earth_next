//! Player setup and replay with no published header, renderer or network session.
use ee_sim::units::player_stats::Statistic;
use ee_sim::{
    app::teams_ffi,
    ids::PlayerId,
    message_ids::GameMessageKind,
    netmsg::{
        bodies::{AcceptedCommand, Record},
        records::{record_member, EE_NETMSG_RECORD_BYTES},
    },
    units::tick_driver::offline::{ComputerSeat, Roster, Seat},
    world::{Player, WorldView},
    World,
};

fn seat_id(number: u32) -> ee_sim::ids::PlayerId {
    ee_sim::ids::PlayerId::from_index(number as usize).unwrap()
}

fn id(n: u8) -> PlayerId {
    PlayerId::new(n).unwrap()
}

fn scenario() -> Roster {
    let mut human = Seat::human(id(1));
    human.slot = 7;
    human.heals_units = true;
    human.saved.resource_caps[2] = 24;
    human.saved.end_of_game_count = 1;
    human.saved.heal_timer = 10000.;
    human.saved.high_ground_bonus = 1.25;
    human.saved.enemies[2] = 1;
    human.saved.send_chat_message[2] = true;
    let mut opponent = Seat::computer(
        id(2),
        ComputerSeat { difficulty: 2, active: true, started: true, population_cap: 31, next_population_time: i32::MAX },
    );
    opponent.slot = 5;
    opponent.saved.end_of_game_count = 1;
    opponent.saved.enemies[1] = 1;
    opponent.saved.resource_caps[5] = 1_000_000;
    opponent.saved.resource_trade[0] = -3;
    opponent.saved.scenario_variables[9] = u32::MAX;
    Roster { seats: vec![human, opponent], teams: vec![vec![id(2)], vec![id(1)]] }
}

fn credit(world: &mut World) {
    let kind = GameMessageKind::AddRemoveResources;
    let mut fields = [0; EE_NETMSG_RECORD_BYTES];
    let mut record = Record::new(kind, &mut fields);
    record.set_u32(1, 17);
    record.set_i32(2, 1);
    record.set_i32(3, 3);
    fields[record_member(kind, 4).unwrap().offset] = 1;
    // The credit gives back what a tribute form took.
    world.player_mut(id(1)).unwrap().fields.tribute_held[1] = 17;
    AcceptedCommand::decode(7, kind, &mut fields).unwrap().apply_in(world);
}

#[test]
fn restored_roster_rebinds_controllers_and_replays_stock_edits_independently() {
    let roster = scenario();
    let mut live = World::new();
    roster.install(&mut live).unwrap();
    assert!(WorldView::from_world(&live).is_none());
    assert_eq!(Roster::capture(&live).unwrap(), roster);
    credit(&mut live);
    let bytes = Roster::capture(&live).unwrap().encode().unwrap();
    let mut restored = World::new();
    // Otherwise both worlds number their players alike.
    restored.skip_handles(9);
    Roster::decode(&bytes).unwrap().install(&mut restored).unwrap();
    assert_eq!(Roster::capture(&restored).unwrap().encode().unwrap(), bytes);
    assert_ne!(live.player_key(id(2)), restored.player_key(id(2)));
    for world in [&live, &restored] {
        assert_eq!(teams_ffi::players_in(world, 0), [seat_id(2)]);
        assert_eq!(teams_ffi::players_in(world, 1), [seat_id(1)]);
        let human = world.player(id(1)).unwrap();
        assert_eq!(human.objects.human_player, human.key());
        assert_eq!(human.rts.slot, 7);
        assert_eq!(human.saved.resource_caps[3], 17);
        let ai = world.player(id(2)).unwrap();
        assert_eq!(ai.objects.computer_player, ai.key());
        let cp = ai.computer().unwrap();
        assert_eq!(cp.objects.placement.as_ref().unwrap().player, ai.handle());
        assert!(cp.fields.lists.is_some());
        for player in [human, ai] {
            assert!(player.lists.is_some() && player.group_lists.is_some());
            assert!(player.objects.active_group.is_some());
            assert!(player.objects.selected_group.is_some());
        }
    }
    credit(&mut restored);
    assert_eq!(live.player(id(1)).unwrap().saved.resource_caps[3], 17);
    credit(&mut live);
    assert_eq!(Roster::capture(&live).unwrap(), Roster::capture(&restored).unwrap());
}

#[test]
fn staged_unit_loader_keeps_its_human_allocation_groups_and_tree() {
    let mut world = World::new();
    let mut player = Box::new(Player::new());
    player.rts.player_id = PlayerId::new(1).unwrap();
    let tree = world.tech_mut().new_tree();
    player.objects.technologies = Some(tree);
    let handle = world.name_player(&mut player);
    world.set_player(id(1), player);
    world.initialize_player_groups(id(1));
    let group = world.player(id(1)).unwrap().objects.active_group;
    let roster = scenario();
    assert!(roster.install(&mut world).is_err());
    assert!(roster.install_with_human(&mut world, id(2)).is_err());
    assert!(world.player(id(2)).is_none());
    roster.install_with_human(&mut world, id(1)).unwrap();
    let player = world.player(id(1)).unwrap();
    assert_eq!(player.handle(), handle);
    assert_eq!(player.objects.active_group, group);
    assert_eq!(player.objects.technologies, Some(tree));
    assert_eq!(Roster::capture(&world).unwrap(), roster);
}

#[test]
fn invalid_inputs_leave_the_destination_empty() {
    for change in 0..6 {
        let mut invalid = scenario();
        match change {
            0 => invalid.seats[1].slot = 7,
            1 => invalid.seats[1].slot = 0xfd,
            2 => invalid.seats[1].id = id(1),
            3 => invalid.teams[1].push(id(3)),
            4 => invalid.teams[0].push(id(2)),
            _ => invalid.seats[1].saved.heal_timer = f32::NAN,
        }
        let mut world = World::new();
        assert!(invalid.install(&mut world).is_err());
        assert!(invalid.encode().is_err());
        assert_eq!(world.players().count(), 0);
        assert_eq!(teams_ffi::count_in(&world), 0);
    }
}

#[test]
fn malformed_or_truncated_rosters_are_rejected() {
    let bytes = scenario().encode().unwrap();
    for len in 0..bytes.len() {
        assert!(Roster::decode(&bytes[..len]).is_err());
    }
    for (index, value) in [(4, 0), (5, 0xff), (6, 17), (7, 0xfe), (8, 2), (bytes.len() - 1, 0)] {
        let mut corrupt = bytes.clone();
        corrupt[index] = value;
        assert!(Roster::decode(&corrupt).is_err());
    }
    let mut trailing = bytes;
    trailing.push(0);
    assert!(Roster::decode(&trailing).is_err());
}

#[test]
fn player_startup_only_resets_epoch_and_statistics_for_a_fresh_scenario_tree() {
    use ee_sim::tech::nodes::BoundTree;
    use ee_sim::units::{
        player_body::{InstallPlayer, TreeBinding},
        player_units::PlayerStartup,
    };

    for (loaded, epochs, expected, stat) in
        [(false, Some((3, 9)), (3, 3, 9), 3), (true, Some((3, 9)), (1, 5, 8), 0), (false, None, (1, 5, 8), 0)]
    {
        let mut world = World::new();
        let tree = world.tech_mut().new_tree();
        let fields = world.tech_mut().tree_fields_mut(tree);
        fields.is_loaded = loaded;
        fields.start_epoch = 1;
        fields.current_epoch = 5;
        fields.end_epoch = 8;
        let mut player = Box::new(Player::new());
        player.rts.player_id = PlayerId::new(1).unwrap();
        player.lists = Some(Box::default());
        player.objects.technologies = Some(tree);
        let handle = world.register_unplaced_player(player);
        let (_, installed) =
            InstallPlayer { slot: Some(id(1)), handle: Some(handle), binding: TreeBinding::Bind }.install(&mut world);
        let bound = BoundTree::resolve(&world, installed.unwrap()).unwrap();
        let mut startup = PlayerStartup::new(handle, bound, epochs);
        assert_eq!(startup.resume_in(&mut world, None, true), None);
        let fields = world.tech().tree_fields(tree);
        assert_eq!((fields.start_epoch, fields.current_epoch, fields.end_epoch), expected);
        assert_eq!(world.player(id(1)).unwrap().stats_store.last(Statistic::Epoch), stat);
    }
}

#[test]
fn restore_keeps_scenario_and_civilization_modifiers_without_reapplying_tech() {
    let mut roster = scenario();
    assert!(roster.encode().unwrap().starts_with(b"EERS\x01"));
    roster.seats[1].next_unit = 37;
    let v2 = roster.encode().unwrap();
    assert!(v2.starts_with(b"EERS\x02"));
    let mut source = World::new();
    Roster::decode(&v2).unwrap().install(&mut source).unwrap();
    let f = &mut source.player_mut(id(1)).unwrap().fields;
    f.conversion_factor = 1.25;
    f.tribute_fee = 0.125;
    f.population_limit_bonus = -3;
    f.share_bonus = 7;
    f.hero_limit = 4;
    f.mining_limit = 12;
    f.area_conversion = true;
    f.bb44 = true;
    f.instant_build = true;
    f.jit_manufacturing = true;
    let bytes = Roster::capture(&source).unwrap().encode().unwrap();
    assert!(bytes.starts_with(b"EERS\x03"));
    for end in 0..bytes.len() {
        assert!(Roster::decode(&bytes[..end]).is_err());
    }
    let mut restored = World::new();
    Roster::decode(&bytes).unwrap().install(&mut restored).unwrap();
    let f = &restored.player(id(1)).unwrap().fields;
    assert_eq!((f.conversion_factor, f.tribute_fee), (1.25, 0.125));
    assert_eq!((f.population_limit_bonus, f.share_bonus, f.hero_limit, f.mining_limit), (-3, 7, 4, 12));
    assert!(f.area_conversion && f.bb44 && f.instant_build && f.jit_manufacturing);
    let ai = restored.player(id(2)).unwrap();
    assert_eq!(ai.rts.next_unique_id, 37);
    assert!(!ai.fields.instant_build);
    assert_eq!(Roster::capture(&restored).unwrap().encode().unwrap(), bytes);
    roster.seats[0].modifiers.tribute_fee = -0.0;
    let copy = Roster::decode(&roster.encode().unwrap()).unwrap();
    assert!(copy.seats[0].modifiers.tribute_fee.is_sign_negative());
    roster.seats[0].modifiers.conversion_factor = f32::NAN;
    assert!(roster.encode().is_err());
}

#[test]
fn admitted_shift_order_and_production_history_survive_until_the_next_command() {
    let mut live = World::new();
    scenario().install(&mut live).unwrap();
    let order = |world: &mut World, kind: GameMessageKind| {
        AcceptedCommand::decode(7, kind, &mut [0; EE_NETMSG_RECORD_BYTES]).unwrap().apply_in(world);
    };
    order(&mut live, GameMessageKind::EnterShiftMode);
    let ai = &mut live.player_mut(id(2)).unwrap().fields;
    ai.num_heroes = 2;
    ai.num_heroes_in_production = 1;
    ai.num_teleporters = 3;
    ai.damage_from[1] = 123;
    ai.damage_from[16] = i32::MAX;
    let bytes = Roster::capture(&live).unwrap().encode().unwrap();
    assert!(bytes.starts_with(b"EERS\x04"));
    let mut restored = World::new();
    Roster::decode(&bytes).unwrap().install(&mut restored).unwrap();
    assert!(restored.player(id(1)).unwrap().fields.shift_mode);
    let ai = &restored.player(id(2)).unwrap().fields;
    assert!(!ai.shift_mode);
    assert_eq!((ai.num_heroes, ai.num_heroes_in_production, ai.num_teleporters), (2, 1, 3));
    assert_eq!((ai.damage_from[1], ai.damage_from[16]), (123, i32::MAX));
    order(&mut restored, GameMessageKind::ExitShiftMode);
    assert!(live.player(id(1)).unwrap().fields.shift_mode);
    assert!(!restored.player(id(1)).unwrap().fields.shift_mode);
    order(&mut live, GameMessageKind::ExitShiftMode);
    assert_eq!(Roster::capture(&live).unwrap(), Roster::capture(&restored).unwrap());
}

#[test]
fn neutral_seat_and_all_playable_seats_round_trip_in_id_order() {
    let mut roster = Roster {
        seats: (0..PlayerId::MAX_SLOTS).map(|n| Seat::human(PlayerId::from_index(n).unwrap())).collect(),
        teams: vec![vec![id(2), id(1)]],
    };
    let gaia = &mut roster.seats[0];
    gaia.slot = u8::MAX;
    gaia.next_unit = 123;
    gaia.saved.enemies[1] = 1;
    roster.seats[1].slot = 0xfe;
    let decoded = Roster::decode(&roster.encode().unwrap()).unwrap();
    let mut world = World::new();
    decoded.install(&mut world).unwrap();
    assert_eq!(Roster::capture(&world).unwrap(), roster);

    let mut bytes = roster.encode().unwrap();
    assert_eq!(bytes[4], 5);
    bytes[4] = 4;
    assert!(Roster::decode(&bytes).is_err());
    roster.seats[2].slot = 0xfe;
    assert!(roster.encode().is_err());
    roster.seats[2].slot = 2;
    roster.seats.swap(0, 1);
    assert!(roster.encode().is_err());
    roster.seats[0].id = id(0);
    assert!(roster.encode().is_err());
}

#[test]
fn improvements_reject_bad_order_ids_and_malformed_lengths() {
    use ee_sim::game_ids::EEImprovementKind::{kImprovementArrowArmor, kImprovementHitPoints};
    use ee_sim::ids::ClassId;
    let mut seat = Seat::human(id(1));
    seat.improvements.map.insert(ClassId::new(1), (0., vec![]));
    let orders = vec![kImprovementHitPoints, kImprovementArrowArmor, kImprovementHitPoints];
    seat.improvements.map.insert(ClassId::new(3), (9.25, orders));
    let roster = Roster { seats: vec![seat], teams: vec![] };
    let bytes = roster.encode().unwrap();
    assert!(bytes.starts_with(b"EERS\x06"));
    assert_eq!(Roster::decode(&bytes).unwrap(), roster);
    // Two queue rows followed by the team count. Only the last row has orders.
    let mut duplicate = bytes.clone();
    let end = bytes.len();
    duplicate[end - 14..end - 12].copy_from_slice(&1u16.to_le_bytes());
    assert!(Roster::decode(&duplicate).is_err());
    for timer in [f32::NAN, f32::INFINITY, -1.] {
        let mut bad = bytes.clone();
        bad[end - 12..end - 8].copy_from_slice(&timer.to_le_bytes());
        assert!(Roster::decode(&bad).is_err());
    }
    for index in [13, 16, u8::MAX] {
        let mut bad = bytes.clone();
        bad[end - 2] = index;
        assert!(Roster::decode(&bad).is_err());
    }
    let mut bad = bytes;
    bad[end - 8..end - 4].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(Roster::decode(&bad).is_err());
}

#[test]
fn native_seat_identity_and_statistics_resume_without_recomputing_colors_or_history() {
    use ee_base::math::types::GeColor;
    use ee_sim::{units::player_objects::CivilizationFile, wide_text::WideText};
    let mut world = World::new();
    scenario().install(&mut world).unwrap();
    let human = world.player_mut(id(1)).unwrap();
    human.rts.save_vis_map = true;
    human.objects.color = GeColor { red: 0.75, green: 0.5, blue: -0.0 };
    human.objects.shade_color = GeColor { red: 0.4, green: 0.125, blue: 0.25 };
    human.names.name = WideText::from_bytes("Åsa".as_bytes());
    human.names.human_name = WideText::new();
    human.names.civilization_file = CivilizationFile::allocated();
    human.names.civilization_file.assign_bytes(b"my.civ");
    human.statistics.name = WideText::from_bytes(b"First seat");
    human.statistics.end_time = 901;
    human.stats_store.series[3].keep = true;
    human.stats_store.set(Statistic::UnitsKilled, 12, 250, ee_sim::units::player_stats::Recording::On);
    human.stats_store.set(Statistic::UnitsKilled, 9, 800, ee_sim::units::player_stats::Recording::On);
    human.stats_store.series[30].points.clear();
    world.player_mut(id(2)).unwrap().names.civilization_file = CivilizationFile::allocated();

    let archive = Roster::capture(&world).unwrap();
    let bytes = archive.encode().unwrap();
    assert!(bytes.starts_with(b"EERS\x07"));
    let mut dest = World::new();
    Roster::decode(&bytes).unwrap().install(&mut dest).unwrap();
    assert_eq!(Roster::capture(&dest).unwrap().encode().unwrap(), bytes);
    let restored = dest.player_mut(id(1)).unwrap();
    assert!(restored.rts.save_vis_map);
    assert_eq!(restored.objects.shade_color.green, 0.125);
    assert!(restored.objects.color.blue.is_sign_negative());
    assert_eq!(restored.names.name.bytes(), "Åsa".as_bytes());
    assert_eq!(restored.names.civilization_file.bytes_vec(), b"my.civ");
    assert_eq!(restored.statistics.name.bytes(), b"First seat");
    assert_eq!(restored.statistics.end_time, 901);
    assert!(restored.stats_store.series[30].points.is_empty());
    restored.stats_store.set(Statistic::UnitsKilled, 8, 902, ee_sim::units::player_stats::Recording::On);
    assert_eq!(restored.stats_store.max(Statistic::UnitsKilled), 12);
    assert_eq!(restored.stats_store.series[3].points.len(), 4);
    assert_eq!(restored.stats_store.series[3].points[2].time, 800);
    restored.names.human_name.assign_bytes(b"new");
    assert_eq!(restored.names.human_name.bytes(), b"new");
    let computer = dest.player_mut(id(2)).unwrap();
    computer.names.human_name.assign_bytes(b"ignored");
    assert!(computer.names.human_name.is_null());
    computer.names.civilization_file.assign_bytes(b"next.civ");
    assert_eq!(computer.names.civilization_file.bytes_vec(), b"next.civ");
    assert_eq!(world.player(id(1)).unwrap().stats_store.last(Statistic::UnitsKilled), 9);
}

#[test]
fn corrupt_identity_flags_names_colors_and_statistics_are_rejected() {
    let mut seat = Seat::human(id(1));
    seat.identity.name = ee_sim::wide_text::WideText::from_bytes(b"abc");
    seat.identity.statistics.set(Statistic::BuildingsLost, 18, 17, ee_sim::units::player_stats::Recording::On);
    let mut roster = Roster { seats: vec![seat], teams: vec![] };
    let bytes = roster.encode().unwrap();
    // Visibility, two colors, four allocation flags, length-prefixed
    // name, end time, changed-series mask, one series, team count.
    let start = bytes.len() - (1 + 24 + 4 + 7 + 4 + 4 + 17 + 1);
    for end in start..bytes.len() {
        assert!(Roster::decode(&bytes[..end]).is_err());
    }
    for (offset, value) in [(0, 2), (25, 2), (31, 0), (43, 128), (48, 2)] {
        let mut bad = bytes.clone();
        bad[start + offset] = value;
        assert!(Roster::decode(&bad).is_err());
    }
    for (offset, value) in [(1, f32::NAN.to_bits()), (26, u32::MAX), (49, u32::MAX)] {
        let mut bad = bytes.clone();
        bad[start + offset..start + offset + 4].copy_from_slice(&value.to_le_bytes());
        assert!(Roster::decode(&bad).is_err());
    }
    roster.seats[0].identity.statistics.series.pop();
    assert!(roster.install(&mut World::new()).is_err());
}
