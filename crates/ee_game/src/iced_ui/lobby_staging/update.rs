//! What a message does to the screen's state, and the actions it asks for.

use super::*;

impl LobbyStagingScreen {
    fn push_system_chat(&mut self, msg: impl Into<String>) {
        self.snapshot.chat.push(ChatEntry {
            sender: String::new(),
            text: msg.into(),
            is_system: true,
            is_team: false,
            whisper: None,
            emote: false,
        });
    }

    fn edit_chat(&mut self, value: String, team: bool) {
        let t = &self.snapshot.texts;
        let input = if team { &mut self.team_chat_input } else { &mut self.chat_input };
        input.edit_message(value, &t.whisper_commands, &t.reply_commands, self.snapshot.reply_target(), |name| {
            self.snapshot.named_peer(name).cloned()
        });
    }

    fn submit_chat(&mut self, team: bool) -> Vec<Action> {
        let t = &self.snapshot.texts;
        let input = if team { &mut self.team_chat_input } else { &mut self.chat_input };
        let Some(parsed) = parse_chat_commands(&input.value, &t.whisper_commands, &t.reply_commands, &t.clear_commands)
        else {
            return Vec::new();
        };
        let action = match parsed {
            ParsedChat::Whisper { target, text } => {
                let Some(peer) = self.snapshot.named_peer(&target) else { return Vec::new() };
                if !input.submit_whisper(peer) {
                    return Vec::new();
                }
                Action::SendWhisper { target: peer.clone(), text }
            }
            ParsedChat::Clear => {
                input.submit();
                self.snapshot.chat.retain(|entry| entry.is_team != team);
                Action::ClearChat { team }
            }
            ParsedChat::Reply(text) => {
                let Some(target) = input.reply(&t.whisper_commands, self.snapshot.reply_target(), &text) else {
                    return Vec::new();
                };
                Action::SendWhisper { target, text }
            }
            ParsedChat::Room(line) if line.starts_with('/') => {
                input.submit();
                Action::ChatCommand { line, team }
            }
            ParsedChat::Room(text) => {
                input.submit();
                let sender = self.snapshot.local_player_name.clone();
                self.snapshot.chat.push(ChatEntry {
                    sender,
                    text: text.clone(),
                    is_system: false,
                    is_team: team,
                    whisper: None,
                    emote: false,
                });
                if team {
                    Action::SendTeamChat(text)
                } else {
                    Action::SendChat(text)
                }
            }
        };
        vec![action]
    }

    pub(super) fn can_edit_slot(&self, slot_idx: usize) -> bool {
        let Some(slot) = self.snapshot.slots.get(slot_idx) else { return false };
        slot.is_playing() && (self.snapshot.is_host || slot.kind.is_local())
    }

    /// Assigns `target_color` to `slot_idx`, swapping with any other active slot holding that color
    /// so all active slots maintain distinct colors.
    fn assign_unique_color(&mut self, slot_idx: usize, target_color: u8) -> Vec<Action> {
        let color = target_color % self.snapshot.color_count();
        let old_color = self.snapshot.slots[slot_idx].color_idx;
        if old_color == color {
            return Vec::new();
        }
        let conflict = self
            .snapshot
            .slots
            .iter()
            .enumerate()
            .find(|(i, s)| *i != slot_idx && s.is_playing() && s.color_idx == color)
            .map(|(i, _)| i);

        if conflict.is_some() && !self.snapshot.is_host {
            return Vec::new();
        }
        self.snapshot.slots[slot_idx].color_idx = color;
        // The room swaps both colours in one patch. Preview both here without
        // sending a second edit that could clear readiness again.
        if let Some(other) = conflict {
            self.snapshot.slots[other].color_idx = old_color;
        }
        vec![Action::SetSlotColor { slot: slot_idx, color_idx: color }]
    }

