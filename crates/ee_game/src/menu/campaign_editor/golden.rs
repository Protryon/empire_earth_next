//! The campaign editor against the real C++: a scratch driver (`build/sc12/ce_driver.cpp`) ran the unmodified
//! `EEUIECampaignEditorEvents.cpp` over fakes of form 24's controls (edit boxes, labels, list boxes with the toolkit's
//! selection rules, the background file combo box; each control's class drawn per case behind a type-checking
//! `dynamic_cast`), its entity groups, the editor's model (`EECampaignEditorBehavior`: every call printed, its answers
//! drawn), the strings, `EETranslateString`, the manager's messages and questions and the posted events: 2,000 cases of
//! the form's 14 events, the questions' answers (yes or no to a pending question), the messages' closes and the posted
//! saves' runs (`golden_campaign_editor.txt`, seed 5: one that reaches every answer). The replay draws each case's
//! state with the driver's generator, runs [`dispatch`] over a host that prints what the driver's fakes print for each
//! host call, and compares every line. The driver relinked over `EEScreens.cpp` and this crate prints the same file,
//! and the same on seeds 1-4 (2-4 at ten times the size).

use std::collections::BTreeMap;

use super::*;
use crate::iced_ui::nav::Model;
use ee_base::plat_core::utf8;

const GOLDEN: &[u8] = include_bytes!("../golden_campaign_editor.txt");

const TEXTS: [&str; 8] = ["", "Rome", "Campaign One", "\u{c9}gypte", "abc", "ABC", "x y", "rome.JPG"];
const IMAGES: [&str; 6] = ["a.jpg", "B.JPG", "Rome.jpg", "\u{e9}t\u{e9}.jpg", "rome.JPG", "S1"];
const SCENARIOS: [&str; 6] = ["Scen1", "Scen2", "Atlantis", "\u{c9}cosse", "", "rome.jpg"];
const EDITS: [u32; 6] = [2, 3, 7, 11, 35, 47];
const LABELS: [u32; 5] = [25, 26, 27, 45, 48];
const LISTS: [u32; 4] = [10, 14, 15, 40];
const COMBO_LIST: u32 = 50;
const SETTERS: [&str; 7] = [
    "SetName",
    "SetAuthorName",
    "SetAuthorEmail",
    "SetBackgroundImage",
    "SetRequiredCiv",
    "SetDescription",
    "SetPassword",
];
const GETTERS: [&str; 6] = ["m.name", "m.author", "m.email", "m.background", "m.civ", "m.description"];

#[derive(Default, Clone)]
struct List {
    data: Vec<Vec<u8>>,
    has: bool,
    sel: u32,
}

#[derive(Default)]
struct Driver {
    seed: u32,
    out: Vec<Vec<u8>>,
    types: [Vec<u32>; 4],
    edits: BTreeMap<u32, Vec<Vec<u8>>>,
    lists: BTreeMap<u32, List>,
    combo: u32,
    extensions: Vec<Vec<u8>>,
    images: Vec<Vec<u8>>,
    answers: BTreeMap<&'static str, bool>,
    new_answer: u32,
    fields: [Vec<u8>; 6],
    model: [Vec<Vec<u8>>; 4],
    error: Vec<u8>,
    entered: bool,
    password: Vec<u8>,
    last_error: Vec<u8>,
    list_ok: bool,
    questions: Vec<(CampaignEditorEvent, Option<CampaignEditorEvent>)>,
    messages: Vec<bool>,
    posted: Vec<CampaignEditorEvent>,
    /// the screen's model, taking each control call as the fakes take it
    shadow: Model,
}

fn cat(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}
fn quoted(items: &[Vec<u8>], sep: &[u8]) -> Vec<u8> {
    items.iter().flat_map(|s| cat(&[sep, b"'", s, b"'"])).collect()
}

