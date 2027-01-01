//! The attack-unit goal whole in Rust (R5b.2, the twelfth round; was `EEUGAttackUnit` 0x21d2f4..0x21e0c1): its state a
//! record by goal object (goal_objects.rs's table), its bodies over the goals' host (goal_objects.rs's `GoalHost`): the
//! constructor's and destructor's attacker counts and references, `SetTarget`, `RetargetGatePart`, `ReplaceUnit`,
//! `GetDestination`, `Suits`, the checksum part, `Save` and `Load` after the base goal's, `RepairPointers`. The trigger
//! test and the step are goals.rs's; the C++ formats the debug and out-of-synch texts.
//!
//! Units are handles. Between `Load` and `RepairPointers` the goal names no unit: `saved` holds the ids that the
//! original kept in the pointers' place (`USavedID`).

use super::goal_objects::{linked_parts, Attacker, GoalCapture, GoalObservation};
use super::goal_objects::{load_point, save_point, AttackActivity};
use super::leaves::FiringPoint;
#[cfg(test)]
use crate::combat::goal_objects::goal_drop;
use crate::combat::goal_objects::GoalHost;
use crate::ids::{GoalId, UnitHandle};
use crate::save_versions::{SaveFeature, SaveVersion};
use crate::unit_ids::EEUnitCategory;
use crate::unit_ids::EEUnitGoalKind;
#[cfg(test)]
use crate::units::goal_obj::read_goal;
use crate::units::goal_obj::{GoalFile, GoalMutation, GoalRecord};
use crate::units::{rec, step::UnitStep};
use crate::world::goal::GoalKind;

/// No unit, in a save.
const NO_ID: u32 = 0xffff_ffff;

/// An attack-unit goal's own state (the original's members).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeCombatAttackGoal {
    /// `location`: the goal's destination (float bits)
    pub location: [u32; 3],
    /// `mAttacker`, `target`
    pub attacker: Option<UnitHandle>,
    pub target: Option<UnitHandle>,
    /// The loaded ids, until RepairPointers finds their units
    pub saved: Option<SavedAttack>,
    /// `mTargetTileX`, `mTargetTileY`: the target's last known tile
    pub tile: [i32; 2],
    /// `mSidestepCount`
    pub sidestep: u32,
    /// `mIsConvert`
    pub convert: u8,
}

/// The saved ids of a loaded attack's units ([`NO_ID`] for none).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SavedAttack {
    pub target: u32,
    pub attacker: u32,
}

pub fn attack_of_for(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: Option<GoalId>,
    sim_world: &crate::World,
) -> EeCombatAttackGoal {
    super::goal_objects::read_goal(owner, goal, |r| r.attack(), sim_world)
}

#[cfg(test)]
pub(crate) fn put(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: Option<GoalId>,
    a: EeCombatAttackGoal,
    sim_world: &mut crate::World,
) {
    crate::combat::goal_objects::set_goal_kind_for(owner, goal, GoalKind::AttackUnit(a), sim_world);
}

pub(super) fn tile(world: &crate::World, unit: Option<UnitHandle>) -> [i32; 2] {
    rec::unit_in(world, unit).map_or([0; 2], |u| u.rts.tile_or_far())
}

fn retain(world: &mut crate::World, unit: Option<UnitHandle>) {
    if let Some(key) = world.units().id_of_handle(unit) {
        UnitStep::retained(world, key).retain();
    }
}

impl EeCombatAttackGoal {
    fn publish(self, world: &mut crate::World, goal: Option<GoalId>) {
        world.goals_mut().replace_kind_state(goal, Some(GoalKind::AttackUnit(self)));
    }

    fn retain_target(&mut self, world: &mut crate::World) {
        if self.target.is_none() {
            self.tile = [crate::world::unit_fields::EeUnitsRtsUnitFields::OFF_MAP; 2];
        } else {
            retain(world, self.target);
            self.tile = tile(world, self.target);
        }
    }
}

struct StartAttack {
    goal: Option<GoalId>,
    state: EeCombatAttackGoal,
}

impl StartAttack {
    fn new(goal: Option<GoalId>, attacker: Option<UnitHandle>, target: Option<UnitHandle>, convert: bool) -> Self {
        let state = EeCombatAttackGoal { attacker, target, convert: u8::from(convert), ..Default::default() };
        Self { goal, state }
    }
}

impl GoalMutation for StartAttack {
    type Pending = ();

