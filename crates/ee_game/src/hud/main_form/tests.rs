use super::golden::{mode_state, state_mode, Field, Io, Op, Trace, GHOST_LOCK};
use super::*;
use crate::iced_ui::hud::CTL_CHAT_LINE_FIRST;

/// One recorded call: `(op, a, b)`, the result, the io before and after (io calls), the payload (texts, tiles).
struct Call {
    head: [i64; 4],
    io: Option<(Io, Io)>,
    payload: Option<Vec<u8>>,
}

fn io_of(v: &[i64]) -> Io {
    Io {
        f: [
            f32::from_bits(v[0] as u32),
            f32::from_bits(v[1] as u32),
            f32::from_bits(v[2] as u32),
            f32::from_bits(v[3] as u32),
        ],
        n: [v[4], v[5]],
    }
}

fn parse(field: &str) -> Call {
    let (nums, payload) = match field.find(" x") {
        Some(i) => {
            let hex = &field[i + 2..];
            let bytes = (0..hex.len() / 2).map(|k| u8::from_str_radix(&hex[2 * k..2 * k + 2], 16).unwrap()).collect();
            (&field[..i], Some(bytes))
        }
        None => (field, None),
    };
    let v: Vec<i64> = nums.split(' ').map(|x| x.parse().unwrap()).collect();
    let io = if v.len() == 16 { Some((io_of(&v[4..10]), io_of(&v[10..16]))) } else { None };
    Call { head: [v[0], v[1], v[2], v[3]], io, payload }
}

/// Not the ghosts' lock, which is gone: the World is borrowed for all of it.
fn still_made(call: &Call) -> bool {
    call.head[0] != GHOST_LOCK
}

/// The recorded calls of one golden line: each must come in order, answered with its result.
struct Replay {
    calls: Vec<Call>,
    at: usize,
    line: usize,
}

impl Replay {
    fn next(&mut self, op: Op, a: i64, b: i64) -> &Call {
        let line = self.line;
        let at = self.at;
        let want = self.calls.get(at).unwrap_or_else(|| panic!("line {line}: extra {op:?}"));
        assert_eq!([op as i64, a, b], want.head[..3], "line {line}: call {at}, {op:?}");
        self.at += 1;
        &self.calls[at]
    }
}

/// The recorder also gave the form an old group from 4 to 7. No control of the form is in one (`dbuicontrols`), and
/// the original only ever set the groups 1 and 2. The form reads the old group just to turn it off, so a group it has
/// takes the number's place in those two calls, and every call is still compared. The number of groups renamed.
fn rename_unknown_groups(calls: &mut [Call]) -> usize {
    let read = [Op::Field as i64, Field::EntityGroup as i64, 0];
    let mut renamed = 0;
    for at in 0..calls.len() {
        let group = calls[at].head[3];
        if calls[at].head[..3] != read || ControlGroup::from_number(group).is_some() {
            continue;
        }
        assert!((4..=7).contains(&group), "group {group}");
        assert_eq!(calls[at + 1].head[..3], [Op::EntityGroup as i64, group, 0], "the old group is turned off");
        calls[at].head[3] = ControlGroup::Messages as i64;
        calls[at + 1].head[1] = ControlGroup::Messages as i64;
        renamed += 1;
    }
    renamed
}

impl Trace for Replay {
    fn op(&mut self, op: Op, a: i64, b: i64, io: &mut Io) -> i64 {
        let line = self.line;
        let mine = *io;
        let want = self.next(op, a, b);
        if let Some((before, after)) = want.io {
            assert_eq!(mine.f.map(f32::to_bits), before.f.map(f32::to_bits), "line {line}: io in of {op:?}");
            assert_eq!(mine.n, before.n, "line {line}: io in of {op:?}");
            *io = after;
        }
        want.head[3]
    }
    fn text_set(&mut self, text: &[u8]) {
        let line = self.line;
        let want = self.next(Op::TextSet, text.len() as i64, 0);
        assert_eq!(want.payload.as_deref(), Some(text), "line {line}: the held text");
    }
    fn text_get(&mut self) -> Vec<u8> {
        let len = self.next(Op::TextGet, 0, 0).head[3];
        self.next(Op::TextGet, len, 0).payload.clone().unwrap()
    }
    fn wall_tiles(&mut self, tiles: &[[i32; 2]]) {
        let line = self.line;
        let bytes: Vec<u8> = tiles.iter().flat_map(|t| t.iter().flat_map(|v| v.to_le_bytes())).collect();
        let want = self.next(Op::PreviewWall, tiles.len() as i64, 0);
        assert_eq!(want.payload.as_deref(), Some(&bytes[..]), "line {line}: the wall's tiles");
    }
}

