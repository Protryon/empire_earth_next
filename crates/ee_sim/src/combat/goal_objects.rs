//! Simulation host and record access for attack and heal goals.
use crate::combat::goals::CombatGoal;
use crate::ids::{GoalId, PlayerHandle, UnitHandle};
use crate::units::goal_obj::{GoalFile, GoalMutation};
use crate::units::rec;
use crate::units::rust_goal::{GoalHost as UnitGoalHost, OpHost};
use crate::world::goal::GoalKind;
use crate::world::UnitView;

/// `kActionInitialAttackState` (ee/EEUnitAction.h).
pub const ACTION_INITIAL_ATTACK_STATE: i64 = 2016;
/// `kActionCheckRange`: the attack goals' first action.
pub const ACTION_CHECK_RANGE: i32 = 2013;

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Attacker {
    pub human: bool,
    pub projectile: bool,
    pub priest: bool,
}

impl Attacker {
    pub(super) fn read(w: &crate::World, unit: Option<UnitHandle>) -> Self {
        use crate::units::player_kind::{kind_of, EeUnitsPlayerKindTag};
        let Some((u, Some(class))) = rec::unit_and_class_in(w, UnitHandle::opt_u64(unit)) else {
            return Self::default();
        };
        let player = u.rts.mPlayer.and_then(|id| w.player_key(id));
        Self {
            human: kind_of(w, player) == EeUnitsPlayerKindTag::Human,
            projectile: class.fields.mIsProjectile,
            priest: matches!(class.fields.mCategory, 0xd | 0xe | 0x1a | 0x1e),
        }
    }
}

/// Values recorded after a goal call. Keep signed tiles and raw float bits
/// separate until the final little-endian capture record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GoalCapture {
    Destination { kind: u8, grouped: bool, point: [u32; 3], tile: [i32; 2] },
    Suits { kind: u8, result: bool, point: [u32; 3] },
    HealWork { elapsed: u32 },
}

impl GoalCapture {
    fn emit(self, [unit, target]: [u32; 2], hp: i32, fold: impl FnOnce(crate::combat::capture_fold::Batch, &[u8])) {
        use crate::combat::capture_fold::Batch;

        let words = match self {
            Self::Destination { kind, grouped, point: [x, y, z], tile: [tx, ty] } => {
                [1, u32::from(kind), unit, target, u32::from(grouped), x, y, z, tx as u32, ty as u32]
            }
            Self::Suits { kind, result, point: [x, y, z] } => {
                [2, u32::from(kind), unit, target, u32::from(result), x, y, z, 0, 0]
            }
            Self::HealWork { elapsed } => {
                let words = [6, unit, target, hp as u32, elapsed];
                return fold(Batch::Shots, words.map(u32::to_le_bytes).as_flattened());
            }
        };
        fold(Batch::GoalObjects, words.map(u32::to_le_bytes).as_flattened());
    }
}

/// Count an attack on its owning player. Old saves also counted attacks
/// on animals. Restoring live counters must not initiate combat a second time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttackActivity {
    Start,
    Restore { live: bool },
    End,
}

impl AttackActivity {
    pub(crate) fn counts(self, family: u32) -> bool {
        self == Self::Restore { live: false } || family != super::goal_attack::FAMILY_ANIMAL
    }

    pub(crate) fn apply(self, world: &mut crate::World, actor: Option<UnitHandle>, target: Option<UnitHandle>) {
        let Some(attacker) = world.units().id_of_handle(actor) else { return };
        let family = world
            .units()
            .get_by_handle(target)
            .and_then(|u| world.class(u.unit.mUnitClass?))
            .map_or(0, |c| c.fields.mFamily);
        if !self.counts(family) {
            return;
        }
        let Some(player) =
            UnitView::from_world_id(world, attacker).and_then(|u| u.player_in(world)).map(|p| p.handle())
        else {
            return;
        };
        crate::units::player::with_player_mut_in(
            world,
            crate::units::player::PlayerLookup::SlotOf(PlayerHandle::from_u64(player)),
            |pl| {
                if self == Self::End {
                    pl.fields.mNumAttacks = pl.fields.mNumAttacks.wrapping_sub(1);
                    if pl.fields.mNumAttacks == 0 {
                        pl.saved.mCombatState = 1;
                    }
                } else {
                    if pl.fields.mNumAttacks == 0 && self != (Self::Restore { live: true }) {
                        pl.saved.mCombatState = 2;
                    }
                    pl.fields.mNumAttacks = pl.fields.mNumAttacks.wrapping_add(1);
                }
            },
        );
    }
}

