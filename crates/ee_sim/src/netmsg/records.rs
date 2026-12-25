//! The game messages as one data class (`EEMRecord`, ee/EEMessage.h; RUST_PLAN R5b.4, game messages rounds 3 to 5): a
//! message is its layout's fixed members after the selection id, packed in wire order in a byte record, and beside the
//! record at most one string and at most one list or blob. Here is what each type is beyond its layout: its flags, its
//! label, its members that are not on the wire, its send-to-all-and-wait member and its response rule.

use crate::message_ids::GameMessageKind as Kind;
use crate::netmsg::classes;
use crate::netmsg::schema::{self, Field, MsgClass};

/// The record's room: at least the largest record type's fixed members after the selection id
/// (`EEMFullGameOptions`' 48 bytes).
pub const EE_NETMSG_RECORD_BYTES: usize = 64;

/// What answers a message (`IsResponse`): a message of this kind whose member `theirs` equals this one's member `mine`,
/// both 32-bit integers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Response<K> {
    pub kind: K,
    pub mine: u32,
    pub theirs: u32,
}

/// When the game may send a message of a type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sending {
    /// `GetCanSendWhilePaused`
    pub while_paused: bool,
    /// While the local player is out (`EEMessage::mCanSendWhenOut`; an imported message never).
    pub when_out: bool,
}

const PLAYING: Sending = Sending { while_paused: false, when_out: false };
const PAUSED: Sending = Sending { while_paused: true, when_out: false };
const WHEN_OUT: Sending = Sending { while_paused: false, when_out: true };
const ALWAYS: Sending = Sending { while_paused: true, when_out: true };

/// What a type of game message is.
#[derive(Debug)]
pub struct GameMessageType {
    pub class: &'static MsgClass,
    pub sending: Sending,
    /// `GetMessageLabel`
    pub label: &'static str,
    /// The members that are not on the wire; they follow the wire's in the record.
    locals: &'static [Field],
    /// The member that holds the send-to-all-and-wait id.
    pub wait_field: Option<u32>,
    pub response: Option<Response<Kind>>,
}

const fn rec(class: &'static MsgClass, sending: Sending, label: &'static str) -> GameMessageType {
    GameMessageType { class, sending, label, locals: &[], wait_field: None, response: None }
}

/// The box selections. The rectangle picked and the unit type stay off the wire: the scenario editor's lasso reads both
/// from its message.
const fn select_units(label: &'static str) -> GameMessageType {
    const LOCALS: &[Field] = &[Field::new("mRectangle", schema::Kind::Raw(16)), Field::new("mL30", schema::Kind::I32)];
    GameMessageType { locals: LOCALS, ..rec(classes::SELECT_UNITS, ALWAYS, label) }
}

/// The response answers this request's tick.
const LOAD_OR_SAVE_GAME: GameMessageType = GameMessageType {
    wait_field: Some(6),
    response: Some(Response { kind: Kind::LoadOrSaveGameResponse, mine: 3, theirs: 1 }),
    ..rec(classes::LOAD_OR_SAVE_GAME, ALWAYS, "Load or Save")
};

