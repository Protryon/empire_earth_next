//! Operations on generational goal keys. Zero represents an absent goal.
use crate::units::goal_obj::construct_goal;
use crate::units::location::EeUnitsLocationGoal;
use crate::units::rust_goal::EeUnitsGoalIo;
use crate::units::rust_goal::GoalAction;
use ee_base::math::types::Ge3DPoint;

/// An answer block with `i[0..3]` set.
fn io3(values: [i64; 3]) -> EeUnitsGoalIo {
    let mut io = EeUnitsGoalIo::default();
    io.i[..3].copy_from_slice(&values);
    io
}

/// Each constructor fixes the goal kind alongside its initial state. The
/// load-only variants that allocate an empty record stay in `empty_goal`.
pub fn attack(arg: bool, attacker: u64, target: u64, convert: bool) -> u64 {
    construct_goal(
        (crate::combat::goal_dispatch::GOAL_ATTACK_UNIT, arg),
        GoalAction::NewAttack { convert },
        (attacker, target),
        &mut EeUnitsGoalIo::default(),
    )
}
pub fn attack_ground(arg: bool, point: [f32; 3]) -> u64 {
    let mut io = EeUnitsGoalIo::default();
    io.f[..3].copy_from_slice(&point);
    construct_goal((crate::combat::goal_dispatch::GOAL_ATTACK_GROUND, arg), GoalAction::NewGround, (0, 0), &mut io)
}
pub fn calamity(arg: bool, caster: u64, target: u64, tile: [i32; 2], technology: i32) -> u64 {
    construct_goal(
        (crate::units::rust_goal::GOAL_CAST_CALAMITY, arg),
        GoalAction::NewCalamity,
        (caster, target),
        &mut io3([tile[0].into(), tile[1].into(), technology.into()]),
    )
}
pub fn unload(arg: bool, transport: u64, tile: [i32; 2]) -> u64 {
    construct_goal(
        (crate::units::rust_goal::GOAL_UNLOAD_TRANSPORT, arg),
        GoalAction::NewUnload,
        (transport, 0),
        &mut io3([tile[0].into(), tile[1].into(), 0]),
    )
}
pub fn gather(arg: bool, resource: u64, storage: u64) -> u64 {
    construct_goal(
        (crate::units::gather::GOAL_GATHER, arg),
        GoalAction::NewGather,
        (resource, storage),
        &mut EeUnitsGoalIo::default(),
    )
}
pub fn build(arg: bool, player: u64, building: u64) -> u64 {
    construct_goal(
        (crate::units::build::GOAL_BUILD_REPAIR, arg),
        GoalAction::NewBuild,
        (player, building),
        &mut EeUnitsGoalIo::default(),
    )
}
pub fn heal(arg: bool, healee: u64) -> u64 {
    construct_goal(
        (crate::units::rust_goal::GOAL_HEAL_UNIT, arg),
        GoalAction::NewHeal,
        (healee, 0),
        &mut EeUnitsGoalIo::default(),
    )
}
pub fn patrol(arg: bool, group: u64, target: u64) -> u64 {
    construct_goal(
        (crate::units::rust_goal::GOAL_PATROL, arg),
        GoalAction::NewPatrol,
        (group, target),
        &mut EeUnitsGoalIo::default(),
    )
}
pub fn empty_patrol(arg: bool) -> u64 {
    construct_goal(
        (crate::units::rust_goal::GOAL_PATROL, arg),
        GoalAction::PatrolNewEmpty,
        (0, 0),
        &mut EeUnitsGoalIo::default(),
    )
}
pub fn explore(arg: bool) -> u64 {
    construct_goal(
        (crate::units::rust_goal::GOAL_EXPLORE, arg),
        GoalAction::NewExplore,
        (0, 0),
        &mut EeUnitsGoalIo::default(),
    )
}
/// `NewLoad`'s order of the units: `std::sort` by `mUnitID`, then `std::unique`.
fn sort_load_units_in(units: &crate::world::unit::Units, handles: &mut Vec<u64>) {
    let id = |u: &u64| units.get_by_handle(*u).map_or(0, |unit| unit.rts.mUnitID);
    crate::units::msvc_sort::sort_by(handles, |a, b| id(a) < id(b));
    handles.dedup();
}

/// Sort and de-duplicate the caller's list before allocating. Keep all host
/// callbacks outside the borrow, including references taken by NewLoad.
pub fn new_load(kind: u8, arg: bool, container: u64, handles: &mut Vec<u64>) -> u64 {
    let (goal, ()) = crate::units::goal_obj::allocate(|world| {
        if handles.len() > 1 {
            sort_load_units_in(world.units(), handles);
        }
        Some((kind, arg, ()))
    })
    .expect("load goals allow an empty unit list");
    let mut io = EeUnitsGoalIo { list: handles.clone(), ..Default::default() };
    crate::units::goal_obj::initialize(goal, kind, GoalAction::NewLoad, (container, 0), &mut io);
    goal
}

