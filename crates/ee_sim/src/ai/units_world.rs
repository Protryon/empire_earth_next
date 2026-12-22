//! The classic_lua units host's operations whose bodies moved to Rust in the AI Thread cluster's round 8 (were
//! EECPNextUnits.cpp's): the enemies near a tile through the fog (the influence table's region sums and the regions'
//! units), the citizen upgrade test, the tribute, the epoch's wall and gate classes and the Lua verbs' placement
//! search. (The wall path
//! and the wall routes are the Paths lane's: units_more.rs over ee_sim::astar pm_entry.rs, request.rs.)

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

use super::*;
use crate::ai::CpHandle;
use crate::world::UnitView;

/// Lua reads and affordability checks are complete before the first debit.
/// Preserve per-resource order through the lifetime totals and AI event.
pub(super) struct GiveTribute {
    pub from: CpHandle,
    pub sender: i32,
    pub to: u64,
    pub receiver: Option<CpHandle>,
    pub amounts: [i32; 5],
}

impl crate::units::player::PlayerMutation for GiveTribute {
    type Output = ();
    fn apply_in(self, world: &mut crate::World) {
        for (k, amount) in self.amounts.into_iter().enumerate() {
            if amount <= 0 {
                continue;
            }
            let resource = RESOURCE_FOOD as i32 + k as i32;
            let transfer = crate::units::player_stats::Tribute { resource, amount };
            crate::units::player_kind::take_resource_in(world, self.from.0, resource, amount);
            transfer.transfer_in(world, self.from.0, self.to);
            if let Some(receiver) = self.receiver {
                crate::ai::next_game::record_tribute(world, receiver, self.sender, amount);
            }
        }
    }
}

/// PLCE's methods (ee/EECPPlaceCapture.h kPlce*)
#[derive(Clone, Copy)]
pub(super) enum Fortification {
    Gate = 43,
    Wall = 45,
}

/// `EECPWallClass`, `EECPGateClass`: the class of the player's epoch.
pub(super) fn epoch_class(world: &crate::World, g: &CommandSeat<'_>, kind: Fortification) -> i32 {
    use crate::cp::Selection;
    let scope = crate::cp::place_capture::placement_in(
        world,
        &g.me.view(world).expect("registered player").player().ai_session().recording,
        g.me_handle.0,
        kind as u32,
    );
    let epoch = g
        .me_handle
        .select_in(world)
        .and_then(|(player, _)| crate::world::PlayerView::from_player(player).epoch_in(world))
        .unwrap_or(0);
    let class = match kind {
        Fortification::Gate => crate::cp::placement::gate_class(epoch),
        Fortification::Wall => crate::cp::placement::wall_class(epoch),
    };
    if let Some(mut scope) = scope {
        scope.word(class as u32);
        scope.finish_placement(None);
    }
    class
}

// A carcass can remain in the combat grid for gathering. Its attack stat survives
// and its search timer can be zero, just like an active attacker.
fn active_threat(hp: i64, attack: f32, search_timer: i32) -> bool {
    hp > 0 && attack != 0.0 && search_timer <= 60_000
}

/// The classic build manager's HasEnemyNear through the fog (the manifest's "sees_all"): count live armed units
/// belonging to other players in the regions around the tile (one tile on small island and planet maps). Exclude
/// idle searchers. Return the enemy influence directly when it is zero or less.
pub(in crate::ai) fn enemy_near_all(world: &mut crate::World, g: &CommandSeat<'_>, x: i32, y: i32) -> i32 {
    let published = g.t.view();
    let (map, table, size) = if let Some(view) = published {
        let Some((map, table)) = view.in_arena(world).map().zip(world.live_influence.as_ref()) else { return 0 };
        (map, table, table.region_size())
    } else {
        if crate::cp::influence::EeCpInfluence::ensure_installed(world).is_none() {
            return 0;
        }
        let Some(map) = world.map() else { return 0 };
        let Some(table) = map.standalone_influence.as_deref() else { return 0 };
        (crate::world::MapView::from_map(map), table, table.region_size())
    };
    let flags: u32 = map.as_map().fields.mMapCharacteristics;
    let height: i32 = map.as_map().rts.mL195610;
    let small = (flags & 1 == 1 || flags & 4 == 4) && height <= 0x2a;
    let r = if small { 1 } else { size };
    let (left, right, top, bottom) = (x - r, x + r, y - r, y + r);
    let regions = crate::cp::influence::EeCpRect {
        left: left / size,
        top: top / size,
        right: right / size,
        bottom: bottom / size,
    };
    let pid = g.me.id();
    let count = match published {
        Some(view) => crate::cp::ffi::influence_enemies(table, &view.in_arena(world), pid, regions, true, true),
        None => table.installed_enemy_sum(world, pid, regions),
    };
    if count <= 0 {
        return count;
    }
    let Some(units_table) = map.unit_regions_ref() else {
        return 0;
    };
    let units = units_table.collect(left, top, right, bottom);
    units
        .into_iter()
        .filter_map(|handle| UnitView::from_world_handle(world, handle as u64))
        .filter(|v| {
            let theirs = v.player_in(world).is_none_or(|q| q.handle() != g.me_handle.0);
            let attack = v.stats().map_or(0.0, |s| s.upgrade().fields.mAttack);
            theirs && active_threat(v.hit_points(), attack, v.complex_fields().mTargetSearchTimer)
        })
        .count() as i32
}

#[test]
fn nearby_carcasses_do_not_block_resource_sites() {
    // Two dead elephants at (42,51) blocked both gold mines on 507.
    assert!(!active_threat(0, 12.0, 0));
    assert!(!active_threat(-1, 12.0, 0));
    assert!(active_threat(1, 12.0, 0));
    assert!(active_threat(1, 5.0, 60_000));
    assert!(!active_threat(40, 12.0, 60_001));
    assert!(!active_threat(40, 0.0, 0));
}

/// The classic research manager's citizen test (EECPResearchManager::ChooseResearch): a tech whose researched event
/// improves a citizen's gathering (effect kind 2 on the citizen classes 0x20, 0x1e0, attributes 0x1a-0x1d, 0x1f-0x21).
pub(super) fn citizen_upgrade(world: &crate::World, event_id: i32) -> bool {
    let table = &world.tech().events;
    let Some(event) = table.event_by_id(event_id) else { return false };
    event.effects.iter().take(event.mNumEffects as usize).any(|&id| {
        table.effect_by_index(id as u32).is_some_and(|effect| {
            crate::ai::units_research::gathering_improvement(effect.mKind, effect.mUnitClass, effect.mAttribute)
        })
    })
}
