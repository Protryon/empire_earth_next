//! The classic_lua units host's operations whose bodies moved to Rust in the AI Thread cluster's round 8 (were
//! EECPNextUnits.cpp's): the enemies near a tile through the fog (the influence table's region sums and the regions'
//! units), the citizen upgrade test, the tribute, the epoch's wall and gate classes and the Lua verbs' placement
//! search. (The wall path
//! and the wall routes are the Paths lane's: units_more.rs over ee_sim::astar pm_entry.rs, request.rs.)

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

use super::*;
use crate::ai::CpHandle;
use crate::world::game_hooks::GameWorld;
use crate::world::UnitView;

/// Lua reads and affordability checks are complete before the first debit.
/// Preserve per-resource order through the lifetime totals and AI event.
pub(super) struct GiveTribute {
    pub from: CpHandle,
    pub sender: i32,
    pub to: u64,
    pub receiver: CpHandle,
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
            if !self.receiver.is_null() {
                crate::ai::next_game::record_tribute(world, self.receiver, self.sender, amount);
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

const PLCE_NEXT_PLACE_SEARCH: u32 = 47;

/// A PLCE scope (TEST ONLY), closed when dropped.
struct Plce<'a> {
    owner: &'a dyn GameWorld,
    scope: std::cell::RefCell<Option<crate::cp::place_capture::EeCpPlaceScope>>,
}

impl<'a> Plce<'a> {
    fn i(&self, w: i64) -> &Self {
        if let Some(s) = self.scope.borrow_mut().as_mut() {
            s.word(w as u32);
        }
        self
    }
    fn centers(&self, player: u64) {
        if let Some(s) = self.scope.borrow_mut().as_mut() {
            s.record_centers_in(self.owner, player);
        }
    }
}

impl Drop for Plce<'_> {
    fn drop(&mut self) {
        crate::cp::place_capture::scope_end_in(self.owner, self.scope.get_mut().take(), false)
    }
}

/// `EECPWallClass`, `EECPGateClass`: the class of the player's epoch.
pub(super) fn epoch_class(world: &crate::World, g: &Seat<'_>, kind: Fortification) -> i32 {
    use crate::cp::Selection;
    let scope = crate::cp::place_capture::placement_in(
        world,
        &g.me.player().ai_session().shared.recording,
        g.me_ptr.0,
        kind as u32,
    );
    let epoch = g
        .me_ptr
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

/// `EECPNextPlaceSearch`: the Lua verbs' placement search (ee_sim::cp::placement next_place_search).
pub(super) fn place(
    command: &CommandState<'_>,
    me: CpHandle,
    request: crate::cp::placement::SiteRequest<'_>,
) -> crate::cp::placement::EeCpPlaceResult {
    let owner = command.state().owner;
    let (cp, (scope, search)) = crate::cp::player_game::Cp::with_inputs(owner, me.0, |world, p| {
        let scope = crate::cp::place_capture::placement_in(
            world,
            &p.ai_session().shared.recording,
            me.0,
            PLCE_NEXT_PLACE_SEARCH,
        );
        (scope, crate::cp::place_game::SiteSearch::read(world, p, &request))
    });
    let scope = Plce { owner, scope: std::cell::RefCell::new(scope) };
    let [x, y] = request.at;
    scope
        .i(request.class as i64)
        .i(request.mode.capture_id())
        .i(x as i64)
        .i(y as i64)
        .i(request.first as i64)
        .i(request.last as i64);
    scope.i(request.units.len() as i64);
    for &u in request.units {
        scope.i(i64::from(u));
    }
    scope.i(request.site as i64);
    let found = search.map_or(crate::cp::placement::EeCpPlaceResult::MISSING, |s| {
        let random = match &command.script {
            Some(script) => &script.resources().random,
            None => &cp.session().shared.random,
        };
        s.run(&cp, request, random)
    });
    scope.i(i64::from(found.found)).i(found.x as i64).i(found.y as i64).i(found.gap as i64);
    scope.centers(me.0);
    found
}

/// The classic build manager's HasEnemyNear through the fog (the manifest's "sees_all"): every armed unit not the
/// player's in the influence regions round the tile (one tile on small island and planet maps), idle searchers left
/// out -> their count (the enemy influence when it is 0 or less).
pub(in crate::ai) fn enemy_near_all(world: &mut crate::World, g: &Seat<'_>, x: i32, y: i32) -> i32 {
    let published = g.t.view();
    let (map, table, size) = if let Some(view) = published {
        let Some((map, (table, size))) = view.map().zip(view.influence_table()) else { return 0 };
        (map, table, size)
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
        Some(view) => crate::cp::ffi::influence_enemies(table, &view, pid, regions, true, true),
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
            let theirs = v.player_in(world).is_none_or(|q| q.handle() != g.me_ptr.0);
            let attack = v.stats().map_or(0.0, |s| s.upgrade().fields.mAttack);
            theirs && attack != 0.0 && v.complex_fields().mTargetSearchTimer <= 60000
        })
        .count() as i32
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
