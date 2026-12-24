//! The game options' plain members (`EEGameOptions`, `EEGameOptionsPlayer`; ee/EEGameOptions.h) as the records
//! the C++ classes derive from. Their bodies are ee_game's (app game_options.rs, which re-exports them); the records
//! are here so the simulation reads the options through the world's view (`WorldView::game_options`).

/// `EEGameOptionsPlayer`'s plain members (its name stays a C++ `UWideString`), in the class's order.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeAppOptionsPlayerFields {
    /// A [`PlayerKind`]'s number: saved and sent, and taken as it comes.
    pub kind: u32,
    pub loaded_type: i32,
    /// the lobby's ping meter
    pub ping: f32,
    /// the slot index
    pub slot: u32,
    pub color: u32,
    pub team: u32,
    pub starting_citizens: u32,
    pub is_local: bool,
    pub is_ready: bool,
    pub b36: bool,
    /// a computer slot's engine choice (ee/EECPEngine.h: 0 classic, 1 random, 2 + k the manifest's entry k)
    pub engine: u32,
    /// port: a computer slot's own difficulty (an index into gameoptions.yaml `difficulties`, as
    /// `EEGameOptions::mDifficulty`), None the game's. The lobby's choice for the game's start (EEMFullPlayerInformation
    /// carries it); not saved: a saved game's computer players keep their own (`EEComputerPlayer::mDifficulty`)
    pub computer_difficulty: Option<u8>,
}

/// `EEGameOptions`' plain members (the slots, strings and lock stay C++), in the class's order.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeAppOptionsFields {
    pub game_speed: u32,
    /// 0 new game, 1 scenario, 2 saved game ... (< `load_types`)
    pub load_type: u32,
    pub map_size: u32,
    pub epoch_start: i32,
    pub epoch_end: i32,
    pub variant: u32,
    pub resources: u32,
    pub unit_limit: u32,
    pub wonders_for_victory: u32,
    pub difficulty: u32,
    pub campaign_checksum: u32,
    pub victory: bool,
    pub lock_teams: bool,
    pub lock_speed: bool,
    pub reveal_map: bool,
    pub cheat_codes: bool,
    pub record_games: bool,
    pub allow_custom_civs: bool,
    pub b407: bool,
    pub is_multiplayer: bool,
    pub is_scenario_game: bool,
    /// port: Lock Difficulty (the LAN lobby's choice, beside Lock Speed): on, no computer player's AI or difficulty
    /// changes during a multiplayer game; off, only the host changes them
    pub lock_difficulty: bool,
}

/// Who plays a slot of the options. The numbers are those saved and sent ([`EeAppOptionsPlayerFields::kind`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlayerKind {
    #[default]
    Computer = 0,
    Human = 1,
    Observer = 2,
    /// A slot anyone may take.
    Open = 3,
    Closed = 4,
    /// A number past the others, which a file or another machine may hold.
    Unknown = 5,
}

impl EeAppOptionsPlayerFields {
    /// A slot anyone may take, with nothing chosen.
    pub const fn open() -> Self {
        Self {
            kind: PlayerKind::Open as u32,
            loaded_type: PlayerKind::Open as i32,
            ping: 0.0,
            slot: 0,
            color: 0,
            team: 0,
            starting_citizens: 0,
            is_local: false,
            is_ready: false,
            b36: true,
            engine: 0,
            computer_difficulty: None,
        }
    }

    pub fn kind(&self) -> PlayerKind {
        PlayerKind::from_number(self.kind)
    }

    pub fn set_kind(&mut self, kind: PlayerKind) {
        self.kind = kind as u32;
    }
}

impl PlayerKind {
    pub fn from_number(number: u32) -> Self {
        match number {
            0 => Self::Computer,
            1 => Self::Human,
            2 => Self::Observer,
            3 => Self::Open,
            4 => Self::Closed,
            _ => Self::Unknown,
        }
    }

    /// Whether the slot is a person's (a human or an observer).
    pub fn is_person(self) -> bool {
        matches!(self, Self::Human | Self::Observer)
    }
}

/// A slot's value that `EEMPlayerInformation` sends alone (the message's number).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotField {
    Kind = 0,
    Ping = 1,
    Colour = 2,
    Team = 3,
    Citizens = 4,
    Ready = 5,
    Engine = 6,
}

impl SlotField {
    pub fn from_number(number: i64) -> Option<Self> {
        Some(match number {
            0 => Self::Kind,
            1 => Self::Ping,
            2 => Self::Colour,
            3 => Self::Team,
            4 => Self::Citizens,
            5 => Self::Ready,
            6 => Self::Engine,
            _ => return None,
        })
    }
}

/// One of the options as `EEMGameOptions` names it (the message's number).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LobbyOption {
    LoadType = 0,
    MapSize = 1,
    /// The map type's name, the message's text: [`LobbyOption::set`] leaves it alone.
    MapType = 2,
    Resources = 3,
    EpochStart = 4,
    EpochEnd = 5,
    UnitLimit = 6,
    Wonders = 7,
    Variant = 8,
    Difficulty = 9,
    Speed = 10,
    RecordGames = 11,
    CustomCivs = 12,
    RevealMap = 13,
    LockTeams = 14,
    LockSpeed = 15,
    CheatCodes = 16,
    Victory = 17,
    /// port: only in `EEMFullGameOptions`, after the original's members.
    LockDifficulty = 18,
}

