//! The goals' world searches (RUST_PLAN R5b.4, round 22): the build/repair and gather goals' helpers over the host's
//! calls: the radius searches of the next job (`EEHelpBuildNearby` 0x61eb31, `BuildFarms`' search 0x62333b) and the
//! footprint tests (`IsBuildSiteTaken` 0x61f4f5, `IsFootprintClear` 0x61f5fc, `IsSiteFreeOfUnits` 0x61f85e), and the
//! gathering (`BeginGathering` 0x622ae2, `Work` 0x62410b, `SearchNavalResource`'s world part 0x624250). A unit's fields
//! come from the goals' unit record ([`EeUnitsBuildUnit`]); the tile and radius queries, the tile standing test, the
//! gathering's effects and the goal calls are host operations.

use crate::game_ids::ResourceType;
use crate::ids::{ClassId, GoalId, PlayerHandle, UnitHandle};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitCategory;
use crate::units::build::BuildHost;
use crate::units::gather::GatherHost;
use crate::units::rust_goal::EeUnitsBuildUnit;
use ee_data::known;

/// the build/repair search radius (0x447404)
const BUILD_REPAIR_RADIUS: f32 = 4.0;

pub enum BuildRange {
    Repair,
    Sight,
}

impl BuildRange {
    pub(super) fn circle(self, unit: &EeUnitsBuildUnit) -> ([f32; 2], f32) {
        let radius = match self {
            Self::Repair => BUILD_REPAIR_RADIUS,
            Self::Sight => unit.line_of_sight,
        };
        ([unit.tile_x as f32, unit.tile_y as f32], radius)
    }
}

