//! Complex-unit diagnostics. Snapshot the fixed fields together and release the
//! world before each goal callback. Callbacks can change the live queue.

#[cfg(test)]
use crate::ids::ClassId;
use crate::ids::{AreaEffectHandle, GoalId, UnitHandle};
use crate::unit_ids::EEUnitActionID;
#[cfg(test)]
use crate::units::goals;
use crate::units::{goal_obj, rust_goal::GoalAction, script, unit_queries::UnitQueries};
use crate::world::unit_fields::EeUnitsTilePoint;

/// Snapshot the fixed fields of the dump from the same world as its two text sections.
fn dump_fill(w: &crate::World, record: &crate::world::Unit) -> crate::units::unit_bulk::EeUnitsComplexDumpIn {
    let c = &record.complex;
    let a = c.angular_velocity;
    let point = c.projectile_start;
    crate::units::unit_bulk::EeUnitsComplexDumpIn {
        player_id: record.rts.player.and_then(|id| w.player(id)).map_or(0, |p| p.raw_id()),
        tile_x: record.rts.tile_or_far()[0],
        tile_y: record.rts.tile_or_far()[1],
        angular_velocity: [a.yaw, a.pitch, a.roll],
        build_queue: c.build_queue.len(),
        citizen_build_queue: c.citizen_build_queue.len(),
        collision_tile: [c.collision_tile.x, c.collision_tile.y],
        frame: record.physical_model.frame as i32,
        projectile_start: [point.x, point.y, point.z],
        location: record.physical_model.location.m,
    }
}

/// One printable unit in the world's x-sorted chain. Formatting can invoke
/// simulation callbacks, so the next link is only read after formatting.
pub struct UnitDump {
    id: crate::ids::UnitId,
    unit: Option<UnitHandle>,
    parts: [String; 2],
    goal: Option<GoalId>,
    action: EEUnitActionID,
    group_action: Option<EEUnitActionID>,
    affecting: Vec<AreaEffectHandle>,
    generated: Vec<AreaEffectHandle>,
}

fn action_name(action: EEUnitActionID) -> String {
    let name = script::action_name(action);
    String::from_utf8_lossy(name.strip_suffix(b"\0").unwrap_or(name)).into_owned()
}

fn write_location(
    owner: &dyn crate::world::game_hooks::GameWorld,
    text: &mut String,
    call: goal_obj::GoalCall,
    point: &mut [f32; 3],
    sim_world: &mut crate::World,
) {
    *point = call.point_for_owner(owner, *point, sim_world);
    for (axis, v) in ['x', 'y', 'z'].into_iter().zip(*point) {
        if v.is_finite() {
            text.push_str(&format!("OUT OF SYNCH DUMP:  Goal Location ({axis}): {:6.6}\n", f64::from(v)));
        }
    }
}

/// The queue length is fixed on entry, while each goal is resolved again
/// after the previous formatter. Empty queues need no callback boundary.
#[derive(Default)]
struct QueueCursor {
    queue: usize,
    index: usize,
    length: Option<usize>,
    phase: GoalPhase,
}

#[derive(Default)]
enum GoalPhase {
    #[default]
    FirstDetail,
    Location,
    SecondDetail,
    Waypoints,
}

enum GoalLine {
    Detail(Option<GoalId>),
    Location(goal_obj::GoalCall),
}

