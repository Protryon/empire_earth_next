//! The tab of the game's options.

use super::*;
use iced_widget::column;

impl LobbyStagingScreen {
    pub(super) fn push_game_options_layers<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        sx: f32,
        sy: f32,
        font_bold: Font,
    ) {
        let g = &self.snapshot.settings;
        let t = &self.snapshot.texts;
        let skin = &self.assets.skin;
        let is_host = self.snapshot.is_host;
        // `GameOptionsCtrl.cfg`: the headings `BoldFont`, the values `DefaultFont`
        let lbl_px = self.assets.fonts.get(LobbyFontId::Default).px(sy) as f32;
        let val_px = lbl_px;

        let mut push_combo = |x0: f32,
                              y0: f32,
                              label: &str,
                              key: &'static str,
                              options: &[String],
                              selected: usize,
                              on_select: fn(usize) -> Message| {
            layers.push(place_design(
                [x0, y0 + 2.0, x0 + 150.0, y0 + 16.0],
                size,
                self.heading_label::<R>(label, LobbyFontId::Bold, sy, Color::WHITE),
            ));
            let current = options.get(selected).cloned().unwrap_or_default();
            let next_msg =
                if is_host && !options.is_empty() { Some(on_select((selected + 1) % options.len())) } else { None };
            let combo: Element<'a, Message, R> =
                LobbyCombo::new(skin.combo_button.clone(), current.clone(), val_px, sx, sy, is_host)
                    .lobby_font(&self.fonts, self.assets.fonts.get(LobbyFontId::Default), sy)
                    .on_press_maybe(next_msg)
                    .list(options.iter().enumerate().map(|(i, o)| (o.clone(), on_select(i))).collect(), Some(selected))
                    .into();
            let elem: Element<'a, Message, R> =
                if is_host { ProbeWrap::new(key, current, combo).into() } else { combo };
            let total_w = 169.0;
            layers.push(place_design([x0, y0 + 16.0, x0 + total_w, y0 + 39.0], size, elem));
        };

        let unit_limits = unit_limit_options();
        let wonders_opts = t.wonders_options();
        let st = &skin.layout.staging;
        let c1 = st.options_col1_x;
        let c2 = st.options_col2_x;
        let c3 = st.options_col3_x;
        let oy = st.options_y0;
        let step = st.options_row_step;

        // Column 1 (`GameOptionsCtrl.cfg`)
        push_combo(c1, oy, &t.game_type, "ws_game_mode", &t.game_types, g.game_mode.index(), Message::GameModeSelected);
        push_combo(c1, oy + step, &t.map_size, "ws_map_size", &t.map_sizes, g.map_size_idx, Message::MapSizeSelected);
        push_combo(
            c1,
            oy + 2.0 * step,
            &t.map_type,
            "ws_map_type",
            &self.snapshot.map_types,
            g.map_type_idx,
            Message::MapTypeSelected,
        );
        push_combo(
            c1,
            oy + 3.0 * step,
            &t.resources_label,
            "ws_resources",
            &t.resources,
            g.resources_idx,
            Message::ResourcesSelected,
        );
        push_combo(
            c1,
            oy + 4.0 * step,
            &t.unit_limit,
            "ws_unit_limit",
            &unit_limits,
            unit_limit_index(g.unit_limit),
            Message::UnitLimitSelected,
        );
        // port: with the AI menu each computer has its own difficulty (the slot menu's): the game's is not offered
        if self.snapshot.computer_ais.is_empty() {
            push_combo(
                c1,
                oy + 5.0 * step,
                &t.difficulty,
                "ws_difficulty",
                &t.difficulties,
                g.difficulty_idx,
                Message::DifficultySelected,
            );
        }

        // Column 2 (`GameOptionsCtrl.cfg`)
        push_combo(
            c2,
            oy,
            &t.starting_epoch,
            "ws_epoch_start",
            &t.epochs,
            g.starting_epoch_idx,
            Message::StartEpochSelected,
        );
        push_combo(
            c2,
            oy + step,
            &t.ending_epoch,
            "ws_epoch_end",
            &t.epochs,
            g.ending_epoch_idx,
            Message::EndEpochSelected,
        );
        push_combo(
            c2,
            oy + 2.0 * step,
            &t.game_variant,
            "ws_variant",
            &t.variants,
            g.variant_idx,
            Message::VariantSelected,
        );
        push_combo(
            c2,
            oy + 3.0 * step,
            &t.wonders_label,
            "ws_wonders",
            &wonders_opts,
            g.wonders_idx,
            Message::WondersSelected,
        );
        push_combo(
            c2,
            oy + 4.0 * step,
            &t.game_speed,
            "ws_game_speed",
            &t.speeds,
            g.game_speed_idx,
            Message::GameSpeedSelected,
        );

        // Column 3 checkboxes (`GameOptionsCtrl.cfg`: RevealMapCheck .. VictoryCheck). Victory shows in every mode:
        // the room applies the saved option to a random map too, so a disabled one must be visible and reversible.
        // Port: Lock Difficulty below Lock Speed while the slots offer the computer menu
        let cy0 = st.options_check_y0;
        let cstep = st.options_check_step;
        let mut checks = vec![
            (cy0, "ws_reveal_map", &t.reveal_map, g.reveal_map, Message::ToggleRevealMap),
            (cy0 + cstep, "ws_custom_civs", &t.custom_civs, g.custom_civs_allowed, Message::ToggleCustomCivs),
            (cy0 + 2.0 * cstep, "ws_lock_teams", &t.lock_teams, g.lock_teams, Message::ToggleLockTeams),
            (cy0 + 3.0 * cstep, "ws_lock_speed", &t.lock_speed, g.lock_speed, Message::ToggleLockSpeed),
        ];
        if !self.snapshot.computer_ais.is_empty() {
            checks.push((
                cy0 + 4.0 * cstep,
                "ws_lock_difficulty",
                &t.lock_difficulty,
                g.lock_difficulty,
                Message::ToggleLockDifficulty,
            ));
        }
        checks.push((
            cy0 + checks.len() as f32 * cstep,
            "ws_victory",
            &t.victory_allowed,
            g.victory_allowed,
            Message::ToggleVictory,
        ));
        for (y0, key, label, checked, msg) in checks {
            let chk: Element<'a, Message, R> =
                LobbyCheck::new(skin.checkbox.clone(), checked, label.clone(), lbl_px, sx, sy)
                    .disabled(!is_host)
                    .on_press_maybe(is_host.then_some(msg))
                    .into();
            layers.push(place_design([c3, y0, c3 + 151.0, y0 + 20.0], size, ProbeWrap::new(key, label.clone(), chk)));
        }

        if let Some(ft) = &self.snapshot.file_transfer {
            layers.push(place_design(
                [415.0, 588.0, 568.0, 624.0],
                size,
                column![
                    text(ft.file_name.clone()).size(lbl_px).font(font_bold).color(skin::TEXT_ACTIVE),
                    text(t.percent(ft.overall_percent())).size(lbl_px).font(font_bold).color(STATUS_GOOD_COLOR),
                ],
            ));
        }

        if matches!(self.snapshot.launch_readiness(), Err(LaunchBlockReason::AllSameTeam)) {
            layers.push(place_design(
                [415.0, 534.0, 568.0, 586.0],
                size,
                text(t.everyone_on_same_team.clone()).size(lbl_px).font(font_bold).color(STATUS_WARN_COLOR),
            ));
        }
    }
}
