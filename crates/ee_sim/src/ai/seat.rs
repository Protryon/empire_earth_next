//! The seat choice (`EECPEngine.cpp`; ee/EECPEngine.h): the lobby's choices (0 classic, 1 random, 2 + k the
//! manifest's entry k), a choice by name, EE_AI_ENGINE's list (TEST ONLY) and the resolve of random at the game's
//! start from the game's seed and the slot (32-bit arithmetic: the same on every peer and system).

use crate::ids::PlayerId;

/// What plays a computer seat, as the lobby offers it and the game options keep it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum ComputerEngine {
    /// The manifest's AI marked "classic".
    #[default]
    Classic,
    /// One of those the manifest lets Random pick, chosen when the game starts.
    Random,
    /// The manifest's entry with this index.
    Listed(u32),
}

impl ComputerEngine {
    /// The engine that the options, a message or a control mean by `number`.
    pub const fn from_number(number: u32) -> Self {
        match number {
            0 => Self::Classic,
            1 => Self::Random,
            _ => Self::Listed(number - 2),
        }
    }

    pub const fn number(self) -> u32 {
        match self {
            Self::Classic => 0,
            Self::Random => 1,
            Self::Listed(entry) => entry + 2,
        }
    }

    /// `EECPEngineChoiceCount`: how many engines there are with a manifest of `entries`.
    pub const fn count(entries: usize) -> u32 {
        Self::Listed(entries as u32).number()
    }

    /// The engine of a number from outside; Classic for one that a list of `count` engines does not have.
    pub fn among(number: u32, count: u32) -> Self {
        if number < count {
            Self::from_number(number)
        } else {
            Self::Classic
        }
    }
}

/// `EECPChoiceByName`: classic, random, next (the first AI, if there is one) or an id of `ids`.
pub fn choice_by_name(name: &[u8], ids: &[&[u8]]) -> Option<ComputerEngine> {
    let entry = match name {
        b"classic" => return Some(ComputerEngine::Classic),
        b"random" => return Some(ComputerEngine::Random),
        b"next" => (!ids.is_empty()).then_some(0),
        _ => ids.iter().position(|id| *id == name),
    };
    entry.map(|entry| ComputerEngine::Listed(entry as u32))
}

/// EE_AI_ENGINE's value as `EECPEngineOverrides` reads it: comma-separated names in turn -> the choices, and the names
/// that are none (each logged as "EE_AI_ENGINE: unknown engine '<name>' ignored").
pub fn overrides(value: &[u8], ids: &[&[u8]]) -> (Vec<ComputerEngine>, Vec<Vec<u8>>) {
    let mut choices = Vec::new();
    let mut unknown = Vec::new();
    if value.is_empty() {
        return (choices, unknown);
    }
    for name in value.split(|&c| c == b',') {
        match choice_by_name(name, ids) {
            Some(choice) => choices.push(choice),
            None => unknown.push(name.to_vec()),
        }
    }
    (choices, unknown)
}

/// `EECPEngineResolve`: the choice a computer player of lobby slot `slot` plays with. `overrides` (EE_AI_ENGINE's,
/// empty: none) replaces the lobby's choice by player id from player 1; random picks uniformly among classic and the
/// AIs whose `random` flag is set, from a hash of the seed and the slot; a choice that names no AI is classic.
/// `random[k]` is entry k's flag (`random.len()` the manifest's size).
pub fn resolve(
    choice: ComputerEngine,
    seed: u64,
    slot: u64,
    player: PlayerId,
    overrides: &[ComputerEngine],
    random: &[bool],
) -> ComputerEngine {
    let mut choice = choice;
    if !overrides.is_empty() {
        choice = overrides[player.index().saturating_sub(1) % overrides.len()];
    }
    match choice {
        ComputerEngine::Random => {
            let mut pool = vec![ComputerEngine::Classic];
            pool.extend((0..).zip(random).filter(|(_, &picks)| picks).map(|(k, _)| ComputerEngine::Listed(k)));
            let mut h = (seed as u32).wrapping_mul(2654435761) ^ (slot as u32).wrapping_add(1).wrapping_mul(0x9e3779b9);
            h ^= h >> 15;
            h = h.wrapping_mul(0x2c1b3c6d);
            h ^= h >> 12;
            pool[((h >> 7) % pool.len() as u32) as usize]
        }
        ComputerEngine::Listed(entry) if (entry as usize) < random.len() => choice,
        _ => ComputerEngine::Classic,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLASSIC: ComputerEngine = ComputerEngine::Classic;
    const RANDOM: ComputerEngine = ComputerEngine::Random;
    const LISTED: fn(u32) -> ComputerEngine = ComputerEngine::Listed;
    const IDS: [&[u8]; 3] = [b"boom", b"rush", b"classic_lua"];

    #[test]
    fn names() {
        assert_eq!(choice_by_name(b"classic", &IDS), Some(CLASSIC));
        assert_eq!(choice_by_name(b"random", &IDS), Some(RANDOM));
        assert_eq!(choice_by_name(b"next", &IDS), Some(LISTED(0)));
        assert_eq!(choice_by_name(b"next", &[]), None);
        assert_eq!(choice_by_name(b"classic_lua", &IDS), Some(LISTED(2)));
        assert_eq!(choice_by_name(b"", &IDS), None);
        let (c, u) = overrides(b"rush,,x,random", &IDS);
        assert_eq!(c, vec![LISTED(1), RANDOM]);
        assert_eq!(u, vec![b"".to_vec(), b"x".to_vec()]);
        assert_eq!(overrides(b"", &IDS), (vec![], vec![]));
    }

    #[test]
    fn resolve_picks() {
        let random = [true, false, false];
        assert_eq!(resolve(LISTED(1), 1, 0, PlayerId::new(2).unwrap(), &[], &random), LISTED(1));
        assert_eq!(resolve(LISTED(7), 1, 0, PlayerId::new(2).unwrap(), &[], &random), CLASSIC);
        assert_eq!(resolve(CLASSIC, 1, 0, PlayerId::new(2).unwrap(), &[LISTED(2), LISTED(1)], &random), LISTED(1));
        assert_eq!(resolve(CLASSIC, 1, 0, PlayerId::new(1).unwrap(), &[LISTED(2), LISTED(1)], &random), LISTED(2));
        // random: only classic and boom; both come up over the slots
        let picks: Vec<_> =
            (0..16).map(|s| resolve(RANDOM, 12345, s, PlayerId::new(2).unwrap(), &[], &random)).collect();
        assert!(picks.iter().all(|&p| p == CLASSIC || p == LISTED(0)));
        assert!(picks.contains(&CLASSIC) && picks.contains(&LISTED(0)));
        assert!((0..16).all(|s| resolve(RANDOM, 7, s, PlayerId::new(2).unwrap(), &[], &[]) == CLASSIC));
    }

    #[test]
    fn numbers() {
        for number in [0, 1, 2, 3, 9, u32::MAX] {
            assert_eq!(ComputerEngine::from_number(number).number(), number);
        }
        assert_eq!((ComputerEngine::from_number(4), ComputerEngine::count(3)), (LISTED(2), 5));
        assert_eq!((ComputerEngine::among(4, 5), ComputerEngine::among(5, 5)), (LISTED(2), CLASSIC));
    }
}
