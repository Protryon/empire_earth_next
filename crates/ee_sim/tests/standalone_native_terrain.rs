//! Set EE_SIM_TERRAIN_SAVE to one or more current EE-SIM oracle saves
//! separated by the platform path separator (as in PATH).
//! This isolates the native mesh and graph from a running match. The graph
//! request uses all saved terrain kinds. With a catalog, verify the saved
//! tile and combat-region lists against newly allocated units.
//! Set EE_SIM_DATA_ROOT to Data to compile dbobjects and dbtechtree
//! and stage all players and computer controller records from the oracle saves.
//! EE_SIM_NATIVE_REQUIRE_TAPE=1 requires a matching EEIT save marker and recorded continuation.
use ee_sim::ids::TechnologyId;
use ee_sim::rmap::kinds::MapCharacteristics;
use ee_sim::save_versions::{SaveFeature, SaveVersion};
use ee_sim::units::player_stats::Statistic;
#[path = "support/native_reference.rs"]
mod native_reference;
use ee_base::fs::{field_io::FileFieldIo, FsFile, MemoryBuffer};
use ee_sim::astar::kinds::{ContinentCategory, MachineType, TileKind};
use ee_sim::game_ids::ResourceType;
use ee_sim::game_ids::TerrainType;
use ee_sim::ids::PathRequestId;
use ee_sim::unit_ids::EEUnitActionID;
use ee_sim::{
    ai::manifest,
    app::storm::StormSchedule,
    astar::{
        cm::EeAStarCmRecord,
        pm,
        request::{take_completed, EePathAsgFlags},
    },
    units::{map_save::diamond_rows, obj_fields::ImageLink, script, tick_driver::offline::TerrainArchive, world_save},
    world::{game_hooks::WorldStore, Map},
    World,
};
use std::sync::Arc;

#[path = "support/advance_paths.rs"]
mod advance_paths;

// In current native saves TileTypes is the last variable-length world
// section. Work back from the six fixed trailer bytes so an unrelated
// unit or technology record cannot be mistaken for a run.
fn terrain_types(world: &[u8], side: u32) -> Vec<i32> {
    let cells = (side * side) as usize;
    let mut types = Vec::with_capacity(cells);
    let mut end = world.len() - 6;
    while types.len() < cells {
        let run = u32::from_le_bytes(world[end - 8..end - 4].try_into().unwrap()) as usize;
        let kind = i32::from_le_bytes(world[end - 4..end].try_into().unwrap());
        assert!((1..=cells - types.len()).contains(&run));
        types.resize(types.len() + run, kind);
        end -= 8;
    }
    assert_eq!(world[end - 4..end], side.to_le_bytes());
    types.reverse();
    types
}

struct Native {
    version: SaveVersion,
    map: MemoryBuffer,
    regions: Vec<u8>,
    types: Vec<i32>,
    header: world_save::NativeStart,
    physics: Vec<u8>,
    weather: Vec<u8>,
}

// EE-SIM starts with display weather disabled. This runtime setting is
// absent from the archive and determines whether the manager draws storms.
const DISPLAY_WEATHER: bool = false;

#[path = "../examples/support/native_catalog.rs"]
mod native_catalog;
use native_catalog::Catalog;

fn check_placement(setup: &world_save::NativeSetup, roster: &world_save::NativeRoster) {
    use world_save::Pending;
    let map = setup.map().unwrap();
    let table = map.unit_regions_ref().unwrap();
    let handle = |&id: &u32| setup.unit(ee_sim::ids::SavedUnitId::new(id)).unwrap().key().unwrap();
    let (Pending::TileOrder(tiles), Pending::RegionOrder(regions)) = (&roster.tiles, &roster.regions) else {
        panic!("unexpected native placement sections");
    };
    for (index, ids) in tiles {
        let tile = map.tile_by_grid_index(*index as usize).unwrap();
        assert!(tile.units().iter().copied().eq(ids.iter().map(handle)), "tile {index}");
    }
    for (index, ids) in regions {
        let region = table.at(*index as usize).unwrap();
        assert!(region.iter().copied().eq(ids.iter().map(|id| Some(handle(id)))), "region {index}");
    }
}

// Shared sight can send an alert to a different seat. Exclude every
// active alert tile, then check the remaining sources of live visibility.
fn sees_outside_alerts(setup: &world_save::NativeSetup) -> bool {
    let map = setup.map().unwrap();
    let alerts: std::collections::BTreeSet<_> = setup
        .pending()
        .players
        .iter()
        .flat_map(|(state, _)| &state.events)
        .filter(|event| event.active)
        .filter_map(|event| map.tile(event.x.into(), event.y.into()))
        .map(|tile| tile.key())
        .collect();
    (0..map.grid_len()).filter_map(|i| map.tile_by_grid_index(i)).any(|tile| {
        !alerts.contains(&tile.key()) && (1..setup.pending().seats.count).any(|seat| tile.visibility(seat) > 1)
    })
}

// Late starts omit researched technologies from earlier epochs unless
// obsolete. The purchased powers must reconstruct those flags and any
// replacement upgrades they grant, independently for every player.
fn check_power_research(linked: &world_save::NativeSetup, source: &World) {
    use ee_data::generated::rules_gen::K_POWER_RESEARCH_IF_RESEARCHED;
    use ee_data::known::civ_power;
    use ee_sim::tech::civ;

    let rules = &source.data().rules;
    for (state, _) in &linked.pending().players {
        let player = state.staged.player.player;
        let purchased = state.civilization.purchased_upgrades.as_slice();
        let researched = |id| linked.technology(player, TechnologyId::new(id)).unwrap().is_researched;
        for power in [civ_power::CRUSADERS, civ_power::BUNDESWEHR, civ_power::CONQUISTADORS] {
            if !civ::has_power(rules, purchased, power) {
                continue;
            }
            let tech = source.tech().civ_tables().power(power).unwrap().technology;
            assert!(researched(tech), "missing power technology {tech} for {player:?}");
            let Some(rule) = civ::find_power_rule(rules, power) else { continue };
            for effect in &rule.effects {
                if effect.action == K_POWER_RESEARCH_IF_RESEARCHED && researched(effect.if_tech) {
                    assert!(researched(effect.tech), "missing power upgrade {} for {player:?}", effect.tech);
                }
            }
        }
    }
}

