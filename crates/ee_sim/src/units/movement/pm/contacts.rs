//! Units that touch: who yields, who is blocked, and what follows.

use super::*;

#[derive(Debug, PartialEq)]
pub enum AfterMotion {
    Roll { before: f32, after: f32 },
    Done,
    StopShuffle,
    Resolve,
}

/// The stationary melee attack exemption must use the current goal after
/// the roll note. A non-collidable unit never stops the idle shuffle here.
pub(in crate::units) fn collision_outcome(
    cx: &EeUnitsComplexUnitFields,
    contacts: bool,
    speed: f32,
    yaw: f32,
    attacking: impl FnOnce() -> bool,
    idle: impl FnOnce() -> bool,
) -> (AfterMotion, bool) {
    let collidable = cx.is_collidable != 0;
    if cx.collision_resolution_count == 0. && !(collidable && contacts) {
        return (AfterMotion::Done, false);
    }
    if collidable {
        if !linear_rest(cx, speed) || yaw != 0. || attacking() {
            return (AfterMotion::Resolve, false);
        }
        if cx.animation == 0xd && idle() {
            return (AfterMotion::StopShuffle, true);
        }
    }
    (AfterMotion::Done, true)
}

impl super::super::step::UnitStep<'_> {
    pub(in crate::units) fn after_motion(&mut self, roll_elapsed: Option<f32>) -> AfterMotion {
        let Some(unit) = self.key.and_then(|id| self.world.units().get(id)) else { return AfterMotion::Done };
        let class = unit.unit.unit_class.and_then(|id| self.world.class(id));
        let cx = &unit.complex;
        let before = cx.roll;
        if let Some(elapsed) = roll_elapsed.filter(|_| before != 0.) {
            return AfterMotion::Roll { before, after: self.level_roll(before, elapsed) };
        }
        let (action, clear) = collision_outcome(
            cx,
            !unit.contacts().is_empty(),
            class.map_or(0., |c| c.fields.max_velocity),
            cx.angular_velocity.yaw,
            || {
                class.is_some_and(|c| c.fields.is_melee)
                    && cx.goal_state.is_some_and(|id| {
                        super::super::goal_obj::goal_kind_at_in(self.world, id) == Some(EEUnitGoalKind::kGoalAttackUnit)
                    })
            },
            || {
                crate::world::UnitView::from_world_handle(self.world, self.handle)
                    .is_some_and(|v| v.command_type() == EEUnitActionID::kActionIdle)
            },
        );
        // Zero velocity between attempts is normal when a route is blocked.
        // Keep the wait accumulated for the AI until it can request a detour.
        let waiting = cx.current_physics_action == 0
            && cx.collision_state != 0
            && unit.waypoints.as_deref().is_some_and(|path| !path.is_empty());
        if clear && !waiting {
            if let Some(unit) = self.key.and_then(|id| self.world.units_mut().get_mut(id)) {
                unit.complex.collision_resolution_count = 0.;
            }
        }
        action
    }
}

impl super::super::step::UnitStep<'_> {
    /// The step's original recorder decides whether a roll note is due.
    /// With no observer, continue to contacts without leaving the unit.
    pub(in crate::units) fn contacts(&mut self, elapsed: Option<f32>, noting: bool) -> AfterMotion {
        let result = self.after_motion(elapsed);
        if matches!(result, AfterMotion::Roll { .. }) && !noting && !self.world.has_outputs() {
            self.after_motion(None)
        } else {
            result
        }
    }
}

pub(in crate::units) enum CollisionResume {
    Recheck,
    Push(PushLimit),
    Done,
}

impl AfterMotion {
    /// A roll note requires a new contact check. Collisions can change the
    /// moving unit, so sample the push only after those callbacks return.
    pub(in crate::units) fn apply(
        self,
        c: &mut Ctx,
        k: Kind,
        u: EeUnitsPmUnit,
        sim_world: &mut crate::World,
    ) -> CollisionResume {
        match self {
            Self::Roll { before, after } => {
                c.note(NOTE_ROLL, u, &[bits(before), bits(c.t.tick_seconds), bits(after)], sim_world);
                return CollisionResume::Recheck;
            }
            Self::Done => {}
            Self::StopShuffle => c.h.set_animation(u.obj, 7, -1, true, sim_world),
            Self::Resolve => {
                collide(c, k, u, sim_world);
                return match k {
                    Kind::Helicopter => CollisionResume::Push(PushLimit::Current),
                    Kind::Land
                    | Kind::Hovercraft
                    | Kind::Naval
                    | Kind::Spaceship
                    | Kind::SubmergedNaval
                    | Kind::SeaAnimal => CollisionResume::Push(PushLimit::Maximum),
                    Kind::Airplane | Kind::AirAnimal | Kind::Projectile | Kind::Missile | Kind::Building => {
                        CollisionResume::Done
                    }
                };
            }
        }
        CollisionResume::Done
    }
}

