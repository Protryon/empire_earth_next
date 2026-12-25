//! The instructions tab's controls.

use super::*;

impl EditorSubscreensScreen {
    /// Renders the Instructions full-view tab (`editor/editor_instructions.rs:146-210`).
    pub(super) fn push_instructions_full_view<'a, R: UiRenderer + 'static>(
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
        let arrow = &self.assets.chrome.controls.combo.arrow;
        let gold = Color::from_rgb8(255, 248, 32);
        let dark_bg = Color::from_rgba(0.0, 0.0, 0.0, 0.40);
        let text_layout = TextLayout {
            fonts: &self.fonts,
            window_height: sy * theme::DESIGN.height,
            designed_height: theme::DESIGN.height,
        };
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

        let dark_combo = |key: &'static str, combo: Combo, w: f32| -> Element<'a, Message, R> {
            let value = self.combo(combo);
            let box_w = (w * sx - 19.0 * sx - 4.0).max(1.0);
            let box_h = (19.0 * sy - 4.0).max(1.0);
            let rect = Rectangle { x: 0.0, y: 0.0, width: box_w, height: box_h };
            let inner_text: Element<'a, Message, R> =
                if let Some(placed) = text_layout.label(value, rect, large_font, 0.0, Align::Left, false, gold) {
                    placed.width(Length::Fill).height(Length::Fill).into()
                } else {
                    text(value).font(font).size(text_sz).color(gold).into()
                };
            let shown = closed_combo(inner_text, dark_bg, arrow, (sx, sy));
            combo_button(key, combo, value, shown)
        };

        // an edit box: its text laid out as the toolkit's (a text box's lines wrapped, the file name's one line)
        // under the input that takes the typing; Enter runs the box's own Enter
        let dark_box = |field: TextField,
                        value: &'a str,
                        visible: &'a str,
                        w: f32,
                        h: f32,
                        lines: bool|
         -> Element<'a, Message, R> {
            let inner_w = (w * sx - 4.0).max(1.0);
            let inner_h = (h * sy - 4.0).max(1.0);
            let inner_text: Element<'a, Message, R> = if visible.is_empty() {
                Space::new().width(Length::Fill).height(Length::Fill).into()
            } else {
                let rect = Rectangle { x: 0.0, y: 0.0, width: inner_w, height: inner_h };
                let placed = if lines {
                    text_layout.multi_line(visible, rect, large_font, 0.0, gold)
                } else {
                    text_layout.label(visible, rect, large_font, 0.0, Align::Left, false, gold)
                };
                if let Some(placed) = placed {
                    placed.width(Length::Fill).height(Length::Fill).into()
                } else {
                    text(visible).font(font).size(text_sz).color(gold).into()
                }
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
            let shown = theme::bevel_frame(inner, 2.0, true);
            if let Some(i) = TEXT_BOXES.iter().position(|&shown| shown == field) {
                self.instruction_input(i, value, shown)
            } else {
                edit_box(shown, field, value, text_sz, h * sy)
            }
        };

