//! The messages of the lobby and of the world, as the orders they give.

use super::*;

pub(super) fn lobby_and_world<H: MsgHost + ?Sized>(
    b: &mut Body<'_, '_, H>,
    message_type: Kind,
    sim_world: &mut crate::World,
) {
    match message_type {
        // EEMChat (0x4bcd63): the multiplayer lobby's chat line, which nothing sends any more (no game opens that
        // lobby; PORT_LEARNINGS, p3-2c)
        Kind::Chat => {}
        // EEMInGameChat (0x4bfdd2): the chat line shown if the sender's chat target (all, allies, enemies, chosen
        // players) takes the local player and observers reach only observers; the game log and the scenario's last
        // chat line take it
        Kind::InGameChat => {
            let sender = b.sender(sim_world);
            let local = b.current(sim_world);
            if let Some(sender) = sender {
                b.h.world_command(WorldCommand::ChatLog { sender }, sim_world);
            }
            if let (Some(sender), Some(local)) = (sender, local) {
                let (s, l) = (Some(sender), Some(local));
                let chat = b.h.inspect(
                    |v| {
                        let local_id = v.player_id(l) as usize;
                        let kind = v.chat_type(s);
                        let reaches = l == s
                            || (v.slot(s) != SLOT_NONE
                                && match kind {
                                    0 => true,
                                    1 => v.enemy(s, local_id) == 0,
                                    2 => v.enemy(s, local_id) != 0,
                                    3 => v.sends_chat(s, local_id),
                                    _ => false,
                                });
                        if !reaches {
                            return None;
                        }
                        let observer = v.observer(s);
                        (!observer || v.observer(l)).then_some((kind, observer))
                    },
                    sim_world,
                );
                if let Some((kind, observer)) = chat {
                    let text = match kind {
                        3 => Some(ChatText::SetupCustom),
                        2 => Some(ChatText::SetupEnemies),
                        1 => Some(ChatText::SetupAllies),
                        0 => Some(ChatText::SetupAll),
                        _ => None,
                    };
                    let observers = observer.then_some(ChatText::Observers);
                    b.h.world_command(WorldCommand::ShowChat { sender, local, text, observers }, sim_world);
                }
                b.h.world_command(WorldCommand::LastChat, sim_world);
            }
        }
        // the lobby: EEMGameOptions (0x4bec38) one option, EEMFullGameOptions (0x4be7b7) all but the B53 flag (and the
        // port's Lock Difficulty after them);
        // EEMPlayerInformation (0x4c3589) and EEMUpdatePingStat (0x4c8972) a slot's field
        Kind::GameOptions => {
            let (k, v) = (b.m.i32(1) as i64, b.m.u32(2) as i64);
            if let Some(option) = LobbyOption::from_number(k) {
                b.h.option(option, if option.is_flag() { (v > 0) as i64 } else { v }, sim_world);
            }
            b.h.world_command(WorldCommand::OptionsChanged, sim_world);
        }
        Kind::FullGameOptions => {
            // (option, member): the original's order
            const FULL: [(LobbyOption, u32); 18] = [
                (LobbyOption::LoadType, 7),
                (LobbyOption::MapType, 0),
                (LobbyOption::MapSize, 11),
                (LobbyOption::Resources, 13),
                (LobbyOption::EpochStart, 15),
                (LobbyOption::EpochEnd, 5),
                (LobbyOption::UnitLimit, 16),
                (LobbyOption::Wonders, 18),
                (LobbyOption::Variant, 8),
                (LobbyOption::Difficulty, 4),
                (LobbyOption::Speed, 6),
                (LobbyOption::RecordGames, 12),
                (LobbyOption::CustomCivs, 1),
                (LobbyOption::RevealMap, 14),
                (LobbyOption::LockTeams, 10),
                (LobbyOption::LockSpeed, 9),
                (LobbyOption::CheatCodes, 3),
                (LobbyOption::Victory, 17),
            ];
            for (option, member) in FULL {
                let v = match option {
                    LobbyOption::MapType => 0,
                    _ if option.is_flag() => b.m.bool(member) as i64,
                    _ => b.m.i32(member) as i64,
                };
                b.h.option(option, v, sim_world);
            }
            // port: Lock Difficulty (member 20: after the original's)
            b.h.option(LobbyOption::LockDifficulty, b.m.bool(20) as i64, sim_world);
            b.h.world_command(WorldCommand::OptionsChanged, sim_world);
        }
        Kind::PlayerInformation => {
            // a field no slot has changes nothing
            let Some(field) = SlotField::from_number(b.m.i32(2) as i64) else { return };
            let Some(seat) = usize::try_from(b.m.i32(4)).ok().and_then(LobbySeat::from_index) else { return };
            let value = b.m.u32(1) as i64;
            b.h.world_command(WorldCommand::PlayerInfo { seat, field, raw: value, ping: b.m.f32(3) }, sim_world);
        }
        Kind::UpdatePingStat => {
            let Some(seat) = LobbySeat::from_index(b.m.u8(1).into()) else { return };
            b.h.world_command(
                WorldCommand::PlayerInfo { seat, field: SlotField::Ping, raw: 0, ping: b.m.f32(2) },
                sim_world,
            );
        }
        // the loading: EEMLoadMainScreenResponse (0x4c0b60) and EEMStartLoadingResponse (0x4c7e84) count each slot's
        // first answer on the server; when all have answered the game starts, or every player shows the main screen
        Kind::LoadMainScreenResponse => {
            if !b.h.is_server() {
                return;
            }
            let slot = b.m.u8(1);
            let count_this = b.m.u8(2) != 0xff;
            let server = b.h.loading_server();
            let Some(Some(start)) = b.h.with_replies(server, |s| s.main(slot, count_this)) else {
                return;
            };
            if i16::from(start) == b.h.loaded_humans() {
                b.h.world_command(WorldCommand::StartGame, sim_world);
                // StartGame can close the session. Never reset a new server's tally.
                b.h.with_replies(server, |s| s.main_count = 0);
            }
        }
        Kind::StartLoadingResponse => {
            if !b.h.is_server() {
                return;
            }
            let server = b.h.loading_server();
            let n = b.h.load_responses();
            if n == 0 {
                b.h.world_command(WorldCommand::ClearSendToSlots, sim_world);
            }
            let slot = b.m.u8(1);
            if b.h.with_replies(server, |s| s.loading(slot, n == 0)) != Some(true) {
                return;
            }
            b.h.world_command(WorldCommand::LoadResponses { count: n.wrapping_add(1) }, sim_world);
            if b.m.u8(2) != 0xff {
                b.h.world_command(
                    WorldCommand::SendToSlot { player: b.m.u8(2) as i64, index: b.m.u8(3) as i64 },
                    sim_world,
                );
            }
            if u16::from(n) + 1 == u16::from(b.h.humans()) {
                b.h.world_command(WorldCommand::AllLoaded, sim_world);
            }
        }
        // EEMLoadPercent (0x4c142a): a slot's loading progress, capped at 100 (the message keeps the cap)
        Kind::LoadPercent => {
            if b.m.u32(2) > 100 {
                b.m.set_u32(2, 100);
            }
            b.h.world_command(
                WorldCommand::LoadPercent { player: b.m.i32(1) as i64, percent: b.m.u32(2) as i64 },
                sim_world,
            );
        }
        // the world's one-call bodies
        Kind::ComputerAi => b.body(GameMessage::ComputerAi, sim_world),
        Kind::GameRestarting => b.h.world_command(WorldCommand::MigratingOff, sim_world),
        Kind::LagStatus => {
            b.h.world_command(WorldCommand::Lag { status: b.m.u16(1) as i64, detail: b.m.u8(2) as i64 }, sim_world)
        }
        // the bodies that need the game's host
        Kind::CivUpgradesPurchased => b.body(GameMessage::CivUpgradesPurchased, sim_world),
        Kind::CivUpgradesRequested => b.body(GameMessage::CivUpgradesRequested, sim_world),
        Kind::LoadMainScreen => b.body(GameMessage::LoadMainScreen, sim_world),
        Kind::LoadOrSaveGame => b.body(GameMessage::LoadOrSaveGame, sim_world),
        Kind::LoadUnitData => b.body(GameMessage::LoadUnitData, sim_world),
        Kind::MigrationSlotInfo => b.body(GameMessage::MigrationSlotInfo, sim_world),
        Kind::SendFlare => b.body(GameMessage::SendFlare, sim_world),
        Kind::StartLoading => b.body(GameMessage::StartLoading, sim_world),
        // (also the messages only a recorded game's playback acted on, Record Frames and Zoom Info: there is none)
        _ => {}
    }
}
