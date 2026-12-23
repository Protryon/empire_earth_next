//! The campaign editor's events whole (form 24): the original `EEUIECampaignEditorEvents.cpp` (the form's open and
//! close events, its 13 control events, the deferred save and the "save before ..." questions' and the delete
//! question's callbacks) over a host ([`CampaignEditorHost`]) whose calls are each one toolkit call or one call of the
//! editor's model (the original's `EECampaignEditorBehavior`, Rust's whole in `campaign_model.rs`). The form keeps no state of its own; the original's `dynamic_cast` checks are the
//! host's [`EditorControls::is_kind`], asked before each control's read or write, as the original asked them.

use crate::iced_ui::nav::Model;
use crate::menu::campaign_model::{CampaignList, Field};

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

// the form's controls (ee/EEUIManager.h EECampaignEditorControl) and strings (ee/EEStringIDs.h)
const NAME_EDIT: u32 = 2;
const AUTHOR_EDIT: u32 = 3;
const EMAIL_EDIT: u32 = 7;
const FILE_LIST: u32 = 10;
const DESCRIPTION_EDIT: u32 = 11;
const AVAILABLE_LIST: u32 = 14;
const ASSETS_LIST: u32 = 15;
pub(crate) const AUTHOR_LABEL: u32 = 25;
pub(crate) const EMAIL_LABEL: u32 = 26;
pub(crate) const DESCRIPTION_LABEL: u32 = 27;
const PASSWORD_EDIT: u32 = 35;
const SCENARIOS_LIST: u32 = 40;
pub(crate) const BACKGROUND_COMBO: u32 = 44;
pub(crate) const BACKGROUND_LABEL: u32 = 45;
const CIVILIZATION_EDIT: u32 = 47;
pub(crate) const CIVILIZATION_LABEL: u32 = 48;
const IDS_SAVE_BEFORE_CREATING: u32 = 7155;
const IDS_SAVE_BEFORE_LOADING: u32 = 7161;
const IDS_SAVE_BEFORE_EXITING: u32 = 7162;
const IDS_SELECT_CAMPAIGN_FIRST: u32 = 7208;
const IDS_DELETE_SELECTED_FILE: u32 = 10013;
const IDS_PLEASE_WAIT: u32 = 31842;

/// The class of the editor's control `control` as its form row made it, `None` for the
/// controls the events never ask about: what the original's `dynamic_cast` found on the form.
pub(crate) fn control_kind(control: u32) -> Option<ControlKind> {
    match control {
        NAME_EDIT | AUTHOR_EDIT | EMAIL_EDIT | DESCRIPTION_EDIT | PASSWORD_EDIT | CIVILIZATION_EDIT => {
            Some(ControlKind::Edit)
        }
        AUTHOR_LABEL | EMAIL_LABEL | DESCRIPTION_LABEL | BACKGROUND_LABEL | CIVILIZATION_LABEL => {
            Some(ControlKind::Label)
        }
        FILE_LIST | AVAILABLE_LIST | ASSETS_LIST | SCENARIOS_LIST => Some(ControlKind::List),
        BACKGROUND_COMBO => Some(ControlKind::Combo),
        _ => None,
    }
}

/// The most characters a single-line edit box of the editor takes (`dbuicontrols` `mMaxChars`: 50 for each).
const EDIT_MAX_CHARS: usize = 50;