pub fn info(kind: Kind) -> &'static GameMessageType {
    match kind {
        Kind::PayTribute => const { &rec(classes::PAY_TRIBUTE, PAUSED, "Pay Tribute") },
        Kind::SelectUnit => const { &rec(classes::SELECT_UNIT, ALWAYS, "Select Unit") },
        Kind::AddUnitToSelectedGroup => {
            const { &rec(classes::ADD_UNIT_TO_SELECTED_GROUP, ALWAYS, "Add Unit To Selected Group") }
        }
        Kind::RemoveUnitFromSelectedGroup => {
            const { &rec(classes::REMOVE_UNIT_FROM_SELECTED_GROUP, ALWAYS, "Remove Unit From Selected Group") }
        }
        Kind::UnselectAllUnits => const { &rec(classes::UNSELECT_ALL_UNITS, ALWAYS, "Unselect All Units") },
        Kind::AttackUnit => const { &rec(classes::ATTACK_UNIT, PLAYING, "Attack Unit") },
        Kind::PathTo => const { &rec(classes::PATH_TO, PLAYING, "Path To") },
        Kind::SelectUnits => const { &select_units("Select Units") },
        Kind::AddUnitsToSelectedGroup => const { &select_units("Add Units To Selected Group") },
        Kind::AddAndRemoveUnitsFromSelectedGroup => const { &select_units("Remove Units From Selected Group") },
        Kind::GatherResource => const { &rec(classes::GATHER_RESOURCE, PLAYING, "Gather Resource") },
        Kind::ResearchTechnology => const { &rec(classes::RESEARCH_TECHNOLOGY, PLAYING, "Research Technology") },
        Kind::RemoveTechnology => const { &rec(classes::REMOVE_TECHNOLOGY, PLAYING, "Remove Technology") },
        Kind::SetWaterLevel => const { &rec(classes::SET_WATER_LEVEL, PLAYING, "Set Water Level") },
        Kind::MakeWorldVisible => const { &rec(classes::MAKE_WORLD_VISIBLE, PLAYING, "Make World Visible") },
        Kind::BuildUnit => const { &rec(classes::BUILD_UNIT, PLAYING, "Build Unit") },
        Kind::RepairUnit => const { &rec(classes::REPAIR_UNIT, PLAYING, "Repair Unit") },
        Kind::HaltSelectedGroup => const { &rec(classes::HALT_SELECTED_GROUP, PLAYING, "Halt Selected Group") },
        Kind::BuildWall => const { &rec(classes::BUILD_WALL, PLAYING, "Build Wall") },
        Kind::Chat => const { &rec(classes::CHAT, PLAYING, "Chat") },
        Kind::FullPlayerInformation => {
            const { &rec(classes::FULL_PLAYER_INFORMATION, PAUSED, "Full Player Information") }
        }
        Kind::KillUnit => const { &rec(classes::KILL_UNIT, PLAYING, "Delete Unit") },
        Kind::StartLoading => const { &rec(classes::START_LOADING, PAUSED, "Start Loading") },
        Kind::StartLoadingResponse => const { &rec(classes::START_LOADING_RESPONSE, ALWAYS, "Start Loading Response") },
        Kind::GameSpeed => const { &rec(classes::GAME_SPEED, PLAYING, "Game Speed") },
        Kind::GameOptions => const { &rec(classes::GAME_OPTIONS, PLAYING, "Game Options") },
        Kind::DropoffResource => const { &rec(classes::DROPOFF_RESOURCE, PLAYING, "Dropoff Resource") },
        Kind::ToggleDayNight => const { &rec(classes::TOGGLE_DAY_NIGHT, PLAYING, "Toggle Day/Night") },
        Kind::SnapToDaylight => const { &rec(classes::SNAP_TO_DAYLIGHT, PLAYING, "Snap to Daylight") },
        Kind::LoadOrSaveGame => const { &LOAD_OR_SAVE_GAME },
        Kind::ToggleCollisionDetection => {
            const { &rec(classes::TOGGLE_COLLISION_DETECTION, PLAYING, "Toggle Collision Detection") }
        }
        Kind::SetRallyGoal => const { &rec(classes::SET_RALLY_GOAL, PLAYING, "Set Rally Goal") },
        Kind::LoadTransport => const { &rec(classes::LOAD_TRANSPORT, PLAYING, "Load Unit(s) Into Transport") },
        Kind::UnloadTransport => const { &rec(classes::UNLOAD_TRANSPORT, PLAYING, "Unload Unit(s) From Transport") },
        Kind::PlayerSlotInfo => const { &rec(classes::PLAYER_SLOT_INFO, WHEN_OUT, "Player Slot Info") },
        Kind::HackANewUnit => const { &rec(classes::HACK_A_NEW_UNIT, PLAYING, "Hack A New Unit") },
        Kind::IncrementEpic => const { &rec(classes::INCREMENT_EPIC, PLAYING, "Increment Epic") },
        Kind::RecordFrames => const { &rec(classes::RECORD_FRAMES, PLAYING, "Record Frames") },
        Kind::CameraLocationInfo => const { &rec(classes::CAMERA_LOCATION_INFO, PLAYING, "Camera Location") },
        Kind::ZoomInfo => const { &rec(classes::ZOOM_INFO, PLAYING, "Zoom Info") },
        Kind::AttackPlayers => const { &rec(classes::ATTACK_PLAYERS, PLAYING, "Attack Players") },
        Kind::LoadUnitData => const { &rec(classes::LOAD_UNIT_DATA, PAUSED, "Load Unit Data") },
        Kind::AddPatrolPoint => const { &rec(classes::ADD_PATROL_POINT, PLAYING, "Add Patrol Point") },
        Kind::Patrol => const { &rec(classes::PATROL, PLAYING, "Patrol") },
        Kind::SelectPatrolGroup => const { &rec(classes::SELECT_PATROL_GROUP, PLAYING, "Select Patrol Group") },
        Kind::CastCalamity => const { &rec(classes::CAST_CALAMITY, PLAYING, "Cast Calamity") },
        Kind::AlwaysAddUnitToSelectedGroup => {
            const { &rec(classes::ADD_UNIT_TO_SELECTED_GROUP, ALWAYS, "Always Add Units To Selected Group") }
        }
        Kind::ImproveUnit => const { &rec(classes::IMPROVE_UNIT, PLAYING, "Upgrade Unit") },
        Kind::ChangeFormation => const { &rec(classes::CHANGE_FORMATION, PLAYING, "ChangeFormation") },
        Kind::Explore => const { &rec(classes::EXPLORE, PLAYING, "Explore") },
        Kind::UpdatePingStat => const { &rec(classes::UPDATE_PING_STAT, PAUSED, "Update Ping Stat") },
        Kind::LoadGarrison => const { &rec(classes::LOAD_GARRISON, PLAYING, "Load Unit(s) Into Garrison") },
        Kind::MigrationSlotInfo => const { &rec(classes::MIGRATION_SLOT_INFO, WHEN_OUT, "Migration Slot Info") },
        Kind::InGameChat => const { &rec(classes::IN_GAME_CHAT, ALWAYS, "In Game Chat") },
        Kind::CivUpgradesRequested => {
            const { &rec(classes::CIV_UPGRADES, PAUSED, "Civilization Builder requesting upgrades from server") }
        }
        Kind::CivUpgradesPurchased => {
            const { &rec(classes::CIV_UPGRADES, ALWAYS, "Civilization Builder upgrades validated and purchased from server") }
        }
        Kind::SetAirportCommand => const { &rec(classes::SET_AIRPORT_COMMAND, PLAYING, "Set Airport Command") },
        Kind::ReplantFarms => const { &rec(classes::REPLANT_FARMS, PLAYING, "Replant Farms") },
        Kind::SavedGroupAddSelection => {
            const { &rec(classes::SAVED_GROUP_ADD_SELECTION, ALWAYS, "Add Selection To Saved Group") }
        }
        Kind::SavedGroupCreate => const { &rec(classes::SAVED_GROUP_CREATE, PLAYING, "Create Saved Group") },
        Kind::SavedGroupSelect => const { &rec(classes::SAVED_GROUP_SELECT, ALWAYS, "Select Saved Group") },
        Kind::CheatCode => const { &rec(classes::CHEAT_CODE, PLAYING, "Cheat Code") },
        Kind::BuildGate => const { &rec(classes::BUILD_GATE, PLAYING, "Build Gate") },
        Kind::ClearAirportCommands => {
            const { &rec(classes::CLEAR_AIRPORT_COMMANDS, PLAYING, "Clear Airport Commands") }
        }
        Kind::EnterShiftMode => const { &rec(classes::ENTER_SHIFT_MODE, PLAYING, "Enter Shift Mode") },
        Kind::ExitShiftMode => const { &rec(classes::EXIT_SHIFT_MODE, PLAYING, "Exit Shift Mode") },
        Kind::StopActiveGroup => const { &rec(classes::STOP_ACTIVE_GROUP, PLAYING, "Stop Active Group") },
        Kind::RemoveImprovement => const { &rec(classes::REMOVE_IMPROVEMENT, PLAYING, "Remove Improvement") },
        Kind::LockUnlock => const { &rec(classes::LOCK_UNLOCK, PLAYING, "Lock Unlock") },
        Kind::ChangeSelectedUnitCollisionSphere => {
            const { &rec(classes::CHANGE_SELECTED_UNIT_COLLISION_SPHERE, PLAYING, "ChangeSelectedUnitCollisionSphere") }
        }
        Kind::IncrementRallyTimer => const { &rec(classes::INCREMENT_RALLY_TIMER, PLAYING, "Increment Rally Timer") },
        Kind::SmartFarmers => const { &rec(classes::SMART_FARMERS, PLAYING, "Smart Farmers") },
        Kind::ReturnToBase => const { &rec(classes::RETURN_TO_BASE, PLAYING, "Return To Base") },
        Kind::GameRestarting => const { &rec(classes::GAME_RESTARTING, ALWAYS, "Game Restarting") },
        Kind::HealUnit => const { &rec(classes::HEAL_UNIT, PLAYING, "Heal Unit") },
        Kind::SavedGroupClear => const { &rec(classes::SAVED_GROUP_CLEAR, PLAYING, "Clear Saved Group") },
        Kind::LoadPercent => const { &rec(classes::LOAD_PERCENT, PLAYING, "Load Percent") },
        Kind::ImmediateCargoUnload => {
            const { &rec(classes::IMMEDIATE_CARGO_UNLOAD, PLAYING, "Immediate Cargo Unload") }
        }
        Kind::SelectTheseUnits => const { &rec(classes::SELECT_THESE_UNITS, ALWAYS, "Select These Units") },
        Kind::LoadMainScreen => const { &rec(classes::LOAD_MAIN_SCREEN, ALWAYS, "Load Main Screen") },
        Kind::LoadMainScreenResponse => {
            const { &rec(classes::LOAD_MAIN_SCREEN_RESPONSE, ALWAYS, "Load Main Screen Response") }
        }
        Kind::SetDiplomaticStance => const { &rec(classes::SET_DIPLOMATIC_STANCE, PAUSED, "Set Diplomatic Stance") },
        Kind::LoadOrSaveGameResponse => {
            const { &rec(classes::LOAD_OR_SAVE_GAME_RESPONSE, ALWAYS, "Load or Save Repsponse") }
        }
        Kind::AddRemoveResources => const { &rec(classes::ADD_REMOVE_RESOURCES, PAUSED, "Add Remove Resources") },
        Kind::SendFlare => const { &rec(classes::SEND_FLARE, PLAYING, "Send Flare") },
        Kind::EndCinematic => const { &rec(classes::END_CINEMATIC, PLAYING, "End Cinematic") },
        Kind::SetUnitBehavior => const { &rec(classes::SET_UNIT_BEHAVIOR, PLAYING, "Set Unit Behavior") },
        Kind::AttackGround => const { &rec(classes::ATTACK_GROUND, PLAYING, "Attack Ground") },
        Kind::ScrambleAircraft => const { &rec(classes::SCRAMBLE_AIRCRAFT, PLAYING, "Scramble Aircraft") },
        Kind::SelectPlayerChatType => {
            const { &rec(classes::SELECT_PLAYER_CHAT_TYPE, PAUSED, "Select Player Chat Type") }
        }
        Kind::SelectCustomPlayerForChat => {
            const { &rec(classes::SELECT_CUSTOM_PLAYER_FOR_CHAT, PAUSED, "Select Custom Player For Chat") }
        }
        Kind::Resign => const { &rec(classes::RESIGN, ALWAYS, "Resign") },
        Kind::Disband => const { &rec(classes::DISBAND, PLAYING, "Disband") },
        Kind::SelfDestruct => const { &rec(classes::SELF_DESTRUCT, PLAYING, "Self Destruct") },
        Kind::ReportStatistics => const { &rec(classes::REPORT_STATISTICS, PLAYING, "Report Statistics") },
        Kind::CivTimerExpired => const { &rec(classes::CIV_TIMER_EXPIRED, PLAYING, "Civ Timer Expired") },
        Kind::LagStatus => const { &rec(classes::LAG_STATUS, WHEN_OUT, "Lag Status") },
        Kind::FullGameOptions => const { &rec(classes::FULL_GAME_OPTIONS, PLAYING, "Full Game Options") },
        Kind::PlayerInformation => const { &rec(classes::PLAYER_INFORMATION, PAUSED, "Player Information") },
        Kind::PackUnpack => const { &rec(classes::PACK_UNPACK, PLAYING, "Pack Unpack") },
        Kind::GoFanatic => const { &rec(classes::GO_FANATIC, PLAYING, "Go Fanatic") },
        Kind::JitManufacturing => const { &rec(classes::JIT_MANUFACTURING, PLAYING, "JIT Manufacturing") },
        Kind::ExchangeResources => const { &rec(classes::EXCHANGE_RESOURCES, PLAYING, "Exchange Resources") },
        Kind::ComputerAi => const { &rec(classes::COMPUTER_AI, PLAYING, "Computer AI") },
        Kind::ModCommand => const { &rec(classes::MOD_COMMAND, PLAYING, "Mod Command") },
        Kind::VoiceLengths => const { &rec(classes::VOICE_LENGTHS, ALWAYS, "Voice Lengths") },
    }
}

