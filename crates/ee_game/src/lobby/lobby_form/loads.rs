//! The check before the start, and a saved game or scenario taken into the setup.

use super::*;

// ---- the start check, the loads

/// `LobbyCheckStart`: whether the game may start (a loaded game's file opens and matches; the players, colours,
/// teams and ready boxes), each reason shown.
pub(super) fn check_start<H: LobbyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) -> bool {
    let o = h.options(LobbySource::Lobby, sim_world);
    let mut load_ok = true;
    if o.load_type != 0 {
        let directory: &[u8] = if o.load_type == 2 { b"Saved Games\\" } else { b"Scenarios\\" };
        let file = h.text(LE_FORM_LOBBY, LobbyText::MapType, sim_world);
        let outcome = h.check_file(LobbyLoad::Start, &file, directory, sim_world);
        load_problem(h, outcome, sim_world);
        load_ok = outcome == LoadOutcome::Loaded;
    }
    let mut slots = [EeScreensLobbyStartSlot::default(); 16];
    for (i, slot) in slots.iter_mut().enumerate() {
        let p = lobby_player(h, i as u32, sim_world);
        *slot = EeScreensLobbyStartSlot { kind: p.r.kind, color: p.r.color, team: p.r.team, ready: p.r.is_ready };
    }
    let start = options::start_check(o.load_type, load_ok, o.multiplayer, &slots);
    for problem in start.problems {
        let text = h.string(match problem {
            StartProblem::NeedHuman => 10058,
            StartProblem::OnePlayerMultiplayer => 10009,
            StartProblem::OnePlayer => 10063,
            StartProblem::SameColour => 10016,
            StartProblem::SameTeam => 30411,
            StartProblem::NotReady => 10041,
        });
        message(h, &text, sim_world);
    }
    start.result
}

/// A load check's or header's problem shown: the file not found, a read error, the options' missing lines.
fn load_problem<H: LobbyHost + ?Sized>(h: &mut H, outcome: LoadOutcome, sim_world: &mut ee_sim::World) {
    let text = match outcome {
        LoadOutcome::NotFound => h.string(LE_IDS_NOT_FOUND),
        LoadOutcome::ReadError => h.string(LE_IDS_READ_ERROR),
        LoadOutcome::Mismatch => h.text(LE_FORM_LOBBY, LobbyText::MissingFiles, sim_world),
        LoadOutcome::Loaded => return,
    };
    message(h, &text, sim_world);
}

/// `LobbyFindFile`: the load screen's Load: the picked file's header checked against the lobby's options, its
/// options and players applied; the load screen closed. `kErrorOK` (0) with its name.
pub(super) fn find_file<H: LobbyHost + ?Sized>(
    h: &mut H,
    s: &RefCell<LobbyForm>,
    directory: &[u8],
    extension: &[u8],
    load_type: u32,
    sim_world: &mut ee_sim::World,
) -> Option<Vec<u8>> {
    let mut done = false;
    let mut result: i32 = 1;
    let mut name = Vec::new();
    let selection = h.call(
        LE_FORM_LOAD,
        LobbyCall::FormListSelected { list_form: LE_FORM_LOAD + 1, control: LE_LOAD_LIST },
        sim_world,
    );
    if selection != u32::MAX {
        let picked = h.text(LE_FORM_LOAD, LobbyText::SelectedFile(selection), sim_world);
        let file = [&picked[..], extension].concat();
        let outcome = h.check_file(LobbyLoad::Lobby(load_type), &file, directory, sim_world);
        match outcome {
            LoadOutcome::Loaded => {
                name = picked;
                h.call(
                    LE_FORM_LOBBY,
                    LobbyCall::SetOption { option: LobbyOption::LoadType, value: load_type },
                    sim_world,
                );
                h.put_text(LE_FORM_LOBBY, TextTarget::MapType, &file, sim_world);
                apply_saved_game_options(h, sim_world);
                result = rebuild_players(h, s, sim_world);
                done = true;
            }
            LoadOutcome::Mismatch => {
                load_problem(h, outcome, sim_world);
                result = LE_LOAD_ERROR;
            }
            LoadOutcome::NotFound | LoadOutcome::ReadError => load_problem(h, outcome, sim_world),
        }
    }
    if done {
        h.call(LE_FORM_LOAD, LobbyCall::OpenEvent { form: LE_FORM_LOAD, event: None }, sim_world);
        h.call(LE_FORM_LOAD, LobbyCall::Pop, sim_world);
        refresh(h, s, sim_world);
    }
    (result == 0).then_some(name)
}

/// `LobbyApplySavedGameOptions`: the loaded header's options (a copy: `EEGameOptions`' assignment checks each value)
/// into the lobby options, sent.
fn apply_saved_game_options<H: LobbyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    h.call(LE_FORM_LOBBY, LobbyCall::ApplySaved, sim_world);
}

/// One saved slot's fields into a slot taking it.
fn take_saved(p: &mut LobbyPlayer, saved: &LobbyPlayer, kind: PlayerKind, with_engine: bool) {
    p.r.kind = kind;
    p.name = saved.name.clone();
    p.r.citizens = saved.r.citizens;
    p.r.loaded_type = saved.r.kind as i32;
    p.r.color = saved.r.color;
    p.r.team = saved.r.team;
    p.r.b36 = saved.r.b36;
    if with_engine {
        p.r.engine = saved.r.engine; // port: the engine the saved game played (shown)
    }
}

