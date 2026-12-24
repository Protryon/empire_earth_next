//! cls_move.rs's tests: the movement bodies over a mock world (tiles with heights and units, units with their
//! records, waypoints and goals), each checked against the C++ body's statements worked by hand.

use super::*;
use crate::ids::{GoalId, UnitClassHandle, UnitHandle};
use crate::unit_ids::EEUnitGoalKind;
use crate::units::unit_class_fields::EeUnitsUnitClassFields;
use crate::units::unit_fields::{EeUnitsComplexUnitFields, EeUnitsRtsUnitFields};
use crate::world::stats_fields::EeUnitsUnitClassUpgradeFields;
use std::collections::BTreeMap;

pub(crate) struct MockUnit {
    pub(crate) rts: Box<EeUnitsRtsUnitFields>,
    pub(crate) cx: Box<EeUnitsComplexUnitFields>,
    pub(crate) class: Option<UnitClassHandle>,
    pub(crate) location: [f32; 3],
    pub(crate) player_id: i32,
    pub(crate) max_velocity: f32,
    pub(crate) waypoints: Vec<Ge3DPoint>,
    pub(crate) goal: Option<GoalId>,
    pub(crate) active_goal: Option<GoalId>,
    pub(crate) blocking: u64,
    pub(crate) last_attacker: u64,
    pub(crate) passable: bool,
    pub(crate) stats: Box<EeUnitsUnitClassUpgradeFields>,
}

#[derive(Default, Clone)]
pub(crate) struct MockGoal {
    pub(crate) kind: Option<EEUnitGoalKind>,
    pub(crate) location: Ge3DPoint,
    pub(crate) b1c: bool,
    pub(crate) b1d: bool,
    pub(crate) auto_waypoint: bool,
    pub(crate) group_path_state: u8,
    pub(crate) path_attempts: i32,
    pub(crate) sidestep: u32,
    pub(crate) target: u64,
}

#[derive(Default)]
pub(crate) struct Mock {
    /// boxed: the records' addresses stay put while the list grows
    #[allow(clippy::vec_box)]
    pub(crate) classes: Vec<Box<EeUnitsUnitClassFields>>,
    pub(crate) units: Vec<MockUnit>,
    pub(crate) goals: Vec<MockGoal>,
    /// tile heights (absent: off the map)
    pub(crate) tiles: BTreeMap<(i32, i32), f32>,
    /// units standing on a tile
    pub(crate) on_tile: BTreeMap<(i32, i32), Vec<Option<UnitHandle>>>,
    /// tiles nobody can stand on
    pub(crate) walls: Vec<Tile>,
    /// the bounded path the path manager answers
    pub(crate) path: Vec<Ge3DPoint>,
    pub(crate) unreachable_join: Option<Tile>,
    pub(crate) pursuer: u64,
    pub(crate) retarget: bool,
    /// the statements, in order
    pub(crate) log: Vec<String>,
    /// cls_carrier.rs': the home bases (0: the first slot's airport), the carriers' tag points, the command, the
    /// random draw, a space map, the tiles the plane can get to
    pub(crate) home: BTreeMap<u64, u64>,
    pub(crate) tags: BTreeMap<(u64, i32), Ge3DPoint>,
    pub(crate) command: i32,
    pub(crate) circle_random: ee_base::random::RandomStream,
    pub(crate) space: bool,
    pub(crate) reach: Vec<Tile>,
}

pub(crate) const CLASS: u64 = 0x100;
const GOAL: u32 = 0x200;

impl Mock {
    fn unit_class_fields(&mut self, obj: u64) -> EeUnitsUnitClassFields {
        if obj == 0 {
            return EeUnitsUnitClassFields::default();
        }
        let class = self.u(obj).class;
        *self.classes[(UnitClassHandle::opt_u64(class) - CLASS) as usize]
    }

    pub(crate) fn map(w: i32, h: i32) -> Mock {
        let mut m = Mock::default();
        for x in 0..w {
            for y in 0..h {
                m.tiles.insert((x, y), 0.5);
            }
        }
        m
    }
    pub(crate) fn class(&mut self, f: impl FnOnce(&mut EeUnitsUnitClassFields)) -> Option<UnitClassHandle> {
        let mut c =
            EeUnitsUnitClassFields { inner_collision_sphere: 0.5, domains: Domains::LAND, ..Default::default() };
        f(&mut c);
        self.classes.push(Box::new(c));
        UnitClassHandle::from_u64(CLASS + self.classes.len() as u64 - 1)
    }
    pub(crate) fn add(&mut self, x: f32, y: f32, class: Option<UnitClassHandle>) -> u64 {
        self.units.push(MockUnit {
            rts: Box::new(EeUnitsRtsUnitFields { tile_x: floor(x) as _, tile_y: floor(y) as _, ..Default::default() }),
            cx: Box::default(),
            class,
            location: [x, y, 0.0],
            player_id: 1,
            max_velocity: 1.0,
            waypoints: Vec::new(),
            goal: None,
            active_goal: None,
            blocking: 0,
            last_attacker: 0,
            passable: true,
            stats: Box::default(),
        });
        self.units.len() as u64
    }
    pub(crate) fn goal(&mut self, g: MockGoal) -> Option<GoalId> {
        self.goals.push(g);
        Some(GoalId::fixture(GOAL + self.goals.len() as u32 - 1))
    }
    pub(crate) fn u(&mut self, unit: u64) -> &mut MockUnit {
        &mut self.units[unit as usize - 1]
    }
    pub(crate) fn g(&mut self, goal: Option<GoalId>) -> &mut MockGoal {
        &mut self.goals[(goal.unwrap().index() - GOAL) as usize]
    }
    pub(crate) fn say(&mut self, s: String) {
        self.log.push(s);
    }
}

