//! The simulation capture's combat records (`ee/EESimCapture.h`; `EECombatCapture` in `ee/EECombatFormulas.h`):
//! the tag, the input record's bytes, the output's bytes. `replay` recomputes each output here and compares it byte
//! for byte; the gate (`tools/sim_capture.py replay`) runs it over captures of the C++ formulas.

use crate::combat::decide::*;
use crate::combat::*;
use crate::unit_ids::EEUnitGoalKind;
use crate::world::unit_fields::EeUnitsRtsUnitFields;
use std::collections::BTreeMap;

/// The tags (the little-endian u32 of the four letters) and their formulas' names.
pub const TAGS: [(&[u8; 4], &str); 37] = [
    (b"CBAF", "attack factor"),
    (b"CBDM", "damage"),
    (b"CBEL", "elevation"),
    (b"CBMO", "morale"),
    (b"CBTH", "hit points"),
    (b"CBDE", "damage effect"),
    (b"CBRG", "regenerate"),
    (b"CBTM", "garrison timer"),
    (b"CBHL", "heal"),
    (b"CBHS", "heal step"),
    (b"CBCC", "conversion cost"),
    (b"CBCV", "conversion"),
    (b"CBBP", "ballistic pitch"),
    (b"CBPA", "projectile arc"),
    (b"CBRH", "range to hit"),
    (b"CBRC", "can reach"),
    (b"CBRW", "work reach"),
    (b"CBRT", "gather reach"),
    (b"CBHR", "heal range"),
    (b"CBDT", "damage row"),
    (b"CBCN", "can convert"),
    (b"CBCH", "can heal"),
    (b"CBDP", "drop point (model and tile)"),
    (b"CBTL", "tile line"),
    (b"CBWP", "weapon tag point height"),
    (b"CBLS", "shot launch"),
    (b"CBLT", "turret launch"),
    (b"CBAP", "attach point"),
    (b"CBPJ", "projectile launch step"),
    (b"CBPS", "projectile step"),
    (b"CBMA", "missile acceleration"),
    (b"CBMH", "missile homing"),
    (b"CBFS", "new target screen"),
    (b"CBHD", "hit distance"),
    (b"CBGI", "ground impact"),
    (b"CBWI", "water impact"),
    (b"CBEW", "effect weapon point"),
];

pub fn tag(name: &[u8; 4]) -> u32 {
    u32::from_le_bytes(*name)
}

/// One record of a capture file: its tag and payload.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Record<'a> {
    pub tag: u32,
    pub payload: &'a [u8],
}

/// Splits a capture file into records; `Err` names the offset of a truncated one.
pub fn records(data: &[u8]) -> Result<Vec<Record<'_>>, String> {
    let mut out = Vec::new();
    let mut at = 0usize;
    while at < data.len() {
        if data.len() - at < 8 {
            return Err(format!("truncated record header at {at}"));
        }
        let tag = u32::from_le_bytes(data[at..at + 4].try_into().unwrap());
        let size = u32::from_le_bytes(data[at + 4..at + 8].try_into().unwrap()) as usize;
        at += 8;
        if data.len() - at < size {
            return Err(format!("truncated record payload at {at}"));
        }
        out.push(Record { tag, payload: &data[at..at + size] });
        at += size;
    }
    Ok(out)
}

/// The records here are 4-byte integer and float fields only, serialized in little-endian capture order.
pub trait Plain: Copy {
    /// Encoded length, independent of field placement and padding in memory.
    const WIRE_SIZE: usize;

    fn read_le(r: &mut &[u8]) -> Self;
    fn write_le(&self, out: &mut Vec<u8>);
}

impl Plain for f32 {
    const WIRE_SIZE: usize = 4;

    fn read_le(r: &mut &[u8]) -> Self {
        let (head, rest) = r.split_at(4);
        *r = rest;
        f32::from_le_bytes(head.try_into().unwrap())
    }
    fn write_le(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.to_bits().to_le_bytes());
    }
}

impl Plain for i32 {
    const WIRE_SIZE: usize = 4;

    fn read_le(r: &mut &[u8]) -> Self {
        let (head, rest) = r.split_at(4);
        *r = rest;
        i32::from_le_bytes(head.try_into().unwrap())
    }
    fn write_le(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.to_le_bytes());
    }
}

impl Plain for u32 {
    const WIRE_SIZE: usize = 4;

