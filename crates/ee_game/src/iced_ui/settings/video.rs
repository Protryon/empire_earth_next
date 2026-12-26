//! The Video tab.

use super::*;

impl SettingsScreen {
    pub(super) fn view_video<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        radio_skin: &ee_iced::ToggleSkin,
        check_skin: &ee_iced::ToggleSkin,
        combo_skin: &ee_iced::ComboSkin,
    ) {
        let place = |el: Element<'a, Message, R>, rect: [f32; 4]| {
            let r = theme::scale_rect(rect, size);
            theme::place(el, r.x, r.y, Length::Fixed(r.width), Length::Fixed(r.height))
        };
        let tk = self.text_layout(size);
        // the check boxes and radio buttons draw their 20 px column at the window's height scale
        let sy = size.height / DESIGN.height;
        #[cfg(target_os = "unknown")]
        let sy = sy.min(size.width / DESIGN.width * 1.35);
        let px = |r: [f32; 4]| theme::scale_rect(r, size);
        let tk_label = |s: &str, control: u32, align: Align, r: [f32; 4]| -> Element<'a, Message, R> {
            match tk.label(s, px(r), self.font(control), 0.0, align, false, Color::WHITE) {
                Some(t) => t.into(),
                None => Space::new().into(),
            }
        };
        let hover = |h: &str| {
            let h = h.to_owned();
            move |over: bool| Message::Hover(if over { Some(h.clone()) } else { None })
        };

        // Video Settings title (idx 0)
        layers.push(place(
            tk_label(&self.texts.video_title, 0, Align::Center, [20.0, 70.0, 1004.0, 105.0]),
            [20.0, 70.0, 1004.0, 105.0],
        ));

        // Port display combo boxes (hidden in-game for 112..=114)
        // The browser can change the canvas size and fullscreen state during play.
        if !self.state.in_game || cfg!(target_os = "unknown") {
            layers.push(place(
                SkinnedCombo::new(
                    combo_skin.clone(),
                    "window_mode",
                    self.texts.window_modes.clone(),
                    self.state.window_mode,
                    Message::WindowMode,
                )
                .placed_label(tk.combo(
                    self.texts.window_modes.get(self.state.window_mode).map(String::as_str).unwrap_or(""),
                    px([253.0, 123.0, 472.0, 142.0]),
                    self.font(112),
                    2.0,
                    Color::WHITE,
                ))
                .on_hover(hover(&self.texts.help_window_mode))
                .into(),
                [253.0, 123.0, 472.0, 142.0],
            ));
            layers.push(place(
                SkinnedCombo::new(
                    combo_skin.clone(),
                    "ui_scale",
                    self.texts.ui_scales.clone(),
                    self.state.ui_scale,
                    Message::UiScale,
                )
                .placed_label(tk.combo(
                    self.texts.ui_scales.get(self.state.ui_scale).map(String::as_str).unwrap_or(""),
                    px([253.0, 165.0, 472.0, 184.0]),
                    self.font(113),
                    2.0,
                    Color::WHITE,
                ))
                .on_hover(hover(&self.texts.help_ui_scale))
                .into(),
                [253.0, 165.0, 472.0, 184.0],
            ));
            layers.push(place(
                SkinnedCombo::new(
                    combo_skin.clone(),
                    "render_resolution",
                    self.texts.render_resolutions.clone(),
                    self.state.render_resolution,
                    Message::RenderResolution,
                )
                .placed_label(tk.combo(
                    self.texts.render_resolutions.get(self.state.render_resolution).map(String::as_str).unwrap_or(""),
                    px([253.0, 207.0, 472.0, 226.0]),
                    self.font(114),
                    2.0,
                    Color::WHITE,
                ))
                .on_hover(hover(&self.texts.help_render_res))
                .into(),
                [253.0, 207.0, 472.0, 226.0],
            ));
        }
        layers.push(place(
            SkinnedCombo::new(
                combo_skin.clone(),
                "texture_resolution",
                self.texts.texture_resolutions.clone(),
                self.state.texture_resolution,
                Message::TextureResolution,
            )
            .placed_label(tk.combo(
                self.texts.texture_resolutions.get(self.state.texture_resolution).map(String::as_str).unwrap_or(""),
                px([253.0, 249.0, 472.0, 268.0]),
                self.font(111),
                2.0,
                Color::WHITE,
            ))
            .on_hover(hover(&self.texts.help_texture_res))
            .into(),
            [253.0, 249.0, 472.0, 268.0],
        ));
        layers.push(place(
            SkinnedCombo::new(
                combo_skin.clone(),
                "frame_rate",
                self.texts.frame_rates.clone(),
                self.state.frame_rate,
                Message::FrameRate,
            )
            .placed_label(tk.combo(
                self.texts.frame_rates.get(self.state.frame_rate).map(String::as_str).unwrap_or(""),
                px([552.0, 123.0, 771.0, 142.0]),
                self.font(115),
                2.0,
                Color::WHITE,
            ))
            .on_hover(hover(&self.texts.help_frame_rate))
            .into(),
            [552.0, 123.0, 771.0, 142.0],
        ));
        layers.push(place(
            SkinnedCombo::new(
                combo_skin.clone(),
                "texture_filtering",
                self.texts.texture_filterings.clone(),
                self.state.texture_filtering,
                Message::TextureFiltering,
            )
            .placed_label(tk.combo(
                self.texts.texture_filterings.get(self.state.texture_filtering).map(String::as_str).unwrap_or(""),
                px([552.0, 165.0, 771.0, 184.0]),
                self.font(116),
                2.0,
                Color::WHITE,
            ))
            .on_hover(hover(&self.texts.help_filtering))
            .into(),
            [552.0, 165.0, 771.0, 184.0],
        ));
        layers.push(place(
            SkinnedCombo::new(
                combo_skin.clone(),
                "brightness",
                self.texts.brightnesses.clone(),
                self.state.brightness,
                Message::Brightness,
            )
            .placed_label(tk.combo(
                self.texts.brightnesses.get(self.state.brightness).map(String::as_str).unwrap_or(""),
                px([552.0, 207.0, 771.0, 226.0]),
                self.font(117),
                2.0,
                Color::WHITE,
            ))
            .on_hover(hover(&self.texts.help_brightness))
            .into(),
            [552.0, 207.0, 771.0, 226.0],
        ));

        // Graphics Options section (idx 11, 13, 123)
        layers.push(place(
            tk_label(&self.texts.graphics_options_title, 11, Align::Center, [20.0, 302.0, 1004.0, 337.0]),
            [20.0, 302.0, 1004.0, 337.0],
        ));
        if self.state.show_blood_visible {
            layers.push(place(
                SkinnedToggle::new(check_skin.clone(), "show_blood", &self.texts.show_blood, self.state.show_blood)
                    .placed_label(tk.toggle(
                        &self.texts.show_blood,
                        px([590.0, 341.0, 800.0, 361.0]),
                        self.font(13),
                        0.0,
                        ToggleBox::column(sy),
                        Color::WHITE,
                    ))
                    .on_press(Message::ShowBlood(!self.state.show_blood))
                    .on_hover(hover(&self.texts.help_show_blood))
                    .into(),
                [590.0, 341.0, 800.0, 361.0],
            ));
        }
        layers.push(place(
            SkinnedCombo::new(
                combo_skin.clone(),
                "graphics_quality",
                self.texts.qualities.clone(),
                self.state.quality.line() as usize,
                |line| Message::QualityPreset(Quality::at(line).unwrap_or(Quality::Custom)),
            )
            .placed_label(tk.combo(
                self.texts.qualities.get(self.state.quality.line() as usize).map(String::as_str).unwrap_or(""),
                px([320.0, 376.0, 539.0, 395.0]),
                self.font(123),
                2.0,
                Color::WHITE,
            ))
            .on_hover(hover(&self.texts.help_quality))
            .into(),
            [320.0, 376.0, 539.0, 395.0],
        ));

        // Inner detail box: Model Detail (idx 74..=77)
        layers.push(place(
            tk_label(&self.texts.model_detail, 74, Align::Left, [320.0, 465.0, 540.0, 489.0]),
            [320.0, 465.0, 540.0, 489.0],
        ));
        for (control, key, label, lvl, y0, y1) in [
            (75, "model_high", &self.texts.high, DetailLevel::High, 490.0, 510.0),
            (76, "model_med", &self.texts.medium, DetailLevel::Medium, 520.0, 540.0),
            (77, "model_low", &self.texts.low, DetailLevel::Low, 550.0, 570.0),
        ] {
            layers.push(place(
                SkinnedToggle::new(radio_skin.clone(), key, label, self.state.model_detail == lvl)
                    .placed_label(tk.toggle(
                        label,
                        px([320.0, y0, 500.0, y1]),
                        self.font(control),
                        0.0,
                        ToggleBox::column(sy),
                        Color::WHITE,
                    ))
                    .on_press(Message::ModelDetail(lvl))
                    .on_hover(hover(&self.texts.help_model_detail))
                    .into(),
                [320.0, y0, 500.0, y1],
            ));
        }

        // Effect Detail (idx 78..=81)
        layers.push(place(
            tk_label(&self.texts.effect_detail, 78, Align::Left, [590.0, 465.0, 780.0, 489.0]),
            [590.0, 465.0, 780.0, 489.0],
        ));
        for (control, key, label, lvl, y0, y1) in [
            (79, "effect_high", &self.texts.high, DetailLevel::High, 490.0, 510.0),
            (80, "effect_med", &self.texts.medium, DetailLevel::Medium, 520.0, 540.0),
            (81, "effect_low", &self.texts.low, DetailLevel::Low, 550.0, 570.0),
        ] {
            layers.push(place(
                SkinnedToggle::new(radio_skin.clone(), key, label, self.state.effect_detail == lvl)
                    .placed_label(tk.toggle(
                        label,
                        px([590.0, y0, 780.0, y1]),
                        self.font(control),
                        0.0,
                        ToggleBox::column(sy),
                        Color::WHITE,
                    ))
                    .on_press(Message::EffectDetail(lvl))
                    .on_hover(hover(&self.texts.help_effect_detail))
                    .into(),
                [590.0, y0, 780.0, y1],
            ));
        }

        // Checkboxes: Shadows (86), Clouds (87), Battlefield ambients (110)
        layers.push(place(
            SkinnedToggle::new(check_skin.clone(), "shadows", &self.texts.shadows, self.state.shadows)
                .placed_label(tk.toggle(
                    &self.texts.shadows,
                    px([590.0, 590.0, 780.0, 610.0]),
                    self.font(86),
                    0.0,
                    ToggleBox::column(sy),
                    Color::WHITE,
                ))
                .on_press(Message::Shadows(!self.state.shadows))
                .on_hover(hover(&self.texts.help_shadows))
                .into(),
            [590.0, 590.0, 780.0, 610.0],
        ));
        layers.push(place(
            SkinnedToggle::new(check_skin.clone(), "clouds", &self.texts.clouds, self.state.clouds)
                .placed_label(tk.toggle(
                    &self.texts.clouds,
                    px([590.0, 620.0, 780.0, 640.0]),
                    self.font(87),
                    0.0,
                    ToggleBox::column(sy),
                    Color::WHITE,
                ))
                .on_press(Message::Clouds(!self.state.clouds))
                .on_hover(hover(&self.texts.help_clouds))
                .into(),
            [590.0, 620.0, 780.0, 640.0],
        ));
        layers.push(place(
            SkinnedToggle::new(
                check_skin.clone(),
                "battlefield_ambients",
                &self.texts.battlefield_ambients,
                self.state.battlefield_ambients,
            )
            .placed_label(tk.toggle(
                &self.texts.battlefield_ambients,
                px([590.0, 650.0, 780.0, 670.0]),
                self.font(110),
                0.0,
                ToggleBox::column(sy),
                Color::WHITE,
            ))
            .on_press(Message::BattlefieldAmbients(!self.state.battlefield_ambients))
            .on_hover(hover(&self.texts.help_ambients))
            .into(),
            [590.0, 650.0, 780.0, 670.0],
        ));
    }
}
