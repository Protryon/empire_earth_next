//! The simulation capture's sweep payloads (game messages round 6; the capture is `EEMessageCapture.cpp`, test only):
//! the NMSW game messages over edge payloads (all 0x00, all 0xff, 0x7f, 0x80, a counting pattern, random bytes;
//! strings of 0..300 bytes, unit lists of 0..63 ids, upgrade lists), the NMCU box selections (`CompressUnits` and
//! `DecompressUnits` over id lists, each record with the selection message built from it), the box selection's two
//! other types, and the NMNE engine messages (0x20..0x3a by their shapes, the two communications ticks with nested
//! players' inputs). The C++ capture builds each payload with the messages' factory and records what it built; the
//! payloads and their order are the ones the capture's C++ made (one xorshift stream through all of them).

use crate::message_ids::{EngineMessageKind, GameMessageKind as Kind};
use crate::netmsg::engine;
use crate::netmsg::records::{sweep_shape, SweepShape};

/// What the capture does with a payload.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SweepItem {
    /// Builds a game message from it (`EEMessage::BuildEEMessage`, an NMIM record).
    Game,
    /// Builds an engine message from it and records that (NMNE).
    Engine,
    /// A box selection's NMCU record, whole: commits its bytes.
    Compress,
}

/// A step of the sweep over the game's types.
enum Swept {
    Type(Kind),
    /// An edict vote, gone from the game, whose messages had so many bytes. The capture draws their random bytes all
    /// the same, so that the types after it keep the payloads the C++ made.
    Gone(u32),
}

/// The sweep's game types, in the capture's order (the original classes')
const SWEEP_TYPES: [Swept; 107] = {
    use Swept::{Gone, Type};
    [
        Type(Kind::AddAndRemoveUnitsFromSelectedGroup),
        Type(Kind::AddPatrolPoint),
        Type(Kind::AddRemoveResources),
        Type(Kind::AddUnitsToSelectedGroup),
        Type(Kind::AddUnitToSelectedGroup),
        Type(Kind::AlwaysAddUnitToSelectedGroup),
        Type(Kind::AttackGround),
        Type(Kind::AttackPlayers),
        Type(Kind::AttackUnit),
        Type(Kind::BuildGate),
        Type(Kind::BuildUnit),
        Type(Kind::BuildWall),
        Type(Kind::CameraLocationInfo),
        Type(Kind::CastCalamity),
        Type(Kind::ChangeSelectedUnitCollisionSphere),
        Type(Kind::ChangeFormation),
        Type(Kind::Chat),
        Type(Kind::CheatCode),
        Type(Kind::CivTimerExpired),
        Type(Kind::CivUpgradesPurchased),
        Type(Kind::CivUpgradesRequested),
        Type(Kind::ClearAirportCommands),
        Type(Kind::Disband),
        Type(Kind::DropoffResource),
        Gone(7),
        Gone(9),
        Gone(7),
        Gone(9),
        Type(Kind::EnterShiftMode),
        Type(Kind::ExitShiftMode),
        Type(Kind::Explore),
        Type(Kind::FullGameOptions),
        Type(Kind::GameOptions),
        Type(Kind::GameRestarting),
        Type(Kind::GameSpeed),
        Type(Kind::GatherResource),
        Type(Kind::GoFanatic),
        Type(Kind::HackANewUnit),
        Type(Kind::HaltSelectedGroup),
        Type(Kind::HealUnit),
        Type(Kind::ImmediateCargoUnload),
        Type(Kind::IncrementEpic),
        Type(Kind::IncrementRallyTimer),
        Type(Kind::InGameChat),
        Type(Kind::JitManufacturing),
        Type(Kind::KillUnit),
        Type(Kind::LagStatus),
        Type(Kind::LoadMainScreen),
        Type(Kind::LoadMainScreenResponse),
        Type(Kind::LoadOrSaveGame),
        Type(Kind::LoadOrSaveGameResponse),
        Type(Kind::LoadPercent),
        Type(Kind::LoadUnitData),
        Type(Kind::LoadGarrison),
        Type(Kind::LoadTransport),
        Type(Kind::LockUnlock),
        Type(Kind::PackUnpack),
        Type(Kind::UnloadTransport),
        Type(Kind::MakeWorldVisible),
        Type(Kind::MigrationSlotInfo),
        Gone(12),
        Type(Kind::PathTo),
        Type(Kind::Patrol),
        Type(Kind::PayTribute),
        Type(Kind::FullPlayerInformation),
        Type(Kind::PlayerInformation),
        Type(Kind::PlayerSlotInfo),
        Type(Kind::RecordFrames),
        Type(Kind::RemoveUnitFromSelectedGroup),
        Type(Kind::RepairUnit),
        Type(Kind::ReplantFarms),
        Type(Kind::RemoveTechnology),
        Type(Kind::RemoveImprovement),
        Type(Kind::ResearchTechnology),
        Type(Kind::ReportStatistics),
        Type(Kind::Resign),
        Type(Kind::ReturnToBase),
        Type(Kind::SavedGroupAddSelection),
        Type(Kind::SavedGroupClear),
        Type(Kind::SavedGroupCreate),
        Type(Kind::SavedGroupSelect),
        Type(Kind::ScrambleAircraft),
        Type(Kind::SelectCustomPlayerForChat),
        Type(Kind::SelectPatrolGroup),
        Type(Kind::SelectPlayerChatType),
        Type(Kind::SelectTheseUnits),
        Type(Kind::SelectUnit),
        Type(Kind::SelectUnits),
        Type(Kind::SelfDestruct),
        Type(Kind::SendFlare),
        Type(Kind::SetAirportCommand),
        Type(Kind::SetDiplomaticStance),
        Type(Kind::SetRallyGoal),
        Type(Kind::SetWaterLevel),
        Type(Kind::SmartFarmers),
        Type(Kind::StartLoading),
        Type(Kind::StartLoadingResponse),
        Type(Kind::StopActiveGroup),
        Type(Kind::SnapToDaylight),
        Type(Kind::ToggleCollisionDetection),
        Type(Kind::ToggleDayNight),
        Type(Kind::UnselectAllUnits),
        Type(Kind::UpdatePingStat),
        Type(Kind::ImproveUnit),
        Type(Kind::ZoomInfo),
        Type(Kind::SetUnitBehavior),
        Type(Kind::ExchangeResources),
    ]
};
const STRING_LENGTHS: [u32; 8] = [0, 1, 2, 7, 31, 64, 255, 300];
const IDS: [u32; 15] = [
    0, 1, 0xff, 0x100, 0x1ff, 0xffff, 0x10000, 0xffff00, 0xffffff, 0x1000000, 0x7fffffff, 0x80000000, 0xffffffff,
    0x123456, 0xabcdef,
];
/// ASCII and UTF-8
const TEXT: &[u8] = b"Empire Earth \xc3\xa9\xc3\xa8 \xe2\x82\xac chat";

