//! cheats.rs over a mock host: the table, the parse, the list and the dispatch.

use crate::app::cheats::{CheatAction, CheatHost, CheatPlan, EeAppCheats};
use crate::game_ids::ResourceType;

#[derive(Default)]
struct Mock {
    multiplayer: bool,
    log: Vec<String>,
}

impl CheatHost for Mock {
    fn string(&mut self, id: u32) -> Vec<u8> {
        match id {
            30622 => b"headshot".to_vec(),
            30626 => b"atm".to_vec(),
            30632 => b"bam".to_vec(),
            30633 => b"Brainstorm".to_vec(),
            30671 => b"Cheat: ".to_vec(),
            _ => format!("c{id}").into_bytes(),
        }
    }
    fn multiplayer(&mut self) -> bool {
        self.multiplayer
    }
    fn chat(&mut self, line: &[u8]) {
        self.log.push(String::from_utf8_lossy(line).into_owned());
    }
    fn goto(&mut self, x: f32, y: f32, _sim_world: &mut crate::World) {
        self.log.push(format!("goto {x} {y}"));
    }
    fn find(&mut self, id: u32, _sim_world: &mut crate::World) {
        self.log.push(format!("find {id}"));
    }
}

fn parse(t: &EeAppCheats, h: &mut Mock, text: &str, sim_world: &mut crate::World) -> (i32, i32) {
    let (mut code, mut parameter) = (-7, -7);
    t.parse(h, text.as_bytes(), &mut code, &mut parameter, sim_world);
    (code, parameter)
}

#[test]
fn the_parse_strips_a_trailing_number_and_lowers_the_text() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    let t = EeAppCheats::new(&mut h);
    // a line longer than one character always takes atoi of its last two (0 here)
    assert_eq!(parse(&t, &mut h, "atm", sim_world), (5, 0));
    assert_eq!(parse(&t, &mut h, "ATM", sim_world), (5, 0));
    assert_eq!(parse(&t, &mut h, "brainstorm", sim_world), (0xd, 0));
    assert_eq!(parse(&t, &mut h, "bam 3", sim_world), (0xc, 3));
    assert_eq!(parse(&t, &mut h, "atm 77", sim_world), (5, 77));
    assert_eq!(parse(&t, &mut h, "atm 0", sim_world), (5, 0));
    assert_eq!(parse(&t, &mut h, "headshot 10", sim_world), (1, 10));
    // the last two characters "m7": 0 and not " 0", the text kept (and unknown)
    assert_eq!(parse(&t, &mut h, "atm7", sim_world), (0, 0));
    // a negative number: steps back a character
    assert_eq!(parse(&t, &mut h, "atm-5", sim_world), (0, -5));
    assert_eq!(parse(&t, &mut h, "a", sim_world), (0, -7));
    assert_eq!(parse(&t, &mut h, "", sim_world), (0, -7));
    assert_eq!(parse(&t, &mut h, "nothing here", sim_world), (0, 0));
}

#[test]
fn single_player_codes_are_refused_in_a_multiplayer_game() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock { multiplayer: true, ..Default::default() };
    let t = EeAppCheats::new(&mut h);
    assert_eq!(parse(&t, &mut h, "headshot", sim_world), (0, 0));
    assert_eq!(parse(&t, &mut h, "atm", sim_world), (5, 0));
}

#[test]
fn goto_and_find_move_the_camera() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    let t = EeAppCheats::new(&mut h);
    assert_eq!(parse(&t, &mut h, "goto 40 50.5", sim_world), (0, -7));
    assert_eq!(parse(&t, &mut h, "goto 12", sim_world), (0, -7));
    assert_eq!(parse(&t, &mut h, "goto  1e2x  -3", sim_world), (0, -7));
    assert_eq!(parse(&t, &mut h, "find 2 5", sim_world), (0, -7));
    assert_eq!(parse(&t, &mut h, "find 33554440", sim_world), (0, -7));
    assert_eq!(parse(&t, &mut h, "find", sim_world), (0, -7));
    assert_eq!(parse(&t, &mut h, "find 1 2 3", sim_world), (0, -7));
    assert_eq!(h.log, vec!["goto 40 50.5", "goto 100 -3", "find 33554437", "find 33554440"]);
}

#[test]
fn the_list_has_six_lines_of_five_slots() {
    let mut h = Mock::default();
    let t = EeAppCheats::new(&mut h);
    t.list(&mut h);
    assert_eq!(h.log.len(), 6);
    assert_eq!(h.log[0], "Cheat: headshot     c30623     c30624     c30625     atm");
    assert_eq!(h.log[2], "Cheat:      c30631     bam     Brainstorm     c30636");
    assert!(h.log[3].ends_with("c30640     "));
}

#[test]
fn the_dispatch_checks_the_player_and_runs_each_cheat() {
    use CheatAction::*;
    let plan = |code, player, parameter| CheatPlan::decode(code, player, parameter, true, 3).map(CheatPlan::into_parts);
    assert_eq!(plan(5, 1, 0), Some((1, vec![AddResource(ResourceType::GOLD, 1000)], false)));
    assert_eq!(plan(5, 3, 0), None);
    assert_eq!(plan(0xc, 2, 4), Some((2, vec![AdvanceEpoch(3)], false)));
    assert_eq!(plan(1, 0, 12), Some((2, vec![Kill { all: false }], false)));
    assert_eq!(plan(1, 0, 30), None);
    assert_eq!(plan(1, 0, 2), Some((2, vec![Kill { all: true }], false)));
    assert_eq!(
        plan(0x15, 1, 0).unwrap().1,
        vec![
            AddResource(ResourceType::STONE, 100000),
            AddResource(ResourceType::GOLD, 100000),
            AddResource(ResourceType::WOOD, 100000),
            AddResource(ResourceType::FOOD, 100000),
            AddResource(ResourceType::IRON, 100000),
            Explore,
            MakeVisible,
            ToggleInstantBuild,
            ResearchAll
        ]
    );
    assert_eq!(plan(2, 1, 0), Some((1, vec![EndGame { win: true }], false)));
    assert_eq!(plan(0x1a, 1, 0), Some((1, vec![EndGame { win: false }], false)));
    assert_eq!(plan(99, 1, 0), None);
    assert_eq!(plan(0x17, 1, 0), Some((1, vec![], true)));
    assert!(CheatPlan::decode(5, 1, 0, false, 3).is_none());
}
