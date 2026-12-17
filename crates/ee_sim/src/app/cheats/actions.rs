//! Actions accepted by the cheat decoder. Only message delivery and
//! presentation need the application, including for the capture sweep.
use super::CheatAction;
use crate::ids::{PlayerId, StatsHandle};
use crate::units::{player_units, player_upgrades};
use crate::world::game_hooks::{GameWorld, SharedWorld};
use crate::world::WorldView;
use crate::World;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheatOutput {
    MakeVisible { slot: u8 },
    EndGame { victory: bool },
}

enum Pending {
    Units { player: u64, local: Option<u64> },
    Explore(u64),
    Research(u64),
    Epoch(crate::tech::nodes::BoundTree, i32),
    Output(CheatOutput),
}

impl CheatAction {
    pub fn apply(self, owner: &dyn GameWorld, player: u32) -> Option<CheatOutput> {
        let slot = PlayerId::from_index(player as usize)?;
        match owner.update(|world| self.begin(world, slot))? {
            Pending::Units { player, local } => walk_units(owner, self, player, local),
            Pending::Explore(player) => crate::units::tile_sight_host::explore_unseen_in(owner, player),
            Pending::Research(player) => research_all(owner, player),
            Pending::Epoch(tree, epoch) => tree.walk_in(owner).set_epoch(epoch),
            Pending::Output(output) => return Some(output),
        }
        None
    }

    fn begin(self, world: &mut World, slot: PlayerId) -> Option<Pending> {
        let (pl, local) = if let Some(view) = WorldView::from_world(world) {
            (view.player(slot.index())?.handle(), view.current_player().map(|p| p.handle()))
        } else {
            (world.player(slot)?.as_handle(), None)
        };
        match self {
            Self::Kill { .. } | Self::Heal | Self::RestorePower | Self::Refuel => {
                Some(Pending::Units { player: pl, local })
            }
            Self::Explore => Some(Pending::Explore(pl)),
            Self::MakeVisible => {
                let slot = world.player_by_handle(pl)?.rts.mSlot;
                (local == Some(pl)).then_some(Pending::Output(CheatOutput::MakeVisible { slot }))
            }
            Self::ResearchAll => Some(Pending::Research(pl)),
            Self::AdvanceEpoch(epoch) => {
                let tech = world.tech();
                if epoch >= tech.epoch_count() || epoch <= 0 {
                    return None;
                }
                let id = world.player_by_handle(pl)?.objects.mTechnologies?;
                if epoch <= tech.tree_fields(id).mCurrentEpoch {
                    return None;
                }
                Some(Pending::Epoch(crate::tech::nodes::BoundTree::resolve(world, id)?, epoch))
            }
            Self::ToggleInstantBuild => {
                let fields = &mut world.player_by_handle_mut(pl)?.fields;
                fields.mInstantBuild = !fields.mInstantBuild;
                None
            }
            Self::EndGame { win } => {
                Some(Pending::Output(CheatOutput::EndGame { victory: win == (local == Some(pl)) }))
            }
            Self::AddResource(resource, amount) => {
                world.player_by_handle(pl)?.saved.mResourceCaps.get(resource as usize)?;
                crate::units::player_kind::add_resource_in(world, pl, resource, amount);
                None
            }
            Self::ClearResource(resource) => {
                *world.player_by_handle_mut(pl)?.saved.mResourceCaps.get_mut(resource as usize)? = 0;
                None
            }
        }
    }
}

enum Pause {
    Heal(Arc<SharedWorld>),
    KillComplex(u64),
    KillSimple,
}