impl QueueCursor {
    fn next(
        &mut self,
        target: super::unit_queries::Target<'_>,
        goal: Option<GoalId>,
        text: &mut String,
        tail: &str,
    ) -> Option<GoalLine> {
        while !matches!(self.phase, GoalPhase::Waypoints) {
            let length = if let Some(len) = self.length {
                len
            } else {
                let Some(u) = target.unit().filter(|u| self.queue < u.goal_queue_count()) else {
                    self.phase = GoalPhase::Waypoints;
                    if let Some(goal) = goal {
                        let kind = goal_obj::goal_kind_at_in(target.world, goal);
                        text.push_str(&format!(
                            "OUT OF SYNCH DUMP:  Current Goal:\t{:6}\n",
                            kind.map_or(0, |kind| kind as i32)
                        ));
                        return Some(GoalLine::Location(target.current_goal().prepare(GoalAction::Location)));
                    }
                    break;
                };
                let len = u.owned_goal_queue(self.queue).map_or(0, |q| q.len());
                text.push_str(&format!(
                    "OUT OF SYNCH DUMP:  ************** GOAL Queue({:6}) Number Of Goals({:6}) *************\n",
                    self.queue as i32, len
                ));
                self.length = Some(len);
                len
            };
            if self.index == length {
                self.queue += 1;
                self.index = 0;
                self.length = None;
                continue;
            }
            // A formatter or the location handler can replace this exact
            // entry. Keep the index fixed and re-resolve it on each return.
            let raw = target.unit().and_then(|u| u.owned_goal_queue(self.queue)?.goal(self.index)).unwrap_or(None);
            return Some(match self.phase {
                GoalPhase::FirstDetail => {
                    let kind = goal_obj::goal_kind_at_in(target.world, raw);
                    text.push_str(&format!(
                        "OUT OF SYNCH DUMP:  Goal Number({:6}) Has a type of:\t{:6}\n",
                        self.index as i32,
                        kind.map_or(0, |kind| kind as i32)
                    ));
                    self.phase = GoalPhase::Location;
                    GoalLine::Detail(raw)
                }
                GoalPhase::Location => {
                    self.phase = GoalPhase::SecondDetail;
                    let goal = goal_obj::GoalLink::read(target.world, raw);
                    GoalLine::Location(goal.prepare(GoalAction::Location))
                }
                GoalPhase::SecondDetail => {
                    if let Some(auto) = goal_obj::GoalOrder::read_in(target.world.goals(), raw).auto_waypoint() {
                        text.push_str(if auto {
                            "OUT OF SYNCH DUMP:  Location Goal Is An AutoWaypoint\n"
                        } else {
                            "OUT OF SYNCH DUMP:  Location Goal Is Not An AutoWaypoint\n"
                        });
                    }
                    self.phase = GoalPhase::FirstDetail;
                    self.index += 1;
                    GoalLine::Detail(raw)
                }
                GoalPhase::Waypoints => unreachable!(),
            });
        }
        // With no current goal we still hold the last queue read. Otherwise
        // this runs on resumption after the location callback.
        text.push_str(tail);
        let path = target.unit().and_then(|u| u.waypoints.as_ref());
        let len = path.map_or(0, |wp| wp.len());
        text.push_str(&format!("OUT OF SYNCH DUMP:  Waypoint Size:{len}\n"));
        if let Some(wp) = path {
            for i in 0..len {
                let [x, y, z] = wp.get(i).unwrap().location;
                text.push_str(&format!(
                    "OUT OF SYNCH DUMP:  Waypoint[{}]: X:{:.6}, Y:{:.6}, Z:{:.6}\n",
                    i as i32,
                    f64::from(x),
                    f64::from(y),
                    f64::from(z)
                ));
            }
        }
        None
    }
}

impl UnitDump {
    pub fn first(world: &crate::World, start: &crate::world::Unit) -> Option<Self> {
        Self::snapshot(world, start).or_else(|| Self::following(world, start))
    }

    pub fn following(world: &crate::World, previous: &crate::world::Unit) -> Option<Self> {
        let mut next = previous.tile_node?.next;
        loop {
            let record = world.units().get_by_handle(next)?;
            if let Some(report) = Self::snapshot(world, record) {
                return Some(report);
            }
            next = record.tile_node?.next;
        }
    }

    pub fn id(&self) -> crate::ids::UnitId {
        self.id
    }

