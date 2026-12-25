//! The calamity captures' event ids (ee/EETechCapture.h) and the area-effect kinds (ee/EEAreaEffectKindIDs.h).
//! See tech_tree_ids.rs for tech IDs.
//! Comments identify the evidence for each name. "(provisional name)" marks an inference.
#![allow(non_camel_case_types, non_upper_case_globals, clippy::enum_variant_names, clippy::upper_case_acronyms)]

use crate::numbered::with_from_id;

/// TEST ONLY (the simulation capture, ee/EETechCapture.h): the CALT record's world calls of a calamity's Start or
/// Stop, in order (`EECalamityCaptureStartEvent`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EECalamityStartOp {
    /// an effect the start creates (its location's x, y as floats; z as the int)
    kCalamityStartEffect = 1,
    /// a sound started (volume, pan as floats)
    kCalamityStartSound = 2,
    /// a contagion helper created (id, whether it exists)
    kCalamityStartHelper = 3,
    /// a contagion helper destroyed (id)
    kCalamityStopHelper = 4,
    /// the calamity's effect destroyed (handle)
    kCalamityStartDestroyEffect = 5,
    /// StopSound / StopSecondarySound (0 / 1)
    kCalamityStartStopSound = 6,
    /// the target unit killed (id)
    kCalamityStartKill = 7,
    /// a class's own world step (its number)
    kCalamityStartStep = 8,
}

/// TEST ONLY (the simulation capture, ee/EETechCapture.h): the CONT record's world calls of one contagion helper's
/// Update, in order (`EECalamityCaptureContagionEvent`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EEContagionCaptureOp {
    /// Spread (the elapsed time, the chance)
    kContagionSpread = 1,
    /// the functor's UpdateUnits instead of a spread
    kContagionUpdateUnits = 2,
    /// a near unit (id, the draw or -1; the distance squared or -1)
    kContagionCandidate = 3,
    /// a new unit (id; 1 added, 2 immune, 3 held or no complex)
    kContagionNew = 4,
    /// Apply on a living unit (id)
    kContagionApply = 5,
    /// a dead unit removed and cured (id)
    kContagionRemove = 6,
    /// a functor's TakeHit (unit id, damage)
    kContagionDamage = 7,
    /// a functor's Infect (unit id)
    kContagionInfect = 8,
    /// a functor's Cure (unit id)
    kContagionCure = 9,
    /// the functor's Update (its update count)
    kContagionFunctorUpdate = 10,
}

with_from_id! {
/// `EEAreaEffectTemplate::mKind`: EEAEManager::CreateAreaEffect creates the area-effect class by kind; names from the
/// RTTI class (EEAE prefix dropped).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EEAreaEffectKind {
    /// RTTI EEAEHealing: EEAEManager::CreateAreaEffect case 1
    kAreaEffectHealing = 1,
    /// RTTI EEAEMorale: case 2
    kAreaEffectMorale = 2,
    /// RTTI EEAECalamityImmunity: case 3
    kAreaEffectCalamityImmunity = 3,
    /// RTTI EEAEConversionImmunity: case 4
    kAreaEffectConversionImmunity = 4,
    /// RTTI EEAEMoraleFromBuildings: case 5
    kAreaEffectMoraleFromBuildings = 5,
    /// RTTI EEAEMoraleFromMilitaryHeroes: case 6
    kAreaEffectMoraleFromMilitaryHeroes = 6,
    /// RTTI EEAEEconomyFromUnits: case 7
    kAreaEffectEconomyFromUnits = 7,
    /// RTTI EEAECloaking: case 8
    kAreaEffectCloaking = 8,
}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_capture_events_count_from_one() {
        assert_eq!(EECalamityStartOp::kCalamityStartEffect as i32, 1);
        assert_eq!(EECalamityStartOp::kCalamityStartStep as i32, 8);
        assert_eq!(EEContagionCaptureOp::kContagionNew as i32, 4);
        assert_eq!(EEContagionCaptureOp::kContagionFunctorUpdate as i32, 10);
    }

    /// The area-effect table and the saved games hold them.
    #[test]
    fn the_area_effect_kinds_keep_their_numbers() {
        use EEAreaEffectKind::*;
        let kinds = [
            kAreaEffectHealing,
            kAreaEffectMorale,
            kAreaEffectCalamityImmunity,
            kAreaEffectConversionImmunity,
            kAreaEffectMoraleFromBuildings,
            kAreaEffectMoraleFromMilitaryHeroes,
            kAreaEffectEconomyFromUnits,
            kAreaEffectCloaking,
        ];
        assert_eq!(kinds.map(|kind| kind as i32), [1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!([0, 9, u32::MAX].map(EEAreaEffectKind::from_id), [None; 3]);
    }
}