    fn read_le(r: &mut &[u8]) -> Self {
        let (head, rest) = r.split_at(4);
        *r = rest;
        u32::from_le_bytes(head.try_into().unwrap())
    }
    fn write_le(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.to_le_bytes());
    }
}

impl<T: Plain, const N: usize> Plain for [T; N] {
    const WIRE_SIZE: usize = N * T::WIRE_SIZE;

    fn read_le(r: &mut &[u8]) -> Self {
        std::array::from_fn(|_| T::read_le(r))
    }
    fn write_le(&self, out: &mut Vec<u8>) {
        for item in self {
            item.write_le(out);
        }
    }
}

// Infer the field type from its accessor so the codec needs only one list of fields.
const fn field_width<R, F: Plain>(_: fn(&R) -> &F) -> usize {
    F::WIRE_SIZE
}

/// A field that names one of a few cases: the record holds its number. A number of no case reads as `$other`.
macro_rules! plain_case {
    ($ty:path: $($case:ident),+; else $other:ident) => {
        impl Plain for $ty {
            const WIRE_SIZE: usize = 4;

            fn read_le(r: &mut &[u8]) -> Self {
                let number = i32::read_le(r);
                [$(Self::$case),+].into_iter().find(|&case| case as i32 == number).unwrap_or(Self::$other)
            }
            fn write_le(&self, out: &mut Vec<u8>) {
                (*self as i32).write_le(out);
            }
        }
        impl crate::combat::captured::CaptureBytes for $ty {
            fn write_capture_bytes(&self, out: &mut Vec<u8>) {
                <Self as Plain>::write_le(self, out);
            }
        }
    };
}

/// A class's category by its number; none (no class) and a number of no category are `u32::MAX`.
impl Plain for crate::ids::FamilyId {
    const WIRE_SIZE: usize = i32::WIRE_SIZE;

    fn read_le(r: &mut &[u8]) -> Self {
        Self::new(i32::read_le(r))
    }
    fn write_le(&self, out: &mut Vec<u8>) {
        self.raw().write_le(out);
    }
}

impl Plain for Option<crate::unit_ids::EEUnitCategory> {
    const WIRE_SIZE: usize = 4;

    fn read_le(r: &mut &[u8]) -> Self {
        crate::unit_ids::EEUnitCategory::from_id(u32::read_le(r))
    }
    fn write_le(&self, out: &mut Vec<u8>) {
        self.map_or(u32::MAX, |category| category as u32).write_le(out);
    }
}

/// The kind of a unit's goal by its number, -1 for none.
impl Plain for Option<crate::unit_ids::EEUnitGoalKind> {
    const WIRE_SIZE: usize = 4;

    fn read_le(r: &mut &[u8]) -> Self {
        EEUnitGoalKind::from_id(u32::read_le(r))
    }
    fn write_le(&self, out: &mut Vec<u8>) {
        self.map_or(-1, |kind| kind as i32).write_le(out);
    }
}

/// A unit's tile, both numbers -10000 off the map.
impl Plain for Option<[i32; 2]> {
    const WIRE_SIZE: usize = 8;

    fn read_le(r: &mut &[u8]) -> Self {
        let [x, y] = <[i32; 2]>::read_le(r);
        EeUnitsRtsUnitFields::tile_from_numbers(x, y)
    }
    fn write_le(&self, out: &mut Vec<u8>) {
        self.unwrap_or([EeUnitsRtsUnitFields::OFF_MAP; 2]).write_le(out);
    }
}

/// A point to measure from, both numbers -10000 for none.
impl Plain for Option<[f32; 2]> {
    const WIRE_SIZE: usize = 8;

    fn read_le(r: &mut &[u8]) -> Self {
        let point = <[f32; 2]>::read_le(r);
        (point[0] != EeUnitsRtsUnitFields::OFF_MAP as f32).then_some(point)
    }
    fn write_le(&self, out: &mut Vec<u8>) {
        self.unwrap_or([EeUnitsRtsUnitFields::OFF_MAP as f32; 2]).write_le(out);
    }
}

impl Plain for crate::combat::impact::HeldGoal {
    const WIRE_SIZE: usize = 8;

    fn read_le(r: &mut &[u8]) -> Self {
        let (held, kind) = (i32::read_le(r), u32::read_le(r));
        Self(crate::unit_ids::EEUnitGoalKind::from_id(kind).filter(|_| held != 0))
    }
    fn write_le(&self, out: &mut Vec<u8>) {
        i32::from(self.0.is_some()).write_le(out);
        self.0.map_or(0, |kind| kind as i32).write_le(out);
    }
}

