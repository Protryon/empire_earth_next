//! Two computers share a scheduler and a reply cursor. Each interpreter,
//! its RNG and its per-unit memory still belong to one specific seat.
use ee_sim::units::physics_save::EeUnitsPhysicsSaved;
use ee_sim::{
    ai::{
        llm::{ClientConfig, LlmRequestId, ReplyReplay},
        lua_value::{self, Value},
        manifest::Entry,
        next_game::{self, schedule},
        next_save, units_bind, units_save, CpHandle, Inputs, LuaModules,
    },
    ids::{ClassId, PlayerId},
    units::{
        player_body::game::PlayerRetirement,
        tick_driver::offline::{self, AiCheckpoint, ComputerSeat, Roster, Seat},
        world_save::SavedSchedule,
    },
    world::{game_hooks::WorldStore, outputs::Output},
    World,
};
use std::rc::Rc;
use std::sync::Arc;

fn seat_id(number: u32) -> ee_sim::ids::PlayerId {
    ee_sim::ids::PlayerId::from_index(number as usize).unwrap()
}

fn id(slot: u8) -> PlayerId {
    PlayerId::new(slot).unwrap()
}

const SCRIPT: &[u8] = br#"
local module_draw = ai.random(1000000)
return {
  step = function(view,memory) return {} end,
  micro = function(info,memory)
    memory.me=ai.me()
    memory.module_draw=module_draw
    memory.draw=ai.random(10000)
    if memory.me == 2 then
      local allies = ai.players()[2].allies
      if #allies == 33 and allies[32] == 1 and allies[33] == 3 then
        ai.diplomacy(3, "enemy")
        local current = ai.players()[2].allies
        if #current == 1 and current[1] == 1 then
          ai.tribute(1, {food=11})
        end
      end
      return
    end
    if memory.me ~= 3 then return end
    if not memory.seq then
      ai.llm({enabled=true,url="private-test-endpoint",api_key="private-test-key"})
      memory.seq=ai.llm("private-test-question")
    else
      memory.answer=ai.llm(memory.seq)
    end
  end
}
"#;

fn catalog() -> [Entry; 2] {
    [b"first".as_slice(), b"second"].map(|name| Entry {
        id: name.to_vec(),
        script: b"probe".to_vec(),
        ..Default::default()
    })
}

fn install(slots: &[u8]) -> Rc<WorldStore> {
    let mut seats = vec![Seat::human(id(1))];
    for &slot in slots {
        seats.push(Seat::computer(
            id(slot),
            ComputerSeat { active: true, started: true, next_population_time: i32::MAX, ..Default::default() },
        ));
    }
    install_roster(Roster { seats, teams: vec![] })
}

fn install_roster(roster: Roster) -> Rc<WorldStore> {
    let mut world = World::new();
    roster.install(&mut world).unwrap();
    for seat in roster.seats.into_iter().filter(|seat| seat.computer.is_some()) {
        let tree = world.tech_mut().new_tree();
        world.tech_mut().prepare_epoch(tree, 0);
        world.tech_mut().finish_database(tree, 1);
        world.player_mut(seat.id).unwrap().objects.technologies = Some(tree);
    }
    world.ai_session().configure(Inputs { llm_available: true, ..Default::default() });
    let mut modules = LuaModules::default();
    modules.insert(r"ai\probe.lua".into(), Some(SCRIPT.to_vec()));
    world.ai_session().configure_modules(modules);
    world.set_standalone_rate(2, 1.);
    Rc::new(WorldStore::new(world))
}

