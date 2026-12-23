//! The main game form's mouse cursor over a unit (`EEUIFMainGame::UpdateCursorKind` and the five decisions it calls:
//! `GetAttackStance`, `GetTransportCommand`, `GetRepairCommand`, `GetCommandOnUnit`, `Fn265D7A`, with the cdecl
//! helpers `EEGetAttackRangeKind` and `EECanEnterUnit`; `User Interface Thread/EEUIFMainGame.cpp`).
//!
//! Every read of the world is one host method ([`CursorHost`]), asked lazily in the original's order: the picked unit
//! (the target), the local player's selected group (by index), an air base's cargo (by selected index and cargo
//! index). The predicates with a cost of their own (the pick, `EEIsSeenBy`, `EEUUGetIsUnitClassTargetable`,
//! `CanGather`, `CanAttackClass`, `EECanHeal`, `EECanConvert`, the release) are asked exactly when the original asked
//! them; plain field reads are asked where the original read them. The answer is the
//! pointer to show.

use crate::rts::mouse::PointerShape;
use ee_base::math::types::Ge3DPoint;
use ee_sim::World;

// The kind flags (`EEUnitClassIDs.h`).
const KIND_CITIZEN: u32 = 1;
const KIND_MILITARY: u32 = 2;
const KIND_PRIEST: u32 = 4;
const KIND_BUILDING: u32 = 0x10;
const KIND_NAVAL_CITIZEN: u32 = 0x40;
const KIND_HELICOPTER_TRANSPORT: u32 = 0x80;
const KIND_LAND_TRANSPORT: u32 = 0x100;
const KIND_NAVAL_TRANSPORT: u32 = 0x200;
const KIND_CAN_ENTER_AIR: u32 = 0x400;
const KIND_CAN_ENTER_LAND: u32 = 0x800;
const KIND_CAN_ENTER_SEA: u32 = 0x1000;
const KIND_CAN_ENTER_FORTRESSES: u32 = 0x2000;
const KIND_FORTRESS: u32 = 0x4000;
const KIND_LONG_RANGE: u32 = 0x8000;
const KIND_SPACE_TRANSPORT: u32 = 0x10000;
const KIND_CAN_ENTER_SPACE: u32 = 0x20000;

const TYPE_AIRPORT: i32 = ee_data::known::unit::B_AIRPORT;
const TYPE_MISSILE_BASE: i32 = ee_data::known::unit::X_MISSILE_BASE;
const TYPE_CP_MISSILE_BASE: i32 = ee_data::known::unit::CP_MISSILE_BASE;
const TYPE_TELEPORTER: i32 = ee_data::known::unit::B_TELEPORTER;
const CATEGORY_FORTRESS: i32 = 0x1d;

/// The selection's first unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FirstUnit {
    None,
    Alive,
    /// No hit points left.
    Dead,
}

/// Whose unit the target is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetOwner {
    LocalPlayer,
    /// An enemy of the local player.
    Enemy,
    Other,
}

/// `EECanConvert`'s answer, with its in-out flag after the call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Conversion {
    pub converts: bool,
    pub shielded: bool,
}

/// The world's reads for the cursor. `unit` is a selected unit's index, `cargo` an index in that unit's cargo.
pub trait CursorHost {
    /// Whether the cursor belongs to the world, including during a facing drag.
    fn mouse_ok(&mut self) -> bool;
    fn first(&mut self, world: &World) -> FirstUnit;
    /// The selected group's kind flags.
    fn flags(&mut self, world: &World) -> u32;
    /// Whether the mouse is in the viewport's view rectangle.
    fn in_view(&mut self) -> bool;
    /// `gUnitPicker.PickUnit(mouse, citizen)`: whether a unit was picked (the host holds it as the target).
    fn pick(&mut self, citizen: u32, world: &mut World) -> bool;
    /// The target's `Dereference`.
    fn release(&mut self, world: &mut World);
    /// `EEIsSeenBy(target, player, true)`.
    fn seen(&mut self, world: &World) -> bool;
    /// `theGroup->FindUnitWithFlags(kind)->CanGather(target, its tile, false, false)`.
    fn can_gather(&mut self, kind: u32, world: &World) -> bool;
    /// Whether the mods let the workers gather from the target.
    fn may_gather(&mut self, _world: &World) -> bool {
        true
    }
    /// `EECanHeal(the selection's first unit, the target's complex unit)`.
    fn can_heal(&mut self, world: &World) -> bool;
    /// The selection's first unit's class is a medic.
    fn first_is_medic(&mut self, world: &World) -> bool;

