//! The driver's thread: the games one after the other, each with its files, played and left.

use super::*;

impl Driver {
    // ------------------------------------------------------------------------------------------------ the driver

    /// The driver's state of one game, cleared before each game of a batch.
    fn reset_run(&self) {
        *lock(&self.run) = new_run();
        lock(&self.out).load_failure.clear();
        self.observe_ticks.store(false, std::sync::atomic::Ordering::Release);
        lock(&self.times).game = None;
    }

    /// --games: the next game's options, files and stderr in place.
    fn begin_game(&self, index: usize, game: &Options, after_game: bool, session_cell: &crate::sim_world::WorldCell) {
        lock(&self.out).game = index;
        *self.opt() = game.clone();
        self.reset_run();
        session_cell.command(|sim_world| {
            super::super::sim_host::configure_defeat_guard(
                session_cell,
                game.no_human_defeat,
                Some(&self.defeat_report),
                sim_world,
            )
        });
        self.game.set_switches(session_cell, &self.switches());
        if after_game {
            // (the first game's wall time and phases count from the process's start)
            let mut t = lock(&self.times);
            let now = Instant::now();
            t.start = now;
            t.phase = now;
            t.phases.clear();
        }
        self.marker(&format!("EE-SIM GAME {index} BEGIN {}", game.id));
        let out = lock(&self.out);
        if !game.err.is_empty() {
            if let Some(saved) = &out.process_stderr {
                saved.redirect(Some(&game.err));
            }
        }
    }

    /// --games: the game's trace and log from here, headed by the start-up's lines.
    fn start_game_output(&self) {
        let o = self.opt().clone();
        let mut out = lock(&self.out);
        if !o.trace.is_empty() {
            out.trace = TextFile::create(&o.trace).ok();
        }
        if !o.log.is_empty() {
            out.log = TextFile::create(&o.log).ok();
        }
        let head = out.preamble_trace.clone();
        match out.trace.as_mut() {
            Some(f) => {
                let _ = f.write_all(&head);
            }
            None => self.game.write(1, &head, false),
        }
        let head = out.preamble_log.clone();
        if let Some(f) = out.log.as_mut() {
            let _ = f.write_all(&head);
        }
        out.state = OutState::Game;
    }

    /// --games: the game's files closed and the process's stderr back, then the end marker.
    pub(super) fn end_game_output(&self, mut code: i32) -> i32 {
        if !self.batch {
            return code;
        }
        {
            let mut out = lock(&self.out);
            out.state = OutState::Between;
            self.game.write(1, b"", true);
            for mut f in [out.trace.take(), out.log.take()].into_iter().flatten() {
                code = trace_status(code, "batch trace", f.flush());
            }
            if !self.opt().err.is_empty() {
                if let Some(saved) = &out.process_stderr {
                    saved.redirect(None);
                }
            }
        }
        let outcome = lock(&self.run).outcome.clone();
        let index = lock(&self.out).game;
        let what = if code == 2 {
            "error".to_string()
        } else if outcome.is_empty() {
            "-".to_string()
        } else {
            outcome
        };
        self.marker(&format!("EE-SIM GAME {index} END {code} {what}"));
        code
    }

    // (c_long and c_ulong are 64-bit off Windows)
    #[allow(clippy::unnecessary_cast)]
    pub(super) fn switches(&self) -> EeSimDriverSwitches {
        let o = self.opt();
        EeSimDriverSwitches {
            seed: o.load_save.is_empty().then_some(o.seed as u32),
            port_offset: if o.port_offset >= 0 { o.port_offset as i32 } else { -1 },
            scenario_dialogs: o.answers_dialogs(),
        }
    }

    /// The world's player count and map (under a scoped shared World read guard).
    fn world_ready(&self, session_cell: &'static crate::sim_world::WorldCell, loaded: bool, expected: usize) -> bool {
        let scope = crate::sim_world::WorldScope::read_session(session_cell);
        let Some(header) = scope.header() else { return false };
        session_cell.inspect(std::panic::Location::caller(), |world| {
            let w = header.of(world);
            let n = w.num_players() as usize;
            (if loaded { n > 1 } else { n == expected }) && w.map_handle().is_some()
        })
    }

