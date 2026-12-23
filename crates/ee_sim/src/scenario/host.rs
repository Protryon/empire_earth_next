//! Reads may evaluate a condition or object, or advance the random stream.
//! Keep each query in the same order as its caller's decision.

use crate::ids::UnitHandle;
use crate::scenario::placement::{NearScan, NearStep, ReachTarget, TileQuery};
use crate::scenario::player::SetAttribute;
use crate::world::graphic_effects::GraphicEffectId;

/// The inputs to a single scenario query. No query holds a world borrow.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ScenarioRead {
    #[cfg(test)]
    NumPlayers,
    PlayerExists(i32),
    #[cfg(test)]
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
    #[cfg(test)]
    Condition(i32),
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
    CaptureSeed,
    PlayerId(i32),
    EvaluateObject(i32, i32),
    AreaOffMap(u32),
    AreaContainsUnit(i32, i32),
    AreaContainsTile(i32, i32, i32),
    ObjectUnitCount(i32),
    ObjectUnitAt(i32, i32),
    ObjectSelectedByCheck(i32),
    ClassTileSize(i32),
    BlockTakes(i32, i32, i32, i32),
    MapTileDry(i32, i32),
    MapTileExists(i32, i32),
    World,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct ObjectUnit {
    pub alive: bool,
    pub tree: bool,
    pub complex: bool,
    pub part: bool,
}

/// Only running effects can issue orders. Object queries need just `Host`.
pub trait EffectHost:
    Host
    + super::class_effects::ClassEffects
    + super::player_effects::PlayerEffects
    + super::group_orders::GroupOrders
    + super::placement_effects::PlacementEffects
    + super::transport_orders::TransportOrders
    + super::unit_effects::UnitEffects
    + super::technology_effects::TechnologyEffects
    + super::media_effects::MediaEffects
    + super::calamity_effects::CalamityEffects
    + super::object_effects::ObjectEffects
{
}
#[cfg(not(test))]
impl EffectHost for EeScenarioHost<'_> {}
#[cfg(test)]
impl<T: Host> EffectHost for T {}

/// Placement reads even an unset area's tile cache. Effects skip such
/// geometry, and tasks require both the area and the source object.
#[derive(Clone, Copy)]
pub enum AreaRequest {
    Placement,
    Effect,
    Task(u32),
}

pub enum AreaTarget {
    Unset,
    OffMap,
    Tiles(Vec<(i32, i32)>),
}

pub trait Host {
    fn class_query(&mut self, op: ScenarioRead, sim_world: &crate::World) -> i64 {
        super::world_views::Catalog(sim_world).query(op).expect("scenario class filter query")
    }
    fn map_size(&mut self, _sim_world: &crate::World) -> (i32, i32) {
        panic!("unexpected map_size query")
    }
    fn proximity(&mut self, _scan: &mut NearScan, _sim_world: &crate::World) -> NearStep {
        panic!("unexpected proximity query")
    }
    fn reaches(&mut self, _unit: UnitHandle, _target: ReachTarget, _sim_world: &mut crate::World) -> bool {
        panic!("unexpected reach query")
    }
    fn placement_sources(
        &mut self,
        _object: i32,
        _mode: u32,
        _sim_world: &crate::World,
    ) -> Vec<super::placement::PlacementSource> {
        panic!("unexpected placement query")
    }
    fn read(&mut self, op: ScenarioRead, sim_world: &mut crate::World) -> i64;
    #[cfg(not(test))]
    fn select_players(
        &mut self,
        kind: super::condition::PlayerSelector,
        single: bool,
        sim_world: &mut crate::World,
    ) -> (i32, Vec<i32>);