/// `EEUIFMainGame::DrawPolygons` (0x26550c), which the game no longer has: the bottom panels (and with a selected
/// unit the unit panels) unless the main game form is in the no-scroll mode, then the base's drawing.
fn draw_polygons(h: &mut Replay) -> i64 {
    if h.a(Op::MainUiState, 0) != mode_state(MouseMode::Cinematic) {
        for id in [0x74, 0x73, 0x72] {
            h.a(Op::DrawBackground, id);
        }
        if h.t(Op::UnitSelected) {
            for id in [0x6f, 0x70, 0x71] {
                h.a(Op::DrawBackground, id);
            }
        }
    }
    h.a(Op::Base, 4)
}

const GOLDEN: &str = include_str!("../golden_main_form.txt");

/// `build/sc24/mf/driver.cpp 1 N golden`: per call (C: `CopyData`, S: `RefreshStatus`, D: `DisplayChatLine`,
/// I: `ShowInformation`), the new host's ops and answers; the driver checked them against the original's calls
/// (cut from 3fcc1992).
#[test]
fn golden_main_form() {
    let world = &mut World::new();
    let mut kinds = std::collections::BTreeMap::new();
    for (k, line) in GOLDEN.lines().enumerate() {
        let (kind, rest) = line.split_at(1);
        let calls = rest.split('|').skip(1).map(parse).filter(still_made).collect();
        let mut h = Replay { calls, at: 0, line: k + 1 };
        match kind {
            "C" => {
                let result = copy_data(&mut h, world);
                assert_eq!(result, h.calls[h.at - 1].head[3], "line {}: CopyData's result", k + 1);
            }
            "S" => refresh_status(&mut h, world),
            "D" => display_chat_line(&mut h),
            _ => show_information(&mut h, world),
        }
        assert_eq!(h.at, h.calls.len(), "line {}: calls missing", k + 1);
        *kinds.entry(kind.to_string()).or_insert(0) += 1;
    }
    for kind in ["C", "S", "D", "I"] {
        assert!(kinds.get(kind).copied().unwrap_or(0) >= 200, "{kinds:?}");
    }
}

/// Every call and its answers from a table (a -1 answers any a; then 0); the held text, the walls previewed.
#[derive(Default)]
struct Log {
    countdowns: Vec<(i64, u32)>,
    calls: Vec<(Op, i64, i64)>,
    answers: Vec<(Op, i64, i64)>,
    text: Vec<u8>,
    walls: Vec<Vec<[i32; 2]>>,
    io: Io,
}

impl Trace for Log {
    fn op(&mut self, op: Op, a: i64, b: i64, io: &mut Io) -> i64 {
        self.calls.push((op, a, b));
        if matches!(op, Op::Fps | Op::MouseTile | Op::WallStart) {
            *io = self.io;
        }
        match op {
            Op::NumTeams => return self.countdowns.len() as i64,
            Op::Countdown => {
                let (winner, seconds) = self.countdowns[a as usize];
                io.n[0] = seconds.into();
                return winner;
            }
            _ => {}
        }
        self.answers.iter().find(|x| x.0 == op && (x.1 == a || x.1 == -1)).map_or(0, |x| x.2)
    }
    fn text_set(&mut self, text: &[u8]) {
        self.text = text.to_vec();
    }
    fn text_get(&mut self) -> Vec<u8> {
        self.text.clone()
    }
    fn wall_tiles(&mut self, tiles: &[[i32; 2]]) {
        self.walls.push(tiles.to_vec());
    }
}

#[test]
fn ceil_rounds_up_from_nearest() {
    assert_eq!(um_ceil(59.5), 60);
    assert_eq!(um_ceil(60.0), 60);
    assert_eq!(um_ceil(60.4), 61);
    assert_eq!(um_ceil(2.5), 3);
    assert_eq!(um_ceil(-3.5), -3);
}

/// The frame rate's text is the held text (the string's), ": " and the ceiling.
#[test]
fn frame_rate_text() {
    let world = &mut World::new();
    let mut h = Log {
        answers: vec![(Op::Field, Field::ClockMode as i64, 2)],
        io: Io { f: [59.2, 0.0, 0.0, 0.0], n: [0, 0] },
        ..Default::default()
    };
    refresh_status(&mut h, world);
    assert!(h.calls.contains(&(Op::TextString, string_ids::IDS_FPS.into(), 0)));
    // (this Log's string call leaves the population's "0/0" held)
    assert_eq!(h.text, b"0/0: 60");
}

