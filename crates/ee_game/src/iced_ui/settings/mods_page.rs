//! The Mods page of the settings screen: a fourth tab, there when the Mods folder has a mod (OpenEE64's page,
//! docs/MODS.md). On the left the mods in the order they run; on the right the chosen one: its switch, what it is and
//! its settings, a row each. The page works on its own copy of the mods. OK writes them, and as mods run once, when the
//! game starts, OK reads Restart while the page would start another game than the one that runs.

use std::collections::BTreeSet;

use ee_base::util::strings;
use ee_iced::{Element, FlatButton, SkinnedCombo, SkinnedSlider, SkinnedToggle, SpriteButton, UiRenderer};
use ee_mods::manifest::{self, Mod, ModOption, OptionKind};
use iced_core::{mouse, Color, Length, Size};
use iced_widget::{container, mouse_area, Space};

use super::{SettingsScreen, Skins};
use crate::iced_ui::theme::{self, DESIGN};
use crate::iced_ui::toolkit_text::{Align, ControlFont, TextLayout, ToggleBox};
use crate::mods::Choice;

/// The page's texts (`data/lang`).
const IDS_MODS: u16 = 33187;
const IDS_RESTART: u16 = 33188;
const IDS_USE: u16 = 33189;
const IDS_SIMULATION: u16 = 33190;
const IDS_COSMETIC: u16 = 33191;
const IDS_NO_SETTINGS: u16 = 33192;
const IDS_NOT_SAVED: u16 = 33193;
const IDS_AT_NEXT_START: u16 = 33194;
const IDS_NOT_RUNNING: u16 = 33195;

/// The controls whose fonts the page writes in: the screen's titles, headings, labels, check boxes, combo boxes and
/// numbers.
const FONT_TITLE: u32 = 47;
const FONT_LABEL: u32 = 63;
const FONT_CHECK: u32 = 53;
const FONT_COMBO: u32 = 118;

// The page at 1024 x 768.
const TITLE: [f32; 4] = [20.0, 70.0, 1004.0, 105.0];
const LIST: [f32; 4] = [172.0, 112.0, 392.0, 702.0];
const LIST_ROW: f32 = 21.0;
const LIST_BAR: [f32; 4] = [372.0, 113.0, 391.0, 701.0];
const MOVE_UP: [f32; 4] = [397.0, 112.0, 417.0, 132.0];
const MOVE_DOWN: [f32; 4] = [397.0, 136.0, 417.0, 156.0];
const DETAILS: [f32; 4] = [423.0, 107.0, 868.0, 707.0];
const NAME: [f32; 4] = [430.0, 111.0, 862.0, 133.0];
const USE: [f32; 4] = [430.0, 137.0, 640.0, 157.0];
const KIND: [f32; 4] = [640.0, 137.0, 860.0, 157.0];
const DESCRIPTION: [f32; 4] = [430.0, 162.0, 862.0, 222.0];
const PROBLEM: [f32; 4] = [430.0, 224.0, 862.0, 264.0];
const OPTIONS: [f32; 4] = [430.0, 270.0, 862.0, 654.0];
const OPTION_ROW: f32 = 32.0;
const OPTION_BAR: [f32; 4] = [842.0, 270.0, 861.0, 650.0];
const NOTE: [f32; 4] = [430.0, 658.0, 862.0, 704.0];
/// The height of a line of text.
const LINE: f32 = 20.0;
/// Where a setting's name ends and its control begins, a slider ends and its number begins, and the row ends.
const OPTION_MIDDLE: f32 = 632.0;
const OPTION_NUMBER: f32 = 776.0;
const OPTION_RIGHT: f32 = 832.0;

const OFF: Color = Color::from_rgb8(150, 150, 150);
const PROBLEM_COLOR: Color = Color::from_rgb8(255, 120, 110);
const CHOSEN: Color = Color::from_rgb8(0, 0, 255);

