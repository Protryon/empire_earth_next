//! Inputs for one simulation. Loading code captures these between database
//! phases. Gameplay reads owned rows, never the loader's mutable tables.
//! A behavior or upgrade is linked by its slot plus one, media and buttons by the key their table issued. Zero is no
//! row.
use super::*;
use crate::db_tables::Button;
use crate::rules::{RuleNumber, Rules};
use std::sync::{Arc, Weak};

pub type ButtonRef = (usize, Weak<dyn Button>);

#[derive(Clone, Debug)]
pub struct SimulationData {
    pub rules: Rules,
    pub world_entries: Vec<EeDataWorldEntry>,
    pub variants: Vec<EeDataGameVariantFields>,
    pub cp_behaviors: [EeDataCpBehavior; EE_DATA_CP_BEHAVIORS],
    pub targeting: Option<[i32; 30]>,
    pub hit_factors: [[f32; 6]; 6],
    pub colors: Vec<Option<EeDataPlayerColors>>,
    pub animals: Vec<(EeDataAnimalFields, usize)>,
    pub behaviors: Vec<Option<(usize, EeDataUnitBehaviorFields)>>,
    pub upgrades: Vec<Option<(usize, EeDataUpgradeFields)>>,
    pub media: Vec<usize>,
    pub buttons: Vec<Option<ButtonRef>>,
    /// What the running mods say of civilizations.
    pub civilizations: std::sync::Arc<crate::traits::CivilizationMods>,
}

impl Default for SimulationData {
    fn default() -> Self {
        Self {
            rules: Rules::default(),
            world_entries: Vec::new(),
            variants: Vec::new(),
            cp_behaviors: [EeDataCpBehavior::default(); EE_DATA_CP_BEHAVIORS],
            targeting: None,
            hit_factors: [[0.; 6]; 6],
            colors: Vec::new(),
            animals: Vec::new(),
            behaviors: Vec::new(),
            upgrades: Vec::new(),
            media: Vec::new(),
            buttons: Vec::new(),
            civilizations: Default::default(),
        }
    }
}

/// Why a simulation input was refused; nothing of the call was installed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InputError {
    /// This compiled table's row count and length disagree, or it has not the rows the game needs.
    Table(&'static str),
    /// gameoptions.yaml does not read: the reader's own message.
    GameOptions(crate::text::Failure),
}

impl std::fmt::Display for InputError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InputError::Table(name) => write!(f, "invalid {name} table"),
            InputError::GameOptions(e) => write!(f, "invalid gameoptions document: {e}"),
        }
    }
}

impl std::error::Error for InputError {}

// Validate the entire counted table before any row reaches the fixed-layout
// codecs. Those codecs also support partial records and zero-fill short reads.
fn compiled_rows(bytes: &[u8], width: usize) -> Option<std::slice::ChunksExact<'_, u8>> {
    let (count, payload) = bytes.split_first_chunk::<4>()?;
    let rows = payload.chunks_exact(width);
    (rows.remainder().is_empty() && rows.len() == u32::from_le_bytes(*count) as usize).then_some(rows)
}

impl SimulationData {
    /// Weapon damage uses every row of dbweapontohit. Reject a partial
    /// matrix before replacing any factors in this session.
    pub fn install_hit_factors(&mut self, bytes: &[u8]) -> Result<(), InputError> {
        let mut rows = compiled_rows(bytes, std::mem::size_of::<DbToHit>())
            .filter(|rows| rows.len() == self.hit_factors.len())
            .ok_or(InputError::Table("dbweapontohit"))?;
        self.hit_factors =
            std::array::from_fn(|_| to_hit_factors(&DbToHit::from_bytes(rows.next().expect("validated weapon row"))));
        Ok(())
    }

    /// Target searches use the same three scoring rows as the loading host.
    /// Validate the complete compiled table before replacing any weights.
    pub fn install_targeting(&mut self, bytes: &[u8]) -> Result<(), InputError> {
        let rows = compiled_rows(bytes, std::mem::size_of::<DbAiTargeting>())
            .filter(|rows| rows.len() == 3)
            .ok_or(InputError::Table("dbaiunittargeting"))?;
        let mut weights = [0; 30];
        for (dest, row) in weights.as_chunks_mut::<10>().0.iter_mut().zip(rows) {
            *dest = ai_targeting_row(&DbAiTargeting::from_bytes(row));
        }
        self.targeting = Some(weights);
        Ok(())
    }

