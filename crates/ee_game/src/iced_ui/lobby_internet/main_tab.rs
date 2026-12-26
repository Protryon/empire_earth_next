//! The Internet tab: its layers, the game list and the chat.

use super::*;
use iced_widget::column;

impl<'a> InternetLobbyView<'a> {
    pub(super) fn push_lobby_layers<R: UiRenderer + 'static>(
        &self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        let s = self.screen;
        let skin = &s.assets.skin;
        let tab_bg = skin.layout.root.tab_bg;
        let ly = &skin.layout.internet;
        let font_norm = theme::sans(iced_core::font::Weight::Normal);

        let show_rooms_sidebar = !s.snapshot.rooms.is_empty();
        if !show_rooms_sidebar {
            self.push_main_internet_tab_layers(layers, size, sx, sy);
            return;
        }
        // 1. Top-left: Room List sidebar (`SunkenFrame3D` translucent lobby panel)
        layers.push(place_in_tab_bg(
            ly.rooms_panel,
            tab_bg,
            size,
            SunkenFrame3D { thickness: 2.0, fill: Some(skin::TRANSLUCENT_BG) },
        ));
        let rooms_content = self.view_room_list(sx, sy);
        layers.push(place_in_tab_bg(
            ly.rooms_panel,
            tab_bg,
            size,
            container(rooms_content).padding([6.0 * sy, 8.0 * sx]).width(Length::Fill).height(Length::Fill),
        ));

        // 2. Top: ServerListCtrl Game List
        layers.push(place_in_tab_bg(
            ly.games_panel,
            tab_bg,
            size,
            SunkenFrame3D { thickness: 1.0, fill: Some(skin::TRANSLUCENT_BG) },
        ));
        let games_content = self.view_game_list(sx, sy);
        layers.push(place_in_tab_bg(
            ly.games_panel,
            tab_bg,
            size,
            container(games_content).padding([4.0 * sy, 6.0 * sx]).width(Length::Fill).height(Length::Fill),
        ));

        // 3. Middle horizontal splitter bar
        layers.push(place_in_tab_bg(ly.splitter_bar, tab_bg, size, SunkenFrame3D { thickness: 1.0, fill: None }));
        let active_room = s.current_room_label();
        let change = self.screen.label(&s.snapshot.texts.change_room, LobbyFontId::Bold, sy, Color::WHITE);
        let splitter_row = row![
            ProbeWrap::new(
                "lobby_change_room",
                s.snapshot.texts.change_room.clone(),
                iced_widget::mouse_area(change).on_press(Message::ChangeRoom)
            ),
            Space::new().width(8.0 * sx),
            self.screen.label(active_room, LobbyFontId::Default, sy, Color::WHITE),
            Space::new().width(Length::Fill),
        ]
        .align_y(alignment::Vertical::Center)
        .padding([0.0, 8.0 * sx]);
        layers.push(place_in_tab_bg(
            ly.splitter_bar,
            tab_bg,
            size,
            container(splitter_row).width(Length::Fill).height(Length::Fill).align_y(alignment::Vertical::Center),
        ));

        // 4. Bottom-left: ChatCtrl
        layers.push(place_in_tab_bg(
            ly.chat_panel,
            tab_bg,
            size,
            SunkenFrame3D { thickness: 1.0, fill: Some(skin::TRANSLUCENT_BG) },
        ));
        let chat_content = self.view_chat_panel(sx, sy, font_norm);
        layers.push(place_in_tab_bg(
            ly.chat_panel,
            tab_bg,
            size,
            container(chat_content).padding([4.0 * sy, 6.0 * sx]).width(Length::Fill).height(Length::Fill),
        ));

        // 5. Bottom-right: UserListTabCtrl
        layers.push(place_in_tab_bg(
            ly.users_panel,
            tab_bg,
            size,
            SunkenFrame3D { thickness: 1.0, fill: Some(skin::TRANSLUCENT_BG) },
        ));
        let players_content = self.view_player_list(sx, sy);
        layers.push(place_in_tab_bg(
            ly.users_panel,
            tab_bg,
            size,
            container(players_content).padding([4.0 * sy, 6.0 * sx]).width(Length::Fill).height(Length::Fill),
        ));

