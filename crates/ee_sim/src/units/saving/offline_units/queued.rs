//! Owned orders. Each goal belongs to exactly one queue. The current and active
//! aliases can differ when an automatic waypoint leads the main queue.
use super::{
    attacks::Attack, construction::Construction, gather::GatherOrder, manifest::Manifest, patrol_goal::PatrolGoal, Row,
    UnitArchive,
};
use crate::combat::{goal_heal::EeCombatHealGoal, goal_objects::GroundGoal};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitGoalKind;
use crate::{
    ids::SavedUnitId,
    units::{
        goal_obj::{goal_base_in, GoalBaseSnapshot},
        location::EeUnitsLocationGoal,
        rust_goal::Held,
        unload::Unload,
    },
    world::{unit::UnitsById, Goal, GoalKind},
    World,
};
use ee_base::fs::{Error, FsFile, FsWrite, MemoryBuffer, Result};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum CountScope {
    Player,
    Units,
    Turn,
}

#[derive(Clone, Debug, PartialEq)]
enum Body {
    Explore(crate::units::explore::Explore),
    Location(EeUnitsLocationGoal),
    Patrol(PatrolGoal),
    Attack(Attack),
    Gather(GatherOrder),
    Build(Construction),
    Boarding(Manifest),
    // These three tiles are the result of the constructor's placement
    // search. Repeating it after a move could choose a different stop.
    Unload { carrier: SavedUnitId, tiles: [(i32, i32); 3], range: f32 },
    Ground(GroundGoal),
    Heal { target: SavedUnitId, location: [u32; 3], elapsed: u32 },
}

impl Body {
    fn targets(&self) -> impl Iterator<Item = Option<SavedUnitId>> + '_ {
        let mut passengers: &[SavedUnitId] = &[];
        let links = match self {
            Self::Boarding(order) => {
                passengers = &order.units;
                [Some(order.container), None]
            }
            Self::Unload { carrier, .. } => [Some(*carrier), None],
            // Patrol points and their target holds are validated together
            // with the shared routes, outside the ordinary order counts.
            Self::Patrol(_) | Self::Explore(_) | Self::Location(_) | Self::Ground(_) => [None, None],
            Self::Heal { target, .. } => [Some(*target), None],
            Self::Attack(attack) => [Some(attack.target), None],
            Self::Gather(order) => order.links,
            Self::Build(order) => [Some(order.target), None],
        };
        links.into_iter().chain(passengers.iter().copied().map(Some))
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Entry {
    base: GoalBaseSnapshot,
    body: Body,
    current: bool,
    active: bool,
}

// An EEU7 wire tag, never a live goal kind. A formation member owns
// its own location and path phase even after the issuing group disbands.
// Keep the ordinary location representation unchanged for phase zero.
const MEMBER_LOCATION: u8 = u8::MAX;
// The queue already uses every flag bit. Keep ordinary attack bytes unchanged.
const PROJECTILE_ATTACK: u8 = u8::MAX - 1;

impl Entry {
    fn wire_kind(&self) -> u8 {
        match &self.body {
            Body::Location(g) if g.group_path_state != 0 => MEMBER_LOCATION,
            Body::Attack(a) if a.projectile => PROJECTILE_ATTACK,
            _ => self.base.kind as u8,
        }
    }
}

#[derive(Default, Debug, Clone, PartialEq)]
pub(super) struct QueuedGoals {
    counter: u32,
    queues: BTreeMap<(SavedUnitId, usize), Vec<Entry>>,
}

impl QueuedGoals {
    pub(super) fn present(&self) -> bool {
        self.counter != 0 || !self.queues.is_empty()
    }

    pub(super) fn tagged(&self) -> bool {
        self.queues.values().flatten().any(|e| e.wire_kind() != EEUnitGoalKind::kGoalLocation as u8)
    }

    pub(super) fn patrol_goals(&self) -> impl Iterator<Item = (SavedUnitId, PatrolGoal)> + '_ {
        self.queues.iter().flat_map(|(&(id, _), entries)| {
            entries.iter().filter_map(move |entry| match entry.body {
                Body::Patrol(patrol) => Some((id, patrol)),
                _ => None,
            })
        })
    }