/// Combat goal operations supplied by the simulation or a test host.
pub trait GoalHost {
    fn session(&self) -> &dyn crate::world::game_hooks::GameWorld;

    fn file(&mut self) -> impl GoalFile + '_;
    #[cfg(test)]
    fn capture(&mut self, unit: Option<UnitHandle>, target: Option<UnitHandle>, sample: GoalCapture) {
        panic!("unexpected combat capture {unit:?} {target:?} {sample:?}")
    }
    fn step(&mut self, kind: CombatGoal, unit: Option<UnitHandle>, goal: Option<GoalId>, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        {
            use crate::combat::cg_goal::game::{step_for_owner, GoalStepCall};
            step_for_owner(self.session(), GoalStepCall { kind, unit, goal }, sim_world);
        }
        #[cfg(test)]
        panic!("unexpected step {kind:?} {unit:?} {goal:?}")
    }
    fn evaluate(
        &mut self,
        kind: CombatGoal,
        unit: Option<UnitHandle>,
        event: u32,
        goal: Option<GoalId>,
        sim_world: &mut crate::World,
    ) -> i32 {
        #[cfg(not(test))]
        {
            use crate::combat::cg_goal::game::{condition_for_owner, GoalConditionCall};
            condition_for_owner(self.session(), GoalConditionCall { kind, unit, event, goal, class: None }, sim_world)
        }
        #[cfg(test)]
        panic!("unexpected condition {kind:?} {unit:?} {event} {goal:?}")
    }
    // These three text-only requests used to fall through the live host
    // unanswered. Keep the zeros in dumps and debug strings. Gameplay uses
    // the actual goal and unit records.
    fn text_id(&mut self, _unit: Option<UnitHandle>, _world: &crate::World) -> u32 {
        0
    }
    fn text_tile(&mut self, _unit: Option<UnitHandle>) -> (i32, i32) {
        (0, 0)
    }
    fn text_health(&mut self, _unit: Option<UnitHandle>) -> i32 {
        0
    }

