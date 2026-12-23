//! The mods' part in the scenario editor (docs/MODS.md "The scenario editor"): the rows, controls and keys that a mod
//! gives it (`ee.ui.editor_row`, `editor_control`, `editor_key`), and what the handlers of its events may ask of it.
//! The words and the rules are OpenEE64's. This keeps what the scripts declared; the game's program places it, draws
//! it and lends its editor to the handlers as [`Editor`].

use crate::script::{answer, answer_job, function, give, Args, Flat, Job, Op, Out, Session};
use crate::table::Value;
use crate::things::{Arg, Done, Key};
use ee_base::lle_enums::KeyCode;
use ee_data::mod_events::{EditorAction, ViewEvent};
use ee_lua::{Callback, Context, Function, LUA_TFUNCTION};
use std::ffi::CStr;

/// The functions of `ee.ui` that are the editor's.
pub(crate) const FUNCTIONS: [(&CStr, Function); 11] = [
    (c"editor_row", function::<RowOf>()),
    (c"editor_control", function::<ControlOf>()),
    (c"editor_key", Function::new::<KeyOf>()),
    (c"refill", Function::new::<Refill>()),
    (c"create_map", Function::new::<CreateMap>()),
    (c"editor_selection", Function::new::<Selection>()),
    (c"editor_unit", Function::new::<Unit>()),
    (c"editor_place", Function::new::<PlaceUnits>()),
    (c"string", Function::new::<GameString>()),
    (c"scroll_camera", Function::new::<ScrollCamera>()),
    (c"value", Function::new::<ValueOf>()),
];

/// The editor's own controls that a mod may name: a tab's word, or `editor` for what stands on every tab, and the
/// control's role on it.
pub const ROLES: &[&str] = &[
    "editor.mini_map",
    "editor.player_list",
    "editor.undo_button",
    "editor.redo_button",
    "editor.load_button",
    "editor.test_button",
    "editor.save_button",
    "editor.exit_button",
    "editor.quick_save_button",
    "editor.quick_load_button",
    "editor.civ_builder_button",
    "editor.map_tab",
    "editor.elevation_tab",
    "editor.terrain_tab",
    "editor.units_tab",
    "editor.triggers_tab",
    "editor.players_tab",
    "editor.instructions_tab",
    "map.create_map_button",
    "map.blank_map",
    "map.random_map",
    "map.seeded_map",
    "map.width",
    "map.width_label",
    "map.height",
    "map.height_label",
    "map.default_terrain",
    "map.default_terrain_label",
    "map.map_size",
    "map.map_size_label",
    "map.map_style",
    "map.map_style_label",
    "map.seed",
    "map.seed_label",
    "map.elevation_file",
    "map.elevation_file_label",
    "map.land_height",
    "map.land_height_label",
    "map.water_cutoff",
    "map.water_cutoff_label",
    "map.land_cutoff",
    "map.land_cutoff_label",
    "map.water_depth",
    "map.water_depth_label",
    "elevation.raise_button",
    "elevation.lower_button",
    "elevation.level_button",
    "elevation.elevation_title",
    "elevation.strength_title",
    "elevation.strength_label",
    "elevation.elevation_slider",
    "elevation.strength_slider",
    "terrain.terrain_button",
    "terrain.mountains_button",
    "terrain.type_list",
    "terrain.type_label",
    "terrain.color_list",
    "terrain.color_label",
    "terrain.bitmap",
    "units.title_label",
    "units.world_button",
    "units.players_button",
    "units.sort_label",
    "units.land_button",
    "units.air_button",
    "units.naval_button",
    "units.structures_button",
    "units.heroes_button",
    "units.resources_button",
    "units.unit_list",
    "units.alpha_sort_button",
    "units.epoch_sort_button",
    "units.family_sort_button",
    "units.cargo_list",
    "units.remove_cargo_button",
    "units.rotation",
];
/// The list that `ee.ui.refill` fills again.
const UNIT_LIST: &str = "units.unit_list";

