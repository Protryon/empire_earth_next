//! Simulation host and record access for attack and heal goals.
use crate::combat::goals::CombatGoal;
use crate::combat::world_views::{read_world, write_world};
use crate::units::goal_obj::GoalFile;
use crate::units::rust_goal::GoalOp;
use crate::world::goal::GoalKind;

/// `kActionInitialAttackState` (ee/EEUnitAction.h).
pub const ACTION_INITIAL_ATTACK_STATE: i64 = 2016;
/// `kActionCheckRange`: the attack goals' first action.
pub const ACTION_CHECK_RANGE: i32 = 2013;

/// The arguments and answers of one host operation.
pub type EeCombatGoalArgs = [i64; 8];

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

/// Combat goal operations supplied by the simulation or a test host.
pub trait GoalHost {
    fn file(&mut self) -> impl GoalFile + '_;
    fn capture(&mut self, unit: u64, target: u64, sample: GoalCapture) {
        #[cfg(not(test))]
        {
            let (ids, hp) = read_world(|w| {
                let lookup =
                    |handle| crate::combat::world_views::unit_id_in(w, handle).and_then(|id| w.units().get(id));
                let unit = lookup(unit);
                let target = lookup(target);
                (
                    [unit.map_or(0, |u| u.rts.mUnitID), target.map_or(0, |u| u.rts.mUnitID)],
                    target.map_or(0, |u| u.unit.mHitPoints),
                )
            });
            sample.emit(ids, hp, crate::combat::capture_fold::fold);
        }
        #[cfg(test)]
        panic!("unexpected combat capture {unit} {target} {sample:?}")
    }
    fn step(&mut self, kind: CombatGoal, unit: u64, goal: u64, target: u64) {
        #[cfg(not(test))]
        crate::combat::cg_goal::game::step(kind, unit, goal, target);
        #[cfg(test)]
        panic!("unexpected step {kind:?} {unit} {goal} {target}")
    }
    fn evaluate(&mut self, kind: CombatGoal, unit: u64, event: u32, target: u64, goal: u64) -> i32 {
        #[cfg(not(test))]
        return crate::combat::cg_goal::game::condition(kind, unit, event, target, goal, 0);
        #[cfg(test)]
        panic!("unexpected condition {kind:?} {unit} {event} {target} {goal}")
    }
    #[cfg(test)]
    fn records_world(&self) -> Option<&crate::World> {
        None
    }
    fn op(&mut self, code: GoalOp, unit: u64, args: &mut EeCombatGoalArgs) -> i64;
    fn allocate_goal(&mut self, kind: u8, arg: bool) -> u64;
    /// the unit's class's name (empty without a class)
    fn class_name(&mut self, _unit: u64) -> String {
        String::new()
    }
}

/// The common goal I/O block (`EeUnitsGoalIo`: same type, no mirror mismatch).
pub type EeCombatGoalIo = crate::units::rust_goal::EeUnitsGoalIo;

/// The common goal host (`EeUnitsGoalHost`: same type, no mirror mismatch).
pub type EeCombatGoalTable = crate::units::rust_goal::EeUnitsGoalHost;

/// The combat adapter borrows the goal's file and text context.
pub struct TableHost<'a>(pub &'a EeCombatGoalTable);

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

impl TableHost<'_> {
    /// An operation of ee_units' common host with its whole block (`a`, `b` the handles).
    pub fn call(&mut self, code: GoalOp, a: u64, b: u64, io: &mut EeCombatGoalIo) -> i64 {
        crate::units::rust_goal::OpHost(self.0).call(code, a, b, io)
    }
}

/// Resolve both links in one snapshot. A stale arena id is not a live part.
fn linked_parts(w: &crate::World, u: &crate::world::UnitView<'_>) -> i64 {
    i64::from(w.units().handle_of_opt(u.next_part_id()) != 0)
        | i64::from(w.units().handle_of_opt(u.previous_part_id()) != 0) << 1
}