/// An id by its number. A number of no case reads as the invalid one.
macro_rules! plain_id {
    ($($ty:ty),+) => {$(
        impl Plain for $ty {
            const WIRE_SIZE: usize = 4;

            fn read_le(r: &mut &[u8]) -> Self {
                Self::from_id(u32::read_le(r)).unwrap_or_default()
            }
            fn write_le(&self, out: &mut Vec<u8>) {
                (*self as u32).write_le(out);
            }
        }
    )+};
}
plain_id!(crate::unit_ids::EEUnitActionID, crate::unit_ids::EEUnitTriggerID);

plain_case!(crate::combat::impact::ImpactKind:
    ProjectileGround, ProjectileWater, MissileGround, MissileWater, TorpedoGround; else TorpedoGround);
plain_case!(crate::combat::impact::ImpactGoal: None, Ground, Water; else None);
plain_case!(crate::combat::launch::LaunchKind: Shot, Turret, AttachPoint; else Shot);
plain_case!(crate::combat::geometry::WeaponPointKind: Bare, Turret, TagPoint, BoxCorner, ModelDefault; else BoxCorner);
plain_case!(crate::combat::screen::ScreenKind: Melee, NearOldTarget; else Melee);
plain_case!(crate::combat::goals::CombatGoal:
    AttackUnit, AttackGround, Heal, Projectile, Missile, Torpedo; else AttackUnit);
plain_case!(crate::combat::goals::TriggerAction: None, AttackImpactUnit; else None);
plain_case!(crate::combat::decide::DropKind: Goal, Model, Tile, None; else None);
plain_case!(crate::game_ids::EEDamageForm: kDamageDirect, kDamageSplash, kDamageTrample; else kDamageTrample);

macro_rules! impl_plain {
    ($ty:path { $($field:ident),+ $(,)? }) => {
        impl Plain for $ty {
            const WIRE_SIZE: usize = 0 $(+ field_width(|record: &Self| &record.$field))+;

            fn read_le(r: &mut &[u8]) -> Self {
                Self { $($field: Plain::read_le(r)),+ }
            }
            fn write_le(&self, out: &mut Vec<u8>) {
                $(self.$field.write_le(out);)+
            }
        }
        impl crate::combat::captured::CaptureBytes for $ty {
            fn write_capture_bytes(&self, out: &mut Vec<u8>) {
                <Self as Plain>::write_le(self, out);
            }
        }
    };
}

