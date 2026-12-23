//! The model-backed form: [`FormHost`] answers the form's controls from [`CivChoiceForm`] and hands the rest to the
//! game's host; the list's clicks ([`click_line`]). The decisions themselves are `golden.rs`'s (the original's calls).

use super::*;
use crate::civilization::civ_whole::{LangString, LevelValues};

/// A call the form handed on to the game.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Call {
    Civilizations,
    Load(String),
    Request(Civilization),
    Pause,
    Post(u32),
    Close,
    Pop,
    Message(String),
}

/// The game's calls, as the form hands them on.
#[derive(Default)]
struct Game {
    calls: Vec<Call>,
    /// the loader's error
    load: Option<u32>,
    /// the civilizations' names and files
    civs: Vec<(&'static str, &'static str)>,
}

impl ChoiceCalls<Tables> for Game {
    fn string(&mut self, id: u32) -> Option<Vec<u8>> {
        Some(format!("S{id}").into_bytes())
    }
    fn civilizations(&mut self, _: &Tables) -> u32 {
        self.calls.push(Call::Civilizations);
        self.civs.len() as u32
    }
    fn civilization_name(&mut self, _: &Tables, i: u32) -> Option<Vec<u8>> {
        self.civs.get(i as usize).map(|c| c.0.as_bytes().to_vec())
    }
    fn civilization_file(&mut self, _: &Tables, i: u32) -> Option<Vec<u8>> {
        self.civs.get(i as usize).map(|c| c.1.as_bytes().to_vec())
    }
    fn load(&mut self, file: &[u8], _sim_world: &mut ee_sim::World) -> Result<Civilization, u32> {
        self.calls.push(Call::Load(String::from_utf8_lossy(file).into()));
        self.load.map_or_else(|| Ok(loaded()), Err)
    }
    fn request(&mut self, civilization: &Civilization, _sim_world: &mut ee_sim::World) {
        self.calls.push(Call::Request(civilization.clone()));
    }
    fn pause(&mut self, _sim_world: &mut ee_sim::World) {
        self.calls.push(Call::Pause);
    }
    fn post(&mut self, event: u32, _sim_world: &mut ee_sim::World) {
        self.calls.push(Call::Post(event));
    }
    fn close(&mut self) {
        self.calls.push(Call::Close);
    }
    fn pop(&mut self, _sim_world: &mut ee_sim::World) {
        self.calls.push(Call::Pop);
    }
    fn message(&mut self, text: &[u8], _sim_world: &mut ee_sim::World) {
        self.calls.push(Call::Message(String::from_utf8_lossy(text).into()));
    }
}

/// The civilization tables and the lookups: eras 10 and 11 ("Era 10" has Greeks and Romans, 11 none), upgrades of
/// category 2 named "Cat 2", level 3 "Lvl 3", worth 25%.
struct Tables;

/// What the loader reads from any file.
fn loaded() -> Civilization {
    Civilization { name: b"Romans".to_vec(), upgrades: vec![2 << 16 | 3] }
}

impl CivCatalog for Tables {
    fn string(&mut self, id: i32) -> LangString {
        let text = match id {
            10 => "Era 10",
            11 => "Era 11",
            20 => "Greeks",
            21 => "Romans",
            102 => "Cat 2",
            203 => "Lvl 3",
            _ => return LangString { error: 3, text: Vec::new() },
        };
        LangString { error: 0, text: text.into() }
    }
    fn percent(&mut self, _: f32) -> Vec<u8> {
        b"25%".to_vec()
    }
    fn level(&mut self, _: u32, _: &ee_sim::World) -> Option<LevelValues> {
        Some(LevelValues { value: 0.25, bonus: 0.1 })
    }
    fn extra_cost(&mut self, _: u32, _: &ee_sim::World) -> i32 {
        5
    }
    fn base_cost(&mut self, _: u32, _: &ee_sim::World) -> i32 {
        unreachable!("no civilization is edited")
    }
    fn category_name_id(&mut self, category: u32, _: &ee_sim::World) -> Option<i32> {
        Some(100 + category as i32)
    }
    fn level_name_id(&mut self, level: u32, _: &ee_sim::World) -> i32 {
        200 + level as i32
    }
    fn upgrades(&mut self, _: &ee_sim::World) -> Vec<u32> {
        unreachable!("the form shows only a civilization's upgrades")
    }
    fn purchased_upgrades(&mut self, _: crate::civilization::CivSource, _: &ee_sim::World) -> Vec<u32> {
        unreachable!("no civilization is edited")
    }
}

impl CivChoiceGame for Tables {
    fn civilizations(&mut self) -> (Vec<i32>, Vec<(i32, i32)>) {
        (vec![10, 11, 12], vec![(10, 20), (10, 21), (12, 22)])
    }
}

fn run(game: &mut Game, tables: &mut Tables, state: &mut CivChoice, event: u32, sim_world: &mut ee_sim::World) {
    let mut host = FormHost { game, cb: tables, form: &mut state.form };
    assert_eq!(dispatch(&mut host, &mut state.loads, event, sim_world), Some(0));
}

fn lines(list: &CivListBox) -> Vec<String> {
    list.lines.iter().map(|l| String::from_utf8_lossy(l).into_owned()).collect()
}

fn world() -> (Game, Tables, CivChoice) {
    let game = Game { civs: vec![("Romans", "romans.civ"), ("Greeks", "greeks.civ")], ..Game::default() };
    (game, Tables, CivChoice::default())
}

