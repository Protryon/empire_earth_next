//! A player's row: shown, hidden, filled from the game and copied to the others.

use super::*;

impl Row {
    /// `Hide`: every control hidden.
    pub(super) fn hide(&self, model: &SharedEditorModel) {
        {
            let mut state = model.edit();
            state.player_resources[self.player.index()].shown = false;
            state.player_epochs[self.player.index()].shown = false;
            state.player_engines[self.player.index()].shown = false;
            state.player_civs[self.player.index()].shown = false;
            state.player_identities[self.player.index()].title_shown = false;
            state.player_identities[self.player.index()].name_shown = false;
            let flags = &mut state.player_checks[self.player.index()];
            flags.show_cpu = false;
            flags.show_los = false;
            flags.show_ai = false;
        }
    }

    /// `Show`: the controls of a page (epochs, colour, resource caps; civilization, name, shared LOS and computer
    /// players' CPU-only; computer players' AI settings).
    pub(super) fn show<H: PlayersHost + ?Sized>(
        &self,
        h: &mut H,
        page: PlayerPage,
        model: &SharedEditorModel,
        sim_world: &mut ee_sim::World,
    ) {
        let player = self.player;
        let one_player = player.index() > 0;
        let exists = one_player && h.player_exists(player, sim_world);
        self.hide(model);
        if one_player {
            let identity = &mut model.edit().player_identities[self.player.index()];
            identity.title_shown = matches!(page, PlayerPage::Resources | PlayerPage::Players | PlayerPage::Ai);
            identity.name_shown = page == PlayerPage::Players;
        }
        match page {
            PlayerPage::Resources => {
                let mut state = model.edit();
                state.player_resources[self.player.index()].shown = true;
                state.player_epochs[self.player.index()].shown = true;
            }
            PlayerPage::Players => {
                model.edit().player_civs[self.player.index()].shown = true;
                if !exists {
                    return;
                }
                model.edit().player_checks[self.player.index()].show_los = true;
                if !h.is_computer(player, sim_world) {
                    return;
                }
                model.edit().player_checks[self.player.index()].show_cpu = true;
                model.edit().player_engines[self.player.index()].shown = true;
            }
            PlayerPage::Ai => {
                if exists && !h.is_computer(player, sim_world) {
                    return;
                }
                model.edit().player_checks[self.player.index()].show_ai = true;
            }
            _ => {}
        }
    }

    /// `CopyFrom`: another row's settings into this row's shown controls.
    pub(super) fn copy_from(&self, from: &Row, model: &SharedEditorModel) {
        {
            let mut state = model.edit();
            if state.player_civs[self.player.index()].shown {
                let source = &state.player_civs[from.player.index()];
                if source.to_save().is_some() {
                    let index = source.index() as u32;
                    state.player_civs[self.player.index()].select(index);
                }
            }
            if self.player.index() != 0 && from.player.index() != 0 {
                state.player_identities[self.player.index()].name =
                    state.player_identities[from.player.index()].name.clone();
                if state.player_identities[self.player.index()].title_shown {
                    state.player_identities[self.player.index()].color =
                        state.player_identities[from.player.index()].color;
                }
                if state.player_engines[self.player.index()].shown {
                    if let Some(choice) = state.player_engines[from.player.index()].to_save() {
                        state.player_engines[self.player.index()].select(choice);
                    }
                }
            }
            let source_epochs = state.player_epochs[from.player.index()];
            state.player_epochs[self.player.index()].copy_shown(source_epochs);
            if state.player_resources[self.player.index()].shown {
                state.player_resources[self.player.index()].caps =
                    state.player_resources[from.player.index()].caps.clone();
            }
            let rows = &mut state.player_checks;
            let source = rows[from.player.index()];
            let target = &mut rows[self.player.index()];
            if from.player.index() != 0 && target.show_cpu {
                target.cpu_only = source.cpu_only;
            }
            if from.player.index() != 0 && target.show_los {
                target.shared_los = source.shared_los;
            }
            if target.show_ai {
                target.ai = source.ai;
                target.citizens.set(source.citizens.value);
            }
        }
    }

    /// `Load`: the civilizations; for a player its caps, colour, flags, epochs, name, civilization and AI.
    pub(super) fn load<H: PlayersHost + ?Sized>(
        &self,
        h: &mut H,
        model: &SharedEditorModel,
        sim_world: &mut ee_sim::World,
    ) {
        let player = self.player;
        if player.index() == 0 {
            return;
        }
        let caps = h.resource_caps(player, sim_world).map(|cap| PlayerResource::text(&(cap as u32).to_string()));
        model.edit().player_resources[self.player.index()].caps = caps;
        let color = h.option_color(player, sim_world);
        model.edit().player_identities[self.player.index()].set_color(color as i32);
        let cpu = h.option_cpu_only(player, sim_world);
        model.edit().player_checks[self.player.index()].cpu_only = cpu;
        let los = h.shared_los(player, sim_world);
        model.edit().player_checks[self.player.index()].shared_los = los;
        let start = h.current_epoch(player, sim_world);
        let end = h.end_epoch(player, sim_world);
        model.edit().player_epochs[self.player.index()].load(start, end);
        let name = h.player_name(player, sim_world);
        model.edit().player_identities[self.player.index()].edit(&name);
        let count = h.engine_count();
        let engine = h.option_engine(player, sim_world);
        model.edit().player_engines[self.player.index()].load(engine, count);
        if !h.is_computer(player, sim_world) {
            return;
        }
        let flags = h.ai_flags(player, sim_world);
        model.edit().player_checks[self.player.index()].ai = flags;
        let citizens = h.citizens(player, sim_world);
        // (long)(percentage * 100 + 0.0001): two f32 operations, truncated
        model.edit().player_checks[self.player.index()].citizens.set((citizens * 100.0f32 + 0.0001f32) as i32);
    }
}
