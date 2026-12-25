use super::*;
use crate::ids::{PlayerHandle, PlayerId, TechnologyId, UnitHandle};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitCategory;
use std::collections::VecDeque;
#[derive(Default)]
struct Mock {
    turns: Vec<(u64, i32, i32)>,
    links: Vec<(u64, u64)>,
    actions: Vec<(u64, EEUnitActionID)>,
    health: Option<(u64, f32)>,
    replaced: Vec<(u64, i64, u64)>,
    parts: [u64; 5],
    queried: Vec<i32>,
    dead: Option<u64>,
    checked: Vec<u64>,
    colors: Vec<(u64, Option<u32>)>,
    visits: Vec<u64>,
    events: Vec<&'static str>,
    at: [i32; 2],
    point: [f32; 3],
    occupants: Vec<u64>,
    posts: Vec<(u64, f32)>,
    ratios: VecDeque<f32>,
    units: Vec<UnitHandle>,
    level: bool,
    level_checks: usize,
    gate: Option<([i32; 2], i32)>,
    filter: Option<ClassId>,
    player_lists: std::collections::VecDeque<Vec<UnitHandle>>,
    sides: [Option<Vec<UnitHandle>>; 4],
    fits: Vec<([i32; 2], i32, ClassId)>,
}

fn handles(units: &[usize]) -> Vec<UnitHandle> {
    units.iter().map(|&unit| UnitHandle::fixture(unit)).collect()
}

fn replace(h: &mut Mock, r: crate::units::uu_body::Replacement, _: &mut crate::World) -> Option<UnitHandle> {
    h.replaced.push((UnitHandle::opt_u64(r.unit), i64::from(r.player.number()), UnitClassHandle::opt_u64(r.class)));
    let step = if r.class == Some(UnitClassHandle::fixture(42)) { 10 } else { 20 };
    UnitHandle::from_u64(UnitHandle::opt_u64(r.unit) + step)
}
impl GateSite for Mock {
    fn gate_tiles(&mut self, tile: [i32; 2], direction: i32) -> Vec<[i32; 2]> {
        self.gate = Some((tile, direction));
        vec![tile]
    }
    fn on_tiles(
        &mut self,
        tiles: &[[i32; 2]],
        kind: Option<ClassId>,
        units: &mut Vec<UnitHandle>,
        _sim_world: &crate::World,
    ) {
        assert_eq!(tiles, [self.gate.unwrap().0]);
        self.filter = kind;
        units.extend_from_slice(&self.units);
    }
    fn level(&mut self, _: &[[i32; 2]]) -> bool {
        self.level_checks += 1;
        self.level
    }
    fn wall_type(&mut self, _: Option<UnitHandle>) -> Option<ClassId> {
        Some(ClassId::new(0x30))
    }
    fn all_built_alive(&mut self, units: &[UnitHandle]) -> bool {
        units.iter().map(|u| u.raw_u64()).all(|u| {
            self.checked.push(u);
            self.dead != Some(u)
        })
    }
}

impl GateConstruction for Mock {
    fn survey(&mut self, GateOrder { tile, direction, .. }: GateOrder, sim_world: &crate::World) -> Option<GateSurvey> {
        let walls = walls_on_site(self, tile, direction, sim_world);
        let &(_, kind) = walls.first()?;
        self.fits(tile, direction, kind, &mut Vec::new(), sim_world).then_some(GateSurvey {
            plan: GatePlan { player: Some(PlayerHandle::fixture(5)), class: Some(UnitClassHandle::fixture(42)) },
            walls,
        })
    }
    fn player_walls(&mut self, _: ClassId, _: Option<PlayerHandle>, _sim_world: &crate::World) -> Vec<UnitHandle> {
        self.player_lists.pop_front().unwrap()
    }

