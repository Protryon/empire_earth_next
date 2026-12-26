//! The Predefined Civilization Choice screen (form 35, `predefined_civ_form`) in iced: the ornate gold panel
//! (`EEGenericBack_gold`), title, optional loading indicator, two-column civilization list and selected-civilization
//! statistics/upgrades list, and OK / Cancel buttons. All selections and actions dispatch through
//! `civilization::civ_choice`, whose model (`CivChoiceForm`) the screen draws: the form is model-backed (no toolkit
//! form 35).

use super::ScreenId;
#[cfg(not(target_os = "unknown"))]
use ee_base::string_ids;
use ee_iced::{Element, FlatButton, KeyShortcuts, PanelSkin, ProbeWrap, SkinnedPanel, UiRenderer};
use iced_core::keyboard::key::Named;
use iced_core::{Border, Color, Length, Size};
use iced_widget::{button, column, container, image, scrollable, Space, Stack};

use super::theme::{self, DESIGN};
use super::toolkit_text::{Align, ControlFont, FontCache, TextLayout};
use super::ui_db::{ScreenFonts, UiDb};
use crate::civilization::civ_choice::CivChoiceEvent;
#[cfg(not(target_os = "unknown"))]
use crate::civilization::civ_list::{CivilizationLine, UpgradeLine};
#[cfg(not(target_os = "unknown"))]
use ee_base::string_ids::IDS_SPECIAL_POWERS;

crate::menu::menu_event::screen_events! {
    /// The form's controls, by their `dbuicontrols` numbers.
    pub enum Control {
        Cancel = 0,
        Ok = 1,
        Title = 2,
        Civilizations = 3,
        /// The selected civilization's statistics and upgrades.
        Statistics = 4,
        Loading = 5,
    }
}

/// Fractional rectangles from `dbuicontrols.csv`.
pub(crate) const RECT_BTN_CANCEL: [f32; 4] = [0.46307886, 0.73288816, 0.8135169, 0.7679466];
pub(crate) const RECT_BTN_OK: [f32; 4] = [0.37546933, 0.85141903, 0.62578225, 0.884808];
const RECT_TITLE: [f32; 4] = [0.0, 0.006677796, 1.0012516, 0.043405674];
const RECT_LOADING: [f32; 4] = [0.0, 0.050083473, 1.0, 0.07512521];
pub(crate) const RECT_CIV_LIST: [f32; 4] = [0.02503129, 0.081803, 0.48811013, 0.81803006];
const RECT_STATS_LIST: [f32; 4] = [0.51314145, 0.081803, 0.97622025, 0.81803006];

/// The fonts of the form's text controls, from their `dbuicontrols` records.
fn fonts(db: &UiDb) -> Result<ScreenFonts, String> {
    use Control::{Cancel, Civilizations, Loading, Ok, Statistics, Title};
    let controls = [Cancel, Ok, Title, Civilizations, Statistics, Loading].map(Control::number);
    db.screen_fonts(&[(ScreenId::CivChoice, &controls)])
}
const LIST_BORDER: f32 = 1.0;

/// Colours (`dbuicontrols.csv` & `civilization::civ_choice` `EE_SCREENS_OP_PDCS_STYLE`).
const LOADING_COLOR: Color = Color::from_rgb8(20, 20, 20);
const LIST_BG: Color = Color::from_rgba(110.0 / 255.0, 125.0 / 255.0, 110.0 / 255.0, 0.4);
const CIV_HEADER_COLOR: Color = Color::from_rgb(0.0, 0.0, 0.39);
const STATS_HEADER_COLOR: Color = Color::from_rgb(0.18, 0.18, 0.28);
const LIST_FOCUS_BORDER: Color = Color::from_rgb8(255, 255, 0);
const LIST_HOVER_BG: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.45);
/// Leading indent for upgrade/civ rows (`civ_list::INDENT`, 7 spaces).
#[cfg(not(target_os = "unknown"))]
const ROW_INDENT: &str = "       ";

/// One row of an `EECBUIListBox` on form 35 (civilizations list or stats/upgrades list).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ListRow {
    /// Category / era heading.
    Header { text: String, bold: bool },
    /// Indented item line (civilization name or upgrade/power bonus).
    Item { line: usize, text: String },
}

