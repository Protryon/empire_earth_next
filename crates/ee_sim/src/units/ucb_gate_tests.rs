use super::*;
use crate::units::uc_mock::Mock;

const EE_UNITS_UCB_REPLACE_UNIT: i32 = 1120;

fn replace(h: &mut Mock, request: crate::units::uu_body::Replacement) -> u64 {
    h.uc(EE_UNITS_UCB_REPLACE_UNIT, 0, 0, request.unit, request.player, request.class as i64, &mut [0.0; 4]) as u64
}

#[derive(Default)]
pub(crate) struct Walls {
    units: Vec<u64>,
    level: bool,
    level_checks: usize,
    gate: Option<([i32; 2], i32)>,
    filter: Option<i32>,
    player_lists: std::collections::VecDeque<Vec<u64>>,
    sides: [Option<Vec<u64>>; 4],
    fits: Vec<([i32; 2], i32, u32)>,
    rings: Vec<i32>,
}

impl WallQueries for Mock {
    fn gate_tiles(&mut self, tile: [i32; 2], direction: i32) -> Vec<[i32; 2]> {
        self.walls.gate = Some((tile, direction));
        vec![tile]
    }
    fn on_tiles(&mut self, tiles: &[[i32; 2]], kind: Option<i32>, units: &mut Vec<u64>) {
        assert_eq!(tiles, [self.walls.gate.unwrap().0]);
        self.walls.filter = kind;
        units.extend_from_slice(&self.walls.units);
    }
    fn level(&mut self, _: &[[i32; 2]]) -> bool {
        self.walls.level_checks += 1;
        self.walls.level
    }
    fn player_walls(&mut self, _: i32, _: i32) -> Vec<u64> {
        self.walls.player_lists.pop_front().unwrap()
    }
    fn fits(&mut self, tile: [i32; 2], direction: i32, kind: u32, units: &mut Vec<u64>) -> bool {
        self.walls.fits.push((tile, direction, kind));
        if let Some(walls) = &self.walls.sides[direction as usize - 1] {
            units.extend_from_slice(walls);
            true
        } else {
            false
        }
    }
    fn ring(&mut self, _: [i32; 2], radius: i32) -> Vec<[i32; 2]> {
        self.walls.rings.push(radius);
        if radius == 2 {
            vec![[3, 4]]
        } else {
            Vec::new()
        }
    }
}

#[test]
fn a_gate_fits_on_five_built_walls_on_level_tiles() {
    let mut h = Mock::default().answer(EE_UNITS_UCB_BUILT_ALIVE, 1);
    h.walls.units = vec![1, 2, 3, 4, 5];
    h.walls.level = true;
    let mut out = Vec::new();
    assert!(wall_gate_fit(&mut h, [3, 4], 2, 0x30, &mut out));
    assert_eq!(h.walls.gate, Some(([3, 4], 2)));
    assert_eq!(h.walls.filter, Some(0x30));
    assert_eq!(out, h.walls.units);
    out.clear();
    h.walls.units.pop();
    assert!(!wall_gate_fit(&mut h, [3, 4], 2, 0x30, &mut out));
    assert!(out.is_empty());
    assert_eq!(h.walls.level_checks, 1);
}

#[test]
fn uneven_tiles_preserve_five_candidates_for_the_capture() {
    let mut h = Mock::default().answer(EE_UNITS_UCB_BUILT_ALIVE, 1);
    h.walls.units = vec![1, 2, 3, 4, 5];
    let mut out = Vec::new();
    assert!(!wall_gate_fit(&mut h, [3, 4], 2, 0x30, &mut out));
    assert_eq!(out, h.walls.units);
}

#[test]
fn a_dead_wall_stops_the_check() {
    let mut h = Mock::default().sequence(EE_UNITS_UCB_BUILT_ALIVE, &[1, 0, 1]);
    h.walls.units = vec![1, 2, 3, 4, 5];
    let mut out = Vec::new();
    assert!(!wall_gate_fit(&mut h, [0, 0], 1, 1, &mut out));
    assert!(out.is_empty());
    assert_eq!(h.count(EE_UNITS_UCB_BUILT_ALIVE), 2);
}

