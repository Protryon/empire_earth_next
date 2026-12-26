//! The table of functions that a script sees.

use super::*;

// ---------------------------------------------------------------------------------------------------------------
// The registration (EECPUnitsOpen before; lane A, round 3): the `ai` table's functions in the C++ table's order (the
// table's layout in Lua is unchanged), each a closure over the computer player (an integer upvalue)

#[derive(Clone, Copy)]
pub(super) enum Binding {
    Local(fn(LuaCtx<'_>) -> i32),
    World(fn(LuaCtx<'_>, BindingWorld<'_>) -> i32),
}

impl Binding {
    fn call(self, l: LuaCtx<'_>) -> i32 {
        crate::ai::lua_host::with_bindings(l, |l, token| match self {
            Self::Local(f) => f(l),
            Self::World(f) => f(l, BindingWorld::new(l.owner(), token, me_of(l))),
        })
    }
}

pub(super) const UNITS_FUNCTION_COUNT: usize = 102;

pub(super) static UNITS_FUNCTIONS: [(&CStr, Binding); UNITS_FUNCTION_COUNT] = [
    (c"me", Binding::World(lua_me)),
    (c"time", Binding::World(lua_time)),
    (c"players", Binding::World(lua_players)),
    (c"map", Binding::World(lua_map)),
    (c"units", Binding::World(lua_units)),
    (c"unit", Binding::World(lua_unit)),
    (c"get", Binding::World(lua_get)),
    (c"seen", Binding::World(lua_seen)),
    (c"memory", Binding::World(lua_memory)),
    (c"resources", Binding::World(lua_resources)),
    (c"tile", Binding::World(lua_tile)),
    (c"class", Binding::World(more::lua_class)),
    (c"can_hurt", Binding::World(more::lua_can_hurt)),
    (c"wonders", Binding::World(more::lua_wonders)),
    (c"events", Binding::Local(lua_events)),
    (c"can_place", Binding::World(more::lua_can_place)),
    (c"reach", Binding::Local(lua_reach)),
    (c"strength", Binding::World(lua_strength)),
    (c"move", Binding::World(lua_move)),
    (c"attack", Binding::World(lua_attack)),
    (c"attack_ground", Binding::World(lua_attack_ground)),
    (c"gather", Binding::World(lua_gather)),
    (c"build", Binding::World(lua_build)),
    (c"repair", Binding::World(lua_repair)),
    (c"garrison", Binding::World(lua_garrison)),
    (c"load", Binding::World(lua_load)),
    (c"unload", Binding::World(lua_unload)),
    (c"train", Binding::World(lua_train)),
    (c"research", Binding::World(lua_research)),
    (c"stance", Binding::World(lua_stance)),
    (c"stop", Binding::World(lua_stop)),
    (c"explore", Binding::World(lua_explore)),
    (c"delete", Binding::World(lua_delete)),
    (c"take", Binding::World(lua_take)),
    (c"release", Binding::World(lua_release)),
    (c"reflex", Binding::Local(lua_reflex)),
    (c"test_spawn", Binding::World(more::lua_test_spawn)),
    (c"test_town", Binding::World(lua_test_town)),
    (c"danger", Binding::Local(lua_danger)),
    (c"danger_box", Binding::Local(lua_danger_box)),
    (c"mark", Binding::World(lua_mark)),
    (c"route", Binding::World(lua_route)),
    (c"find_site", Binding::World(lua_find_site)),
    (c"heal", Binding::World(lua_heal)),
    (c"rally", Binding::World(lua_rally)),
    (c"cancel", Binding::World(lua_cancel)),
    (c"improve", Binding::World(more::lua_improve)),
    (c"improve_cost", Binding::World(more::lua_improve_cost)),
    (c"formation", Binding::World(lua_formation)),
    (c"pack", Binding::World(lua_pack)),
    (c"dropoff", Binding::World(lua_dropoff)),
    (c"farm", Binding::World(lua_farm)),
    (c"cast", Binding::World(lua_cast)),
    (c"replant", Binding::World(lua_replant)),
    (c"path_len", Binding::World(lua_path_len)),
    (c"drop_site", Binding::World(lua_drop_site)),
    (c"shore", Binding::World(lua_shore)),
    (c"water_sites", Binding::World(more::lua_water_sites)),
    (c"area", Binding::World(more::lua_area)),
    (c"garrison_fill", Binding::World(more::lua_garrison_fill)),
    (c"enemy_force", Binding::World(lua_enemy_force)),
    (c"player_file", Binding::World(lua_player_file)),
    (c"area_point", Binding::Local(more::lua_area_point)),
    (c"forest_point", Binding::World(more::lua_forest_point)),
    (c"hill_point", Binding::World(more::lua_hill_point)),
    (c"choke_point", Binding::World(more::lua_choke_point)),
    (c"wall_path", Binding::World(more::lua_wall_path)),
    (c"wall_route", Binding::World(more::lua_wall_route)),
    (c"wall_route_result", Binding::World(more::lua_wall_route_result)),
    (c"wall_line", Binding::Local(more::lua_wall_line)),
    (c"wall_stretches", Binding::World(more::lua_wall_stretches)),
    (c"enemy_near", Binding::World(more::lua_enemy_near)),
    (c"unexplored", Binding::World(more::lua_unexplored)),
    (c"config", Binding::Local(lua_config)),
    (c"used", Binding::Local(more::lua_used)),
    (c"wall", Binding::World(lua_wall)),
    (c"gate", Binding::World(more::lua_gate)),
    (c"lock", Binding::World(lua_lock)),
    (c"tribute", Binding::World(more::lua_tribute)),
    (c"trade", Binding::World(more::lua_trade)),
    (c"diplomacy", Binding::World(more::lua_diplomacy)),
    (c"resign", Binding::World(more::lua_resign)),
    (c"patrol", Binding::World(lua_patrol)),
    (c"tuning", Binding::World(more::lua_tuning)),
    (c"techs", Binding::World(more::lua_techs)),
    (c"epoch", Binding::World(more::lua_epoch)),
    (c"gatherers", Binding::World(lua_gatherers)),
    (c"place", Binding::World(more::lua_place)),
    (c"site_blocked", Binding::World(more::lua_site_blocked)),
    (c"build_unsafe", Binding::World(more::lua_build_unsafe)),
    (c"request_help", Binding::World(more::lua_request_help)),
    (c"llm", Binding::World(more::lua_llm)),
    (c"say", Binding::Local(more::unsupported_identity)),
    (c"chat", Binding::Local(more::lua_chat)),
    (c"name", Binding::Local(more::unsupported_identity)),
    (c"color", Binding::Local(more::unsupported_identity)),
    (c"civ", Binding::Local(more::unsupported_identity)),
    (c"difficulty", Binding::World(more::lua_difficulty)), // port
    (c"tech_allowed", Binding::World(more::lua_tech_allowed)),
    (c"test_tile", Binding::World(lua_test_tile)),
    (c"stock", Binding::World(more::lua_stock)),
    (c"damage", Binding::World(more::lua_damage)),
];

pub(super) struct Untraced<const K: usize>;

impl<const K: usize> Callback for Untraced<K> {
    fn invoke(l: Context<'_>) -> i32 {
        let (_, f) = UNITS_FUNCTIONS[K];
        f.call(LuaCtx::new(l)) as c_int
    }
}

/// TEST ONLY (EE_AI_BINDING_TRACE, binding_trace.rs): each binding's arguments and results, the port's golden
pub(super) struct Traced<const K: usize>;

impl<const K: usize> Callback for Traced<K> {
    fn invoke(l: Context<'_>) -> i32 {
        let ctx = LuaCtx::new(l);
        let (name, f) = UNITS_FUNCTIONS[K];
        let session = crate::ai::lua_host::session(ctx);
        crate::ai::binding_trace::trace_enter(&session, ctx, name);
        drop(session);
        let n = f.call(ctx) as c_int;
        crate::ai::binding_trace::trace_leave(&crate::ai::lua_host::session(ctx), ctx, name, n);
        n
    }
}