/// What a member of a record is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldKind {
    /// U8, U16, I32, U32: a sender's value is truncated to its size.
    Integer,
    /// A sender's value is stored as value != 0.
    Bool,
    Float,
    /// A `GE2DPoint` (two floats).
    Point,
    /// A `GEVector` (three floats).
    Vector,
    /// The type's string, kept beside the record: size 0. An engine message has up to two, and `offset` is which.
    Text,
    /// The type's list, kept beside the record: `size` is one record's.
    List,
    /// The type's blob, kept beside the record, as many bytes as the member before it says: size 1.
    Blob,
    /// Plain bytes (the box selection's rectangle).
    Raw,
    /// A communications tick's players' inputs, kept beside the record: size 0.
    Inputs,
}

/// A record member: what it is, its offset in the record and its size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordField {
    pub kind: FieldKind,
    pub offset: usize,
    pub size: usize,
}

/// A fixed numeric argument supplied by the local AI or the network sender.
/// The record layout determines the conversion and the number of low bytes.
#[derive(Clone, Copy)]
pub enum NumericValue {
    Integer(i64),
    Floats([f32; 3]),
}

impl NumericValue {
    pub fn forms(self) -> (i64, f32, bool) {
        match self {
            Self::Integer(i) => (i, i as f32, i != 0),
            Self::Floats([x, ..]) => (x as i64, x, x != 0.0),
        }
    }