/// The keys' words of `ee.ui.editor_key`.
const KEYS: &[(&str, KeyCode)] = &[
    ("escape", KeyCode::Escape),
    ("1", KeyCode::Digit1),
    ("2", KeyCode::Digit2),
    ("3", KeyCode::Digit3),
    ("4", KeyCode::Digit4),
    ("5", KeyCode::Digit5),
    ("6", KeyCode::Digit6),
    ("7", KeyCode::Digit7),
    ("8", KeyCode::Digit8),
    ("back", KeyCode::Back),
    ("tab", KeyCode::Tab),
    ("q", KeyCode::Q),
    ("w", KeyCode::W),
    ("r", KeyCode::R),
    ("t", KeyCode::T),
    ("y", KeyCode::Y),
    ("u", KeyCode::U),
    ("i", KeyCode::I),
    ("lbracket", KeyCode::LBracket),
    ("rbracket", KeyCode::RBracket),
    ("return", KeyCode::Return),
    ("a", KeyCode::A),
    ("s", KeyCode::S),
    ("d", KeyCode::D),
    ("f", KeyCode::F),
    ("g", KeyCode::G),
    ("h", KeyCode::H),
    ("l", KeyCode::L),
    ("semicolon", KeyCode::Semicolon),
    ("grave", KeyCode::Grave),
    ("backslash", KeyCode::Backslash),
    ("z", KeyCode::Z),
    ("x", KeyCode::X),
    ("c", KeyCode::C),
    ("v", KeyCode::V),
    ("b", KeyCode::B),
    ("n", KeyCode::N),
    ("m", KeyCode::M),
    ("comma", KeyCode::Comma),
    ("period", KeyCode::Period),
    ("slash", KeyCode::Slash),
    ("space", KeyCode::Space),
    ("f1", KeyCode::F1),
    ("f2", KeyCode::F2),
    ("f3", KeyCode::F3),
    ("f4", KeyCode::F4),
    ("f5", KeyCode::F5),
    ("f9", KeyCode::F9),
    ("f10", KeyCode::F10),
    ("f11", KeyCode::F11),
    ("numpad1", KeyCode::Numpad1),
    ("numpad2", KeyCode::Numpad2),
    ("numpad4", KeyCode::Numpad4),
    ("numpad6", KeyCode::Numpad6),
    ("numpad7", KeyCode::Numpad7),
    ("numpad8", KeyCode::Numpad8),
    ("subtract", KeyCode::Subtract),
    ("add", KeyCode::Add),
    ("decimal", KeyCode::Decimal),
    ("numpadenter", KeyCode::NumpadEnter),
    ("home", KeyCode::Home),
    ("up", KeyCode::Up),
    ("prior", KeyCode::Prior),
    ("left", KeyCode::Left),
    ("right", KeyCode::Right),
    ("end", KeyCode::End),
    ("down", KeyCode::Down),
    ("insert", KeyCode::Insert),
    ("delete", KeyCode::Delete),
    ("control", KeyCode::Control),
    ("shift", KeyCode::Shift),
    ("alt", KeyCode::Alt),
];
/// The modifiers' words before a key (`ctrl+shift+f9`).
const MODIFIERS: [(&str, KeyCode); 3] = [("ctrl", KeyCode::Control), ("shift", KeyCode::Shift), ("alt", KeyCode::Alt)];

/// A tab with the panel at the bottom: the ones that take a mod's rows and controls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorTab {
    Map,
    Elevation,
    Terrain,
    Units,
}

impl EditorTab {
    pub const ALL: [EditorTab; 4] = [EditorTab::Map, EditorTab::Elevation, EditorTab::Terrain, EditorTab::Units];

    pub fn word(self) -> &'static str {
        match self {
            EditorTab::Map => "map",
            EditorTab::Elevation => "elevation",
            EditorTab::Terrain => "terrain",
            EditorTab::Units => "units",
        }
    }

    pub fn find(word: &str) -> Option<EditorTab> {
        Self::ALL.into_iter().find(|tab| tab.word() == word)
    }
}

