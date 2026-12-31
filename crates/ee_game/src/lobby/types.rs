//! The lobby screens' shared types: the keys and ids of games, clients and rooms, the LAN page's tabs, the Options
//! and Help tabs' state, a game's options as the screens index them, the Internet screens' friends, players and
//! prompts, and the Create Game form.

/// A LAN game's key: its address's six wire bytes (the IP address and the game's port).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GameKey(pub [u8; 6]);

/// A client's id in the current game (the host's numbering).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ClientId(pub u16);

/// The LAN page's top tabs (`LanScreen.cfg` `TabCtrl` order).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LanTab {
    #[default]
    Lan = 0,
    DirectConnect = 1,
    Game = 2,
    Options = 3,
    Help = 4,
}

impl LanTab {
    pub fn from_raw(id: i32) -> LanTab {
        match id {
            1 => LanTab::DirectConnect,
            2 => LanTab::Game,
            3 => LanTab::Options,
            4 => LanTab::Help,
            _ => LanTab::Lan,
        }
    }

    pub const fn index(self) -> usize {
        self as usize
    }
}

/// A page opened over a joined game's staging room: a tab of the LAN page, or the Internet page's lobby.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StagingBrowser {
    Lan(LanTab),
    Internet,
}

/// A toggleable preference of the lobby's Options tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LobbyOptionFlag {
    ShowBanners,
    LobbySoundEffects,
    ChatSoundEffects,
    StagingSoundEffects,
    LobbyMusic,
    ShowGamesInProgress,
    ShowConfirmations,
}

impl LobbyOptionFlag {
    pub const ALL: [LobbyOptionFlag; 7] = [
        LobbyOptionFlag::ShowBanners,
        LobbyOptionFlag::LobbySoundEffects,
        LobbyOptionFlag::ChatSoundEffects,
        LobbyOptionFlag::StagingSoundEffects,
        LobbyOptionFlag::LobbyMusic,
        LobbyOptionFlag::ShowGamesInProgress,
        LobbyOptionFlag::ShowConfirmations,
    ];

    /// Its key in `config.yaml`'s `lobby_options` block.
    pub const fn key(self) -> &'static str {
        match self {
            LobbyOptionFlag::ShowBanners => "show_banners",
            LobbyOptionFlag::LobbySoundEffects => "lobby_sound_effects",
            LobbyOptionFlag::ChatSoundEffects => "chat_sound_effects",
            LobbyOptionFlag::StagingSoundEffects => "staging_sound_effects",
            LobbyOptionFlag::LobbyMusic => "lobby_music",
            LobbyOptionFlag::ShowGamesInProgress => "show_games_in_progress",
            LobbyOptionFlag::ShowConfirmations => "show_confirmations",
        }
    }
}

/// The lobby's Options tab (`LanOptions.cfg` / `CommonOptions.cfg`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LobbyOptionsState {
    pub show_banners: bool,
    pub lobby_sound_effects: bool,
    pub chat_sound_effects: bool,
    pub staging_sound_effects: bool,
    pub lobby_music: bool,
    pub show_games_in_progress: bool,
    pub show_confirmations: bool,
    pub connection_speed_index: usize,
    pub usernames: Vec<String>,
    pub selected_username: String,
    pub public_address: String,
    pub local_address: String,
    pub lan_broadcast_port: u16,
}

/// The lobby's Help tab (`GameBrowserCtrl.cfg`): one local page.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HelpBrowserState {
    pub text: String,
    pub status: String,
    pub can_back: bool,
    pub can_forward: bool,
    pub can_stop: bool,
}

/// A navigation or search action on the Help tab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HelpAction {
    Back,
    Forward,
    Stop,
    Refresh,
    Home,
    FindNext { query: String, case_sensitive: bool },
    FindPrev { query: String, case_sensitive: bool },
}

/// A game's options as the staging screen indexes them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameOption {
    GameType = 0,
    MapSize = 1,
    MapType = 2,
    Resources = 3,
    StartEpoch = 4,
    EndEpoch = 5,
    Variant = 6,
    Difficulty = 7,
    Speed = 8,
    UnitLimit = 9,
    Wonders = 10,
    RevealMap = 11,
    CustomCivs = 12,
    LockTeams = 13,
    LockSpeed = 14,
    Victory = 15,
}

impl GameOption {
    pub const ALL: [GameOption; 16] = [
        GameOption::GameType,
        GameOption::MapSize,
        GameOption::MapType,
        GameOption::Resources,
        GameOption::StartEpoch,
        GameOption::EndEpoch,
        GameOption::Variant,
        GameOption::Difficulty,
        GameOption::Speed,
        GameOption::UnitLimit,
        GameOption::Wonders,
        GameOption::RevealMap,
        GameOption::CustomCivs,
        GameOption::LockTeams,
        GameOption::LockSpeed,
        GameOption::Victory,
    ];
}

/// A game's options, indexed by [`GameOption`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameOptions(pub [u32; 16]);

impl GameOptions {
    pub fn get(&self, option: GameOption) -> u32 {
        self.0[option as usize]
    }
}