impl Driver {
    fn below(&mut self, n: u32) -> u32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) % n
    }
    fn draw(&mut self, pool: &[&str]) -> Vec<u8> {
        pool[self.below(pool.len() as u32) as usize].as_bytes().to_vec()
    }
    fn line(&mut self, text: &[u8]) {
        self.out.push(cat(&[b"  ", text]));
    }
    fn says(&mut self, text: String) {
        self.line(text.as_bytes());
    }
    fn list(&mut self, control: u32) -> &mut List {
        self.lists.entry(control).or_default()
    }
    fn answer(&mut self, text: &[u8], name: &'static str, verb: &str, extra: String) -> bool {
        let v = self.answers[name];
        self.line(&cat(&[verb.as_bytes(), b" '", text, format!("'{extra} -> {}", v as u8).as_bytes()]));
        v
    }
    fn create_entries(&mut self) {
        let ext = quoted(&self.extensions, b" ");
        self.line(&cat(&[b"createentries 44 1 ext", &ext]));
        let images = self.images.clone();
        self.list(COMBO_LIST).data = images;
    }
    fn none_line(&mut self) {
        let list = &mut self.lists.entry(COMBO_LIST).or_default().data;
        list.insert(0, b"S20009".to_vec());
        self.line(b"comboinsert 44 'S20009' 0");
        self.line(b"combosel 44 0");
        self.combo = 0;
    }
    fn draw_list(&mut self, control: u32, pool: &[&str]) {
        let n = self.below(5);
        let mut data = Vec::new();
        for _ in 0..n {
            data.push(self.draw(pool));
        }
        let mut has = self.below(4) != 0;
        let sel = if data.is_empty() { self.below(2) } else { self.below(data.len() as u32) };
        if data.is_empty() && control == COMBO_LIST {
            has = false;
        }
        *self.list(control) = List { data, has, sel };
    }

    /// The driver's `State()`: the case's draws and its state line.
    fn state(&mut self) {
        let mut s = b"state types".to_vec();
        for (k, controls) in [&EDITS[..], &LABELS[..], &LISTS[..], &[44][..]].iter().enumerate() {
            self.types[k].clear();
            for &c in controls.iter() {
                if self.below(12) != 0 {
                    self.types[k].push(c);
                } else {
                    s.extend(format!(" -{c}").bytes());
                }
            }
        }
        s.extend(b" edits");
        for c in EDITS {
            if self.below(3) == 0 {
                let n = 1 + self.below(2);
                let lines = (0..n).map(|_| self.draw(&TEXTS)).collect();
                self.edits.insert(c, lines);
            }
            let lines = self.edits.entry(c).or_insert_with(|| vec![Vec::new()]);
            s.extend(cat(&[b" [", &quoted(lines, b""), b"]"]));
        }
        s.extend(b" lists");
        for c in LISTS {
            if self.below(3) == 0 {
                self.draw_list(c, if c == 10 { &TEXTS } else { &SCENARIOS });
            }
            let l = self.list(c).clone();
            s.extend(cat(&[format!(" [{} {}", l.has as u8, l.sel).as_bytes(), &quoted(&l.data, b" "), b"]"]));
        }
        if self.below(3) == 0 {
            self.draw_list(COMBO_LIST, &IMAGES);
            let n = self.list(COMBO_LIST).data.len() as u32;
            self.combo = if self.below(4) == 0 || n == 0 { u32::MAX } else { self.below(n) };
        }
        let combo = self.list(COMBO_LIST).data.clone();
        s.extend(cat(&[format!(" combo {}", self.combo as i32).as_bytes(), &quoted(&combo, b" ")]));
        let n = self.below(4);
        self.images = (0..n).map(|_| self.draw(&IMAGES)).collect();
        s.extend(cat(&[b" images", &quoted(&self.images, b" ")]));
        s.extend(b" answers");
        for a in ["add", "remove", "move", "delete", "unlocked", "list", "save", "load"] {
            let v = self.below(4) != 0;
            self.answers.insert(a, v);
            s.extend(format!(" {}", v as u8).bytes());
        }
        self.new_answer = if self.below(4) != 0 { 0 } else { self.below(5) };
        s.extend(format!(" new {}", self.new_answer).bytes());
        if self.below(3) == 0 {
            for i in 0..6 {
                self.fields[i] = self.draw(&TEXTS);
            }
        }
        if self.below(3) == 0 {
            for k in 0..4 {
                let n = self.below(4);
                self.model[k] =
                    (0..n).map(|_| if k == 0 { self.draw(&TEXTS) } else { self.draw(&SCENARIOS) }).collect();
            }
        }
        self.error = self.draw(&TEXTS);
        self.entered = self.below(3) == 0;
        if self.below(3) == 0 {
            self.password = self.draw(&TEXTS);
        }
        s.extend(cat(&[b" fields", &quoted(&self.fields, b" ")]));
        for l in &self.model {
            s.extend(cat(&[b" (", &quoted(l, b""), b")"]));
        }
        s.extend(cat(&[
            b" error '",
            &self.error,
            format!("' entered {} password '", self.entered as u8).as_bytes(),
            &self.password,
            format!("' pending {} {} {}", self.questions.len(), self.messages.len(), self.posted.len()).as_bytes(),
        ]));
        self.line(&s);
    }
}