fn chunks(path: &std::path::Path, save: &[u8], catalog: Option<&Catalog>, source: &World) -> Native {
    let chunks = world_save::NativeChunks::read(save).unwrap();
    assert!(world_save::NativeChunks::read(&save[..save.len() - 1]).is_err());
    let directory = &chunks.header;
    let mut players = chunks.players.as_slice();
    let seats = world_save::NativeSeats::read(&mut players).unwrap();
    assert_eq!(seats, chunks.seats);
    let header = &chunks.start;
    let roster = &chunks.roster;
    let side = u32::from_le_bytes(roster.continents[8..12].try_into().unwrap());
    let ids: std::collections::BTreeSet<u32> = roster.players.iter().flatten().map(|id| id.raw()).collect();
    let world_save::Pending::UnitOrder(chain, steps) = &header.units else { unreachable!() };
    assert!(!chain.is_empty());
    assert!(chain.iter().chain(steps.iter().flatten()).all(|id| ids.contains(id)));
    assert!(!chunks.terrain_types().unwrap().is_empty());
    if let Some(database) = catalog {
        let catalog = &database.objects;
        let load = |data: &[u8], engines: &[manifest::Entry]| {
            world_save::NativePlayers::read(
                data,
                directory,
                catalog,
                &database.tech,
                roster,
                engines,
                &mut ee_sim::World::new(),
            )
        };
        let chunk = chunks.players.as_slice();
        let all = load(chunk, &database.engines).unwrap();
        assert_eq!(all.seats, seats);
        assert_eq!(all.players.len(), seats.count);
        assert_eq!(load(chunk, &[]).err(), Some("unlisted saved AI"));
        let mut trailing = chunk.to_vec();
        trailing.push(0);
        assert_eq!(load(&trailing, &database.engines).err(), Some("trailing native player data"));
        let first_computer = seats.local.index() + 1;
        assert!(first_computer < seats.count);
        for (index, (state, computer)) in all.players.iter().enumerate() {
            let before = players;
            let owner = ee_sim::ids::PlayerId::from_index(index).unwrap();
            let decoded = world_save::NativePlayerState::read(
                &mut players,
                directory.version,
                catalog,
                &database.tech,
                owner,
                roster,
                &mut ee_sim::World::new(),
            )
            .unwrap();
            assert_eq!(state.staged.player.player, decoded.staged.player.player);
            let staged = &state.staged;
            let research = state.research.as_ref().unwrap();
            assert_eq!(research.saved.sols.len(), database.tech.epochs() as usize);
            let player = &staged.player;
            assert_eq!(player.computer, index >= first_computer);
            if index == first_computer {
                assert!(staged
                    .units
                    .iter()
                    .filter_map(|(_, unit)| unit.as_ref())
                    .flat_map(|unit| &unit.queues)
                    .flat_map(|queue| &queue.goals)
                    .any(|(_, order)| matches!(order, world_save::NativeOrder::Gather(_))));
            }
            assert_eq!(player.upgrades.len(), catalog.class_count());
            assert_eq!(staged.units.len(), player.unit_count as usize);
            let mut complex = 0;
            for (base, record) in &staged.units {
                assert!(player.upgrades.contains_key(&base.class));
                let class = source.class(base.class).unwrap();
                assert_eq!(class.fields.unit_type.index(), base.class.index());
                assert!(base.hit_fraction.is_finite());
                assert_eq!(base.complex, record.is_some());
                if let Some(record) = record {
                    assert!(record.scale.is_finite());
                    assert_eq!(record.fields.formation_slot, 1);
                    if record.action != 0 && record.action != u32::MAX {
                        let action = EEUnitActionID::from_id(record.action);
                        assert!(
                            action.is_some_and(|action| script::class_action(source, class, action).is_some()),
                            "unresolved action {} on {}",
                            record.action,
                            class.name_str()
                        );
                    }
                    complex += 1;
                }
            }
            eprintln!(
                "Player {index} staged {} upgrades, {} units ({complex} complex), {} herds",
                player.upgrades.len(),
                staged.units.len(),
                state.herds.len()
            );
            assert!(complex > 0);
            if index == 0 {
                assert!(!state.herds.is_empty());
            }
            for group in &state.groups {
                assert!(group.members.iter().all(|id| id.player() == Some(owner)));
            }
            let mut short = &before[..before.len() - players.len() - 1];
            let len = short.len();
            assert!(world_save::NativePlayerState::read(
                &mut short,
                directory.version,
                catalog,
                &database.tech,
                owner,
                roster,
                &mut ee_sim::World::new()
            )
            .is_err());
            assert_eq!(short.len(), len);
            if player.computer {
                let before = players;
                let ai = computer.as_ref().unwrap();
                let decoded =
                    world_save::NativeComputer::read(&mut players, directory.version, &mut ee_sim::World::new())
                        .unwrap();
                assert_eq!(decoded.engine, ai.engine);
                assert!(ai.resolve_engine(&database.engines).unwrap().is_some());
                assert!(ai.running.running && ai.running.favorites_ok);
                assert!(ai.engine.is_some() && ai.strategy.is_some() && ai.units.is_some());
                assert!(!ai.centers.is_empty());
                let mut short = &before[..before.len() - players.len() - 1];
                let len = short.len();
                assert!(
                    world_save::NativeComputer::read(&mut short, directory.version, &mut ee_sim::World::new()).is_err()
                );
                assert_eq!(short.len(), len);
            }
        }
        assert!(players.is_empty());
        assert_eq!(
            load(chunk, &database.engines).unwrap().stage(World::new(), directory, header, &[]).err(),
            Some("native players require a fresh class world")
        );
        let setup =
            chunks.stage(database.world(), catalog, &database.tech, &database.engines, DISPLAY_WEATHER).unwrap();
        assert!(setup.weather().is_some());
        let world_save::SavedOrder::Units { chain: installed, steps: active } = setup.unit_order() else {
            unreachable!()
        };
        assert_eq!(&installed, chain);
        assert_eq!(&active, steps);
        assert_eq!(setup.map().unwrap().size(), i64::from(side));
        let scenario = setup.scenario_round().unwrap();
        assert_eq!(scenario.victory.enabled, header.victory_enabled);
        assert_eq!(scenario.victory.scenario, directory.options.is_scenario_game);
        assert_eq!(scenario.victory.local, Some(seats.local));
        assert_eq!(scenario.victory.wonders, header.wonders_to_win);
        assert_eq!(scenario.difficulty, directory.options.difficulty as i32);
        assert_eq!((scenario.time_of_day, scenario.speed), (header.time_of_day, header.speed));
        assert!(setup.map().unwrap().unit_regions_ref().is_some());
        assert_eq!(setup.transport_counters()[7], u32::from_le_bytes(chunks.physics.last_chunk().copied().unwrap()));
        let active = setup
            .pending()
            .players
            .iter()
            .skip(1)
            .filter(|(state, _)| !state.staged.observer || state.saved.game_result != 0)
            .count() as u32;
        let rules = setup.population_rules();
        assert_eq!(rules.player_limit, header.population_limit.checked_div(active).unwrap_or_default() as i32);
        assert_eq!(rules.wonders_to_win, header.wonders_to_win);
        assert_eq!(rules.lobby_difficulty, directory.options.difficulty);
        assert_eq!(rules.deathmatch, directory.options.resources == 4 && !directory.options.is_scenario_game);
        if !header.teams.is_empty()
            && header.teams.iter().flatten().all(|&slot| (slot as usize) < setup.pending().seats.count)
        {
            let teams =
                setup.teams().iter().map(|team| team.iter().map(|seat| u32::from(seat.raw())).collect::<Vec<_>>());
            assert!(teams.eq(header.teams.iter().cloned()));
        }
        check_placement(&setup, roster);
        eprintln!("Restored {} native tile images", setup.staged_image_count());
        for (state, controller) in &setup.pending().players {
            let input = &state.staged.player;
            let id = input.player;
            let player = setup.player(id).unwrap();
            assert_eq!(player.player_id(), id);
            assert_eq!(player.rts.slot, if id == setup.pending().seats.local { 0xfe } else { 0xff });
            assert_eq!(player.is_computer(), controller.is_some());
            if let Some(ai) = controller {
                let cp = player.computer().unwrap();
                assert_eq!(cp.fields.seed, i32::from(id.raw() % 10));
                assert_eq!(cp.fields.next_attack_time, ai.fields.next_attack_time);
                assert_eq!(cp.fields.next_expansion_time, ai.fields.next_expansion_time);
                assert_eq!(cp.fields.lists().history, ai.fields.lists().history);
                assert_eq!(cp.objects.placement.as_ref().unwrap().town_or_far(), ai.town);
                let centers = &cp.fields.lists().centers;
                assert_eq!(centers.len(), ai.centers.len());
                for (live, saved) in centers.iter().zip(&ai.centers) {
                    assert_eq!((live.main, live.active), (saved.main, saved.active));
                    let mut seen = std::collections::BTreeSet::new();
                    assert!(live.units.iter().copied().eq(saved.units.iter().copied().filter(|id| seen.insert(*id))));
                }
            }
            assert_eq!(player.rts.next_unique_id, input.next_unique_id);
            assert_eq!(player.rts.unit_count, input.unit_count);
            assert!(setup.owner_order(id).iter().copied().eq(roster.players[id.index()].iter().map(|unit| unit.raw())));
            for (base, complex) in &state.staged.units {
                let unit = setup.unit(base.id).unwrap();
                assert_eq!(unit.rts.player, Some(id));
                assert_eq!(unit.unit.unit_class, Some(base.class));
                assert_eq!(unit.rts.unit_id, base.id.raw());
                assert_eq!(unit.unit.hit_points as u32, base.hit_fraction.to_bits());
                assert_eq!(unit.unit.resource_amount, base.resource_amount);
                assert_eq!(unit.is_complex_alloc(), complex.is_some());
                assert!(unit.rts.in_unit_store);
                if let Some(cx) = complex {
                    assert_eq!(unit.pending_load_refs.as_ref(), Some(&cx.refs));
                    assert_eq!(unit.physical_model.frame, cx.frame);
                    let class = source.class(base.class).unwrap();
                    let expected = match cx.action {
                        0 if script::class_action(source, class, EEUnitActionID::kActionInvalid).is_some() => {
                            Some(EEUnitActionID::kActionIdle)
                        }
                        0 | u32::MAX => None,
                        action => Some(EEUnitActionID::from_id(action).unwrap()),
                    };
                    assert_eq!(setup.action(base.id), expected);
                    assert_eq!(unit.complex.camouflage_timer, cx.fields.camouflage_timer);
                    assert_eq!(unit.complex.u32c, cx.fields.u32c);
                    assert_eq!(unit.goal_queue_count(), cx.queues.len());
                    for (index, saved) in cx.queues.iter().enumerate() {
                        let queue = unit.owned_goal_queue(index).unwrap();
                        assert_eq!(queue.timer, saved.timer);
                        assert_eq!(queue.goals.len(), saved.goals.len());
                        assert_eq!(queue.unit, unit.key());
                    }
                }
            }
            assert_eq!(player.names.name.bytes(), input.name);
            assert_eq!(player.stats_store.as_ref(), &state.statistics);
            assert_eq!(player.saved.scenario_variables, input.variables);
            assert_eq!(player.civilization, state.civilization);
            assert_eq!(player.names.civilization_file.bytes_vec(), state.civilization_file);
            assert_eq!(player.saved.civilization_chosen, state.saved.civilization_chosen);
            assert_eq!(player.saved.civilization_locked, state.saved.civilization_locked);
            assert_eq!(player.saved.civ_upgrades_purchased, state.saved.civ_upgrades_purchased);
            assert_eq!(player.fields.queued, state.queued);
            assert!(player.objects.selected_group.is_some());
            assert!(player.objects.active_group.is_some());
            let tree = setup.research(id).unwrap();
            let research = state.research.as_ref().unwrap();
            assert_eq!(tree.player_index, i32::from(id.raw()));
            assert_eq!(tree.current_epoch, research.current);
            assert_eq!(tree.saved.as_deref(), Some(&research.saved));
            for (&class, saved) in &input.upgrades {
                let upgrade = setup.upgrade(id, class).unwrap();
                assert_eq!(upgrade.class_id(), Some(class));
                assert_eq!(upgrade.name().bytes(), saved.name);
                assert_eq!(upgrade.levels(), &saved.levels);
                assert_eq!(upgrade.total_cost, saved.saved_cost);
            }
        }
        let had_unit_sight = sees_outside_alerts(&setup);
        let linked = setup.stage_links().unwrap();
        assert!(!sees_outside_alerts(&linked), "saved unit visibility carried into alert replay");
        check_power_research(&linked, source);
        let mut clock = World::new();
        clock.restore_native_clock(&chunks.physics, header.speed, directory.version).unwrap();
        let now = clock.saved_physics().game_time as u32;
        for (state, _) in &linked.pending().players {
            let id = state.staged.player.player;
            let research = state.research.as_ref().unwrap();
            assert_eq!(linked.research(id).unwrap().current_epoch, research.current);
            for &(index, saved_sol) in &research.saved.sols {
                let epoch = linked.epoch(id, index.raw()).unwrap();
                assert!(epoch.is_counting_sol);
                assert_eq!(epoch.current_sol, saved_sol);
            }
            assert_eq!(linked.player(id).unwrap().stats_store.as_ref(), &state.statistics);
        }
        for (state, controller) in &linked.pending().players {
            if let Some(ai) = controller {
                let player = linked.player(state.staged.player.player).unwrap();
                let objects = &player.computer().unwrap().objects;
                assert_eq!(objects.has_strategy(), ai.engine.is_some() || ai.strategy.is_some());
                assert_eq!(objects.units_state.is_some(), ai.units.is_some());
                let fields = &player.computer().unwrap().fields;
                assert_eq!(fields.next_attack_time, ai.fields.next_attack_time.wrapping_add(now));
                assert_eq!(fields.next_expansion_time, ai.fields.next_expansion_time.wrapping_add(now));
                assert!(fields.regroup_pending);
                assert_eq!(fields.seed, i32::from(state.staged.player.player.raw() % 10));
                assert_eq!(fields.lists().centers.len(), ai.centers.len());
                let sites = &objects.placement.as_ref().unwrap().rust;
                for tiles in [&sites.water_sites, &sites.space_sites] {
                    assert!(tiles.windows(2).all(|pair| pair[0] != pair[1]));
                    for &[x, y] in tiles {
                        assert!(linked.map().unwrap().tile(i64::from(x), i64::from(y)).is_some());
                    }
                }
            }
        }
        for (state, _) in &linked.pending().players {
            let player = linked.player(state.staged.player.player).unwrap();
            let patrols = &player.lists.as_deref().unwrap().patrols;
            assert_eq!(patrols.len(), state.patrols.len());
            for (&group, saved) in patrols.iter().zip(&state.patrols) {
                for &point in &saved.ids {
                    let unit = linked.unit(ee_sim::ids::SavedUnitId::new(point)).unwrap();
                    assert_eq!(unit.complex.patrol_group, Some(group));
                }
            }
            let id = state.staged.player.player;
            let player = ee_sim::world::PlayerView::from_player(player);
            assert_eq!(player.herds().len(), state.herds.len());
            assert_eq!(player.towns().len(), roster.towns.players.get(&id).map_or(0, Vec::len));
            for (base, complex) in &state.staged.units {
                let Some(cx) = complex else { continue };
                let unit = linked.unit(base.id).unwrap();
                let behavior = unit.complex.behavior.unwrap();
                assert!(source.data().behavior(behavior.index()).is_some());
                let primary = unit.owned_goal_queue(0).and_then(|q| q.goal(0)?);
                assert_eq!(unit.complex.goal_state, primary);
                assert_eq!(unit.complex.last_attacker.is_some(), cx.refs.last_attacker != u32::MAX);
                let saved = |key| linked.saved_id(key).unwrap().raw();
                assert_eq!(
                    unit.complex.owner.map(saved),
                    (!matches!(cx.refs.owner, 0 | u32::MAX)).then_some(cx.refs.owner)
                );
                assert_eq!(unit.complex.mine.map(saved).unwrap_or(u32::MAX), cx.refs.mine);
                let resource = |raw| {
                    linked
                        .unit(ee_sim::ids::SavedUnitId::new(raw))
                        .filter(|r| raw != 0 || r.unit.resource_type != ResourceType::NONE)
                        .map(|r| r.rts.unit_id)
                };
                // A citizen can still be carrying a load home from an exhausted
                // source. Only the last source may point outside the live roster.
                let last = cx.refs.last_resource;
                let previous = resource(last)
                    .or_else(|| roster.ghosts.iter().find(|ghost| ghost.id == last).map(|ghost| ghost.id));
                assert_eq!(
                    unit.complex.gathered_resource.map(saved),
                    resource(cx.refs.gathered_resource),
                    "active resource for {:?}",
                    base.id
                );
                assert_eq!(unit.complex.last_resource.map(saved), previous, "last resource for {:?}", base.id);
                assert_eq!(unit.complex.container.is_some(), cx.refs.container != u32::MAX);
                assert_eq!(unit.complex.holder.is_some(), cx.refs.holder != u32::MAX);
                assert_eq!(unit.complex.cargo.len(), cx.refs.cargo.len());
                assert_eq!(unit.complex.held_units.len(), cx.refs.held_units.len());
                assert_eq!(unit.complex.citizen_build_queue.len(), cx.refs.citizen_build_queue.len());
                assert!(unit
                    .complex
                    .citizen_build_queue
                    .iter()
                    .chain(&unit.complex.held_units)
                    .chain(&unit.complex.cargo)
                    .all(Option::is_some));
            }
        }
        for (state, _) in &linked.pending().players {
            let seat = state.staged.player.player;
            let player = linked.player(seat).unwrap();
            let alerts = player.events.events.as_deref().unwrap();
            assert!(alerts.events.iter().map(|(_, event)| event).eq(&state.events));
            for alert in state.events.iter().filter(|event| event.active) {
                if let Some(tile) = linked.map().unwrap().tile(alert.x.into(), alert.y.into()) {
                    assert!(tile.visibility(seat.index()) > 1);
                }
            }
            assert_eq!(
                player.stats_store.last(Statistic::TilesExplored),
                state.statistics.last(Statistic::TilesExplored)
            );
            let off_map = &player.lists.as_deref().unwrap().off_map;
            let mut entries = off_map.iter();
            for saved in &state.off_map {
                let ImageLink::Saved(raw) = saved.unit else { continue };
                if raw != u32::MAX {
                    let unit = linked.unit(ee_sim::ids::SavedUnitId::new(raw)).unwrap();
                    let entry = entries.next().unwrap();
                    assert_eq!(entry.unit.live(), unit.key());
                    assert_eq!((entry.time, entry.reason, entry.location), (saved.time, saved.reason, saved.location));
                }
            }
            assert!(entries.next().is_none());
        }
        assert!(linked.pending_event_sight().is_empty());
        let finished = linked.finish_units().unwrap();
        if had_unit_sight {
            assert!(sees_outside_alerts(&finished), "placed units did not restart sight");
        }
        for (state, _) in &finished.pending().players {
            let owner = state.staged.player.player;
            for (base, complex) in &state.staged.units {
                let unit = finished.unit(base.id).unwrap();
                let stats = &finished.upgrade(owner, base.class).unwrap().fields;
                let maximum = stats.max_hit_points;
                let mut expected = unit.unit;
                expected.hit_points = base.hit_fraction.to_bits() as i32;
                ee_sim::units::unit_load::finish_hit_points(&mut expected, maximum);
                assert_eq!(unit.unit.hit_points, expected.hit_points, "unit {:?}", base.id);
                if let Some(cx) = complex {
                    let limits = ee_sim::units::unit_load::EeUnitsFinishLoadIn {
                        max_hit_points: maximum,
                        flight_time: stats.flight_time,
                        garrison_capacity: source.class(base.class).unwrap().fields.garrison_capacity,
                        power: stats.power,
                    };
                    let mut fields = cx.fields.clone();
                    ee_sim::units::unit_load::finish_fractions(&mut fields, &limits);
                    assert_eq!(unit.complex.last_hit_points, fields.last_hit_points);
                    assert_eq!(unit.complex.flight_time, fields.flight_time);
                    assert_eq!(unit.complex.garrison_count, fields.garrison_count);
                    assert_eq!(unit.complex.power, fields.power);
                }
            }
        }
        let restored = finished.apply_unit_overrides().unwrap();
        for (state, _) in &restored.pending().players {
            for (base, complex) in &state.staged.units {
                let Some(cx) = complex else { continue };
                let unit = restored.unit(base.id).unwrap();
                assert_eq!(Some(unit.physical_model.frame), cx.live.running_frame());
                assert_eq!(Some(unit.complex.last_hit_points), cx.live.running_last_hit_points());
                assert_eq!(unit.complex.turret_angles, cx.fields.turret_angles);
            }
        }
        assert_eq!(restored.ai_schedule(), world_save::SavedSchedule::default());
        assert_eq!(*restored.ai_timers(), ee_sim::cp::timers::Timers::ZERO);
        let repaired = restored.apply_first_tick_repairs().unwrap();
        for (state, _) in &repaired.pending().players {
            for (base, complex) in &state.staged.units {
                if complex.is_some() {
                    assert!(repaired.unit(base.id).unwrap().pending_load_refs.is_none());
                }
            }
        }
        let actual = repaired.save_checksum(chunks.seed, chunks.checksum.verbose).unwrap();
        assert_eq!(actual, chunks.checksum, "native save checksum after first-tick repairs");
        assert_eq!(repaired.ai_schedule(), header.schedule);
        assert_eq!(*repaired.ai_timers(), roster.timers);
        for (state, ai) in &repaired.pending().players {
            let Some(ai) = ai else { continue };
            let seat = state.staged.player.player;
            let fields = &repaired.player(seat).unwrap().computer().unwrap().fields;
            assert!(fields.is_started);
            assert_eq!(fields.lists().zones, roster.zones[seat.index()]);
            assert_eq!(fields.lists().history, ai.fields.lists().history);
            assert_eq!(fields.regroup_pending, ai.running.regroup_pending);
            assert_eq!(fields.next_population_time, ai.running.next_population_time);
        }
        assert_eq!(repaired.physics_tick(), clock.saved_physics().current_tick);
        assert_eq!(repaired.gameplay_seed(), clock.gameplay_seed());
        assert_eq!(
            repaired.apply_first_tick_repairs().err(),
            Some("native repairs require terrain and unit overrides")
        );

        // Exercise the same archive independently of the per-phase
        // diagnostics above. The candidate must already be fully repaired.
        let mut candidate = database.world();
        database.ai.install(&mut candidate, chunks.seed);
        let prepared = chunks.prepare(candidate, catalog, &database.tech, &database.engines, DISPLAY_WEATHER).unwrap();
        assert_eq!(prepared.save_checksum(chunks.seed, chunks.checksum.verbose).unwrap(), actual);
        assert_eq!(prepared.physics_tick(), clock.saved_physics().current_tick);
        assert_eq!(prepared.gameplay_seed(), clock.gameplay_seed());
        assert_eq!(prepared.ai_schedule(), header.schedule);
        assert!(prepared.weather().is_some());
        let world_save::SavedOrder::Units { chain: ready, steps: lists } = prepared.unit_order() else {
            unreachable!()
        };
        assert_eq!(&ready, chain);
        assert_eq!(&lists, steps);
        let mut session = prepared.into_session(Default::default()).unwrap();
        let required = std::env::var("EE_SIM_NATIVE_BATCHES").ok();
        let count = match required.as_deref() {
            Some("end") => None,
            Some(n) => Some(n.parse::<usize>().expect("native batch count")),
            None => Some(1),
        };
        let bytes = native_reference::tape(path);
        let require_tape = count.is_none() || std::env::var_os("EE_SIM_NATIVE_REQUIRE_TAPE").is_some();
        let pt = clock.saved_physics().num_ticks_done;
        let mut tape = native_reference::open_tape(bytes.as_deref(), pt, require_tape)
            .unwrap_or_else(|error| panic!("{} at PT {pt}: {error}", path.display()));
        let trace =
            native_reference::continued(path, &clock.saved_physics(), header.speed, count, tape.is_some()).unwrap();
        assert!(
            trace.is_some() || (required.is_none() && !require_tape),
            "missing continuation for {}",
            path.display()
        );
        let mut replies = ee_sim::ai::llm::ReplyReplay::default();
        let trace = trace.unwrap_or_default();
        let batches = trace.len();
        // EE-SIM aligns a loaded game on its first after_tick callback.
        // It emits the checksum, then injects the orders, once per batch.
        let calamities = std::env::var_os("EE_SIM_NATIVE_CALAMITIES").is_some();
        let mut casts = trace.first().map_or(0, |first| first.resumed.ms / 300_000);
        let mut end = pt;
        let portable = std::env::var_os("EE_SIM_NATIVE_CHECK_PORTABLE").is_some();
        let resume = std::env::var_os("EE_SIM_NATIVE_RESUME_PORTABLE").is_some();
        let checkpoint = if portable || resume {
            let at = std::env::var("EE_SIM_NATIVE_CHECKPOINT_AT")
                .map_or(1, |value| value.parse::<usize>().expect("native checkpoint position"));
            assert!(at > 0 && at <= batches, "checkpoint outside trace for {}", path.display());
            assert!(!resume || at < batches, "no batch after portable resume for {}", path.display());
            at
        } else {
            0
        };
        for (index, expected) in trace.into_iter().enumerate() {
            assert_eq!(
                session.sample(),
                expected.loaded,
                "loaded state before communications tick {} in {}",
                expected.ct,
                path.display()
            );
            if calamities && expected.loaded.ms / 300_000 > casts {
                session.cast_calamities(ee_sim::tech::calamity_cast_world::CastSweep::new(casts));
                casts += 1;
            }
            let remaining = expected.header.ticks;
            if let Some(tape) = &mut tape {
                loop {
                    let mut recording = tape.next_batch(expected.loaded.completed).unwrap();
                    let (ticks, steps) = session
                        .replay_batch(
                            &mut recording,
                            database.ai.scripts(&database.engines, &mut replies),
                            Default::default(),
                        )
                        .unwrap();
                    for result in &steps {
                        assert!(result.skipped_dumps.is_empty());
                        assert_eq!(result.tick.as_ref().unwrap().is_some(), ticks != 0);
                    }
                    assert_eq!(steps.len(), usize::from(ticks.max(1)), "partial batch at CT {}", expected.ct);
                    if ticks != 0 {
                        assert_eq!(ticks, remaining, "recorded physics batch length at CT {}", expected.ct);
                        break;
                    }
                }
            } else {
                for index in 0..remaining {
                    let mut messages = [];
                    let batch = (index == 0).then_some(ee_sim::units::tick_driver::offline::Batch {
                        header: expected.header,
                        messages: &mut messages,
                        ticks_per_second: expected.ticks_per_second,
                        cheats_enabled: false,
                    });
                    let result = session.step(
                        batch,
                        database.ai.scripts(&database.engines, &mut replies),
                        Default::default(),
                        &[],
                        None,
                    );
                    assert!(result.skipped_dumps.is_empty());
                    assert!(result.tick.unwrap().is_some());
                }
            }
            if resume && index + 1 == checkpoint {
                let bytes = session.portable_checkpoint().unwrap_or_else(|error| {
                    panic!("portable capture failed for {} at CT {}: {error}", path.display(), expected.ct)
                });
                let mut fresh = database.world();
                database.ai.install(&mut fresh, chunks.seed);
                let counters = session.transport_counters();
                drop(session);
                session = world_save::NativeSession::from_portable(fresh, &bytes, counters).unwrap_or_else(|error| {
                    panic!("portable resume failed for {} at CT {}: {error}", path.display(), expected.ct)
                });
                let encoded = session.portable_checkpoint().unwrap_or_else(|error| {
                    panic!("portable resave failed for {} at CT {}: {error}", path.display(), expected.ct)
                });
                if encoded != bytes {
                    let offset = encoded.iter().zip(&bytes).take_while(|(a, b)| a == b).count();
                    panic!("portable resave differs in {} at CT {}, byte {offset}", path.display(), expected.ct);
                }
                eprintln!("Resumed portable session for {}", path.display());
            } else if portable && index + 1 == checkpoint {
                let size = session.check_portable_checkpoint().unwrap_or_else(|error| {
                    panic!("portable capture failed for {} at CT {}: {error}", path.display(), expected.ct)
                });
                assert!(size > 0);
                eprintln!("Verified portable capture for {}", path.display());
            }
            assert_eq!(session.processed_inputs(), expected.processed, "processed commands at CT {}", expected.ct);
            assert_eq!(
                session.sample(),
                expected.resumed,
                "continued communications tick {} in {}",
                expected.ct,
                path.display()
            );
            end = expected.resumed.completed;
        }
        if count.is_none() {
            tape.expect("full trace requires a tape").finish(end).unwrap();
        }
        if require_tape {
            eprintln!("Matched {batches} communications ticks from PT {pt} to {end}");
            eprintln!("Verified native input tape for {}", path.display());
        }
    }
    let types = terrain_types(&chunks.world, side);
    Native {
        map: MemoryBuffer::over(chunks.map.into_boxed_slice(), 1024, true),
        regions: chunks.roster.continents,
        types,
        version: chunks.header.version,
        header: chunks.start,
        physics: chunks.physics,
        weather: chunks.weather,
    }
}

