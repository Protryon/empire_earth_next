//! What a message does to the screen's state, and the actions it asks for.

use super::*;

impl LobbyRootScreen {
    /// Processes a widget [`Message`], mutating local UI state and returning any [`LobbyInternetAction`]s.
    pub fn update(&mut self, msg: Message) -> Vec<LobbyInternetAction> {
        if !matches!(msg, Message::GameInfo(_)) {
            self.game_menu.close();
        }
        match msg {
            Message::ReturnToGame => (self.snapshot.in_staging && self.can_select_tab())
                .then_some(LobbyInternetAction::ReturnToGame)
                .into_iter()
                .collect(),
            Message::JoinSelectedGame | Message::HostGame if self.snapshot.in_staging => Vec::new(),
            Message::SelectRootTab(tab) => {
                self.snapshot.active_tab = tab;
                if tab == RootTab::Internet {
                    self.snapshot.sub_view =
                        if self.snapshot.is_logged_in { LobbySubView::InternetLobby } else { LobbySubView::Login };
                } else {
                    self.snapshot.sub_view = LobbySubView::Root;
                }
                vec![LobbyInternetAction::SelectRootTab(tab)]
            }
            Message::OpenRootOverview => {
                self.snapshot.sub_view = LobbySubView::Login;
                vec![LobbyInternetAction::SelectRootTab(RootTab::Internet)]
            }
            Message::OpenOptions => vec![LobbyInternetAction::OpenOptions],
            Message::BackToMainMenu => vec![LobbyInternetAction::BackToMainMenu],
            Message::EnterInternetMode => {
                self.snapshot.active_tab = RootTab::Internet;
                self.snapshot.sub_view =
                    if self.snapshot.is_logged_in { LobbySubView::InternetLobby } else { LobbySubView::Login };
                Vec::new()
            }
            Message::LoginUsernameChanged(v) => {
                self.login_form.username = v.chars().take(24).collect();
                self.login_form.error = None;
                Vec::new()
            }
            Message::LoginPasswordChanged(v) => {
                self.login_form.password = v.chars().take(32).collect();
                self.login_form.error = None;
                Vec::new()
            }
            Message::ToggleRememberPassword => {
                self.login_form.remember_password = !self.login_form.remember_password;
                Vec::new()
            }
            Message::SubmitGuest
                if self.snapshot.guest_login && self.snapshot.connection_status == ConnectionStatus::Connected =>
            {
                self.login_form.password.clear();
                self.login_form.remember_password = false;
                let name = self.login_form.username.trim().trim_start_matches('~').to_owned();
                vec![LobbyInternetAction::Guest { name }]
            }
            Message::SubmitGuest => Vec::new(),
            Message::SubmitLogin if self.snapshot.connection_status != ConnectionStatus::Connected => Vec::new(),
            Message::SubmitLogin => match validate_login(&self.login_form.username, &self.login_form.password) {
                Ok(()) => {
                    let username = self.login_form.username.trim().to_owned();
                    let password = self.login_form.password.clone();
                    let remember_password = self.login_form.remember_password;
                    self.login_form.error = None;
                    // Only a successful response from AccountLogic changes the active screen.
                    vec![LobbyInternetAction::Login { username, password, remember_password }]
                }
                Err(err) => {
                    self.login_form.error = Some(err);
                    Vec::new()
                }
            },
            Message::OpenCreateAccount => {
                self.create_account_form.error = None;
                self.snapshot.sub_view = LobbySubView::CreateAccount;
                vec![LobbyInternetAction::OpenCreateAccount]
            }
            Message::IgnoreInit(warning) => {
                if self.snapshot.sub_view != LobbySubView::Login
                    || self.snapshot.connection_status != ConnectionStatus::Disconnected
                    || self.snapshot.init_warning != Some(warning)
                {
                    return Vec::new();
                }
                self.snapshot.init_warning = None;
                self.snapshot.connection_status = ConnectionStatus::Connecting;
                vec![LobbyInternetAction::IgnoreInit(warning)]
            }
            Message::RetryInit => {
                self.snapshot.init_warning = None;
                self.snapshot.connection_status = ConnectionStatus::Connecting;
                vec![LobbyInternetAction::RetryInit]
            }
            Message::CreateUsernameChanged(v) => {
                self.create_account_form.username = v.chars().take(24).collect();
                self.create_account_form.error = None;
                Vec::new()
            }
            Message::CreatePasswordChanged(v) => {
                self.create_account_form.password = v.chars().take(32).collect();
                self.create_account_form.error = None;
                Vec::new()
            }
            Message::CreateConfirmPasswordChanged(v) => {
                self.create_account_form.confirm_password = v.chars().take(32).collect();
                self.create_account_form.error = None;
                Vec::new()
            }
            Message::CreateEmailChanged(v) => {
                self.create_account_form.email = v.chars().take(64).collect();
                self.create_account_form.error = None;
                Vec::new()
            }
            Message::CreateBirthMonthChanged(v) => {
                self.create_account_form.error = None;
                self.create_account_form.birth_month = v.chars().filter(char::is_ascii_digit).take(2).collect();
                Vec::new()
            }
            Message::CreateBirthDayChanged(v) => {
                self.create_account_form.error = None;
                self.create_account_form.birth_day = v.chars().filter(char::is_ascii_digit).take(2).collect();
                Vec::new()
            }
            Message::CreateBirthYearChanged(v) => {
                self.create_account_form.error = None;
                self.create_account_form.birth_year = v.chars().filter(char::is_ascii_digit).take(4).collect();
                Vec::new()
            }
            Message::ToggleNewsletter => {
                self.create_account_form.newsletter = !self.create_account_form.newsletter;
                Vec::new()
            }
            Message::ToggleTouAgreeCheck => {
                if self.snapshot.sub_view == LobbySubView::TermsOfUse {
                    self.create_account_form.tou_accepted = !self.create_account_form.tou_accepted;
                }
                Vec::new()
            }
            Message::AcceptTou | Message::DeclineTou if self.snapshot.sub_view != LobbySubView::TermsOfUse => vec![],
            Message::AcceptTou if !self.create_account_form.tou_accepted => vec![],
            Message::AcceptTou => {
                self.create_account_form.tou_accepted = true;
                self.create_account_form.error = None;
                self.snapshot.sub_view = self.tou_return_view;
                vec![LobbyInternetAction::AcceptTou]
            }
            Message::DeclineTou => {
                self.create_account_form.tou_accepted = false;
                self.snapshot.sub_view = self.tou_return_view;
                vec![LobbyInternetAction::DeclineTou]
            }
            Message::SubmitCreateAccount if self.snapshot.sub_view != LobbySubView::CreateAccount => vec![],
            Message::SubmitCreateAccount => match validate_create_account(&self.create_account_form) {
                Ok(()) => {
                    let username = self.create_account_form.username.trim().to_owned();
                    let password = self.create_account_form.password.clone();
                    let email = self.create_account_form.email.trim().to_owned();
                    self.create_account_form.error = None;
                    // Only a successful response from AccountLogic changes the active screen.
                    let form = &self.create_account_form;
                    vec![LobbyInternetAction::CreateAccount {
                        username,
                        password,
                        email,
                        month: form.birth_month.parse().unwrap_or_default(),
                        day: form.birth_day.parse().unwrap_or_default(),
                        year: form.birth_year.parse().unwrap_or_default(),
                        newsletter: form.newsletter,
                    }]
                }
                Err(err) => {
                    self.create_account_form.error = Some(err);
                    Vec::new()
                }
            },
            Message::CancelCreateAccount => {
                self.create_account_form.error = None;
                self.snapshot.sub_view = LobbySubView::Login;
                vec![LobbyInternetAction::SelectRootTab(RootTab::Internet)]
            }
            Message::ResizePanes(split) => {
                self.split = split;
                Vec::new()
            }
            Message::TogglePane(pane) => {
                self.split.maximized = (self.split.maximized != Some(pane)).then_some(pane);
                Vec::new()
            }
            Message::ChangeRoom | Message::RefreshRooms | Message::PickRoom(..) | Message::JoinPickedRoom => {
                self.edit_rooms(msg)
            }
            Message::SelectRoom(id, name) => {
                if self.lobby_modal != LobbyModal::None || !self.snapshot.is_logged_in {
                    return Vec::new();
                }
                self.snapshot.selected_room = self.snapshot.rooms.iter().position(|r| r.id == id && r.name == name);
                self.join_selected_room()
            }
            Message::OpenCreateRoomModal => {
                self.create_room_form = CreateRoomForm::default();
                self.lobby_modal = LobbyModal::CreateRoom;
                Vec::new()
            }
            Message::CreateRoomNameChanged(v) => {
                self.create_room_form.name = v.chars().take(32).collect();
                self.create_room_form.error = None;
                Vec::new()
            }
            Message::ToggleCreateRoomPassword => {
                self.create_room_form.password_protected = !self.create_room_form.password_protected;
                if !self.create_room_form.password_protected {
                    self.create_room_form.password.clear();
                }
                self.create_room_form.error = None;
                Vec::new()
            }
            Message::CreateRoomPasswordChanged(v) => {
                if self.lobby_modal != LobbyModal::CreateRoom || !self.create_room_form.password_protected {
                    return Vec::new();
                }
                self.create_room_form.password = v.chars().take(24).collect();
                self.create_room_form.error = None;
                Vec::new()
            }
            Message::ConfirmCreateRoom => {
                if self.lobby_modal != LobbyModal::CreateRoom {
                    return Vec::new();
                }
                match check_name_and_password(
                    &self.create_room_form.name,
                    self.create_room_form.password_protected,
                    &self.create_room_form.password,
                ) {
                    Ok(()) => {
                        let name = self.create_room_form.name.trim().to_owned();
                        let password =
                            self.create_room_form.password_protected.then(|| self.create_room_form.password.clone());
                        // Wait for the server's group list before displaying or selecting a new room.
                        self.lobby_modal = LobbyModal::None;
                        self.create_room_form = CreateRoomForm::default();
                        vec![LobbyInternetAction::CreateRoom { name, password }]
                    }
                    Err(err) => {
                        self.create_room_form.error = Some(err);
                        Vec::new()
                    }
                }
            }
            Message::CancelLobbyModal => {
                self.create_room_form = CreateRoomForm::default();
                if self.lobby_modal == LobbyModal::ChooseRoom {
                    self.snapshot.selected_room = self.snapshot.current_room_index();
                }
                self.lobby_modal = LobbyModal::None;
                Vec::new()
            }
            Message::SetGameFilter(filter) => {
                self.snapshot.game_filter = filter;
                // Keep selection valid within filtered list.
                let visible = self.snapshot.filtered_games();
                if let Some(sel) = self.snapshot.selected_game {
                    if !visible.iter().any(|(i, _)| *i == sel) {
                        self.snapshot.selected_game = visible.first().map(|(i, _)| *i);
                    }
                } else {
                    self.snapshot.selected_game = visible.first().map(|(i, _)| *i);
                }
                Vec::new()
            }
            Message::GameInfo(event) => {
                if !self.snapshot.is_logged_in
                    || self.snapshot.sub_view != LobbySubView::InternetLobby
                    || self.lobby_modal != LobbyModal::None
                {
                    return vec![];
                }
                let Some((i, game)) = self.snapshot.games.iter().enumerate().find(|(_, g)| {
                    Server::Internet(g.id) == event.0.server && g.name == event.0.name && self.snapshot.game_visible(g)
                }) else {
                    return vec![];
                };
                if !self.game_menu.accept(&event, &game.details, !self.snapshot.in_staging && game.is_joinable()) {
                    return vec![];
                }
                match event.1 {
                    Choice::Join | Choice::Activate => {
                        self.snapshot.selected_game = Some(i);
                        self.update(Message::JoinSelectedGame)
                    }
                    Choice::Request(request) => vec![LobbyInternetAction::Inspect(event.0, request)],
                    _ => vec![],
                }
            }
            Message::ServerList(edit) => {
                let preset = self.snapshot.server_list.edit(edit);
                if let Some(i) = self.snapshot.selected_game {
                    if !self.snapshot.games.get(i).is_some_and(|g| self.snapshot.game_visible(g)) {
                        self.snapshot.selected_game = None;
                    }
                }
                preset.map(LobbyInternetAction::Preset).into_iter().collect()
            }
            Message::SelectGame(idx) => {
                if self.snapshot.games.get(idx).is_some_and(|g| self.snapshot.game_visible(g)) {
                    self.snapshot.selected_game = Some(idx);
                }
                Vec::new()
            }
            Message::JoinSelectedGame => {
                let Some(idx) = self.snapshot.selected_game else { return Vec::new() };
                let Some(game) = self.snapshot.games.get(idx) else { return Vec::new() };
                if !game.is_joinable() || !self.snapshot.game_visible(game) {
                    return Vec::new();
                }
                vec![LobbyInternetAction::JoinGame { game_id: game.id, game_name: game.name.clone() }]
            }
            Message::HostGame => vec![LobbyInternetAction::HostGame],
            Message::StopRefresh => vec![LobbyInternetAction::StopRefresh],
            Message::RefreshGames => vec![LobbyInternetAction::RefreshGames],
            Message::Users(edit) => self.edit_users(edit),
            Message::Friends(edit) => {
                if self.snapshot.sub_view != LobbySubView::InternetLobby
                    || !self.snapshot.is_logged_in
                    || self.lobby_modal != LobbyModal::None
                {
                    return Vec::new();
                }
                self.user_menu = None;
                self.friends.update(edit, &self.snapshot.friends).map(LobbyInternetAction::Friend).into_iter().collect()
            }
            Message::SelectPlayer(target) => {
                self.snapshot.selected_player = self.snapshot.players.iter().position(|p| target.matches(p));
                Vec::new()
            }
            Message::PrepareWhisperSelected => {
                if let Some(p) = self.selected_player() {
                    if !p.is_local {
                        let peer = p.whisper_target();
                        self.chat_input.prepare_whisper(&self.snapshot.texts.whisper_commands, peer);
                    }
                }
                Vec::new()
            }
            Message::AddSelectedFriend => {
                let Some(idx) = self.snapshot.selected_player else { return Vec::new() };
                let Some(p) = self.snapshot.players.get_mut(idx) else { return Vec::new() };
                if p.is_local {
                    return Vec::new();
                }
                p.is_friend = true;
                vec![LobbyInternetAction::AddFriend(users::Target::from(&*p))]
            }
            Message::ToggleIgnoreSelected => {
                let Some(idx) = self.snapshot.selected_player else { return Vec::new() };
                let Some(p) = self.snapshot.players.get_mut(idx) else { return Vec::new() };
                if p.is_local {
                    return Vec::new();
                }
                p.is_ignored = !p.is_ignored;
                vec![LobbyInternetAction::ToggleIgnore { target: users::Target::from(&*p), ignored: p.is_ignored }]
            }
            Message::SetChatFilter(filter) => {
                self.snapshot.chat_filter = filter;
                Vec::new()
            }
            Message::RecallChat(direction) => {
                self.chat_input.recall(direction);
                Vec::new()
            }
            Message::ChatInputChanged(v) => {
                let t = &self.snapshot.texts;
                self.chat_input.edit_message(
                    v,
                    &t.whisper_commands,
                    &t.reply_commands,
                    self.snapshot.reply_target.as_ref(),
                    |name| self.snapshot.named_peer(name),
                );
                Vec::new()
            }
            Message::SendChat => {
                let texts = &self.snapshot.texts;
                let Some(parsed) = parse_chat_commands(
                    &self.chat_input.value,
                    &texts.whisper_commands,
                    &texts.reply_commands,
                    &texts.clear_commands,
                ) else {
                    return Vec::new();
                };
                if matches!(parsed, ParsedChat::Room(_) | ParsedChat::Clear) {
                    self.chat_input.submit();
                }
                let sender = self.snapshot.texts.user_name(&self.snapshot.username).to_owned();
                match parsed {
                    ParsedChat::Clear => {
                        self.snapshot.chat.clear();
                        vec![LobbyInternetAction::ClearChat]
                    }
                    ParsedChat::Reply(text) => {
                        let Some(target) =
                            self.chat_input.reply(&texts.whisper_commands, self.snapshot.reply_target.as_ref(), &text)
                        else {
                            return Vec::new();
                        };
                        self.snapshot.chat.push(LobbyChatEntry {
                            timestamp: String::new(),
                            sender,
                            recipient: Some(target.name.clone()),
                            text: text.clone(),
                            channel: ChatChannel::Whisper,
                        });
                        vec![LobbyInternetAction::Reply { target, text }]
                    }
                    ParsedChat::Room(text) if text.starts_with('/') => vec![Action::ChatCommand(text)],
                    ParsedChat::Room(text) => {
                        self.snapshot.chat.push(LobbyChatEntry {
                            timestamp: String::new(),
                            sender,
                            recipient: None,
                            text: text.clone(),
                            channel: ChatChannel::Room,
                        });
                        vec![LobbyInternetAction::SendRoomChat(text)]
                    }
                    ParsedChat::Whisper { target, text } => {
                        let Some(target) = self.snapshot.named_peer(&target) else { return Vec::new() };
                        if !self.chat_input.submit_whisper(&target) {
                            return Vec::new();
                        }
                        self.snapshot.chat.push(LobbyChatEntry {
                            timestamp: String::new(),
                            sender,
                            recipient: Some(target.name.clone()),
                            text: text.clone(),
                            channel: ChatChannel::Whisper,
                        });
                        vec![LobbyInternetAction::SendWhisper { target, text }]
                    }
                }
            }
            // in a game the lobby may ask first: the screen follows once this player is signed out
            Message::Logout if self.snapshot.in_staging => vec![LobbyInternetAction::Logout],
            Message::Logout => {
                self.chat_input = ChatInput::default();
                self.split = Split::default();
                self.friends = friends::Panel::default();
                self.user_menu = None;
                self.snapshot.is_logged_in = false;
                self.snapshot.connection_status = ConnectionStatus::Connected;
                self.snapshot.sub_view = LobbySubView::Login;
                self.lobby_modal = LobbyModal::None;
                vec![LobbyInternetAction::Logout]
            }
        }
    }
}