fn start(store: &WorldStore) {
    // Exercise micro callbacks before either seat's next strategy turn.
    store
        .update(|world| schedule::restore_installed_players(world, SavedSchedule { next_player: 1, next_time: 10000 }))
        .unwrap();
    for (slot, entry) in [2, 3].into_iter().zip(catalog()) {
        let cp = CpHandle::from(store.inspect(|world| world.player_key(id(slot)).unwrap()));
        store.update(|sim_world| next_game::next_state_set_ai(store, cp, &entry.id, sim_world));
        let mut memory = b"EELM\x01".to_vec();
        memory.extend(u64::from(slot).to_le_bytes());
        lua_value::encode(&Value::Map(vec![]), &mut memory);
        let strategy = next_save::NextSave { started: true, script: entry.script, memory, ..Default::default() };
        assert!(store.update(|sim_world| next_game::next_load(store, cp, &next_save::encode(&strategy), sim_world)));
        let units = units_save::UnitsSave { memory_ms: i32::from(slot) * 1000, ..Default::default() };
        assert!(store.update(|world| units_bind::units_load(world, cp, &units_save::encode(&units))));
    }
}

fn tick(store: &Rc<WorldStore>, mut replies: ReplyReplay) -> Vec<LlmRequestId> {
    store.update(|world| {
        world.install_legacy_physics(EeUnitsPhysicsSaved { ticks_to_process: 1, ..world.saved_physics() })
    });
    let scripts = offline::Scripts { catalog: &catalog(), civilizations: &Default::default(), replies: &mut replies };
    let inputs = offline::Inputs { scripts: Some(scripts), ..Default::default() };
    assert!(offline::advance(store, inputs).unwrap().is_some());
    replies.finish().unwrap();
    store
        .update(World::take_outputs)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|output| if let Output::Llm(request) = output { Some(request.id) } else { None })
        .collect()
}

fn config() -> ClientConfig {
    ClientConfig {
        url: "new-test-endpoint".into(),
        key: "new-test-key".into(),
        model: String::new(),
        enabled: true,
        timeout_s: 20,
        think: false,
        max_tokens: 300,
        temperature: 80,
        extra: String::new(),
    }
}

fn retire(store: &WorldStore) {
    for slot in [2, 3] {
        let mut retire =
            Some(PlayerRetirement::reset_scripts(store.inspect(|world| world.player_key(id(slot))).unwrap()));
        while let Some(step) = retire {
            retire =
                store.update(|sim_world| step.advance(sim_world).continue_value().unwrap().resume(store, sim_world));
        }
    }
}

#[test]
fn fresh_roster_opens_the_due_engine_without_advancing_a_later_seat() {
    use ee_sim::units::player_econ::PopulationRules;
    let seats = [2, 3].map(|slot| Seat::computer(id(slot), ComputerSeat { active: true, ..Default::default() }));
    let store = install_roster(Roster { seats: seats.into(), teams: vec![] });
    let [first, second] = store.update(|world| {
        world.standalone_options = Some(Default::default());
        world.population_rules =
            Some(PopulationRules { player_limit: 50, deathmatch: false, lobby_difficulty: 0, wonders_to_win: 1 });
        schedule::start_installed_players(world).unwrap();
        [2, 3].map(|slot| CpHandle::from(world.player_key(id(slot)).unwrap()))
    });
    store.update(|sim_world| next_game::next_state_set_ai(store.as_ref(), first, b"first", sim_world));
    store.update(|sim_world| next_game::next_state_set_ai(store.as_ref(), second, b"missing", sim_world));
    let saved = |player| {
        let mut bytes = vec![];
        assert!(store.inspect(|sim_world| next_game::next_save(store.as_ref(), player, &mut bytes, sim_world)));
        next_save::decode(&bytes, 0).unwrap()
    };
    assert!(tick(&store, ReplyReplay::default()).is_empty());
    assert_eq!(saved(first).script, b"probe");
    assert!(!saved(first).failed);
    assert!(saved(second).script.is_empty());
    assert!(!saved(second).failed);
    // The second engine only fails when its deadline actually arrives.
    assert!(tick(&store, ReplyReplay::default()).is_empty());
    assert!(saved(second).failed);
    assert!(!saved(first).failed);
    retire(&store);
}