    fn created(&mut self, _: UnitQueries, _sim_world: &mut crate::World) {
        self.events.push("building")
    }
    fn close_head(&mut self, _: UnitQueries, _sim_world: &mut crate::World) {
        self.events.push("close")
    }
    fn complete_space(&mut self, _: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.events.push("space")
    }
    fn posts(&mut self, pieces: [Option<UnitHandle>; 2], _sim_world: &crate::World) -> [([f32; 3], f32); 2] {
        pieces.map(UnitHandle::opt_u64).map(|piece| ([piece as f32, 0., 0.], piece as f32))
    }
    fn place_post(&mut self, p: Option<UnitHandle>, at: [f32; 3], _sim_world: &mut crate::World) {
        self.posts.push((UnitHandle::opt_u64(p), at[2]))
    }
    fn set_health(&mut self, p: Option<UnitHandle>, health: f32, _sim_world: &mut crate::World) {
        self.health = Some((UnitHandle::opt_u64(p), health))
    }
    fn fits(
        &mut self,
        tile: [i32; 2],
        direction: i32,
        kind: ClassId,
        units: &mut Vec<UnitHandle>,
        _sim_world: &crate::World,
    ) -> bool {
        self.fits.push((tile, direction, kind));
        if let Some(walls) = &self.sides[direction as usize - 1] {
            units.extend_from_slice(walls);
            true
        } else {
            false
        }
    }
}

impl GateHost for Mock {
    fn wall_replacement(&mut self, _: Option<UnitHandle>, plan: GatePlan, _sim_world: &crate::World) -> (f32, u32) {
        assert_eq!(plan.player, Some(PlayerHandle::fixture(5)));
        (self.ratios.pop_front().unwrap(), u32::MAX)
    }
    fn rotate(&mut self, p: Option<UnitHandle>, d: i32, i: GatePart, _sim_world: &mut crate::World) {
        self.turns.push((UnitHandle::opt_u64(p), d, i as i32))
    }
    fn link_parts(&mut self, a: Option<UnitHandle>, b: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.links.push((UnitHandle::opt_u64(a), UnitHandle::opt_u64(b)))
    }
    fn start(&mut self, p: Option<UnitHandle>, a: EEUnitActionID, _sim_world: &mut crate::World) {
        self.actions.push((UnitHandle::opt_u64(p), a))
    }
    fn replacement(&mut self, _: Option<UnitHandle>, _sim_world: &crate::World) -> (Option<UnitClassHandle>, i32) {
        (Some(UnitClassHandle::fixture(6)), 3)
    }
    fn complex(&mut self, u: Option<UnitHandle>) -> Option<UnitHandle> {
        u
    }
    fn child(
        &mut self,
        gate: crate::units::unit_queries::UnitQueries,
        _: Option<UnitHandle>,
        i: GatePart,
        _sim_world: &crate::World,
    ) -> Option<(Option<UnitHandle>, u32)> {
        self.queried.push(i as i32);
        let old = self.parts[i as usize];
        (old != 0 && UnitHandle::from_u64(old) != gate.unit).then_some((UnitHandle::from_u64(old), 1))
    }
    fn start_door(&mut self, piece: Option<UnitHandle>, _: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.start(piece, EEUnitActionID::kActionOpening, sim_world)
    }
    fn tile(&mut self, _: Option<UnitHandle>, _sim_world: &crate::World) -> [i32; 2] {
        self.at
    }
    fn face(&mut self, u: Option<UnitHandle>, facing: WallFacing, _sim_world: &mut crate::World) {
        let d = match facing {
            WallFacing::Clear => None,
            WallFacing::Highlight(d) => Some(d),
            WallFacing::Turned(_) => unreachable!(),
        };
        self.colors.push((UnitHandle::opt_u64(u), d))
    }
    fn highlighted_on(&mut self, _: [i32; 2], _sim_world: &crate::World) -> Option<u32> {
        self.occupants.contains(&8).then_some(3)
    }
    fn previous(&mut self, u: Option<UnitHandle>) -> Option<UnitHandle> {
        if u == Some(UnitHandle::fixture(3)) {
            Some(UnitHandle::fixture(2))
        } else {
            None
        }
    }
    fn next(&mut self, u: Option<UnitHandle>) -> Option<UnitHandle> {
        if u == Some(UnitHandle::fixture(2)) {
            Some(UnitHandle::fixture(3))
        } else {
            None
        }
    }
    fn append_part(
        &mut self,
        _: Option<UnitClassHandle>,
        u: Option<UnitHandle>,
        corners: i32,
        out: &mut Vec<[i32; 2]>,
    ) {
        assert_eq!(corners, 1);
        self.visits.push(UnitHandle::opt_u64(u));
        if u == Some(UnitHandle::fixture(2)) {
            out.extend([[1, 2], [3, 2], [1, 2], [0, 1]])
        }
    }
    fn sinking(&mut self, _: Option<UnitHandle>) -> bool {
        false
    }
    fn waypoint(&mut self, _: Option<UnitHandle>) -> [f32; 3] {
        self.point
    }
}

