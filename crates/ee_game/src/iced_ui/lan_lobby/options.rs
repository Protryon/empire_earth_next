//! The page of options.

use super::*;

impl LanLobbyScreen {
    pub(super) fn push_options_layers<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        let t = &self.snapshot.texts;
        let o = &self.snapshot.options;
        let skin = &self.assets.skin;
        let opt = &skin.layout.options;
        let lbl_px = self.assets.fonts.get(LobbyFontId::Default).px(sy) as f32;
        let default = self.assets.fonts.get(LobbyFontId::Default);

        // Outer 2px sunken frame (`CommonOptions.cfg` `Frame`) over full-brightness `bkg_fleet.jpg`
        layers.push(place_design(opt.outer_frame, size, SunkenFrame3D { thickness: 2.0, fill: None }));

        // ---- Common Options framed group (`MSEtchedFrameGroup`)
        layers.push(place_design(opt.common_frame, size, EtchedFrame3D { fill: Some(skin::TRANSLUCENT_BG) }));
        layers.push(place_design(
            opt.common_title,
            size,
            self.lobby_cell(&t.common_options_title, LobbyFontId::Title, skin::TEXT_ACTIVE, 0.0, sy),
        ));

        let checks: [(&'static str, LobbyOptionFlag, bool, &str); 7] = [
            ("lan_opt_banners", LobbyOptionFlag::ShowBanners, o.show_banners, &t.show_banners),
            ("lan_opt_lobby_sfx", LobbyOptionFlag::LobbySoundEffects, o.lobby_sound_effects, &t.lobby_sound_effects),
            ("lan_opt_chat_sfx", LobbyOptionFlag::ChatSoundEffects, o.chat_sound_effects, &t.chat_sound_effects),
            (
                "lan_opt_staging_sfx",
                LobbyOptionFlag::StagingSoundEffects,
                o.staging_sound_effects,
                &t.staging_sound_effects,
            ),
            ("lan_opt_music", LobbyOptionFlag::LobbyMusic, o.lobby_music, &t.lobby_music),
            (
                "lan_opt_in_progress",
                LobbyOptionFlag::ShowGamesInProgress,
                o.show_games_in_progress,
                &t.show_games_in_progress,
            ),
            ("lan_opt_confirm", LobbyOptionFlag::ShowConfirmations, o.show_confirmations, &t.show_confirmations),
        ];
        for (i, (key, flag, checked, label)) in checks.into_iter().enumerate() {
            let y0 = opt.check_y0 + (i as f32) * opt.check_step;
            let chk: Element<'_, Message, R> =
                LobbyCheck::new(skin.checkbox.clone(), checked, label.to_owned(), lbl_px, sx, sy)
                    .lobby_font(&self.fonts, default, sy)
                    .on_press_maybe(Some(Message::ToggleOptionFlag(flag)))
                    .into();
            layers.push(place_design(
                [opt.check_x0, y0, opt.check_x1, y0 + opt.check_h],
                size,
                ProbeWrap::new(key, label.to_owned(), chk),
            ));
        }

        // Right column of Common Options: Connection Speed, Username + Add/Remove

        let speed_val = t
            .connection_speeds
            .get(o.connection_speed_index)
            .or_else(|| t.connection_speeds.first())
            .cloned()
            .unwrap_or_default();
        let speed_combo: Element<'_, Message, R> =
            LobbyCombo::new(skin.combo_button.clone(), speed_val.clone(), lbl_px, sx, sy, true)
                .lobby_font(&self.fonts, default, sy)
                .on_press_maybe(Some(Message::CycleConnectionSpeed))
                .list(
                    t.connection_speeds
                        .iter()
                        .enumerate()
                        .map(|(i, s)| (s.clone(), Message::SetConnectionSpeed(i)))
                        .collect(),
                    Some(o.connection_speed_index),
                )
                .into();
        layers.push(place_design(opt.speed_combo, size, ProbeWrap::new("lan_opt_speed", speed_val, speed_combo)));
        layers.push(place_design(
            opt.speed_label,
            size,
            container(
                text(t.connection_speed_label.trim_end_matches(':').to_owned())
                    .size(lbl_px)
                    .font(normal())
                    .color(Color::WHITE),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .align_y(alignment::Vertical::Center),
        ));

        let user_val = if o.selected_username.is_empty() {
            self.snapshot.player_name.clone()
        } else {
            o.selected_username.clone()
        };
        let user_combo: Element<'_, Message, R> =
            LobbyCombo::new(skin.combo_button.clone(), user_val.clone(), lbl_px, sx, sy, true)
                .lobby_font(&self.fonts, default, sy)
                .on_press_maybe(Some(Message::CycleLanUsername))
                .list(
                    o.usernames.iter().enumerate().map(|(i, n)| (n.clone(), Message::SetLanUsername(i))).collect(),
                    o.usernames.iter().position(|n| n == &user_val),
                )
                .into();
        layers.push(place_design(opt.username_combo, size, ProbeWrap::new("lan_opt_username", user_val, user_combo)));
        layers.push(place_design(
            opt.username_label,
            size,
            container(
                text(t.username_label.trim_end_matches(':').to_owned()).size(lbl_px).font(normal()).color(Color::WHITE),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .align_y(alignment::Vertical::Center),
        ));

        let add_user_btn: Element<'_, Message, R> =
            self.option_button(t.add.clone(), sx, sy).translucent(true).on_press(Message::AddLanUsername).into();
        layers.push(place_design(
            opt.btn_add_user,
            size,
            ProbeWrap::new("lan_opt_user_add", t.add.clone(), add_user_btn),
        ));

        let remove_user_btn: Element<'_, Message, R> =
            self.option_button(t.remove.clone(), sx, sy).translucent(true).on_press(Message::RemoveLanUsername).into();
        layers.push(place_design(
            opt.btn_remove_user,
            size,
            ProbeWrap::new("lan_opt_user_remove", t.remove.clone(), remove_user_btn),
        ));

        // ---- Advanced Network Options framed group (`MSEtchedFrameGroup`)
        layers.push(place_design(opt.network_frame, size, EtchedFrame3D { fill: Some(skin::TRANSLUCENT_BG) }));
        layers.push(place_design(
            opt.network_title,
            size,
            self.lobby_cell(&t.network_options_title, LobbyFontId::Title, skin::TEXT_ACTIVE, 0.0, sy),
        ));
        layers.push(place_design(
            opt.public_addr,
            size,
            text(format!("{} {}", t.public_address_label, o.public_address))
                .size(lbl_px)
                .font(normal())
                .color(Color::WHITE),
        ));
        layers.push(place_design(
            opt.local_addr,
            size,
            text(format!("{} {}", t.local_address_label, o.local_address))
                .size(lbl_px)
                .font(normal())
                .color(Color::WHITE),
        ));
        layers.push(place_design(
            opt.broadcast_port,
            size,
            container(
                text(format!("{} {}", t.lan_broadcast_port_label, o.lan_broadcast_port))
                    .size(lbl_px)
                    .font(normal())
                    .color(Color::WHITE),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .align_y(alignment::Vertical::Center),
        ));

        let change_port_btn: Element<'_, Message, R> = self
            .option_button(t.change_label.clone(), sx, sy)
            .translucent(true)
            .on_press(Message::ChangeLanBroadcastPort)
            .into();
        layers.push(place_design(
            opt.btn_change_port,
            size,
            ProbeWrap::new("lan_opt_change_port", t.change_label.clone(), change_port_btn),
        ));

        // ---- Bottom-right Reset Filters / Restore Defaults buttons
        let reset_btn: Element<'_, Message, R> = self
            .option_button(t.reset_filters.clone(), sx, sy)
            .translucent(true)
            .on_press(Message::ResetFilters)
            .into();
        layers.push(place_design(
            opt.btn_reset_filters,
            size,
            ProbeWrap::new("lan_opt_reset_filters", t.reset_filters.clone(), reset_btn),
        ));

        let restore_btn: Element<'_, Message, R> = self
            .option_button(t.restore_defaults.clone(), sx, sy)
            .translucent(true)
            .on_press(Message::RestoreDefaults)
            .into();
        layers.push(place_design(
            opt.btn_restore_defaults,
            size,
            ProbeWrap::new("lan_opt_restore_defaults", t.restore_defaults.clone(), restore_btn),
        ));
    }
}