    #[cfg(test)]
    fn location(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> [u32; 3] {
        rec::with_unit_in(
            self.session(),
            unit,
            |u| {
                let at = &u.physical_model.location;
                [at.x(), at.y(), at.z()].map(f32::to_bits)
            },
            sim_world,
        )
        .unwrap_or_default()
    }
    #[cfg(test)]
    fn firing_position(
        &mut self,
        attacker: Option<UnitHandle>,
        target: Option<UnitHandle>,
        point: &mut [f32; 3],
        _sim_world: &mut crate::World,
    ) {
        panic!("unexpected firing position {attacker:?} {target:?} {point:?}")
    }
    fn can_reach(&mut self, unit: Option<UnitHandle>, tile: [i32; 2], sim_world: &mut crate::World) -> bool {
        #[cfg(not(test))]
        return crate::units::cu_world::can_reach_tile(
            &mut crate::units::cu_body::game::Game::for_owner(self.session()),
            unit,
            tile[0].into(),
            tile[1].into(),
            sim_world,
        );
        #[cfg(test)]
        panic!("unexpected reach {unit:?} {tile:?}")
    }
    fn release_heal_effect(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        crate::units::cu_small::release_heal_effect(
            &mut crate::units::cu_body::game::Game::for_owner(self.session()),
            unit,
            sim_world,
        );
        #[cfg(test)]
        panic!("unexpected heal release {unit:?}")
    }
    #[cfg(not(test))]
    fn unit_host(&self) -> OpHost<'_>;
    #[cfg(test)]
    fn unit_host(&self) -> OpHost<'_> {
        panic!("expected a live unit host")
    }
    fn dereference(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        if let Some(unit) = unit {
            self.unit_host().dereference(unit, sim_world);
        }
    }
    fn start_attack(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        let unit = unit.expect("the attacker's unit");
        self.unit_host().start_action(unit, ACTION_INITIAL_ATTACK_STATE, sim_world);
    }
    fn set_hit_points(&mut self, unit: Option<UnitHandle>, hp: i32, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        crate::units::eu_body::game::set_hit_points_in(
            self.session(),
            UnitHandle::opt_u64(unit),
            i64::from(hp),
            sim_world,
        );
        #[cfg(test)]
        let _ = (self.unit_host(), unit, hp);
    }
    #[cfg(test)]
    fn tell_group(&mut self, unit: Option<UnitHandle>, point: [u32; 3]) {
        panic!("unexpected notification for unit {unit:?} at {point:?}");
    }
    /// Collect the class and health facts printed on the same debug line.
    fn description(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> (String, i32) {
        rec::with_unit_and_class_in(
            self.session(),
            unit,
            |w, u, class| {
                let name = class.map(|c| c.name_str().to_owned()).unwrap_or_default();
                let max =
                    w.upgrade(crate::ids::StatsHandle::opt_u64(u.unit.mStats)).map_or(0, |s| s.fields.mMaxHitPoints);
                (name, max)
            },
            sim_world,
        )
        .unwrap_or_default()
    }
}

/// The common goal I/O block (`EeUnitsGoalIo`: same type, no mirror mismatch).
pub type EeCombatGoalIo = crate::units::rust_goal::EeUnitsGoalIo;

/// The common goal host (`EeUnitsGoalHost`: same type, no mirror mismatch).
pub type EeCombatGoalTable = crate::units::rust_goal::EeUnitsGoalHost;

/// The combat adapter borrows the goal's file and text context.
pub struct TableHost<'a>(pub &'a EeCombatGoalTable, pub &'a dyn crate::world::game_hooks::GameWorld);

/// The original checks for an open file before each float transfer.
pub(crate) fn save_point(file: &mut impl GoalFile, point: [u32; 3]) -> i32 {
    for bits in point {
        if !file.is_open() {
            return 4;
        }
        let status = file.write_f32(f32::from_bits(bits));
        if status != 0 {
            return status;
        }
    }
    0
}

/// Keep partial reads, including a value written by a failing transfer.
pub(crate) fn load_point(file: &mut impl GoalFile, point: &mut [u32; 3]) -> i32 {
    for bits in point {
        if !file.is_open() {
            return 4;
        }
        let mut value = f32::from_bits(*bits);
        let status = file.read_f32(&mut value);
        *bits = value.to_bits();
        if status != 0 {
            return status;
        }
    }
    0
}

/// Resolve both links in one snapshot. A stale arena id is not a live part.
pub(super) fn linked_parts(w: &crate::World, u: &crate::world::Unit) -> u8 {
    u8::from(w.units().key_of_opt(u.complex.mNextPart).is_some())
        | (u8::from(w.units().key_of_opt(u.complex.mPreviousPart).is_some()) << 1)
}

impl GoalHost for TableHost<'_> {
    fn session(&self) -> &dyn crate::world::game_hooks::GameWorld {
        self.1
    }

    fn file(&mut self) -> impl GoalFile + '_ {
        self.0.context.file
    }
    fn unit_host(&self) -> OpHost<'_> {
        OpHost::with_owner(self.0, self.1)
    }
}

// ---- the records

/// An attack-ground goal: `mTarget`, the point attacked (float bits).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GroundGoal {
    pub target: [u32; 3],
}

fn bits(p: [f32; 3]) -> [u32; 3] {
    [p[0].to_bits(), p[1].to_bits(), p[2].to_bits()]
}

impl GroundGoal {
    #[cfg(test)]
    pub(super) fn read(w: &crate::World, goal: Option<GoalId>) -> Self {
        GoalRecord::in_world(w, goal).ground()
    }

    pub(super) fn point(self) -> ee_base::math::types::Ge3DPoint {
        let [x, y, z] = self.target.map(f32::from_bits);
        ee_base::math::types::Ge3DPoint { x, y, z }
    }

    /// The out-of-sync checksum sums the raw bits of the coordinates.
    pub(super) fn checksum(self) -> i32 {
        let [x, y, z] = self.target;
        z.wrapping_add(x.wrapping_add(y)) as i32
    }
}

#[cfg(not(test))]
struct RecordedGoal {
    recording: std::sync::Arc<crate::app::capture::Recording>,
    ids: [u32; 2],
    hp: i32,
}

/// The post-action facts are sampled with the goal, including when a callback
/// replaced the target. Recording takes place after releasing the arena.
pub(super) struct GoalObservation {
    sample: GoalCapture,
    #[cfg(not(test))]
    facts: Option<RecordedGoal>,
    #[cfg(test)]
    handles: [Option<UnitHandle>; 2],
}

