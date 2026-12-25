//! The tab as a whole: its options and players loaded, shown, stored and applied.

use super::*;

impl Players {
    /// `Load`: the players' names and pairs' stances (enemies if either side is), the options.
    pub(super) fn load_options<H: PlayersHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        let model = &self.model;
        let n = h.num_players(sim_world).min(17);
        let mut pairs = [PairStance::default(); PAIRS];
        let mut names = core::array::from_fn(|_| String::new());
        for player in players(1..n) {
            let i = u32::from(player.raw());
            if i + 1 < n {
                names[player.index() - 1] = h.diplomacy_name(player, sim_world);
            }
            for other in players(i + 1..n) {
                let enemies = h.is_enemy(player, other, sim_world) | h.is_enemy(other, player, sim_world);
                pairs[PlayerPair::of(player, other).index()] = PairStance { allies: !enemies, drawn: true };
            }
        }
        {
            let mut model = model.edit();
            model.diplomacy.pairs = pairs;
            model.diplomacy.names = std::sync::Arc::new(names);
        }
        let population = h.population_limit(sim_world);
        let wonders = h.wonders_to_win(sim_world);
        let checks = Rule::ALL.map(|rule| h.rule(rule, sim_world));
        let mut guard = model.edit();
        let options = &mut guard.game_options;
        options.population.set(population);
        options.wonders.set(wonders);
        options.checks = checks;
        drop(guard);
        h.tell_mods(ee_data::mod_events::ViewEvent::EditorGamePageLoaded, sim_world);
    }

    /// `Save`: each existing pair's stance both ways; with a player 0, the options to the world (most also to its
    /// game options).
    pub(super) fn save_options<H: PlayersHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        let (grid, options) = {
            let model = self.model.edit();
            (model.diplomacy.clone(), model.game_options)
        };
        for player in players(1..17) {
            if !h.player_exists(player, sim_world) {
                continue;
            }
            for other in players(u32::from(player.raw()) + 1..17) {
                if !h.player_exists(other, sim_world) {
                    continue;
                }
                let enemy = !grid.stance(PlayerPair::of(player, other)).allies;
                h.set_enemy(player, other, enemy, sim_world);
                h.set_enemy(other, player, enemy, sim_world);
            }
        }
        if !h.player_exists(GAIA, sim_world) {
            return;
        }
        let limit = options.population.value;
        h.set_population_limit(limit, sim_world);
        h.set_option_unit_limit(limit, sim_world);
        let wonders = options.wonders.value;
        h.set_wonders_to_win(wonders, sim_world);
        h.set_option_wonders(wonders, sim_world);
        for (rule, on) in Rule::ALL.into_iter().zip(options.checks) {
            h.set_rule(rule, on, sim_world);
            if rule.is_game_option() {
                h.set_option_rule(rule, on, sim_world);
            }
        }
        h.tell_mods(ee_data::mod_events::ViewEvent::EditorGamePageSaved, sim_world);
    }

    /// `SetPlayerCount`: rows 1..count shown on the page and the rest hidden, the player combo refilled (Human,
    /// Player 2, ...), the diplomacy grid, and the world's player count posted as count + 1.
    pub fn set_player_count<H: PlayersHost + ?Sized>(&self, h: &mut H, count: u32, sim_world: &mut ee_sim::World) {
        let page = self.model.edit().player_page;
        for i in 1..=count.min(16) {
            self.rows[i as usize].show(h, page, &self.model, sim_world);
        }
        self.model.edit().player_selector.reset(count);
        h.player_changed(sim_world);
        for i in count.wrapping_add(1)..=16 {
            self.rows[i as usize].hide(&self.model);
        }
        h.post_player_count(count.wrapping_add(1), sim_world);
    }

    /// The rows 0..=count shown on a page, the rest hidden.
    fn show_rows<H: PlayersHost + ?Sized>(
        &self,
        h: &mut H,
        page: PlayerPage,
        count: u32,
        sim_world: &mut ee_sim::World,
    ) {
        let mut i = 0u32;
        loop {
            self.rows[i as usize].show(h, page, &self.model, sim_world);
            i += 1;
            if i > count || i > 16 {
                break;
            }
        }
        for i in count.wrapping_add(1)..=16 {
            self.rows[i as usize].hide(&self.model);
        }
    }

    /// Refresh the first page, the player limit and the current number of active
    /// players, the tech type lists.
    pub fn refresh<H: PlayersHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        self.model.edit().player_headings.page = PlayerPage::Resources;
        let limit = h.num_players(sim_world).saturating_sub(1).clamp(2, 16);
        let max = h.max_players(sim_world);
        let count = max.saturating_sub(1).clamp(2, limit);
        self.model.edit().player_counts = PlayerCounts { limit, selected: (count > 2).then_some((count - 2) as usize) };
        self.show_rows(h, PlayerPage::Resources, 2, sim_world);
        self.set_player_count(h, count, sim_world);
        self.build_tech_type_lists(h, sim_world);
    }

    /// `Load`: refreshed, every player's row and the game options page loaded from the world.
    pub fn load<H: PlayersHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        self.refresh(h, sim_world);
        let n = h.num_players(sim_world);
        let catalog = h.civilizations(
            #[cfg(not(test))]
            self.owner,
            sim_world,
        );
        for player in players(0..n) {
            let file = if player == GAIA { Vec::new() } else { h.civilization(player, sim_world) };
            self.model.edit().player_civs[player.index()].load(catalog.clone(), &file);
            self.rows[player.index()].load(h, &self.model, sim_world);
        }
        self.load_options(h, sim_world);
    }

    /// Reenter on the resources page, even when the previous visit ended on another page.
    pub fn enter<H: PlayersHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        self.select_page(h, PlayerPage::Resources, sim_world);
        self.model.edit().player_selector.origin = [5, 74];
    }

    /// Hide the player selector and store edits before leaving the tab.
    pub fn leave<H: PlayersHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        self.model.edit().player_selector.visible = false;
        self.store(h, sim_world);
    }

    pub(crate) fn choose_count<H: PlayersHost + ?Sized>(&self, h: &mut H, count: u32, sim_world: &mut ee_sim::World) {
        {
            let mut model = self.model.edit();
            if !(2..=model.player_counts.limit).contains(&count) {
                return;
            }
            model.player_counts.selected = Some((count - 2) as usize);
        }
        self.set_player_count(h, count, sim_world);
    }

    /// Current player count, excluding Gaia.
    pub fn player_count(&self) -> u32 {
        self.model.edit().player_counts.count()
    }

    /// `MarkPlayerChanged`: changed, and needing a full tech tree reload when `refresh`.
    pub fn mark_changed(&self, player: PlayerId, refresh: bool) {
        let pending = &mut self.model.edit().player_updates.reloads[player.index()];
        *pending = Some(refresh || pending.unwrap_or_default());
    }

    /// `Store`: the rows' epochs saved, all settings applied, each changed player's tech tree reloaded by the
    /// load thread, the mini-map redrawn after a colour change.
    pub fn store<H: PlayersHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        let count = self.player_count() + 1;
        for player in players(1..count) {
            self.save_row(h, player, sim_world);
        }
        self.apply_player_settings(h, sim_world);
        // A callback can mark another change while the work is being posted.
        // Take only this batch and never keep the model lock while calling the host.
        let updates = std::mem::take(&mut self.model.edit().player_updates);
        for player in players(0..17) {
            if let Some(full) = updates.reloads[player.index()] {
                h.reload_tech_tree(player, full, sim_world);
            }
        }
        if updates.redraw_minimap {
            h.redraw_minimap(sim_world);
        }
    }

    /// `EESEPlayerRow::Save`: row `player`'s epochs to its tech tree, the player marked changed if the start moved.
    pub(super) fn save_row<H: PlayersHost + ?Sized>(&self, h: &mut H, player: PlayerId, sim_world: &mut ee_sim::World) {
        let range = self.model.edit().player_epochs[player.index()];
        let (start, end) = (range.start, range.end);
        if start != h.current_epoch(player, sim_world) {
            self.mark_changed(player, true);
        }
        h.set_epochs(player, start..=end, sim_world);
    }

    /// `EESEPlayerRow::ApplySettings`: row `player` to its player.
    pub(super) fn apply_row<H: PlayersHost + ?Sized>(
        &self,
        h: &mut H,
        player: PlayerId,
        sim_world: &mut ee_sim::World,
    ) {
        let row = &self.rows[player.index()];
        let caps = self.model.edit().player_resources[row.player.index()]
            .caps
            .each_ref()
            .map(|text| crate::hud::hud_direct::atoi(text.as_bytes()));
        h.set_resource_caps(player, caps, sim_world);
        let color = self.model.edit().player_identities[row.player.index()].color;
        if h.apply_color(player, color, sim_world) {
            self.model.edit().player_updates.redraw_minimap = true;
        }
        h.set_option_color(player, color, sim_world);
        let flags = self.model.edit().player_checks[row.player.index()];
        h.set_option_cpu_only(player, flags.cpu_only, sim_world);
        let engine = self.model.edit().player_engines[row.player.index()].to_save();
        if let Some(engine) = engine {
            h.set_option_engine(player, engine, sim_world);
        }
        let name = self.model.edit().player_identities[row.player.index()].name.clone();
        h.set_player_name(player, &name, sim_world);
        h.set_shared_los(player, flags.shared_los, sim_world);
        let civ = self.model.edit().player_civs[row.player.index()].clone();
        let changed = h.apply_civilization(player, civ.to_save(), sim_world);
        if h.is_computer(player, sim_world) {
            h.set_ai_flags(player, flags.ai, sim_world);
            h.set_citizens(player, flags.citizens.value, sim_world);
            if let Some(engine) = engine {
                h.apply_engine(player, engine, sim_world);
            }
        }
        if changed {
            if let Some(id) = h.player_id(player, sim_world) {
                self.mark_changed(id, false);
            }
        }
    }

    /// `CopyFirstPlayerToAll`: the all-players row into every player's row.
    pub fn copy_first_to_all<H: PlayersHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        let n = h.num_players(sim_world);
        for i in 1..n.min(17) {
            self.rows[i as usize].copy_from(&self.rows[0], &self.model);
        }
    }

    /// `ApplyPlayerSettings`: every existing player's row and the game options page to the world, the mini-map
    /// recoloured.
    pub fn apply_player_settings<H: PlayersHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        let n = h.num_players(sim_world);
        for player in players(1..n) {
            if h.player_exists(player, sim_world) {
                self.apply_row(h, player, sim_world);
            }
        }
        self.save_options(h, sim_world);
        h.recolor_minimap(sim_world);
    }

    /// `BuildTechTypeLists`: the tech tree sorted into the four lists, the tech lists refilled.
    pub fn build_tech_type_lists<H: PlayersHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        h.collect_technologies(sim_world);
        self.fill_tech_lists(h, sim_world);
    }

    /// `FillTechLists`: both tech lists for the chosen player and the checked unit type (units, buildings, heroes,
    /// else technologies).
    pub fn fill_tech_lists<H: PlayersHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        self.update_lists(h, false, sim_world);
    }

    pub fn rebuild_tech_lists<H: PlayersHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        self.update_lists(h, true, sim_world);
    }

    fn update_lists<H: PlayersHost + ?Sized>(&self, h: &mut H, rebuild: bool, sim_world: &mut ee_sim::World) {
        let request = {
            let model = self.model.edit();
            tech::Request {
                #[cfg(not(test))]
                owner: self.owner,
                filter: model.tech_filter,
                player: model.player_selector.player(),
                by_epoch: model.display_epochs,
                rebuild: rebuild.then(|| model.tech_lists.clone()),
            }
        };
        let lists = h.technology_lists(request, sim_world);
        self.model.edit().tech_lists = lists;
    }

    /// Keep the last player headings and rows while Tech or Options is visible.
    pub fn select_page<H: PlayersHost + ?Sized>(&self, h: &mut H, page: PlayerPage, sim_world: &mut ee_sim::World) {
        let count = {
            let mut model = self.model.edit();
            if model.player_page == page {
                return;
            }
            model.player_page = page;
            model.player_selector.visible = page == PlayerPage::Tech;
            if matches!(page, PlayerPage::Tech | PlayerPage::Options) {
                return;
            }
            model.player_headings.page = page;
            model.player_counts.count()
        };
        self.show_rows(h, page, count, sim_world);
    }
}
