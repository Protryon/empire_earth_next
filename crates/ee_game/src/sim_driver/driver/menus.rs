//! A game set up through the menus, as a player would: the waits, the clicks, the lobby, saves, scenarios and campaigns.

use super::*;

impl Driver {
    pub(super) fn wait_form(&self, screen: ScreenId, seconds: f64) {
        self.wait_for(&format!("form {}", screen.number()), seconds, || self.game.top_form() == Some(screen));
    }

    pub(super) fn click(&self, screen: ScreenId, control: u32, session_cell: &crate::sim_world::WorldCell) {
        let form = screen.number();
        match self.game.click(screen, control, &mut ReleasedWorld::new(session_cell)) {
            Some(0) => {}
            None => self.fail(&format!("click: the UI thread did not take control {control} of form {form}")),
            Some(1) => self.fail(&format!("click: form {form} control {control} is not on top")),
            _ => self.fail(&format!("click: control {control} has no trigger event")),
        }
    }

    /// The lobby combo's line picked; `gone` is the failure when the lobby is not on top.
    fn pick(&self, control: i32, line: u32, gone: &str, session_cell: &crate::sim_world::WorldCell) {
        match self.game.combo_select(control, line, &mut ReleasedWorld::new(session_cell)) {
            Some(true) => {}
            Some(false) => self.fail(gone),
            None => self.fail(&format!("the UI thread did not take line {line} of control {control}")),
        }
    }

    fn select(&self, control: i32, value: &str, label: &str, session_cell: &crate::sim_world::WorldCell) {
        let Some((mut lines, mut selection)) = self.game.combo_lines(control) else {
            self.fail(&format!("{label}: control {control} is not a combo on the lobby"))
        };
        if lines.is_empty() {
            // a combo the lobby has not filled yet (or is filling again from a lobby update)
            self.wait_for(&format!("{label}'s lines"), 60.0, || match self.game.combo_lines(control) {
                Some((l, s)) if !l.is_empty() => {
                    (lines, selection) = (l, s);
                    true
                }
                _ => false,
            });
        }
        let index = match lobby::resolve(value, &lines, label) {
            Ok(k) => k,
            Err(e) => self.fail(&e),
        };
        if selection != index as i32 {
            self.pick(control, index as u32, &format!("{label}: the lobby went away"), session_cell);
            self.wait_for(&format!("{label} to stick"), 20.0, || {
                self.game.combo_lines(control).is_some_and(|(_, s)| s == index as i32)
            });
        }
        lock(&self.run).chosen.push(Chosen {
            control,
            label: label.to_string(),
            value: value.to_string(),
            line: lines[index].clone(),
            index: index as i32,
        });
        self.note(&format!("LOBBY {label}: control {control} = {index} '{}'", lines[index]));
    }
}

impl Driver {
    pub(super) fn set_up_lobby(&self, session_cell: &crate::sim_world::WorldCell) {
        let options = self.opt().clone();
        let n = options.computers;
        let filled = |c: i32| self.game.combo_lines(c).is_some_and(|(l, _)| !l.is_empty());
        self.wait_for("the lobby's combos", 60.0, || {
            // set up by the local server's updates, each combo there and filled
            self.game.lobby_ready()
                && (0..VISIBLE_SLOTS).all(|k| filled(PLAYER_TYPE + k))
                && [177, 179, 207].iter().all(|&c| filled(c))
        });
        let mut choice = |name: &str| {
            if let Some(engine) = self.game.engine_choice(name) {
                return Ok(engine.number() as i32);
            }
            let ids = self.game.engine_ids();
            let mut known = String::from("classic, random");
            for id in &ids {
                known += ", ";
                known += id;
            }
            Err(format!("--engine: '{name}' is no engine ({known}{})", if ids.is_empty() { "" } else { ", next" }))
        };
        if !options.local_ai.is_empty() {
            if let Err(e) = choice(&options.local_ai) {
                self.fail(&e);
            }
        }
        let list = match lobby::lobby_options(&options, &mut choice) {
            Ok(l) => l,
            Err(e) => self.fail(&e),
        };
        self.select(PLAYER_TYPE, "#0", "slot 0 human", session_cell);
        for s in 1..VISIBLE_SLOTS {
            self.select(PLAYER_TYPE + s, if s <= n { "Computer" } else { "Open" }, &format!("slot {s}"), session_cell);
        }
        for (control, value) in &list {
            self.select(*control, value, &format!("control {control}"), session_cell);
        }
        let chosen = lock(&self.run).chosen.clone();
        for c in &chosen {
            if !self.game.combo_lines(c.control).is_some_and(|(_, s)| s == c.index) {
                self.fail(&format!("lobby selection of control {} changed after setting it", c.control));
            }
        }
    }

    /// The line of `name` in a screen's list (None: not listed or not on top) and the list's selection.
    fn list_line(&self, which: i32, name: &str) -> (Option<usize>, u32) {
        match self.game.list_lines(which) {
            Some((lines, selection)) => (lines.iter().position(|l| l == name), selection),
            None => (None, u32::MAX),
        }
    }