/// The rows' names for the tests' driver; as many as there are rows.
const LIST_KEYS: [&str; 28] = [
    "mod_1", "mod_2", "mod_3", "mod_4", "mod_5", "mod_6", "mod_7", "mod_8", "mod_9", "mod_10", "mod_11", "mod_12",
    "mod_13", "mod_14", "mod_15", "mod_16", "mod_17", "mod_18", "mod_19", "mod_20", "mod_21", "mod_22", "mod_23",
    "mod_24", "mod_25", "mod_26", "mod_27", "mod_28",
];
const OPTION_KEYS: [&str; 12] = [
    "mod_setting_1",
    "mod_setting_2",
    "mod_setting_3",
    "mod_setting_4",
    "mod_setting_5",
    "mod_setting_6",
    "mod_setting_7",
    "mod_setting_8",
    "mod_setting_9",
    "mod_setting_10",
    "mod_setting_11",
    "mod_setting_12",
];

/// What the player does on the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Message {
    /// A mod in the list, by its place.
    Choose(usize),
    Enable(bool),
    MoveUp,
    MoveDown,
    /// The rows above the first one shown.
    ScrollList(usize),
    ScrollOptions(usize),
    /// The setting at this place of the chosen mod: a heading folded or opened, a toggle, a slider's step, an entry.
    Fold(usize),
    Toggle(usize, bool),
    Slide(usize, i32),
    Pick(usize, usize),
    /// The pointer came over a row of the settings, or left it.
    Hover(usize, bool),
}

impl Message {
    /// Whether it sounds like a button: not a drag or the wheel.
    pub fn clicks(self) -> bool {
        !matches!(self, Message::ScrollList(_) | Message::ScrollOptions(_) | Message::Slide(..) | Message::Hover(..))
    }
}

/// The page's state: the player's mods as the page has them, and as the files do.
#[derive(Debug, Default)]
pub(super) struct ModsPage {
    choice: Choice,
    mods: Vec<Mod>,
    chosen: usize,
    list_top: usize,
    option_top: usize,
    /// The chosen mod's headings that are the other way than its `config.ini` says.
    folded: BTreeSet<usize>,
    /// The row of the settings under the pointer, whose help the note shows.
    hovered: Option<usize>,
    save_failed: bool,
}

impl ModsPage {
    pub(super) fn new(choice: Choice) -> ModsPage {
        ModsPage { mods: choice.mods.clone(), choice, ..ModsPage::default() }
    }

    /// Whether there is a page: some mod is in the folder.
    pub(super) fn is_there(&self) -> bool {
        !self.mods.is_empty()
    }

    pub(super) fn cancel(&mut self) {
        *self = ModsPage::new(std::mem::take(&mut self.choice));
    }

    /// Whether the page's mods make another game than the one that runs.
    pub(super) fn needs_restart(&self) -> bool {
        manifest::would_run(&self.mods) != manifest::would_run(&self.choice.started)
    }

    /// Writes what was changed. When that fails the page stays as it is, and says so.
    pub(super) fn save(&mut self) -> bool {
        self.save_failed = self.mods != self.choice.mods && !crate::mods::save(&self.choice.mods, &self.mods);
        if !self.save_failed {
            self.choice.mods.clone_from(&self.mods);
        }
        !self.save_failed
    }

    /// The chosen mod's settings back at their defaults.
    pub(super) fn reset(&mut self) {
        if let Some(m) = self.mods.get_mut(self.chosen) {
            m.options.iter_mut().for_each(|o| o.value.clone_from(&o.default));
        }
    }

    pub(super) fn update(&mut self, message: Message) {
        // (rows report in any order: one that is left does not take the next one's place)
        if let Message::Hover(row, over) = message {
            if over || self.hovered == Some(row) {
                self.hovered = over.then_some(row);
            }
            return;
        }
        self.save_failed = false;
        match message {
            Message::Hover(..) => {}
            Message::Choose(at) if at < self.mods.len() => self.choose(at),
            Message::Choose(_) => {}
            Message::Enable(on) => {
                if let Some(m) = self.mods.get_mut(self.chosen) {
                    m.enabled = on;
                }
            }
            Message::MoveUp if self.chosen > 0 => self.move_to(self.chosen - 1),
            Message::MoveDown if self.chosen + 1 < self.mods.len() => self.move_to(self.chosen + 1),
            Message::MoveUp | Message::MoveDown => {}
            Message::ScrollList(top) => self.list_top = top.min(self.last_list_top()),
            Message::ScrollOptions(top) => self.option_top = top.min(self.last_option_top()),
            Message::Fold(at) => {
                if !self.folded.remove(&at) {
                    self.folded.insert(at);
                }
                self.option_top = self.option_top.min(self.last_option_top());
            }
            Message::Toggle(at, on) => self.set(at, |_| Some(if on { "1" } else { "0" }.to_string())),
            Message::Slide(at, step) => self.set(at, |kind| Some(kind.value_at(step))),
            Message::Pick(at, entry) => self.set(at, |kind| match kind {
                OptionKind::Choice(entries) => entries.get(entry).cloned(),
                _ => None,
            }),
        }
    }

