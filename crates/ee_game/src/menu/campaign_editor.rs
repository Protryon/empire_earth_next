//! The campaign editor's events whole (form 24): the original `EEUIECampaignEditorEvents.cpp` (the form's open and
//! close events, its 13 control events, the deferred save and the "save before ..." questions' and the delete
//! question's callbacks) over a host ([`CampaignEditorHost`]) whose calls are each one toolkit call or one call of the
//! editor's model (the original's `EECampaignEditorBehavior`, Rust's whole in `campaign_model.rs`). The form keeps no state of its own; the original's `dynamic_cast` checks are the
//! host's [`EditorControls::is_kind`], asked before each control's read or write, as the original asked them.

use crate::iced_ui::nav::Model;
use crate::menu::campaign_model::{CampaignList, Field};
use ee_base::string_ids;

crate::menu::menu_event::screen_events! {
    /// The editor's events (form 24).
    pub enum CampaignEditorEvent {
        Open = 0x1801,
        Close = 0x1802,
        AddScenario = 0x1803,
        RemoveScenario = 0x1804,
        MoveUp = 0x1805,
        MoveDown = 0x1806,
        Save = 0x1807,
        /// Posted by `Save`, which shows a wait message first.
        SaveContinued = 0x1808,
        SelectCampaign = 0x1809,
        /// The password box's Enter and the password page's OK.
        Password = 0x180a,
        Delete = 0x180b,
        New = 0x180c,
        ToMain = 0x180d,
        ToEditor = 0x180e,
        NameChanged = 0x180f,
        /// The answers to the editor's questions, from here on.
        SaveBeforeOpen = 0x1810,
        DiscardBeforeOpen = 0x1811,
        SaveBeforeNew = 0x1812,
        DiscardBeforeNew = 0x1813,
        SaveBeforeMain = 0x1814,
        DiscardBeforeMain = 0x1815,
        SaveBeforeEditor = 0x1816,
        DiscardBeforeEditor = 0x1817,
        DeleteYes = 0x1818,
    }
}

impl CampaignEditorEvent {
    /// The event of a control event id (`dbuicontrolevents` 190..202, `EECreateCampaignEditorEvent`).
    #[cfg(test)]
    pub(crate) fn of_control(id: u32) -> Option<Self> {
        Some(match id {
            190 => Self::AddScenario,
            191 => Self::Delete,
            192 => Self::NameChanged,
            193 => Self::Save,
            194 => Self::SelectCampaign,
            195 => Self::MoveUp,
            196 => Self::MoveDown,
            197 => Self::RemoveScenario,
            198 => Self::ToMain,
            199 => Self::ToEditor,
            200 | 201 => Self::Password,
            202 => Self::New,
            _ => return None,
        })
    }
}

/// [`EditorControls::is_kind`]'s classes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlKind {
    Edit,
    Label,
    List,
    Combo,
}

crate::menu::menu_event::screen_events! {
    /// The form's controls that the events or the screen read or write, by their `dbuicontrols` numbers.
    #[derive(PartialOrd, Ord)]
    pub enum Control {
        Name = 2,
        Author = 3,
        Email = 7,
        /// The list of campaign files.
        Campaigns = 10,
        Description = 11,
        Available = 14,
        Assets = 15,
        AuthorLabel = 25,
        EmailLabel = 26,
        DescriptionLabel = 27,
        Password = 35,
        /// The list of the campaign's scenarios.
        Scenarios = 40,
        Background = 44,
        BackgroundLabel = 45,
        Civilization = 47,
        CivilizationLabel = 48,
    }
}

/// The two pages of the form: the groups of their controls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Editing = 1,
    Password = 2,
}

const IDS_SELECT_CAMPAIGN_FIRST: u32 = 7208;

/// The class of the control as its form row made it.
pub(crate) fn control_kind(control: Control) -> ControlKind {
    match control {
        Control::Name
        | Control::Author
        | Control::Email
        | Control::Description
        | Control::Password
        | Control::Civilization => ControlKind::Edit,
        Control::AuthorLabel
        | Control::EmailLabel
        | Control::DescriptionLabel
        | Control::BackgroundLabel
        | Control::CivilizationLabel => ControlKind::Label,
        Control::Campaigns | Control::Available | Control::Assets | Control::Scenarios => ControlKind::List,
        Control::Background => ControlKind::Combo,
    }
}

