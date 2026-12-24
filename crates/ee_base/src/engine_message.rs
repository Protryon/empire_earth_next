//! The network engine's own messages, by the type byte they begin with. The game's messages have other numbers
//! (`ee_sim::message_ids`).

/// The type of an engine message. The byte is on the wire.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum EngineMessageKind {
    AddPlayer = 0x20,
    AddPlayerResponse = 0x21,
    ClientConnectionRequest = 0x22,
    ClientConnectionRequestResponse = 0x23,
    ClientDisconnectionNotification = 0x24,
    ClientDisconnectionNotificationResponse = 0x25,
    CommunicationsTick = 0x26,
    CommunicationsTickResponse = 0x27,
    PhysicsTick = 0x28,
    PlayerConnectionCheck = 0x29,
    PlayerConnectionCheckResponse = 0x2a,
    RemovePlayer = 0x2b,
    StartGame = 0x2d,
    StartGameResponse = 0x2e,
    StopGame = 0x2f,
    StopGameResponse = 0x30,
    WorldDatabaseChecksum = 0x31,
    WorldDatabaseChecksumResponse = 0x32,
    PauseGame = 0x33,
    PauseGameResponse = 0x34,
    UnpauseGame = 0x35,
    UnpauseGameResponse = 0x36,
    ClientReconnectionRequest = 0x37,
    ClientReconnectionRequestResponse = 0x38,
    ClientRequestPause = 0x39,
    ServerIsAlive = 0x3a,
}

impl EngineMessageKind {
    pub const ALL: [Self; 26] = [
        Self::AddPlayer,
        Self::AddPlayerResponse,
        Self::ClientConnectionRequest,
        Self::ClientConnectionRequestResponse,
        Self::ClientDisconnectionNotification,
        Self::ClientDisconnectionNotificationResponse,
        Self::CommunicationsTick,
        Self::CommunicationsTickResponse,
        Self::PhysicsTick,
        Self::PlayerConnectionCheck,
        Self::PlayerConnectionCheckResponse,
        Self::RemovePlayer,
        Self::StartGame,
        Self::StartGameResponse,
        Self::StopGame,
        Self::StopGameResponse,
        Self::WorldDatabaseChecksum,
        Self::WorldDatabaseChecksumResponse,
        Self::PauseGame,
        Self::PauseGameResponse,
        Self::UnpauseGame,
        Self::UnpauseGameResponse,
        Self::ClientReconnectionRequest,
        Self::ClientReconnectionRequestResponse,
        Self::ClientRequestPause,
        Self::ServerIsAlive,
    ];

    /// The type a byte names, `None` for a game message's and for one that names none.
    pub fn from_byte(byte: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.byte() == byte)
    }

    pub const fn byte(self) -> u8 {
        self as u8
    }
}

#[cfg(test)]
mod tests {
    use super::EngineMessageKind as Kind;

    /// 0x20 to 0x3a but 0x2c, which the original's factory did not build either.
    #[test]
    fn the_wire_s_bytes() {
        let known: Vec<u8> = (0..=u8::MAX).filter(|&byte| Kind::from_byte(byte).is_some()).collect();
        let bytes: Vec<u8> = (0x20..=0x3a).filter(|&byte| byte != 0x2c).collect();
        assert_eq!(known, bytes);
        assert_eq!(Kind::ALL.map(Kind::byte).as_slice(), bytes);
        assert_eq!((Kind::CommunicationsTick.byte(), Kind::ServerIsAlive.byte()), (0x26, 0x3a));
    }
}
