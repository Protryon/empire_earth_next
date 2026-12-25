//! Admission checks for calamity casts. Tests, including map and proximity
//! queries, short-circuit in the order used by the simulation.

use crate::game_ids::EECalamityEnum as Calamity;
use crate::game_ids::TerrainType;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EeCalamityOp {
    /// `EEGetUnitsNear((x, y, z), w)`: value its result, id the list's size; the cast keeps the list for subsequent checks.
    UnitsNear,
    /// The caster's continent (`kAIPathNonSpace`): value.
    CasterContinent,
    /// The casting part must be alive at admission.
    CasterHitPoints,
    /// The caster's player index (`EEWorld::GetPlayerIndex`): value.
    CasterPlayerIndex,
    /// The caster's power: value.
    CasterPower,
    /// The tile exists: ok.
    TileExists,
    /// The tile is visible to the caster's player: ok.
    TileVisible,
    /// An area effect of kind 3 at the tile against player `value`: ok.
    AreaEffect,
    /// The unit with the target's id (`gWorld.GetUnit`): ok when there is one.
    TargetLookup,
    /// The class's `IsValidLocation(caster, tile)`: ok.
    ValidLocation,
    /// The class's `IsValidTarget(caster, the looked-up unit)`: ok.
    ValidTarget,
    /// What the target is: target.
    TargetView,
    /// `EEMap::IsAreaOnMap(tile, value)`: ok.
    AreaOnMap,
    /// The terrain mesh's `GetIsValidTile(tile)`: ok.
    ValidTile,
    /// The terrain mesh is a space map: ok.
    SpaceMap,
    /// The tile's continent (`kAIPathNonSpace`): value.
    TileContinent,
    /// `EEWorld::IsTileBlocked(tile)`: ok.
    TileBlocked,
    /// The tile's terrain type: ok when the tile exists, value the type.
    TerrainType,
    /// The class's unit class's inner collision sphere: x.
    InnerSphere,
    /// Unit `index` of the list is a living hurricane or anti-matter storm: ok.
    NearStorm,
    /// The class's unit class's tile size: value.
    TileSize,
    /// `EEMap::IsEdgeTile(tile)`: ok.
    EdgeTile,
    /// `EEIsTileUnblocked` for the class's unit class at the tile (the caster's player, else nature's): ok.
    TileUnblocked,
    /// The caster is a radio man: ok.
    CasterIsRadioMan,
    /// `EEIsTileFree(tile)`: ok.
    TileFree,
}

/// Inputs to a cast query.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct EeCalamityCall {
    pub op: EeCalamityOp,
    pub index: i32,
    pub value: i32,
    /// A second index (the casts' tile y).
    pub index2: i32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

impl EeCalamityCall {
    /// A call with no arguments.
    pub fn new(op: EeCalamityOp) -> Self {
        EeCalamityCall { op, index: 0, value: 0, index2: 0, x: 0.0, y: 0.0, z: 0.0, w: 0.0 }
    }
}

/// Result of a cast query.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct EeCalamityReply {
    pub ok: bool,
    pub target: TargetFacts,
    pub value: i32,
    pub id: u32,
    pub x: f32,
}

pub(super) trait CastQueries {
    fn query(&mut self, call: &EeCalamityCall) -> EeCalamityReply;
}

/// Which `CanCastAt` runs (`EeCalamityCast::mode`).
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum EeCalamityCastMode {
    /// `EECalamityClass::CanCastAt`: the caster, its power, the tile, its sight, the area effects.
    #[default]
    Base = 0,
    /// `EEGlobalCalamityClass` and `EECCLineOfSight`: always 0.
    Global,
    /// `EELocationCalamityClass`: the base, then the class's location.
    Location,
    /// `EEUnitCalamityClass`: the base, then the class's target.
    Unit,
    /// `EECCSpecialAttack`: the base with 2 allowed, then the target.
    SpecialAttack,
}

/// One `CanCastAt`, `IsValidLocation` or `IsValidTarget` question.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct EeCalamityCast {
    pub mode: EeCalamityCastMode,
    pub class_enum: Option<Calamity>,
    pub x: u32,
    pub y: u32,
    /// `GetCost()`.
    pub cost: i32,
    /// The area effects' and the leprosy's radius in tiles (unsigned), the hurricane's `area`.
    pub radius: u32,
    pub area: i32,
    /// `TerrainType::SPACE` (the meteor storm's tiles).
    pub space_terrain: TerrainType,
    pub check: bool,
    pub has_caster: bool,
    pub blocked_by_immunity: bool,
    /// The hurricane only over water (`over_water`).
    pub over_water: bool,
}