impl CampaignEditorHost for Driver {
    fn launch_scenario_editor(&mut self, _world: &mut ee_sim::World) {
        self.line(b"createeditor");
        self.line(b"starteditor");
    }
    fn post_save_continuation(&mut self) {
        self.line(b"post null");
        self.posted.push(CampaignEditorEvent::SaveContinued);
    }
    fn close_screen(&mut self) {
        self.line(b"closeform null");
    }
    fn reset(&mut self, _world: &mut ee_sim::World) {
        self.line(b"m.reset");
    }
    fn new_campaign(&mut self) -> i32 {
        self.says(format!("m.new -> {}", self.new_answer));
        self.new_answer as i32
    }
    fn unlocked(&mut self) -> bool {
        let v = self.answers["unlocked"];
        self.says(format!("m.unlocked -> {}", v as u8));
        v
    }
    fn password_entered(&mut self) -> bool {
        self.entered
    }
    fn save(&mut self, _world: &mut ee_sim::World) -> bool {
        let v = self.answers["save"];
        self.says(format!("m.save -> {}", v as u8));
        self.last_error.clear();
        if v {
            let name = self.fields[0].clone();
            self.model[0].push(name);
        } else {
            self.last_error = cat(&[b"save error ", &self.error]);
        }
        v
    }
    fn list_ok(&mut self) -> bool {
        self.list_ok
    }
    fn changed(&mut self, control: Control, field: Field) -> bool {
        let original = self.field(field);
        self.edits[&control.number()][0] != original
    }
    fn field(&mut self, field: Field) -> Vec<u8> {
        if field == Field::Password {
            return self.password.clone();
        }
        self.says(GETTERS[field as usize].to_string());
        self.fields[field as usize].clone()
    }
    fn set_field(&mut self, field: Field, text: &[u8]) {
        self.line(&cat(&[b"m.", SETTERS[field as usize].as_bytes(), b" '", text, b"'"]));
        if field == Field::Password {
            self.password = text.to_vec();
            self.entered = true;
        } else {
            self.fields[field as usize] = text.to_vec();
        }
    }
    fn campaign_list(&mut self, list: CampaignList, _world: &mut ee_sim::World) -> Vec<Vec<u8>> {
        let name = ["m.campaigns", "m.available", "m.scenarios"];
        if list == CampaignList::ScenarioList {
            self.list_ok = self.answers["list"];
            self.says(format!("m.list -> {}", self.list_ok as u8));
            self.last_error = if self.list_ok { Vec::new() } else { cat(&[b"list error ", &self.error]) };
        } else {
            self.says(name[list as usize].to_string());
        }
        self.model[list as usize].clone()
    }
    fn error(&mut self) -> Vec<u8> {
        self.last_error.clone()
    }
    fn string(&mut self, id: u32) -> Vec<u8> {
        self.says(format!("string {id}"));
        format!("S{id}").into_bytes()
    }
    fn campaign_extension(&mut self) -> Vec<u8> {
        b".cpn".to_vec()
    }
    fn add_scenario(&mut self, text: &[u8]) -> bool {
        let v = self.answer(text, "add", "m.add", String::new());
        if v {
            self.model[2].push(text.to_vec());
        }
        v
    }
    fn remove_scenario(&mut self, text: &[u8]) -> bool {
        let v = self.answer(text, "remove", "m.remove", String::new());
        if v {
            self.model[2].pop();
        }
        v
    }
    fn move_scenario(&mut self, text: &[u8], delta: i32) -> bool {
        self.answer(text, "move", "m.move", format!(" {}", delta))
    }
    fn delete(&mut self, text: &[u8]) -> bool {
        let v = self.answer(text, "delete", "m.delete", String::new());
        self.last_error.clear();
        if v {
            self.model[0].pop();
        } else {
            self.last_error = cat(&[b"delete error ", &self.error]);
        }
        v
    }
    fn load(&mut self, text: &[u8], _world: &mut ee_sim::World) -> bool {
        let v = self.answer(text, "load", "m.load", String::new());
        self.last_error = if v { Vec::new() } else { cat(&[b"load error ", &self.error]) };
        v
    }
    fn question(&mut self, prompt: CampaignPrompt, text: &[u8]) {
        self.line(&cat(&[
            b"question '",
            text,
            format!("' 1 24 1 {}", (prompt != CampaignPrompt::Delete) as u8).as_bytes(),
        ]));
        self.questions.push(match prompt {
            CampaignPrompt::Open => (CampaignEditorEvent::SaveBeforeOpen, Some(CampaignEditorEvent::DiscardBeforeOpen)),
            CampaignPrompt::New => (CampaignEditorEvent::SaveBeforeNew, Some(CampaignEditorEvent::DiscardBeforeNew)),
            CampaignPrompt::Main => (CampaignEditorEvent::SaveBeforeMain, Some(CampaignEditorEvent::DiscardBeforeMain)),
            CampaignPrompt::Editor => {
                (CampaignEditorEvent::SaveBeforeEditor, Some(CampaignEditorEvent::DiscardBeforeEditor))
            }
            CampaignPrompt::Delete => (CampaignEditorEvent::DeleteYes, None),
        });
    }
    fn translate(&mut self, text: &[u8]) -> Vec<u8> {
        self.line(&cat(&[b"translate '", text, b"'"]));
        cat(&[b"T:", text])
    }
    fn message(&mut self, text: &[u8], close: bool) {
        let arg = close as u32;
        self.line(&cat(&[b"message '", text, format!("' 1 null 0 {arg}").as_bytes()]));
        self.messages.push(false);
    }
    fn none_found(&mut self, text: &[u8]) {
        self.line(&cat(&[b"message '", text, b"' 1 null 1 1"]));
        self.messages.push(true);
    }

