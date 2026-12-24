//! `mouse_modes.rs` tests: the golden replay (`golden_mouse_modes.txt`, the round 30 driver's new side over the
//! original modes' fake world: per call the mode, the mouse and the placements' records; per host op its arguments,
//! floats and answer; after the call the records) and a few scripted modes.

use super::*;
use crate::hud::main_form::golden::{mode_state, mouse_mode, Field, Io, Op, Trace, GHOST_LOCK};
use ee_data::known;
use ee_sim::ids::ClassId;

const GOLDEN: &str = include_str!("../golden_mouse_modes.txt");

fn hex(s: &str) -> f32 {
    f32::from_bits(u32::from_str_radix(s, 16).unwrap())
}

/// One logged host call: its number, a, b (or the wall preview's tiles), the io in; the answer, the io out.
#[derive(Debug)]
struct Call {
    op: u32,
    a: i64,
    b: Option<i64>,
    tiles: Vec<[i32; 2]>,
    io_in: Io,
    ret: i64,
    io_out: Io,
}

fn io(t: &[&str]) -> Io {
    Io { f: [hex(t[0]), hex(t[1]), hex(t[2]), hex(t[3])], n: [t[4].parse().unwrap(), t[5].parse().unwrap()] }
}

/// A recorded placement's technology: `kTechNone` until one is started.
fn technology(number: i32) -> Option<ee_sim::ids::TechnologyId> {
    ee_sim::ids::TechnologyId::from_record(number)
}

fn wall_of(t: &[&str]) -> EeScreensBuildWallFields {
    EeScreensBuildWallFields {
        state: t[0].parse().unwrap(),
        start: EeScreensPoint { x: hex(t[1]), y: hex(t[2]) },
        end: EeScreensPoint { x: hex(t[3]), y: hex(t[4]) },
        technology: technology(t[5].parse().unwrap()),
        player: PlayerId::from_index(t[6].parse().unwrap()),
        editor: false,
    }
}

fn gate_from(t: &[&str]) -> EeScreensBuildGateFields {
    let mut g = [0i32; 6];
    for (v, s) in g.iter_mut().zip(t) {
        *v = s.parse().unwrap();
    }
    gate_of(g)
}

fn gate_of(g: [i32; 6]) -> EeScreensBuildGateFields {
    EeScreensBuildGateFields {
        unit_class: None,
        tile_x: g[0],
        tile_y: g[1],
        technology: technology(g[2]),
        wall_type: ClassId::from_record(g[3]),
        direction: g[4],
        player: PlayerId::from_index(g[5] as usize),
        editor: false,
    }
}

#[test]
fn the_placements_made() {
    let w = EeScreensBuildWallFields::new(true);
    assert_eq!((w.state, w.start.x, w.end.y, w.technology, w.editor), (0, -99.0, -99.0, None, true));
    let g = EeScreensBuildGateFields::new(false);
    assert_eq!((g.tile_x, g.tile_y, g.direction, g.technology, g.editor), (-99, -99, 2, None, false));
}

/// The host replaying a mode's logged calls in order.
struct Replay {
    calls: std::vec::IntoIter<Call>,
    /// The mode's mouse location.
    at: [f32; 2],
    orders: ShiftOrders,
}

impl Replay {
    fn next(&mut self, op: Op) -> Call {
        let call = self.calls.next().unwrap_or_else(|| panic!("{op:?} past the log"));
        assert_eq!(call.op, op as u32, "{op:?}, not {call:?}");
        call
    }
}

impl Trace for Replay {
    fn op(&mut self, op: Op, a: i64, b: i64, io: &mut Io) -> i64 {
        let call = self.next(op);
        assert_eq!((call.a, call.b, call.io_in), (a, Some(b), *io), "{call:?}");
        *io = call.io_out;
        call.ret
    }
    fn text_set(&mut self, _: &[u8]) {
        panic!("no texts in the modes");
    }
    fn text_get(&mut self) -> Vec<u8> {
        panic!("no texts in the modes");
    }
    fn wall_tiles(&mut self, tiles: &[[i32; 2]]) {
        let call = self.next(Op::PreviewWall);
        assert_eq!((call.a, call.tiles.as_slice()), (tiles.len() as i64, tiles), "{call:?}");
    }
    fn mouse_location(&self) -> [f32; 2] {
        self.at
    }
    fn orders(&mut self) -> &mut ShiftOrders {
        &mut self.orders
    }
}