impl MoveHost for Mock {
    fn escape(
        &mut self,
        unit: Option<UnitHandle>,
        _enemy: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Option<Escape> {
        let spread = self.unit(unit, sim_world).player_id != 0;
        let distance = if spread {
            lrintf(3. * MV_FLEE_DISTANCE_SCALE)
        } else {
            self.say("random".into());
            2
        };
        self.say(format!("turn_away 6 {spread}"));
        Some(Escape { direction: 2, distance })
    }
    fn unit(&mut self, obj: Option<UnitHandle>, _sim_world: &crate::World) -> EeUnitsUuUnit {
        if obj.is_none() {
            return EeUnitsUuUnit::default();
        }
        let class = self.u(UnitHandle::opt_u64(obj)).class;
        let fields = *self.classes[(UnitClassHandle::opt_u64(class) - CLASS) as usize];
        let u = self.u(UnitHandle::opt_u64(obj));
        EeUnitsUuUnit {
            obj,
            rts: *u.rts,
            cx: Some(crate::units::uu::UuComplexFields::from_fields(&u.cx)),
            class_fields: Some(fields),
            class_obj: class,
            player_id: u.player_id,
            location: u.location,
            stats_max_velocity: u.max_velocity,
            ..Default::default()
        }
    }
    fn route<R>(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        read: impl FnOnce(Route<'_>) -> R,
        _sim_world: &crate::World,
    ) -> R {
        let domains = self.classes[(UnitClassHandle::opt_u64(class) - CLASS) as usize].domains;
        let unit_domains = self.unit_class_fields(UnitHandle::opt_u64(unit)).domains;
        let u = self.u(UnitHandle::opt_u64(unit));
        let mut path = super::super::waypoints::EeUnitsWaypoints::default();
        for point in &u.waypoints {
            path.add([point.x, point.y, point.z], u.location);
        }
        read(Route { path: Some(&path), origin: u.location, domains, unit_domains })
    }
    fn melee_approach(&mut self, unit: Option<UnitHandle>, attack: Option<GoalId>) -> Option<(f32, bool)> {
        let fields = self.unit_class_fields(UnitHandle::opt_u64(unit));
        if fields.is_melee
            && self.u(UnitHandle::opt_u64(unit)).cx.velocity > 0.0
            && attack.is_some()
            && self.g(attack).kind == Some(EEUnitGoalKind::kGoalAttackUnit)
        {
            Some((fields.inner_collision_sphere, self.g(attack).sidestep == 0))
        } else {
            None
        }
    }
    fn motion<R>(
        &mut self,
        obj: Option<UnitHandle>,
        f: impl FnOnce(Motion<'_>) -> R,
        sim_world: &crate::World,
    ) -> Option<R> {
        obj?;
        let tile = self.unit_tile(obj, sim_world);
        let cx = &mut self.u(UnitHandle::opt_u64(obj)).cx;
        let before = cx.velocity;
        let result = f(Motion { tile, velocity_floor: 0., cx });
        let after = cx.velocity;
        if after != before {
            self.say(format!("velocity {after}"));
        }
        Some(result)
    }
    fn path_input(&mut self, unit: Option<UnitHandle>, _sim_world: &crate::World) -> PathInput {
        let radius = self.unit_class_fields(UnitHandle::opt_u64(unit)).inner_collision_sphere;
        let u = self.u(UnitHandle::opt_u64(unit));
        let [x, y, z] = u.location;
        PathInput { goal: u.goal, attack: u.active_goal, position: Ge3DPoint { x, y, z }, radius }
    }
    fn unit_tile(&mut self, obj: Option<UnitHandle>, _sim_world: &crate::World) -> Tile {
        if obj.is_none() {
            return [0, 0];
        }
        let r = &self.u(UnitHandle::opt_u64(obj)).rts;
        [r.tile_x as i32, r.tile_y as i32]
    }
    fn location(&mut self, unit: Option<UnitHandle>, _sim_world: &crate::World) -> GeTransformation {
        let l = self.u(UnitHandle::opt_u64(unit)).location;
        let mut t = GeTransformation::default();
        for i in 0..4 {
            t.m[i][i] = 1.0;
        }
        t.m[0][3] = l[0];
        t.m[1][3] = l[1];
        t.m[2][3] = l[2];
        t
    }
    fn occupants(&mut self, [x, y]: Tile, _sim_world: &crate::World) -> Option<Vec<Option<UnitHandle>>> {
        self.tiles.contains_key(&(x, y)).then(|| self.on_tile.get(&(x, y)).cloned().unwrap_or_default())
    }
    fn passable_by(&mut self, obj: Option<UnitHandle>, _by: Option<UnitHandle>, _sim_world: &crate::World) -> bool {
        self.u(UnitHandle::opt_u64(obj)).passable
    }
    fn can_stand_on(&mut self, tile: Tile, _unit: Option<UnitHandle>, _sim_world: &crate::World) -> bool {
        self.tiles.contains_key(&(tile[0], tile[1])) && !self.walls.contains(&tile)
    }
    fn tile_top_above(&mut self, _x: i32, _y: i32, _sim_world: &crate::World) -> bool {
        false
    }
    fn unit_tiles(&mut self, unit: Option<UnitHandle>, _margin: f32) -> Vec<Tile> {
        let r = &self.u(UnitHandle::opt_u64(unit)).rts;
        vec![[r.tile_x as i32, r.tile_y as i32], [r.tile_x as i32 + 1, r.tile_y as i32]]
    }
    fn tile_line(
        &mut self,
        _: &crate::units::uu_line::CombatCapture,
        from: Tile,
        to: Tile,
        _ends: bool,
        _thin: bool,
    ) -> Vec<Tile> {
        vec![from, to]
    }
    fn move_in_direction(&mut self, x: f32, y: f32, direction: i32, distance: i32, _: &crate::World) -> [f32; 2] {
        [x + (direction * distance) as f32, y]
    }
    fn pursuer_of(&mut self, _unit: Option<UnitHandle>, _sim_world: &crate::World) -> Option<UnitHandle> {
        UnitHandle::from_u64(self.pursuer)
    }
    fn goal(&mut self, unit: Option<UnitHandle>, _sim_world: &crate::World) -> Option<GoalId> {
        self.u(UnitHandle::opt_u64(unit)).goal
    }
    fn detour(
        &mut self,
        (class, unit): (Option<UnitClassHandle>, Option<UnitHandle>),
        count: i32,
        sim_world: &crate::World,
    ) -> (i32, Option<Obstacle>, crate::units::uu_line::CombatCapture) {
        let index = self.route(class, unit, |r| r.bounded_index(count), sim_world);
        let b = self.u(UnitHandle::opt_u64(unit)).blocking;
        let obstacle = (b != 0).then(|| {
            if self.unit_class_fields(b).inner_collision_sphere >= 2. {
                Obstacle::Footprint(UnitHandle::from_u64(b))
            } else {
                Obstacle::One(self.unit_tile(UnitHandle::from_u64(b), sim_world))
            }
        });
        (index, obstacle, Default::default())
    }
    fn goal_and_attacker(
        &mut self,
        unit: Option<UnitHandle>,
        _sim_world: &crate::World,
    ) -> (Option<GoalId>, Option<UnitHandle>) {
        let u = self.u(UnitHandle::opt_u64(unit));
        (u.goal, UnitHandle::from_u64(u.last_attacker))
    }
    fn clear_last_attacker(&mut self, unit: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.u(UnitHandle::opt_u64(unit)).last_attacker = 0;
        self.say("clear_last_attacker".into());
    }
    fn begin_route(
        &mut self,
        (class, unit): (Option<UnitClassHandle>, Option<UnitHandle>),
        attack: Option<GoalId>,
        sim_world: &mut crate::World,
    ) -> (i32, Option<Ge3DPoint>) {
        if attack.is_some() && self.g(attack).kind == Some(EEUnitGoalKind::kGoalAttackUnit) {
            self.sidestep(attack, Sidestep::Reset, sim_world);
        }
        self.route(class, unit, |route| route.start(), sim_world)
    }
    fn goal_location(&mut self, goal: Option<GoalId>, _sim_world: &mut crate::World) -> Ge3DPoint {
        self.g(goal).location
    }
    fn goal_destination(
        &mut self,
        goal: Option<GoalId>,
        _unit: Option<UnitHandle>,
        _from: Ge3DPoint,
        _sim_world: &mut crate::World,
    ) -> Ge3DPoint {
        self.g(goal).location
    }
    fn sidestep(&mut self, attack: Option<GoalId>, change: Sidestep, _sim_world: &mut crate::World) {
        match change {
            Sidestep::Reset => self.g(attack).sidestep = 0,
            Sidestep::Blocked => self.g(attack).sidestep = 1,
            Sidestep::Completed { path } => {
                let goal = self.g(path);
                goal.path_attempts = goal.path_attempts.wrapping_add(8);
                let attack = self.g(attack);
                attack.sidestep = attack.sidestep.wrapping_add(1);
            }
        }
    }
    fn retarget_candidate(&mut self, attack: Option<GoalId>, goal: Option<GoalId>) -> Option<Option<UnitHandle>> {
        let target = self.g(attack).target;
        (self.unit_class_fields(target).is_wall || !self.g(goal).b1c).then_some(UnitHandle::from_u64(target))
    }
    fn failed_detour(&mut self, unit: Option<UnitHandle>, _goal: Option<GoalId>, sim_world: &mut crate::World) {
        if self.motion(unit, |m| m.repeated_collision(), sim_world).unwrap_or(false) {
            self.set_blocking_unit(unit, None, sim_world);
            self.motion(unit, |m| m.stop_for_collision(), sim_world);
            collision_action(self, unit, MV_ACTION_IDLE, sim_world);
        }
    }
    fn ignore_target(&mut self, _unit: Option<UnitHandle>, target: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.say(format!("ignore {}", UnitHandle::opt_u64(target)));
    }
    fn melee_retarget(
        &mut self,
        _unit: Option<UnitHandle>,
        _target: Option<UnitHandle>,
        _attack: Option<GoalId>,
        _sim_world: &mut crate::World,
    ) -> bool {
        self.retarget
    }
    fn set_blocking_unit(
        &mut self,
        unit: Option<UnitHandle>,
        blocker: Option<UnitHandle>,
        _sim_world: &mut crate::World,
    ) {
        self.u(UnitHandle::opt_u64(unit)).blocking = UnitHandle::opt_u64(blocker);
        self.say(format!("blocking {}", UnitHandle::opt_u64(blocker)));
    }
    fn drop_path(&mut self, unit: Option<UnitHandle>) {
        self.u(UnitHandle::opt_u64(unit)).waypoints.clear();
        self.say("drop_path".into());
    }
    fn install_route(&mut self, unit: Option<UnitHandle>, route: RouteEdit, sim_world: &mut crate::World) {
        let append = |this: &mut Self, p: Ge3DPoint, snap: bool| {
            this.u(UnitHandle::opt_u64(unit)).waypoints.push(p);
            this.say(format!("waypoint {} {} {} {snap}", p.x, p.y, p.z));
        };
        match route {
            RouteEdit::Detour { path, trim } => {
                self.say("merge".into());
                let previous: Vec<_> =
                    self.u(UnitHandle::opt_u64(unit)).waypoints.iter().map(|p| [p.x, p.y, p.z]).collect();
                let points = detour_points(path, &previous, trim, self.unit_tile(unit, sim_world));
                self.drop_path(unit);
                for [x, y, z] in points {
                    append(self, Ge3DPoint { x, y, z }, false);
                }
                let cx = &mut self.u(UnitHandle::opt_u64(unit)).cx;
                cx.has_arrived = false;
                cx.collision_state = 1;
            }
            RouteEdit::Sidestep { points, attack, goal } => {
                for p in points {
                    append(self, p, false);
                }
                self.sidestep(attack, Sidestep::Completed { path: goal }, sim_world);
            }
            RouteEdit::Advance { blocked } => {
                let u = self.u(UnitHandle::opt_u64(unit));
                if blocked {
                    u.cx.collision_state = 2;
                }
                u.cx.collision_resolution_count = 0.;
                if !u.waypoints.is_empty() {
                    u.waypoints.remove(0);
                }
                self.say("next_waypoint".into());
            }
            RouteEdit::Flight { from, to, snap } => {
                let stride = PathStride::new(
                    self.u(UnitHandle::opt_u64(unit)).max_velocity,
                    1.,
                    self.unit_class_fields(UnitHandle::opt_u64(unit)).cruise_altitude,
                );
                for p in flight_points(
                    from,
                    to,
                    || stride,
                    |p| {
                        let [x, y] = floor_tile(p);
                        self.tiles.get(&(x, y)).copied().or(snap.then_some(2.))
                    },
                ) {
                    append(self, p, snap);
                }
            }
        }
    }
    fn find_bounded_path(
        &mut self,
        unit: Option<UnitHandle>,
        to: Tile,
        _sim_world: &mut crate::World,
    ) -> Vec<Ge3DPoint> {
        let kind = bounded_kind(self.unit_class_fields(UnitHandle::opt_u64(unit)).domains);
        self.say(format!("find {kind} {} {}", to[0], to[1]));
        if self.unreachable_join == Some(to) {
            return Vec::new();
        }
        self.path.clone()
    }
    fn start_action(&mut self, _unit: Option<UnitHandle>, action: i32, _sim_world: &mut crate::World) {
        self.say(format!("action {action}"));
    }
    fn action_changed(
        &mut self,
        class: Option<UnitClassHandle>,
        _unit: Option<UnitHandle>,
        _sim_world: &mut crate::World,
    ) {
        let class = UnitClassHandle::opt_u64(class);
        self.say(format!("changed {class:#x}"));
    }
    fn route_to_goal(
        &mut self,
        (class, unit): (Option<UnitClassHandle>, Option<UnitHandle>),
        goal: Option<GoalId>,
        point: Ge3DPoint,
        sim_world: &mut crate::World,
    ) {
        if self.route(class, unit, |r| r.domains.has(Domains::SEA | Domains::SPACE), sim_world) {
            self.say("water".into());
        }
        if self.unit(unit, sim_world).stats_max_velocity > 0. {
            let location = self.location(unit, sim_world);
            if let Some(to) = destination_tile(&location, point) {
                self.request_path(UnitHandle::opt_u64(unit), goal, to, &location);
            } else {
                self.say("cancel".into());
            }
        }
        if self.u(UnitHandle::opt_u64(unit)).waypoints.is_empty() {
            self.u(UnitHandle::opt_u64(unit)).cx.current_physics_action = 4;
        }
    }
    fn flee_goal(
        &mut self,
        _unit: Option<UnitHandle>,
        to: [f32; 2],
        previous: Option<GoalId>,
        _sim_world: &mut crate::World,
    ) {
        let keep = previous.is_some() && self.g(previous).kind == Some(EEUnitGoalKind::kGoalExplore);
        self.say(format!("flee {} {} {keep}", to[0], to[1]));
    }
}

impl Mock {
    fn request_path(&mut self, unit: u64, goal: Option<GoalId>, to: Tile, location: &GeTransformation) {
        if set_first_contact(&mut self.u(unit).cx, location) {
            self.say(format!("contact {} {}", location.x(), location.y()));
        }
        let g = self.g(goal);
        let PathOptions { revs, graph, arg8 } = PathOptions::prepare(
            g.kind == Some(EEUnitGoalKind::kGoalLocation),
            g.b1d,
            g.auto_waypoint,
            &mut g.group_path_state,
        );
        self.g(goal).path_attempts += 1;
        self.say(format!("request {} {} {revs} {graph} {arg8}", to[0], to[1]));
    }
}

fn has(m: &Mock, s: &str) -> bool {
    m.log.iter().any(|l| l == s)
}

#[test]
fn motion_keeps_nonarrival_state_and_waits_for_the_blocker_callback_on_retry() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::map(10, 10);
    let c = m.class(|c| c.is_melee = true);
    let u = m.add(2.5, 3.5, c);
    m.u(u).cx.collision_resolution_count = 4.0;
    m.u(u).cx.velocity = f32::NAN;
    let attack = m.goal(MockGoal { kind: Some(EEUnitGoalKind::kGoalAttackUnit), ..Default::default() });
    assert_eq!(m.melee_approach(UnitHandle::from_u64(u), attack), None);
    assert_eq!(m.motion(UnitHandle::from_u64(u), |motion| motion.arrive([3, 2]), sim_world), Some(false));
    assert!(!m.u(u).cx.has_arrived);
    assert_eq!(m.motion(UnitHandle::from_u64(u), |motion| motion.repeated_collision(), sim_world), Some(false));
    assert_eq!(m.motion(UnitHandle::from_u64(u), |motion| motion.repeated_collision(), sim_world), Some(true));
    assert_eq!(m.u(u).cx.collision_resolution_count, 4.0);
    assert!(m.u(u).cx.velocity.is_nan());
}

#[test]
fn blocking_motion_appends_the_single_tile_before_the_footprint_and_resets_retries() {
    let mut m = Mock::map(10, 10);
    let c = m.class(|_| {});
    let u = m.add(2.5, 3.5, c);
    let cx = &mut m.u(u).cx;
    cx.collision_resolution_count = 4.;
    cx.bounded_path_tiles.push(bounded_tile([1, 2]));
    MotionChange::Blocked { single: Some([2, 2]), footprint: vec![[3, 2], [4, 2]] }.apply(cx);
    assert_eq!(cx.collision_resolution_count, 0.);
    let tiles: Vec<_> = cx.bounded_path_tiles.iter().map(|p| [p.x, p.y]).collect();
    assert_eq!(tiles, [[1, 2], [2, 2], [3, 2], [4, 2]]);
}

#[test]
fn find_path_on_the_goal_tile_arrives() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::map(10, 10);
    let c = m.class(|_| {});
    let u = m.add(2.5, 2.5, c);
    let g = m.goal(MockGoal {
        kind: Some(EEUnitGoalKind::kGoalLocation),
        location: Ge3DPoint { x: 2.2, y: 2.8, z: 0.0 },
        ..Default::default()
    });
    m.u(u).goal = g;
    m.u(u).cx.collision_resolution_count = 3.0;
    find_path(&mut m, c, UnitHandle::from_u64(u), sim_world);
    assert!(m.u(u).cx.has_arrived);
    assert_eq!(m.u(u).cx.collision_state, 8);
    assert_eq!(m.u(u).cx.collision_resolution_count, 0.0);
    assert_eq!(m.log, ["blocking 0"]);
}

#[test]
fn find_path_takes_a_bounded_path_ending_at_the_tile() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::map(10, 10);
    let c = m.class(|_| {});
    let u = m.add(2.5, 2.5, c);
    let g = m.goal(MockGoal {
        kind: Some(EEUnitGoalKind::kGoalLocation),
        location: Ge3DPoint { x: 5.5, y: 2.5, z: 0.0 },
        ..Default::default()
    });
    m.u(u).goal = g;
    let wide = m.class(|c| c.inner_collision_sphere = 2.);
    let blocker = m.add(3.5, 2.5, wide);
    m.u(u).blocking = blocker;
    m.u(u).cx.bounded_path_tiles.push(Default::default());
    m.path = vec![
        Ge3DPoint { x: 2.5, y: 2.5, z: 0.0 },
        Ge3DPoint { x: 3.5, y: 2.5, z: 0.0 },
        Ge3DPoint { x: 4.5, y: 2.5, z: 0.0 },
        Ge3DPoint { x: 5.2, y: 2.4, z: 0.0 },
    ];
    find_path(&mut m, c, UnitHandle::from_u64(u), sim_world);
    // With no waypoint, the order itself supplies the detour destination.
    assert!(has(&m, "find 1 5 2"));
    assert!(has(&m, "waypoint 5.5 2.5 0 false"));
    // The stale entry is discarded. Blocker footprint precedes line tiles
    // and the new path destination is excluded from the line.
    let tiles: Vec<_> = m.u(u).cx.bounded_path_tiles.iter().map(|p| [p.x, p.y]).collect();
    assert_eq!(tiles, [[3, 2], [4, 2], [2, 2]]);
    assert_eq!(m.u(u).cx.collision_state, 1);
}

