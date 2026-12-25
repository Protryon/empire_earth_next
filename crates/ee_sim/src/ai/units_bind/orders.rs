//! The commands to units and buildings.

use super::*;

/// `ai.move(ids, x, y, {queue, forced, formation})`
pub(super) fn lua_move(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let (g, s) = match begin_selection(l, input, Test::Mobile, "move") {
        Ok(pair) => pair,
        Err(n) => return n,
    };
    let Some((x, y)) = point_arg(l) else { return refuse(l, Refusal::BadArgument) };
    // A valid grid tile alone cannot service a route.
    match s.read(|world, _| {
        order_tiles(world, &g, &[(x, y)])?;
        Some(g.t.header().is_some() || world.path_manager.is_some())
    }) {
        None => return refuse(l, Refusal::BadArgument),
        Some(false) => {
            trace_cmd(&g, s, CommandTrace::refused("move", Refusal::CannotDo, [x, y]));
            return refuse(l, Refusal::CannotDo);
        }
        Some(true) => {}
    }
    let queue = opt_bool(l, 4, c"queue", false);
    let forced = opt_bool(l, 4, c"forced", false);
    let formation = opt_bool(l, 4, c"formation", false);
    let m = message(
        GameMessageKind::PathTo,
        Execution::Selection,
        &[
            V::F(0.0),
            V::F(x as f32 + 0.5),
            V::F(y as f32 + 0.5),
            V::I(forced as i64),
            V::I(0),
            V::I(queue as i64),
            V::I(formation as i64),
        ],
    );
    run(&g, s, &m, true);
    done(l, &g, s, "move", [x, y])
}

/// `ai.attack(ids, target, {queue})`: the target seen now, or a building the player remembers
pub(super) fn lua_attack(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let (g, s) = match begin_selection(l, input, Test::CanAttack, "attack") {
        Ok(pair) => pair,
        Err(n) => return n,
    };
    let raw = is_int(l, 2).then(|| int_at(l, 2));
    let (id, refusal) = s.read(|world, st| {
        let id = raw.map_or(0, |raw| st.forward_id(raw));
        let Some(target) = g.alive_in(world, id) else { return (id, Some(Refusal::BadArgument)) };
        let gaia = g.gaia_in(world).map(|p| p.key());
        if let Some(p) = target.player_in(world) {
            if p.key() == g.me.key() || (Some(p.key()) != gaia && g.is_ally(&p)) {
                return (id, Some(Refusal::BadArgument));
            }
        }
        let seen = target.tile_xy().is_some() && target.tile_in(world).is_some_and(|tile| g.tile_seen(&tile));
        if !seen && st.memory.get(&id).is_none_or(|r| r.building == 0) {
            return (id, Some(Refusal::NotSeen));
        }
        // An installed order must resolve the same target in the group
        // command roster as it did in the player's bucket. Check this only
        // after visibility, so hidden targets cannot reveal registration.
        if input.header.is_none() && world.unit_store.object_of(id as u32) != Some(target.key()) {
            return (id, Some(Refusal::BadArgument));
        }
        (id, None)
    });
    if let Some(reason) = refusal {
        if reason == Refusal::NotSeen {
            trace_cmd(&g, s, CommandTrace::refused("attack", reason, [id, 0]));
        }
        return refuse(l, reason);
    }
    let queue = opt_bool(l, 3, c"queue", false);
    run(
        &g,
        s,
        &message(GameMessageKind::AttackUnit, Execution::Selection, &[V::I(id as i64), V::I(queue as i64), V::I(0)]),
        true,
    );
    // A short-lived attack can start and finish between movement samples.
    // Include the selected units only in diagnostic path replays. Keep
    // each line under the 639-byte trace limit even for a full selection.
    if !queue {
        let ids = s.read(|world, st| {
            let player = g.me.view(world)?;
            let session = player.player().ai_session();
            (super::super::personality::trace_on(session) && session.inputs().path_trace).then(|| st.ids2.clone())
        });
        if let Some(ids) = ids {
            for members in super::super::trace_line::member_lists(&ids) {
                s.read(|world, _| {
                    super::super::trace_line::TraceSample::from_player(
                        world,
                        g.t.view_in(world).map_or(world.saved_physics().game_time as u32, |v| v.game_time() as u32),
                        g.me.view(world),
                    )
                })
                .write(Some("next"), b"path.attack", members.as_bytes());
            }
        }
    }
    done(l, &g, s, "attack", [id, 0])
}

