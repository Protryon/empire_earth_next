//! Restored micro and strategy scripts against the same installed seats. The
//! simulator receives all Lua and reply bytes from memory.
use ee_data::known;
use ee_sim::astar::kinds::{ContinentCategory, TileKind};
use ee_sim::game_ids::EECalamityEnum as Calamity;
use ee_sim::game_ids::ResourceType;
use ee_sim::game_ids::TerrainType;
use ee_sim::ids::TechnologyId;
use ee_sim::ids::{CalamityClassHandle, UnitHandle};
use ee_sim::ids::{CalamityId, ClassId};
use ee_sim::rmap::kinds::MapCharacteristics;
use ee_sim::unit_ids::EEUnitActionID;
use ee_sim::unit_ids::EEUnitGoalKind;
use ee_sim::unit_ids::{Domains, EEUnitCategory};
use ee_sim::units::physics_save::EeUnitsPhysicsSaved;
use ee_sim::world::unit_fields::TurnOrder;
use ee_sim::{
    ai::{
        llm::{ClientConfig, LlmRequest, LlmRequestId, ReplyCheckpoint, ReplyReplay},
        lua_value::{self, OwnedKey, Value},
        manifest::Entry,
        next_game, next_save, units_bind, units_save, CpHandle, Inputs, LuaModules,
    },
    app::options_fields::EeAppOptionsFields,
    ids::{PlayerHandle, PlayerId},
    records::{EeRtsWorldFields, EeWorldFields},
    units::{
        player_body::game::PlayerRetirement,
        player_econ::PopulationRules,
        tick_driver::{ai::AiTick, CivilizationInputs, TickCompletion, TickDriver},
    },
    world::{
        game_hooks::{GameSession, WorldStore},
        outputs::Output,
        view::PublishedWorld,
        Player,
    },
    World,
};
use std::rc::Rc;
use std::sync::Arc;

fn seat_id(number: u32) -> ee_sim::ids::PlayerId {
    ee_sim::ids::PlayerId::from_index(number as usize).unwrap()
}

#[derive(Default)]
struct Header {
    rts: EeRtsWorldFields,
    fields: EeWorldFields,
    options: EeAppOptionsFields,
    lobby: EeAppOptionsFields,
}

fn session(header: Option<&mut Header>) -> (Rc<WorldStore>, PlayerHandle) {
    session_with_micro(header, None, false)
}

fn session_with_micro(
    header: Option<&mut Header>,
    micro: Option<&str>,
    test_spawn: bool,
) -> (Rc<WorldStore>, PlayerHandle) {
    session_with_module(header, micro_module(micro), test_spawn)
}

fn micro_module(micro: Option<&str>) -> Option<Vec<u8>> {
    micro.map(|body| {
        format!("return {{step=function() return {{}} end, micro=function(info,memory) {body} end}}").into_bytes()
    })
}

fn session_with_module(
    header: Option<&mut Header>,
    module: Option<Vec<u8>>,
    test_spawn: bool,
) -> (Rc<WorldStore>, PlayerHandle) {
    session_offline(header, module, test_spawn, &[])
}

/// `offline`: the AIs that mods brought.
fn session_offline(
    header: Option<&mut Header>,
    module: Option<Vec<u8>>,
    test_spawn: bool,
    offline: &[&[u8]],
) -> (Rc<WorldStore>, PlayerHandle) {
    let mut world = World::new();
    // Two worlds number their players alike. A test that restores into a session without a header leaves out the first
    // serials there, so that a handle of the source is foreign to it.
    world.skip_handles(if header.is_some() { 0 } else { 9 });
    world.ai_session().configure(Inputs { llm_available: true, test_spawn, ..Default::default() });
    let mut modules = LuaModules::default();
    modules.insert(
        r"ai\probe.lua".into(),
        Some(if let Some(source) = module {
            source
        } else {
            br#"
        return {
            step = function(view, memory)
                memory.turns = (memory.turns or 0) + 1
                memory.observed = view.time
                memory.end_epoch = view.last_epoch
                local tuning = ai.tuning()
                memory.limit = tuning.population_limit
                memory.dm = tuning.deathmatch
                memory.tuning_epoch = tuning.epoch_end
                ai.reflex({danger = view.stock.food > 20, memory_ms = view.population_cap * 1000})
                ai.mark(view.player, memory.turns, 2, view.stock.food, 5000)
                if memory.turns == 1 then ai.trade("wood", "buy", 5) end
                return {}
            end,
            micro = function(info, memory)
                memory.me = ai.me()
                memory.time = ai.time()
                local seats = ai.players()
                memory.roster = seats[1].id
                if seats[2] and seats[2].id == 3 and seats[2].hostile and not seats[2].enemy then
                    ai.request_help(3, 27)
                    ai.tribute(3, {food=11})
                    ai.diplomacy(3, "enemy")
                end
                if seats[2] and seats[2].id == 4 then
                    local report = ai.wonders()
                    memory.victory = report.victory
                    memory.goal = report.to_win
                    memory.holder = report.players[1].player
                    memory.count = report.players[1].count
                    memory.built = report.list[1].built
                    memory.wx = report.list[1].x or -1
                end
                if seats[2] and seats[2].id == 5 then
                    local n, hp, attack = ai.enemy_force(5, 0, 0, 5)
                    local file = ai.player_file(5)
                    memory.force = n or -1
                    memory.hp = hp or -1
                    memory.attack = attack or -1
                    memory.strength = file and file.strength.land or -1
                    memory.gap = ai.player_file(3) == nil and ai.enemy_force(3, 0, 0, 5) == nil
                end
                local ids = ai.units({})
                memory.units = #ids
                if #ids == 1 then
                    local class = ai.class(1)
                    if class and class.tech == 120 then
                        local epoch = ai.epoch(0)
                        local tech = ai.techs({id=class.tech})[1]
                        local upgrade = ai.improve_cost(1, "hit_points")
                        local numeric = ai.improve_cost(1, 9)
                        -- classic_lua/army.lua keeps every place 0..15 with a price, shuffles them and orders from
                        -- that list: place 13, which has no improvement, must stay in it and be refused for its price.
                        local unused = ai.improve_cost(1, 13)
                        local _, unpaid = ai.improve(ids[1], 13)
                        local _, gone = ai.improve(77, 13)
                        if ai.improve_cost(1, 16) == nil and numeric and upgrade
                            and unused and unused.level == 1 and unused.max == 3
                            and unused.wood == 2 * upgrade.wood
                            and unpaid == "cannot_afford" and gone == "bad_argument"
                            and numeric.level == upgrade.level and numeric.wood == upgrade.wood
                            and epoch.required_sol == 4 and tech.available and tech.affordable
                            and tech.cost.wood == class.cost.wood and upgrade.wood == tech.data_cost.wood
                            and upgrade.level == 1 and upgrade.max == 3 then
                            ai.improve(ids[1], 9)
                        end
                    end
                end
                if #ids == 2 then
                    if info.time == 500 then
                        memory.handled = ai.take({ids[1], ids[1], 1234})
                    else
                        memory.handled = ai.release(ids[1])
                    end
                    ai.lock(ids[2], info.time == 500)
                end
                memory.visible = #ai.seen({})
                local enemies = ai.memory({})
                memory.remembered = enemies[1] and enemies[1].id or 0
                memory.width = ai.map().width
                if memory.width == 28 then
                    memory.invalid = ai.repair({0x01000001}, 0x02000004) == "refused"
                    memory.order = ai.repair({0x01000001}, 0x01000002, {queue=true}) == "ok"
                elseif memory.width == 30 then
                    memory.invalid = ai.heal({0x01000001}, 0x02000004) == "refused"
                    memory.order = ai.heal({0x01000001}, 0x01000002) == "ok"
                elseif memory.width == 32 then
                    memory.invalid = ai.attack_ground({0x01000001}, 1, 1) == "refused"
                    memory.order = ai.attack_ground({0x01000001}, 16, 15) == "ok"
                elseif memory.width == 34 then
                    memory.invalid = ai.patrol({0x01000001}, {{17,16},{1,1}}) == "refused"
                    memory.order = ai.patrol({0x01000001}, {{17,16},{18,17}}) == "ok"
                end
                if memory.width == 26 then
                    local buildings = {0x01000002}
                    memory.rally = ai.rally(buildings, 10, 9) == "ok"
                    memory.invalid = ai.rally(buildings, 26, 9) == "refused" and ai.rally(buildings, 0x02000004) == "refused"
                end
                if memory.width == 24 then
                    local buildings = {0x01000002}
                    local opening = ai.stock()
                    local status, _, count = ai.train(buildings, 17, 2)
                    memory.trained = status == "ok" and count == 1
                    local spent = ai.stock()
                    memory.exhausted = ai.research(buildings, 1074) == "refused"
                    memory.cancelled = ai.cancel(buildings, 1074) == "ok"
                    local refunded = ai.stock()
                    memory.replaced = ai.research(buildings, 1074) == "ok"
                    local left = memory.trained and 0 or 7
                    memory.balances = opening.wood == 7 and spent.wood == left
                        and refunded.wood == 7 and ai.stock().wood == left
                end
                if memory.width == 22 then
                    local status, why, count = ai.farm({0x01000001}, 0x01000002, {queue=true})
                    memory.farm = status == "ok" and why == "none" and count == 1
                end
                if memory.width == 20 then
                    local _, why = ai.dropoff({0x01000001}, 0x01000002)
                    memory.unload_order = why
                end
                if memory.width == 18 then
                    local _, why = ai.gather(ids, 7)
                    memory.harvest_order = why
                end
                if memory.width == 16 then
                    local site, dist, x, y = ai.drop_site(2, 2, "food")
                    memory.storage = site == 0x01000002 and dist == 9 and x == 9 and y == 9 and ai.drop_site(2, 2) == nil
                    -- The wrapped squared distance is just below the largest signed 32-bit word.
                    local far, d = ai.drop_site(29104, 99462, "food")
                    memory.far_storage = far == site and d == 46340
                    memory.gathering = ai.gatherers()[7] or 0
                end
                if memory.width == 14 then
                    local x, y, gap = ai.place(33, "adjacent", {x=7, y=7, last=1, units={ids[1], 0x01000002, ids[1]}})
                    memory.adjacent = x == 6 and y == 6 and gap == 3
                    memory.ring = ai.place(33, "ring", {x=7, y=7, last=0}) == 7
                    memory.refused = x == nil
                end
                if memory.width == 12 and memory.moved == nil then
                    local first, row = ai.unexplored(2, 2, {grid = 4})
                    local sx, sy = ai.unexplored(2, 2, {grid = 4, skip = {{2, 2}}})
                    memory.scouted = first == 2 and row == 2 and sx == 6 and sy == 6
                    memory.inland = #ai.water_sites(2, 2) == 0
                    local _, invalid_formation = ai.formation(ids, 17)
                    local status, why, count = ai.formation(ids, 5)
                    memory.formed = invalid_formation == "bad_argument" and status == "ok" and why == "none" and count == 1
                    local _, invalid = ai.move(ids, 12, 3)
                    local result, reason, n = ai.move(ids, 5, 3, {forced=true})
                    memory.no_routes = reason == "cannot_do"
                    memory.moved = invalid == "bad_argument" and result == "ok" and reason == "none" and n == 1
                end
                if memory.width == 10 then
                    local x, y = ai.find_site(33, 3, 3, {max=0})
                    memory.site = x == 3 and y == 3
                    local _, build = ai.build(ids, 33, 3, 3)
                    memory.build = build
                    local _, invalid = ai.wall(ids, 32, 2, 3, 10, 3)
                    memory.invalid = invalid
                    local _, off_map = ai.gate("gate", 10, 3)
                    local _, missing_tech = ai.gate(nil, 2, 3)
                    memory.epoch_gate = off_map == "bad_argument" and missing_tech == "not_in_epoch"
                    local _, gate = ai.gate(34, 2, 3)
                    memory.gate = gate
                    local blocked = ai.wall_stretches(2, 3, 5, 3)
                    memory.blocked = blocked
                    memory.no_path = #ai.wall_path(ids[1], 2, 3, 5, 3) == 0
                        and ai.wall_route(2, 2, 3, 5, 3) == nil
                    local result, reason, n = ai.wall(ids, 32, 2, 3, 5, 3)
                    memory.wall = result == "ok" and reason == "none" and n == 1
                end
                if memory.width == 8 then
                    memory.threat = ai.danger(0, 0)
                    memory.lost = ai.danger(0, 0, "lost")
                    memory.influence = ai.danger(0, 0, "influence")
                end
                if memory.width == 9 then
                    memory.near = ai.enemy_near(2, 2)
                    local actor = ai.unit(0x01000001)
                    local reports = ai.get({0x01000001, 0x02000007}, {"attacker", "player", "stance"})
                    memory.identifies = actor.attacker == 0x02000007 and reports.attacker[1] == actor.attacker
                    memory.crosses = actor.crosses_forest and not actor.crosses_cliff
                    memory.recognizes = reports.player[2] == 2
                    memory.shares = reports.stance[2] ~= nil
                    local _, reason = ai.attack({0x01000001}, 0x02000007)
                    memory.attack_reason = reason
                end
                if memory.width == 1 then
                    local tile = ai.tile(0,0)
                    memory.terrain = tile.terrain or -1
                    memory.fog = not tile.explored and not tile.visible and tile.continent == nil and tile.sea == nil
                    memory.edge = ai.tile(-1,0) == nil and ai.tile(0,1) == nil and ai.shore(0,0) == nil
                    local resources = ai.resources({has_room=true})
                    local patch = ai.unit(7)
                    local columns = ai.get({7,8}, {"amount"})
                    memory.blocked = ai.site_blocked(7)
                    memory.unsafe = ai.build_unsafe(0,0)
                    memory.patches = #resources
                    memory.stock = patch and patch.amount or 0
                    memory.column = columns.amount[1] or 0
                    memory.power = ai.strength({7,8})
                end
                if memory.seq then
                    local answer, seq = ai.llm(memory.seq)
                    if seq <= memory.seq then
                        memory.previous = ai.llm(0)
                        return
                    end
                    memory.answer = answer or "cancelled"
                else
                    ai.llm({enabled=true, url="offline"})
                end
                memory.seq = ai.llm("test " .. info.time .. " " .. ai.random(1000))
            end
        }
    "#
            .to_vec()
        }),
    );
    offline.iter().for_each(|ai| modules.keep_offline(ai.to_vec()));
    world.ai_session().configure_modules(modules);
    let mut seat = Box::new(Player::new_computer());
    let player = world.name_player(&mut seat);
    seat.computer_mut().unwrap().fields.active = true;
    seat.lists = Some(Box::default());
    seat.rts.player_id = PlayerId::new(1).unwrap();
    let published = header.is_some();
    if let Some(header) = header {
        seat.objects.computer_player = Some(player);
        header.rts.num_players = 2;
        header.rts.players[1] = Some(world.name_player(&mut seat));
        let publication = PublishedWorld::standalone(header.rts, header.fields, header.options, header.lobby);
        GameSession::publish(&mut world, publication);
    }
    world.set_player(PlayerId::new(1).unwrap(), seat);
    world.initialize_player_groups(PlayerId::new(1).unwrap());
    let cp = CpHandle::from(player);
    let units = units_save::UnitsSave {
        // An unseen unit survives the first post-restore scan, then expires.
        memory: vec![units_save::EeAiUnitsRemembered { id: 42, player: 2, hit_points: 10, ..Default::default() }],
        memory_ms: 2000,
        ..Default::default()
    };
    assert!(units_bind::units_load(&mut world, cp, &units_save::encode(&units)));
    if published {
        world.set_physics_rate(2, 1.);
        world.publish_clock();
    } else {
        world.set_standalone_rate(2, 1.);
    }
    let store = Rc::new(WorldStore::new(world));
    store.update(|sim_world| next_game::next_state_set_ai(store.as_ref(), cp, b"probe", sim_world));
    let mut memory = b"EELM\x01".to_vec();
    memory.extend(17u64.to_le_bytes());
    lua_value::encode(&Value::Map(vec![]), &mut memory);
    let save = next_save::NextSave { started: true, script: b"probe".to_vec(), memory, ..Default::default() };
    assert!(store.update(|sim_world| next_game::next_load(store.as_ref(), cp, &next_save::encode(&save), sim_world)));
    (store, player)
}

fn turn(store: &WorldStore, start: u32) -> (TickCompletion<'_>, AiTick<'_>) {
    turn_with_log(store, start, false)
}

fn turn_with_log(store: &WorldStore, start: u32, log_open: bool) -> (TickCompletion<'_>, AiTick<'_>) {
    store.update(|world| {
        world.install_legacy_physics(EeUnitsPhysicsSaved { ticks_to_process: 1, ..world.saved_physics() })
    });
    let admitted = TickDriver::begin(store, start).unwrap();
    let (tick, capture) = store.update(|sim_world| {
        admitted
            .civilization(CivilizationInputs::default(), sim_world)
            .0
            .after_civilization(sim_world)
            .weather(0., 0., None, sim_world)
            .0
            .advance_storms(sim_world)
            .0
            .after_weather(sim_world)
            .after_area(sim_world)
            .update_units(None, sim_world)
    });
    capture.unwrap();
    let (end, ai) = store.update(|sim_world| {
        tick.after_effects(sim_world).after_calamities(sim_world).after_log(log_open, &0, sim_world)
    });
    (end, ai.unwrap())
}

fn requests(store: &WorldStore) -> Vec<LlmRequestId> {
    let outputs = store.update(World::take_outputs).unwrap_or_default().into_iter();
    outputs.filter_map(|output| if let Output::Llm(request) = output { Some(request.id) } else { None }).collect()
}

fn request(store: &WorldStore) -> LlmRequestId {
    *requests(store).first().expect("Lua submitted a request without a network worker")
}

fn record(tick: u64, id: LlmRequestId, answer: &[u8]) -> Vec<u8> {
    let mut bytes = id.generation.to_le_bytes().to_vec();
    bytes.extend(tick.to_le_bytes());
    bytes.extend(id.player.to_le_bytes());
    bytes.extend(id.seq.to_le_bytes());
    bytes.extend(answer);
    ee_sim::app::capture::record_bytes(u32::from_le_bytes(*b"AIRE"), &bytes)
}

fn answer(store: &WorldStore, id: LlmRequestId) -> ReplyReplay {
    ReplyReplay::from_capture(&record(store.inspect(World::tick_count), id, b"ready")).unwrap()
}

#[test]
fn installed_script_observes_dispatch_time_on_load_and_each_micro_call() {
    let module = br#"
        local opened = ai.time()
        return {
            step = function() return {} end,
            micro = function(info, memory)
                memory.opened = opened
                memory.now = ai.time()
                memory.scheduled = info.time
            end
        }
    "#;
    let (store, player) = session_with_module(None, Some(module.to_vec()), false);
    let catalog = [Entry { id: b"probe".to_vec(), script: b"probe".to_vec(), ..Default::default() }];
    for now in [777, 1555] {
        let (end, ai) = turn(&store, 0);
        // A restored game clock can differ from the already scheduled turn.
        let scheduled = store.update(|world| {
            let saved = world.saved_physics();
            world.install_legacy_physics(EeUnitsPhysicsSaved { game_time: now, ..saved });
            saved.game_time
        });
        assert_ne!(now, scheduled);
        ai.replay(&store, &catalog, &Default::default(), &mut ReplyReplay::default()).unwrap();
        store.update(|sim_world| end.finish(1, sim_world));
        let saved = next_save::decode(&script_save(&store, player).strategy, 0).unwrap();
        let mut at = 13;
        let Value::Map(values) = lua_value::decode(&saved.memory, &mut at).unwrap() else { panic!("missing memory") };
        for (key, value) in [("opened", 777), ("now", now), ("scheduled", scheduled)] {
            assert!(
                values.contains(&(OwnedKey::Str(key.as_bytes().to_vec()), Value::Int(i64::from(value)))),
                "{values:?}"
            );
        }
    }
    retire(&store, player);
}

/// A mod's computer player asks no language model: the script would name the address and the text.
#[test]
fn a_mods_computer_player_reaches_no_network() {
    let script = r#"
        memory.config = ai.llm({enabled = true, url = "http://127.0.0.1:1"})
        memory.asked = ai.llm("a question") ~= nil
    "#;
    let catalog = [Entry { id: b"probe".to_vec(), script: b"probe".to_vec(), ..Default::default() }];
    for of_mod in [false, true] {
        let offline: &[&[u8]] = if of_mod { &[b"other", b"probe"] } else { &[b"other"] };
        let (store, player) = session_offline(None, micro_module(Some(script)), false, offline);
        let (end, ai) = turn(&store, 1000);
        ai.replay(&store, &catalog, &Default::default(), &mut ReplyReplay::default()).unwrap();
        store.update(|sim_world| end.finish(1001, sim_world));
        let state = next_save::decode(&script_save(&store, player).strategy, 0).unwrap();
        let mut at = 13;
        let Value::Map(values) = lua_value::decode(&state.memory, &mut at).unwrap() else { panic!("no memory") };
        for key in ["config", "asked"] {
            assert!(values.contains(&(OwnedKey::Str(key.into()), Value::Bool(!of_mod))), "{values:?}");
        }
        assert_eq!(requests(&store).is_empty(), of_mod);
        retire(&store, player);
    }
}

#[test]
fn installed_micro_matches_published_inbox_and_metadata_edits() {
    let script = r#"
        local line, sender = ai.chat()
        memory.line = line
        memory.sender = sender
        memory.empty = ai.chat() == nil and #ai.events() == 0
        ai.reflex({danger = false, memory_ms = 47000})
        memory.duration = ai.config({})
    "#;
    let mut header = Box::<Header>::default();
    let catalog = [Entry { id: b"probe".to_vec(), script: b"probe".to_vec(), ..Default::default() }];
    let dispatch = |header: Option<&mut Header>| {
        let (store, player) = session_with_micro(header, Some(script), false);
        store.update(|world| ee_sim::ai::chat::push(world, 7, b"hold"));
        let (end, ai) = turn(&store, 1000);
        ai.replay(&store, &catalog, &Default::default(), &mut ReplyReplay::default()).unwrap();
        store.update(|sim_world| end.finish(1001, sim_world));
        let saved = script_save(&store, player);
        retire(&store, player);
        saved
    };
    let installed = dispatch(None);
    let live = dispatch(Some(&mut header));
    assert_eq!(installed.units, live.units);
    let state = next_save::decode(&installed.strategy, 0).unwrap();
    assert_eq!(state.memory, next_save::decode(&live.strategy, 0).unwrap().memory);
    let mut at = 13;
    let Value::Map(values) = lua_value::decode(&state.memory, &mut at).unwrap() else { panic!("missing memory") };
    for (key, value) in [
        ("line", Value::Str(b"hold".to_vec())),
        ("sender", Value::Int(7)),
        ("empty", Value::Bool(true)),
        ("duration", Value::Int(47_000)),
    ] {
        assert!(values.contains(&(OwnedKey::Str(key.as_bytes().to_vec()), value)), "{values:?}");
    }
}

#[test]
fn restored_micro_consumes_only_the_admitted_turns_reply() {
    let mut header = Box::<Header>::default();
    let (store, player) = session(Some(&mut header));
    let catalog = [Entry { id: b"probe".to_vec(), script: b"probe".to_vec(), ..Default::default() }];
    let files = Default::default();
    let (end, ai) = turn(&store, 1000);
    ai.replay(&store, &catalog, &files, &mut ReplyReplay::default()).unwrap();
    store.update(|sim_world| end.finish(1001, sim_world));
    let first = request(&store);
    assert_eq!(first.player, 1);

    let (end, ai) = turn(&store, 2000);
    let mut replies = answer(&store, first);
    ai.replay(&store, &catalog, &files, &mut replies).unwrap();
    replies.finish().unwrap();
    store.update(|sim_world| end.finish(2001, sim_world));
    let pending = request(&store);
    assert_eq!(pending.seq, first.seq + 1);
    let mut bytes = Vec::new();
    assert!(store.inspect(|sim_world| next_game::next_save(
        store.as_ref(),
        CpHandle::from(player),
        &mut bytes,
        sim_world
    )));
    let save = next_save::decode(&bytes, 0).unwrap();
    // EELM contains a magic, version, and RNG state before the memory table.
    let mut at = 13;
    let Value::Map(values) = lua_value::decode(&save.memory, &mut at).unwrap() else { panic!("missing memory") };
    assert!(values.contains(&(OwnedKey::Str(b"answer".to_vec()), Value::Str(b"ready".to_vec()))));

    for (time, error) in [
        (3000, "AI replay catalog changed"),
        (4000, "stale AI replay turn"),
        (5000, "AI replay publication replaced"),
        (6000, "AI replay interpreter replaced"),
    ] {
        let (end, ai) = turn(&store, time);
        let slot = ai.input_tick();
        let mut replies = answer(&store, pending);
        let mut supplied = catalog.clone();
        match time {
            3000 => supplied[0].sees_all = true,
            4000 => store.update(World::note_tick),
            5000 => {
                let publication = PublishedWorld::standalone(header.rts, header.fields, header.options, header.options);
                store.update(|world| GameSession::publish(world, publication));
            }
            _ => {}
        }
        assert_eq!(ai.replay(&store, &supplied, &files, &mut replies), Err(error));
        assert!(replies.take(slot).unwrap().is_some());
        store.update(|sim_world| end.finish(time + 1, sim_world));
    }

    retire(&store, player);
}

fn retire(store: &WorldStore, player: PlayerHandle) {
    let mut retire = Some(PlayerRetirement::reset_scripts(player));
    while let Some(step) = retire {
        retire = store.update(|sim_world| step.advance(sim_world).continue_value().unwrap().resume(store, sim_world));
    }
}

#[derive(Debug, PartialEq, Eq)]
struct ScriptSave {
    strategy: Vec<u8>,
    units: Vec<u8>,
}

fn script_save(store: &WorldStore, player: PlayerHandle) -> ScriptSave {
    let cp = CpHandle::from(player);
    let mut saved = ScriptSave { strategy: Vec::new(), units: Vec::new() };
    assert!(store.inspect(|sim_world| next_game::next_save(store, cp, &mut saved.strategy, sim_world)));
    store.inspect(|sim_world| units_bind::units_save(store, cp, &mut saved.units, sim_world));
    assert!(!saved.units.is_empty());
    saved
}

fn config(enabled: bool) -> ClientConfig {
    ClientConfig {
        url: "offline".into(),
        key: String::new(),
        model: String::new(),
        enabled,
        timeout_s: 20,
        think: false,
        max_tokens: 300,
        temperature: 80,
        extra: String::new(),
    }
}

fn play(store: &Rc<WorldStore>, tick: u32, replies: &mut ReplyReplay) -> Vec<LlmRequest> {
    let catalog = [Entry { id: b"probe".to_vec(), script: b"probe".to_vec(), ..Default::default() }];
    use ee_sim::units::tick_driver::offline::{advance, Inputs as TickInputs, Scripts};
    store.update(|world| {
        world.install_legacy_physics(EeUnitsPhysicsSaved { ticks_to_process: 1, ..world.saved_physics() })
    });
    let scripts = Scripts { catalog: &catalog, civilizations: &Default::default(), replies };
    let input = TickInputs { scripts: Some(scripts), ..Default::default() };
    assert!(advance(store, input).unwrap().is_some());
    assert_eq!(store.inspect(World::tick_count), u64::from(tick));
    store
        .update(World::take_outputs)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|output| if let Output::Llm(request) = output { Some(request) } else { None })
        .collect()
}

#[test]
fn offline_admission_matches_a_separately_sampled_turn() {
    let body = "memory.time = ai.time(); memory.draw = ai.random(1000)";
    let (first, player) = session_with_micro(None, Some(body), false);
    let (second, other) = session_with_micro(None, Some(body), false);
    let catalog = [Entry { id: b"probe".to_vec(), script: b"probe".to_vec(), ..Default::default() }];
    let mut replies = ReplyReplay::default();
    for tick in 1..=2 {
        let (end, ai) = turn(&first, 0);
        ai.replay(&first, &catalog, &Default::default(), &mut ReplyReplay::default()).unwrap();
        first.update(|world| end.finish(0, world));
        assert!(play(&second, tick, &mut replies).is_empty());
        assert_eq!(script_save(&first, player), script_save(&second, other));
    }
    retire(&first, player);
    retire(&second, other);
}

#[test]
fn offline_admission_rejects_missing_scripts_before_advancing_micro() {
    use ee_sim::units::tick_driver::offline::{advance, Error, Inputs};
    let (store, player) = session_with_micro(None, Some("memory.draw = ai.random(1000)"), false);
    store.update(|world| {
        world.install_legacy_physics(EeUnitsPhysicsSaved { ticks_to_process: 1, ..world.saved_physics() })
    });
    let before = script_save(&store, player);
    assert_eq!(advance(&store, Inputs::default()).err(), Some(Error::MissingScripts));
    assert_eq!(script_save(&store, player), before);
    retire(&store, player);
}

