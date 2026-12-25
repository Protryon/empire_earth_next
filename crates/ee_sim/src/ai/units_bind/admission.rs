//! A command's way: its checks, its trace and its end.

use super::*;

// the refusal reasons (`CmdReason`; units_lua.rs REASON_NAMES)
pub(super) const OK: i32 = 0;

pub(super) const BAD_ARGUMENT: i32 = 1;

const NOT_OWN: i32 = 2;

pub(super) const NOT_SEEN: i32 = 3;

pub(super) const UNEXPLORED: i32 = 4;

pub(super) const CANNOT_PLACE: i32 = 5;

pub(super) const CANNOT_AFFORD: i32 = 6;

pub(super) const CANNOT_DO: i32 = 7;

pub(super) const LIMIT: i32 = 8;

const REASON_TEXT: [&str; 11] = [
    "none",
    "bad_argument",
    "not_own",
    "not_seen",
    "unexplored",
    "cannot_place",
    "cannot_afford",
    "cannot_do",
    "limit",
    "full",
    "not_in_epoch",
];

pub(super) const COST_COMMAND: i64 = 300;

const COST_ORDERED: i64 = 100;

pub(super) fn result(l: LuaCtx<'_>, reason: i32, count: i32, id: i32) -> i32 {
    units_lua::push_result(l, reason, (count, id))
}

fn stats_velocity(c: &UnitView<'_>) -> Option<f32> {
    c.stats().map(|s| s.upgrade().fields.max_velocity)
}

#[derive(Clone, Copy)]
pub(super) enum Test {
    Any,
    Pack(bool),
    Explore,
    Mobile,
    CanAttack,
    AttackGround,
    Citizen,
    Building,
    Gate,
}

fn passes_test(world: &crate::World, c: &UnitView<'_>, class: Option<ClassView<'_>>, t: Test) -> bool {
    let mobile = || !class.is_some_and(|k| is_building(&k)) && stats_velocity(c).is_some_and(|v| v > 0.0);
    match t {
        Test::Any | Test::Pack(_) => true,
        Test::Mobile | Test::Explore => mobile(),
        Test::CanAttack | Test::AttackGround => {
            // A missile base can also attack while holding its ICBM.
            mobile()
                || armed(c)
                || (0..c.cargo_len()).any(|i| {
                    c.cargo_id(i)
                        .and_then(|id| UnitView::from_world_id(world, id))
                        .and_then(|cargo| cargo.class_in(world))
                        .is_some_and(|k| k.family() == known::family::ICBM)
                })
        }
        Test::Citizen => class.is_some_and(|k| {
            matches!(k.category(), EEUnitCategory::kUnitCategoryLandCitizen | EEUnitCategory::kUnitCategoryNavalCitizen)
        }),
        Test::Building => class.is_some_and(|k| is_building(&k)) && c.is_built(),
        Test::Gate => {
            use crate::units::kinds::{class_kinds_of, ClassKinds};
            class.is_some_and(|k| class_kinds_of(k.category()).is(ClassKinds::GATE))
        }
    }
}

/// Filter the live roster, reuse the selection buffer and reserve the
/// step's order budget together. A partial match still admits the order.
fn admit(g: &CommandSeat<'_>, s: StateRef, inside: bool, test: Test) -> Result<(), i32> {
    s.scan(|world, st| {
        st.ids2.clear();
        let mut reason = OK;
        for &id in &st.ids {
            let unit = g.own_in(world, st, id).map(|c| (c, c.class_in(world)));
            let Some((c, class)) = unit.filter(|(_, class)| !projectile_class(*class)) else {
                if reason == OK {
                    reason = NOT_OWN;
                }
                continue;
            };
            // Direct attacks validate visibility before the target registry.
            // Keep the existing diagnostic order for bucket-only actors.
            if (!matches!(test, Test::Gate | Test::CanAttack)
                && g.t.header().is_none()
                && world.unit_store.object_of(c.id() as u32) != Some(c.key()))
                || c.complex_fields().is_disabled
                || (!inside && (contained(world, &c) || c.tile_xy().is_none()))
                || !passes_test(world, &c, class, test)
            {
                if reason == OK {
                    reason = CANNOT_DO;
                }
                continue;
            }
            let cid = c.id() as i32;
            if !st.ids2.contains(&cid) {
                st.ids2.push(cid);
            }
        }
        if st.ids2.is_empty() {
            return Err(if reason == OK { BAD_ARGUMENT } else { reason });
        }
        if !st.within_limits(st.ids2.len() as i32, g.game_time_in(world) as i32) {
            return Err(LIMIT);
        }
        if g.t.header().is_none() {
            match test {
                Test::Explore if world.path_manager.is_none() => return Err(CANNOT_DO),
                Test::Pack(on) if !installed_pack(world, g.me.key(), &st.ids2, on) => return Err(CANNOT_DO),
                _ => {}
            }
        }
        Ok(())
    })
}