/// `ai.attack_ground(ids, x, y)`
pub(super) fn lua_attack_ground(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let (g, s) = match begin_selection(l, input, Test::AttackGround, "attack_ground") {
        Ok(pair) => pair,
        Err(n) => return n,
    };
    let Some((x, y)) = point_arg(l).filter(|&point| s.read(|world, _| valid_order_point(world, &g, point))) else {
        return refuse(l, Refusal::BadArgument);
    };
    run(
        &g,
        s,
        &message(GameMessageKind::AttackGround, Execution::Selection, &[V::F(x as f32 + 0.5), V::F(y as f32 + 0.5)]),
        true,
    );
    done(l, &g, s, "attack_ground", [x, y])
}

/// `ai.gather(ids, resource, {queue})`: a resource on an explored tile with some left
pub(super) fn lua_gather(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let (g, s) = match begin_selection(l, input, Test::Citizen, "gather") {
        Ok(pair) => pair,
        Err(n) => return n,
    };
    let id = if is_int(l, 2) { int_at(l, 2) } else { 0 };
    let checked = s.read(|world, _| {
        let Some(target) = g.lookup_in(world, id).filter(|u| u.valid() && u.resource_amount() > 0) else {
            return Err(Refusal::BadArgument);
        };
        if target.tile_xy().is_none() || !target.tile_in(world).is_some_and(|tile| g.tile_explored(&tile)) {
            return Err(Refusal::Unexplored);
        }
        if input.header.is_none() && !crate::units::uu::installed_harvest_target(world, id as u32, target) {
            return Err(Refusal::BadArgument);
        }
        Ok(())
    });
    if let Err(reason) = checked {
        if reason == Refusal::Unexplored {
            trace_cmd(&g, s, CommandTrace::refused("gather", reason, [id, 0]));
        }
        return refuse(l, reason);
    }
    let queue = opt_bool(l, 3, c"queue", false);
    run(
        &g,
        s,
        &message(GameMessageKind::GatherResource, Execution::Selection, &[V::I(id as i64), V::I(queue as i64)]),
        true,
    );
    done(l, &g, s, "gather", [id, 0])
}

/// Claim the newest building or the first pending foundation before
/// releasing the roster used to verify its ownership.
struct ClaimFoundation<'a, 't> {
    game: &'a CommandSeat<'t>,
    state: UnitsStateId,
    unit_type: ClassId,
    tile: [i32; 2],
    above: i32,
}

impl PlayerMutation for ClaimFoundation<'_, '_> {
    type Output = i32;

    fn apply_in(self, world: &mut crate::World) -> i32 {
        let Self { game: g, state, unit_type, tile: [x, y], above } = self;
        let script = state.select_in(world).expect("live UnitsState");
        let mut best = 0;
        for u in g.me.units_in(world) {
            let (ux, uy) = u.tile_or_far();
            let id = u.id() as i32;
            if u.class_in(world).is_some_and(|c| c.unit_type() == unit_type)
                && ux == x as i64
                && uy == y as i64
                && id > above
                && id > best
            {
                best = id;
            }
        }
        let mut k = 0;
        let me = g.me.view(world).expect("registered player");
        while best == 0 && k < me.pending_units_len() {
            // A null pending slot ends the search.
            let Some(u) = UnitView::from_world_handle(world, me.pending_unit_key(k)) else { break };
            let (ux, uy) = u.tile_or_far();
            if u.class_in(world).is_some_and(|c| c.unit_type() == unit_type) && ux == x as i64 && uy == y as i64 {
                best = u.id() as i32;
            }
            k += 1;
        }
        if best != 0 {
            if let Some(id) = g.own_in(world, script, best).and_then(|c| c.unit_id()) {
                state.set_held(world, id, true);
            }
        }
        best
    }
}

/// The unit type that a script names at `i`, by its number or its name.
pub(super) fn class_arg(l: LuaCtx<'_>, s: StateRef, i: i32) -> Option<ClassId> {
    ClassId::from_record(units_lua::class_number(l, i, |name| class_by_name(l, s, name)))
}