#[test]
fn find_path_with_waypoints_replaces_them_with_the_path() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::map(10, 10);
    let c = m.class(|_| {});
    let u = m.add(2.5, 2.5, c);
    m.u(u).waypoints = vec![Ge3DPoint { x: 5.5, y: 2.5, z: 0.0 }];
    m.path = vec![
        Ge3DPoint { x: 2.5, y: 2.5, z: 0.0 },
        Ge3DPoint { x: 3.5, y: 2.5, z: 0.0 },
        Ge3DPoint { x: 5.1, y: 2.9, z: 0.0 },
    ];
    find_path(&mut m, c, UnitHandle::from_u64(u), sim_world);
    // the last point is replaced by the waypoint; only the starting tile is skipped
    let i = m.log.iter().position(|l| l == "merge").expect("merged");
    assert_eq!(m.log[i + 1], "drop_path");
    assert_eq!(m.log[i + 2], "waypoint 3.5 2.5 0 false");
    assert_eq!(m.log[i + 3], "waypoint 5.5 2.5 0 false");
    assert_eq!(m.log.len(), i + 4);
    assert_eq!(m.u(u).cx.collision_state, 1);
    assert!(!m.u(u).cx.has_arrived);
}

#[test]
fn find_path_without_a_path_waits_then_idles() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::map(10, 10);
    let c = m.class(|_| {});
    let u = m.add(2.5, 2.5, c);
    m.u(u).waypoints = vec![Ge3DPoint { x: 6.5, y: 2.5, z: 0.0 }];
    find_path(&mut m, c, UnitHandle::from_u64(u), sim_world);
    assert_eq!(m.u(u).cx.collision_state, 2);
    m.log.clear();
    m.u(u).cx.velocity = 1.0;
    m.u(u).cx.collision_resolution_count = 2.0;
    find_path(&mut m, c, UnitHandle::from_u64(u), sim_world);
    assert_eq!(m.u(u).cx.velocity, 0.0);
    assert_eq!(m.u(u).cx.collision_resolution_count, 0.0);
    assert_eq!(m.u(u).cx.collision_state, 0);
    assert_eq!(m.u(u).cx.current_physics_action, 6);
    let tail: Vec<_> = m.log.iter().rev().take(4).rev().cloned().collect();
    assert_eq!(
        tail,
        ["blocking 0", "velocity 0", "action 5000", format!("changed {:#x}", UnitClassHandle::opt_u64(c)).as_str()]
    );
}