#[test]
fn lua_chooses_a_human_tribute_recipient_from_the_active_roster() {
    use ee_sim::units::player_kind::EeUnitsPlayerKindTag;
    let script = r#"
        local seats = ai.players()
        for i = 1, #seats do
            local other = seats[i]
            if not other.me and other.human then
                ai.tribute(other.id, {food=7})
            end
        end
    "#;
    for published in [false, true] {
        let mut header = Box::<Header>::default();
        let (store, player) = session_with_micro(published.then_some(header.as_mut()), Some(script), false);
        let slots = [1, 2, 3].map(|slot| PlayerId::new(slot).unwrap());
        store.update(|world| {
            world.player_mut(slots[0]).unwrap().saved.resource_caps[2] = 20;
            for id in &slots[1..] {
                let mut p = Box::new(Player::new());
                p.rts.player_id = *id;
                p.lists = Some(Box::default());
                p.saved.resource_caps[2] = 0;
                // A staged controller may have only the typed kind or only
                // the legacy link. The active source selects exactly one.
                if *id == slots[1] {
                    p.kind.kind = EeUnitsPlayerKindTag::Human;
                } else {
                    p.objects.human_player = Some(world.name_player(&mut p));
                }
                if published {
                    header.rts.num_players = 4;
                    header.rts.players[id.index()] = Some(world.name_player(&mut p));
                    world.rts_record = header.rts;
                }
                world.set_player(*id, p);
                world.initialize_player_groups(*id);
            }
        });
        let (end, ai) = turn(&store, 500);
        let catalog = [Entry { id: b"probe".to_vec(), script: b"probe".to_vec(), ..Default::default() }];
        ai.replay(&store, &catalog, &Default::default(), &mut ReplyReplay::default()).unwrap();
        store.update(|sim_world| end.finish(501, sim_world));
        let food = store.inspect(|world| slots.map(|id| world.player(id).unwrap().saved.resource_caps[2]));
        assert_eq!(food, if published { [13, 0, 7] } else { [13, 7, 0] });
        retire(&store, player);
    }
}

#[test]
fn installed_lua_delivers_help_and_tribute_in_order_across_an_empty_slot() {
    check_diplomacy(true, true, None);
    check_diplomacy(false, true, None);
}

#[test]
fn installed_diplomacy_leaves_the_stance_unchanged_without_ally_lists() {
    check_diplomacy(false, false, None);
}

const POPULATION: PopulationRules =
    PopulationRules { player_limit: 30, deathmatch: true, lobby_difficulty: 0, wonders_to_win: 1 };

#[test]
fn diplomacy_with_a_population_wonder_requires_match_rules_or_a_live_header() {
    check_diplomacy(true, true, Some(false));
    check_diplomacy(false, true, Some(true));
    check_diplomacy(false, true, Some(false));
}

fn check_diplomacy(published: bool, ready: bool, wonder_with_rules: Option<bool>) {
    let mut header = Box::<Header>::default();
    let (store, player) = session(published.then_some(header.as_mut()));
    let sender = PlayerId::new(1).unwrap();
    let receiver = PlayerId::new(3).unwrap();
    let target = store.update(|world| {
        if wonder_with_rules == Some(true) {
            world.population_rules = Some(POPULATION);
        }
        let origin = world.player_mut(sender).unwrap();
        origin.saved.resource_caps[2] = 20;
        origin.saved.enemies[3] = 0;
        origin.rts.save_vis_map = true;
        let mut p = Box::new(Player::new_computer());
        p.rts.player_id = PlayerId::new(3).unwrap();
        p.rts.save_vis_map = true;
        p.lists = Some(Box::default());
        if wonder_with_rules.is_some() {
            p.fields.wonder_state.powers.push(ee_sim::unit_ids::WonderPower::Population);
        }
        p.saved.enemies[1] = 1;
        p.saved.resource_caps[2] = 0;
        let handle = world.name_player(&mut p);
        if published {
            p.objects.computer_player = Some(handle);
            header.rts.num_players = 4;
            header.rts.players[3] = Some(world.name_player(&mut p));
            world.rts_record = header.rts;
        }
        world.set_player(receiver, p);
        world.initialize_player_groups(receiver);
        handle
    });
    let cp = CpHandle::from(target);
    store.update(|sim_world| next_game::next_state_set_ai(store.as_ref(), cp, b"probe", sim_world));
    if ready {
        play(&store, 1, &mut ReplyReplay::default());
    } else {
        // Running players need their lists throughout the unit sweep.
        // Exercise the incomplete ally input only at the Lua boundary.
        let (end, ai) = turn(&store, 0);
        let lists = store.update(|world| world.player_mut(receiver).unwrap().lists.take());
        let catalog = [Entry { id: b"probe".to_vec(), script: b"probe".to_vec(), ..Default::default() }];
        ai.replay(&store, &catalog, &Default::default(), &mut ReplyReplay::default()).unwrap();
        store.update(|world| world.player_mut(receiver).unwrap().lists = lists);
        store.update(|sim_world| end.finish(0, sim_world));
    }
    let mut bytes = Vec::new();
    assert!(store.inspect(|sim_world| next_game::next_save(store.as_ref(), cp, &mut bytes, sim_world)));
    use ee_sim::ai::names::StrategyEventKind;
    let events = next_save::decode(&bytes, 0).unwrap().events;
    let stock = store.inspect(|world| [sender, receiver].map(|id| world.player(id).unwrap().saved.resource_caps[2]));
    let enemy = store.inspect(|world| world.player(sender).unwrap().saved.enemies[3]);
    retire(&store, player);
    retire(&store, target);
    assert_eq!(enemy, u32::from(ready && (published || wonder_with_rules != Some(false))));
    assert_eq!(stock, [9, 11]);
    assert_eq!(
        events.iter().map(|e| (e.kind(), e.subject(), e.count)).collect::<Vec<_>>(),
        [(StrategyEventKind::HelpRequest, 1, 20), (StrategyEventKind::Tribute, 1, 11)]
    );
}

#[test]
fn headerless_micro_rejects_a_mismatched_player_before_taking_the_reply() {
    let (store, player) = session(None);
    let request = play(&store, 1, &mut ReplyReplay::default()).remove(0);
    let (end, ai) = turn(&store, 2000);
    let slot = ai.input_tick();
    let mut replies = answer(&store, request.id);
    let catalog = [Entry { id: b"probe".to_vec(), script: b"probe".to_vec(), ..Default::default() }];
    let seat = PlayerId::new(1).unwrap();
    store.update(|world| world.player_mut(seat).unwrap().rts.player_id = PlayerId::new(2).unwrap());
    assert_eq!(ai.replay(&store, &catalog, &Default::default(), &mut replies), Err("AI replay computer slot mismatch"));
    assert!(replies.take(slot).unwrap().is_some());
    store.update(|world| world.player_mut(seat).unwrap().rts.player_id = seat);
    store.update(|sim_world| end.finish(2001, sim_world));
    retire(&store, player);
}

#[test]
fn scripted_replay_continues_in_a_fresh_world_with_a_pending_reply() {
    let mut header = Box::<Header>::default();
    let (live, player) = session(Some(&mut header));
    let first = play(&live, 1, &mut ReplyReplay::default());
    assert_eq!(first.len(), 1);
    let id = first[0].id;
    let mut early = ReplyReplay::from_capture(&record(2, id, b"first")).unwrap();
    let second = play(&live, 2, &mut early);
    early.finish().unwrap();
    assert_eq!(second.len(), 1);
    assert_eq!(second[0].id.seq, id.seq + 1);
    let bytes = live.inspect(ReplyCheckpoint::save).unwrap().encode().unwrap();
    for private in [second[0].url.as_bytes(), second[0].body.as_slice()] {
        assert!(!private.is_empty());
        assert!(!bytes.windows(private.len()).any(|part| part == private));
    }
    let checkpoint = ReplyCheckpoint::decode(&bytes).unwrap();
    assert_eq!(checkpoint.encode().unwrap(), bytes);
    let saved = script_save(&live, player);
    let clock = live.inspect(|world| world.saved_physics());
    let seed = live.inspect(|world| world.gameplay_seed());

    // A different arena installs the content independently. Restore the
    // production player save blocks, never the original Lua interpreter.
    // The restored store owns only the simulation player, no RTS header.
    let (resumed, other) = session(None);
    assert!(resumed.inspect(|world| ee_sim::world::WorldView::from_world(world).is_none()));
    assert_ne!(player, other);
    resumed.update(|world| world.install_legacy_physics(clock));
    resumed.update(|world| world.restore_gameplay_seed(seed));
    let cp = CpHandle::from(other);
    assert!(resumed.update(|sim_world| next_game::next_load(resumed.as_ref(), cp, &saved.strategy, sim_world)));
    resumed.update(|world| {
        assert!(units_bind::units_load(world, cp, &saved.units));
        assert_eq!(checkpoint.restore(world, config(false)), Err("AI replay client availability changed"));
        assert_eq!(world.tick_count(), 0);
        checkpoint.restore(world, config(true)).unwrap();
        assert_eq!(checkpoint.restore(world, config(true)), Err("AI replay requires a fresh world"));
    });

    // Delay one answer past the first post-restore poll. A cancellation
    // must also advance the poll cursor and allow another request.
    let mut tape = Vec::new();
    for (tick, offset, answer) in [(4, 1, &b"later"[..]), (5, 2, b""), (6, 3, b"last")] {
        tape.extend(record(tick, LlmRequestId { seq: id.seq + offset, ..id }, answer));
    }
    let mut a = ReplyReplay::from_capture(&tape).unwrap();
    let mut b = ReplyReplay::from_capture(&tape).unwrap();
    for tick in 3..=7 {
        let expected = play(&live, tick, &mut a);
        let actual = play(&resumed, tick, &mut b);
        assert_eq!(actual, expected, "outgoing request on tick {tick}");
        assert_eq!(actual.len(), usize::from((4..=6).contains(&tick)));
        let state = script_save(&resumed, other);
        assert_eq!(state, script_save(&live, player), "script memory, RNG and unit deadlines on tick {tick}");
        let saved = next_save::decode(&state.strategy, 0).unwrap();
        let mut at = 13;
        let Value::Map(values) = lua_value::decode(&saved.memory, &mut at).unwrap() else { panic!("missing memory") };
        for (field, expected) in [
            ("me", 1),
            ("time", i64::from(tick) * 500),
            ("roster", 1),
            ("units", 0),
            ("visible", 0),
            ("remembered", if tick < 5 { 42 } else { 0 }),
            ("width", 0),
        ] {
            assert!(
                values.contains(&(OwnedKey::Str(field.as_bytes().to_vec()), Value::Int(expected))),
                "{field} on tick {tick}"
            );
        }
        let (key, expected) = match tick {
            3 => ("previous", "first"),
            4 => ("answer", "later"),
            5 => ("answer", "cancelled"),
            6 => ("answer", "last"),
            _ => ("previous", "last"),
        };
        assert!(values.contains(&(OwnedKey::Str(key.as_bytes().to_vec()), Value::Str(expected.as_bytes().to_vec()))));
    }
    a.finish().unwrap();
    b.finish().unwrap();
    retire(&live, player);
    retire(&resumed, other);
}

fn unstarted_seat(scenario: bool) -> (Rc<WorldStore>, PlayerHandle) {
    use ee_sim::{ai::next_game::schedule, cp::placement::EeCpPlacementObj, world::Map};
    let slot = PlayerId::new(1).unwrap();
    let (store, player) = session(None);
    store.update(|world| {
        let mut data = ee_data::tables::SimulationData::default();
        data.rules.game_options.difficulties.resize(2, Default::default());
        data.rules.game_options.difficulties[0].ai_cheats = 0;
        data.rules.game_options.difficulties[1].ai_cheats = 2 | 8; // reveal and starting resources
        world.install_data(data.into());
        let mut map = Box::new(Map::new(1.));
        map.rts.size = 2;
        map.fields.map_characteristics = MapCharacteristics::WATERLESS;
        map.set_player_count(2);
        map.reserve_tiles(4);
        map.reset_grid(4);
        for y in 0..2 {
            for x in 0..2 {
                let (tile, _) = map.take_next_tile(0.).unwrap();
                map.set_grid_slot(x, y, Some(tile));
            }
        }
        world.install_map(map);
        let tech = world.tech_mut();
        let tree = tech.new_tree();
        tech.prepare_epoch(tree, 0);
        tech.finish_database(tree, 1);
        tech.tree_mut(tree).unwrap().current_epoch = 0;
        let p = world.player_mut(slot).unwrap();
        p.objects.technologies = Some(tree);
        p.saved.resource_caps[5] = 12;
        p.saved.resource_caps[6] = 34;
        if scenario {
            p.names.civilization_file = ee_sim::units::player_objects::CivilizationFile::allocated();
            p.names.civilization_file.assign_bytes(b"original");
        }
        let cp = p.computer_mut().unwrap();
        cp.fields.is_started = false;
        cp.fields.extra_resources = 7;
        cp.fields.lists = Some(Box::default());
        cp.objects.placement = Some(Arc::new(EeCpPlacementObj::new(player)));
        assert!(schedule::start_installed_players(world).is_err());
        world.population_rules = Some(PopulationRules { lobby_difficulty: 1, ..POPULATION });
        world.standalone_options = Some(EeAppOptionsFields {
            load_type: u32::from(scenario),
            is_scenario_game: scenario,
            ..Default::default()
        });
        assert!(schedule::restore_installed_players(world, Default::default()).is_err());
    });
    (store, player)
}

#[test]
fn restored_inactive_seat_defers_only_its_first_start_until_activation() {
    use ee_sim::{ai::next_game::schedule, cp::player_ops::set_active_in};
    let slot = PlayerId::new(1).unwrap();
    for started in [false, true] {
        let (store, player) = unstarted_seat(true);
        store.update(|world| {
            set_active_in(world, player, false);
            let cp = world.player_mut(slot).unwrap().computer_mut().unwrap();
            cp.fields.is_started = started;
            let placement = cp.objects.placement.take();
            assert!(schedule::restore_installed_players(world, Default::default()).is_err());
            world.player_mut(slot).unwrap().computer_mut().unwrap().objects.placement = placement;
            schedule::restore_installed_players(world, Default::default()).unwrap();
        });
        // At 2 Hz, ticks 1 and 3 must both consume the inactive seat's turn.
        for tick in 1..=3 {
            assert!(play(&store, tick, &mut ReplyReplay::default()).is_empty());
            store.inspect(|world| {
                let p = world.player(slot).unwrap();
                assert_eq!(p.computer().unwrap().fields.is_started, started);
                assert_eq!(&p.saved.resource_caps[5..=6], &[12, 34]);
            });
        }
        assert_eq!(store.inspect(schedule::snapshot).next_time, 2500);
        store.update(|world| set_active_in(world, player, true));
        for tick in 4..=7 {
            play(&store, tick, &mut ReplyReplay::default());
            store.inspect(|world| {
                let p = world.player(slot).unwrap();
                assert_eq!(p.computer().unwrap().fields.is_started, started || tick >= 5);
                let expected = if started || tick < 5 { [12, 34] } else { [19, 41] };
                assert_eq!(&p.saved.resource_caps[5..=6], &expected);
                assert_eq!(p.names.civilization_file.bytes_vec(), b"original");
            });
        }
        retire(&store, player);
    }
}

#[test]
fn fresh_seats_apply_installed_difficulty_and_civilization_once() {
    use ee_sim::ai::next_game::schedule;
    let slot = PlayerId::new(1).unwrap();
    for scenario in [false, true] {
        let (store, player) = unstarted_seat(scenario);
        store.update(schedule::start_installed_players).unwrap();
        let mut chosen = None;
        for tick in 1..=3 {
            play(&store, tick, &mut ReplyReplay::default());
            store.inspect(|world| {
                let p = world.player(slot).unwrap();
                assert!(p.computer().unwrap().fields.is_started);
                assert_eq!(&p.saved.resource_caps[5..=6], &[19, 41]);
                assert_eq!(world.map().unwrap().tile(1, 1).unwrap().visibility(1), 1);
                let name = p.names.civilization_file.bytes_vec();
                if scenario {
                    assert_eq!(name, b"original");
                } else {
                    assert!(matches!(
                        name.as_slice(),
                        b"Babylon" | b"Kingdom of Israel" | b"Assyrian Empire" | b"Byzantine Rome"
                    ));
                }
                assert_eq!(chosen.get_or_insert_with(|| name.clone()), &name);
            });
        }
        assert!(store.update(schedule::start_installed_players).is_err());
        retire(&store, player);
    }
}

#[test]
fn restored_strategy_uses_installed_resources_and_commits_the_same_actions() {
    use ee_sim::{
        ai::next_game::schedule, cp::placement::EeCpPlacementObj, units::world_save::SavedSchedule, world::Unit,
    };
    let mut header = Box::<Header>::default();
    header.options.epoch_end = 1;
    header.options.resources = 4;
    header.rts.player_population_limit = 30;
    let (live, player) = session(Some(&mut header));
    let (restored, other) = session(None);
    restored.update(|world| {
        world.population_rules = Some(POPULATION);
        world.standalone_options = Some(header.options);
    });
    // A published match must not read staged options.
    live.update(|world| {
        world.population_rules = Some(PopulationRules { player_limit: 1, deathmatch: false, ..POPULATION });
        world.standalone_options = Some(EeAppOptionsFields::default());
    });
    let slot = PlayerId::new(1).unwrap();
    for store in [&live, &restored] {
        store.update(|world| {
            let rules = ee_data::tables::EeDataGameVariantFields {
                epoch_cost_factor: 1.,
                first_epoch_cost_factor: 1.,
                second_epoch_cost_factor: 1.,
                ..Default::default()
            };
            world.install_data(ee_data::tables::SimulationData { variants: vec![rules], ..Default::default() }.into());
            let tree = world.tech_mut().new_tree();
            for i in 0..3 {
                world.tech_mut().prepare_epoch(tree, i);
            }
            world.tech_mut().finish_database(tree, 3);
            world.tech_mut().tree_mut(tree).unwrap().end_epoch = 2;
            let mut unit = Box::new(Unit::new(false));
            unit.rts.object_kind = ee_sim::units::kinds::ObjectKind::Unit;
            unit.rts.player = Some(slot);
            unit.unit.hit_points = 10;
            let (_, head) = world.units_mut().insert(unit, false);
            let p = world.player_mut(slot).unwrap();
            p.objects.first_unit = Some(head);
            p.objects.technologies = Some(tree);
            p.saved.resource_caps[5] = 10_000;
            p.saved.resource_caps[3] = 0;
            p.saved.resource_trade[1] = 0;
            p.rts.slot = 7;
            p.fields.population_limit_bonus = 1;
            let handle = p.handle();
            let cp = p.computer_mut().unwrap();
            cp.fields.is_started = true;
            cp.fields.lists = Some(Box::default());
            cp.fields.population_cap = 0;
            cp.fields.next_population_time = 0;
            cp.objects.placement = Some(Arc::new(EeCpPlacementObj::new(handle)));
        });
    }
    live.update(schedule::collect_computer_players);
    // Reject a saved cursor from a different roster without scheduling a turn.
    let invalid = SavedSchedule { next_player: 1, next_time: 0 };
    assert!(restored.update(|world| schedule::restore_installed_players(world, invalid)).is_err());
    restored.update(|world| schedule::restore_installed_players(world, SavedSchedule::default())).unwrap();

    for (tick, food) in [(1u32, 11), (2, 22), (3, 33)] {
        for store in [&live, &restored] {
            store.update(|world| world.player_mut(slot).unwrap().saved.resource_caps[2] = food);
        }
        // A published seat writes the due activity report. The installed
        // one skips it. Both must finish the strategy and commit just once.
        let traced_turn = |store: &Rc<WorldStore>| {
            let (end, ai) = turn_with_log(store, 0, true);
            let catalog = [Entry { id: b"probe".to_vec(), script: b"probe".to_vec(), ..Default::default() }];
            ai.replay(store, &catalog, &Default::default(), &mut ReplyReplay::default()).unwrap();
            store.update(|sim_world| end.finish(0, sim_world));
            assert_eq!(store.inspect(World::tick_count), u64::from(tick));
            store
                .update(World::take_outputs)
                .unwrap_or_default()
                .into_iter()
                .filter_map(|o| if let Output::Llm(r) = o { Some(r) } else { None })
                .collect::<Vec<_>>()
        };
        assert_eq!(traced_turn(&live), traced_turn(&restored));
        assert_eq!(live.inspect(schedule::snapshot), restored.inspect(schedule::snapshot));
        for store in [&live, &restored] {
            store.inspect(|world| {
                let player = world.player(slot).unwrap();
                assert_eq!(player.saved.resource_caps[3], 500);
                assert_eq!(player.saved.resource_trade[1], 500);
                assert_eq!(player.rts.slot, 7);
            });
        }
        let saved = script_save(&restored, other);
        assert_eq!(saved, script_save(&live, player));
        let limits = units_save::EeAiUnitsLimits { max_events: 0, max_remembered: 1, max_trades: 0 };
        let units = units_save::decode(&saved.units, &limits).unwrap();
        assert_eq!(units.memory_ms, 31_000);
        assert_eq!(units.reflex_danger, tick == 3);
        // At 2 Hz the AI runs on ticks one and three. The skipped turn's
        // food stock must never produce a mark.
        let marks: Vec<_> = units.marks.iter().map(|m| (m.x, m.y, m.value, m.until)).collect();
        let expected = [(1, 1, 11, 5500), (1, 2, 33, 6500)];
        assert_eq!(marks, &expected[..if tick == 3 { 2 } else { 1 }]);
        let state = next_save::decode(&saved.strategy, 0).unwrap();
        assert_eq!(state.income_steps, if tick == 3 { 2 } else { 1 });
        let mut at = 13;
        let Value::Map(values) = lua_value::decode(&state.memory, &mut at).unwrap() else {
            panic!("missing strategy memory")
        };
        assert!(values.contains(&(OwnedKey::Str(b"end_epoch".to_vec()), Value::Int(1))));
        assert!(values.contains(&(OwnedKey::Str(b"limit".to_vec()), Value::Int(31))));
        assert!(values.contains(&(OwnedKey::Str(b"dm".to_vec()), Value::Bool(true))));
        assert!(values.contains(&(OwnedKey::Str(b"tuning_epoch".to_vec()), Value::Int(1))));
        assert!(values.contains(&(OwnedKey::Str(b"observed".to_vec()), Value::Int(if tick == 3 { 1500 } else { 500 }))));
    }
    retire(&live, player);
    retire(&restored, other);

    assert_ne!(restored.inspect(schedule::snapshot), SavedSchedule::default());
    restored.update(World::clear);
    assert_eq!(restored.inspect(schedule::snapshot), SavedSchedule::default());
}

fn resource_on_map(world: &mut World) -> UnitHandle {
    use ee_sim::{
        ids::{ClassId, TilePos},
        units::kinds::ObjectKind,
        world::{Unit, UnitClass},
    };
    let gaia = PlayerId::new(0).unwrap();
    let class = ClassId::new(3);
    let mut row = UnitClass::new();
    row.fields.unit_type = ClassId::new(3);
    world.unit_classes_mut().insert(class, row);
    let mut resource = Box::new(Unit::new(false));
    resource.rts.object_kind = ObjectKind::Unit;
    resource.rts.unit_id = 7;
    resource.rts.player = Some(gaia);
    resource.rts.is_valid = true;
    let middle = (world.map().unwrap().size() / 2) as u16;
    resource.rts.tile = Some(TilePos::new(middle, middle));
    resource.rts.tile_xy = Some([i32::from(middle), i32::from(middle)]);
    resource.unit.unit_class = Some(class);
    resource.unit.hit_points = 1;
    resource.unit.resource_type = ResourceType::WOOD;
    resource.unit.resource_amount = 275;
    let (_, handle) = world.units_mut().insert(resource, false);
    let mut neutral = Box::new(Player::new());
    neutral.lists = Some(Box::default());
    world.set_player(gaia, neutral);
    world.initialize_player_groups(gaia);
    handle
}

fn install_resource(world: &mut World) -> UnitHandle {
    let handle = resource_on_map(world);
    let neutral = world.player_mut(PlayerId::new(0).unwrap()).unwrap();
    neutral.buckets[7].first = Some(handle);
    neutral.buckets[7].count = 1;
    neutral.objects.first_unit = Some(handle);
    neutral.objects.last_unit = neutral.objects.first_unit;
    handle
}

#[test]
fn installed_resource_queries_respect_exploration_and_read_gaia_from_slot_zero() {
    use ee_sim::world::Map;
    let (store, player) = session(None);
    store.update(|world| {
        let me = world.player_mut(PlayerId::new(1).unwrap()).unwrap().computer_mut().unwrap();
        me.fields.lists = Some(Box::default());
        me.fields.lists_mut().zones.push(Default::default());
        let mut map = Box::new(Map::new(1.));
        map.rts.size = 1;
        map.reserve_tiles(1);
        map.reset_grid(1);
        let (tile, _) = map.take_next_tile(0.).unwrap();
        map.set_grid_slot(0, 0, Some(tile));
        map.tile_mut(0, 0).unwrap().set_terrain_type(TerrainType::ROUGH_GRASS);
        world.install_map(map);
        install_resource(world);
    });
    for tick in 1..=2 {
        store.update(|w| w.player_mut(PlayerId::new(1).unwrap()).unwrap().rts.sees_all = tick == 2);
        play(&store, tick, &mut ReplyReplay::default());
        let saved = script_save(&store, player);
        let state = next_save::decode(&saved.strategy, 0).unwrap();
        let mut at = 13;
        let Value::Map(values) = lua_value::decode(&state.memory, &mut at).unwrap() else { panic!("missing memory") };
        assert!(values.contains(&(OwnedKey::Str(b"terrain".to_vec()), Value::Int(if tick == 1 { -1 } else { 6 }))));
        assert!(values.contains(&(OwnedKey::Str(b"fog".to_vec()), Value::Bool(tick == 1))));
        assert!(values.contains(&(OwnedKey::Str(b"edge".to_vec()), Value::Bool(true))));
        let stock = if tick == 1 { 0 } else { 275 };
        let blocked = if tick == 1 { "unexplored" } else { "danger" };
        for (name, reason) in [("blocked", blocked), ("unsafe", "danger")] {
            assert!(values.contains(&(OwnedKey::Str(name.as_bytes().to_vec()), Value::Str(reason.as_bytes().to_vec()))));
        }
        for (name, value) in [("patches", i64::from(tick == 2)), ("stock", stock), ("column", stock), ("power", 0)] {
            assert!(
                values.contains(&(OwnedKey::Str(name.as_bytes().to_vec()), Value::Int(value))),
                "{name} tick {tick}"
            );
        }
    }
    retire(&store, player);
}

#[test]
fn remembered_armed_filter_uses_known_types_before_applying_the_limit() {
    use ee_sim::{
        ids::ClassId,
        world::{UnitClass, UnitClassUpgrade},
    };
    // The contacts have gone out of sight. There are no live enemy units
    // to query, only the saved types and the observer's own class data.
    let (store, player) = session_with_micro(
        None,
        Some(
            r#"
            local threats = ai.memory{enemy=true, armed=true, limit=1}
            local quiet = ai.memory{armed=false}
            memory.order = #threats == 1 and threats[1].id == 43
                and #quiet == 1 and quiet[1].id == 42
            memory.invalid = #ai.memory{} == 3 and #ai.seen{} == 0
                and #ai.memory{armed=true} == 1
                and #ai.memory{armed=true, buildings=true} == 0
            "#,
        ),
        false,
    );
    store.update(|world| {
        let mut upgrades = Vec::new();
        for (id, attack) in [(0, 0.), (1, 6.)] {
            let class = ClassId::new(id);
            world.unit_classes_mut().insert(class, UnitClass::new());
            let mut upgrade = UnitClassUpgrade::new(Some(class));
            upgrade.fields.attack = attack;
            upgrades.push(Some(world.register_upgrade(upgrade)));
        }
        world.player_by_handle_mut(player).unwrap().objects.upgrades = upgrades;
        let contact = units_save::EeAiUnitsRemembered { id: 42, player: 2, hit_points: 10, ..Default::default() };
        let initial = units_save::UnitsSave {
            memory: vec![
                units_save::EeAiUnitsRemembered { building: 1, ..contact },
                units_save::EeAiUnitsRemembered { id: 43, unit_type: 1, ..contact },
                units_save::EeAiUnitsRemembered { id: 44, unit_type: 2, ..contact },
            ],
            memory_ms: 2000,
            ..Default::default()
        };
        assert!(units_bind::units_load(world, CpHandle::from(player), &units_save::encode(&initial)));
    });
    run_order_probe(&store, player, true);
    retire(&store, player);
}