#[test]
fn a_gate_is_built_from_the_five_walls() {
    let mut h = Mock::default()
        .answer(EE_UNITS_UCB_PLAYER_AT, 5)
        .answer(EE_UNITS_UCB_CLASS_IS_WALL, 1)
        .answer(EE_UNITS_UCB_TECH_CLASS, 42)
        .answer(EE_UNITS_UCB_PLAYER_ID, -1)
        .sequence(EE_UNITS_UCB_HIT_RATIO, &[])
        .sequence(EE_UNITS_UCB_REPLACE_UNIT, &[20, 21, 22, 23, 24])
        .sequence(EE_UNITS_UCB_MESH_Z, &[]);
    h.walls.units = vec![10, 11, 12, 13, 14, 15];
    h.walls.sides[2] = Some(vec![10, 11, 12, 13, 14]);
    h.floats.insert(EE_UNITS_UCB_HIT_RATIO, [0.5, 0.0, 0.0, 0.0]);
    build_gate(&mut h, [7, 8], 1, 99, 3, replace);
    assert_eq!(
        h.args(EE_UNITS_UCB_REPLACE_UNIT),
        (10..15).map(|wall| (wall, i64::from(u32::MAX), 42)).collect::<Vec<_>>()
    );
    assert_eq!(h.args(EE_UNITS_UCB_TURN_GATE_PART).iter().map(|e| e.2).collect::<Vec<_>>(), [0, 1, 2, 3, 4]);
    let links: Vec<(u64, i64)> = h.args(EE_UNITS_UCB_LINK_PART).iter().map(|e| (e.0, e.1)).collect();
    assert_eq!(links, [(24, 20), (20, 23), (23, 21), (21, 22)]);
    let actions: Vec<(u64, i64)> = h.args(EE_UNITS_UCB_START_ACTION_OF).iter().map(|e| (e.0, e.1)).collect();
    assert_eq!(
        actions,
        [(24, ACTION_IDLE), (20, ACTION_IDLE), (23, ACTION_CLOSED), (21, ACTION_CLOSED), (22, ACTION_CLOSED)]
    );
    assert_eq!(h.floats_of(EE_UNITS_UCB_SET_HEALTH)[0][0], 0.5);
    assert_eq!(h.args(EE_UNITS_UCB_SET_HEALTH)[0].0, 22);
    assert!(!h.has(EE_UNITS_UCB_FLUSH_PLACEMENTS));
    assert!(!h.has(EE_UNITS_UCB_ENERGY_WALL));
}

#[test]
fn no_wall_no_gate() {
    let mut h = Mock::default();
    build_gate(&mut h, [7, 8], 1, 99, 3, replace);
    assert!(h.walls.fits.is_empty());
    assert!(!h.has(EE_UNITS_UCB_REPLACE_UNIT));
}

#[test]
fn a_replaced_gate_piece_takes_its_four_pieces_along() {
    let mut h = Mock::default()
        .sequence(EE_UNITS_UCB_REPLACE_UNIT, &[30, 31, 33, 34])
        .sequence(EE_UNITS_UCB_GET_PART, &[10, 11, 13, 14])
        .answer(EE_UNITS_UCB_COMMAND_TYPE_OF, 15002);
    gate_replaced(&mut h, 1, 2, 32, replace);
    assert_eq!(h.args(EE_UNITS_UCB_GET_PART).iter().map(|e| e.1).collect::<Vec<_>>(), [0, 1, 3, 4]);
    let links: Vec<(u64, i64)> = h.args(EE_UNITS_UCB_LINK_PART).iter().map(|e| (e.0, e.1)).collect();
    assert_eq!(links, [(34, 30), (30, 33), (33, 31), (31, 32)]);
    let actions: Vec<(u64, i64)> = h.args(EE_UNITS_UCB_START_ACTION_OF).iter().map(|e| (e.0, e.1)).collect();
    assert_eq!(actions, [(34, ACTION_IDLE), (30, ACTION_IDLE), (33, 15002), (31, 15002)]);
}

#[test]
fn a_missing_gate_piece_is_skipped() {
    // door 3 gone (the divergence from the original, which replaced the null piece and faulted)
    let mut h = Mock::default()
        .sequence(EE_UNITS_UCB_GET_PART, &[10, 11, 0, 14])
        .sequence(EE_UNITS_UCB_REPLACE_UNIT, &[30, 31, 34])
        .answer(EE_UNITS_UCB_COMMAND_TYPE_OF, 15002);
    gate_replaced(&mut h, 1, 2, 32, replace);
    assert_eq!(h.args(EE_UNITS_UCB_REPLACE_UNIT).iter().map(|e| e.0).collect::<Vec<_>>(), [10, 11, 14]);
    let links: Vec<(u64, i64)> = h.args(EE_UNITS_UCB_LINK_PART).iter().map(|e| (e.0, e.1)).collect();
    assert_eq!(links, [(34, 30), (31, 32)]);
    let actions: Vec<(u64, i64)> = h.args(EE_UNITS_UCB_START_ACTION_OF).iter().map(|e| (e.0, e.1)).collect();
    assert_eq!(actions, [(34, ACTION_IDLE), (30, ACTION_IDLE), (31, 15002)]);
}