/// `EEPhysicsModel::Collide`: the unit pushed against each unit it touches (`PushMoving` for two large mobile units,
/// else `Push`) until one is handled; closed gates and citizens working elsewhere skipped.
pub(crate) fn collide_base(c: &mut Ctx, k: Kind, u: EeUnitsPmUnit, sim_world: &mut crate::World) {
    let (radius, contacts) = c.h.contact_snapshot(u.obj, sim_world);
    let mut rest = &contacts[..];
    while let [other, after @ ..] = rest {
        if Contact::run(c, u.obj, *other, ContactStage::Walk(k, radius), sim_world) {
            return;
        }
        // The contact can move any of the units, so look at the rest only now.
        rest = c.h.next_contacts(u.obj, after, sim_world);
    }
}

/// A copy of a unit's contacts for one collision pass. A few of them, the usual case, need no memory of their own.
pub enum ContactList {
    /// The first so many are the contacts. The others only fill the array.
    Few([UnitHandle; 8], usize),
    Many(Vec<UnitHandle>),
}

impl From<&[UnitHandle]> for ContactList {
    fn from(contacts: &[UnitHandle]) -> Self {
        // An empty vector has no memory of its own either.
        let Some(&first) = contacts.first() else { return Self::Many(Vec::new()) };
        let mut few = [first; 8];
        match few.get_mut(..contacts.len()) {
            Some(place) => {
                place.copy_from_slice(contacts);
                Self::Few(few, contacts.len())
            }
            None => Self::Many(contacts.to_vec()),
        }
    }
}

impl std::ops::Deref for ContactList {
    type Target = [UnitHandle];

    fn deref(&self) -> &[UnitHandle] {
        match self {
            Self::Few(contacts, count) => &contacts[..*count],
            Self::Many(contacts) => contacts,
        }
    }
}

/// A collision uses a single arena borrow until a blocker destructor, goal
/// lookup or hit can reenter. Only handles and computed geometry cross a pause.
#[derive(Clone, Copy)]
pub struct Contact {
    pub(in crate::units) u: UnitHandle,
    pub(in crate::units) o: UnitHandle,
    pub(in crate::units) tick: EeUnitsPmTick,
}

pub enum ContactStage {
    Walk(Kind, f32),
    Moving(Kind),
    Direct,
    Yield(YieldMotion),
    Melee(Overlap, Option<Ge3DPoint>),
}

pub enum ContactResult {
    Done(bool),
    Block(Blocked, YieldMotion),
    Aim(Overlap),
    Trample,
}

pub(in crate::units) enum ContactEdit {
    Other { dx: f32, dy: f32, stop: bool, tie: Option<f32> },
    Follow(f32),
    Pass { dx: f32, dy: f32, limit: f32, naval: bool },
    Yield(YieldMotion),
    Overlap(Overlap, Option<Ge3DPoint>),
}

pub struct YieldMotion {
    naval: bool,
    slow: f32,
    t: f32,
    sign: f32,
    direction: GeVector,
    gave_up: bool,
}

pub struct Overlap {
    pub(super) stop: bool,
    pub(super) radius: f32,
    pub(super) other_radius: f32,
    distance_squared: f32,
    move_x: f32,
    move_y: f32,
    movable: bool,
    pub(super) friendly: bool,
}

impl Overlap {
    /// Whether two units are too far from each other on the ground to push.
    pub(super) fn apart(at: &GeTransformation, other: &GeTransformation, reach: f32) -> bool {
        let dx = at.x() - other.x();
        let dy = at.y() - other.y();
        dy * dy + dx * dx > reach * reach
    }
}