#[test]
fn find_path_air_index_skips_near_waypoints() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::map(20, 20);
    let c = m.class(|c| c.domains = Domains::AIR);
    let u = m.add(2.5, 2.5, c);
    m.u(u).waypoints = vec![
        Ge3DPoint { x: 3.5, y: 2.5, z: 0.0 },
        Ge3DPoint { x: 4.5, y: 2.5, z: 0.0 },
        Ge3DPoint { x: 12.5, y: 2.5, z: 0.0 },
    ];
    find_path(&mut m, c, UnitHandle::from_u64(u), sim_world);
    // the first waypoint 6 or more away (squared 36) is the third: tile (12, 2)
    assert!(has(&m, "find 1 12 2"));
}

#[test]
fn melee_sidestep_takes_the_freer_side() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::map(20, 20);
    let c = m.class(|c| {
        c.is_melee = true;
        c.inner_collision_sphere = 1.0;
    });
    let wall_class = m.class(|_| {});
    let u = m.add(5.5, 5.5, c);
    let target = m.add(7.5, 5.5, wall_class);
    let g = m.goal(MockGoal {
        kind: Some(EEUnitGoalKind::kGoalLocation),
        location: Ge3DPoint { x: 7.5, y: 5.5, z: 0.0 },
        b1c: true,
        ..Default::default()
    });
    let a = m.goal(MockGoal { kind: Some(EEUnitGoalKind::kGoalAttackUnit), target, ..Default::default() });
    m.u(u).goal = g;
    m.u(u).active_goal = a;
    m.u(u).cx.velocity = 1.0;
    // the side: (-(0), 2, 0) normalized * 2 = (0, 2): left is y + 2, right y - 2; a unit on the left
    m.on_tile.insert((5, 7), vec![UnitHandle::from_u64(target)]);
    find_path(&mut m, c, UnitHandle::from_u64(u), sim_world);
    assert!(has(&m, "waypoint 5.5 3.5 0 false"));
    assert!(has(&m, "waypoint 7.5 3.5 0 false"));
    assert_eq!(m.g(g).path_attempts, 8);
    assert_eq!(m.g(a).sidestep, 1);
}

#[test]
fn melee_sidestep_retargets_first() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::map(20, 20);
    let c = m.class(|c| c.is_melee = true);
    let other = m.class(|_| {});
    let u = m.add(5.5, 5.5, c);
    let target = m.add(6.5, 5.5, other);
    let g = m.goal(MockGoal {
        kind: Some(EEUnitGoalKind::kGoalLocation),
        location: Ge3DPoint { x: 6.5, y: 5.5, z: 0.0 },
        ..Default::default()
    });
    let a = m.goal(MockGoal { kind: Some(EEUnitGoalKind::kGoalAttackUnit), target, sidestep: 0, ..Default::default() });
    m.u(u).goal = g;
    m.u(u).active_goal = a;
    m.u(u).cx.velocity = 1.0;
    m.retarget = true;
    find_path(&mut m, c, UnitHandle::from_u64(u), sim_world);
    assert_eq!(m.log, ["drop_path".to_string(), format!("ignore {target}")]);
    assert_eq!(m.g(a).sidestep, 0);
}

