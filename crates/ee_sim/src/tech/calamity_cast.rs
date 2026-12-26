//! Admission checks for calamity casts. Tests, including map and proximity
//! queries, short-circuit in the order used by the simulation.

use crate::game_ids::EECalamityEnum as Calamity;
use crate::game_ids::TerrainType;

/// Each question has its own arguments and answer. Locations use signed
/// tile coordinates, including an off-map tile in a volcano footprint.
pub(super) trait CastQueries {
    fn player_index(&mut self) -> i32;
    fn hit_points(&mut self) -> i32;
    fn power(&mut self) -> i32;
    fn exists(&mut self, tile: [i32; 2]) -> bool;
    fn visible(&mut self, tile: [i32; 2]) -> bool;
    fn immune(&mut self, tile: [i32; 2]) -> bool;
    fn accepts_target(&mut self) -> bool;
    fn accepts_location(&mut self, tile: [i32; 2]) -> bool;
}

pub(super) trait LocationQueries: CastQueries {
    fn area_on_map(&mut self, tile: [i32; 2], radius: u32) -> bool;
    fn valid_tile(&mut self, tile: [i32; 2]) -> bool;
    fn space_map(&mut self) -> bool;
    fn same_continent(&mut self, tile: [i32; 2]) -> bool;
    fn blocked(&mut self, tile: [i32; 2]) -> bool;
    fn terrain(&mut self, tile: [i32; 2]) -> Option<TerrainType>;
    fn storm_near(&mut self, center: [f32; 3]) -> bool;
    fn tile_size(&mut self) -> i32;
    fn edge(&mut self, tile: [i32; 2]) -> bool;
    fn unblocked(&mut self, tile: [i32; 2]) -> bool;
    fn radio_man(&mut self) -> bool;
    fn free(&mut self, tile: [i32; 2]) -> bool;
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
    pub tile: [i32; 2],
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
            if h.accepts_location(c.tile) {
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
    let player = if c.has_caster { h.player_index() } else { 0 };
    if !c.check || (player != 0 && (h.hit_points() <= 0 || h.power() < c.cost)) {
        return CastDecision::Refused;
    }
    if !h.exists(c.tile) || (c.has_caster && !h.visible(c.tile)) {
        return CastDecision::Refused;
    }
    if c.blocked_by_immunity && h.immune(c.tile) {
        CastDecision::Immune
    } else {
        CastDecision::Allowed
    }
}

fn target(h: &mut impl CastQueries) -> CastDecision {
    if h.accepts_target() {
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
pub(super) fn valid_target(class: Option<Calamity>, target: TargetFacts) -> bool {
    match class {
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
pub(super) fn valid_location(h: &mut impl LocationQueries, c: &EeCalamityCast) -> bool {
    let tile = c.tile;
    match c.class_enum {
        Some(
            Calamity::kCalamityAreaEffect
            | Calamity::kCalamityAEExtraDamage
            | Calamity::kCalamityAEMindControl
            | Calamity::kCalamityLeprosy,
        ) => h.area_on_map(tile, c.radius.wrapping_add(1) / 2),
        Some(Calamity::kCalamityEarthquake) => h.valid_tile(tile) && (!h.space_map() || h.same_continent(tile)),
        Some(Calamity::kCalamityHurricane) => {
            if c.over_water && !h.blocked(tile) {
                return false;
            }
            if h.terrain(tile) == Some(TerrainType::SPACE) || !h.area_on_map(tile, c.area as u32) {
                return false;
            }
            let [x, y] = tile;
            !h.storm_near([x as f32 + 0.5, y as f32 + 0.5, 0.0])
        }
        Some(Calamity::kCalamityMeteorStorm) => h.terrain(tile) == Some(c.space_terrain),
        Some(Calamity::kCalamityVolcano) => {
            let size = h.tile_size();
            let span = |center: i32| {
                let first = center.wrapping_sub(size / 2);
                first..first.wrapping_add(size)
            };
            // Stay in column order and stop at the first rejected tile.
            span(tile[0]).all(|x| {
                span(tile[1]).all(|y| {
                    let at = [x, y];
                    h.exists(at) && !h.edge(at) && h.unblocked(at)
                })
            })
        }
        Some(Calamity::kCalamityTeleport) => !h.blocked(tile) && h.area_on_map(tile, 2),
        Some(Calamity::kCalamitySpecialLocation) => !h.radio_man() || h.free(tile),
        _ => false,
    }
}

#[cfg(test)]
mod tests;
