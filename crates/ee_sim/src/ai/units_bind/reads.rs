//! What a script reads of the world: players, units, resources, tiles.

use super::*;
use crate::ai::units_events::pending_upgrade;
use crate::unit_ids::EEUnitActionID;

/// `ai.me()`
pub(super) fn lua_me(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    l.push_integer(input.actor(l).map_or(0, |me| i64::from(me.player_id().raw())));
    1
}

/// `ai.time()`
pub(super) fn lua_time(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    l.push_integer(input.time(l) as i64);
    1
}

/// `ai.players()`
pub(super) fn lua_players(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let Some(g) = input.command_seat(l) else {
        StateRef::of(l, input.player);
        l.push_nil();
        return 1;
    };
    let me = g.me;
    let s = StateRef::charged(l, input.player, COST_CALL + 16 * COST_RECORD / 10);
    l.new_table();
    let mut n: i64 = 0;
    use crate::app::teams_ffi::Allies;
    let (players, present, allies, alive, teams) = s.read(|world, _| {
        let players = input.players_in(world);
        let present = players.map(|p| p.is_some());
        let allies =
            players.map(|p| Some(Allies::read(&world.teams, p.filter(|p| !p.observer())?.player_id(), &present, 0)));
        let alive = players.map(|p| p.is_some_and(|p| p.first_unit_in(world).is_some()));
        let teams = allies.iter().flatten().any(|page| page.more).then(|| world.teams.clone());
        let seat = g.read_in(world).expect("registered player");
        let players = players.map(|p| {
            p.map(|other| {
                (
                    other.player_id(),
                    other.key() == me.key(),
                    me.allied(&other),
                    other.enemy(me.player_id().index()) != 0,
                    seat.human_controller(&other),
                    l.copy_bytes(other.player().names.name.bytes()),
                    other.color(),
                )
            })
        });
        (players, present, allies, alive, teams)
    });
    // Overflow pages belong to this call only. A later diplomacy order can
    // change the roster before the same Lua turn queries players again.
    let extended = teams.is_some();
    crate::ai::lua_host::stage_player_teams(l, teams);
    for ((player, list), alive) in players.into_iter().zip(allies).zip(alive) {
        let (Some(other), Some(mut page)) = (player, list) else { continue };
        let (seat, mine, ally, hostile, human, name, color) = other;
        l.new_table();
        set_int(l, c"id", seat.raw().into());
        set_bool(l, c"me", mine);
        set_bool(l, c"ally", !mine && ally);
        set_bool(l, c"enemy", !ally);
        set_bool(l, c"hostile", !mine && hostile);
        l.new_table();
        let mut na = 0;
        loop {
            for slot in page.slots.into_iter().take_while(|&id| id != 0) {
                l.push_integer(i64::from(slot));
                na += 1;
                l.raw_seti(-2, na);
            }
            if !page.more {
                break;
            }

            page = crate::ai::lua_host::player_allies(l, seat, &present, na as usize);
        }
        l.set_field(-2, c"allies");
        set_bool(l, c"alive", alive);
        set_bool(l, c"human", human);
        // the displayed name (the persona's, the human's, the engine's; "" when none): what a line's {them} fills with
        l.push_bytes(if name.contains(&0) { b"" } else { name });
        l.set_field(-2, c"name");
        // the player's colour as the UI draws it (0..255; personas.lua keeps them distinct)
        set_int(l, c"color_r", (color[0] * 255.0 + 0.5) as i32);
        set_int(l, c"color_g", (color[1] * 255.0 + 0.5) as i32);
        set_int(l, c"color_b", (color[2] * 255.0 + 0.5) as i32);
        n += 1;
        l.raw_seti(-2, n);
    }
    if extended {
        crate::ai::lua_host::stage_player_teams(l, None);
    }
    1
}

/// `ai.map()`
pub(super) fn lua_map(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let s = StateRef::charged(l, input.player, COST_CALL);
    l.new_table();
    let (w, h) = s.read(|world, _| {
        if input.header.is_some() || !l.standalone() {
            return host_ops::map_size(world, input.map_in(world).is_some());
        }
        installed_extent(world)
    });
    set_int(l, c"width", w);
    set_int(l, c"height", h);
    1
}