fn terrain(file: &mut MemoryBuffer, version: SaveVersion) -> Box<Map> {
    file.set_open(true);
    let width = file.read_i32().unwrap();
    let height = file.read_i32().unwrap();
    let players = file.read_u32().unwrap();
    let mut map = Box::new(Map::new(1.));
    map.configure_dimensions(width, height, players);
    map.rts.b195620 = true;
    let side = width + height;
    let len = (side * side) as usize;
    map.reserve_tiles(len);
    map.reset_grid(len);
    for (y, (left, right)) in diamond_rows(side, height).into_iter().enumerate() {
        for x in left..=right {
            let (index, _) = map.take_next_tile(file.read_f32().unwrap()).unwrap();
            map.set_grid_slot(x as usize, y, Some(index));
            for word in map.tile_by_array_index_mut(index as usize).unwrap().visibility_words_mut() {
                *word = file.read_u32().unwrap();
            }
            // EETile saves a list of unit/viewer pairs, with a transform,
            // seven model fields and a foundation flag for complex images.
            for _ in 0..file.read_u32().unwrap() {
                let complex = file.read_bool().unwrap();
                file.read_u32().unwrap();
                file.read_u32().unwrap();
                if complex {
                    ee_data::value_codecs::transform_load(file).unwrap();
                    file.read_value(&mut [0; 7 * 4 + 1]).unwrap();
                    if version.has(SaveFeature::RememberedParts) {
                        // Orbitals, wheels and turrets each have their own count.
                        for _ in 0..3 {
                            for _ in 0..file.read_u32().unwrap() {
                                file.read_f32().unwrap();
                            }
                        }
                    }
                }
            }
        }
    }
    map.terrain.load(&mut FileFieldIo(&mut *file), &[1; 256]).unwrap();
    map.fields.u195650 = file.read_u32().unwrap();
    map.fields.map_characteristics = MapCharacteristics::from_bits(file.read_u32().unwrap());
    map.fields.u19565c = file.read_u32().unwrap();
    assert_eq!(file.position() as usize, file.contents().len());
    map
}