    /// The main menu to the end of the game, then the report -> the exit code (0, 3 at the wall timeout, 5 a save
    /// not copied). `left`: another game was left for this one.
    fn play_game(&self, left: bool, session_cell: &'static crate::sim_world::WorldCell) -> i32 {
        let mut code = 0;
        self.phase(if left { "leave" } else { "startup" });
        let options = self.opt().clone();
        for k in 0..options.saves.len() {
            let _ = std::fs::remove_file(self.save_path(&Self::save_name(k))); // a stage is reused
        }
        if self.game.top_form() == Some(ScreenId::MainMenu) {
            // (a game left returns to the single player menu)
            self.note("UI main menu");
            if !options.editor_script.is_empty() {
                self.run_editor(session_cell);
            }
            self.click(ScreenId::MainMenu, 0, session_cell);
        }
        self.wait_form(ScreenId::SinglePlayer, 120.0);
        let scenario = !options.scenario.is_empty() || !options.campaign.is_empty();
        let loaded = !options.load_save.is_empty() || scenario;
        if !options.campaign.is_empty() {
            self.campaign_from_menu(session_cell);
        } else if scenario {
            self.scenario_from_lobby(session_cell);
        } else if loaded {
            self.load_from_menu(session_cell);
        } else {
            self.click(ScreenId::SinglePlayer, 1, session_cell);
            self.wait_form(ScreenId::RandomMap, 120.0);
            self.note("UI lobby");
            self.phase("menus");
            self.set_up_lobby(session_cell);
            self.click(ScreenId::RandomMap, LobbyControl::Start.number(), session_cell);
            self.note("UI start");
            self.phase("lobby");
        }
        let expected = (options.computers + 2) as usize;
        self.wait_for("the game", 600.0, || {
            let failure = lock(&self.out).load_failure.clone();
            if !failure.is_empty() {
                self.fail(&format!("load failed: {failure}"));
            }
            let p = self.game.physics_seen(session_cell);
            self.game.top_form() == Some(ScreenId::Hud)
                && p.present
                && p.timer_running
                && self.world_ready(session_cell, loaded, expected)
        });
        if loaded {
            sleep_ms(500);
        } else {
            self.wait_for("the loading's threads", 60.0, || self.game.loading_settled(session_cell));
        }
        let scope = crate::sim_world::WorldScope::write_session(session_cell);
        let (count, current) = {
            let header = scope.header();
            let (count, current) = session_cell.inspect(std::panic::Location::caller(), |world| {
                header.map(|h| h.of(world)).map_or((0, -1), |w| (w.num_players() as usize, w.current_player_index()))
            });
            if loaded {
                // the saved players carry their flags (the harness's loaded game: no civilization pre-empt)
                let mut results = vec![0; count];
                session_cell.inspect(std::panic::Location::caller(), |world| {
                    if let Some(roster) = header.map(|h| h.of(world).in_arena(world)) {
                        for (i, r) in results.iter_mut().enumerate().skip(1) {
                            if let Some(p) = roster.player(i) {
                                *r = p.player().saved.game_result;
                            }
                        }
                    }
                });
                lock(&self.run).results = results;
            }
            (count, current)
        };
        let start_ms = if loaded {
            if !options.load_save.is_empty() {
                let local = session_cell.inspect(std::panic::Location::caller(), |world| {
                    scope.view_in(world).and_then(|v| v.current_player_key())
                });
                if local.is_some() {
                    session_cell
                        .command(|world| super::super::sim_host::restore_local_seat(local, &mut self.opt(), world));
                }
            }
            let p = self.game.physics_seen(session_cell);
            let what = if !options.campaign.is_empty() {
                &options.campaign
            } else if scenario {
                &options.scenario
            } else {
                &options.load_save
            };
            self.note(&format!("LOADED {what}: game ms {} PT {}", p.game_ms, p.pt));
            let has_checksum = lock(&self.out).checksum.is_some();
            if has_checksum {
                // the loaded state (not a "CT" line: the comparisons skip it)
                let line = format!(
                    "LOADED {}",
                    session_cell.command(|sim_world| self.game.checksum_fields(session_cell, sim_world))
                );
                if let Some(f) = lock(&self.out).checksum.as_mut() {
                    let _ = f.write_all(line.as_bytes());
                }
            }
            if p.present && !self.process.dump_load.is_empty() {
                if let Some(owner) = scope.owner {
                    let path = self.process.dump_load.clone();
                    owner.update(std::panic::Location::caller(), |world| {
                        world.fixups.restore(ee_sim::world::game_hooks::RestoreRecord::Dump(path))
                    });
                }
            }
            p.game_ms
        } else {
            // the idle human as the harness's civilization pre-empt leaves it, out of the fighting unless
            // --keep-human
            if let Some((owner, view)) = scope.owner.zip(scope.header()) {
                if !options.local_ai.is_empty() {
                    let result = session_cell.command(|world| self.game.prepare_local_ai(owner, view, &options, world));
                    match result {
                        Ok(description) => self.note(&description),
                        Err(error) => self.fail(&error),
                    }
                } else {
                    session_cell
                        .command(|sim_world| self.game.prepare_human(owner, view, options.human_out, sim_world));
                }
            }
            lock(&self.run).results = vec![0; count];
            0
        };
        drop(scope);
        self.note(&format!("GAME players {count} local {current}: running"));
        self.phase("loading");
        lock(&self.times).game = Some(Instant::now());
        self.observe_ticks.store(true, std::sync::atomic::Ordering::Release);
        self.game.set_run(true);
        {
            let started = Instant::now();
            let timeout = Duration::from_secs_f64(options.wall_timeout.max(0.0));
            let mut standing = StandingMessage::default();
            loop {
                let left = timeout.saturating_sub(started.elapsed());
                let look = left.min(Duration::from_secs(1));
                let run = lock(&self.run);
                let (run, _) =
                    self.done.wait_timeout_while(run, look, |r| !r.finished).unwrap_or_else(|e| e.into_inner());
                if run.finished {
                    break;
                }
                drop(run);
                let waits = self.game.top_form().and_then(screen_for_a_player).map(str::to_owned);
                let outcome = if left.is_zero() {
                    "wall-timeout"
                } else if let Some(screen) = standing.seen(waits, Instant::now()) {
                    self.note(&format!("the game stands still: {screen} is open, and there is no player to answer it"));
                    "waits-for-player"
                } else {
                    continue;
                };
                self.game.set_run(false);
                let mut run = lock(&self.run);
                if !run.finished {
                    run.outcome = outcome.into();
                    code = 3;
                }
                break;
            }
        }
        self.game.set_run(false);
        if !self.game.wait_stopped(session_cell, STOP_LIMIT) {
            let outcome = lock(&self.run).outcome.clone();
            self.fail(&format!("the simulation did not stop within {} s ({outcome})", STOP_LIMIT.as_secs()));
        }
        if self.game.physics_seen(session_cell).present {
            // the final state (the physics thread has stopped between two communications ticks)
            let s = session_cell.command(|sim_world| self.take_sample(session_cell, sim_world));
            let mut run = lock(&self.run);
            if run.samples.last().is_none_or(|l| l.game_ms != s.game_ms) {
                run.samples.push(s);
            }
        }
        let line = {
            let run = lock(&self.run);
            let last = run.samples.last();
            let mut units = String::new();
            for p in last.map_or(&[][..], |s| &s.players[..]) {
                units += &format!(" {}:{}/{}", p.index, p.population, p.victory_units);
            }
            let game = lock(&self.times).game.map_or(0.0, |g| g.elapsed().as_secs_f64());
            let (pt, ms) = last.map_or((0, 0), |s| (s.pt, s.game_ms));
            format!(
                "SIM {}: PT {pt} game s {} units{units}; {game:.1} wall s in game ({:.0}x real time)",
                run.outcome,
                ms / 1000,
                realtime_factor(start_ms, ms, game)
            )
        };
        self.note(&line);
        let next_save = lock(&self.run).next_save;
        for (k, (ms, to)) in options.saves.iter().enumerate() {
            let from = self.save_path(&Self::save_name(k));
            if k >= next_save {
                self.note(&format!("SAVE {k} (game ms {ms}) not requested: the run ended before"));
            } else if !Self::copy_file(&from, to) {
                self.note(&format!("SAVE {k}: {from} not written or not copied to {to}"));
                if code == 0 {
                    code = 5;
                }
            }
        }
        self.phase("game");
        self.report_outcome(code)
    }

