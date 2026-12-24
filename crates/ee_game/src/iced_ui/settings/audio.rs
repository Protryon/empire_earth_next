//! The Audio tab.

use super::*;

impl SettingsScreen {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn view_audio<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        sy: f32,
        radio_skin: &ee_iced::ToggleSkin,
        check_skin: &ee_iced::ToggleSkin,
        combo_skin: &ee_iced::ComboSkin,
        slider_skin: &ee_iced::SliderSkin,
    ) {
        let place = |el: Element<'a, Message, R>, rect: [f32; 4]| {
            let r = theme::scale_rect(rect, size);
            theme::place(el, r.x, r.y, Length::Fixed(r.width), Length::Fixed(r.height))
        };
        let tk = self.text_layout(size);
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

        // Music Settings (idx 23..=32)
        layers.push(place(
            tk_label(&self.texts.audio_title, 23, Align::Center, [20.0, 70.0, 1004.0, 105.0]),
            [20.0, 70.0, 1004.0, 105.0],
        ));
        layers.push(place(
            tk_label(&self.texts.music_volume, 24, Align::Center, [253.0, 120.0, 473.0, 140.0]),
            [253.0, 120.0, 473.0, 140.0],
        ));
        layers.push(place(
            SkinnedSlider::new(
                slider_skin.clone(),
                "music_volume",
                0..=100,
                self.state.music_volume,
                Message::MusicVolume,
            )
            .on_hover(hover(&self.texts.help_music_vol))
            .into(),
            [253.0, 140.0, 473.0, 160.0],
        ));
        layers.push(place(
            tk_label(&self.texts.min, 31, Align::Left, [253.0, 164.0, 362.0, 184.0]),
            [253.0, 164.0, 362.0, 184.0],
        ));
        layers.push(place(
            tk_label(&self.texts.max, 32, Align::Right, [362.0, 164.0, 474.0, 184.0]),
            [362.0, 164.0, 474.0, 184.0],
        ));

        layers.push(place(
            tk_label(&self.texts.music_quality, 26, Align::Left, [552.0, 120.0, 775.0, 140.0]),
            [552.0, 120.0, 775.0, 140.0],
        ));
        for (control, key, lbl, q, y0, y1) in [
            (27, "music_high", &self.texts.high, MusicQuality::High, 140.0, 160.0),
            (28, "music_low", &self.texts.low, MusicQuality::Low, 170.0, 190.0),
            (29, "music_off", &self.texts.off, MusicQuality::Off, 200.0, 220.0),
        ] {
            layers.push(place(
                SkinnedToggle::new(radio_skin.clone(), key, lbl, self.state.music_quality == q)
                    .placed_label(tk.toggle(
                        lbl,
                        px([552.0, y0, 772.0, y1]),
                        self.font(control),
                        0.0,
                        ToggleBox::column(sy),
                        Color::WHITE,
                    ))
                    .on_press(Message::MusicQuality(q))
                    .on_hover(hover(&self.texts.help_music_qual))
                    .into(),
                [552.0, y0, 772.0, y1],
            ));
        }

        // Sound Effects Settings (idx 33..=43, 65, 66, 119..=122)
        layers.push(place(
            tk_label(&self.texts.sound_fx_title, 33, Align::Center, [20.0, 245.0, 1004.0, 280.0]),
            [20.0, 245.0, 1004.0, 280.0],
        ));
        layers.push(place(
            tk_label(&self.texts.sound_volume, 34, Align::Center, [253.0, 290.0, 473.0, 310.0]),
            [253.0, 290.0, 473.0, 310.0],
        ));
        layers.push(place(
            SkinnedSlider::new(
                slider_skin.clone(),
                "sound_volume",
                0..=100,
                self.state.sound_volume,
                Message::SoundVolume,
            )
            .on_hover(hover(&self.texts.help_sound_vol))
            .into(),
            [253.0, 310.0, 473.0, 330.0],
        ));
        layers.push(place(
            tk_label(&self.texts.min, 36, Align::Left, [253.0, 334.0, 362.0, 354.0]),
            [253.0, 334.0, 362.0, 354.0],
        ));
        layers.push(place(
            tk_label(&self.texts.max, 37, Align::Right, [362.0, 334.0, 474.0, 354.0]),
            [362.0, 334.0, 474.0, 354.0],
        ));

        let test_btn_skin = theme::flat_button_skin(0.4, 14.0 * sy);
        layers.push(place(
            FlatButton::new(test_btn_skin, "test_sound", &self.texts.test_sound)
                .placed_label(tk.button(
                    &self.texts.test_sound,
                    px([263.0, 378.0, 463.0, 403.0]),
                    self.font(65),
                    2.0,
                    Color::WHITE,
                ))
                .on_press(Message::TestSound)
                .on_hover(hover(&self.texts.help_test_sound))
                .into(),
            [263.0, 378.0, 463.0, 403.0],
        ));

        layers.push(place(
            tk_label(&self.texts.master_volume, 119, Align::Center, [253.0, 430.0, 473.0, 449.0]),
            [253.0, 430.0, 473.0, 449.0],
        ));
        layers.push(place(
            SkinnedSlider::new(
                slider_skin.clone(),
                "master_volume",
                0..=100,
                self.state.master_volume,
                Message::MasterVolume,
            )
            .on_hover(hover(&self.texts.help_master_vol))
            .into(),
            [253.0, 450.0, 473.0, 470.0],
        ));

        layers.push(place(
            tk_label(&self.texts.max_sounds, 38, Align::Center, [532.0, 290.0, 792.0, 310.0]),
            [532.0, 290.0, 792.0, 310.0],
        ));
        layers.push(place(
            SkinnedSlider::new(slider_skin.clone(), "max_sounds", 0..=200, self.state.max_sounds, Message::MaxSounds)
                .on_hover(hover(&self.texts.help_max_sounds))
                .into(),
            [552.0, 310.0, 772.0, 330.0],
        ));
        layers.push(place(
            tk_label(&self.texts.best, 40, Align::Left, [552.0, 332.0, 662.0, 352.0]),
            [552.0, 332.0, 662.0, 352.0],
        ));
        layers.push(place(
            tk_label(&self.texts.performance, 41, Align::Left, [552.0, 352.0, 662.0, 372.0]),
            [552.0, 352.0, 662.0, 372.0],
        ));
        layers.push(place(
            tk_label(&self.texts.best, 42, Align::Right, [662.0, 332.0, 772.0, 352.0]),
            [662.0, 332.0, 772.0, 352.0],
        ));
        layers.push(place(
            tk_label(&self.texts.audio_tab, 43, Align::Right, [662.0, 352.0, 772.0, 372.0]),
            [662.0, 352.0, 772.0, 372.0],
        ));

        layers.push(place(
            SkinnedToggle::new(
                check_skin.clone(),
                "ambient_sounds",
                &self.texts.ambient_sounds,
                self.state.ambient_sounds,
            )
            .placed_label(tk.toggle(
                &self.texts.ambient_sounds,
                px([552.0, 383.0, 772.0, 403.0]),
                self.font(66),
                0.0,
                ToggleBox::column(sy),
                Color::WHITE,
            ))
            .on_press(Message::AmbientSounds(!self.state.ambient_sounds))
            .on_hover(hover(&self.texts.help_ambient_sounds))
            .into(),
            [552.0, 383.0, 772.0, 403.0],
        ));
        layers.push(place(
            SkinnedToggle::new(
                check_skin.clone(),
                "mute_in_background",
                &self.texts.mute_in_background,
                self.state.mute_in_background,
            )
            .placed_label(tk.toggle(
                &self.texts.mute_in_background,
                px([552.0, 410.0, 772.0, 430.0]),
                self.font(122),
                0.0,
                ToggleBox::column(sy),
                Color::WHITE,
            ))
            .on_press(Message::MuteInBackground(!self.state.mute_in_background))
            .on_hover(hover(&self.texts.help_mute_bg))
            .into(),
            [552.0, 410.0, 772.0, 430.0],
        ));
        layers.push(place(
            SkinnedCombo::new(
                combo_skin.clone(),
                "output_device",
                self.texts.output_devices.clone(),
                self.state.output_device,
                Message::OutputDevice,
            )
            .placed_label(tk.combo(
                self.texts.output_devices.get(self.state.output_device).map(String::as_str).unwrap_or(""),
                px([552.0, 450.0, 771.0, 469.0]),
                self.font(121),
                2.0,
                Color::WHITE,
            ))
            .on_hover(hover(&self.texts.help_output_device))
            .into(),
            [552.0, 450.0, 771.0, 469.0],
        ));
    }
}