/// The weather manager a test numbers so.
fn weather_key(number: usize) -> ee_sim::ids::EnvironmentHandle {
    ee_sim::ids::EnvironmentHandle::from_raw(number).expect("0 is no handle")
}

#[test]
fn native_terrain_checks_mesh_visibility_and_the_world_suffix() {
    use ee_base::fs::field_io::BufferIo;
    use world_save::NativeTerrain;
    let mut grid = BufferIo::writer();
    for value in [2u32, 2, 3] {
        grid.bytes.extend(value.to_le_bytes());
    }
    for tile in 0..12u32 {
        for value in [(tile as f32).to_bits(), tile, 100 + tile, 0] {
            grid.bytes.extend(value.to_le_bytes());
        }
    }
    let mesh_at = grid.bytes.len();
    grid.position = mesh_at;
    let mut field = Map::new(1.);
    field.terrain.create_flat_mesh(2, 2);
    field.terrain.save(&mut grid).unwrap();
    for value in [5u32, 6, 7] {
        grid.bytes.extend(value.to_le_bytes());
    }
    // Two playable cells on the first and last rows, four on each middle row.
    let mut world = vec![9, 8, 7];
    for value in [4i32, 1, -1, 2, 3, 1, -1, 8, 4, 1, -1, 2, 5, 1, -1] {
        world.extend(value.to_le_bytes());
    }
    world.extend([0; 6]);
    let mut suffix = world[3..world.len() - 6].to_vec();
    let chat_start = suffix.len();
    suffix.extend(1u32.to_le_bytes());
    suffix.extend(2u32.to_le_bytes());
    suffix.extend(1u32.to_le_bytes());
    suffix.push(0);
    suffix.extend([0; 12]);
    suffix.extend(5u32.to_le_bytes());
    suffix.extend(b"move\0");
    suffix.extend(100u32.to_le_bytes());
    suffix.extend([1, 0]);
    let campaign = NativeTerrain::from_suffix(&grid.bytes, &suffix, SaveVersion::CURRENT).unwrap();
    assert_eq!(campaign.map().tile_by_grid_index(14).unwrap().terrain_type(), TerrainType::SNOW);
    for cut in chat_start..suffix.len() {
        assert!(NativeTerrain::from_suffix(&grid.bytes, &suffix[..cut], SaveVersion::CURRENT).is_err());
    }
    suffix.push(0);
    assert_eq!(
        NativeTerrain::from_suffix(&grid.bytes, &suffix, SaveVersion::CURRENT).err(),
        Some("trailing native world bytes")
    );
    let terrain = NativeTerrain::decode(&grid.bytes, &world, SaveVersion::CURRENT).unwrap();
    let map = terrain.map();
    assert_eq!(map.fields.next_tile, 12);
    assert_eq!(map.fields.map_characteristics.bits(), 6);
    assert!(map.tile_by_grid_index(0).is_none());
    let last = map.tile_by_grid_index(14).unwrap();
    assert_eq!((last.height(), last.terrain_type()), (11., TerrainType::SNOW));
    assert_eq!(last.visibility_words(), &[11, 111]);
    for cutoff in [0, 12, mesh_at, grid.bytes.len() - 1] {
        assert!(NativeTerrain::decode(&grid.bytes[..cutoff], &world, SaveVersion::CURRENT).is_err());
    }
    let mut wrong = grid.bytes.clone();
    wrong[mesh_at] = 3;
    assert_eq!(
        NativeTerrain::decode(&wrong, &world, SaveVersion::CURRENT).err(),
        Some("native mesh dimensions disagree")
    );
    let run = world.len() - 14;
    world[run] = 0;
    assert_eq!(NativeTerrain::decode(&grid.bytes, &world, SaveVersion::CURRENT).err(), Some("invalid native tile run"));
}

