//! The Civilization Builder screen (form 7 `civbuilder_main_form`) and its modal sub-dialogs
//! (form 15 `civbuilder_new_civilization_form`, form 16 `civbuilder_save_civilization_form`,
//! form 17 `civbuilder_load_civilization_form`) in iced.
//!
//! All state changes are dispatched through `civilization::civ_builder` and `civilization::civ_whole`
//! (`Action::Event`, `Action::BuyUpgrade`, `Action::ReturnUpgrade`, `Action::SetEditText`,
//! `Action::SelectFile`), never touching the simulation world directly. Layout coordinates follow
//! `dbuicontrols.csv` and `dbuiback.csv`, expressed as fractions of the 1024 x 768 design canvas
//! and scaled to the viewport.

mod assets;
mod dialogs;
mod geometry;
mod lists;
#[cfg(not(target_os = "unknown"))]
pub(crate) mod live;
mod main_form;
mod scrolling;
mod snapshot;
mod widgets;

use super::ScreenId;
#[cfg(not(target_os = "unknown"))]
use ee_base::string_ids;
use ee_iced::probe::ProbeTag;
use ee_iced::{ButtonSkin, Element, FlatButton, PanelSkin, ProbeWrap, Rgba, SkinnedButton, SkinnedPanel, UiRenderer};
use iced_core::layout::{self, Layout};
use iced_core::widget::tree::{self, Tree};
use iced_core::widget::{Operation, Widget};
use iced_core::{
    image as core_image, mouse, renderer, Background, Border, Color, ContentFit, Event, Length, Rectangle, Shell, Size,
};
use iced_widget::{button, container, image, row, text_input, Space, Stack};

use super::theme::{self, DESIGN};
use super::toolkit_text::{Align, ControlFont, FontCache, TextLayout};
use super::ui_db::{ScreenFonts, UiDb};
use crate::civilization::civ_builder::CivBuilderEvent;
use crate::civilization::civ_builder_model::{BuilderForm, FileDialog};
#[cfg(not(target_os = "unknown"))]
use crate::civilization::civ_builder_model::{CivBuilderForms, ShownPoints};
#[cfg(not(target_os = "unknown"))]
use crate::civilization::civ_list::UpgradeLine;
#[cfg(not(target_os = "unknown"))]
use crate::civilization::civ_list_state::CivListBox;
use crate::civilization::civ_whole::NameField;
#[cfg(not(target_os = "unknown"))]
use ee_base::string_ids::IDS_SPECIAL_POWERS;

pub use assets::Assets;
use assets::{INDEX_AVAILABLE_LIST, INDEX_FILE_LIST, INDEX_PURCHASED_LIST};
pub(crate) use geometry::*;
#[cfg(test)]
use scrolling::WHEEL_STEP_ROWS;
pub(crate) use scrolling::{list_needs_scrollbar, visible_row_count, wheel_delta_rows, ScrollGeometry, ScrollRange};
pub use scrolling::{ScrollList, ScrollOffsets};
#[cfg(not(target_os = "unknown"))]
pub use snapshot::{upgrade_rows, CivTexts};
pub use snapshot::{DialogSnapshot, MainSnapshot, Snapshot, UpgradeRow};
use widgets::{clip_text, ModalLayer, ScrollListViewport, ToolkitScrollbar};

/// The help banner's delay (`dbuiforms.csv` civbuilder_main_form and its dialogs: `mHelpTextTimeDelay` 800).
pub const HELP_DELAY: theme::HelpDelay = theme::HelpDelay::ms(800);

/// Which medallion button on Form 7 is hovered (for the tooltip banner).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HelpTarget {
    Load,
    Save,
    Accept,
    Exit,
}

/// Messages produced by Civilization Builder widgets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    Press(CivBuilderEvent),
    Hover(HelpTarget, bool),
    BuyUpgrade(u32),
    ReturnUpgrade(u32),
    NameDialogInput(String),
    NameDialogSubmit,
    SaveNameInput(String),
    SaveNameSubmit,
    SelectSaveFile(usize),
    SelectLoadFile(usize),
    ScrollSet { list: ScrollList, offset: usize },
}

/// Actions returned to the UI thread for dispatch through `civilization::civ_builder` / `civilization::civ_whole`.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Action {
    Event(CivBuilderEvent),
    BuyUpgrade {
        line: u32,
    },
    ReturnUpgrade {
        line: u32,
    },
    TypeName(NameField, String),
    SelectFile {
        dialog: FileDialog,
        line: u32,
        event: Option<CivBuilderEvent>,
    },
    /// The list's first line shown set (its scroll bar moved).
    Scroll {
        list: ScrollList,
        offset: usize,
    },
}