#[test]
fn the_form_starts_as_its_table_rows() {
    let form = CivChoiceForm::default();
    assert!(form.civs.tabable && !form.stats.tabable);
    assert!(form.civs.upgrades_only && form.civs.sort && form.civs.show_points);
    assert!(!form.label_shown && form.civs.lines.is_empty() && form.civs.current().is_none());
}

#[test]
fn open_styles_fills_and_selects_the_first_civilization() {
    let sim_world = &mut ee_sim::World::new();
    let (mut game, mut tables, mut state) = world();
    run(&mut game, &mut tables, &mut state, EE_SCREENS_PDCS_OPEN, sim_world);
    let form = &state.form;
    // the list: not sorted, the eras in order (a header for each with a name, 12 has none), the first civilization
    assert_eq!(
        lines(&form.civs),
        ["Era 10/0/Category", "Era 10/Greeks/ / / / / ", "Era 10/Romans/ / / / / ", "Era 11/0/Category"]
    );
    assert_eq!(form.civs.current(), Some(1));
    assert!(!form.civs.sort && !form.civs.auto_select && form.civs.upgrades_only);
    assert!(form.stats.sort && !form.stats.show_points && !form.stats.upgrades_only);
    // the selection's load posted, "Please wait" shown; the triggers, hot keys and tab stop are the screen's
    assert_eq!((form.label.as_slice(), form.label_shown), (&b"S31842"[..], true));
    assert_eq!(game.calls, [Call::Civilizations, Call::Post(EE_SCREENS_PDCS_LOAD | 1 << 16), Call::Pause]);
}

#[test]
fn a_posted_load_shows_the_upgrades_or_the_error() {
    let sim_world = &mut ee_sim::World::new();
    let (mut game, mut tables, mut state) = world();
    run(&mut game, &mut tables, &mut state, EE_SCREENS_PDCS_OPEN, sim_world);
    run(&mut game, &mut tables, &mut state, EE_SCREENS_PDCS_LOAD | 1 << 16, sim_world);
    assert_eq!(game.calls[3], Call::Load("greeks.civ".into()));
    // the civilization's upgrade at its refund, with its category's header; the label hidden
    assert_eq!(lines(&state.form.stats), ["Cat 2/5/Category", "Cat 2/Lvl 3/10/131075/5/0/25%"]);
    assert!(!state.form.label_shown);
    // a file that does not load: the selection back to the first civilization, the error in the label
    game.load = Some(4);
    let civs = &mut state.form.civs;
    civs.select(2, false);
    run(&mut game, &mut tables, &mut state, EE_SCREENS_PDCS_SELECT, sim_world);
    let code = EE_SCREENS_PDCS_LOAD | 2 << 16;
    run(&mut game, &mut tables, &mut state, code, sim_world);
    assert_eq!(state.form.civs.current(), Some(1));
    assert_eq!((state.form.label.as_slice(), state.form.label_shown), (&b"S7152"[..], true));
    assert!(state.form.stats.lines.is_empty());
}

#[test]
fn a_click_selects_a_civilization_and_fires_once() {
    let sim_world = &mut ee_sim::World::new();
    let (mut game, mut tables, mut state) = world();
    run(&mut game, &mut tables, &mut state, EE_SCREENS_PDCS_OPEN, sim_world);
    assert_eq!(click_line(&mut state.form, 2), [EE_SCREENS_PDCS_SELECT, EE_SCREENS_PDCS_CLEAR]);
    assert_eq!(state.form.civs.current(), Some(2));
    // the same line again: no change, no selection event
    assert_eq!(click_line(&mut state.form, 2), [EE_SCREENS_PDCS_CLEAR]);
    // the header: the selection moves to the nearest civilization the other way
    assert_eq!(click_line(&mut state.form, 0), [EE_SCREENS_PDCS_SELECT, EE_SCREENS_PDCS_CLEAR]);
    assert_eq!(state.form.civs.current(), Some(1));
    // past the lines: only the button's event
    assert_eq!(click_line(&mut state.form, 9), [EE_SCREENS_PDCS_CLEAR]);
}

#[test]
fn ok_requests_the_selected_civilization_or_says_why_not() {
    let sim_world = &mut ee_sim::World::new();
    let (mut game, mut tables, mut state) = world();
    run(&mut game, &mut tables, &mut state, EE_SCREENS_PDCS_OK, sim_world);
    assert_eq!(game.calls, [Call::Message("S31846".into())]);
    run(&mut game, &mut tables, &mut state, EE_SCREENS_PDCS_OPEN, sim_world);
    game.calls.clear();
    run(&mut game, &mut tables, &mut state, EE_SCREENS_PDCS_OK, sim_world);
    assert_eq!(
        game.calls,
        [Call::Civilizations, Call::Load("greeks.civ".into()), Call::Request(loaded()), Call::Close]
    );
}

#[test]
fn cancel_pops_immediately_without_a_load_or_request() {
    let sim_world = &mut ee_sim::World::new();
    let (mut game, mut tables, mut state) = world();
    run(&mut game, &mut tables, &mut state, EE_SCREENS_PDCS_OPEN, sim_world);
    game.calls.clear();
    run(&mut game, &mut tables, &mut state, EE_SCREENS_PDCS_CANCEL, sim_world);
    assert_eq!(game.calls, [Call::Pop]);
}
