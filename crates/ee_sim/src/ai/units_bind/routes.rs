//! The danger map, and the routes around it.

use super::*;
use crate::units::uu_tiles::Tile;

/// `ai.danger(x, y[, layer])`
pub(super) fn lua_danger(l: LuaCtx<'_>) -> i32 {
    let s = StateRef::charged(l, me_of(l), COST_TILE);
    let layer = units_lua::layer_arg(l, 3);
    match layer {
        Some(layer) if is_int(l, 1) && is_int(l, 2) => {
            let (x, y) = (int_at(l, 1), int_at(l, 2));
            l.push_integer(s.with(|st| st.layer_at(layer, [x, y]) as i64))
        }
        _ => l.push_integer(0),
    }
    1
}

/// `ai.danger_box(x1, y1, x2, y2[, layer])` -> the highest and the summed value of the cells over the box
pub(super) fn lua_danger_box(l: LuaCtx<'_>) -> i32 {
    let s = StateRef::of(l, me_of(l));
    let result = units_lua::layer_arg(l, 5).and_then(|layer| {
        if !(1..=4).all(|i| is_int(l, i)) {
            return None;
        }
        let bounds = [1, 2, 3, 4].map(|i| int_at(l, i));
        s.with_mut(|st| st.scan_danger(layer, bounds.into()))
    });
    let Some((max, sum, cells)) = result else {
        l.push_integer(0);
        l.push_integer(0);
        return 2;
    };
    l.charge(COST_CALL + cells as i64 * COST_SCAN);
    l.push_integer(max as i64);
    l.push_integer(sum as i64);
    2
}

/// `ai.mark(x, y, r, value, ms)`: the script's own danger (at most 64)
pub(super) fn lua_mark(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let s = StateRef::charged(l, input.player, COST_CALL);
    for i in 1..=5 {
        if !is_int(l, i) {
            l.push_boolean(false);
            return 1;
        }
    }
    let (r, ms) = (l.to_integer(3), l.to_integer(5));
    if !(0..=40).contains(&r) || ms <= 0 || ms > 3_600_000 {
        l.push_boolean(false);
        return 1;
    }
    let (x, y, value) = (int_at(l, 1), int_at(l, 2), int_at(l, 4).clamp(0, 30000));
    let now = input.time(l);
    let accepted = s.with_mut(|st| {
        if st.marks.len() >= 64 {
            return false;
        }
        st.mark(DangerMark { tile: [x, y], radius: r as i32, value, until: now.wrapping_add(ms as i32) });
        true
    });
    l.push_boolean(accepted);
    1
}

/// The four tile arguments and the optional fifth Lua table. Only plain
/// values can cross the budget check that precedes a search.
#[derive(Clone, Copy)]
struct Route {
    start: Tile,
    goal: Tile,
    costs: RouteCosts,
    sea: bool,
}

fn route_args(l: LuaCtx<'_>, g: &CommandSeat<'_>, s: StateRef) -> Option<Route> {
    for i in 1..=4 {
        if !is_int(l, i) {
            return None;
        }
    }
    let start = [int_at(l, 1), int_at(l, 2)];
    let goal = [int_at(l, 3), int_at(l, 4)];
    let opts = 5;
    let mut avoid: i32 = 4;
    let mut avoid_lost: i32 = 0;
    opt_int(l, opts, c"avoid", &mut avoid);
    opt_int(l, opts, c"avoid_lost", &mut avoid_lost);
    let costs = RouteCosts { threat: avoid.clamp(0, 100), lost: avoid_lost.clamp(0, 100) };
    let sea = opt_bool(l, opts, c"sea", false);
    s.scan(|world, st| {
        let published = g.t.view_in(world);
        let map = match published {
            Some(view) => view.in_arena(world).map()?,
            None => crate::world::MapView::from_world(world)?,
        };
        let ok = |[x, y]: Tile| x >= 0 && y >= 0 && map.tile(i64::from(x), i64::from(y)).is_some();
        if !ok(start) || !ok(goal) {
            return None;
        }
        if st.danger_w <= 0 {
            let (size, players) = match published {
                Some(view) => (host_ops::map_size(world, true), view.num_players()),
                None => (installed_danger_size(world), crate::ids::PlayerId::MAX_SLOTS as u64),
            };
            danger_build(
                world,
                players,
                &g.me.view(world).expect("registered player"),
                st,
                size,
                g.game_time_in(world) as i32,
            );
        }
        // Mark only valid requests, before the first Lua charge can raise.
        st.used = true;
        Some(Route { start, goal, costs, sea })
    })
}

