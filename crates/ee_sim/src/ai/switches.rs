//! The computer players' TEST ONLY switches (EECPTrace.cpp's EECPTraceInit before; lane A, round 2): the
//! environment's per-player lists, read once and taken in turn by player id (player 1 the first entry):
//!
//! - `EE_AI_PERSONALITY`: "a,b,...": personalities by their rules id (unknown ids are left out, with a line);
//! - `EE_AI_DEMAND`: "1/0/...": overrides economy.demand_split;
//! - `EE_AI_CHEATS`: "a,b" (one set for every player) or "set/set/...": the cheats it lets through ("all", "none");
//! - `EE_AI_EXP`: the named experiments, "a,b" or "set/set/..." ("a+b" joins too).
//!
//! The values stay as the C++ kept them; the C++'s accessors (EECPExperiment, EECPPersonality, EECPCheats,
//! EECPDemandSplitOn) ask here.

use crate::ids::PlayerId;
use std::ffi::{CStr, CString};

/// What a difficulty lets a computer player do that a human may not (`ai_cheats` of gameoptions.yaml).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AiCheats(i32);

impl AiCheats {
    pub const NONE: Self = Self(0);
    /// It pays less.
    pub const COST: Self = Self(1);
    /// It knows the whole map from the start.
    pub const REVEAL: Self = Self(2);
    /// Its epochs are free.
    pub const EPOCHS: Self = Self(4);
    /// It starts with more resources.
    pub const EXTRA: Self = Self(8);
    /// Its population limit follows the humans' populations.
    pub const POPULATION_BAND: Self = Self(16);
    /// Its epochs come sooner when it is behind, and later when it is ahead of every human.
    pub const CATCH_UP: Self = Self(32);
    /// Its obsolete units go when no human sees them.
    pub const RETIRE: Self = Self(64);
    pub const ALL: Self = Self(127);

    /// Each by its name in the rules, in their bits' order.
    const NAMED: [(&str, Self); 7] = [
        ("cost", Self::COST),
        ("reveal", Self::REVEAL),
        ("epochs", Self::EPOCHS),
        ("extra", Self::EXTRA),
        ("popband", Self::POPULATION_BAND),
        ("catchup", Self::CATCH_UP),
        ("retire", Self::RETIRE),
    ];

    /// The number of the rules document; what is no cheat is left out.
    pub const fn from_bits(bits: i32) -> Self {
        Self(bits & Self::ALL.0)
    }

    /// Whether one of `any` is on.
    pub const fn has(self, any: Self) -> bool {
        self.0 & any.0 != 0
    }