    /// Picks the next color for `slot_idx`, preferring an unused color and swapping if all are taken.
    fn next_unique_color(&self, slot_idx: usize) -> u8 {
        let n = self.snapshot.color_count();
        let current = self.snapshot.slots[slot_idx].color_idx % n;
        for step in 1..n {
            let candidate = ((u16::from(current) + u16::from(step)) % u16::from(n)) as u8;
            let taken = self
                .snapshot
                .slots
                .iter()
                .enumerate()
                .any(|(i, s)| i != slot_idx && s.is_playing() && s.color_idx == candidate);
            if !taken {
                return candidate;
            }
        }
        ((u16::from(current) + 1) % u16::from(n)) as u8
    }

    /// Ensures a newly activated AI slot has a distinct color from existing active slots.
    fn ensure_distinct_color_for(&mut self, slot_idx: usize) {
        let color = self.snapshot.slots[slot_idx].color_idx;
        let taken = self
            .snapshot
            .slots
            .iter()
            .enumerate()
            .any(|(i, s)| i != slot_idx && s.is_playing() && s.color_idx == color);
        if taken {
            self.snapshot.slots[slot_idx].color_idx = self.next_unique_color(slot_idx);
        }
    }

    /// A host-only setting changed to `idx` of a list of `len` entries: `apply` runs;
    /// nothing for a client or an index past the list.
    fn set_option(&mut self, idx: usize, len: usize, apply: impl FnOnce(&mut GameSettings) -> Action) -> Vec<Action> {
        if !self.snapshot.is_host || idx >= len {
            return Vec::new();
        }
        vec![apply(&mut self.snapshot.settings)]
    }