impl_plain!(EeCombatAttackFactorIn {
    factor,
    attackable,
    players_present,
    attacker_human,
    target_human,
    has_rule,
    scale_human_target,
    scale_human_attacker
});
impl_plain!(EeCombatDamageIn {
    form,
    attack,
    attack_factor,
    weapon_factor,
    armor,
    elevation,
    fanatic,
    same_player,
    allied,
    herd,
    friendly_factor,
    minimum_damage,
    fanatic_factor,
    elevation_step,
    ally_factor,
    herd_ally_factor,
    trample_damage,
    trample_threshold
});
impl_plain!(EeCombatDamageOut { hit, amount });
impl_plain!(EeCombatElevationIn {
    applies,
    own_z,
    target_z,
    high_height,
    low_height,
    high_bonus,
    high_factor,
    low_factor
});
impl_plain!(EeCombatMoraleIn { value, positive, negative, positive_share, negative_share });
impl_plain!(EeCombatHitPointsIn { hit_points, damage, max_hit_points });
impl_plain!(EeCombatHitPointsOut { hit_points, badly_hurt });
impl_plain!(EeCombatDamageEffectIn { old_hit_points, hit_points, max_hit_points, threshold });
impl_plain!(EeCombatRegenerateIn { timer, tick_ms, hit_points, regeneration, max_hit_points, interval });
impl_plain!(EeCombatRegenerateOut { timer, hit_points, set });
impl_plain!(EeCombatTimerIn { timer, tick_ms, interval });
impl_plain!(EeCombatTimerOut { timer, due });
impl_plain!(EeCombatHealIn { hit_points, healing, max_hit_points });
impl_plain!(EeCombatHealOut { hit_points, set });
impl_plain!(EeCombatHealStepIn { elapsed, tick_ms });
impl_plain!(EeCombatHealStepOut { elapsed, due });
impl_plain!(EeCombatConversionCostIn { cost, power });
impl_plain!(EeCombatConversionIn { work_timer, tick_seconds, resistance, adaptation, rate, factor });
impl_plain!(EeCombatConversionOut { timer, due, threshold, miss_timer });
impl_plain!(EeCombatBallisticIn { from_x, from_y, from_z, to_x, to_y, to_z, speed, acceleration, high });
impl_plain!(EeCombatBallisticOut { reached, angle });
impl_plain!(EeCombatArcIn { flight_time_ms, gravity, pitch, meteor, max_velocity, launcher_speed, own_speed });
impl_plain!(EeCombatArcOut { move_y, move_z, pitch });
impl_plain!(EeCombatRangeIn { range, heal_range, crusader, distance_squared, building, inner_sphere });
impl_plain!(EeCombatReachIn { distance_squared, radius, other_radius, scale, flag_a, flag_b });
impl_plain!(EeCombatDamageRowIn { percent, scale, twin1, twin2 });
impl_plain!(EeCombatDamageRowOut { base, scaled1, scaled2 });
impl_plain!(EeCombatCanConvertIn {
    crusader,
    building_priest,
    adaptation,
    same_player,
    enemy,
    conversion_rate,
    target_disabled,
    target_protected,
    resistance,
    target_town_center,
    target_settlement,
    target_hit_points,
    attackable,
    damage,
    same_category,
    converts_priests,
    power,
    cost,
    target_land_priest,
    converts_buildings,
    target_land_building,
    at_copper,
    priest_x,
    priest_y,
    priest_z,
    target_x,
    target_y,
    target_z,
    range,
    priest_cyber,
    target_cyber,
    shielded
});
impl_plain!(EeCombatCanConvertOut { result, flag_written, flag });
impl_plain!(EeCombatCanHealIn {
    has_set,
    repairable,
    hit_points,
    maximum,
    threshold,
    same_unit,
    same_player,
    allied,
    in_set
});
impl_plain!(EeCombatDropIn {
    kind,
    offset,
    scale,
    built,
    hit_points,
    max_hit_points,
    transformation,
    tile_x,
    tile_y,
    tile_height
});
impl_plain!(EeCombatDropOut { x, y, z });
impl_plain!(crate::combat::geometry::EeCombatWeaponIn {
    kind,
    list_present,
    location,
    scale,
    turret,
    yaw,
    point,
    top,
    chain
});
impl_plain!(crate::combat::launch::EeCombatLaunchIn {
    kind,
    special,
    has_special,
    capital,
    legionnaire,
    point_count,
    weapon_index,
    building,
    turn,
    location,
    scale,
    yaw,
    point,
    target,
    chain
});
impl_plain!(crate::combat::launch::EeCombatLaunchOut { index, flaming, result, launch, point, tile });
impl_plain!(crate::combat::flight::EeCombatFlightIn {
    location,
    start,
    target,
    yaw,
    move_y,
    move_z,
    pitch,
    gravity,
    step,
    speed,
    max_speed,
    accel,
    max_angular,
    ground_read,
    ground_z
});
impl_plain!(crate::combat::flight::EeCombatFlightOut { moved, speed, matrix });
impl_plain!(crate::combat::screen::EeCombatScreenIn { kind, hit_points, range, read, distance });
impl_plain!(crate::combat::screen::EeCombatHitDistanceIn { from, to, center });
impl_plain!(crate::combat::impact::EeCombatImpactIn {
    kind,
    bomb,
    flight_time,
    start_z,
    position,
    tile_present,
    tile_height,
    goal,
    goal_location,
    target_building,
    target_tile,
    target_size,
    unit_tile,
    shell_hole,
    launcher_cp_base,
    launcher_missile_base,
    ground_read,
    ground_z,
    on_target_read,
    on_target,
    same_tile_read,
    same_tile,
    move_read,
    can_move
});
impl_plain!(crate::combat::impact::EeCombatImpactOut { result, stage, goal, goal_point, decal, place, offset });
impl_plain!(crate::combat::goals::EeCombatRead { code, value });
impl_plain!(crate::combat::goals::EeCombatConditionIn {
    kind,
    event,
    unit_id,
    target_id,
    goal_kind,
    human,
    range,
    reload_timer,
    reload_time,
    fire_over_walls,
    herd,
    crusader,
    convert,
    paratrooper_bomber,
    cloaked,
    flight_time,
    flight_time_max,
    heal_threshold,
    has_target,
    target_hp,
    target_tile,
    goal_tile,
    target_complex,
    target_velocity,
    target_cloakable,
    target_cloaked,
    target_cloak_radius,
    target_container,
    target_same_player,
    target_enemy,
    target_enemy_of,
    target_family,
    target_category,
    target_land_building,
    target_attack,
    target_max_hp,
    reads,
    log
});
impl_plain!(crate::combat::goals::EeCombatConditionOut { result, action });
impl_plain!(crate::combat::goals::EeCombatStepOp { op, arg, value });
impl_plain!(crate::combat::goals::EeCombatStepIn {
    kind,
    command,
    unit_id,
    target_id,
    reload_time,
    fire_over_walls,
    count,
    log
});