    fn fill_backgrounds(&mut self, setup: bool) {
        fill_backgrounds(&mut self.shadow, self.images.clone(), b"S20009");
        if setup {
            self.line(b"volume 'C:'");
            self.line(b"directory '\\Game\\data\\Scenarios\\'");
            self.line(b"adddirectory 1");
            self.line(b"string 20009");
            self.extensions.push(b".jpg".to_vec());
            self.extensions.push(b".JPG".to_vec());
            self.line(b"searchpaths 44 1");
            self.create_entries();
            self.none_line();
            self.line(b"deletepath");
        } else {
            self.line(b"string 20009");
            self.create_entries();
            self.none_line();
        }
    }
}

/// The fakes' controls; the model beside them takes each of the changes too.
impl EditorControls for Driver {
    fn is_kind(&mut self, control: Control, kind: ControlKind) -> bool {
        let control = control.number();
        self.types[kind as usize].contains(&control)
    }
    fn list_selected(&mut self, control: Control) -> Option<u32> {
        let control = control.number();
        let l = self.list(control);
        (!l.data.is_empty() && l.has).then_some(l.sel)
    }
    fn list_count(&mut self, control: Control) -> u32 {
        let control = control.number();
        self.list(control).data.len() as u32
    }
    fn list_line(&mut self, control: Control, line: u32) -> Vec<u8> {
        let control = control.number();
        self.list(control).data.get(line as usize).cloned().unwrap_or_default()
    }
    fn list_append(&mut self, control: Control, lines: &[Vec<u8>]) {
        EditorControls::list_append(&mut self.shadow, control, lines);
        let control = control.number();
        self.line(&cat(&[format!("appendarray {control}").as_bytes(), &quoted(lines, b" ")]));
        self.list(control).data.extend(lines.iter().cloned());
    }
    fn list_select(&mut self, control: Control, line: u32, scroll: bool) {
        EditorControls::list_select(&mut self.shadow, control, line, scroll);
        let control = control.number();
        self.says(format!("listselect {control} {line} 0 {}", scroll as u32));
        let l = self.list(control);
        let n = l.data.len() as u32;
        l.sel = if n > 0 && line >= n { n - 1 } else { line };
        l.has = true;
    }
    fn list_clear_selection(&mut self, control: Control) {
        EditorControls::list_clear_selection(&mut self.shadow, control);
        let control = control.number();
        self.says(format!("clearselection {control}"));
        self.list(control).has = false;
    }
    fn list_clear(&mut self, control: Control) {
        EditorControls::list_clear(&mut self.shadow, control);
        let control = control.number();
        self.says(format!("deleteall {control}"));
        *self.list(control) = List::default();
    }
    fn combo_selection(&mut self, _control: Control) -> Option<u32> {
        (self.combo != u32::MAX).then_some(self.combo)
    }
    fn combo_count(&mut self, _control: Control) -> u32 {
        self.list(COMBO_LIST).data.len() as u32
    }
    fn combo_line(&mut self, control: Control, line: u32) -> Vec<u8> {
        let control = control.number();
        assert_eq!(control, 44);
        self.list(COMBO_LIST).data.get(line as usize).cloned().unwrap_or_default()
    }
    fn combo_select(&mut self, control: Control, line: u32) {
        EditorControls::combo_select(&mut self.shadow, control, line);
        let control = control.number();
        self.says(format!("combosel {control} {line}"));
        self.combo = line;
    }
    fn combo_equals(&mut self, _control: Control, line: u32, text: &[u8]) -> bool {
        let mut line = self.list(COMBO_LIST).data[line as usize].clone();
        let mut other = text.to_vec();
        utf8::map_in_place(&mut line, utf8::fold);
        utf8::map_in_place(&mut other, utf8::fold);
        line == other
    }
    fn enable_page(&mut self, page: Page, enabled: bool) {
        self.shadow.enable_page(page, enabled);
        self.says(format!("group {} {}", page as u32, if enabled { "enable" } else { "disable" }));
    }
    fn first_line(&mut self, control: Control) -> Vec<u8> {
        let control = control.number();
        self.edits[&control][0].clone()
    }
    fn all_text(&mut self, control: Control) -> Vec<u8> {
        let control = control.number();
        self.edits[&control].join(&b'|')
    }
    fn set_edit_text(&mut self, control: Control, text: &[u8]) {
        EditorControls::set_edit_text(&mut self.shadow, control, text);
        let control = control.number();
        self.line(&cat(&[format!("edit {control} '").as_bytes(), text, b"'"]));
        self.edits.insert(control, vec![text.to_vec()]);
    }
    fn set_label(&mut self, control: Control, text: &[u8]) {
        EditorControls::set_label(&mut self.shadow, control, text);
        let control = control.number();
        self.line(&cat(&[format!("label {control} '").as_bytes(), text, b"' 1"]));
    }
}