#[test]
fn detour_and_advance_record_collision_state_on_the_same_unit() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut u = Box::new(crate::world::Unit::new(true));
    u.rts.tile_x = 2;
    u.rts.tile_y = 3;
    u.complex.collision_resolution_count = 7.;
    u.complex.has_arrived = true;
    let path = vec![Ge3DPoint { x: 2.1, y: 3., z: 0. }, Ge3DPoint { x: 4., y: 5., z: 1. }];
    let mut old = Box::<crate::units::waypoints::EeUnitsWaypoints>::default();
    for x in [4., 6., 7.] {
        old.add([x, 5., 1.], [0.; 3]);
    }
    u.waypoints = Some(old);
    let (id, unit) = world.units_mut().insert(u, true);
    RouteEdit::Detour { path, trim: true }.install(&mut UnitStep::for_tick(&mut world, unit));
    let u = world.units().get(id).unwrap();
    assert_eq!(u.waypoints.as_deref().unwrap().locations(), [[4., 5., 1.], [6., 5., 1.], [7., 5., 1.]]);
    assert_eq!(u.complex.collision_resolution_count, 0.);
    assert_eq!(u.complex.collision_state, 1);
    assert!(!u.complex.has_arrived);
    RouteEdit::Advance { blocked: true }.install(&mut UnitStep::for_tick(&mut world, unit));
    let u = world.units().get(id).unwrap();
    assert_eq!(u.waypoints.as_deref().unwrap().locations(), [[6., 5., 1.], [7., 5., 1.]]);
    assert_eq!(u.complex.collision_state, 2);
}

#[test]
fn next_waypoint_notes_a_blocked_tile() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::map(10, 10);
    let c = m.class(|_| {});
    let u = m.add(2.5, 2.5, c);
    let b = m.add(4.5, 2.5, c);
    m.u(b).passable = false;
    m.on_tile.insert((4, 2), vec![UnitHandle::from_u64(b)]);
    m.u(u).waypoints = vec![Ge3DPoint { x: 3.5, y: 2.5, z: 0.0 }, Ge3DPoint { x: 4.5, y: 2.5, z: 0.0 }];
    next_waypoint(&mut m, c, UnitHandle::from_u64(u), sim_world);
    assert_eq!(m.log, [format!("blocking {b}"), "next_waypoint".to_string()]);
    assert_eq!(m.u(u).cx.collision_state, 2);
}

#[test]
fn next_waypoint_cut_corners() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::map(10, 10);
    let c = m.class(|_| {});
    let u = m.add(2.5, 2.5, c);
    let b = m.add(2.5, 3.5, c);
    m.u(b).passable = false;
    m.on_tile.insert((2, 3), vec![UnitHandle::from_u64(b)]);
    m.u(u).waypoints = vec![Ge3DPoint { x: 3.5, y: 3.5, z: 0.0 }, Ge3DPoint { x: 3.5, y: 3.5, z: 0.0 }];
    // one corner only: not blocked
    next_waypoint(&mut m, c, UnitHandle::from_u64(u), sim_world);
    assert_eq!(m.log, ["next_waypoint"]);
    // the second corner off the map: blocked by the first corner's unit
    m.tiles.remove(&(3, 2));
    m.u(u).waypoints.push(Ge3DPoint { x: 3.5, y: 3.5, z: 0. });
    m.log.clear();
    next_waypoint(&mut m, c, UnitHandle::from_u64(u), sim_world);
    assert_eq!(m.log, [format!("blocking {b}"), "next_waypoint".to_string()]);
}

#[test]
fn has_arrived_cases() {
    let mut world = crate::World::new();
    let mut unit = crate::world::Unit::new(true);
    unit.rts.tile_x = 2;
    unit.rts.tile_y = 2;
    assert!(!base_has_arrived(&world, &unit, 0.5, 0.01));
    unit.waypoints = Some(Box::default());
    unit.waypoints.as_mut().unwrap().add([2.6, 2.6, 0.0], [2.5, 2.5, 0.0]);
    assert!(base_has_arrived(&world, &unit, 0.5, 0.01));
    assert!(!base_has_arrived(&world, &unit, 0.5, 0.3));
    unit.complex.goal_state = Some(world.goals_mut().alloc(EEUnitGoalKind::kGoalExplore, true, 0));
    assert!(base_has_arrived(&world, &unit, 0.5, 0.3));
    unit.complex.goal_state = Some(world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, true, 0));
    assert!(!base_has_arrived(&world, &unit, 0.5, 0.3));
    unit.complex.goal_state = None;
    unit.waypoints.as_mut().unwrap().add([5.0, 5.0, 0.0], [2.6, 2.6, 0.0]);
    assert!(base_has_arrived(&world, &unit, 0.5, 0.3));
    assert!(!base_has_arrived(&world, &unit, 0.5, 0.6));
    assert!(!base_has_arrived(&world, &unit, 0.5, f32::NAN));
    unit.complex.collision_state = 8;
    assert!(base_has_arrived(&world, &unit, 0.5, 9.0));
}

#[test]
fn add_waypoint_at_heights() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::map(4, 4);
    let c = m.class(|_| {});
    let u = m.add(1.5, 1.5, c);
    m.tiles.insert((1, 1), -1.0);
    add_waypoint_at(&mut m, UnitHandle::from_u64(u), 2.5, 2.5, 1.0, false, sim_world);
    add_waypoint_at(&mut m, UnitHandle::from_u64(u), 1.5, 1.5, 1.0, false, sim_world);
    add_waypoint_at(&mut m, UnitHandle::from_u64(u), 9.5, 1.5, 1.0, false, sim_world);
    add_waypoint_at(&mut m, UnitHandle::from_u64(u), 9.5, 1.5, 1.0, true, sim_world);
    assert_eq!(m.log, ["waypoint 2.5 2.5 1.5 false", "waypoint 1.5 1.5 1 false", "waypoint 9.5 1.5 3 true"]);
}

#[test]
fn path_toward_steps_at_cruise_altitude() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::map(20, 20);
    let c = m.class(|c| c.cruise_altitude = 2.0);
    let u = m.add(1.5, 1.5, c);
    let from = Ge3DPoint { x: 1.0, y: 1.0, z: 0.0 };
    let to = Ge3DPoint { x: 7.0, y: 1.0, z: 0.0 };
    path_toward(&mut m, UnitHandle::from_u64(u), from, to, false, sim_world);
    // step 2 (velocity 1 * 2 / angular 1): the line's points but the first, 0.5 + 2 above the ground
    let mut points = Vec::new();
    from.interpolate_to(to, 2.0, |p| points.push(p));
    assert!(points.len() > 1);
    let want: Vec<String> = points.iter().skip(1).map(|p| format!("waypoint {} {} 2.5 false", p.x, p.y)).collect();
    assert_eq!(m.log, want);
    m.log.clear();
    path_toward(&mut m, UnitHandle::from_u64(u), from, Ge3DPoint { x: 1.001, y: 1.0, z: 0.25 }, true, sim_world);
    assert_eq!(m.log, ["waypoint 1.001 1 0.75 true"]);
}

#[test]
fn stationary_sea_path_checks_depth_and_finishes_against_the_post_request_waypoints() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.));
    map.rts.size = 1;
    map.reserve_tiles(1);
    map.reset_grid(1);
    let (idx, _) = map.take_next_tile(0.).unwrap();
    map.set_grid_slot(0, 0, Some(idx));
    map.tile_mut(0, 0).unwrap().set_terrain_type(10);
    map.tile_mut(0, 0).unwrap().set_ai_value(1);
    world.install_map(map);
    let id = crate::ids::ClassId::new(1);
    let mut fields = crate::world::UnitClass::new();
    fields.fields.domains = Domains::SEA;
    fields.fields.water_kind = 2;
    let class = world.unit_classes_mut().insert(id, fields);
    let mut u = Box::new(crate::world::Unit::new(true));
    u.rts.object_kind.value = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    u.rts.tile = Some(crate::ids::TilePos::new(0, 0));
    u.unit.unit_class = Some(id);
    u.complex.water_state = 7;
    u.complex.current_physics_action = 12;
    let (key, unit) = world.units_mut().insert(u, false);
    assert!(UnitStep::for_tick(&mut world, unit).path_start_location(None).is_none());
    assert_eq!(world.units().get(key).unwrap().complex.water_state, 7);
    assert!(UnitStep::for_tick(&mut world, unit).path_start_location(Some(class)).is_none());
    assert_eq!(world.units().get(key).unwrap().complex.water_state, 2);
    let mut path = crate::units::waypoints::EeUnitsWaypoints::default();
    path.push_back(Default::default());
    world.units_mut().get_mut(key).unwrap().waypoints = Some(Box::new(path));
    UnitStep::for_tick(&mut world, unit).finish_goal_route();
    assert_eq!(world.units().get(key).unwrap().complex.current_physics_action, 12);
    world.units_mut().get_mut(key).unwrap().waypoints = None;
    UnitStep::for_tick(&mut world, unit).finish_goal_route();
    assert_eq!(world.units().get(key).unwrap().complex.current_physics_action, 4);
}

