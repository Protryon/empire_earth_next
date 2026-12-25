//! What the computer players' trace lines count between two of them: the units lost, the income and the TEST ONLY
//! spending, the profile, the losses' incidents and the time of the next sim hash line. The game plays the same
//! whatever is here. `next_trace` makes the lines.

use super::next_state::{isqrt, near};
use crate::game_ids::ResourceType;
use crate::ids::{ClassId, PlayerId};
use std::collections::BTreeMap;

pub(super) const RAID_RADIUS: i32 = 10;

/// Positions are physical presence, independent of the soldier's assigned mission.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Defenders {
    pub(super) nearby: i32,
    closest: Option<(i64, u32, ClassId)>,
}

impl Defenders {
    pub(super) fn include(&mut self, squared: i64, id: u32, class: ClassId) {
        if squared <= i64::from(RAID_RADIUS).pow(2) {
            self.nearby += 1;
        }
        // Resolve ties before rounding to whole tiles and without relying on list order.
        let key = (squared, id, class);
        if self.closest.is_none_or(|old| key < old) {
            self.closest = Some(key);
        }
    }

    pub(super) fn distance(self) -> i32 {
        self.closest.map_or(-1, |(d, ..)| isqrt(d))
    }

    pub(super) fn label(self, name: impl FnOnce(ClassId) -> String) -> String {
        match self.closest {
            Some((d, id, class)) => format!("{}:{}:{id}", isqrt(d), name(class)),
            None => "-1:-:0".to_owned(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct LossHit {
    pub(super) first: i32,
    pub(super) last: i32,
    pub(super) what: i32,
    pub(super) incident: i32,
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Incident {
    pub(super) id: i32,
    pub(super) x: i32,
    pub(super) y: i32,
    pub(super) distance: i32,
    pub(super) start: i32,
    pub(super) last: i32,
    pub(super) hits: i32,
    pub(super) lost: i32,
    pub(super) foes: i32,
    pub(super) foe_strength: i32,
    pub(super) attacker: i32,
    pub(super) guard0: i32,
    pub(super) own0: i32,
    pub(super) tower0: i32,
    pub(super) guard_at: Option<i32>,
}

impl Incident {
    pub(super) fn waiting(&self, now: i32) -> bool {
        self.guard_at.is_none() && now - self.last <= 30_000
    }

    pub(super) fn observe(&mut self, now: i32, soldiers: &[[i32; 2]]) {
        if self.waiting(now) && soldiers.iter().any(|&[x, y]| near(x, y, self.x, self.y, RAID_RADIUS)) {
            self.guard_at = Some(now);
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct Losses {
    pub(super) hits: BTreeMap<i32, LossHit>,
    pub(super) incidents: Vec<Incident>,
    pub(super) next_id: i32,
    pub(super) time: i32,
}

/// Measurements accumulated between successive trace lines for a single player.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Counters {
    pub(super) next_stats: u32,
    pub(super) next_profile: u32,
    pub(super) profile_sum: i64,
    pub(super) profile_max: i64,
    pub(super) profile_count: u32,
    /// since the last stats line: citizens, buildings, other units
    pub(super) lost: [i32; 3],
    /// citizens lost by distance from the town centre: <15, 15-30, more tiles
    pub(super) lost_near: [i32; 3],
    /// citizens lost by their last attacker: a player's unit, a wild one (player 0), none
    pub(super) lost_by: [i32; 3],
    pub(super) income: [i32; ResourceType::IRON.index() + 1],
    /// By [`Purchase`].
    pub(super) spend: [[i32; 5]; Purchase::ALL.len()],
}

#[derive(Debug)]
pub(crate) struct Stats {
    pub(super) players: Box<[Counters]>,
    pub(super) losses: Vec<Losses>,
    pub(super) next_hash: u32,
}

impl Default for Stats {
    fn default() -> Self {
        Self {
            players: vec![Counters::default(); PlayerId::MAX_SLOTS].into_boxed_slice(),
            losses: Vec::new(),
            next_hash: 0,
        }
    }
}

impl Stats {
    fn reset(&mut self) {
        self.players.fill(Counters::default());
        self.losses.clear();
        self.next_hash = 0;
    }

    pub(super) fn hash_due(&mut self, time: u32) -> bool {
        if self.next_hash > time.wrapping_add(10000) {
            self.next_hash = 0;
        }
        if time < self.next_hash {
            return false;
        }
        self.next_hash = time.wrapping_add(10000);
        true
    }
}

/// Borrow the current game's counters for local arithmetic only. A nested call
/// would find them borrowed.
pub(super) fn with_stats<R>(world: &crate::World, f: impl FnOnce(&mut Stats) -> R) -> R {
    f(&mut world.ai_traces.stats.borrow_mut())
}

/// `EECPNewGame` (EEWorld::StartGame, before its players are made): the computer players' per-game statics cleared as
/// at the process's start, so a game plays and traces the same after another game in the process (EE-SIM --games) as
/// alone: the trace's counters and next sim hash time and the loss incidents (`EECPNextArmyNewGame`)
pub fn ai_new_game(world: &mut crate::World) {
    with_stats(world, Stats::reset);
}

pub(super) fn with_losses<R>(world: &crate::World, id: PlayerId, now: i32, f: impl FnOnce(&mut Losses) -> R) -> R {
    with_stats(world, |stats| {
        let all = &mut stats.losses;
        if all.is_empty() {
            all.resize_with(PlayerId::MAX_SLOTS, Losses::default);
        }
        let l = &mut all[id.index()];
        if now < l.time {
            // a new game in the same process
            l.hits.clear();
            l.incidents.clear();
            l.next_id = 0;
        }
        l.time = now;
        f(l)
    })
}

pub(super) fn counters<R>(world: &crate::World, id: PlayerId, f: impl FnOnce(&mut Counters) -> R) -> R {
    with_stats(world, |stats| f(&mut stats.players[id.index()]))
}

/// `EECPTraceIncome`: a resource amount the player got (EEComputerPlayer::AddResource), for the next income line.
pub(crate) fn trace_income(world: &crate::World, player: PlayerId, resource: ResourceType, amount: i32) {
    if (ResourceType::NONE..=ResourceType::IRON).contains(&resource) && amount > 0 {
        counters(world, player, |c| {
            c.income[resource.index()] = c.income[resource.index()].wrapping_add(amount);
        });
    }
}

/// `EECPTraceSpend`'s count (TEST ONLY, EE_AI_EXP spending; the caller tests the trace and the experiment).
/// What a payment buys, in the order of the trace's line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Purchase {
    Citizen,
    Soldier,
    Building,
    Technology,
    Epoch,
    Boat,
    Improvement,
    Other,
}

impl Purchase {
    pub(super) const ALL: [Self; 8] = [
        Self::Citizen,
        Self::Soldier,
        Self::Building,
        Self::Technology,
        Self::Epoch,
        Self::Boat,
        Self::Improvement,
        Self::Other,
    ];

    /// The trace's word.
    pub(super) const fn word(self) -> &'static str {
        match self {
            Self::Citizen => "citizens",
            Self::Soldier => "soldiers",
            Self::Building => "buildings",
            Self::Technology => "techs",
            Self::Epoch => "epochs",
            Self::Boat => "boats",
            Self::Improvement => "improve",
            Self::Other => "other",
        }
    }
}

pub(crate) fn trace_spend(world: &crate::World, player: PlayerId, bought: Purchase, cost: &[i32; 5]) {
    counters(world, player, |c| {
        for (s, &v) in c.spend[bought as usize].iter_mut().zip(cost) {
            *s = s.wrapping_add(v);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearest_soldier_keeps_identity_and_counts_only_exact_coverage() {
        let mut defense = Defenders::default();
        assert_eq!(defense.distance(), -1);
        assert_eq!(defense.label(|_| unreachable!()), "-1:-:0");
        defense.include(101, 1, ClassId::new(11));
        assert_eq!((defense.nearby, defense.distance()), (0, 10));
        defense.include(100, 9, ClassId::new(12));
        defense.include(100, 7, ClassId::new(13));
        defense.include(100, 8, ClassId::new(14));
        assert_eq!(defense.nearby, 3);
        assert_eq!(defense.label(|class| class.raw().to_string()), "10:13:7");
    }

    #[test]
    fn first_observed_help_uses_original_site_and_active_window() {
        let mut incident = Incident { start: 100, last: 800, x: 50, y: 20, ..Incident::default() };
        incident.observe(1200, &[[60, 21], [61, 20]]);
        assert_eq!(incident.guard_at, None);
        let mut expired = incident;
        expired.observe(30801, &[[50, 20]]);
        assert_eq!(expired.guard_at, None);
        incident.observe(2000, &[[70, 0], [56, 28]]);
        incident.observe(3000, &[[50, 20]]);
        assert_eq!(incident.guard_at, Some(2000));
        let mut present = Incident { guard_at: Some(100), ..incident };
        present.observe(1100, &[[50, 20]]);
        assert_eq!(present.guard_at, Some(present.start));
    }

    #[test]
    fn new_game_clears_the_per_game_statics() {
        let mut world = crate::World::new();
        let seat = PlayerId::new(5).unwrap();
        trace_spend(&world, seat, Purchase::Improvement, &[0, 0, 175, 0, 0]);
        counters(&world, seat, |c| {
            assert_eq!(c.spend[Purchase::Improvement as usize], [0, 0, 175, 0, 0]);
            c.lost[0] = 3;
            c.income[2] = 7;
            c.next_stats = 30000;
            c.profile_sum = 99;
        });
        with_stats(&world, |s| s.next_hash = 20000);
        with_losses(&world, seat, 1000, |l| {
            l.next_id = 4;
            l.incidents.push(Incident::default());
            l.hits.insert(1, LossHit::default());
        });
        ai_new_game(&mut world);
        counters(&world, seat, |c| {
            assert_eq!(c.spend, [[0; 5]; 8]);
            assert_eq!((c.lost, c.income[2], c.next_stats, c.profile_sum), ([0; 3], 0, 0, 0));
        });
        assert_eq!(with_stats(&world, |s| s.next_hash), 0);
        // a later time than before: the "new game" heuristic does not fire, the reset alone cleared them
        with_losses(&world, seat, 2000, |l| {
            assert_eq!((l.next_id, l.incidents.len(), l.hits.len()), (0, 0, 0));
        });
    }
}
