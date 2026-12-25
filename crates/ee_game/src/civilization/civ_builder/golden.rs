//! The civilization builder's events against the real C++: a scratch driver (`build/sc9/cb_driver.cpp`) ran the
//! unmodified `EECBUIEvents.cpp` (and the builder form's open and close events' bodies out of
//! `EECBCivilizationFiles.cpp`) over fake `CivBuilder*` helpers (each printing its call and answering a drawn
//! result), the edited civilization, the file lists' selections, the forms and the builder's buttons: one session of
//! 2,000 cases, each drawing the results and flags (printed), then firing one event on its form, the open event with
//! each of its 32 flag sets (`golden_civ_builder.txt`). The replay keeps the first-change flag across the session
//! and prints what the driver's fakes print for each host call. The driver relinked over `EEScreens.cpp` and this
//! crate prints the same file, and the same on seeds 2-4 at 30,000 cases.

use super::*;

const GOLDEN: &[u8] = include_bytes!("../golden_civ_builder.txt");

const RESULT_NAMES: [&str; 19] = [
    "shownamedialog",
    "typedname",
    "typedfilename",
    "acceptname",
    "close",
    "saveas",
    "showload",
    "showsave",
    "loadcivilization",
    "setname",
    "closeform",
    "savenameselected",
    "resetavailable",
    "resetbought",
    "buy",
    "return",
    "askaccept",
    "askdelete",
    "hidepoints",
];

#[derive(Default)]
struct World {
    naming_a_save: bool,
    out: Vec<String>,
    results: Vec<i32>,
    typed: [String; 2],
    can_change: bool,
    lists: [bool; 2],
    selected: [bool; 2],
    locked: bool,
    unchanged: bool,
    points: u32,
    multi: bool,
    files: [String; 2],
    civ: Option<String>,
    /// As recorded: the driver numbered the name dialog 19.
    form: u32,
    entity: bool,
    modes: [u32; 4],
}

impl World {
    fn result_of(&self, name: &str) -> i32 {
        self.results[RESULT_NAMES.iter().position(|n| *n == name).unwrap()]
    }
    /// The call `line` of the helper `name`, with its drawn result.
    fn called(&mut self, name: &str, line: &str) -> BuilderResult {
        let r = self.result_of(name);
        self.out.push(format!("  {line} -> {r}"));
        if r == 0 {
            Ok(())
        } else {
            Err(BuilderError::Recorded(r))
        }
    }
    fn r(&mut self, name: &str) -> BuilderResult {
        self.called(name, name)
    }
}