/// The most characters a single-line edit box of the editor takes (`dbuicontrols` `mMaxChars`: 50 for each).
const EDIT_MAX_CHARS: usize = 50;

/// The text edit box `control` holds once `text` is set into it (`UIEditBox::SetText`): a single-line box its first
/// [`EDIT_MAX_CHARS`] characters, the multi-line description its text with each tab four spaces and no carriage
/// return (the lines it wraps, joined: its `GetAllText`).
pub(crate) fn edit_box_text(control: Control, text: &[u8]) -> Vec<u8> {
    let text = &text[..text.iter().position(|&b| b == 0).unwrap_or(text.len())];
    if control == Control::Description {
        let mut out = Vec::with_capacity(text.len());
        for &b in text {
            match b {
                b'\r' => {}
                b'\t' => out.extend_from_slice(b"    "),
                _ => out.push(b),
            }
        }
        return out;
    }
    let end = ee_base::plat_core::utf8::bytes_of_chars(text, EDIT_MAX_CHARS);
    text[..end].to_vec()
}

/// The background combo box's lines from the scenarios' folder's file names (`UIFileComboBox::CreateEntries(1)`):
/// the names that end in `.jpg` or `.JPG` (exactly; a name no longer than its extension matches none), whole, each
/// put where the list's sorted insert puts it (`std::lower_bound` with the case folded: before the lines equal to it).
pub(crate) fn background_lines(names: Vec<Vec<u8>>) -> Vec<Vec<u8>> {
    let mut lines: Vec<Vec<u8>> = Vec::new();
    for name in names {
        let matches = name.len() >= 4 && matches!(&name[name.len() - 4..], b".jpg" | b".JPG");
        if matches {
            let at = lines.partition_point(|line| {
                crate::civilization::civ_list::compare_no_case(line, &name) == std::cmp::Ordering::Less
            });
            lines.insert(at, name);
        }
    }
    lines
}

/// What the editor's events do with the controls of their form, as the toolkit's controls did it.
pub trait EditorControls {
    /// The original's `dynamic_cast` to the control's expected class.
    fn is_kind(&mut self, control: Control, kind: ControlKind) -> bool;
    /// A list box's selected line, when it has one.
    fn list_selected(&mut self, control: Control) -> Option<u32>;
    fn list_count(&mut self, control: Control) -> u32;
    fn list_line(&mut self, control: Control, line: u32) -> Vec<u8>;
    fn list_append(&mut self, control: Control, lines: &[Vec<u8>]);
    /// Selects `line` without the list's event; `scroll` brings it into view.
    fn list_select(&mut self, control: Control, line: u32, scroll: bool);
    fn list_clear_selection(&mut self, control: Control);
    fn list_clear(&mut self, control: Control);
    fn combo_selection(&mut self, control: Control) -> Option<u32>;
    fn combo_count(&mut self, control: Control) -> u32;
    fn combo_line(&mut self, control: Control, line: u32) -> Vec<u8>;
    /// (no event hangs on the background combo box)
    fn combo_select(&mut self, control: Control, line: u32);
    /// Whether the combo box's `line` equals `text` with the case folded.
    fn combo_equals(&mut self, control: Control, line: u32, text: &[u8]) -> bool;
    fn enable_page(&mut self, page: Page, enabled: bool);
    /// An edit box's first line.
    fn first_line(&mut self, control: Control) -> Vec<u8>;
    /// An edit box's whole text.
    fn all_text(&mut self, control: Control) -> Vec<u8>;
    fn set_edit_text(&mut self, control: Control, text: &[u8]);
    fn set_label(&mut self, control: Control, text: &[u8]);
}

