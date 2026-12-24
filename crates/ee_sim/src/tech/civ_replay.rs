//! Resume purchased upgrades after a class reset or save load.
use super::{Charge, CivilizationEdit, PreparedUpgrade};
use crate::ids::PlayerId;
use crate::tech::civ::LEVEL_MASK;
use crate::tech::civilization::EE_TECH_CIV_DEFERRED_INDEX;
use std::ops::ControlFlow;

/// When to replay a saved list of purchases. Refresh and level 21 ignore
/// missing levels. Save repair stops at the first failed effect.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReplayKind {
    Refresh,
    Level21,
    Reapply,
    Deferred,
}

/// The list and target slot belong to the entry snapshot. The next upgrade
/// and the recipient's mutable records are bound anew after each effect.
pub struct Replay {
    kind: ReplayKind,
    player: crate::ids::PlayerHandle,
    target: PlayerId,
    remaining: Option<std::vec::IntoIter<u32>>,
    deferred: Vec<u32>,
    saved_high_ground: Option<f32>,
    #[cfg(not(test))]
    pending: Option<PreparedUpgrade>,
}

impl Replay {
    pub fn new(kind: ReplayKind, player: crate::ids::PlayerHandle) -> Self {
        Self {
            kind,
            player,
            target: PlayerId::GAIA,
            remaining: None,
            deferred: Vec::new(),
            saved_high_ground: None,
            #[cfg(not(test))]
            pending: None,
        }
    }

    /// Pause only for the game's premade-file capture. The first edit reads
    /// the list and binds its first effect. Later edits settle the previous
    /// item before looking up the next, or commit the final deferred list.
    #[cfg(not(test))]
    pub fn advance(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        sim_world: &mut crate::World,
    ) -> ControlFlow<bool, super::CivilizationFiles> {
        loop {
            let previous = self.pending.take().map(|upgrade| upgrade.apply_effects(owner, sim_world).0);
            if self.kind == ReplayKind::Level21
                && self.remaining.as_ref().is_some_and(|items| items.as_slice().is_empty())
            {
                return ControlFlow::Break(true);
            }
            let ready = owner.update_in(sim_world, |world| {
                self.prepare(CivilizationEdit::new(world, self.player.into()), previous)
            })?;
            let capture = ready.capture().cloned();
            self.pending = Some(ready);
            if let Some(files) = capture {
                return ControlFlow::Continue(files);
            }
        }
    }