impl CivBuilderHost for World {
    fn form(&self) -> BuilderForm {
        match self.form {
            7 => BuilderForm::Builder,
            16 => BuilderForm::Save,
            17 => BuilderForm::Load,
            _ => BuilderForm::Name,
        }
    }
    fn is_multiplayer(&mut self) -> bool {
        self.multi
    }
    fn show_name_dialog(&mut self, _: &mut ee_sim::World) -> BuilderResult {
        self.r("shownamedialog")
    }
    fn typed_name(&mut self, field: NameField) -> BuilderResult<Vec<u8>> {
        let (name, text) = match field {
            NameField::Civilization => ("typedname", self.typed[0].clone()),
            NameField::File => ("typedfilename", self.typed[1].clone()),
        };
        self.called(name, &format!("{name} '{text}'"))?;
        Ok(text.into_bytes())
    }
    fn accept_name(&mut self) -> BuilderResult {
        self.r("acceptname")
    }
    fn close(&mut self, apply: bool, _: &mut ee_sim::World) -> BuilderResult {
        self.called("close", &format!("close {}", apply as i32))
    }
    fn save_as(&mut self, _: &mut ee_sim::World) -> BuilderResult {
        self.r("saveas")
    }
    fn show_load(&mut self, _: &mut ee_sim::World) -> BuilderResult {
        self.r("showload")
    }
    fn show_save(&mut self, _: &mut ee_sim::World) -> BuilderResult {
        self.r("showsave")
    }
    fn selected_file(&mut self, dialog: FileDialog) -> Result<Vec<u8>, NoFile> {
        let (k, name) = match dialog {
            FileDialog::Load => (0, "load"),
            FileDialog::Save => (1, "save"),
        };
        let found = self.lists[k] as i32;
        self.out.push(match dialog {
            FileDialog::Load => format!("  loadfilelist -> {found}"),
            FileDialog::Save => format!("  controlbyid {} 420 -> {found}", self.form),
        });
        if !self.lists[k] {
            return Err(NoFile::NoList);
        }
        self.out.push(format!("  currentselection {name} -> {}", self.selected[k] as i32));
        if self.selected[k] {
            Ok(self.files[k].clone().into_bytes())
        } else {
            Err(NoFile::NoSelection)
        }
    }
    fn set_name_from_civilization(&mut self) -> BuilderResult {
        let civ = self.civ.clone().unwrap();
        self.out.push(format!("  civname '{civ}'"));
        self.set_name(civ.as_bytes())
    }
    fn close_form(&mut self) -> BuilderResult {
        self.r("closeform")
    }
    fn is_unchanged(&mut self, _: &ee_sim::World) -> bool {
        self.out.push(format!("  unchanged -> {}", self.unchanged as i32));
        self.unchanged
    }
    fn save_name_selected(&mut self) -> BuilderResult {
        self.r("savenameselected")
    }
    fn can_change(&mut self, _: &ee_sim::World) -> bool {
        self.out.push(format!("  canchange -> {}", self.can_change as i32));
        self.can_change
    }
    fn reset_selection(&mut self, list: UpgradeList) -> BuilderResult {
        let name = match list {
            UpgradeList::Available => "resetavailable",
            UpgradeList::Bought => "resetbought",
        };
        self.called(name, &format!("{name} {}", self.form))
    }
    fn is_locked(&mut self) -> bool {
        self.locked
    }
    fn buy(&mut self, _: &ee_sim::World) -> BuilderResult {
        self.called("buy", "buy 0")
    }
    fn return_upgrade(&mut self, _: &ee_sim::World) -> BuilderResult {
        self.r("return")
    }
    fn points_left(&mut self) -> u32 {
        self.points
    }
    fn ask_accept(&mut self) -> BuilderResult {
        self.called("askaccept", &format!("askaccept {}", self.form))
    }
    fn accept_changes(&mut self, _: &mut ee_sim::World) {
        self.out.push("  acceptchanges null".into());
    }
    fn ask_delete(&mut self, _: FileDialog) -> BuilderResult {
        self.called("askdelete", &format!("askdelete {} {}", self.form, self.entity as i32))
    }
    fn clean_up(&mut self) {
        self.civ = None;
    }
    fn show_button(&mut self, button: BuilderButton, shown: bool) {
        // the driver's controls are the form table's indexes
        let (control, slot) = match button {
            BuilderButton::Load => (2, 0),
            BuilderButton::Save => (15, 1),
            BuilderButton::Exit => (16, 2),
            BuilderButton::Accept => (17, 3),
        };
        self.out.push(format!("  mode {control} {}", shown as u32));
        self.modes[slot] = shown as u32;
    }
    /// The original only ever hid them, and a builder opened later went without: a bug of its own, mended here.
    fn show_points(&mut self, shown: bool) {
        if !shown {
            let _ = self.r("hidepoints");
        }
    }
    fn set_naming_a_save(&mut self, on: bool) -> bool {
        std::mem::replace(&mut self.naming_a_save, on)
    }
    fn set_civilization_name(&mut self, name: &[u8]) {
        self.out.push(format!("  setcivilizationname '{}'", str::from_utf8(name).unwrap()));
    }
    fn set_name(&mut self, name: &[u8]) -> BuilderResult {
        self.called("setname", &format!("setname '{}'", str::from_utf8(name).unwrap()))
    }
    fn load_civilization(&mut self, file: &[u8], _: &mut ee_sim::World) -> BuilderResult {
        self.called("loadcivilization", &format!("loadcivilization '{}'", str::from_utf8(file).unwrap()))
    }
}

/// The `'...'` texts of a line, in order.
fn quoted(line: &str) -> Vec<String> {
    line.split('\'').skip(1).step_by(2).map(str::to_string).collect()
}

fn read_state(w: &mut World, line: &str) {
    let t: Vec<&str> = line.split_whitespace().collect();
    w.results = t[2..21].iter().map(|v| v.parse().unwrap()).collect();
    let q = quoted(line);
    w.typed = [q[0].clone(), q[1].clone()];
    w.files = [q[2].clone(), q[3].clone()];
    let rest = line.split_once("canchange ").unwrap().1;
    let r: Vec<&str> = rest.split_whitespace().collect();
    // canchange C lists L S selected A B locked K unchanged U points P multi M files ...
    w.can_change = r[0] == "1";
    w.lists = [r[2] == "1", r[3] == "1"];
    w.selected = [r[5] == "1", r[6] == "1"];
    w.locked = r[8] == "1";
    w.unchanged = r[10] == "1";
    w.points = r[12].parse().unwrap();
    w.multi = r[14] == "1";
    let civ = line.rsplit_once(" civ ").unwrap().1;
    w.civ = if civ == "none" { None } else { Some(civ.to_string()) };
    w.modes = [9; 4];
}