    /// Install complete compiled dbunitbehavior, dbupgrade and dbanimals
    /// tables before binding any classes.
    /// Animals keep load order and have no presentation resources.
    pub fn install_class_inputs(
        &mut self,
        unit_behavior: &[u8],
        upgrades: &[u8],
        animals: &[u8],
    ) -> Result<(), InputError> {
        let behaviors =
            compiled_rows(unit_behavior, DbUnitBehavior::SIZE).ok_or(InputError::Table("dbunitbehavior"))?;
        let upgrades = compiled_rows(upgrades, DbUpgrade::SIZE).ok_or(InputError::Table("dbupgrade"))?;
        let animals = compiled_rows(animals, DbAnimal::SIZE).ok_or(InputError::Table("dbanimals"))?;
        self.behaviors = behaviors
            .enumerate()
            .map(|(slot, bytes)| unit_behavior_fields(&DbUnitBehavior::from_bytes(bytes)).map(|row| (slot + 1, row)))
            .collect();
        self.upgrades = upgrades
            .enumerate()
            .map(|(slot, bytes)| upgrade_fields(&DbUpgrade::from_bytes(bytes)).map(|row| (slot + 1, row)))
            .collect();
        self.animals = animals.map(|bytes| (animal_fields(&DbAnimal::from_bytes(bytes)).0, 0)).collect();
        Ok(())
    }

    /// Game variants use a dense index after skipping disabled rows, just
    /// like the list populated by the connected database loader.
    pub fn install_game_variants(&mut self, variants: &[u8]) -> Result<(), InputError> {
        let rows =
            compiled_rows(variants, std::mem::size_of::<DbGameVariant>()).ok_or(InputError::Table("dbgamevariant"))?;
        self.variants = rows.filter_map(|row| game_variant_fields(&DbGameVariant::from_bytes(row))).collect();
        Ok(())
    }

    /// Install compiled dbworld entries in constant ID order.
    pub fn install_world_entries(&mut self, world: &[u8]) -> Result<(), InputError> {
        let rows = compiled_rows(world, EeDataWorldEntry::SIZE).ok_or(InputError::Table("dbworld"))?;
        self.world_entries = rows.map(EeDataWorldEntry::from_bytes).collect();
        Ok(())
    }

    /// Install a compiled dbcpbehavior table and the corresponding raw
    /// gameoptions.yaml before creating controllers. Neither input is
    /// published until both have passed the game's decoding rules.
    pub fn install_computer_inputs(&mut self, behaviors: &[u8], options: &[u8]) -> Result<(), InputError> {
        let rows = compiled_rows(behaviors, EeDataCpBehavior::SIZE).ok_or(InputError::Table("dbcpbehavior"))?;
        let options = crate::rules::game_options_from_bytes(options).map_err(InputError::GameOptions)?;
        let mut table = [EeDataCpBehavior::default(); EE_DATA_CP_BEHAVIORS];
        for row in rows {
            let bytes: [u8; EeDataCpBehavior::SIZE] = row.try_into().expect("validated CP behavior record");
            cp_behavior_store(&mut table, &bytes.into_record());
        }
        self.rules.game_options = options;
        self.cp_behaviors = table;
        Ok(())
    }

    /// Called by the loading host, between table writes and outside World
    /// borrows. Keep sparse slots and the keys the class links use.
    pub fn capture() -> Self {
        let rules = crate::ffi::game_rules().clone();
        let world_entries = WORLD.read().unwrap_or_else(|e| e.into_inner()).clone();
        let cp_behaviors = *cp_behaviors();
        let targeting = ai_targeting_table();
        let hit_factors = *WEAPON_TO_HIT_FACTORS.read().unwrap_or_else(|e| e.into_inner());
        let media = crate::db_tables::media().snapshot();
        let buttons = crate::db_tables::buttons().simulation_rows();
        let animals = crate::db_tables::animals().simulation_rows();
        let lists = tables();
        let variants = lists[EeDataList::GameVariants as usize]
            .iter()
            .map(|row| {
                let Some(Entry::GameVariant(fields)) = row.as_deref() else { unreachable!("game variants are dense") };
                *fields
            })
            .collect();
        let colors = lists[EeDataList::Colors as usize]
            .iter()
            .map(|row| match row.as_deref() {
                Some(Entry::Color(fields)) => Some(*fields),
                _ => None,
            })
            .collect();
        let behaviors = lists[EeDataList::UnitBehaviors as usize]
            .iter()
            .enumerate()
            .map(|(slot, row)| match row.as_deref() {
                Some(Entry::UnitBehavior(fields)) => Some((slot + 1, *fields)),
                _ => None,
            })
            .collect();
        let upgrades = lists[EeDataList::Upgrades as usize]
            .iter()
            .enumerate()
            .map(|(slot, row)| match row.as_deref() {
                Some(Entry::Upgrade(fields)) => Some((slot + 1, *fields)),
                _ => None,
            })
            .collect();
        Self {
            rules,
            world_entries,
            variants,
            cp_behaviors,
            targeting,
            hit_factors,
            colors,
            animals,
            behaviors,
            upgrades,
            media,
            buttons,
            civilizations: Default::default(),
        }
    }