/// Record access limited to the lifetime of a borrowed contact. The mock
/// uses the same collision maths over its own boxed unit fields.
pub(in crate::units) trait CollisionUnits {
    fn body(&mut self, unit: UnitHandle) -> Option<&mut EeUnitsComplexUnitFields>;
    fn priority(&mut self, unit: UnitHandle) -> (f32, u32);
    fn pose(&mut self, unit: UnitHandle) -> GeTransformation;
    fn max_speed(&mut self, unit: UnitHandle) -> f32;
    fn inspected_goal(&mut self, unit: UnitHandle) -> MotionGoal;
    fn tile_size(&mut self, unit: UnitHandle) -> i32;
}

/// The world during one contact, with both units already resolved.
pub(in crate::units) struct ContactUnits<'w> {
    pub world: &'w mut crate::World,
    pub pair: [UnitRef; 2],
}

impl ContactUnits<'_> {
    pub(super) fn id(&self, unit: UnitHandle) -> Option<crate::ids::UnitId> {
        self.pair.iter().find(|row| row.handle == Some(unit))?.id
    }

    fn row(&self, unit: UnitHandle) -> Option<&crate::world::Unit> {
        self.world.units().get(self.id(unit)?)
    }
}

impl CollisionUnits for ContactUnits<'_> {
    fn body(&mut self, unit: UnitHandle) -> Option<&mut EeUnitsComplexUnitFields> {
        let id = self.id(unit)?;
        Some(&mut self.world.units_mut().get_mut(id)?.complex)
    }
    fn priority(&mut self, unit: UnitHandle) -> (f32, u32) {
        self.row(unit).map(|r| (RouteLeg::read(r).map_or(0., |l| l.remaining), r.rts.unit_id)).unwrap_or_default()
    }
    fn pose(&mut self, unit: UnitHandle) -> GeTransformation {
        self.row(unit).map(|r| r.physical_model.location).unwrap_or_default()
    }
    fn max_speed(&mut self, unit: UnitHandle) -> f32 {
        self.row(unit).map_or(0., |r| super::super::pm_flight::rates_in(self.world, r).linear.max)
    }
    fn inspected_goal(&mut self, unit: UnitHandle) -> MotionGoal {
        let unit = UnitRef { handle: Some(unit), id: self.id(unit) };
        let target = super::super::unit_queries::UnitQueries { unit, class: None }.resolve(self.world);
        MotionGoal::read(target, MotionAim::Inspect).0
    }
    fn tile_size(&mut self, unit: UnitHandle) -> i32 {
        let class = self.row(unit).and_then(|u| self.world.class(u.unit.unit_class?));
        class.map_or(0, |c| c.fields.tile_size)
    }
}

impl Contact {
    pub(super) fn run(
        c: &mut Ctx,
        u: UnitHandle,
        o: UnitHandle,
        mut stage: ContactStage,
        sim_world: &mut crate::World,
    ) -> bool {
        let pair = Self { u, o, tick: c.t };
        loop {
            stage = match c.h.resolve_contact(pair, stage, sim_world) {
                ContactResult::Done(gave_up) => return gave_up,
                ContactResult::Block(reason, next) => {
                    c.h.blocked(u, reason, sim_world);
                    ContactStage::Yield(next)
                }
                ContactResult::Aim(geometry) => {
                    let goal = c.h.sample_goal(u, MotionAim::Melee, sim_world);
                    ContactStage::Melee(
                        geometry,
                        (goal.kind == Some(EEUnitGoalKind::kGoalAttackUnit)).then_some(goal.location),
                    )
                }
                ContactResult::Trample => {
                    c.h.trample(u, o, sim_world);
                    return false;
                }
            };
        }
    }