impl GoalObservation {
    pub(super) fn commit(self, _host: &mut impl GoalHost) {
        #[cfg(not(test))]
        if let Some(RecordedGoal { recording, ids, hp }) = self.facts {
            self.sample.emit(ids, hp, |which, data| recording.fold_combat(which, data));
        }
        #[cfg(test)]
        _host.capture(self.handles[0], self.handles[1], self.sample);
    }
}

pub(super) use crate::units::goal_obj::{read_goal, GoalRecord};

impl GoalRecord<'_> {
    pub(crate) fn attack(self) -> super::goal_attack::EeCombatAttackGoal {
        match self.kind {
            Some(GoalKind::AttackUnit(x)) => *x,
            _ => Default::default(),
        }
    }

    pub(super) fn observe(
        self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        sample: GoalCapture,
    ) -> GoalObservation {
        #[cfg(not(test))]
        let facts = self.world.shared.recording.active().then(|| {
            let u = self.world.units().get_by_handle(unit);
            let t = self.world.units().get_by_handle(target);
            RecordedGoal {
                recording: self.world.shared.recording.clone(),
                ids: [u.map_or(0, |u| u.rts.mUnitID), t.map_or(0, |u| u.rts.mUnitID)],
                hp: t.map_or(0, |u| u.unit.mHitPoints),
            }
        });
        GoalObservation {
            sample,
            #[cfg(not(test))]
            facts,
            #[cfg(test)]
            handles: [unit, target],
        }
    }

    pub(super) fn target(self, kind: CombatGoal, unit: Option<UnitHandle>) -> Option<UnitHandle> {
        match kind {
            CombatGoal::AttackUnit => self.attack().target,
            CombatGoal::Heal => self.heal().target,
            CombatGoal::AttackGround => None,
            CombatGoal::Missile | CombatGoal::Projectile | CombatGoal::Torpedo => {
                super::cg_query::shot_target_in(self.world, unit)
            }
        }
    }

    pub(super) fn has_projectile(self, unit: Option<UnitHandle>) -> bool {
        let w = self.world;
        UnitView::from_world_handle(w, unit)
            .and_then(|u| u.class_in(w))
            .and_then(|c| c.unit_class().links.mProjectileClass)
            .is_some_and(|id| w.class(id).is_some())
    }

    /// Resolve the goal, owners, diplomacy and damage table from the same snapshot.
    pub(super) fn suits(self, unit: Option<UnitHandle>) -> bool {
        let target = self.attack().target;
        if target.is_none() {
            return false;
        }
        let w = self.world;
        let attacker = UnitView::from_world_handle(w, unit);
        let victim = UnitView::from_world_handle(w, target);
        let own = attacker.as_ref().and_then(|u| u.player_in(w)).map(|p| p.key());
        let other = victim.as_ref().and_then(|u| u.player_in(w)).map(|p| p.key());
        if own == other {
            return false;
        }
        // The saved player ID can differ from the staging slot.
        let player = |key: Option<PlayerHandle>| w.player_id_of_addr(key).and_then(|id| w.player(id));
        let other_id = player(other).map_or(0, |p| p.rts.mPlayerID);
        if player(own).and_then(|p| p.saved.mEnemies.get(other_id as usize)).copied().unwrap_or(0) == 0 {
            return false;
        }
        let ammo = attacker.and_then(|u| u.class_in(w)).map_or(0, |c| c.unit_class().fields.mAmmoType);
        ammo < 0
            || victim.and_then(|u| u.class_in(w)).is_some_and(|class| {
                let fields = &class.unit_class().fields;
                !fields.mIsFlare && w.unit_classes().damage_factor(fields.mFamily as i32, ammo) > 0.
            })
    }

    pub(crate) fn heal(self) -> super::goal_heal::EeCombatHealGoal {
        match self.kind {
            Some(GoalKind::Heal(x)) => *x,
            _ => Default::default(),
        }
    }

    pub(super) fn ground(self) -> GroundGoal {
        match self.kind {
            Some(GoalKind::AttackGround(x)) => *x,
            _ => Default::default(),
        }
    }
}

/// A goal that owns a reference must remain visible until the last
/// release finishes. Retargeting preserves the attacker's original state,
/// whereas replacing a patient keeps any location changed by the callback.
pub(super) enum GoalPatch {
    Target { goal: Option<GoalId>, change: super::goal_attack::TargetChange },
    EndAttack(Option<GoalId>),
    ReplacePatient { goal: Option<GoalId>, old: Option<UnitHandle>, new: Option<UnitHandle> },
    PublishAttack(super::goal_attack::TargetCommit),
    Healee { goal: Option<GoalId>, target: Option<UnitHandle> },
    Body { goal: Option<GoalId>, state: Option<GoalKind> },
}