    #[cfg(test)]
    fn select_players(
        &mut self,
        kind: super::condition::PlayerSelector,
        single: bool,
        sim_world: &mut crate::World,
    ) -> (i32, Vec<i32>) {
        let count = self.read(ScenarioRead::NumPlayers, sim_world) as u32;
        let choices = super::condition::PlayerChoice::read(kind, count, |slot, human| {
            let op = if human { ScenarioRead::PlayerHuman(slot) } else { ScenarioRead::PlayerComputer(slot) };
            self.read(op, sim_world) != 0
        });
        choices.resolve(single, |low, high| self.read(ScenarioRead::Random(low, high), sim_world) as i32)
    }
    /// TEST ONLY: a player choice's capture record (SMCP: the choice, the single flag, the result, the players or
    /// `None` for a caller without a list, the seed before).
    fn players(
        &mut self,
        _kind: i32,
        _single: bool,
        _result: i32,
        _players: Option<&[i32]>,
        _seed: u32,
        _sim_world: &crate::World,
    ) {
    }
    /// A read of two arguments.
    fn set_player_attribute(&mut self, _player: i32, _change: SetAttribute, _sim_world: &mut crate::World) {}
    fn create_unit(&mut self, _player: i32, _unit_type: i32, _sim_world: &mut crate::World) {}
    /// A tile list the world makes (`TileQuery`), in its order.
    fn tiles(&mut self, _op: TileQuery, _sim_world: &mut crate::World) -> Vec<(i32, i32)> {
        Vec::new()
    }
    /// Unit handles in tile-list order, isolated from any effects created during the walk.
    #[cfg(test)]
    fn tile_units(&mut self, _x: i32, _y: i32) -> Vec<UnitHandle> {
        Vec::new()
    }
    #[cfg(test)]
    /// An area's unset and off-map flags, or None for a missing area.
    fn area_state(&mut self, _index: u32) -> Option<(bool, bool)> {
        None
    }
    #[cfg(test)]
    fn target_area(&mut self, index: u32, source: Option<u32>, sim_world: &mut crate::World) -> Option<AreaTarget> {
        let (unset, off) = self.area_state(index)?;
        if let Some(source) = source {
            self.object(source as i32)?;
        }
        Some(if unset {
            AreaTarget::Unset
        } else if off {
            AreaTarget::OffMap
        } else {
            AreaTarget::Tiles(self.tiles(TileQuery::Area(index as i32), sim_world))
        })
    }
    #[cfg(not(test))]
    fn target_area(&mut self, _index: u32, _source: Option<u32>, _sim_world: &mut crate::World) -> Option<AreaTarget> {
        None
    }

    #[cfg(not(test))]
    fn area_center(&mut self, _index: u32, _sim_world: &mut crate::World) -> Option<super::area::AreaCenter> {
        None
    }
    #[cfg(test)]
    fn area_center(&mut self, index: u32, _sim_world: &mut crate::World) -> Option<super::area::AreaCenter> {
        (self.area_state(index) == Some((false, false)))
            .then_some(super::area::AreaCenter { tile: (0, 0), height: None })
    }
    fn goal_load_tile(&mut self, _sim_world: &crate::World) -> [i32; 2] {
        [0; 2]
    }
    fn camera_point(&mut self, _start: bool, _point: ee_base::math::types::Ge3DPoint) {}
    fn load_graphic(
        &mut self,
        _index: u32,
        _sim_world: &mut crate::World,
    ) -> Option<(GraphicEffectId, crate::scenario::effect::GraphicKind)> {
        None
    }
    fn unload_graphic(&mut self, _graphic: GraphicEffectId, _sim_world: &mut crate::World) {}
    fn weather(&mut self, _graphic: GraphicEffectId, _tiles: &[[i32; 2]], _sim_world: &mut crate::World) {}
    fn place_graphic(
        &mut self,
        _graphic: GraphicEffectId,
        _placement: super::effect::GraphicPlacement,
        _sim_world: &mut crate::World,
    ) {
    }
    fn effect_unit(&mut self, _id: u32, _sim_world: &crate::World) -> Option<crate::scenario::effect::EffectUnit> {
        None
    }
    /// Record a call in the legacy scenario replay fixture.
    #[cfg(test)]
    fn record(&mut self, _tag: super::effect_trace::Trace, _args: &[i64]) -> i64 {
        0
    }
    #[cfg(test)]
    /// `GetScenarioObject(index)`'s numbers, `None` for no object.
    fn object(&mut self, _index: i32) -> Option<crate::scenario::fields::EeScenarioObjectFields> {
        None
    }
}