/// `ee.ui.editor_row`: a row of controls above the tab's panel. The rows stack upwards from it.
#[derive(Clone, Debug, PartialEq)]
pub struct EditorRow {
    /// The mod's place among the ones that run.
    pub of: usize,
    pub name: String,
    pub tab: EditorTab,
    /// None: a line of the tab's text.
    pub height: Option<f32>,
    pub gap: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlKind {
    Button,
    CheckBox,
    EditBox,
    Label,
    ComboBox,
}

const CONTROL_KINDS: [(&str, ControlKind); 5] = [
    ("button", ControlKind::Button),
    ("check_box", ControlKind::CheckBox),
    ("edit_box", ControlKind::EditBox),
    ("label", ControlKind::Label),
    ("combo_box", ControlKind::ComboBox),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

const SIDES: [(&str, Side); 4] =
    [("left", Side::Left), ("right", Side::Right), ("top", Side::Top), ("bottom", Side::Bottom)];

/// A control of the editor's as a script names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ControlName {
    /// One of [`ROLES`].
    Own(&'static str),
    /// A mod's, by the mod's place among the ones that run. The mod may have none of the name.
    Mods { of: usize, name: String },
}

/// Where a mod's control stands.
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    /// In the mod's row of the name, after the controls before it.
    Row(String),
    /// Outside a side of another control, after the ones that are there. `along` moves it along that side.
    Beside { control: ControlName, side: Side, along: f32 },
}

/// `ee.ui.editor_control`.
#[derive(Clone, Debug, PartialEq)]
pub struct EditorControl {
    /// The mod's place among the ones that run.
    pub of: usize,
    pub name: String,
    pub tab: EditorTab,
    pub kind: ControlKind,
    /// Its text's string key; a text that is no key is shown as it is.
    pub text: String,
    /// The lines of a combo box, as `text`.
    pub items: Vec<String>,
    pub width: f32,
    /// None: its row's, or a line of the tab's text.
    pub height: Option<f32>,
    /// The space before it.
    pub gap: f32,
    pub place: Place,
}

/// When the handler of a key is called.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyMoment {
    /// As it goes down.
    Press,
    /// At each later pass while it is down.
    Held,
    /// As it comes up.
    Release,
}

const MOMENTS: [(&str, KeyMoment); 3] =
    [("press", KeyMoment::Press), ("held", KeyMoment::Held), ("release", KeyMoment::Release)];

/// `ee.ui.editor_key`: a key of the editor and the function that it calls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorKey {
    /// The mod's place among the ones that run.
    pub of: usize,
    /// As the script wrote it: the function's first argument.
    pub words: String,
    pub key: KeyCode,
    pub modifiers: Vec<KeyCode>,
    pub moment: KeyMoment,
    /// Its place in the registry of the mod's state.
    pub(crate) function: i32,
}

impl EditorKey {
    /// The word of its moment: the function's second argument.
    pub(crate) fn moment_word(&self) -> &'static str {
        MOMENTS.into_iter().find(|(_, moment)| *moment == self.moment).map_or("", |(word, _)| word)
    }
}

/// What the mods give the scenario editor, in the order in which their scripts said it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EditorParts {
    pub rows: Vec<EditorRow>,
    pub controls: Vec<EditorControl>,
    pub keys: Vec<EditorKey>,
}

impl EditorParts {
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty() && self.controls.is_empty() && self.keys.is_empty()
    }

    /// Takes off what a mod whose script failed declared.
    pub(crate) fn forget(&mut self, of: usize) {
        self.rows.retain(|row| row.of != of);
        self.controls.retain(|control| control.of != of);
        self.keys.retain(|key| key.of != of);
    }
}

/// What a control of the editor's shows (`ee.ui.value`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ControlValue {
    /// A check box or one button of several.
    YesNo(bool),
    /// A list's line from 0, or a slider's place.
    Whole(i64),
    Text(String),
}

/// A unit of the editor's world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EditorUnit {
    pub x: f32,
    pub y: f32,
    pub facing: f32,
    pub unit_class: i32,
    pub player: i32,
    /// The inner collision sphere of its class: the space that formations give it.
    pub size: f32,
}

/// Where `ee.ui.editor_place` puts a unit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UnitPlace {
    pub id: u32,
    pub x: f32,
    pub y: f32,
    pub facing: f32,
}

