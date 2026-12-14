//! Reads may evaluate a condition or object, or advance the random stream.
//! Keep each query in the same order as its caller's decision.

/// The inputs to a single scenario query. No query holds a world borrow.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ScenarioRead {
    NumPlayers,
    PlayerExists(i32),
    PlayerHuman(i32),
    PlayerComputer(i32),
    Random(i32, i32),
    Enemy(i32, i32),
    Resource(i32, i32),
    Population(i32),
    PopulationLimit(i32),
    UnitCount(i32),
    ComputerDifficulty(i32),
    Variable(i32, i32),
    Tribute(i32, i32),
    Statistic(i32, i32),
    MiningLimit(i32),
    EpochCount,
    Epoch(i32),
    TechNode(i32, i32),
    TechAvailable(i32, i32),
    Object(i32),
    Trigger(i32),
    Time,
    TimeOfDay,
    Difficulty,
    ChatContains,
    Condition(i32),
    Continent(i32, i32),
    ContinentCenter(i32),
    TownCount(i32),
    TownContains(i32, i32, i32, i32),
    TownCenter(i32, i32),
    UnitTile,
    UnitHasComplex,
    UnitPreviousTile,
    ClassCount,
    ClassExists(i32),
    ClassSelectable(i32),
    ClassCategory(i32),
    ClassEpoch(i32),
    ClassFamily(i32),
    ClassAiKind(i32),
    ClassType(i32),
    CategoryInSet(i32, i32),
    UnitSetCount,
    UnitSetHas(i32, i32),
    ObjectExists(i32),
    ObjectSelectOnMap(i32),
    ObjectFirstUnitType(i32),
    ObjectPick(i32),
    CaptureSeed,
    ShareBonus(i32),
    WorldPopulationLimit,
    PlayerId(i32),
    ContextUnitCount,
    ContextUnitAt(i32),
    EvaluateObject(i32, i32),
    UnitFlags(i32),
    UnitClassType(i32),
    UnitPlayer(i32),
    UnitCommand(i32),
    UnitAttribute(i32, i32, i32),
    UnitSelectedBy(i32, i32),
    UnitSeenBy(i32, i32),
    AreaContainsUnit(i32, i32),
    PlayerUnit(i32, i32),
    TokenObject(i32, i32),
    TokenValue(i32),
    TokenCondition(i32, i32),
    UnitField(i32),
    MapSize,
    AreaContainsTile(i32, i32, i32),
    ObjectUnitCount(i32),
    ObjectUnitAt(i32, i32),
    ObjectSelectedByCheck(i32),
    UnitTileOf(i32),
    UnitLineOfSight(i32),
    UnitRange(i32),
    UnitTileSize(i32),
    ClassTileSize(i32),
    BlockTakes(i32, i32, i32, i32),
    MapTileDry(i32, i32),
    FootprintDistance(i32, i32, i32),
    UnitCanReachTile(i32, i32, i32),
    UnitNearestTile(i32, i32),
    UnitInReach(i32, i32),
    MapTileExists(i32, i32),
    ContextUnit,
    World,
}

pub trait Host {
    fn read(&mut self, op: ScenarioRead) -> i64;
    /// TEST ONLY: a player choice's capture record (SMCP: the choice, the single flag, the result, the players or
    /// `None` for a caller without a list, the seed before).
    fn players(&mut self, _kind: i32, _single: bool, _result: i32, _players: Option<&[i32]>, _seed: u32) {}
    /// A read of two arguments.
    /// One write of a plan (`EE_SCENARIO_WRITE_*`) on player `player`.
    fn write(&mut self, _op: u32, _player: i32, _b: i64, _c: i64, _d: i64) {}
    /// A tile list the world makes (`EE_SCENARIO_TILES_*`), in its order.
    fn tiles(&mut self, _op: u32, _a: i32, _b: i32, _c: i32) -> Vec<(i32, i32)> {
        Vec::new()
    }
    /// Unit handles in tile-list order, isolated from any effects created during the walk.
    fn tile_units(&mut self, _x: i32, _y: i32) -> Vec<u64> {
        Vec::new()
    }
    /// A world call of an effect's run (`EE_SCENARIO_WORLD_*`, effect.rs), six arguments (unused ones 0).
    fn world(&mut self, _op: u32, _args: [i64; 6]) -> i64 {
        0
    }
    /// `GetScenarioObject(index)`'s numbers, `None` for no object.
    fn object(&mut self, _index: i32) -> Option<crate::scenario::fields::EeScenarioObjectFields> {
        None
    }
}

/// Typed target for a scenario host call (`EeScenarioHostContext` or `EeScenarioRun`).
pub enum ScenarioHostTarget<'a> {
    Host(&'a mut crate::scenario::entry::EeScenarioHostContext),
    Run(&'a mut crate::scenario::run_state::EeScenarioRun),
}

impl ScenarioHostTarget<'_> {
    #[inline]
    pub fn host(&self) -> &crate::scenario::entry::EeScenarioHostContext {
        match self {
            Self::Host(h) => h,
            Self::Run(r) => &r.ctx,
        }
    }
    #[inline]
    pub fn host_mut(&mut self) -> &mut crate::scenario::entry::EeScenarioHostContext {
        match self {
            Self::Host(h) => h,
            Self::Run(r) => &mut r.ctx,
        }
    }
    #[inline]
    pub fn run_mut(&mut self) -> Option<&mut crate::scenario::run_state::EeScenarioRun> {
        match self {
            Self::Host(_) => None,
            Self::Run(r) => Some(r),
        }
    }
    #[inline]
    pub fn run_state_mut(&mut self) -> Option<&mut crate::scenario::run_state::EeScenarioRunState> {
        self.run_mut().map(|r| &mut r.state)
    }
}