/// `ai.build(ids, type, x, y, {queue})` -> ..., the foundation's id: the citizens build it (it is the script's)
pub(super) fn lua_build(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let (g, s) = match begin_selection(l, input, Test::Citizen, "build") {
        Ok(pair) => pair,
        Err(n) => return n,
    };
    let class = class_arg(l, s, 2);
    if !is_int(l, 3) || !is_int(l, 4) {
        return refuse(l, Refusal::BadArgument);
    }
    let (x, y) = (int_at(l, 3), int_at(l, 4));
    // The builder tests the base decision, including for a computer.
    let offer = s.command().execute(|sim_world| {
        crate::units::player::PlayerEdit::run(
            s.command().state().owner,
            g.me_handle.0,
            |edit| {
                let row = class_at(edit.world, class).filter(|c| is_building(c) || host_ops::land_building(c))?;
                let player = edit.world.player_by_handle(g.me_handle.0);
                let tech = edit.world.technology_of(player, row.unit_class());
                let approved = crate::units::player_econ::game::approved_production(
                    edit.world,
                    Some(g.me_handle.0),
                    (tech, Some(known::unit::CITIZEN), 1),
                    true,
                    3,
                    None,
                );
                Some((class?, tech, approved.is_some()))
            },
            sim_world,
        )
    });
    let Some((unit_type, tech, approved)) = offer else { return refuse(l, Refusal::BadArgument) };
    if !approved {
        trace_cmd(&g, s, CommandTrace::refused("build", Refusal::CannotAfford, [unit_type.raw().into(), x]));
        return refuse(l, Refusal::CannotAfford);
    }
    if !s.command().query(|sim_world| host_ops::can_place(g.world_owner(), g.me_handle, unit_type, x, y, sim_world)) {
        trace_cmd(&g, s, CommandTrace::refused("build", Refusal::CannotPlace, [unit_type.raw().into(), x]));
        return refuse(l, Refusal::CannotPlace);
    }
    let before = s.read(|world, _| g.me.units_in(world).map(|u| u.id() as i32).fold(0, i32::max));
    let queue = opt_bool(l, 5, c"queue", false);
    run(
        &g,
        s,
        &message(
            GameMessageKind::BuildUnit,
            Execution::Selection,
            &[V::P(x as f32, y as f32), V::I(TechnologyId::to_record(tech).into()), V::I(queue as i64)],
        ),
        true,
    );
    let new = s.command().submit(ClaimFoundation { game: &g, state: s.ctx, unit_type, tile: [x, y], above: before });
    let n = ids_len(s);
    let refusal = (new == 0).then_some(Refusal::CannotPlace);
    trace_cmd(&g, s, CommandTrace { verb: "build", refusal, count: n, args: [unit_type.raw().into(), new] });
    units_lua::push_result(l, refusal, (if new != 0 { n } else { 0 }, new))
}

/// `ai.repair(ids, target)` and `ai.heal(ids, target)`: an own or allied unit
fn repair_heal(l: LuaCtx<'_>, input: BindingWorld<'_>, heal: bool) -> i32 {
    let verb = if heal { "heal" } else { "repair" };
    let (g, s) = match begin_selection(l, input, if heal { Test::Any } else { Test::Citizen }, verb) {
        Ok(pair) => pair,
        Err(n) => return n,
    };
    let raw = is_int(l, 2).then(|| int_at(l, 2));
    let Some(id) = s.read(|world, state| {
        let id = state.forward_id(raw?);
        let target = g.alive_in(world, id)?;
        if !g.is_ally(&target.player_in(world)?) {
            return None;
        }
        (input.header.is_some() || world.unit_store.object_of(id as u32) == Some(target.key())).then_some(id)
    }) else {
        return refuse(l, Refusal::BadArgument);
    };
    let m = if heal {
        message(GameMessageKind::HealUnit, Execution::Selection, &[V::I(id as i64)])
    } else {
        let queue = opt_bool(l, 3, c"queue", false);
        message(GameMessageKind::RepairUnit, Execution::Selection, &[V::I(id as i64), V::I(queue as i64)])
    };
    run(&g, s, &m, true);
    done(l, &g, s, verb, [id, 0])
}

/// `ai.repair(ids, target)`
pub(super) fn lua_repair(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    repair_heal(l, input, false)
}

/// `ai.heal(ids, target)`
pub(super) fn lua_heal(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    repair_heal(l, input, true)
}

