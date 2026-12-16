//! Simulation host and record access for attack and heal goals.
use crate::combat::goals::CombatGoal;
use crate::units::goal_obj::{GoalFile, GoalMutation};
use crate::units::rec;
use crate::units::rust_goal::{GoalHost as UnitGoalHost, OpHost};
use crate::units::step::UnitStep;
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
    pub(super) fn counts(self, family: u32) -> bool {
        self == Self::Restore { live: false } || family != super::goal_attack::FAMILY_ANIMAL
    }

    fn apply(self, world: &mut crate::World, attacker: crate::ids::UnitId, target: u64) {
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
        crate::units::player::with_player_mut_in(world, crate::units::player::PlayerLookup::SlotOf(player), |pl| {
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
        });
    }
}

/// Combat goal operations supplied by the simulation or a test host.
pub trait GoalHost {
    fn session(&self) -> &dyn crate::world::game_hooks::GameWorld;

    fn file(&mut self) -> impl GoalFile + '_;
    #[cfg(test)]
    fn capture(&mut self, unit: u64, target: u64, sample: GoalCapture) {
        panic!("unexpected combat capture {unit} {target} {sample:?}")
    }
    fn step(&mut self, kind: CombatGoal, unit: u64, goal: u64) {
        #[cfg(not(test))]
        {
            use crate::combat::cg_goal::game::{step_for_owner, GoalStepCall};
            step_for_owner(self.session(), GoalStepCall { kind, unit, goal });
        }
        #[cfg(test)]
        panic!("unexpected step {kind:?} {unit} {goal}")
    }
    fn evaluate(&mut self, kind: CombatGoal, unit: u64, event: u32, goal: u64) -> i32 {
        #[cfg(not(test))]
        {
            use crate::combat::cg_goal::game::{condition_for_owner, GoalConditionCall};
            condition_for_owner(self.session(), GoalConditionCall { kind, unit, event, goal, class: 0 })
        }
        #[cfg(test)]
        panic!("unexpected condition {kind:?} {unit} {event} {goal}")
    }
    // These three text-only requests used to fall through the live host
    // unanswered. Keep the zeros in dumps and debug strings. Gameplay uses
    // the real unit_id, tile and hit_points below.
    fn text_id(&mut self, _unit: u64) -> u32 {
        0
    }
    fn text_tile(&mut self, _unit: u64) -> (i32, i32) {
        (0, 0)
    }
    fn text_health(&mut self, _unit: u64) -> i32 {
        0
    }