    /// --games: the game left as a player leaves it, then the post-game summary's exit, back to the single player
    /// menu, settled. A campaign's game returns to the campaign's scenario list first.
    fn leave_game(&self, session_cell: &crate::sim_world::WorldCell) {
        // The game takes its scenario's message along when it is left.
        let standing = StandingMessage::after(self.game.message());
        self.game.cancel_game();
        let mut last = None;
        let mut exited = false; // (the summary's exit once: a second close, still queued, would close the next form)
        let mut backed = None;
        let summary = ScreenId::PostGame;
        self.wait_past(standing, "the single player menu after the game", 120.0, || {
            let top = self.game.top_form();
            if top != last {
                self.note(&format!("UI form {}", top.map_or(0, ScreenId::number)));
                last = top;
            }
            if top == Some(summary) && !exited {
                let exit = session_cell
                    .command(|sim_world| self.game.control_with_event(summary, PostGameEvent::Exit.into(), sim_world));
                if let Some(exit) = exit {
                    exited = true;
                    self.click(summary, exit, session_cell);
                }
            }
            // (one Back for each screen: a second, still queued, would press into the next one)
            let settled = || self.game.interface_idle() && self.game.top_form() == top;
            let back = top.and_then(|screen| Some((screen, way_back(screen)?)));
            if let Some((screen, back)) = back.filter(|_| exited && top != backed && settled()) {
                let button = session_cell.command(|sim_world| self.game.control_with_event(screen, back, sim_world));
                if let Some(button) = button {
                    backed = top;
                    self.click(screen, button, session_cell);
                }
            }
            matches!(top, Some(ScreenId::SinglePlayer | ScreenId::MainMenu)) && exited
        });
        // (what leaving posted to the interface handled; a click into a form still opening was lost)
        self.wait_for("the single player menu to settle", 30.0, || {
            self.game.interface_idle()
                && matches!(self.game.top_form(), Some(ScreenId::SinglePlayer | ScreenId::MainMenu))
        });
    }