/// On the screen's model (`iced_ui::nav::Model`: form 24 is never made). It keeps no wrapped lines, so an edit box's
/// first line is its whole text, and no scroll position: `scroll` does nothing here.
impl EditorControls for Model {
    fn is_kind(&mut self, control: Control, kind: ControlKind) -> bool {
        control_kind(control) == kind
    }
    fn list_selected(&mut self, control: Control) -> Option<u32> {
        self.list_selection_checked(control.number()).filter(|_| Model::list_count(self, control.number()) > 0)
    }
    fn list_count(&mut self, control: Control) -> u32 {
        Model::list_count(self, control.number())
    }
    fn list_line(&mut self, control: Control, line: u32) -> Vec<u8> {
        Model::list_line(self, control.number(), line)
    }
    fn list_append(&mut self, control: Control, lines: &[Vec<u8>]) {
        for line in lines {
            Model::list_append(self, control.number(), line);
        }
    }
    fn list_select(&mut self, control: Control, line: u32, _scroll: bool) {
        Model::list_select(self, control.number(), line, false);
    }
    fn list_clear_selection(&mut self, control: Control) {
        Model::list_clear_selection(self, control.number());
    }
    fn list_clear(&mut self, control: Control) {
        Model::list_clear(self, control.number());
    }
    fn combo_selection(&mut self, control: Control) -> Option<u32> {
        self.combo_selection_checked(control.number())
    }
    fn combo_count(&mut self, control: Control) -> u32 {
        self.combo_lines(control.number()).len() as u32
    }
    fn combo_line(&mut self, control: Control, line: u32) -> Vec<u8> {
        self.combo_lines(control.number()).get(line as usize).cloned().unwrap_or_default()
    }
    fn combo_select(&mut self, control: Control, line: u32) {
        Model::combo_select(self, control.number(), line);
    }
    fn combo_equals(&mut self, control: Control, line: u32, text: &[u8]) -> bool {
        let line = EditorControls::combo_line(self, control, line);
        crate::civilization::civ_list::compare_no_case(&line, text) == std::cmp::Ordering::Equal
    }
    fn enable_page(&mut self, page: Page, enabled: bool) {
        self.set_group_enabled(page as u32, enabled);
    }
    fn first_line(&mut self, control: Control) -> Vec<u8> {
        self.edit_text(control.number())
    }
    fn all_text(&mut self, control: Control) -> Vec<u8> {
        self.edit_text(control.number())
    }
    fn set_edit_text(&mut self, control: Control, text: &[u8]) {
        Model::set_edit_text(self, control.number(), &edit_box_text(control, text));
    }
    fn set_label(&mut self, control: Control, text: &[u8]) {
        Model::set_label(self, control.number(), text);
    }
}

/// The background combo box made again: the pictures' `lines` with the "none" line put first and selected.
pub(crate) fn fill_backgrounds(m: &mut Model, lines: Vec<Vec<u8>>, none: &[u8]) {
    m.combo_fill(Control::Background.number(), lines);
    m.combo_insert(Control::Background.number(), none, 0);
    m.combo_select(Control::Background.number(), 0);
}

/// The toolkit's and the model's calls, on the event's form. Texts are the game's UTF-8 bytes.
pub trait CampaignEditorHost: EditorControls {
    fn launch_scenario_editor(&mut self, world: &mut ee_sim::World);
    fn post_save_continuation(&mut self);
    fn close_screen(&mut self);
    fn reset(&mut self, world: &mut ee_sim::World);
    fn new_campaign(&mut self) -> i32;
    fn unlocked(&mut self) -> bool;
    fn password_entered(&mut self) -> bool;
    fn save(&mut self, world: &mut ee_sim::World) -> bool;
    fn list_ok(&mut self) -> bool;
    fn changed(&mut self, control: Control, field: Field) -> bool;
    fn field(&mut self, field: Field) -> Vec<u8>;
    fn set_field(&mut self, field: Field, text: &[u8]);
    fn campaign_list(&mut self, list: CampaignList, world: &mut ee_sim::World) -> Vec<Vec<u8>>;
    fn error(&mut self) -> Vec<u8>;
    fn string(&mut self, id: u32) -> Vec<u8>;
    fn campaign_extension(&mut self) -> Vec<u8>;
    fn add_scenario(&mut self, text: &[u8]) -> bool;
    fn remove_scenario(&mut self, text: &[u8]) -> bool;
    fn move_scenario(&mut self, text: &[u8], delta: i32) -> bool;
    fn delete(&mut self, text: &[u8]) -> bool;
    fn load(&mut self, text: &[u8], world: &mut ee_sim::World) -> bool;
    fn question(&mut self, prompt: CampaignPrompt, text: &[u8]);
    fn translate(&mut self, text: &[u8]) -> Vec<u8>;
    fn message(&mut self, text: &[u8], close: bool);
    fn none_found(&mut self, text: &[u8]);
    /// The background combo box filled again with the scenarios' pictures, its "none" line first and selected; `setup`:
    /// by the form's open, which set the box's search path and extensions first.
    fn fill_backgrounds(&mut self, setup: bool);
}