    /// The screen's list's line of `name` selected, as its keys select one.
    fn select_listed(&self, which: i32, name: &str, listed: &str, stick: &str, gone: &str) {
        self.wait_for(listed, 60.0, || self.list_line(which, name).0.is_some());
        let line = self.list_line(which, name).0.unwrap_or(0);
        if !self.game.list_select(which, line as u32) {
            self.fail(gone);
        }
        self.wait_for(stick, 20.0, || {
            let (l, s) = self.list_line(which, name);
            l == Some(line) && s == line as u32
        });
        sleep_ms(200);
    }

    pub(super) fn copy_file(from: &str, to: &str) -> bool {
        if let Some(parent) = std::path::Path::new(to).parent() {
            if !parent.as_os_str().is_empty() {
                let _ = std::fs::create_dir_all(parent);
            }
        }
        std::fs::copy(from, to).is_ok()
    }

    /// --load-save: the file staged as data\Saved Games\EE-SIM load, then the single-player form's Load Game, the
    /// file selected in the load screen's list, Load.
    pub(super) fn load_from_menu(&self, session_cell: &crate::sim_world::WorldCell) {
        let load = self.opt().load_save.clone();
        let staged = self.save_path(LOAD_NAME);
        let _ = std::fs::remove_file(&staged);
        if !Self::copy_file(&load, &staged) {
            self.fail(&format!("--load-save: cannot copy {load} to {staged}"));
        }
        let button = session_cell.command(|sim_world| {
            self.game.control_with_event(ScreenId::SinglePlayer, MenuCommand::LoadGame.into(), sim_world)
        });
        if button < 0 {
            self.fail("--load-save: no Load Game button on the single-player form");
        }
        self.click(ScreenId::SinglePlayer, button as u32, session_cell);
        self.wait_form(ScreenId::LoadSave, 120.0);
        self.select_listed(
            EE_SIM_DRIVER_LIST_LOAD,
            LOAD_NAME,
            "the load screen to list the file",
            "the load selection to stick",
            "--load-save: the load screen went away",
        );
        let load_button = SaveLoadEvent::SavedGames(PickerEvent::Load);
        let button = session_cell
            .command(|sim_world| self.game.control_with_event(ScreenId::LoadSave, load_button.into(), sim_world));
        if button < 0 {
            self.fail("--load-save: no Load button on the load screen");
        }
        self.note(&format!("UI load {load}"));
        self.click(ScreenId::LoadSave, button as u32, session_cell);
    }

    /// --scenario: the file staged as data\Scenarios\EE-SIM scenario, the lobby's game type Scenario, the file
    /// selected on the Play Scenario screen, Load, Start.
    pub(super) fn scenario_from_lobby(&self, session_cell: &crate::sim_world::WorldCell) {
        let scenario = self.opt().scenario.clone();
        let staged = Self::game_path_to_native(&format!("data\\Scenarios\\{SCENARIO_NAME}{}", self.game.extension(1)));
        let _ = std::fs::remove_file(&staged);
        if !Self::copy_file(&scenario, &staged) {
            self.fail(&format!("--scenario: cannot copy {scenario} to {staged}"));
        }
        self.click(ScreenId::SinglePlayer, 1, session_cell);
        self.wait_form(ScreenId::RandomMap, 120.0);
        self.note("UI lobby (scenario)");
        self.wait_for("the lobby's game type box", 60.0, || {
            self.game.lobby_ready()
                && self.game.combo_lines(175).is_some_and(|(l, _)| l.len() > 2)
                && self.game.combo_lines(207).is_some_and(|(l, _)| !l.is_empty())
        });
        self.pick(175, 2, "--scenario: no game type box on the lobby", session_cell);
        self.wait_form(ScreenId::InGameLoad, 120.0);
        self.select_listed(
            EE_SIM_DRIVER_LIST_SCENARIO,
            SCENARIO_NAME,
            "the play scenario screen to list the file",
            "the scenario selection to stick",
            "--scenario: the play scenario screen went away",
        );
        self.note(&format!("UI load scenario {scenario}"));
        self.click(ScreenId::InGameLoad, LOAD_SCENARIO_BUTTON, session_cell);
        self.wait_form(ScreenId::RandomMap, 120.0);
        sleep_ms(3000); // the scenario's options and players through the local server
        self.click(ScreenId::RandomMap, 10, session_cell);
        self.note("UI start (scenario)");
    }

    fn click_screen_event(
        &self,
        screen: ScreenId,
        event: impl Into<MenuEvent>,
        what: &str,
        session_cell: &crate::sim_world::WorldCell,
    ) {
        let event = event.into();
        let mut button = -1;
        self.wait_for(what, 60.0, || {
            button = session_cell.command(|sim_world| self.game.control_with_event(screen, event, sim_world));
            button >= 0
        });
        self.click(screen, button as u32, session_cell);
    }