    /// The target class's kind flags (the "command").
    fn target_kind(&mut self, world: &World) -> u32;
    /// The target is on the map, disabled and not protected (`mTileNode`, `mIsDisabled`, `!IsProtected()`).
    fn target_disabled(&mut self, world: &World) -> bool;
    /// `EEUUGetIsUnitClassTargetable(NULL, target class)`.
    fn target_targetable(&mut self, world: &World) -> bool;
    fn target_owner(&mut self, world: &World) -> TargetOwner;
    fn target_hit_points(&mut self, world: &World) -> i32;
    fn target_max_hit_points(&mut self, world: &World) -> i32;
    /// The target's stats' attack > 0.
    fn target_attacks(&mut self, world: &World) -> bool;
    fn target_type(&mut self, world: &World) -> i32;
    fn target_is_tower(&mut self, world: &World) -> bool;
    fn target_category(&mut self, world: &World) -> i32;
    /// The target is on the map and built (`mTileNode`, `mComplexUnit->mIsBuilt`).
    fn target_enterable(&mut self, world: &World) -> bool;
    fn target_is_complex(&mut self, world: &World) -> bool;
    /// The target's aim point (`EEGetAttackRangeKind`'s).
    fn target_aim(&mut self, world: &World) -> Ge3DPoint;

    fn unit_count(&mut self, world: &World) -> u32;
    fn unit_kind(&mut self, unit: u32, world: &World) -> u32;
    /// The unit's stats' attack > 0.
    fn unit_attacks(&mut self, unit: u32, world: &World) -> bool;
    fn unit_built(&mut self, unit: u32, world: &World) -> bool;
    fn unit_on_map(&mut self, unit: u32, world: &World) -> bool;
    fn unit_cargo_count(&mut self, unit: u32, world: &World) -> u32;
    fn unit_type(&mut self, unit: u32, world: &World) -> i32;
    fn unit_is_air_base(&mut self, unit: u32, world: &World) -> bool;
    fn unit_is_crusader(&mut self, unit: u32, world: &World) -> bool;
    fn unit_is_priest(&mut self, unit: u32, world: &World) -> bool;
    fn unit_is_complex(&mut self, unit: u32, world: &World) -> bool;
    fn unit_position(&mut self, unit: u32, world: &World) -> Ge3DPoint;
    /// The unit's class's minimum range.
    fn unit_min_range(&mut self, unit: u32, world: &World) -> f32;
    /// The unit's `CanAttackClass(target class)`.
    fn unit_can_attack(&mut self, unit: u32, world: &World) -> bool;
    /// `EECanConvert(the unit, the target's complex unit, shielded)`.
    fn unit_convert(&mut self, unit: u32, shielded: bool, world: &mut World) -> Conversion;

    /// The cargo's `CanAttackClass(target class)`.
    fn cargo_can_attack(&mut self, unit: u32, cargo: u32, world: &World) -> bool;
    /// The cargo's stats' attack > 0.
    fn cargo_attacks(&mut self, unit: u32, cargo: u32, world: &World) -> bool;
    fn cargo_position(&mut self, unit: u32, cargo: u32, world: &World) -> Ge3DPoint;
    /// The cargo's class's minimum range.
    fn cargo_min_range(&mut self, unit: u32, cargo: u32, world: &World) -> f32;
}

/// `EECanEnterUnit` (0x63f5a3): whether units of the kind flags `flags` can enter a unit of the kind flags `other`.
pub fn can_enter_unit(flags: u32, other: u32) -> bool {
    let pair = |o: u32, f: u32| other & o == o && flags & f == f;
    pair(KIND_HELICOPTER_TRANSPORT, KIND_CAN_ENTER_AIR)
        || pair(KIND_LAND_TRANSPORT, KIND_CAN_ENTER_LAND)
        || pair(KIND_NAVAL_TRANSPORT, KIND_CAN_ENTER_SEA)
        || pair(KIND_SPACE_TRANSPORT, KIND_CAN_ENTER_SPACE)
        || pair(KIND_FORTRESS, KIND_CAN_ENTER_FORTRESSES)
}