#[test]
fn portable_danger_grid_survives_between_scans_and_is_local_to_the_match() {
    use ee_sim::{
        ai::units_bind::checkpoint,
        ids::ClassId,
        world::{Map, UnitClass, UnitClassUpgrade},
    };
    fn match_with_attack(attack: f32) -> (Rc<WorldStore>, PlayerHandle) {
        let (store, player) = session(None);
        store.update(|world| {
            let mut map = Box::new(Map::new(1.));
            map.rts.size = 8;
            map.reset_grid(64);
            world.install_map(map);
            let class = ClassId::new(0);
            world.unit_classes_mut().insert(class, UnitClass::new());
            let mut upgrade = UnitClassUpgrade::new(Some(class));
            upgrade.fields.attack = attack;
            let mut opponent = Box::new(Player::new());
            opponent.lists = Some(Box::default());
            opponent.rts.player_id = PlayerId::new(2).unwrap();
            opponent.objects.upgrades = vec![Some(world.register_upgrade(upgrade))];
            world.set_player(PlayerId::new(2).unwrap(), opponent);
            world.initialize_player_groups(PlayerId::new(2).unwrap());
            let initial = units_save::UnitsSave {
                memory: vec![units_save::EeAiUnitsRemembered {
                    id: 42,
                    player: 2,
                    hit_points: 10,
                    ..Default::default()
                }],
                trades: vec![[0, 0, 130, 10]],
                memory_ms: 2000,
                ..Default::default()
            };
            assert!(units_bind::units_load(world, CpHandle::from(player), &units_save::encode(&initial)));
        });
        (store, player)
    }

    fn assert_layers(store: &WorldStore, player: PlayerHandle, threat: i64) {
        let saved = script_save(store, player);
        let state = next_save::decode(&saved.strategy, 0).unwrap();
        let mut at = 13;
        let Value::Map(values) = lua_value::decode(&state.memory, &mut at).unwrap() else { panic!("missing memory") };
        for (name, value) in [("threat", threat), ("influence", -10 * threat), ("lost", 12)] {
            assert!(
                values.contains(&(OwnedKey::Str(name.as_bytes().to_vec()), Value::Int(value))),
                "{name} expected {value}: {values:?}"
            );
        }
    }

    let slot = PlayerId::new(1).unwrap();
    let (original, player) = match_with_attack(8.);
    let (parallel, other) = match_with_attack(16.);
    play(&original, 1, &mut ReplyReplay::default());
    play(&parallel, 1, &mut ReplyReplay::default());
    assert_layers(&original, player, 6);
    assert_layers(&parallel, other, 12);
    let bytes = original.inspect(|w| checkpoint::save(w, slot)).unwrap();
    let game = original.inspect(|w| checkpoint::save_player(original.as_ref(), w, CpHandle::from(player))).unwrap();
    assert_eq!(game, bytes);
    let saved = script_save(&original, player);
    assert_ne!(game, saved.units);

    // A 3 by 5 mesh occupies an 8 by 8 tile grid. During game load the
    // path manager has not yet been installed for that grid.
    let (staged, pending) = match_with_attack(8.);
    let seat = CpHandle::from(pending);
    staged.update(|world| {
        world.map_mut().unwrap().configure_dimensions(ee_sim::world::map::GridHeader {
            width: 3,
            height: 5,
            players: 3,
        });
        assert!(checkpoint::restore_player(world, seat, &game));
    });
    assert_eq!(staged.inspect(|w| checkpoint::save_player(staged.as_ref(), w, seat)).unwrap(), game);
    retire(&staged, pending);

    let replies = original.inspect(ReplyCheckpoint::save).unwrap();
    let (resumed, restored) = match_with_attack(8.);
    let cp = CpHandle::from(restored);
    assert!(resumed.update(|sim_world| next_game::next_load(resumed.as_ref(), cp, &saved.strategy, sim_world)));
    resumed.update(|world| world.install_legacy_physics(original.inspect(|world| world.saved_physics())));
    resumed.update(|world| world.restore_gameplay_seed(original.inspect(|world| world.gameplay_seed())));
    resumed.update(|world| {
        let before = checkpoint::save(world, slot).unwrap();
        for end in [0, 5, 13, bytes.len() - 1] {
            assert!(!checkpoint::restore(world, slot, &bytes[..end]));
            assert_eq!(checkpoint::save(world, slot).unwrap(), before);
        }
        // The game loads through a player handle before publishing the roster.
        // Restoring a pre-0.292 block still clears any previous sample.
        assert!(checkpoint::restore(world, slot, &bytes));
        assert!(checkpoint::restore_player(world, cp, &saved.units));
        assert_eq!(checkpoint::save(world, slot).unwrap(), saved.units);
        let mut wrong_width = game.clone();
        wrong_width[5..9].copy_from_slice(&3_i32.to_le_bytes());
        let mut bad_threat = game.clone();
        bad_threat[13..17].copy_from_slice(&30_001_i32.to_le_bytes());
        for invalid in [&wrong_width, &bad_threat] {
            assert!(!checkpoint::restore_player(world, cp, invalid));
            assert_eq!(checkpoint::save(world, slot).unwrap(), saved.units);
        }
        assert!(checkpoint::restore_player(world, cp, &game));
        replies.restore(world, config(true)).unwrap();
        assert_eq!(checkpoint::save(world, slot).unwrap(), bytes);
    });
    // Tick 2 reuses the previous sample. Tick 3 ages the remembered enemy.
    for (tick, threat) in [(2, 6), (3, 2), (4, 2), (5, 0)] {
        play(&resumed, tick, &mut ReplyReplay::default());
        play(&parallel, tick, &mut ReplyReplay::default());
        play(&original, tick, &mut ReplyReplay::default());
        assert_layers(&parallel, other, 2 * threat);
        assert_layers(&resumed, restored, threat);
        assert_eq!(script_save(&resumed, restored), script_save(&original, player));
        assert_eq!(resumed.inspect(|w| checkpoint::save(w, slot)), original.inspect(|w| checkpoint::save(w, slot)));
    }
    retire(&original, player);
    retire(&parallel, other);
    retire(&resumed, restored);
}

#[test]
fn installed_enemy_near_respects_permission_diplomacy_health_and_search_timer() {
    use ee_sim::{
        ids::{ClassId, TilePos, UnitId},
        units::kinds::ObjectKind,
        world::{Map, Unit, UnitClass, UnitClassUpgrade},
    };
    for sees_all in [false, true] {
        let (store, player) = session(None);
        let me = PlayerId::new(1).unwrap();
        let key = store.update(|world| {
            let other = PlayerId::new(2).unwrap();
            let mut enemy = Box::new(Player::new());
            enemy.rts.player_id = PlayerId::new(2).unwrap();
            enemy.lists = Some(Box::default());
            world.set_player(other, enemy);
            world.initialize_player_groups(other);
            let class = ClassId::new(3);
            let mut row = UnitClass::new();
            row.fields.unit_type = ClassId::new(3);
            row.fields.category = EEUnitCategory::kUnitCategoryLand;
            row.fields.max_velocity = 1.;
            row.fields.terrain_types[9] = true;
            row.fields.influence = 7;
            world.unit_classes_mut().insert(class, row);
            let mut stats = UnitClassUpgrade::new(Some(class));
            // The upgrade overrides the class. It crosses forest, not cliff.
            stats.fields.terrain_mask = 1 << 14;
            stats.fields.attack = 2.;
            let mut unit = Box::new(Unit::new(true));
            unit.rts.object_kind = ObjectKind::ComplexUnit;
            unit.rts.unit_id = 0x0200_0007;
            unit.rts.player = Some(other);
            unit.rts.is_valid = true;
            unit.rts.tile = Some(TilePos::new(2, 2));
            unit.rts.tile_xy = Some([2, 2]);
            unit.rts.tile_node = Some(UnitId::from_parts(1, u32::MAX));
            unit.unit.unit_class = Some(class);
            let stats = Some(world.register_upgrade(stats));
            unit.unit.stats = stats;
            unit.unit.hit_points = 25;
            let (key, handle) = world.units_mut().insert(unit, false);
            world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
            let bucket = &mut world.player_mut(other).unwrap().buckets[7];
            bucket.first = Some(handle);
            bucket.count = 1;
            let mut attacker = Box::new(Unit::new(true));
            attacker.rts.object_kind = ObjectKind::ComplexUnit;
            attacker.rts.unit_id = 0x0100_0001;
            attacker.rts.player = Some(me);
            attacker.rts.is_valid = true;
            attacker.rts.tile_xy = Some([2, 2]);
            attacker.unit.unit_class = Some(class);
            attacker.unit.stats = stats;
            attacker.unit.hit_points = 20;
            world.units_mut().add_holder(key).unwrap();
            attacker.complex.last_attacker = Some(key);
            let (soldier, own) = world.units_mut().insert(attacker, false);
            world.units_mut().get_mut(soldier).unwrap().unit.complex_unit = Some(soldier);
            let bucket = &mut world.player_mut(me).unwrap().buckets[1];
            bucket.first = Some(own);
            bucket.count = 1;
            let mut map = Box::new(Map::new(1.));
            map.rts.size = 9;
            map.reserve_tiles(1);
            map.reset_grid(81);
            let (tile, _) = map.take_next_tile(0.).unwrap();
            map.set_grid_slot(2, 2, Some(tile));
            map.init_unit_regions(3, 3);
            map.unit_regions_mut().unwrap().add(0, 0, Some(handle));
            // An armed carcass still occupies the same region. When the live
            // enemy stops searching at 2000 ms the site must become available.
            let mut carcass = Box::new(Unit::new(true));
            carcass.rts.object_kind = ObjectKind::ComplexUnit;
            carcass.rts.is_valid = true;
            carcass.rts.tile_xy = Some([2, 2]);
            carcass.unit.unit_class = Some(class);
            carcass.unit.stats = stats;
            carcass.unit.hit_points = 0;
            carcass.complex.target_search_timer = 0;
            let (_, dead) = world.units_mut().insert(carcass, false);
            map.unit_regions_mut().unwrap().add(0, 0, Some(dead));
            world.install_map(map);
            key
        });
        let catalog = [Entry { id: b"probe".to_vec(), script: b"probe".to_vec(), sees_all, ..Default::default() }];
        for (ms, war, timer, near) in [(1000, 1, 60000, sees_all), (2000, 1, 60001, false), (3000, 0, 0, false)] {
            store.update(|world| {
                world.player_mut(me).unwrap().saved.enemies[2] = war;
                world.player_mut(me).unwrap().rts.sees_all = ms == 2000;
                world.units_mut().get_mut(key).unwrap().complex.target_search_timer = timer;
            });
            let (end, ai) = turn(&store, ms);
            ai.replay(&store, &catalog, &Default::default(), &mut ReplyReplay::default()).unwrap();
            store.update(|sim_world| end.finish(ms + 1, sim_world));
            let saved = script_save(&store, player);
            let state = next_save::decode(&saved.strategy, 0).unwrap();
            let mut at = 13;
            let Value::Map(values) = lua_value::decode(&state.memory, &mut at).unwrap() else {
                panic!("missing memory")
            };
            // Ordinary visibility reveals the attacker but only an alliance
            // grants access to the other unit's stance, even through fog.
            for (field, visible) in
                [("crosses", true), ("identifies", ms != 1000), ("recognizes", ms != 1000), ("shares", war == 0)]
            {
                assert!(
                    values.contains(&(OwnedKey::Str(field.as_bytes().to_vec()), Value::Bool(visible))),
                    "field {field} ms {ms}: {values:?}"
                );
            }
            // The through-fog influence permission never authorizes an attack.
            // Visible but unregistered targets and allies also refuse the order.
            let reason = if ms == 1000 { "not_seen" } else { "bad_argument" };
            assert!(
                values.contains(&(OwnedKey::Str(b"attack_reason".to_vec()), Value::Str(reason.as_bytes().to_vec()))),
                "{values:?}"
            );
            assert!(
                values.contains(&(OwnedKey::Str(b"near".to_vec()), Value::Bool(near))),
                "sees_all {sees_all} ms {ms}: {values:?}"
            );
        }
        retire(&store, player);
    }
}

#[test]
fn installed_placement_uses_the_worker_footprint_and_remembered_threats() {
    use ee_sim::app::storm::{StormContinent, StormSector, StormTerrain};
    use ee_sim::astar::continent_grid::TilePoint;
    use ee_sim::cp::placement::EeCpPlacementObj;
    for (terrain, threatened) in [(false, false), (true, false), (true, true)] {
        let (store, player, worker) = citizen_session(14, false);
        store.update(|world| {
            let p = world.player_by_handle_mut(player).unwrap();
            let mut sites = EeCpPlacementObj::new(player);
            sites.town = Some([7, 7]);
            p.computer_mut().unwrap().objects.placement = Some(Arc::new(sites));
            world.units_mut().get_by_handle_mut(worker).unwrap().rts.tile = Some(ee_sim::ids::TilePos::new(2, 2));
            if terrain {
                StormTerrain {
                    continents: &[StormContinent {
                        category: ContinentCategory::Land,
                        tiles: &[TilePoint { x: 2, y: 2 }],
                    }],
                    sectors: &[StormSector { center: [2, 2], location: [2, 2], kind: TileKind::Land, neighbors: &[] }],
                    grid: &[1; 14 * 14],
                }
                .install(world)
                .unwrap();
            }
        });
        if threatened {
            let mut save = next_save::decode(&script_save(&store, player).strategy, 0).unwrap();
            save.threats.push(next_save::EeAiNextSpot { player: 2, x: 7, y: 7, time: 0, unit: 0x0200_0001 });
            save.threats_time = 0;
            assert!(store.update(|sim_world| next_game::next_load(
                store.as_ref(),
                CpHandle::from(player),
                &next_save::encode(&save),
                sim_world
            )));
        }
        play(&store, 1, &mut ReplyReplay::default());
        let state = next_save::decode(&script_save(&store, player).strategy, 0).unwrap();
        let mut at = 13;
        let Value::Map(values) = lua_value::decode(&state.memory, &mut at).unwrap() else { panic!("missing memory") };
        let safe = terrain && !threatened;
        for (key, expected) in [("adjacent", safe), ("ring", safe), ("refused", !safe)] {
            assert!(
                values.contains(&(OwnedKey::Str(key.as_bytes().to_vec()), Value::Bool(expected))),
                "terrain {terrain}, threat {threatened}: {values:?}"
            );
        }
        retire(&store, player);
    }
}