/// The world queries of the searches (the FFI adapter; the tests' mock).
pub trait WorldHost: BuildHost {
    /// Resolve the unit and its ordered region scan before any goal callbacks.
    fn build_area(
        &mut self,
        unit: Option<UnitHandle>,
        range: BuildRange,
        sim_world: &crate::World,
    ) -> (EeUnitsBuildUnit, Vec<UnitHandle>);
    /// the unit's class's `ActionChanged(unit)`
    fn action_changed(&mut self, unit: UnitHandle, sim_world: &mut crate::World);
    /// `EEUGRust::NewBuildRepair(player, target, false)`; a gather goal's `SetGatherStorage(storage)`
    fn new_build_goal(
        &mut self,
        player: Option<PlayerHandle>,
        target: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> GoalId;
    fn set_gather_storage(&mut self, goal: GoalId, storage: Option<UnitHandle>, sim_world: &mut crate::World);
}

/// 0x61eb31 `EEHelpBuildNearby`: the unit helps build the first unbuilt, paid-for land building of its player
/// within 4 tiles of the target (a build goal, the move to the site)
pub fn help_build_nearby(h: &mut dyn WorldHost, unit: UnitHandle, target: UnitHandle, sim_world: &mut crate::World) {
    let (_, units) = h.build_area(Some(target), BuildRange::Repair, sim_world);
    let player = h.build_unit(Some(unit), sim_world).player;
    for u in units {
        let r = h.build_unit(Some(u), sim_world);
        if !r.built && u != target && r.hit_points > 0 && r.land_building && r.paid_for && r.player == player {
            let goal = h.new_build_goal(r.player, Some(u), sim_world);
            h.set_goal(unit, goal, 0, 0, sim_world);
            h.start_action(unit, EEUnitActionID::kActionMoveToRepairSite, sim_world);
            return;
        }
    }
}

/// 0x62333b `BuildFarms`' search: a build goal (queued, the gather goal's storage) for each unfinished living
/// settlement or town centre of the gatherer's player within its line of sight, the list walked from its end
pub fn build_farms(h: &mut dyn WorldHost, unit: UnitHandle, goal: GoalId, sim_world: &mut crate::World) {
    let (u, units) = h.build_area(Some(unit), BuildRange::Sight, sim_world);
    for &x in units.iter().rev() {
        let r = h.build_unit(Some(x), sim_world);
        if (r.unit_type != known::unit::B_SETTLEMENT && r.unit_type != known::unit::B_TOWN_CENTER)
            || r.player != u.player
            || r.hit_points <= 0
            || r.built
        {
            continue;
        }
        let build = h.new_build_goal(u.player, Some(x), sim_world);
        h.set_gather_storage(goal, Some(x), sim_world);
        h.set_goal(unit, build, 1, 0, sim_world);
        h.action_changed(unit, sim_world);
    }
}

/// A build-site decision reads the entire footprint, gate chain and
/// occupants from one generation of the map. No host calls inside the scan.
pub(super) trait SiteRecords {
    fn site_unit(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> EeUnitsBuildUnit;
    /// `EEGetFootprintTiles(unit, tiles)`; the units on them (`EEGetUnitsOn`)
    fn footprint_tiles(&mut self, unit: Option<UnitHandle>) -> Vec<(i32, i32)>;
    fn footprint_units(&mut self, unit: Option<UnitHandle>) -> Vec<UnitHandle>;
    /// `EEGetBlockingUnits` / `EEGetMovableTileUnits(player, type, map tile (x, y), 0, units)`: the units
    fn blocking_units(&mut self, player: Option<PlayerHandle>, unit_type: ClassId, x: i32, y: i32) -> Vec<UnitHandle>;
    fn movable_units(&mut self, player: Option<PlayerHandle>, unit_type: ClassId, x: i32, y: i32) -> Vec<UnitHandle>;
    /// `EEGetTileUnitStanding(unit, player, type, false)`
    fn tile_standing(
        &mut self,
        unit: UnitHandle,
        player: Option<PlayerHandle>,
        unit_type: ClassId,
        sim_world: &crate::World,
    ) -> i32;
}

/// a gate's own parts (its first part and every next one); none for another building
fn gate_parts(h: &mut impl SiteRecords, target: Option<UnitHandle>, sim_world: &crate::World) -> Vec<UnitHandle> {
    let mut parts = Vec::new();
    let t = h.site_unit(target, sim_world);
    if t.category != EEUnitCategory::kUnitCategoryGate {
        return parts;
    }
    let mut part = t.first;
    while let Some(at) = part {
        parts.push(at);
        part = h.site_unit(part, sim_world).next;
    }
    parts
}

/// 0x61f4f5 `IsBuildSiteTaken`: units other than the building block a tile of its footprint
pub(super) fn site_taken(
    h: &mut impl SiteRecords,
    target: Option<UnitHandle>,
    player: Option<PlayerHandle>,
    unit_type: ClassId,
) -> bool {
    for (x, y) in h.footprint_tiles(target) {
        let units = h.blocking_units(player, unit_type, x, y);
        if units.len() > 1 || (units.len() == 1 && Some(units[0]) != target) {
            return true;
        }
    }
    false
}

/// 0x61f5fc `IsFootprintClear`: no blocking or movable unit stands on the footprint (the building, a runway under
/// type 0x42 and a gate's own parts excepted); farms (0x2a, 0x33a) always pass. A tile off the map holds no unit.
pub(super) fn footprint_clear(
    h: &mut impl SiteRecords,
    target: Option<UnitHandle>,
    player: Option<PlayerHandle>,
    unit_type: ClassId,
    sim_world: &crate::World,
) -> bool {
    if sim_world.type_has_role(ee_data::unit_roles::Role::Farm, unit_type) {
        return true;
    }
    let linked = gate_parts(h, target, sim_world);
    let mut result = true;
    for (x, y) in h.footprint_tiles(target) {
        let mut units = h.blocking_units(player, unit_type, x, y);
        let alone = units.len() == 1;
        if units.is_empty()
            || (alone && Some(units[0]) == target)
            || (alone
                && unit_type == known::unit::B_AIRPORT
                && h.site_unit(Some(units[0]), sim_world).unit_type == known::unit::B_AIRPORT_RUNWAY)
        {
            units = h.movable_units(player, unit_type, x, y);
            result = units.is_empty();
        } else {
            result = false;
        }
        if !result && !linked.is_empty() {
            result = units.iter().any(|u| linked.contains(u));
        }
        if !result {
            break;
        }
    }
    result
}

/// 0x61f85e `IsSiteFreeOfUnits`: no unit on the footprint stands in the way (standing 2) and no foundation above 1
/// hit point is there (the building, the player's runway under type 0x42 and a gate's own parts excepted)
pub(super) fn site_free(
    h: &mut impl SiteRecords,
    target: Option<UnitHandle>,
    player: Option<PlayerHandle>,
    unit_type: ClassId,
    sim_world: &crate::World,
) -> bool {
    let units = h.footprint_units(target);
    let linked = gate_parts(h, target, sim_world);
    let mut result = true;
    for u in units {
        if Some(u) == target {
            continue;
        }
        let r = h.site_unit(Some(u), sim_world);
        if (r.unit_type == known::unit::B_AIRPORT_RUNWAY && unit_type == known::unit::B_AIRPORT && r.player == player)
            || linked.contains(&u)
        {
            continue;
        }
        result = h.tile_standing(u, player, unit_type, sim_world) != 2;
        if r.foundation && r.hit_points > 1 {
            result = false;
        }
        if !result {
            break;
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::build::tests::{World, P};

    impl SiteRecords for World {
        fn site_unit(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> EeUnitsBuildUnit {
            self.build_unit(unit, sim_world)
        }
        fn footprint_tiles(&mut self, _unit: Option<UnitHandle>) -> Vec<(i32, i32)> {
            self.footprint.clone()
        }
        fn footprint_units(&mut self, _unit: Option<UnitHandle>) -> Vec<UnitHandle> {
            self.footprint_units.clone()
        }
        fn blocking_units(&mut self, _p: Option<PlayerHandle>, _t: ClassId, x: i32, y: i32) -> Vec<UnitHandle> {
            self.log.push(format!("blocking {x},{y}"));
            self.blocking.get(&(x, y)).cloned().unwrap_or_default()
        }
        fn movable_units(&mut self, _p: Option<PlayerHandle>, _t: ClassId, x: i32, y: i32) -> Vec<UnitHandle> {
            self.log.push(format!("movable {x},{y}"));
            self.movable.get(&(x, y)).cloned().unwrap_or_default()
        }
        fn tile_standing(
            &mut self,
            unit: UnitHandle,
            _p: Option<PlayerHandle>,
            _t: ClassId,
            _sim_world: &crate::World,
        ) -> i32 {
            self.standing.get(&unit).copied().unwrap_or(0)
        }
    }

    impl WorldHost for World {
        fn build_area(
            &mut self,
            unit: Option<UnitHandle>,
            range: BuildRange,
            sim_world: &crate::World,
        ) -> (EeUnitsBuildUnit, Vec<UnitHandle>) {
            let record = self.build_unit(unit, sim_world);
            let (center, radius) = range.circle(&record);
            self.log.push(format!("radius {center:?} {radius}"));
            (record, self.radius_units.clone())
        }
        fn action_changed(&mut self, unit: UnitHandle, _sim_world: &mut crate::World) {
            self.log.push(format!("changed {unit:x}"));
        }
        fn new_build_goal(
            &mut self,
            player: Option<PlayerHandle>,
            target: Option<UnitHandle>,
            _sim_world: &mut crate::World,
        ) -> GoalId {
            self.log.push(format!(
                "build {player:x} {target:x}",
                player = PlayerHandle::opt_u64(player),
                target = UnitHandle::opt_u64(target)
            ));
            GoalId::fixture(0x8000 + UnitHandle::opt_u64(target) as u32)
        }
        fn set_gather_storage(&mut self, goal: GoalId, storage: Option<UnitHandle>, _sim_world: &mut crate::World) {
            self.log.push(format!(
                "storage {goal:x} {storage:x}",
                goal = GoalId::tag(goal),
                storage = UnitHandle::opt_u64(storage)
            ));
        }
    }

    const U: UnitHandle = UnitHandle::fixture(0x1000);
    const Q: PlayerHandle = PlayerHandle::fixture(0x51);

    fn unit(w: &mut World, u: UnitHandle, player: PlayerHandle, unit_type: ClassId, hp: i32) -> &mut EeUnitsBuildUnit {
        let r = w.unit(u);
        r.player = Some(player);
        r.unit_type = unit_type;
        r.hit_points = hp;
        r
    }

    #[test]
    fn help_build_takes_the_first_fit_in_list_order() {
        let sim_world = &mut crate::World::new();
        let mut w = World::default();
        unit(&mut w, U, P, ClassId::new(1), 10);
        let t = unit(&mut w, UnitHandle::fixture(0x2000), P, ClassId::new(2), 10);
        (t.tile_x, t.tile_y) = (7, 9);
        // built; another player's; not paid for; no land building; dead; the fit; a second fit
        for (i, (built, player, paid, land, hp)) in [
            (true, P, true, true, 5),
            (false, Q, true, true, 5),
            (false, P, false, true, 5),
            (false, P, true, false, 5),
            (false, P, true, true, 0),
            (false, P, true, true, 5),
            (false, P, true, true, 5),
        ]
        .into_iter()
        .enumerate()
        {
            let r = unit(&mut w, UnitHandle::fixture(0x3000 + i), player, ClassId::new(3), hp);
            (r.built, r.paid_for, r.land_building) = (built, paid, land);
            w.radius_units.push(UnitHandle::from_u64(0x3000 + i as u64).unwrap());
        }
        w.radius_units.insert(0, UnitHandle::fixture(0x2000)); // the target itself is passed over
        help_build_nearby(&mut w, U, UnitHandle::fixture(0x2000), sim_world);
        assert_eq!(
            w.log,
            vec![
                "radius [7.0, 9.0] 4",
                "build 50 3005",
                "set goal 1000 b005 0 0",
                "start 1000 kActionMoveToRepairSite"
            ]
        );
        // nothing fits: no goal
        let mut w2 = World::default();
        unit(&mut w2, U, P, ClassId::new(1), 10);
        unit(&mut w2, UnitHandle::fixture(0x2000), P, ClassId::new(2), 10);
        help_build_nearby(&mut w2, U, UnitHandle::fixture(0x2000), sim_world);
        assert_eq!(w2.log.len(), 1);
    }

    #[test]
    fn build_farms_walks_from_the_end() {
        let sim_world = &mut crate::World::new();
        let mut w = World::default();
        let u = unit(&mut w, U, P, ClassId::new(1), 10);
        (u.tile_x, u.tile_y, u.line_of_sight) = (3, 4, 6.5);
        unit(&mut w, UnitHandle::fixture(0x10), P, known::unit::B_SETTLEMENT, 5);
        unit(&mut w, UnitHandle::fixture(0x11), P, known::unit::B_TOWN_CENTER, 5);
        unit(&mut w, UnitHandle::fixture(0x12), P, known::unit::B_SETTLEMENT, 5).built = true;
        unit(&mut w, UnitHandle::fixture(0x13), Q, known::unit::B_SETTLEMENT, 5);
        unit(&mut w, UnitHandle::fixture(0x14), P, known::unit::B_SETTLEMENT, 0);
        unit(&mut w, UnitHandle::fixture(0x15), P, ClassId::new(7), 5);
        w.radius_units = vec![
            UnitHandle::fixture(0x10),
            UnitHandle::fixture(0x11),
            UnitHandle::fixture(0x12),
            UnitHandle::fixture(0x13),
            UnitHandle::fixture(0x14),
            UnitHandle::fixture(0x15),
        ];
        build_farms(&mut w, U, GoalId::fixture(0x9000), sim_world);
        assert_eq!(
            w.log,
            vec![
                "radius [3.0, 4.0] 6.5",
                "build 50 11",
                "storage 9000 11",
                "set goal 1000 8011 1 0",
                "changed 1000",
                "build 50 10",
                "storage 9000 10",
                "set goal 1000 8010 1 0",
                "changed 1000",
            ]
        );
    }

    #[test]
    fn footprint_tests() {
        let sim_world = &mut crate::World::new();
        let b = UnitHandle::fixture(0x2000);
        let mut w = World::default();
        unit(&mut w, b, P, ClassId::new(5), 10);
        w.footprint = vec![(1, 1), (1, 2), (2, 1)];
        // free tiles: not taken, clear
        assert!(!site_taken(&mut w, Some(b), Some(P), ClassId::new(5)));
        assert!(footprint_clear(&mut w, Some(b), Some(P), ClassId::new(5), sim_world));
        // the building alone on a tile; a movable unit on another
        w.blocking.insert((1, 1), vec![b]);
        w.movable.insert((1, 2), vec![UnitHandle::fixture(0x30)]);
        assert!(!site_taken(&mut w, Some(b), Some(P), ClassId::new(5)));
        w.log.clear();
        assert!(!footprint_clear(&mut w, Some(b), Some(P), ClassId::new(5), sim_world));
        assert_eq!(w.log, vec!["blocking 1,1", "movable 1,1", "blocking 1,2", "movable 1,2"]);
        // farms always pass
        assert!(footprint_clear(&mut w, Some(b), Some(P), ClassId::new(0x2a), sim_world));
        assert!(footprint_clear(&mut w, Some(b), Some(P), ClassId::new(0x33a), sim_world));
        // another unit blocking: taken, not clear; a runway under type 0x42 counts as free
        w.movable.clear();
        w.blocking.insert((2, 1), vec![UnitHandle::fixture(0x40)]);
        assert!(site_taken(&mut w, Some(b), Some(P), ClassId::new(5)));
        assert!(!footprint_clear(&mut w, Some(b), Some(P), ClassId::new(5), sim_world));
        unit(&mut w, UnitHandle::fixture(0x40), P, known::unit::B_AIRPORT_RUNWAY, 10);
        assert!(!footprint_clear(&mut w, Some(b), Some(P), ClassId::new(5), sim_world));
        assert!(footprint_clear(&mut w, Some(b), Some(P), ClassId::new(0x42), sim_world));
        // a gate's own parts do not block it
        let g = w.unit(b);
        (g.category, g.first) = (EEUnitCategory::kUnitCategoryGate, Some(UnitHandle::fixture(0x50)));
        w.unit(UnitHandle::fixture(0x50)).next = Some(UnitHandle::fixture(0x40));
        assert!(footprint_clear(&mut w, Some(b), Some(P), ClassId::new(5), sim_world));

        // site free: the building, the player's runway under 0x42 and the gate's parts excepted
        let mut w = World::default();
        unit(&mut w, b, P, ClassId::new(5), 10);
        unit(&mut w, UnitHandle::fixture(0x40), P, known::unit::B_AIRPORT_RUNWAY, 10);
        unit(&mut w, UnitHandle::fixture(0x41), P, ClassId::new(3), 10);
        w.footprint_units = vec![b, UnitHandle::fixture(0x40), UnitHandle::fixture(0x41)];
        w.standing.insert(UnitHandle::fixture(0x40), 2);
        assert!(!site_free(&mut w, Some(b), Some(P), ClassId::new(5), sim_world));
        assert!(site_free(&mut w, Some(b), Some(P), ClassId::new(0x42), sim_world));
        assert!(!site_free(&mut w, Some(b), Some(Q), ClassId::new(0x42), sim_world));
        // a foundation above 1 hit point is in the way even when it stands aside
        w.footprint_units = vec![UnitHandle::fixture(0x41)];
        assert!(site_free(&mut w, Some(b), Some(P), ClassId::new(5), sim_world));
        w.unit(UnitHandle::fixture(0x41)).foundation = true;
        assert!(!site_free(&mut w, Some(b), Some(P), ClassId::new(5), sim_world));
        w.unit(UnitHandle::fixture(0x41)).hit_points = 1;
        assert!(site_free(&mut w, Some(b), Some(P), ClassId::new(5), sim_world));
    }
}

// ---- the gathering (round 22): `BeginGathering` (0x622ae2), `Work` (0x62410b), `SearchNavalResource`'s world part
// (0x624250), their effects host operations

/// Initial records for a gathering decision. A hit or animation callback
/// invalidates these observations, so subsequent steps reread the resource.
#[derive(Default)]
pub struct Harvest {
    pub(super) worker_category: Option<EEUnitCategory>,
    pub(super) animation: i32,
    pub(super) category: Option<EEUnitCategory>,
    pub(super) hit_points: i32,
    pub(super) resource_type: ResourceType,
    pub(super) unit_type: ClassId,
}

/// Resource and range sampled together before beginning a fish search.
#[derive(Clone, Copy)]
pub struct FishSearch {
    pub(super) fish: UnitHandle,
    pub(super) kind: ResourceType,
    pub(super) range: i32,
}

pub enum NavalAction {
    Idle,
    FindFish(FishSearch),
    Wait(f32),
}

impl NavalAction {
    pub(super) fn immediate(
        resource: UnitHandle,
        kind: ClassId,
        computer: bool,
        fish_search: impl FnOnce() -> (ResourceType, i32),
    ) -> Option<Self> {
        match kind {
            known::unit::B_FARM if computer => Some(Self::Idle),
            known::unit::RES_FISH => {
                let (kind, range) = fish_search();
                Some(Self::FindFish(FishSearch { fish: resource, kind, range }))
            }
            _ => None,
        }
    }
}

pub trait GatheringHost: WorldHost + GatherHost {
    fn harvest(&mut self, unit: UnitHandle, resource: Option<UnitHandle>, sim_world: &crate::World) -> Harvest;
    /// the resource's `TakeHit(unit, UMFloatToLong(unit's attack), 0, 1)`
    fn take_hit(&mut self, resource: Option<UnitHandle>, unit: UnitHandle, sim_world: &mut crate::World);
    /// Finish the hit or take one unit of resource, regrow trees and restart the timer.
    fn finish_work(&mut self, unit: UnitHandle, resource: Option<UnitHandle>, take: bool, sim_world: &mut crate::World);
    /// the unit's player's epoch has high-tech tools; its `ReleaseFireEffect()`; the mining beam to the resource
    /// (the unit's fire effect)
    fn prepare_tools(&mut self, unit: UnitHandle, sim_world: &mut crate::World) -> bool;
    /// Set the gathered type, then face the resource for a land citizen.
    fn adopt_resource(
        &mut self,
        unit: UnitHandle,
        resource: Option<UnitHandle>,
        work: AdoptResource,
        sim_world: &mut crate::World,
    );
    /// the naval citizen class's `FindResourceOfKind(unit, fish, fish, its sight times 5, the fish's type, ...)`
    fn find_fish(&mut self, unit: UnitHandle, search: FishSearch, sim_world: &mut crate::World) -> Option<UnitHandle>;
    /// A waiting worker starts physics and faces the resource before the animation draw.
    fn naval_start(&mut self, unit: UnitHandle, goal: GoalId, sim_world: &mut crate::World) -> NavalAction;
    fn can_fire_over_walls(&mut self, unit: UnitHandle, sim_world: &crate::World) -> bool;
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Facing {
    Point(Option<UnitHandle>),
    Square { x: i32, y: i32, size: i32 },
}

/// Resolve the live resource after animation and tool release. The mining
/// effect is queued before changing the carried type. Turning runs later.
pub struct AdoptResource {
    pub(super) kind: ResourceType,
    pub(super) face: Option<UnitHandle>,
    pub(super) beam: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum GatherCycle {
    Begin,
    Repeat,
}

impl super::step::UnitStep<'_> {
    pub(super) fn gather_timer(mut self, resource: Option<UnitHandle>, cycle: GatherCycle) {
        use super::dop_records::RecordUpdate;
        let unit = self.handle.expect("a live worker");
        super::goal_split::GatherTime::start(self.world, unit, resource);
        if cycle == GatherCycle::Begin {
            self.drop_path();
            super::gather::ResetPath(None).apply(self.world, unit);
            self.halt_goal(6);
        }
    }
}

impl crate::units::dop_records::RecordUpdate<UnitHandle> for AdoptResource {
    type Output = Option<Facing>;
    fn apply(self, world: &mut crate::World, unit: UnitHandle) -> Self::Output {
        use crate::units::cu_records::{ClassField, Query};
        // The unit keeps its beam, so that leaving the ore or the next gathering ends it.
        let beam = self.beam.then(|| {
            use crate::world::effects::{EffectPlace, EffectRequest};
            let resource = self.face.expect("ore gathering faces the resource");
            let [x, y, z] = super::unit_geom::position_of_in(world, resource);
            let graphic_effect = world
                .shared
                .graphic_effects
                .id(crate::game_ids::EEGraphicEffectID::kGraphicEffectSpaceCitizenMiningBeam as u32);
            let request = EffectRequest {
                graphic_effect,
                place: EffectPlace::UnitToPoint {
                    unit: Some(unit),
                    at: ee_base::math::types::Ge3DPoint { x, y, z },
                    goal_index: 0,
                },
            };
            world.create_effect(request).handle
        });
        if let Some(u) = world.units_mut().get_by_handle_mut(unit) {
            if let Some(beam) = beam {
                u.complex.fire_effect.value = beam.0;
            }
            u.unit.resource_type = self.kind;
        }
        let target = self.face?;
        let size = Query::Class(ClassField::TileSize).get(world, target) as i32;
        if size > 1 {
            Some(Facing::Square {
                x: Query::TileX.get(world, target) as i32,
                y: Query::TileY.get(world, target) as i32,
                size,
            })
        } else {
            Some(Facing::Point(Some(target)))
        }
    }
}

impl crate::units::step::UnitStep<'_> {
    fn regrow_tree(&mut self, resource: Option<UnitHandle>) -> Option<crate::astar::cm_world::Regrowth> {
        let tree = crate::world::UnitView::from_world_handle(self.world, resource)
            .and_then(|u| u.class_in(self.world))
            .is_some_and(|c| c.tree());
        if tree {
            crate::astar::cm_world::Regrowth::begin(self.world, resource, self.handle)
        } else {
            None
        }
    }

    /// Keep the previous resource linked until the usual release callback.
    pub(super) fn credit_gatherer(&mut self, resource: Option<UnitHandle>) -> crate::units::cu_world::LinkChange {
        if let Some(unit) = self.key.and_then(|id| self.world.units_mut().get_mut(id)) {
            unit.unit.resource_amount += 1;
        }
        let previous = crate::units::cu_records::LinkedUnit::LastResource.get(self.world, self.handle);
        crate::units::cu_world::LinkChange {
            previous,
            next: resource,
            link: crate::units::cu_records::Link::LastResource,
        }
    }
}

/// Start after animation and tool callbacks, or resume after a hit or depletion.
/// Keep work in one edit unless facing, a final release or tree creation calls out.
pub(super) enum GatherStep {
    Adopt(AdoptResource),
    Begin,
    Credit,
    Relink(super::cu_world::PendingLink),
    Regrow,
    Created(crate::astar::cm_world::Regrowth, Option<UnitHandle>),
}

pub(super) enum GatherCall {
    Turn(Facing),
    Release(super::cu_world::PendingLink, super::step::FinalRelease),
    Tree(crate::astar::cm_world::Regrowth),
}

impl GatherStep {
    pub(super) fn advance(
        self,
        mut step: super::step::UnitStep<'_>,
        resource: Option<UnitHandle>,
    ) -> Option<GatherCall> {
        use super::{cu_world::PendingLink, dop_records::RecordUpdate, step::UnitStep};
        let unit = step.handle;
        let regrowth = match self {
            Self::Adopt(work) => {
                if let Some(target) = work.apply(step.world, unit.expect("a live worker")) {
                    return Some(GatherCall::Turn(target));
                }
                step.gather_timer(resource, GatherCycle::Begin);
                return None;
            }
            Self::Begin => {
                step.gather_timer(resource, GatherCycle::Begin);
                return None;
            }
            Self::Created(tree, handle) => tree.created(step.world, handle),
            Self::Credit => {
                let change = step.credit_gatherer(resource);
                if let Some((link, last)) = PendingLink::begin(UnitStep::for_tick(step.world, unit), change) {
                    return Some(GatherCall::Release(link, last));
                }
                step.regrow_tree(resource)
            }
            Self::Relink(link) => {
                link.finish(UnitStep::for_tick(step.world, unit));
                step.regrow_tree(resource)
            }
            Self::Regrow => step.regrow_tree(resource),
        };
        if let Some(tree) = regrowth {
            return Some(GatherCall::Tree(tree));
        }
        step.gather_timer(resource, GatherCycle::Repeat);
        None
    }
}

fn on_land(category: Option<EEUnitCategory>) -> bool {
    matches!(category, Some(EEUnitCategory::kUnitCategoryLandCitizen | EEUnitCategory::kUnitCategoryLand))
}

/// 0x622ae2 `BeginGathering`: the animation for the resource (hunt, farm, chop, mine; with high-tech tools the fire
/// effect released, a mining beam for ore), the resource type, facing it, the work timer, the gatherer stopped
pub fn begin_gathering(
    h: &mut dyn GatheringHost,
    unit: UnitHandle,
    resource: UnitHandle,
    sim_world: &mut crate::World,
) {
    let r = h.harvest(unit, Some(resource), sim_world);
    let mut beam = false;
    if r.worker_category == Some(EEUnitCategory::kUnitCategoryNavalCitizen) {
        h.set_animation(unit, 0xb, sim_world);
    } else if on_land(r.category) {
        h.set_animation(unit, if r.hit_points > 0 { 0xb } else { 0xa }, sim_world);
    } else {
        match r.resource_type {
            ResourceType::FOOD => {
                h.set_animation(unit, if r.unit_type == known::unit::B_FARM { 6 } else { 0xa }, sim_world)
            }
            ResourceType::WOOD => {
                h.set_animation(unit, 3, sim_world);
                h.prepare_tools(unit, sim_world);
            }
            ResourceType::STONE | ResourceType::GOLD | ResourceType::IRON => {
                h.set_animation(unit, 9, sim_world);
                beam = h.prepare_tools(unit, sim_world);
            }
            _ => {}
        }
    }
    h.adopt_resource(
        unit,
        Some(resource),
        AdoptResource {
            kind: r.resource_type,
            face: (r.worker_category != Some(EEUnitCategory::kUnitCategoryNavalCitizen)).then_some(resource),
            beam,
        },
        sim_world,
    );
}

/// 0x62410b `Work`: one gathering tick: a living resource but a farm is hit with the gatherer's attack, else one unit
/// of it is taken; the animation follows; a tree regrows; the work timer restarts
pub fn gather_work(
    h: &mut dyn GatheringHost,
    unit: UnitHandle,
    resource: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    let r = h.harvest(unit, resource, sim_world);
    let state = i64::from(r.animation);
    let hit = r.hit_points != 0 && r.unit_type != known::unit::B_FARM;
    if hit {
        h.take_hit(resource, unit, sim_world);
        let r = h.build_unit(resource, sim_world);
        if on_land(Some(r.category)) {
            let state_new = i64::from(r.hit_points > 0) + 10;
            if state_new != state {
                h.set_animation(unit, state_new, sim_world);
            }
        }
    } else if on_land(r.category) && state != 10 {
        h.set_animation(unit, 10, sim_world);
    }
    h.finish_work(unit, resource, !hit, sim_world);
}

/// 0x624250 `SearchNavalResource`'s world part: 0 idle (no resource, or a computer player's farm), 1 another fish
/// (the result), 2 nothing, 3 waits facing the resource (animation 7 or 8 by the physics draw)
pub fn naval_search(
    h: &mut dyn GatheringHost,
    unit: UnitHandle,
    goal: GoalId,
    sim_world: &mut crate::World,
) -> (i64, Option<UnitHandle>) {
    match h.naval_start(unit, goal, sim_world) {
        NavalAction::Idle => (0, None),
        NavalAction::FindFish(search) => {
            let found = h.find_fish(unit, search, sim_world);
            if found.is_none() || found == Some(search.fish) {
                (2, None)
            } else {
                (1, found)
            }
        }
        NavalAction::Wait(draw) => {
            let animation = if draw < 0.5 || h.can_fire_over_walls(unit, sim_world) { 7 } else { 8 };
            h.set_animation(unit, animation, sim_world);
            (3, None)
        }
    }
}

#[cfg(test)]
mod gathering_tests {
    use super::*;
    use crate::units::build::tests::{World, P};

    impl GatheringHost for World {
        fn harvest(&mut self, unit: UnitHandle, resource: Option<UnitHandle>, _sim_world: &crate::World) -> Harvest {
            let worker = *self.unit(unit);
            let r = self.unit(resource);
            Harvest {
                worker_category: Some(worker.category),
                animation: worker.animation,
                category: Some(r.category),
                hit_points: r.hit_points,
                resource_type: r.resource_type,
                unit_type: r.unit_type,
            }
        }
        fn take_hit(&mut self, resource: Option<UnitHandle>, unit: UnitHandle, _sim_world: &mut crate::World) {
            self.log.push(format!("hit {resource:x} {unit:x}", resource = UnitHandle::opt_u64(resource)));
            let r = self.unit(resource);
            r.hit_points = (r.hit_points - 4).max(0);
        }
        fn finish_work(
            &mut self,
            unit: UnitHandle,
            resource: Option<UnitHandle>,
            take: bool,
            sim_world: &mut crate::World,
        ) {
            if take {
                self.log.push(format!("take {resource:x} {unit:x}", resource = UnitHandle::opt_u64(resource)));
            }
            if self.build_unit(resource, sim_world).is_tree {
                self.log.push(format!("regrow {resource:x}", resource = UnitHandle::opt_u64(resource)));
            }
            self.log.push(format!("timer {unit:x} {resource:x}", resource = UnitHandle::opt_u64(resource)));
        }
        fn prepare_tools(&mut self, unit: UnitHandle, _sim_world: &mut crate::World) -> bool {
            if self.knobs.get("tools").copied().unwrap_or(0) == 0 {
                return false;
            }
            self.log.push(format!("release {unit:x}"));
            true
        }
        fn adopt_resource(
            &mut self,
            unit: UnitHandle,
            resource: Option<UnitHandle>,
            work: AdoptResource,
            sim_world: &mut crate::World,
        ) {
            let AdoptResource { kind: resource_type, face, beam } = work;
            if beam {
                self.log.push(format!("beam {unit:x} {:x}", face.unwrap()));
            }
            self.log.push(format!("type {unit:x} {}", resource_type.raw()));
            if let Some(target) = face {
                crate::units::build::BuildHost::face_target(self, unit, Some(target), sim_world);
            }
            self.log.push(format!("timer {unit:x} {resource:x}", resource = UnitHandle::opt_u64(resource)));
            crate::units::rust_goal::GoalHost::drop_path(self, unit);
            self.reset_active_path(unit, None, sim_world);
            self.log.push(format!("halt {unit:x} 6"));
        }
        fn find_fish(
            &mut self,
            _unit: UnitHandle,
            _search: FishSearch,
            _sim_world: &mut crate::World,
        ) -> Option<UnitHandle> {
            UnitHandle::from_u64(self.knobs.get("fish").copied().unwrap_or(0) as u64)
        }
        fn naval_start(&mut self, unit: UnitHandle, goal: GoalId, sim_world: &mut crate::World) -> NavalAction {
            use crate::units::{build::BuildHost, rust_goal::GoalHost};
            let resource = crate::units::gather::gather_units(self.world_owner(), goal, sim_world).0;
            let Some(resource) = resource else { return NavalAction::Idle };
            let kind = self.build_unit(Some(resource), sim_world).unit_type;
            if let Some(action) =
                NavalAction::immediate(resource, kind, self.build_unit(Some(unit), sim_world).computer, || {
                    (ResourceType::NONE, 0)
                })
            {
                return action;
            }
            self.set_physics_action(unit, 4);
            self.face_target(unit, Some(resource), sim_world);
            NavalAction::Wait(self.naval_random.generate())
        }
        fn can_fire_over_walls(&mut self, _unit: UnitHandle, _sim_world: &crate::World) -> bool {
            self.knobs.get("walls").copied().unwrap_or(0) != 0
        }
    }

    const U: UnitHandle = UnitHandle::fixture(0x1000);
    const R: UnitHandle = UnitHandle::fixture(0x2000);

    fn world(
        category: EEUnitCategory,
        r_category: EEUnitCategory,
        r_type: ClassId,
        resource: ResourceType,
        hp: i32,
    ) -> World {
        let mut w = World::default();
        w.unit(U).category = category;
        let r = w.unit(R);
        (r.category, r.unit_type, r.resource_type, r.hit_points, r.player) =
            (r_category, r_type, resource, hp, Some(P));
        w
    }

    #[test]
    fn resource_type_and_facing_use_the_current_target_footprint() {
        use crate::units::dop_records::RecordUpdate;
        let mut world = crate::World::new();
        let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let mut resource = Box::new(crate::world::Unit::new(false));
        let class = crate::ids::ClassId::new(7);
        resource.unit.unit_class = Some(class);
        resource.rts.tile_x = -3;
        resource.rts.tile_y = 13;
        let (_, target) = world.units_mut().insert(resource, false);
        let adopt = |world: &mut crate::World, face| {
            AdoptResource { kind: ResourceType::new(-1), face, beam: false }.apply(world, unit)
        };
        assert_eq!(adopt(&mut world, Some(target)), Some(Facing::Point(Some(target))));
        assert_eq!(world.units().get(id).unwrap().unit.resource_type, ResourceType::from_saved(u32::MAX));
        let mut c = crate::world::unit_class::UnitClass::new();
        c.fields.tile_size = 3;
        world.unit_classes_mut().insert(class, c);
        assert_eq!(adopt(&mut world, Some(target)), Some(Facing::Square { x: -3, y: 13, size: 3 }));
        assert_eq!(adopt(&mut world, None), None);
    }

    #[test]
    fn gathering_credits_the_unit_before_releasing_its_previous_resource() {
        use crate::units::step::UnitStep;
        let mut world = crate::World::new();
        let (old, resource) = world.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
        let mut gatherer = Box::new(crate::world::Unit::new(true));
        gatherer.complex.last_resource = Some(old);
        gatherer.unit.resource_amount = 7;
        let (id, handle) = world.units_mut().insert(gatherer, false);
        let change = UnitStep::new(&mut world, handle, false).credit_gatherer(Some(UnitHandle::fixture(17)));
        assert_eq!((change.previous, change.next), (Some(resource), Some(crate::ids::UnitHandle::fixture(17))));
        assert!(matches!(change.link, crate::units::cu_records::Link::LastResource));
        let u = world.units().get(id).unwrap();
        assert_eq!(u.unit.resource_amount, 8);
        assert_eq!(u.complex.last_resource, Some(old));
    }

    #[test]
    fn resource_credit_pauses_only_for_a_final_release_and_restarts_after_relinking() {
        use crate::units::step::UnitStep;
        use crate::world::Unit;
        for last in [false, true] {
            let mut world = crate::World::new();
            let (old, previous) = world.units_mut().insert(Box::new(Unit::new(false)), false);
            if !last {
                world.units_mut().add_holder(old);
            }
            let mut worker = Box::new(Unit::new(true));
            worker.rts.object_kind.value = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            worker.complex.last_resource = Some(old);
            worker.complex.work_timer = 45;
            worker.unit.resource_amount = 3;
            let (id, unit) = world.units_mut().insert(worker, true);
            let mut target = Box::new(Unit::new(false));
            target.rts.object_kind.value = crate::units::kinds::EE_OBJECT_UNIT;
            target.unit.resource_type = ResourceType::STONE;
            let (new, resource) = world.units_mut().insert(target, false);
            let pause = GatherStep::Credit.advance(UnitStep::for_tick(&mut world, unit), Some(resource));
            assert_eq!(world.units().get(id).unwrap().unit.resource_amount, 4);
            if last {
                let Some(GatherCall::Release(link, release)) = pause else { panic!("missing resource destructor") };
                assert_eq!(release.unit, Some(previous));
                let cx = &world.units().get(id).unwrap().complex;
                assert_eq!(cx.last_resource, Some(old));
                assert_eq!(cx.work_timer, 45);
                world.units_mut().remove(old);
                let next = GatherStep::Relink(link).advance(UnitStep::for_tick(&mut world, unit), Some(resource));
                assert!(next.is_none());
            } else {
                assert!(pause.is_none());
                assert_eq!(world.units().holders(old), Some(1));
            }
            let worker = world.units().get(id).unwrap();
            assert_eq!(worker.unit.resource_amount, 4);
            assert_eq!(worker.complex.work_timer, 0);
            assert_eq!(worker.complex.last_resource, Some(new));
            assert_eq!(world.units().holders(new), Some(2));
        }
    }

    #[test]
    fn only_the_first_work_timer_stops_motion_and_resets_path_attempts() {
        use crate::units::step::UnitStep;
        let mut world = crate::World::new();
        let goal = world.goals_mut().alloc(crate::unit_ids::EEUnitGoalKind::kGoalGather, false, 0);
        world.goals_mut().get_mut(goal).unwrap().path_attempts = 4;
        let mut worker = Box::new(crate::world::Unit::new(true));
        worker.rts.object_kind.value = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        worker.complex.active_goal = Some(goal);
        worker.complex.velocity = 2.5;
        worker.complex.current_physics_action = 17;
        worker.complex.work_timer = 5;
        let (id, unit) = world.units_mut().insert(worker, true);
        let mut target = Box::new(crate::world::Unit::new(false));
        target.rts.object_kind.value = crate::units::kinds::EE_OBJECT_UNIT;
        target.unit.resource_type = ResourceType::STONE;
        let (_, resource) = world.units_mut().insert(target, false);
        UnitStep::for_tick(&mut world, unit).gather_timer(Some(resource), GatherCycle::Repeat);
        let fields = &world.units().get(id).unwrap().complex;
        assert_eq!((fields.work_timer, fields.velocity, fields.current_physics_action), (0, 2.5, 17));
        assert_eq!(world.goals().get(goal).unwrap().path_attempts, 4);
        UnitStep::for_tick(&mut world, unit).gather_timer(Some(resource), GatherCycle::Begin);
        let fields = &world.units().get(id).unwrap().complex;
        assert_eq!((fields.velocity, fields.current_physics_action), (0., 6));
        assert_eq!(world.goals().get(goal).unwrap().path_attempts, 0);
    }

    #[test]
    fn begin_gathering_by_resource() {
        let sim_world = &mut crate::World::new();
        let end = ["timer 1000 2000", "drop path 1000", "reset path 1000", "halt 1000 6"];
        let expect = |head: &[&str], face: bool| {
            let mut v: Vec<String> = head.iter().map(|s| s.to_string()).collect();
            if face {
                v.push("face 1000 2000".into());
            }
            v.extend(end.iter().map(|s| s.to_string()));
            v
        };
        // a naval citizen: animation 0xb, no facing
        let mut w = world(
            EEUnitCategory::kUnitCategoryNavalCitizen,
            EEUnitCategory::kUnitCategoryAmbient,
            ClassId::new(0x13b),
            ResourceType::FOOD,
            0,
        );
        begin_gathering(&mut w, U, R, sim_world);
        assert_eq!(w.log, expect(&["animation 1000 11", "type 1000 2"], false));
        // a living animal on land, a dead one
        let mut w = world(
            EEUnitCategory::kUnitCategoryLandCitizen,
            EEUnitCategory::kUnitCategoryLand,
            ClassId::new(7),
            ResourceType::FOOD,
            3,
        );
        begin_gathering(&mut w, U, R, sim_world);
        assert_eq!(w.log, expect(&["animation 1000 11", "type 1000 2"], true));
        let mut w = world(
            EEUnitCategory::kUnitCategoryLandCitizen,
            EEUnitCategory::kUnitCategoryLandCitizen,
            ClassId::new(7),
            ResourceType::FOOD,
            0,
        );
        begin_gathering(&mut w, U, R, sim_world);
        assert_eq!(w.log, expect(&["animation 1000 10", "type 1000 2"], true));
        // a farm, berries
        let mut w = world(
            EEUnitCategory::kUnitCategoryLandCitizen,
            EEUnitCategory::kUnitCategoryAmbient,
            known::unit::B_FARM,
            ResourceType::FOOD,
            0,
        );
        begin_gathering(&mut w, U, R, sim_world);
        assert_eq!(w.log, expect(&["animation 1000 6", "type 1000 2"], true));
        let mut w = world(
            EEUnitCategory::kUnitCategoryLandCitizen,
            EEUnitCategory::kUnitCategoryAmbient,
            ClassId::new(7),
            ResourceType::FOOD,
            0,
        );
        begin_gathering(&mut w, U, R, sim_world);
        assert_eq!(w.log, expect(&["animation 1000 10", "type 1000 2"], true));
        // wood with and without high-tech tools
        let mut w = world(
            EEUnitCategory::kUnitCategoryLandCitizen,
            EEUnitCategory::kUnitCategoryAmbient,
            ClassId::new(7),
            ResourceType::WOOD,
            0,
        );
        begin_gathering(&mut w, U, R, sim_world);
        assert_eq!(w.log, expect(&["animation 1000 3", "type 1000 3"], true));
        w.log.clear();
        w.knobs.insert("tools", 1);
        begin_gathering(&mut w, U, R, sim_world);
        assert_eq!(w.log, expect(&["animation 1000 3", "release 1000", "type 1000 3"], true));
        // ore with the tools: the fire released, the beam; without: the animation alone
        let mut w = world(
            EEUnitCategory::kUnitCategoryLandCitizen,
            EEUnitCategory::kUnitCategoryAmbient,
            ClassId::new(7),
            ResourceType::GOLD,
            0,
        );
        w.knobs.insert("tools", 1);
        begin_gathering(&mut w, U, R, sim_world);
        assert_eq!(w.log, expect(&["animation 1000 9", "release 1000", "beam 1000 2000", "type 1000 5"], true));
        let mut w = world(
            EEUnitCategory::kUnitCategoryLandCitizen,
            EEUnitCategory::kUnitCategoryAmbient,
            ClassId::new(7),
            ResourceType::IRON,
            0,
        );
        begin_gathering(&mut w, U, R, sim_world);
        assert_eq!(w.log, expect(&["animation 1000 9", "type 1000 6"], true));
    }

    #[test]
    fn gather_work_hits_or_takes() {
        let sim_world = &mut crate::World::new();
        // a living animal on land: hit, the animation by its life, no regrowth
        let mut w = world(
            EEUnitCategory::kUnitCategoryLandCitizen,
            EEUnitCategory::kUnitCategoryLand,
            ClassId::new(7),
            ResourceType::FOOD,
            6,
        );
        w.unit(U).animation = 11;
        gather_work(&mut w, U, Some(R), sim_world);
        assert_eq!(w.log, vec!["hit 2000 1000", "timer 1000 2000"]);
        gather_work(&mut w, U, Some(R), sim_world);
        assert_eq!(w.log[2..], ["hit 2000 1000", "animation 1000 10", "timer 1000 2000"]);
        // a farm: one unit taken; a dead tree: taken and regrown
        let mut w = world(
            EEUnitCategory::kUnitCategoryLandCitizen,
            EEUnitCategory::kUnitCategoryAmbient,
            known::unit::B_FARM,
            ResourceType::FOOD,
            5,
        );
        gather_work(&mut w, U, Some(R), sim_world);
        assert_eq!(w.log, vec!["take 2000 1000", "timer 1000 2000"]);
        let mut w = world(
            EEUnitCategory::kUnitCategoryLandCitizen,
            EEUnitCategory::kUnitCategoryAmbient,
            ClassId::new(9),
            ResourceType::WOOD,
            0,
        );
        w.unit(R).is_tree = true;
        gather_work(&mut w, U, Some(R), sim_world);
        assert_eq!(w.log, vec!["take 2000 1000", "regrow 2000", "timer 1000 2000"]);
    }

    #[test]
    fn naval_search_outcomes() {
        let mut w = world(
            EEUnitCategory::kUnitCategoryNavalCitizen,
            EEUnitCategory::kUnitCategoryAmbient,
            known::unit::RES_FISH,
            ResourceType::FOOD,
            0,
        );
        w.naval_random.set_seed(8000);
        use crate::units::{
            gather, goal_obj,
            rust_goal::{Held, TEST_GOAL_OWNER},
        };
        let goal = TEST_GOAL_OWNER
            .update(|sim_world| goal_obj::goal_new(crate::unit_ids::EEUnitGoalKind::kGoalGather, false, sim_world));
        assert_eq!(TEST_GOAL_OWNER.update(|sim_world| naval_search(&mut w, U, goal, sim_world)), (0, None));
        TEST_GOAL_OWNER.update(|world| gather::Edit::Resource(Held::Object(R)).apply_in(world.goals_mut(), goal));
        assert_eq!(TEST_GOAL_OWNER.update(|sim_world| naval_search(&mut w, U, goal, sim_world)), (2, None));
        w.knobs.insert("fish", R.raw_u64() as i64);
        assert_eq!(TEST_GOAL_OWNER.update(|sim_world| naval_search(&mut w, U, goal, sim_world)), (2, None));
        w.knobs.insert("fish", 0x3000);
        assert_eq!(
            TEST_GOAL_OWNER.update(|sim_world| naval_search(&mut w, U, goal, sim_world)),
            (1, Some(UnitHandle::fixture(0x3000)))
        );
        // a computer player's farm: idle; another resource: wait facing it, 7 or 8 by the draw
        w.unit(R).unit_type = known::unit::B_FARM;
        w.unit(U).computer = true;
        assert_eq!(TEST_GOAL_OWNER.update(|sim_world| naval_search(&mut w, U, goal, sim_world)), (0, None));
        w.unit(U).computer = false;
        assert_eq!(w.naval_random.seed(), 8000);
        assert_eq!(TEST_GOAL_OWNER.update(|sim_world| naval_search(&mut w, U, goal, sim_world)), (3, None));
        assert_eq!(w.log[w.log.len() - 3..], ["physics 1000 4", "face 1000 2000", "animation 1000 8"]);
        assert_eq!(w.naval_random.seed(), ee_base::random::URandom::new(8000).next_in_series());
        w.naval_random.set_seed(8000);
        w.knobs.insert("walls", 1);
        assert_eq!(TEST_GOAL_OWNER.update(|sim_world| naval_search(&mut w, U, goal, sim_world)), (3, None));
        TEST_GOAL_OWNER.update(|world| gather::Edit::Resource(Held::None).apply_in(world.goals_mut(), goal));
        TEST_GOAL_OWNER.update(|sim_world| goal_obj::goal_delete_in(TEST_GOAL_OWNER, goal, sim_world));
        assert_eq!(w.log.last().unwrap(), "animation 1000 7");
    }
}