/// An edit box's first line, or with `all` its whole text; `None` when the control is not an edit box.
fn read_edit<H: CampaignEditorHost + ?Sized>(h: &mut H, control: Control, all: bool) -> Option<Vec<u8>> {
    if !h.is_kind(control, ControlKind::Edit) {
        return None;
    }
    Some(if all { h.all_text(control) } else { h.first_line(control) })
}

/// `ReadAuthor`: the background combo box's selected file (empty for none); `None` when it is not one.
fn read_background<H: CampaignEditorHost + ?Sized>(h: &mut H) -> Option<Vec<u8>> {
    if !h.is_kind(Control::Background, ControlKind::Combo) {
        return None;
    }
    Some(h.combo_selection(Control::Background).map_or_else(Vec::new, |line| h.combo_line(Control::Background, line)))
}

/// `ReadForm`: the form's fields into the model in the original's order, stopping at the first missing control.
fn read_form<H: CampaignEditorHost + ?Sized>(h: &mut H) -> bool {
    let reads = [
        (Control::Name, false, Field::Name),
        (Control::Description, true, Field::Description),
        (Control::Author, false, Field::Author),
        (Control::Email, false, Field::Email),
        (Control::Password, true, Field::Password),
        (Control::Civilization, true, Field::Civilization),
    ];
    for (control, all, which) in reads {
        match read_edit(h, control, all) {
            Some(text) => h.set_field(which, &text),
            None => return false,
        }
    }
    match read_background(h) {
        Some(text) => {
            h.set_field(Field::Background, &text);
            true
        }
        None => false,
    }
}

/// A text into an edit box and its read-only label, each if it is one.
fn show_edit_and_label<H: CampaignEditorHost + ?Sized>(h: &mut H, edit: Control, label: Control, text: &[u8]) {
    if h.is_kind(edit, ControlKind::Edit) {
        h.set_edit_text(edit, text);
    }
    if h.is_kind(label, ControlKind::Label) {
        h.set_label(label, text);
    }
}

fn show_password<H: CampaignEditorHost + ?Sized>(h: &mut H, text: &[u8]) {
    if h.is_kind(Control::Password, ControlKind::Edit) {
        h.set_edit_text(Control::Password, text);
    }
}

/// `ShowAuthor`: the background selected by name (case-insensitive), else a new "none" line; its label.
fn show_background<H: CampaignEditorHost + ?Sized>(h: &mut H, text: &[u8]) {
    let mut found = false;
    if h.is_kind(Control::Background, ControlKind::Combo) {
        let mut i = 0;
        while i < h.combo_count(Control::Background) {
            if h.combo_equals(Control::Background, i, text) {
                found = true;
                h.combo_select(Control::Background, i);
                break;
            }
            i += 1;
        }
        if !found {
            h.fill_backgrounds(false);
        }
    }
    if h.is_kind(Control::BackgroundLabel, ControlKind::Label) {
        h.set_label(Control::BackgroundLabel, if found { text } else { b"" });
    }
}