/// What a handler asks the editor to do. The editor does it once the handlers have run.
#[derive(Clone, Debug, PartialEq)]
pub enum EditorRequest {
    /// The unit list is filled again.
    Refill,
    /// The new map that the handler of this mod (its place among the ones that run) held back is made.
    CreateMap { of: usize },
    /// One action of the editor's that puts the units at their places.
    Place(Vec<UnitPlace>),
    /// The camera scrolls as by the arrow keys: each -1, 0 or 1.
    Scroll { x: i32, y: i32 },
}

/// The open scenario editor, lent to a handler. Only the editor's own handlers have it: nothing here reaches a game.
pub trait Editor {
    /// None for a control that shows no value, or is not there.
    fn value(&self, control: &ControlName) -> Option<ControlValue>;
    /// The selected units' ids; None while the editor does not edit its world.
    fn selection(&self) -> Option<Vec<u32>>;
    /// None for no unit, or while the editor does not edit its world.
    fn unit(&self, id: u32) -> Option<EditorUnit>;
    fn is_on_map(&self, x: f32, y: f32) -> bool;
    /// Takes the request -> whether the editor can do it now.
    fn ask(&self, request: EditorRequest) -> bool;
}

impl Session {
    /// The mod's place among the ones that run, by its id.
    fn mod_of(&self, id: &str) -> Option<usize> {
        self.mods.iter().position(|m| m.id.eq_ignore_ascii_case(id))
    }

    /// The control that the running mod means by the name; None when no mod of the name runs, or the running one
    /// declared none.
    fn control(&self, name: &str) -> Option<ControlName> {
        if let Some(role) = ROLES.iter().find(|role| **role == name) {
            return Some(ControlName::Own(role));
        }
        let (of, name) = match name.split_once(':') {
            Some((id, name)) => (self.mod_of(id)?, name),
            None => (self.current, name),
        };
        let is_declared = self.editor.controls.iter().any(|c| c.of == of && c.name == name);
        is_declared.then(|| ControlName::Mods { of, name: name.to_string() })
    }

    /// A name for a new row or control of the running mod's.
    fn check_editor_name(&self, name: &str) -> Done<()> {
        if name.is_empty() || name.contains(':') {
            return Err("a name is not empty and has no ':' (\"modid:Name\" names another mod's)".to_string());
        }
        let parts = &self.editor;
        let mut names =
            parts.rows.iter().map(|r| (r.of, &r.name)).chain(parts.controls.iter().map(|c| (c.of, &c.name)));
        if ROLES.contains(&name) || names.any(|(of, taken)| of == self.current && taken == name) {
            return Err(format!("the name \"{name}\" is the mod's already, or one of the editor's own"));
        }
        Ok(())
    }
}

/// A block's fields, each with the error that names it.
struct Block<'a>(&'a [(Key, Arg)]);

impl<'a> Block<'a> {
    fn of(args: &'a Args, at: usize) -> Done<Block<'a>> {
        match args.value(at) {
            Arg::Table(fields) => Ok(Block(fields)),
            _ => Err("its second argument is a table of its fields".to_string()),
        }
    }

    fn field(&self, name: &str) -> &'a Arg {
        self.0.iter().find(|(key, _)| matches!(key, Key::Name(n) if n == name)).map_or(&Arg::Nil, |(_, value)| value)
    }

    fn number(&self, name: &str) -> Done<Option<f32>> {
        match self.field(name) {
            Arg::Nil => Ok(None),
            Arg::Number(n) if n.abs() <= f64::from(f32::MAX) => Ok(Some(*n as f32)),
            _ => Err(format!("{name} is a number")),
        }
    }

    fn text(&self, name: &str) -> Done<String> {
        match self.field(name) {
            Arg::Nil => Ok(String::new()),
            value => value.text().ok_or_else(|| format!("{name} is a string")),
        }
    }

    fn tab(&self) -> Done<Option<EditorTab>> {
        let word = self.text("tab")?;
        if word.is_empty() {
            return Ok(None);
        }
        let tab = EditorTab::find(&word);
        tab.map(Some).ok_or_else(|| "tab is \"map\", \"elevation\", \"terrain\" or \"units\"".to_string())
    }

