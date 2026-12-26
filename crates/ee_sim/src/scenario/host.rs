//! Reads may evaluate a condition or object, or advance the random stream.
//! Keep each query in the same order as its caller's decision.

use super::area::AreaPoint;
use super::condition::PlayerCapture;
use crate::game_ids::ResourceType;
use crate::ids::PlayerId;
use crate::ids::{ClassId, UnitHandle};
use crate::scenario::placement::{NearMode, NearScan, NearStep, ReachTarget, TileQuery};
use crate::scenario::player::SetAttribute;
use crate::units::player_stats::Statistic;
use crate::units::uu_tiles::TileSquare;
use crate::world::graphic_effects::GraphicEffectId;

/// The inputs to a single scenario query. No query holds a world borrow.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ScenarioRead {
    #[cfg(test)]
    NumPlayers,
    PlayerExists(PlayerId),
    #[cfg(test)]
    PlayerHuman(PlayerId),
    PlayerComputer(PlayerId),
    Random(i32, i32),
    Enemy(PlayerId, PlayerId),
    Resource(PlayerId, ResourceType),
    Population(PlayerId),
    PopulationLimit(PlayerId),
    UnitCount(PlayerId),
    ComputerDifficulty(PlayerId),
    Variable(PlayerId, i32),
    Tribute(PlayerId, i32),
    Statistic(PlayerId, Statistic),
    MiningLimit(PlayerId),
    #[cfg(test)]
    Condition(i32),
    CaptureSeed,
    PlayerId(PlayerId),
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
    /// Effects use the starting count as a bound. Each lookup consults the
    /// current list because a callback can replace or remove members.
    fn member_count(&self, _object: u32, _world: &crate::World) -> usize {
        panic!("unexpected object member count")
    }
    fn member_at(&self, _object: u32, _index: usize, _world: &crate::World) -> Option<crate::ids::SavedUnitId> {
        panic!("unexpected object member")
    }
    /// The retained object's selection filter, including zero for an
    /// object that is present but doesn't filter by selection.
    fn selection_check(&self, _object: u32, _world: &crate::World) -> Option<u32> {
        panic!("unexpected object selection lookup")
    }
    fn evaluate_members(&mut self, _object: u32, _include_dead: bool, _world: &mut crate::World) -> bool {
        panic!("unexpected member evaluation")
    }
    /// No area differs from a missing unit in an existing area.
    fn area_contains(&mut self, _index: u32, _point: AreaPoint, _world: &crate::World) -> Option<bool> {
        panic!("unexpected area query")
    }
    fn area_off_map(&mut self, _index: u32, _world: &crate::World) -> bool {
        panic!("unexpected off-map query")
    }
    fn tile_exists(&self, _tile: [i32; 2], _world: &crate::World) -> bool {
        panic!("unexpected tile lookup")
    }
    fn dry_tile(&self, _tile: [i32; 2], _world: &crate::World) -> bool {
        panic!("unexpected terrain lookup")
    }
    fn class_tile_size(&self, _class: ClassId, _world: &crate::World) -> i32 {
        panic!("unexpected class size query")
    }
    fn block_takes(&self, _class: ClassId, _square: TileSquare, _world: &crate::World) -> bool {
        panic!("unexpected placement block query")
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
        _object: u32,
        _mode: NearMode,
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
    ) -> (Option<PlayerId>, Vec<PlayerId>);

    #[cfg(test)]
    fn select_players(
        &mut self,
        kind: super::condition::PlayerSelector,
        single: bool,
        sim_world: &mut crate::World,
    ) -> (Option<PlayerId>, Vec<PlayerId>) {
        let count = self.read(ScenarioRead::NumPlayers, sim_world) as u32;
        let choices = super::condition::PlayerChoice::read(kind, count, |slot, human| {
            let op = if human { ScenarioRead::PlayerHuman(slot) } else { ScenarioRead::PlayerComputer(slot) };
            self.read(op, sim_world) != 0
        });
        choices.resolve(single, |low, high| self.read(ScenarioRead::Random(low, high), sim_world) as i32)
    }
    /// Capture the choice before the caller can perform another draw.
    fn players(&mut self, _record: PlayerCapture<'_>, _sim_world: &crate::World) {}
    /// A read of two arguments.
    fn set_player_attribute(&mut self, _player: PlayerId, _change: SetAttribute, _sim_world: &mut crate::World) {}
    fn create_unit(&mut self, _player: PlayerId, _unit_type: ClassId, _sim_world: &mut crate::World) {}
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
            AreaTarget::Tiles(self.tiles(TileQuery::Area(index), sim_world))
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
    /// The effect with a database number, and how it is placed.
    fn graphic_kind(&mut self, _index: u32) -> Option<(GraphicEffectId, crate::scenario::effect::GraphicKind)> {
        None
    }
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
    fn member_count(&self, object: u32, world: &crate::World) -> usize {
        self.scene.records(
            |records| records.current_lists().object(object as usize).map_or(0, |object| object.units.items.len()),
            world,
        )
    }
    fn member_at(&self, object: u32, index: usize, world: &crate::World) -> Option<crate::ids::SavedUnitId> {
        self.scene.records(
            |records| {
                records
                    .current_lists()
                    .object(object as usize)?
                    .units
                    .items
                    .get(index)
                    .copied()
                    .map(crate::ids::SavedUnitId::new)
            },
            world,
        )
    }
    fn selection_check(&self, object: u32, world: &crate::World) -> Option<u32> {
        self.scene.selection_check(object, world)
    }
    fn evaluate_members(&mut self, object: u32, include_dead: bool, world: &mut crate::World) -> bool {
        super::entry::evaluate_indexed(self.scene, object, include_dead, world).unwrap_or(false)
    }
    fn area_contains(&mut self, index: u32, point: AreaPoint, world: &crate::World) -> Option<bool> {
        self.scene.area_contains(index, point, world)
    }
    fn area_off_map(&mut self, index: u32, world: &crate::World) -> bool {
        self.scene.records(
            |records| records.current_lists().area(index as usize).is_some_and(|area| area.fields.is_off_map()),
            world,
        )
    }
    fn tile_exists(&self, tile: [i32; 2], world: &crate::World) -> bool {
        self.scene.tile_exists(tile, world)
    }
    fn dry_tile(&self, tile: [i32; 2], world: &crate::World) -> bool {
        super::object_reads::dry_tile_at(world, tile)
    }
    fn class_tile_size(&self, class: ClassId, world: &crate::World) -> i32 {
        self.scene.class_tile_size(class, world)
    }
    fn block_takes(&self, class: ClassId, square: TileSquare, world: &crate::World) -> bool {
        crate::units::uu_ffi::block_takes_at(world, None, class, square.origin, [square.side; 2])
    }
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
            ReachTarget::Unit(other) => {
                crate::units::u12a_small::is_in_reach(Default::default(), &mut game, Some(unit), other, sim_world)
            }
            ReachTarget::Tile((x, y)) => {
                crate::units::cu_world::can_reach_tile(&mut game, Some(unit), i64::from(x), i64::from(y), sim_world)
            }
        }
    }

    fn placement_sources(
        &mut self,
        object: u32,
        mode: NearMode,
        sim_world: &crate::World,
    ) -> Vec<super::placement::PlacementSource> {
        self.scene.records(|records| records.placement_sources(object as usize, mode), sim_world)
    }

    fn select_players(
        &mut self,
        kind: super::condition::PlayerSelector,
        single: bool,
        sim_world: &mut crate::World,
    ) -> (Option<PlayerId>, Vec<PlayerId>) {
        self.scene.player_choice(kind, sim_world).resolve(single, |low, high| self.scene.draw(low, high, sim_world))
    }

    fn read(&mut self, op: ScenarioRead, sim_world: &mut crate::World) -> i64 {
        if let Some(value) = super::world_views::read_from(self.scene, op, sim_world) {
            return value;
        }
        super::host_native::read(self.scene, op, sim_world)
    }
    #[cfg(not(test))]
    fn players(&mut self, record: PlayerCapture<'_>, sim_world: &crate::World) {
        crate::scenario::sm_capture_game::capture_players(self.scene, record, sim_world)
    }
    fn create_unit(&mut self, player: PlayerId, unit_type: ClassId, sim_world: &mut crate::World) {
        crate::scenario::placement_effects::create_unit(self, player, unit_type, sim_world);
    }
    fn set_player_attribute(&mut self, player: PlayerId, request: SetAttribute, sim_world: &mut crate::World) {
        crate::scenario::entry::set_player_attribute(self.scene, self.ctx.effect(), player, request, sim_world)
    }
    fn tiles(&mut self, op: TileQuery, sim_world: &mut crate::World) -> Vec<(i32, i32)> {
        if let TileQuery::Area(index) = op {
            return match crate::scenario::entry::area_tiles(self.scene, index, AreaRequest::Placement, sim_world) {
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
        let goal = self.ctx.run_state_mut().expect("effect run").goal;
        crate::units::load::load_unit_tile(self.scene.owner(), goal, sim_world)
    }
    fn camera_point(&mut self, start: bool, point: ee_base::math::types::Ge3DPoint) {
        self.ctx.run_state_mut().expect("effect run").set_camera_point(start, point);
    }
    fn graphic_kind(&mut self, index: u32) -> Option<(GraphicEffectId, crate::scenario::effect::GraphicKind)> {
        // Resolve the same definition with or without a presentation sink.
        let table = self.scene.session().shared.environment.graphic_effects();
        let graphic = table.id(index)?;
        Some((graphic, crate::scenario::world_views::graphic_kind(table, graphic)))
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
                    self.ctx.run_state_mut().expect("effect run").point = point;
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
