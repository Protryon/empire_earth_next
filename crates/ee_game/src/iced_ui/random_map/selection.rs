//! The player-facing form and its underlying game choices. A worker receives
//! indices into the same choices as Iced. No localized text identifies a rule.
use super::{PlayerKind, Snapshot, OPTION_CHECKS, OPTION_COMBOS, VISIBLE_SLOTS};
use crate::lobby::{
    setup::{Choice, Flag},
    start::{start_check, EeScreensLobbyStartSlot, StartProblem},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub struct Defaults {
    pub snapshot: Snapshot,
    pub engines: Vec<Option<String>>,
    pub speeds: Vec<f32>,
    pub colors: [[u8; 3]; 16],
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Player {
    pub line: u32,
    pub team: u32,
    pub citizens: u32,
    pub engine: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Selection {
    pub players: [Player; VISIBLE_SLOTS],
    pub name: String,
    pub color: u32,
    pub choices: [u32; OPTION_COMBOS.len()],
    pub checks: [bool; OPTION_CHECKS.len()],
}

impl Selection {
    pub fn option(&self, choice: Choice) -> u32 {
        self.choices[super::option_place(choice).expect("game option")]
    }

    pub fn checked(&self, flag: Flag) -> bool {
        self.checks[OPTION_CHECKS.iter().position(|s| s.flag == flag).expect("setup flag")]
    }
}

impl Snapshot {
    pub fn check_start(&self) -> Result<(), StartProblem> {
        let mut seats = [EeScreensLobbyStartSlot { kind: PlayerKind::Closed, ..Default::default() }; 16];
        for (seat, p) in seats.iter_mut().zip(&self.slots) {
            *seat = EeScreensLobbyStartSlot { kind: p.kind, team: p.team as u32, ready: true, color: 0 };
        }
        match start_check(0, true, false, &seats).problems.first() {
            Some(reason) => Err(*reason),
            None => Ok(()),
        }
    }

    pub fn selection(&self, color: u32) -> Selection {
        Selection {
            players: std::array::from_fn(|i| {
                let p = &self.slots[i];
                Player {
                    line: p.type_selected as u32,
                    team: p.team as u32,
                    citizens: p.citizens as u32 + 1,
                    engine: p.engine as u32,
                }
            }),
            name: self.slots[0].name.clone(),
            color,
            choices: std::array::from_fn(|i| self.combos[i].selected as u32),
            checks: std::array::from_fn(|i| self.checks[i].checked),
        }
    }
}

impl Defaults {
    /// Reject malformed metadata before it reaches the form or the game.
    pub fn validate(&self) -> bool {
        let view = &self.snapshot;
        view.slots.len() == VISIBLE_SLOTS
            && view.slots.iter().enumerate().all(|(i, p)| {
                p.seat.place() == i
                    && p.is_local == (i == 0)
                    && p.team < view.team_options.len()
                    && p.citizens < view.citizens_options.len()
                    && p.engine < view.engine_options.len()
            })
            && view.combos.len() == OPTION_COMBOS.len()
            && view.checks.len() == OPTION_CHECKS.len()
            && view.combos.iter().all(|c| c.selected < c.options.len())
            && self.engines.len() == view.engine_options.len()
            && view.option(Choice::Speed).is_some_and(|c| c.options.len() == self.speeds.len())
            && self.speeds.iter().all(|s| s.is_finite() && *s > 0.)
    }

    /// Apply a saved choice or room assignment through the exact same combo
    /// bounds as an interactive change. Start epoch precedes its dependent end.
    pub fn apply(&self, selection: &Selection) -> Option<Snapshot> {
        if !self.validate() || selection.name.len() > 128 || selection.name.contains(char::is_control) {
            return None;
        }
        let mut view = self.snapshot.clone();
        for spec in OPTION_COMBOS {
            view.select_line(spec.choice, selection.option(spec.choice))?;
        }
        for (check, value) in view.checks.iter_mut().zip(selection.checks) {
            check.checked = value;
        }
        for (seat, p) in super::Seat::all().zip(selection.players) {
            if seat.place() == 0 {
                view.slots[0].name.clone_from(&selection.name);
                view.slots[0].color_rgb = *self.colors.get(selection.color as usize)?;
            } else {
                view.select_line(Choice::PlayerType(seat), p.line)?;
            }
            view.select_line(Choice::Team(seat), p.team)?;
            view.select_line(Choice::Citizens(seat), p.citizens.checked_sub(1)?)?;
            view.select_line(Choice::Engine(seat), p.engine)?;
        }
        Some(view)
    }

    pub fn color(&self) -> u32 {
        let rgb = self.snapshot.slots[0].color_rgb;
        self.colors.iter().position(|color| *color == rgb).unwrap_or(0) as u32
    }

    pub fn cycle(&mut self, back: bool) {
        let next = crate::lobby::setup::next_colour(self.color(), back);
        self.snapshot.slots[0].color_rgb = self.colors[next as usize];
    }
}

impl Snapshot {
    pub fn option_text(&self, choice: Choice) -> Option<&str> {
        let c = self.option(choice)?;
        c.options.get(c.selected).map(String::as_str)
    }
}