#[test]
fn replays_the_golden() {
    let world = &mut World::new();
    let mut lines = GOLDEN.lines().peekable();
    let (mut modes, mut placements, mut calls_seen) = (0, 0, 0);
    let mut orders = ShiftOrders::default();
    while let Some(line) = lines.next() {
        let t: Vec<&str> = line.split(' ').collect();
        assert_eq!(t[0], ">", "{line}");
        let first = if t[1] == "M" { 3 } else { 2 };
        let at = [hex(t[first]), hex(t[first + 1])];
        let mut calls = Vec::new();
        while lines.peek().is_some_and(|l| l.starts_with("o ")) {
            let t: Vec<&str> = lines.next().unwrap().split(' ').collect();
            let op: u32 = t[1].parse().unwrap();
            let a = t[2].parse().unwrap();
            let (b, tiles, rest) = if op == Op::PreviewWall as u32 {
                let tiles = if t[4] == "-" {
                    Vec::new()
                } else {
                    let n: Vec<i32> = t[4].split(',').map(|s| s.parse().unwrap()).collect();
                    n.chunks(2).map(|c| [c[0], c[1]]).collect()
                };
                (None, tiles, &t[5..])
            } else {
                (Some(t[3].parse().unwrap()), Vec::new(), &t[4..])
            };
            assert_eq!(rest[6], "=");
            if i64::from(op) != GHOST_LOCK {
                calls.push(Call {
                    op,
                    a,
                    b,
                    tiles,
                    io_in: io(&rest[..6]),
                    ret: rest[7].parse().unwrap(),
                    io_out: io(&rest[8..14]),
                });
            }
        }
        calls_seen += calls.len();
        let end: Vec<&str> = lines.next().unwrap().split(' ').collect();
        assert_eq!(end[0], "=");
        let mut host = Replay { calls: calls.into_iter(), at, orders };
        match t[1] {
            "M" => {
                mouse(&mut host, mouse_mode(t[2].parse().unwrap()), at, world);
                assert_eq!(end[1], "0", "every mode answered 0");
                modes += 1;
            }
            "W" => {
                let wall = Placement::new(wall_of(&t[4..]));
                wall_update(&mut host, &wall, at, world);
                assert_eq!(wall.snapshot(), wall_of(&end[1..]), "{line}");
                placements += 1;
            }
            _ => {
                let gate = Placement::new(gate_from(&t[4..]));
                gate_update(&mut host, &gate, at, world);
                assert_eq!(gate.snapshot(), gate_from(&end[1..]), "{line}");
                placements += 1;
            }
        }
        assert!(host.calls.next().is_none(), "{line}: calls left");
        // (the recorded session kept them from one call to the next)
        orders = host.orders;
    }
    assert!(
        modes > 1000 && placements > 100 && calls_seen > 5000,
        "{modes} modes, {placements} placements, {calls_seen} calls"
    );
}

/// A host answering calls from a table of (call, a, b, answer), `i64::MIN` matching any a or b (unlisted calls
/// answer 0), and recording every call.
#[derive(Default)]
struct Script {
    answers: Vec<(Op, i64, i64, i64)>,
    log: Vec<(Op, i64, i64)>,
}

impl Script {
    fn asked(&self, op: Op) -> bool {
        self.log.iter().any(|call| call.0 == op)
    }
}

impl Trace for Script {
    fn op(&mut self, op: Op, a: i64, b: i64, _: &mut Io) -> i64 {
        self.log.push((op, a, b));
        let hit = |x: i64, y: i64| x == y || x == i64::MIN;
        self.answers.iter().find(|w| w.0 == op && hit(w.1, a) && hit(w.2, b)).map_or(0, |w| w.3)
    }
    fn text_set(&mut self, _: &[u8]) {}
    fn text_get(&mut self) -> Vec<u8> {
        Vec::new()
    }
    fn wall_tiles(&mut self, _: &[[i32; 2]]) {}
}

fn run(h: &mut Script, mode: MouseMode, world: &mut World) {
    mouse(h, mode, [1.0, 2.0], world);
}

