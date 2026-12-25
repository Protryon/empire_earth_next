//! The classic_lua units host's operations whose bodies moved to Rust in the AI Thread cluster's round 8 (were
//! EECPNextUnits.cpp's): the enemies near a tile through the fog (the influence table's region sums and the regions'
//! units), the citizen upgrade test, the tribute, the epoch's wall and gate classes and the Lua verbs' placement
//! search. (The wall path
//! and the wall routes are the Paths lane's: units_more.rs over ee_sim::astar pm_entry.rs, request.rs.)

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

use super::*;
use crate::ai::CpHandle;
use crate::game_ids::ResourceType;
use crate::rmap::kinds::MapCharacteristics;
use crate::world::UnitView;

/// Lua reads and affordability checks are complete before the first debit.
/// Preserve per-resource order through the lifetime totals and AI event.
pub(super) struct GiveTribute {
    pub from: CpHandle,
    pub sender: crate::ids::PlayerId,
    pub to: crate::ids::PlayerHandle,
    pub receiver: Option<CpHandle>,
    pub amounts: [i32; 5],
}

impl crate::units::player::PlayerMutation for GiveTribute {
    type Output = ();
    fn apply_in(self, world: &mut crate::World) {
        for (resource, amount) in ResourceType::STOCKED.into_iter().zip(self.amounts) {
            if amount <= 0 {
                continue;
            }
            let transfer = crate::units::player_stats::Tribute { resource, amount };
            crate::units::player_kind::take_resource_in(world, self.from.0, resource, amount);
            transfer.transfer_in(world, Some(self.from.0), Some(self.to));
            if let Some(receiver) = self.receiver {
                crate::ai::next_game::record_tribute(world, receiver, self.sender, amount);
            }
        }
    }
}

/// What stands in a wall line.
#[derive(Clone, Copy)]
pub(super) enum Fortification {
    Gate,
    Wall,
}

/// `EECPWallClass`, `EECPGateClass`: the class of the player's epoch.
pub(super) fn epoch_class(world: &crate::World, g: &CommandSeat<'_>, kind: Fortification) -> ClassId {
    use crate::cp::{place_capture::PlacementCall, Selection};
    let call = match kind {
        Fortification::Gate => PlacementCall::GateClass,
        Fortification::Wall => PlacementCall::WallClass,
    };
    let scope = crate::cp::place_capture::placement_in(
        world,
        &g.me.view(world).expect("registered player").player().ai_session().recording,
        g.me_handle.0,
        call,
    );
    let epoch = g
        .me_handle
        .select_in(world)
        .and_then(|(player, _)| crate::world::PlayerView::from_player(player).epoch_in(world))
        .unwrap_or(0);
    let era = world.tech().era(epoch);
    let class = match kind {
        Fortification::Gate => crate::cp::placement::gate_class(era),
        Fortification::Wall => crate::cp::placement::wall_class(era),
    };
    if let Some(mut scope) = scope {
        scope.word(class.raw() as u32);
        scope.finish_placement(world);
    }
    class
}

/// The classic build manager's HasEnemyNear through the fog (the manifest's "sees_all"): whether a live armed unit of
/// another player is in the regions around the tile (one tile on small island and planet maps), idle searchers aside.
/// Without enemy influence there is none to look for.
pub(in crate::ai) fn enemy_near_all(world: &mut crate::World, g: &CommandSeat<'_>, x: i32, y: i32) -> bool {
    let (map, table, size) = if let Some(header) = g.t.header() {
        let view = header.of(world);
        let Some((map, table)) = view.in_arena(world).map().zip(world.live_influence.as_ref()) else { return false };
        (map, table, table.region_size())
    } else {
        if crate::cp::influence::EeCpInfluence::ensure_installed(world).is_none() {
            return false;
        }
        let Some(map) = world.map() else { return false };
        let Some(table) = map.standalone_influence.as_deref() else { return false };
        (crate::world::MapView::from_map(map), table, table.region_size())
    };
    let height: i32 = map.as_map().rts.l195610;
    let small =
        map.as_map().fields.map_characteristics.has_any(MapCharacteristics::ISLANDS_OR_PLANETS) && height <= 0x2a;
    let r = if small { 1 } else { size };
    let (left, right, top, bottom) = (x - r, x + r, y - r, y + r);
    let regions = crate::cp::influence::EeCpRect {
        left: left / size,
        top: top / size,
        right: right / size,
        bottom: bottom / size,
    };
    let pid = u32::from(g.me.player_id().raw());
    let count = match g.t.view_in(world) {
        Some(view) => crate::cp::ffi::influence_enemies(table, &view.in_arena(world), pid, regions, true, true),
        None => table.installed_enemy_sum(world, pid, regions),
    };
    let Some(units) = map.unit_regions_ref().filter(|_| count > 0) else { return false };
    units.under([left, top, right, bottom]).any(|handle| {
        UnitView::from_world_handle(world, handle).is_some_and(|v| {
            let theirs = v.player_in(world).is_none_or(|q| q.key() != g.me_handle.0);
            let attack = v.stats().map_or(0.0, |s| s.upgrade().fields.attack);
            theirs && active_threat(v.hit_points(), attack, v.complex_fields().target_search_timer)
        })
    })
}

/// The classic research manager's citizen test (EECPResearchManager::ChooseResearch): a tech whose researched event
/// improves a citizen's gathering (effect kind 2 on the citizen classes 0x20, 0x1e0, attributes 0x1a-0x1d, 0x1f-0x21).
pub(super) fn citizen_upgrade(world: &crate::World, event_id: i32) -> bool {
    let table = &world.tech().events;
    let Some(event) = table.event_by_id(event_id) else { return false };
    event.effects.iter().take(event.num_effects as usize).any(|&id| {
        table.effect_by_index(id as u32).is_some_and(|effect| {
            crate::ai::units_research::gathering_improvement(effect.kind, effect.unit_class, effect.attribute)
        })
    })
}