fn bytes_of<T: Plain>(value: &T) -> Vec<u8> {
    let mut out = Vec::with_capacity(T::WIRE_SIZE);
    value.write_le(&mut out);
    debug_assert_eq!(out.len(), T::WIRE_SIZE);
    out
}

fn from_bytes<T: Plain>(mut bytes: &[u8]) -> T {
    assert_eq!(bytes.len(), T::WIRE_SIZE);
    let value = T::read_le(&mut bytes);
    debug_assert!(bytes.is_empty());
    value
}

/// Recomputes one record's output: `None` for a tag that is not a combat formula's, `Err` for a payload of the
/// wrong size, else whether the output is the captured one, byte for byte.
fn check<I: Plain + crate::combat::captured::CaptureBytes, O: Plain + crate::combat::captured::CaptureBytes>(
    payload: &[u8],
    formula: impl Fn(&I) -> O,
) -> Result<bool, String> {
    let (input_size, output_size) = (I::WIRE_SIZE, O::WIRE_SIZE);
    if payload.len() != input_size + output_size {
        return Err(format!("payload of {} bytes, not {}", payload.len(), input_size + output_size));
    }
    let input: I = from_bytes(&payload[..input_size]);
    Ok(bytes_of(&formula(&input)) == payload[input_size..])
}