/// `ai.garrison(ids, building)` / `ai.load(ids, transport)`
fn load_into(l: LuaCtx<'_>, input: BindingWorld<'_>, garrison: bool) -> i32 {
    let verb = if garrison { "garrison" } else { "load" };
    let (g, s) = match begin_selection(l, input, Test::Any, verb) {
        Ok(pair) => pair,
        Err(n) => return n,
    };
    let raw = is_int(l, 2).then(|| int_at(l, 2));
    let Some((id, into, before)) = s.scan(|world, state| {
        let id = state.forward_id(raw?);
        let carrier = g.own_in(world, state, id)?;
        let class = carrier.class_in(world)?;
        if !(if garrison { class.unit_class().fields.garrison_capacity > 0 } else { is_transport(&class) }) {
            return None;
        }
        // Boarding resolves a live container by saved ID after the selection
        // is installed. Reject stale links before detaching passengers.
        if input.header.is_none()
            && (world.unit_store.object_of(id as u32) != Some(carrier.key())
                || !carrier.has_tile_node()
                || carrier.tile_in(world).is_none()
                || (!garrison && crate::units::rec::order_terrain(world).is_none()))
        {
            return None;
        }
        state.ids2.retain(|&k| k != id);
        Some((id, carrier.unit_id()?, carrier.cargo_len() as i32))
    }) else {
        return refuse(l, Refusal::BadArgument);
    };
    let kind = if garrison { GameMessageKind::LoadGarrison } else { GameMessageKind::LoadTransport };
    run(&g, s, &message(kind, Execution::Selection, &[V::I(id as i64), V::I(-1), V::I(0)]), true);
    s.update_held(1, true, |_, _, _| Some(into));
    done(l, &g, s, verb, [id, before])
}

/// `ai.garrison(ids, building)`
pub(super) fn lua_garrison(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    load_into(l, input, true)
}

/// `ai.load(ids, transport)`
pub(super) fn lua_load(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    load_into(l, input, false)
}

/// `ai.unload(containers, x, y)`
pub(super) fn lua_unload(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let (g, s) = match begin_selection(l, input, Test::Any, "unload") {
        Ok(pair) => pair,
        Err(n) => return n,
    };
    let Some((x, y)) = point_arg(l) else { return refuse(l, Refusal::BadArgument) };
    let first = s.read(|world, st| {
        if !valid_order_point(world, &g, (x, y)) {
            return Err(Refusal::BadArgument);
        }
        if input.header.is_none() && crate::units::rec::order_terrain(world).is_none() {
            return Err(Refusal::CannotDo);
        }
        Ok(i64::from(st.ids2[0]))
    });
    let first = match first {
        Ok(id) => id,
        Err(reason) => return refuse(l, reason),
    };
    run(
        &g,
        s,
        &message(
            GameMessageKind::UnloadTransport,
            Execution::Selection,
            &[V::I(first), V::I(x as i64), V::I(y as i64)],
        ),
        true,
    );
    done(l, &g, s, "unload", [x, y])
}

// Read each side of the message loop as one snapshot. Executing the
// order can change both the active selection and production queues.
fn queued_at(g: &CommandSeat<'_>, s: StateRef) -> (i64, i32) {
    s.read(|world, state| {
        let mut first = 0;
        let mut count = 0;
        for (index, &id) in state.ids2.iter().enumerate() {
            if let Some(c) = g.own_in(world, state, id) {
                if index == 0 {
                    first = c.id() as i64;
                }
                count += c.build_queue_len() as i32 + i32::from(c.current_research().is_some());
            }
        }
        (first, count)
    })
}

pub(super) fn tech_by_name(l: LuaCtx<'_>, i: i32) -> i32 {
    l.to_cstr(i)
        .map_or(-1, |s| crate::ai::names_db::tech_by_name(&crate::ai::lua_host::session(l), s.to_bytes()) as i32)
}

/// `ai.train(buildings, type, n)` / `ai.research(buildings, tech)`: the queue of the least busy of the buildings
pub(super) fn queue(l: LuaCtx<'_>, input: BindingWorld<'_>, train: bool) -> i32 {
    let verb = if train { "train" } else { "research" };
    let (g, s) = match begin_selection(l, input, Test::Building, verb) {
        Ok(pair) => pair,
        Err(n) => return n,
    };
    let mut tech: i32 = -1;
    if train {
        let ty = class_arg(l, s, 2);
        tech = s.read(|w, _| {
            let player = w.player_by_handle(g.me_handle.0);
            class_at(w, ty).map_or(-1, |c| TechnologyId::to_record(w.technology_of(player, c.unit_class())))
        });
    } else if l.type_of(2) == LUA_TSTRING {
        tech = tech_by_name(l, 2);
    } else if is_int(l, 2) {
        tech = int_at(l, 2);
    }
    let n = if is_int(l, 3) { int_at(l, 3) } else { 1 };
    if tech < 0 || !(1..=5).contains(&n) {
        return refuse(l, Refusal::BadArgument);
    }
    // one building of the same type at a time: the message queues at the selected buildings of the clicked one's type
    let (first, before) = queued_at(&g, s);
    for _ in 0..n {
        run(
            &g,
            s,
            &message(
                GameMessageKind::ResearchTechnology,
                Execution::Selection,
                &[V::I(first), V::I(tech as i64), V::I(0)],
            ),
            false,
        );
    }
    let queued = queued_at(&g, s).1 - before;
    let refusal = (queued <= 0).then_some(Refusal::CannotAfford);
    trace_cmd(&g, s, CommandTrace { verb, refusal, count: queued, args: [tech, n] });
    units_lua::push_result(l, refusal, (queued.max(0), 0))
}