/// One field appended to each of two lobby messages after the C++ capture.
/// Supply its default to the live factory without drawing extra random bytes.
/// The rest of the C++ sweep shares the same generator, including NMCU and NMNE.
pub fn lobby_extension(kind: Kind) -> &'static [u8] {
    match kind {
        Kind::FullGameOptions => &[0],             // difficulty unlocked
        Kind::FullPlayerInformation => &[0xff; 4], // inherit the game difficulty
        _ => &[],
    }
}

/// The payloads in order, each with its kind
pub struct Sweep {
    random: u32,
    pub items: Vec<(SweepItem, Vec<u8>)>,
}

impl Default for Sweep {
    fn default() -> Self {
        Sweep { random: 0x2545f491, items: Vec::new() }
    }
}

impl Sweep {
    fn next_random(&mut self) -> u8 {
        self.random ^= self.random.wrapping_shl(13);
        self.random ^= self.random >> 17;
        self.random ^= self.random.wrapping_shl(5);
        (self.random >> 8) as u8
    }

    /// pattern p of n bytes: 0 all 0x00, 1 all 0xff, 2 all 0x7f, 3 all 0x80, 4 counting, 5.. random
    fn pattern(&mut self, data: &mut Vec<u8>, count: u32, p: u32) {
        for i in 0..count {
            let byte = match p {
                0 => 0x00,
                1 => 0xff,
                2 => 0x7f,
                3 => 0x80,
                4 => (i.wrapping_mul(37).wrapping_add(11)) as u8,
                _ => self.next_random(),
            };
            data.push(byte);
        }
    }

    /// a new message's header with pattern p: reserved, type, target slot, originating slot
    fn header(&mut self, message_type: u8, p: u32) -> Vec<u8> {
        let mut data = Vec::new();
        self.pattern(&mut data, 4, p);
        data[1] = message_type;
        data
    }