#[test]
fn native_diamond_path_resumes_from_a_saved_match() {
    let Some(paths) = std::env::var_os("EE_SIM_TERRAIN_SAVE") else { return };
    let catalog = std::env::var_os("EE_SIM_DATA_ROOT").map(|root| Catalog::read(std::path::Path::new(&root)));
    for (index, path) in std::env::split_paths(&paths).enumerate() {
        eprintln!("Checking native mesh and route from {}", path.display());
        let bytes = std::fs::read(&path).unwrap();
        replay(&path, &bytes, catalog.as_ref());
        if let Some(db) = catalog.as_ref().filter(|_| index == 0) {
            // The same repaired state cannot be handed off against an
            // inconsistent checksum, even when every section decodes.
            let mut altered = world_save::NativeChunks::read(&bytes).unwrap();
            // A correct save checksum cannot detect missing search weights.
            let mut candidate = db.world();
            let mut data = db.data.clone();
            Arc::make_mut(&mut data).targeting = None;
            candidate.install_data(data);
            db.ai.install(&mut candidate, altered.seed);
            let prepared = altered.prepare(candidate, &db.objects, &db.tech, &db.engines, DISPLAY_WEATHER).unwrap();
            assert_eq!(prepared.into_session(Default::default()).err(), Some("missing native targeting weights"));
            altered.checksum.add_value(1);
            assert_eq!(
                altered.prepare(db.world(), &db.objects, &db.tech, &db.engines, DISPLAY_WEATHER).err(),
                Some("native save checksum mismatch")
            );
        }
    }
}

