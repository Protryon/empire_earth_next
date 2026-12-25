//! What the numbers of the tech tree's rows mean: a technology's kind, an effect's kind, the prerequisite bits. The
//! technologies that the code names are in [`ee_data::known::tech`].
//! Comments identify the evidence for each name. "(provisional name)" marks an inference.
#![allow(non_camel_case_types, clippy::enum_variant_names)]

use crate::numbered::with_from_id;

with_from_id! {
/// What a technology is (`mKind` of dbtechtree); the names are from the rows of each kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EETechKind {
    /// a civilization power's, a scaffolding's
    kTechKindNone = 0,
    /// makes a unit or a building
    kTechKindUnit = 1,
    /// `kSMTechKindRepeatable`: researched as often as it is paid
    kTechKindRepeatable = 3,
    /// a wonder; also the foundations
    kTechKindWonder = 4,
    /// a calamity or a spell: cast, never researched
    kTechKindCalamity = 5,
    /// a piece of a wall
    kTechKindWall = 6,
    /// an upgrade
    kTechKindUpgrade = 7,
    /// the garrison that improves a settlement, a town center or a granary
    kTechKindGarrisonUpgrade = 9,
}
}

with_from_id! {
/// What an effect of a technology's event does (`mKind` of dbeffects; `EEEvent::RunEffect`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EETechEffectKind {
    /// `SetEventButton`: another button for a technology
    kTechEffectButton = 1,
    /// `ApplyEventAttribute`: an attribute of units or of the player
    kTechEffectAttribute = 2,
    /// `SetEventUnitModel`
    kTechEffectUnitModel = 6,
    /// `EEEventKind7`, an empty handler
    kTechEffectEmpty7 = 7,
    /// `SetEventPrerequisite`: a prerequisite of a technology is met
    kTechEffectPrerequisite = 8,
    /// `MakeEventTechnologyObsolete`: also how a class's technology is known to upgrade it
    kTechEffectObsolete = 9,
    /// `ResearchEventTechnology`
    kTechEffectResearch = 10,
    /// `PlayEventSound`
    kTechEffectSound = 11,
    /// `SetEventTechTreeMedia`: the interface's background (12 to 14 do the same)
    kTechEffectBackground = 12,
    kTechEffectBackground2 = 13,
    kTechEffectBackground3 = 14,
    /// `SetEventUnitSound` (15 to 18, 20, 21)
    kTechEffectAcknowledgeSound = 15,
    kTechEffectCreationSound = 16,
    kTechEffectDeathSound = 17,
    kTechEffectSelectionSound = 18,
    /// `ConvertEventUnits`: units become units of another type
    kTechEffectConvertUnits = 19,
    kTechEffectAcknowledgeSound2 = 20,
    kTechEffectSelectionSound2 = 21,
    /// does nothing by itself (the garrisons that improve a building)
    kTechEffectNothing22 = 22,
}
}

/// EETechTreeNode::mPrerequisiteFlags (+0x20): the prerequisites met so far; EETechTreeNode::SetPrerequisite 0x5cf995 sets one bit per prerequisite, the node is available at kPrerequisiteAll; Load sets the bits of empty prerequisites
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EETechPrerequisiteFlag {
    /// SetPrerequisite: an id 0..14 (an epoch root) (provisional name)
    kPrerequisiteEpoch = 1,
    /// SetPrerequisite / Load: data->mPrerequisite1 (provisional name)
    kPrerequisitePrerequisite1 = 2,
    /// SetPrerequisite / Load: data->mPrerequisite2 (provisional name)
    kPrerequisitePrerequisite2 = 4,
    /// SetPrerequisite / Load: data->mPrerequisite3 (provisional name)
    kPrerequisitePrerequisite3 = 8,
    /// SetPrerequisite / Load: data->mPrerequisite4 (provisional name)
    kPrerequisitePrerequisite4 = 0x10,
    /// every bit: SetPrerequisite makes the node available (provisional name) [= kPrerequisiteEpoch | kPrerequisitePrerequisite1 | kPrerequisitePrerequisite2 | kPrerequisitePrerequisite3 | kPrerequisitePrerequisite4]
    kPrerequisiteAll = 0x1f,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ids_keep_their_numbers() {
        let all = EETechPrerequisiteFlag::kPrerequisiteEpoch as i32
            | EETechPrerequisiteFlag::kPrerequisitePrerequisite1 as i32
            | EETechPrerequisiteFlag::kPrerequisitePrerequisite2 as i32
            | EETechPrerequisiteFlag::kPrerequisitePrerequisite3 as i32
            | EETechPrerequisiteFlag::kPrerequisitePrerequisite4 as i32;
        assert_eq!(EETechPrerequisiteFlag::kPrerequisiteAll as i32, all);
    }

    /// dbtechtree, dbeffects, the captures and the mods hold these numbers.
    #[test]
    fn the_kinds_keep_their_numbers() {
        use {EETechEffectKind as Effect, EETechKind as Kind};
        let kinds: Vec<_> = (0..40).filter(|&id| Kind::from_id(id).is_some()).collect();
        assert_eq!(kinds, [0, 1, 3, 4, 5, 6, 7, 9]);
        let kinds = [
            (Kind::kTechKindUnit, 1),
            (Kind::kTechKindRepeatable, 3),
            (Kind::kTechKindWonder, 4),
            (Kind::kTechKindCalamity, 5),
            (Kind::kTechKindWall, 6),
            (Kind::kTechKindUpgrade, 7),
        ];
        assert!(kinds.iter().all(|&(kind, number)| kind as i32 == number));
        let effects: Vec<_> = (0..40).filter(|&id| Effect::from_id(id).is_some()).collect();
        assert_eq!(effects, [1, 2, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22]);
        let effects = [
            (Effect::kTechEffectButton, 1),
            (Effect::kTechEffectAttribute, 2),
            (Effect::kTechEffectUnitModel, 6),
            (Effect::kTechEffectPrerequisite, 8),
            (Effect::kTechEffectObsolete, 9),
            (Effect::kTechEffectResearch, 10),
            (Effect::kTechEffectSound, 11),
            (Effect::kTechEffectConvertUnits, 19),
        ];
        assert!(effects.iter().all(|&(kind, number)| kind as i32 == number));
    }
}