    /// a wire string (UWideString::Export): u32 length + 2, the bytes, u16 0
    fn string(&mut self, data: &mut Vec<u8>, length: u32, p: u32) {
        data.extend_from_slice(&(length + 2).to_le_bytes());
        for i in 0..length {
            let byte = if p == 0 { TEXT[i as usize % TEXT.len()] } else { 0x21 + (self.next_random() % 0x5e) };
            data.push(byte);
        }
        data.extend_from_slice(&[0, 0]);
    }

    fn game(&mut self, data: Vec<u8>) {
        self.items.push((SweepItem::Game, data));
    }

    /// `CompressUnits` and `DecompressUnits` over a list: the buffer and the ids decoded
    fn compress(units: &[u32], owner: u32) -> (Vec<u8>, Vec<i32>) {
        let mut buffer = [0u8; 0x100];
        let size = crate::netmsg::units::compress(units, owner, &mut buffer);
        // the selection's own copy of the buffer decoded (`EESelectUnitsIDs`: at most 256 ids)
        let mut copy = [0u8; 0x100];
        copy[..size as usize].copy_from_slice(&buffer[..size as usize]);
        let mut ids = Vec::new();
        crate::netmsg::units::decompress(&copy, size, &mut ids);
        ids.truncate(0x100);
        (buffer[..size as usize].to_vec(), ids)
    }

    /// an NMCU record (the owner, the ids, the buffer, the ids decoded), then the selection message built from it
    fn compress_case(&mut self, units: &[u32], owner: u32) {
        let (buffer, ids) = Self::compress(units, owner);
        let mut record = Vec::new();
        record.extend_from_slice(&owner.to_le_bytes());
        record.extend_from_slice(&(units.len() as u32).to_le_bytes());
        for id in units {
            record.extend_from_slice(&id.to_le_bytes());
        }
        record.extend_from_slice(&(buffer.len() as u32).to_le_bytes());
        record.extend_from_slice(&buffer);
        record.extend_from_slice(&(ids.len() as u32).to_le_bytes());
        for id in &ids {
            record.extend_from_slice(&id.to_le_bytes());
        }
        self.items.push((SweepItem::Compress, record));
        let mut data = self.header(Kind::SelectUnits.byte(), 4);
        data.push(0x5a);
        data.push(buffer.len() as u8);
        data.extend_from_slice(&buffer);
        self.game(data);
    }

    fn unit_lists(&mut self) {
        let mut owner = 0u32;
        while owner < 0x101 {
            self.compress_case(&[], owner); // the empty selection
            for &id in &IDS {
                self.compress_case(&[id], owner);
            }
            self.compress_case(&IDS, owner);
            let mut count = 2u32;
            while count <= 80 {
                let mut units = Vec::new();
                for _ in 0..count {
                    // ids spread over a few groups, some repeated
                    let mut id = ((self.next_random() as u32) << 16) % 0x30000;
                    id |= ((self.next_random() as u32) << 8) & 0x300;
                    id |= self.next_random() as u32;
                    units.push(id | (owner << 24));
                }
                self.compress_case(&units, owner);
                count += 13;
            }
            let units: Vec<u32> = (0..70).map(|i| 0x4200 + i).collect(); // one group over the 63-id limit
            self.compress_case(&units, owner);
            let units: Vec<u32> = (0..70u32).map(|i| (i << 8) | (i * 7)).collect(); // many groups over the limit
            self.compress_case(&units, owner);
            owner += 0x40;
        }
    }

    /// a fixed game message of the sweep's rows with pattern p appended
    fn put_game_message(&mut self, data: &mut Vec<u8>, kind: Kind, p: u32) {
        let mut message = self.header(kind.byte(), p);
        let (_, prefix) = sweep_shape(kind);
        self.pattern(&mut message, prefix - 4, p);
        data.extend_from_slice(&message);
    }

    fn put_header(&mut self, data: &mut Vec<u8>, message_type: u8, p: u32) {
        let header = self.header(message_type, p);
        data.extend_from_slice(&header);
    }