#[test]
fn a_gate_fits_on_five_built_walls_on_level_tiles() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock { units: handles(&[1, 2, 3, 4, 5]), level: true, ..Default::default() };
    let mut out = Vec::new();
    assert!(wall_gate_fit(&mut h, [3, 4], 2, ClassId::new(0x30), &mut out, sim_world));
    assert_eq!(h.gate, Some(([3, 4], 2)));
    assert_eq!(h.filter, Some(ClassId::new(0x30)));
    assert_eq!(out, h.units);
    out.clear();
    h.units.pop();
    assert!(!wall_gate_fit(&mut h, [3, 4], 2, ClassId::new(0x30), &mut out, sim_world));
    assert!(out.is_empty());
    assert_eq!(h.level_checks, 1);
}

#[test]
fn uneven_tiles_preserve_five_candidates_for_the_capture() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock { units: handles(&[1, 2, 3, 4, 5]), ..Default::default() };
    let mut out = Vec::new();
    assert!(!wall_gate_fit(&mut h, [3, 4], 2, ClassId::new(0x30), &mut out, sim_world));
    assert_eq!(out, h.units);
}

#[test]
fn a_dead_wall_stops_the_check() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock { dead: Some(2), ..Default::default() };
    h.units = handles(&[1, 2, 3, 4, 5]);
    let mut out = Vec::new();
    assert!(!wall_gate_fit(&mut h, [0, 0], 1, ClassId::new(1), &mut out, sim_world));
    assert!(out.is_empty());
    assert_eq!(h.checked, [1, 2]);
}