    /// Misses, rejected contacts and callback requests are read-only. Leave
    /// pending outputs queued until an actual edit or a callback takes place.
    pub(in crate::units) fn prepare(
        self,
        stage: ContactStage,
        inputs: impl FnOnce(PushSource) -> Option<PushInputs>,
    ) -> std::ops::ControlFlow<ContactResult, ContactEdit> {
        let source = match stage {
            ContactStage::Walk(..) => PushSource::Contact,
            ContactStage::Moving(_) | ContactStage::Direct => PushSource::Direct,
            ContactStage::Yield(next) => return Continue(ContactEdit::Yield(next)),
            ContactStage::Melee(geometry, goal) => return Continue(ContactEdit::Overlap(geometry, goal)),
        };
        let Some(pair) = inputs(source) else { return Break(ContactResult::Done(false)) };
        let kind = match stage {
            ContactStage::Walk(kind, radius)
                if radius >= MINIMUM_SPEED && pair.other.radius >= MINIMUM_SPEED && pair.other.max_velocity > 0. =>
            {
                kind
            }
            ContactStage::Moving(kind) => kind,
            _ => return Self::push(pair),
        };
        self.moving(
            pair.motion,
            pair.other,
            matches!(kind, Kind::Naval | Kind::Spaceship),
            pair.friendly
                && (matches!(kind, Kind::Naval | Kind::SubmergedNaval | Kind::Spaceship)
                    || (kind == Kind::Land
                        && (pair.motion.state == 1
                            || (pair.motion.velocity > 0.
                                && pair.motion.velocity < pair.motion.max_velocity * 0.25
                                && pair.other.velocity == 0.)))),
        )
    }
}

impl Contact {
    pub(in crate::units) fn apply(self, arena: &mut impl CollisionUnits, edit: ContactEdit) -> ContactResult {
        let Self { u, o, .. } = self;
        match edit {
            ContactEdit::Pass { dx, dy, limit, naval } => {
                if let Some(cx) = arena.body(u) {
                    add_push(cx, dx, dy);
                    if cx.velocity > limit {
                        apply_velocity(cx, limit);
                    }
                    // Surface ships and spacecraft charge the combined push
                    // once in move_by_push, regardless of fleet density.
                    if !naval {
                        cx.collision_resolution_count += self.tick.tick_time;
                    }
                }
                ContactResult::Done(false)
            }
            ContactEdit::Follow(speed) => {
                if let Some(cx) = arena.body(u) {
                    apply_velocity(cx, speed);
                }
                ContactResult::Done(false)
            }
            ContactEdit::Yield(next) => self.yield_motion(arena, next),
            ContactEdit::Overlap(geometry, goal) => self.overlap(arena, geometry, goal),
            ContactEdit::Other { dx, dy, stop, tie } => {
                if let Some(speed) = tie {
                    let (other_left, other_id) = arena.priority(o);
                    let (left, id) = arena.priority(u);
                    if left > other_left || (other_left == left && other_id < id) {
                        if let Some(cx) = arena.body(u) {
                            apply_velocity(cx, speed);
                            cx.collision_resolution_count = 0.;
                        }
                    }
                }
                if let Some(cx) = arena.body(o) {
                    if stop {
                        stop_motion(cx);
                    }
                    add_push(cx, dx, dy);
                }
                ContactResult::Done(false)
            }
        }
    }
}

/// The C++'s `GE3DLine::IntersectsIn2D(other, t, otherT)`: the parameters written only on a crossing.
pub(crate) fn intersect_2d(a: &Ge3DLine, b: &Ge3DLine, t: &mut f32, ot: &mut f32) -> bool {
    match a.intersects_in_2d(b) {
        Some((x, y)) => {
            *t = x;
            *ot = y;
            true
        }
        None => false,
    }
}

