//! What the screen shows, read from the lobby on the UI thread, and whether the game can start.

use super::*;

/// Immutable snapshot of the staging room read on the UI thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub texts: Texts,
    pub map_types: Vec<String>,
    pub colors: Vec<[u8; 3]>,
    pub local_player_id: u16,
    pub local_player_name: String,
    pub is_host: bool,
    pub slots: Vec<PlayerSlot>,
    /// port: the AIs the host's slot menu offers ([`LobbyStagingHost::computer_ais`])
    pub computer_ais: Vec<ComputerAi>,
    pub observers: Vec<ObserverSlot>,
    pub settings: GameSettings,
    pub file_transfer: Option<FileTransferState>,
    pub chat: Vec<ChatEntry>,
    pub status_banner: String,
    pub active_tab: StagingTab,
    pub internet: bool,
    pub chat_peers: Vec<WhisperTarget>,
    pub join_requests: Vec<JoinRequest>,
}

impl Default for Snapshot {
    fn default() -> Self {
        Snapshot {
            texts: Texts::default(),
            map_types: Vec::new(),
            colors: Vec::new(),
            local_player_id: 1,
            local_player_name: String::new(),
            is_host: true,
            slots: (0..MAX_PLAYER_SLOTS as u8).map(PlayerSlot::open).collect(),
            computer_ais: Vec::new(),
            observers: Vec::new(),
            settings: GameSettings::default(),
            file_transfer: None,
            chat: Vec::new(),
            status_banner: String::new(),
            active_tab: StagingTab::GameOptions,
            internet: false,
            chat_peers: Vec::new(),
            join_requests: Vec::new(),
        }
    }
}

/// The `idx`th entry of `list` (empty past its end).
pub(super) fn entry(list: &[String], idx: usize) -> &str {
    list.get(idx).map_or("", String::as_str)
}

impl Snapshot {
    pub(super) fn paged_rows(&self) -> usize {
        let observers = if self.observers.len() > INLINE_OBSERVER_ROWS { self.observers.len() } else { 0 };
        (self.slots.len() + observers).min(MAX_PLAYER_SLOTS)
    }

    /// Show the joining player's own seat when opening a room.
    pub(super) fn local_page(&self) -> usize {
        if let Some(index) = self.slots.iter().position(|slot| slot.kind.is_local()) {
            return index / PLAYER_ROWS;
        }
        if self.observers.len() > INLINE_OBSERVER_ROWS {
            if let Some(index) =
                self.observers.iter().position(|slot| matches!(slot.kind, ObserverKind::Human { is_local: true, .. }))
            {
                return (self.slots.len() + index) / PLAYER_ROWS;
            }
        }
        0
    }

