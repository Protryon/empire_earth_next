//! The Interface tab.

use super::*;
#[cfg(not(target_os = "unknown"))]
use ee_base::string_ids;

impl SettingsScreen {
    pub(super) fn view_interface<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        radio_skin: &ee_iced::ToggleSkin,
        combo_skin: &ee_iced::ComboSkin,
        slider_skin: &ee_iced::SliderSkin,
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
        let num_box = |s: String, control: u32, r: [f32; 4]| -> Element<'a, Message, R> {
            let t: Element<'a, Message, R> =
                match tk.label(&s, px(r), self.font(control), 0.0, Align::Center, false, Color::WHITE) {
                    Some(t) => t.into(),
                    None => Space::new().into(),
                };
            container(t)
                .style(|_| container::Style {
                    background: Some(Color::from_rgba(0.0, 0.0, 0.0, 0.5).into()),
                    ..Default::default()
                })
                .into()
        };
        let hover = |h: &str| {
            let h = h.to_owned();
            move |over: bool| Message::Hover(if over { Some(h.clone()) } else { None })
        };

        // Interface Settings (idx 47..=64, 118)
        layers.push(place(
            tk_label(&self.texts.interface_title, 47, Align::Center, [20.0, 70.0, 1004.0, 105.0]),
            [20.0, 70.0, 1004.0, 105.0],
        ));
        layers.push(place(
            tk_label(&self.texts.side_scroll, 48, Align::Center, [253.0, 120.0, 473.0, 140.0]),
            [253.0, 120.0, 473.0, 140.0],
        ));
        layers.push(place(
            SkinnedSlider::new(
                slider_skin.clone(),
                "side_scroll",
                150..=600,
                self.state.side_scroll,
                Message::SideScroll,
            )
            .on_hover(hover(&self.texts.help_side_scroll))
            .into(),
            [253.0, 140.0, 473.0, 160.0],
        ));
        layers.push(place(
            tk_label(&self.texts.slow, 50, Align::Left, [254.0, 164.0, 363.0, 184.0]),
            [254.0, 164.0, 363.0, 184.0],
        ));
        layers.push(place(
            tk_label(&self.texts.fast, 51, Align::Right, [363.0, 164.0, 475.0, 184.0]),
            [363.0, 164.0, 475.0, 184.0],
        ));

        layers.push(place(
            tk_label(&self.texts.grab_scroll, 61, Align::Center, [253.0, 190.0, 473.0, 210.0]),
            [253.0, 190.0, 473.0, 210.0],
        ));
        layers.push(place(
            SkinnedSlider::new(
                slider_skin.clone(),
                "grab_scroll",
                4..=100,
                self.state.grab_scroll,
                Message::GrabScroll,
            )
            .on_hover(hover(&self.texts.help_grab_scroll))
            .into(),
            [253.0, 210.0, 473.0, 230.0],
        ));
        layers.push(place(
            tk_label(&self.texts.slow, 64, Align::Left, [254.0, 234.0, 364.0, 254.0]),
            [254.0, 234.0, 364.0, 254.0],
        ));
        layers.push(place(
            tk_label(&self.texts.fast, 63, Align::Right, [364.0, 234.0, 475.0, 254.0]),
            [364.0, 234.0, 475.0, 254.0],
        ));

        layers.push(place(
            SkinnedCombo::new(
                combo_skin.clone(),
                "zoom_out",
                self.texts.zoom_outs.clone(),
                self.state.zoom_out,
                Message::ZoomOut,
            )
            .placed_label(tk.combo(
                self.texts.zoom_outs.get(self.state.zoom_out).map(String::as_str).unwrap_or(""),
                px([253.0, 261.0, 472.0, 280.0]),
                self.font(118),
                2.0,
                Color::WHITE,
            ))
            .on_hover(hover(&self.texts.help_zoom_out))
            .into(),
            [253.0, 261.0, 472.0, 280.0],
        ));

        layers.push(place(
            tk_label(&self.texts.mouse_sensitivity, 55, Align::Center, [552.0, 120.0, 772.0, 140.0]),
            [552.0, 120.0, 772.0, 140.0],
        ));
        layers.push(place(
            SkinnedSlider::new(
                slider_skin.clone(),
                "mouse_sensitivity",
                1..=100,
                self.state.mouse_sensitivity,
                Message::MouseSensitivity,
            )
            .on_hover(hover(&self.texts.help_mouse_sens))
            .into(),
            [552.0, 140.0, 772.0, 160.0],
        ));
        layers.push(place(
            tk_label(&self.texts.low, 57, Align::Left, [553.0, 164.0, 662.0, 184.0]),
            [553.0, 164.0, 662.0, 184.0],
        ));
        layers.push(place(
            tk_label(&self.texts.high, 58, Align::Right, [662.0, 164.0, 774.0, 184.0]),
            [662.0, 164.0, 774.0, 184.0],
        ));

        layers.push(place(
            tk_label(&self.texts.mouse_orientation, 52, Align::Left, [552.0, 190.0, 772.0, 210.0]),
            [552.0, 190.0, 772.0, 210.0],
        ));
        layers.push(place(
            SkinnedToggle::new(radio_skin.clone(), "right_handed", &self.texts.right_handed, self.state.right_handed)
                .placed_label(tk.toggle(
                    &self.texts.right_handed,
                    px([552.0, 210.0, 772.0, 230.0]),
                    self.font(53),
                    0.0,
                    ToggleBox::column(sy),
                    Color::WHITE,
                ))
                .on_press(Message::RightHanded(true))
                .on_hover(hover(&self.texts.help_mouse_orient))
                .into(),
            [552.0, 210.0, 772.0, 230.0],
        ));
        layers.push(place(
            SkinnedToggle::new(radio_skin.clone(), "left_handed", &self.texts.left_handed, !self.state.right_handed)
                .placed_label(tk.toggle(
                    &self.texts.left_handed,
                    px([552.0, 240.0, 772.0, 260.0]),
                    self.font(54),
                    0.0,
                    ToggleBox::column(sy),
                    Color::WHITE,
                ))
                .on_press(Message::RightHanded(false))
                .on_hover(hover(&self.texts.help_mouse_orient))
                .into(),
            [552.0, 240.0, 772.0, 260.0],
        ));

        // Save Options (idx 89..=95)
        layers.push(place(
            tk_label(&self.texts.save_options_title, 89, Align::Center, [20.0, 290.0, 1004.0, 325.0]),
            [20.0, 290.0, 1004.0, 325.0],
        ));
        layers.push(place(
            tk_label(&self.texts.autosave_freq, 90, Align::Center, [402.0, 340.0, 622.0, 360.0]),
            [402.0, 340.0, 622.0, 360.0],
        ));
        layers.push(place(
            SkinnedSlider::new(
                slider_skin.clone(),
                "autosave_freq",
                0..=20,
                self.state.autosave_minutes,
                Message::AutosaveMinutes,
            )
            .on_hover(hover(&self.texts.help_autosave_freq))
            .into(),
            [402.0, 360.0, 622.0, 380.0],
        ));
        let freq_text = if self.state.autosave_minutes == 0 {
            self.texts.off_number.clone()
        } else {
            self.state.autosave_minutes.to_string()
        };
        layers.push(place(num_box(freq_text, 92, [625.0, 360.0, 675.0, 380.0]), [625.0, 360.0, 675.0, 380.0]));

        layers.push(place(
            tk_label(&self.texts.autosaves_to_keep, 93, Align::Center, [402.0, 400.0, 622.0, 420.0]),
            [402.0, 400.0, 622.0, 420.0],
        ));
        layers.push(place(
            SkinnedSlider::new(
                slider_skin.clone(),
                "autosaves_to_keep",
                1..=100,
                self.state.autosave_count,
                Message::AutosaveCount,
            )
            .on_hover(hover(&self.texts.help_autosave_keep))
            .into(),
            [402.0, 420.0, 622.0, 440.0],
        ));
        layers.push(place(
            num_box(self.state.autosave_count.to_string(), 95, [625.0, 420.0, 675.0, 440.0]),
            [625.0, 420.0, 675.0, 440.0],
        ));

        // Only the active CJK region's fonts are loaded. Use the Latin name for other regions.
        #[cfg(not(target_os = "unknown"))]
        let active = strings::active_language();
        #[cfg(not(target_os = "unknown"))]
        let names: Vec<_> = strings::languages()
            .iter()
            .enumerate()
            .map(|(i, lang)| {
                if i != active {
                    if let Some(name) = &lang.english_name {
                        return name.clone();
                    }
                }
                lang.name.clone()
            })
            .collect();
        #[cfg(target_os = "unknown")]
        let names = vec!["English".to_owned()];
        let title = [253.0, 465.0, 772.0, 491.0];
        layers.push(place(
            tk_label(
                #[cfg(not(target_os = "unknown"))]
                strings::resource_string(string_ids::IDS_LANGUAGE as u16).unwrap_or_default(),
                #[cfg(target_os = "unknown")]
                "Language",
                90,
                Align::Center,
                title,
            ),
            title,
        ));
        let rect = [382.0, 494.0, 642.0, 517.0];
        let label = tk.combo(&names[self.language], px(rect), self.font(118), 2.0, Color::WHITE);
        layers.push(place(
            SkinnedCombo::new(combo_skin.clone(), "language", names, self.language, Message::Language)
                .placed_label(label)
                .into(),
            rect,
        ));
        #[cfg(target_os = "unknown")]
        {
            let rect = [382.0, 529.0, 642.0, 552.0];
            let options = vec!["Arrow keys".to_owned(), "Arrow keys + WASD, Q/E".to_owned()];
            let selected = usize::from(self.state.wasd);
            let label = tk.combo(&options[selected], px(rect), self.font(118), 2.0, Color::WHITE);
            layers.push(place(
                SkinnedCombo::new(combo_skin.clone(), "camera_keys", options, selected, Message::CameraKeys)
                    .placed_label(label)
                    .into(),
                rect,
            ));
        }
        #[cfg(not(target_os = "unknown"))]
        if self.save_failed || self.language != active {
            let note = [173.0, 526.0, 851.0, 556.0];
            let text = strings::resource_string(if self.save_failed {
                string_ids::IDS_LANGUAGE_NOT_SAVED as u16
            } else {
                string_ids::IDS_LANGUAGE_RESTART as u16
            })
            .unwrap_or_default();
            layers.push(place(tk_label(text, 90, Align::Center, note), note));
        }
    }
}