    pub fn write(self, field: RecordField, record: &mut [u8]) -> bool {
        let RecordField { offset: start, size, .. } = field;
        let (integer, float, boolean) = self.forms();
        match field.kind {
            FieldKind::Integer => {
                record[start..start + size].copy_from_slice(&integer.to_le_bytes()[..size]);
            }
            FieldKind::Bool => record[start] = u8::from(boolean),
            FieldKind::Float => record[start..start + 4].copy_from_slice(&float.to_le_bytes()),
            FieldKind::Point | FieldKind::Vector => {
                let xyz = match self {
                    Self::Integer(_) => [0.; 3],
                    Self::Floats(values) => values,
                };
                for (chunk, x) in record[start..start + size].as_chunks_mut::<4>().0.iter_mut().zip(xyz) {
                    chunk.copy_from_slice(&x.to_le_bytes());
                }
            }
            _ => return false,
        }
        true
    }
}

impl From<schema::Kind> for FieldKind {
    fn from(kind: schema::Kind) -> Self {
        use schema::Kind as Wire;
        match kind {
            Wire::U8 | Wire::U16 | Wire::I32 | Wire::U32 => Self::Integer,
            Wire::Bool => Self::Bool,
            Wire::F32 => Self::Float,
            Wire::Point2 => Self::Point,
            Wire::Vec3 => Self::Vector,
            Wire::WStr => Self::Text,
            Wire::Records8(_) | Wire::Records32(_) => Self::List,
            Wire::Blob => Self::Blob,
            Wire::Raw(_) => Self::Raw,
            Wire::Inputs => Self::Inputs,
        }
    }
}