/// Unit queries share handle validation and a bounded World borrow.
#[cfg(not(test))]
fn view_read(code: GoalOp, unit: u64, args: &mut EeCombatGoalArgs) -> Option<i64> {
    if !matches!(
        code,
        GoalOp::OnTile
            | GoalOp::Complex
            | GoalOp::Parts
            | GoalOp::Family
            | GoalOp::Category
            | GoalOp::Id
            | GoalOp::CombatHitPoints
            | GoalOp::Velocity
            | GoalOp::Player
            | GoalOp::AmmoType
            | GoalOp::MaxHitPoints
            | GoalOp::HasGroup
            | GoalOp::Tile
            | GoalOp::UnitLocation
    ) {
        return None;
    }
    read_world(|w| {
        let u = crate::world::UnitView::from_world_handle(w, unit)?;
        Some(match code {
            GoalOp::UnitLocation => {
                args[..3].copy_from_slice(&u.location_in(w).map(|v| i64::from(v.to_bits())));
                0
            }
            GoalOp::Tile => {
                let (x, y) = u.tile_xy();
                args[..4].copy_from_slice(&[x, y, x, y]);
                0
            }
            GoalOp::OnTile => i64::from(u.has_tile_node()),
            GoalOp::Complex => u.complex_unit_handle_in(w) as i64,
            GoalOp::Parts => linked_parts(w, &u),
            GoalOp::Family => u.class_in(w)?.family() as i64,
            GoalOp::Category => u.class_in(w)?.category() as i64,
            GoalOp::Id => i64::from(u.id()),
            GoalOp::CombatHitPoints => u.hit_points(),
            GoalOp::Velocity => {
                let v: f32 = u.complex_fields().mVelocity;
                i64::from(v.to_bits())
            }
            GoalOp::Player => u.player_in(w).map_or(0, |p| p.handle() as i64),
            GoalOp::AmmoType => u.class_in(w)?.unit_class().fields.mAmmoType as i64,
            GoalOp::MaxHitPoints => u.stats()?.max_hit_points(),
            _ => i64::from(u.active_group_handle() != 0),
        })
    })
}

#[cfg(test)]
fn view_read(_code: GoalOp, _unit: u64, _args: &mut EeCombatGoalArgs) -> Option<i64> {
    None
}