/// `ShowCampaigns`, `ShowAvailableScenarios`, `ShowCampaignScenarios`: a list box refilled from the model, its
/// selected line index kept.
fn show_list<H: CampaignEditorHost + ?Sized>(
    h: &mut H,
    list: CampaignList,
    control: Control,
    sim_world: &mut ee_sim::World,
) {
    let lines = h.campaign_list(list, sim_world);
    if !h.is_kind(control, ControlKind::List) {
        return;
    }
    let kept = h.list_selected(control);
    h.list_clear(control);
    h.list_append(control, &lines);
    if let Some(line) = kept {
        h.list_select(control, line, true);
    }
}

/// `ShowScenarioList`: the files the campaign uses, and the model's error when it reports one.
fn show_scenario_list<H: CampaignEditorHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    let lines = h.campaign_list(CampaignList::ScenarioList, sim_world);
    let ok = h.list_ok();
    if h.is_kind(Control::Assets, ControlKind::List) {
        h.list_clear(Control::Assets);
        h.list_append(Control::Assets, &lines);
    }
    if !ok {
        let text = h.error();
        h.message(&text, true);
    }
}

fn show_scenario_lists<H: CampaignEditorHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    show_list(h, CampaignList::Available, Control::Available, sim_world);
    show_list(h, CampaignList::Scenarios, Control::Scenarios, sim_world);
    show_scenario_list(h, sim_world);
}

/// `RefreshForm`: the model's fields and every list, then the page for its lock state.
fn refresh<H: CampaignEditorHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    let name = h.field(Field::Name);
    if h.is_kind(Control::Name, ControlKind::Edit) {
        let text = h.translate(&name);
        h.set_edit_text(Control::Name, &text);
    }
    let author = h.field(Field::Author);
    show_edit_and_label(h, Control::Author, Control::AuthorLabel, &author);
    let email = h.field(Field::Email);
    show_edit_and_label(h, Control::Email, Control::EmailLabel, &email);
    let background = h.field(Field::Background);
    show_background(h, &background);
    let civilization = h.field(Field::Civilization);
    let text = h.translate(&civilization);
    show_edit_and_label(h, Control::Civilization, Control::CivilizationLabel, &text);
    let description = h.field(Field::Description);
    let text = h.translate(&description);
    show_edit_and_label(h, Control::Description, Control::DescriptionLabel, &text);
    show_list(h, CampaignList::Campaigns, Control::Campaigns, sim_world);
    show_scenario_lists(h, sim_world);
    // the editing page, or the password page for a locked campaign
    h.enable_page(Page::Password, false);
    h.enable_page(Page::Editing, true);
    if !h.unlocked() {
        h.enable_page(Page::Editing, false);
        h.enable_page(Page::Password, true);
    }
}

/// `CheckUnsavedChanges`: an unlocked campaign with an entered password or a changed name, author, email or password.
fn unsaved<H: CampaignEditorHost + ?Sized>(h: &mut H) -> bool {
    h.unlocked()
        && (h.password_entered()
            || [
                (Control::Name, Field::Name),
                (Control::Author, Field::Author),
                (Control::Email, Field::Email),
                (Control::Password, Field::Password),
            ]
            .iter()
            .any(|&(control, which)| h.changed(control, which)))
}

/// `NewCampaign`: the model reset to a new campaign, the file selection cleared and the form refreshed.
fn new_campaign<H: CampaignEditorHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) -> i32 {
    let mut r = h.new_campaign();
    if r == 0 {
        if h.is_kind(Control::Campaigns, ControlKind::List) {
            h.list_clear_selection(Control::Campaigns);
            show_password(h, b"");
            refresh(h, sim_world);
        } else {
            r = 3;
        }
    }
    r
}

/// `GetSelectedCampaign`: the selected campaign's file name (with the campaign extension).
fn selected_campaign<H: CampaignEditorHost + ?Sized>(h: &mut H) -> Option<Vec<u8>> {
    if !h.is_kind(Control::Campaigns, ControlKind::List) {
        return None;
    }
    let line = h.list_selected(Control::Campaigns)?;
    let mut name = h.list_line(Control::Campaigns, line);
    // ((const char*) of the line: up to a 0 byte)
    if let Some(end) = name.iter().position(|&b| b == 0) {
        name.truncate(end);
    }
    name.extend(h.campaign_extension());
    Some(name)
}