/// The size a member reports (a list's: one record's; a blob's: 1; a string's: 0).
fn field_size(kind: schema::Kind) -> usize {
    match kind {
        schema::Kind::Records8(n) | schema::Kind::Records32(n) => n as usize,
        schema::Kind::Blob => 1,
        fixed => fixed.fixed_size().unwrap_or(0),
    }
}

/// Member `index` of `fields`, which lie in the record one after the other.
pub(super) fn member(mut fields: impl Iterator<Item = &'static Field>, index: usize) -> Option<RecordField> {
    // (what is kept beside the record takes no room in it)
    let offset = fields.by_ref().take(index).filter_map(|field| field.kind.fixed_size()).sum();
    let kind = fields.next()?.kind;
    Some(RecordField { kind: kind.into(), offset, size: field_size(kind) })
}

/// Member `index` of a type's record (1 = the first after the selection id, which is not in the record): the wire's,
/// then the type's locals. `None` past the last.
pub fn record_member(kind: Kind, index: u32) -> Option<RecordField> {
    let info = info(kind);
    member(info.class.fields[1..].iter().chain(info.locals), (index as usize).checked_sub(1)?)
}

/// What the capture's sweep puts after a type's first fixed members (EEMessageCapture.cpp's NMSW payloads).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SweepShape {
    /// The fixed members only.
    Fixed,
    /// A string, then fixed members of so many bytes.
    Text { suffix: u32 },
    /// The unit id list (a u32 count).
    TheseUnits,
    /// The upgrades (a u8 count), then a string.
    CivUpgrades,
    /// The box selection's blob (swept by its own cases: only compressed buffers decode).
    SelectUnits,
}