    fn texts(&self, name: &str) -> Done<Vec<String>> {
        let not_a_list = || format!("{name} is a list of string keys");
        let entries = match self.field(name) {
            Arg::Nil => return Ok(Vec::new()),
            Arg::Table(entries) => entries,
            _ => return Err(not_a_list()),
        };
        (1..=entries.len() as i64)
            .map(|place| {
                let entry = entries.iter().find(|(key, _)| *key == Key::Place(place));
                entry.and_then(|(_, text)| text.text()).ok_or_else(not_a_list)
            })
            .collect()
    }
}

/// `ee.ui.editor_row("Name", { tab = "terrain", height = 22, gap = 4 })`
struct RowOf;
impl Op for RowOf {
    const DECLARES: bool = true;
    fn run(s: &mut Session, args: &Args) -> Done<Out> {
        let name = args.text(0, "ee.ui.editor_row: a name")?;
        let row = (|| {
            let block = Block::of(args, 1)?;
            let (tab, height, gap) = (block.tab()?, block.number("height")?, block.number("gap")?.unwrap_or(4.0));
            if height.is_some_and(|h| h < 0.0) || gap < 0.0 {
                return Err("height and gap are 0 or more".to_string());
            }
            s.check_editor_name(&name)?;
            let tab = tab.ok_or("a row is on a tab with the bottom panel: map, elevation, terrain or units")?;
            Ok(EditorRow { of: s.current, name: name.clone(), tab, height: height.filter(|h| *h > 0.0), gap })
        })();
        s.editor.rows.push(row.map_err(|why| format!("ee.ui.editor_row(\"{name}\"): {why}"))?);
        Ok(Out::Nil)
    }
}

/// `ee.ui.editor_control("Name", { kind = "check_box", text = "key", width = 140, row = "Row" })`, or with
/// `beside = "units.unit_list", side = "top", gap = 2, along = 0` in the place of `row`
struct ControlOf;
impl Op for ControlOf {
    const DECLARES: bool = true;
    fn run(s: &mut Session, args: &Args) -> Done<Out> {
        let name = args.text(0, "ee.ui.editor_control: a name")?;
        let control = Block::of(args, 1).and_then(|block| editor_control(s, &name, &block));
        s.editor.controls.push(control.map_err(|why| format!("ee.ui.editor_control(\"{name}\"): {why}"))?);
        Ok(Out::Nil)
    }
}

fn editor_control(s: &Session, name: &str, block: &Block<'_>) -> Done<EditorControl> {
    let kind = block.text("kind")?;
    let kind = CONTROL_KINDS.into_iter().find(|(word, _)| *word == kind).map(|(_, kind)| kind);
    let kind = kind.ok_or("kind is \"button\", \"check_box\", \"edit_box\", \"label\" or \"combo_box\"")?;
    let (row, beside) = (block.text("row")?, block.text("beside")?);
    if row.is_empty() == beside.is_empty() {
        return Err("exactly one of row and beside".to_string());
    }
    let side = block.text("side")?;
    let side = SIDES.into_iter().find(|(word, _)| *word == side).map(|(_, side)| side);
    let along = block.number("along")?.unwrap_or(0.0);
    let gap = block.number("gap")?.filter(|gap| *gap >= 0.0);
    let (width, height) = (block.number("width")?.unwrap_or(0.0), block.number("height")?.unwrap_or(0.0));
    if width <= 0.0 || height < 0.0 {
        return Err("width is above 0, height 0 or more".to_string());
    }
    s.check_editor_name(name)?;
    let mut tab = block.tab()?;
    let (place, own_gap) = if beside.is_empty() {
        tab = tab.or_else(|| {
            let of_name = s.editor.rows.iter().find(|r| r.of == s.current && r.name == row);
            of_name.map(|r| r.tab)
        });
        (Place::Row(row), 4.0)
    } else {
        let side = side.ok_or("side is \"left\", \"right\", \"top\" or \"bottom\"")?;
        let control = s.control(&beside).ok_or_else(|| format!("the editor has no control \"{beside}\" before it"))?;
        if control == ControlName::Own(UNIT_LIST) && side == Side::Bottom {
            return Err(format!("nothing goes below {UNIT_LIST}: the game moves its bottom side"));
        }
        tab = tab.or_else(|| match &control {
            ControlName::Own(role) => role.split_once('.').and_then(|(tab, _)| EditorTab::find(tab)),
            ControlName::Mods { of, name } => {
                s.editor.controls.iter().find(|c| c.of == *of && c.name == *name).map(|c| c.tab)
            }
        });
        (Place::Beside { control, side, along }, 2.0)
    };
    let tab =
        tab.ok_or("its tab is none of map, elevation, terrain and units: give tab, or a row or a control of a tab")?;
    Ok(EditorControl {
        of: s.current,
        name: name.to_string(),
        tab,
        kind,
        text: block.text("text")?,
        items: block.texts("items")?,
        width,
        height: Some(height).filter(|h| *h > 0.0),
        gap: gap.unwrap_or(own_gap),
        place,
    })
}