    /// the players' inputs list number l (a count byte, then the messages)
    fn put_inputs(&mut self, data: &mut Vec<u8>, list: u32, p: u32) {
        match list {
            0 => data.push(0), // none
            1 => {
                // one game message
                data.push(1);
                self.put_game_message(data, Kind::AttackUnit, p);
            }
            2 => {
                // a chat, an engine message, a wall
                data.push(3);
                self.put_header(data, Kind::Chat.byte(), p);
                self.pattern(data, 2, p);
                self.string(data, STRING_LENGTHS[(p % 8) as usize], p & 1);
                self.put_header(data, EngineMessageKind::PauseGame.byte(), p);
                self.pattern(data, 8, p);
                self.put_game_message(data, Kind::BuildWall, p);
            }
            3 => {
                // an unknown type first: the import does not advance, so every input is skipped
                data.push(2);
                self.put_header(data, 0x05, p);
                self.put_game_message(data, Kind::AttackUnit, p);
            }
            4 => {
                // a known input, then an unknown type, then one the import never reaches
                data.push(3);
                self.put_game_message(data, Kind::GameSpeed, p);
                self.put_header(data, 0xfe, p);
                self.put_game_message(data, Kind::AttackUnit, p);
            }
            5 => {
                // a communications tick in the inputs, with its own input
                data.push(2);
                self.put_header(data, EngineMessageKind::CommunicationsTick.byte(), p);
                self.pattern(data, 8, p);
                self.put_inputs(data, 1, (p + 1) % 9);
                self.put_game_message(data, Kind::Explore, p);
            }
            _ => {
                // 255 inputs, the most the list holds
                data.push(255);
                for i in 0..255 {
                    self.put_header(data, EngineMessageKind::ServerIsAlive.byte(), (p + i) % 5);
                }
            }
        }
    }

    /// every engine type (0x20..0x3a) by its shape: the fixed bytes before its strings or its players' inputs (a
    /// 4-byte member follows two strings)
    fn engine_sweep(&mut self) {
        for kind in EngineMessageKind::ALL {
            let row = engine::sweep_shape(kind);
            for p in 0..9u32 {
                let variants = if row.inputs {
                    7
                } else if row.strings > 0 {
                    8
                } else {
                    1
                };
                for v in 0..variants {
                    let mut data = self.header(kind.byte(), p);
                    self.pattern(&mut data, row.fixed, p);
                    if row.inputs {
                        self.put_inputs(&mut data, v, p);
                    } else if row.strings > 0 {
                        self.string(&mut data, STRING_LENGTHS[v as usize], p & 1);
                        if row.strings > 1 {
                            self.string(&mut data, STRING_LENGTHS[((v + 3) % 8) as usize], (p + 1) & 1);
                            self.pattern(&mut data, 4, p);
                        }
                    }
                    self.items.push((SweepItem::Engine, data));
                }
            }
        }
    }

    /// The whole sweep, in the capture's order
    pub fn run(&mut self) {
        for swept in &SWEEP_TYPES {
            let kind = match *swept {
                Swept::Type(kind) => kind,
                Swept::Gone(length) => {
                    // (the last four of the nine patterns are random)
                    self.pattern(&mut Vec::new(), 4 * length, 5);
                    continue;
                }
            };
            let (shape, prefix) = sweep_shape(kind);
            for p in 0..9u32 {
                match shape {
                    SweepShape::Fixed => {
                        let mut data = self.header(kind.byte(), p);
                        self.pattern(&mut data, prefix - 4, p);
                        self.game(data);
                    }
                    SweepShape::Text { suffix } => {
                        for &length in &STRING_LENGTHS {
                            let mut data = self.header(kind.byte(), p);
                            self.pattern(&mut data, prefix - 4, p);
                            self.string(&mut data, length, p & 1);
                            let extension = lobby_extension(kind);
                            self.pattern(&mut data, suffix - extension.len() as u32, p);
                            data.extend_from_slice(extension);
                            self.game(data);
                        }
                    }
                    SweepShape::TheseUnits => {
                        let mut n = 0u32;
                        while n <= 63 {
                            let mut data = self.header(kind.byte(), p);
                            self.pattern(&mut data, 1, p);
                            data.extend_from_slice(&n.to_le_bytes());
                            self.pattern(&mut data, 4 * n, p);
                            self.game(data);
                            n += if n < 4 { 1 } else { 19 };
                        }
                    }
                    SweepShape::CivUpgrades => {
                        let mut n = 0u32;
                        while n <= 40 {
                            let mut data = self.header(kind.byte(), p);
                            self.pattern(&mut data, prefix - 4, p);
                            data.push(n as u8);
                            self.pattern(&mut data, 4 * n, p);
                            self.string(&mut data, STRING_LENGTHS[((n + p) % 8) as usize], p & 1);
                            self.game(data);
                            n += if n < 3 { 1 } else { 37 };
                        }
                    }
                    SweepShape::SelectUnits => {} // the box selection: in unit_lists (only CompressUnits' buffers decode)
                }
            }
        }
        self.unit_lists();
        // the box selection's other two types over one buffer each
        let (buffer, _) = Self::compress(&IDS[..5], 3);
        for kind in [Kind::AddUnitsToSelectedGroup, Kind::AddAndRemoveUnitsFromSelectedGroup] {
            let mut data = self.header(kind.byte(), 5);
            data.push(0x11);
            data.push(buffer.len() as u8);
            data.extend_from_slice(&buffer);
            self.game(data);
        }
        self.engine_sweep();
    }
}