/// The sweep shape of a type, and the bytes before its variable member with the 4-byte header (a fixed type's whole
/// size).
pub(super) fn sweep_shape(kind: Kind) -> (SweepShape, u32) {
    let fields = info(kind).class.fields;
    let fixed = |fields: &[Field]| fields.iter().filter_map(|f| f.kind.fixed_size()).sum::<usize>() as u32;
    let variable = fields.iter().position(|f| f.kind.fixed_size().is_none());
    let shape = match variable.map(|v| fields[v].kind) {
        None => SweepShape::Fixed,
        Some(schema::Kind::WStr) => {
            SweepShape::Text { suffix: fixed(fields) - fixed(&fields[..variable.unwrap_or(0)]) }
        }
        Some(schema::Kind::Records32(_)) => SweepShape::TheseUnits,
        Some(schema::Kind::Records8(_)) => SweepShape::CivUpgrades,
        Some(_) => SweepShape::SelectUnits,
    };
    (shape, 4 + fixed(&fields[..variable.unwrap_or(fields.len())]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_record_s_fixed_members_fit() {
        for kind in Kind::ALL {
            let info = info(kind);
            let c = info.class;
            // EEMChangeFormation's import stops before its flag (the record keeps it 0)
            if kind != Kind::ChangeFormation {
                assert_eq!(c.import_fields, c.fields.len(), "{}", c.name);
            }
            let kinds: Vec<FieldKind> = c.fields[1..].iter().map(|f| f.kind.into()).collect();
            assert!(kinds.iter().filter(|&&f| f == FieldKind::Text).count() <= 1, "{}", c.name);
            assert!(kinds.iter().filter(|f| matches!(f, FieldKind::List | FieldKind::Blob)).count() <= 1, "{}", c.name);
            assert!(!kinds.contains(&FieldKind::Inputs), "{}", c.name);
            let size: usize = c.fields[1..].iter().chain(info.locals).filter_map(|f| f.kind.fixed_size()).sum();
            assert!(size <= EE_NETMSG_RECORD_BYTES, "{}", c.name);
            assert!(!info.label.is_empty() && !info.label.contains('\0'));
            assert_eq!(record_member(kind, 0), None);
            let members = c.fields.len() - 1 + info.locals.len();
            for i in 1..=members as u32 {
                assert!(record_member(kind, i).is_some(), "{}", c.name);
            }
            assert_eq!(record_member(kind, members as u32 + 1), None);
        }
    }

    fn at(kind: FieldKind, offset: usize, size: usize) -> Option<RecordField> {
        Some(RecordField { kind, offset, size })
    }

    #[test]
    fn layouts_flags_and_labels() {
        use FieldKind::*;
        // food, gold, iron, stone, wood, receiver
        assert_eq!(record_member(Kind::PayTribute, 6), at(Integer, 20, 1));
        assert_eq!(info(Kind::PayTribute).sending, PAUSED);
        // the point first
        let f = |i| record_member(Kind::SetAirportCommand, i);
        assert_eq!((f(1), f(2)), (at(Point, 0, 8), at(Integer, 8, 4)));
        assert_eq!(record_member(Kind::CameraLocationInfo, 1).unwrap().kind, Vector);
        assert_eq!(record_member(Kind::ReturnToBase, 2).unwrap().kind, Bool);
        assert_eq!(record_member(Kind::GameSpeed, 1).unwrap().kind, Float);
        // facing, x, y, then four flags
        let p = |i| record_member(Kind::PathTo, i);
        assert_eq!((p(1), p(3), p(7), p(8)), (at(Float, 0, 4), at(Float, 8, 4), at(Bool, 15, 1), None));
        // two points, the technology, the player (the largest order: 24 bytes)
        assert_eq!(record_member(Kind::BuildWall, 4), at(Integer, 20, 4));
        // the flag is a member the import leaves 0
        assert_eq!(record_member(Kind::ChangeFormation, 2).unwrap().kind, Bool);
        assert_eq!(classes::CHANGE_FORMATION.import_fields, 2);
        // the class, the tile, the player
        let h = |i| record_member(Kind::HackANewUnit, i);
        assert_eq!((h(2), h(3)), (at(Point, 4, 8), at(Integer, 12, 1)));
        assert_eq!(info(Kind::KillUnit).sending, PLAYING);
        assert_eq!(info(Kind::AlwaysAddUnitToSelectedGroup).sending, ALWAYS);
        // the player, slot, firewall, then the address
        let s = |i| record_member(Kind::PlayerSlotInfo, i);
        assert_eq!((s(3), s(4), s(5)), (at(Bool, 2, 1), at(Text, 3, 0), None));
        // the name between the loaded type and the ping, which follows the three integers
        let f = |i| record_member(Kind::FullPlayerInformation, i);
        assert_eq!((f(4).unwrap().kind, f(5)), (Text, at(Float, 12, 4)));
        assert_eq!(info(Kind::FullPlayerInformation).sending, PAUSED);
        assert_eq!(info(Kind::InGameChat).sending, ALWAYS);
        assert_eq!(record_member(Kind::FullGameOptions, 18).unwrap().offset, 44); // the last fixed member
        assert_eq!(info(Kind::StartLoadingResponse).sending, ALWAYS);
        assert_eq!(info(Kind::MigrationSlotInfo).sending, WHEN_OUT);
        for (kind, label) in [
            (Kind::PayTribute, "Pay Tribute"),
            (Kind::PathTo, "Path To"),
            (Kind::KillUnit, "Delete Unit"),
            (Kind::AddUnitToSelectedGroup, "Add Unit To Selected Group"),
            (Kind::AlwaysAddUnitToSelectedGroup, "Always Add Units To Selected Group"),
            (Kind::EndCinematic, "End Cinematic"),
        ] {
            assert_eq!(info(kind).label, label);
        }
        assert_eq!(info(Kind::SelectUnit).sending, ALWAYS);
    }

    #[test]
    fn lists_blobs_locals_and_rules() {
        use FieldKind::*;
        // the box selections: the count, the blob, then the rectangle and the unit type off the wire
        let selections = [Kind::SelectUnits, Kind::AddUnitsToSelectedGroup, Kind::AddAndRemoveUnitsFromSelectedGroup];
        for kind in selections {
            assert_eq!((info(kind).class.name, info(kind).sending), ("EEMSelectUnits", ALWAYS));
            let members = [1, 2, 3, 4, 5].map(|i| record_member(kind, i));
            assert_eq!(members, [at(Integer, 0, 1), at(Blob, 1, 1), at(Raw, 1, 16), at(Integer, 17, 4), None]);
            assert_eq!(info(kind).class.fields.len(), 3);
        }
        // the id list: 4-byte records
        assert_eq!(record_member(Kind::SelectTheseUnits, 1), at(List, 0, 4));
        assert_eq!(info(Kind::SelectTheseUnits).sending, ALWAYS);
        // the upgrades: the player, the name string, the upgrades, the name; only the purchase may be sent while out
        assert_eq!(record_member(Kind::CivUpgradesPurchased, 3).unwrap().kind, List);
        assert_eq!(record_member(Kind::CivUpgradesPurchased, 4), at(Text, 5, 0));
        assert_eq!(info(Kind::CivUpgradesRequested).sending, PAUSED);
        assert_eq!(info(Kind::CivUpgradesPurchased).sending, ALWAYS);
        // the load or save request: the tick at 2, the wait id at 11, the file name; its rules
        let request = |i| record_member(Kind::LoadOrSaveGame, i);
        assert_eq!((request(3), request(6)), (at(Integer, 2, 4), at(Integer, 11, 4)));
        assert_eq!(request(7).unwrap().kind, Text);
        for kind in Kind::ALL {
            let rules = (info(kind).wait_field, info(kind).response);
            let answer = Response { kind: Kind::LoadOrSaveGameResponse, mine: 3, theirs: 1 };
            let wanted = if kind == Kind::LoadOrSaveGame { (Some(6), Some(answer)) } else { (None, None) };
            assert_eq!(rules, wanted, "{kind:?}");
        }
        // the start: the humans, then the seed (the legacy harness writes it at record offset 1)
        assert_eq!(record_member(Kind::StartLoading, 2), at(Integer, 1, 4));
        assert_eq!(info(Kind::StartLoading).sending, PAUSED);
    }

    #[test]
    fn the_sweep_shapes_are_the_capture_tables() {
        use SweepShape::*;
        // the capture's table before round 5 (type, shape, prefix): the unit id list's prefix (unused) was 9
        let table = [
            (Kind::AddAndRemoveUnitsFromSelectedGroup, SelectUnits, 6),
            (Kind::AddPatrolPoint, Fixed, 13),
            (Kind::AddRemoveResources, Fixed, 18),
            (Kind::AddUnitsToSelectedGroup, SelectUnits, 6),
            (Kind::AddUnitToSelectedGroup, Fixed, 9),
            (Kind::AlwaysAddUnitToSelectedGroup, Fixed, 9),
            (Kind::AttackGround, Fixed, 13),
            (Kind::AttackPlayers, Fixed, 10),
            (Kind::AttackUnit, Fixed, 11),
            (Kind::BuildGate, Fixed, 25),
            (Kind::BuildUnit, Fixed, 18),
            (Kind::BuildWall, Fixed, 29),
            (Kind::CameraLocationInfo, Fixed, 17),
            (Kind::CastCalamity, Fixed, 25),
            (Kind::ChangeSelectedUnitCollisionSphere, Fixed, 6),
            (Kind::ChangeFormation, Fixed, 10),
            (Kind::Chat, Text { suffix: 0 }, 6),
            (Kind::CheatCode, Fixed, 13),
            (Kind::CivTimerExpired, Fixed, 6),
            (Kind::CivUpgradesPurchased, CivUpgrades, 10),
            (Kind::CivUpgradesRequested, CivUpgrades, 10),
            (Kind::ClearAirportCommands, Fixed, 5),
            (Kind::Disband, Fixed, 5),
            (Kind::DropoffResource, Fixed, 9),
            (Kind::EnterShiftMode, Fixed, 9),
            (Kind::ExitShiftMode, Fixed, 9),
            (Kind::Explore, Fixed, 5),
            (Kind::FullGameOptions, Text { suffix: 1 }, 53), // port: + Lock Difficulty (1)
            (Kind::GameOptions, Text { suffix: 0 }, 13),
            (Kind::GameRestarting, Fixed, 5),
            (Kind::GameSpeed, Fixed, 9),
            (Kind::GatherResource, Fixed, 10),
            (Kind::GoFanatic, Fixed, 5),
            (Kind::HackANewUnit, Fixed, 18),
            (Kind::HaltSelectedGroup, Fixed, 5),
            (Kind::HealUnit, Fixed, 9),
            (Kind::ImmediateCargoUnload, Fixed, 14),
            (Kind::IncrementEpic, Fixed, 5),
            (Kind::IncrementRallyTimer, Fixed, 6),
            (Kind::InGameChat, Text { suffix: 0 }, 5),
            (Kind::JitManufacturing, Fixed, 5),
            (Kind::KillUnit, Fixed, 6),
            (Kind::LagStatus, Fixed, 8),
            (Kind::LoadMainScreen, Fixed, 6),
            (Kind::LoadMainScreenResponse, Fixed, 7),
            (Kind::LoadOrSaveGame, Text { suffix: 0 }, 20),
            (Kind::LoadOrSaveGameResponse, Fixed, 9),
            (Kind::LoadPercent, Fixed, 13),
            (Kind::LoadUnitData, Fixed, 10),
            (Kind::LoadGarrison, Fixed, 14),
            (Kind::LoadTransport, Fixed, 14),
            (Kind::LockUnlock, Fixed, 6),
            (Kind::PackUnpack, Fixed, 6),
            (Kind::UnloadTransport, Fixed, 17),
            (Kind::MakeWorldVisible, Fixed, 5),
            (Kind::MigrationSlotInfo, Fixed, 7),
            (Kind::PathTo, Fixed, 21),
            (Kind::Patrol, Fixed, 9),
            (Kind::PayTribute, Fixed, 26),
            (Kind::FullPlayerInformation, Text { suffix: 27 }, 17), // port: + the computer difficulty (4)
            (Kind::PlayerInformation, Fixed, 21),
            (Kind::PlayerSlotInfo, Text { suffix: 0 }, 8),
            (Kind::RecordFrames, Fixed, 6),
            (Kind::RemoveUnitFromSelectedGroup, Fixed, 9),
            (Kind::RepairUnit, Fixed, 10),
            (Kind::ReplantFarms, Fixed, 9),
            (Kind::RemoveTechnology, Fixed, 15),
            (Kind::RemoveImprovement, Fixed, 13),
            (Kind::ResearchTechnology, Fixed, 14),
            (Kind::ReportStatistics, Fixed, 13),
            (Kind::Resign, Fixed, 5),
            (Kind::ReturnToBase, Fixed, 10),
            (Kind::SavedGroupAddSelection, Fixed, 6),
            (Kind::SavedGroupClear, Fixed, 6),
            (Kind::SavedGroupCreate, Fixed, 6),
            (Kind::SavedGroupSelect, Fixed, 7),
            (Kind::ScrambleAircraft, Fixed, 17),
            (Kind::SelectCustomPlayerForChat, Fixed, 10),
            (Kind::SelectPatrolGroup, Fixed, 9),
            (Kind::SelectPlayerChatType, Fixed, 9),
            (Kind::SelectTheseUnits, TheseUnits, 5),
            (Kind::SelectUnit, Fixed, 9),
            (Kind::SelectUnits, SelectUnits, 6),
            (Kind::SelfDestruct, Fixed, 5),
            (Kind::SendFlare, Fixed, 13),
            (Kind::SetAirportCommand, Fixed, 22),
            (Kind::SetDiplomaticStance, Fixed, 13),
            (Kind::SetRallyGoal, Fixed, 22),
            (Kind::SetWaterLevel, Fixed, 6),
            (Kind::SmartFarmers, Fixed, 10),
            (Kind::StartLoading, Fixed, 10),
            (Kind::StartLoadingResponse, Fixed, 8),
            (Kind::StopActiveGroup, Fixed, 5),
            (Kind::SnapToDaylight, Fixed, 5),
            (Kind::ToggleCollisionDetection, Fixed, 13),
            (Kind::ToggleDayNight, Fixed, 5),
            (Kind::UnselectAllUnits, Fixed, 5),
            (Kind::UpdatePingStat, Fixed, 10),
            (Kind::ImproveUnit, Fixed, 13),
            (Kind::ZoomInfo, Fixed, 9),
            (Kind::SetUnitBehavior, Fixed, 9),
            (Kind::ExchangeResources, Fixed, 11),
        ];
        for (kind, shape, prefix) in table {
            assert_eq!(sweep_shape(kind), (shape, prefix), "{kind:?}");
        }
    }
}
