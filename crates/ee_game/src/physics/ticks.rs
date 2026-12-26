//! One tick, its log, and the timers, camera mode and weather that go with it.

use super::*;

fn current_scenario(world: &ee_sim::World) -> Option<ee_sim::ids::ScenarioManagerId> {
    world.world_record.scenario_manager
}

pub(super) fn scenario_id(world: &ee_sim::World) -> ee_sim::ids::ScenarioManagerId {
    current_scenario(world).expect("live scenario manager")
}

/// The world's live effect manager (its Rust object is the first member).
pub(super) fn effect_manager(
    owner: &crate::sim_world::WorldCell,
    sim_world: &ee_sim::World,
) -> Option<std::sync::Arc<ee_render::effects::live_effects::EffectManager>> {
    crate::gamecpp::fx_world::current(owner, sim_world)
}

/// The end of a load that waits for the game's first tick: what the start of the game has set anew gets its saved value
/// again (the units' order and which of them move, the terrain, the technologies, the clock and the seed).
fn finish_load(owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    let mut restore = ee_sim::world::game_hooks::LoadQueue::restore_pass(owner);
    while let Some(ee_sim::world::game_hooks::RestoreRecord::Dump(path)) = restore(sim_world) {
        crate::sim_driver::dump::dump_state(owner, &path, sim_world);
    }
}

/// The scenario editor has no ticks, so a scenario opened in it is whole at once. The first tick would be the one of
/// the scenario's test: it would undo what the author has changed since, on another map too, and no unit placed since
/// would move.
pub(crate) fn finish_editor_load(owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    if crate::mods::running::is_edited(sim_world) {
        let _simulating = crate::mods::running::Simulating::begin();
        finish_load(owner, sim_world);
    }
}

/// `Tick`: one physics tick (the game clock, the civilization and resource timers, the weather, the paths, the area
/// effects, the units, the effects, the calamities, the AI, the scenario and the game over), then the timing averages
/// and, on a server, the autosave clock.
pub(super) fn tick(p: &EePhysicsObject, frame: PhysicsFrame<'_>) {
    let session = frame.owner.shared();
    if !Arc::ptr_eq(&p.shared, &session) {
        return;
    }
    session.clock.set_presentation_ms(ee_base::time::current_time());
    let _simulating = crate::mods::running::Simulating::begin();
    let step = frame.owner.update(std::panic::Location::caller(), |sim_world| {
        if session.recording.active() {
            // TEST ONLY: the unit store equals the objects; the world views' check
            let ticks = sim_world.saved_physics().num_ticks_done;
            sys::check_store(frame.owner, 0, Some(ticks), sim_world);
        }
        finish_load(frame.owner, sim_world);
        report_statistics(p, frame, sim_world);
        let Ok(mut saved) = p.timing_snapshot(sim_world) else {
            return None;
        };
        if saved.ticks_to_process == 0 {
            drain_input(p, frame, sim_world);
            serve_load_save_requests(p, frame, sim_world);
            // Input or a load can replace both the debt and game-over state.
            saved = p.saved(sim_world);
        }
        if saved.ticks_to_process != 0
            || gc::net::global().is_paused()
            || saved.game_over
            || crate::gamecpp::camera_io::unit(
                frame.owner,
                &frame.owner.camera,
                crate::app::camera::CameraSlot::Focus,
                sim_world,
            )
            .is_none()
        {
            #[cfg(all(feature = "test_profile", not(test)))]
            if let Some(tiles) = crate::fixture::scene::pan_step() {
                crate::gamecpp::camera_io::CameraIoHost::new(sim_world, frame.owner, &frame.owner.camera)
                    .scroll(tiles, 0.0, sim_world);
            }
            crate::gamecpp::camera_host::update(frame.owner, &session, p.shared.clock.timer_seconds(), sim_world);
        }
        // Camera work can reenter. Check the session again before admitting a tick.
        if p.saved(sim_world).ticks_to_process == 0 {
            return None;
        }
        Some(())
    });
    if step.is_none() {
        return;
    }
    let Some(step) = TickDriver::begin(frame.owner, time()) else {
        return;
    };

    advance_tick(p, frame, step);
}