/// The selected line of a scenario list; the available list's must not be empty.
fn selected_scenario<H: CampaignEditorHost + ?Sized>(h: &mut H, control: Control) -> Option<Vec<u8>> {
    if !h.is_kind(control, ControlKind::List) {
        return None;
    }
    let line = h.list_selected(control)?;
    let name = h.list_line(control, line);
    (control != Control::Available || !name.is_empty()).then_some(name)
}

/// `OpenCampaign`: the selected campaign loaded and shown; a load error shown and a new campaign started. 3 when
/// none is selected.
fn open_campaign<H: CampaignEditorHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) -> i32 {
    let Some(name) = selected_campaign(h) else {
        return 3;
    };
    if h.load(&name, sim_world) {
        show_password(h, b"");
        refresh(h, sim_world);
        0
    } else {
        let text = h.error();
        h.message(&text, true);
        new_campaign(h, sim_world);
        3
    }
}

/// `SaveCampaignNow`: the form read and the campaign saved at once (the questions' saves); 0 when saved.
fn save_now<H: CampaignEditorHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) -> i32 {
    if !read_form(h) {
        refresh(h, sim_world);
        return 1;
    }
    if !h.save(sim_world) {
        let text = h.error();
        h.message(&text, true);
        return 1;
    }
    show_list(h, CampaignList::Campaigns, Control::Campaigns, sim_world);
    0
}

/// `MoveSelection`: the campaign's scenario list's selection moved (not above the top).
fn move_selection<H: CampaignEditorHost + ?Sized>(h: &mut H, delta: i32) -> bool {
    if !h.is_kind(Control::Scenarios, ControlKind::List) {
        return false;
    }
    let Some(line) = h.list_selected(Control::Scenarios) else {
        return false;
    };
    // (long)(inDelta + unsigned long): 32-bit, wrapping
    let index = (line as i32).wrapping_add(delta);
    if index < 0 {
        return false;
    }
    h.list_select(Control::Scenarios, index as u32, true);
    true
}

/// The prompt selects both the localized text and its callback pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CampaignPrompt {
    Open,
    New,
    Main,
    Editor,
    Delete,
}
fn ask<H: CampaignEditorHost + ?Sized>(h: &mut H, prompt: CampaignPrompt) {
    let id = match prompt {
        CampaignPrompt::Open => string_ids::IDS_SAVE_CURRENT_CAMPAIGN_BEFORE_LOADING,
        CampaignPrompt::New => string_ids::IDS_SAVE_CURRENT_CAMPAIGN_BEFORE_CREATING,
        CampaignPrompt::Main | CampaignPrompt::Editor => string_ids::IDS_SAVE_CURRENT_CAMPAIGN_BEFORE_EXITING,
        CampaignPrompt::Delete => string_ids::IDS_DELETE_SELECTED_FILE,
    };
    let text = h.string(id);
    h.question(prompt, &text);
}

