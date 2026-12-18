//! Set EE_SIM_TERRAIN_SAVE to one or more current EE-SIM oracle saves
//! separated by the platform path separator (as in PATH).
//! This isolates the native mesh and graph from a running match. The graph
//! request uses all saved terrain kinds. With a catalog, verify the saved
//! tile and combat-region lists against newly allocated units.
//! Set EE_SIM_DATA_ROOT to Data to compile dbobjects and dbtechtree
//! and stage all players and computer controller records from the oracle saves.
//! EE_SIM_NATIVE_REQUIRE_TAPE=1 requires a matching EEIT save marker and recorded continuation.
#[path = "support/native_ai.rs"]
mod native_ai;
#[path = "support/native_geometry.rs"]
mod native_geometry;
#[path = "support/native_reference.rs"]
mod native_reference;
use ee_base::fs::{field_io::FileFieldIo, FsFile, MemoryBuffer};
use ee_data::tables::SimulationData;
use ee_sim::{
    ai::{json, manifest},
    app::storm::StormSchedule,
    astar::{
        cm::EeAStarCmRecord,
        pm,
        request::{take_completed, EePathAsgFlags},
    },
    units::{
        map_save::diamond_rows,
        script::{self, UnitScripts},
        tick_driver::offline::TerrainArchive,
        world_save,
    },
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

struct Catalog {
    ai: native_ai::ScriptsData,
    objects: world_save::NativeCatalog,
    tech: world_save::NativeTechnologies,
    events: Vec<u8>,
    effects: Vec<u8>,
    area_effects: Vec<u8>,
    calamities: Vec<u8>,
    graphics: world_save::NativeGraphics,
    graphic_effects: Vec<u8>,
    engines: Vec<manifest::Entry>,
    data: Arc<SimulationData>,
    families: Vec<u8>,
    sets: Vec<u8>,
    scripts: UnitScripts,
    powers: Vec<u8>,
    categories: Vec<u8>,
}

impl Catalog {
    fn world(&self) -> World {
        use ee_sim::tech::civ::CivDatabase;
        let mut world = World::new();
        world.install_data(self.data.clone());
        world.install_native_graphics(&self.graphics).unwrap();
        // Match the default effect detail of the reference EE-SIM session.
        world.shared.graphic_effects.set_detail(2);
        world.install_native_calamity_templates(&self.calamities, &self.graphic_effects).unwrap();
        world.install_native_area_templates(&self.area_effects).unwrap();
        ee_sim::scenario::event::EvTable::from_compiled(&self.events, &self.effects)
            .unwrap()
            .install_in(world.tech_mut());
        let mut world = self
            .objects
            .build_world_from_templates(world, &self.tech, &self.families, &self.sets, &self.scripts)
            .unwrap();
        let price = &self.data.rules.civ_builder.powers_cost;
        let cost = if price.world_row < 0 {
            price.long
        } else {
            let entry = self.data.world_entry(price.world_row as u32).unwrap();
            match price.world_value {
                0 => entry.mFloatValue as i32,
                1 => entry.mFloatValue2 as i32,
                2 => entry.mLongValue,
                _ => entry.mLongValue2 as i32,
            }
        };
        assert_eq!(CivDatabase::Powers.install(world.tech_mut(), &self.powers), 0);
        let categories = CivDatabase::categories(cost, &self.data.rules);
        assert_eq!(categories.install(world.tech_mut(), &self.categories), 0);
        assert_eq!(world.tech().epoch_count(), self.tech.epochs());
        assert_eq!(world.unit_classes().iter().count(), self.objects.class_count());
        assert_eq!(world.unit_classes().sorted_types().len(), self.objects.class_count());
        let citizen = world.class(ee_sim::ids::ClassId::new(32)).unwrap();
        assert_eq!(citizen.ai_script_name_str(), "Citizen");
        assert!(citizen.links.mBehavior.is_some());
        let model = world.shared.graphics.fields(citizen.links.mModel.raw() as u64).unwrap();
        assert!(model.mFrameCounts.iter().any(|&frames| frames > 1));
        assert!(world.class(ee_sim::ids::ClassId::new(10)).unwrap().fields.mIsHuman);
        assert_ne!(script::class_action(&world, citizen, script::action_id(b"Idle")), 0);
        assert_eq!(world.unit_classes().damage_factor(0, 3), 1.);
        world
    }
}

fn check_placement(setup: &world_save::NativeSetup, roster: &world_save::NativeRoster) {
    use world_save::Pending;
    let map = setup.map().unwrap();
    let table = map.unit_regions_ref().unwrap();
    let handle = |&id: &u32| {
        if id == u32::MAX {
            0
        } else {
            setup.unit(ee_sim::ids::SavedUnitId::new(id)).unwrap().as_handle()
        }
    };
    let (Pending::TileOrder(tiles), Pending::RegionOrder(regions)) = (&roster.tiles, &roster.regions) else {
        panic!("unexpected native placement sections");
    };
    for (index, ids) in tiles {
        let tile = map.tile_by_grid_index(*index as usize).unwrap();
        assert!(tile.units().iter().copied().eq(ids.iter().map(handle)), "tile {index}");
    }
    for (index, ids) in regions {
        let region = table.at(*index as usize).unwrap();
        assert!(region.iter().copied().eq(ids.iter().map(handle)), "region {index}");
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
        .map(|tile| tile.as_handle())
        .collect();
    (0..map.grid_len()).filter_map(|i| map.tile_by_grid_index(i)).any(|tile| {
        !alerts.contains(&tile.as_handle()) && (1..setup.pending().seats.count).any(|seat| tile.visibility(seat) > 1)
    })
}

// Late starts omit researched technologies from earlier epochs unless
// obsolete. The purchased powers must reconstruct those flags and any
// replacement upgrades they grant, independently for every player.
fn check_power_research(linked: &world_save::NativeSetup, source: &World) {
    use ee_data::generated::rules_gen::K_POWER_RESEARCH_IF_RESEARCHED;
    use ee_sim::{tech::civ, tech_consts::EECivPowerID::*};

    let rules = &source.data().rules;
    for (state, _) in &linked.pending().players {
        let player = state.staged.player.player;
        let purchased = state.civilization.mPurchasedUpgrades.as_slice();
        let researched = |id| linked.technology(player, id).unwrap().mIsResearched;
        for power in [kCivPowerCrusaders, kCivPowerBundeswehr, kCivPowerConquistadors] {
            let id = power as i32;
            if !civ::has_power(rules, purchased, id) {
                continue;
            }
            let tech = source.tech().civ_tables().power(id).unwrap().mTechnology;
            assert!(researched(tech), "missing power technology {tech} for {player:?}");
            let Some(rule) = civ::find_power_rule(rules, id - kCivPowerFlamingArrows as i32) else { continue };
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
            world_save::NativePlayers::read(data, directory, catalog, &database.tech, roster, engines)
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
                assert_eq!(class.fields.mUnitType as usize, base.class.index());
                assert!(base.hit_fraction.is_finite());
                assert_eq!(base.complex, record.is_some());
                if let Some(record) = record {
                    assert!(record.scale.is_finite());
                    assert_eq!(record.fields.mFormationSlot, 1);
                    if record.action != 0 && record.action != u32::MAX {
                        assert_ne!(
                            script::class_action(source, class, record.action as i32),
                            0,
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
                roster
            )
            .is_err());
            assert_eq!(short.len(), len);
            if player.computer {
                let before = players;
                let ai = computer.as_ref().unwrap();
                let decoded = world_save::NativeComputer::read(&mut players, directory.version).unwrap();
                assert_eq!(decoded.engine, ai.engine);
                assert!(ai.resolve_engine(&database.engines).unwrap().is_some());
                assert!(ai.running.running && ai.running.favorites_ok);
                assert!(ai.engine.is_some() && ai.strategy.is_some() && ai.units.is_some());
                assert!(!ai.centers.is_empty());
                let mut short = &before[..before.len() - players.len() - 1];
                let len = short.len();
                assert!(world_save::NativeComputer::read(&mut short, directory.version).is_err());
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
        assert_eq!(scenario.victory.scenario, directory.options.mIsScenarioGame);
        assert_eq!(scenario.victory.local, Some(seats.local));
        assert_eq!(scenario.victory.wonders, header.wonders_to_win);
        assert_eq!(scenario.difficulty, directory.options.mDifficulty as i32);
        assert_eq!((scenario.time_of_day, scenario.speed), (header.time_of_day, header.speed));
        assert!(setup.map().unwrap().unit_regions_ref().is_some());
        assert_eq!(setup.transport_counters()[7], u32::from_le_bytes(chunks.physics.last_chunk().copied().unwrap()));
        let active = setup
            .pending()
            .players
            .iter()
            .skip(1)
            .filter(|(state, _)| !state.staged.observer || state.saved.mGameResult != 0)
            .count() as u32;
        let rules = setup.population_rules();
        assert_eq!(rules.player_limit, header.population_limit.checked_div(active).unwrap_or_default() as i32);
        assert_eq!(rules.wonders_to_win, header.wonders_to_win);
        assert_eq!(rules.lobby_difficulty, directory.options.mDifficulty);
        assert_eq!(rules.deathmatch, directory.options.mResources == 4 && !directory.options.mIsScenarioGame);
        if !header.teams.is_empty()
            && header.teams.iter().flatten().all(|&slot| (slot as usize) < setup.pending().seats.count)
        {
            assert_eq!(setup.teams(), header.teams);
        }
        check_placement(&setup, roster);
        eprintln!("Restored {} native tile images", setup.staged_image_count());
        for (state, controller) in &setup.pending().players {
            let input = &state.staged.player;
            let id = input.player;
            let player = setup.player(id).unwrap();
            assert_eq!(player.player_id(), Some(id));
            assert_eq!(player.rts.mSlot, if id == setup.pending().seats.local { 0xfe } else { 0xff });
            assert!(player.lists.as_deref().unwrap()[ee_sim::units::player_lists::PlayerList::Media].is_empty());
            assert_eq!(player.is_computer(), controller.is_some());
            if let Some(ai) = controller {
                let cp = player.computer().unwrap();
                assert_eq!(cp.fields.mSeed, i32::from(id.raw() % 10));
                assert_eq!(cp.fields.mNextAttackTime, ai.fields.mNextAttackTime);
                assert_eq!(cp.fields.mNextExpansionTime, ai.fields.mNextExpansionTime);
                assert_eq!(cp.fields.lists().history, ai.fields.lists().history);
                assert_eq!(cp.objects.placement.as_ref().unwrap().town_tile(), ai.town);
                let centers = &cp.fields.lists().centers;
                assert_eq!(centers.len(), ai.centers.len());
                for (live, saved) in centers.iter().zip(&ai.centers) {
                    assert_eq!((live.main, live.active), (saved.main, saved.active));
                    let mut seen = std::collections::BTreeSet::new();
                    assert!(live.units.iter().copied().eq(saved.units.iter().copied().filter(|id| seen.insert(*id))));
                }
            }
            assert_eq!(player.rts.mNextUniqueID, input.next_unique_id);
            assert_eq!(player.rts.mUnitCount, input.unit_count);
            assert!(setup.owner_order(id).iter().copied().eq(roster.players[id.index()].iter().map(|unit| unit.raw())));
            for (base, complex) in &state.staged.units {
                let unit = setup.unit(base.id).unwrap();
                assert_eq!(unit.rts.mPlayer, Some(id));
                assert_eq!(unit.unit.mUnitClass, Some(base.class));
                assert_eq!(unit.rts.mUnitID, base.id.raw());
                assert_eq!(unit.unit.mHitPoints as u32, base.hit_fraction.to_bits());
                assert_eq!(unit.unit.mResourceAmount, base.resource_amount);
                assert_eq!(unit.is_complex_alloc(), complex.is_some());
                assert!(unit.rts.mInUnitStore);
                if let Some(cx) = complex {
                    assert_eq!(unit.pending_load_refs.as_ref(), Some(&cx.refs));
                    assert_eq!(unit.physical_model.frame, cx.frame);
                    let class = source.class(base.class).unwrap();
                    let expected = match cx.action {
                        0 if script::class_action(source, class, 0) != 0 => Some(script::action_id(b"Idle") as u32),
                        0 | u32::MAX => None,
                        action => Some(action),
                    };
                    assert_eq!(setup.action(base.id), expected);
                    assert_eq!(unit.complex.mCamouflageTimer, cx.fields.mCamouflageTimer);
                    assert_eq!(unit.complex.mU32C, cx.fields.mU32C);
                    assert_eq!(unit.goal_queues().len(), cx.queues.len());
                    for (index, saved) in cx.queues.iter().enumerate() {
                        let queue = unit.owned_goal_queue(index).unwrap();
                        assert_eq!(queue.timer, saved.timer);
                        assert_eq!(queue.goals.len(), saved.goals.len());
                        assert_eq!(queue.unit, unit.as_handle());
                    }
                }
            }
            assert_eq!(player.names.mName.bytes(), input.name);
            assert_eq!(player.stats_store.as_ref(), &state.statistics);
            assert_eq!(player.saved.mScenarioVariables, input.variables);
            assert_eq!(player.civilization, state.civilization);
            assert_eq!(player.names.mCivilizationFile.bytes_vec(), state.civilization_file);
            assert_eq!(player.saved.mCivilizationChosen, state.saved.mCivilizationChosen);
            assert_eq!(player.saved.mCivilizationLocked, state.saved.mCivilizationLocked);
            assert_eq!(player.saved.mCivUpgradesPurchased, state.saved.mCivUpgradesPurchased);
            assert_eq!(player.fields.mQueued, state.queued);
            assert_ne!(player.objects.mSelectedGroup.raw(), 0);
            assert_ne!(player.objects.mActiveGroup.raw(), 0);
            let tree = setup.research(id).unwrap();
            let research = state.research.as_ref().unwrap();
            assert_eq!(tree.mPlayerIndex, i32::from(id.raw()));
            assert_eq!(tree.mCurrentEpoch, research.current);
            assert_eq!(tree.mSaved.as_deref(), Some(&research.saved));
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
        clock.restore_native_clock(&chunks.physics, header.speed).unwrap();
        let now = clock.saved_physics().mGameTime as u32;
        for (state, _) in &linked.pending().players {
            let id = state.staged.player.player;
            let research = state.research.as_ref().unwrap();
            assert_eq!(linked.research(id).unwrap().mCurrentEpoch, research.current);
            for &(index, saved_sol) in &research.saved.sols {
                let epoch = linked.epoch(id, index).unwrap();
                assert!(epoch.mIsCountingSOL);
                assert_eq!(epoch.mCurrentSOL, saved_sol);
            }
            assert_eq!(linked.player(id).unwrap().stats_store.as_ref(), &state.statistics);
        }
        for (state, controller) in &linked.pending().players {
            if let Some(ai) = controller {
                let player = linked.player(state.staged.player.player).unwrap();
                let objects = &player.computer().unwrap().objects;
                assert_eq!(objects.mNextState.is_null(), ai.engine.is_none() && ai.strategy.is_none());
                assert_eq!(objects.mUnitsState.is_some(), ai.units.is_some());
                let fields = &player.computer().unwrap().fields;
                assert_eq!(fields.mNextAttackTime, ai.fields.mNextAttackTime.wrapping_add(now));
                assert_eq!(fields.mNextExpansionTime, ai.fields.mNextExpansionTime.wrapping_add(now));
                assert!(fields.mRegroupPending);
                assert_eq!(fields.mSeed, i32::from(state.staged.player.player.raw() % 10));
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
            let patrols = &player.lists.as_deref().unwrap()[ee_sim::units::player_lists::PlayerList::Patrols];
            assert_eq!(patrols.len(), state.patrols.len());
            for (&group, saved) in patrols.iter().zip(&state.patrols) {
                for &point in &saved.ids {
                    let unit = linked.unit(ee_sim::ids::SavedUnitId::new(point)).unwrap();
                    assert_eq!(unit.complex.mPatrolGroup.unwrap().to_raw(), group);
                }
            }
            let id = state.staged.player.player;
            let player = ee_sim::world::PlayerView::from_player(player);
            assert_eq!(player.herds_len(), state.herds.len());
            assert_eq!(player.towns_len(), roster.towns.players.get(&u32::from(id.raw())).map_or(0, Vec::len));
            for (base, complex) in &state.staged.units {
                let Some(cx) = complex else { continue };
                let unit = linked.unit(base.id).unwrap();
                let behavior = unit.complex.mBehavior.unwrap();
                assert!(source.data().behavior(behavior.index()).is_some());
                let primary = unit.owned_goal_queue(0).and_then(|q| q.goal(0));
                assert_eq!(unit.complex.mGoalState.map(|id| id.to_raw()), primary);
                assert_eq!(unit.complex.mLastAttacker.is_some(), cx.refs.last_attacker != u32::MAX);
                let saved = |key| linked.saved_id(key).unwrap().raw();
                assert_eq!(
                    unit.complex.mOwner.map(saved),
                    (!matches!(cx.refs.owner, 0 | u32::MAX)).then_some(cx.refs.owner)
                );
                assert_eq!(unit.complex.mMine.map(saved).unwrap_or(u32::MAX), cx.refs.mine);
                for (live, target) in [
                    (unit.complex.mGatheredResource, cx.refs.gathered_resource),
                    (unit.complex.mLastResource, cx.refs.last_resource),
                ] {
                    let target = ee_sim::ids::SavedUnitId::new(target);
                    let expected = linked.unit(target).filter(|r| target.raw() != 0 || r.unit.mResourceType != 0);
                    assert_eq!(live.map(saved), expected.map(|r| r.rts.mUnitID));
                }
                assert_eq!(unit.complex.mContainer.is_some(), cx.refs.container != u32::MAX);
                assert_eq!(unit.complex.mHolder.is_some(), cx.refs.holder != u32::MAX);
                assert_eq!(unit.complex.mCargo.len(), cx.refs.cargo.len());
                assert_eq!(unit.complex.mHeldUnits.len(), cx.refs.held_units.len());
                assert_eq!(unit.complex.mCitizenBuildQueue.len(), cx.refs.citizen_build_queue.len());
                assert!(unit
                    .complex
                    .mCitizenBuildQueue
                    .iter()
                    .chain(&unit.complex.mHeldUnits)
                    .chain(&unit.complex.mCargo)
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
            assert_eq!(player.stats_store.last(0x18), state.statistics.last(0x18));
            let off_map = &player.lists.as_deref().unwrap().off_map;
            let mut entries = off_map.iter();
            for saved in &state.off_map {
                let raw = u32::try_from(saved.mUnit.raw()).unwrap();
                if raw != u32::MAX {
                    let unit = linked.unit(ee_sim::ids::SavedUnitId::new(raw)).unwrap();
                    let entry = entries.next().unwrap();
                    assert_eq!(entry.mUnit.raw() as u64, unit.as_handle());
                    assert_eq!(
                        (entry.mTime, entry.mReason, entry.mLocation),
                        (saved.mTime, saved.mReason, saved.mLocation)
                    );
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
                let maximum = stats.mMaxHitPoints;
                let mut expected = unit.unit;
                expected.mHitPoints = base.hit_fraction.to_bits() as i32;
                ee_sim::units::unit_load::finish_hit_points(&mut expected, maximum);
                assert_eq!(unit.unit.mHitPoints, expected.mHitPoints, "unit {:?}", base.id);
                if let Some(cx) = complex {
                    let limits = ee_sim::units::unit_load::EeUnitsFinishLoadIn {
                        max_hit_points: maximum,
                        flight_time: stats.mFlightTime,
                        garrison_capacity: source.class(base.class).unwrap().fields.mGarrisonCapacity,
                        power: stats.mPower,
                    };
                    let mut fields = cx.fields.clone();
                    ee_sim::units::unit_load::finish_fractions(&mut fields, &limits);
                    assert_eq!(unit.complex.mLastHitPoints, fields.mLastHitPoints);
                    assert_eq!(unit.complex.mFlightTime, fields.mFlightTime);
                    assert_eq!(unit.complex.mGarrisonCount, fields.mGarrisonCount);
                    assert_eq!(unit.complex.mPower, fields.mPower);
                }
            }
        }
        let restored = finished.apply_unit_overrides().unwrap();
        for (state, _) in &restored.pending().players {
            for (base, complex) in &state.staged.units {
                let Some(cx) = complex else { continue };
                let unit = restored.unit(base.id).unwrap();
                assert_eq!(Some(unit.physical_model.frame), cx.live.running_frame());
                assert_eq!(Some(unit.complex.mLastHitPoints), cx.live.running_last_hit_points());
                assert_eq!(unit.complex.mTurretAngles, cx.fields.mTurretAngles);
            }
        }
        assert_eq!(restored.ai_schedule(), world_save::SavedSchedule::default());
        assert_eq!(*restored.ai_timers(), ee_sim::cp::timers::Timers::ZERO);
        let repaired = restored.apply_first_tick_repairs().unwrap();
        let actual = repaired.save_checksum(chunks.seed, chunks.checksum.verbose).unwrap();
        assert_eq!(actual, chunks.checksum, "native save checksum after first-tick repairs");
        assert_eq!(repaired.ai_schedule(), header.schedule);
        assert_eq!(*repaired.ai_timers(), roster.timers);
        for (state, ai) in &repaired.pending().players {
            let Some(ai) = ai else { continue };
            let seat = state.staged.player.player;
            let fields = &repaired.player(seat).unwrap().computer().unwrap().fields;
            assert!(fields.mIsStarted);
            assert_eq!(fields.lists().zones, roster.zones[seat.index()]);
            assert_eq!(fields.lists().history, ai.fields.lists().history);
            assert_eq!(fields.mRegroupPending, ai.running.regroup_pending);
            assert_eq!(fields.mNextPopulationTime, ai.running.next_population_time);
        }
        assert_eq!(repaired.physics_tick(), clock.saved_physics().mCurrentTick);
        assert_eq!(repaired.gameplay_seed(), clock.shared.random.seed());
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
        assert_eq!(prepared.physics_tick(), clock.saved_physics().mCurrentTick);
        assert_eq!(prepared.gameplay_seed(), clock.shared.random.seed());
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
        let pt = clock.saved_physics().mNumTicksDone;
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
        let mut end = pt;
        for expected in trace {
            assert_eq!(
                session.sample(),
                expected.loaded,
                "loaded state before communications tick {} in {}",
                expected.ct,
                path.display()
            );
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
        header: chunks.start,
        physics: chunks.physics,
        weather: chunks.weather,
    }
}

fn terrain(file: &mut MemoryBuffer) -> Box<Map> {
    file.set_open(true);
    let width = file.read_i32().unwrap();
    let height = file.read_i32().unwrap();
    let players = file.read_u32().unwrap();
    let mut map = Box::new(Map::new(1.));
    map.configure_dimensions(width, height, players);
    map.rts.mB195620 = true;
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
                }
            }
        }
    }
    map.terrain.load(&mut FileFieldIo(&mut *file), &[1; 256]).unwrap();
    map.fields.mU195650 = file.read_u32().unwrap();
    map.fields.mMapCharacteristics = file.read_u32().unwrap();
    map.fields.mU19565C = file.read_u32().unwrap();
    assert_eq!(file.position() as usize, file.contents().len());
    map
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
    let terrain = NativeTerrain::decode(&grid.bytes, &world).unwrap();
    let map = terrain.map();
    assert_eq!(map.fields.mNextTile, 12);
    assert_eq!(map.fields.mMapCharacteristics, 6);
    assert!(map.tile_by_grid_index(0).is_none());
    let last = map.tile_by_grid_index(14).unwrap();
    assert_eq!((last.height(), last.terrain_type()), (11., 5));
    assert_eq!(last.visibility_words(), &[11, 111]);
    for cutoff in [0, 12, mesh_at, grid.bytes.len() - 1] {
        assert!(NativeTerrain::decode(&grid.bytes[..cutoff], &world).is_err());
    }
    let mut wrong = grid.bytes.clone();
    wrong[mesh_at] = 3;
    assert_eq!(NativeTerrain::decode(&wrong, &world).err(), Some("native mesh dimensions disagree"));
    let run = world.len() - 14;
    world[run] = 0;
    assert_eq!(NativeTerrain::decode(&grid.bytes, &world).err(), Some("invalid native tile run"));
}

#[test]
fn native_diamond_path_resumes_from_a_saved_match() {
    let Some(paths) = std::env::var_os("EE_SIM_TERRAIN_SAVE") else { return };
    let catalog = std::env::var_os("EE_SIM_DATA_ROOT").map(|root| {
        use ee_data::{
            content::{text_extension, Content},
            spec::find_table,
        };
        let root = std::path::PathBuf::from(root);
        let ai = root.join("ai");
        let document = std::fs::read(ai.join("ais.json")).unwrap();
        let manifest =
            manifest::read(json::parse(&document, serde_json::from_slice), b"Data/ai/ais.json", &mut |module| {
                let module = std::str::from_utf8(module).unwrap().replace('.', "/");
                ai.join(module).with_extension("lua").is_file()
            });
        assert!(manifest.listed && !manifest.entries.is_empty());
        let db = root.join("db");
        let mut content = Content::new(Box::new(move |name| {
            let extension = text_extension(name.as_bytes())?;
            std::fs::read(db.join(format!("{name}{extension}"))).ok()
        }));
        let mut compile = |name: &[u8]| content.compile(find_table(name).unwrap()).unwrap();
        let objects = world_save::NativeCatalog::decode(&compile(b"dbobjects")).unwrap();
        let tech = world_save::NativeTechnologies::decode(&compile(b"dbtechtree")).unwrap();
        let mut data = SimulationData::default();
        data.install_world_entries(&compile(b"dbworld")).unwrap();
        data.install_targeting(&compile(b"dbaiunittargeting")).unwrap();
        data.install_hit_factors(&compile(b"dbweapontohit")).unwrap();
        data.install_class_inputs(&compile(b"dbunitbehavior"), &compile(b"dbupgrade"), &compile(b"dbanimals")).unwrap();
        data.install_computer_inputs(
            &compile(b"dbcpbehavior"),
            &std::fs::read(root.join("db/gameoptions.yaml")).unwrap(),
        )
        .unwrap();
        data.install_game_variants(&compile(b"dbgamevariant")).unwrap();
        let calamities = compile(b"dbcalamity");
        let graphics = compile(b"dbgraphics");
        let sound_rows = compile(b"dbsounds");
        let graphic_effects = compile(b"dbgfxeffects");
        let area_effects = compile(b"dbareaeffect");
        let events = compile(b"dbevents");
        let effects = compile(b"dbeffects");
        let families = compile(b"dbfamily");
        let sets = compile(b"dbunitset");
        let powers = compile(b"dbcivpowers");
        let categories = compile(b"dbcivilization");
        data.rules.load(&mut content).unwrap();
        let data = Arc::new(data);
        let mut scripts = UnitScripts::default();
        assert_eq!(
            objects.build_world(&tech, data.clone(), &families, &sets, &scripts).err(),
            Some("missing unit script")
        );
        for entry in std::fs::read_dir(root.join("Unit AI Scripts")).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("tai")) {
                scripts
                    .insert(path.file_stem().unwrap().to_str().unwrap().as_bytes(), std::fs::read(&path).unwrap())
                    .unwrap();
            }
        }
        // The first non-empty set includes itself. Reject before any
        // membership lookup can follow the recursive chain.
        let mut bad = sets.clone();
        let link = 4
            + std::mem::size_of::<ee_sim::app::unit_sets::DbUnitSet>()
            + std::mem::offset_of!(ee_sim::app::unit_sets::DbUnitSet, mIncludedSet);
        bad[link..link + 4].copy_from_slice(&1i32.to_le_bytes());
        assert_eq!(
            objects.build_world(&tech, data.clone(), &families, &bad, &scripts).err(),
            Some("cyclic native unit set")
        );
        Catalog {
            ai: native_ai::ScriptsData::read(&root, &manifest.entries).unwrap(),
            objects,
            tech,
            events,
            effects,
            area_effects,
            calamities,
            graphics: native_geometry::read(&root, &graphics, &sound_rows),
            graphic_effects,
            engines: manifest.entries,
            data,
            families,
            sets,
            scripts,
            powers,
            categories,
        }
    });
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
    let Native { mut map, regions, types, header, physics, weather } = chunks(path, bytes, catalog, &source);
    let speed = header.speed;
    let handle = source.install_map(terrain(&mut map));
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
    let counters = source.restore_native_clock(&physics, speed).unwrap();
    assert_eq!(counters[7], source.shared.clock.saved().mCurrentTick);
    assert_eq!(source.shared.random.seed(), u32::from_le_bytes(physics[..4].try_into().unwrap()));
    let clock = source.checkpoint_clock().unwrap();
    target.restore_clock(&clock).unwrap();
    assert_eq!(target.checkpoint_clock().unwrap(), clock);
    // Ask for a route across the diamond. A graph search normally stops
    // after 15 expansions, before reaching this opposite coast.
    let source = WorldStore::new(source);
    let target = WorldStore::new(target);
    // These oracle saves use the normal cap, with no active weather effects.
    let mut schedule = StormSchedule::restore_native(&source, 1, true, 3, &weather, &[]).unwrap();
    assert_eq!(header.paths.updating_regions, repairs > 0);
    let deadline = header.paths.next_region_time;
    source.update(|world| header.paths.restore_native(world)).unwrap();
    let request = issue(&source, (0, side / 2), (side - 1, side / 2), true);
    assert!(source.update(|w| take_completed(w, request)).is_none(), "expected a pending coast-to-coast search");
    let pending = schedule.checkpoint_with_routes(&source, 1, &[(9, request)]).unwrap();
    let (mut restored, requests) =
        StormSchedule::restore_checkpoint_with_requests(&target, 2, schedule.max_storms, &pending).unwrap();
    assert_eq!(restored.checkpoint_with_routes(&target, 2, &[(9, requests[&9])]).unwrap(), pending);
    for _ in 0..32 {
        for store in [&source, &target] {
            let mut tick = pm::PathUpdate::begin(store).unwrap();
            assert!(tick.run().is_none());
        }
        let live = source.update(|w| take_completed(w, request));
        let replayed = target.update(|w| take_completed(w, requests[&9]));
        assert_eq!(live, replayed);
        if let Some(path) = live {
            assert!(path.len() > 1);
            resume_repairs(&source, &target, repairs, deadline);
            let now = source.shared().clock.saved().mGameTime as u32;
            let before = source.shared().random.seed();
            for (store, manager, sweep) in [(&source, 1, &mut schedule), (&target, 2, &mut restored)] {
                let shared = store.shared();
                assert!(ee_sim::world::environment::Storms::advance_storms(
                    store,
                    manager,
                    now,
                    &shared.recording,
                    &shared.random,
                    sweep
                )
                .is_empty());
            }
            assert_eq!(schedule, restored);
            assert_ne!(source.shared().random.seed(), before);
            assert_eq!(source.shared().random.seed(), target.shared().random.seed());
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

fn issue(store: &WorldStore, from: (i32, i32), to: (i32, i32), permit_gates: bool) -> u64 {
    let mut flags = [true; 17];
    flags[14] = permit_gates;
    pm::call(
        store,
        pm::PathCall::RequestPath {
            from,
            to,
            player: 1,
            flags: EePathAsgFlags { player: 1, flags },
            kind: 1,
            revs: 2000,
            modifier: None,
            unlimited: false,
        },
    )
    .request()
}

#[test]
fn a_gate_requires_a_static_pass_mask_while_the_search_is_pending() {
    use ee_sim::app::storm::{StormContinent, StormSector, StormTerrain};
    use ee_sim::astar::continent_grid::TilePoint;
    // A 36-node chain outlives the first 15 expansions, so the request
    // must resume and cannot be serialized as an already finished path.
    for permit in [false, true] {
        let mut map = Box::new(Map::new(1.));
        map.rts.mSize = 6;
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
                    kind: if i == 26 { 14 } else { 1 },
                    neighbors: if i == 35 { &[] } else { next },
                }
            })
            .collect();
        StormTerrain {
            continents: &[StormContinent { category: 1, tiles: &[TilePoint { x: 5, y: 5 }] }],
            sectors: &nodes,
            grid: &(1..=36).collect::<Vec<_>>(),
        }
        .install(&mut world)
        .unwrap();
        world.set_standalone_rate(1, 1.);
        world.storms.install_manager(1);
        let store = WorldStore::new(world);
        let request = issue(&store, (0, 0), (5, 5), permit);
        assert!(store.update(|w| take_completed(w, request)).is_none());
        assert_eq!(StormSchedule::default().checkpoint_with_requests(&store, 1, &[(8, request)]).is_ok(), permit);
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
    for word in [
        2i32, 7, 5, 1, 5, 1, 7, 0, // chain and three step lists
        1, 300, 2, 5, 4, 8, 1, // forest renewal
        2, 500, // computer player index and time
        0, 0, 61, 86, 0, 113, 925, // path record and running values
    ] {
        bytes.extend(word.to_le_bytes());
    }
    bytes.push(1);
    for cut in 0..bytes.len() {
        let mut input = &bytes[..cut];
        assert!(NativeStart::read(&mut input).is_err());
        assert_eq!(input.len(), cut);
    }
    bytes.extend([0xaa, 0x11, 0x22]);
    let mut input = &bytes[..];
    let header = NativeStart::read(&mut input).unwrap();
    assert_eq!(input, &[0xaa, 0x11, 0x22]);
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