    fn prepare(
        &mut self,
        mut edit: CivilizationEdit<'_>,
        previous: Option<bool>,
    ) -> ControlFlow<bool, PreparedUpgrade> {
        use std::ops::ControlFlow::{Break, Continue};
        use ReplayKind::*;
        debug_assert_eq!(Some(self.player), edit.player);
        if self.remaining.is_none() {
            let Some(player) = edit.world.player_by_handle(edit.player) else { return Break(false) };
            // The player archive stores the effective bonus. Replaying purchases
            // rebuilds class stats, but must not stack this player stat on itself.
            if self.kind == Reapply {
                self.saved_high_ground = Some(player.saved.high_ground_bonus);
            }
            let civ = &player.civilization;
            let target = if self.kind == Level21 { Some(PlayerId::GAIA) } else { player.player_id() };
            let Some(target) = target else { return Break(false) };
            self.target = target;
            let list = if self.kind == Deferred { &civ.deferred_upgrades } else { &civ.purchased_upgrades };
            self.remaining = Some(list.as_slice().to_vec().into_iter());
        } else if self.kind == Refresh {
            // Even an unknown effect completes a free purchase.
            edit.finish_purchase();
        }
        let success = previous != Some(false) || matches!(self.kind, Refresh | Level21);
        if success {
            for item in self.remaining.as_mut().unwrap() {
                let population = item & LEVEL_MASK == EE_TECH_CIV_DEFERRED_INDEX;
                match self.kind {
                    Reapply if population => self.deferred.push(item),
                    Level21 if !population => {}
                    Refresh => {
                        return match edit.purchase(item, Some(self.target), Charge::Free) {
                            Some(ready) => Continue(ready),
                            None => Break(false),
                        }
                    }
                    _ => return Continue(PreparedUpgrade::snapshot(edit.world, None, self.target, item)),
                }
            }
        }
        if let Some(player) = edit.world.player_by_handle_mut(edit.player) {
            if let Some(bonus) = self.saved_high_ground.take() {
                player.saved.high_ground_bonus = bonus;
            }
            let list = &mut player.civilization.deferred_upgrades;
            match self.kind {
                Reapply => {
                    for item in self.deferred.drain(..) {
                        list.push(item);
                    }
                }
                Deferred if success => list.clear(),
                _ => {}
            }
        }
        Break(success)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_21_targets_gaia_and_continues_past_unknown_levels() {
        use crate::tech::civ::make_upgrade as up;
        let mut world = crate::World::new();
        let mut p = Box::new(crate::world::Player::new());
        p.rts.player_id = 3;
        for item in [up(1, 1), up(2, 21), up(3, 2), up(4, 21)] {
            p.civilization.purchased_upgrades.push(item);
        }
        let player = world.register_unplaced_player(p);
        let mut replay = Replay::new(ReplayKind::Level21, player);
        for previous in [None, Some(false)] {
            let next =
                replay.prepare(CivilizationEdit::new(&mut world, player.into()), previous).continue_value().unwrap();
            assert_eq!((next.target, next.plan.index), (PlayerId::GAIA, 21));
        }
        assert_eq!(
            replay.prepare(CivilizationEdit::new(&mut world, player.into()), Some(false)).break_value(),
            Some(true)
        );
    }

    #[test]
    fn save_repair_preserves_the_archived_high_ground_bonus_even_on_failure() {
        for success in [true, false] {
            let mut world = crate::World::new();
            let mut p = Box::new(crate::world::Player::new());
            p.saved.high_ground_bonus = 0.2;
            p.civilization.purchased_upgrades.push(crate::tech::civ::make_upgrade(1, 1));
            let player = world.register_unplaced_player(p);
            let mut replay = Replay::new(ReplayKind::Reapply, player);
            assert!(replay.prepare(CivilizationEdit::new(&mut world, player.into()), None).is_continue());
            world.player_by_handle_mut(player).unwrap().saved.high_ground_bonus += 0.2;
            let result = replay.prepare(CivilizationEdit::new(&mut world, player.into()), Some(success));
            assert_eq!(result.break_value(), Some(success));
            assert_eq!(world.player_by_handle(player).unwrap().saved.high_ground_bonus, 0.2);
        }
    }

    #[test]
    fn reapply_defers_the_population_limit_and_stops_at_a_failure() {
        use crate::tech::civ::make_upgrade as up;
        let list = [up(1, 1), up(2, 0x15), up(3, 2), up(4, 0x15), up(5, 3)];
        let mut world = crate::World::new();
        let mut p = Box::new(crate::world::Player::new());
        for item in list {
            p.civilization.purchased_upgrades.push(item);
        }
        let player = world.register_unplaced_player(p);
        let mut replay = Replay::new(ReplayKind::Reapply, player);
        assert!(replay.prepare(CivilizationEdit::new(&mut world, player.into()), None).is_continue());
        // Reentry may replace the live purchases. Keep the original order.
        world.player_by_handle_mut(player).unwrap().civilization.purchased_upgrades.clear();
        assert!(replay.prepare(CivilizationEdit::new(&mut world, player.into()), Some(true)).is_continue());
        assert_eq!(replay.deferred, [up(2, 0x15)]);
        assert_eq!(
            replay.prepare(CivilizationEdit::new(&mut world, player.into()), Some(false)).break_value(),
            Some(false)
        );
        let civ = &mut world.player_by_handle_mut(player).unwrap().civilization;
        assert_eq!(civ.deferred_upgrades.as_slice(), &[up(2, 0x15)]);
        civ.deferred_upgrades.push(up(4, 0x15));

        let mut deferred = Replay::new(ReplayKind::Deferred, player);
        assert!(deferred.prepare(CivilizationEdit::new(&mut world, player.into()), None).is_continue());
        assert_eq!(
            deferred.prepare(CivilizationEdit::new(&mut world, player.into()), Some(false)).break_value(),
            Some(false)
        );
        let mut retry = Replay::new(ReplayKind::Deferred, player);
        assert!(retry.prepare(CivilizationEdit::new(&mut world, player.into()), None).is_continue());
        assert!(retry.prepare(CivilizationEdit::new(&mut world, player.into()), Some(true)).is_continue());
        assert_eq!(
            retry.prepare(CivilizationEdit::new(&mut world, player.into()), Some(true)).break_value(),
            Some(true)
        );
        assert!(world.player_by_handle(player).unwrap().civilization.deferred_upgrades.as_slice().is_empty());
    }
}
