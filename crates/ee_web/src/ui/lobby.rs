//! Host the same game browser and staging forms as the desktop client. The
//! browser supplies discovery and transport in place of the LAN adapter.
use super::{BrowserUi, Message, ScreenId};
use ee_game::{
    iced_ui::{
        lan_lobby as lan,
        lobby_screens::{server_details::Server, skin::LobbySkinAssets},
        lobby_staging as stage,
    },
    lobby::{filters, strings, types::GameKey},
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use wasm_bindgen::prelude::*;

fn lookup(resource: &str, key: &str) -> Option<String> {
    // Keep the game's layout and indicate where the list and room names are visible.
    match (resource, key) {
        ("LobbyGlobal", "Lan") => Some("Internet".into()),
        ("CreateGameDialog", "Title") => Some("Host an online game".into()),
        ("CreateGameDialog", "OpenToPublic") => Some("Open to everyone".into()),
        _ => strings::strings().get(resource, key).map(str::to_owned),
    }
}

#[derive(Deserialize)]
struct Opening {
    key: String,
    kind: String,
    age: usize,
    epoch: String,
}

#[derive(Deserialize)]
struct Listing {
    id: String,
    name: String,
    host: String,
    scenario: String,
    locked: bool,
}

#[derive(Deserialize)]
struct Member {
    name: String,
    ready: bool,
}

#[derive(Deserialize)]
struct Room {
    name: String,
    scenario: String,
    players: [Option<Member>; 2],
}

pub(super) struct Lobby {
    pub browser: lan::LanLobbyScreen,
    pub room: stage::LobbyStagingScreen,
    openings: Vec<Opening>,
    rooms: HashMap<GameKey, String>,
    confirmed: stage::Snapshot,
}

impl Lobby {
    fn new(assets: LobbySkinAssets, openings: Vec<Opening>, name: &str) -> Self {
        let mut texts = lan::Texts::read(lookup);
        texts.server_labels.restore_presets(filters::presets());
        let list = lan::Snapshot { texts, player_name: name.to_owned(), ..Default::default() };
        let mut confirmed = stage::Snapshot {
            texts: stage::Texts::read(lookup),
            colors: vec![[0, 0, 255], [255, 0, 0]],
            ..Default::default()
        };
        for opening in &openings {
            if !confirmed.map_types.contains(&opening.kind) {
                confirmed.map_types.push(opening.kind.clone());
            }
        }
        Self {
            browser: lan::LanLobbyScreen::new(lan::Assets::from_skin(assets.clone()), list),
            room: stage::LobbyStagingScreen::new(stage::Assets::from_skin(assets), confirmed.clone()),
            openings,
            rooms: HashMap::new(),
            confirmed,
        }
    }

    pub fn scale(&mut self, scale: f32) {
        self.browser.set_render_scale(scale);
        self.room.set_render_scale(scale);
    }

    fn list(&mut self, games: Vec<Listing>) {
        self.rooms.clear();
        let mut snapshot = self.browser.snapshot().clone();
        snapshot.games.clear();
        for game in games {
            let Some(opening) = self.openings.iter().find(|o| o.key == game.scenario) else { continue };
            // The original form identifies rows by six bytes. Keep the full
            // opaque routing ID in the host, including across sorting/filtering.
            let Ok(id) = u128::from_str_radix(&game.id, 16) else { continue };
            let mut key = GameKey::default();
            key.0.copy_from_slice(&id.to_be_bytes()[..6]);
            if self.rooms.contains_key(&key) {
                continue;
            }
            self.rooms.insert(key, game.id);
            snapshot.games.push(lan::LanGameRow {
                key,
                name: game.name,
                address: game.host,
                players: 1,
                max_players: 2,
                has_password: game.locked,
                joinable: true,
                starting_epoch: opening.epoch.clone(),
                map_type: opening.kind.clone(),
                ..Default::default()
            });
        }
        self.browser.refresh_snapshot(snapshot);
    }

    fn staging(&mut self, incoming: Room, seat: usize, fresh: bool) -> Result<(), JsValue> {
        let opening = self.openings.iter().find(|o| o.key == incoming.scenario).ok_or("Unknown game opening")?;
        let local = incoming.players.get(seat).and_then(Option::as_ref).ok_or("Missing player")?;
        let view = &mut self.confirmed;
        view.is_host = seat == 0;
        view.local_player_id = seat as u16 + 1;
        view.local_player_name.clone_from(&local.name);
        view.settings = stage::GameSettings {
            game_name: incoming.name,
            map_type_idx: view.map_types.iter().position(|kind| kind == &opening.kind).ok_or("Missing map")?,
            map_size_idx: 0,
            starting_epoch_idx: opening.age,
            ending_epoch_idx: 14,
            resources_idx: 3,
            variant_idx: 1,
            game_speed_idx: 3,
            unit_limit: 1200,
            custom_civs_allowed: false,
            lock_speed: true,
            ..Default::default()
        };
        for (i, slot) in view.slots.iter_mut().enumerate() {
            *slot = stage::PlayerSlot::open(i as u8);
            match incoming.players.get(i) {
                Some(Some(member)) => {
                    slot.kind = stage::SlotKind::Human {
                        player_id: i as u16 + 1,
                        name: member.name.clone(),
                        ping_ms: 0,
                        is_host: i == 0,
                        is_local: seat == i,
                    };
                    slot.ready = member.ready;
                }
                None => slot.kind = stage::SlotKind::Closed,
                Some(None) => {}
            }
        }
        if fresh {
            view.active_tab = stage::StagingTab::GameOptions;
            view.chat.clear();
            self.room.set_snapshot(view.clone());
        } else {
            self.room.refresh_snapshot(view.clone());
        }
        Ok(())
    }

    fn room_message(&mut self, msg: stage::Message) -> Option<Value> {
        use stage::Action as A;
        let a = self.room.update(msg).into_iter().next()?;
        let send = match a {
            A::SetReady(ready) => json!({"op":"ready", "ready":ready}),
            A::KickPlayer { player_id: 2, .. } => json!({"op":"kick"}),
            A::LaunchGame => json!({"op":"start"}),
            A::LeaveGame | A::Logout => return Some(json!({"open":"leaveRoom", "click":true})),
            A::SendChat(text) | A::SendTeamChat(text) => {
                self.room.refresh_snapshot(self.confirmed.clone());
                json!({"op":"chat", "text":text})
            }
            A::ClearChat { .. } => {
                self.confirmed.chat.clear();
                self.room.refresh_snapshot(self.confirmed.clone());
                return None;
            }
            A::SelectTab(tab) => {
                self.confirmed.active_tab = tab;
                return None;
            }
            A::SetMapType(_) | A::SetEpochRange { end: 14, .. } => {
                let active = self.room.snapshot();
                let settings = &active.settings;
                if let Some(game) = self.openings.iter().find(|o| {
                    o.age == settings.starting_epoch_idx && Some(&o.kind) == active.map_types.get(settings.map_type_idx)
                }) {
                    return Some(json!({"relay":{"op":"options", "scenario":game.key}}));
                }
                return self.fixed();
            }
            _ => return self.fixed(),
        };
        Some(json!({"relay":send}))
    }

    fn fixed(&mut self) -> Option<Value> {
        self.room.refresh_snapshot(self.confirmed.clone());
        Some(
            json!({"notice":"The host can choose the map and starting epoch. Other settings are fixed for two-player games."}),
        )
    }
}

#[wasm_bindgen]
impl BrowserUi {
    /// The first visit loads the original artwork. Switching back to
    /// Multiplayer reuses the decoded handles, including the staging skin.
    pub fn lobby_assets(&mut self, catalog: &str, directory: &str, bytes: &[u8]) -> Result<(), JsValue> {
        let files: HashMap<String, [usize; 2]> = serde_json::from_str(directory).map_err(|e| e.to_string())?;
        let games = serde_json::from_str(catalog).map_err(|e| e.to_string())?;
        let assets = LobbySkinAssets::load_with(|name| {
            files
                .get(&name.to_ascii_lowercase())
                .and_then(|&[start, count]| bytes.get(start..start.checked_add(count)?))
                .ok_or_else(|| format!("Invalid lobby image {name}"))
        })?;
        let mut lobby = Lobby::new(assets, games, &self.name);
        lobby.scale(self.scale);
        self.lobby = Some(lobby);
        Ok(())
    }

    pub fn browse(&mut self) -> Result<(), JsValue> {
        let lobby = self.lobby.as_mut().ok_or("Missing lobby resources")?;
        let mut list = lobby.browser.snapshot().clone();
        list.mode = lan::ViewMode::Browser;
        list.active_tab = Default::default();
        list.player_name.clone_from(&self.name);
        list.selected_game = None;
        list.games.clear();
        lobby.browser.set_snapshot(list);
        self.show(ScreenId::LanLobby);
        Ok(())
    }

    pub fn games(&mut self, list: &str) -> Result<(), JsValue> {
        let lobby = self.lobby.as_mut().ok_or("Missing lobby resources")?;
        lobby.list(serde_json::from_str(list).map_err(|e| e.to_string())?);
        self.canvas.dirty = true;
        Ok(())
    }

    pub fn staging(&mut self, players: &str, seat: usize) -> Result<(), JsValue> {
        let lobby = self.lobby.as_mut().ok_or("Missing lobby resources")?;
        let fresh = self.screen != ScreenId::LobbyStaging;
        lobby.staging(serde_json::from_str(players).map_err(|e| e.to_string())?, seat, fresh)?;
        if fresh {
            self.show(ScreenId::LobbyStaging);
        }
        self.canvas.dirty = true;
        Ok(())
    }

    pub fn room_chat(&mut self, sender: String, text: String) {
        if let Some(lobby) = self.lobby.as_mut() {
            let chat = &mut lobby.confirmed.chat;
            if chat.len() >= 80 {
                chat.remove(0);
            }
            chat.push(stage::ChatEntry { sender, text, ..Default::default() });
            lobby.room.refresh_snapshot(lobby.confirmed.clone());
            self.canvas.dirty = true;
        }
    }
}

impl BrowserUi {
    pub(super) fn lobby_escape(&mut self) -> Option<Value> {
        let msg = match self.lobby.as_ref()?.browser.mode() {
            lan::ViewMode::CreateModal => lan::Message::CancelCreateGame,
            lan::ViewMode::PasswordPrompt => lan::Message::CancelJoin,
            lan::ViewMode::Browser => lan::Message::Back,
        };
        self.canvas.dirty = true;
        self.lobby_message(Message::Browser(msg))
    }

    pub(super) fn lobby_message(&mut self, msg: Message) -> Option<Value> {
        use lan::Action as A;
        let lobby = self.lobby.as_mut()?;
        let a = match msg {
            Message::Browser(m) => lobby.browser.update(m).into_iter().next()?,
            Message::Staging(m) => return lobby.room_message(m),
            _ => return None,
        };
        let player = &self.name;
        match a {
            A::SetPlayerName(name) => {
                if let Some(forms) = &mut self.forms {
                    forms.single.update(super::single_player::Message::PlayerNameChanged(name.clone()));
                }
                self.name.clone_from(&name);
                Some(json!({"name":name}))
            }
            A::ExitLobby => {
                self.show(ScreenId::MainMenu);
                Some(json!({"open":"exitLobby","click":true}))
            }
            A::HostGame { name, password } => {
                Some(json!({"host":{"name":name,"password":password,"player":player},"click":true}))
            }
            A::JoinGame { target, password } => {
                let Server::Lan(key) = target.server else { return None };
                let id = lobby.rooms.get(&key)?;
                Some(json!({"join":{"id":id,"player":player,"password":password},"click":true}))
            }
            A::RefreshGames => Some(json!({"open":"refresh","click":true})),
            A::SelectTab(_) | A::StopRefresh | A::SetOptionFlag { .. } | A::SetConnectionSpeed(_) => None,
            _ => Some(json!({"notice":"Browser multiplayer uses the hosted game list."})),
        }
    }
}