/// Writes, player queries, attack eligibility, healing clocks and save flags.
#[cfg(not(test))]
fn view_op(code: GoalOp, unit: u64, a: &mut EeCombatGoalArgs) -> Option<i64> {
    use crate::combat::goal_attack::{EE_COMBAT_G_HUMAN, EE_COMBAT_G_PRIEST, EE_COMBAT_G_PROJECTILE};

    use crate::combat::world_views::write_unit;
    use crate::world::WorldView;
    if code == GoalOp::ProjectileClass {
        return read_world(|w| {
            let class = crate::world::UnitView::from_world_handle(w, unit)?.class_in(w)?;
            Some(i64::from(class.unit_class().links.mProjectileClass.and_then(|id| w.class(id)).is_some()))
        });
    }
    if code == GoalOp::SaveFlags {
        let (major, minor) = (a[0] as u32, a[1] as u32);
        return Some(
            i64::from(crate::units::build::save_has_live_state(major, minor))
                | i64::from(major > 0 || minor >= SAVE_GOAL_GHOSTS) << 1,
        );
    }
    if !matches!(
        code,
        GoalOp::NumAttackers
            | GoalOp::PlayerRead
            | GoalOp::PlayerAttack
            | GoalOp::CanBeAttacked
            | GoalOp::HealEnv
            | GoalOp::AttackerFlags
    ) {
        return None;
    }
    if code == GoalOp::AttackerFlags && unit == 0 {
        return Some(0);
    }
    if code == GoalOp::HealEnv {
        return crate::combat::world_views::read_world(|w| {
            let wv = WorldView::from_world(w)?;
            a[0] = i64::from(wv.in_cinematic());
            a[1] = wv.tick_ms();
            Some(0)
        });
    }
    if code == GoalOp::PlayerRead {
        return crate::combat::world_views::read_player(unit, |p| {
            if a[0] == 1 {
                p.saved.mEnemies.get(a[1] as usize).map_or(0, |&v| v as u64) as i64
            } else {
                p.rts.mPlayerID as i64
            }
        });
    }
    if code == GoalOp::NumAttackers {
        return write_unit(unit, |u| {
            let cx = &mut u.complex;
            cx.mNumAttackers = (cx.mNumAttackers as i64).wrapping_add(a[0]) as _;
            cx.mNumAttackers as i64
        });
    }
    match code {
        GoalOp::AttackerFlags => {
            let (player, projectile, priest) = read_world(|w| {
                let u = crate::world::UnitView::from_world_handle(w, unit)?;
                let player = u.player_in(w).map_or(0, |p| p.handle());
                let class = u.class_in(w)?;
                let projectile = class.unit_class().fields.mIsProjectile;
                let priest = matches!(class.category(), 0xd | 0xe | 0x1a | 0x1e);
                Some((player, projectile, priest))
            })?;
            // IsHuman calls through the unit utilities host after the World borrow ends.
            let human = crate::units::uu::UuHost::is_human(&mut crate::units::uu_host::Game, player);
            Some(
                if human { EE_COMBAT_G_HUMAN } else { 0 }
                    | if projectile { EE_COMBAT_G_PROJECTILE } else { 0 }
                    | if priest { EE_COMBAT_G_PRIEST } else { 0 },
            )
        }
        GoalOp::CanBeAttacked => {
            let flare = read_world(|w| {
                Some(crate::world::UnitView::from_world_handle(w, unit)?.class_in(w)?.unit_class().fields.mIsFlare)
            })?;
            Some(i64::from(!flare))
        }
        _ => {
            // the attacker's player's attack count and combat state
            let pid = read_world(|w| Some(crate::world::UnitView::from_world_handle(w, unit)?.player_in(w)?.handle()))?;
            crate::units::rec::with_player_mut(pid, |pl| {
                let attacks = pl.fields.mNumAttacks;
                if a[0] == 1 {
                    if attacks == 0 {
                        pl.saved.mCombatState = 2;
                    }
                    pl.fields.mNumAttacks = attacks.wrapping_add(1);
                } else if a[0] == -1 {
                    pl.fields.mNumAttacks = attacks.wrapping_sub(1);
                    if pl.fields.mNumAttacks == 0 {
                        pl.saved.mCombatState = 1;
                    }
                } else {
                    if attacks == 0 && a[1] == 0 {
                        pl.saved.mCombatState = 2;
                    }
                    pl.fields.mNumAttacks = attacks.wrapping_add(1);
                }
            });
            Some(0)
        }
    }
}

#[cfg(test)]
fn view_op(_code: GoalOp, _unit: u64, _args: &mut EeCombatGoalArgs) -> Option<i64> {
    None
}

/// `EESaveHasGoalGhosts`' first version (0.275)
#[cfg(not(test))]
const SAVE_GOAL_GHOSTS: u32 = 275;