#[test]
fn a_gate_is_built_from_the_five_walls() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock {
        units: handles(&[10, 11, 12, 13, 14, 15]),
        ratios: [1., 0.75, 0.5, 0.75, 1.].into(),
        ..Default::default()
    };
    h.sides[2] = Some(handles(&[10, 11, 12, 13, 14]));
    let completion = build_gate(
        &mut h,
        GateOrder { tile: [7, 8], player: PlayerId::new(1), technology: TechnologyId::new(99), direction: 3 },
        replace,
        sim_world,
    );
    assert_eq!(h.replaced, (10..15).map(|u| (u, i64::from(u32::MAX), 42)).collect::<Vec<_>>());
    assert_eq!(h.turns, [(20, 3, 0), (21, 3, 1), (22, 3, 2), (23, 3, 3), (24, 3, 4)]);
    assert_eq!(h.links, [(24, 20), (20, 23), (23, 21), (21, 22)]);
    assert_eq!(
        h.actions,
        [
            (24, EEUnitActionID::kActionIdle),
            (20, EEUnitActionID::kActionIdle),
            (23, EEUnitActionID::kActionClosed),
            (21, EEUnitActionID::kActionClosed),
            (22, EEUnitActionID::kActionClosed)
        ]
    );
    assert_eq!(h.health, Some((22, 0.5)));
    assert_eq!(h.posts, [(24, 20.), (20, 20.)]);
    assert_eq!(
        completion.map(|(plan, g)| (plan.player, plan.class, g)),
        Some((Some(PlayerHandle::fixture(5)), Some(UnitClassHandle::fixture(42)), Some(UnitHandle::fixture(22))))
    );
}
#[test]
fn no_wall_no_gate() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    let completion = build_gate(
        &mut h,
        GateOrder { tile: [7, 8], player: PlayerId::new(1), technology: TechnologyId::new(99), direction: 3 },
        replace,
        sim_world,
    );
    assert!(completion.is_none());
    assert!(h.fits.is_empty());
    assert!(h.replaced.is_empty());
}
#[test]
fn a_replaced_gate_piece_takes_its_four_pieces_along() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock { parts: [10, 11, 0, 13, 14], ..Default::default() };
    gate_replaced(
        &mut h,
        UnitQueries { class: Some(UnitClassHandle::fixture(1)), unit: Some(UnitHandle::fixture(2)) },
        Some(UnitHandle::fixture(32)),
        replace,
        sim_world,
    );
    assert_eq!(h.queried, [0, 1, 3, 4]);
    assert_eq!(h.links, [(34, 30), (30, 33), (33, 31), (31, 32)]);
    assert_eq!(
        h.actions,
        [
            (34, EEUnitActionID::kActionIdle),
            (30, EEUnitActionID::kActionIdle),
            (33, EEUnitActionID::kActionOpening),
            (31, EEUnitActionID::kActionOpening)
        ]
    );
}
#[test]
fn a_missing_gate_piece_is_skipped() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock { parts: [10, 11, 0, 0, 14], ..Default::default() };
    gate_replaced(
        &mut h,
        UnitQueries { class: Some(UnitClassHandle::fixture(1)), unit: Some(UnitHandle::fixture(2)) },
        Some(UnitHandle::fixture(32)),
        replace,
        sim_world,
    );
    assert_eq!(h.replaced, [(10, 1, 6), (11, 1, 6), (14, 1, 6)]);
    assert_eq!(h.links, [(34, 30), (31, 32)]);
    assert_eq!(
        h.actions,
        [(34, EEUnitActionID::kActionIdle), (30, EEUnitActionID::kActionIdle), (31, EEUnitActionID::kActionOpening)]
    );
}
#[test]
fn a_broken_chain_does_not_take_the_gate_or_a_piece_twice() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock { parts: [10, 7, 0, 13, 10], ..Default::default() };
    gate_replaced(
        &mut h,
        UnitQueries { class: Some(UnitClassHandle::fixture(1)), unit: Some(UnitHandle::fixture(7)) },
        Some(UnitHandle::fixture(32)),
        replace,
        sim_world,
    );
    assert_eq!(h.replaced, [(10, 1, 6), (13, 1, 6)]);
    assert_eq!(h.links, [(30, 33)]);
}
#[test]
fn the_middle_wall_of_the_one_fitting_direction_is_highlighted() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock { player_lists: [handles(&[50]), handles(&[40])].into(), ..Default::default() };
    h.sides[1] = Some(handles(&[50, 51, 52, 53]));
    highlight_gate_walls(&mut h, Some(PlayerHandle::fixture(9)), ClassId::new(0x30), sim_world);
    assert_eq!(h.colors, [(50, None), (51, Some(2))]);
    assert_eq!(h.fits[1], ([0, 0], 2, ClassId::new(0x30)));
}
#[test]
fn the_gate_wall_is_the_first_tinted_wall_on_the_tile() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock { occupants: vec![0, 9, 8], ..Default::default() };
    assert_eq!(find_gate_wall(&mut h, [1, 2], sim_world), Some(3));
    assert_eq!(find_gate_wall(&mut Mock::default(), [1, 2], sim_world), None);
}
#[test]
fn the_nearest_target_building_is_found_ring_by_ring() {
    let mut rings = Vec::new();
    let result = search_rings(|radius| {
        rings.push(radius);
        (radius == 2).then_some(UnitHandle::fixture(8))
    });
    assert_eq!(result, Some(UnitHandle::fixture(8)));
    assert_eq!(rings, [1, 2]);
}
#[test]
fn a_gate_lists_the_tiles_of_its_pieces_not_left_out() {
    let mut h = Mock::default();
    let mut tiles = vec![[7, 7]];
    gate_surrounding(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(3)), &mut tiles, 1, false);
    assert_eq!(h.visits, [2, 3]);
    assert_eq!(tiles, [[0, 1], [3, 2], [1, 2]]);
    tiles.push([5, 2]);
    gate_surrounding(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(3)), &mut tiles, 1, true);
    assert_eq!(tiles, [[0, 1], [5, 2], [3, 2], [1, 2]]);
}
#[test]
fn gates_and_space_buildings_run_base_creation_first() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    gate_unit_created(
        &mut h,
        UnitQueries { class: Some(UnitClassHandle::fixture(1)), unit: Some(UnitHandle::fixture(2)) },
        sim_world,
    );
    space_unit_created(
        &mut h,
        UnitQueries { class: Some(UnitClassHandle::fixture(1)), unit: Some(UnitHandle::fixture(2)) },
        sim_world,
    );
    assert_eq!(h.events, ["building", "close", "building", "space"]);
}
#[test]
fn a_space_building_arrives_on_its_waypoint_tile() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock { at: [3, 4], point: [3.5, 4.5, 0.], ..Default::default() };
    assert!(space_arrived(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), 1.0, sim_world));
    h.at = [0, 0];
    assert!(space_arrived(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), 0.05, sim_world));
    assert!(!space_arrived(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), 1.0, sim_world));
}