    fn prepare_in(self, w: &mut crate::World) {
        let mut a = self.state;
        let original = a.target;
        if rec::unit_in(w, original).is_some_and(|u| u.rts.tile_node.is_some()) {
            let complex = rec::complex_of(w, original);
            let flags = Attacker::read(w, a.attacker);
            if a.attacker.is_some() && !flags.human && !flags.projectile {
                if let Some(u) = rec::unit_mut_in(w, complex) {
                    u.complex.num_attackers = u.complex.num_attackers.wrapping_add(1);
                }
            }
            if !flags.priest && rec::unit_in(w, complex).is_some_and(|u| linked_parts(w, u) == 1) {
                a.target = crate::units::uu_spots::attack_part_in(w, a.attacker, complex);
            }
        }
        a.retain_target(w);
        let t = tile(w, original);
        a.location = [(t[0] as f32 + 0.5).to_bits(), (t[1] as f32 + 0.5).to_bits(), 0];
        if a.attacker.is_some() && a.target.is_some() {
            AttackActivity::Start.apply(w, a.attacker, a.target);
        }
        a.publish(w, self.goal);
    }
}

/// The destination follows the original target and the holder follows its part.
pub fn create<H: GoalHost>(
    h: &mut H,
    goal: Option<GoalId>,
    attacker: Option<UnitHandle>,
    target: Option<UnitHandle>,
    convert: bool,
    sim_world: &mut crate::World,
) {
    StartAttack::new(goal, attacker, target, convert).commit_for(h.session(), sim_world);
}

/// Construction and copying both start a fresh attack in the goal's arena.
pub(crate) fn create_in(
    w: &mut crate::World,
    goal: GoalId,
    attacker: Option<UnitHandle>,
    target: Option<UnitHandle>,
    convert: bool,
) {
    StartAttack::new(Some(goal), attacker, target, convert).prepare_in(w);
}

/// The empty goal of the load (`EEUGAttackUnit(inArg)`: no target, no sidestep; the rest as the load reads it).
#[cfg(test)]
pub fn create_empty(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: Option<GoalId>,
    sim_world: &mut crate::World,
) {
    put(owner, goal, EeCombatAttackGoal::default(), sim_world);
}

/// Stop the attack before releasing the old target. The body remains
/// visible until its last holder has finished retiring the unit.
pub(super) fn end_attack(w: &mut crate::World, goal: Option<GoalId>) -> Option<UnitHandle> {
    let a = GoalRecord::in_world(w, goal).attack();
    if a.attacker.is_some() && a.target.is_some() {
        AttackActivity::End.apply(w, a.attacker, a.target);
        let flags = Attacker::read(w, a.attacker);
        if !flags.human && !flags.projectile {
            let complex = rec::complex_of(w, a.target);
            if let Some(u) = rec::unit_mut_in(w, complex) {
                u.complex.num_attackers = u.complex.num_attackers.saturating_sub(1);
            }
        }
    }
    a.target
}

/// Leave the goal visible through the last dereference of its target.
pub fn destroy<H: GoalHost>(h: &mut H, goal: Option<GoalId>, sim_world: &mut crate::World) {
    super::goal_objects::GoalPatch::EndAttack(goal).run(h.session(), sim_world);
}

#[cfg(not(test))]
fn verify_target(world: &crate::World, attacker: Option<UnitHandle>, target: Option<UnitHandle>) {
    let (valid, weapon) = rec::unit_and_class_in(world, target)
        .map(|(_, class)| {
            let Some(class) = class else { return (false, -1) };
            let input =
                crate::units::uh_body::targetable_input(world, attacker, crate::world::ClassView::from_class(class));
            (crate::combat::leaves::targetable(&input), class.fields.weapon)
        })
        .unwrap_or((false, -1));
    if !valid {
        ee_base::error::verify("EEUnitAI.cpp", 729, "ee_units_uu_targetable(inA, target->GetClass(), 0) != 0");
    }
    const WEAPON_TOTAL: i32 = 6;
    if !(0..WEAPON_TOTAL).contains(&weapon) {
        ee_base::error::verify("EEUnitAI.cpp", 730, "weapon >= 0 && weapon < keeucwTotal");
    }
}

pub(super) enum TargetChange {
    Attacker(Option<UnitHandle>),
    Set(Option<UnitHandle>),
    GatePart,
    Replace { old: Option<UnitHandle>, new: Option<UnitHandle> },
}

/// The old goal stays published if releasing the last holder calls unit cleanup.
pub(super) struct TargetCommit {
    goal: Option<GoalId>,
    state: EeCombatAttackGoal,
    update_tile: bool,
}

