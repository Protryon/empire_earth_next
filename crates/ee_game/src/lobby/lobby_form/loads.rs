//! The check before the start, and a saved game or scenario taken into the setup.

use super::*;

// ---- the start check, the loads

/// `LobbyCheckStart`: whether the game may start (a loaded game's file opens and matches; the players, colours,
/// teams and ready boxes), each reason shown.
pub(super) fn check_start<H: LobbyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) -> bool {
    let o = h.options(LobbySource::Lobby, sim_world);
    let mut load_ok = true;
    if o.load_type != 0 {
        let kind = if o.load_type == 2 { FileKind::SavedGame } else { FileKind::Scenario };
        let file = h.map_type(sim_world);
        let outcome = h.check_file(LobbyLoad::Start, &file, kind.directory().as_bytes(), sim_world);
        load_problem(h, outcome);
        load_ok = outcome == LoadOutcome::Loaded;
    }
    let mut slots = [EeScreensLobbyStartSlot::default(); LobbySeat::COUNT];
    for (slot, seat) in slots.iter_mut().zip(LobbySeat::all()) {
        let p = lobby_player(h, seat, sim_world);
        *slot = EeScreensLobbyStartSlot { kind: p.r.kind, color: p.r.color, team: p.r.team, ready: p.r.is_ready };
    }
    let start = options::start_check(o.load_type, load_ok, o.multiplayer, &slots);
    for problem in start.problems {
        message_string(
            h,
            match problem {
                StartProblem::NeedHuman => string_ids::IDS_YOU_NEED_AT_LEAST_1_HUMAN,
                StartProblem::OnePlayerMultiplayer => string_ids::IDS_YOU_CANT_PLAY_GAME_WITH_ONLY_ONE_PLAYER,
                StartProblem::OnePlayer => string_ids::IDS_YOU_CANT_PLAY_GAME_WITH_ONLY_ONE_PLAYER_274F,
                StartProblem::SameColour => string_ids::IDS_ONE_OR_MORE_PLAYERS_HAVE_SAME,
                StartProblem::SameTeam => string_ids::IDS_ALL_PLAYERS_CANT_BE_ON_SAME,
                StartProblem::NotReady => string_ids::IDS_CANT_START_GAME_UNTIL_ALL_PLAYERS,
            },
        );
    }
    start.result
}

/// A load check's or header's problem shown: the file not found, a read error, the options' missing lines.
fn load_problem<H: LobbyHost + ?Sized>(h: &mut H, outcome: LoadOutcome) {
    match outcome {
        LoadOutcome::NotFound => message_string(h, string_ids::IDS_FILE_NAME_NOT_FOUND),
        LoadOutcome::ReadError => message_string(h, string_ids::IDS_THERE_WAS_ERROR_READING_FILE),
        LoadOutcome::Mismatch => {
            let text = h.missing_files();
            h.message(&text);
        }
        LoadOutcome::Loaded => {}
    }
}

/// `LobbyFindFile`: the load screen's Load: the picked file's header checked against the lobby's options, its
/// options and players applied; the load screen closed. The name is kept as the last when its players fit.
pub(super) fn find_file<H: LobbyHost + ?Sized>(
    h: &mut H,
    s: &RefCell<LobbyForm>,
    kind: FileKind,
    sim_world: &mut ee_sim::World,
) {
    let Some(name) = h.picked_file() else { return };
    let file = [&name[..], &h.extension(kind)].concat();
    let load_type = kind.load_type();
    let outcome = h.check_file(LobbyLoad::Lobby(load_type), &file, kind.directory().as_bytes(), sim_world);
    if outcome != LoadOutcome::Loaded {
        return load_problem(h, outcome);
    }
    h.call(LobbyCall::SetOption { option: LobbyOption::LoadType, value: load_type }, sim_world);
    h.set_map_type(&file, sim_world);
    h.call(LobbyCall::ApplySaved, sim_world);
    let fits = rebuild_players(h, s, sim_world);
    h.close_load_screen(sim_world);
    refresh(h, s, sim_world);
    if fits {
        h.set_last_name(kind, &name);
    }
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
/// by name in saved games), the others become computer, open or closed; whether the humans fit. (The fix of
/// the original's: running out of free slots stops the rebuild, which then fails.)
fn rebuild_players<H: LobbyHost + ?Sized>(h: &mut H, s: &RefCell<LobbyForm>, sim_world: &mut ee_sim::World) -> bool {
    let mut others: Vec<LobbyPlayer> = Vec::new();
    let mut humans: Vec<LobbyPlayer> = Vec::new();
    let seats: Vec<LobbySeat> = LobbySeat::all().collect();
    for &seat in seats.iter().rev() {
        let mut p = lobby_player(h, seat, sim_world);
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
            for &seat in &seats {
                let saved = h.player(LobbySource::Header, seat, sim_world);
                let human = saved.r.kind.is_person();
                if human {
                    if let Some(k) = humans.iter().position(|p| name_eq(&p.name, &saved.name)) {
                        let p = &mut humans[k];
                        p.r.kind = saved.r.kind;
                        p.r.loaded_type = saved.r.loaded_type;
                        keep_human(p, &saved);
                        let p = humans.remove(k);
                        h.put_player(&p, sim_world);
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
                h.put_player(&p, sim_world);
            }
        } else {
            let saved = h.player(LobbySource::Header, LobbySeat::HOST, sim_world);
            let mut p = humans.pop().unwrap();
            keep_human(&mut p, &saved);
            h.put_player(&p, sim_world);
            let count = h.header_players() as i32;
            for &seat in &seats[1..] {
                if i32::from(seat.raw()) < count.wrapping_sub(1) {
                    let saved = h.player(LobbySource::Header, seat, sim_world);
                    if saved.r.b36 {
                        let Some(mut p) = others.pop() else {
                            out_of_slots = true;
                            break;
                        };
                        take_saved(&mut p, &saved, PlayerKind::Computer, true);
                        h.put_player(&p, sim_world);
                    } else if let Some(mut p) = humans.pop() {
                        keep_human(&mut p, &saved);
                        h.put_player(&p, sim_world);
                    } else {
                        let Some(mut p) = others.pop() else {
                            out_of_slots = true;
                            break;
                        };
                        take_saved(&mut p, &saved, PlayerKind::Open, false);
                        h.put_player(&p, sim_world);
                    }
                } else {
                    let Some(mut p) = others.pop() else {
                        out_of_slots = true;
                        break;
                    };
                    p.r.kind = PlayerKind::Closed;
                    p.r.loaded_type = PlayerKind::Closed as i32;
                    p.r.b36 = false;
                    h.put_player(&p, sim_world);
                }
            }
        }
    }
    let fits = humans.is_empty() && !out_of_slots;
    if fits {
        for seat in seats {
            h.call(LobbyCall::FullPlayer(seat), sim_world);
            update_player(h, s, seat, None, sim_world);
        }
    }
    fits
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
        for seat in LobbySeat::all() {
            let p = lobby_player(h, seat, sim_world);
            if p.r.color == colour && p.r.kind == PlayerKind::Human {
                count += 1;
            }
        }
    }
    count <= 1
}