/// The key of `ctrl+shift+f9` and its modifiers.
fn read_key(words: &str) -> Done<(KeyCode, Vec<KeyCode>)> {
    let mut parts: Vec<&str> = words.split('+').collect();
    let word = parts.pop().unwrap_or_default();
    let mut modifiers = Vec::new();
    for part in parts {
        let modifier = MODIFIERS.into_iter().find(|(word, _)| *word == part).map(|(_, key)| key);
        let modifier = modifier.filter(|key| !modifiers.contains(key));
        modifiers.push(modifier.ok_or_else(|| format!("\"{part}\" is no modifier (ctrl, shift, alt, each once)"))?);
    }
    let key = KEYS.iter().find(|(known, _)| *known == word).map(|(_, key)| *key);
    let key = key.ok_or_else(|| {
        let known: Vec<_> = KEYS.iter().map(|(word, _)| *word).collect();
        format!("\"{word}\" is no key (the keys: {})", known.join(", "))
    })?;
    Ok((key, modifiers))
}

/// `ee.ui.editor_key("ctrl+f9", "press", function(key, what) ... end)`
struct KeyOf;
impl Callback for KeyOf {
    fn invoke(l: Context<'_>) -> i32 {
        let is_function = l.get_top() >= 3 && l.type_of(3) == LUA_TFUNCTION;
        let read = |s: &Session, args: &Args| {
            s.first_run_only()?;
            let words = args.text(0, "ee.ui.editor_key: a key")?;
            let what = args.text(1, "ee.ui.editor_key: its moment")?;
            let key = (|| {
                if !is_function {
                    return Err("the handler is a function".to_string());
                }
                let (key, modifiers) = read_key(&words)?;
                let moment = MOMENTS.into_iter().find(|(word, _)| *word == what).map(|(_, moment)| moment);
                let moment =
                    moment.ok_or_else(|| format!("there is no moment \"{what}\" of a key (press, held, release)"))?;
                Ok(EditorKey { of: s.current, words: words.clone(), key, modifiers, moment, function: 0 })
            })();
            key.map_err(|why| format!("ee.ui.editor_key(\"{words}\", \"{what}\"): {why}"))
        };
        // (checked before the function is kept: nothing else gives its place in the registry back)
        let checked = answer(l, |s| read(s, &Args::read(l)).map(|_| Out::Nil));
        give(l, checked);
        l.push_value(3);
        let function = l.ref_registry();
        let kept = answer(l, |s| {
            let key = read(s, &Args::read(l))?;
            s.editor.keys.push(EditorKey { function, ..key });
            Ok(Out::Nil)
        });
        give(l, kept);
        0
    }
}

/// The editor that `what` needs.
fn editor<'a>(job: &Job<'a>, what: &str) -> Done<&'a dyn Editor> {
    job.editor.ok_or_else(|| {
        format!("{what} is for the handlers of the scenario editor's events and keys, while the editor is open")
    })
}

/// `ee.ui.refill("units.unit_list")`: the list filled again, which asks editor_unit_listed -> true
struct Refill;
impl Callback for Refill {
    fn invoke(l: Context<'_>) -> i32 {
        let asked = answer_job(l, |job| {
            let list = Args::read(l).text(0, "ee.ui.refill: a list")?;
            let editor = editor(job, "ee.ui.refill()")?;
            if list != UNIT_LIST {
                return Err(format!(
                    "ee.ui.refill(\"{list}\"): only {UNIT_LIST} is filled again (its question: editor_unit_listed)"
                ));
            }
            if job.session.borrow().hears(ViewEvent::EditorUnitListed) {
                return Err("ee.ui.refill(): not in the handler of editor_unit_listed, which it asks".to_string());
            }
            Ok(Out::Bool(editor.ask(EditorRequest::Refill)))
        });
        give(l, asked)
    }
}