/// A text shown whole on the first free line: one Display, no rest.
#[test]
fn chat_shown_whole_once() {
    let mut h = Log { answers: vec![(Op::ChatLength, -1, 10), (Op::ChatDisplay, -1, 10)], ..Default::default() };
    display_chat_line(&mut h);
    let displays: Vec<_> = h.calls.iter().filter(|o| o.0 == Op::ChatDisplay).collect();
    assert_eq!(displays, [&(Op::ChatDisplay, CTL_CHAT_LINE_FIRST.into(), 0)]);
    assert!(!h.calls.iter().any(|o| o.0 == Op::ChatRest));
}

/// The wall mode's drag previews every tile from the start to the mouse's.
#[test]
fn wall_drag_previews_the_line() {
    let world = &mut World::new();
    let mut h = Log {
        answers: vec![
            (Op::Field, Field::UiState as i64, mode_state(MouseMode::Wall)),
            (Op::Field, Field::WallState as i64, 1),
        ],
        io: Io { f: [2.5, 2.5, 0.0, 0.0], n: [5, 2] },
        ..Default::default()
    };
    copy_data(&mut h, world);
    assert_eq!(h.walls, [vec![[2, 2], [3, 2], [4, 2], [5, 2]]]);
}

const GOLDEN_MODES: &str = include_str!("../golden_main_form_modes.txt");

/// `build/sc25/mf/driver.cpp 1 N golden`: per call (K the constructor, E `SetEntityGroup`, U `SetUIState`, H
/// `SetHotKeyMode`, B `BuildUnit`, G `StartGate`, W `StartWall`, A `StartCalamity`, F `StartFlare`, P `StartPatrol`)
/// with its arguments, the new host's ops and answers; the driver checked them against the original's calls (cut
/// from 7f5a8b0a).
#[test]
fn golden_main_form_modes() {
    let world = &mut World::new();
    let mut kinds = std::collections::BTreeMap::new();
    let (mut dropped, mut unknown_groups, mut renamed) = (0, 0, 0);
    let technology = |number: i64| ee_sim::ids::TechnologyId::new(number as i32);
    for (k, line) in GOLDEN_MODES.lines().enumerate() {
        let mut fields = line.split('|');
        let head: Vec<&str> = fields.next().unwrap().split(' ').collect();
        let (kind, a, b) = (head[0], head[1].parse::<i64>().unwrap(), head[2].parse::<i64>().unwrap());
        let calls = fields.map(parse).filter(still_made).collect();
        let mut h = Replay { calls, at: 0, line: k + 1 };
        match kind {
            "K" => construct(&mut h, world),
            "E" => {
                // The recording also sets groups that no control of the form is in.
                let Some(group) = ControlGroup::from_number(a) else {
                    unknown_groups += 1;
                    continue;
                };
                renamed += rename_unknown_groups(&mut h.calls);
                set_entity_group(&mut h, group, world);
            }
            "U" => set_ui_state(&mut h, state_mode(a), world),
            "H" => {
                // The recording also sets mode 3, which left both groups as they were. The game only ever set mode 0.
                let Some(mode) = HotKeyMode::from_number(a) else {
                    assert_eq!(a, 3, "line {}", k + 1);
                    dropped += 1;
                    continue;
                };
                set_hot_key_mode(&mut h, mode);
            }
            "B" => build_unit(&mut h, a, technology(b), world),
            "G" => start_gate(&mut h, technology(a), world),
            "W" => start_wall(&mut h, technology(a), world),
            "A" => start_calamity(&mut h, technology(a), world),
            "F" => start_targeting(&mut h, MouseMode::Convert, world),
            _ => start_targeting(&mut h, MouseMode::Heal, world),
        }
        assert_eq!(h.at, h.calls.len(), "line {}: calls missing", k + 1);
        *kinds.entry(kind.to_string()).or_insert(0) += 1;
    }
    assert_eq!((dropped, kinds["H"]), (12, 47));
    assert_eq!((unknown_groups, kinds["E"], renamed), (26, 28, 4));
    for kind in ["K", "E", "U", "H", "B", "G", "W", "A", "F", "P"] {
        assert!(kinds.get(kind).copied().unwrap_or(0) >= 20, "{kinds:?}");
    }
}

/// The hot key table: 40 control group keys, then 73 more.
#[test]
fn hot_key_table() {
    let keys = hot_keys();
    assert_eq!(keys.len(), 113);
    let select = |add| ScreenEvent::Shortcut(Shortcut::Group { action: GroupAction::Select { add }, group: 0 });
    assert_eq!(keys[0].events, [Some(select(false)), None, None, Some(select(true))]);
    assert_eq!(keys.iter().filter(|k| k.always).count(), 9);
}