impl GoalMutation for GoalPatch {
    type Pending = Option<(crate::units::step::FinalRelease, Self)>;

    fn prepare_in(mut self, world: &mut crate::World) -> Self::Pending {
        loop {
            let (old, next) = match self {
                Self::Target { goal, change } => {
                    let (old, commit) = change.resolve(world, goal)?;
                    (old, Self::PublishAttack(commit))
                }
                Self::EndAttack(goal) => {
                    (super::goal_attack::end_attack(world, goal), Self::Body { goal, state: None })
                }
                Self::ReplacePatient { goal, old, new } => {
                    if GoalRecord::in_world(world, goal).heal().target != old {
                        return None;
                    }
                    (old, Self::Healee { goal, target: new })
                }
                Self::PublishAttack(commit) => {
                    commit.prepare_in(world);
                    return None;
                }
                Self::Healee { goal, target } => {
                    let mut state = GoalRecord::in_world(world, goal).heal();
                    state.target = target;
                    state.elapsed = 0;
                    world.goals_mut().set_kind_state(goal, GoalKind::Heal(state));
                    if let Some(key) = world.units().id_of_handle(target) {
                        crate::units::step::UnitStep::retained(world, key).retain();
                    }
                    return None;
                }
                Self::Body { goal, state } => {
                    world.goals_mut().replace_kind_state(goal, state);
                    return None;
                }
            };
            if let Some(release) = crate::units::step::FinalRelease::take(world, old) {
                return Some((release, next));
            }
            self = next;
        }
    }
}

impl GoalPatch {
    pub(super) fn run(mut self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        while let Some((release, next)) = self.commit_for(owner, sim_world) {
            #[cfg(not(test))]
            release.finish(owner, sim_world);
            #[cfg(test)]
            let _ = release;
            self = next;
        }
    }
}

pub(crate) fn set_goal_kind_for(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: Option<GoalId>,
    kind: GoalKind,
    sim_world: &mut crate::World,
) {
    GoalPatch::Body { goal, state: Some(kind) }.run(owner, sim_world);
}

pub(super) fn ground_of_for(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: Option<GoalId>,
    sim_world: &crate::World,
) -> GroundGoal {
    read_goal(owner, goal, |r| r.ground(), sim_world)
}

// ---- the attack-ground goal's bodies

/// `EEUGAttackGround::GetDestination(inUnit, outLocation)`: where the unit stands when it can reach the target's tile,
/// else the target; the unit's group told. The caller copies the point before committing the observation.
pub(super) fn reserve_ground<H: GoalHost>(
    h: &mut H,
    goal: Option<GoalId>,
    unit: Option<UnitHandle>,
    target: [u32; 3],
    sim_world: &mut crate::World,
) -> ([u32; 3], GoalObservation) {
    let y = ee_base::math::um::floor(f32::from_bits(target[1]));
    let x = ee_base::math::um::floor(f32::from_bits(target[0]));
    let reachable = h.can_reach(unit, [x as i32, y as i32], sim_world);
    #[cfg(test)]
    let out = {
        let point = if reachable { h.location(unit, sim_world) } else { target };
        h.tell_group(unit, point);
        point
    };
    #[cfg(test)]
    let point = Some(out);
    #[cfg(not(test))]
    let point = (!reachable).then_some(target);
    GroundReservation { goal, unit, point }.commit_for(h.session(), sim_world)
}

/// Reachability may replace the attacker or its active group. Reserve
/// the point and sample the capture in the same post-query generation.
struct GroundReservation {
    goal: Option<GoalId>,
    unit: Option<UnitHandle>,
    point: Option<[u32; 3]>,
}

impl GoalMutation for GroundReservation {
    type Pending = ([u32; 3], GoalObservation);
    fn prepare_in(self, world: &mut crate::World) -> Self::Pending {
        let Self { goal, unit, point } = self;
        let out = point.unwrap_or_else(|| {
            rec::unit_in(world, UnitHandle::opt_u64(unit))
                .map(|u| {
                    let at = &u.physical_model.location;
                    [at.x(), at.y(), at.z()].map(f32::to_bits)
                })
                .unwrap_or_default()
        });
        #[cfg(not(test))]
        let world = crate::units::step::UnitStep::for_tick(world, unit).reserve_destination(out.map(f32::from_bits));
        let grouped =
            crate::world::UnitView::from_world_handle(world, unit).is_some_and(|u| u.active_group_handle() != 0);
        let capture = GoalRecord::in_world(world, goal).observe(
            unit,
            None,
            GoalCapture::Destination {
                kind: super::goal_dispatch::GOAL_ATTACK_GROUND,
                grouped,
                point: out,
                tile: [0, 0],
            },
        );
        (out, capture)
    }
}

