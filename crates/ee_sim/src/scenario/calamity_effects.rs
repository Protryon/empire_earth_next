//! A scenario may cast a calamity immediately or order a group of units to cast it.
//! The latter needs an available technology for each caster's class.

use super::effect_types::TaskTarget;
use super::run_state::{EeScenarioRunLists, EeScenarioRunState};
use crate::ids::CalamityId;
use crate::ids::PlayerId;
use crate::ids::TechnologyId;
use crate::ids::UnitHandle;
use crate::tech::calamity_class::{target_kind, ClassSnapshot, TargetKind};
use crate::tech::calamity_record::{CastAdmission, CastOrder, CastTarget};
use crate::unit_ids::EEUnitActionID;

/// An object is resolved again after each cast. An area freezes only one
/// tile's occupants at a time so later tiles see any effects of earlier casts.
pub enum ImmediateCast {
    At { tile: [i32; 2], destination: CastTarget },
    Object { object: u32, mode: MemberTarget },
    Area(Vec<(i32, i32)>),
}

#[derive(Default)]
pub(super) struct AreaScan {
    occupants: std::vec::IntoIter<UnitHandle>,
    seen: std::collections::BTreeSet<UnitHandle>,
}

impl AreaScan {
    fn next(
        &mut self,
        tiles: &mut impl Iterator<Item = (i32, i32)>,
        mut occupants: impl FnMut(i32, i32) -> Vec<UnitHandle>,
    ) -> Option<UnitHandle> {
        loop {
            if let Some(unit) = self.occupants.find(|u| !self.seen.contains(u)) {
                return Some(unit);
            }
            let (x, y) = tiles.next()?;
            self.occupants = occupants(x, y).into_iter();
        }
    }
}

#[derive(Clone, Copy)]
pub enum MemberTarget {
    Location,
    Unit,
}

impl MemberTarget {
    fn destination(self, id: u32, [x, y]: [i32; 2]) -> CastTarget {
        match self {
            Self::Location => CastTarget::Location(x, y),
            Self::Unit => CastTarget::Unit(id),
        }
    }
}

pub trait CalamityEffects {
    fn select_calamity(&mut self, kind: CalamityId, sim_world: &crate::World) -> Option<TargetKind>;
    fn cast_immediate(&mut self, kind: CalamityId, request: ImmediateCast, sim_world: &mut crate::World);
    fn task_calamity_target(&mut self, kind: CalamityId, sim_world: &crate::World) -> Option<TargetKind>;
    fn order_calamity(&mut self, caster: u32, player: PlayerId, target: TaskTarget, sim_world: &mut crate::World);
}

fn select(state: &mut EeScenarioRunState, class: Option<ClassSnapshot>) -> Option<TargetKind> {
    state.calamity = class.and_then(|c| c.handle);
    class.filter(|c| c.handle.is_some()).and_then(|c| c.kind).map(target_kind)
}

fn immediate_order(class: CalamityId, target: CastTarget) -> CastOrder {
    let caster = if matches!(target, CastTarget::Global) { 0 } else { u32::MAX };
    CastOrder { class, caster, player: 0, target }
}

fn accepts(target_type: TargetKind, target: TaskTarget) -> bool {
    matches!(
        (target_type, target),
        (TargetKind::Unit, TaskTarget::Unit(_)) | (TargetKind::Location, TaskTarget::Tile(..))
    )
}

fn collect_nodes(
    lists: &mut EeScenarioRunLists,
    ids: impl IntoIterator<Item = TechnologyId>,
    mut available: impl FnMut(TechnologyId) -> bool,
) {
    // Node IDs accumulate across player groups in one effect. Only the filtered
    // list is rebuilt for each group, retaining duplicates and encounter order.
    lists.calamities.clear();
    lists.node_ids.extend(ids);
    for &id in &lists.node_ids {
        if available(id) {
            lists.calamities.push(id);
        }
    }
}

