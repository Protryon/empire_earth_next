//! The tab of the players and the observers.

use super::*;

impl LobbyStagingScreen {
    pub(super) fn push_player_options_layers<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        sx: f32,
        sy: f32,
        bottom: f32,
        font_norm: Font,
    ) {
        let t = &self.snapshot.texts;
        let skin = &self.assets.skin;
        let st = &skin.layout.staging;
        let is_host = self.snapshot.is_host;
        let is_random_map = self.snapshot.settings.game_mode == GameMode::RandomMap;
        // `PlayerOptionsCtrl.cfg`: the headings `BoldFont`, the rows `DefaultFont`
        let row_px = self.assets.fonts.get(LobbyFontId::Default).px(sy) as f32;
        let hy = st.player_header_y;
        let name_x0 = 605.0;
        let name_x1 = name_x0 + st.player_name_w;

        // Header labels (`PlayerOptionsCtrl.cfg`)
        layers.push(place_design(
            [name_x0, hy + 1.0, name_x1, hy + 18.0],
            size,
            self.heading_label::<R>(&t.players_heading, LobbyFontId::Bold, sy, Color::WHITE),
        ));
        layers.push(place_design(
            [name_x1 + 10.0, hy + 1.0, name_x1 + 49.0, hy + 18.0],
            size,
            self.heading_label::<R>(&t.team_heading, LobbyFontId::Bold, sy, Color::WHITE),
        ));
        layers.push(place_design(
            [845.0, hy + 1.0, 905.0, hy + 18.0],
            size,
            self.heading_label::<R>(&t.citizens_heading, LobbyFontId::Bold, sy, Color::WHITE),
        ));
        layers.push(place_design(
            [908.0, hy + 1.0, 984.0, hy + 18.0],
            size,
            self.heading_label::<R>(&t.observe, LobbyFontId::Bold, sy, Color::WHITE),
        ));

        // The controls above this panel are outside its scroll and popup areas.
        let paged_rows = self.snapshot.paged_rows();
        if paged_rows > PLAYER_ROWS {
            for (page, key) in ["ws_players_1_8", "ws_players_9_16"].into_iter().enumerate() {
                let x = name_x0 + 201.0 * page as f32;
                let first = page * PLAYER_ROWS;
                let last = (first + PLAYER_ROWS).min(paged_rows);
                let label = if first >= self.snapshot.slots.len() {
                    let offset = self.snapshot.slots.len();
                    format!("{} {}–{}", t.observe, first + 1 - offset, last - offset)
                } else {
                    format!("{} {}–{}", t.players_heading, first + 1, last)
                };
                let button = self
                    .option_button(label.clone(), sx, sy)
                    .active(page == self.player_page)
                    .single_line(true)
                    .on_press_maybe((page != self.player_page).then_some(Message::PlayerPage(page)));
                // The stock planet artwork is bright behind the second page.
                let backed = container(button).width(Length::Fill).height(Length::Fill).style(|_| container::Style {
                    background: Some(Color::from_rgba(0., 0., 0., 0.75).into()),
                    ..Default::default()
                });
                layers.push(place_design([x, 357.0, x + 194.0, 385.0], size, ProbeWrap::new(key, label, backed)));
            }
        }

        // Keep one page of seats and any observer rows above the banner.
        let inline = self.snapshot.observers.len() <= INLINE_OBSERVER_ROWS;
        let observers = if inline { self.snapshot.observers.len() } else { 0 };
        let rows = PLAYER_ROWS + observers;
        let last_height = if observers == 0 { 24.0 } else { 20.0 };
        let step = st.player_row_step.min((bottom - 5.0 - last_height - st.player_row_y0) / (rows - 1) as f32);
        let first = self.player_page * PLAYER_ROWS;
        for (idx, slot) in self.snapshot.slots.iter().enumerate().skip(first).take(PLAYER_ROWS) {
            let y0 = st.player_row_y0 + (idx - first) as f32 * step;
            let y1 = y0 + 23.0;
            let active = slot.is_playing();
            let can_edit = self.can_edit_slot(idx);
            let can_edit_citizens = is_host && is_random_map;

            // Row number is absolute, as are the probe keys and slot commands.
            layers.push(place_design(
                [580.0, y0, 602.0, y1],
                size,
                container(text(format!("{}.", idx + 1)).size(row_px).font(font_norm).color(Color::WHITE))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_x(alignment::Horizontal::Center)
                    .align_y(alignment::Vertical::Center),
            ));

            // Player Name / Slot Kind combo (`x = 605..755`)
            let show_kind_btn = is_host && idx > 0;
            let mut slot_label = self.snapshot.slot_label(&slot.kind);
            if slot.kind.is_human() {
                let width = (150.0 - 8.0 - if show_kind_btn { 20.0 } else { 0.0 }) * sx;
                let font = self.assets.fonts.get(LobbyFontId::Default);
                slot_label =
                    crate::iced_ui::lobby_screens::fonts::lobby_fitting(&self.fonts, font, sy, &slot_label, width);
            }
            let slot_menu = self.snapshot.slot_menu();
            let kind_msg = if is_host && !slot.kind.is_human() { Some(Message::CycleSlotKind(idx)) } else { None };
            let kind_combo: Element<'a, Message, R> =
                LobbyCombo::new(skin.combo_button.clone(), slot_label.clone(), row_px, sx, sy, show_kind_btn)
                    .lobby_font(&self.fonts, self.assets.fonts.get(LobbyFontId::Default), sy)
                    .on_press_maybe(kind_msg)
                    .list(slot_menu_lines(&self.snapshot, idx), slot_menu.iter().position(|k| *k == slot.kind))
                    .into();
            let kind_elem: Element<'a, Message, R> = if is_host && !slot.kind.is_human() {
                ProbeWrap::new(SLOT_KIND_KEYS[idx], slot_label, kind_combo).into()
            } else {
                kind_combo
            };
            layers.push(place_design([605.0, y0, 755.0, y1], size, kind_elem));

            if active {
                // Team combo (`x = 765..801`)
                let team_label = slot.team.label().to_owned();
                let teams = TeamChoice::all();
                let team_combo: Element<'a, Message, R> =
                    LobbyCombo::new(skin.combo_button.clone(), team_label.clone(), row_px, sx, sy, can_edit)
                        .lobby_font(&self.fonts, self.assets.fonts.get(LobbyFontId::Default), sy)
                        .on_press_maybe(can_edit.then_some(Message::CycleSlotTeam(idx)))
                        .list(
                            teams.into_iter().map(|t| (t.label(), Message::SetSlotTeam(idx, t))).collect(),
                            teams.iter().position(|&t| t == slot.team),
                        )
                        .into();
                layers.push(place_design(
                    [765.0, y0, 802.0, y1],
                    size,
                    ProbeWrap::new(SLOT_TEAM_KEYS[idx], team_label, team_combo),
                ));

                // Color swatch (`x = 812..835`)
                let swatch_color = self.snapshot.color(slot.color_idx);
                let mut swatch = button(Space::new().width(Length::Fill).height(Length::Fill))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .padding(0)
                    .style(move |_, _| button::Style {
                        background: Some(swatch_color.into()),
                        border: Border { color: Color::WHITE, width: 1.0, radius: 0.0.into() },
                        ..Default::default()
                    });
                if can_edit {
                    swatch = swatch.on_press(Message::CycleSlotColor(idx));
                }
                layers.push(place_design(
                    [812.0, y0, 834.0, y0 + 22.0],
                    size,
                    ProbeWrap::new(SLOT_COLOR_KEYS[idx], String::new(), swatch),
                ));

                // Live per-slot CitizenCombo (`PlayerOptionsCtrl.cfg`: `1..=20`, host-only in RandomMap)
                let citizen_values = &self.assets.skin.layout.staging.citizen_values;
                let citizens_label = slot.citizens.clamp(1, 20).to_string();
                let citizens_combo: Element<'a, Message, R> = LobbyCombo::new(
                    skin.combo_button.clone(),
                    citizens_label.clone(),
                    row_px,
                    sx,
                    sy,
                    can_edit_citizens,
                )
                .lobby_font(&self.fonts, self.assets.fonts.get(LobbyFontId::Default), sy)
                .on_press_maybe(can_edit_citizens.then_some(Message::CycleSlotCitizens(idx)))
                .list(
                    citizen_values.iter().map(|&v| (v.to_string(), Message::SetSlotCitizens(idx, v))).collect(),
                    citizen_values.iter().position(|&v| v == slot.citizens.clamp(1, 20)),
                )
                .into();
                layers.push(place_design(
                    [845.0, y0, 895.0, y1],
                    size,
                    ProbeWrap::new(SLOT_CITIZENS_KEYS[idx], citizens_label, citizens_combo),
                ));
            }
            // Observe checkbox (`x = 915..935`) or Kick/Ban probes for non-host human when host
            if let SlotKind::Human { player_id, is_host: target_host, .. } = &slot.kind {
                if is_host && !*target_host {
                    let kick_btn: Element<'a, Message, R> =
                        LobbyButton::new(skin.option_button.clone(), t.kick.clone(), (9.0 * sy).max(7.0), sx, sy)
                            .translucent(true)
                            .on_press(Message::KickPlayer(*player_id))
                            .into();
                    let ban_btn: Element<'a, Message, R> =
                        LobbyButton::new(skin.option_button.clone(), t.ban.clone(), (9.0 * sy).max(7.0), sx, sy)
                            .translucent(true)
                            .on_press(Message::BanPlayer(*player_id))
                            .into();
                    layers.push(place_design(
                        [914.0, y0, 954.0, y1],
                        size,
                        ProbeWrap::new(SLOT_KICK_KEYS[idx], t.kick.clone(), kick_btn),
                    ));
                    layers.push(place_design(
                        [958.0, y0, 998.0, y1],
                        size,
                        ProbeWrap::new(SLOT_BAN_KEYS[idx], t.ban.clone(), ban_btn),
                    ));
                } else {
                    let obs: Element<'a, Message, R> = LobbyCheck::<Message>::new(
                        skin.checkbox.clone(),
                        slot.observing,
                        String::new(),
                        row_px,
                        sx,
                        sy,
                    )
                    .disabled(!slot.kind.is_local())
                    .on_press_maybe(slot.kind.is_local().then_some(Message::ToggleObserve(idx)))
                    .into();
                    layers.push(place_design(
                        [914.0, y0 + 1.0, 934.0, y1 + 1.0],
                        size,
                        ProbeWrap::new(SLOT_OBSERVE_KEYS[idx], String::new(), obs),
                    ));
                }
            }
        }

        // Optional observer rows (only rendered when host provides observers)
        for (idx, obs) in self.snapshot.observers.iter().take(MAX_PLAYER_SLOTS).enumerate() {
            let row = if inline {
                PLAYER_ROWS + idx
            } else {
                let absolute = self.snapshot.slots.len() + idx;
                if !(first..first + PLAYER_ROWS).contains(&absolute) {
                    continue;
                }
                absolute - first
            };
            let y0 = st.player_row_y0 + row as f32 * step;
            let label = t.observer_label(&obs.kind);
            let is_human_obs = matches!(obs.kind, ObserverKind::Human { .. });
            let kind_msg = if is_host && !is_human_obs { Some(Message::CycleObserverKind(idx)) } else { None };
            let combo: Element<'a, Message, R> =
                LobbyCombo::new(skin.combo_button.clone(), label.clone(), row_px, sx, sy, is_host)
                    .lobby_font(&self.fonts, self.assets.fonts.get(LobbyFontId::Default), sy)
                    .on_press_maybe(kind_msg)
                    .list(
                        vec![
                            (t.observe.clone(), Message::SetObserverKind(idx, ObserverKind::Open)),
                            (t.slot_closed.clone(), Message::SetObserverKind(idx, ObserverKind::Closed)),
                        ],
                        match obs.kind {
                            ObserverKind::Open => Some(0),
                            ObserverKind::Closed => Some(1),
                            ObserverKind::Human { .. } => None,
                        },
                    )
                    .into();
            layers.push(place_design(
                [605.0, y0, 755.0, y0 + 20.0],
                size,
                ProbeWrap::new(OBS_KIND_KEYS[idx], label, combo),
            ));
            if let ObserverKind::Human { player_id, ready, .. } = &obs.kind {
                if is_host {
                    let kb: Element<'a, Message, R> =
                        LobbyButton::new(skin.option_button.clone(), t.kick.clone(), (9.0 * sy).max(7.0), sx, sy)
                            .on_press(Message::KickPlayer(*player_id))
                            .into();
                    let bb: Element<'a, Message, R> =
                        LobbyButton::new(skin.option_button.clone(), t.ban.clone(), (9.0 * sy).max(7.0), sx, sy)
                            .on_press(Message::BanPlayer(*player_id))
                            .into();
                    layers.push(place_design(
                        [914.0, y0, 954.0, y0 + 20.0],
                        size,
                        ProbeWrap::new(OBS_KICK_KEYS[idx], t.kick.clone(), kb),
                    ));
                    layers.push(place_design(
                        [958.0, y0, 998.0, y0 + 20.0],
                        size,
                        ProbeWrap::new(OBS_BAN_KEYS[idx], t.ban.clone(), bb),
                    ));
                }
                let ready_w: Element<'a, Message, R> =
                    LobbyCheck::<Message>::new(skin.checkbox.clone(), *ready, String::new(), row_px, sx, sy).into();
                layers.push(place_design(
                    [880.0, y0, 904.0, y0 + 20.0],
                    size,
                    ProbeWrap::new(OBS_READY_KEYS[idx], String::new(), ready_w),
                ));
            }
        }
    }
}

/// The slot menu's lines for slot `idx`: each kind's label and its choice.
fn slot_menu_lines(snapshot: &Snapshot, idx: usize) -> Vec<(String, Message)> {
    snapshot.slot_menu().into_iter().map(|kind| (snapshot.slot_label(&kind), Message::SetSlotKind(idx, kind))).collect()
}
