//! The lower section's controls: text and media fields, sliders, check boxes and drop-down lists.

use super::*;

impl EditorTriggersScreen {
    /// Keep the description's text styling and wrap against its own viewport.
    /// The entry description and the selected media action may both be visible.
    pub(super) fn description_input<'a, R: UiRenderer + 'static>(
        &'a self,
        render: impl FnOnce(String) -> Element<'a, Message, R>,
    ) -> Option<Element<'a, Message, R>> {
        use super::super::toolkit_text::Face;
        use ee_base::plat_ui::{
            rect::UiRect,
            text_box::{self, TextBoxGeometry},
        };
        let value = &self.snapshot.entry_description;
        let font = self.fonts.get(Face::Sans, 11, false)?;
        // The visible text area is 200px wide. The original frame reserves
        // another 20px on its right for the scrollbar.
        let geometry = TextBoxGeometry { rect: UiRect::new(589.0, 478.0, 808.0, 575.0), border: 4, font_height: 14 };
        let view = text_box::view(&geometry, value.as_bytes(), self.description_top as u32, &mut |bytes| {
            font.measure(&String::from_utf8_lossy(bytes)) as f32
        });
        let top = view.top as usize;
        let end = (top + view.visible as usize).min(view.lines.len());
        let visible = String::from_utf8_lossy(&view.lines[top..end].join(&b'\n')).into_owned();
        let input = Element::new(super::super::editor_multiline::Input {
            key: TriggerField::Description,
            value,
            geometry,
            font,
            top,
            size: Size::new(200.0, 98.0),
            edit: Message::EditText,
            reveal: |field, row, visible| Message::RevealTextRow { field, row, visible },
            lookup: None,
        });
        Some(Stack::with_children(vec![render(visible), input]).width(Length::Fill).height(Length::Fill).into())
    }

    fn media_input<'a, R: UiRenderer + 'static>(
        &'a self,
        dc: &'a DetailControl,
        rect: Rectangle,
    ) -> Option<Element<'a, Message, R>> {
        use super::super::toolkit_text::ControlFont;
        use crate::gamecpp::startup::FONT_ARIAL10;
        use ee_base::plat_ui::{
            rect::UiRect,
            text_box::{self, TextBoxGeometry},
        };
        let [x, y, right, bottom] = dc.rect;
        let size = Size::new(right - x, bottom - y);
        let font = self.fonts.control(
            ControlFont::global(FONT_ARIAL10),
            Rectangle::with_size(size),
            2.0,
            DESIGN.height,
            DESIGN.height,
        )?;
        let geometry =
            TextBoxGeometry { rect: UiRect::new(x, y, right, bottom), border: 2, font_height: font.line_height() };
        let view = text_box::view(&geometry, dc.text.as_bytes(), self.effect_top as u32, &mut |bytes| {
            font.measure(&String::from_utf8_lossy(bytes)) as f32
        });
        let top = view.top as usize;
        let mut glyphs = Vec::new();
        let sx = rect.width / size.width;
        let sy = rect.height / size.height;
        let scaled =
            self.fonts.control(ControlFont::global(FONT_ARIAL10), rect, 2.0, DESIGN.height * sy, DESIGN.height)?;
        for (row, line) in view.lines.iter().skip(top).take(view.visible as usize).enumerate() {
            let baseline = 3.0 + font.ascent() as f32 + row as f32 * font.line_height() as f32;
            scaled.place(&String::from_utf8_lossy(line), 3.0 * sx - 2.0, baseline * sy - 2.0, &mut glyphs);
        }
        let shown =
            container(scaled.text(glyphs, Color::from_rgb8(255, 248, 32)).width(Length::Fill).height(Length::Fill))
                .width(Length::Fill)
                .height(Length::Fill)
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.40))),
                    ..Default::default()
                });
        let input = Element::new(super::super::editor_multiline::Input {
            key: dc.field,
            value: &dc.text,
            geometry,
            font,
            top,
            size,
            edit: Message::EditText,
            reveal: |field, row, visible| Message::RevealTextRow { field, row, visible },
            lookup: None,
        });
        let shown = theme::bevel_frame(shown.into(), 2.0, true);
        let stack: Element<'_, Message, R> =
            Stack::with_children(vec![shown, input]).width(Length::Fill).height(Length::Fill).into();
        Some(stack)
    }

    pub(super) fn push_live_detail_controls<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        sx: f32,
        sy: f32,
        font: iced_core::Font,
        text_sz: f32,
    ) {
        let gold = Color::from_rgb8(255, 248, 32);
        let red = Color::from_rgb8(255, 0, 0);
        let dark_bg = Color::from_rgba(0.0, 0.0, 0.0, 0.40);
        let border_gray = Color::from_rgba(0.75, 0.75, 0.75, 0.65);
        let sel_blue = Color::from_rgb8(0, 0, 255);
        let radio_on = &self.assets.chrome.controls.radio.checked;
        let radio_off = &self.assets.chrome.controls.radio.unchecked;
        let chk_on = &self.assets.chrome.controls.checkbox.checked;
        let chk_off = &self.assets.chrome.controls.checkbox.unchecked;
        let arrow = &self.assets.chrome.controls.combo.arrow;
        let thumb = &self.assets.chrome.controls.slider.thumb;

        for dc in &self.snapshot.detail_controls {
            let x = dc.rect[0];
            let y = dc.rect[1];
            let w = (dc.rect[2] - dc.rect[0]).max(1.0);
            let h = (dc.rect[3] - dc.rect[1]).max(1.0);
            let rect = Rectangle { x: x * sx, y: y * sy, width: w * sx, height: h * sy };

            let el: Element<'a, Message, R> = match dc.kind {
                DetailControlKind::Label | DetailControlKind::RedLabel | DetailControlKind::RightLabel => {
                    let color = if dc.kind == DetailControlKind::RedLabel { red } else { gold };
                    let mut c = container(text(dc.text.as_str()).font(font).size(text_sz).color(color))
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .align_y(alignment::Vertical::Center)
                        .style(move |_| container::Style {
                            background: Some(Background::Color(dark_bg)),
                            border: Border::default(),
                            ..container::Style::default()
                        });
                    if dc.centered {
                        c = c.align_x(alignment::Horizontal::Center);
                    } else {
                        if dc.kind == DetailControlKind::RightLabel {
                            c = c.align_x(alignment::Horizontal::Right);
                        }
                        c = c.padding([0.0, 3.0 * sx]);
                    }
                    c.into()
                }
                DetailControlKind::Edit => {
                    let multi = h > 30.0;
                    let mut c = container(text(dc.text.as_str()).font(font).size(text_sz).color(gold))
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .padding([1.0 * sy, 3.0 * sx])
                        .style(move |_| container::Style {
                            background: Some(Background::Color(dark_bg)),
                            border: Border::default(),
                            ..container::Style::default()
                        });
                    if !multi {
                        c = c.align_y(alignment::Vertical::Center);
                    }
                    let field = dc.field;
                    let multiline =
                        matches!(field, TriggerField::EffectText(EffectText::Message | EffectText::Dialogue));
                    let edit = multiline.then(|| self.media_input(dc, rect)).flatten().unwrap_or_else(|| {
                        editor_subscreens::typing_layer(
                            theme::bevel_frame(c.into(), 2.0, true),
                            dc.text.as_str(),
                            text_sz,
                            h * sy,
                            move |text| Message::EditText(field, text),
                            match field {
                                TriggerField::ObjectNumber(ObjectNumber::Minimum | ObjectNumber::Maximum) => {
                                    Some(Message::CommitObjectCounts)
                                }
                                TriggerField::Chat => Some(Message::CommitConditionChat),
                                _ => None,
                            },
                        )
                    });
                    let key = match field {
                        TriggerField::EffectText(EffectText::Message) => Some("et_effect_message"),
                        TriggerField::EffectText(EffectText::Dialogue) => Some("et_effect_dialogue"),
                        TriggerField::EffectText(EffectText::Line) => Some("et_effect_text"),
                        TriggerField::Chat => Some("et_condition_chat_edit"),
                        TriggerField::ConditionNumber(0) => Some("et_condition_number"),
                        TriggerField::ConditionNumber(_) => Some("et_condition_max"),
                        _ => None,
                    };
                    if let Some(key) = key {
                        ProbeWrap::new(key, dc.text.as_str(), edit).into()
                    } else {
                        edit
                    }
                }
                DetailControlKind::Combo => {
                    let arrow_w = (20.0 * sx).min(w * sx * 0.45);
                    let text_box = container(text(dc.text.as_str()).font(font).size(text_sz).color(gold))
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .align_y(alignment::Vertical::Center)
                        .padding([0.0, 3.0 * sx])
                        .style(move |_| container::Style {
                            background: Some(Background::Color(dark_bg)),
                            border: Border::default(),
                            ..container::Style::default()
                        });
                    let inner = row![
                        container(theme::bevel_frame(text_box.into(), 2.0, true))
                            .width(Length::Fill)
                            .height(Length::Fill),
                        image::Image::new(arrow.clone())
                            .width(Length::Fixed(arrow_w))
                            .height(Length::Fill)
                            .content_fit(ContentFit::Fill),
                    ]
                    .spacing(0.0)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_y(alignment::Vertical::Center);
                    let combo = button(inner)
                        .padding(0)
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .style(|_, _| button::Style {
                            background: None,
                            border: Border::default(),
                            ..button::Style::default()
                        })
                        .on_press(Message::ToggleCombo(dc.field));
                    // the page of the entry the box names
                    let page = match dc.field {
                        TriggerField::ConditionTrigger => Some(TriggerSubScreen::Triggers),
                        TriggerField::EffectTarget(index) => Some(self.snapshot.effect_target_pages[index]),
                        TriggerField::Clause(ClauseRow { list: TriggerList::Conditions, .. }) => {
                            Some(TriggerSubScreen::Conditions)
                        }
                        TriggerField::Clause(ClauseRow { list: TriggerList::Effects, .. }) => {
                            Some(TriggerSubScreen::Effects)
                        }
                        TriggerField::ObjectReference(ObjectReference::Area) => Some(TriggerSubScreen::Areas),
                        _ => None,
                    };
                    let key = match dc.field {
                        TriggerField::ConditionPlayer(TriggerPlayer::Primary) => Some("et_condition_player"),
                        TriggerField::ConditionPlayer(TriggerPlayer::Other) => Some("et_condition_player2"),
                        TriggerField::ConditionChoice(0) => Some("et_condition_choice"),
                        TriggerField::ConditionChoice(1) => Some("et_condition_operator"),
                        TriggerField::ConditionTrigger => Some("et_condition_target"),
                        field => object_combo_key(field),
                    };
                    let combo: Element<'_, Message, R> = match key {
                        Some(key) => ProbeWrap::new(key, dc.text.as_str(), combo).into(),
                        None => combo.into(),
                    };
                    if let Some((page, target)) = page.zip(dc.selected) {
                        iced_widget::mouse_area(combo).on_right_press(Message::JumpToEntry(page, target as u32)).into()
                    } else {
                        combo
                    }
                }
                DetailControlKind::Radio | DetailControlKind::Check | DetailControlKind::Filter(_) => {
                    let icon = match (dc.kind, dc.checked) {
                        (DetailControlKind::Filter(FilterState::Negated), _) => &self.assets.chrome.controls.check_not,
                        (DetailControlKind::Radio, true) => radio_on,
                        (DetailControlKind::Radio, false) => radio_off,
                        (_, true) => chk_on,
                        (_, false) => chk_off,
                    };
                    let icon_w = (h.min(20.0) * sx).min(w * sx);
                    let mut r = row![image::Image::new(icon.clone())
                        .width(Length::Fixed(icon_w))
                        .height(Length::Fill)
                        .content_fit(ContentFit::Fill)]
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_y(alignment::Vertical::Center);
                    if w > 24.0 {
                        r = r.push(
                            container(text(dc.text.as_str()).font(font).size(text_sz).color(gold))
                                .width(Length::Fill)
                                .height(Length::Fill)
                                .align_y(alignment::Vertical::Center)
                                .padding([0.0, 3.0 * sx])
                                .style(move |_| container::Style {
                                    background: Some(Background::Color(dark_bg)),
                                    border: Border::default(),
                                    ..container::Style::default()
                                }),
                        );
                    }
                    let btn = button(r)
                        .padding(0)
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .style(|_, _| button::Style {
                            background: None,
                            border: Border::default(),
                            ..button::Style::default()
                        })
                        .on_press(Message::ClickDetailControl(dc.field));
                    let key = match dc.field {
                        TriggerField::ObjectFilter(filter) => Some(match filter {
                            ObjectFilter::Area => "et_obj_area",
                            ObjectFilter::Near => "et_obj_near",
                            ObjectFilter::Attribute => "et_obj_attribute",
                            ObjectFilter::VisibleBy => "et_obj_visible",
                            ObjectFilter::HasState => "et_obj_state",
                            ObjectFilter::SelectedBy => "et_obj_selected",
                        }),
                        TriggerField::ConditionCheck(0) => Some("et_condition_difficulty_or_on"),
                        TriggerField::ConditionCheck(1) => Some("et_condition_elapsed_or_fired"),
                        TriggerField::ConditionCheck(_) => Some("et_condition_hour"),
                        TriggerField::ComparePlayers(false) => Some("et_condition_amount"),
                        TriggerField::ComparePlayers(true) => Some("et_condition_attribute"),
                        TriggerField::ObjectMode(ObjectMode::Map) => Some("et_obj_mode_map"),
                        TriggerField::ObjectMode(ObjectMode::Specification) => Some("et_obj_mode_spec"),
                        TriggerField::Flag(TriggerFlag::On) => Some("et_trigger_on"),
                        TriggerField::Flag(TriggerFlag::Timer) => Some("et_trigger_timer"),
                        TriggerField::Flag(TriggerFlag::Looping) => Some("et_trigger_looping"),
                        TriggerField::Flag(TriggerFlag::Cinematic) => Some("et_trigger_cinematic"),
                        _ => None,
                    };
                    if let Some(key) = key {
                        ProbeWrap::new(key, dc.text.as_str(), btn).into()
                    } else {
                        btn.into()
                    }
                }
                DetailControlKind::Button => {
                    let inner = container(text(dc.text.as_str()).font(font).size(text_sz).color(gold))
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .align_x(alignment::Horizontal::Center)
                        .align_y(alignment::Vertical::Center)
                        .style(move |_| container::Style {
                            background: Some(Background::Color(dark_bg)),
                            border: Border { color: border_gray, width: 1.0, radius: 0.0.into() },
                            ..container::Style::default()
                        });
                    button(inner)
                        .padding(0)
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .style(|_, _| button::Style {
                            background: None,
                            border: Border::default(),
                            ..button::Style::default()
                        })
                        .on_press(Message::ClickDetailControl(dc.field))
                        .into()
                }
                DetailControlKind::Slider => {
                    let TriggerField::Slider(slider) = dc.field else { continue };
                    // The thumb bounds distinguish dragging from paging along the track.
                    let vertical = h > w;
                    let [tl, tt, tr, tb] = dc.thumb.unwrap_or([x as i32, y as i32, x as i32 + 15, y as i32 + 15]);
                    let along = if vertical { (tt as f32, tb as f32) } else { (tl as f32, tr as f32) };
                    let mut input = EditorSliderInput::new(
                        "et_detail_slider",
                        dc.text.clone(),
                        along,
                        (sx, sy),
                        move |p| Message::SliderDrag { slider, x: p.x as i32, y: p.y as i32 },
                        move |p| Message::SliderRelease { slider, x: p.x as i32, y: p.y as i32 },
                    );
                    if vertical {
                        input = input.vertical();
                    }
                    let (tw, th) = ((tr - tl + 1) as f32, (tb - tt + 1) as f32);
                    let track = container(Space::new().width(Length::Fill).height(Length::Fill))
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .style(move |_| container::Style {
                            background: Some(Background::Color(dark_bg)),
                            border: Border { color: border_gray, width: 1.0, radius: 0.0.into() },
                            ..container::Style::default()
                        });
                    Stack::with_children(vec![
                        track.into(),
                        theme::place(
                            image::Image::new(thumb.clone()).content_fit(ContentFit::Fill),
                            (tl as f32 - x) * sx,
                            (tt as f32 - y) * sy,
                            Length::Fixed(tw * sx),
                            Length::Fixed(th * sy),
                        ),
                        input.into(),
                    ])
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .into()
                }
                DetailControlKind::List => {
                    let rows: Vec<Element<'_, Message, R>> = dc
                        .lines
                        .iter()
                        .enumerate()
                        .map(|(i, line)| {
                            let is_sel = dc.selected == Some(i);
                            let bg = if is_sel { Some(Background::Color(sel_blue)) } else { None };
                            let row = container(text(line.as_str()).font(font).size(text_sz).color(gold))
                                .width(Length::Fill)
                                .padding([1.0, 3.0 * sx])
                                .style(move |_| container::Style { background: bg, ..container::Style::default() });
                            let button = button(row)
                                .padding(0)
                                .width(Length::Fill)
                                .style(|_, _| button::Style { background: None, ..button::Style::default() })
                                .on_press(Message::SelectDetailListLine(dc.field, i));
                            let key = match dc.field {
                                TriggerField::ObjectUnits => "et_obj_unit",
                                TriggerField::Military(0) => "et_military_available",
                                TriggerField::Military(_) => "et_military_added",
                                _ => return button.into(),
                            };
                            ProbeWrap::new(key, line.as_str(), button).into()
                        })
                        .collect();
                    let list_inner =
                        container(scrollable(column(rows).spacing(0)).width(Length::Fill).height(Length::Fill))
                            .width(Length::Fill)
                            .height(Length::Fill)
                            .style(move |_| container::Style {
                                background: Some(Background::Color(dark_bg)),
                                border: Border::default(),
                                ..container::Style::default()
                            });
                    theme::bevel_frame(list_inner.into(), 3.0, true)
                }
            };
            layers.push(place_rect(rect, el));
        }
    }

    pub(super) fn push_open_combo_dropdown<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        open: TriggerField,
        sx: f32,
        sy: f32,
        font: iced_core::Font,
        text_sz: f32,
    ) {
        let gold = Color::from_rgb8(255, 248, 32);
        let sel_blue = Color::from_rgb8(0, 0, 255);
        let menu_bg = Color::from_rgba(0.06, 0.05, 0.03, 0.94);
        let border_gray = Color::from_rgba(0.75, 0.75, 0.75, 0.80);

        let (rect, items): ([f32; 4], Vec<(String, bool, Message)>) = if open == TriggerField::ConditionType {
            let items = CONDITION_CHOICES
                .iter()
                .enumerate()
                .map(|(i, &ty)| {
                    (
                        self.snapshot.condition_type_labels[i].clone(),
                        self.snapshot.condition_type == ty,
                        Message::SelectConditionType(ty),
                    )
                })
                .collect();
            ([329.0, 548.0, 200.0, 114.0], items)
        } else if open == TriggerField::EffectType {
            let items = EFFECT_CHOICES
                .iter()
                .enumerate()
                .map(|(i, &ty)| {
                    (
                        self.snapshot.effect_type_labels[i].clone(),
                        self.snapshot.effect_type == ty,
                        Message::SelectEffectType(ty),
                    )
                })
                .collect();
            ([329.0, 548.0, 200.0, 114.0], items)
        } else if open == TriggerField::AreaMode {
            let items = AreaMode::ALL
                .into_iter()
                .map(|mode| {
                    (
                        self.snapshot.area_mode_labels[mode as usize].clone(),
                        self.snapshot.area_mode == mode,
                        Message::SetAreaMode(mode),
                    )
                })
                .collect();
            ([329.0, 524.0, 250.0, 60.0], items)
        } else if let Some(dc) = self.snapshot.detail_controls.iter().find(|d| d.field == open) {
            let w = (dc.rect[2] - dc.rect[0]).max(80.0);
            let h = (dc.lines.len() as f32 * 18.0 + 4.0).clamp(24.0, 110.0);
            let y = if dc.rect[3] + h <= 735.0 { dc.rect[3] } else { (dc.rect[1] - h).max(450.0) };
            let items = dc
                .lines
                .iter()
                .enumerate()
                .map(|(i, lbl)| (lbl.clone(), dc.selected == Some(i), Message::SelectDetailCombo(open, i)))
                .collect();
            ([dc.rect[0], y, w, h], items)
        } else {
            return;
        };

        if items.is_empty() {
            return;
        }
        let rows: Vec<Element<'_, Message, R>> = items
            .into_iter()
            .map(|(lbl, active, msg)| {
                let bg = if active { Some(Background::Color(sel_blue)) } else { None };
                let row_el = container(text(lbl).font(font).size(text_sz).color(gold))
                    .width(Length::Fill)
                    .height(Length::Fixed((18.0 * sy).clamp(14.0, 24.0)))
                    .align_y(alignment::Vertical::Center)
                    .padding([0.0, 4.0 * sx])
                    .style(move |_| container::Style { background: bg, ..container::Style::default() });
                let area_mode = if let Message::SetAreaMode(mode) = &msg { Some(*mode) } else { None };
                let type_key = match &msg {
                    Message::SelectConditionType(ty) => Some(condition_probe_key(*ty)),
                    Message::SelectEffectType(ty) => Some(effect_probe_key(*ty)),
                    _ => None,
                };
                let row_button = button(row_el)
                    .padding(0)
                    .width(Length::Fill)
                    .style(|_, _| button::Style {
                        background: None,
                        border: Border::default(),
                        ..button::Style::default()
                    })
                    .on_press(msg);
                if let Some(mode) = area_mode {
                    let key = match mode {
                        AreaMode::Rectangle => "et_area_rect",
                        AreaMode::ContinentTile => "et_area_continent",
                        AreaMode::TownTile => "et_area_town",
                    };
                    ProbeWrap::new(key, self.snapshot.area_mode_labels[mode as usize].as_str(), row_button).into()
                } else if let Some(key) = type_key {
                    ProbeWrap::new(key, "", row_button).into()
                } else {
                    let key = match open {
                        TriggerField::ConditionPlayer(_) => "et_condition_player_option",
                        TriggerField::ConditionChoice(_) => "et_condition_option",
                        TriggerField::ConditionTrigger => "et_condition_target_choice",
                        _ if object_combo_key(open).is_some() => "et_obj_choice",
                        _ => return row_button.into(),
                    };
                    ProbeWrap::new(key, "", row_button).into()
                }
            })
            .collect();

        let menu = container(scrollable(column(rows).spacing(0)).width(Length::Fill).height(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(1.0)
            .style(move |_| container::Style {
                background: Some(Background::Color(menu_bg)),
                border: Border { color: border_gray, width: 1.0, radius: 0.0.into() },
                ..container::Style::default()
            });
        layers.push(place_rect(
            Rectangle { x: rect[0] * sx, y: rect[1] * sy, width: rect[2] * sx, height: rect[3] * sy },
            menu,
        ));
    }

    pub(super) fn push_fallback_detail_pane<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        sx: f32,
        sy: f32,
        skin: &EditorWidgetSkin,
    ) {
        let detail: Element<'a, Message, R> = match self.snapshot.active_sub {
            TriggerSubScreen::Triggers => self.view_triggers_pane::<R>(sx, sy, skin),
            TriggerSubScreen::Conditions => {
                let Some(preview) = self.snapshot.condition_preview.as_deref() else { return };
                self.view_condition_preview::<R>(preview, sy, skin)
            }
            TriggerSubScreen::Effects => self.view_effects_pane::<R>(sx, sy, skin),
            TriggerSubScreen::Objects => self.view_objects_pane::<R>(sx, sy, skin),
            TriggerSubScreen::Areas => return,
        };
        layers
            .push(place_rect(Rectangle { x: 4.0 * sx, y: 616.0 * sy, width: 840.0 * sx, height: 112.0 * sy }, detail));
    }
}
