//! StartAttack books a player before a group can clear its actor. Ending
//! an actorless order cannot reverse that charge. Rebinding the current
//! targets only reconstructs part of the counter consulted by the AI.
use super::{attacks::Attack, PlayerId, SavedUnitId, UnitArchive, World};
use ee_base::fs::{FsFile, FsWrite, MemoryBuffer};
use std::collections::BTreeMap;

pub(super) const TAG: u32 = u32::from_le_bytes(*b"EUPA");

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct History(BTreeMap<PlayerId, i32>);

type Orders = BTreeMap<PlayerId, i32>;

fn live(attacks: impl Iterator<Item = (SavedUnitId, Attack)>) -> Result<Orders, &'static str> {
    let mut counts = Orders::new();
    for (owner, attack) in attacks {
        let count = counts.entry(owner.player().ok_or("missing attack player")?).or_default();
        *count = count.checked_add(i32::from(attack.player_counted)).ok_or("attack count overflow")?;
    }
    Ok(counts)
}

impl History {
    pub(super) fn capture(
        world: &World,
        attacks: impl Iterator<Item = (SavedUnitId, Attack)>,
        turn: bool,
    ) -> Result<Self, &'static str> {
        let mut counts = live(attacks)?;
        let mut prior = Self::default();
        for (id, player) in world.players() {
            let active = counts.remove(&id);
            if active.is_none() && !turn {
                continue;
            }
            let actual = player.fields.num_attacks;
            let active = active.unwrap_or_default();
            if actual < active || (!turn && actual != active) {
                return Err("incorrect player attack count");
            }
            if actual > active {
                prior.0.insert(id, actual - active);
            }
        }
        if !counts.is_empty() {
            return Err("missing attack player");
        }
        Ok(prior)
    }

    pub(super) fn seats(&self) -> impl Iterator<Item = PlayerId> + '_ {
        self.0.keys().copied()
    }

    pub(super) fn validate(&self, archive: &UnitArchive) -> Result<(), &'static str> {
        if self.0.is_empty() {
            return Ok(());
        }
        if archive.player.is_some() {
            return Err("attack history needs all seats");
        }
        let counts = live(archive.queued.attacks().chain(archive.selections.attacks()))?;
        for (id, n) in &self.0 {
            n.checked_add(counts.get(id).copied().unwrap_or(0)).ok_or("attack count overflow")?;
        }
        Ok(())
    }

    pub(super) fn check_empty(&self, world: &World) -> Result<(), &'static str> {
        if self.seats().any(|id| world.player(id).is_none_or(|p| p.fields.num_attacks != 0)) {
            return Err("unexpected player attacks");
        }
        Ok(())
    }

    pub(super) fn install(&self, world: &mut World) {
        for (&id, &n) in &self.0 {
            world.player_mut(id).expect("validated attack history").fields.num_attacks = n;
        }
    }

    pub(super) fn header(&self, f: &mut MemoryBuffer) -> Result<(), &'static str> {
        if !self.0.is_empty() {
            f.write_u32(TAG).map_err(|_| "cannot write attack history header")?;
        }
        Ok(())
    }

    pub(super) fn write(&self, f: &mut MemoryBuffer) -> Result<(), &'static str> {
        if !self.0.is_empty() {
            f.write_u8(self.0.len() as u8).map_err(|_| "cannot write attack history count")?;
            for (id, n) in &self.0 {
                f.write_u8(id.raw()).and_then(|_| f.write_i32(*n)).map_err(|_| "cannot write attack history")?;
            }
        }
        Ok(())
    }

    pub(super) fn read(f: &mut MemoryBuffer) -> Result<Self, &'static str> {
        let mut history = Self::default();
        let count = f.read_u8().map_err(|_| "missing attack history")?;
        if !(1..=PlayerId::MAX_SLOTS).contains(&usize::from(count)) {
            return Err("invalid attack history length");
        }
        for _ in 0..count {
            let id = PlayerId::new(f.read_u8().map_err(|_| "missing attack history seat")?)
                .ok_or("invalid attack history seat")?;
            let n = f.read_i32().map_err(|_| "missing attack history count")?;
            if n <= 0 || history.0.last_key_value().is_some_and(|(&prev, _)| prev >= id) {
                return Err("invalid attack history");
            }
            history.0.insert(id, n);
        }
        Ok(history)
    }
}

#[cfg(test)]
mod tests {
    use super::super::MatchUnits;
    use super::*;

    fn seat() -> PlayerId {
        PlayerId::new(2).unwrap()
    }
    fn roster(count: i32) -> World {
        let mut world = World::new();
        let mut p = Box::new(crate::world::Player::new());
        p.rts.player_id = seat();
        p.fields.num_attacks = count;
        world.set_player(seat(), p);
        world
    }

    #[test]
    fn a_turn_preserves_past_attacks_when_the_last_order_has_gone() {
        let source = roster(15);
        let saved = UnitArchive::capture_for_match(&source, MatchUnits::All, [], [], [], None).unwrap().unwrap();
        let bytes = saved.encode().unwrap();
        assert!(bytes.starts_with(b"EUPA"));
        let arch = UnitArchive::decode(&bytes).unwrap();
        assert!(arch.check_roster([]).is_err());
        let mut occupied = roster(1);
        assert!(arch.install(&mut occupied).is_err());
        assert_eq!(occupied.player(seat()).unwrap().fields.num_attacks, 1);
        let mut target = roster(0);
        arch.install(&mut target).unwrap();
        arch.restore(&mut target).unwrap();
        assert_eq!(target.player(seat()).unwrap().fields.num_attacks, 15);
        assert_eq!(arch.recapture_before_turn(&target, Vec::new(), []).unwrap().encode().unwrap(), bytes);
        for n in 1..=6 {
            assert!(UnitArchive::decode(&bytes[..bytes.len() - n]).is_err());
        }
        let mut bad = bytes.clone();
        let tail = bad.len() - 6;
        bad[tail + 1] = PlayerId::MAX_SLOTS as u8;
        assert!(UnitArchive::decode(&bad).is_err());
        for bad_count in [0i32, -1] {
            let mut bad = bytes.clone();
            bad[tail + 2..].copy_from_slice(&bad_count.to_le_bytes());
            assert!(UnitArchive::decode(&bad).is_err());
        }
    }

    #[test]
    fn current_attacks_are_charged_once_and_only_whole_turns_keep_history() {
        let owner = SavedUnitId::from_parts(seat(), 1);
        let attack = Attack {
            target: SavedUnitId::new(55),
            tile: [0; 2],
            location: [0; 3],
            sidestep: 0,
            convert: false,
            player_counted: true,
            nonhuman: true,
            projectile: false,
        };
        let live = || std::iter::once((owner, attack));
        assert!(History::capture(&roster(0), live(), true).is_err());
        assert!(History::capture(&roster(2), live(), false).is_err());
        assert!(History::capture(&roster(1), live(), false).unwrap().0.is_empty());
        let prior = History::capture(&roster(16), live(), true).unwrap();
        assert_eq!(prior.0[&seat()], 15);
    }
}