#[test]
fn human_path_request_charges_original_goal_and_returns_source_tile_immediately() {
    use crate::units::{player_kind::EeUnitsPlayerKindTag, step::UnitStep};
    let mut world = crate::World::new();
    let owner = crate::ids::PlayerId::new(1).unwrap();
    let mut player = Box::new(crate::world::Player::new());
    player.kind.kind = EeUnitsPlayerKindTag::Human;
    world.set_player(owner, player);
    let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 0);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.player = Some(owner);
    unit.rts.tile_x = -10;
    unit.rts.tile_y = 16;
    let (_, unit) = world.units_mut().insert(unit, false);
    let (origin, _) =
        UnitStep::new(&mut world, unit, false).begin_path_request(Some(goal), &GeTransformation::default());
    assert_eq!(origin, PathOrigin::Ready((-10, 16)));
    assert_eq!(world.goals().get(goal).unwrap().path_attempts, 1);
}

#[test]
fn path_request_uses_original_goal_generation_before_avoidance() {
    use crate::units::{location::EeUnitsLocationGoal, step::UnitStep};
    use crate::world::GoalKind;
    let mut world = crate::World::new();
    let order =
        GoalKind::Location(EeUnitsLocationGoal { group_path_state: 1, auto_waypoint: true, ..Default::default() });
    let requested = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 0);
    world.goals_mut().set_kind_state(requested, order);
    let mut unit = Box::new(crate::world::Unit::new(true));
    let owner = crate::ids::PlayerId::new(1).unwrap();
    let mut player = Box::new(crate::world::Player::new());
    player.kind.kind = crate::units::player_kind::EeUnitsPlayerKindTag::Computer;
    world.set_player(owner, player);
    unit.rts.player = Some(owner);
    unit.complex.initial_contact_heading = MV_HEADING_UNSET;
    unit.complex.goal_state = Some(world.goals_mut().alloc(EEUnitGoalKind::kGoalExplore, false, 0));
    let (id, unit) = world.units_mut().insert(unit, false);
    let mut location = GeTransformation::default();
    location.m[1][1] = 1.0;
    location.m[0][3] = 2.5;
    let (origin, options) = UnitStep::new(&mut world, unit, false).begin_path_request(Some(requested), &location);
    assert_eq!(origin, PathOrigin::CheckAvoidance(crate::ids::PlayerHandle::from_u64(world.player_handle(owner))));
    assert_eq!(options, PathOptions { revs: 15, graph: false, arg8: false });
    let original = world.goals().get(requested).unwrap();
    assert_eq!(original.path_attempts, 0);
    assert!(matches!(&original.state, GoalKind::Location(l) if l.group_path_state==2));
    world.goals_mut().remove(requested);
    let replacement = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 0);
    world.goals_mut().get_mut(replacement).unwrap().b1d = true;
    world.units_mut().get_mut(id).unwrap().rts.tile_y = -9;
    let tile = UnitStep::new(&mut world, unit, false).finish_path_request(Some(requested));
    assert_eq!(tile, (0, -9));
    assert_eq!(world.goals().get(replacement).unwrap().path_attempts, 0);
    location.m[0][3] = 4.0;
    let (_, options) = UnitStep::new(&mut world, unit, false).begin_path_request(Some(requested), &location);
    assert_eq!(options, PathOptions { revs: -1, graph: true, arg8: false });
    assert_eq!(world.units().get(id).unwrap().complex.initial_contact_location.x, 2.5);
}

#[test]
fn path_to_goal_requests_or_cancels() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::map(20, 20);
    let c = m.class(|_| {});
    let u = m.add(1.5, 1.5, c);
    let g = m.goal(MockGoal {
        kind: Some(EEUnitGoalKind::kGoalLocation),
        location: Ge3DPoint { x: 1.5, y: 1.5, z: 0.0 },
        group_path_state: 1,
        ..Default::default()
    });
    m.u(u).goal = g;
    path_to_goal(&mut m, c, UnitHandle::from_u64(u), sim_world);
    assert_eq!(m.log, ["drop_path", "cancel"]);
    assert_eq!(m.u(u).cx.current_physics_action, 4);
    m.g(g).location = Ge3DPoint { x: 8.5, y: 3.5, z: 0.0 };
    m.u(u).cx.initial_contact_heading = MV_HEADING_UNSET;
    m.log.clear();
    path_to_goal(&mut m, c, UnitHandle::from_u64(u), sim_world);
    assert_eq!(m.log, ["drop_path", "contact 1.5 1.5", "request 8 3 15 true false"]);
    assert_eq!(m.u(u).cx.initial_contact_heading, 0.0);
    assert_eq!(m.g(g).group_path_state, 2);
    m.log.clear();
    m.g(g).auto_waypoint = true;
    path_to_goal(&mut m, c, UnitHandle::from_u64(u), sim_world);
    assert_eq!(m.log, ["drop_path", "request 8 3 -1 false true"]);
    m.log.clear();
    m.g(g).auto_waypoint = false;
    m.g(g).b1d = true;
    path_to_goal(&mut m, c, UnitHandle::from_u64(u), sim_world);
    assert_eq!(m.log, ["drop_path", "request 8 3 -1 false true"]);
    m.log.clear();
    m.g(g).kind = Some(EEUnitGoalKind::kGoalExplore);
    path_to_goal(&mut m, c, UnitHandle::from_u64(u), sim_world);
    assert_eq!(m.log, ["drop_path", "request 8 3 -1 false false"]);
}

#[test]
fn escape_samples_direction_after_the_animal_distance_observer() {
    use std::sync::{Arc, Mutex};
    let mut world = crate::World::new();
    let seat = crate::ids::PlayerId::new(0).unwrap();
    let mut player = Box::new(crate::world::Player::new());
    player.rts.player_id = 0;
    world.set_player(seat, player);
    let mut animal = Box::new(crate::world::Unit::new(true));
    animal.rts.player = Some(seat);
    let (_, unit) = world.units_mut().insert(animal, true);
    let (pursuer, enemy) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    world.restore_gameplay_seed(42);
    world.observe_draws(move |_, world| {
        world.ignore_draws();
        world.units_mut().get_mut(pursuer).unwrap().rts.tile_x = 4;
        world.restore_gameplay_seed(8000);
    });
    let session = Arc::new(crate::world::game_hooks::TestOwner(Mutex::new(world)));
    let escape = (session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|world| Escape::plan(session.as_ref(), Some(unit), Some(enemy), world))
        .unwrap();
    let mut expected = ee_base::random::RandomStream::default();
    expected.set_seed(42);
    assert_eq!(escape.distance, expected.generate_int(1, 2));
    expected.set_seed(8000);
    let direction = crate::units::uu_tiles::tile_direction(0, 0, 4, 0);
    let turn = expected.generate_int(0, 1) + 4;
    let clockwise = expected.generate_int(0, 1) != 0;
    assert_eq!(escape.direction, crate::units::uu_tiles::turn_direction(direction, turn, clockwise));
    assert_eq!(session.0.lock().unwrap().gameplay_seed(), expected.seed());
}

