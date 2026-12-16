//! The computer player, placement and centre queries shared by their game operations.

#![cfg(not(test))]
// `c_long`/`c_ulong` are 32 bits on Windows and 64 elsewhere
#![allow(clippy::unnecessary_cast, clippy::useless_conversion)]

/// Class dispatch uses row zero's category for an absent class.
pub(super) fn building(category: u32) -> bool {
    crate::units::cls_dispatch::is_building(category as usize)
}

/// `EEPlayerRefs(player)` (the player's records and host).
fn refs(owner: &dyn crate::world::game_hooks::GameWorld, player: u64) -> crate::units::player::EeUnitsPlayerRefs<'_> {
    crate::units::player::refs_of(owner, player).expect("a player was made")
}

pub(crate) fn total_population(owner: &dyn crate::world::game_hooks::GameWorld, player: u64, a: bool, b: bool) -> i64 {
    i64::from(refs(owner, player).economy(|e| e.total_population(a, b)))
}

pub(crate) fn base_population_limit(owner: &dyn crate::world::game_hooks::GameWorld, player: u64) -> i32 {
    refs(owner, player).base_population_limit(owner)
}
pub(crate) fn clear_goals(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) {
    crate::units::cu_misc::clear_goal_queue(&mut crate::units::cu_body::game::Game::for_owner(owner), unit, 0);
}
/// StartAction can replace the unit's class. Resolve it after the action,
/// then release the read before notifying the class.
pub(crate) fn start_action(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64, action: i64) {
    crate::units::cu_body::start_action(
        &mut crate::units::cu_body::game::Game::for_owner(owner),
        unit,
        action as i32 as i64,
    );
    let class = owner
        .inspect(|world| super::read_unit_in(world, unit, |w, u| u.class_in(w).map_or(0, |c| c.handle())))
        .unwrap_or_default();
    crate::units::uck_kinds::game::action_changed_in(owner, class, unit);
}

use super::Owner;
use crate::cp::Selection;

impl Owner {
    pub(super) fn units(self, owner: &dyn crate::world::game_hooks::GameWorld) -> Option<Vec<u64>> {
        owner.inspect(|world| {
            self.read_in(world, |w, p| {
                crate::world::PlayerView::from_player(p).units_in(w).map(|u| u.handle()).collect()
            })
        })
    }

    pub(super) fn upgrade<R: Default>(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        class: i32,
        read: impl FnOnce(&crate::world::UnitClassUpgrade) -> R,
    ) -> R {
        owner
            .inspect(|world| {
                self.read_in(world, |w, p| {
                    p.objects.upgrades.get(class as usize).and_then(|&id| w.upgrade(id)).map(read)
                })
            })
            .flatten()
            .unwrap_or_default()
    }
}

pub(super) fn tech_kind(owner: &dyn crate::world::game_hooks::GameWorld, player: u64, tech: i32) -> Option<i32> {
    owner
        .inspect(|world| {
            Owner::Player(player).read_in(world, |w, p| {
                let tree = p.objects.mTechnologies?;
                let node = w.tech().tree_get(tree, tech)?;
                Some(w.tech().node_data(node).map_or(0, |d| d.fields.mKind as i32))
            })
        })
        .flatten()
}

pub(super) fn repairable(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) -> bool {
    owner
        .inspect(|world| {
            super::read_unit_in(world, unit, |w, u| {
                let hp = u.unit_fields().mHitPoints;
                hp > 0
                    && u.is_built()
                    && w.upgrade(crate::ids::StatsHandle::opt_u64(u.unit_fields().mStats))
                        .is_some_and(|s| i64::from(hp) < s.fields.mMaxHitPoints as i64)
            })
        })
        .unwrap_or(false)
}

pub(super) fn can_move_on(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64, terrain: i32) -> bool {
    owner
        .inspect(|world| {
            super::read_unit_in(world, unit, |w, u| {
                let stats = w.upgrade(crate::ids::StatsHandle::opt_u64(u.unit_fields().mStats));
                u.class_in(w).is_some_and(|c| {
                    crate::units::cls_answers::can_move_on_terrain(
                        &c.unit_class().fields,
                        stats.map(|s| &s.fields),
                        terrain,
                    )
                })
            })
        })
        .unwrap_or(false)
}

pub(super) fn obsolete(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) -> bool {
    owner
        .inspect(|world| {
            super::read_unit_in(world, unit, |w, u| {
                let tree = u.player_in(w)?.player().objects.mTechnologies?;
                let class = u.class_in(w)?;
                let node = w.tech().tree_get(tree, class.unit_class().fields.mTechnology)?;
                Some(w.tech().is_obsolete(node))
            })
        })
        .flatten()
        .unwrap_or(false)
}