impl GoalMutation for TargetCommit {
    type Pending = ();
    fn prepare_in(mut self, w: &mut crate::World) {
        if self.update_tile {
            #[cfg(not(test))]
            if self.state.target.is_some() {
                verify_target(w, self.state.attacker, self.state.target);
            }
            self.state.retain_target(w);
        } else {
            // ReplaceUnit preserves the last known tile, even for a moved target.
            retain(w, self.state.target);
        }
        self.state.publish(w, self.goal);
    }
}

impl TargetChange {
    pub(super) fn resolve(
        self,
        w: &mut crate::World,
        goal: Option<GoalId>,
    ) -> Option<(Option<UnitHandle>, TargetCommit)> {
        let mut state = GoalRecord::in_world(w, goal).attack();
        let (next, update_tile) = match self {
            Self::Attacker(attacker) => {
                state.attacker = attacker;
                w.goals_mut().set_kind_state(goal, GoalKind::AttackUnit(state));
                return None;
            }
            TargetChange::Set(target) => (target, true),
            TargetChange::GatePart => {
                let (_, class) = rec::unit_and_class_in(w, state.target)?;
                if class?.fields.category != EEUnitCategory::kUnitCategoryGate {
                    return None;
                }
                let complex = rec::complex_of(w, state.target);
                let part = crate::units::uu_spots::attack_part_in(w, state.attacker, complex);
                (part, true)
            }
            TargetChange::Replace { old, new } => {
                if old == state.attacker {
                    state.attacker = new;
                    state.publish(w, goal);
                    return None;
                }
                if state.target.is_none() || old.is_none() || rec::complex_of(w, state.target) != old {
                    return None;
                }
                (new, false)
            }
        };
        let old = state.target;
        state.target = next;
        Some((old, TargetCommit { goal, state, update_tile }))
    }

    fn apply(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        goal: Option<GoalId>,
        sim_world: &mut crate::World,
    ) {
        super::goal_objects::GoalPatch::Target { goal, change: self }.run(owner, sim_world);
    }
}

pub fn set_target<H: GoalHost>(
    h: &mut H,
    goal: Option<GoalId>,
    target: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    TargetChange::Set(target).apply(h.session(), goal, sim_world);
}

/// `RetargetGatePart`: a gate target becomes the part `EEGetAttackPart` gives.
pub fn retarget_gate_part<H: GoalHost>(h: &mut H, goal: Option<GoalId>, sim_world: &mut crate::World) {
    TargetChange::GatePart.apply(h.session(), goal, sim_world);
}

struct UpdateDestination {
    goal: Option<GoalId>,
    kind: EEUnitGoalKind,
    unit: Option<UnitHandle>,
    location: [u32; 3],
}

impl GoalMutation for (UpdateDestination, FiringPoint) {
    type Pending = ([u32; 3], GoalObservation);
    fn prepare_in(self, w: &mut crate::World) -> Self::Pending {
        let (mut update, point) = self;
        update.location = point.resolve(w, update.location);
        (update.location, update.publish(w))
    }
}

impl UpdateDestination {
    fn publish(self, w: &mut crate::World) -> GoalObservation {
        let mut a = GoalRecord::in_world(w, self.goal).attack();
        a.location = self.location;
        a.tile = tile(w, a.target);
        a.publish(w, self.goal);
        #[cfg(not(test))]
        if let Some(key) = w.units().id_of_handle(self.unit) {
            UnitStep::retained(w, key).reserve_destination(self.location.map(f32::from_bits));
        }
        let grouped =
            crate::world::UnitView::from_world_handle(w, self.unit).is_some_and(|u| u.active_group_id().is_some());
        GoalRecord::in_world(w, self.goal).observe(
            self.unit,
            a.target,
            GoalCapture::Destination { kind: self.kind, grouped, point: self.location, tile: a.tile },
        )
    }
}

/// `ReplaceUnit(old, new)`: the attacker, or a target whose complex unit is the old unit (the reference moved).
pub fn replace_unit<H: GoalHost>(
    h: &mut H,
    goal: Option<GoalId>,
    old: Option<UnitHandle>,
    new: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    TargetChange::Replace { old, new }.apply(h.session(), goal, sim_world);
}

/// Velocity comes from the parent complex unit. Prediction uses the stored
/// combat target itself, which can be a separate part with its own transform.
struct PlanDestination(UpdateDestination);

