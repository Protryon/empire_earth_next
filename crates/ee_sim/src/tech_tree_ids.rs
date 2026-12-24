//! The tech tree's named ids (ee/EETechTreeTechID.h: the vanilla epochs' positions, the techs the code names, the
//! prerequisite bits).
//! Comments identify the evidence for each name. "(provisional name)" marks an inference.
#![allow(non_camel_case_types, clippy::enum_variant_names)]

use crate::numbered::with_from_id;

/// The tech ids (provisional name). The epoch constants are the vanilla epochs' positions (epochs.yaml order); the
/// epoch count is EEEpochCount(), from the data (the original fixed it at 15: kTechEpochAll / keettidEpochAll).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EETechTreeTechID {
    /// dbtechtree.dat epoch 0 record 'Epoch Paleo' (id +0x68 = 0); its mNameID 9065 'Epoch Prehistoric' (Language.rc); epoch title 30145 'Prehistoric Age'
    kTechEpochPrehistoric = 0,
    /// dbtechtree.dat epoch 1 record 'Epoch Stone' (id +0x68 = 1); its mNameID 9168 'Epoch Stone' (Language.rc); epoch title 30146 'Stone Age'
    kTechEpochStone = 1,
    /// dbtechtree.dat epoch 2 record 'Epoch Copper' (id +0x68 = 2); its mNameID 9167 'Epoch Copper' (Language.rc); epoch title 30147 'Copper Age'
    kTechEpochCopper = 2,
    /// dbtechtree.dat epoch 3 record 'Epoch Bronze' (id +0x68 = 3); its mNameID 9166 'Epoch Bronze' (Language.rc); epoch title 30148 'Bronze Age'
    kTechEpochBronze = 3,
    /// dbtechtree.dat epoch 4 record 'Epoch Dark' (id +0x68 = 4); its mNameID 9165 'Epoch Dark' (Language.rc); epoch title 30149 'Dark Age'
    kTechEpochDark = 4,
    /// dbtechtree.dat epoch 5 record 'Epoch Middle' (id +0x68 = 5); its mNameID 9164 'Epoch Middle' (Language.rc); epoch title 30150 'Middle Ages'
    kTechEpochMiddle = 5,
    /// dbtechtree.dat epoch 6 record 'Epoch Renaissance' (id +0x68 = 6); its mNameID 9163 'Epoch Renaissance' (Language.rc); epoch title 30151 'Renaissance'
    kTechEpochRenaissance = 6,
    /// dbtechtree.dat epoch 7 record 'Epoch Imperial' (id +0x68 = 7); its mNameID 9153 'Epoch Imperial' (Language.rc); epoch title 30152 'Imperial Age'
    kTechEpochImperial = 7,
    /// dbtechtree.dat epoch 8 record 'Epoch Industrial' (id +0x68 = 8); its mNameID 9161 'Epoch Industrial' (Language.rc); epoch title 30153 'Industrial Age'
    kTechEpochIndustrial = 8,
    /// dbtechtree.dat epoch 9 record 'Epoch Atomic - WW1' (id +0x68 = 9); its mNameID 9231 'Epoch Atomic - WW1' (Language.rc); epoch title 30154 'Atomic Age - WW1'
    kTechEpochAtomicWW1 = 9,
    /// dbtechtree.dat epoch 10 record 'Epoch Atomic - WW2' (id +0x68 = 10); its mNameID 9232 'Epoch Atomic - WW2' (Language.rc); epoch title 30155 'Atomic Age - WW2'
    kTechEpochAtomicWW2 = 10,
    /// dbtechtree.dat epoch 11 record 'Epoch Atomic - Modern' (id +0x68 = 11); its mNameID 9174 'Epoch Atomic - Modern' (Language.rc); epoch title 30156 'Atomic Age - Modern'
    kTechEpochAtomicModern = 11,
    /// dbtechtree.dat epoch 12 record 'Epoch Digital' (id +0x68 = 12); its mNameID 9172 'Epoch Digital' (Language.rc); epoch title 30157 'Digital Age'
    kTechEpochDigital = 12,
    /// dbtechtree.dat epoch 13 record 'Epoch Nano' (id +0x68 = 13); its mNameID 9198 'Epoch Nano' (Language.rc); epoch title 30158 'Nano Age'
    kTechEpochNano = 13,
    /// dbtechtree.dat epoch 14 record 'Epoch Space' (id +0x68 = 14); its mNameID 9300 'Epoch -Space' (Language.rc); epoch title 30159 'Space Age'
    kTechEpochSpace = 14,
    /// dbtechtree.dat id 1022 (record +0x68; epoch 0) name 'zzzHurricane'
    kTechHurricane = ee_data::known::tech::ZZZHURRICANE as isize,
    /// dbtechtree.dat id 1025 (record +0x68; epoch 0) name 'b  Town Center'
    kTechTownCenter = ee_data::known::tech::B_TOWN_CENTER as isize,
    /// dbtechtree.dat id 1028 (record +0x68; epoch 0) name 'b  Settlement'
    kTechSettlement = ee_data::known::tech::B_SETTLEMENT as isize,
    /// dbtechtree.dat id 1053 (record +0x68; epoch 0) name 'b Capitol'
    kTechCapitol = ee_data::known::tech::B_CAPITOL as isize,
    /// dbtechtree.dat id 1074 (record +0x68; epoch 0) name 'Citizen'
    kTechCitizen = ee_data::known::tech::CITIZEN as isize,
    /// dbtechtree.dat id 1089 (record +0x68; epoch 0) name 'Meteor Storm'
    kTechMeteorStorm = ee_data::known::tech::METEOR_STORM as isize,
    /// dbtechtree.dat id 1916 (record +0x68; epoch 0) name 'Teleport'
    kTechTeleport = ee_data::known::tech::TELEPORT as isize,
    /// dbtechtree.dat id 1920 (record +0x68; epoch 0) name 'Conscription Spell'
    kTechConscriptionSpell = ee_data::known::tech::CONSCRIPTION_SPELL as isize,
    /// dbtechtree.dat id 2023 (record +0x68; epoch 1) name 'b  Dock'
    kTechDock = ee_data::known::tech::B_DOCK as isize,
    /// dbtechtree.dat id 3047 (record +0x68; epoch 2) name 'w Lighthouse of Alexandria'
    kTechLighthouseOfAlexandria = ee_data::known::tech::W_LIGHTHOUSE_OF_ALEXANDRIA as isize,
    /// dbtechtree.dat id 3059 (record +0x68; epoch 2) name 'Simple Bowman(Flaming)  Research'
    kTechSimpleBowmanFlamingResearch = ee_data::known::tech::SIMPLE_BOWMAN_FLAMING_RESEARCH as isize,
    /// dbtechtree.dat id 3060 (record +0x68; epoch 2) name 'Simple Bowman Research'
    kTechSimpleBowmanResearch = ee_data::known::tech::SIMPLE_BOWMAN_RESEARCH as isize,
    /// dbtechtree.dat id 4080 (record +0x68; epoch 3) name 'ShortSword Upgrade(Crusaders)'
    kTechShortSwordUpgradeCrusaders = ee_data::known::tech::SHORTSWORD_UPGRADE_CRUSADERS as isize,
    /// dbtechtree.dat id 4081 (record +0x68; epoch 3) name 'ShortSword Upgrade'
    kTechShortSwordUpgrade = ee_data::known::tech::SHORTSWORD_UPGRADE as isize,
    /// dbtechtree.dat id 5080 (record +0x68; epoch 4) name 'Composite Bow Upgrade'
    kTechCompositeBowUpgrade = ee_data::known::tech::COMPOSITE_BOW_UPGRADE as isize,
    /// dbtechtree.dat id 5081 (record +0x68; epoch 4) name 'Composite Bow (Flaming) Upgrade'
    kTechCompositeBowFlamingUpgrade = ee_data::known::tech::COMPOSITE_BOW_FLAMING_UPGRADE as isize,
    /// dbtechtree.dat id 6078 (record +0x68; epoch 5) name 'Long Bow (Flaming)  Upgrade'
    kTechLongBowFlamingUpgrade = ee_data::known::tech::LONG_BOW_FLAMING_UPGRADE as isize,
    /// dbtechtree.dat id 6079 (record +0x68; epoch 5) name 'LongSword Upgrade (Crusaders)'
    kTechLongSwordUpgradeCrusaders = ee_data::known::tech::LONGSWORD_UPGRADE_CRUSADERS as isize,
    /// dbtechtree.dat id 6080 (record +0x68; epoch 5) name 'Long Bow Upgrade'
    kTechLongBowUpgrade = ee_data::known::tech::LONG_BOW_UPGRADE as isize,
    /// dbtechtree.dat id 6081 (record +0x68; epoch 5) name 'LongSword Upgrade'
    kTechLongSwordUpgrade = ee_data::known::tech::LONGSWORD_UPGRADE as isize,
    /// dbtechtree.dat id 6087 (record +0x68; epoch 5) name 'Knight Upgrade'
    kTechKnightUpgrade = ee_data::known::tech::KNIGHT_UPGRADE as isize,
    /// dbtechtree.dat id 6094 (record +0x68; epoch 5) name 'Knight Upgrade (Crusaders)'
    kTechKnightUpgradeCrusaders = ee_data::known::tech::KNIGHT_UPGRADE_CRUSADERS as isize,
    /// dbtechtree.dat id 7020 (record +0x68; epoch 6) name 'Conquistadors Spell'
    kTechConquistadorsSpell = ee_data::known::tech::CONQUISTADORS_SPELL as isize,
    /// dbtechtree.dat id 10007 (record +0x68; epoch 9) name 'b  Navy Yard'
    kTechNavyYard = ee_data::known::tech::B_NAVY_YARD as isize,
    /// dbtechtree.dat id 10008 (record +0x68; epoch 9) name 'b  Airport'
    kTechAirport = ee_data::known::tech::B_AIRPORT as isize,
    /// dbtechtree.dat id 13012 (record +0x68; epoch 12) name 'Inf13 - Sentinel'
    kTechInf13Sentinel = ee_data::known::tech::INF13_SENTINEL as isize,
    /// dbtechtree.dat id 14101 (record +0x68; epoch 13) name 'Inf14 - Guardian'
    kTechInf14Guardian = ee_data::known::tech::INF14_GUARDIAN as isize,
    /// dbtechtree.dat id 15000 (record +0x68; epoch 14) name 'b Space Dock'
    kTechSpaceDock = ee_data::known::tech::B_SPACE_DOCK as isize,
    /// dbtechtree.dat id 15009 (record +0x68; epoch 14) name 'b Space Turret'
    kTechSpaceTurret = ee_data::known::tech::B_SPACE_TURRET as isize,
    /// dbtechtree.dat id 15013 (record +0x68; epoch 14) name 'b Wall - Space'
    kTechWallSpace = ee_data::known::tech::B_WALL_SPACE as isize,
    /// dbtechtree.dat id 15014 (record +0x68; epoch 14) name 'b Gate - Space'
    kTechGateSpace = ee_data::known::tech::B_GATE_SPACE as isize,
    /// dbtechtree.dat id 15020 (record +0x68; epoch 14) name 'w Future Research Sentinel'
    kTechFutureResearchSentinel = ee_data::known::tech::W_FUTURE_RESEARCH_SENTINEL as isize,
    /// dbtechtree.dat id 15027 (record +0x68; epoch 14) name 'Inf15 - Watchman'
    kTechInf15Watchman = ee_data::known::tech::INF15_WATCHMAN as isize,
    /// dbtechtree.dat id 15029 (record +0x68; epoch 14) name 'w Orbital Space Station'
    kTechOrbitalSpaceStation = ee_data::known::tech::W_ORBITAL_SPACE_STATION as isize,
    /// dbtechtree.dat id 15036 (record +0x68; epoch 14) name 'Robotic Farm Upgrade'
    kTechRoboticFarmUpgrade = ee_data::known::tech::ROBOTIC_FARM_UPGRADE as isize,
    /// the 'no technology' id: setrilo ai_build.h/ai_research.h '100000 without a class'; EETechTreeUnitClassInfo, EEComplexUnit::mCurrentResearch, EEUGBuildRepair default to it; EETechTree::SumCosts 0x5cc5db walks ids below it (provisional name)
    kTechNone = 100000,
}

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
        assert_eq!(EETechTreeTechID::kTechEpochSpace as i32, 14);
        assert_eq!(EETechTreeTechID::kTechNone as i32, 100000);
        assert_eq!(crate::ids::TechnologyId::to_record(None), EETechTreeTechID::kTechNone as i32);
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