/// `goal->Call(operation, a, b, {{i0, i1, i2}})`.
pub fn ee_units_goal_call3(op: GoalAction, goal: u64, targets: (u64, u64), vals: [i64; 3]) -> i64 {
    let mut io = io3(vals);
    crate::units::goal_obj::invoke_io(goal, op, targets, &mut io)
}

/// `SetPathAttempts(value)`: the base's `mPathAttempts`, then the kind's operation.
pub fn ee_units_goal_set_path_attempts(goal: u64, value: i32) {
    crate::units::goal_obj::set_path_attempts(goal, value, None, None);
}

#[cfg(not(test))]
pub(crate) fn calamity_type(goal: u64) -> i32 {
    let mut io = EeUnitsGoalIo::default();
    crate::units::goal_obj::invoke_io(goal, GoalAction::CalamityFields, (0, 0), &mut io);
    io.i[0] as i32
}

pub fn unload_transport(goal: u64) -> u64 {
    crate::units::goal_obj::invoke(goal, GoalAction::UnloadFields, (0, 0)) as u64
}
pub fn ee_units_location_goal_of(goal: u64) -> EeUnitsLocationGoal {
    crate::units::location::get(goal)
}

pub fn set_group_movement(goal: u64, group_movement: bool) {
    let r = crate::units::location::get(goal);
    crate::units::location::put(goal, EeUnitsLocationGoal { group_movement, ..r });
}

pub fn set_group_path_state(goal: u64, group_path_state: u8) {
    let r = crate::units::location::get(goal);
    crate::units::location::put(goal, EeUnitsLocationGoal { group_path_state, ..r });
}

/// `SetLocation(point)`: the record's location.
pub fn ee_units_location_goal_set_point(goal: u64, x: f32, y: f32, z: f32) {
    let r = crate::units::location::get(goal);
    crate::units::location::put(goal, EeUnitsLocationGoal { location: [x, y, z], ..r });
}

/// The location goal's point by value (`EEUGRust::GetLocation`).
pub fn ee_units_location_goal_point(goal: u64) -> Ge3DPoint {
    let l = crate::units::location::get(goal).location;
    Ge3DPoint { x: l[0], y: l[1], z: l[2] }
}

/// `NewLocationGoal(point, arg, forced, face, yaw, auto, state)` (EEUGRust.cpp): a location goal made by its
/// `GoalAction::NewLocation` (the flags in `i`, the point and yaw in `f`).
#[allow(clippy::too_many_arguments)]
pub fn ee_units_goal_new_location(
    arg: bool,
    x: f32,
    y: f32,
    z: f32,
    forced_move: bool,
    should_face: bool,
    yaw: f32,
    auto_waypoint: bool,
    group_path_state: u8,
) -> u64 {
    let mut io = EeUnitsGoalIo::default();
    io.i[..4].copy_from_slice(&[
        i64::from(forced_move),
        i64::from(should_face),
        i64::from(auto_waypoint),
        i64::from(group_path_state),
    ]);
    io.f[..4].copy_from_slice(&[x, y, z, yaw]);
    construct_goal((crate::units::location::GOAL_LOCATION, arg), GoalAction::NewLocation, (0, 0), &mut io)
}

/// A point operation (`GetDestination`, `GetGoalLocation` seed the block with `point`, `GetCalamityTargetLocation`
/// with zeros): the operation, then the point from `f[0..3]`.
pub fn ee_units_goal_point(op: GoalAction, goal: u64, a: u64, point: &mut [f32; 3], seed: bool) {
    let mut io = EeUnitsGoalIo::default();
    if seed {
        io.f[..3].copy_from_slice(point);
    }
    crate::units::goal_obj::invoke_io(goal, op, (a, 0), &mut io);
    point.copy_from_slice(&io.f[..3]);
}

/// `GetExploreTileCenter(outLocation)`: the explored tile's centre into x and y (z kept).
pub fn ee_units_goal_explore_center(op: GoalAction, goal: u64, point: &mut [f32; 3]) {
    let mut io = EeUnitsGoalIo::default();
    crate::units::goal_obj::invoke_io(goal, op, (0, 0), &mut io);
    point[0] = io.i[0] as i32 as f32 + 0.5;
    point[1] = io.i[1] as i32 as f32 + 0.5;
}