fn replay(path: &std::path::Path, bytes: &[u8], catalog: Option<&Catalog>) {
    let mut source = catalog.map_or_else(World::new, Catalog::world);
    let Native { version, mut map, regions, types, header, physics, weather } = chunks(path, bytes, catalog, &source);
    let speed = header.speed;
    let handle = Some(source.install_map(terrain(&mut map, version)));
    world_save::restore_terrain(&mut source, handle, &types);
    let (_, runs) = world_save::terrain_runs(&source, handle);
    assert!(runs.into_iter().flat_map(|(count, kind)| std::iter::repeat_n(kind, count as usize)).eq(types));
    let mut record = EeAStarCmRecord::new();
    let loaded = record.restore_loaded_in(&mut source, &regions).unwrap();
    record.finish_region_restore(loaded);
    let side = record.width as i32;
    let repairs = record.tables().sector_tiles.len();
    eprintln!("Native sectors awaiting repair: {repairs}");
    pm::install_standalone(&mut source, record);
    let bytes = TerrainArchive::save(&source).unwrap();
    let mut target = catalog.map_or_else(World::new, Catalog::world);
    TerrainArchive::decode(&bytes).unwrap().install(&mut target).unwrap();
    assert_eq!(TerrainArchive::save(&target).unwrap(), bytes);
    // Chunk 2 contains the initial match seed. The stream at save time
    // comes from the physics chunk, alongside the current tick and debt.
    let counters = source.restore_native_clock(&physics, speed, version).unwrap();
    assert_eq!(counters[7], source.saved_physics().current_tick);
    assert_eq!(source.gameplay_seed(), u32::from_le_bytes(physics[..4].try_into().unwrap()));
    let clock = source.checkpoint_clock().unwrap();
    target.restore_clock(&clock).unwrap();
    assert_eq!(target.checkpoint_clock().unwrap(), clock);
    // Ask for a route across the diamond. A graph search normally stops
    // after 15 expansions, before reaching this opposite coast.
    let source = WorldStore::new(source);
    let target = WorldStore::new(target);
    // These oracle saves use the normal cap, with no active weather effects.
    let mut schedule = source.update(|sim_world| {
        StormSchedule::restore_native(&source, weather_key(1), true, 3, &weather, &[], sim_world).unwrap()
    });
    assert_eq!(header.paths.updating_regions, repairs > 0);
    let deadline = header.paths.next_region_time;
    source.update(|world| header.paths.restore_native(world)).unwrap();
    let request = issue(&source, (0, side / 2), (side - 1, side / 2), true);
    assert!(source.update(|w| take_completed(w, request)).is_none(), "expected a pending coast-to-coast search");
    let pending = schedule.checkpoint_with_routes(&source, weather_key(1), &[(9, request)]).unwrap();
    let (mut restored, requests) = target.update(|sim_world| {
        StormSchedule::restore_checkpoint_with_requests(
            &target,
            weather_key(2),
            schedule.max_storms,
            &pending,
            sim_world,
        )
        .unwrap()
    });
    assert_eq!(restored.checkpoint_with_routes(&target, weather_key(2), &[(9, requests[&9])]).unwrap(), pending);
    for _ in 0..32 {
        for store in [&source, &target] {
            let mut tick = store.update(|sim_world| pm::PathUpdate::begin(store, sim_world).unwrap());
            assert!(store.update(|sim_world| tick.run(sim_world).is_none()));
        }
        let live = source.update(|w| take_completed(w, request));
        let replayed = target.update(|w| take_completed(w, requests[&9]));
        assert_eq!(live, replayed);
        if let Some(path) = live {
            assert!(path.len() > 1);
            resume_repairs(&source, &target, repairs, deadline);
            let now = source.inspect(|world| world.saved_physics()).game_time as u32;
            let before = source.inspect(|world| world.gameplay_seed());
            for (store, manager, sweep) in
                [(&source, weather_key(1), &mut schedule), (&target, weather_key(2), &mut restored)]
            {
                let shared = store.shared();
                assert!(store.update(|sim_world| ee_sim::world::environment::Storms::advance_storms(
                    store,
                    manager,
                    now,
                    &shared.recording,
                    sweep,
                    sim_world
                )
                .is_empty()));
            }
            assert_eq!(schedule, restored);
            assert_ne!(source.inspect(|world| world.gameplay_seed()), before);
            assert_eq!(source.inspect(|world| world.gameplay_seed()), target.inspect(|world| world.gameplay_seed()));
            assert_eq!(schedule.next_step, now + ee_base::math::um::lrintf(speed * schedule.interval as f32) as u32);
            return;
        }
    }
    panic!("native graph did not finish");
}