/// Read mNext after the body, including after a kill changes the list.
/// Repairing an unselected unit and restoring power or fuel never reenter.
fn walk_units(owner: &dyn GameWorld, action: CheatAction, player: u64, local: Option<u64>) {
    let mut resume: Option<(u64, bool)> = None;
    loop {
        let pending = owner.update(|world| {
            let mut handle = match resume {
                None => world.player_by_handle(player)?.objects.mFirstUnit.raw() as u64,
                Some((last, simple)) => {
                    // A simple resource is queued only after the kill returns.
                    if simple {
                        let u = world.units().get_by_handle(last)?;
                        if u.unit.mUnitClass.and_then(|id| world.class(id)).is_some_and(|c| c.fields.mCategory == 1) {
                            player_units::queue_kill_in(world, player_units::Roster::OwnerOf(last), last, false);
                        }
                    }
                    next(world, last)?
                }
            };
            loop {
                if let Some(pause) = edit_unit(world, action, handle, local) {
                    return Some((handle, pause));
                }
                handle = next(world, handle)?;
            }
        });
        let Some((unit, pause)) = pending else { return };
        resume = Some((unit, matches!(pause, Pause::KillSimple)));
        match pause {
            Pause::Heal(ui) => crate::units::host_fwd::post_424(&ui),
            Pause::KillSimple => crate::units::unit_calls::game::kill_for(owner, unit, false, false, false),
            Pause::KillComplex(target) => crate::units::unit_calls::game::kill_for(owner, target, false, false, false),
        }
    }
}

fn next(world: &World, unit: u64) -> Option<u64> {
    world.units().handle_of(world.units().get_by_handle(unit)?.rts.mNext?)
}

fn edit_unit(world: &mut World, action: CheatAction, unit: u64, local: Option<u64>) -> Option<Pause> {
    let u = world.units().get_by_handle(unit)?;
    let complex = u.unit.mComplexUnit.and_then(|id| world.units().handle_of(id));
    if let CheatAction::Kill { all } = action {
        if !all {
            if let Some(p) = local.and_then(|h| world.player_by_handle(h)) {
                let active = world.groups().get_raw(p.objects.mActiveGroup.raw() as u64);
                if p.objects.mViewedUnit.raw() as u64 == unit
                    || complex.is_some_and(|cx| active.is_some_and(|g| g.units.contains(&cx)))
                {
                    return None;
                }
            }
        }
        if let Some(target) = complex {
            return Some(Pause::KillComplex(target));
        }
        world.units_mut().get_by_handle_mut(unit)?.unit.mResourceAmount = 0;
        return Some(Pause::KillSimple);
    }
    if u.unit.mHitPoints <= 0 {
        return None;
    }
    let stats = &world.upgrade(StatsHandle::opt_u64(u.unit.mStats))?.fields;
    match action {
        CheatAction::Heal => {
            let points = i64::from(stats.mMaxHitPoints);
            crate::units::eu_body::set_points_in(world, unit, points).map(Pause::Heal)
        }
        CheatAction::RestorePower => {
            let power = stats.mPower;
            let c = &mut world.units_mut().get_by_handle_mut(complex?)?.complex;
            if c.mPowerRegenTimer > 0 && c.mPower != power {
                c.mPower = power;
            }
            None
        }
        CheatAction::Refuel if stats.mFlightTime > 0 => {
            let time = stats.mFlightTime;
            // The legacy commandable-byte check only normalized values
            // other than 0 and 1. Both valid bool values stay unchanged.
            world.units_mut().get_by_handle_mut(complex?)?.complex.mFlightTime = time;
            None
        }
        _ => None,
    }
}

fn research_all(owner: &dyn GameWorld, player: u64) {
    let mut next = 0;
    while let Some(slot) = owner.inspect(|world| player_upgrades::next_research_class(world, player, next)) {
        next = slot.index + 1;
        let ty = slot.index as u32;
        if slot.upgrade != 0 {
            for j in 0..16 {
                let Some(refs) = crate::units::player::refs_of(owner, player) else { continue };
                if !refs.economy(|e| e.can_improve(ty, j, None)) {
                    continue;
                }
                let Some(mut count) = owner.inspect(|w| {
                    let class = w.unit_classes().by_handle(slot.class)?;
                    let max = w.data().upgrade_by_addr(class.links.mImprovements.raw())?.mMaxLevel;
                    let level = w.upgrade(slot.upgrade)?.levels()[j as usize];
                    Some(max.wrapping_sub(level).wrapping_add(1))
                }) else {
                    continue;
                };
                while count != 0 {
                    refs.economy(|e| e.apply(owner, ty as i32, j, false));
                    count = count.wrapping_sub(1);
                }
            }
        }
        owner.update(|world| {
            if let Some(p) = world.player_by_handle_mut(player) {
                p.fields.mQueued.erase(ty);
            }
        });
    }
}