impl TableHost<'_> {
    /// the combat goals' host's (`GoalOp`) last compound and record cases (the units' lane, round 14): `TELL_GROUP` (the unit's
    /// active group told the point `a[0..3]`'s bits; 0 without a group, else 1) and `PATH_ATTEMPTS` (the goal's
    /// `mPathAttempts`). None for another operation.
    #[cfg(not(test))]
    fn group_op(&mut self, code: GoalOp, unit: u64, a: &mut EeCombatGoalArgs) -> Option<i64> {
        match code {
            GoalOp::CombatTellGroup => {
                let grouped = crate::combat::world_views::read_unit(unit, |u| u.complex.mActiveGroup.is_some())?;
                if !grouped {
                    return Some(0);
                }
                let mut io = EeCombatGoalIo::default();
                for (f, v) in io.f.iter_mut().zip(a.iter()).take(3) {
                    *f = f32::from_bits(*v as u32);
                }
                self.call(GoalOp::NotifyGroup, unit, 0, &mut io);
                Some(1)
            }
            GoalOp::PathAttempts => Some(i64::from(crate::units::goal_obj::goal_path_attempts(unit))),
            _ => None,
        }
    }

    #[cfg(test)]
    fn group_op(&mut self, _code: GoalOp, _unit: u64, _a: &mut EeCombatGoalArgs) -> Option<i64> {
        None
    }

    /// The operations the goals' common host answers (the units' `GoalOp`): the references,
    /// the action started, the unit and ghost found, the hit points set. None for another.
    fn common_op(&mut self, code: GoalOp, unit: u64, a: &mut EeCombatGoalArgs) -> Option<i64> {
        let mut io = EeCombatGoalIo::default();
        #[cfg(not(test))]
        if code == GoalOp::Position {
            let mut p = [f32::from_bits(a[2] as u32), f32::from_bits(a[3] as u32), f32::from_bits(a[4] as u32)];
            crate::combat::cg_query::cgq_attack_position(a[1] != 0, unit, a[0] as u64, &mut p);
            for (k, v) in p.iter().enumerate() {
                a[k] = i64::from(v.to_bits());
            }
            return Some(0);
        }
        let (op, ha, hb) = match code {
            GoalOp::Reference | GoalOp::Dereference | GoalOp::StartAction | GoalOp::SetHitPoints => (code, unit, 0),
            GoalOp::CombatFindUnit => (GoalOp::FindUnit, a[0] as u64, u64::from(a[1] != 0)),
            GoalOp::CombatFindGhost => (GoalOp::FindGhost, a[0] as u64, 0),

            // EEGetAttackPart: the unit utilities' noted entry point
            GoalOp::AttackPart => return Some(crate::units::uu_direct::attack_part(unit, a[0] as u64) as i64),
            _ => return None,
        };
        io.i[0] = a[0];
        Some(self.call(op, ha, hb, &mut io))
    }
}