/// Message expansion can see the originating effect without borrowing its run.
pub enum ScenarioHostTarget<'a> {
    Host { effect: Option<crate::ids::ScenarioElementId> },
    Run(&'a mut crate::scenario::run_state::EeScenarioRun),
}

impl ScenarioHostTarget<'_> {
    #[inline]
    pub fn effect(&self) -> Option<crate::ids::ScenarioElementId> {
        match self {
            Self::Host { effect } => *effect,
            Self::Run(r) => Some(r.effect),
        }
    }

    #[inline]
    pub fn run_mut(&mut self) -> Option<&mut crate::scenario::run_state::EeScenarioRun> {
        match self {
            Self::Host { .. } => None,
            Self::Run(r) => Some(r),
        }
    }
    #[inline]
    pub fn run_state_mut(&mut self) -> Option<&mut crate::scenario::run_state::EeScenarioRunState> {
        self.run_mut().map(|r| &mut r.state)
    }
}

/// The active scenario context and the script currently being evaluated.
#[cfg(not(test))]
pub struct EeScenarioHost<'a> {
    pub(super) scene: crate::scenario::world_views::ScenarioContext<'a>,
    pub ctx: ScenarioHostTarget<'a>,
}

#[cfg(not(test))]
impl EeScenarioHost<'_> {
    fn graphic(&self, action: crate::world::outputs::ScenarioGraphic, sim_world: &mut crate::World) {
        self.scene.owner().deliver_immediate(crate::world::outputs::Output::ScenarioGraphic(action), sim_world);
    }
}