const KINDS: [CampaignEditorEvent; 14] = [
    CampaignEditorEvent::Open,
    CampaignEditorEvent::Close,
    CampaignEditorEvent::AddScenario,
    CampaignEditorEvent::RemoveScenario,
    CampaignEditorEvent::MoveUp,
    CampaignEditorEvent::MoveDown,
    CampaignEditorEvent::Save,
    CampaignEditorEvent::SelectCampaign,
    CampaignEditorEvent::Password,
    CampaignEditorEvent::Delete,
    CampaignEditorEvent::New,
    CampaignEditorEvent::ToMain,
    CampaignEditorEvent::ToEditor,
    CampaignEditorEvent::NameChanged,
];

/// The model beside the fakes: each of the events' calls on form 24's controls goes to the driver's fakes (which
/// print the golden's lines and answer) and, through [`EditorControls`], to the screen's model; after each case the model's
/// lists, background combo box and edit boxes must hold what the fakes hold (the toolkit-only lines checked on the
/// model).
impl Driver {
    /// The model set to the case's drawn state (the fakes' lists, combo box and edit boxes).
    fn sync(&mut self) {
        self.shadow = Model::default();
        for (&control, list) in &self.lists {
            let control = if control == COMBO_LIST { continue } else { control };
            self.shadow.list_clear(control);
            for line in &list.data {
                self.shadow.list_append(control, line);
            }
            if list.has {
                self.shadow.list_select(control, list.sel, false);
            }
        }
        let combo = self.lists.get(&COMBO_LIST).map(|l| l.data.clone()).unwrap_or_default();
        self.shadow.combo_fill(Control::Background.number(), combo);
        if self.combo != u32::MAX {
            self.shadow.combo_select(Control::Background.number(), self.combo);
        }
        for (&control, lines) in &self.edits {
            self.shadow.set_edit_text(control, &lines[0]);
        }
    }