#[test]
fn a_broken_chain_does_not_take_the_gate_or_a_piece_twice() {
    // the complex (7) answered for part 1, part 0's piece again for part 4
    let mut h = Mock::default()
        .answer(EE_UNITS_UCB_COMPLEX_OF, 7)
        .sequence(EE_UNITS_UCB_GET_PART, &[10, 7, 13, 10])
        .sequence(EE_UNITS_UCB_REPLACE_UNIT, &[30, 33]);
    gate_replaced(&mut h, 1, 2, 32, replace);
    assert_eq!(h.args(EE_UNITS_UCB_REPLACE_UNIT).iter().map(|e| e.0).collect::<Vec<_>>(), [10, 13]);
    let links: Vec<(u64, i64)> = h.args(EE_UNITS_UCB_LINK_PART).iter().map(|e| (e.0, e.1)).collect();
    assert_eq!(links, [(30, 33)]);
}

#[test]
fn the_middle_wall_of_the_one_fitting_direction_is_highlighted() {
    let mut h = Mock::default();
    h.walls.player_lists = [vec![], vec![40]].into();
    h.walls.sides[1] = Some(vec![50, 51, 52, 53]);
    h.sequences.insert(EE_UNITS_UCB_COMPLEX_FIELD, vec![51]);
    highlight_gate_walls(&mut h, 9, 0x30);
    assert_eq!(h.args(EE_UNITS_UCB_SET_COLOR), [(51, 1, 0)]);
    assert!(h.edited(51, UnitEdit::GateAppearance { tinted: true, direction: 2 }));
    assert_eq!(h.walls.fits[1], ([0, 0], 2, 0x30));
}

#[test]
fn the_gate_wall_is_the_first_tinted_wall_on_the_tile() {
    let mut h = Mock::default()
        .answer(EE_UNITS_UCB_MAP_TILE, 5)
        .units_at(5, &[0, 8])
        .answer(EE_UNITS_UCB_TINTED_WALL, 1)
        .answer(EE_UNITS_UCB_GATE_DIRECTION_OF, 3);
    assert_eq!(find_gate_wall(&mut h, [1, 2]), Some(3));
    assert_eq!(find_gate_wall(&mut Mock::default(), [1, 2]), None);
}

#[test]
fn the_nearest_target_building_is_found_ring_by_ring() {
    let mut h =
        Mock::default().answer(EE_UNITS_UCB_MAP_TILE, 5).units_at(5, &[8]).answer(EE_UNITS_UCB_TARGET_BUILDING, 1);
    assert_eq!(nearest_target_building(&mut h, 1, 2), 8);
    assert_eq!(h.walls.rings, [1, 2]);
}

#[test]
fn a_gate_lists_the_tiles_of_its_pieces_not_left_out() {
    let mut h = Mock::default()
        .answer(EE_UNITS_UCB_COMPLEX_OF, 3)
        .sequence(EE_UNITS_UCB_PREVIOUS_PART, &[2, 0])
        .sequence(EE_UNITS_UCB_NEXT_PART_OF, &[3, 0])
        .sequence(EE_UNITS_UCB_PART_LEFT_OUT, &[0, 1]);
    gate_surrounding(&mut h, 1, 3, 77, 1, false);
    assert_eq!(h.args(EE_UNITS_UCB_TILES_CLEAR), [(77, 0, 0)]);
    assert_eq!(h.args(EE_UNITS_UCB_GATE_BASE_SURROUNDING), [(2, 77, 1)]);
    assert!(h.at(EE_UNITS_UCB_GATE_BASE_SURROUNDING) < h.at(EE_UNITS_UCB_SORT_UNIQUE));
}

#[test]
fn the_chain_head_gate_starts_closed() {
    let mut h = Mock::default().answer(EE_UNITS_UCB_CHAIN_HEAD, 1);
    gate_unit_created(&mut h, 1, 2);
    assert_eq!(
        h.ops(),
        [
            EE_UNITS_UCB_BUILDING_UNIT_CREATED,
            EE_UNITS_UCB_CHAIN_HEAD,
            EE_UNITS_UCB_START_ACTION,
            EE_UNITS_UCB_ACTION_CHANGED
        ]
    );
}

#[test]
fn a_space_building_arrives_on_its_waypoint_tile() {
    let mut h = Mock::default()
        .answer(EE_UNITS_UCB_SELF_TILE_X, 3)
        .answer(EE_UNITS_UCB_SELF_TILE_Y, 4)
        .float(EE_UNITS_UCB_NEXT_WAYPOINT, [3.5, 4.5, 0.0, 0.0]);
    assert!(space_arrived(&mut h, 1, 2, 1.0));
    assert!(space_arrived(&mut Mock::default(), 1, 2, 0.05));
    let mut h = Mock::default().float(EE_UNITS_UCB_NEXT_WAYPOINT, [3.5, 4.5, 0.0, 0.0]);
    assert!(!space_arrived(&mut h, 1, 2, 1.0));
}