/// The keyboard, the shortcut table and the players' key bindings all name a key by its scan code, so the names the
/// form uses keep these numbers; the table names every key the form binds.
#[test]
fn the_hot_keys_keep_their_scan_codes() {
    let codes = [
        (KeyCode::Escape, 0x01),
        (KeyCode::Digit1, 0x02),
        (KeyCode::Digit2, 0x03),
        (KeyCode::Digit3, 0x04),
        (KeyCode::Digit4, 0x05),
        (KeyCode::Digit5, 0x06),
        (KeyCode::Digit6, 0x07),
        (KeyCode::Digit7, 0x08),
        (KeyCode::Digit8, 0x09),
        (KeyCode::Digit9, 0x0a),
        (KeyCode::Digit0, 0x0b),
        (KeyCode::Back, 0x0e),
        (KeyCode::Tab, 0x0f),
        (KeyCode::Q, 0x10),
        (KeyCode::W, 0x11),
        (KeyCode::R, 0x13),
        (KeyCode::Y, 0x15),
        (KeyCode::U, 0x16),
        (KeyCode::I, 0x17),
        (KeyCode::LBracket, 0x1a),
        (KeyCode::RBracket, 0x1b),
        (KeyCode::Return, 0x1c),
        (KeyCode::A, 0x1e),
        (KeyCode::S, 0x1f),
        (KeyCode::D, 0x20),
        (KeyCode::F, 0x21),
        (KeyCode::G, 0x22),
        (KeyCode::H, 0x23),
        (KeyCode::Grave, 0x29),
        (KeyCode::Backslash, 0x2b),
        (KeyCode::Z, 0x2c),
        (KeyCode::X, 0x2d),
        (KeyCode::C, 0x2e),
        (KeyCode::V, 0x2f),
        (KeyCode::B, 0x30),
        (KeyCode::N, 0x31),
        (KeyCode::M, 0x32),
        (KeyCode::Comma, 0x33),
        (KeyCode::Period, 0x34),
        (KeyCode::Slash, 0x35),
        (KeyCode::Space, 0x39),
        (KeyCode::F1, 0x3b),
        (KeyCode::F2, 0x3c),
        (KeyCode::F3, 0x3d),
        (KeyCode::F4, 0x3e),
        (KeyCode::F5, 0x3f),
        (KeyCode::F10, 0x44),
        (KeyCode::Subtract, 0x4a),
        (KeyCode::Add, 0x4e),
        (KeyCode::F11, 0x57),
        (KeyCode::NumpadEnter, 0x9c),
        (KeyCode::Up, 0xc8),
        (KeyCode::Prior, 0xc9),
        (KeyCode::Left, 0xcb),
        (KeyCode::Right, 0xcd),
        (KeyCode::Down, 0xd0),
        (KeyCode::Delete, 0xd3),
        (KeyCode::Control, 0xe0),
        (KeyCode::Shift, 0xe1),
        (KeyCode::Alt, 0xe2),
    ];
    for (key, code) in codes {
        assert_eq!(key as u32, code, "{key:?}");
    }
    for key in hot_keys() {
        for name in [Some(key.key), key.modifiers[0], key.modifiers[1]].into_iter().flatten() {
            assert!(codes.iter().any(|(known, _)| *known == name), "{name:?}");
        }
    }
}

const GOLDEN_MEMBERS: &str = include_str!("../golden_main_form_members.txt");