/// `ai.train(buildings, type, n)`
pub(super) fn lua_train(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    queue(l, input, true)
}

/// `ai.research(buildings, tech)`
pub(super) fn lua_research(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    queue(l, input, false)
}

/// `ai.stance(ids, n)`: the behaviour table's index
pub(super) fn lua_stance(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let (g, s) = match begin_selection(l, input, Test::Any, "stance") {
        Ok(pair) => pair,
        Err(n) => return n,
    };
    if !is_int(l, 2) || l.to_integer(2) < 0 {
        return refuse(l, Refusal::BadArgument);
    }
    let index = l.to_integer(2) as u32 as usize;
    if !s.read(|w, _| index < w.data.behavior_count() && w.data.behavior_handle(index) != 0) {
        return refuse(l, Refusal::BadArgument);
    }
    let n = int_at(l, 2);
    run(&g, s, &message(GameMessageKind::SetUnitBehavior, Execution::Selection, &[V::I(n as i64)]), true);
    done(l, &g, s, "stance", [n, 0])
}

/// `ai.stop(ids)`, `ai.explore(ids)`, `ai.delete(ids)`
pub(super) fn plain(l: LuaCtx<'_>, input: BindingWorld<'_>, verb: &'static str) -> i32 {
    let (inside, test, msg, take_them) = match verb {
        "stop" => (false, Test::Any, GameMessageKind::StopActiveGroup, true),
        "explore" => (false, Test::Explore, GameMessageKind::Explore, true),
        _ => (true, Test::Any, GameMessageKind::KillUnit, false),
    };
    let Some(g) = input.command_seat(l) else {
        StateRef::of(l, input.player);
        return refuse(l, Refusal::BadArgument);
    };
    let s = match begin(l, &g, inside, test, verb) {
        Ok(state) => state,
        Err(n) => return n,
    };
    let m = if msg == GameMessageKind::KillUnit {
        message(msg, Execution::Selection, &[V::I(1)])
    } else {
        message(msg, Execution::Selection, &[])
    };
    run(&g, s, &m, take_them);
    done(l, &g, s, verb, [0, 0])
}

/// `ai.stop(ids)`
pub(super) fn lua_stop(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    plain(l, input, "stop")
}

/// `ai.explore(ids)`
pub(super) fn lua_explore(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    plain(l, input, "explore")
}

/// `ai.delete(ids)`
pub(super) fn lua_delete(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    plain(l, input, "delete")
}

enum TargetCommand {
    Rally,
    Cast(i32),
}

struct OrderTarget {
    first: i64,
    count: i32,
    target: i32,
    x: i32,
    y: i32,
}

/// Read plain Lua arguments first, then resolve the spell, selected actor
/// and destination together. Technology refusal precedes visibility refusal.
fn place_or_unit(
    l: LuaCtx<'_>,
    g: &CommandSeat<'_>,
    s: StateRef,
    order: TargetCommand,
) -> Result<OrderTarget, Refusal> {
    let index = match order {
        TargetCommand::Rally => 2,
        TargetCommand::Cast(_) => 3,
    };
    if !is_int(l, index) {
        return Err(Refusal::BadArgument);
    }
    let raw = int_at(l, index);
    let second = is_int(l, index + 1).then(|| int_at(l, index + 1));
    s.read(|world, state| {
        let installed = g.t.header().is_none();
        if let TargetCommand::Cast(tech) = order {
            if tech < 0 {
                return Err(Refusal::BadArgument);
            }
            let node =
                tech_ops::player_node_in(world, &g.me.view(world).expect("registered player"), TechnologyId::new(tech))
                    .ok_or(Refusal::BadArgument)?;
            if installed {
                let data = world.tech().node_data(node).ok_or(Refusal::BadArgument)?;
                let key = crate::tech::calamity_class::ClassKey::Index;
                let class = data.fields.calamity.and_then(|id| world.calamity_classes.class(key(id)));
                if class.is_none_or(|c| c.handle.is_none()) {
                    return Err(Refusal::BadArgument);
                }
            }
        }
        let (target, x, y) = if let Some(y) = second {
            if (installed || matches!(order, TargetCommand::Rally))
                && (raw < 0 || y < 0 || order_tiles(world, g, &[(raw, y)]).is_none())
            {
                return Err(Refusal::BadArgument);
            }
            (-1, raw, y)
        } else {
            let u = g.known_in(world, state, raw).ok_or(Refusal::NotSeen)?.unit;
            if installed && world.unit_store.object_of(u.id()) != Some(u.key()) {
                return Err(Refusal::BadArgument);
            }
            let (x, y) = u.tile_or_far();
            (u.id() as i32, x as i32, y as i32)
        };
        Ok(OrderTarget { first: i64::from(state.ids2[0]), count: state.ids2.len() as i32, target, x, y })
    })
}

