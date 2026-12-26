//! The dialogs' texts from the lobby's resource files.

/// The lobby's texts the dialogs show, from its resource files (`crate::lobby::strings`, the old GUI's ids:
/// `resource.name`). A dialog's own title and details (a status wait's, a message box's) come with the dialog,
/// already resolved by the lobby.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Texts {
    /// `LobbyGlobal.OK`, `.Cancel`, `.Yes`, `.No`, `.Add`, `.Remove`, `.Back`
    pub ok: String,
    pub cancel: String,
    pub yes: String,
    pub no: String,
    pub add: String,
    pub remove: String,
    pub back: String,
    /// `LobbyGlobal.Name`, `.Password`, `.UsernamePrompt`
    pub name: String,
    pub password: String,
    pub username_prompt: String,
    /// `LobbyGlobal.Options`, `.DirectConnect`
    pub options: String,
    pub direct_connect: String,
    /// `DirectConnectDialog.Title`, `.Name`, `.Address`; `DirectConnectionOptionsCtrl.Connect`
    pub direct_connect_title: String,
    pub create_title: String,
    pub game_name: String,
    pub skill_level: String,
    pub skills: [String; 5],
    pub crossplay: String,
    pub open_to_public: String,
    pub password_protect: String,
    pub invite_only: String,
    pub ask_to_join: String,
    pub create_game: String,
    pub direct_connect_name: String,
    pub direct_connect_address: String,
    pub connect: String,
    /// `LANNameDialog.Title`
    pub lan_name_title: String,
    /// `LANPortDialog.Title`, `.BroadcastPort`, `.PortInstructions1`, `.PortInstructions2` (the game port follows)
    pub lan_port_title: String,
    pub broadcast_port: String,
    pub port_instructions1: String,
    pub port_instructions2: String,
    /// `PasswordDialog.Title`
    pub password_title: String,
    /// `AddFriendDialog.Title`
    pub add_friend_title: String,
    /// `EELobbyConnectDialog.Title`, `.LeaveGame`, `.AbortLaunch`
    pub connect_title: String,
    pub leave_game: String,
    pub abort_launch: String,
    /// `PlayerOptionsCtrl.PlayersHeading`, `ServerListCtrl.Ping`, `GameBrowserCtrl.StatusTitle`
    pub players_heading: String,
    pub ping: String,
    pub status: String,
    /// A player's connection: `LANLogic.ConnectToGameDetails` (waiting), `GameStagingCtrl.Ready` (connected),
    /// `WONStatus.TimedOut`, `ServerListCtrl.PingFailed`
    pub state_connecting: String,
    pub state_connected: String,
    pub state_timed_out: String,
    pub state_failed: String,
    /// `EELobbyFileDialog.Title`, `.Load`, `.Delete`, `.DeleteTitle`, `.DeleteDetails`
    pub file_title: String,
    pub load: String,
    pub delete: String,
    pub delete_title: String,
    pub delete_details: String,
    /// `GameOptionsCtrl.MapType`, `EELobbyInterface.Players`
    pub map_type: String,
    pub players: String,
    /// `InitFailedCtrl.Title`, `.Retry`; `LobbyContainer.InitFailed` (an error screen without texts of its own)
    pub init_failed_title: String,
    pub retry: String,
    pub init_failed_details: String,
}