fn route(s: StateRef, args: Route) -> (Option<i32>, i32) {
    s.scan(|world, st| {
        let Some(areas) = Areas::in_world(world) else { return (None, 0) };
        let Some(area) = areas.connected(args.start, args.goal, args.sea) else { return (None, 0) };
        st.cell_route(args.start, args.goal, args.costs, |cx, cy| areas.cell_open(cx, cy, area))
    })
}

/// `ai.route(x1, y1, x2, y2, {avoid, avoid_lost, sea})` -> waypoints and the cost; nil: no way
pub(super) fn lua_route(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let s = StateRef::of(l, me_handle);
    let Some(g) = input.command_seat(l) else { return 0 };
    let Some(args) = route_args(l, &g, s) else { return 0 };
    l.charge(5000);
    let (cost, expanded) = route(s, args);
    l.charge(expanded as i64 * 10);
    let Some(cost) = cost else { return 0 };
    // A failed expansion charge leaves the old selection intact. Only
    // plain stack values cross the Lua allocations that publish the route.
    let (w, cells, n) = s.with_mut(UnitsState::route_corners);
    l.create_table(n as c_int + 1, 0);
    let corners = cells[..n]
        .iter()
        .map(|cell| [(cell % w) * DANGER_CELL + DANGER_CELL / 2, (cell / w) * DANGER_CELL + DANGER_CELL / 2]);
    for (k, [x, y]) in corners.chain([args.goal]).enumerate() {
        l.create_table(2, 0);
        l.push_integer(x as i64);
        l.raw_seti(-2, 1);
        l.push_integer(y as i64);
        l.raw_seti(-2, 2);
        l.raw_seti(-2, k as i64 + 1);
    }
    l.push_integer(i64::from(cost));
    2
}

/// `ai.path_len(x1, y1, x2, y2, {sea})` -> the way's length in tiles over the cells (no danger), nil: none
pub(super) fn lua_path_len(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let s = StateRef::of(l, me_handle);
    let Some(g) = input.command_seat(l) else { return 0 };
    let Some(args) = route_args(l, &g, s) else { return 0 };
    l.charge(2000);
    let (cost, expanded) = route(s, Route { costs: RouteCosts::default(), ..args });
    l.charge(expanded as i64 * 10);
    let Some(cost) = cost else { return 0 };
    let len = cost * DANGER_CELL / 10;
    let dx = (args.start[0] - args.goal[0]).abs();
    let dy = (args.start[1] - args.goal[1]).abs();
    let straight = dx.max(dy);
    l.push_integer((if len < straight { straight } else { len }) as i64);
    1
}

/// `ai.gatherers()` counts our live gatherers by resource. With a true
/// argument also return the active resource ID keyed by worker ID.
pub(super) fn lua_gatherers(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    actor!(l, input, me);
    let s = StateRef::of(l, input.player);
    let assignments = l.to_boolean(1);
    let (tested, workers, len) = s.scan(|world, st| {
        st.sorted.clear();
        let mut counts: std::collections::BTreeMap<i32, i32> = std::collections::BTreeMap::new();
        let mut tested: i64 = 0;
        for u in me.units_in(world) {
            tested += 1;
            let Some(c) = u.complex_unit_in(world) else { continue };
            let k = c.class_in(world).map(|class| class.category());
            if u.hit_points() <= 0
                || !matches!(
                    k,
                    Some(EEUnitCategory::kUnitCategoryLandCitizen | EEUnitCategory::kUnitCategoryNavalCitizen)
                )
            {
                continue;
            }
            // The path can put a temporary Move at the front of an ongoing
            // Gather. Count the assignment just as the native resource
            // manager does, without counting future queued jobs.
            let target = crate::units::gather::resource_of_in(world, c.active_goal_id());
            let id = UnitView::from_world_handle(world, target)
                .filter(|unit| unit.valid())
                .map_or(0, |unit| unit.id() as i32);
            if id != 0 {
                *counts.entry(id).or_insert(0) += 1;
                if assignments {
                    st.sorted.push(EeAiUnitsSortEntry { id: u.id() as i32, key: i64::from(id) });
                }
            }
        }
        let workers = st.sorted.len();
        st.sorted.extend(counts.into_iter().map(|(id, n)| EeAiUnitsSortEntry { key: i64::from(n), id }));
        st.used = true;
        (tested, workers, st.sorted.len())
    });
    l.charge(scan_cost(tested, len));
    let push_map = |indices: std::ops::Range<usize>| {
        l.create_table(0, indices.len() as c_int);
        for k in indices {
            let e = s.with(|st| st.sorted[k]);
            l.push_integer(e.key);
            l.raw_seti(-2, e.id as i64);
        }
    };
    push_map(workers..len);
    if assignments {
        push_map(0..workers);
        return 2;
    }
    1
}