    fn choose(&mut self, at: usize) {
        if at != self.chosen {
            self.chosen = at;
            self.option_top = 0;
            self.folded.clear();
        }
    }

    /// Moves the chosen mod in the order; it stays the chosen one, and in sight.
    fn move_to(&mut self, to: usize) {
        self.mods.swap(self.chosen, to);
        self.chosen = to;
        self.list_top = self.list_top.clamp((to + 1).saturating_sub(LIST_KEYS.len()), to);
    }

    fn set(&mut self, at: usize, value: impl FnOnce(&OptionKind) -> Option<String>) {
        let option = self.mods.get_mut(self.chosen).and_then(|m| m.options.get_mut(at));
        if let Some((option, value)) = option.and_then(|o| value(&o.kind).map(|v| (o, v))) {
            option.set(&value);
        }
    }

    fn last_list_top(&self) -> usize {
        self.mods.len().saturating_sub(LIST_KEYS.len())
    }

    fn last_option_top(&self) -> usize {
        self.shown_options().len().saturating_sub(OPTION_KEYS.len())
    }

    fn is_open(&self, at: usize, open: bool) -> bool {
        open != self.folded.contains(&at)
    }

    /// The places of the chosen mod's settings that no shut heading hides: it hides what follows, up to the next
    /// heading of its level or above.
    fn shown_options(&self) -> Vec<usize> {
        let mut shut: Option<i64> = None;
        let mut shown = Vec::new();
        for (at, option) in self.mods.get(self.chosen).iter().flat_map(|m| &m.options).enumerate() {
            if let OptionKind::Header { level, open } = option.kind {
                if shut.is_some_and(|depth| level <= depth) {
                    shut = None;
                }
                if shut.is_none() {
                    shown.push(at);
                    shut = (!self.is_open(at, open)).then_some(level);
                }
            } else if shut.is_none() {
                shown.push(at);
            }
        }
        shown
    }

    /// Why each mod that is on does not run: what the list says of it now, else what happened when the game started.
    fn problems(&self) -> Vec<Option<String>> {
        let resolved = manifest::resolve(&self.mods);
        let started = if self.needs_restart() { &[][..] } else { &self.choice.left_out };
        let why = |m: &Mod| {
            let now = || resolved.iter().find(|r| r.folder == m.folder)?.problem.clone();
            let then = || started.iter().find(|(folder, _)| *folder == m.folder).map(|(_, why)| why.clone());
            m.problem.clone().or_else(|| m.enabled.then(|| now().or_else(then)).flatten())
        };
        self.mods.iter().map(why).collect()
    }
}

fn string(id: u16) -> &'static str {
    strings::resource_string(id).unwrap_or_default()
}

/// The tab's label, and the button's that starts the game again.
pub(super) fn tab_label() -> &'static str {
    string(IDS_MODS)
}

pub(super) fn restart_label() -> &'static str {
    string(IDS_RESTART)
}

/// The rows the wheel turns the list by.
fn wheel(delta: mouse::ScrollDelta, top: usize) -> usize {
    let (mouse::ScrollDelta::Lines { y, .. } | mouse::ScrollDelta::Pixels { y, .. }) = delta;
    if y > 0.0 {
        top.saturating_sub(1)
    } else {
        top + usize::from(y < 0.0)
    }
}

/// The page's drawing: each piece at its place of the 1024 x 768 design.
struct Painter<'a, 'l, R> {
    screen: &'a SettingsScreen,
    layers: &'l mut Vec<Element<'a, super::Message, R>>,
    tk: TextLayout<'a>,
    size: Size,
}