/// The NMCU record's tag (the capture commits an `SweepItem::Compress` item's bytes under it)
pub const EE_NETMSG_SWEEP_NMCU: u32 = 0x55434d4e;

/// The sweep for the capture: each payload handed to `sink` in order (kind, bytes); no Rust state is borrowed
/// across the calls (the payloads are made first).
pub fn capture_sweep(mut sink: impl FnMut(SweepItem, &[u8])) {
    let mut sweep = Sweep::default();
    sweep.run();
    for (kind, data) in std::mem::take(&mut sweep.items) {
        sink(kind, &data);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stream_and_the_patterns() {
        let mut s = Sweep::default();
        // xorshift32 from 0x2545f491: the C++ capture's first draws
        let mut x: u32 = 0x2545f491;
        for _ in 0..4 {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            assert_eq!(s.next_random(), (x >> 8) as u8);
        }
        let mut d = Vec::new();
        s.pattern(&mut d, 3, 4);
        assert_eq!(d, vec![11, 48, 85]);
        let h = s.header(0x5a, 1);
        assert_eq!(h, vec![0xff, 0x5a, 0xff, 0xff]);
        let mut w = Vec::new();
        s.string(&mut w, 3, 0);
        assert_eq!(w, vec![5, 0, 0, 0, b'E', b'm', b'p', 0, 0]);
    }

    #[test]
    fn lobby_extensions_leave_the_original_string_suffix_lengths_intact() {
        let mut sweep = Sweep::default();
        sweep.run();
        for (ty, original_suffix) in [(Kind::FullGameOptions, 0), (Kind::FullPlayerInformation, 23)] {
            let prefix = sweep_shape(ty).1 as usize;
            let extension = lobby_extension(ty);
            let mut count = 0;
            for (kind, bytes) in &sweep.items {
                if *kind != SweepItem::Game || bytes[1] != ty.byte() {
                    continue;
                }
                let string = u32::from_le_bytes(bytes[prefix..prefix + 4].try_into().unwrap()) as usize;
                assert_eq!(&bytes[prefix + 4 + string + original_suffix..], extension);
                count += 1;
            }
            assert_eq!(count, 9 * STRING_LENGTHS.len());
        }
    }

    #[test]
    fn the_sweep_is_whole_and_in_order() {
        let mut s = Sweep::default();
        s.run();
        let count = |k| s.items.iter().filter(|i| i.0 == k).count();
        // five owners of 15 single ids, the empty list, all 15, 7 random lists, two over the limit
        assert_eq!(count(SweepItem::Compress), 5 * (1 + 15 + 1 + 7 + 2));
        assert!(count(SweepItem::Game) > 1000);
        assert!(count(SweepItem::Engine) > 200);
        // every NMCU record is followed by the selection message built from its buffer
        for (i, item) in s.items.iter().enumerate() {
            if item.0 == SweepItem::Compress {
                let next = &s.items[i + 1];
                assert_eq!(next.0, SweepItem::Game);
                assert_eq!(next.1[1], Kind::SelectUnits.byte());
            }
        }
        // the engine payloads come last, the first of type 0x20
        let first = s.items.iter().position(|i| i.0 == SweepItem::Engine).unwrap();
        assert!(s.items[first..].iter().all(|i| i.0 == SweepItem::Engine));
        assert_eq!(s.items[first].1[1], 0x20);
        // the same payloads every time
        let mut again = Sweep::default();
        again.run();
        assert_eq!(again.items, s.items);
    }
}