/// Read-only host surface for building a [`Snapshot`] of form 35 on the UI thread (testable with a mock host).
#[cfg(not(target_os = "unknown"))]
pub trait CivChoiceUiHost {
    fn string(&mut self, id: u32) -> String;
    /// The lines and the selected one of `predefined_list_box` (control index 3).
    fn civ_list(&mut self) -> (Vec<CivilizationLine>, Option<usize>);
    /// The lines of `predefined_civ_stats_list_box` (control index 4).
    fn stats_list(&mut self) -> Vec<UpgradeLine>;
    /// Returns whether `level` is a Special Power (`EE_SCREENS_CBW_IS_POWER_LEVEL`).
    fn is_power_level(&mut self, level: u32) -> bool;
    fn is_visible(&mut self, control: Control) -> bool;
    fn label_text(&mut self, control: Control) -> String;
}

#[cfg(not(target_os = "unknown"))]
fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// The civilizations as the toolkit's `EECBUIListBox::DrawTextA` drew them: two spaces stand for the value that an
/// upgrade's line has.
#[cfg(not(target_os = "unknown"))]
fn civilization_rows(lines: &[CivilizationLine], special_powers: &str) -> Vec<ListRow> {
    let row = |(line, entry): (usize, &CivilizationLine)| match entry {
        CivilizationLine::Era(name) => heading(name, special_powers),
        CivilizationLine::Civilization(name) => ListRow::Item { line, text: format!("{ROW_INDENT}  {}", text(name)) },
    };
    lines.iter().enumerate().map(row).collect()
}

/// A civilization's upgrades as that list drew them, a special power without its value.
#[cfg(not(target_os = "unknown"))]
fn upgrade_rows(host: &mut impl CivChoiceUiHost, lines: &[UpgradeLine], special_powers: &str) -> Vec<ListRow> {
    let mut row = |(line, entry): (usize, &UpgradeLine)| match entry {
        UpgradeLine::Category { name, .. } => heading(name, special_powers),
        UpgradeLine::Upgrade(entry) => {
            let (name, value) = (text(&entry.name), text(&entry.value));
            let is_power = host.is_power_level(entry.upgrade.level());
            let text = if is_power || value.is_empty() {
                format!("{ROW_INDENT}{name}")
            } else {
                format!("{ROW_INDENT}{value} {name}")
            };
            ListRow::Item { line, text }
        }
    };
    lines.iter().enumerate().map(&mut row).collect()
}

#[cfg(not(target_os = "unknown"))]
fn heading(name: &[u8], special_powers: &str) -> ListRow {
    let text = text(name);
    let bold = !special_powers.is_empty() && text == special_powers;
    ListRow::Header { text, bold }
}

#[cfg(not(target_os = "unknown"))]
impl CivChoiceUiHost for crate::civilization::civ_choice::CivChoiceForm {
    fn string(&mut self, id: u32) -> String {
        String::from_utf8_lossy(&crate::ui_host::game_calls::string(id)).into_owned()
    }

    fn civ_list(&mut self) -> (Vec<CivilizationLine>, Option<usize>) {
        let civs = &self.civs;
        (civs.lines.clone(), civs.current().map(|s| s as usize))
    }

    fn stats_list(&mut self) -> Vec<UpgradeLine> {
        self.stats.lines.clone()
    }

    fn is_power_level(&mut self, level: u32) -> bool {
        ee_sim::tech::civ::is_power_level(&crate::gamecpp::database::data().rules, level)
    }

    fn is_visible(&mut self, control: Control) -> bool {
        // the Cancel button stays hidden (its table row's); the label as its model says
        control == Control::Loading && self.label_shown
    }

    fn label_text(&mut self, control: Control) -> String {
        if control == Control::Loading {
            String::from_utf8_lossy(&self.label).into_owned()
        } else {
            String::new()
        }
    }
}

/// Messages produced by the Civilization Choice widgets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    /// A civilization row in the left list was clicked.
    SelectCiv(usize),
    /// OK button pressed.
    Ok,
    /// Cancel button pressed.
    Cancel,
}

/// Actions sent from the graphics thread back to the UI thread.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Action {
    /// A click on the civilization list's line `line` (its selection, then its button-down event).
    SelectCiv(u32),
    /// Ok or Cancel.
    Event(CivChoiceEvent),
}

/// Snapshot of form 35's labels, civilizations, selected index, and statistics/upgrades list.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Snapshot {
    pub title: String,
    pub ok_label: String,
    pub cancel_label: String,
    pub show_cancel: bool,
    pub loading_text: Option<String>,
    pub civs: Vec<ListRow>,
    pub selected: Option<usize>,
    pub stats: Vec<ListRow>,
}