/// `ai.units(filter)`
pub(super) fn lua_units(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    actor!(l, input, me);
    let s = StateRef::of(l, input.player);
    let f = read_filter(l, s, 1);
    let mut tested: i64 = 0;
    let len = s.list(|world, st, sorted| {
        for u in me.units_in(world) {
            tested += 1;
            // An upgrading unit still occupies its original roster slot.
            // Filter by the living replacement, and return the usable ID.
            let id = u.id() as i32;
            let u = pending_upgrade(world, me.key(), u).unwrap_or(u);
            // The filter's type or category turns most units away, before their other records are read.
            let class = u.class_in(world);
            let Some(key) = passes(&u, &f, class, || u.tile_xy().is_some() && u.tile_in(world).is_some()) else {
                continue;
            };
            if !(u.hit_points() > 0) || !u.valid() || projectile_class(class) {
                continue;
            }
            let Some(c) = u.complex_unit_in(world) else { continue };
            let activity = (f.idle >= 0 || f.action.is_some())
                .then(|| action(&c, contained(world, &c), c.class_in(world), || c.goal_in(world)));
            if f.idle >= 0 && (activity == Some(c"idle")) as c_int != f.idle {
                continue;
            }
            if f.built >= 0 && c.is_built() as c_int != f.built {
                continue;
            }
            if let Some(held) = f.held {
                if (held == c"lua") != st.held.contains(&id) {
                    continue;
                }
            }
            if let Some(act) = f.action {
                if Some(act) != activity {
                    continue;
                }
            }
            sorted.push(EeAiUnitsSortEntry { key, id });
        }
        sorted.len()
    });
    push_sorted(l, s, scan_cost(tested, len), f.limit);
    1
}

/// `ai.seen(filter)`
pub(super) fn lua_seen(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    actor!(l, input, me);
    let s = StateRef::of(l, input.player);
    let f = read_filter(l, s, 1);
    let mut tested: i64 = 0;
    let len = s.list(|world, _, sorted| {
        let players =
            input.view(world).map_or(crate::ids::PlayerId::MAX_SLOTS as u64, |view| view.num_players().min(64));
        let gaia = match input.view(world) {
            Some(view) => view.in_arena(world).player(0),
            None => installed_player(world, 0),
        }
        .map(|player| player.key());
        for p in 1..players {
            let Some(other) = installed_player(world, p as usize) else { continue };
            if other.key() == me.key() || (f.player >= 0 && p as i32 != f.player) {
                continue;
            }
            if f.enemy >= 0 && (!me.allied(&other)) as c_int != f.enemy {
                continue;
            }
            for u in other.units_in(world) {
                tested += 1;
                let class = u.class_in(world);
                let tile = || u.tile_xy().and_then(|_| u.tile_in(world));
                let Some(key) = passes(&u, &f, class, || tile().is_some()) else { continue };
                if !(u.hit_points() > 0) || projectile_class(class) {
                    continue;
                }
                let Some(c) = u.complex_unit_in(world) else { continue };
                if contained(world, &c) {
                    continue;
                }
                let shared = u
                    .player_in(world)
                    .is_some_and(|owner| owner.key() == me.key() || (Some(owner.key()) != gaia && me.allied(&owner)));
                if !shared && !tile().is_some_and(|t| me.tile_seen(&t)) {
                    continue;
                }
                sorted.push(EeAiUnitsSortEntry { key, id: u.id() as i32 });
            }
        }
        sorted.len()
    });
    push_sorted(l, s, scan_cost(tested, len), f.limit);
    1
}

struct ResourceList<'a, 't> {
    state: UnitsStateId,
    game: &'a CommandSeat<'t>,
    filter: EeAiUnitsFilter<'a>,
    room: bool,
}

impl PlayerMutation for ResourceList<'_, '_> {
    type Output = (i64, usize);

    fn apply_in(self, world: &mut crate::World) -> Self::Output {
        let Self { state, game: g, filter: f, room } = self;
        let mut sorted =
            std::mem::take(&mut world.ai_units_states_mut().get_mut(state).expect("live UnitsState").sorted);
        sorted.clear();
        let mut tested = 0;
        if let Some(gaia) = g.gaia_in(world) {
            let counts = room.then(|| {
                super::super::next_game::Assignments::collect(world, g.me.view(world).expect("registered player"))
            });
            let mut scan = crate::ai::next_scan::Scan::new(&gaia);
            let gaia = Some(gaia.key());
            while let Some(u) = (&mut scan).select_in(world).and_then(|mut walk| walk.next()) {
                tested += 1;
                if !g.is_resource(&u, u.player_in(world), gaia)
                    || u.tile_xy().is_none()
                    || !u.tile_in(world).is_some_and(|tile| g.tile_explored(&tile))
                    || (f.kind >= 0 && u.resource_type().stock_index() != f.kind)
                {
                    continue;
                }
                let Some(key) = passes(&u, &f, u.class_in(world), || true) else { continue };
                let (handle, id) = (u.key(), u.id() as i32);
                if counts.as_ref().is_some_and(|a| !a.has_room(world, g.me_handle, g.mining_limit(), handle)) {
                    continue;
                }
                sorted.push(EeAiUnitsSortEntry { key, id });
            }
        }
        let st = world.ai_units_states_mut().get_mut(state).expect("live UnitsState");
        st.sorted = sorted;
        st.used = true;
        (tested, st.sorted.len())
    }
}