impl<'a, R: UiRenderer + 'static> Painter<'a, '_, R> {
    fn put(&mut self, what: impl Into<Element<'a, super::Message, R>>, at: [f32; 4]) {
        let r = theme::scale_rect(at, self.size);
        self.layers.push(theme::place(what, r.x, r.y, Length::Fixed(r.width), Length::Fixed(r.height)));
    }

    /// `text` broken into the lines its place is wide enough for, `most` at the most; dots where it was cut. (A font
    /// has the size its control's height gives it, so the place is that of one line.)
    fn fitted(&self, text: &str, at: [f32; 4], font: ControlFont, most: usize) -> Vec<String> {
        let r = theme::scale_rect(at, self.size);
        let Some(f) = self.tk.font(font, r, 0.0) else { return vec![text.to_string()] };
        let width = r.width - 6.0;
        if most == 1 && f.measure(text) as f32 <= width {
            return vec![text.to_string()];
        }
        let mut lines = if most == 1 { vec![text.to_string(), String::new()] } else { f.wrap(text, width) };
        if lines.len() > most {
            lines.truncate(most);
            if let Some(last) = lines.last_mut() {
                while !last.is_empty() && f.measure(&format!("{}...", last.trim_end())) as f32 > width {
                    last.pop();
                }
                *last = format!("{}...", last.trim_end());
            }
        }
        lines
    }

    fn label(&mut self, text: &str, control: u32, align: Align, at: [f32; 4], color: Color) {
        let font = self.screen.font(control);
        let text = self.fitted(text, at, font, 1).concat();
        let r = theme::scale_rect(at, self.size);
        if let Some(placed) = self.tk.label(&text, r, font, 0.0, align, false, color) {
            self.put(placed, at);
        }
    }

    /// A text of as many lines as its place holds.
    fn lines(&mut self, text: &str, [left, top, right, bottom]: [f32; 4], color: Color) {
        let line = |n: usize| [left, top + LINE * n as f32, right, top + LINE * (n + 1) as f32];
        let most = ((bottom - top) / LINE) as usize;
        for (n, text) in self.fitted(text, line(0), self.screen.font(FONT_LABEL), most).iter().enumerate() {
            self.label(text, FONT_LABEL, Align::Left, line(n), color);
        }
    }

    /// A row that is a button and shows its text only.
    fn text_button(&mut self, key: &'static str, text: &str, at: [f32; 4], back: Color, color: Color, sent: Message) {
        let font = self.screen.font(FONT_LABEL);
        let short = self.fitted(text, at, font, 1).concat();
        let placed = self.tk.label(&short, theme::scale_rect(at, self.size), font, 0.0, Align::Left, false, color);
        let mut skin = theme::flat_button_skin(0.0, 14.0);
        (skin.background, skin.pressed_background) = (back, back);
        let button = FlatButton::new(skin, key, text).border_width(0.0).placed_label(placed);
        self.put(button.on_press(super::Message::Mods(sent)), at);
    }

    /// A scroll bar where there is more than is shown.
    fn bar(&mut self, key: &'static str, last: usize, top: usize, at: [f32; 4], sent: fn(usize) -> Message) {
        if last > 0 {
            let skin = self.screen.assets.controls.slider.clone();
            let to = move |place: i32| super::Message::Mods(sent(place.max(0) as usize));
            self.put(SkinnedSlider::new(skin, key, 0..=last as i32, top as i32, to).vertical(), at);
        }
    }

    /// The wheel over a part of the page; over its controls too, which do not take it.
    fn wheel(&mut self, top: usize, at: [f32; 4], sent: fn(usize) -> Message) {
        let area = mouse_area(Space::new().width(Length::Fill).height(Length::Fill));
        self.put(area.on_scroll(move |delta| super::Message::Mods(sent(wheel(delta, top)))), at);
    }
}