/// `ai.rally(buildings, x, y)` or `ai.rally(buildings, target)`
pub(super) fn lua_rally(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let (g, s) = match begin_selection(l, input, Test::Building, "rally") {
        Ok(pair) => pair,
        Err(n) => return n,
    };
    let OrderTarget { first, count: n, target, x, y } = match place_or_unit(l, &g, s, TargetCommand::Rally) {
        Ok(v) => v,
        Err(r) => return refuse(l, r),
    };
    // The named building selects the type within the group.
    let m = message(
        GameMessageKind::SetRallyGoal,
        Execution::Selection,
        &[V::P(x as f32 + 0.5, y as f32 + 0.5), V::I(target as i64), V::I(first), V::I(0)],
    );
    run(&g, s, &m, false);
    trace_cmd(&g, s, CommandTrace::accepted("rally", n, [x, y]));
    accept(l, n)
}

/// `ai.cancel(buildings, type or tech)`: one of it out of their queues
pub(super) fn lua_cancel(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let (g, s) = match begin_selection(l, input, Test::Building, "cancel") {
        Ok(pair) => pair,
        Err(n) => return n,
    };
    let class = (l.type_of(2) == LUA_TSTRING).then(|| class_arg(l, s, 2));
    let (first, selected) = s.read(|world, state| {
        let player = world.player_by_handle(g.me_handle.0);
        let class = class_at(world, class.flatten());
        let tech = class.map(|c| TechnologyId::to_record(world.technology_of(player, c.unit_class())));
        (i64::from(state.ids2[0]), tech)
    });
    let tech = if class.is_some() {
        selected.unwrap_or_else(|| tech_by_name(l, 2))
    } else if is_int(l, 2) {
        int_at(l, 2)
    } else {
        -1
    };
    if tech < 0 {
        return refuse(l, Refusal::BadArgument);
    }
    let m = message(
        GameMessageKind::RemoveTechnology,
        Execution::Selection,
        &[V::I(first), V::I(tech as i64), V::I(0), V::I(0)],
    );
    run(&g, s, &m, false);
    done(l, &g, s, "cancel", [tech, 0])
}

/// `ai.formation(ids, kind)`
pub(super) fn lua_formation(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let (g, s) = match begin_selection(l, input, Test::Mobile, "formation") {
        Ok(pair) => pair,
        Err(n) => return n,
    };
    if !is_int(l, 2) || !(0..=16).contains(&l.to_integer(2)) {
        return refuse(l, Refusal::BadArgument);
    }
    let k = int_at(l, 2);
    run(&g, s, &message(GameMessageKind::ChangeFormation, Execution::Selection, &[V::I(k as i64), V::I(1)]), true);
    done(l, &g, s, "formation", [k, 0])
}

/// The packed and deployed forms of a mobile land unit both use the
/// single-tile constructor. Require real per-player stats for the health copy.
pub(super) fn installed_land_class(
    world: &crate::World,
    owner: &crate::world::Player,
    class: &crate::world::UnitClass,
) -> bool {
    use crate::unit_ids::EEUnitCategory as Category;
    let c = &class.fields;
    class.id() == c.unit_type
        && c.is_complex == 1
        && c.tile_size == 1
        && c.domains == Domains::LAND
        && [
            Category::kUnitCategoryLand,
            Category::kUnitCategoryLandCitizen,
            Category::kUnitCategoryLandMilitaryHero,
            Category::kUnitCategoryLandPriest,
        ]
        .contains(&c.category)
        && crate::scenario::create::installed_class(world, owner, class)
}

