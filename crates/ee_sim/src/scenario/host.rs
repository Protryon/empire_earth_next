//! Reads may evaluate a condition or object, or advance the random stream.
//! Keep each query in the same order as its caller's decision.

use crate::scenario::objeval::ObjectEdit;
use crate::scenario::placement::TileQuery;
use crate::scenario::player::PlayerChange;
/// The inputs to a single scenario query. No query holds a world borrow.
use crate::scenario::world_route::WorldOp;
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
    Object(i32),
    Difficulty,
    ChatContains,
    Condition(i32),
    Continent(i32, i32),
    TownCount(i32),
    TownContains(i32, i32, i32, i32),
    UnitHasComplex,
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
    UnitClassType(i32),
    UnitPlayer(i32),
    UnitCommand(i32),
    UnitAttribute(i32, i32, i32),
    UnitSelectedBy(i32, i32),
    UnitSeenBy(i32, i32),
    AreaContainsUnit(i32, i32),
    TokenObject(i32, i32),
    TokenValue(i32),
    TokenCondition(i32, i32),
    AreaContainsTile(i32, i32, i32),
    ObjectUnitCount(i32),
    ObjectUnitAt(i32, i32),
    ObjectSelectedByCheck(i32),
    UnitTileSize(i32),
    ClassTileSize(i32),
    BlockTakes(i32, i32, i32, i32),
    MapTileDry(i32, i32),
    UnitCanReachTile(i32, i32, i32),
    UnitInReach(i32, i32),
    MapTileExists(i32, i32),
    ContextUnit,
    World,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct ObjectUnit {
    pub alive: bool,
    pub tree: bool,
    pub complex: bool,
    pub part: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct TriggerState {
    pub fired: bool,
    pub on: bool,
}

pub trait Host {
    fn trigger_state(&mut self, _index: u32) -> Option<TriggerState> {
        panic!("unexpected trigger query")
    }
    fn technology_available(&mut self, _player: i32, _technology: i32) -> bool {
        panic!("unexpected technology query")
    }
    fn object_unit(&mut self, _id: i32) -> Option<ObjectUnit> {
        panic!("unexpected object unit query")
    }
    fn scenario_time_ms(&mut self) -> f32 {
        panic!("unexpected scenario_time_ms query")
    }
    fn time_of_day(&mut self) -> f32 {
        panic!("unexpected time_of_day query")
    }
    fn continent_center(&mut self, _continent: i32) -> (i32, i32) {
        panic!("unexpected continent_center query")
    }
    fn town_center(&mut self, _player: i32, _town: i32) -> (i32, i32) {
        panic!("unexpected town_center query")
    }
    fn context_tile(&mut self) -> (i32, i32) {
        panic!("unexpected context_tile query")
    }
    fn previous_tile(&mut self) -> (i32, i32) {
        panic!("unexpected previous_tile query")
    }
    fn first_player_unit(&mut self, _player: i32) -> Option<(u32, u32)> {
        panic!("unexpected first_player_unit query")
    }
    fn next_player_unit(&mut self) -> Option<(u32, u32)> {
        panic!("unexpected next_player_unit query")
    }
    fn map_size(&mut self) -> (i32, i32) {
        panic!("unexpected map_size query")
    }
    fn unit_tile(&mut self, _id: i32) -> (i32, i32) {
        panic!("unexpected unit_tile query")
    }
    fn line_of_sight(&mut self, _id: i32) -> f32 {
        panic!("unexpected line_of_sight query")
    }
    fn unit_range(&mut self, _id: i32) -> f32 {
        panic!("unexpected unit_range query")
    }
    fn footprint_distance(&mut self, _id: i32, _tile: (i32, i32)) -> f32 {
        panic!("unexpected footprint_distance query")
    }
    fn nearest_tile(&mut self, _id: i32, _other: i32) -> (i32, i32) {
        panic!("unexpected nearest_tile query")
    }

    fn read(&mut self, op: ScenarioRead) -> i64;
    /// TEST ONLY: a player choice's capture record (SMCP: the choice, the single flag, the result, the players or
    /// `None` for a caller without a list, the seed before).
    fn players(&mut self, _kind: i32, _single: bool, _result: i32, _players: Option<&[i32]>, _seed: u32) {}
    /// A read of two arguments.
    fn change_player(&mut self, _player: i32, _change: PlayerChange) {}
    fn edit_object(&mut self, _edit: ObjectEdit) {}
    fn create_unit(&mut self, _player: i32, _unit_type: i32, _create: bool, _index: u32) {}
    /// A tile list the world makes (`TileQuery`), in its order.
    fn tiles(&mut self, _op: TileQuery) -> Vec<(i32, i32)> {
        Vec::new()
    }
    /// Unit handles in tile-list order, isolated from any effects created during the walk.
    fn tile_units(&mut self, _x: i32, _y: i32) -> Vec<u64> {
        Vec::new()
    }
    /// An area's unset and off-map flags, or None for a missing area.
    fn area_state(&mut self, _index: u32) -> Option<(bool, bool)> {
        None
    }
    fn area_center(&mut self, _index: u32) -> (i32, i32) {
        (0, 0)
    }
    fn tile_height(&mut self, _x: i32, _y: i32) -> Option<f32> {
        None
    }
    fn flare_unit_tile(&mut self, _id: u32) -> Option<(i32, i32)> {
        None
    }
    fn goal_load_tile(&mut self) -> [i32; 2] {
        [0; 2]
    }
    fn camera_point(&mut self, _start: bool, _point: ee_base::math::types::Ge3DPoint) {}
    fn can_favor(&mut self, _slot: crate::scenario::world_route::Favorite, _class: i32) -> bool {
        false
    }
    fn load_graphic(&mut self, _index: u32) -> Option<(usize, crate::scenario::effect::GraphicKind)> {
        None
    }
    fn unload_graphic(&mut self, _graphic: usize) {}
    fn weather(&mut self, _graphic: usize, _tiles: &[[i32; 2]]) {}
    fn place_graphic(&mut self, _graphic: usize, _tile: (i32, i32)) {}
    fn graphic_between(&mut self, _graphic: usize, _ids: [u32; 2]) {}
    fn graphic_on_unit(&mut self, _graphic: usize, _id: u32) {}
    fn effect_unit(&mut self, _id: u32) -> Option<crate::scenario::effect::EffectUnit> {
        None
    }
    /// Execute a world operation for the current effect run.
    fn world(&mut self, _op: WorldOp) -> i64 {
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

    pub(super) fn call_world(&mut self, op: WorldOp) -> i64 {
        crate::scenario::entry::world::<G>(&mut self.ctx, op)
    }
}

#[cfg(not(test))]
impl<G: crate::scenario::entry::ScenarioGame> Host for EeScenarioHost<'_, G> {
    fn scenario_time_ms(&mut self) -> f32 {
        crate::scenario::world_views::scenario_context()
            .manager
            .and_then(|mid| crate::scenario::store::with_manager(mid, |mgr| mgr.fields.mTime))
            .unwrap_or_default()
    }

    fn time_of_day(&mut self) -> f32 {
        crate::scenario::world_views::scenario_context().time_of_day
    }

    fn trigger_state(&mut self, index: u32) -> Option<TriggerState> {
        use crate::scenario::{entry::current_element, lists::ScenarioElementKind, store};
        let id = current_element(ScenarioElementKind::Triggers, index as usize)?;
        store::with_trigger(id, |r| TriggerState { fired: r.mFields.mHasFired, on: r.mFields.mIsOn })
    }
    fn technology_available(&mut self, player: i32, technology: i32) -> bool {
        crate::scenario::tech_native::technology_available(player, technology)
    }
    fn object_unit(&mut self, id: i32) -> Option<ObjectUnit> {
        crate::scenario::world_views::object_unit(crate::scenario::entry::unit_by_id(id as u32 as i64))
    }

    fn continent_center(&mut self, continent: i32) -> (i32, i32) {
        let center = crate::astar::world_view::registered().continent_center(continent as u16);
        (center.x, center.y)
    }

    fn town_center(&mut self, player: i32, town: i32) -> (i32, i32) {
        crate::scenario::world_views::player_handle(i64::from(player))
            .and_then(|player| {
                crate::units::player_lists::with_player_town(player, town as u32 as usize, |t| {
                    (t.hull_center.x, t.hull_center.y)
                })
            })
            .unwrap_or_default()
    }

    fn context_tile(&mut self) -> (i32, i32) {
        crate::scenario::world_views::unit_tile(self.ctx.host().unit as u64)
    }

    fn previous_tile(&mut self) -> (i32, i32) {
        crate::scenario::world_views::read_complex(self.ctx.host().unit as u64, |_, _, u| {
            (u.complex.mU0DC.x as i32, u.complex.mU0DC.y as i32)
        })
        .unwrap_or_default()
    }

    fn first_player_unit(&mut self, player: i32) -> Option<(u32, u32)> {
        use crate::scenario::world_views::{advance_player_cursor, with_read};
        use crate::world::view::PlayerView;
        let owner = crate::scenario::world_views::player_handle(i64::from(player));
        with_read(|t| {
            let first = owner.and_then(|h| PlayerView::of(t, h)).and_then(|p| p.first_unit());
            advance_player_cursor(self.ctx.host_mut(), first)
        })
    }

    fn next_player_unit(&mut self) -> Option<(u32, u32)> {
        use crate::scenario::world_views::{advance_player_cursor, with_read};
        use crate::world::view::UnitView;
        with_read(|t| {
            let next = UnitView::of(t, self.ctx.host().cursor as u64).and_then(|u| u.next());
            advance_player_cursor(self.ctx.host_mut(), next)
        })
    }

    fn map_size(&mut self) -> (i32, i32) {
        crate::units::rec::with_published_map(crate::scenario::world_views::map_size).unwrap_or_default()
    }

    fn unit_tile(&mut self, id: i32) -> (i32, i32) {
        crate::scenario::world_views::unit_tile(crate::scenario::entry::unit_by_id(id as u32 as i64))
    }

    fn line_of_sight(&mut self, id: i32) -> f32 {
        crate::scenario::world_views::line_of_sight(crate::scenario::entry::unit_by_id(id as u32 as i64))
    }

    fn unit_range(&mut self, id: i32) -> f32 {
        crate::scenario::world_views::unit_range(crate::scenario::entry::unit_by_id(id as u32 as i64))
    }

    fn footprint_distance(&mut self, id: i32, (x, y): (i32, i32)) -> f32 {
        let unit = crate::scenario::entry::unit_by_id(id as u32 as i64);
        let (mut tx, mut ty) = (0, 0);
        crate::units::uu_adapt::ee_units_uu_footprint_distance(unit, x, y, &mut tx, &mut ty)
    }

    fn nearest_tile(&mut self, id: i32, other: i32) -> (i32, i32) {
        let unit = crate::scenario::entry::unit_by_id(id as u32 as i64);
        let other = crate::scenario::entry::unit_by_id(other as u32 as i64);
        let (mut x, mut y) = (0, 0);
        crate::units::eu_body::game::ee_units_eu_nearest_footprint_tile(unit, other, &mut x, &mut y);
        (x, y)
    }
    fn tile_units(&mut self, x: i32, y: i32) -> Vec<u64> {
        crate::scenario::world_views::read_tile(x, y, crate::world::Tile::unit_snapshot).unwrap_or_default()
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
        let mut w = |op: WorldOp| self.call_world(op);
        // the world's members the views answer (world_views.rs read)
        #[cfg(not(test))]
        {
            let mut unit = |id: i64| w(WorldOp::ReadUnit(id as u32)) as u64;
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
    fn create_unit(&mut self, player: i32, unit_type: i32, create: bool, index: u32) {
        crate::scenario::world_compose::create_unit(self, player, unit_type, (!create).then_some(index));
    }
    fn edit_object(&mut self, edit: ObjectEdit) {
        crate::scenario::entry::object_write::<G>(self.ctx.host_mut().object, edit);
    }
    fn change_player(&mut self, player: i32, change: PlayerChange) {
        use crate::scenario::world_views::{player_handle, update_player};
        use crate::units::player_stats::{series, Tribute};
        let slot = i64::from(player);
        match change {
            PlayerChange::SetAttribute(attribute, mode, amount) => {
                crate::scenario::entry::ee_scenario_en_effect_set_player_attribute::<G>(
                    self.ctx.host_mut().effect,
                    player,
                    attribute,
                    mode,
                    amount,
                )
            }
            PlayerChange::PendingPopulation(id, amount) => {
                let mut world = |op| self.call_world(op);
                crate::scenario::read_compose::pending_population(&mut world, id, amount);
            }
            PlayerChange::AddTribute(direction, resource, amount) => {
                if let Some(handle) = player_handle(slot) {
                    Tribute { resource, amount }.record(handle, direction != 0);
                }
            }
            PlayerChange::StatisticAdd(index, value) => {
                if let Some(handle) = player_handle(slot) {
                    series(handle, index).raise(value);
                }
            }
            PlayerChange::StatisticSet(index, value) => {
                if let Some(handle) = player_handle(slot) {
                    series(handle, index).set(value);
                }
            }
            PlayerChange::Resource(index, cap) => {
                update_player(slot, |p| p.saved.mResourceCaps[index] = cap);
            }
            PlayerChange::ShareBonus(bonus) => {
                update_player(slot, |p| p.fields.mShareBonus = bonus);
            }
            PlayerChange::Variable(index, value) => {
                update_player(slot, |p| p.saved.mScenarioVariables[index] = value);
            }
            PlayerChange::Tribute(index, value) => {
                update_player(slot, |p| p.saved.mTributes[index] = value);
            }
            PlayerChange::MiningLimit(limit) => {
                update_player(slot, |p| p.fields.mMiningLimit = limit);
            }
            PlayerChange::Difficulty(difficulty) => {
                update_player(slot, |p| {
                    if let Some(cp) = p.computer.as_deref_mut() {
                        cp.fields.mDifficulty = difficulty as u32;
                    }
                });
            }
        }
    }
    fn tiles(&mut self, op: TileQuery) -> Vec<(i32, i32)> {
        #[cfg(not(test))]
        if let TileQuery::Area(a) = op {
            let area = self.call_world(WorldOp::Area(a));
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
        crate::scenario::object_reads::tiles(op)
    }
    fn area_state(&mut self, index: u32) -> Option<(bool, bool)> {
        crate::scenario::entry::area_state(index)
    }
    fn area_center(&mut self, index: u32) -> (i32, i32) {
        crate::scenario::entry::area_center::<G>(index)
    }
    fn tile_height(&mut self, x: i32, y: i32) -> Option<f32> {
        crate::scenario::world_views::read_tile(x, y, crate::world::Tile::height)
    }
    fn flare_unit_tile(&mut self, id: u32) -> Option<(i32, i32)> {
        crate::scenario::world_views::flare_tile(crate::scenario::entry::unit_by_id(id.into()))
    }
    fn goal_load_tile(&mut self) -> [i32; 2] {
        let goal = self.ctx.run_state_mut().expect("effect run").mGoal;
        crate::units::load::load_unit_tile(goal)
    }
    fn camera_point(&mut self, start: bool, point: ee_base::math::types::Ge3DPoint) {
        self.ctx.run_state_mut().expect("effect run").set_camera_point(start, point);
    }
    fn can_favor(&mut self, slot: crate::scenario::world_route::Favorite, class: i32) -> bool {
        crate::scenario::world_views::can_favor(slot, class)
    }
    fn load_graphic(&mut self, index: u32) -> Option<(usize, crate::scenario::effect::GraphicKind)> {
        let graphic = G::graphic(index);
        if graphic == 0 {
            return None;
        }
        G::load_graphic(graphic);
        Some((graphic, crate::scenario::world_views::graphic_kind(graphic)))
    }
    fn unload_graphic(&mut self, graphic: usize) {
        G::unload_graphic(graphic)
    }
    fn weather(&mut self, graphic: usize, tiles: &[[i32; 2]]) {
        G::weather(tiles, graphic)
    }
    fn place_graphic(&mut self, graphic: usize, (x, y): (i32, i32)) {
        use crate::scenario::world_views::{placement_point, read_tile};
        let point = read_tile(x, y, |tile| placement_point(x, y, tile.height(), tile.terrain_type()))
            .unwrap_or_else(|| placement_point(x, y, 0., 0));
        self.ctx.run_state_mut().expect("effect run").mPoint = point;
        G::placed(&point, graphic);
    }
    fn graphic_between(&mut self, graphic: usize, ids: [u32; 2]) {
        G::between(ids.map(crate::world::game_hooks::world_unit), graphic)
    }
    fn graphic_on_unit(&mut self, graphic: usize, id: u32) {
        G::on_unit(crate::world::game_hooks::world_unit(id), graphic)
    }
    fn effect_unit(&mut self, id: u32) -> Option<crate::scenario::effect::EffectUnit> {
        crate::scenario::world_views::effect_unit(id)
    }
    fn world(&mut self, op: WorldOp) -> i64 {
        let mut cpp = |op: WorldOp| self.call_world(op);
        // the statement sequences composed in Rust (world_compose.rs, ca_compose.rs, ai_store.rs); the host's the rest
        if let Some(value) = crate::scenario::ca_compose::compose(
            &mut cpp,
            crate::scenario::world_views::with_class_fields,
            |up, f| {
                crate::world::unit_class_upgrade::with_upgrade_mut(up, |u| f(&mut u.fields));
            },
            op,
        ) {
            return value;
        }
        if let Some(value) =
            crate::scenario::ai_store::compose(&mut cpp, crate::scenario::world_views::with_cp_fields_by_index_mut, op)
        {
            return value;
        }
        if let Some(value) = crate::scenario::effect_text::compose(&mut cpp, op) {
            return value;
        }
        if let Some(value) = crate::scenario::world_compose::compose(self, op) {
            return value;
        }
        self.call_world(op)
    }
    fn object(&mut self, index: i32) -> Option<crate::scenario::fields::EeScenarioObjectFields> {
        crate::scenario::entry::host_object(index)
    }
}
