//! The model-backed form: [`FormHost`] answers the form's controls from [`CivChoiceForm`] and hands the rest to the
//! game's host; the list's clicks ([`click_line`]). The decisions themselves are `golden.rs`'s (the original's calls).

use super::*;
use crate::civilization::civ_whole::{LangString, LevelValues};
use crate::menu::save_load::EE_SCREENS_OP_POST_EVENT;

/// The game's calls, as the form hands them on.
#[derive(Default)]
struct Game {
    calls: Vec<String>,
    /// `EE_SCREENS_TEXT_PDCS_LOAD`'s answer
    load: u32,
    /// the civilizations' names and files (`EE_SCREENS_TEXT_PDCS_CIV_*`)
    civs: Vec<(&'static str, &'static str)>,
}

impl Game {
    fn call(&mut self, op: u32, a: u32) {
        self.calls.push(format!("call {op:#x} {a}"));
    }
    fn put(&mut self, which: u32, text: &[u8]) {
        self.calls.push(format!("put {which:#x} {}", String::from_utf8_lossy(text)));
    }
}

/// Each call logged as the op it was on the screens' host.
impl ChoiceCalls<Tables> for Game {
    fn string(&mut self, id: u32) -> Option<Vec<u8>> {
        Some(format!("S{id}").into_bytes())
    }
    fn civilizations(&mut self, _: &Tables) -> u32 {
        self.call(EE_SCREENS_GAME_PDCS_CIVS, 0);
        self.civs.len() as u32
    }
    fn civilization_name(&mut self, _: &Tables, i: u32) -> Option<Vec<u8>> {
        self.civs.get(i as usize).map(|c| c.0.as_bytes().to_vec())
    }
    fn civilization_file(&mut self, _: &Tables, i: u32) -> Option<Vec<u8>> {
        self.civs.get(i as usize).map(|c| c.1.as_bytes().to_vec())
    }
    fn load(&mut self, file: &[u8], _sim_world: &mut ee_sim::World) -> u32 {
        self.put(EE_SCREENS_TEXT_PDCS_LOAD, file);
        self.load
    }
    fn request(&mut self, _sim_world: &mut ee_sim::World) {
        self.call(EE_SCREENS_GAME_PDCS_REQUEST, 0);
    }
    fn pause(&mut self, _sim_world: &mut ee_sim::World) {
        self.call(EE_SCREENS_GAME_PDCS_PAUSE, 0);
    }
    fn post(&mut self, event: u32, _sim_world: &mut ee_sim::World) {
        self.call(EE_SCREENS_OP_POST_EVENT, event);
    }
    fn close(&mut self) {
        self.call(EE_SCREENS_OP_CLOSE_FORM, 0);
    }
    fn pop(&mut self, _sim_world: &mut ee_sim::World) {
        self.call(EE_SCREENS_OP_POP, 0);
    }
    fn message(&mut self, _: u32, text: &[u8], _sim_world: &mut ee_sim::World) {
        self.put(EE_SCREENS_TEXT_MESSAGE, text);
    }
}

/// The civilization tables and the lookups: eras 10 and 11 ("Era 10" has Greeks and Romans, 11 none), upgrades of
/// category 2 named "Cat 2", level 3 "Lvl 3", worth 25%.
struct Tables {
    loaded: Vec<u32>,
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
    fn purchased_upgrades(&mut self, _: usize, _: &ee_sim::World) -> Vec<u32> {
        unreachable!("no civilization is edited")
    }
}

impl CivChoiceGame for Tables {
    fn civilizations(&mut self) -> (Vec<i32>, Vec<(i32, i32)>) {
        (vec![10, 11, 12], vec![(10, 20), (10, 21), (12, 22)])
    }
    fn loaded_upgrades(&mut self) -> Vec<u32> {
        self.loaded.clone()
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
    (game, Tables { loaded: vec![2 << 16 | 3] }, CivChoice::default())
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
    assert_eq!(
        game.calls,
        [
            format!("call {EE_SCREENS_GAME_PDCS_CIVS:#x} 0"),
            format!("call {EE_SCREENS_OP_POST_EVENT:#x} {}", EE_SCREENS_PDCS_LOAD | 1 << 16),
            format!("call {EE_SCREENS_GAME_PDCS_PAUSE:#x} 0"),
        ]
    );
}

#[test]
fn a_posted_load_shows_the_upgrades_or_the_error() {
    let sim_world = &mut ee_sim::World::new();
    let (mut game, mut tables, mut state) = world();
    run(&mut game, &mut tables, &mut state, EE_SCREENS_PDCS_OPEN, sim_world);
    run(&mut game, &mut tables, &mut state, EE_SCREENS_PDCS_LOAD | 1 << 16, sim_world);
    assert_eq!(game.calls[3], format!("put {EE_SCREENS_TEXT_PDCS_LOAD:#x} greeks.civ"));
    // the civilization's upgrade at its refund, with its category's header; the label hidden
    assert_eq!(lines(&state.form.stats), ["Cat 2/5/Category", "Cat 2/Lvl 3/10/131075/5/0/25%"]);
    assert!(!state.form.label_shown);
    // a file that does not load: the selection back to the first civilization, the error in the label
    game.load = 4;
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
    assert_eq!(game.calls, [format!("put {EE_SCREENS_TEXT_MESSAGE:#x} S31846")]);
    run(&mut game, &mut tables, &mut state, EE_SCREENS_PDCS_OPEN, sim_world);
    game.calls.clear();
    run(&mut game, &mut tables, &mut state, EE_SCREENS_PDCS_OK, sim_world);
    assert_eq!(
        game.calls,
        [
            format!("call {EE_SCREENS_GAME_PDCS_CIVS:#x} 0"),
            format!("put {EE_SCREENS_TEXT_PDCS_LOAD:#x} greeks.civ"),
            format!("call {EE_SCREENS_GAME_PDCS_REQUEST:#x} 0"),
            format!("call {EE_SCREENS_OP_CLOSE_FORM:#x} 0"),
        ]
    );
}

#[test]
fn cancel_pops_immediately_without_a_load_or_request() {
    let sim_world = &mut ee_sim::World::new();
    let (mut game, mut tables, mut state) = world();
    run(&mut game, &mut tables, &mut state, EE_SCREENS_PDCS_OPEN, sim_world);
    game.calls.clear();
    run(&mut game, &mut tables, &mut state, EE_SCREENS_PDCS_CANCEL, sim_world);
    assert_eq!(game.calls, [format!("call {EE_SCREENS_OP_POP:#x} 0")]);
}