/// The kind of a goal (0 for none).
fn kind_of(goal: u64) -> u8 {
    if goal == 0 {
        0
    } else {
        crate::units::goal_obj::goal_kind_at(goal as usize)
    }
}

/// `EELocationGoalPoint(goal)`: a location goal's point, a heal goal's location, else 0, 0, 0.
pub fn ee_units_goal_location_point_any(goal: u64) -> Ge3DPoint {
    match kind_of(goal) {
        crate::units::location::GOAL_LOCATION => ee_units_location_goal_point(goal),
        crate::combat::goal_heal::GOAL_HEAL_UNIT => crate::combat::goal_heal::ee_combat_heal_location(goal),
        _ => Ge3DPoint::default(),
    }
}

/// `EESetLocationGoalPoint(goal, point)`: a location goal's point, a heal goal's location (another goal untouched).
pub fn ee_units_goal_set_location_point_any(goal: u64, x: f32, y: f32, z: f32) {
    match kind_of(goal) {
        crate::units::location::GOAL_LOCATION => ee_units_location_goal_set_point(goal, x, y, z),
        crate::combat::goal_heal::GOAL_HEAL_UNIT => {
            crate::combat::goal_heal::ee_combat_heal_set_location(goal, x.to_bits(), y.to_bits(), z.to_bits())
        }
        _ => {}
    }
}

/// `EELocationGoalYaw(goal)`: a location goal's yaw, else 0 (the heal goal's was made 0 and never changed).
pub fn ee_units_goal_location_yaw_any(goal: u64) -> f32 {
    if kind_of(goal) == crate::units::location::GOAL_LOCATION {
        return crate::units::location::get(goal).yaw;
    }
    0.0
}

/// How `EEUnitGoal::CreateGoal` makes the load's empty goal of a kind (the New function each case called).
#[derive(Clone, Copy, Debug, PartialEq)]
enum EmptyGoal {
    /// `New(kind, false, op)`
    Io(GoalAction),
    /// `NewAttackGround(GE3DPoint(), false)`
    Ground,
    /// `NewLocation(false, false, false, false)`
    Location,
}

/// The load's empty goal of `kind` (none for an unknown kind), in CreateGoal's switch order.
fn empty_goal(kind: u8) -> Option<EmptyGoal> {
    Some(match kind {
        3 => EmptyGoal::Ground,
        2 => EmptyGoal::Io(GoalAction::AttackNewEmpty),
        4 => EmptyGoal::Io(GoalAction::BuildNewEmpty),
        11 => EmptyGoal::Io(GoalAction::CalamityNewEmpty),
        10 => EmptyGoal::Io(GoalAction::NewExplore),
        6 => EmptyGoal::Io(GoalAction::GatherNewEmpty),
        7 | 12 => EmptyGoal::Io(GoalAction::LoadNewEmpty),
        1 => EmptyGoal::Location,
        9 => EmptyGoal::Io(GoalAction::PatrolNewEmpty),
        8 => EmptyGoal::Io(GoalAction::UnloadNewEmpty),
        15 => EmptyGoal::Io(GoalAction::HealNewEmpty),
        _ => return None,
    })
}

/// `EEUnitGoal::CreateGoal(kind)` (0x23c3e6): the load's empty goal of `kind` given the id it drew back (the loaded
/// record sets its own), or null for an unknown kind.
pub fn ee_units_goal_create(kind: u8) -> u64 {
    let goal = match empty_goal(kind) {
        None => return 0,
        Some(EmptyGoal::Io(op)) => construct_goal((kind, false), op, (0, 0), &mut EeUnitsGoalIo::default()),
        Some(EmptyGoal::Ground) => attack_ground(false, [0.; 3]),
        Some(EmptyGoal::Location) => ee_units_goal_new_location(false, 0.0, 0.0, 0.0, false, false, 0.0, false, 0),
    };
    crate::units::goal_obj::with_goals_mut(|goals| goals.return_load_id(goal));
    goal
}