#[test]
fn inactive_seat_keeps_unit_state_absent_until_activation() {
    use ee_sim::{cp::player_ops::set_active_in, units::player_econ::PopulationRules};
    let dormant = || {
        let seats = [2, 3].map(|slot| Seat::computer(id(slot), ComputerSeat::default()));
        let store = install_roster(Roster { seats: seats.into(), teams: vec![] });
        store.update(|world| {
            world.standalone_options = Some(Default::default());
            world.population_rules =
                Some(PopulationRules { player_limit: 50, deathmatch: false, lobby_difficulty: 0, wonders_to_win: 1 });
        });
        store
    };
    let live = dormant();
    live.update(schedule::start_installed_players).unwrap();
    for (slot, entry) in [2, 3].into_iter().zip(catalog()) {
        let player = live.inspect(|world| world.player_key(id(slot)).unwrap());
        live.update(|sim_world| {
            next_game::next_state_set_ai(live.as_ref(), CpHandle::from(player), &entry.id, sim_world)
        });
    }
    // A real unit layer on another inactive seat must still round-trip
    // and undergo full validation in the same archive.
    live.update(|world| {
        let cp = CpHandle::from(world.player_key(id(2)).unwrap());
        let units = units_save::UnitsSave { memory_ms: 2000, ..Default::default() };
        assert!(units_bind::units_load(world, cp, &units_save::encode(&units)));
    });
    assert!(tick(&live, ReplyReplay::default()).is_empty());
    let bytes = AiCheckpoint::save(&live).unwrap();
    assert!(bytes.starts_with(b"EEAI\x06"));
    let mut legacy = bytes.clone();
    for version in 1..=5 {
        legacy[4] = version;
        assert_eq!(AiCheckpoint::decode(&legacy).err(), Some("invalid AI checkpoint seat"));
    }
    let mut corrupt = bytes.clone();
    let units = corrupt.windows(4).position(|w| w == b"EENU").unwrap();
    corrupt[units] = 0;
    assert_eq!(AiCheckpoint::decode(&corrupt).unwrap().restore(&dormant(), None), Err("invalid AI unit state"));
    let active = install(&[2, 3]);
    assert_eq!(AiCheckpoint::decode(&bytes).unwrap().restore(&active, None), Err("missing AI unit state"));
    let started = dormant();
    started.update(|world| world.computer_player_mut(id(3)).unwrap().fields.is_started = true);
    assert_eq!(AiCheckpoint::decode(&bytes).unwrap().restore(&started, None), Err("missing AI unit state"));

    let restored = dormant();
    AiCheckpoint::decode(&bytes).unwrap().restore(&restored, None).unwrap();
    assert_eq!(AiCheckpoint::save(&restored).unwrap(), bytes);
    restored.update(|world| {
        let player = world.player_key(id(3)).unwrap();
        assert!(world.computer_player(id(3)).unwrap().objects.units_state.is_none());
        set_active_in(world, player, true);
    });
    assert!(AiCheckpoint::save(&restored).is_err());
    // The first tick is before the restored deadline.
    assert!(tick(&restored, ReplyReplay::default()).is_empty());
    restored.inspect(|world| assert!(!world.computer_player(id(3)).unwrap().fields.is_started));
    assert!(tick(&restored, ReplyReplay::default()).is_empty());
    restored.inspect(|world| {
        assert!(world.computer_player(id(3)).unwrap().fields.is_started);
        assert!(!world.computer_player(id(2)).unwrap().fields.is_started);
    });
    retire(&live);
    retire(&restored);
}

#[test]
fn newly_assigned_ai_round_trips_before_its_first_unit_update() {
    let live = install(&[2, 3]);
    start(&live);
    let _ = tick(&live, ReplyReplay::default());
    live.update(|world| {
        use ee_sim::units::player_body::game::PlayerRetirement;
        let key = world.player_key(id(2)).unwrap();
        drop(PlayerRetirement::reset_scripts(key).finish(&*live, world));
        next_game::next_state_set_ai(&*live, CpHandle::from(key), &catalog()[1].id, world);
        assert!(world.computer_player(id(2)).unwrap().objects.units_state.is_none());
    });
    let bytes = AiCheckpoint::save(&live).unwrap();
    assert!(bytes.starts_with(b"EEAI\x07"));
    let target = install(&[2, 3]);
    AiCheckpoint::decode(&bytes).unwrap().restore(&target, Some(config())).unwrap();
    assert_eq!(AiCheckpoint::save(&target).unwrap(), bytes);
    target.inspect(|world| assert!(world.computer_player(id(2)).unwrap().objects.units_state.is_none()));
    retire(&target);
    retire(&live);
}