fn cast_destination(
    target: TaskTarget,
    unit: impl FnOnce(u32) -> Option<UnitHandle>,
) -> (Option<UnitHandle>, [i32; 2]) {
    match target {
        TaskTarget::Unit(id) => (unit(id), [-10000, -10000]),
        TaskTarget::Tile(x, y) => (None, [x, y]),
    }
}

pub(super) enum CastScan {
    At { tile: [i32; 2], destination: CastTarget },
    Object { object: u32, index: usize, mode: MemberTarget },
    Area { tiles: std::vec::IntoIter<(i32, i32)>, scan: AreaScan },
}

impl From<ImmediateCast> for CastScan {
    fn from(request: ImmediateCast) -> Self {
        match request {
            ImmediateCast::At { tile, destination } => Self::At { tile, destination },
            ImmediateCast::Object { object, mode } => Self::Object { object, index: 0, mode },
            ImmediateCast::Area(tiles) => Self::Area { tiles: tiles.into_iter(), scan: AreaScan::default() },
        }
    }
}

pub(super) enum CastStep {
    Skip,
    Issued(CastAdmission),
}

impl CastScan {
    /// Finish each issued cast before looking up another target. An issued
    /// order may fail creation, but it still consumed this attempt.
    fn issue_next(
        &mut self,
        scene: super::world_views::ScenarioContext<'_>,
        state: &EeScenarioRunState,
        kind: CalamityId,
        sim_world: &mut crate::World,
    ) -> Option<bool> {
        let admission = scene.edit(|edit| edit.cast(state, kind, self), sim_world)?;
        Some(admission.finish(scene.owner(), sim_world))
    }

    /// A successful attempt must release this borrow before its queued start can run.
    /// The next step resolves fresh handles even if the manager was replaced.
    pub(super) fn step(
        &mut self,
        world: &mut crate::World,
        state: &EeScenarioRunState,
        kind: CalamityId,
        offline: Option<super::trigger_members::OfflineTrigger>,
    ) -> Option<CastStep> {
        match self {
            Self::At { tile, destination } => {
                Some(issue_checked(world, state, kind, tile.map(|v| v as u32), None, *destination))
            }
            Self::Object { object, index, mode } => {
                let lists = match offline {
                    Some(trigger) => super::store::ScenarioLists::new(world.scenario(), Some(trigger.manager)),
                    None => super::store::ScenarioLists::current(world),
                };
                let id = *lists.object(*object as usize)?.units.items.get(*index)?;
                *index += 1;
                let handle = crate::tech::calamity_record::cast_unit(world, id);
                let Some(unit) = world.units().get_by_handle(handle) else { return Some(CastStep::Skip) };
                let tile = [unit.rts.tile_x, unit.rts.tile_y];
                Some(issue_checked(world, state, kind, tile.map(|v| v as u32), handle, mode.destination(id, tile)))
            }
            Self::Area { tiles, scan } => {
                let handle = scan.next(tiles, |x, y| {
                    world
                        .map()
                        .and_then(|map| map.tile(x.into(), y.into()))
                        .map(|tile| tile.unit_snapshot())
                        .unwrap_or_default()
                })?;
                let Some(unit) = crate::units::rec::unit_in(world, handle) else { return Some(CastStep::Skip) };
                let tile = [unit.rts.tile_x as u32, unit.rts.tile_y as u32];
                let target = CastTarget::Unit(unit.rts.unit_id);
                let attempt = issue_checked(world, state, kind, tile, Some(handle), target);
                if matches!(attempt, CastStep::Issued(_)) {
                    scan.seen.insert(handle);
                }
                Some(attempt)
            }
        }
    }
}

fn issue_checked(
    world: &mut crate::World,
    state: &EeScenarioRunState,
    kind: CalamityId,
    tile: [u32; 2],
    unit: Option<UnitHandle>,
    destination: CastTarget,
) -> CastStep {
    use crate::tech::calamity_cast_world::Cast;
    let Some(cast) = Cast::prepare(world, state.calamity, [None, unit]) else { return CastStep::Skip };
    let p = state.point;
    if cast.check(&[p.x, p.y, p.z], tile, true) != 0 {
        return CastStep::Skip;
    }
    // A permitted attempt counts as seen even if execution fails.
    CastStep::Issued(immediate_order(kind, destination).issue(world))
}

