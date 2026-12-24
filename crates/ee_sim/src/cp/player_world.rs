//! The computer player, placement and centre queries shared by their game operations.

#![cfg(not(test))]
// `c_long`/`c_ulong` are 32 bits on Windows and 64 elsewhere
#![allow(clippy::unnecessary_cast, clippy::useless_conversion)]

pub(crate) fn clear_goals(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: UnitHandle,
    sim_world: &mut crate::World,
) {
    crate::units::cu_misc::clear_goal_queue(
        &mut crate::units::cu_body::game::Game::for_owner(owner),
        unit,
        0,
        sim_world,
    );
}
/// StartAction can replace the unit's class. Resolve it after the action,
/// then release the read before notifying the class.
pub(crate) fn start_action(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: UnitHandle,
    action: EEUnitActionID,
    sim_world: &mut crate::World,
) {
    crate::units::cu_body::start_action(
        &mut crate::units::cu_body::game::Game::for_owner(owner),
        Some(unit),
        action,
        sim_world,
    );
    crate::units::uck_kinds::game::current_action(owner, Some(unit), false, sim_world);
}

use crate::ids::ClassId;
use super::Owner;
use crate::cp::Selection;
use crate::game_ids::TerrainType;
use crate::ids::TechnologyId;
use crate::ids::UnitHandle;
use crate::tech_tree_ids::EETechKind;
use crate::unit_ids::EEUnitActionID;
#[cfg(test)]
use crate::unit_ids::EEUnitCategory;

pub(super) fn units(world: &crate::World, player: &crate::world::Player) -> Vec<UnitHandle> {
    crate::world::PlayerView::from_player(player).units_in(world).map(|u| u.key()).collect()
}

pub(super) struct Upgrade(pub Owner, pub ClassId);

impl Selection for Upgrade {
    type Matched<'w> = &'w crate::world::UnitClassUpgrade;
    fn select_in(self, world: &crate::World) -> Option<Self::Matched<'_>> {
        let owner = self.0.select_in(world)?;
        world.upgrade(*owner.objects.upgrades.get(self.1.index())?)
    }
}

pub(super) fn tech_kind(world: &crate::World, player: &crate::world::Player, tech: TechnologyId) -> Option<EETechKind> {
    let tree = player.objects.technologies?;
    let node = world.tech().tree_get(tree, tech)?;
    world.tech().node_data(node)?.fields.kind()
}

/// Preserve the player's linked-list order for anti-air placement.
pub(super) fn wonders(world: &crate::World, player: &crate::world::Player) -> Vec<UnitHandle> {
    crate::world::PlayerView::from_player(player)
        .units_in(world)
        .filter_map(|u| {
            let tech = u.class_in(world).and_then(|class| class.unit_class().fields.technology);
            (tech.and_then(|tech| tech_kind(world, player, tech)) == Some(EETechKind::kTechKindWonder))
                .then_some(u.key())
        })
        .collect()
}

pub(super) fn repairable(w: &crate::World, u: &crate::world::UnitView<'_>) -> bool {
    let hp = u.unit_fields().hit_points;
    hp > 0
        && u.is_built()
        && w.upgrade(u.unit_fields().stats).is_some_and(|s| i64::from(hp) < s.fields.max_hit_points as i64)
}

pub(super) fn can_move_on(w: &crate::World, u: &crate::world::UnitView<'_>, terrain: TerrainType) -> bool {
    let stats = w.upgrade(u.unit_fields().stats);
    u.class_in(w).is_some_and(|c| {
        crate::units::cls_answers::can_move_on_terrain(&c.unit_class().fields, stats.map(|s| &s.fields), terrain)
    })
}