    fn snapshot(w: &crate::World, record: &crate::world::Unit) -> Option<Self> {
        if !record.rts.object_kind.is_complex() {
            return None;
        }
        let class = w.class(record.unit.unit_class?)?;
        let stats = w.upgrade(record.unit.stats?)?;
        let input = dump_fill(w, record);
        let parts = std::array::from_fn(|part| {
            crate::units::unit_bulk::dump(
                part as u32,
                &record.rts,
                &record.unit,
                &record.complex,
                &class.fields,
                &stats.fields,
                &input,
            )
        });
        let unit = record.key();
        let id = w.units().id_of_handle(unit)?;
        Some(Self {
            id,
            unit,
            parts,
            goal: record.complex.goal_state,
            action: crate::world::UnitView::from_world_id(w, id)
                .map_or(EEUnitActionID::kActionInvalid, |u| u.command_type()),
            group_action: record
                .complex
                .active_group
                .map(|group| w.groups().get(group).map(|g| g.fields.action).unwrap_or_default()),
            affecting: record.complex.affecting_area_effects.items().to_vec(),
            generated: record.complex.area_effects.items().to_vec(),
        })
    }
    /// Call after releasing the world borrow that produced this snapshot, resolving live queues in `owner`.
    pub fn render_in(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        format_goal: impl Fn(Option<GoalId>, &mut crate::World) -> String,
        sim_world: &mut crate::World,
    ) -> String {
        let unit = self.unit;
        let [mut text, tail] = self.parts;
        let action = self.action;
        text.push_str(&format!("OUT OF SYNCH DUMP:  Action:             {}({})\n", action_name(action), action as i32));
        if let Some(action) = self.group_action {
            text.push_str(&format!(
                "OUT OF SYNCH DUMP:  This unit has an active group with an action of {}\n",
                action as i32
            ));
        } else {
            text.push_str("OUT OF SYNCH DUMP:  This unit has no active group\n");
        }
        text.push_str("OUT OF SYNCH DUMP:  **************    GOALS        *************\n");
        let mut point = [0.; 3];
        let mut cursor = QueueCursor::default();
        let query = UnitQueries { unit, class: None };
        while let Some(line) = query.inspect_target_for(owner, |target| {
            let world = target.world;
            let line = cursor.next(target, self.goal, &mut text, &tail);
            // No callbacks follow the final waypoint. Resolve the saved effect
            // handles against that same post-formatter world, in list order.
            if line.is_none() {
                text.push_str(
                    "OUT OF SYNCH DUMP:  **************************** Unit Area Effects ********************\n\n",
                );
                for (items, heading) in [
                    (&self.affecting, "OUT OF SYNCH DUMP:  **************************** Unit Area Effects Affected By ********************\n"),
                    (&self.generated, "\nOUT OF SYNCH DUMP:  **************************** Unit Area Effects Generated ********************\n"),
                ] {
                    if !items.is_empty() {
                        text.push_str(heading);
                        for &item in items {
                            text.push_str(&world.area_effects.dump_in(world, item));
                        }
                    }
                }
            }
            line
        }, sim_world) {
            match line {
                GoalLine::Detail(raw) => text.push_str(&format_goal(raw, sim_world)),
                GoalLine::Location(call) => write_location(owner, &mut text, call, &mut point, sim_world),
            }
        }
        text
    }
}

/// `Describe(text)`'s own text after the base unit's: the action (`"act %s:"`, with a command), the collision state
/// (`"coll %d"`) and tile (`" / tile(%ld,%ld)"`, when colliding), `":"` and the velocity (`"vel %.4f:"`).
pub fn describe_text(action: Option<&str>, collision: u16, tile: EeUnitsTilePoint, velocity: f32) -> String {
    let mut s = action.map_or(String::new(), |a| format!("act {a}:"));
    s.push_str(&format!("coll {collision}"));
    if collision != 0 {
        s.push_str(&format!(" / tile({},{})", tile.x, tile.y));
    }
    s.push_str(&format!(":vel {:.4}:", f64::from(velocity)));
    s
}

