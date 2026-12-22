//! Unit and combat goals share a single set of typed requests.

use crate::combat::goal_attack as attack;
#[cfg(test)]
use crate::combat::goal_attack::attack_of_for;
use crate::combat::goal_heal::{self as heal, ACTION_TURN_TO_FACE_HEALEE, GOAL_HEAL_UNIT};
use crate::combat::goal_objects::{
    goal_drop, ground_create, load_ground, read_goal, reserve_ground, save_ground, EeCombatGoalIo, EeCombatGoalTable,
    GoalCapture, GoalHost, TableHost, ACTION_CHECK_RANGE,
};
use crate::ids::{GoalId, UnitHandle};
use crate::units::goal_obj::{GoalMutation, GoalRecord};
use crate::units::rust_goal::GoalAction;

/// `kGoalAttackUnit`, `kGoalAttackGround`.
pub const GOAL_ATTACK_UNIT: u8 = 2;
pub const GOAL_ATTACK_GROUND: u8 = 3;
use crate::combat::goals::CombatGoal;

/// These queries need only the goal and its linked units. Keep the answer
/// with the generation selected by the caller, including the patient's
/// current position. A heal goal with no patient preserves the input point.
enum CombatAnswer {
    Number(i64),
    Point(Option<[u32; 3]>),
}

impl CombatAnswer {
    pub(crate) fn apply(self, point: &mut [f32]) -> i64 {
        match self {
            Self::Number(value) => value,
            Self::Point(location) => {
                if let Some(at) = location {
                    point[..3].copy_from_slice(&floats(at));
                }
                0
            }
        }
    }
}

fn is_read(action: GoalAction) -> bool {
    matches!(action, GoalAction::Checksum | GoalAction::Location | GoalAction::MaxPathAttempts)
}

/// Unknown kinds in the combat dispatcher inherit the attack-unit handler.
fn answer(record: GoalRecord<'_>, kind: u8, action: GoalAction) -> CombatAnswer {
    use CombatAnswer::{Number, Point};
    match action {
        GoalAction::Checksum => Number(checksum(record, kind)),
        GoalAction::Location => Point(match kind {
            GOAL_HEAL_UNIT => record.heal().target.is_some().then(|| heal::current_location(record, [0; 3])),
            GOAL_ATTACK_GROUND => Some(record.ground().target),
            _ => Some(record.attack().location),
        }),
        GoalAction::MaxPathAttempts => Number(match kind {
            GOAL_HEAL_UNIT | GOAL_ATTACK_GROUND => 3,
            _ => i64::from(record.attempts) + 1,
        }),
        _ => unreachable!("expected a combat read"),
    }
}

/// Unit references are sampled before text, file or combat callbacks.
pub(crate) struct CombatRead(Delivery);
enum Delivery {
    Answer(CombatAnswer),
    Attack(attack::EeCombatAttackGoal),
    Ground([u32; 3]),
    Patient(heal::EeCombatHealGoal),
    SaveAttack(attack::AttackSnapshot),
    SavePatient(heal::EeCombatHealGoal, u32),
    Suits(Box<Suitability>),
}

struct Suitability {
    result: bool,
    check: Option<crate::app::capture_record::Record>,
    capture: super::goal_objects::GoalObservation,
}

fn needs_snapshot(kind: u8, op: GoalAction) -> bool {
    is_read(op)
        || matches!(
            op,
            GoalAction::Save
                | GoalAction::Load
                | GoalAction::DebugText
                | GoalAction::DebugLine
                | GoalAction::Dump
                | GoalAction::Suits
        )
        || (op == GoalAction::Destroy && kind == GOAL_HEAL_UNIT)
        || (op == GoalAction::Destination && kind == GOAL_ATTACK_GROUND)
}