    /// Processes a widget [`Message`], mutating local UI state and returning any [`Action`]s.
    pub fn update(&mut self, msg: Message) -> Vec<Action> {
        let texts = &self.snapshot.texts;
        let (sizes, epochs, resources, variants, difficulties, speeds, map_types) = (
            texts.map_sizes.len(),
            texts.epochs.len(),
            texts.resources.len(),
            texts.variants.len(),
            texts.difficulties.len(),
            texts.speeds.len(),
            self.snapshot.map_types.len(),
        );
        match msg {
            Message::PlayerPage(page) => {
                if page < self.snapshot.paged_rows().div_ceil(PLAYER_ROWS) {
                    self.player_page = page;
                }
                Vec::new()
            }
            Message::CycleSlotKind(idx) => {
                if !self.snapshot.is_host {
                    return Vec::new();
                }
                let Some(slot) = self.snapshot.slots.get(idx) else { return Vec::new() };
                if slot.kind.is_human() {
                    return Vec::new();
                }
                let next = self.snapshot.next_slot_kind(&slot.kind);
                self.update(Message::SetSlotKind(idx, next))
            }
            Message::SetSlotKind(idx, kind) => {
                if !self.snapshot.is_host {
                    return Vec::new();
                }
                let Some(slot) = self.snapshot.slots.get(idx) else { return Vec::new() };
                if slot.kind.is_host() || slot.kind == kind {
                    return Vec::new();
                }
                let activating = matches!(kind, SlotKind::Computer(_)) && !matches!(slot.kind, SlotKind::Computer(_));
                self.snapshot.slots[idx].kind = kind.clone();
                if activating {
                    self.ensure_distinct_color_for(idx);
                }
                if !kind.is_human() {
                    self.snapshot.slots[idx].ready = false;
                    self.snapshot.slots[idx].observing = false;
                }
                vec![Action::SetSlotKind { slot: idx, kind }]
            }
            Message::CycleSlotTeam(idx) => {
                if !self.can_edit_slot(idx) {
                    return Vec::new();
                }
                if self.snapshot.settings.lock_teams && !self.snapshot.is_host {
                    return Vec::new();
                }
                let next = self.snapshot.slots[idx].team.next();
                self.update(Message::SetSlotTeam(idx, next))
            }
            Message::SetSlotTeam(idx, team) => {
                if !self.can_edit_slot(idx) {
                    return Vec::new();
                }
                if self.snapshot.settings.lock_teams && !self.snapshot.is_host {
                    return Vec::new();
                }
                self.snapshot.slots[idx].team = team;
                vec![Action::SetSlotTeam { slot: idx, team }]
            }
            Message::CycleSlotColor(idx) => {
                if !self.can_edit_slot(idx) {
                    return Vec::new();
                }
                let next = self.next_unique_color(idx);
                self.assign_unique_color(idx, next)
            }
            Message::SetSlotColor(idx, color_idx) => {
                if !self.can_edit_slot(idx) {
                    return Vec::new();
                }
                self.assign_unique_color(idx, color_idx)
            }
            Message::CycleSlotCitizens(idx) => {
                if !self.snapshot.is_host || self.snapshot.settings.game_mode != GameMode::RandomMap {
                    return Vec::new();
                }
                let Some(slot) = self.snapshot.slots.get(idx) else { return Vec::new() };
                if !slot.is_playing() {
                    return Vec::new();
                }
                let vals = &self.assets.skin.layout.staging.citizen_values;
                let cur = slot.citizens.clamp(1, 20);
                let next = vals
                    .iter()
                    .position(|&v| v == cur)
                    .map(|p| vals[(p + 1) % vals.len()])
                    .unwrap_or_else(|| if cur >= 20 { 1 } else { cur + 1 });
                self.update(Message::SetSlotCitizens(idx, next))
            }
            Message::SetSlotCitizens(idx, citizens) => {
                if !self.snapshot.is_host || self.snapshot.settings.game_mode != GameMode::RandomMap {
                    return Vec::new();
                }
                let Some(slot) = self.snapshot.slots.get_mut(idx) else { return Vec::new() };
                if !slot.is_playing() {
                    return Vec::new();
                }
                let clamped = citizens.clamp(1, 20);
                if slot.citizens == clamped {
                    return Vec::new();
                }
                slot.citizens = clamped;
                vec![Action::SetSlotCitizens { slot: idx, citizens: clamped }]
            }
            Message::ToggleObserve(idx) => {
                let Some(slot) = self.snapshot.slots.get_mut(idx) else { return Vec::new() };
                if !slot.kind.is_local() {
                    return Vec::new();
                }
                slot.observing = !slot.observing;
                vec![Action::SetObserving { slot: idx, observing: slot.observing }]
            }
            Message::SelectUser(target) => {
                self.selected_user = self.snapshot.roster().find(|peer| *peer == target);
                Vec::new()
            }
            Message::KickSelected(target) => {
                if self.kick_target() != Some(&target) {
                    return Vec::new();
                }
                self.remove_human_player(target.id.0, false)
            }
            Message::KickPlayer(player_id) => self.remove_human_player(player_id, false),
            Message::BanPlayer(player_id) => self.remove_human_player(player_id, true),
            Message::CycleObserverKind(idx) => {
                if !self.snapshot.is_host {
                    return Vec::new();
                }
                let Some(obs) = self.snapshot.observers.get(idx) else { return Vec::new() };
                if matches!(obs.kind, ObserverKind::Human { .. }) {
                    return Vec::new();
                }
                let next = obs.kind.next_non_human();
                self.update(Message::SetObserverKind(idx, next))
            }
            Message::SetObserverKind(idx, kind) => {
                if !self.snapshot.is_host {
                    return Vec::new();
                }
                let Some(obs) = self.snapshot.observers.get_mut(idx) else { return Vec::new() };
                if matches!(obs.kind, ObserverKind::Human { .. }) || obs.kind == kind {
                    return Vec::new();
                }
                obs.kind = kind.clone();
                vec![Action::SetObserverKind { slot: idx, kind }]
            }
            Message::GameModeSelected(idx) => {
                if !self.snapshot.is_host || idx >= self.snapshot.texts.game_types.len() {
                    return Vec::new();
                }
                let mode = GameMode::from_index(idx);
                if self.snapshot.settings.game_mode == mode {
                    return Vec::new();
                }
                self.snapshot.settings.game_mode = mode;
                if mode == GameMode::RandomMap {
                    self.snapshot.settings.selected_file = None;
                    self.snapshot.file_transfer = None;
                }
                vec![Action::SetGameMode(mode)]
            }
            Message::MapTypeSelected(idx) => self.set_option(idx, map_types, |s| {
                s.map_type_idx = idx;
                Action::SetMapType(idx)
            }),
            Message::MapSizeSelected(idx) => self.set_option(idx, sizes, |s| {
                s.map_size_idx = idx;
                Action::SetMapSize(idx)
            }),
            Message::StartEpochSelected(idx) => self.set_option(idx, epochs, |s| {
                s.starting_epoch_idx = idx;
                s.ending_epoch_idx = s.ending_epoch_idx.max(idx);
                Action::SetEpochRange { start: idx, end: s.ending_epoch_idx }
            }),
            Message::EndEpochSelected(idx) => self.set_option(idx, epochs, |s| {
                s.ending_epoch_idx = idx;
                s.starting_epoch_idx = s.starting_epoch_idx.min(idx);
                Action::SetEpochRange { start: s.starting_epoch_idx, end: idx }
            }),
            Message::ResourcesSelected(idx) => self.set_option(idx, resources, |s| {
                s.resources_idx = idx;
                Action::SetResources(idx)
            }),
            Message::VariantSelected(idx) => self.set_option(idx, variants, |s| {
                s.variant_idx = idx;
                Action::SetVariant(idx)
            }),
            Message::DifficultySelected(idx) => self.set_option(idx, difficulties, |s| {
                s.difficulty_idx = idx;
                Action::SetDifficulty(idx)
            }),
            Message::GameSpeedSelected(idx) => self.set_option(idx, speeds, |s| {
                s.game_speed_idx = idx;
                Action::SetGameSpeed(idx)
            }),
            Message::UnitLimitSelected(idx) => self.set_option(idx, UNIT_LIMIT_COUNT, |s| {
                let limit = unit_limit_from_index(idx);
                s.unit_limit = limit;
                Action::SetUnitLimit(limit)
            }),
            Message::WondersSelected(idx) => self.set_option(idx, WONDERS_COUNT, |s| {
                s.wonders_idx = idx;
                Action::SetWonders(idx)
            }),
            Message::ToggleRevealMap => self.toggle_flag("reveal_map", |s| &mut s.reveal_map),
            Message::ToggleLockTeams => self.toggle_flag("lock_teams", |s| &mut s.lock_teams),
            Message::ToggleLockSpeed => self.toggle_flag("lock_speed", |s| &mut s.lock_speed),
            Message::ToggleLockDifficulty => self.toggle_flag("lock_difficulty", |s| &mut s.lock_difficulty),
            Message::ToggleCustomCivs => self.toggle_flag("custom_civs_allowed", |s| &mut s.custom_civs_allowed),
            Message::ToggleVictory => self.toggle_flag("victory_allowed", |s| &mut s.victory_allowed),
            Message::UpdateTransferProgress { player_id, percent, status } => {
                if let Some(ft) = self.snapshot.file_transfer.as_mut() {
                    if let Some(p) = ft.players.iter_mut().find(|p| p.player_id == player_id) {
                        p.percent = percent.min(100);
                        p.status = status;
                    }
                }
                Vec::new()
            }
            Message::RecallChat(direction) => {
                self.chat_input.recall(direction);
                Vec::new()
            }
            Message::ChatInputChanged(text) => {
                self.edit_chat(text, false);
                Vec::new()
            }
            Message::SendChat => self.submit_chat(false),
            Message::RecallTeamChat(direction) => {
                self.team_chat_input.recall(direction);
                Vec::new()
            }
            Message::TeamChatInputChanged(text) => {
                self.edit_chat(text, true);
                Vec::new()
            }
            Message::SendTeamChat => self.submit_chat(true),
            Message::AnswerJoin { key, accept } => {
                if !self.snapshot.internet || !self.snapshot.is_host {
                    return Vec::new();
                }
                let Some(index) = self.snapshot.join_requests.iter().position(|r| r.key == key) else {
                    return Vec::new();
                };
                self.snapshot.join_requests.remove(index);
                vec![Action::AnswerJoin { key, accept }]
            }
            Message::Browse(page) => {
                if (page == StagingBrowser::Internet) != self.snapshot.internet
                    || page == StagingBrowser::Lan(LanTab::Game)
                {
                    return vec![];
                }
                vec![Action::Browse(page)]
            }
            Message::SelectTab(tab) => {
                if self.snapshot.active_tab == tab {
                    return Vec::new();
                }
                self.snapshot.active_tab = tab;
                vec![Action::SelectTab(tab)]
            }
            Message::ToggleReady => {
                if !self.snapshot.local_can_ready() {
                    return Vec::new();
                }
                let next = !self.snapshot.local_is_ready();
                let mut changed = false;
                for slot in &mut self.snapshot.slots {
                    if slot.kind.is_local() {
                        slot.ready = next;
                        changed = true;
                        break;
                    }
                }
                if !changed {
                    for obs in &mut self.snapshot.observers {
                        if let ObserverKind::Human { is_local: true, ready, .. } = &mut obs.kind {
                            *ready = next;
                            changed = true;
                            break;
                        }
                    }
                }
                if !changed {
                    return Vec::new();
                }
                vec![Action::SetReady(next)]
            }
            Message::LaunchGame => {
                if !self.snapshot.can_launch() {
                    return Vec::new();
                }
                vec![Action::LaunchGame]
            }
            Message::LeaveGame => vec![Action::LeaveGame],
            Message::Logout => vec![Action::Logout],
        }
    }

