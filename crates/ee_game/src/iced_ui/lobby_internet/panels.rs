//! The lobby's panels: the server's header, the rooms, the games, the players, the chat, and the form of a new room.

use super::*;
use iced_widget::column;

impl<'a> InternetLobbyView<'a> {
    pub(super) fn view_main_server_header<R: UiRenderer + 'static>(&self, sx: f32, sy: f32) -> Element<'a, Message, R> {
        let s = self.screen;
        let t = &s.snapshot.texts;
        let skin = &s.assets.skin;
        let lan = &skin.layout.lan;
        let header = server_list::Header {
            filters: &s.snapshot.server_list,
            labels: &t.server_labels,
            skin,
            scale: [sx, sy],
            message: Message::ServerList,
        };
        let col_cell = |col: Column, label: &str, w: Length| -> Element<'a, Message, R> {
            let title = header.filters.title(col, label);
            let hdr_bg = NineSlicePanel::new(skin.header_button.frames[0].clone(), 1.0, 1.0);
            // the header button's text (DefaultFont) 12 in and 6 down, as on the LAN screen's list
            let hdr_lbl = container(s.lobby_text(&title, LobbyFontId::Default, sy, Color::WHITE))
                .width(Length::Fill)
                .height(Length::Fill)
                .clip(true)
                .padding(iced_core::Padding {
                    left: (12.0 * sx).round(),
                    top: (6.0 * sy).round(),
                    ..iced_core::Padding::ZERO
                });
            let top_btn = container(Stack::new().push(hdr_bg).push(hdr_lbl))
                .width(Length::Fill)
                .height(Length::Fixed(27.0 * sy))
                .style(|_| container::Style { background: Some(skin::TRANSLUCENT_BG.into()), ..Default::default() });
            header.cell(col, label, w, top_btn.into())
        };

        let cols = row![
            col_cell(Column::Icon, &t.icon_name, Length::Fixed(lan.col_icon_w * sx)),
            col_cell(Column::Skill, &t.skill, Length::Fixed(lan.col_skill_w * sx)),
            col_cell(Column::Name, &t.game_name, Length::Fill),
            col_cell(Column::Epoch, &t.starting_epoch, Length::Fixed(150.0 * sx)),
            col_cell(Column::MapType, &t.map_type, Length::Fixed(150.0 * sx)),
            col_cell(Column::Players, &t.players, Length::Fixed(lan.col_players_w * sx)),
            col_cell(Column::Ping, &t.ping, Length::Fixed(lan.col_ping_w * sx)),
            Space::new().width(Length::Fixed(4.0 * sx)),
        ]
        .width(Length::Fill)
        .height(Length::Fill);