impl SettingsScreen {
    pub(super) fn view_mods<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, super::Message, R>>,
        size: Size,
        skins: &Skins,
    ) {
        let page = &self.mods;
        let problems = page.problems();
        let mut paint = Painter { screen: self, layers, tk: self.text_layout(size), size };
        paint.label(string(IDS_MODS), FONT_TITLE, Align::Center, TITLE, Color::WHITE);

        for at in [LIST, DETAILS] {
            let back = container(Space::new()).width(Length::Fill).height(Length::Fill);
            let back = back.style(|_| container::Style::default().background(Color::from_rgba(0.0, 0.0, 0.0, 0.6)));
            paint.put(theme::bevel_frame(back.into(), 1.0, true), at);
        }

        // the mods in their order
        let last = page.last_list_top();
        let right = if last > 0 { LIST_BAR[0] } else { LIST[2] - 1.0 };
        for (row, (at, m)) in page.mods.iter().enumerate().skip(page.list_top).take(LIST_KEYS.len()).enumerate() {
            let y = LIST[1] + 1.0 + LIST_ROW * row as f32;
            let color = match (m.enabled, &problems[at]) {
                (true, Some(_)) => PROBLEM_COLOR,
                (true, None) => Color::WHITE,
                (false, _) => OFF,
            };
            let back = if at == page.chosen { CHOSEN } else { Color::TRANSPARENT };
            let place = [LIST[0] + 1.0, y, right, y + LIST_ROW];
            paint.text_button(LIST_KEYS[row], &m.name, place, back, color, Message::Choose(at));
        }
        paint.bar("mods_scroll", last, page.list_top, LIST_BAR, Message::ScrollList);
        if last > 0 {
            paint.wheel(page.list_top, [LIST[0], LIST[1], LIST_BAR[0], LIST[3]], Message::ScrollList);
        }

        // the chosen one
        let Some(m) = page.mods.get(page.chosen) else { return };
        let arrow = |key, art: &iced_core::image::Handle, sent| {
            SpriteButton::new(key).normal(Some(art.clone())).on_press(super::Message::Mods(sent))
        };
        if page.chosen > 0 {
            paint.put(arrow("mod_up", &self.assets.controls.scroll_up, Message::MoveUp), MOVE_UP);
        }
        if page.chosen + 1 < page.mods.len() {
            paint.put(arrow("mod_down", &self.assets.controls.scroll_down, Message::MoveDown), MOVE_DOWN);
        }
        paint.label(format!("{} {}", m.name, m.version).trim_end(), FONT_CHECK, Align::Left, NAME, Color::WHITE);
        let use_it = self.mods_toggle(&paint.tk, skins, "mod_use", string(IDS_USE), m.enabled, USE, size);
        paint.put(use_it.on_press(super::Message::Mods(Message::Enable(!m.enabled))), USE);
        let kind = string(if m.cosmetic { IDS_COSMETIC } else { IDS_SIMULATION });
        paint.label(kind, FONT_LABEL, Align::Right, KIND, OFF);
        paint.lines(&m.description, DESCRIPTION, Color::WHITE);
        if let Some(why) = &problems[page.chosen] {
            paint.lines(&string(IDS_NOT_RUNNING).replace("%s", why), PROBLEM, PROBLEM_COLOR);
        }

        let shown = page.shown_options();
        for (row, &at) in shown.iter().skip(page.option_top).take(OPTION_KEYS.len()).enumerate() {
            self.view_option(&mut paint, skins, (OPTION_KEYS[row], row), at, &m.options[at]);
        }
        // (over the rows, so that a control does not take the pointer from its row)
        for row in 0..shown.len().min(OPTION_KEYS.len()) {
            let y = OPTIONS[1] + OPTION_ROW * row as f32;
            let hover = |over| super::Message::Mods(Message::Hover(row, over));
            let area = mouse_area(Space::new().width(Length::Fill).height(Length::Fill));
            paint.put(area.on_enter(hover(true)).on_exit(hover(false)), [OPTIONS[0], y, OPTION_RIGHT, y + OPTION_ROW]);
        }
        let last = page.last_option_top();
        paint.bar("mod_settings_scroll", last, page.option_top, OPTION_BAR, Message::ScrollOptions);
        if last > 0 {
            paint.wheel(page.option_top, [OPTIONS[0], OPTIONS[1], OPTION_BAR[0], OPTIONS[3]], Message::ScrollOptions);
        }

        // the note: a failed save, else the help of the setting under the pointer, else what there is to know
        let hovered = page.hovered.and_then(|row| shown.get(page.option_top + row));
        let help = hovered.map(|&at| m.options[at].help.as_str()).filter(|help| !help.is_empty());
        let note = if page.save_failed {
            string(IDS_NOT_SAVED)
        } else if let Some(help) = help {
            help
        } else if self.state.in_game && page.needs_restart() {
            string(IDS_AT_NEXT_START)
        } else if m.options.is_empty() {
            string(IDS_NO_SETTINGS)
        } else {
            ""
        };
        paint.lines(note, NOTE, if page.save_failed { PROBLEM_COLOR } else { Color::WHITE });
    }

    #[allow(clippy::too_many_arguments)]
    fn mods_toggle<'a>(
        &'a self,
        tk: &TextLayout<'a>,
        skins: &Skins,
        key: &'static str,
        label: &str,
        on: bool,
        at: [f32; 4],
        size: Size,
    ) -> SkinnedToggle<'a, super::Message> {
        let column = ToggleBox::column(size.height / DESIGN.height);
        let r = theme::scale_rect(at, size);
        let placed = tk.toggle(label, r, self.font(FONT_CHECK), 0.0, column, Color::WHITE);
        SkinnedToggle::new(skins.check.clone(), key, label, on).placed_label(placed)
    }

    fn view_option<'a, R: UiRenderer + 'static>(
        &'a self,
        paint: &mut Painter<'a, '_, R>,
        skins: &Skins,
        (key, row): (&'static str, usize),
        at: usize,
        option: &'a ModOption,
    ) {
        let y = OPTIONS[1] + OPTION_ROW * row as f32 + 4.0;
        let place = |left: f32, right: f32| [left, y, right, y + 20.0];
        let whole = place(OPTIONS[0], OPTION_RIGHT);
        let controls = &self.assets.controls;
        match &option.kind {
            OptionKind::Header { level, open } => {
                let left = OPTIONS[0] + 20.0 * (level - 1) as f32;
                let open = self.mods.is_open(at, *open);
                let art = if open { &controls.combo.arrow } else { &controls.fold_shut };
                paint.put(
                    iced_widget::image(art.clone()).width(Length::Fill).height(Length::Fill),
                    place(left, left + 20.0),
                );
                let text = place(left + 24.0, OPTION_RIGHT);
                paint.text_button(
                    key,
                    &option.label,
                    text,
                    Color::TRANSPARENT,
                    theme::BUTTON_FOCUS_COLOR,
                    Message::Fold(at),
                );
            }
            OptionKind::Toggle => {
                let on = option.value == "1";
                let toggle = self.mods_toggle(&paint.tk, skins, key, &option.label, on, whole, paint.size);
                paint.put(toggle.on_press(super::Message::Mods(Message::Toggle(at, !on))), whole);
            }
            OptionKind::Slider { .. } => {
                paint.label(
                    &option.label,
                    FONT_LABEL,
                    Align::Left,
                    place(OPTIONS[0], OPTION_MIDDLE - 6.0),
                    Color::WHITE,
                );
                let sent = move |step| super::Message::Mods(Message::Slide(at, step));
                let step = option.kind.step_of(&option.value);
                let slider = SkinnedSlider::new(controls.slider.clone(), key, 0..=option.kind.steps(), step, sent);
                paint.put(slider, place(OPTION_MIDDLE, OPTION_NUMBER - 4.0));
                let number = place(OPTION_NUMBER, OPTION_RIGHT);
                paint.label(&option.value, FONT_LABEL, Align::Right, number, Color::WHITE);
            }
            OptionKind::Choice(entries) => {
                paint.label(
                    &option.label,
                    FONT_LABEL,
                    Align::Left,
                    place(OPTIONS[0], OPTION_MIDDLE - 6.0),
                    Color::WHITE,
                );
                let chosen = entries.iter().position(|e| *e == option.value).unwrap_or(0);
                let closed = place(OPTION_MIDDLE, OPTION_RIGHT);
                let font = self.font(FONT_COMBO);
                let r = theme::scale_rect(closed, paint.size);
                let placed = paint.tk.combo(&option.value, r, font, 2.0, Color::WHITE);
                let sent = move |entry| super::Message::Mods(Message::Pick(at, entry));
                let combo = SkinnedCombo::new(skins.combo.clone(), key, entries.clone(), chosen, sent);
                paint.put(combo.placed_label(placed), closed);
            }
        }
    }
}

#[cfg(test)]
#[path = "mods_page_tests.rs"]
mod tests;