#[cfg(not(target_os = "unknown"))]
impl Snapshot {
    /// Reads localized labels, civilization entries, and stats list from `host`.
    pub fn read(host: &mut impl CivChoiceUiHost) -> Snapshot {
        let title = host.string(string_ids::IDS_CHOOSE_CIVILIZATION);
        let ok_label = host.string(string_ids::IDS_MENU_OK);
        let cancel_label = host.string(string_ids::IDS_ACTION_BUTTON_HELP_CANCEL);
        let special = host.string(IDS_SPECIAL_POWERS);
        let show_cancel = host.is_visible(Control::Cancel);
        let loading_text = if host.is_visible(Control::Loading) {
            let t = host.label_text(Control::Loading);
            if t.is_empty() {
                None
            } else {
                Some(t)
            }
        } else {
            None
        };
        let (civs, selected) = host.civ_list();
        let civs = civilization_rows(&civs, &special);
        let selected =
            selected.filter(|&sel| civs.iter().any(|r| matches!(r, ListRow::Item { line, .. } if *line == sel)));
        let stats = host.stats_list();
        let stats = upgrade_rows(host, &stats, &special);

        Snapshot { title, ok_label, cancel_label, show_cancel, loading_text, civs, selected, stats }
    }
}

/// Graphics assets for the Civilization Choice screen (`camped` 4 x 3 tiles and `EEGenericBack_gold.png`).
#[derive(Clone)]
pub struct Assets {
    background: iced_core::image::Handle,
    panel: PanelSkin,
    /// The controls' fonts (their `dbuicontrols` records).
    fonts: ScreenFonts,
}

impl Assets {
    #[cfg(test)]
    pub(crate) fn synthetic() -> Assets {
        Assets {
            background: theme::synthetic_background(190),
            panel: theme::synthetic_panel_skin(),
            fonts: fonts(&UiDb::repo()).expect("form 35's fonts"),
        }
    }

    pub fn load(db: &UiDb) -> Result<Assets, String> {
        // `dbuiback.csv` row 156: `camped.sst` is 4x3 tiles of 256x256 with active artwork in `0..800 x 0..600`.
        let stitched = theme::tiled_texture("camped", 4, 3)?;
        let cw = 800.min(stitched.logical_width());
        let ch = 600.min(stitched.logical_height());
        let background = stitched.cut(0..cw, 0..ch).into_handle();
        let panel = theme::load_gold_panel_skin()?;
        Ok(Assets { background, panel, fonts: fonts(db)? })
    }
}

/// Civilization Choice screen state on the graphics thread.
pub struct CivChoiceScreen {
    assets: Assets,
    snapshot: Snapshot,
    fonts: FontCache,
}

/// A placed text as an element (nothing when there is no text).
fn placed<'a, R: UiRenderer + 'static>(text: Option<ee_iced::PlacedText>) -> Element<'a, Message, R> {
    match text {
        Some(t) => t.into(),
        None => Space::new().into(),
    }
}

/// Renders one `EECBUIListBox` text line at `x = 2.0` (`civ_host.rs`: `left + 2.0`).
fn list_line<'a, R: UiRenderer + 'static>(
    font: Option<&super::toolkit_text::ToolkitFont>,
    text: &str,
    color: Color,
    row_h: f32,
) -> Element<'a, Message, R> {
    match font {
        Some(f) => {
            let mut glyphs = Vec::new();
            f.place(text, 2.0, f.ascent() as f32, &mut glyphs);
            f.text(glyphs, color).width(Length::Fill).height(Length::Fixed(row_h)).into()
        }
        None => Space::new().width(Length::Fill).height(Length::Fixed(row_h)).into(),
    }
}

#[cfg(test)]
pub(crate) fn ok_button_rect(size: Size) -> iced_core::Rectangle {
    theme::scale_frac_rect(RECT_BTN_OK, size)
}

#[cfg(test)]
pub(crate) fn cancel_button_rect(size: Size) -> iced_core::Rectangle {
    theme::scale_frac_rect(RECT_BTN_CANCEL, size)
}

#[cfg(test)]
pub(crate) fn civ_list_rect(size: Size) -> iced_core::Rectangle {
    theme::scale_frac_rect(RECT_CIV_LIST, size)
}

impl CivChoiceScreen {
    /// The scale the screen is drawn at (the frame's physical pixels per logical one): its text's drop shadow
    /// depends on it.
    pub fn set_render_scale(&mut self, scale: f32) {
        self.fonts.set_render_scale(scale);
    }

    pub fn new(assets: Assets, snapshot: Snapshot) -> Self {
        CivChoiceScreen { assets, snapshot, fonts: FontCache::default() }
    }

    /// Replaces the snapshot when form 35 (re)opens or refreshes after a selection loads.
    pub fn set_snapshot(&mut self, snapshot: Snapshot) {
        self.snapshot = snapshot;
    }

    pub fn selected(&self) -> Option<usize> {
        self.snapshot.selected
    }

