//! What the driver does at the simulation's ticks: samples, saves, checksums, dumps, and the end of a game.

use super::*;

impl Driver {
    // ------------------------------------------------------------------------------------------------ the samples

    /// The world's sample (under the world lock: the physics thread's, or the driver's read lock).
    pub(super) fn take_sample(&self, owner: &crate::sim_world::WorldCell, sim_world: &ee_sim::World) -> Sample {
        let p = self.game.physics(owner, sim_world);
        let wall = lock(&self.times).game.map_or(0.0, |g| g.elapsed().as_secs_f64());
        let mut s = Sample { game_ms: p.game_ms, pt: p.pt, wall, players: Vec::new() };
        let Some(w) = ee_sim::world::WorldView::from_world(sim_world) else { return s };
        let count = w.num_players() as usize;
        for (i, epoch) in crate::game_log::player_epochs(&w, count, sim_world).into_iter().enumerate().skip(1) {
            let Some(player) = w.player(i) else { continue };
            s.players.push(sample_player(&*self.game, &player, i, player.player().is_human(), epoch, sim_world));
        }
        s
    }

    // ------------------------------------------------------------------------------------------------ the tick

    fn finish(&self, outcome: &str) {
        self.game.set_run(false);
        let mut run = lock(&self.run);
        if run.finished {
            return;
        }
        run.outcome = outcome.to_string();
        run.finished = true;
        self.done.notify_all();
    }

    /// Whether the run is an `--editor-script`'s.
    #[cfg(not(test))]
    pub(crate) fn edits_scenario(&self) -> bool {
        !self.opt().editor_script.is_empty()
    }

    #[cfg(not(test))]
    pub(crate) fn observes_ticks(&self) -> bool {
        self.observe_ticks.load(std::sync::atomic::Ordering::Acquire)
    }

    /// The end of a game in the tick hook (the physics thread): the capture's end sweeps first, once.
    fn finish_game(
        &self,
        owner: &crate::sim_world::WorldCell,
        token: &ee_sim::world::WorldRead,
        shared: &ee_sim::world::game_hooks::SharedWorld,
        outcome: &str,
        sim_world: &mut ee_sim::World,
    ) {
        let sweep = {
            let mut ticks = lock(&self.ticks);
            let sweep = shared.recording.active() && !ticks.swept;
            ticks.swept |= sweep;
            sweep
        };
        let arg = if sweep {
            let o = self.opt();
            1 + 2 * i32::from(o.effect_sweep)
                + 4 * i32::from(o.group_sweep)
                + 8 * i32::from(o.app_sweep)
                + 16 * i32::from(o.missile_sweep)
        } else {
            0
        };
        self.game.end_sweep(owner, arg, token, shared, sim_world);
        self.finish(outcome);
    }

    /// --checksum-trace: one line per communications tick that ran physics ticks.
    fn checksum_line(&self, owner: &crate::sim_world::WorldCell, pt: u32, sim_world: &mut ee_sim::World) {
        let mut ticks = lock(&self.ticks);
        if lock(&self.out).checksum.is_none() || (ticks.checksum_lines > 0 && pt == ticks.checksum_last_pt) {
            return;
        }
        ticks.checksum_last_pt = pt;
        ticks.checksum_lines += 1;
        let line = format!("CT {} {}", ticks.checksum_lines, self.game.checksum_fields(owner, sim_world));
        if let Some(f) = lock(&self.out).checksum.as_mut() {
            let _ = f.write_all(line.as_bytes());
        }
    }

    pub(super) fn save_name(k: usize) -> String {
        format!("EE-SIM save {k}")
    }

    pub(super) fn game_path_to_native(path: &str) -> String {
        #[cfg(unix)]
        {
            if let Ok(native) = ee_base::plat_core::path::native_path(path.as_bytes()) {
                return native.to_string_lossy().into_owned();
            }
        }
        path.to_owned()
    }