    pub(super) fn current_garrisons(&self) -> impl Iterator<Item = (SavedUnitId, &Manifest)> {
        self.queues.iter().filter_map(|(&(id, _), entries)| {
            let entry = entries.first()?;
            match &entry.body {
                Body::Boarding(order) if entry.current && entry.base.kind == EEUnitGoalKind::kGoalLoadGarrison => {
                    Some((id, order))
                }
                _ => None,
            }
        })
    }

    pub(super) fn gather_targets(&self) -> impl Iterator<Item = (SavedUnitId, SavedUnitId)> + '_ {
        self.queues.iter().flat_map(|(&(owner, _), entries)| {
            entries
                .iter()
                .filter_map(|entry| match entry.body {
                    Body::Gather(order) => Some(order.links),
                    _ => None,
                })
                .flatten()
                .flatten()
                .map(move |target| (owner, target))
        })
    }

    pub(super) fn attacks(&self) -> impl Iterator<Item = (SavedUnitId, Attack)> + '_ {
        self.queues.iter().flat_map(|(&(id, _), entries)| {
            entries.iter().filter_map(move |entry| match entry.body {
                Body::Attack(attack) => Some((id, attack)),
                _ => None,
            })
        })
    }

    pub(super) fn check_content(
        &self,
        world: &World,
        archive: &UnitArchive,
        prior: Option<&UnitArchive>,
    ) -> std::result::Result<(), &'static str> {
        for (&(owner, _), entries) in &self.queues {
            for entry in entries {
                if let Body::Build(order) = entry.body {
                    order.check_content(world, archive, owner)?;
                }
            }
        }
        let accounted = prior
            .into_iter()
            .flat_map(|a| a.queued.attacks().chain(a.selections.attacks()))
            .filter_map(|(id, _)| id.player())
            .chain(prior.into_iter().flat_map(|a| a.past_attacks.seats()))
            .collect::<BTreeSet<_>>();
        for (owner, attack) in self.attacks().chain(archive.selections.attacks()) {
            attack.check_content(world, archive, owner)?;
            let seat = owner.player().ok_or("invalid attack owner")?;
            if !accounted.contains(&seat) && world.player(seat).is_none_or(|p| p.fields.num_attacks != 0) {
                return Err("unexpected player attacks");
            }
        }
        Ok(())
    }

    pub(super) fn check_counts(
        &self,
        world: &World,
        ids: &UnitsById,
        groups: &super::Selections,
        mut extra: BTreeMap<SavedUnitId, (u32, u32)>,
        rows: &mut BTreeMap<SavedUnitId, Row>,
        scope: CountScope,
    ) -> std::result::Result<(), &'static str> {
        for target in self.queues.values().flatten().flat_map(|entry| entry.body.targets()).flatten() {
            let (holds, _) = extra.get_mut(&target).ok_or("goal target not retained")?;
            *holds = holds.checked_sub(1).ok_or("missing target reference")?;
        }
        for (_, attack) in self.attacks().chain(groups.attacks()) {
            let (_, attackers) = extra.get_mut(&attack.target).expect("counted target");
            let key = ids.resolve(attack.target).map_err(|_| "missing attack target")?;
            if attack.counts_on_target() && world.units().get(key).unwrap().rts.tile_node.is_some() {
                // In a match, StartAttack can charge a different unit before
                // redirecting the order. Undo exactly the wrapping addition
                // that restore_target_count will perform for this target.
                *attackers = match scope {
                    CountScope::Turn => attackers.wrapping_sub(1),
                    CountScope::Units | CountScope::Player => {
                        attackers.checked_sub(1).ok_or("missing attacker count")?
                    }
                };
            }
        }
        // References are independent of num_attackers. Every hold must
        // still have an owner, including when the counter is zero.
        for (id, (holds, prior)) in extra {
            if holds != 0 || (scope == CountScope::Player && prior != 0) {
                return Err("unaccounted unit references");
            }
            if prior != 0 {
                let idle = rows.get_mut(&id).and_then(|row| row.idle.as_mut()).ok_or("missing attack target state")?;
                idle.status.set_prior_attackers(prior);
            }
        }
        Ok(())
    }

    pub(super) fn capture(
        world: &World,
        ids: &UnitsById,
        rows: &BTreeMap<SavedUnitId, Row>,
        full: bool,
        group_goals: usize,
    ) -> std::result::Result<Self, &'static str> {
        let mut saved = Self::default();
        let mut builders = BTreeMap::<SavedUnitId, i32>::new();
        for (&unit_id, row) in rows {
            let Some(idle) = &row.idle else { continue };
            let key = ids.resolve(unit_id).map_err(|_| "missing goal owner")?;
            let u = world.units().get(key).ok_or("missing unit")?;
            let mut current = u.complex.goal_state;
            let mut active = u.complex.active_goal;
            for index in 0..idle.orders.queue_count() {
                let queue = u.owned_goal_queue(index).ok_or("foreign goal queue")?;
                if queue.goals.is_empty() {
                    continue;
                }
                if !full {
                    return Err("goal queues require a complete roster");
                }
                let mut entries = Vec::new();
                for &goal in &queue.goals {
                    let key = goal.ok_or("invalid queued goal")?;
                    let goal = world.goals().get(key).ok_or("missing queued goal")?;
                    let body = match (&goal.state, goal.kind) {
                        (GoalKind::Patrol(patrol), EEUnitGoalKind::kGoalPatrol) => {
                            Body::Patrol(PatrolGoal::capture(world, ids, *patrol)?)
                        }
                        (GoalKind::Explore(search), EEUnitGoalKind::kGoalExplore) => Body::Explore(search.clone()),
                        (GoalKind::Location(g), EEUnitGoalKind::kGoalLocation)
                            if !g.group_movement && g.group_path_state <= 4 =>
                        {
                            Body::Location(*g)
                        }
                        (GoalKind::AttackUnit(g), EEUnitGoalKind::kGoalAttackUnit) => {
                            Body::Attack(Attack::capture(world, ids, unit_id, *g)?)
                        }
                        (GoalKind::Build(g), EEUnitGoalKind::kGoalBuildRepair) => {
                            let order = Construction::capture(world, ids, unit_id, *g)?;
                            if order.counted {
                                *builders.entry(order.target).or_default() += 1;
                            }
                            Body::Build(order)
                        }
                        (
                            GoalKind::Load(g),
                            kind @ (EEUnitGoalKind::kGoalLoadTransport | EEUnitGoalKind::kGoalLoadGarrison),
                        ) => Body::Boarding(Manifest::capture(world, ids, kind, g)?),
                        (GoalKind::Unload(g), EEUnitGoalKind::kGoalUnloadTransport) => {
                            let Held::Object(handle) = g.transport else {
                                return Err("unresolved unload carrier");
                            };
                            Body::Unload {
                                carrier: ids.saved(world, handle).map_err(|_| "missing unload carrier")?,
                                tiles: [g.unload, g.first, g.destination],
                                range: g.range,
                            }
                        }
                        (GoalKind::Gather(g), EEUnitGoalKind::kGoalGather) => {
                            Body::Gather(GatherOrder::capture(world, ids, *g)?)
                        }
                        (GoalKind::AttackGround(g), EEUnitGoalKind::kGoalAttackGround) => Body::Ground(*g),
                        (GoalKind::Heal(g), EEUnitGoalKind::kGoalHealUnit) => Body::Heal {
                            target: ids.saved(world, g.target).map_err(|_| "missing patient")?,
                            location: g.location,
                            elapsed: g.elapsed,
                        },
                        _ => return Err("unsupported queued goal"),
                    };
                    let base = goal_base_in(world, key).ok_or("missing goal base")?;
                    entries.push(Entry { base, body, current: current == Some(key), active: active == Some(key) });
                    if current == Some(key) {
                        current = None;
                    }
                    if active == Some(key) {
                        active = None;
                    }
                }
                saved.queues.insert((unit_id, index), entries);
            }
            if current.is_some() || active.is_some() {
                return Err("unowned unit goal link");
            }
        }
        for (&id, row) in rows {
            if row.idle.is_some() {
                let key = ids.resolve(id).expect("validated complex");
                if world.units().get(key).unwrap().complex.num_builders != builders.get(&id).copied().unwrap_or(0) {
                    return Err("unaccounted builder count");
                }
            }
        }
        if full {
            if world.goals().len() != group_goals + saved.queues.values().map(Vec::len).sum::<usize>() {
                return Err("unowned live goal");
            }
            saved.counter = world.goal_counter();
        }
        Ok(saved)
    }

    pub(super) fn validate(&self, archive: &UnitArchive) -> std::result::Result<(), &'static str> {
        if archive.player.is_some() && self.present() {
            return Err("partial goal archive");
        }
        for (&id, row) in &archive.rows {
            let Some(worker) = row.idle.as_ref().and_then(|cx| cx.worker.as_deref()) else { continue };
            let current = self.queues.get(&(id, 0)).and_then(|q| q.first()).filter(|g| g.current);
            // The container and each passenger can own a copy of the
            // same load order. Only a passenger checks its progress.
            if worker.checking_container()
                && !matches!(current.map(|g| &g.body),
                Some(Body::Boarding(order)) if order.units.contains(&id))
            {
                return Err("container progress requires a passenger");
            }
            let goal = current.map(|g| g.base.kind);
            if row.binding.class.as_ref().is_none_or(|class| !worker.accepts_goal(class.category, goal)) {
                return Err("worker command needs a matching goal");
            }
        }
        let mut ids = BTreeSet::new();
        for id in archive.selections.goal_ids() {
            if id == 0 || id > self.counter || !ids.insert(id) {
                return Err("duplicate or invalid group goal");
            }
        }
        for (&(unit, index), entries) in &self.queues {
            let owner = archive.rows.get(&unit).and_then(|row| row.idle.as_ref()).ok_or("invalid goal owner")?;
            if entries.is_empty() || index >= owner.orders.queue_count() {
                return Err("invalid queue index");
            }
            let mut active = false;
            for (position, entry) in entries.iter().enumerate() {
                for target in entry.body.targets().flatten() {
                    let row = archive.rows.get(&target).ok_or("missing order target")?;
                    // Boarding manifests retain every participant and
                    // unloading retains the carrier itself.
                    if (target == unit && !matches!(entry.body, Body::Boarding(_) | Body::Unload { .. }))
                        || (!matches!(entry.body, Body::Gather(_)) && row.idle.is_none())
                    {
                        return Err("unsupported goal target");
                    }
                }
                let automatic = match entry.body {
                    Body::Explore(_) | Body::Patrol(_) => false,
                    Body::Location(goal) => {
                        if !goal.location.into_iter().all(f32::is_finite) || !goal.yaw.is_finite() {
                            return Err("invalid location goal");
                        }
                        goal.auto_waypoint
                    }
                    Body::Unload { carrier, range, .. } => {
                        use crate::units::kinds::{class_kinds_of, ClassKinds};
                        let class = archive.rows[&unit].binding.class.as_ref().ok_or("missing unload class")?;
                        if carrier != unit
                            || !class_kinds_of(class.category).is(ClassKinds::TRANSPORT | ClassKinds::AIRPLANE)
                            || !range.is_finite()
                            || range < 0.
                        {
                            return Err("invalid unload order");
                        }
                        false
                    }
                    Body::Boarding(ref order) => {
                        order.validate(unit, entry.base.kind)?;
                        false
                    }
                    Body::Build(order) => {
                        order.validate()?;
                        false
                    }
                    Body::Gather(order) => {
                        order.validate()?;
                        false
                    }
                    Body::Attack(Attack { location, .. })
                    | Body::Ground(GroundGoal { target: location })
                    | Body::Heal { location, .. } => {
                        if !location.map(f32::from_bits).into_iter().all(f32::is_finite) {
                            return Err("invalid goal point");
                        }
                        false
                    }
                };
                // A rewound counter would give the next order an existing ID.
                // Wrapped goal sequences need a separate representation.
                if entry.base.id == 0 || entry.base.id > self.counter || !ids.insert(entry.base.id) {
                    return Err("duplicate or invalid goal");
                }
                if (entry.current && (index != 0 || position != 0))
                    || (entry.active && (index != 0 || automatic || active))
                {
                    return Err("invalid goal link");
                }
                active |= entry.active;
            }
        }
        Ok(())
    }

    pub(super) fn accepts(&self, previous: &Self) -> bool {
        previous.queues.iter().all(|(key, entries)| {
            self.queues.get(key).is_some_and(|saved| {
                entries.len() == saved.len()
                    && entries.iter().zip(saved).all(|(current, next)| {
                        current.base.id == next.base.id
                            && current.base.kind == next.base.kind
                            && match (&current.body, &next.body) {
                                // In-place restore may reverse direction, but it reuses
                                // both existing holds instead of retaining them again.
                                (Body::Patrol(a), Body::Patrol(b)) => a.route == b.route && a.target == b.target,
                                _ => current.body.targets().eq(next.body.targets()),
                            }
                    })
            })
        })
    }

    pub(super) fn apply(&self, world: &mut World, ids: &UnitsById) {
        for (&(owner, index), entries) in &self.queues {
            let key = ids.resolve(owner).expect("validated owner");
            for (position, entry) in entries.iter().enumerate() {
                let prior = world.units().get(key).unwrap().owned_goal_queue(index).unwrap().goal(position);
                let base = entry.base;
                let id = if let Some(goal) = prior {
                    goal.expect("validated goal")
                } else {
                    let goal = world.goals_mut().alloc(base.kind, base.b1c, base.creation_time);
                    world.units_mut().get_mut(key).unwrap().owned_goal_queue_mut(index).unwrap().goals.push(Some(goal));
                    goal
                };
                let state = match entry.body {
                    Body::Explore(ref search) => GoalKind::Explore(search.clone()),
                    Body::Location(g) => GoalKind::Location(g),
                    Body::Patrol(patrol) => GoalKind::Patrol(patrol.bind(world, ids, prior.is_none())),
                    Body::Ground(g) => GoalKind::AttackGround(g),
                    Body::Unload { tiles: [unload, first, destination], range, .. } => {
                        // Validation requires the goal owner to be its carrier.
                        if prior.is_none() {
                            world.units_mut().add_holder(key).expect("retained unload carrier");
                        }
                        let transport = Held::Object(world.units().key_of(key).expect("installed unload carrier"));
                        GoalKind::Unload(Unload { transport, unload, first, destination, range })
                    }
                    Body::Boarding(ref order) => {
                        GoalKind::Load(order.bind(world, ids, base.kind, prior.is_none()).into())
                    }
                    Body::Build(order) => GoalKind::Build(order.bind(world, ids, owner, prior.is_none())),
                    Body::Gather(order) => GoalKind::Gather(order.bind(world, ids, prior.is_none())),
                    Body::Heal { target, location, elapsed } => {
                        let patient = ids.resolve(target).expect("installed patient");
                        if prior.is_none() {
                            world.units_mut().add_holder(patient).expect("retained patient");
                        }
                        GoalKind::Heal(EeCombatHealGoal {
                            target: world.units().key_of(patient),
                            saved: None,
                            location,
                            elapsed,
                        })
                    }
                    Body::Attack(a) => {
                        let attacker = world.units().key_of(key).unwrap();
                        GoalKind::AttackUnit(a.bind(world, ids, Some(attacker), prior.is_none()))
                    }
                };
                *world.goals_mut().get_mut(id).expect("owned goal") = Goal {
                    is_active: base.is_active,
                    kind: base.kind,
                    action: base.action,
                    start_time: base.start_time,
                    creation_time: base.creation_time,
                    id: base.id,
                    path_attempts: base.path_attempts,
                    b1c: base.b1c,
                    b1d: base.b1d,
                    state,
                };
                let cx = &mut world.units_mut().get_mut(key).unwrap().complex;
                if entry.current {
                    cx.goal_state = Some(id);
                }
                if entry.active {
                    cx.active_goal = Some(id);
                }
            }
        }
        world.goals_mut().set_counter(self.counter);
    }

    pub(super) fn write(&self, f: &mut MemoryBuffer) -> Result<()> {
        let tagged = self.tagged();
        f.write_u32(self.counter)?;
        f.write_u32(self.queues.len().try_into().map_err(|_| Error::Failed)?)?;
        for (&(unit, index), queue) in &self.queues {
            f.write_u32(unit.raw())?;
            f.write_u32(index.try_into().map_err(|_| Error::Failed)?)?;
            f.write_u32(queue.len().try_into().map_err(|_| Error::Failed)?)?;
            for entry in queue {
                let b = entry.base;
                if tagged {
                    f.write_u8(entry.wire_kind())?;
                }
                f.write_u32(b.id)?;
                f.write_u32(b.action as u32)?;
                f.write_u32(b.start_time)?;
                f.write_u32(b.creation_time)?;
                f.write_i32(b.path_attempts)?;
                let flags = match entry.body {
                    Body::Explore(ref search) => {
                        search.write_checkpoint(f)?;
                        0
                    }
                    Body::Location(g) => {
                        for v in g.location {
                            f.write_f32(v)?;
                        }
                        f.write_f32(g.yaw)?;
                        if g.group_path_state != 0 {
                            f.write_u8(g.group_path_state)?;
                        }
                        u8::from(g.forced_move) << 3 | u8::from(g.should_face) << 4 | u8::from(g.auto_waypoint) << 5
                    }
                    Body::Patrol(patrol) => {
                        patrol.write(f)?;
                        0
                    }
                    Body::Gather(order) => order.write(f)?,
                    Body::Build(order) => order.write(f)?,
                    Body::Boarding(ref order) => order.write(f)?,
                    Body::Unload { carrier, tiles, range } => {
                        f.write_u32(carrier.raw())?;
                        for (x, y) in tiles {
                            f.write_i32(x)?;
                            f.write_i32(y)?;
                        }
                        f.write_f32(range)?;
                        0
                    }
                    Body::Ground(g) => {
                        for v in g.target {
                            f.write_u32(v)?;
                        }
                        0
                    }
                    Body::Heal { target, location, elapsed } => {
                        f.write_u32(target.raw())?;
                        for v in location {
                            f.write_u32(v)?;
                        }
                        f.write_u32(elapsed)?;
                        0
                    }
                    Body::Attack(a) => a.write(f)?,
                };
                f.write_u8(
                    u8::from(b.is_active)
                        | u8::from(b.b1c) << 1
                        | u8::from(b.b1d) << 2
                        | flags
                        | u8::from(entry.current) << 6
                        | u8::from(entry.active) << 7,
                )?;
            }
        }
        Ok(())
    }

    pub(super) fn read(f: &mut MemoryBuffer, tagged: bool) -> Result<Self> {
        let counter = f.read_u32()?;
        let mut queues = BTreeMap::new();
        for _ in 0..f.read_u32()? {
            let key = (SavedUnitId::new(f.read_u32()?), f.read_u32()? as usize);
            if queues.last_key_value().is_some_and(|(last, _)| *last >= key) {
                return Err(Error::Failed);
            }
            let mut entries = Vec::new();
            for _ in 0..f.read_u32()? {
                let wire_kind = if tagged { f.read_u8()? } else { EEUnitGoalKind::kGoalLocation as u8 };
                let kind = match wire_kind {
                    MEMBER_LOCATION => Some(EEUnitGoalKind::kGoalLocation),
                    PROJECTILE_ATTACK => Some(EEUnitGoalKind::kGoalAttackUnit),
                    kind => EEUnitGoalKind::from_id(kind.into()),
                };
                let id = f.read_u32()?;
                let action = EEUnitActionID::from_id(f.read_u32()?).ok_or(Error::Failed)?;
                let start_time = f.read_u32()?;
                let creation_time = f.read_u32()?;
                let path_attempts = f.read_i32()?;
                let kind = kind.ok_or(Error::Failed)?;
                let (body, flags) = match kind {
                    EEUnitGoalKind::kGoalPatrol => (Body::Patrol(PatrolGoal::read(f)?), f.read_u8()?),
                    EEUnitGoalKind::kGoalExplore => {
                        (Body::Explore(crate::units::explore::Explore::read_checkpoint(f)?), f.read_u8()?)
                    }
                    EEUnitGoalKind::kGoalLocation => {
                        let location = [f.read_f32()?, f.read_f32()?, f.read_f32()?];
                        let yaw = f.read_f32()?;
                        let group_path_state = if wire_kind == MEMBER_LOCATION {
                            match f.read_u8()? {
                                state @ 1..=4 => state,
                                _ => return Err(Error::Failed),
                            }
                        } else {
                            0
                        };
                        let flags = f.read_u8()?;
                        (
                            Body::Location(EeUnitsLocationGoal {
                                location,
                                yaw,
                                forced_move: flags & 8 != 0,
                                should_face: flags & 16 != 0,
                                auto_waypoint: flags & 32 != 0,
                                group_path_state,
                                group_movement: false,
                            }),
                            flags,
                        )
                    }
                    EEUnitGoalKind::kGoalLoadTransport | EEUnitGoalKind::kGoalLoadGarrison => {
                        let (order, flags) = Manifest::read(f)?;
                        (Body::Boarding(order), flags)
                    }
                    EEUnitGoalKind::kGoalUnloadTransport => {
                        let carrier = SavedUnitId::new(f.read_u32()?);
                        let mut tiles = [(0, 0); 3];
                        for tile in &mut tiles {
                            *tile = (f.read_i32()?, f.read_i32()?);
                        }
                        (Body::Unload { carrier, tiles, range: f.read_f32()? }, f.read_u8()?)
                    }
                    EEUnitGoalKind::kGoalBuildRepair => {
                        let (order, flags) = Construction::read(f)?;
                        (Body::Build(order), flags)
                    }
                    EEUnitGoalKind::kGoalGather => {
                        let (order, flags) = GatherOrder::read(f)?;
                        (Body::Gather(order), flags)
                    }
                    EEUnitGoalKind::kGoalAttackGround => {
                        let target = [f.read_u32()?, f.read_u32()?, f.read_u32()?];
                        (Body::Ground(GroundGoal { target }), f.read_u8()?)
                    }
                    EEUnitGoalKind::kGoalHealUnit => {
                        let target = SavedUnitId::new(f.read_u32()?);
                        let location = [f.read_u32()?, f.read_u32()?, f.read_u32()?];
                        let elapsed = f.read_u32()?;
                        (Body::Heal { target, location, elapsed }, f.read_u8()?)
                    }
                    EEUnitGoalKind::kGoalAttackUnit => {
                        let (mut a, flags) = Attack::read(f)?;
                        a.projectile = wire_kind == PROJECTILE_ATTACK;
                        (Body::Attack(a), flags)
                    }
                    _ => return Err(Error::Failed),
                };
                if matches!(
                    kind,
                    EEUnitGoalKind::kGoalExplore
                        | EEUnitGoalKind::kGoalPatrol
                        | EEUnitGoalKind::kGoalAttackGround
                        | EEUnitGoalKind::kGoalHealUnit
                        | EEUnitGoalKind::kGoalUnloadTransport
                ) && flags & 0x38 != 0
                {
                    return Err(Error::Failed);
                }
                let base = GoalBaseSnapshot {
                    id,
                    action,
                    start_time,
                    creation_time,
                    path_attempts,
                    kind,
                    is_active: flags & 1 != 0,
                    b1c: flags & 2 != 0,
                    b1d: flags & 4 != 0,
                };
                entries.push(Entry { base, body, current: flags & 64 != 0, active: flags & 128 != 0 });
            }
            queues.insert(key, entries);
        }
        let saved = Self { counter, queues };
        if !saved.present() || tagged != saved.tagged() {
            return Err(Error::Failed);
        }
        Ok(saved)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queued_patrol_preserves_aliases_and_checks_both_holds_on_restore() {
        let owner = SavedUnitId::new(1);
        let patrol = PatrolGoal { route: 7, target: Some(SavedUnitId::new(2)), forward: false };
        let queue = |order| QueuedGoals {
            counter: 4,
            queues: BTreeMap::from([(
                (owner, 0),
                vec![Entry {
                    base: GoalBaseSnapshot {
                        id: 4,
                        kind: EEUnitGoalKind::kGoalPatrol,
                        is_active: true,
                        action: EEUnitActionID::kActionInvalid,
                        start_time: 0,
                        creation_time: 0,
                        path_attempts: 0,
                        b1c: false,
                        b1d: false,
                    },
                    body: Body::Patrol(order),
                    current: true,
                    active: true,
                }],
            )]),
        };
        let saved = queue(patrol);
        let mut f = MemoryBuffer::new(128, true, 1);
        saved.write(&mut f).unwrap();
        let mut bytes = f.contents().to_vec();
        let decode = |bytes: &[u8]| QueuedGoals::read(&mut MemoryBuffer::over(bytes.into(), 128, true), true);
        let restored = decode(&bytes).unwrap();
        assert_eq!(restored, saved);
        assert_eq!(restored.patrol_goals().collect::<Vec<_>>(), [(owner, patrol)]);
        assert!(queue(PatrolGoal { forward: true, ..patrol }).accepts(&restored));
        assert!(!queue(PatrolGoal { route: 8, ..patrol }).accepts(&restored));
        assert!(!queue(PatrolGoal { target: None, ..patrol }).accepts(&restored));

        // Patrol fields belong to the shared record. Queue flag bits 3..5 are reserved.
        *bytes.last_mut().unwrap() |= 8;
        assert!(decode(&bytes).is_err());
    }
}