/// A resource's assigned workers, and whether it has room for another.
fn resource_workers(world: &mut crate::World, g: &CommandSeat<'_>, resource: UnitHandle) -> (i32, bool) {
    let me = g.me.view(world).expect("registered player");
    let counts = super::super::next_game::Assignments::for_resource(world, me, resource);
    (counts.count(resource), counts.has_room(world, g.me_handle, g.mining_limit(), resource))
}

/// `ai.resources(filter)`
pub(super) fn lua_resources(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let Some(g) = input.command_seat(l) else {
        StateRef::of(l, input.player);
        l.push_nil();
        return 1;
    };
    let s = StateRef::of(l, input.player);
    let filter = read_filter(l, s, 1);
    let limit = filter.limit;
    let room = opt_bool(l, 1, c"has_room", false);
    let (tested, len) = s.command().submit(ResourceList { state: s.ctx, game: &g, filter, room });
    push_sorted(l, s, scan_cost(tested, len), limit);
    1
}

/// Scalar results may cross Lua calls. Goal callbacks resolve their unit
/// again because a callback may change the owning arena.
pub(super) struct UnitReport {
    handle: UnitHandle,
    id: i32,
    tile: (i64, i64),
    gaia: Option<PlayerHandle>,
    hp: i32,
    stats: Option<[i32; 5]>,
    armed: bool,
    resource_kind: usize,
    amount: i32,
    player: i32,
    type_name: TypeName,
    category: &'static CStr,
    resource: bool,
    complex: Option<ComplexReport>,
}

struct ComplexReport {
    handle: UnitHandle,
    position: [i32; 2],
    power: Option<(i32, i32)>,
    built: bool,
    building: bool,
    pending: bool,
    action: &'static CStr,
    repair: Option<i32>,
    relation: Relation,
}

enum Relation {
    Own,
    Ally,
    Other,
}

impl<'t> CommandSeat<'t> {
    /// The worker is already hammering a finished building. Walking to the
    /// site, a queued order and a foundation all keep their usual privacy.
    fn visible_repair(&self, world: &crate::World, state: &UnitsState, worker: &UnitView<'_>) -> Option<i32> {
        if worker.command_type() != EEUnitActionID::kActionRepairBuilding {
            return None;
        }
        let target = crate::units::build::active_target_in(world, worker)?;
        let id = target.id() as i32;
        let known = self.known_in(world, state, id)?.unit;
        (known.key() == target.key()
            && known.class_in(world).is_some_and(|class| is_building(&class))
            && known.complex_unit_in(world)?.is_built())
        .then_some(id)
    }