fn resume_repairs(source: &WorldStore, target: &WorldStore, repairs: usize, deadline: u32) {
    let start = deadline as i32 - 1;
    for round in 0..repairs {
        let time = start + round as i32 * 100;
        for now in [time, time + 1] {
            for store in [source, target] {
                advance_paths::at(store, now);
            }
            let remaining = repairs - round - usize::from(now > time);
            let graph = source.inspect(TerrainArchive::save).unwrap();
            assert!(graph == target.inspect(TerrainArchive::save).unwrap(), "sector graph at {now}ms");
            let land = source.inspect(pm::land::checkpoint).unwrap();
            assert_eq!(land, target.inspect(pm::land::checkpoint).unwrap());
            assert!(land.starts_with(b"LR03"));
            let running = pm::RunningState::read_native(&mut &land[12..]).unwrap();
            assert_eq!(running.updating_regions, remaining > 0);
            if remaining > 0 {
                assert_eq!(running.next_region_time, deadline + 100 * (repairs - remaining) as u32);
            }
            let mut replay = World::new();
            replay.set_standalone_rate(1, 1.);
            let record = TerrainArchive::decode(&graph).unwrap().install(&mut replay).unwrap();
            assert_eq!(record.tables().sector_tiles.len(), remaining);
            pm::land::restore(&mut replay, &land).unwrap();
        }
    }
}