/// A load collects the shore tiles, so a game that was never loaded must have them too when it looks for a dock's site.
#[test]
fn the_first_search_for_a_dock_collects_the_shore_tiles() {
    use ee_sim::cp::placement::EeCpPlacementObj;
    let dock = known::unit::B_DOCK;
    let house = r#"ai.place(33, "classic")"#.to_owned();
    for (script, collected) in [(house, false), (format!(r#"ai.place({}, "classic")"#, dock.raw()), true)] {
        let (store, player, _) = citizen_with_micro(12, false, Some(&script));
        store.update(|world| {
            let mut sites = EeCpPlacementObj::new(player);
            sites.town = Some([2, 2]);
            let p = world.player_by_handle_mut(player).unwrap();
            p.computer_mut().unwrap().objects.placement = Some(Arc::new(sites));
            // The town needs a continent under it. (StormTerrain's regions are only for sampling: they give a tile none.)
            graph::install(world, 12);
        });
        let (end, ai) = turn(&store, 500);
        let catalog = [Entry { id: b"probe".to_vec(), script: b"probe".to_vec(), ..Default::default() }];
        ai.replay(&store, &catalog, &Default::default(), &mut ReplyReplay::default()).unwrap();
        store.update(|sim_world| end.finish(501, sim_world));
        store.inspect(|world| {
            let p = world.player_by_handle(player).unwrap();
            let sites = p.computer().unwrap().objects.placement.as_ref().unwrap();
            assert_eq!(sites.rust.site_tiles_collected, collected, "{script}");
        });
        retire(&store, player);
    }
}

#[test]
fn installed_aircraft_choose_a_reachable_holding_side_before_drawing_a_tie_break() {
    use ee_sim::{
        ids::ClassId,
        units::{cls_carrier_host::airplane_circle_side, kinds::ObjectKind},
        world::{Map, Unit, UnitClass, UnitClassUpgrade},
    };
    let mut world = World::new();
    let mut map = Box::new(Map::new(1.));
    map.rts.size = 12;
    map.terrain.create_flat_mesh(6, 6);
    map.terrain.set_is_space(6, 6, true);
    map.reserve_tiles(144);
    map.reset_grid(144);
    for y in 0..12 {
        for x in 0..12 {
            let (idx, _) = map.take_next_tile(0.).unwrap();
            map.set_grid_slot(x, y, Some(idx));
        }
    }
    world.install_map(map);
    graph::install(&mut world, 12);
    world.set_standalone_rate(2, 1.);
    let id = ClassId::new(1);
    let mut class = UnitClass::new();
    class.fields.category = ee_sim::unit_ids::EEUnitCategory::kUnitCategoryAirplane;
    class.fields.domains = Domains::AIR;
    world.unit_classes_mut().insert(id, class);
    let mut stats = UnitClassUpgrade::new(Some(id));
    stats.fields.max_velocity = 2.;
    stats.fields.max_angular_velocity = 1.;
    stats.fields.terrain_mask = 1 << 12;
    let mut unit = Box::new(Unit::new(true));
    unit.rts.object_kind = ObjectKind::ComplexUnit;
    unit.rts.tile_xy.get_or_insert_default()[1] = 6;
    unit.unit.stats = Some(world.register_upgrade(stats));
    unit.unit.unit_class = Some(id);
    unit.physical_model.location = ee_base::math::types::GeTransformation::IDENTITY;
    unit.physical_model.location.m[1][3] = 6.5;
    let (key, handle) = world.units_mut().insert(unit, false);
    world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
    let store = WorldStore::new(world);
    store.update(|world| world.restore_gameplay_seed(123));
    for (x, side) in [(0, Some(TurnOrder::Left)), (11, Some(TurnOrder::Right)), (5, None)] {
        store.update(|world| {
            let plane = world.units_mut().get_mut(key).unwrap();
            plane.rts.tile_xy.get_or_insert_default()[0] = x;
            plane.physical_model.location.m[0][3] = x as f32 + 0.5;
            plane.complex.current_physics_order = TurnOrder::Ahead;
        });
        store.update(|sim_world| airplane_circle_side(&store, Some(handle), sim_world));
        let order = store.inspect(|world| world.units().get(key).unwrap().complex.current_physics_order);
        if let Some(chosen) = side {
            assert_eq!(order, chosen);
            assert_eq!(store.inspect(|world| world.gameplay_seed()), 123);
        } else {
            assert_ne!(order, TurnOrder::Ahead);
            assert_ne!(store.inspect(|world| world.gameplay_seed()), 123);
        }
    }
}

fn wall_route_session(script: &str) -> (Rc<WorldStore>, PlayerHandle) {
    let (store, player, _) = citizen_with_micro(12, true, Some(script));
    store.update(|world| {
        let slot = PlayerId::new(2).unwrap();
        let mut enemy = Box::new(Player::new());
        enemy.rts.player_id = PlayerId::new(2).unwrap();
        enemy.lists = Some(Box::default());
        world.set_player(slot, enemy);
        world.initialize_player_groups(slot);
        graph::install(world, 12);
    });
    (store, player)
}

#[test]
fn installed_wall_route_keeps_the_old_request_until_another_is_admitted() {
    let (store, player) = wall_route_session(
        r#"
        local first = ai.wall_route(2, 2, 3, 5, 3)
        local refused = ai.wall_route(3, 2, 3, 5, 3)
        memory.kept = first ~= nil and refused == nil and ai.wall_route_result(first) ~= false
        local second = ai.wall_route(2, 5, 3, 2, 3)
        local third = ai.wall_route(2, 2, 3, 5, 3)
        memory.replaced = second ~= nil and third ~= nil and third ~= second
            and ai.wall_route_result(second) == false and ai.wall_route_result(third) ~= false
    "#,
    );
    play(&store, 1, &mut ReplyReplay::default());
    let saved = script_save(&store, player);
    let state = next_save::decode(&saved.strategy, 0).unwrap();
    let mut at = 13;
    let Value::Map(values) = lua_value::decode(&state.memory, &mut at).unwrap() else { panic!("missing memory") };
    for key in ["kept", "replaced"] {
        assert!(values.contains(&(OwnedKey::Str(key.as_bytes().to_vec()), Value::Bool(true))), "{values:?}");
    }
    retire(&store, player);
}

#[test]
fn wall_route_survives_a_save_between_completion_and_lua_collection() {
    use ee_sim::ai::units_bind::checkpoint;

    let slot = PlayerId::new(1).unwrap();
    let script = r#"
        memory.turns = (memory.turns or 0) + 1
        if not memory.route then
            memory.route = ai.wall_route(2, 2, 3, 5, 8)
        elseif memory.turns <= 4 then
            return
        elseif not memory.collected then
            local path = ai.wall_route_result(memory.route)
            memory.collected = type(path) == "table" and #path > 0
            memory.once = ai.wall_route_result(memory.route) == false
        elseif not memory.next then
            memory.next = ai.wall_route(2, 2, 3, 5, 8) == 2
        end
    "#;
    let (live, player) = wall_route_session(script);
    for tick in 1..=4 {
        play(&live, tick, &mut ReplyReplay::default());
    }
    let bytes = live.inspect(|w| checkpoint::save(w, slot)).unwrap();
    assert!(bytes.starts_with(b"EADG\x02\x01\0\0\0\x01"));
    assert_eq!(live.inspect(|w| checkpoint::save_player(live.as_ref(), w, CpHandle::from(player))).unwrap(), bytes);
    let saved = script_save(&live, player);
    let legacy = saved.units;
    let clock = live.inspect(|world| world.saved_physics());
    retire(&live, player);

    let (restored, other) = wall_route_session(script);
    let me = CpHandle::from(other);
    restored.update(|world| {
        world.install_legacy_physics(clock);
        assert!(next_game::next_load(restored.as_ref(), me, &saved.strategy, world));
        assert!(checkpoint::restore_player(world, me, &bytes));
        for n in 0..bytes.len() {
            assert!(!checkpoint::restore(world, slot, &bytes[..n]), "accepted a {n}-byte prefix");
        }
        assert_eq!(checkpoint::save(world, slot).unwrap(), bytes);
        assert!(checkpoint::restore(world, slot, &legacy));
        assert_eq!(checkpoint::save(world, slot).unwrap(), legacy);
        assert!(checkpoint::restore(world, slot, &bytes));
    });
    play(&restored, 1, &mut ReplyReplay::default());
    // A consumed request leaves just the counter. Preserve it on another load.
    restored.update(|world| {
        let consumed = checkpoint::save(world, slot).unwrap();
        assert!(consumed.starts_with(b"EADG\x02\x01\0\0\0\0"));
        assert!(checkpoint::restore_player(world, me, &legacy));
        assert!(checkpoint::restore_player(world, me, &consumed));
    });
    play(&restored, 2, &mut ReplyReplay::default());
    let state = next_save::decode(&script_save(&restored, other).strategy, 0).unwrap();
    let mut at = 13;
    let Value::Map(values) = lua_value::decode(&state.memory, &mut at).unwrap() else { panic!("missing memory") };
    for key in ["collected", "once", "next"] {
        assert!(values.contains(&(OwnedKey::Str(key.as_bytes().to_vec()), Value::Bool(true))), "{values:?}");
    }
    retire(&restored, other);
}

#[test]
fn airport_search_skips_a_blocked_runway_and_respects_its_margin() {
    use ee_sim::world::UnitClass;
    let (store, player, _) = citizen_with_micro(
        32,
        false,
        Some(
            r#"
            -- The runway extends west from (24,16) through (18,17).
            local x, y = ai.find_site(66, 24, 16, {max=1})
            memory.invalid = not ai.can_place(66, 24, 16)
                and ai.find_site(66, 24, 16, {max=0}) == nil
                and ai.find_site(66, 24, 15, {max=0, margin=true}) == nil
            memory.order = x ~= nil and ai.can_place(66, x, y)
                and ai.find_site(66, 24, 15, {max=0}) == 24
                and ai.find_site(66, 24, 14, {max=0, margin=true}) == 24
            "#,
        ),
    );
    store.update(|world| {
        let mut row = UnitClass::new();
        row.fields.unit_type = known::unit::B_AIRPORT;
        row.fields.category = EEUnitCategory::kUnitCategoryBuilding;
        row.fields.tile_size = 2;
        row.fields.terrain_types[TerrainType::LAND.index()] = true;
        world.unit_classes_mut().insert(known::unit::B_AIRPORT, row);
        world.map_mut().unwrap().tile_mut(18, 17).unwrap().set_terrain_type(TerrainType::CLIFF);
    });
    run_order_probe(&store, player, true);
    retire(&store, player);
}

#[test]
fn installed_citizen_checks_sites_and_routes_walls_to_its_own_group() {
    check_wall_order(false);
}

#[test]
fn installed_citizen_places_and_pays_for_one_wall_foundation() {
    check_wall_order(true);
}

fn citizen_session(width: usize, funded: bool) -> (Rc<WorldStore>, PlayerHandle, UnitHandle) {
    citizen_with_micro(width, funded, None)
}

fn citizen_with_micro(width: usize, funded: bool, micro: Option<&str>) -> (Rc<WorldStore>, PlayerHandle, UnitHandle) {
    citizen_fixture(width, funded, micro, false)
}

fn citizen_fixture(
    width: usize,
    funded: bool,
    micro: Option<&str>,
    test_spawn: bool,
) -> (Rc<WorldStore>, PlayerHandle, UnitHandle) {
    use ee_sim::{
        ids::ClassId,
        units::player::{refs_of, with_ref},
        world::{Map, UnitClass, UnitClassUpgrade},
    };
    let (store, player) = session_with_micro(None, micro, test_spawn);
    let me = PlayerId::new(1).unwrap();
    let worker = store.update(|world| {
        install_test_graphics(world, [b"foundation", b"wall"]);
        let mut map = Box::new(Map::new(1.));
        map.rts.size = width as i32;
        map.terrain.create_flat_mesh(map.rts.size / 2, map.rts.size / 2);
        map.reserve_tiles(width * width);
        map.reset_grid(width * width);
        for y in 0..width {
            for x in 0..width {
                let (tile, _) = map.take_next_tile(2.).unwrap();
                map.set_grid_slot(x, y, Some(tile));
                map.tile_mut(x as i64, y as i64).unwrap().set_terrain_type(TerrainType::LAND);
            }
        }
        world.install_map(map);
        let citizen = known::tech::CITIZEN;
        let tree = world.tech_mut().new_tree();
        let epoch = world.tech_mut().prepare_epoch(tree, 0);
        // The generic building lacks its technology. Only the funded wall
        // can occupy the terrain and has enough wood for exactly one tile.
        for (tech, class) in [(citizen, 17), (TechnologyId::new(1130), 32), (TechnologyId::new(1132), 34)] {
            let node = world.tech_mut().prepare_node(epoch);
            let fields = &mut world.tech_mut().node_data_mut(node).unwrap().fields;
            fields.id = tech;
            fields.unit_class = Some(ClassId::new(class));
            if funded && class == 32 {
                fields.makes_unit = true;
                fields.costs[3] = 7;
                world.tech_mut().node_data_mut(node).unwrap().classes.classes.push(ClassId::new(32));
                world.tech_mut().fields_mut(node).is_available = true;
            }
            world.tech_mut().index_database_node(epoch, 0, node);
        }
        world.tech_mut().finish_database(tree, 1);
        let mut stats = UnitClassUpgrade::new(Some(ClassId::new(32)));
        stats.fields.max_hit_points = 100;
        stats.fields.scale = 1.;
        stats.fields.cost_scale = 1.;
        let upgrade = world.register_upgrade(stats);
        let mut citizen_stats = UnitClassUpgrade::new(Some(ClassId::new(17)));
        citizen_stats.fields.max_velocity = 1.;
        citizen_stats.fields.acceleration = 2.;
        citizen_stats.fields.inverse_acceleration = 0.5;
        citizen_stats.fields.max_angular_velocity = 8.;
        citizen_stats.fields.angular_acceleration = 8.;
        citizen_stats.fields.inverse_angular_acceleration = 0.125;
        citizen_stats.fields.terrain_mask = 1;
        citizen_stats.fields.max_hit_points = 50;
        citizen_stats.fields.scale = 1.;
        let worker_stats = world.register_upgrade(citizen_stats);
        let owner = world.player_mut(me).unwrap();
        owner.objects.upgrades.resize(47, None);
        owner.objects.upgrades[17] = Some(worker_stats);
        owner.objects.upgrades[32] = Some(upgrade);
        owner.rts.next_unique_id = 2;
        owner.saved.resource_caps[3] = 7;
        owner.objects.technologies = Some(tree);
        owner.computer_mut().unwrap().fields.lists = Some(Box::default());
        owner.rts.sees_all = true;
        owner.rts.slot = 8;
        let (land, building, gate) = (
            EEUnitCategory::kUnitCategoryLandCitizen,
            EEUnitCategory::kUnitCategoryBuilding,
            EEUnitCategory::kUnitCategoryGate,
        );
        // The period gate (46) exists in the class table but not the player's technology tree.
        for (class, kind, tech) in [
            (17, land, citizen),
            (32, building, TechnologyId::new(1130)),
            (33, building, TechnologyId::new(1131)),
            (34, gate, TechnologyId::new(1132)),
            (46, gate, TechnologyId::new(1133)),
        ] {
            let mut row = UnitClass::new();
            row.fields.category = kind;
            row.fields.unit_type = ClassId::new(class as u16);
            row.fields.technology = Some(tech);
            row.fields.is_wall = class == 32;
            row.fields.tile_size = 1;
            row.fields.builds_on_elevation = true;
            row.fields.terrain_types[0] = class == 33 || (funded && class == 32);
            if class == 17 {
                row.fields.is_complex = 1;
                row.fields.domains = Domains::LAND;
                row.fields.terrain_types[0] = true;
                row.fields.max_velocity = 1.;
            }
            if class == 32 {
                row.fields.is_complex = 1;
                row.fields.is_land_building_class = true;
                row.fields.hit_points = 100;
            }
            world.unit_classes_mut().insert(ClassId::new(class as u16), row);
        }
        spawn_walker(world, 1)
    });
    with_ref(&refs_of(store.as_ref(), Some(player)).unwrap(), |p| {
        store.update(|sim_world| p.add_unit(store.as_ref(), worker, true, sim_world))
    });
    (store, player, worker)
}

fn spawn_walker(world: &mut World, serial: u32) -> UnitHandle {
    use ee_sim::{units::kinds::ObjectKind, world::Unit};
    let me = PlayerId::new(1).unwrap();
    let mut unit = Box::new(Unit::new(true));
    unit.rts.player = Some(me);
    unit.rts.object_kind = ObjectKind::ComplexUnit;
    unit.rts.unit_id = 0x0100_0000 + serial;
    unit.rts.is_valid = true;
    unit.rts.tile_xy = Some([2, 2]);
    unit.unit.hit_points = 50;
    unit.unit.unit_class = Some(ClassId::new(17));
    unit.unit.stats = world.player(me).unwrap().objects.upgrades[17];
    unit.complex.is_commandable = true;
    unit.complex.is_built = true;
    let queued = world.units_mut().name(&mut unit);
    unit.push_owned_goal_queue(Box::new(ee_sim::units::goals::EeUnitsGoalQueue {
        unit: Some(queued),
        ..Default::default()
    }));
    let (key, worker) = world.units_mut().insert(unit, false);
    world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
    worker
}

#[test]
fn installed_gather_orders_require_explored_registered_resources() {
    use ee_sim::units::{
        gather, group_obj,
        player::{refs_of, with_ref},
    };
    enum Patch {
        Hidden,
        Unregistered,
        OffMesh,
        Classless,
        Ready,
    }
    for (patch, reason) in [
        (Patch::Hidden, "unexplored"),
        (Patch::Unregistered, "bad_argument"),
        (Patch::OffMesh, "bad_argument"),
        (Patch::Classless, "bad_argument"),
        (Patch::Ready, "none"),
    ] {
        let visible = !matches!(patch, Patch::Hidden);
        let registered = !matches!(patch, Patch::Hidden | Patch::Unregistered);
        let (store, player, worker) = citizen_session(18, false);
        let (neutral, resource) = store.update(|world| {
            world.player_by_handle_mut(player).unwrap().rts.sees_all = visible;
            world.units_mut().get_by_handle_mut(worker).unwrap().rts.tile = Some(ee_sim::ids::TilePos::new(2, 2));
            // Gaia has no citizen technology in this standalone match.
            let resource = if registered { resource_on_map(world) } else { install_resource(world) };
            if matches!(patch, Patch::OffMesh) {
                let rts = &mut world.units_mut().get_by_handle_mut(resource).unwrap().rts;
                rts.tile = Some(ee_sim::ids::TilePos::new(0, 0));
                rts.tile_xy = Some([0, 0]);
            }
            (world.player_key(PlayerId::new(0).unwrap()), resource)
        });
        if registered {
            with_ref(&refs_of(store.as_ref(), neutral).unwrap(), |p| {
                store.update(|sim_world| p.add_unit(store.as_ref(), resource, true, sim_world))
            });
            if matches!(patch, Patch::Classless) {
                store.update(|world| world.units_mut().get_by_handle_mut(resource).unwrap().unit.unit_class = None);
            }
        }
        let (end, ai) = turn(&store, 500);
        let catalog = [Entry { id: b"probe".to_vec(), script: b"probe".to_vec(), ..Default::default() }];
        ai.replay(&store, &catalog, &Default::default(), &mut ReplyReplay::default()).unwrap();
        store.update(|sim_world| end.finish(501, sim_world));
        let state = next_save::decode(&script_save(&store, player).strategy, 0).unwrap();
        let mut at = 13;
        let Value::Map(values) = lua_value::decode(&state.memory, &mut at).unwrap() else { panic!("missing memory") };
        assert!(
            values.contains(&(OwnedKey::Str(b"harvest_order".to_vec()), Value::Str(reason.as_bytes().to_vec()))),
            "{values:?}"
        );
        store.inspect(|world| {
            let groups = world.player_by_handle(player).unwrap().group_lists.as_ref().unwrap();
            let mut groups = groups.pending.iter().chain(&groups.running);
            if reason == "none" {
                let group = *groups.next().expect("worker order");
                assert_eq!(world.groups().get(group).unwrap().units, [worker]);
                let goal = group_obj::goal_of(world, group);
                assert_eq!(gather::gather_units_in(world, goal), (Some(resource), None));
            }
            assert_eq!(groups.next(), None);
        });
        retire(&store, player);
    }
}

fn add_granary(store: &WorldStore, player: PlayerHandle, built: bool) -> UnitHandle {
    use ee_sim::{
        ids::{ClassId, TilePos},
        units::{
            kinds::ObjectKind,
            player::{refs_of, with_ref},
        },
        world::{Unit, UnitClass},
    };
    let granary = store.update(|world| {
        let class = ClassId::new(52);
        let mut row = UnitClass::new();
        row.fields.unit_type = ClassId::new(52);
        row.fields.tile_size = 2;
        row.fields.is_complex = 1;
        world.unit_classes_mut().insert(class, row);
        let mut unit = Box::new(Unit::new(true));
        unit.rts.player = PlayerId::new(1);
        unit.rts.object_kind = ObjectKind::ComplexUnit;
        unit.rts.unit_id = 0x0100_0002;
        unit.rts.is_valid = true;
        unit.rts.tile = Some(TilePos::new(8, 8));
        unit.rts.tile_xy = Some([8, 8]);
        unit.unit.hit_points = 50;
        unit.unit.unit_class = Some(class);
        unit.complex.is_built = built;
        let (key, granary) = world.units_mut().insert(unit, false);
        world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
        granary
    });
    with_ref(&refs_of(store, Some(player)).unwrap(), |p| {
        store.update(|sim_world| p.add_unit(store, granary, true, sim_world))
    });
    granary
}

fn add_producer(store: &WorldStore, player: PlayerHandle, built: bool) -> UnitHandle {
    use ee_sim::{ids::ClassId, unit_ids::EEUnitCategory};
    let building = add_granary(store, player, built);
    store.update(|world| {
        let class = &mut world.unit_classes_mut().get_mut(ClassId::new(52)).unwrap().fields;
        class.category = EEUnitCategory::kUnitCategoryBuilding;
        class.is_land_building_class = true;
        let producer = world.units_mut().get_by_handle_mut(building).unwrap();
        producer.complex.current_research = None;
        producer.complex.is_commandable = true;
    });
    building
}

#[test]
fn installed_production_queues_pay_cancel_and_reuse_the_refund() {
    let citizen = known::tech::CITIZEN;
    for built in [false, true] {
        let (store, player, worker) = citizen_session(24, false);
        let building = add_producer(&store, player, built);
        let seat = PlayerId::new(1).unwrap();
        store.update(|world| {
            let owner = world.player(seat).unwrap();
            let tree = owner.objects.technologies.unwrap();
            let stats = owner.objects.upgrades[17];
            world.upgrade_mut(stats).unwrap().fields.cost_scale = 1.;
            let node = world.tech().tree_get(tree, citizen).unwrap();
            let data = world.tech_mut().node_data_mut(node).unwrap();
            data.fields.kind = 0;
            data.fields.makes_unit = true;
            data.fields.costs[3] = 7;
            data.classes.classes.push(ClassId::new(17));
            let fields = world.tech_mut().fields_mut(node);
            fields.is_available = true;
            fields.is_allowed = true;
        });
        let (end, ai) = turn(&store, 500);
        let catalog = [Entry { id: b"probe".to_vec(), script: b"probe".to_vec(), ..Default::default() }];
        ai.replay(&store, &catalog, &Default::default(), &mut ReplyReplay::default()).unwrap();
        store.update(|sim_world| end.finish(501, sim_world));
        let state = next_save::decode(&script_save(&store, player).strategy, 0).unwrap();
        let mut at = 13;
        let Value::Map(values) = lua_value::decode(&state.memory, &mut at).unwrap() else { panic!("missing memory") };
        for (name, expected) in
            [("trained", built), ("exhausted", true), ("cancelled", built), ("replaced", built), ("balances", true)]
        {
            assert!(values.contains(&(OwnedKey::Str(name.as_bytes().to_vec()), Value::Bool(expected))), "{values:?}");
        }
        store.inspect(|world| {
            let queue = &world.units().get_by_handle(building).unwrap().complex.build_queue;
            assert_eq!(queue.len(), usize::from(built));
            if built {
                assert_eq!(queue[0].technology, citizen);
            }
            assert_eq!(world.player(seat).unwrap().saved.resource_caps[3], if built { 0 } else { 7 });
        });
        if built {
            use ee_sim::units::{cu_body::game::Game, cu_cargo::remove_research, tick_driver::offline::UnitArchive};
            let bytes = store.update(|world| {
                // This micro fixture gives the producer a tile coordinate without
                // placing a tile node and retains both creation references.
                world.units_mut().get_by_handle_mut(building).unwrap().rts.tile = None;
                for handle in [worker, building] {
                    let key = world.units().id_of_handle(handle).unwrap();
                    world.units_mut().release_holder(key);
                }
                UnitArchive::capture(world).unwrap().encode().unwrap()
            });
            let archive = UnitArchive::decode(&bytes).unwrap();
            store.update(|world| archive.restore(world)).unwrap();
            let mut host = Game::for_owner(store.as_ref());
            store.update(|sim_world| remove_research(&mut host, Some(building), citizen, 0, sim_world));
            store.inspect(|world| {
                assert!(world.units().get_by_handle(building).unwrap().complex.build_queue.is_empty());
                assert_eq!(world.player(seat).unwrap().saved.resource_caps[3], 7);
            });
        }
        retire(&store, player);
    }
}

#[test]
fn installed_rally_updates_only_the_production_goal_queue() {
    use ee_sim::{units::goals::EeUnitsGoalQueue, world::GoalKind};
    let (store, player, _) = citizen_session(26, false);
    let building = add_producer(&store, player, true);
    store.update(|world| {
        let producer = world.units_mut().get_by_handle_mut(building).unwrap();
        for _ in 0..2 {
            producer.push_owned_goal_queue(Box::new(EeUnitsGoalQueue { unit: Some(building), ..Default::default() }));
        }
    });
    let (end, ai) = turn(&store, 500);
    let catalog = [Entry { id: b"probe".to_vec(), script: b"probe".to_vec(), ..Default::default() }];
    ai.replay(&store, &catalog, &Default::default(), &mut ReplyReplay::default()).unwrap();
    store.update(|sim_world| end.finish(501, sim_world));
    let state = next_save::decode(&script_save(&store, player).strategy, 0).unwrap();
    let mut at = 13;
    let Value::Map(values) = lua_value::decode(&state.memory, &mut at).unwrap() else { panic!("missing memory") };
    for name in ["rally", "invalid"] {
        assert!(values.contains(&(OwnedKey::Str(name.as_bytes().to_vec()), Value::Bool(true))), "{values:?}");
    }
    store.inspect(|world| {
        let producer = world.units().get_by_handle(building).unwrap();
        assert!(producer.owned_goal_queue(0).unwrap().goals.is_empty());
        let queue = producer.owned_goal_queue(1).unwrap();
        assert_eq!(queue.goals.len(), 1);
        let GoalKind::Location(location) = &world.goals().get(queue.goals[0]).unwrap().state else {
            panic!("expected a move goal")
        };
        assert_eq!([location.location[0], location.location[1]], [10.5, 9.5]);
    });
    retire(&store, player);
}

fn run_order_probe(store: &Rc<WorldStore>, player: PlayerHandle, accepted: bool) {
    run_order_with_manifest(store, player, accepted, false);
}

fn run_order_with_manifest(store: &Rc<WorldStore>, player: PlayerHandle, accepted: bool, fills_garrison: bool) {
    let (end, ai) = turn(store, 500);
    let catalog = [Entry { id: b"probe".to_vec(), script: b"probe".to_vec(), fills_garrison, ..Default::default() }];
    ai.replay(store, &catalog, &Default::default(), &mut ReplyReplay::default()).unwrap();
    store.update(|sim_world| end.finish(501, sim_world));
    let state = next_save::decode(&script_save(store, player).strategy, 0).unwrap();
    let mut at = 13;
    let Value::Map(values) = lua_value::decode(&state.memory, &mut at).unwrap() else { panic!("missing memory") };
    for (name, expected) in [("order", accepted), ("invalid", true)] {
        assert!(values.contains(&(OwnedKey::Str(name.as_bytes().to_vec()), Value::Bool(expected))), "{values:?}");
    }
}

fn prepare_group_actor(store: &WorldStore, worker: UnitHandle) {
    use ee_sim::ids::{ClassId, TilePos};
    store.update(|world| {
        let class = &mut world.unit_classes_mut().get_mut(ClassId::new(17)).unwrap().fields;
        class.can_attack_ground = true;
        let actor = world.units_mut().get_by_handle_mut(worker).unwrap();
        actor.rts.tile = Some(TilePos::new(14, 14));
        actor.rts.tile_xy = Some([14, 14]);
    });
}

#[test]
fn lua_group_orders_borrow_the_stream_only_after_admission() {
    for order in [
        "memory.invalid = ai.heal({0x01000001}, 0x02000004); memory.ok = ai.heal({0x01000001}, 0x01000002)",
        "memory.invalid = ai.attack_ground({0x01000001}, 1, 1); memory.ok = ai.attack_ground({0x01000001}, 16, 15)",
    ] {
        let (store, player, worker) = citizen_with_micro(32, false, Some(order));
        add_producer(&store, player, true);
        prepare_group_actor(&store, worker);
        let (end, ai) = turn(&store, 500);
        let catalog = [Entry { id: b"probe".to_vec(), script: b"probe".to_vec(), ..Default::default() }];
        store.update(|world| {
            world.restore_gameplay_seed(41);
            world.observe_draws(move |_, world| assert!(world.player_by_handle(player).is_some()));
        });
        ai.replay(&store, &catalog, &Default::default(), &mut ReplyReplay::default()).unwrap();
        store.update(|world| world.ignore_draws());
        // Refused orders consume nothing. A single-member selection still
        // draws exactly once, for the attacker or the acknowledgement.
        let mut expected = ee_base::random::URandom::new(41);
        expected.generate();
        assert_eq!(store.inspect(|world| world.gameplay_seed()), expected.seed);
        store.update(|sim_world| end.finish(501, sim_world));
        let saved = next_save::decode(&script_save(&store, player).strategy, 0).unwrap();
        let mut at = 13;
        let Value::Map(values) = lua_value::decode(&saved.memory, &mut at).unwrap() else { panic!("missing memory") };
        for (key, result) in [("invalid", "refused"), ("ok", "ok")] {
            assert!(
                values.contains(&(OwnedKey::Str(key.as_bytes().to_vec()), Value::Str(result.as_bytes().to_vec()))),
                "{values:?}"
            );
        }
        retire(&store, player);
    }
}

#[test]
fn mixed_shift_repairs_moves_and_gather_keep_click_order_until_an_immediate_move() {
    use ee_sim::{
        ids::SavedUnitId,
        netmsg::bodies::Order,
        units::{
            ffi::unit_order,
            group_host::GameGroups,
            group_obj,
            player::{refs_of, with_ref},
        },
        world::{GoalKind, GroupKind},
    };
    let (store, player, worker) = citizen_session(12, false);
    add_producer(&store, player, true);

    let (neutral, wood) = store.update(|world| {
        install_order_routes(world);
        world.units_mut().get_by_handle_mut(worker).unwrap().rts.tile = Some(ee_sim::ids::TilePos::new(2, 2));
        let resource = resource_on_map(world);
        (world.player_key(PlayerId::GAIA), resource)
    });
    with_ref(&refs_of(store.as_ref(), neutral).unwrap(), |p| {
        store.update(|sim_world| p.add_unit(store.as_ref(), wood, true, sim_world))
    });
    store.update(|world| {
        let mut groups = GameGroups::for_owner(store.as_ref());
        let group = group_obj::new(&mut groups, GroupKind::Selected, Some(player), 0, world);
        group_obj::add(&mut groups, group, worker, world);
        let order = |world: &mut World, command| {
            unit_order(store.as_ref(), Some(player), Some(group), command, world);
        };
        let walk = |x, queued| Order::PathTo {
            x,
            y: 5.,
            facing: 0.,
            forced: true,
            rotating: false,
            queued,
            group_movement: true,
        };
        let repair = || Order::Repair { target: SavedUnitId::new(0x01000002), queued: true };
        order(world, walk(3., false));
        let first = world.units().get_by_handle(worker).unwrap().complex.goal_state;
        order(world, repair());
        order(world, walk(5., true));
        let waypoint = world.units().get_by_handle(worker).unwrap().owned_goal_queue(0).unwrap().goals[2];
        order(world, repair());
        order(world, Order::Gather { target: SavedUnitId::new(7), queued: true });
        let actor = world.units().get_by_handle(worker).unwrap();
        let queue = actor.owned_goal_queue(0).unwrap();
        assert_eq!(queue.len(), 5, "{queue:?}");
        assert_eq!([queue.goals[0], queue.goals[2]], [first, waypoint]);
        for i in [0, 2] {
            assert!(matches!(world.goals().kind_state(queue.goals[i]), Some(GoalKind::Location(_))));
        }
        for i in [1, 3] {
            assert!(matches!(world.goals().kind_state(queue.goals[i]), Some(GoalKind::Build(_))));
        }
        assert!(matches!(world.goals().kind_state(queue.goals[4]), Some(GoalKind::Gather(_))));
        assert!(actor.complex.citizen_build_queue.is_empty());
        order(world, repair());
        assert_eq!(world.units().get_by_handle(worker).unwrap().complex.citizen_build_queue.len(), 1);
        order(world, walk(7., false));
        let actor = world.units().get_by_handle(worker).unwrap();
        assert!(actor.complex.citizen_build_queue.is_empty());
        assert!(!actor.complex.has_shift_queued_build);
        let queue = actor.owned_goal_queue(0).unwrap();
        assert_eq!(queue.len(), 1);
        assert_ne!(queue.goals[0], first);
        assert_ne!(queue.goals[0], waypoint);
        assert!(matches!(world.goals().kind_state(queue.goals[0]), Some(GoalKind::Location(_))));
        group_obj::dereference(&mut groups, group, world);
    });
    retire(&store, player);
}

#[test]
fn installed_repair_heal_and_ground_attack_reach_the_registered_actors() {
    use ee_sim::{units::group_obj, world::GoalKind};
    for width in [28, 30, 32] {
        let (store, player, worker) = citizen_session(width, false);
        let target = add_producer(&store, player, true);
        prepare_group_actor(&store, worker);
        run_order_probe(&store, player, true);
        store.inspect(|world| {
            if width == 28 {
                let actor = world.units().get_by_handle(worker).unwrap();
                assert!(actor.complex.has_shift_queued_build);
                let queue = &actor.complex.citizen_build_queue;
                assert_eq!(queue.len(), 1);
                assert_eq!(world.units().get(queue[0].unwrap()).unwrap().key(), Some(target));
                return;
            }
            let groups = world.player_by_handle(player).unwrap().group_lists.as_ref().unwrap();
            let group = *groups.pending.iter().chain(&groups.running).next().expect("group order");
            assert_eq!(world.groups().get(group).unwrap().units, [worker]);
            let goal = group_obj::goal_of(world, group);
            match world.goals().kind_state(goal).unwrap() {
                GoalKind::Heal(heal) if width == 30 => {
                    assert_eq!(heal.target, Some(target))
                }
                GoalKind::AttackGround(attack) if width == 32 => {
                    let [x, y, _] = attack.target.map(f32::from_bits);
                    assert_eq!([x, y], [16.5, 15.5]);
                }
                other => panic!("unexpected goal {other:?}"),
            }
        });
        retire(&store, player);
    }
}

#[test]
fn installed_patrol_checks_every_point_before_creating_route_units() {
    use ee_sim::{
        ids::{ClassId, TilePos},
        unit_ids::EEUnitCategory,
        world::{UnitClass, UnitClassUpgrade},
    };
    let seat = PlayerId::new(1).unwrap();
    for (available, next, accepted) in [(false, 2, false), (true, 0xff_ffff, false), (true, 2, true)] {
        let (store, player, worker) = citizen_session(34, false);
        store.update(|world| {
            let class = &mut world.unit_classes_mut().get_mut(ClassId::new(17)).unwrap().fields;
            class.category = EEUnitCategory::kUnitCategoryLand;
            class.can_patrol = true;
            let actor = world.units_mut().get_by_handle_mut(worker).unwrap();
            actor.rts.tile = Some(TilePos::new(16, 16));
            actor.rts.tile_xy = Some([16, 16]);
            if available {
                let id = known::unit::PATHPOINT;
                let mut point = UnitClass::new();
                point.fields.unit_type = id;
                point.fields.category = EEUnitCategory::kUnitCategoryAmbient;
                point.fields.tile_size = 1;
                point.fields.hit_points = 1;
                point.fields.terrain_types[0] = true;
                world.unit_classes_mut().insert(id, point);
                let mut stats = UnitClassUpgrade::new(Some(id));
                stats.fields.max_hit_points = 1;
                stats.fields.scale = 0.25;
                let upgrade = world.register_upgrade(stats);
                let owner = world.player_mut(seat).unwrap();
                owner.objects.upgrades.resize(id.index() + 1, None);
                owner.objects.upgrades[id.index()] = Some(upgrade);
                owner.rts.next_unique_id = next;
            }
        });
        run_order_probe(&store, player, accepted);
        store.inspect(|world| {
            let owner = world.player(seat).unwrap();
            let routes = &owner.lists.as_deref().unwrap().patrols;
            if !accepted {
                assert!(routes.is_empty());
                assert!(world.patrol_groups().is_empty());
                assert_eq!(owner.rts.next_unique_id, next);
                return;
            }
            assert_eq!(routes.len(), 1);
            let positions: Vec<_> = world
                .patrol_groups()
                .get(routes[0])
                .unwrap()
                .points()
                .iter()
                .map(|&handle| {
                    let point = world.units().get_by_handle(handle).unwrap();
                    assert_eq!(point.rts.player, Some(seat));
                    point.rts.tile_xy.unwrap()
                })
                .collect();
            assert_eq!(positions, [[17, 16], [18, 17]]);
        });
        retire(&store, player);
    }
}

#[test]
fn installed_stance_only_changes_eligible_members() {
    use ee_sim::ids::{BehaviorId, ClassId};
    let (store, player, worker) = citizen_with_micro(
        12,
        false,
        Some(
            r#"
        local selection = {0x01000001,0x01000002}
        memory.invalid = ai.stance(selection, 2) == "refused"
        memory.order = ai.stance(selection, 3) == "ok"
    "#,
        ),
    );
    let fixed = add_producer(&store, player, true);
    store.update(|world| {
        let mut data = ee_data::tables::SimulationData::default();
        data.behaviors.resize(4, None);
        data.behaviors[3] = Some((0x1000, Default::default()));
        world.install_data(data.into());
        world.unit_classes_mut().get_mut(ClassId::new(17)).unwrap().fields.can_change_behavior = true;
    });
    run_order_probe(&store, player, true);
    store.inspect(|world| {
        assert_eq!(world.units().get_by_handle(worker).unwrap().complex.behavior, Some(BehaviorId::new(3)));
        assert!(world.units().get_by_handle(fixed).unwrap().complex.behavior.is_none());
    });
    retire(&store, player);
}

fn install_order_routes(world: &mut World) {
    use ee_sim::{
        app::storm::{StormContinent, StormSector, StormTerrain},
        astar::continent_grid::TilePoint,
    };
    StormTerrain {
        continents: &[StormContinent { category: ContinentCategory::Land, tiles: &[TilePoint { x: 2, y: 2 }] }],
        sectors: &[StormSector { center: [2, 2], location: [2, 2], kind: TileKind::Land, neighbors: &[] }],
        grid: &vec![1; (world.map().unwrap().size() as usize).pow(2)],
    }
    .install(world)
    .unwrap();
}

#[test]
fn installed_explore_needs_routes_and_stop_clears_the_goal() {
    use ee_sim::{ids::TilePos, world::GoalKind};
    for (routes, stop) in [(false, false), (true, false), (true, true)] {
        let script = format!(
            r#"
            local actor = {{0x01000001}}
            memory.invalid = ai.stop({{0x02000001}}) == "refused"
            memory.order = ai.explore(actor) == "ok"
            if {stop} then memory.order = memory.order and ai.stop(actor) == "ok" end
        "#
        );
        let (store, player, worker) = citizen_with_micro(12, false, Some(&script));
        store.update(|world| {
            if routes {
                install_order_routes(world);
            }
            world.units_mut().get_by_handle_mut(worker).unwrap().rts.tile = Some(TilePos::new(2, 2));
        });
        run_order_probe(&store, player, routes);
        store.inspect(|world| {
            let unit = world.units().get_by_handle(worker).unwrap();
            let queue = unit.owned_goal_queue(0).unwrap();
            if routes && !stop {
                assert_eq!(queue.goals.len(), 1);
                assert!(matches!(world.goals().kind_state(queue.goals[0]), Some(GoalKind::Explore(_))));
            } else {
                assert!(queue.goals.is_empty());
                assert!(unit.complex.active_goal.is_none());
            }
        });
        retire(&store, player);
    }
}

#[test]
fn installed_delete_refunds_only_a_paid_foundation() {
    use ee_data::world_constants::EEWorldConstant::kWorldDeleteRefundFactor;
    use ee_sim::ids::ClassId;
    for paid in [false, true] {
        let (store, player, worker) = citizen_with_micro(
            12,
            true,
            Some(
                r#"
            memory.invalid = ai.delete({0x02000001}) == "refused"
            memory.order = ai.delete({0x01000001}) == "ok"
        "#,
            ),
        );
        store.update(|world| {
            let factor = kWorldDeleteRefundFactor as usize;
            let mut data = ee_data::tables::SimulationData::default();
            data.world_entries.resize(factor + 1, Default::default());
            data.world_entries[factor].float_value = 1.;
            world.install_data(data.into());
            let stats = world.player_by_handle(player).unwrap().objects.upgrades[32];
            let unit = world.units_mut().get_by_handle_mut(worker).unwrap();
            unit.unit.unit_class = Some(ClassId::new(32));
            unit.unit.stats = stats;
            unit.complex.is_built = false;
            unit.complex.is_deletable = true;
            unit.complex.is_paid_for = paid;
        });
        run_order_probe(&store, player, true);
        store.inspect(|world| {
            assert!(world.units().get_by_handle(worker).is_none_or(|u| u.unit.hit_points == 0));
            assert_eq!(world.player_by_handle(player).unwrap().saved.resource_caps[3], if paid { 14 } else { 7 });
        });
        retire(&store, player);
    }
}

fn boarding_fixture(script: &str, garrison: bool) -> (Rc<WorldStore>, PlayerHandle, UnitHandle, UnitHandle) {
    use ee_sim::{
        ids::{ClassId, TilePos, UnitId},
        unit_ids::EEUnitCategory,
        units::{goals::EeUnitsGoalQueue, pm},
        world::UnitClassUpgrade,
    };
    let (store, player, worker) = citizen_with_micro(12, false, Some(script));
    let carrier = add_producer(&store, player, true);
    store.update(|world| {
        // Approach paths need sub-sectors and passenger placement needs
        // a real continent on both tiles. Load both from the native graph.
        graph::install(world, 12);
        let cargo = &mut world.unit_classes_mut().get_mut(ClassId::new(17)).unwrap().fields;
        cargo.can_garrison = true;
        cargo.can_enter_land_transports = true;
        cargo.weight = 1;
        cargo.inner_collision_sphere = 1.;
        let passenger = world.units_mut().get_by_handle_mut(worker).unwrap();
        passenger.rts.tile = Some(TilePos::new(6, 6));
        passenger.rts.tile_xy = Some([6, 6]);
        passenger.rts.tile_node = Some(UnitId::from_parts(1, u32::MAX));
        let class = ClassId::new(52);
        let row = world.unit_classes_mut().get_mut(class).unwrap();
        row.fields.garrison_capacity = 4;
        row.fields.transport_capacity = 8;
        row.fields.load_range = 2.25;
        row.fields.unload_range = 3.5;
        row.fields.unit_type = if garrison { ClassId::new(0x29) } else { ClassId::new(52) };
        if !garrison {
            row.fields.category = EEUnitCategory::kUnitCategoryLandTransport;
            row.fields.is_land_building_class = false;
            row.fields.domains = Domains::LAND;
            row.fields.max_velocity = 1.;
            row.links.physics_model = Some(pm::Kind::Land);
        }
        let mut stats = UnitClassUpgrade::new(Some(class));
        stats.fields.max_hit_points = 100;
        stats.fields.max_velocity = if garrison { 0. } else { 1. };
        stats.fields.terrain_mask = 1;
        let stats = world.register_upgrade(stats);
        let unit = world.units_mut().get_by_handle_mut(carrier).unwrap();
        unit.rts.tile_node = Some(UnitId::from_parts(1, u32::MAX));
        unit.unit.stats = Some(stats);
        unit.complex.cargo_room = 8;
        unit.push_owned_goal_queue(Box::new(EeUnitsGoalQueue { unit: Some(carrier), ..Default::default() }));
    });
    (store, player, worker, carrier)
}

#[test]
fn installed_boarding_clones_the_carrier_order_for_its_passenger() {
    for (verb, kind) in [("garrison", EEUnitGoalKind::kGoalLoadGarrison), ("load", EEUnitGoalKind::kGoalLoadTransport)]
    {
        let script = format!(
            r#"
            local ids = {{0x01000001,0x01000002}}
            memory.invalid = ai.{verb}(ids,0x01000001) == "refused"
            local status, _, count = ai.{verb}(ids,0x01000002)
            memory.order = status == "ok" and count == 1
        "#
        );
        let (store, player, worker, carrier) = boarding_fixture(&script, kind == EEUnitGoalKind::kGoalLoadGarrison);
        run_order_probe(&store, player, true);
        store.inspect(|world| {
            let goals = [worker, carrier].map(|handle| {
                let unit = world.units().get_by_handle(handle).unwrap();
                let queue = unit.owned_goal_queue(0).unwrap();
                assert_eq!(queue.goals.len(), 1, "{verb}: {handle:?}");
                let goal = queue.goals[0];
                assert_eq!(world.goals().get(goal).unwrap().kind, kind);
                goal
            });
            assert_ne!(goals[0], goals[1]);
        });
        retire(&store, player);
    }
}

fn parked_fixture(
    script: &str,
    category: EEUnitCategory,
    traffic: i32,
    at_base: i32,
    disabled: bool,
    listed: bool,
) -> (Rc<WorldStore>, PlayerHandle, UnitHandle) {
    use ee_sim::units::goals::EeUnitsGoalQueue;
    let (store, player, plane, base) = boarding_fixture(script, at_base == 1);
    store.update(|world| {
        let class = &mut world.unit_classes_mut().get_mut(ClassId::new(17)).unwrap().fields;
        class.category = category;
        class.can_attack_ground = true;
        class.air_traffic_type = traffic;
        let port = &mut world.unit_classes_mut().get_mut(ClassId::new(52)).unwrap().fields;
        port.air_traffic_type = at_base;
        let id = world.units().id_of_handle(plane);
        let container = world.units().id_of_handle(base);
        let u = world.units_mut().get_by_handle_mut(plane).unwrap();
        u.rts.tile = None;
        u.rts.tile_xy = None;
        u.rts.tile_node = None;
        u.complex.container = container;
        u.complex.is_disabled = disabled;
        u.push_owned_goal_queue(Box::new(EeUnitsGoalQueue { unit: Some(plane), ..Default::default() }));
        if listed {
            world.units_mut().get_by_handle_mut(base).unwrap().complex.cargo.push(id);
        }
    });
    (store, player, plane)
}

#[test]
fn only_parked_aircraft_can_take_flight_orders_from_inside_their_base() {
    use EEUnitCategory::{kUnitCategoryAirplane as Plane, kUnitCategoryPlanetSpaceship as Ship};
    for (category, traffic, at_base, disabled, listed, expected) in [
        (Plane, 1, 1, false, true, true),
        (Plane, 2, 2, false, true, true),
        (Ship, 4, 4, false, true, true),
        (EEUnitCategory::kUnitCategoryLandCitizen, 1, 1, false, true, false),
        (Plane, 2, 0, false, true, false),
        (Plane, 1, 2, false, true, false),
        (Plane, 1, 1, true, true, false),
        (Ship, 4, 4, false, false, false),
    ] {
        let script = r#"
            local actor = {0x01000001}
            memory.invalid = ai.formation(actor, 5) == "refused" and ai.stop(actor) == "refused"
            local status, _, count = ai.move(actor, 6, 7, {forced=true})
            memory.order = status == "ok" and count == 1
        "#;
        let (store, player, plane) = parked_fixture(script, category, traffic, at_base, disabled, listed);
        run_order_probe(&store, player, expected);
        store.inspect(|world| {
            let u = world.units().get_by_handle(plane).unwrap();
            for i in 0..2 {
                let q = u.owned_goal_queue(i).unwrap();
                assert_eq!(q.goals.len(), usize::from(expected), "{category:?} {traffic} queue {i}");
            }
        });
        retire(&store, player);
    }
}

#[test]
fn parked_planes_keep_target_visibility_and_queue_flight_goals() {
    use ee_sim::units::player::{refs_of, with_ref};
    use ee_sim::world::GoalKind;
    for (order, visible, accepted) in [
        ("attack(actor, 7)", false, false),
        ("attack(actor, 7)", true, true),
        ("attack_ground(actor, 6, 7)", false, true),
        ("explore(actor)", false, true),
    ] {
        let script = format!(
            r#"
            local actor = {{0x01000001}}
            memory.invalid = ai.attack(actor, 0x01000002) == "refused"
            local status, why, count = ai.{order}
            memory.order = status == "ok" and count == 1
            if not memory.order then memory.invalid = memory.invalid and why == "not_seen" end
        "#
        );
        let (store, player, plane) = parked_fixture(&script, EEUnitCategory::kUnitCategoryAirplane, 1, 1, false, true);
        let (neutral, target) = store.update(|world| {
            use ee_sim::combat::{damage_table::DamageTables, DAMAGE_COLUMNS};
            let target = resource_on_map(world);
            // Without a real weapon matchup the group converts this to a move.
            world.unit_classes_mut().get_mut(ClassId::new(3)).unwrap().fields.family = ee_sim::ids::FamilyId::new(0);
            world.unit_classes_mut().get_mut(ClassId::new(17)).unwrap().fields.ammo_type = 0;
            let stats = world.units().get_by_handle(plane).unwrap().unit.stats;
            world.upgrade_mut(stats).unwrap().fields.attack = 5.;
            DamageTables::build(&[[100; DAMAGE_COLUMNS]], 0.01, 1., 1.).apply_in(world);
            world.player_by_handle_mut(player).unwrap().rts.sees_all = visible;
            (world.player_key(PlayerId::new(0).unwrap()), target)
        });
        with_ref(&refs_of(store.as_ref(), neutral).unwrap(), |p| {
            store.update(|world| p.add_unit(store.as_ref(), target, true, world))
        });
        run_order_probe(&store, player, accepted);
        store.inspect(|world| {
            let u = world.units().get_by_handle(plane).unwrap();
            for i in 0..2 {
                let q = u.owned_goal_queue(i).unwrap();
                assert_eq!(q.goals.len(), usize::from(accepted), "{order} queue {i}");
                if accepted {
                    let kind = world.goals().kind_state(q.goals[0]).unwrap();
                    assert!(
                        match kind {
                            GoalKind::AttackUnit(_) => order.starts_with("attack("),
                            GoalKind::AttackGround(_) => order.starts_with("attack_ground("),
                            GoalKind::Explore(_) => order.starts_with("explore("),
                            _ => false,
                        },
                        "{order} queue {i} got {kind:?}"
                    );
                }
            }
        });
        retire(&store, player);
    }
}

#[test]
fn installed_unload_sets_a_destination_without_releasing_cargo_early() {
    use ee_sim::{units::group_obj, world::GoalKind};
    // The synthetic map has zero diagonal bounds. An edge request falls back to movement.
    for y in [6, 7] {
        let script = format!(
            r#"
        memory.invalid = ai.unload({{0x01000002}},1,1) == "refused"
        memory.order = ai.unload({{0x01000002}},6,{y}) == "ok"
    "#
        );
        let (store, player, worker, carrier) = boarding_fixture(&script, false);
        store.update(|world| {
            let passenger = world.units().id_of_handle(worker);
            let container = world.units().id_of_handle(carrier);
            let cargo = world.units_mut().get_by_handle_mut(worker).unwrap();
            cargo.complex.container = container;
            cargo.rts.tile = None;
            cargo.rts.tile_node = None;
            let hold = &mut world.units_mut().get_by_handle_mut(carrier).unwrap().complex;
            hold.cargo.push(passenger);
            hold.cargo_room = 7;
        });
        run_order_probe(&store, player, true);
        store.inspect(|world| {
            let owner = world.player_by_handle(player).unwrap();
            let groups = owner.group_lists.as_ref().unwrap();
            let group = *groups.pending.iter().chain(&groups.running).next().unwrap();
            let goal = group_obj::goal_of(world, group);
            let kind = world.goals().kind_state(goal).unwrap();
            if y == 6 {
                assert!(matches!(kind, GoalKind::Location(_)), "{kind:?}");
            } else {
                assert!(matches!(kind, GoalKind::Unload(_)), "{kind:?}");
            }
            assert_eq!(
                world.units().get_by_handle(carrier).unwrap().complex.cargo,
                [world.units().id_of_handle(worker)]
            );
        });
        retire(&store, player);
    }
}

#[test]
fn placement_budget_failure_releases_the_command_and_keeps_prior_unit_edits() {
    let script = r#"
        local ids = {0x01000001}
        ai.take(ids)
        ai.garrison_fill(0x01000002, 2)
        for i = 1, 32 do
            ai.place(33, "ring", {x=6, y=6, last=30})
        end
        ai.release(ids)
    "#;
    let (store, player, worker, carrier) = boarding_fixture(script, true);
    let weak = Rc::downgrade(&store);
    let (end, ai) = turn(&store, 500);
    let catalog =
        [Entry { id: b"probe".to_vec(), script: b"probe".to_vec(), fills_garrison: true, ..Default::default() }];
    let seed = store.inspect(|world| world.gameplay_seed());
    ai.replay(&store, &catalog, &Default::default(), &mut ReplyReplay::default()).unwrap();
    store.update(|sim_world| end.finish(501, sim_world));
    // Every attempted site search costs over 22,000 of the 300,000
    // instructions. The worker stays detached when the final charge fails.
    store.inspect(|world| {
        assert!(world.units().get_by_handle(worker).unwrap().complex.is_detached_from_ai);
        assert_eq!(world.units().get_by_handle(carrier).unwrap().complex.garrison_count, 2);
        assert_eq!(world.gameplay_seed(), seed);
    });
    retire(&store, player);
    drop(store);
    assert!(weak.upgrade().is_none());
}

#[test]
fn installed_garrison_grant_respects_manifest_permission_and_capacity() {
    for allowed in [false, true] {
        let (store, player, _, carrier) = boarding_fixture(
            r#"
            memory.invalid = not ai.garrison_fill(0x01000002,5)
            memory.order = ai.garrison_fill(0x01000002,2)
        "#,
            true,
        );
        run_order_with_manifest(&store, player, allowed, allowed);
        store.inspect(|world| {
            let hold = &world.units().get_by_handle(carrier).unwrap().complex;
            assert_eq!(hold.garrison_count, if allowed { 2 } else { 0 });
            assert_eq!(hold.garrison_population, 0);
        });
        retire(&store, player);
    }
}

fn install_sight_spell(world: &mut World, player: PlayerHandle, worker: UnitHandle, installed: bool) {
    use ee_sim::tech::calamity_class::{ClassSnapshot, EeCalamityClassFields};
    let tree = world.player_by_handle(player).unwrap().objects.technologies.unwrap();
    let epoch = world.tech().tree_fields(tree).epochs()[0];
    let node = world.tech_mut().prepare_node(epoch);
    let data = world.tech_mut().node_data_mut(node).unwrap();
    data.fields.id = TechnologyId::new(1700);
    // Row 1: a technology with 0 has no calamity.
    data.fields.calamity = CalamityId::from_record(1);
    data.classes.classes.push(ClassId::new(17));
    world.tech_mut().index_database_node(epoch, 0, node);
    if installed {
        // A global sight spell permits both forms of the order.
        let fields = EeCalamityClassFields {
            class_enum: Some(Calamity::kCalamityLineOfSight),
            cost: 5,
            life_time: 1000.,
            sight_bonus: 3.,
            ..Default::default()
        };
        world
            .calamity_classes
            .replace_classes(vec![None, Some(ClassSnapshot::read(CalamityClassHandle::from_u64(1), &fields))]);
    }
    world.units_mut().get_by_handle_mut(worker).unwrap().complex.power = 5;
}

#[test]
fn installed_cast_links_the_caster_and_only_a_known_target() {
    use ee_sim::world::GoalKind;
    let mut target_holders = [0; 2];
    for (installed, targeted) in [(false, false), (true, true), (true, false)] {
        let destination = if targeted { "0x01000002" } else { "6,7" };
        let script = format!(
            r#"
            local ids = {{0x01000001}}
            memory.invalid = ai.cast(ids,1700,0x02000001) == "refused" and ai.cast(ids,1700,12,7) == "refused"
            memory.order = ai.cast(ids,1700,{destination}) == "ok"
        "#
        );
        let (store, player, worker) = citizen_with_micro(12, false, Some(&script));
        let target = add_producer(&store, player, true);
        store.update(|world| {
            install_sight_spell(world, player, worker, installed);
        });
        run_order_probe(&store, player, installed);
        store.inspect(|world| {
            let actor = world.units().get_by_handle(worker).unwrap();
            let queue = actor.owned_goal_queue(0).unwrap();
            if installed {
                assert_eq!(queue.goals.len(), 1);
                assert!(matches!(world.goals().kind_state(queue.goals[0]), Some(GoalKind::Calamity(_))));
            } else {
                assert!(queue.goals.is_empty());
            }
            if installed {
                target_holders[usize::from(targeted)] =
                    world.units().holders(world.units().id_of_handle(target).unwrap()).unwrap();
            }
        });
        retire(&store, player);
    }
    // Both turns retain the AI's unit list. Only targeting the producer
    // adds a reference from the spell itself.
    assert_eq!(target_holders[1], target_holders[0] + 1);
}

fn add_field(store: &WorldStore, player: PlayerHandle, id: u32, [x, y]: [u16; 2], built: bool) -> UnitHandle {
    use ee_sim::{
        ids::{ClassId, TilePos},
        units::{
            kinds::ObjectKind,
            player::{refs_of, with_ref},
        },
        world::{Unit, UnitClass, UnitClassUpgrade},
    };
    let farm = store.update(|world| {
        let class = ClassId::new(42);
        if world.class(class).is_none() {
            let mut row = UnitClass::new();
            row.fields.unit_type = ClassId::new(42);
            row.fields.tile_size = 2;
            row.fields.is_complex = 1;
            world.unit_classes_mut().insert(class, row);
        }
        let mut upgrade = UnitClassUpgrade::new(Some(class));
        upgrade.fields.max_hit_points = 50;
        let mut unit = Box::new(Unit::new(true));
        unit.rts.player = PlayerId::new(1);
        unit.rts.object_kind = ObjectKind::ComplexUnit;
        unit.rts.unit_id = id;
        unit.rts.is_valid = true;
        unit.rts.tile = Some(TilePos::new(x, y));
        unit.rts.tile_xy = Some([i32::from(x), i32::from(y)]);
        unit.unit.hit_points = 50;
        unit.unit.stats = Some(world.register_upgrade(upgrade));
        unit.unit.unit_class = Some(class);
        unit.complex.is_built = built;
        let (key, farm) = world.units_mut().insert(unit, false);
        world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
        farm
    });
    with_ref(&refs_of(store, Some(player)).unwrap(), |p| {
        store.update(|sim_world| p.add_unit(store, farm, true, sim_world))
    });
    store.update(|world| {
        let key = world.units().id_of_handle(farm).unwrap();
        world.units_mut().get_mut(key).unwrap().rts.tile_node = Some(key);
        world.map_mut().unwrap().tile_mut(i64::from(x), i64::from(y)).unwrap().add_unit_raw(farm);
    });
    farm
}

#[test]
fn shifted_granary_click_waits_for_the_current_move_and_pending_repair() {
    use ee_sim::{
        ids::SavedUnitId,
        netmsg::bodies::Order,
        units::{ffi::unit_order, gather, group_host::GameGroups, group_obj},
        world::{GoalKind, GroupKind},
    };
    for built in [true, false] {
        let (store, player, worker) = citizen_session(12, false);
        add_granary(&store, player, true);
        let field = add_field(&store, player, 0x0100_0003, [6, 8], built);
        store.update(|world| {
            install_order_routes(world);
            world.units_mut().get_by_handle_mut(worker).unwrap().rts.tile = Some(ee_sim::ids::TilePos::new(2, 2));
            let mut groups = GameGroups::for_owner(store.as_ref());
            let group = group_obj::new(&mut groups, GroupKind::Selected, Some(player), 0, world);
            group_obj::add(&mut groups, group, worker, world);
            let order = |world: &mut World, command| {
                unit_order(store.as_ref(), Some(player), Some(group), command, world);
            };
            let target = SavedUnitId::new(0x0100_0002);
            order(
                world,
                Order::PathTo {
                    x: 3.,
                    y: 5.,
                    facing: 0.,
                    forced: true,
                    rotating: false,
                    queued: false,
                    group_movement: true,
                },
            );
            let first = world.units().get_by_handle(worker).unwrap().complex.goal_state;
            order(world, Order::Repair { target, queued: true });
            order(world, Order::SmartFarmers { target, queued: true });
            let actor = world.units().get_by_handle(worker).unwrap();
            let queue = &actor.owned_goal_queue(0).unwrap().goals;
            assert!(actor.complex.citizen_build_queue.is_empty());
            assert_eq!(queue.len(), 3);
            assert_eq!(actor.complex.goal_state, first);
            assert_eq!(queue[0], first);
            let Some(GoalKind::Build(repair)) = world.goals().kind_state(queue[1]) else { panic!("lost repair") };
            if built {
                assert_eq!(gather::gather_units_in(world, queue[2].unwrap()), (Some(field), None));
            } else {
                let Some(GoalKind::Build(finish)) = world.goals().kind_state(queue[2]) else { panic!("lost field") };
                assert_ne!(finish, repair);
            }
            group_obj::dereference(&mut groups, group, world);
        });
        retire(&store, player);
    }
}

#[test]
fn installed_smart_farmers_order_fields_or_return_carried_food() {
    use ee_sim::{units::gather, world::GoalKind};
    enum Plan {
        Field,
        Finish,
        Deliver,
        Approach,
    }
    for plan in [Plan::Field, Plan::Finish, Plan::Deliver, Plan::Approach] {
        let (store, player, worker) = citizen_session(22, false);
        let granary = add_granary(&store, player, true);
        let mut preferred = None;
        match plan {
            Plan::Field => {
                // The first slot is farther from the citizen than the second.
                add_field(&store, player, 0x0100_0003, [6, 10], true);
                preferred = Some(add_field(&store, player, 0x0100_0004, [6, 8], true));
                add_field(&store, player, 0x0100_0005, [6, 6], false);
            }
            Plan::Finish => {
                add_field(&store, player, 0x0100_0003, [6, 8], false);
            }
            Plan::Deliver => store.update(|world| {
                world.units_mut().get_by_handle_mut(granary).unwrap().unit.resource_type = ResourceType::FOOD;
                let u = world.units_mut().get_by_handle_mut(worker).unwrap();
                u.unit.resource_type = ResourceType::FOOD;
                u.unit.resource_amount = 5;
            }),
            Plan::Approach => {
                // A stale tile occupant must not take the citizen's order.
                let field = add_field(&store, player, 0x0100_0003, [6, 8], true);
                store.update(|world| world.units_mut().get_by_handle_mut(field).unwrap().rts.is_valid = false);
            }
        }
        let (end, ai) = turn(&store, 500);
        let catalog = [Entry { id: b"probe".to_vec(), script: b"probe".to_vec(), ..Default::default() }];
        ai.replay(&store, &catalog, &Default::default(), &mut ReplyReplay::default()).unwrap();
        store.update(|sim_world| end.finish(501, sim_world));
        let state = next_save::decode(&script_save(&store, player).strategy, 0).unwrap();
        let mut at = 13;
        let Value::Map(values) = lua_value::decode(&state.memory, &mut at).unwrap() else { panic!("missing memory") };
        assert!(values.contains(&(OwnedKey::Str(b"farm".to_vec()), Value::Bool(true))), "{values:?}");
        store.inspect(|world| {
            let actor = world.units().get_by_handle(worker).unwrap();
            let goal = actor.complex.active_goal.expect("smart farmer worker goal");
            let kind = world.goals().kind_state(goal).unwrap();
            match plan {
                Plan::Field => assert_eq!(gather::gather_units_in(world, goal), (preferred, None)),
                Plan::Finish => assert!(matches!(kind, GoalKind::Build(_)), "{kind:?}"),
                Plan::Deliver => {
                    assert_eq!(gather::gather_units_in(world, goal), (None, Some(granary)))
                }
                Plan::Approach => assert!(matches!(kind, GoalKind::Location(_)), "{kind:?}"),
            }
        });
        retire(&store, player);
    }
}

#[test]
fn installed_dropoff_orders_distinguish_finished_storage_from_foundations() {
    use ee_sim::units::{gather, group_obj};
    for built in [false, true] {
        let (store, player, worker) = citizen_session(20, false);
        let granary = add_granary(&store, player, built);
        let (end, ai) = turn(&store, 500);
        let catalog = [Entry { id: b"probe".to_vec(), script: b"probe".to_vec(), ..Default::default() }];
        ai.replay(&store, &catalog, &Default::default(), &mut ReplyReplay::default()).unwrap();
        store.update(|sim_world| end.finish(501, sim_world));
        let state = next_save::decode(&script_save(&store, player).strategy, 0).unwrap();
        let mut at = 13;
        let Value::Map(values) = lua_value::decode(&state.memory, &mut at).unwrap() else { panic!("missing memory") };
        let reason = if built { "none" } else { "bad_argument" };
        assert!(
            values.contains(&(OwnedKey::Str(b"unload_order".to_vec()), Value::Str(reason.as_bytes().to_vec()))),
            "{values:?}"
        );
        store.inspect(|world| {
            let groups = world.player_by_handle(player).unwrap().group_lists.as_ref().unwrap();
            let mut groups = groups.pending.iter().chain(&groups.running);
            if built {
                let group = *groups.next().expect("dropoff order");
                assert_eq!(world.groups().get(group).unwrap().units, [worker]);
                let goal = group_obj::goal_of(world, group);
                assert_eq!(gather::gather_units_in(world, goal), (None, Some(granary)));
            }
            assert_eq!(groups.next(), None);
        });
        retire(&store, player);
    }
}

/// A drop-off order to a citizen carrying a load from its gather goal keeps that goal: the storage becomes the
/// ordered building and the resource stays, so after the deposit (gather.tai: AddResourceToStorage ->
/// CheckPreviousResource) the citizen walks back to the same resource.
#[test]
fn installed_dropoff_keeps_the_carriers_gather_goal_and_its_resource() {
    use ee_sim::units::{
        gather, goal_calls,
        player::{refs_of, with_ref},
    };
    let (store, player, worker) = citizen_session(20, false);
    let granary = add_granary(&store, player, true);
    let (neutral, resource) = store.update(|world| {
        let resource = resource_on_map(world);
        (world.player_key(PlayerId::new(0).unwrap()), resource)
    });
    with_ref(&refs_of(store.as_ref(), neutral).unwrap(), |p| {
        store.update(|sim_world| p.add_unit(store.as_ref(), resource, true, sim_world))
    });
    let goal = store.update(|sim_world| goal_calls::gather_in(store.as_ref(), false, Some(resource), None, sim_world));
    store.update(|world| {
        // the town centre takes any resource; the citizen carries wood from the resource
        world.units_mut().get_by_handle_mut(granary).unwrap().unit.resource_type = ResourceType::ANY;
        let u = world.units_mut().get_by_handle_mut(worker).unwrap();
        u.unit.resource_type = ResourceType::WOOD;
        u.unit.resource_amount = 5;
        u.complex.goal_state = Some(goal);
    });
    let (end, ai) = turn(&store, 500);
    let catalog = [Entry { id: b"probe".to_vec(), script: b"probe".to_vec(), ..Default::default() }];
    ai.replay(&store, &catalog, &Default::default(), &mut ReplyReplay::default()).unwrap();
    store.update(|sim_world| end.finish(501, sim_world));
    store.inspect(|world| {
        let actor = world.units().get_by_handle(worker).unwrap();
        let current = actor.complex.goal_state.expect("the carrier keeps a goal");
        assert_eq!(current, goal, "the carrier's own gather goal");
        assert_eq!(gather::gather_units_in(world, current), (Some(resource), Some(granary)));
    });
    retire(&store, player);
}

#[test]
fn installed_harvest_scan_counts_living_workers_and_only_uses_granaries_for_food() {
    use ee_sim::units::goal_calls;
    let (store, player, worker) = citizen_session(16, false);
    let resource = store.update(install_resource);
    let granary = add_granary(&store, player, true);
    let goal = store
        .update(|sim_world| goal_calls::gather_in(store.as_ref(), false, Some(resource), Some(granary), sim_world));
    // The harvest scan follows the active assignment even while a movement step occupies goal_state.
    store.update(|world| world.units_mut().get_by_handle_mut(worker).unwrap().complex.active_goal = Some(goal));
    for tick in 1..=2 {
        if tick == 2 {
            store.update(|world| world.units_mut().get_by_handle_mut(worker).unwrap().unit.hit_points = 0);
        }
        play(&store, tick, &mut ReplyReplay::default());
        let state = next_save::decode(&script_save(&store, player).strategy, 0).unwrap();
        let mut at = 13;
        let Value::Map(values) = lua_value::decode(&state.memory, &mut at).unwrap() else { panic!("missing memory") };
        assert!(values.contains(&(OwnedKey::Str(b"storage".to_vec()), Value::Bool(true))), "{values:?}");
        assert!(values.contains(&(OwnedKey::Str(b"far_storage".to_vec()), Value::Bool(true))), "{values:?}");
        assert!(
            values.contains(&(OwnedKey::Str(b"gathering".to_vec()), Value::Int(i64::from(tick == 1)))),
            "{values:?}"
        );
    }
    retire(&store, player);
}

#[test]
fn installed_citizen_hit_uses_current_diplomacy_and_the_script_danger_switch() {
    use ee_sim::units::{eu_hit::game::run_take_hit, player_kind::EeUnitsPlayerKindTag};
    let (store, player, worker) = citizen_session(8, false);
    let enemy = PlayerId::new(5).unwrap();
    store.update(|world| {
        let mut foe = Box::new(Player::new());
        foe.kind.kind = EeUnitsPlayerKindTag::Human;
        foe.rts.player_id = PlayerId::new(5).unwrap();
        world.set_player(enemy, foe);
        let defender = world.player_by_handle_mut(player).unwrap();
        defender.kind.kind = EeUnitsPlayerKindTag::Computer;
        defender.saved.combat_state = 0;
        defender.saved.enemies[5] = 0;
    });
    let hit = |time, hostile, danger| {
        store.update(|world| {
            world.install_legacy_physics(EeUnitsPhysicsSaved { game_time: time, ..world.saved_physics() });
            world.player_by_handle_mut(player).unwrap().saved.enemies[5] = u32::from(hostile);
            let state = units_save::UnitsSave { reflex_danger: danger, reflex_militia: false, ..Default::default() };
            assert!(units_bind::units_load(world, CpHandle::from(player), &units_save::encode(&state)));
        });
        store.update(|sim_world| run_take_hit(store.as_ref(), (worker, None), 1, 5, 2, sim_world));
        store.inspect(|world| {
            let seat = world.player_by_handle(player).unwrap();
            let cp = &seat.computer().unwrap().fields;
            assert!(cp.citizen_damaged);
            let zones = cp.lists().zones.iter().map(|zone| (zone.x, zone.y, zone.time)).collect::<Vec<_>>();
            (seat.saved.combat_state, zones)
        })
    };
    assert_eq!(hit(1100, false, true), (0, vec![]));
    assert_eq!(hit(1200, true, false), (2, vec![]));
    assert_eq!(hit(1300, true, true), (2, vec![(2, 2, 1300)]));
    assert_eq!(hit(1400, true, true), (2, vec![(2, 2, 1300), (2, 2, 1400)]));
    retire(&store, player);
}

#[test]
fn installed_warship_hit_orders_a_retreat_and_respects_the_match_clock() {
    use ee_sim::{
        app::storm::{StormContinent, StormSector, StormTerrain},
        astar::continent_grid::TilePoint,
        cp::placement::EeCpPlacementObj,
        ids::{ClassId, TilePos},
        units::{eu_hit::game::run_take_hit, kinds::ObjectKind, player_kind::EeUnitsPlayerKindTag},
        world::{GoalKind, Unit, UnitClass},
    };
    let (store, player, worker) = citizen_session(8, false);
    let enemy = PlayerId::new(5).unwrap();
    store.update(|world| {
        StormTerrain {
            continents: &[StormContinent { category: ContinentCategory::Land, tiles: &[TilePoint { x: 2, y: 2 }] }],
            sectors: &[StormSector { center: [2, 2], location: [2, 2], kind: TileKind::Land, neighbors: &[] }],
            grid: &[1; 64],
        }
        .install(world)
        .unwrap();
        let mut foe = Box::new(Player::new());
        foe.rts.player_id = PlayerId::new(5).unwrap();
        world.set_player(enemy, foe);
        let defender = world.player_by_handle_mut(player).unwrap();
        defender.kind.kind = EeUnitsPlayerKindTag::Computer;
        defender.saved.enemies[5] = 1;
        let mut placement = EeCpPlacementObj::new(player);
        placement.town = Some([5, 4]);
        defender.computer_mut().unwrap().objects.placement = Some(Arc::new(placement));
        let mut class = UnitClass::new();
        class.fields.category = EEUnitCategory::kUnitCategoryNaval;
        world.unit_classes_mut().insert(ClassId::new(23), class);
        let mut ship = Box::new(Unit::new(true));
        ship.rts.unit_id = 0x0500_0001;
        ship.rts.object_kind = ObjectKind::ComplexUnit;
        ship.rts.player = Some(enemy);
        ship.rts.is_valid = true;
        ship.unit.unit_class = Some(ClassId::new(23));
        ship.unit.hit_points = 50;
        let (ship, _) = world.units_mut().insert(ship, false);
        world.units_mut().get_mut(ship).unwrap().unit.complex_unit = Some(ship);
        let citizen = world.units_mut().get_by_handle_mut(worker).unwrap();
        citizen.rts.tile = Some(TilePos::new(2, 2));
        citizen.complex.last_attacker = Some(ship);
        let state = units_save::UnitsSave { reflex_naval_flee: true, ..Default::default() };
        assert!(units_bind::units_load(world, CpHandle::from(player), &units_save::encode(&state)));
    });
    for (time, expected) in [(1100, &[1100][..]), (1200, &[1100][..]), (5100, &[1100, 5100][..])] {
        store.update(|world| {
            world.install_legacy_physics(EeUnitsPhysicsSaved { game_time: time, ..world.saved_physics() })
        });
        store.update(|sim_world| run_take_hit(store.as_ref(), (worker, None), 1, 5, 2, sim_world));
        store.inspect(|world| {
            let owner = world.player_by_handle(player).unwrap();
            let zones = &owner.computer().unwrap().fields.lists().zones;
            assert_eq!(zones.iter().map(|zone| zone.time).collect::<Vec<_>>(), expected);
            let queue = world.units().get_by_handle(worker).unwrap().owned_goal_queue(0).unwrap();
            assert!(queue.goals.iter().any(|&key| matches!(
                &world.goals().get(key).unwrap().state,
                GoalKind::Location(location) if location.forced_move && location.location == [5.,4.,0.]
            )));
        });
    }
    retire(&store, player);
}

#[test]
fn installed_citizen_refuses_movement_before_path_installation() {
    let (store, player, _) = citizen_session(12, false);
    play(&store, 1, &mut ReplyReplay::default());
    let saved = script_save(&store, player);
    let state = next_save::decode(&saved.strategy, 0).unwrap();
    let mut at = 13;
    let Value::Map(values) = lua_value::decode(&state.memory, &mut at).unwrap() else { panic!("missing memory") };
    assert!(values.contains(&(OwnedKey::Str(b"scouted".to_vec()), Value::Bool(false))), "{values:?}");
    assert!(values.contains(&(OwnedKey::Str(b"no_routes".to_vec()), Value::Bool(true))), "{values:?}");
    store.inspect(|world| {
        let p = world.player(PlayerId::new(1).unwrap()).unwrap();
        let groups = p.group_lists.as_ref().unwrap();
        assert!(groups.running.is_empty() && groups.pending.is_empty());
    });
    retire(&store, player);
}

#[test]
fn installed_citizen_receives_a_forced_move_to_a_valid_tile() {
    use ee_sim::app::storm::{StormContinent, StormSector, StormTerrain};
    use ee_sim::astar::continent_grid::TilePoint;
    let (store, player, worker) = citizen_session(12, false);
    // The only path follows a bend outside the issuing unit's sector.
    // More than 15 expansions force the search past the issuing turn.
    let corridor: Vec<_> = (2..=10)
        .map(|y| [2, y])
        .chain((3..=9).map(|x| [x, 10]))
        .chain((3..10).rev().map(|y| [9, y]))
        .chain((5..9).rev().map(|x| [x, 3]))
        .collect();
    let mut grid = [1u16; 144];
    let mut links = vec![Vec::new(); corridor.len()];
    for (i, &[x, y]) in corridor.iter().enumerate() {
        let id = i as u16 + 1;
        grid[(x * 12 + y) as usize] = id;
        if i != 0 {
            links[i - 1].push(id);
            links[i].push(id - 1);
        }
    }
    let sectors: Vec<_> = corridor
        .iter()
        .zip(&links)
        .map(|(&center, neighbors)| StormSector { center, location: center, kind: TileKind::Land, neighbors })
        .collect();
    let graph = StormTerrain {
        continents: &[StormContinent { category: ContinentCategory::Land, tiles: &[TilePoint { x: 2, y: 2 }] }],
        sectors: &sectors,
        grid: &grid,
    };
    store.update(|world| {
        graph.install(world).unwrap();
        let unit = world.units_mut().get_by_handle_mut(worker).unwrap();
        unit.rts.tile = Some(ee_sim::ids::TilePos::new(2, 2));
    });
    let mut replies = ReplyReplay::default();
    play(&store, 1, &mut replies);
    let saved = script_save(&store, player);
    let state = next_save::decode(&saved.strategy, 0).unwrap();
    let mut at = 13;
    let Value::Map(values) = lua_value::decode(&state.memory, &mut at).unwrap() else { panic!("missing memory") };
    assert!(values.contains(&(OwnedKey::Str(b"scouted".to_vec()), Value::Bool(true))), "{values:?}");
    assert!(values.contains(&(OwnedKey::Str(b"inland".to_vec()), Value::Bool(true))), "{values:?}");
    assert!(values.contains(&(OwnedKey::Str(b"formed".to_vec()), Value::Bool(true))), "{values:?}");
    assert!(values.contains(&(OwnedKey::Str(b"moved".to_vec()), Value::Bool(true))), "{values:?}");
    let group_id = store.inspect(|world| {
        let p = world.player(PlayerId::new(1).unwrap()).unwrap();
        assert_eq!(p.rts.slot, 8);
        assert!(world.groups().get(p.objects.active_group).unwrap().units.is_empty());
        let groups = p.group_lists.as_ref().unwrap();
        assert_eq!(groups.running.len(), 1);
        let group = world.groups().get(groups.running[0]).unwrap();
        assert_eq!(group.units, [worker]);
        use ee_sim::units::group_obj::GroupRecords;
        assert_eq!(world.path_member(0x0100_0001), Some(worker));
        assert_eq!(world.path_member(0x0200_0001), None);
        let formation = ee_sim::formations::units::formation_fields_in(world, group.formation);
        assert_eq!(formation.kind, ee_sim::formations::FormationKind::ShallowWedge);
        assert!(formation.b5c);
        let ee_sim::world::GoalKind::Location(location) = &world.goals().get(group.goal).unwrap().state else {
            panic!("missing location order")
        };
        assert!(location.forced_move);
        assert_eq!(location.location[..2], [5.5, 3.5]);
        assert_eq!(group.requests.len(), 1);
        groups.running[0]
    });
    for tick in 2..=4 {
        play(&store, tick, &mut replies);
        if store.inspect(|world| world.groups().get(group_id).unwrap().requests.is_empty()) {
            break;
        }
    }
    store.inspect(|world| {
        let group = world.groups().get(group_id).unwrap();
        assert!(group.requests.is_empty());
        let unit = world.units().get_by_handle(worker).unwrap();
        let queue = unit.owned_goal_queue(0).unwrap();
        let points: Vec<_> = queue
            .goals
            .iter()
            .filter_map(|&key| {
                let ee_sim::world::GoalKind::Location(location) = &world.goals().get(key)?.state else {
                    return None;
                };
                location.auto_waypoint.then_some([location.location[0], location.location[1]])
            })
            .collect();
        assert!(points.contains(&[2.5, 10.5]), "missing bend in route {points:?}");
        assert!(points.contains(&[9.5, 3.5]), "missing return leg in route {points:?}");
    });
    retire(&store, player);
}

fn check_wall_order(funded: bool) {
    use ee_sim::ids::ClassId;
    let (store, player, worker) = citizen_session(10, funded);
    let me = PlayerId::new(1).unwrap();
    play(&store, 1, &mut ReplyReplay::default());
    let saved = script_save(&store, player);
    let state = next_save::decode(&saved.strategy, 0).unwrap();
    let mut at = 13;
    let Value::Map(values) = lua_value::decode(&state.memory, &mut at).unwrap() else { panic!("missing memory") };
    for (key, expected) in [
        ("site", Value::Bool(true)),
        ("blocked", Value::Bool(false)),
        ("no_path", Value::Bool(true)),
        ("wall", Value::Bool(true)),
        ("build", Value::Str(b"cannot_afford".to_vec())),
        ("epoch_gate", Value::Bool(true)),
        ("gate", Value::Str(b"cannot_place".to_vec())),
        ("invalid", Value::Str(b"bad_argument".to_vec())),
    ] {
        assert!(values.contains(&(OwnedKey::Str(key.as_bytes().to_vec()), expected)), "{key}: {values:?}");
    }
    store.inspect(|world| {
        let p = world.player(me).unwrap();
        assert_eq!(p.rts.slot, 8);
        assert!(world.groups().get(p.objects.active_group).unwrap().units.is_empty());
        // The active phase promotes the pending group before the tick returns.
        let groups = p.group_lists.as_ref().unwrap();
        assert!(groups.pending.is_empty());
        assert_eq!(groups.running.len(), 1);
        let wall = world.groups().get(groups.running[0]).unwrap();
        assert_eq!(wall.units, [worker]);
        assert_eq!(wall.player, Some(player));
        let mut pieces = world.units().iter().filter(|(_, unit)| unit.unit.unit_class == Some(ClassId::new(32)));
        if funded {
            let (key, piece) = pieces.next().expect("first wall foundation");
            assert_eq!(piece.rts.player, Some(me));
            assert_eq!(piece.rts.tile_or_far(), [2, 3]);
            assert_eq!(piece.unit.complex_unit, Some(key));
            assert_eq!(piece.unit.hit_points, 1);
            assert!(piece.complex.is_paid_for);
            assert!(!piece.complex.is_built);
            assert_eq!(p.saved.resource_caps[3], 0);
        } else {
            assert_eq!(p.saved.resource_caps[3], 7);
        }
        assert!(pieces.next().is_none());
    });
    retire(&store, player);
}

/// Install one graphic per name, each with its own model. A world with a map refuses them.
fn install_test_graphics<const N: usize>(world: &mut World, names: [&[u8]; N]) {
    use ee_sim::geom::{
        catalog::CatalogBuilder,
        graphic::row_models,
        graphic_store::{GraphicDefinition, GraphicTable},
        model_store::{CemFrame, CemModel, Counts},
        model_tree::ModelTree,
    };
    let mesh = CemModel {
        counts: Some(Counts { vertex: 1, frame: 1, ..Default::default() }),
        frames: vec![CemFrame { points: vec![Default::default()], ..Default::default() }],
        ..Default::default()
    };
    let mut models = CatalogBuilder::default();
    let mut table = GraphicTable::default();
    for (index, name) in names.into_iter().enumerate() {
        let mut graphic = GraphicDefinition::default();
        graphic.fields.media_index = index as i32 + 1;
        let parts = [b"".as_slice(); ee_data::tables::EE_DATA_GRAPHIC_STATES];
        models.add_model(row_models(name, parts, &graphic.fields).0, ModelTree::from_cem(&mesh, &[]));
        models.add_row(index, name, parts, &graphic.fields);
        table.push(graphic);
    }
    let media = table.media();
    table.install_models(models.finish().into());
    world.install_graphics(table);
    let mut data = (**world.data()).clone();
    data.media = media;
    world.install_data(data.into());
}

#[test]
fn a_foundation_gets_the_model_of_its_class_with_the_first_work() {
    use ee_sim::{
        ids::{ClassId, GraphicObjectHandle},
        units::{
            goal_calls, goal_obj,
            rust_goal::{GoalAction, GoalArgs},
        },
    };
    const FOUNDATION_1: usize = 0x136;
    let (store, player, worker) = citizen_session(10, true);
    let me = PlayerId::new(1).unwrap();
    let [(_, foundation), (_, wall)] = store.update(|world| {
        // Twenty steps of work build the wall.
        let stats = world.player(me).unwrap().objects.upgrades.clone();
        world.upgrade_mut(stats[17]).unwrap().fields.work_rate = 100;
        world.upgrade_mut(stats[32]).unwrap().fields.build_time_scale = 1.;
        let tree = world.player(me).unwrap().objects.technologies.unwrap();
        let node = world.tech().tree_get(tree, TechnologyId::new(1130)).unwrap();
        world.tech_mut().node_data_mut(node).unwrap().fields.build_time = 2000;
        let graphics = [0, 1].map(|index| {
            let graphic = GraphicObjectHandle::from_media_index(world.data(), index);
            (graphic, world.graphics().model(graphic, 0).expect("a model"))
        });
        let base = world.register_upgrade(ee_sim::world::UnitClassUpgrade::new(None));
        let objects = &mut world.player_mut(me).unwrap().objects;
        objects.upgrades.resize(FOUNDATION_1 + 1, None);
        objects.upgrades[FOUNDATION_1] = Some(base);
        let pair = [Some(base), objects.upgrades[32]];
        for (upgrade, (graphic, _)) in pair.into_iter().zip(graphics) {
            world.upgrade_mut(upgrade).unwrap().links.model = graphic;
        }
        graphics
    });
    assert_ne!(foundation, wall);
    let piece = || {
        store.inspect(|world| {
            let unit = world.units().iter().find(|(_, unit)| unit.unit.unit_class == Some(ClassId::new(32)))?.1;
            Some((unit.unit.hit_points, unit.physical_model.model))
        })
    };
    play(&store, 1, &mut ReplyReplay::default());
    assert_eq!(piece(), Some((1, Some(foundation))));
    // The fixture's citizen has no unit script, so nothing moves it to the site. Its work is asked for directly.
    let worker = Some(worker);
    store.update(|world| {
        let site = world.units().iter().find(|(_, unit)| unit.unit.unit_class == Some(ClassId::new(32))).unwrap().1;
        let site = site.key();
        let goal = goal_calls::build_in(store.as_ref(), true, Some(player), site, world);
        goal_obj::invoke_in(store.as_ref(), goal, GoalAction::Work, GoalArgs::Unit(worker), world);
    });
    let (points, model) = piece().unwrap();
    assert!((2..100).contains(&points), "{points}");
    assert_eq!(model, Some(wall));
    retire(&store, player);
}

#[test]
fn computer_advancing_an_epoch_leaves_the_line_upgrade_for_paid_research() {
    use ee_sim::tech::nodes::BoundTree;
    use ee_sim::units::player_kind::EeUnitsPlayerKindTag;

    let (store, player) = session(None);
    let slot = PlayerId::new(1).unwrap();
    store.update(|world| {
        let tech = world.tech_mut();
        let tree = tech.new_tree();
        let start = tech.prepare_epoch(tree, 0);
        tech.node_data_mut(start).unwrap().fields.id = TechnologyId::new(0);
        let age = tech.prepare_epoch(tree, 1);
        tech.node_data_mut(age).unwrap().fields.id = TechnologyId::new(1);
        let conversion = tech.prepare_node(age);
        let upgrade = TechnologyId::new(2051);
        let data = &mut tech.node_data_mut(conversion).unwrap().fields;
        data.id = upgrade;
        data.kind = 7;
        data.researched_with_epoch = true;
        data.costs[4] = 50;
        tech.index_database_node(age, 0, conversion);
        tech.finish_database(tree, 2);
        tech.fields_mut(age).is_available = true;
        tech.fields_mut(conversion).is_available = true;
        let fields = tech.tree_fields_mut(tree);
        fields.player = Some(player);
        fields.player_index = i32::from(slot.raw());
        fields.current_epoch = 0;
        fields.end_epoch = 1;
        let seat = world.player_mut(slot).unwrap();
        seat.kind.kind = EeUnitsPlayerKindTag::Computer;
        seat.objects.technologies = Some(tree);
        seat.computer_mut().unwrap().fields.lists = Some(Box::default());
        seat.saved.resource_caps[4] = 0;
        let active = BoundTree::resolve(world, tree).unwrap();
        active.walk_in(store.as_ref()).research(TechnologyId::new(1), None, world);
        assert_eq!(world.tech().tree_fields(tree).current_epoch, 1);
        assert!(world.tech().fields(age).is_researched);
        assert!(!world.tech().fields(conversion).is_researched);
        assert!(world.tech_available(conversion));
        assert_eq!(world.player(slot).unwrap().saved.resource_caps[4], 0);
    });
    retire(&store, player);
}

#[test]
fn computer_epoch_payment_uses_installed_difficulty_until_the_lobby_is_published() {
    use ee_data::tables::{EeDataGameVariantFields, SimulationData};
    use ee_sim::units::player_kind::{pay, EeUnitsPlayerKindTag};

    for live in [false, true] {
        let mut header = Box::<Header>::default();
        header.lobby.difficulty = 0;
        let (store, player) = session(live.then_some(&mut header));
        let slot = PlayerId::new(1).unwrap();
        let (epoch, research) = store.update(|world| {
            let mut data = SimulationData::default();
            data.rules.game_options.difficulties.resize(2, Default::default());
            data.rules.game_options.difficulties[0].ai_cheats = 0;
            data.rules.game_options.difficulties[1].ai_cheats = 4;
            data.variants.push(EeDataGameVariantFields {
                first_epoch_cost_factor: 1.,
                epoch_cost_factor: 1.,
                second_epoch_cost_factor: 1.,
                ..Default::default()
            });
            world.install_data(data.into());
            world.population_rules = Some(PopulationRules { lobby_difficulty: 1, ..POPULATION });

            let tech = world.tech_mut();
            let tree = tech.new_tree();
            let epoch = tech.prepare_epoch(tree, 0);
            let research = tech.prepare_node(epoch);
            for (node, id) in [(epoch, 0), (research, 120)] {
                let data = &mut tech.node_data_mut(node).unwrap().fields;
                data.id = TechnologyId::new(id);
                data.costs[3] = 10;
            }
            tech.index_database_node(epoch, 0, research);
            tech.finish_database(tree, 1);
            let buyer = world.player_mut(slot).unwrap();
            buyer.kind.kind = EeUnitsPlayerKindTag::Computer;
            buyer.objects.technologies = Some(tree);
            buyer.saved.resource_caps[3] = 50;
            buyer.computer_mut().unwrap().fields.is_cheating = false;
            (Some(epoch), Some(research))
        });
        let wood = || store.inspect(|world| world.player(slot).unwrap().saved.resource_caps[3]);
        store.update(|sim_world| pay(store.as_ref(), player, epoch, ClassId::new(32), 1., sim_world));
        let after_epoch = if live { 40 } else { 50 };
        assert_eq!(wood(), after_epoch);
        store.update(|sim_world| pay(store.as_ref(), player, research, ClassId::new(32), 0.5, sim_world));
        assert_eq!(wood(), after_epoch - 5);
        // A staged human with computer data still attached pays the ordinary price.
        store.update(|world| world.player_mut(slot).unwrap().kind.kind = EeUnitsPlayerKindTag::Human);
        store.update(|sim_world| pay(store.as_ref(), player, epoch, ClassId::new(32), 1., sim_world));
        assert_eq!(wood(), after_epoch - 15);
        store.update(|world| world.player_mut(slot).unwrap().kind.kind = EeUnitsPlayerKindTag::Computer);
        retire(&store, player);
    }
}

#[test]
fn production_rechecks_cost_and_honors_the_live_controller_before_charging() {
    use ee_sim::units::player_kind::{can_produce, EeUnitsPlayerKindTag};
    let (store, player) = session(None);
    let slot = PlayerId::new(1).unwrap();
    let node = store.update(|world| {
        let tech = world.tech_mut();
        let tree = tech.new_tree();
        let epoch = tech.prepare_epoch(tree, 0);
        tech.node_data_mut(epoch).unwrap().fields.id = TechnologyId::new(0);
        let node = tech.prepare_node(epoch);
        let data = tech.node_data_mut(node).unwrap();
        data.fields.id = TechnologyId::new(120);
        data.fields.costs[3] = 10;
        data.classes.classes.push(ClassId::new(1));
        tech.fields_mut(node).is_available = true;
        tech.index_database_node(epoch, 0, node);
        tech.finish_database(tree, 1);
        let buyer = world.player_mut(slot).unwrap();
        buyer.kind.kind = EeUnitsPlayerKindTag::Computer;
        buyer.objects.technologies = Some(tree);
        buyer.saved.resource_caps[3] = 9;
        buyer.computer_mut().unwrap().fields.is_cheating = false;
        node
    });
    let allowed = |id, check| {
        store.update(|sim_world| {
            can_produce(store.as_ref(), player, (id, Some(ClassId::new(32)), 1), check, 3, None, sim_world)
        })
    };
    // Computer players accept epochs even when the tree lacks the entry.
    assert!(allowed(Some(TechnologyId::new(14)), true));
    assert!(!allowed(Some(TechnologyId::new(15)), false));
    assert!(allowed(Some(TechnologyId::new(120)), false));
    assert!(!allowed(Some(TechnologyId::new(120)), true));
    store.update(|world| world.player_mut(slot).unwrap().saved.resource_caps[3] = 10);
    assert!(allowed(Some(TechnologyId::new(120)), true));
    store.update(|world| world.tech_mut().node_data_mut(node).unwrap().fields.kind = 5);
    assert!(!allowed(Some(TechnologyId::new(120)), true));
    store.update(|world| world.player_mut(slot).unwrap().kind.kind = EeUnitsPlayerKindTag::Human);
    assert!(allowed(Some(TechnologyId::new(120)), true));
    assert!(!allowed(Some(TechnologyId::new(14)), true));
    store.update(|world| {
        let buyer = world.player_mut(slot).unwrap();
        assert_eq!(buyer.saved.resource_caps[3], 10);
        buyer.kind.kind = EeUnitsPlayerKindTag::Computer;
    });
    retire(&store, player);
}

#[test]
fn lua_chooses_and_pays_for_an_improvement_from_installed_tech_records() {
    use ee_data::tables::{upgrade_default, EeDataGameVariantFields, SimulationData};
    use ee_data::world_constants::EEWorldConstant::kWorldUnitImprovementPointsMax;
    use ee_sim::ids::UpgradeDataHandle;
    use ee_sim::{
        ids::ClassId,
        units::kinds::ObjectKind,
        world::{Unit, UnitClass, UnitClassUpgrade},
    };
    let mut header = Box::<Header>::default();
    let (live, player) = session(Some(&mut header));
    let (restored, other) = session(None);
    let slot = PlayerId::new(1).unwrap();
    for store in [&live, &restored] {
        store.update(|world| {
            let mut data = SimulationData::default();
            data.variants.push(EeDataGameVariantFields { first_epoch_cost_factor: 1., ..Default::default() });
            let limit = kWorldUnitImprovementPointsMax as usize;
            data.world_entries.resize(limit + 1, Default::default());
            data.world_entries[limit].long_value = 10;
            let mut row = upgrade_default();
            row.max_level = 3;
            row.factors[9].offset = 0.1;
            // The payment truncates 7 * 1.125 to seven. Rounding a
            // separate Lua quote to eight would suppress the order.
            row.factors[9].scale = 1.125;
            row.factors[13].scale = 2.;
            data.upgrades.push(Some((1, row)));
            world.install_data(data.into());

            let tech = world.tech_mut();
            let tree = tech.new_tree();
            let epoch = tech.prepare_epoch(tree, 0);
            tech.fields_mut(epoch).required_sol = 4;
            tech.node_data_mut(epoch).unwrap().fields.id = TechnologyId::new(0);
            let node = tech.prepare_node(epoch);
            let fields = &mut tech.node_data_mut(node).unwrap().fields;
            fields.id = TechnologyId::new(120);
            fields.costs[3] = 7;
            tech.node_data_mut(node).unwrap().classes.classes.push(ClassId::new(1));
            tech.fields_mut(node).is_available = true;
            tech.index_database_node(epoch, 0, node);
            tech.finish_database(tree, 1);

            let class = ClassId::new(1);
            let mut kind = UnitClass::new();
            kind.fields.unit_type = ClassId::new(1);
            kind.fields.category = EEUnitCategory::kUnitCategoryLand;
            kind.fields.technology = Some(TechnologyId::new(120));
            kind.fields.hit_points = 50;
            kind.links.improvements = UpgradeDataHandle::from_raw(1);
            world.unit_classes_mut().insert(class, kind);
            let mut stats = UnitClassUpgrade::new(Some(class));
            stats.fields.cost_scale = 1.;
            let upgrade = world.register_upgrade(stats);

            let mut unit = Box::new(Unit::new(true));
            unit.rts.object_kind = ObjectKind::ComplexUnit;
            unit.rts.player = Some(slot);
            unit.rts.unit_id = 0x0100_0001;
            unit.rts.is_valid = true;
            unit.rts.tile_xy = Some([0, 0]);
            unit.unit.hit_points = 50;
            unit.unit.unit_class = Some(class);
            let (key, handle) = world.units_mut().insert(unit, false);
            world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
            let p = world.player_mut(slot).unwrap();
            p.rts.slot = 8;
            p.buckets[1].first = Some(handle);
            p.buckets[1].count = 1;
            p.objects.first_unit = Some(handle);
            p.objects.last_unit = p.objects.first_unit;
            p.objects.technologies = Some(tree);
            p.objects.upgrades = vec![None, Some(upgrade)];
            p.saved.resource_caps[3] = 40;
        });
        if Rc::ptr_eq(store, &live) {
            use ee_sim::world::game_log::LogRecord;
            let log = store.inspect(|world| world.shared.log.clone());
            let records = log.connect().unwrap();
            // The receiver stays here. No writer consumes the open record.
            log.open(std::fs::File::open(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")).unwrap());
            let (end, ai) = turn_with_log(store, 0, true);
            let catalog = [Entry { id: b"probe".to_vec(), script: b"probe".to_vec(), ..Default::default() }];
            ai.replay(store, &catalog, &Default::default(), &mut ReplyReplay::default()).unwrap();
            store.update(|world| end.finish(0, world));
            log.close();
            let receipts: Vec<_> = records
                .try_iter()
                .filter_map(|record| {
                    let LogRecord::Line(line) = record else { return None };
                    let (_, fields) = line.split_once(" next.cmd improve ")?;
                    Some(fields.split_once(" | ").unwrap().0.to_owned())
                })
                .collect();
            assert_eq!(
                receipts,
                [
                    "n=0 a=1 b=13 ids=710c5b8c first=16777217 result=refused reason=cannot_afford",
                    "n=1 a=1 b=9 ids=710c5b8c first=16777217 result=ok reason=none",
                ]
            );
        } else {
            play(store, 1, &mut ReplyReplay::default());
        }
        store.inspect(|world| {
            let buyer = world.player(slot).unwrap();
            assert_eq!(buyer.rts.slot, 8);
            assert_eq!(buyer.saved.resource_caps[3], 33);
            assert_eq!(
                buyer.fields.queued.map[&ee_sim::ids::ClassId::new(1)].1,
                [ee_sim::game_ids::EEImprovementKind::kImprovementHitPoints]
            );
        });
    }
    assert_eq!(script_save(&restored, other), script_save(&live, player));
    retire(&live, player);
    retire(&restored, other);
}

/// `ai.techs{into = list}` against a list read anew, field by field, and its text against one the script packs itself.
#[test]
fn a_kept_technology_list_equals_one_read_anew() {
    use ee_data::tables::{EeDataGameVariantFields, SimulationData};
    use ee_sim::{ids::ClassId, world::UnitClass};
    const SCRIPT: &str = r#"
        local keep, turn = {}, 0
        local function equal(a, b)
            if type(a) ~= "table" or type(b) ~= "table" then return a == b end
            for k, v in pairs(a) do if not equal(v, b[k]) then return false end end
            for k in pairs(b) do if a[k] == nil then return false end end
            return true
        end
        local function pack(list)
            local rows = {}
            for i, t in ipairs(list) do
                local flags = 0
                for k, name in ipairs({"researched", "available", "obsolete", "producible", "affordable"}) do
                    if t[name] then flags = flags | 1 << (k - 1) end
                end
                local c = t.cost
                rows[i] = table.concat({t.id, flags, t.obsolete_epoch, c.food, c.wood, c.stone, c.gold, c.iron}, ",")
            end
            return table.concat(rows, ";")
        end
        return {step = function() return {} end, micro = function(info, memory)
            turn = turn + 1
            if turn == 4 then keep[3] = {id = 122} end
            local fresh, first = ai.techs{epoch = 0}, keep[1]
            local list, text, same = ai.techs{epoch = 0, into = keep}
            memory.count, memory.text = #list, text
            memory.right = list == keep and equal(list, fresh) and text == pack(fresh)
            memory.same, memory.held = same, list[1] == first
        end}"#;
    let mut header = Box::<Header>::default();
    let (store, player) = session_with_module(Some(&mut header), Some(SCRIPT.into()), false);
    let node = store.update(|world| {
        let mut data = SimulationData::default();
        data.variants.push(EeDataGameVariantFields { first_epoch_cost_factor: 1., ..Default::default() });
        world.install_data(data.into());
        let tech = world.tech_mut();
        let tree = tech.new_tree();
        let epoch = tech.prepare_epoch(tree, 0);
        tech.node_data_mut(epoch).unwrap().fields.id = TechnologyId::new(0);
        let [made, _] = [(120, true), (121, false)].map(|(id, makes)| {
            let node = tech.prepare_node(epoch);
            let data = tech.node_data_mut(node).unwrap();
            data.fields.id = TechnologyId::new(id);
            data.fields.makes_unit = makes;
            data.fields.unit_class = Some(ClassId::new(1));
            data.fields.costs[3] = 7;
            data.classes.classes.push(ClassId::new(1));
            tech.index_database_node(epoch, 0, node);
            node
        });
        tech.finish_database(tree, 1);
        for id in [1, 2] {
            let mut kind = UnitClass::new();
            kind.fields.unit_type = ClassId::new(id);
            kind.fields.technology = Some(TechnologyId::new(120));
            world.unit_classes_mut().insert(ClassId::new(id), kind);
        }
        world.player_mut(PlayerId::new(1).unwrap()).unwrap().objects.technologies = Some(tree);
        made
    });
    let mut texts = vec![];
    for (turn, same, held) in [(1, false, false), (2, true, true), (3, false, false), (4, false, true)] {
        store.update(|world| match turn {
            2 => {
                world.tech_mut().fields_mut(node).is_researched = true;
                world.tech_mut().fields_mut(node).obsolete_epoch = 5;
                world.tech_mut().node_data_mut(node).unwrap().fields.costs[3] = 9;
            }
            3 => world.tech_mut().node_data_mut(node).unwrap().fields.unit_class = Some(ClassId::new(2)),
            _ => {}
        });
        play(&store, turn, &mut ReplyReplay::default());
        let state = next_save::decode(&script_save(&store, player).strategy, 0).unwrap();
        let Value::Map(values) = lua_value::decode(&state.memory, &mut 13).unwrap() else { panic!("missing memory") };
        let value =
            |name: &[u8]| values.iter().find(|(key, _)| *key == OwnedKey::Str(name.to_vec())).map(|(_, v)| v.clone());
        assert_eq!(value(b"right"), Some(Value::Bool(true)), "turn {turn}: {:?}", value(b"text"));
        assert_eq!(value(b"count"), Some(Value::Int(2)));
        assert_eq!((value(b"same"), value(b"held")), (Some(Value::Bool(same)), Some(Value::Bool(held))), "turn {turn}");
        texts.push(value(b"text"));
    }
    assert_ne!(texts[0], texts[1]);
    retire(&store, player);
}

#[test]
fn installed_orders_hold_live_units_and_restore_selection_after_locking_gates() {
    use ee_sim::{
        ids::ClassId,
        units::kinds::ObjectKind,
        world::{Unit, UnitClass},
    };
    let mut header = Box::<Header>::default();
    let (live, player) = session(Some(&mut header));
    let (restored, other) = session(None);
    let slot = PlayerId::new(1).unwrap();
    let sessions = [&live, &restored].map(|store| {
        let units = store.update(|world| {
            let units = [(1, EEUnitCategory::kUnitCategoryLand), (2, EEUnitCategory::kUnitCategoryGate)].map(
                |(index, category)| {
                    let class = ClassId::new(index);
                    world.unit_classes_mut().insert(class, UnitClass::new());
                    world.class_mut(class).unwrap().fields.category = category;
                    let mut unit = Box::new(Unit::new(true));
                    unit.rts.object_kind = ObjectKind::ComplexUnit;
                    unit.rts.player = Some(slot);
                    unit.rts.unit_id = 0x0100_0000 | index as u32;
                    unit.rts.is_valid = true;
                    unit.rts.tile_xy = Some([2, 3]);
                    unit.unit.hit_points = 50;
                    unit.unit.unit_class = Some(class);
                    let (key, handle) = world.units_mut().insert(unit, false);
                    world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
                    let bucket = &mut world.player_mut(slot).unwrap().buckets[index as usize];
                    bucket.first = Some(handle);
                    bucket.count = 1;
                    (key, handle)
                },
            );
            let [(first, head), (last, tail)] = units;
            world.units_mut().get_mut(first).unwrap().rts.next = Some(last);
            world.units_mut().get_mut(last).unwrap().rts.previous = Some(first);
            let p = world.player_mut(slot).unwrap();
            p.rts.slot = 8;
            p.objects.first_unit = Some(head);
            p.objects.last_unit = Some(tail);
            [first, last]
        });
        (store, units)
    });
    for tick in 1..=2 {
        for (store, [soldier, gate]) in sessions {
            play(store, tick, &mut ReplyReplay::default());
            store.inspect(|world| {
                let owner = world.player(slot).unwrap();
                assert_eq!(owner.rts.slot, 8);
                let group = owner.objects.active_group;
                assert!(world.groups().get(group).unwrap().units.is_empty());
                assert_eq!(world.units().holders(gate), Some(1));
                assert_eq!(world.units().get(gate).unwrap().complex.is_locked, tick == 1);
                assert_eq!(world.units().get(soldier).unwrap().complex.is_detached_from_ai, tick == 1);
            });
        }
        let saved = script_save(&restored, other);
        assert_eq!(saved, script_save(&live, player));
        let state = next_save::decode(&saved.strategy, 0).unwrap();
        let mut at = 13;
        let Value::Map(values) = lua_value::decode(&state.memory, &mut at).unwrap() else { panic!("missing memory") };
        assert!(values.contains(&(OwnedKey::Str(b"handled".to_vec()), Value::Int(if tick == 1 { 2 } else { 1 }))));
    }
    retire(&live, player);
    retire(&restored, other);
}

#[path = "../examples/support/opponent.rs"]
mod opponent;

#[test]
fn offline_match_restores_lua_cooldown_and_market_after_the_first_purchase() {
    use ee_sim::units::tick_driver::offline::{self, ComputerSeat, Roster, Seat};
    use opponent::Opponent;

    fn roster(saved: Option<&[u8]>) -> Rc<WorldStore> {
        let mut world = World::new();
        let roster = if let Some(bytes) = saved {
            Roster::decode(bytes).unwrap()
        } else {
            let human = Seat::human(PlayerId::new(1).unwrap());
            let mut ai = Seat::computer(
                PlayerId::new(2).unwrap(),
                ComputerSeat {
                    active: true,
                    started: true,
                    population_cap: 31,
                    next_population_time: i32::MAX,
                    ..Default::default()
                },
            );
            ai.saved.resource_caps[5] = 1_000_000;
            Roster { seats: vec![human, ai], teams: vec![] }
        };
        roster.install(&mut world).unwrap();
        world.set_standalone_rate(1, 1.);
        world.publish_clock();
        Rc::new(WorldStore::new(world))
    }

    fn step(store: &Rc<WorldStore>, opponent: &mut Opponent, tick: u32) -> Vec<u32> {
        store.update(|world| {
            world.install_legacy_physics(EeUnitsPhysicsSaved { ticks_to_process: 1, ..world.saved_physics() })
        });
        let inputs = offline::Inputs { scripts: Some(opponent.scripts()), ..Default::default() };
        offline::advance(store, inputs).unwrap().unwrap();
        drop(store.update(World::take_outputs));
        if tick == 16 {
            // The trigger is delivered after AI. Wood belongs to the round.
            store.update(|world| world.player_mut(PlayerId::new(2).unwrap()).unwrap().saved.resource_caps[3] = 17);
        }
        opponent.check_tick(tick);
        let mut words = Vec::new();
        opponent.observe(|w| words.push(w));
        words
    }

    let live = roster(None);
    let mut original = Opponent::install(&live, None).unwrap();
    for tick in 1..=24 {
        step(&live, &mut original, tick);
    }
    let bytes = original.save().unwrap();
    let seats = live.inspect(Roster::capture).unwrap().encode().unwrap();
    assert!(offline::AiCheckpoint::decode(&bytes[..bytes.len() - 1]).is_err());
    let resumed = roster(Some(&seats));
    resumed.update(|world| world.install_legacy_physics(live.inspect(|world| world.saved_physics())));
    resumed.update(|world| world.restore_gameplay_seed(live.inspect(|world| world.gameplay_seed())));
    let saved = offline::AiCheckpoint::decode(&bytes).unwrap();
    let mut restored = Opponent::install(&resumed, Some(&saved)).unwrap();
    saved.restore(&resumed, None).unwrap();
    for tick in 25..=275 {
        assert_eq!(step(&live, &mut original, tick), step(&resumed, &mut restored, tick), "opponent on tick {tick}");
    }
}

#[test]
fn wonder_query_uses_current_victory_settings_and_hides_unexplored_tiles() {
    use ee_sim::{
        ids::{ClassId, TilePos},
        scenario::round::OfflineRound,
        units::{
            game_over::OfflineVictory,
            kinds::ObjectKind,
            tick_driver::offline::{advance, Inputs as TickInputs, Scripts},
        },
        world::{Map, Unit, UnitClass},
    };
    for published in [true, false] {
        let mut header = Box::<Header>::default();
        header.fields.victory_enabled = true;
        header.fields.number_of_wonders_to_win = 5;
        let (store, player) = session(published.then_some(header.as_mut()));
        let manager = store.update(|world| {
            world.standalone_options =
                Some(EeAppOptionsFields { victory: true, wonders_for_victory: 4, ..Default::default() });
            let mut map = Box::new(Map::new(1.));
            map.rts.size = 2;
            map.reserve_tiles(1);
            map.reset_grid(4);
            let (tile, _) = map.take_next_tile(0.).unwrap();
            map.set_grid_slot(1, 0, Some(tile));
            world.install_map(map);
            let slot = PlayerId::new(4).unwrap();
            world.player_mut(PlayerId::new(1).unwrap()).unwrap().saved.enemies[4] = 1;
            let tech = world.tech_mut();
            let tree = tech.new_tree();
            let epoch = tech.prepare_epoch(tree, 0);
            let node = tech.prepare_node(epoch);
            let fields = &mut tech.node_data_mut(node).unwrap().fields;
            fields.id = TechnologyId::new(120);
            fields.kind = 4;
            tech.index_database_node(epoch, 0, node);
            tech.finish_database(tree, 1);
            let class = ClassId::new(2);
            let mut kind = UnitClass::new();
            kind.fields.unit_type = ClassId::new(2);
            kind.fields.category = EEUnitCategory::kUnitCategoryBuilding;
            kind.fields.technology = Some(TechnologyId::new(120));
            world.unit_classes_mut().insert(class, kind);
            let mut unit = Box::new(Unit::new(true));
            unit.rts.object_kind = ObjectKind::ComplexUnit;
            unit.rts.player = Some(slot);
            unit.rts.unit_id = 0x0400_0001;
            unit.rts.is_valid = true;
            unit.rts.tile = Some(TilePos::new(1, 0));
            unit.rts.tile_xy = Some([1, 0]);
            unit.unit.hit_points = 10;
            unit.unit.unit_class = Some(class);
            unit.complex.is_built = true;
            let (key, handle) = world.units_mut().insert(unit, false);
            world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
            let mut owner = Box::new(Player::new());
            owner.rts.player_id = PlayerId::new(4).unwrap();
            // An offline round ends the match when no active human remains.
            owner.kind.kind = ee_sim::units::player_kind::EeUnitsPlayerKindTag::Human;
            owner.lists = Some(Box::default());
            owner.lists.as_deref_mut().unwrap().wonders.push(handle);
            owner.objects.first_unit = Some(handle);
            owner.objects.last_unit = owner.objects.first_unit;
            owner.objects.technologies = Some(tree);
            if published {
                header.rts.num_players = 5;
                header.rts.players[4] = Some(world.name_player(&mut owner));
                world.rts_record = header.rts;
            }
            world.set_player(slot, owner);
            world.initialize_player_groups(slot);
            world.scenario_mut().new_manager()
        });
        let victory =
            OfflineVictory { manager, enabled: false, cinematic: false, scenario: true, local: None, wonders: 3 };
        let mut round = OfflineRound { victory, difficulty: 1, time_of_day: 0., speed: 1. };
        let catalog = [Entry { id: b"probe".to_vec(), script: b"probe".to_vec(), ..Default::default() }];
        let scripts =
            Scripts { catalog: &catalog, civilizations: &Default::default(), replies: &mut ReplyReplay::default() };
        store.update(|world| {
            world.install_legacy_physics(EeUnitsPhysicsSaved { ticks_to_process: 1, ..world.saved_physics() })
        });
        let input = TickInputs { scripts: Some(scripts), round: Some(&mut round), ..Default::default() };
        assert_eq!(advance(&store, input).unwrap().unwrap().result, Some(0));
        for explored in [false, true] {
            if explored {
                store.update(|world| {
                    let tile = world.map_mut().unwrap().tile_mut(1, 0).unwrap();
                    tile.resize_visibility(1);
                    tile.set_visibility_word(0, 1 << 16);
                });
                play(&store, 2, &mut ReplyReplay::default());
            }
            let saved = script_save(&store, player);
            let state = next_save::decode(&saved.strategy, 0).unwrap();
            let mut at = 13;
            let Value::Map(values) = lua_value::decode(&state.memory, &mut at).unwrap() else {
                panic!("missing memory")
            };
            let goal = if published {
                5
            } else if explored {
                4
            } else {
                3
            };
            for (name, value) in [
                ("goal", Value::Int(goal)),
                ("victory", Value::Bool(published || explored)),
                ("holder", Value::Int(4)),
                ("count", Value::Int(1)),
                ("built", Value::Bool(true)),
                ("wx", Value::Int(if explored { 1 } else { -1 })),
            ] {
                assert!(
                    values.contains(&(OwnedKey::Str(name.as_bytes().to_vec()), value)),
                    "{name} published={published} explored={explored} values={values:?}"
                );
            }
        }
        retire(&store, player);
    }
}

#[test]
fn hidden_enemy_reports_require_the_manifest_permission_even_on_an_installed_roster() {
    use ee_sim::{
        ids::ClassId,
        units::kinds::ObjectKind,
        world::{Unit, UnitClass, UnitClassUpgrade},
    };
    for sees_all in [false, true] {
        let (store, player) = session(None);
        let (end, ai) = turn(&store, 0);
        store.update(|world| {
            let slot = PlayerId::new(5).unwrap();
            world.player_mut(PlayerId::new(1).unwrap()).unwrap().saved.enemies[5] = 1;
            let class = ClassId::new(1);
            let mut kind = UnitClass::new();
            kind.fields.unit_type = ClassId::new(1);
            kind.fields.category = EEUnitCategory::kUnitCategoryLand;
            kind.fields.attack = 4;
            kind.fields.influence = 11;
            world.unit_classes_mut().insert(class, kind);
            let mut stats = UnitClassUpgrade::new(Some(class));
            stats.fields.attack = 7.;
            let mut unit = Box::new(Unit::new(true));
            unit.unit.stats = Some(world.register_upgrade(stats));
            unit.rts.object_kind = ObjectKind::ComplexUnit;
            unit.rts.player = Some(slot);
            unit.rts.unit_id = 0x0500_0001;
            unit.rts.is_valid = true;
            unit.rts.tile_xy = Some([3, 4]);
            unit.unit.hit_points = 42;
            unit.unit.unit_class = Some(class);
            let (key, handle) = world.units_mut().insert(unit, false);
            world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
            let mut enemy = Box::new(Player::new());
            enemy.rts.player_id = PlayerId::new(5).unwrap();
            enemy.lists = Some(Box::default());
            enemy.objects.first_unit = Some(handle);
            enemy.objects.last_unit = enemy.objects.first_unit;
            world.set_player(slot, enemy);
            world.initialize_player_groups(slot);
        });
        let catalog = [Entry { id: b"probe".to_vec(), script: b"probe".to_vec(), sees_all, ..Default::default() }];
        ai.replay(&store, &catalog, &Default::default(), &mut ReplyReplay::default()).unwrap();
        store.update(|sim_world| end.finish(0, sim_world));
        let saved = script_save(&store, player);
        let state = next_save::decode(&saved.strategy, 0).unwrap();
        let mut at = 13;
        let Value::Map(values) = lua_value::decode(&state.memory, &mut at).unwrap() else { panic!("missing memory") };
        assert!(values.contains(&(OwnedKey::Str(b"gap".to_vec()), Value::Bool(true))));
        for (name, value) in [("force", 1), ("hp", 42), ("attack", 7), ("strength", 11)] {
            let expected = Value::Int(if sees_all { value } else { -1 });
            assert!(
                values.contains(&(OwnedKey::Str(name.as_bytes().to_vec()), expected)),
                "{name} sees_all={sees_all} values={values:?}"
            );
        }
        retire(&store, player);
    }
}

#[test]
fn loaded_selection_and_roster_repair_match_with_and_without_a_hud_notice() {
    use ee_sim::units::player_body::game::{LoadedPlayerRepair, RepairProgress};

    for points in [0, 1] {
        let mut world = World::new();
        let mut player = Box::new(Player::new());
        player.rts.player_id = PlayerId::new(1).unwrap();
        player.civilization.available_points = points;
        player.civilization.no_points_added = false;
        player.saved.population_count = 8;
        player.fields.num_heroes = 3;
        player.lists = Some(Box::default());
        use ee_sim::world::group::HotKeyLink;
        let lists = player.lists.as_deref_mut().unwrap();
        lists.loaded_ids.push(9);
        lists.site_ids.push(10);
        let handle = world.name_player(&mut player);
        let slot = PlayerId::new(1).unwrap();
        world.set_player(slot, player);
        world.initialize_player_groups(slot);
        let player = world.player(slot).unwrap();
        let active = player.objects.active_group;
        let saved = player.objects.groups[2];
        world.groups_mut().get_mut(active).unwrap().saved_group = HotKeyLink::Slot(2);
        let store = WorldStore::new(world);
        let mut roster = store.inspect(|w| {
            ee_sim::units::player_body::RosterRepair::new(w, ee_sim::save_versions::SaveVersion::minor(260), &[handle])
        });
        let mut load = LoadedPlayerRepair::new(&store, handle, &mut roster);
        let mut blinks = 0;
        loop {
            let step = store.update(|world| load.advance(world));
            match store.update(|sim_world| step.resume(sim_world)) {
                RepairProgress::Blink => {
                    blinks += 1;
                    store.inspect(|world| {
                        let p = world.player_by_handle(handle).unwrap();
                        let lists = p.lists.as_deref().unwrap();
                        assert!(lists.loaded_ids.is_empty());
                        assert_eq!(lists.site_ids, [10]);
                        assert_eq!(p.saved.population_count, 8);
                        assert_eq!(world.groups().get(active).unwrap().saved_group, HotKeyLink::Slot(2));
                    });
                }
                RepairProgress::Diagnostic(text) => panic!("{text}"),
                RepairProgress::Continue => {}
                RepairProgress::Done => break,
            }
        }
        store.update(|sim_world| roster.finish(&store, sim_world));
        assert_eq!(blinks, points);
        store.inspect(|world| {
            let p = world.player_by_handle(handle).unwrap();
            assert!(p.lists.as_deref().unwrap().site_ids.is_empty());
            assert_eq!(p.saved.population_count, 0);
            assert_eq!(p.fields.num_heroes, 0);
            assert_eq!(world.groups().get(active).unwrap().saved_group, HotKeyLink::Group(saved.unwrap()));
        });
    }
}

fn install_walk_script(world: &mut World) {
    use ee_sim::units::{pm, script};
    // Start with no orders or waypoints. Only the order can enter
    // PrepareToMove, and only a delivered path can enable Advance.
    let mut script = Box::new(script::Script::default());
    let mut action = |name: &[u8], trigger: &[u8], yes: &[u8], no: &[u8]| {
        let command = script::action_id(name);
        let mut action = script::Action::new(command);
        action.push_trigger(script::Trigger {
            conditions: vec![script::trigger_id(trigger)],
            any_of: true,
            true_id: script::action_id(yes),
            false_id: script::action_id(no),
            ..Default::default()
        });
        script.actions.insert(command, Box::new(action));
    };
    action(b"PrepareToMove", b"MovePreparationComplete", b"Advance", b"");
    action(b"Advance", b"ArrivedAtMoveWaypoint", b"GetNextMoveWaypoint", b"");
    action(b"GetNextMoveWaypoint", b"NextWaypointRetrieved", b"Advance", b"Idle");
    script::link(&mut script);
    let movement = script.install(world, b"worker");
    let row = world.unit_classes_mut().get_mut(ee_sim::ids::ClassId::new(17)).unwrap();
    row.fields.inner_collision_sphere = 0.25;
    row.links.ai_script = Some(movement);
    row.links.physics_model = Some(pm::Kind::Land);
}
fn place_walker(world: &mut World, worker: UnitHandle, at: ee_sim::ids::TilePos) {
    let unit = world.units_mut().get_by_handle_mut(worker).unwrap();
    unit.complex.current_physics_action = 3;
    unit.waypoints = Some(Box::default());
    unit.rts.tile_xy = Some([i32::from(at.x), i32::from(at.y)]);
    unit.rts.tile = Some(at);
    unit.physical_model.location.m[0][3] = f32::from(at.x) + 0.5;
    unit.physical_model.location.m[1][3] = f32::from(at.y) + 0.5;
    let key = unit.unit.complex_unit.unwrap();
    unit.rts.tile_node = Some(key);
    unit.tile_node = Some(Default::default());
    world.units_mut().add_holder(key);
    world.map_mut().unwrap().tile_at_pos_mut(at).unwrap().add_unit_raw(worker);
}

fn prepare_walker(world: &mut World, worker: UnitHandle) {
    install_walk_script(world);
    place_walker(world, worker, ee_sim::ids::TilePos::new(5, 1));
}

#[test]
fn human_long_line_reaches_assigned_slots_without_pushing_earlier_arrivals() {
    use ee_sim::{
        formations::FormationKind,
        ids::TilePos,
        netmsg::bodies::Order,
        units::{
            ffi::unit_order,
            group_host::GameGroups,
            group_obj,
            player::{refs_of, with_ref},
            player_kind::EeUnitsPlayerKindTag,
        },
        world::{map::GridHeader, GoalKind},
    };

    let (store, player, first) = citizen_with_micro(32, false, Some(""));
    let mut army = vec![first];
    store.update(|world| {
        let map = world.map_mut().unwrap();
        map.configure_dimensions(GridHeader { width: 16, height: 16, players: map.rts.u19561c });
        install_order_routes(world);
        // Group speed is capped by the slowest member times this world setting.
        let mut data = ee_data::tables::SimulationData::default();
        data.world_entries.resize(50, Default::default());
        data.world_entries[49].float_value = 2.;
        world.install_data(data.into());
        world.set_standalone_rate(20, 1.);
        install_walk_script(world);
        // Use the spearman's speeds and collision spacing for all 23 walkers.
        let stats = world.units().get_by_handle(first).unwrap().unit.stats;
        let fields = &mut world.upgrade_mut(stats).unwrap().fields;
        fields.max_velocity = 0.6;
        fields.max_angular_velocity = 13.962634;
        fields.angular_acceleration = 12.217305;
        fields.inverse_angular_acceleration = 1. / fields.angular_acceleration;
        let class = &mut world.unit_classes_mut().get_mut(ClassId::new(17)).unwrap().fields;
        class.category = EEUnitCategory::kUnitCategoryLand;
        class.inner_collision_sphere = 0.5;
        class.outer_collision_sphere = 0.625;
        class.max_velocity = 0.6;
        army.extend((2..=23).map(|n| spawn_walker(world, n)));
        for (i, &unit) in army.iter().enumerate() {
            let cx = &mut world.units_mut().get_by_handle_mut(unit).unwrap().complex;
            cx.is_collidable = 1;
            cx.collision_radius = 0.5;
            let i = i as u16;
            place_walker(world, unit, TilePos::new(14 + i % 5, 14 + i / 5));
        }
    });
    with_ref(&refs_of(store.as_ref(), Some(player)).unwrap(), |p| {
        store.update(|w| {
            for &unit in &army[1..] {
                p.add_unit(store.as_ref(), unit, true, w);
            }
        })
    });
    let slots = store.update(|world| {
        let owner = world.player_by_handle_mut(player).unwrap();
        owner.kind.kind = EeUnitsPlayerKindTag::Human;
        let group = owner.objects.active_group.unwrap();
        let mut host = GameGroups::for_owner(store.as_ref());
        for &unit in &army {
            group_obj::add(&mut host, group, unit, world);
        }
        let formation = group_obj::FormationOrder::Network { kind: FormationKind::LongLine, b5c: true };
        group_obj::set_player_formation_in(player, formation, world);
        let order = Order::PathTo {
            x: 20.5,
            y: 12.5,
            facing: 0.,
            forced: true,
            rotating: false,
            queued: false,
            group_movement: false,
        };
        unit_order(store.as_ref(), Some(player), Some(group), order, world);
        army.iter()
            .map(|&id| {
                let actor = world.units().get_by_handle(id).unwrap();
                let Some(GoalKind::Location(goal)) = world.goals().kind_state(actor.complex.goal_state) else {
                    panic!("missing formation slot")
                };
                goal.location
            })
            .collect::<Vec<_>>()
    });

    let mut replies = ReplyReplay::default();
    for tick in 1..=480 {
        play(&store, tick, &mut replies);
    }
    store.update(|w| {
        for (&id, [x, y, _]) in army.iter().zip(slots) {
            let unit = w.units().get_by_handle(id).unwrap();
            assert!(unit.complex.goal_state.is_none());
            let at = unit.physical_model.location.m;
            let (dx, dy) = (at[0][3] - x, at[1][3] - y);
            let drift = (dx * dx + dy * dy).sqrt();
            assert!(drift < 0.15, "unit {id:?} finished {drift} tiles from its slot");
        }
        w.player_by_handle_mut(player).unwrap().kind.kind = EeUnitsPlayerKindTag::Computer;
    });
    retire(&store, player);
}

#[path = "support/graph.rs"]
mod graph;

#[test]
fn scripted_move_crosses_restored_sub_sectors_with_identical_tick_history() {
    use ee_sim::{
        astar::{cm::EeAStarCmRecord, continent_grid::TilePoint},
        units::{script, tick_driver::offline::TerrainArchive},
    };
    let order = r#"
        if memory.issued == nil then
            local ids = {0x01000001}
            ai.formation(ids, 5)
            local status, why, count = ai.move(ids, 5, 9, {forced=true})
            memory.issued = status == "ok" and why == "none" and count == 1
        end
    "#;
    let (live, player, actor) = citizen_with_micro(12, false, Some(order));
    let (resumed, other, copy) = citizen_with_micro(12, false, Some(order));
    let (first, bytes) = live.update(|world| {
        let map = world.map_mut().unwrap();
        map.configure_dimensions(ee_sim::world::map::GridHeader { width: 6, height: 6, players: map.rts.u19561c });
        let graph = graph::install(world, 12);
        (graph, TerrainArchive::save(world).unwrap())
    });
    let second = resumed.update(|world| {
        world.take_map().unwrap();
        // Otherwise both worlds number their sub-sectors alike.
        world.skip_handles(99);
        TerrainArchive::decode(&bytes).unwrap().install(world).unwrap()
    });
    for id in [1, 2] {
        assert_ne!(first.sub_sector_of_id(id), second.sub_sector_of_id(id));
    }
    #[derive(Debug, PartialEq)]
    struct Walk {
        sub: u16,
        tile: TilePoint,
        location: [[f32; 4]; 4],
        speed: f32,
        requests: i32,
        action: Option<EEUnitActionID>,
        trigger: u32,
        waypoints: Vec<[f32; 3]>,
        goals: usize,
        destination: Option<[f32; 3]>,
    }
    let observe = |store: &WorldStore, handle, terrain: &EeAStarCmRecord| {
        store.inspect(|world| {
            let actor = world.units().get_by_handle(handle).unwrap();
            let point = TilePoint { x: actor.rts.tile_or_far()[0], y: actor.rts.tile_or_far()[1] };
            let occupied = world.map().unwrap().tile(i64::from(point.x), i64::from(point.y)).unwrap().unit_snapshot();
            assert_eq!(occupied, [handle]);
            let sub = if point.y < 6 { 1 } else { 2 };
            assert_eq!(terrain.find_sub_sector_in(world, point), terrain.sub_sector_of_id(sub));
            let cx = &actor.complex;
            let goals = &actor.owned_goal_queue(0).unwrap().goals;
            let destination = goals.first().map(|&key| {
                let ee_sim::world::GoalKind::Location(location) = &world.goals().get(key).unwrap().state else {
                    panic!("expected a move goal")
                };
                location.location
            });
            Walk {
                sub,
                tile: point,
                location: actor.physical_model.location.m,
                speed: cx.velocity,
                requests: cx.num_path_requests,
                action: script::registered_command(world, cx.command),
                trigger: cx.next_trigger_time,
                waypoints: actor.waypoints.as_ref().unwrap().locations(),
                goals: goals.len(),
                destination,
            }
        })
    };
    for (store, handle) in [(&live, actor), (&resumed, copy)] {
        store.update(|world| {
            prepare_walker(world, handle);
            world.set_standalone_rate(10, 1.);
        });
        store.update(|world| world.restore_gameplay_seed(37));
    }
    let (mut a, mut b) = (ReplyReplay::default(), ReplyReplay::default());
    let mut visited = Vec::new();
    let mut routed = false;
    for tick in 1..=150 {
        play(&live, tick, &mut a);
        play(&resumed, tick, &mut b);
        let sample = observe(&live, actor, &first);
        assert_eq!(sample, observe(&resumed, copy, &second), "tick {tick}");
        assert_eq!(live.inspect(|world| world.gameplay_seed()), resumed.inspect(|world| world.gameplay_seed()));
        if visited.last() != Some(&sample.sub) {
            visited.push(sample.sub);
        }
        if tick == 1 {
            assert_eq!(sample.destination, Some([5.5, 9.5, 2.]));
        }
        routed |= sample.requests > 0 && !sample.waypoints.is_empty() && sample.goals > 0;
    }
    for (store, handle) in [(&live, player), (&resumed, other)] {
        let state = next_save::decode(&script_save(store, handle).strategy, 0).unwrap();
        let mut at = 13;
        let Value::Map(values) = lua_value::decode(&state.memory, &mut at).unwrap() else { panic!("missing memory") };
        assert!(values.contains(&(OwnedKey::Str(b"issued".to_vec()), Value::Bool(true))), "{values:?}");
    }
    assert_eq!(visited, [1, 2]);
    assert!(routed);
    let Walk { tile, speed, action, waypoints, goals, .. } = observe(&resumed, copy, &second);
    assert_eq!(tile, TilePoint { x: 5, y: 9 });
    assert_eq!(speed, 0.);
    assert_eq!(action, Some(script::action_id(b"Idle")));
    assert!(waypoints.is_empty() && goals == 0);
    retire(&live, player);
    retire(&resumed, other);
}

#[test]
fn installed_citizen_walks_after_a_scripted_move() {
    use ee_sim::app::storm::{StormContinent, StormSector, StormTerrain};
    use ee_sim::astar::continent_grid::TilePoint;
    use ee_sim::units::script;
    let (store, player, worker) = citizen_session(12, false);
    store.update(|world| {
        StormTerrain {
            continents: &[StormContinent { category: ContinentCategory::Land, tiles: &[TilePoint { x: 5, y: 1 }] }],
            sectors: &[StormSector { center: [5, 2], location: [5, 2], kind: TileKind::Land, neighbors: &[] }],
            grid: &[1; 144],
        }
        .install(world)
        .unwrap();
        prepare_walker(world, worker);
        world.set_standalone_rate(10, 1.);
    });
    let mut replies = ReplyReplay::default();
    let mut changes = Vec::new();
    let mut idle = None;
    for tick in 1..=60 {
        play(&store, tick, &mut replies);
        let now = store.inspect(|world| world.saved_physics()).game_time;
        assert_eq!(now, tick as i32 * 100);
        store.inspect(|world| {
            let unit = world.units().get_by_handle(worker).unwrap();
            let command = script::registered_command(world, unit.complex.command).unwrap();
            if changes.last() != Some(&command) {
                changes.push(command);
            }
            if command == script::action_id(b"Idle") {
                idle.get_or_insert(now);
                // At this tick rate the idle script is evaluated again
                // before its deadline and schedules its next 350 ms window.
                assert_eq!(unit.complex.next_trigger_time, now as u32 + 350);
            }
        });
    }
    store.inspect(|world| {
        let unit = world.units().get_by_handle(worker).unwrap();
        let expected = ["PrepareToMove", "Advance", "GetNextMoveWaypoint", "Advance", "GetNextMoveWaypoint", "Idle"];
        assert_eq!(
            changes,
            expected.map(|name| script::action_id(name.as_bytes())),
            "position {:?}, velocity {}, path {:?}",
            unit.physical_model.location.m,
            unit.complex.velocity,
            unit.waypoints
        );
        assert!(idle.unwrap() < 5500);
        assert_eq!(unit.complex.current_physics_action, 3);
        assert_eq!(unit.complex.velocity, 0.);
        assert!(unit.waypoints.as_ref().unwrap().is_empty());
        assert!(unit.owned_goal_queue(0).unwrap().goals.is_empty());
        assert_eq!(unit.rts.tile_xy, Some([5, 3]));
        assert!((unit.physical_model.location.m[1][3] - 3.5).abs() < 0.1);
        let map = world.map().unwrap();
        let tile = unit.rts.tile.unwrap();
        assert_eq!(i32::from(tile.y), unit.rts.tile_or_far()[1]);
        assert!(map.tile(5, 1).unwrap().unit_snapshot().is_empty());
        assert_eq!(map.tile_at_pos(tile).unwrap().unit_snapshot(), vec![worker]);
    });
    retire(&store, player);
}

#[test]
fn installed_replant_requires_farm_stats_before_spawning_eight_foundations() {
    // (without the robotic farm's upgrade in the tables, a farm is planted)
    for (ready, robotic) in [(false, Some(false)), (true, Some(false)), (true, Some(true)), (true, None)] {
        check_replant(ready, robotic, false, 3, ready.then_some(8));
    }
}

#[test]
fn installed_replant_budgets_only_farms_with_complete_grid_footprints() {
    // The same seven remaining IDs are insufficient on a complete grid.
    let first = 0x100_0000 - 7;
    check_replant(true, Some(false), false, first, None);
    check_replant(true, Some(false), true, first + 1, None);
    for robotic in [Some(false), Some(true)] {
        check_replant(true, robotic, true, first, Some(7));
    }
}

/// `robotic`: whether the robotic farm's upgrade is researched (none: the tables have no such technology).
fn check_replant(ready: bool, robotic: Option<bool>, edge: bool, first: u32, expected: Option<u32>) {
    use ee_sim::{
        ids::{ClassId, SavedUnitId, UnitId},
        unit_ids::EEUnitCategory,
        world::{UnitClass, UnitClassUpgrade},
    };
    let (store, player, _) = citizen_with_micro(
        16,
        false,
        Some(
            r#"
            memory.invalid = ai.replant(0x01000001) == "refused"
            memory.order = ai.replant(0x01000002) == "ok"
        "#,
        ),
    );
    let granary = add_producer(&store, player, true);
    let seat = PlayerId::new(1).unwrap();
    let farm = ClassId::new(if robotic == Some(true) { 0x33a } else { 42 });
    store.update(|world| {
        world.units_mut().get_by_handle_mut(granary).unwrap().rts.tile_node = Some(UnitId::from_parts(1, u32::MAX));
        let mut row = UnitClass::new();
        row.fields.category = EEUnitCategory::kUnitCategoryBuilding;
        row.fields.unit_type = farm;
        row.fields.technology = Some(TechnologyId::new(1701));
        row.fields.tile_size = 2;
        row.fields.is_complex = 1;
        row.fields.is_land_building_class = true;
        row.fields.terrain_types[0] = true;
        row.fields.builds_on_elevation = true;
        world.unit_classes_mut().insert(farm, row);
        let tree = world.player(seat).unwrap().objects.technologies.unwrap();
        let epoch = world.tech().tree_fields(tree).epochs()[0];
        for id in robotic.map(|_| known::tech::ROBOTIC_FARM_UPGRADE).into_iter().chain([TechnologyId::new(1701)]) {
            let node = world.tech_mut().prepare_node(epoch);
            let data = world.tech_mut().node_data_mut(node).unwrap();
            data.fields.id = id;
            if id == TechnologyId::new(1701) {
                data.fields.kind = 1;
                data.fields.makes_unit = true;
                data.fields.unit_class = Some(farm);
                data.classes.classes.push(ClassId::new(52));
                let flags = world.tech_mut().fields_mut(node);
                flags.is_available = true;
                flags.is_allowed = true;
            } else {
                world.tech_mut().fields_mut(node).is_researched = robotic == Some(true);
            }
            world.tech_mut().index_database_node(epoch, 0, node);
        }
        world.player_mut(seat).unwrap().rts.next_unique_id = first;
        if edge {
            // The plot at (6, 10) has no west neighbour. All eight
            // anchors are still present and the mesh is unchanged.
            world.map_mut().unwrap().set_grid_slot(5, 10, None);
        }
        if ready {
            let mut stats = UnitClassUpgrade::new(Some(farm));
            stats.fields.max_hit_points = 50;
            stats.fields.scale = 1.;
            stats.fields.cost_scale = 1.;
            let upgrade = world.register_upgrade(stats);
            let upgrades = &mut world.player_mut(seat).unwrap().objects.upgrades;
            if upgrades.len() <= farm.index() {
                upgrades.resize(farm.index() + 1, None);
            }
            upgrades[farm.index()] = Some(upgrade);
        }
    });
    run_order_probe(&store, player, expected.is_some());
    store.inspect(|world| {
        let next = world.player(seat).unwrap().rts.next_unique_id;
        let end = first + expected.unwrap_or(0);
        assert_eq!(next, end & 0xff_ffff);
        for id in first..end {
            let unit = world.units().get_by_saved(SavedUnitId::from_parts(seat, id)).unwrap();
            assert_eq!(unit.unit.unit_class, Some(farm));
            assert_eq!(unit.unit.hit_points, 1);
        }
    });
    retire(&store, player);
}

#[test]
fn installed_pack_swaps_the_actor_and_scales_health_with_the_new_class() {
    use ee_sim::{
        ids::{ClassId, TilePos},
        unit_ids::EEUnitCategory,
        units::pm,
        world::UnitClassUpgrade,
    };
    let seat = PlayerId::new(1).unwrap();
    for (ready, pack) in [(false, true), (true, true), (true, false)] {
        let script = format!(
            r#"
            memory.invalid = ai.pack({{0x02000001}},true) == "refused"
            memory.order = ai.pack({{0x01000001}},{pack}) == "ok"
        "#
        );
        let (store, player, worker) = citizen_with_micro(12, false, Some(&script));
        let packed = ClassId::new(33);
        store.update(|world| {
            install_order_routes(world);
            let model = Some(pm::Kind::Land);
            let base = world.unit_classes_mut().get_mut(ClassId::new(17)).unwrap();
            base.links.packed_class = Some(packed);
            base.links.physics_model = model;
            let second = world.unit_classes_mut().get_mut(packed).unwrap();
            second.links.packed_class = Some(ClassId::new(17));
            second.links.physics_model = model;
            second.fields.category = EEUnitCategory::kUnitCategoryLand;
            second.fields.domains = Domains::LAND;
            second.fields.is_complex = 1;
            second.fields.max_velocity = 1.;
            second.fields.hit_points = 100;
            second.fields.technology = Some(known::tech::CITIZEN);
            if ready {
                let mut stats = UnitClassUpgrade::new(Some(packed));
                stats.fields.max_hit_points = 100;
                stats.fields.max_velocity = 1.;
                stats.fields.terrain_mask = 1;
                stats.fields.scale = 1.;
                let stats = world.register_upgrade(stats);
                world.player_mut(seat).unwrap().objects.upgrades[packed.index()] = Some(stats);
            }
            let key = world.units().id_of_handle(worker).unwrap();
            let unit = world.units_mut().get_mut(key).unwrap();
            unit.unit.hit_points = 25;
            unit.rts.tile = Some(TilePos::new(6, 6));
            unit.rts.tile_node = Some(key);
            unit.rts.tile_xy = Some([6, 6]);
            unit.complex.is_packed = !pack;
            world.map_mut().unwrap().tile_mut(6, 6).unwrap().add_unit_raw(worker);
        });
        run_order_probe(&store, player, ready);
        store.inspect(|world| {
            let next = world.player(seat).unwrap().rts.next_unique_id;
            assert_eq!(next, if ready { 3 } else { 2 });
            if ready {
                let replacement = world.units().get_by_saved(ee_sim::ids::SavedUnitId::from_parts(seat, 2)).unwrap();
                assert_eq!(replacement.unit.unit_class, Some(packed));
                assert_eq!(replacement.unit.hit_points, 50);
                assert_eq!(replacement.complex.is_packed, pack);
            }
        });
        retire(&store, player);
    }
}

#[test]
fn installed_test_tile_requires_spawn_opt_in_and_leaves_normal_fog_intact() {
    for enabled in [false, true] {
        let (store, player, _) = citizen_fixture(
            12,
            false,
            Some(
                r#"
            local terrain = ai.test_tile(6,6)
            memory.order = terrain ~= nil and terrain.terrain == 0 and terrain.continent ~= nil
            memory.invalid = ai.test_tile(-1,0) == nil and ai.test_tile(0,12) == nil
                and ai.test_tile("x",0) == nil and ai.tile(6,6).terrain == nil
                and (terrain == nil or memory.order)
        "#,
            ),
            enabled,
        );
        store.update(|world| world.player_by_handle_mut(player).unwrap().rts.sees_all = false);
        run_order_probe(&store, player, enabled);
        retire(&store, player);
    }
}

#[test]
fn installed_test_spawn_enforces_opt_in_roster_and_terrain() {
    for enabled in [false, true] {
        let (store, player, _) = citizen_fixture(
            12,
            false,
            Some(
                r#"
            memory.invalid = not ai.test_spawn(17,6,6,250) and not ai.test_spawn(17,1,1) and not ai.test_spawn(99,6,6)
            memory.order = ai.test_spawn(17,6,6)
        "#,
            ),
            enabled,
        );
        store.update(install_order_routes);
        run_order_probe(&store, player, enabled);
        store.inspect(|world| {
            let seat = PlayerId::new(1).unwrap();
            let next = world.player(seat).unwrap().rts.next_unique_id;
            assert_eq!(next, if enabled { 3 } else { 2 });
            if enabled {
                let created = world.units().get_by_saved(ee_sim::ids::SavedUnitId::from_parts(seat, 2)).unwrap();
                assert_eq!(created.unit.unit_class, Some(ee_sim::ids::ClassId::new(17)));
                assert_eq!(created.rts.player, Some(seat));
            }
        });
        retire(&store, player);
    }
}

fn install_worker_action(world: &mut World, condition: &[u8], action: &[u8]) {
    install_worker_action_after(world, &[condition], action);
}

/// The worker's script: once it is to move and all `conditions` hold, `action`.
fn install_worker_action_after(world: &mut World, conditions: &[&[u8]], action: &[u8]) {
    use ee_sim::{
        ids::ClassId,
        units::{pm, script},
    };
    let mut script = Box::new(script::Script::default());
    let start = script::action_id(b"PrepareToMove");
    let mut approach = script::Action::new(start);
    approach.push_trigger(script::Trigger {
        conditions: conditions.iter().map(|name| script::trigger_id(name)).collect(),
        all_of: true,
        true_id: script::action_id(action),
        ..Default::default()
    });
    script.actions.insert(start, Box::new(approach));
    script::link(&mut script);
    let board = script.install(world, action);
    let row = world.unit_classes_mut().get_mut(ClassId::new(17)).unwrap();
    row.links.ai_script = Some(board);
    row.links.physics_model = Some(pm::Kind::Land);
}

fn place_actor(world: &mut World, unit: UnitHandle, [x, y]: [i32; 2]) {
    use ee_sim::ids::TilePos;
    let u = world.units_mut().get_by_handle_mut(unit).unwrap();
    let key = u.unit.complex_unit.unwrap();
    u.complex.current_physics_action = 3;
    u.waypoints = Some(Box::default());
    u.rts.tile_xy = Some([x, y]);
    u.rts.tile = Some(TilePos::new(x as u16, y as u16));
    u.rts.tile_node = Some(key);
    u.tile_node = Some(Default::default());
    u.physical_model.location.m[0][3] = x as f32 + 0.5;
    u.physical_model.location.m[1][3] = y as f32 + 0.5;
    world.units_mut().add_holder(key);
    world.map_mut().unwrap().tile_mut(i64::from(x), i64::from(y)).unwrap().add_unit_raw(unit);
}

#[test]
fn installed_transport_round_trip_releases_and_reinstalls_the_passenger_tile() {
    use ee_sim::{ids::ClassId, units::script};
    let (store, player, worker, carrier) = boarding_fixture(
        r#"
        if not memory.load then
            memory.load = ai.load({0x01000001},0x01000002)
        elseif not memory.unload and ai.unit(0x01000002).cargo == 1 then
            memory.unload = ai.unload({0x01000002},7,8)
        end
    "#,
        false,
    );
    store.update(|world| {
        install_worker_action(world, b"ContainerInRange", b"LoadIntoContainer");
        let start = script::action_id(b"PrepareToMove");
        let mut script = Box::new(script::Script::default());
        let mut approach = script::Action::new(start);
        approach.push_trigger(script::Trigger {
            conditions: vec![script::trigger_id(b"GoalIsUnloadTransport"), script::trigger_id(b"ContainerInRange")],
            all_of: true,
            true_id: script::action_id(b"UnloadTransport"),
            ..Default::default()
        });
        script.actions.insert(start, Box::new(approach));
        script::link(&mut script);
        let drive = script.install(world, b"drive");
        world.unit_classes_mut().get_mut(ClassId::new(52)).unwrap().links.ai_script = Some(drive);
        place_actor(world, worker, [7, 8]);
        place_actor(world, carrier, [8, 8]);
        world.set_standalone_rate(10, 1.);
    });
    let mut replies = ReplyReplay::default();
    let mut loaded = None;
    let mut commands = Vec::new();
    for tick in 1..=40 {
        play(&store, tick, &mut replies);
        let finished = store.inspect(|world| {
            let ship = world.units().get_by_handle(carrier).unwrap();
            let passenger = world.units().get_by_handle(worker).unwrap();
            let current = [passenger, ship].map(|u| script::registered_command(world, u.complex.command));
            if commands.last() != Some(&current) {
                commands.push(current);
            }
            let map = world.map().unwrap();
            if !ship.complex.cargo.is_empty() {
                loaded.get_or_insert(tick);
                assert_eq!(ship.complex.cargo, [passenger.unit.complex_unit]);
                assert_eq!(ship.complex.cargo_room, 7);
                assert_eq!(passenger.complex.container, ship.unit.complex_unit);
                assert!(passenger.rts.tile.is_none());
                assert_eq!(passenger.rts.tile_or_far(), [-10000, -10000]);
                assert!(!map.tile(7, 8).unwrap().has_unit(worker));
                return false;
            }
            if loaded.is_none() {
                return false;
            }
            assert_eq!(ship.complex.cargo_room, 8);
            assert!(passenger.complex.container.is_none());
            let tile = passenger.rts.tile.unwrap();
            assert!(passenger.rts.tile_node.is_some());
            assert!(map.tile(tile.x.into(), tile.y.into()).unwrap().has_unit(worker));
            assert!(passenger.unit.hit_points > 0);
            true
        });
        if finished {
            retire(&store, player);
            return;
        }
    }
    panic!("passenger failed to complete trip, loaded at {loaded:?}, commands {commands:?}");
}

#[test]
fn installed_cast_charges_once_and_reverses_sight_at_expiry() {
    use ee_sim::units::script;
    let (store, player, worker) = citizen_with_micro(
        12,
        false,
        Some(
            r#"
        if not memory.cast then memory.cast = ai.cast({0x01000001},1700,6,7) end
    "#,
        ),
    );
    store.update(|world| {
        install_order_routes(world);
        install_sight_spell(world, player, worker, true);
        install_worker_action(world, b"CalamityTargetStillValid", b"CastCalamity");
        world.map_mut().unwrap().init_unit_regions(12, 4);
        world.map_mut().unwrap().set_player_count(2);
        world.player_by_handle_mut(player).unwrap().rts.save_vis_map = true;
        place_actor(world, worker, [5, 5]);
        world.units_mut().get_by_handle_mut(worker).unwrap().complex.sight = 1.;
    });
    store.update(|sim_world| ee_sim::units::unit_calls::game::sight_here_in(store.as_ref(), worker, true, sim_world));
    store.update(|world| world.set_standalone_rate(10, 1.));
    let mut replies = ReplyReplay::default();
    let mut active = Vec::new();
    let mut commands = Vec::new();
    let mut spent = false;
    for tick in 1..=40 {
        play(&store, tick, &mut replies);
        store.inspect(|world| {
            let actor = world.units().get_by_handle(worker).unwrap();
            let command = script::registered_command(world, actor.complex.command);
            if commands.last() != Some(&command) {
                commands.push(command);
            }
            let casting = world.active_casts.is_active(Calamity::kCalamityLineOfSight);
            if casting {
                active.push(tick);
                spent = true;
            }
            assert_eq!(actor.complex.power, if spent { 0 } else { 5 }, "tick {tick}, commands {commands:?}");
            assert_eq!(actor.complex.sight, if casting { 4. } else { 1. });
            let outer = world.map().unwrap().tile(8, 5).unwrap();
            let expected = if casting {
                2
            } else if spent {
                1
            } else {
                0
            };
            assert_eq!(outer.visibility(1), expected, "tick {tick}");
        });
    }
    assert!(spent, "commands {commands:?}");
    assert_eq!(active.len(), 9, "active ticks {active:?}");
    retire(&store, player);
}

/// A morale spell on the building beside the caster, ordered by the player's script; `ready` prepares the world after
/// the order was accepted. The script of the caster asks `CalamityTargetStillValid` once more before it casts.
/// -> whether the spell was cast, and the power left of 5.
fn cast_on_a_unit(ready: impl Fn(&mut World, PlayerHandle, UnitHandle)) -> (bool, i32) {
    use ee_sim::app::unit_sets::{DbUnitSet, ReplaceSets};
    use ee_sim::tech::calamity_class::{ClassSnapshot, EeCalamityClassFields};
    use ee_sim::units::script;
    let (store, player, worker) = citizen_with_micro(
        12,
        false,
        Some("if not memory.cast then memory.cast = ai.cast({0x01000001},1700,0x01000002) end"),
    );
    let target = add_producer(&store, player, true);
    store.update(|world| {
        install_order_routes(world);
        install_sight_spell(world, player, worker, true);
        ReplaceSets(&[DbUnitSet { id: 1, ..Default::default() }]).apply_in(world);
        let morale = EeCalamityClassFields {
            class_enum: Some(Calamity::kCalamityMorale),
            cost: 5,
            life_time: 1000.,
            positive: true,
            ..Default::default()
        };
        let class = ClassSnapshot::read(CalamityClassHandle::from_u64(1), &morale);
        world.calamity_classes.replace_classes(vec![None, Some(class)]);
        // The wait leaves room for `ready` between the order and the cast.
        let asked: [&[u8]; 2] = [b"OneAndAHalfSecondsElapsed", b"CalamityTargetStillValid"];
        install_worker_action_after(world, &asked, b"CastCalamity");
        world.player_by_handle_mut(player).unwrap().rts.sees_all = true;
        place_actor(world, worker, [5, 5]);
        place_actor(world, target, [8, 8]);
        world.set_standalone_rate(10, 1.);
    });
    let mut replies = ReplyReplay::default();
    let waits = script::action_id(b"PrepareToMove");
    let ordered = (1..=20).find(|&tick| {
        play(&store, tick, &mut replies);
        store.inspect(|world| {
            let command = world.units().get_by_handle(worker).unwrap().complex.command;
            script::registered_command(world, command) == Some(waits)
        })
    });
    let ordered = ordered.expect("the order was refused");
    store.update(|world| ready(world, player, worker));
    let cast = (ordered + 1..=ordered + 40).any(|tick| {
        play(&store, tick, &mut replies);
        store.inspect(|world| world.active_casts.is_active(Calamity::kCalamityMorale))
    });
    let power = store.inspect(|world| world.units().get_by_handle(worker).unwrap().complex.power);
    retire(&store, player);
    (cast, power)
}

#[test]
fn installed_cast_on_a_unit_spends_the_power_and_reaches_its_target() {
    assert_eq!(cast_on_a_unit(|_, _, _| ()), (true, 0));
}

/// What the last question still refuses: a tile out of sight, too little power.
#[test]
fn installed_cast_on_a_unit_is_refused_out_of_sight_or_without_power() {
    let blind = cast_on_a_unit(|world, player, _| {
        world.player_by_handle_mut(player).unwrap().rts.sees_all = false;
    });
    assert_eq!(blind, (false, 5));
    let tired = cast_on_a_unit(|world, _, worker| {
        world.units_mut().get_by_handle_mut(worker).unwrap().complex.power = 4;
    });
    assert_eq!(tired, (false, 4));
}

#[test]
fn installed_gather_spot_needs_routes_and_uses_the_neighbor_tile_height() {
    use ee_sim::{ids::ClassId, units::gather_spot};
    let (store, player, worker) = citizen_session(12, false);
    let resource = store.update(|world| {
        let resource = resource_on_map(world);
        world.unit_classes_mut().get_mut(ClassId::new(3)).unwrap().fields.tile_size = 1;
        world.unit_classes_mut().get_mut(ClassId::new(17)).unwrap().fields.inner_collision_sphere = 0.5;
        let tile = world.map_mut().unwrap().tile_mut(6, 6).unwrap();
        tile.add_unit_raw(resource);
        tile.set_height(8.);
        place_actor(world, worker, [5, 6]);
        Some(resource)
    });
    assert_eq!(
        store.inspect(|sim_world| gather_spot::game_find_spot(store.as_ref(), worker, resource, sim_world)),
        None
    );
    assert!(!store.inspect(|sim_world| gather_spot::game_accessible(store.as_ref(), worker, resource, sim_world)));
    store.update(install_order_routes);
    let [x, y, height] = store.inspect(|sim_world| {
        gather_spot::game_find_spot(store.as_ref(), worker, resource, sim_world).expect("free gathering spot")
    });
    assert_eq!(height, 2.);
    // Resource spots surround a footprint padded by one tile on every side.
    let [dx, dy] = [x, y].map(|v| (v.floor() as i32 - 6).abs());
    assert_eq!(dx.max(dy), 2, "gather location {x},{y}");
    assert!(store.inspect(|sim_world| gather_spot::game_accessible(store.as_ref(), worker, resource, sim_world)));
    retire(&store, player);
}

#[test]
fn installed_garrison_finds_an_approach_before_admitting_the_worker() {
    use ee_sim::units::{
        goal_calls, goal_obj,
        rust_goal::{EeUnitsGoalIo, GoalAction},
    };
    let (store, player, worker, building) = boarding_fixture(
        r#"
        if not memory.order then
            memory.order=ai.garrison({0x01000001},0x01000002)
        end
    "#,
        true,
    );
    store.update(|world| {
        install_worker_action(world, b"ContainerInRange", b"LoadIntoContainer");
        // A solid capitol requires a perimeter approach. Noncollidable
        // decorations also offer their origin as the first candidate.
        let row = &mut world.unit_classes_mut().get_mut(ee_sim::ids::ClassId::new(52)).unwrap().fields;
        row.is_collidable = true;
        row.inner_collision_sphere = 1.;
        row.blocks_tile = true;
        place_actor(world, worker, [7, 8]);
        place_actor(world, building, [8, 8]);
        world.set_standalone_rate(10, 1.);
    });
    let mut replies = ReplyReplay::default();
    play(&store, 1, &mut replies);
    let goal = store.inspect(|world| {
        let actor = world.units().get_by_handle(worker).unwrap();
        actor.owned_goal_queue(0).unwrap().goals[0]
    });
    let mut io = EeUnitsGoalIo::default();
    store.update(|sim_world| {
        goal_obj::invoke_io_in(
            store.as_ref(),
            goal,
            GoalAction::Destination,
            ee_sim::units::rust_goal::GoalArgs::Unit(Some(worker)),
            &mut io,
            sim_world,
        )
    });
    store.inspect(|world| {
        assert_eq!(io.f[..3], goal_calls::visual_location_in(world, goal));
        let [x, y] = [io.f[0].floor() as i32, io.f[1].floor() as i32];
        assert!((7..=10).contains(&x) && (7..=10).contains(&y), "{x},{y}");
        assert!(!(8..=9).contains(&x) || !(8..=9).contains(&y), "{x},{y}");
        assert_eq!(world.units().get_by_handle(building).unwrap().complex.garrison_count, 0);
    });
    for tick in 2..=5 {
        play(&store, tick, &mut replies);
    }
    store.inspect(|world| {
        let garrison = world.units().get_by_handle(building).unwrap();
        assert_eq!(garrison.complex.garrison_count, 1);
        assert!(garrison.complex.cargo.is_empty());
        assert!(!world.map().unwrap().tile(7, 8).unwrap().has_unit(worker));
    });
    retire(&store, player);
}

#[test]
fn match_centers_restore_each_resource_and_main_hold_after_units() {
    use ee_sim::{
        app::active::update_active_units,
        cp::lists::{CpCenter, EE_CP_LISTS_NONE},
        ids::{ClassId, SavedUnitId},
        units::{
            kinds::ObjectKind,
            player::{refs_of, with_ref},
            tick_driver::offline::{
                AiCheckpoint, ComputerSeat, MatchArchive, MatchSections, MatchUnits, Roster, Seat, Server, UnitArchive,
            },
        },
        world::{Unit, UnitClass},
    };
    let owner = PlayerId::new(1).unwrap();
    let computer = PlayerId::new(2).unwrap();
    let saved = SavedUnitId::from_parts(owner, 9);
    let class = ClassId::new(4);
    // Two worlds number their units alike: the second one leaves out the first serials.
    let prepare = |serial, roster: &Roster| {
        let mut world = World::new();
        world.skip_handles(serial);
        roster.install(&mut world).unwrap();
        world.set_standalone_rate(1, 1.);
        world.start_offline_projectiles();
        let mut definition = UnitClass::new();
        definition.fields.is_complex = 1;
        definition.fields.unit_type = ClassId::new(91);
        definition.fields.is_inactive = false;
        world.unit_classes_mut().insert(class, definition);
        world
    };
    let roster = Roster {
        seats: vec![
            Seat::human(owner),
            Seat::computer(computer, ComputerSeat { active: true, started: true, ..Default::default() }),
        ],
        teams: vec![],
    };
    let mut world = prepare(0, &roster);
    let tree = world.tech_mut().new_tree();
    world.player_mut(owner).unwrap().objects.technologies = Some(tree);
    let epoch = world.tech_mut().prepare_epoch(tree, 0);
    let citizen = world.tech_mut().prepare_node(epoch);
    world.tech_mut().node_data_mut(citizen).unwrap().fields.id = known::tech::CITIZEN;
    world.tech_mut().index_database_node(epoch, 0, citizen);
    let player = world.player_key(owner);
    let mut site = Box::new(Unit::new(true));
    site.rts.player = Some(owner);
    site.rts.object_kind = ObjectKind::ComplexUnit;
    site.rts.unit_id = saved.raw();
    site.rts.is_valid = true;
    site.rts.tile_xy = Some([1, 1]);
    site.unit.unit_class = Some(class);
    site.unit.hit_points = 100;
    let (key, handle) = world.units_mut().insert(site, false);
    world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
    let source = Rc::new(WorldStore::new(world));
    // The first admitted script turn fixes the reply catalog. Leave
    // the site off the active list until the turn is complete.
    let mut merchant = opponent::Opponent::install(&source, None).unwrap();
    source.update(|w| w.install_legacy_physics(EeUnitsPhysicsSaved { ticks_to_process: 1, ..w.saved_physics() }));
    use ee_sim::units::tick_driver::offline::{advance, Inputs as TickInputs};
    let input = TickInputs { scripts: Some(merchant.scripts()), ..Default::default() };
    assert!(advance(&source, input).unwrap().is_some());
    drop(source.update(World::take_outputs));
    with_ref(&refs_of(source.as_ref(), player).unwrap(), |p| {
        source.update(|sim_world| p.add_unit(source.as_ref(), handle, true, sim_world))
    });
    source.update(|w| w.units_mut().release_holder(key).unwrap());
    source.update(|sim_world| update_active_units(source.as_ref(), sim_world));
    let centers = vec![
        CpCenter { units: vec![saved.raw()], main: saved.raw(), active: true },
        CpCenter { units: vec![saved.raw()], main: EE_CP_LISTS_NONE, active: false },
    ];
    let references = source.update(|w| {
        w.computer_player_mut(computer).unwrap().fields.lists_mut().centers.extend(centers.iter().cloned());
        for _ in 0..3 {
            w.units_mut().add_holder(key).unwrap();
        }
        drop(w.take_outputs());
        assert!(UnitArchive::capture(w).is_err());
        w.units().holders(key).unwrap()
    });
    let bytes = AiCheckpoint::save(&source).unwrap();
    assert!(bytes.starts_with(b"EEAI\x04"));
    let sections = MatchSections { units: MatchUnits::All, ai: true, terrain: false, round: None };
    let snapshot = MatchArchive::save(&source, &Server::default(), sections).unwrap();
    let archive = MatchArchive::decode(&snapshot).unwrap();
    let mut dest = prepare(9, &archive.roster);
    archive.units.unwrap().install(&mut dest).unwrap();
    let other = dest.units().id_by_saved(saved).unwrap();
    assert_ne!(dest.units().key_of(other), Some(handle));
    assert_eq!(dest.units().holders(other), Some(references - 3));
    let restored = Rc::new(WorldStore::new(dest));
    let ai = archive.ai.unwrap();
    let _resumed = opponent::Opponent::install(&restored, Some(&ai)).unwrap();
    ai.restore(&restored, None).unwrap();
    restored.inspect(|w| {
        assert_eq!(w.computer_player(computer).unwrap().fields.lists().centers[..], centers);
        assert_eq!(w.units().holders(other), Some(references));
    });
    source.update(|w| w.computer_player_mut(computer).unwrap().fields.lists_mut().centers[1].units.push(193));
    assert!(AiCheckpoint::save(&source).is_err());
}

#[test]
fn ai_resignation_removes_only_its_seat_and_announces_once() {
    let script = "memory.resigned = ai.resign() == \"ok\"; ai.resign()";
    let catalog = [Entry { id: b"probe".to_vec(), script: b"probe".to_vec(), ..Default::default() }];
    for published in [false, true] {
        let mut header = Box::<Header>::default();
        let (store, player) = session_with_micro(published.then_some(header.as_mut()), Some(script), false);
        store.update(|world| {
            world.player_mut(PlayerId::new(1).unwrap()).unwrap().rts.slot = 7;
            ee_sim::app::teams_ffi::set_team_in(world, 0, &[seat_id(1)]);
            ee_sim::app::teams_ffi::set_team_in(world, 1, &[seat_id(2)]);
        });
        let (end, ai) = turn(&store, 1000);
        ai.replay(&store, &catalog, &Default::default(), &mut ReplyReplay::default()).unwrap();
        store.update(|world| end.finish(1001, world));
        store.inspect(|world| {
            let seat = world.player(PlayerId::new(1).unwrap()).unwrap();
            assert_eq!(seat.saved.game_result, 2, "published={published}");
            assert!(seat.rts.observer_mode);
            assert_eq!(seat.rts.slot, 7);
            assert_eq!(ee_sim::app::teams_ffi::all_in(world), &[vec![seat_id(2)]]);
        });
        let outputs = store.update(World::take_outputs).unwrap_or_default();
        assert_eq!(outputs.iter().filter(|o| matches!(o, Output::ResultAnnouncement { won: false, .. })).count(), 1);
        retire(&store, player);
    }
}
