//! Unit and combat goals share a single set of typed requests.

use crate::combat::goal_attack::{self as attack, attack_of_for};
use crate::combat::goal_heal::{self as heal, heal_of_for, ACTION_TURN_TO_FACE_HEALEE, GOAL_HEAL_UNIT};
use crate::combat::goal_objects::{
    goal_drop, ground_create, ground_destination, ground_load, ground_of_for, ground_save, read_goal, EeCombatGoalIo,
    EeCombatGoalTable, GoalCapture, GoalHost, TableHost, ACTION_CHECK_RANGE,
};
use crate::units::goal_obj::{GoalMutation, GoalRecord};
use crate::units::rust_goal::GoalAction;

/// `kGoalAttackUnit`, `kGoalAttackGround`.
pub const GOAL_ATTACK_UNIT: u8 = 2;
pub const GOAL_ATTACK_GROUND: u8 = 3;
use crate::combat::goals::CombatGoal;

/// These queries need only the goal and its linked units. Keep the answer
/// with the generation selected by the caller, including the patient's
/// current position. A heal goal with no patient preserves the input point.
pub(crate) enum CombatAnswer {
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
            GOAL_HEAL_UNIT => (record.heal().target != 0).then(|| heal::current_location(record, [0; 3])),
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

pub(crate) fn prepare_read(record: GoalRecord<'_>, action: GoalAction) -> Option<CombatAnswer> {
    let kind = record.base?.kind;
    (matches!(kind, GOAL_ATTACK_UNIT | GOAL_ATTACK_GROUND | GOAL_HEAL_UNIT) && is_read(action))
        .then(|| answer(record, kind, action))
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
    fn id(&mut self, unit: u64) -> u32 {
        self.host.text_id(unit)
    }
    fn name(&mut self, unit: u64) -> String {
        self.host.description(unit).0
    }
    fn tile(&mut self, unit: u64) -> (i32, i32) {
        self.host.text_tile(unit)
    }
    fn hit_points(&mut self, unit: u64) -> i32 {
        self.host.text_health(unit)
    }
}

/// The ground goal's texts: the out-of-synch dump, the debug line and text.
fn ground_text<H: GoalHost + ?Sized>(op: GoalAction, goal: u64, h: &mut TextHost<'_, H>) {
    let t = floats(ground_of_for(h.host.session(), goal).target);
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
fn attack_text<H: GoalHost + ?Sized>(op: GoalAction, goal: u64, h: &mut TextHost<'_, H>) {
    let a = attack_of_for(h.host.session(), goal);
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
            let (id, name) = (h.id(a.attacker), h.name(a.attacker));
            append(h, &format!("EEUGAttackUnit::DumpOOSInformation - The attacking unit #{id:08x} is a {name}\n"));
            let (id, name) =
                if a.target != 0 { (h.id(a.target), h.name(a.target)) } else { (0xffff_ffff, "???".to_string()) };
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
            if a.target != 0 {
                let (id, hp) = (h.id(a.target), h.hit_points(a.target));
                append(h, &format!(" unit (uid {}, hp {}):", id & 0xff_ffff, hp));
            }
        }
        _ => {
            append(h, "Attack\n");
            if a.target == 0 {
                return;
            }
            let (name, max) = h.host.description(a.target);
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
fn heal_text<H: GoalHost + ?Sized>(op: GoalAction, goal: u64, h: &mut TextHost<'_, H>) {
    let x = heal_of_for(h.host.session(), goal);
    match op {
        GoalAction::Dump => {
            let id = if x.target != 0 { h.id(x.target) } else { 0xffff_ffff };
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
            if x.target == 0 {
                return;
            }
            let (name, max) = h.host.description(x.target);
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
    goal: u64,
    a: u64,
    b: u64,
    point: &mut [f32; 3],
    h: &mut H,
    text: &mut dyn FnMut(&str),
) -> i64 {
    match op {
        GoalAction::NewHeal => {
            heal::create(h, goal, a);
            0
        }
        GoalAction::HealNewEmpty => {
            heal::create_empty(h.session(), goal);
            0
        }
        GoalAction::Destroy => {
            heal::destroy(h, goal);
            0
        }
        GoalAction::Dump | GoalAction::DebugLine | GoalAction::DebugText => {
            heal_text(op, goal, &mut TextHost { host: h, append: text });
            0
        }
        GoalAction::Destination => {
            *point = floats(heal::destination(h, goal, a, bits_of(*point)));
            0
        }
        GoalAction::StartAction => ACTION_TURN_TO_FACE_HEALEE,
        GoalAction::Step => {
            h.step(CombatGoal::Heal, a, goal);
            0
        }
        GoalAction::Evaluate => i64::from(h.evaluate(CombatGoal::Heal, a, b as u32, goal)),
        GoalAction::Load => i64::from(heal::load(h, goal)),
        GoalAction::Save => i64::from(heal::save(h, goal)),
        GoalAction::Repair => i64::from(heal::repair(h, goal)),
        GoalAction::ReplaceUnit => {
            heal::replace_unit(h, goal, a, b);
            0
        }
        GoalAction::Suits => i64::from(heal::suits(h, goal, a)),
        GoalAction::Work => {
            heal::work(h, goal, a);
            0
        }
        // the start (empty), the owner, the path attempts, the base goal's empty slots
        _ => 0,
    }
}

/// The source record, allocation and constructor share one World. None
/// of these constructors dispatches callbacks or releases an existing goal.
pub(crate) enum CombatCopy {
    Attack { kind: u8, source: u64, arg: bool },
    Ground(u64, bool),
    Heal(u64, bool),
}

impl CombatCopy {
    pub(crate) fn for_kind(kind: u8, source: u64, arg: bool) -> Option<Self> {
        Some(match kind {
            GOAL_ATTACK_UNIT => Self::Attack { kind, source, arg },
            GOAL_ATTACK_GROUND => Self::Ground(source, arg),
            GOAL_HEAL_UNIT => Self::Heal(source, arg),
            _ => return None,
        })
    }
}

impl GoalMutation for CombatCopy {
    type Pending = u64;
    fn prepare_in(self, world: &mut crate::World) -> u64 {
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
    goal: u64,
    a: u64,
    b: u64,
    point: &mut [f32; 3],
    h: &mut H,
    text: &mut dyn FnMut(&str),
) -> i64 {
    // Direct kind calls have no prepared arena record.
    if is_read(op) {
        return read_goal(h.session(), goal, |record| answer(record, kind, op)).apply(point);
    }
    if op == GoalAction::Clone {
        // Missing and unknown kinds inherit the attack handler while
        // retaining their original kind in the newly allocated record.
        let copy =
            CombatCopy::for_kind(kind, goal, b != 0).unwrap_or(CombatCopy::Attack { kind, source: goal, arg: b != 0 });
        return copy.commit_for(h.session()) as i64;
    }
    if kind == GOAL_HEAL_UNIT {
        return heal_body(op, goal, a, b, point, h, text);
    }
    let ground = kind == GOAL_ATTACK_GROUND;
    let combat_kind = if ground { CombatGoal::AttackGround } else { CombatGoal::AttackUnit };
    match op {
        GoalAction::NewGround => {
            ground_create(h.session(), goal, *point);
            0
        }
        GoalAction::NewAttack { convert } => {
            attack::create(h, goal, a, b, convert);
            0
        }
        GoalAction::AttackNewEmpty => {
            attack::create_empty(h.session(), goal);
            0
        }
        GoalAction::SetTarget => {
            attack::set_target(h, goal, a);
            0
        }
        GoalAction::RetargetGate => {
            attack::retarget_gate_part(h, goal);
            0
        }
        GoalAction::Destroy => {
            if ground {
                goal_drop(h.session(), goal);
            } else {
                attack::destroy(h, goal);
            }
            0
        }
        GoalAction::Dump | GoalAction::DebugLine | GoalAction::DebugText => {
            let mut t = TextHost { host: h, append: text };
            if ground {
                ground_text(op, goal, &mut t);
            } else {
                // (the base goal's dump that followed is empty)
                attack_text(op, goal, &mut t);
            }
            0
        }
        GoalAction::Destination => {
            let (out, capture) = if ground {
                ground_destination(h, goal, a)
            } else {
                attack::destination(h, (goal, kind), a, bits_of(*point))
            };
            *point = floats(out);
            capture.commit(h);
            0
        }
        GoalAction::StartAction => i64::from(ACTION_CHECK_RANGE),
        GoalAction::SetOwner => {
            if !ground {
                attack::set_attacker(h.session(), goal, a);
            }
            0
        }
        GoalAction::Step => {
            h.step(combat_kind, a, goal);
            0
        }
        GoalAction::Evaluate => i64::from(h.evaluate(combat_kind, a, b as u32, goal)),
        GoalAction::Load => {
            if ground {
                i64::from(ground_load(h, goal))
            } else {
                let live = crate::units::build::save_has_live_state(a as u32, b as u32);
                i64::from(attack::load(h, goal, a as u32, b as u32, live))
            }
        }
        GoalAction::Save => {
            if ground {
                i64::from(ground_save(h, goal))
            } else {
                // the version's flags (`a`, `b`: the major and minor version)
                let live = crate::units::build::save_has_live_state(a as u32, b as u32);
                i64::from(attack::save(h, goal, live, a as u32 > 0 || b as u32 >= 275))
            }
        }
        GoalAction::Repair => {
            if ground {
                0
            } else {
                let live = crate::units::build::save_has_live_state(a as u32, b as u32);
                i64::from(attack::repair(h, goal, live))
            }
        }
        GoalAction::Start => {
            h.start_attack(a);
            0
        }
        GoalAction::ReplaceUnit => {
            if !ground {
                attack::replace_unit(h, goal, a, b);
            }
            0
        }
        GoalAction::Suits => {
            let (result, observation) = read_goal(h.session(), goal, |record| {
                let (result, target, point) = if ground {
                    (record.has_projectile(a), 0, record.ground().target)
                } else {
                    (record.suits(a), record.attack().target, [0; 3])
                };
                (result, record.observe(a, target, GoalCapture::Suits { kind, result, point }))
            });
            observation.commit(h);
            i64::from(result)
        }
        GoalAction::SetPathAttempts => {
            if !ground && a == 0 {
                (goal, attack::Sidestep::Reset).commit_for(h.session());
            }
            0
        }
        _ => 0,
    }
}

/// Safe internal dispatch for combat goal kinds.
pub(crate) fn run_combat_goal(
    owner: &dyn crate::world::game_hooks::GameWorld,
    dispatch: (GoalAction, u8),
    goal: u64,
    targets: (u64, u64),
    io: &mut EeCombatGoalIo,
    table: &EeCombatGoalTable,
) -> i64 {
    let (op, kind) = dispatch;
    let (a, b) = targets;
    let mut h = TableHost(table, owner);
    let mut point = [io.f[0], io.f[1], io.f[2]];
    let mut texts: Vec<String> = Vec::new();
    let result = body(op, kind, goal, a, b, &mut point, &mut h, &mut |t: &str| texts.push(t.to_string()));
    for t in texts {
        table.append(&t);
    }
    io.f[..3].copy_from_slice(&point);
    result
}

#[cfg(test)]
#[path = "goal_dispatch_tests.rs"]
mod tests;