#[test]
fn two_engines_restore_one_pending_request_and_resume_independent_memories() {
    let live = install(&[2, 3]);
    live.update(|world| world.set_ai_seed(0xf123_4567));
    start(&live);
    let requests = tick(&live, ReplyReplay::default());
    assert_eq!(requests.len(), 1);
    let request = requests[0];
    assert_eq!(request.player, 3);
    let bytes = AiCheckpoint::save(&live).unwrap();
    for private in ["private-test-key", "private-test-endpoint", "private-test-question"] {
        assert!(!bytes.windows(private.len()).any(|part| part == private.as_bytes()));
    }
    let checkpoint = AiCheckpoint::decode(&bytes).unwrap();
    assert_eq!(checkpoint.engine(id(2)), Some(b"first".as_slice()));
    assert_eq!(checkpoint.engine(id(3)), Some(b"second".as_slice()));
    let restored = install(&[2, 3]);
    restored.update(|world| world.install_legacy_physics(live.inspect(|world| world.saved_physics())));
    restored.update(|world| world.restore_gameplay_seed(live.inspect(|world| world.gameplay_seed())));
    checkpoint.restore(&restored, Some(config())).unwrap();
    assert_eq!(restored.inspect(schedule::snapshot).next_player, 1);
    assert_eq!(restored.inspect(schedule::snapshot).next_time, 10000);
    assert_eq!(AiCheckpoint::save(&restored).unwrap(), bytes);
    let mut payload = request.generation.to_le_bytes().to_vec();
    payload.extend(2u64.to_le_bytes());
    payload.extend(request.player.to_le_bytes());
    payload.extend(request.seq.to_le_bytes());
    payload.extend(b"acknowledged");
    let tape = ee_sim::app::capture::record_bytes(u32::from_le_bytes(*b"AIRE"), &payload);
    for store in [&live, &restored] {
        assert!(tick(store, ReplyReplay::from_capture(&tape).unwrap()).is_empty());
    }
    let after = AiCheckpoint::save(&restored).unwrap();
    assert_eq!(AiCheckpoint::save(&live).unwrap(), after);
    assert!(after.windows(b"acknowledged".len()).any(|v| v == b"acknowledged"));
    retire(&live);
    retire(&restored);
}

#[test]
fn legacy_checkpoints_keep_the_supplied_seed_and_explicit_zero_replaces_it() {
    let live = install(&[2, 3]);
    start(&live);
    assert_eq!(tick(&live, ReplyReplay::default()).len(), 1);
    let bytes = AiCheckpoint::save(&live).unwrap();
    assert!(bytes.starts_with(b"EEAI\x02"));
    let mut legacy = bytes[..bytes.len() - 4].to_vec();
    legacy[4] = 1;
    assert!(AiCheckpoint::decode(&bytes[..bytes.len() - 4]).is_err());
    for (checkpoint, expected) in [(&bytes, 0_u32), (&legacy, 97)] {
        let restored = install(&[2, 3]);
        restored.update(|world| world.set_ai_seed(97));
        restored.update(|world| world.install_legacy_physics(live.inspect(|world| world.saved_physics())));
        restored.update(|world| world.restore_gameplay_seed(live.inspect(|world| world.gameplay_seed())));
        AiCheckpoint::decode(checkpoint).unwrap().restore(&restored, Some(config())).unwrap();
        let current = AiCheckpoint::save(&restored).unwrap();
        assert_eq!(&current[..current.len() - 4], &bytes[..bytes.len() - 4]);
        assert!(current.ends_with(&expected.to_le_bytes()));
        retire(&restored);
    }
    retire(&live);
}