/// One of the editor's events: its `ProcessEvent` result (a question's answer is 0).
pub fn dispatch<H: CampaignEditorHost + ?Sized>(
    h: &mut H,
    event: CampaignEditorEvent,
    sim_world: &mut ee_sim::World,
) -> i32 {
    match event {
        CampaignEditorEvent::Open => {
            h.fill_backgrounds(true);
            h.reset(sim_world);
            let r = new_campaign(h, sim_world);
            refresh(h, sim_world);
            r
        }
        CampaignEditorEvent::AddScenario | CampaignEditorEvent::RemoveScenario => {
            let changed = if event == CampaignEditorEvent::AddScenario {
                selected_scenario(h, Control::Available).is_some_and(|name| h.add_scenario(&name))
            } else {
                selected_scenario(h, Control::Scenarios).is_some_and(|name| h.remove_scenario(&name))
            };
            if changed {
                show_scenario_lists(h, sim_world);
                0
            } else {
                1
            }
        }
        CampaignEditorEvent::MoveUp | CampaignEditorEvent::MoveDown => {
            let delta = if event == CampaignEditorEvent::MoveUp { -1 } else { 1 };
            match selected_scenario(h, Control::Scenarios) {
                Some(name) if h.move_scenario(&name, delta) && move_selection(h, delta) => {
                    refresh(h, sim_world);
                    0
                }
                _ => 1,
            }
        }
        CampaignEditorEvent::Save => {
            // Please wait, and the save posted (it runs after the message shows)
            let text = h.string(string_ids::IDS_PLEASE_WAIT);
            h.message(&text, false);
            h.post_save_continuation();
            0
        }
        CampaignEditorEvent::SaveContinued => {
            if read_form(h) {
                if !h.save(sim_world) {
                    // the error's message closes the wait message
                    let text = h.error();
                    h.none_found(&text);
                    return 0;
                }
                show_list(h, CampaignList::Campaigns, Control::Campaigns, sim_world);
            }
            refresh(h, sim_world);
            h.close_screen();
            0
        }
        CampaignEditorEvent::SelectCampaign => {
            if unsaved(h) {
                ask(h, CampaignPrompt::Open);
                0
            } else {
                open_campaign(h, sim_world)
            }
        }
        CampaignEditorEvent::Password => {
            if let Some(password) = read_edit(h, Control::Password, true) {
                read_form(h);
                h.set_field(Field::Password, &password);
                refresh(h, sim_world);
            }
            3
        }
        CampaignEditorEvent::Delete => {
            if selected_campaign(h).is_some() {
                ask(h, CampaignPrompt::Delete);
            } else {
                let text = h.string(IDS_SELECT_CAMPAIGN_FIRST);
                h.message(&text, true);
            }
            0
        }
        CampaignEditorEvent::New => {
            if unsaved(h) {
                ask(h, CampaignPrompt::New);
                0
            } else {
                new_campaign(h, sim_world)
            }
        }
        CampaignEditorEvent::ToMain => {
            if unsaved(h) {
                ask(h, CampaignPrompt::Main);
            } else {
                h.close_screen();
            }
            0
        }
        CampaignEditorEvent::ToEditor => {
            if unsaved(h) {
                ask(h, CampaignPrompt::Editor);
            } else {
                h.launch_scenario_editor(sim_world);
            }
            0
        }
        CampaignEditorEvent::SaveBeforeOpen => {
            // a save that adds a file to the list moves the selection down a line first
            let count = h.list_count(Control::Campaigns);
            if save_now(h, sim_world) == 0 {
                if count < h.list_count(Control::Campaigns) {
                    if let Some(line) = h.list_selected(Control::Campaigns) {
                        h.list_select(Control::Campaigns, line.wrapping_add(1), false);
                    }
                }
                open_campaign(h, sim_world);
            }
            0
        }
        CampaignEditorEvent::DiscardBeforeOpen => {
            open_campaign(h, sim_world);
            0
        }
        CampaignEditorEvent::SaveBeforeNew => {
            if save_now(h, sim_world) == 0 {
                new_campaign(h, sim_world);
            }
            0
        }
        CampaignEditorEvent::DiscardBeforeNew => {
            new_campaign(h, sim_world);
            0
        }
        CampaignEditorEvent::SaveBeforeMain => {
            if save_now(h, sim_world) == 0 {
                h.close_screen();
            }
            0
        }
        CampaignEditorEvent::DiscardBeforeMain => {
            h.close_screen();
            0
        }
        CampaignEditorEvent::SaveBeforeEditor => {
            if save_now(h, sim_world) == 0 {
                h.launch_scenario_editor(sim_world);
            }
            0
        }
        CampaignEditorEvent::DiscardBeforeEditor => {
            h.launch_scenario_editor(sim_world);
            0
        }
        CampaignEditorEvent::DeleteYes => {
            // the selected file deleted, the next selection opened (or a new campaign); the error shown
            // (the error is the delete's, empty when nothing was selected)
            let deleted = selected_campaign(h).map(|name| h.delete(&name));
            if deleted == Some(true) {
                refresh(h, sim_world);
                if open_campaign(h, sim_world) == 3 {
                    h.new_campaign();
                    refresh(h, sim_world);
                }
            } else {
                let text = if deleted.is_some() { h.error() } else { Vec::new() };
                h.message(&text, true);
            }
            0
        }
        CampaignEditorEvent::Close | CampaignEditorEvent::NameChanged => 0,
    }
}