    pub(super) fn roster(&self) -> impl Iterator<Item = WhisperTarget> + '_ {
        let players = self.slots.iter().filter_map(|slot| match &slot.kind {
            SlotKind::Human { player_id, name, .. } => Some((*player_id, name)),
            _ => None,
        });
        let observers = self.observers.iter().filter_map(|slot| match &slot.kind {
            ObserverKind::Human { player_id, name, .. } => Some((*player_id, name)),
            _ => None,
        });
        players.chain(observers).map(|(player_id, name)| {
            let id = crate::lobby::types::ClientId(player_id);
            let user_id = self.chat_peers.iter().find(|p| p.id == id && p.name == *name).map_or(0, |p| p.user_id);
            WhisperTarget { id, user_id, name: name.clone() }
        })
    }

    pub(super) fn named_peer(&self, name: &str) -> Option<&WhisperTarget> {
        let mut peers = self.chat_peers.iter().filter(|peer| peer.name.eq_ignore_ascii_case(name));
        let peer = peers.next()?;
        peers.next().is_none().then_some(peer)
    }

    pub(super) fn reply_target(&self) -> Option<&WhisperTarget> {
        self.chat
            .iter()
            .rev()
            .find_map(|line| match &line.whisper {
                Some(GameWhisper::Incoming(peer)) => Some(peer),
                _ => None,
            })
            .filter(|peer| self.chat_peers.contains(peer))
    }

    /// Builds a [`Snapshot`] by querying `host`.
    pub fn read(host: &mut impl LobbyStagingHost) -> Snapshot {
        let mut slots = host.slots();
        let mut observers = host.observers();
        observers.truncate(MAX_PLAYER_SLOTS);
        let capacity = MAX_PLAYER_SLOTS - observers.len();
        while slots.len() < capacity {
            slots.push(PlayerSlot::open(slots.len() as u8));
        }
        slots.truncate(capacity);

        Snapshot {
            texts: host.texts(),
            map_types: host.map_types(),
            colors: host.colors(),
            local_player_id: host.local_player_id(),
            local_player_name: host.local_player_name(),
            is_host: host.is_host(),
            slots,
            computer_ais: host.computer_ais(),
            observers,
            settings: host.settings(),
            file_transfer: host.file_transfer(),
            chat: host.chat_log(),
            status_banner: host.status_banner(),
            active_tab: host.active_tab(),
            internet: host.internet(),
            chat_peers: host.chat_peers(),
            join_requests: host.join_requests(),
        }
    }

    /// The number of player colours (at least one).
    pub fn color_count(&self) -> u8 {
        u8::try_from(self.colors.len()).unwrap_or(u8::MAX).max(1)
    }

    /// Player colour `idx` (grey when the lobby has none).
    pub fn color(&self, idx: u8) -> Color {
        self.colors.get(idx as usize).map_or(MUTED_TEXT, |&[r, g, b]| Color::from_rgb8(r, g, b))
    }

    /// A slot's occupant as the slot list names it.
    pub(super) fn slot_label(&self, kind: &SlotKind) -> String {
        let t = &self.texts;
        match kind {
            SlotKind::Open => t.slot_open.clone(),
            SlotKind::Closed => t.slot_closed.clone(),
            SlotKind::Computer(computer) => self.computer_label(*computer),
            SlotKind::Human { name, .. } | SlotKind::Reserved { name } => name.clone(),
        }
    }

    /// port: a computer as the slot list names it: the lobby's plain Computer, or with an AI menu
    /// "<AI> (<difficulty>)" (no own difficulty: the game's).
    fn computer_label(&self, computer: ComputerChoice) -> String {
        let t = &self.texts;
        if self.computer_ais.is_empty() {
            return t.slot_computer.clone();
        }
        let difficulty = computer.difficulty.map_or(self.settings.difficulty_idx, usize::from);
        computer_menu::label(&self.computer_ais, computer.engine, &t.slot_computer, entry(&t.difficulties, difficulty))
    }

    /// The kinds the host's slot menu steps through (`UserNameCombo`'s order): open, each computer the menu offers
    /// (port: each AI at each of its difficulties; without AIs the lobby's one plain Computer), closed.
    pub(super) fn slot_menu(&self) -> Vec<SlotKind> {
        let mut computers = computer_menu::choices(&self.computer_ais);
        if computers.is_empty() {
            computers.push(ComputerChoice::default());
        }
        let computers = computers.into_iter().map(SlotKind::Computer);
        std::iter::once(SlotKind::Open).chain(computers).chain(std::iter::once(SlotKind::Closed)).collect()
    }

    /// The slot menu's kind after `kind` when the host cycles an empty or computer slot (a computer the menu does not
    /// offer: its first computer).
    pub(super) fn next_slot_kind(&self, kind: &SlotKind) -> SlotKind {
        let menu = self.slot_menu();
        let next = menu.iter().position(|k| k == kind).map_or(1, |i| (i + 1) % menu.len());
        menu[next].clone()
    }

    pub fn map_type_label(&self) -> &str {
        entry(&self.map_types, self.settings.map_type_idx)
    }

    pub fn map_size_label(&self) -> &str {
        entry(&self.texts.map_sizes, self.settings.map_size_idx)
    }

    pub fn game_type_label(&self) -> &str {
        entry(&self.texts.game_types, self.settings.game_mode.index())
    }

    /// Whether the local player is currently marked ready.
    pub fn local_is_ready(&self) -> bool {
        if self.is_host {
            return true;
        }
        for s in &self.slots {
            if s.kind.is_local() {
                return s.ready;
            }
        }
        for o in &self.observers {
            if let ObserverKind::Human { is_local: true, ready, .. } = o.kind {
                return ready;
            }
        }
        false
    }

    /// Whether the local client is allowed to toggle Ready (`EELobbyGame::CanReadyHook`).
    pub fn local_can_ready(&self) -> bool {
        if self.is_host {
            return false;
        }
        self.file_transfer.as_ref().is_none_or(|ft| ft.player_complete(self.local_player_id))
    }

    /// Counts `(ready_humans, total_humans)` across player and observer slots.
    pub fn human_ready_counts(&self) -> (usize, usize) {
        let mut ready = 0usize;
        let mut total = 0usize;
        for s in &self.slots {
            if let SlotKind::Human { is_host, .. } = s.kind {
                total += 1;
                if is_host || s.ready {
                    ready += 1;
                }
            }
        }
        for o in &self.observers {
            if let ObserverKind::Human { ready: r, .. } = o.kind {
                total += 1;
                if r {
                    ready += 1;
                }
            }
        }
        (ready, total)
    }

    /// Number of active playing slots (human players + computer AI).
    pub fn active_player_count(&self) -> usize {
        self.slots.iter().filter(|s| s.is_playing()).count()
    }

    /// Whether all file transfers (if any) have completed.
    pub fn all_transfers_complete(&self) -> bool {
        self.file_transfer.as_ref().is_none_or(FileTransferState::all_complete)
    }

    /// Whether every active player is on the same numbered team (`TryStartGameHook` check).
    pub fn all_on_same_numbered_team(&self) -> bool {
        let mut first: Option<u8> = None;
        let mut count = 0usize;
        for s in &self.slots {
            if s.is_playing() {
                count += 1;
                match s.team {
                    TeamChoice::Numbered(t) => match first {
                        None => first = Some(t),
                        Some(prev) if prev != t => return false,
                        Some(_) => {}
                    },
                    TeamChoice::None | TeamChoice::Random => return false,
                }
            }
        }
        count >= 2 && first.is_some()
    }

    /// Checks whether the host can launch the game, returning `Err(reason)` if blocked.
    pub fn launch_readiness(&self) -> Result<(), LaunchBlockReason> {
        if !self.is_host {
            return Err(LaunchBlockReason::NotHost);
        }
        if self.active_player_count() < 2 || !self.slots.iter().any(|s| s.kind.is_human() && !s.observing) {
            return Err(LaunchBlockReason::NotEnoughPlayers);
        }
        if !self.all_transfers_complete() {
            return Err(LaunchBlockReason::TransfersIncomplete);
        }
        let (ready, total) = self.human_ready_counts();
        if total == 0 || ready < total {
            return Err(LaunchBlockReason::PlayersNotReady);
        }
        if self.all_on_same_numbered_team() {
            return Err(LaunchBlockReason::AllSameTeam);
        }
        Ok(())
    }

    /// Returns `true` if all launch preconditions are satisfied.
    pub fn can_launch(&self) -> bool {
        self.launch_readiness().is_ok()
    }
}