pub(super) fn installed_pack(world: &crate::World, player: PlayerHandle, ids: &[i32], pack: bool) -> bool {
    let Some(owner) = world.player_by_handle(player) else { return false };
    let seat = owner.player_id();
    let Some(map) = world.map() else { return false };
    let mut count = 0;
    for &id in ids {
        let Some(handle) = world.unit_store.object_of(id as u32) else { return false };
        let Some(unit) = world.units().get_by_handle(handle) else { return false };
        if unit.complex.is_packed == pack {
            continue;
        }
        let Some(class) = unit.unit.unit_class.and_then(|id| world.class(id)) else { return false };
        let Some(next) = class.links.packed_class.and_then(|id| world.class(id)) else { continue };
        let Some(tile) = unit.rts.tile else { return false };
        let x = i32::from(tile.x);
        let y = i32::from(tile.y);
        if unit.rts.player != Some(seat)
            || unit.unit.complex_unit.and_then(|id| world.units().key_of(id)) != Some(handle)
            || unit.complex.previous_part.is_some()
            || unit.complex.next_part.is_some()
            || unit.complex.is_foundation
            || !unit.complex.cargo.is_empty()
            || !unit.complex.held_units.is_empty()
            || unit.rts.tile_xy != Some([x, y])
            || !map.terrain.is_valid_tile(tile.x.into(), tile.y.into())
            || !map.tile(x.into(), y.into()).is_some_and(|t| t.has_unit(handle))
            || !installed_land_class(world, owner, class)
            || !installed_land_class(world, owner, next)
            || unit.unit.stats.map(Some) != owner.objects.upgrades.get(class.id().index()).copied()
        {
            return false;
        }
        count += 1;
    }
    count > 0 && crate::scenario::create::installed_roster(world, seat, owner, count)
}

/// `ai.pack(ids, on)` and `ai.lock(ids, on)`
fn switch(l: LuaCtx<'_>, input: BindingWorld<'_>, lock: bool) -> i32 {
    let verb = if lock { "lock" } else { "pack" };
    let Some(g) = input.command_seat(l) else {
        StateRef::of(l, input.player);
        return refuse(l, Refusal::BadArgument);
    };
    let on = l.to_boolean(2);
    let s = match begin(l, &g, false, if lock { Test::Gate } else { Test::Pack(on) }, verb) {
        Ok(state) => state,
        Err(n) => return n,
    };
    let msg = if lock { GameMessageKind::LockUnlock } else { GameMessageKind::PackUnpack };
    run(&g, s, &message(msg, Execution::Selection, &[V::I(on as i64)]), !lock);
    done(l, &g, s, verb, [l.to_boolean(2) as i32, 0])
}

/// `ai.pack(ids, on)`
pub(super) fn lua_pack(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    switch(l, input, false)
}

/// `ai.lock(ids, on)`
pub(super) fn lua_lock(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    switch(l, input, true)
}

/// `ai.dropoff(ids, building)` and `ai.farm(ids, granary or farm, {queue})`
fn to_building(l: LuaCtx<'_>, input: BindingWorld<'_>, farm: bool) -> i32 {
    let verb = if farm { "farm" } else { "dropoff" };
    let (g, s) = match begin_selection(l, input, Test::Citizen, verb) {
        Ok(pair) => pair,
        Err(n) => return n,
    };
    let raw = is_int(l, 2).then(|| int_at(l, 2));
    let Some(id) = s.read(|world, state| {
        let id = raw.map_or(0, |id| state.forward_id(id));
        let target = g.own_in(world, state, id)?;
        // Farmers can help finish an unbuilt target. Dropoff requires
        // finished storage. Both issue orders against the same registry.
        if !farm && !target.is_built() {
            return None;
        }
        (input.header.is_some() || crate::units::uu::installed_harvest_target(world, id as u32, target)).then_some(id)
    }) else {
        return refuse(l, Refusal::BadArgument);
    };
    let m = if farm {
        let queue = opt_bool(l, 3, c"queue", false);
        message(GameMessageKind::SmartFarmers, Execution::Selection, &[V::I(id as i64), V::I(queue as i64)])
    } else {
        message(GameMessageKind::DropoffResource, Execution::Selection, &[V::I(id as i64)])
    };
    run(&g, s, &m, true);
    done(l, &g, s, verb, [id, 0])
}

/// `ai.dropoff(ids, building)`
pub(super) fn lua_dropoff(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    to_building(l, input, false)
}

/// `ai.farm(ids, granary or farm, {queue})`
pub(super) fn lua_farm(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    to_building(l, input, true)
}