/// `EECPUnitsTraceCmd`: the `next.cmd` line (the FNV-1a of the units' ids)
pub(super) fn trace_cmd(g: &CommandSeat<'_>, s: StateRef, verb: &str, reason: i32, count: i32, a: i32, b: i32) {
    if !s.read(|w, _| g.me.view(w).is_some_and(|p| crate::ai::personality::trace_on(p.player().ai_session()))) {
        return;
    }
    let (hash, first, now, members) = s.read(|world, st| {
        let mut hash: u32 = 2166136261;
        for &id in &st.ids2 {
            hash = (hash ^ id as u32).wrapping_mul(16777619);
        }
        let now = if g.t.header().is_none() { world.saved_physics().game_time as u32 } else { 0 };
        // A receipt alone identifies only the first worker. Capture the
        // admitted group (which can be smaller than the Lua request).
        let group = reason == OK
            && count > 1
            && count as usize == st.ids2.len()
            && matches!(verb, "move" | "attack" | "stop" | "gather" | "build" | "repair" | "wall" | "garrison")
            && st.ids2.iter().any(|&id| {
                g.own_in(world, st, id)
                    .and_then(|u| u.class_in(world))
                    .is_some_and(|c| c.category() == EEUnitCategory::kUnitCategoryLandCitizen)
            });
        (hash, st.ids2.first().copied().unwrap_or(0), now, group.then(|| st.ids2.clone()))
    });
    let text = format!(
        "{verb} n={count} a={a} b={b} ids={:08x} first={} result={} reason={}",
        hash as u64 & 0xffff_ffff,
        first,
        if reason == OK { "ok" } else { "refused" },
        REASON_TEXT[reason as usize]
    );
    let sample = || {
        s.read(|w, _| {
            super::super::trace_line::TraceSample::from_player(
                w,
                g.t.view_in(w).map_or(now, |v| v.game_time() as u32),
                g.me.view(w),
            )
        })
    };
    if let Some(ids) = members {
        for list in super::super::trace_line::member_lists(&ids) {
            let part = format!("{verb} ids={hash:08x} units={list}");
            sample().write(Some("next"), b"next.members", part.as_bytes());
        }
    }
    sample().write(Some("next"), b"next.cmd", text.as_bytes());
}

/// `EECPUnitsRun`: the message run for the player on the units of `ids2` (the selection), which it takes
pub(super) fn run(g: &CommandSeat<'_>, s: StateRef, m: &EeAiUnitsMessage, take_them: bool) {
    s.command().execute(|sim_world| case_ops::exec(g, s, m, Some(CommandSelection::new(s.ctx, take_them)), sim_world));
}

/// Only the plain ID array crosses Lua reads. Publish the input and
/// used flag before charging. A budget error must leave the old selection intact.
pub(super) fn begin<'a>(
    l: LuaCtx<'a>,
    g: &CommandSeat<'_>,
    inside: bool,
    test: Test,
    verb: &str,
) -> Result<StateRef<'a>, i32> {
    let (s, count) = StateRef::with_ids(l, g.me_handle);
    l.charge(COST_COMMAND + count as i64 * COST_ORDERED);
    if let Err(reason) = admit(g, s, inside, test) {
        trace_cmd(g, s, verb, reason, 0, 0, 0);
        return Err(result(l, reason, 0, 0));
    }
    Ok(s)
}

pub(super) fn point_arg(l: LuaCtx<'_>) -> Option<(i32, i32)> {
    if !is_int(l, 2) || !is_int(l, 3) {
        return None;
    }
    let (x, y) = (int_at(l, 2), int_at(l, 3));
    (x >= 0 && y >= 0).then_some((x, y))
}

// Terrain orders sample the mesh. The installed rectangular grid can
// include cells outside the playable diamond.
pub(super) fn valid_order_point(world: &crate::World, g: &CommandSeat<'_>, (x, y): (i32, i32)) -> bool {
    order_tiles(world, g, &[(x, y)]).is_some()
        && (g.t.header().is_some() || world.map().is_some_and(|m| m.terrain.is_valid_tile(x as u32, y as u32)))
}

pub(super) fn ids_len(s: StateRef) -> i32 {
    s.with(|st| st.ids2.len() as i32)
}

/// The usual end: the trace line, then ok with the units' count
pub(super) fn done(l: LuaCtx<'_>, g: &CommandSeat<'_>, s: StateRef, verb: &str, a: i32, b: i32) -> i32 {
    let n = ids_len(s);
    trace_cmd(g, s, verb, OK, n, a, b);
    result(l, OK, n, 0)
}

pub(super) fn begin_selection<'a, 't>(
    l: LuaCtx<'a>,
    input: BindingWorld<'t>,
    test: Test,
    verb: &str,
) -> Result<(CommandSeat<'t>, StateRef<'a>), i32> {
    let Some(g) = input.command_seat(l) else {
        StateRef::of(l, input.player);
        return Err(result(l, BAD_ARGUMENT, 0, 0));
    };
    let state = begin(l, &g, false, test, verb)?;
    Ok((g, state))
}

pub(super) fn order_tiles(world: &crate::World, g: &CommandSeat<'_>, tiles: &[(i32, i32)]) -> Option<MapHandle> {
    let map = match g.t.view_in(world) {
        Some(view) => view.in_arena(world).map()?,
        None => crate::world::MapView::from_map(crate::units::rec::MapSource::Order.select(world)?),
    };
    for &(x, y) in tiles {
        map.tile(i64::from(x), i64::from(y))?;
    }
    map.key()
}
