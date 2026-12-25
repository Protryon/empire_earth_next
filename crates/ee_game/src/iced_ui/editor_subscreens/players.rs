//! The players tab: its pages of players, game options and diplomacy.

use super::*;

impl EditorSubscreensScreen {
    pub(super) fn push_players_full_view<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        page: PlayerPage,
        sx: f32,
        sy: f32,
    ) {
        let place = |x: f32, y: f32, w: f32, h: f32, el: Element<'a, Message, R>| -> Element<'a, Message, R> {
            place_rect(Rectangle { x: x * sx, y: y * sy, width: w * sx, height: h * sy }, el)
        };
        let font = theme::sans(iced_core::font::Weight::Normal);
        let text_sz = (11.5 * sy).clamp(9.0, 16.0);
        // the combo box's own arrow (`uicontrols` 100..120 x 20..40, as the toolkit's box draws it)
        let arrow = &self.assets.chrome.controls.combo.arrow;
        let gold = Color::from_rgb8(255, 248, 32);
        let dark_bg = Color::from_rgba(0.0, 0.0, 0.0, 0.40);
        let text_layout = TextLayout {
            fonts: &self.fonts,
            window_height: sy * theme::DESIGN.height,
            designed_height: theme::DESIGN.height,
        };
        // `editor_sefmx.rs`: the Players tab's `gSeplScreenFont = gU531938` (the game's Arial 14)
        let large_font = ControlFont::global(FONT_ARIAL14);

        let dark_hdr = |caption: &'a str, w: f32, h: f32| -> Element<'a, Message, R> {
            let rect = Rectangle { x: 0.0, y: 0.0, width: w * sx, height: h * sy };
            let inner: Element<'a, Message, R> =
                if let Some(placed) = text_layout.label(caption, rect, large_font, 0.0, Align::Center, false, gold) {
                    placed.width(Length::Fill).height(Length::Fill).into()
                } else {
                    text(caption).font(font).size(text_sz).color(gold).into()
                };
            container(inner)
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(alignment::Horizontal::Center)
                .align_y(alignment::Vertical::Center)
                .style(move |_| container::Style {
                    background: Some(Background::Color(dark_bg)),
                    border: Border::default(),
                    ..container::Style::default()
                })
                .into()
        };

        let dark_label = |caption: &'a str, w: f32, h: f32| -> Element<'a, Message, R> {
            let rect = Rectangle { x: 0.0, y: 0.0, width: w * sx, height: h * sy };
            let inner: Element<'a, Message, R> =
                if let Some(placed) = text_layout.label(caption, rect, large_font, 0.0, Align::Left, false, gold) {
                    placed.width(Length::Fill).height(Length::Fill).into()
                } else {
                    container(text(caption).font(font).size(text_sz).color(gold))
                        .padding([0.0, 2.0 * sx])
                        .align_y(alignment::Vertical::Center)
                        .into()
                };
            container(inner)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(dark_bg)),
                    border: Border::default(),
                    ..container::Style::default()
                })
                .into()
        };

        let dark_cell = |cell: Cell, w: f32, h: f32| -> Element<'a, Message, R> {
            let value = self.cell(cell);
            let rect = Rectangle { x: 0.0, y: 0.0, width: (w * sx - 4.0).max(1.0), height: (h * sy - 4.0).max(1.0) };
            let inner_text: Element<'a, Message, R> =
                if let Some(placed) = text_layout.label(value, rect, large_font, 0.0, Align::Left, false, gold) {
                    placed.width(Length::Fill).height(Length::Fill).into()
                } else {
                    container(text(value).font(font).size(text_sz).color(gold))
                        .padding([0.0, 2.0 * sx])
                        .align_y(alignment::Vertical::Center)
                        .into()
                };
            let inner = container(inner_text)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(dark_bg)),
                    border: Border::default(),
                    ..container::Style::default()
                })
                .into();
            edit_cell(theme::bevel_frame(inner, 2.0, true), cell, value, text_sz)
        };

        let dark_combo = |key: &'static str, combo: Combo, w: f32| -> Element<'a, Message, R> {
            let value = self.combo(combo);
            let box_w = (w * sx - 19.0 * sx - 4.0).max(1.0);
            let box_h = (19.0 * sy - 4.0).max(1.0);
            let rect = Rectangle { x: 0.0, y: 0.0, width: box_w, height: box_h };
            let inner_text: Element<'a, Message, R> =
                if let Some(placed) = text_layout.label(value, rect, large_font, 0.0, Align::Left, false, gold) {
                    placed.width(Length::Fill).height(Length::Fill).into()
                } else {
                    container(text(value).font(font).size(text_sz).color(gold))
                        .padding([0.0, 2.0 * sx])
                        .align_y(alignment::Vertical::Center)
                        .into()
                };
            let shown = closed_combo(inner_text, dark_bg, arrow, (sx, sy));
            combo_button(key, combo, value, shown)
        };

        let bevel_btn = |key: &'static str,
                         caption: &'a str,
                         w: f32,
                         h: f32,
                         sunken: bool,
                         on_press: Option<Message>|
         -> Element<'a, Message, R> {
            let inner_rect =
                Rectangle { x: 0.0, y: 0.0, width: (w * sx - 6.0).max(1.0), height: (h * sy - 6.0).max(1.0) };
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
            let mut b = button(label_el).padding(0).width(Length::Fill).height(Length::Fill).style(|_, status| {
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
            });
            if let Some(msg) = on_press {
                b = b.on_press(msg);
            }
            theme::bevel_frame(ProbeWrap::new(key, caption.to_string(), b).into(), 3.0, sunken)
        };

        // Top 5 sub-tab buttons (`editor_players.rs:678-688`: x = 0, 151, 302, 453, 604; w = 150, h = 25, 3px bevel)
        for (i, tab) in PlayerPage::ALL.into_iter().enumerate() {
            layers.push(place(
                i as f32 * 150.0,
                0.0,
                150.0,
                25.0,
                bevel_btn(
                    page_key(tab),
                    self.snapshot.players_tab_labels[i].as_str(),
                    150.0,
                    25.0,
                    tab == page,
                    Some(Message::SelectPlayersPage(tab)),
                ),
            ));
        }

        // the editor's global fonts (`editor_players.rs` `EE_SCREENS_SEPL_FONT_*`): `gU531930`, `gU531934`,
        // `gFontArial18`
        let small_font = ControlFont::global(FONT_ARIAL10);
        let med_font = ControlFont::global(FONT_ARIAL12);
        let title_font = ControlFont::global(FONT_ARIAL18);
        let dark_bg_50 = Color::from_rgba(0.0, 0.0, 0.0, 0.50);

        let horiz_slider = |field: SliderField| -> Element<'a, Message, R> {
            let track = container(Space::new().width(Length::Fill).height(Length::Fill))
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(dark_bg)),
                    border: Border::default(),
                    ..container::Style::default()
                });
            let track_bevel = theme::bevel_frame(track.into(), 2.0, true);
            let model = self.slider(field);
            let [left, _, right, _] = model.thumb();
            let thumb_x = (left - model.rect[0]) as f32 * sx;
            let input = slider::EditorSliderInput::new(
                "esub_slider",
                model.value.to_string(),
                (left as f32, right as f32),
                (sx, sy),
                move |p| Message::SliderDrag { slider: field, x: p.x as i32, y: p.y as i32 },
                move |p| Message::SliderRelease { slider: field, x: p.x as i32, y: p.y as i32 },
            );
            Stack::with_children(vec![
                track_bevel,
                theme::place(
                    image::Image::new(self.assets.chrome.scroll_thumb.clone())
                        .width(Length::Fixed(20.0 * sx))
                        .height(Length::Fixed(20.0 * sy))
                        .content_fit(ContentFit::Fill),
                    thumb_x,
                    0.0,
                    Length::Fixed(20.0 * sx),
                    Length::Fixed(20.0 * sy),
                ),
                input.into(),
            ])
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
        };

        let checkbox_icon = |checked: bool| -> Element<'a, Message, R> {
            let icon = if checked {
                &self.assets.chrome.controls.checkbox.checked
            } else {
                &self.assets.chrome.controls.checkbox.unchecked
            };
            image::Image::new(icon.clone())
                .width(Length::Fill)
                .height(Length::Fill)
                .content_fit(ContentFit::Fill)
                .into()
        };
        // a toolkit check box: a click toggles it (`UICheckBox::ButtonUp`)
        let check = |key: &'static str, check: Check, shown: Element<'a, Message, R>| {
            clickable(key, if self.checked(check) { "1" } else { "0" }, shown, Message::ToggleCheck(check))
        };
        let check_icon = |key: &'static str, box_: Check| check(key, box_, checkbox_icon(self.checked(box_)));

        // a citizens slider's value
        let percent = |value: i32| -> Element<'a, Message, R> {
            let rect = Rectangle { x: 0.0, y: 0.0, width: 50.0 * sx, height: 20.0 * sy };
            let value = value.to_string();
            let inner: Element<'a, Message, R> =
                if let Some(placed) = text_layout.label(&value, rect, large_font, 0.0, Align::Left, false, gold) {
                    placed.width(Length::Fill).height(Length::Fill).into()
                } else {
                    text(value).font(font).size(text_sz).color(gold).into()
                };
            container(inner)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(dark_bg_50)),
                    border: Border::default(),
                    ..container::Style::default()
                })
                .into()
        };

        if page == PlayerPage::Options {
            // Game Options & Mutual Diplomacy Settings (`editor_players.rs:735-846`)
            let opt = &self.snapshot.game_options_page;
            let title_hdr = |caption: &'a str, w: f32| -> Element<'a, Message, R> {
                let rect = Rectangle { x: 0.0, y: 0.0, width: w * sx, height: 25.0 * sy };
                let inner: Element<'a, Message, R> = if let Some(placed) =
                    text_layout.label(caption, rect, title_font, 0.0, Align::Center, false, gold)
                {
                    placed.width(Length::Fill).height(Length::Fill).into()
                } else {
                    text(caption).font(font).size((15.0 * sy).clamp(11.0, 20.0)).color(gold).into()
                };
                container(inner)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_x(alignment::Horizontal::Center)
                    .align_y(alignment::Vertical::Center)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(dark_bg)),
                        border: Border::default(),
                        ..container::Style::default()
                    })
                    .into()
            };
            layers.push(place(
                7.0,
                50.0,
                555.0,
                25.0,
                ProbeWrap::new(
                    "esub_players_options_body",
                    opt.diplomacy_title.as_str(),
                    title_hdr(opt.diplomacy_title.as_str(), 555.0),
                )
                .into(),
            ));
            layers.push(place(600.0, 50.0, 175.0, 25.0, title_hdr(opt.options_title.as_str(), 175.0)));

            // Diplomacy grid headers: columns 2..=player_count, rows 1..player_count (23 x 23 and the names 125 x 23
            // as the toolkit draws them: its rectangles hold their last pixel)
            let count = opt.player_count.clamp(2, 16);
            for c in 0..(count - 1) {
                let x = (c + 1) as f32 * 25.0 + 274.0;
                let num_s = format!("{}", c + 2);
                let rect = Rectangle { x: 0.0, y: 0.0, width: 23.0 * sx, height: 23.0 * sy };
                let inner: Element<'a, Message, R> = if let Some(placed) =
                    text_layout.label(num_s.as_str(), rect, large_font, 0.0, Align::Center, false, gold)
                {
                    placed.width(Length::Fill).height(Length::Fill).into()
                } else {
                    text(num_s).font(font).size(text_sz).color(gold).into()
                };
                layers.push(place(
                    x,
                    100.0,
                    23.0,
                    23.0,
                    container(inner)
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .align_x(alignment::Horizontal::Center)
                        .align_y(alignment::Vertical::Center)
                        .style(move |_| container::Style {
                            background: Some(Background::Color(dark_bg)),
                            border: Border::default(),
                            ..container::Style::default()
                        })
                        .into(),
                ));
            }
            for i in 0..(count - 1) {
                let y = i as f32 * 25.0 + 125.0;
                let num_s = format!("{}", i + 1);
                let rect = Rectangle { x: 0.0, y: 0.0, width: 23.0 * sx, height: 23.0 * sy };
                let inner: Element<'a, Message, R> = if let Some(placed) =
                    text_layout.label(num_s.as_str(), rect, large_font, 0.0, Align::Center, false, gold)
                {
                    placed.width(Length::Fill).height(Length::Fill).into()
                } else {
                    text(num_s).font(font).size(text_sz).color(gold).into()
                };
                layers.push(place(
                    249.0,
                    y,
                    23.0,
                    23.0,
                    container(inner)
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .align_x(alignment::Horizontal::Center)
                        .align_y(alignment::Vertical::Center)
                        .style(move |_| container::Style {
                            background: Some(Background::Color(dark_bg)),
                            border: Border::default(),
                            ..container::Style::default()
                        })
                        .into(),
                ));
                let pname = opt.player_names.get(i).map(String::as_str).unwrap_or("");
                layers.push(place(7.0, y, 125.0, 23.0, dark_label(pname, 125.0, 23.0)));
            }

            // the grid's buttons (`EESEUIBDiplomacy`): the allies or enemies sprite, a click toggles the pair
            for cell in &opt.diplomacy_cells {
                let [x, y] = cell.pair.origin();
                let picture: Element<'a, Message, R> = if cell.drawn {
                    let (normal, _) = &self.assets.chrome.diplomacy[usize::from(!cell.allies)];
                    image::Image::new(normal.clone())
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .content_fit(ContentFit::Fill)
                        .into()
                } else {
                    Space::new().width(Length::Fill).height(Length::Fill).into()
                };
                let label = if cell.allies { "allies" } else { "enemies" };
                let el = clickable("esub_players_diplomacy_cell", label, picture, Message::ToggleDiplomacy(cell.pair));
                layers.push(place(x as f32, y as f32, 23.0, 23.0, el));
            }

            // Right column: Game Options (`editor_players.rs:790-845`: `gU531934` = Tahoma 12)
            let med_label = |caption: &'a str, w: f32, h: f32| -> Element<'a, Message, R> {
                let rect = Rectangle { x: 0.0, y: 0.0, width: w * sx, height: h * sy };
                let inner: Element<'a, Message, R> =
                    if let Some(placed) = text_layout.label(caption, rect, med_font, 0.0, Align::Left, false, gold) {
                        placed.width(Length::Fill).height(Length::Fill).into()
                    } else {
                        text(caption).font(font).size(text_sz).color(gold).into()
                    };
                container(inner)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(dark_bg)),
                        border: Border::default(),
                        ..container::Style::default()
                    })
                    .into()
            };
            layers.push(place(600.0, 100.0, 175.0, 14.0, med_label(opt.unit_limit_label.as_str(), 175.0, 14.0)));
            let unit_limit = horiz_slider(SliderField::UnitLimit);
            layers.push(place(600.0, 114.0, 125.0, 20.0, unit_limit));
            layers.push(place(725.0, 114.0, 50.0, 14.0, med_label(opt.unit_limit_text.as_str(), 50.0, 14.0)));
            layers.push(place(600.0, 134.0, 125.0, 14.0, med_label(opt.per_player_label.as_str(), 125.0, 14.0)));
            layers.push(place(725.0, 134.0, 50.0, 14.0, med_label(opt.per_player_text.as_str(), 50.0, 14.0)));
            layers.push(place(600.0, 152.0, 175.0, 14.0, med_label(opt.wonders_label.as_str(), 175.0, 14.0)));
            let wonders = horiz_slider(SliderField::Wonders);
            layers.push(place(600.0, 166.0, 125.0, 20.0, wonders));
            layers.push(place(725.0, 166.0, 50.0, 14.0, med_label(opt.wonders_text.as_str(), 50.0, 14.0)));

            // 5 option checkboxes (`0x166..0x169, 0x17c`: x=600, each 5 below the one before: y=190 + k*24, w=175,
            // h=20; the labels above are the font's 14 high, each at the one before's bottom + 1, as `make_game_page`)
            for (k, rule) in Rule::ALL.into_iter().enumerate() {
                let y = 190.0 + k as f32 * 24.0;
                let caption = opt.check_labels[k].as_str();
                let rect = Rectangle { x: 0.0, y: 0.0, width: 175.0 * sx, height: 20.0 * sy };
                let bg_row = container(
                    row![
                        container(checkbox_icon(self.checked(Check::Rule(rule))))
                            .width(Length::Fixed(20.0 * sx))
                            .height(Length::Fixed(20.0 * sy)),
                        Space::new().width(Length::Fill).height(Length::Fill),
                    ]
                    .width(Length::Fill)
                    .height(Length::Fill),
                )
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(dark_bg)),
                    border: Border::default(),
                    ..container::Style::default()
                });
                let el: Element<'a, Message, R> = if let Some(placed) =
                    text_layout.toggle(caption, rect, med_font, 0.0, ToggleBox::column(sx), gold)
                {
                    Stack::with_children(vec![bg_row.into(), placed.width(Length::Fill).height(Length::Fill).into()])
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .into()
                } else {
                    bg_row.into()
                };
                let el = check("esub_players_option_check", Check::Rule(rule), el);
                layers.push(place(600.0, y, 175.0, 20.0, el));
            }
            return;
        }

        // Left column shared by Page 1, Page 2, and AI Settings (`editor_players.rs:634, 662-671`)
        layers.push(place(5.0, 25.0, 125.0, 16.0, dark_hdr(self.snapshot.max_players_label.as_str(), 125.0, 16.0)));
        layers.push(place(5.0, 47.0, 124.0, 19.0, dark_combo("esub_players_max_combo", Combo::MaxPlayers, 124.0)));
        layers.push(place(5.0, 74.0, 100.0, 16.0, dark_hdr(self.snapshot.all_players_label.as_str(), 100.0, 16.0)));
        layers.push(place(
            5.0,
            91.0,
            100.0,
            25.0,
            bevel_btn(
                "esub_players_set_all",
                self.snapshot.set_all_players_label.as_str(),
                100.0,
                25.0,
                false,
                Some(Message::SetAllPlayers),
            ),
        ));

        match page {
            PlayerPage::Resources => {
                // Resources header & 5 columns (`editor_players.rs:633, 637`: x=145, w=290; cols x=145+c*55, w=55, y=50)
                layers.push(place(
                    145.0,
                    25.0,
                    290.0,
                    16.0,
                    dark_hdr(self.snapshot.resources_label.as_str(), 290.0, 16.0),
                ));
                for c in 0..5 {
                    layers.push(place(
                        145.0 + c as f32 * 55.0,
                        50.0,
                        55.0,
                        16.0,
                        dark_hdr(self.snapshot.resource_col_labels[c].as_str(), 55.0, 16.0),
                    ));
                    layers.push(place(
                        145.0 + c as f32 * 55.0,
                        74.0,
                        55.0,
                        24.0,
                        dark_cell(Cell::Resource(PlayerResource { row: 0, column: c }), 55.0, 24.0),
                    ));
                }

                // Start Epoch / End Epoch headers & All Players combos
                layers.push(place(
                    440.0,
                    50.0,
                    175.0,
                    16.0,
                    dark_hdr(self.snapshot.start_epoch_label.as_str(), 175.0, 16.0),
                ));
                layers.push(place(
                    620.0,
                    50.0,
                    175.0,
                    16.0,
                    dark_hdr(self.snapshot.end_epoch_label.as_str(), 175.0, 16.0),
                ));
                layers.push(place(
                    440.0,
                    74.0,
                    174.0,
                    19.0,
                    dark_combo("esub_players_start_epoch", Combo::Epoch(EpochField { row: 0, start: true }), 174.0),
                ));
                layers.push(place(
                    620.0,
                    74.0,
                    174.0,
                    19.0,
                    dark_combo("esub_players_end_epoch", Combo::Epoch(EpochField { row: 0, start: false }), 174.0),
                ));
            }
            PlayerPage::Players => {
                // Page 2 headers (`editor_players.rs:643-648`): Player, Civilization, CPU/Only, Shared/LOS
                layers.push(place(
                    145.0,
                    50.0,
                    175.0,
                    16.0,
                    ProbeWrap::new(
                        "esub_players_page2_body",
                        self.snapshot.page2_player_label.as_str(),
                        dark_hdr(self.snapshot.page2_player_label.as_str(), 175.0, 16.0),
                    )
                    .into(),
                ));
                layers.push(place(
                    325.0,
                    50.0,
                    175.0,
                    16.0,
                    dark_hdr(self.snapshot.page2_civ_label.as_str(), 175.0, 16.0),
                ));
                for (k, (x, y)) in [(505.0, 25.0), (505.0, 50.0), (560.0, 25.0), (560.0, 50.0)].into_iter().enumerate()
                {
                    layers.push(place(
                        x,
                        y,
                        48.0,
                        16.0,
                        dark_hdr(self.snapshot.page2_los_labels[k].as_str(), 48.0, 16.0),
                    ));
                }
                // Row 0 (`All Players`) civilization combo
                layers.push(place(
                    325.0,
                    74.0,
                    174.0,
                    19.0,
                    dark_combo("esub_players_civ", Combo::Civilization { row: 0 }, 174.0),
                ));
            }
            PlayerPage::Ai => {
                // AI Settings headers (`editor_players.rs:650-661`)
                for k in 0..9 {
                    let (x, y, w) = if k == 8 {
                        (570.0, 50.0, 175.0)
                    } else {
                        (158.0 + 50.0 * k as f32, if k % 2 == 0 { 50.0 } else { 25.0 }, 75.0)
                    };
                    let hdr_el: Element<'a, Message, R> = if k == 4 {
                        // Build/Repair uses `gU531930` (Tahoma 10)
                        let rect = Rectangle { x: 0.0, y: 0.0, width: w * sx, height: 16.0 * sy };
                        let inner: Element<'a, Message, R> = if let Some(placed) = text_layout.label(
                            self.snapshot.ai_headers[k].as_str(),
                            rect,
                            small_font,
                            0.0,
                            Align::Center,
                            false,
                            gold,
                        ) {
                            placed.width(Length::Fill).height(Length::Fill).into()
                        } else {
                            text(self.snapshot.ai_headers[k].as_str()).font(font).size(text_sz).color(gold).into()
                        };
                        container(inner)
                            .width(Length::Fill)
                            .height(Length::Fill)
                            .align_x(alignment::Horizontal::Center)
                            .align_y(alignment::Vertical::Center)
                            .style(move |_| container::Style {
                                background: Some(Background::Color(dark_bg)),
                                border: Border::default(),
                                ..container::Style::default()
                            })
                            .into()
                    } else {
                        dark_hdr(self.snapshot.ai_headers[k].as_str(), w, 16.0)
                    };
                    let wrapped = if k == 0 {
                        ProbeWrap::new("esub_players_ai_body", self.snapshot.ai_headers[0].as_str(), hdr_el).into()
                    } else {
                        hdr_el
                    };
                    layers.push(place(x, y, w, 16.0, wrapped));
                }
                // Row 0 (`All Players`): 8 checkboxes + slider + value label
                for k in 0..8 {
                    let el = check_icon("esub_players_ai_check", Check::ai(0, k));
                    layers.push(place(182.0 + 50.0 * k as f32, 74.0, 20.0, 20.0, el));
                }
                let citizens = SliderField::Citizens { row: 0 };
                layers.push(place(570.0, 74.0, 116.0, 20.0, horiz_slider(citizens)));
                layers.push(place(691.0, 74.0, 50.0, 20.0, percent(self.slider(citizens).value)));
            }
            PlayerPage::Tech | PlayerPage::Options => unreachable!(),
        }

        // Live visible player rows (`editor_players.rs:675, 859, 895`, `y = 130 + r * 26`)
        for (r, row_data) in self.snapshot.player_rows.iter().enumerate() {
            let y = 130.0 + r as f32 * 26.0;
            let row = row_data.row;
            layers.push(place(5.0, y, 100.0, 24.0, dark_label(row_data.title.as_str(), 100.0, 24.0)));
            let [cr, cg, cb] = row_data.color_rgb;
            let swatch = Color::from_rgb8(cr, cg, cb);
            let swatch_inner = container(Space::new().width(Length::Fill).height(Length::Fill))
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(swatch)),
                    border: Border::default(),
                    ..container::Style::default()
                })
                .into();
            // `EEUIBColor`: a left click the next colour, a right click the previous (on the release)
            let swatch = mouse_area(ProbeWrap::new(
                "esub_players_color",
                row_data.title.clone(),
                theme::bevel_frame(swatch_inner, 3.0, false),
            ))
            .on_release(Message::CycleColor { row, back: false })
            .on_right_release(Message::CycleColor { row, back: true });
            layers.push(place(110.0, y, 25.0, 25.0, swatch.into()));

            match page {
                PlayerPage::Resources => {
                    for column in 0..CAPPED_RESOURCES {
                        let cell = dark_cell(Cell::Resource(PlayerResource { row, column }), 55.0, 24.0);
                        layers.push(place(145.0 + column as f32 * 55.0, y, 55.0, 24.0, cell));
                    }
                    let start = Combo::Epoch(EpochField { row, start: true });
                    layers.push(place(440.0, y, 174.0, 19.0, dark_combo("esub_players_start_epoch", start, 174.0)));
                    let end = Combo::Epoch(EpochField { row, start: false });
                    layers.push(place(620.0, y, 174.0, 19.0, dark_combo("esub_players_end_epoch", end, 174.0)));
                }
                PlayerPage::Players => {
                    layers.push(place(145.0, y, 175.0, 20.0, dark_cell(Cell::Name { row }, 175.0, 20.0)));
                    let civ = dark_combo("esub_players_civ", Combo::Civilization { row }, 174.0);
                    layers.push(place(325.0, y, 174.0, 19.0, civ));
                    for (x, key, box_) in [
                        (519.0, "esub_players_cpu_only", Check::cpu_only(row)),
                        (574.0, "esub_players_shared_los", Check::shared_los(row)),
                    ] {
                        if self.snapshot.checks.contains_key(&box_) {
                            layers.push(place(x, y, 20.0, 20.0, check_icon(key, box_)));
                        }
                    }
                    let engine = Combo::Engine { row };
                    if self.snapshot.combos.contains_key(&engine) {
                        let engine = dark_combo("esub_players_engine", engine, 174.0);
                        layers.push(place(605.0, y, 174.0, 19.0, engine));
                    }
                }
                PlayerPage::Ai => {
                    if self.snapshot.checks.contains_key(&Check::ai(row, 0)) {
                        for k in 0..EE_SCREENS_SEPL_AI_COUNT {
                            let el = check_icon("esub_players_ai_check", Check::ai(row, k));
                            layers.push(place(182.0 + 50.0 * k as f32, y, 20.0, 20.0, el));
                        }
                        let citizens = SliderField::Citizens { row };
                        layers.push(place(570.0, y, 116.0, 20.0, horiz_slider(citizens)));
                        layers.push(place(691.0, y, 50.0, 20.0, percent(self.slider(citizens).value)));
                    }
                }
                PlayerPage::Tech | PlayerPage::Options => unreachable!(),
            }
        }
    }
}
