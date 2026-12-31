//! The desktop Internet screens and service controller, driven by fetch and
//! SSE. Do not mirror staging, account or room state in the browser shell.
use super::{BrowserUi, Message, ScreenId};
use ee_game::{
    iced_ui::{
        chat_input, lobby_dialogs as dialogs, lobby_internet as internet,
        lobby_screens::{
            backend::{LobbyAction, LobbyBackend},
            duel::Profile,
            protocol::{Dialog, DialogCommand, Leaving, ProtocolLobby},
            service_backend::ServiceBackend,
            skin::LobbySkinAssets,
        },
        lobby_staging as stage,
    },
    lobby::strings,
};
use ee_lobby_api::Event;
use ee_net::lobby::{LobbyAction as Request, LobbyService};

use serde_json::{json, Value};
use std::collections::HashMap;
use wasm_bindgen::prelude::*;

fn lookup(resource: &str, key: &str) -> Option<String> {
    strings::strings().get(resource, key).map(str::to_owned)
}

pub(super) struct Lobby {
    pub internet: internet::LobbyRootScreen,
    pub room: stage::LobbyStagingScreen,
    pub dialogs: Option<dialogs::LobbyDialogsScreen>,
    resources: dialogs::Assets,
    model: ProtocolLobby<ServiceBackend>,
    profile: std::sync::Arc<Profile>,
    scale: f32,
    previous_dialog: Option<Dialog>,
    room_id: Option<String>,
    received: u64,
    room_tab: stage::StagingTab,
    view_room: bool,
    lock_text: String,
}

impl Lobby {
    fn new(
        skin: LobbySkinAssets,
        resources: dialogs::Assets,
        profile: std::sync::Arc<Profile>,
        lock_text: String,
    ) -> Self {
        let backend =
            ServiceBackend::new(LobbyService::default(), Some(profile.identity.clone())).with_duels(profile.clone());
        let mut model = ProtocolLobby::new(backend, lookup);
        let snapshot = model.internet_snapshot(internet::Texts::read(lookup));
        Self {
            internet: internet::LobbyRootScreen::new(internet::Assets::from_skin(skin.clone()), snapshot),
            room: stage::LobbyStagingScreen::new(stage::Assets::from_skin(skin), Default::default()),
            model,
            profile,
            lock_text,
            dialogs: None,
            resources,
            previous_dialog: None,
            room_id: None,
            received: 0,
            view_room: true,
            scale: 1.,
            room_tab: Default::default(),
        }
    }

    pub fn scale(&mut self, scale: f32) {
        self.scale = scale;
        self.internet.set_render_scale(scale);
        self.room.set_render_scale(scale);
        if let Some(dialog) = &mut self.dialogs {
            dialog.set_render_scale(scale);
        }
    }

    fn client(&mut self) -> &mut LobbyService {
        self.model.backend_mut().service_mut()
    }

    fn poll(&mut self) -> Result<(ScreenId, Option<Value>), String> {
        let launches = self.model.poll();
        let snapshot = self.model.internet_snapshot(internet::Texts::read(lookup));
        if self.internet.sub_view() == self.model.view() {
            self.internet.refresh_snapshot(snapshot);
        } else {
            self.internet.set_snapshot(snapshot);
        }
        if self.previous_dialog.as_ref() != self.model.dialog() {
            self.previous_dialog = self.model.dialog().cloned();
            self.dialogs = self.model.dialogs_snapshot(dialogs::Texts::read(lookup)).map(|snapshot| {
                let mut dialog = dialogs::LobbyDialogsScreen::from_snapshot(self.resources.clone(), snapshot);
                dialog.set_render_scale(self.scale);
                dialog
            });
        }
        let mut texts = stage::Texts::read(lookup);
        texts.lock_difficulty.clone_from(&self.lock_text);
        let mut screen = ScreenId::LobbyInternet;
        let mut begin = None;
        if let Some(mut room) = self.model.staging_snapshot(texts, Vec::new(), Vec::new()) {
            let state = self.model.state();
            let staging = state.staging.as_ref().ok_or("Missing staging room")?;
            let fresh = self.room_id.as_deref() != Some(staging.game.id.as_str());
            if fresh {
                self.received = 0;
                self.room_id = Some(staging.game.id.to_string());
                self.room_tab = stage::StagingTab::GameOptions;
                self.view_room = true;
            }
            room.active_tab = self.room_tab;
            if self.view_room {
                screen = ScreenId::LobbyStaging;
            }
            if let Some(launch) = launches.iter().find(|launch| launch.game_id == staging.game.id) {
                let (start, opponent) = self.profile.seat(staging, launch, state.me())?;
                begin = Some(
                    json!({"launch":launch,"opponent":opponent,"rules":ee_match_api::duel::fingerprint(&start),"start":start}),
                );
            }
            if fresh {
                self.room.set_snapshot(room);
            } else {
                self.room.refresh_snapshot(room);
            }
        } else {
            self.room_id = None;
        }
        if self.dialogs.is_some() {
            screen = ScreenId::LobbyDialogs;
        }
        Ok((screen, begin))
    }