#[test]
fn flee_runs_or_idles() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::map(20, 20);
    let c = m.class(|_| {});
    let u = m.add(5.5, 5.5, c);
    flee(&mut m, c, UnitHandle::from_u64(u), sim_world);
    assert_eq!(m.log, ["action 5000".to_string(), format!("changed {:#x}", UnitClassHandle::opt_u64(c))]);
    let e = m.add(6.5, 5.5, c);
    m.pursuer = e;
    m.log.clear();
    flee(&mut m, c, UnitHandle::from_u64(u), sim_world);
    // distance lrintf(3 * 1.5) = 4 (half to even), direction 6 turned to 2: x 5.5 + 8 = 13.5
    assert_eq!(
        m.log,
        [
            "turn_away 6 true".to_string(),
            "flee 13.5 5.5 false".to_string(),
            "action 8000".to_string(),
            format!("changed {:#x}", UnitClassHandle::opt_u64(c))
        ]
    );
    // a computer animal (player 0) draws its distance first
    m.u(u).player_id = 0;
    m.log.clear();
    flee(&mut m, c, UnitHandle::from_u64(u), sim_world);
    assert_eq!(m.log[0], "random");
}

#[test]
fn flee_attacker_releases_the_attacker() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::map(20, 20);
    let c = m.class(|_| {});
    let u = m.add(5.5, 5.5, c);
    let e = m.add(6.5, 5.5, c);
    m.u(u).last_attacker = e;
    // every spot a wall: idle
    for x in 0..20 {
        m.walls.push([x, 5]);
    }
    flee_attacker(&mut m, c, UnitHandle::from_u64(u), sim_world);
    assert_eq!(m.log.last().map(String::as_str), Some("clear_last_attacker"));
    assert!(has(&m, "action 5000"));
    assert_eq!(m.u(u).last_attacker, 0);
}

#[test]
fn retarget_reads_the_live_path_goal_after_release() {
    let mut world = crate::World::new();
    let path = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, true, 0);
    let attack = world.goals_mut().alloc(EEUnitGoalKind::kGoalAttackUnit, false, 0);
    assert_eq!(retarget_candidate(&world, Some(attack), Some(path)), None);
    world.goals_mut().get_mut(path).unwrap().b1c = false;
    assert_eq!(retarget_candidate(&world, Some(attack), Some(path)), Some(None));
}

#[test]
fn route_keeps_dispatch_domains_separate_from_unit_domains() {
    let mut path = crate::units::waypoints::EeUnitsWaypoints::default();
    path.add([0., 0., 1.], [0.; 3]);
    path.add([0., 0., 6.], [0.; 3]);
    path.add([0., 0., 8.], [0.; 3]);
    let route = Route { path: Some(&path), origin: [0.; 3], domains: Domains::AIR, unit_domains: Domains::SEA };
    assert_eq!(route.bounded_index(3), 1);
    assert!(route.land_step().is_none());
    assert!(route.start().1.is_some());
    path.pop_back();
    let route = Route { path: Some(&path), origin: [0.; 3], domains: Domains::LAND, unit_domains: Domains::SEA };
    assert_eq!(route.land_step().unwrap().z, 6.);
    assert!(route.start().1.is_none());
}

#[test]
fn fleeing_preserves_only_the_original_explore_generation() {
    use crate::units::goal_obj::GoalMutation;
    let mut world = crate::World::new();
    world.goals_mut().enable_fixture_orders();
    let explore = world.goals_mut().alloc(EEUnitGoalKind::kGoalExplore, true, 0);
    let flee = || FleeGoal { previous: Some(explore), to: [5., 6.] };
    let (location, keep) = flee().prepare_in(&mut world);
    assert!(keep);
    let crate::world::GoalKind::Location(record) = &world.goals().get(location).unwrap().state else {
        panic!("expected flee location");
    };
    assert_eq!(record.location, [5., 6., 0.]);
    assert!(record.forced_move && !record.group_movement);
    world.goals_mut().remove(explore).unwrap();
    let replacement = world.goals_mut().alloc(EEUnitGoalKind::kGoalExplore, true, 0);
    assert_ne!(explore, replacement);
    assert!(!flee().prepare_in(&mut world).1);
}

#[test]
fn starting_a_route_does_not_reset_an_unrelated_goal() {
    let mut world = crate::World::new();
    let explore = world.goals_mut().alloc(EEUnitGoalKind::kGoalExplore, true, 0);
    let step = crate::units::step::UnitStep::for_tick(&mut world, None::<UnitHandle>);
    let (count, first) = step.begin_route(None, Some(explore));
    assert_eq!(count, 0);
    assert!(first.is_none());
    assert!(matches!(&world.goals().get(explore).unwrap().state, crate::world::GoalKind::Empty));
}

#[test]
fn a_waypoint_uses_the_installed_tile_before_publication() {
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.));
    map.rts.size = 2;
    map.reserve_tiles(1);
    map.reset_grid(4);
    let (id, _) = map.take_next_tile(-1.5).unwrap();
    map.set_grid_slot(1, 1, Some(id));
    world.install_map(map);
    assert_eq!(waypoint_height_in(&world, Ge3DPoint::new(1.25, 1.9, 4.), true), Some(-1.5));
    assert_eq!(waypoint_height_in(&world, Ge3DPoint::new(-0.1, 1., 4.), false), None);
}

#[test]
fn bounded_path_prefers_water_to_space_when_both_domains_are_set() {
    assert_eq!(bounded_kind(Domains::SEA | Domains::SPACE), 2);
    assert_eq!(bounded_kind(Domains::SPACE), 16);
    assert_eq!(bounded_kind(Domains::LAND), 1);
}

#[test]
fn repeated_detour_waits_for_blocker_release_before_stopping() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut add = || world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let (source, unit) = add();
    let (blocker, handle) = add();
    let cx = &mut world.units_mut().get_mut(source).unwrap().complex;
    cx.blocking_unit = Some(blocker);
    cx.velocity = 4.;
    assert!(matches!(UnitStep::for_tick(&mut world, unit).failed_detour(None, None), Ok(None)));
    let (drain, last) = UnitStep::for_tick(&mut world, unit).failed_detour(None, None).unwrap_err();
    assert_eq!(last.unit, Some(handle));
    let cx = &mut world.units_mut().get_mut(source).unwrap().complex;
    assert_eq!(cx.blocking_unit, Some(blocker));
    assert_eq!(cx.velocity, 4.);
    cx.collision_state = 0;
    cx.collision_resolution_count = 9.;
    assert!(matches!(UnitStep::for_tick(&mut world, unit).failed_detour(None, Some(drain)), Ok(Some(MV_ACTION_IDLE))));
    let cx = &world.units().get(source).unwrap().complex;
    assert_eq!(cx.blocking_unit, None);
    assert_eq!(cx.velocity, 0.);
    assert_eq!(cx.collision_resolution_count, 0.);
    assert_eq!(cx.current_physics_action, 6);
}

#[test]
fn routing_retry_on_the_same_tile_remembers_failed_exits_until_the_unit_moves() {
    let mut cx = EeUnitsComplexUnitFields::default();
    let retry = |cx: &mut EeUnitsComplexUnitFields, tile| {
        let motion = Motion { cx, tile, velocity_floor: 0. };
        assert!(!motion.begin_detour([26, 61]));
    };
    retry(&mut cx, [28, 62]);
    cx.collision_state = 1;
    cx.bounded_path_tiles.extend([[27, 61], [28, 62], [26, 61]].map(bounded_tile));
    retry(&mut cx, [28, 62]);
    let blocked: Vec<_> = cx.bounded_path_tiles.iter().map(|p| [p.x, p.y]).collect();
    assert_eq!(blocked, [[27, 61]]);
    cx.bounded_path_tiles.push(bounded_tile([28, 63]));
    retry(&mut cx, [28, 62]);
    assert_eq!(cx.bounded_path_tiles.len(), 2);
    retry(&mut cx, [29, 63]);
    assert!(cx.bounded_path_tiles.is_empty());
    cx.bounded_path_tiles.push(bounded_tile([28, 63]));
    cx.collision_state = 0;
    retry(&mut cx, [29, 63]);
    assert!(cx.bounded_path_tiles.is_empty());
}