/// `ee.ui.create_map()`: the new map that this mod held back (editor_create_map) let go -> true; false when it holds
/// none
struct CreateMap;
impl Callback for CreateMap {
    fn invoke(l: Context<'_>) -> i32 {
        let asked = answer_job(l, |job| {
            let editor = editor(job, "ee.ui.create_map()")?;
            let of = job.session.borrow().current;
            Ok(Out::Bool(editor.ask(EditorRequest::CreateMap { of })))
        });
        give(l, asked)
    }
}

/// `ee.ui.editor_selection()` -> the ids of the selected units, nil while the editor does not edit its world
struct Selection;
impl Callback for Selection {
    fn invoke(l: Context<'_>) -> i32 {
        l.check_stack_msg(4, c"too many values");
        let units = answer_job(l, |job| {
            let units = editor(job, "ee.ui.editor_selection()")?.selection();
            Ok(units.map_or(Out::Nil, |units| Out::Numbers(units.into_iter().map(i64::from).collect())))
        });
        give(l, units)
    }
}

/// `ee.ui.editor_unit(id)` -> `{ x, y, facing, unit_class, player, size }`, nil for none
struct Unit;
impl Callback for Unit {
    fn invoke(l: Context<'_>) -> i32 {
        l.check_stack_msg(4, c"too many values");
        // (as numbers in the state's arena: no value is left to drop while Lua makes the table)
        let unit = answer_job(l, |job| {
            let id = Args::read(l).whole(0, "ee.ui.editor_unit: a unit's id")?;
            let editor = editor(job, "ee.ui.editor_unit()")?;
            let unit = u32::try_from(id).ok().and_then(|id| editor.unit(id));
            Ok(unit.map_or(Out::Nil, |u| {
                let places = [u.x, u.y, u.facing, u.size].map(|n| i64::from(n.to_bits()));
                Out::Numbers(places.into_iter().chain([u.unit_class, u.player].map(i64::from)).collect())
            }))
        });
        let numbers = match unit {
            Ok(Flat::Numbers(numbers)) => numbers.as_chunks::<8>().0,
            other => return give(l, other),
        };
        l.new_table();
        for (at, name) in [c"x", c"y", c"facing", c"size", c"unit_class", c"player"].into_iter().enumerate() {
            let number = i64::from_le_bytes(numbers[at]);
            if at < 4 {
                l.push_number(f32::from_bits(number as u32).into());
            } else {
                l.push_integer(number);
            }
            l.set_field(-2, name);
        }
        1
    }
}

/// `ee.ui.editor_place{ { id = 12, x = 40.5, y = 31, facing = 1.57 }, ... }`: the units that can turn put at their
/// places by one action -> true; false while the editor does not edit its world
struct PlaceUnits;
impl Callback for PlaceUnits {
    fn invoke(l: Context<'_>) -> i32 {
        let asked = answer_job(l, |job| {
            let editor = editor(job, "ee.ui.editor_place()")?;
            let args = Args::read(l);
            let places = read_places(args.value(0)).map_err(|why| format!("ee.ui.editor_place: {why}"))?;
            if editor.selection().is_none() {
                return Ok(Out::Bool(false));
            }
            for place in &places {
                if editor.unit(place.id).is_none() {
                    return Err(format!("ee.ui.editor_place: the editor's world has no unit {}", place.id));
                }
                if !editor.is_on_map(place.x, place.y) {
                    return Err(format!("ee.ui.editor_place: the place of the unit {} is off the map", place.id));
                }
            }
            Ok(Out::Bool(editor.ask(EditorRequest::Place(places))))
        });
        give(l, asked)
    }
}