    /// Processes a widget message and returns the action for the UI thread.
    pub fn update(&mut self, message: Message) -> Option<Action> {
        match message {
            Message::SelectCiv(idx) => {
                let selectable =
                    self.snapshot.civs.iter().any(|r| matches!(r, ListRow::Item { line, .. } if *line == idx));
                if selectable {
                    self.snapshot.selected = Some(idx);
                    Some(Action::SelectCiv(idx as u32))
                } else {
                    None
                }
            }
            Message::Ok => Some(Action::Event(CivChoiceEvent::Ok)),
            Message::Cancel => Some(Action::Event(CivChoiceEvent::Cancel)),
        }
    }

    /// Lays out form 35 at `size` (`R`: `iced_wgpu` in game or `iced_tiny_skia` in unit tests).
    /// Probed widgets in toolkit control order: cancel (0, if visible), ok (1), civ_list (3), stats_list (4).
    pub fn view<R: UiRenderer + 'static>(&self, size: Size) -> Element<'_, Message, R> {
        let sy = size.height / DESIGN.height;
        let fonts = &self.assets.fonts;
        let font = |control: Control| fonts.of(ScreenId::CivChoice, control.number());
        let designed_height = fonts.designed_height(ScreenId::CivChoice);
        let tk = TextLayout { fonts: &self.fonts, window_height: size.height, designed_height };
        let mut layers: Vec<Element<'_, Message, R>> = Vec::new();

        // Full-screen tiled parchment background (`predefined_civ_form_bg`, `camped.sst`)
        layers.push(
            image(self.assets.background.clone())
                .width(Length::Fill)
                .height(Length::Fill)
                .content_fit(iced_core::ContentFit::Fill)
                .into(),
        );

        // Full-screen gold-bordered panel (`predefined_civ_form_border`, opacity 0.15, 800x600 design scale)
        let (panel_sx, panel_sy) = (size.width / 800.0, size.height / 600.0);
        let panel = SkinnedPanel::new(self.assets.panel.clone(), 0.15, true, panel_sx, panel_sy);
        layers.push(theme::place(panel, 0.0, 0.0, Length::Fixed(size.width), Length::Fixed(size.height)));

        let mut btn_skin = theme::flat_button_skin(0.5, 13.0 * sy);
        btn_skin.font = theme::sans(iced_core::font::Weight::Bold);

        // Cancel button (`predefined_civ_cancel_button`, control 0, hidden by default)
        if self.snapshot.show_cancel {
            let cr = theme::scale_frac_rect(RECT_BTN_CANCEL, size);
            let cancel_btn = FlatButton::new(btn_skin.clone(), "cancel", self.snapshot.cancel_label.clone())
                .placed_label(tk.button(&self.snapshot.cancel_label, cr, font(Control::Cancel), 2.0, Color::WHITE))
                .on_press(Message::Cancel);
            layers.push(theme::place(cancel_btn, cr.x, cr.y, Length::Fixed(cr.width), Length::Fixed(cr.height)));
        }

        // OK button (`predefined_civ_ok_button`, control 1)
        let or = theme::scale_frac_rect(RECT_BTN_OK, size);
        let ok_btn = FlatButton::new(btn_skin, "ok", self.snapshot.ok_label.clone())
            .placed_label(tk.button(&self.snapshot.ok_label, or, font(Control::Ok), 2.0, Color::WHITE))
            .on_press(Message::Ok);
        layers.push(theme::place(ok_btn, or.x, or.y, Length::Fixed(or.width), Length::Fixed(or.height)));

        // Title (`predefined_text_label`, control 2: `tahoma_30`, RGB 0,0,0)
        let tr = theme::scale_frac_rect(RECT_TITLE, size);
        let title =
            placed(tk.label(&self.snapshot.title, tr, font(Control::Title), 0.0, Align::Center, false, Color::BLACK));
        layers.push(theme::place(title, tr.x, tr.y, Length::Fixed(tr.width), Length::Fixed(tr.height)));

        // Loading indicator (`predefined_loading_text_label`, control 5: `tahoma_10_bold`, RGB 20,20,20)
        if let Some(ref loading) = self.snapshot.loading_text {
            let lr = theme::scale_frac_rect(RECT_LOADING, size);
            let label = placed(tk.label(loading, lr, font(Control::Loading), 0.0, Align::Center, false, LOADING_COLOR));
            layers.push(theme::place(label, lr.x, lr.y, Length::Fixed(lr.width), Length::Fixed(lr.height)));
        }

        // Both `EECBUIListBox` controls are constructed with `tahoma_12_bold` (`mScaleToControl = 1` ->
        // `FontScale::Window`); the toolkit's `DrawHeader` left the left list bold (no "Special Powers" header) and
        // flips the right list to plain after drawing "Special Powers".
        let cl = theme::scale_frac_rect(RECT_CIV_LIST, size);
        let sl = theme::scale_frac_rect(RECT_STATS_LIST, size);
        let bold_font = self.fonts.control(font(Control::Civilizations), cl, LIST_BORDER, size.height, designed_height);
        let plain = ControlFont { bold: false, ..font(Control::Statistics) };
        let plain_font = self.fonts.control(plain, sl, LIST_BORDER, size.height, designed_height);
        // `UILBString` / `EECBUIListBox` sets `mLineHeight = font.height() + 1`.
        let row_h = bold_font.as_deref().map(|f| (f.line_height() + 1) as f32).unwrap_or(16.0 * sy);

        // Civilization list (`predefined_list_box`, control 3)
        let civ_rows: Vec<Element<'_, Message, R>> = self
            .snapshot
            .civs
            .iter()
            .map(|row| match row {
                ListRow::Header { text, .. } => list_line(bold_font.as_deref(), text, CIV_HEADER_COLOR, row_h),
                ListRow::Item { line, text } => {
                    let selected = self.snapshot.selected == Some(*line);
                    let content = list_line(bold_font.as_deref(), text, Color::BLACK, row_h);
                    button(content)
                        .width(Length::Fill)
                        .height(Length::Fixed(row_h))
                        .padding(0)
                        .style(move |_theme, status| {
                            if selected {
                                button::Style {
                                    background: Some(Color::WHITE.into()),
                                    border: Border { color: LIST_FOCUS_BORDER, width: 1.0, radius: 0.0.into() },
                                    text_color: Color::BLACK,
                                    ..Default::default()
                                }
                            } else {
                                let bg = if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                                    Some(LIST_HOVER_BG.into())
                                } else {
                                    None
                                };
                                button::Style { background: bg, text_color: Color::BLACK, ..Default::default() }
                            }
                        })
                        .on_press(Message::SelectCiv(*line))
                        .into()
                }
            })
            .collect();
        let civ_scroll = scrollable(column(civ_rows).spacing(0.0).width(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|theme, status| {
                let mut st = scrollable::default(theme, status);
                st.vertical_rail.background = None;
                st.vertical_rail.border = Border::default();
                st.vertical_rail.scroller.background = Color::TRANSPARENT.into();
                st
            });
        let civ_box = theme::bevel_frame(
            container(civ_scroll)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(|_| container::Style { background: Some(LIST_BG.into()), ..Default::default() })
                .into(),
            LIST_BORDER,
            true,
        );
        layers.push(theme::place(
            ProbeWrap::new("civ_list", "", civ_box),
            cl.x,
            cl.y,
            Length::Fixed(cl.width),
            Length::Fixed(cl.height),
        ));

        // Selected civilization stats/upgrades list (`predefined_civ_stats_list_box`, control 4)
        let stat_rows: Vec<Element<'_, Message, R>> = self
            .snapshot
            .stats
            .iter()
            .map(|row| match row {
                ListRow::Header { text, bold } => {
                    let f = if *bold { bold_font.as_deref() } else { plain_font.as_deref() };
                    list_line(f, text, STATS_HEADER_COLOR, row_h)
                }
                ListRow::Item { text, .. } => list_line(plain_font.as_deref(), text, Color::BLACK, row_h),
            })
            .collect();
        let stats_scroll = scrollable(column(stat_rows).spacing(0.0).width(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|theme, status| {
                let mut st = scrollable::default(theme, status);
                st.vertical_rail.background = None;
                st.vertical_rail.border = Border::default();
                st.vertical_rail.scroller.background = Color::TRANSPARENT.into();
                st
            });
        let stats_box = theme::bevel_frame(
            container(stats_scroll)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(|_| container::Style { background: Some(LIST_BG.into()), ..Default::default() })
                .into(),
            LIST_BORDER,
            true,
        );
        layers.push(theme::place(
            ProbeWrap::new("stats_list", "", stats_box),
            sl.x,
            sl.y,
            Length::Fixed(sl.width),
            Length::Fixed(sl.height),
        ));

        // the form's hot keys (its open event's `AddHotKey`s): Enter and the keypad's Enter are Ok
        KeyShortcuts::new(Stack::with_children(layers).width(Length::Fill).height(Length::Fill))
            .on_key(Named::Enter, Message::Ok)
            .into()
    }
}

#[cfg(test)]
#[path = "civ_choice_tests.rs"]
mod tests;