#[cfg(test)]
mod golden;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_control_table() {
        assert_eq!(CampaignEditorEvent::of_control(189), None);
        assert_eq!(CampaignEditorEvent::of_control(200), Some(CampaignEditorEvent::Password));
        assert_eq!(CampaignEditorEvent::of_control(201), Some(CampaignEditorEvent::Password));
        assert_eq!(CampaignEditorEvent::of_control(203), None);
    }

    #[test]
    fn the_forms_controls_are_of_their_rows_classes() {
        assert_eq!(control_kind(Control::Name), ControlKind::Edit);
        assert_eq!(control_kind(Control::Description), ControlKind::Edit);
        assert_eq!(control_kind(Control::CivilizationLabel), ControlKind::Label);
        assert_eq!(control_kind(Control::Scenarios), ControlKind::List);
        assert_eq!(control_kind(Control::Background), ControlKind::Combo);
        assert_eq!(Control::from_number(20), None);
    }

    #[test]
    fn the_backgrounds_are_the_jpg_files_sorted_as_the_list_inserts_them() {
        let names = ["b.jpg", "A.JPG", "c.Jpg", "x.txt", ".jpg", "jpg", "a.jpg", "B.jpg"];
        let lines = background_lines(names.iter().map(|n| n.as_bytes().to_vec()).collect());
        let lines: Vec<String> = lines.into_iter().map(|l| String::from_utf8(l).unwrap()).collect();
        // case folded; an equal one goes before those already there (`lower_bound`)
        assert_eq!(lines, [".jpg", "a.jpg", "A.JPG", "B.jpg", "b.jpg"]);
    }

    #[test]
    fn the_edit_boxes_hold_what_set_text_leaves() {
        let long = "x".repeat(60);
        assert_eq!(edit_box_text(Control::Name, long.as_bytes()).len(), 50);
        assert_eq!(edit_box_text(Control::Name, "é".repeat(60).as_bytes()).len(), 100, "characters, not bytes");
        assert_eq!(edit_box_text(Control::Description, long.as_bytes()).len(), 60, "no limit on the description");
        assert_eq!(edit_box_text(Control::Description, b"a\r\nb\tc"), b"a\nb    c");
        assert_eq!(edit_box_text(Control::Author, b"a\0b"), b"a");
    }

    #[test]
    fn the_control_calls_on_the_model() {
        let mut model = Model::default();
        let m: &mut dyn EditorControls = &mut model;
        m.list_append(Control::Available, &[b"Scen1".to_vec(), b"Scen2".to_vec()]);
        assert_eq!(m.list_count(Control::Available), 2);
        assert_eq!(m.list_selected(Control::Available), None);
        m.list_select(Control::Available, 9, true);
        assert_eq!(m.list_selected(Control::Available), Some(1), "past the end: the last line");
        assert_eq!(m.list_line(Control::Available, 0), b"Scen1");
        assert_eq!(m.list_line(Control::Available, 1), b"Scen2");
        assert!(!m.is_kind(Control::Password, ControlKind::List));
        m.set_edit_text(Control::Name, b"Odyssey");
        assert_eq!(m.all_text(Control::Name), b"Odyssey");
        m.enable_page(Page::Password, false);
        fill_backgrounds(&mut model, vec![b"rome.jpg".to_vec()], b"<NONE>");
        assert_eq!(model.combo_lines(Control::Background.number()), [b"<NONE>".to_vec(), b"rome.jpg".to_vec()]);
        assert_eq!(EditorControls::combo_selection(&mut model, Control::Background), Some(0));
        assert!(model.combo_equals(Control::Background, 1, b"ROME.JPG"));
        assert_eq!(model.group_enabled(Page::Password as u32), Some(false));
    }
}