/// The Civilization Builder screen state (form 7 + optional modal sub-dialog 15/16/17).
pub struct CivBuilderScreen {
    assets: Assets,
    snap: Snapshot,
    help: Option<HelpTarget>,
    /// the pointer's rest (the help banner's delay)
    pointer_rest: std::time::Duration,
    /// where the help banner shows (the pointer when it matured)
    help_at: theme::HelpAnchor,
    /// The four lists' first lines shown.
    scroll: ScrollOffsets,
    /// True while Form 15 (`DialogSnapshot::Name`) has its initial all-selected text (`UIEditBox` focus highlight).
    name_all_selected: bool,
    /// The toolkit's fonts for the labels (`toolkit_text`; every civ builder text control scales to its rectangle).
    fonts: FontCache,
}

/// A control's rectangle (`rect`: its `dbuicontrols.csv` fractions in 1024 x 768 design pixels) laid out as the
/// toolkit lays it out (`theme::scale_frac_rect`: whole inclusive pixels).
pub fn control_rect(rect: [f32; 4], size: Size) -> Rectangle {
    let [l, t, r, b] = rect;
    theme::scale_frac_rect([l / DESIGN.width, t / DESIGN.height, r / DESIGN.width, b / DESIGN.height], size)
}

/// The pixels a bottom medallion button's picture covers: the control's own inclusive rectangle. Unlike the
/// scenario intro's icons (`theme::bitmap_frac_rect`, a pixel more right and down), the toolkit draws these skinned
/// buttons' 128 x 128 cuts within the control (measured at 1024 x 768 on civ-builder / -load / -save / -name: the
/// picture one pixel wider and taller drew every medallion's right and bottom edges a pixel past the toolkit's).
fn bitmap_rect(rect: [f32; 4], size: Size) -> Rectangle {
    control_rect(rect, size)
}

/// A placed text as an element (nothing when there is no text).
fn placed<'a, R: UiRenderer + 'static>(text: Option<ee_iced::PlacedText>) -> Element<'a, Message, R> {
    match text {
        Some(t) => t.into(),
        None => Space::new().into(),
    }
}

impl CivBuilderScreen {
    /// How long the game's pointer has rested and where it is (the runtime's, each frame): the help banner waits
    /// for [`HELP_DELAY`] and shows at the pointer of that frame ([`theme::HelpAnchor`]).
    pub fn set_pointer_rest(&mut self, rested: std::time::Duration, pointer: iced_core::Point) {
        self.pointer_rest = rested;
        self.help_at.frame(HELP_DELAY.shown(self.help_key(), rested), pointer);
    }

    /// The hovered medallion whose help waits (the runtime's help delay).
    pub fn help_key(&self) -> Option<theme::HelpKey> {
        self.help.map(|t| t as theme::HelpKey)
    }

    /// The scale the screen is drawn at (the frame's physical pixels per logical one): its text's drop shadow
    /// depends on it.
    pub fn set_render_scale(&mut self, scale: f32) {
        self.fonts.set_render_scale(scale);
    }

    /// The font of the control `control` of the screen (its `dbuicontrols` record).
    fn font(&self, screen: ScreenId, control: u32) -> ControlFont {
        self.assets.fonts.of(screen, control)
    }

    /// The screen's pictures to upload before its first frame ([`Assets::preload_images`]).
    pub fn preload_images(&self) -> Vec<iced_core::image::Handle> {
        self.assets.preload_images()
    }

    pub fn new(assets: Assets, snap: Snapshot) -> Self {
        let scroll = snap.scroll;
        let name_all_selected = matches!(snap.dialog, DialogSnapshot::Name { .. });
        CivBuilderScreen {
            assets,
            snap,
            help: None,
            pointer_rest: std::time::Duration::ZERO,
            help_at: theme::HelpAnchor::default(),
            scroll,
            name_all_selected,
            fonts: FontCache::default(),
        }
    }

    /// Current scroll offset (first visible row index) for `list`.
    #[cfg(test)]
    pub(crate) fn scroll_offset(&self, list: ScrollList) -> usize {
        self.scroll.get(list)
    }

    /// The form on top.
    pub fn active_form(&self) -> BuilderForm {
        self.snap.dialog.form()
    }

    /// Rectangle of the covering modal form (Form 15 uses `RECT_NAME_BG`, Forms 16/17 use `RECT_DIALOG_BG`),
    /// matching the original `ResetClippedForms` bounds.
    pub(crate) fn modal_covering_rect(&self, size: Size) -> Option<Rectangle> {
        match self.snap.dialog {
            DialogSnapshot::None => None,
            DialogSnapshot::Name { .. } => Some(control_rect(RECT_NAME_BG, size)),
            DialogSnapshot::Save { .. } | DialogSnapshot::Load { .. } => Some(control_rect(RECT_DIALOG_BG, size)),
        }
    }

    /// Replaces the snapshot when a form (re)opens.
    pub fn set_snapshot(&mut self, snap: Snapshot) {
        self.scroll = snap.scroll;
        self.name_all_selected = matches!(snap.dialog, DialogSnapshot::Name { .. });
        self.snap = snap;
        self.help = None;
    }