impl Contact {
    /// PushMoving uses the same crossing geometry for naval and ground units.
    /// Ships use a wider approach corridor and temporary push immunity.
    pub(super) fn moving(
        self,
        own: CollisionMotion,
        other: CollisionMotion,
        naval: bool,
        avoid_friendly: bool,
    ) -> std::ops::ControlFlow<ContactResult, ContactEdit> {
        let Self { o, tick, .. } = self;
        let speed = own.radius;
        let other_speed = other.radius;
        let mut slow = 0.75f32;
        let mut t = 0.0f32;
        let mut ot = 0.0f32;
        let mut sign = 1.0f32;
        let mut other_sign = 1.0f32;
        let location = own.location;
        let mut direction = forward(&location);
        let other_location = other.location;
        let mut other_direction = forward(&other_location);
        direction.normalize();
        other_direction.normalize();
        let alignment = direction.dot(other_direction).clamp(-1., 1.);
        // A stopped unit's heading says nothing about its course. Use its
        // actual position and relative velocity to avoid backing both ships
        // into each other. The terrain clip still checks the lateral push.
        if avoid_friendly && own.goal_kind == Some(EEUnitGoalKind::kGoalLocation) {
            let dx = other_location.x() - location.x();
            let dy = other_location.y() - location.y();
            let ahead = dx * direction.x + dy * direction.y;
            let side = dx * direction.y - dy * direction.x;
            let clearance = 0.5 * (own.radius + other.radius);
            let closing = dx * (direction.x * own.velocity - other_direction.x * other.velocity)
                + dy * (direction.y * own.velocity - other_direction.y * other.velocity);
            if own.velocity <= 0. || ahead <= 0. || closing <= 0. {
                return Break(ContactResult::Done(false));
            }
            if ahead >= clearance * 2. {
                return Break(ContactResult::Done(false));
            }
            if alignment > 0.98 && other.velocity >= own.max_velocity * 0.35 {
                return if side.abs() < clearance && own.velocity > other.velocity {
                    Continue(ContactEdit::Follow(other.velocity))
                } else {
                    Break(ContactResult::Done(false))
                };
            }
            if side.abs() < clearance {
                // Keep to the clear side. In a head-on tie both take their own right.
                let lateral = if side > 0.05 { -own.max_velocity } else { own.max_velocity };
                return Continue(ContactEdit::Pass {
                    naval,
                    dx: direction.y * lateral,
                    dy: -direction.x * lateral,
                    limit: own.max_velocity * 0.75,
                });
            }
            return Break(ContactResult::Done(false));
        }
        let mut angle = um_abs(um_arccos(alignment));
        while angle > PI {
            angle -= PI;
        }
        if angle > HALF_PI {
            angle = PI - angle;
        }
        direction.x = direction.x * speed;
        direction.y = direction.y * speed;
        direction.z = direction.z * speed;
        other_direction.x = other_direction.x * other_speed;
        other_direction.y = other_direction.y * other_speed;
        other_direction.z = other_direction.z * other_speed;
        let line = Ge3DLine { start: position(&location), direction };
        let other_line = Ge3DLine { start: position(&other_location), direction: other_direction };
        let crossing = intersect_2d(&line, &other_line, &mut t, &mut ot);
        let x = -other_direction.x;
        other_direction.x = other_direction.y;
        other_direction.y = x;
        let cross_line = Ge3DLine { start: other_line.start, direction: other_direction };
        let (mut cross_t, mut cross_ot) = (0.0f32, 0.0f32);
        let near = if intersect_2d(&line, &cross_line, &mut cross_t, &mut cross_ot)
            && um_abs(cross_ot) * other_speed <= if naval { 0.75 } else { 0.5 }
            && ((cross_t > 0.0 && (naval || cross_t <= (other_speed + speed) * 0.5)) || own.velocity == 0.0)
            && angle <= FIVE_DEGREES
        {
            t = if cross_t > 0.0 { 0.5 } else { -0.5 };
            true
        } else {
            false
        };
        // A friendly ship moving ahead on the same course is a leader,
        // not a crossing obstacle. The normal yield impulse can push the
        // follower forward while repeatedly halving its cruising speed.
        if avoid_friendly
            && naval
            && near
            && alignment > 0.
            && own.velocity > 0.
            && other.velocity > 0.
            && own.state == 0
        {
            return if own.velocity > other.velocity {
                Continue(ContactEdit::Follow(other.velocity))
            } else {
                Break(ContactResult::Done(false))
            };
        }
        if crossing {
            if t > 0.0 && t < CONTACT_WINDOW {
                t = -t;
            }
            if ot > 0.0 && ot < CONTACT_WINDOW {
                ot = -ot;
            }
            sign = if t > 0.0 { -1.0 } else { 1.0 };
            other_sign = if ot > 0.0 { -1.0 } else { 1.0 };
            if t < 0.0 {
                t = -t;
            }
            if ot < 0.0 {
                ot = -ot;
            }
        }
        let close = if naval {
            near || (crossing && !(t >= 0.75 || ot >= 0.75))
        } else {
            near || (crossing && t < 0.75 && ot < 0.75)
        };
        if !close {
            return Break(ContactResult::Done(false));
        }
        let movable = if naval {
            (other.immune_until) < tick.game_time as u32 && other.goal_kind != Some(EEUnitGoalKind::kGoalAttackUnit)
        } else {
            other.max_velocity > 0.
        };
        if other_speed <= speed && !near && movable {
            let (dx, dy) = if naval {
                (
                    other.max_velocity * other_line.direction.x * other_sign,
                    other.max_velocity * (other_line.direction.y * other_sign),
                )
            } else {
                (
                    other.max_velocity * (1.25 - t) * other_line.direction.x * other_sign,
                    other.max_velocity * (1.25 - t) * other_line.direction.y * other_sign,
                )
            };
            let tie = (!naval && own.velocity > 0. && other.velocity > 0. && other_speed == speed)
                .then_some(own.velocity * 0.25);
            return Continue(ContactEdit::Other { dx, dy, tie, stop: naval && other_sign < 0. && ot > t });
        }
        let mut blocked = None;
        if own.velocity > 0. && near {
            if own.state == 2 {
                blocked = Some(Blocked::GiveUp);
            } else if own.state == 0 && other.velocity == 0. {
                blocked = Some(Blocked::Contact(o));
            } else {
                let v = own.velocity;
                slow = (if v < t { t } else { v }) - 0.5;
            }
        }
        let next = YieldMotion {
            naval,
            slow,
            t,
            sign,
            direction: line.direction,
            gave_up: matches!(blocked, Some(Blocked::GiveUp)),
        };
        match blocked {
            Some(reason) => Break(ContactResult::Block(reason, next)),
            None => Continue(ContactEdit::Yield(next)),
        }
    }