/// Why the Internet page could not start (the screen offers Ignore where it can go on).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InitWarning {
    NoConnection,
    MissingAccountServer,
    Both,
}

/// The latest prompt the Internet lobby asked of its rooms' screen (kept until superseded, so a coalesced pump
/// cannot lose it).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InternetPrompt {
    ChooseRoom,
    CreateRoom,
}

/// A room: the same group number on another server is another room.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RoomId {
    pub address: u32,
    pub port: u16,
    /// A server entry joins its preferred public chat group.
    pub group: Option<u16>,
}

/// A friend's status (an anonymous account shows no location).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FriendStatus {
    Offline,
    Locating,
    Online,
    InChat,
    InGame,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InternetFriend {
    pub user_id: u32,
    pub name: String,
    pub status: FriendStatus,
    pub location: String,
}

/// A friend is an account (it lasts across servers); a client id only names a connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InternetFriendAction {
    Add,
    Refresh,
    Locate(u32),
    Remove(u32),
    JoinRoom(u32),
}

/// What the selected user's options menu can do and shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlayerOptions {
    pub user_id: u32,
    pub away: bool,
    pub blocked: Option<bool>,
    pub invited: Option<bool>,
    pub anonymous: bool,
    pub chat: String,
    pub game: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerCommand {
    Away(bool),
    Block(bool),
    Invite(bool),
    Ignore(bool),
    Friend(bool),
}

/// Who a private message came from, as it arrived (a client id can be reassigned after a disconnect).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WhisperTarget {
    pub id: ClientId,
    pub user_id: u32,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GameWhisper {
    Incoming(WhisperTarget),
    Outgoing(String),
}

/// An Ask To Join line in an Internet host's game chat (a repeated request gets a new key, so a stale click cannot
/// answer it).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JoinRequest {
    pub key: u64,
    pub player: String,
    pub comment: String,
}

/// Who may join a created game.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GameAccess {
    #[default]
    Public,
    Password,
    InviteOnly,
    AskToJoin,
}

/// The smaller native room retains the original space for observer clients.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlayerCapacity {
    Eight,
    #[default]
    Sixteen,
}

impl PlayerCapacity {
    pub const fn players(self) -> u8 {
        match self {
            Self::Eight => 8,
            Self::Sixteen => 16,
        }
    }
}

/// The Create Game form (`CreateGameDialog.cfg`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CreateGame {
    pub name: String,
    pub access: GameAccess,
    pub password: String,
    /// Open, Novice, Intermediate, Advanced, Expert.
    pub skill: u8,
    /// Only offered when the client can host both kinds of Internet game.
    pub crossplay: Option<bool>,
    /// Crossplay-only clients always use a full room.
    pub capacity: Option<PlayerCapacity>,
}

impl CreateGame {
    pub const NAME_LIMIT: usize = 80;
    pub const PASSWORD_LIMIT: usize = 32;

    pub fn valid(&self, internet: bool) -> bool {
        let valid = |s: &str, max| !s.is_empty() && !s.contains('\0') && s.chars().count() <= max;
        self.skill < 5
            && valid(&self.name, Self::NAME_LIMIT)
            && match self.access {
                GameAccess::Public => true,
                GameAccess::Password => valid(&self.password, Self::PASSWORD_LIMIT),
                GameAccess::InviteOnly | GameAccess::AskToJoin => internet,
            }
    }
}

/// The create account form's birth date check: month 1-12, day 1-31, year 1890-1999.
pub fn is_valid_birth_date(month: i32, day: i32, year: i32) -> bool {
    !(month <= 0 || day <= 0 || year <= 1889 || month > 12 || day > 31 || year > 1999)
}

/// A game list's row and what the screens ask of it.
pub mod server {
    use super::{GameKey, GameOptions};

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Server {
        Lan(GameKey),
        Direct(GameKey),
        Internet(u32),
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Request {
        Ping,
        Query,
        Show,
        Hide,
    }

    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct Details {
        pub show: bool,
        pub querying: bool,
        pub pinging: bool,
        pub can_query: bool,
        pub options: Option<GameOptions>,
        pub players: Vec<String>,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn birth_dates_are_inclusive_ranges() {
        assert!(is_valid_birth_date(1, 1, 1890) && is_valid_birth_date(12, 31, 1999));
        assert!(!is_valid_birth_date(0, 1, 1950) && !is_valid_birth_date(13, 1, 1950));
        assert!(
            !is_valid_birth_date(1, 32, 1950) && !is_valid_birth_date(1, 1, 1889) && !is_valid_birth_date(1, 1, 2000)
        );
    }

    #[test]
    fn a_lan_game_cannot_be_invite_only() {
        let form = CreateGame { name: "g".into(), access: GameAccess::InviteOnly, ..Default::default() };
        assert!(form.valid(true) && !form.valid(false));
        let password = CreateGame { name: "g".into(), access: GameAccess::Password, ..Default::default() };
        assert!(!password.valid(false));
    }
}