#[test]
fn mismatched_players_and_invalid_cursor_fail_before_script_restore() {
    let live = install(&[2, 3]);
    start(&live);
    assert_eq!(tick(&live, ReplyReplay::default()).len(), 1);
    let bytes = AiCheckpoint::save(&live).unwrap();
    let wrong = install(&[2, 4]);
    assert!(AiCheckpoint::decode(&bytes).unwrap().restore(&wrong, Some(config())).is_err());
    assert_eq!(wrong.inspect(World::tick_count), 0);
    assert!(AiCheckpoint::decode(&bytes[..bytes.len() - 1]).is_err());
    let mut corrupt = bytes.clone();
    corrupt[5] = 2; // next_player is an index into the two-seat schedule.
    assert!(AiCheckpoint::decode(&corrupt).is_err());
    corrupt.clone_from(&bytes);
    corrupt[14] = 0; // neutral seat
    assert!(AiCheckpoint::decode(&corrupt).is_err());
    corrupt.clone_from(&bytes);
    let replies = corrupt.windows(4).position(|window| window == b"EARP").unwrap();
    corrupt[replies + 6 + 3 * 8] = 1; // pending reply now points to the human
    assert!(AiCheckpoint::decode(&corrupt).is_err());
    retire(&live);
}

#[test]
fn restored_micro_uses_all_team_pages_and_rechecks_after_diplomacy() {
    use ee_sim::app::teams_ffi;
    let live = install(&[2, 3]);
    start(&live);
    // Admit the catalog before saving. The team order is installed between turns.
    assert_eq!(tick(&live, ReplyReplay::default()).len(), 1);
    live.update(|world| {
        for team in 0..32 {
            teams_ffi::set_team_in(world, team, &[seat_id(1), seat_id(2)]);
        }
        teams_ffi::set_team_in(world, 32, &[seat_id(2), seat_id(3)]);
        world.player_mut(id(2)).unwrap().saved.resource_caps[2] = 20;
        world.player_mut(id(2)).unwrap().saved.enemies[3] = 0;
        world.player_mut(id(3)).unwrap().saved.enemies[2] = 0;
        world.player_mut(id(1)).unwrap().saved.resource_caps[2] = 0;
    });
    let saved = AiCheckpoint::save(&live).unwrap();
    let roster = live.inspect(Roster::capture).unwrap().encode().unwrap();
    let restored = install_roster(Roster::decode(&roster).unwrap());
    restored.update(|world| world.install_legacy_physics(live.inspect(|world| world.saved_physics())));
    restored.update(|world| world.restore_gameplay_seed(live.inspect(|world| world.gameplay_seed())));
    AiCheckpoint::decode(&saved).unwrap().restore(&restored, Some(config())).unwrap();
    for store in [&live, &restored] {
        let _ = tick(store, ReplyReplay::default());
        store.inspect(|world| {
            let sender = world.player(id(2)).unwrap();
            assert_eq!(sender.saved.enemies[3], 1);
            assert_eq!(sender.saved.resource_caps[2], 9);
            assert_eq!(world.player(id(1)).unwrap().saved.resource_caps[2], 11);
            assert!(!teams_ffi::all_in(world).iter().any(|t| t.contains(&seat_id(2)) && t.contains(&seat_id(3))));
        });
        retire(store);
    }
}