enum Destination {
    Lead([u32; 3], GoalObservation),
    Firing {
        attacker: Option<UnitHandle>,
        target: Option<UnitHandle>,
        #[cfg(not(test))]
        trace: super::captured::FormulaTrace,
        #[cfg(not(test))]
        reach: (Option<UnitHandle>, super::leaves::ReachSample),
    },
}

impl GoalMutation for PlanDestination {
    type Pending = Destination;
    fn prepare_in(self, world: &mut crate::World) -> Destination {
        let mut update = self.0;
        let a = GoalRecord::in_world(world, update.goal).attack();
        let moving = rec::UnitKey::ComplexOf(a.target).resolve(world).is_some_and(|(_, u)| u.complex.velocity > 0.);
        let complex = super::reads::stored_complex(world, a.target).unwrap_or_else(|| rec::complex_of(world, a.target));
        if moving {
            let [x, y, z] = update.location.map(f32::from_bits);
            let mut point = ee_base::math::types::Ge3DPoint::new(x, y, z);
            super::leaves::lead_position(world, a.attacker, complex, &mut point);
            update.location = [point.x, point.y, point.z].map(f32::to_bits);
            return Destination::Lead(update.location, update.publish(world));
        }
        Destination::Firing {
            attacker: a.attacker,
            target: a.target,
            #[cfg(not(test))]
            trace: super::captured::FormulaTrace::for_session(&world.shared),
            #[cfg(not(test))]
            reach: (
                complex,
                super::leaves::ReachSample::read(world, a.attacker, a.target, super::leaves::ReachUse::FiringPosition),
            ),
        }
    }
}

/// `GetDestination(inUnit, out)`: a lead position on a moving target, else a firing position (both for the goal's
/// attacker) on the caller's point `inout` (the positions may leave parts of it); kept as the goal's location with the
/// target's tile; the unit's group told. Returns the point and capture to emit after the caller copies the point.
pub(super) fn destination<H: GoalHost>(
    h: &mut H,
    (goal, kind): (Option<GoalId>, EEUnitGoalKind),
    unit: Option<UnitHandle>,
    inout: [u32; 3],
    sim_world: &mut crate::World,
) -> ([u32; 3], GoalObservation) {
    let result =
        PlanDestination(UpdateDestination { goal, kind, unit, location: inout }).commit_for(h.session(), sim_world);
    let (out, capture) = match result {
        Destination::Lead(point, observation) => (point, observation),
        Destination::Firing {
            attacker,
            target,
            #[cfg(not(test))]
            trace,
            #[cfg(not(test))]
            reach,
        } => {
            // Range checks, wall spots and retargeting can change the goal.
            // Publish against its current state only after those calls finish.
            #[cfg(not(test))]
            let (point, source) = super::cg_context::with_stored_query_for(h.session(), attacker, None, |host| {
                let [x, y, z] = inout.map(f32::from_bits);
                let mut point = ee_base::math::types::Ge3DPoint::new(x, y, z);
                // The reach sample was read before this query existed. Carry its session trace too.
                host.trace = Some(trace);
                let source = super::leaves::firing_position(host, attacker, target, reach, &mut point, sim_world);
                ([point.x, point.y, point.z], source)
            });
            #[cfg(test)]
            let (point, source) = {
                let mut point = inout.map(f32::from_bits);
                h.firing_position(attacker, target, &mut point, sim_world);
                (point, FiringPoint::Ready)
            };
            let out = point.map(f32::to_bits);
            (UpdateDestination { goal, kind, unit, location: out }, source).commit_for(h.session(), sim_world)
        }
    };
    #[cfg(test)]
    h.tell_group(unit, out);
    (out, capture)
}

/// IDs and target health must describe the same generation as the goal.
/// A missing handle contributes zero to the checksum and NO_ID to the file.
pub(super) struct AttackSnapshot {
    state: EeCombatAttackGoal,
    target: Option<u32>,
    attacker: Option<u32>,
    alive: bool,
}

impl AttackSnapshot {
    pub(super) fn from_record(record: GoalRecord<'_>) -> Self {
        let state = record.attack();
        let target = rec::unit_in(record.world, state.target);
        let attacker = rec::unit_in(record.world, state.attacker);
        Self {
            state,
            target: state.target.is_some().then(|| target.map_or(0, |u| u.rts.unit_id)),
            attacker: state.attacker.is_some().then(|| attacker.map_or(0, |u| u.rts.unit_id)),
            alive: target.is_some_and(|u| u.unit.hit_points > 0),
        }
    }
}