        // 6. Optional Lobby Modal overlay (`GenericDialog.cfg` / `Dialog2.png`)
        self.push_active_lobby_modal(layers, size, sx, sy);
    }

    fn push_active_lobby_modal<R: UiRenderer + 'static>(
        &self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        if self.screen.lobby_modal != LobbyModal::None {
            layers.push(Element::new(backdrop::Backdrop));
        }
        match &self.screen.lobby_modal {
            LobbyModal::None => {}
            LobbyModal::ChooseRoom => self.push_room_picker(layers, size, sx, sy),
            LobbyModal::CreateRoom => self.push_create_room_modal(layers, size, sx, sy),
        }
    }

    /// Authentic `MainInternetTab.cfg` layout at `1024x768`: full-width `ServerListCtrl` on top,
    /// horizontal `UpDownSplit` bar with `Change Room` + room label + splitter arrows, `ChatCtrl` on
    /// bottom-left, and tabbed `UserListTabCtrl` (`Users` / `Friends` + `Whisper` / `Ignore`) on bottom-right.
    fn push_main_internet_tab_layers<R: UiRenderer + 'static>(
        &self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        let s = self.screen;
        let tab_bg = s.assets.skin.layout.root.tab_bg;
        let t = &s.snapshot.texts;
        let dy = s.split.dy();
        if s.split.maximized != Some(LobbyPane::Chat) {
            self.push_main_games(layers, size, sx, sy, dy);
        }
        // 2. Horizontal splitter bar (`y = 384..405`) with `Change Room` button + room label + up/down arrows
        layers.push(place_in_tab_bg(
            [9.0, 384.0 + dy, 1015.0, 405.0 + dy],
            tab_bg,
            size,
            SunkenFrame3D { thickness: 2.0, fill: None },
        ));
        let change_room_btn: Element<'a, Message, R> = self
            .screen
            .option_button(t.change_room.as_str(), sx, sy)
            .translucent(true)
            .single_line(true)
            .on_press(Message::ChangeRoom)
            .into();
        layers.push(place_in_tab_bg(
            [14.0, 388.0 + dy, 138.0, 403.0 + dy],
            tab_bg,
            size,
            ProbeWrap::new("lobby_change_room", t.change_room.clone(), change_room_btn),
        ));
        layers.push(place_in_tab_bg(
            [144.0, 387.0 + dy, 975.0, 403.0 + dy],
            tab_bg,
            size,
            // the room label (RoomLabelCtrl.cfg: BoldFont)
            s.lobby_text(s.current_room_label(), LobbyFontId::Bold, sy, Color::WHITE),
        ));
        let arrow_box = |key: &'static str, glyph: &'static str, pane: LobbyPane| -> Element<'a, Message, R> {
            let selected = s.split.maximized == Some(pane);
            let arrow = container(self.screen.label(glyph, LobbyFontId::Bold, sy, Color::from_rgb8(200, 200, 200)))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(alignment::Horizontal::Center)
                .align_y(alignment::Vertical::Center)
                .style(move |_| container::Style {
                    background: Some(Color::from_rgba(0.0, 0.0, 0.0, 0.75).into()),
                    border: Border {
                        color: if selected { Color::WHITE } else { Color::from_rgb8(113, 111, 100) },
                        width: 1.0,
                        radius: 0.0.into(),
                    },
                    ..Default::default()
                });
            ProbeWrap::new(key, glyph.to_owned(), iced_widget::mouse_area(arrow).on_press(Message::TogglePane(pane)))
                .into()
        };
        layers.push(place_in_tab_bg(
            [979.0, 387.0 + dy, 996.0, 403.0 + dy],
            tab_bg,
            size,
            arrow_box("lobby_split_up", "^", LobbyPane::Chat),
        ));
        layers.push(place_in_tab_bg(
            [996.0, 387.0 + dy, 1013.0, 403.0 + dy],
            tab_bg,
            size,
            arrow_box("lobby_split_down", "v", LobbyPane::Games),
        ));

        if s.split.maximized != Some(LobbyPane::Games) {
            self.push_main_chat(layers, size, sx, sy, dy);
        }
        layers.push(place_in_tab_bg(tab_bg, tab_bg, size, Element::new(s.split)));
        self.push_active_lobby_modal(layers, size, sx, sy);
    }

    fn push_main_games<R: UiRenderer + 'static>(
        &self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        sx: f32,
        sy: f32,
        dy: f32,
    ) {
        let s = self.screen;
        let skin = &s.assets.skin;
        let tab_bg = skin.layout.root.tab_bg;
        let lan = &skin.layout.lan;
        let t = &s.snapshot.texts;

        // 1. Top `ServerListCtrl`: 2px sunken translucent frame + 7-column header + game rows
        layers.push(place_in_tab_bg(
            [9.0, 104.0, 1015.0, 330.0 + dy],
            tab_bg,
            size,
            SunkenFrame3D { thickness: 2.0, fill: Some(skin::TRANSLUCENT_BG) },
        ));
        layers.push(place_in_tab_bg([11.0, 106.0, 1013.0, 156.0], tab_bg, size, self.view_main_server_header(sx, sy)));
        // the Skill header's own 1-pixel rule down its left side, through the filter row (`ServerListCtrl.cfg`)
        let skill_x = 11.0 + lan.col_icon_w;
        layers.push(place_in_tab_bg(
            [skill_x, 106.0, skill_x + 1.0, 156.0],
            tab_bg,
            size,
            container(Space::new().width(Length::Fill).height(Length::Fill))
                .width(Length::Fill)
                .height(Length::Fill)
                .style(|_| container::Style { background: Some(Color::WHITE.into()), ..Default::default() }),
        ));

        let visible = s.snapshot.filtered_games();
        let mut rows_col = column![].spacing(2.0 * sy).width(Length::Fill);
        for (vis_idx, (orig_idx, game)) in visible.iter().enumerate() {
            let selected = s.snapshot.selected_game == Some(*orig_idx);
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
            // Match the LAN browser's narrow Skill column with the lobby's own 16px icons.
            let skill: Element<'a, Message, R> = match game.skill_level {
                n @ 1..=4 => image(skin.skill_icons[usize::from(n) - 1].clone())
                    .width(16.0 * sx)
                    .height(16.0 * sy)
                    .content_fit(iced_core::ContentFit::Contain)
                    .into(),
                _ => Space::new().into(),
            };
            let r = row![
                info.toggle(
                    container(
                        image(if game.details.show {
                            skin.game_open_icon.clone()
                        } else {
                            skin.game_closed_icon.clone()
                        })
                        .width(16. * sx)
                        .height(16. * sy)
                        .content_fit(iced_core::ContentFit::Contain)
                    )
                    .width(Length::Fixed(lan.col_icon_w * sx))
                    .align_x(alignment::Horizontal::Center)
                    .into(),
                    vis_idx == 0
                ),
                container(skill).align_x(alignment::Horizontal::Center).width(Length::Fixed(lan.col_skill_w * sx)),
                container(self.screen.label(
                    &name_lbl,
                    if selected { LobbyFontId::Bold } else { LobbyFontId::Default },
                    sy,
                    Color::WHITE
                ))
                .width(Length::Fill)
                .clip(true),
                container(self.screen.label(&game.starting_epoch, LobbyFontId::Default, sy, Color::WHITE))
                    .width(Length::Fixed(150.0 * sx))
                    .clip(true),
                container(self.screen.label(
                    game.mismatch.map_or(game.map_type.as_str(), |reason| t.mismatch_label(reason)),
                    LobbyFontId::Default,
                    sy,
                    Color::WHITE
                ))
                .width(Length::Fixed(150.0 * sx))
                .clip(true),
                container(self.screen.label(&game.players_label(), LobbyFontId::Default, sy, Color::WHITE))
                    .width(Length::Fixed(lan.col_players_w * sx))
                    .clip(true),
                container(self.screen.label(&game.ping_label(&t.game_info), LobbyFontId::Default, sy, MUTED_TEXT))
                    .width(Length::Fixed(lan.col_ping_w * sx))
                    .clip(true),
            ]
            .align_y(alignment::Vertical::Center)
            .padding([3.0 * sy, 4.0 * sx]);
            let btn: Element<'a, Message, R> = info
                .button(r, Message::SelectGame(*orig_idx), selected)
                .style(row_button_style(selected, vis_idx % 2 == 1))
                .into();
            let item: Element<'a, Message, R> = if let Some(&key) = GAME_ROW_KEYS.get(vis_idx) {
                ProbeWrap::new(key, game.name.clone(), btn).into()
            } else {
                btn
            };
            rows_col = rows_col.push(info.wrap(vis_idx == 0, item));
        }
        layers.push(place_in_tab_bg(
            [11.0, 156.0, 1013.0, 328.0 + dy],
            tab_bg,
            size,
            scrollable(rows_col).width(Length::Fill).height(Length::Fill),
        ));

        // Bottom-left `Games: 0 (0)` summary + Join Game / Host Game / Refresh List buttons
        let pending = s.snapshot.pending_pings;
        let (refresh, summary) = t.server_labels.status(
            pending,
            &t.refresh_list,
            &t.list_summary,
            visible.len(),
            &s.snapshot.games.len().to_string(),
        );
        // the summary label's text (DefaultFont) 2 below the label's top, as on the LAN screen
        layers.push(place_in_tab_bg(
            [14.0, 360.0 + dy, 180.0, 378.0 + dy],
            tab_bg,
            size,
            container(s.lobby_text(&summary, LobbyFontId::Default, sy, Color::WHITE))
                .padding(iced_core::Padding { top: (2.0 * sy).round(), ..iced_core::Padding::ZERO }),
        ));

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
        layers.push(place_in_tab_bg([545.0, 335.0 + dy, 685.0, 375.0 + dy], tab_bg, size, join_btn));
        layers.push(place_in_tab_bg([705.0, 335.0 + dy, 845.0, 375.0 + dy], tab_bg, size, host_btn));
        layers.push(place_in_tab_bg([865.0, 335.0 + dy, 1005.0, 375.0 + dy], tab_bg, size, refresh_btn));
    }

    /// Both lobby layouts put the timestamp next to a wrapped message. Account for the fixed
    /// borders of the root tab, panel padding and scrollbar before measuring the text.
    pub(super) fn chat_lines<R: UiRenderer + 'static>(
        &self,
        sx: f32,
        sy: f32,
        panel_width: f32,
        padding: f32,
    ) -> Element<'a, Message, R> {
        let s = self.screen;
        let tab = s.assets.skin.layout.root.tab_bg;
        let tab_width = tab[2] - tab[0];
        let scale = (tab_width + (sx - 1.0) * DESIGN.width) / tab_width;
        let available = panel_width * scale - padding * sx - 12.0;
        let font = s.assets.fonts.get(LobbyFontId::Default);
        let metrics = s.fonts.get(super::super::toolkit_text::Face::Sans, font.px(sy), font.bold);
        let mut lines = column![].spacing(2.0 * sy).width(Length::Fill);
        for entry in s.snapshot.filtered_chat() {
            let stamp = if entry.timestamp.is_empty() { String::new() } else { format!("[{}] ", entry.timestamp) };
            let stamp_width = metrics
                .as_ref()
                .map_or_else(|| stamp.chars().count() as f32 * font.px(sy) as f32, |f| f.measure(&stamp) as f32);
            let width = (available - stamp_width).max(1.);
            let message = s.snapshot.texts.chat_line(entry);
            lines = lines.push(row![
                s.label(&stamp, LobbyFontId::Default, sy, TIMESTAMP_COLOR),
                s.paragraph(&message, LobbyFontId::Default, sy, entry.channel.color(), width, false),
            ]);
        }
        lines.into()
    }

    fn push_main_chat<R: UiRenderer + 'static>(
        &self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        sx: f32,
        sy: f32,
        dy: f32,
    ) {
        let s = self.screen;
        let dx = f32::from(s.split.x);
        let skin = &s.assets.skin;
        let tab_bg = skin.layout.root.tab_bg;
        let t = &s.snapshot.texts;
        let font_norm = theme::sans(iced_core::font::Weight::Normal);

        // 3. Bottom-left `ChatCtrl`: 2px sunken translucent log + bottom input bar & `Send` button
        layers.push(place_in_tab_bg(
            [9.0, 410.0 + dy, 758.0 + dx, 657.0],
            tab_bg,
            size,
            SunkenFrame3D { thickness: 2.0, fill: Some(skin::TRANSLUCENT_BG) },
        ));
        let lines = self.chat_lines::<R>(sx, sy, 745.0 + dx, 12.0);
        layers.push(place_in_tab_bg(
            [11.0, 412.0 + dy, 756.0 + dx, 655.0],
            tab_bg,
            size,
            container(scrollable(lines).anchor_bottom().width(Length::Fill).height(Length::Fill))
                .padding([4.0 * sy, 6.0 * sx])
                .width(Length::Fill)
                .height(Length::Fill),
        ));
        layers.push(place_in_tab_bg(
            [9.0, 662.0, 758.0 + dx, 687.0],
            tab_bg,
            size,
            SunkenFrame3D { thickness: 2.0, fill: Some(skin::TRANSLUCENT_BG) },
        ));
        let chat_edit = text_input("", &s.chat_input.value)
            .on_input(Message::ChatInputChanged)
            .on_submit(Message::SendChat)
            .size((11.5 * sy).max(9.0))
            .font(font_norm)
            .padding([2.0 * sy, 6.0 * sx])
            .style(|_, _| text_input::Style {
                background: iced_core::Background::Color(Color::TRANSPARENT),
                border: Border::default(),
                icon: Color::WHITE,
                placeholder: MUTED_TEXT,
                value: Color::WHITE,
                selection: Color::from_rgb8(49, 106, 197),
            });
        layers.push(place_in_tab_bg(
            [11.0, 664.0, 695.0 + dx, 685.0],
            tab_bg,
            size,
            ProbeWrap::new(
                "lobby_chat_input",
                s.chat_input.value.clone(),
                with_history(chat_edit, Message::RecallChat),
            ),
        ));
        let send_btn: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_chat_send",
            t.send.clone(),
            self.screen
                .option_button(t.send.as_str(), sx, sy)
                .translucent(true)
                .single_line(true)
                .disabled(s.chat_input.value.trim().is_empty())
                .on_press(Message::SendChat),
        )
        .into();
        layers.push(place_in_tab_bg([696.0 + dx, 664.0, 756.0 + dx, 685.0], tab_bg, size, send_btn));

        // 4. Bottom-right `UserListTabCtrl`: `Users` / `Friends` tabs + `tab_border` + user list + `Whisper` / `Ignore`
        //    (measured at 1024 x 768: the tabs 29 tall, the border and the list under them)
        let selected = s.friends.open;
        for active in [false, true] {
            if active {
                layers.push(place_in_tab_bg(
                    [768.0 + dx, 438.0 + dy, 1015.0, 687.0],
                    tab_bg,
                    size,
                    NineSlicePanel::new(skin.tab_border.clone(), sx, sy),
                ));
            }
            let friends = active == selected;
            let (left, right) = if friends { (848.0, 929.0) } else { (768.0, 847.0) };
            layers.push(place_in_tab_bg(
                [left + dx, if active { 410.0 + dy } else { 412.0 + dy }, right + dx, 439.0 + dy],
                tab_bg,
                size,
                self.friend_tab(friends, sx, sy),
            ));
        }

        if let Some(panel) = self.side_panel(sx, sy) {
            layers.push(place_in_tab_bg([773.0 + dx, 443.0 + dy, 1009.0, 681.0], tab_bg, size, panel));
            return;
        }
        layers.push(place_in_tab_bg(
            [773.0 + dx, 443.0 + dy, 1009.0, 648.0],
            tab_bg,
            size,
            SunkenFrame3D { thickness: 2.0, fill: Some(skin::TRANSLUCENT_BG) },
        ));
        let mut p_col = column![].spacing(2.0 * sy).width(Length::Fill);
        for (idx, p) in s.snapshot.players.iter().enumerate() {
            let selected = s.snapshot.selected_player == Some(idx);
            let p_row = row![container(self.screen.label(
                &p.name,
                if selected || p.is_local { LobbyFontId::Bold } else { LobbyFontId::Default },
                sy,
                Color::WHITE
            ))]
            .padding([3.0 * sy, 5.0 * sx]);
            let btn: Element<'a, Message, R> = button(p_row)
                .on_press(Message::SelectPlayer(p.into()))
                .width(Length::Fill)
                .padding(0)
                .style(row_button_style(selected, idx % 2 == 1))
                .into();
            p_col = p_col.push(self.player_target(p, btn));
        }
        layers.push(place_in_tab_bg(
            [775.0 + dx, 445.0 + dy, 1007.0, 646.0],
            tab_bg,
            size,
            scrollable(p_col).width(Length::Fill).height(Length::Fill),
        ));

        let has_remote_target = s.selected_player().is_some_and(|p| !p.is_local);
        let ignore_label = if s.selected_player().is_some_and(|p| p.is_ignored) { &t.unignore } else { &t.ignore };
        let whisper_btn: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_player_whisper",
            t.whisper.clone(),
            self.screen
                .option_button(t.whisper.as_str(), sx, sy)
                .translucent(true)
                .disabled(!has_remote_target)
                .on_press_maybe(has_remote_target.then_some(Message::PrepareWhisperSelected)),
        )
        .into();
        let ignore_btn: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_player_ignore",
            ignore_label.clone(),
            self.screen
                .option_button(ignore_label.as_str(), sx, sy)
                .translucent(true)
                .disabled(!has_remote_target)
                .on_press_maybe(has_remote_target.then_some(Message::ToggleIgnoreSelected)),
        )
        .into();
        layers.push(place_in_tab_bg([803.0 + dx * 0.5, 653.0, 885.0 + dx * 0.5, 681.0], tab_bg, size, whisper_btn));
        layers.push(place_in_tab_bg([890.0 + dx * 0.5, 653.0, 978.0 + dx * 0.5, 681.0], tab_bg, size, ignore_btn));
    }
}