    fn yield_motion(self, arena: &mut impl CollisionUnits, next: YieldMotion) -> ContactResult {
        let Self { u, o, tick } = self;
        let YieldMotion { naval, slow, t, sign, direction, gave_up } = next;
        let stationary = |cx: &mut EeUnitsComplexUnitFields| cx.velocity == 0. && cx.angular_velocity.yaw == 0.;
        let rest = naval && arena.body(u).is_none_or(stationary) && arena.body(o).is_none_or(stationary);
        let max = if rest { 0. } else { arena.max_speed(u) };
        if let Some(cx) = arena.body(u) {
            if rest {
                cx.push_velocity_x = TURN_EPSILON;
                cx.push_velocity_y = TURN_EPSILON;
                cx.push_immune_until = tick.game_time.wrapping_add(5000) as u32;
            } else {
                let scale = max * ((slow + 0.5) - t);
                add_push(cx, scale * direction.x * sign, scale * direction.y * sign);
                if naval && sign < 0. {
                    stop_motion(cx);
                }
            }
            if slow > 0. {
                let v = cx.velocity * 0.5;
                apply_velocity(cx, v);
            } else {
                apply_velocity(cx, 0.);
                cx.collision_resolution_count += tick.tick_time;
            }
        }
        if !naval {
            if let Some(cx) = arena.body(o) {
                nudge_stationary(cx);
            }
        }
        ContactResult::Done(gave_up)
    }
}

/// Blocker ownership changes before the collision response. A contact
/// only records the blocker. A blocked waypoint also ends the current step.
#[derive(Clone, Copy)]
pub enum Blocked {
    Contact(UnitHandle),
    Waypoint(UnitHandle),
    GiveUp,
}

impl Blocked {
    pub(in crate::units) fn target(self) -> Option<UnitHandle> {
        match self {
            Self::Waypoint(target) | Self::Contact(target) => Some(target),
            Self::GiveUp => None,
        }
    }

    pub(in crate::units) fn stop(self, cx: &mut EeUnitsComplexUnitFields) {
        match self {
            Self::Contact(_) => {}
            Self::Waypoint(_) => cx.collision_state = 2,
            Self::GiveUp => {
                cx.collision_resolution_count = 0.;
                apply_velocity(cx, 0.);
                cx.current_physics_action = 6;
            }
        }
    }
}

pub(in crate::units) enum BlockerPhase {
    Begin,
    Publish(super::super::cu_world::PendingLink),
    Stop,
    Cleared,
    Choose,
}

pub(in crate::units) enum BlockerCall {
    Outputs,
    ClearGoals,
}

pub(in crate::units) struct BlockerChange {
    pub unit: UnitHandle,
    pub reason: Blocked,
    pub phase: BlockerPhase,
}

