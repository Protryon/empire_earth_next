//! The classic_lua units host's operations whose bodies moved to Rust in the AI Thread cluster's round 7 (were
//! EECPNextUnits.cpp's cases and helpers): a unit's facts, ai.tuning's values, the
//! wall lines and their blocking test, the gate side.
//! The capture notes (UUNT, CNTQ) are the same Rust calls the C++ made, in its order.

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

use crate::ids::PlayerHandle;
use crate::units::rust_goal::GoalAction;

use super::more::EeAiUnitsTuning;
use super::*;
use crate::world::UnitView;

/// cbindgen:ignore
mod k {
    pub(super) const ACTION_WAIT_FOR_SITE: u32 = 4012;
    pub(super) const CATEGORY_WATER: i32 = 2;
    pub(super) const CATEGORY_GATE: u64 = 0x19;
    /// `kAITileCliff`, `kAITileForest`
    pub(super) const TILE_CLIFF: usize = 3;
    pub(super) const TILE_FOREST: usize = 4;
}

pub(super) const GOAL_GATHER: u8 = 6;

pub(super) fn land_building(class: &ClassView<'_>) -> bool {
    crate::units::cls_dispatch::is_land_building(class.category() as usize)
}

pub(super) fn can_place(
    owner: &dyn crate::world::game_hooks::GameWorld,
    me: CpHandle,
    ty: i32,
    x: i32,
    y: i32,
    sim_world: &crate::World,
) -> bool {
    crate::units::uu_ffi::can_build_at(owner, me.0.raw_u64(), ty, [x, y], true, sim_world)
}

/// Map dimensions come from the continent manager. Its previous dimensions
/// can persist while there is no active map.
pub(super) fn map_size(world: &crate::World, has_map: bool) -> (i32, i32) {
    if !has_map {
        return (0, 0);
    }
    crate::astar::world_view::search_terrain(world).map_or((0, 0), |r| (r.width as i32, r.height as i32))
}

pub(super) fn wall_line(
    owner: &dyn crate::world::game_hooks::GameWorld,
    [from, to]: [[i32; 2]; 2],
    world: &crate::World,
) -> Vec<(i32, i32)> {
    let n = crate::units::uu_note::Note::begin(world, 37);
    n.i(from[0].into()).i(from[1].into()).i(to[0].into()).i(to[1].into());
    let tiles = crate::units::uu::wall_line(
        &mut crate::units::uu_host::Session(owner),
        &crate::units::uu_line::CombatCapture::new(&world.shared.recording),
        from,
        to,
    );
    n.t(&tiles);
    drop(n);
    tiles.into_iter().map(|[x, y]| (x, y)).collect()
}