// the recorded bits of the mouse buttons and the keys
const LEFT_PRESSED: i64 = 1;
const LEFT_RELEASED: i64 = 4;
const RIGHT_PRESSED: i64 = 8;
const RIGHT_RELEASED: i64 = 32;
const KEY_FOUND: i64 = 1;
const KEY_HELD: i64 = 2;
const KEY_JUST_PRESSED: i64 = 4;
// what the recorded ghost and cinematic calls ask
const GHOST_CAN_PLACE: i64 = 0;
const GHOST_TYPE: i64 = 1;
const CINE_END: i64 = 0;
const CINE_ENDING: i64 = 1;
const CINE_PAUSE: i64 = 2;
const CINE_SCREENSHOT: i64 = 3;
const BASE_UPDATE_MOUSE: i64 = 5;
const BASE_UPDATE_KEYBOARD: i64 = 6;

#[test]
fn a_cinematic_asks_the_mouse_nothing() {
    let world = &mut World::new();
    let mut h = Script::default();
    run(&mut h, MouseMode::Cinematic, world);
    assert!(h.log.is_empty());
}

#[test]
fn a_captured_mouse_only_locks_the_cursor_in_the_flare_mode() {
    let world = &mut World::new();
    let mut h = Script { answers: vec![(Op::MdCaptured, 0, 0, 1)], ..Default::default() };
    run(&mut h, MouseMode::Flare, world);
    assert_eq!(
        h.log,
        [
            (Op::SetField, Field::CursorLocked as i64, 1),
            (Op::MdPointer, PointerShape::Flare as i64, 0),
            (Op::MdCaptured, 0, 0),
        ]
    );
}

#[test]
fn a_quick_shift_placement_builds_once_and_keeps_the_ghost() {
    let mut world = World::new();
    let mut h = Script {
        answers: vec![
            (Op::MdButtons, 0, 0, LEFT_PRESSED | LEFT_RELEASED),
            (Op::MdShift, 0, 0, 1),
            (Op::MdGhost, -1, 0, 1),
            (Op::MdGhost, 0, GHOST_CAN_PLACE, 1),
        ],
        ..Default::default()
    };
    run(&mut h, MouseMode::Build, &mut world);
    let builds: Vec<_> = h.log.iter().copied().filter(|e| e.0 == Op::MdBuild).collect();
    assert_eq!(builds, [(Op::MdBuild, 1, 0)]);
    assert!(!h.asked(Op::ClearGhosts));
}

#[test]
fn a_quick_cancel_clears_the_ghost_without_building() {
    let mut h = Script { answers: vec![(Op::MdButtons, 0, 0, RIGHT_PRESSED | RIGHT_RELEASED)], ..Default::default() };
    run(&mut h, MouseMode::Build, &mut World::new());
    assert!(h.asked(Op::ClearGhosts));
    assert!(!h.asked(Op::MdBuild));
}

#[test]
fn an_unplaceable_ghost_stops_the_build_unless_it_is_one_of_several_farms() {
    let world = &mut World::new();
    for (count, ty, built) in
        [(2, known::unit::B_FARM, true), (1, known::unit::B_FARM, false), (2, ClassId::new(7), false)]
    {
        let mut h = Script {
            answers: vec![
                (Op::MdButtons, 0, 0, LEFT_RELEASED),
                (Op::MdGhost, -1, 0, count),
                (Op::MdGhost, i64::MIN, GHOST_TYPE, ty.raw().into()),
            ],
            ..Default::default()
        };
        run(&mut h, MouseMode::Build, world);
        assert_eq!(h.asked(Op::MdBuild), built, "{count} {ty:?}");
    }
}

fn key(k: KeyCode, bits: i64) -> (Op, i64, i64, i64) {
    (Op::MdKey, k as i64, 0, bits)
}

const DOWN: i64 = KEY_FOUND | KEY_HELD | KEY_JUST_PRESSED;
const JUST: i64 = KEY_FOUND | KEY_JUST_PRESSED;

/// The cinematic's calls of one keyboard update with these answers.
fn cinematic(answers: Vec<(Op, i64, i64, i64)>, world: &mut World) -> Vec<i64> {
    let mut h = Script { answers, ..Default::default() };
    assert_eq!(update_keyboard(&mut h, MouseMode::Cinematic, world), 0);
    assert!(!h.asked(Op::Base), "the cinematic takes the keys");
    h.log.iter().filter(|o| o.0 == Op::MdCinematic && o.1 != CINE_ENDING).map(|o| o.1).collect()
}