    pub(super) fn save_path(&self, name: &str) -> String {
        Self::game_path_to_native(&format!("data\\Saved Games\\{name}{}", self.game.extension(0)))
    }

    /// --assert-finite, or a debug build (MODERNIZATION_PLAN G3).
    pub(super) fn assert_finite(&self) -> bool {
        self.process.assert_finite || cfg!(debug_assertions)
    }

    /// --dump-tick: the state dumps after the first physics tick at or after their game ms; --assert-finite's check.
    pub fn tick_dump(&self, owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
        let p = self.game.physics(owner, sim_world);
        let ms = p.game_ms;
        if self.assert_finite() {
            if !std::mem::replace(&mut lock(&self.ticks).finite_noted, true) {
                self.note(&format!("FINITE checking every physics tick from game ms {ms}"));
            }
            if let Some(what) = self.game.first_non_finite(sim_world) {
                let text = format!("EE-SIM FINITE: a non-finite sim value after PT {} (game ms {ms}): {what}", p.pt);
                eprintln!("{text}");
                self.note(&text);
                panic!("{text}");
            }
        }
        loop {
            let path = {
                let mut ticks = lock(&self.ticks);
                match self.process.tick_dumps.get(ticks.next_tick_dump) {
                    Some((at, path)) if ms >= *at => {
                        ticks.next_tick_dump += 1;
                        path.clone()
                    }
                    _ => return,
                }
            };
            self.game.dump_state(owner, &path, sim_world);
        }
    }