    /// Those that `other` has as well.
    pub const fn within(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    fn of_name(name: &str) -> Option<Self> {
        Self::NAMED.iter().find(|(own, _)| *own == name).map(|&(_, cheat)| cheat)
    }

    /// "cost,reveal,..." or "none".
    pub fn names(self) -> String {
        let names: Vec<&str> =
            Self::NAMED.iter().filter(|&&(_, cheat)| self.has(cheat)).map(|&(name, _)| name).collect();
        if names.is_empty() {
            "none".to_string()
        } else {
            names.join(",")
        }
    }
}

/// The parsed lists.
#[derive(Debug, Default, PartialEq)]
pub struct Switches {
    /// personalities' positions in the rules
    pub personalities: Vec<i32>,
    pub demand: Vec<bool>,
    pub cheats: Vec<AiCheats>,
    /// each player's set as ",a,b,"
    pub experiments: Vec<CString>,
}

/// The pieces of `list` between `sep`s (an empty list is one empty piece, as the C++'s loop took it)
fn pieces(list: &str, sep: char) -> impl Iterator<Item = &str> {
    list.split(sep)
}

/// The lists from the environment's values (None or "": not set); `find` gives a personality's position (-1:
/// unknown), `warn` takes a line for an unknown name
pub fn parse(
    personality: Option<&str>,
    demand: Option<&str>,
    cheats: Option<&str>,
    experiments: Option<&str>,
    find: &mut dyn FnMut(&str) -> i32,
    warn: &mut dyn FnMut(String),
) -> Switches {
    let mut s = Switches::default();
    if let Some(list) = personality.filter(|v| !v.is_empty()) {
        for name in pieces(list, ',') {
            let k = find(name);
            if k >= 0 {
                s.personalities.push(k);
            } else {
                warn(format!("EE-AI EE_AI_PERSONALITY: unknown personality '{name}' ignored\n"));
            }
        }
    }
    if let Some(list) = demand.filter(|v| !v.is_empty()) {
        s.demand = pieces(list, '/').map(|v| !v.is_empty() && v != "0").collect();
    }
    if let Some(sets) = cheats.filter(|v| !v.is_empty()) {
        for set in pieces(sets, '/') {
            let mut on = AiCheats::NONE;
            for name in pieces(set, ',') {
                match name {
                    "all" => on = AiCheats::ALL,
                    "none" | "" => {}
                    _ => match AiCheats::of_name(name) {
                        Some(cheat) => on = on.with(cheat),
                        None => warn(format!("EE-AI EE_AI_CHEATS: unknown cheat '{name}' ignored\n")),
                    },
                }
            }
            s.cheats.push(on);
        }
    }
    if let Some(sets) = experiments.filter(|v| !v.is_empty()) {
        for set in pieces(sets, '/') {
            let joined = format!(",{},", set.replace('+', ","));
            s.experiments.push(CString::new(joined).unwrap_or_default());
        }
    }
    s
}

/// A player's entry of a list: player 1 has the first, and so has nature.
pub fn pick<T>(list: &[T], id: PlayerId) -> Option<&T> {
    list.get(id.index().saturating_sub(1).checked_rem(list.len())?)
}

/// Whether the player's experiments name `name`
pub fn experiment(s: &Switches, id: PlayerId, name: &str) -> bool {
    pick(&s.experiments, id).is_some_and(|set| set.to_str().is_ok_and(|t| t.contains(&format!(",{name},"))))
}

impl Switches {
    /// The seat's set as ",a,b," or "-" for no experiments.
    pub fn experiment_names(&self, id: PlayerId) -> &CStr {
        match pick(&self.experiments, id) {
            Some(set) if set.as_bytes().len() > 2 => set.as_c_str(),
            _ => c"-",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seat(number: u8) -> PlayerId {
        PlayerId::new(number).unwrap()
    }

    fn run(p: Option<&str>, d: Option<&str>, c: Option<&str>, e: Option<&str>) -> (Switches, Vec<String>) {
        let mut warned = Vec::new();
        let mut find = |n: &str| match n {
            "classic" => 0,
            "tall" => 2,
            _ => -1,
        };
        let s = parse(p, d, c, e, &mut find, &mut |l| warned.push(l));
        (s, warned)
    }

    #[test]
    fn unset_and_empty() {
        let (s, w) = run(None, Some(""), None, Some(""));
        assert_eq!(s, Switches::default());
        assert!(w.is_empty());
        assert_eq!(pick(&s.cheats, seat(3)), None);
        assert!(!experiment(&s, seat(1), "x"));
    }

    #[test]
    fn personalities_in_turn() {
        let (s, w) = run(Some("tall,nope,classic"), None, None, None);
        assert_eq!(s.personalities, vec![2, 0]);
        assert_eq!(w, vec!["EE-AI EE_AI_PERSONALITY: unknown personality 'nope' ignored\n".to_string()]);
        assert_eq!(
            (pick(&s.personalities, seat(1)), pick(&s.personalities, seat(2)), pick(&s.personalities, seat(3))),
            (Some(&2), Some(&0), Some(&2))
        );
        assert_eq!(pick(&s.personalities, seat(0)), Some(&2)); // player 0 takes the first
                                                               // a trailing comma is an empty, unknown name
        let (s, w) = run(Some("classic,"), None, None, None);
        assert_eq!((s.personalities.len(), w.len()), (1, 1));
    }

    #[test]
    fn demand_and_cheats() {
        let (s, _) = run(None, Some("1/0//2"), None, None);
        assert_eq!(s.demand, vec![true, false, false, true]);
        let (s, w) = run(None, None, Some("cost,reveal/none/all/bogus,retire/"), None);
        assert_eq!(s.cheats, [3, 0, 127, 64, 0].map(AiCheats::from_bits));
        assert_eq!(w, vec!["EE-AI EE_AI_CHEATS: unknown cheat 'bogus' ignored\n".to_string()]);
    }

    /// `ai_cheats` in the rules document is their number.
    #[test]
    fn the_cheats_keep_their_bits_and_names() {
        for (bit, (name, cheat)) in AiCheats::NAMED.into_iter().enumerate() {
            assert_eq!(cheat, AiCheats::from_bits(1 << bit));
            assert_eq!((AiCheats::of_name(name), cheat.names().as_str()), (Some(cheat), name));
        }
        assert_eq!((AiCheats::from_bits(127), AiCheats::from_bits(128)), (AiCheats::ALL, AiCheats::NONE));
        assert_eq!(AiCheats::NONE.names(), "none");
        assert_eq!(AiCheats::from_bits(1 | 4 | 64).names(), "cost,epochs,retire");
    }

    #[test]
    fn experiments() {
        let (s, _) = run(None, None, None, Some("a+b/-/c"));
        assert_eq!(s.experiments[0].to_str().unwrap(), ",a,b,");
        assert!(experiment(&s, seat(1), "a") && experiment(&s, seat(1), "b") && !experiment(&s, seat(1), "c"));
        assert!(!experiment(&s, seat(2), "-x") && experiment(&s, seat(2), "-"));
        assert!(experiment(&s, seat(3), "c") && experiment(&s, seat(4), "a"));
        assert_eq!(s.experiments[1].to_str().unwrap(), ",-,");
    }
}