/// The goal's place and target, a gatherer's kind and wait, a stalled builder, the home
/// base, the terrain it crosses, the garrison, the stance. What costs something is only found out when `wanted`.
#[expect(clippy::too_many_arguments, reason = "the record's inputs and its two results")]
pub(super) fn facts(
    state: StateRef,
    seat: &CommandSeat<'_>,
    gaia: Option<PlayerHandle>,
    own_id: Option<i32>,
    handle: u64,
    wanted: Fields,
    f: &mut EeAiUnitsFacts,
    sim_world: &mut crate::World,
) -> Option<i32> {
    f.reset();
    let g = UnitView::from_world_handle(sim_world, handle)?.goal_id();
    f.has_goal = g.is_some();
    if f.has_goal && wanted.any(Fields::GOAL_PLACE) {
        // A goal can run its own unit logic. Finish the entire goal query
        // before the caller resumes pushing fields onto the Lua stack.
        let command = state.command();
        let owner = command.state().owner;
        let mut place = [0.0f32; 3];
        crate::units::goal_calls::goal_point_in(owner, GoalAction::Location, g, 0, &mut place, true, sim_world);
        f.tx = ee_base::math::um::floor(place[0]) as i32;
        f.ty = ee_base::math::um::floor(place[1]) as i32;
    }
    state.read_in(
        |w, st| {
            let u = UnitView::from_world_handle(w, handle)?;
            let goal = crate::units::goal_calls::WorkerTarget::read(w, g);
            if let Some(waiting) = goal.gather_waiting {
                let r = u.resource_type() as i32 - 2;
                if (0..5).contains(&r) {
                    f.gathers = r;
                }
                f.waiting = waiting && u.complex_fields().mCurrentPhysicsAction != 0;
            }
            let target = goal.unit;
            let units = w.units();
            let behavior = crate::world::unit_fields::behavior_handle(w, u.behavior_id());
            if let Some(index) = w.data.behavior_index(behavior as usize) {
                f.stance = index as i32;
            }
            f.held = own_id.is_some_and(|id| st.held.contains(&id));
            f.inside = u.complex_fields().mContainer.and_then(|id| units.get(id)).map(|v| v.rts.mUnitID as i32);
            let target_u =
                (target != 0).then(|| crate::ai::unit_id_in(w, target).and_then(|id| units.get(id))).flatten();
            let unbuilt = goal.is_build()
                && u.command_type() == k::ACTION_WAIT_FOR_SITE
                && target_u
                    .and_then(|v| v.unit.mComplexUnit)
                    .and_then(|cid| units.get(cid))
                    .is_some_and(|cu| !cu.complex.mIsBuilt);
            let target_id = target_u.filter(|v| v.rts.mIsValid).map(|v| v.rts.mUnitID as i32);
            let home_base_id =
                u.home_base_id().and_then(|id| units.get(id)).filter(|v| v.rts.mIsValid).map(|v| v.rts.mUnitID as i32);
            let moving_class = u
                .class_in(w)
                .filter(|k| !is_building(k) && k.unit_class().fields.mMaxVelocity > 0.0)
                .map(|k| k.handle());
            if unbuilt && wanted.has(Field::Stalled) {
                f.stalled = goal.site_taken(w);
            }
            if let Some(id) = target_id {
                f.target = id;
            }
            if let Some(id) = home_base_id {
                f.home_base = id;
            }
            f.garrisoned = u.complex_fields().mGarrisonCount as i32;
            if moving_class.is_some() {
                f.moves = true;
            }
            if let Some(class) = moving_class.filter(|_| wanted.any(Fields::CROSSES)) {
                let crosses = crate::units::gather_spot::class_terrain_flags_in(w, Some(class), u.handle());
                f.crosses_forest = crosses[k::TILE_FOREST];
                f.crosses_cliff = crosses[k::TILE_CLIFF];
            }
            if !wanted.has(Field::Attacker) {
                return None;
            }
            seat.visible_attacker_in(w, own_id.and_then(|_| u.last_attacker_id())?, gaia)
        },
        sim_world,
    )
}

/// ai.tuning's values beyond the computer player's record.
pub(super) fn tuning(
    w: &crate::World,
    view: Option<WorldView<'_>>,
    me: PlayerView<'_>,
    t: &mut EeAiUnitsTuning,
) -> Option<u32> {
    // Never fill missing published fields from a staged match. In replay
    // both the match options and the per-seat lobby settings are required.
    let (options, difficulty, map) = if let Some(view) = view {
        (*view.game_options().get(), view.lobby_options().get().mDifficulty, view.in_arena(w).map().map(|m| m.as_map()))
    } else {
        (w.standalone_options?, w.population_rules?.lobby_difficulty, w.map())
    };
    t.deathmatch = crate::cp::player_game::is_deathmatch(&options);
    t.all_managers = options.mResources == 5;
    t.epoch_start = options.mEpochStart;
    t.epoch_end = options.mEpochEnd;
    t.era_start = w.tech().era_number(options.mEpochStart);
    t.era_end = w.tech().era_number(options.mEpochEnd);
    t.epoch_count = w.tech().epoch_count();
    t.space = map.is_some_and(|m| m.terrain.is_space_map());
    let kind = map.map_or(0, |m| m.fields.mMapCharacteristics);

    if let Some(r) = crate::astar::world_view::search_terrain(w) {
        t.water_tiles = r.num_water_tiles;
        t.land_tiles = r.num_land_tiles;
        t.space_tiles = r.num_space_tiles;
        t.largest_sea = r.largest_continent_in(w, k::CATEGORY_WATER);
    }
    let row = |i| w.data.cp_behavior(i);
    t.epoch_advance_time_scale = row(94).mFloatValue;
    let (f, d) = (row(124), row(125));
    t.carrier_fighters =
        [f.mIntValue1, f.mIntValue2, f.mFloatValue as i32, d.mIntValue1, d.mIntValue2, d.mFloatValue as i32];
    t.population_cap_own_weight = row(93).mFloatValue;
    t.population_cap_other_weight = row(92).mFloatValue;
    let entry = crate::ai::next_game::capabilities_of(me.player());
    t.fills_garrison = entry.is_some_and(|e| e.fills_garrison);
    t.sees_all = entry.is_some_and(|e| e.sees_all);
    t.population_limit = crate::units::player_econ::base_population_limit(w, me.player());
    let id = me.id() as u64;
    let settings = me.player().ai_session().switches_for(w.data().clone());
    let cheats = settings.cheats(id, difficulty);
    for k in 0..7 {
        t.cheats[k] = cheats & (1 << k) != 0;
    }
    let p = settings.rule(id);
    let n = p.id.len().min(127);
    for (slot, &c) in t.id.iter_mut().zip(&p.id[..n]) {
        *slot = c as _;
    }
    t.id[n] = 0;
    t.epoch_pressure_start = p.epoch_pressure_start;
    t.epoch_pressure_full = p.epoch_pressure_full;
    t.stone_span = settings.stone_span(id);
    t.safe_bonus = settings.safe_bonus(id);
    t.surplus = p.surplus as i32;
    t.surplus_cut = p.surplus_cut;
    t.low_stock = p.low_stock as i32;
    t.floor = p.floor;
    t.max_citizen_share = p.max_citizen_share;
    t.wood_slots = p.wood_slots as i32;
    t.moves_per_cycle = p.moves_per_cycle as i32;
    t.demand_split = settings.demand_split_on(id);
    t.coast_fishing = settings.coast_fishing_on(id);
    t.forage_patches = settings.forage_patches_on(id);
    t.claim_range = settings.claim_range_on(id);
    t.claim_needed = settings.claim_needed_on(id);
    t.early_town_centers = settings.early_town_centers(id);
    t.early_trainers = settings.early_trainers(id);
    t.patch_expand = settings.patch_expand_on(id);
    t.standing_army = p.standing_army;
    t.army_floor = p.army_floor;
    t.militia = settings.militia_on(id);
    t.militia_towers = settings.militia_towers_on(id);
    t.prehistoric_army = settings.prehistoric_army(id);
    t.prehistoric_peace = settings.prehistoric_peace_on(id);
    t.stone_peace = settings.stone_peace_on(id);
    t.naval_flee = settings.naval_flee_on(id);
    Some(kind)
}