    /// --games: the next game's line -> `Some(Ok)` a game, `Some(Err)` a bad line, None the end of the file.
    fn next_game(&self, index: usize) -> Option<Result<Options, String>> {
        let mut games = lock(&self.games);
        let file = games.as_mut()?;
        loop {
            let mut row = Vec::new();
            let n = file.read_until(b'\n', &mut row).unwrap_or(0);
            if n == 0 {
                return None;
            }
            if row.last() == Some(&b'\n') {
                row.pop();
            }
            let line = String::from_utf8_lossy(&row).into_owned();
            match options::game_of_line(&line, index, &self.base, &mut |d| {
                let _ = std::fs::create_dir(d);
            }) {
                Ok(None) => continue,
                Ok(Some(g)) => return Some(Ok(g)),
                Err(e) => return Some(Err(e)),
            }
        }
    }

    /// The driver's thread: the rules' overrides checked, the main menu awaited, then one game or the batch.
    pub fn drive(&self, session_cell: &'static crate::sim_world::WorldCell) -> ! {
        let problems = self.game.rules_problems();
        if !problems.is_empty() {
            if self.batch {
                let o = self.opt().clone();
                self.begin_game(0, &o, false, session_cell);
            }
            self.fail(&format!("--set did not apply: {}", problems.join("; ")));
        }
        self.wait_form(ScreenId::MainMenu, 300.0);
        if !self.batch {
            let code = self.play_game(false, session_cell);
            self.quit(code);
        }
        let mut played = false; // a game ran and was not left yet
        let mut k = 0;
        while let Some(next) = self.next_game(k) {
            match next {
                Err(e) => self.marker(&format!("EE-SIM GAME {k} END 64 bad-options {e}")),
                Ok(game) => {
                    self.begin_game(k, &game, played, session_cell);
                    let left = std::mem::replace(&mut played, true);
                    if left {
                        self.leave_game(session_cell); // (a failure here is this game's: its report has the error)
                    }
                    self.start_game_output();
                    let code = self.play_game(left, session_cell);
                    let code = self.end_game_output(code);
                    if code != 0 {
                        self.quit(code); // a wall timeout leaves a game running: the rest in a new process
                    }
                }
            }
            k += 1;
        }
        self.marker(&format!("EE-SIM BATCH END {k}"));
        self.quit(0)
    }
}
