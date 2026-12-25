//! The messages of the game and of the network engine, by the type byte they begin with.

pub use ee_base::engine_message::EngineMessageKind;

/// The type of a game message. The byte is on the wire, in the input tapes and in the logs. 0x41, 0x42, 0x43, 0x46 and
/// 0x47 stay free: they were the votes on edicts, which nothing in the game started.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum GameMessageKind {
    PayTribute = 0x44,
    SelectUnit = 0x48,
    AddUnitToSelectedGroup = 0x49,
    RemoveUnitFromSelectedGroup = 0x4a,
    UnselectAllUnits = 0x4b,
    AttackUnit = 0x4c,
    PathTo = 0x4d,
    SelectUnits = 0x4e,
    AddUnitsToSelectedGroup = 0x4f,
    AddAndRemoveUnitsFromSelectedGroup = 0x50,
    GatherResource = 0x51,
    ResearchTechnology = 0x52,
    RemoveTechnology = 0x53,
    SetWaterLevel = 0x54,
    MakeWorldVisible = 0x55,
    BuildUnit = 0x56,
    RepairUnit = 0x57,
    HaltSelectedGroup = 0x58,
    BuildWall = 0x59,
    Chat = 0x5a,
    FullPlayerInformation = 0x5b,
    KillUnit = 0x5c,
    StartLoading = 0x5d,
    StartLoadingResponse = 0x5e,
    GameSpeed = 0x5f,
    GameOptions = 0x60,
    DropoffResource = 0x61,
    ToggleDayNight = 0x62,
    SnapToDaylight = 0x63,
    LoadOrSaveGame = 0x64,
    ToggleCollisionDetection = 0x65,
    SetRallyGoal = 0x66,
    LoadTransport = 0x67,
    UnloadTransport = 0x68,
    PlayerSlotInfo = 0x6a,
    HackANewUnit = 0x6b,
    IncrementEpic = 0x6c,
    RecordFrames = 0x6d,
    CameraLocationInfo = 0x6e,
    ZoomInfo = 0x6f,
    AttackPlayers = 0x70,
    LoadUnitData = 0x71,
    AddPatrolPoint = 0x72,
    Patrol = 0x73,
    SelectPatrolGroup = 0x74,
    CastCalamity = 0x75,
    AlwaysAddUnitToSelectedGroup = 0x76,
    ImproveUnit = 0x77,
    ChangeFormation = 0x78,
    Explore = 0x79,
    UpdatePingStat = 0x7a,
    LoadGarrison = 0x7b,
    MigrationSlotInfo = 0x7c,
    InGameChat = 0x7d,
    CivUpgradesRequested = 0x7e,
    CivUpgradesPurchased = 0x7f,
    SetAirportCommand = 0x80,
    ReplantFarms = 0x81,
    SavedGroupAddSelection = 0x82,
    SavedGroupCreate = 0x83,
    SavedGroupSelect = 0x84,
    CheatCode = 0x85,
    BuildGate = 0x86,
    ClearAirportCommands = 0x87,
    EnterShiftMode = 0x88,
    ExitShiftMode = 0x89,
    StopActiveGroup = 0x8a,
    RemoveImprovement = 0x8b,
    LockUnlock = 0x8c,
    ChangeSelectedUnitCollisionSphere = 0x8d,
    IncrementRallyTimer = 0x8e,
    SmartFarmers = 0x8f,
    ReturnToBase = 0x90,
    GameRestarting = 0x91,
    HealUnit = 0x92,
    SavedGroupClear = 0x93,
    LoadPercent = 0x94,
    ImmediateCargoUnload = 0x95,
    SelectTheseUnits = 0x96,
    LoadMainScreen = 0x97,
    LoadMainScreenResponse = 0x98,
    SetDiplomaticStance = 0x99,
    LoadOrSaveGameResponse = 0x9a,
    AddRemoveResources = 0x9b,
    SendFlare = 0x9c,
    /// Never taken from a packet or a tick that came over the network, as in the original.
    EndCinematic = 0x9d,
    SetUnitBehavior = 0x9e,
    AttackGround = 0x9f,
    ScrambleAircraft = 0xa0,
    SelectPlayerChatType = 0xa1,
    SelectCustomPlayerForChat = 0xa2,
    Resign = 0xa3,
    Disband = 0xa4,
    SelfDestruct = 0xa5,
    ReportStatistics = 0xa6,
    CivTimerExpired = 0xa7,
    LagStatus = 0xa8,
    FullGameOptions = 0xa9,
    PlayerInformation = 0xaa,
    PackUnpack = 0xab,
    GoFanatic = 0xac,
    JitManufacturing = 0xad,
    ExchangeResources = 0xae,
    /// The port's: another AI or difficulty for a computer player.
    ComputerAi = 0xaf,
    /// The port's: a mod's command (`ee_data::mod_commands`).
    ModCommand = 0xb0,
    /// The port's: the host's lengths of a scenario's voices (`scenario::shared_messages`).
    VoiceLengths = 0xb1,
}