/// The text edit box `control` holds once `text` is set into it (`UIEditBox::SetText`): a single-line box its first
/// [`EDIT_MAX_CHARS`] characters, the multi-line description its text with each tab four spaces and no carriage
/// return (the lines it wraps, joined: its `GetAllText`).
pub(crate) fn edit_box_text(control: u32, text: &[u8]) -> Vec<u8> {
    let text = &text[..text.iter().position(|&b| b == 0).unwrap_or(text.len())];
    if control == DESCRIPTION_EDIT {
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
    fn is_kind(&mut self, control: u32, kind: ControlKind) -> bool;
    /// A list box's selected line, when it has one.
    fn list_selected(&mut self, control: u32) -> Option<u32>;
    fn list_count(&mut self, control: u32) -> u32;
    fn list_line(&mut self, control: u32, line: u32) -> Vec<u8>;
    fn list_append(&mut self, control: u32, lines: &[Vec<u8>]);
    /// Selects `line` without the list's event; `scroll` brings it into view.
    fn list_select(&mut self, control: u32, line: u32, scroll: bool);
    fn list_clear_selection(&mut self, control: u32);
    fn list_clear(&mut self, control: u32);
    fn combo_selection(&mut self, control: u32) -> Option<u32>;
    fn combo_count(&mut self, control: u32) -> u32;
    fn combo_line(&mut self, control: u32, line: u32) -> Vec<u8>;
    /// (no event hangs on the background combo box)
    fn combo_select(&mut self, control: u32, line: u32);
    /// Whether the combo box's `line` equals `text` with the case folded.
    fn combo_equals(&mut self, control: u32, line: u32, text: &[u8]) -> bool;
    fn enable_group(&mut self, group: u32, enabled: bool);
    /// An edit box's first line.
    fn first_line(&mut self, control: u32) -> Vec<u8>;
    /// An edit box's whole text.
    fn all_text(&mut self, control: u32) -> Vec<u8>;
    fn set_edit_text(&mut self, control: u32, text: &[u8]);
    fn set_label(&mut self, control: u32, text: &[u8]);
}

/// On the screen's model (`iced_ui::nav::Model`: form 24 is never made). It keeps no wrapped lines, so an edit box's
/// first line is its whole text, and no scroll position: `scroll` does nothing here.
impl EditorControls for Model {
    fn is_kind(&mut self, control: u32, kind: ControlKind) -> bool {
        control_kind(control) == Some(kind)
    }
    fn list_selected(&mut self, control: u32) -> Option<u32> {
        self.list_selection_checked(control).filter(|_| Model::list_count(self, control) > 0)
    }
    fn list_count(&mut self, control: u32) -> u32 {
        Model::list_count(self, control)
    }
    fn list_line(&mut self, control: u32, line: u32) -> Vec<u8> {
        Model::list_line(self, control, line)
    }
    fn list_append(&mut self, control: u32, lines: &[Vec<u8>]) {
        for line in lines {
            Model::list_append(self, control, line);
        }
    }
    fn list_select(&mut self, control: u32, line: u32, _scroll: bool) {
        Model::list_select(self, control, line, false);
    }
    fn list_clear_selection(&mut self, control: u32) {
        Model::list_clear_selection(self, control);
    }
    fn list_clear(&mut self, control: u32) {
        Model::list_clear(self, control);
    }
    fn combo_selection(&mut self, control: u32) -> Option<u32> {
        self.combo_selection_checked(control)
    }
    fn combo_count(&mut self, control: u32) -> u32 {
        self.combo_lines(control).len() as u32
    }
    fn combo_line(&mut self, control: u32, line: u32) -> Vec<u8> {
        self.combo_lines(control).get(line as usize).cloned().unwrap_or_default()
    }
    fn combo_select(&mut self, control: u32, line: u32) {
        Model::combo_select(self, control, line);
    }
    fn combo_equals(&mut self, control: u32, line: u32, text: &[u8]) -> bool {
        let line = EditorControls::combo_line(self, control, line);
        crate::civilization::civ_list::compare_no_case(&line, text) == std::cmp::Ordering::Equal
    }
    fn enable_group(&mut self, group: u32, enabled: bool) {
        self.set_group_enabled(group, enabled);
    }
    fn first_line(&mut self, control: u32) -> Vec<u8> {
        self.edit_text(control)
    }
    fn all_text(&mut self, control: u32) -> Vec<u8> {
        self.edit_text(control)
    }
    fn set_edit_text(&mut self, control: u32, text: &[u8]) {
        Model::set_edit_text(self, control, &edit_box_text(control, text));
    }
    fn set_label(&mut self, control: u32, text: &[u8]) {
        Model::set_label(self, control, text);
    }
}

/// The background combo box made again: the pictures' `lines` with the "none" line put first and selected.
pub(crate) fn fill_backgrounds(m: &mut Model, lines: Vec<Vec<u8>>, none: &[u8]) {
    m.combo_fill(BACKGROUND_COMBO, lines);
    m.combo_insert(BACKGROUND_COMBO, none, 0);
    m.combo_select(BACKGROUND_COMBO, 0);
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
    fn changed(&mut self, control: u32, field: Field) -> bool;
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
fn read_edit<H: CampaignEditorHost + ?Sized>(h: &mut H, control: u32, all: bool) -> Option<Vec<u8>> {
    if !h.is_kind(control, ControlKind::Edit) {
        return None;
    }
    Some(if all { h.all_text(control) } else { h.first_line(control) })
}

/// `ReadAuthor`: the background combo box's selected file (empty for none); `None` when it is not one.
fn read_background<H: CampaignEditorHost + ?Sized>(h: &mut H) -> Option<Vec<u8>> {
    if !h.is_kind(BACKGROUND_COMBO, ControlKind::Combo) {
        return None;
    }
    Some(h.combo_selection(BACKGROUND_COMBO).map_or_else(Vec::new, |line| h.combo_line(BACKGROUND_COMBO, line)))
}

/// `ReadForm`: the form's fields into the model in the original's order, stopping at the first missing control.
fn read_form<H: CampaignEditorHost + ?Sized>(h: &mut H) -> bool {
    let reads = [
        (NAME_EDIT, false, Field::Name),
        (DESCRIPTION_EDIT, true, Field::Description),
        (AUTHOR_EDIT, false, Field::Author),
        (EMAIL_EDIT, false, Field::Email),
        (PASSWORD_EDIT, true, Field::Password),
        (CIVILIZATION_EDIT, true, Field::Civilization),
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
fn show_edit_and_label<H: CampaignEditorHost + ?Sized>(h: &mut H, edit: u32, label: u32, text: &[u8]) {
    if h.is_kind(edit, ControlKind::Edit) {
        h.set_edit_text(edit, text);
    }
    if h.is_kind(label, ControlKind::Label) {
        h.set_label(label, text);
    }
}

fn show_password<H: CampaignEditorHost + ?Sized>(h: &mut H, text: &[u8]) {
    if h.is_kind(PASSWORD_EDIT, ControlKind::Edit) {
        h.set_edit_text(PASSWORD_EDIT, text);
    }
}

/// `ShowAuthor`: the background selected by name (case-insensitive), else a new "none" line; its label.
fn show_background<H: CampaignEditorHost + ?Sized>(h: &mut H, text: &[u8]) {
    let mut found = false;
    if h.is_kind(BACKGROUND_COMBO, ControlKind::Combo) {
        let mut i = 0;
        while i < h.combo_count(BACKGROUND_COMBO) {
            if h.combo_equals(BACKGROUND_COMBO, i, text) {
                found = true;
                h.combo_select(BACKGROUND_COMBO, i);
                break;
            }
            i += 1;
        }
        if !found {
            h.fill_backgrounds(false);
        }
    }
    if h.is_kind(BACKGROUND_LABEL, ControlKind::Label) {
        h.set_label(BACKGROUND_LABEL, if found { text } else { b"" });
    }
}

/// `ShowCampaigns`, `ShowAvailableScenarios`, `ShowCampaignScenarios`: a list box refilled from the model, its
/// selected line index kept.
fn show_list<H: CampaignEditorHost + ?Sized>(
    h: &mut H,
    list: CampaignList,
    control: u32,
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
    if h.is_kind(ASSETS_LIST, ControlKind::List) {
        h.list_clear(ASSETS_LIST);
        h.list_append(ASSETS_LIST, &lines);
    }
    if !ok {
        let text = h.error();
        h.message(&text, true);
    }
}

fn show_scenario_lists<H: CampaignEditorHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    show_list(h, CampaignList::Available, AVAILABLE_LIST, sim_world);
    show_list(h, CampaignList::Scenarios, SCENARIOS_LIST, sim_world);
    show_scenario_list(h, sim_world);
}

/// `RefreshForm`: the model's fields and every list, then the page for its lock state.
fn refresh<H: CampaignEditorHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    let name = h.field(Field::Name);
    if h.is_kind(NAME_EDIT, ControlKind::Edit) {
        let text = h.translate(&name);
        h.set_edit_text(NAME_EDIT, &text);
    }
    let author = h.field(Field::Author);
    show_edit_and_label(h, AUTHOR_EDIT, AUTHOR_LABEL, &author);
    let email = h.field(Field::Email);
    show_edit_and_label(h, EMAIL_EDIT, EMAIL_LABEL, &email);
    let background = h.field(Field::Background);
    show_background(h, &background);
    let civilization = h.field(Field::Civilization);
    let text = h.translate(&civilization);
    show_edit_and_label(h, CIVILIZATION_EDIT, CIVILIZATION_LABEL, &text);
    let description = h.field(Field::Description);
    let text = h.translate(&description);
    show_edit_and_label(h, DESCRIPTION_EDIT, DESCRIPTION_LABEL, &text);
    show_list(h, CampaignList::Campaigns, FILE_LIST, sim_world);
    show_scenario_lists(h, sim_world);
    // the editing page, or the password page for a locked campaign
    h.enable_group(2, false);
    h.enable_group(1, true);
    if !h.unlocked() {
        h.enable_group(1, false);
        h.enable_group(2, true);
    }
}

/// `CheckUnsavedChanges`: an unlocked campaign with an entered password or a changed name, author, email or password.
fn unsaved<H: CampaignEditorHost + ?Sized>(h: &mut H) -> bool {
    h.unlocked()
        && (h.password_entered()
            || [
                (NAME_EDIT, Field::Name),
                (AUTHOR_EDIT, Field::Author),
                (EMAIL_EDIT, Field::Email),
                (PASSWORD_EDIT, Field::Password),
            ]
            .iter()
            .any(|&(control, which)| h.changed(control, which)))
}

/// `NewCampaign`: the model reset to a new campaign, the file selection cleared and the form refreshed.
fn new_campaign<H: CampaignEditorHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) -> i32 {
    let mut r = h.new_campaign();
    if r == 0 {
        if h.is_kind(FILE_LIST, ControlKind::List) {
            h.list_clear_selection(FILE_LIST);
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
    if !h.is_kind(FILE_LIST, ControlKind::List) {
        return None;
    }
    let line = h.list_selected(FILE_LIST)?;
    let mut name = h.list_line(FILE_LIST, line);
    // ((const char*) of the line: up to a 0 byte)
    if let Some(end) = name.iter().position(|&b| b == 0) {
        name.truncate(end);
    }
    name.extend(h.campaign_extension());
    Some(name)
}

/// The selected line of a scenario list; the available list's must not be empty.
fn selected_scenario<H: CampaignEditorHost + ?Sized>(h: &mut H, control: u32) -> Option<Vec<u8>> {
    if !h.is_kind(control, ControlKind::List) {
        return None;
    }
    let line = h.list_selected(control)?;
    let name = h.list_line(control, line);
    (control != AVAILABLE_LIST || !name.is_empty()).then_some(name)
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
    show_list(h, CampaignList::Campaigns, FILE_LIST, sim_world);
    0
}

/// `MoveSelection`: the campaign's scenario list's selection moved (not above the top).
fn move_selection<H: CampaignEditorHost + ?Sized>(h: &mut H, delta: i32) -> bool {
    if !h.is_kind(SCENARIOS_LIST, ControlKind::List) {
        return false;
    }
    let Some(line) = h.list_selected(SCENARIOS_LIST) else {
        return false;
    };
    // (long)(inDelta + unsigned long): 32-bit, wrapping
    let index = (line as i32).wrapping_add(delta);
    if index < 0 {
        return false;
    }
    h.list_select(SCENARIOS_LIST, index as u32, true);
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
        CampaignPrompt::Open => IDS_SAVE_BEFORE_LOADING,
        CampaignPrompt::New => IDS_SAVE_BEFORE_CREATING,
        CampaignPrompt::Main | CampaignPrompt::Editor => IDS_SAVE_BEFORE_EXITING,
        CampaignPrompt::Delete => IDS_DELETE_SELECTED_FILE,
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
                selected_scenario(h, AVAILABLE_LIST).is_some_and(|name| h.add_scenario(&name))
            } else {
                selected_scenario(h, SCENARIOS_LIST).is_some_and(|name| h.remove_scenario(&name))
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
            match selected_scenario(h, SCENARIOS_LIST) {
                Some(name) if h.move_scenario(&name, delta) && move_selection(h, delta) => {
                    refresh(h, sim_world);
                    0
                }
                _ => 1,
            }
        }
        CampaignEditorEvent::Save => {
            // Please wait, and the save posted (it runs after the message shows)
            let text = h.string(IDS_PLEASE_WAIT);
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
                show_list(h, CampaignList::Campaigns, FILE_LIST, sim_world);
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
            if let Some(password) = read_edit(h, PASSWORD_EDIT, true) {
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
            let count = h.list_count(FILE_LIST);
            if save_now(h, sim_world) == 0 {
                if count < h.list_count(FILE_LIST) {
                    if let Some(line) = h.list_selected(FILE_LIST) {
                        h.list_select(FILE_LIST, line.wrapping_add(1), false);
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
        assert_eq!(control_kind(NAME_EDIT), Some(ControlKind::Edit));
        assert_eq!(control_kind(DESCRIPTION_EDIT), Some(ControlKind::Edit));
        assert_eq!(control_kind(CIVILIZATION_LABEL), Some(ControlKind::Label));
        assert_eq!(control_kind(SCENARIOS_LIST), Some(ControlKind::List));
        assert_eq!(control_kind(BACKGROUND_COMBO), Some(ControlKind::Combo));
        assert_eq!(control_kind(20), None);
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
        assert_eq!(edit_box_text(NAME_EDIT, long.as_bytes()).len(), 50);
        assert_eq!(edit_box_text(NAME_EDIT, "é".repeat(60).as_bytes()).len(), 100, "characters, not bytes");
        assert_eq!(edit_box_text(DESCRIPTION_EDIT, long.as_bytes()).len(), 60, "no limit on the description");
        assert_eq!(edit_box_text(DESCRIPTION_EDIT, b"a\r\nb\tc"), b"a\nb    c");
        assert_eq!(edit_box_text(AUTHOR_EDIT, b"a\0b"), b"a");
    }

    #[test]
    fn the_control_calls_on_the_model() {
        let mut model = Model::default();
        let m: &mut dyn EditorControls = &mut model;
        m.list_append(AVAILABLE_LIST, &[b"Scen1".to_vec(), b"Scen2".to_vec()]);
        assert_eq!(m.list_count(AVAILABLE_LIST), 2);
        assert_eq!(m.list_selected(AVAILABLE_LIST), None);
        m.list_select(AVAILABLE_LIST, 9, true);
        assert_eq!(m.list_selected(AVAILABLE_LIST), Some(1), "past the end: the last line");
        assert_eq!(m.list_line(AVAILABLE_LIST, 0), b"Scen1");
        assert_eq!(m.list_line(AVAILABLE_LIST, 1), b"Scen2");
        assert!(!m.is_kind(PASSWORD_EDIT, ControlKind::List));
        m.set_edit_text(NAME_EDIT, b"Odyssey");
        assert_eq!(m.all_text(NAME_EDIT), b"Odyssey");
        m.enable_group(2, false);
        fill_backgrounds(&mut model, vec![b"rome.jpg".to_vec()], b"<NONE>");
        assert_eq!(model.combo_lines(BACKGROUND_COMBO), [b"<NONE>".to_vec(), b"rome.jpg".to_vec()]);
        assert_eq!(EditorControls::combo_selection(&mut model, BACKGROUND_COMBO), Some(0));
        assert!(model.combo_equals(BACKGROUND_COMBO, 1, b"ROME.JPG"));
        assert_eq!(model.group_enabled(2), Some(false));
    }
}