#[test]
fn the_cinematic_keys() {
    let world = &mut World::new();
    // Escape or F1 held and just pressed ends it, unless paused (then F3 may pause)
    assert_eq!(cinematic(vec![key(KeyCode::Escape, DOWN)], world), [CINE_END]);
    assert_eq!(cinematic(vec![key(KeyCode::F1, DOWN)], world), [CINE_END]);
    assert_eq!(cinematic(vec![key(KeyCode::Escape, JUST)], world), [] as [i64; 0]);
    assert_eq!(
        cinematic(vec![key(KeyCode::Escape, DOWN), (Op::CommsPaused, 0, 0, 1), key(KeyCode::F3, JUST)], world),
        [CINE_PAUSE]
    );
    // F3 just pressed pauses unless the cinematic is ending; then F9 takes a screenshot
    assert_eq!(cinematic(vec![key(KeyCode::F3, JUST), key(KeyCode::F9, JUST)], world), [CINE_PAUSE]);
    assert_eq!(
        cinematic(vec![key(KeyCode::F3, JUST), (Op::MdCinematic, CINE_ENDING, 0, 1), key(KeyCode::F9, JUST)], world),
        [CINE_SCREENSHOT]
    );
    assert_eq!(cinematic(vec![key(KeyCode::F9, KEY_JUST_PRESSED)], world), [] as [i64; 0]);
    // held but not just pressed: neither F3 nor F9
    let held = KEY_FOUND | KEY_HELD;
    assert_eq!(cinematic(vec![key(KeyCode::F3, held), key(KeyCode::F9, held)], world), [] as [i64; 0]);
}

#[test]
fn every_other_mode_leaves_the_keys_to_the_form() {
    let world = &mut World::new();
    for mode in [MouseMode::Normal, MouseMode::Camera, MouseMode::Build] {
        let mut h = Script { answers: vec![(Op::Base, BASE_UPDATE_KEYBOARD, 0, 7)], ..Default::default() };
        assert_eq!(update_keyboard(&mut h, mode, world), 7);
        assert_eq!(h.log, [(Op::Base, BASE_UPDATE_KEYBOARD, 0)]);
    }
}

#[test]
fn update_mouse_runs_the_hack_the_controls_then_the_mode_read_after_them() {
    let world = &mut World::new();
    let base = (Op::Base, BASE_UPDATE_MOUSE, 0);
    // no scrolling: only the flag cleared
    let mut h = Script {
        answers: vec![(Op::Field, Field::UiState as i64, 0, mode_state(MouseMode::Cinematic))],
        ..Default::default()
    };
    assert_eq!(update_mouse(&mut h, world), 0);
    assert_eq!(h.log.len(), 2);
    // captured: the controls' result
    let mut h = Script { answers: vec![(Op::MouseCaptured, 0, 0, 1), (base.0, base.1, 0, 4)], ..Default::default() };
    assert_eq!(update_mouse(&mut h, world), 4);
    assert_eq!(h.log[3..], [(Op::MdHack, 2, 0), (Op::MouseCaptured, 0, 0), base]);
    // free: the mode (none here) after the controls, its answer 0
    let mut h = Script {
        answers: vec![(Op::MdMouseAt, 0, 0, MouseMode::Cinematic as i64), (base.0, base.1, 0, 4)],
        ..Default::default()
    };
    assert_eq!(update_mouse(&mut h, world), 0);
    assert_eq!(h.log.iter().filter(|o| o.0 == Op::MdMouseAt).count(), 2);
    assert_eq!(*h.log.last().unwrap(), (Op::MdMouseAt, 0, 0));
}

#[test]
fn nested_placement_updates_release_the_lock_before_callbacks() {
    let wall = Placement::new(EeScreensBuildWallFields::new(false));
    let call = wall.clone();
    wall.get(|before| {
        call.set(|w| w.state = 1);
        assert_eq!(before.state, 0);
    });
    assert_eq!(wall.snapshot().state, 1);
    assert!(!wall.get(|w| w.editor));
}

#[test]
fn airport_command_preview_matches_its_wire_order() {
    use AirportCommand::*;
    for (command, number, column) in [
        (Fighter, 8, Some(12)),
        (Bomber, 9, Some(0)),
        (AtomicBomber, 10, Some(0)),
        (TimedAtomicBomber, 12, Some(0)),
        (TimedBomber, 13, Some(0)),
        (TimedFighter, 14, Some(12)),
        (TimedRally, 15, None),
        (Paratrooper, 20, Some(0)),
    ] {
        assert_eq!(command as i64, number);
        assert_eq!(command.damage_column(), column);
    }
}