    pub fn entry(&self, id: u32) -> EeDataWorldEntry {
        self.world_entry(id).unwrap_or_default()
    }
    pub fn world_entry(&self, id: u32) -> Option<EeDataWorldEntry> {
        self.world_entries.get(id as usize).copied()
    }
    pub fn game_variant(&self, index: usize) -> Option<EeDataGameVariantFields> {
        self.variants.get(index).copied()
    }
    pub fn rule_float(&self, n: &RuleNumber) -> f32 {
        n.resolve_float(|row| self.entry(row))
    }
    pub fn cp_behavior(&self, index: usize) -> EeDataCpBehavior {
        self.cp_behaviors[index]
    }
    pub fn minimap_color(&self, index: usize, unit: bool) -> [f32; 3] {
        self.colors.get(index).and_then(Option::as_ref).map_or([1.; 3], |c| c.colors[if unit { 1 } else { 2 }])
    }
    pub fn behavior_count(&self) -> usize {
        self.behaviors.len()
    }
    pub fn behavior(&self, index: usize) -> Option<EeDataUnitBehaviorFields> {
        Some(self.behaviors.get(index)?.as_ref()?.1)
    }
    pub fn behavior_handle(&self, index: usize) -> usize {
        self.behaviors.get(index).and_then(Option::as_ref).map_or(0, |r| r.0)
    }
    pub fn behavior_index(&self, handle: usize) -> Option<usize> {
        self.behaviors.iter().rposition(|r| r.as_ref().map_or(0, |row| row.0) == handle)
    }
    pub fn upgrade_handle(&self, index: usize) -> usize {
        self.upgrades.get(index).and_then(Option::as_ref).map_or(0, |r| r.0)
    }
    pub fn upgrade_by_addr(&self, handle: usize) -> Option<EeDataUpgradeFields> {
        self.upgrades.iter().flatten().find(|r| r.0 == handle && handle != 0).map(|r| r.1)
    }
    pub fn animal_handle(&self, slot: i32) -> u64 {
        if (slot as usize) < self.animals.len() {
            slot as u64 + 1
        } else {
            0
        }
    }
    fn animal(&self, h: u64) -> Option<&(EeDataAnimalFields, usize)> {
        self.animals.get(usize::try_from(h.checked_sub(1)?).ok()?)
    }
    pub fn animal_fields(&self, h: u64) -> Option<EeDataAnimalFields> {
        Some(self.animal(h)?.0)
    }
    pub fn animal_media(&self, h: u64) -> Option<usize> {
        Some(self.animal(h)?.1)
    }
    pub fn find_animal_id(&self, unit_type: i32) -> Option<i32> {
        self.animals.iter().rev().find(|(a, _)| a.mUnitType == unit_type).map(|(a, _)| a.mAnimalID)
    }
    pub fn media_handle(&self, index: usize) -> usize {
        self.media.get(index).copied().unwrap_or(0)
    }
    pub fn button_handle(&self, index: usize) -> usize {
        self.buttons.get(index).and_then(Option::as_ref).map_or(0, |r| r.0)
    }
    pub fn button_ref(&self, handle: usize) -> Option<&Weak<dyn Button>> {
        Some(&self.buttons.iter().flatten().find(|r| r.0 == handle)?.1)
    }
    pub fn button(&self, handle: usize) -> Option<Arc<dyn Button>> {
        self.button_ref(handle)?.upgrade()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn targeting_rows_keep_load_order_and_reject_partial_updates() {
        let mut data = SimulationData::default();
        let other = data.clone();
        let mut bytes = 3u32.to_le_bytes().to_vec();
        for i in 0..3 {
            let mut row = DbAiTargeting::zeroed();
            row.mUnusedIndex = 2 - i;
            row.mAttackerBonus = 40 + i;
            row.mImmobileTargetBonus = -20 - i;
            row.mUnused1 = 99;
            row.mMaxValue = 70 + i;
            bytes.extend(row.to_bytes());
        }
        data.install_targeting(&bytes).unwrap();
        let weights = data.targeting.unwrap();
        assert_eq!([weights[0], weights[10], weights[20]], [40, 41, 42]);
        assert_eq!(weights[28..], [-22, 72]);
        assert_eq!(other.targeting, None);
        assert!(data.install_targeting(&bytes[..bytes.len() - 1]).is_err());
        bytes[..4].copy_from_slice(&2u32.to_le_bytes());
        bytes.truncate(bytes.len() - std::mem::size_of::<DbAiTargeting>());
        assert!(data.install_targeting(&bytes).is_err());
        assert_eq!(data.targeting, Some(weights));
    }

    #[test]
    fn weapon_rows_are_ordered_complete_and_local_to_the_match() {
        let mut data = SimulationData::default();
        let other = data.clone();
        let mut bytes = 6u32.to_le_bytes().to_vec();
        for i in 0..6 {
            let mut row = DbToHit::zeroed();
            row.mPercents[i] = 100;
            row.mPercents[(i + 1) % 6] = 150;
            bytes.extend(row.to_bytes());
        }
        data.install_hit_factors(&bytes).unwrap();
        assert_eq!(data.hit_factors[5], [1.5, 0., 0., 0., 0., 1.]);
        assert_eq!(other.hit_factors[5], [0.; 6]);
        let original = data.hit_factors;
        assert!(data.install_hit_factors(&bytes[..bytes.len() - 1]).is_err());
        bytes[..4].copy_from_slice(&5u32.to_le_bytes());
        bytes.truncate(bytes.len() - std::mem::size_of::<DbToHit>());
        assert!(data.install_hit_factors(&bytes).is_err());
        assert_eq!(data.hit_factors, original);
    }

    #[test]
    fn class_inputs_keep_sparse_slots_and_animal_order_without_media() {
        let mut behavior = DbUnitBehavior::zeroed();
        behavior.mIndex = -1;
        let mut behaviors = 2u32.to_le_bytes().to_vec();
        behaviors.extend(behavior.to_bytes());
        behavior.mIndex = 1;
        behavior.mCanFlee = 1;
        behaviors.extend(behavior.to_bytes());

        let mut upgrade = DbUpgrade::zeroed();
        upgrade.mAttackStep = 1.25;
        let mut upgrades = 2u32.to_le_bytes().to_vec();
        upgrades.extend(upgrade.to_bytes());
        upgrade.mIndex = -1;
        upgrades.extend(upgrade.to_bytes());

        let mut animal = DbAnimal::zeroed();
        animal.mUnitType = 77;
        animal.mMinBirthInterval = 3;
        animal.mMedia = 1;
        let mut animals = 2u32.to_le_bytes().to_vec();
        animals.extend(animal.to_bytes());
        animal.mAnimalID = 1;
        animals.extend(animal.to_bytes());

        let mut data = SimulationData::default();
        data.install_class_inputs(&behaviors, &upgrades, &animals).unwrap();
        assert_eq!(data.behavior_count(), 2);
        assert_eq!(data.behavior_handle(0), 0);
        assert_eq!(data.behavior_index(data.behavior_handle(1)), Some(1));
        assert!(data.behavior(1).unwrap().mCanFlee);
        assert_eq!(data.upgrade_by_addr(data.upgrade_handle(0)).unwrap().mFactors[1].mOffset, 1.25);
        assert_eq!(data.upgrade_handle(1), 0);
        assert_eq!(data.animal_fields(data.animal_handle(0)).unwrap().mMinBirthInterval, 3000);
        assert_eq!(data.find_animal_id(77), Some(1));
        assert_eq!(data.animal_media(data.animal_handle(1)), Some(0));

        // Reject a bad header, a truncated record or a trailing byte before
        // replacing any of the three tables, even if earlier inputs are valid.
        let empty = 0u32.to_le_bytes();
        let original = data.clone();
        assert!(data.install_class_inputs(&u32::MAX.to_le_bytes(), &empty, &empty).is_err());
        upgrades.pop();
        assert!(data.install_class_inputs(&empty, &upgrades, &empty).is_err());
        animals.push(0);
        assert!(data.install_class_inputs(&empty, &empty, &animals).is_err());
        assert_eq!(data.behaviors, original.behaviors);
        assert_eq!(data.upgrades, original.upgrades);
        assert_eq!(data.animals, original.animals);
    }

    #[test]
    fn compiled_variants_skip_negative_rows_and_reject_partial_input_atomically() {
        let mut row = DbGameVariant::zeroed();
        let mut bytes = 2u32.to_le_bytes().to_vec();
        row.mIndex = -1;
        bytes.extend(row.to_bytes());
        row.mIndex = 9;
        row.mMoraleBonus = 17;
        bytes.extend(row.to_bytes());
        let mut data = SimulationData::default();
        data.install_game_variants(&bytes).unwrap();
        assert!(data.install_game_variants(&bytes[..bytes.len() - 1]).is_err());
        assert_eq!(data.game_variant(0).unwrap().mMoraleBonus, 17);
        assert!(data.game_variant(1).is_none());
    }

    #[test]
    fn compiled_world_entries_belong_to_the_receiving_data() {
        let csv =
            b"#eedata dbworld\n#format 3\nrow,id,mFloatValue,mFloatValue2,mLongValue,mLongValue2\n0,solo,1.5,0,-7,2\n";
        let bytes = crate::content::compile_table(b"dbworld", csv).unwrap();
        let mut data = SimulationData::default();
        data.install_world_entries(&bytes).unwrap();
        assert!(data.install_world_entries(&bytes[..3]).is_err());
        let row = data.world_entry(0).unwrap();
        assert_eq!((row.mFloatValue, row.mLongValue, row.mLongValue2), (1.5, -7, 2));
        assert!(data.world_entry(1).is_none());
        assert!(SimulationData::default().world_entry(0).is_none());
    }

    #[test]
    fn computer_inputs_bind_indexed_rows_and_difficulty_to_one_session() {
        let mut behaviors = 4u32.to_le_bytes().to_vec();
        for (index, value) in [(48i32, 1.5f32), (5, 2.), (0, 3.), (48, 4.)] {
            let mut bytes = [0u8; EeDataCpBehavior::SIZE];
            bytes[4..8].copy_from_slice(&index.to_le_bytes());
            bytes[48..52].copy_from_slice(&value.to_le_bytes());
            bytes[52] = 2;
            behaviors.extend(bytes);
        }
        let options = b"eedata: gameoptions
difficulties:
  - id: custom
    ai_level: 2
    ai_cheats: [cost, retire]
    damage_scale_human_target: difficulty_damage_scale.F2
";
        let mut data = SimulationData::default();
        let scale = crate::world_constants::EEWorldConstant::kWorldDifficultyDamageScale as usize;
        data.world_entries.resize(scale + 1, EeDataWorldEntry::default());
        data.world_entries[scale].mFloatValue2 = 0.75;
        crate::rules::add_override(b"gameoptions.custom.ai_level=0").unwrap();
        let result = data.install_computer_inputs(&behaviors, options);
        crate::rules::clear_overrides();
        result.unwrap();
        assert_eq!(data.cp_behavior(0), EeDataCpBehavior::default());
        assert_eq!(data.cp_behavior(5).mFloatValue, 2.);
        assert!(data.cp_behavior(5).mIsSettable);
        assert_eq!(data.cp_behavior(48).mFloatValue, 16.);
        let difficulty = &data.rules.game_options.difficulties[0];
        assert_eq!(difficulty.ai_level, 2);
        assert_eq!(difficulty.ai_cheats, 1 | 1 << 6);
        assert_eq!(data.rule_float(&difficulty.scale_human_target), 0.75);

        let saved = data.clone();
        let empty = 0u32.to_le_bytes();
        for invalid in [
            b"eedata: combat".as_slice(),
            b"format: 999",
            b"difficulties: []",
            b"difficulties:\n  - id: invalid\n    ai_level: 3",
        ] {
            assert!(data.install_computer_inputs(&empty, invalid).is_err());
        }
        assert!(data.install_computer_inputs(&behaviors[1..], b"").is_err());
        assert_eq!(data.cp_behaviors, saved.cp_behaviors);
        assert_eq!(data.rules.game_options, saved.rules.game_options);

        data.install_computer_inputs(&empty, b"").unwrap();
        assert_eq!(data.cp_behavior(48), EeDataCpBehavior::default());
        assert_eq!(data.rules.game_options, Rules::default().game_options);
        assert_eq!(saved.cp_behavior(48).mFloatValue, 16.);
    }
}