/// Recomputes a record (see `check`).
pub fn replay(record: &Record) -> Option<Result<bool, String>> {
    let p = record.payload;
    let t = record.tag;
    Some(if t == tag(b"CBAF") {
        check(p, attack_factor)
    } else if t == tag(b"CBDM") {
        check(p, damage)
    } else if t == tag(b"CBEL") {
        check(p, elevation)
    } else if t == tag(b"CBMO") {
        check(p, morale)
    } else if t == tag(b"CBTH") {
        check(p, hit_points)
    } else if t == tag(b"CBDE") {
        check(p, damage_effect)
    } else if t == tag(b"CBRG") {
        check(p, regenerate)
    } else if t == tag(b"CBTM") {
        check(p, timer)
    } else if t == tag(b"CBHL") {
        check(p, heal)
    } else if t == tag(b"CBHS") {
        check(p, heal_step)
    } else if t == tag(b"CBCC") {
        check(p, conversion_cost)
    } else if t == tag(b"CBCV") {
        check(p, conversion)
    } else if t == tag(b"CBBP") {
        check(p, ballistic)
    } else if t == tag(b"CBPA") {
        check(p, arc)
    } else if t == tag(b"CBRH") {
        check(p, range)
    } else if t == tag(b"CBRC") {
        check(p, can_reach)
    } else if t == tag(b"CBRW") {
        check(p, work_reach)
    } else if t == tag(b"CBRT") {
        check(p, gather_reach)
    } else if t == tag(b"CBHR") {
        check(p, |v: &[f32; 2]| within_range(v[0], v[1]))
    } else if t == tag(b"CBDT") {
        check(p, damage_row)
    } else if t == tag(b"CBCN") {
        check(p, can_convert)
    } else if t == tag(b"CBCH") {
        check(p, can_heal)
    } else if t == tag(b"CBDP") {
        // the input, then the point and the target's id: only the model's and the tile's point are computed here
        let size = EeCombatDropIn::WIRE_SIZE;
        if p.len() != size + 16 {
            return Some(Err(format!("payload of {} bytes, not {}", p.len(), size + 16)));
        }
        let input: EeCombatDropIn = from_bytes(&p[..size]);
        if input.kind != DropKind::Model && input.kind != DropKind::Tile {
            return None;
        }
        Ok(bytes_of(&drop_point(&input)) == p[size..size + 12])
    } else if t == tag(b"CBTL") {
        // the ends and flags, the count, the tiles
        if p.len() < 28 || p.len() != 28 + 8 * i32_at(p, 24) as usize {
            return Some(Err(format!("payload of {} bytes", p.len())));
        }
        let v: Vec<i32> = (0..p.len() / 4).map(|n| i32_at(p, n * 4)).collect();
        let line = crate::combat::geometry::tile_line([v[0], v[1]], [v[2], v[3]], v[4] != 0, v[5] != 0);
        let tiles: Vec<(i32, i32)> = v[7..].chunks(2).map(|c| (c[0], c[1])).collect();
        Ok(line == tiles)
    } else if t == tag(b"CBWP") {
        // the input, its chain's matrices, the height
        let size = crate::combat::geometry::EeCombatWeaponIn::WIRE_SIZE;
        if p.len() < size + 4 {
            return Some(Err(format!("payload of {} bytes", p.len())));
        }
        let input: crate::combat::geometry::EeCombatWeaponIn = from_bytes(&p[..size]);
        let chain = input.chain.max(0) as usize;
        if p.len() != size + 64 * chain + 4 {
            return Some(Err(format!("payload of {} bytes, not {}", p.len(), size + 64 * chain + 4)));
        }
        let links: Vec<[f32; 16]> = (0..chain).map(|n| from_bytes(&p[size + 64 * n..size + 64 * n + 64])).collect();
        let height = crate::combat::geometry::weapon_height(&input, &links);
        Ok(height.to_bits().to_le_bytes() == p[p.len() - 4..])
    } else if t == tag(b"CBEW") {
        // the site, the input, its chain's matrices, the start
        let size = crate::combat::geometry::EeCombatWeaponIn::WIRE_SIZE;
        if p.len() < 4 + size + 12 {
            return Some(Err(format!("payload of {} bytes", p.len())));
        }
        let input: crate::combat::geometry::EeCombatWeaponIn = from_bytes(&p[4..4 + size]);
        let chain = input.chain.max(0) as usize;
        if p.len() != 4 + size + 64 * chain + 12 {
            return Some(Err(format!("payload of {} bytes, not {}", p.len(), 4 + size + 64 * chain + 12)));
        }
        let at = 4 + size;
        let links: Vec<[f32; 16]> = (0..chain).map(|n| from_bytes(&p[at + 64 * n..at + 64 * n + 64])).collect();
        let point = crate::combat::geometry::weapon_point(&input, &links);
        let bytes: Vec<u8> = [point.x, point.y, point.z].iter().flat_map(|v| v.to_bits().to_le_bytes()).collect();
        Ok(bytes == p[p.len() - 12..])
    } else if t == tag(b"CBFS") {
        check(p, crate::combat::screen::screen)
    } else if t == tag(b"CBHD") {
        check(p, crate::combat::screen::hit_distance)
    } else if t == tag(b"CBPJ") {
        check(p, crate::combat::flight::projectile_launch)
    } else if t == tag(b"CBPS") {
        check(p, crate::combat::flight::projectile_step)
    } else if t == tag(b"CBMA") {
        check(p, crate::combat::flight::missile_accelerate)
    } else if t == tag(b"CBMH") {
        check(p, crate::combat::flight::missile_home)
    } else if t == tag(b"CBGI") || t == tag(b"CBWI") {
        // the record as the test wrote it (its lazy reads), the outcome: the test over its eager part, the host
        // answering from the record, must write both again
        let (size, out) =
            (crate::combat::impact::EeCombatImpactIn::WIRE_SIZE, crate::combat::impact::EeCombatImpactOut::WIRE_SIZE);
        if p.len() != size + out {
            return Some(Err(format!("payload of {} bytes, not {}", p.len(), size + out)));
        }
        let input: crate::combat::impact::EeCombatImpactIn = from_bytes(&p[..size]);
        let (record, outcome) = crate::combat::impact::replay(&input);
        Ok(bytes_of(&record) == p[..size] && bytes_of(&outcome) == p[size..])
    } else if t == tag(b"CBLS") || t == tag(b"CBLT") || t == tag(b"CBAP") {
        // the input, its chain's matrices, the output
        let size = crate::combat::launch::EeCombatLaunchIn::WIRE_SIZE;
        let out = crate::combat::launch::EeCombatLaunchOut::WIRE_SIZE;
        if p.len() < size + out {
            return Some(Err(format!("payload of {} bytes", p.len())));
        }
        let input: crate::combat::launch::EeCombatLaunchIn = from_bytes(&p[..size]);
        let chain = input.chain.max(0) as usize;
        if p.len() != size + 64 * chain + out {
            return Some(Err(format!("payload of {} bytes, not {}", p.len(), size + 64 * chain + out)));
        }
        let links: Vec<[f32; 16]> = (0..chain).map(|n| from_bytes(&p[size + 64 * n..size + 64 * n + 64])).collect();
        Ok(bytes_of(&crate::combat::launch::launch(&input, &links)) == p[size + 64 * chain..])
    } else {
        return None;
    })
}

