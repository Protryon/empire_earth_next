//! The staging screen's live host (`won_staging.rs`): the current game's slots, options and chat through
//! `ee_won_lobby::lanview`, and the screen's actions run on the lobby (UI thread). What the lobby has no notion of
//! (civilizations per slot, observers, a countdown, cheats, recording) keeps the screen's defaults, and its actions
//! do nothing.

use ee_won_lobby::lanview::{self, GameOption, SlotOption, SlotState};

use super::super::won_staging::{self as ws, SlotKind, TeamChoice};

struct LiveWonStagingHost;

impl ws::WonStagingHost for LiveWonStagingHost {
    fn local_player_id(&mut self) -> u16 {
        lanview::clients().iter().find(|c| c.is_me).map_or(0, |c| c.id.0)
    }

    fn local_player_name(&mut self) -> String {
        lanview::player_name()
    }

    fn is_host(&mut self) -> bool {
        lanview::is_captain()
    }

    fn slots(&mut self) -> Vec<ws::PlayerSlot> {
        let clients = lanview::clients();
        lanview::slots()
            .into_iter()
            .map(|s| {
                let mut slot = ws::PlayerSlot::open(s.index);
                let client = s.client.and_then(|id| clients.iter().find(|c| c.id == id));
                slot.kind = match (s.state, client) {
                    (SlotState::Client, Some(c)) => SlotKind::Human {
                        player_id: c.id.0,
                        name: c.name.clone(),
                        ping_ms: c.ping.unwrap_or(0),
                        is_host: c.captain,
                        is_local: c.is_me,
                    },
                    (SlotState::Computer, _) => SlotKind::Computer(ws::AiDifficulty::default()),
                    (SlotState::Closed, _) => SlotKind::Closed,
                    _ => SlotKind::Open,
                };
                slot.ready = client.is_some_and(|c| c.ready || c.captain);
                slot.team = if s.team == 0 { TeamChoice::None } else { TeamChoice::Numbered(s.team) };
                slot.color_idx = s.color;
                slot
            })
            .collect()
    }

    fn observers(&mut self) -> Vec<ws::ObserverSlot> {
        (0..ws::MAX_OBSERVER_SLOTS as u8).map(ws::ObserverSlot::open).collect()
    }

    fn settings(&mut self) -> ws::GameSettings {
        let mut g = ws::GameSettings { game_name: lanview::game_name(), ..Default::default() };
        let Some(o) = lanview::options() else { return g };
        let idx = |option| o.get(option) as usize;
        g.game_mode = match o.get(GameOption::GameType) {
            1 => ws::GameMode::SavedGame,
            2 => ws::GameMode::Scenario,
            _ => ws::GameMode::RandomMap,
        };
        g.selected_file = lanview::transfer().map(|t| t.file_name);
        g.map_type_idx = idx(GameOption::MapType);
        g.map_size_idx = idx(GameOption::MapSize);
        g.starting_epoch_idx = idx(GameOption::StartEpoch);
        g.ending_epoch_idx = idx(GameOption::EndEpoch);
        g.resources_idx = idx(GameOption::Resources);
        g.game_speed_idx = idx(GameOption::Speed);
        g.victory_idx = idx(GameOption::Victory);
        g.difficulty_idx = idx(GameOption::Difficulty);
        g.reveal_map = o.get(GameOption::RevealMap) != 0;
        g.lock_teams = o.get(GameOption::LockTeams) != 0;
        g.lock_speed = o.get(GameOption::LockSpeed) != 0;
        g.custom_civs_allowed = o.get(GameOption::CustomCivs) != 0;
        g
    }

    fn file_transfer(&mut self) -> Option<ws::FileTransferState> {
        let t = lanview::transfer()?;
        let clients = lanview::clients();
        let players = lanview::slots()
            .into_iter()
            .filter_map(|s| {
                let c = clients.iter().find(|c| Some(c.id) == s.client)?;
                Some(ws::PlayerTransfer {
                    player_id: c.id.0,
                    player_name: c.name.clone(),
                    percent: s.transfer_percent,
                    status: if s.transfer_percent >= 100 {
                        ws::TransferStatus::Complete
                    } else {
                        ws::TransferStatus::Transferring
                    },
                })
            })
            .collect();
        Some(ws::FileTransferState { file_name: t.file_name, file_size_bytes: 0, checksum: 0, players })
    }

    fn chat_log(&mut self) -> Vec<ws::ChatEntry> {
        lanview::chat()
            .into_iter()
            .map(|l| ws::ChatEntry { sender: l.sender, text: l.text, is_system: false })
            .collect()
    }

    fn status_banner(&mut self) -> String {
        lanview::game_name()
    }
}

pub(in super::super) fn read_won_staging_snapshot() -> ws::Snapshot {
    ws::Snapshot::read(&mut LiveWonStagingHost)
}

pub(in super::super) fn dispatch_won_staging_action(action: ws::Action) {
    use ws::Action as A;
    let option = |o: GameOption, v: usize| lanview::set_option(o, v as u32);
    match action {
        A::SetSlotKind { slot, kind } => {
            let state = match kind {
                SlotKind::Open => SlotState::Open,
                SlotKind::Closed => SlotState::Closed,
                SlotKind::Computer(_) => SlotState::Computer,
                SlotKind::Human { .. } => return,
            };
            lanview::set_slot_option(slot as u8, SlotOption::State, state.raw());
        }
        A::SetSlotTeam { slot, team } => {
            let team = match team {
                TeamChoice::Numbered(n) => n,
                TeamChoice::None | TeamChoice::Random => 0,
            };
            lanview::set_slot_option(slot as u8, SlotOption::Team, team);
        }
        A::SetSlotColor { slot, color_idx } => lanview::set_slot_option(slot as u8, SlotOption::Color, color_idx),
        A::KickPlayer { player_id, ban } => lanview::kick(lanview::ClientId(player_id), ban),
        A::SetGameMode(mode) => option(
            GameOption::GameType,
            match mode {
                ws::GameMode::RandomMap => 0,
                ws::GameMode::SavedGame => 1,
                ws::GameMode::Scenario => 2,
            },
        ),
        A::SetMapType(v) => option(GameOption::MapType, v),
        A::SetMapSize(v) => option(GameOption::MapSize, v),
        A::SetEpochRange { start, end } => {
            option(GameOption::StartEpoch, start);
            option(GameOption::EndEpoch, end);
        }
        A::SetResources(v) => option(GameOption::Resources, v),
        A::SetPopLimit(v) => option(GameOption::UnitLimit, v as usize),
        A::SetGameSpeed(v) => option(GameOption::Speed, v),
        A::SetVictory(v) => option(GameOption::Victory, v),
        A::SetDifficulty(v) => option(GameOption::Difficulty, v),
        A::SetFlag { name, value } => {
            let flag = match name {
                "reveal_map" => GameOption::RevealMap,
                "lock_teams" => GameOption::LockTeams,
                "lock_speed" => GameOption::LockSpeed,
                "custom_civs_allowed" => GameOption::CustomCivs,
                _ => return,
            };
            option(flag, value as usize);
        }
        A::SendChat(text) => {
            lanview::send_chat(&text, false);
        }
        A::SetReady(_) | A::LaunchGame => lanview::toggle_ready_or_start(),
        A::LeaveGame => lanview::leave(),
        A::SetSlotCiv { .. }
        | A::SetObserverKind { .. }
        | A::BrowseGameFile(_)
        | A::StartCountdown(_)
        | A::CancelCountdown => {}
    }
}