/// Resolve each group against its retained player slot. The caster and
/// target are looked up afresh when the order is issued, after any previous
/// caster's goal and movement callbacks.
pub(super) struct CalamityChoices<'a> {
    world: &'a crate::World,
    player: Option<crate::ids::PlayerHandle>,
}

struct CastGoal {
    technology: TechnologyId,
    unit: UnitHandle,
    destination: Option<UnitHandle>,
    tile: [i32; 2],
}

impl<'a> CalamityChoices<'a> {
    pub(super) fn new(world: &'a crate::World, published: Option<crate::ids::PlayerHandle>, slot: PlayerId) -> Self {
        use crate::units::player_units::Roster;
        Self { world, player: published.or_else(|| Roster::Slot(slot.index()).resolve_key(world)) }
    }

    fn node(&self, id: TechnologyId) -> crate::ids::TechNodeId {
        use crate::units::player::PlayerQuery;
        crate::tech::nodes::PlayerTechnology(id).read(self.world, self.player).expect("the tree's tech node")
    }

    pub(super) fn collect(&self, state: &mut EeScenarioRunState, kind: CalamityId) {
        let w = self.world;
        let player = self.player;
        let store = w.tech();
        let ids = crate::tech::nodes::active_tree(w, player).into_iter().flat_map(|tree| store.node_keys(tree, None));
        collect_nodes(state.lists(), ids, |id| {
            let n = self.node(id);
            store.node_data(n).expect("a loaded tech node").fields.calamity == Some(kind)
                && store.fields(n).is_available
        });
    }

    fn goal(&self, state: &mut EeScenarioRunState, caster: u32, target: TaskTarget) -> Option<CastGoal> {
        use super::world_views::ScenarioUnit;
        use crate::tech::{calamity_cast_world, calamity_class::ClassKey};
        let w = self.world;
        let class = w.calamity_classes.class(ClassKey::Handle(state.calamity))?;
        if !class.kind.is_some_and(|kind| accepts(target_kind(kind), target)) {
            return None;
        }
        let complex = ScenarioUnit::PlayerBucket(caster).complex_in(w);
        let (destination, tile) = cast_destination(target, |id| crate::units::uu_cases::world_unit_in(w, id));
        let mut cast = calamity_cast_world::Cast::read(w, class, complex.map(|v| v.0), destination, false);
        let valid = match target {
            TaskTarget::Unit(_) => cast.valid_target(),
            TaskTarget::Tile(x, y) => cast.location(x as u32, y as u32),
        };
        if !valid {
            return None;
        }
        let (unit, cid) = complex?;
        let class = w.class(w.units().get(cid)?.unit.unit_class?)?;
        let technology = first_compatible(&state.lists().calamities, |id| {
            let node = self.node(id);
            w.tech()
                .node_data(node)
                .expect("a loaded tech node's data")
                .contains_class(i32::from(class.fields.unit_type.raw()))
        })?;
        Some(CastGoal { technology, unit, destination, tile })
    }
}

#[cfg(not(test))]
mod live {
    use super::*;
    use crate::scenario::host::EeScenarioHost;
    use crate::tech::calamity_class::ClassKey;
    use crate::units::goal_calls;

    impl CalamityEffects for EeScenarioHost<'_> {
        fn select_calamity(&mut self, kind: CalamityId, sim_world: &crate::World) -> Option<TargetKind> {
            let state = self.ctx.run_state_mut()?;
            self.scene.shared?;
            let snapshot = sim_world.calamity_classes.class(ClassKey::Index(kind));
            select(state, snapshot)
        }

        fn cast_immediate(&mut self, kind: CalamityId, request: ImmediateCast, sim_world: &mut crate::World) {
            let Some(state) = self.ctx.run_state_mut() else { return };
            let mut scan = CastScan::from(request);
            loop {
                let attempt = scan.issue_next(self.scene, state, kind, sim_world);
                if attempt.is_none() || matches!(scan, CastScan::At { .. }) {
                    break;
                }
            }
        }