        container(cols)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| container::Style {
                border: Border { color: Color::WHITE, width: 1.0, radius: 0.0.into() },
                ..Default::default()
            })
            .into()
    }

    pub(super) fn view_room_list<R: UiRenderer + 'static>(&self, sx: f32, sy: f32) -> Element<'a, Message, R> {
        let s = self.screen;
        let mut col = column![].spacing(2.0 * sy).width(Length::Fill);
        for (idx, room) in s.snapshot.rooms.iter().enumerate() {
            let selected = s.snapshot.selected_room == Some(idx);
            let label = if room.has_password { format!("* {}", room.name) } else { room.name.clone() };
            let r_row = row![
                container(self.screen.label(
                    &label,
                    if selected { LobbyFontId::Bold } else { LobbyFontId::Default },
                    sy,
                    Color::WHITE
                ))
                .width(Length::Fill),
                self.screen.label(&format!("{}", room.user_count), LobbyFontId::Default, sy, SUBHEADER_COLOR),
            ]
            .padding([3.0 * sy, 5.0 * sx])
            .align_y(alignment::Vertical::Center);

            let btn: Element<'a, Message, R> = button(r_row)
                .on_press(Message::SelectRoom(room.id, room.name.clone()))
                .width(Length::Fill)
                .padding(0)
                .style(row_button_style(selected, idx % 2 == 1))
                .into();
            let item: Element<'a, Message, R> = if let Some(&key) = ROOM_ROW_KEYS.get(idx) {
                ProbeWrap::new(key, room.name.clone(), btn).into()
            } else {
                btn
            };
            col = col.push(item);
        }

        let create_btn: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_room_create",
            s.snapshot.texts.create_room.clone(),
            self.screen
                .option_button(s.snapshot.texts.create_room.as_str(), sx, sy)
                .translucent(true)
                .on_press(Message::OpenCreateRoomModal),
        )
        .into();

        column![
            self.screen.label(&s.snapshot.texts.rooms_title, LobbyFontId::Bold, sy, LOGIN_TITLE_COLOR),
            Space::new().height(4.0 * sy),
            scrollable(col).width(Length::Fill).height(Length::Fill),
            Space::new().height(4.0 * sy),
            container(create_btn).width(Length::Fill).height(Length::Fixed(26.0 * sy)),
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    pub(super) fn view_game_list<R: UiRenderer + 'static>(&self, sx: f32, sy: f32) -> Element<'a, Message, R> {
        let s = self.screen;
        let skin = &s.assets.skin;
        let t = &s.snapshot.texts;
        let visible = s.snapshot.filtered_games();
        let hdr_px = (11.0 * sy).round().clamp(8.5, 14.0);

        let filter_btn = |f: GameFilter, key: &'static str, label: &'a str| -> Element<'a, Message, R> {
            let active = s.snapshot.game_filter == f;
            ProbeWrap::new(
                key,
                label,
                self.screen
                    .option_button(label, sx, sy)
                    .translucent(true)
                    .active(active)
                    .on_press(Message::SetGameFilter(f)),
            )
            .into()
        };

        let filter_name = match s.snapshot.game_filter {
            GameFilter::All => &t.no_filter,
            GameFilter::OpenOnly => &t.open_filter,
        };
        let filter_inner =
            filter_name.strip_prefix('(').and_then(|inner| inner.strip_suffix(')')).unwrap_or(filter_name);
        let pending = s.snapshot.pending_pings;
        let (refresh, summary) =
            t.server_labels.status(pending, &t.refresh, &t.list_summary, visible.len(), filter_inner);
        let title_bar = row![
            self.screen.label(&summary, LobbyFontId::Bold, sy, LOGIN_TITLE_COLOR),
            Space::new().width(Length::Fill),
            container(filter_btn(GameFilter::All, "lobby_filter_all", &t.no_filter))
                .width(Length::Fixed(84.0 * sx))
                .height(Length::Fixed(22.0 * sy)),
            Space::new().width(6.0 * sx),
            container(filter_btn(GameFilter::OpenOnly, "lobby_filter_open", &t.open_filter))
                .width(Length::Fixed(68.0 * sx))
                .height(Length::Fixed(22.0 * sy)),
        ]
        .align_y(alignment::Vertical::Center);

        let hdr_cell = |col: Column, label: &'a str, portion: u16| -> Element<'a, Message, R> {
            let title = s.snapshot.server_list.title(col, label);
            container(
                LobbyButton::new(skin.header_button.clone(), title, hdr_px, sx, sy)
                    .on_press(Message::ServerList(server_list::Edit::Sort(col))),
            )
            .width(Length::FillPortion(portion))
            .height(Length::Fixed(22.0 * sy))
            .into()
        };
        let header = row![
            hdr_cell(Column::Name, t.game_name.as_str(), 4),
            hdr_cell(Column::Players, t.players.as_str(), 2),
            hdr_cell(Column::Skill, t.skill.as_str(), 2),
            hdr_cell(Column::Status, t.status_title.as_str(), 3),
            hdr_cell(Column::Ping, t.ping.as_str(), 1),
        ]
        .width(Length::Fill);

        // Status is a complete localized sentence. Give it a quarter of the row,
        // reserving the two horizontal insets and space for the scrollbar.
        let panel = skin.layout.internet.games_panel;
        let status_width = (panel[2] - panel[0] - 40.0) * sx / 4.0;
        let mut rows_col = column![].spacing(2.0 * sy).width(Length::Fill);
        for (vis_idx, (orig_idx, game)) in visible.into_iter().enumerate() {
            let selected = s.snapshot.selected_game == Some(orig_idx);
            let info = info::Row {
                target: info::Target { server: Server::Internet(game.id), name: game.name.clone() },
                joinable: !s.snapshot.in_staging && game.is_joinable(),
                details: &game.details,
                map: &game.map_type,
                labels: &t.game_info,
                menu: &s.game_menu,
                skin,
                scale: [sx, sy],
                message: Message::GameInfo,
            };
            let name_lbl = if game.has_password { format!("* {}", game.name) } else { game.name.clone() };
            let r = row![
                container(self.screen.label(
                    &name_lbl,
                    if selected { LobbyFontId::Bold } else { LobbyFontId::Default },
                    sy,
                    Color::WHITE
                ))
                .width(Length::FillPortion(4))
                .clip(true),
                container(self.screen.label(&game.players_label(), LobbyFontId::Default, sy, Color::WHITE))
                    .width(Length::FillPortion(2))
                    .clip(true),
                container(self.screen.label(t.skill_level(game.skill_level), LobbyFontId::Default, sy, MUTED_TEXT))
                    .width(Length::FillPortion(2))
                    .clip(true),
                container(self.screen.paragraph(
                    game.mismatch.map_or_else(|| t.game_status(game.status), |reason| t.mismatch_label(reason)),
                    LobbyFontId::Bold,
                    sy,
                    if game.mismatch.is_some() { GameStatus::Full.color() } else { game.status.color() },
                    status_width,
                    false
                ))
                .width(Length::FillPortion(3))
                .clip(true),
                container(self.screen.label(&game.ping_label(&t.game_info), LobbyFontId::Default, sy, MUTED_TEXT))
                    .width(Length::FillPortion(1))
                    .clip(true),
            ]
            .align_y(alignment::Vertical::Center)
            .padding([3.0 * sy, 6.0 * sx]);

            let btn: Element<'a, Message, R> = info
                .button(r, Message::SelectGame(orig_idx), selected)
                .style(row_button_style(selected, vis_idx % 2 == 1))
                .into();
            let item: Element<'a, Message, R> = if let Some(&key) = GAME_ROW_KEYS.get(vis_idx) {
                ProbeWrap::new(key, game.name.clone(), btn).into()
            } else {
                btn
            };
            rows_col = rows_col.push(info.wrap(vis_idx == 0, item));
        }

        let can_join = !s.snapshot.in_staging
            && s.snapshot.selected_game.and_then(|i| s.snapshot.games.get(i)).is_some_and(LobbyGameRow::is_joinable);
        let join_btn: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_game_join",
            t.join_game.clone(),
            self.screen
                .option_button(t.join_game.as_str(), sx, sy)
                .translucent(true)
                .disabled(!can_join)
                .on_press_maybe(can_join.then_some(Message::JoinSelectedGame)),
        )
        .into();
        let host_btn: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_game_host",
            t.host_game.clone(),
            self.screen
                .option_button(t.host_game.as_str(), sx, sy)
                .translucent(true)
                .disabled(s.snapshot.in_staging)
                .on_press_maybe((!s.snapshot.in_staging).then_some(Message::HostGame)),
        )
        .into();
        let refresh_btn: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_game_refresh",
            refresh,
            self.screen.option_button(refresh, sx, sy).translucent(true).on_press(if pending == 0 {
                Message::RefreshGames
            } else {
                Message::StopRefresh
            }),
        )
        .into();

        column![
            title_bar,
            Space::new().height(4.0 * sy),
            header,
            Space::new().height(2.0 * sy),
            scrollable(rows_col).width(Length::Fill).height(Length::Fill),
            Space::new().height(4.0 * sy),
            row![
                Space::new().width(Length::Fill),
                container(join_btn).width(Length::Fixed(128.0 * sx)).height(Length::Fixed(28.0 * sy)),
                Space::new().width(10.0 * sx),
                container(host_btn).width(Length::Fixed(128.0 * sx)).height(Length::Fixed(28.0 * sy)),
                Space::new().width(10.0 * sx),
                container(refresh_btn).width(Length::Fixed(128.0 * sx)).height(Length::Fixed(28.0 * sy)),
            ],
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    pub(super) fn view_player_list<R: UiRenderer + 'static>(&self, sx: f32, sy: f32) -> Element<'a, Message, R> {
        let s = self.screen;
        let tabs = row![self.friend_tab(false, sx, sy), self.friend_tab(true, sx, sy)]
            .height(Length::Fixed(24.0 * sy))
            .width(Length::Fill);
        if let Some(panel) = self.side_panel(sx, sy) {
            return column![tabs, panel].spacing(4.0 * sy).height(Length::Fill).into();
        }
        let mut col = column![].spacing(2.0 * sy).width(Length::Fill);
        for (idx, p) in s.snapshot.players.iter().enumerate() {
            let selected = s.snapshot.selected_player == Some(idx);
            let badges = p.badges(&s.snapshot.texts);
            let name_color = if p.is_moderator {
                BADGE_MOD_COLOR
            } else if p.is_friend {
                BADGE_FRIEND_COLOR
            } else if p.is_ignored || p.is_muted {
                MUTED_TEXT
            } else {
                Color::WHITE
            };
            let label = if badges.is_empty() { p.name.clone() } else { format!("{} {badges}", p.name) };
            let p_row = row![container(self.screen.label(
                &label,
                if selected || p.is_local { LobbyFontId::Bold } else { LobbyFontId::Default },
                sy,
                name_color
            ))]
            .padding([3.0 * sy, 5.0 * sx]);

            let btn: Element<'a, Message, R> = button(p_row)
                .on_press(Message::SelectPlayer(p.into()))
                .width(Length::Fill)
                .padding(0)
                .style(row_button_style(selected, idx % 2 == 1))
                .into();
            let btn = self.player_target(p, btn);
            let item: Element<'a, Message, R> = if let Some(&key) = PLAYER_ROW_KEYS.get(idx) {
                ProbeWrap::new(key, p.name.clone(), btn).into()
            } else {
                btn
            };
            col = col.push(item);
        }

        let has_remote_target = s.selected_player().is_some_and(|p| !p.is_local);
        let t = &s.snapshot.texts;
        let ignore_label = if s.selected_player().is_some_and(|p| p.is_ignored) { &t.unignore } else { &t.ignore };
        let opt_btn = |key: &'static str, label: &'a str, msg: Option<Message>| -> Element<'a, Message, R> {
            ProbeWrap::new(
                key,
                label,
                self.screen.option_button(label, sx, sy).translucent(true).disabled(msg.is_none()).on_press_maybe(msg),
            )
            .into()
        };

        let whisper_btn = opt_btn(
            "lobby_player_whisper",
            t.whisper.as_str(),
            has_remote_target.then_some(Message::PrepareWhisperSelected),
        );
        let friend_btn = opt_btn(
            "lobby_player_friend",
            t.add_friend.as_str(),
            has_remote_target.then_some(Message::AddSelectedFriend),
        );
        let ignore_btn = opt_btn(
            "lobby_player_ignore",
            ignore_label.as_str(),
            has_remote_target.then_some(Message::ToggleIgnoreSelected),
        );

        let action_rows = column![
            row![
                container(whisper_btn).width(Length::Fill).height(Length::Fixed(22.0 * sy)),
                Space::new().width(4.0 * sx),
                container(friend_btn).width(Length::Fill).height(Length::Fixed(22.0 * sy)),
            ],
            Space::new().height(3.0 * sy),
            row![
                container(ignore_btn).width(Length::Fill).height(Length::Fixed(22.0 * sy)),
                Space::new().width(4.0 * sx),
                Space::new().width(Length::Fill),
            ],
        ];

        column![
            tabs,
            Space::new().height(4.0 * sy),
            scrollable(col).width(Length::Fill).height(Length::Fill),
            Space::new().height(4.0 * sy),
            action_rows,
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    pub(super) fn view_chat_panel<R: UiRenderer + 'static>(
        &self,
        sx: f32,
        sy: f32,
        font_norm: Font,
    ) -> Element<'a, Message, R> {
        let s = self.screen;
        let t = &s.snapshot.texts;
        let chan_btn = |ch: Option<ChatChannel>, key: &'static str| -> Element<'a, Message, R> {
            let active = s.snapshot.chat_filter == ch;
            let label = t.channel(ch);
            ProbeWrap::new(
                key,
                label,
                self.screen
                    .option_button(label, sx, sy)
                    .translucent(true)
                    .active(active)
                    .on_press(Message::SetChatFilter(ch)),
            )
            .into()
        };

        let header = row![
            container(chan_btn(None, "lobby_chat_all"))
                .width(Length::Fixed(96.0 * sx))
                .height(Length::Fixed(22.0 * sy)),
            Space::new().width(4.0 * sx),
            container(chan_btn(Some(ChatChannel::Room), "lobby_chat_room"))
                .width(Length::Fixed(62.0 * sx))
                .height(Length::Fixed(22.0 * sy)),
            Space::new().width(4.0 * sx),
            container(chan_btn(Some(ChatChannel::Whisper), "lobby_chat_whisper"))
                .width(Length::Fixed(78.0 * sx))
                .height(Length::Fixed(22.0 * sy)),
            Space::new().width(4.0 * sx),
            container(chan_btn(Some(ChatChannel::System), "lobby_chat_system"))
                .width(Length::Fixed(68.0 * sx))
                .height(Length::Fixed(22.0 * sy)),
        ]
        .align_y(alignment::Vertical::Center);

        let panel = s.assets.skin.layout.internet.chat_panel;
        let lines = self.chat_lines::<R>(sx, sy, panel[2] - panel[0], 24.0);

        let log_box: Element<'a, Message, R> = Stack::with_children(vec![
            Element::from(SunkenFrame3D { thickness: 1.0, fill: None }),
            container(scrollable(lines).anchor_bottom().width(Length::Fill).height(Length::Fill))
                .padding([4.0 * sy, 6.0 * sx])
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
        ])
        .width(Length::Fill)
        .height(Length::Fill)
        .into();

        let chat_edit = text_input("", &s.chat_input.value)
            .on_input(Message::ChatInputChanged)
            .on_submit(Message::SendChat)
            .size((11.5 * sy).max(9.0))
            .font(font_norm)
            .padding([4.0 * sy, 6.0 * sx])
            .style(input_style);
        let chat_edit_probed: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_chat_input",
            s.chat_input.value.clone(),
            with_history(chat_edit, Message::RecallChat),
        )
        .into();
        let send_btn: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_chat_send",
            t.send.clone(),
            self.screen.option_button(t.send.as_str(), sx, sy).translucent(true).on_press(Message::SendChat),
        )
        .into();

        column![
            header,
            Space::new().height(4.0 * sy),
            log_box,
            Space::new().height(4.0 * sy),
            row![
                container(chat_edit_probed).width(Length::Fill).height(Length::Fixed(24.0 * sy)),
                Space::new().width(6.0 * sx),
                container(send_btn).width(Length::Fixed(76.0 * sx)).height(Length::Fixed(24.0 * sy)),
            ]
            .align_y(alignment::Vertical::Center),
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    pub(super) fn push_create_room_modal<R: UiRenderer + 'static>(
        &self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        let s = self.screen;
        let skin = &s.assets.skin;
        let modal_rect = skin.layout.internet.lobby_modal;
        let f = &s.create_room_form;
        let t = &s.snapshot.texts;
        let font_norm = theme::sans(iced_core::font::Weight::Normal);

        layers.push(place_design(modal_rect, size, NineSlicePanel::new(skin.dialog_back.clone(), sx, sy)));

        let close_x: Element<'a, Message, R> =
            LobbySpriteButton::new(skin.close_button.clone(), Some(Message::CancelLobbyModal)).into();

        let name_in = text_input("", &f.name)
            .on_input(Message::CreateRoomNameChanged)
            .on_submit(Message::ConfirmCreateRoom)
            .size((12.0 * sy).max(9.0))
            .font(font_norm)
            .padding([4.0 * sy, 6.0 * sx])
            .style(input_style);
        let name_probed: Element<'a, Message, R> =
            ProbeWrap::new("lobby_create_room_name", f.name.clone(), name_in).into();

        let pw_toggle: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_create_room_pw_toggle",
            t.password_protect.clone(),
            LobbyCheck::new(
                skin.checkbox.clone(),
                f.password_protected,
                t.password_protect.as_str(),
                (12.0 * sy).max(9.0),
                sx,
                sy,
            )
            .lobby_font(&s.fonts, s.assets.fonts.get(LobbyFontId::Default), sy)
            .on_press_maybe(Some(Message::ToggleCreateRoomPassword)),
        )
        .into();

        let pw_in = text_input("", &f.password)
            .secure(true)
            .on_input_maybe(f.password_protected.then_some(Message::CreateRoomPasswordChanged))
            .on_submit_maybe(f.password_protected.then_some(Message::ConfirmCreateRoom))
            .size((12.0 * sy).max(9.0))
            .font(font_norm)
            .padding([4.0 * sy, 6.0 * sx])
            .style(input_style);
        let pw_probed: Element<'a, Message, R> =
            ProbeWrap::new("lobby_create_room_pw", "*".repeat(f.password.len()), pw_in).into();

        let error_line: Element<'a, Message, R> = match f.error {
            Some(e) => self.screen.label(t.error(e), LobbyFontId::Bold, sy, ERROR_RED),
            None => Space::new().height(14.0 * sy).into(),
        };

        let confirm_btn: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_create_room_confirm",
            t.create.clone(),
            self.screen.option_button(t.create.as_str(), sx, sy).translucent(true).on_press(Message::ConfirmCreateRoom),
        )
        .into();
        let cancel_btn: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_create_room_cancel",
            t.cancel.clone(),
            self.screen.option_button(t.cancel.as_str(), sx, sy).translucent(true).on_press(Message::CancelLobbyModal),
        )
        .into();

        let body = column![
            row![
                container(self.screen.label(&t.create_room_title, LobbyFontId::Bold, sy, LOGIN_TITLE_COLOR))
                    .width(Length::Fill),
                container(close_x).width(Length::Fixed(20.0 * sx)).height(Length::Fixed(20.0 * sy)),
            ]
            .align_y(alignment::Vertical::Center),
            Space::new().height(4.0 * sy),
            container(Element::from(EtchedSeparator)).width(Length::Fill).height(Length::Fixed(2.0)),
            Space::new().height(12.0 * sy),
            self.screen.label(&t.room_name, LobbyFontId::Bold, sy, Color::WHITE),
            Space::new().height(4.0 * sy),
            container(name_probed).width(Length::Fill).height(Length::Fixed(26.0 * sy)),
            Space::new().height(10.0 * sy),
            container(pw_toggle).height(Length::Fixed(22.0 * sy)),
            Space::new().height(6.0 * sy),
            container(pw_probed).width(Length::Fill).height(Length::Fixed(26.0 * sy)),
            Space::new().height(8.0 * sy),
            error_line,
            Space::new().height(Length::Fill),
            row![
                Space::new().width(Length::Fill),
                container(confirm_btn).width(Length::Fixed(124.0 * sx)).height(Length::Fixed(30.0 * sy)),
                Space::new().width(14.0 * sx),
                container(cancel_btn).width(Length::Fixed(124.0 * sx)).height(Length::Fixed(30.0 * sy)),
                Space::new().width(Length::Fill),
            ],
        ]
        .padding([16.0 * sy, 28.0 * sx])
        .width(Length::Fill)
        .height(Length::Fill);

        layers.push(place_design(modal_rect, size, body));
    }
}