    fn leave(&mut self, leaving: Leaving) {
        match leaving {
            Leaving::Lobby => self.model.log_out(),
            Leaving::Game => self.model.backend_mut().send(LobbyAction::LeaveGame),
        }
    }

    fn action(&mut self, message: Message) -> Option<Value> {
        match message {
            Message::Internet(msg) => {
                use internet::Action as A;
                for action in self.internet.update(msg) {
                    match self.model.internet_action(action) {
                        Some(A::BackToMainMenu) => return Some(json!({"open":"exitLobby","click":true})),
                        Some(A::ReturnToGame) => self.view_room = true,
                        Some(A::OpenOptions) => return Some(json!({"open":"settings","click":true})),
                        Some(A::SelectRootTab(_)) => {
                            return Some(json!({"notice":"LAN and Direct Connect require the desktop game."}))
                        }
                        _ => {}
                    }
                }
            }
            Message::LobbyDialog(msg) => {
                for action in self.dialogs.as_mut()?.update(msg) {
                    if let DialogCommand::Leave(what) = self.model.dialogs_action(action) {
                        self.leave(what);
                    }
                }
            }
            Message::Staging(msg) => {
                use stage::Action as A;
                for action in self.room.update(msg) {
                    match action {
                        A::SelectTab(tab) => self.room_tab = tab,
                        A::LeaveGame => {
                            self.model.ask_leave(Leaving::Game);
                        }
                        A::Logout => {
                            self.model.ask_leave(Leaving::Lobby);
                        }
                        A::Browse(_) => self.view_room = false,
                        _ => {
                            self.model.staging_action(action);
                        }
                    }
                }
            }
            _ => {}
        }
        None
    }
}

#[wasm_bindgen]
impl BrowserUi {
    pub fn lobby_assets(&mut self, catalog: &str, directory: &str, bytes: &[u8]) -> Result<(), JsValue> {
        let files: HashMap<String, [usize; 2]> = serde_json::from_str(directory).map_err(|e| e.to_string())?;
        let catalog = serde_json::from_str(catalog).map_err(|e| e.to_string())?;
        let skin = LobbySkinAssets::load_with(|name| {
            files
                .get(&name.to_ascii_lowercase())
                .and_then(|&[start, count]| bytes.get(start..start.checked_add(count)?))
                .ok_or_else(|| format!("Invalid lobby image {name}"))
        })?;
        let forms = self.forms.as_ref().ok_or("Menus have not loaded")?;
        let dialogs = dialogs::Assets::from_skin(skin.clone(), forms.lobby_button.clone());
        let lock = super::language::text(ee_base::string_ids::IDS_LOCK_DIFFICULTY);
        let mut lobby = Lobby::new(skin, dialogs, Profile::new(catalog)?, lock);
        lobby.scale(self.scale);
        self.lobby = Some(lobby);
        Ok(())
    }