        fn task_calamity_target(&mut self, kind: CalamityId, sim_world: &crate::World) -> Option<TargetKind> {
            self.select_calamity(kind, sim_world)
        }

        fn order_calamity(&mut self, caster: u32, player: PlayerId, target: TaskTarget, sim_world: &mut crate::World) {
            let state = self.ctx.run_state_mut().expect("effect run");
            let scene = self.scene;
            let Some(goal) = scene.records(|records| records.calamities(player).goal(state, caster, target), sim_world)
            else {
                return;
            };
            state.unit_goal = Some(goal_calls::calamity_in(
                scene.owner(),
                true,
                [Some(goal.unit), goal.destination],
                goal.tile,
                goal.technology,
                sim_world,
            ));
            activate_cast(self, caster, sim_world);
        }
    }
}

fn activate_cast(host: &mut impl super::unit_effects::UnitEffects, caster: u32, sim_world: &mut crate::World) {
    host.clear_goals(caster, 0, sim_world);
    host.apply_unit_goal(caster, sim_world);
    host.unit_action(caster, EEUnitActionID::kActionPrepareToMove, sim_world);
}

fn first_compatible(nodes: &[TechnologyId], mut contains: impl FnMut(TechnologyId) -> bool) -> Option<TechnologyId> {
    nodes.iter().copied().find(|&id| contains(id))
}