    /// Keep this bridge local to reads. A pending unit has no ID the
    /// command path can use yet, and enemies still use normal sight.
    fn observed_in<'w>(&self, world: &'w crate::World, state: &UnitsState, id: i32) -> Option<(i32, KnownUnit<'w>)> {
        if let Some(record) = self.known_in(world, state, id) {
            return Some((record.unit.id() as i32, record));
        }
        if crate::app::active::queued_swaps(world).is_empty() {
            return None;
        }
        let id = state.forward_id(id);
        let unit = pending_upgrade(world, self.me.key(), self.lookup_in(world, id)?)?;
        if projectile_class(Some(unit.class_in(world)?)) {
            return None;
        }
        Some((id, KnownUnit { unit, gaia: self.gaia_in(world).map(|p| p.key()) }))
    }

    fn report_in(&self, world: &crate::World, state: &UnitsState, id: i32) -> Option<UnitReport> {
        let (id, record) = self.observed_in(world, state, id)?;
        let u = &record.unit;
        let owner = u.player_in(world);
        let class = u.class_in(world)?;
        let resource = self.is_resource(u, owner, record.gaia);
        let stats = (!resource).then(|| u.stats()).flatten();
        let complex = u.complex_unit_in(world).map(|c| {
            let relation = match owner {
                Some(p) if p.key() == self.me.key() => Relation::Own,
                None if self.pending_in(world, u.id() as i32).is_some() => Relation::Own,
                Some(p) if Some(p.key()) != record.gaia && self.is_ally(&p) => Relation::Ally,
                _ => Relation::Other,
            };
            let class = c.class_in(world);
            let building = class.is_some_and(|k| is_building(&k));
            let pending = building && !c.is_built() && (u.tile_xy().is_none() || u.tile_in(world).is_none());
            let action = action(&c, contained(world, &c), class, || c.goal_in(world));
            let repair = if matches!(relation, Relation::Other) && action == c"build" {
                self.visible_repair(world, state, &c)
            } else {
                None
            };
            let at = c.location();
            let power = stats.as_ref().and_then(|st| {
                let maximum = st.power() as i32;
                (maximum > 0 && matches!(relation, Relation::Own)).then(|| (c.power() as i32, maximum))
            });
            ComplexReport {
                handle: c.key(),
                position: [centi(at[0]), centi(at[1])],
                power,
                built: c.is_built(),
                building,
                pending,
                action,
                repair,
                relation,
            }
        });
        Some(UnitReport {
            player: owner.map_or(0, |p| p.id() as i32),
            type_name: TypeName::read(state, class.unit_type().raw() as i32),
            category: category_class(&class, u.resource_amount() > 0),
            resource,
            complex,
            handle: u.key(),
            id,
            tile: u.tile_or_far(),
            gaia: record.gaia,
            hp: u.hit_points() as i32,
            stats: stats.map(|st| {
                [
                    st.max_hit_points() as i32,
                    um::lrintf(attack_of(&st)) as i32,
                    centi(st.range()),
                    centi(st.upgrade().fields.line_of_sight),
                    centi(st.upgrade().fields.max_velocity),
                ]
            }),
            armed: !resource && armed(u),
            resource_kind: if resource { u.resource_type().stock_index() as usize } else { 0 },
            amount: u.resource_amount() as i32,
        })
    }
}

macro_rules! unit_fields {
    ($($name:ident $key:literal),* $(,)?) => {
        /// A unit record's fields, in the order the script's table is filled.
        #[derive(Clone, Copy, PartialEq, Eq)]
        pub(super) enum Field {
            $($name),*
        }
        impl Field {
            const ALL: &[(Field, &CStr)] = &[$((Field::$name, $key)),*];
        }
    };
}

unit_fields! {
    Id c"id", Type c"type", Category c"category", Player c"player", X c"x", Y c"y", Px c"px", Py c"py",
    Kind c"kind", Amount c"amount", Untapped c"untapped", Workers c"workers", HasRoom c"has_room",
    Hp c"hp", HpMax c"hp_max", Attack c"attack", Range c"range", Sight c"sight", Speed c"speed", Armed c"armed",
    Built c"built", Pending c"pending", Action c"action", Tx c"tx", Ty c"ty", Gathers c"gathers",
    Waiting c"waiting", Stalled c"stalled", Target c"target", Inside c"inside", Base c"base",
    CrossesForest c"crosses_forest", CrossesCliff c"crosses_cliff", Cargo c"cargo", Garrisoned c"garrisoned",
    Queue c"queue", Producing c"producing", Queued c"queued", Stance c"stance", Held c"held",
    Power c"power", PowerMax c"power_max", Attacker c"attacker",
}

/// A set of record fields.
#[derive(Clone, Copy, Default)]
pub(super) struct Fields(u64);

impl Fields {
    const EVERY: Self = Self(u64::MAX);

    fn add(&mut self, field: Field) {
        self.0 |= 1 << field as u32;
    }
    pub(super) fn has(self, field: Field) -> bool {
        self.0 & (1 << field as u32) != 0
    }
}

/// A unit's record before it goes to Lua: plain values, so an error raised by a push leaves nothing behind.
pub(super) struct Record {
    pub(super) values: [Option<Scalar<'static>>; Field::ALL.len()],
    type_name: Option<StackCStr>,
    /// the complex unit and the length of its build queue ([`Field::Queued`], when it is not empty)
    pub(super) queue: (Option<UnitHandle>, usize),
}

impl Record {
    fn set(&mut self, field: Field, value: Scalar<'static>) {
        self.values[field as usize] = Some(value);
    }
    fn int(&mut self, field: Field, value: i32) {
        self.set(field, int(value));
    }
    fn flag(&mut self, field: Field, value: bool) {
        self.set(field, Scalar::Bool(value));
    }
    fn text(&mut self, field: Field, value: &'static CStr) {
        self.set(field, text(value));
    }

    fn scalar(&self, field: Field) -> Option<Scalar<'_>> {
        match field {
            Field::Type => self.type_name.as_ref().map(|name| text(name.as_cstr())),
            _ => self.values[field as usize],
        }
    }