fn read_places(list: &Arg) -> Done<Vec<UnitPlace>> {
    let Arg::Table(entries) = list else { return Err("a list of places".to_string()) };
    let read = |at: i64| {
        let place = entries.iter().find(|(key, _)| *key == Key::Place(at));
        let Some((_, Arg::Table(fields))) = place else {
            return Err(format!("place {at} is {{ id =, x =, y =, facing = }}"));
        };
        let number = |name: &str| match Block(fields).number(name) {
            Ok(Some(n)) => Ok(n),
            _ => Err(format!("place {at} has no number {name}")),
        };
        // (a unit's id has more digits than a fraction keeps)
        let id = match Block(fields).field("id") {
            Arg::Number(n) if (0.0..=f64::from(u32::MAX)).contains(n) && n.trunc() == *n => *n as u32,
            _ => return Err(format!("place {at}: id is a unit's id")),
        };
        Ok(UnitPlace { id, x: number("x")?, y: number("y")?, facing: number("facing")? })
    };
    (1..=entries.len() as i64).map(read).collect()
}

/// `ee.ui.string(id)`: the string of that number in the player's language (a unit class's `name_id`), "" for none
struct GameString;
impl Callback for GameString {
    fn invoke(l: Context<'_>) -> i32 {
        let text = answer_job(l, |job| {
            let id = Args::read(l).whole(0, "ee.ui.string: a string's number")?;
            editor(job, "ee.ui.string()")?;
            let text = job.session.borrow().things.strings.text(id).unwrap_or_default();
            Ok(Out::Value(Value::Text(text.into_bytes())))
        });
        give(l, text)
    }
}

/// `ee.ui.scroll_camera(dx, dy)`: the camera scrolled as by the arrow keys, each -1, 0 or 1 (dx 1 right, dy 1 up)
struct ScrollCamera;
impl Callback for ScrollCamera {
    fn invoke(l: Context<'_>) -> i32 {
        let asked = answer_job(l, |job| {
            let args = Args::read(l);
            let [x, y] =
                [(0, "dx"), (1, "dy")].map(|(at, name)| args.whole(at, &format!("ee.ui.scroll_camera: {name}")));
            let (x, y) = (x?, y?);
            let editor = editor(job, "ee.ui.scroll_camera()")?;
            if !(-1..=1).contains(&x) || !(-1..=1).contains(&y) {
                return Err(format!("ee.ui.scroll_camera({x}, {y}): dx and dy are each -1, 0 or 1"));
            }
            editor.ask(EditorRequest::Scroll { x: x as i32, y: y as i32 });
            Ok(Out::Nil)
        });
        give(l, asked)
    }
}

/// `ee.ui.value("map.width")`: what a control of the editor's shows
struct ValueOf;
impl Callback for ValueOf {
    fn invoke(l: Context<'_>) -> i32 {
        let value = answer_job(l, |job| {
            let name = Args::read(l).text(0, "ee.ui.value: a control's name")?;
            let editor = editor(job, "ee.ui.value()")?;
            let control = job.session.borrow().control(&name);
            let control = control.ok_or_else(|| format!("ee.ui.value(\"{name}\"): the editor has no such control"))?;
            Ok(match editor.value(&control) {
                None => Out::Nil,
                Some(ControlValue::YesNo(yes)) => Out::Bool(yes),
                Some(ControlValue::Whole(n)) => Out::Whole(n),
                Some(ControlValue::Text(text)) => Out::Value(Value::Text(text.into_bytes())),
            })
        });
        give(l, value)
    }
}

/// Sets `ee.ui` and `ee.editor_actions` of the table on top of the stack.
pub(crate) fn set_up(l: Context<'_>, missing: Function) {
    l.new_table();
    for (name, function) in FUNCTIONS {
        l.push_cfunction(function);
        l.set_field(-2, name);
    }
    l.new_table();
    l.push_cfunction(missing);
    l.set_field(-2, c"__index");
    l.set_metatable(-2);
    l.set_field(-2, c"ui");
    l.new_table();
    for (number, action) in EditorAction::ALL.into_iter().enumerate() {
        l.push_bytes(action.name().as_bytes());
        l.push_integer(number as i64);
        l.raw_set(-3);
    }
    l.set_field(-2, c"editor_actions");
}