/// `UpdateCursorKind` (0x666f8b): the pointer for the unit under the mouse.
pub fn cursor_kind(h: &mut (impl CursorHost + ?Sized), world: &mut World) -> PointerShape {
    let mut result = PointerShape::Normal;
    let first = h.first(world);
    let flags = h.flags(world);
    if h.mouse_ok() && first == FirstUnit::Alive && flags != 0 && h.in_view() && h.pick(flags & KIND_CITIZEN, world) {
        let allow_dead = !h.seen(world);
        let command = h.target_kind(world);
        if h.target_disabled(world) {
            result = PointerShape::InvalidTarget;
        } else if command != 0 {
            if flags & KIND_BUILDING != 0 {
                let next = attack_stance(h, command, allow_dead, world);
                if next != PointerShape::Normal {
                    result = next;
                }
            }
            if flags & KIND_PRIEST != 0 || h.first_is_medic(world) {
                let next = transport_command(h, command, flags, allow_dead, world);
                if next != PointerShape::Normal {
                    result = next;
                }
            }
            if flags & KIND_NAVAL_CITIZEN == KIND_NAVAL_CITIZEN {
                let next = repair_command(h, world);
                if next != PointerShape::Normal {
                    result = next;
                }
            }
            if flags & KIND_CITIZEN == KIND_CITIZEN {
                let next = command_on_unit(h, command, flags, allow_dead, world);
                if next != PointerShape::Normal {
                    result = next;
                }
            }
            if flags & KIND_MILITARY == KIND_MILITARY {
                let next = military_command(h, command, flags, allow_dead, world);
                if next != PointerShape::Normal {
                    result = next;
                }
            }
        }
        h.release(world);
    }
    result
}

/// `GetAttackStance` (0x665791): the attack cursor for a selection holding armed buildings over an enemy.
fn attack_stance(
    h: &mut (impl CursorHost + ?Sized),
    command: u32,
    _allow_dead: bool,
    world: &mut World,
) -> PointerShape {
    let count = h.unit_count(world);
    let (mut any, mut first, mut healthy) = (false, false, false);
    for i in 0..count {
        if h.unit_kind(i, world) & KIND_BUILDING == 0 || !h.unit_attacks(i, world) {
            continue;
        }
        // the target's attack (as the original: not the building's)
        if h.target_attacks(world) {
            healthy = true;
        }
        any = true;
        if !first {
            first = h.unit_built(i, world);
        }
    }
    if any && h.target_owner(world) == TargetOwner::Enemy && command != 0 && command != 8 {
        if first {
            PointerShape::Attack
        } else if healthy {
            PointerShape::InvalidTarget
        } else {
            PointerShape::Normal
        }
    } else {
        PointerShape::Normal
    }
}

/// `GetCommandOnUnit` (0x66588c): a citizen selection's cursor: gather, repair, enter or attack.
fn command_on_unit(
    h: &mut (impl CursorHost + ?Sized),
    command: u32,
    flags: u32,
    allow_dead: bool,
    world: &mut World,
) -> PointerShape {
    let mut result = PointerShape::Normal;
    let count = h.unit_count(world);
    if h.target_targetable(world) {
        let owner = h.target_owner(world);
        if h.can_gather(KIND_CITIZEN, world) {
            result = gather_pointer(h, world);
        } else if owner == TargetOwner::LocalPlayer {
            let t = h.target_type(world);
            let repairable = command & KIND_BUILDING != 0
                || t == TYPE_MISSILE_BASE
                || t == TYPE_CP_MISSILE_BASE
                || t == TYPE_AIRPORT
                || t == TYPE_TELEPORTER
                || h.target_is_tower(world);
            let hp = h.target_hit_points(world);
            if repairable && (allow_dead || hp > 0 && hp < h.target_max_hit_points(world)) {
                result = PointerShape::Build;
            } else if can_enter_unit(flags, command) && h.target_enterable(world) {
                if h.target_category(world) == CATEGORY_FORTRESS && hp != h.target_max_hit_points(world) {
                    result = PointerShape::Build;
                } else {
                    result = PointerShape::Board;
                }
            }
        } else if owner == TargetOwner::Enemy && h.target_hit_points(world) > 0 {
            for i in 0..count {
                if h.unit_kind(i, world) & KIND_CITIZEN == 0 {
                    continue;
                }
                if h.unit_can_attack(i, world) {
                    result = PointerShape::Attack;
                }
                break;
            }
        }
    }
    result
}