#[cfg(test)]
use super::effect_trace::Trace;
#[cfg(test)]
fn recorded_target(answer: i64) -> Option<TargetKind> {
    [TargetKind::Global, TargetKind::Location, TargetKind::Unit].into_iter().find(|&target| target as i64 == answer)
}
#[cfg(test)]
impl<T: super::host::Host> CalamityEffects for T {
    fn select_calamity(&mut self, kind: CalamityId, _: &crate::World) -> Option<TargetKind> {
        if self.record(Trace::CalClass, &[kind.raw().into()]) == 0 {
            return None;
        }
        recorded_target(self.record(Trace::CalType, &[kind.raw().into()]))
    }
    fn cast_immediate(&mut self, kind: CalamityId, request: ImmediateCast, sim_world: &mut crate::World) {
        use super::host::ScenarioRead;
        let issue = |host: &mut Self, [x, y]: [i32; 2], target: i64, destination: CastTarget| {
            if host.record(Trace::CalCanCast, &[i64::from(x), i64::from(y), target]) == 0 {
                return;
            }
            match destination {
                CastTarget::Global => host.record(Trace::CalGlobal, &[kind.raw().into()]),
                CastTarget::Location(x, y) => {
                    host.record(Trace::CalLocation, &[kind.raw().into(), i64::from(x), i64::from(y)])
                }
                CastTarget::Unit(id) => host.record(Trace::CalUnit, &[kind.raw().into(), i64::from(id)]),
            };
        };
        match request {
            ImmediateCast::At { tile, destination } => issue(self, tile, -1, destination),
            ImmediateCast::Object { object, mode } => {
                let mut index = 0;
                while index < self.read(ScenarioRead::ObjectUnitCount(object as i32), sim_world) as u32 {
                    let id = self.read(ScenarioRead::ObjectUnitAt(object as i32, index as i32), sim_world);
                    if let Some(unit) = self.effect_unit(id as u32, sim_world) {
                        let tile = unit.tile.into();
                        issue(self, tile, u32::try_from(id).map_or(-1, i64::from), mode.destination(id as u32, tile));
                    }
                    index += 1;
                }
            }
            ImmediateCast::Area(tiles) => {
                let mut tiles = tiles.into_iter();
                let mut scan = AreaScan::default();
                while let Some(handle) = scan.next(&mut tiles, |x, y| self.tile_units(x, y)) {
                    if self.record(Trace::CalTryUnit, &[kind.raw().into(), handle.raw_u64() as i64]) != 0 {
                        scan.seen.insert(handle);
                    }
                }
            }
        }
    }
    fn task_calamity_target(&mut self, kind: CalamityId, _: &crate::World) -> Option<TargetKind> {
        recorded_target(self.record(Trace::CalTargetKind, &[kind.raw().into()]))
    }
    fn order_calamity(&mut self, caster: u32, player: PlayerId, target: TaskTarget, _sim_world: &mut crate::World) {
        let valid = match target {
            TaskTarget::Unit(id) => self.record(Trace::CalValidTarget, &[i64::from(caster), i64::from(id)]),
            TaskTarget::Tile(x, y) => {
                self.record(Trace::CalValidLocation, &[i64::from(caster), i64::from(x), i64::from(y)])
            }
        };
        if valid == 0 {
            return;
        }
        let (id, x, y) = match target {
            TaskTarget::Unit(id) => (i64::from(id), -10000, -10000),
            TaskTarget::Tile(x, y) => (-1, i64::from(x), i64::from(y)),
        };
        self.record(Trace::Cast, &[i64::from(caster), id, x, player.raw().into(), y]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_ids::EECalamityEnum as Calamity;
    use crate::ids::CalamityClassHandle;

    #[test]
    fn area_scan_keeps_current_occupants_and_loads_later_tiles_only_when_reached() {
        let mut tiles = [(0, 1), (1, 1)].into_iter();
        let mut scan = AreaScan::default();
        assert_eq!(
            scan.next(&mut tiles, |x, _| {
                assert_eq!(x, 0);
                UnitHandle::list(vec![91, 92])
            }),
            Some(UnitHandle::fixture(91))
        );
        scan.seen.insert(UnitHandle::fixture(91));
        assert_eq!(scan.next(&mut tiles, |_, _| panic!("premature tile read")), Some(UnitHandle::fixture(92)));
        // The refused unit remains eligible when it appears again.
        assert_eq!(
            scan.next(&mut tiles, |x, _| {
                assert_eq!(x, 1);
                UnitHandle::list(vec![91, 92, 93])
            }),
            Some(UnitHandle::fixture(92))
        );
        scan.seen.insert(UnitHandle::fixture(92));
        assert_eq!(scan.next(&mut tiles, |_, _| panic!("duplicate tile read")), Some(UnitHandle::fixture(93)));
        assert_eq!(scan.next(&mut tiles, |_, _| panic!("past last tile")), None);
    }

    #[test]
    fn the_checked_tile_and_active_cast_share_one_world_and_capture_session() {
        use crate::app::capture::{record_bytes, tests::recorded_on};
        use crate::tech::calamity_cast::{EeCalamityCast, EeCalamityCastMode};
        let owner = crate::scenario::world_views::TestOwner::new();
        let recording = owner.update(|world| {
            let mut map = Box::new(crate::world::Map::new(1.0));
            map.rts.size = 2;
            map.terrain.create_flat_mesh(1, 1);
            map.reserve_tiles(1);
            map.reset_grid(4);
            let (slot, _) = map.take_next_tile(3.25).unwrap();
            map.set_grid_slot(1, 0, Some(slot));
            world.install_map(map);
            let class = ClassSnapshot {
                handle: Some(CalamityClassHandle::fixture(9)),
                kind: Some(Calamity::kCalamityEarthquake),
                cast: EeCalamityCast {
                    mode: EeCalamityCastMode::Location,
                    class_enum: Some(Calamity::kCalamityEarthquake),
                    ..Default::default()
                },
                ..Default::default()
            };
            world.calamity_classes.replace_classes(vec![None, Some(class)]);
            let live_class =
                world.calamity_classes.class(crate::tech::calamity_class::ClassKey::Index(CalamityId::new(1)));
            assert_eq!(live_class.unwrap().handle, Some(CalamityClassHandle::fixture(9)));
            world.shared.recording.clone()
        });
        let mut state = EeScenarioRunState::default();
        owner.update(|sim_world| {
            owner.scene().records(
                |records| records.calamities(PlayerId::GAIA).collect(&mut state, CalamityId::new(1)),
                sim_world,
            )
        });
        assert!(state.lists().calamities.is_empty());
        state.calamity = Some(CalamityClassHandle::fixture(9));
        state.point = ee_base::math::types::Ge3DPoint::new(2.5, 1.5, -0.);
        let bytes = recorded_on("scenario location", recording, |_| {
            let cast = |x, y| {
                owner.update(|sim_world| {
                    CastScan::At { tile: [x, y], destination: CastTarget::Location(x, y) }.issue_next(
                        owner.scene(),
                        &state,
                        CalamityId::new(1),
                        sim_world,
                    )
                })
            };
            assert_eq!(cast(0, 1), None);
            assert!(owner.update(|world| world.take_outputs()).is_none());
            assert_eq!(cast(1, 0), Some(true));
        });
        let expected = |x, y, result| {
            let words = [
                0,
                Calamity::kCalamityEarthquake as u32,
                u32::MAX,
                2.5f32.to_bits(),
                1.5f32.to_bits(),
                (-0.0f32).to_bits(),
                x,
                y,
                1,
                u32::MAX,
                result,
            ];
            record_bytes(
                u32::from_le_bytes(*b"CCAS"),
                &words.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>(),
            )
        };
        let record = |tag: [u8; 4], words: &[u32]| {
            let payload = words.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>();
            record_bytes(u32::from_le_bytes(tag), &payload)
        };
        let started = record(*b"CALS", &[Calamity::kCalamityEarthquake as u32, 0, 0, 1]);
        let created = record(*b"CALC", &[1, 1, u32::MAX, 0, 1, 0, 0, 1]);
        assert_eq!(bytes, [expected(0, 1, 1), expected(1, 0, 0), started, created].concat());
        owner.inspect(|w| {
            let db = &w.active_casts;
            assert_eq!(db.active_count(), 1);
            let (_, kind, _, links) = db.order(0).expect("simulation-owned earthquake");
            assert_eq!((kind, links.class), (Calamity::kCalamityEarthquake, Some(CalamityClassHandle::fixture(9))));
            let p = links.target_location;
            assert_eq!((p.x, p.y, p.z), (1.5, 0.5, 3.25));
        });

        // The tile passes the scenario check, but this class cannot target
        // a unit. The issued order still completes before the next scan.
        let mut rejected = CastScan::At { tile: [1, 0], destination: CastTarget::Unit(3) };
        assert_eq!(
            owner.update(|sim_world| rejected.issue_next(owner.scene(), &state, CalamityId::new(1), sim_world)),
            Some(false)
        );
        assert_eq!(owner.inspect(|w| w.active_casts.active_count()), 1);
    }

    #[test]
    fn selected_class_checks_target_shape_and_clears_a_stale_handle_on_a_miss() {
        let mut state = EeScenarioRunState::default();
        let tile = TaskTarget::Tile(-1, 5);
        let unit = TaskTarget::Unit(5);
        for (kind, expected, rejected) in
            [(Calamity::kCalamityPlague, unit, tile), (Calamity::kCalamityEarthquake, tile, unit)]
        {
            let class = ClassSnapshot {
                handle: Some(CalamityClassHandle::fixture(31)),
                kind: Some(kind),
                ..Default::default()
            };
            let target = select(&mut state, Some(class)).unwrap();
            assert_eq!(state.calamity, Some(CalamityClassHandle::fixture(31)));
            assert!(accepts(target, expected));
            assert!(!accepts(target, rejected));
            assert_eq!(select(&mut state, None), None);
            assert_eq!(state.calamity, None);
        }
        assert_eq!(select(&mut state, Some(ClassSnapshot::default())), None);
    }

    #[test]
    fn borrowed_choices_follow_the_selected_player_and_refilter_on_each_group() {
        let mut world = crate::World::new();
        let slot = crate::ids::PlayerId::new(1).unwrap();
        let store = world.tech_mut();
        let tree = store.new_tree();
        let epoch = store.prepare_epoch(tree, 0);
        let node = store.prepare_node(epoch);
        let data = store.fields(node).data.unwrap();
        let fields = &mut store.data_mut(data).unwrap().fields;
        fields.id = TechnologyId::new(100);
        fields.calamity = Some(CalamityId::new(7));
        store.fields_mut(node).is_available = true;
        store.index_database_node(epoch, 0, node);
        let mut player = Box::new(crate::world::Player::new());
        player.objects.technologies = Some(tree);
        world.set_player(slot, player);
        let published = world.player_key(slot);
        let mut state = EeScenarioRunState::default();
        CalamityChoices::new(&world, published, PlayerId::GAIA).collect(&mut state, CalamityId::new(7));
        assert_eq!(state.lists().calamities, [100].map(TechnologyId::new));
        world.tech_mut().fields_mut(node).is_available = false;
        let choices = CalamityChoices::new(&world, published, PlayerId::GAIA);
        choices.collect(&mut state, CalamityId::new(7));
        assert_eq!(state.lists().node_ids, [100, 100].map(TechnologyId::new));
        assert!(state.lists().calamities.is_empty());
        if let Some(CastGoal { technology, unit, destination, tile }) = choices.goal(&mut state, 0, TaskTarget::Unit(1))
        {
            panic!("unexpected cast of {technology:?} from {unit:?} to {destination:?} at {tile:?}");
        }
    }

    #[test]
    fn repeated_groups_refilter_all_ids_in_order_and_stop_on_first_compatible_node() {
        let mut lists = EeScenarioRunLists::default();
        collect_nodes(&mut lists, [5, 8].map(TechnologyId::new).to_vec(), |id| id == TechnologyId::new(8));
        assert_eq!(lists.calamities, [8].map(TechnologyId::new));
        collect_nodes(&mut lists, [9, 5, 4].map(TechnologyId::new).to_vec(), |id| id != TechnologyId::new(8));
        assert_eq!(lists.calamities, [5, 9, 5, 4].map(TechnologyId::new));
        let mut seen = Vec::new();
        let node = first_compatible(&lists.calamities, |id| {
            seen.push(id);
            id == TechnologyId::new(9) || id == TechnologyId::new(4)
        });
        assert_eq!(node, Some(TechnologyId::new(9)));
        assert_eq!(seen, [5, 9].map(TechnologyId::new));
        assert_eq!(first_compatible(&lists.calamities, |_| false), None);
    }

    #[test]
    fn immediate_orders_keep_the_scenario_caster_and_player_sentinels() {
        for (target, caster) in
            [(CastTarget::Global, 0), (CastTarget::Unit(7), u32::MAX), (CastTarget::Location(-5, 7), u32::MAX)]
        {
            let order = immediate_order(CalamityId::new(12), target);
            assert_eq!((order.class, order.caster, order.player), (CalamityId::new(12), caster, 0));
        }
    }

    #[test]
    fn cast_installs_the_goal_before_starting_movement() {
        let sim_world = &mut crate::World::new();
        use crate::scenario::host::{Host, ScenarioRead};
        struct Recorder(Vec<(Trace, Vec<i64>)>);
        impl Host for Recorder {
            fn read(&mut self, _: ScenarioRead, _sim_world: &mut crate::World) -> i64 {
                unreachable!()
            }
            fn record(&mut self, op: Trace, args: &[i64]) -> i64 {
                self.0.push((op, args.to_vec()));
                0
            }
        }
        let mut host = Recorder(Vec::new());
        activate_cast(&mut host, 11, sim_world);
        assert_eq!(
            host.0,
            [(Trace::ClearGoals, vec![11, 0]), (Trace::UnitSetGoal, vec![11]), (Trace::Action, vec![11, 8000])]
        );
    }

    #[test]
    fn cast_goal_preserves_unit_id_and_tile_coordinates() {
        let id = 0xffff_fffe;
        assert_eq!(
            cast_destination(TaskTarget::Unit(id), |id| UnitHandle::from_u64(id.into())),
            (UnitHandle::from_u64(id.into()), [-10000, -10000])
        );
        assert_eq!(cast_destination(TaskTarget::Tile(-5, 7), |_| unreachable!()), (None, [-5, 7]));
    }
}