/// `ai.replant(granary)` -> ok: the granary's missing field foundations laid again
pub(super) fn lua_replant(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let s = StateRef::charged(l, me_handle, COST_COMMAND);
    let Some(g) = input.command_seat(l) else { return refuse(l, Refusal::BadArgument) };
    let raw = is_int(l, 1).then(|| int_at(l, 1));
    let Some((id, allowed)) = s.scan(|world, st| {
        let id = st.forward_id(raw?);
        let c = g.own_in(world, st, id)?;
        let k = c.class_in(world)?.unit_type();
        if !c.is_built() || !c.has_tile_node() || !matches!(k, known::unit::B_GRANARY | known::unit::B_GRANARY_IMPROVED)
        {
            return None;
        }
        if input.header.is_none()
            && (world.unit_store.object_of(id as u32) != Some(c.key())
                || !crate::units::uc_create::FarmPlot::installed(world, Some(c.key()), Some(g.me.key())))
        {
            return None;
        }
        st.ids2.clear();
        st.ids2.push(id);
        Some((id, st.within_limits(1, g.game_time_in(world) as i32)))
    }) else {
        return refuse(l, Refusal::BadArgument);
    };
    if !allowed {
        return refuse(l, Refusal::Limit);
    }
    s.command().execute(|sim_world| {
        case_ops::exec(
            &g,
            s,
            &message(GameMessageKind::ReplantFarms, Execution::AsIs, &[V::I(id as i64)]),
            None,
            sim_world,
        )
    });
    trace_cmd(&g, s, CommandTrace::accepted("replant", 1, [id, 0]));
    accept(l, 1)
}

/// `ai.cast(ids, tech, target)` / `ai.cast(ids, tech, x, y)`: a power or calamity by the first caster that can
pub(super) fn lua_cast(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let (g, s) = match begin_selection(l, input, Test::Any, "cast") {
        Ok(pair) => pair,
        Err(n) => return n,
    };
    let tech = if l.type_of(2) == LUA_TSTRING {
        tech_by_name(l, 2)
    } else if is_int(l, 2) {
        int_at(l, 2)
    } else {
        -1
    };
    let OrderTarget { first, target, x, y, .. } = match place_or_unit(l, &g, s, TargetCommand::Cast(tech)) {
        Ok(v) => v,
        Err(r) => return refuse(l, r),
    };
    let m = message(
        GameMessageKind::CastCalamity,
        Execution::Selection,
        &[V::I(first), V::I(target as i64), V::I(x as i64), V::I(y as i64), V::I(tech as i64)],
    );
    run(&g, s, &m, true);
    done(l, &g, s, "cast", [tech, target])
}

/// `ai.patrol(ids, {{x, y}, ...})`: the mobile units patrol through 2..8 points
pub(super) fn lua_patrol(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let (g, s) = match begin_selection(l, input, Test::Mobile, "patrol") {
        Ok(pair) => pair,
        Err(n) => return n,
    };
    if l.type_of(2) != LUA_TTABLE {
        return refuse(l, Refusal::BadArgument);
    }
    let n = l.raw_len(2) as i32;
    if !(2..=8).contains(&n) {
        return refuse(l, Refusal::BadArgument);
    }
    let mut buffer = [(0, 0); 8];
    let points = &mut buffer[..n as usize];
    for (k, point) in points.iter_mut().enumerate() {
        l.raw_geti(2, k as i64 + 1);
        if l.type_of(-1) != LUA_TTABLE {
            l.pop(1);
            return refuse(l, Refusal::BadArgument);
        }
        l.raw_geti(-1, 1);
        l.raw_geti(-2, 2);
        let ok = is_int(l, -2) && is_int(l, -1);
        if ok {
            *point = (int_at(l, -2), int_at(l, -1));
        }
        l.pop(3);
        if !ok {
            return refuse(l, Refusal::BadArgument);
        }
    }
    let checked = s.read(|world, state| {
        if order_tiles(world, &g, points).is_none() {
            return Err(Refusal::BadArgument);
        }
        if input.header.is_some() {
            return Ok(());
        }
        let Some(map) = world.map() else { return Err(Refusal::BadArgument) };
        if points.iter().any(|&(x, y)| !map.terrain.is_valid_tile(x as u32, y as u32)) {
            return Err(Refusal::BadArgument);
        }
        let seat = g.me.player_id();
        let capacity = crate::units::group::patrol_slots(world, &state.ids2) * n as u32;
        if !crate::scenario::create::installed_path_points(world, seat, capacity) {
            return Err(Refusal::CannotDo);
        }
        Ok(())
    });
    if let Err(reason) = checked {
        return refuse(l, reason);
    }
    for &(x, y) in points.iter() {
        run(&g, s, &message(GameMessageKind::AddPatrolPoint, Execution::Selection, &[V::P(x as f32, y as f32)]), true);
    }
    let first = points[0].0 * 10000 + points[0].1;
    done(l, &g, s, "patrol", [n, first])
}