impl BlockerChange {
    /// The previous blocker's destructor observes the old link and state.
    /// Clearing the queue can change the active gather target, so inspect
    /// it only after that callback and the collision reset have completed.
    pub(in crate::units) fn advance(
        &mut self,
        world: &mut crate::World,
    ) -> std::ops::ControlFlow<
        Option<EEUnitActionID>,
        super::super::cu_transition::Pause<Option<EEUnitActionID>, BlockerCall>,
    > {
        use super::super::cu_records::{Link, LinkedUnit};
        use super::super::cu_transition::Pause;
        use super::super::cu_world::{LinkChange, PendingLink};
        use super::super::step::UnitStep;

        let unit = self.unit;
        let phase = std::mem::replace(&mut self.phase, BlockerPhase::Stop);
        let transfer = matches!(phase, BlockerPhase::Begin | BlockerPhase::Publish(_));
        match phase {
            BlockerPhase::Begin => {
                let previous = LinkedUnit::Blocking.get(world, unit);
                let change = LinkChange { previous, next: self.reason.target(), link: Link::BlockingUnit };
                if let Some((pending, last)) = PendingLink::begin(UnitStep::for_tick(world, unit), change) {
                    self.phase = BlockerPhase::Publish(pending);
                    return Continue(Pause::Release(last));
                }
            }
            BlockerPhase::Publish(link) => {
                link.finish(UnitStep::for_tick(world, unit));
            }
            BlockerPhase::Stop => {}
            BlockerPhase::Cleared | BlockerPhase::Choose => {
                if matches!(phase, BlockerPhase::Cleared) {
                    if let Some(row) =
                        super::super::rec::unit_mut_in(world, unit).filter(|r| r.complex.collision_state != 0)
                    {
                        row.complex.collision_state = 0;
                        if world.has_outputs() {
                            self.phase = BlockerPhase::Choose;
                            return Continue(Pause::Call(BlockerCall::Outputs));
                        }
                    }
                }
                let target = super::super::unit_queries::UnitQueries { unit, class: None }.resolve(world);
                let wood = MotionGoal::read(target, MotionAim::AfterClear).0.wood;
                return Break(Some(if wood {
                    EEUnitActionID::kActionFindNewResource
                } else {
                    EEUnitActionID::kActionIdle
                }));
            }
        }
        if matches!(self.reason, Blocked::Contact(_)) {
            return Break(None);
        }
        if transfer && world.has_outputs() {
            return Continue(Pause::Call(BlockerCall::Outputs));
        }
        if let Some(row) = super::super::rec::unit_mut_in(world, unit) {
            self.reason.stop(&mut row.complex);
        }
        if matches!(self.reason, Blocked::GiveUp) {
            let goal = world.units().get_by_handle(unit).and_then(|u| u.complex.goal_state);
            if let Some(action) = UnitStep::for_tick(world, unit).retry_fishing(goal) {
                return Break(Some(action));
            }
            self.phase = BlockerPhase::Cleared;
            Continue(Pause::Call(BlockerCall::ClearGoals))
        } else {
            Break(None)
        }
    }
}

/// Push a smaller overlapping unit aside. A successful trample still
/// permits further contacts.
pub(crate) fn push(c: &mut Ctx, u: EeUnitsPmUnit, o: EeUnitsPmUnit, sim_world: &mut crate::World) -> bool {
    Contact::run(c, u.obj, o.obj, ContactStage::Direct, sim_world)
}

