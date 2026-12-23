//! The mods' rows and controls in the scenario editor, drawn as the editor's own of their kinds.

use super::*;
use crate::editor::editor_mods::{Area, ControlChange, ModControl};
use ee_mods::editor::ControlKind;

/// A mod's combo box among the screen's: this, and its place in the mods' list.
const COMBO_BASE: u32 = 0x10_0000;
/// The longest text of an edit box.
const LONGEST_TEXT: usize = 255;
/// The panel's art is this high; a higher band repeats it.
const PANEL_ROWS: f32 = 162.0;

fn mod_combo(control: u32) -> Option<usize> {
    control.checked_sub(COMBO_BASE).map(|at| at as usize)
}

impl ScenarioEditorScreen {
    fn mod_page(&self) -> Option<EditorPage> {
        self.snapshot.active_tab.form_page()
    }

    /// The places of the shown tab's band and controls, for the clicks.
    pub(super) fn mod_rects(&self, size: Size) -> Vec<Rectangle> {
        let Some(page) = self.mod_page() else { return Vec::new() };
        let rect = |a: Area| {
            let (w, h) = (DESIGN.width, DESIGN.height);
            editor_rect([a.left / w, a.top / h, (a.left + a.width) / w, (a.top + a.height) / h], size)
        };
        let band = self.snapshot.mods.band(page).map(|area| {
            let band = rect(area);
            Rectangle { width: size.width - band.x, ..band }
        });
        band.into_iter().chain(self.snapshot.mods.on_page(page).map(|(_, control)| rect(control.area))).collect()
    }

    /// The lines and place of a mod's combo box.
    pub(super) fn mod_combo_of(&self, control: u32) -> Option<(ComboSnapshot, [f32; 3], f32)> {
        let at = mod_combo(control)?;
        let (_, control) = self.snapshot.mods.on_page(self.mod_page()?).find(|(place, _)| *place == at)?;
        let combo = ComboSnapshot { lines: control.lines.clone(), selected: Some(control.selected) };
        Some((combo, [control.area.left, control.area.top, control.area.width], MAP_LIST_MAX_HEIGHT))
    }

    /// Takes what the player does to a mod's control.
    pub(super) fn change_mod(&mut self, at: usize, change: ControlChange) -> Vec<Action> {
        let change = match change {
            ControlChange::Typed(text) => {
                ControlChange::Typed(editor_subscreens::edit_filter(&text, LONGEST_TEXT, false))
            }
            change => change,
        };
        let is_there = std::sync::Arc::make_mut(&mut self.snapshot.mods).change(at, change.clone());
        if is_there.is_some() {
            vec![Action::ModControl { at, change }]
        } else {
            Vec::new()
        }
    }

    /// A line picked in a mod's combo box; None for a combo box of the editor's own.
    pub(super) fn pick_mod_line(&mut self, control: u32, line: usize) -> Option<Vec<Action>> {
        Some(self.change_mod(mod_combo(control)?, ControlChange::Picked(line)))
    }

    /// The band under the shown tab's rows. The units tab's pane covers its left end.
    pub(super) fn push_mod_band<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
    ) {
        let Some(band) = self.mod_page().and_then(|page| self.snapshot.mods.band(page)) else { return };
        let mut top = band.top;
        while top < band.top + band.height {
            let rows = (band.top + band.height - top).min(PANEL_ROWS);
            layers.push(view_panel_tiles::<Message, R>(&self.assets.chrome, size, top, rows));
            top += rows;
        }
    }

    pub(super) fn push_mod_controls<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        (sx, sy): (f32, f32),
    ) {
        let Some(page) = self.mod_page() else { return };
        for (at, control) in self.snapshot.mods.on_page(page) {
            let Area { left, top, width, height } = control.area;
            let place = Rectangle { x: left * sx, y: top * sy, width: width * sx, height: height * sy };
            layers.push(place_rect(place, self.mod_control(at, control, (sx, sy))));
        }
    }

    fn mod_control<'a, R: UiRenderer + 'static>(
        &'a self,
        at: usize,
        control: &'a ModControl,
        (sx, sy): (f32, f32),
    ) -> Element<'a, Message, R> {
        let gold = Color::from_rgb8(255, 248, 32);
        let dark = Color::from_rgba(0.0, 0.0, 0.0, 0.40);
        let font = theme::sans(iced_core::font::Weight::Normal);
        let text_size = (11.0 * sy).clamp(8.5, 16.0);
        let caption = control.text.as_str();
        let line = |shown: &'a str, color: Color, left: f32| {
            container(text(shown).font(font).size(text_size).color(color).wrapping(text::Wrapping::None))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_y(alignment::Vertical::Center)
                .padding([0.0, left * sx])
                .clip(true)
        };
        let on = |color: Color| {
            move |_: &_| container::Style { background: Some(Background::Color(color)), ..container::Style::default() }
        };
        match control.kind {
            ControlKind::Button => {
                let skin = FlatButtonSkin {
                    background: Color::BLACK,
                    pressed_background: Color::from_rgba(0.15, 0.15, 0.15, 0.95),
                    border_color: Color::from_rgb8(130, 130, 130),
                    font,
                    text_size,
                    text_color: Color::WHITE,
                    focus_color: theme::BUTTON_FOCUS_COLOR,
                };
                let pressed = Message::ModControl { at, change: ControlChange::Pressed };
                FlatButton::new(skin, "se_mod_button", caption).on_press(pressed).into()
            }
            ControlKind::CheckBox => {
                let art = &self.assets.chrome.controls.checkbox;
                let icon = if control.checked { &art.checked } else { &art.unchecked };
                let side = control.area.height.min(20.0) * sy;
                let icon = image::Image::new(icon.clone())
                    .width(Length::Fixed(side))
                    .height(Length::Fixed(side))
                    .content_fit(ContentFit::Fill);
                let shown = container(row![icon, line(caption, gold, 3.0)].align_y(alignment::Vertical::Center))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .style(on(dark));
                let pressed = Message::ModControl { at, change: ControlChange::Pressed };
                press_el("se_mod_check", caption, shown.into(), pressed)
            }
            ControlKind::EditBox => {
                let shown =
                    theme::bevel_frame(line(caption, Color::WHITE, 3.0).style(on(Color::BLACK)).into(), 2.0, true);
                let typed = move |text| Message::ModControl { at, change: ControlChange::Typed(text) };
                let height = control.area.height * sy;
                editor_subscreens::typing_layer(shown, caption, text_size, height, typed, None)
            }
            ControlKind::Label => {
                line(caption, gold, 1.0).align_x(alignment::Horizontal::Center).style(on(dark)).into()
            }
            ControlKind::ComboBox => {
                let value = control.lines.get(control.selected).map_or("", String::as_str);
                let arrow = &self.assets.chrome.controls.combo.arrow;
                let shown = editor_subscreens::closed_combo(line(value, gold, 1.0).into(), dark, arrow, (sx, sy));
                combo_button_el("se_mod_combo", COMBO_BASE + at as u32, value, shown)
            }
        }
    }
}