/// What a case of the original's does to the builder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Event(CivBuilderEvent),
    Open(u32),
    Close,
}

fn step_of(kind: &str) -> Step {
    let event = match kind {
        "showchangename" => CivBuilderEvent::ShowChangeName,
        "acceptchangename" => CivBuilderEvent::AcceptChangeName,
        "showload" => CivBuilderEvent::ShowLoad,
        "acceptload" => CivBuilderEvent::AcceptLoad,
        "showsave" => CivBuilderEvent::ShowSave,
        "cancelsave" => CivBuilderEvent::CancelSave,
        "cancelload" => CivBuilderEvent::CancelLoad,
        "cancelname" => CivBuilderEvent::CancelName,
        "acceptsave" => CivBuilderEvent::AcceptSave,
        "savenameselected" => CivBuilderEvent::SaveNameSelected,
        "purchasedselected" => CivBuilderEvent::PurchasedSelected,
        "potentialselected" => CivBuilderEvent::PotentialSelected,
        "purchase" => CivBuilderEvent::Purchase,
        "returned" => CivBuilderEvent::Returned,
        "updatecontrols" => CivBuilderEvent::UpdateControls,
        "cancelchanges" => CivBuilderEvent::CancelChanges,
        "acceptchanges" => CivBuilderEvent::AcceptChanges,
        "deleteinload" | "deleteinsave" => CivBuilderEvent::Delete,
        "cleanup" => return Step::Close,
        _ => return Step::Open(kind.strip_prefix("buttons").unwrap().parse().unwrap()),
    };
    Step::Event(event)
}

fn run(w: &mut World, step: Step, sim_world: &mut ee_sim::World) -> i32 {
    match step {
        Step::Event(event) => {
            return match dispatch(w, event, sim_world) {
                Ok(()) => 0,
                Err(BuilderError::NotFound) => 3,
                Err(BuilderError::NotAllowed) => 0xd,
                Err(BuilderError::Recorded(status)) => status,
                Err(other) => panic!("unexpected live helper error in the event recording: {other:?}"),
            }
        }
        Step::Open(flags) => opened(
            w,
            OpenButtons {
                accept: flags & 1 != 0,
                exit: flags & 2 != 0,
                load: flags & 4 != 0,
                save: flags & 8 != 0,
                hide_points: flags & 16 != 0,
            },
        ),
        Step::Close => w.clean_up(),
    }
    0
}

#[test]
fn golden_civ_builder() {
    let sim_world = &mut ee_sim::World::new();
    let text = String::from_utf8(GOLDEN.to_vec()).unwrap().replace("\r\n", "\n");
    let mut cases: Vec<Vec<&str>> = Vec::new();
    for line in text.lines() {
        if line.starts_with("case ") {
            cases.push(Vec::new());
        }
        cases.last_mut().unwrap().push(line);
    }
    assert_eq!(cases.len(), 2000);
    let mut w = World::default();
    let mut kinds = std::collections::BTreeSet::new();
    for (n, case) in cases.iter().enumerate() {
        // case N KIND form F entity E
        let head: Vec<&str> = case[0].split(' ').collect();
        let step = step_of(head[2]);
        kinds.insert(format!("{step:?}"));
        w.form = head[4].parse().unwrap();
        w.entity = head[6] == "1";
        read_state(&mut w, case[1]);
        w.out.clear();
        let result = run(&mut w, step, sim_world);
        w.out.push(format!("  result {result}"));
        w.out.push(format!(
            "  after civ {} modes {} {} {} {}",
            w.civ.is_some() as i32,
            w.modes[0],
            w.modes[1],
            w.modes[2],
            w.modes[3]
        ));
        let expected = &case[2..];
        for (k, e) in expected.iter().enumerate() {
            assert!(k < w.out.len(), "case {n} ({}): missing line {k}: {e}", case[0]);
            assert_eq!(w.out[k], *e, "case {n} ({}) line {k}", case[0]);
        }
        assert_eq!(w.out.len(), expected.len(), "case {n}: extra lines {:?}", &w.out[expected.len()..]);
    }
    assert_eq!(kinds.len(), 19 + 32);
}