    /// --campaign NAME [--scenario-index K]: a shipped campaign's scenario through the campaign screens.
    pub(super) fn campaign_from_menu(&self, session_cell: &crate::sim_world::WorldCell) {
        let (name, index) = {
            let o = self.opt();
            (o.campaign.clone(), o.scenario_index)
        };
        if name == "learning" {
            self.click_screen_event(
                ScreenId::SinglePlayer,
                MenuCommand::Play(BuiltInCampaign::Tutorial),
                "the Learn to Play button",
                session_cell,
            );
        } else {
            self.click_screen_event(
                ScreenId::SinglePlayer,
                MenuCommand::CampaignPicker,
                "the Campaign button",
                session_cell,
            );
            self.wait_form(ScreenId::Campaign, 120.0);
            let campaign = match name.as_str() {
                "roman" => BuiltInCampaign::Roman,
                "pacific" => BuiltInCampaign::Pacific,
                _ => BuiltInCampaign::Asian,
            };
            self.click_screen_event(
                ScreenId::Campaign,
                MenuCommand::Play(campaign),
                "the campaign's button",
                session_cell,
            );
        }
        self.wait_form(ScreenId::CampaignScenario, 120.0);
        let mut count = 0;
        self.wait_for("the campaign's scenario list", 60.0, || {
            match self.game.list_lines(EE_SIM_DRIVER_LIST_CAMPAIGN) {
                Some((l, _)) => {
                    count = l.len();
                    count > 0
                }
                None => false,
            }
        });
        sleep_ms(1000);
        if index >= 0 {
            if index as usize >= count {
                self.fail(&format!("--scenario-index {index} outside the campaign's {count} scenarios"));
            }
            if !self.game.list_select(EE_SIM_DRIVER_LIST_CAMPAIGN, index as u32) {
                self.fail("--campaign: the scenario select form went away");
            }
            self.wait_for("the campaign scenario selection to stick", 20.0, || {
                self.game.list_lines(EE_SIM_DRIVER_LIST_CAMPAIGN).is_some_and(|(_, s)| s == index as u32)
            });
            sleep_ms(500);
        }
        let (selection, text) = match self.game.list_lines(EE_SIM_DRIVER_LIST_CAMPAIGN) {
            Some((l, s)) => (s, l.get(s as usize).cloned().unwrap_or_else(|| "?".into())),
            None => (u32::MAX, "?".into()),
        };
        self.note(&format!("UI campaign {name} scenario {selection} of {count}: {text}"));
        self.click_screen_event(
            ScreenId::CampaignScenario,
            CampaignEvent::Start,
            "the scenario select form's Start",
            session_cell,
        );
        self.wait_form(ScreenId::ScenarioIntro, 120.0);
        sleep_ms(1000);
        self.click_screen_event(ScreenId::ScenarioIntro, IntroEvent::Start, "the scenario intro's Start", session_cell);
        self.note("UI start (campaign scenario)");
    }

    /// --editor-script: Editors, Scenario Editor, the editor form over its default map, the script, the exit.
    pub(super) fn run_editor(&self, session_cell: &crate::sim_world::WorldCell) -> ! {
        let button = session_cell.command(|sim_world| {
            self.game.control_with_event(ScreenId::MainMenu, MenuCommand::GameTools.into(), sim_world)
        });
        if button < 0 {
            self.fail("--editor-script: no Editors button on the main menu");
        }
        self.click(ScreenId::MainMenu, button as u32, session_cell);
        self.wait_form(ScreenId::GameTools, 120.0);
        let button = session_cell.command(|sim_world| {
            self.game.control_with_event(ScreenId::GameTools, MenuCommand::ScenarioEditor.into(), sim_world)
        });
        if button < 0 {
            self.fail("--editor-script: no Scenario Editor button on the editors' menu");
        }
        self.click(ScreenId::GameTools, button as u32, session_cell);
        self.note("UI scenario editor");
        // the physics runs until the editor form is up (it enters once a communications tick has run), then stops
        let mut last = None;
        self.wait_for("the scenario editor", 600.0, || {
            let top = self.game.top_form();
            if top != last {
                self.note(&format!("UI form {}", top.map_or(0, ScreenId::number)));
            }
            last = top;
            let p = self.game.physics_seen(session_cell);
            if top == Some(ScreenId::Hud) && p.present && p.timer_running {
                self.game.set_run(true);
            }
            self.game.editor_up(session_cell)
        });
        self.game.set_run(false);
        sleep_ms(2000); // the editor's own posted work before the script's first step
        let (script, out) = {
            let o = self.opt();
            (o.editor_script.clone(), o.editor_out.clone())
        };
        let mut file = if out.is_empty() {
            None
        } else {
            match File::create(&out) {
                Ok(f) => Some(f),
                Err(_) => self.fail(&format!("--editor-out: cannot write {out}")),
            }
        };
        let mut steps = super::super::sed_run::EditorScript::default();
        let result = super::super::editor::run(&script, &mut |w| steps.step(w), &mut |bytes| match file.as_mut() {
            Some(f) => {
                let _ = f.write_all(bytes);
                let _ = f.flush();
            }
            None => self.game.write(1, bytes, true),
        });
        drop(file);
        if let Err((_, e)) = result {
            self.fail(&format!("--editor-script: {e}"));
        }
        self.note("EDITOR script done");
        lock(&self.run).outcome = "editor-script".into();
        self.quit(self.report_outcome(0))
    }
}
