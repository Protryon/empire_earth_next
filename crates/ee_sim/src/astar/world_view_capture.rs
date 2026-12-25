//! ASRN view records. The four argument words have different meanings for
//! each question. Keep their ordering and missing-value rules in this writer.
//! A path area, a blocker and a modifier cost each produce two consecutive
//! answers from the same read.
use super::{
    EeAStarBlocker, EeAStarContinentInfo, EeAStarPathAreaInfo, EeAStarWorldView, ForestKind, PlayerId, SavedUnitId,
    TerrainType, TileStep,
};
use crate::astar::search_note::NoteKind;
use crate::units::uu_tiles::Tile;

pub(super) enum Answer {
    HasTile(Tile, bool),
    Terrain(Tile, TerrainType),
    Edge(Tile, bool),
    HasUnits(Tile, bool),
    AiValue(Tile, i32),
    HeightLevel(Tile, i32),
    ContinentId(Tile, u16),
    ContinentAt(Tile, EeAStarContinentInfo),
    TileFlag(Tile, i32),
    TileValue(Tile, i32),
    PathAreaAt(Tile, EeAStarPathAreaInfo),
    PathArea(u16, EeAStarPathAreaInfo),
    StoredPathAreaId(Tile, u32),
    ChokeTile(i32, Option<u32>),
    ResourceKind(Tile, Option<ForestKind>),
    HasBlocker(Tile, bool),
    FirstBlockerId(Tile, Option<SavedUnitId>),
    FirstBlocker(Tile, Option<EeAStarBlocker>),
    FirstObstacleId(Tile, Option<SavedUnitId>),
    OwnWallFirst(Tile, PlayerId, bool),
    AreaGateOwner(Tile, PlayerId, Option<SavedUnitId>),
    SectorGateOwner(Tile, PlayerId, Option<SavedUnitId>),
    LiveDock(Tile, bool),
    LiveSpaceDock(Tile, bool),
    CanMoveOn(TerrainType, Option<SavedUnitId>, bool),
    ArePassable(Tile, Option<SavedUnitId>, bool),
    CrowdCost(Tile, Option<SavedUnitId>, i32),
    IsWide(Option<SavedUnitId>, bool),
    FormationRank(Option<SavedUnitId>, i32),
    IgnoresFormation(Option<SavedUnitId>, bool),
    RankProbe(Tile, Option<SavedUnitId>, u16, bool),
    CanEnter { tile: Tile, at_goal: bool, allowed: bool },
    ModifierCost(TileStep, i32),
}

impl EeAStarWorldView {
    pub(super) fn record(&mut self, answer: Answer) {
        use Answer::*;
        if self.quiet {
            return;
        }
        let mut emit = |args, value| {
            self.notes.answer(NoteKind::View, args, value);
        };
        // Walkers use zero for an absent unit. Blocker and gate results use -1.
        let walker = |id: Option<SavedUnitId>| id.map_or(0, |id| id.raw() as i32);
        match answer {
            HasTile([x, y], found) => emit([1, x, y, 0, 0], found.into()),
            Terrain([x, y], terrain) => emit([2, x, y, 0, 0], terrain.raw()),
            Edge([x, y], edge) => emit([3, x, y, 0, 0], edge.into()),
            HasUnits([x, y], occupied) => emit([4, x, y, 0, 0], occupied.into()),
            AiValue([x, y], value) => emit([5, x, y, 0, 0], value),
            HeightLevel([x, y], height) => emit([6, x, y, 0, 0], height),
            ContinentId([x, y], id) => emit([7, x, y, 0, 0], id.into()),
            ContinentAt([x, y], info) => emit([8, x, y, info.category.map_or(0, |c| c as i32), 0], info.id.into()),
            TileFlag([x, y], flag) => emit([9, x, y, 0, 0], flag),
            TileValue([x, y], value) => emit([10, x, y, 0, 0], value),
            PathAreaAt([x, y], info) => {
                emit([11, x, y, info.id.into(), info.continent_id.into()], info.found.into());
                emit([11, x, y, 0, 0], info.kind.map_or(0, |k| k as i32));
            }
            PathArea(id, info) => {
                emit([12, id.into(), 0, info.continent_id.into(), info.kind.map_or(0, |k| k as i32)], info.id.into())
            }
            StoredPathAreaId([x, y], id) => emit([13, x, y, 0, 0], id as i32),
            ChokeTile(index, tile) => emit([14, index, 0, tile.unwrap_or_default() as i32, 0], tile.is_some().into()),
            ResourceKind([x, y], kind) => emit([15, x, y, 0, 0], kind.map_or(0, |k| k as i32)),
            HasBlocker([x, y], found) => emit([16, x, y, 0, 0], found.into()),
            FirstBlockerId([x, y], id) => emit([17, x, y, 0, 0], SavedUnitId::to_record(id)),
            FirstBlocker([x, y], blocker) => {
                let id = SavedUnitId::to_record(blocker.and_then(|b| b.unit_id));
                let player = blocker.map_or(PlayerId::GAIA, |b| b.player_id);
                emit([18, x, y, id, player.raw().into()], blocker.is_some().into());
                let gate = blocker.is_some_and(|b| b.is_gate);
                let wall = blocker.is_some_and(|b| b.is_wall);
                emit([18, x, y, wall.into(), 0], gate.into());
            }
            FirstObstacleId([x, y], id) => emit([19, x, y, 0, 0], SavedUnitId::to_record(id)),
            OwnWallFirst([x, y], owner, found) => emit([20, x, y, owner.raw().into(), 0], found.into()),
            AreaGateOwner([x, y], owner, id) => emit([21, x, y, owner.raw().into(), 0], SavedUnitId::to_record(id)),
            SectorGateOwner([x, y], owner, id) => emit([22, x, y, owner.raw().into(), 0], SavedUnitId::to_record(id)),
            LiveDock([x, y], found) => emit([23, x, y, 0, 0], found.into()),
            LiveSpaceDock([x, y], found) => emit([24, x, y, 0, 0], found.into()),
            CanMoveOn(terrain, id, allowed) => emit([25, terrain.raw(), 0, walker(id), 0], allowed.into()),
            ArePassable([x, y], id, allowed) => emit([26, x, y, walker(id), 0], allowed.into()),
            CrowdCost([x, y], id, cost) => emit([27, x, y, walker(id), 0], cost),
            IsWide(id, wide) => emit([28, 0, 0, walker(id), 0], wide.into()),
            FormationRank(id, rank) => emit([29, 0, 0, walker(id), 0], rank),
            IgnoresFormation(id, ignores) => emit([30, 0, 0, walker(id), 0], ignores.into()),
            RankProbe([x, y], id, continent, blocked) => emit([31, x, y, walker(id), continent.into()], blocked.into()),
            CanEnter { tile: [x, y], at_goal, allowed } => emit([32, x, y, at_goal.into(), 0], allowed.into()),
            ModifierCost(step, cost) => {
                for from in [step.from, step.modifier_parent()] {
                    emit([33, step.to.x, step.to.y, from.x, from.y], cost);
                }
            }
        }
    }
}