        let instr_btn = |key: &'static str, caption: &'a str, msg: Message| -> Element<'a, Message, R> {
            let rect =
                Rectangle { x: 0.0, y: 0.0, width: (150.0 * sx - 4.0).max(1.0), height: (20.0 * sy - 4.0).max(1.0) };
            let inner: Element<'a, Message, R> =
                if let Some(placed) = text_layout.button(caption, rect, large_font, 0.0, gold) {
                    placed.width(Length::Fill).height(Length::Fill).into()
                } else {
                    container(text(caption).font(font).size(text_sz).color(gold))
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .align_x(alignment::Horizontal::Center)
                        .align_y(alignment::Vertical::Center)
                        .into()
                };
            let b = button(inner)
                .padding(0)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |_, _| button::Style {
                    background: Some(Background::Color(dark_bg)),
                    text_color: gold,
                    border: Border::default(),
                    ..button::Style::default()
                })
                .on_press(msg);
            theme::bevel_frame(ProbeWrap::new(key, caption.to_string(), b).into(), 2.0, false)
        };

        let labels = &self.snapshot.instruction_labels;
        // 3 file labels & file combos (`editor_instructions.rs:147-149, 165-183`)
        layers.push(place(20.0, 2.0, 150.0, 16.0, dark_hdr(&labels.map, 150.0, 16.0)));
        layers.push(place(437.0, 2.0, 150.0, 16.0, dark_hdr(&labels.movie, 150.0, 16.0)));
        layers.push(place(854.0, 2.0, 150.0, 16.0, dark_hdr(&labels.sound, 150.0, 16.0)));
        layers.push(place(
            20.0,
            22.0,
            150.0,
            19.0,
            dark_combo("esub_instr_map_files", Combo::Media(MediaFile::Map), 150.0),
        ));
        layers.push(place(
            437.0,
            22.0,
            150.0,
            19.0,
            dark_combo("esub_instr_movie_files", Combo::Media(MediaFile::Movie), 150.0),
        ));
        layers.push(place(
            854.0,
            22.0,
            150.0,
            19.0,
            dark_combo("esub_instr_sound_files", Combo::Media(MediaFile::Sound), 150.0),
        ));

        // Scenario Instructions, Hints, History (`editor_instructions.rs:150-164`; edit boxes reserve 19px on right for scrollbar -> 965px)
        layers.push(place(20.0, 62.0, 984.0, 16.0, dark_hdr(&labels.texts[0], 984.0, 16.0)));
        layers.push(place(20.0, 202.0, 984.0, 16.0, dark_hdr(&labels.texts[1], 984.0, 16.0)));
        layers.push(place(20.0, 342.0, 984.0, 16.0, dark_hdr(&labels.texts[2], 984.0, 16.0)));
        let keys = ["esub_instr_text", "esub_instr_hints", "esub_instr_history"];
        for (i, text_field) in TEXT_BOXES.into_iter().enumerate() {
            let value = self.cell(Cell::Text(text_field));
            let window = self.instruction_windows[i].as_ref();
            let visible = window.map_or(value, |w| w.text.as_str());
            let field = dark_box(text_field, value, visible, 965.0, 120.0, true);
            let field = ProbeWrap::new(keys[i], value, field).into();
            let scrolled = move |call| Message::InstructionScroll(text_field, call);
            let field = scroll::with_wheel(field, scrolled);
            if let Some(window) = window {
                let art = scroll::BarArt {
                    up: &self.assets.chrome.scroll_up_normal,
                    thumb: &self.assets.chrome.scroll_thumb,
                    down: &self.assets.chrome.scroll_down,
                };
                let r = window.bar;
                let (w, h) = (r.width() + 1.0, r.height() + 1.0);
                let bar = scroll::view_bar(art, Some(&window.scroll), (w * sx, h * sy), r.top, (sx, sy), scrolled);
                layers.push(place(r.left, r.top, w, h, bar));
            } else {
                // Keep the input at the same widget-tree index when a bar appears or disappears.
                layers.push(Space::new().into());
            }
            layers.push(place(20.0, instructions::TOPS[i], 965.0, 120.0, field));
        }

        // Import & Export buttons (`editor_instructions.rs:185-200`)
        layers.push(place(
            20.0,
            494.0,
            150.0,
            20.0,
            instr_btn("esub_instr_import", labels.import.as_str(), Message::ImportText),
        ));
        layers.push(place(
            20.0,
            516.0,
            150.0,
            20.0,
            instr_btn("esub_instr_export", labels.export.as_str(), Message::ExportText),
        ));

        // Localization Text File Name label & edit box (`editor_instructions.rs:201-208`)
        layers.push(place(200.0, 494.0, 400.0, 20.0, dark_hdr(&labels.localization, 400.0, 20.0)));
        let file_name = self.cell(Cell::Text(TextField::Localization));
        let shown = dark_box(TextField::Localization, file_name, file_name, 400.0, 20.0, false);
        let file_name = ProbeWrap::new("esub_instr_localization", file_name, shown).into();
        layers.push(place(200.0, 516.0, 400.0, 20.0, file_name));
    }
}