fn issue(store: &WorldStore, from: (i32, i32), to: (i32, i32), permit_gates: bool) -> PathRequestId {
    let mut flags = [true; 17];
    flags[14] = permit_gates;
    store.update(|sim_world| {
        pm::call(
            store,
            pm::PathCall::RequestPath {
                from,
                to,
                player: ee_sim::ids::PlayerId::new(1).unwrap().into(),
                flags: EePathAsgFlags { player: 1, flags },
                kind: MachineType::LAND,
                revs: 2000,
                modifier: None,
                unlimited: false,
            },
            sim_world,
        )
        .request()
        .unwrap()
    })
}

#[test]
fn a_gate_requires_a_static_pass_mask_while_the_search_is_pending() {
    use ee_sim::app::storm::{StormContinent, StormSector, StormTerrain};
    use ee_sim::astar::continent_grid::TilePoint;
    // A 36-node chain outlives the first 15 expansions, so the request
    // must resume and cannot be serialized as an already finished path.
    for permit in [false, true] {
        let mut map = Box::new(Map::new(1.));
        map.rts.size = 6;
        map.reserve_tiles(36);
        map.reset_grid(36);
        for i in 0..36 {
            let (index, _) = map.take_next_tile(0.).unwrap();
            map.set_grid_slot(i % 6, i / 6, Some(index));
        }
        let mut world = World::new();
        world.install_map(map);
        let links: Vec<_> = (2u16..=37).map(|id| [id]).collect();
        let nodes: Vec<_> = links
            .iter()
            .enumerate()
            .map(|(i, next)| {
                let point = [(i / 6) as i32, (i % 6) as i32];
                StormSector {
                    center: point,
                    location: point,
                    kind: if i == 26 { TileKind::Gate } else { TileKind::Land },
                    neighbors: if i == 35 { &[] } else { next },
                }
            })
            .collect();
        StormTerrain {
            continents: &[StormContinent { category: ContinentCategory::Land, tiles: &[TilePoint { x: 5, y: 5 }] }],
            sectors: &nodes,
            grid: &(1..=36).collect::<Vec<_>>(),
        }
        .install(&mut world)
        .unwrap();
        world.set_standalone_rate(1, 1.);
        world.storms.install_manager(weather_key(1));
        let store = WorldStore::new(world);
        let request = issue(&store, (0, 0), (5, 5), permit);
        assert!(store.update(|w| take_completed(w, request)).is_none());
        assert_eq!(
            StormSchedule::default().checkpoint_with_requests(&store, weather_key(1), &[(8, request)]).is_ok(),
            permit
        );
    }
}

#[test]
fn native_world_prefix_stops_before_effects_and_retains_ordered_repairs() {
    use world_save::{NativeStart, Pending, SavedSchedule};
    let mut bytes = Vec::new();
    for word in [2u32, 2, 1, 3, 1, 2] {
        bytes.extend(word.to_le_bytes());
    }
    bytes.extend(3u32.to_le_bytes());
    bytes.extend(0.625f32.to_le_bytes());
    bytes.push(0);
    bytes.extend(1f32.to_le_bytes());
    bytes.extend(1200u32.to_le_bytes());
    bytes.extend(2.5f32.to_le_bytes());
    bytes.extend([1, 0, 1, 0]);
    bytes.extend(19u32.to_le_bytes());
    bytes.extend(8u16.to_le_bytes());
    bytes.push(0);
    let orders = bytes.len();
    for word in [
        2i32, 7, 5, 1, 5, 1, 7, 0, // chain and three step lists
        1, 300, 2, 5, 4, 8, 1, // forest renewal
        2, 500, // computer player index and time
        0, 0, 61, 86, 0, 113, 925, // path record and running values
    ] {
        bytes.extend(word.to_le_bytes());
    }
    bytes.push(1);
    let legacy = NativeStart::read(&mut bytes.as_slice(), SaveVersion::minor(289)).unwrap();
    assert!(legacy.pending_replants.is_empty());
    let queued = [2u32, 0x0300_0ab6, 0x8000_0002];
    bytes.splice(orders..orders, queued.into_iter().flat_map(u32::to_le_bytes));
    for cut in 0..bytes.len() {
        let mut input = &bytes[..cut];
        assert!(NativeStart::read(&mut input, SaveVersion::minor(290)).is_err());
        assert_eq!(input.len(), cut);
    }
    bytes.extend([0xaa, 0x11, 0x22]);
    let mut input = &bytes[..];
    let header = NativeStart::read(&mut input, SaveVersion::minor(290)).unwrap();
    assert_eq!(input, &[0xaa, 0x11, 0x22]);
    assert_eq!(header.pending_replants, &queued[1..]);
    assert!(header.victory_enabled);
    assert_eq!((header.area_ids.town, header.area_ids.herd), (19, 8));
    assert_eq!(header.teams, [vec![1, 3], vec![2]]);
    assert_eq!(header.wonders_to_win, 3);
    assert_eq!((header.time_of_day, header.population_limit, header.speed), (0.625, 1200, 2.5));
    assert_eq!(header.units, Pending::UnitOrder(vec![7, 5], [vec![5], vec![7], vec![]]));
    assert_eq!(header.forests, [(300, vec![(5, 4), (8, 1)])]);
    assert_eq!(header.schedule, SavedSchedule { next_player: 2, next_time: 500 });
    assert_eq!(header.paths.next_request_id, 113);
    assert!(header.paths.updating_regions);
    assert_eq!(header.paths.next_region_time, 925);
}