/// Owned fields of `EEComplexUnit::Describe(text)`. Read these alongside the
/// caller's unit diagnostics, then release the world before formatting the goal.
pub struct Description {
    base: crate::units::eu_describe::DescribeFields,
    action: Option<EEUnitActionID>,
    tile: EeUnitsTilePoint,
    collision_state: u16,
    velocity: f32,
    goal: Option<GoalId>,
}

impl Description {
    pub fn read(world: &crate::World, unit: crate::ids::UnitId) -> Option<Self> {
        let record = world.units().get(unit)?;
        let cx = &record.complex;
        Some(Self {
            base: crate::units::eu_describe::DescribeFields::read(world, record, false),
            action: cx.command.map(|_| {
                crate::world::UnitView::from_world_id(world, unit)
                    .map_or(EEUnitActionID::kActionInvalid, |u| u.command_type())
            }),
            tile: cx.collision_tile,
            collision_state: cx.collision_state,
            velocity: cx.velocity,
            goal: cx.goal_state,
        })
    }

    fn lines(&self) -> [String; 2] {
        let action = self.action.map(action_name);
        [
            crate::units::eu_describe::describe_text(&self.base),
            describe_text(action.as_deref(), self.collision_state, self.tile, self.velocity),
        ]
    }

    /// Collect the goal's line separately, keeping the destination outside the simulation.
    pub fn append_to(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        text: &mut String,
        sim_world: &mut crate::World,
    ) {
        for line in self.lines() {
            text.push_str(&line);
        }
        if let Some(goal) = self.goal {
            text.push_str(&crate::units::goal_obj::debug_line(owner, goal, sim_world));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_ids::ResourceType;
    use crate::unit_ids::EEUnitGoalKind;

    #[test]
    fn diagnostic_queue_length_survives_an_entry_removed_by_a_formatter() {
        let mut world = crate::World::new();
        let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, true, 0);
        let mut actor = Box::new(crate::world::Unit::new(true));
        actor
            .push_owned_goal_queue(Box::new(goals::EeUnitsGoalQueue { goals: vec![Some(goal)], ..Default::default() }));
        let (id, unit) = world.units_mut().insert(actor, false);
        let mut text = String::new();
        let mut cursor = QueueCursor::default();
        let query = UnitQueries { unit, class: None };
        assert!(
            matches!(cursor.next(query.resolve(&world),None,&mut text,""),Some(GoalLine::Detail(raw)) if raw==Some(goal))
        );
        world.units_mut().get_mut(id).unwrap().owned_goal_queue_mut(0).unwrap().goals.clear();
        assert!(matches!(cursor.next(query.resolve(&world), None, &mut text, ""), Some(GoalLine::Location(_))));
        assert!(matches!(cursor.next(query.resolve(&world), None, &mut text, ""), Some(GoalLine::Detail(None))));
        assert!(cursor.next(query.resolve(&world), None, &mut text, "tail").is_none());
        assert_eq!(text.matches("Goal Number").count(), 1);
        assert!(text.contains("tailOUT OF SYNCH DUMP:  Waypoint Size:0"));
    }

    #[test]
    fn the_dump_reloads_goals_after_reentrant_callbacks_and_writes_them_twice() {
        use crate::world::game_hooks::GameWorld;
        let owner: &dyn GameWorld = &crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new()));
        let (id, unit, a, b, effect) = owner.update(|w| {
            let a = w.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, true, 0);
            let b = w.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, true, 0);
            w.goals_mut().set_kind_state(
                b,
                crate::world::GoalKind::Location(crate::units::location::EeUnitsLocationGoal {
                    auto_waypoint: true,
                    ..Default::default()
                }),
            );
            let mut u = Box::new(crate::world::Unit::new(true));
            u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
            u.push_owned_goal_queue(Box::new(goals::EeUnitsGoalQueue {
                goals: vec![Some(a), Some(a)],
                ..Default::default()
            }));
            u.push_owned_goal_queue(Box::default());
            let (id, unit) = w.units_mut().insert(u, false);
            let effect = w.area_effects.effects.insert(crate::world::heads::AreaEffectHead {
                template: None,
                count: crate::tech::area_effect::EeAreaEffectCount { reference_count: 1 },
                fields: crate::tech::area_effect::EeAreaEffectFields { unit: Some(unit), ..Default::default() },
            });
            (id, unit, a, b, effect)
        });
        let report = UnitDump {
            id,
            unit: Some(unit),
            parts: ["first section\n".into(), "second section\n".into()],
            action: EEUnitActionID::kActionInvalid,
            group_action: Some(EEUnitActionID::kActionIdle),
            goal: None,
            affecting: vec![effect],
            generated: Vec::new(),
        };
        let calls = std::cell::RefCell::new(Vec::new());
        let text = owner.update(|sim_world| {
            report.render_in(
                owner,
                |goal, _sim_world| {
                    calls.borrow_mut().push(goal.unwrap());
                    if calls.borrow().len() == 1 {
                        {
                            let w = &mut *_sim_world;
                            w.units_mut().get_mut(id).unwrap().owned_goal_queue_mut(0).unwrap().goals[0] = Some(b)
                        }
                    } else if calls.borrow().len() == 4 {
                        {
                            let world = &mut *_sim_world;
                            let mut path = crate::units::waypoints::EeUnitsWaypoints::default();
                            path.push_back(crate::units::waypoints::EeUnitsWaypoint {
                                location: [1., 2., 3.],
                                ..Default::default()
                            });
                            let u = world.units_mut().get_mut(id).unwrap();
                            u.waypoints = Some(Box::new(path));
                            u.rts.unit_id = 0x1234;
                        }
                    }
                    "detail\n".to_owned()
                },
                sim_world,
            )
        });
        assert_eq!(calls.into_inner(), [a, b, a, a]);
        assert!(text.starts_with("first section\n"));
        // The empty second queue still prints its header after the final detail.
        assert!(text.contains(concat!(
            "detail\n",
            "OUT OF SYNCH DUMP:  ************** GOAL Queue(     1) Number Of Goals(     0) *************\n",
            "second section\nOUT OF SYNCH DUMP:  Waypoint Size:1\n",
            "OUT OF SYNCH DUMP:  Waypoint[0]: X:1.000000, Y:2.000000, Z:3.000000\n"
        )));
        assert_eq!(text.matches("Goal Location (x)").count(), 2);
        assert_eq!(text.matches("Goal Location (z)").count(), 2);
        assert_eq!(text.matches("Location Goal Is An AutoWaypoint").count(), 1);
        assert_eq!(text.matches("Location Goal Is Not An AutoWaypoint").count(), 1);
        assert_eq!(text.matches("This unit has an active group with an action of 5000").count(), 1);
        assert!(text.contains("Area Effect Owning Unit ID #00001234"));
        assert!(!text.contains("Unit Area Effects Generated"));
    }

    #[test]
    fn snapshot_reads_action_and_class_data_from_the_same_world() {
        let mut w = crate::World::new();
        let group = w.groups_mut().alloc(Default::default());
        w.groups_mut().get_mut(group).unwrap().fields.action = EEUnitActionID::kActionCircle;
        let class = crate::ids::ClassId::new(2);
        let mut item = crate::world::UnitClass::new();
        item.fields.unit_type = ClassId::new(42);
        w.unit_classes_mut().insert(class, item);
        let mut stats = crate::world::UnitClassUpgrade::new(None);
        stats.fields.max_hit_points = 75;
        let upgrade = w.register_upgrade(stats);
        let mut record = Box::new(crate::world::Unit::new(true));
        record.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        record.unit.unit_class = Some(class);
        record.unit.stats = Some(upgrade);
        record.complex.active_group = Some(group);
        let (id, unit) = w.units_mut().insert(record, false);
        let base = crate::units::eu_describe::DescribeFields::read(&w, w.units().get(id).unwrap(), false);
        assert_eq!((base.unit_type, base.max_hit_points), (ClassId::new(42), 75));
        let mut simple = Box::new(crate::world::Unit::new(false));
        simple.tile_node = Some(crate::world::unit::RtsUnitLink { next: Some(unit), prev: None });
        let (first, _) = w.units_mut().insert(simple, false);
        let report = UnitDump::first(&w, w.units().get(first).unwrap()).unwrap();
        assert_eq!(report.id(), id);
        assert!(UnitDump::following(&w, w.units().get(id).unwrap()).is_none());
        // A callback can change the chain while the report is being rendered.
        w.units_mut().get_mut(first).unwrap().tile_node = None;
        assert!(UnitDump::following(&w, w.units().get(first).unwrap()).is_none());
        w.groups_mut().remove(group);
        assert_eq!(report.group_action, Some(EEUnitActionID::kActionCircle));
        assert_eq!(report.action, EEUnitActionID::kActionInvalid);
    }

    #[test]
    fn description_outlives_the_unit_and_keeps_the_original_goal_generation() {
        let mut world = crate::World::new();
        let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalGather, false, 0);
        let mut record = Box::new(crate::world::Unit::new(true));
        record.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        record.rts.unit_id = 0x0200_000b;
        record.rts.tile_xy = Some([3, -1]);
        record.unit.resource_type = ResourceType::ANY;
        record.unit.resource_amount = 4;
        record.unit.hit_points = 12;
        record.complex.goal_state = Some(goal);
        record.complex.collision_state = 2;
        record.complex.collision_tile.x = 7;
        record.complex.collision_tile.y = -6;
        record.complex.velocity = -0.25;
        let (id, _) = world.units_mut().insert(record, true);
        let description = Description::read(&world, id).unwrap();
        world.units_mut().remove(id);
        world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        world.goals_mut().remove(goal);
        let replacement = world.goals_mut().alloc(EEUnitGoalKind::kGoalGather, false, 0);
        assert!(Description::read(&world, id).is_none());
        assert_eq!(description.goal, Some(goal));
        assert_ne!(description.goal, Some(replacement));
        assert_eq!(description.lines(), ["uid 11, at 3,-1:res 1 / 4:obj 0:hp 12:", "coll 2 / tile(7,-6):vel -0.2500:"]);
    }

    #[test]
    fn describe_text_is_the_sprintfs() {
        assert_eq!(describe_text(Some("Idle"), 0, EeUnitsTilePoint { x: 3, y: 4 }, 1.5), "act Idle:coll 0:vel 1.5000:");
        assert_eq!(describe_text(None, 2, EeUnitsTilePoint { x: 3, y: -4 }, 0.25), "coll 2 / tile(3,-4):vel 0.2500:");
    }

    #[test]
    fn dump_includes_both_queues_and_the_full_transform() {
        let mut unit = crate::world::Unit::new(true);
        unit.rts.tile_xy = Some([13, -9]);
        unit.complex.build_queue.push(Default::default());
        unit.complex.citizen_build_queue = vec![None, None];
        unit.complex.collision_tile.x = 41;
        unit.complex.collision_tile.y = -2;
        unit.complex.angular_velocity.yaw = 1.;
        unit.complex.angular_velocity.pitch = 2.;
        unit.complex.angular_velocity.roll = 3.;
        unit.complex.projectile_start.x = 4.;
        unit.complex.projectile_start.y = 5.;
        unit.complex.projectile_start.z = 6.;
        unit.physical_model.frame = u32::MAX;
        let matrix = std::array::from_fn(|r| std::array::from_fn(|c| (4 * r + c) as f32));
        unit.physical_model.location.m = matrix;
        let input = dump_fill(&crate::World::new(), &unit);
        assert_eq!((input.tile_x, input.tile_y, input.frame, input.player_id), (13, -9, -1, 0));
        assert_eq!((input.build_queue, input.citizen_build_queue), (1, 2));
        assert_eq!(input.collision_tile, [41, -2]);
        assert_eq!(input.angular_velocity, [1., 2., 3.]);
        assert_eq!(input.projectile_start, [4., 5., 6.]);
        assert_eq!(input.location, matrix);
    }
}