impl Contact {
    pub(super) fn push(pair: PushInputs) -> std::ops::ControlFlow<ContactResult, ContactEdit> {
        let PushInputs { motion: own, other, final_waypoint, friendly, other_reloading } = pair;
        let radius = own.radius;
        let other_radius = other.radius;
        let location = own.location;
        let other_location = other.location;
        let dx = location.x() - other_location.x();
        let dy = location.y() - other_location.y();
        let reach = (other_radius + radius) * 0.5;
        let reach_squared = reach * reach;
        if Overlap::apart(&location, &other_location, reach) {
            return Break(ContactResult::Done(false));
        }
        let mut x_squared = dx * dx;
        let mut y_squared = dy * dy;
        if x_squared == 0.0 && y_squared == 0.0 {
            x_squared = 0.1;
            y_squared = 0.1;
        }
        let distance_squared = y_squared + x_squared;
        let share = x_squared / distance_squared;
        let push = (reach_squared - distance_squared) * (radius / other_radius);
        let move_x = if dx < 0.0 { push * share } else { -(push * share) };
        let move_y = if dy < 0.0 { (1.0 - share) * push } else { -((1.0 - share) * push) };
        let stop = final_waypoint.is_some_and(|next| {
            let other_2d = Ge2DPoint { x: other_location.x(), y: other_location.y() };
            let next_2d = Ge2DPoint { x: next.x, y: next.y };
            let half = other_radius * 0.5;
            next_2d.distance_to_squared(other_2d) < half * half
        });
        let movable = !(other_radius > radius) && other.max_velocity > 0.;
        let geometry = Overlap { radius, other_radius, distance_squared, move_x, move_y, movable, friendly, stop };
        if movable
            && other_radius == radius
            && own.melee
            && friendly
            && !stop
            && own.velocity > 0.
            && other_reloading
            && other.goal_kind == Some(EEUnitGoalKind::kGoalAttackUnit)
        {
            return Break(ContactResult::Aim(geometry));
        }
        Continue(ContactEdit::Overlap(geometry, None))
    }

    fn overlap(self, arena: &mut impl CollisionUnits, geometry: Overlap, goal: Option<Ge3DPoint>) -> ContactResult {
        let Self { u, o, tick } = self;
        let Overlap { radius, other_radius, distance_squared, move_x, move_y, movable, friendly, stop } = geometry;
        if stop {
            if let Some(cx) = arena.body(u) {
                apply_velocity(cx, 0.);
                cx.collision_state = 8;
            }
        }
        if movable {
            if let Some(goal) = goal {
                let location = arena.pose(u);
                let here = position(&location);
                if here.distance_to_squared(goal) < radius + radius + 4.0 {
                    let other_location = arena.pose(o);
                    let there = position(&other_location);
                    let mut to_other = GeVector { x: there.x - here.x, y: there.y - here.y, z: there.z - here.z };
                    to_other.normalize();
                    let mut ahead = forward(&location);
                    ahead.normalize();
                    let speed = arena.body(u).map_or(0., |cx| cx.velocity);
                    ahead.x = speed * ahead.x;
                    ahead.y = speed * ahead.y;
                    ahead.z = speed * ahead.z;
                    let dot = to_other.x * ahead.x + to_other.z * ahead.z + to_other.y * ahead.y;
                    if dot > 0.0 {
                        let turn = rotation(um_arctan2(location.m[1][0], location.m[0][0]), 0.0, 0.0);
                        let velocity = turn.apply_vector(GeVector { x: 0.0, y: speed, z: 0.0 });
                        let scale = dot / (to_other.x * to_other.x + to_other.z * to_other.z + to_other.y * to_other.y);
                        if let Some(cx) = arena.body(u) {
                            cx.push_velocity_x -= velocity.x;
                            cx.push_velocity_y -= velocity.y;
                            cx.push_velocity_x -= to_other.x * scale;
                            cx.push_velocity_y -= to_other.y * scale;
                        }
                    }
                }
            }
            let mut other_move_x = move_x;
            let mut other_move_y = move_y;
            let goal = arena.inspected_goal(u);
            if goal.kind == Some(EEUnitGoalKind::kGoalAttackUnit) && goal.attack.unit == Some(o) {
                other_move_x = move_x * 0.25;
                other_move_y = move_y * 0.25;
            }
            if let Some(cx) = arena.body(o) {
                add_push(cx, other_move_x, other_move_y);
            }
        } else if let Some(cx) = arena.body(o) {
            nudge_stationary(cx);
        }
        let still = arena.body(o).is_none_or(|cx| cx.velocity == 0.);
        if still && (other_radius > radius || arena.max_speed(o) == 0.) {
            if let Some(cx) = arena.body(u) {
                cx.push_velocity_x -= move_x + move_x;
                cx.push_velocity_y -= move_y + move_y;
            }
        }
        if tick.detection_flags & 2 != 0
            && arena.body(u).is_some_and(|cx| cx.velocity > 0.)
            && still
            && arena.tile_size(o) == 1
            && other_radius < radius
            && distance_squared > tick.trample_min
            && !friendly
        {
            return ContactResult::Trample;
        }
        ContactResult::Done(false)
    }
}