    /// Whether the case's controls could be compared (every control of its class this case), and they agree.
    fn check(&self, case: u32) -> bool {
        if self.types.iter().zip([&EDITS[..], &LABELS[..], &LISTS[..], &[44][..]]).any(|(t, all)| t.len() != all.len())
        {
            return false;
        }
        for control in LISTS {
            let list = self.lists.get(&control).cloned().unwrap_or_default();
            let selected = (list.has && !list.data.is_empty()).then_some(list.sel);
            let model = self.shadow.list_selection_checked(control).filter(|_| self.shadow.list_count(control) > 0);
            assert_eq!((self.shadow.list_lines(control), model), (list.data, selected), "case {case} list {control}");
        }
        let combo = self.lists.get(&COMBO_LIST).map(|l| l.data.clone()).unwrap_or_default();
        let selected = (self.combo != u32::MAX).then_some(self.combo);
        let model = (
            self.shadow.combo_lines(Control::Background.number()),
            self.shadow.combo_selection_checked(Control::Background.number()),
        );
        assert_eq!(model, (combo, selected), "case {case} combo");
        for (&control, lines) in &self.edits {
            if lines.len() == 1 {
                assert_eq!(self.shadow.edit_text(control), lines[0], "case {case} edit {control}");
            }
        }
        true
    }
}

#[test]
fn replays_the_cpp_golden() {
    let sim_world = &mut ee_sim::World::new();
    // the driver's text-mode stdout ends its lines CR LF
    let want: Vec<&[u8]> =
        GOLDEN.split(|&b| b == b'\n').map(|l| l.strip_suffix(b"\r").unwrap_or(l)).filter(|l| !l.is_empty()).collect();
    let mut s = Driver { seed: 5, combo: u32::MAX, ..Driver::default() };
    let mut checked = 0;
    let mut seen = [0usize; 18];
    for n in 0..2000 {
        let kind = if s.below(3) == 0 { 14 + s.below(4) } else { s.below(14) };
        s.out.push(format!("case {n} kind {kind}").into_bytes());
        s.state();
        s.sync();
        match kind {
            0..=13 => {
                let r = dispatch(&mut s, KINDS[kind as usize], sim_world);
                s.says(format!("result {r}"));
            }
            14 | 15 => {
                if !s.questions.is_empty() {
                    let i = s.below(s.questions.len() as u32) as usize;
                    let (yes, no) = s.questions[i];
                    s.questions.clear();
                    let f = if kind == 14 { Some(yes) } else { no };
                    s.says(format!("answer {i} 24 {}", f.is_some() as u8));
                    if let Some(code) = f {
                        dispatch(&mut s, code, sim_world);
                    }
                }
            }
            16 => {
                if !s.messages.is_empty() {
                    let i = s.below(s.messages.len() as u32) as usize;
                    let callback = s.messages.remove(i);
                    s.says(format!("closemessage {i} null {}", callback as u8));
                    if callback {
                        // (EEScreensNoCustomCampaigns: the custom campaign form's close, gUserInterface->CloseForm)
                        s.line(b"closeform null");
                    }
                }
            }
            _ => {
                for code in std::mem::take(&mut s.posted) {
                    let r = dispatch(&mut s, code, sim_world);
                    s.says(format!("posted result {r}"));
                }
            }
        }
        if s.questions.len() > 4 {
            s.questions.remove(0);
        }
        if s.messages.len() > 4 {
            s.messages.remove(0);
        }
        checked += s.check(n) as usize;
        seen[kind as usize] += 1;
    }
    for (i, (got, want)) in s.out.iter().zip(&want).enumerate() {
        assert_eq!(String::from_utf8_lossy(got), String::from_utf8_lossy(want), "line {i}");
    }
    assert_eq!(s.out.len(), want.len());
    assert!(seen.iter().all(|&s| s > 30), "{seen:?}");
    assert!(checked > 400, "{checked} cases checked against the model");
}