#[test]
fn computer_home_sites_and_repeat_raids_stay_with_their_own_seat() {
    use ee_sim::cp::lists::EeCpDangerZone;
    let live = install(&[2, 3]);
    start(&live);
    assert_eq!(tick(&live, ReplyReplay::default()).len(), 1);
    let zones = [10, 19].map(|time| EeCpDangerZone { x: 3, y: 8, time });
    live.update(|world| {
        let cp = world.computer_player_mut(id(2)).unwrap();
        let home = Arc::make_mut(cp.objects.placement.as_mut().unwrap());
        home.town = Some([9, 4]);
        home.rust.types_seen.extend([31, 17].map(ClassId::new));
        home.rust.site_tiles_collected = true;
        home.rust.water_sites.extend([[3, 5], [1, 9]]);
        home.rust.space_sites.push([8, 3]);
        cp.fields.lists_mut().zones.extend(zones);
    });
    let saved = AiCheckpoint::save(&live).unwrap();
    assert!(saved.starts_with(b"EEAI\x03"));
    let mut truncated = saved.clone();
    truncated.remove(saved.len() - 5);
    assert!(AiCheckpoint::decode(&truncated).is_err());
    let restored = install(&[2, 3]);
    restored.update(|world| world.install_legacy_physics(live.inspect(|world| world.saved_physics())));
    restored.update(|world| world.restore_gameplay_seed(live.inspect(|world| world.gameplay_seed())));
    AiCheckpoint::decode(&saved).unwrap().restore(&restored, Some(config())).unwrap();
    restored.inspect(|world| {
        let cp = world.computer_player(id(2)).unwrap();
        let home = cp.objects.placement.as_ref().unwrap();
        assert_eq!(home.player, world.player_key(id(2)).unwrap());
        assert_eq!(home.town, Some([9, 4]));
        assert_eq!(home.rust.types_seen, [17, 31].map(ClassId::new).into());
        assert!(home.rust.site_tiles_collected);
        assert_eq!(home.rust.water_sites, [[3, 5], [1, 9]]);
        assert_eq!(home.rust.space_sites, [[8, 3]]);
        assert_eq!(cp.fields.lists().zones, zones);
        let other = world.computer_player(id(3)).unwrap();
        assert!(other.fields.lists().zones.is_empty());
        assert!(other.objects.placement.as_ref().unwrap().rust.types_seen.is_empty());
    });
    assert_eq!(AiCheckpoint::save(&restored).unwrap(), saved);
    retire(&restored);
    retire(&live);
}

#[test]
fn live_manager_rules_and_deadlines_survive_without_native_startup_or_rebasing() {
    let live = install(&[2, 3]);
    start(&live);
    assert_eq!(tick(&live, ReplyReplay::default()).len(), 1);
    let expected = live.update(|world| {
        let fields = &mut world.computer_player_mut(id(2)).unwrap().fields;
        fields.is_cheating = true;
        fields.unit_cost_reduction_easy = 25;
        fields.seed = 7;
        fields.tower_spacing = 8.5;
        fields.next_enable_time = u32::MAX;
        fields.next_attack_time = 42;
        fields.next_expansion_time = 27;
        fields.last_damaged_time = 13;
        fields.regroup_pending = true;
        fields.citizen_damaged = true;
        fields.building_damaged = true;
        fields.is_enable_time_set = true;
        fields.favorite_land_type = ClassId::new(123);
        fields
            .lists_mut()
            .history
            .extend([(123, 3), (456, 4), (123, 5)].map(|(unit, epoch)| (ClassId::new(unit), epoch)));
        fields.clone()
    });
    let saved = AiCheckpoint::save(&live).unwrap();
    assert!(saved.starts_with(b"EEAI\x05"));
    let checkpoint = AiCheckpoint::decode(&saved).unwrap();
    let restored = install(&[2, 3]);
    restored.update(|world| {
        checkpoint.install_rules(world).unwrap();
        let rules = &world.computer_player(id(2)).unwrap().fields;
        assert_eq!(rules.scale_cost(100), expected.scale_cost(100));
        assert_eq!(rules, &expected);
        assert_ne!(world.computer_player(id(3)).unwrap().fields.seed, 7);
    });
    checkpoint.restore(&restored, Some(config())).unwrap();
    restored.inspect(|world| assert_eq!(world.computer_player(id(2)).unwrap().fields, expected));
    let mut truncated = saved.clone();
    truncated.remove(truncated.len() - 6);
    assert!(AiCheckpoint::decode(&truncated).is_err());
    live.update(|world| world.computer_player_mut(id(2)).unwrap().fields.tower_spacing = f32::NAN);
    assert!(AiCheckpoint::save(&live).is_err());
    retire(&live);
    retire(&restored);
}
