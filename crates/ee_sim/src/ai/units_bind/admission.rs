//! A command's way: its checks, its trace and its end.

use super::*;

pub(super) const COST_COMMAND: i64 = 300;

const COST_ORDERED: i64 = 100;

pub(super) fn refuse(l: LuaCtx<'_>, reason: Refusal) -> i32 {
    units_lua::push_result(l, Some(reason), (0, 0))
}

pub(super) fn accept(l: LuaCtx<'_>, count: i32) -> i32 {
    units_lua::push_result(l, None, (count, 0))
}

fn stats_velocity(c: &UnitView<'_>) -> Option<f32> {
    c.stats().map(|s| s.upgrade().fields.max_velocity)
}

#[derive(Clone, Copy)]
pub(super) enum Test {
    Any,
    Pack(bool),
    Explore,
    Move,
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
        Test::Mobile | Test::Move | Test::Explore => mobile(),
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

/// The regular group commands queue flight goals on both queues of an
/// aircraft in its base. That unit has no map tile until it takes off.
fn can_launch(world: &crate::World, c: &UnitView<'_>, class: Option<ClassView<'_>>, test: Test) -> bool {
    use crate::units::atc::ControllerSlot;
    use ee_data::unit_roles::Role;

    if !matches!(test, Test::Move | Test::Explore | Test::CanAttack | Test::AttackGround) {
        return false;
    }
    let Some(plane) = class.map(|k| &k.unit_class().fields).filter(|f| f.has_role(Role::Airplane)) else {
        return false;
    };
    let Some(traffic) = ControllerSlot::from_type(plane.air_traffic_type) else { return false };
    let Some(base) = c.container_id().and_then(|id| UnitView::from_world_id(world, id)) else {
        return false;
    };
    base.valid()
        && base.is_complex()
        && base.hit_points() > 0
        && base.is_built()
        && !base.complex_fields().is_disabled
        && base.tile_xy().is_some()
        && base.player_id() == c.player_id()
        && base.class_in(world).is_some_and(|k| {
            let fields = &k.unit_class().fields;
            fields.transport_capacity > 0 && ControllerSlot::from_type(fields.air_traffic_type) == Some(traffic)
        })
        && base.complex_fields().cargo.contains(&c.unit_id())
}

/// Filter the live roster, reuse the selection buffer and reserve the
/// step's order budget together. A partial match still admits the order.
fn admit(g: &CommandSeat<'_>, s: StateRef, inside: bool, test: Test) -> Result<(), Refusal> {
    s.scan(|world, st| {
        st.ids2.clear();
        let mut reason = None;
        for &id in &st.ids {
            let unit = g.own_in(world, st, id).map(|c| (c, c.class_in(world)));
            let Some((c, class)) = unit.filter(|(_, class)| !projectile_class(*class)) else {
                reason = reason.or(Some(Refusal::NotOwn));
                continue;
            };
            // Direct attacks validate visibility before the target registry.
            // Keep the existing diagnostic order for bucket-only actors.
            if (!matches!(test, Test::Gate | Test::CanAttack)
                && g.t.header().is_none()
                && world.unit_store.object_of(c.id()) != Some(c.key()))
                || c.complex_fields().is_disabled
                || (!inside && (contained(world, &c) || c.tile_xy().is_none()) && !can_launch(world, &c, class, test))
                || !passes_test(world, &c, class, test)
            {
                reason = reason.or(Some(Refusal::CannotDo));
                continue;
            }
            let cid = c.id() as i32;
            if !st.ids2.contains(&cid) {
                st.ids2.push(cid);
            }
        }
        if st.ids2.is_empty() {
            return Err(reason.unwrap_or(Refusal::BadArgument));
        }
        if !st.within_limits(st.ids2.len() as i32, g.game_time_in(world) as i32) {
            return Err(Refusal::Limit);
        }
        if g.t.header().is_none() {
            match test {
                Test::Explore if world.path_manager.is_none() => return Err(Refusal::CannotDo),
                Test::Pack(on) if !installed_pack(world, g.me.key(), &st.ids2, on) => return Err(Refusal::CannotDo),
                _ => {}
            }
        }
        Ok(())
    })
}

/// `EECPUnitsTraceCmd`: the `next.cmd` line (the FNV-1a of the units' ids)
pub(super) fn trace_cmd(g: &CommandSeat<'_>, s: StateRef, trace: CommandTrace<'_>) {
    trace_selection(g, s, trace, None);
}

/// Direct orders like ImproveUnit have their own subject. They do not
/// populate the selection scratch used by group orders.
pub(super) fn trace_selection(g: &CommandSeat<'_>, s: StateRef, trace: CommandTrace<'_>, direct: Option<&[i32]>) {
    if !s.read(|w, _| g.me.view(w).is_some_and(|p| crate::ai::personality::trace_on(p.player().ai_session()))) {
        return;
    }
    let (hash, first, now, members) = s.read(|world, st| {
        let ids = direct.unwrap_or(&st.ids2);
        let hash = CommandTrace::selection_hash(ids);
        let now = if g.t.header().is_none() { world.saved_physics().game_time as u32 } else { 0 };
        // A receipt alone identifies only the first worker. Capture the
        // admitted group (which can be smaller than the Lua request).
        let group = trace.can_list_workers(ids)
            && ids.iter().any(|&id| {
                g.own_in(world, st, id)
                    .and_then(|u| u.class_in(world))
                    .is_some_and(|c| c.category() == EEUnitCategory::kUnitCategoryLandCitizen)
            });
        (hash, ids.first().copied().unwrap_or(0), now, group.then(|| ids.to_vec()))
    });
    let text = trace.receipt(hash, first);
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
            let part = format!("{} ids={hash:08x} units={list}", trace.verb);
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
        trace_cmd(g, s, CommandTrace::refused(verb, reason, [0, 0]));
        return Err(refuse(l, reason));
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
pub(super) fn done(l: LuaCtx<'_>, g: &CommandSeat<'_>, s: StateRef, verb: &str, args: [i32; 2]) -> i32 {
    let n = ids_len(s);
    trace_cmd(g, s, CommandTrace::accepted(verb, n, args));
    accept(l, n)
}

pub(super) fn begin_selection<'a, 't>(
    l: LuaCtx<'a>,
    input: BindingWorld<'t>,
    test: Test,
    verb: &str,
) -> Result<(CommandSeat<'t>, StateRef<'a>), i32> {
    let Some(g) = input.command_seat(l) else {
        StateRef::of(l, input.player);
        return Err(refuse(l, Refusal::BadArgument));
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