/// The checksum's own part: the location's raw bits, the attacker's and target's ids, the target's last tile.
#[cfg(test)]
pub fn checksum<H: GoalHost>(h: &mut H, goal: Option<GoalId>, sim_world: &crate::World) -> i32 {
    read_goal(h.session(), goal, checksum_in, sim_world)
}

pub(super) fn checksum_in(record: GoalRecord<'_>) -> i32 {
    let AttackSnapshot { state, target, attacker, .. } = AttackSnapshot::from_record(record);
    let mut sum = target.unwrap_or_default().wrapping_add(attacker.unwrap_or_default());
    for bits in state.location {
        sum = sum.wrapping_add(bits);
    }
    (sum as i32).wrapping_add(state.tile[0].wrapping_add(state.tile[1]))
}

/// Keep the target's id while it is alive. Files with goal ghosts
/// also retain a dying target. Live state adds the destination and
/// sidestep count after the two ids, last tile and convert flag.
pub(super) fn save_snapshot<H: GoalHost>(h: &mut H, snapshot: AttackSnapshot, version: SaveVersion) -> i32 {
    let AttackSnapshot { state: a, target, attacker, alive } = snapshot;
    let id = if version.has(SaveFeature::GoalGhosts) || alive { target.unwrap_or(NO_ID) } else { NO_ID };
    let mut r = h.file().write_u32(id);
    if r != 0 {
        return r;
    }
    r = h.file().write_u32(attacker.unwrap_or(NO_ID));
    if r != 0 {
        return r;
    }
    let mut file = h.file();
    for coord in a.tile {
        r = file.write_i32(coord);
        if r != 0 {
            return r;
        }
    }
    r = file.write_bool(a.convert != 0);
    if r == 0 && version.has(SaveFeature::LiveState) {
        r = save_point(&mut file, a.location);
        if r == 0 {
            r = file.write_u32(a.sidestep);
        }
    }
    r
}

/// `Load`'s own part after the base goal's (version `major`.`minor`): the target's and attacker's saved ids, the
/// target's last tile, the convert flag (from 0.238), with the live state the destination and the sidestep count. A
/// failed read keeps what was read before it; the first error is answered.
pub(super) fn load_snapshot<H: GoalHost>(
    h: &mut H,
    goal: Option<GoalId>,
    mut a: EeCombatAttackGoal,
    version: SaveVersion,
    sim_world: &mut crate::World,
) -> i32 {
    let result = 'read: {
        let mut file = h.file();
        let mut id = 0;
        let r = file.read_u32(&mut id);
        if r != 0 {
            break 'read r;
        }
        (a.target, a.attacker) = (None, None);
        let saved = a.saved.insert(SavedAttack { target: id, attacker: 0 });
        let r = file.read_u32(&mut saved.attacker);
        if r != 0 {
            break 'read r;
        }
        for coord in &mut a.tile {
            let r = file.read_i32(coord);
            if r != 0 {
                break 'read r;
            }
        }
        let mut r = 0;
        if version < SaveVersion::minor(0xee) {
            a.convert = 0;
        } else {
            let mut convert = a.convert != 0;
            r = file.read_bool(&mut convert);
            a.convert = u8::from(convert);
        }
        if r == 0 && version.has(SaveFeature::LiveState) {
            r = load_point(&mut file, &mut a.location);
            if r == 0 {
                r = file.read_u32(&mut a.sidestep);
            }
        }
        r
    };
    crate::combat::goal_objects::set_goal_kind_for(h.session(), goal, GoalKind::AttackUnit(a), sim_world);
    result
}

#[derive(Clone, Copy)]
pub(crate) struct RestoreAttack {
    pub(crate) goal: Option<GoalId>,
    pub(crate) live: bool,
}

impl RestoreAttack {
    /// Finish after resolving the target. The attacker is still a saved ID.
    pub(crate) fn publish(self, w: &mut crate::World, mut a: EeCombatAttackGoal) -> i32 {
        let saved = a.saved.take().unwrap_or_default();
        if a.target.is_none() {
            a.attacker = None;
            a.publish(w, self.goal);
            return 3;
        }
        retain(w, a.target);
        if a.tile == [0, 0] {
            a.tile = tile(w, a.target);
        }
        let id = saved.attacker;
        a.attacker = (id != NO_ID).then(|| crate::units::ffi::UnitLookup::Live.resolve_in(w, id)).flatten();
        AttackActivity::Restore { live: self.live }.apply(w, a.attacker, a.target);
        a.publish(w, self.goal);
        0
    }
}