// The layout is fixed for the duration of this tick. Each player lookup
// still reads the current slot after any preceding callback.
fn advance_tick(p: &EePhysicsObject, frame: PhysicsFrame<'_>, tick: TickDriver<'_>) {
    let inputs = if tick.needs_civilization_inputs() {
        let server = gc::net::present() && gc::net::global().is_server();
        let scenario_editor = crate::ui_runtime::ui_objects::in_scenario_editor();
        frame.owner.inspect(std::panic::Location::caller(), |world| {
            let view = frame.view(world);
            let scenario_game = view.game_options().get().is_scenario_game;
            CivilizationInputs { server, scenario_editor, scenario_game, ..Default::default() }
                .with_local(view.in_arena(world).current_player().map(|p| p.player()))
        })
    } else {
        CivilizationInputs::default()
    };
    let (resources, timer) = frame.owner.update(std::panic::Location::caller(), |sim_world| {
        crate::game_log::begin_tick(frame.owner, &p.shared.log, frame.header, &tick, sim_world);
        tick.civilization(inputs, sim_world)
    });
    frame.owner.update(std::panic::Location::caller(), |sim_world| {
        deliver_civ_timer(timer, sim_world);
        sim_world.announce_player_ticks();
    });
    let weather =
        frame.owner.update(std::panic::Location::caller(), |sim_world| resources.after_civilization(sim_world));
    if weather.resources_due
        && frame.owner.inspect(std::panic::Location::caller(), |world| {
            let view = frame.view(world);
            weather.manufacturing_notice(
                view.game_options().get().resources,
                view.in_arena(world).current_player().map(|p| p.player()),
            )
        })
    {
        chat(ee_base::string_ids::IDS_JUST_IN_TIME_MANUFANUFACTURING_IS_NOW);
    }
    let area = update_weather(weather, frame.owner).after_weather_connected(frame.owner);
    if area.area_due {
        frame.owner.update(std::panic::Location::caller(), |sim_world| {
            sys::record_area_tick(&p.shared, PhysicsTick::AREA_PERIOD_MS, sim_world)
        });
    }
    let players = frame.owner.update(std::panic::Location::caller(), |sim_world| area.after_area(sim_world));
    if players.shift_due {
        check_shift_mode(p, frame);
    }
    let shared = p.shared.clone();
    let (units, result) = frame.owner.defer_outputs(|| {
        frame
            .owner
            .update(std::panic::Location::caller(), |sim_world| players.update_units(Some(frame.header), sim_world))
    });
    crate::sim_world::check_capture(&shared.recording, result);
    if let Some(m) = frame.owner.inspect(std::panic::Location::caller(), |world| effect_manager(frame.owner, world)) {
        frame.owner.update(std::panic::Location::caller(), |sim_world| {
            let scope = WorldScope::outputs(sim_world);
            m.update(
                scope.token(),
                ee_render::effects::world::shown(units.effect_tick(sim_world), sim_world),
                sim_world,
            )
        });
    }
    let log = frame
        .owner
        .update(std::panic::Location::caller(), |sim_world| units.after_effects(sim_world).after_calamities(sim_world));
    finish_tick(p, frame, log);
}