    fn unit_id(&mut self, unit: u64) -> u32 {
        rec::with_unit_in(self.session(), unit, |u| u.rts.mUnitID).unwrap_or_default()
    }
    fn tile(&mut self, unit: u64) -> [i32; 2] {
        rec::with_unit_in(self.session(), unit, |u| [u.rts.mTileX, u.rts.mTileY]).unwrap_or_default()
    }
    fn location(&mut self, unit: u64) -> [u32; 3] {
        rec::with_unit_in(self.session(), unit, |u| {
            let at = &u.physical_model.location;
            [at.x(), at.y(), at.z()].map(f32::to_bits)
        })
        .unwrap_or_default()
    }
    fn hit_points(&mut self, unit: u64) -> i32 {
        rec::with_unit_in(self.session(), unit, |u| u.unit.mHitPoints).unwrap_or_default()
    }
    fn on_tile(&mut self, unit: u64) -> bool {
        rec::with_unit_in(self.session(), unit, |u| u.rts.mTileNode.is_some()).unwrap_or_default()
    }
    fn complex(&mut self, unit: u64) -> u64 {
        rec::with_unit_in(self.session(), rec::UnitKey::ComplexOf(unit), |u| u.as_handle()).unwrap_or_default()
    }
    fn linked_parts(&mut self, unit: u64) -> u8 {
        rec::with_world_unit_in(self.session(), unit, |w, _, u| linked_parts(w, u)).unwrap_or_default()
    }
    fn category(&mut self, unit: u64) -> u32 {
        rec::with_unit_class_in(self.session(), unit, |_, c| c.fields.mCategory).unwrap_or_default()
    }
    fn velocity(&mut self, unit: u64) -> f32 {
        rec::with_unit_in(self.session(), unit, |u| u.complex.mVelocity).unwrap_or_default()
    }
    fn path_attempts(&mut self, goal: u64) -> i32 {
        read_goal(self.session(), goal, |record| record.attempts)
    }
    fn attackers(&mut self, unit: u64) -> u32 {
        rec::with_unit_in(self.session(), unit, |u| u.complex.mNumAttackers).unwrap_or_default()
    }
    fn add_attacker(&mut self, unit: u64) {
        UnitStep::for_owner(self.session(), unit, |step| {
            if let Some(u) = step.combat_unit() {
                u.complex.mNumAttackers = u.complex.mNumAttackers.wrapping_add(1);
            }
        });
    }
    fn remove_attacker(&mut self, unit: u64) {
        UnitStep::for_owner(self.session(), unit, |step| {
            if let Some(u) = step.combat_unit() {
                u.complex.mNumAttackers = u.complex.mNumAttackers.wrapping_sub(1);
            }
        });
    }
    fn attack_activity(&mut self, attacker: u64, target: u64, activity: AttackActivity) {
        crate::units::step::UnitStep::for_owner(self.session(), attacker, |step| {
            if let Some(key) = step.key {
                activity.apply(step.world, key, target);
            }
        });
    }
    fn attacker(&mut self, unit: u64) -> Attacker {
        rec::with_unit_and_class_in(self.session(), unit, |w, u, class| {
            use crate::units::player_kind::{kind_of, EeUnitsPlayerKindTag};
            let Some(class) = class else { return Attacker::default() };
            let player = rec::player_handle_in(w, u.rts.mPlayer);
            Attacker {
                human: kind_of(w, player) == EeUnitsPlayerKindTag::Human,
                projectile: class.fields.mIsProjectile,
                priest: matches!(class.fields.mCategory, 0xd | 0xe | 0x1a | 0x1e),
            }
        })
        .unwrap_or_default()
    }
    fn attack_part(&mut self, unit: u64, target: u64) -> u64 {
        #[cfg(not(test))]
        {
            crate::units::uu_direct::attack_part(self.session(), unit, target)
        }
        #[cfg(test)]
        panic!("unexpected attack part {unit} {target}")
    }
    fn attack_position(&mut self, attacker: u64, target: u64, firing: bool, point: &mut [f32; 3]) {
        #[cfg(not(test))]
        crate::combat::cg_query::attack_position_for(self.session(), firing, (attacker, target), point);
        #[cfg(test)]
        panic!("unexpected attack position {attacker} {target} {firing} {point:?}")
    }
    fn can_reach(&mut self, unit: u64, tile: [i32; 2]) -> bool {
        #[cfg(not(test))]
        return crate::units::cu_world::can_reach_tile(
            &mut crate::units::cu_body::game::Game::for_owner(self.session()),
            unit,
            tile[0].into(),
            tile[1].into(),
        );
        #[cfg(test)]
        panic!("unexpected reach {unit} {tile:?}")
    }
    fn can_heal(&mut self, unit: u64, target: u64) -> bool {
        #[cfg(not(test))]
        return crate::units::uu_fill::game::ee_units_lf_can_heal(self.session(), unit, target) != 0;
        #[cfg(test)]
        panic!("unexpected heal {unit} {target}")
    }
    fn release_heal_effect(&mut self, unit: u64) {
        #[cfg(not(test))]
        crate::units::cu_small::release_heal_effect(
            &mut crate::units::cu_body::game::Game::for_owner(self.session()),
            unit,
        );
        #[cfg(test)]
        panic!("unexpected heal release {unit}")
    }
    #[cfg(not(test))]
    fn unit_host(&self) -> OpHost<'_>;
    #[cfg(test)]
    fn unit_host(&self) -> OpHost<'_> {
        panic!("expected a live unit host")
    }
    fn verify_target(&mut self, attacker: u64, target: u64) {
        #[cfg(not(test))]
        {
            let (valid, weapon) = rec::with_unit_and_class_in(self.session(), target, |world, _, class| {
                let Some(class) = class else { return (false, -1) };
                let input = crate::units::uh_body::targetable_input(
                    world,
                    attacker,
                    crate::world::ClassView::from_class(class),
                );
                (crate::combat::leaves::targetable(&input), class.fields.mWeapon)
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
        #[cfg(test)]
        panic!("unexpected target check {attacker} {target}")
    }
    fn reference(&mut self, unit: u64) {
        self.unit_host().reference(unit);
    }
    fn dereference(&mut self, unit: u64) {
        self.unit_host().dereference(unit);
    }
    fn restore_attacker(&mut self, id: u32, target: u64, live: bool) -> u64 {
        use crate::units::step::{StepUnit, UnitStep};
        UnitStep::for_owner(self.session(), StepUnit::Live(id), |step| {
            if let Some(key) = step.key {
                AttackActivity::Restore { live }.apply(step.world, key, target);
            }
            step.handle
        })
    }
    fn restore_heal_target(&mut self, id: u32) -> u64 {
        use crate::units::step::{StepUnit, UnitStep};
        UnitStep::for_owner(self.session(), StepUnit::Held(id), |step| {
            let Some(complex) = step.key.and_then(|key| step.world.units().get(key)?.unit.mComplexUnit) else {
                return 0;
            };
            let mut target = UnitStep::retained(step.world, complex);
            target.retain();
            target.handle
        })
    }
    fn restore_target(&mut self, id: u32) -> u64 {
        crate::units::gather::GatherHost::restore_target(&mut self.unit_host(), id, false)
    }
    fn start_attack(&mut self, unit: u64) {
        self.unit_host().start_action(unit, ACTION_INITIAL_ATTACK_STATE);
    }
    fn set_hit_points(&mut self, unit: u64, hp: i32) {
        crate::units::build::BuildHost::set_hit_points(&mut self.unit_host(), unit, hp);
    }
    fn tell_group(&mut self, unit: u64, point: [u32; 3]) {
        #[cfg(not(test))]
        crate::units::group_host::notify_group(self.session(), unit, point.map(f32::from_bits));
        #[cfg(test)]
        panic!("unexpected notification for unit {unit} at {point:?}");
    }
    fn allocate_goal(&mut self, kind: u8, arg: bool) -> u64;
    /// Collect the class and health facts printed on the same debug line.
    fn description(&mut self, unit: u64) -> (String, i32) {
        rec::with_unit_and_class_in(self.session(), unit, |w, u, class| {
            let name = class.map(|c| c.name_str().to_owned()).unwrap_or_default();
            let max = w.upgrade(crate::ids::StatsHandle::opt_u64(u.unit.mStats)).map_or(0, |s| s.fields.mMaxHitPoints);
            (name, max)
        })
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
fn linked_parts(w: &crate::World, u: &crate::world::Unit) -> u8 {
    u8::from(w.units().handle_of_opt(u.complex.mNextPart) != 0)
        | (u8::from(w.units().handle_of_opt(u.complex.mPreviousPart) != 0) << 1)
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
    fn allocate_goal(&mut self, kind: u8, arg: bool) -> u64 {
        crate::units::goal_obj::goal_new_for(self.1, kind, arg)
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
    pub(super) fn read(w: &crate::World, goal: u64) -> Self {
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

/// Reads the goal-kind state of `goal` from `w`.
pub(crate) fn goal_kind_in(w: &crate::World, goal: u64) -> Option<&GoalKind> {
    w.goals().kind_state(goal)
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
    handles: [u64; 2],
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

/// Resolve the generational key once. An empty or stale key behaves like
/// an empty goal. The archive fixtures can also have a body without a base.
#[derive(Clone, Copy)]
pub(super) struct GoalRecord<'a> {
    pub(super) world: &'a crate::World,
    pub(super) kind: Option<&'a GoalKind>,
    pub(super) attempts: i32,
}

impl<'a> GoalRecord<'a> {
    pub(super) fn in_world(w: &'a crate::World, goal: u64) -> Self {
        if let Some(record) = w.goals().get_raw(goal) {
            Self { world: w, kind: Some(&record.state), attempts: record.path_attempts }
        } else {
            Self { world: w, kind: goal_kind_in(w, goal), attempts: 0 }
        }
    }

    pub(super) fn attack(self) -> super::goal_attack::EeCombatAttackGoal {
        match self.kind {
            Some(GoalKind::AttackUnit(x)) => *x,
            _ => Default::default(),
        }
    }

    pub(super) fn observe(self, unit: u64, target: u64, sample: GoalCapture) -> GoalObservation {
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

    pub(super) fn target(self, kind: CombatGoal, unit: u64) -> u64 {
        match kind {
            CombatGoal::AttackUnit => self.attack().target,
            CombatGoal::Heal => self.heal().target,
            CombatGoal::AttackGround => 0,
            CombatGoal::Missile | CombatGoal::Projectile | CombatGoal::Torpedo => {
                super::cg_query::shot_target_in(self.world, unit)
            }
        }
    }

    pub(super) fn has_projectile(self, unit: u64) -> bool {
        let w = self.world;
        UnitView::from_world_handle(w, unit)
            .and_then(|u| u.class_in(w))
            .and_then(|c| c.unit_class().links.mProjectileClass)
            .is_some_and(|id| w.class(id).is_some())
    }

    /// Resolve the goal, owners, diplomacy and damage table from the same snapshot.
    pub(super) fn suits(self, unit: u64) -> bool {
        let target = self.attack().target;
        if target == 0 {
            return false;
        }
        let w = self.world;
        let attacker = UnitView::from_world_handle(w, unit);
        let victim = UnitView::from_world_handle(w, target);
        let own = attacker.as_ref().and_then(|u| u.player_in(w)).map_or(0, |p| p.handle());
        let other = victim.as_ref().and_then(|u| u.player_in(w)).map_or(0, |p| p.handle());
        if own == other {
            return false;
        }
        // The saved player ID can differ from the staging slot.
        let player = |handle: u64| w.player_id_of_addr(handle as usize).and_then(|id| w.player(id));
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

    pub(super) fn heal(self) -> super::goal_heal::EeCombatHealGoal {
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

pub(super) fn read_goal<R>(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: u64,
    read: impl FnOnce(GoalRecord<'_>) -> R,
) -> R {
    owner.inspect(|w| read(GoalRecord::in_world(w, goal)))
}

/// Install an already prepared body without fetching the previous record.
struct GoalBody {
    destination: u64,
    state: Option<GoalKind>,
}

impl GoalMutation for GoalBody {
    type Pending = ();

    fn prepare_in(self, world: &mut crate::World) {
        world.goals_mut().replace_kind_state(self.destination, self.state);
    }
}

/// Refresh the source after any reference or allocation callbacks and
/// publish the resulting body before releasing the same world borrow.
pub(super) enum GoalPatch {
    CopyGround { source: u64, destination: u64 },
    Attacker { goal: u64, attacker: u64 },
    Healee { goal: u64, target: u64 },
}

impl GoalMutation for GoalPatch {
    type Pending = ();

    fn prepare_in(self, world: &mut crate::World) {
        let (destination, state) = match self {
            Self::CopyGround { source, destination } => {
                (destination, GoalKind::AttackGround(GoalRecord::in_world(world, source).ground()))
            }
            Self::Attacker { goal, attacker } => {
                let mut state = GoalRecord::in_world(world, goal).attack();
                state.attacker = attacker;
                (goal, GoalKind::AttackUnit(state))
            }
            Self::Healee { goal, target } => {
                let mut state = GoalRecord::in_world(world, goal).heal();
                state.target = target;
                state.elapsed = 0;
                (goal, GoalKind::Heal(state))
            }
        };
        world.goals_mut().set_kind_state(destination, state);
    }
}

pub(crate) fn set_goal_kind_for(owner: &dyn crate::world::game_hooks::GameWorld, goal: u64, kind: GoalKind) {
    GoalBody { destination: goal, state: Some(kind) }.commit_for(owner);
}

pub(super) fn ground_of_for(owner: &dyn crate::world::game_hooks::GameWorld, goal: u64) -> GroundGoal {
    read_goal(owner, goal, |r| r.ground())
}

// ---- the attack-ground goal's bodies

/// `EEUGAttackGround::GetDestination(inUnit, outLocation)`: where the unit stands when it can reach the target's tile,
/// else the target; the unit's group told. Returns the location's bits.
pub fn ground_destination<H: GoalHost>(h: &mut H, goal: u64, unit: u64) -> [u32; 3] {
    let target = ground_of_for(h.session(), goal).target;
    let y = ee_base::math::um::floor(f32::from_bits(target[1]));
    let x = ee_base::math::um::floor(f32::from_bits(target[0]));
    let out = if h.can_reach(unit, [x as i32, y as i32]) { h.location(unit) } else { target };
    h.tell_group(unit, out);
    out
}

/// `Save`'s own part after the base goal's: the target point (`GE3DPoint::Save`: x, y, z as floats, the first error).
pub fn ground_save<H: GoalHost>(h: &mut H, goal: u64) -> i32 {
    let target = ground_of_for(h.session(), goal).target;
    save_point(&mut h.file(), target)
}

/// `Load`'s own part after the base goal's: the target point (`GE3DPoint::Load`: each coordinate read in place, the
/// first error stops; the ones read are kept).
pub fn ground_load<H: GoalHost>(h: &mut H, goal: u64) -> i32 {
    let mut t = ground_of_for(h.session(), goal).target;
    let result = load_point(&mut h.file(), &mut t);
    set_goal_kind_for(h.session(), goal, GoalKind::AttackGround(GroundGoal { target: t }));
    result
}

pub fn ground_target_point_for(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: u64,
) -> ee_base::math::types::Ge3DPoint {
    ground_of_for(owner, goal).point()
}

/// A new attack-ground goal's record (its target point).
pub fn ground_create(owner: &dyn crate::world::game_hooks::GameWorld, goal: u64, point: [f32; 3]) {
    set_goal_kind_for(owner, goal, GoalKind::AttackGround(GroundGoal { target: bits(point) }));
}

pub fn goal_drop(owner: &dyn crate::world::game_hooks::GameWorld, goal: u64) {
    GoalBody { destination: goal, state: None }.commit_for(owner);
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