/// `Save`'s own part after the base goal's: the target point (`GE3DPoint::Save`: x, y, z as floats, the first error).
pub(super) fn save_ground<H: GoalHost>(h: &mut H, target: [u32; 3]) -> i32 {
    save_point(&mut h.file(), target)
}

/// `Load`'s own part after the base goal's: the target point (`GE3DPoint::Load`: each coordinate read in place, the
/// first error stops; the ones read are kept).
pub(super) fn load_ground<H: GoalHost>(
    h: &mut H,
    goal: Option<GoalId>,
    mut t: [u32; 3],
    sim_world: &mut crate::World,
) -> i32 {
    let result = load_point(&mut h.file(), &mut t);
    set_goal_kind_for(h.session(), goal, GoalKind::AttackGround(GroundGoal { target: t }), sim_world);
    result
}

pub fn ground_target_point_for(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: Option<GoalId>,
    sim_world: &crate::World,
) -> ee_base::math::types::Ge3DPoint {
    ground_of_for(owner, goal, sim_world).point()
}

/// A new attack-ground goal's record (its target point).
pub fn ground_create(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: Option<GoalId>,
    point: [f32; 3],
    sim_world: &mut crate::World,
) {
    set_goal_kind_for(owner, goal, GoalKind::AttackGround(GroundGoal { target: bits(point) }), sim_world);
}

pub fn goal_drop(owner: &dyn crate::world::game_hooks::GameWorld, goal: Option<GoalId>, sim_world: &mut crate::World) {
    GoalPatch::Body { goal, state: None }.run(owner, sim_world);
}

#[cfg(test)]
#[path = "goal_objects_tests.rs"]
mod tests;

#[cfg(test)]
pub(super) mod test_file {
    use super::GoalFile;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Field {
        U32(u32),
        I32(i32),
        Bool(bool),
        Float(u32),
    }

    #[derive(Default)]
    pub struct File<const ERROR: i32> {
        pub fields: Vec<Field>,
        pub read_at: usize,
        pub fail_at: Option<usize>,
        pub closed: bool,
    }

    impl<const ERROR: i32> File<ERROR> {
        fn write(&mut self, value: Field) -> i32 {
            if self.fail_at == Some(self.fields.len()) {
                return ERROR;
            }
            self.fields.push(value);
            0
        }

        fn read(&mut self, read: impl FnOnce(Field)) -> i32 {
            if self.fail_at == Some(self.read_at) {
                return ERROR;
            }
            read(self.fields[self.read_at]);
            self.read_at += 1;
            0
        }
    }

    impl<const ERROR: i32> GoalFile for &mut File<ERROR> {
        fn is_open(&mut self) -> bool {
            !self.closed
        }
        fn write_u32(&mut self, v: u32) -> i32 {
            self.write(Field::U32(v))
        }
        fn write_i32(&mut self, v: i32) -> i32 {
            self.write(Field::I32(v))
        }
        fn write_bool(&mut self, v: bool) -> i32 {
            self.write(Field::Bool(v))
        }
        fn write_f32(&mut self, v: f32) -> i32 {
            self.write(Field::Float(v.to_bits()))
        }
        fn read_u32(&mut self, v: &mut u32) -> i32 {
            self.read(|field| match field {
                Field::U32(x) => *v = x,
                _ => panic!("expected u32, got {field:?}"),
            })
        }
        fn read_i32(&mut self, v: &mut i32) -> i32 {
            self.read(|field| match field {
                Field::I32(x) => *v = x,
                _ => panic!("expected i32, got {field:?}"),
            })
        }
        fn read_bool(&mut self, v: &mut bool) -> i32 {
            self.read(|field| match field {
                Field::Bool(x) => *v = x,
                _ => panic!("expected bool, got {field:?}"),
            })
        }
        fn read_f32(&mut self, v: &mut f32) -> i32 {
            self.read(|field| match field {
                Field::Float(x) => *v = f32::from_bits(x),
                _ => panic!("expected float, got {field:?}"),
            })
        }
    }
}