/// Ask for a fact about the caster, target or nearby units.
#[allow(clippy::too_many_arguments)]
fn ask<H: CastQueries>(
    h: &mut H,
    op: EeCalamityOp,
    index: i32,
    value: i32,
    x: f32,
    y: f32,
    z: f32,
    w: f32,
) -> EeCalamityReply {
    h.query(&EeCalamityCall { op, index, value, index2: 0, x, y, z, w })
}

/// A question about tile (x, y): index x, index2 y.
fn ask_tile<H: CastQueries>(h: &mut H, op: EeCalamityOp, x: i32, y: i32, value: i32) -> EeCalamityReply {
    h.query(&EeCalamityCall { index: x, index2: y, value, ..EeCalamityCall::new(op) })
}

/// The command panel distinguishes an ordinary refusal from a target
/// protected by immunity. Only a special attack can bypass the latter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CastDecision {
    Allowed,
    Refused,
    Immune,
}

impl CastDecision {
    pub fn allowed(self) -> bool {
        self == Self::Allowed
    }

    /// `CanCastAt` numbers in the action and CCAS records.
    pub fn number(self) -> i32 {
        match self {
            Self::Allowed => 0,
            Self::Refused => 1,
            Self::Immune => 2,
        }
    }
}

pub(super) fn can_cast_at<H: CastQueries>(h: &mut H, c: &EeCalamityCast) -> CastDecision {
    use CastDecision::{Allowed, Immune, Refused};
    use EeCalamityCastMode::{Base, Global, Location, SpecialAttack, Unit};
    if c.mode == Global {
        return Allowed;
    }
    match (base(h, c), c.mode) {
        (Refused, _) => Refused,
        (Immune, SpecialAttack) | (Allowed, SpecialAttack | Unit) => target(h),
        (Immune, _) => Immune,
        (Allowed, Location) => {
            if ask_tile(h, EeCalamityOp::ValidLocation, c.x as i32, c.y as i32, 0).ok {
                Allowed
            } else {
                Refused
            }
        }
        (Allowed, Base | Global) => Allowed,
    }
}

/// `EECalamityClass::CanCastAt`.
fn base<H: CastQueries>(h: &mut H, c: &EeCalamityCast) -> CastDecision {
    let player = if c.has_caster { ask(h, EeCalamityOp::CasterPlayerIndex, 0, 0, 0.0, 0.0, 0.0, 0.0).value } else { 0 };
    let mut result = CastDecision::Refused;
    if c.check
        && (player == 0
            || (c.has_caster
                && ask(h, EeCalamityOp::CasterHitPoints, 0, 0, 0.0, 0.0, 0.0, 0.0).value > 0
                && ask(h, EeCalamityOp::CasterPower, 0, 0, 0.0, 0.0, 0.0, 0.0).value >= c.cost))
        && ask_tile(h, EeCalamityOp::TileExists, c.x as i32, c.y as i32, 0).ok
        && (!c.has_caster || ask_tile(h, EeCalamityOp::TileVisible, c.x as i32, c.y as i32, 0).ok)
    {
        result = if c.blocked_by_immunity && ask_tile(h, EeCalamityOp::AreaEffect, c.x as i32, c.y as i32, player).ok {
            CastDecision::Immune
        } else {
            CastDecision::Allowed
        };
    }
    result
}

/// The unit classes' target test: the unit with the target's id, then the class's `IsValidTarget`.
fn target<H: CastQueries>(h: &mut H) -> CastDecision {
    if ask(h, EeCalamityOp::TargetLookup, 0, 0, 0.0, 0.0, 0.0, 0.0).ok
        && ask(h, EeCalamityOp::ValidTarget, 0, 0, 0.0, 0.0, 0.0, 0.0).ok
    {
        CastDecision::Allowed
    } else {
        CastDecision::Refused
    }
}

/// What the class-specific checks ask of a target.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct TargetFacts {
    pub on_map: bool,
    pub is_caster: bool,
    pub same_player: bool,
    /// Its player is an enemy of the caster's.
    pub enemy: bool,
    /// Its type is in the class's unit set.
    pub in_set: bool,
    pub foundation: bool,
    pub built: bool,
    pub disabled: bool,
    pub volcano: bool,
}

