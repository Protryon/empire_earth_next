//! Shared rules and localized messages for starting a game from the setup form.
use ee_base::string_ids;
use ee_data::player::PlayerKind;

/// Why a game may not start: the start check's messages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartProblem {
    NeedHuman,
    OnePlayerMultiplayer,
    OnePlayer,
    SameColour,
    SameTeam,
    NotReady,
}

/// A slot as the start check reads it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScreensLobbyStartSlot {
    pub kind: PlayerKind,
    pub color: u32,
    pub team: u32,
    pub ready: bool,
}

/// The start check's outcome: whether the game may start, and its messages in order (none for a loaded game that
/// does not match: its own were shown).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EeScreensLobbyStart {
    pub result: bool,
    pub problems: Vec<StartProblem>,
}

impl EeScreensLobbyStart {
    fn fail(&mut self, problem: StartProblem) {
        self.result = false;
        self.problems.push(problem);
    }
}

/// `LobbyCheckStart` after the load: a loaded game (`load_type` not 0) passes when its file loaded and matched
/// (`load_ok`, the C++'s, with its own messages); a random map needs two players, one of them human, no two humans
/// of one colour, and not everyone on the host's team. Then every human and observer ready (multiplayer).
pub fn start_check(
    load_type: u32,
    load_ok: bool,
    multiplayer: bool,
    slots: &[EeScreensLobbyStartSlot; 16],
) -> EeScreensLobbyStart {
    let mut out = EeScreensLobbyStart { result: true, problems: Vec::new() };
    let plays = |p: &EeScreensLobbyStartSlot| matches!(p.kind, PlayerKind::Computer | PlayerKind::Human);
    if load_type != 0 {
        out.result = load_ok;
    } else {
        let (mut count, mut humans) = (0u32, 0u32);
        for p in slots.iter().filter(|p| plays(p)) {
            count += 1;
            if count > 1 && humans > 0 {
                break;
            }
            if p.kind == PlayerKind::Human {
                humans += 1;
            }
        }
        if count > 1 {
            if humans < 1 {
                out.fail(StartProblem::NeedHuman);
            }
        } else {
            out.fail(if multiplayer { StartProblem::OnePlayerMultiplayer } else { StartProblem::OnePlayer });
        }
        // a colour past the 16 (the original indexed past its table) clashes with nothing
        let mut used = [false; 16];
        for p in slots.iter().filter(|p| p.kind == PlayerKind::Human) {
            match used.get_mut(p.color as usize) {
                Some(true) => out.fail(StartProblem::SameColour),
                Some(u) => *u = true,
                None => {}
            }
        }
        if out.result {
            let team = slots[0].team;
            if team != 0 && !slots[1..].iter().any(|p| plays(p) && (p.team == 0 || p.team != team)) {
                out.fail(StartProblem::SameTeam);
            }
        }
    }
    if out.result && multiplayer && slots.iter().any(|p| p.kind.is_person() && !p.ready) {
        out.fail(StartProblem::NotReady);
    }
    out
}

impl StartProblem {
    pub fn message(self) -> u32 {
        match self {
            StartProblem::NeedHuman => string_ids::IDS_YOU_NEED_AT_LEAST_1_HUMAN,
            StartProblem::OnePlayerMultiplayer => string_ids::IDS_YOU_CANT_PLAY_GAME_WITH_ONLY_ONE_PLAYER,
            StartProblem::OnePlayer => string_ids::IDS_YOU_CANT_PLAY_GAME_WITH_ONLY_ONE_PLAYER_274F,
            StartProblem::SameColour => string_ids::IDS_ONE_OR_MORE_PLAYERS_HAVE_SAME,
            StartProblem::SameTeam => string_ids::IDS_ALL_PLAYERS_CANT_BE_ON_SAME,
            StartProblem::NotReady => string_ids::IDS_CANT_START_GAME_UNTIL_ALL_PLAYERS,
        }
    }
}