    fn toggle_flag(&mut self, name: &'static str, field: impl FnOnce(&mut GameSettings) -> &mut bool) -> Vec<Action> {
        if !self.snapshot.is_host {
            return Vec::new();
        }
        let flag = field(&mut self.snapshot.settings);
        *flag = !*flag;
        vec![Action::SetFlag { name, value: *flag }]
    }

    /// The host removes player `player_id` (a kick, or a ban): its slot opens, its transfer goes, and the chat says
    /// so in the lobby's words (`ChatCtrl.PlayerKicked` / `.PlayerBanned`).
    fn remove_human_player(&mut self, player_id: u16, ban: bool) -> Vec<Action> {
        if !self.snapshot.is_host || player_id == self.snapshot.local_player_id {
            return Vec::new();
        }
        let mut removed = None;
        for slot in &mut self.snapshot.slots {
            if let SlotKind::Human { player_id: pid, name, is_host: false, .. } = &slot.kind {
                if *pid == player_id {
                    removed = Some(name.clone());
                    slot.kind = SlotKind::Open;
                    slot.observing = false;
                    slot.ready = false;
                    break;
                }
            }
        }
        if removed.is_none() {
            for obs in &mut self.snapshot.observers {
                if let ObserverKind::Human { player_id: pid, name, .. } = &obs.kind {
                    if *pid == player_id {
                        removed = Some(name.clone());
                        obs.kind = ObserverKind::Open;
                        break;
                    }
                }
            }
        }
        let Some(name) = removed else { return Vec::new() };
        if self.selected_user.as_ref().is_some_and(|peer| peer.id.0 == player_id) {
            self.selected_user = None;
        }
        if let Some(ft) = self.snapshot.file_transfer.as_mut() {
            ft.players.retain(|p| p.player_id != player_id);
        }
        let markup = if ban { &self.snapshot.texts.player_banned } else { &self.snapshot.texts.player_kicked };
        let line = chat_text(markup, &name);
        self.push_system_chat(line);
        vec![Action::KickPlayer { player_id, ban }]
    }
}