impl CombatRead {
    fn read(record: GoalRecord<'_>, kind: u8, op: GoalAction, unit: Option<UnitHandle>) -> Self {
        Self(match op {
            _ if is_read(op) => Delivery::Answer(answer(record, kind, op)),
            GoalAction::Suits => {
                let (result, check, target, point) = match kind {
                    GOAL_HEAL_UNIT => {
                        let target = record.heal().target;
                        let recording = crate::units::uu_line::CombatCapture::new(&record.world.shared.recording);
                        let (result, check) = crate::units::uu_fill::can_heal_in(
                            record.world,
                            UnitHandle::opt_u64(unit),
                            UnitHandle::opt_u64(target),
                            recording,
                        );
                        (result, check, target, [0; 3])
                    }
                    GOAL_ATTACK_GROUND => (record.has_projectile(unit), None, None, record.ground().target),
                    _ => (record.suits(unit), None, record.attack().target, [0; 3]),
                };
                let capture = record.observe(unit, target, GoalCapture::Suits { kind, result, point });
                Delivery::Suits(Box::new(Suitability { result, check, capture }))
            }
            _ if kind == GOAL_ATTACK_GROUND => Delivery::Ground(record.ground().target),
            GoalAction::Save if kind == GOAL_HEAL_UNIT => {
                let (state, id) = heal::patient_in(record);
                Delivery::SavePatient(state, id)
            }
            GoalAction::Save => Delivery::SaveAttack(attack::AttackSnapshot::from_record(record)),
            _ if kind == GOAL_HEAL_UNIT => Delivery::Patient(record.heal()),
            _ => Delivery::Attack(record.attack()),
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn deliver(
        self,
        op: GoalAction,
        goal: Option<GoalId>,
        (a, b): (u64, u64),
        point: &mut [f32],
        h: &mut impl GoalHost,
        text: &mut dyn FnMut(&str),
        sim_world: &mut crate::World,
    ) -> i64 {
        let version = (a as u32, b as u32);
        let live = || crate::units::build::save_has_live_state(version.0, version.1);
        match self.0 {
            Delivery::Answer(result) => return result.apply(point),
            Delivery::Suits(suit) => {
                if let Some(check) = suit.check {
                    check.commit();
                }
                suit.capture.commit(h);
                return i64::from(suit.result);
            }
            Delivery::SavePatient(x, id) => return i64::from(heal::save_patient(h, (x, id), version)),
            Delivery::SaveAttack(state) => {
                return i64::from(attack::save_snapshot(h, state, live(), version.0 > 0 || version.1 >= 275))
            }
            Delivery::Ground(target) => match op {
                GoalAction::Save => return i64::from(save_ground(h, target)),
                GoalAction::Load => return i64::from(load_ground(h, goal, target, sim_world)),
                GoalAction::Destination => {
                    let (out, capture) = reserve_ground(h, goal, UnitHandle::from_u64(a), target, sim_world);
                    point[..3].copy_from_slice(&floats(out));
                    capture.commit(h);
                }
                _ => ground_text(op, target, &mut TextHost { host: h, append: text }),
            },
            Delivery::Attack(state) => match op {
                GoalAction::Load => {
                    return i64::from(attack::load_snapshot(h, goal, state, version, live(), sim_world))
                }
                _ => attack_text(op, state, &mut TextHost { host: h, append: text }, sim_world),
            },
            Delivery::Patient(state) => match op {
                GoalAction::Destroy => heal::destroy_patient(h, goal, state, sim_world),
                GoalAction::Load => return i64::from(heal::load_patient(h, goal, state, version, sim_world)),
                _ => heal_text(op, state, &mut TextHost { host: h, append: text }, sim_world),
            },
        }
        0
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn run(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        op: GoalAction,
        goal: Option<GoalId>,
        targets: (u64, u64),
        io: &mut EeCombatGoalIo,
        table: &EeCombatGoalTable,
        sim_world: &mut crate::World,
    ) -> i64 {
        let mut texts = Vec::new();
        let result = self.deliver(
            op,
            goal,
            targets,
            &mut io.f,
            &mut TableHost(table, owner),
            &mut |t| texts.push(t.to_owned()),
            sim_world,
        );
        for t in texts {
            table.append(&t);
        }
        result
    }
}

pub(crate) fn prepare_read(
    record: GoalRecord<'_>,
    action: GoalAction,
    targets: Option<(u64, u64)>,
) -> Option<CombatRead> {
    let kind = record.base?.kind;
    if !matches!(kind, GOAL_ATTACK_UNIT | GOAL_ATTACK_GROUND | GOAL_HEAL_UNIT) || !needs_snapshot(kind, action) {
        return None;
    }
    // The base stream may change the goal.
    if matches!(action, GoalAction::Save | GoalAction::Load) {
        return None;
    }
    let actor = if matches!(action, GoalAction::Suits | GoalAction::Destination) {
        UnitHandle::from_u64(targets?.0)
    } else {
        None
    };
    Some(CombatRead::read(record, kind, action, actor))
}

pub(crate) fn checksum_in(record: GoalRecord<'_>) -> i64 {
    checksum(record, record.base.map_or(0, |g| g.kind))
}

fn checksum(record: GoalRecord<'_>, kind: u8) -> i64 {
    i64::from(match kind {
        GOAL_HEAL_UNIT => heal::checksum_in(record),
        GOAL_ATTACK_GROUND => record.ground().checksum(),
        _ => attack::checksum_in(record),
    })
}

fn bits_of(p: [f32; 3]) -> [u32; 3] {
    [p[0].to_bits(), p[1].to_bits(), p[2].to_bits()]
}

fn floats(p: [u32; 3]) -> [f32; 3] {
    [f32::from_bits(p[0]), f32::from_bits(p[1]), f32::from_bits(p[2])]
}

fn append<H: GoalHost + ?Sized>(h: &mut TextHost<'_, H>, text: &str) {
    (h.append)(text);
}

/// The texts' sink and the reads they make.
struct TextHost<'a, H: GoalHost + ?Sized> {
    host: &'a mut H,
    append: &'a mut dyn FnMut(&str),
}

impl<H: GoalHost + ?Sized> TextHost<'_, H> {
    fn id(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> u32 {
        self.host.text_id(unit, sim_world)
    }
    fn name(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> String {
        self.host.description(unit, sim_world).0
    }
    fn tile(&mut self, unit: Option<UnitHandle>) -> (i32, i32) {
        self.host.text_tile(unit)
    }
    fn hit_points(&mut self, unit: Option<UnitHandle>) -> i32 {
        self.host.text_health(unit)
    }
}

/// The ground goal's texts: the out-of-synch dump, the debug line and text.
fn ground_text<H: GoalHost + ?Sized>(op: GoalAction, target: [u32; 3], h: &mut TextHost<'_, H>) {
    let t = floats(target);
    let text = match op {
        GoalAction::Dump => format!(
            "OUT OF SYNCH DUMP:  Attack Ground Location({:6.6}, {:6.6}, {:6.6})\n",
            f64::from(t[0]),
            f64::from(t[1]),
            f64::from(t[2])
        ),
        GoalAction::DebugLine => format!(" attack grnd {:.2},{:.2}:", f64::from(t[0]), f64::from(t[1])),
        _ => format!("Attack Ground {:.2},{:.2}\n", f64::from(t[0]), f64::from(t[1])),
    };
    append(h, &text);
}

/// The attack goal's texts.
fn attack_text<H: GoalHost + ?Sized>(
    op: GoalAction,
    a: attack::EeCombatAttackGoal,
    h: &mut TextHost<'_, H>,
    sim_world: &crate::World,
) {
    match op {
        GoalAction::Dump => {
            let l = floats(a.location);
            append(
                h,
                &format!(
                    "EEUGAttackUnit::DumpOOSInformation - The Actual Destination is ({:6.6}, {:6.6}, {:6.6})\n",
                    f64::from(l[0]),
                    f64::from(l[1]),
                    f64::from(l[2])
                ),
            );
            let (id, name) = (h.id(a.attacker, sim_world), h.name(a.attacker, sim_world));
            append(h, &format!("EEUGAttackUnit::DumpOOSInformation - The attacking unit #{id:08x} is a {name}\n"));
            let (id, name) = if a.target.is_some() {
                (h.id(a.target, sim_world), h.name(a.target, sim_world))
            } else {
                (0xffff_ffff, "???".to_string())
            };
            append(h, &format!("EEUGAttackUnit::DumpOOSInformation - The target unit #{id:08x} is a {name}\n"));
            append(
                h,
                &format!(
                    "EEUGAttackUnit::DumpOOSInformation - The last known target X,Y({}, {})\n",
                    a.tile[0], a.tile[1]
                ),
            );
            append(h, &format!("EEUGAttackUnit::DumpOOSInformation - Is this a convert goal? {:2}\n", a.convert != 0));
        }
        GoalAction::DebugLine => {
            append(h, "attack");
            if a.target.is_some() {
                let (id, hp) = (h.id(a.target, sim_world), h.hit_points(a.target));
                append(h, &format!(" unit (uid {}, hp {}):", id & 0xff_ffff, hp));
            }
        }
        _ => {
            append(h, "Attack\n");
            if a.target.is_none() {
                return;
            }
            let (name, max) = h.host.description(a.target, sim_world);
            let (tile, hp) = (h.tile(a.target), h.hit_points(a.target));
            append(
                h,
                &format!(
                    "Target Unit: {} at ({},{})\nTarget Health: {}/{} ({:.2}%)\n",
                    name,
                    tile.0,
                    tile.1,
                    hp,
                    max,
                    f64::from(hp as f32 / max as f32)
                ),
            );
        }
    }
}

/// The heal goal's texts: the out-of-synch dump (the base goal's that followed is empty), the debug line (the
/// location goal's: `EEUGLocation::GetDebugLine`, its auto-waypoint flag false) and text.
fn heal_text<H: GoalHost + ?Sized>(
    op: GoalAction,
    x: heal::EeCombatHealGoal,
    h: &mut TextHost<'_, H>,
    sim_world: &crate::World,
) {
    match op {
        GoalAction::Dump => {
            let id = if x.target.is_some() { h.id(x.target, sim_world) } else { 0xffff_ffff };
            append(
                h,
                &format!(
                    "OUT OF SYNCH DUMP:  EEUGHealUnit - Healee unit id is #{id:08x}
"
                ),
            );
            append(
                h,
                &format!(
                    "OUT OF SYNCH DUMP:  EEUGHealUnit - Elasped Time in Milliseconds {}
",
                    x.elapsed as i32
                ),
            );
        }
        GoalAction::DebugLine => {
            let l = floats(x.location);
            append(h, &format!("loc {:.2},{:.2},{:.2}: auto(0)", f64::from(l[0]), f64::from(l[1]), f64::from(l[2])));
        }
        _ => {
            append(
                h, "Heal
",
            );
            if x.target.is_none() {
                return;
            }
            let (name, max) = h.host.description(x.target, sim_world);
            let (tile, hp) = (h.tile(x.target), h.hit_points(x.target));
            append(
                h,
                &format!(
                    "Target Unit: {} at ({},{})
Target Health: {}/{} ({:.2}%)
",
                    name,
                    tile.0,
                    tile.1,
                    hp,
                    max,
                    f64::from(100.0f32 * hp as f32 / max as f32)
                ),
            );
        }
    }
}

/// One operation of a heal goal (see [`body`]).
#[allow(clippy::too_many_arguments)]
fn heal_body<H: GoalHost>(
    op: GoalAction,
    goal: Option<GoalId>,
    a: u64,
    b: u64,
    point: &mut [f32; 3],
    h: &mut H,
    sim_world: &mut crate::World,
) -> i64 {
    let unit = UnitHandle::from_u64(a);
    match op {
        GoalAction::NewHeal => {
            heal::create(h, goal, unit, sim_world);
            0
        }
        GoalAction::HealNewEmpty => {
            heal::create_empty(h.session(), goal, sim_world);
            0
        }
        GoalAction::Destination => {
            *point = floats(heal::destination(h, goal, unit, bits_of(*point), sim_world));
            0
        }
        GoalAction::StartAction => ACTION_TURN_TO_FACE_HEALEE,
        GoalAction::Step => {
            h.step(CombatGoal::Heal, unit, goal, sim_world);
            0
        }
        GoalAction::Evaluate => i64::from(h.evaluate(CombatGoal::Heal, unit, b as u32, goal, sim_world)),
        GoalAction::Repair => i64::from(heal::repair(h, goal, sim_world)),
        GoalAction::ReplaceUnit => {
            heal::replace_unit(h, goal, unit, UnitHandle::from_u64(b), sim_world);
            0
        }
        GoalAction::Work => {
            heal::work(h, goal, unit, sim_world);
            0
        }
        // the start (empty), the owner, the path attempts, the base goal's empty slots
        _ => 0,
    }
}

/// The source record, allocation and constructor share one World. None
/// of these constructors dispatches callbacks or releases an existing goal.
pub(crate) enum CombatCopy {
    Attack { kind: u8, source: Option<GoalId>, arg: bool },
    Ground(Option<GoalId>, bool),
    Heal(Option<GoalId>, bool),
}

impl CombatCopy {
    pub(crate) fn for_kind(kind: u8, source: Option<GoalId>, arg: bool) -> Option<Self> {
        Some(match kind {
            GOAL_ATTACK_UNIT => Self::Attack { kind, source, arg },
            GOAL_ATTACK_GROUND => Self::Ground(source, arg),
            GOAL_HEAL_UNIT => Self::Heal(source, arg),
            _ => return None,
        })
    }
}

impl GoalMutation for CombatCopy {
    type Pending = GoalId;
    fn prepare_in(self, world: &mut crate::World) -> GoalId {
        use crate::units::goal_obj::GoalSeed;
        let allocate = |world: &mut crate::World, kind, arg| {
            GoalSeed::Bare(kind).insert_in(world, arg).expect("combat goal allocation")
        };
        match self {
            Self::Attack { kind, source, arg } => {
                let copy = allocate(world, kind, arg);
                let state = GoalRecord::in_world(world, source).attack();
                attack::create_in(world, copy, state.attacker, state.target, state.convert != 0);
                copy
            }
            Self::Ground(source, arg) => {
                let copy = allocate(world, GOAL_ATTACK_GROUND, arg);
                let state = GoalRecord::in_world(world, source).ground();
                world.goals_mut().set_kind_state(copy, crate::world::GoalKind::AttackGround(state));
                copy
            }
            Self::Heal(source, arg) => {
                let target = GoalRecord::in_world(world, source).heal().target;
                let copy = allocate(world, GOAL_HEAL_UNIT, arg);
                heal::create_in(world, copy, target);
                copy
            }
        }
    }
}

/// One operation of a combat goal of `kind` over the goals' host `h` (the texts appended through `text`; the
/// location and destination in `point`). The operation's result.
#[allow(clippy::too_many_arguments)]
pub fn body<H: GoalHost>(
    op: GoalAction,
    kind: u8,
    goal: Option<GoalId>,
    a: u64,
    b: u64,
    point: &mut [f32; 3],
    h: &mut H,
    text: &mut dyn FnMut(&str),
    sim_world: &mut crate::World,
) -> i64 {
    // The operations on a unit name it in `a`, the others pass numbers.
    let unit = UnitHandle::from_u64(a);
    // Direct kind calls have no prepared arena record.
    if needs_snapshot(kind, op) {
        let plan = read_goal(h.session(), goal, |record| CombatRead::read(record, kind, op, unit), sim_world);
        return plan.deliver(op, goal, (a, b), point, h, text, sim_world);
    }
    if kind == GOAL_HEAL_UNIT {
        return heal_body(op, goal, a, b, point, h, sim_world);
    }
    let ground = kind == GOAL_ATTACK_GROUND;
    let combat_kind = if ground { CombatGoal::AttackGround } else { CombatGoal::AttackUnit };
    match op {
        GoalAction::NewGround => {
            ground_create(h.session(), goal, *point, sim_world);
            0
        }
        GoalAction::NewAttack { convert } => {
            attack::create(h, goal, unit, UnitHandle::from_u64(b), convert, sim_world);
            0
        }
        GoalAction::AttackNewEmpty => {
            attack::create_empty(h.session(), goal, sim_world);
            0
        }
        GoalAction::SetTarget => {
            attack::set_target(h, goal, unit, sim_world);
            0
        }
        GoalAction::RetargetGate => {
            attack::retarget_gate_part(h, goal, sim_world);
            0
        }
        GoalAction::Destroy => {
            if ground {
                goal_drop(h.session(), goal, sim_world);
            } else {
                attack::destroy(h, goal, sim_world);
            }
            0
        }
        GoalAction::Destination => {
            let (out, capture) = attack::destination(h, (goal, kind), unit, bits_of(*point), sim_world);
            *point = floats(out);
            capture.commit(h);
            0
        }
        GoalAction::StartAction => i64::from(ACTION_CHECK_RANGE),
        GoalAction::SetOwner => {
            if !ground {
                attack::set_attacker(h.session(), goal, unit, sim_world);
            }
            0
        }
        GoalAction::Step => {
            h.step(combat_kind, unit, goal, sim_world);
            0
        }
        GoalAction::Evaluate => i64::from(h.evaluate(combat_kind, unit, b as u32, goal, sim_world)),
        GoalAction::Repair => {
            if ground {
                0
            } else {
                let live = crate::units::build::save_has_live_state(a as u32, b as u32);
                i64::from(attack::repair(h, goal, live, sim_world))
            }
        }
        GoalAction::Start => {
            h.start_attack(unit, sim_world);
            0
        }
        GoalAction::ReplaceUnit => {
            if !ground {
                attack::replace_unit(h, goal, unit, UnitHandle::from_u64(b), sim_world);
            }
            0
        }
        GoalAction::SetPathAttempts => {
            if !ground && a == 0 {
                (goal, attack::Sidestep::Reset).commit_for(h.session(), sim_world);
            }
            0
        }
        _ => 0,
    }
}

/// Copy a combat goal. Missing and unknown kinds inherit the attack handler
/// while retaining their original kind in the newly allocated record.
pub(super) fn clone_goal(
    owner: &dyn crate::world::game_hooks::GameWorld,
    kind: u8,
    goal: Option<GoalId>,
    arg: bool,
    sim_world: &mut crate::World,
) -> GoalId {
    CombatCopy::for_kind(kind, goal, arg)
        .unwrap_or(CombatCopy::Attack { kind, source: goal, arg })
        .commit_for(owner, sim_world)
}

/// Safe internal dispatch for combat goal kinds.
pub(crate) fn run_combat_goal(
    owner: &dyn crate::world::game_hooks::GameWorld,
    dispatch: (GoalAction, u8),
    goal: Option<GoalId>,
    targets: (u64, u64),
    io: &mut EeCombatGoalIo,
    table: &EeCombatGoalTable,
    sim_world: &mut crate::World,
) -> i64 {
    let (op, kind) = dispatch;
    let (a, b) = targets;
    if op == GoalAction::Clone {
        io.goal = Some(clone_goal(owner, kind, goal, b != 0, sim_world));
        return 0;
    }
    let mut h = TableHost(table, owner);
    let mut point = [io.f[0], io.f[1], io.f[2]];
    let mut texts: Vec<String> = Vec::new();
    let result = body(op, kind, goal, a, b, &mut point, &mut h, &mut |t: &str| texts.push(t.to_string()), sim_world);
    for t in texts {
        table.append(&t);
    }
    io.f[..3].copy_from_slice(&point);
    result
}

#[cfg(test)]
#[path = "goal_dispatch_tests.rs"]
pub(super) mod tests;