impl GameMessageKind {
    pub const ALL: [Self; 106] = [
        Self::PayTribute,
        Self::SelectUnit,
        Self::AddUnitToSelectedGroup,
        Self::RemoveUnitFromSelectedGroup,
        Self::UnselectAllUnits,
        Self::AttackUnit,
        Self::PathTo,
        Self::SelectUnits,
        Self::AddUnitsToSelectedGroup,
        Self::AddAndRemoveUnitsFromSelectedGroup,
        Self::GatherResource,
        Self::ResearchTechnology,
        Self::RemoveTechnology,
        Self::SetWaterLevel,
        Self::MakeWorldVisible,
        Self::BuildUnit,
        Self::RepairUnit,
        Self::HaltSelectedGroup,
        Self::BuildWall,
        Self::Chat,
        Self::FullPlayerInformation,
        Self::KillUnit,
        Self::StartLoading,
        Self::StartLoadingResponse,
        Self::GameSpeed,
        Self::GameOptions,
        Self::DropoffResource,
        Self::ToggleDayNight,
        Self::SnapToDaylight,
        Self::LoadOrSaveGame,
        Self::ToggleCollisionDetection,
        Self::SetRallyGoal,
        Self::LoadTransport,
        Self::UnloadTransport,
        Self::PlayerSlotInfo,
        Self::HackANewUnit,
        Self::IncrementEpic,
        Self::RecordFrames,
        Self::CameraLocationInfo,
        Self::ZoomInfo,
        Self::AttackPlayers,
        Self::LoadUnitData,
        Self::AddPatrolPoint,
        Self::Patrol,
        Self::SelectPatrolGroup,
        Self::CastCalamity,
        Self::AlwaysAddUnitToSelectedGroup,
        Self::ImproveUnit,
        Self::ChangeFormation,
        Self::Explore,
        Self::UpdatePingStat,
        Self::LoadGarrison,
        Self::MigrationSlotInfo,
        Self::InGameChat,
        Self::CivUpgradesRequested,
        Self::CivUpgradesPurchased,
        Self::SetAirportCommand,
        Self::ReplantFarms,
        Self::SavedGroupAddSelection,
        Self::SavedGroupCreate,
        Self::SavedGroupSelect,
        Self::CheatCode,
        Self::BuildGate,
        Self::ClearAirportCommands,
        Self::EnterShiftMode,
        Self::ExitShiftMode,
        Self::StopActiveGroup,
        Self::RemoveImprovement,
        Self::LockUnlock,
        Self::ChangeSelectedUnitCollisionSphere,
        Self::IncrementRallyTimer,
        Self::SmartFarmers,
        Self::ReturnToBase,
        Self::GameRestarting,
        Self::HealUnit,
        Self::SavedGroupClear,
        Self::LoadPercent,
        Self::ImmediateCargoUnload,
        Self::SelectTheseUnits,
        Self::LoadMainScreen,
        Self::LoadMainScreenResponse,
        Self::SetDiplomaticStance,
        Self::LoadOrSaveGameResponse,
        Self::AddRemoveResources,
        Self::SendFlare,
        Self::EndCinematic,
        Self::SetUnitBehavior,
        Self::AttackGround,
        Self::ScrambleAircraft,
        Self::SelectPlayerChatType,
        Self::SelectCustomPlayerForChat,
        Self::Resign,
        Self::Disband,
        Self::SelfDestruct,
        Self::ReportStatistics,
        Self::CivTimerExpired,
        Self::LagStatus,
        Self::FullGameOptions,
        Self::PlayerInformation,
        Self::PackUnpack,
        Self::GoFanatic,
        Self::JitManufacturing,
        Self::ExchangeResources,
        Self::ComputerAi,
        Self::ModCommand,
        Self::VoiceLengths,
    ];