fn i32_at(p: &[u8], at: usize) -> i32 {
    i32::from_le_bytes(p[at..at + 4].try_into().unwrap())
}

/// Per tag: records, equal records, errors.
pub type Counts = BTreeMap<String, [u64; 3]>;

/// Replays every combat record of a capture file's bytes; the first few differences go to `report`.
pub fn replay_all(data: &[u8], counts: &mut Counts, report: &mut dyn FnMut(String)) -> Result<(), String> {
    for record in records(data)? {
        let Some(result) = replay(&record) else { continue };
        let name = String::from_utf8_lossy(&record.tag.to_le_bytes()).into_owned();
        let entry = counts.entry(name.clone()).or_default();
        entry[0] += 1;
        match result {
            Ok(true) => entry[1] += 1,
            Ok(false) => {
                if entry[0] - entry[1] - entry[2] <= 3 {
                    report(format!("{name} differs: payload {:02x?}", record.payload));
                }
            }
            Err(e) => {
                entry[2] += 1;
                report(format!("{name}: {e}"));
            }
        }
    }
    Ok(())
}

/// A record's bytes as the C++ capture writes them (for tests and tools).
pub fn encode<I: Plain + crate::combat::captured::CaptureBytes, O: Plain + crate::combat::captured::CaptureBytes>(
    name: &[u8; 4],
    input: &I,
    output: &O,
) -> Vec<u8> {
    let (input, output) = (bytes_of(input), bytes_of(output));
    let mut out = Vec::with_capacity(8 + input.len() + output.len());
    out.extend_from_slice(&tag(name).to_le_bytes());
    out.extend_from_slice(&((input.len() + output.len()) as u32).to_le_bytes());
    out.extend_from_slice(&input);
    out.extend_from_slice(&output);
    out
}

#[cfg(test)]
mod wire_tests {
    use super::*;

    #[derive(Clone, Copy)]
    #[repr(align(32))]
    struct Padded {
        values: [u32; 2],
        id: i32,
    }
    impl_plain!(Padded { id, values });

    #[test]
    fn replay_uses_the_encoded_field_order_and_length() {
        let input = Padded { values: [0x04030201, 5], id: -1 };
        let mut payload = bytes_of(&input);
        assert_eq!(payload, [255, 255, 255, 255, 1, 2, 3, 4, 5, 0, 0, 0]);
        assert_eq!(Padded::WIRE_SIZE, 12);
        assert!(check::<Padded, _>(&payload, |v| v.id).is_err());
        payload.extend_from_slice(&4_i32.to_le_bytes());
        assert_eq!(check::<Padded, _>(&payload, |v| v.id + v.values[1] as i32), Ok(true));
        payload.resize(std::mem::size_of::<Padded>() + 4, 0);
        assert!(check::<Padded, _>(&payload, |v| v.id).is_err());
    }

    /// Every case writes its number and reads back from it.
    fn round_trip<T: Plain + PartialEq + std::fmt::Debug>(cases: &[(i32, T)], other: T) {
        for &(number, case) in cases {
            assert_eq!(bytes_of(&case), number.to_le_bytes(), "{case:?}");
            assert_eq!(from_bytes::<T>(&number.to_le_bytes()), case);
        }
        for number in [-1i32, 99] {
            assert_eq!(from_bytes::<T>(&number.to_le_bytes()), other);
        }
    }

    #[test]
    fn combat_goal_tags_match_in_both_condition_and_step_records() {
        use crate::combat::goals::{CombatGoal::*, EeCombatConditionIn, EeCombatStepIn};
        let cases = [(0i32, AttackUnit), (1, AttackGround), (2, Heal), (3, Projectile), (4, Missile), (5, Torpedo)];
        round_trip(&cases, AttackUnit);
        for (tag, kind) in cases {
            let condition = EeCombatConditionIn { kind, ..Default::default() };
            let step = EeCombatStepIn { kind, ..Default::default() };
            for data in [bytes_of(&condition), bytes_of(&step)] {
                assert_eq!(data[..4], tag.to_le_bytes());
            }
            assert_eq!(from_bytes::<EeCombatConditionIn>(&bytes_of(&condition)).kind, kind);
            assert_eq!(from_bytes::<EeCombatStepIn>(&bytes_of(&step)).kind, kind);
        }
    }

