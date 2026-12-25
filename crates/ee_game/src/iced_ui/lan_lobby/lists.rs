//! The list of games with its header.

use super::*;
use iced_widget::column;

impl LanLobbyScreen {
    pub(super) fn view_list_header<'a, R: UiRenderer + 'static>(
        &'a self,
        sx: f32,
        sy: f32,
        is_direct: bool,
    ) -> Element<'a, Message, R> {
        let t = &self.snapshot.texts;
        let skin = &self.assets.skin;

        let header = server_list::Header {
            filters: self.snapshot.filters(),
            labels: &t.server_labels,
            skin,
            scale: [sx, sy],
            message: Message::ServerList,
        };
        let col_cell = |col: Column, label: &str, w: Length| -> Element<'a, Message, R> {
            let title = header.filters.title(col, label);
            let hdr_bg = NineSlicePanel::new(skin.header_button.frames[0].clone(), 1.0, 1.0);
            // the header button's text (DefaultFont) 12 in and 6 down, as the lobby's TransparentHeader draws it
            let hdr_lbl =
                container(self.lobby_cell(&title, LobbyFontId::Default, Color::WHITE, (12.0 * sx).round(), sy))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .clip(true)
                    .padding(iced_core::Padding { top: (6.0 * sy).round(), ..iced_core::Padding::ZERO });
            let top_btn = container(iced_widget::Stack::new().push(hdr_bg).push(hdr_lbl))
                .width(Length::Fill)
                .height(Length::Fixed(27.0 * sy))
                .style(|_| container::Style { background: Some(skin::TRANSLUCENT_BG.into()), ..Default::default() });
            header.cell(col, label, w, top_btn.into())
        };

        let lan = &skin.layout.lan;
        let cols: Element<'a, Message, R> = if is_direct {
            row![
                col_cell(Column::Icon, &t.icon_name, Length::Fixed(lan.col_icon_w * sx)),
                col_cell(Column::Skill, &t.skill_name, Length::Fixed(lan.col_skill_w * sx)),
                col_cell(Column::Name, &t.game_name, Length::Fill),
                col_cell(Column::Address, &t.game_address, Length::Fixed(lan.col_address_w * sx)),
                col_cell(Column::Epoch, &t.starting_epoch, Length::Fixed(150.0 * sx)),
                col_cell(Column::MapType, &t.map_type, Length::Fixed(150.0 * sx)),
                col_cell(Column::Players, &t.players, Length::Fixed(lan.col_players_w * sx)),
                col_cell(Column::Ping, &t.ping, Length::Fixed(lan.col_ping_w * sx)),
                Space::new().width(Length::Fixed(4.0 * sx)),
            ]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
        } else {
            row![
                col_cell(Column::Icon, &t.icon_name, Length::Fixed(lan.col_icon_w * sx)),
                col_cell(Column::Skill, &t.skill_name, Length::Fixed(lan.col_skill_w * sx)),
                col_cell(Column::Name, &t.game_name, Length::Fill),
                col_cell(Column::Epoch, &t.starting_epoch, Length::Fixed(150.0 * sx)),
                col_cell(Column::MapType, &t.map_type, Length::Fixed(150.0 * sx)),
                col_cell(Column::Players, &t.players, Length::Fixed(lan.col_players_w * sx)),
                Space::new().width(Length::Fixed(4.0 * sx)),
            ]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
        };

        container(cols)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| container::Style {
                border: Border { color: Color::WHITE, width: 1.0, radius: 0.0.into() },
                ..Default::default()
            })
            .into()
    }

    /// A lobby text (`lobby_screens::fonts::lobby_text`) at `(x, y)` from its cell's top-left, design pixels.
    pub(super) fn lobby_cell<'a, R: UiRenderer + 'static>(
        &self,
        content: &str,
        font: LobbyFontId,
        color: Color,
        x: f32,
        sy: f32,
    ) -> Element<'a, Message, R> {
        let lobby = self.assets.fonts.get(font);
        let label: Element<'a, Message, R> = match lobby_fonts::lobby_text(&self.fonts, lobby, sy, content, color) {
            Some(t) => t.into(),
            None => text(content.to_owned())
                .size(lobby.px(sy) as f32)
                .font(if lobby.bold { bold() } else { normal() })
                .color(color)
                .into(),
        };
        container(label).padding(iced_core::Padding { left: x, ..iced_core::Padding::ZERO }).into()
    }

    /// The game list's rows as the lobby's `ServerDetailsItem` paints them (`srvlistctl.rs` `paint_column`): each
    /// row the list font's height (or the details arrow's, 16) plus 2 tall, from the list area's top-left 2 pixels
    /// in; the columns the header's (`ServerListCtrl.cfg`: Icon 40, Skill 50, GameName the rest, Address 140 on the
    /// Direct Connect tab, Epoch and MapType 150, NumPlayers 70, Ping 50 but on the LAN tab). Icon: the details
    /// arrow at 15 and the game's icon (the password's) at 0, centred in the row; Skill: its icon below 5; GameName
    /// in the bold font at 5; Address, Epoch and MapType at 0; NumPlayers centred. The text is the list's colour
    /// (grey for a game in progress); the selected row black (the lobby's SelectionColor).
    pub(super) fn view_games_list<'a, R: UiRenderer + 'static>(
        &'a self,
        sx: f32,
        sy: f32,
        is_direct: bool,
    ) -> Element<'a, Message, R> {
        let skin = &self.assets.skin;
        let lan = &skin.layout.lan;
        let default_font = self.assets.fonts.get(LobbyFontId::Default);
        let line_h = self.fonts.get(Face::Sans, default_font.px(sy), false).map_or(16.0, |f| f.line_height() as f32);
        let row_h = (line_h.max(16.0 * sy) + 2.0 * sy).round();
        let icon = 16.0 * sy;
        let icon_y = ((row_h - icon) / 2.0).floor();
        let mut rows = column![].width(Length::Fill);
        for (idx, (_, game)) in self.snapshot.visible_games().into_iter().enumerate() {
            let selected = self.snapshot.selected_game == Some(game.key);
            let color = if game.in_progress { skin.layout.skin.text_disabled } else { Color::WHITE };
            let at = |x: f32, y: f32, e: Element<'a, Message, R>| -> Element<'a, Message, R> {
                container(e).padding(iced_core::Padding { left: x, top: y, ..iced_core::Padding::ZERO }).into()
            };
            let picture = |h: &iced_core::image::Handle| -> Element<'a, Message, R> {
                image(h.clone())
                    .width(Length::Fixed(icon))
                    .height(Length::Fixed(icon))
                    .filter_method(iced_core::image::FilterMethod::Nearest)
                    .into()
            };
            let info = info::Row {
                target: game.target(self.snapshot.active_tab),
                joinable: !self.snapshot.in_staging && game.joinable,
                details: &game.details,
                map: &game.map_type,
                labels: &self.snapshot.texts.game_info,
                menu: &self.game_menu,
                skin,
                scale: [sx, sy],
                message: Message::GameInfo,
            };
            let arrow = if game.details.show { &skin.game_open_icon } else { &skin.game_closed_icon };
            let mut icon_cell = iced_widget::Stack::new().push(at((15.0 * sx).round(), icon_y, picture(arrow)));
            if game.has_password {
                icon_cell = icon_cell.push(at(0.0, icon_y, picture(&skin.password_icon)));
            }
            let skill_cell: Element<'a, Message, R> = match game.skill {
                s @ 1..=4 => at(0.0, icon_y, picture(&skin.skill_icons[usize::from(s) - 1])),
                _ => Space::new().into(),
            };
            let players = format!("{}/{}", game.players, game.max_players);
            let players_w =
                self.fonts.get(Face::Sans, default_font.px(sy), false).map_or(0.0, |f| f.measure(&players) as f32);
            let players_x = ((lan.col_players_w * sx - players_w) / 2.0).floor().max(0.0);
            let cell = |w: Length, e: Element<'a, Message, R>| -> Element<'a, Message, R> {
                container(e).width(w).height(Length::Fill).clip(true).into()
            };
            let fixed = |w: f32| Length::Fixed((w * sx).round());
            let mut cells = row![
                info.toggle(cell(fixed(lan.col_icon_w), icon_cell.into()), idx == 0),
                cell(fixed(lan.col_skill_w), skill_cell),
                cell(Length::Fill, self.lobby_cell(&game.name, LobbyFontId::Bold, color, (5.0 * sx).round(), sy)),
            ];
            if is_direct {
                cells = cells.push(cell(
                    fixed(lan.col_address_w),
                    self.lobby_cell(&game.address, LobbyFontId::Default, color, 0.0, sy),
                ));
            }
            cells = cells
                .push(cell(fixed(150.0), self.lobby_cell(&game.starting_epoch, LobbyFontId::Default, color, 0.0, sy)))
                .push(cell(fixed(150.0), self.lobby_cell(&game.map_type, LobbyFontId::Default, color, 0.0, sy)))
                .push(cell(
                    fixed(lan.col_players_w),
                    self.lobby_cell(&players, LobbyFontId::Default, color, players_x, sy),
                ));
            if is_direct {
                let ping = if game.details.pinging {
                    self.snapshot.texts.game_info.pinging.clone()
                } else {
                    game.ping.map_or_else(String::new, |p| p.to_string())
                };
                cells = cells
                    .push(cell(fixed(lan.col_ping_w), self.lobby_cell(&ping, LobbyFontId::Default, color, 0.0, sy)));
            }
            // the header's 4-pixel end, less the list's 2-pixel inset
            cells = cells.push(Space::new().width(fixed(2.0)));
            let content = cells.width(Length::Fill).height(Length::Fixed(row_h));

            let row_button: Element<'_, Message, R> = info
                .button(content, Message::SelectGame(game.key), selected)
                .style(move |_, _| button::Style {
                    background: Some(if selected { ROW_SELECTED_BG } else { Color::TRANSPARENT }.into()),
                    text_color: Color::WHITE,
                    ..Default::default()
                })
                .into();
            rows = rows.push(info.wrap(
                idx == 0,
                match GAME_ROW_KEYS.get(idx) {
                    Some(&key) => ProbeWrap::new(key, game.name.clone(), row_button).into(),
                    None => row_button,
                },
            ));
        }
        container(scrollable(rows).width(Length::Fill).height(Length::Fill))
            .padding(iced_core::Padding {
                left: (2.0 * sx).round(),
                top: (2.0 * sy).round(),
                ..iced_core::Padding::ZERO
            })
            .into()
    }
}