/// IsPathBlocked (EECPWallManager::PlanWall): a land building on the line or within 2 tiles of it, the player's own
/// wall pieces on the line excepted.
pub(super) fn wall_blocked(me: CpHandle, state: StateRef, published: u64, sim_world: &crate::World) -> bool {
    // Keep the noted ring queries outside the state borrow. The original
    // line stays in the script for the own-wall exception below.
    let mut all = state.read_in(|_, st| st.tiles.iter().map(|&(x, y)| [x, y]).collect::<Vec<_>>(), sim_world);
    for i in 0..all.len() {
        let p = all[i];
        for radius in 1..=2 {
            all.extend(crate::units::uu_ffi::square_ring_tiles(sim_world, p[0], p[1], radius));
        }
    }
    // U2DPoint's order: lower y first, then larger x
    all.sort_by(|a, b| a[1].cmp(&b[1]).then(b[0].cmp(&a[0])));
    all.dedup();
    let (units, blocked) = state.read_in(
        |world, st| {
            let result = crate::ai::wall_scan::scan(world, published, &all, |v, class| {
                if !class.land_building() {
                    return None;
                }
                let (x, y) = v.tile_xy();
                let own_wall = v.player_in(world).is_some_and(|p| p.handle() == me.0.raw_u64())
                    && class.wall()
                    && class.category() != k::CATEGORY_GATE
                    && st.tiles.contains(&(x as i32, y as i32));
                (!own_wall).then_some(())
            });
            result
        },
        sim_world,
    );
    let n = crate::units::uu_note::Note::begin(sim_world, 42);
    n.t(&all).ids(std::iter::empty());
    n.i(i64::from(units.len() as i32)).ids(units.into_iter());
    blocked.is_some()
}

/// The side (1..4) a gate fits on over the player's finished wall at the tile, as the classic wall manager picks it.
pub(super) fn gate_side(world: &crate::World, player: CpHandle, published: u64, [x, y]: [i32; 2]) -> i64 {
    let (units, candidate) = crate::ai::wall_scan::scan(world, published, &[[x, y]], |u, class| {
        (class.wall()
            && u.hit_points() > 0
            && u.player_in(world)?.handle() == player.0.raw_u64()
            && u.complex_unit_in(world)?.is_built())
        .then(|| (u.tile_xy(), class.unit_type() as u32))
    });
    let n = crate::units::uu_note::Note::begin(world, 41);
    n.i(x as i64).i(y as i64);
    n.i(i64::from(units.len() as i32)).ids(units.into_iter());
    drop(n);
    let Some(((wall_x, wall_y), wall_type)) = candidate else { return 0 };
    // The gate fitting notes must be outermost, after EEGetUnitsOnTile closes.
    crate::units::ucn_noted::first_gate_side(world, [wall_x as i32, wall_y as i32], wall_type)
}