#[test]
fn highlighting_follows_the_link_but_turning_updates_the_addressed_piece() {
    use crate::units::step::UnitStep;
    let mut w = crate::World::new();
    let (child, _) = w.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let mut source = Box::new(crate::world::Unit::new(false));
    source.unit.complex_unit = Some(child);
    let (parent, handle) = w.units_mut().insert(source, false);
    for edit in [WallFacing::Highlight(3), WallFacing::Highlight(2), WallFacing::Turned(4)] {
        edit.apply(UnitStep::new(&mut w, handle, false)).unwrap();
    }
    assert_eq!(w.units().get(parent).unwrap().complex.gate_direction, 4);
    assert_eq!(w.units().get(child).unwrap().complex.gate_direction, 3);
    WallFacing::Clear.apply(UnitStep::new(&mut w, handle, false)).unwrap();
    assert!(!w.units().get(child).unwrap().complex.is_tinted);
    assert_eq!(w.units().get(child).unwrap().complex.gate_direction, 0);
    w.units_mut().remove(child).unwrap();
    let (next, _) = w.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    assert_eq!(WallFacing::Highlight(3).apply(UnitStep::new(&mut w, handle, false)), None);
    assert!(!w.units().get(next).unwrap().complex.is_tinted);
}

#[test]
fn target_search_uses_the_live_unit_and_class_in_the_supplied_world() {
    let mut world = crate::World::new();
    let id = crate::ids::ClassId::new(4);
    let mut class = crate::world::UnitClass::new();
    class.fields.category = EEUnitCategory::kUnitCategoryBuilding;
    class.fields.unit_type = ClassId::new(1);
    world.unit_classes_mut().insert(id, class);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    unit.unit.unit_class = Some(id);
    unit.unit.hit_points = 1;
    let (key, handle) = world.units_mut().insert(unit, true);
    assert!(targetable_building(&world, Some(handle)));
    // A targetable unit without a published tile is not a ring candidate.
    assert_eq!(nearest_target_building(&world, Some(handle)), None);
    assert!(!targetable_building(&crate::World::new(), Some(handle)));
    world.units_mut().get_mut(key).unwrap().unit.hit_points = 0;
    assert!(!targetable_building(&world, Some(handle)));
}

#[test]
fn fitting_appends_to_the_callers_walls_and_skips_level_checks_for_a_dead_piece() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock { units: handles(&[2, 3, 4, 5]), level: true, ..Default::default() };
    let mut walls = handles(&[1]);
    assert!(wall_gate_fit(&mut h, [3, 4], 2, ClassId::new(0x30), &mut walls, sim_world));
    assert_eq!(walls, handles(&[1, 2, 3, 4, 5]));
    h.dead = Some(3);
    h.checked.clear();
    walls.truncate(1);
    assert!(!wall_gate_fit(&mut h, [3, 4], 2, ClassId::new(0x30), &mut walls, sim_world));
    assert!(walls.is_empty());
    assert_eq!(h.checked, [1, 2, 3]);
    assert_eq!(h.level_checks, 1);
}