#[test]
fn routing_final_approach_uses_only_open_sides_of_the_last_step() {
    let from = [60, 25];
    let to = [61, 25];
    assert_eq!(final_approach(from, to, |_| true), Some([[60, 26], [61, 26]]));
    for blocked in [[60, 26], [61, 26]] {
        assert_eq!(final_approach(from, to, |pt| pt != blocked), Some([[60, 24], [61, 24]]));
    }
    assert_eq!(final_approach(from, to, |pt| pt[0] != 61), None);
    for target in [from, [61, 26], [62, 25]] {
        assert_eq!(final_approach(from, target, |_| panic!("not a single cardinal step")), None);
    }
    assert_eq!(final_approach(from, [60, 24], |_| true), Some([[61, 25], [61, 24]]));
}

#[test]
fn routing_retry_does_not_reinstall_a_blocked_last_step_or_override_combat() {
    use crate::units::location::EeUnitsLocationGoal;
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.rts.size = 10;
    map.rts.l195610 = 10;
    map.reserve_tiles(100);
    map.reset_grid(100);
    for x in 0..10 {
        for y in 0..10 {
            let (slot, _) = map.take_next_tile(0.).unwrap();
            map.set_grid_slot(x, y, Some(slot));
            map.tile_mut(x as i64, y as i64).unwrap().set_terrain_type(0);
        }
    }
    world.install_map(map);
    let class = crate::ids::ClassId::new(2);
    let mut c = crate::world::UnitClass::new();
    c.fields.domains = Domains::LAND;
    c.fields.terrain_types[0] = true;
    world.unit_classes_mut().insert(class, c);
    let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 0);
    world.goals_mut().set_kind_state(
        goal,
        crate::world::GoalKind::Location(EeUnitsLocationGoal { location: [6.8, 4.5, 0.], ..Default::default() }),
    );
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.object_kind.value = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    unit.unit.unit_class = Some(class);
    unit.rts.tile_x = 5;
    unit.rts.tile_y = 4;
    unit.complex.goal_state = Some(goal);
    unit.complex.collision_state = 1;
    let (id, handle) = world.units_mut().insert(unit, false);
    let original = vec![Ge3DPoint::new(5.5, 4.5, 0.), Ge3DPoint::new(6.8, 4.5, 0.)];
    let mut path = original.clone();
    assert!(retry_final_leg(&world, Some(handle), &mut path));
    assert_eq!(path.len(), 4);
    assert_eq!(path[3].x, 6.8);
    for y in [3, 5] {
        world.map_mut().unwrap().tile_mut(6, y).unwrap().set_terrain_type(1);
    }
    path = original;
    assert!(!retry_final_leg(&world, Some(handle), &mut path));
    let attack = world.goals_mut().alloc(EEUnitGoalKind::kGoalAttackUnit, false, 0);
    world.units_mut().get_mut(id).unwrap().complex.goal_state = Some(attack);
    assert!(retry_final_leg(&world, Some(handle), &mut path));
    assert_eq!(path.len(), 2);
}

#[test]
fn ship_detours_leave_cardinal_exits_open_but_respect_the_blocker() {
    for domain in [Domains::SEA, Domains::SPACE] {
        let mut m = Mock::map(10, 10);
        let c = m.class(|c| c.domains = domain);
        let u = m.add(2.5, 2.5, c);
        let blocker = m.add(3.5, 2.5, c);
        m.u(u).blocking = blocker;
        let g = m.goal(MockGoal {
            kind: Some(EEUnitGoalKind::kGoalLocation),
            location: Ge3DPoint { x: 3.5, y: 3.5, z: 0. },
            ..Default::default()
        });
        m.u(u).goal = g;
        m.path = vec![Ge3DPoint::new(2.5, 2.5, 0.), Ge3DPoint::new(2.5, 3.5, 0.), Ge3DPoint::new(3.5, 3.5, 0.)];
        find_path(&mut m, c, UnitHandle::from_u64(u), &mut crate::World::new());
        let excluded: Vec<_> = m.u(u).cx.bounded_path_tiles.iter().map(|p| [p.x, p.y]).collect();
        assert!(excluded.contains(&[3, 2]));
        assert!(!excluded.contains(&[2, 3]), "{excluded:?}");
        assert_eq!(m.u(u).cx.collision_state, 1);
    }
}

#[test]
fn land_rejoins_beyond_a_blocked_step_when_the_distant_join_fails() {
    let mut m = Mock::map(14, 6);
    let c = m.class(|c| c.domains = Domains::LAND);
    let u = m.add(11.5, 2.5, c);
    let point = |x: i32, y: i32| Ge3DPoint::new(x as f32 + 0.5, y as f32 + 0.5, 0.);
    m.u(u).waypoints = (1..=10).rev().map(|x| point(x, 2)).collect();
    m.unreachable_join = Some([3, 2]);
    m.path = vec![point(11, 2), point(11, 3), point(10, 3), point(9, 3), point(9, 2)];
    find_path(&mut m, c, UnitHandle::from_u64(u), &mut crate::World::new());
    assert!(has(&m, "find 1 3 2"));
    assert!(has(&m, "find 1 9 2"));
    let path: Vec<_> = m.u(u).waypoints.iter().copied().map(floor_tile).collect();
    assert_eq!(&path[..4], &[[11, 3], [10, 3], [9, 3], [9, 2]]);
    assert_eq!(&path[4..], &(1..9).rev().map(|x| [x, 2]).collect::<Vec<_>>());
}

#[test]
fn fleet_retries_a_closer_join_before_a_second_failure_ends_the_order() {
    for domain in [Domains::SEA, Domains::SPACE] {
        let mut m = Mock::map(14, 6);
        let c = m.class(|c| c.domains = domain);
        let u = m.add(11.5, 2.5, c);
        let point = |x: i32, y: i32| Ge3DPoint::new(x as f32 + 0.5, y as f32 + 0.5, 0.);
        m.u(u).waypoints = (1..=10).rev().map(|x| point(x, 2)).collect();
        m.u(u).cx.collision_state = 2;
        // Ships first try the waypoint six tiles out.
        m.unreachable_join = Some([5, 2]);
        m.path = vec![point(11, 2), point(11, 3), point(10, 3), point(9, 3), point(9, 2)];
        find_path(&mut m, c, UnitHandle::from_u64(u), &mut crate::World::new());
        assert_eq!(m.log.iter().filter(|e| e.starts_with("find ")).count(), 2);
        let path: Vec<_> = m.u(u).waypoints.iter().copied().map(floor_tile).collect();
        assert_eq!(&path[..4], &[[11, 3], [10, 3], [9, 3], [9, 2]]);
        assert_eq!(&path[4..], &(1..9).rev().map(|x| [x, 2]).collect::<Vec<_>>());
    }
}

#[test]
fn failed_local_rejoin_leaves_the_original_route_for_collision_recovery() {
    for domain in [Domains::LAND, Domains::SEA, Domains::SPACE] {
        let mut m = Mock::map(14, 6);
        let c = m.class(|c| c.domains = domain);
        let u = m.add(11.5, 2.5, c);
        m.u(u).waypoints = (1..=10).rev().map(|x| Ge3DPoint::new(x as f32 + 0.5, 2.5, 0.)).collect();
        find_path(&mut m, c, UnitHandle::from_u64(u), &mut crate::World::new());
        let searches = m.log.iter().filter(|line| line.starts_with("find ")).count();
        assert_eq!(searches, if domain == Domains::LAND { 2 } else { 1 });
        assert_eq!(m.u(u).cx.collision_state, 2);
        assert_eq!(m.u(u).waypoints.len(), 10);
        assert!(!has(&m, "merge"));
    }
}

#[test]
fn only_failed_multistep_land_routes_get_a_wider_detour_search() {
    let normal = detour_limit(Domains::LAND, 0, 5);
    for legs in [3, 4, 5] {
        assert!(detour_limit(Domains::LAND, 2, legs) > normal);
        assert_eq!(detour_limit(Domains::LAND, 1, legs), normal);
        for domain in [Domains::SEA, Domains::SPACE, Domains::AIR] {
            assert_eq!(detour_limit(domain, 2, legs), normal);
        }
    }
    for legs in [0, 1] {
        assert_eq!(detour_limit(Domains::LAND, 2, legs), normal);
    }
}