/// The class's `IsValidTarget(caster, target)` (the fire's and the plague's stay their functor's `CanInfect`, C++).
pub(super) fn valid_target<H: CastQueries>(h: &mut H, c: &EeCalamityCast) -> bool {
    let target = ask(h, EeCalamityOp::TargetView, 0, 0, 0.0, 0.0, 0.0, 0.0).target;
    match c.class_enum {
        Some(Calamity::kCalamityMorale) => target.on_map && target.in_set,
        Some(Calamity::kCalamityTimeWarp) => target.on_map && !target.is_caster && target.in_set,
        Some(Calamity::kCalamitySpecialAttack) => target.in_set && !target.same_player && target.enemy,
        Some(Calamity::kCalamityConscription) => {
            target.on_map && !target.is_caster && target.same_player && target.in_set
        }
        Some(Calamity::kCalamityLogicBomb) => {
            target.on_map
                && !target.same_player
                && target.enemy
                && !target.foundation
                && target.built
                && !target.disabled
                && !target.volcano
                && target.in_set
        }
        Some(Calamity::kCalamityDropObject) => {
            target.on_map && !target.same_player && target.enemy && !target.foundation && target.built && target.in_set
        }
        _ => false,
    }
}

/// The class's `IsValidLocation(caster, x, y)`.
pub(super) fn valid_location<H: CastQueries>(h: &mut H, c: &EeCalamityCast) -> bool {
    let (x, y) = (c.x as i32, c.y as i32);
    match c.class_enum {
        Some(
            Calamity::kCalamityAreaEffect
            | Calamity::kCalamityAEExtraDamage
            | Calamity::kCalamityAEMindControl
            | Calamity::kCalamityLeprosy,
        ) => ask_tile(h, EeCalamityOp::AreaOnMap, x, y, (c.radius.wrapping_add(1) / 2) as i32).ok,
        Some(Calamity::kCalamityEarthquake) => {
            if !ask_tile(h, EeCalamityOp::ValidTile, x, y, 0).ok {
                return false;
            }
            if ask(h, EeCalamityOp::SpaceMap, 0, 0, 0.0, 0.0, 0.0, 0.0).ok {
                let caster = ask(h, EeCalamityOp::CasterContinent, 0, 0, 0.0, 0.0, 0.0, 0.0).value;
                return caster == ask_tile(h, EeCalamityOp::TileContinent, x, y, 0).value;
            }
            true
        }
        Some(Calamity::kCalamityHurricane) => {
            if c.over_water && !ask_tile(h, EeCalamityOp::TileBlocked, x, y, 0).ok {
                return false;
            }
            // the tile exists (the base's test came first)
            if ask_tile(h, EeCalamityOp::TerrainType, x, y, 0).value == TerrainType::SPACE.raw() {
                return false;
            }
            if !ask_tile(h, EeCalamityOp::AreaOnMap, x, y, c.area).ok {
                return false;
            }
            let radius = ask(h, EeCalamityOp::InnerSphere, 0, 0, 0.0, 0.0, 0.0, 0.0).x * 1.5;
            let center_x = x as f32 + 0.5;
            let center_y = y as f32 + 0.5;
            let near = ask(h, EeCalamityOp::UnitsNear, 0, 0, center_x, center_y, 0.0, radius);
            for i in (0..near.id as i32).rev() {
                // a living hurricane or anti-matter storm there already
                if ask(h, EeCalamityOp::NearStorm, i, 0, 0.0, 0.0, 0.0, 0.0).ok {
                    return false;
                }
            }
            true
        }
        Some(Calamity::kCalamityMeteorStorm) => {
            let tile = ask_tile(h, EeCalamityOp::TerrainType, x, y, 0);
            tile.ok && tile.value == c.space_terrain.raw()
        }
        Some(Calamity::kCalamityVolcano) => {
            let size = ask(h, EeCalamityOp::TileSize, 0, 0, 0.0, 0.0, 0.0, 0.0).value;
            // `inX - theSize / 2`: unsigned, then a long
            let start_x = (c.x.wrapping_sub((size / 2) as u32)) as i32;
            let start_y = (c.y.wrapping_sub((size / 2) as u32)) as i32;
            let mut result = true;
            let mut tx = start_x;
            while tx < start_x.wrapping_add(size) && result {
                let mut ty = start_y;
                while ty < start_y.wrapping_add(size) && result {
                    result = ask_tile(h, EeCalamityOp::TileExists, tx, ty, 0).ok;
                    if result {
                        result = !ask_tile(h, EeCalamityOp::EdgeTile, tx, ty, 0).ok;
                        if result {
                            result = ask_tile(h, EeCalamityOp::TileUnblocked, tx, ty, 0).ok;
                        }
                    }
                    ty = ty.wrapping_add(1);
                }
                tx = tx.wrapping_add(1);
            }
            result
        }
        Some(Calamity::kCalamityTeleport) => {
            !ask_tile(h, EeCalamityOp::TileBlocked, x, y, 0).ok && ask_tile(h, EeCalamityOp::AreaOnMap, x, y, 2).ok
        }
        Some(Calamity::kCalamitySpecialLocation) => {
            if ask(h, EeCalamityOp::CasterIsRadioMan, 0, 0, 0.0, 0.0, 0.0, 0.0).ok {
                ask_tile(h, EeCalamityOp::TileFree, x, y, 0).ok
            } else {
                true
            }
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An answer for an op, at any tile or at one.
    type Reply = (EeCalamityOp, Option<(i32, i32)>, EeCalamityReply);

    /// Answers by op (and tile), logs every op.
    #[derive(Default)]
    struct Host {
        log: Vec<EeCalamityOp>,
        replies: Vec<Reply>,
    }

    impl Host {
        fn set(&mut self, op: EeCalamityOp, reply: EeCalamityReply) {
            self.replies.push((op, None, reply));
        }
        fn set_tile(&mut self, op: EeCalamityOp, x: i32, y: i32, reply: EeCalamityReply) {
            self.replies.push((op, Some((x, y)), reply));
        }
    }

    impl CastQueries for Host {
        fn query(&mut self, call: &EeCalamityCall) -> EeCalamityReply {
            self.log.push(call.op);
            let tile = (call.index, call.index2);
            self.replies
                .iter()
                .rev()
                .find(|r| r.0 == call.op && r.1.is_none_or(|t| t == tile))
                .map(|r| r.2)
                .unwrap_or_default()
        }
    }

    fn yes() -> EeCalamityReply {
        EeCalamityReply { ok: true, ..Default::default() }
    }

    fn value(v: i32) -> EeCalamityReply {
        EeCalamityReply { value: v, ..Default::default() }
    }

    fn cast(mode: EeCalamityCastMode, class_enum: Calamity) -> EeCalamityCast {
        EeCalamityCast {
            mode,
            class_enum: Some(class_enum),
            x: 4,
            y: 5,
            cost: 10,
            radius: 0,
            area: 0,
            space_terrain: TerrainType::LAND,
            check: true,
            has_caster: true,
            blocked_by_immunity: true,
            over_water: false,
        }
    }

    #[test]
    fn the_base_needs_a_living_caster_with_power_and_sight() {
        let c = cast(EeCalamityCastMode::Base, Calamity::kCalamityEarthquake);
        let mut h = Host::default();
        h.set(EeCalamityOp::CasterPlayerIndex, value(2));
        h.set(EeCalamityOp::CasterHitPoints, value(5));
        h.set(EeCalamityOp::CasterPower, value(10));
        h.set(EeCalamityOp::TileExists, yes());
        h.set(EeCalamityOp::TileVisible, yes());
        assert_eq!(can_cast_at(&mut h, &c), CastDecision::Allowed);
        h.set(EeCalamityOp::AreaEffect, yes());
        assert_eq!(can_cast_at(&mut h, &c), CastDecision::Immune);
        h.set(EeCalamityOp::CasterPower, value(9));
        assert_eq!(can_cast_at(&mut h, &c), CastDecision::Refused);
        // without the check: 1, and nothing asked but the caster's player
        let mut h = Host::default();
        assert_eq!(can_cast_at(&mut h, &EeCalamityCast { check: false, ..c }), CastDecision::Refused);
        assert_eq!(h.log, vec![EeCalamityOp::CasterPlayerIndex]);
        // nature's cast: no power, no sight asked
        let mut h = Host::default();
        h.set(EeCalamityOp::TileExists, yes());
        assert_eq!(can_cast_at(&mut h, &EeCalamityCast { has_caster: false, ..c }), CastDecision::Allowed);
        assert_eq!(h.log, vec![EeCalamityOp::TileExists, EeCalamityOp::AreaEffect]);
        assert_eq!(
            can_cast_at(&mut Host::default(), &cast(EeCalamityCastMode::Global, Calamity::kCalamityCloaking)),
            CastDecision::Allowed
        );
    }

    fn allowed() -> Host {
        let mut h = Host::default();
        h.set(EeCalamityOp::TileExists, yes());
        h
    }

    #[test]
    fn location_and_unit_classes_add_their_own_tests() {
        let nature = |mode, class_enum| EeCalamityCast {
            has_caster: false,
            blocked_by_immunity: false,
            ..cast(mode, class_enum)
        };
        let mut h = allowed();
        assert_eq!(
            can_cast_at(&mut h, &nature(EeCalamityCastMode::Location, Calamity::kCalamityTeleport)),
            CastDecision::Refused
        );
        h.set(EeCalamityOp::ValidLocation, yes());
        assert_eq!(
            can_cast_at(&mut h, &nature(EeCalamityCastMode::Location, Calamity::kCalamityTeleport)),
            CastDecision::Allowed
        );
        let mut h = allowed();
        h.set(EeCalamityOp::TargetLookup, yes());
        assert_eq!(
            can_cast_at(&mut h, &nature(EeCalamityCastMode::Unit, Calamity::kCalamityMorale)),
            CastDecision::Refused
        );
        h.set(EeCalamityOp::ValidTarget, yes());
        assert_eq!(
            can_cast_at(&mut h, &nature(EeCalamityCastMode::Unit, Calamity::kCalamityMorale)),
            CastDecision::Allowed
        );
        // the special attack ignores the area effects
        let mut h = allowed();
        h.set(EeCalamityOp::AreaEffect, yes());
        h.set(EeCalamityOp::TargetLookup, yes());
        h.set(EeCalamityOp::ValidTarget, yes());
        let c = EeCalamityCast {
            blocked_by_immunity: true,
            ..nature(EeCalamityCastMode::SpecialAttack, Calamity::kCalamitySpecialAttack)
        };
        assert_eq!(can_cast_at(&mut h, &c), CastDecision::Allowed);
        assert_eq!(can_cast_at(&mut h, &EeCalamityCast { mode: EeCalamityCastMode::Unit, ..c }), CastDecision::Immune);
    }

    #[test]
    fn special_attacks_still_require_a_valid_target_and_pass_the_base_checks() {
        let mut h = allowed();
        h.set(EeCalamityOp::AreaEffect, yes());
        let c = cast(EeCalamityCastMode::SpecialAttack, Calamity::kCalamitySpecialAttack);
        h.set(EeCalamityOp::TileVisible, yes());
        assert_eq!(can_cast_at(&mut h, &c), CastDecision::Refused);
        assert_eq!(h.log.last(), Some(&EeCalamityOp::TargetLookup));
        h.log.clear();
        h.set(EeCalamityOp::TargetLookup, yes());
        h.set(EeCalamityOp::ValidTarget, yes());
        h.set(EeCalamityOp::CasterPlayerIndex, value(1));
        assert_eq!(can_cast_at(&mut h, &c), CastDecision::Refused);
        assert_eq!(h.log, [EeCalamityOp::CasterPlayerIndex, EeCalamityOp::CasterHitPoints]);
    }

    #[test]
    fn targets_by_class() {
        let enemy = TargetFacts { on_map: true, enemy: true, in_set: true, built: true, ..Default::default() };
        let check = |class_enum, target| {
            let mut h = Host::default();
            h.set(EeCalamityOp::TargetView, EeCalamityReply { target, ..Default::default() });
            valid_target(&mut h, &cast(EeCalamityCastMode::Unit, class_enum))
        };
        assert!(check(Calamity::kCalamityLogicBomb, enemy));
        assert!(!check(Calamity::kCalamityLogicBomb, TargetFacts { disabled: true, ..enemy }));
        assert!(!check(Calamity::kCalamityLogicBomb, TargetFacts { volcano: true, ..enemy }));
        assert!(check(Calamity::kCalamityDropObject, TargetFacts { disabled: true, ..enemy }));
        assert!(!check(Calamity::kCalamityDropObject, TargetFacts { foundation: true, ..enemy }));
        let struck = TargetFacts { enemy: true, in_set: true, ..Default::default() };
        assert!(check(Calamity::kCalamitySpecialAttack, struck));
        assert!(!check(Calamity::kCalamitySpecialAttack, TargetFacts { same_player: true, ..struck }));
        let own = TargetFacts { on_map: true, same_player: true, in_set: true, ..Default::default() };
        assert!(check(Calamity::kCalamityConscription, own));
        assert!(!check(Calamity::kCalamityConscription, TargetFacts { is_caster: true, ..own }));
        assert!(check(Calamity::kCalamityTimeWarp, own));
        assert!(!check(Calamity::kCalamityTimeWarp, TargetFacts { is_caster: true, ..own }));
        let listed = TargetFacts { in_set: true, ..Default::default() };
        assert!(check(Calamity::kCalamityMorale, TargetFacts { on_map: true, ..listed }));
        assert!(!check(Calamity::kCalamityMorale, listed));
    }

    #[test]
    fn locations_by_class() {
        let base = cast(EeCalamityCastMode::Location, Calamity::kCalamityAreaEffect);
        // the area effects: the area of half the radius, rounded up, on the map
        let mut h = Host::default();
        h.set_tile(EeCalamityOp::AreaOnMap, 4, 5, yes());
        assert!(valid_location(&mut h, &EeCalamityCast { radius: 5, ..base }));
        // the earthquake on a space map: the caster's continent
        let mut h = Host::default();
        h.set(EeCalamityOp::ValidTile, yes());
        h.set(EeCalamityOp::SpaceMap, yes());
        h.set(EeCalamityOp::CasterContinent, value(3));
        h.set(EeCalamityOp::TileContinent, value(4));
        let quake = EeCalamityCast { class_enum: Some(Calamity::kCalamityEarthquake), ..base };
        assert!(!valid_location(&mut h, &quake));
        h.set(EeCalamityOp::TileContinent, value(3));
        assert!(valid_location(&mut h, &quake));
        // the hurricane: no other storm near
        let storm = EeCalamityCast { class_enum: Some(Calamity::kCalamityHurricane), area: 3, ..base };
        let mut h = Host::default();
        h.set(EeCalamityOp::AreaOnMap, yes());
        h.set(EeCalamityOp::UnitsNear, EeCalamityReply { value: 2, id: 2, ..Default::default() });
        assert!(valid_location(&mut h, &storm));
        h.replies.push((EeCalamityOp::NearStorm, Some((0, 0)), yes()));
        assert!(!valid_location(&mut h, &storm));
        h.set(EeCalamityOp::TerrainType, value(12));
        assert!(!valid_location(&mut h, &storm));
        assert!(!valid_location(&mut Host::default(), &EeCalamityCast { over_water: true, ..storm }));
        // the volcano: its whole footprint (size 3 at (4, 5): tiles 3..5 x 4..6), the edge refused
        let volcano = EeCalamityCast { class_enum: Some(Calamity::kCalamityVolcano), ..base };
        let mut h = Host::default();
        h.set(EeCalamityOp::TileSize, value(3));
        h.set(EeCalamityOp::TileExists, yes());
        h.set(EeCalamityOp::TileUnblocked, yes());
        assert!(valid_location(&mut h, &volcano));
        assert_eq!(h.log.iter().filter(|o| **o == EeCalamityOp::TileUnblocked).count(), 9);
        h.set_tile(EeCalamityOp::EdgeTile, 5, 6, yes());
        assert!(!valid_location(&mut h, &volcano));
        // the meteor storm: space tiles only
        let meteor = EeCalamityCast {
            class_enum: Some(Calamity::kCalamityMeteorStorm),
            space_terrain: TerrainType::CLIFF,
            ..base
        };
        let mut h = Host::default();
        h.set(EeCalamityOp::TerrainType, EeCalamityReply { ok: true, value: 9, ..Default::default() });
        assert!(valid_location(&mut h, &meteor));
        // the teleport: free and with room; the special location: a radio man needs a free tile
        let mut h = Host::default();
        h.set(EeCalamityOp::AreaOnMap, yes());
        assert!(valid_location(&mut h, &EeCalamityCast { class_enum: Some(Calamity::kCalamityTeleport), ..base }));
        let special = EeCalamityCast { class_enum: Some(Calamity::kCalamitySpecialLocation), ..base };
        assert!(valid_location(&mut Host::default(), &special));
        let mut h = Host::default();
        h.set(EeCalamityOp::CasterIsRadioMan, yes());
        assert!(!valid_location(&mut h, &special));
    }
}