impl LobbyOption {
    /// The option `EEMGameOptions` names; none for a number past them, and for Lock Difficulty's, which only the
    /// whole options carry.
    pub fn from_number(number: i64) -> Option<Self> {
        Some(match number {
            0 => Self::LoadType,
            1 => Self::MapSize,
            2 => Self::MapType,
            3 => Self::Resources,
            4 => Self::EpochStart,
            5 => Self::EpochEnd,
            6 => Self::UnitLimit,
            7 => Self::Wonders,
            8 => Self::Variant,
            9 => Self::Difficulty,
            10 => Self::Speed,
            11 => Self::RecordGames,
            12 => Self::CustomCivs,
            13 => Self::RevealMap,
            14 => Self::LockTeams,
            15 => Self::LockSpeed,
            16 => Self::CheatCodes,
            17 => Self::Victory,
            _ => return None,
        })
    }

    /// Whether the option is on or off.
    pub fn is_flag(self) -> bool {
        self as u32 >= Self::RecordGames as u32
    }

    /// The option's value set, as a message or the lobby's screen gives it (a flag is on when it is not 0).
    pub fn set(self, o: &mut EeAppOptionsFields, value: i64) {
        let on = value != 0;
        match self {
            Self::LoadType => o.load_type = value as u32,
            Self::MapSize => o.map_size = value as u32,
            Self::MapType => {}
            Self::Resources => o.resources = value as u32,
            Self::EpochStart => o.epoch_start = value as i32,
            Self::EpochEnd => o.epoch_end = value as i32,
            Self::UnitLimit => o.unit_limit = value as u32,
            Self::Wonders => o.wonders_for_victory = value as u32,
            Self::Variant => o.variant = value as u32,
            Self::Difficulty => o.difficulty = value as u32,
            Self::Speed => o.game_speed = value as u32,
            Self::RecordGames => o.record_games = on,
            Self::CustomCivs => o.allow_custom_civs = on,
            Self::RevealMap => o.reveal_map = on,
            Self::LockTeams => o.lock_teams = on,
            Self::LockSpeed => o.lock_speed = on,
            Self::CheatCodes => o.cheat_codes = on,
            Self::Victory => o.victory = on,
            Self::LockDifficulty => o.lock_difficulty = on,
        }
    }
}

/// `IsDeathmatch`: a deathmatch game (the world's game options: resources 4, not a scenario).
pub fn is_deathmatch(options: &EeAppOptionsFields) -> bool {
    options.resources == 4 && !options.is_scenario_game
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The numbers are saved and sent.
    #[test]
    fn a_slots_kinds_and_values_keep_their_numbers() {
        use PlayerKind as K;
        let kinds = [K::Computer, K::Human, K::Observer, K::Open, K::Closed];
        assert_eq!(kinds.map(|kind| kind as u32), [0, 1, 2, 3, 4]);
        assert!(kinds.iter().all(|&kind| K::from_number(kind as u32) == kind));
        assert_eq!([5, 6, u32::MAX].map(K::from_number), [K::Unknown; 3]);

        use SlotField as F;
        let fields = [F::Kind, F::Ping, F::Colour, F::Team, F::Citizens, F::Ready, F::Engine];
        assert_eq!(fields.map(|field| field as u32), [0, 1, 2, 3, 4, 5, 6]);
        assert!(fields.iter().all(|&field| F::from_number(field as i64) == Some(field)));
        assert_eq!([-1, 7, 8].map(F::from_number), [None; 3]);
    }

    #[test]
    fn the_options_keep_their_numbers_and_set_their_own_member() {
        let mut seen = vec![EeAppOptionsFields::default()];
        for number in 0..=17 {
            let option = LobbyOption::from_number(number).unwrap();
            assert_eq!((option as i64, option.is_flag()), (number, number > 10));
            let mut o = EeAppOptionsFields::default();
            option.set(&mut o, -1);
            if option == LobbyOption::MapType {
                assert_eq!(o, seen[0], "the message's text is the map type");
            } else {
                assert!(!seen.contains(&o), "{option:?}");
                seen.push(o);
            }
        }
        assert_eq!([-1, 18, 19].map(LobbyOption::from_number), [None; 3]);
        let mut o = EeAppOptionsFields::default();
        LobbyOption::LockDifficulty.set(&mut o, 1);
        assert!(o.lock_difficulty);
        LobbyOption::EpochStart.set(&mut o, -1);
        LobbyOption::LoadType.set(&mut o, 2);
        assert_eq!((o.epoch_start, o.load_type), (-1, 2));
        LobbyOption::RevealMap.set(&mut o, 5);
        assert!(o.reveal_map);
        LobbyOption::RevealMap.set(&mut o, 0);
        assert!(!o.reveal_map);
    }
}