/// `EEGetAttackRangeKind` (0x665a4f): `Attack` when the selection (or an air base's aircraft) can attack the target
/// from beyond its minimum range, `TooClose`, `InvalidTarget` for an armed unit that cannot attack it, else `Normal`.
fn attack_range_kind(
    h: &mut (impl CursorHost + ?Sized),
    command: u32,
    allow_dead: bool,
    world: &mut World,
) -> PointerShape {
    let count = h.unit_count(world);
    if command == 8 || !allow_dead && h.target_hit_points(world) < 1 {
        return PointerShape::Normal;
    }
    let aim = h.target_aim(world);
    let (mut can_attack, mut in_range, mut healthy) = (false, false, false);
    for i in 0..count {
        if can_attack && in_range {
            break;
        }
        if h.unit_on_map(i, world)
            && (h.unit_cargo_count(i, world) == 0 || h.unit_type(i, world) == TYPE_CP_MISSILE_BASE)
        {
            if h.unit_can_attack(i, world) || h.unit_type(i, world) == TYPE_CP_MISSILE_BASE {
                can_attack = true;
                if h.unit_attacks(i, world) {
                    healthy = true;
                }
                if h.unit_is_complex(i, world) {
                    let at = h.unit_position(i, world);
                    let range = h.unit_min_range(i, world);
                    if at.distance_to_squared(aim) >= range * range {
                        in_range = true;
                    }
                }
            }
        } else if h.unit_is_air_base(i, world) {
            let cargo = h.unit_cargo_count(i, world);
            for j in 0..cargo {
                if !h.cargo_can_attack(i, j, world) {
                    continue;
                }
                can_attack = true;
                if h.cargo_attacks(i, j, world) {
                    healthy = true;
                }
                let at = h.cargo_position(i, j, world);
                let range = h.cargo_min_range(i, j, world);
                if at.distance_to_squared(aim) >= range * range {
                    in_range = true;
                }
            }
        }
    }
    if can_attack {
        if in_range {
            PointerShape::Attack
        } else {
            PointerShape::TooClose
        }
    } else if healthy {
        PointerShape::InvalidTarget
    } else {
        PointerShape::Normal
    }
}

/// `Fn265D7A` (0x665d7a): a military selection's cursor: enter, patrol point or the attack range kind.
fn military_command(
    h: &mut (impl CursorHost + ?Sized),
    command: u32,
    flags: u32,
    allow_dead: bool,
    world: &mut World,
) -> PointerShape {
    let mut result = PointerShape::Normal;
    if h.target_targetable(world) {
        match h.target_owner(world) {
            TargetOwner::LocalPlayer => {
                if can_enter_unit(flags, command) && h.target_enterable(world) {
                    result = PointerShape::Board;
                } else if command == 0x20 {
                    result = PointerShape::Patrol;
                }
            }
            TargetOwner::Enemy => {
                result = attack_range_kind(h, command, allow_dead, world);
                if result == PointerShape::Attack && allow_dead && flags & KIND_LONG_RANGE == KIND_LONG_RANGE {
                    result = PointerShape::NoSight;
                }
            }
            TargetOwner::Other => {}
        }
    }
    result
}

/// `GetRepairCommand` (0x665e35): a fishing boat selection's gather cursor.
fn repair_command(h: &mut (impl CursorHost + ?Sized), world: &mut World) -> PointerShape {
    if h.target_targetable(world) && h.can_gather(KIND_NAVAL_CITIZEN, world) {
        gather_pointer(h, world)
    } else {
        PointerShape::Normal
    }
}

/// The pointer over what the selected workers gather from: a red X when a mod refuses it.
fn gather_pointer(h: &mut (impl CursorHost + ?Sized), world: &World) -> PointerShape {
    if h.may_gather(world) {
        PointerShape::Gather
    } else {
        PointerShape::InvalidCalamity
    }
}

/// `GetTransportCommand` (0x665e89): a priest or medic selection's cursor: heal, enter, convert, shielded or attack.
fn transport_command(
    h: &mut (impl CursorHost + ?Sized),
    command: u32,
    flags: u32,
    allow_dead: bool,
    world: &mut World,
) -> PointerShape {
    let mut result = PointerShape::Normal;
    if h.target_targetable(world) {
        let owner = h.target_owner(world);
        if owner != TargetOwner::Enemy {
            if h.can_heal(world) {
                result = PointerShape::Heal;
            }
            if owner == TargetOwner::LocalPlayer && can_enter_unit(flags, command) && h.target_enterable(world) {
                result = PointerShape::Board;
            }
        } else if h.target_is_complex(world) {
            let (mut convert, mut shielded) = (false, false);
            let mut i = 0;
            while i < h.unit_count(world) {
                if convert || shielded {
                    break;
                }
                if !h.unit_is_crusader(i, world) {
                    convert = if h.unit_is_priest(i, world) {
                        let answer = h.unit_convert(i, shielded, world);
                        shielded = answer.shielded;
                        answer.converts
                    } else {
                        false
                    };
                }
                i += 1;
            }
            result = if convert {
                PointerShape::Convert
            } else if shielded {
                PointerShape::ProtectedConversion
            } else {
                attack_range_kind(h, command, allow_dead, world)
            };
        }
    }
    result
}

#[cfg(test)]
mod tests;