/// The published World record stays in place throughout the physics write
/// scope. Read its current fields again after AI and scenario callbacks.
fn finish_tick(p: &EePhysicsObject, frame: PhysicsFrame<'_>, tick_log: TickLog<'_>) {
    // Keep each sample after unit updates, including on the first tick.
    let game_log = p.shared.log.clone();
    frame.owner.update(std::panic::Location::caller(), |sim_world| {
        // The schedule leaves the world while the tick reads the rest of it.
        let mut schedule = std::mem::take(&mut sim_world.game_log);
        crate::game_log::log_tick(frame.owner, &game_log, &tick_log, &frame.view(sim_world), &mut schedule, sim_world);
        sim_world.game_log = schedule;
    });
    let (completion, ai_tick) = frame.owner.inspect(std::panic::Location::caller(), |sim_world| {
        tick_log.after_log(game_log.is_open(), &p.members.input_messages_processed.get(), sim_world)
    });
    #[cfg(test)]
    let _ = ai_tick;
    #[cfg(not(test))]
    if let Some(tick) = ai_tick {
        if let Some(line) = tick.trace_line() {
            ee_base::error::debug_out(line);
        }
        frame.owner.defer_outputs(|| {
            let catalog = crate::cp_engine::ais();
            use ee_sim::units::tick_driver::ai::Request;
            let reply = frame.owner.llm.take_response(tick.input_tick());
            let Some(mut decisions) = frame.owner.update(std::panic::Location::caller(), |sim_world| {
                tick.start_game(frame.owner, frame.token, catalog, reply, sim_world)
            }) else {
                return;
            };
            let mut profile = None;
            while let Some(request) = decisions.run(frame.owner) {
                match request {
                    Request::StartProfile => profile = Some(std::time::Instant::now()),
                    Request::Civilization { player, path } => {
                        let _ = frame.owner.update(std::panic::Location::caller(), |sim_world| {
                            crate::civilization::civ_whole_ffi::apply_civilization_file(
                                p.owner,
                                &path,
                                Some(player),
                                sim_world,
                            )
                        });
                    }
                    Request::EndProfile => {
                        let start = profile.take().expect("started AI timer");
                        frame.owner.update(std::panic::Location::caller(), |sim_world| {
                            decisions.report_profile(start.elapsed().as_micros() as i64, sim_world)
                        });
                    }
                }
            }
        });
    }
    #[cfg(not(test))]
    let check = {
        let difficulty = crate::gamecpp::global_objects::with_settings(|p| p.computer_player_difficulty_level);
        let shared = p.shared.clone();
        frame.owner.update(std::panic::Location::caller(), |sim_world| {
            let manager = scenario_id(sim_world);
            crate::gamecpp::scenario_host::update_manager(manager, difficulty, frame.owner, &shared, sim_world)
        })
    };
    #[cfg(test)]
    let check = frame.owner.inspect(std::panic::Location::caller(), |world| {
        // Unit tests omit the scripted round.
        let (manager, view) = (scenario_id(world), frame.view(world));
        ee_sim::units::game_over::BeforeScenario::read(world, manager, view.in_cinematic()).after(manager, view.into())
    });
    frame.owner.update(std::panic::Location::caller(), |sim_world| present_outcome(frame, check, sim_world));
    let end_ms = time();
    let game_started = completion.finish_connected(end_ms, frame.owner);
    frame.owner.update(std::panic::Location::caller(), |sim_world| {
        let over = p.saved(sim_world).game_over;
        sim_world.end_mods_tick(over);
    });
    if game_started {
        let (chosen_civilization, has_points) = frame.owner.inspect(std::panic::Location::caller(), |world| {
            let view = frame.view(world);
            let points = |pl: ee_sim::world::PlayerView<'_>| pl.player().civilization.available_points > 0;
            (
                world.game_options.is_campaign() || world.game_options.fields.is_scenario_game,
                view.in_arena(world).current_player().is_some_and(points),
            )
        });
        if chosen_civilization {
            if has_points {
                frame
                    .owner
                    .update(std::panic::Location::caller(), |sim_world| sys::civ_builder_set_blinking(true, sim_world));
            }
        }
    }
    if !crate::gamecpp::net::global().is_server() {
        return;
    }
    let Some(threshold_ms) = std::num::NonZeroU32::new(settings().auto_save_in_milliseconds) else { return };
    let interval_ms = p.rts.timer_interval.get();
    if !frame.owner.update(std::panic::Location::caller(), |world| {
        world.take_autosave(ee_sim::units::physics_tick::Autosave {
            interval_ms,
            threshold_ms,
            cinematic: world.world_record.in_cinematic,
            manager: current_scenario(world),
        })
    }) {
        return;
    }
    p.post(WorkerMessage::AutoSave);
    gc::net::global().current_ct();
    gc::net::global().current_ct();
}