pub(crate) enum RepairResult {
    Done(i32),
    Create(crate::units::world_save::GhostInit, EeCombatAttackGoal),
}

impl GoalMutation for RestoreAttack {
    type Pending = RepairResult;
    fn prepare_in(self, w: &mut crate::World) -> Self::Pending {
        use crate::units::world_save::GhostRequest;
        let mut attack = GoalRecord::in_world(w, self.goal).attack();
        let id = attack.saved.unwrap_or_default().target;
        attack.target = if id == NO_ID {
            None
        } else {
            match crate::units::world_save::attack_target_in(w, id) {
                GhostRequest::Ready(ghost) => ghost.unit,
                GhostRequest::Create(init) => return RepairResult::Create(init, attack),
            }
        };
        RepairResult::Done(self.publish(w, attack))
    }
}

/// A complex ghost must be constructed between reading and publishing
/// the order. The pending attack keeps the saved attacker across that call.
struct RepairAttack {
    restore: RestoreAttack,
    created: Option<(crate::units::world_save::GhostInit, EeCombatAttackGoal, UnitHandle)>,
}

impl GoalMutation for RepairAttack {
    type Pending = RepairResult;
    fn prepare_in(self, world: &mut crate::World) -> RepairResult {
        let Some((init, mut attack, unit)) = self.created else {
            return self.restore.prepare_in(world);
        };
        attack.target = init.finish_attack(world, unit);
        RepairResult::Done(self.restore.publish(world, attack))
    }
}

pub fn repair<H: GoalHost>(h: &mut H, goal: Option<GoalId>, live: bool, sim_world: &mut crate::World) -> i32 {
    let restore = RestoreAttack { goal, live };
    let mut created = None;
    loop {
        let repair = RepairAttack { restore, created };
        match repair.commit_for(h.session(), sim_world) {
            RepairResult::Done(status) => return status,
            RepairResult::Create(init, attack) => {
                #[cfg(not(test))]
                let unit = crate::units::u12a_small::game::create_unit(h.session(), sim_world);
                #[cfg(test)]
                let unit = {
                    let unit = Box::new(crate::world::Unit::new(true));
                    sim_world.units_mut().insert(unit, false).1
                };
                created = Some((init, attack, unit));
            }
        }
    }
}

pub fn set_attacker(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: Option<GoalId>,
    attacker: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    TargetChange::Attacker(attacker).apply(owner, goal, sim_world);
}

/// Whether `unit` is carrying out a player's explicit attack on a living
/// target. A crowd around that target must not end the order: the unit keeps
/// looking for a gap. Targets that a unit picked itself, and the units of
/// computer players, keep the attempt limits.
pub(crate) fn obeys_attack_order(world: &crate::World, unit: Option<UnitHandle>, goal: Option<GoalId>) -> bool {
    let ordered = || {
        let u = world.units().get_by_handle(unit)?;
        let order = world.goals().get(goal?)?;
        let GoalKind::AttackUnit(attack) = &order.state else { return None };
        let target = world.units().get_by_handle(attack.target)?;
        Some(
            order.b1c
                && u.complex.goal_state == goal
                && world.player(u.rts.player?)?.is_human()
                && target.unit.hit_points > 0,
        )
    };
    ordered().unwrap_or(false)
}

/// A completed detour also charges eight attempts to the path goal.
#[derive(Clone, Copy)]
pub enum Sidestep {
    Reset,
    Blocked,
    Completed { path: Option<GoalId> },
}

impl crate::units::goal_obj::GoalMutation for (Option<GoalId>, Sidestep) {
    type Pending = ();

    fn prepare_in(self, world: &mut crate::World) {
        self.1.apply_in(world, self.0);
    }
}

impl Sidestep {
    pub(crate) fn apply_in(self, world: &mut crate::World, attack: Option<GoalId>) {
        // Resolve the attack after charging the path. The handles can alias.
        if let Self::Completed { path } = self {
            crate::units::goal_obj::goal_add_path_attempts_in(world, path, 8);
        }
        let goals = world.goals_mut();
        let mut state = match goals.kind_state(attack) {
            Some(GoalKind::AttackUnit(r)) => *r,
            _ => EeCombatAttackGoal::default(),
        };
        state.sidestep = match self {
            Self::Reset => 0,
            Self::Blocked => 1,
            Self::Completed { .. } => state.sidestep.wrapping_add(1),
        };
        goals.set_kind_state(attack, GoalKind::AttackUnit(state));
    }
}

#[cfg(test)]
#[path = "goal_attack_tests.rs"]
mod tests;