#[cfg(not(test))]
impl Host for EeScenarioHost<'_> {
    fn map_size(&mut self, sim_world: &crate::World) -> (i32, i32) {
        self.scene
            .view(sim_world)
            .and_then(|view| view.in_arena(sim_world).map())
            .map(crate::scenario::world_views::map_size)
            .unwrap_or_default()
    }

    fn proximity(&mut self, scan: &mut NearScan, sim_world: &crate::World) -> NearStep {
        self.scene.records(|records| scan.step(&records), sim_world)
    }

    fn reaches(&mut self, unit: UnitHandle, target: ReachTarget, sim_world: &mut crate::World) -> bool {
        let mut game = crate::units::cu_body::game::Game::for_owner(self.scene.owner());
        match target {
            ReachTarget::Unit(other) => crate::units::u12a_small::is_in_reach(
                Default::default(),
                &mut game,
                unit.raw_u64(),
                UnitHandle::opt_u64(other),
                sim_world,
            ),
            ReachTarget::Tile((x, y)) => {
                crate::units::cu_world::can_reach_tile(&mut game, Some(unit), i64::from(x), i64::from(y), sim_world)
            }
        }
    }

    fn placement_sources(
        &mut self,
        object: i32,
        mode: u32,
        sim_world: &crate::World,
    ) -> Vec<super::placement::PlacementSource> {
        self.scene.records(|records| records.placement_sources(object as usize, mode), sim_world)
    }

    fn select_players(
        &mut self,
        kind: super::condition::PlayerSelector,
        single: bool,
        sim_world: &mut crate::World,
    ) -> (i32, Vec<i32>) {
        self.scene.player_choice(kind, sim_world).resolve(single, |low, high| self.scene.draw(low, high, sim_world))
    }

    fn read(&mut self, op: ScenarioRead, sim_world: &mut crate::World) -> i64 {
        if let Some(value) = super::world_views::read_from(self.scene, op, sim_world) {
            return value;
        }
        super::host_native::read(self.scene, op, sim_world)
    }
    #[cfg(not(test))]
    fn players(
        &mut self,
        kind: i32,
        single: bool,
        result: i32,
        players: Option<&[i32]>,
        seed: u32,
        sim_world: &crate::World,
    ) {
        crate::scenario::sm_capture_game::ee_scenario_cap_players(
            self.scene, kind, single, result, players, seed, sim_world,
        )
    }
    fn create_unit(&mut self, player: i32, unit_type: i32, sim_world: &mut crate::World) {
        crate::scenario::placement_effects::create_unit(self, player, unit_type, sim_world);
    }
    fn set_player_attribute(&mut self, player: i32, request: SetAttribute, sim_world: &mut crate::World) {
        crate::scenario::entry::set_player_attribute(self.scene, self.ctx.effect(), player, request, sim_world)
    }
    fn tiles(&mut self, op: TileQuery, sim_world: &mut crate::World) -> Vec<(i32, i32)> {
        if let TileQuery::Area(index) = op {
            return match crate::scenario::entry::area_tiles(self.scene, index as u32, AreaRequest::Placement, sim_world)
            {
                Some(AreaTarget::Tiles(tiles)) => tiles,
                _ => Vec::new(),
            };
        }
        crate::scenario::object_reads::tiles(self.scene, op, sim_world)
    }
    fn target_area(&mut self, index: u32, source: Option<u32>, sim_world: &mut crate::World) -> Option<AreaTarget> {
        crate::scenario::entry::area_tiles(
            self.scene,
            index,
            source.map_or(AreaRequest::Effect, AreaRequest::Task),
            sim_world,
        )
    }
    fn area_center(&mut self, index: u32, sim_world: &mut crate::World) -> Option<super::area::AreaCenter> {
        crate::scenario::entry::area_center(self.scene, index, sim_world)
    }
    fn goal_load_tile(&mut self, sim_world: &crate::World) -> [i32; 2] {
        let goal = self.ctx.run_state_mut().expect("effect run").mGoal;
        crate::units::load::load_unit_tile(self.scene.owner(), goal, sim_world)
    }
    fn camera_point(&mut self, start: bool, point: ee_base::math::types::Ge3DPoint) {
        self.ctx.run_state_mut().expect("effect run").set_camera_point(start, point);
    }
    fn load_graphic(
        &mut self,
        index: u32,
        sim_world: &mut crate::World,
    ) -> Option<(GraphicEffectId, crate::scenario::effect::GraphicKind)> {
        // Resolve the same definition with or without a presentation sink.
        // Keep the table alive across a potentially reentrant media load.
        let table = self.scene.session().shared.environment.graphic_effects();
        let graphic = table.id(index)?;

        self.graphic(crate::world::outputs::ScenarioGraphic::Load(graphic), sim_world);
        Some((graphic, crate::scenario::world_views::graphic_kind(table, graphic)))
    }
    fn unload_graphic(&mut self, graphic: GraphicEffectId, sim_world: &mut crate::World) {
        self.graphic(crate::world::outputs::ScenarioGraphic::Unload(graphic), sim_world)
    }
    fn weather(&mut self, graphic: GraphicEffectId, tiles: &[[i32; 2]], sim_world: &mut crate::World) {
        self.graphic(crate::world::outputs::ScenarioGraphic::Weather(graphic, tiles.to_vec()), sim_world)
    }
    fn place_graphic(
        &mut self,
        graphic: GraphicEffectId,
        placement: super::effect::GraphicPlacement,
        sim_world: &mut crate::World,
    ) {
        use super::effect::GraphicTarget;
        use crate::world::outputs::ScenarioGraphic;
        let mut index = 0;
        while let Some(target) = self.scene.edit(|edit| edit.place_graphic(placement, graphic, &mut index), sim_world) {
            match target {
                GraphicTarget::IconQueued => continue,
                GraphicTarget::Point(point) => {
                    self.ctx.run_state_mut().expect("effect run").mPoint = point;
                    self.graphic(ScenarioGraphic::Placed(graphic, point), sim_world);
                    break;
                }
                GraphicTarget::Between(units) => self.graphic(ScenarioGraphic::Between(graphic, units), sim_world),
                GraphicTarget::Unit(unit) => self.graphic(ScenarioGraphic::Unit(graphic, unit), sim_world),
            }
        }
    }
    fn effect_unit(&mut self, id: u32, sim_world: &crate::World) -> Option<crate::scenario::effect::EffectUnit> {
        self.scene.records(|records| records.saved(id).effect(), sim_world)
    }
}