/// `EEPhysicsLog`: the game log's human orders and selections (TEST ONLY; ee_sim units order_log.rs).
pub(super) fn physics_log(
    log: &ee_sim::world::game_log::GameLog,
    frame: PhysicsFrame<'_>,
    message: &NetMessage,
    time: i32,
    framing: ee_sim::netmsg::batch::Framing,
    sim_world: &mut ee_sim::World,
) {
    if !log.is_open() {
        return;
    }
    let slot = nemsg::originating_slot(message);
    let Some(player) = (1..frame.view(sim_world).num_players() as usize).find_map(|i| {
        frame.view(sim_world).in_arena(sim_world).player(i).filter(|p| NetSlot::from_wire(p.slot()) == slot)
    }) else {
        return;
    };
    let kind = nemsg::message_type(message);
    let record = nemsg::is_game(message).then(|| gc::mrecord::fixed_fields(message));
    let bytes = record.as_ref().map_or(&[][..], |bytes| bytes.as_slice());
    let entry = ee_sim::units::order_log::order_log(sim_world, player, kind, bytes, time as u32, framing);
    if let Some(line) = entry.and_then(|entry| entry.finish(sim_world)) {
        log.line(line.split('\0').next().unwrap_or_default().as_bytes());
    }
}

/// Deliver the local presentation and input before the resource timer.
fn deliver_civ_timer(timer: CivTimer, sim_world: &mut ee_sim::World) {
    if timer.blink {
        sys::civ_builder_set_blinking(true, sim_world);
    }
    if let Some(notice) = timer.notice {
        let warning = i64::from(notice == CivNotice::Warning);
        let message = int_record(ee_sim::message_ids::GameMessageKind::CivTimerExpired, &[warning]);
        gc::net::global().local_input(message, None).ok();
    }
}

/// `CheckShiftMode`: every 4 s of game time the current player leaves shift mode when the Shift key is up.
fn check_shift_mode(p: &EePhysicsObject, frame: PhysicsFrame<'_>) {
    let Some(game_time) = frame.owner.inspect(std::panic::Location::caller(), |world| {
        let shift = frame.view(world).in_arena(world).current_player().is_some_and(|p| p.player().fields.shift_mode);
        shift.then(|| p.saved(world).game_time)
    }) else {
        return;
    };
    if ee_base::input::bindings::shift_key_up() {
        let message = int_record(ee_sim::message_ids::GameMessageKind::ExitShiftMode, &[i64::from(game_time)]);
        gc::net::global().local_input(message, None).ok();
    }
}

/// Publish the weather before the environment manager advances its storms.
fn update_weather<'a>(step: WeatherStep<'a>, owner: &crate::sim_world::WorldCell) -> PathStep<'a> {
    let (fields, input) = owner.inspect(std::panic::Location::caller(), |sim_world| {
        let manager = sim_world.world_record.environment_manager;
        let weather = manager.and_then(|manager| {
            let schedule = sim_world.environments.get(manager)?.into();
            Some(WeatherManager::Installed { manager, schedule })
        });
        (sim_world.world_record, weather)
    });
    let (storms, weather) = step.weather_connected(fields.time_of_day, fields.wind_yaw, input, owner);
    let (paths, update) = owner.update(std::panic::Location::caller(), |sim_world| {
        if let Some(next) = weather.daylight {
            crate::gamecpp::world::set_time_of_day(next, sim_world);
        }
        sim_world.world_record.wind_yaw = weather.yaw;
        sim_world.world_record.wind_direction = weather.wind;
        storms.advance_storms(sim_world)
    });
    if let Some(update) = update {
        owner.update(std::panic::Location::caller(), |sim_world| {
            crate::gamecpp::weather::publish_storms(update, sim_world)
        });
    }
    paths
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_load_ends_once_and_a_game_ends_its_own_at_the_first_tick() {
        let _ready = crate::sim_world::ready_on_this_thread();
        let owner: &'static crate::sim_world::WorldCell = Box::leak(Box::new(crate::sim_world::WorldCell::isolated()));
        owner.command(|world| {
            world.fixups.restore_tick(41, 7);
            finish_editor_load(owner, world);
            assert!(!world.fixups.is_empty(), "no editor is open: the first tick ends this load");
            finish_load(owner, world);
            assert!(world.fixups.is_empty());
            assert_eq!((world.saved_physics().current_tick, world.gameplay_seed()), (41, 7));
            // What the author changes after the load is not undone by the first tick of the test.
            world.restore_gameplay_seed(9);
            finish_load(owner, world);
            assert_eq!(world.gameplay_seed(), 9);
        });
    }
}