impl Texts {
    /// The texts from a lookup by resource and name (`None`: no such text; it shows its id).
    pub fn read(lookup: impl Fn(&str, &str) -> Option<String>) -> Texts {
        let get = |r: &str, n: &str| lookup(r, n).unwrap_or_else(|| format!("{r}.{n}"));
        Texts {
            ok: get("LobbyGlobal", "OK"),
            cancel: get("LobbyGlobal", "Cancel"),
            yes: get("LobbyGlobal", "Yes"),
            no: get("LobbyGlobal", "No"),
            add: get("LobbyGlobal", "Add"),
            remove: get("LobbyGlobal", "Remove"),
            back: get("LobbyGlobal", "Back"),
            name: get("LobbyGlobal", "Name"),
            password: get("LobbyGlobal", "Password"),
            username_prompt: get("LobbyGlobal", "UsernamePrompt"),
            options: get("LobbyGlobal", "Options"),
            direct_connect: get("LobbyGlobal", "DirectConnect"),
            create_title: get("CreateGameDialog", "Title"),
            game_name: get("CreateGameDialog", "GameName"),
            skill_level: get("CreateGameDialog", "SkillLevel"),
            skills: [
                get("CreateGameDialog", "Open"),
                get("LobbyGlobal", "Novice"),
                get("LobbyGlobal", "Intermediate"),
                get("LobbyGlobal", "Advanced"),
                get("LobbyGlobal", "Expert"),
            ],
            crossplay: get("CreateGameDialog", "Crossplay"),
            open_to_public: get("CreateGameDialog", "OpenToPublic"),
            password_protect: get("LobbyGlobal", "PasswordProtect"),
            invite_only: get("CreateGameDialog", "InviteOnly"),
            ask_to_join: get("CreateGameDialog", "AskToJoin"),
            create_game: get("CreateGameDialog", "CreateGame"),
            direct_connect_title: get("DirectConnectDialog", "Title"),
            direct_connect_name: get("DirectConnectDialog", "Name"),
            direct_connect_address: get("DirectConnectDialog", "Address"),
            connect: get("DirectConnectionOptionsCtrl", "Connect"),
            lan_name_title: get("LANNameDialog", "Title"),
            lan_port_title: get("LANPortDialog", "Title"),
            broadcast_port: get("LANPortDialog", "BroadcastPort"),
            port_instructions1: get("LANPortDialog", "PortInstructions1"),
            port_instructions2: get("LANPortDialog", "PortInstructions2"),
            password_title: get("PasswordDialog", "Title"),
            add_friend_title: get("AddFriendDialog", "Title"),
            connect_title: get("EELobbyConnectDialog", "Title"),
            leave_game: get("EELobbyConnectDialog", "LeaveGame"),
            abort_launch: get("EELobbyConnectDialog", "AbortLaunch"),
            players_heading: get("PlayerOptionsCtrl", "PlayersHeading"),
            ping: get("ServerListCtrl", "Ping"),
            status: get("GameBrowserCtrl", "StatusTitle"),
            state_connecting: get("LANLogic", "ConnectToGameDetails"),
            state_connected: get("GameStagingCtrl", "Ready"),
            state_timed_out: get("WONStatus", "TimedOut"),
            state_failed: get("ServerListCtrl", "PingFailed"),
            file_title: get("EELobbyFileDialog", "Title"),
            load: get("EELobbyFileDialog", "Load"),
            delete: get("EELobbyFileDialog", "Delete"),
            delete_title: get("EELobbyFileDialog", "DeleteTitle"),
            delete_details: get("EELobbyFileDialog", "DeleteDetails"),
            map_type: get("GameOptionsCtrl", "MapType"),
            players: get("EELobbyInterface", "Players"),
            init_failed_title: get("InitFailedCtrl", "Title"),
            retry: get("InitFailedCtrl", "Retry"),
            init_failed_details: get("LobbyContainer", "InitFailed"),
        }
    }

    /// Every text, for the checks that each one resolves.
    pub fn all(&self) -> Vec<&str> {
        [
            &self.ok,
            &self.cancel,
            &self.yes,
            &self.no,
            &self.add,
            &self.remove,
            &self.back,
            &self.name,
            &self.password,
            &self.username_prompt,
            &self.options,
            &self.direct_connect,
            &self.direct_connect_title,
            &self.create_title,
            &self.game_name,
            &self.skill_level,
            &self.crossplay,
            &self.open_to_public,
            &self.password_protect,
            &self.invite_only,
            &self.ask_to_join,
            &self.create_game,
            &self.direct_connect_name,
            &self.direct_connect_address,
            &self.connect,
            &self.lan_name_title,
            &self.lan_port_title,
            &self.broadcast_port,
            &self.port_instructions1,
            &self.port_instructions2,
            &self.password_title,
            &self.add_friend_title,
            &self.connect_title,
            &self.leave_game,
            &self.abort_launch,
            &self.players_heading,
            &self.ping,
            &self.status,
            &self.state_connecting,
            &self.state_connected,
            &self.state_timed_out,
            &self.state_failed,
            &self.file_title,
            &self.load,
            &self.delete,
            &self.delete_title,
            &self.delete_details,
            &self.map_type,
            &self.players,
            &self.init_failed_title,
            &self.retry,
            &self.init_failed_details,
        ]
        .into_iter()
        .chain(self.skills.iter())
        .map(String::as_str)
        .collect()
    }
}
