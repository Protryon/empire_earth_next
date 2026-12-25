//! The technology tab: what a player may research and what is taken from it.

use super::*;
use iced_widget::column;

impl EditorSubscreensScreen {
    /// Renders the Tech view at the toolkit's exact absolute positions and styling (`editor/editor_players.rs:691-733`):
    /// - `page_label` headers (`0x145` Player, `0x146` Unit Types, `0x147` Enable, `0x148` Disable) using the
    ///   screen's `gSeplScreenFont` (`gU531938` = Tahoma 14) in yellow on `YELLOW_BG` (`0.40`)
    /// - 4 unit-type radio buttons (`0x14a..=0x14d`) at `x=5, y=220..`, `140x24` (+2px gap)
    /// - `Display Epochs` checkbox (`0x15e`) at `(5, 370, 150x20)` in `EE_SCREENS_SEPL_FONT_538`
    /// - 2 tech lists (`0x154`, `0x155`) at `(245, 74, 250x450)` and `(545, 74, 250x450)` with sunken 2px bevel
    /// - 4 beveled select/arrow buttons (`0x156..=0x159`) at `x=500, y=[240, 271, 302, 333]`, `40x25`
    pub(super) fn push_tech_full_view<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        sx: f32,
        sy: f32,
    ) {
        let place = |x: f32, y: f32, w: f32, h: f32, el: Element<'a, Message, R>| -> Element<'a, Message, R> {
            place_rect(Rectangle { x: x * sx, y: y * sy, width: w * sx, height: h * sy }, el)
        };
        let font = theme::sans(iced_core::font::Weight::Normal);
        let text_sz = (11.5 * sy).clamp(9.0, 16.0);
        let gold = Color::from_rgb8(255, 248, 32);
        let dark_bg = Color::from_rgba(0.0, 0.0, 0.0, 0.40);
        let sel_blue = Color::from_rgb8(0, 0, 255);
        let text_layout = TextLayout {
            fonts: &self.fonts,
            window_height: sy * theme::DESIGN.height,
            designed_height: theme::DESIGN.height,
        };
        // `editor_players.rs:691-733` + `editor_sefmx.rs`: the Tech page's `gSeplScreenFont = gU531938` (Arial 14)
        let large_font = ControlFont::global(FONT_ARIAL14);

        let make_hdr = |label: &'a str, w: f32, h: f32, centered: bool| -> Element<'a, Message, R> {
            let rect = Rectangle { x: 0.0, y: 0.0, width: w * sx, height: h * sy };
            let align = if centered { Align::Center } else { Align::Left };
            let inner: Element<'a, Message, R> =
                if let Some(placed) = text_layout.label(label, rect, large_font, 0.0, align, false, gold) {
                    placed.width(Length::Fill).height(Length::Fill).into()
                } else {
                    container(text(label).font(font).size(text_sz).color(gold))
                        .padding([0.0, 2.0 * sx])
                        .align_y(alignment::Vertical::Center)
                        .into()
                };
            let mut c = container(inner).width(Length::Fill).height(Length::Fill).style(move |_| container::Style {
                background: Some(Background::Color(dark_bg)),
                border: Border::default(),
                ..container::Style::default()
            });
            if centered {
                c = c.align_x(alignment::Horizontal::Center);
            }
            c.into()
        };

        // Top 5 Players sub-tab buttons (`editor_players.rs:678-688`, tab 3 "Tech Tree" sunken)
        for (i, tab) in PlayerPage::ALL.into_iter().enumerate() {
            let caption = self.snapshot.players_tab_labels[i].as_str();
            let inner_rect =
                Rectangle { x: 0.0, y: 0.0, width: (150.0 * sx - 6.0).max(1.0), height: (25.0 * sy - 6.0).max(1.0) };
            let label_el: Element<'a, Message, R> =
                if let Some(placed) = text_layout.button(caption, inner_rect, large_font, 0.0, Color::WHITE) {
                    placed.width(Length::Fill).height(Length::Fill).into()
                } else {
                    container(text(caption).font(font).size(text_sz).color(Color::WHITE))
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .align_x(alignment::Horizontal::Center)
                        .align_y(alignment::Vertical::Center)
                        .into()
                };
            let b = button(label_el)
                .padding(0)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(|_, status| {
                    let bg = match status {
                        button::Status::Pressed => Color::from_rgba(0.12, 0.12, 0.12, 0.95),
                        _ => Color::BLACK,
                    };
                    button::Style {
                        background: Some(Background::Color(bg)),
                        text_color: Color::WHITE,
                        border: Border::default(),
                        ..button::Style::default()
                    }
                })
                .on_press(Message::SelectPlayersPage(tab));
            layers.push(place(
                i as f32 * 150.0,
                0.0,
                150.0,
                25.0,
                theme::bevel_frame(
                    ProbeWrap::new(page_key(tab), caption.to_string(), b).into(),
                    3.0,
                    tab == PlayerPage::Tech,
                ),
            ));
        }

        // Player label (`0x145`, x=5, y=50, w=140) & Player combo (`0x149`, x=5, y=74, 140x19)
        layers.push(place(
            5.0,
            50.0,
            140.0,
            16.0,
            ProbeWrap::new(
                "esub_tech_player_label",
                self.snapshot.tech_player_label.as_str(),
                make_hdr(self.snapshot.tech_player_label.as_str(), 140.0, 16.0, false),
            )
            .into(),
        ));
        let active_player_name = self.combo(Combo::Player);
        let p_rect = Rectangle {
            x: 0.0,
            y: 0.0,
            width: (140.0 * sx - 20.0 * sx - 4.0).max(1.0),
            height: (19.0 * sy - 4.0).max(1.0),
        };
        let p_lbl: Element<'a, Message, R> = if let Some(placed) =
            text_layout.label(active_player_name, p_rect, large_font, 0.0, Align::Left, false, gold)
        {
            placed.width(Length::Fill).height(Length::Fill).into()
        } else {
            text(active_player_name).font(font).size(text_sz).color(gold).into()
        };
        let arrow = &self.assets.chrome.controls.combo.arrow;
        let p_combo = closed_combo(p_lbl, dark_bg, arrow, (sx, sy));
        let p_combo = combo_button("esub_tech_player_combo", Combo::Player, active_player_name, p_combo);
        layers.push(place(5.0, 74.0, 140.0, 19.0, p_combo));
        layers.push(place(
            5.0,
            200.0,
            140.0,
            16.0,
            make_hdr(self.snapshot.tech_unit_types_label.as_str(), 140.0, 16.0, false),
        ));

        // Four technology filters at x=5, y=220 + i*25.
        let type_keys = ["esub_tech_type_0", "esub_tech_type_1", "esub_tech_type_2", "esub_tech_type_3"];
        let radio_label_rect = Rectangle { x: 0.0, y: 0.0, width: (120.0 * sx).max(1.0), height: 24.0 * sy };
        for (i, (key, filter)) in type_keys.into_iter().zip(TechFilter::ALL).enumerate() {
            let y = 220.0 + i as f32 * 25.0;
            let active = self.snapshot.tech.filter == filter;
            let radio_icon = if active {
                &self.assets.chrome.controls.radio.checked
            } else {
                &self.assets.chrome.controls.radio.unchecked
            };
            let caption = self.snapshot.tech_type_labels[i].as_str();
            let lbl_el: Element<'a, Message, R> = if let Some(placed) =
                text_layout.label(caption, radio_label_rect, large_font, 0.0, Align::Left, false, gold)
            {
                placed.width(Length::Fill).height(Length::Fill).into()
            } else {
                text(caption).font(font).size(text_sz).color(gold).into()
            };
            let radio_row = row![
                container(
                    image::Image::new(radio_icon.clone())
                        .width(Length::Fixed(20.0 * sx))
                        .height(Length::Fixed(20.0 * sy))
                        .content_fit(ContentFit::Fill),
                )
                .padding(iced_core::Padding { top: 1.0 * sy, right: 0.0, bottom: 0.0, left: 0.0 })
                .height(Length::Fill)
                .align_y(alignment::Vertical::Top),
                container(lbl_el).width(Length::Fill).height(Length::Fill).align_y(alignment::Vertical::Center).style(
                    move |_| container::Style {
                        background: Some(Background::Color(dark_bg)),
                        border: Border::default(),
                        ..container::Style::default()
                    },
                ),
            ]
            .spacing(0.0)
            .align_y(alignment::Vertical::Center);
            let radio_btn = button(radio_row)
                .padding(0)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(|_, _| button::Style {
                    background: None,
                    text_color: Color::from_rgb8(255, 248, 32),
                    border: Border::default(),
                    ..button::Style::default()
                })
                .on_press(Message::SelectTechType(filter));
            layers.push(place(5.0, y, 140.0, 24.0, ProbeWrap::new(key, caption, radio_btn).into()));
        }

        // Display Epochs checkbox (`0x15e`, x=5, y=370, w=150; `EE_SCREENS_SEPL_FONT_538` + `YELLOW_BG`)
        let chk_icon = if self.snapshot.tech.display_epochs {
            &self.assets.chrome.controls.checkbox.checked
        } else {
            &self.assets.chrome.controls.checkbox.unchecked
        };
        let chk_rect = Rectangle { x: 0.0, y: 0.0, width: (130.0 * sx).max(1.0), height: 20.0 * sy };
        let chk_lbl: Element<'a, Message, R> = if let Some(placed) = text_layout.label(
            self.snapshot.tech_display_epochs_label.as_str(),
            chk_rect,
            large_font,
            0.0,
            Align::Left,
            false,
            gold,
        ) {
            placed.width(Length::Fill).height(Length::Fill).into()
        } else {
            text(self.snapshot.tech_display_epochs_label.as_str()).font(font).size(text_sz).color(gold).into()
        };
        let chk_row = row![
            image::Image::new(chk_icon.clone())
                .width(Length::Fixed(20.0 * sx))
                .height(Length::Fixed(20.0 * sy))
                .content_fit(ContentFit::Fill),
            chk_lbl,
        ]
        .spacing(0.0)
        .align_y(alignment::Vertical::Center);
        let chk_btn = button(chk_row)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(0)
            .style(move |_, _| button::Style {
                background: Some(Background::Color(dark_bg)),
                text_color: gold,
                border: Border::default(),
                ..button::Style::default()
            })
            .on_press(Message::ToggleDisplayEpochs);
        layers.push(place(
            5.0,
            370.0,
            150.0,
            20.0,
            ProbeWrap::new("esub_tech_display_epochs", self.snapshot.tech_display_epochs_label.as_str(), chk_btn)
                .into(),
        ));

        // Enable / Disable Technologies headers (`0x147` at x=245, `0x148` at x=545; y=50, 250x16)
        layers.push(place(
            245.0,
            50.0,
            250.0,
            16.0,
            make_hdr(self.snapshot.tech_enable_label.as_str(), 250.0, 16.0, true),
        ));
        layers.push(place(
            545.0,
            50.0,
            250.0,
            16.0,
            make_hdr(self.snapshot.tech_disable_label.as_str(), 250.0, 16.0, true),
        ));

        let row_h = (17.0 * sy).max(12.0);
        let tech_list_font = self.fonts.get(super::super::toolkit_text::Face::Sans, 14, false);
        let tech_list_box = |side: Side, title: &'a str, probe_key: &'static str| -> Element<'a, Message, R> {
            let mut rows = column![].spacing(0.0).width(Length::Fill);
            // the toolkit list's window (its display line on): the scroll bar's
            let list = &self.snapshot.tech.lists[side as usize];
            let scroll = tech_scroll::window(list, side);
            let window = scroll.window(list.labels.len());
            for (idx, item) in list.labels.iter().enumerate().skip(window.start).take(window.len()) {
                let is_sel = list.selected == Some(idx);
                let marked = self.snapshot.tech_marks[side as usize].contains(&(idx - window.start));
                let item_lbl: Element<'a, Message, R> = if let Some(ref tf) = tech_list_font {
                    let mut glyphs = Vec::new();
                    let top = ((row_h - tf.line_height() as f32) * 0.5).floor().max(0.0);
                    let baseline = top + tf.ascent() as f32;
                    tf.place(item.as_str(), 0.0, baseline, &mut glyphs);
                    tf.text(glyphs, gold).width(Length::Fill).height(Length::Fixed(row_h)).into()
                } else {
                    container(text(item.as_str()).font(font).size(text_sz).color(gold))
                        .width(Length::Fill)
                        .height(Length::Fixed(row_h))
                        .align_y(alignment::Vertical::Center)
                        .padding([0.0, 2.0 * sx])
                        .into()
                };
                let row_btn = button(item_lbl)
                    .width(Length::Fill)
                    .padding(0)
                    .on_press(Message::SelectTechnology(side, idx))
                    .style(move |_, status| {
                        let bg = if marked {
                            Color::from_rgb(0.38, 0.0, 0.0)
                        } else if is_sel {
                            sel_blue
                        } else if matches!(status, button::Status::Hovered) {
                            Color::from_rgba(0.0, 0.0, 0.75, 0.45)
                        } else {
                            Color::TRANSPARENT
                        };
                        button::Style {
                            background: Some(Background::Color(bg)),
                            text_color: gold,
                            border: Border::default(),
                            ..button::Style::default()
                        }
                    });
                rows = rows.push(row_btn);
            }
            let inner =
                container(rows.height(Length::Fill)).width(Length::Fill).height(Length::Fill).style(move |_| {
                    container::Style {
                        background: Some(Background::Color(dark_bg)),
                        border: Border::default(),
                        ..container::Style::default()
                    }
                });
            let list_bevel = theme::bevel_frame(inner.into(), 3.0, true);
            let sb_track = theme::bevel_frame(Space::new().width(Length::Fill).height(Length::Fill).into(), 3.0, true);
            let art = scroll::BarArt {
                up: &self.assets.chrome.scroll_up_normal,
                thumb: &self.assets.chrome.scroll_thumb,
                down: &self.assets.chrome.scroll_down,
            };
            let scrolled = move |call| Message::ListScroll(side, call);
            let bar = scroll::view_bar(art, Some(&scroll), (20.0, 443.0 * sy), 77.0, (sx, sy), scrolled);
            let sb = Stack::with_children(vec![
                column![
                    Space::new().width(Length::Fixed(21.0)).height(Length::Fixed(20.0 * sy)),
                    container(sb_track).width(Length::Fixed(21.0)).height(Length::Fill),
                    Space::new().width(Length::Fixed(21.0)).height(Length::Fixed(20.0 * sy)),
                ]
                .into(),
                bar,
            ])
            .width(Length::Fixed(21.0))
            .height(Length::Fill);
            let list_box = Stack::with_children(vec![
                list_bevel,
                theme::place(sb, 250.0 * sx - 21.0, 3.0, Length::Fixed(21.0), Length::Fixed(443.0 * sy)),
            ])
            .width(Length::Fill)
            .height(Length::Fill);
            ProbeWrap::new(probe_key, title.to_string(), scroll::with_wheel(list_box.into(), scrolled)).into()
        };

        // 2 tech lists (`0x154` at x=245, `0x155` at x=545; y=74, 250x450)
        layers.push(place(
            245.0,
            74.0,
            250.0,
            450.0,
            tech_list_box(Side::Enabled, self.snapshot.tech_enable_label.as_str(), "esub_tech_enabled_list"),
        ));
        layers.push(place(
            545.0,
            74.0,
            250.0,
            450.0,
            tech_list_box(Side::Disabled, self.snapshot.tech_disable_label.as_str(), "esub_tech_disabled_list"),
        ));

        // Single transfers repeat while held, all-item transfers fire on release.
        let arrow_keys = ["esub_tech_arrow_0", "esub_tech_arrow_1", "esub_tech_arrow_2", "esub_tech_arrow_3"];
        let arrow_inner_rect =
            Rectangle { x: 0.0, y: 0.0, width: (40.0 * sx - 6.0).max(1.0), height: (25.0 * sy - 6.0).max(1.0) };
        for (k, (key, y)) in arrow_keys.into_iter().zip([240.0, 271.0, 302.0, 333.0]).enumerate() {
            let arrow = TechArrow::ALL[k];
            let caption = arrow.caption();
            let pressed = self.held_arrow.is_some_and(|(held, _)| held == arrow);
            let label_el: Element<'a, Message, R> =
                if let Some(placed) = text_layout.button(caption, arrow_inner_rect, large_font, 0.0, Color::WHITE) {
                    placed.width(Length::Fill).height(Length::Fill).into()
                } else {
                    container(text(caption).font(font).size(text_sz).color(Color::WHITE))
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .align_x(alignment::Horizontal::Center)
                        .align_y(alignment::Vertical::Center)
                        .into()
                };
            let btn = button(label_el).padding(0).width(Length::Fill).height(Length::Fill).style(move |_, status| {
                let bg = match status {
                    _ if pressed => Color::from_rgba(0.12, 0.12, 0.12, 0.95),
                    button::Status::Pressed => Color::from_rgba(0.12, 0.12, 0.12, 0.95),
                    _ => Color::BLACK,
                };
                button::Style {
                    background: Some(Background::Color(bg)),
                    text_color: Color::WHITE,
                    border: Border::default(),
                    ..button::Style::default()
                }
            });
            let btn: Element<'a, Message, R> = if arrow.single() {
                mouse_area(btn)
                    .on_press(Message::HoldTechnology(arrow))
                    .on_release(Message::ReleaseTechnology(arrow))
                    .on_exit(Message::ReleaseTechnology(arrow))
                    .interaction(iced_core::mouse::Interaction::Pointer)
                    .into()
            } else {
                btn.on_press(Message::MoveTechnology(arrow)).into()
            };
            layers.push(place(
                500.0,
                y,
                40.0,
                25.0,
                ProbeWrap::new(key, caption.to_string(), theme::bevel_frame(btn, 3.0, false)).into(),
            ));
        }
    }
}