/// The active scenario context, bound to the caller's game implementation.
#[cfg(not(test))]
pub struct EeScenarioHost<'a, G> {
    pub ctx: ScenarioHostTarget<'a>,
    pub(crate) game: std::marker::PhantomData<G>,
}

#[cfg(not(test))]
impl<G: crate::scenario::entry::ScenarioGame> EeScenarioHost<'_, G> {
    fn call_read(&mut self, op: ScenarioRead) -> i64 {
        crate::scenario::entry::read::<G>(&mut self.ctx, op)
    }

    fn call_world(&mut self, op: u32, args: [i64; 6]) -> i64 {
        crate::scenario::entry::world::<G>(&mut self.ctx, op, &args)
    }
}

#[cfg(not(test))]
impl<G: crate::scenario::entry::ScenarioGame> Host for EeScenarioHost<'_, G> {
    fn tile_units(&mut self, x: i32, y: i32) -> Vec<u64> {
        crate::scenario::world_views::read_world(|w| {
            w.map()
                .and_then(|m| m.tile(i64::from(x), i64::from(y)))
                .map(crate::world::Tile::unit_snapshot)
                .unwrap_or_default()
        })
    }

    fn read(&mut self, op: ScenarioRead) -> i64 {
        let mut cpp = |op| self.call_read(op);
        // the members the world views hold (unit_views.rs); the host answers the rest
        #[cfg(not(test))]
        if let Some(value) = crate::scenario::unit_views::read(&mut cpp, op) {
            return value;
        }
        let _ = &mut cpp;
        // the sequences composed in Rust over the world channel's statements (read_compose.rs)
        #[cfg(not(test))]
        let object_fn = crate::scenario::entry::host_object;
        let mut w = |op: u32, args: [i64; 6]| self.call_world(op, args);
        // the world's members the views answer (world_views.rs read)
        #[cfg(not(test))]
        {
            let mut unit = |id: i64| w(crate::scenario::read_compose::EE_SCENARIO_RX_UNIT, [id, 0, 0, 0, 0, 0]) as u64;
            if let Some(value) = crate::scenario::world_views::read(op, &mut unit, &object_fn) {
                return value;
            }
        }
        if let Some(value) = crate::scenario::read_compose::compose(&mut w, op) {
            return value;
        }
        if let Some(value) = crate::scenario::object_reads::compose(&mut w, op) {
            return value;
        }
        self.call_read(op)
    }
    #[cfg(not(test))]
    fn players(&mut self, kind: i32, single: bool, result: i32, players: Option<&[i32]>, seed: u32) {
        crate::scenario::sm_capture_game::ee_scenario_cap_players::<G>(kind, single, result, players, seed)
    }
    fn write(&mut self, op: u32, player: i32, b: i64, c: i64, d: i64) {
        if op == crate::scenario::create::EE_SCENARIO_WRITE_CREATE_UNIT {
            // the unit's statements composed in Rust (world_compose.rs create_unit) over the world's calls
            let mut cpp = |op: u32, args: [i64; 6]| self.call_world(op, args);
            crate::scenario::world_compose::create_unit(&mut cpp, player as i64, b, c != 0, d);
            return;
        }
        let mut w = |op: u32, args: [i64; 6]| self.call_world(op, args);
        if crate::scenario::read_compose::compose_write(&mut w, op, b, c) {
            return;
        }
        // the player's plain members the records take (world_views.rs write)
        #[cfg(not(test))]
        if crate::scenario::world_views::write(op, player as i64, b, c) {
            return;
        }
        crate::scenario::entry::write::<G>(&mut self.ctx, op, player, [b, c, d])
    }
    fn tiles(&mut self, op: u32, a: i32, b: i32, c: i32) -> Vec<(i32, i32)> {
        #[cfg(not(test))]
        if op == crate::scenario::placement::EE_SCENARIO_TILES_AREA {
            let area = self.call_world(crate::scenario::object_reads::EE_SCENARIO_WZ_AREA, [a as i64, 0, 0, 0, 0, 0]);
            if area == 0 {
                return Vec::new();
            }
            return crate::scenario::entry::ee_scenario_en_area_tiles::<G>(core::ptr::with_exposed_provenance_mut(
                area as usize,
            ))
            .into_iter()
            .map(|[x, y]| (x, y))
            .collect();
        }
        crate::scenario::object_reads::tiles(op, [a, b, c])
    }
    fn world(&mut self, op: u32, args: [i64; 6]) -> i64 {
        let mut cpp = |op: u32, args: [i64; 6]| self.call_world(op, args);
        // the statement sequences composed in Rust (world_compose.rs, ca_compose.rs, ai_store.rs); the host's the rest
        if let Some(value) = crate::scenario::ca_compose::compose(
            &mut cpp,
            crate::scenario::world_views::with_class_fields,
            |up, f| {
                crate::world::unit_class_upgrade::with_upgrade_mut(up as u64, |u| f(&mut u.fields));
            },
            op,
            args,
        ) {
            return value;
        }
        if let Some(value) = crate::scenario::ai_store::compose(
            &mut cpp,
            crate::scenario::world_views::with_cp_fields_by_index_mut,
            op,
            args,
        ) {
            return value;
        }
        if let Some(value) = crate::scenario::effect_text::compose(&mut cpp, op, args) {
            return value;
        }
        if let Some(value) = crate::scenario::world_compose::compose(&mut cpp, op, args) {
            return value;
        }
        cpp(op, args)
    }
    fn object(&mut self, index: i32) -> Option<crate::scenario::fields::EeScenarioObjectFields> {
        crate::scenario::entry::host_object(index)
    }
}