/// `EEUnitGoal::IsActive(out)` (+0x0c; units round 12, was ee/EEUnitGoal.h's body): the gather goal reports
/// `kActionIdle` (5000) into `out` while not active; the answer is `mIsActive`.
pub fn is_active(goal: &crate::units::goal_obj::GoalBaseSnapshot, out: &mut u32) -> bool {
    if goal.kind == crate::units::gather::GOAL_GATHER && !goal.is_active {
        *out = 5000;
    }
    goal.is_active
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loading_a_goal_preserves_the_next_id_across_wraparound() {
        let mut goals = crate::world::goal::Goals::new();
        goals.set_counter(u32::MAX);
        let loaded = goals.alloc(9, false, 0).to_raw();
        assert_eq!(goals.kind_id(loaded), (9, 0));
        goals.return_load_id(loaded);
        assert_eq!(goals.kind_id(loaded), (9, u32::MAX));
        let next = goals.alloc(1, true, 0).to_raw();
        assert_eq!(goals.kind_id(next), (1, 0));
        goals.remove_raw(loaded);
        assert_eq!(goals.kind_id(loaded), (0, 0));
    }

    #[test]
    fn load_order_uses_only_the_supplied_arena() {
        let mut units = crate::world::unit::Units::new();
        let mut insert = |id| {
            let mut unit = Box::new(crate::world::Unit::new(true));
            unit.rts.mUnitID = id;
            units.insert(unit, false).1
        };
        let late = insert(99);
        let early = insert(3);
        let mut handles = vec![late, early, late, 0, early];
        sort_load_units_in(&units, &mut handles);
        assert_eq!(handles, [0, early, late]);
    }

    #[test]
    fn only_an_inactive_gather_goal_reports_idle() {
        let mut out = 7;
        let mut g =
            crate::units::goal_obj::GoalBaseSnapshot { kind: crate::units::gather::GOAL_GATHER, ..Default::default() };
        assert!(!is_active(&g, &mut out));
        assert_eq!(out, 5000);
        out = 7;
        g.is_active = true;
        assert!(is_active(&g, &mut out));
        g.is_active = false;
        g.kind = 1;
        assert!(!is_active(&g, &mut out));
        assert_eq!(out, 7);
    }

    #[test]
    fn create_goal_makes_each_kind_s_empty_goal_by_its_new_function() {
        assert_eq!(empty_goal(3), Some(EmptyGoal::Ground));
        assert_eq!(empty_goal(2), Some(EmptyGoal::Io(GoalAction::AttackNewEmpty)));
        assert_eq!(empty_goal(15), Some(EmptyGoal::Io(GoalAction::HealNewEmpty)));
        assert_eq!(empty_goal(10), Some(EmptyGoal::Io(GoalAction::NewExplore)));
        assert_eq!(empty_goal(7), empty_goal(12));
        assert_eq!(empty_goal(12), Some(EmptyGoal::Io(GoalAction::LoadNewEmpty)));
        assert_eq!(empty_goal(1), Some(EmptyGoal::Location));
        for unknown in [0u8, 5, 13, 14, 16, 255] {
            assert_eq!(empty_goal(unknown), None);
        }
        assert_eq!(ee_units_goal_create(5), 0);
    }

    #[test]
    fn the_location_setters_change_one_field() {
        let g = 0x9a10;
        crate::units::location::put(
            g,
            EeUnitsLocationGoal { location: [1.0, 2.0, 3.0], yaw: 0.5, forced_move: true, ..Default::default() },
        );
        set_group_movement(g, true);
        set_group_path_state(g, 7);
        ee_units_location_goal_set_point(g, 4.0, 5.0, 6.0);
        let r = ee_units_location_goal_of(g);
        assert_eq!(r.location, [4.0, 5.0, 6.0]);
        assert_eq!((r.yaw, r.forced_move, r.group_movement, r.group_path_state), (0.5, true, true, 7));
        set_group_movement(g, false);
        assert!(!ee_units_location_goal_of(g).group_movement);
    }

    #[test]
    fn the_location_point_of_any_goal_reads_its_kind() {
        let g = crate::units::goal_obj::goal_new(crate::units::location::GOAL_LOCATION, false);

        crate::units::location::put(g, EeUnitsLocationGoal { yaw: 0.25, ..Default::default() });
        ee_units_goal_set_location_point_any(g, 1.0, 2.0, 3.0);
        assert_eq!(ee_units_goal_location_point_any(g), Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 });
        assert_eq!(ee_units_goal_location_yaw_any(g), 0.25);
        assert_eq!(ee_units_goal_location_point_any(0), Ge3DPoint::default());
        assert_eq!(ee_units_goal_location_yaw_any(0), 0.0);
        let other = crate::units::goal_obj::goal_new(9, false);

        ee_units_goal_set_location_point_any(other, 7.0, 7.0, 7.0);
        assert_eq!(ee_units_goal_location_point_any(other), Ge3DPoint::default());
        crate::units::goal_obj::dealloc(g);
        crate::units::goal_obj::dealloc(other);
    }

    #[test]
    fn the_blocks_carry_three_integers() {
        let io = io3([4, -5, 6]);
        assert_eq!(&io.i[..4], &[4, -5, 6, 0]);
        assert_eq!(io.f, [0.0; 8]);
    }
}