    fn push_queue(&self, l: LuaCtx<'_>, s: StateRef) {
        let (handle, n) = self.queue;
        l.create_table(n as c_int, 0);
        for k in 0..n {
            l.push_integer(
                s.read(|w, _| UnitView::from_world_handle(w, handle)?.build_queue_technology(k))
                    .map_or(0, |id| id.raw().into()),
            );
            l.raw_seti(-2, k as i64 + 1);
        }
    }

    /// The record as a table.
    pub(super) fn push(&self, l: LuaCtx<'_>, s: StateRef) {
        let set = |fields: &[(Field, &'static CStr)]| {
            let mut present = [(c"", Scalar::Bool(false)); Field::ALL.len()];
            let mut n = 0;
            for &(field, key) in fields {
                if let Some(value) = self.scalar(field) {
                    present[n] = (key, value);
                    n += 1;
                }
            }
            l.set_fields(&present[..n]);
        };
        let (before, after) = Field::ALL.split_at(Field::Queued as usize);
        l.create_table(0, 24);
        set(before);
        if self.queue.1 > 0 {
            self.push_queue(l, s);
            l.set_field(-2, c"queued");
        }
        set(after);
    }

    /// One field's value (nil: not in the record).
    fn push_field(&self, l: LuaCtx<'_>, s: StateRef, field: Field) {
        if field == Field::Queued && self.queue.1 > 0 {
            return self.push_queue(l, s);
        }
        match self.scalar(field) {
            None => l.push_nil(),
            Some(Scalar::Bool(b)) => l.push_boolean(b),
            Some(Scalar::Int(n)) => l.push_integer(n),
            Some(Scalar::Str(t)) => l.push_bytes(t),
        }
    }
}

/// `EECPUnitsPushRecord`: one unit's record (the fields by what the player may know: AI_LUA_UNITS §2.3). The
/// fields that cost a search are left out when they are not `wanted`. The goal is asked for its place all the same:
/// it may run its own logic.
pub(super) fn record(l: LuaCtx<'_>, g: &CommandSeat<'_>, s: StateRef, report: UnitReport, wanted: Fields) -> Record {
    let mut r = Record { values: [None; Field::ALL.len()], type_name: None, queue: (None, 0) };
    r.int(Field::Id, report.id);
    if wanted.has(Field::Type) {
        r.type_name = Some(report.type_name.resolve(l, s));
    }
    r.text(Field::Category, report.category);
    r.int(Field::Player, report.player);
    let (x, y) = report.tile;
    r.int(Field::X, x as i32);
    r.int(Field::Y, y as i32);
    if let Some(c) = &report.complex {
        let at = c.position;
        r.int(Field::Px, at[0]);
        r.int(Field::Py, at[1]);
    }
    if report.resource {
        r.text(Field::Kind, RESOURCE_KINDS[report.resource_kind]);
        r.int(Field::Amount, report.amount);
        // a resource's hit points stand at 1 until it is first gathered from
        r.flag(Field::Untapped, report.hp > 0);
        if wanted.has(Field::Workers) || wanted.has(Field::HasRoom) {
            let (workers, room) = s.command().execute(|world| resource_workers(world, g, report.handle));
            r.int(Field::Workers, workers);
            r.flag(Field::HasRoom, room);
        }
        return r;
    }
    r.int(Field::Hp, report.hp);
    if let Some([hp, attack, range, sight, speed]) = report.stats {
        r.int(Field::HpMax, hp);
        r.int(Field::Attack, attack);
        r.int(Field::Range, range);
        r.int(Field::Sight, sight);
        r.int(Field::Speed, speed);
    }
    r.flag(Field::Armed, report.armed);
    let Some(ComplexReport { handle, position: _, power, built, building, pending, action: mut act, repair, relation }) =
        report.complex
    else {
        return r;
    };
    r.flag(Field::Built, built);
    if pending {
        r.flag(Field::Pending, true); // a foundation the builders have not reached (ai.build's id)
    }
    let own = matches!(relation, Relation::Own);
    if matches!(relation, Relation::Other) {
        // Only the visible work and the building being repaired, never
        // a worker's next destination, resource or queued target.
        if let Some(id) = repair {
            r.text(Field::Action, c"repair");
            r.int(Field::Target, id);
            return r;
        }
        if act != c"move" && act != c"attack" && act != c"idle" {
            act = c"busy";
        }
        r.text(Field::Action, act);
        return r;
    }
    r.text(Field::Action, act);
    let mut f = EeAiUnitsFacts::default();
    let attacker = s
        .command()
        .execute(|sim_world| host_ops::facts(s, g, report.gaia, own.then_some(report.id), handle, &mut f, sim_world));
    if f.has_goal {
        r.int(Field::Tx, f.tx);
        r.int(Field::Ty, f.ty);
        if f.gathers >= 0 {
            r.text(Field::Gathers, RESOURCE_KINDS[f.gathers as usize]);
        }
        if f.waiting {
            r.flag(Field::Waiting, true);
        }
        if f.stalled {
            r.flag(Field::Stalled, true);
        }
        if f.target != 0 {
            r.int(Field::Target, f.target);
        }
    }
    if let Some(container) = f.inside {
        r.int(Field::Inside, container);
    }
    if own && f.home_base != 0 {
        r.int(Field::Base, f.home_base);
    }
    if f.moves {
        if f.crosses_forest {
            r.flag(Field::CrossesForest, true);
        }
        if f.crosses_cliff {
            r.flag(Field::CrossesCliff, true);
        }
    }
    let Some((cargo, research, n)) = s.read(|world, _| {
        let c = UnitView::from_world_handle(world, handle)?;
        Some((c.cargo_len() as i32, c.current_research(), c.build_queue_len()))
    }) else {
        return r;
    };
    r.int(Field::Cargo, cargo);
    r.int(Field::Garrisoned, f.garrisoned);
    if building {
        r.int(Field::Queue, n as i32 + i32::from(research.is_some()));
        if let Some(research) = research {
            r.int(Field::Producing, research.raw());
        }
        r.queue = (Some(handle), n);
    }
    r.int(Field::Stance, f.stance);
    if own {
        r.text(Field::Held, if f.held { c"lua" } else { c"engine" });
        if let Some((current, maximum)) = power {
            r.int(Field::Power, current);
            r.int(Field::PowerMax, maximum);
        }
        if let Some(attacker) = attacker {
            r.int(Field::Attacker, attacker);
        }
    }
    r
}

/// `ai.unit(id)`
pub(super) fn lua_unit(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let me_handle = input.player;
    let s = StateRef::charged(l, me_handle, COST_RECORD);
    let Some(g) = input.command_seat(l) else {
        l.push_nil();
        return 1;
    };
    if !is_int(l, 1) {
        l.push_nil();
        return 1;
    }
    let id = int_at(l, 1);
    match s.read(|world, state| g.report_in(world, state, id)) {
        None => l.push_nil(),
        Some(u) => record(l, &g, s, u, Fields::EVERY).push(l, s),
    }
    1
}

/// The record's field a script names at `index`.
fn field_at(l: LuaCtx<'_>, index: i32) -> Option<Field> {
    if l.type_of(index) != LUA_TSTRING {
        return None;
    }
    let name = l.to_bytes(index)?;
    Field::ALL.iter().find(|(_, key)| key.to_bytes() == name).map(|&(field, _)| field)
}

/// `ai.get(ids, fields)` -> {field = {values...}}; a unit not known: nil in each
pub(super) fn lua_get(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let Some(g) = input.command_seat(l) else {
        StateRef::of(l, input.player);
        l.push_nil();
        return 1;
    };
    let (s, n) = StateRef::with_ids(l, input.player);
    let fields = if l.type_of(2) == LUA_TTABLE { l.raw_len(2) as i32 } else { 0 };
    l.charge(COST_CALL + n as i64 * (fields as i64 * COST_FIELD + COST_ID));
    l.new_table(); // the result
    let result = l.get_top();
    for f in 1..=fields {
        l.raw_geti(2, f as i64);
        l.new_table();
        l.set_table(result);
    }
    // the fields' columns stay on the stack, for as many fields as a record has
    let mut names = [None; Field::ALL.len()];
    let mut wanted = Fields::default();
    let known = (fields as usize).min(names.len());
    l.check_stack_msg(known as i32, c"the fields");
    for (f, name) in names[..known].iter_mut().enumerate() {
        l.raw_geti(2, f as i64 + 1);
        *name = field_at(l, -1);
        l.get_table(result);
    }
    for f in 1..=fields {
        l.raw_geti(2, f as i64);
        if let Some(field) = field_at(l, -1) {
            wanted.add(field);
        }
        l.pop(1);
    }
    for k in 0..n {
        let Some(u) = s.read(|world, st| g.report_in(world, st, st.ids[k])) else { continue };
        let record = record(l, &g, s, u, wanted);
        let put = |field: Option<Field>, column: i32| {
            match field {
                Some(field) => record.push_field(l, s, field),
                None => l.push_nil(),
            }
            l.raw_seti(column, k as i64 + 1);
        };
        for (f, &field) in names[..known].iter().enumerate() {
            put(field, result + 1 + f as i32);
        }
        for f in known as i32 + 1..=fields {
            l.raw_geti(2, f as i64);
            let field = field_at(l, -1);
            l.get_table(result);
            put(field, l.get_top());
            l.pop(1);
        }
    }
    l.set_top(result);
    1
}

/// `ai.memory(filter)`: the enemy memory
pub(super) fn lua_memory(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    actor!(l, input, me);
    let s = StateRef::of(l, input.player);
    let f = read_filter(l, s, 1);
    let mut since: i32 = 0;
    opt_int(l, 1, c"since", &mut since);
    let mut buildings: c_int = -1;
    if l.type_of(1) == LUA_TTABLE {
        l.get_field(1, c"buildings");
        if !l.is_nil(-1) {
            buildings = (l.to_boolean(-1)) as c_int;
        }
        l.pop(1);
    }
    let (n, mem_len) = s.scan(|world, st| {
        st.sorted.clear();
        // A contact can be hidden or dead. Use the saved type and the
        // observer's ai.class data, never a live lookup behind the fog.
        let observer = if f.armed >= 0 { me.view(world) } else { None };
        for (&id, r) in &st.memory {
            if (f.player >= 0 && r.player != f.player)
                || !f.unit_type.takes(Some(r.unit_type))
                || r.seen < since
                || (buildings >= 0 && r.building != buildings as i32)
            {
                continue;
            }
            if f.armed >= 0 {
                let stats = observer
                    .as_ref()
                    .and_then(|p| p.player().objects.upgrades.get(r.unit_type.index()))
                    .and_then(|&upgrade| StatsView::from_world_handle(world, upgrade));
                if stats.is_none_or(|st| i32::from(attack_of(&st) != 0.0) != f.armed) {
                    continue;
                }
            }
            if let Some(cat) = f.category {
                let class = class_at(world, Some(r.unit_type));
                match class {
                    Some(c) if cat == category_class(&c, false) => {}
                    _ => continue,
                }
            }
            let mut key: i64 = 0;
            if f.has_near {
                let d = wrapping_distance_squared([r.x, r.y], [f.x, f.y]);
                if d > f.r.wrapping_mul(f.r) {
                    continue;
                }
                key = d as i64;
            }
            st.sorted.push(EeAiUnitsSortEntry { key, id });
        }
        st.sorted.sort();
        let mut n = st.sorted.len() as i32;
        if f.limit >= 0 && n > f.limit {
            n = f.limit;
        }
        st.used = true;
        (n, st.memory.len() as i64)
    });
    l.charge(COST_CALL + mem_len * COST_SCAN + n as i64 * COST_RECORD / 3);
    l.create_table(n as c_int, 0);
    for k in 0..n as usize {
        let (id, r, name) = s.with(|st| {
            let id = st.sorted[k].id;
            let record = st.memory.get(&id).copied().unwrap_or_default();
            (id, record, TypeName::read(st, record.unit_type.raw().into()))
        });
        l.create_table(0, 8);
        set_int(l, c"id", id);
        set_int(l, c"player", r.player);
        set_str(l, c"type", name.resolve(l, s).as_cstr());
        set_int(l, c"x", r.x);
        set_int(l, c"y", r.y);
        set_int(l, c"hp", r.hp);
        set_int(l, c"seen", r.seen);
        set_bool(l, c"building", r.building != 0);
        l.raw_seti(-2, k as i64 + 1);
    }
    1
}

/// `ai.tile(x, y)`
pub(super) fn lua_tile(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    tile_info(l, input, false)
}

/// Test fixtures need the exact terrain at the other town before either army appears.
/// Like test_town, return nil outside a simulator session with test spawning enabled.
pub(super) fn lua_test_tile(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    tile_info(l, input, true)
}

fn tile_info(l: LuaCtx<'_>, input: BindingWorld<'_>, test: bool) -> i32 {
    actor!(l, input, me);
    let s = StateRef::charged(l, input.player, COST_TILE);
    if (test && !me.test_spawn) || !is_int(l, 1) || !is_int(l, 2) {
        l.push_nil();
        return 1;
    }
    let (x, y) = (int_at(l, 1), int_at(l, 2));
    // The tile and its path regions must describe the same grid. Release
    // it before allocating the Lua table, even on an unexplored tile.
    let snapshot = s.read(|world, _| {
        let map = match input.view(world) {
            Some(view) => view.in_arena(world).map()?,
            None => crate::world::MapView::from_world(world)?,
        };
        let tile = map.tile(i64::from(x), i64::from(y))?;
        let explored = test || tile.visibility(me.player_id().index()) > 0 || me.sees_all();
        let details = explored.then(|| {
            let regions =
                Areas::in_world(world).map_or([0, 0], |a| [false, true].map(|sea| i32::from(a.region([x, y], sea))));
            (regions, tile.terrain_type().raw())
        });
        Some((me.tile_seen(&tile), details))
    });
    let Some((visible, details)) = snapshot else {
        l.push_nil();
        return 1;
    };
    l.create_table(0, 6);
    set_bool(l, c"explored", details.is_some());
    set_bool(l, c"visible", visible);
    if let Some(([land, sea], terrain)) = details {
        set_int(l, c"continent", land);
        set_int(l, c"sea", sea);
        set_int(l, c"terrain", terrain);
    }
    1
}

/// `ai.events()`: the events since the last call
pub(super) fn lua_events(l: LuaCtx<'_>) -> i32 {
    let me_handle = me_of(l);
    let mut events = Vec::new();
    let (s, n) = StateRef::enter(l, me_handle, BindingInput::Events(&mut events));
    l.charge(COST_CALL + n as i64 * COST_ID * 3);
    l.create_table(n as c_int, 0);
    for (k, e) in events.iter().enumerate() {
        l.create_table(0, 6);
        set_str(l, c"kind", e.kind.name());
        set_int(l, c"unit", e.unit);
        set_int(l, c"time", e.time);
        match e.kind {
            UnitEventKind::Attacked => {
                if e.other != 0 {
                    set_int(l, c"attacker", e.other);
                }
                set_int(l, c"player", e.unit_type);
                set_int(l, c"damage", e.amount);
            }
            UnitEventKind::Died | UnitEventKind::Converted => {
                if let Some([x, y]) = e.death_tile() {
                    set_int(l, c"x", x);
                    set_int(l, c"y", y);
                }
                if e.other != 0 {
                    set_int(l, c"killer", e.other);
                }
                if e.unit_type >= 0 {
                    set_type_str(l, s, c"type", e.unit_type);
                }
            }
            UnitEventKind::AttackPlayer | UnitEventKind::DefendPlayer => set_int(l, c"player", e.other),
            UnitEventKind::Flare => {
                set_int(l, c"player", e.other);
                set_int(l, c"x", e.unit_type);
                set_int(l, c"y", e.amount);
            }
            UnitEventKind::Swapped => {
                set_int(l, c"new", e.other);
                set_type_str(l, s, c"type", e.unit_type);
            }
            UnitEventKind::Created | UnitEventKind::Built | UnitEventKind::Idle => {
                if e.unit_type >= 0 {
                    set_type_str(l, s, c"type", e.unit_type);
                }
            }
        }
        l.raw_seti(-2, k as i64 + 1);
    }
    let dropped = s.with_mut(|st| {
        st.events.clear();
        st.attacked_at.clear();
        std::mem::replace(&mut st.dropped, 0)
    });
    if dropped > 0 {
        trace(
            s.read(|w, _| super::super::trace_line::TraceSample::capture(w, me_handle)),
            c"next.events",
            &format!("dropped={dropped} (at most {MAX_EVENTS} between deliveries)"),
        );
    }
    1
}

/// `ai.reach(x1, y1, x2, y2)`: both tiles on one land mass (a tile on none takes its nearest within 3)
pub(super) fn lua_reach(l: LuaCtx<'_>) -> i32 {
    let s = StateRef::charged(l, me_of(l), COST_TILE * 2);
    for i in 1..=4 {
        if !is_int(l, i) {
            l.push_boolean(false);
            return 1;
        }
    }
    let [x, y, tx, ty] = [1, 2, 3, 4].map(|i| int_at(l, i));
    let ok = s.read(|world, _| Areas::in_world(world).is_some_and(|a| a.connected([x, y], [tx, ty], false).is_some()));
    l.push_boolean(ok);
    1
}

/// `ai.strength(ids)`: hit points x attack of the units the player may know of
pub(super) fn lua_strength(l: LuaCtx<'_>, input: BindingWorld<'_>) -> i32 {
    let Some(g) = input.command_seat(l) else {
        StateRef::of(l, input.player);
        l.push_nil();
        return 1;
    };
    let (s, n) = StateRef::with_ids(l, input.player);
    l.charge(COST_CALL + n as i64 * COST_FIELD);
    let sum: i64 = s.read(|world, st| {
        st.ids[..n]
            .iter()
            .filter_map(|&id| g.observed_in(world, st, id))
            .map(|(_, u)| i64::from(strength(&u.unit)))
            .sum()
    });
    l.push_integer(sum);
    1
}