/// `build/sc28/mf/driver.cpp 1 N golden`: per call (a `Activate`, d `Deactivate`, o `Open`, c `Close`, p
/// `DrawPolygons`, m `UpdateBackgroundMedia`, s `ShowAllBackgrounds`, h `HideAllBackgrounds`, x `HideMessages`, t
/// `SetPauseText`, i `Pause`/`ResumeInformation`, q `SetChatTop`, r `RefreshSavedGroups`, u `UpdateIconBar`) with
/// its argument, the new host's ops and answers; the driver checked them against the original's calls (cut from
/// 2cac466f).
#[test]
fn golden_main_form_members() {
    let world = &mut World::new();
    let mut kinds = std::collections::BTreeMap::new();
    let mut renamed = 0;
    for (k, line) in GOLDEN_MEMBERS.lines().enumerate() {
        let mut fields = line.split('|');
        let head: Vec<&str> = fields.next().unwrap().split(' ').collect();
        let (kind, a) = (head[0], head[1].parse::<i64>().unwrap());
        // The old media loader mirrored each epoch texture onto 23 toolkit bitmaps.
        // Check the retired writes against the original recording separately.
        let (retired, mut calls): (Vec<_>, Vec<_>) =
            fields.map(parse).filter(still_made).partition(|op| matches!(op.head[0], 130 | 141));
        // Opening the panel used to cache a toolkit background pointer.
        let retired: Vec<_> = retired.into_iter().filter(|op| op.head != [130, 0, 0, 0]).collect();
        if !retired.is_empty() {
            let expected =
                (103..=106).chain([100]).map(|id| [141, id, 8, 0]).chain((107..=124).map(|id| [141, id, 4, 0]));
            assert!(retired.into_iter().map(|op| op.head).eq(expected), "line {}", k + 1);
        }
        renamed += rename_unknown_groups(&mut calls);
        let mut h = Replay { calls, at: 0, line: k + 1 };
        match kind {
            "a" => activate(&mut h, world),
            "d" => deactivate(&mut h, world),
            "o" => open(&mut h, world),
            "c" => close(&mut h),
            "p" => {
                let result = draw_polygons(&mut h);
                assert_eq!(result, h.calls[h.at - 1].head[3], "line {}: DrawPolygons' result", k + 1);
            }
            "m" => h.retired(Retired::BackgroundMedia { only_if_visible: a != 0 }),
            "s" | "h" => HudUpdate::BackgroundVisibility(kind == "s").apply(&mut h, world),
            "x" => HudUpdate::HideMessages.apply(&mut h, world),
            "t" => HudUpdate::PauseText { victory: a != 0 }.apply(&mut h, world),
            "i" => HudUpdate::PauseInformation(a != 0).apply(&mut h, world),
            "q" => HudUpdate::ChatTop(a).apply(&mut h, world),
            "r" => refresh_saved_groups(&mut h, world),
            "u" => HudUpdate::IconBar.apply(&mut h, world),
            _ => panic!("unknown form replay action {kind}"),
        }
        assert_eq!(h.at, h.calls.len(), "line {}: calls missing", k + 1);
        *kinds.entry(kind.to_string()).or_insert(0) += 1;
    }
    assert_eq!(renamed, 14);
    for kind in ["a", "d", "o", "c", "p", "m", "s", "h", "x", "t", "i", "q", "r", "u"] {
        assert!(kinds.get(kind).copied().unwrap_or(0) >= 20, "{kinds:?}");
    }
}

/// `HideAllBackgrounds` hides 0x67..=0x7c, then 0x64, 0x65, 0x90, 0x8f, 0x91; `ShowAllBackgrounds` skips 0x6b and
/// the unit panels.
#[test]
fn backgrounds_shown_and_hidden() {
    let mut log = Log::default();
    hide_all_backgrounds(&mut log);
    let hidden: Vec<i64> = log.calls.iter().filter(|o| o.0 == Op::Background).map(|o| o.1).collect();
    assert_eq!(hidden.len(), 27);
    assert_eq!(&hidden[22..], &[0x64, 0x65, 0x90, 0x8f, 0x91]);
    let mut log = Log::default();
    show_all_backgrounds(&mut log);
    let shown: Vec<i64> = log.calls.iter().filter(|o| o.0 == Op::Background).map(|o| o.1).collect();
    assert!(!shown.contains(&0x6b) && !shown.contains(&0x70) && shown.contains(&0x72));
    assert_eq!(shown.len(), 22 - 4 + 4);
}

#[test]
fn wonder_rows_keep_match_order_for_ties_and_only_show_the_first_five() {
    let world = &mut World::new();
    let mut h =
        Log { countdowns: vec![(10, 99), (77, 42), (13, 42), (15, 7), (16, 81), (17, 0)], ..Default::default() };
    wonder_countdowns(&mut h, world);
    let labels: Vec<_> = h
        .calls
        .iter()
        .filter_map(|&(op, winner, seconds)| (op == Op::TextWonder).then_some((winner, seconds)))
        .collect();
    assert_eq!(labels, [(17, 0), (15, 7), (77, 42), (13, 42), (16, 81)]);
    h.calls.clear();
    h.countdowns = vec![(77, 99)];
    wonder_countdowns(&mut h, world);
    assert!(h.calls.contains(&(Op::TextWonder, 77, 99)));
    for index in 1..5 {
        assert!(h.calls.contains(&(Op::SetMode, HudControl::WonderCountdown(index).id().into(), 0)));
    }
}