impl GoalHost for TableHost<'_> {
    fn file(&mut self) -> impl GoalFile + '_ {
        ee_base::fs::CppFile(self.0.context.file)
    }
    fn op(&mut self, code: GoalOp, unit: u64, args: &mut EeCombatGoalArgs) -> i64 {
        if let Some(r) = view_read(code, unit, args) {
            return r;
        }
        if let Some(r) = view_op(code, unit, args) {
            return r;
        }
        if let Some(r) = self.common_op(code, unit, args) {
            return r;
        }
        if let Some(r) = self.group_op(code, unit, args) {
            return r;
        }
        let mut io = EeCombatGoalIo { i: *args, ..Default::default() };
        let r = self.call(code, unit, 0, &mut io);
        *args = io.i;
        r
    }
    fn allocate_goal(&mut self, kind: u8, arg: bool) -> u64 {
        crate::units::goal_obj::goal_new(kind, arg)
    }
    fn class_name(&mut self, unit: u64) -> String {
        crate::combat::world_views::read_world(|w| {
            let u = w.units().get_by_handle(unit)?;
            let cls = w.unit_classes().get(u.unit.mUnitClass?)?;
            Some(cls.name_str().to_owned())
        })
        .unwrap_or_default()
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

/// The attack-ground goal's target point (float bits; 0 for a goal without a record).
pub fn ground_target_bits(goal: u64) -> [u32; 3] {
    ground_of(goal).target
}

/// Reads the goal-kind state of `goal` from `w`.
pub(crate) fn goal_kind_in(w: &crate::World, goal: u64) -> Option<&GoalKind> {
    w.goals().kind_state(goal)
}

/// Runs `f` with the goal-kind state of `goal` under a single [`crate::World`] read lock.
pub(crate) fn with_goal_kind<R>(goal: u64, f: impl FnOnce(Option<&GoalKind>) -> R) -> R {
    read_world(|w| f(goal_kind_in(w, goal)))
}

/// Sets the goal-kind state of `goal` under a single [`crate::World`] write lock.
pub(crate) fn set_goal_kind(goal: u64, kind: GoalKind) {
    write_world(|w| w.goals_mut().set_kind_state(goal, kind));
}

fn ground_of(goal: u64) -> GroundGoal {
    with_goal_kind(goal, |k| match k {
        Some(GoalKind::AttackGround(x)) => *x,
        _ => GroundGoal::default(),
    })
}

// ---- the attack-ground goal's bodies

/// `EEUGAttackGround::GetDestination(inUnit, outLocation)`: where the unit stands when it can reach the target's tile,
/// else the target; the unit's group told. Returns the location's bits.
pub fn ground_destination<H: GoalHost>(h: &mut H, goal: u64, unit: u64) -> [u32; 3] {
    let target = ground_of(goal).target;
    let y = ee_base::math::um::floor(f32::from_bits(target[1]));
    let x = ee_base::math::um::floor(f32::from_bits(target[0]));
    let mut args = [0i64; 8];
    args[0] = i64::from(x);
    args[1] = i64::from(y);
    let out = if h.op(GoalOp::CanReachTile, unit, &mut args) != 0 {
        let mut a = [0i64; 8];
        h.op(GoalOp::UnitLocation, unit, &mut a);
        [a[0] as u32, a[1] as u32, a[2] as u32]
    } else {
        target
    };
    let mut a = [0i64; 8];
    for (slot, b) in a.iter_mut().zip(out) {
        *slot = i64::from(b);
    }
    h.op(GoalOp::CombatTellGroup, unit, &mut a);
    out
}

/// `EEUGAttackGround::GetOutOfSynchChecksum`'s own part: the target's coordinates' raw bits summed (`long`s).
pub fn ground_checksum(goal: u64) -> i32 {
    let t = ground_of(goal).target;
    (t[2] as i32).wrapping_add((t[0] as i32).wrapping_add(t[1] as i32))
}

/// `Save`'s own part after the base goal's: the target point (`GE3DPoint::Save`: x, y, z as floats, the first error).
pub fn ground_save<H: GoalHost>(h: &mut H, goal: u64) -> i32 {
    save_point(&mut h.file(), ground_of(goal).target)
}

/// `Load`'s own part after the base goal's: the target point (`GE3DPoint::Load`: each coordinate read in place, the
/// first error stops; the ones read are kept).
pub fn ground_load<H: GoalHost>(h: &mut H, goal: u64) -> i32 {
    let mut t = ground_of(goal).target;
    let result = load_point(&mut h.file(), &mut t);
    set_goal_kind(goal, GoalKind::AttackGround(GroundGoal { target: t }));
    result
}

// ---- the C ABI (the accessors' reads; the bodies are goal_dispatch.rs's)

/// The attack-ground goal's target into `out` (0, 0, 0 for a goal without a record).
pub fn ee_combat_ground_target(goal: u64, out: &mut [f32; 3]) {
    let t = ground_of(goal).target;
    *out = [f32::from_bits(t[0]), f32::from_bits(t[1]), f32::from_bits(t[2])];
}

/// The attack-ground goal's target point by value (`GetGroundTarget()`).
pub fn ee_combat_ground_target_point(goal: u64) -> ee_base::math::types::Ge3DPoint {
    let t = ground_of(goal).target;
    ee_base::math::types::Ge3DPoint { x: f32::from_bits(t[0]), y: f32::from_bits(t[1]), z: f32::from_bits(t[2]) }
}

/// A new attack-ground goal's record (its target point).
pub fn ground_create(goal: u64, point: [f32; 3]) {
    set_goal_kind(goal, GoalKind::AttackGround(GroundGoal { target: bits(point) }));
}

/// The goal object goes: its record with it (any kind).
pub fn goal_drop(goal: u64) {
    write_world(|w| w.goals_mut().clear_kind_state(goal));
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