/// A joined human taking a saved slot's citizens, colour, team and flag.
fn keep_human(p: &mut LobbyPlayer, saved: &LobbyPlayer) {
    p.r.citizens = saved.r.citizens;
    p.r.color = saved.r.color;
    p.r.team = saved.r.team;
    p.r.b36 = saved.r.b36;
}

/// `LobbyRebuildPlayers`: the slots rebuilt from the loaded header and sent: joined humans keep their slots (matched
/// by name in saved games), the others become computer, open or closed; 9 when the humans don't fit. (The fix of
/// the original's: running out of free slots stops the rebuild, which then fails.)
fn rebuild_players<H: LobbyHost + ?Sized>(h: &mut H, s: &RefCell<LobbyForm>, sim_world: &mut ee_sim::World) -> i32 {
    let mut others: Vec<LobbyPlayer> = Vec::new();
    let mut humans: Vec<LobbyPlayer> = Vec::new();
    for i in 0..16 {
        let mut p = lobby_player(h, 15 - i, sim_world);
        if p.r.kind.is_person() {
            humans.push(p);
        } else {
            p.r.kind = PlayerKind::Closed;
            others.push(p);
        }
    }
    let mut out_of_slots = false;
    let saved_game = h.options(LobbySource::Lobby, sim_world).load_type == 2;
    if !humans.is_empty() {
        if saved_game {
            for j in 0..16 {
                let saved = h.player(LobbySource::Header, j, sim_world);
                let human = saved.r.kind.is_person();
                if human {
                    if let Some(k) = humans.iter().position(|p| name_eq(&p.name, &saved.name)) {
                        let p = &mut humans[k];
                        p.r.kind = saved.r.kind;
                        p.r.loaded_type = saved.r.loaded_type;
                        keep_human(p, &saved);
                        let p = humans.remove(k);
                        put_lobby_player(h, p.r.slot, &p, sim_world);
                        continue;
                    }
                }
                let Some(mut p) = others.pop() else {
                    out_of_slots = true;
                    break;
                };
                let kind = if human {
                    PlayerKind::Open
                } else if saved.r.kind != PlayerKind::Computer {
                    PlayerKind::Closed
                } else {
                    PlayerKind::Computer
                };
                take_saved(&mut p, &saved, kind, true);
                put_lobby_player(h, p.r.slot, &p, sim_world);
            }
        } else {
            let saved = h.player(LobbySource::Header, 0, sim_world);
            let mut p = humans.pop().unwrap();
            keep_human(&mut p, &saved);
            put_lobby_player(h, p.r.slot, &p, sim_world);
            let count = h.call(LE_FORM_LOBBY, LobbyCall::HeaderPlayers, sim_world) as i32;
            for j in 1..16i32 {
                if j < count.wrapping_sub(1) {
                    let saved = h.player(LobbySource::Header, j as u32, sim_world);
                    if saved.r.b36 {
                        let Some(mut p) = others.pop() else {
                            out_of_slots = true;
                            break;
                        };
                        take_saved(&mut p, &saved, PlayerKind::Computer, true);
                        put_lobby_player(h, p.r.slot, &p, sim_world);
                    } else if let Some(mut p) = humans.pop() {
                        keep_human(&mut p, &saved);
                        put_lobby_player(h, p.r.slot, &p, sim_world);
                    } else {
                        let Some(mut p) = others.pop() else {
                            out_of_slots = true;
                            break;
                        };
                        take_saved(&mut p, &saved, PlayerKind::Open, false);
                        put_lobby_player(h, p.r.slot, &p, sim_world);
                    }
                } else {
                    let Some(mut p) = others.pop() else {
                        out_of_slots = true;
                        break;
                    };
                    p.r.kind = PlayerKind::Closed;
                    p.r.loaded_type = PlayerKind::Closed as i32;
                    p.r.b36 = false;
                    put_lobby_player(h, p.r.slot, &p, sim_world);
                }
            }
        }
    }
    let result = if !humans.is_empty() || out_of_slots { LE_LOAD_ERROR } else { 0 };
    if result == 0 {
        for j in 0..16 {
            h.call(LE_FORM_LOBBY, LobbyCall::FullPlayer(j), sim_world);
            let p = lobby_player(h, j as u32, sim_world);
            let host = lobby_player(h, 0, sim_world);
            show_player(h, s, &p, &host, None, sim_world);
        }
    }
    result
}

/// `operator==` of two `UWideString`s (a multibyte compare of two C strings: their bytes up to a 0).
pub(super) fn name_eq(a: &[u8], b: &[u8]) -> bool {
    let end = |s: &[u8]| s.iter().position(|&c| c == 0).unwrap_or(s.len());
    a[..end(a)] == b[..end(b)]
}

/// `LobbyIsColorUnique`: at most one human uses the colour (always for a loaded game).
pub(super) fn is_color_unique<H: LobbyHost + ?Sized>(h: &mut H, colour: u32, sim_world: &ee_sim::World) -> bool {
    let mut count = 0;
    if h.options(LobbySource::Lobby, sim_world).load_type == 0 {
        for i in 0..16 {
            let p = lobby_player(h, i, sim_world);
            if p.r.color == colour && p.r.kind == PlayerKind::Human {
                count += 1;
            }
        }
    }
    count <= 1
}