    /// All async completions and pushed events return to the same desktop
    /// controller. One fetch at a time preserves button ordering.
    pub fn lobby_step(&mut self, kind: &str, status: u16, payload: &str) -> Result<String, JsValue> {
        let lobby = self.lobby.as_mut().ok_or("Missing lobby resources")?;
        let client = lobby.client();
        match kind {
            "open" => {
                client.act(Request::LoadServerInfo);
                if client.state().connection.account().is_some() {
                    client.act(Request::Refresh);
                } else if status == 1 {
                    client.act(Request::Resume);
                }
            }
            "reset" => client.act(Request::Refresh),
            "response" => client.response(status, serde_json::from_str(payload).map_err(|e| e.to_string())?),
            "event" => {
                let event: Event = serde_json::from_str(payload).map_err(|e| e.to_string())?;
                client.event(event);
            }
            "leave" if client.state().game_id().is_some() => client.act(Request::LeaveGame),
            _ => {}
        }
        let (screen, start) = lobby.poll()?;
        let mut chat = Vec::new();
        lobby.model.state().match_chat(&mut lobby.received, &mut chat);
        let call = lobby.client().next_request();
        if kind == "open"
            || matches!(self.screen, ScreenId::LobbyDialogs | ScreenId::LobbyInternet | ScreenId::LobbyStaging)
        {
            if self.screen != screen {
                self.show(screen);
            }
            self.canvas.dirty = true;
        }
        Ok(json!({"call":call,"start":start,"chat":chat}).to_string())
    }
}

impl BrowserUi {
    pub(super) fn chat_message(&mut self, message: chat_input::Message) -> Option<Value> {
        let forms = self.forms.as_mut()?;
        let form = &mut forms.chat;
        for action in form.update(message) {
            if let chat_input::Action::Event(event) = action {
                if event == ee_game::menu::chat::ChatEvent::Send {
                    use chat_input::MatchLine;
                    match form.match_line(forms.audience.unwrap_or_default()) {
                        Some(MatchLine::Selected { text, peers, local, humans }) => {
                            let lobby = self.lobby.as_mut()?;
                            for to in lobby.model.state().match_recipients(peers, local, humans) {
                                lobby.model.backend_mut().send(LobbyAction::Whisper { to, text: text.clone() });
                            }
                            return Some(
                                json!({"open":"resume","localLine":text,"player":lobby.model.state().my_name(),"lobby":true}),
                            );
                        }
                        Some(MatchLine::Room(text)) => {
                            self.lobby
                                .as_mut()?
                                .model
                                .backend_mut()
                                .send(LobbyAction::StagingChat { text, team_only: false });
                            return Some(json!({"open":"resume","lobby":true}));
                        }
                        Some(MatchLine::Local(text)) => {
                            let player = forms.audience.and_then(|_| self.lobby.as_ref()?.model.state().my_name());
                            return Some(json!({"open":"resume","localLine":text,"player":player}));
                        }
                        None => {}
                    }
                }
                return Some(json!({"open":"resume"}));
            }
        }
        None
    }

    pub(super) fn lobby_escape(&mut self) -> Option<Value> {
        let lobby = self.lobby.as_mut()?;
        if lobby.dialogs.is_some() {
            lobby.model.dialogs_action(dialogs::Action::DismissDialog);
        } else if lobby.model.in_staging() {
            lobby.model.ask_leave(Leaving::Game);
        } else if matches!(
            lobby.internet.sub_view(),
            internet::LobbySubView::CreateAccount | internet::LobbySubView::TermsOfUse
        ) {
            lobby.model.internet_action(internet::Action::SelectRootTab(internet::RootTab::Internet));
        } else {
            self.show(ScreenId::MainMenu);
            return Some(json!({"open":"exitLobby","click":true}));
        }
        Some(json!({"lobby":true}))
    }

    pub(super) fn lobby_message(&mut self, message: Message) -> Option<Value> {
        let lobby = self.lobby.as_mut()?;
        let mut event = lobby.action(message).unwrap_or_else(|| json!({}));
        if event["open"] == "exitLobby" {
            self.show(ScreenId::MainMenu);
        } else {
            event["lobby"] = json!(true);
        }
        Some(event)
    }
}
