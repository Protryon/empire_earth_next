//! Actions accepted by the cheat decoder. Only message delivery and
//! presentation need the application, including for the capture sweep.
use super::CheatAction;
use crate::ids::{PlayerHandle, PlayerId, StatsHandle};
use crate::units::player::ImprovementOrder;
use crate::units::player_units;
use crate::units::player_upgrades::{next_research_class, ResearchClass};
use crate::world::game_hooks::GameWorld;
use crate::world::WorldView;
use crate::World;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheatOutput {
    List,
    MakeVisible { slot: u8 },
    EndGame { victory: bool },
}

enum Resume {
    Start(PlayerId),
    AfterUnit { unit: u64, local: Option<PlayerHandle>, simple: bool },
    AfterUpgrade { player: PlayerHandle, slot: ResearchClass, index: i32 },
}

enum Pending {
    Unit { unit: u64, local: Option<PlayerHandle>, pause: Pause },
    Explore(PlayerHandle),
    Upgrade { player: PlayerHandle, slot: ResearchClass, index: i32, count: i32 },
    Epoch(crate::tech::nodes::BoundTree, i32),
    Output(CheatOutput),
}

impl CheatAction {
    pub fn apply(self, owner: &dyn GameWorld, player: u32, sim_world: &mut crate::World) -> Option<CheatOutput> {
        let mut cursor = Resume::Start(PlayerId::from_index(player as usize)?);
        loop {
            let pending = (|world: &mut crate::World| match cursor {
                Resume::Start(slot) => self.begin(world, slot),
                Resume::AfterUnit { unit, local, simple } => {
                    if simple {
                        let u = world.units().get_by_handle(unit)?;
                        if u.unit.mUnitClass.and_then(|id| world.class(id)).is_some_and(|c| c.fields.mCategory == 1) {
                            if let Some(unit) = crate::ids::UnitHandle::from_u64(unit) {
                                player_units::queue_kill_in(
                                    world,
                                    player_units::Roster::OwnerOf(Some(unit)),
                                    unit,
                                    false,
                                );
                            }
                        }
                    }
                    let following = next(world, unit)?;
                    walk_units(world, self, following, local)
                }
                Resume::AfterUpgrade { player, slot, index } => research_all(world, player, slot, index + 1),
            })(sim_world)?;
            cursor = match pending {
                Pending::Unit { unit, local, pause } => {
                    let simple = matches!(pause, Pause::KillSimple);
                    match pause {
                        Pause::Heal(ui) => ui.deliver(sim_world),
                        Pause::KillSimple => crate::units::unit_calls::game::kill_for(
                            owner,
                            crate::ids::UnitHandle::from_u64(unit),
                            false,
                            false,
                            false,
                            sim_world,
                        ),
                        Pause::KillComplex(target) => crate::units::unit_calls::game::kill_for(
                            owner,
                            crate::ids::UnitHandle::from_u64(target),
                            false,
                            false,
                            false,
                            sim_world,
                        ),
                    }
                    Resume::AfterUnit { unit, local, simple }
                }
                Pending::Upgrade { player, slot, index, mut count } => {
                    let refs = crate::units::player::refs_of(owner, Some(player))?;
                    while count != 0 {
                        refs.apply_improvement(slot.index as i32, index, false, sim_world);
                        count = count.wrapping_sub(1);
                    }
                    Resume::AfterUpgrade { player, slot, index }
                }
                Pending::Explore(player) => {
                    crate::units::tile_sight_host::explore_unseen_in(owner, player, sim_world);
                    return None;
                }
                Pending::Epoch(tree, epoch) => {
                    tree.walk_in(owner).set_epoch(epoch, sim_world);
                    return None;
                }
                Pending::Output(output) => return Some(output),
            }
        }
    }

    fn begin(self, world: &mut World, slot: PlayerId) -> Option<Pending> {
        let (pl, local) = if let Some(view) = WorldView::from_world(world) {
            if slot.index() >= view.num_players() as usize {
                return None;
            }
            (view.player(slot.index())?.key(), view.current_player().map(|p| p.key()))
        } else {
            (world.player(slot)?.handle(), None)
        };
        match self {
            Self::Kill { .. } | Self::Heal | Self::RestorePower | Self::Refuel => {
                let first = world.player_by_handle(pl)?.objects.mFirstUnit.raw() as u64;
                walk_units(world, self, first, local)
            }
            Self::Explore => Some(Pending::Explore(pl)),
            Self::MakeVisible => {
                let slot = world.player_by_handle(pl)?.rts.mSlot;
                (local == Some(pl)).then_some(Pending::Output(CheatOutput::MakeVisible { slot }))
            }
            Self::ResearchAll => {
                let first = next_research_class(world, Some(pl), 0)?;
                research_all(world, pl, first, 0)
            }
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
    Heal(crate::world::ui_posts::IconRefresh),
    KillComplex(u64),
    KillSimple,
}

/// Read mNext after the body, including after a kill changes the list.
/// Repairing an unselected unit and restoring power or fuel never reenter.
fn walk_units(world: &mut World, action: CheatAction, mut unit: u64, local: Option<PlayerHandle>) -> Option<Pending> {
    loop {
        if let Some(pause) = edit_unit(world, action, unit, local) {
            return Some(Pending::Unit { unit, local, pause });
        }
        unit = next(world, unit)?;
    }
}

fn next(world: &World, unit: u64) -> Option<u64> {
    world.units().handle_of(world.units().get_by_handle(unit)?.rts.mNext?)
}

fn edit_unit(world: &mut World, action: CheatAction, unit: u64, local: Option<PlayerHandle>) -> Option<Pause> {
    let u = world.units().get_by_handle(unit)?;
    let complex = u.unit.mComplexUnit.and_then(|id| world.units().key_of(id));
    if let CheatAction::Kill { all } = action {
        if !all {
            if let Some(p) = local.and_then(|h| world.player_by_handle(h)) {
                let active = world.groups().get_raw(p.objects.mActiveGroup.map_or(0, crate::ids::GroupId::to_raw));
                if p.objects.mViewedUnit.raw() as u64 == unit
                    || complex.is_some_and(|cx| active.is_some_and(|g| g.units.contains(&cx)))
                {
                    return None;
                }
            }
        }
        if let Some(target) = complex {
            return Some(Pause::KillComplex(target.raw_u64()));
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

/// Finish the current class before removing its queue. Applying an
/// improvement can reenter, so read the next offer only after it returns.
fn research_all(world: &mut World, player: PlayerHandle, mut slot: ResearchClass, mut start: i32) -> Option<Pending> {
    loop {
        let unit_type = slot.index as u32;
        if slot.upgrade != 0 {
            for index in start..16 {
                let order = ImprovementOrder { unit_type, index };
                if !crate::units::player_econ::game::can_improve_in(world, Some(player), order) {
                    continue;
                }
                let Some(class) = world.unit_classes().by_handle(slot.class) else { continue };
                let Some(table) = world.data().upgrade_by_addr(class.links.mImprovements.raw()) else { continue };
                let Some(upgrade) = world.upgrade(slot.upgrade) else { continue };
                let count = table.mMaxLevel.wrapping_sub(upgrade.levels()[index as usize]).wrapping_add(1);
                if count != 0 {
                    return Some(Pending::Upgrade { player, slot, index, count });
                }
            }
        }
        world.player_by_handle_mut(player)?.fields.mQueued.erase(unit_type);
        slot = next_research_class(world, Some(player), slot.index + 1)?;
        start = 0;
    }
}