    /// After every communications tick, on the physics thread, under the world's write lock.
    pub fn after_tick(
        &self,
        owner: &crate::sim_world::WorldCell,
        shared: &ee_sim::world::game_hooks::SharedWorld,
        map: &mut crate::rts::minimap::WorkingMap,
        sim_world: &mut ee_sim::World,
    ) {
        self.game.close_scenario_dialog(owner, sim_world);
        let physics = self.game.physics(owner, sim_world);
        self.checksum_line(owner, physics.pt, sim_world);
        let time = physics.game_ms;
        let options = self.opt().clone();
        if let Some(trace) = &self.path_trace {
            lock(trace).sample(time, sim_world);
        }
        loop {
            let path = {
                let mut run = lock(&self.run);
                match self.process.dumps.get(run.next_dump) {
                    Some((at, path)) if time >= *at => {
                        run.next_dump += 1;
                        path.clone()
                    }
                    _ => break,
                }
            };
            self.game.dump_state(owner, &path, sim_world);
        }
        let scope = crate::sim_world::WorldScope::outputs(sim_world);
        let world = scope.view_in(sim_world);
        let count = world.as_ref().map_or(0, |w| w.num_players() as usize);
        let current = world.as_ref().map_or(-1, |w| w.current_player_index());
        let epochs = world.as_ref().map(|w| crate::game_log::player_epochs(w, count, sim_world)).unwrap_or_default();
        let save_ready = !options.save_copper
            || epochs.iter().enumerate().skip(1).any(|(i, &epoch)| {
                i as i64 != current && sim_world.tech().era(epoch) >= Some(ee_data::era::Era::Copper)
            });
        // --save-at: the save requests, as EEPhysics::AutoSave sends one (quiet, no autosave trimmed)
        loop {
            let k = {
                let mut run = lock(&self.run);
                if !save_ready || run.next_save >= options.saves.len() || time < options.saves[run.next_save].0 {
                    break;
                }
                run.next_save += 1;
                run.next_save - 1
            };
            self.game.request_save(&format!("{}{}", Self::save_name(k), self.game.extension(0)));
            self.note(&format!("SAVE {k} requested at game ms {time} PT {}", physics.pt));
        }

        {
            let mut notes = Vec::new();
            let mut run = lock(&self.run);
            if run.results.len() < count {
                run.results.resize(count, 0);
            }
            for (i, epoch) in epochs.into_iter().enumerate().skip(1) {
                let p = scope.view_in(sim_world).and_then(|w| w.in_arena(sim_world).player(i));
                let result: u32 = p.as_ref().map_or(0, |p| p.player().saved.game_result);
                let epoch = i64::from(epoch);
                if epoch >= 0 {
                    if run.epoch_ms.len() < count {
                        run.epoch_ms.resize(count, Vec::new());
                    }
                    let times = &mut run.epoch_ms[i];
                    if (times.len() as i64) <= epoch {
                        times.resize(epoch as usize + 1, -1);
                    }
                    // an advance reaches every epoch up to it (a skip counts for each)
                    for e in times.iter_mut().take(epoch as usize + 1) {
                        if *e < 0 {
                            *e = time;
                        }
                    }
                }
                if result != run.results[i] {
                    run.results[i] = result;
                    if let Some(player) = PlayerId::from_index(i).filter(|_| result == 2) {
                        run.defeats.push(Defeat { player, game_ms: time, pt: physics.pt });
                    }
                    let what = match result {
                        1 => "victorious",
                        2 => "defeated",
                        _ => "?",
                    };
                    notes.push(format!("RESULT player {i} {what} at game ms {time} PT {}", physics.pt));
                }
            }
            drop(run);
            for n in notes {
                self.note(&n);
            }
        }
        let capture = shared.recording.active();
        {
            let mut ticks = lock(&self.ticks);
            // the formation, combat and other sweeps of the simulation capture, every five game minutes
            if capture && time >= ticks.next_sweep_ms {
                ticks.next_sweep_ms += 300000;
                self.game.capture_five_minutes(owner, scope.token(), shared, sim_world);
                if !ticks.message_sweep_done {
                    ticks.message_sweep_done = true;
                    self.game.capture_messages(&shared.recording);
                }
            }
            // --calamities: every calamity class in turn, every five game minutes (a loaded game on the continued
            // game's schedule)
            if !ticks.casts_aligned {
                ticks.casts_aligned = true;
                if !options.load_save.is_empty() {
                    ticks.casts = time / 300000;
                    ticks.next_cast_ms = (ticks.casts + 1) * 300000;
                }
            }
            if options.calamities && time >= ticks.next_cast_ms {
                ticks.next_cast_ms += 300000;
                let n = ticks.casts;
                ticks.casts += 1;
                self.game.cast_calamities(owner, scope.header(), n, sim_world);
            }
            if options.unit_sweep && time >= ticks.next_unit_sweep_ms {
                ticks.next_unit_sweep_ms += 300000;
                self.game.unit_sweep(&mut ticks.unit_sweep, owner, scope.header(), sim_world);
            }
            // the mini map's cells and the tile sight every game minute; --app-sweep's cheat lines at five game
            // minutes and storms at ten
            if capture && time >= ticks.next_minimap_ms {
                ticks.next_minimap_ms += 60000;
                self.game.capture_minute(owner, map, sim_world, shared);
            }
            if options.app_sweep && ticks.app_sweeps == 0 && time >= 300000 {
                ticks.app_sweeps = 1;
                self.game.capture_cheats(owner, scope.header(), &shared.recording, sim_world);
            }
            if options.app_sweep && ticks.app_sweeps == 1 && time >= 600000 {
                ticks.app_sweeps = 2;
                self.game.capture_storms(owner, shared, sim_world);
            }
        }
        let due = time >= lock(&self.run).next_sample_ms;
        if due {
            let s = self.take_sample(owner, sim_world);
            let line = report::sample_line(&s);
            let pt = s.pt;
            {
                let mut run = lock(&self.run);
                run.samples.push(s);
                run.next_sample_ms += (options.sample_seconds * 1000.0) as i32;
            }
            if !options.quiet {
                self.note(&format!("game s {} PT {pt}:{line}", time / 1000));
            }
        }
        // --flare: once, the idle human's flare at the player's first building, told to its allies
        if options.flare_ms >= 0 && time >= options.flare_ms {
            self.opt().flare_ms = -1;
            let player = PlayerId::from_index(options.flare_player as usize).filter(|player| player.index() < count);
            let s = player.map_or_else(EeSimDriverSpot::default, |player| self.game.flare(owner, player, sim_world));
            if s.found {
                self.note(&format!(
                    "FLARE at {},{} (player {}) to {} allies at game ms {time}",
                    s.x, s.y, options.flare_player, s.count
                ));
            } else {
                self.note(&format!("FLARE: no building of player {}", options.flare_player));
            }
        }
        // --volcano: once, a volcano 6 tiles off the player's first building; then every game second the boulders
        if options.volcano_ms >= 0 && time >= options.volcano_ms {
            self.opt().volcano_ms = -1;
            let player = PlayerId::from_index(options.volcano_player as usize).filter(|player| player.index() < count);
            let s = player.map_or_else(EeSimDriverSpot::default, |player| self.game.volcano(owner, player, sim_world));
            if s.found {
                self.note(&format!(
                    "VOLCANO cast {} at {},{} (player {}) at game ms {time}",
                    s.count, s.x, s.y, options.volcano_player
                ));
                let mut run = lock(&self.run);
                run.volcano_cast_ms = time;
                run.volcano_second = time / 1000;
            } else {
                self.note(&format!("VOLCANO: no building of player {}", options.volcano_player));
            }
        }
        let cast = lock(&self.run).volcano_cast_ms >= 0;
        if cast {
            let boulders = self.game.volcano_boulders(sim_world);
            let mut run = lock(&self.run);
            for id in boulders {
                if !run.volcano_seen.contains(&id) {
                    run.volcano_seen.push(id);
                    run.volcano_shots += 1;
                    run.volcano_total += 1;
                }
            }
            if time / 1000 > run.volcano_second {
                let line = format!(
                    "VOLCANO s {}: {} boulders launched (total {})",
                    run.volcano_second - run.volcano_cast_ms / 1000,
                    run.volcano_shots,
                    run.volcano_total
                );
                run.volcano_second = time / 1000;
                run.volcano_shots = 0;
                if run.volcano_seen.len() > 100000 {
                    run.volcano_seen.clear();
                }
                drop(run);
                self.note(&line);
            }
        }
        // the end of the run (tools/harness/ai_game.py's rules)
        if self.game.physics(owner, sim_world).game_over {
            self.finish_game(owner, scope.token(), shared, "game-end", sim_world);
            return;
        }
        if options.no_human_defeat {
            let mut alive = 0;
            let mut others_done = true;
            for i in 1..count {
                let Some(p) = scope.view_in(sim_world).and_then(|w| w.in_arena(sim_world).player(i)) else { continue };
                if i as i64 == current {
                    continue;
                }
                let end_count: i32 = p.player().saved.end_of_game_count;
                let result: u32 = p.player().saved.game_result;
                if end_count > 0 {
                    alive += 1;
                } else if result == 0 {
                    others_done = false;
                }
            }
            let mut run = lock(&self.run);
            if alive <= 1 && others_done {
                if run.standing_since < 0 {
                    run.standing_since = time;
                } else if time - run.standing_since >= 1000 {
                    // two harness samples apart
                    drop(run);
                    self.finish_game(owner, scope.token(), shared, "last-computer-standing", sim_world);
                    return;
                }
            } else {
                run.standing_since = -1;
            }
        } else {
            let mut all = count > 1;
            for i in 1..count {
                if let Some(p) = scope.view_in(sim_world).and_then(|w| w.in_arena(sim_world).player(i)) {
                    let result: u32 = p.player().saved.game_result;
                    if result == 0 {
                        all = false;
                    }
                }
            }
            if all {
                self.finish_game(owner, scope.token(), shared, "game-end", sim_world);
                return;
            }
        }
        if time >= (options.game_seconds * 1000.0) as i32 {
            self.finish_game(owner, scope.token(), shared, "time-cap", sim_world);
        }
    }
}