    /// Refreshes the snapshot on live state changes (e.g. after buying/returning an upgrade).
    pub fn refresh_snapshot(&mut self, snap: Snapshot) {
        if self.snap.dialog.form() != snap.dialog.form() {
            self.help = None;
            self.name_all_selected = matches!(snap.dialog, DialogSnapshot::Name { .. });
            self.scroll.save_files = snap.scroll.save_files;
            self.scroll.load_files = snap.scroll.load_files;
        }
        if snap.scroll.available != self.snap.scroll.available {
            self.scroll.available = snap.scroll.available;
        }
        if snap.scroll.purchased != self.snap.scroll.purchased {
            self.scroll.purchased = snap.scroll.purchased;
        }
        if snap.scroll.save_files != self.snap.scroll.save_files {
            self.scroll.save_files = snap.scroll.save_files;
        }
        if snap.scroll.load_files != self.snap.scroll.load_files {
            self.scroll.load_files = snap.scroll.load_files;
        }
        self.snap = snap;
    }

    /// Processes a widget message and returns any UI-thread actions.
    pub fn update(&mut self, message: Message) -> Vec<Action> {
        match message {
            Message::Press(event) => vec![Action::Event(event)],
            Message::Hover(target, true) => {
                self.help = Some(target);
                Vec::new()
            }
            Message::Hover(target, false) => {
                if self.help == Some(target) {
                    self.help = None;
                }
                Vec::new()
            }
            Message::BuyUpgrade(line) => {
                if self.snap.main.locked {
                    Vec::new()
                } else {
                    vec![Action::BuyUpgrade { line }]
                }
            }
            Message::ReturnUpgrade(line) => {
                if self.snap.main.locked {
                    Vec::new()
                } else {
                    vec![Action::ReturnUpgrade { line }]
                }
            }
            Message::NameDialogInput(text) => {
                self.name_all_selected = false;
                if let DialogSnapshot::Name { name, .. } = &mut self.snap.dialog {
                    *name = text.clone();
                }
                vec![Action::TypeName(NameField::Civilization, text)]
            }
            Message::NameDialogSubmit => vec![Action::Event(CivBuilderEvent::AcceptChangeName)],
            Message::SaveNameInput(text) => {
                if let DialogSnapshot::Save { name, .. } = &mut self.snap.dialog {
                    *name = text.clone();
                }
                vec![Action::TypeName(NameField::File, text)]
            }
            Message::SaveNameSubmit => vec![Action::Event(CivBuilderEvent::AcceptSave)],
            Message::SelectSaveFile(idx) => {
                if let DialogSnapshot::Save { files, selected, name, .. } = &mut self.snap.dialog {
                    *selected = Some(idx);
                    if let Some(f) = files.get(idx) {
                        *name = f.clone();
                    }
                }
                vec![Action::SelectFile {
                    dialog: FileDialog::Save,
                    line: idx as u32,
                    event: Some(CivBuilderEvent::SaveNameSelected),
                }]
            }
            Message::SelectLoadFile(idx) => {
                if let DialogSnapshot::Load { selected, .. } = &mut self.snap.dialog {
                    *selected = Some(idx);
                }
                vec![Action::SelectFile { dialog: FileDialog::Load, line: idx as u32, event: None }]
            }
            Message::ScrollSet { list, offset } => {
                self.scroll.set(list, offset);
                vec![Action::Scroll { list, offset }]
            }
        }
    }

    fn help_text(&self) -> Option<&str> {
        let s = match self.help? {
            HelpTarget::Load => &self.snap.main.help_load,
            HelpTarget::Save => &self.snap.main.help_save,
            HelpTarget::Accept => &self.snap.main.help_accept,
            HelpTarget::Exit => &self.snap.main.help_exit,
        };
        (!s.is_empty()).then_some(s.as_str())
    }

    /// The screen laid out at `size` (`R`: the game's renderer, or a test's).
    pub fn view<R: UiRenderer + 'static>(&self, size: Size) -> Element<'_, Message, R> {
        let mut layers: Vec<Element<'_, Message, R>> = Vec::with_capacity(28);
        let main_interactive = matches!(self.snap.dialog, DialogSnapshot::None);
        self.push_main_layers::<R>(&mut layers, size, main_interactive);
        if !main_interactive {
            // Render modal sub-dialog in its own forced layer so its panel and buttons draw strictly above
            // Form 7's text (including text inside ScrollListViewport's layer).
            let mut dialog_layers: Vec<Element<'_, Message, R>> = Vec::with_capacity(12);
            self.push_dialog_layers::<R>(&mut dialog_layers, size);
            layers.push(
                ModalLayer {
                    child: Stack::with_children(dialog_layers).width(Length::Fill).height(Length::Fill).into(),
                }
                .into(),
            );
        }
        Stack::with_children(layers).width(Length::Fill).height(Length::Fill).into()
    }
}

#[cfg(test)]
#[path = "civ_builder_tests.rs"]
mod tests;