    /// The type a byte names, `None` for an engine message's and for one that names none.
    pub fn from_byte(byte: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.byte() == byte)
    }

    pub const fn byte(self) -> u8 {
        self as u8
    }

    /// Whether a message of the type is taken from the network's bytes.
    pub fn is_received(self) -> bool {
        self != Self::EndCinematic
    }
}

/// The type of any message.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MessageKind {
    Engine(EngineMessageKind),
    Game(GameMessageKind),
}

impl MessageKind {
    pub fn from_byte(byte: u8) -> Option<Self> {
        let game = || GameMessageKind::from_byte(byte).map(Self::Game);
        EngineMessageKind::from_byte(byte).map(Self::Engine).or_else(game)
    }

    pub const fn byte(self) -> u8 {
        match self {
            Self::Engine(kind) => kind.byte(),
            Self::Game(kind) => kind.byte(),
        }
    }

    /// The game's type, `None` for an engine message's.
    pub const fn game(self) -> Option<GameMessageKind> {
        match self {
            Self::Engine(_) => None,
            Self::Game(kind) => Some(kind),
        }
    }
}

impl From<EngineMessageKind> for MessageKind {
    fn from(kind: EngineMessageKind) -> Self {
        Self::Engine(kind)
    }
}

impl From<GameMessageKind> for MessageKind {
    fn from(kind: GameMessageKind) -> Self {
        Self::Game(kind)
    }
}

#[cfg(test)]
mod tests {
    use super::{GameMessageKind as Game, *};

    #[test]
    fn the_ids_keep_their_numbers() {
        let numbered = [
            (Game::PayTribute, 0x44),
            (Game::SelectUnit, 0x48),
            (Game::EndCinematic, 0x9d),
            (Game::ExchangeResources, 0xae),
            (Game::ComputerAi, 0xaf),
            (Game::ModCommand, 0xb0),
            (Game::VoiceLengths, 0xb1),
        ];
        for (kind, byte) in numbered {
            assert_eq!((kind.byte(), Game::from_byte(byte)), (byte, Some(kind)));
        }
        let known: Vec<u8> = (0..=u8::MAX).filter(|&byte| Game::from_byte(byte).is_some()).collect();
        let bytes: Vec<u8> = (0x44..=0xb1).filter(|byte| ![0x45, 0x46, 0x47, 0x69].contains(byte)).collect();
        assert_eq!(known, bytes);
        assert_eq!(Game::ALL.map(Game::byte).as_slice(), bytes);
    }

    #[test]
    fn a_byte_names_a_message_of_the_game_or_of_the_engine() {
        for byte in 0..=u8::MAX {
            let kind = MessageKind::from_byte(byte);
            let (engine, game) = (EngineMessageKind::from_byte(byte), Game::from_byte(byte));
            assert!(engine.is_none() || game.is_none());
            assert_eq!(kind, engine.map(MessageKind::Engine).or(game.map(MessageKind::Game)));
            assert!(kind.is_none_or(|kind| kind.byte() == byte));
        }
    }
}