    #[test]
    fn the_recorded_cases_keep_their_numbers() {
        use crate::combat::geometry::WeaponPointKind as Point;
        use crate::combat::goals::TriggerAction;
        use crate::combat::impact::{ImpactGoal, ImpactKind};
        use crate::combat::launch::LaunchKind;
        use crate::combat::screen::ScreenKind;
        use crate::game_ids::EEDamageForm;
        round_trip(
            &[
                (0, ImpactKind::ProjectileGround),
                (1, ImpactKind::ProjectileWater),
                (2, ImpactKind::MissileGround),
                (3, ImpactKind::MissileWater),
                (4, ImpactKind::TorpedoGround),
            ],
            ImpactKind::TorpedoGround,
        );
        let forms = [EEDamageForm::kDamageDirect, EEDamageForm::kDamageSplash, EEDamageForm::kDamageTrample];
        round_trip(&[(0, forms[0]), (1, forms[1]), (2, forms[2])], EEDamageForm::kDamageTrample);
        round_trip(
            &[(0, DropKind::Goal), (1, DropKind::Model), (2, DropKind::Tile), (3, DropKind::None)],
            DropKind::None,
        );
        round_trip(&[(0, ImpactGoal::None), (1, ImpactGoal::Ground), (2, ImpactGoal::Water)], ImpactGoal::None);
        round_trip(&[(0, LaunchKind::Shot), (1, LaunchKind::Turret), (2, LaunchKind::AttachPoint)], LaunchKind::Shot);
        round_trip(
            &[
                (0, Point::Bare),
                (1, Point::Turret),
                (2, Point::TagPoint),
                (3, Point::BoxCorner),
                (4, Point::ModelDefault),
            ],
            Point::BoxCorner,
        );
        round_trip(&[(0, ScreenKind::Melee), (1, ScreenKind::NearOldTarget)], ScreenKind::Melee);
        round_trip(&[(0, TriggerAction::None), (1, TriggerAction::AttackImpactUnit)], TriggerAction::None);
    }

    /// The numbers that are only written: the reads' and actions' functions and the search's trace.
    #[test]
    fn the_recorded_functions_keep_their_numbers() {
        use crate::combat::cg_query::{ActionRecord, ExtraRead, HostRead, ShotRecord};
        use crate::combat::search::CandidateOutcome;
        let host = [
            HostRead::ImpactUnit,
            HostRead::StillReachable,
            HostRead::GateClosed,
            HostRead::EnemyInRange,
            HostRead::InReach,
            HostRead::FacesPoint,
            HostRead::FacesTarget,
        ];
        assert_eq!(host.map(|f| f as u32), [1, 2, 3, 4, 5, 6, 7]);
        let shot = [
            ShotRecord::ProjectileAction,
            ShotRecord::MissileAction,
            ShotRecord::ProjectileUpdate,
            ShotRecord::MissileUpdate,
            ShotRecord::TorpedoUpdate,
            ShotRecord::HealWork,
        ];
        assert_eq!(shot.map(|f| f as u32), [1, 2, 3, 4, 5, 6]);
        let extra = [
            ExtraRead::IsIgnored,
            ExtraRead::Ignore,
            ExtraRead::CanReachUnit,
            ExtraRead::AttackReachable,
            ExtraRead::Bordering,
        ];
        assert_eq!(extra.map(|f| f as u32), [1, 2, 3, 4, 5]);
        let action = [ActionRecord::FireShot, ActionRecord::Attacked, ActionRecord::ApplyHit, ActionRecord::AreaDamage];
        assert_eq!(action.map(|f| f as u32), [1, 2, 3, 4]);
        let outcome = [
            CandidateOutcome::Rejected,
            CandidateOutcome::AlreadyScored,
            CandidateOutcome::NotBetter,
            CandidateOutcome::Best,
            CandidateOutcome::Ignored,
            CandidateOutcome::Preferred,
        ];
        assert_eq!(outcome.map(|o| o as i32), [0, 1, 2, 3, 4, 5]);
    }
}
