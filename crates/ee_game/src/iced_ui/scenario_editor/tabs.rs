//! The controls of the open tab.

use super::*;

impl ScenarioEditorScreen {
    fn widget_skin(&self, sy: f32) -> EditorWidgetSkin {
        EditorWidgetSkin {
            font: theme::sans(iced_core::font::Weight::Normal),
            text_size: (12.0 * sy).clamp(10.0, 18.0),
            row_height: (22.0 * sy).clamp(18.0, 32.0),
            indent_px: (12.0 * sy).clamp(8.0, 20.0),
            ..EditorWidgetSkin::default()
        }
    }
}

impl ScenarioEditorScreen {
    pub(super) fn push_tab_controls<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        sx: f32,
        sy: f32,
    ) {
        let place = |x: f32, y: f32, w: f32, h: f32, el: Element<'a, Message, R>| -> Element<'a, Message, R> {
            place_rect(Rectangle { x: x * sx, y: y * sy, width: w * sx, height: h * sy }, el)
        };
        let font = theme::sans(iced_core::font::Weight::Normal);
        let text_sz = (11.0 * sy).clamp(8.5, 16.0);
        let gold = Color::from_rgb8(255, 248, 32);
        let dark_bg = Color::from_rgba(0.0, 0.0, 0.0, 0.40);
        let radio_on = &self.assets.chrome.controls.radio.checked;
        let radio_off = &self.assets.chrome.controls.radio.unchecked;
        let arrow = &self.assets.chrome.controls.combo.arrow;

        let make_header = |caption: &'a str| -> Element<'a, Message, R> {
            container(text(caption).font(font).size(text_sz).color(gold))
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

        // the toolkit's closed combo box: its bevelled box and the 19-pixel arrow (as the Players tab's)
        let make_combo = |value: &'a str| -> Element<'a, Message, R> {
            let line = container(text(value).font(font).size(text_sz).color(gold))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_y(alignment::Vertical::Center)
                .padding([0.0, 1.0 * sx]);
            editor_subscreens::closed_combo(line.into(), dark_bg, arrow, (sx, sy))
        };

        // a white-on-black box (`editor_map.rs` `number_box`: background 1.0, white text)
        let make_white_box = |value: &'a str| -> Element<'a, Message, R> {
            container(text(value).font(font).size(text_sz).color(Color::WHITE))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_y(alignment::Vertical::Center)
                .padding([0.0, 3.0 * sx])
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::BLACK)),
                    border: Border::default(),
                    ..container::Style::default()
                })
                .into()
        };

        match self.snapshot.active_tab {
            EditorTab::Map | EditorTab::Tech => {
                // the tab's controls where and while the toolkit shows them (`editor_map.rs`; the radios switch
                // which): labels, combo boxes, the three radios, the number boxes and Create Map
                for c in &self.snapshot.map_controls {
                    let [l, t, r, b] = c.rect;
                    let (w, h) = (r - l, b - t);
                    let el: Element<'a, Message, R> = match c.row {
                        MapRow::Create => continue,
                        MapRow::DrawnSeed => make_white_box(c.text.as_str()),
                        MapRow::ChoiceLabel(_) | MapRow::LevelLabel(_) => make_header(c.text.as_str()),
                        MapRow::Choice(choice) => combo_button_el(
                            "se_map_combo",
                            EditorCombo::Map(choice),
                            c.text.as_str(),
                            make_combo(c.text.as_str()),
                        ),
                        MapRow::Mode(mode) => {
                            let icon = if mode == self.snapshot.map_mode { radio_on } else { radio_off };
                            let lbl = container(text(c.text.as_str()).font(font).size(text_sz).color(gold))
                                .width(Length::Fill)
                                .height(Length::Fill)
                                .align_y(alignment::Vertical::Center)
                                .padding([0.0, 3.0 * sx])
                                .style(move |_| container::Style {
                                    background: Some(Background::Color(dark_bg)),
                                    border: Border::default(),
                                    ..container::Style::default()
                                });
                            let shown = Stack::with_children(vec![
                                theme::place(
                                    image::Image::new(icon.clone()).content_fit(ContentFit::Fill),
                                    0.0,
                                    2.0 * sy,
                                    Length::Fixed(16.0 * sx),
                                    Length::Fixed(16.0 * sy),
                                ),
                                theme::place(lbl, 20.0 * sx, 0.0, Length::Fixed(80.0 * sx), Length::Fixed(19.0 * sy)),
                            ])
                            .width(Length::Fill)
                            .height(Length::Fill)
                            .into();
                            press_el("se_map_radio", c.text.as_str(), shown, Message::SelectMapMode(mode))
                        }
                        MapRow::Edit(edit) => {
                            let shown = make_white_box(c.text.as_str());
                            let shown = theme::bevel_frame(shown, 2.0, true);
                            let typed = move |text| Message::EditText(edit, text);
                            editor_subscreens::typing_layer(shown, c.text.as_str(), text_sz, h * sy, typed, None)
                        }
                    };
                    let (w, h) = match c.row {
                        MapRow::Mode(_) => (100.0, 20.0),
                        MapRow::Choice(_) => (w, 19.0),
                        _ => (w, h),
                    };
                    layers.push(place(l, t, w, h, el));
                }

                // Create Map button (`editor_map.rs`: x=25, y=699, w=260, h=21, black fill + gray border; its
                // `ButtonUp` makes the map)
                let create_btn = FlatButton::new(
                    FlatButtonSkin {
                        background: Color::BLACK,
                        pressed_background: Color::from_rgba(0.15, 0.15, 0.15, 0.95),
                        border_color: Color::from_rgb8(130, 130, 130),
                        font,
                        text_size: text_sz,
                        text_color: Color::WHITE,
                        focus_color: theme::BUTTON_FOCUS_COLOR,
                    },
                    "se_btn_create_map",
                    self.snapshot.map_create_label.as_str(),
                )
                .on_press(Message::CreateMap);
                let [l, t, r, b] = MapRow::Create.bounds();
                layers.push(place(l, t, r - l + 1., b - t + 1., create_btn.into()));
            }
            EditorTab::Terrain => {
                let text_layout = TextLayout {
                    fonts: &self.fonts,
                    window_height: sy * DESIGN.height,
                    designed_height: DESIGN.height,
                };
                // `gSeplScreenFont`'s small font (`EE_SCREENS_SEFMX_FONT_SMALL`: `gU531930`, the game's Arial 10)
                let small_font = ControlFont::global(FONT_ARIAL10);
                let yellow_sel = Color::from_rgb8(255, 255, 0);

                // Brush Size (`editor_brush.rs`: x=5, y=616)
                self.push_brush_group::<R>(layers, sx, sy, font, text_sz);

                // Terrain / Bulldozer radio buttons (`editor_terrain.rs`: x=115, y=621 and 645; 20x20 radio bitmap
                // at x=115..135, dark label box at x=135..240, height=20)
                for (i, (mode, key)) in [
                    (TerrainPaintMode::Terrain, "se_terrain_mode_paint"),
                    (TerrainPaintMode::Bulldozer, "se_terrain_mode_bulldozer"),
                ]
                .into_iter()
                .enumerate()
                {
                    let label = self.snapshot.terrain_mode_labels[i].as_str();
                    let active = self.snapshot.terrain_mode == mode;
                    let icon = if active { radio_on } else { radio_off };
                    let y = 621.0 + i as f32 * 24.0;
                    let rect = Rectangle { x: 0.0, y: 0.0, width: 125.0 * sx, height: 20.0 * sy };
                    let bg_row = row![
                        image::Image::new(icon.clone())
                            .width(Length::Fixed(20.0 * sx))
                            .height(Length::Fixed(20.0 * sy))
                            .content_fit(ContentFit::Fill),
                        container(Space::new().width(Length::Fill).height(Length::Fill))
                            .width(Length::Fill)
                            .height(Length::Fill)
                            .style(move |_| container::Style {
                                background: Some(Background::Color(dark_bg)),
                                border: Border::default(),
                                ..container::Style::default()
                            }),
                    ]
                    .width(Length::Fill)
                    .height(Length::Fill);
                    let content: Element<'_, Message, R> = if let Some(placed) =
                        text_layout.toggle(label, rect, small_font, 0.0, ToggleBox::column(sx), gold)
                    {
                        Stack::with_children(vec![
                            bg_row.into(),
                            placed.width(Length::Fill).height(Length::Fill).into(),
                        ])
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .into()
                    } else {
                        row![
                            image::Image::new(icon.clone())
                                .width(Length::Fixed(20.0 * sx))
                                .height(Length::Fixed(20.0 * sy))
                                .content_fit(ContentFit::Fill),
                            container(text(label).font(font).size(text_sz).color(gold))
                                .width(Length::Fill)
                                .height(Length::Fill)
                                .align_y(alignment::Vertical::Center)
                                .padding([0.0, 3.0 * sx])
                                .style(move |_| container::Style {
                                    background: Some(Background::Color(dark_bg)),
                                    border: Border::default(),
                                    ..container::Style::default()
                                }),
                        ]
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .into()
                    };
                    let btn = button(content)
                        .padding(0)
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .style(|_, _| button::Style {
                            background: None,
                            border: Border::default(),
                            ..button::Style::default()
                        })
                        .on_press(Message::SelectTerrainMode(mode));
                    layers.push(place(115.0, y, 125.0, 20.0, ProbeWrap::new(key, label.to_string(), btn).into()));
                }

                if !crate::editor::editor_terrain::TerrainRow::Types.visible(self.snapshot.terrain_mode) {
                    return;
                }
                // Toolkit `UIListBox` header with `toolkit_text`
                let make_tk_header = |caption: &'a str, w: f32| -> Element<'a, Message, R> {
                    let hrect = Rectangle { x: 0.0, y: 0.0, width: w * sx, height: 11.0 * sy };
                    let inner: Element<'a, Message, R> = if let Some(placed) =
                        text_layout.label(caption, hrect, small_font, 0.0, Align::Center, false, gold)
                    {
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

                // Toolkit `UIScrollBar` placed inside the list box at `x = right - 20` (`w = 19`, overlapping the
                // inner pixel of the right 2px bevel): normal up arrow, thumb, transparent track, normal down arrow.
                // a list's scroll bar (the toolkit's: its thumb, arrows, slider and wheel); `top` the bar's design top
                let make_scrollbar = |list: TerrainList, top: f32| -> Element<'_, Message, R> {
                    let scroll = self.snapshot.list_scroll.get(&EditorList::Terrain(list));
                    let art = BarArt {
                        up: &self.assets.chrome.scroll_up_normal,
                        thumb: &self.assets.chrome.scroll_thumb,
                        down: &self.assets.chrome.scroll_down_normal,
                    };
                    list_scroll::view_bar(
                        art,
                        scroll,
                        (19.0, 81.0 * sy),
                        top,
                        (sx, sy),
                        scrolled(EditorList::Terrain(list)),
                    )
                };

                // Terrain Type list (`editor_terrain.rs`: header x=250, y=621, w=200, h=11; list y=636, h=85;
                // 2px sunken bevel wraps the list, scrollbar overlays x = 200 - 20..199)
                layers.push(place(
                    250.0,
                    621.0,
                    200.0,
                    11.0,
                    make_tk_header(self.snapshot.terrain_type_header.as_str(), 200.0),
                ));
                let row_h = 16.0 * sy;
                let row_font = {
                    let f = ControlFont::global(FONT_ARIAL10);
                    self.fonts.get(f.face, f.px, f.bold)
                };
                let mut rows: Vec<Element<'_, Message, R>> = Vec::with_capacity(self.snapshot.terrain_palette.len());
                let window = self
                    .snapshot
                    .list_scroll
                    .get(&EditorList::Terrain(TerrainList::Types))
                    .map(|l| l.window(self.snapshot.terrain_palette.len()))
                    .unwrap_or(0..self.snapshot.terrain_palette.len());
                for item in &self.snapshot.terrain_palette[window] {
                    let is_sel = self.snapshot.selected_terrain == Some(item.id);
                    let border = if is_sel {
                        Border { color: yellow_sel, width: 1.0, radius: 0.0.into() }
                    } else {
                        Border::default()
                    };
                    let row_content: Element<'_, Message, R> = if let Some(ref tf) = row_font {
                        let mut glyphs = Vec::new();
                        let baseline = tf.ascent() as f32 + 1.0;
                        tf.place(item.label.as_str(), 16.0 * sx, baseline, &mut glyphs);
                        tf.text(glyphs, gold).width(Length::Fill).height(Length::Fill).into()
                    } else {
                        container(text(item.label.as_str()).font(font).size(text_sz).color(gold))
                            .padding([0.0, 16.0 * sx])
                            .width(Length::Fill)
                            .height(Length::Fill)
                            .align_y(alignment::Vertical::Center)
                            .into()
                    };
                    // The original list reserves the first sixteen design pixels of each line for the texture.
                    let row_content = if let Some(Some(handle)) = self.snapshot.terrain_thumbnails.get(item.id as usize)
                    {
                        let icon = image::Image::new(handle.clone())
                            .width(Length::Fixed(16. * sx))
                            .height(Length::Fixed(row_h))
                            .content_fit(ContentFit::Fill);
                        Stack::with_children(vec![row_content, icon.into()])
                            .width(Length::Fill)
                            .height(Length::Fill)
                            .into()
                    } else {
                        row_content
                    };
                    let b = button(row_content)
                        .width(Length::Fill)
                        .height(Length::Fixed(row_h))
                        .padding(0)
                        .style(move |_, _| button::Style {
                            background: None,
                            text_color: gold,
                            border,
                            ..button::Style::default()
                        })
                        .on_press(Message::SelectTerrain(item.id));
                    rows.push(b.into());
                }
                let type_rows = container(column(rows).spacing(0.0).width(Length::Fill).height(Length::Fill))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(dark_bg)),
                        border: Border::default(),
                        ..container::Style::default()
                    });
                let type_bevel = theme::bevel_frame(
                    row![type_rows, Space::new().width(Length::Fixed(18.0))]
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .into(),
                    2.0,
                    true,
                );
                let list_el: Element<'_, Message, R> = Stack::with_children(vec![
                    type_bevel,
                    theme::place(
                        make_scrollbar(TerrainList::Types, 638.0),
                        200.0 * sx - 20.0,
                        2.0,
                        Length::Fixed(19.0),
                        Length::Fixed(81.0 * sy),
                    ),
                ])
                .width(Length::Fill)
                .height(Length::Fill)
                .into();
                layers.push(place(
                    250.0,
                    636.0,
                    200.0,
                    85.0,
                    ProbeWrap::new(
                        "se_terrain_palette",
                        self.snapshot.terrain_type_header.clone(),
                        list_scroll::with_wheel(list_el, scrolled(EditorList::Terrain(TerrainList::Types))),
                    )
                    .into(),
                ));

                // Terrain Color list (header x=455, y=621,
                // w=120, h=11; list y=636, h=85; discrete vertical color swatches drawn FIRST, then `0.4` dark
                // overlay `C_BASE_DRAW` drawn ON TOP, then selection frame; 2px sunken bevel + scrollbar)
                layers.push(place(
                    455.0,
                    621.0,
                    120.0,
                    11.0,
                    make_tk_header(self.snapshot.terrain_color_header.as_str(), 120.0),
                ));
                let swatch_area_w = (120.0 * sx - 4.0 - 20.0).max(1.0);
                let mut swatch_rows: Vec<Element<'_, Message, R>> =
                    Vec::with_capacity(self.snapshot.terrain_color_ramps.len());
                let color_window = self
                    .snapshot
                    .list_scroll
                    .get(&EditorList::Terrain(TerrainList::Colours))
                    .map(|l| l.window(self.snapshot.terrain_color_ramps.len()))
                    .unwrap_or(0..self.snapshot.terrain_color_ramps.len());
                let color_top = color_window.start;
                for (line, ramp) in
                    self.snapshot.terrain_color_ramps.iter().enumerate().skip(color_top).take(color_window.len())
                {
                    let colors = ramp.len();
                    if colors == 0 {
                        swatch_rows.push(Space::new().width(Length::Fill).height(Length::Fixed(row_h)).into());
                        continue;
                    }
                    let col_w = ((swatch_area_w / colors as f32) as u32).max(1) as f32;
                    let mut cells: Vec<Element<'_, Message, R>> = Vec::with_capacity(colors);
                    for c in ramp {
                        let rgb = Color::from_rgb(c[0].clamp(0.0, 1.0), c[1].clamp(0.0, 1.0), c[2].clamp(0.0, 1.0));
                        cells.push(
                            container(Space::new().width(Length::Fill).height(Length::Fill))
                                .width(Length::Fixed(col_w))
                                .height(Length::Fixed(row_h))
                                .style(move |_| container::Style {
                                    background: Some(Background::Color(rgb)),
                                    border: Border::default(),
                                    ..container::Style::default()
                                })
                                .into(),
                        );
                    }
                    // a click on a line selects it (`EESEUITerrainColorLB`'s line)
                    let cells = row(cells).spacing(0.0).width(Length::Fill).height(Length::Fixed(row_h));
                    let cells = button(cells)
                        .padding(0)
                        .width(Length::Fill)
                        .height(Length::Fixed(row_h))
                        .style(|_, _| button::Style { background: None, ..button::Style::default() })
                        .on_press(Message::SelectTerrainColor(line));
                    swatch_rows.push(cells.into());
                }
                let mut color_stack: Vec<Element<'_, Message, R>> = vec![
                    column(swatch_rows).spacing(0.0).width(Length::Fill).height(Length::Fill).into(),
                    // `C_BASE_DRAW` 0.4 dark overlay ON TOP of the color swatches (~0.6x brightness)
                    container(Space::new().width(Length::Fill).height(Length::Fill))
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .style(move |_| container::Style {
                            background: Some(Background::Color(dark_bg)),
                            border: Border::default(),
                            ..container::Style::default()
                        })
                        .into(),
                ];
                if let Some(sel_idx) = self.snapshot.selected_terrain_color.filter(|&i| i >= color_top) {
                    let sel_y = (sel_idx - color_top) as f32 * row_h;
                    if sel_y < 81.0 * sy {
                        let sel_frame = container(Space::new().width(Length::Fill).height(Length::Fill))
                            .width(Length::Fill)
                            .height(Length::Fill)
                            .style(move |_| container::Style {
                                background: None,
                                border: Border { color: yellow_sel, width: 1.0, radius: 0.0.into() },
                                ..container::Style::default()
                            });
                        color_stack.push(theme::place(sel_frame, 0.0, sel_y, Length::Fill, Length::Fixed(row_h)));
                    }
                }
                let color_inner = Stack::with_children(color_stack).width(Length::Fill).height(Length::Fill);
                let color_bevel = theme::bevel_frame(
                    row![color_inner, Space::new().width(Length::Fixed(18.0))]
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .into(),
                    2.0,
                    true,
                );
                let color_box = Stack::with_children(vec![
                    color_bevel,
                    theme::place(
                        make_scrollbar(TerrainList::Colours, 638.0),
                        120.0 * sx - 20.0,
                        2.0,
                        Length::Fixed(19.0),
                        Length::Fixed(81.0 * sy),
                    ),
                ])
                .width(Length::Fill)
                .height(Length::Fill)
                .into();
                let color_box = list_scroll::with_wheel(color_box, scrolled(EditorList::Terrain(TerrainList::Colours)));
                layers.push(place(455.0, 636.0, 120.0, 85.0, color_box));

                if let Some(handle) = &self.snapshot.terrain_preview {
                    let [x, y, r, b] = crate::editor::editor_terrain::TerrainRow::Preview.bounds();
                    let preview = image::Image::new(handle.clone())
                        .content_fit(ContentFit::Fill)
                        .width(Length::Fill)
                        .height(Length::Fill);
                    layers.push(place(x, y, r - x + 1., b - y + 1., preview.into()));
                } else {
                    // Keep a neutral swatch for missing textures.
                    let swatch = container(Space::new().width(Length::Fill).height(Length::Fill))
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .style(|_| container::Style {
                            background: Some(Background::Color(Color::from_rgb8(115, 130, 110))),
                            ..container::Style::default()
                        });
                    layers.push(place(584.0, 647.0, 64.0, 64.0, swatch.into()));
                }
            }
            EditorTab::Elevation => {
                let text_layout = TextLayout {
                    fonts: &self.fonts,
                    window_height: sy * DESIGN.height,
                    designed_height: DESIGN.height,
                };
                // `gSeplScreenFont`'s small font and `gU531934` (the editor's global fonts)
                let small_font = ControlFont::global(FONT_ARIAL10);
                let med_font = ControlFont::global(FONT_ARIAL12);

                // Brush Size (`editor_brush.rs`: x=5, y=616)
                self.push_brush_group::<R>(layers, sx, sy, font, text_sz);

                // 3 vertical elevation radios (`editor_elevation.rs:102-131`: x=130, y=616, w=140, h=20, +1px gap;
                // `gU531934` Tahoma 12, `LABEL_BG = 0.4` dark bg right of 20x20 radio bitmap)
                for (i, tool) in ElevationTool::ALL.into_iter().enumerate() {
                    let label = self.snapshot.elevation_tool_labels[i].as_str();
                    let active = self.snapshot.elevation_tool == tool;
                    let icon = if active { radio_on } else { radio_off };
                    let [x, y, w, h] = ElevationRow::Radio(tool).bounds();
                    let rect = Rectangle { x: 0.0, y: 0.0, width: w * sx, height: h * sy };
                    let bg_row = row![
                        image::Image::new(icon.clone())
                            .width(Length::Fixed(20.0 * sx))
                            .height(Length::Fixed(20.0 * sy))
                            .content_fit(ContentFit::Fill),
                        container(Space::new().width(Length::Fill).height(Length::Fill))
                            .width(Length::Fill)
                            .height(Length::Fill)
                            .style(move |_| container::Style {
                                background: Some(Background::Color(dark_bg)),
                                border: Border::default(),
                                ..container::Style::default()
                            }),
                    ]
                    .width(Length::Fill)
                    .height(Length::Fill);
                    let content: Element<'_, Message, R> = if let Some(placed) =
                        text_layout.toggle(label, rect, med_font, 0.0, ToggleBox::column(sx), gold)
                    {
                        Stack::with_children(vec![
                            bg_row.into(),
                            placed.width(Length::Fill).height(Length::Fill).into(),
                        ])
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .into()
                    } else {
                        row![
                            image::Image::new(icon.clone())
                                .width(Length::Fixed(20.0 * sx))
                                .height(Length::Fixed(20.0 * sy))
                                .content_fit(ContentFit::Fill),
                            container(text(label).font(font).size(text_sz).color(gold))
                                .width(Length::Fill)
                                .height(Length::Fill)
                                .align_y(alignment::Vertical::Center)
                                .padding([0.0, 3.0 * sx])
                                .style(move |_| container::Style {
                                    background: Some(Background::Color(dark_bg)),
                                    border: Border::default(),
                                    ..container::Style::default()
                                }),
                        ]
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .into()
                    };
                    let btn = button(content)
                        .padding(0)
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .style(|_, _| button::Style {
                            background: None,
                            border: Border::default(),
                            ..button::Style::default()
                        })
                        .on_press(Message::SelectElevationTool(tool));
                    layers.push(place(x, y, w, h, ProbeWrap::new(tool.probe_key(), label.to_string(), btn).into()));
                }

                // Terrain & Elevation headers (`editor_elevation.rs:141-145`: x=280, y=616/628, w=60, h=11)
                let make_elev_hdr = |caption: &'a str, w: f32, h: f32| -> Element<'a, Message, R> {
                    let hrect = Rectangle { x: 0.0, y: 0.0, width: w * sx, height: h * sy };
                    let inner: Element<'a, Message, R> = if let Some(placed) =
                        text_layout.label(caption, hrect, small_font, 0.0, Align::Center, false, gold)
                    {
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
                let tool = self.snapshot.elevation_tool;
                if ElevationRow::Value.visible(tool) {
                    for (row, caption) in [
                        (ElevationRow::Terrain, self.snapshot.elevation_title.as_str()),
                        (ElevationRow::Elevation, self.snapshot.strength_title.as_str()),
                    ] {
                        let [x, y, w, h] = row.bounds();
                        layers.push(place(x, y, w, h, make_elev_hdr(caption, w, h)));
                    }

                    // The inset track begins inside the two-pixel bevel.
                    let [slider_x, outer_y, slider_w, outer_h] = ElevationRow::Slider(tool).bounds();
                    let slider_y = outer_y + 2.0;
                    let slider_h = outer_h - 3.0;
                    let track = container(Space::new().width(Length::Fill).height(Length::Fill))
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .style(move |_| container::Style {
                            background: Some(Background::Color(dark_bg)),
                            border: Border::default(),
                            ..container::Style::default()
                        });
                    let track_bevel = theme::bevel_frame(track.into(), 2.0, true);
                    let [_, thumb_top, _, thumb_bottom] = self.snapshot.elevation_slider_thumb;
                    let thumb = (thumb_top as f32, thumb_bottom as f32);
                    let thumb_y = (thumb.0 - slider_y) * sy;
                    let input = EditorSliderInput::new(
                        "se_elevation_slider",
                        self.snapshot.elevation_slider_value.to_string(),
                        thumb,
                        (sx, sy),
                        move |p| Message::SliderDrag { tool, y: p.y as i32 },
                        move |p| Message::SliderRelease { tool, y: p.y as i32 },
                    )
                    .vertical();
                    let slider_el = Stack::with_children(vec![
                        track_bevel,
                        theme::place(
                            image::Image::new(self.assets.chrome.scroll_thumb.clone())
                                .width(Length::Fixed(20.0 * sx))
                                .height(Length::Fixed(20.0 * sy))
                                .content_fit(ContentFit::Fill),
                            0.0,
                            thumb_y,
                            Length::Fixed(20.0 * sx),
                            Length::Fixed(20.0 * sy),
                        ),
                        input.into(),
                    ])
                    .width(Length::Fill)
                    .height(Length::Fill);
                    layers.push(place(slider_x, slider_y, slider_w, slider_h, slider_el.into()));

                    let [x, y, w, h] = ElevationRow::Value.bounds();
                    layers.push(place(x, y, w, h, make_elev_hdr(self.snapshot.strength_value_text.as_str(), w, h)));
                }
            }
            EditorTab::Units | EditorTab::Groups => {
                let text_layout = TextLayout {
                    fonts: &self.fonts,
                    window_height: sy * DESIGN.height,
                    designed_height: DESIGN.height,
                };
                let med_font = ControlFont::global(FONT_ARIAL12);
                let sel_blue = Color::from_rgb8(0, 0, 255);
                let combo_arrow = &self.assets.chrome.controls.combo.arrow;

                let status = &self.snapshot.unit_status;
                if status.shown {
                    use crate::editor::editor_unit::status::UnitStatus;
                    let art = &self.assets.chrome.unit_art;
                    let picture = |handle| {
                        image::Image::new(handle)
                            .width(Length::Fill)
                            .height(Length::Fill)
                            .content_fit(ContentFit::Fill)
                            .into()
                    };
                    if let Some(handle) = status.portrait.icon_id.and_then(|id| art.portrait(id)) {
                        layers.push(place(6.0, 619.0, 31.0, 31.0, picture(handle)));
                    }
                    let progress = status.portrait.progress;
                    if progress.training.is_some() || progress.improvement.is_some() {
                        layers.push(place(
                            6.0,
                            619.0,
                            31.0,
                            31.0,
                            ee_iced::PortraitProgressOverlay::new(progress.training, progress.improvement).into(),
                        ));
                    }
                    let name = text(status.name.as_str()).font(font).size(12.0 * sy).color(Color::BLACK);
                    layers.push(place(
                        40.0,
                        619.0,
                        200.0,
                        15.0,
                        ProbeWrap::new("se_unit_name", status.name.clone(), name).into(),
                    ));
                    for (row, bar) in status.bars.iter().enumerate() {
                        if let Some(bar) = bar {
                            let bar = bar.widget(&art.icons, font, sy, Color::BLACK, Color::WHITE);
                            layers.push(place(6.0, 656.0 + row as f32 * 37.0, 51.0, 35.0, bar.into()));
                        }
                    }
                    if status.rows[5..].iter().any(Option::is_some) {
                        let title =
                            text(self.snapshot.armor_title.as_str()).font(font).size(12.0 * sy).color(Color::BLACK);
                        layers.push(place(156.0, 634.0, 85.0, 17.0, title.into()));
                    }
                    for (row, stat) in status.rows.iter().enumerate() {
                        let Some(stat) = stat else { continue };
                        let [x, y, w] = UnitStatus::row_rect(row).map(|n| n as f32);
                        if let Some(handle) = stat.icon.and_then(|id| art.icons.get(&id)) {
                            layers.push(place(x, y, 17.0, 17.0, picture(handle.clone())));
                        }
                        let label = text(stat.value.as_str())
                            .font(font)
                            .size(12.0 * sy)
                            .color(Color::BLACK)
                            .width(Length::Fill)
                            .align_x(iced_core::alignment::Horizontal::Right);
                        layers.push(place(
                            x + 19.0,
                            y,
                            w,
                            17.0,
                            ProbeWrap::new("se_unit_stat", stat.value.clone(), label).into(),
                        ));
                    }
                }

                let cargo = &self.snapshot.cargo;
                if cargo.shown {
                    let caption =
                        container(text(self.snapshot.cargo_title.as_str()).font(font).size(14.0 * sy).color(gold))
                            .width(Length::Fill)
                            .height(Length::Fill)
                            .style(move |_| container::Style {
                                background: Some(Background::Color(dark_bg)),
                                ..Default::default()
                            });
                    layers.push(place(260.0, 613.0, 225.0, 16.0, caption.into()));
                    let scroll = list_scroll::ListTrack::CARGO.window(cargo.top, cargo.labels.len());
                    let mut rows = Vec::new();
                    for line in scroll.window(cargo.labels.len()) {
                        let name = &cargo.labels[line];
                        let selected = cargo.selected == Some(line);
                        let row = button(text(name.as_str()).font(font).size(14.0 * sy).color(gold))
                            .width(Length::Fill)
                            .height(Length::Fixed(17.0 * sy))
                            .padding(0)
                            .style(move |_, _| button::Style {
                                background: selected.then_some(Background::Color(sel_blue)),
                                text_color: gold,
                                ..button::Style::default()
                            })
                            .on_press(Message::SelectCargo(line));
                        rows.push(ProbeWrap::new("se_cargo_row", name.clone(), row).into());
                    }
                    let body = container(column(rows).spacing(0.0).width(Length::Fill).height(Length::Fill))
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .padding(3)
                        .style(move |_| container::Style {
                            background: Some(Background::Color(dark_bg)),
                            ..Default::default()
                        });
                    let mut parts = vec![theme::bevel_frame(body.into(), 3.0, true)];
                    if scroll.thumb.is_some() {
                        let art = BarArt {
                            up: &self.assets.chrome.scroll_up_normal,
                            thumb: &self.assets.chrome.scroll_thumb,
                            down: &self.assets.chrome.scroll_down_normal,
                        };
                        let bar = list_scroll::view_bar(
                            art,
                            Some(&scroll),
                            (20.0, 93.0 * sy),
                            636.0,
                            (sx, sy),
                            scrolled(EditorList::Cargo),
                        );
                        parts.push(theme::place(
                            bar,
                            201.0 * sx,
                            3.0 * sy,
                            Length::Fixed(20.0 * sx),
                            Length::Fixed(93.0 * sy),
                        ));
                    }
                    let list = Stack::with_children(parts).width(Length::Fill).height(Length::Fill);
                    layers.push(place(
                        260.0,
                        633.0,
                        225.0,
                        99.0,
                        list_scroll::with_wheel(list.into(), scrolled(EditorList::Cargo)),
                    ));
                    let remove = FlatButton::new(
                        FlatButtonSkin {
                            background: Color::BLACK,
                            pressed_background: Color::from_rgb(0.15, 0.15, 0.15),
                            border_color: Color::from_rgb8(130, 130, 130),
                            font,
                            text_size: 14.0 * sy,
                            text_color: Color::WHITE,
                            focus_color: theme::BUTTON_FOCUS_COLOR,
                        },
                        "se_remove_cargo",
                        self.snapshot.cargo_remove.as_str(),
                    )
                    .on_press(Message::RemoveCargo);
                    layers.push(place(486.0, 707.0, 100.0, 25.0, remove.into()));
                }

                // 1. Left vertical panel background (`scenunit.png`, 0..224, 0..606)
                layers.push(place(
                    0.0,
                    0.0,
                    224.0,
                    606.0,
                    image::Image::new(self.assets.chrome.unit_panel_bg.clone())
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .content_fit(ContentFit::Fill)
                        .into(),
                ));

                // Two 37px-wide cells overlap by two pixels at each 35px step.
                for (i, palette) in UnitPalette::ALL.into_iter().enumerate() {
                    let active = self.snapshot.unit_type_mode == palette;
                    let icon = if active {
                        &self.assets.chrome.unit_type_icons[i].1
                    } else {
                        &self.assets.chrome.unit_type_icons[i].0
                    };
                    let shown = image::Image::new(icon.clone())
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .content_fit(ContentFit::Fill);
                    let el = press_el("se_unit_type", "", shown.into(), Message::SelectUnitPalette(palette));
                    layers.push(place(i as f32 * 35.0, 0.0, 37.0, 25.0, el));
                }

                // Helper for full-width dark-bg radio button (`editor_unit.rs:285`: font height ~20, bg=0.4)
                let make_unit_radio = |caption: &'a str, active: bool, w: f32| -> Element<'a, Message, R> {
                    let icon = if active { radio_on } else { radio_off };
                    let r_rect = Rectangle { x: 0.0, y: 0.0, width: w * sx, height: 20.0 * sy };
                    let bg_row = container(
                        row![
                            image::Image::new(icon.clone())
                                .width(Length::Fixed(20.0 * sx))
                                .height(Length::Fixed(20.0 * sy))
                                .content_fit(ContentFit::Fill),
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
                    if let Some(placed) =
                        text_layout.toggle(caption, r_rect, med_font, 0.0, ToggleBox::column(sx), gold)
                    {
                        Stack::with_children(vec![
                            bg_row.into(),
                            placed.width(Length::Fill).height(Length::Fill).into(),
                        ])
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .into()
                    } else {
                        bg_row.into()
                    }
                };

                // 3. World Player / Players radios (`editor_unit.rs:333-336`: x=0, y=30 & 51, w=140, h=20)
                let s = &self.snapshot;
                for (y, label, filter) in [
                    (30.0, s.unit_world_label.as_str(), UnitFilter::World),
                    (51.0, s.unit_players_label.as_str(), UnitFilter::Players),
                ] {
                    let radio = make_unit_radio(label, filter.checked(s.unit_filters), 140.0);
                    let radio = press_el("se_unit_owner_radio", label, radio, Message::SelectUnitFilter(filter));
                    layers.push(place(0.0, y, 140.0, 20.0, radio));
                }

                // 4. Only player-owned units need an owner combo.
                if !s.unit_filters.world {
                    let active_player_name =
                        self.snapshot.players.get(self.snapshot.active_player).map(String::as_str).unwrap_or("");
                    let p_box_rect = Rectangle {
                        x: 0.0,
                        y: 0.0,
                        width: (140.0 * sx - 19.0 * sx - 4.0).max(1.0),
                        height: (19.0 * sy - 4.0).max(1.0),
                    };
                    let p_lbl: Element<'_, Message, R> = if let Some(placed) =
                        text_layout.label(active_player_name, p_box_rect, med_font, 0.0, Align::Left, false, gold)
                    {
                        placed.width(Length::Fill).height(Length::Fill).into()
                    } else {
                        text(active_player_name).font(font).size(text_sz).color(gold).into()
                    };
                    let p_combo = editor_subscreens::closed_combo(p_lbl, dark_bg, combo_arrow, (sx, sy));
                    let p_combo = combo_button_el("se_player_combo", EditorCombo::Player, active_player_name, p_combo);
                    layers.push(place(0.0, 72.0, 140.0, 19.0, p_combo));
                }

                // 5. Sort label (`editor_unit.rs:338`: x=145, y=30, w=67, h=16) & Alpha/Epoch/Family radios
                let sort_rect = Rectangle { x: 0.0, y: 0.0, width: 67.0 * sx, height: 16.0 * sy };
                let sort_lbl: Element<'_, Message, R> = if let Some(placed) = text_layout.label(
                    self.snapshot.unit_sort_label.as_str(),
                    sort_rect,
                    med_font,
                    0.0,
                    Align::Left,
                    false,
                    gold,
                ) {
                    placed.width(Length::Fill).height(Length::Fill).into()
                } else {
                    text(self.snapshot.unit_sort_label.as_str()).font(font).size(text_sz).color(gold).into()
                };
                layers.push(place(
                    145.0,
                    30.0,
                    67.0,
                    16.0,
                    container(sort_lbl)
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .style(move |_| container::Style {
                            background: Some(Background::Color(dark_bg)),
                            border: Border::default(),
                            ..container::Style::default()
                        })
                        .into(),
                ));
                for (i, filter) in UnitFilter::SORTS.into_iter().enumerate() {
                    let label = self.snapshot.unit_sort_labels[i].as_str();
                    let radio = make_unit_radio(label, filter.checked(s.unit_filters), 67.0);
                    let radio = press_el("se_unit_sort_radio", label, radio, Message::SelectUnitFilter(filter));
                    layers.push(place(145.0, 47.0 + i as f32 * 21.0, 67.0, 20.0, radio));
                }

                // 6. Unit class list (`editor_unit.rs:351-359`: 0, 125, 212x481; Tahoma 10, blue selection, 3px bevel + scrollbar)
                let row_h = 12.0 * sy;
                let row_font = {
                    let f = ControlFont::global(FONT_ARIAL10);
                    self.fonts.get(f.face, f.px, f.bold)
                };
                let mut rows: Vec<Element<'_, Message, R>> = Vec::with_capacity(self.snapshot.unit_palette.len());
                let unit_window = self
                    .snapshot
                    .list_scroll
                    .get(&EditorList::Units)
                    .map(|l| l.window(self.snapshot.unit_palette.len()))
                    .unwrap_or(0..self.snapshot.unit_palette.len());
                for item in &self.snapshot.unit_palette[unit_window] {
                    let is_sel = self.snapshot.selected_unit == Some(item.id);
                    let row_content: Element<'_, Message, R> = if let Some(ref tf) = row_font {
                        let mut glyphs = Vec::new();
                        let baseline = tf.ascent() as f32;
                        tf.place(item.label.as_str(), 0.0, baseline, &mut glyphs);
                        tf.text(glyphs, gold).width(Length::Fill).height(Length::Fill).into()
                    } else {
                        container(text(item.label.as_str()).font(font).size(text_sz).color(gold))
                            .padding([0.0, 2.0 * sx])
                            .width(Length::Fill)
                            .height(Length::Fill)
                            .align_y(alignment::Vertical::Center)
                            .into()
                    };
                    let b = button(row_content)
                        .width(Length::Fill)
                        .height(Length::Fixed(row_h))
                        .padding(0)
                        .style(move |_, _| button::Style {
                            background: if is_sel { Some(Background::Color(sel_blue)) } else { None },
                            text_color: gold,
                            border: Border::default(),
                            ..button::Style::default()
                        })
                        .on_press(Message::SelectUnit(item.id));
                    rows.push(b.into());
                }
                let list_rows = container(column(rows).spacing(0.0).width(Length::Fill).height(Length::Fill))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(dark_bg)),
                        border: Border::default(),
                        ..container::Style::default()
                    });
                let list_bevel = theme::bevel_frame(list_rows.into(), 3.0, true);
                let scroll = self.snapshot.list_scroll.get(&EditorList::Units);
                let art = BarArt {
                    up: &self.assets.chrome.scroll_up_normal,
                    thumb: &self.assets.chrome.scroll_thumb,
                    down: &self.assets.chrome.scroll_down_normal,
                };
                let unit_sb = list_scroll::view_bar(
                    art,
                    scroll,
                    (20.0, 475.0 * sy),
                    128.0,
                    (sx, sy),
                    scrolled(EditorList::Units),
                );
                let list_el = Stack::with_children(vec![
                    list_bevel,
                    theme::place(unit_sb, 212.0 * sx - 21.0, 3.0, Length::Fixed(20.0), Length::Fixed(475.0 * sy)),
                ])
                .width(Length::Fill)
                .height(Length::Fill);
                let list_el = list_scroll::with_wheel(list_el.into(), scrolled(EditorList::Units));
                layers.push(place(
                    0.0,
                    125.0,
                    212.0,
                    481.0,
                    ProbeWrap::new("se_unit_palette", "Units", list_el).into(),
                ));

                // 7. Rotation arrow button in bottom panel (`editor_seunx.rs:489`: 500, 633, 50x50)
                // `EEUIFSEBRotation`: the straight or diagonal arrow turned by the step's quarter turns; a left click
                // steps forward, a right click back (on the release, as the button)
                let r = self.snapshot.unit_rotation;
                let arrow =
                    if r & 1 == 0 { &self.assets.chrome.rotation_arrow } else { &self.assets.chrome.rotation_diagonal };
                let turn = (r >> 1) as f32 * core::f32::consts::FRAC_PI_2;
                let picture = image::Image::new(arrow.clone())
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .content_fit(ContentFit::Fill)
                    .rotation(iced_core::Rotation::Floating(iced_core::Radians(turn)));
                let button = iced_widget::mouse_area(ProbeWrap::new("se_unit_rotation", r.to_string(), picture))
                    .on_release(Message::Rotate { back: false })
                    .on_right_release(Message::Rotate { back: true });
                layers.push(place(500.0, 633.0, 50.0, 50.0, button.into()));
            }
            EditorTab::Triggers | EditorTab::Areas => {
                let wskin = self.widget_skin(sy);
                layers.push(place(
                    10.0,
                    618.0,
                    340.0,
                    110.0,
                    TreeView::new(
                        wskin.clone(),
                        "se_trigger_tree",
                        &self.snapshot.trigger_tree,
                        self.snapshot.selected_tree_node,
                        Message::TreeSelect,
                        Message::TreeToggle,
                    )
                    .view::<R>(),
                ));
                layers.push(place(
                    360.0,
                    618.0,
                    380.0,
                    110.0,
                    PropertyGrid::new(
                        wskin,
                        "se_trigger_props",
                        &self.snapshot.trigger_props,
                        Message::PropertyChanged,
                    )
                    .view::<R>(),
                ));
            }
            EditorTab::Players | EditorTab::Instructions => {
                let props = if self.snapshot.active_tab == EditorTab::Players {
                    &self.snapshot.player_props
                } else {
                    &self.snapshot.instruction_props
                };
                layers.push(place(
                    10.0,
                    618.0,
                    420.0,
                    110.0,
                    PropertyGrid::new(self.widget_skin(sy), "se_player_props", props, Message::PropertyChanged)
                        .view::<R>(),
                ));
            }
        }
    }

    fn push_brush_group<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        sx: f32,
        sy: f32,
        font: iced_core::Font,
        text_sz: f32,
    ) {
        const BRUSH_KEYS: [&str; 5] =
            ["se_brush_tiny", "se_brush_small", "se_brush_medium", "se_brush_large", "se_brush_huge"];
        let radio_on = &self.assets.chrome.controls.radio.checked;
        let radio_off = &self.assets.chrome.controls.radio.unchecked;
        let [r, g, b] = BrushRow::FOREGROUND;
        let gold = Color::from_rgb8(r, g, b);
        let dark_bg = Color::from_rgba(0.0, 0.0, 0.0, BrushRow::OPACITY);
        let text_layout =
            TextLayout { fonts: &self.fonts, window_height: sy * DESIGN.height, designed_height: DESIGN.height };
        // the brush group's `gSeplScreenFont` (the small font, `gU531930`)
        let small_font = ControlFont::global(FONT_ARIAL10);

        let scaled = |row: BrushRow| {
            let [x, y, w, h] = row.bounds();
            Rectangle { x: x * sx, y: y * sy, width: w * sx, height: h * sy }
        };
        let header = scaled(BrushRow::Header);
        let hdr_rect = Rectangle { x: 0.0, y: 0.0, ..header };
        let hdr_inner: Element<'_, Message, R> = if let Some(placed) = text_layout.label(
            self.snapshot.brush_size_header.as_str(),
            hdr_rect,
            small_font,
            0.0,
            Align::Center,
            false,
            gold,
        ) {
            placed.width(Length::Fill).height(Length::Fill).into()
        } else {
            text(self.snapshot.brush_size_header.as_str()).font(font).size(text_sz).color(gold).into()
        };
        let hdr = container(hdr_inner)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(alignment::Horizontal::Center)
            .align_y(alignment::Vertical::Center)
            .style(move |_| container::Style {
                background: Some(Background::Color(dark_bg)),
                ..container::Style::default()
            });
        layers.push(place_rect(header, hdr));

        for (idx, &key) in BRUSH_KEYS.iter().enumerate() {
            let label = self.snapshot.brush_size_labels[idx].as_str();
            let active = self.snapshot.brush_size == idx;
            let icon = if active { radio_on } else { radio_off };
            let bounds = scaled(BrushRow::Preset(idx as u32));
            let r_rect = Rectangle { x: 0.0, y: 0.0, ..bounds };
            // Brush radios set `0.4` dark background on the full 100x20 control (behind the icon too).
            let bg_row = container(
                row![
                    image::Image::new(icon.clone())
                        .width(Length::Fixed(20.0 * sx))
                        .height(Length::Fixed(20.0 * sy))
                        .content_fit(ContentFit::Fill),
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
            let content: Element<'_, Message, R> =
                if let Some(placed) = text_layout.toggle(label, r_rect, small_font, 0.0, ToggleBox::column(sx), gold) {
                    Stack::with_children(vec![bg_row.into(), placed.width(Length::Fill).height(Length::Fill).into()])
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .into()
                } else {
                    row![
                        image::Image::new(icon.clone())
                            .width(Length::Fixed(20.0 * sx))
                            .height(Length::Fixed(20.0 * sy))
                            .content_fit(ContentFit::Fill),
                        container(text(label).font(font).size(text_sz).color(gold))
                            .width(Length::Fill)
                            .height(Length::Fill)
                            .align_y(alignment::Vertical::Center)
                            .padding([0.0, 3.0 * sx])
                            .style(move |_| container::Style {
                                background: Some(Background::Color(dark_bg)),
                                border: Border::default(),
                                ..container::Style::default()
                            }),
                    ]
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .into()
                };
            let btn = button(content)
                .padding(0)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(|_, _| button::Style { background: None, border: Border::default(), ..button::Style::default() })
                .on_press(Message::SelectBrushSize(idx));
            layers.push(place_rect(bounds, ProbeWrap::new(key, label.to_string(), btn)));
        }
    }
}
